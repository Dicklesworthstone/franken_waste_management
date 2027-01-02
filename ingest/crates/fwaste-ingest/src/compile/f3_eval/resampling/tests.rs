use super::super::{
    F3Market, KillTriggerPolicy, QuantityInterval, evaluate, evaluate_f3_gate_twin_01,
    replay_f3_pairs,
};
use super::*;
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::exact::Decimal;
use sha2::{Digest, Sha256};

const POLICY: KillTriggerPolicy = KillTriggerPolicy::AnyGateFailureTriggersKill;

// SHA-256 of the 200 consecutive triples of bytes, computed by the Python
// position loop in test_resampling.py, before dividing or rounding.
type Case = (&'static str, &'static str, (i128, i128), (i128, i128));
const CASES: [Case; 5] = [
    (
        "order",
        "8caa2809ed8c87491431b09d97d2b655817c1968352fcfbb9faddb55f72f4c1a",
        (55, 58),
        (3, 58),
    ),
    (
        "ties",
        "236f31b71d4626f9e18de27496a9372e6baf742b6053df00648bb2d4980941f2",
        (19, 33),
        (2, 9),
    ),
    (
        "missing",
        "714de87e93c6e0810426aca9e8c602966388bc83e0efe506860df162423b738f",
        (59, 62),
        (4, 181),
    ),
    (
        "equal",
        "f54cf7aa51b667a1312a57d311fe478ad77d735752f30c474b363eb9d6ef1b64",
        (99, 139),
        (36, 179),
    ),
    (
        "empty",
        "ae6b963f599bb510a9275c3a9a4b281dfceb85b5562bff4863cbeca9f1f875e7",
        (0, 1),
        (0, 1),
    ),
];

fn roster(family: &str) -> Vec<F3Market> {
    let mut rows: Vec<F3Market> = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tests/e2e/bd-227/markets.json"
    )))
    .unwrap();
    for (i, row) in rows.iter_mut().enumerate() {
        match family {
            "ties" => {
                let lo = if i < 10 { 4 } else { 34 };
                row.twin_life = Some(
                    QuantityInterval::new(
                        Decimal::new(lo, 0).unwrap(),
                        Decimal::new(lo + 2, 0).unwrap(),
                        "yr",
                        "regional_life",
                    )
                    .unwrap(),
                );
                if (5..15).contains(&i) {
                    row.holdout_scarcity_rank = if i < 10 { i as u32 + 6 } else { i as u32 - 4 };
                }
            }
            "missing" if (1..=5).contains(&i) => row.twin_life = None,
            "equal" if (3..=11).contains(&i) => row.holdout_scarcity_rank = 1,
            "empty" => row.twin_life = None,
            "order" | "missing" | "equal" => {}
            _ => panic!("unknown case: {family}"),
        }
    }
    rows
}

#[test]
fn compare_every_replicate_and_report_on_290_rosters() {
    let mut checked = 0;
    for (family, pin, (a, b), (w, d)) in CASES {
        let mut rows = roster(family);
        let original =
            to_canonical_bytes(&evaluate_f3_gate_twin_01(&rows, POLICY).unwrap()).unwrap();
        let mut verify = |rows: &[F3Market]| {
            let (report, draws) = replay_f3_pairs(rows, POLICY).unwrap();
            let cached = evaluate(rows, POLICY, Method::Cached).unwrap();
            assert_eq!(to_canonical_bytes(&report).unwrap(), original, "{family}");
            assert_eq!(to_canonical_bytes(&cached).unwrap(), original, "{family}");
            assert_eq!(draws.len(), DRAWS);
            let digest = Sha256::digest(draws.as_flattened());
            assert_eq!(format!("{digest:x}"), pin, "{family}");
            let mut lower = Vec::new();
            let mut upper = Vec::new();
            for [den, det, wrong] in draws {
                assert!(wrong <= det && det <= den && den <= 190);
                lower.push(ratio(det - wrong, det).unwrap());
                upper.push(ratio(wrong, den).unwrap());
                checked += 1;
            }
            lower.sort();
            upper.sort();
            assert_eq!(lower[9], Ratio::new(a, b).unwrap());
            assert_eq!(upper[190], Ratio::new(w, d).unwrap());
        };
        for _ in 0..N {
            verify(&rows);
            rows.rotate_right(1);
        }
        if family == "order" {
            for i in 0..N {
                for j in i + 1..N {
                    rows.swap(i, j);
                    verify(&rows);
                    rows.swap(i, j);
                }
            }
        }
    }
    assert_eq!(checked, 58_000);
}

#[test]
fn identical_ids_and_abstentions_have_separate_denominators() {
    let correct = |_, _| None;
    for sample in [[9; N], std::array::from_fn(|i| i % 2)] {
        let distinct = if sample[0] == 9 { 0 } else { 100 };
        assert_eq!(direct(&sample, &correct), [distinct, 0, 0]);
        assert_eq!(Pairs::new(correct).count(&sample), [distinct, 0, 0]);
        assert_eq!(
            Pairs::new(|_, _| Some(false)).count(&sample),
            [distinct, distinct, distinct]
        );
    }
    assert_eq!(ratio(0, 0).unwrap(), Ratio::ZERO);
}

#[test]
fn reject_a_distinct_draw_or_a_late_check_and_allow_recovery() {
    let draw = std::array::from_fn(|i| i);
    let expected = direct(&draw, &|_, _| Some(true));
    let original = Pairs::new(|_, _| Some(true));
    let mut changed = Pairs::new(|_, _| Some(true));
    changed.0[2][7] = Some(false);
    for (pairs, elapsed, cause) in [
        (&changed, Duration::ZERO, "different counts"),
        (&original, Duration::from_millis(250), "budget exhausted"),
    ] {
        let err = compare(13, &draw, expected, pairs.count(&draw), elapsed).unwrap_err();
        let refusal = err.refusal().unwrap();
        assert_eq!(refusal.code, 531);
        assert!(refusal.cause.contains("draw 13") && refusal.cause.contains(cause));
        assert!(refusal.cause.contains(&format!("{draw:?}")));
        assert!(refusal.next().check().is_ok());
    }
    assert_eq!(
        compare(
            13,
            &draw,
            expected,
            original.count(&draw),
            Duration::from_millis(249)
        )
        .unwrap(),
        expected
    );
}

proptest::proptest! {
    #[test]
    fn every_copy_pair_is_counted_once(
        sample in proptest::array::uniform::<_, N>(0usize..N),
        rank in proptest::array::uniform::<_, N>(0u8..5),
        visible in proptest::array::uniform::<_, N>(proptest::bool::ANY),
    ) {
        let compare = |i:usize,j:usize| {
            (visible[i] && visible[j] && rank[i]!=rank[j]).then_some((rank[i]<rank[j])==(i<j))
        };
        proptest::prop_assert_eq!(Pairs::new(compare).count(&sample), direct(&sample,&compare));
    }
}

#[cfg(all(target_os = "linux", not(debug_assertions)))]
mod benchmark;
