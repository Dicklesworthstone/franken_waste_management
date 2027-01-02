//! BD-016's scores and monitors (ADR-FCST-01 and 03): hand-computed scores for every rule, the Brier score's
//! propriety over generated forecasts, the log score's monotonicity, and a monitor over forecasts registered and
//! resolved in a real ledger. Sample forecasts: CRPS checked against hand values and against an independent oracle
//! (the exact integral of the squared CDF gap), and a sample monitor in a real ledger whose stored sample is then
//! altered.

use fwaste_core::claim::{Estimation, KnowledgeStatus};
use fwaste_core::refusal::RefCode;
use fwaste_core::time::{Date, TxTime};
use fwaste_core::{Ratio, Rounding};
use fwaste_ledger::cas::Cas;
use fwaste_ledger::forecast_registry::{
    CategoryProbability, Distribution, ForecastRecord, Outcome, Purpose, QuantilePoint,
    ResolutionRecord, ScoringRule, Vintage, VintageRule, known_at, read_sample, register, resolve,
    sample_distribution, store_sample,
};
use fwaste_ledger::forecast_score::{Monitor, MonitorStatus, Score, score, score_in, score_sample};
use fwaste_ledger::journal;
use fwaste_ledger::{Digest, LedgerError, OccurrenceId, StateRoot, Writer};
use fwaste_wire::envelope::World;
use fwaste_wire::exact::Decimal;
use proptest::prelude::*;
use std::path::PathBuf;

/// 2027-01-15T08:00:00Z.
const T0: i64 = 1_800_000_000;
const DAY: i64 = 86_400;

fn dec(s: &str) -> Decimal {
    Decimal::parse(s).unwrap()
}

fn quantiles() -> Distribution {
    Distribution::Quantiles {
        points: [("0.05", "9000"), ("0.5", "10000"), ("0.95", "11500")]
            .iter()
            .map(|(l, v)| QuantilePoint {
                level: dec(l),
                value: dec(v),
            })
            .collect(),
    }
}

fn categorical(ps: &[(&str, &str)]) -> Distribution {
    Distribution::Categorical {
        probabilities: ps
            .iter()
            .map(|(c, p)| CategoryProbability {
                category: c.to_string(),
                p: dec(p),
            })
            .collect(),
    }
}

fn record(
    start: Date,
    model: &str,
    baseline: &str,
    dist: Distribution,
    rule: ScoringRule,
) -> ForecastRecord {
    let end = start.first_of_month_plus(1).unwrap();
    ForecastRecord {
        estimand: "tonnage.msw.monthly".into(),
        subject: "site:analog-01".into(),
        horizon_start: start,
        horizon_end: end,
        cut: StateRoot::genesis().0.to_string(),
        dist,
        rule,
        resolution_source: "scale-tickets".into(),
        publication_by: Date::new(2027, 12, 31).unwrap(),
        target_vintage: VintageRule::FirstRelease,
        model: model.into(),
        baseline: baseline.into(),
        purpose: Purpose::Prospective,
    }
}

fn feb(dist: Distribution, rule: ScoringRule) -> ForecastRecord {
    record(
        Date::new(2027, 2, 1).unwrap(),
        "fcst-v1",
        "seasonal-naive",
        dist,
        rule,
    )
}

fn value(s: &str) -> Outcome {
    Outcome::Value { value: dec(s) }
}

fn category(s: &str) -> Outcome {
    Outcome::Category {
        category: s.to_string(),
    }
}

/// Tests for real amounts require the finite variant and retain the exactness flag.
#[track_caller]
fn finite(s: Option<Score>) -> (Decimal, bool) {
    match s {
        Some(Score::Value { score, exact }) => Ok((score, exact)),
        other => Err(other),
    }
    .expect("expected a finite score")
}

fn written(s: Option<Score>) -> (String, bool) {
    let (amount, exact) = finite(s);
    (amount.to_string(), exact)
}

#[track_caller]
fn assert_usage<T: std::fmt::Debug>(outcome: Result<T, LedgerError>, message: &str) {
    let err = outcome.expect_err("expected a usage error");
    assert!(
        matches!(&err, LedgerError::Usage(m) if m.contains(message)),
        "expected a usage error containing {message:?}, got {err:?}"
    );
}

#[track_caller]
fn breach(status: &MonitorStatus) -> (u32, String) {
    match status {
        MonitorStatus::Breached { pairs, mean_excess } => Ok((*pairs, mean_excess.to_string())),
        other => Err(other),
    }
    .expect("expected a breach")
}

#[test]
fn crps_from_quantiles_is_twice_the_mean_quantile_score() {
    let f = feb(quantiles(), ScoringRule::Crps);
    // y = 10200: 0.05·1200 + 0.5·200 + 0.05·1300 = 225; × 2/3 = 150.
    assert_eq!(
        written(score(&f, &value("10200")).unwrap()),
        ("150.000000000000000000".to_string(), true)
    );
    // y = 8000: 0.95·1000 + 0.5·2000 + 0.05·3500 = 2125; × 2/3 = 1416.66…, rounded half-even and flagged.
    assert_eq!(
        written(score(&f, &value("8000")).unwrap()),
        ("1416.666666666666666667".to_string(), false)
    );
    // y = 11500, on the top quantile: 0.05·2500 + 0.5·1500 + 0 = 875; × 2/3 = 583.33…
    assert_eq!(
        written(score(&f, &value("11500")).unwrap()),
        ("583.333333333333333333".to_string(), false)
    );
    // A forecast that put every quantile on the outcome scores 0; moving the outcome away raises the score.
    let point = feb(
        Distribution::Quantiles {
            points: ["0.1", "0.5", "0.9"]
                .iter()
                .map(|l| QuantilePoint {
                    level: dec(l),
                    value: dec("10000"),
                })
                .collect(),
        },
        ScoringRule::Crps,
    );
    assert_eq!(
        written(score(&point, &value("10000")).unwrap()),
        ("0.000000000000000000".to_string(), true)
    );
    // Off by d either way, a symmetric point forecast scores (2/3)(0.1 + 0.5 + 0.9)·d = d.
    for y in ["9990", "10010"] {
        assert_eq!(
            written(score(&point, &value(y)).unwrap()).0,
            "10.000000000000000000"
        );
    }
}

#[test]
fn the_interval_score_penalizes_misses_by_two_over_alpha() {
    let f = feb(
        quantiles(),
        ScoringRule::IntervalScore { alpha: dec("0.1") },
    );
    for (y, want) in [
        ("10200", "2500"),
        ("8000", "22500"),
        ("12000", "12500"),
        ("9000", "2500"),
    ] {
        let (s, exact) = written(score(&f, &value(y)).unwrap());
        assert_eq!(s, format!("{want}.000000000000000000"), "y = {y}");
        assert!(exact);
    }
}

#[test]
fn brier_and_log_scores_for_categorical_forecasts() {
    let d = categorical(&[("a", "0.7"), ("b", "0.2"), ("c", "0.1")]);
    let brier = feb(d.clone(), ScoringRule::Brier);
    // (0.7 − 1)² + 0.2² + 0.1² = 0.14; an unlisted outcome had probability 0: 0.49 + 0.04 + 0.01 + 1 = 1.54.
    assert_eq!(
        written(score(&brier, &category("a")).unwrap()).0,
        "0.140000000000000000"
    );
    assert_eq!(
        written(score(&brier, &category("z")).unwrap()).0,
        "1.540000000000000000"
    );
    let log = feb(d, ScoringRule::Log);
    assert_eq!(
        written(score(&log, &category("a")).unwrap()),
        ("0.356674943939".to_string(), false)
    );
    assert_eq!(score(&log, &category("z")).unwrap(), Some(Score::Infinite));
    let certain = feb(categorical(&[("a", "1")]), ScoringRule::Log);
    assert_eq!(
        written(score(&certain, &category("a")).unwrap()),
        ("0.000000000000".to_string(), true)
    );
}

#[test]
fn unresolved_samples_and_mismatches() {
    let f = feb(quantiles(), ScoringRule::Crps);
    assert_eq!(
        score(
            &f,
            &Outcome::Unresolved {
                reason: "not published".into()
            }
        )
        .unwrap(),
        None
    );
    assert!(matches!(
        score(&f, &category("a")),
        Err(LedgerError::Usage(_))
    ));
    let sample = feb(
        Distribution::Sample {
            digest: format!("sha256-{}", "0".repeat(64)),
            n: 1000,
        },
        ScoringRule::Crps,
    );
    assert!(matches!(
        score(&sample, &value("1")).unwrap(),
        Some(Score::NotComputable { .. })
    ));
}

/// Two-decimal probabilities over three categories, as (p_a, p_b, p_c) in hundredths summing to 100.
fn arb_dist() -> impl Strategy<Value = [i64; 3]> {
    (0i64..=100)
        .prop_flat_map(|a| (Just(a), 0i64..=(100 - a)))
        .prop_map(|(a, b)| [a, b, 100 - a - b])
}

fn hundredths(ps: [i64; 3]) -> Distribution {
    let s: Vec<String> = ps
        .iter()
        .map(|p| format!("{}", Decimal::new(i128::from(*p), 2).unwrap()))
        .collect();
    categorical(&[("a", &s[0]), ("b", &s[1]), ("c", &s[2])])
}

/// The expected Brier score of forecast `q` when the outcome is drawn from `p`, in units of 10^-18 / 100.
fn expected_brier(q: [i64; 3], p: [i64; 3]) -> i128 {
    let f = feb(hundredths(q), ScoringRule::Brier);
    ["a", "b", "c"]
        .iter()
        .zip(p)
        .map(|(c, w)| {
            let (score, exact) = finite(score(&f, &category(c)).unwrap());
            assert!(exact, "a Brier score of two-decimal probabilities is exact");
            assert_eq!(score.scale(), 18);
            score.mantissa() * i128::from(w)
        })
        .sum()
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 256, ..ProptestConfig::default() })]

    /// The Brier score is strictly proper: under any true distribution p, forecasting p scores strictly better in
    /// expectation than any other forecast q. The difference is exactly Σ (q − p)².
    #[test]
    fn brier_is_strictly_proper(p in arb_dist(), q in arb_dist()) {
        let honest = expected_brier(p, p);
        let other = expected_brier(q, p);
        let gap: i128 = p.iter().zip(q).map(|(a, b)| i128::from((a - b) * (a - b))).sum();
        // `expected_brier` is 100 × E[score] × 10^18 and `gap` is Σ (q − p)² × 10^4, so the difference is gap × 10^16.
        prop_assert_eq!(other - honest, gap * 10_000_000_000_000_000);
        prop_assert_eq!(other > honest, p != q);
    }

    /// The log score falls as the probability of the outcome rises.
    #[test]
    fn the_log_score_is_monotone(a in 1i64..=99, b in 1i64..=99) {
        let s = |x: i64| {
            let f = feb(hundredths([x, 100 - x, 0]), ScoringRule::Log);
            let (score, _) = finite(score(&f, &category("a")).unwrap());
            score.mantissa()
        };
        prop_assert_eq!(a.cmp(&b), s(b).cmp(&s(a)));
    }
}

// ------------------------------------------------------------------------------------------- monitors, e2e

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_monitor_breaches_when_the_model_trails_its_baseline() {
    let dir = Scratch(
        PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join("forecast-score")
            .join(format!("monitor-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir.0);
    let (mut w, _) = Writer::open(&dir.0, "w", TxTime::from_unix_seconds(T0), 3600).unwrap();
    let narrow = |centre: i64| Distribution::Quantiles {
        points: [
            ("0.05", centre - 100),
            ("0.5", centre),
            ("0.95", centre + 100),
        ]
        .iter()
        .map(|(l, v)| QuantilePoint {
            level: dec(l),
            value: Decimal::new(i128::from(*v), 0).unwrap(),
        })
        .collect(),
    };
    // Three months. The model centres on 10000; the baseline on the outcome, 12000. The model trails every month.
    let mut n = 0u8;
    let mut keys = Vec::new();
    for month in 2..=4u8 {
        let start = Date::new(2027, month, 1).unwrap();
        for (model, baseline, centre) in [
            ("fcst-v1", "seasonal-naive", 10_000),
            ("seasonal-naive", "climatology", 12_000),
        ] {
            n += 1;
            let rec = record(start, model, baseline, narrow(centre), ScoringRule::Crps);
            let reg = register(
                &mut w,
                OccurrenceId::from_bytes([n; 16]),
                World::Sim,
                &rec,
                TxTime::from_unix_seconds(T0),
            )
            .unwrap();
            keys.push(reg.forecast.to_string());
        }
    }
    let published = T0 + 120 * DAY;
    for k in &keys {
        n += 1;
        resolve(
            &mut w,
            OccurrenceId::from_bytes([n; 16]),
            World::Sim,
            &ResolutionRecord {
                forecast: k.clone(),
                vintage: Vintage::FirstRelease,
                outcome: value("12000"),
                published,
                retrieved: published + 3600,
            },
            TxTime::from_unix_seconds(published + 7200),
        )
        .unwrap();
    }
    // A later vintage revises the outcome in the model's favour; the first-release monitor does not see it.
    n += 1;
    resolve(
        &mut w,
        OccurrenceId::from_bytes([n; 16]),
        World::Sim,
        &ResolutionRecord {
            forecast: keys[0].clone(),
            vintage: Vintage::Final,
            outcome: value("10000"),
            published: published + DAY,
            retrieved: published + DAY + 3600,
        },
        TxTime::from_unix_seconds(published + DAY + 7200),
    )
    .unwrap();

    let views = known_at(&dir.0, TxTime::from_unix_seconds(published + 2 * DAY)).unwrap();
    assert_eq!(views.len(), 6);
    assert!(
        views
            .iter()
            .all(|v| v.resolutions.iter().all(|r| r.score.is_some()))
    );
    let monitor = |min_pairs, threshold: &str, vintage| Monitor {
        model: "fcst-v1".into(),
        baseline: "seasonal-naive".into(),
        vintage,
        min_pairs,
        threshold: dec(threshold),
    };
    // Model CRPS at y = 12000 with quantiles 9900/10000/10100: (0.05·2100 + 0.5·2000 + 0.95·1900)·2/3 = 1940;
    // the baseline's (11900/12000/12100): (0.05·100 + 0 + 0.05·100)·2/3 = 20/3. Mean excess 5800/3 over three pairs.
    let s = monitor(3, "100", Vintage::FirstRelease)
        .evaluate(&views)
        .unwrap();
    assert_eq!(breach(&s), (3, "1933.333333333333333333".to_string()));
    let first = monitor(3, "100", Vintage::FirstRelease)
        .review_in(&dir.0, &views)
        .unwrap();
    assert_eq!(first.current, s);
    assert_eq!(first.first_breach, Some((published + 7200, s.clone())));
    for other in [
        monitor(3, "5000", Vintage::FirstRelease),
        monitor(4, "100", Vintage::FirstRelease),
        monitor(1, "100", Vintage::Final),
    ] {
        assert_eq!(other.review_in(&dir.0, &views).unwrap().first_breach, None);
    }
    let demoted = s.demote(&KnowledgeStatus::observed(Estimation::Known));
    assert_eq!(demoted.estimation, Estimation::Estimated);
    assert_eq!(demoted, KnowledgeStatus::observed(Estimation::Estimated));
    for estimation in [Estimation::Estimated, Estimation::Unknown] {
        let prior = KnowledgeStatus::observed(estimation);
        assert_eq!(s.demote(&prior), prior);
    }

    assert!(matches!(
        monitor(3, "5000", Vintage::FirstRelease)
            .evaluate(&views)
            .unwrap(),
        MonitorStatus::Within { pairs: 3, .. }
    ));
    assert_eq!(
        monitor(4, "100", Vintage::FirstRelease)
            .evaluate(&views)
            .unwrap(),
        MonitorStatus::Insufficient { pairs: 3 }
    );
    // Only one pair has a final vintage on the model side and none on the baseline side.
    assert_eq!(
        monitor(1, "100", Vintage::Final).evaluate(&views).unwrap(),
        MonitorStatus::Insufficient { pairs: 0 }
    );
    // Selecting a vintage must never change that row's denominator. One
    // model release and one baseline-only correction both cover three
    // registrations, even though neither can yet be paired.
    use fwaste_ledger::forecast_score::comparison::{Exclusion, comparisons_in};
    let corrected = Vintage::Named {
        name: "recount".into(),
    };
    resolve(
        &mut w,
        OccurrenceId::from_bytes([n + 1; 16]),
        World::Sim,
        &ResolutionRecord {
            forecast: keys[3].clone(),
            vintage: corrected.clone(),
            outcome: value("12500"),
            published: published + 2 * DAY,
            retrieved: published + 3 * DAY,
        },
        TxTime::from_unix_seconds(published + 2 * DAY),
    )
    .unwrap();
    let read = |t| known_at(&dir.0, TxTime::from_unix_seconds(t)).unwrap();
    let board = |v: &[_]| comparisons_in(&dir.0, v, Some("fcst-v1"), None).unwrap();
    let earlier = board(&views);
    assert_eq!(earlier.len(), 2);
    assert_eq!(board(&read(published + 3 * DAY - 1)), earlier);
    let mut later = read(published + 3 * DAY);
    let all = board(&later);
    assert_eq!(all.len(), 3);
    for group in &all {
        let m = monitor(1, "100", group.vintage.clone());
        let (_, matched) = m.report_in(&dir.0, &later).unwrap();
        assert_eq!(matched.as_slice(), std::slice::from_ref(group));
        assert_eq!(group.observations.len(), 3);
        match &group.vintage {
            Vintage::FirstRelease => assert_eq!((group.scored, group.pairs), (3, 3)),
            Vintage::Final => {
                assert_eq!((group.scored, group.unresolved, group.pairs), (1, 2, 0));
                assert_eq!(
                    group.observations[0].excluded,
                    Some(Exclusion::MissingBaselineResolution)
                );
            }
            Vintage::Named { .. } => {
                assert_eq!(group.vintage, corrected);
                assert_eq!((group.scored, group.unresolved, group.pairs), (0, 3, 0));
                assert_eq!(group.mean_excess, None);
                for row in &group.observations {
                    assert_eq!(row.excluded, Some(Exclusion::MissingModelResolution));
                }
                assert_eq!(group.observations[1].baseline_resolutions.len(), 1);
            }
        }
    }
    later.reverse();
    assert_eq!(board(&later), all);
    let within = MonitorStatus::Within {
        pairs: 3,
        mean_excess: dec("0"),
    };
    assert_eq!(
        within
            .demote(&KnowledgeStatus::observed(Estimation::Known))
            .estimation,
        Estimation::Known
    );
}

// --------------------------------------------------------------------------------------------------- samples

fn draws(xs: &[&str]) -> Vec<Decimal> {
    xs.iter().map(|x| dec(x)).collect()
}

fn sample_forecast(values: &[Decimal]) -> ForecastRecord {
    feb(sample_distribution(values).unwrap(), ScoringRule::Crps)
}

#[test]
fn crps_from_a_sample_is_the_crps_of_its_empirical_distribution() {
    for (xs, y, want, exact) in [
        // One draw: the absolute error.
        (&["7"][..], "10", "3.000000000000000000", true),
        // F = 1/2 on [0, 1): the integral of (1/2 − 1)² over it is 1/4.
        (&["0", "1"][..], "0", "0.250000000000000000", true),
        // Mean |x − y| is 1 and the pairwise spread 10/16: 1 − 5/8.
        (
            &["1", "2", "3", "4"][..],
            "2.5",
            "0.375000000000000000",
            true,
        ),
        // Draw order changes the digest, not the score.
        (
            &["4", "1", "3", "2"][..],
            "2.5",
            "0.375000000000000000",
            true,
        ),
        // 2000 − 400/9 = 17600/9.
        (
            &["9900", "10000", "10100"][..],
            "12000",
            "1955.555555555555555556",
            false,
        ),
    ] {
        let values = draws(xs);
        let rec = sample_forecast(&values);
        assert_eq!(
            written(score_sample(&rec, &value(y), &values).unwrap()),
            (want.to_string(), exact),
            "{xs:?} at {y}"
        );
        // Without the values the pure score cannot be computed.
        assert!(matches!(
            score(&rec, &value(y)).unwrap(),
            Some(Score::NotComputable { .. })
        ));
    }
    let values = draws(&["1", "2", "3", "4"]);
    let rec = sample_forecast(&values);
    let unresolved = Outcome::Unresolved {
        reason: "not yet published".into(),
    };
    assert_eq!(score_sample(&rec, &unresolved, &values).unwrap(), None);
    // Values that are not the registered sample: reordered, one dropped, one changed.
    for other in [
        draws(&["4", "3", "2", "1"]),
        draws(&["1", "2", "3"]),
        draws(&["1", "2", "3", "5"]),
    ] {
        let error = score_sample(&rec, &value("2.5"), &other).unwrap_err();
        assert!(
            matches!(&error, LedgerError::Refused(r) if r.code == RefCode::Ref530),
            "{other:?}: expected REF-530, got {error:?}"
        );
    }
    assert!(matches!(
        score_sample(&rec, &category("a"), &values),
        Err(LedgerError::Usage(_))
    ));
    assert!(matches!(
        sample_distribution(&[]),
        Err(LedgerError::Usage(_))
    ));
}

/// The CRPS of the empirical distribution of `xs` at `y` (both in tenths), as the integral of
/// (F_n(t) − 1{t ≥ y})² summed exactly over the intervals between consecutive points: an oracle independent of the
/// scorer's pairwise form.
fn crps_by_integral(xs: &[i64], y: i64) -> Ratio {
    let n = i128::try_from(xs.len()).unwrap();
    let mut points = xs.to_vec();
    points.push(y);
    points.sort_unstable();
    points.dedup();
    let mut total = Ratio::int(0).unwrap();
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let at_or_below = i128::try_from(xs.iter().filter(|x| **x <= a).count()).unwrap();
        let gap = Ratio::new(at_or_below, n)
            .unwrap()
            .checked_sub(Ratio::int(i128::from(a >= y)).unwrap())
            .unwrap();
        let width = Ratio::new(i128::from(b - a), 10).unwrap();
        total = total
            .checked_add(gap.checked_mul(gap).unwrap().checked_mul(width).unwrap())
            .unwrap();
    }
    total
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 512, ..ProptestConfig::default() })]

    /// The scorer's pairwise form equals the integral of the squared CDF gap, written to 18 places.
    #[test]
    fn sample_crps_equals_the_integral_of_the_squared_cdf_gap(
        xs in prop::collection::vec(-500i64..500, 1..40),
        y in -600i64..600,
    ) {
        let values: Vec<Decimal> = xs
            .iter()
            .map(|x| Decimal::new(i128::from(*x), 1).unwrap())
            .collect();
        let rec = sample_forecast(&values);
        let outcome = Outcome::Value { value: Decimal::new(i128::from(y), 1).unwrap() };
        let want = crps_by_integral(&xs, y).to_decimal(18, Rounding::HalfEven).unwrap();
        let (got, _) = written(score_sample(&rec, &outcome, &values).unwrap());
        prop_assert_eq!(got, want.to_string());
    }
}

#[test]
fn a_sample_forecast_is_stored_scored_from_the_cas_and_monitored() {
    let dir = Scratch(
        PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join("forecast-score")
            .join(format!("sample-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir.0);
    let (mut w, _) = Writer::open(&dir.0, "w", TxTime::from_unix_seconds(T0), 3600).unwrap();
    let around = |centre: i64| -> Vec<Decimal> {
        [centre - 100, centre, centre + 100]
            .iter()
            .map(|v| Decimal::new(i128::from(*v), 0).unwrap())
            .collect()
    };
    let feb1 = Date::new(2027, 2, 1).unwrap();

    // A sample that was never stored is refused at registration: its values could be withheld once the outcome is
    // known, leaving the forecast unscored and its monitor blind.
    let dist = sample_distribution(&around(10_000)).unwrap();
    let unstored = record(
        feb1,
        "fcst-v1",
        "seasonal-naive",
        dist.clone(),
        ScoringRule::Crps,
    );
    assert_usage(
        register(
            &mut w,
            OccurrenceId::from_bytes([200; 16]),
            World::Sim,
            &unstored,
            TxTime::from_unix_seconds(T0),
        ),
        "store_sample",
    );
    // Stored, it is the same distribution. Registered with another size, it is still refused.
    assert_eq!(store_sample(&w, &around(10_000)).unwrap(), dist);
    let Distribution::Sample { digest, .. } = &dist else {
        unreachable!()
    };
    let wrong_size = record(
        feb1,
        "fcst-v1",
        "seasonal-naive",
        Distribution::Sample {
            digest: digest.clone(),
            n: 4,
        },
        ScoringRule::Crps,
    );
    assert_usage(
        register(
            &mut w,
            OccurrenceId::from_bytes([201; 16]),
            World::Sim,
            &wrong_size,
            TxTime::from_unix_seconds(T0),
        ),
        "registered with 4",
    );
    assert_eq!(w.len(), 0);

    // Three months of model and baseline samples: the model centres on 10000, the baseline on the outcome, 12000.
    let mut n = 0u8;
    let mut keys = Vec::new();
    for month in 2..=4u8 {
        let start = Date::new(2027, month, 1).unwrap();
        for (model, baseline, centre) in [
            ("fcst-v1", "seasonal-naive", 10_000),
            ("seasonal-naive", "climatology", 12_000),
        ] {
            n += 1;
            let dist = store_sample(&w, &around(centre)).unwrap();
            let rec = record(start, model, baseline, dist, ScoringRule::Crps);
            let reg = register(
                &mut w,
                OccurrenceId::from_bytes([n; 16]),
                World::Sim,
                &rec,
                TxTime::from_unix_seconds(T0),
            )
            .unwrap();
            keys.push(reg.forecast.to_string());
        }
    }
    let published = T0 + 120 * DAY;
    for k in &keys {
        n += 1;
        resolve(
            &mut w,
            OccurrenceId::from_bytes([n; 16]),
            World::Sim,
            &ResolutionRecord {
                forecast: k.clone(),
                vintage: Vintage::FirstRelease,
                outcome: value("12000"),
                published,
                retrieved: published + 3600,
            },
            TxTime::from_unix_seconds(published + 7200),
        )
        .unwrap();
    }
    let cut = TxTime::from_unix_seconds(published + DAY);
    let views = known_at(&dir.0, cut).unwrap();
    assert_eq!(views.len(), 6);
    // Each resolution is scored from the stored sample: the model's CRPS is 2000 − 400/9, the baseline's 200/9.
    let (model, baseline) = (&views[0], &views[1]);
    assert_eq!(
        read_sample(&dir.0, &model.record.dist).unwrap(),
        around(10_000)
    );
    assert_eq!(
        written(model.resolutions[0].score.clone()),
        ("1955.555555555555555556".to_string(), false)
    );
    assert_eq!(
        written(baseline.resolutions[0].score.clone()),
        ("22.222222222222222222".to_string(), false)
    );
    assert_eq!(
        score_in(&dir.0, &model.record, &value("12000")).unwrap(),
        model.resolutions[0].score
    );

    let monitor = Monitor {
        model: "fcst-v1".into(),
        baseline: "seasonal-naive".into(),
        vintage: Vintage::FirstRelease,
        min_pairs: 3,
        threshold: dec("100"),
    };
    // Without the ledger the monitor cannot score a sample, and refuses rather than leave the pairs out.
    assert_usage(monitor.evaluate(&views), "evaluate_in");
    // With it, the mean excess is 17600/9 − 200/9 = 5800/3 over three pairs: breached.
    let s = monitor.evaluate_in(&dir.0, &views).unwrap();
    assert_eq!(breach(&s), (3, "1933.333333333333333333".to_string()));

    // Six registrations reference only two arrays. Opening a writer runs GC, too.
    w.gc().unwrap();
    let (reopened, recovery) = Writer::open(&dir.0, "w", cut, 3600).unwrap();
    assert_eq!(recovery.gc.removed, 0);
    assert_eq!(reopened.head(), w.head());
    assert_eq!(known_at(&dir.0, cut).unwrap(), views);
    let restored = dir.0.join("restored");
    let copy = journal::backup(&dir.0, &restored).unwrap();
    assert_eq!(
        (copy.entries, copy.payloads_verified, copy.payloads_expired),
        (12, 14, 0)
    );
    assert_eq!(known_at(&restored, cut).unwrap(), views);
    assert_eq!(monitor.evaluate_in(&restored, &views).unwrap(), s);
    let stale = store_sample(&w, &around(10_001)).unwrap_err();
    assert_eq!(stale.code(), Some(RefCode::Ref510));

    // Altering the stored sample is caught by every read that scores it (FWASTE-REF-530).
    let path = Cas::at(&dir.0).object_path(&Digest::parse(digest).unwrap());
    let altered = fwaste_wire::canonical::to_canonical_bytes(&around(10_001)).unwrap();
    std::fs::write(&path, altered).unwrap();
    let is_530 = |e: LedgerError| matches!(e, LedgerError::Refused(r) if r.code == RefCode::Ref530);
    assert!(is_530(read_sample(&dir.0, &model.record.dist).unwrap_err()));
    assert!(is_530(known_at(&dir.0, cut).unwrap_err()));
    assert!(is_530(monitor.evaluate_in(&dir.0, &views).unwrap_err()));
    let replay = journal::replay(&dir.0, true).unwrap();
    assert_eq!(replay.payload_failures.len(), 1);
    assert!(replay.payload_failures[0].contains(digest));
    assert_eq!(replay.check().unwrap_err().code, RefCode::Ref530);
    assert!(is_530(journal::replay_at(&dir.0, cut).unwrap_err()));
    assert_eq!(
        journal::replay_at(&restored, cut).unwrap(),
        journal::as_known_at(&restored, cut).unwrap()
    );
    assert!(is_530(
        journal::backup(&dir.0, &dir.0.join("bad-copy")).unwrap_err()
    ));
    // The already verified copy is independent of the damaged source.
    assert_eq!(monitor.evaluate_in(&restored, &views).unwrap(), s);
}

#[test]
fn samples_obey_retention_and_only_committed_draws_travel_with_a_receipt() {
    use fwaste_ledger::forecast_registry::{SAMPLE_KIND, sample_bytes};
    use fwaste_ledger::{EffectKind, Intent};
    let dir = Scratch(
        PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join("forecast-score")
            .join(format!("retention-{}", OccurrenceId::mint().hex())),
    );
    let ledger = dir.0.join("ledger");
    let now = TxTime::from_unix_seconds(T0);
    let (mut w, _) = Writer::open(&ledger, "w", now, 3600).unwrap();
    let draws = [dec("95"), dec("100"), dec("107.50")];
    let bytes = sample_bytes(&draws).unwrap();
    let addr = Cas::address(SAMPLE_KIND, &bytes).digest;
    let rec = feb(sample_distribution(&draws).unwrap(), ScoringRule::Crps);
    let occ = OccurrenceId::from_bytes([9; 16]);
    let payload = fwaste_wire::canonical::to_canonical_bytes(&rec).unwrap();
    let it = Intent {
        occurrence: occ,
        kind: EffectKind::ForecastRegistration,
        world: World::Sim,
        cell: fwaste_ledger::forecast_registry::CELL,
        payload: &payload,
        parents: &[],
        valid: rec.horizon().unwrap(),
        expected: None,
    };
    assert_usage(w.admit(&it, now), "store_sample");
    assert!(w.is_empty());
    assert_eq!(store_sample(&w, &draws).unwrap(), rec.dist);
    let reg = register(&mut w, occ, World::Sim, &rec, now).unwrap();
    let held = w.cas().put(SAMPLE_KIND, br#"["80","90"]"#).unwrap().digest;
    let stray = w.cas().put(SAMPLE_KIND, br#"["8","9"]"#).unwrap().digest;
    w.hold(&held, "dispute", true, now).unwrap();
    let backup = dir.0.join("backup");
    let export = dir.0.join("export");
    journal::backup(&ledger, &backup).unwrap();
    journal::export_committed(&ledger, &export).unwrap();
    for copy in [&backup, &export] {
        assert_eq!(read_sample(copy, &rec.dist).unwrap(), draws);
        assert!(!Cas::at(copy).contains(&stray));
    }
    assert!(Cas::at(&backup).contains(&held));
    assert!(!Cas::at(&export).contains(&held));
    assert_eq!(w.gc().unwrap().removed, 1);

    w.hold(&addr, "dispute", true, now).unwrap();
    assert!(matches!(
        w.expire(&addr, "custodian", "term ended", now),
        Err(LedgerError::Held { .. })
    ));
    w.hold(&addr, "dispute", false, now).unwrap();
    w.expire(&addr, "custodian", "term ended", now).unwrap();
    assert_eq!(
        store_sample(&w, &draws).unwrap_err().code(),
        Some(RefCode::Ref511)
    );
    assert!(!w.cas().contains(&addr));
    assert_eq!(register(&mut w, occ, World::Sim, &rec, now).unwrap(), reg);
    assert_eq!(
        register(
            &mut w,
            OccurrenceId::from_bytes([10; 16]),
            World::Sim,
            &rec,
            now
        )
        .unwrap_err()
        .code(),
        Some(RefCode::Ref511)
    );
    // Crash window: the retention log is durable but the expired bytes are still on disk.
    w.cas().put(SAMPLE_KIND, &bytes).unwrap();
    for name in ["without-expired", "receipt-without-expired"] {
        let dest = dir.0.join(name);
        let replay = if name == "without-expired" {
            journal::backup(&ledger, &dest)
        } else {
            journal::export_committed(&ledger, &dest)
        }
        .unwrap();
        assert_eq!((replay.payloads_verified, replay.payloads_expired), (1, 1));
        assert!(!Cas::at(&dest).contains(&addr));
        assert_eq!(
            read_sample(&dest, &rec.dist).unwrap_err().code(),
            Some(RefCode::Ref511)
        );
    }
    assert_eq!(w.gc().unwrap().removed_expired, 1);
    assert_eq!(w.len(), 1);

    // When the live parent cannot be read, GC must stop before reclaiming any object.
    let extra = w.cas().put(SAMPLE_KIND, br#"["3","4"]"#).unwrap();
    std::fs::write(w.cas().object_path(&reg.forecast.payload.0), b"{}").unwrap();
    assert_eq!(w.gc().unwrap_err().code(), Some(RefCode::Ref530));
    assert!(w.cas().contains(&extra.digest));
}

// --------------------------------------------------------------------------------------- infinite scores

#[test]
fn a_monitor_refuses_an_infinite_score_and_registration_refuses_its_cause() {
    let dir = Scratch(
        PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join("forecast-score")
            .join(format!("infinite-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir.0);
    let (mut w, _) = Writer::open(&dir.0, "w", TxTime::from_unix_seconds(T0), 3600).unwrap();
    let at = TxTime::from_unix_seconds(T0);
    let feb1 = Date::new(2027, 2, 1).unwrap();
    let sure_b = || categorical(&[("a", "0"), ("b", "1")]);

    // Under the log rule a zero is an infinite score if that category happens, so it never registers.
    let zero = record(
        feb1,
        "fcst-v1",
        "seasonal-naive",
        sure_b(),
        ScoringRule::Log,
    );
    assert_usage(
        register(
            &mut w,
            OccurrenceId::from_bytes([1; 16]),
            World::Sim,
            &zero,
            at,
        ),
        "positive probability",
    );
    assert_eq!(w.len(), 0);

    // Under the Brier score the same forecast registers: its worst score is a finite 2.
    let model = record(
        feb1,
        "fcst-v1",
        "seasonal-naive",
        sure_b(),
        ScoringRule::Brier,
    );
    let baseline = record(
        feb1,
        "seasonal-naive",
        "climatology",
        categorical(&[("a", "0.5"), ("b", "0.5")]),
        ScoringRule::Brier,
    );
    let mut keys = Vec::new();
    for (i, rec) in [model, baseline].iter().enumerate() {
        let occ = OccurrenceId::from_bytes([10 + i as u8; 16]);
        keys.push(
            register(&mut w, occ, World::Sim, rec, at)
                .unwrap()
                .forecast
                .to_string(),
        );
    }
    let published = T0 + 120 * DAY;
    for (i, k) in keys.iter().enumerate() {
        resolve(
            &mut w,
            OccurrenceId::from_bytes([20 + i as u8; 16]),
            World::Sim,
            &ResolutionRecord {
                forecast: k.clone(),
                vintage: Vintage::FirstRelease,
                outcome: category("a"),
                published,
                retrieved: published + 3600,
            },
            TxTime::from_unix_seconds(published + 7200),
        )
        .unwrap();
    }
    let views = known_at(&dir.0, TxTime::from_unix_seconds(published + DAY)).unwrap();
    let monitor = Monitor {
        model: "fcst-v1".into(),
        baseline: "seasonal-naive".into(),
        vintage: Vintage::FirstRelease,
        min_pairs: 1,
        threshold: dec("1"),
    };
    // Brier: the model scores (0 − 1)² + (1 − 0)² = 2, the baseline 1/4 + 1/4 = 1/2. Excess 3/2 over one pair.
    let s = monitor.evaluate(&views).unwrap();
    assert_eq!(breach(&s), (1, "1.500000000000000000".to_string()));

    // Read under the log rule, the model's score is infinite. The monitor refuses the pair rather than leave the
    // model's worst miss out of its mean.
    let mut as_log = views.clone();
    for v in &mut as_log {
        v.record.rule = ScoringRule::Log;
    }
    assert_usage(monitor.evaluate(&as_log), "infinite score");
}

/// These unit checks vary the view of a real, resolved pair. Separate CLI
/// tests register both orders of genuinely distinct competing forecasts.
#[test]
fn comparison_identity_includes_support_clock_and_numeric_truth() {
    use fwaste_ledger::forecast_score::comparison::Exclusion;

    let dir = Scratch(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(
        format!("pair-{}-{}",std::process::id(),std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()),
    ));
    let at = TxTime::from_unix_seconds(T0);
    let (mut writer, _) = Writer::open(&dir.0, "pair-test", at, 3600).unwrap();
    let mut rows = Vec::new();
    for (i, (name, baseline, upper)) in [
        ("model", "reference", "0.000000000000000001"),
        ("reference", "other", "0"),
    ]
    .into_iter()
    .enumerate()
    {
        let dist = Distribution::Quantiles {
            points: [("0.10", "0"), ("0.50", "0"), ("0.90", upper)]
                .into_iter()
                .map(|(q, x)| QuantilePoint {
                    level: dec(q),
                    value: dec(x),
                })
                .collect(),
        };
        let rec = record(
            Date::new(2027, 2, 1).unwrap(),
            name,
            baseline,
            dist,
            ScoringRule::Crps,
        );
        let key = register(
            &mut writer,
            OccurrenceId::from_bytes([1 + i as u8; 16]),
            World::Sim,
            &rec,
            at,
        )
        .unwrap()
        .forecast;
        rows.push(ResolutionRecord {
            forecast: key.to_string(),
            vintage: Vintage::FirstRelease,
            outcome: value(if i == 0 { "0" } else { "0.00" }),
            published: T0 + 60 * DAY,
            retrieved: T0 + 61 * DAY + i as i64,
        });
    }
    for (i, x) in rows.iter().enumerate() {
        resolve(
            &mut writer,
            OccurrenceId::from_bytes([3 + i as u8; 16]),
            World::Sim,
            x,
            TxTime::from_unix_seconds(T0 + 10),
        )
        .unwrap();
    }
    drop(writer);
    let monitor = Monitor {
        model: "model".into(),
        baseline: "reference".into(),
        threshold: dec("0"),
        min_pairs: 1,
        vintage: Vintage::FirstRelease,
    };
    let partial = known_at(&dir.0, TxTime::from_unix_seconds(T0 + 61 * DAY)).unwrap();
    assert_eq!(
        monitor.review_in(&dir.0, &partial).unwrap().first_breach,
        None
    );
    assert_eq!(partial[0].resolutions.len(), 1);
    assert!(partial[1].resolutions.is_empty());
    assert_eq!(
        monitor.evaluate(&partial).unwrap(),
        MonitorStatus::Insufficient { pairs: 0 }
    );
    let views = known_at(&dir.0, TxTime::from_unix_seconds(T0 + 62 * DAY)).unwrap();
    let (status, groups) = monitor.report_in(&dir.0, &views).unwrap();
    // 2/3 × 0.1 × 10^-18 > 0. Both displayed scores round to zero.
    assert_eq!(
        status,
        MonitorStatus::Breached {
            pairs: 1,
            mean_excess: dec("0.000000000000000000")
        }
    );
    assert_eq!(
        groups[0].mean_excess,
        Some(Ratio::new(1, 15_000_000_000_000_000_000).unwrap())
    );
    let mut reversed = views.clone();
    reversed.reverse();
    let history = monitor.review_in(&dir.0, &reversed).unwrap();
    assert_eq!(
        history.first_breach,
        Some((T0 + 61 * DAY + 1, status.clone()))
    );
    assert_eq!(
        monitor.report_in(&dir.0, &reversed).unwrap(),
        (status, groups)
    );

    let excluded = |v: &[fwaste_ledger::forecast_registry::ForecastView], reason: Exclusion| {
        let (s, g) = monitor.report_in(&dir.0, v).unwrap();
        assert_eq!(monitor.review_in(&dir.0, v).unwrap().first_breach, None);
        assert_eq!(s, MonitorStatus::Insufficient { pairs: 0 });
        assert_eq!(g[0].observations[0].excluded, Some(reason));
        assert_eq!(g[0].mean_excess, None);
    };
    for change in 0..10 {
        let mut pair = views.clone();
        let b = &mut pair[1];
        match change {
            0 => b.world = World::Replay,
            1 => b.record.estimand = "tonnage.kilograms".into(),
            2 => b.record.subject = "site:other".into(),
            3 => b.record.horizon_end = Date::new(2027, 3, 2).unwrap(),
            4 => b.record.cut = format!("sha256:{}", "9".repeat(64)),
            5 => b.record.purpose = Purpose::Backtest,
            6 => b.record.resolution_source = "other-source".into(),
            7 => {
                b.record.target_vintage = VintageRule::NamedVintage {
                    name: "revised".into(),
                }
            }
            8 => b.record.publication_by = Date::new(2027, 12, 30).unwrap(),
            _ => b.record.dist = quantiles(),
        }
        excluded(&pair, Exclusion::MissingCompatibleBaseline);
    }
    let mut pair = views.clone();
    pair[1].resolutions[0].record.published += 1;
    excluded(&pair, Exclusion::DifferentPublication);
    pair[1].resolutions[0].record.vintage = Vintage::Final;
    excluded(&pair, Exclusion::MissingBaselineResolution);
    let mut pair = views.clone();
    pair[0].resolutions[0].record.outcome = Outcome::Unresolved {
        reason: "censored".into(),
    };
    excluded(&pair, Exclusion::CensoredModel);
    let mut pair = views.clone();
    let original = pair[1].resolutions[0].clone();
    pair[1].resolutions.push(original);
    excluded(&pair, Exclusion::DuplicateBaselineResolution);

    let interval = |levels: &[&str]| Distribution::Quantiles {
        points: levels
            .iter()
            .map(|x| QuantilePoint {
                level: dec(x),
                value: dec("0"),
            })
            .collect(),
    };
    let mut pair = views.clone();
    for (i, v) in pair.iter_mut().enumerate() {
        v.record.rule = ScoringRule::IntervalScore {
            alpha: dec(if i == 0 { "0.20" } else { "0.2" }),
        };
        v.record.dist = interval(&["0.1", "0.9"]);
    }
    assert!(matches!(
        monitor.evaluate(&pair).unwrap(),
        MonitorStatus::Within { pairs: 1, .. }
    ));
    pair[0].record.rule = ScoringRule::IntervalScore { alpha: dec("0.1") };
    // Changing alpha alone leaves an invalid interval. Both missing tails
    // must be refused before there can be a meaningful comparison.
    assert_usage(monitor.report_in(&dir.0, &pair), "level 1/20");
    pair[0].record.dist = interval(&["0.05", "0.1", "0.9"]);
    assert_usage(monitor.report_in(&dir.0, &pair), "level 19/20");
    // Hold the support fixed and score each forecast. The only difference
    // in their comparison bases is now the interval's coverage.
    for v in &mut pair {
        v.record.dist = interval(&["0.05", "0.1", "0.9", "0.95"]);
        let (amount, exact) = finite(score(&v.record, &value("0")).unwrap());
        assert_eq!(amount.mantissa(), 0);
        assert!(exact);
    }
    excluded(&pair, Exclusion::MissingCompatibleBaseline);

    let mut mixed = views.clone();
    let mut other = views.clone();
    for v in &mut other {
        v.record.estimand = "price.per-ton".into();
    }
    mixed.extend(other);
    let (status, rows) = monitor.report_in(&dir.0, &mixed).unwrap();
    assert_eq!(status, MonitorStatus::Incomparable);
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|g| g.pairs == 1));
    // Both bases first score in the same second. A loop over individual
    // events would invent a short-lived breach in only one of them.
    let inspect = |rows: &[_]| monitor.review_in(&dir.0, rows).unwrap().first_breach;
    assert_eq!(inspect(&mixed), None);
    let first = T0 + 61 * DAY + 1;
    // Compare the event sweep to re-reading every distinct cut. Include
    // delayed publication, duplicate releases/registrations (tied or
    // staggered), and an incomparable basis arriving and leaving.
    for arrival in [first, first + 1] {
        for departure in [first, first + 1, first + 2] {
            for event in 0..4 {
                let mut trial = mixed.clone();
                trial[3].resolutions[0].record.retrieved = arrival;
                if event < 2 {
                    let mut extra = trial[2 + event].resolutions[0].clone();
                    extra.record.retrieved = departure;
                    trial[2 + event].resolutions.insert(0, extra);
                } else {
                    let mut extra = trial[event].clone();
                    extra.witness.tx_time = departure;
                    extra.resolutions.clear();
                    trial.insert(0, extra);
                }
                let mut expected = None;
                for at in first - 1..=first + 3 {
                    let mut visible = trial.clone();
                    visible.retain(|v| v.witness.tx_time <= at);
                    for row in &mut visible {
                        row.resolutions.retain(|s| {
                            s.tx_time <= at && s.record.published <= at && s.record.retrieved <= at
                        });
                    }
                    let point = monitor.evaluate(&visible).unwrap();
                    if expected.is_none() && matches!(point, MonitorStatus::Breached { .. }) {
                        expected = Some((at, point));
                    }
                    assert_eq!(
                        inspect(&visible),
                        expected,
                        "arrival={arrival} departure={departure} event={event} at={at}"
                    );
                }
            }
        }
    }
}
