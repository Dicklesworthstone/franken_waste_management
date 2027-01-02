//! The fixed Texas join is read only in the private checkout. Verify the
//! selected cut and both diagnostic transcripts even with only the signed log.
use super::Answer;
use serde_json::json;

const JOIN: &str = ".mor/run-20261130T2200Z/repro/P02-SB-landfill-identification/tx_joined.csv";
const SOURCE: &str = "sha256:64579c4fbf1b83494daf18eb9d1918e5afc12aff1f550b6ae16c2758ddef9201";

/// The ledger hashes gate inputs with domain separation. This pin commits
/// to the original CSV bytes, not the hex text of the §57.57 SHA-256.
pub fn check_input(command: &str, path: &str, digest: &str) -> Result<(), String> {
    if matches!(command, "e2e:bd-231" | "e2e:bd-232") && path == JOIN && digest != SOURCE {
        return Err("Texas comparison needs the registered 20261130T2200Z join".into());
    }
    Ok(())
}

pub(super) const COMPARISON: &[&str] = &[
    JOIN,
    "tools/decision_checks/texas.py",
    "tools/decision_checks/texas_review.py",
    "tools/decision_checks/diagnostic.py",
    "tools/decision_checks/e124.py",
    "tools/decision_checks/measurement.py",
    "registries/refusals.toml",
    "tests/e2e/decision_replay.py",
    "tests/e2e/harness.py",
    "tests/e2e/step_log.py",
    "tests/e2e/bd-231/replay.py",
    "tests/e2e/bd-231/run.sh",
];

pub(super) const COVER: &[&str] = &[
    JOIN,
    "tools/decision_checks/texas.py",
    "tools/decision_checks/texas_review.py",
    "tools/decision_checks/diagnostic.py",
    "tools/decision_checks/e124.py",
    "tools/decision_checks/measurement.py",
    "registries/refusals.toml",
    "tests/e2e/decision_replay.py",
    "tests/e2e/harness.py",
    "tests/e2e/step_log.py",
    "tests/e2e/bd-231/replay.py",
    "tests/e2e/bd-232/cover.py",
    "tests/e2e/bd-232/run.sh",
];

// The two unwrapped reports include LF. The first is the comparison by
// mask union. The other checks its claims by independent incidence counts.
const REPORT: &str = "b449ca542a61165d788daf84c3a92d381eb77983e48f14d0dcf7b2fa112bb704";
const SUMMARY: &str = "bcb2e57d26bb4f721abf9cd6a978cddc1537d0d0192ab2045af88ac428e89385";
const WRONG: &str = "0000000000000000000000000000000000000000000000000000000000000000";

// Digest each complete FMT reply including LF. The altered comparisons
// travel on stdin. Their distinct digests are part of the refused replies,
// so another failed run with the same code cannot replace a challenge.
const CHOICES: &[(&str, &str)] = &[
    (
        "comparison",
        "6039dd203b4f3ea1da0dc0cb8958f3e970d3f70484383c0c27de68f2b09ffca0",
    ),
    (
        "wrong-digest",
        "03e809374e510600ca8b1318dc6758a3d7dafeaf109352dae8d585b090e58c56",
    ),
    (
        "no-time",
        "00c18dfbdc032983c2a2e0728e3caee620a68b30afb46ca1b0c00a9349d45528",
    ),
    (
        "review",
        "4a77ce91d87887e41296cefd2e4d1070236e37859c87ad5cbf13cdea7bd5a1c2",
    ),
    (
        "short-count",
        "ec83e231ba6ce93de24354750e284591accddef1d565563fb7da7f8c178e9474",
    ),
    (
        "lost-negative",
        "64218c4b21f0b2819c1a18779855c8cb09396706a156f2353341cb370a9345e5",
    ),
    (
        "false-tie",
        "716eb781573fa4153d7a49f08d5dcaee60ec7f4d72e6e902c668053b08c90f15",
    ),
    (
        "overlap",
        "0cb55adc062ba20affba737f3b447777bfbdb0095a1b04e59c56a91b774f9eab",
    ),
    (
        "recover",
        "4a77ce91d87887e41296cefd2e4d1070236e37859c87ad5cbf13cdea7bd5a1c2",
    ),
];
const STRESS: &[(&str, &str)] = &[
    (
        "comparison",
        "6039dd203b4f3ea1da0dc0cb8958f3e970d3f70484383c0c27de68f2b09ffca0",
    ),
    (
        "no-time",
        "b225e31c3c88512de5b60bc53a25faed3b8b7cfaad971dd246614ee8624238ef",
    ),
    (
        "review",
        "4a77ce91d87887e41296cefd2e4d1070236e37859c87ad5cbf13cdea7bd5a1c2",
    ),
    (
        "forged-clique",
        "b7a07d33ca68f4fd3ea1f5939bccfe3bf01ec64db81576734c2ac74bc5597e10",
    ),
    (
        "missing-endpoint",
        "7e5c34d0fa512589b23b8b22025c18f6370651611433f4d5b360382e2308eb03",
    ),
    (
        "duplicate",
        "fa417fd8c392ca9e92a8ef74161b39651d53dfa82dacedea6c2478c3d2d33139",
    ),
    (
        "nominal-winner",
        "e40d2dd7bd5431fd27d98d32f85f7a916eb878a3aa270d3d8721236999d6b7f1",
    ),
    (
        "lost-tie",
        "b9b3a0246a22ba8f90c7378ed3aab75bbe999b8f8a906773f9dd0b18d5002190",
    ),
    (
        "stale-width",
        "bc1789bd6eb65579428dcfb67023ffc43a28956528d0228308c9c29e9f5d6cf7",
    ),
    (
        "recover",
        "4a77ce91d87887e41296cefd2e4d1070236e37859c87ad5cbf13cdea7bd5a1c2",
    ),
];

pub(in crate::e2e) fn inventory(cover: bool) -> Vec<Answer> {
    let (task, replies) = if cover {
        ("BD-232", STRESS)
    } else {
        ("BD-231", CHOICES)
    };
    replies.iter().map(|&(name, hash)| {
        let wrong = name == "wrong-digest";
        let producer = wrong || name == "comparison" || (!cover && name == "no-time");
        let (case, pin, input) = if producer {
            ("texas", if wrong { WRONG } else { REPORT }, "")
        } else {
            ("texas-review", SUMMARY, " --report -")
        };
        let time = if name == "no-time" { " --review-ms 0" } else { "" };
        let command = format!(
            "python3 -I -B tools/decision_checks/diagnostic.py {case} --wire --expected-sha256 {pin}{input}{time}"
        );
        let mut step = json!({"bead":task, "step":name, "command":command, "verb":format!("reference.{case}"),
            "exit_code":0, "refusal_codes":[], "next_actions":[]});
        if !matches!(name, "comparison" | "review" | "recover") {
            step["exit_code"] = json!(8);
            if wrong {
                step["refusal_codes"] = json!(["FWASTE-REF-530"]);
                step["next_actions"] = json!([{"kind":"cmd","argv":["fwaste-verify","bundle"],
                    "why":"Quarantine the run and check the original bundle."}]);
            } else {
                step["refusal_codes"] = json!(["FWASTE-REF-531"]);
                step["next_actions"] = json!([{"kind":"human","argv":[],
                    "why":"Keep the mandatory reviews. Check the original comparison and repeat the full 100 ms search."}]);
            }
        }
        Answer { step, digest:format!("sha256:{hash}") }
    }).collect()
}
