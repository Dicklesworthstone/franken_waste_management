//! `fwaste-verify plan check` (BD-008; plan §60.3, GATE-REG-01): the plan's own registries, checked offline against
//! the plan. One implementation: `xtask` re-exports these parsers to generate `registries/gates.toml` and
//! `fwaste_core::gates`, and its tests hold both to the plan.
//!
//! - **The gate register.** [`extract`] reads every row of §51 with its class, rung and milestone, or every defect.
//!   The compiled table, `fwaste_core::gates::GATES`, must equal it row for row, so a hand-edited generated table
//!   fails.
//! - **Milestone exits** (§55.3). A row whose on-fail column blocks a milestone (`Blocks M0`) is an `exit` gate due
//!   by that milestone: a cap gate never blocks its milestone, a review or monitor entry is never its prerequisite,
//!   and an exit cannot wait on a later gate.
//! - **Undefined references.** Every id the plan names must be defined:
//!   - `GATE-…` ids by the register ([`undefined_references`]);
//!   - refusal codes by the compiled refusal registry, `fwaste_core::registry`;
//!   - KA rows by Appendix K ([`appendix_k`]);
//!   - beads by the §57 table ([`beads`]).
//!
//! A gate row without one of ADR-VER-08's classes, or blocking a milestone it cannot, is FWASTE-REF-540; every other
//! finding is FWASTE-REF-541, including multiple active revisions in Appendix K, conflicting duplicate Appendix D
//! formulas, and §57 self-dependencies, cycles, or dependencies on a strictly later milestone (GATE-REG-01).
//!
//! The §51 rules: a row is `| Gate | § | Class | Rung | Pass | Fail → |`; a gate evaluated in parts has one row per
//! arm (`GATE-DECIDE-01 (M0 arm)`). Its milestone is the one its gate's own definition states
//! (`**GATE-SURF-01 (M0; new).**`, preferring a definition outside §50–54, then an inline `**GATE-… (…)**`): an
//! "Mx exit" anywhere in it, else its first clause's `standing`, M1.5, Week 1, M0, M1, M2, M3 or M4. An arm takes the
//! milestone its label names, else the one the definition puts before the label (`M1 dry run`), else its gate's.
//! A gate whose definition names none takes its §51 group's (51.1 M0, 51.2 M1, 51.3 M2, 51.4 M3); one in §51.5 with
//! none is a defect. The bead generator (`planning/beads_gen/gen.py`) applies the same rules.
//!
//! The reference rules: an id is read where it starts a word (the character before it is not a letter, a digit or
//! `-`):
//! - `REF-536` or `FWASTE-REF-536`: three digits;
//! - `KA-WST-61b`, or its short form `KA-61b`: two digits and an optional lowercase letter;
//! - `BD-084a`: three digits and an optional lowercase letter.
//!
//! A bare prefix (`KA-WST-…`) is not an id. A range's far end (`KA-60..62`, `REF-490–497`) is not read; its near end
//! is. A `GATE-SUB-*` family stands for the registered gates with that prefix.

use std::collections::BTreeSet;

mod bootstrap;
mod integrity;
pub(crate) mod scenarios;
pub(crate) use bootstrap::ELIGIBLE as BOOTSTRAP_TASKS;

// ---- §51: the gate register --------------------------------------------------------------------------------

/// Gate classes (ADR-VER-08).
pub const CLASSES: [&str; 4] = ["exit", "cap", "review", "monitor"];
/// Evidence rungs (ADR-VER-01).
pub const RUNGS: [&str; 7] = ["KA", "OR", "SC", "FI", "ST", "PF", "AS"];
/// Milestones in order; a `standing` gate has no milestone exit.
pub const MILESTONES: [&str; 8] = ["Week 1", "M0", "M1", "M1.5", "M2", "M3", "M4", "standing"];

/// Additional whole-gate runs in §55.3, by task, gate and earlier deadline.
/// §51 still requires a separate run at the registered milestone. The BD-018
/// exercise at M0 is a fixture only and has no entry here.
pub const EARLY_EXITS: [(&str, &str, &str); 3] = [
    ("BD-005", "GATE-DATA-03", "M0"),
    ("BD-087", "GATE-CLOSE-01", "M1"),
    ("BD-122", "GATE-WALL-01", "M1"),
];

/// One register row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gate {
    pub id: String,
    pub arm: Option<String>,
    /// The §51 subsection the row sits in (`51.1` … `51.5`).
    pub group: String,
    pub section: String,
    pub class: String,
    pub rung: String,
    pub milestone: String,
    pub pass: String,
    pub fail: String,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `M0`, `M1.5`, … at the start of `s`, and its length.
fn m_token(s: &str) -> Option<(&str, usize)> {
    let b = s.as_bytes();
    if b.len() < 2 || b[0] != b'M' || !b[1].is_ascii_digit() {
        return None;
    }
    let n = if b.len() >= 4 && b[2] == b'.' && b[3] == b'5' {
        4
    } else {
        2
    };
    Some((&s[..n], n))
}

/// The first `M…` token in `s` that stands as a whole word.
fn word_milestone(s: &str) -> Option<String> {
    for (i, _) in s.match_indices('M') {
        if s[..i].chars().next_back().is_some_and(is_word) {
            continue;
        }
        if let Some((m, n)) = m_token(&s[i..])
            && !s[i + n..].chars().next().is_some_and(is_word)
        {
            return Some(m.to_string());
        }
    }
    None
}

/// The `M…` token that stands as a word right before `" " + label` in `s`; with `whole`, the label must end at a
/// word boundary too.
fn milestone_before(s: &str, label: &str, whole: bool) -> Option<String> {
    let needle = format!(" {label}");
    for (i, _) in s.match_indices('M') {
        if s[..i].chars().next_back().is_some_and(is_word) {
            continue;
        }
        if let Some((m, n)) = m_token(&s[i..])
            && s[i + n..].starts_with(&needle)
            && !(whole
                && s[i + n + needle.len()..]
                    .chars()
                    .next()
                    .is_some_and(is_word))
        {
            return Some(m.to_string());
        }
    }
    None
}

struct Plan<'a> {
    lines: Vec<&'a str>,
    /// The top-level section (`## N.`) each line sits in.
    section: Vec<u32>,
}

impl<'a> Plan<'a> {
    fn new(text: &'a str) -> Plan<'a> {
        let lines: Vec<&str> = text.split('\n').collect();
        let mut cur = 0;
        let section = lines
            .iter()
            .map(|l| {
                if let Some(rest) = l.strip_prefix("## ")
                    && let Some((n, _)) = rest.split_once('.')
                    && let Ok(n) = n.parse()
                {
                    cur = n;
                }
                cur
            })
            .collect();
        Plan { lines, section }
    }

    /// The text inside the parentheses that follow the gate's id where it is defined, or "".
    fn definition(&self, gid: &str) -> String {
        let bold = format!("**{gid}");
        let starts = |l: &str| {
            let t = l.trim_start_matches(' ');
            let rest = if let Some(r) = t.strip_prefix("- ") {
                r
            } else if l.starts_with("**") {
                l
            } else {
                return false;
            };
            rest.strip_prefix(&bold)
                .is_some_and(|r| r.starts_with([' ', '.', '(', '*']))
        };
        let inline = format!("**{gid} (");
        let pick = |want: &dyn Fn(&str) -> bool| {
            let mut first = None;
            for (i, l) in self.lines.iter().enumerate() {
                if want(l) {
                    first.get_or_insert(i);
                    if !(50..=54).contains(&self.section[i]) {
                        return Some(i);
                    }
                }
            }
            first
        };
        let line =
            pick(&starts).or_else(|| pick(&|l: &str| l.contains(&inline) && !l.starts_with('|')));
        let Some(i) = line else {
            return String::new();
        };
        let l = self.lines[i];
        l.find(&inline)
            .and_then(|at| {
                let rest = &l[at + inline.len()..];
                rest.find(')').map(|end| rest[..end].to_string())
            })
            .unwrap_or_default()
    }

    fn gate_milestone(&self, gid: &str, group: &str) -> Option<String> {
        let full = self.definition(gid);
        let t = full.split([';', ',']).next().unwrap_or("");
        if let Some(m) = milestone_before(&full, "exit", true) {
            return Some(m);
        }
        if t.contains("standing") {
            return Some("standing".into());
        }
        if t.contains("M1.5") {
            return Some("M1.5".into());
        }
        if t.starts_with("Week 1") || t.contains("week 1") {
            return Some("Week 1".into());
        }
        if t.starts_with("M0") || t.contains("M0 +") {
            return Some("M0".into());
        }
        if t.starts_with("M1") && !t[2..].chars().next().is_some_and(is_word) {
            return Some("M1".into());
        }
        if t.starts_with("M2") {
            return Some("M2".into());
        }
        if t.starts_with("M3") || t.contains("≥ M3") {
            return Some("M3".into());
        }
        if t.starts_with("M4") {
            return Some("M4".into());
        }
        match group {
            "51.1" => Some("M0".into()),
            "51.2" => Some("M1".into()),
            "51.3" => Some("M2".into()),
            "51.4" => Some("M3".into()),
            _ => None,
        }
    }

    fn arm_milestone(&self, gid: &str, arm: &str, group: &str) -> Option<String> {
        word_milestone(arm)
            .or_else(|| milestone_before(&self.definition(gid), arm, false))
            .or_else(|| self.gate_milestone(gid, group))
    }
}

/// `GATE-` and upper-case letters, digits and hyphens, neither starting nor ending with a hyphen.
pub fn is_gate_id(s: &str) -> bool {
    s.strip_prefix("GATE-").is_some_and(|r| {
        !r.is_empty()
            && !r.starts_with('-')
            && !r.ends_with('-')
            && r.bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-')
    })
}

/// Every row of §51, or every defect found.
pub fn extract(plan: &str) -> Result<Vec<Gate>, Vec<String>> {
    let p = Plan::new(plan);
    let mut gates = Vec::new();
    let mut errs = Vec::new();
    let mut seen = BTreeSet::new();
    let mut group = String::new();
    let mut on = false;
    for (i, l) in p.lines.iter().enumerate() {
        if l.starts_with("## 51. Gate register") {
            on = true;
            continue;
        }
        if on && l.starts_with("## ") && !l.starts_with("## 51.") {
            break;
        }
        if !on {
            continue;
        }
        if let Some(rest) = l.strip_prefix("### 51.") {
            group = format!("51.{}", rest.chars().next().unwrap_or('?'));
            continue;
        }
        if !l.starts_with("| GATE") {
            continue;
        }
        let at = format!("plan line {}", i + 1);
        let raw: Vec<&str> = l.trim().trim_matches('|').split('|').collect();
        if raw.len() < 6 {
            errs.push(format!("{at}: a gate row has 6 cells, not {}", raw.len()));
            continue;
        }
        let c: Vec<&str> = raw.iter().map(|x| x.trim()).collect();
        let pass = if raw.len() == 6 {
            c[4].to_string()
        } else {
            raw[4..raw.len() - 1].join("|").trim().to_string()
        };
        let (id, arm) = match c[0].split_once(" (") {
            Some((id, rest)) if rest.ends_with(')') => {
                (id.to_string(), Some(rest[..rest.len() - 1].to_string()))
            }
            _ => (c[0].to_string(), None),
        };
        if !is_gate_id(&id) {
            errs.push(format!("{at}: {id:?} is not a gate id"));
            continue;
        }
        let name = match &arm {
            Some(a) => format!("{id} ({a})"),
            None => id.clone(),
        };
        if !CLASSES.contains(&c[2]) {
            errs.push(format!(
                "{at}: {name} has class {:?}, not one of {CLASSES:?} (ADR-VER-08)",
                c[2]
            ));
        }
        if !RUNGS.contains(&c[3]) {
            errs.push(format!(
                "{at}: {name} has rung {:?}, not one of {RUNGS:?} (ADR-VER-01)",
                c[3]
            ));
        }
        for (what, v) in [
            ("section", c[1]),
            ("pass", pass.as_str()),
            ("fail", c[raw.len() - 1]),
        ] {
            if v.is_empty() {
                errs.push(format!("{at}: {name} has no {what}"));
            }
        }
        let milestone = match &arm {
            Some(a) => p.arm_milestone(&id, a, &group),
            None => p.gate_milestone(&id, &group),
        };
        let Some(milestone) = milestone else {
            errs.push(format!(
                "{at}: {name} has no milestone: its definition names none and §{group} has no default"
            ));
            continue;
        };
        if !seen.insert(name.clone()) {
            errs.push(format!("{at}: {name} is registered twice"));
        }
        gates.push(Gate {
            id,
            arm,
            group: group.clone(),
            section: c[1].to_string(),
            class: c[2].to_string(),
            rung: c[3].to_string(),
            milestone,
            pass,
            fail: c[raw.len() - 1].to_string(),
        });
    }
    if gates.is_empty() && errs.is_empty() {
        errs.push("no §51 gate rows found".into());
    }
    if errs.is_empty() {
        Ok(gates)
    } else {
        Err(errs)
    }
}

/// Every `GATE-…` id the plan names that the register lacks, with its first line. A family written `GATE-SUB-*`
/// stands for the registered gates with that prefix and is reported only when there are none.
pub fn undefined_references(plan: &str, gates: &[Gate]) -> Vec<String> {
    let known: BTreeSet<&str> = gates.iter().map(|g| g.id.as_str()).collect();
    let mut out = Vec::new();
    let mut reported = BTreeSet::new();
    for (n, l) in plan.split('\n').enumerate() {
        for (i, _) in l.match_indices("GATE-") {
            if l[..i]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-')
            {
                continue;
            }
            let raw: String = l[i..]
                .chars()
                .take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '-')
                .collect();
            let id = raw.trim_end_matches('-');
            if id.len() <= 5 {
                continue;
            }
            let family = raw.ends_with('-') && l[i + raw.len()..].starts_with('*');
            let (name, defined) = if family {
                let prefix = format!("{id}-");
                (
                    format!("{id}-*"),
                    known.iter().any(|k| k.starts_with(&prefix)),
                )
            } else {
                (id.to_string(), known.contains(id))
            };
            if defined || !reported.insert(name.clone()) {
                continue;
            }
            out.push(if family {
                format!(
                    "plan line {}: {name} names no gate in the gate register",
                    n + 1
                )
            } else {
                format!("plan line {}: {name} is not in the gate register", n + 1)
            });
        }
    }
    out
}

// ---- the ids the other registries define ------------------------------------------------------------------

/// The ids each registry defines.
#[derive(Debug, Clone, Default)]
pub struct Defined {
    pub refusals: BTreeSet<u16>,
    pub ka: BTreeSet<String>,
    pub beads: BTreeSet<String>,
}

/// Share the §57 table boundary between the id inventory and the bootstrap check.
fn task_rows(plan: &str) -> impl Iterator<Item = (&str, &str)> {
    let mut inside = false;
    plan.lines().filter_map(move |line| {
        if line.starts_with("## ") {
            inside = line.starts_with("## 57.");
            return None;
        }
        if !inside {
            return None;
        }
        let (id, rest) = line.strip_prefix("| ")?.split_once(" |")?;
        id.starts_with("BD-").then_some((id.trim(), rest.trim()))
    })
}

/// The beads §57's table defines: the first cell of each `| BD-… |` row under `## 57.`.
pub fn beads(plan: &str) -> BTreeSet<String> {
    task_rows(plan).map(|(id, _)| id.to_owned()).collect()
}

fn word_start(l: &str, i: usize) -> bool {
    l[..i]
        .chars()
        .next_back()
        .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '-'))
}

/// `n` ASCII digits at the start of `s`, then an optional lowercase letter when `letter`; nothing alphanumeric may
/// follow. Returns the id's tail (digits and letter).
fn tail(s: &str, n: usize, letter: bool) -> Option<&str> {
    let b = s.as_bytes();
    if b.len() < n || !b[..n].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let mut end = n;
    if letter && b.get(n).is_some_and(u8::is_ascii_lowercase) {
        end += 1;
    }
    if b.get(end).is_some_and(u8::is_ascii_alphanumeric) {
        return None;
    }
    Some(&s[..end])
}

/// Every refusal code, KA row and bead the plan names that its registry lacks, once each, with its first line.
pub fn undefined(plan: &str, defined: &Defined) -> Vec<String> {
    let mut out = Vec::new();
    let mut reported = BTreeSet::new();
    let mut report = |n: usize, id: String, registry: &str| {
        if reported.insert(id.clone()) {
            out.push(format!("plan line {}: {id} is not in {registry}", n + 1));
        }
    };
    for (n, l) in plan.split('\n').enumerate() {
        for (i, _) in l.match_indices("REF-") {
            let fwaste = l[..i].ends_with("FWASTE-") && word_start(l, i - "FWASTE-".len());
            if !(word_start(l, i) || fwaste) {
                continue;
            }
            if let Some(code) = tail(&l[i + 4..], 3, false)
                && let Ok(c) = code.parse::<u16>()
                && !defined.refusals.contains(&c)
            {
                report(
                    n,
                    format!("REF-{code}"),
                    "the refusal registry (registries/refusals.toml)",
                );
            }
        }
        for (i, _) in l.match_indices("KA-") {
            if !word_start(l, i) {
                continue;
            }
            let rest = &l[i + 3..];
            let rest = rest.strip_prefix("WST-").unwrap_or(rest);
            if let Some(t) = tail(rest, 2, true) {
                let id = format!("KA-WST-{t}");
                if !defined.ka.contains(&id) {
                    report(n, id, "the known-answer register (registries/ka.toml)");
                }
            }
        }
        for (i, _) in l.match_indices("BD-") {
            if !word_start(l, i) {
                continue;
            }
            if let Some(t) = tail(&l[i + 3..], 3, true) {
                let id = format!("BD-{t}");
                if !defined.beads.contains(&id) {
                    report(n, id, "the §57 bead table");
                }
            }
        }
    }
    out
}

// ---- Appendix K -----------------------------------------------------------------------------------------------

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

// ---- the check --------------------------------------------------------------------------------------------------

/// The plan `fwaste-verify plan check` reads unless `--plan` names another, relative to the working directory.
pub const PLAN_FILE: &str = "COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md";
/// The verb's id in its envelope.
pub const PLAN_VERB: &str = "verify.plan.check";

/// One finding: the arm it fails and what it found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// `register` (a §51 row, §57 bootstrap tasks, a compiled table or Appendix K) or `undefined` (FWASTE-REF-541); `gate-class` or
    /// `milestone` (FWASTE-REF-540).
    pub arm: &'static str,
    pub detail: String,
}

/// What the check read, and what it found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanReport {
    pub gate_rows: usize,
    pub refusal_codes: usize,
    pub ka_rows: usize,
    pub beads: usize,
    pub findings: Vec<Finding>,
}

impl PlanReport {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "kind": "report",
            "report": "plan",
            "gate_rows": self.gate_rows,
            "refusal_codes": self.refusal_codes,
            "ka_rows": self.ka_rows,
            "beads": self.beads,
            "bootstrap_tasks": BOOTSTRAP_TASKS,
            "scenario_commands": scenarios::inventory(),
            "scenarios_without_steps": scenarios::unmatched(),
            "findings": self
                .findings
                .iter()
                .map(|f| serde_json::json!({"arm": f.arm, "detail": f.detail}))
                .collect::<Vec<_>>(),
        })
    }
}

fn from_def(d: &fwaste_core::gates::GateDef) -> Gate {
    Gate {
        id: d.id.to_string(),
        arm: d.arm.map(str::to_string),
        group: d.group.to_string(),
        section: d.section.to_string(),
        class: d.class.to_string(),
        rung: d.rung.to_string(),
        milestone: d.milestone.to_string(),
        pass: d.pass.to_string(),
        fail: d.fail.to_string(),
    }
}

fn row_name(g: &Gate) -> String {
    match &g.arm {
        Some(a) => format!("{} ({a})", g.id),
        None => g.id.clone(),
    }
}

/// The milestones a row's on-fail column says it blocks (`Blocks M0`, `Blocks Week 1`, `Blocks M1.5`).
fn blocked(fail: &str) -> Vec<&'static str> {
    let mut out = Vec::new();
    for (i, _) in fail.match_indices("Blocks ") {
        let rest = &fail[i + "Blocks ".len()..];
        if let Some(m) = MILESTONES
            .iter()
            .filter(|m| {
                rest.starts_with(**m) && !rest[m.len()..].starts_with(|c: char| c.is_ascii_digit())
            })
            .max_by_key(|m| m.len())
        {
            out.push(*m);
        }
    }
    out
}

fn rank(milestone: &str) -> usize {
    MILESTONES
        .iter()
        .position(|m| *m == milestone)
        .unwrap_or(usize::MAX)
}

/// The first field in which two rows differ.
fn first_difference(a: &Gate, b: &Gate) -> Option<&'static str> {
    [
        ("id", a.id == b.id),
        ("arm", a.arm == b.arm),
        ("group", a.group == b.group),
        ("section", a.section == b.section),
        ("class", a.class == b.class),
        ("rung", a.rung == b.rung),
        ("milestone", a.milestone == b.milestone),
        ("pass", a.pass == b.pass),
        ("fail", a.fail == b.fail),
    ]
    .into_iter()
    .find(|(_, same)| !same)
    .map(|(field, _)| field)
}

/// Read §55.3's deadline sentence, including a shared deadline for several
/// named tasks. A mention in another section cannot establish a deadline.
fn check_early_exits(plan: &str, register: &[Gate], findings: &mut Vec<Finding>) {
    let rule = plan
        .lines()
        .skip_while(|l| !l.starts_with("### 55.3 "))
        .skip(1)
        .take_while(|l| !l.starts_with('#'))
        .skip_while(|l| !l.starts_with("- A gate's milestone"))
        .take_while(|l| !l.is_empty())
        .flat_map(str::split_whitespace)
        .collect::<Vec<_>>();
    let mut found = Vec::new();
    let mut pending = Vec::new();
    for w in rule.windows(3) {
        if w[0].starts_with("BD-") {
            pending.push((w[0], w[1].trim_matches(['(', ')', ','])));
        }
        if matches!(w[0], "pass" | "passes") && w[1] == "by" {
            let due = w[2].trim_end_matches([',', '.']);
            found.extend(pending.drain(..).map(|(b, g)| (b, g, due)));
        }
    }
    found.sort_unstable();
    if !pending.is_empty() || found != EARLY_EXITS {
        findings.push(Finding {
            arm: "milestone",
            detail: format!("§55.3 early exits {found:?} with undated {pending:?} differ from the compiled deadlines {EARLY_EXITS:?}"),
        });
    }
    for (_, id, due) in EARLY_EXITS {
        let rows: Vec<_> = register.iter().filter(|g| g.id == id).collect();
        if !matches!(rows.as_slice(), [g] if g.class == "exit" && g.arm.is_none() && rank(due) < rank(&g.milestone))
        {
            findings.push(Finding {
                arm: "milestone",
                detail: format!(
                    "§55.3 requires {id} by {due} and one later whole-gate exit in §51"
                ),
            });
        }
    }
}

/// Check `plan`: its §51 register against the compiled one, every row that blocks a milestone against that
/// milestone, and every id it names against the registry that defines it. When §51 does not parse, the compiled
/// register stands in for it to check gate references.
pub fn check(plan: &str) -> PlanReport {
    let mut findings = Vec::new();
    let compiled: Vec<Gate> = fwaste_core::gates::GATES.iter().map(from_def).collect();
    let register = match extract(plan) {
        Ok(gates) => {
            if gates.len() != compiled.len() {
                findings.push(Finding {
                    arm: "register",
                    detail: format!(
                        "§51 has {} gate rows and the compiled register {}: regenerate it from the plan",
                        gates.len(),
                        compiled.len()
                    ),
                });
            }
            for (p, c) in gates.iter().zip(&compiled) {
                if let Some(field) = first_difference(p, c) {
                    findings.push(Finding {
                        arm: "register",
                        detail: format!(
                            "{}: the compiled register's {field} is not §51's: regenerate it from the plan",
                            row_name(p)
                        ),
                    });
                }
            }
            gates
        }
        Err(errs) => {
            for detail in errs {
                let arm = if detail.contains("(ADR-VER-08)") {
                    "gate-class"
                } else {
                    "register"
                };
                findings.push(Finding { arm, detail });
            }
            compiled
        }
    };
    check_early_exits(plan, &register, &mut findings);
    for detail in [bootstrap::check(plan), scenarios::check(plan)]
        .into_iter()
        .filter_map(Result::err)
    {
        findings.push(Finding {
            arm: "register",
            detail,
        });
    }
    // §55.3 and FWASTE-REF-540: a row that blocks a milestone is an `exit` gate (ADR-VER-08: a cap gate never blocks
    // its milestone, and a review or monitor entry is never its prerequisite) due by that milestone.
    for g in &register {
        for m in blocked(&g.fail) {
            let why = if g.class != "exit" {
                format!(
                    "its class is {}; only an exit gate blocks a milestone (ADR-VER-08)",
                    g.class
                )
            } else if rank(&g.milestone) > rank(m) {
                format!(
                    "it is scheduled for {}; a milestone exit cannot depend on a later gate",
                    g.milestone
                )
            } else {
                continue;
            };
            findings.push(Finding {
                arm: "milestone",
                detail: format!("{} blocks {m}, but {why}", row_name(g)),
            });
        }
    }
    for detail in undefined_references(plan, &register) {
        findings.push(Finding {
            arm: "undefined",
            detail,
        });
    }
    let ka = match appendix_k(plan) {
        Ok(bullets) => {
            integrity::check_appendix_k_revisions(&bullets, &mut findings);
            bullets
                .into_iter()
                .filter(Bullet::is_row)
                .map(|b| b.heading)
                .collect()
        }
        Err(e) => {
            findings.push(Finding {
                arm: "register",
                detail: format!("Appendix K: {e}"),
            });
            BTreeSet::new()
        }
    };
    integrity::check_appendix_d_formulas(plan, &mut findings);
    integrity::check_task_dependencies(plan, &register, &mut findings);
    let defined = Defined {
        refusals: fwaste_core::registry::REFUSALS
            .iter()
            .map(|r| r.code)
            .collect(),
        ka,
        beads: beads(plan),
    };
    for detail in undefined(plan, &defined) {
        findings.push(Finding {
            arm: "undefined",
            detail,
        });
    }
    PlanReport {
        gate_rows: register.len(),
        refusal_codes: defined.refusals.len(),
        ka_rows: defined.ka.len(),
        beads: defined.beads.len(),
        findings,
    }
}

#[cfg(test)]
mod gate_tests {
    use super::*;

    #[test]
    fn milestone_tokens_stand_as_words() {
        assert_eq!(word_milestone("M0 arm").as_deref(), Some("M0"));
        assert_eq!(word_milestone("M1.5 arm").as_deref(), Some("M1.5"));
        assert_eq!(word_milestone("dry run"), None);
        assert_eq!(word_milestone("XM1 arm"), None);
        assert_eq!(word_milestone("M10"), None);
        assert_eq!(
            milestone_before("M1 dry run; M2 exit; F5", "dry run", false).as_deref(),
            Some("M1")
        );
        assert_eq!(
            milestone_before("M1 dry run; M2 exit; F5", "exit", true).as_deref(),
            Some("M2")
        );
        assert_eq!(milestone_before("M2 exits", "exit", true), None);
    }
}

#[cfg(test)]
mod ref_tests {
    use super::*;

    #[test]
    fn ids_are_read_where_they_start_a_word() {
        let d = Defined {
            refusals: [536].into(),
            ka: ["KA-WST-61b".to_string()].into(),
            beads: ["BD-008".to_string()].into(),
        };
        let text = "REF-536, FWASTE-REF-536, KA-61b, KA-WST-61b and BD-008 are defined.\n\
                    XREF-999, SUBD-999, BKA-99, REF-5000, KA-6, BD-08 and KA-WST-… are not ids.\n\
                    FWASTE-REF-901 and KA-WST-62 and KA-62c and BD-999z and REF-490–497 are undefined.";
        let found = undefined(text, &d);
        assert_eq!(
            found,
            [
                "plan line 3: REF-901 is not in the refusal registry (registries/refusals.toml)",
                "plan line 3: REF-490 is not in the refusal registry (registries/refusals.toml)",
                "plan line 3: KA-WST-62 is not in the known-answer register (registries/ka.toml)",
                "plan line 3: KA-WST-62c is not in the known-answer register (registries/ka.toml)",
                "plan line 3: BD-999z is not in the §57 bead table",
            ]
        );
    }

    #[test]
    fn beads_come_from_the_section_57_table_only() {
        let plan = "| BD-001 | early |\n## 57. Bead table\n| BD-002 | x | — | y |\n| --- |\n## 58. Next\n| BD-003 | z |\n";
        assert_eq!(beads(plan), ["BD-002".to_string()].into());
    }
}
