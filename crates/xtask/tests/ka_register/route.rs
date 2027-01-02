//! BD-024. Check the locked route calculations independently of the display values.
use super::{once, register, step, texts};
use fwaste_core::{Ratio, RefCode};
use fwaste_wire::noclaim::NoClaimFlags;
use serde_json::{Value, json};
use std::time::Instant;
use xtask::ka::{ROUTE_IDS, Register};

fn answer(id: &str) -> Value {
    let reg = register();
    let mut rows = reg.route_answers(Some((id, Some(1)))).unwrap();
    assert_eq!(rows.len(), 1);
    let row = rows.pop().unwrap();
    let f = reg.fixture(id, 1).unwrap();
    assert_eq!(row["id"], id);
    assert_eq!(row["revision"], 1);
    assert_eq!(row["inputs"], json!(f.inputs));
    assert_eq!(row["actual"], json!(f.expected));
    assert_eq!(row["synthetic"], true);
    assert_eq!(row["signed"], false);
    assert_eq!(row["no_claim"], json!(NoClaimFlags::NONE));
    row
}

fn q(v: &Value) -> Ratio {
    let n = |key: &str| v[key].as_str().unwrap().parse().unwrap();
    Ratio::new(n("num"), n("den")).unwrap()
}

#[test]
fn ka_wst_22() {
    let start = Instant::now();
    let report = answer("KA-WST-22");
    let values = &report["exact"];
    // 0.15 metric tonnes in the locked text. The two-account
    // comparison separately measures 300 lb (= 136,077,711,000 µg).
    assert_eq!(values["lift_ug"], "150000000000");
    assert_eq!(q(&values["disposal_usd"]), Ratio::int(9).unwrap());
    for (name, mins, numerator) in [
        ("same_address", 5, 119),
        ("detour", 20, -46),
        ("extra_dump", 50, -376),
    ] {
        assert_eq!(q(&values[name]["extra_minutes"]), Ratio::int(mins).unwrap());
        assert_eq!(
            q(&values[name]["delta_usd"]),
            Ratio::new(numerator, 6).unwrap()
        );
    }
    step(
        "ka_wst_22",
        start,
        &serde_json::to_vec(&report).unwrap(),
        &[],
    );
}

#[test]
fn ka_wst_23() {
    let start = Instant::now();
    let report = answer("KA-WST-23");
    for (grade, body_lb, limit, dumps) in [
        ("light", 14_000, "V", "3"),
        ("medium", 22_400, "V", "2"),
        ("heavy", 26_600, "W", "2"),
    ] {
        let row = &report["exact"][grade];
        assert_eq!(q(&row["body_st"]), Ratio::new(body_lb, 2000).unwrap());
        assert_eq!(q(&row["weight_st"]), Ratio::new(25, 2).unwrap());
        assert_eq!(
            q(&row["payload_st"]),
            Ratio::new(body_lb.min(25_000), 2000).unwrap()
        );
        assert_eq!(report["actual"][format!("{grade}_limit")], limit);
        assert_eq!(report["actual"][format!("{grade}_dumps")], dumps);
    }
    step(
        "ka_wst_23",
        start,
        &serde_json::to_vec(&report).unwrap(),
        &[],
    );
}

#[test]
fn ka_wst_24() {
    let start = Instant::now();
    let report = answer("KA-WST-24");
    let exact = &report["exact"];
    assert_eq!(q(&exact["above_st"]), Ratio::new(177, 20).unwrap());
    assert_eq!(q(&exact["through_st"]), Ratio::int(9).unwrap());
    assert_eq!(q(&exact["amortized_usd"]), Ratio::new(11, 8).unwrap());
    for end in [0, 1] {
        assert_eq!(q(&exact["fixed"]["probability_bounds"][end]), Ratio::ONE);
        assert_eq!(
            q(&exact["fixed"]["usd_bounds"][end]),
            Ratio::new(165, 2).unwrap()
        );
    }
    // Independently rounded to nine places with statistics.NormalDist
    // (the two CDF differences in tests/e2e/bd-239/test_insertion.py).
    for (case, billionths) in [("near", 6_840_330_586), ("far", 3_007_652_528)] {
        let check = Ratio::new(billionths, 1_000_000_000).unwrap();
        let [lo, hi] = [0, 1].map(|end| q(&exact[case]["usd_bounds"][end]));
        assert!(lo < check && check < hi);
        assert!(hi.checked_sub(lo).unwrap() < Ratio::new(1, 1000).unwrap());
    }
    step(
        "ka_wst_24",
        start,
        &serde_json::to_vec(&report).unwrap(),
        &[],
    );
}

#[test]
fn route_selection_checks_the_module_revision_inputs_and_answers() {
    assert_eq!(ROUTE_IDS, ["KA-WST-22", "KA-WST-23", "KA-WST-24"]);
    let reg = register();
    assert_eq!(reg.route_answers(None).unwrap(), ROUTE_IDS.map(answer));
    for id in ROUTE_IDS {
        for rev in [0, 2] {
            assert_eq!(
                reg.route_answers(Some((id, Some(rev)))).unwrap_err().code,
                RefCode::Ref541
            );
        }
        assert_eq!(
            reg.stream_answers(Some((id, None))).unwrap_err().code,
            RefCode::Ref541
        );
        assert_eq!(
            reg.airspace_answers(Some((id, None))).unwrap_err().code,
            RefCode::Ref541
        );
    }
    assert_eq!(
        reg.route_answers(Some(("KA-WST-80", None)))
            .unwrap_err()
            .code,
        RefCode::Ref541
    );
    let (reg, lock) = texts();
    for (old, new) in [
        (r#"lift_t = "0.15""#, r#"lift_st = "0.15""#),
        (
            r#"extra_dump_usd = "-62.6667""#,
            r#"extra_dump_usd = "62.6667""#,
        ),
        (r#"tare_lb = "33000""#, r#"tare_lb = "32000""#),
        (r#"heavy_limit = "W""#, r#"heavy_limit = "V""#),
        (r#"daily_sigma_st = "0.72""#, r#"daily_sigma_st = "0.00""#),
        (r#"near_usd = "6.84""#, r#"near_usd = "1.38""#),
    ] {
        assert_eq!(
            Register::parse(&once(&reg, old, new), &lock)
                .unwrap_err()
                .code,
            RefCode::Ref538
        );
    }
    let wrong = once(
        &reg,
        "id = \"KA-WST-23\"\nmodule = \"fwaste-collect::{route,routeday}\"",
        "id = \"KA-WST-23\"\nmodule = \"fwaste-core::units\"",
    );
    let changed = Register::parse(&wrong, &lock).unwrap();
    assert_eq!(
        changed.route_answers(None).unwrap_err().code,
        RefCode::Ref541
    );
}
