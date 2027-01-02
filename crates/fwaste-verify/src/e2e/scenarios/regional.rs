//! BD-228. The private proposal cannot redefine which predictions, archive
//! receipts, releases, pair reports or recoveries a regional review covers.
use super::Answer;
use serde_json::json;

pub(super) const INPUTS: &[&str] = &[
    "tests/e2e/bd-228/run.sh",
    "tests/e2e/bd-228/replay.py",
    "tests/e2e/bd-228/archives.py",
    "tests/e2e/bd-228/predictions.py",
    "tests/e2e/bd-228/reference.py",
    "tests/e2e/bd-227/registered.py",
    "tests/e2e/bd-227/native.py",
    "tests/e2e/harness.py",
    "tests/e2e/step_log.py",
    "registries/refusals.toml",
    "tools/decision_checks/f3_review.py",
    "tools/decision_checks/f3_commitment.py",
    "tools/decision_checks/f3_audit.py",
    "tools/decision_checks/test_resampling.py",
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

// SHA-256 of each complete response including LF. The two rosters are
// synthetic. reference.py independently enumerates the ordered pairs,
// all market resamples and the fallback at the released cut.
const REPLIES: &[(&str, &str)] = &[
    (
        "freeze-mi",
        "0b19b58084a1e889b7020c620e63e118b9c9aae9c9cd3b81607e1df03ac5f5af",
    ),
    (
        "early-label",
        "b44d282af50f02cd904f9d8a102e8e5acb3ab6bb5315c476d837923603644c54",
    ),
    (
        "unsealed",
        "9dfb877e41d9d18a7bef54d7d61947d1c2d24e3ecf670fde4a2407efc3c828e5",
    ),
    (
        "late-authorization",
        "142d5256dfa230ea46130e01729c1cc932d1a2e4d2bafd595e2f0fec9e158c32",
    ),
    (
        "late-cut",
        "eebb30e489903f6271763f784c8fb93734ac081be12e200bf583cf69f665d314",
    ),
    (
        "endpoint",
        "052cb03b08857562ff2855c5007247d0e1324152700490640fe6e650a39ba936",
    ),
    (
        "geometry",
        "052cb03b08857562ff2855c5007247d0e1324152700490640fe6e650a39ba936",
    ),
    (
        "flag",
        "431427813ccdcb0cd63132584ec0ffa02975bd9bdbd5ea4f65306068cb8fff81",
    ),
    (
        "lost",
        "e37485d6869cbad5b093c9a66e250541b945a09d01a719a7b6f032ca247e483a",
    ),
    (
        "renamed",
        "b65a849109d089ff37814a96939c66d4624fb56008419ea8861cd03da9038709",
    ),
    (
        "missing",
        "6a885fdd7a030033a7330690d9098556c4765ef27a3ea62904b350f3224f4129",
    ),
    (
        "repeated",
        "5b2055d71db4d7ca676c554056cb7f98531e59426f1466817c0c9f279eaa644a",
    ),
    (
        "swapped",
        "1965efa5c709a6c9f6976abc2ea0ceee1ab0a79036ebaab1b8c81055a06d87e4",
    ),
    (
        "stale",
        "09aa6e893805ccc389eca8bc3599ba5a472356b4f5a11ae80a956d2e59e5990f",
    ),
    (
        "shared",
        "119c2b627231b0ef2379debbd0a758650650fb0367960d6399b2d126e34aad17",
    ),
    (
        "join-mi",
        "e7646d5cbe95b2cf18f9db49b21c05e41a8b00797742e6c290a15b7413ae6576",
    ),
    (
        "mirror-mi",
        "c226e5048f749a3cc4e0a9a8ccd51e855c27b022e99e08ed9f10f5b25e27eec3",
    ),
    (
        "compare",
        "432137ee64d19a6703aedb215b4a0adaa1e80bf176c4b7272da987f2c9a2a2b9",
    ),
    (
        "changed-draw",
        "54b21bdfbde04982862ea60b8c62f5ea0c99f568f4e761356893cbf2d171b376",
    ),
    (
        "missing-pair",
        "2f180e5d737488aace5eabcfe19cd6295c31ac5dace950223b4bddf0956e4713",
    ),
    (
        "recover",
        "432137ee64d19a6703aedb215b4a0adaa1e80bf176c4b7272da987f2c9a2a2b9",
    ),
    (
        "freeze-nc",
        "6e618bec58323767b4d6ec31dbd5cf552e1ba240efb5710ff00957a104d3baac",
    ),
    (
        "join-nc",
        "f4f4dc098635a5f38601835667973c39490587998a23837fbdb4215ebaedb8b8",
    ),
    (
        "mirror-nc",
        "3c6ea9d007e79e48c1a7362d7dec45ba56d8b15b6456dc7f2bfb35109c7ec3f2",
    ),
    (
        "cap",
        "cf461389c440fce52418ca3c26765c12df49c4028f3fe97cb46a53041e7785c5",
    ),
    (
        "withdrawal",
        "2f180e5d737488aace5eabcfe19cd6295c31ac5dace950223b4bddf0956e4713",
    ),
    (
        "restore-cap",
        "cf461389c440fce52418ca3c26765c12df49c4028f3fe97cb46a53041e7785c5",
    ),
];

const MI_RECEIPT: &str = "ec891232e4f2835d14a32a0e04933434b946465deadfff6a9e4bf760217003df";
const MI_LABELS: &str = "e092a7d31f53cdec30192432a7cf4c297160ea0f28336761a398595273016a51";
const NC_RECEIPT: &str = "54c3de4f5b9946836f4fad6ac280b3203bc58f06a739d3cb12cc56a41e81d1f3";
const NC_LABELS: &str = "2c9dd76cc28c1c9387fd43cae00640c32b2ff370433ff77989e3b00c92ef8e98";

fn request(name: &str) -> (String, String) {
    if matches!(name, "mirror-mi" | "mirror-nc") {
        return (
            "mirror.twin-f3-eval".into(),
            "fwaste-mirror twin-f3-eval --markets /dev/stdin --compare-pairs".into(),
        );
    }
    let state = match name {
        "freeze-nc" | "join-nc" | "cap" | "withdrawal" | "restore-cap" => "NC",
        _ => "MI",
    };
    let (receipt, labels) = if state == "NC" {
        (NC_RECEIPT, NC_LABELS)
    } else {
        (MI_RECEIPT, MI_LABELS)
    };
    let op = match name {
        "freeze-mi" | "freeze-nc" | "early-label" => "freeze",
        "compare" | "changed-draw" | "missing-pair" | "recover" | "cap" | "withdrawal"
        | "restore-cap" => "review",
        _ => "join",
    };
    let predictions = match name {
        "early-label" => "early",
        "endpoint" | "geometry" | "flag" | "lost" => name,
        _ => state,
    };
    let verb = format!("reference.f3-{op}");
    let mut command =
        format!("python3 -I -B tools/decision_checks/f3_review.py {op} {predictions}.predictions");
    if op == "freeze" {
        return (verb, command);
    }
    if name != "unsealed" {
        let (file, pin) = match name {
            "late-authorization" => (
                "late",
                "b2752158ab451fbb1fc73087eb781abdc0523c6e8db90066b84ab2fb0a402e4d",
            ),
            _ => (state, receipt),
        };
        let cut = if name == "late-cut" {
            "2026-03-11"
        } else {
            "2026-01-04"
        };
        command.push_str(&format!(
            " --receipt {file}.receipt --receipt-pin sha256:{pin} --registered-by {cut}T00:00:00Z"
        ));
    }
    // The swap attacks the original pin. The other faults are present in
    // independently pinned releases and must fail even with a valid digest.
    let (release, pin) = match name {
        "renamed" => (
            name,
            "6cb93c088415f6bb73e3ec1d26c30cb2e53af809f0f046f5718777cdeedf45e3",
        ),
        "missing" => (
            name,
            "e9128ad797a6326983d2cfa675d5f0bef41717356ecd0a042b24412167f96747",
        ),
        "repeated" => (
            name,
            "2ad8baec2118419b8a0861e088fbac70524eb4b3cb125d1c51742c5226d11b92",
        ),
        "swapped" => (name, labels),
        "stale" => (
            name,
            "29fbc9d67bc8075516c4fcec70e54d2160b7d97f89ed383267905d1cc1bcd9f3",
        ),
        "shared" => (
            name,
            "dc6407f06d20823cb637420b0c9382f4086f38a1abf655688af0e5888a6409e9",
        ),
        _ => (state, labels),
    };
    command.push_str(&format!(
        " --labels {release}.labels --labels-pin sha256:{pin} --as-of 2026-12-02T00:00:00Z"
    ));
    if op == "review" {
        let report = if name == "changed-draw" {
            "changed"
        } else {
            state
        };
        command.push_str(&format!(" --report {report}.mirror"));
        let copy = match name {
            "missing-pair" => Some("incomplete"),
            "withdrawal" => Some("narrow"),
            "recover" | "restore-cap" => Some(state),
            _ => None,
        };
        if let Some(file) = copy {
            command.push_str(&format!(" --check-review {file}.review"));
        }
    }
    (verb, command)
}

fn refusal(name: &str) -> Option<(u8, u16, &'static str)> {
    const REPLAY: &str =
        "Restore the reviewed files and replay them against the independently retained pins.";
    Some(match name {
        "early-label" | "flag" | "lost" => (
            8,
            531,
            "Restore the original pre-label inputs. Register a new prediction separately before any new labels arrive.",
        ),
        "unsealed" | "late-cut" => (
            4,
            216,
            "Obtain the independent receipt and its trusted archive cut from before the first label release.",
        ),
        "late-authorization" => (
            7,
            250,
            "Supply authorization already in force at registration and still valid at review.",
        ),
        "endpoint" | "geometry" | "renamed" | "missing" | "repeated" | "missing-pair"
        | "withdrawal" => (8, 531, REPLAY),
        "swapped" => (8, 530, REPLAY),
        "stale" => (
            4,
            231,
            "Use a review cut covered by the authorized original release.",
        ),
        "shared" => (
            3,
            251,
            "Use independent holdout evidence and retain all shared-source exclusions.",
        ),
        "changed-draw" => (
            8,
            531,
            "Run fwaste-mirror twin-f3-eval --compare-pairs on the original markets. Keep the direct result until every draw agrees.",
        ),
        _ => return None,
    })
}

pub(in crate::e2e) fn inventory() -> Vec<Answer> {
    REPLIES
        .iter()
        .map(|&(name, pin)| {
            let (verb, command) = request(name);
            let mut step = json!({"bead":"BD-228","step":name,"command":command,"verb":verb,
            "exit_code":0,"refusal_codes":[],"next_actions":[]});
            if let Some((status, code, why)) = refusal(name) {
                step["exit_code"] = json!(status);
                step["refusal_codes"] = json!([format!("FWASTE-REF-{code}")]);
                step["next_actions"] = json!([{"kind":"human","argv":[],"why":why}]);
            }
            Answer {
                step,
                digest: format!("sha256:{pin}"),
            }
        })
        .collect()
}
