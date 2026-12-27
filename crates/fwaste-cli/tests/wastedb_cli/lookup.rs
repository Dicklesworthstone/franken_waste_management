//! Use every condition set in the installed release, including two claims
//! with the same material, property, basis, state and numerical value.
use super::{PackRun, REFERENCE, changed_row, repo_root};
use fwaste_core::wastedb::{QueryPurpose, WastedbQuery, compile_bundle_twice};
use fwaste_wire::claimcheck;
use fwaste_wire::envelope::{NextActionKind, World};
use fwaste_wire::exact::Exact;
use serde_json::json;
use std::fs;

const READ: &[&str] = &["wastedb", "query"];
const OCC: &[&str] = &[
    "--material",
    "occ_11",
    "--property",
    "bulk_density_baled",
    "--basis",
    "as_received_wet",
];
const LOOSE: &[&str] = &[
    "--material",
    "msw_mixed",
    "--property",
    "bulk_density_loose",
    "--basis",
    "as_received_wet",
    "--axes",
    "volume_state=loose",
];

#[test]
fn validity_lists_each_condition_without_a_point_and_each_condition_reopens_its_own_row() {
    let t = PackRun::new();
    let root = repo_root().join("wastedb");
    let base = compile_bundle_twice(
        &root.join("packs/waste-v1"),
        &root.join("sidecar/wastedb-ext.json"),
    )
    .unwrap();
    let list = t
        .call(&root, &[], &["wastedb", "query", "--validity"], 0)
        .result
        .unwrap();
    assert_eq!(list["mode"], "validity");
    assert_eq!(list["claim_count"], 97);
    assert_eq!(list["bundle_digest"], base.bundle_digest);
    let cards = list["claims"].as_array().unwrap();
    assert_eq!(cards.len(), base.claims.len());
    let mut links = 0;
    for (row, c) in cards.iter().zip(base.claims.values()) {
        assert_eq!(row["claim_id"], c.claim_id);
        assert_eq!(row["axis"], c.axis);
        assert_eq!(row["source_ref"], c.source_ref);
        assert!(row.get("value").is_none());
        let entries: Vec<_> = base
            .sidecar
            .entries
            .iter()
            .filter(|e| e.claim_id == c.claim_id)
            .collect();
        assert_eq!(
            row["sidecar_kinds"],
            json!(entries.iter().map(|e| &e.kind).collect::<Vec<_>>())
        );
        let mut command = vec![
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
        ];
        if let Some(e) = entries.first() {
            command.extend(["--require-sidecar", e.kind.as_str()]);
        }
        let answer = t.call(&root, &[], &command, 0).result.unwrap();
        assert!(claimcheck::check_result(&answer).is_empty());
        assert_eq!(answer["sidecar_entries"], json!(entries));
        assert_eq!(answer["bundle_digest"], base.bundle_digest);
        let claim = &answer["claim"];
        for (key, v) in row.as_object().unwrap() {
            if key != "sidecar_kinds" {
                assert_eq!(&claim[key], v, "{} {key}", c.claim_id);
            }
        }
        assert_eq!(claim["claim_digest"], c.claim_digest);
        for key in ["value", "uncertainty_low", "uncertainty_high", "price"] {
            assert!(claim.get(key).is_none());
        }
        if c.property == "market_index_link" {
            links += 1;
            assert_eq!(answer["kind"], "report");
            assert_eq!(answer["mode"], "link");
            for key in ["representation", "uncertainty", "price"] {
                assert!(answer.get(key).is_none());
            }
        } else {
            assert_eq!(answer["kind"], "value");
            assert_eq!(answer["mode"], "property");
            assert_eq!(answer["measurand"], c.property);
            assert_eq!(
                answer["basis"],
                json!({
                    "material_id": c.material_id, "unit": c.unit, "property_basis": c.basis, "axis": c.axis
                })
            );
            let id = format!("wastedb:{}", c.claim_digest);
            assert_eq!(
                answer["evidence"],
                json!({
                    "class": "transferred", "from": id, "rule": "wastedb.material.prior"
                })
            );
            assert_eq!(answer["knowledge"]["estimation"], "estimated");
            assert_eq!(answer["representation"]["kind"], "point");
            assert_eq!(answer["uncertainty"]["kind"], "interval");
            assert_eq!(
                answer["uncertainty"]["interval"],
                json!({
                    "kind": "uncertainty_under_assumptions", "set": id
                })
            );
            for (value, source) in [
                (&answer["representation"]["value"], &c.value),
                (&answer["uncertainty"]["lo"], &c.uncertainty_low),
                (&answer["uncertainty"]["hi"], &c.uncertainty_high),
            ] {
                let exact: Exact = serde_json::from_value(value.clone()).unwrap();
                assert_eq!(exact.unit(), c.unit);
                assert_eq!(exact.basis(), c.basis);
                assert_eq!(value["amount"], *source);
                let scale = source.split_once('.').map_or(0, |(_, s)| s.len());
                assert_eq!(usize::from(exact.quantum().scale()), scale);
                assert_eq!(exact.quantum().mantissa(), 1);
            }
        }
    }
    assert_eq!(links, 7);
}

#[test]
fn a_tie_needs_the_role_or_grade_and_the_remedy_preserves_the_original_read() {
    let t = PackRun::new();
    let root = repo_root().join("wastedb");
    let list = t
        .call(&root, &[], &[READ, &["--validity"], &OCC[..4]].concat(), 0)
        .result
        .unwrap();
    assert_eq!(list["claim_count"], 2);
    let context = &[
        "--world",
        "shadow",
        "--principal",
        "reviewer",
        "--as-of",
        "2026-01-01T00:00:00Z",
    ][..];
    for (select, code, flag, count) in [
        (
            [OCC, &["--axes", "volume_state=baled"]].concat(),
            100,
            "--validity",
            97,
        ),
        (OCC.to_vec(), 100, "--validity", 97),
        (
            [&OCC[..4], &["--axes", "volume_state=baled"]].concat(),
            100,
            "--validity",
            97,
        ),
        (
            [LOOSE, &["--require-sidecar", "categorical"]].concat(),
            513,
            "--validity",
            97,
        ),
        (
            vec![
                "--material",
                "msw_paper",
                "--property",
                "bmp_per_volatile_solids",
                "--basis",
                "dry_mass",
                "--axes",
                "mass_basis_known=true",
            ],
            103,
            "--validity",
            97,
        ),
        (
            vec![
                "--material",
                "msw_paper",
                "--property",
                "bmp_per_dry_mass",
                "--basis",
                "dry_mass",
                "--axes",
                "mass_basis_known=true",
            ],
            100,
            "--validity",
            97,
        ),
        (
            vec![
                "--material",
                "msw_paper",
                "--property",
                "bmp_per_dry_mass",
                "--basis",
                "dry_mass",
                "--axes",
                "mass_basis_known=true;stp=298.15K,101.325kPa",
            ],
            204,
            "--validity",
            97,
        ),
        (
            vec![
                "--material",
                "aluminum_solid",
                "--property",
                "bulk_density_loose",
                "--basis",
                "as_received_dry",
                "--axes",
                "volume_state=loose",
            ],
            212,
            "--list-states",
            24,
        ),
        (
            vec![
                "--material",
                "aluminum_solid",
                "--property",
                "in_place_density",
                "--basis",
                "as_received_dry",
                "--axes",
                "volume_state=in_place",
            ],
            212,
            "--list-states",
            24,
        ),
    ] {
        let cmd = [context, READ, &select].concat();
        let env = t.call(&root, &[], &cmd, if code == 513 { 8 } else { 3 });
        assert!(env.result.is_none());
        assert_eq!(env.refusals[0].code, format!("FWASTE-REF-{code}"));
        let next = &env.refusals[0].next;
        assert_eq!(env.next_actions.as_slice(), std::slice::from_ref(next));
        assert_eq!(next.kind, NextActionKind::Cmd);
        let args: Vec<_> = next.argv.iter().map(String::as_str).collect();
        assert!(args.contains(&flag));
        let retry = t.call(&root, &[], &args[1..], 0);
        assert_eq!(retry.as_of, env.as_of);
        assert_eq!(retry.world, World::Shadow);
        assert_eq!(retry.principal.as_deref(), Some("reviewer"));
        let result = retry.result.unwrap();
        assert_eq!(result["claim_count"], count);
        if code == 212 {
            assert!(result["claims"].as_array().unwrap().iter().all(|r| {
                r["property"].as_str().unwrap().starts_with("bulk_density_")
                    && r["material_id"] != "aluminum_solid"
            }));
        }
    }
    for (axes, id) in [
        (
            "grade=OCC-11; volume_state=baled",
            "paper.occ11.bale_density",
        ),
        ("volume_state=baled;role=prior", "bd.occ.baled"),
    ] {
        let row = t
            .call(&root, &[], &[READ, OCC, &["--axes", axes]].concat(), 0)
            .result
            .unwrap();
        assert_eq!(row["representation"]["value"]["amount"], "593.3");
        assert_eq!(row["claim"]["claim_id"], id);
    }
}

#[test]
fn invalid_requests_and_crossed_pins_cannot_fall_back_to_the_catalog() {
    let t = PackRun::new();
    let root = repo_root().join("wastedb");
    for args in [
        vec!["--material", "msw_mixed"],
        vec!["--property", "bulk_density_loose"],
        vec!["--validity", "--list-states"],
        vec!["--closure", "--validity"],
        vec!["--validity", "--require-validated"],
        vec!["--list-states", "--basis", "dry_mass"],
        [LOOSE, &["--closure"]].concat(),
        [LOOSE, &["--require-sidecar", "missing_kind"]].concat(),
        [LOOSE, &["--axes", "other=true"]].concat(),
    ] {
        let env = t.call(&root, &[], &[READ, &args].concat(), 2);
        assert!(env.result.is_none());
    }
    for axes in [
        "",
        "k",
        "k=",
        "=v",
        "k=v;",
        "k=v=x",
        "k=v;;a=b",
        "k=v; k = v",
        "k=v;k=other",
    ] {
        let env = t.call(&root, &[], &[READ, OCC, &["--axes", axes]].concat(), 2);
        assert!(env.result.is_none());
    }
    let missing = t.0.join("missing");
    let p = t
        .call(&missing, &[], &[READ, LOOSE, &["--plan"]].concat(), 0)
        .result
        .unwrap();
    assert_eq!(p["plan"]["effects"], json!([]));
    assert!(!missing.exists());
    let validated = t.call(
        &root,
        &[],
        &[READ, LOOSE, &["--require-validated"]].concat(),
        3,
    );
    assert_eq!(validated.refusals[0].code, "FWASTE-REF-201");
    assert_eq!(validated.next_actions[0].kind, NextActionKind::Human);
    let bad = format!("sha256:{}", "0".repeat(64));
    for args in [LOOSE, &["--list-states"], &["--validity"]] {
        let env = t.call(
            &root,
            &[("FWASTE_WASTEDB_EXPECTED_BUNDLE", &bad)],
            &[READ, args].concat(),
            8,
        );
        assert_eq!(env.refusals[0].code, "FWASTE-REF-513");
        assert!(env.result.is_none());
        assert!(
            env.next_actions[0]
                .argv
                .iter()
                .any(|arg| arg == "--reference")
        );
    }
}

#[test]
fn installed_conditions_must_be_usable_as_advertised() {
    let t = PackRun::new();
    let root = t.0.join("conditions");
    t.call(
        &root,
        &[],
        &[REFERENCE, &["--out", root.to_str().unwrap()]].concat(),
        0,
    );
    let file = root.join("packs/waste-v1/msw_composition_2018.tsv");
    let source = fs::read_to_string(&file).unwrap();
    let id = "msw2018.paper.bmp";
    let select = ["--material", "msw_paper", "--property", "bmp_per_dry_mass"];
    let inspect = [READ, &["--validity"], &select].concat();
    let query = |axis: &str, exit| {
        t.call(
            &root,
            &[],
            &[READ, &select, &["--basis", "dry_mass", "--axes", axis]].concat(),
            exit,
        )
    };
    let gas = "stp=273.15K,101.325kPa";
    let mass = "mass_basis_known=true";
    let valid = format!("{gas};{mass}");
    for axis in [
        format!("{mass};{gas}"),
        format!("{gas} ; mass_basis_known = true"),
    ] {
        fs::write(&file, changed_row(&source, id, "axis", &axis)).unwrap();
        let list = t.call(&root, &[], &inspect, 0).result.unwrap();
        let advertised = list["claims"][0]["axis"].as_str().unwrap();
        assert_eq!(advertised, axis);
        let read = query(advertised, 0).result.unwrap();
        assert_eq!(read["claim"]["claim_id"], id);
        assert_eq!(read["bundle_digest"], list["bundle_digest"]);
    }
    for axis in [
        format!(";{valid}"),
        format!("{valid};"),
        format!("{gas};;{mass}"),
        format!("{gas};  ;{mass}"),
        format!("{valid};source=first=second"),
        format!("{valid}; mass_basis_known = true"),
    ] {
        fs::write(&file, changed_row(&source, id, "axis", &axis)).unwrap();
        // Even selecting just the valid tokens must not rescue a bad input row.
        for env in [t.call(&root, &[], &inspect, 3), query(&valid, 3)] {
            assert!(env.result.is_none());
            let refusal = &env.refusals[0];
            assert_eq!(refusal.code, "FWASTE-REF-100");
            assert!(refusal.cause.contains(id));
            assert!(refusal.next.argv.iter().any(|arg| arg == "--reference"));
            assert!(env.next_actions.contains(&refusal.next));
        }
    }
}

#[test]
fn an_authority_convention_keeps_the_complete_boundary_refusal() {
    let t = PackRun::new();
    let root = t.0.join("installed");
    t.call(
        &root,
        &[],
        &[REFERENCE, &["--out", root.to_str().unwrap()]].concat(),
        0,
    );
    let packs = root.join("packs/waste-v1");
    let file = packs.join("msw_composition_2018.tsv");
    let source = fs::read_to_string(&file).unwrap();
    let changed = changed_row(
        &source,
        "msw2018.paper.moist",
        "family",
        "authority_parameter_set",
    );
    fs::write(&file, &changed).unwrap();
    let bundle = compile_bundle_twice(&packs, &root.join("sidecar/wastedb-ext.json")).unwrap();
    let expected = bundle
        .query(&WastedbQuery {
            material_id: "msw_paper".into(),
            property: "moisture_content_wet_basis".into(),
            requested_basis: "wet_mass".into(),
            required_axes: [("moisture_basis_known".into(), "true".into())].into(),
            purpose: QueryPurpose::PhysicalMeasurement,
            indispensable_sidecar_kind: None,
            require_validated: false,
            bulk_or_in_place_density_query: false,
        })
        .unwrap_err()
        .to_wire();
    assert_eq!(expected.code, "FWASTE-REF-200");
    assert_eq!(
        expected.next.argv,
        ["fwaste", "lfg", "authority", "--purpose"]
    );
    let grant = "query only.json";
    t.allow_review(grant, &["wastedb.query"]);
    let env = t.call(
        &root,
        &[],
        &[
            "--world",
            "shadow",
            "--principal",
            "reviewer",
            "--mandate",
            grant,
            "--as-of",
            "2026-01-01T00:00:00Z",
            "wastedb",
            "query",
            "--material",
            "msw_paper",
            "--property",
            "moisture_content_wet_basis",
            "--basis",
            "wet_mass",
            "--axes",
            "moisture_basis_known=true",
        ],
        3,
    );
    assert!(env.result.is_none());
    assert_eq!(env.refusals.as_slice(), std::slice::from_ref(&expected));
    let [registered, unavailable, inspection] = env.next_actions.as_slice() else {
        panic!("expected the registered purpose, milestone and a separate W0 read");
    };
    assert_eq!(registered, &expected.next);
    assert_eq!(unavailable.kind, NextActionKind::Human);
    assert!(unavailable.why.contains("M1"));
    assert_eq!(inspection.kind, NextActionKind::Cmd);
    let args: Vec<_> = inspection.argv.iter().map(String::as_str).collect();
    assert!(args.contains(&"--validity"));
    let list = t.call(&root, &[], &args[1..], 0);
    assert_eq!(list.mandate.as_deref(), Some("grant.w0"));
    assert_eq!(
        (list.world, list.principal, list.as_of),
        (env.world, env.principal, env.as_of)
    );
    let result = list.result.unwrap();
    assert_eq!(result["bundle_digest"], bundle.bundle_digest);
    let row = result["claims"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["claim_id"] == "msw2018.paper.moist")
        .unwrap();
    assert_eq!(row["family"], "authority_parameter_set");
    assert!(row.get("value").is_none());
    assert_eq!(fs::read_to_string(file).unwrap(), changed);
}

#[test]
fn an_inverted_decimal_interval_cannot_pass_installation_or_discovery() {
    let t = PackRun::new();
    let root = t.0.join("installed");
    t.call(
        &root,
        &[],
        &[REFERENCE, &["--out", root.to_str().unwrap()]].concat(),
        0,
    );
    let file = root.join("packs/waste-v1/msw_composition_2018.tsv");
    let source = fs::read_to_string(&file).unwrap();
    let id = "msw2018.paper.moist";
    let check: &[&str] = &["wastedb", "bundle", "check"];
    let discover: &[&str] = &["wastedb", "query", "--validity"];
    for (field, value) in [
        ("uncertainty_low", "0.100000000000000001"),
        ("uncertainty_high", "9.9999999999999999e-2"),
    ] {
        let changed = changed_row(&source, id, field, value);
        fs::write(&file, &changed).unwrap();
        for args in [check, &["wastedb", "parity"], READ, discover] {
            let env = t.call(&root, &[], args, 3);
            assert!(env.result.is_none());
            let refusal = &env.refusals[0];
            assert_eq!(refusal.code, "FWASTE-REF-204");
            assert!(refusal.cause.contains(id) && refusal.cause.contains(field));
            assert_eq!(
                env.next_actions.as_slice(),
                std::slice::from_ref(&refusal.next)
            );
            let argv: Vec<_> = refusal.next.argv.iter().map(String::as_str).collect();
            assert_eq!(argv[0], "fwaste");
            assert!(argv.ends_with(REFERENCE));
            if args == check {
                let reference = t.call(&root, &[], &argv[1..], 0).result.unwrap();
                assert_eq!(reference["active_root_checked"], false);
            }
        }
        assert_eq!(fs::read_to_string(&file).unwrap(), changed);
    }
    let equal = changed_row(&source, id, "uncertainty_low", "1.00e-1");
    fs::write(&file, equal).unwrap();
    assert_eq!(
        t.call(&root, &[], check, 0).result.unwrap()["binding_verified"],
        true
    );
}

#[test]
fn a_point_lookup_checks_the_whole_exact_bracket_and_its_dimensions() {
    let t = PackRun::new();
    let root = t.0.join("installed");
    t.call(
        &root,
        &[],
        &[REFERENCE, &["--out", root.to_str().unwrap()]].concat(),
        0,
    );
    let file = root.join("packs/waste-v1/msw_composition_2018.tsv");
    let source = fs::read_to_string(&file).unwrap();
    let coarse = changed_row(&source, "msw2018.paper.bmp", "value", "1.8E+2");
    fs::write(&file, &coarse).unwrap();
    let gas = t
        .call(
            &root,
            &[],
            &[
                "wastedb",
                "query",
                "--material",
                "msw_paper",
                "--property",
                "bmp_per_dry_mass",
                "--basis",
                "dry_mass",
                "--axes",
                "stp=273.15K,101.325kPa;mass_basis_known=true",
            ],
            0,
        )
        .result
        .unwrap();
    assert_eq!(
        gas["representation"]["value"],
        json!({
            "amount":"180", "quantum":"10", "unit":"m3_CH4/Mg", "basis":"dry_mass"
        })
    );
    let query = &[
        "wastedb",
        "query",
        "--material",
        "msw_paper",
        "--property",
        "moisture_content_wet_basis",
        "--basis",
        "wet_mass",
        "--axes",
        "moisture_basis_known=true",
    ];
    let changed = changed_row(&source, "msw2018.paper.moist", "value", "1.00e-1");
    fs::write(&file, &changed).unwrap();
    let row = t.call(&root, &[], query, 0).result.unwrap();
    assert_eq!(
        row["representation"]["value"],
        json!({
            "amount":"0.100", "quantum":"0.001", "unit":"kg/kg", "basis":"wet_mass"
        })
    );
    for (key, reason) in [
        ("basis", claimcheck::NO_BASIS),
        ("evidence", claimcheck::NO_EVIDENCE),
        ("knowledge", claimcheck::NO_KNOWLEDGE),
    ] {
        let mut broken = row.clone();
        broken.as_object_mut().unwrap().remove(key);
        assert!(
            claimcheck::check_result(&broken)
                .iter()
                .any(|v| v.rule == reason)
        );
    }
    let mut broken = row;
    broken["uncertainty"]["lo"] = json!("0.060");
    assert!(
        claimcheck::check_result(&broken)
            .iter()
            .any(|v| v.rule == claimcheck::BARE_NUMBER)
    );
    for (field, value, code) in [
        ("value", "0.1000000000000000000", 204),
        ("uncertainty_low", "0e-2147483648", 204),
        ("uncertainty_high", "0.1600000000000000001", 204),
        ("source_ref", "17.1", 210),
        ("uncertainty_low", "0.100000000000000001", 204),
        ("uncertainty_high", "0.099999999999999999", 204),
        ("uncertainty_high", "1.000000000000000001", 204),
        ("uncertainty_low", "-1e-500", 204),
        ("uncertainty_high", "unstated", 202),
        ("unit", "kg/m3", 204),
        ("family", "authority_parameter_set", 200),
    ] {
        let changed = changed_row(&source, "msw2018.paper.moist", field, value);
        fs::write(&file, &changed).unwrap();
        let env = t.call(&root, &[], query, if code == 202 { 4 } else { 3 });
        assert!(env.result.is_none());
        assert_eq!(env.refusals[0].code, format!("FWASTE-REF-{code}"));
        assert_eq!(fs::read_to_string(&file).unwrap(), changed);
    }
}
