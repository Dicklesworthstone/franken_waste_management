//! BD-239. Replay the independent two-account reference in real custody units
//! and the journal. These are mutually exclusive synthetic Sim days. A lift
//! fee is a service attribute, never a payment or a claim of collection.
use fwaste_core::refusal::RefCode;
use fwaste_core::time::{Date, TimeInterval, TxTime};
use fwaste_core::units::{CustodyMass, SourceQuantity, UG_PER_ST};
use fwaste_ledger::journal::{self, Receipt};
use fwaste_ledger::{EffectKind, Intent, OccurrenceId, Writer};
use fwaste_verify::e2e::{check_registered, check_steps, expectations};
use fwaste_wire::canonical::{from_strict_json, to_canonical_bytes};
use fwaste_wire::envelope::World;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[path = "../examples/site_engine/paid_stop.rs"]
mod native;
#[path = "paid_stop/placement.rs"]
mod placement;
#[path = "support/receipts.rs"]
mod receipts;
#[path = "paid_stop/replay.rs"]
mod replay_checks;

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
    let mut lift = None;
    let mut dumps = 0;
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
                    let fee = day["fee_usd"].as_u64().unwrap();
                    assert!(lift.replace(fee).is_none());
                    effects.push((EffectKind::ServiceEvent, json!({"stop":stop,"fee_usd":fee})));
                }
            }
            "gate-1" => {
                assert!(truck > CustodyMass::ZERO);
                assert!(leg["finish"].as_u64().unwrap() <= day["gate_closes"].as_u64().unwrap());
                dumps += 1;
                let (unload, debit) = placement::unload(leg, dumps, truck);
                placed = placed.checked_add(truck).unwrap();
                truck = CustodyMass::ZERO;
                effects.push((EffectKind::CustodyMove, unload));
                effects.push((EffectKind::AirspaceDebit, debit));
            }
            other => {
                assert_eq!(other, "yard");
                assert_eq!(truck, CustodyMass::ZERO);
            }
        }
        assert_eq!(truck, mass(&leg["after"]));
    }
    let mut expected = mass(&day["mandatory"]);
    if lift.is_some() {
        expected = expected.checked_add(mass(&day["lift"])).unwrap();
    }
    assert_eq!(truck, CustodyMass::ZERO);
    assert_eq!(expected.checked_sub(placed).unwrap(), CustodyMass::ZERO);
    assert_eq!(
        placed.ug(),
        i128::from(route["disposed_ug"].as_u64().unwrap())
    );
    assert_eq!(route["residual_ug"], 0);
    assert_eq!(route["lift_fee_usd"], lift.unwrap_or(0));
    effects
}

fn replay(path: &Path, bundle: &Path, effects: &[(EffectKind, Value)]) {
    let valid = TimeInterval::new(placement::day(), Date::new(2026, 12, 2).unwrap()).unwrap();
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
                cell: placement::COMPANY,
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
                if matches!(kind, EffectKind::ServiceEvent | EffectKind::AirspaceDebit) {
                    let mut altered = value.clone();
                    if *kind == EffectKind::ServiceEvent {
                        altered["fee_usd"] = json!(value["fee_usd"].as_u64().unwrap() + 1);
                    } else {
                        altered["entry"]["placement"]["cell_id"] = json!("cell-2");
                    }
                    let changed = to_canonical_bytes(&altered).unwrap();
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
    for receipt in &receipts {
        journal::verify_receipt(path, receipt).unwrap();
    }
    // Acknowledgements for distinct unloads must point to distinct committed debits.
    // Repeating a valid receipt cannot account for unloading the truck twice.
    let mut debits: Vec<_> = effects
        .iter()
        .zip(&receipts)
        .filter(|((kind, _), _)| *kind == EffectKind::AirspaceDebit)
        .map(|(_, receipt)| receipt.key)
        .collect();
    journal::check_airspace_debits(path, placement::COMPANY, &debits).unwrap();
    debits.push(debits[0]);
    let reused = journal::check_airspace_debits(path, placement::COMPANY, &debits).unwrap_err();
    assert_eq!(reused.code(), Some(RefCode::Ref111));

    receipts::export(path, bundle, &receipts);
    let checked = fwaste_verify::verify_bundle(bundle).unwrap();
    assert_eq!(checked.head, Some(report.head.0.to_string()));
    assert_eq!(checked.journal_entries, Some(report.entries));
    assert_eq!(checked.receipts, report.entries);
    assert_eq!(checked.payloads_verified, report.entries);
    assert_eq!(checked.payloads_expired, 0);
}

// Only the independent enumerator supplies the inputs here. Compare every
// leg, including the failed prefixes, before committing the Rust schedule.
fn native_report(reference: &Value, require_lift: bool) -> Value {
    let day = to_canonical_bytes(&reference["result"]["day"]).unwrap();
    let (result, refused) = native::compare(&day, require_lift).unwrap();
    assert_eq!(
        result, reference["result"],
        "{}",
        reference["result"]["day"]
    );
    let failures: Vec<_> = refused.into_iter().collect();
    assert_eq!(json!(failures), reference["refusals"]);
    assert_eq!(
        json!(failures.iter().map(|r| &r.next).collect::<Vec<_>>()),
        reference["next_actions"]
    );
    result
}

#[test]
fn compare_every_leg_and_first_failure_across_changed_inputs() {
    let output = Command::new("timeout")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args([
            "-k",
            "10",
            "90",
            "python3",
            "-I",
            "-B",
            "tests/e2e/bd-239/variations.py",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut days = std::collections::BTreeSet::new();
    let mut free_lifts = 0;
    for line in std::str::from_utf8(&output.stdout).unwrap().lines() {
        let envelope: Value = from_strict_json(line.as_bytes()).unwrap();
        let report = native_report(&envelope, true);
        let day = &report["day"];
        assert!(days.insert(day.to_string()));
        if day["fee_usd"] == 0 {
            free_lifts += 1;
            let candidate = &report["routes"][1];
            assert_eq!(candidate["legs"][2]["wait"], 5);
            let moves = events(candidate, day);
            let ticket = moves.iter().find_map(|(_, v)| v.get("ticket")).unwrap();
            let ticket: fwaste_core::stream::parcels::ScaleTicket =
                serde_json::from_value(ticket.clone()).unwrap();
            assert_eq!(
                ticket.known_from.to_rfc3339().unwrap(),
                "2026-12-01T08:55:00Z"
            );
            let dir = scratch();
            let bundle = dir.0.join("free-export");
            replay(&dir.0.join("free"), &bundle, &moves);
            let row = placement::census(&bundle, "free", 1, Some(0));
            assert_eq!(
                (row["services"].as_u64(), row["debits"].as_u64()),
                (Some(1), Some(1))
            );
        }
    }
    assert_eq!(days.len(), 471);
    assert_eq!(free_lifts, 1);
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
    let mut census = vec![];
    let mut outputs = vec![];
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
        let envelope: Value = from_strict_json(raw).unwrap();
        assert_eq!(envelope["world"], "sim");
        let report = native_report(&envelope, name == "early");
        assert_eq!(report["synthetic"], true);
        assert_eq!(report["truck"], placement::TRUCK);
        assert_eq!(report["delta_usd"].as_str(), margin);
        assert_eq!(report["selected"], selected);
        for (j, route) in report["routes"].as_array().unwrap().iter().enumerate() {
            if route.get("code").is_some() {
                assert!(route.get("lift_fee_usd").is_none());
                continue;
            }
            let path = dir.0.join(format!("{name}-{j}"));
            let bundle = dir.0.join(format!("{name}-{j}-bundle"));
            replay(&path, &bundle, &events(route, &report["day"]));
            census.push(placement::census(&bundle, name, j, (j != 0).then_some(38)));
        }
        source.update(raw);
        outputs.push((name, raw));
        transcript.push_str(line);
        transcript.push('\n');
    }
    assert_eq!(census.len(), 20);
    let custody = to_canonical_bytes(&json!({
        "source":format!("sha256:{:x}",source.finalize()),"routes":census
    }))
    .unwrap();
    outputs.push(("custody", &custody));
    let receipt = json!({
        "log":"ADR-VER-04", "gate":"GATE-ROUTE-01", "bead":"BD-239",
        "run_id":run, "step":"custody",
        "command":"cargo test -j 1 --locked -p fwaste-verify --test paid_stop -- --nocapture --test-threads 1",
        "exit_code":0, "envelope_digest":format!("sha256:{:x}", Sha256::digest(&custody)),
        "duration_ms":u64::try_from(started.elapsed().as_millis()).unwrap(),
        "refusal_codes":[], "next_actions":[],
    });
    transcript.push_str(&receipt.to_string());
    assert_eq!(check_steps(&transcript, &run), Ok(7));
    replay_checks::challenge(&transcript, &run, &outputs);
    // Exercise the actual relay even in a workspace test without an external runner.
    let mut frames = Vec::new();
    for (name, bytes) in outputs {
        let mut frame = format!("BD239-OUTPUT {name} ");
        for byte in bytes {
            write!(frame, "{byte:02x}").unwrap();
        }
        frames.push(frame);
    }
    let captures = dir.0.join("captures");
    std::fs::create_dir(&captures).unwrap();
    let relay = |case: &str, frames: &[String]| {
        let input = dir.0.join(case);
        std::fs::write(&input, format!("{transcript}\n{}\n", frames.join("\n"))).unwrap();
        Command::new("timeout")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .env("FWASTE_E2E_RUN_ID", &run)
            .env("FWASTE_E2E_CAPTURE", &captures)
            .stdin(std::fs::File::open(input).unwrap())
            .args([
                "-k",
                "10",
                "30",
                "python3",
                "-I",
                "-B",
                "tests/e2e/bd-239/replay.py",
                "--check-native",
            ])
            .output()
            .unwrap()
    };
    let mut reordered = frames.clone();
    reordered.swap(0, 1);
    let mut altered = frames.clone();
    altered.last_mut().unwrap().push_str("20");
    for (case, bad) in [
        ("missing", &frames[..6]),
        ("reordered", &reordered[..]),
        ("altered", &altered[..]),
    ] {
        let rejected = relay(case, bad);
        assert_eq!(rejected.status.code(), Some(8), "{case}");
        let failure: Value = from_strict_json(&rejected.stdout).unwrap();
        assert_eq!(failure["refusals"][0]["code"], "FWASTE-REF-531");
        assert!(
            !failure["next_actions"][0]["why"]
                .as_str()
                .unwrap()
                .is_empty()
        );
        assert_eq!(std::fs::read_dir(&captures).unwrap().count(), 0);
    }
    let accepted = relay("original", &frames);
    assert!(
        accepted.status.success(),
        "{}",
        String::from_utf8_lossy(&accepted.stderr)
    );
    assert_eq!(accepted.stdout, format!("{transcript}\n").as_bytes());
    let steps = expectations(&feed["steps"]).unwrap();
    assert_eq!(std::fs::read_dir(&captures).unwrap().count(), 7);
    assert_eq!(
        check_registered(&transcript, &run, "GATE-ROUTE-01", &steps, |name| {
            let file = format!("{:x}", Sha256::digest(name.as_bytes()));
            std::fs::read(captures.join(file)).map_err(|e| e.to_string())
        }),
        Ok(7)
    );
    println!("{transcript}");
    if std::env::var_os("FWASTE_E2E_RUN_ID").is_some() {
        println!("{}", frames.join("\n"));
    }
}
