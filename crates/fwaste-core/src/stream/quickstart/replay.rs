//! Time-aware ticket exports. A correction names its immediate predecessor.
//! Input order never supplies a revision number.
use super::{
    TicketMonthQuickstartReport, TicketMonthRow, conflict, fields, parse_row, quarantine,
    run_ticket_month_quickstart, ticket_lines,
};
use crate::CoreResult;
use crate::claim::{EvidenceClass, MethodFlag};
use crate::ids::SiteId;
use crate::time::{Date, TxTime};
use fwaste_wire::canonical::canonical_digest;
use fwaste_wire::exact::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Units are part of the field names. The source class travels with the computation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TicketMonthScope {
    pub site_id: SiteId,
    pub month: String,
    pub source: EvidenceClass,
    pub auf_lo_st_per_cy: Option<Decimal>,
    pub auf_hi_st_per_cy: Option<Decimal>,
}

/// Constructed only by the reader. Consumers cannot replace the source class or report
/// on a previously admitted reading. No post-cut row count or raw input digest leaks through.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TicketMonthAtCut {
    scope: TicketMonthScope,
    #[serde(with = "crate::stream::tx_time_str")]
    as_of: TxTime,
    visible_rows: u64,
    corrections_applied: u64,
    visible_digest: String,
    report: TicketMonthQuickstartReport,
    replay_digest: String,
}

impl TicketMonthAtCut {
    pub fn report(&self) -> &TicketMonthQuickstartReport {
        &self.report
    }
    pub fn source(&self) -> &EvidenceClass {
        &self.scope.source
    }
    pub fn as_of(&self) -> TxTime {
        self.as_of
    }
    pub fn visible_rows(&self) -> u64 {
        self.visible_rows
    }
    pub fn corrections_applied(&self) -> u64 {
        self.corrections_applied
    }
    pub fn replay_digest(&self) -> &str {
        &self.replay_digest
    }
}

struct Version {
    row: TicketMonthRow,
    replaces: Option<TxTime>,
    deliveries: usize,
}

fn clock(text: &str) -> CoreResult<TxTime> {
    TxTime::parse(text).map_err(|_| quarantine("invalid UTC ticket revision clock"))
}

/// Read the 17 scale-house fields, optional placement_role, then site_id, known_at, corrects_known_at.
/// Event minutes in this dialect are UTC. Retain the newest visible version of each ID,
/// preserving its delivery count for the duplicate contrast. Ties must agree exactly.
pub fn read_ticket_month_at(
    csv_text: &str,
    scope: TicketMonthScope,
    as_of: TxTime,
) -> CoreResult<TicketMonthAtCut> {
    read_at(csv_text, scope, as_of, None)
}

/// A frozen field drop cannot gain observations as its replay date advances. Validate
/// even the clocks after the cut against the receipt. Never backdate the file itself.
pub fn read_received_ticket_month_at(
    csv_text: &str,
    scope: TicketMonthScope,
    as_of: TxTime,
    received: TxTime,
) -> CoreResult<TicketMonthAtCut> {
    if received > as_of {
        return Err(quarantine(
            "ticket file was not received by the requested cut",
        ));
    }
    read_at(csv_text, scope, as_of, Some(received))
}

fn read_at(
    csv_text: &str,
    scope: TicketMonthScope,
    as_of: TxTime,
    received: Option<TxTime>,
) -> CoreResult<TicketMonthAtCut> {
    if !matches!(
        scope.source,
        EvidenceClass::Synthetic { .. }
            | EvidenceClass::Reported {
                method: MethodFlag::Scales,
                ..
            }
    ) {
        return Err(quarantine("expected a synthetic world or a scale report"));
    }
    let month =
        Date::parse(&format!("{}-01", scope.month)).map_err(|_| quarantine("expected YYYY-MM"))?;
    let mut by_id: BTreeMap<&str, BTreeMap<TxTime, Version>> = BTreeMap::new();
    let mut visible_rows = 0u64;
    let (with_role, lines) = ticket_lines(csv_text, true)?;
    for (n, line) in lines {
        let (f, role) = fields::<20>(line, n, with_role)?;
        let known = clock(f[18])?;
        if received.is_some_and(|receipt| known > receipt) {
            return Err(quarantine("a revision postdates its file receipt"));
        }
        if known > as_of {
            continue;
        }
        if f[17] != scope.site_id.as_str() {
            return Err(quarantine("ticket outside declared site"));
        }
        let row = parse_row(
            f.first_chunk::<17>()
                .ok_or_else(|| quarantine("short ticket row"))?,
            n,
            role,
        )?;
        let event_seconds =
            row.date.days_since_epoch() * 86_400 + i64::from(row.timestamp_minute) * 60;
        if event_seconds > known.unix_seconds()
            || (row.date.year(), row.date.month()) != (month.year(), month.month())
        {
            return Err(quarantine(
                "ticket precedes its event or falls outside the declared month",
            ));
        }
        let replaces = (!f[19].is_empty()).then(|| clock(f[19])).transpose()?;
        let versions = by_id.entry(f[0]).or_default();
        if let Some(previous) = versions.get_mut(&known) {
            if previous.row != row || previous.replaces != replaces {
                return Err(conflict());
            }
            previous.deliveries += 1;
        } else {
            versions.insert(
                known,
                Version {
                    row,
                    replaces,
                    deliveries: 1,
                },
            );
        }
        visible_rows += 1;
    }
    let mut versions = Vec::new();
    let mut active = Vec::new();
    for history in by_id.into_values() {
        let mut last = None;
        for (known, version) in &history {
            if version.replaces != last {
                return Err(conflict());
            }
            versions.push(canonical_digest(&(
                known.unix_seconds(),
                version.replaces.map(|t| t.unix_seconds()),
                version.deliveries,
                &version.row,
            ))?);
            last = Some(*known);
        }
        if let Some((_, head)) = history.into_iter().next_back() {
            active.extend(std::iter::repeat_n(head.row, head.deliveries));
        }
    }
    let visible_digest = canonical_digest(&versions)?;
    let report = run_ticket_month_quickstart(
        scope.site_id.clone(),
        &scope.month,
        &active,
        scope.auf_lo_st_per_cy,
        scope.auf_hi_st_per_cy,
        false,
    )?;
    let corrections_applied = versions.len() as u64 - report.total_tickets;
    let replay_digest = canonical_digest(&(
        "fwaste.ticket_month.v1",
        &scope,
        as_of.unix_seconds(),
        visible_rows,
        corrections_applied,
        &visible_digest,
        &report.report_digest,
    ))?;
    Ok(TicketMonthAtCut {
        scope,
        as_of,
        visible_rows,
        corrections_applied,
        visible_digest,
        report,
        replay_digest,
    })
}
