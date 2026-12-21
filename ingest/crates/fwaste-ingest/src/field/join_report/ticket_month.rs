//! Ticket-only preflight for BD-064. A successful calculation is not a ticket-to-route
//! join, a weighed allocation to accounts, or evidence of a financial improvement.

use super::{DecisionClassId, UnsupportedDecision};
use crate::field::connector::{DropRead, ExportKind, TenantCompartment};
use crate::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use fwaste_core::CoreError;
use fwaste_core::claim::{EvidenceClass, MethodFlag};
use fwaste_core::stream::quickstart::{
    MAX_TICKET_CSV_BYTES, TicketMonthAtCut, TicketMonthScope, read_received_ticket_month_at,
    read_ticket_month_at,
};
use fwaste_core::time::TxTime;
use fwaste_wire::canonical::canonical_digest;
use fwaste_wire::envelope::World;
use fwaste_wire::noclaim::NoClaimFlags;
use serde::Serialize;

/// The signed approval binds the collector's map, including the AUF band, site, month
/// and reporter. A map is not a grant. It cannot authorize a read on its own.
pub fn ticket_schema_map(scope: &TicketMonthScope) -> IngestResult<String> {
    canonical_digest(&("fwaste.ticket_month.scale.v1", scope))
        .map_err(|_| quarantine("invalid ticket scope"))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Collection {
    tenant_id: String,
    drop_id: String,
    receipt_digest: String,
    approved_digest: String,
    #[serde(with = "crate::compile::tx_time_rfc3339")]
    valid_until: TxTime,
}

/// Built from a sealed core reading. The source stays with all daily discrepancies,
/// contrast evidence and signed totals. No empty stand-ins for absent joined tables.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TicketPreflight {
    world: World,
    reading: TicketMonthAtCut,
    collection: Option<Collection>,
    supportable: [DecisionClassId; 1],
    unsupported: [UnsupportedDecision; 3],
    validates_financial_lift: bool,
    no_claim: NoClaimFlags,
}

impl TicketPreflight {
    pub fn reading(&self) -> &TicketMonthAtCut {
        &self.reading
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    pub fn digest(&self) -> IngestResult<String> {
        canonical_digest(self).map_err(|_| quarantine("cannot encode ticket preflight"))
    }
}

fn preflight(reading: TicketMonthAtCut, collection: Option<Collection>) -> TicketPreflight {
    use DecisionClassId::{
        AccountLevelWeighedProfitability, CellAirspaceBurn, RouteLevelLeakageContrast,
        TicketMonthMassBalance,
    };
    TicketPreflight {
        world: if collection.is_some() {
            World::Shadow
        } else {
            World::Sim
        },
        reading,
        collection,
        supportable: [TicketMonthMassBalance],
        unsupported: [
            UnsupportedDecision {
                decision: CellAirspaceBurn,
                reason: "Ticket volumes are scenarios. Cell placements and surveys are absent."
                    .into(),
            },
            UnsupportedDecision {
                decision: RouteLevelLeakageContrast,
                reason: "No ticket to route or invoice reconciliation.".into(),
            },
            UnsupportedDecision {
                decision: AccountLevelWeighedProfitability,
                reason: "An account token does not allocate weighed mass or establish costs."
                    .into(),
            },
        ],
        validates_financial_lift: false,
        no_claim: NoClaimFlags::NONE,
    }
}

fn quarantine(reason: &str) -> IngestError {
    IngestRefusal::new(codes::REF_QUARANTINED, reason).into()
}

fn from_core(error: CoreError) -> IngestError {
    match error {
        CoreError::Refused(r) => {
            let mut refusal = IngestRefusal::new(r.code.number(), r.cause);
            refusal.evidence = r.evidence;
            refusal.args = r.args;
            refusal.into()
        }
        CoreError::Arith(_) | CoreError::Invalid(_) => {
            quarantine("ticket arithmetic or encoding failed")
        }
    }
}

fn text(bytes: &[u8]) -> IngestResult<&str> {
    if bytes.len() > MAX_TICKET_CSV_BYTES {
        return Err(quarantine("ticket input exceeds 16 MiB"));
    }
    std::str::from_utf8(bytes).map_err(|_| quarantine("ticket input requires UTF-8"))
}

/// Sim has no path to a tenant compartment or a reported evidence class.
pub fn synthetic_tickets(
    bytes: &[u8],
    scope: TicketMonthScope,
    as_of: TxTime,
) -> IngestResult<TicketPreflight> {
    if !matches!(scope.source, EvidenceClass::Synthetic { .. }) {
        return Err(quarantine("synthetic replay requires a simulation world"));
    }
    let reading = read_ticket_month_at(text(bytes)?, scope, as_of).map_err(from_core)?;
    Ok(preflight(reading, None))
}

/// For the tenant's non-agent collector. The caller supplies the externally reviewed
/// approval and trusted clocks. None of the approval data is taken from the CSV.
pub fn reported_tickets(
    compartment: &TenantCompartment,
    access: DropRead<'_>,
    scope: TicketMonthScope,
    bytes: &[u8],
) -> IngestResult<TicketPreflight> {
    let drop = compartment.verify_bytes(access, bytes)?;
    let map = ticket_schema_map(&scope)?;
    if drop.kind != ExportKind::ScaleHouseTickets
        || drop.schema_map.as_deref() != Some(map.as_str())
        || !matches!(
            scope.source,
            EvidenceClass::Reported {
                method: MethodFlag::Scales,
                ..
            }
        )
    {
        return Err(quarantine("expected the approved scale export and scope"));
    }
    let reading = read_received_ticket_month_at(text(bytes)?, scope, access.as_of, drop.received)
        .map_err(from_core)?;
    Ok(preflight(
        reading,
        Some(Collection {
            tenant_id: drop.tenant_id.clone(),
            drop_id: drop.drop_id.clone(),
            receipt_digest: drop.receipt_digest.clone(),
            approved_digest: access.approved_digest.into(),
            valid_until: access.valid_until,
        }),
    ))
}
