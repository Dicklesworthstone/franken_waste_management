//! Recompute the chain, every receipt and the manifest so none of the old
//! checksums can mask an impossible history. Never alter the source export.
use super::*;

fn rewrite_history(good: &Exported, dir: &Path, edit: impl FnOnce(&mut [Value])) {
    copy_dir(&good.bundle, dir);
    let path = dir.join(journal::JOURNAL);
    let text = std::fs::read_to_string(&path).unwrap();
    let mut bodies: Vec<_> = text
        .lines()
        .map(|line| from_canonical_json::<Value>(line.as_bytes()).unwrap()["body"].clone())
        .collect();
    edit(&mut bodies);
    let mut prior = fwaste_ledger::StateRoot::genesis().0.to_string();
    let mut lines = Vec::new();
    let mut receipts = Vec::new();
    for (seq, mut body) in bodies.into_iter().enumerate() {
        body["prior"] = json!(prior);
        prior = fwaste_verify::digest("state-root", &to_canonical_bytes(&body).unwrap());
        let key = format!(
            "{}:{}",
            body["occurrence"].as_str().unwrap(),
            body["payload"]["digest"].as_str().unwrap()
        );
        lines.extend(to_canonical_bytes(&json!({"body":body, "root":prior})).unwrap());
        lines.push(b'\n');
        receipts.extend(to_canonical_bytes(&json!({"seq":seq, "root":prior, "key":key})).unwrap());
        receipts.push(b'\n');
    }
    std::fs::write(path, lines).unwrap();
    std::fs::write(dir.join(fwaste_verify::RECEIPTS), receipts).unwrap();
    write_manifest(dir);
}

#[test]
fn a_parent_is_the_complete_key_of_an_earlier_commit_even_after_expiry() {
    let good = export("ancestry");
    let keys: Vec<_> = good.receipts.iter().map(|r| r.key).collect();
    // Parent 2 is expired. Parent 1 shares a payload with a later occurrence.
    let positive = fresh("earlier");
    let dir = positive.join("bundle");
    rewrite_history(&good, &dir, |rows| {
        rows[2]["parents"] = json!([keys[0], keys[1]]);
        rows[3]["payload"] = rows[0]["payload"].clone();
        rows[3]["parents"] = json!([keys[2]]);
        rows[3]["fence"] = json!(4);
    });
    let verified = verify_bundle(&dir).unwrap();
    assert_eq!((verified.receipts, verified.payloads_expired), (4, 1));
    journal::replay(&dir, true).unwrap().check().unwrap();
    let recombined = EffectKey {
        occurrence: keys[0].occurrence,
        payload: keys[1].payload,
    };
    for (label, key) in [
        ("self", keys[2]),
        ("future", keys[3]),
        ("recombined", recombined),
        (
            "absent",
            EffectKey {
                occurrence: occ(90),
                ..keys[0]
            },
        ),
    ] {
        let scratch = fresh(label);
        let dir = scratch.join("bundle");
        rewrite_history(&good, &dir, |rows| {
            rows[2]["parents"] = json!([keys[1], key]);
        });
        let refusal = check_refused(verify_bundle(&dir), RefCode::Ref530);
        let why = format!("parent {key} is not an earlier committed effect");
        assert!(
            refusal.evidence.iter().any(|e| e.contains(&why)),
            "{label}: {refusal:?}"
        );
        for payloads in [false, true] {
            let replay = journal::replay(&dir, payloads).unwrap();
            assert!(replay.mismatches.iter().any(|e| e.contains(&why)));
            assert_eq!(replay.check().unwrap_err().code, RefCode::Ref531);
        }
        // Even checking an untouched earlier receipt must not bless the damaged chain.
        let err = journal::verify_receipt(&dir, &good.receipts[0]).unwrap_err();
        assert_eq!(err.code(), Some(RefCode::Ref531));
        let err = Writer::open(&dir, "recovery", at(10), 3600).expect_err("invalid history");
        assert_eq!(err.code(), Some(RefCode::Ref531));
        assert!(
            err.refusal()
                .unwrap()
                .evidence
                .iter()
                .any(|s| s.contains(&why))
        );
    }
}

#[test]
fn the_writer_and_the_offline_reader_reject_impossible_commit_fields() {
    let good = export("fields");
    for (field, value, why) in [
        ("cell", json!("   "), "blank company cell"),
        ("fence", json!(0), "invalid writer fence"),
        ("fence", json!(-1), "fence is not a count"),
        ("fence", json!(2), "invalid writer fence 1 after 2"),
        (
            "kind",
            json!("ticket.weighed"),
            "unknown journal v1 effect kind",
        ),
        ("world", json!("invented"), "world:"),
        ("parents", json!(["missing"]), "invalid parent key"),
        ("parents", json!([null]), "parent is not a key"),
    ] {
        let scratch = fresh(field);
        let dir = scratch.join("bundle");
        rewrite_history(&good, &dir, |rows| rows[1][field] = value.clone());
        let refusal = check_refused(verify_bundle(&dir), RefCode::Ref530);
        assert!(
            refusal.evidence.iter().any(|e| e.contains(why)),
            "{value}: {refusal:?}"
        );
        assert_eq!(
            journal::records(&dir).unwrap_err().code(),
            Some(RefCode::Ref531)
        );
    }
}

#[test]
fn every_non_forecast_v1_kind_and_wire_world_round_trips() {
    // Forecast registrations need a distribution and are covered by the sample export test.
    use EffectKind::*;
    let kinds = [
        CustodyMove,
        EstimatedMovement,
        Transformation,
        AirspaceDebit,
        SurveyEpoch,
        Admission,
        ServiceEvent,
        Invoice,
        Payment,
        ContractEvent,
        LiabilityAccrual,
        ScoreReceipt,
        IngestSnapshot,
        Resolution,
    ];
    let good = export("kinds");
    for chunk in kinds.chunks(World::ALL.len()) {
        let scratch = fresh("kinds");
        let dir = scratch.join("bundle");
        rewrite_history(&good, &dir, |rows| {
            for ((row, kind), world) in rows.iter_mut().zip(chunk).zip(World::ALL) {
                row["kind"] = json!(kind);
                row["world"] = json!(world);
            }
        });
        assert_eq!(journal::records(&dir).unwrap().len(), 4);
        assert_eq!(verify_bundle(&dir).unwrap().receipts, 4);
    }
}
