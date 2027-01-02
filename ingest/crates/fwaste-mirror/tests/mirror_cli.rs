//! End-to-end integration tests invoking the real compiled `fwaste-mirror` binary across all
//! WP-04 capabilities (BD-001, BD-002, BD-003, BD-004, BD-005, BD-006, BD-006b), checking exact
//! §12 exit codes, canonical `FMT-ENV-1` envelopes, and emitting ADR-VER-04 JSON step logs when
//! `FWASTE_E2E_LOG` is set.

use fwaste_ingest::gzip::compress_gzip_stored;
use fwaste_ingest::warc::build_warc_response_record;
use fwaste_wire::envelope::Envelope;
use serde_json::Value;
use sha2::{Digest as _, Sha256};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

static COUNTER: AtomicU64 = AtomicU64::new(0);

#[path = "../../../../tests/e2e/bd-037/fixture.rs"]
mod fixture;

#[test]
fn cumulative_checks_every_row_and_the_original_extraction() {
    let tmp = TempDir::new("paired-hh");
    let hist = tmp.path().join("history.json");
    let annual = tmp.path().join("annual.json");
    let site = "site:ghgrp-1000176";
    let invoke = |step: &str, label: &str, extra: &[&str]| {
        let mut args = vec![
            "twin-cumulative",
            "--site",
            label,
            "--hist",
            hist.to_str().unwrap(),
            "--annual",
            annual.to_str().unwrap(),
        ];
        args.extend_from_slice(extra);
        run_mirror("GATE-TWIN-07", "BD-041", step, &args)
    };
    let write = |file: &Path, id: &str, table: &str, year: u16, amount: &str| {
        let bytes = serde_json::to_vec(&serde_json::json!([{
            "facility_id":id, "year":year, "tons":amount, "method":"HH-1", "table":table,
            "reporting_vintage":2023, "t3_isolated":false
        }]))
        .unwrap();
        fs::write(file, &bytes).unwrap();
        bytes
    };
    let refused = |(code, env): (i32, Value)| {
        assert_eq!(code, 4);
        assert!(env["result"]["w_tons"].is_null());
        assert_eq!(env["refusals"][0]["code"], "FWASTE-REF-257");
        assert_eq!(
            env["next_actions"][0]["argv"],
            serde_json::json!(["fwaste", "source", "drift", "epa.ghgrp_hh_tt"])
        );
    };
    // Planted amounts. At capacity 100, swapping annual tables exchanges
    // +10 and -30 while conserving total mass and the count below zero.
    for (id, amount, other, swapped, total) in [
        ("1000176", "10", "1004993", "50", "90.000000"),
        ("1004993", "50", "1000176", "10", "130.000000"),
    ] {
        let label = format!("site:ghgrp-{id}");
        write(&hist, id, "historic", 2022, "80");
        write(&annual, id, "annual", 2023, amount);
        let (code, env) = invoke(&format!("hh-matched-{id}"), &label, &[]);
        assert_eq!(code, 0);
        assert_eq!(env["result"]["w_tons"]["lo"], total);
        assert_eq!(env["result"]["w_tons"]["hi"], total);
        assert_eq!(env["result"]["coverage"]["facility_id"], id);
        write(&annual, other, "annual", 2023, swapped);
        refused(invoke(&format!("hh-swapped-{id}"), &label, &[]));
    }
    let h = write(&hist, "1000176", "historic", 2022, "80");
    let a = write(&annual, "1000176", "annual", 2023, "10");
    let pin = format!(
        "{:x}",
        Sha256::digest([h.as_slice(), &[0], a.as_slice()].concat())
    );
    let guarded = ["--require-through", "2023", "--rows-sha256", pin.as_str()];
    assert_eq!(invoke("hh-original", site, &guarded).0, 0);
    refused(invoke("hh-wrong-label", "site:ghgrp-1004993", &guarded));
    fs::write(&hist, b"[]").unwrap();
    refused(invoke("hh-lost-prefix", site, &guarded));
    let (code, env) = invoke(
        "hh-started-in-release",
        site,
        &["--require-through", "2023"],
    );
    assert_eq!(code, 0);
    assert_eq!(env["result"]["coverage"]["first_reported_year"], 2023);
    write(&hist, "1000176", "historic", 2021, "80");
    refused(invoke("hh-gap", site, &["--require-through", "2023"]));
    let (code, env) = invoke("hh-gap-diagnostic", site, &[]);
    assert_eq!(code, 0);
    assert_eq!(
        env["result"]["coverage"]["missing_years"],
        serde_json::json!([2022])
    );
}

#[test]
fn source_catalog_handoff() {
    use fixture::*;
    let root = TempDir::new("handoff");
    let out = root.path().join("catalog");
    let file = root.path().join("input");
    let run = |step: &str, args: &[&str]| {
        run_mirror_in("GATE-SURF-01", "BD-037", step, args, Some(root.path()))
    };
    for (src, day, valid, status, parser, body) in ROWS {
        fs::write(&file, body).unwrap();
        let (code, result) = run(
            &format!("put-{day}"),
            &[
                "put",
                "--store",
                "store",
                "--source",
                src,
                "--url",
                URL,
                "--file",
                "input",
                "--tier",
                if src == PUBLIC { "T1" } else { "T3" },
                "--rights-ref",
                if src == PUBLIC {
                    PUBLIC_REF
                } else {
                    ISOLATED_REF
                },
                "--parser",
                parser,
                "--status",
                status,
                "--valid-from",
                &format!("2026-01-{valid:02}"),
                "--known-from",
                &format!("2026-01-{day:02}T12:00:00Z"),
                "--provenance",
                "private notes",
            ],
        );
        assert_eq!(code, 0, "{result}");
    }
    let export = [
        "export-catalog",
        "--store",
        "store",
        "--as-known-at",
        CUT,
        "--out",
        "catalog",
    ];
    let (code, result) = run("publish", &export);
    assert_eq!(code, 0, "{result}");
    fwaste_wire::envelope::Envelope::<Value>::decode(&serde_json::to_vec(&result).unwrap())
        .unwrap();
    let (catalog, rights) = expected();
    let bytes = fs::read(out.join("catalog.json")).unwrap();
    let grants = fs::read(out.join("rights.json")).unwrap();
    assert_eq!(bytes, serde_json::to_vec(&catalog).unwrap());
    assert_eq!(grants, serde_json::to_vec(&rights).unwrap());
    assert_eq!(result["result"]["catalog_digest"], digest(&bytes));
    assert_eq!(result["result"]["rights_digest"], digest(&grants));
    let (code, error) = run("refuse-overwrite", &export);
    assert_eq!(code, 2);
    assert_eq!(error["as_of"], CUT);
    fwaste_wire::envelope::Envelope::<Value>::decode(&serde_json::to_vec(&error).unwrap()).unwrap();
    assert_eq!(fs::read(out.join("catalog.json")).unwrap(), bytes);
    assert_eq!(fs::read(out.join("rights.json")).unwrap(), grants);
    // Only the byte-checked synthetic pair above can reach the other worker.
    println!("BD037-FILES {}:{}", hex_lower(&bytes), hex_lower(&grants));
}

#[test]
fn catalog_refuses_borrowed_rights_and_damaged_content_before_writing() {
    use fixture::{CUT, PUBLIC, PUBLIC_REF, URL};
    let run = |step: &str, args: &[&str]| run_mirror("GATE-SURF-01", "BD-037", step, args);
    let dir = TempDir::new("refuse-catalog");
    let file = dir.path().join("page");
    fs::write(&file, "fixture").unwrap();
    let dest = dir.path().join("unpublished");
    for (name, source, tier, rights_ref, expected) in [
        ("wrong-source", "epa.lmop", "T1", PUBLIC_REF, 250),
        ("wrong-tier", PUBLIC, "T3", PUBLIC_REF, 250),
        (
            "unknown",
            PUBLIC,
            "T1",
            "rights:epa.ghgrp_hh_tt@unknown",
            250,
        ),
        (
            "private",
            "tenant.private_rates",
            "T4",
            "rights:tenant.private_rates@v1",
            250,
        ),
        ("damaged", PUBLIC, "T1", PUBLIC_REF, 530),
    ] {
        let store = dir.path().join(name);
        let root = store.to_str().unwrap();
        let (code, receipt) = run(
            &format!("put-{name}"),
            &[
                "put",
                "--store",
                root,
                "--source",
                source,
                "--url",
                URL,
                "--file",
                file.to_str().unwrap(),
                "--tier",
                tier,
                "--rights-ref",
                rights_ref,
                "--parser",
                "v1",
                "--valid-from",
                "2026-01-01",
                "--known-from",
                CUT,
            ],
        );
        assert_eq!(code, 0, "{receipt}");
        if name == "damaged" {
            let hex = receipt["result"]["snapshot"]["cas_digest"]
                .as_str()
                .unwrap()
                .strip_prefix("sha256:")
                .unwrap();
            let path = store.join("cas/objects").join(&hex[..2]).join(&hex[2..]);
            assert_eq!(fs::read(&path).unwrap(), b"fixture");
            fs::write(&path, "damaged").unwrap();
        }
        let (code, error) = run(
            name,
            &[
                "export-catalog",
                "--store",
                root,
                "--source",
                source,
                "--as-known-at",
                CUT,
                "--out",
                dest.to_str().unwrap(),
            ],
        );
        assert_eq!(code, if expected == 250 { 7 } else { 8 }, "{error}");
        assert_eq!(
            error["refusals"][0]["code"],
            format!("FWASTE-REF-{expected}")
        );
        assert_eq!(error["as_of"], CUT);
        assert!(error["result"].is_null());
        if expected == 250 {
            let refusal = &error["refusals"][0];
            assert_eq!(
                refusal["evidence"],
                serde_json::json!([format!("source={source}")])
            );
            assert_eq!(refusal["next"]["kind"], "human");
            assert!(
                refusal["next"]["why"]
                    .as_str()
                    .unwrap()
                    .contains("fwaste-mirror lint-rights")
            );
            assert_eq!(refusal["next"], error["next_actions"][0]);
        }
        assert!(!dest.exists());
    }
}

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
    run_mirror_in(gate, bead, step, args, None)
}

fn run_mirror_in(
    gate: &str,
    bead: &str,
    step: &str,
    args: &[&str],
    dir: Option<&Path>,
) -> (i32, Value) {
    let bin = env!("CARGO_BIN_EXE_fwaste-mirror");
    let mut command = Command::new(bin);
    if let Some(path) = dir {
        command.current_dir(path);
    }
    let start = Instant::now();
    let out = command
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

    let reply = Envelope::<Value>::decode(stdout.as_bytes())
        .unwrap_or_else(|error| panic!("{step}: invalid FMT-ENV-1 reply: {error}"));
    let mut expected = reply.to_canonical_bytes().unwrap();
    expected.push(b'\n');
    assert_eq!(
        stdout.as_bytes(),
        expected,
        "{step} must be canonical JSON plus one LF"
    );
    if reply.result.is_some() {
        assert_eq!(env["result"]["kind"], "report", "missing report at {step}");
    }
    assert_eq!(env["fmt"], "FMT-ENV-1", "step {step} must emit FMT-ENV-1");
    assert_eq!(
        env["exit"].as_i64(),
        Some(i64::from(code)),
        "step {step} envelope exit field must match process exit code"
    );
    // No failure is a dead end: each says what to do next.
    let steps = env["next_actions"].as_array().unwrap();
    assert!(
        code == 0 || steps.iter().any(|n| !n["why"].as_str().unwrap().is_empty()),
        "step {step} failed with no next action: {env}"
    );

    let run_id = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into());
    let mut h = Sha256::new();
    let handoff = bead == "BD-037" && dir.is_some();
    if bead == "BD-003"
        || (bead == "BD-005" && step.starts_with("swis-"))
        || handoff
        || (bead == "BD-140a" && dir.is_some())
    {
        assert!(
            out.stderr.is_empty(),
            "{step}: unexpected mirror diagnostics"
        );
        h.update(stdout.as_bytes());
        println!(
            "{}-OUTPUT {step} {}",
            bead.replace('-', ""),
            hex_lower(stdout.as_bytes())
        );
    } else {
        h.update(stdout.trim().as_bytes());
    }
    let digest = format!("sha256:{}", hex_lower(&h.finalize()));
    let refusal_codes: Vec<&str> = env["refusals"]
        .as_array()
        .map(|a| a.iter().filter_map(|r| r["code"].as_str()).collect())
        .unwrap_or_default();
    let next_actions: Vec<Value> = env["next_actions"].as_array().cloned().unwrap_or_default();
    let words = if handoff {
        args.iter()
            .map(|&arg| match arg {
                fixture::URL | "private notes" => format!("'{arg}'"),
                _ => arg.to_owned(),
            })
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        args.join(" ")
    };
    let mut line = serde_json::json!({
        "log": "ADR-VER-04",
        "gate": gate,
        "bead": bead,
        "run_id": run_id,
        "step": step,
        "command": format!("fwaste-mirror {words}"),
        "exit_code": code,
        "envelope_digest": digest,
        "duration_ms": dur_ms,
        "refusal_codes": refusal_codes,
        "next_actions": next_actions,
    });
    if gate == "GATE-FIELD-02" && bead == "BD-136" {
        line["evidence"] = env.clone();
    }
    println!("{line}");
    if let Ok(log_path) = std::env::var("FWASTE_E2E_LOG")
        && let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&log_path)
    {
        let _ = writeln!(f, "{line}");
    }

    (code, env)
}

#[test]
fn mirror_errors_are_readable_even_when_the_input_is_not_a_verb() {
    let run = |args: &[&str], code: i32| {
        let out = Command::new(env!("CARGO_BIN_EXE_fwaste-mirror"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(code));
        let env = Envelope::<Value>::decode(&out.stdout).unwrap();
        assert_eq!(i32::from(env.exit.code()), code);
        env
    };
    let help = run(&["--help"], 0);
    assert_eq!(help.verb, "mirror.help");
    assert_eq!(help.as_of, "2026-12-02T00:00:00Z");
    assert_eq!(help.result.unwrap()["kind"], "report");
    for args in [&[][..], &["."], &["bad verb"], &["e\u{301}"]] {
        let usage = run(args, 2);
        assert_eq!(usage.verb, "mirror");
        assert!(usage.next_actions[0].argv.is_empty());
        assert!(usage.next_actions[0].why.contains("fwaste-mirror help"));
        assert!(usage.result.unwrap()["error"].is_string());
    }
    let missing = run(&["read"], 2);
    assert_eq!(missing.verb, "mirror.read");
    assert!(!missing.next_actions.is_empty());
}

#[test]
fn invalid_results_never_publish_a_success_status() {
    let (_, mut env) = fwaste_mirror::dispatch(&["help".into()]);
    for invalid in [
        serde_json::json!(1_u64 << 53),
        serde_json::json!("e\u{301}"),
    ] {
        env.result.as_mut().unwrap()["diagnostic"] = invalid;
        let (exit, bytes) = fwaste_mirror::encode_envelope(&env);
        let refused = Envelope::<Value>::decode(&bytes).unwrap();
        assert_eq!(refused.exit, exit);
        assert_eq!(exit.code(), 8);
        assert_eq!(refused.refusals[0].code, "FWASTE-REF-531");
        assert!(refused.result.is_none());
        assert!(refused.next_actions[0].why.contains("before retrying"));
    }
}

#[cfg(unix)]
#[test]
fn non_utf8_arguments_never_reach_the_store() {
    use std::os::unix::ffi::OsStrExt;
    let out = Command::new(env!("CARGO_BIN_EXE_fwaste-mirror"))
        .args(["put", "--store"])
        .arg(std::ffi::OsStr::from_bytes(&[0xff]))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let env = Envelope::<Value>::decode(&out.stdout).unwrap();
    assert_eq!(env.verb, "mirror");
    assert!(
        env.result.unwrap()["error"]
            .as_str()
            .unwrap()
            .contains("UTF-8")
    );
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
fn cli_end_to_end_bd_001_exact_page_and_replay() {
    let tmp = TempDir::new("bd001-pages");
    let dir = tmp.path().join("store");
    let store = dir.to_str().unwrap();
    let warc = tmp.path().join("pages.warc.gz");
    let out = tmp.path().join("page.csv");
    let cut = "2026-12-01T10:00:00Z";
    let source = "epa.ghgrp_hh_tt";
    let run = |step: &str, args: &[&str]| run_mirror("BD-001", "BD-001", step, args);
    let first = b"id,tonnes\n1,20\n";
    let second = b"id,tonnes\n2,30\n";
    let mut archive = Vec::new();
    for (page, payload) in [(1, first), (2, second)] {
        archive.extend(compress_gzip_stored(&build_warc_response_record(
            &format!("https://example.org/page/{page}"),
            cut,
            &format!("urn:page:{page}"),
            200,
            "text/csv",
            payload,
        )));
    }
    let hash = format!("{:x}", Sha256::digest(&archive));
    fs::write(&warc, archive).unwrap();

    // Independently reproduce the address used by tools/week1_capture/stage.py.
    let address = |payload: &[u8]| {
        let mut hasher = Sha256::new();
        hasher.update(b"fwaste\0mirror_snapshot\0v1\0");
        hasher.update(payload);
        let hex = hex_lower(&hasher.finalize());
        let object = dir.join("cas/objects").join(&hex[..2]).join(&hex[2..]);
        fs::create_dir_all(object.parent().unwrap()).unwrap();
        (hex, object)
    };
    let (hex, object) = address(first);
    let (_, other) = address(second);
    fs::write(&object, first).unwrap();
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt;
    #[cfg(unix)]
    let inode = object.metadata().unwrap().ino();

    let import = [
        "import-warc",
        "--store",
        store,
        "--source",
        source,
        "--warc",
        warc.to_str().unwrap(),
        "--tier",
        "T1",
        "--rights-ref",
        "rights:epa.ghgrp_hh_tt@ry2023",
        "--parser",
        "warc-v1",
        "--valid-from",
        "2026-12-01",
        "--known-from",
        cut,
        "--baseline-immutable",
        "--staged-sha256",
        &hash,
        "--expected-responses",
        "2",
    ];
    let (code, missing) = run("missing_staged_page", &import);
    assert_eq!(code, 8, "{missing}");
    assert_eq!(missing["refusals"][0]["code"], "FWASTE-REF-530");
    assert!(!other.exists());
    assert!(!dir.join("snapshots.jsonl").exists());
    fs::write(&other, second).unwrap();
    let wrong_hash = "0".repeat(64);
    for (step, flag, value, refusal) in [
        (
            "wrong_pin",
            "--staged-sha256",
            wrong_hash.as_str(),
            "FWASTE-REF-530",
        ),
        (
            "short_inventory",
            "--expected-responses",
            "3",
            "FWASTE-REF-531",
        ),
    ] {
        let mut bad = import;
        let i = bad.iter().position(|&x| x == flag).unwrap();
        bad[i + 1] = value;
        let (code, err) = run(step, &bad);
        assert_eq!(code, 8, "{err}");
        assert_eq!(err["refusals"][0]["code"], refusal);
        assert!(
            err["refusals"][0]["cause"]
                .as_str()
                .unwrap()
                .contains(source)
        );
        assert!(!err["next_actions"].as_array().unwrap().is_empty());
    }
    let (code, empty) = run(
        "unpublished_pages",
        &[
            "snapshots",
            "--store",
            store,
            "--source",
            source,
            "--as-known-at",
            cut,
        ],
    );
    assert_eq!(code, 0);
    assert_eq!(empty["result"]["count"], 0);
    let (code, env) = run("import_pages", &import);
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["verb"], "mirror.import-warc");
    assert_eq!(env["as_of"], "2026-12-01T00:00:00Z");
    assert_eq!(env["result"]["report"]["warc_sha256"], hash);
    let ids = env["result"]["report"]["snapshot_ids"].as_array().unwrap();
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1]);
    let id = ids[0].as_str().unwrap();
    let (code, replay) = run("replay_pages", &import);
    assert_eq!(code, 0, "{replay}");
    assert_eq!(replay["result"], env["result"]);
    #[cfg(unix)]
    assert_eq!(object.metadata().unwrap().ino(), inode);
    let (code, latest) = run(
        "latest_page",
        &[
            "read",
            "--store",
            store,
            "--source",
            source,
            "--as-known-at",
            cut,
        ],
    );
    assert_eq!(code, 0);
    assert_eq!(latest["verb"], "mirror.read");
    assert_eq!(latest["as_of"], "2026-12-01T00:00:00Z");
    assert_eq!(latest["result"]["as_known_at"], cut);
    assert_eq!(latest["result"]["snapshot"]["id"], ids[1]);
    let read = |step: &str, src: &str, at: &str, selected: &str, extra: &[&str]| {
        let mut args = vec![
            "read",
            "--store",
            store,
            "--source",
            src,
            "--as-known-at",
            at,
            "--snapshot-id",
            selected,
            "--out",
            out.to_str().unwrap(),
        ];
        args.extend_from_slice(extra);
        run(step, &args)
    };
    for (step, src, at, selected) in [
        ("foreign_page", "epa.other", cut, id),
        ("future_page", source, "2026-12-01T09:59:59Z", id),
        ("unknown_page", source, cut, "snap:missing"),
    ] {
        let (code, env) = read(step, src, at, selected, &[]);
        assert_eq!(code, 5, "{env}");
        assert_eq!(env["refusals"][0]["code"], "FWASTE-REF-253");
        assert_eq!(env["next_actions"][0]["argv"][3], src);
        assert!(!out.exists());
    }
    let (code, stale) = read(
        "stale_page",
        source,
        cut,
        id,
        &["--max-age-days", "1", "--as-of", "2026-12-03"],
    );
    assert_eq!(code, 4);
    assert_eq!(stale["refusals"][0]["code"], "FWASTE-REF-231");
    assert!(!out.exists());
    let (code, page) = read("exact_page", source, cut, id, &[]);
    assert_eq!(code, 0, "{page}");
    assert_eq!(page["result"]["snapshot"]["id"], id);
    assert_eq!(
        page["result"]["snapshot"]["cas_digest"],
        format!("sha256:{hex}")
    );
    assert_eq!(fs::read(&out).unwrap(), first);

    let (code, _) = read(
        "existing_output",
        source,
        cut,
        ids[1].as_str().unwrap(),
        &[],
    );
    assert_eq!(code, 2);
    assert_eq!(fs::read(&out).unwrap(), first);

    fs::write(&object, b"truncated").unwrap();
    for (code, env) in [
        read("damaged_page", source, cut, id, &[]),
        run("damaged_replay", &import),
    ] {
        assert_eq!(code, 8, "{env}");
        assert_eq!(env["refusals"][0]["code"], "FWASTE-REF-530");
    }
    assert_eq!(fs::read(&out).unwrap(), first);
    assert_eq!(fs::read(object).unwrap(), b"truncated");
}

#[test]
fn cli_keeps_two_retrieval_days_at_a_single_release_cut() {
    let temp = TempDir::new("two-days");
    let mut archive = Vec::new();
    let observed = ["2026-12-30T23:59:59Z", "2026-12-31T00:00:01Z"];
    for (i, instant) in observed.iter().enumerate() {
        let record = build_warc_response_record(
            &format!("https://example.org/part-{i}"),
            instant,
            &format!("urn:uuid:00000000-0000-0000-0000-{i:012}"),
            200,
            "text/plain",
            b"counts",
        );
        archive.extend(compress_gzip_stored(&record));
    }
    fs::write(temp.path().join("input.warc.gz"), archive).unwrap();
    let run = |step: &str, args: &[&str]| {
        run_mirror_in("GATE-DATA-01", "BD-002", step, args, Some(temp.path()))
    };
    let publish = |step: &str, at: &str| {
        run(
            step,
            &[
                "import-warc",
                "--store",
                "store",
                "--warc",
                "input.warc.gz",
                "--source",
                "epa.ghgrp_hh_tt",
                "--tier",
                "T1",
                "--rights-ref",
                "holding",
                "--parser",
                "http",
                "--valid-from",
                "2026-12-30",
                "--known-from",
                at,
                "--retrieval-days",
            ],
        )
    };
    let early = "2026-12-31T00:00:00Z";
    let cut = "2026-12-31T00:00:02Z";
    let (status, failure) = publish("late-response", early);
    assert_eq!(status, 8, "{failure}");
    assert_eq!(failure["refusals"][0]["code"], "FWASTE-REF-531");
    let snapshots = |step: &str, at: &str| {
        let (status, env) = run(
            step,
            &["snapshots", "--store", "store", "--as-known-at", at],
        );
        assert_eq!(status, 0, "{env}");
        env["result"]["snapshots"].as_array().unwrap().clone()
    };
    assert!(snapshots("before-repair", cut).is_empty());
    let (status, success) = publish("arrival", cut);
    assert_eq!(status, 0, "{success}");
    assert_eq!(success["result"]["imported_count"], 2);
    assert_eq!(publish("repeat", cut), (0, success));
    assert!(snapshots("earlier-day", early).is_empty());
    let rows = snapshots("both-days", cut);
    assert_eq!(rows.len(), 2);
    for (row, at) in rows.iter().zip(observed) {
        assert_eq!(row["known_from"], cut);
        assert_eq!(row["retrieval_time"], at);
        assert_eq!(row["valid_from"], &at[..10]);
    }
}

#[test]
fn cli_end_to_end_bd_140a_holdout_tables() {
    let tmp = TempDir::new("holdout-table");
    let root = tmp.path();
    // Synthetic counts. Include a facility with zero reported years and
    // another whose own projection differs from the calculated column.
    let table = "facility_name,remaining_capacity_cy,capacity_used_cy,facility_years,egle_years\n\
        C,48,4,12,12\n\"A, North\",\"1,250\",100,8,13\nB,10,101,0,0\nTOTAL,\"1,308\",205,,\n";
    let nc = "permit_id,site_name,county,fiscal_year,annual_tons_st,remaining_tons_st,posted_tip_usd_per_st,owner_name\n\
        P1,North,Fair,FY2024,124,128,$44,X\nP1,North,Fair,FY2025,\"1,230.50\",322,$0.00,X\n\
        P2,East,Fair,FY2025,4.25,0.75,N/A,Y\n";
    fs::write(root.join("table.csv"), table).unwrap();
    fs::write(
        root.join("altered.csv"),
        table.replace("100,8,13", "100,7,13"),
    )
    .unwrap();
    fs::write(root.join("nc.csv"), nc).unwrap();
    fs::write(root.join("bad.csv"), nc.replace("322", "$322")).unwrap();
    let invoke = |name: &str, args: &[&str]| {
        let mut words = args.to_vec();
        words.extend([
            "--source-snapshot",
            "snap:survey",
            "--valid-from",
            "2026-03-11",
            "--known-from",
            "2026-12-02T00:00:00Z",
        ]);
        run_mirror_in("GATE-TWIN-01", "BD-140a", name, &words, Some(root))
    };
    let mi = |name: &str, path: &str| {
        invoke(
            name,
            &[
                "twin-parse-mi",
                "--mi-table",
                path,
                "--fiscal-year",
                "2025",
                "--rows-sha256",
                "f27ea12af626cfa26b7cd9ea625a734bdc9adff8a87a95e2cbd5032c0a5fdd4b",
            ],
        )
    };
    let (status, original) = mi("mi-table", "table.csv");
    assert_eq!(status, 0, "{original}");
    let result = &original["result"];
    assert_eq!(result["pin_checked"], true);
    assert_eq!(result["holdout_provenance_verified"], false);
    assert_eq!(result["table"]["total_remaining_cy"], 1308);
    assert_eq!(result["table"]["total_used_cy"], 205);
    assert_eq!(result["table"]["differing_projections"], 1);
    let (status, failed) = mi("mi-changed", "altered.csv");
    assert_eq!(status, 4);
    assert_eq!(failed["refusals"][0]["code"], "FWASTE-REF-257");
    assert_eq!(failed["next_actions"][0], failed["refusals"][0]["next"]);
    let (status, restored) = mi("mi-recovered", "table.csv");
    assert_eq!(status, 0);
    assert_eq!(restored, original);
    for (name, args) in [
        (
            "mi-choice",
            &[
                "twin-parse-mi",
                "--mi-table",
                "table.csv",
                "--mi-egle",
                "nc.csv",
            ][..],
        ),
        ("mi-no-year", &["twin-parse-mi", "--mi-table", "table.csv"]),
        (
            "nc-other-state",
            &["twin-parse-nc", "--mi-egle", "table.csv"],
        ),
        (
            "nc-fiscal-year",
            &[
                "twin-parse-nc",
                "--nc-deq",
                "nc.csv",
                "--fiscal-year",
                "2025",
            ],
        ),
    ] {
        assert_eq!(invoke(name, args).0, 2, "{name}");
    }
    let ok = [
        "twin-parse-nc",
        "--nc-deq",
        "nc.csv",
        "--as-of",
        "2026-03-12",
        "--max-age-days",
        "1",
    ];
    let (status, survey) = invoke("nc-survey", &ok);
    assert_eq!(status, 0, "{survey}");
    let result = &survey["result"];
    assert_eq!(result["posted_fees_are_paid_prices"], false);
    assert_eq!(result["summary"]["fiscal_year"], 2025);
    assert_eq!(result["summary"]["permit_count"], 2);
    assert_eq!(result["summary"]["total_annual_tons_st"], "1234.75");
    assert_eq!(result["summary"]["total_remaining_tons_st"], "322.75");
    assert_eq!(result["summary"]["permits_with_posted_tip"], 1);
    assert_eq!(result["records"][1]["posted_tip_usd_per_st"], "0.00");
    assert!(result["records"][2].get("posted_tip_usd_per_st").is_none());
    let (status, bad) = invoke("nc-wrong-unit", &["twin-parse-nc", "--nc-deq", "bad.csv"]);
    assert_eq!(status, 4);
    assert_eq!(bad["refusals"][0]["code"], "FWASTE-REF-254");
    let mut stale = ok;
    stale[4] = "2026-03-13";
    let (status, old) = invoke("nc-stale", &stale);
    assert_eq!(status, 4);
    assert_eq!(old["refusals"][0]["code"], "FWASTE-REF-231");
    assert_eq!(old["next_actions"][0]["argv"][3], "nc.deq_solid_waste");
    assert_eq!(invoke("nc-recovered", &ok), (0, survey));

    // These cases run through the installed command. A missing or invalid
    // file cannot mask an impossible cut. No private path enters a refusal.
    let dated = |name: &str, args: &[&str], known: &str, expected: i32, code: &str| {
        let mut words = args.to_vec();
        words.extend(["--known-from", known]);
        let (exit, answer) = run_mirror_in("GATE-TWIN-01", "BD-140a", name, &words, Some(root));
        assert_eq!(exit, expected, "{name}: {answer}");
        assert_eq!(answer["as_of"], known);
        if expected != 0 {
            assert!(answer["result"].is_null());
            assert_eq!(answer["refusals"][0]["code"], code);
            assert_eq!(answer["refusals"][0]["next"], answer["next_actions"][0]);
            assert!(!answer.to_string().contains("unavailable.csv"));
        }
        answer
    };
    let release = [
        "twin-parse-mi",
        "--mi-table",
        "table.csv",
        "--fiscal-year",
        "2025",
        "--source-snapshot",
        "snap:survey",
        "--valid-from",
        "2026-03-11",
        "--rows-sha256",
        "f27ea12af626cfa26b7cd9ea625a734bdc9adff8a87a95e2cbd5032c0a5fdd4b",
    ];
    let early = "2026-03-10T23:59:59Z";
    let midnight = "2026-03-11T00:00:00Z";
    dated("mi-early", &release, early, 3, "FWASTE-REF-208");
    let mut previous = release.to_vec();
    previous.extend(["--as-of", "2026-03-10", "--max-age-days", "1"]);
    let hidden = dated("mi-not-valid", &previous, midnight, 5, "FWASTE-REF-253");
    assert_eq!(hidden["next_actions"][0]["argv"][3], "mi.rswl");
    let mut tagged = release;
    tagged[6] = "mi.rswl:FY2025:table4";
    tagged[8] = "2026-03-10";
    dated("mi-moved-date", &tagged, early, 4, "FWASTE-REF-257");
    tagged[8] = "2026-03-11";
    tagged[4] = "2024";
    dated("mi-moved-year", &tagged, midnight, 4, "FWASTE-REF-257");
    let mut missing = release;
    missing[2] = "unavailable.csv";
    dated("mi-missing", &missing, midnight, 5, "FWASTE-REF-253");
    fs::write(root.join("invalid.csv"), [0xfe, 0xff]).unwrap();
    missing[2] = "invalid.csv";
    dated("mi-encoding", &missing, midnight, 4, "FWASTE-REF-254");
    let first = dated("mi-release", &release, midnight, 0, "");
    assert_eq!(first["result"]["table"], original["result"]["table"]);
    assert_eq!(first["result"]["as_known_at"], midnight);
    let mut nc = [
        "twin-parse-nc",
        "--nc-deq",
        "unavailable.csv",
        "--source-snapshot",
        "snap:survey",
        "--valid-from",
        "2026-03-11",
    ];
    dated("nc-early", &nc, early, 3, "FWASTE-REF-208");
    nc[2] = "nc.csv";
    let mut on_time = nc.to_vec();
    on_time.extend(["--as-of", "2026-03-12", "--max-age-days", "1"]);
    let nc_cut = dated("nc-release", &on_time, midnight, 0, "");
    assert_eq!(
        nc_cut["result"]["summary"]["total_remaining_tons_st"],
        "322.75"
    );
    assert_eq!(nc_cut["result"]["posted_fees_are_paid_prices"], false);
    assert_eq!(dated("mi-release-replay", &release, midnight, 0, ""), first);
}

#[test]
fn compare_pairs_reports_the_original_verdict_and_200_integer_triples() {
    let markets = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tests/e2e/bd-227/markets.json"
    );
    let run = |step: &str, extra: &[&str]| {
        let mut args = vec!["twin-f3-eval", "--markets", markets];
        args.extend_from_slice(extra);
        run_mirror("GATE-TWIN-01", "BD-229", step, &args)
    };
    let (status, mut original) = run("original", &[]);
    assert_eq!(status, 0);
    assert_eq!(original["result"]["kind"], "report");
    let result = original["result"].as_object_mut().unwrap();
    result.remove("kind");
    assert!(!result.contains_key("draws"));
    let (status, comparison) = run("compare", &["--compare-pairs"]);
    assert_eq!(status, 0);
    assert_eq!(comparison["result"]["report"], original["result"]);
    assert_eq!(comparison["result"]["diagnostic_only"], true);
    let trace: Vec<[u8; 3]> =
        serde_json::from_value(comparison["result"]["draws"].clone()).unwrap();
    assert_eq!(trace.len(), 200);
    assert_eq!(
        hex_lower(&Sha256::digest(trace.as_flattened())),
        "8caa2809ed8c87491431b09d97d2b655817c1968352fcfbb9faddb55f72f4c1a"
    );
    let (status, invalid) = run("duplicate-flag", &["--compare-pairs", "--compare-pairs"]);
    assert_eq!(status, 2);
    assert!(!invalid["next_actions"].as_array().unwrap().is_empty());
    assert_eq!(run("recover", &["--compare-pairs"]), (0, comparison));
}

#[test]
fn compare_policies_preserves_the_registered_outcome_under_input_permutation() {
    let tmp = TempDir::new("f3-policies");
    let bytes = include_bytes!("../../../../tests/e2e/bd-227/markets.json");
    let mut markets: Vec<Value> = serde_json::from_slice(bytes).unwrap();
    let call = |step: &str, file: &str, options: &[&str]| {
        let mut args = vec!["twin-f3-eval", "--markets", file];
        args.extend_from_slice(options);
        run_mirror_in("GATE-TWIN-01", "BD-233", step, &args, Some(tmp.path()))
    };
    fs::write(tmp.path().join("markets.json"), bytes).unwrap();
    let mode = ["--compare-policies"];
    let (status, original) = call("both", "markets.json", &mode);
    assert_eq!(status, 0, "{original}");
    let result = &original["result"];
    assert_eq!(result["publication_authorized"], false);
    assert_eq!(result["diagnostic_only"], true);
    assert_eq!(
        result["markets_sha256"],
        format!("sha256:{:x}", Sha256::digest(bytes))
    );
    let v = &result["comparison"];
    assert_eq!(
        v["report"]["gate_outcome"]["outcome"],
        "kill_twin_cap_triggered"
    );
    assert_eq!(v["sensitivity_outcome"]["outcome"], "failed_cap_no_kill");
    assert_eq!(
        v["supported_outputs"]["01"],
        serde_json::json!(["catalogue", "state_one_method_sets", "scarcity_ranking"])
    );
    assert_eq!(
        v["supported_outputs"]["11"],
        serde_json::json!(["catalogue", "state_one_method_sets"])
    );
    let (status, prior) = call("pair-evidence", "markets.json", &["--compare-pairs"]);
    assert_eq!(status, 0);
    for key in ["draws", "report"] {
        assert_eq!(prior["result"][key], v[key]);
    }
    markets.reverse();
    let reordered = serde_json::to_vec(&markets).unwrap();
    fs::write(tmp.path().join("reversed.json"), &reordered).unwrap();
    let (status, other) = call("permutation", "reversed.json", &mode);
    assert_eq!(status, 0);
    assert_eq!(other["result"]["comparison"], *v);
    assert_eq!(
        other["result"]["markets_sha256"],
        format!("sha256:{:x}", Sha256::digest(&reordered))
    );
    assert_ne!(other["result"]["markets_sha256"], result["markets_sha256"]);
    for (name, extra, exit) in [
        (
            "two-modes",
            &["--compare-policies", "--compare-pairs"][..],
            2,
        ),
        (
            "duplicate",
            &["--compare-policies", "--compare-policies"][..],
            2,
        ),
        ("missing", &mode[..], 5),
    ] {
        let (status, err) = call(name, "absent.json", extra);
        assert_eq!(status, exit);
        assert!(!err["next_actions"].as_array().unwrap().is_empty());
        assert!(err["result"].get("comparison").is_none());
    }
    assert_eq!(call("restored", "markets.json", &mode), (0, original));
}

#[test]
fn cli_end_to_end_bd_227_registered_roster() {
    registered_f3_run(false);
}

#[test]
fn cli_end_to_end_bd_229_pair_comparison() {
    registered_f3_run(true);
}

fn registered_f3_run(pairs: bool) {
    let (number, count, fault, fault_name) = if pairs {
        (229, 293, 291, "altered-draw")
    } else {
        (227, 257, 255, "altered-bound")
    };
    let bead = format!("BD-{number}");
    let script = format!("tests/e2e/bd-{number}/run.sh");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let run = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local-f3".into());
    let base = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let dir = base.join(format!("bd-{number}-{}", std::process::id()));
    fs::create_dir_all(base).unwrap();
    fs::create_dir(&dir).unwrap();
    let capture = TempDir(dir);
    let output = Command::new("timeout")
        .args(["-k", "10", "780", "bash", &script, "--registered"])
        .current_dir(root)
        .env("FWASTE_E2E_RUN_ID", &run)
        .env("FWASTE_E2E_CAPTURE", capture.path())
        .env("FWASTE_MIRROR", env!("CARGO_BIN_EXE_fwaste-mirror"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let log = String::from_utf8(output.stdout).unwrap();
    assert!(log.ends_with('\n'));
    assert_eq!(log.lines().count(), count);
    assert_eq!(fs::read_dir(capture.path()).unwrap().count(), count);
    let mut names = std::collections::BTreeSet::new();
    for (i, line) in log.lines().enumerate() {
        let step: Value = serde_json::from_str(line).unwrap();
        let name = step["step"].as_str().unwrap();
        assert!(names.insert(name.to_owned()), "repeated {name}");
        assert_eq!(step["bead"], bead);
        assert_eq!(step["gate"], "GATE-TWIN-01");
        assert_eq!(step["run_id"], run);
        let exit = match i {
            246..=252 if !pairs => 2,
            _ if i == fault => 8,
            _ => 0,
        };
        assert_eq!(step["exit_code"], exit, "{name}");
        let file = format!("{:x}", Sha256::digest(name.as_bytes()));
        let frame = fs::read(capture.path().join(file)).unwrap();
        let raw = frame
            .strip_prefix(format!("{line}\n").as_bytes())
            .expect("logged capture");
        let env = Envelope::<Value>::decode(raw).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(i32::from(env.exit.code()), exit);
        assert_eq!(
            step["envelope_digest"],
            format!("sha256:{:x}", Sha256::digest(raw))
        );
        if i == fault {
            assert_eq!(name, fault_name);
            assert_eq!(env.refusals[0].code, "FWASTE-REF-531");
            if pairs {
                assert!(env.refusals[0].cause.contains("draw 17"));
            }
        }
        // The host can feed the original synthetic replies to step_log.worker_outputs
        // and fwaste-verify steps after a remote --show-output test.
        println!("{line}");
        let hex: String = raw.iter().map(|b| format!("{b:02x}")).collect();
        println!("BD{number}-OUTPUT {name} {hex}");
    }
    assert_eq!(names.len(), count);
}

#[test]
fn cli_end_to_end_bd_004_pages_at_one_cut() {
    let tmp = TempDir::new("bd004");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/e2e/bd-004/batch.py");
    let output = Command::new("timeout")
        .args(["-k", "10", "300", "python3", "-I", "-B"])
        .arg(script)
        .args(["--binary", env!("CARGO_BIN_EXE_fwaste-mirror"), "--work"])
        .arg(tmp.path().join("exercise"))
        .arg("--relay")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "bd-004: {}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    print!("{}", String::from_utf8(output.stdout).unwrap());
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
    let data_file = tmp.path().join("sample.csv");
    fs::write(&data_file, b"id,val\n1,10\n").unwrap();

    let run = |step: &str, args: &[&str]| {
        run_mirror_in("GATE-TWIN-09", "BD-003", step, args, Some(tmp.path()))
    };
    // Overture Places vs Overture Transportation routes differ; ODbL commercial is admitted.
    let (c1, e1) = run(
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

    let (c2, e2) = run(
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
    let (c3, e3) = run(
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
    let (c4, e4) = run(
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

    // An LMOP row cannot borrow GHGRP's grant even on the same tier.
    let (c5, _) = run(
        "put_t1_snapshot",
        &[
            "put",
            "--store",
            "store",
            "--source",
            "epa.ghgrp_hh_tt",
            "--url",
            "https://epa.gov/ghgrp",
            "--file",
            "sample.csv",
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

    let (c6, clean) = run(
        "lint_clean_store",
        &[
            "lint-rights",
            "--store",
            "store",
            "--as-known-at",
            "2026-12-01T10:00:00Z",
            "--use",
            "internal_t1_lane",
        ],
    );
    assert_eq!(c6, 0);
    assert_eq!(clean["result"]["snapshots_checked"], 1);
    assert_eq!(clean["result"]["findings"], serde_json::json!([]));

    for (step, source, grant, usage) in [
        (
            "refuse_crossed_theme",
            "overture.transportation",
            "rights:overture.places@2026-10",
            "commercial_internal",
        ),
        (
            "refuse_public_for_private",
            "tenant.private_rates",
            fixture::PUBLIC_REF,
            "aggregate_external_export",
        ),
        (
            "refuse_crossed_release",
            "ms.building_footprints",
            "rights:ms.global_ml_building_footprints@current-cdla2",
            "redistribute_derived_database",
        ),
    ] {
        let (code, refused) = run(
            step,
            &[
                "check-rights",
                "--source",
                source,
                "--rights-ref",
                grant,
                "--use",
                usage,
            ],
        );
        assert_eq!(code, 7);
        assert_eq!(refused["refusals"][0]["code"], "FWASTE-REF-250");
        let cause = refused["refusals"][0]["cause"].as_str().unwrap();
        assert!(cause.contains(source) && cause.contains(grant));
        assert!(refused["result"].is_null());
        assert_eq!(refused["next_actions"][0]["kind"], "human");
    }
    let earlier = "2026-12-01T10:00:00Z";
    let later = "2026-12-01T10:00:01Z";
    let (code, staged) = run(
        "stage_unmatched",
        &[
            "put",
            "--store",
            "store",
            "--source",
            "epa.lmop",
            "--url",
            "https://example.invalid/lmop",
            "--file",
            "sample.csv",
            "--tier",
            "T1",
            "--rights-ref",
            fixture::PUBLIC_REF,
            "--parser",
            "p1",
            "--valid-from",
            "2026-12-01",
            "--known-from",
            later,
        ],
    );
    assert_eq!(code, 0);
    let id = staged["result"]["snapshot"]["id"].as_str().unwrap();
    for (step, extra) in [
        ("lint_unmatched", &[][..]),
        ("lint_unmatched_for_use", &["--use", "internal_t1_lane"][..]),
    ] {
        let (code, refused) = run(
            step,
            &[
                &["lint-rights", "--store", "store", "--as-known-at", later][..],
                extra,
            ]
            .concat(),
        );
        assert_eq!(code, 7);
        assert!(refused["result"].is_null());
        let failure = &refused["refusals"][0];
        assert_eq!(failure["code"], "FWASTE-REF-250");
        let [finding] = failure["evidence"].as_array().unwrap().as_slice() else {
            panic!("expected one mismatched snapshot")
        };
        let text = finding.as_str().unwrap();
        assert!(
            text.contains(id) && text.contains("epa.lmop") && text.contains(fixture::PUBLIC_REF)
        );
        assert_eq!(failure["next"]["kind"], "human");
        assert!(
            failure["next"]["why"]
                .as_str()
                .unwrap()
                .contains("fwaste-mirror check-rights")
        );
    }
    let (code, denied) = run(
        "refuse_mixed_catalog",
        &[
            "export-catalog",
            "--store",
            "store",
            "--as-known-at",
            later,
            "--out",
            "denied",
        ],
    );
    assert_eq!(code, 7);
    assert_eq!(denied["refusals"][0]["code"], "FWASTE-REF-250");
    assert!(!tmp.path().join("denied").exists());
    let (code, repeat) = run(
        "earlier_store",
        &[
            "lint-rights",
            "--store",
            "store",
            "--as-known-at",
            earlier,
            "--use",
            "internal_t1_lane",
        ],
    );
    assert_eq!(code, 0);
    assert_eq!(repeat, clean);
}

fn check_dialects(step: &str) {
    let (code, reply) = run_mirror("GATE-DATA-03", "BD-005", step, &["check-gate-data-03"]);
    assert_eq!(code, 0);
    assert_eq!(reply["result"]["rule_count"], 9);
    assert_eq!(reply["result"]["all_passed"], true);
}

#[test]
fn cli_end_to_end_bd_005_swis_dialects() {
    check_dialects("swis-rules");
    let tmp = TempDir::new("swis");
    let dir = tmp.path();
    // Synthetic data only. Carry the source's joined field and trailing
    // comma through the real state adapter, including a corrected export.
    let header = concat!(
        "SWIS Number,Site Name,Activity,Activity Category,Activity Operational Status,County,",
        "ZIP Code.Reporting Agency Legal Name,EPA Federal RegistryID,Remaining Capacity,",
        "Remaining Capacity Date,Max Permit Capacity,Capacity UoM,Cease Operation,",
        "Cease Operation Type,Latitude,Longitude,"
    );
    let row = concat!(
        "\"test-01\",\"Example, Inc.\",\"Landfill\",\"Disposal\",\"Active\",\"Example\",",
        "\"00123\".\"Agency A.\",\"00111\",\"12.75\",\"1/31/2026\",\"20\",\"Cubic Yards\",",
        "\"12/31/2080\",\"Estimated\",\"35.123456\",\"-119.25\","
    );
    let invoke = |step: &str, text: &str| {
        fs::write(
            dir.join("activity.bin"),
            fwaste_ingest::dialects::encode_utf16le_no_bom(text),
        )
        .unwrap();
        run_mirror_in(
            "GATE-DATA-03",
            "BD-005",
            step,
            &[
                "twin-parse-ca",
                "--swis",
                "activity.bin",
                "--source-snapshot",
                "snap:example",
                "--valid-from",
                "2026-12-01",
                "--known-from",
                "2026-12-02T00:00:00Z",
            ],
            Some(dir),
        )
    };
    let original = format!("{header}\r\n{row}\r\n");
    let (code, reply) = invoke("swis-joined", &original);
    assert_eq!(code, 0, "{reply}");
    let record = &reply["result"]["swis_records"][0];
    assert_eq!(record["header_shift_repaired"], true);
    assert_eq!(record["frs_id"], "00111");
    assert_eq!(record["remaining_capacity_cy"], "12.75");
    assert_eq!(record["measured_on"], "2026-01-31");
    let normal = row.replace("\".\"", "\",\"");
    for (step, bad) in [
        (
            "swis-misplaced",
            format!("{header}\n{}", normal.replacen("\",\"", "\".\"", 1)),
        ),
        (
            "swis-duplicate",
            format!("{header}Remaining Capacity,\n{row}\"0\","),
        ),
    ] {
        let (code, err) = invoke(step, &bad);
        assert_eq!(code, 4);
        assert!(err["result"].is_null());
        assert_eq!(err["refusals"][0]["code"], "FWASTE-REF-254");
        let next = &err["next_actions"][0];
        assert_eq!(next, &err["refusals"][0]["next"]);
        assert_eq!(next["kind"], "human");
        assert!(next["why"].as_str().unwrap().contains("twin-parse-ca"));
    }
    let corrected = format!(
        "{}\n{normal}\n",
        header.replace("Code.Reporting", "Code,Reporting")
    );
    let (code, mut final_reply) = invoke("swis-corrected", &corrected);
    assert_eq!(code, 0);
    let flag = &mut final_reply["result"]["swis_records"][0]["header_shift_repaired"];
    assert_eq!(*flag, false);
    *flag = true.into();
    assert_eq!(final_reply, reply);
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
    check_dialects("check_dialects");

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
    assert_eq!(ep["result"]["prefix_digest"], prefix);
    let manifest = eb["result"]["manifest_digest"].as_str().unwrap();
    let content = fs::read(backup.join("MANIFEST.sha256")).unwrap();
    assert_eq!(manifest, format!("sha256:{:x}", Sha256::digest(content)));

    let (wrong, refusal) = run_mirror(
        "GATE-DATA-05",
        "BD-006",
        "wrong_prefix_leaves_target_absent",
        &[
            "restore-drill",
            "--backup",
            backup.to_str().unwrap(),
            "--target",
            restored.to_str().unwrap(),
            "--expected-prefix",
            &format!("sha256:{}", "0".repeat(64)),
        ],
    );
    assert_eq!(wrong, 8);
    assert_eq!(refusal["refusals"][0]["code"], "FWASTE-REF-530");
    assert!(!refusal["next_actions"].as_array().unwrap().is_empty());
    assert!(!restored.exists());

    let (changed, refusal) = run_mirror(
        "GATE-DATA-05",
        "BD-006",
        "wrong_manifest_leaves_target_absent",
        &[
            "restore-drill",
            "--backup",
            backup.to_str().unwrap(),
            "--target",
            restored.to_str().unwrap(),
            "--expected-prefix",
            prefix,
            "--expected-manifest",
            &format!("sha256:{}", "0".repeat(64)),
        ],
    );
    assert_eq!(changed, 8);
    assert_eq!(refusal["refusals"][0]["code"], "FWASTE-REF-530");
    assert!(!restored.exists());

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
            "--expected-manifest",
            manifest,
        ],
    );
    assert_eq!(cr, 0);
    assert_eq!(er["result"]["prefix_matches"], true);
    assert_eq!(er["result"]["restored_prefix_digest"], prefix);
    let out = tmp.path().join("restored.csv");
    let (read, _) = run_mirror(
        "GATE-DATA-05",
        "BD-006",
        "read_restored_snapshot",
        &[
            "read",
            "--store",
            restored.to_str().unwrap(),
            "--source",
            "epa.lmop",
            "--as-known-at",
            "2026-12-01T10:00:00Z",
            "--snapshot-id",
            ep["result"]["snapshot"]["id"].as_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
        ],
    );
    assert_eq!(read, 0);
    assert_eq!(fs::read(out).unwrap(), fs::read(&payload_file).unwrap());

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

    let refused = tmp.path().join("expired-export");
    let (code, env) = run_mirror(
        "GATE-DATA-05",
        "BD-006",
        "backup_at_lease_expiry",
        &[
            "backup",
            "--store",
            store.to_str().unwrap(),
            "--dest",
            refused.to_str().unwrap(),
            "--lease-id",
            "lease-1",
            "--at",
            "2026-12-01T12:00:00Z",
        ],
    );
    assert_eq!(code, 5);
    assert_eq!(env["refusals"][0]["code"], "FWASTE-REF-511");
    assert!(!refused.exists());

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
    assert!(!store.exists());
    for name in ["missing", "stage-only"] {
        if name == "stage-only" {
            fs::create_dir_all(store.join("cas/objects")).unwrap();
        }
        let (code, _) = run_mirror(
            "GATE-DATA-05",
            "BD-006",
            name,
            &[
                "backup",
                "--store",
                store.to_str().unwrap(),
                "--dest",
                backup.to_str().unwrap(),
            ],
        );
        assert_eq!(code, 5);
        assert_eq!(store.exists(), name == "stage-only");
        assert!(!store.join("mirror.db").exists());
        assert!(!backup.exists());
    }
}

#[test]
fn cli_end_to_end_wp05_twin_subcommands() {
    let tmp = TempDir::new("wp05-cli");

    // 1. twin-crosswalk (BD-040 / GATE-TWIN-02): Grade-A 7-digit GHGRP ID match (even with ".0" suffix)
    let ghgrp_path = tmp.path().join("ghgrp.json");
    let lmop_path = tmp.path().join("lmop.json");
    fs::write(
        &ghgrp_path,
        r#"[{"ghgrp_id":"1004512","frs_id":"110000112233","name":"Sunshine Canyon Landfill","state":"CA","county":"Los Angeles","source_snapshot":"snap:ghgrp-2023"}]"#,
    )
    .unwrap();
    fs::write(
        &lmop_path,
        r#"[{"lmop_id":"LMOP-001","ghgrp_id":"1004512.0","frs_id":"110099998888","name":"Sunshine Canyon City/County LF","state":"CA","county":"Los Angeles","source_snapshot":"snap:lmop-2025"}]"#,
    )
    .unwrap();
    let (c_xw, e_xw) = run_mirror(
        "GATE-TWIN-02",
        "BD-040",
        "cli_twin_crosswalk",
        &[
            "twin-crosswalk",
            "--ghgrp",
            ghgrp_path.to_str().unwrap(),
            "--lmop",
            lmop_path.to_str().unwrap(),
            "--valid-from",
            "2026-01-01",
            "--known-from",
            "2026-12-03T00:00:00Z",
        ],
    );
    assert_eq!(c_xw, 0);
    assert_eq!(e_xw["result"]["grade_a_count"], 1);
    assert_eq!(e_xw["result"]["grade_a_recall_pct"], "100.00");

    // 2. twin-owner-resolve (BD-046): public county waste dept never hijacked by WM, WM DBA resolves to WM
    let (c_own1, e_own1) = run_mirror(
        "BD-046",
        "BD-046",
        "cli_owner_public_county",
        &[
            "twin-owner-resolve",
            "--raw",
            "Kern County Waste Management Department",
        ],
    );
    assert_eq!(c_own1, 0);
    assert_eq!(
        e_own1["result"]["resolution"]["entity_id"],
        "entity:public_ca_county"
    );

    let (c_own2, e_own2) = run_mirror(
        "BD-046",
        "BD-046",
        "cli_owner_wm_dba",
        &[
            "twin-owner-resolve",
            "--raw",
            "Waste Management of Alameda County",
        ],
    );
    assert_eq!(c_own2, 0);
    assert_eq!(e_own2["result"]["resolution"]["entity_id"], "entity:wm");

    // 3. twin-cumulative (BD-041 / GATE-TWIN-07): hist-only refused REF-260 (exit 3), union succeeds with quarantine!
    let hist_path = tmp.path().join("hist.json");
    let ann_path = tmp.path().join("ann.json");
    fs::write(
        &hist_path,
        r#"[
          {"facility_id":"1002222","year":2009,"tons":"100000","method":"HH-2","table":"historic","reporting_vintage":2023,"t3_isolated":false},
          {"facility_id":"1002222","year":2010,"tons":"120000","method":"OTHER","table":"historic","reporting_vintage":2023,"t3_isolated":false}
        ]"#,
    )
    .unwrap();
    fs::write(
        &ann_path,
        r#"[
          {"facility_id":"1002222","year":2010,"tons":"150000","method":"HH-1","table":"annual","reporting_vintage":2023,"t3_isolated":false},
          {"facility_id":"1002222","year":2022,"tons":"200000","method":"HH-1","table":"annual","reporting_vintage":2023,"t3_isolated":false}
        ]"#,
    )
    .unwrap();
    let (c_hist, e_hist) = run_mirror(
        "GATE-TWIN-07",
        "BD-041",
        "cli_cumulative_hist_only_ref_260",
        &[
            "twin-cumulative",
            "--site",
            "site:tx-cli",
            "--hist",
            hist_path.to_str().unwrap(),
        ],
    );
    assert_eq!(c_hist, 3);
    assert_eq!(e_hist["refusals"][0]["code"], "FWASTE-REF-260");

    let (c_uni, e_uni) = run_mirror(
        "GATE-TWIN-07",
        "BD-041",
        "cli_cumulative_union_quarantine",
        &[
            "twin-cumulative",
            "--site",
            "site:tx-cli",
            "--hist",
            hist_path.to_str().unwrap(),
            "--annual",
            ann_path.to_str().unwrap(),
        ],
    );
    assert_eq!(c_uni, 0);
    assert_eq!(
        e_uni["result"]["quarantined_duplicates"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(e_uni["result"]["w_tons"]["lo"], "420000.000000");
    assert_eq!(e_uni["result"]["w_tons"]["hi"], "450000.000000");

    // 4. twin-parse-tx (BD-043): fresh AS-187 succeeds (exit 0); stale AS-187 propagates REF-231 (exit 4)!
    let as187_path = tmp.path().join("as187.csv");
    fs::write(
        &as187_path,
        "cog,permit,site_name,county,type,tons_fy2024_st,rem_cy,rate_lb_cy,rem_tons_st,rem_yrs,check_remtons,list_match,rn,list_lat,list_lon,list_status,list_name\n\
         4,2278A,McCommas Bluff Landfill,Dallas,1,1850000.0,28000000.0,1320.0,18480000.0,15.1,0.0,exact,RN100000001,32.68,-96.74,ACTIVE,MCCOMMAS BLUFF\n\
         4,99,No Minus Sign,Dallas,1,10.0,20.0,1000.0,10.0,,0.0,exact,RN100000002,32.68,96.74,ACTIVE,X\n",
    )
    .unwrap();
    let (c_tx, e_tx) = run_mirror(
        "BD-043",
        "BD-043",
        "cli_parse_tx_as187_fresh",
        &[
            "twin-parse-tx",
            "--as187",
            as187_path.to_str().unwrap(),
            "--source-snapshot",
            "snap:as187-fy24",
            "--valid-from",
            "2026-06-01",
            "--known-from",
            "2026-12-03T00:00:00Z",
            "--as-of",
            "2026-12-03",
            "--max-age-days",
            "365",
        ],
    );
    assert_eq!(c_tx, 0);
    assert_eq!(e_tx["result"]["row_count"], 2);
    assert_eq!(e_tx["result"]["fiscal_year"], 2024);
    assert_eq!(e_tx["result"]["without_location"], 1);

    let (c_tx_stale, e_tx_stale) = run_mirror(
        "BD-043",
        "BD-043",
        "cli_parse_tx_as187_stale_ref_231",
        &[
            "twin-parse-tx",
            "--as187",
            as187_path.to_str().unwrap(),
            "--source-snapshot",
            "snap:as187-fy20",
            "--valid-from",
            "2020-06-01",
            "--known-from",
            "2020-07-01T00:00:00Z",
            "--as-of",
            "2026-12-03",
            "--max-age-days",
            "365",
        ],
    );
    assert_eq!(c_tx_stale, 4);
    assert_eq!(e_tx_stale["refusals"][0]["code"], "FWASTE-REF-231");

    // 5. twin-parse-ca (BD-043): UTF-16LE shifted-header SWIS (9 headers, 10 data cols after ZIP Code) + RDRS CSV!
    let swis_path = tmp.path().join("swis_utf16le.bin");
    let rdrs_path = tmp.path().join("rdrs.csv");
    let swis_csv = "SWIS Number,Site Name,Activity,Activity Category,Activity Operational Status,County,ZIP Code,EPA Federal RegistryID,Remaining Capacity,Remaining Capacity Date,Max Permit Capacity,Capacity UoM,Cease Operation,Cease Operation Type,Latitude,Longitude\n\
                    19-AA-2000,Sunshine Canyon Landfill,Solid Waste Landfill,Disposal,Active,Los Angeles,91344,,110000000001,15000000,6/30/2025 12:00:00 AM,95000000,Cubic Yards,10/22/2037,Estimated,34.3350,-118.5150\n";
    let swis_utf16 = fwaste_ingest::dialects::encode_utf16le_no_bom(swis_csv);
    fs::write(&swis_path, swis_utf16).unwrap();
    fs::write(
        &rdrs_path,
        "Reporting Entity ( RDRS #),Total Tons by Material Stream,RDRSID,Year,Q1,Q2,Q3,Q4\n\
         Sunshine Canyon Landfill (RD10000),Landfill Disposal,10000,2025,520000,540000,,\n\
         Sunshine Canyon Landfill (RD10000),Total Green Material ADC,10000,2025,900,,,\n",
    )
    .unwrap();
    let (c_ca, e_ca) = run_mirror(
        "BD-043",
        "BD-043",
        "cli_parse_ca_swis_rdrs",
        &[
            "twin-parse-ca",
            "--swis",
            swis_path.to_str().unwrap(),
            "--rdrs",
            rdrs_path.to_str().unwrap(),
            "--source-snapshot",
            "snap:swis-2026-06",
            "--valid-from",
            "2026-06-01",
            "--known-from",
            "2026-12-03T00:00:00Z",
        ],
    );
    assert_eq!(c_ca, 0);
    assert_eq!(e_ca["result"]["swis_count"], 1);
    assert_eq!(e_ca["result"]["with_capacity"], 1);
    assert_eq!(
        e_ca["result"]["swis_records"][0]["header_shift_repaired"],
        true
    );
    assert_eq!(
        e_ca["result"]["rdrs_years"]["RD10000:2025"],
        serde_json::json!({
            "facility": "Sunshine Canyon Landfill",
            "disposal_st": "1060000.00",
            "reused_st": "900.00",
            "disposal_quarters": 2,
        })
    );

    // Partial staleness flag (--as-of without --max-age-days) must exit 2 (Usage), never silently ignored!
    let (c_partial, _) = run_mirror(
        "BD-043",
        "BD-043",
        "cli_parse_tx_partial_staleness_flag_rejected",
        &[
            "twin-parse-tx",
            "--as187",
            as187_path.to_str().unwrap(),
            "--source-snapshot",
            "snap:as187-fy24",
            "--valid-from",
            "2026-06-01",
            "--known-from",
            "2026-12-03T00:00:00Z",
            "--as-of",
            "2026-12-03",
        ],
    );
    assert_eq!(c_partial, 2);
}

#[test]
fn cli_end_to_end_wp05_m1_tasks_mi_tape_f3() {
    let tmp = TempDir::new("wp05-m1-cli");

    // 1. twin-tasks (BD-044 / GATE-TWIN-06): active liability task outranks huge-volume no-decision task!
    let queue_path = tmp.path().join("queue.json");
    fs::write(
        &queue_path,
        r#"[
          {
            "task": {
              "id": "task:no-dec-huge",
              "kind": "empty_intersection",
              "sites": ["site:mega"],
              "resolver": "survey",
              "value": {"kind": "procurement_priority", "score": "999999"},
              "cost_lo_usd": "100",
              "cost_hi_usd": "200",
              "delay_days": 5
            },
            "market_id": "mkt:ca-socal",
            "decision_impact": "none",
            "affected_decisions": [],
            "latent_id": "lat:cosmetic",
            "market_annual_tons_st": "20000000"
          },
          {
            "task": {
              "id": "task:liability-small",
              "kind": "negative_remaining",
              "sites": ["site:tx-small"],
              "resolver": "permit_audit",
              "value": {"kind": "net_evsi", "usd": "250000"},
              "cost_lo_usd": "1000",
              "cost_hi_usd": "2000",
              "delay_days": 7
            },
            "market_id": "mkt:tx-austin",
            "decision_impact": "liability_or_acceptance",
            "affected_decisions": ["dec:e124"],
            "latent_id": "lat:cell",
            "market_annual_tons_st": "50000"
          }
        ]"#,
    )
    .unwrap();
    let (c_q, e_q) = run_mirror(
        "GATE-TWIN-06",
        "BD-044",
        "cli_twin_tasks_r07_rank",
        &["twin-tasks", "--queue", queue_path.to_str().unwrap()],
    );
    assert_eq!(c_q, 0);
    assert_eq!(e_q["result"]["task_count"], 2);
    assert_eq!(
        e_q["result"]["tasks"][0]["item"]["task"]["id"],
        "task:liability-small"
    );
    assert_eq!(
        e_q["result"]["tasks"][1]["item"]["task"]["id"],
        "task:no-dec-huge"
    );

    // 2. Check the origin shares of the synthetic Michigan volume extract.
    let mi_path = tmp.path().join("mi_egle.csv");
    fs::write(
        &mi_path,
        "facility_id,site_name,county,fiscal_year,annual_disposal_cy,in_state_cy,other_us_import_cy,canada_import_cy,remaining_capacity_cy,closure_year,owner_name\n\
         MI-82-001,Carleton Farms,Wayne,FY2025,\"10,000,000 gate cy\",\"8,200,000\",\"400,000\",\"1,400,000\",\"42,000,000 cy\",Unreported,Republic Services\n",
    )
    .unwrap();
    let (c_mi, e_mi) = run_mirror(
        "BD-140a",
        "BD-140a",
        "cli_twin_parse_mi",
        &[
            "twin-parse-mi",
            "--mi-egle",
            mi_path.to_str().unwrap(),
            "--source-snapshot",
            "snap:mi-fy25",
            "--valid-from",
            "2026-02-15",
            "--known-from",
            "2026-12-03T00:00:00Z",
            "--as-of",
            "2026-06-01",
            "--max-age-days",
            "365",
        ],
    );
    assert_eq!(c_mi, 0);
    assert_eq!(e_mi["result"]["summary"]["import_share_pct"], "18.00");
    assert_eq!(e_mi["result"]["summary"]["canada_share_pct"], "14.00");

    // 3. twin-forecast-tape (BD-045 / GATE-TWIN-03): pre-release anchor succeeds (exit 0); post-release -> REF-206 (exit 3)!
    let cands_path = tmp.path().join("cands.json");
    let ledger_ok = tmp.path().join("ledger-ok");
    let ledger_late = tmp.path().join("ledger-late");
    fs::write(
        &cands_path,
        r#"[
          {"site_id":"site:TX-001","state":"TX","annual_tons_st":"1500000","life_years":{"lo":"8","hi":"12","unit":"yr","basis":"interval_life"},"resolution_source":"tx.tceq_as187"},
          {"site_id":"site:MI-001","state":"MI","annual_tons_st":"1200000","life_years":{"lo":"10","hi":"14","unit":"yr","basis":"interval_life"},"resolution_source":"mi.egle_solid_waste"}
        ]"#,
    )
    .unwrap();
    // 2027-03-01T12:05:00Z = 1803902700 < 2027-04-15T00:00:00Z (1807747200)
    let (c_tape, e_tape) = run_mirror(
        "GATE-TWIN-03",
        "BD-045",
        "cli_twin_forecast_tape_ok",
        &[
            "twin-forecast-tape",
            "--ledger",
            ledger_ok.to_str().unwrap(),
            "--tape-id",
            "tape:cli-ok",
            "--candidates",
            cands_path.to_str().unwrap(),
            "--first-release",
            "2027-04-15",
            "--registered-at",
            "2027-03-01T12:00:00Z",
            "--anchor-scheme",
            "rfc3161-tsa",
            "--anchor-ref",
            "tsa:cli-001",
            "--anchor-at",
            "1803902700",
            "--top-n",
            "2",
        ],
    );
    assert_eq!(c_tape, 0);
    assert_eq!(e_tape["result"]["registered_count"], 2);

    // Late anchor (2027-04-16T00:00:00Z = 1807833600 >= 2027-04-15) MUST exit 3 with FWASTE-REF-206!
    let (c_late, e_late) = run_mirror(
        "GATE-TWIN-03",
        "BD-045",
        "cli_twin_forecast_tape_late_ref_206",
        &[
            "twin-forecast-tape",
            "--ledger",
            ledger_late.to_str().unwrap(),
            "--tape-id",
            "tape:cli-late",
            "--candidates",
            cands_path.to_str().unwrap(),
            "--first-release",
            "2027-04-15",
            "--registered-at",
            "2027-03-01T12:00:00Z",
            "--anchor-scheme",
            "rfc3161-tsa",
            "--anchor-ref",
            "tsa:cli-late",
            "--anchor-at",
            "1807833600",
            "--top-n",
            "2",
        ],
    );
    assert_eq!(c_late, 3);
    assert_eq!(e_late["refusals"][0]["code"], "FWASTE-REF-206");

    // 4. twin-f3-eval (BD-047 / GATE-TWIN-01): 20 predeclared markets evaluated via CLI!
    let f3_path = tmp.path().join("f3_markets.json");
    let mut f3_arr = Vec::new();
    for i in 0..20usize {
        let lo = 4 + i * 3;
        let hi = lo + 2;
        let g_pos = if i % 3 == 0 { 19 - i } else { i };
        let g_lo = 4 + g_pos * 3;
        f3_arr.push(serde_json::json!({
            "market_id": format!("mkt:{:02}", i + 1),
            "state": match i { 0..=9 => "TX", 10..=13 => "PA", _ => "MI" },
            "is_publishing_state": !(10..14).contains(&i),
            "is_holdout_state": i >= 14,
            "twin_life": if i >= 18 { serde_json::Value::Null } else { serde_json::json!({"lo": lo.to_string(), "hi": hi.to_string(), "unit": "yr", "basis": "regional_life"}) },
            "ghgrp_only_life": {"lo": g_lo.to_string(), "hi": (g_lo + 2).to_string(), "unit": "yr", "basis": "ghgrp_c_minus_w"},
            "holdout_scarcity_rank": (i + 1) as u32,
            "unmatched_sites_retained": 1
        }));
    }
    fs::write(&f3_path, serde_json::to_vec(&f3_arr).unwrap()).unwrap();
    let (c_f3, e_f3) = run_mirror(
        "GATE-TWIN-01",
        "BD-047",
        "cli_twin_f3_eval_pass",
        &["twin-f3-eval", "--markets", f3_path.to_str().unwrap()],
    );
    assert_eq!(c_f3, 0);
    assert_eq!(e_f3["result"]["frozen_pair_denominator"], 190);
    assert_eq!(e_f3["result"]["gate_outcome"]["outcome"], "passed");
}

#[test]
fn cli_end_to_end_bd040b_bd135_bd136() {
    let tmp = TempDir::new("bd040b-bd135-bd136-cli");

    // 1. BD-040b / GATE-TWIN-09 (M1 arm): twin-identity-relations (6 fixtures pass, REF-255, REF-231).
    let (c_id_ok, e_id_ok) = run_mirror(
        "GATE-TWIN-09",
        "BD-040b",
        "cli_twin_identity_relations_six_fixtures",
        &["twin-identity-relations"],
    );
    assert_eq!(c_id_ok, 0);
    assert_eq!(e_id_ok["result"]["total_fixtures"], 6);
    assert_eq!(e_id_ok["result"]["passed_fixtures"], 6);
    assert_eq!(e_id_ok["result"]["all_passed"], true);

    let (c_id_255, e_id_255) = run_mirror(
        "GATE-TWIN-09",
        "BD-040b",
        "cli_twin_identity_relations_unit_pool_ref_255",
        &["twin-identity-relations", "--check-unit-pool"],
    );
    assert_eq!(c_id_255, 3);
    assert_eq!(e_id_255["refusals"][0]["code"], "FWASTE-REF-255");

    let (c_id_231, e_id_231) = run_mirror(
        "GATE-TWIN-09",
        "BD-040b",
        "cli_twin_identity_relations_stale_ref_231",
        &["twin-identity-relations", "--as-of", "2029-01-01"],
    );
    assert_eq!(c_id_231, 4);
    assert_eq!(e_id_231["refusals"][0]["code"], "FWASTE-REF-231");

    // 2. BD-135 / GATE-FIELD-01: field-lint-readonly on REAL src/field passes; planted write -> REF-303;
    //    field-ingest-drop refuses write-scoped grant (REF-303) & cross-compartment read (REF-705).
    let real_field_src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fwaste-ingest/src/field");
    let (c_lint_ok, e_lint_ok) = run_mirror(
        "GATE-FIELD-01",
        "BD-135",
        "cli_field_lint_readonly_pass",
        &[
            "field-lint-readonly",
            "--src-dir",
            real_field_src.to_str().unwrap(),
        ],
    );
    assert_eq!(c_lint_ok, 0);
    assert_eq!(e_lint_ok["result"]["passed"], true);

    let planted_dir = tmp.path().join("planted-write-src");
    fs::create_dir_all(&planted_dir).unwrap();
    fs::write(
        planted_dir.join("bad_conn.rs"),
        "pub fn mutate() { let _ = std::fs::File::create(\"x\"); }\n",
    )
    .unwrap();
    let (c_lint_bad, e_lint_bad) = run_mirror(
        "GATE-FIELD-01",
        "BD-135",
        "cli_field_lint_readonly_planted_write_ref_303",
        &[
            "field-lint-readonly",
            "--src-dir",
            planted_dir.to_str().unwrap(),
        ],
    );
    assert_eq!(c_lint_bad, 7);
    assert_eq!(e_lint_bad["refusals"][0]["code"], "FWASTE-REF-303");

    let write_grant_path = tmp.path().join("write_grant.json");
    let ro_grant_path = tmp.path().join("ro_grant.json");
    let drop_csv_path = tmp.path().join("tickets.csv");
    fs::write(&drop_csv_path, "ticket_id,net_tons\nT1,12.50\n").unwrap();
    fs::write(
        &write_grant_path,
        r#"{
          "grant_id": "grant:bad",
          "tenant_id": "tenant:cli",
          "connector_name": "erp",
          "allowed_kinds": ["scale_house_tickets"],
          "transport": "file_drop_only",
          "scope": {"kind": "write_capability", "scope": "erp:write"},
          "consent": {"status": "not_consented"},
          "issued_at": "2027-02-01T00:00:00Z",
          "revoked": false
        }"#,
    )
    .unwrap();
    let dpa_hex = "a".repeat(64);
    fs::write(
        &ro_grant_path,
        format!(
            r#"{{
              "grant_id": "grant:ro-ok",
              "tenant_id": "tenant:cli",
              "connector_name": "drop",
              "allowed_kinds": ["scale_house_tickets"],
              "transport": "file_drop_only",
              "scope": {{"kind": "read_only_file_drop"}},
              "consent": {{
                "status": "consented",
                "agreement_ref": "dpa:cli-1",
                "signed_date": "2027-01-15",
                "retention_days": 365,
                "dpa_sha256": "sha256:{dpa_hex}"
              }},
              "issued_at": "2027-02-01T00:00:00Z",
              "revoked": false
            }}"#
        ),
    )
    .unwrap();

    let (c_wgrant, e_wgrant) = run_mirror(
        "GATE-FIELD-01",
        "BD-135",
        "cli_field_ingest_write_grant_ref_303",
        &[
            "field-ingest-drop",
            "--grant",
            write_grant_path.to_str().unwrap(),
            "--drop-id",
            "drop:bad",
            "--kind",
            "scale_house_tickets",
            "--file",
            drop_csv_path.to_str().unwrap(),
            "--received",
            "2027-02-10T12:00:00Z",
        ],
    );
    assert_eq!(c_wgrant, 7);
    assert_eq!(e_wgrant["refusals"][0]["code"], "FWASTE-REF-303");

    let (c_wall, e_wall) = run_mirror(
        "GATE-FIELD-01",
        "BD-135",
        "cli_field_ingest_public_twin_ref_705",
        &[
            "field-ingest-drop",
            "--grant",
            ro_grant_path.to_str().unwrap(),
            "--drop-id",
            "drop:ok-1",
            "--kind",
            "scale_house_tickets",
            "--file",
            drop_csv_path.to_str().unwrap(),
            "--received",
            "2027-02-10T12:00:00Z",
            "--schema-map",
            "map:tickets-v1",
            "--admit",
            "--read-target",
            "public_twin",
        ],
    );
    assert_eq!(c_wall, 7);
    assert_eq!(e_wall["refusals"][0]["code"], "FWASTE-REF-705");

    // 3. BD-136 / GATE-FIELD-02 (M1 checkpoint): consented sample -> JoinReport + contract,
    //    INV-FIELD-4 point mass refusal (REF-230), REF-444/445 boundary, and KILL-WEDGE-DATA fallback!
    let sample_path = tmp.path().join("sample.json");
    fs::write(
        &sample_path,
        r#"{
          "sample_id": "sample:cli-2027-03",
          "tenant_id": "tenant:cli",
          "consent_ref": "dpa:cli-1",
          "sample_received_date": "2027-04-08",
          "month_label": "2027-03",
          "tickets": [
            {"ticket_id":"T1","tenant_id":"tenant:cli","site_id":"site:lf1","route_id":"R1","vehicle_id":"V1","ticket_date":"2027-03-05","net_tons":"12.00","weighed_account_id":null,"is_correction":false,"corrects_ticket_id":null},
            {"ticket_id":"T2","tenant_id":"tenant:cli","site_id":"site:lf1","route_id":"R2","vehicle_id":"V2","ticket_date":"2027-03-06","net_tons":"5.50","weighed_account_id":"acct:ro1","is_correction":false,"corrects_ticket_id":null}
          ],
          "stops": [
            {"stop_id":"S1","tenant_id":"tenant:cli","route_id":"R1","account_id":"acct:a","service_date":"2027-03-05","lift_count":2,"estimated_cy":null},
            {"stop_id":"S2","tenant_id":"tenant:cli","route_id":"R1","account_id":"acct:b","service_date":"2027-03-05","lift_count":1,"estimated_cy":null},
            {"stop_id":"S3","tenant_id":"tenant:cli","route_id":"R2","account_id":"acct:ro1","service_date":"2027-03-06","lift_count":1,"estimated_cy":null}
          ],
          "invoices": [
            {"invoice_id":"I1","tenant_id":"tenant:cli","account_id":"acct:a","period_start":"2027-03-01","period_end":"2027-03-31","billed_lifts":1,"billed_tons":null,"billed_usd":"300.00"},
            {"invoice_id":"I2","tenant_id":"tenant:cli","account_id":"acct:b","period_start":"2027-03-01","period_end":"2027-03-31","billed_lifts":1,"billed_tons":null,"billed_usd":"200.00"},
            {"invoice_id":"I3","tenant_id":"tenant:cli","account_id":"acct:ro1","period_start":"2027-03-01","period_end":"2027-03-31","billed_lifts":1,"billed_tons":"5.50","billed_usd":"450.00"}
          ],
          "placements": [
            {"placement_id":"P1","tenant_id":"tenant:cli","ticket_id":"T1","site_id":"site:lf1","cell_id":"C1","placed_tons":"12.00","placement_date":"2027-03-05"},
            {"placement_id":"P2","tenant_id":"tenant:cli","ticket_id":"T2","site_id":"site:lf1","cell_id":"C1","placed_tons":"5.50","placement_date":"2027-03-06"}
          ]
        }"#,
    )
    .unwrap();

    let (c_jr_ok, e_jr_ok) = run_mirror(
        "GATE-FIELD-02",
        "BD-136",
        "cli_field_join_report_contract_ok",
        &[
            "field-join-report",
            "--sample",
            sample_path.to_str().unwrap(),
            "--point-mass-account",
            "acct:ro1",
            "--claim-kind",
            "contrast_only",
            "--design-kind",
            "contrast_only",
        ],
    );
    assert_eq!(c_jr_ok, 0);
    assert_eq!(e_jr_ok["result"]["outcome"], "contract_established");
    assert_eq!(e_jr_ok["result"]["point_mass_tons"], "5.500000");
    assert_eq!(
        e_jr_ok["result"]["data_contract"]["first_useful_result"]["validates_financial_lift"],
        false
    );

    // INV-FIELD-4: requesting point mass on shared-load acct:a must exit 3 with FWASTE-REF-230!
    let (c_jr_230, e_jr_230) = run_mirror(
        "GATE-FIELD-02",
        "BD-136",
        "cli_field_join_report_shared_load_ref_230",
        &[
            "field-join-report",
            "--sample",
            sample_path.to_str().unwrap(),
            "--point-mass-account",
            "acct:a",
        ],
    );
    assert_eq!(c_jr_230, 3);
    assert_eq!(e_jr_230["as_of"], "2027-04-11T00:00:00Z");
    assert_eq!(e_jr_230["refusals"][0]["code"], "FWASTE-REF-230");

    // Boundary REF-445: causal lift under contrast_only design must exit 3 with FWASTE-REF-445!
    let (c_jr_445, e_jr_445) = run_mirror(
        "GATE-FIELD-02",
        "BD-136",
        "cli_field_join_report_causal_lift_ref_445",
        &[
            "field-join-report",
            "--sample",
            sample_path.to_str().unwrap(),
            "--claim-kind",
            "causal_lift",
            "--design-kind",
            "contrast_only",
        ],
    );
    assert_eq!(c_jr_445, 3);
    assert_eq!(e_jr_445["refusals"][0]["code"], "FWASTE-REF-445");

    let (missing, reply) = run_mirror(
        "GATE-FIELD-02",
        "BD-136",
        "cli_field_join_report_cluster_label_ref_444",
        &[
            "field-join-report",
            "--sample",
            sample_path.to_str().unwrap(),
            "--claim-kind",
            "causal_lift",
            "--design-kind",
            "cluster",
        ],
    );
    assert_eq!(missing, 3);
    assert_eq!(reply["refusals"][0]["code"], "FWASTE-REF-444");
    assert!(reply["result"].is_null());

    let (changed, reply) = run_mirror(
        "GATE-FIELD-02",
        "BD-136",
        "cli_field_join_report_changed_deadline",
        &[
            "field-join-report",
            "--no-sample-m1",
            "--checkpoint-date",
            "2027-01-15",
            "--m1-deadline",
            "2027-01-15",
        ],
    );
    assert_eq!(changed, 2);
    assert_eq!(reply["as_of"], "2027-01-15T00:00:00Z");
    assert!(reply["result"].get("outcome").is_none());
    assert!(
        reply["result"]["error"]
            .as_str()
            .unwrap()
            .contains("2027-05-31")
    );

    let (pending, reply) = run_mirror(
        "GATE-FIELD-02",
        "BD-136",
        "cli_field_join_report_pending",
        &[
            "field-join-report",
            "--no-sample-m1",
            "--checkpoint-date",
            "2027-05-30",
        ],
    );
    assert_eq!(pending, 0);
    assert_eq!(reply["as_of"], "2027-05-30T00:00:00Z");
    assert_eq!(reply["result"]["outcome"], "awaiting_sample");
    assert_eq!(reply["result"]["checkpoint_recorded"], false);
    assert!(reply["result"].get("kill_id").is_none());
    let (future, reply) = run_mirror(
        "GATE-FIELD-02",
        "BD-136",
        "cli_field_join_report_future_receipt",
        &[
            "field-join-report",
            "--sample",
            sample_path.to_str().unwrap(),
            "--checkpoint-date",
            "2027-04-07",
        ],
    );
    assert_eq!(future, 5);
    assert_eq!(reply["as_of"], "2027-04-07T00:00:00Z");
    assert_eq!(reply["refusals"][0]["code"], "FWASTE-REF-253");

    // A modeled no-sample disposition is available at the deadline.
    let (c_kill, e_kill) = run_mirror(
        "GATE-FIELD-02",
        "BD-136",
        "cli_field_join_report_kill_wedge_data",
        &[
            "field-join-report",
            "--no-sample-m1",
            "--checkpoint-date",
            "2027-05-31",
            "--m1-deadline",
            "2027-05-31",
        ],
    );
    assert_eq!(c_kill, 0);
    assert_eq!(e_kill["result"]["outcome"], "kill_wedge_data_fired");
    assert_eq!(e_kill["result"]["kill_id"], "KILL-WEDGE-DATA");
    assert_eq!(e_kill["result"]["checkpoint_recorded"], false);
    assert_eq!(e_kill["result"]["owner_consent_verified"], false);
    assert_eq!(e_kill["result"]["fl1_shadow_deferred_to"], "M3");
}
