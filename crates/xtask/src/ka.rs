//! The known-answer register (BD-024; plan Appendix K, ADR-VER-06, §60.3): every KA row and every revision of it, in
//! `registries/ka.toml`, with the append-only lock `registries/ka.lock`.
//!
//! - A row's revision 1 is its Appendix K bullet. A correction is a new revision whose `ruling` cites, paragraph by
//!   paragraph, the decision that made it; the old revision stays (ADR-VER-06). The last revision is the active one.
//! - A revision may carry an executable fixture: `inputs` and `expected` (exact values as decimal strings) and
//!   `runner = "fwaste-gaterun ka run <id>"`. [`Register::fixture`] selects a fixture by row and revision and refuses
//!   a stale revision even when its amounts would match, so a test written against a superseded revision stops
//!   instead of passing.
//! - The lock holds one `<id> <part> <digest>` line per locked part: each revision's text (`r<n>`), each fixture
//!   (`r<n>.fixture`) and each row's notes (`notes`). Lines are only ever appended.
//!
//! Refusals:
//! - FWASTE-REF-538 (exit 8): a locked part whose bytes changed, or that is gone. A correction is a new revision
//!   citing its ruling.
//! - FWASTE-REF-541 (exit 8): the register is inconsistent: it does not parse, a row or revision breaks a rule
//!   below, a part is not locked yet (the refusal lists the lines to append), or a fixture is selected by an
//!   undefined id, a missing revision or a stale one.
//!
//! What this does not do: the lock is a file in the same repository, so an author who rewrites both a revision and
//! its lock line is caught by review and by the signed records, not here. A `GateRecord` binds the digests of the
//! inputs its registration names (ADR-VER-02); registering `registries/ka.toml` and `registries/ka.lock` as a KA
//! row's inputs makes a later rewrite visible against every earlier record.

use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_verify::digest;
use fwaste_wire::canonical::to_canonical_bytes;
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const REGISTER: &str = "registries/ka.toml";
pub const LOCK: &str = "registries/ka.lock";
/// The digest kind of a locked part.
pub const PART_KIND: &str = "ka_part";
pub const MILESTONES: [&str; 5] = ["M0", "M1", "M1.5", "M2", "M3"];

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct RegisterFile {
    ka: Vec<Row>,
}

/// One KA row: its revisions, oldest first, and the scope notes rulings attached to it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub id: String,
    /// The K.5 matrix's module and milestone. Not locked: assignments move.
    #[serde(default)]
    pub module: Option<String>,
    #[serde(default)]
    pub milestone: Option<String>,
    #[serde(default)]
    pub notes: Vec<Note>,
    pub revision: Vec<Revision>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    pub ruling: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Revision {
    pub revision: u32,
    pub ruling: Vec<String>,
    pub text: Vec<String>,
    #[serde(default)]
    pub inputs: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub expected: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub runner: Option<String>,
}

impl Row {
    /// The active revision: the last one.
    pub fn active(&self) -> &Revision {
        self.revision.last().expect("a checked row has a revision")
    }
}

/// An executable fixture at one revision of one row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fixture<'a> {
    pub id: &'a str,
    pub revision: u32,
    pub inputs: &'a BTreeMap<String, String>,
    pub expected: &'a BTreeMap<String, String>,
}

impl<'a> Fixture<'a> {
    /// An input value; a missing name is a defect in the test, not in the register.
    pub fn input(&self, name: &str) -> &'a str {
        self.inputs
            .get(name)
            .unwrap_or_else(|| panic!("{} rev {} has no input {name:?}", self.id, self.revision))
    }

    pub fn expected(&self, name: &str) -> &'a str {
        self.expected
            .get(name)
            .unwrap_or_else(|| panic!("{} rev {} expects no {name:?}", self.id, self.revision))
    }
}

/// A register that parsed, follows every rule, and matches its lock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Register {
    rows: Vec<Row>,
}

fn inconsistent(cause: impl Into<String>) -> Refusal {
    Refusal::new(RefCode::Ref541, cause)
}

fn collapsed(s: &str) -> bool {
    !s.is_empty() && s.split_whitespace().collect::<Vec<_>>().join(" ") == s
}

/// `KA-WST-` and two digits, optionally one lowercase letter (KA-WST-61b).
pub fn is_ka_id(id: &str) -> bool {
    let Some(rest) = id.strip_prefix("KA-WST-") else {
        return false;
    };
    let b = rest.as_bytes();
    (b.len() == 2 || (b.len() == 3 && b[2].is_ascii_lowercase()))
        && b[0].is_ascii_digit()
        && b[1].is_ascii_digit()
}

fn is_key(k: &str) -> bool {
    k.bytes().next().is_some_and(|b| b.is_ascii_lowercase())
        && k.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn check_row(row: &Row) -> Result<(), String> {
    let id = &row.id;
    if !is_ka_id(id) {
        return Err(format!(
            "{id:?} is not a KA id such as KA-WST-04 or KA-WST-61b"
        ));
    }
    if let Some(m) = &row.module
        && !collapsed(m)
    {
        return Err(format!(
            "{id}: module {m:?} is empty or has stray whitespace"
        ));
    }
    if let Some(m) = &row.milestone
        && !MILESTONES.contains(&m.as_str())
    {
        return Err(format!(
            "{id}: milestone {m:?} is not one of {MILESTONES:?}"
        ));
    }
    for n in &row.notes {
        if !collapsed(&n.ruling) || !collapsed(&n.text) {
            return Err(format!(
                "{id}: a note needs a ruling and a text, each with collapsed whitespace"
            ));
        }
    }
    if row.revision.is_empty() {
        return Err(format!("{id} has no revision"));
    }
    for (i, r) in row.revision.iter().enumerate() {
        let n = r.revision;
        if usize::try_from(n).ok() != Some(i + 1) {
            return Err(format!(
                "{id}: revision {n} is out of place; revisions are numbered 1, 2, … in order with none missing"
            ));
        }
        if r.text.is_empty() || !r.text.iter().all(|t| collapsed(t)) {
            return Err(format!(
                "{id} rev {n}: text needs at least one paragraph, each with collapsed whitespace"
            ));
        }
        if n == 1 && !(r.ruling.is_empty() && r.text.len() == 1) {
            return Err(format!(
                "{id} rev 1 is the Appendix K row itself: one paragraph and no ruling"
            ));
        }
        if n > 1 && (r.ruling.len() != r.text.len() || !r.ruling.iter().all(|x| collapsed(x))) {
            return Err(format!(
                "{id} rev {n} is a correction: each paragraph needs the ruling that made it"
            ));
        }
        match (&r.inputs, &r.expected, &r.runner) {
            (None, None, None) => {}
            (Some(inputs), Some(expected), Some(runner)) => {
                let want = format!("fwaste-gaterun ka run {id}");
                if *runner != want {
                    return Err(format!("{id} rev {n}: runner {runner:?} is not {want:?}"));
                }
                if expected.is_empty() {
                    return Err(format!(
                        "{id} rev {n}: a fixture expects at least one value"
                    ));
                }
                for (k, v) in inputs.iter().chain(expected) {
                    if !is_key(k) || !collapsed(v) {
                        return Err(format!(
                            "{id} rev {n}: {k:?} = {v:?}; names are lowercase snake case and values non-empty"
                        ));
                    }
                }
            }
            _ => {
                return Err(format!(
                    "{id} rev {n}: a fixture has inputs, expected and runner, or none of them"
                ));
            }
        }
    }
    Ok(())
}

fn part_digest(value: &serde_json::Value) -> Result<String, Refusal> {
    let bytes =
        to_canonical_bytes(value).map_err(|e| inconsistent(format!("not canonical: {e:?}")))?;
    Ok(digest(PART_KIND, &bytes))
}

/// Every locked part of `rows`, `(id, part) -> digest`, in register order.
/// `((id, part), digest)`.
type Part = ((String, String), String);

fn parts(rows: &[Row]) -> Result<Vec<Part>, Refusal> {
    let mut out = Vec::new();
    for row in rows {
        let id = &row.id;
        if !row.notes.is_empty() {
            let notes: Vec<_> = row
                .notes
                .iter()
                .map(|n| json!({"ruling": n.ruling, "text": n.text}))
                .collect();
            let d = part_digest(&json!({"id": id, "part": "notes", "notes": notes}))?;
            out.push(((id.clone(), "notes".to_string()), d));
        }
        for r in &row.revision {
            let part = format!("r{}", r.revision);
            let d =
                part_digest(&json!({"id": id, "part": part, "ruling": r.ruling, "text": r.text}))?;
            out.push(((id.clone(), part.clone()), d));
            if let (Some(i), Some(e), Some(run)) = (&r.inputs, &r.expected, &r.runner) {
                let part = format!("{part}.fixture");
                let d = part_digest(
                    &json!({"id": id, "part": part, "inputs": i, "expected": e, "runner": run}),
                )?;
                out.push(((id.clone(), part), d));
            }
        }
    }
    Ok(out)
}

fn is_part(p: &str) -> bool {
    if p == "notes" {
        return true;
    }
    let Some(n) = p.strip_prefix('r') else {
        return false;
    };
    let n = n.strip_suffix(".fixture").unwrap_or(n);
    !n.is_empty() && !n.starts_with('0') && n.bytes().all(|b| b.is_ascii_digit())
}

fn is_digest(d: &str) -> bool {
    d.strip_prefix("sha256:").is_some_and(|h| {
        h.len() == 64
            && h.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

impl Register {
    /// Parse and check a register against its lock.
    pub fn parse(register: &str, lock: &str) -> Result<Register, Refusal> {
        let file: RegisterFile =
            toml::from_str(register).map_err(|e| inconsistent(format!("{REGISTER}: {e}")))?;
        let mut seen = BTreeSet::new();
        for row in &file.ka {
            check_row(row).map_err(|w| inconsistent(format!("{REGISTER}: {w}")))?;
            if !seen.insert(row.id.as_str()) {
                return Err(inconsistent(format!(
                    "{REGISTER}: {} appears twice",
                    row.id
                )));
            }
        }
        let mut locked: BTreeMap<(String, String), String> = BTreeMap::new();
        for (i, line) in lock.lines().enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let f: Vec<&str> = line.split(' ').collect();
            let [id, part, d] = f.as_slice() else {
                return Err(inconsistent(format!(
                    "{LOCK}:{}: {line:?} is not `<id> <part> <digest>`",
                    i + 1
                )));
            };
            if !is_ka_id(id) || !is_part(part) || !is_digest(d) {
                return Err(inconsistent(format!(
                    "{LOCK}:{}: {line:?} is not `<id> <part> <digest>`",
                    i + 1
                )));
            }
            if locked
                .insert((id.to_string(), part.to_string()), d.to_string())
                .is_some()
            {
                return Err(inconsistent(format!(
                    "{LOCK}:{}: {id} {part} is locked twice",
                    i + 1
                )));
            }
        }
        let have = parts(&file.ka)?;
        let mut edited = Vec::new();
        for ((id, part), d) in &locked {
            match have.iter().find(|(k, _)| k.0 == *id && k.1 == *part) {
                Some((_, now)) if now != d => {
                    edited.push(format!(
                        "{id} {part} was edited in place: locked {d}, now {now}"
                    ));
                }
                Some(_) => {}
                None => edited.push(format!(
                    "{id} {part} is locked but gone from {REGISTER}; a revision stays"
                )),
            }
        }
        if !edited.is_empty() {
            let mut r = Refusal::new(
                RefCode::Ref538,
                format!(
                    "{} locked part(s) of the KA register changed (ADR-VER-06)",
                    edited.len()
                ),
            );
            for e in edited {
                r = r.with_evidence(e);
            }
            return Err(r);
        }
        let unlocked: Vec<String> = have
            .iter()
            .filter(|(k, _)| !locked.contains_key(k))
            .map(|((id, part), d)| format!("{id} {part} {d}"))
            .collect();
        if !unlocked.is_empty() {
            let mut r = inconsistent(format!(
                "{} part(s) of {REGISTER} are not in {LOCK}; append these lines to it",
                unlocked.len()
            ));
            for l in unlocked {
                r = r.with_evidence(l);
            }
            return Err(r);
        }
        Ok(Register { rows: file.ka })
    }

    /// Read `registries/ka.toml` and `registries/ka.lock` under `root` and check them.
    pub fn load(root: &Path) -> Result<Register, Refusal> {
        let read = |rel: &str| {
            std::fs::read_to_string(root.join(rel)).map_err(|e| inconsistent(format!("{rel}: {e}")))
        };
        Register::parse(&read(REGISTER)?, &read(LOCK)?)
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn row(&self, id: &str) -> Option<&Row> {
        self.rows.iter().find(|r| r.id == id)
    }

    /// The fixture of `id` at `revision`, which must be the active revision (ADR-VER-06: the executable selector
    /// resolves to exactly one revision, the active one).
    pub fn fixture(&self, id: &str, revision: u32) -> Result<Fixture<'_>, Refusal> {
        let row = self.row(id).ok_or_else(|| {
            inconsistent(format!("undefined reference: {id} is not in {REGISTER}"))
        })?;
        let active = row.active().revision;
        let Some(r) = row.revision.iter().find(|r| r.revision == revision) else {
            return Err(inconsistent(format!(
                "undefined reference: {id} has no revision {revision}"
            )));
        };
        if revision != active {
            return Err(inconsistent(format!(
                "{id} rev {revision} is stale: rev {active} is active, and a stale revision never runs, even when \
                 its amounts match"
            )));
        }
        match (&r.inputs, &r.expected) {
            (Some(inputs), Some(expected)) => Ok(Fixture {
                id: &row.id,
                revision,
                inputs,
                expected,
            }),
            _ => Err(inconsistent(format!(
                "{id} rev {revision} has no executable fixture"
            ))),
        }
    }
}

/// One Appendix K bullet that names KA rows: its bold heading, its text (the bullet with `- ` removed and whitespace
/// collapsed), the rows it names, and its revision (`rev N`), if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bullet {
    pub heading: String,
    pub text: String,
    pub ids: Vec<String>,
    pub revision: Option<u32>,
}

impl Bullet {
    /// A row's own bullet: the heading is exactly its id.
    pub fn is_row(&self) -> bool {
        is_ka_id(&self.heading)
    }

    /// A scope note (`KA-WST-25 scope`).
    pub fn is_scope(&self) -> bool {
        self.revision.is_none() && self.heading.ends_with(" scope")
    }
}

fn revision_of(heading: &str) -> Option<(usize, usize, u32)> {
    let at = heading.find("rev ")?;
    let digits: String = heading[at + 4..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    let n = digits.parse().ok()?;
    Some((at, at + 4 + digits.len(), n))
}

/// The KA ids a heading names: `KA-WST-NN` and, after the first, bare `NN`, `NNx` and `NN–MM` ranges.
pub fn ids_in(heading: &str) -> Vec<String> {
    let h = match revision_of(heading) {
        Some((a, b, _)) => format!("{}{}", &heading[..a], &heading[b..]),
        None => heading.to_string(),
    };
    let Some(start) = h.find("KA-WST-") else {
        return Vec::new();
    };
    let c: Vec<char> = h[start..].chars().collect();
    let digit = |i: usize| c.get(i).is_some_and(char::is_ascii_digit);
    let two = |i: usize| -> u32 {
        c[i].to_digit(10).unwrap_or(0) * 10 + c[i + 1].to_digit(10).unwrap_or(0)
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < c.len() {
        if !(digit(i) && digit(i + 1) && !digit(i + 2) && (i == 0 || !digit(i - 1))) {
            i += 1;
            continue;
        }
        let lo = two(i);
        i += 2;
        if c.get(i) == Some(&'–') && digit(i + 1) && digit(i + 2) && !digit(i + 3) {
            let hi = two(i + 1);
            out.extend((lo..=hi).map(|n| format!("KA-WST-{n:02}")));
            i += 3;
            continue;
        }
        match c.get(i) {
            Some(l)
                if l.is_ascii_lowercase()
                    && !c.get(i + 1).is_some_and(char::is_ascii_alphanumeric) =>
            {
                out.push(format!("KA-WST-{lo:02}{l}"));
                i += 1;
            }
            _ => out.push(format!("KA-WST-{lo:02}")),
        }
    }
    out
}

/// The bullets of Appendix K's known-answer sections (K.1 and K.2) whose headings name KA rows.
pub fn appendix_k(plan: &str) -> Result<Vec<Bullet>, String> {
    let lines: Vec<&str> = plan.lines().collect();
    let k1 = lines
        .iter()
        .position(|l| l.starts_with("### K.1 "))
        .ok_or("no `### K.1` heading")?;
    let k3 = lines
        .iter()
        .position(|l| l.starts_with("### K.3 "))
        .ok_or("no `### K.3` heading")?;
    let mut raw: Vec<Vec<&str>> = Vec::new();
    let mut open = false;
    for l in &lines[k1..k3] {
        if l.starts_with("- **") {
            raw.push(vec![l]);
            open = true;
        } else if open && l.starts_with("  ") && !l.trim().is_empty() {
            raw.last_mut().expect("open").push(l.trim());
        } else {
            open = false;
        }
    }
    let mut out = Vec::new();
    for b in raw {
        let first = &b[0][2..];
        let heading = first
            .strip_prefix("**")
            .and_then(|r| r.split_once("**"))
            .map(|(h, _)| h.to_string())
            .ok_or_else(|| format!("unterminated heading in {first:?}"))?;
        let ids = ids_in(&heading);
        if ids.is_empty() {
            continue;
        }
        let mut words = vec![first];
        words.extend(&b[1..]);
        let text = words
            .join(" ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let revision = revision_of(&heading).map(|(_, _, n)| n);
        out.push(Bullet {
            heading,
            text,
            ids,
            revision,
        });
    }
    Ok(out)
}

/// One K.5 assignment: a KA row (`KA-WST-NN`, no letter) to its module and milestone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assignment {
    pub base: String,
    pub module: Option<String>,
    pub milestone: String,
}

/// The base row of a KA id: `KA-WST-61b` is `KA-WST-61`.
pub fn base_row(id: &str) -> &str {
    id.strip_suffix(|c: char| c.is_ascii_lowercase())
        .unwrap_or(id)
}

fn two(n: &str) -> Option<u32> {
    (n.len() == 2 && n.bytes().all(|b| b.is_ascii_digit()))
        .then(|| n.parse().ok())
        .flatten()
}

/// The KA rows a K.5 cell lists: two-digit numbers and `NN–NN` ranges, comma-separated. Ids of other families
/// (`KAT-W2`, `OR-WST-01..05`) and prose ("One refusal KA per verb") are not KA rows. A parenthetical `(M2: 18, 33)`
/// lists rows of the module at M2; any other parenthetical (`(rev 2)`, `(K.6; …)`) is a note.
fn cell_rows(cell: &str) -> Result<(Vec<u32>, Vec<u32>), String> {
    let mut m1 = Vec::new();
    let mut m2 = Vec::new();
    let mut rest = String::new();
    let mut s = cell;
    while let Some(open) = s.find('(') {
        rest.push_str(&s[..open]);
        let close = s[open..]
            .find(')')
            .ok_or_else(|| format!("unclosed parenthesis in {cell:?}"))?
            + open;
        if let Some(inner) = s[open + 1..close].strip_prefix("M2:") {
            m2.extend(list(inner, cell)?);
        }
        s = &s[close + 1..];
    }
    rest.push_str(s);
    m1.extend(list(&rest, cell)?);
    Ok((m1, m2))
}

fn list(text: &str, cell: &str) -> Result<Vec<u32>, String> {
    let mut out = Vec::new();
    for t in text.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        if t.contains(|c: char| c.is_ascii_alphabetic()) {
            continue;
        }
        match t.split_once('–') {
            Some((a, b)) => {
                let (Some(a), Some(b)) = (two(a.trim()), two(b.trim())) else {
                    return Err(format!("range {t:?} in {cell:?}"));
                };
                if a > b {
                    return Err(format!("range {t:?} in {cell:?} runs backwards"));
                }
                out.extend(a..=b);
            }
            None => out.push(two(t).ok_or_else(|| format!("row {t:?} in {cell:?}"))?),
        }
    }
    Ok(out)
}

/// Appendix K.5, the M1 KA-to-module matrix: each table row's module and KA rows (at M1, and at M2 where the cell
/// says so), and the rows the line "M2 adds …" names (at M2, with no module unless the table gives one). A row
/// assigned twice is an error.
pub fn k5_matrix(plan: &str) -> Result<Vec<Assignment>, String> {
    let start = plan
        .find("### K.5 ")
        .ok_or("the plan has no ### K.5 section")?;
    let section = &plan[start..];
    let end = section[4..].find("\n### ").map_or(section.len(), |e| e + 4);
    let section = &section[..end];
    let mut out: Vec<Assignment> = Vec::new();
    let mut put = |n: u32, module: Option<&str>, milestone: &str| -> Result<(), String> {
        let base = format!("KA-WST-{n:02}");
        if let Some(prev) = out.iter().find(|a| a.base == base) {
            // "M2 adds" repeats rows the table already gives an M2 module; anything else is a double assignment.
            if module.is_none() && prev.milestone == milestone {
                return Ok(());
            }
            return Err(format!("{base} is assigned twice in K.5"));
        }
        out.push(Assignment {
            base,
            module: module.map(str::to_string),
            milestone: milestone.into(),
        });
        Ok(())
    };
    for line in section.lines() {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        if cells.len() == 6
            && cells[0].is_empty()
            && cells[5].is_empty()
            && cells[1] != "Module"
            && !cells[1].starts_with("---")
        {
            let module = cells[1].replace('`', "");
            let (m1, m2) = cell_rows(cells[2])?;
            for n in m1 {
                put(n, Some(module.as_str()), "M1")?;
            }
            for n in m2 {
                put(n, Some(module.as_str()), "M2")?;
            }
        }
    }
    let adds = section
        .find("M2 adds ")
        .ok_or("K.5 has no \"M2 adds\" line")?;
    let tail = &section[adds + "M2 adds ".len()..];
    let tail = &tail[..tail.find(".\n").ok_or("the M2 adds line does not end")?];
    // Tokens split on commas and any whitespace (the line wraps): `KA-18`, `33`, `54–56 (capital)` → 54, 55, 56.
    for t in tail
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|t| !t.is_empty())
    {
        let t = t.trim_start_matches("KA-");
        let lead = |s: &str| -> String { s.chars().take_while(char::is_ascii_digit).collect() };
        let (a, b) = match t.split_once('–') {
            Some((a, b)) => (two(&lead(a)), two(&lead(b))),
            None => (two(&lead(t)), two(&lead(t))),
        };
        if let (Some(a), Some(b)) = (a, b) {
            for n in a..=b {
                put(n, None, "M2")?;
            }
        }
    }
    Ok(out)
}

/// Every row of the register whose module and milestone differ from K.5's assignment of its base row, and every K.5
/// row the register lacks. A lettered row (`61b`) takes its base row's assignment; a row K.5 does not assign has
/// neither.
pub fn matrix_findings(rows: &[Row], matrix: &[Assignment]) -> Vec<String> {
    let mut out = Vec::new();
    for r in rows {
        let want = matrix.iter().find(|a| a.base == base_row(&r.id));
        let (module, milestone) = want.map_or((None, None), |a| {
            (a.module.clone(), Some(a.milestone.clone()))
        });
        if r.module != module || r.milestone != milestone {
            out.push(format!(
                "{}: register has module {:?} at {:?}; K.5 assigns {module:?} at {milestone:?}",
                r.id, r.module, r.milestone
            ));
        }
    }
    for a in matrix {
        if !rows.iter().any(|r| r.id == a.base) {
            out.push(format!("{} is in K.5 but not in the register", a.base));
        }
    }
    out
}
