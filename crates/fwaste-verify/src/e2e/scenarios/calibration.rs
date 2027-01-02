//! M0 calibration replay. Derive the visible cells, journal roots and
//! outward bounds from the public inputs without calling the ledger.
use crate::digest;
use fwaste_core::{RefCode, time::TxTime};
use fwaste_wire::{
    canonical::{from_strict_json, to_canonical_bytes},
    envelope::{Determinism, Envelope, World},
    noclaim::NoClaimFlags,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

type Checked<T> = Result<T, &'static str>;
const INPUT: &[u8] = include_bytes!("../../../../../tests/e2e/gate-data-02/monthly.json");
const EARLY: &str = "2027-04-15T00:00:00Z";
const LATE: &str = "2027-06-15T00:00:00Z";
const BEFORE: &str = "2027-05-20T00:00:59Z";
const AVAILABLE: &str = "2027-05-20T00:01:00Z";
const FIXTURE: &str = "gate-data-02-m0-fixture";

fn entry(name: &str, command: &str, verb: Option<&str>, code: Option<RefCode>) -> Value {
    let mut row = json!({"bead":"BD-018", "step":name, "command":command, "verb":verb,
        "exit_code":0,"refusal_codes":[],"next_actions":[]});
    if let Some(c) = code {
        row["exit_code"] = json!(c.def().exit);
        row["refusal_codes"] = json!([c.code()]);
        row["next_actions"] = json!([c.next()]);
    }
    row
}

pub(super) fn steps() -> Vec<Value> {
    use RefCode::{Ref100, Ref206, Ref207, Ref208, Ref301, Ref530};
    let mut rows = Vec::new();
    for (name, operation, reason) in [
        (
            "fault-torn-tail-and-tamper-ref-530",
            "RevisionStore::open (torn tail recovery + tampered commit REF-530)",
            Ref530,
        ),
        (
            "ref-207-overlap-window",
            "calibrate_as_known_at (overlapping windows)",
            Ref207,
        ),
        (
            "ref-207-val-obs-inside-cal-window",
            "calibrate_observations (validation observation inside calibration window)",
            Ref207,
        ),
        (
            "ref-208-backdated-calibration",
            "calibrate_observations (planted known_from > cut)",
            Ref208,
        ),
        (
            "ref-206-boundary-propagation",
            "register_prospective_at_cut (after horizon_start)",
            Ref206,
        ),
    ] {
        let verb = if reason == Ref206 {
            "forecast.register"
        } else {
            "replay"
        };
        rows.push(entry(
            name,
            &format!("bitemporal::{operation}"),
            Some(verb),
            Some(reason),
        ));
    }
    rows.push(entry(FIXTURE,"bitemporal::calibrate_as_known_at (cut1 unchanged after May revision; cut2 reflects revision)",None,None));
    for (step, cut, code) in [
        ("original", EARLY, None),
        ("earlier-after-revision", EARLY, None),
        ("later", LATE, None),
        ("before-retrieval", BEFORE, None),
        ("at-retrieval", AVAILABLE, None),
        ("window", LATE, Some(Ref207)),
        ("straddle", LATE, Some(Ref207)),
        ("backdate", LATE, Some(Ref208)),
        ("basis", LATE, Some(Ref100)),
        ("no-cut", "", None),
        ("numeric", EARLY, None),
        ("duplicate", EARLY, None),
        ("mandate", EARLY, Some(Ref301)),
        ("plain-replay", EARLY, None),
        ("recovered", EARLY, None),
    ] {
        let mut cmd = "fwaste".to_owned();
        if matches!(step, "mandate" | "plain-replay") {
            cmd.push_str(" --principal reader --mandate reader.json");
        }
        cmd.push_str(" replay 'ticket ledger'");
        if !cut.is_empty() {
            cmd.push_str(&format!(" --as-known-at {cut}"));
        }
        if step != "plain-replay" {
            cmd.push_str(" --calibrate 'monthly observations.json'");
        }
        let mut row = entry(&format!("calibration-{step}"), &cmd, Some("replay"), code);
        let repair = match step {
            "numeric" => Some("Write each calibration value as a decimal string."),
            "duplicate" => Some("Use each JSON key once in the calibration request."),
            "no-cut" => Some("--calibrate requires an explicit --as-known-at <t>"),
            _ => None,
        };
        if let Some(why) = repair {
            row["exit_code"] = json!(2);
            row["usage_error"] = json!(true);
            row["next_actions"] = json!([{"argv":[],"kind":"human","why":why}]);
        }
        rows.push(row);
    }
    rows
}

fn second(stamp: &str) -> Checked<i64> {
    TxTime::parse(stamp)
        .map(|t| t.unix_seconds())
        .map_err(|_| "invalid fixture time")
}

fn bytes(value: &Value) -> Checked<Vec<u8>> {
    to_canonical_bytes(value).map_err(|_| "noncanonical fixture value")
}

// The two tickets use one writer. A later correction is a new observation,
// never a retroactive journal write.
fn tickets(cut: &str) -> Checked<(Value, String)> {
    let mut root = digest("state-root", b"genesis");
    let mut records = Vec::new();
    for (seq, at) in ["2027-04-06T00:00:00Z", "2027-05-01T00:00:00Z"]
        .into_iter()
        .enumerate()
    {
        if at > cut {
            break;
        }
        let id = seq + 1;
        let payload = bytes(&json!({"ticket":id}))?;
        let mut row = json!({"seq":seq,"kind":"custody_move","occurrence":format!("{id:02x}").repeat(16),
            "world":"sim","cell":"cell-1","valid_start":"2027-01-01","valid_end":"2027-02-01",
            "tx_time":at});
        let mut body = row.clone();
        body["tx_time"] = json!(second(at)?);
        body["parents"] = json!([]);
        body["fence"] = json!(1);
        body["prior"] = json!(root);
        body["payload"] = json!({"digest":digest("effect-payload",&payload),"kind":"effect-payload","len":payload.len()});
        root = digest("state-root", &bytes(&body)?);
        row["root"] = json!(root);
        records.push(row);
    }
    let report = json!({"kind":"report","run":"ticket ledger","as_known_at":cut,"entries":records.len(),"head":root,"records":records});
    Ok((report, root))
}

fn amount(amount: String, quantum: &str) -> Value {
    json!({"amount":amount,"quantum":quantum,"unit":"t","basis":"as_received"})
}

fn calibration(
    input: &Value,
    cut: &str,
    root: &str,
    count: &Value,
    forecasts: Value,
) -> Checked<Value> {
    let mut visible = BTreeMap::new();
    for r in input["observations"]
        .as_array()
        .ok_or("missing observations")?
    {
        if r["admitted"] == true && r["known_from"].as_str().ok_or("missing knowledge date")? <= cut
        {
            let date = r["valid_from"].as_str().ok_or("missing physical date")?;
            visible.insert(date, r);
        }
    }
    let cells: Vec<_> = visible.into_values().collect();
    let snapshot = json!({"cut":second(cut)?,"ledger_head":root,"ledger_entries":count,
        "forecast_summaries":forecasts,"observations":cells});
    let pin = digest("bitemporal_snapshot", &bytes(&snapshot)?);
    let mut total = 0u128;
    let mut n = 0u128;
    for cell in cells {
        if cell["valid_from"].as_str().ok_or("missing start")? >= "2027-04-01" {
            continue;
        }
        let value = cell["value"]
            .as_str()
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or("invalid fixture mass")?;
        total += u128::from(value);
        n += 1;
    }
    if n != 3 {
        return Err("expected three admitted months");
    }
    let (lo, hi, exact) = if total.is_multiple_of(n) {
        let v = amount((total / n).to_string(), "1");
        (v.clone(), v.clone(), v)
    } else {
        const Q: u128 = 1_000_000_000_000;
        let at = |i: u128| amount(format!("{}.{:012}", i / Q, i % Q), "0.000000000001");
        (at(total * Q / n), at((total * Q).div_ceil(n)), Value::Null)
    };
    Ok(
        json!({"cut":cut,"ledger_head":root,"snapshot_digest":pin,"series":input["series"],
        "calibration_window":input["calibration_window"],"validation_window":input["validation_window"],
        "sample_count":3,"total":amount(total.to_string(),"1"),"mean_lo":lo,"mean_hi":hi,"exact_mean":exact}),
    )
}

// The persistence exercise holds one earlier prospective forecast instead
// of two tickets. Its April snapshot fixes the witness and three vintages.
fn stored() -> Checked<Value> {
    let prior = digest("state-root", b"genesis");
    let forecast = json!({
        "estimand":"tonnage.msw.monthly","subject":"site:tx-001","horizon_start":"2027-05-01",
        "horizon_end":"2027-06-01","cut":prior,
        "dist":{"kind":"quantiles","points":[{"level":"0.1","value":"1050"},
            {"level":"0.5","value":"1100"},{"level":"0.9","value":"1150"}]},
        "rule":{"kind":"crps"},"resolution_source":"scale-tickets","publication_by":"2027-07-01",
        "target_vintage":{"kind":"first_release"},"model":"m0-bitemporal-model",
        "baseline":"seasonal-naive","purpose":"prospective"
    });
    let payload = bytes(&forecast)?;
    let id = digest("effect-payload", &payload);
    let tx = second("2027-01-05T00:01:00Z")?;
    let occ = "0b".repeat(16);
    let body = json!({"seq":0,"kind":"forecast_registration","occurrence":occ,"world":"sim",
        "cell":"forecast-registry","parents":[],"valid_start":forecast["horizon_start"],
        "valid_end":forecast["horizon_end"],"tx_time":tx,"fence":1,"prior":prior,
        "payload":{"digest":id,"kind":"effect-payload","len":payload.len()}});
    let root = digest("state-root", &bytes(&body)?);
    let witness = json!([{"forecast":format!("{occ}:{id}"),"witness_seq":0,"witness_root":root,
        "witness_tx_time":tx,"resolutions":[]}]);
    let mut input: Value = from_strict_json(INPUT).map_err(|_| "invalid monthly observations")?;
    let series =
        json!({"source":"epa.ghgrp","entity":"site:tx-001","measurand":"tonnage.msw.monthly"});
    input["series"] = series.clone();
    let obs = input["observations"]
        .as_array_mut()
        .ok_or("missing months")?;
    obs.truncate(3);
    let stamps = [
        "2027-04-04T23:59:00Z",
        "2027-04-05T00:00:00Z",
        "2027-04-05T00:01:00Z",
        "2027-04-05T00:02:00Z",
    ];
    for (i, row) in obs.iter_mut().enumerate() {
        row["series"] = series.clone();
        row["published_at"] = json!(stamps[i]);
        row["known_from"] = json!(stamps[i + 1]);
        let tag = (17 * (i + 1)) ^ 1;
        row["snapshot_digest"] = json!(format!("sha256:{tag:02x}{:062}", 0));
    }
    calibration(&input, EARLY, &root, &json!(1), witness)
}

pub(in crate::e2e) fn fixture(name: &str, raw: &[u8]) -> Checked<()> {
    if name != FIXTURE || raw != bytes(&stored()?)? {
        return Err("wrong durable calibration, forecast witness or snapshot");
    }
    Ok(())
}

fn report(name: &str) -> Checked<Value> {
    let cut = match name {
        "calibration-original"
        | "calibration-earlier-after-revision"
        | "calibration-plain-replay"
        | "calibration-recovered" => EARLY,
        "calibration-later" => LATE,
        "calibration-before-retrieval" => BEFORE,
        "calibration-at-retrieval" => AVAILABLE,
        _ => return Err("unexpected successful calibration"),
    };
    let (mut result, root) = tickets(cut)?;
    if name != "calibration-plain-replay" {
        let input = from_strict_json(INPUT).map_err(|_| "invalid monthly observations")?;
        let mut answer = calibration(&input, cut, &root, &result["entries"], json!([]))?;
        // The raw ledger control retains its SeriesKey. The CLI presents
        // one derived claim for the amounts from the visible input cells.
        let claim = answer.as_object_mut().ok_or("missing aggregate")?;
        let series = claim.remove("series").ok_or("missing series")?;
        for key in ["source", "entity", "measurand"] {
            claim.insert(key.to_owned(), series[key].clone());
        }
        answer["basis"] = json!({"unit":"t","quantity":"as_received"});
        answer["evidence"] =
            json!({"class":"derived","derivation":"calibration.visible_total_and_mean"});
        answer["knowledge"] = json!({
            "availability":{"state":"observed"}, "freshness":{"state":"current"},
            "consistency":{"state":"consistent"}, "visibility":{"state":"visible"},
            "estimation":"estimated"
        });
        result["calibration"] = answer;
        result["observation_source"] = json!("caller_supplied");
        result["admission_verified"] = json!(false);
    }
    Ok(result)
}

pub(in crate::e2e) fn response(name: &str, env: Envelope) -> Checked<()> {
    let limited = matches!(name, "calibration-mandate" | "calibration-plain-replay");
    // Ledger controls have a fixed event clock. CLI invocations report the
    // actual read time, separately from the historical cut checked below.
    let at = match name {
        "fault-torn-tail-and-tamper-ref-530" => "2027-04-05T00:00:00Z",
        "ref-206-boundary-propagation" => "2027-02-15T00:00:00Z",
        _ if name.starts_with("ref-") => "2027-06-01T00:00:00Z",
        _ => env.as_of.as_str(),
    };
    if env.world != World::Sim
        || env.determinism != Determinism::Bitwise
        || env.no_claim != NoClaimFlags::NONE
        || env.as_of != at
        || env.principal.as_deref() != limited.then_some("reader")
        || env.mandate.as_deref() != limited.then_some("mandate.reader")
        || !env.receipts.is_empty()
        || env.plan_digest.is_some()
    {
        return Err("wrong calibration reader, authority or effects");
    }
    if env.ok {
        if env.result.as_ref() != Some(&report(name)?) {
            return Err("calibration differs from the selected journal and observation history");
        }
    } else if env.result.is_some() {
        return Err("a refused read disclosed a calibration");
    }
    Ok(())
}
