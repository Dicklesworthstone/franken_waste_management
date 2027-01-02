//! BD-016: the forecast registry, register before resolve (ADR-FCST-01 and 02, OPEN-FCST-1).
//!
//! Done when: a planted late registration is refused (REF-206), and OPEN-FCST-1's default is in force: a
//! `LocalSequence` witness serves Sim and backtests and backs no public prospective claim (REF-216). Each test writes
//! a real ledger. Not covered: scoring and monitors (ADR-FCST-03), censored outcomes, the `fwaste forecast` verbs.

use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_core::time::{Date, TimeInterval, TxTime};
use fwaste_ledger::forecast_registry::{
    AnchorRef, Audience, CategoryProbability, Distribution, ForecastRecord, Outcome, Purpose,
    QuantilePoint, ResolutionRecord, ScoringRule, Vintage, VintageRule, WitnessStrength,
    check_prospective_claim, known_at, register, registration_retry, resolution_retry, resolve,
    store_sample,
};
use fwaste_ledger::journal;
use fwaste_ledger::{
    EffectKind, Fault, Intent, LedgerError, OccurrenceId, Stage, StateRoot, Writer,
};
use fwaste_wire::canonical::{from_canonical_json, to_canonical_bytes};
use fwaste_wire::envelope::{ExitCode, NextActionKind, World};
use fwaste_wire::exact::Decimal;
use proptest::prelude::*;
use serde_json::json;
use sha2::{Digest as _, Sha256};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// 2027-01-15T08:00:00Z.
const T0: i64 = 1_800_000_000;
const DAY: i64 = 86_400;

fn at(s: i64) -> TxTime {
    TxTime::from_unix_seconds(T0 + s)
}

/// The date `n` days after 1970-01-01.
fn day(n: i64) -> Date {
    let z = n + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    Date::new(y as i32, m as u8, d as u8).unwrap()
}

fn date(y: i32, m: u8, d: u8) -> Date {
    Date::new(y, m, d).unwrap()
}

fn dec(s: &str) -> Decimal {
    Decimal::parse(s).unwrap()
}

/// A scratch directory under `CARGO_TARGET_TMPDIR`, removed when dropped (AGENTS.md: on a worker the temp directory
/// sits inside the synced project, so tests clean up what they create).
struct Scratch(PathBuf);

impl std::ops::Deref for Scratch {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fresh(name: &str) -> Scratch {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("forecast-registry")
        .join(format!("{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

fn open(name: &str) -> (Writer, Scratch) {
    let dir = fresh(name);
    let (w, _) = Writer::open(&dir, "w", at(0), 3600).unwrap();
    (w, dir)
}

fn occ(n: u8) -> OccurrenceId {
    OccurrenceId::from_bytes([n; 16])
}

/// A February 2027 tonnage forecast, scored by CRPS against the first release.
fn tonnage(start: Date, end: Date, purpose: Purpose) -> ForecastRecord {
    ForecastRecord {
        estimand: "tonnage.msw.monthly".into(),
        subject: "site:analog-01".into(),
        horizon_start: start,
        horizon_end: end,
        cut: StateRoot::genesis().0.to_string(),
        dist: Distribution::Quantiles {
            points: vec![
                QuantilePoint {
                    level: dec("0.05"),
                    value: dec("9000"),
                },
                QuantilePoint {
                    level: dec("0.5"),
                    value: dec("10000"),
                },
                QuantilePoint {
                    level: dec("0.95"),
                    value: dec("11500"),
                },
            ],
        },
        rule: ScoringRule::Crps,
        resolution_source: "scale-tickets".into(),
        publication_by: date(2027, 12, 31),
        target_vintage: VintageRule::FirstRelease,
        model: "fcst-v1".into(),
        baseline: "seasonal-naive".into(),
        purpose,
    }
}

fn february() -> ForecastRecord {
    tonnage(date(2027, 2, 1), date(2027, 3, 1), Purpose::Prospective)
}

fn refusal<T: std::fmt::Debug>(r: Result<T, LedgerError>) -> Refusal {
    match r {
        Err(LedgerError::Refused(r)) => r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// `r` is `code` with its registered exit and a next action that meets the wire contract.
fn assert_refusal(r: &Refusal, code: RefCode, exit: ExitCode, next: NextActionKind) {
    assert_eq!(r.code, code, "{r:?}");
    assert_eq!(r.exit(), exit, "{r:?}");
    let n = r.next();
    n.check().unwrap();
    assert_eq!(n.kind, next, "{n:?}");
    r.envelope("forecast.register", "2027-01-15T08:00:00Z")
        .check()
        .unwrap();
}

fn step(test: &str, started: Instant, artifact: &[u8], codes: &[RefCode]) {
    println!(
        "{}",
        json!({
            "log": "ADR-VER-04",
            "gate": "BD-016",
            "bead": "BD-016",
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
            "step": test,
            "command": format!("cargo test -p fwaste-ledger --test forecast_registry {test}"),
            "exit_code": 0,
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(artifact)),
            "duration_ms": started.elapsed().as_millis() as u64,
            "refusal_codes": codes.iter().map(|c| c.code()).collect::<Vec<_>>(),
            "next_actions": [],
        })
    );
}

#[test]
fn a_prospective_forecast_registers_with_a_local_sequence_witness() {
    let t = Instant::now();
    let (mut w, dir) = open("register");
    let rec = february();
    let reg = register(&mut w, occ(1), World::Sim, &rec, at(0)).unwrap();
    assert_eq!(reg.witness.strength, WitnessStrength::LocalSequence);
    assert_eq!(
        (reg.witness.seq, reg.witness.root, reg.witness.tx_time),
        (reg.receipt.seq, reg.receipt.root, T0)
    );
    assert_eq!(reg.forecast, reg.receipt.key);
    // The journal record: a ForecastRegistration whose valid time is the horizon and whose payload is the record.
    let (body, _) = journal::records(&dir).unwrap().pop().unwrap();
    assert_eq!(body.kind, EffectKind::ForecastRegistration);
    assert_eq!(
        (body.valid_start, body.valid_end),
        (rec.horizon_start, rec.horizon_end)
    );
    let bytes = to_canonical_bytes(&rec).unwrap();
    assert_eq!(body.payload.len, bytes.len() as u64);
    let back: ForecastRecord = from_canonical_json(&bytes).unwrap();
    assert_eq!(back, rec);
    assert_eq!(to_canonical_bytes(&back).unwrap(), bytes);
    // Exactly once: a retry returns the same receipt, even after the horizon has begun.
    let again = register(&mut w, occ(1), World::Sim, &rec, at(10)).unwrap();
    assert_eq!(again, reg);
    let late_retry = register(
        &mut w,
        occ(1),
        World::Sim,
        &rec,
        TxTime::from_unix_seconds(T0 + 30 * DAY),
    )
    .unwrap();
    assert_eq!(late_retry.receipt, reg.receipt);
    assert_eq!(w.len(), 1);
    let views = known_at(&dir, at(0)).unwrap();
    assert_eq!(views.len(), 1);
    assert_eq!(
        (views[0].forecast, &views[0].record, &views[0].witness),
        (reg.forecast, &rec, &reg.witness)
    );
    step(
        "a_prospective_forecast_registers_with_a_local_sequence_witness",
        t,
        &bytes,
        &[],
    );
}

#[test]
fn planted_late_registrations_are_refused_and_commit_nothing() {
    let t = Instant::now();
    let (mut w, dir) = open("late");
    let cases = [
        (
            "the horizon starts on the registration day",
            date(2027, 1, 15),
            date(2027, 2, 15),
        ),
        (
            "the horizon began yesterday",
            date(2027, 1, 14),
            date(2027, 2, 14),
        ),
        (
            "the horizon ended last month",
            date(2026, 12, 1),
            date(2027, 1, 1),
        ),
    ];
    for (i, (name, start, end)) in cases.into_iter().enumerate() {
        let r = refusal(register(
            &mut w,
            occ(10 + i as u8),
            World::Sim,
            &tonnage(start, end, Purpose::Prospective),
            at(0),
        ));
        assert_refusal(
            &r,
            RefCode::Ref206,
            ExitCode::Refused,
            NextActionKind::Human,
        );
        assert!(r.cause.contains(&start.to_string()), "{name}: {r:?}");
        assert_eq!(w.len(), 0, "{name}: a refused registration committed");
    }
    // The day after registration is the first admissible start.
    register(
        &mut w,
        occ(20),
        World::Sim,
        &tonnage(date(2027, 1, 16), date(2027, 2, 16), Purpose::Prospective),
        at(0),
    )
    .unwrap();
    // The commit's time, not the caller's clock, decides: once a commit at 2027-01-31T23:00Z exists, a registration
    // made with a clock reading 2027-01-20 would be committed on the 31st, so a horizon starting that day is refused.
    let late = TxTime::from_unix_seconds(T0 + 16 * DAY + 15 * 3600);
    let p = to_canonical_bytes(&json!({"ticket": "t-1"})).unwrap();
    let it = Intent {
        occurrence: occ(30),
        kind: EffectKind::CustodyMove,
        world: World::Sim,
        cell: "cell-1",
        payload: &p,
        parents: &[],
        valid: TimeInterval::new(date(2027, 1, 31), date(2027, 2, 1)).unwrap(),
        expected: None,
    };
    w.admit(&it, late).unwrap();
    let before = w.len();
    let clock_behind = TxTime::from_unix_seconds(T0 + 5 * DAY);
    let r = refusal(register(
        &mut w,
        occ(31),
        World::Sim,
        &tonnage(date(2027, 1, 31), date(2027, 2, 28), Purpose::Prospective),
        clock_behind,
    ));
    assert_refusal(
        &r,
        RefCode::Ref206,
        ExitCode::Refused,
        NextActionKind::Human,
    );
    assert!(r.cause.contains("2027-01-31T23:00:00Z"), "{r:?}");
    assert_eq!(w.len(), before);
    // A labelled backtest over a past horizon is admitted, and backs no prospective claim, internal or public.
    let bt = register(
        &mut w,
        occ(40),
        World::Sim,
        &tonnage(date(2026, 1, 1), date(2026, 2, 1), Purpose::Backtest),
        at(0),
    )
    .unwrap();
    let views = known_at(&dir, late).unwrap();
    let view = views.iter().find(|v| v.forecast == bt.forecast).unwrap();
    for audience in [Audience::Internal, Audience::Public] {
        let r = check_prospective_claim(view, audience).unwrap_err();
        assert_refusal(
            &r,
            RefCode::Ref206,
            ExitCode::Refused,
            NextActionKind::Human,
        );
    }
    step(
        "planted_late_registrations_are_refused_and_commit_nothing",
        t,
        r.cause.as_bytes(),
        &[RefCode::Ref206],
    );
}

fn first_release(forecast: &str, value: &str, published: i64) -> ResolutionRecord {
    ResolutionRecord {
        forecast: forecast.to_string(),
        vintage: Vintage::FirstRelease,
        outcome: Outcome::Value { value: dec(value) },
        published,
        retrieved: published + 3600,
    }
}

#[test]
fn a_resolution_published_before_registration_is_refused() {
    let t = Instant::now();
    let (mut w, _dir) = open("early-resolution");
    let reg = register(&mut w, occ(1), World::Sim, &february(), at(0)).unwrap();
    let key = reg.forecast.to_string();
    let r = refusal(resolve(
        &mut w,
        occ(2),
        World::Sim,
        &first_release(&key, "10200", T0 - 1),
        at(100),
    ));
    assert_refusal(
        &r,
        RefCode::Ref206,
        ExitCode::Refused,
        NextActionKind::Human,
    );
    assert_eq!(w.len(), 1);
    // Published at the registration's own second is not before it.
    resolve(
        &mut w,
        occ(3),
        World::Sim,
        &first_release(&key, "10200", T0),
        at(100),
    )
    .unwrap();
    assert_eq!(w.len(), 2);
    step(
        "a_resolution_published_before_registration_is_refused",
        t,
        r.cause.as_bytes(),
        &[RefCode::Ref206],
    );
}

#[test]
fn vintages_stay_apart_and_a_later_revision_never_reaches_an_earlier_cut() {
    let t = Instant::now();
    let (mut w, dir) = open("vintages");
    let reg = register(&mut w, occ(1), World::Sim, &february(), at(0)).unwrap();
    let key = reg.forecast.to_string();
    let t1 = T0 + 50 * DAY;
    let t2 = T0 + 140 * DAY;
    let first = first_release(&key, "10200", t1 - 3600);
    resolve(
        &mut w,
        occ(2),
        World::Sim,
        &first,
        TxTime::from_unix_seconds(t1),
    )
    .unwrap();
    let revised = ResolutionRecord {
        vintage: Vintage::Named {
            name: "revised-2027-06".into(),
        },
        outcome: Outcome::Value {
            value: dec("10350"),
        },
        ..first_release(&key, "0", t2 - 3600)
    };
    resolve(
        &mut w,
        occ(3),
        World::Sim,
        &revised,
        TxTime::from_unix_seconds(t2),
    )
    .unwrap();
    let early = known_at(&dir, TxTime::from_unix_seconds(t1)).unwrap();
    let later = known_at(&dir, TxTime::from_unix_seconds(t2)).unwrap();
    assert_eq!(early[0].resolutions.len(), 1);
    assert_eq!(early[0].resolutions[0].record, first);
    assert_eq!(later[0].resolutions.len(), 2);
    assert_eq!(
        later[0].resolutions[0], early[0].resolutions[0],
        "the revision changed the first release"
    );
    assert_eq!(later[0].resolutions[1].record, revised);
    // Before any resolution was committed, the forecast is known and unresolved.
    assert!(known_at(&dir, at(0)).unwrap()[0].resolutions.is_empty());
    step(
        "vintages_stay_apart_and_a_later_revision_never_reaches_an_earlier_cut",
        t,
        &to_canonical_bytes(&revised).unwrap(),
        &[],
    );
}

#[test]
fn resolutions_are_checked_against_their_forecast() {
    let t = Instant::now();
    let (mut w, _dir) = open("resolution-checks");
    let reg = register(&mut w, occ(1), World::Sim, &february(), at(0)).unwrap();
    let mut cat = february();
    cat.dist = Distribution::Categorical {
        probabilities: vec![
            CategoryProbability {
                category: "above".into(),
                p: dec("0.6"),
            },
            CategoryProbability {
                category: "below".into(),
                p: dec("0.4"),
            },
        ],
    };
    cat.rule = ScoringRule::Log;
    let creg = register(&mut w, occ(2), World::Sim, &cat, at(0)).unwrap();
    let p = to_canonical_bytes(&json!({"ticket": "t-1"})).unwrap();
    let custody = w
        .admit(
            &Intent {
                occurrence: occ(3),
                kind: EffectKind::CustodyMove,
                world: World::Sim,
                cell: "cell-1",
                payload: &p,
                parents: &[],
                valid: TimeInterval::new(date(2027, 1, 15), date(2027, 1, 16)).unwrap(),
                expected: None,
            },
            at(1),
        )
        .unwrap();
    let k = reg.forecast.to_string();
    let ck = creg.forecast.to_string();
    let later = T0 + 50 * DAY;
    let cases: Vec<(&str, ResolutionRecord, &str)> = vec![
        (
            "not a key",
            first_release("nonsense", "1", later),
            "forecast \"nonsense\"",
        ),
        (
            "not a forecast",
            first_release(&custody.key.to_string(), "1", later),
            "is not a forecast registration",
        ),
        (
            "retrieved before published",
            ResolutionRecord {
                retrieved: later - 1,
                ..first_release(&k, "1", later)
            },
            "before it was published",
        ),
        (
            "a category for a quantile forecast",
            ResolutionRecord {
                outcome: Outcome::Category {
                    category: "above".into(),
                },
                ..first_release(&k, "1", later)
            },
            "does not resolve",
        ),
        (
            "a value for a categorical forecast",
            first_release(&ck, "1", later),
            "does not resolve",
        ),
        (
            "a category the forecast did not name",
            ResolutionRecord {
                outcome: Outcome::Category {
                    category: "level".into(),
                },
                ..first_release(&ck, "1", later)
            },
            "is not one the forecast named",
        ),
        (
            "unresolved without a reason",
            ResolutionRecord {
                outcome: Outcome::Unresolved { reason: " ".into() },
                ..first_release(&k, "1", later)
            },
            "does not resolve",
        ),
        (
            "a nameless vintage",
            ResolutionRecord {
                vintage: Vintage::Named {
                    name: String::new(),
                },
                ..first_release(&k, "1", later)
            },
            "a named vintage has a name",
        ),
    ];
    let before = w.len();
    for (i, (name, res, want)) in cases.iter().enumerate() {
        match resolve(
            &mut w,
            occ(50 + i as u8),
            World::Sim,
            res,
            TxTime::from_unix_seconds(later),
        ) {
            Err(LedgerError::Usage(m)) => assert!(m.contains(want), "{name}: {m}"),
            other => panic!("{name}: expected a usage error, got {other:?}"),
        }
    }
    assert_eq!(w.len(), before);
    // The matching outcomes are admitted.
    let ok = ResolutionRecord {
        outcome: Outcome::Category {
            category: "below".into(),
        },
        ..first_release(&ck, "1", later)
    };
    resolve(
        &mut w,
        occ(90),
        World::Sim,
        &ok,
        TxTime::from_unix_seconds(later),
    )
    .unwrap();
    let unresolved = ResolutionRecord {
        outcome: Outcome::Unresolved {
            reason: "the source did not publish by publication_by".into(),
        },
        ..first_release(&k, "1", later)
    };
    resolve(
        &mut w,
        occ(91),
        World::Sim,
        &unresolved,
        TxTime::from_unix_seconds(later),
    )
    .unwrap();
    step(
        "resolutions_are_checked_against_their_forecast",
        t,
        &to_canonical_bytes(&ok).unwrap(),
        &[],
    );
}

#[test]
fn open_fcst_1_default_a_local_witness_backs_no_public_prospective_claim() {
    let t = Instant::now();
    let (mut w, dir) = open("witness");
    register(&mut w, occ(1), World::Sim, &february(), at(0)).unwrap();
    let view = known_at(&dir, at(0)).unwrap().remove(0);
    check_prospective_claim(&view, Audience::Internal).unwrap();
    let r = check_prospective_claim(&view, Audience::Public).unwrap_err();
    assert_refusal(
        &r,
        RefCode::Ref216,
        ExitCode::EvidenceInsufficient,
        NextActionKind::Human,
    );
    let outcome = date(2027, 2, 1).days_since_epoch() * DAY;
    let anchor = |s: i64| AnchorRef {
        scheme: "rfc3161".into(),
        reference: "tsr:example".into(),
        at: s,
    };
    let with = |strength: WitnessStrength| {
        let mut v = view.clone();
        v.witness.strength = strength;
        check_prospective_claim(&v, Audience::Public).map_err(|r| r.code)
    };
    assert_eq!(
        with(WitnessStrength::IndependentlyWitnessedBefore {
            anchor: anchor(outcome - 1)
        }),
        Ok(())
    );
    assert_eq!(
        with(WitnessStrength::IndependentlyWitnessedBefore {
            anchor: anchor(outcome)
        }),
        Err(RefCode::Ref216)
    );
    assert_eq!(
        with(WitnessStrength::OperatorAttested {
            operator: "ops".into()
        }),
        Err(RefCode::Ref216)
    );
    assert_eq!(
        with(WitnessStrength::MultiWitness {
            anchors: vec![anchor(outcome - 9)]
        }),
        Err(RefCode::Ref216)
    );
    assert_eq!(
        with(WitnessStrength::MultiWitness {
            anchors: vec![anchor(outcome - 9), anchor(outcome - 5)]
        }),
        Ok(())
    );
    assert_eq!(
        with(WitnessStrength::MultiWitness {
            anchors: vec![anchor(outcome - 9), anchor(outcome + 5)]
        }),
        Err(RefCode::Ref216)
    );
    step(
        "open_fcst_1_default_a_local_witness_backs_no_public_prospective_claim",
        t,
        r.cause.as_bytes(),
        &[RefCode::Ref216],
    );
}

type Mutate = fn(&mut ForecastRecord);

#[test]
fn malformed_records_are_rejected_before_anything_is_written() {
    let t = Instant::now();
    let (mut w, _dir) = open("malformed");
    fn cat(r: &mut ForecastRecord, ps: &[(&str, &str)]) {
        r.dist = Distribution::Categorical {
            probabilities: ps
                .iter()
                .map(|(c, p)| CategoryProbability {
                    category: c.to_string(),
                    p: dec(p),
                })
                .collect(),
        };
        r.rule = ScoringRule::Brier;
    }
    fn q(r: &mut ForecastRecord, ps: &[(&str, &str)]) {
        r.dist = Distribution::Quantiles {
            points: ps
                .iter()
                .map(|(l, v)| QuantilePoint {
                    level: dec(l),
                    value: dec(v),
                })
                .collect(),
        };
    }
    let cases: Vec<(&str, Mutate, &str)> = vec![
        (
            "empty estimand",
            |r| r.estimand = " ".into(),
            "estimand is empty",
        ),
        (
            "baseline is the model",
            |r| r.baseline = r.model.clone(),
            "the baseline is the model itself",
        ),
        (
            "empty horizon",
            |r| r.horizon_end = r.horizon_start,
            "horizon",
        ),
        (
            "resolution declared before the outcome ends",
            |r| r.publication_by = date(2027, 2, 15),
            "publication_by",
        ),
        (
            "cut is not a root",
            |r| r.cut = "head".into(),
            "is not a state root",
        ),
        (
            "quantile level 0",
            |r| q(r, &[("0", "1"), ("0.5", "2")]),
            "strictly between 0 and 1",
        ),
        (
            "quantile level 1",
            |r| q(r, &[("0.5", "1"), ("1", "2")]),
            "strictly between 0 and 1",
        ),
        (
            "levels repeat",
            |r| q(r, &[("0.5", "1"), ("0.50", "2")]),
            "do not increase",
        ),
        (
            "quantiles cross",
            |r| q(r, &[("0.1", "5"), ("0.9", "4.99")]),
            "quantiles cross",
        ),
        ("no quantiles", |r| q(r, &[]), "at least one quantile"),
        (
            "probabilities sum to 0.99",
            |r| cat(r, &[("a", "0.5"), ("b", "0.49")]),
            "not exactly 1",
        ),
        (
            "probabilities sum past 1",
            |r| cat(r, &[("a", "0.5"), ("b", "0.5000001")]),
            "not exactly 1",
        ),
        (
            "log score with a zero probability",
            |r| {
                cat(r, &[("a", "1"), ("b", "0")]);
                r.rule = ScoringRule::Log;
            },
            "positive probability",
        ),
        (
            "negative probability",
            |r| cat(r, &[("a", "1.5"), ("b", "-0.5")]),
            "is negative",
        ),
        (
            "one category",
            |r| cat(r, &[("a", "1")]),
            "at least two categories",
        ),
        (
            "repeated category",
            |r| cat(r, &[("a", "0.5"), ("a", "0.5")]),
            "empty or repeated",
        ),
        (
            "CRPS on a categorical forecast",
            |r| {
                cat(r, &[("a", "0.5"), ("b", "0.5")]);
                r.rule = ScoringRule::Crps;
            },
            "does not score a categorical",
        ),
        (
            "log score on quantiles",
            |r| r.rule = ScoringRule::Log,
            "does not score a quantile",
        ),
        (
            "interval score without its quantiles",
            |r| r.rule = ScoringRule::IntervalScore { alpha: dec("0.2") },
            "needs the quantile at level",
        ),
        (
            "interval score alpha 1",
            |r| r.rule = ScoringRule::IntervalScore { alpha: dec("1") },
            "not strictly between 0 and 1",
        ),
        (
            "sample without a digest",
            |r| {
                r.dist = Distribution::Sample {
                    digest: "abc".into(),
                    n: 100,
                }
            },
            "sample's sha256 digest",
        ),
        (
            "empty sample",
            |r| {
                r.dist = Distribution::Sample {
                    digest: StateRoot::genesis().0.to_string(),
                    n: 0,
                }
            },
            "size of at least 1",
        ),
        (
            "sample not stored in the CAS",
            |r| {
                r.dist = Distribution::Sample {
                    digest: StateRoot::genesis().0.to_string(),
                    n: 1000,
                }
            },
            "store_sample",
        ),
        (
            "nameless vintage",
            |r| {
                r.target_vintage = VintageRule::NamedVintage {
                    name: String::new(),
                }
            },
            "target vintage",
        ),
    ];
    for (i, (name, mutate, want)) in cases.iter().enumerate() {
        let mut rec = february();
        mutate(&mut rec);
        match register(&mut w, occ(i as u8), World::Sim, &rec, at(0)) {
            Err(LedgerError::Usage(m)) => assert!(m.contains(want), "{name}: {m}"),
            other => panic!("{name}: expected a usage error, got {other:?}"),
        }
    }
    assert_eq!(w.len(), 0);
    // The matching well-formed records are admitted: probabilities summing to exactly 1 at mixed scales, an
    // interval score with its two quantiles, and a sample forecast under CRPS.
    let good: Vec<(&str, Mutate)> = vec![
        ("probabilities at mixed scales", |r| {
            cat(r, &[("a", "0.25"), ("b", "0.750")])
        }),
        ("a zero probability under the Brier score", |r| {
            cat(r, &[("a", "1"), ("b", "0")])
        }),
        ("interval score with its quantiles", |r| {
            r.rule = ScoringRule::IntervalScore { alpha: dec("0.1") }
        }),
    ];
    for (i, (name, mutate)) in good.iter().enumerate() {
        let mut rec = february();
        mutate(&mut rec);
        register(&mut w, occ(100 + i as u8), World::Sim, &rec, at(0))
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    }
    // A sample forecast registers once its values are stored in the ledger's CAS.
    let mut rec = february();
    rec.dist = store_sample(&w, &[dec("9500"), dec("10000"), dec("10750")]).unwrap();
    register(&mut w, occ(110), World::Sim, &rec, at(0))
        .unwrap_or_else(|e| panic!("sample under CRPS: {e:?}"));
    step(
        "malformed_records_are_rejected_before_anything_is_written",
        t,
        b"malformed",
        &[],
    );
}

// A worker can lose the caller on either side of its final journal sync.
// An independent reader must never acknowledge a partial row or take a lease.
#[test]
fn the_first_durable_forecast_is_the_only_witness_after_restart() {
    let rec = ForecastRecord {
        dist: Distribution::Quantiles {
            points: vec![QuantilePoint {
                level: dec("0.5"),
                value: dec("9007199254740993.01"),
            }],
        },
        ..february()
    };
    for stage in [
        Stage::CommitPartial,
        Stage::CommitWritten,
        Stage::CommitDurable,
    ] {
        let (mut writer, dir) = open("restart");
        let read = || registration_retry(&dir, occ(1), World::Sim, &rec).unwrap();
        assert_eq!(read(), None);
        writer.arm_fault(Fault::Crash(stage));
        assert!(matches!(
            register(&mut writer, occ(1), World::Sim, &rec, at(1)),
            Err(LedgerError::Crashed(at)) if at == stage
        ));
        drop(writer);
        let before = std::fs::read(dir.join(journal::JOURNAL)).unwrap();
        let recovered = read();
        assert_eq!(recovered.is_some(), stage.committed(), "{stage:?}");
        assert_eq!(std::fs::read(dir.join(journal::JOURNAL)).unwrap(), before);

        let (mut writer, recovery) = Writer::open(&dir, "w", at(2), 3600).unwrap();
        assert_eq!(recovery.truncated_bytes > 0, stage == Stage::CommitPartial);
        let reg = register(&mut writer, occ(1), World::Sim, &rec, at(3)).unwrap();
        if let Some(prior) = recovered {
            assert_eq!(prior, reg);
            assert_eq!(reg.witness.tx_time, T0 + 1);
        } else {
            assert_eq!(reg.witness.tx_time, T0 + 3);
        }
        let lease = std::fs::read(dir.join(journal::LEASE)).unwrap();
        let ready = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            let retry = || {
                ready.wait();
                read().unwrap()
            };
            let other = scope.spawn(retry);
            assert_eq!(retry(), reg);
            assert_eq!(other.join().unwrap(), reg);
        });
        assert_eq!(std::fs::read(dir.join(journal::LEASE)).unwrap(), lease);
        journal::verify_receipt(&dir, &reg.receipt).unwrap();
        assert_eq!(reg.witness.seq, 0);
        assert_eq!(writer.len(), 1);
        assert_eq!(known_at(&dir, at(3)).unwrap()[0].record, rec);

        // The original writer still has authority for a distinct admission.
        let mut changed = rec.clone();
        changed.model.push('2');
        for denied in [
            refusal(registration_retry(&dir, occ(1), World::Sim, &changed)),
            refusal(registration_retry(&dir, occ(1), World::Shadow, &rec)),
        ] {
            assert_eq!(denied.code, RefCode::Ref532);
            assert!(
                !denied
                    .cause
                    .contains(&reg.receipt.key.payload.0.to_string())
            );
            assert!(denied.evidence.is_empty());
        }
        register(&mut writer, occ(2), World::Sim, &changed, at(4)).unwrap();
        drop(writer);
        let (mut writer, _) = Writer::open(&dir, "later", at(50 * DAY), 3600).unwrap();
        assert_eq!(
            register(&mut writer, occ(1), World::Sim, &rec, at(50 * DAY)).unwrap(),
            reg
        );
        assert_eq!(read(), Some(reg));
        assert_eq!(journal::records(&dir).unwrap().len(), 2);

        // Damage after the matching entry still invalidates the prefix.
        let path = dir.join(journal::JOURNAL);
        let mut bytes = std::fs::read(&path).unwrap();
        let second = bytes.iter().position(|c| *c == b'\n').unwrap() + 1;
        bytes[second] = b'!';
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(
            refusal(registration_retry(&dir, occ(1), World::Sim, &rec)).code,
            RefCode::Ref531
        );
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
}

#[test]
fn a_lost_resolution_reply_retains_its_parent_and_knowledge_cut() {
    let (mut writer, dir) = open("resolve-retry");
    let f = register(&mut writer, occ(1), World::Sim, &february(), at(0)).unwrap();
    drop(writer);
    let found = known_at(&dir, at(0)).unwrap();
    let view = &found[0];
    let when = 50 * DAY;
    let res = first_release(&f.forecast.to_string(), "10000.01", T0 + when);
    let read = || resolution_retry(&dir, occ(2), view, &res).unwrap();
    assert_eq!(read(), None);
    let (mut writer, _) = Writer::open(&dir, "later", at(when), DAY).unwrap();
    writer.arm_fault(Fault::Crash(Stage::CommitDurable));
    assert!(matches!(
        resolve(&mut writer, occ(2), World::Sim, &res, at(when + 3601)),
        Err(LedgerError::Crashed(Stage::CommitDurable))
    ));
    drop(writer);
    let lease = std::fs::read(dir.join(journal::LEASE)).unwrap();
    let original = read().unwrap();
    assert_eq!(read(), Some(original));
    assert_eq!(original.seq, 1);
    assert_eq!(std::fs::read(dir.join(journal::LEASE)).unwrap(), lease);
    let journal = journal::records(&dir).unwrap();
    assert_eq!(journal.len(), 2);
    assert_eq!(journal[1].0.parents, [f.forecast]);
    assert_eq!(journal[1].1, original.root);
    assert_eq!(journal[1].0.key(), original.key);
    assert_eq!(known_at(&dir, at(when + 3600)).unwrap(), found);
    assert_eq!(
        known_at(&dir, at(when + 3601)).unwrap()[0].resolutions[0].record,
        res
    );
    let mut other = res.clone();
    other.retrieved += 1;
    assert_eq!(
        refusal(resolution_retry(&dir, occ(2), view, &other)).code,
        RefCode::Ref532
    );
    assert_eq!(
        refusal(resolution_retry(&dir, occ(1), view, &res)).code,
        RefCode::Ref532
    );
    assert_eq!(read(), Some(original));
    assert_eq!(journal::records(&dir).unwrap(), journal);
}

#[test]
fn a_retry_cannot_restore_collected_data_or_conceal_changed_bytes() {
    for sample in [false, true] {
        let (mut writer, dir) = open("retry-retention");
        let mut rec = february();
        rec.dist = store_sample(&writer, &[dec("10000"), dec("11000")]).unwrap();
        let reg = register(&mut writer, occ(1), World::Sim, &rec, at(0)).unwrap();
        let Distribution::Sample { digest, .. } = &rec.dist else {
            unreachable!()
        };
        let target = if sample {
            fwaste_ledger::Digest::parse(digest).unwrap()
        } else {
            reg.forecast.payload.0
        };
        let path = writer.cas().object_path(&target);
        let retry = || registration_retry(&dir, occ(1), World::Sim, &rec);
        let saved = std::fs::read(&path).unwrap();
        let mut damaged = saved.clone();
        damaged[1] ^= 1;
        std::fs::write(&path, &damaged).unwrap();
        assert_eq!(refusal(retry()).code, RefCode::Ref530);
        assert_eq!(
            refusal(register(&mut writer, occ(1), World::Sim, &rec, at(1))).code,
            RefCode::Ref530
        );
        assert_eq!(std::fs::read(&path).unwrap(), damaged);
        std::fs::write(&path, &saved).unwrap();
        assert_eq!(retry().unwrap(), Some(reg.clone()));
        writer
            .expire(&target, "test-policy", "retention period over", at(2))
            .unwrap();
        writer.gc().unwrap();
        assert!(!path.exists());
        assert_eq!(retry().unwrap(), Some(reg.clone()));
        assert_eq!(
            register(&mut writer, occ(1), World::Sim, &rec, at(3)).unwrap(),
            reg
        );
        assert!(!path.exists());
        assert_eq!(journal::records(&dir).unwrap().len(), 1);
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 32, ..ProptestConfig::default() })]

    // Float conversion would lose both adjacent hundredths here.
    #[test]
    fn a_new_hundredth_cannot_reuse_an_occurrence(
        whole in 9_007_199_254_740_993_i64..9_007_199_254_840_993_i64,
        fraction in 0_u8..99,
    ) {
        let (mut w, dir) = open("changed-quantity");
        let offered = |part: u8| ForecastRecord {
            dist: Distribution::Quantiles {
                points: vec![QuantilePoint {level: dec("0.5"), value: dec(&format!("{whole}.{part:02}"))}],
            },
            ..february()
        };
        let rec = offered(fraction);
        let saved = register(&mut w, occ(1), World::Sim, &rec, at(0)).unwrap();
        let denied = refusal(registration_retry(&dir, occ(1), World::Sim, &offered(fraction+1)));
        prop_assert_eq!(denied.code, RefCode::Ref532);
        prop_assert!(!denied.cause.contains(&saved.forecast.payload.0.to_string()));
        prop_assert_eq!(registration_retry(&dir, occ(1), World::Sim, &rec).unwrap(), Some(saved));
        prop_assert_eq!(journal::records(&dir).unwrap().len(), 1);
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 256, ..ProptestConfig::default() })]

    /// A prospective registration made on day D is refused with REF-206 exactly when its horizon starts on or before
    /// D; otherwise it commits, and reads back unchanged at its own cut.
    #[test]
    fn refused_exactly_when_the_horizon_has_begun(offset in -400i64..400, len in 1i64..120, secs in 0i64..DAY) {
        let today = T0.div_euclid(DAY);
        let now = TxTime::from_unix_seconds(today * DAY + secs);
        let rec = tonnage(day(today + offset), day(today + offset + len), Purpose::Prospective);
        let rec = ForecastRecord { publication_by: day(today + offset + len + 30), ..rec };
        let dir = fresh("prop");
        let (mut w, _) = Writer::open(&dir, "w", now, 3600).unwrap();
        match register(&mut w, occ(1), World::Sim, &rec, now) {
            Err(LedgerError::Refused(r)) => {
                prop_assert!(offset <= 0, "refused at offset {}: {:?}", offset, r);
                prop_assert_eq!(r.code, RefCode::Ref206);
                prop_assert_eq!(w.len(), 0);
            }
            Ok(reg) => {
                prop_assert!(offset > 0, "admitted at offset {}", offset);
                let views = known_at(&dir, now).unwrap();
                prop_assert_eq!(&views[0].record, &rec);
                prop_assert_eq!(views[0].witness.seq, reg.receipt.seq);
            }
            Err(e) => prop_assert!(false, "unexpected {:?}", e),
        }
    }
}
