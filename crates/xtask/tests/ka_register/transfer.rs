//! Inspect the unrounded costs and the out-of-support diagnostics as
//! well as every published answer. The lock must survive re-evaluation.
use super::{once, register, step, texts};
use fwaste_core::{Ratio, RefCode};
use fwaste_wire::noclaim::NoClaimFlags;
use serde_json::{Value, json};
use std::time::Instant;
use xtask::ka::{Register, TRANSFER_IDS};

fn q(v: &Value) -> Ratio {
    let part = |k: &str| v[k].as_str().unwrap().parse().unwrap();
    Ratio::new(part("num"), part("den")).unwrap()
}

#[test]
fn the_transfer_selector_uses_each_declared_basis_and_reports_time_only() {
    let start = Instant::now();
    let reg = register();
    assert_eq!(
        TRANSFER_IDS,
        [
            "KA-WST-26",
            "KA-WST-27",
            "KA-WST-28",
            "KA-WST-29",
            "KA-WST-49"
        ]
    );
    let rows = reg.transfer_answers(None).unwrap();
    assert_eq!(rows.len(), TRANSFER_IDS.len());
    for (row, id) in rows.iter().zip(TRANSFER_IDS) {
        let rev = if id == "KA-WST-49" { 2 } else { 1 };
        let f = reg.fixture(id, rev).unwrap();
        assert_eq!(row["id"], id);
        assert_eq!(row["revision"], rev);
        assert_eq!(row["inputs"], json!(f.inputs));
        assert_eq!(row["actual"], json!(f.expected));
        assert_eq!(row["synthetic"], true);
        assert_eq!(row["signed"], false);
        assert_eq!(row["no_claim"], json!(NoClaimFlags::NONE));
        for requested in [None, Some(rev)] {
            assert_eq!(
                reg.transfer_answers(Some((id, requested)))
                    .unwrap()
                    .as_slice(),
                std::slice::from_ref(row)
            );
        }
    }
    let price = &rows[0]["exact"]["screen"];
    assert_eq!(price["comparison"]["per"], "st");
    assert_eq!(
        q(&price["comparison"]["transfer_usd"]),
        Ratio::new(743, 12).unwrap()
    );
    assert_eq!(
        q(&price["collection_minutes_freed"]),
        Ratio::int(50).unwrap()
    );
    let slower = &rows[1]["exact"];
    assert_eq!(slower["screen"]["comparison"]["per"], "t");
    assert_eq!(q(&slower["screen"]["wait_usd"]), Ratio::new(23, 8).unwrap());
    let haul = &slower["unqueued"];
    assert!(q(&haul["partial"]["comparison"]["transfer_advantage_usd"]).is_negative());
    assert_eq!(
        q(&haul["full"]["comparison"]["transfer_advantage_usd"]),
        Ratio::new(41, 24).unwrap()
    );
    let peak = &rows[2]["exact"];
    assert_eq!(
        q(&peak["peak"]["events"]["average_min"]),
        Ratio::new(59, 4).unwrap()
    );
    assert_eq!(q(&peak["peak"]["mean_per_hour"]), Ratio::int(24).unwrap());
    assert_eq!(
        q(&peak["staggered"]["fluid"]["total_truck_min"]),
        Ratio::ZERO
    );
    assert_eq!(peak.get("cash_saving_usd"), Some(&Value::Null));
    for model in [&peak["mm1"], &rows[3]["exact"]["busy"]] {
        let check = &model["stationary"];
        assert_eq!(check["refusal"], "FWASTE-REF-152");
        assert_eq!(check["exit"], 4);
        assert_eq!(check.get("wait_min"), Some(&Value::Null));
        assert!(
            check["next_action"]["why"]
                .as_str()
                .unwrap()
                .contains("FluidHourOfDay")
        );
        assert!(q(&model["diagnostic"]["formula_wait_min"]) > Ratio::ZERO);
    }
    assert_eq!(
        q(&rows[3]["exact"]["base"]["stationary"]["wait_min"]),
        Ratio::new(45, 16).unwrap()
    );
    let stated = &rows[4]["exact"]["reference"];
    assert_eq!(stated["per"], "st");
    assert_eq!(
        q(&stated["transfer_usd"]),
        Ratio::new(619167, 10000).unwrap()
    );
    assert_ne!(
        q(&stated["transfer_usd"]),
        q(&price["comparison"]["transfer_usd"])
    );
    step(
        "the_transfer_selector_uses_each_declared_basis_and_reports_time_only",
        start,
        &serde_json::to_vec(&rows).unwrap(),
        &["FWASTE-REF-152"],
    );
}

#[test]
fn the_transfer_selector_rejects_stale_revisions_reassignment_and_unlocked_terms() {
    let start = Instant::now();
    let reg = register();
    for (id, rev) in [
        ("KA-WST-49", 1),
        ("KA-WST-26", 2),
        ("KA-WST-23", 1),
        ("KA-WST-86", 1),
    ] {
        assert_eq!(
            reg.transfer_answers(Some((id, Some(rev))))
                .unwrap_err()
                .code,
            RefCode::Ref541
        );
    }
    let (raw, lock) = texts();
    for (old, new) in [
        (r#"partial_payload = "20""#, r#"partial_payload = "24""#),
        (
            r#"middle_haul_usd = "13.4259""#,
            r#"middle_haul_usd = "13.4260""#,
        ),
        (r#"staggered_early = "30""#, r#"staggered_early = "15""#),
        (r#"busy_per_hour = "36""#, r#"busy_per_hour = "30""#),
        (
            r#"units = "USD/h, st, USD/st, min""#,
            r#"units = "USD/h, t, USD/t, min""#,
        ),
    ] {
        assert_eq!(
            Register::parse(&once(&raw, old, new), &lock)
                .unwrap_err()
                .code,
            RefCode::Ref538
        );
    }
    let other = once(
        &raw,
        "id = \"KA-WST-49\"\nmodule = \"fwaste-gym::market\"",
        "id = \"KA-WST-49\"\nmodule = \"fwaste-disposal::transfer\"",
    );
    assert_eq!(
        Register::parse(&other, &lock)
            .unwrap()
            .transfer_answers(None)
            .unwrap_err()
            .code,
        RefCode::Ref541
    );
    step(
        "the_transfer_selector_rejects_stale_revisions_reassignment_and_unlocked_terms",
        start,
        other.as_bytes(),
        &["FWASTE-REF-538", "FWASTE-REF-541"],
    );
}
