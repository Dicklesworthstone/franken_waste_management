//! Real-binary CLI integration tests for all 7 M0 `fwaste wastedb …` verbs wired to `fwaste_core::wastedb`
//! (`BD-050`, `BD-055`, `GATE-MAT-03`).

use fwaste_wire::claimcheck;
use fwaste_wire::envelope::Envelope;
use fwaste_wire::schema::{envelope_schema, validate};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn run_fwaste(step: &str, cwd: &Path, args: &[&str]) -> (i32, Envelope, Value) {
    let started = Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_fwaste"))
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("run fwaste");
    let exit = out.status.code().unwrap_or(-1);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        text.lines().count(),
        1,
        "{step}: stdout not 1 line: {text}\nstderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let env = Envelope::<Value>::decode(out.stdout.trim_ascii_end())
        .unwrap_or_else(|e| panic!("{step}: invalid FMT-ENV-1 ({e:?}): {text}"));
    assert_eq!(exit, i32::from(env.exit.code()), "{step}: exit mismatch");
    let value: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        validate(&envelope_schema(), &value),
        Vec::<String>::new(),
        "{step}: envelope schema mismatch: {value}"
    );
    assert_eq!(
        claimcheck::check_envelope(out.stdout.trim_ascii_end()).unwrap(),
        Vec::new(),
        "{step}: GATE-CLAIM-01 bare-number/claim check failed: {value}"
    );
    println!(
        "{}",
        json!({
            "log": "ADR-VER-04",
            "gate": "GATE-MAT-03",
            "bead": "BD-055",
            "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
            "step": step,
            "command": format!("fwaste {}", args.join(" ")),
            "exit_code": exit,
            "envelope_digest": format!("sha256:{:x}", Sha256::digest(&out.stdout)),
            "duration_ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            "refusal_codes": env.refusals.iter().map(|r| r.code.clone()).collect::<Vec<_>>(),
            "next_actions": env.next_actions.iter().map(|n| json!({"kind": n.kind, "argv": n.argv})).collect::<Vec<_>>(),
        })
    );
    (exit, env, value)
}

#[test]
fn all_seven_m0_wastedb_verbs_run_live_against_real_w0_packs() {
    let root = repo_root();

    let (c1, _, v1) = run_fwaste("wastedb-pack", &root, &["wastedb", "pack"]);
    assert_eq!(c1, 0);
    assert_eq!(v1["result"]["pack_files"].as_array().unwrap().len(), 5);
    let digest = v1["result"]["bundle_digest"].as_str().unwrap().to_string();

    let (c2, _, v2) = run_fwaste("wastedb-parity", &root, &["wastedb", "parity"]);
    assert_eq!(c2, 0);
    assert_eq!(v2["result"]["deterministic"], json!(true));
    assert_eq!(v2["result"]["bundle_digest"], json!(digest));

    let (c3, _, v3) = run_fwaste(
        "wastedb-bundle-check",
        &root,
        &["wastedb", "bundle", "check"],
    );
    assert_eq!(c3, 0);
    assert_eq!(v3["result"]["binding_verified"], json!(true));
    assert_eq!(v3["result"]["within_sidecar_cap"], json!(true));

    let (c4, _, v4) = run_fwaste(
        "wastedb-sidecar-share",
        &root,
        &["wastedb", "sidecar-share"],
    );
    assert_eq!(c4, 0);
    assert_eq!(v4["result"]["within_cap"], json!(true));
    assert!(v4["result"]["sidecar_share_bps"].as_u64().unwrap() <= 4000);

    let (c5, _, v5) = run_fwaste("wastedb-links", &root, &["wastedb", "links"]);
    assert_eq!(c5, 0);
    assert_eq!(v5["result"]["prices_in_packs"], json!(0));
    assert!(v5["result"]["link_count"].as_u64().unwrap() >= 3);

    let (c6, _, v6) = run_fwaste("wastedb-query-catalog", &root, &["wastedb", "query"]);
    assert_eq!(c6, 0);
    assert!(v6["result"]["claim_count"].as_u64().unwrap() >= 60);

    let (c7, _, v7) = run_fwaste(
        "wastedb-query-closure",
        &root,
        &["wastedb", "query", "--closure"],
    );
    assert_eq!(c7, 0);
    assert_eq!(v7["result"]["closure_groups"][0]["exact_sum"], json!("1"));
    assert_eq!(
        v7["result"]["mrf_paper_removal_oracle"]["recovered_paper_kg"],
        json!("1386")
    );
    assert_eq!(
        v7["result"]["mrf_paper_removal_oracle"]["residual_total_kg"],
        json!("8614")
    );

    let (c8, _, v8) = run_fwaste(
        "wastedb-upstream-diff",
        &root,
        &["wastedb", "upstream-diff"],
    );
    assert_eq!(c8, 0);
    assert_eq!(v8["result"]["clean"], json!(true));
    assert_eq!(v8["result"]["json_manifests_found"], json!(0));
}

#[test]
fn wastedb_bundle_check_fails_closed_when_sidecar_exceeds_w0_cap_or_pin_mismatches() {
    use std::time::{SystemTime, UNIX_EPOCH};

    let root = repo_root();
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let scratch = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("fwaste-wastedb-cli")
        .join(format!("overcap-{}-{n}", std::process::id()));
    let packs_dir = scratch.join("packs/waste-v1");
    let sidecar_dir = scratch.join("sidecar");
    std::fs::create_dir_all(&packs_dir).unwrap();
    std::fs::create_dir_all(&sidecar_dir).unwrap();

    // Create a 2-claim pack with 1 sidecar entry => 5000 bps (50% > 4000 bps W0 cap).
    let tsv = concat!(
        "claim_id\tmaterial_id\tfamily\tproperty\tbasis\taxis\tvalue\tunit\tuncertainty_low\tuncertainty_high\tevidence_class\tlicence_tier\tsource_ref\n",
        "bd.test.a\tmsw_a\tbulk_density_by_state\tbulk_density_loose\tas_received_wet\tvolume_state=loose\t100.0\tkg/m3\t90.0\t110.0\tEstimated\tT-OPEN\tTEST\n",
        "bd.test.b\tmsw_b\tbulk_density_by_state\tbulk_density_loose\tas_received_wet\tvolume_state=loose\t200.0\tkg/m3\t180.0\t220.0\tEstimated\tT-OPEN\tTEST\n"
    );
    std::fs::write(packs_dir.join("tiny.tsv"), tsv).unwrap();
    let sidecar = json!({
        "schema_version": "wastedb-ext-v1",
        "evaluator_version": "fwaste-wastedb-v1",
        "closure_groups": [],
        "entries": [
            {"claim_id": "bd.test.a", "kind": "categorical", "payload": {"note": "one"}},
        ]
    });
    std::fs::write(
        sidecar_dir.join("wastedb-ext.json"),
        serde_json::to_vec_pretty(&sidecar).unwrap(),
    )
    .unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_fwaste"))
        .args(["wastedb", "bundle", "check"])
        .env("FWASTE_WASTEDB_ROOT", &scratch)
        .current_dir(&root)
        .output()
        .expect("run fwaste wastedb bundle check");
    let _ = std::fs::remove_dir_all(&scratch);

    assert_eq!(out.status.code(), Some(8));
    let env = Envelope::<Value>::decode(out.stdout.trim_ascii_end()).unwrap();
    assert_eq!(env.refusals[0].code, "FWASTE-REF-513");
    assert!(env.refusals[0].cause.contains("5000 bps"));

    // Pin mismatch via FWASTE_WASTEDB_EXPECTED_BUNDLE also fails closed with REF-513 exit 8.
    let out_pin = Command::new(env!("CARGO_BIN_EXE_fwaste"))
        .args(["wastedb", "bundle", "check"])
        .env(
            "FWASTE_WASTEDB_EXPECTED_BUNDLE",
            format!("sha256:{}", "0".repeat(64)),
        )
        .current_dir(&root)
        .output()
        .expect("run fwaste wastedb bundle check with mismatched pin");
    assert_eq!(out_pin.status.code(), Some(8));
    let env_pin = Envelope::<Value>::decode(out_pin.stdout.trim_ascii_end()).unwrap();
    assert_eq!(env_pin.refusals[0].code, "FWASTE-REF-513");
}

#[test]
fn units_convert_wires_wastedb_density_claims_and_enforces_false_friend_and_basis_guards() {
    let root = repo_root();

    // 1. Exact point conversion: 133.5 kg -> m3 loose with bd.msw.loose (133.5 kg/m3) == 1 m3 exactly!
    let (c1, _, v1) = run_fwaste(
        "units-density-mass-to-vol-exact",
        &root,
        &[
            "units",
            "convert",
            "--from",
            "133.5 kg",
            "--to",
            "m3 loose",
            "--density",
            "bd.msw.loose",
        ],
    );
    assert_eq!(c1, 0);
    assert_eq!(v1["result"]["representation"]["kind"], json!("point"));
    assert_eq!(
        v1["result"]["representation"]["value"]["amount"],
        json!("1")
    );
    assert_eq!(v1["result"]["representation"]["value"]["unit"], json!("m3"));
    assert_eq!(v1["result"]["knowledge"]["estimation"], json!("estimated"));
    assert_eq!(
        v1["result"]["density_claim"]["claim_id"],
        json!("bd.msw.loose")
    );
    assert_eq!(
        v1["result"]["density_claim"]["density"]["amount"],
        json!("133.5")
    );
    assert_eq!(
        v1["result"]["density_claim"]["density"]["unit"],
        json!("kg/m3")
    );
    assert_eq!(
        v1["result"]["density_claim"]["uncertainty"]["lo"]["amount"],
        json!("89.0")
    );
    assert_eq!(
        v1["result"]["density_claim"]["uncertainty"]["hi"]["amount"],
        json!("178.0")
    );

    // 2. Exact reverse conversion: 1 m3 loose -> kg with bd.msw.loose == 133.5 kg!
    let (c2, _, v2) = run_fwaste(
        "units-density-vol-to-mass-exact",
        &root,
        &[
            "units",
            "convert",
            "--from",
            "1 m3 loose",
            "--to",
            "kg",
            "--density",
            "bd.msw.loose",
        ],
    );
    assert_eq!(c2, 0);
    assert_eq!(v2["result"]["representation"]["kind"], json!("point"));
    assert_eq!(
        v2["result"]["representation"]["value"]["amount"],
        json!("133.5")
    );
    assert_eq!(v2["result"]["basis"]["mass_basis"], json!("as_received"));

    // 3. Certified enclosure when non-terminating: 10 t -> m3 loose with bd.msw.loose (20000/267 m3).
    let (c3, _, v3) = run_fwaste(
        "units-density-enclosure",
        &root,
        &[
            "units",
            "convert",
            "--from",
            "10 t",
            "--to",
            "m3 loose",
            "--density",
            "bd.msw.loose",
        ],
    );
    assert_eq!(c3, 0);
    assert_eq!(v3["result"]["representation"]["kind"], json!("interval"));
    assert_eq!(
        v3["result"]["representation"]["lo"]["amount"],
        json!("74.906367041198")
    );
    assert_eq!(
        v3["result"]["representation"]["hi"]["amount"],
        json!("74.906367041199")
    );

    // 4. False-friend solid crystal density (`bd.al.solid_ref`, 2700 kg/m3) -> FWASTE-REF-212 (exit 3)!
    let (c4, env4, _) = run_fwaste(
        "units-density-false-friend-ref212",
        &root,
        &[
            "units",
            "convert",
            "--from",
            "10 t",
            "--to",
            "m3 loose",
            "--density",
            "bd.al.solid_ref",
        ],
    );
    assert_eq!(c4, 3);
    assert_eq!(env4.refusals[0].code, "FWASTE-REF-212");

    // 5. Cross-state mismatch (`bd.msw.loose` used for `m3 baled`) -> FWASTE-REF-101 (exit 3)!
    let (c5, env5, _) = run_fwaste(
        "units-density-wrong-state-ref101",
        &root,
        &[
            "units",
            "convert",
            "--from",
            "10 t",
            "--to",
            "m3 baled",
            "--density",
            "bd.msw.loose",
        ],
    );
    assert_eq!(c5, 3);
    assert_eq!(env5.refusals[0].code, "FWASTE-REF-101");

    // 6. Cross-basis mismatch (`10 t dry` with wet `bd.msw.loose`) -> FWASTE-REF-103 (exit 3)!
    let (c6, env6, _) = run_fwaste(
        "units-density-wrong-mass-basis-ref103",
        &root,
        &[
            "units",
            "convert",
            "--from",
            "10 t dry",
            "--to",
            "m3 loose",
            "--density",
            "bd.msw.loose",
        ],
    );
    assert_eq!(c6, 3);
    assert_eq!(env6.refusals[0].code, "FWASTE-REF-103");

    // 7. Compacted-in-truck state alias (`in_truck_compacted` in TSV <-> `compacted_in_truck` in CLI) works!
    let (c7, _, v7) = run_fwaste(
        "units-density-truck-state-alias",
        &root,
        &[
            "units",
            "convert",
            "--from",
            "356 kg",
            "--to",
            "m3 compacted_in_truck",
            "--density",
            "bd.msw.truck",
        ],
    );
    assert_eq!(c7, 0);
    assert_eq!(
        v7["result"]["representation"]["value"]["amount"],
        json!("1")
    );
}
