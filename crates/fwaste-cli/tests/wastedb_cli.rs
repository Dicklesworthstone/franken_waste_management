//! Real-binary CLI integration tests for all 7 M0 `fwaste wastedb …` verbs wired to `fwaste_core::wastedb`
//! (`BD-050`, `BD-055`, `GATE-MAT-03`).

use fwaste_wire::envelope::Envelope;
use fwaste_wire::schema::{envelope_schema, validate};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn run_fwaste(step: &str, cwd: &Path, args: &[&str]) -> (i32, Envelope, Value) {
    let started = Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_fwaste"))
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("run fwaste");
    let exit = out.status.code().unwrap_or(-1);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        text.lines().count(),
        1,
        "{step}: stdout not 1 line: {text}\nstderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let env = Envelope::<Value>::decode(out.stdout.trim_ascii_end())
        .unwrap_or_else(|e| panic!("{step}: invalid FMT-ENV-1 ({e:?}): {text}"));
    assert_eq!(exit, i32::from(env.exit.code()), "{step}: exit mismatch");
    let value: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        validate(&envelope_schema(), &value),
        Vec::<String>::new(),
        "{step}: envelope schema mismatch: {value}"
    );
    println!(
        "{}",
        json!({
            "log": "ADR-VER-04",
            "gate": "GATE-MAT-03",
            "bead": "BD-055",
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
            "step": step,
            "command": format!("fwaste {}", args.join(" ")),
            "exit_code": exit,
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(&out.stdout)),
            "duration_ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            "refusal_codes": env.refusals.iter().map(|r| r.code.clone()).collect::<Vec<_>>(),
            "next_actions": env.next_actions.iter().map(|n| json!({"kind": n.kind, "argv": n.argv})).collect::<Vec<_>>(),
        })
    );
    (exit, env, value)
}

#[test]
fn all_seven_m0_wastedb_verbs_run_live_against_real_w0_packs() {
    let root = repo_root();

    let (c1, _, v1) = run_fwaste("wastedb-pack", &root, &["wastedb", "pack"]);
    assert_eq!(c1, 0);
    assert_eq!(v1["result"]["pack_files"].as_array().unwrap().len(), 5);
    let digest = v1["result"]["bundle_digest"].as_str().unwrap().to_string();

    let (c2, _, v2) = run_fwaste("wastedb-parity", &root, &["wastedb", "parity"]);
    assert_eq!(c2, 0);
    assert_eq!(v2["result"]["deterministic"], json!(true));
    assert_eq!(v2["result"]["bundle_digest"], json!(digest));

    let (c3, _, v3) = run_fwaste(
        "wastedb-bundle-check",
        &root,
        &["wastedb", "bundle", "check"],
    );
    assert_eq!(c3, 0);
    assert_eq!(v3["result"]["binding_verified"], json!(true));
    assert_eq!(v3["result"]["within_sidecar_cap"], json!(true));

    let (c4, _, v4) = run_fwaste(
        "wastedb-sidecar-share",
        &root,
        &["wastedb", "sidecar-share"],
    );
    assert_eq!(c4, 0);
    assert_eq!(v4["result"]["within_cap"], json!(true));
    assert!(v4["result"]["sidecar_share_bps"].as_u64().unwrap() <= 4000);

    let (c5, _, v5) = run_fwaste("wastedb-links", &root, &["wastedb", "links"]);
    assert_eq!(c5, 0);
    assert_eq!(v5["result"]["prices_in_packs"], json!(0));
    assert!(v5["result"]["link_count"].as_u64().unwrap() >= 3);

    let (c6, _, v6) = run_fwaste("wastedb-query-catalog", &root, &["wastedb", "query"]);
    assert_eq!(c6, 0);
    assert!(v6["result"]["claim_count"].as_u64().unwrap() >= 60);

    let (c7, _, v7) = run_fwaste(
        "wastedb-query-closure",
        &root,
        &["wastedb", "query", "--closure"],
    );
    assert_eq!(c7, 0);
    assert_eq!(v7["result"]["closure_groups"][0]["exact_sum"], json!("1"));
    assert_eq!(
        v7["result"]["mrf_paper_removal_oracle"]["recovered_paper_kg"],
        json!("1386")
    );
    assert_eq!(
        v7["result"]["mrf_paper_removal_oracle"]["residual_total_kg"],
        json!("8614")
    );

    let (c8, _, v8) = run_fwaste(
        "wastedb-upstream-diff",
        &root,
        &["wastedb", "upstream-diff"],
    );
    assert_eq!(c8, 0);
    assert_eq!(v8["result"]["clean"], json!(true));
    assert_eq!(v8["result"]["json_manifests_found"], json!(0));
}
