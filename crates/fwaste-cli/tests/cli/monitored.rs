//! Real reads of one Sim history, including the commands printed by the CLI.

use super::{OccurrenceId, TxTime, World, Writer, check_steps, fresh, run_fwaste, write_mandate};
use fwaste_ledger::forecast_registry::{ForecastRecord, ResolutionRecord, register, resolve};
use fwaste_wire::canonical::canonical_digest;
use serde_json::{Value, json};
use std::fs;

const T: i64 = 1_800_000_000; // 2027-01-15T08:00:00Z
const RELEASE: i64 = T + 90 * 86_400;

fn prediction(site: &str, model: &str) -> ForecastRecord {
    serde_json::from_value(json!({
        "estimand":"tonnage.monthly", "subject":site,
        "horizon_start":"2027-02-01", "horizon_end":"2027-03-01",
        "cut":format!("sha256:{}", "a".repeat(64)),
        "dist":{"kind":"quantiles","points":[{
            "level":"0.5","value":if model=="model" { "110" } else { "100" }
        }]},
        "rule":{"kind":"crps"}, "resolution_source":"scale",
        "publication_by":"2027-05-01", "target_vintage":{"kind":"first_release"},
        "model":model, "baseline":if model=="model" {"ref"} else {"naive"}, "purpose":"prospective"
    }))
    .unwrap()
}

fn store(forecast: &str) -> Value {
    let tons = |v: &str| json!({"amount":v,"quantum":"0.01","unit":"st","basis":"as_received"});
    let point = json!({
        "id":"claim.month","world":"sim","subject":"north",
        "measurand":{"id":"tonnage.monthly","family":{"family":"world","operator":"op.scale"}},
        "support":"month.2027-02", "valid_from":"2027-02-01","valid_to":"2027-03-01",
        "as_of":"2027-01-20T00:00:00Z","cut":format!("sha256:{}", "a".repeat(64)),
        "value":{"kind":"point","value":tons("110.00")},
        "evidence":{"class":"modelled_calibrated","model":"model","calibration":"cal.trial"},
        "knowledge":{"availability":{"state":"observed"},"freshness":{"state":"stale","clock":"scale"},
            "consistency":{"state":"conflicted","contradiction":"quarrel"},"visibility":{"state":"visible"},
            "estimation":"known"},
        "lineage":[{"event":"obs.trial","citations":["src.example"],"shared_errors":[]}],
        "ancestry":[],"verification":null,"basis":{"mass":"as_received"},"forecast":forecast,"supersedes":null
    });
    let mut wider = point.clone();
    wider["id"] = json!("claim.wider");
    wider["supersedes"] = point["id"].clone();
    wider["as_of"] = json!("2027-04-16T00:00:00Z");
    wider["knowledge"]["estimation"] = json!("estimated");
    wider["value"] = json!({"kind":"interval", "lo":tons("86.00"),"hi":tons("134.00"),
        "interval":{"kind":"uncertainty_under_assumptions","set":"assumptions.post-breach"}});
    json!({"claims":[point,wider]})
}

#[test]
fn evidence_plans_bind_inputs_and_the_observed_journal_prefix() {
    use sha2::{Digest as _, Sha256};

    let dir = fresh("ledger preview");
    let ledger = dir.0.join("review run");
    let at = TxTime::from_unix_seconds(T);
    let (mut writer, _) = Writer::open(&ledger, "review", at, 3600).unwrap();
    let add = |writer: &mut Writer, id: u8, site, time| {
        register(
            writer,
            OccurrenceId::from_bytes([id; 16]),
            World::Sim,
            &prediction(site, "model"),
            time,
        )
        .unwrap()
        .forecast
        .to_string()
    };
    let key = add(&mut writer, 1, "north", at);
    let run = ledger.to_str().unwrap();
    let alarm = dir.0.join("model alarm.json");
    let monthly = dir.0.join("monthly inputs.json");
    let grant_path = dir.0.join("readers.json");
    let permissions = ["forecast.monitor", "forecast.show", "replay"];
    let grant = write_mandate(&grant_path, "reviewer", &permissions, 4_070_908_800);
    let context = [
        "--world",
        "sim",
        "--principal",
        "reviewer",
        "--mandate",
        grant.as_str(),
    ];
    let cut = "2027-06-15T00:00:00Z";
    let monitor = [
        "forecast",
        "monitor",
        run,
        "--monitor",
        alarm.to_str().unwrap(),
        "--forecast",
        key.as_str(),
    ];
    let series = ["replay", run, "--calibrate", monthly.to_str().unwrap()];
    let id = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "plan-check".into());
    let mut log = String::new();
    let mut invoke = |name: &str, args: &[&str], status: i32| {
        let (rc, _, reply) = run_fwaste("GATE-CORE-02", "BD-014", name, args, &id, &mut log);
        assert_eq!(rc, status, "{name}: {reply}");
        assert_eq!(reply["receipts"], json!([]));
        if status == 8 {
            assert_eq!(reply["refusals"][0]["code"], "FWASTE-REF-530");
            assert!(reply["result"].is_null());
        }
        reply
    };
    let follow = |reply: &Value| {
        assert_eq!(reply["next_actions"][0]["kind"], "cmd");
        assert_eq!(reply["next_actions"][0]["argv"][0], "fwaste");
        reply["next_actions"][0]["argv"]
            .as_array()
            .unwrap()
            .iter()
            .skip(1)
            .map(|s| s.as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let spec = json!({"model":"model","baseline":"ref","min_pairs":1,"threshold":"0","vintage":{"kind":"first_release"}});
    let monitor_text = spec.to_string();
    let observations = include_str!("../../../../tests/e2e/gate-data-02/monthly.json");
    let mut commands = Vec::new();
    for (name, words, file, contents, field, flag) in [
        (
            "monitor",
            monitor.as_slice(),
            &alarm,
            monitor_text.as_str(),
            "monitor_pin",
            "--monitor-pin",
        ),
        (
            "calibration",
            series.as_slice(),
            &monthly,
            observations,
            "calibration_pin",
            "--calibration-pin",
        ),
    ] {
        let read = [&context[..], words, &["--as-known-at", cut]].concat();
        let mut plan = read.clone();
        plan.push("--plan");
        let missing = invoke(&format!("{name}-missing"), &read, 5);
        let absent = invoke(&format!("{name}-missing-plan"), &plan, 5);
        assert_eq!(missing["next_actions"], absent["next_actions"]);
        fs::write(file, contents).unwrap();
        let check = invoke(&format!("{name}-preview"), &plan, 0);
        let result = &check["result"];
        let detail = &result["plan"];
        assert_eq!(result.as_object().unwrap().len(), 2);
        assert_eq!(
            detail[field],
            format!("sha256:{:x}", Sha256::digest(contents.as_bytes()))
        );
        assert_eq!(detail["as_known_at"], cut);
        assert_eq!(detail["ready"], true);
        assert_eq!(detail["commit_supported"], false);
        assert_eq!(detail["effects"], json!([]));
        assert_eq!(detail["expected_refusals"], json!([]));
        let action = follow(&check);
        let args = action.iter().map(String::as_str).collect::<Vec<_>>();
        assert!(!args.contains(&"--plan") && !args.contains(&"--as-of"));
        for (k, v) in [(flag, field), ("--ledger-root", "ledger_root")] {
            assert!(
                args.windows(2)
                    .any(|w| w == [k, detail[v].as_str().unwrap()])
            );
        }
        let after = invoke(&format!("{name}-follow"), &args, 0);
        assert_eq!(after["mandate"], "mandate.reviewer");
        assert_eq!(after["principal"], "reviewer");
        let report = &after["result"];
        if name == "calibration" {
            assert_eq!(detail["verbs"], json!(["replay", "forecast.show"]));
            assert_eq!(detail["admission_verified"], false);
            assert_eq!(detail["observation_source"], "caller_supplied");
            assert_eq!(detail["ledger_root"], report["head"]);
            assert_eq!(report["calibration"]["ledger_head"], detail["ledger_root"]);
        } else {
            assert_eq!(detail["verbs"], json!(["forecast.monitor"]));
            assert_eq!(detail["ledger_root"], report["ledger_root"]);
            assert_eq!(detail[field], report[field]);
        }
        // A byte-only change still invalidates approval of the older file.
        fs::write(file, format!("{contents}\n")).unwrap();
        invoke(&format!("{name}-replaced"), &args, 8);
        invoke(
            &format!("{name}-replaced-plan"),
            &[args.clone(), vec!["--plan"]].concat(),
            8,
        );
        fs::write(file, contents).unwrap();
        write_mandate(&grant_path, "reviewer", &["replay"], 4_070_908_800);
        let denied = invoke(&format!("{name}-permission"), &args, 7);
        assert_eq!(denied["refusals"][0]["code"], "FWASTE-REF-301");
        write_mandate(&grant_path, "reviewer", &permissions, 4_070_908_800);
        commands.push((name, action));
    }
    let head = invoke(
        "head-preview",
        &[&context[..], &monitor, &["--plan"]].concat(),
        0,
    );
    assert!(head["result"]["plan"]["as_known_at"].is_null());
    commands.push(("head", follow(&head)));
    invoke("missing-cut", &[&series[..], &["--plan"]].concat(), 2);
    invoke(
        "wrong-clock",
        &[&monitor[..], &["--as-of", cut, "--plan"]].concat(),
        2,
    );
    invoke(
        "orphan-pin",
        &["replay", run, "--ledger-root", "x", "--plan"],
        2,
    );
    add(&mut writer, 2, "east", TxTime::from_unix_seconds(T + 1));
    for (name, command) in commands {
        let args = command.iter().map(String::as_str).collect::<Vec<_>>();
        invoke(&format!("{name}-changed-history"), &args, 8);
    }
    assert_eq!(check_steps(&log, &id).unwrap(), 21);
}

#[test]
fn breach_at_the_second_of_retrieval_protects_later_reads() {
    let dir = fresh("claim review");
    let ledger = dir.0.join("model run");
    let run = ledger.to_str().unwrap();
    let (mut writer, _) =
        Writer::open(&ledger, "test", TxTime::from_unix_seconds(T), 3600).unwrap();
    let mut keys = Vec::new();
    for (n, (site, model)) in [
        ("north", "model"),
        ("north", "ref"),
        ("south", "model"),
        ("south", "ref"),
    ]
    .into_iter()
    .enumerate()
    {
        keys.push(
            register(
                &mut writer,
                OccurrenceId::from_bytes([n as u8 + 1; 16]),
                World::Sim,
                &prediction(site, model),
                TxTime::from_unix_seconds(T),
            )
            .unwrap()
            .forecast
            .to_string(),
        );
    }
    // One loss of ten, then a win of ten. Commit in reverse order so only
    // the retrieval clocks reveal when the first breach became observable.
    for (i, key) in keys.iter().enumerate().rev() {
        let r: ResolutionRecord = serde_json::from_value(json!({
            "forecast":key, "vintage":{"kind":"first_release"},
            "outcome":{"kind":"value","value":if i<2 {"100"} else {"110"}},
            "published":RELEASE,"retrieved":RELEASE+if i<2 {i as i64} else {86_400*2}
        }))
        .unwrap();
        resolve(
            &mut writer,
            OccurrenceId::from_bytes([11 + i as u8; 16]),
            World::Sim,
            &r,
            TxTime::from_unix_seconds(T + 1),
        )
        .unwrap();
    }
    let manifest = store(&keys[0]);
    let claims = dir.0.join("month claims.json");
    let alarm = dir.0.join("model alarm.json");
    let monitor = json!({"model":"model","baseline":"ref","min_pairs":1,"threshold":"0","vintage":{"kind":"first_release"}});
    let save = |v: &Value| fs::write(&claims, v.to_string()).unwrap();
    save(&manifest);
    fs::write(&alarm, monitor.to_string()).unwrap();
    let grant_path = dir.0.join("readers.json");
    let grant = write_mandate(
        &grant_path,
        "reviewer",
        &["claim.show", "claim.why", "forecast.monitor"],
        4_070_908_800,
    );
    let run_id = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "claims-local".into());
    let mut log = String::new();
    let mut send = |step: &str, argv: &[&str], expected: i32, code: &str| {
        let (rc, env, v) = run_fwaste("GATE-FCST-01", "BD-016", step, argv, &run_id, &mut log);
        assert_eq!(rc, expected, "{step} {v}");
        assert_eq!(
            env.refusals.first().map(|e| e.code.as_str()).unwrap_or(""),
            code,
            "{step} {v}"
        );
        v
    };
    let before = "2027-04-15T08:00:00Z";
    let breach = "2027-04-15T08:00:01Z";
    let late = "2027-05-01T00:00:00Z";
    let flags = ["--run", run, "--monitor", alarm.to_str().unwrap()];
    let raw = [
        "--world",
        "sim",
        "--principal",
        "reviewer",
        "--mandate",
        &grant,
        "claim",
        "show",
        "claim.month",
        "--store",
        claims.to_str().unwrap(),
    ];
    let view = [&raw[..], &flags].concat();
    let now = [&view[..], &["--as-of", late]].concat();
    let wide = [&now[..], &["--widened", "claim.wider"]].concat();
    let original = send(
        "historical",
        &[&raw[..], &["--as-of", late]].concat(),
        0,
        "",
    );
    assert_eq!(original["result"]["monitor_review"]["state"], "unchecked");
    send(
        "needs-monitor",
        &[&raw[..], &["--as-of", late, "--require-known"]].concat(),
        5,
        "",
    );
    send("needs-file", &[&raw[..], &["--run", run]].concat(), 2, "");
    let early = send(
        "before",
        &[&view[..], &["--as-of", before, "--require-known"]].concat(),
        0,
        "",
    );
    assert_eq!(early["result"]["monitor_review"]["state"], "insufficient");
    assert!(early["result"]["monitor_review"]["first_breach_at"].is_null());
    let at = [&view[..], &["--as-of", breach]].concat();
    send("no-interval", &at, 4, "FWASTE-REF-202");
    send(
        "invisible",
        &[&at[..], &["--widened", "claim.wider"]].concat(),
        5,
        "",
    );
    let refused = send(
        "lost-known",
        &[&now[..], &["--require-known"]].concat(),
        3,
        "FWASTE-REF-201",
    );
    let follow = |e: &Value| {
        e["next_actions"][0]["argv"]
            .as_array()
            .unwrap()
            .iter()
            .skip(1)
            .map(|v| v.as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let why = follow(&refused);
    assert!(why.iter().any(|w| w == "why"));
    send(
        "trace-evidence",
        &why.iter().map(String::as_str).collect::<Vec<_>>(),
        0,
        "",
    );
    let report = send(
        "current",
        &[
            "forecast",
            "monitor",
            run,
            "--monitor",
            flags[3],
            "--as-known-at",
            late,
        ],
        0,
        "",
    );
    assert_eq!(report["result"]["status"]["state"], "within");
    assert_eq!(report["result"]["first_breach"]["as_known_at"], breach);
    assert_eq!(report["result"]["recalibration_required"], true);
    assert_eq!(
        report["result"]["claim_policy"],
        json!({"read_only":true, "demote_known_at_this_cut":true, "widen_intervals_at_this_cut":true})
    );
    let preview = send("preview", &[&wide[..], &["--plan"]].concat(), 0, "");
    let plan = &preview["result"]["plan"];
    assert_eq!(plan["verbs"], json!(["claim.show", "forecast.monitor"]));
    let again = follow(&preview);
    let args = again.iter().map(String::as_str).collect::<Vec<_>>();
    assert!(!args.contains(&"--plan"));
    for (flag, field) in [
        ("--pin", "pin"),
        ("--monitor-pin", "monitor_pin"),
        ("--ledger-root", "ledger_root"),
    ] {
        let p = plan[field].as_str().unwrap();
        assert!(p.starts_with("sha256:"));
        assert!(args.windows(2).any(|pair| pair == [flag, p]));
    }
    let read = send("follow", &args, 0, "");
    let answer = &read["result"];
    assert_eq!(answer["id"], "claim.wider");
    assert_eq!(answer["value"], manifest["claims"][1]["value"]);
    assert_eq!(answer["knowledge"], manifest["claims"][1]["knowledge"]);
    assert_eq!(answer["monitor_review"]["first_breach_at"], breach);
    assert_eq!(
        answer["monitor_review"]["ledger_root"],
        report["result"]["ledger_root"]
    );
    assert_eq!(answer["monitor_review"]["state"], "within");
    assert_eq!(answer["monitor_review"]["recalibration_required"], true);
    assert_eq!(read["mandate"], "mandate.reviewer");
    let inspect = follow(&read);
    let inspect_args = inspect.iter().map(String::as_str).collect::<Vec<_>>();
    let inspected = send("inspect-monitor", &inspect_args, 0, "");
    assert_eq!(inspected["mandate"], read["mandate"]);
    assert_eq!(inspected["result"]["basis_forecast"], keys[0]);
    for field in [
        "as_known_at",
        "ledger_root",
        "monitor_pin",
        "comparisons",
        "status",
        "first_breach",
    ] {
        assert_eq!(
            inspected["result"][field], report["result"][field],
            "{field}"
        );
    }
    for flag in ["--monitor-pin", "--ledger-root"] {
        let mut changed = inspect_args.clone();
        let i = changed.iter().position(|s| *s == flag).unwrap();
        changed[i + 1] = "sha256:wrong";
        let denied = send(&format!("wrong-follow-{i}"), &changed, 8, "FWASTE-REF-530");
        assert!(denied["result"].is_null());
    }
    assert_eq!(read["as_of"], late);
    assert_eq!(fs::read_to_string(&claims).unwrap(), manifest.to_string());
    assert_eq!(fs::read_to_string(&alarm).unwrap(), monitor.to_string());
    for (path, val) in [
        ("/supersedes", json!("other")),
        ("/value/hi/amount", json!("109.00")),
        ("/value/interval", json!({"kind":"certified_enclosure"})),
        ("/knowledge/estimation", json!("known")),
        ("/knowledge/freshness", json!({"state":"current"})),
        ("/lineage", json!([])),
        ("/verification", json!("source_inspected")),
        ("/as_of", json!("2027-04-14T00:00:00Z")),
    ] {
        let mut bad = manifest.clone();
        *bad["claims"][1].pointer_mut(path).unwrap() = val;
        save(&bad);
        send(
            &format!("wider-{}", path[1..].replace('/', "-")),
            &wide,
            4,
            "FWASTE-REF-202",
        );
    }
    send("store-changed", &args, 8, "FWASTE-REF-530");
    for (path, val) in [
        ("/subject", json!("south")),
        ("/world", json!("shadow")),
        ("/evidence/model", json!("other")),
        ("/cut", json!("cut.other")),
        ("/valid_to", json!("2027-03-02")),
        ("/measurand/id", json!("price")),
        ("/as_of", json!("2027-01-01T00:00:00Z")),
    ] {
        let mut bad = manifest.clone();
        *bad["claims"][0].pointer_mut(path).unwrap() = val;
        save(&bad);
        send(
            &format!("wrong-{}", path[1..].replace('/', "-")),
            &wide,
            2,
            "",
        );
    }
    save(&manifest);
    let mut invalid = monitor.clone();
    invalid["vintage"] = json!({"kind":"final"});
    fs::write(&alarm, invalid.to_string()).unwrap();
    send("wrong-monitor", &wide, 2, "");
    send("changed-monitor", &args, 8, "FWASTE-REF-530");
    for (label, verb) in [
        ("no-monitor", "claim.show"),
        ("no-claim", "forecast.monitor"),
    ] {
        write_mandate(&grant_path, "reviewer", &[verb], 4_070_908_800);
        send(label, &args, 7, "FWASTE-REF-301");
    }
    write_mandate(
        &grant_path,
        "reviewer",
        &["claim.show", "forecast.monitor"],
        4_070_908_800,
    );
    fs::write(&alarm, monitor.to_string()).unwrap();
    // Same two files, different ledger prefix. Do not silently accept a
    // review against a different history, even for an unrelated subject.
    register(
        &mut writer,
        OccurrenceId::from_bytes([25; 16]),
        World::Sim,
        &prediction("east", "model"),
        TxTime::from_unix_seconds(T + 2),
    )
    .unwrap();
    send("changed-prefix", &args, 8, "FWASTE-REF-530");
    assert_eq!(check_steps(&log, &run_id).unwrap(), 35);
}

#[test]
fn a_second_instrument_cannot_mask_a_breach_on_the_claims_own_basis() {
    use fwaste_ledger::forecast_registry::Purpose;

    let dir = fresh("two instruments");
    let ledger = dir.0.join("measurements");
    let run = ledger.to_str().unwrap();
    let (mut writer, _) =
        Writer::open(&ledger, "test", TxTime::from_unix_seconds(T), 3600).unwrap();
    // Loss of ten at the scale and gain of ten at a different instrument.
    // Both pairs become visible at the exact same second. An unresolved
    // registration on another site belongs with the first pair.
    let mut keys = Vec::new();
    for (i, (site, model)) in [
        ("north", "model"),
        ("north", "ref"),
        ("south", "model"),
        ("south", "ref"),
        ("east", "model"),
        ("north", "model"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut record = prediction(site, model);
        if site == "south" {
            record.resolution_source = "second-scale".into();
        }
        if i == 5 {
            record.purpose = Purpose::Backtest;
        }
        let key = register(
            &mut writer,
            OccurrenceId::from_bytes([i as u8 + 1; 16]),
            World::Sim,
            &record,
            TxTime::from_unix_seconds(T),
        )
        .unwrap()
        .forecast;
        keys.push(key.to_string());
    }
    for (i, key) in keys.iter().take(4).enumerate() {
        let resolution: ResolutionRecord = serde_json::from_value(json!({
            "forecast":key,"vintage":{"kind":"first_release"},
            "outcome":{"kind":"value","value":if i<2 {"100"} else {"110"}},
            "published":RELEASE-1,"retrieved":RELEASE
        }))
        .unwrap();
        resolve(
            &mut writer,
            OccurrenceId::from_bytes([11 + i as u8; 16]),
            World::Sim,
            &resolution,
            TxTime::from_unix_seconds(T + 1),
        )
        .unwrap();
    }
    let path = dir.0.join("policy.json");
    let monitor = json!({"model":"model","baseline":"ref","min_pairs":1,"threshold":"0","vintage":{"kind":"first_release"}});
    fs::write(&path, monitor.to_string()).unwrap();
    let alarm = path.to_str().unwrap();
    let run_id = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "instruments-local".into());
    let mut log = String::new();
    let mut send = |name: &str, args: &[&str], expected: i32| {
        let (exit, _, env) = run_fwaste("GATE-FCST-01", "BD-016", name, args, &run_id, &mut log);
        assert_eq!(exit, expected, "{name} {env}");
        env
    };
    let at = "2027-05-01T00:00:00Z";
    let all = [
        "forecast",
        "monitor",
        run,
        "--monitor",
        alarm,
        "--as-known-at",
        at,
    ];
    let summary = send("two-sources", &all, 0);
    assert_eq!(summary["result"]["status"]["state"], "incomparable");
    let select = |i: usize| [&all[..], &["--forecast", keys[i].as_str()]].concat();
    let losing = send("north-only-basis", &select(0), 0);
    let report = &losing["result"];
    assert_eq!(report["basis_forecast"], keys[0]);
    assert_eq!(report["status"]["state"], "breached");
    assert_eq!(
        report["first_breach"]["as_known_at"],
        "2027-04-15T08:00:00Z"
    );
    assert_eq!(report["ledger_root"], summary["result"]["ledger_root"]);
    let groups = report["comparisons"].as_array().unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0]["observations"].as_array().unwrap().len(), 2);
    assert_eq!(groups[0]["basis"]["resolution_source"], "scale");
    assert_eq!(groups[0]["pairs"], 1);
    let action = losing["next_actions"][0]["argv"].as_array().unwrap();
    let args = action[1..]
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect::<Vec<_>>();
    let followed = send("inspect-one", &args, 0);
    assert_eq!(followed["result"]["count"], 1);
    assert_eq!(followed["result"]["forecasts"][0]["forecast"], keys[0]);
    let other = send("other-scale", &select(2), 0);
    assert_eq!(other["result"]["status"]["state"], "within");
    assert!(other["result"]["first_breach"].is_null());
    assert_eq!(
        send("unresolved-anchor", &select(4), 0)["result"]["comparisons"],
        report["comparisons"]
    );
    send("not-the-model", &select(1), 2);
    send(
        "invalid-key",
        &[&all[..], &["--forecast", "bad"]].concat(),
        2,
    );
    send(
        "not-yet-visible",
        &[
            &all[..5],
            &[
                "--forecast",
                &keys[0],
                "--as-known-at",
                "2027-01-01T00:00:00Z",
            ],
        ]
        .concat(),
        5,
    );
    let claims = dir.0.join("claims.json");
    fs::write(&claims, store(&keys[0]).to_string()).unwrap();
    let request = [
        "claim",
        "show",
        "claim.month",
        "--store",
        claims.to_str().unwrap(),
        "--as-of",
        at,
        "--monitor",
        alarm,
        "--run",
        run,
    ];
    let require = [&request[..], &["--require-known"]].concat();
    let wrong = send("not-known", &require, 3);
    assert_eq!(wrong["refusals"][0]["code"], "FWASTE-REF-201");
    let wider = send(
        "use-wider",
        &[&request[..], &["--widened", "claim.wider"]].concat(),
        0,
    );
    let policy = &wider["result"]["monitor_review"];
    assert_eq!(policy["basis_forecast"], report["basis_forecast"]);
    assert_eq!(
        policy["status_pin"],
        canonical_digest(&report["status"]).unwrap()
    );
    assert_eq!(
        policy["comparison_basis_pin"],
        canonical_digest(&groups[0]["basis"]).unwrap()
    );
    let action = wider["next_actions"][0]["argv"].as_array().unwrap();
    let args = action[1..]
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect::<Vec<_>>();
    let reopened = send("follow-comparison", &args, 0);
    assert_eq!(reopened["result"]["status"], report["status"]);
    assert_eq!(reopened["result"]["comparisons"], report["comparisons"]);
    assert_eq!(policy["monitor_pin"], report["monitor_pin"]);
    assert_eq!(
        policy["first_breach_at"],
        report["first_breach"]["as_known_at"]
    );
    fs::write(&claims, store(&keys[5]).to_string()).unwrap();
    let backtest = send("backtest", &require, 3);
    assert_eq!(backtest["refusals"][0]["code"], "FWASTE-REF-206");
    assert_eq!(check_steps(&log, &run_id).unwrap(), 12);
}
