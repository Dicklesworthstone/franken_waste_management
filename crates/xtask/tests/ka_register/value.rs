//! Check both bases, the precise rounding discrepancy, each stale
//! revision, and reassignment independently of the selector's output.
use super::{once, register, step, texts};
use fwaste_core::{Ratio, RefCode};
use fwaste_wire::noclaim::NoClaimFlags;
use serde_json::{Value, json};
use std::time::Instant;
use xtask::ka::{Register, VALUE_IDS};

fn q(v: &Value) -> Ratio {
    let part = |k: &str| v[k].as_str().unwrap().parse().unwrap();
    Ratio::new(part("num"), part("den")).unwrap()
}

#[test]
fn value_answers_preserve_the_disagreement_and_the_other_eight_measurements() {
    let start = Instant::now();
    let reg = register();
    assert_eq!(
        VALUE_IDS,
        [
            "KA-WST-04",
            "KA-WST-40",
            "KA-WST-41",
            "KA-WST-42",
            "KA-WST-43",
            "KA-WST-44",
            "KA-WST-45",
            "KA-WST-58",
            "KA-WST-86"
        ]
    );
    let mut rows = Vec::new();
    let diff = reg.check_value_answers(None, |r| rows.push(r)).unwrap_err();
    assert_eq!(diff.code, RefCode::Ref531);
    assert_eq!(diff.exit().code(), 8);
    assert!(diff.cause.contains("KA-WST-41 rev 2"));
    assert!(diff.cause.contains("-4217857") && diff.cause.contains("-4217858"));
    assert_eq!(rows.len(), VALUE_IDS.len());
    for (id, row) in VALUE_IDS.iter().copied().zip(&rows) {
        let rev = match id {
            "KA-WST-04" => 3,
            "KA-WST-86" => 1,
            _ => 2,
        };
        let f = reg.fixture(id, rev).unwrap();
        let mut single = Vec::new();
        let result = reg.check_value_answers(Some((id, Some(rev))), |r| single.push(r));
        assert_eq!(single.as_slice(), std::slice::from_ref(row));
        assert_eq!(row["id"], id);
        assert_eq!(row["revision"], rev);
        assert_eq!(row["inputs"], json!(f.inputs));
        assert_eq!(row["expected"], json!(f.expected));
        assert_eq!(row["synthetic"], true);
        assert_eq!(row["signed"], false);
        assert_eq!(row["no_claim"], json!(NoClaimFlags::NONE));
        if id == "KA-WST-41" {
            assert_eq!(result.unwrap_err().code, RefCode::Ref531);
            assert_eq!(row["matches"], false);
            let printed = &row["exact"]["difference_of_displayed_usd"];
            assert_eq!(printed, "-4217857");
            assert_eq!(*printed, row["expected"]["net_usd"]);
            let actual = row["actual"].as_object().unwrap();
            assert_eq!(actual.len(), f.expected.len());
            assert_eq!(actual["net_usd"], "-4217858");
            for (key, expected) in f.expected {
                if key != "net_usd" {
                    assert_eq!(actual[key].as_str(), Some(expected.as_str()));
                }
            }
        } else {
            result.unwrap();
            assert_eq!(row["matches"], true);
            assert_eq!(row["actual"], row["expected"]);
        }
    }
    let by_id = |id: &str| rows.iter().find(|r| r["id"] == id).unwrap();
    let metric = &by_id("KA-WST-04")["exact"]["negative_metric_control"];
    assert_eq!(
        q(&metric["st"]),
        Ratio::new(50_000_000_000_000, 90_718_474).unwrap()
    );
    let minus = Ratio::int(-20_000_000).unwrap();
    for id in ["KA-WST-04", "KA-WST-40"] {
        assert_eq!(q(&by_id(id)["exact"]["net_usd"]), minus);
    }
    let years = &by_id("KA-WST-41")["exact"]["years"];
    assert_eq!(years.as_array().unwrap().len(), 10);
    assert_eq!(q(&years[8]["displaced_cy"]), Ratio::int(250_000).unwrap());
    assert_eq!(q(&years[9]["displaced_cy"]), Ratio::int(1_000_000).unwrap());
    let ten = &by_id("KA-WST-42")["exact"];
    for name in ["crossing", "gross_control_crossing"] {
        assert!(q(&ten[name]["lower_net_usd"]["hi"]) < Ratio::ZERO);
        assert!(q(&ten[name]["upper_net_usd"]["lo"]) > Ratio::ZERO);
    }
    assert!(q(&ten["crossing"]["net_at_displayed_rate_usd"]["hi"]).is_negative());
    assert_eq!(
        q(&by_id("KA-WST-58")["exact"]["required_spare_st_per_year"]),
        Ratio::int(162_500).unwrap()
    );
    let cases = &by_id("KA-WST-86")["exact"]["states"];
    assert_eq!(cases["kink"]["nonunique"], true);
    assert_eq!(cases["crossing"]["nonunique"], false);
    assert!(cases["exhausted"]["prices"]["minus_one_usd"].is_null());
    assert_eq!(q(&cases["slack"]["prices"]["min_per_cy"]), Ratio::ZERO);
    assert_eq!(
        q(&cases["crossing"]["prices"]["minus_one_usd"]),
        Ratio::new(1391, 80).unwrap()
    );
    step(
        "value_answers_preserve_the_disagreement_and_the_other_eight_measurements",
        start,
        &serde_json::to_vec(&rows).unwrap(),
        &["FWASTE-REF-531"],
    );
}

#[test]
fn the_value_selector_never_replays_another_basis_or_an_unlocked_or_reassigned_case() {
    let start = Instant::now();
    let reg = register();
    let no_output = |_: Value| panic!("measured a refused fixture");
    for id in VALUE_IDS {
        let active = reg.row(id).unwrap().active().revision;
        for rev in (0..active).chain([active + 1]) {
            let why = reg
                .check_value_answers(Some((id, Some(rev))), no_output)
                .unwrap_err();
            assert_eq!(why.code, RefCode::Ref541);
        }
        assert_eq!(
            reg.airspace_answers(Some((id, None))).unwrap_err().code,
            RefCode::Ref541
        );
        assert_eq!(
            reg.route_answers(Some((id, None))).unwrap_err().code,
            RefCode::Ref541
        );
    }
    for other in [
        "KA-WST-05",
        "KA-WST-07",
        "KA-WST-22",
        "KA-WST-60",
        "KA-WST-99",
    ] {
        assert_eq!(
            reg.check_value_answers(Some((other, None)), no_output)
                .unwrap_err()
                .code,
            RefCode::Ref541
        );
    }
    let (raw, lock) = texts();
    for (old, new) in [
        (
            r#"metric_price_per_t = "45""#,
            r#"metric_price_per_t = "40""#,
        ),
        (r#"net_usd = "-4217857""#, r#"net_usd = "-4217858""#),
        (
            r#"break_even_percent = "10.58""#,
            r#"break_even_percent = "8.73""#,
        ),
        (
            r#"path_capacity = "sufficient_for_displacement""#,
            r#"path_capacity = "exhausted""#,
        ),
        (
            r#"synthetic_rival_per_st = "59""#,
            r#"synthetic_rival_per_st = "47""#,
        ),
    ] {
        let rejected = Register::parse(&once(&raw, old, new), &lock).unwrap_err();
        assert_eq!(rejected.code, RefCode::Ref538);
    }
    let wrong = once(
        &raw,
        "id = \"KA-WST-43\"\nmodule = \"fwaste-disposal::lambda\"",
        "id = \"KA-WST-43\"\nmodule = \"fwaste-core::units\"",
    );
    let moved = Register::parse(&wrong, &lock).unwrap();
    assert_eq!(
        moved.check_value_answers(None, no_output).unwrap_err().code,
        RefCode::Ref541
    );
    step(
        "the_value_selector_never_replays_another_basis_or_an_unlocked_or_reassigned_case",
        start,
        wrong.as_bytes(),
        &["FWASTE-REF-538", "FWASTE-REF-541"],
    );
}
