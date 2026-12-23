//! BD-060 exercises the actual custody engine (§57.20). Keep this test with the M1 types when they move.
use fwaste_core::ids::SiteId;
use fwaste_core::stream::parcels::{
    CommercialTreatment, MultiSupportRollupReport, ScaleTicket, SeededTicket, SourceClass,
    TicketScaleClass, TicketTareSource, rollup_loads_to_lift_day_and_cohort_year as rollup,
    rollup_scale_tickets_at, seeded_gate_stream_01_tickets,
};
use fwaste_core::time::{Date, TxTime};
use fwaste_core::units::{CustodyMass, MassBasis, MassUnit};
use fwaste_core::{ArithError, CoreError, CoreResult, RefCode};
use fwaste_wire::canonical::{canonical_digest, from_canonical_json, to_canonical_bytes};
use fwaste_wire::exact::Decimal;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::Instant;

#[path = "gate_stream_01/custody.rs"]
mod custody;
#[path = "gate_stream_01/entries.rs"]
mod entries;

const SEED: u64 = 60;
const COUNT: u64 = 1_000_000;

fn step(name: &str, expected: Option<RefCode>, run: impl FnOnce() -> CoreResult<Value>) {
    let start = Instant::now();
    let result = run();
    let elapsed = start.elapsed().as_millis();
    let (exit, codes, actions, evidence) = match result {
        Ok(value) => (0, vec![], vec![], value),
        Err(CoreError::Refused(r)) => (
            r.exit().code(),
            vec![r.code.code()],
            vec![r.next()],
            json!(r.to_wire()),
        ),
        Err(e) => panic!("{name}: {e}"),
    };
    let row = json!({
        "log":"ADR-VER-04", "bead":"BD-060", "gate":"GATE-STREAM-01",
        "run_id":std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
        "step":name, "command":"cargo test -j 1 --locked -p fwaste-core --test gate_stream_01 -- --nocapture --test-threads 1",
        "duration_ms":elapsed, "exit_code":exit, "refusal_codes":codes, "next_actions":actions,
        "envelope_digest":canonical_digest(&evidence).unwrap(), "evidence":evidence,
    });
    // Start a separate line even with libtest's progress prefix.
    println!("\n{row}");
    assert_eq!(
        codes,
        expected
            .map(|code| code.code())
            .into_iter()
            .collect::<Vec<_>>(),
        "{row}"
    );
}

#[derive(Default)]
struct Independent {
    days: BTreeMap<(i32, u32), i128>,
    years: BTreeMap<i32, i128>,
    lb: u64,
    kg: u64,
}

impl Independent {
    fn observe(&mut self, ticket: &SeededTicket) {
        let factor = match (ticket.unit, ticket.literal.scale()) {
            (MassUnit::Lb, 1) => {
                self.lb += 1;
                45_359_237
            }
            (MassUnit::Kg, 0) => {
                self.kg += 1;
                1_000_000_000
            }
            _ => panic!("unexpected source quantum {ticket:?}"),
        };
        let ug = ticket.literal.mantissa() * factor;
        *self
            .days
            .entry((ticket.year, ticket.day_index))
            .or_default() += ug;
        *self.years.entry(ticket.year).or_default() += ug;
    }

    fn discrepancies(&self, report: &MultiSupportRollupReport) -> (usize, usize) {
        // Convert back by month lengths, independently of the engine's epoch-day arithmetic.
        let mut days = self.days.clone();
        let mut years = self.years.clone();
        let mut bad_days = 0;
        let mut bad_years = 0;
        for item in &report.lift_days {
            let date = item.support;
            let year = date.year();
            let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
            let lengths = [
                31,
                28 + u32::from(leap),
                31,
                30,
                31,
                30,
                31,
                31,
                30,
                31,
                30,
                31,
            ];
            let index = lengths[..usize::from(date.month() - 1)].iter().sum::<u32>()
                + u32::from(date.day() - 1);
            bad_days += usize::from(days.remove(&(year, index)) != Some(item.mass_ug));
        }
        for item in &report.cohort_years {
            bad_years += usize::from(years.remove(&item.support) != Some(item.mass_ug));
        }
        (bad_days + days.len(), bad_years + years.len())
    }
}

#[test]
fn million_with_permutation_and_nonadjacent_retries() {
    step("million", None, || {
        let mut independent = Independent::default();
        let tickets =
            seeded_gate_stream_01_tickets(SEED, COUNT).inspect(|t| independent.observe(t));
        let report = rollup(tickets)?;
        let total: i128 = independent.years.values().sum();
        assert_eq!((independent.lb, independent.kg), (500_663, 499_337));
        assert_eq!(total, 11_176_173_619_154_100_757);
        assert_eq!(
            (report.lb_tickets, report.kg_tickets),
            (independent.lb, independent.kg)
        );
        assert_eq!(report.total_tickets, COUNT);
        assert_eq!((report.lift_day_count, report.cohort_year_count), (936, 3));
        assert_eq!(
            [
                report.load_total_ug,
                report.lift_day_total_ug,
                report.cohort_year_total_ug
            ],
            [total; 3]
        );
        let discrepancies = independent.discrepancies(&report);
        assert_eq!(discrepancies, (0, 0));
        let residuals = [
            report.load_to_lift_day_residual_ug,
            report.lift_day_to_cohort_year_residual_ug,
        ];
        assert_eq!(residuals, [0, 0]);
        let bytes = to_canonical_bytes(&report)?;
        assert_eq!(
            from_canonical_json::<MultiSupportRollupReport>(&bytes)?,
            report
        );
        let mut repeated = Vec::with_capacity(COUNT as usize + 3);
        repeated.extend(seeded_gate_stream_01_tickets(SEED, COUNT));
        repeated.reverse();
        repeated.rotate_left(108_291);
        repeated.extend_from_within(400_000..400_003);
        let deliveries = repeated.len();
        let replay = rollup(repeated)?;
        assert_eq!(to_canonical_bytes(&replay)?, bytes);
        let replay_discrepancies = independent.discrepancies(&replay);
        assert_eq!(replay_discrepancies, (0, 0));
        Ok(
            json!({"seed":SEED, "loads":report.total_tickets, "lb":report.lb_tickets, "kg":report.kg_tickets,
            "days":report.lift_days.len(), "years":report.cohort_years, "total_ug":total.to_string(),
            "residuals_ug":residuals.map(|n| n.to_string()), "day_year_errors":discrepancies,
            "deliveries_replayed":deliveries, "replay_day_year_errors":replay_discrepancies,
            "original":report.report_digest, "replay":replay.report_digest}),
        )
    });
}

fn kg(occurrence: u128, year: i32, day_index: u32, n: i128) -> SeededTicket {
    SeededTicket {
        occurrence,
        year,
        day_index,
        literal: Decimal::new(n, 0).unwrap(),
        unit: MassUnit::Kg,
    }
}

#[test]
fn calendar_and_offsetting_errors() {
    step("offsets", None, || {
        let mut rows = [
            kg(1, 2024, 59, 100),
            kg(2, 2024, 365, 200),
            kg(3, 2025, 0, 300),
        ];
        let mut independent = Independent::default();
        let original = rollup(rows.into_iter().inspect(|t| independent.observe(t)))?;
        assert_eq!(independent.discrepancies(&original), (0, 0));
        assert_eq!(
            original
                .lift_days
                .iter()
                .map(|d| d.support)
                .collect::<Vec<_>>(),
            [
                Date::new(2024, 2, 29)?,
                Date::new(2024, 12, 31)?,
                Date::new(2025, 1, 1)?
            ]
        );
        rows[0].literal = Decimal::new(101, 0)?;
        rows[1].literal = Decimal::new(199, 0)?;
        let moved = rollup(rows)?;
        let within = independent.discrepancies(&moved);
        assert_eq!(within, (2, 0));
        assert_eq!(original.load_total_ug, moved.load_total_ug);
        assert_ne!(original.report_digest, moved.report_digest);
        rows[1].literal = Decimal::new(200, 0)?;
        rows[2].literal = Decimal::new(299, 0)?;
        let shifted = rollup(rows)?;
        let across = independent.discrepancies(&shifted);
        assert_eq!(across, (2, 2));
        assert_eq!(original.load_total_ug, shifted.load_total_ug);
        assert_ne!(original.report_digest, shifted.report_digest);
        Ok(
            json!({"days": original.lift_days, "within_year_day_year_errors":within,
            "across_year_day_year_errors":across, "total_ug":original.load_total_ug.to_string(),
            "reports":[original.report_digest,moved.report_digest,shifted.report_digest]}),
        )
    });
}

#[test]
fn no_invalid_or_overflowed_report() {
    step("invalid-day", Some(RefCode::Ref254), || {
        Ok(json!(rollup([kg(1, 2025, 365, 1)])?))
    });
    step("negative", Some(RefCode::Ref146), || {
        Ok(json!(rollup([kg(2, 2025, 0, -1)])?))
    });
    step("resolution", Some(RefCode::Ref126), || {
        let t = SeededTicket {
            literal: Decimal::new(1, 2)?,
            unit: MassUnit::Lb,
            ..kg(3, 2025, 0, 1)
        };
        Ok(json!(rollup([t])?))
    });
    step("overflow", None, || {
        let max_kg = i128::MAX / 1_000_000_000;
        let a = kg(1, 2025, 0, max_kg);
        assert_eq!(rollup([a, a])?.load_total_ug, max_kg * 1_000_000_000);
        let conversion = rollup([kg(1, 2025, 0, max_kg + 1)]).unwrap_err();
        let sum = rollup([a, kg(2, 2025, 1, 1)]).unwrap_err();
        assert_eq!(conversion, CoreError::Arith(ArithError::Overflow));
        assert_eq!(sum, conversion);
        Ok(
            json!({"largest_whole_kg":max_kg.to_string(),"conversion":conversion.to_string(),"addition":sum.to_string()}),
        )
    });
}

fn clock(seconds: i64) -> TxTime {
    let start = Date::new(2025, 1, 1).unwrap().days_since_epoch() * 86_400;
    TxTime::from_unix_seconds(start + seconds)
}

fn ticket(id: &str, known: i64, net: i128) -> ScaleTicket {
    ScaleTicket {
        id: id.to_owned(),
        site_id: SiteId::new("north").unwrap(),
        lane_id: "in-2".into(),
        scale_class: Some(TicketScaleClass::CertifiedStatic),
        tare_source: Some(TicketTareSource::Weighed),
        basis: MassBasis::AsReceived,
        gross: CustodyMass::from_ug(net + 45_000_000_000),
        tare: CustodyMass::from_ug(45_000_000_000),
        net: CustodyMass::from_ug(net),
        account_token: format!("fixture-{id}"),
        vehicle_id: "truck-4".into(),
        material_id: "msw".into(),
        source_class: SourceClass::Residential,
        commercial_treatment: CommercialTreatment::GateFeePaid,
        profile_id: None,
        price_lines: vec![],
        at: Date::new(2024, 12, 31).unwrap(),
        known_from: clock(known),
    }
}

fn at(tickets: &[ScaleTicket], time: i64) -> CoreResult<Option<MultiSupportRollupReport>> {
    rollup_scale_tickets_at(tickets, &SiteId::new("north")?, clock(time))
}

#[test]
fn as_known_site_receipts() {
    let first = ticket("number-1", 10, 12_000_000_000_000);
    let mut second = ticket("number-2", 11, first.net.ug());
    second.tare_source = Some(TicketTareSource::StoredTare);
    second.scale_class = Some(TicketScaleClass::InMotion {
        tol_ppm: 500,
        state_cleared: true,
    });
    second.at = Date::new(2025, 1, 1).unwrap();
    let mut other = ticket("number-1", 9, 7);
    other.site_id = SiteId::new("south").unwrap();
    other.scale_class = None;
    let mut later = ticket("number-1", 12, first.net.ug());
    later.lane_id = "out-3".into();
    let input = [later, first.clone(), second, other, first];
    step("receipts", None, || {
        let bytes = to_canonical_bytes(&input)?;
        let roundtrip: Vec<ScaleTicket> = from_canonical_json(&bytes)?;
        assert_eq!(roundtrip, input);
        assert_eq!(at(&roundtrip, 9)?, None);
        let early = at(&roundtrip, 10)?.unwrap();
        let visible = at(&roundtrip, 11)?.unwrap();
        assert_eq!(early, at(&roundtrip[1..2], 10)?.unwrap());
        assert_eq!(early.total_tickets, 1);
        assert_eq!(visible.total_tickets, 2);
        assert_eq!((visible.lb_tickets, visible.kg_tickets), (0, 0));
        assert_eq!(visible.load_total_ug, 2 * early.load_total_ug);
        assert_eq!(visible.cohort_year_count, 2);
        assert_eq!(visible.lift_day_count, 2);
        assert!(
            visible
                .lift_days
                .iter()
                .all(|d| d.mass_ug == input[1].net.ug())
        );
        assert_eq!(visible, at(&roundtrip[1..3], 11)?.unwrap());
        Ok(
            json!({"input":canonical_digest(&roundtrip)?, "deliveries":input.len(),
            "first_cut":early.report_digest, "second_cut":visible.report_digest,
            "distinct":visible.total_tickets,"years":visible.cohort_years}),
        )
    });
    step("ticket-conflict", Some(RefCode::Ref532), || {
        Ok(json!(at(&input, 12)?))
    });
}

#[test]
fn ticket_quarantine_and_basis() {
    let base = ticket("number-3", 12, 7_000_000_000);
    let reject = |name: &str, expected, change: fn(&mut ScaleTicket)| {
        let mut row = base.clone();
        change(&mut row);
        step(name, Some(expected), || Ok(json!(at(&[row], 12)?)));
    };
    reject("identity", RefCode::Ref254, |r| r.id.clear());
    reject("lane", RefCode::Ref254, |r| r.lane_id = " ".into());
    reject("class", RefCode::Ref254, |r| r.scale_class = None);
    reject("tare", RefCode::Ref254, |r| r.tare_source = None);
    reject("profile", RefCode::Ref808, |r| {
        r.source_class = SourceClass::Special
    });
    reject("wrong-net", RefCode::Ref146, |r| {
        r.net = CustodyMass::from_ug(r.net.ug() + 1)
    });
    reject("dry", RefCode::Ref103, |r| r.basis = MassBasis::Dry);
    reject("estimated-tare", RefCode::Ref109, |r| {
        r.tare_source = Some(TicketTareSource::Estimated)
    });
    reject("uncleared", RefCode::Ref109, |r| {
        r.scale_class = Some(TicketScaleClass::InMotion {
            tol_ppm: 500,
            state_cleared: false,
        })
    });
    reject("volume", RefCode::Ref109, |r| {
        r.scale_class = Some(TicketScaleClass::VolumeDerived)
    });
}

#[test]
fn conflict_is_by_source_identity_and_literal() {
    let source = kg(1, 2024, 59, 1000);
    let other = SeededTicket {
        occurrence: 2,
        ..source
    };
    let two = rollup([source, other, source]).unwrap();
    assert_eq!(two.total_tickets, 2);
    assert_eq!(two.load_total_ug, 2_000_000_000_000);
    // Even a rewritten literal with equivalent physical mass must be reconciled explicitly.
    for changed in [
        kg(1, 2024, 60, 1000),
        kg(1, 2025, 59, 1000),
        kg(1, 2024, 59, 999),
        SeededTicket {
            literal: Decimal::new(10000, 1).unwrap(),
            ..source
        },
        SeededTicket {
            unit: MassUnit::T,
            literal: Decimal::new(1, 0).unwrap(),
            ..source
        },
    ] {
        let forward = rollup([source, other, changed]).unwrap_err();
        let reverse = rollup([changed, other, source]).unwrap_err();
        assert_eq!(forward, reverse);
        assert_eq!(forward.refusal().unwrap().code, RefCode::Ref532);
    }
    step("load-conflict", Some(RefCode::Ref532), || {
        Ok(json!(rollup([source, other, kg(1, 2024, 60, 1000)])?))
    });
}

proptest::proptest! {
    #[test]
    fn arrival_order_and_retries_preserve_every_support(
        amounts in proptest::collection::vec((0_u32..365,0_i128..80000,0_u8..5),1..200),
        turn in 0_usize..1024
    ) {
        let mut unique=vec![];
        let mut delivered=vec![];
        let mut oracle=Independent::default();
        for (i,(day,kg_mass,copies)) in amounts.into_iter().enumerate(){
            let source=kg(i as u128,2021+(i%5) as i32,day,kg_mass);
            oracle.observe(&source);
            unique.push(source);
            delivered.extend(std::iter::repeat_n(source,usize::from(copies)+1));
        }
        delivered.reverse();
        let rotation = turn % delivered.len();
        delivered.rotate_left(rotation);
        let original = rollup(unique).unwrap();
        let replay = rollup(delivered).unwrap();
        proptest::prop_assert_eq!(oracle.discrepancies(&replay),(0,0));
        proptest::prop_assert_eq!(original,replay);
    }
}
