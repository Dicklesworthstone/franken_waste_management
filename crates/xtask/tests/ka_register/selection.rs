//! The same dispatch as ka_select --synthetic, including the CLI card.
use super::{once, register, step, synthetic, texts};
use fwaste_core::RefCode;
use fwaste_wire::noclaim::NoClaimFlags;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::time::Instant;
use xtask::ka::{Register, TWIN_IDS};

#[test]
fn the_synthetic_selector_measures_the_entire_non_ingest_set() {
    let start = Instant::now();
    let reg = register();
    let mut all = Vec::new();
    let disagreement = synthetic::run(&reg, None, &mut all).unwrap_err();
    assert_eq!(disagreement.code, RefCode::Ref531);
    assert!(disagreement.cause.contains("KA-WST-41 rev 2"));
    assert_eq!(all.len(), 68);
    let mut ids = BTreeSet::new();
    for row in &all {
        let id = row["id"].as_str().unwrap();
        assert!(ids.insert(id));
        assert!(!TWIN_IDS.contains(&id));
        let rev = reg.row(id).unwrap().active().revision;
        let f = reg.fixture(id, rev).unwrap();
        assert_eq!(row["revision"], rev);
        assert_eq!(row["inputs"], json!(f.inputs));
        assert_eq!(row["expected"], json!(f.expected));
        assert_eq!(row["synthetic"], true);
        assert_eq!(row["signed"], false);
        assert_eq!(row["no_claim"], json!(NoClaimFlags::NONE));
        if id == "KA-WST-41" {
            assert_eq!(row["matches"], false);
            assert_eq!(row["expected"]["net_usd"], "-4217857");
            assert_eq!(row["actual"]["net_usd"], "-4217858");
        } else {
            assert_eq!(row["matches"], true);
            assert_eq!(row["actual"], row["expected"]);
        }
        for r in [None, Some(rev)] {
            let mut single = Vec::new();
            let result = synthetic::run(&reg, Some((id, r)), &mut single);
            if id == "KA-WST-41" {
                assert_eq!(result.unwrap_err().code, RefCode::Ref531);
            } else {
                result.unwrap();
            }
            assert_eq!(single.as_slice(), std::slice::from_ref(row));
        }
    }
    ids.extend(TWIN_IDS);
    assert_eq!(ids.len(), 75);
    assert_eq!(
        ids,
        reg.rows()
            .iter()
            .filter(|r| r.active().runner.is_some())
            .map(|r| r.id.as_str())
            .collect()
    );
    let by_id = |id: &str| all.iter().find(|r| r["id"] == id).unwrap();
    assert_eq!(by_id("KA-WST-01")["actual"]["density_kg_per_m3"], "711.93");
    assert_eq!(
        by_id("KA-WST-02")["exact"]["no_year_basis"]["code"],
        "FWASTE-REF-120"
    );
    assert_eq!(by_id("KA-WST-03")["actual"]["w_wet_of_dry"], "0.20");
    assert_eq!(by_id("KA-WST-66")["actual"]["million_st_b"], "11.6845");
    let cards = |id: &str| &by_id(id)["exact"]["cards"];
    assert_eq!(cards("KA-WST-60")["base"]["verdict"], "robust_reject");
    assert_eq!(
        cards("KA-WST-61")["base"]["flips"][0]["inside_life_set"],
        true
    );
    for (key, t) in [("a", "8"), ("b", "13"), ("c", "20"), ("d", "40")] {
        let c = &cards("KA-WST-61b")[key];
        assert_eq!(c["inputs"]["life_years"], json!({"lo":t,"hi":t}));
        assert_eq!(c["net_pv"]["worst"], c["net_pv"]["best"]);
    }
    assert_eq!(
        cards("KA-WST-61c")["a"]["flips"][0]["inside_life_set"],
        false
    );
    assert_eq!(
        cards("KA-WST-61c")["b"]["flips"][0]["inside_life_set"],
        true
    );
    for (key, price) in [("a", "61.78"), ("b", "69.89"), ("c", "55.47")] {
        assert_eq!(cards("KA-WST-62")[key]["robust_accept_price_per_st"], price);
    }
    step(
        "the_synthetic_selector_measures_the_entire_non_ingest_set",
        start,
        &serde_json::to_vec(&all).unwrap(),
        &["FWASTE-REF-531"],
    );
}

#[test]
fn the_synthetic_selector_refuses_stale_unassigned_and_ingest_cases() {
    let start = Instant::now();
    let reg = register();
    let mut out = Vec::<Value>::new();
    for id in TWIN_IDS {
        let why = synthetic::run(&reg, Some((id, None)), &mut out).unwrap_err();
        assert_eq!(why.code, RefCode::Ref541);
        assert!(why.cause.contains("ka_twin"));
    }
    for (id, rev) in [
        ("KA-WST-01", Some(1)),
        ("KA-WST-60", Some(1)),
        ("KA-WST-61b", Some(2)),
        ("KA-WST-62", Some(1)),
        ("KA-WST-66", Some(0)),
        ("KA-WST-30", None),
        ("KA-WST-999", None),
    ] {
        assert_eq!(
            synthetic::run(&reg, Some((id, rev)), &mut out)
                .unwrap_err()
                .code,
            RefCode::Ref541
        );
    }
    let (raw, lock) = texts();
    for (old, new) in [
        (r#"w_dry = "0.25""#, r#"w_dry = "0.23""#),
        (r#"life_d = "40""#, r#"life_d = "41""#),
        (r#"t_star_rate_a = "20.63""#, r#"t_star_rate_a = "20.62""#),
    ] {
        assert_eq!(
            Register::parse(&once(&raw, old, new), &lock)
                .unwrap_err()
                .code,
            RefCode::Ref538
        );
    }
    for (id, module) in [
        ("KA-WST-03", "fwaste-core::units"),
        ("KA-WST-61c", "E124 card (lambda + cli)"),
    ] {
        let old = format!("id = \"{id}\"\nmodule = \"{module}\"");
        let new = format!("id = \"{id}\"\nmodule = \"fwaste-disposal::transfer\"");
        let moved = Register::parse(&once(&raw, &old, &new), &lock).unwrap();
        assert_eq!(
            synthetic::run(&moved, Some((id, None)), &mut out)
                .unwrap_err()
                .code,
            RefCode::Ref541
        );
    }
    assert!(out.is_empty());
    let f = reg.fixture("KA-WST-66", 1).unwrap();
    let mut missing = json!(f.expected);
    missing.as_object_mut().unwrap().remove("million_st_b");
    let mut extra = json!(f.expected);
    extra["other"] = json!("0");
    for bad in [missing, extra] {
        let error = xtask::ka::answer(f, bad, Value::Null).unwrap_err();
        assert!(matches!(error, fwaste_core::CoreError::Refused(r) if r.code == RefCode::Ref541));
    }
    step(
        "the_synthetic_selector_refuses_stale_unassigned_and_ingest_cases",
        start,
        raw.as_bytes(),
        &["FWASTE-REF-538", "FWASTE-REF-541"],
    );
}
