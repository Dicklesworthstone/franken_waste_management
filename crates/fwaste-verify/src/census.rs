//! Folds, census manifests and inclusion proofs (BD-021; ADR-LEDGER-04, review A13), re-implemented from the record
//! format without linking `fwaste-ledger`.
//!
//! In a bundle, every file is in the manifest:
//! - `folds/<name>.json`: `{"month":"YYYY-MM","root","count","net_ug","tickets":[ticket, …]}`. A ticket is
//!   `{"date":"YYYY-MM-DD","id","net_ug":"<integer µg>","reverses":null|"<id>"}`.
//! - `census/<name>.json`: the fold's `CensusManifest`, as `fwaste_ledger::census` writes it.
//! - `proofs/<file>.json`: `{"fold":"<name>","index":n,"path":[{"left":bool,"sibling":"sha256:…"}],"ticket":{…}}`.
//!
//! **Inclusion is not completeness.** A proof that reaches its fold's root shows the ticket is in that fold, and
//! nothing more. A proof that does not reach it is FWASTE-REF-530. A fold is complete only if two things hold:
//! - it restates its own tickets (root, count, net);
//! - it agrees with its census on month, dates, keys, contents, duplicates, exclusions, count and control totals.
//!
//! A fold with no census, or one that disagrees with it, is FWASTE-REF-509. That refusal's next action,
//! `fwaste-verify census <manifest>`, checks one fold against its census on its own.
//!
//! Digests follow the ledger's domain-separated SHA-256: a leaf is `census-leaf` v1 over the canonical ticket, a node
//! is `census-node` v1 over the two child digests (each prefixed by its length as a big-endian u64), an empty fold is
//! `census-empty` v1, and an odd node is carried up unchanged.

use crate::{VerifyError, digest, is_digest, refusal};
use fwaste_core::refusal::RefCode;
use fwaste_core::time::Date;
use fwaste_wire::canonical::{from_canonical_json, to_canonical_bytes};
use serde_json::{Map, Value, json};
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub const FOLDS: &str = "folds";
pub const CENSUS: &str = "census";
pub const PROOFS: &str = "proofs";
pub const VERB: &str = "verify.census";

fn hex32(s: &str) -> Option<[u8; 32]> {
    let h = s.strip_prefix("sha256:")?;
    if !is_digest(s) {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&h[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

fn show(d: &[u8; 32]) -> String {
    let mut s = String::from("sha256:");
    for b in d {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn leaf(ticket: &Value) -> [u8; 32] {
    let bytes = to_canonical_bytes(ticket).expect("a parsed ticket encodes");
    hex32(&digest("census-leaf", &bytes)).expect("digest() writes sha256:<hex>")
}

fn node(l: &[u8; 32], r: &[u8; 32]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"fwaste\0census-node\0v1\0");
    for p in [l, r] {
        h.update(32u64.to_be_bytes());
        h.update(p);
    }
    h.finalize().into()
}

fn merkle_root(leaves: &[[u8; 32]]) -> [u8; 32] {
    if leaves.is_empty() {
        return hex32(&digest("census-empty", b"")).expect("digest() writes sha256:<hex>");
    }
    let mut level = leaves.to_vec();
    while level.len() > 1 {
        level = level
            .chunks(2)
            .map(|p| {
                if p.len() == 2 {
                    node(&p[0], &p[1])
                } else {
                    p[0]
                }
            })
            .collect();
    }
    level[0]
}

/// A ticket as the fold holds it: its canonical JSON value, primary key, month, mass and whether it is a reversal.
struct Ticket {
    value: Value,
    id: String,
    month: String,
    net_ug: i128,
    reversal: bool,
}

fn ticket(v: &Value) -> Result<Ticket, String> {
    let o = v.as_object().ok_or("a ticket is not an object")?;
    let keys: BTreeSet<&str> = o.keys().map(String::as_str).collect();
    if keys != BTreeSet::from(["date", "id", "net_ug", "reverses"]) {
        return Err(format!("ticket fields {keys:?}"));
    }
    let id = o["id"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("a ticket id is not a string")?;
    let date = o["date"].as_str().ok_or("a ticket date is not a string")?;
    Date::parse(date).map_err(|e| format!("ticket {id}: date {date:?}: {e}"))?;
    let net = o["net_ug"]
        .as_str()
        .ok_or_else(|| format!("ticket {id}: net_ug is not a string"))?;
    let net_ug: i128 = net
        .parse()
        .ok()
        .filter(|n: &i128| n.to_string() == net)
        .ok_or_else(|| format!("ticket {id}: net_ug {net:?} is not a canonical integer"))?;
    let reversal = match &o["reverses"] {
        Value::Null => false,
        Value::String(s) if !s.is_empty() => true,
        _ => return Err(format!("ticket {id}: reverses is neither null nor an id")),
    };
    Ok(Ticket {
        value: v.clone(),
        id: id.to_string(),
        month: date[..7].to_string(),
        net_ug,
        reversal,
    })
}

fn read_json(path: &Path) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    from_canonical_json(&bytes)
        .map_err(|e| format!("{}: not canonical JSON: {e:?}", path.display()))
}

/// What a fold that is complete for its census holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Complete {
    pub month: String,
    pub scope: String,
    pub count: u64,
    pub root: String,
    /// `digest("census-manifest", manifest)`: the manifest's id.
    pub manifest: String,
}

/// Check the fold `fold` against the census manifest `manifest` (both parsed). `Ok` only when the fold is complete;
/// `Err` lists every disagreement.
pub fn check(fold: &Value, manifest: Option<&Value>) -> Result<Complete, Vec<String>> {
    let mut why = Vec::new();
    let Some(fo) = fold.as_object() else {
        return Err(vec!["the fold is not an object".into()]);
    };
    let keys: BTreeSet<&str> = fo.keys().map(String::as_str).collect();
    if keys != BTreeSet::from(["count", "month", "net_ug", "root", "tickets"]) {
        return Err(vec![format!("fold fields {keys:?}")]);
    }
    let month = fo["month"].as_str().unwrap_or("");
    let mut tickets = Vec::new();
    for t in fo["tickets"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
    {
        match ticket(t) {
            Ok(t) => tickets.push(t),
            Err(e) => why.push(e),
        }
    }
    if !why.is_empty() {
        return Err(why);
    }
    // The fold restates its own tickets.
    let leaves: Vec<[u8; 32]> = tickets.iter().map(|t| leaf(&t.value)).collect();
    let root = show(&merkle_root(&leaves));
    let net: i128 = tickets.iter().map(|t| t.net_ug).sum();
    let stated = (
        fo["root"].as_str(),
        fo["count"].as_u64(),
        fo["net_ug"].as_str(),
    );
    if stated
        != (
            Some(root.as_str()),
            Some(tickets.len() as u64),
            Some(net.to_string().as_str()),
        )
    {
        why.push(format!(
            "the fold states root {:?}, {:?} tickets and net {:?} µg; its tickets give {root}, {} and {net}",
            stated.0,
            stated.1,
            stated.2,
            tickets.len()
        ));
    }
    let Some(m) = manifest.and_then(Value::as_object) else {
        why.push(format!(
            "the {month} fold (root {root}) has no census manifest; inclusion proofs do not show completeness"
        ));
        return Err(why);
    };
    check_against(m, month, &tickets, &mut why);
    if !why.is_empty() {
        return Err(why);
    }
    Ok(Complete {
        month: month.to_string(),
        scope: m["scope"].as_str().unwrap_or("").to_string(),
        count: tickets.len() as u64,
        root,
        manifest: manifest_id(manifest.expect("checked above")),
    })
}

fn manifest_id(m: &Value) -> String {
    digest(
        "census-manifest",
        &to_canonical_bytes(m).expect("a parsed manifest encodes"),
    )
}

fn check_against(m: &Map<String, Value>, month: &str, tickets: &[Ticket], why: &mut Vec<String>) {
    let s = |k: &str| m.get(k).and_then(Value::as_str);
    if s("duplicate_policy") != Some("reject") {
        why.push(format!(
            "unknown duplicate policy {}",
            m.get("duplicate_policy").unwrap_or(&Value::Null)
        ));
    }
    let mut excluded = BTreeSet::new();
    for e in m
        .get("exclusions")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
    {
        let id = e.get("id").and_then(Value::as_str).unwrap_or("");
        if e.get("reason")
            .and_then(Value::as_str)
            .is_none_or(|r| r.trim().is_empty())
        {
            why.push(format!("exclusion of {id} gives no reason"));
        }
        excluded.insert(id.to_string());
    }
    if s("month") != Some(month) {
        why.push(format!(
            "the manifest is for {}, the fold for {month}",
            s("month").unwrap_or("(no month)")
        ));
    }
    let mut ids = BTreeSet::new();
    for t in tickets {
        if t.month != month {
            why.push(format!(
                "ticket {} is dated in {} outside {month}",
                t.id, t.month
            ));
        }
        if !ids.insert(t.id.as_str()) {
            why.push(format!(
                "ticket {} appears more than once (policy reject)",
                t.id
            ));
        }
        if excluded.contains(&t.id) {
            why.push(format!("ticket {} is excluded by the census", t.id));
        }
    }
    if m.get("count").and_then(Value::as_u64) != Some(tickets.len() as u64) {
        why.push(format!(
            "the fold holds {} tickets, the census {}",
            tickets.len(),
            m.get("count").unwrap_or(&Value::Null)
        ));
    }
    let keys: Vec<&str> = ids.iter().copied().collect();
    let keys_root = digest(
        "census-keys",
        &to_canonical_bytes(&keys).expect("ids encode"),
    );
    if s("keys_root") != Some(keys_root.as_str()) {
        why.push("the fold's primary keys differ from the census keys".into());
    }
    let mut sorted: Vec<&Ticket> = tickets.iter().collect();
    sorted.sort_by(|a, b| a.id.cmp(&b.id));
    let values: Vec<&Value> = sorted.iter().map(|t| &t.value).collect();
    let tickets_root = digest(
        "census-tickets",
        &to_canonical_bytes(&values).expect("tickets encode"),
    );
    if s("tickets_root") != Some(tickets_root.as_str()) {
        why.push("the fold's ticket contents differ from the census".into());
    }
    let have = BTreeMap::from([
        (
            "net_ug".to_string(),
            tickets.iter().map(|t| t.net_ug).sum::<i128>().to_string(),
        ),
        (
            "reversals".to_string(),
            tickets.iter().filter(|t| t.reversal).count().to_string(),
        ),
    ]);
    match m.get("control_totals").and_then(Value::as_object) {
        Some(totals) if !totals.is_empty() => {
            for (name, want) in totals {
                let got = have.get(name).map_or("(none)", String::as_str);
                if Some(got) != want.as_str() {
                    why.push(format!("control total {name}: fold {got}, census {want}"));
                }
            }
        }
        _ => why.push("the census carries no control totals".into()),
    }
}

/// Whether the proof in `proof` reaches `root` for its ticket.
pub fn proof_reaches(proof: &Value, root: &str) -> Result<(), String> {
    let t = ticket(proof.get("ticket").unwrap_or(&Value::Null))?;
    let mut h = leaf(&t.value);
    for (i, step) in proof
        .get("path")
        .and_then(Value::as_array)
        .ok_or("the proof has no path")?
        .iter()
        .enumerate()
    {
        let left = step.get("left").and_then(Value::as_bool);
        let sib = step.get("sibling").and_then(Value::as_str).and_then(hex32);
        let (Some(left), Some(sib)) = (left, sib) else {
            return Err(format!("path step {i} is not {{left, sibling}}"));
        };
        h = if left { node(&sib, &h) } else { node(&h, &sib) };
    }
    if show(&h) == root {
        Ok(())
    } else {
        Err(format!(
            "the proof for ticket {} reaches {}, not the fold root {root}",
            t.id,
            show(&h)
        ))
    }
}

/// The fold name of `census/<name>.json` or `folds/<name>.json`.
fn name_of(rel: &str, dir: &str) -> Option<String> {
    rel.strip_prefix(dir)?
        .strip_prefix('/')?
        .strip_suffix(".json")
        .filter(|n| !n.contains('/'))
        .map(String::from)
}

/// What the folds, census manifests and proofs in a bundle came to.
#[derive(Default)]
pub(crate) struct BundleCensus {
    /// Unreadable files and proofs that do not reach their root (FWASTE-REF-530).
    pub bytes: Vec<String>,
    /// Folds with no census or not complete for it (FWASTE-REF-509).
    pub census: Vec<String>,
    /// The manifest path of the first fold that is not complete, for the refusal's next action.
    pub first: Option<String>,
    pub complete: u64,
    pub proofs: u64,
}

/// Check every fold, census manifest and proof in the bundle at `bundle`.
pub(crate) fn check_bundle(bundle: &Path, found: &BTreeSet<String>) -> BundleCensus {
    let mut out = BundleCensus::default();
    let (bytes, census, first) = (&mut out.bytes, &mut out.census, &mut out.first);
    let (complete, proofs) = (&mut out.complete, &mut out.proofs);
    let folds: Vec<String> = found.iter().filter_map(|p| name_of(p, FOLDS)).collect();
    let mut roots = BTreeMap::new();
    for name in &folds {
        let fold = match read_json(&bundle.join(FOLDS).join(format!("{name}.json"))) {
            Ok(v) => v,
            Err(e) => {
                bytes.push(e);
                continue;
            }
        };
        let mpath = format!("{CENSUS}/{name}.json");
        let manifest = if found.contains(&mpath) {
            match read_json(&bundle.join(&mpath)) {
                Ok(v) => Some(v),
                Err(e) => {
                    bytes.push(e);
                    continue;
                }
            }
        } else {
            None
        };
        if let Some(r) = fold.get("root").and_then(Value::as_str) {
            roots.insert(name.clone(), r.to_string());
        }
        match check(&fold, manifest.as_ref()) {
            Ok(_) => *complete += 1,
            Err(why) => {
                first.get_or_insert_with(|| bundle.join(&mpath).display().to_string());
                census.extend(why.into_iter().map(|w| format!("{FOLDS}/{name}.json: {w}")));
            }
        }
    }
    for p in found
        .iter()
        .filter(|p| p.starts_with(&format!("{PROOFS}/")) && p.ends_with(".json"))
    {
        let checked = read_json(&bundle.join(p)).and_then(|v| {
            let fold = v
                .get("fold")
                .and_then(Value::as_str)
                .ok_or("the proof names no fold")?;
            let root = roots
                .get(fold)
                .ok_or_else(|| format!("the proof names fold {fold:?}, not in the bundle"))?;
            proof_reaches(&v, root)
        });
        match checked {
            Ok(()) => *proofs += 1,
            Err(e) => bytes.push(format!("{p}: {e}")),
        }
    }
    for p in found.iter().filter_map(|p| name_of(p, CENSUS)) {
        if !folds.contains(&p) {
            first.get_or_insert_with(|| {
                bundle
                    .join(CENSUS)
                    .join(format!("{p}.json"))
                    .display()
                    .to_string()
            });
            census.push(format!("{CENSUS}/{p}.json: a census with no fold"));
        }
    }
    out
}

/// `fwaste-verify census <manifest>`: check the fold beside the census manifest at `<root>/census/<name>.json`
/// (the fold is `<root>/folds/<name>.json`) for completeness.
pub fn verify_census(manifest_path: &Path) -> Result<Complete, VerifyError> {
    let usage = || {
        VerifyError::Usage(format!(
            "{}: census takes a manifest at <bundle>/census/<name>.json",
            manifest_path.display()
        ))
    };
    let name = manifest_path
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_suffix(".json"));
    let dir = manifest_path
        .parent()
        .filter(|d| d.file_name().is_some_and(|n| n == CENSUS));
    let (Some(name), Some(dir)) = (name, dir) else {
        return Err(usage());
    };
    let root: PathBuf = dir.parent().map(Path::to_path_buf).unwrap_or_default();
    let refuse = |why: Vec<String>| {
        VerifyError::Refused(
            refusal(
                RefCode::Ref509,
                format!("the {name} fold is not complete for its census"),
                why,
            )
            .with_arg("<manifest>", manifest_path.display().to_string()),
        )
    };
    let fold =
        read_json(&root.join(FOLDS).join(format!("{name}.json"))).map_err(|e| refuse(vec![e]))?;
    let manifest = if manifest_path.is_file() {
        Some(read_json(manifest_path).map_err(|e| refuse(vec![e]))?)
    } else {
        None
    };
    check(&fold, manifest.as_ref()).map_err(refuse)
}

impl Complete {
    pub fn to_json(&self) -> Value {
        json!({
            "kind": "report",
            "report": "census",
            "complete": true,
            "month": self.month,
            "scope": self.scope,
            "count": self.count,
            "root": self.root,
            "manifest": self.manifest,
        })
    }
}
