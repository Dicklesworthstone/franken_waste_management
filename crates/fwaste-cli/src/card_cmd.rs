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
use crate::local_file::{LARGEST, destination, digest, put, standing};
use crate::run::{envelope, is_sha256_digest, usage};
use crate::site_cmd::{filing, qualified};
use crate::twin_cmd::Study;
use fwaste_core::{RefCode, Refusal};
use fwaste_wire::canonical::{from_canonical_json, to_canonical_bytes};
use fwaste_wire::envelope::{Envelope, ExitCode, NextAction, check_as_of};
use serde_json::{Value, json};
use std::path::Path;

const FORMAT: &str = "fwaste-card-export-v1";
/// What a state release can say about a site. The export lists these and gives none of them.
const WITHHELD: [&str; 5] = [
    "remaining_capacity",
    "measured_on",
    "permit_records",
    "owner_and_operator_names",
    "comparison_with_federal_filing",
];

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
        // A successful preview must describe a file that standing() can read back.
        if bytes.len() as u64 > LARGEST {
            let why = "The redacted card exceeds 1 MiB. Nothing was written. Check the source notices and linked listings before retrying.";
            let mut env = Refusal::new(RefCode::Ref530, why).envelope(verb, self.as_of);
            env.next_actions.push(NextAction::human(why));
            return env;
        }
        let path = Path::new(out);
        let replaced = match standing(path) {
            Ok(Some(prior)) if !self.reproducible(key, &prior) => {
                // A rejected destination may contain private notes. Keep
                // both the filename and the requested reporter out of logs.
                return usage(
                    verb,
                    self.as_of,
                    "The existing file could not be verified as a prior export for this reporter and these inputs. Nothing was written. Choose another --out.".into(),
                    Vec::new(),
                );
            }
            Ok(before) => before,
            Err(why) => {
                let why =
                    format!("The destination {why}. Nothing was written. Choose another --out.");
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
                    "Choose an existing, writable parent directory for --out ({e}). Nothing was written."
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
                    "Could not finish writing the card ({e}). Verify the file and its digest before retrying."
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
