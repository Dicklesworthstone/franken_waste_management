//! Material TSV profile from R1 §2.3. Each claim carries explicit support.
//! W0 gives interval endpoints, often asymmetric. A half-width or a
//! confidence level cannot be inferred from them.

use super::{PackClaim, WastedbResult, invalid};
use fwaste_core::wastedb::{W0_GAS_STP, parse_exact_decimal_ratio};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Pair {
    pub manifest: String,
    pub properties: String,
}

struct Coordinate {
    name: String,
    value: String,
    unit: &'static str,
    kind: &'static str,
}

impl Coordinate {
    fn flag(name: String) -> Self {
        Self {
            name,
            value: "1".into(),
            unit: "1",
            kind: "dimensional",
        }
    }
}

fn support(claim: &PackClaim) -> WastedbResult<Vec<Coordinate>> {
    let mut axes = vec![Coordinate::flag(format!("basis_{}", claim.basis))];
    for (key, value) in claim.axis_map() {
        match (key.as_str(), value.as_str()) {
            ("year", s) if s.len() == 4 && s.bytes().all(|b| b.is_ascii_digit()) => {
                axes.push(Coordinate {
                    name: key,
                    value,
                    unit: "1",
                    kind: "dimensional",
                });
            }
            ("region", "US")
            | ("role", "prior")
            | ("volume_state", "loose" | "cart" | "in_truck_compacted" | "baled") => {
                axes.push(Coordinate::flag(format!(
                    "{key}_{}",
                    value.to_ascii_lowercase()
                )));
            }
            ("mass_basis_known", "true") => axes.push(Coordinate::flag(key)),
            ("stp", W0_GAS_STP) => {
                axes.push(Coordinate {
                    name: "stp_temperature".into(),
                    value: "273.15".into(),
                    unit: "K",
                    kind: "absolute-temperature",
                });
                axes.push(Coordinate {
                    name: "stp_pressure".into(),
                    value: "101325".into(),
                    unit: "Pa",
                    kind: "dimensional",
                });
            }
            _ => {
                return Err(invalid(format!(
                    "unmapped matdb axis {key:?} for {:?}",
                    claim.claim_id
                )));
            }
        }
    }
    Ok(axes)
}

fn identifier(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn unit(claim: &PackClaim) -> WastedbResult<&'static str> {
    match (
        claim.property.as_str(),
        claim.unit.as_str(),
        claim.basis.as_str(),
    ) {
        ("component_mass_fraction_as_generated", "kg/kg", "as_generated_wet")
        | ("volatile_solids_per_dry_mass", "kg/kg", "dry_mass") => Ok("kg/kg"),
        ("bmp_per_dry_mass", "m3_CH4/Mg", "dry_mass")
            if claim.axis_map().get("stp").is_some_and(|s| s == W0_GAS_STP) =>
        {
            // Both numerator and denominator scale by exactly 1000.
            Ok("L/kg")
        }
        (property, "kg/m3", "as_received_wet")
            if claim.axis_map().get("volume_state").is_some_and(|state| {
                property.strip_prefix("bulk_density_") == Some(state.as_str())
            }) =>
        {
            Ok("kg/m3")
        }
        _ => Err(invalid(format!(
            "unmapped matdb quantity for {:?}",
            claim.claim_id
        ))),
    }
}

pub(super) fn render(material: &str, claims: &[&PackClaim], bundle: &str) -> WastedbResult<Pair> {
    // This identifier also names a directory. Exclude dots, separators
    // and case aliases even in a future packaged reference.
    if !identifier(material)
        || !material
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    {
        return Err(invalid("invalid W0 material directory name"));
    }
    let mut citations = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut mapping = BTreeSet::new();
    let mut axes = BTreeMap::new();
    let mut properties = String::from("frankensim.matdb-source.v1\n");
    for c in claims {
        let unit = unit(c)?;
        let coordinates = support(c)?;
        let (id, property) = (&c.claim_id, &c.property);
        if !identifier(&c.source_ref)
            || !identifier(property)
            || coordinates.iter().any(|a| !identifier(&a.name))
        {
            return Err(invalid(format!("invalid W0 matdb identifier on {id:?}")));
        }
        citations.insert(c.source_ref.as_str());
        properties.push_str(&format!(
            "observation\t{id}\t{material}\tCitation only. {}\tEstimated W0 prior {}. No field observation. Use the bound companion for the exact literals.\n",
            c.source_ref, c.claim_digest
        ));
        let value = parse_exact_decimal_ratio(&c.value)?;
        if parse_exact_decimal_ratio(&c.uncertainty_low)? > value
            || parse_exact_decimal_ratio(&c.uncertainty_high)? < value
        {
            return Err(invalid(format!("invalid W0 bounds for {id:?}")));
        }
        for (suffix, number) in [
            ("", &c.value),
            ("_lower", &c.uncertainty_low),
            ("_upper", &c.uncertainty_high),
        ] {
            let scalar = format!("{id}{suffix}");
            let name = format!("{property}{suffix}");
            if !identifier(&scalar) || !identifier(&name) || !ids.insert(scalar.clone()) {
                return Err(invalid(format!(
                    "invalid or duplicate matdb scalar {scalar:?}"
                )));
            }
            mapping.insert(name.clone());
            properties.push_str(&format!(
                "scalar\t{scalar}\t{id}\t{name}\t{number}\t{unit}\ttabulated\n\
                 uncertainty\t{scalar}\tunstated\t-\t-\t-\t-\n"
            ));
            for axis in &coordinates {
                axes.insert(axis.name.clone(), axis.kind);
                properties.push_str(&format!(
                    "validity\t{scalar}\t{}\t{}\t{}\t{}\n",
                    axis.name, axis.value, axis.value, axis.unit
                ));
            }
        }
    }
    let mut manifest = format!(
        "frankensim.matdb-manifest.v3\n\
         pack_id\twaste-v1.{material}\n\
         redistribution\tpermitted\tAttributed W0 numerical estimates only. Retain the source and companion.\n\
         citation\tUS EPA {}. FrankenWaste W0 {bundle}\n\
         license\tT-OPEN\n\
         source\t{material}\tproperties.tsv\tmaterial-tsv-v1\n",
        citations.into_iter().collect::<Vec<_>>().join(", ")
    );
    for property in mapping {
        manifest.push_str(&format!(
            "property\t{property}\t{}\tdimensional\n",
            property.replace('_', "-")
        ));
    }
    for (name, kind) in axes {
        manifest.push_str(&format!(
            "axis\t{name}\t{}\t{kind}\n",
            name.replace('_', "-")
        ));
    }
    Ok(Pair {
        manifest,
        properties,
    })
}
