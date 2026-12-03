//! `fwaste-verify beads audit` (BD-022; ADR-VER-05, GATE-VERIFY-02; plan §50.2): every closed bead cites evidence
//! that checks offline, and a self-written PASS never counts (PM-8).
//!
//! The input is the tracker's export (`.beads/issues.jsonl`, one JSON object per line) and the repository root the
//! bootstrap bundles sit under. A closed task is judged by what its close reason cites:
//! - **`gate_record:sha256:<hex>`**, a record id (`digest("gate_record", record.json)`, as `fwaste-verify record`
//!   prints it). With `--records <dir> --trust <file>`, the record is found among the directories under `<dir>` and
//!   checked by [`crate::gates::verify_registered`] at the checkout it names, so it must also agree with the gate
//!   register. It counts when it verifies, its result is `pass`, and its gate is one the bead closes on, or its
//!   command is `ka:<id>` for a KA row the bead closes on. A `pass_self_verified` result verifies and never counts.
//! - **`evidence/bootstrap/BD-xxx/`**, a bootstrap bundle. It is accepted only for a bead whose own text grants the
//!   bootstrap route (ADR-VER-05 as amended), only when it is the bead's own bundle, and only when every line of its
//!   `MANIFEST.sha256` matches and the manifest lists `command.txt` and `source_revision.txt`. Such a closure is
//!   provisional: it is listed as awaiting its `GateRecord`, and M0 cannot close until it has one.
//! - Anything else is unsupported.
//!
//! A closed epic stands when every child is closed. The audit exits 0 when every closure stands and 8 with
//! FWASTE-REF-537 otherwise, naming each unsupported closure and why. It changes nothing: reopening a listed bead is
//! the tracker's job (`br reopen <id>`).
//!
//! Does not claim: that a bootstrap bundle's tests ran as logged (its log is the author's; the `GateRecord` rerun is
//! the check), that a bundle holds no file beyond its manifest, or that a record's checkout is the commit the bead's
//! work landed in.

use crate::gates::{self, RECORD, RECORD_KIND, Trust};
use crate::{VerifyError, digest, refusal};
use fwaste_core::refusal::RefCode;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;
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

/// How one closure stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// A verified, passing gate record for one of the bead's gates or KA rows.
    Record { record: String, gate: String },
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
                    Standing::Record { record, gate } => {
                        json!({"standing": "record", "record": record, "gate": gate})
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

/// The gate ids and KA rows a bead closes on: the tokens of its "Done when" line.
fn closes_on(description: &str) -> (Vec<String>, Vec<String>) {
    let line = description
        .split_once("## Done when")
        .and_then(|(_, rest)| rest.lines().skip(1).find(|l| !l.trim().is_empty()))
        .unwrap_or("");
    let tokens = line
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .map(|t| t.trim_end_matches('-'));
    let mut gates = Vec::new();
    let mut kas = Vec::new();
    for t in tokens {
        if t.starts_with("GATE-") && t.len() > 5 {
            gates.push(t.to_string());
        } else if t.starts_with("KA-") && t.len() > 3 {
            kas.push(t.to_string());
        }
    }
    (gates, kas)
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

fn judge_record(
    id: &str,
    records: Option<&Records>,
    index: &BTreeMap<String, std::path::PathBuf>,
    gates_: &[String],
    kas: &[String],
) -> Standing {
    let unsupported = |why: String| Standing::Unsupported { why };
    let Some(rec) = records else {
        return unsupported(format!(
            "cites {RECORD_CITE}{id}, but no --records and --trust were given to check it"
        ));
    };
    let Some(dir) = index.get(id) else {
        return unsupported(format!(
            "cites {RECORD_CITE}{id}, which no record under {} has",
            rec.dir.display()
        ));
    };
    let body = std::fs::read(dir.join(RECORD))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .map(|v| v["body"].clone())
        .unwrap_or(Value::Null);
    let gate = body["gate"].as_str().unwrap_or("").to_string();
    let checkout = body["checkout"].as_str().unwrap_or("");
    let report = match gates::verify_registered(dir, &gate, checkout, rec.trust) {
        Ok(r) => r,
        Err(VerifyError::Refused(r)) => {
            return unsupported(format!(
                "record {id} does not verify: {} ({})",
                r.cause,
                r.evidence.join("; ")
            ));
        }
        Err(e) => return unsupported(format!("record {id} does not verify: {e:?}")),
    };
    let command = report
        .body
        .get("command")
        .and_then(Value::as_str)
        .unwrap_or("");
    let ours = gates_.contains(&gate)
        || command
            .strip_prefix("ka:")
            .is_some_and(|k| kas.iter().any(|x| x == k));
    if !ours {
        return unsupported(format!(
            "record {id} is for {gate} ({command}), not a gate or KA row this bead closes on ({})",
            gates_
                .iter()
                .chain(kas)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let result = report
        .body
        .get("result")
        .and_then(|r| r.get("kind"))
        .and_then(Value::as_str);
    match result {
        Some("pass_self_verified") => Standing::PassSelfVerified {
            record: id.to_string(),
        },
        _ if report.counts => Standing::Record {
            record: id.to_string(),
            gate,
        },
        other => unsupported(format!(
            "record {id} verifies but its result is {}, which does not count",
            other.unwrap_or("missing")
        )),
    }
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
            if open.is_empty() {
                Standing::Epic {
                    children: children.len(),
                }
            } else {
                Standing::Unsupported {
                    why: format!("an epic closed with open children: {}", open.join(", ")),
                }
            }
        } else {
            let (gates_, kas) = closes_on(&b.description);
            let mut tried = Vec::new();
            let mut found = None;
            for id in cited_records(&b.close_reason) {
                let s = judge_record(&id, records.as_ref(), &index, &gates_, &kas);
                if s.stands() {
                    found = Some(s);
                    break;
                }
                tried.push(s);
            }
            if found.is_none() {
                for name in cited_bundles(&b.close_reason) {
                    let s = judge_bundle(&name, b, root);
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
