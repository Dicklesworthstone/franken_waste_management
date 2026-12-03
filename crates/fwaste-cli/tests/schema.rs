//! BD-030, GATE-SURF-01's schema arm: every verb in `registries/verbs.toml` has an input schema, an example and
//! `--json`, and `fwaste robot-docs schema` prints them with the `FMT-ENV-1` schema.
//!
//! - Every verb's example binds to that verb through the grammar, and the bound call, as an object, fits the verb's
//!   input schema. The grammar and the schema are two readings of one table; this holds them to each other.
//! - Every verb's example runs through the real binary with `--json`, in an empty scratch directory. Each run must
//!   print exactly one line, which decodes as a checked `FMT-ENV-1` envelope, matches the process exit and fits the
//!   envelope schema. Most verbs are refused or unbuilt at M0, and their envelopes count too: the arm is about the
//!   surface, not the verbs' results.
//!
//! Each binary run logs one ADR-VER-04 line (run id from `FWASTE_E2E_RUN_ID`).

use fwaste_cli::grammar;
use fwaste_cli::schema::{call_object, example, input_schema, member, placeholders};
use fwaste_cli::verbs::{MILESTONE, VERBS};
use fwaste_wire::envelope::{Envelope, NextActionKind};
use fwaste_wire::schema::{envelope_schema, validate};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fresh(name: &str) -> Scratch {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("fwaste-schema")
        .join(format!("{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

/// Run `fwaste args…` in `cwd`; return its exit, its checked envelope and the envelope as a JSON value.
fn fwaste(step: &str, cwd: &Path, args: &[String]) -> (i32, Envelope, Value) {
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
        "{step}: stdout is not one line: {text}\nstderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let env = Envelope::<Value>::decode(out.stdout.trim_ascii_end())
        .unwrap_or_else(|e| panic!("{step}: stdout is not a checked envelope ({e:?}): {text}"));
    assert_eq!(
        exit,
        i32::from(env.exit.code()),
        "{step}: process exit and envelope exit differ"
    );
    let value: Value = serde_json::from_slice(&out.stdout).unwrap();
    println!(
        "{}",
        json!({
            "log": "ADR-VER-04",
            "gate": "GATE-SURF-01",
            "bead": "BD-030",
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

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect()
}

fn args(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|x| x.to_string()).collect()
}

#[test]
fn every_verb_has_an_input_schema_and_an_example_that_binds_to_it_and_fits_it() {
    assert_eq!(VERBS.len(), 252, "the registry changed size; recount");
    for v in VERBS {
        let s = input_schema(v);
        let props = s["properties"].as_object().unwrap();
        // One member per arg, flag and global flag: no two share a name.
        assert_eq!(
            props.len(),
            v.args.len() + v.flags.len() + grammar::GLOBAL_FLAGS.len(),
            "{}: input members collide",
            v.id
        );
        let mut want: Vec<String> = v.args.iter().map(|a| member(a)).collect();
        want.extend(v.required.iter().map(|f| member(f)));
        assert_eq!(strings(&s["required"]), want, "{}", v.id);
        assert_eq!(s["additionalProperties"], json!(false), "{}", v.id);
        for f in v.flags {
            let (name, value) = grammar::split_flag(f);
            let p = &props[&member(name)];
            assert_eq!(p["x-fwaste-flag"], json!(name), "{}", v.id);
            match value {
                None => assert_eq!(p["type"], json!("boolean"), "{} {name}", v.id),
                Some(val) if val.contains('|') => {
                    assert_eq!(
                        strings(&p["enum"]),
                        args(&val.split('|').collect::<Vec<_>>())
                    )
                }
                Some(_) => assert_eq!(p["type"], json!("string"), "{} {name}", v.id),
            }
        }
        for (i, a) in v.args.iter().enumerate() {
            assert_eq!(props[&member(a)]["x-fwaste-position"], json!(i), "{}", v.id);
        }

        // The example names this verb and binds to it; as an object it fits the schema, with and without --json.
        let ex = example(v);
        assert_eq!(ex[0], "fwaste");
        for with_json in [false, true] {
            let mut argv = ex[1..].to_vec();
            if with_json {
                argv.push("--json".into());
            }
            let (globals, rest) = grammar::split_globals(&argv).unwrap();
            assert_eq!(globals.json, with_json);
            let (found, used) = grammar::resolve(&rest).unwrap();
            assert_eq!((found.id, used), (v.id, v.words.len()), "{}", v.id);
            let call = grammar::bind(found, &rest[used..])
                .unwrap_or_else(|e| panic!("{}: the example does not bind: {e:?}", v.id));
            let obj = call_object(&call, &globals);
            assert_eq!(validate(&s, &obj), Vec::<String>::new(), "{}: {obj}", v.id);
        }
        // Every placeholder is an arg or a required flag's value; nothing else in the example is one.
        assert_eq!(
            placeholders(v).len(),
            v.args.len()
                + v.flags
                    .iter()
                    .filter(|f| {
                        let (name, value) = grammar::split_flag(f);
                        value.is_some() && v.required.contains(&name)
                    })
                    .count(),
            "{}",
            v.id
        );
    }
}

#[test]
fn input_schemas_refuse_planted_inputs() {
    let schema_of = |id: &str| input_schema(grammar::by_id(id).unwrap());
    let quote = schema_of("quote.special");
    let accept = schema_of("airspace.accept-check");
    let replay = schema_of("replay");
    let fits = |s: &Value, v: Value| validate(s, &v).is_empty();
    assert!(fits(&quote, json!({"profile": "p.json", "json": true})));
    assert!(fits(&accept, json!({"owner": "merchant", "site": "LF-A"})));
    assert!(fits(
        &replay,
        json!({"run": "r", "as_of": "2027-01-01T00:00:00Z"})
    ));
    for (name, s, v) in [
        ("required flag missing", &quote, json!({"site": "LF-A"})),
        (
            "misspelt member",
            &quote,
            json!({"profile": "p.json", "profil": "q"}),
        ),
        (
            "boolean global given a string",
            &quote,
            json!({"profile": "p.json", "json": "yes"}),
        ),
        ("flag value not a string", &quote, json!({"profile": 7})),
        (
            "value outside the flag's set",
            &accept,
            json!({"owner": "municipal"}),
        ),
        ("arg missing", &replay, json!({})),
        ("arg not a string", &replay, json!({"run": 5})),
        (
            "a dashed member name",
            &replay,
            json!({"run": "r", "as-of": "2027-01-01T00:00:00Z"}),
        ),
    ] {
        assert!(!fits(s, v.clone()), "planted input {name:?} fits: {v}");
    }
}

#[test]
fn json_on_every_verb_returns_one_checked_envelope_that_fits_the_envelope_schema() {
    let d = fresh("every-verb");
    let schema = envelope_schema();
    let mut exits: BTreeMap<i32, usize> = BTreeMap::new();
    for v in VERBS {
        let mut argv = example(v)[1..].to_vec();
        argv.push("--json".into());
        let (exit, env, value) = fwaste(&format!("json-{}", v.id), &d.0, &argv);
        assert_eq!(env.verb, v.id, "the envelope names another verb");
        assert_eq!(
            validate(&schema, &value),
            Vec::<String>::new(),
            "{}: {value}",
            v.id
        );
        let later = grammar::milestone_rank(v.milestone) > grammar::milestone_rank(MILESTONE);
        if later {
            // A verb registered for a later milestone is FWASTE-REF-535, whatever its inputs.
            let codes: Vec<&str> = env.refusals.iter().map(|r| r.code.as_str()).collect();
            assert_eq!((exit, codes), (2, vec!["FWASTE-REF-535"]), "{}", v.id);
        } else if !fwaste_cli::BUILT.contains(&v.id) {
            assert_eq!(exit, 2, "{}: an unbuilt verb is a usage error", v.id);
        }
        *exits.entry(exit).or_default() += 1;
    }
    assert_eq!(exits.values().sum::<usize>(), VERBS.len());
    // The placeholders were never filled, so nothing was written: the scratch directory is still empty.
    assert_eq!(std::fs::read_dir(&d.0).unwrap().count(), 0, "{exits:?}");
    println!("exits by code over {} verbs: {exits:?}", VERBS.len());
}

#[test]
fn robot_docs_schema_prints_the_envelope_schema_and_each_verbs_entry() {
    let d = fresh("robot-docs-schema");
    let (exit, _, env) = fwaste("schema-here", &d.0, &args(&["robot-docs", "schema"]));
    assert_eq!(exit, 0);
    let r = &env["result"];
    assert_eq!(r["kind"], json!("report"));
    assert_eq!(r["envelope"], envelope_schema());
    assert_eq!(r["build_milestone"], json!(MILESTONE));
    let here: Vec<&str> = VERBS
        .iter()
        .filter(|v| v.milestone == MILESTONE)
        .map(|v| v.id)
        .collect();
    let got: Vec<&str> = r["verbs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap())
        .collect();
    assert_eq!(got, here);
    for e in r["verbs"].as_array().unwrap() {
        let v = grammar::by_id(e["id"].as_str().unwrap()).unwrap();
        assert_eq!(e["input"], input_schema(v));
        assert_eq!(strings(&e["example"]["argv"]), example(v));
        assert_eq!(e["built"], json!(fwaste_cli::BUILT.contains(&v.id)));
    }

    let (exit, _, env) = fwaste(
        "schema-one-verb",
        &d.0,
        &args(&["robot-docs", "schema", "--verb", "quote.special"]),
    );
    assert_eq!(exit, 0);
    let one = env["result"]["verbs"].as_array().unwrap();
    assert_eq!(one.len(), 1);
    assert_eq!(one[0]["input"]["required"], json!(["profile"]));
    assert_eq!(
        one[0]["example"]["argv"],
        json!(["fwaste", "quote", "special", "--profile", "<profile>"])
    );

    let (exit, _, env) = fwaste(
        "schema-every-milestone",
        &d.0,
        &args(&["robot-docs", "schema", "--milestone", "M4"]),
    );
    assert_eq!(exit, 0);
    assert_eq!(
        env["result"]["verbs"].as_array().unwrap().len(),
        VERBS.len()
    );

    // A misspelt id gets a runnable "did you mean"; the other malformed calls are usage errors.
    let (exit, typo, _) = fwaste(
        "schema-typo",
        &d.0,
        &args(&["robot-docs", "schema", "--verb", "quote.specal"]),
    );
    assert_eq!(exit, 2);
    let fix = typo
        .next_actions
        .iter()
        .find(|n| n.kind == NextActionKind::Cmd)
        .expect("a did-you-mean command")
        .argv
        .clone();
    assert_eq!(
        fix,
        args(&["fwaste", "robot-docs", "schema", "--verb", "quote.special"])
    );
    let (exit, _, _) = fwaste("schema-typo-fixed", &d.0, &fix[1..]);
    assert_eq!(exit, 0);
    for (step, argv) in [
        (
            "schema-both",
            vec![
                "robot-docs",
                "schema",
                "--verb",
                "replay",
                "--milestone",
                "M0",
            ],
        ),
        (
            "schema-bad-milestone",
            vec!["robot-docs", "schema", "--milestone", "M9"],
        ),
        (
            "schema-unknown-flag",
            vec!["robot-docs", "schema", "--verbs", "replay"],
        ),
    ] {
        let (exit, env, _) = fwaste(step, &d.0, &args(&argv));
        assert_eq!(exit, 2, "{step}");
        assert!(env.result.is_none(), "{step}");
    }
}
