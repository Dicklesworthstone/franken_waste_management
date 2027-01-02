//! BD-020 (GATE-SEAL-01): observation operators and deterministic world opening.
//!
//! Verifies:
//! - exact keyed observation operators (scale, moisture, composition, DOC) with no floating point;
//! - review E34 order-independence (reordering parcels leaves every parcel's observation identical);
//! - stream-key separation across `(family, index, t, episode)`;
//! - INV-STREAM-2 conservation breach refusal (`FWASTE-REF-119`, exit 8);
//! - zero-dry-mass / zero-wet-mass typed refusal;
//! - deterministic `open-world` + `replay-world` with optional mark binding, idempotent retry,
//!   conflict refusal on altered world spec, zero truth/seed leakage in the public bundle,
//!   planted tamper refusal (`FWASTE-REF-605`, exit 8), and CLI binary round-trip.

use fwaste_core::claim::{Estimation, EvidenceClass, KnowledgeStatus};
use fwaste_core::refusal::RefCode;
use fwaste_core::units::{MassBasis, MoistureBasis};
use fwaste_sealer::SealerError;
use fwaste_sealer::observe::{
    CompositionSpec, DocSpec, MoistureSpec, ObservationPlan, ObservedQuantity, ScaleSpec,
    observe_parcel, observe_parcels,
};
use fwaste_sealer::seeds::SeedBlock;
use fwaste_sealer::store::{SealedStore, TRUTH, WORLDS};
use fwaste_sealer::truth::TruthParcel;
use fwaste_sealer::world::{WORLD_RECEIPT_FILE, WORLD_SPEC_FORMAT, WorldOpenSpec};
use fwaste_wire::exact::Decimal;
use fwaste_wire::noclaim::NoClaimFlags;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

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
        .join("fwaste-sealer-world")
        .join(format!("{name}-{}-{n}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    Scratch {
        store: root.join("store"),
        root,
    }
}

fn req(n: u8) -> String {
    format!("sha256:{}", format!("{n:02x}").repeat(32))
}

fn mode(p: &Path, m: u32) {
    fs::set_permissions(p, fs::Permissions::from_mode(m)).unwrap();
}

fn sample_parcels() -> Vec<TruthParcel> {
    vec![
        TruthParcel {
            id: "parcel-a".into(),
            dry_by_component: BTreeMap::from([
                ("paper".into(), 4_000),
                ("food".into(), 2_500),
                ("plastic".into(), 1_500),
            ]),
            water: 2_000,
            degradable_c_remaining: BTreeMap::from([("paper".into(), 1_600), ("food".into(), 400)]),
        },
        TruthParcel {
            id: "parcel-b".into(),
            dry_by_component: BTreeMap::from([("wood".into(), 3_000), ("glass".into(), 3_000)]),
            water: 1_000,
            degradable_c_remaining: BTreeMap::from([("wood".into(), 900)]),
        },
    ]
}

fn full_plan() -> ObservationPlan {
    ObservationPlan {
        scale: Some(ScaleSpec {
            scale_quantum_ug: 1_000_000_000, // 1 kg tick
            error_bound_ug: 25_000_000_000,  // ±25 kg
            tare_bias_ug: 5_000_000_000,     // +5 kg systematic tare drift
        }),
        moisture: Some(MoistureSpec {
            error_bound_bps: 300, // ±3.00%
            bias_bps: -50,
        }),
        composition: Some(CompositionSpec {
            error_bound_bps: 400, // ±4.00%
        }),
        doc: Some(DocSpec {
            error_bound_bps: 250, // ±2.50%
        }),
    }
}

#[test]
fn observations_are_deterministic_order_invariant_and_respect_claims() {
    let s = fresh("obs");
    let st = SealedStore::init(&s.store).unwrap();
    let b0 = st.draw("fl-1", &req(1)).unwrap();
    let b1 = st.draw("fl-1", &req(2)).unwrap();
    let seed0 = st.replay(&b0).unwrap();
    let seed1 = st.replay(&b1).unwrap();

    let parcels = sample_parcels();
    let rev_parcels: Vec<TruthParcel> = parcels.iter().cloned().rev().collect();
    let plan = full_plan();
    let truth_quantum_ug = 1_000_000_000; // 1 truth quantum = 1 kg

    let obs_fwd = observe_parcels(
        &seed0,
        "fl-1-w0",
        1_700_000_000,
        0,
        truth_quantum_ug,
        &parcels,
        &plan,
    )
    .unwrap();
    let obs_rev = observe_parcels(
        &seed0,
        "fl-1-w0",
        1_700_000_000,
        0,
        truth_quantum_ug,
        &rev_parcels,
        &plan,
    )
    .unwrap();
    // Review E34: order of parcels in the batch must never change any observation.
    assert_eq!(obs_fwd, obs_rev);
    assert_eq!(obs_fwd.len(), 2);

    // Every emitted observation carries synthetic evidence, observed/estimated knowledge,
    // explicit bases, valid interval ordering lo <= point <= hi, exact composition sum = 1.0000,
    // and NoClaimFlags::NONE.
    for o in &obs_fwd {
        assert_eq!(o.no_claim, NoClaimFlags::NONE);
        let sc = o.scale.as_ref().unwrap();
        assert_eq!(sc.reading.basis.mass, Some(MassBasis::AsReceived));
        assert!(sc.reading.lo.amount().mantissa() <= sc.reading.point.amount().mantissa());
        assert!(sc.reading.point.amount().mantissa() <= sc.reading.hi.amount().mantissa());
        assert!(matches!(
            sc.reading.evidence,
            EvidenceClass::Synthetic { .. }
        ));
        assert_eq!(
            sc.reading.knowledge,
            KnowledgeStatus::observed(Estimation::Estimated)
        );
        // Scale reading is on the 1 kg tick grid.
        assert_eq!(sc.custody_mass_ug % 1_000_000_000, 0);

        let mo = o.moisture.as_ref().unwrap();
        assert_eq!(mo.moisture_basis, MoistureBasis::Wet);
        assert!(mo.reading.lo.amount().mantissa() <= mo.reading.point.amount().mantissa());
        assert!(mo.reading.point.amount().mantissa() <= mo.reading.hi.amount().mantissa());

        let co = o.composition.as_ref().unwrap();
        assert_eq!(co.share_sum, Decimal::new(10_000, 4).unwrap());
        let sum_bps: i128 = co
            .shares
            .values()
            .map(|q| q.point.amount().mantissa())
            .sum();
        assert_eq!(sum_bps, 10_000);

        let doc = o.doc.as_ref().unwrap();
        assert_eq!(doc.reading.basis.mass, Some(MassBasis::Doc));
        assert!(doc.reading.lo.amount().mantissa() <= doc.reading.point.amount().mantissa());
        assert!(doc.reading.point.amount().mantissa() <= doc.reading.hi.amount().mantissa());
    }

    // Distinct blocks, times, or episodes produce distinct observations.
    let obs_b1 = observe_parcels(
        &seed1,
        "fl-1-w0",
        1_700_000_000,
        0,
        truth_quantum_ug,
        &parcels,
        &plan,
    )
    .unwrap();
    let obs_t1 = observe_parcels(
        &seed0,
        "fl-1-w0",
        1_700_000_001,
        0,
        truth_quantum_ug,
        &parcels,
        &plan,
    )
    .unwrap();
    let obs_ep1 = observe_parcels(
        &seed0,
        "fl-1-w0",
        1_700_000_000,
        1,
        truth_quantum_ug,
        &parcels,
        &plan,
    )
    .unwrap();
    assert_ne!(obs_fwd, obs_b1);
    assert_ne!(obs_fwd, obs_t1);
    assert_ne!(obs_fwd, obs_ep1);
}

#[test]
fn every_published_interval_holds_the_truth_it_describes() {
    let s = fresh("intervals");
    let st = SealedStore::init(&s.store).unwrap();
    let seed = st.replay(&st.draw("fl-1", &req(3)).unwrap()).unwrap();
    // One dominant component and nine small ones: normalizing ten noisy weights moves the large share much further
    // than the sampling error on any single weight.
    let mut dry = BTreeMap::from([("food".to_string(), 90_007)]);
    for i in 0..9 {
        dry.insert(format!("minor-{i}"), 1_111 + i);
    }
    let parcel = TruthParcel {
        id: "parcel-skewed".into(),
        degradable_c_remaining: BTreeMap::from([("food".into(), 31_013)]),
        dry_by_component: dry,
        water: 33_331,
    };
    parcel.check().unwrap();
    let dry_total: i128 = parcel.dry_by_component.values().sum();
    let wet_total = dry_total + parcel.water;
    let plan = full_plan();
    let sampling = i128::from(plan.composition.as_ref().unwrap().error_bound_bps);
    let quantum = 1_000_000_000;
    let holds = |q: &ObservedQuantity, part: i128, whole: i128| {
        q.lo.amount().mantissa() * whole <= 10_000 * part
            && 10_000 * part <= q.hi.amount().mantissa() * whole
    };
    let mut beyond_sampling = 0;
    for t in 0..500 {
        let o = observe_parcel(&seed, "fl-1-w0", t, 0, quantum, &parcel, &plan).unwrap();
        let mass = &o.scale.as_ref().unwrap().reading;
        let truth = wet_total * quantum;
        assert!(mass.lo.amount().mantissa() <= truth && truth <= mass.hi.amount().mantissa());
        let moisture = &o.moisture.as_ref().unwrap().reading;
        assert!(holds(moisture, parcel.water, wet_total), "{t} {moisture:?}");
        let doc = &o.doc.as_ref().unwrap().reading;
        assert!(holds(doc, 31_013, dry_total), "{t} {doc:?}");
        let shares = &o.composition.as_ref().unwrap().shares;
        assert_eq!(shares.len(), 10);
        for (component, share) in shares {
            let true_mass = parcel.dry_by_component[component];
            assert!(
                holds(share, true_mass, dry_total),
                "{t} {component} {share:?}"
            );
            let off = share.point.amount().mantissa() * dry_total - 10_000 * true_mass;
            beyond_sampling += i32::from(off.abs() > sampling * dry_total);
        }
    }
    // Otherwise an interval of plus or minus the sampling error would have passed too.
    assert!(beyond_sampling > 50, "{beyond_sampling}");
}

#[test]
fn observation_refuses_truth_breach_and_zero_dry_mass() {
    let s = fresh("obs-neg");
    let st = SealedStore::init(&s.store).unwrap();
    let b = st.draw("fl-1", &req(3)).unwrap();
    let seed = st.replay(&b).unwrap();
    let plan = full_plan();

    // Conservation breach: degradable carbon > dry mass -> FWASTE-REF-119.
    let bad = TruthParcel {
        id: "breach".into(),
        dry_by_component: BTreeMap::from([("paper".into(), 100)]),
        water: 10,
        degradable_c_remaining: BTreeMap::from([("paper".into(), 101)]),
    };
    let err = observe_parcel(&seed, "w1", 0, 0, 1_000_000, &bad, &plan).unwrap_err();
    assert!(matches!(err, SealerError::Refused(r) if r.code == RefCode::Ref119));

    // Pure water (zero dry mass): scale + moisture succeed, composition and DOC refuse cleanly.
    let water_only = TruthParcel {
        id: "water-only".into(),
        dry_by_component: BTreeMap::new(),
        water: 500,
        degradable_c_remaining: BTreeMap::new(),
    };
    let scale_moisture = ObservationPlan {
        scale: plan.scale.clone(),
        moisture: plan.moisture.clone(),
        composition: None,
        doc: None,
    };
    let ok = observe_parcel(&seed, "w1", 0, 0, 1_000_000, &water_only, &scale_moisture).unwrap();
    assert!(ok.scale.is_some());
    assert!(ok.moisture.is_some());
    let comp_only = ObservationPlan {
        scale: None,
        moisture: None,
        composition: plan.composition.clone(),
        doc: None,
    };
    assert!(matches!(
        observe_parcel(&seed, "w1", 0, 0, 1_000_000, &water_only, &comp_only),
        Err(SealerError::Usage(_))
    ));
    let doc_only = ObservationPlan {
        scale: None,
        moisture: None,
        composition: None,
        doc: plan.doc.clone(),
    };
    assert!(matches!(
        observe_parcel(&seed, "w1", 0, 0, 1_000_000, &water_only, &doc_only),
        Err(SealerError::Usage(_))
    ));
}

fn write_spec(path: &Path, spec: &WorldOpenSpec) {
    fs::write(path, serde_json::to_vec_pretty(spec).unwrap()).unwrap();
    mode(path, 0o600);
}

fn make_spec(world: &str, block: SeedBlock, marks_table_digest: Option<String>) -> WorldOpenSpec {
    WorldOpenSpec {
        format: WORLD_SPEC_FORMAT.into(),
        world: world.into(),
        block,
        episode: 0,
        t_open: 1_700_000_000,
        truth_quantum_ug: 1_000_000_000,
        parcels: sample_parcels(),
        observation_plan: full_plan(),
        marks_table_digest,
    }
}

#[test]
fn open_world_and_replay_world_enforce_commitments_and_reject_tamper() {
    let s = fresh("open-replay");
    let st = SealedStore::init(&s.store).unwrap();
    let block = st.draw("fl-1", &req(11)).unwrap();

    // Also seal a terminal marks table for this block and bind it to the world opening.
    let marks_input = s.root.join("marks-in.json");
    let marks_doc = json!({
        "format": "fwaste.terminal_marks.v1",
        "block": block,
        "reference_environment": req(5),
        "evaluator": req(6),
        "objective": {
            "currency": "USD",
            "level": {"kind": "real", "base_year": 2026},
            "price_date": "2026-01-01",
            "valued_at": "2026-01-01",
            "curve": "curve-1",
            "boundary": "enterprise"
        },
        "rows": [{
            "state": req(3),
            "belief": req(4),
            "joint_micros": "1000",
            "allocation_micros": {
                "airspace": "1000", "book": "0", "fleet": "0",
                "liability_tail": "0", "other": "0", "interaction": "0"
            }
        }]
    });
    fs::write(&marks_input, serde_json::to_vec_pretty(&marks_doc).unwrap()).unwrap();
    mode(&marks_input, 0o600);
    let marks_bundle = s.root.join("marks-bundle");
    st.seal_marks(&marks_input, &marks_bundle).unwrap();
    let marks_receipt: Value =
        serde_json::from_slice(&fs::read(marks_bundle.join("marks.json")).unwrap()).unwrap();
    let marks_table_digest = marks_receipt["table_digest"].as_str().unwrap().to_string();

    let spec_file = s.root.join("world-spec.json");
    let spec = make_spec("fl-1-world-0", block.clone(), Some(marks_table_digest));
    write_spec(&spec_file, &spec);

    let bundle_dir = s.root.join("world-bundle");
    let pin = st.open_world(&spec_file, &bundle_dir).unwrap();
    assert_eq!(pin.world, "fl-1-world-0");
    assert_eq!(pin.block, block.id());

    // Public bundle contains no raw TruthParcel field names and all 8 no_claim flags are false.
    let public_raw = fs::read_to_string(bundle_dir.join(WORLD_RECEIPT_FILE)).unwrap();
    assert!(!public_raw.contains("dry_by_component"));
    assert!(!public_raw.contains("degradable_c_remaining"));
    assert!(!public_raw.contains("sealer.key"));
    let public_json: Value = serde_json::from_str(&public_raw).unwrap();
    let nc = public_json["no_claim"].as_object().unwrap();
    assert_eq!(nc.len(), 8);
    assert!(nc.values().all(|v| v == &Value::Bool(false)));

    // Idempotent retry to same directory or a fresh directory returns identical WorldPin.
    assert_eq!(st.open_world(&spec_file, &bundle_dir).unwrap(), pin);
    let bundle_dir_2 = s.root.join("world-bundle-2");
    assert_eq!(st.open_world(&spec_file, &bundle_dir_2).unwrap(), pin);

    // Positive replay succeeds and reproduces the exact opening receipt.
    let (replayed_pin, opening) = st.replay_world(&bundle_dir, &pin.receipt_digest).unwrap();
    assert_eq!(replayed_pin, pin);
    assert_eq!(opening.observations.len(), 2);

    // Reopening the same world id with modified truth is a conflict (exit 3).
    let mut conflict_spec = spec.clone();
    conflict_spec.parcels[0].water += 1;
    let conflict_file = s.root.join("world-conflict.json");
    write_spec(&conflict_file, &conflict_spec);
    let err = st
        .open_world(&conflict_file, &s.root.join("conflict-out"))
        .unwrap_err();
    assert!(matches!(err, SealerError::Conflict(_)));

    // Planted tamper 1: wrong external receipt pin -> FWASTE-REF-605 (exit 8).
    let err = st.replay_world(&bundle_dir, &req(99)).unwrap_err();
    assert!(matches!(err, SealerError::Refused(r) if r.code == RefCode::Ref605));

    // Planted tamper 2: second store with a different key -> FWASTE-REF-605 (exit 8).
    let other_store = SealedStore::init(&s.root.join("other-store")).unwrap();
    let err = other_store
        .replay_world(&bundle_dir, &pin.receipt_digest)
        .unwrap_err();
    assert!(matches!(err, SealerError::Refused(r) if r.code == RefCode::Ref605));

    // Planted tamper 3: altered truth file inside store -> FWASTE-REF-605 (exit 8).
    let truth_path = s.store.join(TRUTH).join("fl-1-world-0.json");
    let orig_truth = fs::read(&truth_path).unwrap();
    let mut altered = orig_truth.clone();
    altered.push(b' ');
    fs::write(&truth_path, &altered).unwrap();
    mode(&truth_path, 0o600);
    let err = st
        .replay_world(&bundle_dir, &pin.receipt_digest)
        .unwrap_err();
    assert!(matches!(err, SealerError::Refused(r) if r.code == RefCode::Ref605));
    fs::write(&truth_path, &orig_truth).unwrap();
    mode(&truth_path, 0o600);

    // Planted tamper 4: altered private worlds/<world>.json -> FWASTE-REF-605 (exit 8).
    let world_path = s.store.join(WORLDS).join("fl-1-world-0.json");
    let orig_world = fs::read(&world_path).unwrap();
    let mut altered_w = orig_world.clone();
    altered_w.push(b' ');
    fs::write(&world_path, &altered_w).unwrap();
    mode(&world_path, 0o600);
    let err = st
        .replay_world(&bundle_dir, &pin.receipt_digest)
        .unwrap_err();
    assert!(matches!(err, SealerError::Refused(r) if r.code == RefCode::Ref605));
    fs::write(&world_path, &orig_world).unwrap();
    mode(&world_path, 0o600);

    // Restored store replays cleanly again.
    assert!(st.replay_world(&bundle_dir, &pin.receipt_digest).is_ok());
}

#[test]
fn opening_a_world_never_replaces_truth_sealed_under_its_name() {
    let s = fresh("earlier-truth");
    let st = SealedStore::init(&s.store).unwrap();
    let block = st.draw("fl-1", &req(21)).unwrap();
    let mut earlier = sample_parcels();
    earlier[0].water += 1;
    let committed = st.put_truth("taken", &earlier).unwrap();
    let spec_file = s.root.join("spec.json");
    write_spec(&spec_file, &make_spec("taken", block.clone(), None));
    let out = s.root.join("bundle");
    let err = st.open_world(&spec_file, &out).unwrap_err();
    assert!(matches!(err, SealerError::Conflict(_)), "{err:?}");
    assert_eq!(st.truth("taken", &committed).unwrap(), earlier);
    assert!(!out.exists());

    // A run that stopped after sealing this opening's own truth can be repeated.
    st.put_truth("resumed", &sample_parcels()).unwrap();
    write_spec(&spec_file, &make_spec("resumed", block, None));
    let pin = st.open_world(&spec_file, &out).unwrap();
    assert!(st.replay_world(&out, &pin.receipt_digest).is_ok());
}

#[test]
fn cli_open_world_and_replay_world_roundtrip() {
    let s = fresh("cli-world");
    let bin = env!("CARGO_BIN_EXE_fwaste-sealer");
    let run = |args: &[&str]| {
        let out = Command::new(bin).args(args).output().unwrap();
        let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
            panic!(
                "bad json ({e}): stdout={} stderr={}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        });
        (out.status.code().unwrap_or(-1), v)
    };
    let store_s = s.store.to_str().unwrap();
    let (code, v) = run(&["init", "--store", store_s]);
    assert_eq!(code, 0, "{v}");
    let request = req(21);
    let (code, v) = run(&[
        "draw",
        "--store",
        store_s,
        "--family",
        "fl-1",
        "--request",
        &request,
    ]);
    assert_eq!(code, 0, "{v}");
    let block: SeedBlock = serde_json::from_value(v["receipt"].clone()).unwrap();

    let spec_file = s.root.join("cli-spec.json");
    write_spec(&spec_file, &make_spec("cli-w0", block, None));
    let out_bundle = s.root.join("cli-bundle");
    let (code, v) = run(&[
        "open-world",
        "--store",
        store_s,
        "--input",
        spec_file.to_str().unwrap(),
        "--out",
        out_bundle.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{v}");
    let receipt_digest = v["receipt_digest"].as_str().unwrap().to_string();

    let (code, v) = run(&[
        "replay-world",
        "--store",
        store_s,
        "--bundle",
        out_bundle.to_str().unwrap(),
        "--receipt",
        &receipt_digest,
    ]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["world"], "cli-w0");
    assert_eq!(v["receipt_digest"], receipt_digest);

    // Wrong receipt via CLI emits FMT-ENV-1 refusal FWASTE-REF-605 with exit 8.
    let wrong = req(99);
    let (code, v) = run(&[
        "replay-world",
        "--store",
        store_s,
        "--bundle",
        out_bundle.to_str().unwrap(),
        "--receipt",
        &wrong,
    ]);
    assert_eq!(code, 8, "{v}");
    assert_eq!(v["refusals"][0]["code"], "FWASTE-REF-605");
}
