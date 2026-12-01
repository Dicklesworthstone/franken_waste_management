//! BD-014 / GATE-CORE-03 (wording-guard part): guards 490–497 on the M0 corpus of 40 seeded sentences.
//!
//! The gate needs recall 1.0 and precision ≥ 0.9. A sentence counts as a true positive when the guard it is labelled
//! with fires on it; precision is true positives over every sentence any guard fires on. Each guard is also shown to
//! be load-bearing: with its rules removed, recall falls below 1.0 (a planted miss).
//!
//! Not covered here: the CLI, MCP and verifier legs of GATE-CORE-03 (eight `false` literals through each), which
//! need those surfaces. Each test prints one ADR-VER-04 line when its assertions pass.

use fwaste_core::refusal::RefCode;
use fwaste_core::registry::NextDef;
use fwaste_core::wording::{check, scan, scan_codes};
use fwaste_wire::envelope::NextActionKind;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::time::Instant;

const CORPUS: &str = include_str!("fixtures/wording_corpus_m0.tsv");

fn step(test: &str, started: Instant, artifact: &[u8], refusal_codes: &[&str]) {
    let line = json!({
        "log": "ADR-VER-04",
        "gate": "GATE-CORE-03",
        "bead": "BD-014",
        "run_id": std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| "local".into()),
        "step": test,
        "command": format!("cargo test -p fwaste-core --test wording_guards {test}"),
        "exit_code": 0,
        "envelope_digest": format!("sha256:{:x}", Sha256::digest(artifact)),
        "duration_ms": started.elapsed().as_millis() as u64,
        "refusal_codes": refusal_codes,
        "next_actions": [],
    });
    println!("{line}");
}

fn corpus() -> Vec<(Option<RefCode>, &'static str)> {
    let rows: Vec<_> = CORPUS
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .map(|l| {
            let (label, sentence) = l.split_once('\t').expect("<label>\\t<sentence>");
            let code = match label {
                "none" => None,
                n => Some(
                    *RefCode::WORDING
                        .iter()
                        .find(|c| c.number().to_string() == n)
                        .unwrap_or_else(|| panic!("unknown label {n}")),
                ),
            };
            (code, sentence)
        })
        .collect();
    assert_eq!(rows.len(), 40, "the M0 corpus is 40 sentences");
    rows
}

struct Score {
    positives: usize,
    true_pos: usize,
    flagged: usize,
    missed: Vec<&'static str>,
    false_pos: Vec<&'static str>,
}

impl Score {
    fn recall(&self) -> f64 {
        self.true_pos as f64 / self.positives as f64
    }
    fn precision(&self) -> f64 {
        self.true_pos as f64 / self.flagged.max(1) as f64
    }
}

fn score(codes: &[RefCode]) -> Score {
    let mut s = Score {
        positives: 0,
        true_pos: 0,
        flagged: 0,
        missed: Vec::new(),
        false_pos: Vec::new(),
    };
    for (label, sentence) in corpus() {
        let hits = scan_codes(sentence, codes);
        if !hits.is_empty() {
            s.flagged += 1;
        }
        match label {
            Some(code) => {
                s.positives += 1;
                if hits.iter().any(|h| h.code == code) {
                    s.true_pos += 1;
                } else {
                    s.missed.push(sentence);
                }
            }
            None if !hits.is_empty() => s.false_pos.push(sentence),
            None => {}
        }
    }
    s
}

#[test]
fn m0_corpus_scores_recall_one_and_precision_at_least_0_9() {
    let t = Instant::now();
    let s = score(&RefCode::WORDING);
    let report = json!({
        "check": "gate-core-03-wording-m0",
        "sentences": 40,
        "positives": s.positives,
        "true_positives": s.true_pos,
        "flagged": s.flagged,
        "recall": format!("{:.3}", s.recall()),
        "precision": format!("{:.3}", s.precision()),
        "missed": s.missed,
        "false_positives": s.false_pos,
    });
    println!("{report}");
    assert!(s.missed.is_empty(), "recall below 1.0: {:?}", s.missed);
    assert!(s.precision() >= 0.9, "precision {:.3} < 0.9", s.precision());
    // Every guard has at least three positives in the corpus.
    for code in RefCode::WORDING {
        let n = corpus().iter().filter(|(l, _)| *l == Some(code)).count();
        assert!(n >= 3, "{code} has {n} positive sentences");
    }
    step(
        "m0_corpus_scores_recall_one_and_precision_at_least_0_9",
        t,
        report.to_string().as_bytes(),
        &[],
    );
}

#[test]
fn each_guard_is_load_bearing_on_the_corpus() {
    let t = Instant::now();
    for code in RefCode::WORDING {
        let without: Vec<RefCode> = RefCode::WORDING
            .into_iter()
            .filter(|c| *c != code)
            .collect();
        let s = score(&without);
        assert!(
            s.recall() < 1.0,
            "removing {code} left recall at 1.0: the corpus does not exercise it"
        );
    }
    step(
        "each_guard_is_load_bearing_on_the_corpus",
        t,
        CORPUS.as_bytes(),
        &[],
    );
}

#[test]
fn every_registered_rewrite_scans_clean() {
    let t = Instant::now();
    let mut texts = String::new();
    for code in RefCode::WORDING {
        let text = match code.def().next {
            NextDef::Human { text } | NextDef::Cmd { text, .. } => text,
        };
        assert_eq!(
            scan(text),
            [],
            "{code}'s own rewrite {text:?} trips a guard"
        );
        texts.push_str(text);
    }
    step(
        "every_registered_rewrite_scans_clean",
        t,
        texts.as_bytes(),
        &[],
    );
}

#[test]
fn a_guarded_phrase_is_refused_in_a_checked_envelope() {
    let t = Instant::now();
    let text = "Remaining capacity is 4.2 million cubic yards.";
    let refusal = check(text).unwrap_err();
    assert_eq!(refusal.code, RefCode::Ref492);
    assert_eq!(refusal.exit().code(), 3);
    assert!(refusal.evidence[0].contains("\"Remaining capacity is 4.2\""));
    let next = refusal.next();
    assert_eq!(next.kind, NextActionKind::Human);
    assert!(
        next.why.contains("not a capacity disclosure"),
        "{}",
        next.why
    );
    let env = refusal.envelope("render.card", "2027-01-01T00:00:00Z");
    env.check().unwrap();
    assert_eq!(env.refusals[0].code, "FWASTE-REF-492");
    let bytes = serde_json::to_vec(&env).unwrap();
    // A clean rewrite passes.
    check("Admissible set [3.8, 4.6] million cy; not a capacity disclosure.").unwrap();
    step(
        "a_guarded_phrase_is_refused_in_a_checked_envelope",
        t,
        &bytes,
        &["FWASTE-REF-492"],
    );
}
