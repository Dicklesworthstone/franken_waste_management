//! The portable command has no author paths. It works at a fresh root
//! only with the exact reviewed manifest and all the receipts.
use super::*;
use fwaste_verify::{MANIFEST, RECEIPTS, verify_receipt_bundle};

fn pin(dir: &Path) -> String {
    format!(
        "sha256:{:x}",
        Sha256::digest(std::fs::read(dir.join(MANIFEST)).unwrap())
    )
}

fn run(root: &Path, name: &str, argv: &[&str], exit: i32) -> Envelope {
    let start = Instant::now();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_fwaste-verify"))
        .current_dir(root)
        .env("HOME", root)
        .args(argv)
        .output()
        .unwrap();
    let env = Envelope::<Value>::decode(output.stdout.strip_suffix(b"\n").unwrap()).unwrap();
    assert_eq!(output.status.code(), Some(exit), "{name}: {env:?}");
    assert_eq!(i32::from(env.exit.code()), exit);
    assert_eq!(env.ok, exit == 0);
    assert_eq!(env.result.is_some(), exit == 0);
    assert!(output.stderr.is_empty());
    let record = json!({
        "log":"ADR-VER-04","gate":"GATE-VERIFY-01","bead":"BD-205",
        "run_id":std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_|"local".into()),
        "step":name,"command":format!("fwaste-verify {}",argv.join(" ")),
        "exit_code":exit,"envelope_digest":format!("sha256:{:x}",Sha256::digest(&output.stdout)),
        "duration_ms":u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX),
        "refusal_codes":env.refusals.iter().map(|r|&r.code).collect::<Vec<_>>(),
        "next_actions":env.next_actions,
    });
    println!("\n{record}");
    env
}

#[test]
fn a_transfer_reopens_only_the_export_the_auditor_received_a_pin_for() {
    let sender = export("source");
    let recipient = fresh("recipient");
    let sealed = pin(&sender.bundle);
    let args = ["bundle", ".", "--receipt-pin", &sealed, "--as-of", AS_OF];
    let retry = |env: &Envelope| {
        assert_eq!(env.next_actions.len(), 1);
        assert_eq!(env.next_actions[0].argv[0], "fwaste-verify");
        assert_eq!(env.next_actions[0].argv[1..], args);
    };
    retry(&run(&recipient, "before-import", &args, 5));
    run(
        &recipient,
        "no-such-directory",
        &["bundle", "later", "--receipt-pin", &sealed],
        5,
    );
    copy_dir(&sender.bundle, &recipient);
    let answer = run(&recipient, "imported", &args, 0).result.unwrap();
    assert_eq!(answer["manifest_digest"], sealed);
    assert_eq!(answer["head"], sender.head);
    assert_eq!(answer["receipts"], 4);
    assert_eq!(answer["payloads_expired"], 1);
    // A fully self-consistent bundle can have exactly the same journal
    // and receipt rows but a different reviewed set of bytes.
    let manifest = recipient.join(MANIFEST);
    let original = std::fs::read_to_string(&manifest).unwrap();
    let changed = original.lines().rev().collect::<Vec<_>>().join("\n") + "\n";
    assert_ne!(original, changed);
    std::fs::write(&manifest, changed).unwrap();
    assert_eq!(
        verify_bundle(&recipient).unwrap().head.as_deref(),
        Some(sender.head.as_str())
    );
    let denied = run(&recipient, "substituted", &args, 8);
    assert_eq!(denied.refusals[0].code, "FWASTE-REF-530");
    assert_eq!(denied.refusals[0].next, denied.next_actions[0]);
    retry(&denied);
    std::fs::write(&manifest, original).unwrap();
    assert_eq!(
        run(&recipient, "restored", &args, 0).result.unwrap(),
        answer
    );
    std::fs::write(recipient.join("unexpected"), b"outside reviewed scope").unwrap();
    assert_eq!(
        verify_bundle(&recipient).unwrap().unattested,
        ["unexpected"]
    );
    retry(&run(&recipient, "extra-file", &args, 8));
    for (i, bad) in [
        vec!["bundle", ".", "--receipt-pin"],
        vec!["bundle", ".", "--receipt-pin", "invalid"],
        vec![
            "bundle",
            ".",
            "--receipt-pin",
            &sealed,
            "--receipt-pin",
            &sealed,
        ],
        vec!["census", ".", "--receipt-pin", &sealed],
    ]
    .into_iter()
    .enumerate()
    {
        run(&recipient, &format!("pin-usage-{i}"), &bad, 2);
    }
}

#[test]
fn no_incomplete_subset_verifies_even_with_a_matching_manifest_pin() {
    let e = export("subsets");
    assert_eq!(e.receipts.len(), 4);
    let pin_all = pin(&e.bundle);
    for mask in 0..16u32 {
        let rows: Vec<_> = e
            .receipts
            .iter()
            .enumerate()
            .filter_map(|(i, r)| (mask & (1 << i) != 0).then_some(*r))
            .collect();
        write_receipts(&e.bundle, &rows);
        write_manifest(&e.bundle);
        let current = pin(&e.bundle);
        let general = verify_bundle(&e.bundle).unwrap();
        assert_eq!(general.receipts, u64::from(mask.count_ones()));
        if mask == 15 {
            assert_eq!(current, pin_all);
            assert_eq!(verify_receipt_bundle(&e.bundle, &current).unwrap(), general);
        } else {
            check_refused(verify_receipt_bundle(&e.bundle, &pin_all), RefCode::Ref530);
            check_refused(verify_receipt_bundle(&e.bundle, &current), RefCode::Ref531);
        }
    }
    let dest = fresh("no-receipts");
    std::fs::rename(e.bundle.join(RECEIPTS), dest.join(RECEIPTS)).unwrap();
    write_manifest(&e.bundle);
    check_refused(
        verify_receipt_bundle(&e.bundle, &pin(&e.bundle)),
        RefCode::Ref530,
    );
}

#[cfg(unix)]
#[test]
fn an_unlisted_manifest_link_cannot_stand_in_for_the_original_file() {
    let e = export("manifest-link");
    let dest = fresh("outside");
    let expected = pin(&e.bundle);
    let original = dest.join(MANIFEST);
    std::fs::rename(e.bundle.join(MANIFEST), &original).unwrap();
    std::os::unix::fs::symlink(&original, e.bundle.join(MANIFEST)).unwrap();
    check_refused(verify_receipt_bundle(&e.bundle, &expected), RefCode::Ref530);
}

#[cfg(unix)]
#[test]
fn a_receipt_transfer_checks_the_directory_itself_before_import() {
    use std::os::unix::fs::symlink;
    let sender = export("receipt-origin");
    let recipient = fresh("linked-root");
    let expected = pin(&sender.bundle);
    let link = recipient.join("import");
    symlink(&sender.bundle, &link).unwrap();
    check_refused(verify_receipt_bundle(&link, &expected), RefCode::Ref530);
    for (i, leaf) in ["import", "import/", "import/."].iter().enumerate() {
        let args = ["bundle", *leaf, "--receipt-pin", &expected];
        let reply = run(&recipient, &format!("linked-root-{i}"), &args, 8);
        assert_eq!(reply.refusals[0].code, "FWASTE-REF-530");
        assert_eq!(reply.next_actions[0].argv[1..], args);
    }
    let args = ["bundle", "later", "--receipt-pin", &expected];
    symlink(recipient.join("absent"), recipient.join("later")).unwrap();
    let reply = run(&recipient, "linked-absent", &args, 8);
    assert_eq!(reply.refusals[0].code, "FWASTE-REF-530");
    assert_eq!(reply.next_actions[0].argv[1..], args);
    std::fs::rename(&link, recipient.join("original-link")).unwrap();
    std::fs::create_dir(&link).unwrap();
    let args = ["bundle", "import", "--receipt-pin", &expected];
    run(&recipient, "awaiting-local-import", &args, 5);
    copy_dir(&sender.bundle, &link);
    run(&recipient, "regular-import", &args, 0);
}
