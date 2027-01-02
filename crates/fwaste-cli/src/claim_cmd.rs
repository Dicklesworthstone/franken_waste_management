//! Claim inspection and fusion verbs (`fwaste claim show|why|lineage|diff|fuse`, plan §8.6; BD-013,
//! GATE-CLAIM-01) wired directly to [`fwaste_core::claim`].
//!
//! A claim store JSON file has the shape:
//! ```json
//! { "claims": [ <ClaimDraft JSON>, ... ], "sets": [ <QuantitySet JSON>, ... ] }
//! ```
//! Raw claim entries are decoded on demand through [`ClaimRecord::decode`] so that any stored claim missing its
//! evidence class or basis raises the exact typed `FWASTE-REF-210` refusal (exit 3) rather than a generic parse error.
//! Every emitted envelope is checked against `GATE-CLAIM-01` (no bare numbers; every exact quantity inside a claim
//! carrying basis, evidence class and all five knowledge dimensions).

mod monitor;

use crate::grammar::Call;
use fwaste_core::claim::{
    AbsentReading, ClaimDraft, ClaimRecord, Combined, CoverageTier, EvidenceClass, FusionRule,
    PointRefused, QuantitySet, Representation, SetMember, assume_independent,
};
use fwaste_core::ids::{MeasurandId, RefId};
use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_core::time::TxTime;
use fwaste_core::units::BasisVector;
use fwaste_core::{CoreError, Ratio, Rounding};
use fwaste_wire::canonical::{from_strict_json, to_canonical_bytes};
use fwaste_wire::exact::{Decimal, Exact};
use serde_json::{Map, Value, json};
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

/// Failure from any `fwaste claim …` command.
#[derive(Debug)]
pub enum ClaimCmdError {
    MissingInput(String),
    Usage(String),
    Refused(Refusal),
    /// Refused point read on a `QuantitySet` (`REF-230` or `REF-904` or `REF-213`) returning the set itself.
    PointRefused(Box<PointRefused>),
}

impl From<CoreError> for ClaimCmdError {
    fn from(e: CoreError) -> Self {
        match e {
            CoreError::Refused(r) => ClaimCmdError::Refused(r),
            other => ClaimCmdError::Usage(other.to_string()),
        }
    }
}

#[derive(Debug)]
pub(crate) struct RawStore {
    path: PathBuf,
    pub(crate) pin: String,
    claims: Vec<Value>,
    sets: Vec<QuantitySetInput>,
}

#[derive(Debug)]
struct QuantitySetInput {
    id: RefId,
    subject: RefId,
    measurand: MeasurandId,
    common_basis: BasisVector,
    members: Vec<SetMember>,
    fusion: FusionRule,
    coverage: CoverageTier,
}

fn parse_set_input(v: Value) -> Result<QuantitySetInput, ClaimCmdError> {
    let Value::Object(mut o) = v else {
        return Err(ClaimCmdError::Usage(
            "each entry in `sets` must be a JSON object".into(),
        ));
    };
    let mut take = |k: &str| -> Result<Value, ClaimCmdError> {
        o.remove(k)
            .ok_or_else(|| ClaimCmdError::Usage(format!("quantity set is missing field `{k}`")))
    };
    let id: RefId = serde_json::from_value(take("id")?)
        .map_err(|e| ClaimCmdError::Usage(format!("quantity set `id`: {e}")))?;
    let subject: RefId = serde_json::from_value(take("subject")?)
        .map_err(|e| ClaimCmdError::Usage(format!("quantity set `subject`: {e}")))?;
    let measurand: MeasurandId = serde_json::from_value(take("target")?)
        .map_err(|e| ClaimCmdError::Usage(format!("quantity set `target`: {e}")))?;
    let common_basis: BasisVector = serde_json::from_value(take("common_basis")?)
        .map_err(|e| ClaimCmdError::Usage(format!("quantity set `common_basis`: {e}")))?;
    let members: Vec<SetMember> = serde_json::from_value(take("members")?)
        .map_err(|e| ClaimCmdError::Usage(format!("quantity set `members`: {e}")))?;
    let fusion: FusionRule = serde_json::from_value(take("fusion")?)
        .map_err(|e| ClaimCmdError::Usage(format!("quantity set `fusion`: {e}")))?;
    let coverage: CoverageTier = serde_json::from_value(take("coverage")?)
        .map_err(|e| ClaimCmdError::Usage(format!("quantity set `coverage`: {e}")))?;
    if let Some((extra, _)) = o.into_iter().next() {
        return Err(ClaimCmdError::Usage(format!(
            "quantity set has unknown field `{extra}`"
        )));
    }
    Ok(QuantitySetInput {
        id,
        subject,
        measurand,
        common_basis,
        members,
        fusion,
        coverage,
    })
}

fn load_store(path: &Path) -> Result<RawStore, ClaimCmdError> {
    open(path, None, None)
}

/// Verify the exact bytes once before interpreting any rows. Duplicate identities used to
/// select the first row in show but the last row in the lineage index.
pub(crate) fn open(
    path: &Path,
    expected: Option<&str>,
    cut: Option<TxTime>,
) -> Result<RawStore, ClaimCmdError> {
    let bytes = std::fs::read(path).map_err(|e| {
        ClaimCmdError::MissingInput(format!(
            "the claim store {:?} could not be read ({e}); pass --store <file>",
            path.display()
        ))
    })?;
    let pin = format!("sha256:{:x}", Sha256::digest(&bytes));
    if expected.is_some_and(|want| want != pin) {
        return Err(ClaimCmdError::Refused(Refusal::new(
            RefCode::Ref530,
            "the claim store differs from the pinned bytes. Restore the reviewed store before retrying",
        )));
    }
    let root: Value = from_strict_json(&bytes).map_err(|e| {
        ClaimCmdError::Usage(format!(
            "claim store {:?} is not valid JSON ({e})",
            path.display()
        ))
    })?;
    let Value::Object(mut o) = root else {
        return Err(ClaimCmdError::Usage(format!(
            "claim store {:?} must be a JSON object with `claims` and/or `sets` arrays",
            path.display()
        )));
    };
    let mut claims = match o.remove("claims") {
        None => Vec::new(),
        Some(Value::Array(a)) => a,
        Some(_) => {
            return Err(ClaimCmdError::Usage(
                "claim store `claims` must be a JSON array".into(),
            ));
        }
    };
    let sets = match o.remove("sets") {
        None => Vec::new(),
        Some(Value::Array(a)) => a
            .into_iter()
            .map(parse_set_input)
            .collect::<Result<Vec<_>, _>>()?,
        Some(_) => {
            return Err(ClaimCmdError::Usage(
                "claim store `sets` must be a JSON array".into(),
            ));
        }
    };
    if let Some((extra, _)) = o.into_iter().next() {
        return Err(ClaimCmdError::Usage(format!(
            "claim store {:?} has unknown top-level field `{extra}`",
            path.display()
        )));
    }
    let mut ids = BTreeSet::new();
    for id in claims.iter().filter_map(|row| row.get("id")?.as_str()) {
        if !ids.insert(id) {
            return Err(ClaimCmdError::Usage(format!("duplicate claim id {id:?}")));
        }
    }
    let mut set_ids = BTreeSet::new();
    for set in &sets {
        if !set_ids.insert(set.id.as_str()) {
            return Err(ClaimCmdError::Usage(format!(
                "duplicate set id {:?}",
                set.id
            )));
        }
    }
    if let Some(at) = cut {
        // ClaimRecord::decode still diagnoses malformed timestamps on the requested row.
        claims.retain(|raw| {
            raw.get("as_of")
                .and_then(Value::as_str)
                .and_then(|s| TxTime::parse(s).ok())
                .is_none_or(|time| time <= at)
        });
    }
    Ok(RawStore {
        path: path.to_owned(),
        pin,
        claims,
        sets,
    })
}

impl RawStore {
    pub(crate) fn query(self, call: &Call) -> Result<Value, ClaimCmdError> {
        let args = &call.args;
        match call.verb.id {
            "claim.show" => show_in(
                &self,
                &args[0],
                call.has("--require-known"),
                call.has("--cite-as-measured"),
                call.flag("--read-absence"),
            ),
            "claim.why" if call.has("--check-fields") => check_fields(&self, &args[0]),
            "claim.why" => why_in(&self, &args[0]),
            "claim.lineage" => lineage_in(&self, &args[0], call.flag("--against")),
            "claim.diff" => diff_in(&self, &args[0], &args[1], call.has("--assume-independent")),
            "claim.fuse" => fuse_in(
                self,
                call.flag("--rule"),
                call.flag("--set"),
                call.has("--point"),
            ),
            _ => unreachable!("only claim reads dispatch here"),
        }
    }
}

fn find_raw_claim<'a>(store: &'a RawStore, id: &str) -> Result<&'a Value, ClaimCmdError> {
    store
        .claims
        .iter()
        .find(|v| v.get("id").and_then(Value::as_str) == Some(id))
        .ok_or_else(|| {
            ClaimCmdError::MissingInput(format!(
                "claim {id:?} was not found in the store ({} claim(s) present)",
                store.claims.len()
            ))
        })
}

fn decode_claim(raw: &Value) -> Result<ClaimRecord, ClaimCmdError> {
    let bytes = to_canonical_bytes(raw)
        .map_err(|e| ClaimCmdError::Usage(format!("claim JSON canonicalization: {e:?}")))?;
    ClaimRecord::decode(&bytes).map_err(ClaimCmdError::from)
}

fn claim_to_wire_json(c: &ClaimRecord) -> Result<Value, ClaimCmdError> {
    let mut obj: Map<String, Value> = match serde_json::to_value(c)
        .map_err(|e| ClaimCmdError::Usage(format!("serialize claim: {e}")))?
    {
        Value::Object(m) => m,
        _ => {
            return Err(ClaimCmdError::Usage(
                "claim did not serialize as object".into(),
            ));
        }
    };
    // Ancestor entries are provenance pointers, not standalone claims: represent their evidence class as a label so
    // GATE-CLAIM-01's schema walk does not misclassify an ancestor pointer as a claim missing basis/knowledge.
    let ancestry: Vec<Value> = c
        .ancestry()
        .iter()
        .map(|a| {
            json!({
                "claim": a.claim,
                "world": a.world,
                "ancestor_evidence_class": a.evidence.name(),
            })
        })
        .collect();
    obj.insert("ancestry".into(), Value::Array(ancestry));
    Ok(Value::Object(obj))
}

fn claim_to_value_result(c: &ClaimRecord) -> Result<Value, ClaimCmdError> {
    let Value::Object(mut obj) = claim_to_wire_json(c)? else {
        unreachable!("claim_to_wire_json always returns an object");
    };
    obj.insert("kind".into(), json!("value"));
    Ok(Value::Object(obj))
}

fn is_back_cast(e: &EvidenceClass) -> bool {
    matches!(
        e,
        EvidenceClass::Reported {
            method: fwaste_core::claim::MethodFlag::Other,
            ..
        }
    )
}

fn has_back_cast_lineage(c: &ClaimRecord) -> bool {
    is_back_cast(c.evidence()) || c.ancestry().iter().any(|a| is_back_cast(&a.evidence))
}

fn has_synthetic_lineage(c: &ClaimRecord) -> bool {
    matches!(c.evidence(), EvidenceClass::Synthetic { .. })
        || c.ancestry()
            .iter()
            .any(|a| matches!(a.evidence, EvidenceClass::Synthetic { .. }))
}

/// `fwaste claim show <id> --store <file> [--require-known] [--cite-as-measured]` (§8.6).
pub fn show(
    store_path: &Path,
    id: &str,
    require_known: bool,
    cite_as_measured: bool,
) -> Result<Value, ClaimCmdError> {
    show_in(
        &load_store(store_path)?,
        id,
        require_known,
        cite_as_measured,
        None,
    )
}

fn show_in(
    store: &RawStore,
    id: &str,
    require_known: bool,
    cite_as_measured: bool,
    absence: Option<&str>,
) -> Result<Value, ClaimCmdError> {
    let raw = find_raw_claim(store, id)?;
    let claim = decode_claim(raw)?;
    if let Some(request) = absence {
        return interpret_absence(store, &claim, request, require_known || cite_as_measured);
    }
    if require_known {
        claim.require_known()?;
        if claim.forecast().is_some() {
            return Err(ClaimCmdError::MissingInput(
                "A stored forecast is a historical record. Check its current standing with --run <dir> --monitor <file> at the requested --as-of before requiring Known.".into(),
            ));
        }
    }
    if cite_as_measured {
        claim.cite_as_measured()?;
    }
    let mut value = claim_to_value_result(&claim)?;
    if claim.forecast().is_some() {
        value["monitor_review"] = json!({"state":"unchecked","reading":"as_recorded"});
    }
    Ok(value)
}

/// This is a field inventory of a draft, never a successful read of a refused value.
fn check_fields(store: &RawStore, id: &str) -> Result<Value, ClaimCmdError> {
    let raw = find_raw_claim(store, id)?;
    let draft: ClaimDraft = serde_json::from_value(raw.clone())
        .map_err(|e| ClaimCmdError::Usage(format!("invalid claim draft {id:?}: {e}")))?;
    let mut missing = Vec::new();
    if draft.evidence.is_none() {
        missing.push("evidence");
    }
    if draft.basis.is_empty() {
        missing.push("basis");
    }
    let advice = if missing.is_empty() {
        ClaimRecord::new(draft)?;
        "Both fields are present. Read the claim to inspect its knowledge state."
    } else {
        "Recover the missing evidence class and applicable basis from the original source. Do not infer them from the amount."
    };
    Ok(
        json!({"kind":"report", "claim_id":id, "missing_fields":missing,
        "store_pin":store.pin, "recovery":advice}),
    )
}

fn interpret_absence(
    store: &RawStore,
    claim: &ClaimRecord,
    request: &str,
    asks_for_value: bool,
) -> Result<Value, ClaimCmdError> {
    let Representation::Absent { absence } = claim.reading().value else {
        return Err(ClaimCmdError::Usage(
            "--read-absence needs an absent row".into(),
        ));
    };
    let reading = match request {
        "censored" => AbsentReading::Censored,
        "zero" => AbsentReading::Zero,
        _ => {
            return Err(ClaimCmdError::Usage(
                "--read-absence takes censored or zero".into(),
            ));
        }
    };
    let evidence = absence.applicability.as_ref().and_then(|link| {
        find_raw_claim(store, link.as_str())
            .and_then(decode_claim)
            .ok()
    });
    claim.check_absence_reading(reading, evidence.as_ref())?;
    if asks_for_value {
        return Err(ClaimCmdError::Usage(
            "a censored absence cannot satisfy --require-known or --cite-as-measured".into(),
        ));
    }
    Ok(
        json!({"kind":"report", "claim_id":claim.id(), "absence":absence,
        "reading":"censored", "scope":"generation", "capacity_bound":null,
        "applicability_reference_resolved":true, "threshold_independently_verified":false}),
    )
}

/// `fwaste claim why <id> --store <file>` (§8.6): epistemic explanation of a claim (evidence class, all five
/// orthogonal knowledge dimensions, observation lineage, ancestry, back-cast/synthetic warnings, and absence).
///
/// If the raw claim in the store omits `evidence` or `basis`, `why` still enforces `ClaimRecord::decode` so the
/// caller receives the exact `FWASTE-REF-210` diagnosis (or full explanation when valid).
pub fn why(store_path: &Path, id: &str) -> Result<Value, ClaimCmdError> {
    why_in(&load_store(store_path)?, id)
}

fn why_in(store: &RawStore, id: &str) -> Result<Value, ClaimCmdError> {
    let raw = find_raw_claim(store, id)?;
    let claim = decode_claim(raw)?;
    let reading = claim.reading();
    let back_cast = has_back_cast_lineage(&claim);
    let synthetic = has_synthetic_lineage(&claim);
    let mut warnings: Vec<&str> = Vec::new();
    if back_cast {
        warnings.push(
            "rests on back-cast history (method OTHER); cannot be cited as measured (REF-232)",
        );
    }
    if synthetic {
        warnings.push(
            "carries synthetic Sim evidence; cannot enter twin or Shadow stores (INV-CLAIM-2)",
        );
    }
    if !matches!(
        reading.knowledge.freshness,
        fwaste_core::claim::Freshness::Current
    ) {
        warnings.push("freshness is Stale; verify staleness clock before decision use");
    }
    if !matches!(
        reading.knowledge.consistency,
        fwaste_core::claim::Consistency::Consistent
    ) {
        warnings.push("consistency is Conflicted; inspect contradiction before point use");
    }
    if !matches!(
        reading.knowledge.visibility,
        fwaste_core::claim::Visibility::Visible
    ) {
        warnings.push("visibility is Redacted");
    }
    let absence = match reading.value {
        Representation::Absent { absence } => {
            Some(serde_json::to_value(absence).unwrap_or(Value::Null))
        }
        _ => None,
    };
    let claim_json = claim_to_wire_json(&claim)?;
    Ok(json!({
        "kind": "report",
        "claim_id": claim.id(),
        "world": claim.world(),
        "subject": claim.subject(),
        "evidence_class_name": reading.evidence.name(),
        "verification": claim.verification(),
        "supersedes": claim.supersedes(),
        "back_cast_in_ancestry": back_cast,
        "synthetic_in_ancestry": synthetic,
        "observation_events": claim.lineage().len(),
        "ancestors": claim.ancestry().len(),
        "absence": absence,
        "warnings": warnings,
        "claim": claim_json,
    }))
}

fn collect_calibrations(c: &ClaimRecord) -> Vec<String> {
    let mut out = BTreeSet::new();
    for ev in std::iter::once(c.evidence()).chain(c.ancestry().iter().map(|a| &a.evidence)) {
        if let EvidenceClass::ModelledCalibrated { calibration, .. } = ev {
            out.insert(calibration.to_string());
        }
    }
    out.into_iter().collect()
}

/// `fwaste claim lineage <id> --store <file> [--against <other_id>]` (§8.6, ADR-CLAIM-04/05):
/// traces the observation lineage, shared common-mode errors, calibrations, and transitive ancestor DAG in the store.
/// With `--against <other_id>`, checks [`assume_independent`] (`FWASTE-REF-214` on shared ancestry/calibration).
pub fn lineage(store_path: &Path, id: &str, against: Option<&str>) -> Result<Value, ClaimCmdError> {
    lineage_in(&load_store(store_path)?, id, against)
}

fn lineage_in(store: &RawStore, id: &str, against: Option<&str>) -> Result<Value, ClaimCmdError> {
    let root = decode_claim(find_raw_claim(store, id)?)?;

    if let Some(other_id) = against {
        let other = decode_claim(find_raw_claim(store, other_id)?)?;
        assume_independent(&root, &other)?;
    }

    // Index all decodable claims in the store by id so transitive ancestry can be walked when present.
    let mut by_id: BTreeMap<String, ClaimRecord> = BTreeMap::new();
    for raw in &store.claims {
        if let Ok(c) = decode_claim(raw) {
            by_id.insert(c.id().to_string(), c);
        }
    }

    let mut visited = BTreeSet::new();
    let mut queue = VecDeque::new();
    visited.insert(root.id().to_string());
    queue.push_back(root.id().to_string());

    let mut events = BTreeSet::new();
    let mut citations = BTreeSet::new();
    let mut shared_errors = BTreeSet::new();
    let mut calibrations = BTreeSet::new();
    let mut edges = Vec::new();
    let mut transitive_nodes = Vec::new();

    while let Some(cur_id) = queue.pop_front() {
        let Some(cur) = by_id.get(&cur_id) else {
            continue;
        };
        transitive_nodes.push(json!({
            "id": cur.id(),
            "world": cur.world(),
            "evidence_class": cur.evidence().name(),
            "observation_count": cur.lineage().len(),
            "ancestor_count": cur.ancestry().len(),
        }));
        for l in cur.lineage() {
            events.insert(l.event.to_string());
            for c in &l.citations {
                citations.insert(c.to_string());
            }
            for e in &l.shared_errors {
                shared_errors.insert(e.to_string());
            }
        }
        for cal in collect_calibrations(cur) {
            calibrations.insert(cal);
        }
        for anc in cur.ancestry() {
            edges.push(json!({
                "from": cur.id(),
                "to": anc.claim,
                "ancestor_world": anc.world,
                "ancestor_evidence_class": anc.evidence.name(),
            }));
            if visited.insert(anc.claim.to_string()) {
                queue.push_back(anc.claim.to_string());
            }
        }
    }

    Ok(json!({
        "kind": "report",
        "claim_id": root.id(),
        "independent_from": against,
        "independence_checked": against.is_some(),
        "observation_events": events.into_iter().collect::<Vec<_>>(),
        "citations": citations.into_iter().collect::<Vec<_>>(),
        "shared_errors": shared_errors.into_iter().collect::<Vec<_>>(),
        "calibrations": calibrations.into_iter().collect::<Vec<_>>(),
        "edges": edges,
        "nodes": transitive_nodes,
    }))
}

fn exact_delta(a: &Exact, b: &Exact) -> Option<String> {
    if a.unit() != b.unit() || a.basis() != b.basis() {
        return None;
    }
    let ra = Ratio::from_decimal(a.amount()).ok()?;
    let rb = Ratio::from_decimal(b.amount()).ok()?;
    let diff = rb.checked_sub(ra).ok()?;
    let scale = a.amount().scale().max(b.amount().scale());
    let dec: Decimal = diff.to_decimal(scale, Rounding::HalfEven).ok()?;
    Some(format!("{dec} {}", a.unit()))
}

/// `fwaste claim diff <a> <b> --store <file> [--assume-independent]` (§8.6):
/// compares two claims across subject, measurand, basis, evidence class, knowledge status, independence, and
/// exact value delta (only when both are point values on the same unit and basis).
pub fn diff(
    store_path: &Path,
    id_a: &str,
    id_b: &str,
    assume_indep: bool,
) -> Result<Value, ClaimCmdError> {
    diff_in(&load_store(store_path)?, id_a, id_b, assume_indep)
}

fn diff_in(
    store: &RawStore,
    id_a: &str,
    id_b: &str,
    assume_indep: bool,
) -> Result<Value, ClaimCmdError> {
    let a = decode_claim(find_raw_claim(store, id_a)?)?;
    let b = decode_claim(find_raw_claim(store, id_b)?)?;

    let indep_result = assume_independent(&a, &b);
    if assume_indep {
        indep_result.as_ref().map_err(|e| match e {
            CoreError::Refused(r) => ClaimCmdError::Refused(r.clone()),
            other => ClaimCmdError::Usage(other.to_string()),
        })?;
    }

    let mut differences: Vec<String> = Vec::new();
    if a.world() != b.world() {
        differences.push(format!("world: {:?} vs {:?}", a.world(), b.world()));
    }
    if a.subject() != b.subject() {
        differences.push(format!("subject: {} vs {}", a.subject(), b.subject()));
    }
    if a.measurand() != b.measurand() {
        differences.push(format!(
            "measurand: {} vs {}",
            a.measurand().id,
            b.measurand().id
        ));
    }
    if a.basis() != b.basis() {
        differences.push("basis differs".to_string());
    }
    if a.evidence() != b.evidence() {
        differences.push(format!(
            "evidence: {} vs {}",
            a.evidence().name(),
            b.evidence().name()
        ));
    }
    if a.knowledge() != b.knowledge() {
        differences.push("knowledge status differs".to_string());
    }

    let point_delta = match (a.reading().value, b.reading().value) {
        (Representation::Point { value: va }, Representation::Point { value: vb }) => {
            if va != vb {
                differences.push("point value differs".to_string());
            }
            exact_delta(va, vb)
        }
        (va, vb) if va != vb => {
            differences.push("representation differs".to_string());
            None
        }
        _ => None,
    };

    let (independent, shared_lineage_evidence) = match indep_result {
        Ok(()) => (true, Vec::new()),
        Err(CoreError::Refused(r)) => (false, r.evidence),
        Err(_) => (false, Vec::new()),
    };

    Ok(json!({
        "kind": "report",
        "a": a.id(),
        "b": b.id(),
        "equal": a == b,
        "same_basis": a.basis() == b.basis(),
        "independent": independent,
        "shared_lineage_evidence": shared_lineage_evidence,
        "point_delta_b_minus_a": point_delta,
        "differences": differences,
        "claim_a": claim_to_wire_json(&a)?,
        "claim_b": claim_to_wire_json(&b)?,
    }))
}

fn parse_fusion_rule(raw: &str) -> Result<FusionRule, ClaimCmdError> {
    match raw {
        "intersect" => Ok(FusionRule::Intersect),
        "union" => Ok(FusionRule::Union),
        "model_indexed" => Ok(FusionRule::ModelIndexed),
        other => {
            if let Some(rest) = other.strip_prefix("named:")
                && let Some((proc_id, cal_id)) = rest.split_once(':')
                && !proc_id.trim().is_empty()
                && !cal_id.trim().is_empty()
            {
                let procedure = RefId::new(proc_id)?;
                let calibration = RefId::new(cal_id)?;
                return Ok(FusionRule::NamedFusion {
                    procedure,
                    calibration,
                });
            }
            Err(ClaimCmdError::Usage(format!(
                "--rule takes intersect, union, model_indexed, or named:<procedure>:<calibration>, not {raw:?}"
            )))
        }
    }
}

/// `fwaste claim fuse [--rule <r>] --store <file> [--set <id>] [--point]` (§8.6, ADR-CLAIM-05):
/// combines a [`QuantitySet`] under `--rule` (or its declared rule), enforcing `FWASTE-REF-213` on illegal
/// intersections and `FWASTE-REF-230`/`FWASTE-REF-904` when `--point` is requested.
pub fn fuse(
    store_path: &Path,
    rule_override: Option<&str>,
    set_id: Option<&str>,
    ask_point: bool,
) -> Result<Value, ClaimCmdError> {
    fuse_in(load_store(store_path)?, rule_override, set_id, ask_point)
}

fn fuse_in(
    store: RawStore,
    rule_override: Option<&str>,
    set_id: Option<&str>,
    ask_point: bool,
) -> Result<Value, ClaimCmdError> {
    let store_path = &store.path;
    let input = match set_id {
        Some(wanted) => store
            .sets
            .into_iter()
            .find(|s| s.id.as_str() == wanted)
            .ok_or_else(|| {
                ClaimCmdError::MissingInput(format!(
                    "quantity set {wanted:?} was not found in {}",
                    store_path.display()
                ))
            })?,
        None => match store.sets.len() {
            0 => {
                return Err(ClaimCmdError::MissingInput(format!(
                    "claim store {:?} contains no `sets` entries to fuse",
                    store_path.display()
                )));
            }
            1 => store.sets.into_iter().next().expect("one set"),
            n => {
                return Err(ClaimCmdError::Usage(format!(
                    "claim store {:?} holds {n} sets; pass --set <id> to choose one",
                    store_path.display()
                )));
            }
        },
    };
    let fusion = match rule_override {
        Some(r) => parse_fusion_rule(r)?,
        None => input.fusion,
    };
    let set = QuantitySet::new(
        input.id,
        input.subject,
        input.measurand,
        input.common_basis,
        input.members,
        fusion,
        input.coverage,
    )?;

    if ask_point {
        return match set.point() {
            Ok(_) => unreachable!("QuantitySet::point always refuses a set-only quantity"),
            Err(pr) => Err(ClaimCmdError::PointRefused(pr)),
        };
    }

    let combined = set.combine()?;
    let contradiction = matches!(combined, Combined::Empty { .. });
    Ok(json!({
        "kind": "report",
        "set_id": set.id(),
        "contradiction": contradiction,
        "set": serde_json::to_value(&set).map_err(|e| ClaimCmdError::Usage(e.to_string()))?,
        "combined": serde_json::to_value(&combined).map_err(|e| ClaimCmdError::Usage(e.to_string()))?,
    }))
}
