//! BD-037 has six synthetic publications and no current-clock fields.
//! Derive the expected bytes from the page bodies and dated entitlements.
//! This checks the signed log even when only the runner saw the captures.
use fwaste_core::time::TxTime;
use fwaste_wire::{canonical::to_canonical_bytes, noclaim::NoClaimFlags};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

pub(super) const INPUTS: &[&str] = &[
    "tests/e2e/bd-037/check.py",
    "tests/e2e/bd-037/handoff.py",
    "tests/e2e/bd-037/fixture.rs",
    "tests/e2e/step_log.py",
    "tests/e2e/bd-027/cargo_wait.sh",
    "ingest/crates/fwaste-mirror/tests/mirror_cli.rs",
    "ingest/crates/fwaste-mirror/src/catalog.rs",
    "ingest/crates/fwaste-ingest/src/licence.rs",
    "crates/fwaste-core/src/rights.rs",
    "crates/fwaste-wire/src/source.rs",
    "crates/fwaste-cli/src/source_cmd.rs",
    "crates/fwaste-cli/tests/source.rs",
    "crates/fwaste-cli/tests/support/cli_step.rs",
    "registries/verbs.toml",
    "registries/refusals.toml",
];
const HH: &str = "epa.ghgrp_hh_tt";
const FOIA: &str = "eip.ghgrp_ry2024";
const PUBLIC: &str = "rights:epa.ghgrp_hh_tt@ry2023";
const ISOLATED: &str = "rights:eip.ghgrp_ry2024@foia-2026";
const URL: &str = "https://example.invalid/private-query?secret=withheld";
const CUT: &str = "2026-01-08T12:00:00Z";
const LOCAL: &str = "internal_t3_isolated_lane";
const T1: &str = "internal_t1_lane";
const RESTORE: &str = "Re-export the catalog and rights together and verify the operator pin.";
const ABSENT: &str =
    "No snapshot at both cuts. Check the source and obtain a dated mirror catalog.";
const DENIED: &str = "Use source rights without --use to see the permitted local route.";
pub(in crate::e2e) const OCCUPIED: &str = "choose a new --out directory: File exists (os error 17)";

fn bytes(item: &Value) -> Result<Vec<u8>, String> {
    to_canonical_bytes(item).map_err(|e| e.to_string())
}

fn pin(raw: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(raw))
}

fn at(day: u8) -> String {
    format!("2026-01-{day:02}T12:00:00Z")
}

fn terms() -> Value {
    json!({
        (PUBLIC):{"source":HH,"tier":"T1","release":"epa-ghgrp-ry2023","theme":null,
            "licence":"public_domain_us_federal","route":"standard_permissive","attributions":[],
            "share_alike_odbl":false,"open_geo_1_review_required":false,"t3_isolated_lane":false,
            "permitted_uses":[T1,LOCAL,"commercial_internal","redistribute_derived_database",
                              "redistribute_produced_work","external_export","aggregate_external_export"]},
        (ISOLATED):{"source":FOIA,"tier":"T3","release":"eip-ghgrp-ry2024-foia-2026","theme":null,
            "licence":"foia_copy","route":"isolated_t3_lane","permitted_uses":[LOCAL,"commercial_internal"],
            "attributions":["Environmental Integrity Project FOIA release of EPA GHGRP RY2024"],
            "share_alike_odbl":false,"open_geo_1_review_required":false,"t3_isolated_lane":true}
    })
}

pub(in crate::e2e) struct Expected {
    pub(in crate::e2e) step: Value,
    pub(in crate::e2e) digest: String,
}

enum Outcome {
    Success,
    Preview(Value),
    Overwrite,
    Refused(u16, &'static str, Option<Value>),
}

impl Expected {
    fn reply(
        name: &str,
        verb: &str,
        command: String,
        cut: &str,
        result: Value,
        outcome: Outcome,
    ) -> Result<Self, String> {
        let human = |why: &str| json!({"kind":"human","argv":[],"why":why});
        let mut codes = Vec::new();
        let mut refusals = Vec::new();
        let (exit, actions) = match outcome {
            Outcome::Success => (0, vec![]),
            Outcome::Preview(next) => (0, vec![next]),
            Outcome::Overwrite => (
                2,
                vec![human(
                    "Check the mirror, UTC cut, source and new output directory with fwaste-mirror help.",
                )],
            ),
            Outcome::Refused(code, why, follow) => {
                let exit = match code {
                    231 | 254 => 4,
                    253 | 256 => 5,
                    250 | 252 => 7,
                    _ => return Err("unexpected source refusal".into()),
                };
                let mut actions: Vec<_> = follow.into_iter().collect();
                actions.push(human(why));
                let code = format!("FWASTE-REF-{code}");
                refusals.push(
                    json!({"code":code,"exit":exit,"cause":why,"next":actions[0],
                                      "evidence":[],"retry":"after_input_change"}),
                );
                codes.push(code);
                (exit, actions)
            }
        };
        let mut step = json!({"bead":"BD-037","step":name,"verb":verb,"command":command,
            "exit_code":exit,"refusal_codes":codes,"next_actions":actions});
        if exit == 2 {
            step["usage_error"] = json!(true);
        }
        let mut raw = bytes(
            &json!({"fmt":"FMT-ENV-1","verb":verb,"ok":exit==0,"exit":exit,"as_of":cut,
            "principal":null,"mandate":null,"world":if verb.starts_with("mirror."){"sim"}else{"replay"},
            "result":result,"next_actions":actions,"refusals":refusals,"no_claim":NoClaimFlags::NONE,
            "plan_digest":null,"determinism":"bitwise","receipts":[]}),
        )?;
        raw.push(b'\n');
        Ok(Self {
            step,
            digest: pin(&raw),
        })
    }

    fn file(name: &str, digest: &str) -> Self {
        Self {
            step: json!({"bead":"BD-037","step":format!("received-{name}"),"verb":null,
            "command":format!("cat catalog/{name}.json"),"exit_code":0,"next_actions":[],"refusal_codes":[]}),
            digest: digest.to_owned(),
        }
    }
}

struct Pair {
    rows: Vec<Value>,
    rights: Value,
    catalog_pin: String,
    rights_pin: String,
}

impl Pair {
    fn publish(steps: &mut Vec<Expected>) -> Result<Self, String> {
        let mut rows = Vec::new();
        let mut prefix = Sha256::new();
        prefix.update(b"fwaste\0mirror_prefix\0v1\0");
        let publications = [
            (2, 2, "admitted", "v1", "original"),
            (3, 3, "fetch_failed", "v1", "outage"),
            (4, 4, "parser_incompatible", "v1", "bad schema"),
            (5, 5, "admitted", "v2", "restored"),
            (6, 1, "valid_but_contradictory", "v2", "late revision"),
            (7, 7, "admitted", "v1", "isolated"),
        ];
        for (day, business, status, parser, body) in publications {
            let (src, tier, key) = if day == 7 {
                (FOIA, "T3", ISOLATED)
            } else {
                (HH, "T1", PUBLIC)
            };
            let known = at(day);
            let valid = format!("2026-01-{business:02}");
            let sha = format!("{:x}", Sha256::digest(body.as_bytes()));
            let tag = [
                "fwaste",
                "mirror_snapshot_id",
                "v1",
                src,
                URL,
                &sha,
                &valid,
                &known,
                parser,
                status,
                "",
            ]
            .join("\0");
            let id = format!("snap:{}", &pin(tag.as_bytes())[7..31]);
            let readable = matches!(status, "admitted" | "valid_but_contradictory");
            rows.push(
                json!({"id":id,"source":src,"rights_ref":key,"parser_version":parser,
                "valid_from":valid,"known_from":known,"retrieval_time":known,"status":status,
                "expired":false,"payload_sha256":readable.then_some(&sha)}),
            );

            // The operator's store retains even the failed page. Hash each
            // canonical snapshot in insertion order before the empty expiry set.
            let cas = pin(format!("fwaste\0mirror_snapshot\0v1\0{body}").as_bytes());
            let seconds = TxTime::parse(&known)
                .map_err(|e| e.to_string())?
                .unix_seconds();
            let snapshot = json!({"source":src,"id":id,"valid_from":valid,"known_from":known,
                "retrieval_time":known,"known_from_secs":seconds,"parser_version":parser,
                "rights_ref":key,"tier":tier,"status":status,"url":URL,"provenance":"private notes",
                "headers":{},"http_status":200,"baseline_immutable":false,"byte_len":body.len(),
                "payload_sha256":sha,"cas_digest":cas});
            prefix.update(bytes(&snapshot)?);
            prefix.update(b"\n");
            let through = format!(
                "sha256:{:x}",
                prefix.clone().chain_update(b"--expiries--\n").finalize()
            );
            let command = format!(
                "fwaste-mirror put --store store --source {src} --url '{URL}' --file input \
                --tier {tier} --rights-ref {key} --parser {parser} --status {status} --valid-from {valid} \
                --known-from {known} --provenance 'private notes'"
            );
            steps.push(Expected::reply(
                &format!("put-{day}"),
                "mirror.put",
                command,
                &format!("{valid}T00:00:00Z"),
                json!({"kind":"report","prefix_digest":through,"snapshot":snapshot}),
                Outcome::Success,
            )?);
        }
        let rights = terms();
        let rights_pin = pin(&bytes(&rights)?);
        let catalog = json!({"format":"fwaste-source-v1","as_known_at":CUT,"snapshots":rows,"rights_digest":rights_pin});
        let catalog_pin = pin(&bytes(&catalog)?);
        let command =
            format!("fwaste-mirror export-catalog --store store --as-known-at {CUT} --out catalog");
        steps.push(Expected::reply(
            "publish",
            "mirror.export-catalog",
            command.clone(),
            CUT,
            json!({"kind":"report","as_known_at":CUT,"format":"fwaste-source-v1",
                   "catalog_digest":catalog_pin,"rights_digest":rights_pin}),
            Outcome::Success,
        )?);
        steps.push(Expected::reply(
            "refuse-overwrite",
            "mirror.export-catalog",
            command,
            CUT,
            json!({"kind":"report","error":OCCUPIED}),
            Outcome::Overwrite,
        )?);
        steps.push(Expected::file("catalog", &catalog_pin));
        steps.push(Expected::file("rights", &rights_pin));
        Ok(Self {
            rows,
            rights,
            catalog_pin,
            rights_pin,
        })
    }

    fn page(&self, index: usize) -> Value {
        let row = &self.rows[index];
        // The second and third publications fail. A later success
        // cannot move the last successful instant at an earlier cut.
        let through = if matches!(index, 1 | 2) { 0 } else { index };
        let policy = &self.rights[if index == 5 { ISOLATED } else { PUBLIC }];
        json!({"source":row["source"],"latest":row,
            "last_successful_known_from":self.rows[through]["known_from"],
            "release":policy["release"],"tier":policy["tier"],"route":policy["route"],
            "local_use":if index==5{LOCAL}else{T1}})
    }

    fn detail(&self, name: &str) -> Result<Value, String> {
        let index = match name {
            "at" | "after" => 0,
            "outage" => 1,
            "quarantine" => 2,
            "recovered" | "earlier-release" => 3,
            "history" | "released-backdate" | "stale" | "at-limit" => 4,
            "local" | "reopened" => 5,
            _ => return Err(format!("unexpected catalog report at {name}")),
        };
        let mut item = self.page(index);
        match name {
            "outage" => item["refusal"] = json!("FWASTE-REF-256"),
            "stale" => item["refusal"] = json!("FWASTE-REF-231"),
            "quarantine" | "recovered" => {
                item["current"] = json!([self.rows[index]]);
                item["previous"] = json!([self.rows[index - 1]]);
                if name == "quarantine" {
                    item["refusal"] = json!("FWASTE-REF-254");
                    item["changed"] = json!(["valid_from", "status"]);
                } else {
                    item["changed"] =
                        json!(["valid_from", "parser_version", "status", "payload_sha256"]);
                }
            }
            "history" | "earlier-release" => item["snapshots"] = json!(&self.rows[..=index]),
            "released-backdate" => item["snapshots"] = json!([self.rows[4]]),
            "local" | "reopened" => {
                item["use"] = json!(LOCAL);
                item["rights"] = self.rights[ISOLATED].clone();
            }
            _ => {}
        }
        Ok(item)
    }

    fn reads(&self, steps: &mut Vec<Expected>) -> Result<(), String> {
        let hh_status = format!("status {HH}");
        let hh_history = format!("snapshots {HH}");
        let drift = format!("drift {HH}");
        let local = format!("rights {FOIA}");
        let preview = format!("{local} --plan");
        let flags = format!("--catalog catalog --pin {}", self.catalog_pin);
        let follow = |why: &str| {
            let command = format!("fwaste --world replay source {local} {flags} --as-of {CUT}");
            json!({"kind":"cmd","why":why,"argv":command.split_ascii_whitespace().collect::<Vec<_>>()})
        };
        let denied = |code| {
            Outcome::Refused(
                code,
                DENIED,
                Some(follow(
                    "Inspect the permitted local use and its obligations. The requested use remains denied.",
                )),
            )
        };
        let lookup = |name: &str,
                      cut: &str,
                      query: &str,
                      outcome: Outcome|
         -> Result<Expected, String> {
            let command = format!("fwaste --world replay --as-of {cut} source {query} {flags}");
            let verb = query
                .split_ascii_whitespace()
                .next()
                .ok_or("missing source operation")?;
            let valid = query
                .split_once(" --valid-at ")
                .map_or(&cut[..10], |(_, s)| s);
            let mut result = json!({"kind":"report","as_known_at":cut,"valid_at":valid,
                "catalog_digest":self.catalog_pin,"catalog_as_known_at":CUT,"rights_digest":self.rights_pin});
            match name {
                "before" | "valid-only" | "isolated" | "redistribution" | "replaced"
                | "changed-preview" => result = Value::Null,
                "sentinels" => result["sources"] = json!([self.page(5), self.page(4)]),
                "checked-preview" => {
                    result = json!({"kind":"report","plan":{"admissions":[],"effects":[],
                    "commit_supported":false,"expected_exit":0,"expected_refusals":[],"pin":self.catalog_pin,
                    "ready":true,"verbs":["source.rights"]}})
                }
                _ => result["source"] = self.detail(name)?,
            }
            Expected::reply(
                name,
                &format!("source.{verb}"),
                command,
                cut,
                result,
                outcome,
            )
        };
        use Outcome::{Preview, Refused, Success};
        let old = format!("{hh_history} --valid-at 2026-01-01");
        steps.extend([
            lookup(
                "before",
                "2026-01-02T11:59:59Z",
                &hh_status,
                Refused(253, ABSENT, None),
            )?,
            lookup("at", &at(2), &hh_status, Success)?,
            lookup("after", "2026-01-02T12:00:01Z", &hh_status, Success)?,
            lookup(
                "outage",
                &at(3),
                &hh_status,
                Refused(
                    256,
                    "Retry the fetch and publish a complete response. Do not infer absence.",
                    None,
                ),
            )?,
            lookup(
                "quarantine",
                &at(4),
                &drift,
                Refused(
                    254,
                    "Inspect the quarantined schema and revalidate the parser.",
                    None,
                ),
            )?,
            lookup("recovered", &at(5), &drift, Success)?,
            lookup("history", CUT, &hh_history, Success)?,
            lookup("sentinels", CUT, "sentinel", Success)?,
            lookup("valid-only", &at(5), &old, Refused(253, ABSENT, None))?,
            lookup("released-backdate", &at(6), &old, Success)?,
            lookup(
                "earlier-release",
                &at(5),
                &format!("{hh_history} --valid-at 2026-01-05"),
                Success,
            )?,
            lookup(
                "stale",
                CUT,
                &format!("{hh_status} --max-age-days 6"),
                Refused(
                    231,
                    "Request a more recent release within the freshness limit.",
                    None,
                ),
            )?,
            lookup(
                "at-limit",
                CUT,
                &format!("{hh_status} --max-age-days 7"),
                Success,
            )?,
            lookup("isolated", CUT, &format!("{local} --use {T1}"), denied(252))?,
            lookup(
                "redistribution",
                CUT,
                &format!("{local} --use redistribute_derived_database"),
                denied(250),
            )?,
            lookup("local", CUT, &local, Success)?,
            lookup(
                "checked-preview",
                CUT,
                &preview,
                Preview(follow(
                    "Recheck the pins and read the same evidence at this cut.",
                )),
            )?,
            lookup("replaced", CUT, &hh_status, Refused(250, RESTORE, None))?,
            lookup(
                "changed-preview",
                CUT,
                &preview,
                Refused(250, RESTORE, None),
            )?,
            lookup("reopened", CUT, &local, Success)?,
        ]);
        Ok(())
    }
}

pub(in crate::e2e) fn inventory() -> Result<Vec<Expected>, String> {
    let mut steps = Vec::new();
    let pair = Pair::publish(&mut steps)?;
    pair.reads(&mut steps)?;
    Ok(steps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handoff_pins_bind_both_files_and_every_deterministic_reply() {
        let cases = inventory().unwrap();
        assert_eq!(cases.len(), 30);
        let find = |name: &str| cases.iter().find(|item| item.step["step"] == name).unwrap();
        assert_eq!(
            find("received-catalog").digest,
            "sha256:953da497efd5526f3934859d6bfd6648c77ff68d5af36e1969bcee30eb040ca9"
        );
        assert_eq!(
            find("received-rights").digest,
            "sha256:6c161ed22d231cdfd53c62c0e06bf060f1a2e28bf61f3487f518b1f761a08ba9"
        );
        assert_eq!(find("local").digest, find("reopened").digest);
        assert_ne!(find("before").digest, find("at").digest);
        assert_ne!(find("at").digest, find("after").digest);
        assert_ne!(
            find("checked-preview").digest,
            find("changed-preview").digest
        );

        // Exercise just the signed-log reader with a synthetic header. This
        // test has no captures, approval or signing authority.
        let scenario = super::super::by_command("e2e:bd-037").unwrap();
        let mut rows = Vec::new();
        for item in &cases {
            let mut row = item.step.clone();
            let map = row.as_object_mut().unwrap();
            map.remove("verb");
            map.remove("usage_error");
            row["run_id"] = json!("e2e-bd-037-0123456789ab-17");
            row["log"] = json!("ADR-VER-04");
            row["gate"] = json!("GATE-SURF-01");
            row["duration_ms"] = json!(1);
            row["envelope_digest"] = json!(item.digest);
            rows.push(row.to_string());
        }
        let replay =
            |rows: &[String]| scenario.check_log(&(rows.join("\n") + "\n"), "0123456789abcdef");
        assert_eq!(replay(&rows), Ok(()));
        for (index, item) in cases.iter().enumerate() {
            let mut changed = rows.clone();
            changed[index] = changed[index].replace(&item.digest, &pin(b"another capture"));
            let reason = replay(&changed).unwrap_err();
            assert!(reason.contains("dated source handoff"), "{index} {reason}");
        }
        assert_eq!(replay(&rows), Ok(()));
    }
}
