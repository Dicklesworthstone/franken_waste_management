//! The K.5 airspace assignments. Check the exact inputs behind every displayed deadline.
use super::{once, register, step, texts};
use fwaste_core::RefCode;
use fwaste_wire::noclaim::NoClaimFlags;
use serde_json::{Value, json};
use std::time::Instant;
use xtask::ka::{AIRSPACE_IDS, Register};

fn answer(id: &str, revision: u32) -> Value {
    let reg = register();
    let mut values = reg.airspace_answers(Some((id, Some(revision)))).unwrap();
    assert_eq!(values.len(), 1);
    let row = values.pop().unwrap();
    let f = reg.fixture(id, revision).unwrap();
    assert_eq!(row["id"], id);
    assert_eq!(row["revision"], revision);
    assert_eq!(row["inputs"], json!(f.inputs));
    assert_eq!(row["actual"], json!(f.expected));
    assert_eq!(row["synthetic"], true);
    assert_eq!(row["signed"], false);
    assert_eq!(row["no_claim"], json!(NoClaimFlags::NONE));
    row
}

fn q(n: i128, d: i128) -> Value {
    json!({"num":n.to_string(), "den":d.to_string()})
}

#[test]
fn ka_wst_05() {
    let start = Instant::now();
    let report = answer("KA-WST-05", 4);
    // Divide by 13/20 once, then add 120k yd³ and recover 90k yd³.
    // None of the finite decimal rates can replace the gross ratio.
    for (name, volume, rate, years) in [
        ("gross", 11_560_000, q(325, 578), q(3250, 289)),
        ("net_apparent", 10_390_000, q(650, 1039), q(13000, 1039)),
        ("waste_only", 10_000_000, q(13, 20), q(13, 1)),
    ] {
        let row = &report["exact"][name];
        assert_eq!(row["annual_cy"], q(volume, 13));
        assert_eq!(row["st_per_cy"], rate);
        assert_eq!(row["years"], years);
    }
    assert_eq!(report["actual"]["gross_cy"], "889230.77");
    assert_eq!(report["actual"]["gross_st_per_cy"], "0.562284");
    assert_eq!(report["actual"]["gross_st_per_cy_4dp"], "0.5623");
    step(
        "ka_wst_05",
        start,
        &serde_json::to_vec(&report).unwrap(),
        &[],
    );
}

#[test]
fn ka_wst_06() {
    let start = Instant::now();
    let report = answer("KA-WST-06", 1);
    // 600k yd³ at an annual rate of 10,390,000/13 is just over nine
    // months. The margin is 9/1039 of a month, not 0.01.
    for (name, end, slack, printed) in [
        ("gross", q(2340, 289), q(-261, 289), "-0.90"),
        ("net_apparent", q(9360, 1039), q(9, 1039), "0.01"),
        ("waste_only", q(234, 25), q(9, 25), "0.36"),
    ] {
        assert_eq!(report["exact"][name]["months"], end);
        assert_eq!(report["exact"][name]["slack_months"], slack);
        assert_eq!(report["actual"][format!("{name}_slack_months")], printed);
    }
    assert_eq!(report["actual"]["timing"], "indeterminate");
    assert!(report["next_check"].as_str().unwrap().contains("Resurvey"));
    step(
        "ka_wst_06",
        start,
        &serde_json::to_vec(&report).unwrap(),
        &[],
    );
}

#[test]
fn both_active_airspace_fixtures_are_required() {
    let reg = register();
    assert_eq!(AIRSPACE_IDS, ["KA-WST-05", "KA-WST-06"]);
    assert_eq!(
        reg.airspace_answers(None).unwrap(),
        [answer("KA-WST-05", 4), answer("KA-WST-06", 1)]
    );
    for (id, rev) in [
        ("KA-WST-05", 1),
        ("KA-WST-05", 2),
        ("KA-WST-05", 3),
        ("KA-WST-05", 5),
        ("KA-WST-06", 0),
        ("KA-WST-06", 2),
        ("KA-WST-80", 1),
        ("KA-WST-99", 1),
    ] {
        assert_eq!(
            reg.airspace_answers(Some((id, Some(rev))))
                .unwrap_err()
                .code,
            RefCode::Ref541
        );
    }
    let (raw, lock) = texts();
    for (old, other) in [
        (
            "waste_density_st_per_cy = \"0.65\"",
            "waste_density_st_per_cy = \"0.650001\"",
        ),
        ("gross_cy = \"889230.77\"", "gross_cy = \"889230.35\""),
        (
            "basis_revision = \"4\", constructed_cy",
            "basis_revision = \"3\", constructed_cy",
        ),
        (
            "gross_slack_months = \"-0.90\"",
            "gross_slack_months = \"0.90\"",
        ),
    ] {
        let changed = once(&raw, old, other);
        assert_eq!(
            Register::parse(&changed, &lock).unwrap_err().code,
            RefCode::Ref538
        );
    }
    let changed = once(
        &raw,
        "id = \"KA-WST-05\"\nmodule = \"fwaste-disposal::{airspace,cell}\"",
        "id = \"KA-WST-05\"\nmodule = \"fwaste-core::units\"",
    );
    let other = Register::parse(&changed, &lock).unwrap();
    for id in AIRSPACE_IDS {
        assert_eq!(
            other.airspace_answers(Some((id, None))).unwrap_err().code,
            RefCode::Ref541
        );
    }
}
