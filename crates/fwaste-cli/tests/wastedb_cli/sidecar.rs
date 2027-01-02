//! GATE-MAT-01. Drop one field from the installed sidecar and repeat the
//! decision that uses it. A pin mismatch alone would mask a silent default.
use super::{PackRun, REFERENCE, changed_row};
use fwaste_core::wastedb::compile_bundle_twice;
use fwaste_wire::envelope::Envelope;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

const EXT: &str = "sidecar/wastedb-ext.json";
const PLAN: &[&str] = &["wastedb", "pack", "--plan", "--out", "export"];

fn install(t: &PackRun) -> (PathBuf, Value) {
    let root = t.0.join("active");
    t.call(&root, &[], &[REFERENCE, &["--out", "active"]].concat(), 0);
    let original = serde_json::from_slice(&fs::read(root.join(EXT)).unwrap()).unwrap();
    (root, original)
}

fn without(original: &Value, pointer: &str, key: &str) -> Value {
    let mut changed = original.clone();
    changed
        .pointer_mut(pointer)
        .unwrap()
        .as_object_mut()
        .unwrap()
        .remove(key)
        .unwrap();
    changed
}

fn set_sidecar(root: &Path, data: &Value) {
    fs::write(root.join(EXT), serde_json::to_vec(data).unwrap()).unwrap();
}

fn refused(env: Envelope, code: &str, field: &str) {
    assert!(env.result.is_none(), "{field}");
    assert_eq!(env.refusals.len(), 1, "{field}");
    let refusal = env.refusals.first().unwrap();
    assert_eq!(refusal.code, code, "{field}");
    assert!(!refusal.cause.trim().is_empty(), "{field}");
    assert_eq!(
        env.next_actions.as_slice(),
        std::slice::from_ref(&refusal.next)
    );
    assert!(!refusal.next.argv.is_empty(), "{field}");
}

#[test]
fn each_required_attachment_and_field_controls_its_own_query() {
    let t = PackRun::new();
    let (root, original) = install(&t);
    let base = compile_bundle_twice(&root.join("packs/waste-v1"), &root.join(EXT)).unwrap();
    assert_eq!(json!(base.sidecar), original);
    let pins = [
        (
            "FWASTE_WASTEDB_EXPECTED_BUNDLE",
            base.bundle_digest.as_str(),
        ),
        (
            "FWASTE_WASTEDB_EXPECTED_SIDECAR",
            base.sidecar_root_digest.as_str(),
        ),
    ];
    let baseline = t.call(&root, &pins, PLAN, 0).result.unwrap();
    assert_eq!(baseline["numeric_claims"], 37);
    let held = baseline["withheld"].as_object().unwrap();
    let mut required = 0;
    let mut notes = 0;

    for (i, entry) in base.sidecar.entries.iter().enumerate() {
        let id = entry.claim_id.as_str();
        let c = base.claims.get(id).unwrap();
        let query = [
            "wastedb",
            "query",
            "--material",
            &c.material_id,
            "--property",
            &c.property,
            "--basis",
            &c.basis,
            "--axes",
            &c.axis,
            "--require-sidecar",
            &entry.kind,
        ];
        set_sidecar(&root, &original);
        let answer = t.call(&root, &pins, &query, 0).result.unwrap();
        assert_eq!(answer["bundle_digest"], base.bundle_digest);
        assert_eq!(answer["claim"]["claim_id"], id);
        assert_eq!(answer["sidecar_entries"], json!([entry]));

        let reject = |changed: &Value, field: &str| {
            set_sidecar(&root, changed);
            refused(t.call(&root, &[], &query, 8), "FWASTE-REF-513", field);
        };
        let mut missing = original.clone();
        missing["entries"].as_array_mut().unwrap().remove(i);
        reject(&missing, id);
        let path = format!("/entries/{i}");
        for key in original["entries"][i].as_object().unwrap().keys() {
            reject(&without(&original, &path, key), key);
        }
        for key in entry.payload.as_object().unwrap().keys() {
            let changed = without(&original, &format!("{path}/payload"), key);
            if entry.kind != "us_source_literal" || key != "note" {
                reject(&changed, key);
                required += 1;
                continue;
            }
            // The measurement survives. The release pin and the export
            // decision must still notice the loss of the reviewed note.
            notes += 1;
            set_sidecar(&root, &changed);
            let read = t.call(&root, &[], &query, 0).result.unwrap();
            assert_eq!(read["claim"], answer["claim"]);
            assert_eq!(read["representation"], answer["representation"]);
            assert_eq!(read["uncertainty"], answer["uncertainty"]);
            assert_eq!(read["sidecar_entries"], json!([changed["entries"][i]]));
            assert_ne!(read["bundle_digest"], base.bundle_digest);
            let pinned = [query.as_slice(), &["--pin", base.bundle_digest.as_str()]].concat();
            let mismatch = t.call(&root, &[], &pinned, 8);
            assert!(mismatch.result.is_none(), "{id}");
            assert_eq!(mismatch.refusals[0].code, "FWASTE-REF-513");
            let action = &mismatch.refusals[0].next;
            assert_eq!(
                mismatch.next_actions.as_slice(),
                std::slice::from_ref(action)
            );
            assert!(action.argv.is_empty() && action.why.contains("--pin"));
            for pin in &pins {
                refused(
                    t.call(&root, std::slice::from_ref(pin), &query, 8),
                    "FWASTE-REF-513",
                    id,
                );
            }
            let plan = t.call(&root, &[], PLAN, 0).result.unwrap();
            let mut expected = held.clone();
            let old = expected.insert(id.to_owned(), json!("outside_packaged_reference"));
            assert_eq!(old, None, "{id}");
            assert_eq!(plan["withheld"], Value::Object(expected));
            assert_eq!(plan["numeric_claims"], 36);
            assert_eq!(plan["bundle_digest"], read["bundle_digest"]);
            assert_eq!(plan.get("written_root"), Some(&Value::Null));
        }
    }
    assert_eq!((base.sidecar.entries.len(), required, notes), (25, 53, 4));
    assert!(!t.0.join("export").exists());
}

#[test]
fn a_state_estimate_answers_a_direct_lookup_but_cannot_supply_the_us_balance() {
    let t = PackRun::new();
    let (root, _) = install(&t);
    let pack = root.join("packs/waste-v1/msw_composition_2018.tsv");
    let source = fs::read_to_string(&pack).unwrap();
    let id = "msw2018.paper.bmp";
    let axes = "region=US;year=2018;state=CA;stp=273.15K,101.325kPa;mass_basis_known=true";
    let scoped = changed_row(&source, id, "axis", axes);
    let changed = changed_row(&scoped, id, "value", "220");
    fs::write(&pack, &changed).unwrap();
    let query = [
        "wastedb",
        "query",
        "--material",
        "msw_paper",
        "--property",
        "bmp_per_dry_mass",
        "--basis",
        "dry_mass",
        "--axes",
        axes,
    ];
    let direct = t.call(&root, &[], &query, 0).result.unwrap();
    assert_eq!(direct["claim"]["claim_id"], id);
    assert_eq!(direct["claim"]["axis"], axes);
    assert_eq!(direct["representation"]["value"]["amount"], "220");

    let closure = &["wastedb", "query", "--closure"];
    let env = t.call(&root, &[], closure, 3);
    let refusal = &env.refusals[0];
    assert!(refusal.cause.contains(id) && refusal.cause.contains("state=CA"));
    let argv: Vec<_> = refusal.next.argv.iter().map(String::as_str).collect();
    assert!(argv.ends_with(REFERENCE));
    let reference = t.call(&root, &[], &argv[1..], 0).result.unwrap();
    assert_eq!(reference["active_root_checked"], false);
    refused(env, "FWASTE-REF-204", id);
    assert_eq!(fs::read_to_string(&pack).unwrap(), changed);

    // The same 220 L/kg estimate for all US paper can change the total.
    let applicable = changed_row(&changed, id, "axis", &axes.replace("state=CA;", ""));
    fs::write(&pack, applicable).unwrap();
    let report = t.call(&root, &[], closure, 0).result.unwrap();
    let balance = &report["mrf_paper_removal_oracle"]["upstream_dry_balance"];
    // 789450 L + 2079 dry kg of paper * (220 - 180) L/kg.
    assert_eq!(
        balance["methane_potential_l"],
        json!({"num":"872610","den":"1"})
    );
}

#[test]
fn a_sum_of_one_is_not_enough_to_bind_a_composition() {
    let t = PackRun::new();
    let (root, original) = install(&t);
    let pack = root.join("packs/waste-v1/msw_composition_2018.tsv");
    let source = fs::read_to_string(&pack).unwrap();
    let check = &["wastedb", "bundle", "check"][..];
    let view = &["wastedb", "query", "--validity"][..];
    let closure = &["wastedb", "query", "--closure"][..];
    let reject = |code: &str, claim: &str| {
        for args in [check, view, closure, PLAN] {
            let env = t.call(&root, &[], args, 3);
            assert!(env.refusals[0].cause.contains(claim));
            assert!(env.refusals[0].next.argv.iter().any(|s| s == "--reference"));
            refused(env, code, claim);
        }
        assert!(!t.0.join("export").exists());
    };
    // Food, wood and Other have 60%, 20% and 20% moisture. Those are
    // fractions of three different wet masses, not shares of a mixture.
    let mut extra = original.clone();
    extra["closure_groups"].as_array_mut().unwrap().push(json!({
        "group_id": "additional",
        "basis": "wet_mass",
        "member_claim_ids": ["msw2018.food.moist", "msw2018.wood.moist", "msw2018.other.moist"],
        "other_member_claim_id": "msw2018.other.moist",
        "allow_renormalization": false,
    }));
    set_sidecar(&root, &extra);
    reject("FWASTE-REF-105", "msw2018.food.moist");

    let id = "msw2018.other.frac";
    set_sidecar(&root, &original);
    for (field, value) in [
        ("axis", "year=2017;region=US"),
        ("axis", "region=US;year=2018;state=CA"),
        ("family", "bulk_density"),
        ("unit", "kg/m3"),
    ] {
        fs::write(&pack, changed_row(&source, id, field, value)).unwrap();
        reject("FWASTE-REF-204", id);
    }
    // Coordinating all nine rows with the sidecar still cannot turn
    // the wet composition into a dry one.
    let mut dry = original;
    dry["closure_groups"][0]["basis"] = json!("dry_mass");
    set_sidecar(&root, &dry);
    assert_eq!(source.matches("\tas_generated_wet\t").count(), 9);
    fs::write(
        &pack,
        source.replace("\tas_generated_wet\t", "\tdry_mass\t"),
    )
    .unwrap();
    reject("FWASTE-REF-103", "msw2018.paper.frac");
}

#[test]
fn each_closure_field_and_component_controls_the_material_balance() {
    let t = PackRun::new();
    let (root, original) = install(&t);
    let args = &["wastedb", "query", "--closure"];
    let result = t.call(&root, &[], args, 0).result.unwrap();
    assert_eq!(result["closure_groups"][0]["exact_sum"], "1");
    for path in ["", "/closure_groups/0"] {
        for key in original.pointer(path).unwrap().as_object().unwrap().keys() {
            set_sidecar(&root, &without(&original, path, key));
            refused(t.call(&root, &[], args, 8), "FWASTE-REF-513", key);
        }
    }
    let ids = original["closure_groups"][0]["member_claim_ids"]
        .as_array()
        .unwrap();
    assert_eq!(ids.len(), 9);
    for (i, id) in ids.iter().enumerate() {
        let mut changed = original.clone();
        changed["closure_groups"][0]["member_claim_ids"]
            .as_array_mut()
            .unwrap()
            .remove(i);
        set_sidecar(&root, &changed);
        refused(
            t.call(&root, &[], args, 3),
            "FWASTE-REF-105",
            id.as_str().unwrap(),
        );
    }
}
