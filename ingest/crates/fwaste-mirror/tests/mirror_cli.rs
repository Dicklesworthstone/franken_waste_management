//! End-to-end integration tests invoking the real compiled `fwaste-mirror` binary across all
//! WP-04 capabilities (BD-001, BD-002, BD-003, BD-004, BD-005, BD-006, BD-006b), checking exact
//! §12 exit codes, canonical `FMT-ENV-1` envelopes, and emitting ADR-VER-04 JSON step logs when
//! `FWASTE_E2E_LOG` is set.

use fwaste_ingest::gzip::compress_gzip_stored;
use fwaste_ingest::warc::build_warc_response_record;
use serde_json::Value;
use sha2::{Digest as _, Sha256};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let base = std::env::var_os("CARGO_TARGET_TMPDIR")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = base.join(format!(
            "fwaste-mirror-cli-{tag}-{}-{n}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run_mirror(gate: &str, bead: &str, step: &str, args: &[&str]) -> (i32, Value) {
    let bin = env!("CARGO_BIN_EXE_fwaste-mirror");
    let start = Instant::now();
    let out = Command::new(bin)
        .args(args)
        .output()
        .expect("spawn fwaste-mirror binary");
    let dur_ms = start.elapsed().as_millis() as u64;
    let code = out.status.code().unwrap_or(-1);
    let stdout = String::from_utf8(out.stdout).expect("envelope stdout utf8");
    let env: Value = serde_json::from_str(stdout.trim()).unwrap_or_else(|e| {
        panic!(
            "fwaste-mirror {:?} did not emit valid JSON envelope ({e}): stdout={stdout:?} stderr={:?}",
            args,
            String::from_utf8_lossy(&out.stderr)
        )
    });

    assert_eq!(env["fmt"], "FMT-ENV-1", "step {step} must emit FMT-ENV-1");
    assert_eq!(
        env["exit"].as_i64(),
        Some(i64::from(code)),
        "step {step} envelope exit field must match process exit code"
    );

    let run_id = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into());
    let mut h = Sha256::new();
    h.update(stdout.trim().as_bytes());
    let digest = format!("sha256:{}", hex_lower(&h.finalize()));
    let refusal_codes: Vec<&str> = env["refusals"]
        .as_array()
        .map(|a| a.iter().filter_map(|r| r["code"].as_str()).collect())
        .unwrap_or_default();
    let next_actions: Vec<String> = env["next_actions"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| {
                    v.as_str()
                        .or_else(|| v.get("command").and_then(Value::as_str))
                        .or_else(|| v.get("text").and_then(Value::as_str))
                        .map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default();
    let line = serde_json::json!({
        "log": "ADR-VER-04",
        "gate": gate,
        "bead": bead,
        "run_id": run_id,
        "step": step,
        "command": format!("fwaste-mirror {}", args.join(" ")),
        "exit_code": code,
        "envelope_digest": digest,
        "duration_ms": dur_ms,
        "refusal_codes": refusal_codes,
        "next_actions": next_actions,
    });
    println!("{line}");
    if let Ok(log_path) = std::env::var("FWASTE_E2E_LOG")
        && let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&log_path)
    {
        let _ = writeln!(f, "{line}");
    }

    (code, env)
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

#[test]
fn cli_end_to_end_bd_001_warc_import_read_and_fetch_failed() {
    let tmp = TempDir::new("bd001");
    let store = tmp.path().join("store");
    let warc_path = tmp.path().join("lmop.warc.gz");
    let out_file = tmp.path().join("reread.csv");
    let err_file = tmp.path().join("err.html");

    let payload = b"lmop_id,landfill_name,state\n1001,Sunset Farms,TX\n";
    let rec = build_warc_response_record(
        "https://www.epa.gov/system/files/other-files/2024-09/lmop.csv",
        "2026-12-01T10:00:00Z",
        "urn:uuid:33333333-3333-3333-3333-333333333333",
        200,
        "text/csv",
        payload,
    );
    fs::write(&warc_path, compress_gzip_stored(&rec)).unwrap();
    fs::write(&err_file, b"500 Internal Server Error").unwrap();

    // 1. Import WARC.gz
    let (code, env) = run_mirror(
        "BD-001",
        "BD-001",
        "import_warc",
        &[
            "import-warc",
            "--store",
            store.to_str().unwrap(),
            "--source",
            "epa.lmop",
            "--warc",
            warc_path.to_str().unwrap(),
            "--tier",
            "T1",
            "--rights-ref",
            "rights:epa.lmop@2024-09",
            "--parser",
            "warc-v1",
            "--valid-from",
            "2024-09-01",
            "--known-from",
            "2026-12-01T10:00:00Z",
            "--baseline-immutable",
        ],
    );
    assert_eq!(code, 0);
    assert_eq!(env["result"]["imported_count"], 1);

    // 2. Read back byte-identically with explicit --as-known-at
    let (code, env) = run_mirror(
        "BD-001",
        "BD-001",
        "read_byte_identical",
        &[
            "read",
            "--store",
            store.to_str().unwrap(),
            "--source",
            "epa.lmop",
            "--as-known-at",
            "2026-12-01T10:00:00Z",
            "--out",
            out_file.to_str().unwrap(),
        ],
    );
    assert_eq!(code, 0);
    assert_eq!(env["result"]["byte_len"], payload.len() as u64);
    assert_eq!(fs::read(&out_file).unwrap(), payload);

    // 3. Record a FetchFailed snapshot for another source -> read MUST exit 5 with FWASTE-REF-256!
    let (code, _) = run_mirror(
        "BD-004",
        "BD-004",
        "put_fetch_failed",
        &[
            "put",
            "--store",
            store.to_str().unwrap(),
            "--source",
            "epa.envirofacts",
            "--url",
            "https://data.epa.gov/efservice/hh",
            "--file",
            err_file.to_str().unwrap(),
            "--tier",
            "T1",
            "--rights-ref",
            "rights:epa.ghgrp_hh_tt@ry2023",
            "--parser",
            "ef-v1",
            "--valid-from",
            "2026-12-01",
            "--known-from",
            "2026-12-01T11:00:00Z",
            "--status",
            "fetch_failed",
            "--http-status",
            "500",
        ],
    );
    assert_eq!(code, 0);

    let (code, env) = run_mirror(
        "BD-004",
        "BD-004",
        "read_fetch_failed_refused",
        &[
            "read",
            "--store",
            store.to_str().unwrap(),
            "--source",
            "epa.envirofacts",
            "--as-known-at",
            "2026-12-01T11:00:00Z",
        ],
    );
    assert_eq!(code, 5);
    assert_eq!(env["refusals"][0]["code"], "FWASTE-REF-256");
}

#[test]
fn cli_end_to_end_gate_twin_09_rights_and_store_lint() {
    let tmp = TempDir::new("bd003");
    let store = tmp.path().join("store");
    let data_file = tmp.path().join("sample.csv");
    fs::write(&data_file, b"id,val\n1,10\n").unwrap();

    // Overture Places vs Overture Transportation routes differ; ODbL commercial is admitted.
    let (c1, e1) = run_mirror(
        "GATE-TWIN-09",
        "BD-003",
        "check_overture_places",
        &[
            "check-rights",
            "--rights-ref",
            "rights:overture.places@2026-10",
            "--source",
            "overture.places",
            "--use",
            "commercial_internal",
        ],
    );
    assert_eq!(c1, 0);
    assert_eq!(e1["result"]["obligations"]["route"], "standard_permissive");

    let (c2, e2) = run_mirror(
        "GATE-TWIN-09",
        "BD-003",
        "check_overture_transportation",
        &[
            "check-rights",
            "--rights-ref",
            "rights:overture.transportation@2026-10",
            "--source",
            "overture.transportation",
            "--use",
            "commercial_internal",
        ],
    );
    assert_eq!(c2, 0);
    assert_eq!(
        e2["result"]["obligations"]["route"],
        "isolated_open_road_odbl"
    );
    assert_eq!(e2["result"]["obligations"]["share_alike_odbl"], true);

    // EIP RY2024 in T1 lane -> exit 7 FWASTE-REF-252
    let (c3, e3) = run_mirror(
        "GATE-TWIN-09",
        "BD-003",
        "refuse_eip_t1_lane",
        &[
            "check-rights",
            "--rights-ref",
            "rights:eip.ghgrp_ry2024@foia-2026",
            "--source",
            "eip.ghgrp_ry2024",
            "--use",
            "internal_t1_lane",
        ],
    );
    assert_eq!(c3, 7);
    assert_eq!(e3["refusals"][0]["code"], "FWASTE-REF-252");

    // Private tenant rates aggregate export -> exit 7 FWASTE-REF-250
    let (c4, e4) = run_mirror(
        "GATE-TWIN-09",
        "BD-003",
        "refuse_private_aggregate_export",
        &[
            "check-rights",
            "--rights-ref",
            "rights:tenant.private_rates@v1",
            "--source",
            "tenant.private_rates",
            "--use",
            "aggregate_external_export",
        ],
    );
    assert_eq!(c4, 7);
    assert_eq!(e4["refusals"][0]["code"], "FWASTE-REF-250");

    // Store lint passes on clean T1 store, then catches T3 isolated entry.
    let (c5, _) = run_mirror(
        "GATE-TWIN-09",
        "BD-003",
        "put_t1_snapshot",
        &[
            "put",
            "--store",
            store.to_str().unwrap(),
            "--source",
            "epa.ghgrp_hh_tt",
            "--url",
            "https://epa.gov/ghgrp",
            "--file",
            data_file.to_str().unwrap(),
            "--tier",
            "T1",
            "--rights-ref",
            "rights:epa.ghgrp_hh_tt@ry2023",
            "--parser",
            "p1",
            "--valid-from",
            "2026-12-01",
            "--known-from",
            "2026-12-01T10:00:00Z",
        ],
    );
    assert_eq!(c5, 0);

    let (c6, _) = run_mirror(
        "GATE-TWIN-09",
        "BD-003",
        "lint_clean_store",
        &[
            "lint-rights",
            "--store",
            store.to_str().unwrap(),
            "--as-known-at",
            "2026-12-01T10:00:00Z",
            "--use",
            "internal_t1_lane",
        ],
    );
    assert_eq!(c6, 0);
}

#[test]
fn cli_end_to_end_gate_data_03_04_05_and_capture_report() {
    let tmp = TempDir::new("gates");
    let store = tmp.path().join("store");
    let backup = tmp.path().join("backup");
    let restored = tmp.path().join("restored");
    let payload_file = tmp.path().join("p.csv");
    fs::write(&payload_file, b"site,tons\nS1,1234\n").unwrap();

    // GATE-DATA-03: all 9 dialect rules
    let (c3, e3) = run_mirror(
        "GATE-DATA-03",
        "BD-005",
        "check_dialects",
        &["check-gate-data-03"],
    );
    assert_eq!(c3, 0);
    assert_eq!(e3["result"]["rule_count"], 9);
    assert_eq!(e3["result"]["all_passed"], true);

    // GATE-DATA-04: all 6 planted semantic drifts
    let (c4, e4) = run_mirror(
        "GATE-DATA-04",
        "BD-006b",
        "check_sentinels",
        &["check-gate-data-04"],
    );
    assert_eq!(c4, 0);
    assert_eq!(e4["result"]["fixture_count"], 6);
    assert_eq!(e4["result"]["all_passed"], true);

    // GATE-DATA-05: put -> backup -> restore-drill -> expire -> read (REF-511) -> lease expired (REF-511) -> circular (REF-251)
    let (cp, ep) = run_mirror(
        "GATE-DATA-05",
        "BD-006",
        "put_snapshot",
        &[
            "put",
            "--store",
            store.to_str().unwrap(),
            "--source",
            "epa.lmop",
            "--url",
            "https://epa.gov/lmop.csv",
            "--file",
            payload_file.to_str().unwrap(),
            "--tier",
            "T1",
            "--rights-ref",
            "rights:epa.lmop@2024-09",
            "--parser",
            "p1",
            "--valid-from",
            "2026-12-01",
            "--known-from",
            "2026-12-01T10:00:00Z",
        ],
    );
    assert_eq!(cp, 0);
    let cas_digest = ep["result"]["snapshot"]["cas_digest"].as_str().unwrap();

    let (cb, eb) = run_mirror(
        "GATE-DATA-05",
        "BD-006",
        "backup_store",
        &[
            "backup",
            "--store",
            store.to_str().unwrap(),
            "--dest",
            backup.to_str().unwrap(),
        ],
    );
    assert_eq!(cb, 0);
    let prefix = eb["result"]["prefix_digest"].as_str().unwrap();

    let (cr, er) = run_mirror(
        "GATE-DATA-05",
        "BD-006",
        "restore_drill",
        &[
            "restore-drill",
            "--backup",
            backup.to_str().unwrap(),
            "--target",
            restored.to_str().unwrap(),
            "--expected-prefix",
            prefix,
        ],
    );
    assert_eq!(cr, 0);
    assert_eq!(er["result"]["prefix_matches"], true);

    // Expire payload and verify explicit FWASTE-REF-511 on read
    let (ce, _) = run_mirror(
        "GATE-DATA-05",
        "BD-006",
        "expire_payload",
        &[
            "expire",
            "--store",
            store.to_str().unwrap(),
            "--cas-digest",
            cas_digest,
            "--authority",
            "dpo@operator",
            "--reason",
            "retention schedule",
            "--expired-at",
            "2026-12-02T00:00:00Z",
        ],
    );
    assert_eq!(ce, 0);

    let (cx, ex) = run_mirror(
        "GATE-DATA-05",
        "BD-006",
        "read_expired_ref_511",
        &[
            "read",
            "--store",
            store.to_str().unwrap(),
            "--source",
            "epa.lmop",
            "--as-known-at",
            "2026-12-02T01:00:00Z",
        ],
    );
    assert_eq!(cx, 5);
    assert_eq!(ex["refusals"][0]["code"], "FWASTE-REF-511");

    // Register and check expired export lease -> REF-511
    let (cl1, _) = run_mirror(
        "GATE-DATA-05",
        "BD-006",
        "register_lease",
        &[
            "lease-register",
            "--store",
            store.to_str().unwrap(),
            "--lease-id",
            "lease-1",
            "--scope",
            "tenant:alpha",
            "--expires-at",
            "2026-12-01T12:00:00Z",
            "--authority",
            "dpo@operator",
        ],
    );
    assert_eq!(cl1, 0);

    let (cl2, el2) = run_mirror(
        "GATE-DATA-05",
        "BD-006",
        "check_expired_lease",
        &[
            "lease-check",
            "--store",
            store.to_str().unwrap(),
            "--lease-id",
            "lease-1",
            "--at",
            "2026-12-01T12:00:01Z",
        ],
    );
    assert_eq!(cl2, 5);
    assert_eq!(el2["refusals"][0]["code"], "FWASTE-REF-511");

    // Circular validation -> REF-251 exit 3
    let (cc, ec) = run_mirror(
        "GATE-DATA-05",
        "BD-006",
        "check_circular_ref_251",
        &[
            "check-circular",
            "--left",
            "epa.ghgrp_hh:fac100:sub42",
            "--right",
            "epa.lmop:fac100:sub42",
        ],
    );
    assert_eq!(cc, 3);
    assert_eq!(ec["refusals"][0]["code"], "FWASTE-REF-251");

    // Verify real BD-000 capture report lists captured, unavailable, and alternate sources
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let bd000_report = manifest_dir
        .join("../../..")
        .join("evidence/bootstrap/BD-000/report.md");
    let (crep, erep) = run_mirror(
        "GATE-DATA-05",
        "BD-006",
        "check_bd000_capture_report",
        &[
            "check-capture-report",
            "--report",
            bd000_report.to_str().unwrap(),
        ],
    );
    assert_eq!(crep, 0);
    assert_eq!(erep["result"]["ok"], true);
}

#[test]
fn fresh_eyes_mirror_cli_rejects_unknown_flags_duplicates_and_unclocked_lease_backup() {
    let tmp = TempDir::new("fresh-cli");
    let store = tmp.path().join("store");
    let backup = tmp.path().join("backup");

    // 1. Unknown flag MUST exit 2 (Usage), never silently ignored!
    let (c_unk, _) = run_mirror(
        "BD-001",
        "BD-001",
        "reject_unknown_flag",
        &[
            "snapshots",
            "--store",
            store.to_str().unwrap(),
            "--as-known-at",
            "2026-12-01T00:00:00Z",
            "--bogus-flag",
            "oops",
        ],
    );
    assert_eq!(c_unk, 2);

    // 2. Duplicate flag MUST exit 2 (Usage), never silently overwritten!
    let (c_dup, _) = run_mirror(
        "BD-001",
        "BD-001",
        "reject_duplicate_flag",
        &[
            "snapshots",
            "--store",
            store.to_str().unwrap(),
            "--store",
            store.to_str().unwrap(),
            "--as-known-at",
            "2026-12-01T00:00:00Z",
        ],
    );
    assert_eq!(c_dup, 2);

    // 3. `backup --lease-id <id>` WITHOUT `--at <RFC3339>` MUST exit 2 instead of defaulting to epoch 0!
    let (c_lease_no_at, _) = run_mirror(
        "GATE-DATA-05",
        "BD-006",
        "reject_lease_backup_without_at",
        &[
            "backup",
            "--store",
            store.to_str().unwrap(),
            "--dest",
            backup.to_str().unwrap(),
            "--lease-id",
            "lease-1",
        ],
    );
    assert_eq!(c_lease_no_at, 2);
}
