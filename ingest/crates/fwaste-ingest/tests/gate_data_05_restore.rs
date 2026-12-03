//! BD-006 / GATE-DATA-05 tests: backup + restore drill to identical committed prefix digest,
//! tamper detection (REF-530), authorized payload expiry leaving explicit `Expired` (REF-511,
//! never a cache hit), expired tenant export retention lease refusal (REF-511), and circular
//! validation refusal (FWASTE-REF-251, exit 3).

use fwaste_core::time::{Date, TxTime};
use fwaste_ingest::mirror::{ExportLease, MirrorStore, SnapshotInput};
use fwaste_ingest::sentinel::{SubmissionProvenance, check_independent_validation};
use fwaste_ingest::sources::{FetchStatus, KnownAtCut, LicenceTier};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let base = std::env::var_os("CARGO_TARGET_TMPDIR")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = base.join(format!("fwaste-bd006-{tag}-{}-{n}", std::process::id()));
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

fn input(source: &str, known: &str, status: FetchStatus) -> SnapshotInput {
    SnapshotInput {
        source: source.into(),
        url: format!("https://example.gov/{source}"),
        retrieval_time: known.into(),
        http_status: Some(200),
        headers: BTreeMap::new(),
        tier: LicenceTier::T1,
        rights_ref: "rights:epa.ghgrp_hh_tt@ry2023".into(),
        parser_version: "p1".into(),
        valid_from: Date::parse("2026-12-01").unwrap(),
        known_from: TxTime::parse(known).unwrap(),
        status,
        provenance: Some("gate-data-05-test".into()),
        baseline_immutable: false,
        quarantine_detail: if status.is_readable() {
            None
        } else {
            Some("test quarantine reason".into())
        },
    }
}

#[test]
fn gate_data_05_backup_and_restore_drill_replays_to_identical_committed_prefix() {
    let tmp = TempDir::new("restore-drill");
    let orig_dir = tmp.path().join("orig");
    let backup_dir = tmp.path().join("backup");
    let restored_dir = tmp.path().join("restored");

    let store = MirrorStore::open(&orig_dir).expect("open orig store");
    let s1 = store
        .put_snapshot(
            &input(
                "epa.ghgrp_hh_tt",
                "2026-12-01T08:00:00Z",
                FetchStatus::Admitted,
            ),
            b"ghgrp-hh-ry2023-bytes\n",
        )
        .expect("put s1");
    let s2 = store
        .put_snapshot(
            &input("epa.lmop", "2026-12-01T08:05:00Z", FetchStatus::Admitted),
            b"lmop-sep-2024-bytes\n",
        )
        .expect("put s2");
    let _s3 = store
        .put_snapshot(
            &input("ca.swis", "2026-12-01T08:10:00Z", FetchStatus::FetchFailed),
            b"http-503-error-body",
        )
        .expect("put s3");

    let orig_prefix = store
        .backup(&backup_dir, None, TxTime::from_unix_seconds(0))
        .expect("backup store");
    assert!(orig_prefix.starts_with("sha256:"));
    assert!(backup_dir.join("MANIFEST.sha256").is_file());

    // Rebuild completely from backup into fresh directory (never touching orig_dir/mirror.db).
    let (restored, report) =
        MirrorStore::restore_drill(&backup_dir, &restored_dir, Some(&orig_prefix))
            .expect("restore drill must succeed");

    assert!(report.prefix_matches);
    assert_eq!(report.backup_prefix_digest, orig_prefix);
    assert_eq!(report.restored_prefix_digest, orig_prefix);
    assert_eq!(report.snapshots_replayed, 3);
    assert_eq!(report.payloads_verified, 3);
    assert_eq!(report.payloads_expired, 0);
    assert_eq!(report.quarantine_tasks_replayed, 1);

    // Verify restored store serves byte-identical payloads and propagates REF-256 on s3.
    let cut = KnownAtCut::parse("2026-12-01T08:10:00Z").unwrap();
    let (got1, b1) = restored.read_latest_at("epa.ghgrp_hh_tt", cut).unwrap();
    assert_eq!(got1.id, s1.id);
    assert_eq!(b1, b"ghgrp-hh-ry2023-bytes\n");

    let (got2, b2) = restored.read_latest_at("epa.lmop", cut).unwrap();
    assert_eq!(got2.id, s2.id);
    assert_eq!(b2, b"lmop-sep-2024-bytes\n");

    let err3 = restored
        .read_latest_at("ca.swis", cut)
        .expect_err("restored FetchFailed snapshot must still refuse with REF-256");
    assert_eq!(err3.refusal().unwrap().code_str(), "FWASTE-REF-256");
}

#[test]
fn gate_data_05_tampered_backup_refused_with_ref_530() {
    let tmp = TempDir::new("tampered-backup");
    let store = MirrorStore::open(&tmp.path().join("orig")).unwrap();
    store
        .put_snapshot(
            &input("epa.lmop", "2026-12-01T08:00:00Z", FetchStatus::Admitted),
            b"clean-lmop-payload\n",
        )
        .unwrap();
    let backup_dir = tmp.path().join("backup");
    let prefix = store
        .backup(&backup_dir, None, TxTime::from_unix_seconds(0))
        .unwrap();

    // Tamper 1 byte of snapshots.jsonl in backup_dir.
    let log_path = backup_dir.join("snapshots.jsonl");
    let mut text = fs::read_to_string(&log_path).unwrap();
    text.push(' ');
    fs::write(&log_path, text).unwrap();

    let err = MirrorStore::restore_drill(&backup_dir, &tmp.path().join("target"), Some(&prefix))
        .expect_err("tampered backup must fail restore drill");
    let r = err.refusal().expect("typed refusal");
    assert_eq!(r.code_str(), "FWASTE-REF-530");
    assert_eq!(r.exit().code(), 8);
}

#[test]
fn gate_data_05_authorized_payload_expiry_is_explicit_expired_never_cache_hit() {
    let tmp = TempDir::new("payload-expiry");
    let orig_dir = tmp.path().join("orig");
    let backup_dir = tmp.path().join("backup");
    let restored_dir = tmp.path().join("restored");

    let store = MirrorStore::open(&orig_dir).unwrap();
    let s1 = store
        .put_snapshot(
            &input(
                "tenant.scale_tickets",
                "2026-12-01T09:00:00Z",
                FetchStatus::Admitted,
            ),
            b"ticket_id,tons\nT1,22.4\n",
        )
        .unwrap();

    // Authorized payload expiry removes payload bytes and records explicit PayloadExpiry.
    let exp = store
        .expire_payload(
            &s1.cas_digest,
            "tenant-dpo@operator",
            "retention window ended per contract A15",
            TxTime::parse("2026-12-02T00:00:00Z").unwrap(),
        )
        .expect("authorized expiry succeeds");
    assert_eq!(exp.cas_digest, s1.cas_digest);

    // Reading the expired snapshot MUST return explicit FWASTE-REF-511 (exit 5), NEVER a cache hit!
    let cut = KnownAtCut::parse("2026-12-02T01:00:00Z").unwrap();
    let err = store
        .read_latest_at("tenant.scale_tickets", cut)
        .expect_err("expired payload must refuse with REF-511");
    let r = err.refusal().expect("typed refusal");
    assert_eq!(r.code_str(), "FWASTE-REF-511");
    assert_eq!(r.exit().code(), 5);

    // Backup & restore drill after expiry MUST preserve Expired state and match committed prefix!
    let prefix = store
        .backup(&backup_dir, None, TxTime::from_unix_seconds(0))
        .unwrap();
    let (restored, report) =
        MirrorStore::restore_drill(&backup_dir, &restored_dir, Some(&prefix)).unwrap();
    assert!(report.prefix_matches);
    assert_eq!(report.payloads_expired, 1);
    assert_eq!(report.payloads_verified, 0);

    let err_after_restore = restored
        .read_latest_at("tenant.scale_tickets", cut)
        .expect_err("restored expired payload must still refuse with REF-511");
    assert_eq!(
        err_after_restore.refusal().unwrap().code_str(),
        "FWASTE-REF-511"
    );
}

#[test]
fn gate_data_05_expired_retention_lease_refused_with_ref_511() {
    let tmp = TempDir::new("export-lease");
    let store = MirrorStore::open(tmp.path()).unwrap();

    let lease = ExportLease::new(
        "lease-2026-q4",
        "tenant:alpha/exports",
        TxTime::parse("2026-12-01T12:00:00Z").unwrap(),
        "operator-privacy-officer",
    );
    store.register_export_lease(&lease).unwrap();

    // Active before expiry -> admitted.
    let active = store
        .verify_export_lease(
            "lease-2026-q4",
            TxTime::parse("2026-12-01T11:59:59Z").unwrap(),
        )
        .expect("active lease admitted");
    assert_eq!(active.lease_id, "lease-2026-q4");

    // At or after expiry -> refused with FWASTE-REF-511 (exit 5).
    let err = store
        .verify_export_lease(
            "lease-2026-q4",
            TxTime::parse("2026-12-01T12:00:00Z").unwrap(),
        )
        .expect_err("expired retention lease must be refused");
    let r = err.refusal().unwrap();
    assert_eq!(r.code_str(), "FWASTE-REF-511");
    assert_eq!(r.exit().code(), 5);
}

#[test]
fn ref_251_circular_validation_refused_with_exit_3_and_next_action() {
    let left = SubmissionProvenance {
        source_id: "epa.ghgrp_hh".into(),
        reporter_id: "fac-1001234".into(),
        submission_id: "ry2023-sub-991".into(),
    };
    let same = SubmissionProvenance {
        source_id: "epa.lmop".into(),
        reporter_id: "fac-1001234".into(),
        submission_id: "ry2023-sub-991".into(),
    };
    let independent = SubmissionProvenance {
        source_id: "tx.tceq_as187".into(),
        reporter_id: "tceq-msw-2201".into(),
        submission_id: "fy2023-annual-01".into(),
    };

    // Independent reporters pass.
    check_independent_validation(&left, &independent).expect("independent reporters pass");

    // Same reporter + submission -> FWASTE-REF-251 (exit 3, next `fwaste twin bench plan`).
    let err = check_independent_validation(&left, &same)
        .expect_err("circular validation must raise REF-251");
    let r = err.refusal().expect("typed REF-251");
    assert_eq!(r.code_str(), "FWASTE-REF-251");
    assert_eq!(r.exit().code(), 3);
    let env = r.envelope("twin bench check", "2026-12-02");
    assert_eq!(env.refusals[0].code, "FWASTE-REF-251");
    assert_eq!(
        env.next_actions[0].argv,
        vec!["fwaste", "twin", "bench", "plan"]
    );
}

#[test]
fn fresh_eyes_restore_drill_preserves_leases_rejects_traversal_and_expire_is_idempotent() {
    let tmp = TempDir::new("fresh-eyes-restore");
    let src_dir = tmp.path().join("src");
    let backup_dir = tmp.path().join("backup");
    let restored_dir = tmp.path().join("restored");

    let store = MirrorStore::open(&src_dir).expect("open store");
    let snap = store
        .put_snapshot(
            &input("epa.lmop", "2026-12-01T10:00:00Z", FetchStatus::Admitted),
            b"site,tons\nS1,100\n",
        )
        .expect("put snapshot");

    // Register a lease and verify it survives backup + restore_drill!
    let lease = ExportLease::new(
        "lease-survives-restore",
        "tenant:beta",
        TxTime::parse("2026-12-31T00:00:00Z").unwrap(),
        "dpo@operator",
    );
    store.register_export_lease(&lease).expect("register lease");

    // Calling expire_payload twice must be idempotent and leave prefix_digest identical.
    let exp_at = TxTime::parse("2026-12-02T00:00:00Z").unwrap();
    store
        .expire_payload(&snap.cas_digest, "dpo@operator", "retention", exp_at)
        .expect("first expire");
    let p1 = store.prefix_digest().expect("prefix after 1st expire");
    store
        .expire_payload(&snap.cas_digest, "dpo@operator", "retention", exp_at)
        .expect("second expire idempotent");
    let p2 = store.prefix_digest().expect("prefix after 2nd expire");
    assert_eq!(
        p1, p2,
        "repeated expire_payload must not drift prefix_digest"
    );

    let bp = store
        .backup(
            &backup_dir,
            Some(&lease),
            TxTime::parse("2026-12-02T01:00:00Z").unwrap(),
        )
        .expect("backup");
    let (restored, report) =
        MirrorStore::restore_drill(&backup_dir, &restored_dir, Some(&bp)).expect("restore drill");
    assert!(report.prefix_matches);
    let restored_lease = restored
        .verify_export_lease(
            "lease-survives-restore",
            TxTime::parse("2026-12-15T00:00:00Z").unwrap(),
        )
        .expect("export lease must survive restore_drill");
    assert_eq!(restored_lease.lease_id, "lease-survives-restore");

    // Planted path traversal in MANIFEST.sha256 MUST be rejected with FWASTE-REF-530!
    let bad_backup = tmp.path().join("bad-backup");
    fs::create_dir_all(&bad_backup).unwrap();
    fs::write(
        bad_backup.join("MANIFEST.sha256"),
        format!("{}  ../escape.txt\n", "0".repeat(64)),
    )
    .unwrap();
    let bad_target = tmp.path().join("bad-target");
    let err = MirrorStore::restore_drill(&bad_backup, &bad_target, None)
        .expect_err("path traversal in MANIFEST.sha256 must refuse");
    assert_eq!(err.refusal().unwrap().code_str(), "FWASTE-REF-530");
}
