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

#[path = "wastedb_cli/density.rs"]
mod density;
#[path = "wastedb_cli/lookup.rs"]
mod lookup;
#[path = "wastedb_cli/matdb.rs"]
mod matdb;
#[path = "wastedb_cli/sidecar.rs"]
mod sidecar;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct PackRun(PathBuf);

impl PackRun {
    fn new() -> Self {
        std::fs::create_dir_all(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("W0 test {}", fwaste_ledger::OccurrenceId::mint()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn allow_review(&self, grant: &str, verbs: &[&str]) {
        use fwaste_core::authz::{DeskKind, Mandate};
        use fwaste_wire::envelope::World;
        let mandate = Mandate {
            id: "grant.w0".into(),
            desk: DeskKind::Disposal,
            world: World::Shadow,
            principal: "reviewer".into(),
            allowed_verbs: verbs.iter().map(|v| (*v).to_owned()).collect(),
            exposure_limits: vec![],
            expires_at_secs: fwaste_wire::canonical::MAX_SAFE_INT,
            granted_by: "test-issuer".into(),
            policy_id: "fixture.policy".into(),
            policy_quarantined: false,
        };
        std::fs::write(self.0.join(grant), serde_json::to_vec(&mandate).unwrap()).unwrap();
    }

    fn call(&self, root: &Path, pins: &[(&str, &str)], args: &[&str], want: i32) -> Envelope {
        Self::invoke(&self.0, Some(root), pins, args, want)
    }

    fn invoke(
        cwd: &Path,
        root: Option<&Path>,
        pins: &[(&str, &str)],
        args: &[&str],
        want: i32,
    ) -> Envelope {
        let mut cli = Command::new(env!("CARGO_BIN_EXE_fwaste"));
        cli.env_remove("FWASTE_WASTEDB_ROOT");
        if let Some(dir) = root {
            cli.env("FWASTE_WASTEDB_ROOT", dir);
        }
        let out = cli
            .args(args)
            .current_dir(cwd)
            .env_remove("FWASTE_WASTEDB_EXPECTED_BUNDLE")
            .env_remove("FWASTE_WASTEDB_EXPECTED_SIDECAR")
            .env_remove("FWASTE_TRIAGE_LEDGER")
            .env_remove("FWASTE_MIRROR_ROOT")
            .env_remove("FWASTE_SEALER_URL")
            .envs(pins.iter().copied())
            .output()
            .unwrap();
        let env = Envelope::<Value>::decode(out.stdout.trim_ascii_end())
            .unwrap_or_else(|e| panic!("{args:?}: {e:?} {}", String::from_utf8_lossy(&out.stdout)));
        assert_eq!(out.status.code(), Some(want), "{args:?}: {env:?}");
        assert_eq!(i32::from(env.exit.code()), want);
        assert_eq!(env.ok, want == 0);
        env
    }
}

impl Drop for PackRun {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn changed_row(source: &str, id: &str, field: &str, value: &str) -> String {
    let column = source
        .lines()
        .next()
        .unwrap()
        .split('\t')
        .position(|s| s == field)
        .unwrap();
    let old = source
        .lines()
        .find(|s| s.split_once('\t').is_some_and(|(key, _)| key == id))
        .unwrap();
    let mut cells: Vec<_> = old.split('\t').collect();
    assert_ne!(cells[column], value);
    cells[column] = value;
    source.replacen(old, &cells.join("\t"), 1)
}

#[test]
fn the_installed_reader_matches_the_proposal_made_before_its_first_query() {
    use fwaste_verify::e2e::{ExpectedStep, check_registered, expectations};

    let scratch = PackRun::new();
    let dir = scratch.0.canonicalize().unwrap();
    let capture = dir.join("private");
    std::fs::create_dir(&capture).unwrap();
    let binary = std::fs::canonicalize(env!("CARGO_BIN_EXE_fwaste")).unwrap();
    let pin = format!("{:x}", Sha256::digest(std::fs::read(&binary).unwrap()));
    let script = "tests/e2e/bd-050/installed.py";
    let run = "installed-w0-steps";
    let invoke = |path: &Path, options: &[&str]| {
        Command::new("timeout")
            .current_dir(repo_root())
            .env("FWASTE_E2E_CAPTURE", &capture)
            .env("FWASTE_E2E_RUN_ID", run)
            .args(["-k", "10", "300", "python3", "-I", "-B", script, "--binary"])
            .arg(path)
            .args(options)
            .output()
            .unwrap()
    };
    let proposed = invoke(&binary, &["--registration"]);
    assert!(
        proposed.status.success(),
        "{}",
        String::from_utf8_lossy(&proposed.stderr)
    );
    let proposal: Value = serde_json::from_slice(&proposed.stdout).unwrap();
    assert_eq!(proposal["id"], "e2e:bd-050-installed");
    assert_eq!(proposal["gate"], "GATE-MAT-01");
    assert_eq!(
        proposal["argv"],
        json!([
            "python3",
            "-I",
            "-B",
            script,
            "--binary",
            binary,
            "--binary-sha256",
            pin
        ])
    );
    let plan = expectations(&proposal["steps"]).unwrap();
    ExpectedStep::check_task("e2e:bd-050-installed", &plan).unwrap();
    assert_eq!(plan.len(), 114);
    // The same program at a different location produces a different command for every step.
    let other = dir.join("same binary at another location");
    std::fs::copy(&binary, &other).unwrap();
    let alternate = invoke(&other, &["--registration"]);
    assert!(alternate.status.success());
    let second: Value = serde_json::from_slice(&alternate.stdout).unwrap();
    assert_eq!(second["argv"][7], pin);
    let other_plan = expectations(&second["steps"]).unwrap();
    assert_eq!(other_plan.len(), plan.len());
    assert!(std::fs::read_dir(&capture).unwrap().next().is_none());
    let rejected = invoke(&binary, &["--binary-sha256", &"0".repeat(64)]);
    assert_eq!(rejected.status.code(), Some(8));
    assert!(rejected.stdout.is_empty());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("expected SHA-256"));
    assert!(std::fs::read_dir(&capture).unwrap().next().is_none());

    let actual = invoke(&binary, &["--binary-sha256", &pin]);
    assert!(
        actual.status.success(),
        "{}",
        String::from_utf8_lossy(&actual.stderr)
    );
    assert!(actual.stderr.is_empty());
    let log = String::from_utf8(actual.stdout).unwrap();
    let read = |name: &str| {
        let key = format!("{:x}", Sha256::digest(name.as_bytes()));
        std::fs::read(capture.join(key)).map_err(|err| err.to_string())
    };
    assert_eq!(
        check_registered(&log, run, "GATE-MAT-01", &plan, read),
        Ok(114)
    );
    // Keep the log and all 114 corresponding capture headers consistent with each other.
    assert!(check_registered(&log, run, "GATE-MAT-01", &other_plan, read).is_err());
    let registration = dir.join("proposal.json");
    let different = dir.join("alternate.json");
    let steps = dir.join("steps.jsonl");
    std::fs::write(&registration, &proposed.stdout).unwrap();
    std::fs::write(&different, &alternate.stdout).unwrap();
    std::fs::write(&steps, log).unwrap();
    let replay = |spec: &Path, reviewed: &Path| {
        Command::new("timeout")
            .current_dir(repo_root())
            .env_remove("FWASTE_E2E_CAPTURE")
            .args([
                "-k",
                "10",
                "120",
                "python3",
                "-I",
                "-B",
                "tests/e2e/bd-050/test_installed.py",
            ])
            .arg(&capture)
            .args([run, "--registration"])
            .arg(spec)
            .arg("--binary")
            .arg(reviewed)
            .stdin(std::fs::File::open(&steps).unwrap())
            .output()
            .unwrap()
    };
    let offline = replay(&registration, &other);
    assert!(
        offline.status.success(),
        "{}",
        String::from_utf8_lossy(&offline.stderr)
    );
    assert!(String::from_utf8_lossy(&offline.stdout).contains("matched the proposed commands"));
    let wrong_path = replay(&different, &binary);
    assert_eq!(wrong_path.status.code(), Some(8));
    assert!(String::from_utf8_lossy(&wrong_path.stderr).contains("incorrect command"));
    let wrong_bytes = replay(&registration, &steps);
    assert_eq!(wrong_bytes.status.code(), Some(8));
    assert!(String::from_utf8_lossy(&wrong_bytes.stderr).contains("registration differs"));
}

#[test]
fn follow_emitted_remedies_in_an_empty_directory() {
    let scratch = PackRun::new();
    let run = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local-bd014".into());
    let out = Command::new("timeout")
        .current_dir(repo_root())
        .env("FWASTE_E2E_RUN_ID", &run)
        .args(["-k", "10", "300", "python3", "-I", "-B"])
        .arg("tests/e2e/gate-core-02/recovery.py")
        .arg(scratch.0.join("incident"))
        .args(["--binary", env!("CARGO_BIN_EXE_fwaste")])
        .output()
        .unwrap();
    let log = String::from_utf8(out.stdout).unwrap();
    println!("\n{log}");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(log.lines().count(), 28);
    assert_eq!(fwaste_verify::e2e::check_steps(&log, &run), Ok(28));
}

const REFERENCE: &[&str] = &["wastedb", "bundle", "check", "--reference"];
const DENSITY: &[&str] = &[
    "units",
    "convert",
    "--from",
    "133.5 kg",
    "--to",
    "m3 loose",
    "--density",
    "bd.msw.loose",
];

#[test]
fn an_incomplete_installation_cannot_borrow_its_parents_materials() {
    use std::fs;
    let t = PackRun::new();
    let parent = t.0.canonicalize().unwrap().join("wastedb");
    let release = t
        .call(
            &parent,
            &[],
            &[REFERENCE, &["--out", "wastedb"]].concat(),
            0,
        )
        .result
        .unwrap();
    let bundle = &release["bundle_digest"];
    let pin = [("FWASTE_WASTEDB_EXPECTED_BUNDLE", bundle.as_str().unwrap())];
    let check = &["wastedb", "bundle", "check"][..];

    for (case, code) in [
        ("packs only", "FWASTE-REF-513"),
        ("sidecar only", "FWASTE-REF-205"),
        ("empty installation", "FWASTE-REF-205"),
    ] {
        let inner = t.0.join(case);
        let child = inner.join("wastedb");
        let cwd = inner.join("calculations/daily");
        fs::create_dir_all(&cwd).unwrap();
        fs::create_dir_all(&child).unwrap();
        let run = |args: &[&str], want| PackRun::invoke(&cwd, None, &[], args, want);
        // The Rust source tree also contains directories named wastedb.
        assert_eq!(&run(check, 0).result.unwrap()["bundle_digest"], bundle);
        match case {
            "packs only" => {
                let dir = "packs/waste-v1";
                fs::create_dir_all(child.join(dir)).unwrap();
                for file in fs::read_dir(parent.join(dir)).unwrap() {
                    let file = file.unwrap();
                    fs::copy(file.path(), child.join(dir).join(file.file_name())).unwrap();
                }
            }
            "sidecar only" => {
                fs::create_dir(child.join("sidecar")).unwrap();
                let ext = "sidecar/wastedb-ext.json";
                fs::copy(parent.join(ext), child.join(ext)).unwrap();
            }
            _ => {
                fs::create_dir(child.join("packs")).unwrap();
                fs::create_dir(child.join("sidecar")).unwrap();
            }
        }
        for args in [
            check,
            DENSITY,
            &["wastedb", "pack"],
            &["wastedb", "query", "--closure"],
        ] {
            let env = run(args, 8);
            assert!(env.result.is_none());
            assert_eq!(env.refusals[0].code, code, "{case}: {args:?}");
            assert!(env.refusals[0].next.argv.iter().any(|s| s == "--reference"));
        }
        // Doctor returns its failed checks alongside the refusal.
        let doctor = run(&["doctor"], 8);
        assert_eq!(doctor.refusals[0].code, code);
        assert!(
            doctor.refusals[0]
                .next
                .argv
                .iter()
                .any(|s| s == "--reference")
        );
        let report = doctor.result.unwrap();
        assert_eq!(report["healthy"], false);
        assert_eq!(report["checks"]["pins"]["ok"], false);
        assert_eq!(report["checks"]["pins"]["refusal_code"], code);
        let status = run(&[], 0).result.unwrap();
        assert_eq!(status["wastedb"]["status"], "error");
        assert_eq!(status["wastedb"]["refusal_code"], code);
        assert_eq!(status["holds"][0]["code"], code);
        for args in [check, &[]] {
            let explicit = PackRun::invoke(&cwd, None, &pin, args, 8);
            assert_eq!(explicit.refusals[0].code, code);
        }
        // The caller can still select the parent explicitly or inspect the packaged reference.
        let chosen = PackRun::invoke(&cwd, Some(&parent), &pin, check, 0);
        assert_eq!(&chosen.result.unwrap()["bundle_digest"], bundle);
        assert_eq!(
            run(REFERENCE, 0).result.unwrap()["active_root_checked"],
            false
        );
    }
}

#[test]
fn follow_a_missing_pack_refusal_without_changing_its_world_or_cut() {
    let t = PackRun::new();
    let missing = t.0.join("missing");
    let context = [
        "--world",
        "shadow",
        "--principal",
        "reviewer",
        "--as-of",
        "2026-12-02T00:00:00Z",
    ];
    for call in [
        &["doctor"][..],
        &["wastedb", "bundle", "check"],
        &["wastedb", "parity"],
        DENSITY,
    ] {
        let env = t.call(&missing, &[], &[context.as_slice(), call].concat(), 8);
        assert_eq!(env.refusals[0].code, "FWASTE-REF-205", "{call:?}");
        let step = &env.refusals[0].next;
        assert!(env.next_actions.contains(step));
        let argv: Vec<_> = step.argv.iter().map(String::as_str).collect();
        assert_eq!(argv, [&["fwaste"][..], &context, REFERENCE].concat());
        let next = t.call(&missing, &[], &argv[1..], 0);
        assert_eq!(
            (&next.as_of, next.world, &next.principal),
            (&env.as_of, env.world, &env.principal)
        );
        let r = next.result.unwrap();
        assert_eq!(r["source"], "packaged_w0_reference");
        assert_eq!(r["active_root_checked"], false);
        assert_eq!(r["matches_configured_pins"], true);
        assert!(r["written_root"].is_null());
    }
    assert!(!missing.exists());
    let new = t.0.join("fresh W0");
    let path = new.to_str().unwrap();
    let extract = [REFERENCE, &["--out", path]].concat();
    let planned = t.call(&missing, &[], &[&["--plan"][..], &extract].concat(), 0);
    assert!(planned.result.unwrap()["written_root"].is_null());
    assert!(!new.exists());
    t.call(
        &missing,
        &[],
        &["wastedb", "bundle", "check", "--out", path],
        2,
    );
    assert!(!new.exists());
    let report = t.call(&missing, &[], &extract, 0).result.unwrap();
    assert_eq!(report["written_root"], path);
    let check = &["wastedb", "bundle", "check"];
    let original = t
        .call(&repo_root().join("wastedb"), &[], check, 0)
        .result
        .unwrap();
    let copy = t.call(&new, &[], check, 0).result.unwrap();
    assert_eq!(copy, original);
    assert_eq!(copy["bundle_digest"], report["bundle_digest"]);
    assert_eq!(copy["pack_files"], report["pack_files"]);
    assert_eq!(
        t.call(&new, &[], DENSITY, 0).result.unwrap()["representation"]["value"]["amount"],
        "1"
    );
    // Never overwrite a previous extraction, even after its contents change.
    let sidecar = new.join("sidecar/wastedb-ext.json");
    std::fs::write(&sidecar, b"personal edit").unwrap();
    let blocked = t.call(&missing, &[], &extract, 8);
    assert_eq!(blocked.refusals[0].code, "FWASTE-REF-513");
    for at in [path, "missing parent/not-created"] {
        let args = [REFERENCE, &["--out", at, "--plan"]].concat();
        let preview = t.call(&missing, &[], &args, 8);
        assert_eq!(preview.refusals[0].code, "FWASTE-REF-513");
        assert!(preview.result.is_none());
    }
    assert!(!t.0.join("missing parent").exists());
    assert_eq!(std::fs::read(&sidecar).unwrap(), b"personal edit");
    assert_eq!(
        t.call(&new, &[], DENSITY, 8).refusals[0].code,
        "FWASTE-REF-513"
    );
}

#[test]
fn a_rejected_pin_blocks_every_material_consumer_including_density() {
    let t = PackRun::new();
    let active = repo_root().join("wastedb");
    let bad = format!("sha256:{}", "0".repeat(64));
    for key in [
        "FWASTE_WASTEDB_EXPECTED_BUNDLE",
        "FWASTE_WASTEDB_EXPECTED_SIDECAR",
    ] {
        let pins = [(key, bad.as_str())];
        for args in [
            DENSITY,
            &[],
            &["doctor"],
            &["wastedb", "parity"],
            &["wastedb", "pack"],
            &["wastedb", "pack", "--out", "new sources"],
            &["wastedb", "pack", "--out", "new sources", "--plan"],
            &["wastedb", "upstream-diff", "--against", "new sources"],
            &["wastedb", "bundle", "check"],
            &["wastedb", "links"],
            &["wastedb", "sidecar-share"],
            &["wastedb", "query"],
            &["wastedb", "query", "--closure"],
            &["wastedb", "upstream-diff"],
        ] {
            let env = t.call(&active, &pins, args, 8);
            assert_eq!(env.refusals[0].code, "FWASTE-REF-513", "{args:?}");
            if args != ["doctor"] {
                assert!(env.result.is_none(), "{args:?}");
            }
            let next = &env.refusals[0].next;
            assert!(env.next_actions.contains(next));
            let argv: Vec<_> = next.argv.iter().map(String::as_str).collect();
            assert_eq!(
                argv,
                [&["fwaste", "--as-of", &env.as_of][..], REFERENCE].concat()
            );
            let r = t.call(&active, &pins, &argv[1..], 0).result.unwrap();
            assert_eq!(r["matches_configured_pins"], false);
            assert_eq!(r["active_root_checked"], false);
        }
        let new = t.0.join("wrong pack");
        t.call(
            &active,
            &pins,
            &[REFERENCE, &["--out", new.to_str().unwrap()]].concat(),
            8,
        );
        assert!(!new.exists());
        assert!(!t.0.join("new sources").exists());
    }
}

#[test]
fn round_the_two_dry_yields_once_at_the_decimal_boundary() {
    let t = PackRun::new();
    let active = t.0.join("active");
    t.call(
        &active,
        &[],
        &[REFERENCE, &["--out", active.to_str().unwrap()]].concat(),
        0,
    );
    let file = active.join("packs/waste-v1/msw_composition_2018.tsv");
    let original = std::fs::read_to_string(&file).unwrap();
    let query = [
        "wastedb",
        "query",
        "--closure",
        "--as-of",
        "2026-01-01T00:00:00Z",
    ];

    // With the other eight components held fixed, the first tie is
    // (415230 + 2079 * 179.933295) / 7502.1 = 105.21205 exactly.
    // All three neighbouring inputs collapse to the same binary float.
    for (prior, stage, num, den, shown) in [
        (
            "179.933294999999999",
            "upstream",
            "263103773434999999307",
            "2500700000000000000",
            "105.2120",
        ),
        ("179.933295", "upstream", "2104241", "20000", "105.2120"),
        (
            "179.933295000000001",
            "upstream",
            "263103773435000000693",
            "2500700000000000000",
            "105.2121",
        ),
        ("180.4730125", "residual", "1807637", "20000", "90.3818"),
        ("180.9942375", "residual", "1809023", "20000", "90.4512"),
    ] {
        let changed = changed_row(&original, "msw2018.paper.bmp", "value", prior);
        std::fs::write(&file, changed).unwrap();
        let result = t.call(&active, &[], &query, 0).result.unwrap();
        let mrf = &result["mrf_paper_removal_oracle"];
        assert_eq!(mrf["bmp_rounding"], "half_even");
        assert_eq!(
            mrf[format!("{stage}_dry_balance")]["bmp_m3_per_mg"],
            json!({"num": num, "den": den}),
            "{prior}"
        );
        assert_eq!(mrf[format!("{stage}_dry_bmp_m3_per_mg")], shown, "{prior}");
    }

    // With this moisture both reduced yields fit, but their numerators
    // multiplied by 10,000 would overflow during a four-place display.
    let changed = changed_row(
        &original,
        "msw2018.paper.moist",
        "value",
        "0.100000000000000000000000000001",
    );
    std::fs::write(&file, changed).unwrap();
    let result = t.call(&active, &[], &query, 0).result.unwrap();
    let mrf = &result["mrf_paper_removal_oracle"];
    assert_eq!(
        mrf["upstream_dry_balance"]["bmp_m3_per_mg"],
        json!({"num": "26314999999999999999999999999986140", "den": "250069999999999999999999999999923"})
    );
    assert_eq!(mrf["upstream_dry_bmp_m3_per_mg"], "105.2305");
    assert_eq!(mrf["residual_dry_bmp_m3_per_mg"], "90.3190");
}

#[test]
fn paper_removal_uses_the_same_physical_claims_for_both_mixtures() {
    let t = PackRun::new();
    let active = t.0.join("active");
    let out = active.to_str().unwrap();
    t.call(&active, &[], &[REFERENCE, &["--out", out]].concat(), 0);
    let file = active.join("packs/waste-v1/msw_composition_2018.tsv");
    let original = std::fs::read_to_string(&file).unwrap();
    let args = &[
        "wastedb",
        "query",
        "--closure",
        "--as-of",
        "2026-01-01T00:00:00Z",
    ];
    let read = || t.call(&active, &[], args, 0).result.unwrap();
    let before = read();
    let mrf = &before["mrf_paper_removal_oracle"];
    assert_eq!(mrf["gas_stp"], "273.15K,101.325kPa");
    assert_eq!(mrf["evidence_class"], "Estimated");
    assert_eq!(mrf["upstream_dry_bmp_m3_per_mg"], "105.2305");
    assert_eq!(mrf["residual_dry_bmp_m3_per_mg"], "90.3190");
    let components = mrf["components"].as_array().unwrap();
    assert_eq!(components.len(), 9);
    let mut totals = (0_i64, 0_i64);
    for row in components {
        let input: i64 = row["input_kg"].as_str().unwrap().parse().unwrap();
        let remaining: i64 = row["residual_kg"].as_str().unwrap().parse().unwrap();
        totals.0 += input;
        totals.1 += remaining;
        if row["material_id"] == "msw_paper" {
            assert_eq!((input, remaining), (2310, 924));
            assert_eq!(row["fraction_claim_id"], "msw2018.paper.frac");
            assert_eq!(row["moisture_claim_id"], "msw2018.paper.moist");
            assert_eq!(row["bmp_claim_id"], "msw2018.paper.bmp");
        } else {
            assert_eq!(input, remaining);
        }
    }
    assert_eq!(totals, (10_000, 8614));

    let paper = original
        .lines()
        .find(|s| s.starts_with("msw2018.paper.bmp\t"))
        .unwrap();
    for id in ["a.competing", "z.competing"] {
        let extra = paper
            .replacen("msw2018.paper.bmp", id, 1)
            .replace("\t180.0\t", "\t220.0\t");
        for other in [
            extra.replace("\tdry_mass\t", "\tvolatile_solids\t"),
            extra.replace("273.15K", "298.15K"),
        ] {
            assert_ne!(other, extra);
            std::fs::write(&file, format!("{}\n{other}\n", original.trim_end())).unwrap();
            let after = read();
            assert_ne!(before["bundle_digest"], after["bundle_digest"]);
            assert_eq!(&after["mrf_paper_removal_oracle"], mrf);
        }
        std::fs::write(&file, format!("{}\n{extra}\n", original.trim_end())).unwrap();
        let ambiguous = t.call(&active, &[], args, 3);
        assert_eq!(ambiguous.refusals[0].code, "FWASTE-REF-100");
        assert!(ambiguous.result.is_none());
    }
}

#[test]
fn a_bad_material_row_withholds_the_calculation_and_offers_a_scoped_read() {
    let t = PackRun::new();
    let active = t.0.join("active");
    let out = active.to_str().unwrap();
    t.call(&active, &[], &[REFERENCE, &["--out", out]].concat(), 0);
    let file = active.join("packs/waste-v1/msw_composition_2018.tsv");
    let source = std::fs::read_to_string(&file).unwrap();
    let cmd = [
        "--world",
        "shadow",
        "--principal",
        "reviewer",
        "--as-of",
        "2026-01-01T00:00:00Z",
    ];
    let query = [cmd.as_slice(), &["wastedb", "query", "--closure"]].concat();
    for (id, field, value, status, code) in [
        ("paper.bmp", "basis", "volatile_solids", 3, "103"),
        ("paper.bmp", "axis", "mass_basis_known=true", 3, "100"),
        (
            "paper.bmp",
            "axis",
            "mass_basis_known=true;stp=298.15K,101.325kPa",
            3,
            "204",
        ),
        ("paper.bmp", "unit", "kg/kg", 3, "204"),
        ("paper.bmp", "family", "authority_parameter_set", 3, "200"),
        (
            "paper.moist",
            "axis",
            "moisture_basis_known=false",
            3,
            "204",
        ),
        (
            "paper.moist",
            "axis",
            "moisture_basis_known=false;moisture_basis_known=true",
            3,
            "100",
        ),
        ("paper.moist", "basis", "dry_mass", 3, "103"),
        ("paper.moist", "source_ref", "", 8, "205"),
        ("paper.moist", "licence_tier", "", 3, "204"),
        ("paper.moist", "licence_tier", "unknown", 3, "204"),
        ("paper.moist", "licence_tier", "T-FACTS", 3, "204"),
        ("paper.moist", "uncertainty_low", "-0.01", 3, "204"),
        ("paper.moist", "uncertainty_high", "1.2", 3, "204"),
        ("food.moist", "uncertainty_low", "unstated", 4, "202"),
        ("paper.frac", "uncertainty_high", "unstated", 4, "202"),
        ("other.frac", "axis", "region=US;year=2017", 3, "204"),
        ("other.frac", "unit", "kg/m3", 3, "204"),
        ("other.frac", "material_id", "msw_glass", 3, "105"),
    ] {
        let changed = changed_row(&source, &format!("msw2018.{id}"), field, value);
        std::fs::write(&file, &changed).unwrap();
        let refusal = t.call(&active, &[], &query, status);
        assert!(refusal.result.is_none());
        assert_eq!(
            refusal.refusals[0].code,
            format!("FWASTE-REF-{code}"),
            "{id} {field}"
        );
        let next = &refusal.refusals[0].next;
        assert_eq!(refusal.next_actions.as_slice(), std::slice::from_ref(next));
        let argv: Vec<_> = next.argv.iter().map(String::as_str).collect();
        assert_eq!(argv, [&["fwaste"][..], &cmd, REFERENCE].concat());
        let reference = t.call(&active, &[], &argv[1..], 0);
        assert_eq!(reference.result.unwrap()["active_root_checked"], false);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), changed);
    }
}

#[test]
fn missing_or_incompatible_sidecars_never_produce_a_closure_or_market_report() {
    let t = PackRun::new();
    let active = t.0.join("active");
    let out = active.to_str().unwrap();
    t.call(&active, &[], &[REFERENCE, &["--out", out]].concat(), 0);
    let path = active.join("sidecar/wastedb-ext.json");
    let original: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let closure = &["wastedb", "query", "--closure"][..];
    let links = &["wastedb", "links"][..];
    let check = |sc: &Value, args: &[&str]| {
        std::fs::write(&path, serde_json::to_vec(sc).unwrap()).unwrap();
        let env = t.call(&active, &[], args, 8);
        assert!(env.result.is_none());
        assert_eq!(env.refusals[0].code, "FWASTE-REF-513");
        let next: Vec<_> = env.refusals[0]
            .next
            .argv
            .iter()
            .map(String::as_str)
            .collect();
        assert!(next.ends_with(REFERENCE), "{next:?}");
    };
    for (pointer, replacement) in [
        ("/closure_groups", json!([])),
        ("/closure_groups/0/group_id", json!("unrelated")),
        ("/schema_version", json!("wastedb-ext-v2")),
        ("/evaluator_version", json!("fwaste-wastedb-v0")),
        ("/evaluator_version", json!("")),
    ] {
        let mut sc = original.clone();
        *sc.pointer_mut(pointer).unwrap() = replacement;
        check(&sc, closure);
        check(&sc, &["wastedb", "bundle", "check"]);
    }
    let entries = original["entries"].as_array().unwrap();
    let index = entries
        .iter()
        .position(|e| e["kind"] == "market_index_link")
        .unwrap();
    for (pointer, replacement) in [
        ("/claim_id", json!("msw2018.paper.moist")),
        ("/payload", Value::Null),
        ("/payload/opaque_id", json!("wrong:series")),
        ("/payload/licence_tier", json!("T-SPEC")),
        ("/payload/unit_basis", json!("  ")),
        ("/payload/unit_basis", json!("USD/Mg")),
        ("/payload/unit_basis", json!("index_1982_0")),
    ] {
        let mut sc = original.clone();
        *sc["entries"][index].pointer_mut(pointer).unwrap() = replacement;
        check(&sc, links);
    }
    let mut changed = original.clone();
    changed["entries"][index]["payload"]["price"] = json!(55);
    check(&changed, links);
    let mut changed = original.clone();
    changed["entries"]
        .as_array_mut()
        .unwrap()
        .push(entries[index].clone());
    check(&changed, links);
    let mut changed = original.clone();
    changed["entries"].as_array_mut().unwrap().remove(index);
    check(&changed, links);
    let mut changed = original.clone();
    let literal = changed["entries"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|e| e["kind"] == "us_source_literal")
        .unwrap();
    literal["payload"]["literal"] = json!("");
    check(&changed, closure);

    for (id, field) in [
        ("paper.occ11.prohibitives", "sortable_class"),
        ("ferrous.hms1.density", "magnetic_class"),
        ("bd.msw.loose", "literal"),
    ] {
        let mut changed = original.clone();
        let slot = entries.iter().position(|e| e["claim_id"] == id).unwrap();
        changed["entries"][slot]["payload"]
            .as_object_mut()
            .unwrap()
            .remove(field)
            .unwrap();
        check(&changed, &["wastedb", "bundle", "check"]);
        let mut quoted = original.clone();
        quoted["entries"][slot]["payload"]["spot_price"] = json!("173.5 USD/Mg");
        for cmd in [links, &["wastedb", "upstream-diff"], DENSITY] {
            check(&quoted, cmd);
        }
    }

    std::fs::write(&path, serde_json::to_vec(&original).unwrap()).unwrap();
    assert_eq!(
        t.call(&active, &[], links, 0).result.unwrap()["link_count"],
        7
    );
    let markets = active.join("packs/waste-v1/market_index_links.tsv");
    let rows = std::fs::read_to_string(&markets).unwrap();
    let quote = rows.replacen("\t0\tindex_link\t0\t0\t", "\t55\tindex_link\t55\t55\t", 1);
    assert_ne!(quote, rows);
    std::fs::write(markets, quote).unwrap();
    let env = t.call(&active, &[], links, 3);
    assert!(env.result.is_none());
    assert_eq!(env.refusals[0].code, "FWASTE-REF-203");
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
    assert_eq!(v8["result"]["scope"], "local_pack_schema");
    assert_eq!(v8["result"]["schema_conformance"], "fwaste-w0-tsv-13col");
    assert_eq!(v8["result"]["upstream_compared"], false);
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

    // Two claims with one valid sidecar entry exceed the cap (5000 bps).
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
            {"claim_id": "bd.test.a", "kind": "us_source_literal", "payload": {"literal": "168.6 lb/cy"}},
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
