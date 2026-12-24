//! BD-084a: `fwaste quote special --profile <file>`, the E124 card in closed form (GATE-DECIDE-01, M0 arm), through
//! the real binary. Each step decodes stdout as a checked `FMT-ENV-1` envelope, holds the process exit to it, and
//! logs one ADR-VER-04 line (run id from `FWASTE_E2E_RUN_ID`).
//!
//! The known-answer rows KA-WST-60, 61, 61b, 61c and 62 run from their register fixtures in
//! `crates/xtask/tests/ka_register.rs`; this file drives the verb, its refusals and its malformed inputs.

#[path = "support/cli_step.rs"]
mod cli_step;

use fwaste_core::claim::{Estimation, EvidenceClass, KnowledgeStatus};
use fwaste_wire::claimcheck;
use fwaste_wire::envelope::{Envelope, NextActionKind};
use fwaste_wire::exact::Exact;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fresh(name: &str) -> Scratch {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("quote-special")
        .join(format!("{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

/// E124 as J2 states it (§4.3): 100,000 st a year for 5 years at $45/st with a $5/st variable cost, 0.40 st/cy,
/// $32/cy displaced contribution, r = 7%, remaining life 8 to 20 years.
fn e124() -> Value {
    json!({
        "format": "fwaste.special_waste_profile.v1",
        "id": "prof-0091",
        "determination": "approval-0091",
        "tons_per_year": "100000",
        "years": "5",
        "price_per_st": "45",
        "variable_cost_per_st": "5",
        "auf_st_per_cy": {"lo": "0.40", "hi": "0.40"},
        "displaced_contribution_per_cy": "32",
        "displaced_basis": "contribution",
        "rate": "0.07",
        "life_years": {"lo": "8", "hi": "20"},
    })
}

/// Run `fwaste quote special --profile <profile>` plus `extra`; return the exit, the envelope and its raw bytes.
fn quote(step: &str, dir: &Scratch, profile: &Value, extra: &[&str]) -> (i32, Envelope, Vec<u8>) {
    let path = format!("{step}.json");
    std::fs::write(dir.0.join(&path), profile.to_string()).unwrap();
    let mut args = vec!["quote", "special", "--profile", path.as_str()];
    args.extend(extra);
    run(step, dir, &args)
}

fn run(step: &str, dir: &Scratch, args: &[&str]) -> (i32, Envelope, Vec<u8>) {
    let started = Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_fwaste"))
        .args(args)
        .current_dir(&dir.0)
        .output()
        .expect("run fwaste");
    let run = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into());
    let (exit, env, _, _) =
        cli_step::checked("GATE-DECIDE-01", "BD-084a", step, args, &run, started, &out);
    (exit, env, out.stdout)
}

/// The dollar figure an outward cent interval certifies: both ends round to it.
fn dollars(iv: &Value) -> String {
    let at = |k: &str| {
        let s = iv[k].as_str().unwrap();
        let (int, frac) = s.split_once('.').unwrap();
        let neg = int.starts_with('-');
        let mut n: i128 = int.trim_start_matches('-').parse().unwrap();
        if frac.parse::<u32>().unwrap() >= 50 {
            n += 1;
        }
        if neg { -n } else { n }
    };
    assert_eq!(at("lo"), at("hi"), "the interval {iv} straddles a dollar");
    at("lo").to_string()
}

#[test]
fn e124_over_life_8_to_20_is_indeterminate_with_its_flip_and_robust_accept_price() {
    let d = fresh("e124");
    let (exit, env, bytes) = quote("e124_indeterminate", &d, &e124(), &[]);
    assert_eq!(exit, 0);
    let r = env.result.clone().unwrap();
    assert_eq!(r["verdict"], json!("indeterminate"));
    // ADR-DECIDE-01: `Indeterminate` names no action.
    assert_eq!(
        (r["kind"].clone(), r["action"].clone()),
        (json!("indeterminate"), Value::Null)
    );
    assert_eq!(r["criterion"], json!("UniformlyDominant"));
    assert_eq!(r["basis"], json!("ContributionPerCy"));
    assert_eq!(r["lambda"]["certified"], json!(false));
    // KA-WST-61: the offer's PV and T*; KA-WST-61b: the nets at the set's ends (T = 8 and T = 20).
    assert_eq!(dollars(&r["offer_pv"]), "16400790");
    assert_eq!(dollars(&r["net_pv"]["worst"]), "-6879574");
    assert_eq!(dollars(&r["net_pv"]["best"]), "6064030");
    assert_eq!(r["flips"].as_array().unwrap().len(), 1, "one AUF, one flip");
    assert_eq!(r["flips"][0]["t_star_years"], json!("13.18"));
    assert_eq!(r["flips"][0]["inside_life_set"], json!(true));
    // KA-WST-62: the robust-accept price.
    assert_eq!(r["robust_accept_price_per_st"], json!("61.78"));
    // Indeterminate never renders one action: its next actions are the separating evidence and the counter-offer.
    assert!(
        env.next_actions
            .iter()
            .all(|n| n.kind == NextActionKind::Human)
    );
    assert_eq!(env.next_actions.len(), 2);
    assert!(
        env.next_actions[0].why.contains("T* = 13.18 yr"),
        "{}",
        env.next_actions[0].why
    );
    assert!(env.next_actions[1].why.contains("$61.78/st"));
    assert!(env.refusals.is_empty());
    // The card is not an acceptance determination.
    assert_eq!(
        serde_json::to_value(env.no_claim).unwrap()["waste_acceptance_determination"],
        json!(false)
    );
    // Deterministic: the same profile gives the same result bytes.
    let (_, again, _) = quote("e124_again", &d, &e124(), &[]);
    assert_eq!(again.result, env.result);
    assert!(!bytes.is_empty());
}

#[test]
fn quote_displays_are_bound_to_their_exact_claims() {
    let d = fresh("claim");
    let mut p = e124();
    p["id"] = json!("0091");
    let (exit, env, _) = quote("quantity-claims", &d, &p, &["--plan"]);
    assert_eq!(exit, 0);
    let r = env.result.unwrap();
    let claims = &r["quantity_claims"];
    assert_eq!(claims["subject"], "profile:0091");
    for (group, class, count) in [
        ("inputs", "assumed", 11),
        ("derived", "derived", 15),
        ("display", "modelled_uncalibrated", 1),
    ] {
        let claim = &claims[group];
        let evidence: EvidenceClass = serde_json::from_value(claim["evidence"].clone()).unwrap();
        assert_eq!(evidence.name(), class);
        let state: KnowledgeStatus = serde_json::from_value(claim["knowledge"].clone()).unwrap();
        assert_eq!(state, KnowledgeStatus::observed(Estimation::Estimated));
        let values = claim["values"].as_object().unwrap();
        assert_eq!(values.len(), count);
        for (path, v) in values {
            let q: Exact = serde_json::from_value(v.clone()).unwrap();
            assert_eq!(r.pointer(path).unwrap(), &json!(q.amount().to_string()));
            let mut bad = r.clone();
            *bad.pointer_mut(path).unwrap() = json!("9999");
            assert!(!claimcheck::check_result(&bad).is_empty(), "{path}");
        }
    }
    assert_eq!(
        claims["derived"]["values"]["/first_profitable_price_per_st"],
        json!({"amount":"61.78", "quantum":"0.01", "unit":"USD/st", "basis":"offer"})
    );
    for (path, change) in [
        ("/quantity_claims", Value::Null),
        ("/quantity_claims/inputs/evidence/class", json!("measured")),
        (
            "/quantity_claims/display/knowledge/estimation",
            json!("known"),
        ),
        (
            "/quantity_claims/derived/values/~1offer_pv~1lo/unit",
            json!("cy"),
        ),
        (
            "/quantity_claims/derived/values/~1net_pv~1worst~1lo/quantum",
            json!("0.1"),
        ),
        (
            "/quantity_claims/derived/values/~1airspace_cy~1hi/basis",
            json!("bank"),
        ),
        (
            "/quantity_claims/derived/values/~1first_profitable_price_per_st/amount",
            json!("61.77"),
        ),
        ("/profile", json!("91")),
        ("/inputs/years", json!(5)),
        ("/inputs/rate", json!("0.07e0")),
        ("/lambda/certified", json!(true)),
        ("/basis", json!("Gross")),
        ("/kind", json!("report")),
    ] {
        let mut bad = r.clone();
        *bad.pointer_mut(path).unwrap() = change;
        assert!(!claimcheck::check_result(&bad).is_empty(), "{path}");
    }
    // Neither an extra field nor a key that looks like a legitimate path has a binding.
    for key in ["other", "inputs.rate", "/inputs/rate"] {
        let mut bad = r.clone();
        bad[key] = json!("0.07");
        assert!(
            claimcheck::check_result(&bad)
                .iter()
                .any(|e| e.rule == claimcheck::BARE_NUMBER)
        );
    }
    let mut injected = r;
    injected["plan"]["effects"] = json!([1]);
    injected["quantity_claims"]["derived"]["values"]["/plan/effects/0"] =
        injected["quantity_claims"]["inputs"]["values"]["/inputs/years"].clone();
    assert!(!claimcheck::check_result(&injected).is_empty());
}

#[test]
fn outside_the_flip_the_card_is_robust_either_way() {
    let d = fresh("robust");
    let mut late = e124();
    late["life_years"] = json!({"lo": "20", "hi": "40"});
    let (exit, env, _) = quote("e124_life_20_40", &d, &late, &[]);
    assert_eq!(exit, 0);
    let r = env.result.unwrap();
    assert_eq!(r["verdict"], json!("robust_accept"));
    assert_eq!(
        (r["kind"].clone(), r["action"].clone()),
        (json!("robust"), json!("accept"))
    );
    assert_eq!(dollars(&r["net_pv"]["worst"]), "6064030");
    assert_eq!(dollars(&r["net_pv"]["best"]), "13729575");
    assert_eq!(r["flips"][0]["inside_life_set"], json!(false));
    assert!(env.next_actions.is_empty());
    let mut early = e124();
    early["life_years"] = json!({"lo": "8", "hi": "13"});
    let (_, env, _) = quote("e124_life_8_13", &d, &early, &[]);
    let r = env.result.unwrap();
    assert_eq!(r["verdict"], json!("robust_reject"));
    assert_eq!(dollars(&r["net_pv"]["best"]), "-197788");
    assert_eq!(env.next_actions.len(), 1);
    assert!(env.next_actions[0].why.contains("$61.78/st"));
    // An AUF interval widens the price: the worst corner is the lowest AUF (KA-WST-62: $69.89 at 0.35 st/cy).
    let mut wide = e124();
    wide["auf_st_per_cy"] = json!({"lo": "0.35", "hi": "0.45"});
    let (_, env, _) = quote("e124_auf_035_045", &d, &wide, &[]);
    let r = env.result.unwrap();
    assert_eq!(r["robust_accept_price_per_st"], json!("69.89"));
    assert_eq!(r["flips"].as_array().unwrap().len(), 2);
    // Undiscounted, the life does not matter (KA-WST-60 rev 2): −$20,000,000 at every T.
    let mut flat = e124();
    flat["rate"] = json!("0");
    let (_, env, _) = quote("e124_undiscounted", &d, &flat, &[]);
    let r = env.result.unwrap();
    assert_eq!(
        (r["verdict"].clone(), dollars(&r["net_pv"]["worst"])),
        (json!("robust_reject"), "-20000000".to_string())
    );
    assert_eq!(r["flips"][0]["t_star_years"], Value::Null);
}

#[test]
fn each_refusal_reaches_the_envelope_with_its_code_and_next_action() {
    let d = fresh("refusals");
    let mut cases: Vec<(&str, Value, &str, i32)> = Vec::new();
    let mut p = e124();
    p.as_object_mut().unwrap().remove("determination");
    cases.push(("unprofiled", p, "FWASTE-REF-808", 3));
    let mut p = e124();
    p["objective"] = json!("internalization_rate");
    cases.push(("internalization_rate_objective", p, "FWASTE-REF-174", 3));
    let mut p = e124();
    p["objective"] = json!("tons_accepted");
    cases.push(("local_kpi_objective", p, "FWASTE-REF-185", 3));
    // KA-WST-60 rev 1's error: gross gate revenue on the displaced side against contribution on the offer.
    let mut p = e124();
    p["displaced_basis"] = json!("gross");
    cases.push(("mixed_bases", p, "FWASTE-REF-122", 3));
    for (step, profile, code, exit) in cases {
        let (got, env, _) = quote(step, &d, &profile, &[]);
        assert_eq!((got, env.refusals.len()), (exit, 1), "{step}");
        assert_eq!(env.refusals[0].code, code, "{step}");
        assert!(env.result.is_none(), "{step}: a refused card has no result");
        assert_eq!(env.next_actions.len(), 1, "{step}");
        assert_eq!(env.refusals[0].next, env.next_actions[0], "{step}");
    }
    let mut p = e124();
    p.as_object_mut().unwrap().remove("determination");
    let (_, env, _) = quote("unprofiled_next", &d, &p, &[]);
    // The Appendix I entry is an M1 screen. The actual incident requires a human decision.
    assert_eq!(
        fwaste_core::refusal::RefCode::Ref808.next().argv,
        ["fwaste", "accept", "screen", "--profile"]
    );
    assert_eq!(env.next_actions[0].kind, NextActionKind::Human);
    assert!(env.next_actions[0].argv.is_empty());
    assert_eq!(
        env.next_actions[0].why,
        "Ask the authorized waste acceptance reviewer for a determination on this profile. Only if approved, enter the approval reference in determination and request a new quote. A quote cannot approve waste."
    );
    assert!(env.receipts.is_empty());
    assert!(env.plan_digest.is_none());
}

#[test]
fn malformed_calls_and_profiles_are_usage_errors() {
    let d = fresh("usage");
    let (exit, _, _) = run("no_profile", &d, &["quote", "special"]);
    assert_eq!(exit, 2);
    let (exit, _, _) = run(
        "absent_profile",
        &d,
        &["quote", "special", "--profile", "absent.json"],
    );
    assert_eq!(exit, 5, "an unreadable profile is a missing input");
    let (exit, env, _) = quote("site_at_m0", &d, &e124(), &["--site", "lf-01"]);
    assert_eq!(exit, 2);
    assert!(
        env.next_actions[0].why.contains("M1"),
        "{}",
        env.next_actions[0].why
    );
    let mut bad: Vec<(&str, Value)> = Vec::new();
    let mut p = e124();
    p["rate"] = json!(0.07);
    bad.push(("inexact_rate", p));
    let mut p = e124();
    p["comment"] = json!("x");
    bad.push(("unknown_field", p));
    let mut p = e124();
    p["format"] = json!("v0");
    bad.push(("wrong_format", p));
    let mut p = e124();
    p["auf_st_per_cy"] = json!({"lo": "0.45", "hi": "0.35"});
    bad.push(("auf_reversed", p));
    let mut p = e124();
    p["life_years"] = json!({"lo": "20", "hi": "8"});
    bad.push(("life_reversed", p));
    let mut p = e124();
    p["years"] = json!("0");
    bad.push(("no_years", p));
    let mut p = e124();
    p["displaced_basis"] = json!("market");
    bad.push(("unknown_basis", p));
    for (step, profile) in bad {
        let (exit, env, _) = quote(step, &d, &profile, &[]);
        assert_eq!((exit, env.refusals.len()), (2, 0), "{step}");
        assert!(
            !env.next_actions.is_empty(),
            "{step}: a usage error says what to fix"
        );
    }
}
