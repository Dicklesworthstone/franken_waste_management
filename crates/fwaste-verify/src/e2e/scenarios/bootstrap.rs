//! BD-230. Count the two fixed error graphs independently of the Python
//! rank insertion and partition algorithms. Nothing here decides the F3 gate.

use super::Answer;
use fwaste_wire::{canonical::to_canonical_bytes, noclaim::NoClaimFlags};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub(super) const INPUTS: &[&str] = &[
    "tools/decision_checks/bootstrap.py",
    "tools/decision_checks/bootstrap_reference.py",
    "tools/decision_checks/diagnostic.py",
    "tools/decision_checks/e124.py",
    "tools/decision_checks/measurement.py",
    "registries/refusals.toml",
    "tests/e2e/decision_replay.py",
    "tests/e2e/harness.py",
    "tests/e2e/step_log.py",
    "tests/e2e/bd-230/replay.py",
    "tests/e2e/bd-230/run.sh",
];

// Digest of the original unwrapped diagnostic, including its final LF.
const PIN: &str = "5cb78c14eedf571b971cb5c17bea223f1c7a6572384d3e052d8b064866f1fac1";
const BAD: &str = "0000000000000000000000000000000000000000000000000000000000000000";

// A block of markets contributes strings of length n with d duplicate
// pairs and w wrong pairs. The largest mass is bounded by 20^20.
type Block = BTreeMap<(u32, u32, u32), u128>;

fn choose(n: u32, k: u32) -> u128 {
    (1..=k.min(n - k)).fold(1, |v, i| v * u128::from(n + 1 - i) / u128::from(i))
}

/// Shuffle two disjoint alphabets. Where all cross pairs are wrong (a
/// matched pair, or a hub and its leaves), every left/right copy counts.
fn shuffle(a: &Block, b: &Block, cross: bool, start: Instant) -> Result<Block, String> {
    let mut out = Block::new();
    for (&(n, d, w), &mass) in a {
        if start.elapsed() >= Duration::from_secs(5) {
            return Err("BD-230 reached the five-second diagnostic limit".into());
        }
        for (&(m, e, v), &other) in b {
            if n + m > 20 {
                break;
            }
            let errors = w + v + if cross { n * m } else { 0 };
            *out.entry((n + m, d + e, errors)).or_default() += mass * other * choose(n + m, m);
            if out.len() > 25_000 {
                return Err("BD-230 reached its diagnostic state limit".into());
            }
        }
    }
    Ok(out)
}

fn law(star: bool) -> Result<Value, String> {
    let start = Instant::now();
    let one: Block = (0..=20_u32)
        .map(|n| ((n, n * n.saturating_sub(1) / 2, 0), 1))
        .collect();
    let member = if star {
        one.clone()
    } else {
        shuffle(&one, &one, true, start)?
    };
    let two = shuffle(&member, &member, false, start)?;
    let four = shuffle(&two, &two, false, start)?;
    let affected = if star {
        shuffle(&one, &four, true, start)?
    } else {
        four
    };
    // Count the twelve (matching) or fifteen (star) unaffected markets
    // separately. Only complementary lengths can contribute to a full draw.
    let singletons = if star { 15 } else { 12 };
    let mut neutral = one.clone();
    for _ in 1..singletons {
        neutral = shuffle(&neutral, &one, false, start)?;
    }
    let q = if star { 15 } else { 20 };
    let (mut total, mut below, mut through, mut above) = (0_u128, 0_u128, 0_u128, 0_u128);
    for ((length, duplicates, wrong), count) in affected {
        let copies = count * choose(20, length);
        let rest = 20 - length;
        for (&(_, extra, _), &other) in neutral.range((rest, 0, 0)..=(rest, 190, 0)) {
            let mass = copies * other;
            // A draw containing just one distinct market has error rate zero.
            let pairs = (190 - duplicates - extra).max(1);
            total += mass;
            if q * wrong < pairs {
                below += mass;
            }
            if q * wrong <= pairs {
                through += mass;
            }
            if 20 * wrong > pairs {
                above += mass;
            }
        }
    }
    if start.elapsed() >= Duration::from_secs(5) {
        return Err("BD-230 reached the five-second diagnostic limit".into());
    }
    if total != 20_u128.pow(20) || below * 20 >= total * 19 || through * 20 < total * 19 {
        return Err("BD-230 mass or first 95th percentile differs from §57.56".into());
    }
    Ok(
        json!({"pairs":190,"wrong":4,"q95":format!("1/{q}"),"strings":total.to_string(),
        "above_five_percent":above.to_string()}),
    )
}

fn counts() -> Result<&'static Value, String> {
    // Recheck once per reader, even for a long history. Never cache a cap failure.
    static CHECKED: OnceLock<Value> = OnceLock::new();
    if let Some(answer) = CHECKED.get() {
        return Ok(answer);
    }
    let answer = json!({"matching":law(false)?,"star":law(true)?});
    Ok(CHECKED.get_or_init(|| answer))
}

pub(in crate::e2e) fn inventory() -> Result<Vec<Answer>, String> {
    let mut answers = Vec::new();
    for name in ["reproduce", "wrong-digest", "recover"] {
        let wrong = name == "wrong-digest";
        let pin = if wrong { BAD } else { PIN };
        let command = format!(
            "python3 -I -B tools/decision_checks/diagnostic.py bootstrap --wire --expected-sha256 {pin}"
        );
        let verb = "reference.bootstrap";
        let exit = if wrong { 8 } else { 0 };
        let mut actions = Vec::new();
        let mut refusals = Vec::new();
        let mut codes = Vec::new();
        let mut result = json!({"kind":"report","case":"bootstrap","diagnostic_only":true,
            "observed_sha256":PIN});
        if wrong {
            codes.push("FWASTE-REF-530");
            actions.push(json!({"kind":"cmd","argv":["fwaste-verify","bundle"],
                "why":"Quarantine the run and check the original bundle."}));
            refusals.push(
                json!({"code":codes[0],"exit":8,"cause":"bootstrap digest mismatch",
                "evidence":[],"next":actions[0],"retry":"after_input_change"}),
            );
        } else {
            result["result"] = counts()?.clone();
        }
        let step = json!({"bead":"BD-230","step":name,"command":command,"verb":verb,
            "exit_code":exit,"refusal_codes":codes,"next_actions":actions});
        let mut raw = to_canonical_bytes(&json!({"fmt":"FMT-ENV-1","verb":verb,"ok":!wrong,
            "exit":exit,"as_of":"2026-12-02T00:00:00Z","principal":null,"mandate":null,"world":"sim",
            "result":result,"next_actions":actions,"refusals":refusals,"no_claim":NoClaimFlags::NONE,
            "plan_digest":null,"determinism":"bitwise","receipts":[]}))
            .map_err(|e| e.to_string())?;
        raw.push(b'\n');
        answers.push(Answer {
            step,
            digest: format!("sha256:{:x}", Sha256::digest(raw)),
        });
    }
    Ok(answers)
}
