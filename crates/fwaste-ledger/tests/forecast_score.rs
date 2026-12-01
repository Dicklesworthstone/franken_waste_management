//! BD-016's scores and monitors (ADR-FCST-01 and 03): hand-computed scores for every rule, the Brier score's
//! propriety over generated forecasts, the log score's monotonicity, and a monitor over forecasts registered and
//! resolved in a real ledger.

use fwaste_core::claim::{Estimation, KnowledgeStatus};
use fwaste_core::time::{Date, TxTime};
use fwaste_ledger::forecast_registry::{
    CategoryProbability, Distribution, ForecastRecord, Outcome, Purpose, QuantilePoint,
    ResolutionRecord, ScoringRule, Vintage, VintageRule, known_at, register, resolve,
};
use fwaste_ledger::forecast_score::{Monitor, MonitorStatus, Score, score};
use fwaste_ledger::{LedgerError, OccurrenceId, StateRoot, Writer};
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

/// The score as a string and its exactness flag.
fn written(s: Option<Score>) -> (String, bool) {
    match s {
        Some(Score::Value { score, exact }) => (score.to_string(), exact),
        other => panic!("expected a value, got {other:?}"),
    }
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
            let Some(Score::Value { score, exact }) = score(&f, &category(c)).unwrap() else {
                panic!("Brier scores are finite");
            };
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
            let Some(Score::Value { score, .. }) = score(&f, &category("a")).unwrap() else { panic!() };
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
    let MonitorStatus::Breached { pairs, mean_excess } = &s else {
        panic!("expected a breach, got {s:?}");
    };
    assert_eq!(
        (*pairs, mean_excess.to_string()),
        (3, "1933.333333333333333333".to_string())
    );
    let demoted = s.demote(&KnowledgeStatus::observed(Estimation::Known));
    assert_eq!(demoted.estimation, Estimation::Estimated);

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
