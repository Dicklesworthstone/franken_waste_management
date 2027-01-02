//! Pinned local logs are checked against actual responses. The sender cannot
//! promote that integrity check to independent scenario verification.
use super::*;
use std::fs;
use std::process::Command;

const RUN: &str = "import-test";
const LOG: &str = "steps.jsonl";
const CAP: &str = "private captures";

fn sha(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

fn check(root: &Path, pin: &str, more: &[&str], exit: i32) -> Envelope {
    check_at(root, pin, CAP, more, exit)
}

fn check_at(root: &Path, pin: &str, captures: &str, more: &[&str], exit: i32) -> Envelope {
    let out = Command::new(env!("CARGO_BIN_EXE_fwaste-verify"))
        .current_dir(root)
        .args([
            "steps",
            LOG,
            "--run-id",
            RUN,
            "--captures",
            captures,
            "--log-pin",
            pin,
            "--as-of",
            AS_OF,
        ])
        .args(more)
        .output()
        .unwrap();
    let env = Envelope::<Value>::decode(&out.stdout).unwrap();
    assert!(out.stderr.is_empty());
    assert_eq!(out.status.code(), Some(exit), "{env:?}");
    assert_eq!(env.verb, "verify.steps");
    // A malformed argument list is rejected before the supplied cut is parsed.
    if exit == 2 {
        fwaste_wire::envelope::check_as_of(&env.as_of).unwrap();
    } else {
        assert_eq!(env.as_of, AS_OF);
    }
    assert_eq!(i32::from(env.exit.code()), exit);
    assert_eq!(env.ok, exit == 0);
    assert_eq!(env.result.is_some(), exit == 0);
    if exit == 8 {
        assert_eq!(env.refusals[0].next, env.next_actions[0]);
        assert!(env.next_actions[0].why.contains("original"));
    }
    env
}

fn bundle(root: &Path, name: &str, exit: i32) -> (Value, Vec<u8>) {
    let now = Instant::now();
    let raw = Command::new(env!("CARGO_BIN_EXE_fwaste-verify"))
        .current_dir(root)
        .args(["bundle", "bundle", "--as-of", AS_OF])
        .output()
        .unwrap();
    let env = Envelope::<Value>::decode(&raw.stdout).unwrap();
    assert_eq!(raw.status.code(), Some(exit));
    let codes: Vec<_> = env.refusals.iter().map(|r| &r.code).collect();
    let row = json!({"log":"ADR-VER-04","run_id":RUN,"bead":"BD-023","gate":"GATE-VERIFY-03",
        "command":format!("fwaste-verify bundle bundle --as-of {AS_OF}"),"step":name,
        "duration_ms":now.elapsed().as_millis(),"envelope_digest":sha(&raw.stdout),
        "exit_code":exit,"refusal_codes":codes,"next_actions":env.next_actions});
    (row, raw.stdout)
}

fn file(root: &Path, name: &str) -> PathBuf {
    root.join(CAP)
        .join(format!("{:x}", Sha256::digest(name.as_bytes())))
}

fn record(root: &Path, rows: &[(Value, Vec<u8>)]) -> String {
    let mut log = Vec::new();
    for (row, raw) in rows {
        let line = format!("{row}\n");
        log.extend_from_slice(line.as_bytes());
        fs::write(
            file(root, row["step"].as_str().unwrap()),
            [line.as_bytes(), raw].concat(),
        )
        .unwrap();
    }
    fs::write(root.join(LOG), &log).unwrap();
    sha(&log)
}

#[test]
fn a_separate_pin_checks_the_bytes_and_recovery_without_conferring_approval() {
    let src = export("reader");
    let author = src.bundle.parent().unwrap();
    let first = bundle(author, "arrived", 0);
    fs::write(src.bundle.join(fwaste_verify::RECEIPTS), b"{}\n").unwrap();
    let second = bundle(author, "damaged", 8);
    let rows = [first, second];
    let guest = fresh("recipient");
    let pin = record_after_import(&guest, &rows);
    let result = check(&guest, &pin, &[], 0).result.unwrap();
    assert_eq!(result["checked_steps"], 2);
    assert_eq!(result["log_digest"], pin);
    assert_eq!(result["log_pin_checked"], true);
    assert_eq!(result["scenario_checked"], false);
    assert_eq!(result["attestation_checked"], false);
    assert!(!guest.join("bundle").exists());

    // Even a fresh digest of a complete JSON value cannot restore the
    // last byte of the original transcript. The private frames still have it.
    let full = fs::read(guest.join(LOG)).unwrap();
    let short = full.strip_suffix(b"\n").unwrap();
    fs::write(guest.join(LOG), short).unwrap();
    let rejection = check(&guest, &sha(short), &[], 8);
    assert_eq!(rejection.refusals[0].code, "FWASTE-REF-531");
    assert!(rejection.refusals[0].cause.contains("line feed"));
    assert_eq!(record(&guest, &rows), pin);
    check(&guest, &pin, &[], 0);

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(CAP, guest.join("linked")).unwrap();
        for suffix in ["", "/", "/."] {
            let alias = format!("linked{suffix}");
            let actual = format!("{CAP}{suffix}");
            let refused = check_at(&guest, &pin, &alias, &[], 8);
            assert_eq!(refused.refusals[0].code, "FWASTE-REF-530");
            check_at(&guest, &pin, &actual, &[], 0);
            let err = fwaste_verify::e2e::replay_files(
                "e2e:bd-241",
                RUN,
                std::str::from_utf8(&full).unwrap(),
                &guest.join(alias),
            )
            .unwrap_err();
            assert!(err.contains("original capture directory"));
        }
    }

    check(&guest, "sha256:bad", &[], 2);
    check(&guest, &pin, &["--captures", "other"], 2);
    check(&guest, &pin, &["--scenario", "e2e:absent"], 2);
    check(&guest, &pin, &["--scenario", "e2e:bd-241"], 8);
    let abbreviated = record(&guest, &rows[..1]);
    assert_eq!(
        check(&guest, &pin, &[], 8).refusals[0].code,
        "FWASTE-REF-530"
    );
    assert_eq!(
        check(&guest, &abbreviated, &[], 8).refusals[0].code,
        "FWASTE-REF-531"
    );
    for (field, change) in [
        ("run_id", json!("foreign")),
        ("log", json!("other")),
        ("bead", json!("BD-099")),
        ("gate", json!("GATE-VERIFY-01")),
        ("duration_ms", json!(-1)),
        ("exit_code", json!(0)),
        ("refusal_codes", json!([])),
        ("next_actions", json!([])),
        ("unexpected", json!(true)),
        ("command", json!("")),
    ] {
        let mut changed = rows.clone();
        changed[1].0[field] = change;
        let other = record(&guest, &changed);
        let refusal = check(&guest, &other, &[], 8);
        assert_eq!(refusal.refusals[0].code, "FWASTE-REF-531", "{field}");
    }
    let mut swapped = rows.clone();
    swapped[1] = rows[0].clone();
    check(&guest, &record(&guest, &swapped), &[], 8);
    let mut known = rows.clone();
    for row in &mut known {
        row.0["bead"] = json!("BD-241");
    }
    assert!(
        check(&guest, &record(&guest, &known), &[], 8).refusals[0]
            .cause
            .contains("--scenario")
    );

    assert_eq!(record(&guest, &rows), pin);
    let damaged = file(&guest, "damaged");
    fs::write(&damaged, fs::read(file(&guest, "arrived")).unwrap()).unwrap();
    check(&guest, &pin, &[], 8);
    record(&guest, &rows);
    let bytes = fs::read(&damaged).unwrap();
    fs::write(&damaged, &bytes[..bytes.len() - 1]).unwrap();
    check(&guest, &pin, &[], 8);
    record(&guest, &rows);
    check(&guest, &pin, &[], 0);
    #[cfg(unix)]
    {
        let official = guest.join("original");
        fs::rename(&damaged, &official).unwrap();
        std::os::unix::fs::symlink(&official, &damaged).unwrap();
        check(&guest, &pin, &[], 8);
    }
}

fn record_after_import(root: &Path, rows: &[(Value, Vec<u8>)]) -> String {
    let pin = sha(b"");
    check(root, &pin, &[], 5);
    fs::create_dir(root.join(CAP)).unwrap();
    check(root, &pin, &[], 5);
    record(root, rows)
}
