//! Synthetic inputs to exercise the same typed boundary as the local register replay.
//! The actual California and Texas cohorts stay inside the host's private archive.
use fwaste_core::time::Date;
use fwaste_ingest::compile::{
    check_staleness_clock,
    cumulative::{MethodScope, ObservationLineage, QtyMethod, validate_non_circular},
    known_answers::{Calculation, Request, evaluate},
};
use fwaste_ingest::refusals::{IngestError, IngestResult};
use proptest::prelude::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

fn run(data: Value) -> IngestResult<Calculation> {
    evaluate(serde_json::from_value::<Request>(data).expect("input shape"))
}

fn refusal(err: IngestError, code: u16, exit: u8) {
    let r = err.refusal().expect("typed refusal");
    assert_eq!((r.code, r.exit().code()), (code, exit));
    assert!(!r.next().why.is_empty());
}

fn intersection(volume: &str) -> Value {
    json!({"id":"KA-WST-64","revision":1,"inputs":{
        "capacity_mt":"20","plus_minus":"0.1","disposed_mt":"18.6","annual_mt":"0.2",
        "state_mcy":volume,"low_t_cy":"0.50","high_t_cy":"0.90"}})
}

#[test]
fn intersection_depends_on_the_input_and_keeps_both_disjoint_members() {
    let partial = run(intersection("6")).unwrap();
    assert_eq!(partial.values["low_mt"], "3");
    assert_eq!(partial.values["high_mt"], "17/5");
    assert_eq!(partial.values["high_yr"], "17");
    let touching = run(intersection("6.8")).unwrap();
    assert_eq!(touching.values["low_mt"], touching.values["high_mt"]);
    let empty = run(intersection("9")).unwrap();
    let r = empty.refusal.unwrap();
    assert_eq!(r.evidence.len(), 2);
    refusal(r.into(), 904, 4);
    assert_eq!(empty.values["federal_low_mt"], "0");
    assert_eq!(empty.values["federal_high_mt"], "17/5");
    assert_eq!(empty.values["state_low_mt"], "9/2");
    assert_eq!(empty.values["state_high_mt"], "81/10");
    assert!(!empty.values.contains_key("low_yr"));
}

#[test]
fn one_missing_density_endpoint_prevents_conversion() {
    let mut case = intersection("2");
    case["inputs"].as_object_mut().unwrap().remove("low_t_cy");
    refusal(run(case).unwrap_err(), 906, 3);
}

#[test]
fn malformed_revision_and_supplied_answer_are_rejected() {
    let mut case = intersection("2");
    case["revision"] = json!(2);
    refusal(run(case.clone()).unwrap_err(), 541, 8);
    case["inputs"]["expected"] = json!("1.8");
    assert!(serde_json::from_value::<Request>(case).is_err());
    let mut case = intersection("2");
    case["inputs"]["state_mcy"] = json!(2.0);
    assert!(serde_json::from_value::<Request>(case).is_err());
    assert!(serde_json::from_str::<Request>(r#"{"id":"KA-WST-64","id":"KA-WST-63"}"#).is_err());
}

#[test]
fn a_touching_life_bound_is_indeterminate() {
    let result = run(json!({"id":"KA-WST-65","revision":1,"inputs":{
        "base_low_yr":"5","base_high_yr":"9","near_low_yr":"9","near_high_yr":"12",
        "far_low_yr":"1","far_high_yr":"3"}}))
    .unwrap();
    assert_eq!(result.values["near"], "Indeterminate");
    assert_eq!(result.values["far"], "StrictlyGreater");
}

#[test]
fn same_submission_and_expired_source_do_not_corroborate() {
    let a = ObservationLineage {
        reporter: "GHGRP".into(),
        submission_id: "2023".into(),
        source_snapshot: "copy1".into(),
        method: QtyMethod::GhgrpCapacityMinusCumulative,
        scope: MethodScope::SiteDirect,
        vintage_year: 2023,
        t3_isolated: false,
    };
    let b = ObservationLineage {
        reporter: " ghgrp ".into(),
        method: QtyMethod::StateReported,
        source_snapshot: "copy2".into(),
        ..a.clone()
    };
    refusal(validate_non_circular(&a, &b).unwrap_err(), 251, 3);
    let valid = Date::parse("2024-02-28").unwrap();
    check_staleness_clock("SWIS", valid, Date::parse("2024-02-29").unwrap(), 1).unwrap();
    refusal(
        check_staleness_clock("SWIS", valid, Date::parse("2024-03-01").unwrap(), 1).unwrap_err(),
        231,
        4,
    );
}

fn site(id: &str, c: &str) -> Value {
    let rows: Vec<_> = (2021..=2023)
        .map(|year| {
            json!({"facility_id":id,"table":"annual","year":year,
        "reporting_vintage":2023,"t3_isolated":false,"tons":"3","method":"scales"})
        })
        .collect();
    json!({"site_id":id,"capacity_t":c,"annual":rows,"historic":[],"state_st":"1"})
}

fn projected(sites: Vec<Value>, texas: bool) -> Value {
    let mut archive = json!({"sources":{"EPA":"d".repeat(64)},"sites":sites});
    let (id, revision, mut inputs, field) = if texas {
        let indices: Vec<_> = (0..archive["sites"].as_array().unwrap().len()).collect();
        archive["resamples"] = json!(vec![indices; 2000]);
        (
            "KA-WST-92",
            1,
            json!({"source":"P02","through":"2024-08-31","seed":"20261130","draws":"2000"}),
            "cohort_sha256",
        )
    } else {
        archive["captured_at"] = json!("2026-12-01T05:46:49Z");
        (
            "KA-WST-76",
            2,
            json!({"source":"B4","release":"2026-11-30","basis":"st/cy",
            "capacity_band":"0.25","low_st_cy":"0.50","high_st_cy":"0.90","min_a3_t":"1"}),
            "comparison_sha256",
        )
    };
    let raw = archive.to_string();
    inputs[field] = json!(format!("{:x}", Sha256::digest(raw.as_bytes())));
    json!({"id":id,"revision":revision,"inputs":inputs,"archive":raw})
}

fn california() -> Value {
    let mut s = site("A", "11.90718474");
    s.as_object_mut().unwrap().remove("state_st");
    s["day"] = json!("2023-12-31");
    s["state_cy"] = json!("1");
    s
}

#[test]
fn signed_texas_population_includes_negatives_and_all_draws() {
    // 9 t observed plus 8/12 of 3 t. Balances of -1 st and +3 st give median +1.
    let pair = vec![site("A", "10.09281526"), site("B", "13.72155422")];
    let answer = run(projected(pair.clone(), true)).unwrap();
    for (name, want) in [
        ("sites", "2"),
        ("negatives", "1"),
        ("p25", "0"),
        ("p50", "1"),
        ("p75", "2"),
        ("low", "1"),
        ("high", "1"),
    ] {
        assert_eq!(answer.values[name], want);
    }
    let mut input = projected(pair, true);
    let mut raw: Value = serde_json::from_str(input["archive"].as_str().unwrap()).unwrap();
    raw["resamples"][1999][1] = json!(2);
    input["archive"] = json!(raw.to_string());
    refusal(run(input.clone()).unwrap_err(), 530, 8);
    input["inputs"]["cohort_sha256"] =
        json!(format!("{:x}", Sha256::digest(raw.to_string().as_bytes())));
    refusal(run(input).unwrap_err(), 257, 4);
}

#[test]
fn identical_method_totals_collapse_and_conflicts_are_quarantined() {
    let mut s = california();
    let a = run(projected(vec![s.clone()], false)).unwrap();
    let mut duplicate = s["annual"][2].clone();
    duplicate["method"] = json!("alternate");
    duplicate["tons"] = json!("3.00");
    s["annual"].as_array_mut().unwrap().push(duplicate);
    assert_eq!(
        run(projected(vec![s.clone()], false)).unwrap().values,
        a.values
    );
    s["annual"][3]["tons"] = json!("3.01");
    refusal(run(projected(vec![s], false)).unwrap_err(), 254, 4);
}

#[test]
fn invalid_time_or_site_identity_cannot_silently_change_the_sample() {
    let s = california();
    refusal(
        run(projected(vec![s.clone(), s.clone()], false)).unwrap_err(),
        257,
        4,
    );
    for (path, value) in [
        ("/day", json!("2026-12-15")),
        ("/annual/2/facility_id", json!("B")),
        ("/annual/1/year", json!(2019)),
        ("/annual/2/reporting_vintage", json!(2022)),
    ] {
        let mut bad = s.clone();
        *bad.pointer_mut(path).unwrap() = value;
        refusal(run(projected(vec![bad], false)).unwrap_err(), 257, 4);
    }
}

#[test]
fn california_enforces_short_tons_and_active_revision_even_with_identical_numbers() {
    let mut input = projected(vec![california()], false);
    let answer = run(input.clone()).unwrap();
    assert_eq!(answer.values["unit"], "st/cy");
    assert_eq!(answer.values["p50"], "145359237/45359237");
    input["revision"] = json!(1);
    refusal(run(input.clone()).unwrap_err(), 541, 8);
    input["revision"] = json!(2);
    input["inputs"]["basis"] = json!("t/cy");
    refusal(run(input).unwrap_err(), 906, 3);
}

proptest! {
    #[test]
    fn disjoint_aggregate_tables_are_summed_once(h in 1i32..5000,a in 1i32..5000, r in 1i32..1000) {
        let result=run(json!({"id":"KA-WST-63","revision":1,"inputs":{
            "capacity_mt":(h+a+2*r).to_string(),"historic_mt":h.to_string(),"annual_total_mt":a.to_string(),
            "annual_mt":r.to_string()}})).unwrap();
        prop_assert_eq!(&result.values["life_yr"],"2");
        prop_assert_eq!(&result.values["remaining_mt"],&(2*r).to_string());
    }
}
