//! `fwaste twin card export <id> --out <file>` (BD-038): one site's federal record as a file of its own.
//!
//! State facts stay in the pinned state file, so the export names the releases it left out, the notice each carries
//! and the kinds of field withheld. It never says whether the state's figure agrees, because that would tell the
//! reader something about the figure. Disposal is the total as filed: carrying it to the state's measurement date
//! would give the date away.
//!
//! The file is written beside its destination and published whole. A new name must still be
//! free. Only a reproducible export of the same site is ever replaced.
use crate::grammar::Call;
use crate::run::{envelope, is_sha256_digest, usage};
use crate::site_cmd::{filing, qualified};
use crate::twin_cmd::Study;
use fwaste_core::{RefCode, Refusal};
use fwaste_wire::canonical::{from_canonical_json, to_canonical_bytes};
use fwaste_wire::envelope::{Envelope, ExitCode, NextAction, check_as_of};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::path::Path;

const FORMAT: &str = "fwaste-card-export-v1";
/// Far above any card. A larger file at the destination is something else and isn't read.
const LARGEST: u64 = 1 << 20;
/// What a state release can say about a site. The export lists these and gives none of them.
const WITHHELD: [&str; 5] = [
    "remaining_capacity",
    "measured_on",
    "permit_records",
    "owner_and_operator_names",
    "comparison_with_federal_filing",
];

fn digest(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

impl Study<'_> {
    /// The federal record of `hh:<key>`, and the state releases it leaves out.
    fn redacted(&self, key: &str) -> Value {
        let (index, r) = (self.index, &self.index.hh[key]);
        let listings: Vec<Value> = index
            .lmop
            .iter()
            .filter(|(_, l)| l.ghgrp_id.as_deref() == Some(key))
            .map(|(id, l)| json!({"id":format!("lmop:{id}"),"record":l}))
            .collect();
        let covered = self.cards.states.contains(&r.place.state);
        let releases = self.known(key).last().map(|card| self.cited(card));
        let withheld: Vec<Value> = releases
            .iter()
            .filter_map(Value::as_object)
            .flatten()
            .map(|(id, release)| json!({"id":id,"release":release,"fields":WITHHELD}))
            .collect();
        let mut federal = filing(index, key, r);
        federal["release"] = json!({"source":"epa.ghgrp_hh_tt","vintage":"RY2023","warc_sha256":index.hh_sha256,
            "last_page_at":index.hh_at});
        federal["balance"] = json!(r.balance);
        federal["open_2023"] = json!(r.open_2023);
        federal["frs_id"] = json!(r.frs_id);
        federal["reported_parent"] = json!(r.reported_parent);
        federal["dimension"] = json!(r.dimension);
        json!({"format":FORMAT,"scope":index.scope,"known_at":self.as_of,
            "site":{"id":format!("hh:{key}"),"place":r.place},
            "federal":federal,
            "listings":{
                "release":{"source":"epa.lmop","vintage":"2024-09","warc_sha256":index.lmop_sha256,
                    "workbook_sha256":index.workbook_sha256,"captured_at":index.lmop_at},
                "records":listings},
            "state":{"visibility":"redacted","covered":covered,"permitted_use":self.cards.permitted_use,
                "withheld":withheld},
            "permitted_use":index.permitted_use,"export_authorized":false,"current_control_claim":false,
            "capacity_disclosure_claim":false,"decision_grade":false})
    }

    /// A matching tag and site ID alone could belong to an annotated file.
    /// Recreate the earlier export with the two pinned inputs at its original cut.
    fn reproducible(&self, key: &str, bytes: &[u8]) -> bool {
        let Ok(card) = from_canonical_json::<Value>(bytes) else {
            return false;
        };
        let Some(as_of) = card["known_at"].as_str() else {
            return false;
        };
        if check_as_of(as_of).is_err()
            || as_of < self.index.hh_at.as_str()
            || as_of < self.index.lmop_at.as_str()
            || as_of > self.as_of
        {
            return false;
        }
        card == Study { as_of, ..*self }.redacted(key)
    }

    pub(crate) fn export(&self, call: &Call, mut report: Value, preview: bool) -> Envelope {
        let verb = call.verb.id;
        let out = call.flag("--out").expect("--out is a required flag");
        let id = qualified(&call.args[0]);
        let Some(key) = id
            .strip_prefix("hh:")
            .filter(|k| self.index.hh.contains_key(*k))
        else {
            let why =
                "Use a federal reporter's ID such as hh:1000046, printed by fwaste site search.";
            let mut env = Refusal::new(RefCode::Ref253, why)
                .with_arg("<src>", "epa.ghgrp_hh_tt")
                .envelope(verb, self.as_of);
            env.next_actions.push(NextAction::human(why));
            return env;
        };
        let card = self.redacted(key);
        let bytes = to_canonical_bytes(&card).expect("a card of strings, whole numbers and flags");
        let path = Path::new(out);
        let replaced = match standing(path) {
            Ok(Some(prior)) if !self.reproducible(key, &prior) => {
                let why = format!(
                    "Cannot reproduce {out} as an earlier export of {id} with these inputs. Nothing was written. Choose another --out."
                );
                return usage(verb, self.as_of, why, Vec::new());
            }
            Ok(before) => before,
            Err(why) => {
                let why = format!("{out} {why}. Nothing was written. Choose another --out.");
                return usage(verb, self.as_of, why, Vec::new());
            }
        };
        let prior_digest = replaced.as_deref().map(digest);
        let observed = prior_digest.as_deref().unwrap_or("absent");
        let changed = || {
            let why = "The destination changed or differs from --out-pin. Nothing was written. Review the file and run --plan again without --out-pin.";
            let mut env = Refusal::new(RefCode::Ref530, why).envelope(verb, self.as_of);
            env.next_actions.push(NextAction::human(why));
            env
        };
        if let Some(pin) = call.flag("--out-pin") {
            if pin != "absent" && !is_sha256_digest(pin) {
                return usage(
                    verb,
                    self.as_of,
                    "Use --out-pin absent or the sha256 digest from the preview.".into(),
                    Vec::new(),
                );
            }
            if pin != observed {
                return changed();
            }
        }
        let withheld = card["state"]["withheld"].clone();
        let kept_back = withheld.as_array().is_some_and(|w| !w.is_empty());
        let output = json!({"file":out,"format":FORMAT,"site":id,"digest":digest(&bytes),
            "bytes":bytes.len(),"replaced":prior_digest,"withheld":withheld});
        let parent = match destination(path) {
            Ok(parent) => parent,
            Err(e) => {
                let mut env = envelope(verb, self.as_of, ExitCode::MissingInput, None);
                env.next_actions.push(NextAction::human(&format!(
                    "Choose an existing, writable parent directory for {out} ({e}). Nothing was written."
                )));
                return env;
            }
        };
        if preview {
            report["plan"] = json!({"verbs":[verb],"effects":[],"admissions":[],
                "commit_supported":false,"written":false,"out_pin":observed,"export":output});
            return envelope(verb, self.as_of, ExitCode::Ok, Some(report));
        }
        match put(parent, path, replaced.as_deref(), &bytes) {
            Ok(true) => {}
            Ok(false) => return changed(),
            Err(e) => {
                let mut env = envelope(verb, self.as_of, ExitCode::MissingInput, None);
                env.next_actions.push(NextAction::human(&format!(
                    "Could not finish writing {out} ({e}). Verify the file and its digest before retrying."
                )));
                return env;
            }
        }
        report["export"] = output;
        let mut env = envelope(verb, self.as_of, ExitCode::Ok, Some(report));
        if kept_back {
            let set = format!("remaining:{id}");
            env.next_actions.push(self.again(
                &["twin", "conflict", "show", &set],
                "read the state evidence that the file leaves out",
            ));
        }
        env
    }
}

/// Read a bounded regular file for validation and the last check before publication.
fn standing(out: &Path) -> Result<Option<Vec<u8>>, String> {
    let about = match fs::symlink_metadata(out) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("could not be looked at ({e})")),
        Ok(about) => about,
    };
    if !about.is_file() {
        return Err("is not a regular file".into());
    }
    if about.len() > LARGEST {
        return Err("is too large to be a card".into());
    }
    let mut bytes = Vec::new();
    File::open(out)
        .and_then(|f| f.take(LARGEST + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("could not be read ({e})"))?;
    if bytes.len() as u64 > LARGEST {
        return Err("grew beyond the size of a card".into());
    }
    Ok(Some(bytes))
}

/// Inspect only. A preview cannot reserve a name or guarantee a later write.
fn destination(out: &Path) -> io::Result<&Path> {
    if out.file_name().is_none() || out.as_os_str().as_encoded_bytes().ends_with(b"/") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "it names no file",
        ));
    }
    let dir = match out.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
    let meta = fs::metadata(dir)?;
    if !meta.is_dir() || meta.permissions().readonly() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "unwritable parent",
        ));
    }
    Ok(dir)
}

/// Publish the completed file. Return false if another writer changed the destination.
fn put(dir: &Path, out: &Path, before: Option<&[u8]>, bytes: &[u8]) -> io::Result<bool> {
    let name = out.file_name().expect("destination checks the file name");
    let mut part = OsString::from(".");
    part.push(name);
    part.push(format!(".{}.part", std::process::id()));
    let part = dir.join(part);
    // Opened outside the cleanup below: a file already there is another run's.
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&part)?;
    let moved = file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .and_then(|()| {
            if before.is_none() {
                // A rename would overwrite a concurrent first writer even after an absence check.
                return match fs::hard_link(&part, out) {
                    Ok(()) => Ok(true),
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(false),
                    Err(e) => Err(e),
                };
            }
            if standing(out).map_err(io::Error::other)?.as_deref() != before {
                return Ok(false);
            }
            fs::rename(&part, out).map(|()| true)
        });
    // A link leaves a second name for the same file. A failed publication leaves only our part.
    if before.is_none() || !matches!(moved, Ok(true)) {
        fs::remove_file(&part)?;
    }
    let published = moved?;
    if published {
        File::open(dir)?.sync_all()?;
    }
    Ok(published)
}
