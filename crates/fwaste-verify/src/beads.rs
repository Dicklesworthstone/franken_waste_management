//! `fwaste-verify beads audit` (BD-022; ADR-VER-05, GATE-VERIFY-02; plan §50.2): every closed bead cites evidence
//! that checks offline, and a self-written PASS never counts (PM-8).
//!
//! The input is the tracker's export (`.beads/issues.jsonl`, one JSON object per line) and the repository root the
//! bootstrap bundles sit under. A closed task is judged by what its close reason cites:
//! - **`gate_record:sha256:<hex>`**, a record id (`digest("gate_record", record.json)`, as `fwaste-verify record`
//!   prints it). With `--records <dir> --trust <file>`, the record is found among the directories under `<dir>` and
//!   checked by [`crate::gates::verify_registered`] at the checkout it names, so it must also agree with the gate
//!   register. Cited passes must cover every gate arm and known answer on one checkout, dependency
//!   lock and toolchain. For each command and arm, only passes at the latest verified instant count,
//!   and any tied non-pass withholds credit. Supply the complete directory, including failed runs.
//!   One known answer never stands in for its gate. A `pass_self_verified` result never counts.
//!   With `--plans`, every closed task must also match the plans approved by the caller. This
//!   stricter check accepts no provisional bundles and requires one build across those tasks.
//! - **Scenario commands** (§57.22) belong to one named task. Require the approved
//!   command, signed inputs, complete ordered steps and its verified prerequisites.
//!   A pass on the underlying gate cannot replace the scenario or vice versa.
//! - **`evidence/bootstrap/BD-xxx/`**, a provisional bundle. Until BD-028 and BD-021 close,
//!   a task in the compiled §57 bootstrap set can cite its own bundle. Its manifest must cover
//!   the command, source revision and ADR-VER-04 step log for this task. It is listed as awaiting
//!   its `GateRecord`, and M0 cannot close until it has one. With `--records`, it falls when the
//!   runner's latest record of a check the bead closes on is not a pass.
//! - Anything else is unsupported.
//!
//! A closed epic needs at least one child and evidence for every child. Each declared blocking dependency
//! needs its own supported closure in the export. The audit exits 0 when every closure stands and 8 with
//! FWASTE-REF-537 otherwise, naming each unsupported closure and why. It changes nothing: reopening a listed bead is
//! the tracker's job (`br reopen <id>`).
//!
//! Does not claim: that a bootstrap bundle's tests ran as logged (its log is the author's; the `GateRecord` rerun is
//! the check), that a bundle holds no file beyond its manifest, or that a record's checkout is the commit the bead's
//! work landed in.

use crate::e2e::scenarios::{REVIEWED, Scenario};
use crate::gates::history::History;
use crate::gates::{RecordReport, Trust};
use crate::{VerifyError, refusal};
use fwaste_core::gates::GateDef;
use fwaste_core::refusal::RefCode;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;

mod bootstrap;
mod links;
mod plans;
mod records;
pub use bootstrap::check_bundle;
use records::RecordIndex;

pub const VERB: &str = "verify.beads.audit";
/// The generator's marker. It cannot grant eligibility on its own.
pub const BOOTSTRAP_CLAUSE: &str = "**Bootstrap closure (ADR-VER-05";
/// Where bootstrap bundles live, relative to the repository root.
pub const BOOTSTRAP_DIR: &str = "evidence/bootstrap";
/// How a close reason cites a gate record.
pub const RECORD_CITE: &str = "gate_record:";
/// The files every bootstrap manifest lists.
pub const BUNDLE_REQUIRED: [&str; 3] = ["command.txt", "source_revision.txt", "e2e.jsonl"];
/// The known-answer register, for expanding `60–66` and naming an id that is not in it.
const KA_REGISTER: &str = include_str!("../../../registries/ka.toml");

/// How one closure stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// Current, passing records on one build for every required check: `(check, record id)`.
    Record {
        checkout: String,
        closure: String,
        toolchain: String,
        records: Vec<(String, String)>,
    },
    /// A verified bootstrap bundle: provisional until its `GateRecord` exists.
    Bootstrap {
        bundle: String,
        files: usize,
        revision: Option<String>,
    },
    /// A closed epic with supported child closures.
    Epic { children: usize },
    /// A verified record whose result is `pass_self_verified`: recorded, never counted.
    PassSelfVerified { record: String },
    /// Anything else, and why.
    Unsupported { why: String },
}

impl Standing {
    pub fn stands(&self) -> bool {
        matches!(
            self,
            Standing::Record { .. } | Standing::Bootstrap { .. } | Standing::Epic { .. }
        )
    }
}

/// One closed bead and its standing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Audited {
    pub id: String,
    /// The plan id its title starts with (`BD-021`), if any.
    pub plan_id: Option<String>,
    pub standing: Standing,
}

/// What one audit found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Audit {
    /// Beads in the export.
    pub beads: usize,
    /// Every closed bead, in export order.
    pub closed: Vec<Audited>,
}

impl Audit {
    pub fn unsupported(&self) -> Vec<&Audited> {
        self.closed
            .iter()
            .filter(|a| !a.standing.stands())
            .collect()
    }

    pub fn to_json(&self) -> Value {
        let closures: Vec<Value> = self
            .closed
            .iter()
            .map(|a| {
                let mut v = match &a.standing {
                    Standing::Record { checkout, closure, toolchain, records } => {
                        let records: Vec<Value> = records
                            .iter()
                            .map(|(check, id)| json!({"check": check, "record": id}))
                            .collect();
                        json!({"standing": "record", "checkout": checkout, "closure": closure,
                               "toolchain": toolchain, "records": records})
                    }
                    Standing::Bootstrap {
                        bundle,
                        files,
                        revision,
                    } => json!({"standing": "bootstrap", "bundle": bundle, "files": files, "revision": revision}),
                    Standing::Epic { children } => {
                        json!({"standing": "epic", "children": children})
                    }
                    Standing::PassSelfVerified { record } => {
                        json!({"standing": "pass_self_verified", "record": record})
                    }
                    Standing::Unsupported { why } => json!({"standing": "unsupported", "why": why}),
                };
                v["id"] = json!(a.id);
                v["plan_id"] = json!(a.plan_id);
                v
            })
            .collect();
        let awaiting: Vec<&str> = self
            .closed
            .iter()
            .filter(|a| matches!(a.standing, Standing::Bootstrap { .. }))
            .map(|a| a.plan_id.as_deref().unwrap_or(a.id.as_str()))
            .collect();
        json!({
            "kind": "report",
            "report": "beads_audit",
            "beads": self.beads,
            "closed": self.closed.len(),
            "standing": self.closed.iter().filter(|a| a.standing.stands()).count(),
            "unsupported": self.unsupported().iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
            "awaiting_gate_record": awaiting,
            "closures": closures,
        })
    }
}

/// The records directory and the operator's trust file a record citation is checked against.
#[derive(Debug, Clone, Copy)]
pub struct Records<'a> {
    pub dir: &'a Path,
    pub trust: &'a Trust,
}

struct Bead {
    id: String,
    title: String,
    status: String,
    epic: bool,
    description: String,
    close_reason: String,
    parent: Option<String>,
    blockers: BTreeSet<String>,
}

fn text(o: &Value, key: &str) -> String {
    o.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}

fn parse(issues: &Path) -> Result<Vec<Bead>, VerifyError> {
    let bytes = std::fs::read(issues)
        .map_err(|e| VerifyError::Usage(format!("{}: {e}", issues.display())))?;
    let body = String::from_utf8(bytes)
        .map_err(|_| VerifyError::Usage(format!("{} is not UTF-8", issues.display())))?;
    let mut out = Vec::new();
    let mut ids = BTreeSet::new();
    for (n, line) in body.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let o: Value = fwaste_wire::canonical::from_strict_json(line.as_bytes()).map_err(|e| {
            VerifyError::Usage(format!("{}:{}: not a bead: {e}", issues.display(), n + 1))
        })?;
        let id = text(&o, "id");
        let status = text(&o, "status");
        if id.is_empty() || status.is_empty() {
            return Err(VerifyError::Usage(format!(
                "{}:{}: a bead needs an id and a status",
                issues.display(),
                n + 1
            )));
        }
        if !ids.insert(id.clone()) {
            return Err(VerifyError::Usage(format!(
                "{}:{}: duplicate bead id {id}",
                issues.display(),
                n + 1
            )));
        }
        let (parent, blockers) = links::read(&o, &id)?;
        out.push(Bead {
            id,
            title: text(&o, "title"),
            epic: text(&o, "issue_type") == "epic",
            status,
            description: text(&o, "description"),
            close_reason: text(&o, "close_reason"),
            parent,
            blockers,
        });
    }
    Ok(out)
}

/// `BD-021` from `BD-021 fwaste-verify (…)`.
fn plan_id(title: &str) -> Option<String> {
    let first = title.split_whitespace().next()?;
    let rest = first.strip_prefix("BD-")?;
    (rest.starts_with(|c: char| c.is_ascii_digit())
        && rest.bytes().all(|b| b.is_ascii_alphanumeric()))
    .then(|| first.to_string())
}

/// One check a bead closes on.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Check {
    Gate(&'static GateDef),
    Ka(&'static str),
    Scenario(&'static Scenario),
}

impl Check {
    fn name(&self) -> String {
        match self {
            Check::Gate(g) => match g.arm {
                Some(arm) => format!("{} ({arm})", g.id),
                None => g.id.to_string(),
            },
            Check::Ka(id) => (*id).to_string(),
            Check::Scenario(s) => s.command.to_string(),
        }
    }

    /// A run of the whole gate at this arm's milestone, or of exactly this known answer.
    fn is_run_by(&self, r: &RecordReport) -> bool {
        let command = r.field("command");
        match self {
            Check::Gate(g) => {
                r.field("gate") == g.id
                    && r.field("class") == g.class
                    && r.field("rung") == g.rung
                    && r.field("milestone") == g.milestone
                    && command.strip_prefix("gate:") == Some(g.id)
            }
            Check::Ka(id) => command.strip_prefix("ka:") == Some(*id),
            Check::Scenario(s) => {
                command == s.command
                    && r.field("gate") == s.gate
                    && r.field("milestone") == s.milestone
            }
        }
    }
}
/// Consume only the number and optional letter, keeping the remaining list.
fn ka_number(s: &str) -> Option<((u32, &str), &str)> {
    let digits = s.bytes().take_while(u8::is_ascii_digit).count();
    let letters = s[digits..]
        .bytes()
        .take_while(u8::is_ascii_lowercase)
        .count();
    let rest = &s[digits + letters..];
    if letters > 1 || rest.starts_with(|c: char| c.is_ascii_alphanumeric()) {
        return None;
    }
    Some((
        (s[..digits].parse().ok()?, &s[digits..digits + letters]),
        rest,
    ))
}

fn range_end(s: &str) -> Option<&str> {
    s.strip_prefix('–')
        .or_else(|| s.strip_prefix(".."))
        .or_else(|| {
            s.strip_prefix('-')
                .filter(|t| t.starts_with(|c: char| c.is_ascii_digit()))
        })
}

/// Expand each item once, in first mention order. Number ranges include
/// the lettered cases at either end. A lone number names its base case.
fn known_answers(line: &str) -> Result<Vec<&'static str>, String> {
    let register: Vec<_> = KA_REGISTER
        .lines()
        .filter_map(|l| {
            let id = l.strip_prefix("id = \"")?.strip_suffix('"')?;
            let (number, "") = ka_number(id.strip_prefix("KA-WST-")?)? else {
                return None;
            };
            Some((number, id))
        })
        .collect();
    let lookup = |text| {
        let (key, rest) =
            ka_number(text).ok_or("expected a known-answer number and optional letter")?;
        let Some(i) = register.iter().position(|&(row, _)| row == key) else {
            return Err(format!(
                "KA {}{} is not in registries/ka.toml",
                key.0, key.1
            ));
        };
        Ok((i, rest))
    };
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for (at, _) in line.match_indices("KA-") {
        let mut rest = &line[at + 3..];
        rest = rest.strip_prefix("WST-").unwrap_or(rest);
        while rest.starts_with(|c: char| c.is_ascii_digit()) {
            let (start, tail) = lookup(rest)?;
            let mut last = start;
            rest = tail;
            if let Some(bound) = range_end(tail) {
                let (end, after) = lookup(bound)?;
                let (number, letter) = register[end].0;
                last = end;
                if letter.is_empty() {
                    while register
                        .get(last + 1)
                        .is_some_and(|&((n, _), _)| n == number)
                    {
                        last += 1;
                    }
                }
                if last < start || range_end(after).is_some() {
                    return Err("expected a single ascending known-answer range".into());
                }
                rest = after;
            }
            for &(_, id) in &register[start..=last] {
                if seen.insert(id) {
                    out.push(id);
                }
            }
            let Some(next) = ["/", ", and ", ", ", " and "]
                .iter()
                .find_map(|sep| rest.strip_prefix(sep))
            else {
                break;
            };
            rest = next;
        }
    }
    Ok(out)
}

/// Legacy descriptions without a compiled route. Never grant a scenario or
/// a dated filing through a gate mentioned in an editable description.
fn closes_on(description: &str) -> Result<Vec<Check>, String> {
    let line = description
        .split_once("## Done when")
        .and_then(|(_, rest)| rest.lines().skip(1).find(|l| !l.trim().is_empty()))
        .unwrap_or("");
    let mut out: Vec<Check> = Vec::new();
    let starts: Vec<usize> = line.match_indices("GATE-").map(|(i, _)| i).collect();
    for (k, &at) in starts.iter().enumerate() {
        let text = &line[at..starts.get(k + 1).copied().unwrap_or(line.len())];
        let end = text
            .find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-'))
            .unwrap_or(text.len());
        let (id, detail) = (text[..end].trim_end_matches('-'), &text[end..]);
        let words: BTreeSet<&str> = detail
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '.'))
            .map(|w| w.trim_matches('.'))
            .collect();
        let rows: Vec<&'static GateDef> = fwaste_core::gates::rows(id).collect();
        let named: Vec<_> = rows
            .iter()
            .filter(|g| {
                rows.len() == 1
                    || words.contains(g.milestone)
                    || g.arm.is_some_and(|a| detail.contains(a))
            })
            .collect();
        match named[..] {
            [g] => out.push(Check::Gate(g)),
            _ if rows.is_empty() => {
                return Err(format!("{id} is not in the gate register"));
            }
            _ => {
                let arms: Vec<_> = rows.iter().filter_map(|g| g.arm).collect();
                return Err(format!("{id} does not say which arm: {}", arms.join(", ")));
            }
        }
    }
    out.extend(known_answers(line)?.into_iter().map(Check::Ka));
    let mut seen = BTreeSet::new();
    out.retain(|c| seen.insert(c.name()));
    if out.is_empty() {
        return Err("it closes on no registered gate or known answer".into());
    }
    Ok(out)
}

/// The record ids a close reason cites (`gate_record:sha256:<hex>`).
fn cited_records(reason: &str) -> Vec<String> {
    reason
        .match_indices(RECORD_CITE)
        .filter_map(|(i, _)| {
            let d = reason.get(i + RECORD_CITE.len()..i + RECORD_CITE.len() + 71)?;
            crate::is_digest(d).then(|| d.to_string())
        })
        .collect()
}

/// The bundle names a close reason cites (`evidence/bootstrap/<name>/`).
fn cited_bundles(reason: &str) -> Vec<String> {
    let prefix = format!("{BOOTSTRAP_DIR}/");
    reason
        .match_indices(&prefix)
        .map(|(i, _)| {
            reason[i + prefix.len()..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
                .collect::<String>()
        })
        .filter(|n| !n.is_empty())
        .collect()
}

/// Audit every closed bead in `issues`, reading bootstrap bundles under `root` and, when given, gate records.
pub fn audit(issues: &Path, root: &Path, records: Option<Records>) -> Result<Audit, VerifyError> {
    audit_with_plans(issues, root, records, None)
}

pub(crate) fn audit_with_plans(
    issues: &Path,
    root: &Path,
    records: Option<Records>,
    plan_file: Option<&Path>,
) -> Result<Audit, VerifyError> {
    let beads = parse(issues)?;
    if plan_file.is_some() && records.is_none() {
        return Err(VerifyError::Usage(
            "--plans requires --records and --trust".into(),
        ));
    }
    let selected = plan_file
        .map(|file| plans::read(file, &beads))
        .transpose()?;
    let history = match records {
        Some(r) => History::read(r.dir, r.trust)?,
        None => History::default(),
    };
    let index = RecordIndex::new(&history);
    let expired = bootstrap::expired(&beads);
    let mut closed = Vec::new();
    for b in beads.iter().filter(|b| b.status == "closed") {
        let standing = if b.epic {
            let children: Vec<&Bead> = beads
                .iter()
                .filter(|c| c.parent.as_deref() == Some(b.id.as_str()))
                .collect();
            let open: Vec<&str> = children
                .iter()
                .filter(|c| c.status != "closed")
                .map(|c| c.id.as_str())
                .collect();
            if children.is_empty() {
                Standing::Unsupported {
                    why: "an epic closed with no children".into(),
                }
            } else if open.is_empty() {
                Standing::Epic {
                    children: children.len(),
                }
            } else {
                Standing::Unsupported {
                    why: format!("an epic closed with open children: {}", open.join(", ")),
                }
            }
        } else if let Some(plans) = &selected {
            let checks = plans::requirements(b, true);
            let id = plan_id(&b.title).unwrap_or_default();
            let ids = cited_records(&b.close_reason);
            match plans.get(&id) {
                Some(pins) => index.judge(&ids, &checks, records.map(|r| r.dir), Some(pins)),
                None => Standing::Unsupported {
                    why: format!("no approved plans supplied for {id}"),
                },
            }
        } else {
            let checks = plans::requirements(b, false);
            let mut tried = Vec::new();
            let mut found = None;
            let cited = cited_records(&b.close_reason);
            if !cited.is_empty() {
                let s = index.judge(&cited, &checks, records.map(|r| r.dir), None);
                if s.stands() {
                    found = Some(s);
                } else {
                    tried.push(s);
                }
            }
            if found.is_none() {
                let rerun = checks.as_ref().ok().and_then(|c| index.failed_rerun(c));
                for name in cited_bundles(&b.close_reason) {
                    let s = match &rerun {
                        Some(why) => Standing::Unsupported { why: why.clone() },
                        None => bootstrap::judge(&name, b, root, expired),
                    };
                    if s.stands() {
                        found = Some(s);
                        break;
                    }
                    tried.push(s);
                }
            }
            match found {
                Some(s) => s,
                // A self-verified pass is reported as such, ahead of other failures.
                None => match tried
                    .iter()
                    .find(|s| matches!(s, Standing::PassSelfVerified { .. }))
                {
                    Some(s) => s.clone(),
                    None if tried.is_empty() => Standing::Unsupported {
                        why: format!(
                            "the close reason cites no {RECORD_CITE}<id> and no {BOOTSTRAP_DIR}/<bead>/ bundle"
                        ),
                    },
                    None => Standing::Unsupported {
                        why: tried
                            .iter()
                            .map(|s| match s {
                                Standing::Unsupported { why } => why.clone(),
                                other => format!("{other:?}"),
                            })
                            .collect::<Vec<_>>()
                            .join("; "),
                    },
                },
            }
        };
        closed.push(Audited {
            id: b.id.clone(),
            plan_id: plan_id(&b.title),
            standing,
        });
    }
    if selected.is_some() {
        plans::require_one_build(&mut closed);
        plans::require_prerequisites(&mut closed);
    }
    links::require(&beads, &mut closed, selected.is_some());
    Ok(Audit {
        beads: beads.len(),
        closed,
    })
}

/// The audit as an outcome: the report when every closure stands, FWASTE-REF-537 naming each one that does not.
pub fn outcome(audit: &Audit) -> Result<Value, VerifyError> {
    let bad = audit.unsupported();
    if bad.is_empty() {
        return Ok(audit.to_json());
    }
    let evidence = bad
        .iter()
        .map(|a| {
            let why = match &a.standing {
                Standing::PassSelfVerified { record } => {
                    format!("record {record} is pass_self_verified, which never counts (PM-8)")
                }
                Standing::Unsupported { why } => why.clone(),
                other => format!("{other:?}"),
            };
            format!("{} {}: {why}", a.id, a.plan_id.as_deref().unwrap_or("-"))
        })
        .collect();
    Err(VerifyError::Refused(refusal(
        RefCode::Ref537,
        format!(
            "{} of {} closed beads have no evidence that counts; reopen them (br reopen <id>) or cite a record",
            bad.len(),
            audit.closed.len()
        ),
        evidence,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(line: &str) -> Vec<String> {
        let text = format!("## Done when (closing evidence)\n{line}\n");
        let checks = closes_on(&text).unwrap_or_else(|e| panic!("{line}: {e}"));
        checks.iter().map(Check::name).collect()
    }

    #[test]
    fn ranges_are_complete_and_stable_on_the_compiled_route() {
        let range = known_answers("KA-60–66").unwrap();
        assert_eq!(range.len(), 11);
        for other in [
            "KA-WST-60..66",
            "KA-60-66",
            "KA-60–64, 64–66 and KA-61b",
            "KA-60/61/61b/61c, 62, 63, 64, 64b, 64c, 65 and 66",
        ] {
            assert_eq!(known_answers(other).unwrap(), range, "{other}");
        }
        assert_eq!(known_answers("KA-64").unwrap(), ["KA-WST-64"]);
        assert_eq!(
            known_answers("KA-64b–64c").unwrap(),
            ["KA-WST-64b", "KA-WST-64c"]
        );
        assert_eq!(
            known_answers("KA-92 and KA-76 and KA-92").unwrap(),
            ["KA-WST-92", "KA-WST-76"]
        );
        for text in [
            "KA-66–60",
            "KA-60–",
            "KA-60–9999999",
            "KA-60–61d",
            "KA-60–61b2",
            "KA-60–61–62",
            "KA-78–80",
            "KA-60–79",
            "KA-64cc",
            "KA-60..",
        ] {
            assert!(known_answers(text).is_err(), "{text}");
        }
        // Check every contiguous range of the installation suite against
        // the independently enumerated single identifiers above.
        for first in 60..=66 {
            for last in first..=66 {
                let want: Vec<_> = range
                    .iter()
                    .copied()
                    .filter(|id| {
                        let n = id[7..9].parse::<u32>().unwrap();
                        (first..=last).contains(&n)
                    })
                    .collect();
                assert_eq!(known_answers(&format!("KA-{first}–{last}")).unwrap(), want);
            }
        }
    }

    /// Closing lines copied from the tracker, with every check each one asks for.
    #[test]
    fn closing_lines_expand_to_every_check() {
        assert_eq!(
            names("KA-01/02/03, 60–66, 76 and 92 run; REF-538 test (§57.12)"),
            [
                "01", "02", "03", "60", "61", "61b", "61c", "62", "63", "64", "64b", "64c", "65",
                "66", "76", "92"
            ]
            .map(|n| format!("KA-WST-{n}"))
        );
        for (line, want) in [
            (
                "KA-64/64b/64c/65 exact",
                &["KA-WST-64", "KA-WST-64b", "KA-WST-64c", "KA-WST-65"][..],
            ),
            (
                "GATE-TWIN-07; KA-63 and site residuals (§57.15)",
                &["GATE-TWIN-07", "KA-WST-63"],
            ),
            ("KA-92 and KA-76 reproduce", &["KA-WST-92", "KA-WST-76"]),
            (
                "GATE-MKT-01, M1 arm (KA-49)",
                &["GATE-MKT-01 (M1 arm)", "KA-WST-49"],
            ),
            (
                "GATE-TWIN-03 scoring (M2), under its own record",
                &["GATE-TWIN-03 (M2 scoring)"],
            ),
            (
                "GATE-TWIN-03 registration (M1.5), timestamped before the first TX or MI release after M0",
                &["GATE-TWIN-03 (registration)"],
            ),
            (
                "GATE-GYM-04 on OR-WST-06..08 (M1.5); GATE-GYM-05; GATE-GYM-06",
                &["GATE-GYM-04 (M1.5 arm)", "GATE-GYM-05", "GATE-GYM-06"],
            ),
            ("GATE-AGENT-01 (exit), re-scored", &["GATE-AGENT-01 (exit)"]),
            (
                "GATE-FIELD-02 checkpoints 1 and 2 recorded",
                &["GATE-FIELD-02 (checkpoints 1 and 2)"],
            ),
            (
                "GATE-CORE-02, GATE-CORE-03 including recovery",
                &["GATE-CORE-02", "GATE-CORE-03"],
            ),
        ] {
            assert_eq!(names(line), want, "{line}");
        }
        for (line, needle) in [
            ("", "no registered gate"),
            (
                "Fold CPU < 10% of gym; KAT-W1 exact locally",
                "no registered gate",
            ),
            ("GATE-NOPE-01", "not in the gate register"),
            ("GATE-TWIN-09 rights", "does not say which arm"),
        ] {
            let e = closes_on(&format!("## Done when\n{line}\n")).unwrap_err();
            assert!(e.contains(needle), "{line}: {e}");
        }
    }

    #[test]
    fn bd_002_never_borrows_bd_000s_gate_data_01() {
        let bd002 = Bead {
            id: "fw-94u.3".into(),
            title: "BD-002 Federal at-risk mirror run".into(),
            status: "closed".into(),
            epic: false,
            description: "## Done when (closing evidence)\nMirror run lands in the CAS and repeats weekly; the BD-000 manifest remains the GATE-DATA-01 record\n".into(),
            close_reason: String::new(),
            parent: None,
            blockers: BTreeSet::new(),
        };
        let err = plans::requirements(&bd002, false).unwrap_err();
        assert!(err.contains("weekly mirror run"), "{err}");
    }
}
