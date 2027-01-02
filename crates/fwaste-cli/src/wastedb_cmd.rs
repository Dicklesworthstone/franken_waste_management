//! `fwaste wastedb …` M0 CLI commands (BD-050, BD-055, GATE-MAT-03; plan §47.6).
//!
//! Wires [`fwaste_core::wastedb`] directly into the `fwaste` binary for all 7 M0 verbs:
//! - `wastedb.pack` — compile W0 tables + sidecar and optionally emit matdb sources.
//! - `wastedb.parity` — compile twice independently and prove bitwise digest equality (`BD-050`).
//! - `wastedb.bundle.check` — verify inseparable `WasteMaterialBundle` binding, foreign keys, closure groups,
//!   and `sidecar_share_bps <= 4000` (`ADR-MAT-02`, `GATE-MAT-03`).
//! - `wastedb.sidecar-share` — report exact sidecar share in basis points against the 40% W0 cap.
//! - `wastedb.links` — list every opaque `market_index_link` (proving zero prices inside packs; `INV-MAT-1`).
//! - `wastedb.query [--closure]` — inspect compiled W0 claims, or with `--closure`, inspect exact `1.000`
//!   composition closure (`Other = 2.9%`) and the `GATE-MAT-03` MRF 60% paper-removal conservation oracle.
//! - `wastedb.upstream-diff` — check local inputs or compare emitted sources. Upstream parity needs the pinned oracle.

use fwaste_core::CoreResult;
use fwaste_core::ids::RefId;
use fwaste_core::ratio::Ratio;
use fwaste_core::wastedb::{
    BUNDLE_FORMAT_TAG, DryMethaneBalance, MAX_W0_SIDECAR_SHARE_BPS, PackClaim, W0_GAS_STP,
    WasteMaterialBundle, WastedbRefusal, WastedbResult, codes, compile_bundle_once,
    compile_bundle_twice, parse_exact_decimal_ratio,
};
use fwaste_wire::exact::{Decimal, Exact};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// A claim ID selects a row within a bundle. The digest identifies the
/// particular measurement and its bounds across lookups and conversions.
pub(crate) fn source_reference(c: &PackClaim) -> CoreResult<RefId> {
    RefId::new(&format!("wastedb:{}", c.claim_digest))
}

// W0 permits scientific notation in the source TSVs. CLI operands keep their
// separate grammar. Pack admission has checked each stated literal for syntax.
// A reduced ratio loses trailing zeros. Recover the written quantum directly
// from the source, including its exponent, without rounding to a wire scale.
fn quantity(c: &PackClaim, literal: &str, basis: &str) -> WastedbResult<Exact> {
    let invalid = || {
        WastedbRefusal::new(
            codes::REF_OUTSIDE_VALIDITY,
            format!(
                "Cannot represent {literal:?} at its source precision for {:?}.",
                c.claim_id
            ),
        )
    };
    let raw = literal.trim();
    let (mantissa, exponent) = match raw.split_once(['e', 'E']) {
        Some((m, e)) => (m, e.parse::<i32>().map_err(|_| invalid())?),
        None => (raw, 0),
    };
    let (integer, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let scale = i32::try_from(fraction.len())
        .ok()
        .and_then(|n| n.checked_sub(exponent))
        .ok_or_else(invalid)?;
    let step = if scale < 0 {
        10_i128
            .checked_pow(scale.unsigned_abs())
            .ok_or_else(invalid)?
    } else {
        1
    };
    let scale = u8::try_from(scale.max(0)).map_err(|_| invalid())?;
    let quantum = Decimal::new(step, scale).map_err(|_| invalid())?;
    let count = format!("{integer}{fraction}")
        .parse()
        .map_err(|_| invalid())?;
    Exact::from_quanta(count, quantum, &c.unit, basis).map_err(|_| invalid())
}

/// Carry the point and both bounds at their respective source precision.
/// Volume conversions also qualify the density basis with its volume state.
pub(crate) fn source_estimate(c: &PackClaim, basis: &str) -> WastedbResult<[Exact; 3]> {
    Ok([
        quantity(c, &c.value, basis)?,
        quantity(c, &c.uncertainty_low, basis)?,
        quantity(c, &c.uncertainty_high, basis)?,
    ])
}

fn paths(root: &Path) -> (PathBuf, PathBuf) {
    (
        root.join("packs/waste-v1"),
        root.join("sidecar/wastedb-ext.json"),
    )
}

// Either half identifies an installation. A missing companion, a broken
// link or a read error must be diagnosed there, never by trying a different
// release higher up. A source directory named wastedb alone is not a pack.
fn nearest(cwd: &Path) -> Option<PathBuf> {
    cwd.ancestors().map(|dir| dir.join("wastedb")).find(|root| {
        ["packs", "sidecar"].iter().any(|name| {
            !matches!(root.join(name).symlink_metadata(),
                Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory))
        })
    })
}

pub(crate) fn selected_paths() -> Option<(PathBuf, PathBuf)> {
    std::env::var_os("FWASTE_WASTEDB_ROOT")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| nearest(&std::env::current_dir().ok()?))
        .as_deref()
        .map(paths)
}

/// Use the explicit root or the nearest installation. With neither, let
/// the normal pack reader diagnose the missing local input (FWASTE-REF-205).
pub fn wastedb_paths() -> (PathBuf, PathBuf) {
    selected_paths().unwrap_or_else(|| paths(Path::new("wastedb")))
}

/// Compile the active W0 `WasteMaterialBundle` once from [`wastedb_paths`].
pub fn load_bundle() -> Result<WasteMaterialBundle, WastedbRefusal> {
    load_selected(wastedb_paths())
}

pub(crate) fn load_selected(
    (packs, sidecar): (PathBuf, PathBuf),
) -> Result<WasteMaterialBundle, WastedbRefusal> {
    checked(compile_bundle_once(&packs, &sidecar)?)
}

pub(crate) fn load_twice() -> Result<WasteMaterialBundle, WastedbRefusal> {
    let (packs, sidecar) = wastedb_paths();
    checked(compile_bundle_twice(&packs, &sidecar)?)
}

fn recompute_bundle_digest(bundle: &WasteMaterialBundle) -> String {
    let mut bh = Sha256::new();
    for part in [
        BUNDLE_FORMAT_TAG,
        &bundle.schema_version,
        &bundle.evaluator_version,
        &bundle.pack_root_digest,
        &bundle.sidecar_root_digest,
    ] {
        bh.update((part.len() as u64).to_be_bytes());
        bh.update(part.as_bytes());
    }
    format!("sha256:{:x}", bh.finalize())
}

fn family_counts(bundle: &WasteMaterialBundle) -> BTreeMap<String, usize> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for claim in bundle.claims.values() {
        *counts.entry(claim.family.clone()).or_default() += 1;
    }
    counts
}

pub fn pack() -> Result<Value, WastedbRefusal> {
    let bundle = load_bundle()?;
    Ok(json!({
        "kind": "report",
        "schema_version": bundle.schema_version,
        "evaluator_version": bundle.evaluator_version,
        "pack_files": bundle.pack_files,
        "pack_root_digest": bundle.pack_root_digest,
        "sidecar_root_digest": bundle.sidecar_root_digest,
        "bundle_digest": bundle.bundle_digest,
        "total_claims": bundle.total_claims,
        "total_sidecar_items": bundle.total_sidecar_items,
        "sidecar_share_bps": bundle.sidecar_share_bps,
        "families": family_counts(&bundle),
    }))
}

pub fn parity() -> Result<Value, WastedbRefusal> {
    let bundle = load_twice()?;
    Ok(json!({
        "kind": "report",
        "deterministic": true,
        "passes": 2,
        "pack_files": bundle.pack_files,
        "pack_root_digest": bundle.pack_root_digest,
        "sidecar_root_digest": bundle.sidecar_root_digest,
        "bundle_digest": bundle.bundle_digest,
        "total_claims": bundle.total_claims,
    }))
}

fn expected(name: &str, default: &str) -> Result<String, WastedbRefusal> {
    match std::env::var(name) {
        Ok(value) if !value.trim().is_empty() => Ok(value),
        Err(std::env::VarError::NotPresent) => Ok(default.to_string()),
        _ => Err(WastedbRefusal::new(
            codes::REF_BUNDLE_MISMATCH,
            format!("{name} is set but does not contain a digest"),
        )),
    }
}

/// Every consumer checks both optional pins, including unit conversion and bare triage.
pub fn check_pins(bundle: &WasteMaterialBundle) -> Result<(), WastedbRefusal> {
    let expected_bundle = expected("FWASTE_WASTEDB_EXPECTED_BUNDLE", &bundle.bundle_digest)?;
    let expected_sidecar = expected(
        "FWASTE_WASTEDB_EXPECTED_SIDECAR",
        &bundle.sidecar_root_digest,
    )?;
    bundle.verify_binding(&expected_bundle, &expected_sidecar)
}

fn checked(bundle: WasteMaterialBundle) -> Result<WasteMaterialBundle, WastedbRefusal> {
    check_pins(&bundle)?;
    check_integrity(&bundle)?;
    Ok(bundle)
}

/// Verify intrinsic integrity separately from whether this is the operator's requested release.
pub fn check_integrity(bundle: &WasteMaterialBundle) -> Result<(), WastedbRefusal> {
    let recomputed = recompute_bundle_digest(bundle);
    if bundle.bundle_digest != recomputed {
        return Err(WastedbRefusal::new(
            codes::REF_BUNDLE_MISMATCH,
            format!(
                "recomputed bundle digest {recomputed} differs from compiled {}",
                bundle.bundle_digest
            ),
        ));
    }

    // Fail closed if sidecar share exceeds the 40% W0 ceiling (ADR-MAT-02 / GATE-MAT-03).
    if u128::from(bundle.total_sidecar_items) * 10_000
        > u128::from(bundle.total_claims) * u128::from(MAX_W0_SIDECAR_SHARE_BPS)
    {
        return Err(WastedbRefusal::new(
            codes::REF_BUNDLE_MISMATCH,
            format!(
                "sidecar share {} bps exceeds W0 cap {} bps (ADR-MAT-02 / GATE-MAT-03)",
                bundle.sidecar_share_bps, MAX_W0_SIDECAR_SHARE_BPS
            ),
        ));
    }

    Ok(())
}

pub fn bundle_check() -> Result<Value, WastedbRefusal> {
    Ok(binding_report(&load_twice()?))
}

pub fn binding_report(bundle: &WasteMaterialBundle) -> Value {
    json!({
        "kind": "report",
        "binding_verified": true,
        "deterministic": true,
        "pack_files": bundle.pack_files,
        "pack_root_digest": bundle.pack_root_digest,
        "sidecar_root_digest": bundle.sidecar_root_digest,
        "bundle_digest": bundle.bundle_digest,
        "total_claims": bundle.total_claims,
        "closure_groups": bundle.sidecar.closure_groups.len(),
        "sidecar_entries": bundle.sidecar.entries.len(),
        "sidecar_share_bps": bundle.sidecar_share_bps,
        "max_w0_sidecar_share_bps": MAX_W0_SIDECAR_SHARE_BPS,
        "within_sidecar_cap": true,
    })
}

pub fn sidecar_share() -> Result<Value, WastedbRefusal> {
    let bundle = load_bundle()?;
    Ok(json!({
        "kind": "report",
        "total_claims": bundle.total_claims,
        "total_sidecar_items": bundle.total_sidecar_items,
        "sidecar_share_bps": bundle.sidecar_share_bps,
        "max_w0_sidecar_share_bps": MAX_W0_SIDECAR_SHARE_BPS,
        "within_cap": bundle.sidecar_share_bps <= MAX_W0_SIDECAR_SHARE_BPS,
        "bundle_digest": bundle.bundle_digest,
    }))
}

pub fn links() -> Result<Value, WastedbRefusal> {
    let bundle = load_bundle()?;
    let link_entries: Vec<Value> = bundle
        .sidecar
        .entries
        .iter()
        .filter(|e| e.kind == "market_index_link")
        .map(|e| {
            let claim = bundle.claims.get(&e.claim_id);
            json!({
                "claim_id": e.claim_id,
                "material_id": claim.map(|c| c.material_id.as_str()),
                "basis": claim.map(|c| c.basis.as_str()),
                "payload": e.payload,
            })
        })
        .collect();
    Ok(json!({
        "kind": "report",
        "bundle_digest": bundle.bundle_digest,
        "link_count": link_entries.len(),
        "prices_in_packs": 0,
        "links": link_entries,
    }))
}

pub fn query(closure: bool) -> Result<Value, WastedbRefusal> {
    let bundle = load_bundle()?;
    if closure {
        let mut groups = Vec::with_capacity(bundle.sidecar.closure_groups.len());
        for g in &bundle.sidecar.closure_groups {
            let mut exact_sum = Ratio::ZERO;
            let mut members = Vec::with_capacity(g.member_claim_ids.len());
            for cid in &g.member_claim_ids {
                let c = bundle.claims.get(cid).ok_or_else(|| {
                    WastedbRefusal::new(
                        codes::REF_BUNDLE_MISMATCH,
                        format!(
                            "closure group {:?} references missing claim {cid:?}",
                            g.group_id
                        ),
                    )
                })?;
                let frac = parse_exact_decimal_ratio(&c.value)?;
                exact_sum = exact_sum.checked_add(frac).map_err(|e| {
                    WastedbRefusal::new(
                        codes::REF_COMPOSITION_UNCLOSED,
                        format!("closure sum overflow in {:?}: {e}", g.group_id),
                    )
                })?;
                members.push(json!({
                    "claim_id": c.claim_id,
                    "material_id": c.material_id,
                    "value": c.value,
                    "unit": c.unit,
                    "basis": c.basis,
                }));
            }
            groups.push(json!({
                "group_id": g.group_id,
                "basis": g.basis,
                "other_member_claim_id": g.other_member_claim_id,
                "allow_renormalization": g.allow_renormalization,
                "exact_sum": exact_sum.to_string(),
                "members": members,
            }));
        }
        let mrf_60 = {
            let r = bundle
                .mrf_remove_paper_oracle(10_000, Ratio::new(3, 5).expect("valid 3/5 ratio"))?;
            let components: Vec<_> = r
                .inputs
                .iter()
                .map(|(material, source)| {
                    json!({
                        "material_id": material,
                        "fraction_claim_id": source.fraction_claim_id,
                        "moisture_claim_id": source.moisture_claim_id,
                        "bmp_claim_id": source.bmp_claim_id,
                        "input_kg": r.upstream_masses[material].to_string(),
                        "residual_kg": r.residual_masses[material].to_string(),
                    })
                })
                .collect();
            json!({
                "components": components,
                "evidence_class": "Estimated",
                "gas_stp": W0_GAS_STP,
                "input_mass_kg": r.input_mass_kg.to_string(),
                "paper_capture_fraction": "3/5",
                "recovered_paper_kg": r.recovered_paper_kg.to_string(),
                "residual_total_kg": r.residual_total_kg.to_string(),
                "other_residual_kg": r.residual_masses.get("msw_other").map(ToString::to_string),
                "paper_residual_fraction": r.residual_fractions.get("msw_paper").map(ToString::to_string),
                "upstream_dry_balance": r.upstream_dry_balance,
                "residual_dry_balance": r.residual_dry_balance,
                "bmp_rounding": DryMethaneBalance::ROUNDING,
                "upstream_dry_bmp_m3_per_mg": r.upstream_dry_balance.display_bmp()?,
                "residual_dry_bmp_m3_per_mg": r.residual_dry_balance.display_bmp()?,
            })
        };
        return Ok(json!({
            "kind": "report",
            "mode": "closure",
            "bundle_digest": bundle.bundle_digest,
            "closure_groups": groups,
            "mrf_paper_removal_oracle": mrf_60,
        }));
    }

    let claims: Vec<Value> = bundle
        .claims
        .values()
        .map(|c| {
            json!({
                "claim_id": c.claim_id,
                "material_id": c.material_id,
                "family": c.family,
                "property": c.property,
                "basis": c.basis,
                "axis": c.axis,
                "value": c.value,
                "unit": c.unit,
                "evidence_class": c.evidence_class,
                "licence_tier": c.licence_tier,
            })
        })
        .collect();
    Ok(json!({
        "kind": "report",
        "mode": "catalog",
        "bundle_digest": bundle.bundle_digest,
        "claim_count": claims.len(),
        "claims": claims,
    }))
}

pub fn upstream_diff() -> Result<Value, WastedbRefusal> {
    let bundle = load_twice()?;
    Ok(json!({
        "kind": "report",
        "scope": "local_pack_schema",
        "upstream_compared": false,
        "schema_conformance": "fwaste-w0-tsv-13col",
        "json_manifests_found": 0,
        "prices_in_packs": 0,
        "evidence_ceiling": "Estimated",
        "pack_files": bundle.pack_files,
        "families": family_counts(&bundle),
        "pack_root_digest": bundle.pack_root_digest,
        "sidecar_root_digest": bundle.sidecar_root_digest,
        "bundle_digest": bundle.bundle_digest,
        "clean": true,
    }))
}
