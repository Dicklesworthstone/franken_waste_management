//! Select a single W0 claim by its physical conditions. Discovery exposes
//! the alternatives without selecting a point or assuming a missing axis.

use super::ReadContext;
use crate::grammar::Call;
use crate::run::{envelope, evidence_plan, is_sha256_digest, repeat_action, usage, wastedb_result};
use crate::wastedb_cmd::{load_bundle, source_estimate, source_reference};
use fwaste_core::claim::{
    Estimation, EvidenceClass, IntervalKind, KnowledgeStatus, Representation,
};
use fwaste_core::ids::RuleId;
use fwaste_core::wastedb::{
    PackClaim, QueryPurpose, WasteMaterialBundle, WastedbQuery, WastedbRefusal, WastedbResult,
    codes, parse_w0_axes,
};
use fwaste_wire::claimcheck;
use fwaste_wire::envelope::{Envelope, ExitCode, NextAction};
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

fn physical(c: &PackClaim) -> WastedbResult<Value> {
    c.w0_point_value()?;
    let invalid = |e: fwaste_core::CoreError| WastedbRefusal::new(210, e.to_string());
    let source = source_reference(c).map_err(invalid)?;
    let evidence = EvidenceClass::Transferred {
        from: source.clone(),
        rule: RuleId::new("wastedb.material.prior").map_err(invalid)?,
    };
    let [value, lo, hi] = source_estimate(c, &c.basis)?;
    let point = Representation::Point { value };
    let interval = Representation::Interval {
        interval: IntervalKind::UncertaintyUnderAssumptions { set: source },
        lo,
        hi,
    };
    Ok(json!({
        "kind": "value", "mode": "property", "measurand": c.property,
        "basis": { "material_id": c.material_id, "unit": c.unit, "property_basis": c.basis, "axis": c.axis },
        "representation": point, "uncertainty": interval, "evidence": evidence,
        "knowledge": KnowledgeStatus::observed(Estimation::Estimated),
    }))
}

fn discover(
    call: &Call,
    context: ReadContext<'_>,
    bundle: &WasteMaterialBundle,
    material: Option<&str>,
    property: Option<&str>,
    states: bool,
) -> Envelope {
    let grouped = material.is_none() && property.is_none();
    let mut properties = std::collections::BTreeSet::new();
    let mut claims = Vec::new();
    let mut next = Vec::new();
    for c in bundle.claims.values().filter(|c| {
        material.is_none_or(|m| m == c.material_id)
            && property.is_none_or(|p| p == c.property)
            && (!states || (c.property.starts_with("bulk_density_") && !c.is_solid_false_friend()))
    }) {
        let kinds: Vec<_> = bundle
            .sidecar
            .entries
            .iter()
            .filter(|e| e.claim_id == c.claim_id)
            .map(|e| &e.kind)
            .collect();
        let mut row = describe(c);
        row["sidecar_kinds"] = json!(kinds);
        claims.push(row);

        // Start with the properties actually present in this view. Within
        // a filter, keep every condition set, including equal-valued priors.
        if grouped && !properties.insert(c.property.as_str()) {
            continue;
        }
        let mut read = call.clone();
        read.flags
            .insert("--pin", Some(bundle.bundle_digest.clone()));
        read.flags.insert("--property", Some(c.property.clone()));
        let why = if grouped {
            format!(
                "Inspect the available conditions for {} in this W0 bundle.",
                c.property
            )
        } else {
            read.flags.remove("--list-states");
            read.flags.remove("--validity");
            read.flags.insert("--material", Some(c.material_id.clone()));
            read.flags.insert("--basis", Some(c.basis.clone()));
            read.flags.insert("--axes", Some(c.axis.clone()));
            // A user-supplied pack can have overlapping condition sets.
            // Never promise a point that this exact selection cannot return.
            let unique = matches!(parse(&read), Ok(Request::Select(q))
                if select(&q, bundle).is_ok_and(|v| v["claim"]["claim_id"] == c.claim_id));
            if !unique {
                next.push(NextAction::human(&format!(
                    "Review {} with the pack owner. Its conditions do not select it uniquely for this use.", c.claim_id
                )));
                continue;
            }
            format!(
                "Open {} with its stated basis, conditions and source attachments.",
                c.claim_id
            )
        };
        next.push(repeat_action(
            &read,
            context.globals,
            Some(context.as_of),
            false,
            &why,
        ));
    }
    let report = json!({
        "kind": "report", "mode": if states {"states"} else {"validity"},
        "bundle_digest": bundle.bundle_digest, "claim_count": claims.len(), "claims": claims,
    });
    let mut env = envelope(call.verb.id, context.as_of, ExitCode::Ok, Some(report));
    env.next_actions = next;
    env
}

fn select(query: &WastedbQuery, bundle: &WasteMaterialBundle) -> WastedbResult<Value> {
    if query.requested_basis.is_empty() || query.required_axes.is_empty() {
        return Err(WastedbRefusal::new(
            codes::REF_MISSING_BASIS_OR_AXIS,
            "A property lookup needs both --basis and --axes. Inspect the claim conditions before selecting a point.",
        ));
    }
    let answer = bundle.query(query)?;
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

fn conditions(context: ReadContext<'_>, states: bool, pin: Option<&str>) -> NextAction {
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
    let mut args = vec!["fwaste", "wastedb", "query", flag];
    if let Some(pin) = pin {
        args.extend(["--pin", pin]);
    }
    context.action(&args, why)
}

pub(in crate::run) fn run(call: &Call, context: ReadContext<'_>) -> Envelope {
    let (id, at) = (call.verb.id, context.as_of);
    let pin = call.flag("--pin");
    if pin.is_some_and(|p| !is_sha256_digest(p)) {
        return usage(
            id,
            at,
            "--pin requires the W0 bundle digest, sha256: followed by 64 lowercase hex digits."
                .into(),
            vec![],
        );
    }
    let request = match parse(call) {
        Ok(r) => r,
        Err(why) => return usage(id, at, why.into(), vec![conditions(context, false, pin)]),
    };
    // An unpinned plan describes the grammar even before installation.
    if context.globals.plan && pin.is_none() {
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
    // An argv pin is additional to both operator pins checked by load_bundle.
    if let Some(pin) = pin
        && let Err(e) = bundle.verify_binding(pin, &bundle.sidecar_root_digest)
    {
        let mut out = e.envelope(id, at);
        let next = NextAction::human(
            "Restore the reviewed W0 bundle and sidecar matching --pin. Check the installation pins with the release owner before retrying.",
        );
        out.refusals[0].next = next.clone();
        out.next_actions = vec![next];
        return out;
    }
    let mut out = match request {
        Request::Discover {
            material,
            property,
            states,
        } => discover(call, context, &bundle, material, property, states),
        Request::Select(query) => wastedb_result(id, at, select(&query, &bundle)),
    };
    if context.globals.plan && out.ok {
        return evidence_plan(call, context.globals, at);
    }
    // A rejected selection on an intact bundle needs a different remedy
    // from an unreadable installation or a crossed release pin.
    if let [refusal] = out.refusals.as_mut_slice() {
        let next = match refusal.code.as_str() {
            "FWASTE-REF-200" => {
                // The regulatory purpose is part of the boundary refusal.
                // stamp marks the registered action as M1. Keep the usable
                // M0 inspection separate from that original action.
                out.next_actions
                    .push(conditions(context, false, Some(&bundle.bundle_digest)));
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
            code => conditions(
                context,
                code == "FWASTE-REF-212",
                Some(&bundle.bundle_digest),
            ),
        };
        refusal.next = next.clone();
        out.next_actions = vec![next];
    }
    out
}
