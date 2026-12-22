//! `fwaste airspace auf` and `airspace status` on a synthetic pair of surveys whose answers were worked by hand
//! (KA-WST-05).
use super::{argv_of, cmd_argvs, fresh, fwaste, source_fixture::digest, why};
use fwaste_wire::claimcheck::check_result;
use fwaste_wire::envelope::Envelope;
use serde_json::{Value, json};

const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/e2e/bd-039/survey.json"
);

pub(super) fn flags() -> [String; 4] {
    let pin = digest(&std::fs::read(FILE).unwrap());
    ["--survey".into(), FILE.into(), "--pin".into(), pin]
}

fn ask(step: &str, args: &[&str], survey: &[String], expected: i32) -> Envelope {
    let mut argv = vec!["airspace"];
    argv.extend_from_slice(args);
    argv.extend(survey.iter().map(String::as_str));
    let (exit, env) = fwaste(step, &argv);
    assert_eq!(exit, expected, "{step}: {}", why(&env));
    if let Some(report) = &env.result {
        assert_eq!(check_result(report), vec![], "{step}");
        assert_eq!(report["decision_grade"], false);
        assert_eq!(report["scope"], "synthetic");
    }
    env
}

/// The survey file with `change` made to it, and the flags that name it.
fn altered(name: &str, change: impl Fn(&mut Value)) -> (super::Scratch, [String; 4]) {
    let mut v: Value = serde_json::from_slice(&std::fs::read(FILE).unwrap()).unwrap();
    change(&mut v);
    let dir = fresh(name);
    let file = dir.0.join("survey.json");
    let bytes = v.to_string().into_bytes();
    std::fs::write(&file, &bytes).unwrap();
    let named = file.to_str().unwrap().to_string();
    (
        dir,
        ["--survey".into(), named, "--pin".into(), digest(&bytes)],
    )
}

#[test]
fn each_definition_is_worked_from_its_own_volume() {
    // Six places, rounded outward from 500,000 over 889,230.769…, 799,230.769… and 769,230.769….
    let by_hand = [
        (
            "gross",
            "0.562283",
            "0.562284",
            "in_place_gross",
            "1.778461",
            "1.778462",
        ),
        (
            "net_apparent",
            "0.625601",
            "0.625602",
            "permitted",
            "1.598461",
            "1.598462",
        ),
        (
            "waste_only",
            "0.649999",
            "0.650001",
            "in_place",
            "1.538461",
            "1.538462",
        ),
    ];
    for (def, lo, hi, state, least, most) in by_hand {
        let env = ask(def, &["auf", "--def", def], &flags(), 0);
        let auf = &env.result.as_ref().unwrap()["auf"];
        assert_eq!(auf["definition"], def);
        assert_eq!(
            auf["basis"],
            json!({"mass": "as_received", "volume": state})
        );
        assert_eq!(
            auf["st_per_yd3"],
            json!({"lo": lo, "hi": hi, "bounded": true}),
            "{def}"
        );
        assert_eq!(
            auf["yd3_per_st"],
            json!({"lo": least, "hi": most, "bounded": true}),
            "{def}"
        );
        assert_eq!(
            auf["mass_st"],
            json!({"lo": "500000.000000", "hi": "500000.000000"})
        );
        assert_eq!(auf["evidence"]["class"], "synthetic");
        assert_eq!(auf["knowledge"]["consistency"], "volumes_close");
        for argv in cmd_argvs(&env) {
            let (exit, next) = fwaste("next", &argv_of(&argv));
            assert_eq!(exit, 0, "{argv:?}: {}", why(&next));
        }
    }
    let unknown = ask("def", &["auf", "--def", "apparent"], &flags(), 2);
    assert!(why(&unknown).contains("gross, net_apparent, waste_only"));
}

#[test]
fn room_counts_only_where_waste_can_go() {
    let shown = ask(
        "status",
        &["status", "--zones", "--def", "net_apparent"],
        &flags(),
        0,
    );
    let report = shown.result.unwrap();
    let room = &report["airspace"];
    let same = |v: &str| json!({"lo": v, "hi": v});
    // Cell 3 is built and not accepted. The north lateral is only applied for.
    assert_eq!(room["permitted_yd3"], same("10000000.000000"));
    assert_eq!(room["usable_yd3"], same("4000000.000000"));
    assert_eq!(room["accepting_today_yd3"], same("2400000.000000"));
    assert_eq!(room["settlement_credited_yd3"], same("90000.000000"));
    assert_eq!(room["not_counted"]["expansion_yd3"], same("9000000.000000"));
    // 4,000,000 × 0.6256015… = 2,502,406.159…
    assert_eq!(room["holds"]["status"], "answered");
    let st = &room["holds"]["st"];
    let of = |end: &str| st[end].as_str().unwrap().parse::<f64>().unwrap();
    assert!(
        of("lo") < 2_502_406.159_769 && 2_502_406.159_770 < of("hi"),
        "{st}"
    );
    assert!(of("hi") - of("lo") < 0.001, "{st}");
    let stopped: Vec<&Value> = report["zones"]
        .as_array()
        .unwrap()
        .iter()
        .map(|z| &z["stopped_by"])
        .collect();
    let west = json!(["under_final_cover", "no_room_left"]);
    assert_eq!(
        stopped,
        [&json!([]), &json!([]), &json!(["not_accepted"]), &west]
    );

    // The same question through a definition that leaves out future cover has no number.
    for def in ["gross", "waste_only"] {
        let env = ask(def, &["status", "--def", def], &flags(), 0);
        let holds = env.result.unwrap()["airspace"]["holds"].take();
        assert_eq!(holds["status"], "unsupported", "{def}");
        assert!(holds.get("st").is_none(), "{def}");
    }
}

#[test]
fn surveys_that_do_not_compare_and_room_that_is_not_there_are_refused() {
    type Spoil = fn(&mut Value);
    let cases: [(&str, i32, &str, Spoil); 4] = [
        ("datum", 3, "FWASTE-REF-114", |v| {
            v["surveys"][1]["datum"] = json!("EPSG:6420+5703/base-B");
        }),
        ("stockpile", 3, "FWASTE-REF-114", |v| {
            v["surveys"][0]["masked"] = json!(false);
        }),
        ("not-accepted", 3, "FWASTE-REF-115", |v| {
            v["zones"][2]["settlement_credited"] = json!(true);
        }),
        ("capped", 3, "FWASTE-REF-165", |v| {
            v["zones"][3]["settlement_credited"] = json!(true);
        }),
    ];
    for (name, exit, code, change) in cases {
        let (_dir, survey) = altered(name, change);
        let env = ask(name, &["auf", "--def", "gross"], &survey, exit);
        assert_eq!(env.refusals[0].code, code, "{name}");
    }
    // A cap that may be filled again counts once that is on record.
    let (_dir, survey) = altered("refill", |v| {
        v["zones"][3]["settlement_credited"] = json!(true);
        v["zones"][3]["refill_authorized"] = json!(true);
    });
    let env = ask("refill", &["status"], &survey, 0);
    let credited = &env.result.unwrap()["airspace"]["settlement_credited_yd3"];
    assert_eq!(credited["lo"], "115000.000000");

    let mut other = flags();
    other[3] = format!("sha256:{}", "0".repeat(64));
    let env = ask("pin", &["status"], &other, 8);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-530");
}

#[test]
fn a_surveyed_change_that_may_be_nothing_has_no_upper_end() {
    let (_dir, survey) = altered("wide", |v| {
        v["volume"]["surveyed"] = json!(["-20", "800000"])
    });
    let env = ask("wide", &["auf", "--def", "net_apparent"], &survey, 0);
    let report = env.result.unwrap();
    assert_eq!(
        report["auf"]["st_per_yd3"],
        json!({"lo": "0.625000", "hi": null, "bounded": false})
    );
    assert_eq!(report["auf"]["knowledge"]["consistency"], "volumes_close");
    // Bringing the surveyed change down leaves a gap, and it is printed with its sign.
    let (_dir, survey) = altered("gap", |v| {
        v["volume"]["surveyed"] = json!(["790000", "790000"])
    });
    let report = ask("gap", &["auf", "--def", "gross"], &survey, 0)
        .result
        .unwrap();
    assert_eq!(
        report["residual_yd3"],
        json!({"lo": "-9230.769231", "hi": "-9230.769230"})
    );
    assert_eq!(
        report["auf"]["knowledge"]["consistency"],
        "volumes_leave_a_residual"
    );
}
