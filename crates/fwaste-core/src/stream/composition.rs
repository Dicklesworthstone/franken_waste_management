//! Closed-basis composition vectors, exact cohort truth DOC conservation, 10,000 t paper
//! diversion (`GATE-STREAM-02`), and `KILL-STREAM-TRUTH` CohortYear fallback (`BD-062`,
//! `ADR-STREAM-02`, `INV-STREAM-2`, `FWASTE-REF-105`, `FWASTE-REF-109`, `FWASTE-REF-119`).

use crate::ratio::{ArithError, Ratio, Rounding};
use crate::refusal::{RefCode, Refusal};
use crate::stream::parcels::ParcelSupport;
use crate::stream::{i128_str, sha256_prefixed};
use crate::units::{MassBasis, UG_PER_T};
use crate::{CoreError, CoreResult};
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::exact::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// One million parts-per-million (`100.0000%`).
pub const FULL_CLOSURE_PPM: i64 = 1_000_000;

/// Closed composition vector on one explicit [`MassBasis`] (`BD-062`, `FWASTE-REF-105`).
///
/// Shares are integer ppm (`0..=1_000_000`) and MUST close strictly to `1_000_000` on one declared
/// basis (no silent renormalization; `other` stays explicit per W0 / review P09).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompositionVector {
    pub pack_id: String,
    pub basis: MassBasis,
    /// Component mass shares in ppm; must sum to `1_000_000`.
    pub shares_ppm: BTreeMap<String, i64>,
    /// Wet-basis moisture fraction per component in ppm (`0..1_000_000`).
    pub moisture_wet_ppm: BTreeMap<String, i64>,
    /// Degradable organic carbon (DOC) fraction of each component's **dry** mass in ppm (`0..=1_000_000`).
    pub doc_of_dry_ppm: BTreeMap<String, i64>,
}

impl CompositionVector {
    /// Validate basis closure (`FWASTE-REF-105`, exit 3, next `fwaste wastedb query --closure`).
    pub fn validate(&self) -> CoreResult<()> {
        if self.pack_id.trim().is_empty() {
            return Err(CoreError::Invalid(
                "CompositionVector pack_id must not be empty".into(),
            ));
        }
        if !matches!(self.basis, MassBasis::AsReceived | MassBasis::Dry) {
            return Err(Refusal::new(
                RefCode::Ref105,
                format!(
                    "composition {} has basis {:?}; must close on AsReceived or Dry",
                    self.pack_id, self.basis
                ),
            )
            .into());
        }
        if self.shares_ppm.is_empty() {
            return Err(Refusal::new(
                RefCode::Ref105,
                format!("composition {} has no components (unclosed)", self.pack_id),
            )
            .into());
        }
        let mut sum_ppm: i64 = 0;
        for (comp, &share) in &self.shares_ppm {
            if comp.trim().is_empty() || !(0..=FULL_CLOSURE_PPM).contains(&share) {
                return Err(Refusal::new(
                    RefCode::Ref105,
                    format!(
                        "composition {} component {comp:?} has invalid share {share} ppm",
                        self.pack_id
                    ),
                )
                .into());
            }
            sum_ppm = sum_ppm.checked_add(share).ok_or(ArithError::Overflow)?;
            let moist = self.moisture_wet_ppm.get(comp).copied().unwrap_or(0);
            if !(0..FULL_CLOSURE_PPM).contains(&moist) {
                return Err(CoreError::Invalid(format!(
                    "component {comp:?} moisture {moist} ppm out of [0, 1_000_000)"
                )));
            }
            let doc = self.doc_of_dry_ppm.get(comp).copied().unwrap_or(0);
            if !(0..=FULL_CLOSURE_PPM).contains(&doc) {
                return Err(CoreError::Invalid(format!(
                    "component {comp:?} DOC fraction {doc} ppm out of [0, 1_000_000]"
                )));
            }
        }
        if sum_ppm != FULL_CLOSURE_PPM {
            return Err(Refusal::new(
                RefCode::Ref105,
                format!(
                    "composition {} on basis {:?} sums to {sum_ppm} ppm != {FULL_CLOSURE_PPM} ppm \
                     (not closed on one basis; no silent renormalization)",
                    self.pack_id, self.basis
                ),
            )
            .into());
        }
        Ok(())
    }

    /// Canonical W0 EPA 2018 US MSW as-received composition vector with explicit `other = 2.9%`
    /// (`29_000 ppm`, closing strictly to `1_000_000 ppm` with zero silent renormalization; P09).
    pub fn canonical_w0_epa_2018_msw() -> CoreResult<Self> {
        let mut shares_ppm = BTreeMap::new();
        // Shares sum to exactly 1,000,000 ppm (100.00%):
        shares_ppm.insert("paper".into(), 231_000); // 23.1%
        shares_ppm.insert("food".into(), 216_000); // 21.6%
        shares_ppm.insert("yard_trimmings".into(), 121_000); // 12.1%
        shares_ppm.insert("plastics".into(), 122_000); // 12.2%
        shares_ppm.insert("metals".into(), 88_000); //  8.8%
        shares_ppm.insert("wood".into(), 62_000); //  6.2%
        shares_ppm.insert("rubber_leather_textiles".into(), 90_000); //  9.0%
        shares_ppm.insert("glass".into(), 41_000); //  4.1%
        shares_ppm.insert("other".into(), 29_000); //  2.9% (explicit W0 residual category)

        let mut moisture_wet_ppm = BTreeMap::new();
        moisture_wet_ppm.insert("paper".into(), 60_000); // 6.0% wet moisture
        moisture_wet_ppm.insert("food".into(), 700_000); // 70.0%
        moisture_wet_ppm.insert("yard_trimmings".into(), 600_000); // 60.0%
        moisture_wet_ppm.insert("plastics".into(), 20_000); // 2.0%
        moisture_wet_ppm.insert("metals".into(), 30_000); // 3.0%
        moisture_wet_ppm.insert("wood".into(), 200_000); // 20.0%
        moisture_wet_ppm.insert("rubber_leather_textiles".into(), 100_000); // 10.0%
        moisture_wet_ppm.insert("glass".into(), 20_000); // 2.0%
        moisture_wet_ppm.insert("other".into(), 100_000); // 10.0%

        // IPCC 2006 / EPA W0 DOC fractions on dry mass (paper = 42.55% dry ≈ 40% wet -> exact 400_000 ppm of dry):
        let mut doc_of_dry_ppm = BTreeMap::new();
        doc_of_dry_ppm.insert("paper".into(), 400_000); // 40.0% of dry paper is DOC
        doc_of_dry_ppm.insert("food".into(), 500_000); // 50.0% of dry food
        doc_of_dry_ppm.insert("yard_trimmings".into(), 490_000);
        doc_of_dry_ppm.insert("wood".into(), 430_000);
        doc_of_dry_ppm.insert("rubber_leather_textiles".into(), 240_000);
        doc_of_dry_ppm.insert("plastics".into(), 0);
        doc_of_dry_ppm.insert("metals".into(), 0);
        doc_of_dry_ppm.insert("glass".into(), 0);
        doc_of_dry_ppm.insert("other".into(), 0);

        let v = Self {
            pack_id: "w0:epa-2018-msw-as-received".into(),
            basis: MassBasis::AsReceived,
            shares_ppm,
            moisture_wet_ppm,
            doc_of_dry_ppm,
        };
        v.validate()?;
        Ok(v)
    }

    /// Reject attempting to use an agent-side composition vector as conserved per-load truth
    /// (`ADR-STREAM-02`, `FWASTE-REF-109`, exit 3).
    pub fn forbid_agent_side_conserved_truth(&self) -> CoreResult<()> {
        Err(Refusal::new(
            RefCode::Ref109,
            format!(
                "composition vector {} is an agent-side claim and cannot act as conserved truth \
                 (ADR-STREAM-02: conserved truth lives only in fwaste-sealer::truth)",
                self.pack_id
            ),
        )
        .into())
    }
}

/// Exact integer-microgram truth cohort vector (`INV-STREAM-2`, `GATE-STREAM-02`, `FWASTE-REF-119`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CohortTruthVector {
    pub cohort_id: String,
    pub support: ParcelSupport,
    /// Dry mass per component in exact integer µg (serialized as canonical decimal strings).
    pub dry_by_component_ug: BTreeMap<String, Decimal>,
    #[serde(with = "i128_str")]
    pub water_ug: i128,
    /// Remaining degradable organic carbon (DOC) per component in exact integer µg.
    pub doc_by_component_ug: BTreeMap<String, Decimal>,
}

fn dec_int(v: i128) -> CoreResult<Decimal> {
    Ok(Decimal::new(v, 0)?)
}

fn parse_ug(label: &str, d: Decimal) -> CoreResult<i128> {
    if d.scale() != 0 {
        return Err(Refusal::new(
            RefCode::Ref119,
            format!("truth {label} {d} is not an integer number of ug (INV-STREAM-2)"),
        )
        .into());
    }
    Ok(d.mantissa())
}

impl CohortTruthVector {
    /// Materialize an exact `CohortTruthVector` of `total_wet_ug` from a closed
    /// [`CompositionVector`] using exact largest-remainder allocation so `Σ dry + water == total_wet_ug`.
    pub fn from_closed_composition(
        cohort_id: impl Into<String>,
        support: ParcelSupport,
        total_wet_ug: i128,
        comp: &CompositionVector,
    ) -> CoreResult<Self> {
        comp.validate()?;
        let cohort_id = cohort_id.into();
        if cohort_id.trim().is_empty() {
            return Err(CoreError::Invalid("cohort_id must not be empty".into()));
        }
        if total_wet_ug < 0 {
            return Err(Refusal::new(
                RefCode::Ref119,
                format!("truth cohort {cohort_id} cannot have negative mass {total_wet_ug} ug"),
            )
            .into());
        }

        // Largest-remainder split of total_wet_ug across components by shares_ppm.
        let keys: Vec<String> = comp.shares_ppm.keys().cloned().collect();
        let mut wet_parts: Vec<i128> = Vec::with_capacity(keys.len());
        let mut rems: Vec<i128> = Vec::with_capacity(keys.len());
        let denom = i128::from(FULL_CLOSURE_PPM);
        for k in &keys {
            let num = total_wet_ug
                .checked_mul(i128::from(comp.shares_ppm[k]))
                .ok_or(ArithError::Overflow)?;
            wet_parts.push(num / denom);
            rems.push(num % denom);
        }
        let leftover = total_wet_ug - wet_parts.iter().sum::<i128>();
        let mut order: Vec<usize> = (0..keys.len()).collect();
        order.sort_by(|a, b| rems[*b].cmp(&rems[*a]).then(a.cmp(b)));
        for &idx in order.iter().take(usize::try_from(leftover).unwrap_or(0)) {
            wet_parts[idx] += 1;
        }

        let mut dry_by_component_ug = BTreeMap::new();
        let mut doc_by_component_ug = BTreeMap::new();
        let mut total_water_ug: i128 = 0;

        for (k, wet_k) in keys.into_iter().zip(wet_parts) {
            let moist_ppm = i128::from(comp.moisture_wet_ppm.get(&k).copied().unwrap_or(0));
            let water_k = Ratio::new(wet_k, 1)?
                .checked_mul(Ratio::new(moist_ppm, denom)?)?
                .round(Rounding::HalfEven);
            let dry_k = wet_k - water_k;
            total_water_ug = total_water_ug
                .checked_add(water_k)
                .ok_or(ArithError::Overflow)?;

            let doc_ppm = i128::from(comp.doc_of_dry_ppm.get(&k).copied().unwrap_or(0));
            let doc_k = Ratio::new(dry_k, 1)?
                .checked_mul(Ratio::new(doc_ppm, denom)?)?
                .round(Rounding::HalfEven);
            dry_by_component_ug.insert(k.clone(), dec_int(dry_k)?);
            if doc_k > 0 {
                doc_by_component_ug.insert(k, dec_int(doc_k)?);
            }
        }

        let vec = Self {
            cohort_id,
            support,
            dry_by_component_ug,
            water_ug: total_water_ug,
            doc_by_component_ug,
        };
        vec.check_inv_stream_2()?;
        if vec.total_mass_ug()? != total_wet_ug {
            return Err(Refusal::new(
                RefCode::Ref119,
                format!(
                    "truth construction breach: sum {} != target {total_wet_ug}",
                    vec.total_mass_ug()?
                ),
            )
            .into());
        }
        Ok(vec)
    }

    /// Total wet mass (`Σ dry_by_component + water`) in exact integer µg.
    pub fn total_mass_ug(&self) -> CoreResult<i128> {
        let mut sum = self.water_ug;
        for (c, d) in &self.dry_by_component_ug {
            let m = parse_ug(c, *d)?;
            sum = sum.checked_add(m).ok_or(ArithError::Overflow)?;
        }
        Ok(sum)
    }

    /// Total remaining degradable organic carbon (DOC) across all components in exact integer µg.
    pub fn total_doc_ug(&self) -> CoreResult<i128> {
        let mut sum: i128 = 0;
        for (c, d) in &self.doc_by_component_ug {
            let m = parse_ug(c, *d)?;
            sum = sum.checked_add(m).ok_or(ArithError::Overflow)?;
        }
        Ok(sum)
    }

    /// Enforce `INV-STREAM-2`: non-negative water, non-negative dry components, `0 <= doc <= dry`
    /// for every component; any violation raises `FWASTE-REF-119` (exit 8).
    pub fn check_inv_stream_2(&self) -> CoreResult<()> {
        if self.water_ug < 0 {
            return Err(Refusal::new(
                RefCode::Ref119,
                format!(
                    "cohort {} has negative water {} ug",
                    self.cohort_id, self.water_ug
                ),
            )
            .into());
        }
        for (c, d) in &self.dry_by_component_ug {
            let m = parse_ug(c, *d)?;
            if m < 0 {
                return Err(Refusal::new(
                    RefCode::Ref119,
                    format!(
                        "cohort {} has negative dry mass {m} ug for {c}",
                        self.cohort_id
                    ),
                )
                .into());
            }
        }
        for (c, d) in &self.doc_by_component_ug {
            let doc = parse_ug(c, *d)?;
            let dry = self
                .dry_by_component_ug
                .get(c)
                .map(|v| parse_ug(c, *v))
                .transpose()?
                .unwrap_or(0);
            if doc < 0 || doc > dry {
                return Err(Refusal::new(
                    RefCode::Ref119,
                    format!(
                        "cohort {} DOC ({doc} ug) exceeds dry mass ({dry} ug) for component {c}",
                        self.cohort_id
                    ),
                )
                .into());
            }
        }
        let _ = self.total_mass_ug()?;
        let _ = self.total_doc_ug()?;
        Ok(())
    }

    /// Verify `INV-STREAM-2` conservation across an event (`before == after + diverted` component by component).
    pub fn verify_conservation_event(
        before: &Self,
        remaining: &Self,
        diverted: &Self,
    ) -> CoreResult<()> {
        before.check_inv_stream_2()?;
        remaining.check_inv_stream_2()?;
        diverted.check_inv_stream_2()?;

        if before.water_ug != remaining.water_ug + diverted.water_ug {
            return Err(Refusal::new(
                RefCode::Ref119,
                format!(
                    "water conservation breach: before={} != remaining={} + diverted={}",
                    before.water_ug, remaining.water_ug, diverted.water_ug
                ),
            )
            .into());
        }

        let dry_keys: BTreeSet<&String> = before
            .dry_by_component_ug
            .keys()
            .chain(remaining.dry_by_component_ug.keys())
            .chain(diverted.dry_by_component_ug.keys())
            .collect();
        for k in dry_keys {
            let b = before
                .dry_by_component_ug
                .get(k)
                .map(|d| d.mantissa())
                .unwrap_or(0);
            let r = remaining
                .dry_by_component_ug
                .get(k)
                .map(|d| d.mantissa())
                .unwrap_or(0);
            let dv = diverted
                .dry_by_component_ug
                .get(k)
                .map(|d| d.mantissa())
                .unwrap_or(0);
            if b != r + dv {
                return Err(Refusal::new(
                    RefCode::Ref119,
                    format!(
                        "dry {k} conservation breach: before={b} != remaining={r} + diverted={dv}"
                    ),
                )
                .into());
            }
        }

        let doc_keys: BTreeSet<&String> = before
            .doc_by_component_ug
            .keys()
            .chain(remaining.doc_by_component_ug.keys())
            .chain(diverted.doc_by_component_ug.keys())
            .collect();
        for k in doc_keys {
            let b = before
                .doc_by_component_ug
                .get(k)
                .map(|d| d.mantissa())
                .unwrap_or(0);
            let r = remaining
                .doc_by_component_ug
                .get(k)
                .map(|d| d.mantissa())
                .unwrap_or(0);
            let dv = diverted
                .doc_by_component_ug
                .get(k)
                .map(|d| d.mantissa())
                .unwrap_or(0);
            if b != r + dv {
                return Err(Refusal::new(
                    RefCode::Ref119,
                    format!(
                        "DOC {k} conservation breach: before={b} != remaining={r} + diverted={dv}"
                    ),
                )
                .into());
            }
        }
        Ok(())
    }

    /// Divert `wet_divert_ug` of `component` (at `moisture_wet_ppm`) from this truth cohort,
    /// returning `(remaining_cohort, diverted_stream)` with exact DOC and wet-mass conservation
    /// (`GATE-STREAM-02`, `INV-STREAM-2`, `PX-WST-05`).
    pub fn divert_wet_component(
        &self,
        component: &str,
        wet_divert_ug: i128,
        moisture_wet_ppm: i64,
        diverted_id: impl Into<String>,
    ) -> CoreResult<(Self, Self)> {
        self.check_inv_stream_2()?;
        if wet_divert_ug < 0 {
            return Err(Refusal::new(
                RefCode::Ref119,
                format!("cannot divert negative mass {wet_divert_ug} ug of {component}"),
            )
            .into());
        }
        if !(0..FULL_CLOSURE_PPM).contains(&moisture_wet_ppm) {
            return Err(CoreError::Invalid(format!(
                "moisture_wet_ppm {moisture_wet_ppm} out of [0, 1_000_000)"
            )));
        }

        let denom = i128::from(FULL_CLOSURE_PPM);
        let water_div = Ratio::new(wet_divert_ug, 1)?
            .checked_mul(Ratio::new(i128::from(moisture_wet_ppm), denom)?)?
            .round(Rounding::HalfEven);
        let dry_div = wet_divert_ug - water_div;

        let dry_avail = self
            .dry_by_component_ug
            .get(component)
            .map(|d| parse_ug(component, *d))
            .transpose()?
            .unwrap_or(0);
        let doc_avail = self
            .doc_by_component_ug
            .get(component)
            .map(|d| parse_ug(component, *d))
            .transpose()?
            .unwrap_or(0);
        if dry_div > dry_avail || water_div > self.water_ug {
            return Err(Refusal::new(
                RefCode::Ref119,
                format!(
                    "diverting {dry_div} dry + {water_div} water of {component} exceeds available \
                     ({dry_avail} dry, {} water)",
                    self.water_ug
                ),
            )
            .into());
        }

        // Exact proportional DOC removal: doc_div = round(doc_avail * dry_div / dry_avail).
        let doc_div = if dry_avail == 0 || dry_div == 0 {
            0
        } else {
            Ratio::new(doc_avail, 1)?
                .checked_mul(Ratio::new(dry_div, dry_avail)?)?
                .round(Rounding::HalfEven)
        };

        let mut remaining = self.clone();
        remaining.water_ug -= water_div;
        remaining
            .dry_by_component_ug
            .insert(component.to_string(), dec_int(dry_avail - dry_div)?);
        if doc_avail > 0 {
            remaining
                .doc_by_component_ug
                .insert(component.to_string(), dec_int(doc_avail - doc_div)?);
        }

        let mut div_dry = BTreeMap::new();
        div_dry.insert(component.to_string(), dec_int(dry_div)?);
        let mut div_doc = BTreeMap::new();
        if doc_div > 0 {
            div_doc.insert(component.to_string(), dec_int(doc_div)?);
        }
        let diverted = Self {
            cohort_id: diverted_id.into(),
            support: self.support,
            dry_by_component_ug: div_dry,
            water_ug: water_div,
            doc_by_component_ug: div_doc,
        };

        Self::verify_conservation_event(self, &remaining, &diverted)?;
        Ok((remaining, diverted))
    }
}

/// Truth-vector runtime budget policy (`KILL-STREAM-TRUTH`, plan §52.1/§52.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TruthVectorSupportMode {
    PerLoadTruth,
    /// `KILL-STREAM-TRUTH` fallback when `truth_cpu / gym_runtime > 2.0`: cohort-year support only,
    /// still preserving exact DOC reduction under diversion!
    CohortYearFallback,
}

/// Evaluate `KILL-STREAM-TRUTH`: triggers `CohortYearFallback` when `truth_cpu_ms > 2 * gym_runtime_ms`.
pub fn select_truth_support_mode(truth_cpu_ms: u64, gym_runtime_ms: u64) -> TruthVectorSupportMode {
    if gym_runtime_ms == 0 || truth_cpu_ms > gym_runtime_ms.saturating_mul(2) {
        TruthVectorSupportMode::CohortYearFallback
    } else {
        TruthVectorSupportMode::PerLoadTruth
    }
}

/// Result of the **`GATE-STREAM-02`** 10,000 t paper diversion check (`BD-062`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GateStream02DiversionReport {
    pub support: ParcelSupport,
    #[serde(with = "i128_str")]
    pub initial_mass_ug: i128,
    #[serde(with = "i128_str")]
    pub diverted_paper_wet_ug: i128,
    #[serde(with = "i128_str")]
    pub remaining_mass_ug: i128,
    #[serde(with = "i128_str")]
    pub initial_doc_ug: i128,
    #[serde(with = "i128_str")]
    pub diverted_paper_doc_ug: i128,
    #[serde(with = "i128_str")]
    pub remaining_doc_ug: i128,
    #[serde(with = "i128_str")]
    pub doc_drop_error_ug: i128,
    #[serde(with = "i128_str")]
    pub mass_balance_error_ug: i128,
    pub report_digest: String,
}

/// Run the **`GATE-STREAM-02`** fixture: divert **10,000 t** of paper from a 100,000 t W0 MSW
/// landfill cohort and prove truth cohort DOC drops by **EXACTLY** the diverted paper DOC
/// (`doc_drop_error_ug == 0`) and `Σ components + water == mass` (`mass_balance_error_ug == 0`).
pub fn evaluate_gate_stream_02_divert_10kt_paper(
    support: ParcelSupport,
) -> CoreResult<GateStream02DiversionReport> {
    let comp = CompositionVector::canonical_w0_epa_2018_msw()?;
    let cohort_mass_ug = 100_000_i128 * UG_PER_T; // 100,000 t MSW (23,100 t paper)
    let divert_paper_ug = 10_000_i128 * UG_PER_T; // 10,000 t paper diverted (GATE-STREAM-02)
    let paper_moist_ppm = comp.moisture_wet_ppm["paper"];

    let initial = CohortTruthVector::from_closed_composition(
        "cohort:2027-msw",
        support,
        cohort_mass_ug,
        &comp,
    )?;
    let (remaining, diverted) = initial.divert_wet_component(
        "paper",
        divert_paper_ug,
        paper_moist_ppm,
        "mrf:diverted-paper-10kt",
    )?;

    let initial_mass_ug = initial.total_mass_ug()?;
    let remaining_mass_ug = remaining.total_mass_ug()?;
    let diverted_mass_ug = diverted.total_mass_ug()?;
    let initial_doc_ug = initial.total_doc_ug()?;
    let remaining_doc_ug = remaining.total_doc_ug()?;
    let diverted_doc_ug = diverted.total_doc_ug()?;

    let doc_drop_error_ug = (initial_doc_ug - remaining_doc_ug) - diverted_doc_ug;
    let mass_balance_error_ug = initial_mass_ug - (remaining_mass_ug + diverted_mass_ug);

    let payload = serde_json::json!({
        "support": support,
        "initial_mass_ug": initial_mass_ug.to_string(),
        "diverted_paper_wet_ug": diverted_mass_ug.to_string(),
        "remaining_mass_ug": remaining_mass_ug.to_string(),
        "initial_doc_ug": initial_doc_ug.to_string(),
        "diverted_paper_doc_ug": diverted_doc_ug.to_string(),
        "remaining_doc_ug": remaining_doc_ug.to_string(),
        "doc_drop_error_ug": doc_drop_error_ug.to_string(),
        "mass_balance_error_ug": mass_balance_error_ug.to_string(),
    });
    let report_digest = sha256_prefixed(&to_canonical_bytes(&payload)?);

    Ok(GateStream02DiversionReport {
        support,
        initial_mass_ug,
        diverted_paper_wet_ug: diverted_mass_ug,
        remaining_mass_ug,
        initial_doc_ug,
        diverted_paper_doc_ug: diverted_doc_ug,
        remaining_doc_ug,
        doc_drop_error_ug,
        mass_balance_error_ug,
        report_digest,
    })
}
