//! The two forecast exercises use real CLI replies and persisted ledgers.
//! Recompute the journal link and losses here without the ledger or CLI.
use crate::digest;
use fwaste_core::time::TxTime;
use fwaste_wire::{
    canonical::{from_strict_json, to_canonical_bytes},
    envelope::{Determinism, Envelope, World},
};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

mod pairs;

const DATA: &[u8] = include_bytes!("../../../../../tests/e2e/bd-202/case.json");
const REGISTER: &str = "forecast.register";
const STATUS: &str = "effect.status";
const OCC: &str = "42000000000000000000000000000001";
const WHO: &str = "fwaste --principal forecast --mandate 'forecast grant.json'";
const OBSERVER: &str = "cargo test -j 1 --locked -p fwaste-cli --test recover_forecast -- --exact lost_reply_and_earlier_forecast --nocapture --test-threads 1";
const BEFORE: &str = "1999-01-01T00:00:00Z";
const CUT: &str = "2027-03-04T00:00:00Z";
const LATER: &str = "2027-03-06T00:00:00Z";
const WINDOWS: [(&str, &str, usize); 4] = [
    ("pending", "2098-03-03T23:59:59Z", 0),
    ("released", "2098-03-04T00:00:00Z", 1),
    ("corrected", "2098-03-06T00:00:00Z", 2),
    ("earlier", "2098-03-04T00:00:00Z", 1),
];
const READS: [(&str, &str, &str); 8] = [
    ("same", "same", CUT),
    ("same-added", "same", LATER),
    ("same-again", "same", CUT),
    ("same-rev", "same-rev", CUT),
    ("both", "both", CUT),
    ("both-rev", "both-rev", CUT),
    ("different", "different", CUT),
    ("different-rev", "different-rev", CUT),
];

type Checked<T> = Result<T, &'static str>;

fn data() -> Checked<Value> {
    from_strict_json(DATA).map_err(|_| "invalid forecast exercise input")
}

fn bytes(v: &Value) -> Checked<Vec<u8>> {
    to_canonical_bytes(v).map_err(|_| "invalid forecast bytes")
}

fn hash(v: &Value) -> Checked<String> {
    Ok(format!("sha256:{:x}", Sha256::digest(bytes(v)?)))
}

fn terms(altered: bool) -> Checked<(Value, String, String)> {
    let inputs = data()?;
    let mut rec = inputs["record"].clone();
    if altered {
        rec["dist"]["points"][0]["value"] = json!("9007199254740993.02");
    }
    let proposal =
        hash(&json!({"verb":REGISTER,"run":"ledger","world":"sim","occurrence":OCC,"record":rec}))?;
    let plan =
        hash(&json!({"proposal":proposal,"principal":"forecast","mandate":inputs["grant"]}))?;
    let key = format!("{OCC}:{}", digest("effect-payload", &bytes(&rec)?));
    Ok((rec, plan, key))
}

fn step(name: &str, verb: &str, command: &str, actions: Value) -> Value {
    json!({"step":name,"verb":verb,"command":command,"exit_code":0,"refusal_codes":[],"next_actions":actions})
}

fn denied(mut row: Value, exit: u8, code: &str) -> Value {
    row["exit_code"] = json!(exit);
    row["refusal_codes"] = json!([code]);
    row
}

fn proposal(name: &str, path: &str, pin: &str) -> (Value, String) {
    let args = format!("forecast register --run ledger --record {path} --occurrence {OCC}");
    let next = json!([{"kind":"cmd","argv":["fwaste","--principal","forecast","--mandate","forecast grant.json","--commit",pin,
        "forecast","register","--run","ledger","--record",path,"--occurrence",OCC],
        "why":"Commit the reviewed forecast plan after checking the authority and inputs."}]);
    (
        step(name, REGISTER, &format!("{WHO} --plan {args}"), next),
        format!("{WHO} --commit {pin} {args}"),
    )
}

pub(super) fn steps(task: &str) -> Checked<Vec<Value>> {
    let (_, pin, key) = terms(false)?;
    let (offer, commit) = proposal("offer", "offer.json", &pin);
    let show = json!([{"kind":"cmd","argv":["fwaste","--principal","forecast","--mandate","forecast grant.json",
            "forecast","show","ledger","--forecast",key],"why":"Inspect the committed forecast registration and its witness."}]);
    let mut rows = Vec::new();
    if task == "BD-016" {
        rows.push(denied(step("late",REGISTER,
            &format!("{WHO} --plan forecast register --run ledger --record late.json --occurrence {OCC}"),
            json!([{"kind":"human","argv":[],"why":"re-register with a future horizon"}])),3,"FWASTE-REF-206"));
        rows.push(offer);
        rows.push(step("registration", REGISTER, &commit, show));
    } else {
        let observer = |name: &str| {
            let mut row = step(name, "", OBSERVER, json!([]));
            row["verb"] = Value::Null;
            row
        };
        rows.push(offer);
        rows.push(observer("disconnect"));
        rows.push(step("retry-a", REGISTER, &commit, show.clone()));
        rows.push(step("retry-b", REGISTER, &commit, show));
        rows.push(observer("history"));
        let status = format!("{WHO} effect status {key} --run ledger");
        rows.push(step("status", STATUS, &status, json!([])));
        let (_, changed, other) = terms(true)?;
        let (preview, reuse) = proposal("revised", "revised.json", &changed);
        rows.push(preview);
        let conflict =
            json!([{"kind":"human","argv":[],"why":"reconcile intent, or mint a new occurrence"}]);
        rows.push(denied(
            step("changed", REGISTER, &reuse, conflict.clone()),
            6,
            "FWASTE-REF-532",
        ));
        rows.push(denied(
            step(
                "wrong-key",
                STATUS,
                &format!("{WHO} effect status {other} --run ledger"),
                conflict,
            ),
            6,
            "FWASTE-REF-532",
        ));
        let unseen = format!("{}:sha256:{}", "0".repeat(32), "0".repeat(64));
        for (name, request) in [("expired", key), ("unseen", unseen)] {
            let denial = json!([{"kind":"cmd","argv":["fwaste","mandate","show"],"why":"`fwaste mandate show`"}]);
            rows.push(denied(step(name,STATUS,&format!("fwaste --principal forecast --mandate expired.json --as-of {BEFORE} effect status {request} --run ledger"),denial),7,"FWASTE-REF-301"));
        }
        rows.push(step("recovered", STATUS, &status, json!([])));
        for (name, cut, _) in WINDOWS {
            rows.push(step(
                name,
                "forecast.show",
                &format!("fwaste forecast show ledger --as-known-at {cut}"),
                json!([]),
            ));
        }
    }
    for (tag, run, cut) in READS {
        let next = json!([{"kind":"cmd","argv":["fwaste","forecast","show",run,"--as-known-at",cut],
            "why":"List the forecasts, resolutions and scores visible at this cut."}]);
        rows.push(step(
            &format!("{tag}-monitor"),
            "forecast.monitor",
            &format!("fwaste forecast monitor {run} --monitor alarm.json --as-known-at {cut}"),
            next.clone(),
        ));
        rows.push(step(&format!("{tag}-table"),"forecast.leaderboard",&format!("fwaste forecast leaderboard --run {run} --model model --vintage first_release --as-known-at {cut}"),next));
    }
    for row in &mut rows {
        row["bead"] = json!(task);
    }
    Ok(rows)
}

#[derive(Default)]
pub(in crate::e2e) struct Review {
    // The only variable part of the first admission is the CLI process's
    // whole-second clock. Its value fixes the journal root and witness.
    admission: Option<i64>,
    expired: Option<Vec<u8>>,
}

fn require(condition: bool, why: &'static str) -> Checked<()> {
    if !condition {
        return Err(why);
    }
    Ok(())
}

fn first(tx: i64) -> Checked<(Value, String)> {
    let (rec, _, _) = terms(false)?;
    let contents = bytes(&rec)?;
    let body = json!({
        "cell":"forecast-registry","fence":1,"kind":"forecast_registration",
        "occurrence":OCC,"parents":[],"payload":{"digest":digest("effect-payload",&contents),
            "kind":"effect-payload","len":contents.len()},
        "prior":digest("state-root",b"genesis"),"seq":0,"tx_time":tx,
        "valid_start":rec["horizon_start"],"valid_end":rec["horizon_end"],"world":"sim",
    });
    let root = digest("state-root", &bytes(&body)?);
    Ok((body, root))
}

impl Review {
    pub(in crate::e2e) fn observation(&mut self, name: &str, raw: &[u8]) -> Checked<()> {
        let v: Value = from_strict_json(raw).map_err(|_| "invalid retry observation")?;
        match name {
            "disconnect" => {
                let tx = v["row"]["tx_time"].as_i64().ok_or("no admission second")?;
                let (body, root) = first(tx)?;
                require(
                    v == json!({"lost_exit":1,"row":body,"root":root,"rows":1,"restart":2}),
                    "expected a single durable row and a restarted writer",
                )?;
                self.admission = Some(tx);
            }
            "history" => {
                let (_, root) = first(self.admission.ok_or("no restart")?)?;
                let (_, _, key) = terms(false)?;
                let times: [[u8; 2]; 2] = serde_json::from_value(v["intervals"].clone())
                    .map_err(|_| "missing retry order")?;
                let [[a, b], [c, d]] = times;
                let mut events = [a, b, c, d];
                events.sort_unstable();
                require(
                    events == [0, 1, 2, 3] && a < b && c < d && a < d && c < b,
                    "both authorized retry intervals must overlap after restart",
                )?;
                require(
                    v == json!({"intervals":times,"rows":1,"objects":1,"fence":2,
                    "root":root,"keys":[key,key]}),
                    "inconsistent retry keys, root, fence or census",
                )?;
            }
            _ => return Err("unknown forecast observation"),
        }
        Ok(())
    }

    pub(in crate::e2e) fn check(&mut self, name: &str, env: Envelope) -> Checked<()> {
        require(
            env.world == World::Sim && env.determinism == Determinism::Bitwise,
            "expected bitwise Sim response",
        )?;
        if matches!(
            env.verb.as_str(),
            "forecast.monitor" | "forecast.leaderboard" | "forecast.show"
        ) {
            require(
                env.ok
                    && env.principal.is_none()
                    && env.mandate.is_none()
                    && env.plan_digest.is_none()
                    && env.receipts.is_empty(),
                "expected a read-only Sim view",
            )?;
            let result = env.result.as_ref().ok_or("no historical result")?;
            if env.verb != "forecast.show" {
                return pairs::check(name, result);
            }
            return self.window(name, result);
        }
        require(
            env.principal.as_deref() == Some("forecast")
                && env.mandate.as_deref() == Some("mandate.forecast"),
            "wrong forecast authority",
        )?;
        if !env.ok {
            return self.refusal(name, &env);
        }
        let r = env.result.as_ref().ok_or("missing receipt or plan")?;
        let (rec, pin, key) = terms(name == "revised")?;
        if matches!(name, "offer" | "revised") {
            return require(
                env.receipts.is_empty()
                    && env.plan_digest.as_ref() == Some(&pin)
                    && *r
                        == json!({"kind":"report","phase":"plan","occurrence":OCC,"plan_digest":pin,
                    "run":"ledger","world":"sim","record":rec,
                    "plan":{"verbs":[REGISTER],"effects":["forecast_registration"],
                        "admissions":[{"cell":"forecast-registry","occurrence":OCC}]}}),
                "altered forecast terms or preview",
            );
        }
        require(
            env.receipts == [format!("cas:{key}")],
            "expected one original receipt",
        )?;
        if name == "registration" {
            let at = r["witness"]["tx_time"]
                .as_str()
                .ok_or("no registration time")?;
            self.admission = Some(
                TxTime::parse(at)
                    .map_err(|_| "invalid local witness")?
                    .unix_seconds(),
            );
        }
        let tx = self.admission.ok_or("missing first journal row")?;
        let (body, root) = first(tx)?;
        let time = stamp(tx)?;
        require(
            time.as_str() < "2098-02-01T00:00:00Z" && time <= env.as_of,
            "registration outside the prospective window",
        )?;
        if matches!(name, "status" | "recovered") {
            return require(
                env.plan_digest.is_none()
                    && *r
                        == json!({
                            "kind":"report","run":"ledger","key":key,"status":"committed","committed":true,"seq":0,"root":root,
                            "record":{"seq":0,"occurrence":OCC,"kind":"forecast_registration","world":"sim",
                                "cell":"forecast-registry","payload_digest":body["payload"]["digest"],
                                "valid_start":rec["horizon_start"],"valid_end":rec["horizon_end"],"tx_time":time}
                        }),
                "effect status differs from the committed row",
            );
        }
        require(
            matches!(name, "registration" | "retry-a" | "retry-b")
                && env.plan_digest.as_ref() == Some(&pin)
                && *r
                    == json!({"kind":"report","phase":"committed","plan_digest":pin,"run":"ledger",
                "forecast":key,"occurrence":OCC,"seq":0,"root":root,"witness":witness(tx)?,
                "may_back":rights(&key)}),
            "retry changed the forecast, witness or public standing",
        )
    }

    fn refusal(&mut self, name: &str, env: &Envelope) -> Checked<()> {
        let [refusal] = env.refusals.as_slice() else {
            return Err("expected one refusal");
        };
        require(
            env.receipts.is_empty()
                && env.result.is_none()
                && env.plan_digest.is_none()
                && env.next_actions.as_slice() == std::slice::from_ref(&refusal.next)
                && refusal.retry == "after_input_change",
            "unexpected receipt, action or retry policy",
        )?;
        if name == "late" {
            return require(
                refusal.cause
                    == format!(
                        "the forecast's horizon starts 2000-02-01 but it would be registered at {}: the outcome period has begun",
                        env.as_of
                    )
                    && refusal.evidence == ["horizon [2000-02-01, 2000-03-01)"],
                "expected a planted late registration",
            );
        }
        require(
            refusal.evidence.is_empty(),
            "a denied receipt lookup disclosed evidence",
        )?;
        if matches!(name, "changed" | "wrong-key") {
            return require(
                refusal.cause
                    == "This occurrence was committed with a different payload or intent.",
                "conflict disclosed the original commitment",
            );
        }
        require(
            env.as_of == BEFORE
                && refusal.cause == "mandate \"mandate.forecast\" expired at 946684800",
            "a backdated probe disclosed live effect metadata",
        )?;
        let raw = env.to_canonical_bytes().map_err(|_| "invalid refusal")?;
        if name == "expired" {
            self.expired = Some(raw);
            Ok(())
        } else {
            require(
                name == "unseen" && self.expired.as_ref() == Some(&raw),
                "expired probes are distinguishable",
            )
        }
    }

    fn window(&self, name: &str, result: &Value) -> Checked<()> {
        let (_, cut, count) = WINDOWS
            .iter()
            .copied()
            .find(|(label, _, _)| *label == name)
            .ok_or("unexpected forecast cut")?;
        let (rec, _, key) = terms(false)?;
        let witness = witness(self.admission.ok_or("missing witness")?)?;
        let mut releases = Vec::new();
        for (i, (vintage, y)) in [("first_release", 0_i64), ("final", 5)]
            .into_iter()
            .take(count)
            .enumerate()
        {
            let at = 4_044_470_400_i64 + (3 + 2 * i as i64) * 86400;
            // A single quantile at the median has CRPS equal to the
            // absolute error. The common integer part cancels exactly.
            let difference = (1 - y).unsigned_abs();
            releases.push(json!({"vintage":{"kind":vintage},
                "outcome":{"kind":"value","value":format!("9007199254740993.{y:02}")},
                "published":stamp(at-2*86400)?,"retrieved":stamp(at-86400)?,"tx_time":stamp(at)?,
                "seq":i+1,"score":{"kind":"value","score":format!("0.{difference:02}0000000000000000"),"exact":true}}));
        }
        let late = (count != 0).then_some(false);
        let target = json!({"vintage":rec["target_vintage"],"state":if count==0 {"no_resolution"}else{"resolved"},
            "resolution_seqs":if count==0{vec![]}else{vec![1]},"unresolved_reason":null,"deadline_passed":false,
            "published_after_deadline":late,"retrieved_after_deadline":late,"admitted_after_deadline":late});
        require(
            *result
                == json!({"kind":"report","as_known_at":cut,"count":1,"forecasts":[{
            "forecast":key,"world":"sim","record":rec,"witness":witness,"target":target,
            "resolutions":releases,"may_back":rights(&key)}]}),
            "changed vintage, score, or historical basis",
        )
    }
}

fn stamp(tx: i64) -> Checked<String> {
    TxTime::from_unix_seconds(tx)
        .to_rfc3339()
        .ok_or("invalid observation time")
}

fn witness(tx: i64) -> Checked<Value> {
    let (_, root) = first(tx)?;
    Ok(json!({"seq":0,"root":root,"strength":{"kind":"local_sequence"},"tx_time":stamp(tx)?}))
}

fn rights(key: &str) -> Value {
    json!({"internal":{"allowed":true},"public":{"allowed":false,"refusal":"FWASTE-REF-216",
        "cause":format!("forecast {key} is witnessed only by LocalSequence; a public prospective claim needs an external anchor before 2098-02-01T00:00:00Z")}})
}
