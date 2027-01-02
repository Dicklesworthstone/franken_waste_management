//! BD-018. Real read-only CLI replay of a supplied series on a nonempty journal.
use super::capture::Visit;
use super::{
    Date, EffectKind, Intent, OccurrenceId, TimeInterval, TxTime, Value, World, Writer,
    check_steps, cli_step, fresh, json, to_canonical_bytes, write_mandate,
};
use fwaste_verify::e2e::{expectations, scenarios};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

const MONTHLY: &str = include_str!("../../../../tests/e2e/gate-data-02/monthly.json");
const EARLY: &str = "2027-04-15T00:00:00Z";
const LATE: &str = "2027-06-15T00:00:00Z";

#[test]
fn replay_corrections_at_two_cuts() {
    let dir = fresh("calibration");
    let path = dir.0.join("ticket ledger");
    let request = dir.0.join("monthly observations.json");
    let run = "ticket ledger";
    let file = "monthly observations.json";
    let at = TxTime::parse("2027-04-06T00:00:00Z").unwrap();
    let valid = TimeInterval::new(
        Date::new(2027, 1, 1).unwrap(),
        Date::new(2027, 2, 1).unwrap(),
    )
    .unwrap();
    let (mut writer, _) = Writer::open(&path, "calibration", at, 3600).unwrap();
    let admit = |w: &mut Writer, id: u8, time| {
        let payload = to_canonical_bytes(&json!({"ticket":id})).unwrap();
        w.admit(
            &Intent {
                occurrence: OccurrenceId::from_bytes([id; 16]),
                kind: EffectKind::CustodyMove,
                world: World::Sim,
                cell: "cell-1",
                payload: &payload,
                parents: &[],
                valid,
                expected: None,
            },
            time,
        )
        .unwrap()
    };
    let r1 = admit(&mut writer, 1, at);
    let run_id = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "calibration-local".into());
    let mut lines = Vec::new();
    let mut outputs = BTreeMap::new();
    let mut invoke = |step: &str, args: &[&str], expected: i32| {
        let started = Instant::now();
        let out = Command::new(env!("CARGO_BIN_EXE_fwaste"))
            .current_dir(&dir.0)
            .args(args)
            .output()
            .unwrap();
        let (status, _, reply, line) =
            cli_step::checked_quiet("GATE-DATA-02", "BD-018", step, args, &run_id, started, &out);
        lines.push(line);
        assert!(out.stderr.is_empty(), "{step}: {:?}", out.stderr);
        assert!(
            outputs
                .insert(step.to_owned(), String::from_utf8(out.stdout).unwrap())
                .is_none()
        );
        assert_eq!(status, expected, "{step}: {reply}");
        reply
    };
    let early = ["replay", run, "--as-known-at", EARLY, "--calibrate", file];
    let late = ["replay", run, "--as-known-at", LATE, "--calibrate", file];
    let save = |value: &Value| fs::write(&request, to_canonical_bytes(value).unwrap()).unwrap();
    let data: Value = serde_json::from_str(MONTHLY).unwrap();
    let mut original = data.clone();
    original["observations"].as_array_mut().unwrap().truncate(3);
    save(&original);
    let before = invoke("calibration-original", &early, 0);
    let historical = &before["result"];
    assert_eq!(historical["entries"], 1);
    assert_eq!(historical["observation_source"], "caller_supplied");
    assert_eq!(historical["admission_verified"], false);
    let first = &historical["calibration"];
    assert_eq!(first["source"], "example.ticket_release");
    assert_eq!(first["entity"], "example.site");
    assert_eq!(first["measurand"], "tonnage.msw.monthly");
    assert_eq!(first["knowledge"]["estimation"], "estimated");
    assert_eq!(first["evidence"]["class"], "derived");
    for field in ["total", "exact_mean", "mean_lo", "mean_hi"] {
        assert_eq!(first[field]["unit"], first["basis"]["unit"]);
        assert_eq!(first[field]["basis"], first["basis"]["quantity"]);
    }
    for field in ["basis", "evidence", "knowledge"] {
        let mut damaged = historical.clone();
        damaged["calibration"][field] = Value::Null;
        assert!(!fwaste_wire::claimcheck::check_result(&damaged).is_empty());
    }
    assert_eq!(first["ledger_head"], r1.root.0.to_string());
    assert_eq!(first["ledger_head"], historical["head"]);
    assert_eq!(first["cut"], EARLY);
    assert_eq!(first["sample_count"], 3);
    assert_eq!(first["total"]["amount"], "3300");
    assert_eq!(first["exact_mean"]["amount"], "1100");
    assert_eq!(first["exact_mean"]["basis"], "as_received");

    // Publication precedes EARLY, but the operator obtained the correction in May.
    let r2 = admit(
        &mut writer,
        2,
        TxTime::parse("2027-05-01T00:00:00Z").unwrap(),
    );
    let committed = fwaste_ledger::journal::records(&path).unwrap();
    fs::write(&request, MONTHLY).unwrap();
    let rerun = invoke("calibration-earlier-after-revision", &early, 0);
    assert_eq!(historical, &rerun["result"]);
    let later = invoke("calibration-later", &late, 0);
    let revised = &later["result"]["calibration"];
    assert_eq!(later["result"]["entries"], 2);
    assert_eq!(revised["ledger_head"], r2.root.0.to_string());
    assert_eq!(revised["ledger_head"], later["result"]["head"]);
    assert_eq!(revised["cut"], LATE);
    assert_ne!(revised["snapshot_digest"], first["snapshot_digest"]);
    assert_eq!(revised["sample_count"], 3);
    assert_eq!(revised["total"]["amount"], "4300");
    assert_eq!(revised["exact_mean"], Value::Null);
    assert_eq!(revised["mean_lo"]["amount"], "1433.333333333333");
    assert_eq!(revised["mean_hi"]["amount"], "1433.333333333334");
    let until = |t| ["replay", run, "--as-known-at", t, "--calibrate", file];
    let waiting = invoke(
        "calibration-before-retrieval",
        &until("2027-05-20T00:00:59Z"),
        0,
    );
    assert_eq!(waiting["result"]["calibration"]["total"]["amount"], "3300");
    let ready = invoke(
        "calibration-at-retrieval",
        &until("2027-05-20T00:01:00Z"),
        0,
    );
    assert_eq!(ready["result"]["calibration"]["total"]["amount"], "4300");

    for (step, field, value, expected) in [
        (
            "calibration-window",
            "/validation_window/start",
            json!("2027-03-01"),
            "FWASTE-REF-207",
        ),
        (
            "calibration-straddle",
            "/observations/2/valid_end",
            json!("2027-04-15"),
            "FWASTE-REF-207",
        ),
        (
            "calibration-backdate",
            "/observations/4/known_from",
            json!("2027-04-11T00:00:00Z"),
            "FWASTE-REF-208",
        ),
        (
            "calibration-basis",
            "/observations/1/basis",
            json!("dry"),
            "FWASTE-REF-100",
        ),
    ] {
        let mut bad = data.clone();
        *bad.pointer_mut(field).unwrap() = value;
        save(&bad);
        let refusal = invoke(step, &late, 3);
        assert_eq!(refusal["refusals"][0]["code"], expected);
        assert!(refusal["result"].is_null());
    }
    invoke(
        "calibration-no-cut",
        &["replay", run, "--calibrate", file],
        2,
    );
    let mut wrong = data.clone();
    wrong["observations"][1]["value"] = json!(1100);
    save(&wrong);
    let number = invoke("calibration-numeric", &early, 2);
    assert_eq!(
        number["next_actions"][0]["why"],
        "Write each calibration value as a decimal string."
    );
    let duplicate = MONTHLY.replacen('{', &format!("{{\"series\":{},", data["series"]), 1);
    fs::write(&request, duplicate).unwrap();
    let repeated = invoke("calibration-duplicate", &early, 2);
    assert_eq!(
        repeated["next_actions"][0]["why"],
        "Use each JSON key once in the calibration request."
    );
    write_mandate(
        &dir.0.join("reader.json"),
        "reader",
        &["replay"],
        4_102_444_800,
    );
    let mut limited = vec!["--principal", "reader", "--mandate", "reader.json"];
    limited.extend(early);
    let denied = invoke("calibration-mandate", &limited, 7);
    assert_eq!(denied["refusals"][0]["code"], "FWASTE-REF-301");
    let plain = invoke("calibration-plain-replay", &limited[..8], 0);
    assert!(plain["result"].get("calibration").is_none());
    assert_eq!(plain["result"]["head"], historical["head"]);
    fs::write(&request, MONTHLY).unwrap();
    assert_eq!(
        invoke("calibration-recovered", &early, 0)["result"],
        *historical
    );
    assert_eq!(fs::read_to_string(&request).unwrap(), MONTHLY);
    assert_eq!(fwaste_ledger::journal::records(&path).unwrap(), committed);
    let log = lines.join("\n");
    assert_eq!(check_steps(&log, &run_id).unwrap(), 15);
    let proposal = Command::new("timeout")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args([
            "-k",
            "10",
            "30",
            "python3",
            "-I",
            "-B",
            "tests/e2e/gate-data-02/check.py",
            "--registration",
        ])
        .output()
        .unwrap();
    assert!(proposal.status.success(), "{:?}", proposal.stderr);
    let spec: Value = serde_json::from_slice(&proposal.stdout).unwrap();
    let mut steps = expectations(&spec["steps"]).unwrap();
    let strings = |key: &str| serde_json::from_value::<Vec<String>>(spec[key].clone()).unwrap();
    scenarios::check_selection(
        "e2e:bd-018",
        "GATE-DATA-02",
        "M0",
        &strings("argv"),
        &strings("inputs"),
        &steps,
    )
    .unwrap();
    assert_eq!(steps.len(), 21);
    let mut visit = Visit {
        gate: "GATE-DATA-02",
        run: run_id,
        lines,
        outputs,
        // The first six original responses come from the ledger tests.
        steps: steps.split_off(6),
    };
    assert_eq!(visit.replay(), Ok(15));
    // These substitutions also change the corresponding response digest.
    for (step, field, changed) in [
        (
            "original",
            "response/result/calibration/snapshot_digest",
            revised["snapshot_digest"].clone(),
        ),
        (
            "earlier-after-revision",
            "response/result/head",
            revised["ledger_head"].clone(),
        ),
        (
            "earlier-after-revision",
            "response/result/records/0/tx_time",
            json!(EARLY),
        ),
        (
            "later",
            "response/result/calibration/total/amount",
            json!("3300"),
        ),
        (
            "later",
            "response/result/calibration/mean_hi/amount",
            revised["mean_lo"]["amount"].clone(),
        ),
        (
            "before-retrieval",
            "response/result/calibration/cut",
            json!(EARLY),
        ),
        (
            "at-retrieval",
            "response/result/calibration/total/unit",
            json!("st"),
        ),
        (
            "at-retrieval",
            "response/result/admission_verified",
            json!(true),
        ),
        (
            "original",
            "response/result/calibration/basis/unit",
            json!("st"),
        ),
        (
            "later",
            "response/result/calibration/basis/quantity",
            json!("dry"),
        ),
        (
            "original",
            "response/result/calibration/evidence/class",
            json!("measured"),
        ),
        (
            "later",
            "response/result/calibration/knowledge/estimation",
            json!("known"),
        ),
        (
            "original",
            "response/result/calibration/entity",
            json!("other.site"),
        ),
        ("basis", "/refusal_codes/0", json!("FWASTE-REF-208")),
        (
            "numeric",
            "response/next_actions/0/why",
            json!("Try again."),
        ),
        ("mandate", "response/principal", json!("writer")),
        ("plain-replay", "response/mandate", json!("mandate.writer")),
        (
            "recovered",
            "response/result/observation_source",
            json!("ledger"),
        ),
    ] {
        visit.alter(&format!("calibration-{step}"), field, changed);
    }
    assert_eq!(visit.replay(), Ok(15));
    if std::env::var_os("FWASTE_E2E_RUN_ID").is_some() {
        visit.relay("BD018-OUTPUT");
    } else {
        println!("\n{log}");
    }
}
