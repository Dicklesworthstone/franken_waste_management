//! Checks that depend on both the TSV claims and the W0 sidecar (ADR-MAT-02, ADR-MAT-08).
use super::{
    PackClaim, WastedbRefusal, WastedbResult, WastedbSidecar, codes, parse_exact_decimal_ratio,
};
use crate::ratio::Ratio;
use crate::units::{UG_PER_KG, UG_PER_LB, VolumeUnit};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

const LINK: &str = "market_index_link";

fn mismatch(cause: impl Into<String>) -> WastedbRefusal {
    WastedbRefusal::new(codes::REF_BUNDLE_MISMATCH, cause)
}

// The density, moisture and limits for a grade must refer to the same
// material. Checking just the claim named in the sidecar misses split cards.
pub(super) fn validate_grades(claims: &BTreeMap<String, PackClaim>) -> WastedbResult<()> {
    let mut materials = BTreeMap::new();
    let mut grades = BTreeMap::new();
    for c in claims
        .values()
        .filter(|c| matches!(c.family.as_str(), "paper_occ" | "ferrous"))
    {
        let grade = c.axis_map().remove("grade").ok_or_else(|| {
            WastedbRefusal::new(
                codes::REF_MISSING_BASIS_OR_AXIS,
                format!("W0 grade claim {:?} needs a grade axis", c.claim_id),
            )
        })?;
        if let Some(previous) = materials.insert((&c.family, grade.clone()), &c.material_id)
            && previous != &c.material_id
        {
            return Err(mismatch(format!(
                "grade {grade:?} refers to both {previous:?} and {:?} at claim {:?}",
                c.material_id, c.claim_id
            )));
        }
        if let Some(previous) = grades.insert((&c.family, &c.material_id), grade.clone())
            && previous != grade
        {
            return Err(mismatch(format!(
                "material {:?} has grades {previous:?} and {grade:?} at claim {:?}",
                c.material_id, c.claim_id
            )));
        }
    }
    Ok(())
}

pub(super) fn validate_entries(
    sidecar: &WastedbSidecar,
    claims: &BTreeMap<String, PackClaim>,
) -> WastedbResult<()> {
    if sidecar.schema_version != "wastedb-ext-v1"
        || sidecar.evaluator_version != "fwaste-wastedb-v1"
    {
        return Err(mismatch(format!(
            "unsupported sidecar schema {:?} or evaluator {:?}, expected wastedb-ext-v1 and fwaste-wastedb-v1",
            sidecar.schema_version, sidecar.evaluator_version
        )));
    }
    let mut seen = BTreeSet::new();
    for entry in &sidecar.entries {
        let id = entry.claim_id.as_str();
        let kind = entry.kind.as_str();
        let claim = claims.get(id).ok_or_else(|| {
            mismatch(format!(
                "sidecar entry references unknown claim_id {id:?} (broken bundle foreign key)"
            ))
        })?;
        if !seen.insert((id, kind)) {
            return Err(mismatch(format!(
                "duplicate {kind:?} sidecar entry for {id:?}"
            )));
        }
        // The W0 evaluator understands exactly these payloads. An arbitrary
        // object cannot satisfy a required field or hide an extra price here.
        match kind {
            LINK => validate_link(claim, &entry.payload)?,
            "categorical" => validate_grade(claim, &entry.payload)?,
            "us_source_literal" => validate_literal(claim, &entry.payload)?,
            _ => {
                return Err(mismatch(format!(
                    "unknown W0 sidecar kind {kind:?} for {id:?}"
                )));
            }
        }
    }
    for claim in claims.values().filter(|c| c.property == LINK) {
        if !seen.contains(&(claim.claim_id.as_str(), LINK)) {
            return Err(mismatch(format!(
                "missing market index link for {:?}",
                claim.claim_id
            )));
        }
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Grade<'a> {
    Paper {
        grade_spec: &'a str,
        sortable_class: &'a str,
    },
    Ferrous {
        grade_spec: &'a str,
        magnetic_class: &'a str,
    },
}

fn validate_grade(claim: &PackClaim, payload: &serde_json::Value) -> WastedbResult<()> {
    let invalid = || {
        mismatch(format!(
            "missing or incompatible grade fields for {:?}",
            claim.claim_id
        ))
    };
    let axes = claim.axis_map();
    let grade = axes.get("grade").ok_or_else(invalid)?;
    let fields = Grade::deserialize(payload).map_err(|_| invalid())?;
    let matches = match (claim.family.as_str(), fields) {
        (
            "paper_occ",
            Grade::Paper {
                grade_spec,
                sortable_class,
            },
        ) => {
            // The W0 paper axes use a grade number (OCC-11, MP-54, ...)
            // or a named grade (SOP, ONP). Match a whole identifier.
            let name = grade
                .rsplit_once('-')
                .map_or_else(|| grade.clone(), |(_, number)| format!("#{number}"));
            !sortable_class.trim().is_empty() && grade_spec.split_whitespace().any(|s| s == name)
        }
        (
            "ferrous",
            Grade::Ferrous {
                grade_spec,
                magnetic_class,
            },
        ) => {
            !magnetic_class.trim().is_empty()
                && grade.strip_prefix("ReMA-").is_some_and(|number| {
                    !number.is_empty() && grade_spec.strip_prefix("ISRI-") == Some(number)
                })
        }
        _ => false,
    };
    if !matches {
        return Err(invalid());
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UsLiteral<'a> {
    literal: &'a str,
    note: Option<&'a str>,
}

fn validate_literal(claim: &PackClaim, payload: &serde_json::Value) -> WastedbResult<()> {
    let invalid = || {
        mismatch(format!(
            "invalid W0 density source literal for {:?}",
            claim.claim_id
        ))
    };
    let source = UsLiteral::deserialize(payload).map_err(|_| invalid())?;
    let raw = source.literal.strip_suffix(" lb/cy").ok_or_else(invalid)?;
    let pounds = parse_exact_decimal_ratio(raw).map_err(|_| invalid())?;
    if source.note.is_some_and(|s| s.trim().is_empty()) || pounds <= Ratio::ZERO {
        return Err(invalid());
    }
    if claim.unit != "kg/m3" {
        return Err(WastedbRefusal::new(
            codes::REF_OUTSIDE_VALIDITY,
            format!(
                "source in lb/cy cannot describe {:?} in {:?}",
                claim.claim_id, claim.unit
            ),
        ));
    }
    // One missing bound withholds a point at query time (REF-202), but the
    // other still constrains both the rounded SI estimate and the US source.
    let outside = || {
        WastedbRefusal::new(
            codes::REF_OUTSIDE_VALIDITY,
            format!("invalid density interval for {:?}", claim.claim_id),
        )
    };
    let read = |s: &str| parse_exact_decimal_ratio(s).map_err(|_| outside());
    let bound = |raw: &str| {
        if raw.eq_ignore_ascii_case("unstated") {
            Ok(None)
        } else {
            read(raw).map(Some)
        }
    };
    let lo = bound(&claim.uncertainty_low)?;
    let hi = bound(&claim.uncertainty_high)?;
    if lo.is_none() && hi.is_none() {
        return Ok(());
    }
    let point = read(&claim.value)?;
    let excludes = |value: Ratio| {
        lo.is_some_and(|lower| value < lower) || hi.is_some_and(|upper| value > upper)
    };
    if point <= Ratio::ZERO
        || lo.is_some_and(|lower| lower <= Ratio::ZERO)
        || lo == hi
        || excludes(point)
    {
        return Err(outside());
    }
    let density = Ratio::new(UG_PER_LB, UG_PER_KG)
        .and_then(|kg| kg.checked_mul(VolumeUnit::M3.cm3_per_unit()))
        .and_then(|scaled| scaled.checked_div(VolumeUnit::Cy.cm3_per_unit()))
        .and_then(|per_lb| pounds.checked_mul(per_lb))
        .map_err(|_| invalid())?;
    if excludes(density) {
        return Err(mismatch(format!(
            "source for {:?} in lb/cy falls outside its stated kg/m3 interval",
            claim.claim_id
        )));
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MarketLink<'a> {
    opaque_id: &'a str,
    unit_basis: &'a str,
    licence_tier: &'a str,
}

// The W0 links identify a reference year and a positive index base.
// A currency per unit of mass would turn the link into a price basis.
fn index_basis(raw: &str) -> bool {
    let Some((year, base)) = raw.strip_prefix("index_").and_then(|s| s.split_once('_')) else {
        return false;
    };
    year.len() == 4
        && [year, base]
            .iter()
            .all(|s| s.bytes().all(|b| b.is_ascii_digit()) && s.bytes().any(|b| b != b'0'))
}

fn validate_link(claim: &PackClaim, payload: &serde_json::Value) -> WastedbResult<()> {
    let id = &claim.claim_id;
    let invalid = || mismatch(format!("market index link does not match TSV claim {id:?}"));
    let link = MarketLink::deserialize(payload)
        .map_err(|e| mismatch(format!("invalid market index link for {id:?}: {e}")))?;
    let axes = claim.axis_map();
    let publisher = axes.get("publisher").ok_or_else(invalid)?;
    let series = axes.get("series").ok_or_else(invalid)?;
    if claim.property != LINK
        || claim.family != "markets"
        || claim.basis != "index_opaque"
        || claim.unit != "index_link"
        || link.opaque_id != format!("{publisher}:{series}")
        || link.licence_tier != claim.licence_tier
        || !index_basis(link.unit_basis)
    {
        return Err(invalid());
    }
    // The numeric slots of an opaque link are zero markers. Quotes belong in separate claims.
    for field in [
        &claim.value,
        &claim.uncertainty_low,
        &claim.uncertainty_high,
    ] {
        if !parse_exact_decimal_ratio(field)?.is_zero() {
            return Err(WastedbRefusal::new(
                codes::REF_PRICE_IN_PACK,
                format!(
                    "market index link {id:?} carries a numeric quote instead of a zero marker"
                ),
            ));
        }
    }
    Ok(())
}
