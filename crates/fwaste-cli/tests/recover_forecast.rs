//! BD-202. Lose stdout on a real commit. Keep a re-opened writer live
//! while two new CLI processes retry the identical authorized command.
#[path = "support/capture.rs"]
mod capture;
#[path = "recover_forecast/histories.rs"]
mod recover_forecast;

use capture::Visit;
use fwaste_core::time::TxTime;
use fwaste_ledger::{Writer, journal};
use fwaste_verify::e2e::{expectations, scenarios};
use fwaste_wire::canonical::{from_strict_json, to_canonical_bytes};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Barrier,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Instant, SystemTime, UNIX_EPOCH},
};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Reply {
    body: String,
    code: i32,
    millis: u128,
}

impl Reply {
    fn observed(start: Instant, report: Value) -> Self {
        Self {
            body: format!("{report}\n"),
            code: 0,
            millis: start.elapsed().as_millis(),
        }
    }
    fn value(&self) -> Value {
        from_strict_json(self.body.as_bytes()).unwrap()
    }
}

struct Trial<'a> {
    root: &'a Path,
    argv: BTreeMap<String, Vec<String>>,
}
impl Trial<'_> {
    fn command(&self, name: &str) -> Command {
        let args = &self.argv[name];
        assert_eq!(args[0], "fwaste");
        let mut c = Command::new("timeout");
        c.env_clear()
            .env("PATH", env::var_os("PATH").unwrap())
            .env("HOME", self.root)
            .env("TMPDIR", self.root)
            .current_dir(self.root)
            .stdin(Stdio::null())
            .args(["-k", "10", "45", env!("CARGO_BIN_EXE_fwaste")])
            .args(&args[1..]);
        c
    }

    fn call(&self, name: &str) -> Reply {
        let start = Instant::now();
        let out = self.command(name).output().unwrap();
        assert!(
            out.stderr.is_empty(),
            "{name}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let reply = Reply {
            body: String::from_utf8(out.stdout).unwrap(),
            code: out.status.code().expect("CLI terminated by signal"),
            millis: start.elapsed().as_millis(),
        };
        assert_eq!(reply.value()["exit"], reply.code, "{name}");
        reply
    }

    fn lose_reply(&self, offer: &Reply) -> (Reply, Writer) {
        let start = Instant::now();
        assert_eq!(
            offer.value()["next_actions"][0]["argv"],
            json!(self.argv["retry-a"])
        );
        assert_eq!(self.argv["retry-a"], self.argv["retry-b"]);
        let ledger = self.root.join("ledger");
        assert!(!ledger.exists());
        let (read, write) = std::io::pipe().unwrap();
        drop(read);
        let lost = self.command("retry-a").stdout(write).output().unwrap();
        // main returns 1 on an unsuccessful write. Prove the effect
        // survived before a second process can possibly admit it.
        assert_eq!(lost.status.code(), Some(1), "{lost:?}");
        assert!(lost.stdout.is_empty() && lost.stderr.is_empty());
        let records = journal::records(&ledger).unwrap();
        assert_eq!(records.len(), 1);
        let (body, root) = &records[0];
        let when = TxTime::from_unix_seconds(body.tx_time);
        let (writer, recovery) = Writer::open(&ledger, "forecast", when, 3600).unwrap();
        assert_eq!(recovery.truncated_bytes, 0);
        assert_eq!(writer.len(), 1);
        assert_eq!(writer.head(), *root);
        assert!(writer.token() > body.fence);
        let report = json!({
            "lost_exit": lost.status.code(), "row": body, "root": root.0.to_string(),
            "rows": writer.len(), "restart": writer.token(),
        });
        (Reply::observed(start, report), writer)
    }

    fn race(&self, writer: &Writer) -> [Reply; 3] {
        let start = Instant::now();
        let ledger = self.root.join("ledger");
        let before = fs::read(ledger.join(journal::JOURNAL)).unwrap();
        let lease = fs::read(ledger.join(journal::LEASE)).unwrap();
        let events = AtomicUsize::new(0);
        let barrier = Barrier::new(2);
        let execute = |name| {
            let begin = events.fetch_add(1, Ordering::SeqCst);
            barrier.wait();
            let reply = self.call(name);
            let end = events.fetch_add(1, Ordering::SeqCst);
            (reply, [begin, end])
        };
        let ((a, ia), (b, ib)) = std::thread::scope(|scope| {
            let t = scope.spawn(|| execute("retry-a"));
            let b = execute("retry-b");
            (t.join().unwrap(), b)
        });
        let (x, y) = (a.value(), b.value());
        for field in ["result", "receipts", "plan_digest", "next_actions"] {
            assert_eq!(
                to_canonical_bytes(&x[field]).unwrap(),
                to_canonical_bytes(&y[field]).unwrap()
            );
        }
        let census = journal::replay(&ledger, true).unwrap();
        census.check().unwrap();
        assert_eq!((census.entries, census.payloads_verified), (1, 1));
        assert_eq!(census.head, writer.head());
        assert_eq!(fs::read(ledger.join(journal::JOURNAL)).unwrap(), before);
        assert_eq!(fs::read(ledger.join(journal::LEASE)).unwrap(), lease);
        let report = json!({
            "intervals":[ia,ib], "rows":census.entries,"objects":census.payloads_verified,
            "fence":writer.token(), "root":census.head.0.to_string(),
            "keys":[x["result"]["forecast"],y["result"]["forecast"]],
        });
        [a, b, Reply::observed(start, report)]
    }
}

fn command_packet(registry: bool) -> Value {
    let out = Command::new("timeout")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args([
            "-k",
            "10",
            "30",
            "python3",
            "-I",
            "-B",
            "tests/e2e/bd-202/check.py",
        ])
        .args(registry.then_some("--registry"))
        .arg("--worker")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    from_strict_json(&out.stdout).unwrap()
}

#[test]
fn lost_reply_and_earlier_forecast() {
    exercise(false);
}

#[test]
fn registry_comparison() {
    exercise(true);
}

fn exercise(registry: bool) {
    let task = if registry { "e2e:bd-016" } else { "e2e:bd-202" };
    let run = env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local-recovery".to_owned());
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("recover-{}-{id}", std::process::id()));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::create_dir(&path).unwrap();
    let scratch = Scratch(path);
    let root = &scratch.0;
    let packet = command_packet(registry);
    let spec = &packet["spec"];
    let strings = |name: &str| serde_json::from_value::<Vec<String>>(spec[name].clone()).unwrap();
    let steps = expectations(&spec["steps"]).unwrap();
    assert_eq!(spec["id"], task);
    assert_eq!(spec["gate"], "GATE-LEDGER-01");
    assert_eq!(spec["milestone"], "M0");
    let select = |inputs: &[String]| {
        scenarios::check_selection(
            task,
            "GATE-LEDGER-01",
            "M0",
            &strings("argv"),
            inputs,
            &steps,
        )
    };
    let inputs = strings("inputs");
    select(&inputs).unwrap();
    assert!(select(&inputs[1..]).is_err());
    let trial = Trial {
        root,
        argv: serde_json::from_value(packet["argv"].clone()).unwrap(),
    };
    let case = &packet["case"];
    for (name, value) in [
        ("offer.json", &case["record"]),
        ("late.json", &packet["late"]),
        ("forecast grant.json", &case["grant"]),
        ("revised.json", &packet["revised"]),
        ("expired.json", &packet["expired"]),
        ("alarm.json", &case["monitor"]),
    ] {
        fs::write(root.join(name), to_canonical_bytes(value).unwrap()).unwrap();
    }
    let mut replies = if registry {
        let late = trial.call("late");
        assert!(!root.join("ledger").exists());
        let offer = trial.call("offer");
        assert_eq!(
            offer.value()["next_actions"][0]["argv"],
            json!(trial.argv["registration"])
        );
        let registration = trial.call("registration");
        assert_eq!(journal::records(&root.join("ledger")).unwrap().len(), 1);
        BTreeMap::from([
            ("late", late),
            ("offer", offer),
            ("registration", registration),
        ])
    } else {
        recovery(&trial)
    };
    recover_forecast::histories(root, case, registry);
    verify(
        &trial,
        &mut replies,
        spec,
        Visit {
            gate: "GATE-LEDGER-01",
            run,
            lines: Vec::new(),
            steps,
            outputs: BTreeMap::new(),
        },
        registry,
    );
}

fn recovery(trial: &Trial<'_>) -> BTreeMap<&'static str, Reply> {
    let offer = trial.call("offer");
    let (disconnect, writer) = trial.lose_reply(&offer);
    let [a, b, history] = trial.race(&writer);
    let mut replies = BTreeMap::from([
        ("offer", offer),
        ("disconnect", disconnect),
        ("retry-a", a),
        ("retry-b", b),
        ("history", history),
    ]);
    let ledger = trial.root.join("ledger");
    let lease = fs::read(ledger.join(journal::LEASE)).unwrap();
    for name in [
        "status",
        "revised",
        "changed",
        "wrong-key",
        "expired",
        "unseen",
        "recovered",
    ] {
        let reply = trial.call(name);
        if name == "changed" {
            assert_eq!(
                replies["revised"].value()["next_actions"][0]["argv"],
                json!(trial.argv[name])
            );
        }
        replies.insert(name, reply);
    }
    assert_eq!(replies["expired"].body, replies["unseen"].body);
    assert_eq!(
        replies["status"].value()["result"],
        replies["recovered"].value()["result"]
    );
    assert_eq!(fs::read(ledger.join(journal::LEASE)).unwrap(), lease);
    assert_eq!(journal::records(&ledger).unwrap().len(), 1);
    drop(writer);
    replies
}

fn verify(
    trial: &Trial<'_>,
    replies: &mut BTreeMap<&str, Reply>,
    spec: &Value,
    mut visit: Visit,
    registry: bool,
) {
    for expected in spec["steps"].as_array().unwrap() {
        let name = expected["step"].as_str().unwrap();
        let response = replies.remove(name).unwrap_or_else(|| trial.call(name));
        assert_eq!(
            expected["exit_code"], response.code,
            "{name}: {}",
            response.body
        );
        let mut line = expected.clone();
        line.as_object_mut().unwrap().remove("verb");
        if !expected["verb"].is_null() {
            let env = response.value();
            assert_eq!(expected["verb"], env["verb"], "{name}");
            assert_eq!(expected["next_actions"], env["next_actions"], "{name}");
            let codes: Vec<_> = env["refusals"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| &r["code"])
                .collect();
            assert_eq!(expected["refusal_codes"], json!(codes), "{name}");
        }
        line["log"] = json!("ADR-VER-04");
        line["gate"] = json!(visit.gate);
        line["run_id"] = json!(visit.run);
        line["duration_ms"] = json!(response.millis);
        line["envelope_digest"] = json!(format!(
            "sha256:{:x}",
            Sha256::digest(response.body.as_bytes())
        ));
        visit.lines.push(line.to_string());
        assert!(
            visit
                .outputs
                .insert(name.to_owned(), response.body)
                .is_none()
        );
    }
    assert!(replies.is_empty());
    let count = if registry { 19 } else { 32 };
    assert_eq!(visit.replay(), Ok(count));
    if registry {
        visit.alter("late", "/exit_code", json!(0));
        visit.alter(
            "registration",
            "response/result/may_back/public/allowed",
            json!(true),
        );
    } else {
        for (name, field, replacement) in [
            ("disconnect", "response/rows", json!(2)),
            ("retry-a", "response/result/witness/seq", json!(1)),
            ("history", "response/intervals", json!([[0, 0], [2, 3]])),
            (
                "changed",
                "response/refusals/0/evidence",
                json!(["reused key"]),
            ),
            ("expired", "response/refusals/0/cause", json!("now=1")),
            ("recovered", "response/result/record/cell", json!("other")),
            (
                "earlier",
                "response/result/forecasts/0/resolutions/0/outcome/value",
                json!("9007199254740993.03"),
            ),
        ] {
            visit.alter(name, field, replacement);
        }
    }
    for (name, field, replacement) in [
        (
            "same-table",
            "response/result/rows/0/paired_with_baseline",
            json!(0),
        ),
        (
            "both-monitor",
            "response/result/comparisons/0/pairs",
            json!(1),
        ),
        (
            "different-rev-monitor",
            "response/result/comparisons/0/observations/0/excluded",
            Value::Null,
        ),
        ("same-added-table", "/step", json!("duplicate")),
        ("same-added-table", "/step", json!("same-table")),
    ] {
        visit.alter(name, field, replacement);
    }
    assert_eq!(visit.replay(), Ok(count));
    if env::var_os("FWASTE_E2E_RUN_ID").is_some() {
        visit.relay(if registry {
            "BD016-OUTPUT"
        } else {
            "BD202-OUTPUT"
        });
    }
}
