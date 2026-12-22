//! `fwaste twin card export <id> --out <file>` (BD-038): one site's federal record as a file of its own.
//!
//! State facts stay in the pinned state file, so the export names the releases it left out, the notice each carries
//! and the kinds of field withheld. It never says whether the state's figure agrees, because that would tell the
//! reader something about the figure. Disposal is the total as filed: carrying it to the state's measurement date
//! would give the date away.
//!
//! The file is written beside its destination and renamed over it, so a reader finds the last complete export or the
//! new one. Only an export of the same site is ever replaced.
use crate::grammar::Call;
use crate::run::{envelope, usage};
use crate::site_cmd::{qualified, tons};
use crate::twin_cmd::Study;
use fwaste_core::{RefCode, Refusal};
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::envelope::{Envelope, ExitCode, NextAction};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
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
        json!({"format":FORMAT,"scope":index.scope,"known_at":self.as_of,
            "site":{"id":format!("hh:{key}"),"place":r.place},
            "federal":{
                "release":{"source":"epa.ghgrp_hh_tt","vintage":"RY2023","warc_sha256":index.hh_sha256,
                    "last_page_at":index.hh_at},
                "design_capacity":tons(r.capacity_t),"cumulative":r.cumulative_t.map(tons),
                "annual_2023":r.annual_t.map(tons),"balance":r.balance,"missing_years":r.missing_years,
                "repeated_rows":r.repeated_rows,"open_2023":r.open_2023,"frs_id":r.frs_id,
                "reported_parent":r.reported_parent,"capacity_source":r.capacity_source,"dimension":r.dimension},
            "listings":{
                "release":{"source":"epa.lmop","vintage":"2024-09","warc_sha256":index.lmop_sha256,
                    "workbook_sha256":index.workbook_sha256,"captured_at":index.lmop_at},
                "records":listings},
            "state":{"visibility":"redacted","covered":covered,"permitted_use":self.cards.permitted_use,
                "withheld":withheld},
            "permitted_use":index.permitted_use,"export_authorized":false,"current_control_claim":false,
            "capacity_disclosure_claim":false,"decision_grade":false})
    }

    pub(crate) fn export(&self, call: &Call, mut report: Value) -> Envelope {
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
        let replaced = match standing(path, &id) {
            Ok(before) => before,
            Err(why) => {
                let why = format!("{out} {why}. Nothing was written. Choose another --out.");
                return usage(verb, self.as_of, why, Vec::new());
            }
        };
        if let Err(e) = put(path, &bytes) {
            let mut env = envelope(verb, self.as_of, ExitCode::MissingInput, None);
            env.next_actions.push(NextAction::human(&format!(
                "{out} could not be written ({e}). What was there before is unchanged."
            )));
            return env;
        }
        let withheld = card["state"]["withheld"].clone();
        let kept_back = withheld.as_array().is_some_and(|w| !w.is_empty());
        report["export"] = json!({"file":out,"format":FORMAT,"site":id,"digest":digest(&bytes),
            "bytes":bytes.len(),"replaced":replaced.map(|b| digest(&b)),"withheld":withheld});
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

/// The export of this site already at `out`, or none if nothing is there. Anything else is an error.
fn standing(out: &Path, site: &str) -> Result<Option<Vec<u8>>, String> {
    let about = match fs::symlink_metadata(out) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("could not be looked at ({e})")),
        Ok(about) => about,
    };
    if !about.is_file() {
        return Err("is not a regular file".into());
    }
    if about.len() <= LARGEST {
        let bytes = fs::read(out).map_err(|e| format!("could not be read ({e})"))?;
        let card: Value = serde_json::from_slice(&bytes).unwrap_or_default();
        if card["format"] == FORMAT && card["site"]["id"] == site {
            return Ok(Some(bytes));
        }
    }
    Err(format!("exists and is not an export of {site}"))
}

/// Write `bytes` beside `out`, make them durable, then rename them into place.
fn put(out: &Path, bytes: &[u8]) -> io::Result<()> {
    let name = out
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "it names no file"))?;
    let dir = match out.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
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
        .and_then(|()| fs::rename(&part, out));
    if moved.is_err() {
        let _ = fs::remove_file(&part);
    }
    moved.and_then(|()| File::open(dir)?.sync_all())
}
