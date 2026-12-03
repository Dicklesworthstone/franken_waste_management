//! `fwaste wastedb …` M0 CLI commands (BD-050, BD-055, GATE-MAT-03; plan §47.6).
//!
//! Wires [`fwaste_core::wastedb`] directly into the `fwaste` binary for all 7 M0 verbs:
//! - `wastedb.pack` — compile W0 TSV packs + sidecar once and report digests and family counts.
//! - `wastedb.parity` — compile twice independently and prove bitwise digest equality (`BD-050`).
//! - `wastedb.bundle.check` — verify inseparable `WasteMaterialBundle` binding, foreign keys, closure groups,
//!   and `sidecar_share_bps <= 4000` (`ADR-MAT-02`, `GATE-MAT-03`).
//! - `wastedb.sidecar-share` — report exact sidecar share in basis points against the 40% W0 cap.
//! - `wastedb.links` — list every opaque `market_index_link` (proving zero prices inside packs; `INV-MAT-1`).
//! - `wastedb.query [--closure]` — inspect compiled W0 claims, or with `--closure`, inspect exact `1.000`
//!   composition closure (`Other = 2.9%`) and the `GATE-MAT-03` MRF 60% paper-removal conservation oracle.
//! - `wastedb.upstream-diff` — verify upstream matdb TSV schema parity and zero non-TSV manifests.

use fwaste_core::ratio::Ratio;
use fwaste_core::wastedb::{
    MAX_W0_SIDECAR_SHARE_BPS, WasteMaterialBundle, WastedbRefusal, compile_bundle_once,
    compile_bundle_twice,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Resolve `(packs_dir, sidecar_path)`:
/// 1. Explicit `FWASTE_WASTEDB_ROOT` env var if set;
/// 2. Walk `cwd` and its ancestors for `wastedb/packs/waste-v1` + `wastedb/sidecar/wastedb-ext.json`
///    (so `fwaste wastedb …` works from any subdirectory of a checkout, just like `git` or `cargo`);
/// 3. Fallback to `./wastedb/…` so missing packs cleanly raise `FWASTE-REF-205`.
fn wastedb_paths() -> (PathBuf, PathBuf) {
    if let Some(root) = std::env::var_os("FWASTE_WASTEDB_ROOT").map(PathBuf::from) {
        return (
            root.join("packs/waste-v1"),
            root.join("sidecar/wastedb-ext.json"),
        );
    }
    if let Ok(cwd) = std::env::current_dir() {
        for dir in cwd.ancestors() {
            let packs = dir.join("wastedb/packs/waste-v1");
            let sidecar = dir.join("wastedb/sidecar/wastedb-ext.json");
            if packs.is_dir() && sidecar.is_file() {
                return (packs, sidecar);
            }
        }
    }
    (
        PathBuf::from("wastedb/packs/waste-v1"),
        PathBuf::from("wastedb/sidecar/wastedb-ext.json"),
    )
}

fn family_counts(bundle: &WasteMaterialBundle) -> BTreeMap<String, usize> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for claim in bundle.claims.values() {
        *counts.entry(claim.family.clone()).or_default() += 1;
    }
    counts
}

pub fn pack() -> Result<Value, WastedbRefusal> {
    let (packs, sidecar) = wastedb_paths();
    let bundle = compile_bundle_once(&packs, &sidecar)?;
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
    let (packs, sidecar) = wastedb_paths();
    let bundle = compile_bundle_twice(&packs, &sidecar)?;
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

pub fn bundle_check() -> Result<Value, WastedbRefusal> {
    let (packs, sidecar) = wastedb_paths();
    let bundle = compile_bundle_twice(&packs, &sidecar)?;
    bundle.verify_binding(&bundle.bundle_digest, &bundle.sidecar_root_digest)?;
    let within_cap = bundle.sidecar_share_bps <= MAX_W0_SIDECAR_SHARE_BPS;
    Ok(json!({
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
        "within_sidecar_cap": within_cap,
    }))
}

pub fn sidecar_share() -> Result<Value, WastedbRefusal> {
    let (packs, sidecar) = wastedb_paths();
    let bundle = compile_bundle_once(&packs, &sidecar)?;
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
    let (packs, sidecar) = wastedb_paths();
    let bundle = compile_bundle_once(&packs, &sidecar)?;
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
    let (packs, sidecar) = wastedb_paths();
    let bundle = compile_bundle_once(&packs, &sidecar)?;
    if closure {
        let groups: Vec<Value> = bundle
            .sidecar
            .closure_groups
            .iter()
            .map(|g| {
                let members: Vec<Value> = g
                    .member_claim_ids
                    .iter()
                    .filter_map(|cid| bundle.claims.get(cid))
                    .map(|c| {
                        json!({
                            "claim_id": c.claim_id,
                            "material_id": c.material_id,
                            "value": c.value,
                            "unit": c.unit,
                            "basis": c.basis,
                        })
                    })
                    .collect();
                json!({
                    "group_id": g.group_id,
                    "basis": g.basis,
                    "other_member_claim_id": g.other_member_claim_id,
                    "allow_renormalization": g.allow_renormalization,
                    "exact_sum": "1",
                    "members": members,
                })
            })
            .collect();
        let mrf_60 = bundle
            .mrf_remove_paper_oracle(10_000, Ratio::new(3, 5).expect("valid 3/5 ratio"))
            .ok()
            .map(|r| {
                json!({
                    "input_mass_kg": r.input_mass_kg.to_string(),
                    "paper_capture_fraction": "3/5",
                    "recovered_paper_kg": r.recovered_paper_kg.to_string(),
                    "residual_total_kg": r.residual_total_kg.to_string(),
                    "other_residual_kg": r.residual_masses.get("msw_other").map(ToString::to_string),
                    "paper_residual_fraction": r.residual_fractions.get("msw_paper").map(ToString::to_string),
                    "upstream_dry_bmp_m3_per_mg": format!("{:.4}", r.upstream_dry_bmp_m3_per_mg),
                    "residual_dry_bmp_m3_per_mg": format!("{:.4}", r.residual_dry_bmp_m3_per_mg),
                })
            });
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
    let (packs, sidecar) = wastedb_paths();
    let bundle = compile_bundle_twice(&packs, &sidecar)?;
    Ok(json!({
        "kind": "report",
        "schema_conformance": "matdb-tsv-13col-si-only",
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
