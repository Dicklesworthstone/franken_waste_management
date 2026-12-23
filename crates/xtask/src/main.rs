//! `cargo xtask <task>`: FrankenWaste workspace tasks.
//!
//! Exit codes follow the plan's convention (§44): 0 pass, 2 usage, 3 refused by rule, 5 missing input.
#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;
use xtask::agents_md::{self, Failure};
use xtask::allowlist::{self, Milestone};

const USAGE: &str = "usage: cargo xtask check-allowlist [--root DIR] [--milestone M] [--exposed-verbs FILE]
       cargo xtask check-agents-md [--root DIR] [--list] [--checkout DIR] [--timeout-secs N]
       cargo xtask check-envelopes PATH...
       cargo xtask check-safety-policy [--root DIR]
       cargo xtask check-stack-lock [--root DIR]
  cargo xtask check-stack-use [--root DIR] [--record DIR --trust FILE --candidate DIGEST]

  check-allowlist   refuse a crate, closure, dependency or verb not allowed at the current milestone
                    (registries/scope.toml; ADR-SCOPE-04; GATE-SCOPE-01). Prints one JSON report on stdout.
    --root DIR          repository root (default: nearest ancestor holding registries/scope.toml)
    --milestone M       check as of milestone M instead of scope.toml's (Week1, M0, M1, M1.5, M2, M3, M4)
    --exposed-verbs F   verbs the CLI exposes, one id per line; each must be registered for the milestone in
                        registries/verbs.toml (FWASTE-REF-535)

  check-agents-md   run every command in the `sh check` blocks of AGENTS.md and README.md on a clean clone of
                    HEAD (BD-010a). Prints one ADR-VER-04 JSON line per command on stdout.
    --root DIR          repository root (default: nearest ancestor holding AGENTS.md)
    --list              print the commands as JSON and run nothing
    --checkout DIR      run in this prepared clean checkout instead of cloning HEAD
    --timeout-secs N    per-command limit (default 3600); on timeout only the command's own process group is
                        signalled

  check-envelopes   GATE-CLAIM-01: every FMT-ENV-1 envelope under PATH (.json: one envelope; .jsonl: one per
                    line; directories are walked) has no bare number, and every claim in its result carries its
                    basis, evidence class and knowledge state (BD-013). Prints one JSON report on stdout. Finding no
                    envelope at all is missing input, never a pass.

  check-safety-policy  ADR-SUB-07 (GATE-SUB-SAFE-01): every crate of each admitted closure inherits
                    unsafe_code = \"forbid\"; no .github/workflows file exists; every natively built package
                    and each Consume substrate's unsafe boundary has a row in registries/boundaries.toml,
                    and every row names its reviewer (BD-009). Prints one JSON report on stdout; exit 0 only
                    when there is no finding.
    --root DIR          repository root (default: nearest ancestor holding registries/scope.toml)

  check-stack-lock  ADR-SUB-06 (GATE-SUB-QUAL-01's structural arm): each admitted Consume pin has a row in
                    franken-stack.lock whose version, Cargo.lock checksum, published commit, features,
                    consumer command and expiry match what the build consumes (BD-009). Qualification needs a
                    gate-runner record, which this check cannot see: it reports `unproven` and exits 3 until
                    then. Prints one JSON report on stdout.
    --root DIR          repository root (default: nearest ancestor holding registries/scope.toml)

  check-stack-use   ADR-SUB-03 (GATE-SUB-ADMIT-01): is asupersync admitted? Checks one package id per closure at
                    the pinned version with fwaste-runtime its only user, and a non-test call site a product
                    binary reaches. Without a selected record four conditions stay unproven (BD-017).
                    Prints one JSON report on stdout; exit 0 only when all six pass.
    --root DIR          repository root (default: nearest ancestor holding registries/scope.toml)
    --record DIR        signed e2e:bd-017-admit record and log, outside the clean checkout
    --trust FILE        independent gate trust policy
    --candidate DIGEST  plan_digest approved before the run

exit: 0 pass, 2 usage, 3 violations (refused by rule), 5 missing input, 8 a checked command failed";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("check-allowlist") => check_allowlist(&args[1..]),
        Some("check-agents-md") => check_agents_md(&args[1..]),
        Some("check-envelopes") => check_envelopes(&args[1..]),
        Some("check-safety-policy") => check_safety_policy(&args[1..]),
        Some("check-stack-lock") => check_stack_lock(&args[1..]),
        Some("check-stack-use") => check_stack_use(&args[1..]),
        Some("-h" | "--help" | "help") => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        _ => usage("expected a task"),
    }
}

fn usage(msg: &str) -> ExitCode {
    eprintln!("xtask: {msg}\n\n{USAGE}");
    ExitCode::from(2)
}

fn check_safety_policy(args: &[String]) -> ExitCode {
    let root = match args {
        [] => std::env::current_dir()
            .ok()
            .and_then(|d| allowlist::find_root(&d)),
        [flag, dir] if flag == "--root" => Some(PathBuf::from(dir)),
        _ => return usage("check-safety-policy takes only --root DIR"),
    };
    let Some(root) = root else {
        eprintln!(
            "xtask: check-safety-policy: no registries/scope.toml above the current directory"
        );
        return ExitCode::from(5);
    };
    match xtask::safety::check(&root) {
        Ok(report) => {
            println!(
                "{}",
                serde_json::to_string(&report).expect("the report serializes")
            );
            if report.pass {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(3)
            }
        }
        Err(e) => {
            eprintln!("xtask: check-safety-policy: {e}");
            ExitCode::from(5)
        }
    }
}

fn check_stack_lock(args: &[String]) -> ExitCode {
    let root = match args {
        [] => std::env::current_dir()
            .ok()
            .and_then(|d| allowlist::find_root(&d)),
        [flag, dir] if flag == "--root" => Some(PathBuf::from(dir)),
        _ => return usage("check-stack-lock takes only --root DIR"),
    };
    let Some(root) = root else {
        eprintln!("xtask: check-stack-lock: no registries/scope.toml above the current directory");
        return ExitCode::from(5);
    };
    match xtask::stack_lock::check(&root) {
        Ok(report) => {
            println!(
                "{}",
                serde_json::to_string(&report).expect("the report serializes")
            );
            if report.qualified {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(3)
            }
        }
        Err(e) => {
            eprintln!("xtask: check-stack-lock: {e}");
            ExitCode::from(5)
        }
    }
}

fn check_stack_use(args: &[String]) -> ExitCode {
    let mut opts = std::collections::BTreeMap::new();
    for pair in args.chunks(2) {
        let [flag, value] = pair else {
            return usage("check-stack-use needs a value for each option");
        };
        if !matches!(
            flag.as_str(),
            "--root" | "--record" | "--trust" | "--candidate"
        ) || value.is_empty()
            || opts.insert(flag.as_str(), value.as_str()).is_some()
        {
            return usage("unknown, empty or duplicate check-stack-use option");
        }
    }
    let root = opts.get("--root").map(PathBuf::from).or_else(|| {
        std::env::current_dir()
            .ok()
            .and_then(|d| allowlist::find_root(&d))
    });
    let Some(root) = root else {
        eprintln!("xtask: check-stack-use: no registries/scope.toml above the current directory");
        return ExitCode::from(5);
    };
    let result = match (
        opts.get("--record"),
        opts.get("--trust"),
        opts.get("--candidate"),
    ) {
        (None, None, None) => xtask::stack_use::check(&root),
        (Some(dir), Some(policy), Some(approved)) => {
            let bytes = match std::fs::read(policy) {
                Ok(bytes) => bytes,
                Err(e) => {
                    eprintln!("xtask: --trust {policy}: {e}");
                    return ExitCode::from(5);
                }
            };
            let trust = match fwaste_verify::gates::Trust::parse(&bytes) {
                Ok(t) => t,
                Err(e) => return usage(&format!("invalid --trust: {e}")),
            };
            match xtask::stack_use::check_record(&root, std::path::Path::new(dir), &trust, approved)
            {
                Ok(report) => Ok(report),
                Err(e) => {
                    let (env, code) = fwaste_verify::envelope_with(
                        "xtask.check-stack-use",
                        Err(&e),
                        &fwaste_verify::utc_now(),
                    );
                    println!(
                        "{}",
                        serde_json::to_string(&env).expect("the check envelope serializes")
                    );
                    return ExitCode::from(code as u8);
                }
            }
        }
        _ => return usage("supply --record, --trust and --candidate together"),
    };
    match result {
        Ok(report) => {
            println!(
                "{}",
                serde_json::to_string(&report).expect("the report serializes")
            );
            if report.admitted {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(3)
            }
        }
        Err(e) => {
            eprintln!("xtask: check-stack-use: {e}");
            ExitCode::from(5)
        }
    }
}

fn check_envelopes(args: &[String]) -> ExitCode {
    if args.is_empty() {
        return usage("check-envelopes needs at least one PATH");
    }
    if let Some(flag) = args.iter().find(|a| a.starts_with('-')) {
        return usage(&format!("unknown argument {flag:?}"));
    }
    let paths: Vec<PathBuf> = args.iter().map(PathBuf::from).collect();
    let report = match xtask::envelopes::check_paths(&paths) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("xtask: check-envelopes: {e}");
            return ExitCode::from(5);
        }
    };
    println!(
        "{}",
        serde_json::json!({
            "files": report.files,
            "envelopes": report.envelopes,
            "violations": report.violations,
        })
    );
    if report.violations.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(3)
    }
}

fn check_allowlist(args: &[String]) -> ExitCode {
    let mut root: Option<PathBuf> = None;
    let mut milestone: Option<Milestone> = None;
    let mut exposed: Option<PathBuf> = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = |flag: &str| {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        let r = match a.as_str() {
            "--root" => value("--root").map(|v| root = Some(PathBuf::from(v))),
            "--exposed-verbs" => value("--exposed-verbs").map(|v| exposed = Some(PathBuf::from(v))),
            "--milestone" => value("--milestone").and_then(|v| {
                Milestone::parse(&v)
                    .map(|m| milestone = Some(m))
                    .ok_or_else(|| format!("unknown milestone {v:?}"))
            }),
            other => Err(format!("unknown argument {other:?}")),
        };
        if let Err(e) = r {
            return usage(&e);
        }
    }

    let root = match root.or_else(|| {
        std::env::current_dir()
            .ok()
            .and_then(|d| allowlist::find_root(&d))
    }) {
        Some(r) => r,
        None => {
            eprintln!(
                "xtask: no registries/scope.toml in this directory or any parent; pass --root"
            );
            return ExitCode::from(5);
        }
    };
    let scope_path = root.join("registries/scope.toml");
    let text = match std::fs::read_to_string(&scope_path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("xtask: {}: {e}", scope_path.display());
            return ExitCode::from(5);
        }
    };
    let scope = match allowlist::Scope::parse(&text) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("xtask: invalid allowlist: {e}");
            return ExitCode::from(2);
        }
    };
    let inputs = match allowlist::gather(&scope, &root, exposed.as_deref()) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("xtask: cannot read the workspace: {e}");
            return ExitCode::from(5);
        }
    };
    let milestone = milestone.unwrap_or(scope.milestone);
    let report = allowlist::check(&scope, &inputs, milestone);

    match serde_json::to_string(&report) {
        Ok(json) => println!("{json}"),
        Err(e) => {
            eprintln!("xtask: cannot serialize the report: {e}");
            return ExitCode::from(5);
        }
    }
    for c in &report.closures {
        let cap = c.cap.map(|m| format!(", cap {m}")).unwrap_or_default();
        if c.present {
            eprintln!(
                "  {:<7} {} counted{cap}: {}",
                c.name,
                c.counted,
                c.members.join(", ")
            );
        } else {
            eprintln!("  {:<7} absent{cap}", c.name);
        }
    }
    for x in &report.violations {
        let tag = x
            .refusal
            .or(x.kill)
            .map(|t| format!(" [{t}]"))
            .unwrap_or_default();
        eprintln!(
            "  VIOLATION {}{tag}: {}\n    next: {}",
            x.rule, x.detail, x.next
        );
    }
    eprintln!(
        "check-allowlist {milestone}: {} violation(s){}",
        report.violations.len(),
        report
            .kill
            .map(|k| format!("; {k} trigger met"))
            .unwrap_or_default()
    );
    if report.ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(3)
    }
}

fn check_agents_md(args: &[String]) -> ExitCode {
    let mut root: Option<PathBuf> = None;
    let mut checkout: Option<PathBuf> = None;
    let mut list = false;
    let mut timeout = Duration::from_secs(3600);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = |flag: &str| {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        let r = match a.as_str() {
            "--root" => value("--root").map(|v| root = Some(PathBuf::from(v))),
            "--checkout" => value("--checkout").map(|v| checkout = Some(PathBuf::from(v))),
            "--list" => {
                list = true;
                Ok(())
            }
            "--timeout-secs" => value("--timeout-secs").and_then(|v| {
                v.parse::<u64>()
                    .ok()
                    .filter(|s| *s > 0)
                    .map(|s| timeout = Duration::from_secs(s))
                    .ok_or_else(|| format!("--timeout-secs needs a positive integer, got {v:?}"))
            }),
            other => Err(format!("unknown argument {other:?}")),
        };
        if let Err(e) = r {
            return usage(&e);
        }
    }
    let found = std::env::current_dir().ok().and_then(|d| {
        d.ancestors()
            .find(|a| a.join("AGENTS.md").is_file())
            .map(PathBuf::from)
    });
    let Some(root) = root.or(found) else {
        eprintln!("xtask: no AGENTS.md in this directory or any parent; pass --root");
        return ExitCode::from(5);
    };
    let fail = |f: Failure| match f {
        Failure::Usage(m) => {
            eprintln!("xtask: {m}");
            ExitCode::from(2)
        }
        Failure::Missing(m) => {
            eprintln!("xtask: {m}");
            ExitCode::from(5)
        }
    };

    // The commands come from the checkout that runs them, so a clean run checks the committed files.
    let (dir, revision, _guard) = match checkout {
        Some(d) => (d, "unknown (prepared checkout)".to_string(), None),
        None if list => (root.clone(), "working tree".to_string(), None),
        None => match agents_md::clean_checkout(&root) {
            Ok(co) => (co.dir.clone(), co.revision.clone(), Some(co)),
            Err(f) => return fail(f),
        },
    };
    let commands = match agents_md::collect(&dir) {
        Ok(c) => c,
        Err(f) => return fail(f),
    };
    if list {
        println!(
            "{}",
            serde_json::json!({ "check": "agents-md", "commands": commands })
        );
        return ExitCode::SUCCESS;
    }

    let run_id = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".to_string());
    let logs = dir.join("target").join("check-agents-md");
    if let Err(e) = std::fs::create_dir_all(&logs) {
        eprintln!("xtask: {}: {e}", logs.display());
        return ExitCode::from(5);
    }
    eprintln!(
        "check-agents-md: {} command(s) on {} at {revision}",
        commands.len(),
        dir.display()
    );
    let mut failed = 0;
    for (i, c) in commands.iter().enumerate() {
        eprintln!(
            "  [{}/{}] {}:{}  {}",
            i + 1,
            commands.len(),
            c.file,
            c.line,
            c.command
        );
        let result = match agents_md::run_one(
            &c.command,
            &dir,
            timeout,
            &logs.join(format!("step-{i}.log")),
        ) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("xtask: cannot run {:?}: {e}", c.command);
                return ExitCode::from(5);
            }
        };
        println!("{}", agents_md::log_line(&run_id, &revision, c, &result));
        if result.exit_code != 0 {
            failed += 1;
            let text = String::from_utf8_lossy(&result.output);
            let tail: Vec<&str> = text.lines().rev().take(20).collect();
            eprintln!(
                "  FAILED (exit {}{}); last output:\n{}\n    next: fix the command at {}:{} or what it checks",
                result.exit_code,
                if result.timed_out { ", timed out" } else { "" },
                tail.into_iter()
                    .rev()
                    .map(|l| format!("    | {l}"))
                    .collect::<Vec<_>>()
                    .join("\n"),
                c.file,
                c.line
            );
        }
    }
    eprintln!(
        "check-agents-md: {failed} of {} command(s) failed",
        commands.len()
    );
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(8)
    }
}
