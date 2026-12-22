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
        // It offers the snapshot the paths must be worked on, and that runs.
        let show = cmd_argvs(&env).into_iter().find(|a| a[1] == "geo").unwrap();
        let (exit, env) = fwaste("show", &argv_of(&show));
        assert_eq!(exit, 0, "{}", why(&env));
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
