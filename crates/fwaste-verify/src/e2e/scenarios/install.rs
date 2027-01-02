//! BD-203. The one live value in the proposal is the bare command's clock.
//! All later business decisions use the fixed BD-238 cut. Only the installed
//! reference, the local pack and the synthetic E124 example are read.

use super::quotes::{self, QuotePairs};
use fwaste_wire::envelope::{Determinism, Envelope, World};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

pub(in crate::e2e) const CLOCK: &str = "TRIAGE_UTC";
const CUT: &str = "2026-12-19T00:00:00Z";
const BUNDLE: &str = "sha256:0e2f7af043cf8b565c4af7d622c55803ab35f109631f1111ccea4c6a685284dd";
const SWAP: &str = "sha256:53097e4b1d41af27cad3a7407955d87b9a9a3c2eb4d5bfa071df3cb077cf640e";
const PACK: &str = "wastedb.bundle.check";
const UNITS: &str = "units.convert";
const EXAMPLE: &str = "fwaste:example/e124";
const PROFILE: &[u8] = include_bytes!("../../../../../tests/e2e/gate-decide-01-m0-arm/e124.json");
const MASS: &[&str] = &[
    "fwaste", "units", "convert", "--from", "12.5 st", "--to", "t",
];
const DENSITY: &[&str] = &[
    "fwaste",
    "units",
    "convert",
    "--from",
    "133.5 kg",
    "--to",
    "m3 loose",
    "--density",
    "bd.msw.loose",
];
const SCHEMA: &[&str] = &["fwaste", "robot-docs", "schema", "--verb", "quote.special"];
const PRICES: &[&str] = &[
    "flat-8499",
    "flat-8500",
    "flat-8501",
    "density-7000",
    "normal-3021",
    "normal-3022",
    "normal-6177",
    "normal-6178",
    "common-8500",
    "tiny-1",
];

fn step(name: &str, verb: &str, command: &str) -> Value {
    json!({
        "bead":"BD-203", "step":name, "verb":verb, "command":command,
        "exit_code":0, "refusal_codes":[], "next_actions":[]
    })
}

fn reference(cut: &str) -> Value {
    json!({"kind":"cmd",
        "argv":["fwaste","--as-of",cut,"wastedb","bundle","check","--reference"],
        "why":"Verify the packaged W0 reference and compare the configured pins. Set FWASTE_WASTEDB_ROOT to the verified directory containing packs and sidecar before retrying."
    })
}

/// Construct the entire dynamic prefix for exactly one instant. No arbitrary
/// replacement in the runner's registration, arguments, or captured bytes.
pub(in crate::e2e) fn orientation(cut: &str) -> Value {
    let mut triage = step("bare-triage", "triage", "fwaste");
    triage["next_actions"] = json!([
        reference(cut),
        {"kind":"cmd", "argv":["fwaste","robot-docs","units","--as-of",cut],
         "why":"Check the supported units and material states before retrying a conversion."},
        {"kind":"cmd", "argv":["fwaste","robot-docs","tour","--as-of",cut],
         "why":"ProcurementPriority (heuristic): self-guided orientation to worlds, units, refusals, and schemas"}
    ]);
    json!([
        triage,
        step(
            "reference",
            PACK,
            &format!("fwaste --as-of {cut} wastedb bundle check --reference")
        ),
        step(
            "units",
            "robot-docs.units",
            &format!("fwaste robot-docs units --as-of {cut}")
        ),
        step(
            "tour",
            "robot-docs.tour",
            &format!("fwaste robot-docs tour --as-of {cut}")
        )
    ])
}

fn refused(mut row: Value, status: u8, code: &str, action: Value) -> Value {
    row["exit_code"] = json!(status);
    row["refusal_codes"] = json!([code]);
    row["next_actions"] = json!([action]);
    row
}

pub(super) fn steps(cut: &str) -> Result<Vec<Value>, String> {
    let Value::Array(mut rows) = orientation(cut) else {
        return Err("missing installed orientation".into());
    };
    let local = format!("fwaste --as-of {CUT} wastedb bundle check");
    let context = "--world sim --principal reviewer --mandate 'density review.json'";
    let read = format!(
        "fwaste --as-of {CUT} {context} units convert --from '133.5 kg' --to 'm3 loose' --density bd.msw.loose"
    );
    let pinned = format!(
        "fwaste {context} units convert --density bd.msw.loose --from '133.5 kg' --pin {BUNDLE} --to 'm3 loose' --as-of {CUT}"
    );
    let mut preview = step("density-preview", UNITS, &format!("{read} --plan"));
    preview["next_actions"] = json!([{
        "kind":"cmd", "why":"Recheck the pins and read the same evidence at this cut.",
        "argv":["fwaste","--world","sim","--principal","reviewer","--mandate","density review.json",
                "units","convert","--density","bd.msw.loose","--from","133.5 kg","--pin",BUNDLE,
                "--to","m3 loose","--as-of",CUT]
    }]);
    rows.extend([
        step("schema", "robot-docs.schema", &format!("fwaste robot-docs schema --verb quote.special --as-of {CUT}")),
        refused(step("ambiguous", UNITS, &format!("fwaste units convert --from '10 ton' --to t --as-of {CUT}")),
                3, "FWASTE-REF-100", json!({"kind":"human","argv":[],
                "why":"Name the basis, st or t for mass, HHV or LHV for energy. For kt, confirm the basis and multiply the quantity by 1000 before entering st or t."})),
        step("short-tons", UNITS, &format!("fwaste units convert --from '12.5 st' --to t --as-of {CUT}")),
        refused(step("missing-pack", PACK, &local), 8, "FWASTE-REF-205", reference(CUT)),
        step("compare", PACK, &format!("{local} --reference")),
        step("extract", PACK, &format!("{local} --reference --out wastedb")),
        step("local", PACK, &local),
        preview,
        step("pinned", UNITS, &pinned),
    ]);

    let cases = quotes::steps();
    let quote = |name: &str, case: &str, file: &str| -> Result<Value, String> {
        let id = format!("cli-{case}");
        let mut row = cases
            .iter()
            .find(|s| s["step"] == id)
            .cloned()
            .ok_or("unknown CLI quote")?;
        row["step"] = json!(name);
        row["bead"] = json!("BD-203");
        row["command"] = json!(format!(
            "fwaste quote special --profile {file} --as-of {CUT}"
        ));
        Ok(row)
    };
    rows.extend([
        quote("example","e124","fwaste:example/e124 --plan")?,
        quote("unapproved","unapproved","'reviewed offer.json' --plan")?,
        quote("approved","e124","'reviewed offer.json' --plan")?,
        quote("offer","e124","'reviewed offer.json'")?,
        step("swap", PACK, &local),
        step("same-answer", UNITS, &read),
        refused(step("stale-pack", UNITS, &pinned), 8, "FWASTE-REF-513", json!({
            "kind":"human","argv":[],
            "why":"Restore the reviewed W0 bundle and sidecar matching --pin. Check the installation pins with the release owner before retrying."
        })),
        step("restored", UNITS, &pinned),
    ]);
    for name in PRICES {
        rows.push(quote(name, name, &format!("{name}.json"))?);
    }
    Ok(rows)
}

#[derive(Default)]
pub(in crate::e2e) struct Tour {
    live_cut: Option<String>,
    pinned: Option<Value>,
    example: Option<Value>,
}

fn has_example(items: &Value, wanted: &[&str]) -> bool {
    items.as_array().is_some_and(|a| a.contains(&json!(wanted)))
}

fn check_docs(name: &str, r: &Value, profile: &str) -> bool {
    match name {
        "units" => {
            has_example(&r["examples"], MASS)
                && has_example(&r["examples"], DENSITY)
                && r["refused_mass_spellings"]
                    .as_array()
                    .is_some_and(|v| v.iter().any(|s| s == "ton"))
        }
        "tour" => {
            let Some(steps) = r["steps"].as_array() else {
                return false;
            };
            let examples = json!(steps.iter().map(|s| &s["argv"]).collect::<Vec<_>>());
            r["topic"] == "tour"
                && r["examples"]["e124"]
                    == json!({
                        "name":EXAMPLE, "scope":"synthetic", "text":profile,
                        "sha256":format!("sha256:{:x}", Sha256::digest(PROFILE))
                    })
                && [
                    MASS,
                    SCHEMA,
                    &["fwaste", "wastedb", "bundle", "check", "--reference"],
                    &["fwaste", "quote", "special", "--profile", EXAMPLE, "--plan"],
                ]
                .iter()
                .all(|args| has_example(&examples, args))
        }
        "schema" => {
            r["verbs"].as_array().is_some_and(|verbs| verbs.len() == 1)
                && r["verbs"][0]["built"] == true
                && r["verbs"][0]["id"] == "quote.special"
                && r["verbs"][0]["command"]
                    .as_str()
                    .is_some_and(|s| s.contains("--profile"))
        }
        _ => false,
    }
}

impl Tour {
    pub(in crate::e2e) fn response(
        &mut self,
        name: &str,
        env: Envelope,
    ) -> Result<(), &'static str> {
        let granted = matches!(
            name,
            "density-preview" | "pinned" | "same-answer" | "stale-pack" | "restored"
        );
        if env.world != World::Sim
            || env.determinism != Determinism::Bitwise
            || env.principal.as_deref() != granted.then_some("reviewer")
            || env.mandate.as_deref() != granted.then_some("grant.w0")
            || env.plan_digest.is_some()
            || !env.receipts.is_empty()
            || env.ok != env.result.is_some()
        {
            return Err("expected a read-only simulation with the selected authority");
        }
        if name == "bare-triage" {
            let cut = env
                .next_actions
                .first()
                .and_then(|a| a.argv.get(2))
                .ok_or("missing triage clock")?;
            self.live_cut = Some(cut.clone());
        }
        let cut = if matches!(name, "bare-triage" | "reference" | "units" | "tour") {
            self.live_cut.as_deref().ok_or("missing initial triage")?
        } else {
            CUT
        };
        if env.as_of != cut {
            return Err("installed response changed the observation cut");
        }
        if env.verb == "quote.special" {
            return self.quote(name, env);
        }
        let Some(mut r) = env.result else {
            return match name {
                "ambiguous" | "missing-pack" | "stale-pack" => Ok(()),
                _ => Err("missing installation result"),
            };
        };
        let valid = match name {
            "bare-triage" => {
                r["wastedb"]["status"] == "unavailable_outside_workspace"
                    && r["ranked_next_actions"].as_array().is_some_and(|ranked| {
                        ranked.len() == 3
                            && ranked.iter().zip(&env.next_actions).enumerate().all(
                                |(i, (a, cmd))| {
                                    a["rank"] == i + 1
                                        && a["argv"] == json!(cmd.argv)
                                        && a["why"] == cmd.why
                                },
                            )
                    })
            }
            "units" | "schema" | "tour" => check_docs(
                name,
                &r,
                std::str::from_utf8(PROFILE).map_err(|_| "invalid example")?,
            ),
            "reference" | "compare" | "extract" | "local" | "swap" => {
                let installed = matches!(name, "local" | "swap");
                r["binding_verified"] == true
                    && r["deterministic"] == true
                    && r["within_sidecar_cap"] == true
                    && r["bundle_digest"] == if name == "swap" { SWAP } else { BUNDLE }
                    && r["pack_root_digest"]
                        == if name == "swap" {
                            "sha256:7e3a04ef071bd660d1e9a3c3f782b020164d5ffcfe6a4b1d6b7cf2a3361f2ac7"
                        } else {
                            "sha256:33a2fef9bd1d6fa405170fb931b11c04d6020dccb085382243d472e8b1685d68"
                        }
                    && r["sidecar_root_digest"]
                        == "sha256:37c2231e25bd0701ec53ffe3ac164ec5c4717f4944ef69275dc442b072d46fd3"
                    && if installed {
                        r.get("active_root_checked").is_none()
                    } else {
                        r["active_root_checked"] == false
                    }
            }
            "short-tons" => {
                r["from"]
                    == json!({"amount":"12.5","basis":"as_stated","quantum":"0.1","unit":"st"})
                    && r["representation"]
                        == json!({"kind":"point","value":{
                    "amount":"11.33980925","basis":"as_stated","quantum":"0.00000001","unit":"t"}})
            }
            "density-preview" => {
                r == json!({"kind":"report", "plan":{
                    "verbs":[UNITS], "admissions":[], "effects":[], "commit_supported":false,
                    "ready":true, "expected_exit":0, "expected_refusals":[], "pin":BUNDLE
                }})
            }
            "pinned" => {
                let claim = &r["density_claim"];
                if r["from"]
                    != json!({"amount":"133.5","unit":"kg","basis":"as_stated","quantum":"0.1"})
                    || r["representation"]
                        != json!({"kind":"point","value":{
                        "amount":"1","basis":"loose","quantum":"1","unit":"m3"}})
                    || claim["bundle_digest"] != BUNDLE
                    || claim["claim_id"] != "bd.msw.loose"
                    || claim["claim_digest"]
                        != "sha256:43602cc43829c9891064113d1c42da3d3a2454441b9ca16c4694a003c1626f9f"
                    || claim["density"]
                        != json!({"amount":"133.5","basis":"loose:as_received_wet","quantum":"0.1","unit":"kg/m3"})
                    || r["knowledge"]["estimation"] != "estimated"
                {
                    return Err("different pinned density conversion");
                }
                self.pinned = Some(r);
                true
            }
            "same-answer" | "restored" => {
                // The unrelated OCC edit must leave the selected prior and all its evidence intact.
                if name == "same-answer" {
                    if r["density_claim"]["bundle_digest"] != SWAP {
                        return Err("same result used the original pack");
                    }
                    r["density_claim"]["bundle_digest"] = json!(BUNDLE);
                }
                self.pinned.as_ref() == Some(&r)
            }
            _ => false,
        };
        valid
            .then_some(())
            .ok_or("installed input, example or recovered value differs")
    }

    fn quote(&mut self, name: &str, mut env: Envelope) -> Result<(), &'static str> {
        let baseline = matches!(name, "example" | "approved" | "offer");
        let case = if baseline { "e124" } else { name };
        if let Some(card) = env.result.as_mut() {
            let pin = format!("sha256:{:x}", Sha256::digest(PROFILE));
            let fields = card.as_object_mut().ok_or("invalid quote card")?;
            let plan = matches!(name, "example" | "approved").then(|| {
                json!({
                    "verbs":["quote.special"], "admissions":[], "effects":[],
                    "commit_supported":false, "profile_sha256":pin
                })
            });
            let example = (name == "example").then(|| {
                json!({
                    "scope":"synthetic","name":EXAMPLE,"profile_sha256":pin
                })
            });
            if fields.remove("plan") != plan || fields.remove("example") != example {
                return Err("incorrect profile digest, preview or synthetic scope");
            }
            if name == "example" {
                self.example = Some(card.clone());
            } else if baseline && self.example.as_ref() != Some(card) {
                return Err("local quote differs from the bundled offer");
            }
        }
        // Reuse the BD-238 exact rational endpoint and action checks. Each
        // installed profile is a native read; the WASI pairing belongs to BD-238.
        QuotePairs::default().check(&format!("cli-{case}"), env)
    }
}
