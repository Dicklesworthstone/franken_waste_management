//! BD-014, GATE-CORE-03. Exercise the installed verifier interface. Each line records the
//! child process, including its actual status and bytes, even for a correctly refused phrase.

use fwaste_core::registry::{self, NextDef};
use fwaste_ledger::OccurrenceId;
use fwaste_verify::e2e::check_steps;
use fwaste_wire::envelope::{Envelope, NextActionKind};
use fwaste_wire::noclaim::FLAG_NAMES;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::Instant;

const CUT: &str = "2026-12-02T00:00:00Z";
const CORPUS: &str = include_str!("../../fwaste-core/tests/fixtures/wording_corpus_m0.tsv");

struct Review {
    dir: PathBuf,
    run: String,
    log: String,
}

impl Drop for Review {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

impl Review {
    fn new() -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("review-{}", OccurrenceId::mint()));
        fs::create_dir_all(&dir).unwrap();
        Self {
            dir,
            run: std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local-bd014".into()),
            log: String::new(),
        }
    }

    fn call(&mut self, name: &str, verb: &str, input: &[u8]) -> (Envelope, Vec<u8>) {
        let file = self.dir.join(name);
        assert!(!file.exists(), "reused step {name}");
        fs::write(&file, input).unwrap();
        let start = Instant::now();
        let output = Command::new(env!("CARGO_BIN_EXE_fwaste-verify"))
            .current_dir(&self.dir)
            .args([verb, name, "--as-of", CUT])
            .output()
            .unwrap();
        let duration = u64::try_from(start.elapsed().as_millis()).unwrap();
        let code = output.status.code().unwrap();
        let env = Envelope::<Value>::decode(&output.stdout).unwrap_or_else(|e| {
            panic!(
                "{name} exit {code}: {e}\n{}",
                String::from_utf8_lossy(&output.stderr)
            )
        });
        let record = json!({
            "log":"ADR-VER-04","gate":"GATE-CORE-03","bead":"BD-014","run_id":self.run,
            "step":name,"command":format!("fwaste-verify {verb} {name} --as-of {CUT}"),
            "exit_code":code,"duration_ms":duration,
            "envelope_digest":format!("sha256:{:x}",Sha256::digest(&output.stdout)),
            "refusal_codes":env.refusals.iter().map(|r| &r.code).collect::<Vec<_>>(),
            "next_actions":env.next_actions,
        })
        .to_string();
        println!("\n{record}");
        self.log.push_str(&record);
        self.log.push('\n');
        assert_eq!(env.verb, format!("verify.{verb}"));
        assert_eq!(env.as_of, CUT);
        assert_eq!(i32::from(env.exit.code()), code, "{name}: {env:?}");
        assert_eq!(env.ok, code == 0, "{name}: {env:?}");
        let flags = serde_json::to_value(env.no_claim).unwrap();
        assert_eq!(flags.as_object().unwrap().len(), 8);
        assert!(FLAG_NAMES.iter().all(|k| flags[*k] == false));
        assert_eq!(
            env.to_canonical_bytes().unwrap(),
            output.stdout.strip_suffix(b"\n").unwrap()
        );
        if env.ok {
            assert_eq!(
                env.result.as_ref().unwrap()["input_sha256"],
                format!("sha256:{:x}", Sha256::digest(input))
            );
        } else {
            assert!(
                !env.next_actions.is_empty() && env.result.is_none(),
                "{env:?}"
            );
        }
        (env, output.stdout)
    }

    fn reject(&mut self, name: &str, input: &[u8]) {
        let (env, _) = self.call(name, "envelope", input);
        assert_eq!(env.exit.code(), 2, "{name}: {env:?}");
        assert_eq!(env.next_actions[0].kind, NextActionKind::Human);
    }
}

#[test]
fn pass_reviewed_wording_and_refuse_guarded_phrases_with_the_registered_rewrite() {
    let mut review = Review::new();
    let mut seen = BTreeSet::new();
    let mut hits = 0;
    let mut positives = 0;
    let mut count = 0;
    for line in CORPUS
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let (label, sentence) = line.split_once('\t').unwrap();
        count += 1;
        let (env, _) = review.call(
            &format!("sentence-{count:02}"),
            "wording",
            sentence.as_bytes(),
        );
        if label != "none" {
            positives += 1;
            assert_eq!(env.exit.code(), 3, "{line}: {env:?}");
            assert_eq!(env.refusals[0].code, format!("FWASTE-REF-{label}"));
        }
        if env.ok {
            assert_eq!(env.result.unwrap()["guards_checked"], 8);
            continue;
        }
        hits += 1;
        assert_eq!(env.exit.code(), 3);
        assert_eq!(env.refusals.len(), 1);
        let r = &env.refusals[0];
        let code = r
            .code
            .strip_prefix("FWASTE-REF-")
            .unwrap()
            .parse::<u16>()
            .unwrap();
        assert!((490..=497).contains(&code));
        let NextDef::Human { text } = registry::lookup(code).unwrap().next else {
            panic!("missing rewrite for {code}");
        };
        assert_eq!(env.next_actions.as_slice(), std::slice::from_ref(&r.next));
        assert_eq!(r.next.kind, NextActionKind::Human);
        assert_eq!(r.next.why, text);
        assert!(r.evidence[0].contains("at bytes"));
        if seen.insert(code) {
            let (revised, _) = review.call(&format!("rewrite-{code}"), "wording", text.as_bytes());
            assert!(revised.ok, "{code}: {revised:?}");
        }
    }
    assert_eq!((count, positives, seen.len()), (40, 26, 8));
    assert!(positives * 10 >= hits * 9, "precision {positives}/{hits}");
    assert_eq!(check_steps(&review.log, &review.run), Ok(48));
}

#[test]
fn review_real_success_and_refusal_then_reject_every_flag_change() {
    let mut review = Review::new();
    let (clean, before) = review.call("clean", "wording", b"Subject to engineering review.");
    assert!(clean.ok);
    let (blocked, denied) = review.call("blocked", "wording", "Ö: non‑hazardous waste".as_bytes());
    assert_eq!(blocked.refusals[0].code, "FWASTE-REF-494");
    assert!(blocked.refusals[0].evidence[0].contains("non‑hazardous"));
    for (name, input, exit) in [("check-success", &before, 0), ("check-refusal", &denied, 3)] {
        let (verified, _) = review.call(name, "envelope", input);
        assert!(verified.ok, "{verified:?}");
        let result = verified.result.unwrap();
        assert_eq!(result["operation_exit"], exit);
        assert_eq!(result["operation_succeeded"], exit == 0);
        assert_eq!(result["no_claim_flags_checked"], 8);
        assert_eq!(result["checked_verb"], "verify.wording");
    }
    let original: Value = serde_json::from_slice(&before).unwrap();
    for key in FLAG_NAMES {
        for (kind, bad) in [
            ("true", json!(true)),
            ("null", Value::Null),
            ("string", json!("false")),
            ("integer", json!(0)),
        ] {
            let mut altered = original.clone();
            altered["no_claim"][key] = bad;
            review.reject(
                &format!("{key}-{kind}"),
                &serde_json::to_vec(&altered).unwrap(),
            );
        }
        let mut missing = original.clone();
        missing["no_claim"].as_object_mut().unwrap().remove(key);
        review.reject(
            &format!("{key}-missing"),
            &serde_json::to_vec(&missing).unwrap(),
        );
        let mut shadow = original.clone();
        shadow["result"]["items"] = json!([{"$schema":fwaste_wire::schema::DIALECT,(key):true}]);
        review.reject(
            &format!("{key}-nested"),
            &serde_json::to_vec(&shadow).unwrap(),
        );
    }
    let mut bad = original.clone();
    bad["no_claim"]["new_power"] = json!(false);
    review.reject("extra-flag", &serde_json::to_vec(&bad).unwrap());
    let mut bad = original.clone();
    bad["result"]["nested"] = json!({"no_claim":{"execution_authorized":false}});
    review.reject("nested-incomplete", &serde_json::to_vec(&bad).unwrap());
    let mut bad = original.clone();
    bad["result"]["fake"] = json!({"$schema":fwaste_wire::schema::DIALECT,"measurand":"mass"});
    review.reject("hidden-claim", &serde_json::to_vec(&bad).unwrap());
    let mut bad: Value = serde_json::from_slice(&denied).unwrap();
    bad["refusals"][0]["exit"] = json!(4);
    review.reject("wrong-rule-exit", &serde_json::to_vec(&bad).unwrap());
    let mut bad: Value = serde_json::from_slice(&denied).unwrap();
    bad["next_actions"] = json!([]);
    review.reject("dropped-action", &serde_json::to_vec(&bad).unwrap());
    let repeated = String::from_utf8(before.clone()).unwrap().replacen(
        r#""execution_authorized":false"#,
        r#""execution_authorized":true,"execution_authorized":false"#,
        1,
    );
    review.reject("duplicate-flag", repeated.as_bytes());
    review.reject("two-frames", &[before, denied].concat());
    assert_eq!(check_steps(&review.log, &review.run), Ok(59));
}
