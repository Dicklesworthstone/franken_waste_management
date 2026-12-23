//! BD-238. A cent can be a tie. Neither strict side of the decision includes it.

use fwaste_cli::special::{CardError, card, parse_profile};
use serde_json::{Value, json};
use std::{env, path::Path, process::Command};

fn profile() -> Value {
    serde_json::from_slice(include_bytes!(
        "../../../tests/e2e/gate-decide-01-m0-arm/e124.json"
    ))
    .unwrap()
}

fn priced(p: &Value) -> (Value, Vec<String>) {
    let input = parse_profile(p.to_string().as_bytes()).unwrap();
    let (answer, actions) = card(&input).unwrap();
    assert_eq!(answer["lambda"]["certified"], false);
    if answer["verdict"] == "indeterminate" {
        assert_eq!(answer["action"], Value::Null);
    }
    let why: Vec<_> = actions.into_iter().map(|a| a.why).collect();
    assert!(why.iter().all(|s| !s.contains("cheapest")));
    (answer, why)
}

fn bounds(r: &Value, nonnegative: &str, gain: &str, loss: Option<&str>) {
    assert_eq!(r["robust_accept_price_per_st"], nonnegative);
    assert_eq!(r["first_profitable_price_per_st"], gain);
    assert_eq!(r.get("never_accept_at_or_below_per_st"), Some(&json!(loss)));
}

#[test]
fn an_exact_cent_is_neither_a_gain_nor_a_loss() {
    let mut p = profile();
    p["rate"] = json!("0");
    for (price, verdict, dollars) in [
        ("84.99", "robust_reject", "-5000.00"),
        ("85.00", "indeterminate", "0.00"),
        ("85.01", "robust_accept", "5000.00"),
    ] {
        p["price_per_st"] = json!(price);
        let (r, why) = priced(&p);
        bounds(&r, "85.00", "85.01", Some("84.99"));
        assert_eq!(r["verdict"], verdict);
        for edge in ["worst", "best"] {
            assert_eq!(r["net_pv"][edge], json!({"lo":dollars,"hi":dollars}));
        }
        assert_eq!(r["flips"], json!([]));
        if verdict != "robust_accept" {
            assert!(why.last().unwrap().contains("$85.01/st"));
        }
    }
}

#[test]
fn a_nonintegral_threshold_rounds_to_the_same_cent_for_both_asks() {
    let mut p = profile();
    for (price, verdict) in [
        ("30.21", "robust_reject"),
        ("30.22", "indeterminate"),
        ("61.77", "indeterminate"),
        ("61.78", "robust_accept"),
    ] {
        p["price_per_st"] = json!(price);
        let (r, _) = priced(&p);
        bounds(&r, "61.78", "61.78", Some("30.21"));
        assert_eq!(r["verdict"], verdict);
    }
}

#[test]
fn a_common_annual_discount_factor_cancels_before_comparison() {
    let mut p = profile();
    p["years"] = json!("1");
    p["life_years"] = json!({"lo":"1","hi":"1"});
    for rate in ["0.01", "0.07", "0.125", "0.60"] {
        p["rate"] = json!(rate);
        // (price - 5) * 0.4 = 32 exactly, for every rate.
        for (price, verdict) in [
            ("84.99", "robust_reject"),
            ("85", "indeterminate"),
            ("85.01", "robust_accept"),
        ] {
            p["price_per_st"] = json!(price);
            let (r, why) = priced(&p);
            bounds(&r, "85.00", "85.01", Some("84.99"));
            assert_eq!(r["verdict"], verdict);
            if verdict == "indeterminate" {
                assert_eq!(r["net_pv"]["worst"], json!({"lo":"0.00","hi":"0.00"}));
                assert_eq!(r["flips"][0]["inside_life_set"], false);
                assert!(why[0].contains("breaks even throughout"));
            }
        }
    }
}

#[test]
fn a_root_at_an_endpoint_does_not_separate_the_set() {
    let mut p = profile();
    p["years"] = json!("1");
    p["price_per_st"] = json!("90.60");
    p["life_years"] = json!({"lo":"0","hi":"10"});
    let (r, why) = priced(&p);
    assert_eq!(r["verdict"], "indeterminate");
    assert_eq!(r["robust_accept_price_per_st"], "90.60");
    assert_eq!(r["first_profitable_price_per_st"], "90.61");
    assert_eq!(r["flips"][0]["t_star_years"], "0.00");
    assert_eq!(r["flips"][0]["inside_life_set"], false);
    assert!(why[0].contains("endpoint"));
    p["price_per_st"] = json!("91");
    assert_eq!(priced(&p).0["flips"], json!([]));
    p["price_per_st"] = json!("5");
    assert_eq!(priced(&p).0["flips"], json!([]));
}

#[test]
fn remaining_life_cannot_settle_a_density_only_decision() {
    let mut p = profile();
    p["auf_st_per_cy"]["hi"] = json!("0.8");
    p["price_per_st"] = json!("70");
    p["rate"] = json!("0");
    for life in [json!({"lo":"8","hi":"20"}), json!({"lo":"0","hi":"0"})] {
        p["life_years"] = life;
        let (r, why) = priced(&p);
        bounds(&r, "85.00", "85.01", Some("44.99"));
        assert_eq!(r["verdict"], "indeterminate");
        assert!(why[0].contains("density"));
        assert!(!why[0].contains("life"));
        assert_eq!(r["flips"], json!([]));
    }
}

#[test]
fn long_term_and_a_boundary_below_the_positive_cent_grid() {
    let mut p = profile();
    p["years"] = json!("200");
    p["life_years"] = json!({"lo":"0","hi":"200"});
    p["rate"] = json!("0");
    bounds(&priced(&p).0, "85.00", "85.01", Some("84.99"));
    p["variable_cost_per_st"] = json!("0");
    p["displaced_contribution_per_cy"] = json!("0.001");
    bounds(&priced(&p).0, "0.01", "0.01", None);
    p["displaced_contribution_per_cy"] = json!("0.004");
    bounds(&priced(&p).0, "0.01", "0.02", None);
}

#[test]
fn the_perpetuity_limit_is_a_strict_upper_bound_for_a_finite_term() {
    let mut p = profile();
    p["years"] = json!("200");
    p["life_years"] = json!({"lo":"0","hi":"200"});
    p["rate"] = json!("0.25");
    p["price_per_st"] = json!("4005");
    // At T=0, (4005 - 5) / 0.25 = 200 * 32 / 0.4. The finite term earns less.
    let (r, _) = priced(&p);
    bounds(&r, "4005.01", "4005.01", Some("5.00"));
    assert_eq!(r["verdict"], "indeterminate");
    assert_eq!(r["net_pv"]["worst"], json!({"lo":"-0.01","hi":"0.00"}));
    p["price_per_st"] = json!("4005.01");
    assert_eq!(priced(&p).0["verdict"], "robust_accept");
    p["life_years"]["lo"] = json!("200");
    p["price_per_st"] = json!("5.01");
    let (r, _) = priced(&p);
    assert_eq!(r["net_pv"]["best"], json!({"lo":"3999.99","hi":"4000.00"}));
}

#[test]
fn malformed_or_overflowing_input_cannot_produce_a_price() {
    let p = profile();
    for (key, value, detail) in [
        ("displaced_contribution_per_cy", "0", "positive"),
        ("rate", "0.0000000000000000001", "18 fractional digits"),
        (
            "tons_per_year",
            "1000000000000000000000000000000",
            "overflow",
        ),
    ] {
        let mut changed = p.clone();
        changed[key] = json!(value);
        let err = parse_profile(changed.to_string().as_bytes())
            .and_then(|q| card(&q))
            .unwrap_err();
        assert!(
            matches!(err, CardError::Usage(ref why) if why.contains(detail)),
            "{err:?}"
        );
    }
    let duplicate = p.to_string().replacen('{', r#"{"rate":"0","#, 1);
    assert!(parse_profile(duplicate.as_bytes()).is_err());
}

#[test]
fn replay_cli_against_the_fraction_reference() {
    let run = env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local-bd238".into());
    let bin = Path::new(env!("CARGO_BIN_EXE_fwaste")).parent().unwrap();
    let previous = env::var_os("PATH").unwrap();
    let path = env::join_paths(std::iter::once(bin.to_owned()).chain(env::split_paths(&previous)))
        .unwrap();
    let output = Command::new("timeout")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .env("PATH", path)
        .env("FWASTE_E2E_RUN_ID", &run)
        .args([
            "-k",
            "10",
            "360",
            "python3",
            "-I",
            "-B",
            "tests/e2e/bd-238/replay.py",
            "--cli",
        ])
        .output()
        .unwrap();
    let transcript = String::from_utf8(output.stdout).unwrap();
    assert!(
        output.status.success(),
        "{transcript}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(transcript.lines().count(), 37);
    assert_eq!(
        fwaste_verify::e2e::check_steps(&transcript, &run).unwrap(),
        37
    );
    println!("\n{transcript}");
}
