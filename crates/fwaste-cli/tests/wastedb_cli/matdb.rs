//! Exercise the installed material exporter, including the decisions to
//! withhold a claim and to invalidate an earlier export.
use super::{PackRun, REFERENCE, changed_row, repo_root};
use fwaste_core::wastedb::compile_bundle_twice;
use fwaste_wire::envelope::NextActionKind;
use fwaste_wire::{canonical::from_canonical_json, claimcheck};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

fn digest(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

fn write(t: &PackRun, root: &Path, dest: &str) -> Value {
    let cmd = ["wastedb", "pack", "--out", dest];
    let result = t.call(root, &[], &cmd, 0).result.unwrap();
    assert_eq!(result["written_root"], dest);
    assert_eq!(result["upstream_compared"], false);
    assert!(claimcheck::check_result(&result).is_empty());
    result
}

fn check(t: &PackRun, root: &Path, dest: &str, expected: i32) {
    let cmd = ["wastedb", "upstream-diff", "--against", dest];
    let env = t.call(root, &[], &cmd, expected);
    if expected == 0 {
        let result = env.result.unwrap();
        assert_eq!(result["clean"], true);
        assert_eq!(result["checked_root"], dest);
        assert_eq!(result["upstream_compared"], false);
    } else {
        assert_eq!(env.refusals[0].code, "FWASTE-REF-205");
        assert!(env.result.is_none());
        assert!(env.next_actions.contains(&env.refusals[0].next));
    }
}

#[test]
fn a_caller_that_cannot_appear_on_the_receipt_cannot_write_either_export() {
    let t = PackRun::new();
    let root = repo_root().join("wastedb");
    for cmd in [REFERENCE, &["wastedb", "pack"]] {
        for caller in [
            &["--principal", "cafe\u{301}"][..],
            &["--principal=\u{1100}\u{1161}"],
        ] {
            let args = [caller, cmd, &["--out", "fresh"]].concat();
            let env = t.call(&root, &[], &args, 2);
            assert!(env.principal.is_none() && env.mandate.is_none());
            assert!(env.result.is_none());
            assert_eq!(env.next_actions.len(), 1);
            let action = &env.next_actions[0];
            assert_eq!(action.kind, NextActionKind::Human);
            assert!(action.why.contains("--principal") && action.why.contains("NFC"));
            assert!(!t.0.join("fresh").try_exists().unwrap());
        }
    }
    let cmd = ["--principal=café", "wastedb", "pack", "--out", "fresh"];
    let env = t.call(&root, &[], &cmd, 0);
    assert_eq!(env.principal.as_deref(), Some("café"));
    check(&t, &root, "fresh", 0);
}

#[test]
fn a_readable_mandate_path_is_never_rewritten_or_dropped_from_a_retry() {
    let t = PackRun::new();
    let root = repo_root().join("wastedb");
    let at = "2026-01-01T00:00:00Z";
    let path = "grant-\u{1100}\u{1161}.json";
    let caller = &[
        "--world",
        "shadow",
        "--as-of",
        at,
        "--principal",
        "reviewer",
        "--mandate",
        path,
    ][..];
    let read = [caller, &["wastedb", "bundle", "check"]].concat();
    let missing = t.call(&root, &[], &read, 5);
    assert!(missing.mandate.is_none());
    assert!(missing.next_actions[0].why.contains("mandate"));
    t.allow_review(path, &["wastedb.bundle.check", "wastedb.upstream-diff"]);
    let ok = t.call(&root, &[], &read, 0);
    assert_eq!(ok.mandate.as_deref(), Some("grant.w0"));
    let compare = [caller, &["wastedb", "upstream-diff", "--against", "absent"]].concat();
    let bad_root = t.0.join("missing-cafe\u{301}");
    let failed = t.call(&bad_root, &[], &read, 8);
    assert!(failed.refusals[0].cause.contains(r"missing-cafe\u{301}"));
    for env in [failed, t.call(&root, &[], &compare, 8)] {
        assert_eq!(env.as_of, at);
        assert_eq!(env.world, ok.world);
        assert_eq!(env.principal.as_deref(), Some("reviewer"));
        assert_eq!(env.mandate, ok.mandate);
        assert!(env.result.is_none());
        assert_eq!(env.refusals[0].code, "FWASTE-REF-205");
        let next = &env.refusals[0].next;
        assert_eq!(env.next_actions.as_slice(), std::slice::from_ref(next));
        assert_eq!(next.kind, NextActionKind::Human);
        assert!(next.argv.is_empty() && next.why.contains("NFC"));
    }
    // An ordinary caller can still run the reference check for this error.
    let env = t.call(&bad_root, &[], &["wastedb", "bundle", "check"], 8);
    let next = &env.refusals[0].next;
    assert_eq!(next.kind, NextActionKind::Cmd);
    let retry: Vec<_> = next.argv.iter().map(String::as_str).collect();
    assert!(retry.ends_with(REFERENCE));
    t.call(&bad_root, &[], &retry[1..], 0);
}

#[cfg(unix)]
#[test]
fn undecodable_arguments_return_usage_before_any_export() {
    use fwaste_wire::envelope::Envelope;
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    use std::process::Command;

    let t = PackRun::new();
    let public = repo_root().join("wastedb");
    let export = &["wastedb", "pack", "--out", "new"][..];
    let bad = OsStr::from_bytes(b"original-\xff");
    for (prefix, suffix) in [
        (&["--principal"][..], export),
        (&["--mandate"], export),
        (&export[..3], &[]),
        (export, &[]),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_fwaste"))
            .current_dir(&t.0)
            .env("FWASTE_WASTEDB_ROOT", &public)
            .args(prefix)
            .arg(bad)
            .args(suffix)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "{prefix:?}");
        assert!(out.stderr.is_empty());
        let env = Envelope::<Value>::decode(out.stdout.trim_ascii_end()).unwrap();
        assert_eq!(env.exit.code(), 2);
        assert!(!env.ok && env.result.is_none() && env.receipts.is_empty());
        assert!(env.principal.is_none() && env.mandate.is_none());
        assert_eq!(env.next_actions.len(), 1);
        let next = env.next_actions.first().unwrap();
        assert_eq!(next.kind, NextActionKind::Human);
        assert!(next.argv.is_empty() && next.why.contains("UTF-8"));
        assert!(!next.why.contains("original-"));
        assert!(fs::read_dir(&t.0).unwrap().next().is_none());
    }

    // A real replacement character typed by the caller is valid UTF-8.
    let name = "original-\u{fffd}";
    let read = ["--principal", name, "wastedb", "pack", "--out", name];
    let env = t.call(&public, &[], &read, 0);
    assert_eq!(env.principal.as_deref(), Some(name));
    assert!(t.0.join(name).join("wastedb-ext.json").is_file());
}

#[test]
fn output_paths_must_fit_the_wire_before_any_directory_is_created() {
    let t = PackRun::new();
    let root = repo_root().join("wastedb");
    for (dest, composed) in [("cafe\u{301}", "café"), ("\u{1100}\u{1161}", "가")] {
        for cmd in [REFERENCE, &["wastedb", "pack"]] {
            for flags in [&["--plan"][..], &[]] {
                let args = [cmd, flags, &["--out", dest]].concat();
                let env = t.call(&root, &[], &args, 8);
                assert!(env.result.is_none());
                assert_eq!(env.refusals.len(), 1);
                let refusal = &env.refusals[0];
                assert_eq!(refusal.code, "FWASTE-REF-513");
                assert!(refusal.cause.contains("--out") && refusal.cause.contains("NFC"));
                let next = &refusal.next;
                assert_eq!(env.next_actions.as_slice(), std::slice::from_ref(next));
                assert_eq!(next.kind, NextActionKind::Human);
                assert!(next.why.contains("--out") && next.why.contains("--plan"));
                assert!(!t.0.join(dest).try_exists().unwrap());
                assert!(!t.0.join(composed).try_exists().unwrap());
            }
        }
    }
    let dir = "café";
    write(&t, &root, dir);
    check(&t, &root, dir, 0);
    let copy = "référence";
    let args = [REFERENCE, &["--out", copy]].concat();
    let env = t.call(&root, &[], &args, 0);
    assert_eq!(env.result.unwrap()["written_root"], copy);
    t.call(&t.0.join(copy), &[], &["wastedb", "bundle", "check"], 0);
}

#[test]
fn comparison_errors_with_decomposed_paths_still_have_a_recovery_action() {
    let t = PackRun::new();
    let root = repo_root().join("wastedb");
    let valid = "sources";
    write(&t, &root, valid);
    let bad = "packets-\u{1100}\u{1161}";
    let moved = "export-cafe\u{301}";
    let compare = &["wastedb", "upstream-diff", "--against"][..];
    let reject = |args: &[&str], flag: &str| {
        let env = t.call(&root, &[], args, 8);
        assert!(env.result.is_none());
        assert_eq!(env.refusals.len(), 1);
        let refusal = &env.refusals[0];
        assert_eq!(refusal.code, "FWASTE-REF-205");
        assert!(refusal.cause.contains(flag) && refusal.cause.contains("NFC"));
        assert_eq!(
            env.next_actions.as_slice(),
            std::slice::from_ref(&refusal.next)
        );
        assert_eq!(refusal.next.kind, NextActionKind::Cmd);
        assert!(!refusal.next.argv.iter().any(|arg| arg == "--reference"));
    };
    reject(
        &[compare, &[valid, "--source-inputs", bad]].concat(),
        "--source-inputs",
    );
    reject(&[compare, &[bad]].concat(), "--against");
    fs::rename(t.0.join(valid), t.0.join(moved)).unwrap();
    reject(&[compare, &[moved]].concat(), "--against");
    assert!(t.0.join(moved).join("wastedb-ext.json").is_file());
}

#[test]
fn the_public_projection_binds_the_physical_claims_and_keeps_links_out_of_scalars() {
    let t = PackRun::new();
    let root = repo_root().join("wastedb");
    let active = compile_bundle_twice(
        &root.join("packs/waste-v1"),
        &root.join("sidecar/wastedb-ext.json"),
    )
    .unwrap();
    let dest = "source files";
    let path = t.0.join(dest);
    let preview = t
        .call(&root, &[], &["--plan", "wastedb", "pack", "--out", dest], 0)
        .result
        .unwrap();
    assert!(!path.exists());
    assert_eq!(preview["plan"]["source_output"], dest);
    assert!(preview["written_root"].is_null());
    let report = write(&t, &root, dest);
    assert_eq!(preview["extension_digest"], report["extension_digest"]);
    assert_eq!(
        report["extension_digest"],
        write(&t, &root, "second")["extension_digest"]
    );
    check(&t, &root, dest, 0);
    check(&t, &root, "second", 0);
    let raw = fs::read(path.join("wastedb-ext.json")).unwrap();
    assert_eq!(digest(&raw), report["extension_digest"]);
    let ext: Value = from_canonical_json(&raw).unwrap();
    assert_eq!(ext["materials"], report["materials"]);
    assert_eq!(ext["bundle_digest"], active.bundle_digest);
    assert_eq!(ext["sidecar_root_digest"], active.sidecar_root_digest);
    assert_eq!(ext["closure_groups"], json!(active.sidecar.closure_groups));
    assert_eq!(report["numeric_claims"], 37);
    assert_eq!(report["market_links"], 7);
    assert_eq!(report["withheld"].as_object().unwrap().len(), 53);
    let files = report["materials"].as_object().unwrap();
    assert_eq!(files.len(), 11);
    let mut scalar_count = 0;
    for (material, info) in files {
        let dir = path.join(material);
        let manifest = fs::read_to_string(dir.join("manifest.tsv")).unwrap();
        let data = fs::read_to_string(dir.join("properties.tsv")).unwrap();
        assert_eq!(info["manifest_digest"], digest(manifest.as_bytes()));
        assert_eq!(info["properties_digest"], digest(data.as_bytes()));
        assert!(manifest.starts_with("frankensim.matdb-manifest.v3\n"));
        assert!(manifest.contains(&format!(
            "source\t{material}\tproperties.tsv\tmaterial-tsv-v1\n"
        )));
        assert!(manifest.contains(&active.bundle_digest));
        assert!(data.starts_with("frankensim.matdb-source.v1\n"));
        scalar_count += data.lines().filter(|s| s.starts_with("scalar\t")).count();
        assert!(!data.contains("market_index_link"));
        for id in info["claim_ids"].as_array().unwrap() {
            let id = id.as_str().unwrap();
            let row = &active.claims[id];
            assert_eq!(row.material_id, *material);
            assert!(row.source_ref.starts_with("EPA-") && manifest.contains(&row.source_ref));
            let bound = &ext["claims"][&row.claim_digest];
            assert_eq!(bound["claim"], json!(row));
            assert_eq!(
                bound["entries"],
                json!(
                    active
                        .sidecar
                        .entries
                        .iter()
                        .filter(|e| e.claim_id == id)
                        .collect::<Vec<_>>()
                )
            );
            let unit = match row.property.as_str() {
                "bmp_per_dry_mass" => "L/kg",
                "component_mass_fraction_as_generated" | "volatile_solids_per_dry_mass" => "kg/kg",
                p if p.starts_with("bulk_density_") => "kg/m3",
                p => panic!("unexpected material property {p}"),
            };
            for (suffix, value) in [
                ("", &row.value),
                ("_lower", &row.uncertainty_low),
                ("_upper", &row.uncertainty_high),
            ] {
                let s = format!("{id}{suffix}");
                assert!(data.contains(&format!(
                    "scalar\t{s}\t{id}\t{}{suffix}\t{value}\t{unit}\ttabulated\n",
                    row.property
                )));
                assert!(data.contains(&format!("uncertainty\t{s}\tunstated\t-\t-\t-\t-\n")));
                assert!(data.contains(&format!("validity\t{s}\tbasis_{}\t1\t1\t1\n", row.basis)));
                if row.property == "bmp_per_dry_mass" {
                    assert!(data.contains(&format!(
                        "validity\t{s}\tstp_temperature\t273.15\t273.15\tK\n"
                    )));
                    assert!(data.contains(&format!(
                        "validity\t{s}\tstp_pressure\t101325\t101325\tPa\n"
                    )));
                }
            }
        }
    }
    assert_eq!(scalar_count, 111);
    for (id, c) in &active.claims {
        let physical = &ext["claims"][&c.claim_digest];
        let market = &ext["market_links"][&c.claim_digest];
        let held = &report["withheld"][id];
        assert_eq!(
            [physical, market, held]
                .iter()
                .filter(|v| !v.is_null())
                .count(),
            1,
            "{id}"
        );
        if c.property == "market_index_link" {
            let e = active
                .sidecar
                .entries
                .iter()
                .find(|e| e.claim_id == *id)
                .unwrap();
            assert_eq!(market["link"], e.payload);
            assert!(market.get("value").is_none());
        } else if c.licence_tier == "T-SPEC" {
            assert_eq!(held, "specification");
        } else if !c.source_ref.starts_with("EPA-") {
            assert_eq!(held, "source_review");
        }
    }
}

#[test]
fn changed_sources_a_rewritten_companion_and_extra_files_cannot_validate_themselves() {
    let t = PackRun::new();
    let root = repo_root().join("wastedb");
    let dest = "sources";
    write(&t, &root, dest);
    let cmd = ["wastedb", "pack", "--out", dest];
    for args in [cmd.to_vec(), [&cmd[..], &["--plan"]].concat()] {
        let denied = t.call(&root, &[], &args, 8);
        assert_eq!(denied.refusals[0].code, "FWASTE-REF-513");
        let remedy = &denied.refusals[0].next;
        assert_eq!(denied.next_actions.as_slice(), std::slice::from_ref(remedy));
        assert_eq!(remedy.kind, NextActionKind::Human);
        assert!(remedy.why.contains("--out") && remedy.why.contains("--plan"));
        assert!(remedy.argv.is_empty());
        // An invalid release pin blocks the operation before the destination is checked.
        let crossed = t.call(
            &root,
            &[("FWASTE_WASTEDB_EXPECTED_BUNDLE", "wrong")],
            &args,
            8,
        );
        assert_eq!(crossed.refusals[0].code, "FWASTE-REF-513");
        let next = &crossed.refusals[0].next;
        assert_eq!(next.kind, NextActionKind::Cmd);
        let retry: Vec<_> = next.argv.iter().map(String::as_str).collect();
        assert!(retry.ends_with(REFERENCE));
    }
    check(&t, &root, dest, 0);
    let dir = t.0.join(dest);
    let card = dir.join("msw_paper/properties.tsv");
    let original = fs::read_to_string(&card).unwrap();
    let changed = original.replacen("\t180.0\tL/kg", "\t181.0\tL/kg", 1);
    assert_ne!(changed, original);
    fs::write(&card, &changed).unwrap();
    check(&t, &root, dest, 8);
    let index = dir.join("wastedb-ext.json");
    let forged = fs::read_to_string(&index)
        .unwrap()
        .replace(&digest(original.as_bytes()), &digest(changed.as_bytes()));
    assert!(forged.contains(&digest(changed.as_bytes())));
    fs::write(index, forged).unwrap();
    check(&t, &root, dest, 8);
    assert_eq!(fs::read_to_string(card).unwrap(), changed);
    write(&t, &root, "extra");
    fs::write(t.0.join("extra/occ_11/additional.tsv"), "unbound").unwrap();
    check(&t, &root, "extra", 8);
    #[cfg(unix)]
    {
        write(&t, &root, "original");
        std::os::unix::fs::symlink(t.0.join("original"), t.0.join("alias")).unwrap();
        check(&t, &root, "alias", 8);
    }
}

#[test]
fn returned_sources_must_match_every_file_even_when_the_local_copy_is_intact() {
    let t = PackRun::new();
    let root = repo_root().join("wastedb");
    let report = write(&t, &root, "local");
    let inputs = t.0.join("returned");
    fs::create_dir(&inputs).unwrap();
    let cmd = [
        "wastedb",
        "upstream-diff",
        "--against",
        "local",
        "--source-inputs",
        "returned",
    ];
    let missing_sources = t.call(
        &root,
        &[],
        &["wastedb", "upstream-diff", "--source-inputs", "returned"],
        2,
    );
    assert_eq!(missing_sources.next_actions.len(), 1);
    assert_eq!(missing_sources.next_actions[0].kind, NextActionKind::Human);
    assert!(missing_sources.next_actions[0].why.contains("--against"));
    let reject = || {
        let refused = t.call(&root, &[], &cmd, 8);
        assert_eq!(refused.refusals[0].code, "FWASTE-REF-205");
        assert!(refused.result.is_none());
        assert!(refused.refusals[0].next.why.contains("--source-inputs"));
        assert!(
            !refused.refusals[0]
                .next
                .argv
                .iter()
                .any(|arg| arg == "--reference")
        );
    };
    // These constructed inputs demonstrate why this check cannot attest
    // compiler execution. A caller can produce matching packets by hand.
    for material in report["materials"].as_object().unwrap().keys() {
        let dir = t.0.join("local").join(material);
        let packet = json!({
            "format":"frankensim-material-source-inputs-v1",
            "manifest":fs::read_to_string(dir.join("manifest.tsv")).unwrap(),
            "sources":[{"path":"properties.tsv", "text":fs::read_to_string(dir.join("properties.tsv")).unwrap()}],
        });
        if material == "msw_wood" {
            reject();
        }
        fs::write(
            inputs.join(format!("{material}.json")),
            serde_json::to_vec(&packet).unwrap(),
        )
        .unwrap();
    }
    let observed = t.call(&root, &[], &cmd, 0).result.unwrap();
    assert_eq!(observed["matched_source_inputs"], 11);
    assert_eq!(observed["compiler_execution_verified"], false);
    assert_eq!(observed["upstream_compared"], false);
    // The report never echoes a successful packet directory. Read the exact
    // spelling even on filesystems where its NFC form names a different tree.
    let name = "returned-cafe\u{301}";
    let alternate = t.0.join(name);
    fs::create_dir(&alternate).unwrap();
    for file in fs::read_dir(&inputs).unwrap() {
        let file = file.unwrap();
        fs::copy(file.path(), alternate.join(file.file_name())).unwrap();
    }
    let mut from_alternate = cmd;
    from_alternate[5] = name;
    assert_eq!(
        t.call(&root, &[], &from_alternate, 0).result.unwrap(),
        observed
    );
    let paper = inputs.join("msw_paper.json");
    let original = fs::read_to_string(&paper).unwrap();
    for crossed in [
        fs::read_to_string(inputs.join("msw_food.json")).unwrap(),
        original.replace("L/kg", "L/g"),
        original.replace("properties.tsv", "../properties.tsv"),
        original.replace("waste-v1.msw_paper", "waste-v1.msw_food"),
        original.replacen(
            '{',
            r#"{"format":"frankensim-material-source-inputs-v1","#,
            1,
        ),
        original.replacen('{', r#"{"other":false,"#, 1),
        " ".repeat(7 * original.len()),
    ] {
        assert_ne!(crossed, original);
        fs::write(&paper, crossed).unwrap();
        reject();
    }
    fs::write(&paper, original).unwrap();
    fs::write(inputs.join("extra.json"), "{}").unwrap();
    reject();
    check(&t, &root, "local", 0);
}

#[test]
fn a_comparison_does_not_authorize_a_separate_bundle_read() {
    let t = PackRun::new();
    let root = repo_root().join("wastedb");
    let grant = "export review.json";
    let args = [
        "--world",
        "shadow",
        "--principal",
        "reviewer",
        "--mandate",
        grant,
        "wastedb",
        "upstream-diff",
        "--against",
        "missing",
    ];
    t.allow_review(grant, &["wastedb.upstream-diff"]);
    let missing = t.call(&root, &[], &args, 8);
    assert_eq!(missing.refusals[0].code, "FWASTE-REF-205");
    let denied = &missing.refusals[0].next;
    assert_eq!(denied.kind, NextActionKind::Human);
    assert!(denied.argv.is_empty() && denied.why.contains("wastedb.bundle.check"));
    assert_eq!(
        missing.next_actions.as_slice(),
        std::slice::from_ref(denied)
    );
    t.allow_review(grant, &["wastedb.upstream-diff", "wastedb.bundle.check"]);
    let allowed = t.call(&root, &[], &args, 8);
    let next = &allowed.refusals[0].next;
    assert_eq!(next.kind, NextActionKind::Cmd);
    let argv: Vec<_> = next.argv.iter().map(String::as_str).collect();
    assert!(!argv.contains(&"--reference"));
    let checked = t.call(&root, &[], &argv[1..], 0);
    assert_eq!(checked.mandate.as_deref(), Some("grant.w0"));
    assert_eq!(checked.as_of, allowed.as_of);
    t.allow_review(grant, &["wastedb.upstream-diff"]);
    let revoked = t.call(&root, &[], &argv[1..], 7);
    assert_eq!(revoked.refusals[0].code, "FWASTE-REF-301");
    assert!(revoked.result.is_none());
}

#[test]
fn a_source_label_does_not_admit_changed_facts_or_free_text() {
    let t = PackRun::new();
    let root = t.0.join("active");
    t.call(
        &root,
        &[],
        &[REFERENCE, &["--out", root.to_str().unwrap()]].concat(),
        0,
    );
    write(&t, &root, "before");
    let pack = root.join("packs/waste-v1/msw_composition_2018.tsv");
    let source = fs::read_to_string(&pack).unwrap();
    let changed = changed_row(&source, "msw2018.paper.frac", "uncertainty_low", "0.210");
    fs::write(pack, changed).unwrap();
    let ext = root.join("sidecar/wastedb-ext.json");
    let mut body: Value = serde_json::from_slice(&fs::read(&ext).unwrap()).unwrap();
    let entry = body["entries"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|e| e["claim_id"] == "bd.msw.loose")
        .unwrap();
    entry["payload"]["note"] = json!("unreviewed extra note");
    fs::write(ext, serde_json::to_string(&body).unwrap()).unwrap();
    check(&t, &root, "before", 8);
    let report = write(&t, &root, "after");
    // A stale export must send the caller to the active release, even if
    // its digest differs from the one compiled into the executable.
    let before = t.call(
        &root,
        &[],
        &[
            "--world",
            "shadow",
            "--principal",
            "reviewer",
            "--as-of",
            "2026-01-01T00:00:00Z",
            "wastedb",
            "upstream-diff",
            "--against",
            "before",
        ],
        8,
    );
    let next = &before.refusals[0].next;
    assert_eq!(next.kind, NextActionKind::Cmd);
    assert_eq!(before.next_actions.as_slice(), std::slice::from_ref(next));
    let argv: Vec<_> = next.argv.iter().map(String::as_str).collect();
    assert!(!argv.contains(&"--reference"));
    let retry = t.call(&root, &[], &argv[1..], 0);
    assert_eq!(retry.verb, "wastedb.bundle.check");
    assert_eq!(retry.world, before.world);
    assert_eq!(retry.principal, before.principal);
    assert_eq!(retry.as_of, before.as_of);
    assert_eq!(
        retry.result.unwrap()["bundle_digest"],
        report["bundle_digest"]
    );
    let reference = t.call(&root, &[], REFERENCE, 0).result.unwrap();
    assert_ne!(reference["bundle_digest"], report["bundle_digest"]);
    assert_eq!(report["numeric_claims"], 27);
    for id in ["msw2018.paper.frac", "bd.msw.loose"] {
        assert_eq!(report["withheld"][id], "outside_packaged_reference");
    }
    assert_eq!(
        report["withheld"]["msw2018.other.frac"],
        "incomplete_composition"
    );
    let bytes = fs::read_to_string(t.0.join("after/wastedb-ext.json")).unwrap();
    assert!(!bytes.contains("unreviewed extra note") && !bytes.contains("component_mass_fraction"));
    let output: Value = serde_json::from_str(&bytes).unwrap();
    assert_eq!(output["closure_groups"], json!([]));
    check(&t, &root, "after", 0);
}
