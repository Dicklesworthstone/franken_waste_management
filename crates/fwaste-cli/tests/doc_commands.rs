//! GATE-SURF-01, parse arm (BD-030): every `fwaste …` command in the plan, README.md, AGENTS.md, docs/, the
//! refusal registry's next actions and the e2e scripts under tests/e2e/ parses against `registries/verbs.toml`. Zero
//! failures, so no synonym survives.

#[path = "support/doc_shell.rs"]
mod doc_shell;
use fwaste_cli::grammar::{ParseError, check_reference};
use fwaste_core::registry::{NextDef, REFUSALS};
use serde_json::json;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn is_command(s: &str) -> bool {
    s == "fwaste"
        || s.strip_prefix("fwaste")
            .is_some_and(|r| r.starts_with(char::is_whitespace))
}

/// Every `fwaste …` command in a markdown text, with its line: inline code spans outside fenced blocks (a span may
/// run over lines); inside them, quoted strings and lines that start with the command.
fn commands(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut prose = String::new();
    let mut fenced = false;
    for (n, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            prose.push('\n');
            continue;
        }
        if fenced {
            code_line(n + 1, line, &mut out);
            prose.push('\n');
            continue;
        }
        prose.push_str(line);
        prose.push('\n');
    }
    let b = prose.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'`' {
            i += 1;
            continue;
        }
        let run = b[i..].iter().take_while(|c| **c == b'`').count();
        let open = i + run;
        let fence = "`".repeat(run);
        let Some(len) = prose[open..].find(&fence) else {
            break;
        };
        let span = prose[open..open + len].trim();
        let words = span.split_whitespace().collect::<Vec<_>>().join(" ");
        if is_command(&words) {
            out.push((prose[..i].matches('\n').count() + 1, words));
        }
        i = open + len + run;
    }
    out
}

/// The commands in one line of code: the line itself when it starts with the command (after a `$ ` prompt), and
/// every double-quoted string that is one.
fn code_line(n: usize, line: &str, out: &mut Vec<(usize, String)>) {
    let t = line.trim_start().trim_start_matches("$ ");
    if is_command(t) {
        out.push((n, t.trim().to_string()));
    }
    let mut rest = line;
    while let Some(i) = rest.find("\"fwaste") {
        let after = &rest[i + 1..];
        let end = after.find('"').unwrap_or(after.len());
        if is_command(&after[..end]) {
            out.push((n, after[..end].to_string()));
        }
        rest = &after[end..];
    }
}

/// Every `fwaste …` command in an e2e script: each line read as code, and inline code spans (the scripts' comments
/// quote commands that way).
fn script_commands(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        code_line(n + 1, line, &mut out);
    }
    out.extend(commands(text));
    out
}

/// Every shell, JavaScript and Python file under tests/e2e/.
fn e2e_scripts() -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut dirs = vec![root().join("tests/e2e")];
    while let Some(d) = dirs.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if p
                .extension()
                .is_some_and(|x| x == "sh" || x == "js" || x == "py")
            {
                files.push(p);
            }
        }
    }
    files.sort();
    files
}

fn markdown_files() -> Vec<PathBuf> {
    let mut files = vec![
        root().join("COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md"),
        root().join("README.md"),
        root().join("AGENTS.md"),
    ];
    let mut dirs = vec![root().join("docs")];
    while let Some(d) = dirs.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| x == "md") {
                files.push(p);
            }
        }
    }
    files.sort();
    files
}

fn rel(p: &Path) -> String {
    p.strip_prefix(root()).unwrap_or(p).display().to_string()
}

#[test]
fn every_fwaste_command_in_the_docs_and_refusals_parses() {
    let mut checked = 0;
    let mut distinct = std::collections::BTreeSet::new();
    let mut failures = Vec::new();
    let files = markdown_files();
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        for (line, cmd) in commands(&text) {
            checked += 1;
            distinct.insert(cmd.clone());
            if let Err(e) = doc_shell::check(&text, line, &cmd) {
                failures.push(format!("{}:{line}: {e}", rel(f)));
            }
        }
    }
    let scripts = e2e_scripts();
    let mut script_checked = 0;
    for f in &scripts {
        let text = std::fs::read_to_string(f).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        for (line, cmd) in script_commands(&text) {
            script_checked += 1;
            distinct.insert(cmd.clone());
            if let Err(e) = doc_shell::check(&text, line, &cmd) {
                failures.push(format!("{}:{line}: {e}", rel(f)));
            }
        }
    }
    let mut refusal_actions = 0;
    for r in REFUSALS {
        if let NextDef::Cmd { argv, .. } = r.next
            && argv[0] == "fwaste"
        {
            refusal_actions += 1;
            let cmd = argv.join(" ");
            distinct.insert(cmd.clone());
            if let Err(e) = check_reference(&cmd) {
                failures.push(format!("FWASTE-REF-{}: {e}", r.code));
            }
        }
    }
    println!(
        "{}",
        json!({
            "check": "gate-surf-01-parse",
            "files": files.iter().map(|f| rel(f)).collect::<Vec<_>>(),
            "doc_commands": checked,
            "e2e_scripts": scripts.len(),
            "e2e_script_commands": script_checked,
            "refusal_next_actions": refusal_actions,
            "distinct": distinct.len(),
            "failures": failures,
        })
    );
    assert!(
        checked > 300 && refusal_actions > 50 && scripts.len() > 10,
        "too little scanned: {checked} doc commands, {refusal_actions} refusal actions, {} e2e scripts",
        scripts.len()
    );
    assert!(
        failures.is_empty(),
        "{} command(s) do not parse:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn every_command_in_the_quote_and_authorization_suites_resolves() {
    let output = std::process::Command::new("timeout")
        .current_dir(root())
        .args([
            "-k",
            "10",
            "20",
            "python3",
            "-I",
            "-B",
            "tests/e2e/quote_steps.py",
            "--calls",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let calls: Vec<(String, Vec<String>)> = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(calls.len(), 33 + 22);
    for (step, argv) in calls {
        let actual = doc_shell::bind(&argv);
        if step == "no_profile" {
            // This case deliberately invokes the actual parser without its required profile.
            assert_eq!(
                actual,
                Err(ParseError::MissingFlag {
                    flag: "--profile <profile>"
                })
            );
        } else {
            actual.unwrap_or_else(|err| panic!("{step}: {argv:?}: {err:?}"));
        }
    }
}

#[test]
fn synonyms_and_strays_fail_and_synopsis_notation_passes() {
    for bad in [
        "fwaste card",                        // the verb is `decide card`
        "fwaste triage",                      // bare `fwaste` is triage
        "fwaste source licence <src>",        // the verb is `source rights`
        "fwaste source drift show <src>",     // `source drift <src>`
        "fwaste effect status <key> --bogus", // an unregistered flag
        "fwaste replay <a> <b>",              // one argument too many
        "fwaste robot-docs verb lst",         // a typo
        "fwaste lfg <site>",                  // a group given an argument
        "fwaste replay --as-known <t>",       // a near-miss flag
    ] {
        assert!(check_reference(bad).is_err(), "{bad} should not parse");
    }
    assert!(
        check_reference("fwaste robot-docs verb lst")
            .unwrap_err()
            .contains("did you mean `list`?")
    );
    for good in [
        "fwaste",
        "fwaste lfg",
        "fwaste robot-docs [tour|verb|schema|units|nouns|refusals|study]",
        "fwaste site search --name|--id|--near",
        "fwaste airspace value --finite <dk> | --continuation",
        "fwaste airspace regime|shadow-price|accept-check --site <id> [--owner merchant|integrated|public]",
        "fwaste twin bench|conflict show|contradictions|forecast register|card export",
        "fwaste ask lever-screen --json",
        "fwaste replay <run> [--as-known-at <t>]",
        "fwaste incidents recover <id> --plan",
        "fwaste <noun> <verb> [args]",
    ] {
        check_reference(good).unwrap_or_else(|e| panic!("{good}: {e}"));
    }
}

#[test]
fn the_scanner_finds_spans_across_lines_and_inside_fences() {
    let md = "Run `fwaste replay\n  <run>` then ``fwaste doctor``.\nNot `fwaste-verify bundle` or `fwastex`.\n\
              ```toml\nnext = \"fwaste effect status <key>\"\nfwaste-verify = \"x\"\n```\n```sh\n$ fwaste robot-docs verb list\n```\n";
    assert_eq!(
        commands(md),
        vec![
            (5, "fwaste effect status <key>".to_string()),
            (9, "fwaste robot-docs verb list".to_string()),
            (1, "fwaste replay <run>".to_string()),
            (2, "fwaste doctor".to_string()),
        ]
    );
}

#[test]
fn the_script_scanner_finds_invocations_quoted_commands_and_commented_spans() {
    let sh = "#!/usr/bin/env bash\n# Runs `fwaste quote special --profile <file>` end to end.\n\
              fwaste robot-docs schema --verb replay\n\
              OUT=\"$(run \"fwaste replay r1\")\"\n\
              fwaste-verify bundle \"$B\"\n\
              echo fwaste is not at the start\n";
    assert_eq!(
        script_commands(sh),
        vec![
            (3, "fwaste robot-docs schema --verb replay".to_string()),
            (4, "fwaste replay r1".to_string()),
            (2, "fwaste quote special --profile <file>".to_string()),
        ]
    );
    for (_, cmd) in script_commands(sh) {
        check_reference(&cmd).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    }
    assert!(check_reference(&script_commands("fwaste replay one two\n")[0].1).is_err());
}
