//! BD-012 / GATE-CORE-01: `fwaste-core` end to end through its library entry points (no verb exists before BD-014).
//!
//! - `units::` is the gate's own selection (`cargo test -p fwaste-core units::`): the KA-WST-01/02/03/66 known
//!   answers, computed in exact rational arithmetic from the unrounded inputs and compared at the precision each
//!   row prints; 10⁶ random tickets at the admitted quanta round-tripping with zero residual; finer literals carried
//!   with a typed residual or refused; exact values crossing the wire as decimal strings.
//! - `refusals::` triggers each code this bead implements through the real API and checks the `FMT-ENV-1` envelope:
//!   exit 3, the code, and a next action that passes the wire check. REF-173 is a context refusal: its test shows it
//!   crosses the wire unchanged. REF-405 (attributes merged with commodity value) has no type in `fwaste-core` to
//!   arise from; it is raised where RNG value is modelled, not here.
//! - `invariants::` checks INV-CORE-1..5 and INV-P13 over generated inputs with shrinking (proptest, fixed seed).
//!   Each oracle is also shown a planted violation, which it must reject.
//!
//! Each test prints one ADR-VER-04 line when its assertions pass; `tests/e2e/gate-core-01/bd-012.sh` collects them.

use fwaste_core::ids::{ClaimId, CurveId};
use fwaste_core::money::{
    AcctBasis, Ccy, DiscountCurve, Money, MoneySeries, ObjectiveConvention, PriceBasis, PriceLevel,
    ValueBoundary,
};
use fwaste_core::ratio::{Ratio, Rounding};
use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_core::time::{
    AnnualRate, Clock, Date, Revision, TimeInterval, TxTime, WasteTime, YearBasis, YearHours,
    as_known_at, period_offset_months,
};
use fwaste_core::units::{
    AufKind, CoverInclusion, CustodyMass, DensityClaim, Energy, MassBasis, MassMeasurement,
    MassUnit, Moisture, MoistureBasis, ScaleClass, SourceQuantity, TareSource, UG_PER_KG,
    UG_PER_LB, UG_PER_ST, UG_PER_T, Volume, VolumeState, VolumeUnit, cm3_per_cy, cm3_per_ft3,
    sum_masses,
};
use fwaste_core::{CoreError, CoreResult};
use fwaste_wire::canonical::{from_canonical_json, to_canonical_bytes};
use fwaste_wire::envelope::{Envelope, NextActionKind};
use fwaste_wire::exact::{Decimal, Exact};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::time::Instant;

const AS_OF: &str = "2027-01-01T00:00:00Z";

fn step(test: &str, started: Instant, artifact: &[u8], refusal_codes: &[&str]) {
    let line = json!({
        "log": "ADR-VER-04",
        "gate": "GATE-CORE-01",
        "bead": "BD-012",
        "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
        "step": test,
        "command": format!("cargo test -p fwaste-core --test gate_core_01 {test}"),
        "exit_code": 0,
        "envelope_digest": format!("sha256:{:x}", Sha256::digest(artifact)),
        "duration_ms": started.elapsed().as_millis() as u64,
        "refusal_codes": refusal_codes,
        "next_actions": [],
    });
    println!("{line}");
}

fn r(n: i128, d: i128) -> Ratio {
    Ratio::new(n, d).unwrap()
}

fn dec(s: &str) -> Decimal {
    Decimal::parse(s).unwrap()
}

/// The display value at `scale` decimals, half away from zero (how the plan's rows print).
fn shown(x: Ratio, scale: u8) -> String {
    x.to_decimal(scale, Rounding::HalfAwayFromZero)
        .unwrap()
        .to_string()
}

fn refused<T: std::fmt::Debug>(res: CoreResult<T>) -> Refusal {
    match res {
        Err(CoreError::Refused(r)) => r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn date(s: &str) -> Date {
    Date::parse(s).unwrap()
}

fn usd(micros: i128, price: Option<PriceBasis>, acct: Option<AcctBasis>) -> Money {
    Money {
        micros,
        ccy: Ccy::new("USD").unwrap(),
        level: PriceLevel::Nominal,
        price_basis: price,
        acct_basis: acct,
    }
}

fn density(state: VolumeState, auf: Option<AufKind>) -> DensityClaim {
    DensityClaim::new(
        ClaimId::new("density.in-place.1").unwrap(),
        Some(state),
        "site:lf-a",
        r(500, 1),
        r(800, 1),
        auf,
    )
    .unwrap()
}

/// SplitMix64: a small, fixed-seed generator, so the 10⁶-ticket run is reproducible from its logged seed.
struct SplitMix64(u64);

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

mod units {
    use super::*;

    /// KA-WST-01 (E501) and its rev-2 notation fix.
    #[test]
    fn ka_wst_01_exact_identities() {
        let t0 = Instant::now();
        assert_eq!(
            (UG_PER_LB, UG_PER_ST, UG_PER_T),
            (453_592_370, 907_184_740_000, 1_000_000_000_000)
        );
        assert_eq!(UG_PER_ST, 2_000 * UG_PER_LB);
        // 1 st = 0.90718474 t exactly; 1 t = 1/0.90718474 st, printed 1.10231131.
        let st_in_t = r(UG_PER_ST, UG_PER_T);
        assert_eq!(st_in_t, Ratio::from_decimal(dec("0.90718474")).unwrap());
        let t_in_st = r(UG_PER_T, UG_PER_ST);
        assert_eq!(shown(t_in_st, 8), "1.10231131");
        // Rev-1 negative fixture: "st/t = 0.90718474" read as a count of short tons per tonne is wrong.
        assert_ne!(t_in_st, st_in_t);
        // 1 yd³ = 0.764554857984 m³ exactly.
        assert_eq!(VolumeUnit::Cy.cm3_per_unit(), cm3_per_cy());
        let cy_m3 = cm3_per_cy().checked_div(r(1_000_000, 1)).unwrap();
        assert_eq!(cy_m3, Ratio::from_decimal(dec("0.764554857984")).unwrap());
        // 1,200 lb/cy = 0.60 st/cy = 711.93 kg/m³ (711.9317); VA's 1,000 lb/cy = 0.50 st/cy = 593.28 kg/m³.
        let per_cy = |lb: i128| r(lb * UG_PER_LB, UG_PER_ST);
        let kg_m3 = |lb: i128| r(lb * UG_PER_LB, UG_PER_KG).checked_div(cy_m3).unwrap();
        assert_eq!(per_cy(1_200), r(3, 5));
        assert_eq!(
            (shown(kg_m3(1_200), 2), shown(kg_m3(1_200), 4)),
            ("711.93".into(), "711.9317".into())
        );
        assert_eq!(per_cy(1_000), r(1, 2));
        assert_eq!(shown(kg_m3(1_000), 2), "593.28");
        step(
            "units::ka_wst_01_exact_identities",
            t0,
            shown(kg_m3(1_200), 4).as_bytes(),
            &[],
        );
    }

    /// KA-WST-02 (W3): volumetric yields and a decay constant on two year lengths; no year basis → REF-120.
    #[test]
    fn ka_wst_02_yields_and_year_basis() {
        let t0 = Instant::now();
        // 100 m³/Mg = 3,203.69 ft³/st: 100 m³ per 10¹² µg, times µg per st, in ft³.
        let m3_per_st = r(100 * UG_PER_ST, UG_PER_T);
        let ft3_per_st = m3_per_st
            .checked_mul(r(1_000_000, 1))
            .unwrap()
            .checked_div(cm3_per_ft3())
            .unwrap();
        assert_eq!(shown(ft3_per_st, 2), "3203.69");
        // 170 m³/Mg = 0.170 m³/kg.
        assert_eq!(r(170, 1_000), Ratio::from_decimal(dec("0.170")).unwrap());
        let k = AnnualRate {
            per_year: r(5, 100),
            year_basis: Some(YearBasis::Calendar),
        };
        let h8766 = k.per_hour(YearHours::H8766).unwrap();
        let h8760 = k.per_hour(YearHours::H8760).unwrap();
        assert_eq!(shown(h8766, 12), "0.000005703856");
        assert_eq!(shown(h8760, 12), "0.000005707763");
        let delta_pct = h8760
            .checked_div(h8766)
            .unwrap()
            .checked_sub(Ratio::ONE)
            .unwrap()
            .checked_mul(r(100, 1))
            .unwrap();
        assert_eq!(shown(delta_pct, 4), "0.0685");
        let bare = AnnualRate {
            per_year: r(5, 100),
            year_basis: None,
        };
        assert_eq!(
            refused(bare.per_hour(YearHours::H8766)).code,
            RefCode::Ref120
        );
        step(
            "units::ka_wst_02_yields_and_year_basis",
            t0,
            shown(ft3_per_st, 2).as_bytes(),
            &["FWASTE-REF-120"],
        );
    }

    /// KA-WST-03 (B1): w_dry 0.25 → w_wet 0.20; w_wet 0.25 → w_dry 0.3333.
    #[test]
    fn ka_wst_03_moisture_basis() {
        let t0 = Instant::now();
        let dry = Moisture::new(r(1, 4), MoistureBasis::Dry).unwrap();
        assert_eq!(
            dry.to_basis(MoistureBasis::Wet).unwrap().fraction(),
            r(1, 5)
        );
        let wet = Moisture::new(r(1, 4), MoistureBasis::Wet).unwrap();
        let back = wet.to_basis(MoistureBasis::Dry).unwrap();
        assert_eq!(back.fraction(), r(1, 3));
        assert_eq!(shown(back.fraction(), 4), "0.3333");
        // The conversions are inverse: no drift.
        assert_eq!(back.to_basis(MoistureBasis::Wet).unwrap(), wet);
        step("units::ka_wst_03_moisture_basis", t0, b"1/5 1/3", &[]);
    }

    /// KA-WST-66 (B4): 1 t → 1.10231131 st; 10.6 Mt → 11.6845 M st.
    #[test]
    fn ka_wst_66_tonnes_to_short_tons() {
        let t0 = Instant::now();
        let one_t = SourceQuantity::parse("1", "t").unwrap().custody().unwrap();
        assert_eq!(shown(one_t.in_unit(MassUnit::St).unwrap(), 8), "1.10231131");
        let mt = SourceQuantity::parse("10600000", "t")
            .unwrap()
            .custody()
            .unwrap();
        assert_eq!(mt.ug(), 10_600_000 * UG_PER_T);
        let m_st = mt
            .in_unit(MassUnit::St)
            .unwrap()
            .checked_div(r(1_000_000, 1))
            .unwrap();
        assert_eq!(shown(m_st, 4), "11.6845");
        step(
            "units::ka_wst_66_tonnes_to_short_tons",
            t0,
            shown(m_st, 4).as_bytes(),
            &[],
        );
    }

    /// GATE-CORE-01: 10⁶ random tickets at the admitted quanta of lb, kg, st and t round-trip with zero residual,
    /// one by one and in aggregate.
    #[test]
    fn million_tickets_round_trip_with_zero_residual() {
        let t0 = Instant::now();
        const SEED: u64 = 0x00BD_0012_6A7E_C001;
        let mut rng = SplitMix64(SEED);
        let mut total = CustodyMass::ZERO;
        let mut quanta_per_unit = [0i128; 4];
        for _ in 0..1_000_000 {
            let x = rng.next();
            let ui = (x % 4) as usize;
            let unit = MassUnit::ALL[ui];
            let count = i128::from((x >> 2) % 100_000_000);
            let literal = Decimal::new(count, unit.quantum().scale()).unwrap();
            let ticket = SourceQuantity::new(literal, unit);
            let m = ticket.custody().unwrap();
            assert_eq!(
                m.to_admitted_literal(unit).unwrap(),
                literal,
                "{literal} {unit:?}"
            );
            let q = ticket.quantize(Rounding::HalfEven).unwrap();
            assert_eq!(q.mass, m);
            assert!(q.residual.residual_ug.is_zero());
            total = total.checked_add(m).unwrap();
            quanta_per_unit[ui] += count;
        }
        let expected: i128 = MassUnit::ALL
            .iter()
            .zip(quanta_per_unit)
            .map(|(u, n)| n * u.quantum_ug())
            .sum();
        assert_eq!(total.ug(), expected, "aggregate residual must be zero");
        let summary = format!("seed={SEED:#x} n=1000000 total_ug={}", total.ug());
        step(
            "units::million_tickets_round_trip_with_zero_residual",
            t0,
            summary.as_bytes(),
            &[],
        );
    }

    /// Review A01: 0.01 lb is 4,535,923.7 µg. It is refused as custody mass, or quantized with its residual kept.
    #[test]
    fn finer_literals_carry_a_residual_or_are_refused() {
        let t0 = Instant::now();
        let fine = SourceQuantity::parse("0.01", "lb").unwrap();
        assert_eq!(fine.exact_ug().unwrap(), r(45_359_237, 10));
        let refusal = refused(fine.custody());
        assert_eq!(refusal.code, RefCode::Ref126);
        let q = fine.quantize(Rounding::HalfEven).unwrap();
        assert_eq!(q.mass.ug(), 4_535_924);
        assert_eq!(q.residual.residual_ug, r(-3, 10));
        assert_eq!(q.residual.source, fine);
        assert_eq!(q.residual.rounding, Rounding::HalfEven);
        // Exact in µg but finer than the 1 kg quantum: still outside the domain; quantizing keeps a zero residual.
        let half_kg = SourceQuantity::parse("0.5", "kg").unwrap();
        assert_eq!(refused(half_kg.custody()).code, RefCode::Ref126);
        assert!(
            half_kg
                .quantize(Rounding::HalfEven)
                .unwrap()
                .residual
                .residual_ug
                .is_zero()
        );
        // A mass that is not a whole number of a unit's quanta does not print as an admitted literal in it.
        let m = SourceQuantity::parse("1", "kg").unwrap().custody().unwrap();
        assert_eq!(
            refused(m.to_admitted_literal(MassUnit::Lb)).code,
            RefCode::Ref126
        );
        step(
            "units::finer_literals_carry_a_residual_or_are_refused",
            t0,
            b"-3/10",
            &["FWASTE-REF-126"],
        );
    }

    /// ADR-CORE-11: exact values cross the wire as canonical decimal strings, beyond 2^53, byte-identically.
    #[test]
    fn exact_values_cross_the_wire_as_decimal_strings() {
        let t0 = Instant::now();
        let mass = SourceQuantity::parse("10600000", "t")
            .unwrap()
            .custody()
            .unwrap();
        let e = mass.to_exact(MassBasis::AsReceived).unwrap();
        let bytes = to_canonical_bytes(&e).unwrap();
        assert_eq!(
            String::from_utf8(bytes.clone()).unwrap(),
            r#"{"amount":"10600000000000000000","basis":"as_received","quantum":"1","unit":"ug"}"#
        );
        let back: Exact = from_canonical_json(&bytes).unwrap();
        assert_eq!(
            CustodyMass::from_exact(&back).unwrap(),
            (mass, MassBasis::AsReceived)
        );
        assert_eq!(to_canonical_bytes(&back).unwrap(), bytes);
        let fee = usd(
            55_470_000,
            Some(PriceBasis::PostedSchedule),
            Some(AcctBasis::UsGaap),
        );
        let fee_bytes = to_canonical_bytes(&fee.to_exact().unwrap()).unwrap();
        assert_eq!(
            String::from_utf8(fee_bytes.clone()).unwrap(),
            r#"{"amount":"55.470000","basis":"posted_schedule","quantum":"0.000001","unit":"USD"}"#
        );
        // A residual is a rational, carried as decimal strings too.
        let res = SourceQuantity::parse("0.01", "lb")
            .unwrap()
            .quantize(Rounding::HalfEven)
            .unwrap()
            .residual;
        assert_eq!(
            to_canonical_bytes(&res.residual_ug).unwrap(),
            br#"{"den":"10","num":"-3"}"#
        );
        step(
            "units::exact_values_cross_the_wire_as_decimal_strings",
            t0,
            &bytes,
            &[],
        );
    }
}

mod refusals {
    use super::*;

    /// The refusal crosses the wire in a checked `FMT-ENV-1` envelope, unchanged, with a runnable next action.
    fn check_envelope(test: &str, t0: Instant, refusal: &Refusal, code: RefCode, verb: &str) {
        assert_eq!(refusal.code, code, "{refusal}");
        let env = refusal.envelope(verb, AS_OF);
        env.check().unwrap();
        let bytes = env.to_canonical_bytes().unwrap();
        let back: Envelope = Envelope::decode(&bytes).unwrap();
        assert!(!back.ok);
        assert_eq!(back.exit.code(), 3);
        assert_eq!(back.refusals, vec![refusal.to_wire()]);
        assert_eq!(back.refusals[0].code, code.code());
        let next = &back.next_actions[0];
        next.check().unwrap();
        assert_eq!(next, &refusal.next());
        if next.kind == NextActionKind::Cmd {
            assert_eq!(next.argv[0], "fwaste");
        }
        step(test, t0, &bytes, &[code.code()]);
    }

    #[test]
    fn ref_100_bare_ton_or_missing_energy_basis() {
        let t0 = Instant::now();
        assert_eq!(
            refused(Energy::from_source("12.5", None)).code,
            RefCode::Ref100
        );
        let hhv = Energy::from_source("1", Some("HHV")).unwrap();
        let lhv = Energy::from_source("1", Some("lhv")).unwrap();
        assert_eq!(refused(hhv.checked_add(lhv)).code, RefCode::Ref100);
        for unit in ["kt", " KT ", "kT"] {
            let ambiguous = refused(SourceQuantity::parse("500", unit));
            assert_eq!(ambiguous.code, RefCode::Ref100);
            assert!(ambiguous.cause.contains("500000 st or 500000 t"));
            assert!(ambiguous.next().why.contains("1000"));
        }
        assert!(matches!(MassUnit::parse("kty"), Err(CoreError::Invalid(_))));
        let r = refused(SourceQuantity::parse("12", "tons"));
        check_envelope(
            "refusals::ref_100_bare_ton_or_missing_energy_basis",
            t0,
            &r,
            RefCode::Ref100,
            "units.convert",
        );
    }

    #[test]
    fn ref_101_volume_without_state_or_across_states() {
        let t0 = Instant::now();
        assert_eq!(
            refused(Volume::from_source("10", "cy", None, Rounding::HalfEven)).code,
            RefCode::Ref101
        );
        let loose = Volume::from_cm3(1_000, VolumeState::Loose);
        let baled = Volume::from_cm3(1_000, VolumeState::Baled);
        let r = refused(loose.checked_add(baled));
        check_envelope(
            "refusals::ref_101_volume_without_state_or_across_states",
            t0,
            &r,
            RefCode::Ref101,
            "units.convert",
        );
    }

    #[test]
    fn ref_103_moisture_or_mass_basis_swap() {
        let t0 = Instant::now();
        let wet = Moisture::new(r(1, 4), MoistureBasis::Wet).unwrap();
        assert_eq!(
            refused(wet.require(MoistureBasis::Dry)).code,
            RefCode::Ref103
        );
        let m = |basis| MassMeasurement {
            mass: CustodyMass::from_ug(1_000),
            basis,
            scale: ScaleClass::CertifiedStatic,
            tare: TareSource::Weighed,
            instrument: None,
        };
        let r = refused(sum_masses(&[m(MassBasis::AsReceived), m(MassBasis::Dry)]));
        check_envelope(
            "refusals::ref_103_moisture_or_mass_basis_swap",
            t0,
            &r,
            RefCode::Ref103,
            "units.convert",
        );
    }

    #[test]
    fn ref_120_rate_without_year_basis() {
        let t0 = Instant::now();
        let rate = AnnualRate {
            per_year: r(5, 100),
            year_basis: None,
        };
        let r = refused(rate.per_hour(YearHours::H8760));
        assert_eq!(
            refused(period_offset_months(
                Some(YearBasis::Reporting),
                Some(YearBasis::Calendar),
                None
            ))
            .code,
            RefCode::Ref120
        );
        check_envelope(
            "refusals::ref_120_rate_without_year_basis",
            t0,
            &r,
            RefCode::Ref120,
            "units.convert",
        );
    }

    #[test]
    fn ref_123_discounted_again_or_mixed_valuation_dates() {
        let t0 = Instant::now();
        let curve = CurveId::new("ust.nominal").unwrap();
        let nominal = DiscountCurve {
            id: curve.clone(),
            level: PriceLevel::Nominal,
        };
        let cash = usd(
            1_000_000_000,
            Some(PriceBasis::Contracted),
            Some(AcctBasis::UsGaap),
        );
        let pv = cash
            .discount(date("2027-03-31"), &nominal, r(9, 10), Rounding::HalfEven)
            .unwrap();
        assert_eq!(pv.amount.micros, 900_000_000);
        let other = cash
            .discount(date("2027-06-30"), &nominal, r(9, 10), Rounding::HalfEven)
            .unwrap();
        assert_eq!(refused(pv.checked_add(&other)).code, RefCode::Ref123);
        let conv = ObjectiveConvention {
            ccy: Ccy::new("USD").unwrap(),
            level: PriceLevel::Nominal,
            price_date: date("2027-01-01"),
            valued_at: date("2027-03-31"),
            boundary: ValueBoundary::Enterprise,
            curve: curve.clone(),
        };
        conv.admit(&pv).unwrap();
        assert_eq!(refused(conv.admit(&other)).code, RefCode::Ref123);
        let r = refused(pv.discount(date("2027-01-01"), curve, r(9, 10)));
        check_envelope(
            "refusals::ref_123_discounted_again_or_mixed_valuation_dates",
            t0,
            &r,
            RefCode::Ref123,
            "decide.card",
        );
    }

    #[test]
    fn ref_121_nominal_flow_on_a_real_curve() {
        let t0 = Instant::now();
        let real = DiscountCurve {
            id: CurveId::new("ust.real.2027").unwrap(),
            level: PriceLevel::Real { base_year: 2027 },
        };
        let nominal_cash = usd(1_000_000_000, Some(PriceBasis::Contracted), None);
        let r = refused(nominal_cash.discount(
            date("2027-03-31"),
            &real,
            Ratio::new(9, 10).unwrap(),
            Rounding::HalfEven,
        ));
        // The reverse is refused too, and the matching pair is admitted.
        let real_cash = Money {
            level: PriceLevel::Real { base_year: 2027 },
            ..nominal_cash
        };
        let nominal = DiscountCurve {
            id: CurveId::new("ust.nominal").unwrap(),
            level: PriceLevel::Nominal,
        };
        let reverse = real_cash.discount(
            date("2027-03-31"),
            &nominal,
            Ratio::new(9, 10).unwrap(),
            Rounding::HalfEven,
        );
        assert_eq!(refused(reverse).code, RefCode::Ref121);
        real_cash
            .discount(
                date("2027-03-31"),
                &real,
                Ratio::new(9, 10).unwrap(),
                Rounding::HalfEven,
            )
            .unwrap();
        // A real flow in another base year's prices is still a real flow: not REF-121.
        Money {
            level: PriceLevel::Real { base_year: 2020 },
            ..nominal_cash
        }
        .discount(
            date("2027-03-31"),
            &real,
            Ratio::new(9, 10).unwrap(),
            Rounding::HalfEven,
        )
        .unwrap();
        check_envelope(
            "refusals::ref_121_nominal_flow_on_a_real_curve",
            t0,
            &r,
            RefCode::Ref121,
            "decide.card",
        );
    }

    #[test]
    fn ref_126_finer_than_the_input_resolution() {
        let t0 = Instant::now();
        let r = refused(SourceQuantity::parse("0.01", "lb").unwrap().custody());
        check_envelope(
            "refusals::ref_126_finer_than_the_input_resolution",
            t0,
            &r,
            RefCode::Ref126,
            "units.convert",
        );
    }

    #[test]
    fn ref_141_density_without_a_named_state() {
        let t0 = Instant::now();
        let none = DensityClaim::new(
            ClaimId::new("density.1").unwrap(),
            None,
            "site:lf-a",
            r(500, 1),
            r(800, 1),
            None,
        );
        assert_eq!(refused(none).code, RefCode::Ref141);
        let loose = density(VolumeState::Loose, None);
        let r = refused(Volume::from_cm3(1_000, VolumeState::Baled).mass_interval(&loose));
        check_envelope(
            "refusals::ref_141_density_without_a_named_state",
            t0,
            &r,
            RefCode::Ref141,
            "units.convert",
        );
    }

    /// Context refusal (raised where decisions are made): it reaches the wire unchanged.
    #[test]
    fn ref_173_transfer_price_as_decision_input() {
        let t0 = Instant::now();
        let internal = usd(
            42_000_000,
            Some(PriceBasis::Internal),
            Some(AcctBasis::UsGaap),
        );
        let r = refused(internal.decision_input());
        assert!(
            usd(1, Some(PriceBasis::Contracted), None)
                .decision_input()
                .is_ok()
        );
        check_envelope(
            "refusals::ref_173_transfer_price_as_decision_input",
            t0,
            &r,
            RefCode::Ref173,
            "decide.card",
        );
    }

    #[test]
    fn ref_179_mixed_price_bases_in_one_series() {
        let t0 = Instant::now();
        let mut s = MoneySeries::new();
        s.push(usd(
            1,
            Some(PriceBasis::PostedSchedule),
            Some(AcctBasis::UsGaap),
        ))
        .unwrap();
        assert_eq!(
            refused(s.push(usd(
                1,
                Some(PriceBasis::PostedSchedule),
                Some(AcctBasis::Gasb)
            )))
            .code,
            RefCode::Ref179
        );
        let r = refused(s.push(usd(
            1,
            Some(PriceBasis::Contracted),
            Some(AcctBasis::UsGaap),
        )));
        assert_eq!(s.items().len(), 1);
        check_envelope(
            "refusals::ref_179_mixed_price_bases_in_one_series",
            t0,
            &r,
            RefCode::Ref179,
            "units.convert",
        );
    }

    #[test]
    fn ref_906_airspace_without_an_auf_kind() {
        let t0 = Instant::now();
        let state = VolumeState::InPlace {
            cover: CoverInclusion::WithDailyCover,
        };
        let r = refused(Volume::from_cm3(1_000_000, state).mass_interval(&density(state, None)));
        assert_eq!(
            refused(CustodyMass::from_ug(UG_PER_T).volume_interval(&density(state, None))).code,
            RefCode::Ref906
        );
        assert!(
            Volume::from_cm3(1_000_000, state)
                .mass_interval(&density(state, Some(AufKind::WasteOnly)))
                .is_ok()
        );
        check_envelope(
            "refusals::ref_906_airspace_without_an_auf_kind",
            t0,
            &r,
            RefCode::Ref906,
            "units.convert",
        );
    }

    /// Golden artifact: the REF-906 envelope, written independently (Python `json.dumps(sort_keys=True,
    /// separators=(",", ":"))`) from the plan's field list, must match the encoder byte for byte.
    #[test]
    fn ref_906_envelope_matches_its_golden() {
        let t0 = Instant::now();
        let state = VolumeState::InPlace {
            cover: CoverInclusion::WithDailyCover,
        };
        let r = refused(Volume::from_cm3(1_000_000, state).mass_interval(&density(state, None)));
        let bytes = r
            .envelope("units.convert", AS_OF)
            .to_canonical_bytes()
            .unwrap();
        let golden = include_bytes!("golden/ref-906.units-convert.json");
        assert_eq!(
            String::from_utf8_lossy(&bytes),
            String::from_utf8_lossy(golden)
        );
        step(
            "refusals::ref_906_envelope_matches_its_golden",
            t0,
            &bytes,
            &["FWASTE-REF-906"],
        );
    }
}

mod invariants {
    use super::*;
    use proptest::prelude::*;
    use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};

    fn runner() -> TestRunner {
        TestRunner::new_with_rng(
            Config {
                cases: 512,
                failure_persistence: None,
                ..Config::default()
            },
            TestRng::deterministic_rng(RngAlgorithm::ChaCha),
        )
    }

    fn code_of<T>(res: &CoreResult<T>) -> Option<RefCode> {
        match res {
            Err(CoreError::Refused(r)) => Some(r.code),
            _ => None,
        }
    }

    fn volume_state() -> impl Strategy<Value = VolumeState> {
        prop_oneof![
            Just(VolumeState::Loose),
            Just(VolumeState::Cart),
            Just(VolumeState::CompactedInTruck),
            Just(VolumeState::Baled),
            Just(VolumeState::Gate),
            Just(VolumeState::Permitted),
            prop::sample::select(vec![
                CoverInclusion::WasteOnly,
                CoverInclusion::WithDailyCover,
                CoverInclusion::Gross
            ])
            .prop_map(|cover| VolumeState::InPlace { cover }),
        ]
    }

    /// INV-CORE-1: no arithmetic between volumes of different states.
    fn inv_core_1(a: Volume, b: Volume, res: &CoreResult<Volume>) -> bool {
        if a.state() == b.state() {
            matches!(res, Ok(v) if v.state() == a.state() && v.cm3() == a.cm3() + b.cm3())
        } else {
            code_of(res) == Some(RefCode::Ref101)
        }
    }

    #[test]
    fn inv_core_1_volumes_in_different_states_never_add() {
        let t0 = Instant::now();
        let s = (
            volume_state(),
            volume_state(),
            -1_000_000_000_000i128..1_000_000_000_000,
            -1_000_000_000_000i128..1_000_000_000_000,
        );
        runner()
            .run(&s, |(sa, sb, x, y)| {
                let (a, b) = (Volume::from_cm3(x, sa), Volume::from_cm3(y, sb));
                prop_assert!(inv_core_1(a, b, &a.checked_add(b)));
                Ok(())
            })
            .unwrap();
        let (a, b) = (
            Volume::from_cm3(1, VolumeState::Loose),
            Volume::from_cm3(1, VolumeState::Baled),
        );
        assert!(
            !inv_core_1(a, b, &Ok(Volume::from_cm3(2, VolumeState::Loose))),
            "planted violation not caught"
        );
        step(
            "invariants::inv_core_1_volumes_in_different_states_never_add",
            t0,
            b"512",
            &["FWASTE-REF-101"],
        );
    }

    /// INV-CORE-2: mass ↔ volume only through a density claim at the volume's state (airspace also needs an AUF
    /// kind). The type-level half (no `From` between them) is the `compile_fail` doctest in `units`.
    fn inv_core_2(v: Volume, d: &DensityClaim, res: &CoreResult<(Ratio, Ratio)>) -> bool {
        if d.state() != v.state() {
            return code_of(res) == Some(RefCode::Ref141);
        }
        let (lo, hi) = d.interval();
        let k = r(v.cm3() * 1_000, 1);
        match res {
            Ok((a, b)) => *a == k.checked_mul(lo).unwrap() && *b == k.checked_mul(hi).unwrap(),
            Err(_) => code_of(res) == Some(RefCode::Ref906) && v.state().is_airspace(),
        }
    }

    #[test]
    fn inv_core_2_no_mass_volume_conversion_without_a_density_claim() {
        let t0 = Instant::now();
        let s = (
            volume_state(),
            volume_state(),
            1i128..1_000_000_000,
            1i128..2_000,
            1i128..500,
            any::<bool>(),
        );
        runner()
            .run(&s, |(vs, ds, cm3, lo, width, auf)| {
                let d = DensityClaim::new(
                    ClaimId::new("d.1").unwrap(),
                    Some(ds),
                    "site:x",
                    r(lo, 1),
                    r(lo + width, 1),
                    auf.then_some(AufKind::NetApparent),
                )
                .unwrap();
                let v = Volume::from_cm3(cm3, vs);
                prop_assert!(inv_core_2(v, &d, &v.mass_interval(&d)));
                Ok(())
            })
            .unwrap();
        let d = density(VolumeState::Loose, None);
        let v = Volume::from_cm3(10, VolumeState::Baled);
        assert!(
            !inv_core_2(v, &d, &Ok((r(1, 1), r(2, 1)))),
            "planted violation not caught"
        );
        step(
            "invariants::inv_core_2_no_mass_volume_conversion_without_a_density_claim",
            t0,
            b"512",
            &["FWASTE-REF-141"],
        );
    }

    const ACCEPTED_UNITS: [&str; 23] = [
        "lb",
        "lbs",
        "pound",
        "pounds",
        "kg",
        "kilogram",
        "kilograms",
        "st",
        "short ton",
        "short tons",
        "short_ton",
        "short_tons",
        "t",
        "tonne",
        "tonnes",
        "metric ton",
        "metric tons",
        "metric_ton",
        "metric_tons",
        "ton",
        "tons",
        "tn",
        "kt",
    ];

    /// INV-CORE-3: no "ton" without t vs st. A bare ton refuses with REF-100; nothing outside the listed spellings
    /// parses.
    fn inv_core_3(s: &str, res: &CoreResult<MassUnit>) -> bool {
        let norm = s.trim().to_ascii_lowercase();
        let bare = matches!(norm.as_str(), "ton" | "tons" | "tn" | "kt");
        match res {
            Ok(_) => !bare && ACCEPTED_UNITS.contains(&norm.as_str()),
            Err(_) => bare == (code_of(res) == Some(RefCode::Ref100)),
        }
    }

    #[test]
    fn inv_core_3_no_bare_ton() {
        let t0 = Instant::now();
        let spelled = prop::sample::select(ACCEPTED_UNITS.to_vec()).prop_flat_map(|u| {
            (
                Just(u),
                prop::collection::vec(any::<bool>(), u.len()),
                0usize..3,
                0usize..3,
            )
        });
        runner()
            .run(&spelled, |(u, caps, pre, post)| {
                let cased: String = u
                    .chars()
                    .zip(caps)
                    .map(|(c, up)| if up { c.to_ascii_uppercase() } else { c })
                    .collect();
                let s = format!("{}{cased}{}", " ".repeat(pre), " ".repeat(post));
                prop_assert!(inv_core_3(&s, &MassUnit::parse(&s)));
                Ok(())
            })
            .unwrap();
        runner()
            .run(&"[ a-zA-Z_]{0,12}", |s| {
                prop_assert!(inv_core_3(&s, &MassUnit::parse(&s)));
                Ok(())
            })
            .unwrap();
        assert!(
            !inv_core_3("ton", &Ok(MassUnit::St)),
            "planted violation not caught"
        );
        step(
            "invariants::inv_core_3_no_bare_ton",
            t0,
            b"1024",
            &["FWASTE-REF-100"],
        );
    }

    /// INV-CORE-4: a money series carries one price basis and one accounting basis; it refuses at the first item
    /// that differs (REF-179) and stays unchanged.
    fn inv_core_4(
        items: &[Money],
        kept: &[Money],
        refusal_at: Option<(usize, Option<RefCode>)>,
    ) -> bool {
        let first = items.first();
        let differs = |m: &Money| {
            first.is_some_and(|f| (f.price_basis, f.acct_basis) != (m.price_basis, m.acct_basis))
        };
        let expected = items.iter().position(differs);
        kept.iter().all(|m| !differs(m))
            && match (expected, refusal_at) {
                (None, None) => kept.len() == items.len(),
                (Some(i), Some((j, code))) => {
                    i == j && kept.len() == i && code == Some(RefCode::Ref179)
                }
                _ => false,
            }
    }

    #[test]
    fn inv_core_4_money_series_carry_one_price_and_accounting_basis() {
        let t0 = Instant::now();
        let price = prop::option::of(prop::sample::select(vec![
            PriceBasis::PostedSchedule,
            PriceBasis::PostedQuote,
            PriceBasis::Contracted,
        ]));
        let acct = prop::option::of(prop::sample::select(vec![
            AcctBasis::UsGaap,
            AcctBasis::Gasb,
        ]));
        let item = (price, acct, -1_000_000i128..1_000_000).prop_map(|(p, a, m)| usd(m, p, a));
        runner()
            .run(&prop::collection::vec(item, 0..12), |items| {
                let mut s = MoneySeries::new();
                let mut refusal_at = None;
                for (i, m) in items.iter().enumerate() {
                    if let Err(e) = s.push(*m) {
                        refusal_at = Some((i, e.refusal().map(|r| r.code)));
                        break;
                    }
                }
                prop_assert!(inv_core_4(&items, s.items(), refusal_at));
                Ok(())
            })
            .unwrap();
        let mixed = [
            usd(1, Some(PriceBasis::Contracted), None),
            usd(1, Some(PriceBasis::Internal), None),
        ];
        assert!(
            !inv_core_4(&mixed, &mixed, None),
            "planted violation not caught"
        );
        step(
            "invariants::inv_core_4_money_series_carry_one_price_and_accounting_basis",
            t0,
            b"512",
            &["FWASTE-REF-179"],
        );
    }

    fn year_basis() -> impl Strategy<Value = Option<YearBasis>> {
        prop_oneof![
            Just(None),
            Just(Some(YearBasis::Calendar)),
            Just(Some(YearBasis::Reporting)),
            (2u8..=12).prop_map(|m| Some(YearBasis::fiscal(m).unwrap())),
        ]
    }

    /// INV-CORE-5 (rates): a per-year rate converts only when it carries its year basis.
    fn inv_core_5(basis: Option<YearBasis>, res: &CoreResult<Ratio>) -> bool {
        match basis {
            None => code_of(res) == Some(RefCode::Ref120),
            Some(_) => res.is_ok(),
        }
    }

    /// INV-CORE-5: a rate carries its year basis; a comparison aligns periods or states the offset.
    #[test]
    fn inv_core_5_rates_carry_their_year_basis() {
        let t0 = Instant::now();
        let s = (year_basis(), year_basis(), 1i128..1_000, 1i128..1_000);
        runner()
            .run(&s, |(a, b, n, d)| {
                let rate = AnnualRate {
                    per_year: r(n, d),
                    year_basis: a,
                };
                prop_assert!(inv_core_5(a, &rate.per_hour(YearHours::H8766)));
                let ab = period_offset_months(a, b, None);
                let fixed = |x: Option<YearBasis>| {
                    matches!(x, Some(YearBasis::Calendar | YearBasis::Fiscal { .. }))
                };
                if fixed(a) && fixed(b) {
                    let ba = period_offset_months(b, a, None);
                    let off = ab.clone().unwrap();
                    prop_assert_eq!(off, -ba.unwrap());
                    prop_assert_eq!(period_offset_months(a, b, Some(off)), Ok(off));
                    prop_assert!(period_offset_months(a, b, Some(off + 1)).is_err());
                } else {
                    prop_assert_eq!(code_of(&ab), Some(RefCode::Ref120));
                }
                Ok(())
            })
            .unwrap();
        // Planted: a rate with no basis that converts anyway.
        assert!(
            !inv_core_5(None, &Ok(r(1, 1))),
            "planted violation not caught"
        );
        step(
            "invariants::inv_core_5_rates_carry_their_year_basis",
            t0,
            b"512",
            &["FWASTE-REF-120"],
        );
    }

    fn wt(known_at: i64) -> WasteTime {
        WasteTime {
            valid: TimeInterval::new(date("2026-01-01"), date("2027-01-01")).unwrap(),
            known_at: TxTime::from_unix_seconds(known_at),
            clock: Clock::Year,
            year_basis: Some(YearBasis::Calendar),
        }
    }

    /// INV-P13: a read at an as-known-at cut returns, per key, the latest revision known by then, and nothing
    /// recorded later.
    fn inv_p13(
        revs: &[Revision<u8, u32>],
        cut: i64,
        got: &std::collections::BTreeMap<u8, &Revision<u8, u32>>,
    ) -> bool {
        let visible: Vec<&Revision<u8, u32>> = revs
            .iter()
            .filter(|r| r.time.known_at.unix_seconds() <= cut)
            .collect();
        let keys: std::collections::BTreeSet<u8> = visible.iter().map(|r| r.key).collect();
        got.keys()
            .copied()
            .collect::<std::collections::BTreeSet<u8>>()
            == keys
            && got.iter().all(|(k, r)| {
                r.time.known_at.unix_seconds() <= cut
                    && visible
                        .iter()
                        .filter(|v| v.key == *k)
                        .all(|v| v.time.known_at <= r.time.known_at)
            })
    }

    #[test]
    fn inv_p13_no_read_sees_later_knowledge() {
        let t0 = Instant::now();
        let rev = (0u8..4, 0i64..50, any::<u32>()).prop_map(|(key, k, value)| Revision {
            key,
            value,
            time: wt(k),
        });
        let s = (
            prop::collection::vec(rev.clone(), 0..16),
            0i64..60,
            prop::collection::vec(rev, 0..8),
        );
        runner()
            .run(&s, |(revs, cut, extra)| {
                let got = as_known_at(&revs, TxTime::from_unix_seconds(cut));
                prop_assert!(inv_p13(&revs, cut, &got));
                // Metamorphic: knowledge recorded after the cut changes nothing at the cut.
                let mut later = revs.clone();
                later.extend(extra.into_iter().map(|mut r| {
                    r.time = wt(cut + 1 + r.time.known_at.unix_seconds());
                    r
                }));
                let again = as_known_at(&later, TxTime::from_unix_seconds(cut));
                let values = |m: &std::collections::BTreeMap<u8, &Revision<u8, u32>>| {
                    m.iter().map(|(k, r)| (*k, r.value)).collect::<Vec<_>>()
                };
                prop_assert_eq!(values(&got), values(&again));
                Ok(())
            })
            .unwrap();
        // Planted: a leaky reader that ignores the cut returns the later revision.
        let revs = vec![
            Revision {
                key: 1u8,
                value: 10u32,
                time: wt(5),
            },
            Revision {
                key: 1u8,
                value: 99u32,
                time: wt(40),
            },
        ];
        let leaky: std::collections::BTreeMap<u8, &Revision<u8, u32>> =
            [(1u8, &revs[1])].into_iter().collect();
        assert!(!inv_p13(&revs, 10, &leaky), "planted violation not caught");
        step(
            "invariants::inv_p13_no_read_sees_later_knowledge",
            t0,
            b"512",
            &[],
        );
    }

    /// Fuzz: the source-literal parser round-trips every written decimal, keeping its scale, and never panics on
    /// arbitrary input.
    #[test]
    fn literal_parser_round_trips_and_never_panics() {
        let t0 = Instant::now();
        runner()
            .run(&(any::<i64>(), 0u32..=9), |(m, scale)| {
                let p = 10u128.pow(scale);
                let (abs, sign) = (u128::from(m.unsigned_abs()), if m < 0 { "-" } else { "" });
                let s = if scale == 0 {
                    format!("{sign}{abs}")
                } else {
                    format!("{sign}{}.{:0w$}", abs / p, abs % p, w = scale as usize)
                };
                let d = fwaste_core::units::parse_literal(&s).unwrap();
                prop_assert_eq!((d.mantissa(), u32::from(d.scale())), (i128::from(m), scale));
                Ok(())
            })
            .unwrap();
        runner()
            .run(&"\\PC{0,24}", |s| {
                let _ = fwaste_core::units::parse_literal(&s);
                let _ = SourceQuantity::parse(&s, &s);
                Ok(())
            })
            .unwrap();
        step(
            "invariants::literal_parser_round_trips_and_never_panics",
            t0,
            b"1024",
            &[],
        );
    }

    /// ADR-CORE-01: allocation residuals are numerical and the parts sum exactly to the whole.
    #[test]
    fn allocation_parts_sum_exactly_to_the_whole() {
        let t0 = Instant::now();
        let s = (
            0i128..1_000_000_000_000_000,
            prop::collection::vec(0u64..1_000, 1..8),
        );
        runner()
            .run(&s, |(ug, weights)| {
                prop_assume!(weights.iter().any(|w| *w > 0));
                let total: u64 = weights.iter().sum();
                let a = CustodyMass::from_ug(ug).allocate(&weights).unwrap();
                prop_assert_eq!(a.parts.iter().map(|m| m.ug()).sum::<i128>(), ug);
                for (part, w) in a.parts.iter().zip(&weights) {
                    let share = r(ug * i128::from(*w), i128::from(total));
                    prop_assert!(
                        part.ug() == share.round(Rounding::Floor)
                            || part.ug() == share.round(Rounding::Floor) + 1
                    );
                }
                Ok(())
            })
            .unwrap();
        step(
            "invariants::allocation_parts_sum_exactly_to_the_whole",
            t0,
            b"512",
            &[],
        );
    }
}
