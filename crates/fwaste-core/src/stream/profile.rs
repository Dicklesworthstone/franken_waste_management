//! Special-waste profiles and acceptance screens (`BD-063`, `ADR-STREAM-06`, `FWASTE-REF-808`,
//! `FWASTE-REF-443`, `FWASTE-REF-494`, `FWASTE-REF-141`, `FWASTE-REF-906`).
//!
//! Guarantees:
//! - A special-waste profile is evidence on file (`OnFile`, `Expired`, `Missing`) — NEVER a
//!   hazardous or acceptance determination (`ProfileApprovalState` cannot represent `Determined`).
//! - Unprofiled, missing, or expired special waste is refused with `FWASTE-REF-808` (exit 3, next
//!   `fwaste accept screen --profile`).
//! - Requesting a hazardous determination or profile approval is refused with `FWASTE-REF-443`
//!   (exit 3, next `fwaste stream profile show <id>`).
//! - Any narrative wording claiming `"acceptable waste"` or `"non-hazardous"` is caught by
//!   [`crate::wording::check`] (`FWASTE-REF-494`, exit 3).
//! - `no_claim.waste_acceptance_determination` is ALWAYS `false` (`NoClaimFlags::NONE`).

use crate::ids::{ClaimId, SiteId};
use crate::ratio::{Ratio, Rounding};
use crate::refusal::{RefCode, Refusal};
use crate::stream::{i128_str, ratio_to_decimal, sha256_prefixed};
use crate::time::Date;
use crate::units::{AufKind, MassBasis, VolumeState};
use crate::wording;
use crate::{CoreError, CoreResult};
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::exact::Decimal;
use fwaste_wire::noclaim::NoClaimFlags;
use serde::{Deserialize, Serialize};

/// Maximum JSON size accepted by [`parse_special_waste_profile_json`] (1 MiB).
pub const MAX_PROFILE_JSON_BYTES: usize = 1024 * 1024;

/// Profile documentation state (`ADR-STREAM-06`): strictly `OnFile | Expired | Missing`, NEVER `Determined`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileApprovalState {
    OnFile,
    Expired,
    Missing,
}

/// Wire-serializable density interval claim in short tons per cubic yard (`st/cy`) at a named
/// [`VolumeState`] (`ADR-CORE-03`, `FWASTE-REF-141`, `FWASTE-REF-906`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DensityIntervalSpec {
    pub claim_id: ClaimId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume_state: Option<VolumeState>,
    pub support: String,
    pub lo_st_per_cy: Decimal,
    pub hi_st_per_cy: Decimal,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auf_kind: Option<AufKind>,
}

impl DensityIntervalSpec {
    /// Validate volume state (`FWASTE-REF-141`), airspace AUF declaration (`FWASTE-REF-906`),
    /// and strictly positive ordered interval `0 < lo <= hi`.
    pub fn validate(&self) -> CoreResult<(Ratio, Ratio)> {
        let Some(state) = self.volume_state else {
            return Err(Refusal::new(
                RefCode::Ref141,
                format!(
                    "density claim {} lacks a named VolumeState (ADR-CORE-03)",
                    self.claim_id
                ),
            )
            .into());
        };
        if state.is_airspace() && self.auf_kind.is_none() {
            return Err(Refusal::new(
                RefCode::Ref906,
                format!(
                    "airspace density claim {} at state {state:?} requires a declared AufKind",
                    self.claim_id
                ),
            )
            .into());
        }
        if self.support.trim().is_empty() {
            return Err(CoreError::Invalid(
                "DensityIntervalSpec support must not be empty".into(),
            ));
        }
        let lo = Ratio::from_decimal(self.lo_st_per_cy)?;
        let hi = Ratio::from_decimal(self.hi_st_per_cy)?;
        if lo <= Ratio::ZERO || lo > hi {
            return Err(CoreError::Invalid(format!(
                "density interval [{}, {}] st/cy must satisfy 0 < lo <= hi",
                self.lo_st_per_cy, self.hi_st_per_cy
            )));
        }
        Ok((lo, hi))
    }
}

/// Special-waste profile stored as evidence on file (`ADR-STREAM-06`, §14.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpecialWasteProfile {
    pub id: String,
    pub generator_token: String,
    pub stream_name: String,
    pub process_claim: ClaimId,
    pub analytical_claims: Vec<ClaimId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub density: Option<DensityIntervalSpec>,
    pub moisture_basis: MassBasis,
    pub approval: ProfileApprovalState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_on: Option<Date>,
}

impl SpecialWasteProfile {
    /// Validate structural invariants on this profile.
    pub fn validate(&self) -> CoreResult<()> {
        if self.id.trim().is_empty()
            || self.generator_token.trim().is_empty()
            || self.stream_name.trim().is_empty()
        {
            return Err(CoreError::Invalid(
                "SpecialWasteProfile id, generator_token, and stream_name must not be empty".into(),
            ));
        }
        if let Some(d) = &self.density {
            let _ = d.validate()?;
        }
        Ok(())
    }

    /// Verify the profile is currently on file and unexpired as of `as_of`; otherwise refuse with
    /// `FWASTE-REF-808` (exit 3, next `fwaste accept screen --profile`).
    pub fn require_on_file(&self, as_of: Date) -> CoreResult<()> {
        self.validate()?;
        if self.approval != ProfileApprovalState::OnFile {
            return Err(Refusal::new(
                RefCode::Ref808,
                format!(
                    "special-waste profile {} has state {:?}, not OnFile (ADR-STREAM-06)",
                    self.id, self.approval
                ),
            )
            .into());
        }
        if let Some(exp) = self.expires_on
            && exp < as_of
        {
            return Err(Refusal::new(
                RefCode::Ref808,
                format!(
                    "special-waste profile {} expired on {} (as_of={as_of}); refresh profile before screening",
                    self.id, exp
                ),
            )
            .into());
        }
        if self.analytical_claims.is_empty() {
            return Err(Refusal::new(
                RefCode::Ref808,
                format!(
                    "special-waste profile {} has zero analytical claims on file",
                    self.id
                ),
            )
            .into());
        }
        Ok(())
    }
}

/// Strict parser for [`SpecialWasteProfile`] JSON (fuzz-hardened: bounded size, UTF-8, `deny_unknown_fields`).
pub fn parse_special_waste_profile_json(bytes: &[u8]) -> CoreResult<SpecialWasteProfile> {
    if bytes.is_empty() {
        return Err(CoreError::Invalid(
            "special-waste profile JSON must not be empty".into(),
        ));
    }
    if bytes.len() > MAX_PROFILE_JSON_BYTES {
        return Err(CoreError::Invalid(format!(
            "special-waste profile JSON ({} bytes) exceeds limit ({MAX_PROFILE_JSON_BYTES})",
            bytes.len()
        )));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|e| CoreError::Invalid(format!("special-waste profile JSON not UTF-8: {e}")))?;
    let profile: SpecialWasteProfile = serde_json::from_str(text)
        .map_err(|e| CoreError::Invalid(format!("invalid special-waste profile JSON: {e}")))?;
    profile.validate()?;
    Ok(profile)
}

/// Economic acceptance-screen input (`BD-063`, `ADR-STREAM-06`, E124 marginal `$/cy` & λ screen).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AcceptanceScreenInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<SpecialWasteProfile>,
    pub site_id: SiteId,
    pub as_of: Date,
    /// Gate fee in micro-USD per short ton (e.g., `$45.00/st` -> `45_000_000`).
    #[serde(with = "i128_str")]
    pub gate_fee_per_st_micros: i128,
    /// Variable opex in micro-USD per short ton (e.g., `$5.00/st` -> `5_000_000`).
    #[serde(with = "i128_str")]
    pub var_opex_per_st_micros: i128,
    /// Lower bound of airspace shadow price λ in micro-USD per cubic yard (`$/cy`).
    #[serde(with = "i128_str")]
    pub lambda_lo_per_cy_micros: i128,
    /// Upper bound of airspace shadow price λ in micro-USD per cubic yard (`$/cy`).
    #[serde(with = "i128_str")]
    pub lambda_hi_per_cy_micros: i128,
    /// Requesting a hazardous determination or profile approval MUST refuse (`FWASTE-REF-443`).
    #[serde(default)]
    pub request_hazardous_determination: bool,
    /// Optional operator narrative checked against wording guards (`FWASTE-REF-494`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub narrative_note: Option<String>,
}

/// Economic screen verdict across the λ and density intervals (NEVER a waste-acceptance determination!).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AcceptanceScreenRegime {
    RobustPositiveContribution,
    RobustNegativeContribution,
    IndeterminateAcrossLambda,
}

/// Output of [`screen_special_waste_acceptance`] (`BD-063`, `ADR-STREAM-06`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AcceptanceScreenResult {
    pub profile_id: String,
    pub site_id: SiteId,
    pub as_of: Date,
    pub contribution_per_cy_lo_usd: Decimal,
    pub contribution_per_cy_hi_usd: Decimal,
    pub net_vs_lambda_lo_usd_per_cy: Decimal,
    pub net_vs_lambda_hi_usd_per_cy: Decimal,
    pub regime: AcceptanceScreenRegime,
    /// Strictly `NoClaimFlags::NONE` (`waste_acceptance_determination = false` ALWAYS).
    pub no_claim: NoClaimFlags,
    pub disclaimer: String,
    pub screen_digest: String,
}

/// Screen a special-waste profile economically against marginal `$/cy` and λ (`BD-063`, `ADR-STREAM-06`).
///
/// Refuses:
/// - `FWASTE-REF-443` (exit 3, next `fwaste stream profile show <id>`): if hazardous determination or
///   profile approval is requested;
/// - `FWASTE-REF-808` (exit 3, next `fwaste accept screen --profile`): if profile is missing, not
///   `OnFile`, expired, or lacks analytical claims;
/// - `FWASTE-REF-494` (exit 3): if `narrative_note` contains forbidden acceptance/hazardous wording;
/// - `FWASTE-REF-141` / `FWASTE-REF-906`: if profile density lacks a named state or airspace AUF.
pub fn screen_special_waste_acceptance(
    input: &AcceptanceScreenInput,
) -> CoreResult<AcceptanceScreenResult> {
    if input.request_hazardous_determination {
        let pid = input
            .profile
            .as_ref()
            .map(|p| p.id.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("unprofiled");
        return Err(Refusal::new(
            RefCode::Ref443,
            format!(
                "hazardous determination or profile approval requested for {pid}; \
                 FrankenWaste never makes waste-acceptance determinations (ADR-STREAM-06)"
            ),
        )
        .with_arg("<id>", pid)
        .into());
    }

    let Some(profile) = &input.profile else {
        return Err(Refusal::new(
            RefCode::Ref808,
            format!(
                "unprofiled special waste submitted to site {} (ADR-STREAM-06)",
                input.site_id
            ),
        )
        .into());
    };
    profile.require_on_file(input.as_of)?;

    if let Some(note) = &input.narrative_note {
        // Guard against forbidden acceptance/compliance wording (`FWASTE-REF-494`, etc.).
        wording::check(note)?;
    }

    if input.lambda_lo_per_cy_micros > input.lambda_hi_per_cy_micros {
        return Err(CoreError::Invalid(format!(
            "lambda interval [{}, {}] micro-USD/cy is inverted",
            input.lambda_lo_per_cy_micros, input.lambda_hi_per_cy_micros
        )));
    }

    let Some(density_spec) = &profile.density else {
        return Err(Refusal::new(
            RefCode::Ref141,
            format!(
                "special-waste profile {} lacks a state-named density claim for $/cy screening",
                profile.id
            ),
        )
        .into());
    };
    let (dens_lo, dens_hi) = density_spec.validate()?;

    let unit_contrib_usd = Ratio::new(
        input.gate_fee_per_st_micros - input.var_opex_per_st_micros,
        1_000_000,
    )?;
    let contrib_cy_a = unit_contrib_usd.checked_mul(dens_lo)?;
    let contrib_cy_b = unit_contrib_usd.checked_mul(dens_hi)?;
    let (contrib_cy_lo, contrib_cy_hi) = if contrib_cy_a <= contrib_cy_b {
        (contrib_cy_a, contrib_cy_b)
    } else {
        (contrib_cy_b, contrib_cy_a)
    };

    let lam_lo = Ratio::new(input.lambda_lo_per_cy_micros, 1_000_000)?;
    let lam_hi = Ratio::new(input.lambda_hi_per_cy_micros, 1_000_000)?;
    let net_lo = contrib_cy_lo.checked_sub(lam_hi)?;
    let net_hi = contrib_cy_hi.checked_sub(lam_lo)?;

    let regime = if net_lo > Ratio::ZERO {
        AcceptanceScreenRegime::RobustPositiveContribution
    } else if net_hi < Ratio::ZERO {
        AcceptanceScreenRegime::RobustNegativeContribution
    } else {
        AcceptanceScreenRegime::IndeterminateAcrossLambda
    };

    let contribution_per_cy_lo_usd = ratio_to_decimal(contrib_cy_lo, 2, Rounding::HalfEven)?;
    let contribution_per_cy_hi_usd = ratio_to_decimal(contrib_cy_hi, 2, Rounding::HalfEven)?;
    let net_vs_lambda_lo_usd_per_cy = ratio_to_decimal(net_lo, 2, Rounding::HalfEven)?;
    let net_vs_lambda_hi_usd_per_cy = ratio_to_decimal(net_hi, 2, Rounding::HalfEven)?;

    let disclaimer = format!(
        "profile {} on file for economic screening only; no acceptance or hazardous determination claimed",
        profile.id
    );
    // Double-check our own disclaimer never trips wording guards!
    wording::check(&disclaimer)?;

    let payload = serde_json::json!({
        "profile_id": profile.id,
        "site_id": input.site_id,
        "as_of": input.as_of,
        "contribution_per_cy_lo_usd": contribution_per_cy_lo_usd,
        "contribution_per_cy_hi_usd": contribution_per_cy_hi_usd,
        "net_vs_lambda_lo_usd_per_cy": net_vs_lambda_lo_usd_per_cy,
        "net_vs_lambda_hi_usd_per_cy": net_vs_lambda_hi_usd_per_cy,
        "regime": regime,
        "no_claim": NoClaimFlags::NONE,
    });
    let screen_digest = sha256_prefixed(&to_canonical_bytes(&payload)?);

    Ok(AcceptanceScreenResult {
        profile_id: profile.id.clone(),
        site_id: input.site_id.clone(),
        as_of: input.as_of,
        contribution_per_cy_lo_usd,
        contribution_per_cy_hi_usd,
        net_vs_lambda_lo_usd_per_cy,
        net_vs_lambda_hi_usd_per_cy,
        regime,
        no_claim: NoClaimFlags::NONE,
        disclaimer,
        screen_digest,
    })
}
