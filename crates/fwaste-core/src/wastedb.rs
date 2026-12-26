//! `wastedb`: local W0 claim tables and the `wastedb-ext` sidecar bound as one inseparable
//! [`WasteMaterialBundle`] (`BD-050`, `BD-055`, `GATE-MAT-03`; plan §47, ADR-MAT-01..08; future home
//! `fwaste-stream::wastedb` at M1 per ADR-SCOPE-02).
//!
//! Enforces:
//! - Deterministic double-build parity (`FWASTE-REF-205` on nondeterminism or JSON manifest).
//! - No prices in any pack (`INV-MAT-1`, `FWASTE-REF-203`).
//! - `Estimated` evidence ceiling (`INV-MAT-2`, `FWASTE-REF-201`).
//! - Unstated uncertainty refused for point use (`FWASTE-REF-202`).
//! - Basis-keyed identity (`ADR-MAT-06`, `FWASTE-REF-103` on moisture/BMP basis swap, `FWASTE-REF-100` on missing axis).
//! - Authority parameter sets answer purpose queries only (`ADR-MAT-07`, `FWASTE-REF-200`).
//! - False-friend solid density guard (`G-FALSE-FRIEND-W`, `FWASTE-REF-212`).
//! - Complete simplex composition closure to `1.000` with `Other = 2.9%` and no renormalization (`GATE-MAT-03`,
//!   `FWASTE-REF-105`, review P09).
//! - Inseparable pack + sidecar `WasteMaterialBundle` digest binding & indispensable sidecar fields (`ADR-MAT-02`,
//!   `FWASTE-REF-513`, review A22).
//! - Maintainability sidecar share tracking (`<= 40%` for W0).

use crate::ratio::{ArithError, Ratio, Rounding};
use crate::refusal::{RetryClass, registered_next};
use crate::registry;
use fwaste_wire::canonical::{from_strict_json, to_canonical_bytes};
use fwaste_wire::envelope::{
    Determinism, Envelope, ExitCode, FmtEnv1, NextAction, WireRefusal, World,
};
use fwaste_wire::exact::Decimal;
use fwaste_wire::noclaim::NoClaimFlags;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::Path;

mod binding;

pub const BUNDLE_FORMAT_TAG: &str = "fwaste-wastedb-bundle-v1";
pub const MAX_W0_SIDECAR_SHARE_BPS: u32 = 4_000; // 40.00%
pub const MSW_2018_GROUP: &str = "msw_composition_2018_as_generated";
pub const W0_GAS_STP: &str = "273.15K,101.325kPa";

// §47.6 names the components independently of their weights. A sum of one
// cannot detect a missing component whose weight was moved to another row.
const MSW_2018_MATERIALS: [&str; 9] = [
    "msw_paper",
    "msw_food",
    "msw_plastics",
    "msw_yard",
    "msw_rubber_leather_textiles",
    "msw_metals",
    "msw_wood",
    "msw_glass",
    "msw_other",
];

/// Appendix I refusal codes used by `wastedb`.
pub mod codes {
    pub const REF_MISSING_BASIS_OR_AXIS: u16 = 100;
    pub const REF_BASIS_SWAP: u16 = 103;
    pub const REF_COMPOSITION_UNCLOSED: u16 = 105;
    pub const REF_AUTHORITY_AS_MEASUREMENT: u16 = 200;
    pub const REF_ESTIMATED_CEILING: u16 = 201;
    pub const REF_UNSTATED_UNCERTAINTY: u16 = 202;
    pub const REF_PRICE_IN_PACK: u16 = 203;
    pub const REF_OUTSIDE_VALIDITY: u16 = 204;
    pub const REF_PARITY_OR_JSON_MANIFEST: u16 = 205;
    pub const REF_FALSE_FRIEND: u16 = 212;
    pub const REF_BUNDLE_MISMATCH: u16 = 513;
}

/// Registry-backed refusal raised by `wastedb` compilation or query evaluation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WastedbRefusal {
    pub code: u16,
    pub cause: String,
    pub evidence: Vec<String>,
}

impl WastedbRefusal {
    pub fn new(code: u16, cause: impl Into<String>) -> Self {
        debug_assert!(
            registry::lookup(code).is_some(),
            "FWASTE-REF-{code:03} must exist in fwaste_core::registry"
        );
        Self {
            code,
            cause: cause.into(),
            evidence: Vec::new(),
        }
    }

    pub fn with_evidence(mut self, line: impl Into<String>) -> Self {
        self.evidence.push(line.into());
        self
    }

    pub fn code_str(&self) -> String {
        format!("FWASTE-REF-{:03}", self.code)
    }

    pub fn exit(&self) -> ExitCode {
        let def = registry::lookup(self.code).expect("code in registry");
        ExitCode::from_code(def.exit).expect("valid exit code")
    }

    pub fn next(&self) -> NextAction {
        let def = registry::lookup(self.code).expect("code in registry");
        registered_next(def)
    }

    pub fn to_wire(&self) -> WireRefusal {
        WireRefusal {
            code: self.code_str(),
            exit: self.exit(),
            cause: self.cause.clone(),
            evidence: self.evidence.clone(),
            next: self.next(),
            retry: RetryClass::AfterInputChange.as_str().to_string(),
        }
    }

    pub fn envelope(&self, verb: &str, as_of: &str) -> Envelope {
        Envelope {
            fmt: FmtEnv1,
            ok: false,
            exit: self.exit(),
            verb: verb.to_string(),
            world: World::Sim,
            mandate: None,
            principal: None,
            plan_digest: None,
            as_of: as_of.to_string(),
            determinism: Determinism::Bitwise,
            result: None,
            refusals: vec![self.to_wire()],
            next_actions: vec![self.next()],
            receipts: Vec::new(),
            no_claim: NoClaimFlags::NONE,
        }
    }
}

impl fmt::Display for WastedbRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code_str(), self.cause)
    }
}

impl std::error::Error for WastedbRefusal {}

pub type WastedbResult<T> = Result<T, WastedbRefusal>;

/// One compiled claim row from a local W0 input table (`waste-v1/*.tsv`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackClaim {
    pub pack_file: String,
    pub claim_id: String,
    pub material_id: String,
    pub family: String,
    pub property: String,
    pub basis: String,
    pub axis: String,
    pub value: String,
    pub unit: String,
    pub uncertainty_low: String,
    pub uncertainty_high: String,
    pub evidence_class: String,
    pub licence_tier: String,
    pub source_ref: String,
    /// Full content digest (`sha256:...`) of this canonical TSV claim (ADR-MAT-02 sidecar key).
    pub claim_digest: String,
}

impl PackClaim {
    /// Parse `axis` (`k1=v1;k2=v2`) into a sorted map.
    pub fn axis_map(&self) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        for pair in self.axis.split(';') {
            let trimmed = pair.trim();
            if let Some((k, v)) = trimmed.split_once('=') {
                out.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
        out
    }

    pub fn is_solid_false_friend(&self) -> bool {
        let axes = self.axis_map();
        self.property == "solid_density_intrinsic"
            || axes.get("density_class").map(String::as_str) == Some("solid_intrinsic")
            || axes.contains_key("false_friend")
    }

    pub fn is_authority_parameter(&self) -> bool {
        self.family == "authority_parameter_set"
            || self.basis == "authority_convention"
            || self.axis_map().contains_key("authority_class")
    }

    pub fn has_unstated_uncertainty(&self) -> bool {
        self.uncertainty_low.trim().eq_ignore_ascii_case("unstated")
            || self
                .uncertainty_high
                .trim()
                .eq_ignore_ascii_case("unstated")
            || self.uncertainty_low.trim().is_empty()
            || self.uncertainty_high.trim().is_empty()
    }
}

/// Sidecar closure group declaration (`ADR-MAT-02`, `GATE-MAT-03`, review P09).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClosureGroup {
    pub group_id: String,
    pub basis: String,
    pub other_member_claim_id: String,
    pub allow_renormalization: bool,
    pub member_claim_ids: Vec<String>,
}

/// Sidecar entry attached to one TSV claim (`ADR-MAT-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SidecarEntry {
    pub claim_id: String,
    pub kind: String,
    pub payload: serde_json::Value,
}

/// The `wastedb-ext` sidecar JSON file bound to the TSV packs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WastedbSidecar {
    pub schema_version: String,
    pub evaluator_version: String,
    pub closure_groups: Vec<ClosureGroup>,
    pub entries: Vec<SidecarEntry>,
}

/// One inseparable compiled pack + sidecar bundle (`ADR-MAT-02`, `BD-050`, `BD-055`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WasteMaterialBundle {
    pub schema_version: String,
    pub evaluator_version: String,
    pub pack_files: Vec<String>,
    pub pack_root_digest: String,
    pub sidecar_root_digest: String,
    pub bundle_digest: String,
    pub total_claims: u64,
    pub total_sidecar_items: u64,
    /// Sidecar share in basis points (`10_000` = 100%; W0 target `<= 4_000` = 40%).
    pub sidecar_share_bps: u32,
    pub claims: BTreeMap<String, PackClaim>,
    pub sidecar: WastedbSidecar,
}

/// Purpose of a wastedb query (`ADR-MAT-07`: authority parameters answer regulatory purpose queries ONLY).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryPurpose {
    PhysicalMeasurement,
    RegulatoryPurpose,
}

/// Typed query against a verified [`WasteMaterialBundle`].
#[derive(Debug, Clone)]
pub struct WastedbQuery {
    pub material_id: String,
    pub property: String,
    pub requested_basis: String,
    pub required_axes: BTreeMap<String, String>,
    pub purpose: QueryPurpose,
    /// If set, this sidecar entry kind is indispensable for the decision: missing refuses with `FWASTE-REF-513`.
    pub indispensable_sidecar_kind: Option<String>,
    /// True if the caller demands `Validated` evidence (refused with `FWASTE-REF-201` per `INV-MAT-2`).
    pub require_validated: bool,
    /// True when the query is asking for bulk or in-place density (triggers `G-FALSE-FRIEND-W` / `FWASTE-REF-212`).
    pub bulk_or_in_place_density_query: bool,
}

/// Verified query response carrying both the TSV claim and any bound sidecar entries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueryAnswer {
    pub bundle_digest: String,
    pub claim: PackClaim,
    pub sidecar_entries: Vec<SidecarEntry>,
}

const EXPECTED_HEADER: [&str; 13] = [
    "claim_id",
    "material_id",
    "family",
    "property",
    "basis",
    "axis",
    "value",
    "unit",
    "uncertainty_low",
    "uncertainty_high",
    "evidence_class",
    "licence_tier",
    "source_ref",
];

const BANNED_NON_SI_UNITS: [&str; 20] = [
    "lb",
    "lb/cy",
    "lb/ft3",
    "lb/ft^3",
    "lb/yd3",
    "yd",
    "yd3",
    "cy",
    "st",
    "short_ton",
    "ton",
    "tons",
    "gal",
    "gal/day",
    "psi",
    "btu",
    "mmbtu",
    "scf",
    "ft3",
    "ft3/st",
];

/// Compile the W0 TSV packs and sidecar TWICE independently, proving bitwise digest equality
/// (`BD-050`: "W0 packs build digest-equal twice") and checking every W0/M0 structural invariant.
pub fn compile_bundle_twice(
    packs_dir: &Path,
    sidecar_path: &Path,
) -> WastedbResult<WasteMaterialBundle> {
    let pass1 = compile_bundle_once(packs_dir, sidecar_path)?;
    let pass2 = compile_bundle_once(packs_dir, sidecar_path)?;
    matching_builds(pass1, pass2)
}

fn matching_builds(
    pass1: WasteMaterialBundle,
    pass2: WasteMaterialBundle,
) -> WastedbResult<WasteMaterialBundle> {
    if pass1.bundle_digest != pass2.bundle_digest
        || pass1.pack_root_digest != pass2.pack_root_digest
        || pass1.sidecar_root_digest != pass2.sidecar_root_digest
        || pass1.pack_files != pass2.pack_files
    {
        return Err(WastedbRefusal::new(
            codes::REF_PARITY_OR_JSON_MANIFEST,
            format!(
                "nondeterministic pack build: pass1={} vs pass2={}",
                pass1.bundle_digest, pass2.bundle_digest
            ),
        ));
    }
    Ok(pass1)
}

/// Compile all `.tsv` packs under `packs_dir` together with `sidecar_path` into one verified [`WasteMaterialBundle`].
pub fn compile_bundle_once(
    packs_dir: &Path,
    sidecar_path: &Path,
) -> WastedbResult<WasteMaterialBundle> {
    let entries = fs::read_dir(packs_dir).map_err(|e| {
        WastedbRefusal::new(
            codes::REF_PARITY_OR_JSON_MANIFEST,
            format!("cannot read packs directory {}: {e}", packs_dir.display()),
        )
    })?;

    let mut tsv_paths = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| {
            WastedbRefusal::new(
                codes::REF_PARITY_OR_JSON_MANIFEST,
                format!("dir entry: {e}"),
            )
        })?;
        let path = entry.path();
        if path.is_dir() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|x| x.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        // Negative #5: JSON manifest inside packs directory is explicitly refused (FWASTE-REF-205)!
        if ext == "json" {
            return Err(WastedbRefusal::new(
                codes::REF_PARITY_OR_JSON_MANIFEST,
                format!(
                    "JSON manifest {} found inside packs directory; wastedb packs must be genuine matdb TSV (ADR-MAT-02)",
                    entry.file_name().to_string_lossy()
                ),
            ));
        }
        if ext == "tsv" {
            tsv_paths.push(path);
        }
    }
    tsv_paths.sort();
    if tsv_paths.is_empty() {
        return Err(WastedbRefusal::new(
            codes::REF_PARITY_OR_JSON_MANIFEST,
            format!("no .tsv pack files found in {}", packs_dir.display()),
        ));
    }

    let files = tsv_paths.iter().map(|path| {
        let fname = path.file_name().and_then(|s| s.to_str()).ok_or_else(|| {
            WastedbRefusal::new(
                codes::REF_PARITY_OR_JSON_MANIFEST,
                "a pack name must be UTF-8",
            )
        })?;
        let text = fs::read_to_string(path).map_err(|e| {
            WastedbRefusal::new(
                codes::REF_PARITY_OR_JSON_MANIFEST,
                format!("cannot read pack {}: {e}", path.display()),
            )
        })?;
        Ok((fname.to_owned(), text))
    });
    compile_sources(files, packs_dir, sidecar_path, || {
        fs::read(sidecar_path).map_err(|e| {
            WastedbRefusal::new(
                codes::REF_BUNDLE_MISMATCH,
                format!("missing sidecar {}: {e}", sidecar_path.display()),
            )
        })
    })
}

/// Rebuild a packaged W0 release without staging files on the reader's machine. The same
/// parser, closure tests, foreign keys and digest computation run on both sources.
pub fn compile_packaged_twice(
    packs: &[(&str, &str)],
    sidecar: &[u8],
) -> WastedbResult<WasteMaterialBundle> {
    if !packs.windows(2).all(|w| w[0].0 < w[1].0)
        || packs
            .iter()
            .any(|(name, _)| !name.ends_with(".tsv") || name.contains(['/', '\\']))
    {
        return Err(WastedbRefusal::new(
            codes::REF_PARITY_OR_JSON_MANIFEST,
            "packaged W0 files must be unique sorted TSV names",
        ));
    }
    let build = || {
        compile_sources(
            packs
                .iter()
                .map(|&(name, text)| Ok((name.to_owned(), text.to_owned()))),
            Path::new("packs/waste-v1"),
            Path::new("sidecar/wastedb-ext.json"),
            || Ok(sidecar.to_vec()),
        )
    };
    matching_builds(build()?, build()?)
}

fn compile_sources(
    files: impl Iterator<Item = WastedbResult<(String, String)>>,
    packs_dir: &Path,
    sidecar_path: &Path,
    read_sidecar: impl FnOnce() -> WastedbResult<Vec<u8>>,
) -> WastedbResult<WasteMaterialBundle> {
    let mut claims: BTreeMap<String, PackClaim> = BTreeMap::new();
    let mut pack_files = Vec::new();
    let mut pack_hasher = Sha256::new();
    for file in files {
        let (fname, text) = file?;
        let mut lines = text.lines();
        let header_line = lines.next().ok_or_else(|| {
            WastedbRefusal::new(
                codes::REF_PARITY_OR_JSON_MANIFEST,
                format!("pack {fname} is empty"),
            )
        })?;
        let header_cols: Vec<&str> = header_line.split('\t').collect();
        if header_cols != EXPECTED_HEADER {
            return Err(WastedbRefusal::new(
                codes::REF_PARITY_OR_JSON_MANIFEST,
                format!(
                    "pack {fname} header mismatch: expected {:?}, got {:?}",
                    EXPECTED_HEADER, header_cols
                ),
            ));
        }

        pack_files.push(fname.clone());
        for (idx, line) in lines.enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() != EXPECTED_HEADER.len() {
                return Err(WastedbRefusal::new(
                    codes::REF_PARITY_OR_JSON_MANIFEST,
                    format!(
                        "pack {fname} line {} has {} columns, expected {}",
                        idx + 2,
                        cols.len(),
                        EXPECTED_HEADER.len()
                    ),
                ));
            }
            let claim = validate_and_build_claim(&fname, &cols)?;
            if claims.contains_key(&claim.claim_id) {
                return Err(WastedbRefusal::new(
                    codes::REF_PARITY_OR_JSON_MANIFEST,
                    format!("duplicate claim_id {:?} in pack {fname}", claim.claim_id),
                ));
            }
            claims.insert(claim.claim_id.clone(), claim);
        }
    }

    // Hash claims in canonical sorted claim_id order so pack_root_digest is filesystem-order-independent.
    for claim in claims.values() {
        let bytes = to_canonical_bytes(claim).map_err(|e| {
            WastedbRefusal::new(
                codes::REF_PARITY_OR_JSON_MANIFEST,
                format!("canonical claim serialization failed: {e}"),
            )
        })?;
        pack_hasher.update((bytes.len() as u64).to_be_bytes());
        pack_hasher.update(&bytes);
    }
    let pack_root_digest = format!("sha256:{}", hex_lower(&pack_hasher.finalize()));

    if claims.is_empty() {
        return Err(WastedbRefusal::new(
            codes::REF_PARITY_OR_JSON_MANIFEST,
            format!(
                "packs directory {} contained zero valid claims",
                packs_dir.display()
            ),
        ));
    }

    // Load & bind sidecar (`ADR-MAT-02`, `FWASTE-REF-513`) via strict JSON (rejects duplicate keys & non-NFC).
    let sidecar_bytes = read_sidecar()?;
    let sidecar: WastedbSidecar = from_strict_json(&sidecar_bytes).map_err(|e| {
        WastedbRefusal::new(
            codes::REF_BUNDLE_MISMATCH,
            format!("invalid sidecar {}: {e}", sidecar_path.display()),
        )
    })?;

    binding::validate_grades(&claims)?;
    binding::validate_entries(&sidecar, &claims)?;

    // Verify every composition closure group (`GATE-MAT-03`, review P09, `FWASTE-REF-105`).
    let mut group_ids = BTreeSet::new();
    for group in &sidecar.closure_groups {
        if !group_ids.insert(group.group_id.as_str()) {
            return Err(WastedbRefusal::new(
                codes::REF_BUNDLE_MISMATCH,
                format!("duplicate closure group {:?}", group.group_id),
            ));
        }
        validate_closure_group(group, &claims)?;
    }
    if !group_ids.contains(MSW_2018_GROUP)
        && claims.values().any(|c| c.family == "msw_composition_2018")
    {
        return Err(WastedbRefusal::new(
            codes::REF_BUNDLE_MISMATCH,
            format!("missing {MSW_2018_GROUP} closure group for the W0 composition pack"),
        ));
    }

    let sidecar_canonical = to_canonical_bytes(&sidecar).map_err(|e| {
        WastedbRefusal::new(
            codes::REF_BUNDLE_MISMATCH,
            format!("canonical sidecar serialization failed: {e}"),
        )
    })?;
    let sidecar_root_digest = format!("sha256:{}", sha256_hex(&sidecar_canonical));

    let mut bh = Sha256::new();
    for part in [
        BUNDLE_FORMAT_TAG,
        &sidecar.schema_version,
        &sidecar.evaluator_version,
        &pack_root_digest,
        &sidecar_root_digest,
    ] {
        bh.update((part.len() as u64).to_be_bytes());
        bh.update(part.as_bytes());
    }
    let bundle_digest = format!("sha256:{}", hex_lower(&bh.finalize()));

    let total_claims = claims.len() as u64;
    let total_sidecar_items = (sidecar.entries.len() + sidecar.closure_groups.len()) as u64;
    let share_raw = total_sidecar_items
        .checked_mul(10_000)
        .and_then(|v| v.checked_div(total_claims))
        .ok_or_else(|| {
            WastedbRefusal::new(
                codes::REF_PARITY_OR_JSON_MANIFEST,
                "sidecar share calculation overflow",
            )
        })?;
    let sidecar_share_bps = u32::try_from(share_raw).map_err(|_| {
        WastedbRefusal::new(
            codes::REF_PARITY_OR_JSON_MANIFEST,
            format!("sidecar share {share_raw} bps exceeds u32::MAX"),
        )
    })?;

    Ok(WasteMaterialBundle {
        schema_version: sidecar.schema_version.clone(),
        evaluator_version: sidecar.evaluator_version.clone(),
        pack_files,
        pack_root_digest,
        sidecar_root_digest,
        bundle_digest,
        total_claims,
        total_sidecar_items,
        sidecar_share_bps,
        claims,
        sidecar,
    })
}

fn validate_and_build_claim(pack_file: &str, cols: &[&str]) -> WastedbResult<PackClaim> {
    let claim_id = cols[0].trim();
    let material_id = cols[1].trim();
    let family = cols[2].trim();
    let property = cols[3].trim();
    let basis = cols[4].trim();
    let axis = cols[5].trim();
    let value = cols[6].trim();
    let unit = cols[7].trim();
    let uncertainty_low = cols[8].trim();
    let uncertainty_high = cols[9].trim();
    let evidence_class = cols[10].trim();
    let licence_tier = cols[11].trim();
    let source_ref = cols[12].trim();

    for (name, field) in [
        ("claim_id", claim_id),
        ("material_id", material_id),
        ("family", family),
        ("property", property),
        ("unit", unit),
        ("source_ref", source_ref),
    ] {
        if field.is_empty() {
            return Err(WastedbRefusal::new(
                codes::REF_PARITY_OR_JSON_MANIFEST,
                format!("pack {pack_file} claim {claim_id:?} is missing {name}"),
            ));
        }
    }

    // Negative #3 (`INV-MAT-1`, `ADR-MAT-08`): NO prices inside any pack!
    let lower_prop = property.to_ascii_lowercase();
    let lower_unit = unit.to_ascii_lowercase();
    if lower_prop.contains("price")
        || lower_prop.contains("tip_fee")
        || lower_prop.contains("rate_usd")
        || lower_unit.contains("usd")
        || lower_unit.contains('$')
        || lower_unit.contains("eur")
        || lower_unit.contains("cad")
    {
        return Err(WastedbRefusal::new(
            codes::REF_PRICE_IN_PACK,
            format!(
                "claim {claim_id:?} in {pack_file} embeds a price ({property}, unit {unit:?}); use a market-index-link (INV-MAT-1)"
            ),
        ));
    }

    // `INV-MAT-2`: Every pack claim is bounded at `Estimated` ceiling (never `Validated`).
    if evidence_class != "Estimated" {
        return Err(WastedbRefusal::new(
            codes::REF_ESTIMATED_CEILING,
            format!(
                "claim {claim_id:?} declares evidence_class {evidence_class:?}; wastedb packs are capped at Estimated (INV-MAT-2)"
            ),
        ));
    }

    // W0 contains open data and specification identifiers/limits only.
    // T-FACTS remains outside the release pending OPEN-MAT-1.
    if !matches!(licence_tier, "T-OPEN" | "T-SPEC") {
        return Err(WastedbRefusal::new(
            codes::REF_OUTSIDE_VALIDITY,
            format!("claim {claim_id:?} carries forbidden pack licence_tier {licence_tier:?}"),
        ));
    }

    // Basis & axis mandatory (`ADR-MAT-06`), and every `;`-separated axis entry must be `key=value`.
    if basis.is_empty() || axis.is_empty() {
        return Err(WastedbRefusal::new(
            codes::REF_MISSING_BASIS_OR_AXIS,
            format!("claim {claim_id:?} is missing required basis or axis (ADR-MAT-06)"),
        ));
    }
    let mut axis_keys = BTreeSet::new();
    for part in axis.split(';') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((k, v)) = trimmed.split_once('=') else {
            return Err(WastedbRefusal::new(
                codes::REF_MISSING_BASIS_OR_AXIS,
                format!(
                    "claim {claim_id:?} has malformed axis token {trimmed:?} (expected key=value)"
                ),
            ));
        };
        if k.trim().is_empty() || v.trim().is_empty() {
            return Err(WastedbRefusal::new(
                codes::REF_MISSING_BASIS_OR_AXIS,
                format!("claim {claim_id:?} has empty axis key or value in {trimmed:?}"),
            ));
        }
        if !axis_keys.insert(k.trim()) {
            return Err(WastedbRefusal::new(
                codes::REF_MISSING_BASIS_OR_AXIS,
                format!("claim {claim_id:?} repeats axis {:?}", k.trim()),
            ));
        }
    }
    if axis_keys.is_empty() {
        return Err(WastedbRefusal::new(
            codes::REF_MISSING_BASIS_OR_AXIS,
            format!("claim {claim_id:?} has no valid key=value axes (ADR-MAT-06)"),
        ));
    }

    // SI-only units in TSV packs (`E051`; US source literals belong in sidecar).
    if BANNED_NON_SI_UNITS.contains(&lower_unit.as_str()) {
        return Err(WastedbRefusal::new(
            codes::REF_MISSING_BASIS_OR_AXIS,
            format!(
                "claim {claim_id:?} uses non-SI unit {unit:?} in TSV pack; packs are SI-only (put US literals in sidecar)"
            ),
        ));
    }

    // Finite numeric value & uncertainty bracket check (`low <= value <= high`).
    let parsed: f64 = value.parse().map_err(|_| {
        WastedbRefusal::new(
            codes::REF_PARITY_OR_JSON_MANIFEST,
            format!("claim {claim_id:?} has non-numeric value {value:?}"),
        )
    })?;
    if !parsed.is_finite() {
        return Err(WastedbRefusal::new(
            codes::REF_PARITY_OR_JSON_MANIFEST,
            format!("claim {claim_id:?} has non-finite value {value:?}"),
        ));
    }
    if !uncertainty_low.eq_ignore_ascii_case("unstated") {
        let low: f64 = uncertainty_low.parse().map_err(|_| {
            WastedbRefusal::new(
                codes::REF_PARITY_OR_JSON_MANIFEST,
                format!("claim {claim_id:?} has non-numeric uncertainty_low {uncertainty_low:?}"),
            )
        })?;
        if !low.is_finite() || low > parsed {
            return Err(WastedbRefusal::new(
                codes::REF_PARITY_OR_JSON_MANIFEST,
                format!(
                    "claim {claim_id:?} has invalid uncertainty_low {uncertainty_low:?} for value {value:?}"
                ),
            ));
        }
    }
    if !uncertainty_high.eq_ignore_ascii_case("unstated") {
        let high: f64 = uncertainty_high.parse().map_err(|_| {
            WastedbRefusal::new(
                codes::REF_PARITY_OR_JSON_MANIFEST,
                format!("claim {claim_id:?} has non-numeric uncertainty_high {uncertainty_high:?}"),
            )
        })?;
        if !high.is_finite() || high < parsed {
            return Err(WastedbRefusal::new(
                codes::REF_PARITY_OR_JSON_MANIFEST,
                format!(
                    "claim {claim_id:?} has invalid uncertainty_high {uncertainty_high:?} for value {value:?}"
                ),
            ));
        }
    }

    let trimmed_cols = [
        claim_id,
        material_id,
        family,
        property,
        basis,
        axis,
        value,
        unit,
        uncertainty_low,
        uncertainty_high,
        evidence_class,
        licence_tier,
        source_ref,
    ];
    let mut ch = Sha256::new();
    for c in trimmed_cols {
        ch.update((c.len() as u64).to_be_bytes());
        ch.update(c.as_bytes());
    }
    let claim_digest = format!("sha256:{}", hex_lower(&ch.finalize()));

    Ok(PackClaim {
        pack_file: pack_file.to_string(),
        claim_id: claim_id.to_string(),
        material_id: material_id.to_string(),
        family: family.to_string(),
        property: property.to_string(),
        basis: basis.to_string(),
        axis: axis.to_string(),
        value: value.to_string(),
        unit: unit.to_string(),
        uncertainty_low: uncertainty_low.to_string(),
        uncertainty_high: uncertainty_high.to_string(),
        evidence_class: evidence_class.to_string(),
        licence_tier: licence_tier.to_string(),
        source_ref: source_ref.to_string(),
        claim_digest,
    })
}

fn validate_closure_group(
    group: &ClosureGroup,
    claims: &BTreeMap<String, PackClaim>,
) -> WastedbResult<()> {
    if group.allow_renormalization {
        return Err(WastedbRefusal::new(
            codes::REF_COMPOSITION_UNCLOSED,
            format!(
                "closure group {:?} sets allow_renormalization=true; composition packs must close explicitly without renormalization (P09)",
                group.group_id
            ),
        ));
    }
    if !group
        .member_claim_ids
        .contains(&group.other_member_claim_id)
    {
        return Err(WastedbRefusal::new(
            codes::REF_COMPOSITION_UNCLOSED,
            format!(
                "closure group {:?} omits explicit Other/Unknown member {:?} (P09)",
                group.group_id, group.other_member_claim_id
            ),
        ));
    }
    let mut seen = BTreeSet::new();
    let mut materials = BTreeSet::new();
    let mut sum = Ratio::ZERO;
    for cid in &group.member_claim_ids {
        if !seen.insert(cid) {
            return Err(WastedbRefusal::new(
                codes::REF_COMPOSITION_UNCLOSED,
                format!("closure group {:?} repeats member {cid:?}", group.group_id),
            ));
        }
        let claim = claims.get(cid).ok_or_else(|| {
            WastedbRefusal::new(
                codes::REF_BUNDLE_MISMATCH,
                format!(
                    "closure group {:?} references missing claim_id {cid:?}",
                    group.group_id
                ),
            )
        })?;
        if claim.basis != group.basis {
            return Err(WastedbRefusal::new(
                codes::REF_COMPOSITION_UNCLOSED,
                format!(
                    "closure group {:?} mixes basis {:?} with claim {cid:?} basis {:?}",
                    group.group_id, group.basis, claim.basis
                ),
            ));
        }
        let frac = parse_exact_decimal_ratio(&claim.value)?;
        // This named W0 composition is keyed by component. Two claims for the
        // same material would overwrite one another during the transformation.
        if group.group_id == MSW_2018_GROUP {
            if !materials.insert(claim.material_id.as_str()) {
                return Err(WastedbRefusal::new(
                    codes::REF_COMPOSITION_UNCLOSED,
                    format!("W0 composition repeats material {:?}", claim.material_id),
                ));
            }
            if cid == &group.other_member_claim_id
                && (claim.material_id != "msw_other" || (frac.num(), frac.den()) != (29, 1000))
            {
                return Err(WastedbRefusal::new(
                    codes::REF_COMPOSITION_UNCLOSED,
                    "the 2018 W0 composition must identify Other at exactly 2.9%",
                ));
            }
        }
        if frac.is_negative() {
            return Err(WastedbRefusal::new(
                codes::REF_COMPOSITION_UNCLOSED,
                format!(
                    "closure group {:?} member {cid:?} has negative mass fraction",
                    group.group_id
                ),
            ));
        }
        sum = sum.checked_add(frac).map_err(|e| {
            WastedbRefusal::new(
                codes::REF_COMPOSITION_UNCLOSED,
                format!("exact closure sum overflow: {e}"),
            )
        })?;
    }

    if group.group_id == MSW_2018_GROUP && materials != BTreeSet::from(MSW_2018_MATERIALS) {
        return Err(WastedbRefusal::new(
            codes::REF_COMPOSITION_UNCLOSED,
            format!("the 2018 W0 composition requires all nine materials, got {materials:?}"),
        ));
    }
    if sum != Ratio::ONE {
        return Err(WastedbRefusal::new(
            codes::REF_COMPOSITION_UNCLOSED,
            format!(
                "closure group {:?} sums to {sum} instead of exact 1 (no renormalization permitted; P09)",
                group.group_id
            ),
        ));
    }
    Ok(())
}

impl WasteMaterialBundle {
    /// Enforce inseparable bundle binding (`ADR-MAT-02`, `BD-055`, `FWASTE-REF-513`): a consumer cannot evaluate
    /// a pack alone or mix sidecar versions.
    pub fn verify_binding(
        &self,
        expected_bundle_digest: &str,
        expected_sidecar_digest: &str,
    ) -> WastedbResult<()> {
        if self.bundle_digest != expected_bundle_digest
            || self.sidecar_root_digest != expected_sidecar_digest
        {
            return Err(WastedbRefusal::new(
                codes::REF_BUNDLE_MISMATCH,
                format!(
                    "WasteMaterialBundle binding mismatch: bundle={} (want {}), sidecar={} (want {})",
                    self.bundle_digest,
                    expected_bundle_digest,
                    self.sidecar_root_digest,
                    expected_sidecar_digest
                ),
            ));
        }
        Ok(())
    }

    /// Execute a typed query against this bundle, enforcing ALL 6 negatives (`BD-050`) and indispensable sidecar
    /// fields (`BD-055`).
    pub fn query(&self, q: &WastedbQuery) -> WastedbResult<QueryAnswer> {
        // `INV-MAT-2`: pack answers are always `Estimated`, never `Validated`.
        if q.require_validated {
            return Err(WastedbRefusal::new(
                codes::REF_ESTIMATED_CEILING,
                format!(
                    "query for {}:{} demanded Validated evidence; wastedb is capped at Estimated (INV-MAT-2)",
                    q.material_id, q.property
                ),
            ));
        }

        // Negative #6 (`G-FALSE-FRIEND-W`): querying a solid-crystal material as bulk or in-place density!
        if q.bulk_or_in_place_density_query
            && let Some(solid) = self
                .claims
                .values()
                .find(|c| c.material_id == q.material_id && c.is_solid_false_friend())
        {
            return Err(WastedbRefusal::new(
                codes::REF_FALSE_FRIEND,
                format!(
                    "false friend: material {:?} carries solid intrinsic density ({} {}), refused for bulk or in-place query (G-FALSE-FRIEND-W)",
                    solid.material_id, solid.value, solid.unit
                ),
            ));
        }

        // Locate all matching claims by `(material_id, property)`. If only an alternate basis variant of moisture/BMP
        // exists for this material, raise explicit basis-swap refusal (`FWASTE-REF-103`, Negative #1)!
        let candidates: Vec<&PackClaim> = self
            .claims
            .values()
            .filter(|c| c.material_id == q.material_id && c.property == q.property)
            .collect();
        if candidates.is_empty() {
            if let Some(alt) = self.find_swapped_basis_claim(&q.material_id, &q.property) {
                return Err(WastedbRefusal::new(
                    codes::REF_BASIS_SWAP,
                    format!(
                        "moisture/BMP basis swap: requested {:?} on {:?}, but pack holds {:?} (basis {:?}); convert explicitly (KA-WST-03)",
                        q.property, q.material_id, alt.property, alt.basis
                    ),
                ));
            }
            return Err(WastedbRefusal::new(
                codes::REF_OUTSIDE_VALIDITY,
                format!(
                    "no claim found for material {:?} property {:?}",
                    q.material_id, q.property
                ),
            ));
        }

        // Negative #1 (`ADR-MAT-06`): explicit basis filtering across all matching claims!
        let basis_matches: Vec<&PackClaim> = candidates
            .iter()
            .copied()
            .filter(|c| c.basis == q.requested_basis)
            .collect();
        if basis_matches.is_empty() {
            let available: Vec<&str> = candidates.iter().map(|c| c.basis.as_str()).collect();
            return Err(WastedbRefusal::new(
                codes::REF_BASIS_SWAP,
                format!(
                    "basis swap on {}:{}: pack holds basis {:?}, query requested {:?}",
                    q.material_id, q.property, available, q.requested_basis
                ),
            ));
        }

        // Negative #4: empty required_axes is always refused before selecting among candidates.
        if q.required_axes.is_empty() {
            return Err(WastedbRefusal::new(
                codes::REF_MISSING_BASIS_OR_AXIS,
                format!(
                    "query for {}:{} omitted required axes (ADR-MAT-06)",
                    q.material_id, q.property
                ),
            ));
        }

        // Resolve the unique claim matching `(material_id, property, basis, required_axes)`.
        let claim = if basis_matches.len() == 1 {
            basis_matches[0]
        } else {
            let axis_matches: Vec<&PackClaim> = basis_matches
                .iter()
                .copied()
                .filter(|c| {
                    let cmap = c.axis_map();
                    q.required_axes.iter().all(|(k, v)| cmap.get(k) == Some(v))
                })
                .collect();
            match axis_matches.as_slice() {
                [only] => *only,
                [] => {
                    let any_missing_mandatory = basis_matches.iter().any(|c| {
                        c.axis_map().keys().any(|k| {
                            (k.ends_with("_known") || k == "volume_state" || k == "stp")
                                && !q.required_axes.contains_key(k)
                        })
                    });
                    if any_missing_mandatory {
                        return Err(WastedbRefusal::new(
                            codes::REF_MISSING_BASIS_OR_AXIS,
                            format!(
                                "query for {}:{} missing required axis among {} candidate claims (ADR-MAT-06)",
                                q.material_id,
                                q.property,
                                basis_matches.len()
                            ),
                        ));
                    }
                    return Err(WastedbRefusal::new(
                        codes::REF_OUTSIDE_VALIDITY,
                        format!(
                            "no candidate claim for {}:{} matched requested axes {:?}",
                            q.material_id, q.property, q.required_axes
                        ),
                    ));
                }
                many => {
                    let ids: Vec<&str> = many.iter().map(|c| c.claim_id.as_str()).collect();
                    return Err(WastedbRefusal::new(
                        codes::REF_MISSING_BASIS_OR_AXIS,
                        format!(
                            "ambiguous query for {}:{} matched {} claims {:?}; supply distinguishing axes (ADR-MAT-06)",
                            q.material_id,
                            q.property,
                            many.len(),
                            ids
                        ),
                    ));
                }
            }
        };

        // Negative #2 (`ADR-MAT-07`): authority parameter queried as a measurement -> FWASTE-REF-200!
        if claim.is_authority_parameter() && q.purpose != QueryPurpose::RegulatoryPurpose {
            return Err(WastedbRefusal::new(
                codes::REF_AUTHORITY_AS_MEASUREMENT,
                format!(
                    "claim {:?} is an authority-parameter-set convention, refused as a physical measurement (ADR-MAT-07)",
                    claim.claim_id
                ),
            ));
        }

        // Negative #4: verify all mandatory axes on the selected claim and reject mismatched requested axes.
        let claim_axes = claim.axis_map();
        for (k, want_v) in &claim_axes {
            // Every `*_known`, `volume_state`, or `stp` axis declared on the claim MUST be asserted by the query!
            if k.ends_with("_known") || k == "volume_state" || k == "stp" {
                match q.required_axes.get(k) {
                    Some(got_v) if got_v == want_v => {}
                    Some(got_v) => {
                        return Err(WastedbRefusal::new(
                            codes::REF_OUTSIDE_VALIDITY,
                            format!(
                                "axis {k:?} mismatch on {:?}: claim has {want_v:?}, query asked {got_v:?}",
                                claim.claim_id
                            ),
                        ));
                    }
                    None => {
                        return Err(WastedbRefusal::new(
                            codes::REF_MISSING_BASIS_OR_AXIS,
                            format!(
                                "query for {:?} missing required axis {k}={want_v} (ADR-MAT-06)",
                                claim.claim_id
                            ),
                        ));
                    }
                }
            }
        }
        for (k, req_v) in &q.required_axes {
            let Some(claim_v) = claim_axes.get(k) else {
                return Err(WastedbRefusal::new(
                    codes::REF_MISSING_BASIS_OR_AXIS,
                    format!("claim {:?} lacks required axis {k:?}", claim.claim_id),
                ));
            };
            if claim_v != req_v {
                return Err(WastedbRefusal::new(
                    codes::REF_OUTSIDE_VALIDITY,
                    format!(
                        "axis {k:?} mismatch on {:?}: claim has {claim_v:?}, query asked {req_v:?}",
                        claim.claim_id
                    ),
                ));
            }
        }

        // Unstated uncertainty -> NoClaim for point use (`FWASTE-REF-202`).
        if claim.has_unstated_uncertainty() {
            return Err(WastedbRefusal::new(
                codes::REF_UNSTATED_UNCERTAINTY,
                format!(
                    "claim {:?} has unstated uncertainty; refused as NoClaim for point use",
                    claim.claim_id
                ),
            ));
        }

        // Collect bound sidecar entries for this claim and verify indispensable sidecar field (`FWASTE-REF-513`).
        let sidecar_entries: Vec<SidecarEntry> = self
            .sidecar
            .entries
            .iter()
            .filter(|e| e.claim_id == claim.claim_id)
            .cloned()
            .collect();
        if let Some(req_kind) = &q.indispensable_sidecar_kind
            && !sidecar_entries.iter().any(|e| &e.kind == req_kind)
        {
            return Err(WastedbRefusal::new(
                codes::REF_BUNDLE_MISMATCH,
                format!(
                    "indispensable sidecar field {req_kind:?} missing for claim {:?}; never defaults (ADR-MAT-02)",
                    claim.claim_id
                ),
            ));
        }

        Ok(QueryAnswer {
            bundle_digest: self.bundle_digest.clone(),
            claim: claim.clone(),
            sidecar_entries,
        })
    }

    fn find_swapped_basis_claim(&self, material_id: &str, property: &str) -> Option<&PackClaim> {
        let swapped = match property {
            "moisture_content_dry_basis" => "moisture_content_wet_basis",
            "moisture_content_wet_basis" => "moisture_content_dry_basis",
            "bmp_per_volatile_solids" => "bmp_per_dry_mass",
            "bmp_per_dry_mass" => "bmp_per_volatile_solids",
            _ => return None,
        };
        self.claims
            .values()
            .find(|c| c.material_id == material_id && c.property == swapped)
    }

    /// Resolve a physical input through the same selection and evidence rules as a direct query.
    fn mrf_claim(
        &self,
        material: &str,
        property: &str,
        basis: &str,
        unit: &str,
        axes: &[(&str, &str)],
    ) -> WastedbResult<(String, Ratio)> {
        let claim = self
            .query(&WastedbQuery {
                material_id: material.into(),
                property: property.into(),
                requested_basis: basis.into(),
                required_axes: axes.iter().map(|&(k, v)| (k.into(), v.into())).collect(),
                purpose: QueryPurpose::PhysicalMeasurement,
                indispensable_sidecar_kind: None,
                require_validated: false,
                bulk_or_in_place_density_query: false,
            })?
            .claim;
        if claim.unit != unit {
            return Err(WastedbRefusal::new(
                codes::REF_OUTSIDE_VALIDITY,
                format!(
                    "claim {:?} has unit {:?}, expected {unit:?} for {property}",
                    claim.claim_id, claim.unit
                ),
            ));
        }
        // A float comparison can accept 1.000000000000000001 as one, or
        // underflow a tiny negative value to zero. Check the whole interval
        // in the arithmetic used by the material balance before point use.
        let exact = |field: &str| {
            parse_exact_decimal_ratio(field).map_err(|e| {
                WastedbRefusal::new(
                    codes::REF_OUTSIDE_VALIDITY,
                    format!(
                        "claim {:?} lies outside the exact range: {}",
                        claim.claim_id, e.cause
                    ),
                )
            })
        };
        let value = exact(&claim.value)?;
        let low = exact(&claim.uncertainty_low)?;
        let high = exact(&claim.uncertainty_high)?;
        if low.is_negative()
            || low > value
            || value > high
            || (unit == "kg/kg" && high > Ratio::ONE)
        {
            return Err(WastedbRefusal::new(
                codes::REF_OUTSIDE_VALIDITY,
                format!(
                    "claim {:?} value {value} or interval [{low}, {high}] is invalid for {property}",
                    claim.claim_id
                ),
            ));
        }
        Ok((claim.claim_id, value))
    }

    fn mrf_inputs(&self, member: &PackClaim) -> WastedbResult<MrfComponentInputs> {
        let mat = &member.material_id;
        let (fraction_claim_id, fraction) = self.mrf_claim(
            mat,
            "component_mass_fraction_as_generated",
            "as_generated_wet",
            "kg/kg",
            &[("year", "2018"), ("region", "US")],
        )?;
        if fraction_claim_id != member.claim_id {
            return Err(WastedbRefusal::new(
                codes::REF_BUNDLE_MISMATCH,
                format!(
                    "the selected fraction for {mat} is not closure member {:?}",
                    member.claim_id
                ),
            ));
        }
        let (moisture_claim_id, wet_basis_moisture) = self.mrf_claim(
            mat,
            "moisture_content_wet_basis",
            "wet_mass",
            "kg/kg",
            &[("moisture_basis_known", "true")],
        )?;
        let (bmp_claim_id, dry_bmp) = self.mrf_claim(
            mat,
            "bmp_per_dry_mass",
            "dry_mass",
            "m3_CH4/Mg",
            &[("mass_basis_known", "true"), ("stp", W0_GAS_STP)],
        )?;
        Ok(MrfComponentInputs {
            fraction,
            wet_basis_moisture,
            dry_bmp,
            fraction_claim_id,
            moisture_claim_id,
            bmp_claim_id,
        })
    }

    /// `GATE-MAT-03` MRF paper-removal transformation oracle: removes `paper_capture_fraction` (e.g. `3/5`) of the
    /// `msw_paper` component from an `input_mass_kg` stream carrying the exact `msw_composition_2018_as_generated`
    /// simplex (`Other = 2.9%`, exact sum `1.000`, zero renormalization).
    ///
    /// Proves:
    /// - Exact total mass conservation: `recovered_paper_kg + residual_total_kg == input_mass_kg`
    /// - Exact per-component mass conservation
    /// - Downstream residual composition closes to exact `1/1` with `msw_other` still present
    /// - Downstream dry-basis BMP (`m3_CH4/Mg_dry`) changes deterministically when paper is removed!
    pub fn mrf_remove_paper_oracle(
        &self,
        input_mass_kg: i128,
        paper_capture_fraction: Ratio,
    ) -> WastedbResult<MrfPaperRemovalResult> {
        if input_mass_kg <= 0 {
            return Err(WastedbRefusal::new(
                codes::REF_OUTSIDE_VALIDITY,
                "input_mass_kg must be positive",
            ));
        }
        if paper_capture_fraction.is_negative() || paper_capture_fraction > Ratio::ONE {
            return Err(WastedbRefusal::new(
                codes::REF_OUTSIDE_VALIDITY,
                "paper_capture_fraction must lie in [0, 1]",
            ));
        }
        let group = self
            .sidecar
            .closure_groups
            .iter()
            .find(|g| g.group_id == MSW_2018_GROUP)
            .ok_or_else(|| {
                WastedbRefusal::new(
                    codes::REF_BUNDLE_MISMATCH,
                    "missing msw_composition_2018_as_generated closure group",
                )
            })?;

        let total_in = Ratio::int(input_mass_kg)
            .map_err(|e| WastedbRefusal::new(codes::REF_COMPOSITION_UNCLOSED, e.to_string()))?;
        let mut upstream_masses: BTreeMap<String, Ratio> = BTreeMap::new();
        let mut residual_masses: BTreeMap<String, Ratio> = BTreeMap::new();
        let mut inputs = BTreeMap::new();
        let mut recovered_paper_kg = Ratio::ZERO;

        for cid in &group.member_claim_ids {
            let claim = self.claims.get(cid).ok_or_else(|| {
                WastedbRefusal::new(
                    codes::REF_BUNDLE_MISMATCH,
                    format!("closure group references missing claim_id {cid:?}"),
                )
            })?;
            let component = self.mrf_inputs(claim)?;
            let comp_mass = total_in
                .checked_mul(component.fraction)
                .map_err(|e| WastedbRefusal::new(codes::REF_COMPOSITION_UNCLOSED, e.to_string()))?;
            inputs.insert(claim.material_id.clone(), component);
            upstream_masses.insert(claim.material_id.clone(), comp_mass);
            if claim.material_id == "msw_paper" {
                let removed = comp_mass.checked_mul(paper_capture_fraction).map_err(|e| {
                    WastedbRefusal::new(codes::REF_COMPOSITION_UNCLOSED, e.to_string())
                })?;
                let kept = comp_mass.checked_sub(removed).map_err(|e| {
                    WastedbRefusal::new(codes::REF_COMPOSITION_UNCLOSED, e.to_string())
                })?;
                recovered_paper_kg = removed;
                residual_masses.insert(claim.material_id.clone(), kept);
            } else {
                residual_masses.insert(claim.material_id.clone(), comp_mass);
            }
        }

        let mut residual_total_kg = Ratio::ZERO;
        for m in residual_masses.values() {
            residual_total_kg = residual_total_kg
                .checked_add(*m)
                .map_err(|e| WastedbRefusal::new(codes::REF_COMPOSITION_UNCLOSED, e.to_string()))?;
        }

        // Exact conservation check.
        let conserved_sum = recovered_paper_kg
            .checked_add(residual_total_kg)
            .map_err(|e| WastedbRefusal::new(codes::REF_COMPOSITION_UNCLOSED, e.to_string()))?;
        if conserved_sum != total_in {
            return Err(WastedbRefusal::new(
                codes::REF_COMPOSITION_UNCLOSED,
                format!("mass conservation failed: {conserved_sum} != {total_in}"),
            ));
        }

        let mut residual_fractions = BTreeMap::new();
        let mut residual_frac_sum = Ratio::ZERO;
        for (mat, m) in &residual_masses {
            let f = m
                .checked_div(residual_total_kg)
                .map_err(|e| WastedbRefusal::new(codes::REF_COMPOSITION_UNCLOSED, e.to_string()))?;
            residual_frac_sum = residual_frac_sum
                .checked_add(f)
                .map_err(|e| WastedbRefusal::new(codes::REF_COMPOSITION_UNCLOSED, e.to_string()))?;
            residual_fractions.insert(mat.clone(), f);
        }
        if residual_frac_sum != Ratio::ONE {
            return Err(WastedbRefusal::new(
                codes::REF_COMPOSITION_UNCLOSED,
                format!("residual composition did not close to 1: {residual_frac_sum}"),
            ));
        }

        // Compute mass-weighted dry BMP (m3 CH4 / Mg dry) before and after paper removal.
        let upstream_bmp = Self::weighted_dry_bmp(&inputs, &upstream_masses)?;
        let residual_bmp = Self::weighted_dry_bmp(&inputs, &residual_masses)?;

        Ok(MrfPaperRemovalResult {
            input_mass_kg: total_in,
            recovered_paper_kg,
            residual_total_kg,
            inputs,
            upstream_masses,
            residual_masses,
            residual_fractions,
            upstream_dry_bmp_m3_per_mg: upstream_bmp.approximate_bmp(),
            residual_dry_bmp_m3_per_mg: residual_bmp.approximate_bmp(),
            upstream_dry_balance: upstream_bmp,
            residual_dry_balance: residual_bmp,
        })
    }

    fn weighted_dry_bmp(
        inputs: &BTreeMap<String, MrfComponentInputs>,
        wet_masses: &BTreeMap<String, Ratio>,
    ) -> WastedbResult<DryMethaneBalance> {
        let outside = |e: ArithError| {
            WastedbRefusal::new(
                codes::REF_OUTSIDE_VALIDITY,
                format!("dry methane potential: {e}"),
            )
        };
        let mut total_dry_kg = Ratio::ZERO;
        let mut total_ch4_l = Ratio::ZERO; // m3/Mg == L/kg
        for (mat, wet_kg) in wet_masses {
            let component = &inputs[mat];
            let solids = Ratio::ONE
                .checked_sub(component.wet_basis_moisture)
                .map_err(outside)?;
            let dry_kg = wet_kg.checked_mul(solids).map_err(outside)?;
            let gas_l = dry_kg.checked_mul(component.dry_bmp).map_err(outside)?;
            total_dry_kg = total_dry_kg.checked_add(dry_kg).map_err(outside)?;
            total_ch4_l = total_ch4_l.checked_add(gas_l).map_err(outside)?;
        }
        if total_dry_kg <= Ratio::ZERO {
            return Err(WastedbRefusal::new(
                codes::REF_OUTSIDE_VALIDITY,
                "weighted dry mass must be positive",
            ));
        }
        Ok(DryMethaneBalance {
            dry_mass_kg: total_dry_kg,
            methane_potential_l: total_ch4_l,
            bmp_m3_per_mg: total_ch4_l.checked_div(total_dry_kg).map_err(outside)?,
        })
    }
}

/// Exact dry mass and estimated methane potential under the W0 gas conditions.
/// One litre per kilogram equals one cubic metre per megagram.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct DryMethaneBalance {
    pub dry_mass_kg: Ratio,
    pub methane_potential_l: Ratio,
    pub bmp_m3_per_mg: Ratio,
}

impl DryMethaneBalance {
    pub const ROUNDING: Rounding = Rounding::HalfEven;

    /// Round the rational once. Converting to binary first can put both
    /// sides of a decimal tie on the same side of the display threshold.
    pub fn display_bmp(&self) -> WastedbResult<Decimal> {
        self.bmp_m3_per_mg
            .to_decimal(4, Self::ROUNDING)
            .map_err(|e| {
                WastedbRefusal::new(
                    codes::REF_OUTSIDE_VALIDITY,
                    format!("dry methane potential at four decimal places: {e}"),
                )
            })
    }

    fn approximate_bmp(&self) -> f64 {
        self.bmp_m3_per_mg.num() as f64 / self.bmp_m3_per_mg.den() as f64
    }
}

/// Selected once per material and reused before and after removing paper.
#[derive(Debug, Clone)]
pub struct MrfComponentInputs {
    pub fraction_claim_id: String,
    pub moisture_claim_id: String,
    pub bmp_claim_id: String,
    fraction: Ratio,
    wet_basis_moisture: Ratio,
    dry_bmp: Ratio,
}

/// Output of [`WasteMaterialBundle::mrf_remove_paper_oracle`] (`GATE-MAT-03`).
#[derive(Debug, Clone)]
pub struct MrfPaperRemovalResult {
    pub inputs: BTreeMap<String, MrfComponentInputs>,
    pub input_mass_kg: Ratio,
    pub recovered_paper_kg: Ratio,
    pub residual_total_kg: Ratio,
    pub upstream_masses: BTreeMap<String, Ratio>,
    pub residual_masses: BTreeMap<String, Ratio>,
    pub residual_fractions: BTreeMap<String, Ratio>,
    pub upstream_dry_balance: DryMethaneBalance,
    pub residual_dry_balance: DryMethaneBalance,
    /// Approximation for existing numerical callers. Use the balance for reporting.
    pub upstream_dry_bmp_m3_per_mg: f64,
    /// Approximation for existing numerical callers. Use the balance for reporting.
    pub residual_dry_bmp_m3_per_mg: f64,
}

/// First oracle (§47.4): Buswell stoichiometry for cellulose `C6H10O5 + H2O -> 3 CH4 + 3 CO2` at STP
/// (`22.414 L/mol`, molar mass `162.1406 g/mol`) -> `0.4147 L CH4 / g`.
pub fn buswell_cellulose_ch4_l_per_g() -> f64 {
    const MOLAR_VOLUME_STP_L: f64 = 22.414;
    const CELLULOSE_MOLAR_MASS_G: f64 = 162.1406;
    (3.0 * MOLAR_VOLUME_STP_L) / CELLULOSE_MOLAR_MASS_G
}

/// First oracle (§47.4): unit conversion `100 m³/Mg = 3,203.69 ft³/st` at stated gas standard conditions.
/// Exact SI factors: `1 st = 0.90718474 Mg`, `1 m³ = 35.31466672148859 ft³`.
pub fn gas_yield_m3_per_mg_to_ft3_per_st(m3_per_mg: f64) -> f64 {
    const FT3_PER_M3: f64 = 1.0 / (0.3048 * 0.3048 * 0.3048);
    const MG_PER_SHORT_TON: f64 = 0.907_184_74;
    m3_per_mg * FT3_PER_M3 * MG_PER_SHORT_TON
}

/// Parse an exact decimal (e.g. `"0.231"`, `"1.000"`, `"29"`, `"1e-1"`) without floating-point rounding.
pub fn parse_exact_decimal_ratio(s: &str) -> WastedbResult<Ratio> {
    let t = s.trim();
    if t.is_empty() {
        return Err(WastedbRefusal::new(
            codes::REF_PARITY_OR_JSON_MANIFEST,
            "empty decimal literal",
        ));
    }
    let (neg, body) = if let Some(rest) = t.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = t.strip_prefix('+') {
        (false, rest)
    } else {
        (false, t)
    };
    let overflow = || {
        WastedbRefusal::new(
            codes::REF_PARITY_OR_JSON_MANIFEST,
            format!("decimal scale overflow {s:?}"),
        )
    };
    let (body, exponent) = match body.split_once(['e', 'E']) {
        Some((mantissa, exp)) => (
            mantissa,
            exp.parse::<i32>().map_err(|_| {
                WastedbRefusal::new(
                    codes::REF_PARITY_OR_JSON_MANIFEST,
                    format!("invalid exponent in {s:?}"),
                )
            })?,
        ),
        None => (body, 0),
    };
    let (int_part, frac_part) = match body.split_once('.') {
        Some((a, b)) => (a, b),
        None => (body, ""),
    };
    if int_part.is_empty() && frac_part.is_empty() {
        return Err(WastedbRefusal::new(
            codes::REF_PARITY_OR_JSON_MANIFEST,
            format!("invalid decimal {s:?}"),
        ));
    }
    if !int_part.bytes().all(|b| b.is_ascii_digit())
        || !frac_part.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(WastedbRefusal::new(
            codes::REF_PARITY_OR_JSON_MANIFEST,
            format!("non-digit in decimal {s:?}"),
        ));
    }
    let digits = format!("{int_part}{frac_part}");
    let significant = digits.trim_end_matches('0');
    if significant.is_empty() {
        return Ok(Ratio::ZERO);
    }
    let scale = i32::try_from(significant.len())
        .map_err(|_| overflow())?
        .checked_sub(i32::try_from(int_part.len()).map_err(|_| overflow())?)
        .and_then(|n| n.checked_sub(exponent))
        .ok_or_else(overflow)?;
    let mut num: i128 = significant.parse().map_err(|_| {
        WastedbRefusal::new(
            codes::REF_PARITY_OR_JSON_MANIFEST,
            format!("decimal overflow {s:?}"),
        )
    })?;
    if neg {
        num = num.checked_neg().ok_or_else(|| {
            WastedbRefusal::new(
                codes::REF_PARITY_OR_JSON_MANIFEST,
                format!("decimal negation overflow {s:?}"),
            )
        })?;
    }
    let factor = 10_i128
        .checked_pow(scale.unsigned_abs())
        .ok_or_else(overflow)?;
    let den = if scale < 0 {
        num = num.checked_mul(factor).ok_or_else(overflow)?;
        1
    } else {
        factor
    };
    Ratio::new(num, den)
        .map_err(|e| WastedbRefusal::new(codes::REF_PARITY_OR_JSON_MANIFEST, e.to_string()))
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    hex_lower(&h.finalize())
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}
