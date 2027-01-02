//! The synthetic site reader. Vary one load or tape while keeping
//! every posted fee, term and truck cost fixed.
use fwaste_core::transfer::{Assessment, assess};
use fwaste_core::{CoreError, Ratio, RefCode};
use serde_json::{Value, json};

fn scenario(queue: Value) -> Value {
    json!({"basis":"st","truck_payload":"10","truck_usd_hour":"115","direct_min":"45",
        "direct_gate":"55","local_min":"20","handling":"8","trailer_payload":"24",
        "assumed_haul_usd_hour":"145","round_trip_min":"120","destination_fee":"38",
        "intake_left":"10","queue":queue})
}
fn read(value: &Value) -> Result<Assessment, CoreError> {
    assess(value.to_string().as_bytes())
}

#[test]
fn identical_arrival_counts_can_hide_a_different_cost_ranking() {
    let mut v = scenario(
        json!({"kind":"uniform","bands":[{"minutes":"60","arrivals":20}],
        "bays":1,"service_min":"1.5"}),
    );
    let Assessment::Replay { day } = read(&v).unwrap() else {
        panic!()
    };
    assert!(!day.ranking_changes && !day.recorded);
    assert_eq!(day.events.comparison, day.fluid.comparison);
    v["queue"]["kind"] = json!("recorded");
    // An absent or empty tape cannot silently switch to uniform arrivals.
    assert!(read(&v).is_err());
    v["queue"]["arrival_minutes"] = json!([]);
    assert!(read(&v).is_err());
    v["queue"]["arrival_minutes"] = json!(vec!["59"; 20]);
    let Assessment::Replay { day } = read(&v).unwrap() else {
        panic!()
    };
    assert!(day.ranking_changes && day.recorded);
    assert_eq!(day.waits.events.average_min, Ratio::new(57, 4).unwrap());
    assert_eq!(day.waits.events.drain_min, Ratio::int(29).unwrap());
    assert!(day.events.comparison.transfer_advantage_usd.is_negative());
    assert_eq!(
        day.fluid.comparison.transfer_advantage_usd,
        Ratio::new(41, 24).unwrap()
    );
    v["queue"]["kind"] = json!("uniform");
    assert!(read(&v).is_err());
}

#[test]
fn fixed_and_stationary_screens_do_not_authorize_a_load() {
    let mut v = scenario(json!({"kind":"fixed","wait_min":"0"}));
    let Assessment::Fixed { screen, .. } = read(&v).unwrap() else {
        panic!()
    };
    assert_eq!(
        screen.comparison.transfer_advantage_usd,
        Ratio::new(41, 24).unwrap()
    );
    v["queue"] = json!({"kind":"stationary","arrivals_per_hour":"30","mean_service_min":"1.5","service_cv":"0.5","peak_factor":"1"});
    let Assessment::Stationary { screen, control } = read(&v).unwrap() else {
        panic!()
    };
    assert_eq!(control.formula_wait_min, Ratio::new(45, 16).unwrap());
    assert_eq!(screen.wait_usd, Ratio::new(69, 128).unwrap());
    for (key, value) in [("arrivals_per_hour", "36"), ("peak_factor", "1.2")] {
        let mut copy = v.clone();
        copy["queue"][key] = json!(value);
        assert_eq!(
            read(&copy).unwrap_err().refusal().unwrap().code,
            RefCode::Ref152
        );
    }
    for (key, value, code) in [
        ("intake_left", json!("9.99"), RefCode::Ref845),
        ("basis", json!("kt"), RefCode::Ref100),
        ("assumed_haul_usd_hour", Value::Null, RefCode::Ref154),
    ] {
        let mut copy = v.clone();
        copy[key] = value;
        assert_eq!(read(&copy).unwrap_err().refusal().unwrap().code, code);
    }
}

#[test]
fn reject_unknown_duplicate_out_of_range_and_inexact_fields() {
    let v = scenario(json!({"kind":"fixed","wait_min":"0"}));
    for (key, value) in [
        ("commit", json!(true)),
        ("truck_payload", json!(10)),
        ("local_min", json!("-1")),
        ("assumed_haul_usd_hour", json!("NaN")),
        (
            "queue",
            json!({"kind":"uniform","bays":1,
            "service_min":"1","bands":[{"minutes":"5","arrivals":10001}]}),
        ),
    ] {
        let mut copy = v.clone();
        copy[key] = value;
        assert!(read(&copy).is_err());
    }
    let repeat = format!("{{\"basis\":\"t\",{}", &v.to_string()[1..]);
    assert!(assess(repeat.as_bytes()).is_err());
    let huge = format!("{v}{}", " ".repeat(262144));
    assert!(assess(huge.as_bytes()).is_err());
}
