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
    changed(FILE, name, change)
}

fn changed(
    source: &str,
    name: &str,
    change: impl FnOnce(&mut Value),
) -> (super::Scratch, [String; 4]) {
    let mut v: Value = serde_json::from_slice(&std::fs::read(source).unwrap()).unwrap();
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

const LOADS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/e2e/bd-039/loads.json"
);
const BEFORE: &str = "2026-01-03T09:59:59Z";
const AFTER: &str = "2026-01-03T10:00:00Z";

fn measured_flags() -> [String; 4] {
    [
        "--survey".into(),
        LOADS.into(),
        "--pin".into(),
        digest(&std::fs::read(LOADS).unwrap()),
    ]
}

#[test]
fn a_late_approval_moves_two_tons_out_of_waste_without_erasing_them() {
    let flags = measured_flags();
    // Seven short tons. Four waste, two reclassified as alternative cover,
    // and one soil. Eight yards of waste and two of cover, no settlement.
    let status = |cut| {
        ask(
            "placed",
            &["status", "--def", "net_apparent", "--as-of", cut],
            &flags,
            0,
        )
    };
    let early = status(BEFORE);
    let early_report = early.result.as_ref().unwrap();
    assert_eq!(
        early_report["airspace"]["holds"]["st"],
        json!({"lo":"60.000000","hi":"60.000000","bounded":true})
    );
    assert_eq!(early_report["custody"]["alternative_cover_ug"], "0");
    let late = status(AFTER);
    let report = late.result.as_ref().unwrap();
    assert_eq!(
        report["airspace"]["holds"]["st"],
        json!({"lo":"40.000000","hi":"60.000000","bounded":true})
    );
    let custody = &report["custody"];
    assert_eq!(custody["evidence"]["file"], flags[3]);
    assert_eq!(custody["evidence"]["class"], "synthetic");
    assert_eq!(custody["expected_loads"], 3);
    assert_eq!(custody["alternative_cover_ug"], "1814369480000");
    assert_eq!(custody["daily_cover_ug"], "907184740000");
    let trace = &custody["reconciliation"];
    assert_eq!(trace["waste_only"], "3628738960000");
    assert_eq!(trace["known_at"], AFTER);
    assert_eq!(trace["valid_on"], "2026-01-01");
    assert_eq!(trace["entries"][0]["received_on"], "2025-12-30");
    assert_eq!(trace["entries"][0]["placement"]["placed_on"], "2025-12-31");
    assert_eq!(trace["entries"][1]["placement"]["role"], "waste");
    assert_eq!(trace["entries"][1]["effective_role"], "adc");
    assert_eq!(trace["placed"]["load_total_ug"], "6350293180000");
    assert_eq!(
        trace["placed"]["cohort_years"],
        json!([
            {"support":2025,"mass_ug":"3628738960000"},
            {"support":2026,"mass_ug":"2721554220000"}
        ])
    );
    assert_eq!(
        trace["placed"],
        early_report["custody"]["reconciliation"]["placed"]
    );
    for private in [
        "synthetic-account",
        "synthetic-truck",
        "account_token",
        "price_lines",
    ] {
        assert!(!report.to_string().contains(private));
    }
    // Follow every recommended command. Replaying the early command today
    // must still answer the question as it was known before the approval.
    for (env, cut, expected) in [
        (
            &early,
            BEFORE,
            [
                ("0.600000", "0.600000"),
                ("0.600000", "0.600000"),
                ("0.750000", "0.750000"),
            ],
        ),
        (
            &late,
            AFTER,
            [
                ("0.400000", "0.400000"),
                ("0.400000", "0.600000"),
                ("0.500000", "0.500000"),
            ],
        ),
    ] {
        let next = cmd_argvs(env);
        assert_eq!(next.len(), 3);
        for (i, args) in next.iter().enumerate() {
            let (exit, auf) = fwaste("placed-auf", &argv_of(args));
            assert_eq!(exit, 0, "{}", why(&auf));
            assert_eq!(auf.as_of, cut);
            let result = auf.result.as_ref().unwrap();
            assert_eq!(check_result(result), vec![]);
            assert_eq!(result["custody"], env.result.as_ref().unwrap()["custody"]);
            let definition = ["gross", "net_apparent", "waste_only"][i];
            assert_eq!(result["auf"]["definition"], definition);
            let (lo, hi) = expected[i];
            assert_eq!(
                result["auf"]["st_per_yd3"],
                json!({"lo":lo,"hi":hi,"bounded":true})
            );
            let back = cmd_argvs(&auf);
            assert_eq!(back.len(), 1);
            let (exit, again) = fwaste("placed-again", &argv_of(&back[0]));
            assert_eq!(exit, 0);
            assert_eq!(again.as_of, cut);
            // Every return trip must match a direct status request with this
            // definition and cut, including all zones and every custody row.
            let direct = ask(
                "placed-direct",
                &["status", "--def", definition, "--zones", "--as-of", cut],
                &flags,
                0,
            );
            assert_eq!(again, direct);
            // The room is unchanged. Only net apparent use supports a tonnage
            // estimate. Neither of the other two may inherit that answer.
            let mut room = env.result.as_ref().unwrap()["airspace"].clone();
            if definition != "net_apparent" {
                room["holds"] = json!({
                    "definition":definition, "status":"unsupported",
                    "needs":["future_cover","future_settlement"],
                    "why":"this definition leaves out cover or settlement that the remaining room will also have"
                });
            }
            assert_eq!(again.result.unwrap()["airspace"], room);
        }
    }
}

#[test]
fn a_retry_or_a_future_record_cannot_change_the_placement_rollup() {
    let read = |flags: &[String]| {
        ask(
            "loaded",
            &["auf", "--def", "gross", "--as-of", AFTER],
            flags,
            0,
        )
        .result
        .unwrap()["custody"]["reconciliation"]
            .take()
    };
    let baseline = read(&measured_flags());
    let (_dir, repeated) = changed(LOADS, "retransmit", |v| {
        let rows = &mut v["mass"]["cell_entries"];
        for key in ["tickets", "movements", "parcels"] {
            let records = rows[key].as_array_mut().unwrap();
            records.push(records[0].clone());
            records.reverse();
        }
        let mut extra = rows["movements"][0].clone();
        extra["known_from"] = json!("2026-01-03T10:00:01Z");
        extra["exact"] = json!("1");
        rows["movements"].as_array_mut().unwrap().push(extra);
    });
    assert_eq!(read(&repeated), baseline);
    let conflict = ask(
        "conflict",
        &["status", "--as-of", "2026-01-03T10:00:01Z"],
        &repeated,
        6,
    );
    assert_eq!(conflict.refusals[0].code, "FWASTE-REF-532");
}

#[test]
fn a_wrong_or_partial_load_never_falls_back_to_survey_totals() {
    type Spoil = fn(&mut Value);
    let cases: &[(&str, i32, &str, Spoil)] = &[
        ("cancelling", 8, "146", |m| {
            m["movements"][0]["exact"] = json!("3628738960001");
            m["movements"][1]["exact"] = json!("1814369479999");
        }),
        ("substitution", 4, "254", |m| {
            m["parcels"][0]["measurement"]["observation_ticket_id"] = json!("scale-b")
        }),
        ("site", 4, "254", |m| {
            m["tickets"][0]["site_id"] = json!("elsewhere")
        }),
        ("zone", 4, "254", |m| {
            m["parcels"][0]["cohort"]["zone_id"] = json!("south")
        }),
        ("wrong-cell", 4, "254", |m| {
            m["parcels"][0]["cohort"]["cell_id"] = json!("cell-1");
            m["movements"][0]["to_node"] = json!("cell-1");
        }),
        ("rehandle", 4, "254", |m| {
            m["movements"][0]["internal_transfer"] = json!(true)
        }),
        ("outside", 4, "254", |m| {
            m["movements"][0]["at"] = json!("2025-12-30")
        }),
        ("endpoint", 4, "254", |m| {
            m["movements"][0]["at"] = json!("2026-01-02")
        }),
        ("estimated", 3, "109", |m| {
            m["tickets"][0]["tare_source"] = json!("estimated")
        }),
        ("missing", 4, "254", |m| m["movements"] = json!([])),
        ("missing-row", 4, "254", |m| {
            for key in ["tickets", "movements", "parcels"] {
                m[key].as_array_mut().unwrap().pop();
            }
        }),
        ("unlinked", 4, "254", |m| {
            m["expected_loads"] = json!(2);
            m["movements"].as_array_mut().unwrap().pop();
        }),
        ("too-soon", 4, "254", |m| {
            m["known_from"] = json!("2026-01-03T10:00:01Z")
        }),
    ];
    for &(case, exit, code, spoil) in cases {
        let (_dir, bad) = changed(LOADS, case, |v| spoil(&mut v["mass"]["cell_entries"]));
        for args in [&["status"][..], &["auf", "--def", "gross"]] {
            let mut args = args.to_vec();
            args.extend(["--as-of", AFTER]);
            let env = ask(case, &args, &bad, exit);
            assert!(env.result.is_none());
            assert!(!env.next_actions.is_empty());
            assert_eq!(env.refusals[0].code, format!("FWASTE-REF-{code}"), "{case}");
        }
    }
    let (_dir, mixed) = changed(LOADS, "two-sources", |v| {
        v["mass"]["waste"] = json!(["10", "10"]);
    });
    ask("two-sources", &["status"], &mixed, 2);
}

#[test]
fn repeated_zones_or_surfaces_cannot_double_the_room() {
    let (_dir, duplicate) = altered("repeated-zone", |v| {
        let zones = v["zones"].as_array_mut().unwrap();
        zones.push(zones[0].clone());
    });
    let env = ask("repeated-zone", &["status"], &duplicate, 4);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-254");
    let (_dir, same) = altered("same-surface", |v| {
        v["surveys"][1]["id"] = v["surveys"][0]["id"].clone()
    });
    let env = ask("same-surface", &["auf", "--def", "gross"], &same, 3);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-114");
    let (_dir, negative) = altered("negative-expansion", |v| {
        v["expansion"][0]["volume"] = json!(["-1", "5"])
    });
    ask("negative-expansion", &["status"], &negative, 2);
}
