//! BD-032 integration tests: `fwaste robot-docs tour`, `nouns`, `units`, `refusals`, `study`
//! plus end-to-end execution of EVERY runnable command and drill embedded in those doc pages, and
//! `grammar::check_reference` validation over every command string they emit.

#[path = "support/cli_step.rs"]
mod cli_step;

use fwaste_cli::grammar;
use fwaste_cli::verbs::VERBS;
use fwaste_wire::envelope::Envelope;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fresh(name: &str) -> Scratch {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("fwaste-bd032")
        .join(format!("{name}-{}-{n}", std::process::id()));
    fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

fn run_fwaste(step: &str, cwd: &Path, args: &[String]) -> (i32, Envelope, Value) {
    let started = Instant::now();
    // The scratch folder is under cargo's target directory, which need not be inside this checkout. The CLI looks for
    // the material bundle in the folders above it, so it is told where the bundle is.
    let bundle = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../wastedb");
    let out = Command::new(env!("CARGO_BIN_EXE_fwaste"))
        .args(args)
        .env("FWASTE_WASTEDB_ROOT", bundle)
        .current_dir(cwd)
        .output()
        .expect("run fwaste");
    let run = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into());
    let argv: Vec<_> = args.iter().map(String::as_str).collect();
    let (exit, env, value, line) =
        cli_step::checked("GATE-SURF-01", "BD-032", step, &argv, &run, started, &out);
    let logged: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(logged["gate"], "GATE-SURF-01");
    assert_eq!(logged["next_actions"], value["next_actions"]);
    (exit, env, value)
}

fn vec_str(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|s| (*s).to_string()).collect()
}

fn json_argv(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect()
}

fn verify_argv_binds(label: &str, argv: &[String]) {
    assert_eq!(argv.first().map(String::as_str), Some("fwaste"), "{label}");
    let (_globals, rest) = grammar::split_globals(&argv[1..])
        .unwrap_or_else(|e| panic!("{label}: split_globals failed on {argv:?}: {e:?}"));
    let (v, used) = grammar::resolve(&rest)
        .unwrap_or_else(|e| panic!("{label}: resolve failed on {argv:?}: {e:?}"));
    grammar::bind(v, &rest[used..])
        .unwrap_or_else(|e| panic!("{label}: bind failed on {argv:?}: {e:?}"));
}

/// Exercise the installed binary with an initially absent material root. An explicit
/// path prevents a test under target/ from discovering the checkout in an ancestor.
fn portable(dir: &Scratch, step: &str, args: &[&str], expected: i32) -> Envelope {
    let started = Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_fwaste"))
        .current_dir(&dir.0)
        .env_clear()
        .env("HOME", &dir.0)
        .env("FWASTE_WASTEDB_ROOT", dir.0.join("reference data"))
        .args(args)
        .output()
        .expect("run installed tour");
    let run = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into());
    let (exit, env, _, _) =
        cli_step::checked("GATE-SURF-01", "BD-032", step, args, &run, started, &out);
    assert_eq!(exit, expected, "{step} {args:?}: {:?}", env.next_actions);
    env
}

#[test]
fn portable_examples_run_the_same_calculations_as_reviewed_files() {
    let dir = fresh("no checkout");
    let run = |step: &str, args: &[&str], exit| portable(&dir, step, args, exit);
    let page = run("portable-tour", &["robot-docs", "tour"], 0)
        .result
        .unwrap();
    let examples = &page["examples"];
    let inputs = [
        (
            "sites",
            include_str!("../../../tests/e2e/bd-043/pilot-index.json"),
        ),
        (
            "state_cards",
            include_str!("../../../tests/e2e/bd-043/pilot-cards.json"),
        ),
        (
            "network",
            include_str!("../../../tests/e2e/bd-039/network.json"),
        ),
        (
            "loads",
            include_str!("../../../tests/e2e/bd-039/loads.json"),
        ),
        (
            "e124",
            include_str!("../../../tests/e2e/gate-decide-01-m0-arm/e124.json"),
        ),
    ];
    for (key, source) in inputs {
        let ex = &examples[key];
        assert_eq!(ex["scope"], "synthetic");
        assert_eq!(ex["text"], source);
        assert_eq!(ex["sha256"], format!("sha256:{:x}", Sha256::digest(source)));
    }
    let args_for = |key: &str| {
        let step = page["steps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| {
                s["argv"]
                    .as_array()
                    .unwrap()
                    .contains(&examples[key]["name"])
            })
            .unwrap();
        json_argv(&step["argv"])
    };
    let quote = args_for("e124");
    let quote_args: Vec<_> = quote[1..].iter().map(String::as_str).collect();
    let mut card = run("packaged-quote", &quote_args, 0).result.unwrap();
    let example = card.as_object_mut().unwrap().remove("example").unwrap();
    assert_eq!(example["scope"], "synthetic");
    assert_eq!(example["profile_sha256"], examples["e124"]["sha256"]);
    assert_eq!(card["plan"]["profile_sha256"], examples["e124"]["sha256"]);
    assert_eq!(card["plan"]["commit_supported"], false);
    assert_eq!(card["lambda"]["certified"], false);
    assert_eq!(card["kind"], "indeterminate");
    assert_eq!(card["action"], Value::Null);
    assert_eq!(card["flips"][0]["t_star_years"], "13.18");
    assert_eq!(card["first_profitable_price_per_st"], "61.78");
    let file = "reviewed offer.json";
    let local = ["quote", "special", "--profile", file, "--plan"];
    run("absent-quote", &local, 5);
    fs::write(dir.0.join(file), examples["e124"]["text"].as_str().unwrap()).unwrap();
    assert_eq!(run("file-quote", &local, 0).result.unwrap(), card);
    let mut offer: Value =
        serde_json::from_str(examples["e124"]["text"].as_str().unwrap()).unwrap();
    offer.as_object_mut().unwrap().remove("determination");
    fs::write(dir.0.join("unapproved.json"), offer.to_string()).unwrap();
    let missing = run(
        "removed-approval",
        &["quote", "special", "--profile", "unapproved.json"],
        3,
    );
    assert_eq!(missing.refusals[0].code, "FWASTE-REF-808");
    assert!(
        missing
            .next_actions
            .iter()
            .any(|a| a.why.contains("reviewer"))
    );
    assert!(missing.result.is_none());

    let survey = args_for("loads");
    let mut args: Vec<_> = survey[1..].iter().map(String::as_str).collect();
    let packaged = run("packaged-placements", &args, 0);
    assert_eq!(
        packaged.result.as_ref().unwrap()["airspace"]["holds"]["st"]["lo"],
        "40.000000"
    );
    assert_eq!(packaged.result.as_ref().unwrap()["scope"], "synthetic");
    let pin = args.iter().position(|&a| a == "--pin").unwrap() + 1;
    assert_eq!(examples["loads"]["sha256"], args[pin]);
    let original = args[pin];
    args[pin] = examples["e124"]["sha256"].as_str().unwrap();
    let stale = run("wrong-example-pin", &args, 8);
    assert_eq!(stale.refusals[0].code, "FWASTE-REF-530");
    args[pin] = original;
    let path = args.iter().position(|&a| a == "--survey").unwrap() + 1;
    args[path] = "two surveys.json";
    let missing = run("missing-survey", &args, 5);
    assert_eq!(missing.refusals[0].code, "FWASTE-REF-253");
    fs::write(
        dir.0.join(args[path]),
        examples["loads"]["text"].as_str().unwrap(),
    )
    .unwrap();
    let copied = run("file-placements", &args, 0);
    assert_eq!(copied.result, packaged.result);
    for (i, action) in copied.next_actions.iter().enumerate() {
        let follow: Vec<_> = action.argv[1..].iter().map(String::as_str).collect();
        assert!(follow.contains(&"two surveys.json"));
        let next = run(&format!("portable-auf-{i}"), &follow, 0);
        assert_eq!(next.as_of, copied.as_of);
        assert_eq!(
            next.result.unwrap()["custody"],
            copied.result.as_ref().unwrap()["custody"]
        );
    }

    let network = args_for("network");
    let mut args: Vec<_> = network[1..].iter().map(String::as_str).collect();
    let pin = args.iter().position(|&a| a == "--pin").unwrap() + 1;
    assert_eq!(examples["network"]["sha256"], args[pin]);
    let packaged = run("packaged-paths", &args, 0);
    let result = packaged.result.as_ref().unwrap();
    assert_eq!(result["scope"], "synthetic");
    assert_eq!(result["decision_grade"], false);
    assert_eq!(result["paths"][0]["usd_per_st"]["hi"], "61.07");
    assert!(result["paths"][1]["usd_per_st"].is_null());
    assert_eq!(result["paths"][2]["usd_per_st"]["lo"], "45.88");
    assert_eq!(packaged.next_actions.len(), 2);
    for (i, action) in packaged.next_actions.iter().enumerate() {
        let args: Vec<_> = action.argv[1..].iter().map(String::as_str).collect();
        assert!(args.contains(&"fwaste:example/network"));
        let travel = run(&format!("packaged-time-{i}"), &args, 0);
        assert_eq!(travel.verb, "geo.time");
        assert_eq!(travel.as_of, packaged.as_of);
    }
    let original = args[pin];
    args[pin] = examples["loads"]["sha256"].as_str().unwrap();
    let mismatch = run("wrong-network-pin", &args, 8);
    assert_eq!(mismatch.refusals[0].code, "FWASTE-REF-530");
    args[pin] = original;
    let path = args.iter().position(|&a| a == "--network").unwrap() + 1;
    args[path] = "local network.json";
    let missing = run("missing-roads", &args, 5);
    assert_eq!(missing.refusals[0].code, "FWASTE-REF-253");
    fs::write(
        dir.0.join(args[path]),
        examples["network"]["text"].as_str().unwrap(),
    )
    .unwrap();
    let from_file = run("file-prices", &args, 0);
    assert_eq!(from_file.result, packaged.result);
}

#[test]
fn installed_site_investigation_follows_the_state_revision_without_rewriting_history() {
    let dir = fresh("portable sites");
    let page = portable(&dir, "sites-tour", &["robot-docs", "tour"], 0)
        .result
        .unwrap();
    let examples = &page["examples"];
    let steps: Vec<_> = page["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["argv"][1] == "site")
        .map(|s| json_argv(&s["argv"]))
        .collect();
    assert_eq!(steps.len(), 3);
    let run = |step: &str, argv: &[String], code| {
        verify_argv_binds(step, argv);
        let args: Vec<_> = argv[1..].iter().map(String::as_str).collect();
        portable(&dir, step, &args, code)
    };
    // A federal-only search must still open the listing without any state input.
    let mut federal = steps[0].clone();
    for flag in ["--cards", "--cards-pin"] {
        let i = federal.iter().position(|s| s == flag).unwrap();
        federal.drain(i..i + 2);
    }
    let search = run("find-listing", &federal, 0);
    assert_eq!(search.next_actions.len(), 1);
    let open = run("open-listing", &search.next_actions[0].argv, 0);
    assert_eq!(open.as_of, search.as_of);
    let filing = open.result.unwrap();
    assert_eq!(filing["site"]["id"], "lmop:24");
    assert_eq!(filing["site"]["reporter"]["id"], "hh:2000004");
    assert_eq!(filing["index_digest"], examples["sites"]["sha256"]);
    assert!(filing.get("state_file").is_none());
    let paired = run("find-listing-with-cards", &steps[0], 0);
    assert_eq!(paired.next_actions.len(), 1);
    assert_eq!(
        paired.result.as_ref().unwrap()["search"],
        search.result.unwrap()["search"]
    );
    assert_eq!(paired.next_actions[0].argv, steps[1]);
    let linked = run("open-listing-with-cards", &paired.next_actions[0].argv, 0);
    let early = run("filing-gap", &steps[1], 0);
    assert_eq!(linked.result, early.result);
    assert_eq!(linked.next_actions, early.next_actions);
    let late = run("filing-overlap", &steps[2], 0);
    assert_eq!(early.as_of, search.as_of);
    assert_eq!(late.as_of, "2026-12-20T20:36:25Z");
    for report in [
        early.result.as_ref().unwrap(),
        late.result.as_ref().unwrap(),
    ] {
        assert_eq!(report["scope"], "synthetic");
        assert_eq!(report["export_authorized"], false);
        assert_eq!(report["decision_grade"], false);
        assert_eq!(report["index_digest"], examples["sites"]["sha256"]);
        assert_eq!(
            report["state_file"]["digest"],
            examples["state_cards"]["sha256"]
        );
        assert_eq!(report["capacity_disclosure_claim"], false);
        assert!(report["site"]["remaining"]["physical_capacity"].is_null());
    }
    let then = &early.result.as_ref().unwrap()["site"]["remaining"]["state_evidence"];
    let now = &late.result.as_ref().unwrap()["site"]["remaining"]["state_evidence"];
    assert_eq!(then["comparison"]["gap_st"], "856");
    assert_eq!(then["comparison"]["state_st"], json!(["40", "90"]));
    assert_eq!(now["comparison"]["state_st"], json!(["360", "810"]));
    assert_eq!(now["status"], "overlap");
    assert!(then.get("inputs").is_none() && now.get("inputs").is_none());
    for (n, origin, summary) in [(1, &early, then), (2, &late, now)] {
        assert_eq!(origin.next_actions.len(), 2);
        let evidence = run(&format!("members-{n}"), &origin.next_actions[0].argv, 0);
        assert_eq!(evidence.verb, "set.show");
        assert_eq!(evidence.as_of, origin.as_of);
        let detailed = evidence.result.unwrap();
        let source = &detailed["state_evidence"];
        assert_eq!(source["set"], summary["set"]);
        assert_eq!(source["inputs"].as_array().unwrap().len(), 3);
        let mut members = steps[n].clone();
        let option = members.iter_mut().find(|s| s.as_str() == "--set").unwrap();
        *option = "--members".into();
        let site = run(&format!("site-members-{n}"), &members, 0)
            .result
            .unwrap();
        assert_eq!(&site["site"]["remaining"]["state_evidence"], source);
        if n == 1 {
            assert_eq!(source["earlier"], json!([]));
            assert_eq!(detailed["task"]["resolver"], "newer_state_measurement");
            let command = json_argv(&detailed["task"]["next"]["argv"]);
            let conflict = run("inspect-difference", &command, 0);
            assert_eq!(conflict.verb, "twin.conflict.show");
            assert_eq!(conflict.as_of, origin.as_of);
            assert_eq!(&conflict.result.unwrap()["state_evidence"], source);
        } else {
            assert_eq!(source["earlier"][0]["comparison"], then["comparison"]);
            assert!(detailed.get("task").is_none());
        }
        let owner = run(&format!("owner-{n}"), &origin.next_actions[1].argv, 0);
        assert_eq!(owner.verb, "owner.show");
        assert_eq!(owner.as_of, origin.as_of);
        let recorded = owner.result.unwrap();
        assert_eq!(recorded["owner"]["site"]["id"], "lmop:24");
        assert_eq!(recorded["current_control_claim"], false);
        let roles = &recorded["owner"];
        let swis = roles["statements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["source"] == "ca.swis" && s["role"] == "owner")
            .unwrap();
        if n == 1 {
            assert_eq!(swis["parent_comparison"]["signal"], "normalized_name");
            assert_eq!(roles["earlier"], json!([]));
        } else {
            assert_eq!(swis["parent_comparison"]["signal"], "unresolved");
            assert_eq!(roles["earlier"][0]["changed_roles"], json!(["owner"]));
        }
    }
    assert_eq!(run("filing-gap-again", &steps[1], 0).result, early.result);

    let mut argv = steps[2].clone();
    let flag = |name: &str| steps[2].iter().position(|s| s == name).unwrap();
    argv[flag("--set")] = "--point".into();
    let refused = run("unidentified-point", &argv, 3);
    assert_eq!(refused.refusals[0].code, "FWASTE-REF-230");
    let recovered = run("recover-members", &refused.next_actions[0].argv, 0);
    assert_eq!(recovered.as_of, late.as_of);
    assert_eq!(
        recovered.result.as_ref().unwrap()["site"]["remaining"]["state_evidence"]["set"],
        now["set"]
    );

    let mut files = steps[2].clone();
    for (name, input, pin) in [
        ("sites", "--index", "--pin"),
        ("state_cards", "--cards", "--cards-pin"),
    ] {
        let mut wrong = steps[2].clone();
        wrong[flag(pin) + 1] = examples["network"]["sha256"].as_str().unwrap().into();
        let mismatch = run(&format!("bad-{name}-pin"), &wrong, 8);
        assert_eq!(mismatch.refusals[0].code, "FWASTE-REF-530");
        assert!(mismatch.result.is_none());
        let path = format!("local {name}.json");
        files[flag(input) + 1] = path.clone();
        let missing = run(&format!("missing-{name}"), &files, 5);
        assert_eq!(missing.refusals[0].code, "FWASTE-REF-253");
        fs::write(dir.0.join(path), examples[name]["text"].as_str().unwrap()).unwrap();
    }
    assert_eq!(run("reopen-local-files", &files, 0).result, late.result);

    // A search checks the pins and so does the card, even if the file was replaced between calls.
    let mut local = steps[0].clone();
    let state = local.iter().position(|s| s == "--cards").unwrap();
    let pin = local.iter().position(|s| s == "--cards-pin").unwrap();
    local[state + 1] = "local state_cards.json".into();
    for (step, remove) in [("only-card", pin), ("only-card-pin", state)] {
        let mut half = local.clone();
        half.drain(remove..remove + 2);
        let denied = run(step, &half, 2);
        assert!(denied.result.is_none());
        assert!(!denied.next_actions.is_empty());
    }
    let found = run("verified-search", &local, 0);
    fs::write(dir.0.join(&local[state + 1]), b"changed").unwrap();
    for (step, call) in [
        ("stale-search", &local),
        ("stale-open", &found.next_actions[0].argv),
    ] {
        let mismatch = run(step, call, 8);
        assert_eq!(mismatch.refusals[0].code, "FWASTE-REF-530");
        assert!(mismatch.result.is_none());
        assert!(!mismatch.next_actions.is_empty());
    }
}

#[test]
fn the_tour_separates_an_absent_installation_from_the_reference() {
    let dir = fresh("material recovery");
    let run = |step: &str, args: &[&str], exit| portable(&dir, step, args, exit);
    let page = run("recovery-tour", &["robot-docs", "tour"], 0)
        .result
        .unwrap();
    let steps = page["steps"].as_array().unwrap();
    let reference = ["fwaste", "wastedb", "bundle", "check", "--reference"];
    assert!(steps.iter().any(|s| s["argv"] == json!(reference)));
    let doctor = run("before-extraction", &["doctor"], 8);
    assert_eq!(doctor.refusals[0].code, "FWASTE-REF-205");
    let action = &doctor.refusals[0].next;
    assert_eq!(action, &doctor.next_actions[0]);
    let mut copy: Vec<_> = action.argv[1..].iter().map(String::as_str).collect();
    assert!(copy.contains(&"--reference"));
    let checked = run("reference-check", &copy, 0).result.unwrap();
    assert_eq!(checked["active_root_checked"], false);
    assert!(!dir.0.join("reference data").exists());
    copy.extend(["--out", "reference data"]);
    let installed = run("reference-extract", &copy, 0).result.unwrap();
    assert_eq!(installed["bundle_digest"], checked["bundle_digest"]);
    for (i, step) in steps.iter().enumerate() {
        let argv = json_argv(&step["argv"]);
        let args: Vec<_> = argv[1..].iter().map(String::as_str).collect();
        let env = run(&format!("fresh-step-{i}"), &args, 0);
        if env.verb == "triage" {
            assert_eq!(
                env.result.unwrap()["wastedb"]["bundle_digest"],
                checked["bundle_digest"]
            );
        }
    }
}

fn check_domain_nouns(page: &Value) {
    // Compare to the authored list, not a second copy of the catalog in the test.
    let plan = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md"),
    )
    .unwrap();
    let (_, rows) = plan.split_once("| Group | Nouns |\n|---|---|\n").unwrap();
    let expected: BTreeSet<_> = rows
        .lines()
        .take_while(|r| r.starts_with('|'))
        .flat_map(|row| {
            let (group, terms) = row.trim_matches('|').split_once('|').unwrap();
            terms
                .split(',')
                .map(move |term| (group.trim(), term.trim()))
        })
        .collect();
    assert_eq!(expected.len(), 43);
    let commands: BTreeMap<_, _> = page["nouns"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|family| family["verbs"].as_array().unwrap())
        .map(|verb| (verb["id"].as_str().unwrap(), verb))
        .collect();
    assert_eq!(commands.len(), VERBS.len());
    let concepts = page["domain_nouns"].as_array().unwrap();
    assert_eq!(concepts.len(), expected.len());
    assert_eq!(page["domain_noun_count"], concepts.len());
    let mut actual = BTreeSet::new();
    for concept in concepts {
        let name = concept["name"].as_str().unwrap();
        let group = concept["group"].as_str().unwrap();
        assert!(actual.insert((group, name)), "duplicate {name}");
        for key in ["definition", "units", "support"] {
            assert!(
                !concept[key].as_str().unwrap().trim().is_empty(),
                "{name} {key}"
            );
        }
        let verbs = concept["verbs"].as_array().unwrap();
        assert!(!verbs.is_empty(), "{name}");
        let mut ids = BTreeSet::new();
        for v in verbs {
            let id = v["id"].as_str().unwrap();
            assert!(ids.insert(id), "duplicate {id} under {name}");
            assert_eq!(
                v, commands[id],
                "{name} must retain {id} grammar and availability"
            );
        }
    }
    assert_eq!(actual, expected);
    let term = |name: &str| concepts.iter().find(|v| v["name"] == name).unwrap();
    for unit in ["st/cy", "t/cy"] {
        assert!(term("AUF")["units"].as_str().unwrap().contains(unit));
    }
    assert!(
        term("AUF")["support"]
            .as_str()
            .unwrap()
            .contains("NetApparent")
    );
    assert!(
        term("ShadowPrice")["units"]
            .as_str()
            .unwrap()
            .contains("USD/cy")
    );
    let links = |name: &str, id: &str| {
        term(name)["verbs"]
            .as_array()
            .unwrap()
            .contains(commands[id])
    };
    assert!(links("AUF", "airspace.auf"));
    assert!(links("Site", "site.show"));
    assert!(links("LiftClaim", "lift.ledger"));
    assert_eq!(commands["site.show"]["built"], true);
    assert_eq!(commands["lift.ledger"]["built"], false);
}

#[test]
fn bd_032_all_five_robot_docs_topics_and_embedded_commands_execute_cleanly() {
    let d = fresh("topics");

    // 1. `robot-docs tour` — every step command binds against the grammar AND runs with exit 0!
    let (exit, _, tour_env) =
        run_fwaste("robot-docs-tour", &d.0, &vec_str(&["robot-docs", "tour"]));
    assert_eq!(exit, 0);
    let tour = &tour_env["result"];
    assert_eq!(tour["topic"], "tour");
    assert_eq!(tour["worlds"].as_array().unwrap().len(), 4);
    let steps = tour["steps"].as_array().unwrap();
    assert!(steps.len() >= 6);
    for (idx, step) in steps.iter().enumerate() {
        let argv = json_argv(&step["argv"]);
        verify_argv_binds(&format!("tour step {idx}"), &argv);
        let (c, _, _) = run_fwaste(&format!("tour-step-{idx}"), &d.0, &argv[1..]);
        assert_eq!(c, 0, "tour step {idx} ({argv:?}) must succeed");
    }

    // 2. `robot-docs nouns` — covers EVERY verb in VERBS, zero unclassified action classes, every synopsis parses!
    let (exit, _, nouns_env) =
        run_fwaste("robot-docs-nouns", &d.0, &vec_str(&["robot-docs", "nouns"]));
    assert_eq!(exit, 0);
    let nouns = &nouns_env["result"];
    assert_eq!(nouns["topic"], "nouns");
    assert_eq!(nouns["verb_count"].as_u64(), Some(VERBS.len() as u64));
    assert_eq!(
        nouns["built_verb_count"].as_u64(),
        Some(fwaste_cli::BUILT.len() as u64)
    );
    let mut counted_verbs = 0usize;
    for noun_entry in nouns["nouns"].as_array().unwrap() {
        for v in noun_entry["verbs"].as_array().unwrap() {
            counted_verbs += 1;
            assert_ne!(
                v["class"], "unclassified",
                "verb {} has unclassified action class",
                v["id"]
            );
            assert_ne!(
                v["class_on_commit"], "unclassified",
                "verb {} has unclassified commit action class",
                v["id"]
            );
            let cmd = v["command"].as_str().unwrap();
            grammar::check_reference(cmd)
                .unwrap_or_else(|e| panic!("nouns command {cmd:?} failed check_reference: {e}"));
        }
    }
    assert_eq!(counted_verbs, VERBS.len());
    check_domain_nouns(nouns);

    // 3. `robot-docs units` — every embedded example binds against the grammar AND runs with exit 0!
    let (exit, _, units_env) =
        run_fwaste("robot-docs-units", &d.0, &vec_str(&["robot-docs", "units"]));
    assert_eq!(exit, 0);
    for (idx, ex) in units_env["result"]["examples"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        let argv = json_argv(ex);
        verify_argv_binds(&format!("units example {idx}"), &argv);
        let (c, _, _) = run_fwaste(&format!("units-example-{idx}"), &d.0, &argv[1..]);
        assert_eq!(c, 0, "units example {argv:?} must exit 0");
    }

    // 4. `robot-docs refusals` — runs cleanly and reports registered refusal catalog.
    let (exit, _, ref_env) = run_fwaste(
        "robot-docs-refusals",
        &d.0,
        &vec_str(&["robot-docs", "refusals"]),
    );
    assert_eq!(exit, 0);
    assert!(ref_env["result"]["registered"].as_u64().unwrap() > 80);

    // 5. `robot-docs study` — every embedded drill binds against the grammar AND exits with its declared exit/refusal!
    let (exit, _, study_env) =
        run_fwaste("robot-docs-study", &d.0, &vec_str(&["robot-docs", "study"]));
    assert_eq!(exit, 0);
    let study = &study_env["result"];
    assert_eq!(study["topic"], "study");
    let drills = study["drills"].as_array().unwrap();
    assert!(drills.len() >= 5);
    for drill in drills {
        let name = drill["name"].as_str().unwrap();
        let argv = json_argv(&drill["argv"]);
        verify_argv_binds(&format!("study drill {name}"), &argv);
        let want_exit = drill["expect_exit"].as_i64().unwrap() as i32;
        let (got_exit, env, _) = run_fwaste(&format!("study-drill-{name}"), &d.0, &argv[1..]);
        assert_eq!(got_exit, want_exit, "study drill {name} exit mismatch");
        if let Some(want_ref) = drill.get("expect_refusal").and_then(Value::as_str) {
            assert_eq!(
                env.refusals.first().map(|r| r.code.as_str()),
                Some(want_ref),
                "study drill {name} refusal mismatch"
            );
        }
    }
}
