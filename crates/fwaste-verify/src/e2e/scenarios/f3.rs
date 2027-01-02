//! BD-227 and BD-229. One installed mirror call per roster, followed by
//! the independent comparison, a changed bound or draw and an unchanged recovery.
use super::Answer;
use fwaste_wire::{canonical::to_canonical_bytes, noclaim::NoClaimFlags};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

pub(super) const INPUTS: &[&str] = &[
    "tests/e2e/bd-227/run.sh",
    "tests/e2e/bd-227/registered.py",
    "tests/e2e/bd-227/native.py",
    "tests/e2e/bd-227/markets.json",
    "tests/e2e/bd-227/mirror.json",
    "tests/e2e/harness.py",
    "tests/e2e/step_log.py",
    "registries/refusals.toml",
    "tools/decision_checks/diagnostic.py",
    "tools/decision_checks/f3.py",
    "tools/decision_checks/mirror_wire.py",
    "tools/decision_checks/bootstrap.py",
    "tools/decision_checks/bootstrap_reference.py",
    "tools/decision_checks/e124.py",
    "tools/decision_checks/measurement.py",
    "tools/week1_capture/ghgrp.py",
    "tools/week1_capture/payload.py",
    "tools/week1_capture/warcread.py",
    "bin/fwaste-mirror",
];

const VERB: &str = "mirror.twin-f3-eval";
const COMMAND: &str = "fwaste-mirror twin-f3-eval --markets /dev/stdin";
const HELP: &str = "Run fwaste-mirror help to check flags and subcommands.";
const REMEDY: &str =
    "Run fwaste-mirror twin-f3-eval on the original markets and compare the complete output.";

// Compare the independent plain report (including LF) with this pin.
// The other digests below cover complete canonical wire responses with LF.
const PIN: &str = "b4e0f454ca71b6fbc1b4125548c1bf89309fb2f5cd37e5613079caaf1263a6d0";
const ORIGINAL: &str = "a26908a7527fc27d3032a0e587c36176579b16d1045b2f68b30c6a1c3b8326a0";
const COMPARED: &str = "085bf75dc3dcb7f16575220537f6c98f99b300fc1ec0100eeae902555149b8c6";
const DENIED: &str = "03e5cd2bd105b0084f46aecec22dc1145b1b86a39c0c06f1ca9d590f4a618d10";

// Recomputed from the synthetic rosters by f3.evaluate, without using a
// mirror transcript. Each boundary must also survive full input reversal.
const BOUNDARIES: &[(&str, &str)] = &[
    (
        "perfect",
        "bde90053dbe511c6d11cdcbeba9d80d7734e803a8a51dd7d4c66ef70d76b63a3",
    ),
    (
        "star",
        "7e52932ab1477c3dec057400fa1ff7f30082edbde11a7bd8136b283b30eb8276",
    ),
    (
        "tied_margin",
        "311b38410ccb783ddd6e8e552c33821781265bcc94ed5832820aed76fe7173bf",
    ),
    (
        "changed_labels",
        "59cf00c2fdf6e7be6fa00649657e37e443cd6a1d988362453c0ac4724103a763",
    ),
    (
        "equal_ranks",
        "d3c2f027dc3a1c9b457ee4dd15b573016dc4090952e8f01db08c462de1d0513e",
    ),
    (
        "five_missing",
        "d022ad5aeaedc9a392b575f2b595fad009cda5af9c45371ceb6c36237ec7cb53",
    ),
    (
        "empty",
        "1dd3d4277cea0ceb8de04715e3f000712c6a2d0d758864dcdc567f3dd93e85b1",
    ),
    (
        "touch",
        "f63986bfb97832a436c83d962c3992e1bf95fae96f9812e4cdcb240053061690",
    ),
    (
        "no_baseline",
        "bd95b2b6367ae6d051770498e6ecb6a350c6bef3fb294dffa0a96b7ab87d656d",
    ),
    (
        "non_ascii",
        "c93622e736a9be7dd6cfeaccd6bd1eb92c10e0b41217d55bfb36dbdafd3d1595",
    ),
];

const ERRORS: &[&str] = &[
    "duplicate market_id \"01\" in F3 predeclared markets",
    "F3 market IDs and states require NFC text and states cannot have surrounding whitespace",
    "duplicate market_id \"e\\u{301}\" in F3 predeclared markets",
    "F3Market market_id and state must not be empty",
    "GATE-TWIN-01 requires all and only the markets of one holdout state (MI or NC) to be flagged",
    "inconsistent F3 publishing flags for state \"TX\"",
    "F3 market \"01\" requires life in yr on basis regional_life",
];

pub(in crate::e2e) fn usage(name: &str) -> Option<Value> {
    let n = name.strip_prefix("invalid-")?.parse::<usize>().ok()?;
    let error = ERRORS.get(n.checked_sub(1)?)?;
    Some(json!({"kind":"report","error":error}))
}

fn success(name: &str, pin: &str) -> Answer {
    let step = json!({"bead":"BD-227","step":name,"command":COMMAND,"verb":VERB,
        "exit_code":0,"refusal_codes":[],"next_actions":[]});
    Answer {
        step,
        digest: format!("sha256:{pin}"),
    }
}

pub(in crate::e2e) fn inventory() -> Result<Vec<Answer>, String> {
    // Twenty rotations, 190 single swaps and sixteen seeded shuffles.
    let mut answers: Vec<_> = (1..=226)
        .map(|i| success(&format!("order-{i:03}"), ORIGINAL))
        .collect();
    for &(name, pin) in BOUNDARIES {
        answers.push(success(name, pin));
        answers.push(success(&format!("{name}-reverse"), pin));
    }
    for n in 1..=ERRORS.len() {
        let name = format!("invalid-{n}");
        let actions = json!([{"kind":"human","argv":[],"why":HELP}]);
        let step = json!({"bead":"BD-227","step":name,"command":COMMAND,"verb":VERB,
            "exit_code":2,"usage_error":true,"refusal_codes":[],"next_actions":actions});
        let mut raw = to_canonical_bytes(&json!({"fmt":"FMT-ENV-1","verb":VERB,"ok":false,
            "exit":2,"world":"sim","as_of":"2026-12-02T00:00:00Z","determinism":"bitwise",
            "principal":null,"mandate":null,"plan_digest":null,"receipts":[],
            "result":usage(&name),"refusals":[],"next_actions":actions,"no_claim":NoClaimFlags::NONE}))
            .map_err(|e| e.to_string())?;
        raw.push(b'\n');
        answers.push(Answer {
            step,
            digest: format!("sha256:{:x}", Sha256::digest(raw)),
        });
    }
    answers.push(success("restore-roster", ORIGINAL));
    let command = format!(
        "python3 -I -B tools/decision_checks/diagnostic.py f3 --markets tests/e2e/bd-227/markets.json --report - --exact-tail --wire --expected-sha256 {PIN}"
    );
    for name in ["compare", "altered-bound", "recover"] {
        let fault = name == "altered-bound";
        let mut answer = success(name, if fault { DENIED } else { COMPARED });
        answer.step["command"] = json!(command);
        answer.step["verb"] = json!("reference.f3");
        if fault {
            answer.step["exit_code"] = json!(8);
            answer.step["refusal_codes"] = json!(["FWASTE-REF-531"]);
            answer.step["next_actions"] = json!([{"kind":"human","argv":[],"why":REMEDY}]);
        }
        answers.push(answer);
    }
    Ok(answers)
}

// BD-229 uses the same evaluator but checks the 200 integer triples before
// the report. Reproduce these wire pins with bd-229/pair_reference.py.
pub(super) const PAIR_INPUTS: &[&str] = &[
    "tests/e2e/bd-229/run.sh",
    "tests/e2e/bd-229/pair_replay.py",
    "tests/e2e/bd-227/registered.py",
    "tests/e2e/bd-227/native.py",
    "tests/e2e/bd-227/markets.json",
    "tests/e2e/harness.py",
    "tests/e2e/step_log.py",
    "registries/refusals.toml",
    "tools/decision_checks/diagnostic.py",
    "tools/decision_checks/f3.py",
    "tools/decision_checks/mirror_wire.py",
    "tools/decision_checks/bootstrap.py",
    "tools/decision_checks/bootstrap_reference.py",
    "tools/decision_checks/e124.py",
    "tools/decision_checks/measurement.py",
    "tools/week1_capture/ghgrp.py",
    "tools/week1_capture/payload.py",
    "tools/week1_capture/warcread.py",
    "bin/fwaste-mirror",
];

pub(in crate::e2e) fn pair_inventory() -> Vec<Answer> {
    const ANSWERS: [(&str, &str); 5] = [
        (
            "order",
            "3c6ea9d007e79e48c1a7362d7dec45ba56d8b15b6456dc7f2bfb35109c7ec3f2",
        ),
        (
            "ties",
            "ef0729ef364a46ee565a5fd83a2ac7c72f4b86786099c626658e2ca82e02c42a",
        ),
        (
            "missing",
            "c9002198d59e376609fd3b5bb82823dc19ccd940a686e9fe32f349a09776bf7d",
        ),
        (
            "equal",
            "3e841726d1bf51dc73ab0b42c85457be1a780dcc83b3f1a409df6e2880d2b19c",
        ),
        (
            "empty",
            "bcfc2b24dba2201071210fc7cea3625b308763a15642810cc02ac0e253f97f3c",
        ),
    ];
    const REPORT: &str = "9f4e49818f0c55cb0622f839a688ed6744993c5f3593019416eed7590e7bbb42";
    const CHECKED: &str = "0117e2deca00a6982fca76869cfb53d98f0bfd68ed577e5ce9b08a19f669697f";
    const ALTERED: &str = "c6cd1074fa9b001f9e8230712cdd1a183f2a0d4add378343b468593295f7de90";
    const RETRY: &str = "Run fwaste-mirror twin-f3-eval --compare-pairs on the original markets. Keep the direct result until every draw agrees.";
    let mirror = format!("{COMMAND} --compare-pairs");
    let sample = |name: String, pin: &str| Answer {
        step: json!({"bead":"BD-229","step":name,"command":mirror,"verb":VERB,
            "exit_code":0,"refusal_codes":[],"next_actions":[]}),
        digest: format!("sha256:{pin}"),
    };
    let mut answers = Vec::with_capacity(293);
    for (family, pin) in ANSWERS {
        for i in 0..20 {
            answers.push(sample(format!("{family}-{i:02}"), pin));
        }
    }
    for i in 0..20 {
        for j in i + 1..20 {
            answers.push(sample(format!("swap-{i:02}-{j:02}"), ANSWERS[0].1));
        }
    }
    let command = format!(
        "python3 -I -B tools/decision_checks/diagnostic.py f3 --markets tests/e2e/bd-227/markets.json --report - --compare-pairs --wire --expected-sha256 {REPORT}"
    );
    for name in ["compare", "altered-draw", "recover"] {
        let fault = name == "altered-draw";
        let pin = if fault { ALTERED } else { CHECKED };
        let mut step = json!({"bead":"BD-229","step":name,"command":command,"verb":"reference.f3",
            "exit_code":0,"refusal_codes":[],"next_actions":[]});
        if fault {
            step["exit_code"] = json!(8);
            step["refusal_codes"] = json!(["FWASTE-REF-531"]);
            step["next_actions"] = json!([{"kind":"human","argv":[],"why":RETRY}]);
        }
        answers.push(Answer {
            step,
            digest: format!("sha256:{pin}"),
        });
    }
    answers
}
