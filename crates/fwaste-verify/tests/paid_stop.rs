//! BD-239. Replay the independent two-account reference in real custody units
//! and the journal. These are mutually exclusive synthetic Sim days. A lift
//! fee is a service attribute, never a payment or a claim of collection.
use fwaste_core::refusal::RefCode;
use fwaste_core::time::{Date, TimeInterval, TxTime};
use fwaste_core::units::{CustodyMass, SourceQuantity, UG_PER_ST};
use fwaste_ledger::journal::{self, Receipt};
use fwaste_ledger::{EffectKind, Intent, OccurrenceId, Writer};
use fwaste_verify::e2e::check_steps;
use fwaste_wire::canonical::{from_strict_json, to_canonical_bytes};
use fwaste_wire::envelope::World;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scratch() -> Scratch {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "paid-stop-{}-{}",
        std::process::id(),
        now.as_nanos()
    ));
    std::fs::create_dir_all(env!("CARGO_TARGET_TMPDIR")).unwrap();
    std::fs::create_dir(&dir).unwrap();
    Scratch(dir)
}

// Every reading on this synthetic scale has a quantum of 0.001 st.
fn mass(counts: &Value) -> CustodyMass {
    let n = counts.as_u64().unwrap();
    let text = format!("{}.{:03}", n / 1000, n % 1000);
    SourceQuantity::parse(&text, "st")
        .unwrap()
        .custody()
        .unwrap()
}

fn events(route: &Value, day: &Value) -> Vec<(EffectKind, Value)> {
    let mut truck = CustodyMass::ZERO;
    let mut placed = CustodyMass::ZERO;
    let mut fee = 0;
    let mut effects = Vec::new();
    for leg in route["legs"].as_array().unwrap() {
        assert_eq!(truck, mass(&leg["before"]));
        match leg["stop"].as_str().unwrap() {
            stop @ ("mandatory" | "lift") => {
                let pickup = mass(&leg["pickup"]);
                assert_eq!(pickup, mass(&day[stop]));
                truck = truck.checked_add(pickup).unwrap();
                assert!(truck <= mass(&day["legal"]));
                let body = i128::from(day["body_milli_cy"].as_u64().unwrap());
                assert!(truck.ug() * 10_000 <= 3 * body * UG_PER_ST);
                effects.push((EffectKind::CustodyMove, leg.clone()));
                if stop == "lift" {
                    assert_eq!(fee, 0);
                    fee = day["fee_usd"].as_u64().unwrap();
                    effects.push((EffectKind::ServiceEvent, json!({"stop":stop,"fee_usd":fee})));
                }
            }
            "gate-1" => {
                let ticket = &leg["ticket"];
                let net = mass(&ticket["gross"])
                    .checked_sub(mass(&ticket["tare"]))
                    .unwrap();
                assert_eq!(net, truck);
                assert_eq!(net.ug(), i128::from(ticket["net_ug"].as_u64().unwrap()));
                assert_eq!(ticket["cell"], "cell-1");
                let cy = ticket["debit_cy"].as_str().unwrap();
                let (n, d) = cy.split_once('/').unwrap_or((cy, "1"));
                let (n, d) = (n.parse::<i128>().unwrap(), d.parse::<i128>().unwrap());
                assert!(n > 0 && d > 0);
                assert_eq!(n * UG_PER_ST, 2 * d * net.ug());
                placed = placed.checked_add(net).unwrap();
                truck = truck.checked_sub(net).unwrap();
                effects.push((EffectKind::CustodyMove, leg.clone()));
                effects.push((EffectKind::AirspaceDebit, ticket.clone()));
            }
            other => {
                assert_eq!(other, "yard");
                assert_eq!(truck, CustodyMass::ZERO);
            }
        }
        assert_eq!(truck, mass(&leg["after"]));
    }
    let mut expected = mass(&day["mandatory"]);
    if fee != 0 {
        expected = expected.checked_add(mass(&day["lift"])).unwrap();
    }
    assert_eq!(truck, CustodyMass::ZERO);
    assert_eq!(expected.checked_sub(placed).unwrap(), CustodyMass::ZERO);
    assert_eq!(
        placed.ug(),
        i128::from(route["disposed_ug"].as_u64().unwrap())
    );
    assert_eq!(route["residual_ug"], 0);
    assert_eq!(route["lift_fee_usd"], fee);
    effects
}

fn replay(path: &Path, effects: &[(EffectKind, Value)]) {
    let valid = TimeInterval::new(
        Date::new(2026, 12, 1).unwrap(),
        Date::new(2026, 12, 2).unwrap(),
    )
    .unwrap();
    let mut receipts: Vec<Receipt> = Vec::new();
    // Reopen after all acknowledgements. Every retry must return its original receipt.
    for attempt in 0..2 {
        let at = TxTime::from_unix_seconds(1_800_000_000 + attempt);
        let (mut writer, _) = Writer::open(path, "reference", at, 3600).unwrap();
        for (i, (kind, value)) in effects.iter().enumerate() {
            let payload = to_canonical_bytes(value).unwrap();
            let parents = i.checked_sub(1).map(|j| receipts[j].key);
            let intent = Intent {
                occurrence: OccurrenceId::from_bytes(((i + 1) as u128).to_be_bytes()),
                kind: *kind,
                world: World::Sim,
                cell: "cell-1",
                payload: &payload,
                parents: parents.as_slice(),
                valid,
                expected: None,
            };
            let receipt = writer.admit(&intent, at).unwrap();
            if attempt == 0 {
                receipts.push(receipt);
            } else {
                assert_eq!(receipt, receipts[i]);
                if *kind == EffectKind::ServiceEvent {
                    let changed = to_canonical_bytes(&json!({"stop":"lift","fee_usd":39})).unwrap();
                    let error = writer
                        .admit(
                            &Intent {
                                payload: &changed,
                                ..intent
                            },
                            at,
                        )
                        .unwrap_err();
                    assert_eq!(error.refusal().unwrap().code, RefCode::Ref532);
                }
            }
        }
        assert_eq!(writer.len(), effects.len() as u64);
        assert_eq!(writer.head(), receipts.last().unwrap().root);
    }
    let report = journal::replay(path, true).unwrap();
    report.check().unwrap();
    assert_eq!(report.torn_tail_bytes, 0);
    assert_eq!(report.head, receipts.last().unwrap().root);
    assert_eq!(report.entries, effects.len() as u64);
    assert_eq!(report.payloads_verified, report.entries);
    for receipt in receipts {
        journal::verify_receipt(path, &receipt).unwrap();
    }
}

#[test]
fn retry_each_complete_route_without_another_fee_or_debit() {
    let started = Instant::now();
    let run = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local-bd239".into());
    let output = Command::new("timeout")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .env("FWASTE_E2E_RUN_ID", &run)
        .args([
            "-k",
            "10",
            "300",
            "python3",
            "-I",
            "-B",
            "tests/e2e/bd-239/replay.py",
            "--feed",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let feed: Value = from_strict_json(&output.stdout).unwrap();
    let lines = feed["lines"].as_array().unwrap();
    let reports = feed["reports"].as_array().unwrap();
    assert_eq!((lines.len(), reports.len()), (6, 6));
    let dir = scratch();
    let mut transcript = String::new();
    let mut source = Sha256::new();
    let mut total = 0;
    let expected = [
        ("fit", Some("119/6"), 1),
        ("detour", Some("-23/3"), 0),
        ("volume", Some("-188/3"), 0),
        ("transfer", Some("119/6"), 1),
        ("early", None, 0),
        ("heavy", Some("-188/3"), 0),
    ];
    for (i, (name, margin, selected)) in expected.into_iter().enumerate() {
        let line = lines[i].as_str().unwrap();
        let step: Value = from_strict_json(line.as_bytes()).unwrap();
        let raw = reports[i].as_str().unwrap().as_bytes();
        assert_eq!(step["step"], name);
        assert_eq!(
            step["envelope_digest"],
            format!("sha256:{:x}", Sha256::digest(raw))
        );
        let report: Value = from_strict_json(raw).unwrap();
        assert_eq!(report["synthetic"], true);
        assert_eq!(report["delta_usd"].as_str(), margin);
        assert_eq!(report["selected"], selected);
        for (j, route) in report["routes"].as_array().unwrap().iter().enumerate() {
            if route.get("code").is_some() {
                assert!(route.get("lift_fee_usd").is_none());
                continue;
            }
            let path = dir.0.join(format!("{name}-{j}"));
            replay(&path, &events(route, &report["day"]));
            total += 1;
        }
        source.update(raw);
        transcript.push_str(line);
        transcript.push('\n');
    }
    assert_eq!(total, 20);
    let receipt = json!({
        "log":"ADR-VER-04", "gate":"GATE-ROUTE-01", "bead":"BD-239",
        "run_id":run, "step":"custody",
        "command":"cargo test -j 1 --locked -p fwaste-verify --test paid_stop -- --nocapture --test-threads 1",
        "exit_code":0, "envelope_digest":format!("sha256:{:x}", source.finalize()),
        "duration_ms":u64::try_from(started.elapsed().as_millis()).unwrap(),
        "refusal_codes":[], "next_actions":[],
    });
    transcript.push_str(&receipt.to_string());
    assert_eq!(check_steps(&transcript, &run), Ok(7));
    println!("{transcript}");
}
