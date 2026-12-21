//! Operator-data feasibility `JoinReport`, decision-specific `DecisionDataContract`,
//! ticket-month first useful result, and `KILL-WEDGE-DATA` M1 disposition (`BD-136`,
//! `GATE-FIELD-02` M1 checkpoint, Review R06, `ADR-FIELD-02`, `ADR-FIELD-05`, `INV-FIELD-4`).
//!
//! Guarantees:
//! - **Strictly read-only (`INV-FIELD-1`, `INV-P3`):** Pure computation over consented sample
//!   records; zero write handles anywhere in this module.
//! - **Real join multiplicities (`ADR-FIELD-02`):** Models `TicketToRoute`, `RouteToInvoice`,
//!   and `TicketToCell` honestly as `OneToOne`, `OneToMany`, `ManyToOne`, or `ManyToMany` with
//!   exact coverage %, ambiguity %, missingness claims, and reconciliation residuals.
//! - **`INV-FIELD-4` (Review R06):** A many-to-many / shared-load join NEVER manufactures a
//!   per-account point mass without an individually weighed disposition. Shared-load accounts
//!   remain explicit `IntervalClaim` bounds `[lo_tons, hi_tons]`; requesting a point mass on an
//!   interval-only account refuses with `FWASTE-REF-230` (exit 3).
//! - **Tenant wall (`INV-FIELD-2`, `FWASTE-REF-705`):** Any cross-tenant record inside a sample
//!   bundle is refused immediately with `FWASTE-REF-705` (exit 7, `block and audit`).
//! - **Shadow study boundaries (`ADR-FIELD-03`):** Evaluating a leakage contrast or causal claim
//!   propagates `FWASTE-REF-444` and `FWASTE-REF-445` unchanged.
//! - **Two closing routes (`GATE-FIELD-02`):** Consented sample → `ContractEstablished`
//!   (`JoinReport` + `DecisionDataContract` + first useful result; `validates_financial_lift = false`);
//!   no consented sample by M1 → `KillWedgeDataFired(KillWedgeDataRecord)` (FL-1 Shadow deferred
//!   to M3; real-world claims narrow to synthetic + public).
//! - **Permutation invariance (`ADR-VER-03`):** Permuting the row order of `tickets`, `stops`,
//!   `invoices`, or `placements` yields a byte-identical canonical `JoinReport` and digest.

use crate::compile::ratio_to_decimal;
use crate::field::connector::{ShadowClaimKind, ShadowStudyDesign, check_shadow_study_boundary};
use crate::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use fwaste_core::ratio::{Ratio, Rounding};
use fwaste_core::time::Date;
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::exact::Decimal;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub mod mapped;
pub mod ticket_month;

/// The dated M1 decision in plan §56.1. The evaluation date may vary, the milestone cannot.
pub const M1_DEADLINE: &str = "2027-05-31";

fn sha256_prefixed(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

/// Maximum consented sample JSON size accepted by [`parse_consented_sample_json`] (16 MiB).
pub const MAX_SAMPLE_JSON_BYTES: usize = 16 * 1024 * 1024;

fn invalid_population(reason: &'static str) -> IngestError {
    IngestRefusal::new(codes::REF_QUARANTINED, reason).into()
}

/// Scale-house ticket record from a consented operator sample (`ADR-FIELD-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScaleTicketRecord {
    pub ticket_id: String,
    pub tenant_id: String,
    pub site_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vehicle_id: Option<String>,
    pub ticket_date: Date,
    /// Exact net mass in short tons (canonical decimal string on wire).
    pub net_tons: Decimal,
    /// Present ONLY when this ticket represents an individually weighed single-account load
    /// (e.g., dedicated roll-off box). Must be `None` for shared multi-account route loads!
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weighed_account_id: Option<String>,
    #[serde(default)]
    pub is_correction: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corrects_ticket_id: Option<String>,
}

/// Telematics / route stop record from a consented operator sample (`ADR-FIELD-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TelematicsStopRecord {
    pub stop_id: String,
    pub tenant_id: String,
    pub route_id: String,
    pub account_id: String,
    pub service_date: Date,
    pub lift_count: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimated_cy: Option<Decimal>,
}

/// Billing invoice line from a consented operator sample (`ADR-FIELD-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BillingInvoiceRecord {
    pub invoice_id: String,
    pub tenant_id: String,
    pub account_id: String,
    pub period_start: Date,
    pub period_end: Date,
    pub billed_lifts: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub billed_tons: Option<Decimal>,
    pub billed_usd: Decimal,
}

/// Landfill cell placement record linked to a scale ticket (`ADR-FIELD-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacementCellRecord {
    pub placement_id: String,
    pub tenant_id: String,
    pub ticket_id: String,
    pub site_id: String,
    pub cell_id: String,
    pub placed_tons: Decimal,
    pub placement_date: Date,
}

/// Consented, minimized operator sample bundle (`WP-18`, `ADR-FIELD-02`, Review R06).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConsentedSampleBundle {
    pub sample_id: String,
    pub tenant_id: String,
    pub consent_ref: String,
    pub sample_received_date: Date,
    pub month_label: String,
    pub tickets: Vec<ScaleTicketRecord>,
    pub stops: Vec<TelematicsStopRecord>,
    pub invoices: Vec<BillingInvoiceRecord>,
    pub placements: Vec<PlacementCellRecord>,
}

impl ConsentedSampleBundle {
    /// Validate bundle integrity and enforce `INV-FIELD-2` tenant compartment isolation
    /// (`FWASTE-REF-705` if any record belongs to a different tenant!).
    pub fn validate(&self) -> IngestResult<()> {
        if self.sample_id.trim().is_empty()
            || self.tenant_id.trim().is_empty()
            || self.month_label.trim().is_empty()
        {
            return Err(IngestError::Usage(
                "ConsentedSampleBundle sample_id, tenant_id, and month_label must not be empty"
                    .into(),
            ));
        }
        if self.consent_ref.trim().is_empty() {
            return Err(IngestRefusal::new(
                codes::REF_RIGHTS_DENIED,
                format!(
                    "sample {} for tenant {} lacks a recorded consent_ref (OPEN-FIELD-2 fail-closed)",
                    self.sample_id, self.tenant_id
                ),
            )
            .with_arg("<src>", &self.tenant_id)
            .with_arg("<u>", "field_sample_join_report")
            .into());
        }

        let month = Date::parse(&format!("{}-01", self.month_label))
            .map_err(|_| invalid_population("expected a YYYY-MM sample month"))?;
        let in_scope = |date: Date| {
            (date.year(), date.month()) == (month.year(), month.month())
                && date <= self.sample_received_date
        };
        let mut seen_tickets = BTreeMap::new();
        let mut replacements = BTreeMap::new();
        for t in &self.tickets {
            if t.tenant_id != self.tenant_id {
                return Err(cross_tenant_refusal(
                    &self.tenant_id,
                    &t.tenant_id,
                    &t.ticket_id,
                ));
            }
            if t.ticket_id.trim().is_empty() || t.site_id.trim().is_empty() {
                return Err(IngestError::Usage(
                    "ticket_id and site_id must not be empty".into(),
                ));
            }
            if seen_tickets.insert(t.ticket_id.as_str(), t).is_some() {
                return Err(IngestError::Usage(format!(
                    "duplicate ticket_id {:?} in sample {}",
                    t.ticket_id, self.sample_id
                )));
            }
            if !in_scope(t.ticket_date)
                || t.is_correction != t.corrects_ticket_id.is_some()
                || [&t.route_id, &t.vehicle_id, &t.weighed_account_id]
                    .iter()
                    .any(|s| s.as_deref().is_some_and(|id| id.trim().is_empty()))
            {
                return Err(invalid_population(
                    "ticket date, correction marker or identifier outside sample scope",
                ));
            }
            if let Some(parent) = t.corrects_ticket_id.as_deref()
                && replacements.insert(parent, t.ticket_id.as_str()).is_some()
            {
                return Err(
                    IngestRefusal::new(532, "two tickets replace the same observation").into(),
                );
            }
            if ratio_tons(t.net_tons)?.is_negative() {
                return Err(invalid_population(
                    "a replacement ticket is a full nonnegative mass",
                ));
            }
        }
        // A correction replaces one prior ticket. Walk forward from each original once.
        // A missing root or a cycle leaves unvisited rows, even in a disconnected chain.
        let mut visited = 0usize;
        for root in self.tickets.iter().filter(|t| !t.is_correction) {
            let mut current = root.ticket_id.as_str();
            visited += 1;
            while let Some(&child) = replacements.get(current) {
                if seen_tickets
                    .get(child)
                    .is_none_or(|t| t.site_id != root.site_id)
                {
                    return Err(invalid_population("correction crosses sites"));
                }
                visited += 1;
                current = child;
            }
        }
        if visited != self.tickets.len() {
            return Err(invalid_population(
                "ticket replacement chain is incomplete or cyclic",
            ));
        }

        let mut seen_stops = BTreeSet::new();
        for s in &self.stops {
            if s.tenant_id != self.tenant_id {
                return Err(cross_tenant_refusal(
                    &self.tenant_id,
                    &s.tenant_id,
                    &s.stop_id,
                ));
            }
            if s.stop_id.trim().is_empty()
                || s.route_id.trim().is_empty()
                || s.account_id.trim().is_empty()
            {
                return Err(IngestError::Usage(
                    "stop_id, route_id, and account_id must not be empty".into(),
                ));
            }
            if !in_scope(s.service_date) {
                return Err(invalid_population(
                    "service stop outside the received month",
                ));
            }
            if !seen_stops.insert(s.stop_id.as_str()) {
                return Err(IngestError::Usage(format!(
                    "duplicate stop_id {:?} in sample {}",
                    s.stop_id, self.sample_id
                )));
            }
        }

        let mut seen_invoices = BTreeSet::new();
        for inv in &self.invoices {
            if inv.tenant_id != self.tenant_id {
                return Err(cross_tenant_refusal(
                    &self.tenant_id,
                    &inv.tenant_id,
                    &inv.invoice_id,
                ));
            }
            if inv.invoice_id.trim().is_empty() || inv.account_id.trim().is_empty() {
                return Err(IngestError::Usage(
                    "invoice_id and account_id must not be empty".into(),
                ));
            }
            if inv.period_end < inv.period_start {
                return Err(IngestError::Usage(format!(
                    "invoice {} period_end ({}) precedes period_start ({})",
                    inv.invoice_id, inv.period_end, inv.period_start
                )));
            }
            if !seen_invoices.insert(inv.invoice_id.as_str()) {
                return Err(IngestError::Usage(format!(
                    "duplicate invoice_id {:?} in sample {}",
                    inv.invoice_id, self.sample_id
                )));
            }
        }

        let mut seen_placements = BTreeSet::new();
        for p in &self.placements {
            if p.tenant_id != self.tenant_id {
                return Err(cross_tenant_refusal(
                    &self.tenant_id,
                    &p.tenant_id,
                    &p.placement_id,
                ));
            }
            if p.placement_id.trim().is_empty()
                || p.ticket_id.trim().is_empty()
                || p.site_id.trim().is_empty()
                || p.cell_id.trim().is_empty()
            {
                return Err(IngestError::Usage(
                    "placement_id, ticket_id, site_id, and cell_id must not be empty".into(),
                ));
            }
            if !in_scope(p.placement_date)
                || seen_tickets
                    .get(p.ticket_id.as_str())
                    .is_some_and(|t| t.site_id != p.site_id)
            {
                return Err(invalid_population(
                    "placement outside the received month or conflicting ticket site",
                ));
            }
            if !seen_placements.insert(p.placement_id.as_str()) {
                return Err(IngestError::Usage(format!(
                    "duplicate placement_id {:?} in sample {}",
                    p.placement_id, self.sample_id
                )));
            }
            let pt = Ratio::from_decimal(p.placed_tons)
                .map_err(|e| IngestError::Usage(format!("invalid placed_tons: {e}")))?;
            if pt < Ratio::ZERO {
                return Err(IngestError::Usage(format!(
                    "placement {} has negative placed_tons {}",
                    p.placement_id, p.placed_tons
                )));
            }
        }
        Ok(())
    }
}

fn cross_tenant_refusal(expected_tenant: &str, found_tenant: &str, record_id: &str) -> IngestError {
    IngestRefusal::new(
        codes::REF_SHADOW_TO_TWIN_OR_TENANT,
        format!(
            "record {record_id} belongs to tenant {found_tenant:?} inside compartment {expected_tenant:?} \
             (ADR-FIELD-04, INV-FIELD-2)"
        ),
    )
    .with_evidence(format!(
        "expected_tenant={expected_tenant}, found_tenant={found_tenant}, record_id={record_id}"
    ))
    .into()
}

/// Strict parser for [`ConsentedSampleBundle`] JSON (fuzz-hardened: bounded size, UTF-8,
/// `deny_unknown_fields`, full tenant isolation check).
pub fn parse_consented_sample_json(bytes: &[u8]) -> IngestResult<ConsentedSampleBundle> {
    if bytes.is_empty() {
        return Err(IngestError::Usage(
            "consented sample JSON must not be empty".into(),
        ));
    }
    if bytes.len() > MAX_SAMPLE_JSON_BYTES {
        return Err(IngestError::Usage(format!(
            "consented sample JSON ({} bytes) exceeds limit ({MAX_SAMPLE_JSON_BYTES})",
            bytes.len()
        )));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|e| IngestError::Usage(format!("consented sample JSON is not UTF-8: {e}")))?;
    let bundle: ConsentedSampleBundle = serde_json::from_str(text)
        .map_err(|e| IngestError::Usage(format!("invalid consented sample JSON: {e}")))?;
    bundle.validate()?;
    Ok(bundle)
}

/// Parse a simple scale-house tickets CSV export into [`ScaleTicketRecord`] rows (fuzz-hardened).
///
/// Expected columns: `ticket_id,site_id,route_id,vehicle_id,ticket_date,net_tons,weighed_account_id`
pub fn parse_scale_tickets_csv(
    csv_text: &str,
    tenant_id: &str,
) -> IngestResult<Vec<ScaleTicketRecord>> {
    if tenant_id.trim().is_empty() {
        return Err(IngestError::Usage("tenant_id must not be empty".into()));
    }
    if csv_text.len() > MAX_SAMPLE_JSON_BYTES {
        return Err(invalid_population(
            "scale mapping exceeds the sample size bound",
        ));
    }
    let mut lines = csv_text.lines().filter(|l| !l.trim().is_empty());
    let header = lines
        .next()
        .ok_or_else(|| IngestError::Usage("scale tickets CSV is empty".into()))?;
    if header != "ticket_id,site_id,route_id,vehicle_id,ticket_date,net_tons,weighed_account_id" {
        return Err(invalid_population(
            "expected the exact mapped short-ton ticket columns",
        ));
    }

    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for line in lines {
        let fields: [&str; 7] = line
            .splitn(8, ',')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| invalid_population("wrong mapped ticket row width"))?;
        if fields[0].is_empty()
            || fields[1].is_empty()
            || line.contains('"')
            || line.chars().any(char::is_control)
            || fields.iter().any(|s| s.trim() != *s)
            || !seen.insert(fields[0])
        {
            return Err(invalid_population(
                "invalid fields or repeated ticket ID in mapped export",
            ));
        }
        let ticket_date =
            Date::parse(fields[4]).map_err(|_| invalid_population("invalid ticket date"))?;
        let net_tons = Decimal::parse(fields[5])
            .map_err(|_| invalid_population("invalid mapped short tons"))?;
        if ratio_tons(net_tons)? < Ratio::ZERO {
            return Err(invalid_population("negative mapped short tons"));
        }
        let opt = |s: &str| {
            if s.is_empty() {
                None
            } else {
                Some(s.to_string())
            }
        };
        out.push(ScaleTicketRecord {
            ticket_id: fields[0].to_string(),
            tenant_id: tenant_id.to_string(),
            site_id: fields[1].to_string(),
            route_id: opt(fields[2]),
            vehicle_id: opt(fields[3]),
            ticket_date,
            net_tons,
            weighed_account_id: opt(fields[6]),
            is_correction: false,
            corrects_ticket_id: None,
        });
    }
    if out.is_empty() {
        return Err(invalid_population(
            "mapped ticket input has no observations",
        ));
    }
    Ok(out)
}

/// Operational join edge analyzed by [`build_join_report`] (`ADR-FIELD-02`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JoinEdgeKind {
    TicketToRoute,
    RouteToInvoice,
    TicketToCell,
}

/// Observed relational multiplicity on a join edge (`ADR-FIELD-02`, Review R06).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JoinMultiplicity {
    Empty,
    OneToOne,
    OneToMany,
    ManyToOne,
    ManyToMany,
}

/// Coverage, multiplicity, and ambiguity measurements for one operational join edge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JoinEdgeMetrics {
    pub edge: JoinEdgeKind,
    pub left_total: u64,
    pub left_matched: u64,
    pub left_unmatched: u64,
    pub right_total: u64,
    pub right_matched: u64,
    pub right_unmatched: u64,
    /// Display percentage `left_matched / left_total * 100` (2 d.p. decimal string).
    pub coverage_pct: Decimal,
    pub multiplicity: JoinMultiplicity,
    pub max_fanout_left: u64,
    pub max_fanout_right: u64,
    /// Number of left records matching `> 1` distinct right targets (or accounts).
    pub ambiguous_left_count: u64,
    /// Display percentage `ambiguous_left_count / left_matched * 100` (2 d.p. decimal string).
    pub ambiguity_pct: Decimal,
}

/// Exact reconciliation residual between two operator export tables (`ADR-FIELD-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReconciliationResidual {
    pub name: String,
    pub unit: String,
    pub left_total: Decimal,
    pub right_total: Decimal,
    /// `left_total - right_total`.
    pub delta: Decimal,
    pub detail: String,
}

/// Per-account mass representation enforcing **`INV-FIELD-4`** (Review R06).
///
/// A shared multi-account load NEVER yields a point per-account mass; allocations stay explicit
/// intervals `[lo_tons, hi_tons]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AccountMassClaim {
    /// Account mass derived exclusively from individually weighed single-account loads.
    WeighedExact {
        account_id: String,
        exact_tons: Decimal,
        ticket_ids: Vec<String>,
    },
    /// Account participated in at least one shared multi-account load without per-account weighing;
    /// point mass is forbidden (`INV-FIELD-4`, `FWASTE-REF-230`).
    IntervalClaim {
        account_id: String,
        lo_tons: Decimal,
        hi_tons: Decimal,
        weighed_component_tons: Decimal,
        shared_load_pool_tons: Decimal,
        weighed_ticket_ids: Vec<String>,
        shared_ticket_ids: Vec<String>,
    },
}

impl AccountMassClaim {
    pub fn account_id(&self) -> &str {
        match self {
            Self::WeighedExact { account_id, .. } | Self::IntervalClaim { account_id, .. } => {
                account_id
            }
        }
    }

    pub const fn is_weighed_exact(&self) -> bool {
        matches!(self, Self::WeighedExact { .. })
    }
}

/// Decision class evaluated for supportability by a [`DecisionDataContract`] (`ADR-FIELD-02`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionClassId {
    TicketMonthMassBalance,
    CellAirspaceBurn,
    RouteLevelLeakageContrast,
    AccountLevelWeighedProfitability,
}

/// Reason a decision class is NOT supportable under the current sample (`ADR-FIELD-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnsupportedDecision {
    pub decision: DecisionClassId,
    pub reason: String,
}

/// Complete operator-data feasibility `JoinReport` (`ADR-FIELD-02`, Review R06, §32.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JoinReport {
    pub sample_id: String,
    pub tenant_id: String,
    pub month_label: String,
    /// All four keyed inputs, including replaced and unmatched rows, in identity order.
    pub sample_digest: String,
    pub joins: Vec<JoinEdgeMetrics>,
    pub missing_claims: Vec<String>,
    pub residuals: Vec<ReconciliationResidual>,
    pub account_mass_claims: Vec<AccountMassClaim>,
    pub supportable: Vec<DecisionClassId>,
    pub unsupported: Vec<UnsupportedDecision>,
    pub report_digest: String,
}

impl JoinReport {
    fn digest(&self) -> IngestResult<String> {
        let mut payload = serde_json::to_value(self)
            .map_err(|_| invalid_population("cannot encode field join report"))?;
        payload
            .as_object_mut()
            .ok_or_else(|| invalid_population("expected a field join report"))?
            .remove("report_digest");
        let data = to_canonical_bytes(&payload)
            .map_err(|_| invalid_population("invalid field join report"))?;
        Ok(sha256_prefixed(&data))
    }
}

/// First useful result emitted alongside the [`DecisionDataContract`] (`ADR-FIELD-02`, `ADR-FIELD-05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TicketMonthFirstResult {
    pub month_label: String,
    pub effective_ticket_count: u64,
    pub corrections_applied: u64,
    pub total_net_tons: Decimal,
    pub cell_placed_tons: Decimal,
    pub unplaced_residual_tons: Decimal,
    pub total_stop_lifts: u64,
    pub total_billed_lifts: u64,
    /// `total_stop_lifts - total_billed_lifts` (contrast-only screen; NEVER a billing determination!).
    pub contrast_only_lift_delta: i64,
    pub weighed_accounts_count: u64,
    pub interval_only_accounts_count: u64,
    /// Per ADR-FIELD-02: a positive feasibility answer validates mapping, NEVER financial lift.
    pub validates_financial_lift: bool,
}

/// Decision-specific data contract established from a consented sample (`BD-136`, Review R06).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecisionDataContract {
    pub contract_id: String,
    pub tenant_id: String,
    pub consent_ref: String,
    pub established_on: Date,
    pub supportable_decisions: Vec<DecisionClassId>,
    pub unsupported_decisions: Vec<UnsupportedDecision>,
    pub prohibited_inferences: Vec<String>,
    pub first_useful_result: TicketMonthFirstResult,
    pub contract_digest: String,
}

/// Contrast summary gated by [`check_shadow_study_boundary`] (`ADR-FIELD-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShadowContrastSummary {
    pub tenant_id: String,
    pub claim_kind: ShadowClaimKind,
    pub contrast_only_lift_delta: i64,
    pub note: String,
}

/// Recorded `KILL-WEDGE-DATA` disposition when no consented sample exists by M1 (`BD-136`, §52.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KillWedgeDataRecord {
    pub kill_id: String,
    pub triggered_on: Date,
    pub m1_deadline: Date,
    pub fl1_shadow_deferred_to: String,
    pub real_world_claims_scope: String,
    pub preserved_journeys: Vec<String>,
    pub withdrawn_claims: Vec<String>,
    pub disposition_digest: String,
}

/// Two M1 dispositions and the still-open case before the deadline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum GateField02Outcome {
    AwaitingSample {
        checkpoint_date: Date,
        m1_deadline: Date,
    },
    ContractEstablished {
        join_report: Box<JoinReport>,
        data_contract: Box<DecisionDataContract>,
    },
    KillWedgeDataFired(KillWedgeDataRecord),
}

fn meets_coverage(edge: &JoinEdgeMetrics, percent: u8) -> bool {
    edge.left_total > 0
        && u128::from(edge.left_matched) * 100 >= u128::from(edge.left_total) * u128::from(percent)
}

fn exact_pct(num: u64, den: u64) -> IngestResult<Decimal> {
    if den == 0 {
        return Decimal::new(0, 2).map_err(|e| IngestError::Usage(e.to_string()));
    }
    let r = Ratio::new(i128::from(num) * 100, i128::from(den))
        .map_err(|e| IngestError::Usage(e.to_string()))?;
    ratio_to_decimal(r, 2, Rounding::HalfEven)
}

fn classify_multiplicity(
    matched_pairs: u64,
    max_left_fanout: u64,
    max_right_fanout: u64,
) -> JoinMultiplicity {
    if matched_pairs == 0 {
        JoinMultiplicity::Empty
    } else if max_left_fanout <= 1 && max_right_fanout <= 1 {
        JoinMultiplicity::OneToOne
    } else if max_left_fanout > 1 && max_right_fanout <= 1 {
        JoinMultiplicity::OneToMany
    } else if max_left_fanout <= 1 && max_right_fanout > 1 {
        JoinMultiplicity::ManyToOne
    } else {
        JoinMultiplicity::ManyToMany
    }
}

fn ratio_tons(d: Decimal) -> IngestResult<Ratio> {
    Ratio::from_decimal(d).map_err(|e| IngestError::Usage(format!("decimal ratio error: {e}")))
}

fn decimal_tons(r: Ratio) -> IngestResult<Decimal> {
    // Six places is the customary display scale. Never narrow a weighed observation
    // or interval endpoint to make it fit that scale.
    for scale in 6..=Decimal::MAX_SCALE {
        let value = ratio_to_decimal(r, scale, Rounding::HalfEven)?;
        if ratio_tons(value)? == r {
            return Ok(value);
        }
    }
    Err(invalid_population("mass cannot be represented exactly"))
}

fn add_ratio(a: Ratio, b: Ratio) -> IngestResult<Ratio> {
    a.checked_add(b)
        .map_err(|e| IngestError::Usage(format!("ratio addition overflow: {e}")))
}

fn sub_ratio(a: Ratio, b: Ratio) -> IngestResult<Ratio> {
    a.checked_sub(b)
        .map_err(|e| IngestError::Usage(format!("ratio subtraction overflow: {e}")))
}

/// Compute a deterministic, permutation-invariant [`JoinReport`] and [`TicketMonthFirstResult`]
/// from a consented operator sample (`BD-136`, `ADR-FIELD-02`, `INV-FIELD-4`).
pub fn build_join_report(
    bundle: &ConsentedSampleBundle,
) -> IngestResult<(JoinReport, TicketMonthFirstResult)> {
    bundle.validate()?;

    // Sort inputs into deterministic BTreeMaps so row order NEVER affects output!
    let mut tickets_by_id: BTreeMap<&str, &ScaleTicketRecord> = BTreeMap::new();
    let mut superseded_ids: BTreeSet<&str> = BTreeSet::new();
    let mut corrections_applied = 0u64;
    for t in &bundle.tickets {
        tickets_by_id.insert(t.ticket_id.as_str(), t);
        if t.is_correction
            && let Some(orig) = &t.corrects_ticket_id
        {
            superseded_ids.insert(orig.as_str());
            corrections_applied += 1;
        }
    }
    let effective_tickets: Vec<&ScaleTicketRecord> = tickets_by_id
        .values()
        .copied()
        .filter(|t| !superseded_ids.contains(t.ticket_id.as_str()))
        .collect();

    let mut stops_by_id: BTreeMap<&str, &TelematicsStopRecord> = BTreeMap::new();
    for s in &bundle.stops {
        stops_by_id.insert(s.stop_id.as_str(), s);
    }
    let mut invoices_by_id: BTreeMap<&str, &BillingInvoiceRecord> = BTreeMap::new();
    for inv in &bundle.invoices {
        invoices_by_id.insert(inv.invoice_id.as_str(), inv);
    }
    let mut placements_by_id: BTreeMap<&str, &PlacementCellRecord> = BTreeMap::new();
    for p in &bundle.placements {
        placements_by_id.insert(p.placement_id.as_str(), p);
    }

    // ------------------------------------------------------------------------
    // Edge 1: TicketToRoute ((route_id, ticket_date) <-> (route_id, service_date))
    // ------------------------------------------------------------------------
    let mut stops_by_route_day: BTreeMap<(&str, Date), Vec<&TelematicsStopRecord>> =
        BTreeMap::new();
    for s in stops_by_id.values() {
        stops_by_route_day
            .entry((s.route_id.as_str(), s.service_date))
            .or_default()
            .push(s);
    }

    let mut t2r_left_matches: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut t2r_right_matches: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut ticket_accounts: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut missing_route_id_count = 0u64;
    let mut total_effective_tons = Ratio::ZERO;
    let mut route_matched_tons = Ratio::ZERO;

    for t in &effective_tickets {
        let tons = ratio_tons(t.net_tons)?;
        total_effective_tons = add_ratio(total_effective_tons, tons)?;
        if let Some(route) = t.route_id.as_deref() {
            if let Some(day_stops) = stops_by_route_day.get(&(route, t.ticket_date)) {
                route_matched_tons = add_ratio(route_matched_tons, tons)?;
                for s in day_stops {
                    t2r_left_matches
                        .entry(t.ticket_id.as_str())
                        .or_default()
                        .insert(s.stop_id.as_str());
                    t2r_right_matches
                        .entry(s.stop_id.as_str())
                        .or_default()
                        .insert(t.ticket_id.as_str());
                    ticket_accounts
                        .entry(t.ticket_id.as_str())
                        .or_default()
                        .insert(s.account_id.as_str());
                }
            }
        } else {
            missing_route_id_count += 1;
        }
    }

    let t2r_left_total = effective_tickets.len() as u64;
    let t2r_left_matched = t2r_left_matches.len() as u64;
    let t2r_right_total = stops_by_id.len() as u64;
    let t2r_right_matched = t2r_right_matches.len() as u64;
    let t2r_max_left = t2r_left_matches
        .values()
        .map(|s| s.len() as u64)
        .max()
        .unwrap_or(0);
    let t2r_max_right = t2r_right_matches
        .values()
        .map(|s| s.len() as u64)
        .max()
        .unwrap_or(0);
    // Ambiguous ticket = ticket linked to > 1 distinct account (multi-account load!)
    let t2r_ambiguous = effective_tickets
        .iter()
        .filter(|t| {
            ticket_accounts
                .get(t.ticket_id.as_str())
                .is_some_and(|accts| accts.len() > 1)
        })
        .count() as u64;
    let t2r_pairs: u64 = t2r_left_matches.values().map(|s| s.len() as u64).sum();

    let edge_t2r = JoinEdgeMetrics {
        edge: JoinEdgeKind::TicketToRoute,
        left_total: t2r_left_total,
        left_matched: t2r_left_matched,
        left_unmatched: t2r_left_total - t2r_left_matched,
        right_total: t2r_right_total,
        right_matched: t2r_right_matched,
        right_unmatched: t2r_right_total - t2r_right_matched,
        coverage_pct: exact_pct(t2r_left_matched, t2r_left_total)?,
        multiplicity: classify_multiplicity(t2r_pairs, t2r_max_left, t2r_max_right),
        max_fanout_left: t2r_max_left,
        max_fanout_right: t2r_max_right,
        ambiguous_left_count: t2r_ambiguous,
        ambiguity_pct: exact_pct(t2r_ambiguous, t2r_left_matched)?,
    };

    // ------------------------------------------------------------------------
    // Edge 2: RouteToInvoice (stop.account_id == inv.account_id && service_date in [start, end])
    // ------------------------------------------------------------------------
    let mut invoices_by_account: BTreeMap<&str, Vec<&BillingInvoiceRecord>> = BTreeMap::new();
    for inv in invoices_by_id.values() {
        invoices_by_account
            .entry(inv.account_id.as_str())
            .or_default()
            .push(inv);
    }

    let mut r2i_left_matches: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut r2i_right_matches: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for s in stops_by_id.values() {
        if let Some(acct_invs) = invoices_by_account.get(s.account_id.as_str()) {
            for inv in acct_invs {
                if s.service_date >= inv.period_start && s.service_date <= inv.period_end {
                    r2i_left_matches
                        .entry(s.stop_id.as_str())
                        .or_default()
                        .insert(inv.invoice_id.as_str());
                    r2i_right_matches
                        .entry(inv.invoice_id.as_str())
                        .or_default()
                        .insert(s.stop_id.as_str());
                }
            }
        }
    }

    let r2i_left_total = stops_by_id.len() as u64;
    let r2i_left_matched = r2i_left_matches.len() as u64;
    let r2i_right_total = invoices_by_id.len() as u64;
    let r2i_right_matched = r2i_right_matches.len() as u64;
    let r2i_max_left = r2i_left_matches
        .values()
        .map(|s| s.len() as u64)
        .max()
        .unwrap_or(0);
    let r2i_max_right = r2i_right_matches
        .values()
        .map(|s| s.len() as u64)
        .max()
        .unwrap_or(0);
    let r2i_ambiguous = r2i_left_matches.values().filter(|s| s.len() > 1).count() as u64;
    let r2i_pairs: u64 = r2i_left_matches.values().map(|s| s.len() as u64).sum();

    let edge_r2i = JoinEdgeMetrics {
        edge: JoinEdgeKind::RouteToInvoice,
        left_total: r2i_left_total,
        left_matched: r2i_left_matched,
        left_unmatched: r2i_left_total - r2i_left_matched,
        right_total: r2i_right_total,
        right_matched: r2i_right_matched,
        right_unmatched: r2i_right_total - r2i_right_matched,
        coverage_pct: exact_pct(r2i_left_matched, r2i_left_total)?,
        multiplicity: classify_multiplicity(r2i_pairs, r2i_max_left, r2i_max_right),
        max_fanout_left: r2i_max_left,
        max_fanout_right: r2i_max_right,
        ambiguous_left_count: r2i_ambiguous,
        ambiguity_pct: exact_pct(r2i_ambiguous, r2i_left_matched)?,
    };

    // ------------------------------------------------------------------------
    // Edge 3: TicketToCell (ticket_id <-> placement.ticket_id; split tickets are 1:N)
    // ------------------------------------------------------------------------
    let mut t2c_left_matches: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut t2c_right_matches: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let effective_ticket_ids: BTreeSet<&str> = effective_tickets
        .iter()
        .map(|t| t.ticket_id.as_str())
        .collect();
    let mut total_placed_tons = Ratio::ZERO;

    for p in placements_by_id.values() {
        total_placed_tons = add_ratio(total_placed_tons, ratio_tons(p.placed_tons)?)?;
        if effective_ticket_ids.contains(p.ticket_id.as_str()) {
            t2c_left_matches
                .entry(p.ticket_id.as_str())
                .or_default()
                .insert(p.placement_id.as_str());
            t2c_right_matches
                .entry(p.placement_id.as_str())
                .or_default()
                .insert(p.ticket_id.as_str());
        }
    }

    let t2c_left_total = effective_tickets.len() as u64;
    let t2c_left_matched = t2c_left_matches.len() as u64;
    let t2c_right_total = placements_by_id.len() as u64;
    let t2c_right_matched = t2c_right_matches.len() as u64;
    let t2c_max_left = t2c_left_matches
        .values()
        .map(|s| s.len() as u64)
        .max()
        .unwrap_or(0);
    let t2c_max_right = t2c_right_matches
        .values()
        .map(|s| s.len() as u64)
        .max()
        .unwrap_or(0);
    let t2c_ambiguous = t2c_left_matches.values().filter(|s| s.len() > 1).count() as u64;
    let t2c_pairs: u64 = t2c_left_matches.values().map(|s| s.len() as u64).sum();

    let edge_t2c = JoinEdgeMetrics {
        edge: JoinEdgeKind::TicketToCell,
        left_total: t2c_left_total,
        left_matched: t2c_left_matched,
        left_unmatched: t2c_left_total - t2c_left_matched,
        right_total: t2c_right_total,
        right_matched: t2c_right_matched,
        right_unmatched: t2c_right_total - t2c_right_matched,
        coverage_pct: exact_pct(t2c_left_matched, t2c_left_total)?,
        multiplicity: classify_multiplicity(t2c_pairs, t2c_max_left, t2c_max_right),
        max_fanout_left: t2c_max_left,
        max_fanout_right: t2c_max_right,
        ambiguous_left_count: t2c_ambiguous,
        ambiguity_pct: exact_pct(t2c_ambiguous, t2c_left_matched)?,
    };

    // ------------------------------------------------------------------------
    // Strict INV-FIELD-4 per-account mass claims (weighed exact vs interval-only)
    // ------------------------------------------------------------------------
    struct AccountAccum {
        weighed_tons: Ratio,
        shared_pool_tons: Ratio,
        weighed_tickets: BTreeSet<String>,
        shared_tickets: BTreeSet<String>,
    }
    let mut acct_map: BTreeMap<String, AccountAccum> = BTreeMap::new();

    for t in &effective_tickets {
        let tons = ratio_tons(t.net_tons)?;
        let linked_accts = ticket_accounts.get(t.ticket_id.as_str());
        let distinct_stop_accts: BTreeSet<&str> = linked_accts.cloned().unwrap_or_default();

        // A ticket is an individually weighed disposition for account `a` ONLY when
        // `weighed_account_id == Some(a)` AND no other distinct account rode on that load!
        if let Some(wa) = t.weighed_account_id.as_deref() {
            let only_this_acct = distinct_stop_accts.is_empty()
                || (distinct_stop_accts.len() == 1 && distinct_stop_accts.contains(wa));
            if only_this_acct {
                let acc = acct_map
                    .entry(wa.to_string())
                    .or_insert_with(|| AccountAccum {
                        weighed_tons: Ratio::ZERO,
                        shared_pool_tons: Ratio::ZERO,
                        weighed_tickets: BTreeSet::new(),
                        shared_tickets: BTreeSet::new(),
                    });
                acc.weighed_tons = add_ratio(acc.weighed_tons, tons)?;
                acc.weighed_tickets.insert(t.ticket_id.clone());
                continue;
            }
        }

        // Otherwise every account linked on this load gets an interval upper-bound contribution
        // (`[0, ticket.net_tons]`): NEVER divide load mass by account count!
        let mut all_shared_accts = distinct_stop_accts;
        if let Some(wa) = t.weighed_account_id.as_deref() {
            all_shared_accts.insert(wa);
        }
        for acct in all_shared_accts {
            let acc = acct_map
                .entry(acct.to_string())
                .or_insert_with(|| AccountAccum {
                    weighed_tons: Ratio::ZERO,
                    shared_pool_tons: Ratio::ZERO,
                    weighed_tickets: BTreeSet::new(),
                    shared_tickets: BTreeSet::new(),
                });
            acc.shared_pool_tons = add_ratio(acc.shared_pool_tons, tons)?;
            acc.shared_tickets.insert(t.ticket_id.clone());
        }
    }

    let mut account_mass_claims = Vec::with_capacity(acct_map.len());
    let mut weighed_accounts_count = 0u64;
    let mut interval_only_accounts_count = 0u64;
    for (account_id, acc) in acct_map {
        if acc.shared_tickets.is_empty() && !acc.weighed_tickets.is_empty() {
            weighed_accounts_count += 1;
            account_mass_claims.push(AccountMassClaim::WeighedExact {
                account_id,
                exact_tons: decimal_tons(acc.weighed_tons)?,
                ticket_ids: acc.weighed_tickets.into_iter().collect(),
            });
        } else {
            interval_only_accounts_count += 1;
            let hi = add_ratio(acc.weighed_tons, acc.shared_pool_tons)?;
            account_mass_claims.push(AccountMassClaim::IntervalClaim {
                account_id,
                lo_tons: decimal_tons(acc.weighed_tons)?,
                hi_tons: decimal_tons(hi)?,
                weighed_component_tons: decimal_tons(acc.weighed_tons)?,
                shared_load_pool_tons: decimal_tons(acc.shared_pool_tons)?,
                weighed_ticket_ids: acc.weighed_tickets.into_iter().collect(),
                shared_ticket_ids: acc.shared_tickets.into_iter().collect(),
            });
        }
    }

    // ------------------------------------------------------------------------
    // Missingness claims and exact reconciliation residuals
    // ------------------------------------------------------------------------
    let mut missing_claims = Vec::new();
    if missing_route_id_count > 0 {
        missing_claims.push(format!(
            "missing:route_id_on_tickets({missing_route_id_count})"
        ));
    }
    if placements_by_id.is_empty() {
        missing_claims.push("missing:cell_placements".into());
    }
    if stops_by_id.is_empty() {
        missing_claims.push("missing:telematics_stops".into());
    }
    if invoices_by_id.is_empty() {
        missing_claims.push("missing:billing_invoices".into());
    }
    if interval_only_accounts_count > 0 {
        missing_claims.push(format!(
            "missing:per_account_weighed_disposition({interval_only_accounts_count}_shared_load_accounts)"
        ));
    }

    let ticket_placement_delta = sub_ratio(total_effective_tons, total_placed_tons)?;
    let unmatched_route_tons = sub_ratio(total_effective_tons, route_matched_tons)?;
    let total_stop_lifts: u64 = stops_by_id.values().map(|s| u64::from(s.lift_count)).sum();
    let total_billed_lifts: u64 = invoices_by_id
        .values()
        .map(|inv| u64::from(inv.billed_lifts))
        .sum();
    let lift_delta_i64 =
        i64::try_from(i128::from(total_stop_lifts) - i128::from(total_billed_lifts))
            .map_err(|_| invalid_population("lift discrepancy outside supported range"))?;

    let residuals = vec![
        ReconciliationResidual {
            name: "ticket_vs_placement_tons".into(),
            unit: "st".into(),
            left_total: decimal_tons(total_effective_tons)?,
            right_total: decimal_tons(total_placed_tons)?,
            delta: decimal_tons(ticket_placement_delta)?,
            detail: "effective ticket net tons minus cell placement tons".into(),
        },
        ReconciliationResidual {
            name: "stops_vs_billed_lifts".into(),
            unit: "lifts".into(),
            left_total: Decimal::new(i128::from(total_stop_lifts), 0)
                .map_err(|e| IngestError::Usage(e.to_string()))?,
            right_total: Decimal::new(i128::from(total_billed_lifts), 0)
                .map_err(|e| IngestError::Usage(e.to_string()))?,
            delta: Decimal::new(i128::from(lift_delta_i64), 0)
                .map_err(|e| IngestError::Usage(e.to_string()))?,
            detail: "telematics stop lifts minus billed invoice lifts (contrast-only screen)"
                .into(),
        },
        ReconciliationResidual {
            name: "unmatched_ticket_route_tons".into(),
            unit: "st".into(),
            left_total: decimal_tons(total_effective_tons)?,
            right_total: decimal_tons(route_matched_tons)?,
            delta: decimal_tons(unmatched_route_tons)?,
            detail: "effective ticket tons lacking a matching route/date telematics stop".into(),
        },
    ];

    // ------------------------------------------------------------------------
    // Supportable decision classes (`ADR-FIELD-02`: no universal joined row required!)
    // ------------------------------------------------------------------------
    let mut supportable = Vec::new();
    let mut unsupported = Vec::new();

    if !effective_tickets.is_empty() {
        supportable.push(DecisionClassId::TicketMonthMassBalance);
    } else {
        unsupported.push(UnsupportedDecision {
            decision: DecisionClassId::TicketMonthMassBalance,
            reason: "no effective scale tickets present in sample".into(),
        });
    }

    // Compare exact counts. A rounded 80.00% may still be below four fifths.
    if meets_coverage(&edge_t2c, 80) {
        supportable.push(DecisionClassId::CellAirspaceBurn);
    } else {
        unsupported.push(UnsupportedDecision {
            decision: DecisionClassId::CellAirspaceBurn,
            reason: format!(
                "TicketToCell coverage {}/{} does not meet the 80.00% contract bar",
                edge_t2c.left_matched, edge_t2c.left_total
            ),
        });
    }

    if meets_coverage(&edge_r2i, 50) {
        supportable.push(DecisionClassId::RouteLevelLeakageContrast);
    } else {
        unsupported.push(UnsupportedDecision {
            decision: DecisionClassId::RouteLevelLeakageContrast,
            reason: format!(
                "RouteToInvoice coverage {}/{} does not meet the 50.00% contrast-screen bar",
                edge_r2i.left_matched, edge_r2i.left_total
            ),
        });
    }

    if weighed_accounts_count > 0 {
        supportable.push(DecisionClassId::AccountLevelWeighedProfitability);
    } else {
        unsupported.push(UnsupportedDecision {
            decision: DecisionClassId::AccountLevelWeighedProfitability,
            reason: "no individually weighed single-account loads present; shared-load accounts stay interval-only (INV-FIELD-4)".into(),
        });
    }

    let joins = vec![edge_t2r, edge_r2i, edge_t2c];
    let sample_digest = fwaste_wire::canonical::canonical_digest(&(
        "fwaste.field.join_sample.v1",
        &bundle.sample_id,
        &bundle.tenant_id,
        &bundle.consent_ref,
        bundle.sample_received_date,
        &bundle.month_label,
        &tickets_by_id,
        &stops_by_id,
        &invoices_by_id,
        &placements_by_id,
    ))
    .map_err(|_| invalid_population("cannot encode sample rows"))?;
    let mut report = JoinReport {
        sample_id: bundle.sample_id.clone(),
        tenant_id: bundle.tenant_id.clone(),
        month_label: bundle.month_label.clone(),
        sample_digest,
        joins,
        missing_claims,
        residuals,
        account_mass_claims,
        supportable,
        unsupported,
        report_digest: String::new(),
    };
    report.report_digest = report.digest()?;

    let first_result = TicketMonthFirstResult {
        month_label: bundle.month_label.clone(),
        effective_ticket_count: effective_tickets.len() as u64,
        corrections_applied,
        total_net_tons: decimal_tons(total_effective_tons)?,
        cell_placed_tons: decimal_tons(total_placed_tons)?,
        unplaced_residual_tons: decimal_tons(ticket_placement_delta)?,
        total_stop_lifts,
        total_billed_lifts,
        contrast_only_lift_delta: lift_delta_i64,
        weighed_accounts_count,
        interval_only_accounts_count,
        validates_financial_lift: false,
    };

    Ok((report, first_result))
}

/// Request a per-account point mass from a [`JoinReport`] (`INV-FIELD-4`, Review R06).
///
/// - Returns `Ok(exact_tons)` ONLY for `AccountMassClaim::WeighedExact`.
/// - Refuses any `AccountMassClaim::IntervalClaim` (shared multi-account load without weighed
///   disposition) with `FWASTE-REF-230` (exit 3, next `fwaste site show <id> --set`).
pub fn request_per_account_point_mass(
    report: &JoinReport,
    account_id: &str,
) -> IngestResult<Decimal> {
    if report.digest()? != report.report_digest {
        return Err(IngestRefusal::new(codes::REF_CAS_MISMATCH, "join report changed").into());
    }
    let claim = report
        .account_mass_claims
        .iter()
        .find(|c| c.account_id() == account_id)
        .ok_or_else(|| {
            IngestError::Missing(format!(
                "account {account_id:?} not present in JoinReport {}",
                report.sample_id
            ))
        })?;

    match claim {
        AccountMassClaim::WeighedExact { exact_tons, .. } => Ok(*exact_tons),
        AccountMassClaim::IntervalClaim {
            lo_tons,
            hi_tons,
            shared_ticket_ids,
            ..
        } => Err(IngestRefusal::new(
            codes::REF_POINT_OF_SET,
            format!(
                "per-account point mass refused for {account_id:?}: account rode on {} shared \
                 multi-account load(s) without weighed disposition; mass remains interval \
                 [{lo_tons}, {hi_tons}] st (INV-FIELD-4, review R06)",
                shared_ticket_ids.len()
            ),
        )
        .with_arg("<id>", format!("account:{account_id}"))
        .with_evidence(format!(
            "account_id={account_id}, lo_tons={lo_tons}, hi_tons={hi_tons}, shared_tickets={}",
            shared_ticket_ids.join(",")
        ))
        .into()),
    }
}

/// Evaluate a Shadow leakage contrast or causal-lift claim over an established
/// [`DecisionDataContract`], enforcing `ADR-FIELD-03` (`FWASTE-REF-444` / `FWASTE-REF-445`).
pub fn evaluate_shadow_leakage_claim(
    contract: &DecisionDataContract,
    design: Option<&ShadowStudyDesign>,
    claim: ShadowClaimKind,
) -> IngestResult<ShadowContrastSummary> {
    check_shadow_study_boundary(design, claim)?;
    Ok(ShadowContrastSummary {
        tenant_id: contract.tenant_id.clone(),
        claim_kind: claim,
        contrast_only_lift_delta: contract.first_useful_result.contrast_only_lift_delta,
        note: match claim {
            ShadowClaimKind::ContrastOnly => {
                "leakage claim (contrast); no billing determination and no causal lift claimed"
                    .into()
            }
            ShadowClaimKind::CausalLift => {
                "preregistered cluster/exposure study admitted under ADR-FIELD-03".into()
            }
        },
    })
}

/// Evaluate the `GATE-FIELD-02` M1 checkpoint (`BD-136`, Review R06).
///
/// - When a consented sample bundle is provided: builds [`JoinReport`] + [`DecisionDataContract`]
///   + [`TicketMonthFirstResult`] (`validates_financial_lift = false`).
/// - Before M1, no sample is still pending. At or after M1, no sample emits [`KillWedgeDataRecord`] recording
///   that FL-1 Shadow defers to M3 and real-world claims narrow to synthetic + public so M2
///   synthetic Shadow work (`BD-138`, `GATE-FIELD-04`) is never blocked!
pub fn evaluate_gate_field_02_m1(
    sample: Option<&ConsentedSampleBundle>,
    checkpoint_date: Date,
    m1_deadline: Date,
) -> IngestResult<GateField02Outcome> {
    if m1_deadline.to_string() != M1_DEADLINE {
        return Err(IngestError::Usage(format!(
            "M1 is fixed at {M1_DEADLINE}; use the checkpoint date to evaluate another day"
        )));
    }
    match sample {
        Some(bundle) => {
            if bundle.sample_received_date > checkpoint_date.min(m1_deadline) {
                return Err(IngestRefusal::new(
                    codes::REF_NO_SNAPSHOT,
                    "sample was unavailable at the checkpoint or M1 deadline",
                )
                .with_arg("<src>", &bundle.sample_id)
                .into());
            }
            let (join_report, first_result) = build_join_report(bundle)?;
            if join_report.supportable.is_empty() {
                return Err(invalid_population(
                    "no decision has enough evidence for a data contract",
                ));
            }
            let prohibited_inferences = vec![
                "no_manufactured_per_account_point_mass_from_shared_loads (INV-FIELD-4)".into(),
                "no_causal_lift_from_unrandomized_shadow_contrast (ADR-FIELD-03, FWASTE-REF-445)"
                    .into(),
                "no_shadow_bytes_to_public_twin_or_other_tenant (ADR-FIELD-04, FWASTE-REF-705)"
                    .into(),
                "feasibility_validates_mapping_not_financial_lift (ADR-FIELD-02)".into(),
            ];
            let contract_id = format!("contract:{}:{}", bundle.tenant_id, bundle.month_label);
            let digest_input = serde_json::json!({
                "contract_id": contract_id,
                "tenant_id": bundle.tenant_id,
                "consent_ref": bundle.consent_ref,
                "established_on": checkpoint_date,
                "supportable_decisions": join_report.supportable,
                "unsupported_decisions": join_report.unsupported,
                "prohibited_inferences": prohibited_inferences,
                "first_useful_result": first_result,
                "join_report_digest": join_report.report_digest,
            });
            let contract_digest = sha256_prefixed(
                &to_canonical_bytes(&digest_input)
                    .map_err(|e| IngestError::Io(format!("canonical data contract: {e}")))?,
            );
            let data_contract = DecisionDataContract {
                contract_id,
                tenant_id: bundle.tenant_id.clone(),
                consent_ref: bundle.consent_ref.clone(),
                established_on: checkpoint_date,
                supportable_decisions: join_report.supportable.clone(),
                unsupported_decisions: join_report.unsupported.clone(),
                prohibited_inferences,
                first_useful_result: first_result,
                contract_digest,
            };
            Ok(GateField02Outcome::ContractEstablished {
                join_report: Box::new(join_report),
                data_contract: Box::new(data_contract),
            })
        }
        None if checkpoint_date < m1_deadline => Ok(GateField02Outcome::AwaitingSample {
            checkpoint_date,
            m1_deadline,
        }),
        None => {
            let preserved_journeys = vec![
                "J1_sim_season".into(),
                "J4_twin_ranking".into(),
                "synthetic_shadow_drills_BD138_GATE_FIELD_04".into(),
            ];
            let withdrawn_claims = vec![
                "FL1_shadow_live_operator".into(),
                "real_operator_financial_lift_claims".into(),
            ];
            let payload = serde_json::json!({
                "kill_id": "KILL-WEDGE-DATA",
                "triggered_on": checkpoint_date,
                "m1_deadline": m1_deadline,
                "fl1_shadow_deferred_to": "M3",
                "real_world_claims_scope": "synthetic_and_public_only",
                "preserved_journeys": preserved_journeys,
                "withdrawn_claims": withdrawn_claims,
            });
            let disposition_digest = sha256_prefixed(
                &to_canonical_bytes(&payload)
                    .map_err(|e| IngestError::Io(format!("canonical kill disposition: {e}")))?,
            );
            Ok(GateField02Outcome::KillWedgeDataFired(
                KillWedgeDataRecord {
                    kill_id: "KILL-WEDGE-DATA".into(),
                    triggered_on: checkpoint_date,
                    m1_deadline,
                    fl1_shadow_deferred_to: "M3".into(),
                    real_world_claims_scope: "synthetic_and_public_only".into(),
                    preserved_journeys,
                    withdrawn_claims,
                    disposition_digest,
                },
            ))
        }
    }
}
