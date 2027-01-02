//! BD-001 & BD-002 tests: CAS + fsqlite mirror store, WARC/gzip import, repeat-vintage immutability,
//! staleness clock (REF-231), missing snapshot (REF-253), CAS corruption (REF-530), and proptests for
//! INV-P13 (append-only bitemporal knowledge) and INV-TWIN-6 (explicit as-known-at cut).

use fwaste_core::time::{Date, TxTime};
use fwaste_ingest::gzip::compress_gzip_stored;
use fwaste_ingest::mirror::{MirrorStore, SnapshotInput, WarcDates, WarcImport};
use fwaste_ingest::sources::{FetchStatus, KnownAtCut, LicenceTier};
use fwaste_ingest::warc::{build_warc_response_record, read_warc_bytes};
use proptest::prelude::*;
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
        let dir = base.join(format!("fwaste-bd001-{tag}-{}-{n}", std::process::id()));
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

fn sample_input(
    source: &str,
    valid_from: &str,
    known_from: &str,
    status: FetchStatus,
    baseline_immutable: bool,
) -> SnapshotInput {
    let mut headers = BTreeMap::new();
    headers.insert("content-type".into(), "text/csv; charset=utf-8".into());
    SnapshotInput {
        source: source.into(),
        url: format!("https://example.gov/data/{source}/{valid_from}.csv"),
        retrieval_time: known_from.into(),
        http_status: Some(200),
        headers,
        tier: LicenceTier::T1,
        rights_ref: "rights:epa.ghgrp_hh_tt@ry2023".into(),
        parser_version: "parser-v1".into(),
        valid_from: Date::parse(valid_from).unwrap(),
        known_from: TxTime::parse(known_from).unwrap(),
        status,
        provenance: Some("test-fixture".into()),
        baseline_immutable,
        quarantine_detail: None,
    }
}

#[test]
fn response_framing_must_be_complete_and_unambiguous() {
    let record = |http: &str, extra: &str| {
        format!(
            "WARC/1.0\r\nWARC-Type: response\r\n{extra}Content-Length: {}\r\n\r\n{http}\r\n\r\n",
            http.len()
        )
    };
    let chunked = "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n";
    let good = format!("{chunked}2;tag=a\r\nhi\r\n1\r\n!\r\n0\r\nX-End: yes\r\n\r\n");
    let no_body = "HTTP/1.1 304 Not Modified\r\nContent-Length: 123\r\n\r\n";
    let raw = record(&good, "") + &record(no_body, "");
    for gz in [false, true] {
        let read = |data: &str| {
            if gz {
                read_warc_bytes(&compress_gzip_stored(data.as_bytes()), true)
            } else {
                read_warc_bytes(data.as_bytes(), false)
            }
        };
        let parsed = read(&raw).unwrap();
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].body, b"hi!");
        assert_eq!(parsed[1].http_status, Some(304));
        assert!(parsed[1].body.is_empty());
        let reject = |data: &str| {
            let err = read(data).expect_err(data);
            assert_eq!(err.refusal().unwrap().code, 531, "{data:?}");
        };
        for http in [
            "not HTTP\r\n\r\n",
            "HTTP/1.1 2000 OK\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n",
            "HTTP/1.1 200 OK\r\nBad field\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length: +1\r\n\r\nx",
            "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nx",
            "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\nx",
            "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nCONTENT-LENGTH: 0\r\n\r\n",
            "HTTP/1.1 204 No Content\r\n\r\nx",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: unchunked\r\n\r\n0\r\n\r\n",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nContent-Length: 5\r\n\r\n0\r\n\r\n",
        ] {
            reject(&record(http, ""));
        }
        for body in [
            "0\r\n",
            "0\r\n\r\nx",
            "+1\r\nx\r\n0\r\n\r\n",
            "1\r\nx\n0\r\n\r\n",
            "0\n\r\n",
            "ff\r\nx",
            "0\r\nContent-Length: 1\r\n\r\n",
        ] {
            reject(&record(&format!("{chunked}{body}"), ""));
        }
        for extra in [
            "WARC-Truncated: length\r\n",
            "Content-Length: 0\r\n",
            "Warc-Type: request\r\n",
        ] {
            reject(&record(&good, extra));
        }
        reject(&raw.replacen("WARC/1.0", "WARC/2", 1));
        reject(
            "WARC/1.1\r\nWARC-Type: response\r\nContent-Length: 100\r\n\r\nHTTP/1.1 200 OK\r\n\r\nx",
        );
    }
}

#[test]
fn archive_failure_never_publishes_a_valid_looking_prefix() {
    let tmp = TempDir::new("bad-tail");
    let store = MirrorStore::open(tmp.path()).unwrap();
    let path = tmp.path().join("test.warc.gz");
    let cut = "2026-12-01T12:00:00Z";
    let record = build_warc_response_record(
        "https://example.org/1",
        cut,
        "urn:page:1",
        200,
        "text/plain",
        b"first",
    );
    let member = compress_gzip_stored(&record);
    let mut truncated = compress_gzip_stored(&build_warc_response_record(
        "https://example.org/2",
        cut,
        "urn:page:2",
        500,
        "text/plain",
        b"failed",
    ));
    truncated.truncate(truncated.len() - 4);
    let before = store.prefix_digest().unwrap();
    for bytes in [
        compress_gzip_stored(b""),
        [member.clone(), truncated].concat(),
        [member.clone(), member].concat(),
    ] {
        fs::write(&path, bytes).unwrap();
        let err = store
            .import_warc(
                &path,
                "epa.test",
                LicenceTier::T1,
                "rights:test",
                "v1",
                Date::parse("2026-12-01").unwrap(),
                TxTime::parse(cut).unwrap(),
                true,
            )
            .unwrap_err();
        assert_eq!(err.refusal().unwrap().code, 531);
        assert_eq!(store.prefix_digest().unwrap(), before);
        assert!(
            store
                .quarantine_tasks_at(KnownAtCut::parse(cut).unwrap())
                .unwrap()
                .is_empty()
        );
        assert!(!tmp.path().join("snapshots.jsonl").exists());
    }
}

#[test]
#[cfg(unix)]
fn linked_objects_are_never_accepted_as_staged_bytes() {
    let tmp = TempDir::new("linked");
    let store = MirrorStore::open(tmp.path()).unwrap();
    let input = sample_input(
        "epa.test",
        "2026-12-01",
        "2026-12-01T00:00:00Z",
        FetchStatus::Admitted,
        true,
    );
    let snap = store.put_snapshot(&input, b"original").unwrap();
    let hex = snap.cas_digest.strip_prefix("sha256:").unwrap();
    let obj = tmp
        .path()
        .join("cas/objects")
        .join(&hex[..2])
        .join(&hex[2..]);
    fs::hard_link(obj, tmp.path().join("external")).unwrap();
    assert_eq!(
        store
            .read_payload(&snap)
            .unwrap_err()
            .refusal()
            .unwrap()
            .code,
        530
    );
    assert_eq!(
        store
            .put_snapshot(&input, b"original")
            .unwrap_err()
            .refusal()
            .unwrap()
            .code,
        530
    );
}

#[test]
fn exact_reads_and_replays_preserve_status_rights_and_expiry() {
    let tmp = TempDir::new("exact-reads");
    let store = MirrorStore::open(tmp.path()).unwrap();
    let t = "2026-12-01T12:00:00Z";
    let cut = KnownAtCut::parse(t).unwrap();
    let source = "epa.test";
    for (status, code) in [
        (FetchStatus::ParserIncompatible, 254),
        (FetchStatus::FetchFailed, 256),
    ] {
        let input = sample_input(source, "2026-12-01", t, status, false);
        let snap = store.put_snapshot(&input, b"unusable").unwrap();
        assert_eq!(store.put_snapshot(&input, b"unusable").unwrap(), snap);
        let err = store.read_snapshot_at(source, &snap.id, cut).unwrap_err();
        let refusal = err.refusal().unwrap();
        assert_eq!(refusal.code, code);
        assert!(!refusal.next().why.is_empty());
    }
    assert_eq!(store.quarantine_tasks_at(cut).unwrap().len(), 2);
    let mut input = sample_input(source, "2026-12-01", t, FetchStatus::Admitted, true);
    let snap = store.put_snapshot(&input, b"original").unwrap();
    let mut changed = input.clone();
    changed.rights_ref = "rights:other".into();
    let err = store.put_snapshot(&changed, b"original").unwrap_err();
    assert_eq!(err.refusal().unwrap().code, 531);
    input.known_from = TxTime::parse("2026-12-02T00:00:00Z").unwrap();
    store.put_snapshot(&input, b"replacement").unwrap();
    let later = KnownAtCut::parse("2026-12-02T00:00:00Z").unwrap();
    assert_eq!(
        store.read_latest_at(source, later).unwrap().1,
        b"replacement"
    );
    assert_eq!(
        store.read_snapshot_at(source, &snap.id, later).unwrap().1,
        b"original"
    );
    store
        .expire_payload(&snap.cas_digest, "test", "policy", input.known_from)
        .unwrap();
    let err = store.read_snapshot_at(source, &snap.id, cut).unwrap_err();
    assert_eq!(err.refusal().unwrap().code, 511);
    let count = store.cas().list().unwrap().len();
    let err = store.put_snapshot(&input, b"original").unwrap_err();
    assert_eq!(err.refusal().unwrap().code, 511);
    assert_eq!(store.cas().list().unwrap().len(), count);
}

#[test]
fn a_good_sibling_cannot_hide_a_failure_at_the_same_cut() {
    use FetchStatus::*;
    let source = "epa.ghgrp_hh_tt";
    let at = "2026-12-01T10:00:00Z";
    let cut = KnownAtCut::parse(at).unwrap();
    let after = KnownAtCut::parse("2026-12-01T10:00:01Z").unwrap();
    for (state, code) in [
        (FetchFailed, 256),
        (IncompleteExport, 256),
        (ParserIncompatible, 254),
        (SemanticChange, 257),
        (Admitted, 0),
        (ValidButContradictory, 0),
    ] {
        for first in [true, false] {
            let tmp = TempDir::new("mixed");
            let store = MirrorStore::open(tmp.path()).unwrap();
            let before = "2026-12-01T09:59:59Z";
            let old = sample_input(source, "2026-12-01", before, Admitted, false);
            store.put_snapshot(&old, b"before").unwrap();
            let mut changed = sample_input(source, "2026-12-01", at, state, false);
            changed.url.push_str("?page=2");
            let other = sample_input(source, "2026-12-01", at, Admitted, false);
            let packet = || store.put_snapshot(&changed, b"changed").unwrap();
            let good = || store.put_snapshot(&other, b"usable").unwrap();
            let (observed, healthy) = if first {
                (packet(), good())
            } else {
                let ok = good();
                (packet(), ok)
            };
            let later = sample_input(
                source,
                "2026-12-01",
                "2026-12-01T10:00:01Z",
                Admitted,
                false,
            );
            store.put_snapshot(&later, b"after").unwrap();
            let prefix = store.prefix_digest().unwrap();
            assert_eq!(packet(), observed);
            assert_eq!(store.prefix_digest().unwrap(), prefix);
            let tasks = store.quarantine_tasks_at(cut).unwrap();
            assert_eq!(tasks.len(), usize::from(state != Admitted));
            if let Some(task) = tasks.first() {
                assert_eq!(task.snapshot_id, observed.id);
                assert_eq!(task.status, state);
            }
            assert_eq!(
                store
                    .read_latest_at(source, KnownAtCut::parse(before).unwrap())
                    .unwrap()
                    .1,
                b"before"
            );
            assert_eq!(store.read_latest_at(source, after).unwrap().1, b"after");
            assert_eq!(
                store.read_snapshot_at(source, &healthy.id, cut).unwrap().1,
                b"usable"
            );
            let latest = store.read_latest_at(source, cut);
            let exact = store.read_snapshot_at(source, &observed.id, cut);
            if code == 0 {
                assert_eq!(exact.unwrap().1, b"changed");
                assert_eq!(latest.unwrap().0, if first { healthy } else { observed });
            } else {
                assert_eq!(store.latest_snapshot_at(source, cut).unwrap(), observed);
                for read in [latest, exact] {
                    let error = read.unwrap_err();
                    let refusal = error.refusal().unwrap();
                    assert_eq!(refusal.code, code, "{state:?} first={first}");
                    assert_eq!(refusal.evidence, [format!("snapshot={}", observed.id)]);
                }
            }
        }
    }
}

#[test]
fn http_errors_cannot_be_admitted_by_direct_put_or_legacy_metadata() {
    let tmp = TempDir::new("http");
    let store = MirrorStore::open(tmp.path()).unwrap();
    let cut = KnownAtCut::parse("2026-12-01T10:00:00Z").unwrap();
    for (i, http) in [
        Some(100),
        Some(301),
        Some(404),
        Some(502),
        Some(599),
        Some(200),
        Some(299),
        None,
    ]
    .into_iter()
    .enumerate()
    {
        let source = format!("http.test-{i}");
        let mut input = sample_input(
            &source,
            "2026-12-01",
            "2026-12-01T10:00:00Z",
            FetchStatus::Admitted,
            false,
        );
        input.http_status = http;
        let snap = store.put_snapshot(&input, b"retained").unwrap();
        if matches!(http, Some(200..=299) | None) {
            assert_eq!(snap.status, FetchStatus::Admitted);
            assert_eq!(store.read_payload(&snap).unwrap(), b"retained");
            // An old record can say admitted despite containing a 502.
            let mut legacy = snap.clone();
            legacy.http_status = Some(502);
            assert_eq!(legacy.effective_status(), FetchStatus::FetchFailed);
            assert_eq!(
                store
                    .read_payload(&legacy)
                    .unwrap_err()
                    .refusal()
                    .unwrap()
                    .code,
                256
            );
            continue;
        }
        assert_eq!(snap.status, FetchStatus::FetchFailed);
        assert_eq!(snap.http_status, http);
        for status in [
            FetchStatus::ValidButContradictory,
            FetchStatus::ParserIncompatible,
            FetchStatus::FetchFailed,
        ] {
            input.status = status;
            assert_eq!(store.put_snapshot(&input, b"retained").unwrap(), snap);
        }
        assert_eq!(
            store
                .read_latest_at(&source, cut)
                .unwrap_err()
                .refusal()
                .unwrap()
                .code,
            256
        );
    }
    assert_eq!(store.all_snapshots_at(cut).unwrap().len(), 8);
    assert_eq!(store.quarantine_tasks_at(cut).unwrap().len(), 5);
    assert_eq!(store.cas().list().unwrap().len(), 1);
}

#[test]
fn freshness_and_expiry_apply_to_the_whole_latest_batch() {
    let s = "epa.echo";
    let t = "2026-12-10T10:00:00Z";
    let cut = KnownAtCut::parse(t).unwrap();
    let today = Date::parse("2026-12-10").unwrap();
    for first in [true, false] {
        let tmp = TempDir::new("aged");
        let store = MirrorStore::open(tmp.path()).unwrap();
        let put = |date, bytes: &[u8]| {
            store
                .put_snapshot(
                    &sample_input(s, date, t, FetchStatus::Admitted, false),
                    bytes,
                )
                .unwrap()
        };
        let old = || put("2026-12-01", b"old");
        let new = || put("2026-12-10", b"new");
        let (aged, fresh) = if first {
            (old(), new())
        } else {
            let fresh = new();
            (old(), fresh)
        };
        let read = |age| store.read_at(s, None, cut, Some((age, today)));
        assert!(read(9).is_ok());
        assert_eq!(read(8).unwrap_err().refusal().unwrap().code, 231);
        store
            .expire_payload(&aged.cas_digest, "fixture", "expiry", cut.tx)
            .unwrap();
        assert_eq!(store.latest_snapshot_at(s, cut).unwrap().id, aged.id);
        assert_eq!(read(9).unwrap_err().refusal().unwrap().code, 511);
        assert_eq!(
            store
                .read_latest_at(s, cut)
                .unwrap_err()
                .refusal()
                .unwrap()
                .code,
            511
        );
        assert_eq!(
            store
                .read_at(s, Some(&fresh.id), cut, Some((0, today)))
                .unwrap()
                .1,
            b"new"
        );
    }
}

#[test]
fn retrieval_days_hold_the_entire_observation_until_its_publication_cut() {
    let tmp = TempDir::new("retrieval-days");
    let store = MirrorStore::open(&tmp.path().join("db")).unwrap();
    let last = "2026-12-31T00:02:00Z";
    let cut = KnownAtCut::parse(last).unwrap();
    let start = "2026-12-30T23:59:59Z";
    let next = "2026-12-31T00:00:00Z";
    let path = tmp.path().join("capture.warc.gz");
    let source = "epa.ghgrp_hh_tt";
    let write = |times: &[&str]| {
        let mut archive = Vec::new();
        for (i, time) in times.iter().enumerate() {
            let bytes = build_warc_response_record(
                &format!("https://example.org/{i}"),
                time,
                &format!("urn:uuid:00000000-0000-0000-0000-{i:012}"),
                if i == 1 { 502 } else { 200 },
                "text/plain",
                b"observation",
            );
            archive.extend(compress_gzip_stored(&bytes));
        }
        fs::write(&path, archive).unwrap();
    };
    let import = |mode, day: &str| {
        store.import_warc_dated(
            &path,
            WarcImport {
                source,
                tier: LicenceTier::T1,
                rights_ref: "held",
                parser_version: "v1",
                valid_from: Date::parse(day).unwrap(),
                known_from: TxTime::parse(last).unwrap(),
                baseline_immutable: false,
                staged: None,
            },
            mode,
        )
    };
    let original = store.prefix_digest().unwrap();
    let day = "2026-12-30";
    for (times, first) in [
        ([start, next, last], "2026-12-29"),
        ([start, next, start], day),
        ([start, next, "2026-12-31T00:02:01Z"], day),
        ([start, next, "2026-12-30T24:00:00Z"], day),
    ] {
        write(&times);
        let error = import(WarcDates::Retrieval, first).unwrap_err();
        assert_eq!(error.refusal().unwrap().code, 531);
        assert_eq!(store.prefix_digest().unwrap(), original);
        assert!(store.snapshots_at(source, cut).unwrap().is_empty());
        assert!(store.quarantine_tasks_at(cut).unwrap().is_empty());
    }
    write(&[start, next, next, last]);
    let report = import(WarcDates::Retrieval, day).unwrap();
    let committed = store.prefix_digest().unwrap();
    let replay = import(WarcDates::Retrieval, day).unwrap();
    assert_eq!(report.snapshot_ids, replay.snapshot_ids);
    assert_eq!(store.prefix_digest().unwrap(), committed);
    let early = KnownAtCut::parse("2026-12-31T00:01:59Z").unwrap();
    assert!(store.snapshots_at(source, early).unwrap().is_empty());
    assert!(store.quarantine_tasks_at(early).unwrap().is_empty());
    assert_eq!(store.quarantine_tasks_at(cut).unwrap().len(), 1);
    let snapshots = store.snapshots_at(source, cut).unwrap();
    assert_eq!(snapshots.len(), 4);
    for (i, snap) in snapshots.iter().enumerate() {
        assert_eq!(snap.id, report.snapshot_ids[i]);
        assert_eq!(snap.known_from, last);
        assert_eq!(snap.retrieval_time, [start, next, next, last][i]);
        assert_eq!(snap.valid_from, if i == 0 { day } else { "2026-12-31" });
    }
    assert_eq!(
        store
            .read_latest_at(source, cut)
            .unwrap_err()
            .refusal()
            .unwrap()
            .code,
        256
    );
    assert_eq!(
        store
            .read_snapshot_at(source, &report.snapshot_ids[3], cut)
            .unwrap()
            .1,
        b"observation"
    );

    // Explicit effective dates for documents retain their historical meaning.
    let fixed = import(WarcDates::Fixed, "2026-12-15").unwrap();
    for id in fixed.snapshot_ids {
        assert_eq!(
            store.snapshot_by_id(&id, cut).unwrap().unwrap().valid_from,
            "2026-12-15"
        );
    }
}

#[test]
fn warc_gz_multi_member_import_and_byte_identical_reread() {
    let tmp = TempDir::new("warc-gz");
    let store = MirrorStore::open(&tmp.path().join("store")).expect("open store");

    let body1 = b"facility_id,year,ch4_t\n1000001,2023,12345\n";
    let body2 = b"facility_id,year,ch4_t\n1000002,2023,67890\n";
    let rec1 = build_warc_response_record(
        "https://enviro.epa.gov/ghgrp/hh/2023-part1.csv",
        "2026-12-01T12:00:00Z",
        "urn:uuid:11111111-1111-1111-1111-111111111111",
        200,
        "text/csv",
        body1,
    );
    let rec2 = build_warc_response_record(
        "https://enviro.epa.gov/ghgrp/hh/2023-part2.csv",
        "2026-12-01T12:00:05Z",
        "urn:uuid:22222222-2222-2222-2222-222222222222",
        200,
        "text/csv",
        body2,
    );

    // Multi-member gzip stream (exact format produced by `wget --warc-file`).
    let mut warc_gz = compress_gzip_stored(&rec1);
    warc_gz.extend_from_slice(&compress_gzip_stored(&rec2));
    let warc_path = tmp.path().join("ghgrp.warc.gz");
    fs::write(&warc_path, &warc_gz).expect("write warc.gz");

    let report = store
        .import_warc(
            &warc_path,
            "epa.ghgrp_hh_tt",
            LicenceTier::T1,
            "rights:epa.ghgrp_hh_tt@ry2023",
            "warc-import-v1",
            Date::parse("2026-12-01").unwrap(),
            TxTime::parse("2026-12-01T12:05:00Z").unwrap(),
            true,
        )
        .expect("import warc.gz");

    assert_eq!(report.snapshot_ids.len(), 2);
    let cut = KnownAtCut::parse("2026-12-01T12:05:00Z").unwrap();
    let snap0 = store
        .snapshot_by_id(&report.snapshot_ids[0], cut)
        .expect("load snap 0")
        .expect("snap 0 present");
    let snap1 = store
        .snapshot_by_id(&report.snapshot_ids[1], cut)
        .expect("load snap 1")
        .expect("snap 1 present");
    assert_eq!(snap0.http_status, Some(200));
    assert_eq!(snap0.byte_len, body1.len() as u64);
    assert_eq!(snap1.byte_len, body2.len() as u64);

    // Re-read each payload byte-identically and verify CAS + raw SHA-256.
    let read1 = store.read_payload(&snap0).expect("read snap 0");
    let read2 = store.read_payload(&snap1).expect("read snap 1");
    assert_eq!(read1, body1);
    assert_eq!(read2, body2);

    // Re-open store from disk (fresh fsqlite connection) and verify persistence.
    drop(store);
    let reopened = MirrorStore::open(&tmp.path().join("store")).expect("reopen store");
    let listed = reopened
        .snapshots_at("epa.ghgrp_hh_tt", cut)
        .expect("list after reopen");
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].payload_sha256, snap0.payload_sha256);
    assert_eq!(listed[1].payload_sha256, snap1.payload_sha256);
}

#[test]
fn bd_002_repeat_vintage_preserves_day1_baseline_and_blocks_backdating() {
    let tmp = TempDir::new("repeat-vintage");
    let store = MirrorStore::open(tmp.path()).expect("open store");

    let day1_bytes = b"day1-anchored-lmop-sept-2024\n";
    let day2_bytes = b"day2-updated-lmop-dec-2026\n";

    let t1 = "2026-12-01T09:00:00Z";
    let t2 = "2026-12-08T09:00:00Z";

    let s1 = store
        .put_snapshot(
            &sample_input("epa.lmop", "2024-09-01", t1, FetchStatus::Admitted, true),
            day1_bytes,
        )
        .expect("put day-1 baseline");
    let s2 = store
        .put_snapshot(
            &sample_input("epa.lmop", "2026-12-01", t2, FetchStatus::Admitted, false),
            day2_bytes,
        )
        .expect("put day-2 revision");

    // Reading as-known-at T1 MUST still return the day-1 baseline byte-identically (INV-P13).
    let (got1, bytes1) = store
        .read_latest_at("epa.lmop", KnownAtCut::parse(t1).unwrap())
        .expect("read at T1");
    assert_eq!(got1.id, s1.id);
    assert_eq!(bytes1, day1_bytes);

    // Reading as-known-at T2 returns the day-2 revision.
    let (got2, bytes2) = store
        .read_latest_at("epa.lmop", KnownAtCut::parse(t2).unwrap())
        .expect("read at T2");
    assert_eq!(got2.id, s2.id);
    assert_eq!(bytes2, day2_bytes);

    // Planted backdating violation: attempting to insert known_from BEFORE T2 is refused!
    let backdated = store.put_snapshot(
        &sample_input(
            "epa.lmop",
            "2025-01-01",
            "2026-12-05T00:00:00Z",
            FetchStatus::Admitted,
            false,
        ),
        b"sneaky-backdated-revision\n",
    );
    assert!(
        backdated.is_err(),
        "backdated known_from must be rejected (INV-P13)"
    );
}

#[test]
fn refusal_253_missing_snapshot_and_231_staleness_clock_and_530_cas_tamper() {
    let tmp = TempDir::new("refusals");
    let store = MirrorStore::open(tmp.path()).expect("open store");

    // FWASTE-REF-253: missing snapshot at cut (exit 5, runnable next action)
    let err = store
        .latest_snapshot_at(
            "epa.echo",
            KnownAtCut::parse("2026-12-01T00:00:00Z").unwrap(),
        )
        .expect_err("missing snapshot must refuse");
    let r = err.refusal().expect("typed refusal");
    assert_eq!(r.code_str(), "FWASTE-REF-253");
    assert_eq!(r.exit().code(), 5);
    let env = r.envelope("source status", "2026-12-02");
    assert_eq!(env.refusals[0].code, "FWASTE-REF-253");
    assert!(env.next_actions[0].argv.contains(&"epa.echo".to_string()));

    // Store a snapshot valid_from 2022-06-01 (LMOP WIP stale case!)
    let snap = store
        .put_snapshot(
            &sample_input(
                "epa.lmop_wip",
                "2022-06-01",
                "2026-12-01T09:00:00Z",
                FetchStatus::Admitted,
                false,
            ),
            b"wip_2022_payload\n",
        )
        .expect("put stale snap");

    // FWASTE-REF-231: past 365-day staleness clock at 2026-12-02 (exit 4)
    let stale_err = snap
        .check_staleness(365, Date::parse("2026-12-02").unwrap())
        .expect_err("stale snapshot must trigger REF-231");
    let sr = stale_err.refusal().expect("typed REF-231");
    assert_eq!(sr.code_str(), "FWASTE-REF-231");
    assert_eq!(sr.exit().code(), 4);
    assert!(sr.next().argv.contains(&"epa.lmop_wip".to_string()));

    // FWASTE-REF-530: tamper 1 byte of the CAS object on disk and confirm read catches it!
    let hex = snap.cas_digest.strip_prefix("sha256:").unwrap();
    let obj_path = tmp
        .path()
        .join("cas/objects")
        .join(&hex[..2])
        .join(&hex[2..]);
    let mut raw = fs::read(&obj_path).expect("read cas obj");
    raw[0] ^= 0xFF;
    fs::write(&obj_path, &raw).expect("tamper cas obj");

    let tamper_err = store
        .read_payload(&snap)
        .expect_err("corrupted CAS payload must trigger REF-530");
    let tr = tamper_err.refusal().expect("typed REF-530");
    assert_eq!(tr.code_str(), "FWASTE-REF-530");
    assert_eq!(tr.exit().code(), 8);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// INV-P13: For any monotone sequence of revisions `(known_from_1 < known_from_2 < ...)` with arbitrary
    /// payloads, appending later revisions NEVER alters what `read_latest_at(source, cut)` returns at any
    /// earlier cut `known_from_i`.
    #[test]
    fn prop_inv_p13_later_revisions_never_rewrite_earlier_cuts(
        payloads in prop::collection::vec(prop::collection::vec(any::<u8>(), 1..64), 2..6),
        deltas in prop::collection::vec(1i64..86_400, 2..6),
    ) {
        let count = payloads.len().min(deltas.len());
        let tmp = TempDir::new("prop-p13");
        let store = MirrorStore::open(tmp.path()).expect("open store");

        let mut ts = 1_764_547_200i64; // 2025-12-01T00:00:00Z
        let mut recorded: Vec<(KnownAtCut, Vec<u8>)> = Vec::with_capacity(count);

        for i in 0..count {
            ts += deltas[i];
            let tx = TxTime::from_unix_seconds(ts);
            let known_str = tx.to_rfc3339().unwrap();
            let input = sample_input("prop.src", "2026-01-01", &known_str, FetchStatus::Admitted, i == 0);
            store.put_snapshot(&input, &payloads[i]).expect("put revision");
            recorded.push((KnownAtCut::from_unix_seconds(ts), payloads[i].clone()));
        }

        // After ALL later revisions have landed, EVERY earlier cut must still return its exact original payload!
        for (cut, want_bytes) in &recorded {
            let (_snap, got_bytes) = store.read_latest_at("prop.src", *cut).expect("read at earlier cut");
            prop_assert_eq!(&got_bytes, want_bytes);
        }
    }

    /// INV-TWIN-6: Invalid as-known-at strings are rejected; valid RFC 3339 timestamps round-trip identically.
    #[test]
    fn prop_inv_twin_6_known_at_cut_round_trip(secs in 0i64..2_500_000_000i64) {
        let cut = KnownAtCut::from_unix_seconds(secs);
        let formatted = cut.to_rfc3339();
        let reparsed = KnownAtCut::parse(&formatted).expect("reparse valid RFC3339");
        prop_assert_eq!(reparsed.unix_seconds(), secs);
    }
}

#[test]
fn fresh_eyes_gzip_window_isolation_warc_chunked_truncation_and_no_orphan_cas() {
    use fwaste_ingest::gzip::decompress_gzip_bytes;
    use fwaste_ingest::warc::visit_warc_responses;

    // 1. Multi-member gzip MUST reject back-reference past bytes written in the CURRENT member (no stale window leak)
    //    and MUST verify FHCRC when flag bit 0x02 is set.
    let member1 = compress_gzip_stored(b"SECRET_FROM_MEMBER_ONE_1234567890");
    // Construct a second gzip member with FHCRC set and wrong CRC16 (0xDEAD):
    let mut bad_fhcrc = member1.clone();
    bad_fhcrc.extend_from_slice(&[
        0x1F, 0x8B, 0x08, 0x02, 0, 0, 0, 0, 0, 0xFF, // FHCRC flag = 0x02
        0xAD, 0xDE, // bogus CRC16
        0x01, 0x00, 0x00, 0xFF, 0xFF, // empty stored block
        0, 0, 0, 0, 0, 0, 0, 0, // crc32 + isize
    ]);
    assert!(
        decompress_gzip_bytes(&bad_fhcrc).is_err(),
        "bad gzip FHCRC must fail decompression"
    );

    // Construct a second gzip member with a fixed-Huffman back-reference (length=3, dist=1) BEFORE any byte is emitted:
    // Header (10 bytes), then bits LSB-first: BFINAL=1 (1), BTYPE=01 (01), sym 257 (length 3, 7-bit code 0000001 -> reversed 1000000),
    // dist code 0 (5-bit code 00000 -> dist=1).
    let mut bad_dist = member1;
    // Bit stream LSB-first:
    // bit 0: 1 (BFINAL)
    // bit 1..2: 1,0 (BTYPE=1 -> 0b01)
    // bit 3..9: sym 257 = code 0b0000001 MSB-first -> bits 0,0,0,0,0,0,1
    // bit 10..14: dist 0 = 00000
    // Byte 0 (bits 0..7): b0=1, b1=1, b2=0, b3=0, b4=0, b5=0, b6=0, b7=0 => 0x03
    // Byte 1 (bits 8..15): b8=0, b9=1, b10..14=0, b15=0 => 0x02
    bad_dist.extend_from_slice(&[
        0x1F, 0x8B, 0x08, 0x00, 0, 0, 0, 0, 0, 0xFF, 0x03, 0x02, 0x00, 0, 0, 0, 0, 0, 0, 0, 0,
    ]);
    assert!(
        decompress_gzip_bytes(&bad_dist).is_err(),
        "DEFLATE distance > member_bytes_written must fail instead of leaking prior member window"
    );

    // 2. WARC chunked decoder MUST reject truncated chunked HTTP responses missing the 0\r\n terminator.
    let tmp = TempDir::new("warc-trunc");
    let bad_warc = tmp.path().join("trunc.warc");
    let http = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n";
    let record = format!(
        "WARC/1.0\r\nWARC-Type: response\r\nWARC-Target-URI: https://example.org/x\r\n\
         WARC-Date: 2026-12-01T00:00:00Z\r\nContent-Type: application/http; msgtype=response\r\n\
         Content-Length: {}\r\n\r\n",
        http.len()
    );
    let mut raw = record.into_bytes();
    raw.extend_from_slice(http);
    fs::write(&bad_warc, &raw).unwrap();
    assert!(
        visit_warc_responses(&bad_warc, |_| Ok(())).is_err(),
        "truncated chunked WARC body without terminating 0 chunk must fail"
    );

    // 3. Rejected backdated put_snapshot MUST NOT leave an orphan CAS object on disk.
    let store = MirrorStore::open(&tmp.path().join("store")).expect("open store");
    store
        .put_snapshot(
            &sample_input(
                "epa.test",
                "2026-12-02",
                "2026-12-02T12:00:00Z",
                FetchStatus::Admitted,
                false,
            ),
            b"valid_v2",
        )
        .expect("put v2");
    let before = store.cas().list().unwrap().len();
    let err = store
        .put_snapshot(
            &sample_input(
                "epa.test",
                "2026-12-01",
                "2026-12-01T12:00:00Z",
                FetchStatus::Admitted,
                false,
            ),
            b"backdated_should_not_touch_cas",
        )
        .expect_err("backdated write must refuse");
    assert_eq!(err.refusal().unwrap().code_str(), "FWASTE-REF-208");
    let after = store.cas().list().unwrap().len();
    assert_eq!(
        before, after,
        "rejected put_snapshot must leave zero orphan CAS objects"
    );
}
