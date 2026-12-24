//! Synthetic stream cases in K.5. Recheck both the effective inputs and every declared
//! answer. A new fixture or a moved assignment cannot silently select an old computation.
use super::{Fixture, RefCode, Refusal, Register, inconsistent};
use fwaste_core::claim::EvidenceClass;
use fwaste_core::ids::{RefId, SiteId};
use fwaste_core::stream::parcels::{ServiceMeasure, ServiceMeasureKind, TicketTareSource};
use fwaste_core::stream::quickstart::{
    LeakageFindingKind, ResidualMonitorKind, TICKET_MONTH_HEADER, TicketMonthRow, TicketMonthScope,
    canonical_ka_wst_91_200_ticket_fixture, parse_ticket_month_csv, read_ticket_month_at,
};
use fwaste_core::stream::transform::{
    FlowPhase, canonical_ka_wst_80_account, evaluate_ka_wst_81_bills, service_measure_to_mass,
};
use fwaste_core::time::TxTime;
use fwaste_core::units::{UG_PER_LB, UG_PER_ST, VolumeState};
use fwaste_core::{CoreError, CoreResult};
use fwaste_wire::exact::Decimal;
use fwaste_wire::noclaim::NoClaimFlags;
use serde_json::{Value, json};

pub const STREAM_IDS: [&str; 3] = ["KA-WST-80", "KA-WST-81", "KA-WST-91"];

impl Register {
    /// Execute one locked case or the entire stream set. The seven ingest cases
    /// have their own selector and still run out of process.
    pub fn stream_answers(
        &self,
        requested: Option<(&str, Option<u32>)>,
    ) -> Result<Vec<Value>, Refusal> {
        let run = |id: &str, revision: Option<u32>| {
            let row = self
                .row(id)
                .ok_or_else(|| inconsistent(format!("unknown stream case {id}")))?;
            if !STREAM_IDS.contains(&id)
                || row.module.as_deref() != Some("fwaste-stream::{parcel,ticket,balance}")
                || row.milestone.as_deref() != Some("M1")
            {
                return Err(inconsistent(format!(
                    "{id} is outside the K.5 stream assignment"
                )));
            }
            let fixture = self.fixture(id, revision.unwrap_or(row.active().revision))?;
            let (inputs, actual) = match (id, fixture.revision) {
                ("KA-WST-80", 1) => balances(),
                ("KA-WST-81", 1) => invoices(),
                ("KA-WST-91", 1) => month(fixture),
                _ => {
                    return Err(inconsistent(format!(
                        "no evaluator for {id} rev {}",
                        fixture.revision
                    )));
                }
            }
            .map_err(|e| match e {
                CoreError::Refused(r) => r,
                other => inconsistent(format!("{id} cannot evaluate its fixture: {other:?}")),
            })?;
            compare(fixture, &inputs, &actual)?;
            Ok(
                json!({"id":id, "revision":fixture.revision, "inputs":inputs, "actual":actual,
                      "synthetic":true, "signed":false, "no_claim":NoClaimFlags::NONE}),
            )
        };
        match requested {
            Some((id, rev)) => Ok(vec![run(id, rev)?]),
            None => STREAM_IDS.iter().map(|id| run(id, None)).collect(),
        }
    }
}

fn compare(f: Fixture<'_>, inputs: &Value, answer: &Value) -> Result<(), Refusal> {
    for (label, declared, measured) in [("input", f.inputs, inputs), ("answer", f.expected, answer)]
    {
        for (key, value) in declared {
            if measured[key].as_str() != Some(value) {
                return Err(inconsistent(format!(
                    "{} rev {} {label} {key}: expected {value:?}, obtained {}",
                    f.id, f.revision, measured[key]
                )));
            }
        }
        if measured.as_object().map(|o| o.len()) != Some(declared.len()) {
            return Err(inconsistent(format!(
                "{} has an incomplete {label} set",
                f.id
            )));
        }
    }
    Ok(())
}

fn rejected<T>(outcome: CoreResult<T>) -> CoreResult<String> {
    match outcome {
        Err(CoreError::Refused(reason)) => Ok(reason.code.code().to_string()),
        Err(other) => Err(other),
        Ok(_) => Err(CoreError::Invalid("a negative control succeeded".into())),
    }
}

fn whole(mass: i128, unit: i128) -> CoreResult<String> {
    if mass % unit != 0 {
        return Err(CoreError::Invalid(
            "fixture mass would require rounding".into(),
        ));
    }
    Ok((mass / unit).to_string())
}

fn balances() -> CoreResult<(Value, Value)> {
    let account = canonical_ka_wst_80_account()?;
    let report = account.verify()?;
    let wet = &report.wet_mass;
    let carbon = &report.carbon;
    let [water, gas] = account.mass.outflows.as_slice() else {
        return Err(CoreError::Invalid(
            "expected a water and a gas outflow".into(),
        ));
    };
    let [gas_c] = account.carbon.outflows.as_slice() else {
        return Err(CoreError::Invalid("expected a gas carbon outflow".into()));
    };
    if water.phase != FlowPhase::Liquid
        || gas.phase != FlowPhase::Gas
        || gas_c.phase != FlowPhase::Gas
    {
        return Err(CoreError::Invalid("wrong boundary flow phases".into()));
    }
    // Remove each flow in isolation. The other budget must still close.
    let mut wet_only = account.mass.clone();
    wet_only.outflows.pop();
    let mut carbon_only = account.carbon.clone();
    carbon_only.outflows.clear();
    let missing_gas = rejected(wet_only.verify())?;
    wet_only.outflows.push(gas_c.clone());
    Ok((
        json!({
            "in_st":whole(wet.external_inflows_ug, UG_PER_ST)?,
            "water_out_st":whole(water.mass_ug, UG_PER_ST)?,
            "gas_out_st":whole(gas.mass_ug, UG_PER_ST)?,
            "carbon_in_st_c":whole(carbon.external_carbon_in_ug, UG_PER_ST)?,
            "gas_out_st_c":whole(carbon.external_carbon_out_ug, UG_PER_ST)?
        }),
        json!({
            "stock_change_st":whole(wet.delta_stock_ug, UG_PER_ST)?,
            "stock_change_st_c":whole(carbon.delta_carbon_ug, UG_PER_ST)?,
            "wet_residual_ug":wet.residual_ug.to_string(),
            "carbon_residual_ug":carbon.residual_carbon_ug.to_string(),
            "missing_wet_gas":missing_gas,
            "missing_gas_carbon":rejected(carbon_only.verify())?,
            "carbon_substituted_for_wet_gas":rejected(wet_only.verify())?
        }),
    ))
}

fn invoices() -> CoreResult<(Value, Value)> {
    let (small, large) = evaluate_ka_wst_81_bills()?;
    if small.unit_rate_micros != large.unit_rate_micros
        || [&small, &large].iter().any(|bill| {
            bill.kind != ServiceMeasureKind::LooseCy
                || bill.volume_state != VolumeState::Loose
                || bill.ccy != "USD"
        })
    {
        return Err(CoreError::Invalid(
            "inconsistent service quantity or price basis".into(),
        ));
    }
    let without_scale = |bill: &fwaste_core::stream::transform::ServiceMeasureBill| {
        let measure = ServiceMeasure::new(
            &bill.account_token,
            bill.kind,
            bill.qty,
            bill.volume_state,
            vec!["synthetic:ka-wst-81".into()],
        )?;
        rejected(service_measure_to_mass(&measure, None))
    };
    Ok((
        json!({
            "first_loose_cy":small.qty.to_string(), "second_loose_cy":large.qty.to_string(),
            "usd_micros_per_loose_cy":small.unit_rate_micros.to_string()
        }),
        json!({
            "first_usd":small.total_amount.to_string(), "second_usd":large.total_amount.to_string(),
            "mass_claimed":(small.mass_claimed || large.mass_claimed).to_string(),
            "first_unweighed":without_scale(&small)?, "second_unweighed":without_scale(&large)?
        }),
    ))
}

// This encoder is only for the scale fixture. Round-trip it through the production
// reader before adding delivery clocks so a change of role or source cannot be lost.
fn ticket(row: &TicketMonthRow) -> CoreResult<String> {
    let tare = match row.tare_source {
        Some(TicketTareSource::Weighed) => "weighed",
        Some(TicketTareSource::StoredTare) => "stored_tare",
        _ => return Err(CoreError::Invalid("expected a known tare source".into())),
    };
    Ok(format!(
        "{},{},{},{},certified_static,{tare},{},{},commercial,gate_fee_paid,,{},{},{},{},{},{},waste",
        row.ticket_id,
        row.date,
        row.timestamp_minute,
        row.lane_id,
        row.vehicle_id,
        row.account_token,
        row.gross_lb,
        row.tare_lb,
        row.net_lb,
        row.placed_lb,
        row.billed_usd,
        row.price_line_count
    ))
}

fn month(f: Fixture<'_>) -> CoreResult<(Value, Value)> {
    let rows = canonical_ka_wst_91_200_ticket_fixture()?;
    let body = rows.iter().map(ticket).collect::<CoreResult<Vec<_>>>()?;
    let header = format!("{TICKET_MONTH_HEADER},placement_role");
    if parse_ticket_month_csv(&format!("{header}\n{}\n", body.join("\n")))? != rows {
        return Err(CoreError::Invalid("ticket fixture lost a field".into()));
    }
    let site = f.try_input("site")?;
    let month = f.try_input("month")?;
    let open = f.try_input("first_cut")?;
    let fixed = f.try_input("corrected_cut")?;
    let change = f.try_input("corrected_ticket")?;
    let scope = TicketMonthScope {
        site_id: SiteId::new(site)?,
        month: month.to_owned(),
        source: EvidenceClass::Synthetic {
            world: RefId::new("ka-wst-91")?,
        },
        auf_lo_st_per_cy: Some(Decimal::new(50, 2)?),
        auf_hi_st_per_cy: Some(Decimal::new(90, 2)?),
    };
    let mut history = format!("{header},site_id,known_at,corrects_known_at\n");
    for line in &body {
        history.push_str(&format!("{line},{site},{open},\n"));
    }
    let original = read_ticket_month_at(&history, scope.clone(), TxTime::parse(open)?)?;
    let mut correction = rows
        .iter()
        .find(|r| r.ticket_id == change)
        .cloned()
        .ok_or_else(|| CoreError::Invalid("no such ticket to correct".into()))?;
    correction.placed_lb = correction.net_lb;
    history.push_str(&format!("{},{site},{fixed},{open}\n", ticket(&correction)?));
    let before = read_ticket_month_at(&history, scope.clone(), TxTime::parse(open)?)?;
    let after = read_ticket_month_at(&history, scope, TxTime::parse(fixed)?)?;
    let a = before.report();
    let b = after.report();
    if before != original
        || a.leakages != b.leakages
        || a.total_scaled_in_ug != b.total_scaled_in_ug
        || a.no_claim != NoClaimFlags::NONE
        || b.no_claim != NoClaimFlags::NONE
    {
        return Err(CoreError::Invalid(
            "correction changed the earlier cut, scale results or claims".into(),
        ));
    }
    let [event] = a.monitor_events.as_slice() else {
        return Err(CoreError::Invalid("expected one monitor event".into()));
    };
    if event.kind != ResidualMonitorKind::NegativeResidualDay
        || event.start_date != event.end_date
        || event.total_residual_ug != a.total_signed_residual_ug
    {
        return Err(CoreError::Invalid(
            "wrong monitor day or signed mass".into(),
        ));
    }
    let finding = |kind| {
        a.leakages
            .iter()
            .find(|l| l.kind == kind)
            .map(|l| l.ticket_id.as_str())
    };
    Ok((
        json!({
            "site":site, "month":month, "first_cut":open, "corrected_cut":fixed, "corrected_ticket":change,
            "deliveries":a.input_rows.to_string()
        }),
        json!({
            "unique_tickets":a.total_tickets.to_string(), "leakages":a.leakages.len().to_string(),
            "duplicate":finding(LeakageFindingKind::DuplicateTicketBilling),
            "unbilled":finding(LeakageFindingKind::UnbilledCommercialDrop),
            "tare_drift":finding(LeakageFindingKind::TareDriftUnderweight),
            "monitor_date":event.start_date.to_string(),
            "residual_lb":whole(a.total_signed_residual_ug,UG_PER_LB)?,
            "corrected_residual_lb":whole(b.total_signed_residual_ug,UG_PER_LB)?,
            "corrected_monitors":b.monitor_events.len().to_string(),
            "visible_after":after.visible_rows().to_string(), "corrections":after.corrections_applied().to_string()
        }),
    ))
}
