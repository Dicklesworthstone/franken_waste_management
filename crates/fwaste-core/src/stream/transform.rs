//! Open-system wet-mass and elemental-carbon [`TransformationAccount`] budgets, volume-contract
//! billing, and exact known-answer fixtures `KA-WST-80` & `KA-WST-81` (`BD-061`, `GATE-STREAM-03`,
//! `ADR-STREAM-01`, `ADR-STREAM-05`, `INV-STREAM-4`, `INV-STREAM-7`, `FWASTE-REF-131`, `-146`,
//! `-157`, `-158`).

use crate::ids::ClaimId;
use crate::money::{Ccy, Money, PriceBasis, PriceLevel};
use crate::ratio::ArithError;
use crate::refusal::{RefCode, Refusal};
use crate::stream::parcels::{ServiceMeasure, ServiceMeasureKind};
use crate::stream::{i128_str, sha256_prefixed};
use crate::time::Date;
use crate::units::{CustodyMass, MassBasis, UG_PER_ST, VolumeState};
use crate::{CoreError, CoreResult};
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::exact::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Physical phase of a boundary flow (`ADR-STREAM-01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlowPhase {
    Solid,
    Liquid,
    Gas,
    Mixed,
}

/// Whether a flow crosses the declared control-volume boundary or transfers between internal nodes.
///
/// Internal transfers (such as cell-to-cell leachate recirculation) cancel at the whole-site
/// boundary (`INV-STREAM-7`, review P02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlowScope {
    ExternalBoundary,
    InternalTransfer,
}

/// Elemental carbon pool classification (`ADR-STREAM-01`, review P03).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CarbonPool {
    Degradable,
    Biogenic,
    Fossil,
    Inorganic,
    Unknown,
}

/// One typed mass or carbon flow across a control volume (`ADR-STREAM-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoundaryFlow {
    pub id: String,
    pub material: String,
    pub phase: FlowPhase,
    #[serde(with = "i128_str")]
    pub mass_ug: i128,
    pub basis: MassBasis,
    pub scope: FlowScope,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carbon_pool: Option<CarbonPool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claim_id: Option<ClaimId>,
}

impl BoundaryFlow {
    pub fn validate(&self) -> CoreResult<()> {
        if self.id.trim().is_empty() || self.material.trim().is_empty() {
            return Err(CoreError::Invalid(
                "BoundaryFlow id and material must not be empty".into(),
            ));
        }
        if self.mass_ug < 0 {
            return Err(CoreError::Invalid(format!(
                "BoundaryFlow {} mass_ug cannot be negative ({})",
                self.id, self.mass_ug
            )));
        }
        Ok(())
    }
}

/// Open-system wet-mass balance over a control volume (`ADR-STREAM-01`, review P02):
/// `stock_end − stock_start = Σ external_inflows − Σ external_outflows + residual`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenBalance {
    #[serde(with = "i128_str")]
    pub stock_start_ug: i128,
    #[serde(with = "i128_str")]
    pub stock_end_ug: i128,
    pub inflows: Vec<BoundaryFlow>,
    pub outflows: Vec<BoundaryFlow>,
    #[serde(with = "i128_str")]
    pub declared_residual_ug: i128,
    /// When `true`, an omitted boundary flow was absorbed into the residual — refused (`FWASTE-REF-131`).
    #[serde(default)]
    pub omitted_flow_absorbed: bool,
    /// When `true`, the residual was written as a plug — refused (`FWASTE-REF-108`).
    #[serde(default)]
    pub written_as_plug: bool,
}

impl OpenBalance {
    /// Verify the open-system wet-mass balance (`INV-STREAM-4`, `INV-STREAM-7`, `REF-108`,
    /// `REF-131`, `REF-146`, `REF-158`).
    pub fn verify(&self) -> CoreResult<OpenBalanceSummary> {
        if self.stock_start_ug < 0 || self.stock_end_ug < 0 {
            return Err(CoreError::Invalid(
                "OpenBalance stocks cannot be negative".into(),
            ));
        }
        if self.written_as_plug {
            return Err(Refusal::new(
                RefCode::Ref108,
                "wet-mass residual written as a plug (INV-STREAM-3 / PX-WST-08)",
            )
            .into());
        }
        if self.omitted_flow_absorbed {
            return Err(Refusal::new(
                RefCode::Ref131,
                "open-system wet-mass balance absorbed an omitted boundary flow into the residual (review P02)",
            )
            .into());
        }

        let mut ext_in_ug: i128 = 0;
        let mut internal_in_ug: i128 = 0;
        for f in &self.inflows {
            f.validate()?;
            if matches!(f.basis, MassBasis::Carbon | MassBasis::Doc) {
                return Err(Refusal::new(
                    RefCode::Ref158,
                    format!(
                        "wet-mass inflow {} carries {:?} basis; wet-mass and carbon budgets must \
                         never be cross-balanced (INV-STREAM-4, ADJ-01)",
                        f.id, f.basis
                    ),
                )
                .into());
            }
            if f.basis != MassBasis::AsReceived {
                return Err(Refusal::new(
                    RefCode::Ref103,
                    format!(
                        "open-system wet-mass inflow {} has basis {:?}, expected AsReceived",
                        f.id, f.basis
                    ),
                )
                .into());
            }
            match f.scope {
                FlowScope::ExternalBoundary => {
                    ext_in_ug = ext_in_ug
                        .checked_add(f.mass_ug)
                        .ok_or(ArithError::Overflow)?;
                }
                FlowScope::InternalTransfer => {
                    internal_in_ug = internal_in_ug
                        .checked_add(f.mass_ug)
                        .ok_or(ArithError::Overflow)?;
                }
            }
        }

        let mut ext_out_ug: i128 = 0;
        let mut internal_out_ug: i128 = 0;
        for f in &self.outflows {
            f.validate()?;
            if matches!(f.basis, MassBasis::Carbon | MassBasis::Doc) {
                return Err(Refusal::new(
                    RefCode::Ref158,
                    format!(
                        "wet-mass outflow {} carries {:?} basis; wet-mass and carbon budgets must \
                         never be cross-balanced (INV-STREAM-4, ADJ-01)",
                        f.id, f.basis
                    ),
                )
                .into());
            }
            if f.basis != MassBasis::AsReceived {
                return Err(Refusal::new(
                    RefCode::Ref103,
                    format!(
                        "open-system wet-mass outflow {} has basis {:?}, expected AsReceived",
                        f.id, f.basis
                    ),
                )
                .into());
            }
            match f.scope {
                FlowScope::ExternalBoundary => {
                    ext_out_ug = ext_out_ug
                        .checked_add(f.mass_ug)
                        .ok_or(ArithError::Overflow)?;
                }
                FlowScope::InternalTransfer => {
                    internal_out_ug = internal_out_ug
                        .checked_add(f.mass_ug)
                        .ok_or(ArithError::Overflow)?;
                }
            }
        }

        // Exact conservation: stock_end - stock_start = (ext_in - ext_out) + residual
        let delta_stock = self
            .stock_end_ug
            .checked_sub(self.stock_start_ug)
            .ok_or(ArithError::Overflow)?;
        let net_ext = ext_in_ug
            .checked_sub(ext_out_ug)
            .ok_or(ArithError::Overflow)?;
        let implied_residual = delta_stock
            .checked_sub(net_ext)
            .ok_or(ArithError::Overflow)?;
        if implied_residual != self.declared_residual_ug {
            return Err(Refusal::new(
                RefCode::Ref146,
                format!(
                    "wet-mass open balance mismatch: (end - start)={delta_stock} ug, \
                     (ext_in - ext_out)={net_ext} ug, implied_residual={implied_residual} ug != \
                     declared_residual={} ug",
                    self.declared_residual_ug
                ),
            )
            .into());
        }

        Ok(OpenBalanceSummary {
            delta_stock_ug: delta_stock,
            external_inflows_ug: ext_in_ug,
            external_outflows_ug: ext_out_ug,
            internal_transfers_in_ug: internal_in_ug,
            internal_transfers_out_ug: internal_out_ug,
            residual_ug: implied_residual,
        })
    }
}

/// Summary emitted by [`OpenBalance::verify`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenBalanceSummary {
    #[serde(with = "i128_str")]
    pub delta_stock_ug: i128,
    #[serde(with = "i128_str")]
    pub external_inflows_ug: i128,
    #[serde(with = "i128_str")]
    pub external_outflows_ug: i128,
    #[serde(with = "i128_str")]
    pub internal_transfers_in_ug: i128,
    #[serde(with = "i128_str")]
    pub internal_transfers_out_ug: i128,
    #[serde(with = "i128_str")]
    pub residual_ug: i128,
}

/// Elemental carbon balance closed with **equality** (`ADR-STREAM-01`, review P03):
/// `C_end − C_start = Σ C_in − Σ C_out + residual`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ElementBalance {
    pub element: String,
    #[serde(with = "i128_str")]
    pub stock_start_c_ug: i128,
    #[serde(with = "i128_str")]
    pub stock_end_c_ug: i128,
    pub inflows: Vec<BoundaryFlow>,
    pub outflows: Vec<BoundaryFlow>,
    /// Partition of `stock_end_c_ug` across declared carbon pools (must sum to `stock_end_c_ug` if non-empty).
    pub end_pools_ug: BTreeMap<CarbonPool, Decimal>,
    #[serde(with = "i128_str")]
    pub declared_residual_c_ug: i128,
    /// When `true`, carbon was closed as an inequality (`<=` instead of `=`) — refused (`FWASTE-REF-131`).
    #[serde(default)]
    pub closed_as_inequality: bool,
}

impl ElementBalance {
    /// Verify exact elemental carbon equality (`INV-STREAM-4`, `REF-131`, `REF-158`).
    pub fn verify(&self) -> CoreResult<ElementBalanceSummary> {
        if self.element.trim().is_empty() {
            return Err(CoreError::Invalid(
                "ElementBalance element symbol must not be empty".into(),
            ));
        }
        if self.stock_start_c_ug < 0 || self.stock_end_c_ug < 0 {
            return Err(CoreError::Invalid(
                "ElementBalance carbon stocks cannot be negative".into(),
            ));
        }
        if self.closed_as_inequality {
            return Err(Refusal::new(
                RefCode::Ref131,
                "elemental carbon budget closed as an inequality; carbon must close with equality (review P03)",
            )
            .into());
        }

        let mut ext_in_c: i128 = 0;
        for f in &self.inflows {
            f.validate()?;
            if !matches!(f.basis, MassBasis::Carbon | MassBasis::Doc) {
                return Err(Refusal::new(
                    RefCode::Ref158,
                    format!(
                        "carbon inflow {} carries {:?} basis; wet-mass and carbon budgets must \
                         never be cross-balanced (INV-STREAM-4, ADJ-01)",
                        f.id, f.basis
                    ),
                )
                .into());
            }
            if f.scope == FlowScope::ExternalBoundary {
                ext_in_c = ext_in_c
                    .checked_add(f.mass_ug)
                    .ok_or(ArithError::Overflow)?;
            }
        }

        let mut ext_out_c: i128 = 0;
        for f in &self.outflows {
            f.validate()?;
            if !matches!(f.basis, MassBasis::Carbon | MassBasis::Doc) {
                return Err(Refusal::new(
                    RefCode::Ref158,
                    format!(
                        "carbon outflow {} carries {:?} basis; wet-mass and carbon budgets must \
                         never be cross-balanced (INV-STREAM-4, ADJ-01)",
                        f.id, f.basis
                    ),
                )
                .into());
            }
            if f.scope == FlowScope::ExternalBoundary {
                ext_out_c = ext_out_c
                    .checked_add(f.mass_ug)
                    .ok_or(ArithError::Overflow)?;
            }
        }

        // Verify declared carbon pools sum to `stock_end_c_ug` when provided.
        if !self.end_pools_ug.is_empty() {
            let mut pool_sum: i128 = 0;
            for (pool, d) in &self.end_pools_ug {
                if d.scale() != 0 || d.mantissa() < 0 {
                    return Err(CoreError::Invalid(format!(
                        "carbon pool {pool:?} mass {d} must be a non-negative integer ug"
                    )));
                }
                pool_sum = pool_sum
                    .checked_add(d.mantissa())
                    .ok_or(ArithError::Overflow)?;
            }
            if pool_sum != self.stock_end_c_ug {
                return Err(Refusal::new(
                    RefCode::Ref131,
                    format!(
                        "elemental carbon pool sum ({pool_sum} ug) != stock_end_c ({} ug); \
                         carbon pools must close with equality (review P03)",
                        self.stock_end_c_ug
                    ),
                )
                .into());
            }
        }

        let delta_c = self
            .stock_end_c_ug
            .checked_sub(self.stock_start_c_ug)
            .ok_or(ArithError::Overflow)?;
        let net_ext_c = ext_in_c
            .checked_sub(ext_out_c)
            .ok_or(ArithError::Overflow)?;
        let implied_residual_c = delta_c.checked_sub(net_ext_c).ok_or(ArithError::Overflow)?;
        if implied_residual_c != self.declared_residual_c_ug {
            return Err(Refusal::new(
                RefCode::Ref131,
                format!(
                    "elemental carbon balance inequality/mismatch: (C_end - C_start)={delta_c} ug, \
                     (C_in - C_out)={net_ext_c} ug, implied_residual={implied_residual_c} ug != \
                     declared_residual={} ug",
                    self.declared_residual_c_ug
                ),
            )
            .into());
        }

        Ok(ElementBalanceSummary {
            delta_carbon_ug: delta_c,
            external_carbon_in_ug: ext_in_c,
            external_carbon_out_ug: ext_out_c,
            residual_carbon_ug: implied_residual_c,
        })
    }
}

/// Summary emitted by [`ElementBalance::verify`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ElementBalanceSummary {
    #[serde(with = "i128_str")]
    pub delta_carbon_ug: i128,
    #[serde(with = "i128_str")]
    pub external_carbon_in_ug: i128,
    #[serde(with = "i128_str")]
    pub external_carbon_out_ug: i128,
    #[serde(with = "i128_str")]
    pub residual_carbon_ug: i128,
}

/// Methane oxidation accounting helper (`ADR-STREAM-01`): oxidizing `ch4_c_ug` of CH4 carbon to
/// CO2 carbon moves carbon between gas species and destroys ZERO carbon (`delta_total_c == 0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MethaneOxidationCarbonStep {
    #[serde(with = "i128_str")]
    pub ch4_c_before_ug: i128,
    #[serde(with = "i128_str")]
    pub co2_c_before_ug: i128,
    #[serde(with = "i128_str")]
    pub oxidized_c_ug: i128,
    #[serde(with = "i128_str")]
    pub ch4_c_after_ug: i128,
    #[serde(with = "i128_str")]
    pub co2_c_after_ug: i128,
}

pub fn oxidize_methane_carbon(
    ch4_c_before_ug: i128,
    co2_c_before_ug: i128,
    oxidized_c_ug: i128,
) -> CoreResult<MethaneOxidationCarbonStep> {
    if ch4_c_before_ug < 0
        || co2_c_before_ug < 0
        || oxidized_c_ug < 0
        || oxidized_c_ug > ch4_c_before_ug
    {
        return Err(CoreError::Invalid(format!(
            "invalid methane oxidation carbon quantities: ch4={ch4_c_before_ug}, co2={co2_c_before_ug}, ox={oxidized_c_ug}"
        )));
    }
    let ch4_c_after_ug = ch4_c_before_ug - oxidized_c_ug;
    let co2_c_after_ug = co2_c_before_ug
        .checked_add(oxidized_c_ug)
        .ok_or(ArithError::Overflow)?;
    Ok(MethaneOxidationCarbonStep {
        ch4_c_before_ug,
        co2_c_before_ug,
        oxidized_c_ug,
        ch4_c_after_ug,
        co2_c_after_ug,
    })
}

/// Control-volume transformation ledger pairing an independent wet-mass [`OpenBalance`] and an
/// independent elemental-carbon [`ElementBalance`] (`BD-061`, `ADR-STREAM-01`, `GATE-STREAM-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransformationAccount {
    pub boundary_id: String,
    pub window_start: Date,
    pub window_end: Date,
    pub mass: OpenBalance,
    pub carbon: ElementBalance,
}

/// Verified closure report for a [`TransformationAccount`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransformationReport {
    pub boundary_id: String,
    pub window_start: Date,
    pub window_end: Date,
    pub wet_mass: OpenBalanceSummary,
    pub carbon: ElementBalanceSummary,
    pub report_digest: String,
}

impl TransformationAccount {
    /// Verify wet-mass and elemental-carbon budgets independently (`INV-STREAM-4`, `GATE-STREAM-03`).
    pub fn verify(&self) -> CoreResult<TransformationReport> {
        if self.boundary_id.trim().is_empty() {
            return Err(CoreError::Invalid(
                "TransformationAccount boundary_id must not be empty".into(),
            ));
        }
        if self.window_end < self.window_start {
            return Err(CoreError::Invalid(format!(
                "window_end ({}) precedes window_start ({})",
                self.window_end, self.window_start
            )));
        }
        let wet_mass = self.mass.verify()?;
        let carbon = self.carbon.verify()?;
        let payload = serde_json::json!({
            "boundary_id": self.boundary_id,
            "window_start": self.window_start,
            "window_end": self.window_end,
            "wet_mass": wet_mass,
            "carbon": carbon,
        });
        let report_digest = sha256_prefixed(&to_canonical_bytes(&payload)?);
        Ok(TransformationReport {
            boundary_id: self.boundary_id.clone(),
            window_start: self.window_start,
            window_end: self.window_end,
            wet_mass,
            carbon,
            report_digest,
        })
    }

    /// Explicitly reject any attempt to cross-balance a carbon flow inside the wet-mass budget
    /// (`INV-STREAM-4`, `FWASTE-REF-158`, exit 3).
    pub fn try_cross_balance_carbon_into_wet_mass(
        &self,
        carbon_outflow: &BoundaryFlow,
    ) -> CoreResult<()> {
        Err(Refusal::new(
            RefCode::Ref158,
            format!(
                "refused cross-balancing carbon flow {} ({:?}) into wet-mass budget on {} (INV-STREAM-4)",
                carbon_outflow.id, carbon_outflow.basis, self.boundary_id
            ),
        )
        .into())
    }
}

// ============================================================================
// Volume-Contract Billing (`ADR-STREAM-05`, `KA-WST-81`, `FWASTE-REF-157`)
// ============================================================================

/// Exact contract invoice produced from a [`ServiceMeasure`] without fabricating mass (`KA-WST-81`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceMeasureBill {
    pub account_token: String,
    pub kind: ServiceMeasureKind,
    pub qty: i64,
    pub volume_state: VolumeState,
    #[serde(with = "i128_str")]
    pub unit_rate_micros: i128,
    #[serde(with = "i128_str")]
    pub total_micros: i128,
    pub ccy: String,
    /// Formatted exact USD/currency amount at 2 decimal places (`$200.00` -> `"200.00"`).
    pub total_amount: Decimal,
    /// `ADR-STREAM-05`: billing a service measure never manufactures a custody mass.
    pub mass_claimed: bool,
}

/// Bill a [`ServiceMeasure`] at an exact [`Money`] unit rate (`ADR-STREAM-05`, `KA-WST-81`).
pub fn bill_service_measure(
    measure: &ServiceMeasure,
    rate_per_unit: Money,
) -> CoreResult<ServiceMeasureBill> {
    if measure.qty < 0 {
        return Err(CoreError::Invalid(format!(
            "ServiceMeasure qty cannot be negative ({})",
            measure.qty
        )));
    }
    if rate_per_unit.micros < 0 {
        return Err(CoreError::Invalid(format!(
            "unit rate cannot be negative ({})",
            rate_per_unit.micros
        )));
    }
    let _ = rate_per_unit.decision_input()?;
    let total_micros = rate_per_unit
        .micros
        .checked_mul(i128::from(measure.qty))
        .ok_or(ArithError::Overflow)?;
    // Exact 2 d.p. decimal when whole cents, otherwise 6 d.p. micro-units.
    let total_amount = if total_micros % 10_000 == 0 {
        Decimal::new(total_micros / 10_000, 2)?
    } else {
        Decimal::new(total_micros, 6)?
    };
    Ok(ServiceMeasureBill {
        account_token: measure.account_token.clone(),
        kind: measure.kind,
        qty: measure.qty,
        volume_state: measure.volume_state,
        unit_rate_micros: rate_per_unit.micros,
        total_micros,
        ccy: rate_per_unit.ccy.to_string(),
        total_amount,
        mass_claimed: false,
    })
}

/// Convert a [`ServiceMeasure`] to [`CustodyMass`] ONLY when an independently weighed disposition
/// is supplied (`ADR-STREAM-05`, `KA-WST-81`). Without one, refuses with `FWASTE-REF-157` (exit 3).
pub fn service_measure_to_mass(
    measure: &ServiceMeasure,
    weighed_disposition: Option<CustodyMass>,
) -> CoreResult<CustodyMass> {
    match weighed_disposition {
        Some(m) if m.ug() >= 0 => Ok(m),
        Some(m) => Err(CoreError::Invalid(format!(
            "weighed disposition mass cannot be negative ({} ug)",
            m.ug()
        ))),
        None => Err(Refusal::new(
            RefCode::Ref157,
            format!(
                "cannot convert {:?} (qty={}) on account {} to CustodyMass without an independently \
                 weighed disposition (ADR-STREAM-05, KA-WST-81)",
                measure.kind, measure.qty, measure.account_token
            ),
        )
        .into()),
    }
}

// ============================================================================
// Known-Answer Oracles: KA-WST-80 and KA-WST-81 (`GATE-STREAM-03`, `BD-061`)
// ============================================================================

/// Construct and verify the exact **`KA-WST-80`** fixture:
/// 100 st wet waste in, 10 st water out, 5 st gas out → leaves 85 st exactly, while the elemental
/// carbon oracle closes independently with exact equality.
pub fn canonical_ka_wst_80_account() -> CoreResult<TransformationAccount> {
    let w_start = Date::new(2027, 1, 1)?;
    let w_end = Date::new(2027, 12, 31)?;
    let st = |n: i128| n * UG_PER_ST;

    // Wet-mass open balance: 100 st in - 10 st water out - 5 st gas out = 85 st remaining (0 ug residual).
    let mass = OpenBalance {
        stock_start_ug: 0,
        stock_end_ug: st(85),
        inflows: vec![BoundaryFlow {
            id: "flow:waste-in".into(),
            material: "msw".into(),
            phase: FlowPhase::Solid,
            mass_ug: st(100),
            basis: MassBasis::AsReceived,
            scope: FlowScope::ExternalBoundary,
            carbon_pool: None,
            claim_id: None,
        }],
        outflows: vec![
            BoundaryFlow {
                id: "flow:water-out".into(),
                material: "leachate_and_evap_water".into(),
                phase: FlowPhase::Liquid,
                mass_ug: st(10),
                basis: MassBasis::AsReceived,
                scope: FlowScope::ExternalBoundary,
                carbon_pool: None,
                claim_id: None,
            },
            BoundaryFlow {
                id: "flow:gas-wet-out".into(),
                material: "landfill_gas_ch4_co2".into(),
                phase: FlowPhase::Gas,
                mass_ug: st(5),
                basis: MassBasis::AsReceived,
                scope: FlowScope::ExternalBoundary,
                carbon_pool: None,
                claim_id: None,
            },
        ],
        declared_residual_ug: 0,
        omitted_flow_absorbed: false,
        written_as_plug: false,
    };

    // Independent elemental carbon balance: 18 st C in (15 degradable + 3 fossil),
    // 2 st C out in gas (CH4-C + CO2-C), 16 st C remaining (13 degradable + 3 fossil), 0 ug residual.
    let mut pools = BTreeMap::new();
    pools.insert(CarbonPool::Degradable, Decimal::new(st(13), 0)?);
    pools.insert(CarbonPool::Fossil, Decimal::new(st(3), 0)?);

    let carbon = ElementBalance {
        element: "C".into(),
        stock_start_c_ug: 0,
        stock_end_c_ug: st(16),
        inflows: vec![BoundaryFlow {
            id: "flow:c-waste-in".into(),
            material: "msw_elemental_carbon".into(),
            phase: FlowPhase::Solid,
            mass_ug: st(18),
            basis: MassBasis::Carbon,
            scope: FlowScope::ExternalBoundary,
            carbon_pool: Some(CarbonPool::Degradable),
            claim_id: None,
        }],
        outflows: vec![BoundaryFlow {
            id: "flow:c-gas-out".into(),
            material: "lfg_carbon".into(),
            phase: FlowPhase::Gas,
            mass_ug: st(2),
            basis: MassBasis::Carbon,
            scope: FlowScope::ExternalBoundary,
            carbon_pool: Some(CarbonPool::Biogenic),
            claim_id: None,
        }],
        end_pools_ug: pools,
        declared_residual_c_ug: 0,
        closed_as_inequality: false,
    };

    Ok(TransformationAccount {
        boundary_id: "cv:ka-wst-80-cell".into(),
        window_start: w_start,
        window_end: w_end,
        mass,
        carbon,
    })
}

/// Evaluate the exact **`KA-WST-81`** volume-contract fixture:
/// 10 loose cy vs 12 loose cy at `$20.00/cy` bills `$200.00` vs `$240.00` with `mass_claimed = false`.
pub fn evaluate_ka_wst_81_bills() -> CoreResult<(ServiceMeasureBill, ServiceMeasureBill)> {
    let rate = Money {
        micros: 20_000_000, // $20.000000 / loose cy
        ccy: Ccy::new("USD")?,
        level: PriceLevel::Nominal,
        price_basis: Some(PriceBasis::Contracted),
        acct_basis: None,
    };
    let m10 = ServiceMeasure::new(
        "acct:vol-10",
        ServiceMeasureKind::LooseCy,
        10,
        VolumeState::Loose,
        vec!["contract:bic-zone-1".into()],
    )?;
    let m12 = ServiceMeasure::new(
        "acct:vol-12",
        ServiceMeasureKind::LooseCy,
        12,
        VolumeState::Loose,
        vec!["contract:bic-zone-1".into()],
    )?;
    Ok((
        bill_service_measure(&m10, rate)?,
        bill_service_measure(&m12, rate)?,
    ))
}
