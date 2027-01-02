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
            let query = [
                "wastedb",
                "query",
                "--material",
                cols[1],
                "--property",
                cols[3],
                "--basis",
                basis,
                "--axes",
                cols[5],
            ];
            let lookup = t.call(&root, &[], &query, 0).result.unwrap();
            assert_eq!(lookup["claim"]["claim_id"], id);
            let digest = lookup["claim"]["claim_digest"].as_str().unwrap();
            let support = format!("wastedb:{digest}");
            assert_eq!(lookup["evidence"]["from"], support);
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
                assert_eq!(r["density_claim"]["claim_digest"], digest);
                assert_eq!(r["evidence"]["from"], support);
                assert_eq!(r["evidence"]["rule"], "wastedb.density.prior");
                assert_eq!(
                    r["density_claim"]["uncertainty"]["interval"]["set"],
                    support
                );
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
fn similar_ids_and_revised_limits_keep_distinct_density_evidence() {
    let t = PackRun::new();
    let (root, file, source) = installed(&t);
    let food = changed_row(&source, "bd.food.loose", "claim_id", "prior.L");
    let table = changed_row(&food, "bd.yard.loose", "claim_id", "prior.l");
    fs::write(&file, &table).unwrap();
    let convert = |id: &str| {
        let mut args = REVERSE.to_vec();
        *args.last_mut().unwrap() = id;
        let result = t.call(&root, &[], &args, 0).result.unwrap();
        let prior = &result["density_claim"];
        assert_eq!(prior["claim_id"], id);
        let support = format!("wastedb:{}", prior["claim_digest"].as_str().unwrap());
        assert_eq!(result["evidence"]["from"], support);
        assert_eq!(prior["uncertainty"]["interval"]["set"], support);
        support
    };
    let food = convert("prior.L");
    let yard = convert("prior.l");
    assert_ne!(food, yard);

    // Only the food waste interval changes. Both claims keep their names
    // and point estimates. The new bundle still cites the same yard prior.
    fs::write(
        &file,
        changed_row(&table, "prior.L", "uncertainty_low", "415.2"),
    )
    .unwrap();
    assert_ne!(convert("prior.L"), food);
    assert_eq!(convert("prior.l"), yard);
}

#[test]
fn a_density_and_both_bounds_keep_their_source_precision_in_either_direction() {
    let t = PackRun::new();
    let (root, file, source) = installed(&t);
    let id = "bd.msw.loose";
    let point = changed_row(&source, id, "value", "1.3350e2");
    let lower = changed_row(&point, id, "uncertainty_low", "8E+1");
    let table = changed_row(&lower, id, "uncertainty_high", "178000e-3");
    fs::write(&file, &table).unwrap();
    let query = &[
        "wastedb",
        "query",
        "--material",
        "msw_mixed",
        "--property",
        "bulk_density_loose",
        "--basis",
        "as_received_wet",
        "--axes",
        "volume_state=loose;role=prior",
    ][..];
    let lookup = t.call(&root, &[], query, 0).result.unwrap();
    for (args, amount) in [(DENSITY, "1"), (REVERSE, "133.5")] {
        let result = t.call(&root, &[], args, 0).result.unwrap();
        assert_eq!(result["representation"]["value"]["amount"], amount);
        let prior = &result["density_claim"];
        assert_eq!(prior["bundle_digest"], lookup["bundle_digest"]);
        for (read, used, value, quantum) in [
            (
                &lookup["representation"]["value"],
                &prior["density"],
                "133.50",
                "0.01",
            ),
            (
                &lookup["uncertainty"]["lo"],
                &prior["uncertainty"]["lo"],
                "80",
                "10",
            ),
            (
                &lookup["uncertainty"]["hi"],
                &prior["uncertainty"]["hi"],
                "178.000",
                "0.001",
            ),
        ] {
            for q in [read, used] {
                assert_eq!(q["unit"], "kg/m3");
                assert_eq!(q["amount"], value);
                assert_eq!(q["quantum"], quantum);
            }
            assert_eq!(read["basis"], "as_received_wet");
            assert_eq!(used["basis"], "loose:as_received_wet");
        }
    }
    // The source and the CLI have different grammars. A caller still gives
    // an ordinary decimal quantity, even when the source uses an exponent.
    let mut args = DENSITY.to_vec();
    args[3] = "1.335e2 kg";
    let usage = t.call(&root, &[], &args, 2);
    assert!(usage.result.is_none() && !usage.next_actions.is_empty());

    // The values fit after cancelling zeros, but the original quantum
    // requires 19 decimal places. Never round any of the three to fit.
    for (field, raw) in [
        ("value", "1.335000000000000000000e2"),
        ("uncertainty_low", "8.90000000000000000000e1"),
        ("uncertainty_high", "1780000000000000000000e-19"),
    ] {
        fs::write(&file, changed_row(&source, id, field, raw)).unwrap();
        for args in [query, DENSITY, REVERSE] {
            let env = t.call(&root, &[], args, 3);
            assert!(env.result.is_none());
            assert_eq!(env.refusals[0].code, "FWASTE-REF-204");
            assert!(env.refusals[0].cause.contains(id));
            assert!(!env.next_actions.is_empty());
        }
    }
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

fn assert_source_mismatch(t: &PackRun, root: &Path, args: &[&str]) {
    let env = t.call(root, &[], &[CONTEXT, args].concat(), 8);
    assert!(env.result.is_none());
    assert_eq!(env.refusals.len(), 1, "{args:?}: {env:?}");
    let refusal = &env.refusals[0];
    assert_eq!(refusal.code, "FWASTE-REF-513");
    assert!(refusal.cause.contains("bd.msw.loose"));
    assert_eq!(
        env.next_actions.as_slice(),
        std::slice::from_ref(&refusal.next)
    );
    let argv: Vec<_> = refusal.next.argv.iter().map(String::as_str).collect();
    assert_eq!(argv, [&["fwaste"][..], CONTEXT, REFERENCE].concat());
    let reference = t.call(root, &[], &argv[1..], 0);
    assert_eq!(reference.result.unwrap()["active_root_checked"], false);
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
        assert_source_mismatch(&t, &root, args);
        assert!(!export.exists());
    }
    assert_eq!(fs::read_to_string(&path).unwrap(), changed);
}

#[test]
fn one_sided_density_bounds_check_the_us_source_but_withhold_point_use() {
    let t = PackRun::new();
    let (root, file, table) = installed(&t);
    let sidecar = root.join("sidecar/wastedb-ext.json");
    let original = fs::read_to_string(&sidecar).unwrap();
    let id = "bd.msw.loose";
    let check: &[&str] = &["wastedb", "bundle", "check"];
    let states: &[&str] = &["wastedb", "query", "--list-states"];
    let admitted_without_point = |args: &[&str]| {
        let report = t.call(&root, &[], check, 0).result.unwrap();
        assert_eq!(report["binding_verified"], true);
        let env = t.call(&root, &[], args, 4);
        assert!(env.result.is_none());
        assert_eq!(env.refusals[0].code, "FWASTE-REF-202");
    };
    // These lb/cy pairs straddle 89 and 178 kg/m³ respectively. Keep the
    // bound under test and remove only the opposite end of the interval.
    for (missing, inside, outside, unbounded) in [
        (
            "uncertainty_high",
            "150.014389264475502532",
            "150.014389264475502531",
            "600",
        ),
        (
            "uncertainty_low",
            "300.028778528951005062",
            "300.028778528951005063",
            "100",
        ),
    ] {
        assert_eq!(
            inside.parse::<f64>().unwrap(),
            outside.parse::<f64>().unwrap()
        );
        let changed = changed_row(&table, id, missing, "Unstated");
        fs::write(&file, &changed).unwrap();
        for raw in [inside, unbounded, outside] {
            let attached = original.replacen("225 lb/cy", &format!("{raw} lb/cy"), 1);
            assert_ne!(attached, original);
            fs::write(&sidecar, &attached).unwrap();
            if raw == outside {
                for args in [check, states, DENSITY, REVERSE] {
                    assert_source_mismatch(&t, &root, args);
                }
            } else {
                // Do not infer the missing endpoint from the reference release.
                admitted_without_point(REVERSE);
            }
            assert_eq!(fs::read_to_string(&file).unwrap(), changed);
            assert_eq!(fs::read_to_string(&sidecar).unwrap(), attached);
        }
    }
    fs::write(&sidecar, original).unwrap();
    let partial = changed_row(&table, id, "uncertainty_high", "unstated");
    for low in ["0", "-0.1"] {
        fs::write(&file, changed_row(&partial, id, "uncertainty_low", low)).unwrap();
        let env = t.call(&root, &[], check, 3);
        assert!(env.result.is_none());
        assert_eq!(env.refusals[0].code, "FWASTE-REF-204");
        assert!(env.refusals[0].cause.contains(id));
    }
    let neither = changed_row(&partial, id, "uncertainty_low", "UNSTATED");
    fs::write(&file, neither).unwrap();
    admitted_without_point(DENSITY);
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
fn density_preview_binds_the_checked_bundle_and_rechecks_the_callers_grant() {
    let t = PackRun::new();
    let (root, file, source) = installed(&t);
    let grant = "density reviewer.json";
    t.allow_review(grant, &["units.convert"]);
    let args = [CONTEXT, &["--mandate", grant], DENSITY].concat();
    let preview = [args.as_slice(), &["--plan"]].concat();
    let first = t.call(Path::new(""), &[], &preview, 0);
    let result = first.result.unwrap();
    let pin = result["plan"]["pin"].as_str().unwrap();
    assert_eq!(result["plan"]["ready"], true);
    assert!(result.get("representation").is_none());
    let [action] = first.next_actions.as_slice() else {
        panic!("expected one conversion")
    };
    assert_eq!(action.kind, NextActionKind::Cmd);
    assert_eq!(action.argv[0], "fwaste");
    let follow: Vec<_> = action.argv[1..].iter().map(String::as_str).collect();
    assert!(follow.windows(2).any(|p| p == ["--pin", pin]));
    assert!(!follow.contains(&"--plan"));
    let read = t.call(&root, &[], &follow, 0);
    assert_eq!(read.mandate.as_deref(), Some("grant.w0"));
    assert_eq!(
        (read.world, read.principal, read.as_of),
        (first.world, first.principal, first.as_of)
    );
    let claim = read.result.unwrap();
    assert_eq!(claim["density_claim"]["bundle_digest"], pin);
    assert_eq!(claim["density_claim"]["claim_id"], "bd.msw.loose");
    let again = [follow.as_slice(), &["--plan"]].concat();
    assert_eq!(
        t.call(&root, &[], &again, 0).next_actions,
        first.next_actions
    );

    for key in [
        "FWASTE_WASTEDB_EXPECTED_BUNDLE",
        "FWASTE_WASTEDB_EXPECTED_SIDECAR",
    ] {
        let bad = t.call(&root, &[(key, "wrong")], &follow, 8);
        assert_eq!(bad.refusals[0].code, "FWASTE-REF-513");
        assert!(bad.result.is_none());
    }
    t.allow_review(grant, &["wastedb.query"]);
    for input in [&preview, &follow] {
        let revoked = t.call(&root, &[], input, 7);
        assert_eq!(revoked.refusals[0].code, "FWASTE-REF-301");
        assert!(revoked.result.is_none());
    }
    t.allow_review(grant, &["units.convert"]);
    // Revise an unrelated prior. The same number no longer identifies
    // the same evidence bundle, even if its own row stayed byte-identical.
    fs::write(
        &file,
        changed_row(
            &source,
            "bd.occ.baled",
            "axis",
            "volume_state=baled;grade=OCC-11",
        ),
    )
    .unwrap();
    let current = t.call(&root, &[], &args, 0).result.unwrap();
    assert_eq!(current["representation"], claim["representation"]);
    assert_eq!(
        current["density_claim"]["claim_digest"],
        claim["density_claim"]["claim_digest"]
    );
    assert_ne!(current["density_claim"]["bundle_digest"], pin);
    for input in [&again, &follow] {
        let stale = t.call(&root, &[], input, 8);
        assert_eq!(stale.refusals[0].code, "FWASTE-REF-513");
        assert_eq!(stale.refusals[0].next, stale.next_actions[0]);
        assert_eq!(stale.next_actions[0].kind, NextActionKind::Human);
        assert!(stale.next_actions[0].why.contains("--pin"));
        assert!(stale.result.is_none());
    }
}

#[test]
fn conversion_plans_cannot_ignore_density_or_pin_options_or_skip_a_refusal() {
    let t = PackRun::new();
    let root = repo_root().join("wastedb");
    let missing = t.0.join("missing");
    let pin = format!("sha256:{}", "0".repeat(64));
    let mass = &["units", "convert", "--from", "1 st", "--to", "t"][..];
    for extra in [&[][..], &["--plan"]] {
        for args in [
            [mass, &["--pin", &pin], extra].concat(),
            [mass, &DENSITY[6..], extra].concat(),
            [DENSITY, &["--pin", "bad"], extra].concat(),
        ] {
            assert!(t.call(&missing, &[], &args, 2).result.is_none());
        }
        let absent = t.call(&missing, &[], &[DENSITY, extra].concat(), 8);
        assert_eq!(absent.refusals[0].code, "FWASTE-REF-205");
        assert!(absent.result.is_none());
        for (index, value, code) in [
            (7, "bd.al.solid_ref", "FWASTE-REF-212"),
            (5, "m3 baled", "FWASTE-REF-101"),
            (3, "133.5 kg dry", "FWASTE-REF-103"),
        ] {
            let mut args = [DENSITY, extra].concat();
            args[index] = value;
            let rejected = t.call(&root, &[], &args, 3);
            assert_eq!(rejected.refusals[0].code, code);
            assert!(rejected.result.is_none());
        }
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
