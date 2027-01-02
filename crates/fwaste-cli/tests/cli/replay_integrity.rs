//! Reopen a committed journal and a separately exported bundle at a dated
//! cut. Damage only payload bytes, leaving the journal and all markers intact.
use super::*;
use fwaste_ledger::{cas::Cas, journal};

fn compare(step: &str, dir: &Path, args: &[&str], exit: i32) -> Value {
    let (status, env) = checked_in("GATE-LEDGER-01", "BD-015", step, args, Some(dir));
    assert_eq!(status, exit, "{step}: {env:?}");
    if exit == 0 {
        assert!(env.refusals.is_empty());
        env.result.unwrap()
    } else {
        assert_eq!(env.refusals[0].code, "FWASTE-REF-530");
        assert!(!env.next_actions.is_empty());
        assert!(env.receipts.is_empty() && env.result.is_none());
        Value::Null
    }
}

#[test]
fn replay_verifies_only_in_scope_live_payloads_and_the_entire_external_bundle() {
    let s = fresh("replay-integrity");
    let live = s.0.join("live");
    let export = s.0.join("export");
    let head = ledger(&live);
    let rows = journal::records(&live).unwrap();
    let before = std::fs::read(live.join(journal::JOURNAL)).unwrap();
    let cut = TxTime::from_unix_seconds(T0 + 100).to_rfc3339().unwrap();
    let point = ["replay", "live", "--as-known-at", &cut];
    let pair = [
        "replay",
        "diff",
        "--a",
        "live",
        "--b",
        "export",
        "--as-known-at",
        &cut,
    ];
    let check = |step: &str, args: &[&str], code: i32| compare(step, &s.0, args, code);
    check(
        "export-prefix",
        &["receipt", "export", "live", "--out", "export"],
        0,
    );
    let selected = check("initial-prefix", &point, 0);
    let compared = check("initial-diff", &pair, 0);
    for r in [&selected, &compared] {
        assert_eq!(r["entries"], 2);
        assert_eq!(r["head"], rows[1].1.0.to_string());
        assert_ne!(r["head"], head);
    }
    assert_eq!(compared["match"], true);
    assert_eq!(compared["a_bundle_verified"], false);
    assert_eq!(compared["b_bundle_verified"], true);
    let path = |dir: &Path, i: usize| Cas::at(dir).object_path(&rows[i].0.payload.digest);
    let damaged = path(&live, 2);
    let original = std::fs::read(&damaged).unwrap();
    std::fs::write(&damaged, b"future").unwrap();
    assert_eq!(check("before-damage", &point, 0), selected);
    assert_eq!(check("compare-before-damage", &pair, 0), compared);
    check("damaged-head", &["replay", "live"], 8);
    std::fs::write(&damaged, original).unwrap();

    // Damage exactly at the cut. Both historical paths must now refuse.
    let due = path(&live, 1);
    let bytes = std::fs::read(&due).unwrap();
    let mut edited = bytes.clone();
    edited[0] ^= 1;
    std::fs::write(&due, edited).unwrap();
    check("damaged-at-cut", &point, 8);
    check("compare-damaged-at-cut", &pair, 8);
    std::fs::write(&due, bytes).unwrap();
    assert_eq!(check("restored-prefix", &point, 0), selected);
    assert_eq!(check("compare-restored", &pair, 0), compared);

    // Markers cannot silently downgrade a bundle to a live ledger.
    // The bundle's hashes attest even the rows after the requested cut.
    std::fs::write(path(&export, 2), b"changed after export").unwrap();
    check("bad-bundle", &pair, 8);
    assert_eq!(check("live-still-verified", &point, 0), selected);
    std::fs::create_dir(live.join(fwaste_verify::MANIFEST)).unwrap();
    check(
        "bad-marker",
        &["replay", "diff", "--a", "live", "--b", "live"],
        8,
    );
    assert_eq!(std::fs::read(live.join(journal::JOURNAL)).unwrap(), before);
}

#[test]
fn a_missing_payload_on_either_side_never_establishes_a_historical_match() {
    let s = fresh("unavailable-payload");
    let source = s.0.join("live");
    ledger(&source);
    let empty = s.0.join("chain-only");
    std::fs::create_dir(&empty).unwrap();
    std::fs::copy(source.join(journal::JOURNAL), empty.join(journal::JOURNAL)).unwrap();
    let before = TxTime::from_unix_seconds(T0 - 1).to_rfc3339().unwrap();
    let first = TxTime::from_unix_seconds(T0).to_rfc3339().unwrap();
    for (i, (a, b)) in [("live", "chain-only"), ("chain-only", "live")]
        .into_iter()
        .enumerate()
    {
        let read = |time: &str, rc: i32| {
            compare(
                &format!("absent-{i}-{rc}"),
                &s.0,
                &["replay", "diff", "--a", a, "--b", b, "--as-known-at", time],
                rc,
            )
        };
        let r = read(&before, 0);
        assert_eq!(r["entries"], 0);
        assert_eq!(r["head"], fwaste_ledger::StateRoot::genesis().0.to_string());
        read(&first, 8);
    }
    assert!(!empty.join("cas").exists());
}
