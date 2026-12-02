//! GATE-SURF-01, parse arm (BD-030): every `fwaste …` command in the plan, README.md, AGENTS.md, docs/ and the
//! refusal registry's next actions parses against `registries/verbs.toml`. Zero failures, so no synonym survives.

use fwaste_cli::grammar::check_reference;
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
            let t = line.trim_start().trim_start_matches("$ ");
            if is_command(t) {
                out.push((n + 1, t.trim().to_string()));
            }
            let mut rest = line;
            while let Some(i) = rest.find("\"fwaste") {
                let after = &rest[i + 1..];
                let end = after.find('"').unwrap_or(after.len());
                if is_command(&after[..end]) {
                    out.push((n + 1, after[..end].to_string()));
                }
                rest = &after[end..];
            }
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
            if let Err(e) = check_reference(&cmd) {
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
            "refusal_next_actions": refusal_actions,
            "distinct": distinct.len(),
            "failures": failures,
        })
    );
    assert!(
        checked > 300 && refusal_actions > 50,
        "too few commands found: {checked} and {refusal_actions}"
    );
    assert!(
        failures.is_empty(),
        "{} command(s) do not parse:\n{}",
        failures.len(),
        failures.join("\n")
    );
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
