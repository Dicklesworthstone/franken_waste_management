//! `fwaste-verify beads audit` (BD-022; ADR-VER-05, GATE-VERIFY-02; plan §50.2): every closed bead cites evidence
//! that checks offline, and a self-written PASS never counts (PM-8).
//!
//! The input is the tracker's export (`.beads/issues.jsonl`, one JSON object per line) and the repository root the
//! bootstrap bundles sit under. A closed task is judged by what its close reason cites:
//! - **`gate_record:sha256:<hex>`**, a record id (`digest("gate_record", record.json)`, as `fwaste-verify record`
//!   prints it). With `--records <dir> --trust <file>`, the record is found among the directories under `<dir>` and
//!   checked by [`crate::gates::verify_registered`] at the checkout it names, so it must also agree with the gate
//!   register. The closure stands when passing records at one checkout cover every gate arm (`gate:<id>`) and every
//!   known answer (`ka:<id>`) the bead closes on. One known answer never stands in for its gate, records from two
//!   checkouts are never added together, and a `pass_self_verified` result never counts.
//! - **`evidence/bootstrap/BD-xxx/`**, a bootstrap bundle. It is accepted only for a bead whose own text grants the
//!   bootstrap route (ADR-VER-05 as amended), only when it is the bead's own bundle, and only when every line of its
//!   `MANIFEST.sha256` matches and the manifest lists `command.txt` and `source_revision.txt`. Such a closure is
//!   provisional: it is listed as awaiting its `GateRecord`, and M0 cannot close until it has one. With `--records`,
//!   it falls when the runner's latest record of a check the bead closes on is not a pass.
//! - Anything else is unsupported.
//!
//! A closed epic stands when it has children and every one is closed. The audit exits 0 when every closure stands and 8 with
//! FWASTE-REF-537 otherwise, naming each unsupported closure and why. It changes nothing: reopening a listed bead is
//! the tracker's job (`br reopen <id>`).
//!
//! Does not claim: that a bootstrap bundle's tests ran as logged (its log is the author's; the `GateRecord` rerun is
//! the check), that a bundle holds no file beyond its manifest, or that a record's checkout is the commit the bead's
//! work landed in.

use crate::gates::{self, RECORD, RECORD_KIND, Trust};
use crate::{VerifyError, digest, refusal};
use fwaste_core::gates::GateDef;
use fwaste_core::refusal::RefCode;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

pub const VERB: &str = "verify.beads.audit";
/// The bead text that grants the bootstrap route (the generator writes it into those beads only).
pub const BOOTSTRAP_CLAUSE: &str = "**Bootstrap closure (ADR-VER-05";
/// Where bootstrap bundles live, relative to the repository root.
pub const BOOTSTRAP_DIR: &str = "evidence/bootstrap";
/// How a close reason cites a gate record.
pub const RECORD_CITE: &str = "gate_record:";
/// The files every bootstrap manifest lists.
pub const BUNDLE_REQUIRED: [&str; 2] = ["command.txt", "source_revision.txt"];
/// The known-answer register, for expanding `60–66` and naming an id that is not in it.
const KA_REGISTER: &str = include_str!("../../../registries/ka.toml");

/// How one closure stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// Verified, passing records at one checkout for every check the bead closes on: `(check, record id)`.
    Record {
        checkout: String,
        records: Vec<(String, String)>,
    },
    /// A verified bootstrap bundle: provisional until its `GateRecord` exists.
    Bootstrap {
        bundle: String,
        files: usize,
        revision: Option<String>,
    },
    /// A closed epic whose children are all closed.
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
                    Standing::Record { checkout, records } => {
                        let records: Vec<Value> = records
                            .iter()
                            .map(|(check, id)| json!({"check": check, "record": id}))
                            .collect();
                        json!({"standing": "record", "checkout": checkout, "records": records})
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
    for (n, line) in body.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let o: Value = serde_json::from_str(line).map_err(|e| {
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
        let parent = o
            .get("dependencies")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find(|d| d.get("type").and_then(Value::as_str) == Some("parent-child"))
            .map(|d| text(d, "depends_on_id"));
        out.push(Bead {
            id,
            title: text(&o, "title"),
            epic: text(&o, "issue_type") == "epic",
            status,
            description: text(&o, "description"),
            close_reason: text(&o, "close_reason"),
            parent,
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
}

impl Check {
    fn name(&self) -> String {
        match self {
            Check::Gate(g) => match g.arm {
                Some(arm) => format!("{} ({arm})", g.id),
                None => g.id.to_string(),
            },
            Check::Ka(id) => (*id).to_string(),
        }
    }

    /// A run of the whole gate at this arm's milestone, or of exactly this known answer.
    fn is_run_by(&self, r: &Cited) -> bool {
        match self {
            Check::Gate(g) => {
                r.gate == g.id
                    && r.milestone == g.milestone
                    && r.command.strip_prefix("gate:") == Some(g.id)
            }
            Check::Ka(id) => r.command.strip_prefix("ka:") == Some(*id),
        }
    }
}

/// The number and letter of a known answer: `64b` is `(64, "b")`.
fn ka_number(s: &str) -> Option<(u32, &str)> {
    let digits = s.bytes().take_while(u8::is_ascii_digit).count();
    let letters = s[digits..]
        .bytes()
        .take_while(u8::is_ascii_lowercase)
        .count();
    (letters <= 1).then_some(())?;
    Some((s[..digits].parse().ok()?, &s[digits..digits + letters]))
}

/// The registered ids that `KA-64/64b, 60–66 and 92` names. A range takes the lettered rows inside it.
fn known_answers(line: &str) -> Result<Vec<&'static str>, String> {
    let register: Vec<(u32, &str, &'static str)> = KA_REGISTER
        .lines()
        .filter_map(|l| l.strip_prefix("id = \"")?.strip_suffix('"'))
        .filter_map(|id| {
            let (n, letter) = ka_number(id.strip_prefix("KA-WST-")?)?;
            Some((n, letter, id))
        })
        .collect();
    let mut out = Vec::new();
    for (at, _) in line.match_indices("KA-") {
        let mut rest = &line[at + 3..];
        rest = rest.strip_prefix("WST-").unwrap_or(rest);
        let mut from = None;
        while let Some((n, letter)) = ka_number(rest) {
            let first = from.take().unwrap_or(n);
            let found: Vec<_> = register
                .iter()
                .filter(|(m, l, _)| {
                    if first == n {
                        (*m, *l) == (n, letter)
                    } else {
                        (first..=n).contains(m)
                    }
                })
                .map(|(_, _, id)| *id)
                .collect();
            if found.is_empty() {
                return Err(format!("KA {n}{letter} is not in registries/ka.toml"));
            }
            out.extend(found);
            let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            rest = &rest[digits + letter.len()..];
            if let Some(end) = rest.strip_prefix('–') {
                from = Some(n);
                rest = end;
                continue;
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

/// Every check a bead closes on, from its "Done when" line. A gate with several arms must say which one.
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

/// Every record under `dir`, by id.
fn index_records(dir: &Path) -> Result<BTreeMap<String, std::path::PathBuf>, String> {
    let rd = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut out = BTreeMap::new();
    for e in rd.flatten() {
        let p = e.path();
        let is_dir = std::fs::symlink_metadata(&p).is_ok_and(|m| m.is_dir());
        if !is_dir {
            continue;
        }
        if let Ok(bytes) = std::fs::read(p.join(RECORD)) {
            out.insert(digest(RECORD_KIND, &bytes), p);
        }
    }
    Ok(out)
}

/// A record that verifies, reduced to what a closure compares.
#[derive(Debug, Clone)]
struct Cited {
    id: String,
    gate: String,
    milestone: String,
    command: String,
    checkout: String,
    at: String,
    result: String,
}

fn verified(id: &str, dir: &Path, trust: &Trust) -> Result<Cited, String> {
    let body = std::fs::read(dir.join(RECORD))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .map(|v| v["body"].clone())
        .unwrap_or(Value::Null);
    let field = |k: &str| body[k].as_str().unwrap_or("").to_string();
    match gates::verify_registered(dir, &field("gate"), &field("checkout"), trust) {
        Ok(_) => Ok(Cited {
            id: id.to_string(),
            gate: field("gate"),
            milestone: field("milestone"),
            command: field("command"),
            checkout: field("checkout"),
            at: field("at"),
            result: body["result"]["kind"].as_str().unwrap_or("").to_string(),
        }),
        Err(VerifyError::Refused(r)) => Err(format!(
            "record {id} does not verify: {} ({})",
            r.cause,
            r.evidence.join("; ")
        )),
        Err(e) => Err(format!("record {id} does not verify: {e:?}")),
    }
}

/// Judge the records a close reason cites, together: one checkout must cover every check.
fn judge_records(
    ids: &[String],
    checks: &Result<Vec<Check>, String>,
    records: Option<&Records>,
    index: &BTreeMap<String, std::path::PathBuf>,
) -> Standing {
    let checks = match checks {
        Ok(c) => c,
        Err(why) => return Standing::Unsupported { why: why.clone() },
    };
    let Some(rec) = records else {
        return Standing::Unsupported {
            why: format!(
                "cites {RECORD_CITE}{}, but no --records and --trust were given to check it",
                ids[0]
            ),
        };
    };
    let mut why = Vec::new();
    let mut self_verified = None;
    let mut by_checkout = BTreeMap::<String, BTreeMap<String, String>>::new();
    for id in ids {
        let Some(dir) = index.get(id) else {
            why.push(format!(
                "cites {RECORD_CITE}{id}, which no record under {} has",
                rec.dir.display()
            ));
            continue;
        };
        let r = match verified(id, dir, rec.trust) {
            Ok(r) => r,
            Err(e) => {
                why.push(e);
                continue;
            }
        };
        let ours: Vec<String> = checks
            .iter()
            .filter(|c| c.is_run_by(&r))
            .map(Check::name)
            .collect();
        if ours.is_empty() {
            why.push(format!(
                "record {id} is for {} at {} ({}), not a gate or KA row this bead closes on",
                r.gate, r.milestone, r.command
            ));
        } else if r.result == "pass_self_verified" {
            self_verified = Some(r.id);
        } else if r.result != "pass" {
            why.push(format!(
                "record {id} verifies but its result is {}, which does not count",
                r.result
            ));
        } else {
            let found = by_checkout.entry(r.checkout).or_default();
            for check in ours {
                found.insert(check, r.id.clone());
            }
        }
    }
    let missing = |found: &BTreeMap<String, String>| -> Vec<String> {
        let names = checks.iter().map(Check::name);
        names.filter(|n| !found.contains_key(n)).collect()
    };
    if let Some((checkout, found)) = by_checkout.iter().find(|(_, f)| missing(f).is_empty()) {
        return Standing::Record {
            checkout: checkout.clone(),
            records: found
                .iter()
                .map(|(c, id)| (c.clone(), id.clone()))
                .collect(),
        };
    }
    if let Some(record) = self_verified {
        return Standing::PassSelfVerified { record };
    }
    for (checkout, found) in &by_checkout {
        why.push(format!(
            "at checkout {checkout} no passing record is cited for {}",
            missing(found).join(", ")
        ));
    }
    Standing::Unsupported {
        why: why.join("; "),
    }
}

/// The latest record of a check that is not a pass. A bundle cannot outlive the runner's own rerun.
fn failed_rerun(checks: &[Check], runs: &[Cited]) -> Option<String> {
    checks.iter().find_map(|c| {
        let last = runs
            .iter()
            .filter(|r| c.is_run_by(r))
            .max_by(|a, b| (&a.at, &a.id).cmp(&(&b.at, &b.id)))?;
        (last.result != "pass").then(|| {
            format!(
                "the runner's latest record of {} ({} at {}) is {}, not a pass",
                c.name(),
                last.id,
                last.at,
                last.result
            )
        })
    })
}

/// Check a bootstrap bundle's manifest. The number of files it lists, and the revision its source file names.
pub fn check_bundle(dir: &Path) -> Result<(usize, Option<String>), String> {
    let is_dir = std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir());
    if !is_dir {
        return Err(format!("{} is not a directory", dir.display()));
    }
    let manifest = std::fs::read_to_string(dir.join(crate::MANIFEST))
        .map_err(|e| format!("{}: {e}", crate::MANIFEST))?;
    let mut listed = Vec::new();
    for (n, line) in manifest.lines().enumerate() {
        let (hex, rel) = line
            .split_once("  ")
            .ok_or_else(|| format!("{} line {}: not `<sha256>  <file>`", crate::MANIFEST, n + 1))?;
        let rel_path = Path::new(rel);
        let inside = !rel.is_empty()
            && rel_path
                .components()
                .all(|c| matches!(c, Component::Normal(_)));
        if !inside {
            return Err(format!(
                "{} line {}: {rel:?} is not inside the bundle",
                crate::MANIFEST,
                n + 1
            ));
        }
        let path = dir.join(rel_path);
        let regular = std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_file());
        if !regular {
            return Err(format!(
                "{rel} is listed but is not a regular file in the bundle"
            ));
        }
        let bytes = std::fs::read(&path).map_err(|e| format!("{rel}: {e}"))?;
        if format!("{:x}", Sha256::digest(&bytes)) != hex {
            return Err(format!("{rel} does not match its manifest line"));
        }
        listed.push(rel.to_string());
    }
    if let Some(missing) = BUNDLE_REQUIRED
        .iter()
        .find(|f| !listed.iter().any(|l| l == *f))
    {
        return Err(format!("the manifest does not list {missing}"));
    }
    let revision = std::fs::read_to_string(dir.join("source_revision.txt"))
        .ok()
        .and_then(|s| {
            s.lines()
                .find_map(|l| l.strip_prefix("revision ").map(|r| r.trim().to_string()))
        });
    Ok((listed.len(), revision))
}

fn judge_bundle(name: &str, bead: &Bead, root: &Path) -> Standing {
    let unsupported = |why: String| Standing::Unsupported { why };
    if !bead.description.contains(BOOTSTRAP_CLAUSE) {
        return unsupported(format!(
            "cites {BOOTSTRAP_DIR}/{name}/, but this bead is not granted the bootstrap route (ADR-VER-05)"
        ));
    }
    if plan_id(&bead.title).as_deref() != Some(name) {
        return unsupported(format!(
            "cites {BOOTSTRAP_DIR}/{name}/, which is not this bead's own bundle"
        ));
    }
    match check_bundle(&root.join(BOOTSTRAP_DIR).join(name)) {
        Ok((files, revision)) => Standing::Bootstrap {
            bundle: format!("{BOOTSTRAP_DIR}/{name}/"),
            files,
            revision,
        },
        Err(why) => unsupported(format!("{BOOTSTRAP_DIR}/{name}/ does not verify: {why}")),
    }
}

/// Audit every closed bead in `issues`, reading bootstrap bundles under `root` and, when given, gate records.
pub fn audit(issues: &Path, root: &Path, records: Option<Records>) -> Result<Audit, VerifyError> {
    let beads = parse(issues)?;
    let index = match &records {
        Some(r) => index_records(r.dir).map_err(VerifyError::Usage)?,
        None => BTreeMap::new(),
    };
    let runs: Vec<Cited> = records.as_ref().map_or_else(Vec::new, |r| {
        index
            .iter()
            .filter_map(|(id, dir)| verified(id, dir, r.trust).ok())
            .collect()
    });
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
        } else {
            let checks = closes_on(&b.description);
            let mut tried = Vec::new();
            let mut found = None;
            let cited = cited_records(&b.close_reason);
            if !cited.is_empty() {
                let s = judge_records(&cited, &checks, records.as_ref(), &index);
                if s.stands() {
                    found = Some(s);
                } else {
                    tried.push(s);
                }
            }
            if found.is_none() {
                let rerun = checks.as_ref().ok().and_then(|c| failed_rerun(c, &runs));
                for name in cited_bundles(&b.close_reason) {
                    let s = match &rerun {
                        Some(why) => Standing::Unsupported { why: why.clone() },
                        None => judge_bundle(&name, b, root),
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
}
