//! Exercise the processes, disk format and exact, private continuation lookup together.
use super::{evaluator_file, fresh, lines, mark_table, mode, req, sealer};
use fwaste_core::ids::CurveId;
use fwaste_core::money::{Ccy, ObjectiveConvention, PriceLevel, ValueBoundary};
use fwaste_core::time::Date;
use fwaste_sealer::SealerError;
use fwaste_sealer::store::{MARKS, SealedStore};
use fwaste_wire::envelope::Envelope;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::sync::Barrier;

fn hash(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

#[test]
fn the_sealer_steps_run_from_an_empty_directory_and_log_both_faults() {
    let s = fresh("e2e-marks");
    let out = std::process::Command::new("timeout")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args([
            "-k",
            "10",
            "300",
            "python3",
            "-I",
            "-B",
            "tests/e2e/gate-seal-01/marks.py",
        ])
        .arg(s.root.join("work"))
        .args([
            "--sealer",
            env!("CARGO_BIN_EXE_fwaste-sealer"),
            "--sealer-only",
        ])
        .env_remove("FWASTE_E2E_CAPTURE")
        .env("FWASTE_E2E_RUN_ID", "local-bd020")
        .output()
        .unwrap();
    let log = String::from_utf8(out.stdout).unwrap();
    println!("\n{log}");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let rows: Vec<Value> = log
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let steps = [
        "init",
        "draw",
        "retry-draw",
        "seed",
        "seal",
        "retry-seal",
        "replay",
        "wrong-pin",
        "bad-copy",
    ];
    assert_eq!(rows.len(), steps.len());
    for (row, name) in rows.iter().zip(steps) {
        assert_eq!(row["log"], "ADR-VER-04");
        assert_eq!(row["run_id"], "local-bd020");
        assert_eq!(row["gate"], "GATE-SEAL-01");
        assert_eq!(row["bead"], "BD-020");
        assert_eq!(row["step"], name);
        if matches!(name, "wrong-pin" | "bad-copy") {
            assert_eq!(row["exit_code"], 8);
            assert_eq!(row["refusal_codes"], json!(["FWASTE-REF-605"]));
        } else {
            assert_eq!(row["exit_code"], 0);
            assert_eq!(row["refusal_codes"], json!([]));
        }
    }
}

fn objective() -> ObjectiveConvention {
    let date = Date::new(2026, 1, 1).unwrap();
    ObjectiveConvention {
        ccy: Ccy::new("USD").unwrap(),
        level: PriceLevel::Real { base_year: 2026 },
        price_date: date,
        valued_at: date,
        boundary: ValueBoundary::Enterprise,
        curve: CurveId::new("curve-1").unwrap(),
    }
}

fn replay(store: &Path, bundle: &Path, pin: &str) -> (Value, i32) {
    sealer(&[
        "replay-marks",
        "--store",
        store.to_str().unwrap(),
        "--bundle",
        bundle.to_str().unwrap(),
        "--receipt",
        pin,
    ])
}

fn mismatch(store: &Path, bundle: &Path, pin: &str) {
    let (r, code) = replay(store, bundle, pin);
    assert_eq!(code, 8, "{r}");
    let env: Envelope = serde_json::from_value(r.clone()).unwrap();
    env.check().unwrap();
    assert_eq!(r["refusals"][0]["code"], "FWASTE-REF-605");
    assert_eq!(
        r["next_actions"][0]["argv"],
        json!([
            "fwaste-verify",
            "bundle",
            std::path::absolute(bundle).unwrap()
        ])
    );
    assert!(r["result"].is_null());
    for secret in [
        "9007199254740993",
        &req(3),
        &req(7),
        "liability_tail",
        "curve-1",
    ] {
        assert!(!r.to_string().contains(secret));
    }
}

#[test]
fn replay_publishes_only_the_commitment_and_values_only_the_original_support() {
    let s = fresh("joint");
    let st = SealedStore::init(&s.store).unwrap();
    let block = st.draw("fl-1", &req(1)).unwrap();
    let mut doc = mark_table(&block);
    let file = s.root.join("table.json");
    let out = s.root.join("public receipt");
    evaluator_file(&file, &doc);
    let seal = || {
        sealer(&[
            "seal-marks",
            "--store",
            s.store.to_str().unwrap(),
            "--input",
            file.to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
        ])
    };
    let (r, code) = seal();
    assert_eq!(code, 0, "{r}");
    let receipt = fs::read(out.join("marks.json")).unwrap();
    let private_dir = s.store.join(MARKS);
    let private = private_dir.join("sb-fl-1-0.json");
    for (path, want) in [(&private_dir, 0o700), (&private, 0o600)] {
        assert_eq!(
            fs::metadata(path).unwrap().permissions().mode() & 0o777,
            want
        );
    }
    let bytes = fs::read(&private).unwrap();
    let pin = hash(&receipt);
    assert_eq!(
        r,
        json!({"ok":true,"block":"sb-fl-1-0","receipt_digest":pin})
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&receipt).unwrap(),
        json!({
            "format":"fwaste.mark_receipt.v1","block":block,"table_digest":hash(&bytes)
        })
    );
    assert_eq!(fs::read_dir(&out).unwrap().count(), 2);
    assert_eq!(
        fs::read_to_string(out.join("MANIFEST.sha256")).unwrap(),
        format!("{:x}  marks.json\n", Sha256::digest(&receipt))
    );
    assert_eq!(replay(&s.store, &out, &pin), (r.clone(), 0));
    doc["rows"].as_array_mut().unwrap().reverse();
    evaluator_file(&file, &doc);
    assert_eq!(seal(), (r, 0), "row order must not change the receipt");
    let copy = s.root.join("new receipt");
    let retry = st.seal_marks(&file, &copy).unwrap();
    let (opened, table) = SealedStore::open(&s.store)
        .unwrap()
        .replay_marks(&copy, &pin)
        .unwrap();
    assert_eq!(retry, opened);
    assert_eq!(fs::read(&private).unwrap(), bytes);
    assert_eq!(lines(&s.store), 1);
    let pv = |o: &ObjectiveConvention, en, ev, st, be| {
        table.lookup(o, &req(en), &req(ev), &req(st), &req(be))
    };
    let o = objective();
    let amount = pv(&o, 5, 6, 3, 4).unwrap();
    assert_eq!(amount.amount.micros, 9_007_199_254_740_993);
    o.admit(&amount).unwrap();
    assert_eq!(pv(&o, 5, 6, 3, 7).unwrap().amount.micros, -148);
    for (env, eval, state, belief) in [
        (9, 6, 3, 4),
        (5, 9, 3, 4),
        (5, 6, 9, 4),
        (5, 6, 3, 9),
        (5, 6, 4, 3),
    ] {
        assert!(pv(&o, env, eval, state, belief).is_none());
    }
    let later = Date::new(2027, 1, 1).unwrap();
    for changed in [
        ObjectiveConvention {
            ccy: Ccy::new("CAD").unwrap(),
            ..o.clone()
        },
        ObjectiveConvention {
            level: PriceLevel::Nominal,
            ..o.clone()
        },
        ObjectiveConvention {
            level: PriceLevel::Real { base_year: 2025 },
            ..o.clone()
        },
        ObjectiveConvention {
            curve: CurveId::new("other").unwrap(),
            ..o.clone()
        },
        ObjectiveConvention {
            price_date: later,
            ..o.clone()
        },
        ObjectiveConvention {
            valued_at: later,
            ..o.clone()
        },
        ObjectiveConvention {
            boundary: ValueBoundary::Equity,
            ..o.clone()
        },
    ] {
        assert!(pv(&changed, 5, 6, 3, 4).is_none());
    }
}

#[test]
fn invalid_or_uncommitted_valuations_cannot_occupy_a_block() {
    let s = fresh("bad-marks");
    let st = SealedStore::init(&s.store).unwrap();
    let block = st.draw("fl-1", &req(1)).unwrap();
    let other = st.draw("fl-1", &req(2)).unwrap();
    let table = mark_table(&block);
    let file = s.root.join("table.json");
    let out = s.root.join("receipt");
    let reject = || {
        let err = st.seal_marks(&file, &out).unwrap_err();
        assert_eq!(err.exit(), 2, "{err}");
        assert!(!err.to_string().contains("9007199254740993"));
        assert!(!err.to_string().contains(&req(2)));
        assert!(!out.exists() && !s.store.join(MARKS).exists());
    };
    for (path, replacement) in [
        ("/format", json!("other")),
        ("/block/request", json!(other.request)),
        ("/block/index", json!(1)),
        ("/block/commitment", json!(other.commitment)),
        ("/block/family", json!("../elsewhere")),
        ("/reference_environment", json!("")),
        ("/evaluator", json!("untagged")),
        ("/rows", json!([])),
        ("/rows/0", table["rows"][1].clone()),
        ("/rows/0/state", json!("x")),
        ("/rows/0/belief", json!(null)),
        ("/objective/curve", json!("?")),
        ("/objective/currency", json!("usd")),
        ("/objective/price_date", json!("2026-02-29")),
        ("/objective/level", json!({"kind":"real","base_year":0})),
        (
            "/objective/level",
            json!({"kind":"nominal","base_year":2026}),
        ),
        ("/objective/boundary", json!("profit")),
        ("/rows/0/joint_micros", json!(-148)),
        ("/rows/0/joint_micros", json!("-148.0")),
        ("/rows/0/joint_micros", json!("-147")),
        ("/rows/0/allocation_micros/interaction", json!("0")),
        (
            "/rows/0/allocation_micros/airspace",
            json!(i128::MAX.to_string()),
        ),
        ("/rows/1/allocation_micros/liability_tail", json!("-650.1")),
    ] {
        let mut bad = table.clone();
        *bad.pointer_mut(path).unwrap() = replacement;
        evaluator_file(&file, &bad);
        reject();
    }
    let mut extra = table.clone();
    extra["rows"][0]["flow_charge"] = json!("100");
    evaluator_file(&file, &extra);
    reject();
    let mut missing = table.clone();
    missing["rows"][1]["allocation_micros"]
        .as_object_mut()
        .unwrap()
        .remove("interaction");
    evaluator_file(&file, &missing);
    reject();
    fs::write(
        &file,
        table
            .to_string()
            .replacen('{', r#"{"format":"fwaste.terminal_marks.v1","#, 1),
    )
    .unwrap();
    reject();
    evaluator_file(&file, &table);
    let link = s.root.join("link");
    symlink(&file, &link).unwrap();
    assert!(st.seal_marks(&link, &out).is_err());
    mode(&file, 0o644);
    assert!(matches!(
        st.seal_marks(&file, &out),
        Err(SealerError::Exposed { .. })
    ));
    mode(&file, 0o600);
    assert!(st.seal_marks(&file, &s.store.join("public")).is_err());
    assert!(!s.store.join(MARKS).exists());
    st.seal_marks(&file, &out).unwrap();
}

#[test]
fn a_receipt_name_that_looks_like_a_slot_keeps_the_replay_refusal() {
    let s = fresh("named-receipt");
    let st = SealedStore::init(&s.store).unwrap();
    let block = st.draw("fl-1", &req(1)).unwrap();
    let file = s.root.join("table.json");
    evaluator_file(&file, &mark_table(&block));
    let out = s.root.join("landfill <west>");
    let pin = st.seal_marks(&file, &out).unwrap().receipt_digest;
    let original = fs::read(out.join("marks.json")).unwrap();
    let (refused, code) = replay(&s.store, &out, &req(2));
    assert_eq!(code, 8);
    let env: Envelope = serde_json::from_value(refused.clone()).unwrap();
    env.check().unwrap();
    assert_eq!(refused["exit"], 8);
    assert_eq!(refused["refusals"][0]["code"], "FWASTE-REF-605");
    assert!(refused["result"].is_null());
    let next = &refused["refusals"][0]["next"];
    assert_eq!(refused["next_actions"], json!([next]));
    assert_eq!(next["kind"], "human");
    assert_eq!(next["argv"], json!([]));
    let why = next["why"].as_str().unwrap();
    assert!(why.contains("fwaste-verify bundle") && why.contains("receipt digest"));
    assert!(!refused.to_string().contains("9007199254740993"));

    let (checked, status) = replay(&s.store, &out, &pin);
    assert_eq!(status, 0);
    assert_eq!(checked["receipt_digest"], pin);
    assert_eq!(fs::read(out.join("marks.json")).unwrap(), original);
}

#[test]
fn altered_table_receipt_and_rehashed_substitutions_refuse_with_a_real_bundle_path() {
    let s = fresh("changed-marks");
    let st = SealedStore::init(&s.store).unwrap();
    let first = st.draw("fl-1", &req(1)).unwrap();
    let second = st.draw("fl-1", &req(2)).unwrap();
    let file = s.root.join("table");
    let a = s.root.join("a");
    let b = s.root.join("b");
    evaluator_file(&file, &mark_table(&first));
    let pin = st.seal_marks(&file, &a).unwrap().receipt_digest;
    evaluator_file(&file, &mark_table(&second));
    let next = st.seal_marks(&file, &b).unwrap().receipt_digest;
    assert_ne!(pin, next);
    mismatch(&s.store, &a, &next);
    mismatch(&s.store, &b, &pin);
    let foreign = s.root.join("other");
    SealedStore::init(&foreign)
        .unwrap()
        .draw("fl-1", &req(1))
        .unwrap();
    mismatch(&foreign, &a, &pin);
    let linked = s.root.join("linked");
    symlink(&a, &linked).unwrap();
    mismatch(&s.store, &linked, &pin);
    let private = s.store.join(MARKS).join("sb-fl-1-0.json");
    let original = fs::read(&private).unwrap();
    mode(&private, 0o644);
    mismatch(&s.store, &a, &pin);
    mode(&private, 0o600);
    let mut internal: Value = serde_json::from_slice(&original).unwrap();
    let mut receipt: Value =
        serde_json::from_slice(&fs::read(a.join("marks.json")).unwrap()).unwrap();
    let substitute = |target: &Path, doc: &Value| {
        let bytes = serde_json::to_vec(doc).unwrap();
        fs::write(target.join("marks.json"), &bytes).unwrap();
        fs::write(
            target.join("MANIFEST.sha256"),
            format!("{:x}  marks.json\n", Sha256::digest(&bytes)),
        )
        .unwrap();
        hash(&bytes)
    };
    internal["salt"] = json!("0".repeat(64));
    let forged = serde_json::to_vec(&internal).unwrap();
    fs::write(&private, &forged).unwrap();
    mismatch(&s.store, &a, &pin);
    receipt["table_digest"] = json!(hash(&forged));
    let altered_pin = substitute(&a, &receipt);
    mismatch(&s.store, &a, &pin);
    // Even with a newly computed receipt pin the sealer must derive the salt from the draw.
    mismatch(&s.store, &a, &altered_pin);
    receipt["table_digest"] = json!(hash(&original));
    assert_eq!(substitute(&a, &receipt), pin);
    fs::write(&private, original).unwrap();
    assert_eq!(replay(&s.store, &a, &pin).1, 0);
    fs::write(a.join("MANIFEST.sha256"), b"").unwrap();
    mismatch(&s.store, &a, &pin);
    fs::write(b.join("unlisted"), b"extra").unwrap();
    mismatch(&s.store, &b, &next);
}

#[test]
fn competing_imports_cannot_replace_a_valuation_or_export_the_losing_version() {
    let s = fresh("race");
    let st = SealedStore::init(&s.store).unwrap();
    let block = st.draw("family", &req(1)).unwrap();
    let mut doc = mark_table(&block);
    doc["objective"]["level"] = json!({"kind":"nominal"});
    let inputs = [s.root.join("v1"), s.root.join("v2")];
    evaluator_file(&inputs[0], &doc);
    doc["evaluator"] = json!(req(8));
    evaluator_file(&inputs[1], &doc);
    let start = Barrier::new(6);
    let runs = std::thread::scope(|scope| {
        let tasks: Vec<_> = (0..6)
            .map(|i| {
                let store = SealedStore::open(&s.store).unwrap();
                let path = &inputs[i % 2];
                let out = s.root.join(format!("bundle-{i}"));
                let ready = &start;
                scope.spawn(move || {
                    ready.wait();
                    let result = store.seal_marks(path, &out);
                    (i % 2, out, result)
                })
            })
            .collect();
        tasks
            .into_iter()
            .map(|t| t.join().unwrap())
            .collect::<Vec<_>>()
    });
    let (winner, reference) = runs
        .iter()
        .find_map(|(choice, _, r)| r.as_ref().ok().map(|p| (*choice, p)))
        .unwrap();
    for (which, path, result) in &runs {
        if *which == winner {
            assert_eq!(result.as_ref().unwrap(), reference);
            let (_, table) = st.replay_marks(path, &reference.receipt_digest).unwrap();
            let nominal = ObjectiveConvention {
                level: PriceLevel::Nominal,
                ..objective()
            };
            for (i, evaluator) in [6, 8].into_iter().enumerate() {
                assert_eq!(
                    table
                        .lookup(&nominal, &req(5), &req(evaluator), &req(3), &req(7))
                        .is_some(),
                    i == winner
                );
            }
        } else {
            assert!(matches!(result, Err(SealerError::Conflict(_))));
            assert!(!path.exists());
        }
    }
    assert_eq!(fs::read_dir(s.store.join(MARKS)).unwrap().count(), 1);
    assert_eq!(lines(&s.store), 1);
}
