//! Ticket-month quickstart (`BD-064`, `GATE-STREAM-04`, `IW-04`, `KA-WST-91`, `INV-STREAM-3`,
//! `G-TICKET-1`, `FWASTE-REF-108`, `FWASTE-REF-146`, `FWASTE-REF-254`, `FWASTE-REF-808`, `FWASTE-REF-906`).
//!
//! Computes daily and monthly mass balances, declared-AUF airspace burn, a 3-class contrast-only
//! leakage screen (duplicate tickets, unbilled commercial drops, stored-tare drift), and
//! `INV-STREAM-3` signed-residual monitoring (flagging negative-residual days and ≥ 3 consecutive
//! same-sign residual windows as monitor events — NEVER writing residuals as plugs!).

use crate::ids::SiteId;
use crate::ratio::{ArithError, Ratio, Rounding};
use crate::refusal::{RefCode, Refusal};
use crate::stream::parcels::{
    CommercialTreatment, PlacementRole, SourceClass, TicketScaleClass, TicketTareSource,
};
use crate::stream::{i128_str, ratio_to_decimal, sha256_prefixed};
use crate::time::Date;
use crate::units::{AufKind, MassUnit, SourceQuantity, UG_PER_LB, UG_PER_ST};
use crate::wording;
use crate::{CoreError, CoreResult};
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::exact::Decimal;
use fwaste_wire::noclaim::NoClaimFlags;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;

mod replay;
pub use replay::{
    TicketMonthAtCut, TicketMonthScope, read_received_ticket_month_at, read_ticket_month_at,
};

/// Maximum CSV input accepted by [`parse_ticket_month_csv`] (16 MiB).
pub const MAX_TICKET_CSV_BYTES: usize = 16 * 1024 * 1024;

/// Stored-tare drift threshold above a vehicle's monthly median baseline (`1,000 lb` in µg).
pub const TARE_DRIFT_THRESHOLD_UG: i128 = 1_000 * UG_PER_LB;

/// One scale-house ticket row entering the ticket-month quickstart (`IW-04`, `KA-WST-91`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TicketMonthRow {
    pub ticket_id: String,
    pub date: Date,
    pub timestamp_minute: u16,
    pub lane_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale_class: Option<TicketScaleClass>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tare_source: Option<TicketTareSource>,
    pub vehicle_id: String,
    pub account_token: String,
    pub source_class: SourceClass,
    pub commercial_treatment: CommercialTreatment,
    /// Role declared for the whole net load. Split or unclassified loads remain unresolved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement_role: Option<PlacementRole>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_id: Option<String>,
    pub gross_lb: Decimal,
    pub tare_lb: Decimal,
    pub net_lb: Decimal,
    /// Scale-reconciled placement/outbound mass attributed to this ticket in `lb` (admitted 0.1 lb quantum).
    pub placed_lb: Decimal,
    pub billed_usd: Decimal,
    pub price_line_count: u32,
}

/// Operational contrast-only leakage finding (`IW-04`, `KA-WST-91`; NEVER a billing determination!).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeakageFindingKind {
    DuplicateTicketBilling,
    UnbilledCommercialDrop,
    TareDriftUnderweight,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeakageFinding {
    pub kind: LeakageFindingKind,
    pub ticket_id: String,
    pub date: Date,
    pub vehicle_id: String,
    pub account_token: String,
    pub detail: String,
    pub contrast_note: String,
}

/// Monitor event raised by `INV-STREAM-3` (signed residuals are NEVER plugged!).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResidualMonitorKind {
    NegativeResidualDay,
    ConsecutiveSameSignRun,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResidualMonitorEvent {
    pub kind: ResidualMonitorKind,
    pub start_date: Date,
    pub end_date: Date,
    pub window_days: u32,
    #[serde(with = "i128_str")]
    pub total_residual_ug: i128,
    pub detail: String,
}

/// Daily mass-balance row (`scaled_in_ug - placed_out_ug == signed_residual_ug`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DailyMassBalance {
    pub date: Date,
    pub input_rows: u64,
    pub ticket_count: u64,
    #[serde(with = "i128_str")]
    pub scaled_in_ug: i128,
    #[serde(with = "i128_str")]
    pub placed_out_ug: i128,
    #[serde(with = "i128_str")]
    pub signed_residual_ug: i128,
    pub negative_residual_monitor: bool,
}

/// Complete output of the `IW-04` ticket-month quickstart (`BD-064`, `GATE-STREAM-04`, `KA-WST-91`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TicketMonthQuickstartReport {
    pub site_id: SiteId,
    pub month_label: String,
    /// Current deliveries including exact retries. Only distinct IDs enter mass and tare statistics.
    pub input_rows: u64,
    pub total_tickets: u64,
    pub selected_digest: String,
    pub auf_kind: AufKind,
    #[serde(with = "i128_str")]
    pub waste_in_ug: i128,
    #[serde(with = "i128_str")]
    pub adc_in_ug: i128,
    #[serde(with = "i128_str")]
    pub daily_cover_in_ug: i128,
    #[serde(with = "i128_str")]
    pub unclassified_in_ug: i128,
    pub auf_lo_st_per_cy: Decimal,
    pub auf_hi_st_per_cy: Decimal,
    #[serde(with = "i128_str")]
    pub total_scaled_in_ug: i128,
    #[serde(with = "i128_str")]
    pub total_placed_out_ug: i128,
    #[serde(with = "i128_str")]
    pub total_signed_residual_ug: i128,
    pub airspace_burn_cy_lo: Decimal,
    pub airspace_burn_cy_hi: Decimal,
    pub daily_balances: Vec<DailyMassBalance>,
    pub leakages: Vec<LeakageFinding>,
    pub monitor_events: Vec<ResidualMonitorEvent>,
    /// Strictly `NoClaimFlags::NONE` (`billing_determination_claim = false`, `waste_acceptance_determination = false`).
    pub no_claim: NoClaimFlags,
    pub report_digest: String,
}

/// The scale export is an unquoted, single-line dialect. Reject any header drift before interpreting a mass.
pub const TICKET_MONTH_HEADER: &str = "ticket_id,date,timestamp_minute,lane_id,scale_class,tare_source,vehicle_id,account_token,source_class,commercial_treatment,profile_id,gross_lb,tare_lb,net_lb,placed_lb,billed_usd,price_line_count";

fn quarantine(why: impl Into<String>) -> CoreError {
    Refusal::new(RefCode::Ref254, why).into()
}

fn conflict() -> CoreError {
    Refusal::new(
        RefCode::Ref532,
        "ticket ID repeated with different contents without a unique correction chain",
    )
    .into()
}

/// Split only up to the first excess field, even if the entire input consists of commas.
fn ticket_lines(
    csv_text: &str,
    dated: bool,
) -> CoreResult<(bool, impl Iterator<Item = (usize, &str)>)> {
    if csv_text.len() > MAX_TICKET_CSV_BYTES {
        return Err(quarantine("ticket month exceeds the 16 MiB limit"));
    }
    let mut lines = csv_text
        .lines()
        .enumerate()
        .filter(|(_, s)| !s.trim().is_empty());
    let (_, header) = lines
        .next()
        .ok_or_else(|| quarantine("empty ticket export"))?;
    let mut expected: Vec<_> = TICKET_MONTH_HEADER.split(',').collect();
    if dated {
        expected.extend(["site_id", "known_at", "corrects_known_at"]);
    }
    let columns: Vec<_> = header.splitn(expected.len() + 2, ',').collect();
    let with_role = columns.get(17) == Some(&"placement_role");
    if with_role {
        expected.insert(17, "placement_role");
    }
    if columns.len() != expected.len() {
        return Err(quarantine(
            "wrong ticket column count or missing correction metadata",
        ));
    }
    if columns[11..15] != expected[11..15] {
        return Err(Refusal::new(
            RefCode::Ref100,
            "expected gross_lb, tare_lb, net_lb and placed_lb in order",
        )
        .into());
    }
    if columns != expected || header.chars().any(char::is_control) {
        return Err(quarantine("unexpected ticket column names or order"));
    }
    Ok((with_role, lines))
}

fn fields<const N: usize>(
    line: &str,
    index: usize,
    with_role: bool,
) -> CoreResult<([&str; N], &str)> {
    let bad = || {
        quarantine(format!(
            "invalid field count, control character or quoting on row {}",
            index + 1
        ))
    };
    if line.contains('"') || line.chars().any(char::is_control) {
        return Err(bad());
    }
    let count = N + usize::from(with_role);
    let mut fields: Vec<_> = line.splitn(count + 1, ',').collect();
    if fields.len() != count || fields.iter().any(|s| *s != s.trim()) {
        return Err(bad());
    }
    let role = if with_role && N >= 17 {
        fields.remove(17)
    } else {
        ""
    };
    Ok((fields.try_into().map_err(|_| bad())?, role))
}

fn parse_row(f: &[&str; 17], index: usize, role: &str) -> CoreResult<TicketMonthRow> {
    let invalid = |key: &str| quarantine(format!("row {} has an invalid {key}", index + 1));
    let placement_role = match role {
        "" => None,
        "waste" => Some(PlacementRole::Waste),
        "adc" => Some(PlacementRole::Adc),
        "daily_cover" => Some(PlacementRole::DailyCover),
        _ => return Err(invalid("placement_role")),
    };
    let scale_class = match f[4] {
        "" => None,
        "certified_static" => Some(TicketScaleClass::CertifiedStatic),
        "in_motion_cleared" | "in_motion_uncleared" => Some(TicketScaleClass::InMotion {
            tol_ppm: 2_000,
            state_cleared: f[4] == "in_motion_cleared",
        }),
        "estimated" => Some(TicketScaleClass::Estimated),
        "volume_derived" => Some(TicketScaleClass::VolumeDerived),
        "unscaled" => Some(TicketScaleClass::Unscaled),
        _ => return Err(invalid("scale_class")),
    };
    let tare_source = match f[5] {
        "" => None,
        "weighed" => Some(TicketTareSource::Weighed),
        "stored_tare" => Some(TicketTareSource::StoredTare),
        "estimated" => Some(TicketTareSource::Estimated),
        _ => return Err(invalid("tare_source")),
    };
    let source_class = match f[8] {
        "residential" => SourceClass::Residential,
        "commercial" => SourceClass::Commercial,
        "roll_off" => SourceClass::RollOff,
        "industrial" => SourceClass::Industrial,
        "special" => SourceClass::Special,
        "cover_borrow" => SourceClass::CoverBorrow,
        _ => return Err(invalid("source_class")),
    };
    let commercial_treatment = match f[9] {
        "gate_fee_paid" => CommercialTreatment::GateFeePaid,
        "internal_transfer" => CommercialTreatment::InternalTransfer,
        "free_approved_adc" => CommercialTreatment::FreeApprovedAdc,
        "contract_service" => CommercialTreatment::ContractService,
        _ => return Err(invalid("commercial_treatment")),
    };
    let timestamp_minute = f[2]
        .parse::<u16>()
        .map_err(|_| invalid("timestamp_minute"))?;
    if timestamp_minute >= 1440 || !f[2].bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid("timestamp_minute"));
    }
    if !f[16].bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid("price_line_count"));
    }
    Ok(TicketMonthRow {
        ticket_id: f[0].into(),
        date: Date::parse(f[1]).map_err(|_| invalid("date"))?,
        timestamp_minute,
        lane_id: f[3].into(),
        scale_class,
        tare_source,
        vehicle_id: f[6].into(),
        account_token: f[7].into(),
        source_class,
        commercial_treatment,
        placement_role,
        profile_id: (!f[10].is_empty()).then(|| f[10].to_owned()),
        gross_lb: Decimal::parse(f[11]).map_err(|_| invalid("gross_lb"))?,
        tare_lb: Decimal::parse(f[12]).map_err(|_| invalid("tare_lb"))?,
        net_lb: Decimal::parse(f[13]).map_err(|_| invalid("net_lb"))?,
        placed_lb: Decimal::parse(f[14]).map_err(|_| invalid("placed_lb"))?,
        billed_usd: Decimal::parse(f[15]).map_err(|_| invalid("billed_usd"))?,
        price_line_count: f[16]
            .parse::<u32>()
            .map_err(|_| invalid("price_line_count"))?,
    })
}

/// Parse an undated batch. Use [read_ticket_month_at] for an as-known-at replay.
pub fn parse_ticket_month_csv(csv_text: &str) -> CoreResult<Vec<TicketMonthRow>> {
    let (with_role, lines) = ticket_lines(csv_text, false)?;
    let rows = lines
        .map(|(n, line)| {
            let (cells, role) = fields(line, n, with_role)?;
            parse_row(&cells, n, role)
        })
        .collect::<CoreResult<Vec<_>>>()?;
    if rows.is_empty() {
        return Err(quarantine("no tickets in export"));
    }
    Ok(rows)
}

/// Keep delivery multiplicity for duplicate findings, but count each scale observation once.
fn admissions(rows: &[TicketMonthRow]) -> CoreResult<Vec<(&TicketMonthRow, u64)>> {
    let mut by_id: BTreeMap<&str, (&TicketMonthRow, u64)> = BTreeMap::new();
    for row in rows {
        let (stored, count) = by_id.entry(&row.ticket_id).or_insert((row, 0));
        if *stored != row {
            return Err(conflict());
        }
        *count += 1;
    }
    let mut selected = by_id.into_values().collect::<Vec<_>>();
    selected.sort_unstable_by_key(|(r, _)| (r.date, r.timestamp_minute, r.ticket_id.as_str()));
    Ok(selected)
}
/// Run the `IW-04` ticket-month quickstart (`BD-064`, `GATE-STREAM-04`, `KA-WST-91`, `INV-STREAM-3`).
///
/// Resolve exact retries, then order by event date, minute and ID. Different IDs with the
/// same weighed signature are a contrast, never sufficient evidence to remove a load.
pub fn run_ticket_month_quickstart(
    site_id: SiteId,
    month_label: impl Into<String>,
    rows: &[TicketMonthRow],
    auf_lo_st_per_cy: Option<Decimal>,
    auf_hi_st_per_cy: Option<Decimal>,
    write_residual_as_plug: bool,
) -> CoreResult<TicketMonthQuickstartReport> {
    let month_label = month_label.into();
    let month =
        Date::parse(&format!("{month_label}-01")).map_err(|_| quarantine("expected YYYY-MM"))?;
    if rows.is_empty() {
        return Err(quarantine("no visible tickets for this month"));
    }
    if write_residual_as_plug {
        return Err(Refusal::new(
            RefCode::Ref108,
            "ticket-month quickstart refused plugging residuals to zero (INV-STREAM-3)",
        )
        .into());
    }
    let (Some(auf_lo_d), Some(auf_hi_d)) = (auf_lo_st_per_cy, auf_hi_st_per_cy) else {
        return Err(Refusal::new(
            RefCode::Ref906,
            "ticket-month airspace burn requires a declared AUF interval [lo, hi] in st/cy",
        )
        .into());
    };
    let auf_lo = Ratio::from_decimal(auf_lo_d)?;
    let auf_hi = Ratio::from_decimal(auf_hi_d)?;
    if auf_lo <= Ratio::ZERO || auf_lo > auf_hi {
        return Err(Refusal::new(
            RefCode::Ref906,
            "declared AUF in st/cy must satisfy 0 < lo <= hi",
        )
        .into());
    }

    let sorted_rows = admissions(rows)?;
    // Stream the canonical array so the parser's 16 MiB budget does not imply building
    // another JSON tree for every field of every ticket at once.
    let mut selected = Sha256::new();
    selected.update(b"[");
    for (i, observation) in sorted_rows.iter().enumerate() {
        if i != 0 {
            selected.update(b",");
        }
        selected.update(to_canonical_bytes(observation)?);
    }
    selected.update(b"]");
    let selected_digest = format!("sha256:{:x}", selected.finalize());

    struct DayAcc {
        input_rows: u64,
        count: u64,
        in_ug: i128,
        out_ug: i128,
    }
    let mut days: BTreeMap<Date, DayAcc> = BTreeMap::new();
    let mut total_scaled_in_ug: i128 = 0;
    let mut total_placed_out_ug: i128 = 0;
    let mut waste_in_ug = 0i128;
    let mut adc_in_ug = 0i128;
    let mut daily_cover_in_ug = 0i128;
    let mut unclassified_in_ug = 0i128;

    // Tracking structures for the 3 contrast-only leakage classes.
    let mut seen_signatures: BTreeMap<(&str, Date, u16, i128, i128), &str> = BTreeMap::new();
    let mut vehicle_tares_ug: BTreeMap<&str, Vec<i128>> = BTreeMap::new();
    let mut validated = Vec::with_capacity(sorted_rows.len());

    for &(row, deliveries) in &sorted_rows {
        if row.timestamp_minute >= 1440
            || (row.date.year(), row.date.month()) != (month.year(), month.month())
        {
            return Err(quarantine("ticket outside declared month or minute range"));
        }
        if row.ticket_id.trim().is_empty()
            || row.vehicle_id.trim().is_empty()
            || row.account_token.trim().is_empty()
        {
            return Err(quarantine(
                "ticket_id, vehicle_id, and account_token must not be empty",
            ));
        }
        // G-TICKET-1: missing scale class, tare source, or lane -> quarantine (FWASTE-REF-254).
        let (Some(scale), Some(tare)) = (row.scale_class, row.tare_source) else {
            return Err(quarantine("missing scale_class or tare_source"));
        };
        if row.lane_id.trim().is_empty() {
            return Err(quarantine("missing lane_id"));
        }
        if !scale.is_conservation_grade() || tare == TicketTareSource::Estimated {
            return Err(Refusal::new(
                RefCode::Ref109,
                "ticket needs an admitted scale and a weighed or stored tare",
            )
            .into());
        }
        // Boundary REF-808: unprofiled special waste propagates unchanged!
        if row.source_class == SourceClass::Special
            && row
                .profile_id
                .as_deref()
                .is_none_or(|p| p.trim().is_empty())
        {
            return Err(Refusal::new(
                RefCode::Ref808,
                "special-waste ticket lacks a profile on file",
            )
            .into());
        }

        let gross_ug = SourceQuantity::new(row.gross_lb, MassUnit::Lb)
            .custody()?
            .ug();
        let tare_ug = SourceQuantity::new(row.tare_lb, MassUnit::Lb)
            .custody()?
            .ug();
        let net_ug = SourceQuantity::new(row.net_lb, MassUnit::Lb)
            .custody()?
            .ug();
        let placed_ug = SourceQuantity::new(row.placed_lb, MassUnit::Lb)
            .custody()?
            .ug();
        if gross_ug < 0
            || tare_ug < 0
            || net_ug < 0
            || placed_ug < 0
            || gross_ug - tare_ug != net_ug
        {
            return Err(Refusal::new(
                RefCode::Ref146,
                "negative mass or gross minus tare differs from net",
            )
            .into());
        }

        vehicle_tares_ug
            .entry(row.vehicle_id.as_str())
            .or_default()
            .push(tare_ug);
        validated.push((row, deliveries, gross_ug, tare_ug, net_ug));

        let bucket = match row.placement_role {
            Some(PlacementRole::Waste) => &mut waste_in_ug,
            Some(PlacementRole::Adc) => &mut adc_in_ug,
            Some(PlacementRole::DailyCover) => &mut daily_cover_in_ug,
            None => &mut unclassified_in_ug,
        };
        *bucket = bucket.checked_add(net_ug).ok_or(ArithError::Overflow)?;
        total_scaled_in_ug = total_scaled_in_ug
            .checked_add(net_ug)
            .ok_or(ArithError::Overflow)?;
        total_placed_out_ug = total_placed_out_ug
            .checked_add(placed_ug)
            .ok_or(ArithError::Overflow)?;

        let entry = days.entry(row.date).or_insert(DayAcc {
            input_rows: 0,
            count: 0,
            in_ug: 0,
            out_ug: 0,
        });
        entry.input_rows += deliveries;
        entry.count += 1;
        entry.in_ug = entry
            .in_ug
            .checked_add(net_ug)
            .ok_or(ArithError::Overflow)?;
        entry.out_ug = entry
            .out_ug
            .checked_add(placed_ug)
            .ok_or(ArithError::Overflow)?;
    }

    // Compute per-vehicle median baseline tare (exact integer median).
    let mut vehicle_median_tare: BTreeMap<&str, i128> = BTreeMap::new();
    for (veh, mut tares) in vehicle_tares_ug {
        if tares.len() >= 3 {
            tares.sort_unstable();
            // Admitted 0.1 lb values are multiples of an even number of micrograms.
            let lower = tares[(tares.len() - 1) / 2];
            let upper = tares[tares.len() / 2];
            vehicle_median_tare.insert(veh, lower + (upper - lower) / 2);
        }
    }

    let contrast_note = "leakage claim (contrast) with no billing determination";
    // Verify our own contrast wording passes wording guards (`FWASTE-REF-496`).
    wording::check(contrast_note)?;

    let mut leakages: Vec<LeakageFinding> = Vec::new();
    for &(row, deliveries, gross_ug, tare_ug, net_ug) in &validated {
        // Class 1: DuplicateTicketBilling (repeated ticket_id OR identical vehicle/minute/gross/tare).
        let sig = (
            row.vehicle_id.as_str(),
            row.date,
            row.timestamp_minute,
            gross_ug,
            tare_ug,
        );
        let prev_sig = seen_signatures.insert(sig, row.ticket_id.as_str());
        if deliveries > 1 || prev_sig.is_some() {
            let reason = if deliveries > 1 {
                format!(
                    "duplicate ticket_id {} observed {} times",
                    row.ticket_id, deliveries
                )
            } else {
                format!(
                    "duplicate load signature matching {} (vehicle={}, date={}, min={}, gross={} lb)",
                    prev_sig.unwrap_or(""),
                    row.vehicle_id,
                    row.date,
                    row.timestamp_minute,
                    row.gross_lb
                )
            };
            leakages.push(LeakageFinding {
                kind: LeakageFindingKind::DuplicateTicketBilling,
                ticket_id: row.ticket_id.clone(),
                date: row.date,
                vehicle_id: row.vehicle_id.clone(),
                account_token: row.account_token.clone(),
                detail: reason,
                contrast_note: contrast_note.into(),
            });
        }

        // Class 2: UnbilledCommercialDrop (GateFeePaid with positive net mass but zero billing/price lines).
        let billed_r = Ratio::from_decimal(row.billed_usd)?;
        if row.commercial_treatment == CommercialTreatment::GateFeePaid
            && net_ug > 0
            && (row.price_line_count == 0 || billed_r <= Ratio::ZERO)
        {
            leakages.push(LeakageFinding {
                kind: LeakageFindingKind::UnbilledCommercialDrop,
                ticket_id: row.ticket_id.clone(),
                date: row.date,
                vehicle_id: row.vehicle_id.clone(),
                account_token: row.account_token.clone(),
                detail: format!(
                    "commercial gate-fee load ({} lb net) has price_line_count={} and billed_usd={}",
                    row.net_lb, row.price_line_count, row.billed_usd
                ),
                contrast_note: contrast_note.into(),
            });
        }

        // Class 3: TareDriftUnderweight (StoredTare > vehicle monthly median + 1,000 lb).
        if row.tare_source == Some(TicketTareSource::StoredTare)
            && let Some(&med_tare) = vehicle_median_tare.get(row.vehicle_id.as_str())
            && tare_ug - med_tare > TARE_DRIFT_THRESHOLD_UG
        {
            let excess_lb = (tare_ug - med_tare) / UG_PER_LB;
            leakages.push(LeakageFinding {
                kind: LeakageFindingKind::TareDriftUnderweight,
                ticket_id: row.ticket_id.clone(),
                date: row.date,
                vehicle_id: row.vehicle_id.clone(),
                account_token: row.account_token.clone(),
                detail: format!(
                    "stored tare ({} lb) exceeds vehicle {} baseline median by ~{excess_lb} lb (> 1,000 lb)",
                    row.tare_lb, row.vehicle_id
                ),
                contrast_note: contrast_note.into(),
            });
        }
    }

    // Build daily signed balances and detect INV-STREAM-3 monitor events:
    // (a) any negative-residual day (`signed_residual_ug < 0`);
    // (b) any >= 3 consecutive days with the same non-zero residual sign!
    let mut daily_balances = Vec::with_capacity(days.len());
    let mut monitor_events = Vec::new();
    let mut run_sign: i8 = 0;
    let mut run_start: Option<Date> = None;
    let mut run_end: Option<Date> = None;
    let mut run_len: u32 = 0;
    let mut run_sum_ug: i128 = 0;

    let flush_run = |sign: i8,
                     start: Option<Date>,
                     end: Option<Date>,
                     len: u32,
                     sum: i128,
                     events: &mut Vec<ResidualMonitorEvent>| {
        if sign != 0
            && len >= 3
            && let (Some(s), Some(e)) = (start, end)
        {
            events.push(ResidualMonitorEvent {
                kind: ResidualMonitorKind::ConsecutiveSameSignRun,
                start_date: s,
                end_date: e,
                window_days: len,
                total_residual_ug: sum,
                detail: format!(
                    "{len} consecutive days with {} signed residual ({sum} ug total; INV-STREAM-3 monitor)",
                    if sign > 0 { "positive" } else { "negative" }
                ),
            });
        }
    };

    for (date, acc) in days {
        let residual = acc
            .in_ug
            .checked_sub(acc.out_ug)
            .ok_or(ArithError::Overflow)?;
        let neg_flag = residual < 0;
        if neg_flag {
            monitor_events.push(ResidualMonitorEvent {
                kind: ResidualMonitorKind::NegativeResidualDay,
                start_date: date,
                end_date: date,
                window_days: 1,
                total_residual_ug: residual,
                detail: format!("negative daily mass residual of {residual} ug on {date}"),
            });
        }

        let sign: i8 = if residual > 0 {
            1
        } else if residual < 0 {
            -1
        } else {
            0
        };
        if sign != 0
            && sign == run_sign
            && run_end.is_some_and(|last| date.days_since_epoch() - last.days_since_epoch() == 1)
        {
            run_end = Some(date);
            run_len += 1;
            run_sum_ug = run_sum_ug
                .checked_add(residual)
                .ok_or(ArithError::Overflow)?;
        } else {
            flush_run(
                run_sign,
                run_start,
                run_end,
                run_len,
                run_sum_ug,
                &mut monitor_events,
            );
            run_sign = sign;
            if sign != 0 {
                run_start = Some(date);
                run_end = Some(date);
                run_len = 1;
                run_sum_ug = residual;
            } else {
                run_start = None;
                run_end = None;
                run_len = 0;
                run_sum_ug = 0;
            }
        }

        daily_balances.push(DailyMassBalance {
            date,
            input_rows: acc.input_rows,
            ticket_count: acc.count,
            scaled_in_ug: acc.in_ug,
            placed_out_ug: acc.out_ug,
            signed_residual_ug: residual,
            negative_residual_monitor: neg_flag,
        });
    }
    flush_run(
        run_sign,
        run_start,
        run_end,
        run_len,
        run_sum_ug,
        &mut monitor_events,
    );

    let total_signed_residual_ug = total_scaled_in_ug
        .checked_sub(total_placed_out_ug)
        .ok_or(ArithError::Overflow)?;

    // Screen inbound mass, never credit a plug, cover or settlement. Unknown roles may
    // contribute anywhere from none to all of their mass to the waste numerator.
    let known_st = Ratio::new(waste_in_ug, UG_PER_ST)?;
    let possible_st = Ratio::new(
        waste_in_ug
            .checked_add(unclassified_in_ug)
            .ok_or(ArithError::Overflow)?,
        UG_PER_ST,
    )?;
    let burn_lo = ratio_to_decimal(known_st.checked_div(auf_hi)?, 2, Rounding::Floor)?;
    let burn_hi = ratio_to_decimal(possible_st.checked_div(auf_lo)?, 2, Rounding::Ceiling)?;

    let payload = serde_json::json!({
        "site_id": site_id,
        "month_label": month_label,
        "input_rows":rows.len() as u64,
        "selected_digest":selected_digest,
        "auf_kind": AufKind::WasteOnly,
        "waste_in_ug": waste_in_ug.to_string(),
        "adc_in_ug": adc_in_ug.to_string(),
        "daily_cover_in_ug": daily_cover_in_ug.to_string(),
        "unclassified_in_ug": unclassified_in_ug.to_string(),
        "auf_lo_st_per_cy":auf_lo_d,
        "auf_hi_st_per_cy":auf_hi_d,
        "no_claim":NoClaimFlags::NONE,
        "total_tickets": sorted_rows.len() as u64,
        "total_scaled_in_ug": total_scaled_in_ug.to_string(),
        "total_placed_out_ug": total_placed_out_ug.to_string(),
        "total_signed_residual_ug": total_signed_residual_ug.to_string(),
        "airspace_burn_cy_lo": burn_lo,
        "airspace_burn_cy_hi": burn_hi,
        "daily_balances": daily_balances,
        "leakages": leakages,
        "monitor_events": monitor_events,
    });
    let report_digest = sha256_prefixed(&to_canonical_bytes(&payload)?);

    Ok(TicketMonthQuickstartReport {
        site_id,
        month_label,
        input_rows: rows.len() as u64,
        selected_digest,
        auf_kind: AufKind::WasteOnly,
        waste_in_ug,
        adc_in_ug,
        daily_cover_in_ug,
        unclassified_in_ug,
        auf_lo_st_per_cy: auf_lo_d,
        auf_hi_st_per_cy: auf_hi_d,
        total_tickets: sorted_rows.len() as u64,
        total_scaled_in_ug,
        total_placed_out_ug,
        total_signed_residual_ug,
        airspace_burn_cy_lo: burn_lo,
        airspace_burn_cy_hi: burn_hi,
        daily_balances,
        leakages,
        monitor_events,
        no_claim: NoClaimFlags::NONE,
        report_digest,
    })
}

/// Construct the canonical **200-ticket `KA-WST-91` / `GATE-STREAM-04` fixture**:
/// 20 operating days × 10 tickets/day with **3 planted leakages** (1 duplicate ticket, 1 unbilled
/// commercial drop, 1 stored-tare drift) and **1 negative-residual day** (day 14).
pub fn canonical_ka_wst_91_200_ticket_fixture() -> CoreResult<Vec<TicketMonthRow>> {
    let mut rows = Vec::with_capacity(200);
    let mut seq: u32 = 1;
    for day in 1u8..=20u8 {
        let date = Date::new(2027, 3, day)?;
        for slot in 0u16..10u16 {
            let veh_num = (slot % 5) + 1;
            let acct_num = (slot % 6) + 1;
            let base_tare_lb: i128 = 28_000 + i128::from(veh_num) * 1_000;
            let base_net_lb: i128 = 18_000 + i128::from(slot) * 500;
            let mut tare_lb = base_tare_lb;
            let mut net_lb = base_net_lb;
            let mut placed_lb = base_net_lb;
            let mut tare_source = TicketTareSource::Weighed;
            let mut price_line_count: u32 = 1;
            let mut billed_cents: i128 = (base_net_lb * 55) / 20; // ~$55/st
            let mut ticket_id = format!("T-202703-{seq:04}");
            let mut minute = 420 + slot * 35;

            // Planted leakage #1: Duplicate ticket on day 5, slot 4 (duplicates slot 3!).
            if day == 5 && slot == 4 {
                let prev = rows.last().expect("slot 3 exists");
                let mut dup: TicketMonthRow = Clone::clone(prev);
                // Distinct ticket_id wouldn't be needed if ticket_id itself repeats, test exact duplicate ID!
                dup.ticket_id = prev.ticket_id.clone();
                rows.push(dup);
                seq += 1;
                continue;
            }

            // Planted leakage #2: Unbilled commercial drop on day 11, slot 2.
            if day == 11 && slot == 2 {
                price_line_count = 0;
                billed_cents = 0;
            }

            // Planted leakage #3: Stored-tare drift (+2,500 lb) on day 16, slot 7.
            if day == 16 && slot == 7 {
                tare_source = TicketTareSource::StoredTare;
                tare_lb = base_tare_lb + 2_500;
                net_lb = base_net_lb - 2_500;
                placed_lb = net_lb;
                billed_cents = (net_lb * 55) / 20;
            }

            // Planted negative-residual day: day 14, slot 9 has placed_lb > net_lb by 4,000 lb.
            if day == 14 && slot == 9 {
                placed_lb = net_lb + 4_000;
            }

            let gross_lb = tare_lb + net_lb;
            // Keep ticket_id / minute clean for non-duplicate rows.
            let _ = (&mut ticket_id, &mut minute);
            rows.push(TicketMonthRow {
                ticket_id,
                date,
                timestamp_minute: minute,
                lane_id: format!("LANE-{}", (slot % 2) + 1),
                scale_class: Some(TicketScaleClass::CertifiedStatic),
                tare_source: Some(tare_source),
                vehicle_id: format!("VEH-{veh_num:02}"),
                account_token: format!("acct:comm-{acct_num:02}"),
                source_class: SourceClass::Commercial,
                commercial_treatment: CommercialTreatment::GateFeePaid,
                placement_role: Some(PlacementRole::Waste),
                profile_id: None,
                gross_lb: Decimal::new(gross_lb * 10, 1)?,
                tare_lb: Decimal::new(tare_lb * 10, 1)?,
                net_lb: Decimal::new(net_lb * 10, 1)?,
                placed_lb: Decimal::new(placed_lb * 10, 1)?,
                billed_usd: Decimal::new(billed_cents, 2)?,
                price_line_count,
            });
            seq += 1;
        }
    }
    Ok(rows)
}
