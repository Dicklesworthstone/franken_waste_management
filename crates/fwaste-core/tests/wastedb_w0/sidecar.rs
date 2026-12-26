//! ADR-MAT-02. Read the shipped cards through both the directory and packaged readers.
use super::{
    QueryPurpose, Value, WastedbQuery, compile_bundle_twice, compile_packaged_twice, fs, json,
    w0_paths,
};
use fwaste_core::wastedb::{WasteMaterialBundle, WastedbResult};

type Reader<'a> = dyn Fn(&Value) -> WastedbResult<WasteMaterialBundle> + 'a;

fn exercise(check: impl FnOnce(&Value, &WasteMaterialBundle, &Reader<'_>)) {
    let (packs, sidecar) = w0_paths();
    let base = compile_bundle_twice(&packs, &sidecar).unwrap();
    let original: Value = serde_json::from_slice(&fs::read(sidecar).unwrap()).unwrap();
    let files: Vec<_> = base
        .pack_files
        .iter()
        .map(|name| fs::read_to_string(packs.join(name)).unwrap())
        .collect();
    let inputs: Vec<_> = base
        .pack_files
        .iter()
        .zip(&files)
        .map(|(n, s)| (n.as_str(), s.as_str()))
        .collect();
    let build = |ext: &Value| compile_packaged_twice(&inputs, &serde_json::to_vec(ext).unwrap());
    assert_eq!(build(&original).unwrap(), base);
    check(&original, &base, &build);
}

fn entry_mut<'a>(ext: &'a mut Value, id: &str) -> &'a mut Value {
    ext["entries"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|e| e["claim_id"] == id)
        .unwrap()
}

#[test]
fn a_query_that_needs_a_field_never_receives_a_partial_card() {
    exercise(|original, base, build| {
        let mut required = 0;
        let mut notes = 0;
        for (slot, entry) in base.sidecar.entries.iter().enumerate() {
            let claim = &base.claims[&entry.claim_id];
            let query = WastedbQuery {
                material_id: claim.material_id.clone(),
                property: claim.property.clone(),
                requested_basis: claim.basis.clone(),
                required_axes: claim.axis_map(),
                purpose: QueryPurpose::PhysicalMeasurement,
                indispensable_sidecar_kind: Some(entry.kind.clone()),
                require_validated: false,
                bulk_or_in_place_density_query: claim.unit == "kg/m3",
            };
            let selected = base.query(&query).unwrap();
            assert_eq!(&selected.claim, claim);
            assert_eq!(
                selected.sidecar_entries.as_slice(),
                std::slice::from_ref(entry)
            );
            let mut absent = original.clone();
            absent["entries"].as_array_mut().unwrap().remove(slot);
            // A market link is indispensable to the pack itself. The other
            // two kinds are indispensable when the consumer requests them.
            let err = if entry.kind == "market_index_link" {
                build(&absent).unwrap_err()
            } else {
                let stripped = build(&absent).unwrap();
                assert_ne!(stripped.bundle_digest, base.bundle_digest);
                stripped.query(&query).unwrap_err()
            };
            assert_eq!(err.code, 513, "{entry:?}");

            for field in entry.payload.as_object().unwrap().keys() {
                let mut changed = original.clone();
                changed["entries"][slot]["payload"]
                    .as_object_mut()
                    .unwrap()
                    .remove(field)
                    .unwrap();
                if field == "note" {
                    // The explanatory note is optional. Its bytes are still part of the binding.
                    let stripped = build(&changed).unwrap();
                    assert_ne!(stripped.bundle_digest, base.bundle_digest);
                    assert_eq!(stripped.query(&query).unwrap().claim, *claim);
                    notes += 1;
                } else {
                    assert_eq!(
                        build(&changed).unwrap_err().code,
                        513,
                        "{} {field}",
                        entry.claim_id
                    );
                    required += 1;
                }
            }
        }
        assert_eq!((base.sidecar.entries.len(), required, notes), (25, 53, 4));
    });
}

#[test]
fn source_density_must_fit_the_stated_si_interval_even_at_sub_float_separation() {
    exercise(|original, base, build| {
        // Convert the two endpoints, 89 and 178 kg/m³, to lb/cy with
        // kg/m³ × 0.9144³ / 0.45359237. Each pair straddles an endpoint.
        for (inside, outside) in [
            ("150.014389264475502532", "150.014389264475502531"),
            ("300.028778528951005062", "300.028778528951005063"),
        ] {
            assert_eq!(
                inside.parse::<f64>().unwrap(),
                outside.parse::<f64>().unwrap()
            );
            let check = |raw: &str| {
                let mut changed = original.clone();
                entry_mut(&mut changed, "bd.msw.loose")["payload"]["literal"] =
                    json!(format!("{raw} lb/cy"));
                build(&changed)
            };
            let accepted = check(inside).unwrap();
            assert_eq!(accepted.pack_root_digest, base.pack_root_digest);
            assert_ne!(accepted.sidecar_root_digest, base.sidecar_root_digest);
            assert_ne!(accepted.bundle_digest, base.bundle_digest);
            assert_eq!(check(outside).unwrap_err().code, 513);
        }
        for (to, from) in [
            ("bd.msw.loose", "bd.msw.truck"),
            ("bd.msw.truck", "bd.msw.baled"),
            ("bd.msw.baled", "bd.msw.loose"),
            ("bd.occ.baled", "bd.msw.truck"),
        ] {
            let mut changed = original.clone();
            let wrong = entry_mut(&mut changed, from)["payload"].clone();
            entry_mut(&mut changed, to)["payload"] = wrong;
            let err = build(&changed).unwrap_err();
            assert_eq!(err.code, 513);
            assert!(err.cause.contains(to));
        }
    });
}

#[test]
fn grade_identity_and_source_units_survive_the_sidecar_binding() {
    exercise(|original, base, build| {
        for (id, key, value) in [
            ("ferrous.hms1.density", "magnetic_class", json!(true)),
            ("ferrous.hms1.density", "grade_spec", json!("ISRI-203")),
            (
                "paper.occ11.prohibitives",
                "grade_spec",
                json!("ReMA PS-2024 #110 OCC"),
            ),
            (
                "paper.sop.prohibitives",
                "grade_spec",
                json!("ReMA PS-2024 ONP"),
            ),
            ("paper.occ11.prohibitives", "sortable_class", json!(" ")),
            (
                "paper.occ11.prohibitives",
                "spot_price",
                json!("173.5 USD/Mg"),
            ),
            ("bd.msw.loose", "spot_price", json!(163)),
            ("bd.msw.loose", "literal", json!("225 USD/Mg")),
            ("bd.msw.loose", "literal", json!("-1 lb/cy")),
            ("bd.msw.loose", "note", json!(false)),
            ("mkt.occ11.ppi", "unit_basis", json!("USD/Mg")),
            ("mkt.occ11.ppi", "unit_basis", json!("index_1982_0")),
            ("mkt.occ11.ppi", "unit_basis", json!("index_1982_100_extra")),
        ] {
            let mut changed = original.clone();
            entry_mut(&mut changed, id)["payload"][key] = value;
            assert_eq!(build(&changed).unwrap_err().code, 513, "{id} {key}");
        }
        for (id, field, target, code) in [
            ("bd.msw.loose", "claim_id", "msw2018.food.bmp", 204),
            (
                "paper.occ11.prohibitives",
                "claim_id",
                "ferrous.bush.cu_max",
                513,
            ),
            ("ferrous.hms1.density", "kind", "spot_price", 513),
        ] {
            let mut changed = original.clone();
            entry_mut(&mut changed, id)[field] = json!(target);
            assert_eq!(build(&changed).unwrap_err().code, code, "{id} {field}");
        }
        let mut changed = original.clone();
        let link = entry_mut(&mut changed, "mkt.occ11.ppi");
        link["payload"]["unit_basis"] = json!("index_2015_100");
        let updated = build(&changed).unwrap();
        assert_eq!(updated.pack_root_digest, base.pack_root_digest);
        assert_ne!(updated.sidecar_root_digest, base.sidecar_root_digest);
        assert_ne!(updated.bundle_digest, base.bundle_digest);
        assert_eq!(
            updated
                .verify_binding(&base.bundle_digest, &base.sidecar_root_digest)
                .unwrap_err()
                .code,
            513
        );
    });
}
