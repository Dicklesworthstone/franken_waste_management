//! Select a single W0 claim by its physical conditions. Discovery exposes
//! the alternatives without selecting a point or assuming a missing axis.

use super::ReadContext;
use crate::grammar::Call;
use crate::run::{envelope, usage, wastedb_result};
use crate::wastedb_cmd::load_bundle;
use fwaste_core::claim::{
    Estimation, EvidenceClass, IntervalKind, KnowledgeStatus, Representation,
};
use fwaste_core::ids::{RefId, RuleId};
use fwaste_core::wastedb::{
    PackClaim, QueryPurpose, WasteMaterialBundle, WastedbQuery, WastedbRefusal, WastedbResult,
    codes, parse_w0_axes,
};
use fwaste_wire::claimcheck;
use fwaste_wire::envelope::{Envelope, ExitCode, NextAction};
use fwaste_wire::exact::{Decimal, Exact};
use serde_json::{Value, json};

enum Request<'a> {
    Discover {
        material: Option<&'a str>,
        property: Option<&'a str>,
        states: bool,
    },
    Select(WastedbQuery),
}

fn parse(call: &Call) -> Result<Request<'_>, &'static str> {
    let material = call.flag("--material");
    let property = call.flag("--property");
    let states = call.has("--list-states");
    if call.has("--closure") {
        return Err("--closure checks the whole composition. Run the property lookup separately.");
    }
    if call.flags.values().flatten().any(|v| v.trim().is_empty()) {
        return Err("Supply a nonempty value for each W0 selector.");
    }
    if states || call.has("--validity") {
        if (states && call.has("--validity"))
            || [
                "--basis",
                "--axes",
                "--require-sidecar",
                "--require-validated",
            ]
            .iter()
            .any(|s| call.has(s))
        {
            return Err(
                "Use either --validity or --list-states with only optional --material and --property filters.",
            );
        }
        return Ok(Request::Discover {
            material,
            property,
            states,
        });
    }
    let (Some(material), Some(property)) = (material, property) else {
        return Err(
            "A W0 lookup needs --material, --property, --basis and --axes. Inspect the available conditions with --validity.",
        );
    };
    let axes = call
        .flag("--axes")
        .map(parse_w0_axes)
        .transpose()?
        .unwrap_or_default();
    let kind = call.flag("--require-sidecar");
    if !matches!(
        kind,
        None | Some("categorical" | "market_index_link" | "us_source_literal")
    ) {
        return Err(
            "--require-sidecar accepts categorical, market_index_link or us_source_literal.",
        );
    }
    Ok(Request::Select(WastedbQuery {
        material_id: material.into(),
        property: property.into(),
        requested_basis: call.flag("--basis").unwrap_or_default().into(),
        required_axes: axes,
        purpose: QueryPurpose::PhysicalMeasurement,
        indispensable_sidecar_kind: kind.map(str::to_owned),
        require_validated: call.has("--require-validated"),
        bulk_or_in_place_density_query: property.starts_with("bulk_density")
            || property.starts_with("in_place_density"),
    }))
}

fn describe(c: &PackClaim) -> Value {
    json!({
        "claim_id": c.claim_id, "claim_digest": c.claim_digest, "material_id": c.material_id,
        "family": c.family, "property": c.property, "basis": c.basis, "axis": c.axis,
        "unit": c.unit, "source_ref": c.source_ref, "licence_tier": c.licence_tier,
        "evidence_class": c.evidence_class,
    })
}

// The physical check has already parsed all three literals as exact ratios.
// A reduced ratio loses trailing zeros. Recover the written quantum directly
// from the source, including its exponent, without rounding to a wire scale.
fn quantity(c: &PackClaim, literal: &str) -> WastedbResult<Exact> {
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
    let places = mantissa.split_once('.').map_or(0, |(_, f)| f.len());
    let scale = i32::try_from(places)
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
    let count = mantissa.replace('.', "").parse().map_err(|_| invalid())?;
    Exact::from_quanta(count, quantum, &c.unit, &c.basis).map_err(|_| invalid())
}

fn physical(c: &PackClaim) -> WastedbResult<Value> {
    c.w0_point_value()?;
    let invalid = |e: fwaste_core::CoreError| WastedbRefusal::new(210, e.to_string());
    let source = RefId::new(&format!("wastedb:{}", c.claim_digest)).map_err(invalid)?;
    let evidence = EvidenceClass::Transferred {
        from: source.clone(),
        rule: RuleId::new("wastedb.material.prior").map_err(invalid)?,
    };
    let point = Representation::Point {
        value: quantity(c, &c.value)?,
    };
    let interval = Representation::Interval {
        interval: IntervalKind::UncertaintyUnderAssumptions { set: source },
        lo: quantity(c, &c.uncertainty_low)?,
        hi: quantity(c, &c.uncertainty_high)?,
    };
    Ok(json!({
        "kind": "value", "mode": "property", "measurand": c.property,
        "basis": { "material_id": c.material_id, "unit": c.unit, "property_basis": c.basis, "axis": c.axis },
        "representation": point, "uncertainty": interval, "evidence": evidence,
        "knowledge": KnowledgeStatus::observed(Estimation::Estimated),
    }))
}

fn execute(request: Request<'_>, bundle: &WasteMaterialBundle) -> WastedbResult<Value> {
    let query = match request {
        Request::Discover {
            material,
            property,
            states,
        } => {
            let claims: Vec<_> = bundle
                .claims
                .values()
                .filter(|c| {
                    material.is_none_or(|m| m == c.material_id)
                        && property.is_none_or(|p| p == c.property)
                        && (!states
                            || (c.property.starts_with("bulk_density_")
                                && !c.is_solid_false_friend()))
                })
                .map(|c| {
                    let kinds: Vec<_> = bundle
                        .sidecar
                        .entries
                        .iter()
                        .filter(|e| e.claim_id == c.claim_id)
                        .map(|e| &e.kind)
                        .collect();
                    let mut row = describe(c);
                    row["sidecar_kinds"] = json!(kinds);
                    row
                })
                .collect();
            return Ok(json!({
                "kind": "report", "mode": if states {"states"} else {"validity"},
                "bundle_digest": bundle.bundle_digest, "claim_count": claims.len(), "claims": claims,
            }));
        }
        Request::Select(query) => query,
    };
    if query.requested_basis.is_empty() || query.required_axes.is_empty() {
        return Err(WastedbRefusal::new(
            codes::REF_MISSING_BASIS_OR_AXIS,
            "A property lookup needs both --basis and --axes. Inspect the claim conditions before selecting a point.",
        ));
    }
    let answer = bundle.query(&query)?;
    let c = &answer.claim;
    // The numeric zeroes on an opaque link are format markers, never prices.
    let mut result = if c.property == "market_index_link" {
        json!({"kind": "report", "mode": "link"})
    } else {
        physical(c)?
    };
    result["bundle_digest"] = json!(answer.bundle_digest);
    result["claim"] = describe(c);
    result["sidecar_entries"] = json!(answer.sidecar_entries);
    if let Some(bad) = claimcheck::check_result(&result).first() {
        return Err(WastedbRefusal::new(
            210,
            format!("W0 claim {:?} at {}: {}", c.claim_id, bad.path, bad.rule),
        ));
    }
    Ok(result)
}

fn conditions(context: ReadContext<'_>, states: bool) -> NextAction {
    let (flag, why) = if states {
        (
            "--list-states",
            "Choose a bulk density for the requested material and volume state. Solid density cannot supply it.",
        )
    } else {
        (
            "--validity",
            "Check the material, property, basis, conditions and available sidecar fields in the selected W0 bundle.",
        )
    };
    context.action(&["fwaste", "wastedb", "query", flag], why)
}

pub(in crate::run) fn run(call: &Call, context: ReadContext<'_>) -> Envelope {
    let (id, at) = (call.verb.id, context.as_of);
    let request = match parse(call) {
        Ok(r) => r,
        Err(why) => return usage(id, at, why.into(), vec![conditions(context, false)]),
    };
    if context.globals.plan {
        return envelope(
            id,
            at,
            ExitCode::Ok,
            Some(json!({
                "kind":"report","plan":{"verbs":[id],"effects":[],"admissions":[]}
            })),
        );
    }
    let bundle = match load_bundle() {
        Ok(bundle) => bundle,
        Err(e) => {
            let mut out = e.envelope(id, at);
            super::bind_recovery(&mut out, context, false);
            return out;
        }
    };
    let mut out = wastedb_result(id, at, execute(request, &bundle));
    // A rejected selection on an intact bundle needs a different remedy
    // from an unreadable installation or a crossed release pin.
    if let [refusal] = out.refusals.as_mut_slice() {
        let next = match refusal.code.as_str() {
            "FWASTE-REF-200" => {
                // The regulatory purpose is part of the boundary refusal.
                // stamp marks the registered action as M1. Keep the usable
                // M0 inspection separate from that original action.
                out.next_actions.push(conditions(context, false));
                return out;
            }
            "FWASTE-REF-201" => NextAction::human(
                "Obtain an independent observation. W0 estimates cannot satisfy a Validated evidence requirement.",
            ),
            "FWASTE-REF-202" => NextAction::human(
                "Obtain justified bounds under stated assumptions before using a point estimate.",
            ),
            "FWASTE-REF-210" => NextAction::human(
                "Check the W0 source and attachments for missing evidence, basis or untyped numerical fields.",
            ),
            code => conditions(context, code == "FWASTE-REF-212"),
        };
        refusal.next = next.clone();
        out.next_actions = vec![next];
    }
    out
}
