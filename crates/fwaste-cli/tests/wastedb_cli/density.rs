//! Exercise both directions through the installed binary and the public W0 release.
use super::{DENSITY, PackRun, REFERENCE, changed_row, repo_root};
use fwaste_wire::envelope::NextActionKind;
use std::fs;
use std::path::{Path, PathBuf};

const CONTEXT: &[&str] = &[
    "--world",
    "shadow",
    "--principal",
    "reviewer",
    "--as-of",
    "2026-01-01T00:00:00Z",
];
const REVERSE: &[&str] = &[
    "units",
    "convert",
    "--from",
    "1 m3 loose",
    "--to",
    "kg",
    "--density",
    "bd.msw.loose",
];

fn installed(t: &PackRun) -> (PathBuf, PathBuf, String) {
    let active = t.0.join("wastedb");
    let extract = [REFERENCE, &["--out", active.to_str().unwrap()]].concat();
    t.call(&active, &[], &extract, 0);
    let file = active.join("packs/waste-v1/bulk_density_by_state.tsv");
    let source = fs::read_to_string(&file).unwrap();
    (active, file, source)
}

#[test]
fn every_shipped_bulk_prior_converts_both_ways_under_its_own_id() {
    let t = PackRun::new();
    let root = repo_root().join("wastedb");
    let mut count = 0;
    for pack in [
        "bulk_density_by_state",
        "ferrous_grades",
        "paper_occ_grades",
    ] {
        let rows = fs::read_to_string(root.join(format!("packs/waste-v1/{pack}.tsv"))).unwrap();
        for row in rows.lines().skip(1) {
            let cols: Vec<_> = row.split('\t').collect();
            let Some(state) = cols[3].strip_prefix("bulk_density_") else {
                continue;
            };
            let state = if state == "in_truck_compacted" {
                "compacted_in_truck"
            } else {
                state
            };
            let (id, basis, value) = (cols[0], cols[4], cols[6]);
            assert!(matches!(basis, "as_received_wet" | "as_received_dry"));
            let convert = |from: &str, to: &str| {
                let args = [
                    "units",
                    "convert",
                    "--from",
                    from,
                    "--to",
                    to,
                    "--density",
                    id,
                ];
                let r = t.call(&root, &[], &args, 0).result.unwrap();
                assert!(fwaste_wire::claimcheck::check_result(&r).is_empty());
                assert_eq!(r["knowledge"]["estimation"], "estimated");
                assert_eq!(r["density_claim"]["claim_id"], id);
                let evidence = &r["density_claim"]["density"];
                assert_eq!(evidence["amount"], value);
                assert_eq!(evidence["basis"], format!("{state}:{basis}"));
                r
            };
            let volume = convert(&format!("{value} kg as_received"), &format!("m3 {state}"));
            assert_eq!(volume["representation"]["value"]["amount"], "1");
            assert_eq!(volume["basis"]["state"], state);
            let mass = convert(&format!("1 m3 {state}"), "kg");
            assert_eq!(mass["basis"]["mass_basis"], "as_received");
            assert_eq!(
                mass["representation"]["value"]["amount"],
                value.strip_suffix(".0").unwrap_or(value)
            );
            count += 1;
        }
    }
    assert_eq!(count, 24);
}

#[test]
fn an_id_cannot_bypass_the_physical_query_or_the_exact_density_interval() {
    let t = PackRun::new();
    let (active, file, source) = installed(&t);
    for (field, value, code) in [
        ("family", "authority_parameter_set", 200),
        ("axis", "volume_state=loose;authority_class=regulatory", 200),
        ("property", "solid_density_intrinsic", 212),
        ("property", "bulk_density_cart", 204),
        ("property", "unrelated_weight", 204),
        ("unit", "kg/m2", 204),
        ("axis", "volume_state=loose;moisture_basis_known=false", 100),
        ("axis", "volume_state=loose;stp=273.15K,101.325kPa", 100),
        ("basis", "unknown", 103),
        ("uncertainty_low", "unstated", 202),
        ("uncertainty_high", "unstated", 202),
        ("uncertainty_low", "0.0", 204),
        ("uncertainty_low", "-1.0", 204),
        ("uncertainty_low", "133.500000000000001", 204),
        ("uncertainty_high", "133.499999999999999", 204),
        ("uncertainty_low", "89.0000000000000000001", 204),
    ] {
        let changed = changed_row(&source, "bd.msw.loose", field, value);
        fs::write(&file, &changed).unwrap();
        for args in [DENSITY, REVERSE] {
            let exit = if code == 202 { 4 } else { 3 };
            let env = t.call(&active, &[], &[CONTEXT, args].concat(), exit);
            assert!(env.result.is_none());
            assert_eq!(env.refusals.len(), 1);
            assert_eq!(
                env.refusals[0].code,
                format!("FWASTE-REF-{code}"),
                "{field}={value}"
            );
            let next = &env.refusals[0].next;
            assert_eq!(env.next_actions.as_slice(), std::slice::from_ref(next));
            let argv: Vec<_> = next.argv.iter().map(String::as_str).collect();
            assert_eq!(argv, [&["fwaste"][..], CONTEXT, REFERENCE].concat());
            let step = t.call(&active, &[], &argv[1..], 0);
            assert_eq!(step.result.unwrap()["active_root_checked"], false);
        }
        assert_eq!(fs::read_to_string(&file).unwrap(), changed);
    }
    let low = changed_row(&source, "bd.msw.loose", "uncertainty_low", "133.5");
    fs::write(
        &file,
        changed_row(&low, "bd.msw.loose", "uncertainty_high", "133.5"),
    )
    .unwrap();
    for args in [DENSITY, REVERSE] {
        let env = t.call(&active, &[], args, 3);
        assert_eq!(env.refusals[0].code, "FWASTE-REF-204");
        assert!(env.result.is_none());
    }
}

#[test]
fn a_truck_literal_on_a_loose_density_refuses_every_consumer_before_export() {
    let t = PackRun::new();
    let (root, _, _) = installed(&t);
    let path = root.join("sidecar/wastedb-ext.json");
    let source = fs::read_to_string(&path).unwrap();
    let changed = source.replacen("225 lb/cy", "600 lb/cy", 1);
    assert_ne!(changed, source);
    fs::write(&path, &changed).unwrap();
    let export = t.0.join("unwritten");
    for args in [
        DENSITY,
        REVERSE,
        &["wastedb", "bundle", "check"],
        &["wastedb", "pack", "--out", export.to_str().unwrap()],
        &[
            "wastedb",
            "query",
            "--material",
            "msw_mixed",
            "--property",
            "bulk_density_loose",
            "--basis",
            "as_received_wet",
            "--axes",
            "volume_state=loose",
            "--require-sidecar",
            "us_source_literal",
        ],
    ] {
        let env = t.call(&root, &[], &[CONTEXT, args].concat(), 8);
        assert!(env.result.is_none());
        let [refusal] = env.refusals.as_slice() else {
            panic!("expected one refusal")
        };
        assert_eq!(refusal.code, "FWASTE-REF-513");
        assert_eq!(
            env.next_actions.as_slice(),
            std::slice::from_ref(&refusal.next)
        );
        let argv: Vec<_> = refusal.next.argv.iter().map(String::as_str).collect();
        assert_eq!(argv, [&["fwaste"][..], CONTEXT, REFERENCE].concat());
        let reference = t.call(&root, &[], &argv[1..], 0);
        assert_eq!(reference.result.unwrap()["active_root_checked"], false);
        assert!(!export.exists());
    }
    assert_eq!(fs::read_to_string(&path).unwrap(), changed);
}

#[test]
fn discovered_pins_and_explicit_mass_bases_stay_distinct_from_usage_errors() {
    let t = PackRun::new();
    let (active, file, source) = installed(&t);
    for key in [
        "FWASTE_WASTEDB_EXPECTED_BUNDLE",
        "FWASTE_WASTEDB_EXPECTED_SIDECAR",
    ] {
        // An empty override selects the installation discovered in the working directory.
        let env = t.call(Path::new(""), &[(key, "wrong")], DENSITY, 8);
        assert_eq!(env.refusals[0].code, "FWASTE-REF-513");
        assert!(env.result.is_none());
    }
    for basis in ["dry", "dry_mass"] {
        fs::write(&file, changed_row(&source, "bd.msw.loose", "basis", basis)).unwrap();
        let mass = t.call(&active, &[], REVERSE, 0).result.unwrap();
        assert_eq!(mass["basis"]["mass_basis"], "dry");
        let mut args = REVERSE.to_vec();
        args[5] = "kg as_received";
        let env = t.call(&active, &[], &[CONTEXT, &args].concat(), 3);
        assert_eq!(env.refusals[0].code, "FWASTE-REF-103");
        assert!(!env.refusals[0].next.argv.iter().any(|s| s == "--reference"));
    }
}

#[test]
fn a_density_recovery_read_needs_its_own_grant_at_use_time() {
    let t = PackRun::new();
    let (active, file, source) = installed(&t);
    fs::write(
        &file,
        changed_row(&source, "bd.msw.loose", "family", "authority_parameter_set"),
    )
    .unwrap();
    let grant = "review grant.json";
    let allow = |verbs: &[&str]| t.allow_review(grant, verbs);
    let args = [CONTEXT, &["--mandate", grant], DENSITY].concat();
    allow(&["units.convert"]);
    let denied = t.call(&active, &[], &args, 3);
    assert_eq!(denied.refusals[0].code, "FWASTE-REF-200");
    assert_eq!(denied.next_actions[0].kind, NextActionKind::Human);
    assert!(denied.next_actions[0].argv.is_empty());
    allow(&["units.convert", "wastedb.bundle.check"]);
    let env = t.call(&active, &[], &args, 3);
    let argv: Vec<_> = env.refusals[0]
        .next
        .argv
        .iter()
        .map(String::as_str)
        .collect();
    assert_eq!(argv.first(), Some(&"fwaste"));
    let check = t.call(&active, &[], &argv[1..], 0);
    assert_eq!(check.verb, "wastedb.bundle.check");
    assert_eq!(check.mandate.as_deref(), Some("grant.w0"));
    assert_eq!(
        (check.world, check.principal, check.as_of),
        (env.world, env.principal, env.as_of)
    );
    allow(&["units.convert"]);
    let revoked = t.call(&active, &[], &argv[1..], 7);
    assert_eq!(revoked.refusals[0].code, "FWASTE-REF-301");
    assert!(revoked.result.is_none());
}
