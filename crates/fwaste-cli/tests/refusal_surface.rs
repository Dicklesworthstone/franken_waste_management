//! BD-014. An unavailable operation can only recommend a listing under the same caller.
#[path = "support/cli_step.rs"]
mod cli_step;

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

    fn call(&self, step: &str, args: &[&str]) -> (i32, Envelope) {
        let started = Instant::now();
        let out = Command::new(env!("CARGO_BIN_EXE_fwaste"))
            .args(args)
            .current_dir(&self.0)
            .output()
            .unwrap();
        let id = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".to_string());
        let (code, envelope, _, _) =
            cli_step::checked("GATE-CORE-02", "BD-014", step, args, &id, started, &out);
        assert_eq!(envelope.principal.as_deref(), Some(PRINCIPAL));
        assert_eq!(envelope.as_of, CUT);
        assert_eq!(envelope.world, World::Shadow);
        assert!(envelope.receipts.is_empty());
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
        expires_at_secs: i64::MAX,
        granted_by: "charter-owner".into(),
        policy_id: "policy-list".into(),
        policy_quarantined: false,
    }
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
