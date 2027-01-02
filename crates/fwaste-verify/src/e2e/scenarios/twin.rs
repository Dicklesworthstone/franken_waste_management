//! BD-038 checks two synthetic releases and a local Sim forecast. The
//! reviewer may condition the bound, never upgrade either source or witness.
use fwaste_wire::{
    canonical::{from_strict_json, to_canonical_bytes},
    envelope::{Determinism, Envelope, World},
};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::{collections::BTreeMap, fmt::Write as _};

mod forecast;
mod investigation;
mod registration;
pub(super) use registration::steps;

pub(super) const INPUTS: &[&str] = &[
    "tests/e2e/bd-043/pilot-index.json",
    "tests/e2e/bd-043/pilot-cards.json",
    "tests/e2e/bd-038/pilot.py",
    "tests/e2e/bd-038/twin.py",
    "tests/e2e/bd-038/links.py",
    "tests/e2e/step_log.py",
    "tests/e2e/harness.py",
    "tests/e2e/bd-027/cargo_wait.sh",
    "registries/verbs.toml",
    "registries/refusals.toml",
];
const EARLY: &str = "2026-12-01T05:46:55Z";
const LATE: &str = "2026-12-20T20:36:25Z";
const SITE: &str = "hh:2000004";
const SET: &str = "remaining:hh:2000004";
const EDGE: &str = "lmop:24/hh:2000004";
const PEER: &str = "lmop:25/hh:2000004";
const CASES: [(&str, &str, &str); 3] = [
    ("assign", EDGE, "assign"),
    ("peer", PEER, "assign"),
    ("hold", EDGE, "withhold"),
];
const OCC: &str = "38000000000000000000000000000001";
// pilot.py adds listing 25 at workbook row 5, leaving the original filings intact.
const INDEX: &str = "sha256:883f0bb640c7c7e1851170de6b40a16c655bfba7d3c4e04af0b608b0f7e8eb14";
const STATE: &str = "sha256:8f2db44c449df0d864b0a092f36ac8f41360a07b644ae7bb419bccd7189a96e9";

type Checked<T> = Result<T, &'static str>;

fn require(ok: bool, reason: &'static str) -> Checked<()> {
    ok.then_some(()).ok_or(reason)
}

fn bytes(v: &Value) -> Checked<Vec<u8>> {
    to_canonical_bytes(v).map_err(|_| "invalid pilot bytes")
}

fn hash(v: &Value) -> Checked<String> {
    Ok(format!("sha256:{:x}", Sha256::digest(bytes(v)?)))
}

fn grant() -> Value {
    json!({"id":"sim.twin","desk":"disposal","world":"sim","principal":"reviewer",
        "allowed_verbs":["twin.link.review","twin.link.stats","twin.forecast.register","forecast.show","effect.status"],
        "exposure_limits":[],"expires_at_secs":4102444800_i64,"granted_by":"charter",
        "policy_id":"local","policy_quarantined":false})
}

fn descriptor(name: &str) -> Checked<Value> {
    let (_, edge, decision) = CASES
        .into_iter()
        .find(|c| c.0 == name)
        .ok_or("unexpected choice")?;
    let scenario = json!({"format":"fwaste-link-review-v1","world":"sim","scope":"synthetic",
        "index_digest":INDEX,"source_cut":EARLY,"mandate_digest":hash(&grant())?,
        "edge":edge,"alternatives":[if edge==EDGE {PEER} else {EDGE}],"reporter":"2000004",
        "disposition":decision});
    Ok(
        json!({"scenario":scenario,"digest":hash(&scenario)?,"file":format!("{name}.json"),
        "certified":false,"source_records_changed":false}),
    )
}

// Independently assembled in pilot.card from the HH row, both LMOP rows,
// and the three dated notices. No state values belong in the file.
fn card_pin(cut: &str) -> &'static str {
    if cut == EARLY {
        "sha256:546ec3a00e124417628aeceb4f811e3a223014f3108a7a25be2506b995cfdf24"
    } else {
        "sha256:8b8bf2dce34f1fb8ea529ea3e1097f968c1842d51bc606d6b779fd78d8093662"
    }
}

#[derive(Default)]
pub(in crate::e2e) struct Visit {
    admission: forecast::Admission,
    earlier: BTreeMap<String, Value>,
    partial: Option<String>,
}

impl Visit {
    pub(in crate::e2e) fn observation(&mut self, name: &str, raw: &[u8]) -> Checked<()> {
        let v: Value = from_strict_json(raw).map_err(|_| "invalid pilot observer output")?;
        match name {
            "interrupt" => {
                let prefix = v["partial"].as_str().ok_or("no interrupted draft")?;
                require(
                    prefix.len() == 1024
                        && hash(&v["previous"])? == card_pin(EARLY)
                        && v == json!({"signal":"SIGXFSZ","partial":prefix,"previous":v["previous"]}),
                    "interruption did not preserve the previous card",
                )?;
                self.partial = Some(prefix.into());
                self.compare_notices(&v["previous"], "initial")
            }
            "files" => {
                require(
                    hash(&v["card"])? == card_pin(LATE),
                    "replacement is not the dated redacted card",
                )?;
                let mut prefix = String::new();
                for byte in bytes(&v["card"])?.iter().take(512) {
                    write!(&mut prefix, "{byte:02x}").map_err(|_| "cannot encode card prefix")?;
                }
                require(
                    self.partial.as_ref() == Some(&prefix),
                    "draft is not a prefix of the recovery",
                )?;
                let mut choices = json!({});
                for (label, _, _) in CASES {
                    choices[label] = descriptor(label)?["scenario"].clone();
                }
                require(
                    v == json!({"card":v["card"],"choices":choices}),
                    "a saved assignment changed",
                )?;
                self.compare_notices(&v["card"], "replace")
            }
            "disconnect" => self.admission.disconnect(&v),
            _ => Err("unknown twin observation"),
        }
    }

    fn prior(&self, name: &str) -> Checked<&Value> {
        self.earlier.get(name).ok_or("missing earlier twin result")
    }

    fn compare_notices(&self, card: &Value, step: &str) -> Checked<()> {
        require(
            card["state"]["withheld"] == self.prior(step)?["export"]["withheld"],
            "withheld fields or notices differ from the published file",
        )
    }

    pub(in crate::e2e) fn response(&mut self, name: &str, env: Envelope) -> Checked<()> {
        let replay = matches!(name, "other-reader" | "reopen");
        let authorized = matches!(
            name,
            "assign"
                | "assign-plan"
                | "assign-stats"
                | "repeat"
                | "peer"
                | "peer-plan"
                | "peer-stats"
                | "hold"
                | "hold-plan"
                | "hold-stats"
                | "offer"
                | "retry"
                | "witness"
                | "ledger"
                | "status"
        );
        require(
            env.world == if replay { World::Replay } else { World::Sim }
                && env.principal.as_deref() == authorized.then_some("reviewer")
                && env.mandate.as_deref() == authorized.then_some("sim.twin"),
            "the twin caller, world or mandate changed",
        )?;
        let link = env.verb.starts_with("twin.link.");
        if link && env.ok {
            require(
                matches!(&env.determinism,Determinism::FloatProfile{isa,toolchain}
                if !isa.is_empty() && toolchain.starts_with("rust-std-") && toolchain.ends_with("-f64-haversine")),
                "missing link distance profile",
            )?;
        } else {
            require(
                env.determinism == Determinism::Bitwise,
                "unexpected pilot determinism",
            )?;
        }
        if matches!(name, "unapproved" | "no-authority") {
            let class = if name == "unapproved" {
                "EvidenceRequest"
            } else {
                "ForecastRegister"
            };
            let [refusal] = env.refusals.as_slice() else {
                return Err("expected a single authority refusal");
            };
            return require(
                (name != "unapproved" || env.as_of == EARLY)
                    && env.result.is_none()
                    && env.plan_digest.is_none()
                    && env.receipts.is_empty()
                    && env.next_actions == [refusal.next.clone()]
                    && refusal.cause
                        == format!(
                            "verb {:?} ({class}) requires an active Charter mandate",
                            env.verb
                        ),
                "an unauthorized pilot request supplied data or changed its remedy",
            );
        }
        let r = env.result.as_ref().ok_or("missing pilot report")?;
        if matches!(name, "offer" | "retry" | "witness" | "ledger" | "status") {
            return self.admission.response(name, &env, r);
        }
        let cut = match name {
            "revised"
            | "new-queue"
            | "new-contradictions"
            | "replace-plan"
            | "after-queue"
            | "after-contradictions"
            | "reopen"
            | "replace"
            | "settled" => LATE,
            _ => EARLY,
        };
        require(
            env.as_of == cut
                && env.receipts.is_empty()
                && env.plan_digest.is_none()
                && r["kind"] == "report"
                && r["scope"] == "synthetic"
                && r["index_digest"] == INDEX
                && r["permitted_use"] == "internal_t1_lane"
                && r["known_from"] == "2026-12-01T05:46:21Z"
                && r["hh"]
                    == json!({"last_page_at":"2026-12-01T05:44:05Z","vintage":"RY2023","warc_sha256":"b".repeat(64)})
                && r["lmop"]
                    == json!({"captured_at":"2026-12-01T05:46:21Z","release":"2024-09",
                "warc_sha256":"c".repeat(64),"workbook_sha256":"d".repeat(64)})
                && [
                    "current_control_claim",
                    "capacity_disclosure_claim",
                    "decision_grade",
                    "export_authorized",
                ]
                .iter()
                .all(|&field| r[field] == false),
            "wrong pilot release, scope, standing or cut",
        )?;
        let repeats = match name {
            "repeat" => Some("assign"),
            "other-reader" | "reopen" => Some("assign-stats"),
            "initial-read" => Some("inspect"),
            "after-queue" => Some("new-queue"),
            "after-contradictions" => Some("new-contradictions"),
            "historical" => Some("queue"),
            "original-links" => Some("links"),
            _ => None,
        };
        if let Some(first) = repeats {
            return require(
                r == self.prior(first)?,
                "reopening changed the earlier report",
            );
        }
        self.investigate(name, &env.verb, cut, r)?;
        self.earlier
            .insert(name.into(), env.result.ok_or("missing checked report")?);
        Ok(())
    }
}
