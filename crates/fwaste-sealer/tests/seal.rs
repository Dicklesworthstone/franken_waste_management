//! BD-020 (GATE-SEAL-01's arms, as far as one account can show them): seed blocks drawn at commit and never reused
//! within a family, positive replay from the key, a store other accounts could read refused, sealed truth kept in
//! the store under its digest, and the denied-read witness with equal traces for items that exist and items that do
//! not.
//!
//! The other account. Run as root (8 of the build workers), the tests run the sealer binary as `nobody` through
//! `setpriv`: a real second account against a store of mode 0700. Run as an ordinary user, they take every
//! permission off the store instead, which denies the owner the way mode 0700 denies everyone else: the lookup
//! inside the directory is refused before any name is resolved. Either way the denial comes from the kernel. The
//! witness from the deployed agent account is still an install-time step.

mod marks;
use fwaste_sealer::SealerError;
use fwaste_sealer::seeds::{SeedBlock, StreamKey};
use fwaste_sealer::store::{DRAWS, KEY, MARKS, SealedStore, TRUTH};
use fwaste_sealer::truth::TruthParcel;
use fwaste_sealer::witness::witness;
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

/// A scratch directory under `CARGO_TARGET_TMPDIR` holding one store. Dropping it restores the store's
/// mode, so the directory can be removed even after a test that sealed it failed.
struct Scratch {
    root: PathBuf,
    store: PathBuf,
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.root, fs::Permissions::from_mode(0o755));
        let _ = fs::set_permissions(&self.store, fs::Permissions::from_mode(0o700));
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn fresh(name: &str) -> Scratch {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("fwaste-sealer")
        .join(format!("{name}-{}-{n}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    Scratch {
        store: root.join("store"),
        root,
    }
}

/// One parcel of paper: `dry` dry mass of which `carbon` is degradable carbon, and `water`.
fn truth(id: &str, dry: i128, water: i128, carbon: i128) -> TruthParcel {
    TruthParcel {
        id: id.into(),
        dry_by_component: [("paper".to_string(), dry)].into(),
        water,
        degradable_c_remaining: [("paper".to_string(), carbon)].into(),
    }
}

fn req(n: u8) -> String {
    format!("sha256:{}", format!("{n:02x}").repeat(32))
}

fn mode(p: &Path, m: u32) {
    fs::set_permissions(p, fs::Permissions::from_mode(m)).unwrap();
}

fn mark_table(block: &SeedBlock) -> Value {
    let row = |belief: u8, joint: &str| {
        json!({
            "state": req(3), "belief": req(belief), "joint_micros": joint,
            "allocation_micros": {
                "airspace": joint,"book":"500","fleet":"250","liability_tail":"-650",
                "other":"-25","interaction":"-75"
            }
        })
    };
    json!({
        "format":"fwaste.terminal_marks.v1", "block":block,
        "reference_environment":req(5),"evaluator":req(6),
        "objective":{"currency":"USD","level":{"kind":"real","base_year":2026},
           "price_date":"2026-01-01","valued_at":"2026-01-01","curve":"curve-1","boundary":"enterprise"},
        "rows":[row(7,"-148"),row(4,"9007199254740993")]
    })
}

fn evaluator_file(path: &Path, doc: &Value) {
    fs::write(path, serde_json::to_vec_pretty(doc).unwrap()).unwrap();
    mode(path, 0o600);
}

fn lines(store: &Path) -> usize {
    fs::read_to_string(store.join(DRAWS))
        .unwrap()
        .lines()
        .count()
}

const KEYS: [StreamKey<'static>; 3] = [
    StreamKey {
        source: "tonnage",
        entity: "acct-1",
        t: 0,
        episode: 0,
    },
    StreamKey {
        source: "tonnage",
        entity: "acct-1",
        t: 1,
        episode: 0,
    },
    StreamKey {
        source: "price",
        entity: "occ",
        t: 0,
        episode: 3,
    },
];

#[test]
fn blocks_are_drawn_at_commit_and_never_reused_within_a_family() {
    let s = fresh("draw");
    let st = SealedStore::init(&s.store).unwrap();
    let a: Vec<SeedBlock> = (1..=3).map(|n| st.draw("fl-1", &req(n)).unwrap()).collect();
    let b: Vec<SeedBlock> = (4..=5).map(|n| st.draw("fl-2", &req(n)).unwrap()).collect();
    assert_eq!(a.iter().map(|x| x.index).collect::<Vec<_>>(), [0, 1, 2]);
    assert_eq!(b.iter().map(|x| x.index).collect::<Vec<_>>(), [0, 1]);
    assert_eq!(a[1].id(), "sb-fl-1-1");
    // A retry of a committed request returns its block and writes nothing.
    assert_eq!(st.draw("fl-1", &req(2)).unwrap(), a[1]);
    assert_eq!(lines(&s.store), 5);
    // The same request under another family is a conflict, not a fresh block.
    assert!(matches!(
        st.draw("fl-2", &req(1)),
        Err(SealerError::Conflict(_))
    ));
    // Every block's commitment is distinct, and the next draw takes the next index.
    let mut commitments: Vec<_> = a.iter().chain(&b).map(|x| x.commitment.clone()).collect();
    commitments.sort();
    commitments.dedup();
    assert_eq!(commitments.len(), 5);
    assert_eq!(st.draw("fl-1", &req(9)).unwrap().index, 3);
    assert_eq!(st.draws().unwrap().len(), 6);
    // Malformed names are refused before anything is written.
    assert!(matches!(
        st.draw("FL 1", &req(10)),
        Err(SealerError::Usage(_))
    ));
    assert!(matches!(
        st.draw("fl-1", "sha256:abc"),
        Err(SealerError::Usage(_))
    ));
    assert_eq!(lines(&s.store), 6);
}

#[test]
fn a_reopened_store_replays_every_block_and_its_draws_exactly() {
    let s = fresh("replay");
    let st = SealedStore::init(&s.store).unwrap();
    let blocks: Vec<SeedBlock> = (1..=4)
        .map(|n| {
            st.draw(if n % 2 == 0 { "fl-1" } else { "fl-2" }, &req(n))
                .unwrap()
        })
        .collect();
    let before: Vec<Vec<u64>> = blocks
        .iter()
        .map(|b| KEYS.iter().map(|k| st.replay(b).unwrap().draw(k)).collect())
        .collect();
    drop(st);

    let st = SealedStore::open(&s.store).unwrap();
    for (b, want) in blocks.iter().zip(&before) {
        let seed = st.replay(b).unwrap();
        assert_eq!(seed.commitment(), b.commitment);
        // Draws depend on the key alone, not on order: drawn in reverse, the values are the same.
        let got: Vec<u64> = KEYS.iter().rev().map(|k| seed.draw(k)).collect();
        assert_eq!(got.into_iter().rev().collect::<Vec<_>>(), *want);
    }
    // Blocks are independent: no two give the same draw for the same key.
    for (i, x) in before.iter().enumerate() {
        for y in &before[i + 1..] {
            assert_ne!(x, y);
        }
    }
    // A block this store did not draw is not replayed.
    let forged = SeedBlock {
        request: req(99),
        ..blocks[0].clone()
    };
    assert!(matches!(st.replay(&forged), Err(SealerError::Usage(_))));
}

#[test]
fn a_different_key_or_an_edited_log_is_caught_before_any_draw() {
    let s = fresh("corrupt");
    let st = SealedStore::init(&s.store).unwrap();
    st.draw("fl-1", &req(1)).unwrap();
    st.draw("fl-1", &req(2)).unwrap();
    let log = fs::read(s.store.join(DRAWS)).unwrap();
    let key = fs::read(s.store.join(KEY)).unwrap();
    drop(st);

    // Another key: the recorded commitments no longer match.
    let mut other = key.clone();
    other[0] ^= 1;
    fs::write(s.store.join(KEY), &other).unwrap();
    let st = SealedStore::open(&s.store).unwrap();
    assert!(matches!(
        st.draw("fl-1", &req(3)),
        Err(SealerError::Corrupt(_))
    ));
    assert!(matches!(st.draws(), Err(SealerError::Corrupt(_))));
    fs::write(s.store.join(KEY), &key).unwrap();

    // A short key.
    fs::write(s.store.join(KEY), &key[..31]).unwrap();
    assert!(matches!(
        SealedStore::open(&s.store),
        Err(SealerError::Corrupt(_))
    ));
    fs::write(s.store.join(KEY), &key).unwrap();

    // A log whose second block claims the wrong index, and one whose first block is repeated.
    let text = String::from_utf8(log.clone()).unwrap();
    let first = text.lines().next().unwrap();
    for edited in [
        format!(
            "{first}\n{}\n",
            text.lines()
                .nth(1)
                .unwrap()
                .replace("\"index\":1", "\"index\":2")
        ),
        format!("{first}\n{first}\n"),
    ] {
        fs::write(s.store.join(DRAWS), edited).unwrap();
        let st = SealedStore::open(&s.store).unwrap();
        assert!(matches!(
            st.draw("fl-1", &req(3)),
            Err(SealerError::Corrupt(_))
        ));
    }

    // A torn final append was never acknowledged: it is cut off and the draw goes ahead.
    let mut torn = log.clone();
    torn.extend_from_slice(b"{\"commitment\":\"sha256:00");
    fs::write(s.store.join(DRAWS), &torn).unwrap();
    let st = SealedStore::open(&s.store).unwrap();
    assert_eq!(st.draws().unwrap().len(), 2);
    assert_eq!(st.draw("fl-1", &req(3)).unwrap().index, 2);
    assert_eq!(lines(&s.store), 3);
    assert_eq!(st.draws().unwrap().len(), 3);
}

#[test]
fn a_store_other_accounts_could_read_is_refused() {
    let s = fresh("exposed");
    SealedStore::init(&s.store).unwrap();
    for (path, m) in [
        (s.store.clone(), 0o750),
        (s.store.join(KEY), 0o640),
        (s.store.join(DRAWS), 0o604),
    ] {
        let was = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        mode(&path, m);
        match SealedStore::open(&s.store) {
            Err(e @ SealerError::Exposed { .. }) => assert_eq!(e.exit(), 8),
            other => panic!("{} at {m:o}: {:?}", path.display(), other.err()),
        }
        mode(&path, was);
    }
    SealedStore::open(&s.store).unwrap();
    assert!(matches!(
        SealedStore::open(&s.root.join("nowhere")),
        Err(SealerError::Missing(_))
    ));
    assert!(matches!(
        SealedStore::init(&s.store),
        Err(SealerError::Usage(_))
    ));
}

fn sealer(args: &[&str]) -> (Value, i32) {
    output(
        Command::new(env!("CARGO_BIN_EXE_fwaste-sealer")).args(args),
        args,
    )
}

fn output(cmd: &mut Command, args: &[&str]) -> (Value, i32) {
    let out = cmd.output().unwrap();
    assert!(
        out.stderr.is_empty(),
        "sealer diagnostics belong in the JSON response"
    );
    let doc: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "{args:?}: {e}: {} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    (doc, out.status.code().unwrap())
}

/// Whether this process reads past file modes (root, or CAP_DAC_OVERRIDE).
fn privileged(dir: &Path) -> bool {
    let p = dir.join("mode-probe");
    fs::write(&p, b"x").unwrap();
    mode(&p, 0o000);
    let read = fs::read(&p).is_ok();
    mode(&p, 0o600);
    fs::remove_file(&p).unwrap();
    read
}

/// The sealer binary run by an account that does not own the store (module docs). With `hidden`, that account
/// cannot reach the store at all: the store's parent is closed to it as well.
fn as_other(s: &Scratch, hidden: bool, args: &[&str]) -> (Value, i32) {
    let parent = s.store.parent().unwrap();
    if privileged(&s.root) {
        // Start setpriv in the test's own directory. With absolute paths an
        // unrelated private ancestor (e.g. Cargo's tmp/) can deny every
        // lookup, even when the store itself would be visible.
        mode(parent, if hidden { 0o700 } else { 0o711 });
        let mut cmd = Command::new("setpriv");
        cmd.current_dir(parent);
        cmd.args([
            "--reuid=65534",
            "--regid=65534",
            "--clear-groups",
            "--",
            env!("CARGO_BIN_EXE_fwaste-sealer"),
        ])
        .args(args.iter().map(|arg| {
            let path = Path::new(arg);
            path.strip_prefix(parent).unwrap_or(path)
        }));
        output(&mut cmd, args)
    } else {
        let closed = if hidden { parent } else { &s.store };
        let was = fs::metadata(closed).unwrap().permissions().mode() & 0o777;
        mode(closed, 0o000);
        let out = sealer(args);
        mode(closed, was);
        out
    }
}

#[test]
fn another_account_is_denied_every_read_alike_and_refused_with_604() {
    // Force a private ancestor even on workers with a traversable target.
    let mut s = fresh("witness");
    mode(&s.root, 0o700);
    let parent = s.root.join("case");
    fs::create_dir(&parent).unwrap();
    s.store = parent.join("store");
    let st = SealedStore::init(&s.store).unwrap();
    let block = st.draw("fl-1", &req(1)).unwrap();
    let input = parent.join("private.json");
    let bundle = parent.join("public");
    evaluator_file(&input, &mark_table(&block));
    let pin = st.seal_marks(&input, &bundle).unwrap();
    st.put_truth("w-1", &[truth("p1", 100, 40, 30)]).unwrap();
    drop(st);
    let store = s.store.to_str().unwrap();
    let log = fs::read(s.store.join(DRAWS)).unwrap();

    // From the owner the store is readable, so the witness must not call it sealed.
    let own = witness(&s.store);
    assert!(own.reachable && !own.sealed, "{own:?}");
    let answers = |w: &Value| -> Vec<String> {
        w["witness"]["probes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["answer"].as_str().unwrap().to_string())
            .collect()
    };
    let (w, code) = sealer(&["witness", "--store", store]);
    assert_eq!(
        (code, answers(&w)),
        (
            8,
            vec![
                "read".into(),
                "read".into(),
                "read".into(),
                "read".into(),
                "read".into(),
                "missing".into()
            ]
        )
    );

    // From the other account: the store is visible, and the listing, key, log, truth, marks and an item
    // that does not exist are all denied alike.
    let (w, code) = as_other(&s, false, &["witness", "--store", store]);
    assert_eq!(code, 0, "{w}");
    assert_eq!(w["witness"]["reachable"], true);
    assert_eq!(w["witness"]["sealed"], true);
    assert_eq!(answers(&w), ["denied"; 6]);
    assert_eq!(w["witness"]["probes"][4]["item"], MARKS);
    assert_eq!(w["witness"]["probes"][5]["item"], "absent-control");
    // The control: an account that cannot even see the store learns nothing about the store's own mode, so its
    // witness does not report it sealed.
    let (w, code) = as_other(&s, true, &["witness", "--store", store]);
    assert_eq!(code, 8, "{w}");
    assert_eq!(w["witness"]["reachable"], false);
    assert_eq!(w["witness"]["sealed"], false);
    assert_eq!(answers(&w), ["denied"; 6]);

    // The other account's draw is refused with FWASTE-REF-604 (exit 7) in a checked envelope, and writes nothing.
    let (r, code) = as_other(
        &s,
        false,
        &[
            "draw",
            "--store",
            store,
            "--family",
            "fl-1",
            "--request",
            req(2).as_str(),
        ],
    );
    assert_eq!(code, 7, "{r}");
    assert_eq!(r["refusals"][0]["code"], "FWASTE-REF-604");
    assert_eq!(r["verb"], "sealer.draw");
    let env: fwaste_wire::envelope::Envelope = serde_json::from_value(r.clone()).unwrap();
    env.check().unwrap();
    // Asking to replay a block that exists and one that does not gets the same refusal.
    let replay = |i: &str| {
        as_other(
            &s,
            false,
            &["replay", "--store", store, "--family", "fl-1", "--index", i],
        )
    };
    let (a, b) = (replay("0"), replay("7"));
    assert_eq!(a.1, 7);
    assert_eq!(a.0["refusals"], b.0["refusals"]);
    for path in [&bundle, &parent.join("absent")] {
        let (refused, code) = as_other(
            &s,
            false,
            &[
                "replay-marks",
                "--store",
                store,
                "--bundle",
                path.to_str().unwrap(),
                "--receipt",
                &pin.receipt_digest,
            ],
        );
        assert_eq!(code, 7);
        assert_eq!(refused["refusals"], r["refusals"]);
        assert_eq!(refused["next_actions"], r["next_actions"]);
    }
    for path in [&input, &parent.join("absent")] {
        let (refused, code) = as_other(
            &s,
            false,
            &[
                "seal-marks",
                "--store",
                store,
                "--input",
                path.to_str().unwrap(),
                "--out",
                bundle.to_str().unwrap(),
            ],
        );
        assert_eq!(code, 7);
        assert_eq!(refused["refusals"], r["refusals"]);
    }
    assert_eq!(
        fs::metadata(&s.root).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(fs::read(s.store.join(DRAWS)).unwrap(), log);
}

#[test]
fn a_store_with_a_planted_witness_control_is_invalid() {
    let s = fresh("planted");
    SealedStore::init(&s.store).unwrap();
    std::os::unix::fs::symlink("missing", s.store.join("absent-control")).unwrap();
    assert!(matches!(
        SealedStore::open(&s.store),
        Err(SealerError::Corrupt(_))
    ));
}

#[test]
fn the_binary_draws_and_replays() {
    let s = fresh("bin");
    let store = s.store.to_str().unwrap();
    assert_eq!(sealer(&["init", "--store", store]).1, 0);
    let draw = |n: u8| {
        sealer(&[
            "draw",
            "--store",
            store,
            "--family",
            "fl-1",
            "--request",
            req(n).as_str(),
        ])
    };
    let (first, code) = draw(1);
    assert_eq!(code, 0, "{first}");
    assert_eq!(first["block"], "sb-fl-1-0");
    assert_eq!(draw(1).0, first);
    assert_eq!(draw(2).0["block"], "sb-fl-1-1");
    let (replayed, code) = sealer(&[
        "replay", "--store", store, "--family", "fl-1", "--index", "0",
    ]);
    assert_eq!(code, 0, "{replayed}");
    assert_eq!(replayed["commitment"], first["receipt"]["commitment"]);
    assert_eq!(
        sealer(&[
            "replay", "--store", store, "--family", "fl-1", "--index", "5"
        ])
        .1,
        2
    );
    assert_eq!(sealer(&["frobnicate", "--store", store]).1, 2);
    assert_eq!(sealer(&["draw", "--store", store, "--family", "fl-1"]).1, 2);
    assert_eq!(sealer(&["init", "--store", store]).1, 2);
    assert_eq!(
        SealedStore::open(&s.store).unwrap().draws().unwrap().len(),
        2
    );
}

#[test]
fn sealed_truth_is_read_back_only_under_its_digest_and_only_if_it_conserves() {
    let s = fresh("truth");
    let st = SealedStore::init(&s.store).unwrap();
    let whole = truth("load-1", 1_000, 400, 300);
    let parts = whole.split(&[("bale-1", 2), ("bale-2", 1)]).unwrap();
    let digest = st.put_truth("w-1", &parts).unwrap();
    // The same truth seals to the same digest, and reads back exactly under it.
    assert_eq!(st.put_truth("w-1", &parts).unwrap(), digest);
    assert_eq!(st.truth("w-1", &digest).unwrap(), parts);
    let file = s.store.join(TRUTH).join("w-1.json");
    assert_eq!(
        fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        fs::metadata(s.store.join(TRUTH))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    // Reopened, the store reads the same truth.
    let st = SealedStore::open(&s.store).unwrap();
    assert_eq!(st.truth("w-1", &digest).unwrap(), parts);

    // An edited file fails its digest (exit 8) whatever the edit.
    let bytes = fs::read(&file).unwrap();
    // Still canonical, still conserving on its own: one bale's water gains a leading digit.
    let edited =
        String::from_utf8(bytes.clone())
            .unwrap()
            .replacen("\"water\":\"", "\"water\":\"1", 1);
    assert_ne!(edited.as_bytes(), bytes.as_slice());
    fs::write(&file, &edited).unwrap();
    match st.truth("w-1", &digest) {
        Err(e @ SealerError::Corrupt(_)) => assert_eq!(e.exit(), 8),
        other => panic!("{other:?}"),
    }

    // Truth that breaks INV-STREAM-2 is refused with FWASTE-REF-119 even under its own digest, and is never sealed.
    let mut bad = parts.clone();
    bad[0].degradable_c_remaining.insert("paper".into(), 10_000);
    let bad_bytes = fwaste_wire::canonical::to_canonical_bytes(&bad).unwrap();
    fs::write(&file, &bad_bytes).unwrap();
    let bad_digest = {
        use sha2::{Digest as _, Sha256};
        let h = Sha256::digest(&bad_bytes);
        format!(
            "sha256:{}",
            h.iter().map(|b| format!("{b:02x}")).collect::<String>()
        )
    };
    let refused = |r: Result<_, SealerError>| match r {
        Err(SealerError::Refused(r)) => r.code.code().to_string(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        refused(st.truth("w-1", &bad_digest).map(|_| ())),
        "FWASTE-REF-119"
    );
    assert_eq!(
        refused(st.put_truth("w-2", &bad).map(|_| ())),
        "FWASTE-REF-119"
    );
    assert!(!s.store.join(TRUTH).join("w-2.json").exists());

    // A parcel id twice, a bad world id and an unsealed world are usage errors and a missing item.
    assert!(matches!(
        st.put_truth("w-3", &[parts[0].clone(), parts[0].clone()]),
        Err(SealerError::Usage(_))
    ));
    assert!(matches!(
        st.put_truth("../w", &parts),
        Err(SealerError::Usage(_))
    ));
    assert!(matches!(
        st.truth("w-9", &digest),
        Err(SealerError::Missing(_))
    ));
}
