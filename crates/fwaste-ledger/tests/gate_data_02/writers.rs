//! BD-018 regressions against the real revision file and journal.
use super::{
    BitemporalCut, Date, OccurrenceId, OpenOptions, RefCode, RevisionStore, TxTime, Window, World,
    Write, Writer, calibrate_as_known_at, fresh, fs, read_across_stores,
    register_prospective_at_cut, sample_forecast, sample_rev, sample_series,
};
use fwaste_ledger::bitemporal::{CalibrationRequest, replay_calibration};

#[test]
fn stale_writers_cannot_rewrite_a_closed_cut_or_commit_two_vintages_as_one() {
    let dir = fresh("stale");
    let (mut first, _) = RevisionStore::open(&dir.0).unwrap();
    let (mut second, _) = RevisionStore::open(&dir.0).unwrap();
    let mut third = second.clone();
    let t = TxTime::parse("2027-04-05T00:00:00Z")
        .unwrap()
        .unix_seconds();
    first.append(sample_rev(2, t, 1, 1100, true)).unwrap();
    let original = fs::read(first.path()).unwrap();
    let backdated = second
        .append(sample_rev(1, t - 1, 1, 900, true))
        .unwrap_err();
    assert_eq!(backdated.code(), Some(RefCode::Ref208));
    assert!(third.append(sample_rev(2, t, 1, 1200, true)).is_err());
    assert_eq!(fs::read(first.path()).unwrap(), original);
    // A second cell from the same release can be written by either handle.
    second.append(sample_rev(1, t, 1, 1000, true)).unwrap();
    first.append(sample_rev(2, t + 1, 2, 1300, true)).unwrap();
    let (latest, torn) = RevisionStore::open(&dir.0).unwrap();
    assert_eq!((latest.total_revisions(), torn), (3, 0));
    assert_eq!(latest.as_known_at(TxTime::from_unix_seconds(t)).len(), 2);
    assert_eq!(first.total_revisions(), 3);
}

#[test]
fn simultaneous_first_writers_commit_one_complete_line_for_a_cell() {
    let dir = fresh("concurrent");
    let (base, _) = RevisionStore::open(&dir.0).unwrap();
    let start = std::sync::Barrier::new(8);
    let t = TxTime::parse("2027-04-05T00:00:00Z")
        .unwrap()
        .unix_seconds();
    let successes = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..8)
            .map(|i| {
                let mut handle = base.clone();
                let barrier = &start;
                s.spawn(move || {
                    barrier.wait();
                    let rev = sample_rev(1, t, 1, 1000 + i, true);
                    handle.append(rev.clone()).map(|_| rev)
                })
            })
            .collect();
        jobs.into_iter()
            .filter_map(|job| job.join().unwrap().ok())
            .collect::<Vec<_>>()
    });
    assert_eq!(successes.len(), 1);
    let (after, torn) = RevisionStore::open(&dir.0).unwrap();
    assert_eq!((after.total_revisions(), torn), (1, 0));
    assert_eq!(
        after
            .as_known_at(TxTime::from_unix_seconds(t))
            .into_values()
            .collect::<Vec<_>>(),
        successes
    );
}

#[test]
fn checked_reads_follow_other_writers_and_never_repair_or_ignore_corruption() {
    let dir = fresh("current");
    let ledger = dir.0.join("ledger");
    let cut = BitemporalCut::parse("2027-04-15T00:00:00Z").unwrap();
    let t = cut.as_known_at.unix_seconds();
    let (mut writer, _) = Writer::open(&ledger, "current", cut.as_known_at, 3600).unwrap();
    let (mut store, _) = RevisionStore::open(&dir.0).unwrap();
    let old = store.clone();
    store.append(sample_rev(1, t, 1, 1000, true)).unwrap();
    let before = read_across_stores(&ledger, &old, cut).unwrap();
    assert_eq!(before.observations.len(), 1);
    assert_eq!((before.ledger_entries, before.forecasts.len()), (0, 0));
    for i in 1..=2 {
        register_prospective_at_cut(
            &mut writer,
            OccurrenceId::from_bytes([i; 16]),
            World::Sim,
            &sample_forecast(i + 5, 1000),
            cut,
        )
        .unwrap();
        let snap = read_across_stores(&ledger, &old, cut).unwrap();
        assert_eq!(snap.forecasts.len(), usize::from(i));
        assert_eq!(snap.ledger_entries, usize::from(i));
        let last = &snap.forecasts.last().unwrap().witness;
        assert_eq!(last.seq, u64::from(i - 1));
        assert_eq!(snap.ledger_head, last.root);
    }
    store.append(sample_rev(1, t + 1, 2, 1200, true)).unwrap();
    let current = read_across_stores(
        &ledger,
        &old,
        BitemporalCut::new(TxTime::from_unix_seconds(t + 1)),
    )
    .unwrap();
    assert_eq!(current.observations.values().next().unwrap().vintage, 2);
    assert_eq!(
        before.observations,
        read_across_stores(&ledger, &old, cut).unwrap().observations
    );

    // Only an explicit recovery can trim a torn tail. Even recovery must
    // leave the file alone when the preceding committed prefix is damaged.
    let mut file = OpenOptions::new().append(true).open(store.path()).unwrap();
    file.write_all(b"{").unwrap();
    file.sync_all().unwrap();
    drop(file);
    let raw = fs::read(store.path()).unwrap();
    assert_eq!(
        read_across_stores(&ledger, &old, cut).unwrap_err().code(),
        Some(RefCode::Ref530)
    );
    assert!(store.append(sample_rev(2, t + 2, 1, 10, true)).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), raw);
    let mut broken = raw;
    broken[0] = b'!';
    fs::write(store.path(), &broken).unwrap();
    assert_eq!(
        RevisionStore::open(&dir.0).unwrap_err().code(),
        Some(RefCode::Ref530)
    );
    assert_eq!(fs::read(store.path()).unwrap(), broken);
}

#[test]
fn supplied_and_stored_observations_share_windows_admission_and_source_identity() {
    let dir = fresh("calibration");
    let cut = BitemporalCut::parse("2027-05-10T00:00:00Z").unwrap();
    let t = cut.as_known_at.unix_seconds();
    let (_writer, _) = Writer::open(&dir.0, "calibration", cut.as_known_at, 3600).unwrap();
    let (mut store, _) = RevisionStore::open(&dir.0).unwrap();
    let series = sample_series();
    let day = |m| Date::new(2027, m, 1).unwrap();
    let cal = Window::new(day(1), day(4)).unwrap();
    let val = Window::new(day(4), day(5)).unwrap();
    let mut request = CalibrationRequest {
        series: series.clone(),
        calibration_window: cal,
        validation_window: val,
        observations: vec![
            sample_rev(1, t - 60, 1, 1000, true),
            sample_rev(2, t - 60, 1, 1100, true),
            sample_rev(2, t, 2, 0, false),
            sample_rev(4, t, 1, 2, true),
            sample_rev(1, t + 1, 2, 9000, true),
        ],
    };
    for row in &request.observations {
        store.append(row.clone()).unwrap();
    }
    let stored = calibrate_as_known_at(&dir.0, &store, cut, &series, cal, val).unwrap();
    let (prefix, supplied) = replay_calibration(&dir.0, cut, request.clone()).unwrap();
    assert_eq!(stored, supplied);
    assert_eq!(prefix.head.0.to_string(), supplied.ledger_head);
    assert_eq!(supplied.sample_count, 2);
    assert_eq!(supplied.total.amount().to_string(), "2100");
    request.observations[0].snapshot_digest = super::digest_hex(81);
    let (_, changed) = replay_calibration(&dir.0, cut, request.clone()).unwrap();
    assert_ne!(stored.snapshot_digest, changed.snapshot_digest);
    assert_eq!(stored.total, changed.total);
    // A row spanning the boundary used to be silently excluded from both windows.
    let mut spanning = sample_rev(3, t, 1, 9999, true);
    spanning.valid_end = day(5);
    request.observations.insert(3, spanning);
    assert_eq!(
        replay_calibration(&dir.0, cut, request.clone())
            .unwrap_err()
            .code(),
        Some(RefCode::Ref207)
    );
    request.observations[3].valid_end = day(4);
    request.validation_window.end = day(3);
    assert!(replay_calibration(&dir.0, cut, request).is_err());
}
