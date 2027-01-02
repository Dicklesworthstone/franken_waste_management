//! BD-014. Recovery before and after binding must respect the original caller.
#[path = "support/cli_step.rs"]
mod cli_step;

use fwaste_cli::BUILT;
use fwaste_cli::verbs::VERBS;
use fwaste_core::authz::{DeskKind, Mandate};
use fwaste_wire::envelope::{Envelope, NextActionKind, World};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const CUT: &str = "2026-01-01T00:00:00Z";
const PRINCIPAL: &str = "--commit";
const GRANT: &str = "--help";
const LIST: &str = "robot-docs.verb.list";

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let n = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("bd014-{}-{n}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    fn run(&self, step: &str, args: &[&str]) -> (i32, Envelope) {
        let started = Instant::now();
        let out = Command::new(env!("CARGO_BIN_EXE_fwaste"))
            .args(args)
            .current_dir(&self.0)
            .output()
            .unwrap();
        let id = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".to_string());
        let (code, envelope, _, _) =
            cli_step::checked("GATE-CORE-02", "BD-014", step, args, &id, started, &out);
        assert!(envelope.receipts.is_empty());
        (code, envelope)
    }

    fn call(&self, step: &str, args: &[&str]) -> (i32, Envelope) {
        let (code, envelope) = self.run(step, args);
        assert_eq!(envelope.principal.as_deref(), Some(PRINCIPAL));
        assert_eq!(envelope.as_of, CUT);
        assert_eq!(envelope.world, World::Shadow);
        (code, envelope)
    }

    fn propose(&self, step: &str, attach: bool) -> Envelope {
        let mut args = vec!["--world", "shadow", "--principal=--commit", "--as-of", CUT];
        if attach {
            args.push("--mandate=--help");
        }
        args.extend(["gym", "baselines", "--json"]);
        let (code, env) = self.call(step, &args);
        assert_eq!(code, 2);
        assert_eq!(env.verb, "gym.baselines");
        assert!(env.result.is_none() && env.mandate.is_none());
        assert_eq!(env.refusals.len(), 1);
        assert_eq!(env.refusals[0].code, "FWASTE-REF-535");
        assert_eq!(env.next_actions, [env.refusals[0].next.clone()]);
        env
    }

    fn write(&self, grant: &Mandate) {
        fs::write(self.0.join(GRANT), serde_json::to_vec(grant).unwrap()).unwrap();
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn authorization() -> Mandate {
    Mandate {
        id: "test-list-only".into(),
        desk: DeskKind::SpecialWaste,
        world: World::Shadow,
        principal: PRINCIPAL.into(),
        allowed_verbs: vec![LIST.into()],
        exposure_limits: vec![],
        expires_at_secs: fwaste_wire::canonical::MAX_SAFE_INT,
        granted_by: "charter-owner".into(),
        policy_id: "policy-list".into(),
        policy_quarantined: false,
    }
}

const CALLER: [&str; 6] = [
    "--world",
    "shadow",
    "--principal=--commit",
    "--mandate=--help",
    "--as-of",
    CUT,
];

#[test]
fn a_spelling_hint_and_a_listing_need_separate_authority() {
    let d = Scratch::new();
    let mut grant = authorization();
    let typo = [CALLER.as_slice(), &["gate", "stats"]].concat();
    for (name, allowed, target) in [
        ("list-only", LIST, vec!["robot-docs", "verb", "list"]),
        ("status-only", "gate.status", vec!["gate", "status"]),
    ] {
        grant.allowed_verbs = vec![allowed.into()];
        d.write(&grant);
        let (code, env) = d.call(name, &typo);
        assert_eq!(code, 2);
        let commands: Vec<_> = env
            .next_actions
            .iter()
            .filter(|n| n.kind == NextActionKind::Cmd)
            .collect();
        assert_eq!(commands.len(), 1);
        let mut expected = vec!["fwaste"];
        expected.extend_from_slice(&CALLER[..4]);
        expected.extend(target);
        expected.extend_from_slice(&CALLER[4..]);
        assert_eq!(commands[0].argv, expected);
        let (code, read) = d.call(&format!("follow-{name}"), &expected[1..]);
        assert_eq!(code, 0);
        assert_eq!(read.verb, allowed);
        assert_eq!(read.mandate.as_deref(), Some(grant.id.as_str()));
    }
    grant.policy_quarantined = true;
    d.write(&grant);
    let (code, held) = d.call("typo-held", &typo);
    assert_eq!(code, 2);
    assert!(held.next_actions.iter().all(|n| n.argv.is_empty()));
    assert!(
        held.next_actions
            .iter()
            .any(|n| n.why.contains("independent rerun"))
    );
    for (name, bad) in [
        ("repeated-world", "--world=sim"),
        ("repeated-grant", "--mandate=other"),
        ("repeated-principal", "--principal=other"),
    ] {
        let (code, invalid) = d.run(name, &[typo.as_slice(), &[bad]].concat());
        assert_eq!(code, 2);
        assert!(invalid.next_actions.iter().all(|n| n.argv.is_empty()));
    }
}

/// Every registered verb is denied once, and every later one names the milestone listing it may still read.
/// `tests/e2e/gate-surf-01/census.sh` counts these refusals beside the calls that worked.
#[test]
fn every_registered_verb_refuses_and_every_offered_listing_runs() {
    let scratch = Scratch::new();
    let run = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local-bd014".into());
    let out = Command::new("timeout")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .env("FWASTE_E2E_RUN_ID", &run)
        .env("CARGO_TARGET_TMPDIR", &scratch.0)
        .args(["-k", "10", "600", "python3", "-I", "-B"])
        .arg("tests/e2e/gate-core-02/verbs.py")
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
    // The schema read, one denial per verb, and two more calls for each verb of a later milestone.
    let later = VERBS.iter().filter(|v| !BUILT.contains(&v.id)).count();
    let steps = 1 + VERBS.len() + 2 * later;
    assert_eq!(fwaste_verify::e2e::check_steps(&log, &run), Ok(steps));
}

#[test]
fn corrections_preserve_evidence_names_and_never_repeat_a_commit() {
    let d = Scratch::new();
    let (code, env) = d.run(
        "same-name",
        &["claim", "shw", "shw", "--store", "shw", "--as-of", CUT],
    );
    assert_eq!(code, 2);
    assert_eq!(
        env.next_actions[1].argv,
        [
            "fwaste", "claim", "show", "shw", "--store", "shw", "--as-of", CUT
        ]
    );
    let (code, env) = d.run(
        "commit-typo",
        &[
            "quote",
            "specal",
            "--profile",
            "fwaste:example/e124",
            "--commit",
            "ignored",
        ],
    );
    assert_eq!(code, 2);
    let preview = &env.next_actions[1].argv;
    assert_eq!(
        preview,
        &[
            "fwaste",
            "quote",
            "special",
            "--profile",
            "fwaste:example/e124",
            "--plan"
        ]
    );
    let args: Vec<_> = preview[1..].iter().map(String::as_str).collect();
    let (code, quote) = d.run("follow-quote-preview", &args);
    assert_eq!(code, 0);
    assert_eq!(quote.verb, "quote.special");
    let typo = ["quote", "specal", "--profile", "fwaste:example/e124"];
    let (code, replay) = d.run(
        "replay-preview",
        &[&["--world", "replay"][..], &typo].concat(),
    );
    assert_eq!(code, 2);
    assert!(replay.next_actions[1].argv.is_empty());
    assert!(replay.next_actions[1].why.contains("disallows"));
    let (code, forbidden) = d.run(
        "no-prepare-in-replay",
        &[
            "--world",
            "replay",
            "quote",
            "special",
            "--profile",
            "fwaste:example/e124",
            "--plan",
        ],
    );
    assert_eq!(code, 7);
    assert_eq!(forbidden.refusals[0].code, "FWASTE-REF-300");
    let (code, env) = d.run(
        "held-export-cut",
        &[
            "receipt",
            "exprt",
            "run",
            "--out",
            "destination",
            "--as-of",
            CUT,
        ],
    );
    assert_eq!(code, 2);
    assert!(env.next_actions[1].argv.is_empty());
    assert!(env.next_actions[1].why.contains("--as-of"));
    assert_eq!(fs::read_dir(&d.0).unwrap().count(), 0);
    d.write(&authorization());
    let (code, limited) = d.call("no-quote-authority", &[CALLER.as_slice(), &typo].concat());
    assert_eq!(code, 2);
    assert!(limited.next_actions[1].argv.is_empty());
    assert!(limited.next_actions[1].why.contains("quote.special"));
}

#[test]
fn documentation_recovery_uses_the_bound_grant() {
    let d = Scratch::new();
    let grant = Mandate {
        allowed_verbs: vec![
            "robot-docs".into(),
            "robot-docs.schema".into(),
            "gate.status".into(),
        ],
        ..authorization()
    };
    d.write(&grant);
    for (name, words, exit, allowed) in [
        ("docs", vec!["robot-docs"], 0, "robot-docs.schema"),
        (
            "fix-schema",
            vec!["robot-docs", "schema", "--verb", "gate.stats"],
            2,
            "robot-docs.schema",
        ),
        (
            "no-trust",
            vec!["gate", "status", "--records", "records"],
            2,
            "gate.status",
        ),
    ] {
        let (code, env) = d.call(name, &[CALLER.as_slice(), &words].concat());
        assert_eq!(code, exit);
        let mut commands = env
            .next_actions
            .iter()
            .filter(|n| n.kind == NextActionKind::Cmd);
        let argv = &commands.next().expect("one authorized suggestion").argv;
        assert!(commands.next().is_none());
        let args: Vec<_> = argv[1..].iter().map(String::as_str).collect();
        let (code, read) = d.call(&format!("follow-{name}"), &args);
        assert_eq!(code, 0);
        assert_eq!(read.verb, allowed);
        assert_eq!(read.mandate.as_deref(), Some(grant.id.as_str()));
    }
}

#[test]
fn a_density_refusal_offers_the_units_guide_only_under_the_callers_grant() {
    let d = Scratch::new();
    let grant = Mandate {
        allowed_verbs: vec!["units.convert".into()],
        ..authorization()
    };
    let convert = ["units", "convert", "--from", "10 t", "--to", "cy loose"];
    let ask = |step: &str, grant: &Mandate| {
        d.write(grant);
        let (code, env) = d.call(step, &[CALLER.as_slice(), &convert].concat());
        assert_eq!(code, 3);
        assert_eq!(env.verb, "units.convert");
        assert_eq!(env.mandate.as_deref(), Some(grant.id.as_str()));
        assert!(env.result.is_none());
        assert_eq!(env.refusals.len(), 1);
        assert_eq!(env.refusals[0].code, "FWASTE-REF-906");
        assert_eq!(env.next_actions, [env.refusals[0].next.clone()]);
        env.refusals[0].next.clone()
    };
    let denied = ask("density-conversion-only", &grant);
    assert_eq!(denied.kind, NextActionKind::Human);
    assert!(denied.argv.is_empty());
    assert!(denied.why.contains("robot-docs.units"));

    let mut with_guide = grant.clone();
    with_guide.allowed_verbs.push("robot-docs.units".into());
    let guide = ask("density-with-guide", &with_guide);
    assert_eq!(guide.kind, NextActionKind::Cmd);
    let args: Vec<_> = guide.argv[1..].iter().map(String::as_str).collect();
    assert_eq!(guide.argv[0], "fwaste");
    let (code, read) = d.call("density-guide", &args);
    assert_eq!(code, 0);
    assert_eq!(read.verb, "robot-docs.units");
    assert_eq!(read.mandate.as_deref(), Some(grant.id.as_str()));

    d.write(&grant);
    let (code, withdrawn) = d.call("density-withdrawn", &args);
    assert_eq!(code, 7);
    assert_eq!(withdrawn.refusals[0].code, "FWASTE-REF-301");
    assert!(withdrawn.result.is_none());
}

#[test]
fn the_exact_listing_keeps_its_principal_world_grant_and_cut() {
    let d = Scratch::new();
    let mut grant = authorization();
    d.write(&grant);
    for (attached, name) in [(false, "identified"), (true, "scoped")] {
        let env = d.propose(&format!("propose-{name}"), attached);
        let action = &env.refusals[0].next;
        assert_eq!(action.kind, NextActionKind::Cmd);
        let mut expected = vec!["fwaste", "--world", "shadow", "--principal=--commit"];
        if attached {
            expected.push("--mandate=--help");
        }
        expected.extend([
            "robot-docs",
            "verb",
            "list",
            "--milestone",
            fwaste_cli::verbs::MILESTONE,
            "--as-of",
            CUT,
        ]);
        assert_eq!(action.argv, expected);
        let follow: Vec<&str> = action.argv[1..].iter().map(String::as_str).collect();
        let (code, listed) = d.call(&format!("follow-{name}"), &follow);
        assert_eq!(code, 0);
        assert_eq!(listed.verb, LIST);
        assert_eq!(
            listed.mandate.as_deref(),
            attached.then_some(grant.id.as_str())
        );
        let verbs = &listed.result.unwrap()["verbs"];
        assert!(
            verbs
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v["id"] == LIST && v["built"] == true)
        );
        assert!(
            !verbs
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v["id"] == "gym.baselines")
        );
        if attached {
            // A suggested command is never itself a grant.
            grant.policy_quarantined = true;
            d.write(&grant);
            let (code, denied) = d.call("quarantine-after-proposal", &follow);
            assert_eq!(code, 7);
            assert_eq!(denied.refusals[0].code, "FWASTE-REF-306");
        }
    }
    assert_eq!(fs::read_dir(&d.0).unwrap().count(), 1);
}

#[test]
fn an_unusable_grant_never_turns_into_an_anonymous_command() {
    let d = Scratch::new();
    let withheld = |name, hint: &str| {
        let env = d.propose(name, true);
        let action = &env.next_actions[0];
        assert_eq!(action.kind, NextActionKind::Human);
        assert!(
            action.argv.is_empty() && action.why.contains(hint),
            "{action:?}"
        );
    };
    withheld("no-file", "Charter");
    fs::write(d.0.join(GRANT), b"{}").unwrap();
    withheld("invalid-file", "Charter");
    for (name, grant, hint) in [
        // A syntactically valid i64 can still fail strict JSON before
        // authorization. Never downgrade it to a public read.
        (
            "outside-wire-range",
            Mandate {
                expires_at_secs: i64::MAX,
                ..authorization()
            },
            "Charter",
        ),
        (
            "narrow",
            Mandate {
                allowed_verbs: vec!["airspace.auf".into()],
                ..authorization()
            },
            LIST,
        ),
        (
            "quarantined",
            Mandate {
                policy_quarantined: true,
                ..authorization()
            },
            "independent rerun",
        ),
        (
            "expired",
            Mandate {
                expires_at_secs: 1_767_225_601,
                ..authorization()
            },
            "expired",
        ),
        (
            "wrong-world",
            Mandate {
                world: World::Sim,
                ..authorization()
            },
            LIST,
        ),
        (
            "wrong-caller",
            Mandate {
                principal: "other".into(),
                ..authorization()
            },
            LIST,
        ),
        (
            "self-grant",
            Mandate {
                granted_by: PRINCIPAL.into(),
                ..authorization()
            },
            LIST,
        ),
    ] {
        d.write(&grant);
        withheld(name, hint);
    }
    assert_eq!(fs::read_dir(&d.0).unwrap().count(), 1);
}
