//! Controlled transaction times enter through the production dispatcher and
//! writer APIs. The installed CLI then reads each persisted history by date.
use fwaste_cli::{claim_cmd, run::run};
use fwaste_core::time::TxTime;
use fwaste_ledger::{
    OccurrenceId, Writer,
    forecast_registry::{ForecastRecord, ResolutionRecord, known_at, register, resolve},
    journal,
};
use fwaste_wire::{canonical::to_canonical_bytes, envelope::World};
use serde_json::{Value, json};
use std::{fs, path::Path};

const DAY: i64 = 86_400;
const MARCH: i64 = 1_803_859_200; // 2027-03-01 UTC, paired backtests
const RELEASE: i64 = 4_044_470_400; // 2098-03-01 UTC, end of the prospective interval

fn time(s: i64) -> TxTime {
    TxTime::from_unix_seconds(s)
}

fn score(root: &Path, key: &str, vintage: &str, amount: &str, admitted: i64) {
    let grant = root.join("forecast grant.json");
    let ledger = root.join("ledger");
    let resolution = root.join(format!("{vintage}.json"));
    let data = json!({
        "forecast": key, "vintage": {"kind":vintage},
        "outcome": {"kind":"value","value":amount},
        "published": admitted-2*DAY, "retrieved": admitted-DAY,
    });
    fs::write(&resolution, to_canonical_bytes(&data).unwrap()).unwrap();
    let args = [
        "--principal",
        "forecast",
        "--mandate",
        grant.to_str().unwrap(),
        "--plan",
        "forecast",
        "score",
        "--run",
        ledger.to_str().unwrap(),
        "--resolution",
        resolution.to_str().unwrap(),
    ]
    .map(str::to_owned);
    let plan = run(&args, time(admitted));
    assert!(plan.ok && plan.receipts.is_empty(), "{plan:?}");
    let cmd = &plan.next_actions[0].argv;
    assert_eq!(cmd[0], "fwaste");
    let committed = run(&cmd[1..], time(admitted));
    assert!(
        committed.ok && committed.receipts.len() == 1,
        "{committed:?}"
    );
    let lease = fs::read(ledger.join(journal::LEASE)).unwrap();
    let retry = run(&cmd[1..], time(admitted + 1));
    assert_eq!(committed.receipts, retry.receipts);
    assert_eq!(committed.result, retry.result);
    assert_eq!(fs::read(ledger.join(journal::LEASE)).unwrap(), lease);
}

fn corrected_forecast(root: &Path, case: &Value) {
    let ledger = root.join("ledger");
    let first = known_at(&ledger, time(RELEASE)).unwrap();
    assert_eq!(first.len(), 1);
    let key = first[0].forecast.to_string();
    let mut claim = case["claim"].clone();
    claim["forecast"] = json!(key);
    let store = root.join("claims.json");
    let recorded = |id: &str| {
        // The store preserves the original Known statement. Its current
        // standing requires a separate review at a specified ledger cut.
        assert!(matches!(
            claim_cmd::show(&store, id, true, false),
            Err(claim_cmd::ClaimCmdError::MissingInput(why))
                if why.contains("--run") && why.contains("--monitor") && why.contains("--as-of")
        ));
        let view = claim_cmd::show(&store, id, false, false).unwrap();
        assert_eq!(view["forecast"], key);
        assert_eq!(view["knowledge"]["estimation"], "known");
        assert_eq!(
            view["monitor_review"],
            json!({"reading":"as_recorded","state":"unchecked"})
        );
        view
    };
    fs::write(
        &store,
        to_canonical_bytes(&json!({"claims":[claim]})).unwrap(),
    )
    .unwrap();
    let before = recorded("claim.month");
    assert_eq!(claim["basis"], json!({"mass":"as_received"}));
    assert_eq!(
        before["basis"],
        json!({
            "mass":claim["basis"]["mass"], "volume":null, "energy":null,
            "price":null, "acct":null, "year":null
        })
    );
    assert_eq!(before["value"], claim["value"]);
    assert_eq!(before["evidence"], claim["evidence"]);
    let admitted = RELEASE + 3 * DAY;
    score(root, &key, "first_release", "9007199254740993.00", admitted);
    let earlier = known_at(&ledger, time(admitted)).unwrap();
    assert_eq!(earlier[0].resolutions.len(), 1);
    score(
        root,
        &key,
        "final",
        "9007199254740993.05",
        admitted + 2 * DAY,
    );
    let mut replacement = claim.clone();
    replacement["id"] = json!("claim.revised");
    replacement["supersedes"] = claim["id"].clone();
    replacement["as_of"] = json!("2098-03-06T00:00:00Z");
    replacement["value"]["value"]["amount"] = json!("9007199254740993.05");
    replacement["lineage"][0]["event"] = json!("obs.revised");
    fs::write(
        &store,
        to_canonical_bytes(&json!({"claims":[claim,replacement]})).unwrap(),
    )
    .unwrap();
    assert_eq!(recorded("claim.month"), before);
    let after = recorded("claim.revised");
    assert_eq!(after["supersedes"], before["id"]);
    assert_eq!(after["basis"], before["basis"]);
    assert_eq!(after["evidence"], before["evidence"]);
    assert_eq!(after["value"], replacement["value"]);
    assert_ne!(before["lineage"], after["lineage"]);
    assert_eq!(known_at(&ledger, time(admitted - 1)).unwrap(), first);
    assert_eq!(known_at(&ledger, time(admitted)).unwrap(), earlier);
    let rows = journal::records(&ledger).unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[1].0.parents, [first[0].forecast]);
    assert_eq!(rows[2].0.parents, [first[0].forecast]);
    journal::replay(&ledger, true).unwrap().check().unwrap();
}

fn paired(root: &Path, case: &Value, name: &str) {
    let path = root.join(name);
    let mut order = vec![110_u8, 100];
    if name.starts_with("both") {
        order.push(130);
    }
    if name.ends_with("-rev") {
        order.reverse();
    }
    let (mut writer, _) = Writer::open(&path, "pairs", time(MARCH), 8 * DAY).unwrap();
    let record = |median: u8| -> ForecastRecord {
        let mut v = case["record"].clone();
        v["purpose"] = json!("backtest");
        v["horizon_start"] = json!("2027-02-01");
        v["horizon_end"] = json!("2027-03-01");
        v["publication_by"] = json!("2027-03-15");
        v["dist"]["points"][0]["value"] = json!(median.to_string());
        if median != 110 {
            v["model"] = json!("ref");
            v["baseline"] = json!("naive");
        }
        serde_json::from_value(v).unwrap()
    };
    let registrations: Vec<_> = order
        .iter()
        .map(|&n| {
            let id = OccurrenceId::from_bytes([n; 16]);
            register(&mut writer, id, World::Sim, &record(n), time(MARCH)).unwrap()
        })
        .collect();
    for (&median, reg) in order.iter().zip(registrations) {
        let observed = if median == 100 && name.starts_with("different") {
            "101"
        } else {
            "100"
        };
        let res:ResolutionRecord = serde_json::from_value(json!({
            "forecast": reg.forecast.to_string(),"vintage":{"kind":"first_release"},
            "outcome":{"kind":"value","value":observed},"published": MARCH+DAY,"retrieved":MARCH+2*DAY,
        })).unwrap();
        resolve(
            &mut writer,
            // Registrations use 100, 110 and 130. A resolution of 100
            // must leave 130 available for the late rival.
            OccurrenceId::from_bytes([median + 64; 16]),
            World::Sim,
            &res,
            time(MARCH + 3 * DAY),
        )
        .unwrap();
    }
    if name == "same" {
        // A late, unresolved rival also destroys uniqueness. Its absence
        // from the earlier cut must survive a subsequent full replay.
        register(
            &mut writer,
            OccurrenceId::from_bytes([130; 16]),
            World::Sim,
            &record(130),
            time(MARCH + 4 * DAY),
        )
        .unwrap();
    }
    journal::replay(&path, true).unwrap().check().unwrap();
}

pub(super) fn histories(root: &Path, case: &Value, registry: bool) {
    if !registry {
        corrected_forecast(root, case);
    }
    for name in [
        "same",
        "same-rev",
        "both",
        "both-rev",
        "different",
        "different-rev",
    ] {
        paired(root, case, name);
    }
}
