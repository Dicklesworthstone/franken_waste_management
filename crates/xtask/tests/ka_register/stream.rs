//! BD-024 / BD-025. The actual stream computations and their controls.
use super::{once, register, step, texts};
use fwaste_core::RefCode;
use fwaste_core::stream::parcels::{ServiceMeasure, ServiceMeasureKind};
use fwaste_core::stream::transform::{canonical_ka_wst_80_account, service_measure_to_mass};
use fwaste_core::units::{CustodyMass, UG_PER_ST, VolumeState};
use fwaste_wire::noclaim::NoClaimFlags;
use serde_json::{Value, json};
use std::time::Instant;
use xtask::ka::{Register, STREAM_IDS};

fn answer(id: &str) -> Value {
    let results = register().stream_answers(Some((id, Some(1)))).unwrap();
    assert_eq!(results.len(), 1);
    let row = &results[0];
    assert_eq!(row["id"], id);
    assert_eq!(row["revision"], 1);
    assert_eq!(row["signed"], false);
    assert_eq!(row["synthetic"], true);
    assert_eq!(row["no_claim"], json!(NoClaimFlags::NONE));
    row["actual"].clone()
}

#[test]
fn ka_wst_80() {
    let started = Instant::now();
    let a = answer("KA-WST-80");
    assert_eq!(a["stock_change_st"], (100 - 10 - 5).to_string());
    assert_eq!(a["stock_change_st_c"], (18 - 2).to_string());
    assert_eq!(a["wet_residual_ug"], "0");
    assert_eq!(a["carbon_residual_ug"], "0");
    assert_eq!(a["missing_wet_gas"], "FWASTE-REF-146");
    assert_eq!(a["missing_gas_carbon"], "FWASTE-REF-131");
    assert_eq!(a["carbon_substituted_for_wet_gas"], "FWASTE-REF-158");

    let mut account = canonical_ka_wst_80_account().unwrap();
    let baseline = account.verify().unwrap();
    account.mass.outflows.reverse();
    assert_eq!(account.verify().unwrap().wet_mass, baseline.wet_mass);
    account.mass.stock_end_ug -= 1;
    assert_eq!(account.carbon.verify().unwrap(), baseline.carbon);
    assert_eq!(
        account.verify().unwrap_err().refusal().unwrap().code,
        RefCode::Ref146
    );
    account.mass.stock_end_ug += 1;
    account.carbon.outflows[0].mass_ug += 1;
    assert_eq!(account.mass.verify().unwrap(), baseline.wet_mass);
    assert_eq!(
        account.verify().unwrap_err().refusal().unwrap().code,
        RefCode::Ref131
    );
    step(
        "stream::ka_wst_80",
        started,
        &serde_json::to_vec(&a).unwrap(),
        &[],
    );
}

#[test]
fn ka_wst_81() {
    let started = Instant::now();
    let a = answer("KA-WST-81");
    assert_eq!(a["first_usd"], "200.00");
    assert_eq!(a["second_usd"], "240.00");
    assert_eq!(a["mass_claimed"], "false");
    assert_eq!(a["first_unweighed"], "FWASTE-REF-157");
    assert_eq!(a["second_unweighed"], "FWASTE-REF-157");
    // Changing the delivered volume changes the bill. Only the independent
    // scale observation can change a supplied disposition.
    for volume in [10, 12] {
        let service = ServiceMeasure::new(
            "synthetic",
            ServiceMeasureKind::LooseCy,
            volume,
            VolumeState::Loose,
            vec!["contract".into()],
        )
        .unwrap();
        for ug in [1, UG_PER_ST, 2 * UG_PER_ST + 1] {
            let given = CustodyMass::from_ug(ug);
            assert_eq!(
                service_measure_to_mass(&service, Some(given)).unwrap(),
                given
            );
        }
        assert!(service_measure_to_mass(&service, Some(CustodyMass::from_ug(-1))).is_err());
    }
    step(
        "stream::ka_wst_81",
        started,
        &serde_json::to_vec(&a).unwrap(),
        &[],
    );
}

#[test]
fn ka_wst_91() {
    let started = Instant::now();
    let a = answer("KA-WST-91");
    assert_eq!(a["unique_tickets"], "199");
    assert_eq!(a["leakages"], "3");
    assert_eq!(a["duplicate"], "T-202703-0044");
    assert_eq!(a["unbilled"], "T-202703-0103");
    assert_eq!(a["tare_drift"], "T-202703-0158");
    assert_eq!(a["monitor_date"], "2027-03-14");
    assert_eq!(a["residual_lb"], "-4000");
    assert_eq!(a["corrected_residual_lb"], "0");
    assert_eq!(a["corrected_monitors"], "0");
    assert_eq!(a["corrections"], "1");
    assert_eq!(a["visible_after"], "201");
    step(
        "stream::ka_wst_91",
        started,
        &serde_json::to_vec(&a).unwrap(),
        &[],
    );
}

#[test]
fn the_stream_set_requires_its_own_three_active_locked_fixtures() {
    let started = Instant::now();
    let reg = register();
    let matrix = reg.stream_answers(None).unwrap();
    assert_eq!(STREAM_IDS, ["KA-WST-80", "KA-WST-81", "KA-WST-91"]);
    assert_eq!(matrix.len(), STREAM_IDS.len());
    for (key, row) in STREAM_IDS.iter().zip(&matrix) {
        assert_eq!(&answer(key), &row["actual"]);
        assert_eq!(row["id"].as_str(), Some(*key));
        for rev in [0, 2] {
            assert_eq!(
                reg.stream_answers(Some((key, Some(rev)))).unwrap_err().code,
                RefCode::Ref541
            );
        }
        assert!(reg.twin_fixtures(Some((key, None))).is_err());
    }
    for foreign in [
        "KA-WST-01",
        "KA-WST-61b",
        "KA-WST-76",
        "KA-WST-90",
        "KA-WST-99",
    ] {
        assert_eq!(
            reg.stream_answers(Some((foreign, None))).unwrap_err().code,
            RefCode::Ref541
        );
    }
    let (raw, lock) = texts();
    for (old, changed) in [
        ("water_out_st = \"10\"", "water_out_st = \"9\""),
        ("second_usd = \"240.00\"", "second_usd = \"200.00\""),
        ("residual_lb = \"-4000\"", "residual_lb = \"0\""),
    ] {
        assert_eq!(
            Register::parse(&once(&raw, old, changed), &lock)
                .unwrap_err()
                .code,
            RefCode::Ref538
        );
    }
    // Assignment fields are intentionally outside the append-only text lock.
    let moved = raw.replacen(
        "fwaste-stream::{parcel,ticket,balance}",
        "fwaste-core::units",
        1,
    );
    let drift = Register::parse(&moved, &lock).unwrap();
    assert_eq!(
        drift.stream_answers(None).unwrap_err().code,
        RefCode::Ref541
    );
    step(
        "stream::the_stream_set_requires_its_own_three_active_locked_fixtures",
        started,
        &serde_json::to_vec(&matrix).unwrap(),
        &[],
    );
}
