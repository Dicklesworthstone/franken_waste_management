//! `fwaste geo …`, `market paths` and `market catchment show` on a synthetic pilot of one origin and two landfills whose
//! answers were worked by hand.
use super::{argv_of, cmd_argvs, fresh, fwaste, source_fixture::digest, why};
use fwaste_wire::canonical::canonical_digest;
use fwaste_wire::claimcheck::check_result;
use fwaste_wire::envelope::Envelope;
use serde_json::{Value, json};

const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/e2e/bd-039/network.json"
);

fn filed() -> Value {
    serde_json::from_slice(&std::fs::read(FILE).unwrap()).unwrap()
}

pub(super) fn flags() -> Vec<String> {
    let pin = digest(&std::fs::read(FILE).unwrap());
    vec!["--network".into(), FILE.into(), "--pin".into(), pin]
}

fn ask(step: &str, args: &[&str], network: &[String], expected: i32) -> Envelope {
    let mut argv = args.to_vec();
    argv.extend(network.iter().map(String::as_str));
    let (exit, env) = fwaste(step, &argv);
    assert_eq!(exit, expected, "{step}: {}", why(&env));
    if let Some(report) = &env.result {
        assert_eq!(check_result(report), vec![], "{step}");
        assert_eq!(report["scope"], "synthetic");
        assert_eq!(report["decision_grade"], false);
    }
    env
}

/// The travel file with `change` made to it. `rework` binds the paths to the snapshot it now holds.
fn altered(name: &str, rework: bool, change: impl Fn(&mut Value)) -> (super::Scratch, Vec<String>) {
    let mut v = filed();
    change(&mut v);
    if rework {
        v["path_set"]["snapshot_digest"] = json!(canonical_digest(&v["snapshots"][0]).unwrap());
    }
    let dir = fresh(name);
    let file = dir.0.join("network.json");
    let bytes = v.to_string().into_bytes();
    std::fs::write(&file, &bytes).unwrap();
    let named = file.to_str().unwrap().to_string();
    (
        dir,
        vec!["--network".into(), named, "--pin".into(), digest(&bytes)],
    )
}

const PATHS: [&str; 4] = ["market", "paths", "--origin", "cell-17"];

#[test]
fn the_installed_pilot_distinguishes_first_import_from_damaged_evidence() {
    let travel = std::fs::read(FILE).unwrap();
    let survey = include_bytes!("../../../../tests/e2e/bd-039/loads.json");
    let commands: [&[&str]; 7] = [
        &["geo", "snapshot", "list"],
        &["geo", "snapshot", "show", "roads-2026-06"],
        &["geo", "time", "--from", "cell-17", "--to", "north-landfill"],
        &PATHS,
        &["market", "catchment", "show", "south-landfill", "--paths"],
        &["airspace", "status", "--def", "net_apparent"],
        &["airspace", "auf", "--def", "net_apparent"],
    ];
    for (i, words) in commands.iter().enumerate() {
        let (option, bytes, cut) = if words[0] == "airspace" {
            ("--survey", survey.as_slice(), "2026-01-03T10:00:00Z")
        } else {
            ("--network", travel.as_slice(), "2026-07-01T00:00:00Z")
        };
        let operator = fresh("operator");
        let recipient = fresh("recipient");
        let name = "local inputs.json";
        let pin = digest(bytes);
        let run = |root: &std::path::Path, action: &[&str], tag: &str, expected: i32| {
            let (exit, env) = super::checked_in(
                "GATE-SURF-01",
                "BD-039",
                &format!("pilot-{i}-{tag}"),
                action,
                Some(root),
            );
            assert_eq!(exit, expected, "{i} {tag}: {}", why(&env));
            if exit != 0 {
                assert!(env.result.is_none());
                assert_eq!(env.refusals[0].next, env.next_actions[0]);
                assert!(cmd_argvs(&env).is_empty());
            }
            env
        };
        let mut args = words.to_vec();
        args.extend([option, name, "--pin", &pin, "--as-of", cut, "--plan"]);
        std::fs::write(operator.0.join(name), bytes).unwrap();
        let plan = run(&operator.0, &args, "plan", 0);
        let actions = cmd_argvs(&plan);
        assert_eq!(actions.len(), 1);
        let argv = argv_of(&actions[0]);
        assert!(argv.contains(&name) && argv.contains(&pin.as_str()));
        assert!(!argv.contains(&"--plan"));
        let original = run(&operator.0, &argv, "read", 0);
        let dest = recipient.0.join(name);
        for (phase, request) in [("review", args.as_slice()), ("reopen", argv.as_slice())] {
            let missing = run(&recipient.0, request, phase, 5);
            assert_eq!(missing.refusals[0].code, "FWASTE-REF-253");
            assert!(why(&missing).contains(option) && why(&missing).contains("--pin"));
            assert!(!dest.exists());
        }
        let wrong: Vec<_> = argv
            .iter()
            .map(|&s| if s == pin { "bad-pin" } else { s })
            .collect();
        let refused = run(&recipient.0, &wrong, "bad-pin", 8);
        assert_eq!(refused.refusals[0].code, "FWASTE-REF-530");
        #[cfg(unix)]
        {
            let guest = fresh("linked");
            std::os::unix::fs::symlink(operator.0.join(name), guest.0.join(name)).unwrap();
            let refused = run(&guest.0, &argv, "link", 8);
            assert_eq!(refused.refusals[0].code, "FWASTE-REF-530");
        }
        std::fs::write(&dest, [bytes, b"\n"].concat()).unwrap();
        let failed = run(&recipient.0, &argv, "changed", 8);
        assert_eq!(failed.refusals[0].code, "FWASTE-REF-530");
        std::fs::write(&dest, bytes).unwrap();
        let copy = run(&recipient.0, &argv, "restored", 0);
        assert_eq!(
            serde_json::to_value(copy).unwrap(),
            serde_json::to_value(original).unwrap()
        );
        assert_eq!(std::fs::read(&dest).unwrap(), bytes);
    }
}

#[test]
fn roads_and_priced_paths_have_separate_observation_dates() {
    let list = ["geo", "snapshot", "list"];
    let show = ["geo", "snapshot", "show", "roads-2026-06"];
    let time = ["geo", "time", "--from", "cell-17", "--to", "north-landfill"];
    let catchment = ["market", "catchment", "show", "south-landfill", "--paths"];
    let network = flags();
    let commands: [&[&str]; 5] = [&list, &show, &time, &PATHS, &catchment];
    for (index, words) in commands.iter().enumerate() {
        let read = |tag: &str, at: &str, preview: bool, code| {
            let mut args = words.to_vec();
            args.extend(["--as-of", at]);
            if preview {
                args.push("--plan");
            }
            let env = ask(
                &format!("dated-{index}-{tag}-{preview}"),
                &args,
                &network,
                code,
            );
            assert_eq!(env.as_of, at);
            assert!(env.plan_digest.is_none() && env.receipts.is_empty());
            env
        };
        for preview in [false, true] {
            let missing = read("no-roads", "2026-06-29T23:59:59Z", preview, 5);
            assert_eq!(missing.refusals[0].code, "FWASTE-REF-253");
            assert!(missing.result.is_none() && cmd_argvs(&missing).is_empty());
            assert_eq!(missing.refusals[0].next, missing.next_actions[0]);
            let raw = serde_json::to_string(&missing).unwrap();
            for hidden in [
                "roads-2026-06",
                "example.roads",
                "pilot-1",
                "north-direct",
                "2026-06-30",
                "2026-07-01",
            ] {
                assert!(!raw.contains(hidden), "{raw}");
            }
        }
        let visible = if index < 2 {
            "2026-06-30T00:00:00Z"
        } else {
            let unavailable = read("no-prices", "2026-06-30T23:59:59Z", false, 5);
            let preview = read("no-prices", "2026-06-30T23:59:59Z", true, 5);
            assert_eq!(unavailable.refusals, preview.refusals);
            assert_eq!(unavailable.refusals[0].code, "FWASTE-REF-253");
            assert!(unavailable.result.is_none() && preview.result.is_none());
            for env in [&unavailable, &preview] {
                let raw = serde_json::to_string(env).unwrap();
                for hidden in ["pilot-1", "north-direct", "52.80", "2026-07-01"] {
                    assert!(!raw.contains(hidden), "{raw}");
                }
                let (exit, roads) = fwaste("available-roads", &argv_of(&env.refusals[0].next.argv));
                assert_eq!(exit, 0);
                assert_eq!(roads.as_of, env.as_of);
                assert_eq!(roads.verb, "geo.snapshot.list");
                assert_eq!(roads.result.unwrap()["snapshots"][0]["as_of"], "2026-06-30");
            }
            "2026-07-01T00:00:00Z"
        };
        let open = read("visible", visible, false, 0);
        if index == 1 {
            assert!(cmd_argvs(&open).is_empty(), "no price before July 1");
        } else if index >= 2 {
            let result = open.result.as_ref().unwrap();
            assert_eq!(result["priced_on"], "2026-07-01");
            assert_eq!(result["path_set"], "pilot-1");
            assert_eq!(result["snapshot"]["as_of"], "2026-06-30");
            assert_eq!(result["paths"][0]["evidence"]["priced_on"], "2026-07-01");
        }
        let preview = read("visible", visible, true, 0);
        let report = preview.result.as_ref().unwrap();
        assert!(report.get("paths").is_none() && report.get("legs").is_none());
        assert_eq!(report["plan"]["ready"], true);
        assert_eq!(report["plan"]["pin"], network[3]);
        assert_eq!(report["plan"]["effects"], json!([]));
        let actions = cmd_argvs(&preview);
        assert_eq!(actions.len(), 1);
        let (exit, actual) = fwaste("read-as-planned", &argv_of(&actions[0]));
        assert_eq!(exit, 0);
        assert_eq!(actual.as_of, visible);
        assert_eq!(actual.result, open.result);
        assert_eq!(actual.next_actions, open.next_actions);
    }
}

#[test]
fn later_snapshot_names_and_routes_stay_out_of_earlier_reads() {
    let (_d, network) = altered("two-vintages", false, |v| {
        let mut old = v["snapshots"][0].clone();
        old["id"] = json!("older");
        old["as_of"] = json!("2025-02-01");
        old["legs"] = json!([]);
        old["places"] = json!({});
        v["snapshots"].as_array_mut().unwrap().push(old);
    });
    let at = "2025-02-01T00:00:00Z";
    let found = ask(
        "visible-only",
        &["geo", "snapshot", "list", "--as-of", at],
        &network,
        0,
    );
    let actions = cmd_argvs(&found);
    assert_eq!(actions.len(), 1);
    let (exit, shown) = fwaste("visible-only-shown", &argv_of(&actions[0]));
    assert_eq!(exit, 0);
    assert!(cmd_argvs(&shown).is_empty());
    let unknown = ask(
        "other-id",
        &["geo", "snapshot", "show", "missing", "--as-of", at],
        &network,
        2,
    );
    assert!(why(&unknown).contains("older"));
    let withheld = ask(
        "withheld",
        &["market", "paths", "--origin", "cell-17", "--as-of", at],
        &network,
        5,
    );
    let (exit, again) = fwaste("inspect-older", &argv_of(&withheld.refusals[0].next.argv));
    assert_eq!(exit, 0);
    assert_eq!(found.result, again.result);
    for env in [found, shown, unknown, withheld, again] {
        assert_eq!(env.as_of, at);
        let raw = serde_json::to_string(&env).unwrap();
        for hidden in [
            "roads-2026-06",
            "2026-06-30",
            "2026-07-01",
            "north-landfill",
            "pilot-1",
        ] {
            assert!(!raw.contains(hidden), "{raw}");
        }
    }
    // The newer roads are visible now, but still belong to another snapshot.
    let old = ask(
        "unrelated",
        &[
            "geo",
            "snapshot",
            "show",
            "older",
            "--as-of",
            "2026-07-01T00:00:00Z",
        ],
        &network,
        0,
    );
    assert!(cmd_argvs(&old).is_empty());
}

/// Each path from the origin: its id, and its cost if it can be used.
fn costs(network: &[String]) -> Vec<(String, Value)> {
    let report = ask("paths", &PATHS, network, 0).result.unwrap();
    let rows = report["paths"].as_array().unwrap();
    rows.iter()
        .map(|p| {
            assert_eq!(p["usable"], !p["usd_per_st"].is_null());
            assert_eq!(p["usable"], p["stopped_by"].as_array().unwrap().is_empty());
            (
                p["path"].as_str().unwrap().to_string(),
                p["usd_per_st"].clone(),
            )
        })
        .collect()
}

fn standing(node: &str, network: &[String]) -> Value {
    let args = ["market", "catchment", "show", node];
    let report = ask(node, &args, network, 0).result.unwrap();
    report["catchment"]["origins"][0]["standing"].clone()
}

fn row(id: &str, cost: Value) -> (String, Value) {
    (id.to_string(), cost)
}

fn usd(lo: &str, hi: &str) -> Value {
    json!({"lo": lo, "hi": hi})
}

#[test]
fn a_snapshot_listed_is_the_one_shown() {
    let listed = ask("list", &["geo", "snapshot", "list"], &flags(), 0);
    let rows = listed.result.as_ref().unwrap()["snapshots"].clone();
    assert_eq!(rows.as_array().unwrap().len(), 1);
    assert_eq!(rows[0]["as_of"], "2026-06-30");
    // The next step shows that id, and it is the same snapshot down to its digest.
    let next = cmd_argvs(&listed);
    let (exit, shown) = fwaste("show", &argv_of(&next[0]));
    assert_eq!(exit, 0, "{}", why(&shown));
    let report = shown.result.as_ref().unwrap();
    assert_eq!(report["snapshot"], rows[0]);
    assert_eq!(
        report["snapshot"]["digest"],
        filed()["path_set"]["snapshot_digest"]
    );
    assert_eq!(report["legs"].as_array().unwrap().len(), 10);
    for argv in cmd_argvs(&shown) {
        let (exit, env) = fwaste("onward", &argv_of(&argv));
        assert_eq!(exit, 0, "{argv:?}: {}", why(&env));
        for argv in cmd_argvs(&env) {
            let (exit, env) = fwaste("onward", &argv_of(&argv));
            assert_eq!(exit, 0, "{argv:?}: {}", why(&env));
        }
    }
    let unknown = ask(
        "unknown",
        &["geo", "snapshot", "show", "roads-2020"],
        &flags(),
        2,
    );
    assert!(why(&unknown).contains("roads-2026-06"));
}

#[test]
fn a_drive_shows_the_legs_it_is_made_of() {
    let args = ["geo", "time", "--from", "cell-17", "--to", "north-landfill"];
    let report = ask("time", &args, &flags(), 0).result.unwrap();
    let paths = report["paths"].as_array().unwrap();
    // 12–15 and 18–24 minutes; then 8–10 and 35–45.
    let seen: Vec<&Value> = paths.iter().map(|p| &p["minutes"]).collect();
    assert_eq!(seen, [&usd("30.00", "39.00"), &usd("43.00", "55.00")]);
    assert_eq!(paths[0]["miles"], "21.50");
    assert_eq!(
        paths[0]["stops"],
        json!(["cell-17", "junction-4", "north-landfill"])
    );
    assert_eq!(paths[0]["legs"].as_array().unwrap().len(), 2);
    assert_eq!(paths[0]["basis"]["clock"], "weekday, 10 am to 2 pm");
    for (from, to) in [("cell-17", "junction-4"), ("nowhere", "north-landfill")] {
        let args = ["geo", "time", "--from", from, "--to", to];
        ask("not-a-node", &args, &flags(), 2);
    }
}

#[test]
fn law_decides_which_paths_have_a_price() {
    // By hand: 60 × 1.80 / 10 + 42 to 78 × 2.20 / 9 + 42, and 2.88 + 10 + 9 + 24 to 4.89 + 17.50 + 11 + 24.
    let north = usd("52.80", "61.07");
    let south = usd("45.88", "57.39");
    assert_eq!(
        costs(&flags()),
        [
            row("north-direct", north.clone()),
            row("north-by-transfer", Value::Null),
            row("south-by-transfer", south.clone()),
        ]
    );
    let report = ask("stopped", &PATHS, &flags(), 0).result.unwrap();
    assert_eq!(
        report["paths"][1]["stopped_by"],
        json!([{"law": "flow_control"}])
    );
    assert_eq!(report["paths"][0]["assumes"]["st_per_day"], "400");
    assert_eq!(report["paths"][0]["basis"]["prices"], "posted_schedule");

    // The two landfills' ranges overlap, so neither holds the origin.
    assert_eq!(standing("north-landfill", &flags()), "contested");
    assert_eq!(standing("south-landfill", &flags()), "contested");

    // Turn the law around: the direct haul is shut and the transfer opens, at 2.88 + 6.36 + 9 + 42 and up.
    let (_dir, turned) = altered("turned", true, |v| {
        v["path_set"]["paths"][0]["law"][0]["allows"] = json!(false);
        v["path_set"]["paths"][1]["law"][0]["allows"] = json!(true);
    });
    assert_eq!(
        costs(&turned),
        [
            row("north-direct", Value::Null),
            row("north-by-transfer", usd("60.24", "69.14")),
            row("south-by-transfer", south),
        ]
    );
    assert_eq!(standing("north-landfill", &turned), "lost");
    let args = ["market", "catchment", "show", "south-landfill", "--paths"];
    let report = ask("south", &args, &turned, 0).result.unwrap();
    assert_eq!(report["catchment"]["dominated_origins"], json!(["cell-17"]));
    assert_eq!(report["catchment"]["contested_origins"], json!([]));
    assert_eq!(report["catchment"]["legal_market"], false);
    assert_eq!(report["paths"].as_array().unwrap().len(), 1);
}

#[test]
fn a_one_way_road_changes_only_the_path_that_used_it() {
    let before = costs(&flags());
    let (_dir, one_way) = altered("one-way", true, |v| {
        let legs = v["snapshots"][0]["legs"].as_array_mut().unwrap();
        legs.retain(|l| !(l["from"] == "junction-4" && l["to"] == "cell-17"));
        assert_eq!(legs.len(), 9);
    });
    let after = costs(&one_way);
    assert_eq!(after[0], row("north-direct", Value::Null));
    assert_eq!(after[1..], before[1..]);
    let report = ask("gap", &PATHS, &one_way, 0).result.unwrap();
    let gap = json!([{"no_road": ["junction-4", "cell-17"]}]);
    assert_eq!(report["paths"][0]["stopped_by"], gap);
    assert_eq!(standing("north-landfill", &one_way), "unreachable");
    assert_eq!(standing("south-landfill", &one_way), "dominated");
}

const NORTH: [&str; 5] = ["market", "catchment", "show", "north-landfill", "--paths"];

fn refused_read_and_preview(args: &[&str], network: &[String], exit: i32, code: &str) {
    let actual = ask("read-unusable", args, network, exit);
    let mut with_plan = args.to_vec();
    with_plan.push("--plan");
    let preview = ask("plan-unusable", &with_plan, network, exit);
    assert!(actual.result.is_none() && preview.result.is_none());
    assert_eq!(actual.refusals, preview.refusals);
    assert_eq!(actual.refusals.len(), 1);
    assert_eq!(actual.refusals[0].code, code);
    assert_eq!(actual.refusals[0].next, actual.next_actions[0]);
    assert_eq!(actual.next_actions, preview.next_actions);
}

#[test]
fn capacity_removes_a_price_from_both_sides_of_the_comparison() {
    let (_d, full) = altered("full", false, |v| {
        v["path_set"]["paths"][0]["st_per_day"] = json!("0.000");
    });
    let paths = ask("full-prices", &PATHS, &full, 0).result.unwrap();
    let first = &paths["paths"][0];
    assert_eq!(first["stopped_by"], json!(["zero_capacity"]));
    assert_eq!(first["assumes"]["st_per_day"], "0.000");
    assert_eq!(first["usable"], false);
    assert!(first["usd_per_st"].is_null());
    let north = ask("full-north", &NORTH, &full, 0).result.unwrap();
    assert_eq!(&north["paths"][0], first);
    assert_eq!(north["catchment"]["origins"][0]["standing"], "unreachable");
    let south = ask(
        "full-south",
        &["market", "catchment", "show", "south-landfill"],
        &full,
        0,
    )
    .result
    .unwrap();
    let row = &south["catchment"]["origins"][0];
    assert_eq!(row["standing"], "dominated");
    assert_eq!(row["others_usd_per_st"], json!({}));
    assert_eq!(row["usd_per_st"], usd("45.88", "57.39"));

    let (_d, alternative) = altered("spare-transfer", false, |v| {
        v["path_set"]["paths"][0]["st_per_day"] = json!("0");
        v["path_set"]["paths"][1]["law"][0]["allows"] = json!(true);
    });
    let answer = ask("spare", &NORTH, &alternative, 0).result.unwrap();
    let row = &answer["catchment"]["origins"][0];
    assert_eq!(row["standing"], "lost");
    assert_eq!(row["usd_per_st"], usd("60.24", "69.14"));
    assert_eq!(
        row["others_usd_per_st"]["south-landfill"],
        usd("45.88", "57.39")
    );
    assert_eq!(row["basis"]["service"], "collected waste, any weekday");
    let drive = ["geo", "time", "--from", "cell-17", "--to", "north-landfill"];
    let time = ask("loaded", &drive, &alternative, 0).result.unwrap();
    assert_eq!(time["paths"][0]["minutes"], usd("30.00", "39.00"));
}

#[test]
fn missing_limit_or_small_positive_flow_is_not_a_recorded_closure() {
    let initial = costs(&flags());
    for limit in [Value::Null, json!("0.000000001")] {
        let (_d, road) = altered("flow", false, |v| {
            v["path_set"]["paths"][0]["st_per_day"] = limit.clone();
        });
        assert_eq!(costs(&road), initial);
        assert_eq!(standing("north-landfill", &road), "contested");
    }
}

#[test]
fn compare_only_equivalent_services_for_the_same_origin() {
    let (_d, different) = altered("different", false, |v| {
        v["path_set"]["paths"][2]["service"] = json!("clean fill only");
    });
    assert_eq!(costs(&different), costs(&flags()));
    refused_read_and_preview(&NORTH, &different, 3, "FWASTE-REF-210");

    let (_d, second) = altered("two-origins", true, |v| {
        let s = &mut v["snapshots"][0];
        s["places"]["cell-25"] = json!("origin");
        s["places"]["cell-26"] = json!("origin");
        for (idx, key) in [(0, "from"), (1, "to")] {
            let mut leg = s["legs"][idx].clone();
            leg[key] = json!("cell-25");
            s["legs"].as_array_mut().unwrap().push(leg);
        }
        let paths = v["path_set"]["paths"].as_array_mut().unwrap();
        paths[1]["service"] = json!("blocked service");
        let mut another = paths[0].clone();
        another["id"] = json!("second");
        another["service"] = json!("clean fill only");
        another["stages"][0]["out"][0] = json!("cell-25");
        another["stages"][0]["back"][2] = json!("cell-25");
        paths.push(another);
    });
    let r = ask("distinct-origins", &NORTH, &second, 0).result.unwrap();
    let rows = r["catchment"]["origins"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0]["standing"], "contested");
    assert_eq!(rows[1]["standing"], "dominated");
    assert_eq!(rows[1]["basis"]["service"], "clean fill only");
    assert_eq!(rows[2]["origin"], "cell-26");
    assert_eq!(rows[2]["standing"], "unreachable");
    assert!(rows[2]["usd_per_st"].is_null());
    assert!(rows[2]["basis"]["service"].is_null());
}

#[test]
fn invalid_road_and_haul_inputs_cannot_support_a_price() {
    for change in [
        ("/snapshots/0/legs/0/miles", "-70"),
        ("/snapshots/0/legs/1/minutes/0", "-1"),
        ("/snapshots/0/clock", " "),
        ("/snapshots/0/places/east-transfer", "junction"),
        ("/path_set/paths/1/kind", "barge"),
        ("/path_set/paths/2/kind", "transfer_rail"),
        ("/path_set/paths/0/st_per_day", "-0.1"),
        ("/path_set/paths/0/st_per_day", "unknown"),
        ("/path_set/paths/0/law/0/source", " "),
        ("/path_set/paths/0/service", ""),
    ] {
        let (_d, invalid) = altered("bad-value", true, |v| {
            *v.pointer_mut(change.0).unwrap() = json!(change.1);
        });
        refused_read_and_preview(&PATHS, &invalid, 4, "FWASTE-REF-254");
        refused_read_and_preview(&NORTH, &invalid, 4, "FWASTE-REF-254");
    }
}

#[test]
fn older_paths_on_a_newer_snapshot_are_refused_even_at_the_same_distance() {
    let newer = |v: &mut Value| v["snapshots"][0]["as_of"] = json!("2026-07-01");
    let (_dir, mixed) = altered("mixed", false, newer);
    let asked: [&[&str]; 3] = [
        &["geo", "time", "--from", "cell-17", "--to", "north-landfill"],
        &PATHS,
        &["market", "catchment", "show", "north-landfill"],
    ];
    for args in asked {
        let env = ask("stale", args, &mixed, 4);
        assert_eq!(env.refusals[0].code, "FWASTE-REF-231");
        assert!(env.result.is_none());
        let mut preview = args.to_vec();
        preview.push("--plan");
        preview.extend(["--as-of", &env.as_of]);
        let planned = ask("stale-preview", &preview, &mixed, 4);
        assert_eq!(planned.refusals, env.refusals);
        assert!(planned.result.is_none());
        // It offers the snapshot the paths must be worked on, and that runs.
        let show = cmd_argvs(&env).into_iter().find(|a| a[1] == "geo").unwrap();
        let (exit, env) = fwaste("show", &argv_of(&show));
        assert_eq!(exit, 0, "{}", why(&env));
        assert!(
            cmd_argvs(&env).is_empty(),
            "the stale paths still need reworking"
        );
    }
    // Worked again on that snapshot, the same distances give the same answers under the new date.
    let (_dir, reworked) = altered("reworked", true, newer);
    assert_eq!(costs(&reworked), costs(&flags()));
    let report = ask("fresh", &PATHS, &reworked, 0).result.unwrap();
    assert_eq!(report["paths"][0]["knowledge"]["freshness"], "2026-07-01");

    let mut other = flags();
    other[3] = format!("sha256:{}", "0".repeat(64));
    let env = ask("pin", &["geo", "snapshot", "list"], &other, 8);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-530");
    let plan = ask(
        "wrong-pin-preview",
        &["geo", "snapshot", "list", "--plan"],
        &other,
        8,
    );
    assert_eq!(env.refusals, plan.refusals);
    assert!(plan.result.is_none() && cmd_argvs(&plan).is_empty());
}

/// The seven airspace, geo and market commands, held to a second calculation in Python's exact fractions.
#[test]
fn every_answer_matches_exact_fractions_on_worked_and_random_files() {
    let out = std::process::Command::new("python3")
        .args(["-I", "-B"])
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/e2e/bd-039/recount.py"
        ))
        .args(["--binary", env!("CARGO_BIN_EXE_fwaste"), "--random", "12"])
        .env(
            "FWASTE_E2E_RUN_ID",
            format!("bd-039-{}", std::process::id()),
        )
        .output()
        .expect("python3 runs the recount (the e2e scripts already require it)");
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{}\n{}",
        said.lines().last().unwrap_or_default(),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        said.contains("every answer matches exact fractions"),
        "{said}"
    );
}
