//! Reopen exactly one conditional assignment in a separate CLI process.
use super::links::{CLEAN, FAR, NEAR};
use super::source_fixture::digest;
use super::{argv_of, checked_in, cmd_argvs, fresh, site, why};
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::envelope::{Envelope, World};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

const OUT: &str = "reviewer's choice.json";
const CUT: &str = "2026-12-02T00:00:00Z";
const GRANT: &str = "Sim review.json";
const WHO: [&str; 6] = [
    "--world",
    "sim",
    "--principal",
    "reviewer",
    "--mandate",
    GRANT,
];

fn permit(dir: &Path, change: Value) {
    let mut grant = json!({
        "id":"sim.read","desk":"disposal","world":"sim","principal":"reviewer",
        "allowed_verbs":["twin.link.review", "twin.link.stats"],"exposure_limits":[],
        "expires_at_secs":4_102_444_800_i64,"granted_by":"charter","policy_id":"local",
        "policy_quarantined":false
    });
    for (key, value) in change.as_object().unwrap() {
        grant[key] = value.clone();
    }
    fs::write(dir.join(GRANT), to_canonical_bytes(&grant).unwrap()).unwrap();
}

fn run(dir: &Path, step: &str, args: &[&str], status: i32) -> Envelope {
    let (exit, env) = checked_in("GATE-TWIN-04", "BD-038", step, args, Some(dir));
    assert_eq!(exit, status, "{step}: {}", why(&env));
    if status != 0 {
        assert!(!env.next_actions.is_empty(), "{step}");
    }
    env
}

fn plan(dir: &Path, step: &str, out: &str, choice: &str) -> Vec<String> {
    plan_with(dir, step, out, choice, &site::flags())
}

fn plan_with(dir: &Path, step: &str, out: &str, choice: &str, flags: &[String]) -> Vec<String> {
    let mut args = WHO.to_vec();
    args.extend([
        "twin",
        "link",
        "review",
        NEAR,
        "--relation",
        "--disposition",
        choice,
        "--out",
        out,
    ]);
    args.extend(flags[..4].iter().map(String::as_str));
    args.extend(["--as-of", CUT, "--plan"]);
    let preview = run(dir, step, &args, 0);
    assert!(!dir.join(out).exists());
    let report = preview.result.as_ref().unwrap();
    assert_eq!(report["plan"]["written"], false);
    assert_eq!(report["plan"]["commit_supported"], false);
    let review = &report["plan"]["review"];
    assert_eq!(review["certified"], false);
    assert_eq!(review["scenario"]["edge"], NEAR);
    assert_eq!(review["scenario"]["alternatives"], json!([FAR]));
    assert_eq!(review["scenario"]["index_digest"], flags[3]);
    assert_eq!(review["scenario"]["source_cut"], CUT);
    assert_eq!(review["scenario"]["disposition"], choice);
    assert_eq!(
        review["scenario"]["mandate_digest"],
        digest(&fs::read(dir.join(GRANT)).unwrap())
    );
    let commands = cmd_argvs(&preview);
    assert_eq!(commands.len(), 1);
    let write = &commands[0];
    for (flag, value) in [
        ("--mandate", GRANT),
        ("--as-of", CUT),
        ("--out", out),
        ("--world", "sim"),
        ("--principal", "reviewer"),
        ("--review-pin", review["digest"].as_str().unwrap()),
    ] {
        assert!(write.windows(2).any(|w| w == [flag, value]));
    }
    assert!(
        !write
            .iter()
            .any(|word| word == "--plan" || word == "--commit")
    );
    write.clone()
}

fn substitute<'a>(args: &'a [String], flag: &str, value: &'a str) -> Vec<&'a str> {
    let mut words = argv_of(args);
    let pos = words.iter().position(|w| *w == flag).unwrap();
    words[pos + 1] = value;
    words
}

fn pinned<'a>(base: &'a [String], file: &'a str, pin: &'a str) -> Vec<&'a str> {
    let mut args = vec!["twin", "link", "stats"];
    args.extend(base[..4].iter().map(String::as_str));
    args.extend(["--review", file, "--review-pin", pin, "--as-of", CUT]);
    args
}

#[test]
fn a_review_survives_retries_and_only_conditions_the_reported_range() {
    let tmp = fresh("tied-site");
    let dir = &tmp.0;
    permit(dir, json!({}));
    let flags = site::flags();
    let mut plain = vec!["twin", "link", "stats"];
    plain.extend(flags.iter().map(String::as_str));
    let before = run(dir, "raw-queue", &plain, 0).result.unwrap()["link_stats"].take();
    assert_eq!(before["annual_disposal"]["linked"]["lo"]["amount"], "2");
    assert_eq!(before["annual_disposal"]["linked"]["hi"]["amount"], "68");
    for (kind, path, total) in [("assign", OUT, "68"), ("withhold", "withheld.json", "2")] {
        let write = plan(dir, &format!("plan-{kind}"), path, kind);
        let saved = run(dir, &format!("save-{kind}"), &argv_of(&write), 0);
        let bytes = fs::read(dir.join(path)).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            assert_eq!(
                fs::metadata(dir.join(path)).unwrap().permissions().mode() & 0o077,
                0
            );
        }
        let pin = digest(&bytes);
        let record = &saved.result.as_ref().unwrap()["review"];
        assert_eq!(record["digest"], pin);
        assert_eq!(to_canonical_bytes(&record["scenario"]).unwrap(), bytes);
        assert_eq!(record["source_records_changed"], false);
        let again = run(dir, &format!("retry-{kind}"), &argv_of(&write), 0);
        assert_eq!(again.result, saved.result);
        assert_eq!(fs::read(dir.join(path)).unwrap(), bytes);
        let read = cmd_argvs(&saved);
        assert_eq!(read.len(), 1);
        let viewed = run(dir, &format!("effect-{kind}"), &argv_of(&read[0]), 0);
        let mut replay = pinned(&flags, path, &pin);
        replay.extend(["--world", "replay"]);
        let copy = run(dir, &format!("other-{kind}"), &replay, 0);
        assert_eq!(copy.world, World::Replay);
        assert_eq!(copy.result, viewed.result);
        let mut report = viewed.result.unwrap();
        assert_eq!(report["review"], *record);
        let mut stats = report["link_stats"].take();
        let case = stats["annual_disposal"]
            .as_object_mut()
            .unwrap()
            .remove("if_applied")
            .unwrap();
        assert_eq!(case["linked"]["lo"]["amount"], total);
        assert_eq!(case["linked"]["hi"]["amount"], total);
        assert_eq!(case["remaining_reporters"], 0);
        assert_eq!(case["annual_2023"]["amount"], "66");
        assert_eq!(
            stats, before,
            "the original queue and bounds must still be recoverable"
        );
    }
    assert_eq!(
        run(dir, "original-again", &plain, 0).result.unwrap()["link_stats"],
        before
    );
}

#[test]
fn an_absent_annual_filing_cannot_keep_a_complete_cumulative_balance() {
    let tmp = fresh("inconsistent-annual");
    let dir = &tmp.0;
    permit(dir, json!({}));
    let flags = site::flags();
    let mut index: Value = serde_json::from_slice(&fs::read(&flags[1]).unwrap()).unwrap();
    index["hh"]["1000001"]["annual_t"] = Value::Null;
    let bytes = to_canonical_bytes(&index).unwrap();
    let pin = digest(&bytes);
    fs::write(dir.join("sites.json"), bytes).unwrap();
    let mut args = WHO.to_vec();
    args.extend([
        "twin",
        "link",
        "review",
        NEAR,
        "--relation",
        "--disposition",
        "assign",
        "--out",
        OUT,
        "--index",
        "sites.json",
        "--pin",
        &pin,
        "--as-of",
        CUT,
        "--plan",
    ]);
    let refused = run(dir, "inconsistent-balance", &args, 8);
    assert_eq!(refused.refusals[0].code, "FWASTE-REF-530");
    assert!(refused.result.is_none());
    assert!(!dir.join(OUT).exists());
}

#[test]
fn a_decision_preserves_the_filing_quantum_even_when_the_sum_uses_more_places() {
    let mut flags = site::flags();
    let mut index: Value = serde_json::from_slice(&fs::read(&flags[1]).unwrap()).unwrap();
    // An unrelated site sets nine decimal places for the sum. The tied
    // filing has no extra digits. Zero and a missing filing stay distinct.
    index["hh"]["1000003"]["annual_t"] = json!("0.000000001");
    flags[1] = "sites.json".into();
    for (label, filed, quantum, added) in [
        ("tenths", Some("66.3"), "0.1", "68.300000000"),
        ("hundredths", Some("66.30"), "0.01", "68.300000000"),
        ("zero", Some("0.0"), "0.1", "2.000000000"),
        ("absent", None, "", "2.000000000"),
    ] {
        let tmp = fresh("choice-places");
        let dir = &tmp.0;
        permit(dir, json!({}));
        let mut index = index.clone();
        let row = &mut index["hh"]["1000001"];
        row["annual_t"] = json!(filed);
        if filed.is_none() {
            // national.disposal withholds the cumulative balance when
            // 2023 is missing. A filed zero still has a balance.
            row["cumulative_t"] = Value::Null;
            row["balance"] = json!("missing_2023_annual");
            row["missing_years"] = json!([2023]);
        }
        let bytes = to_canonical_bytes(&index).unwrap();
        flags[3] = digest(&bytes);
        fs::write(dir.join(&flags[1]), bytes).unwrap();
        for (decision, total) in [("assign", added), ("withhold", "2.000000000")] {
            let tag = format!("{label}-{decision}");
            let write = plan_with(dir, &format!("{tag}-preview"), decision, decision, &flags);
            let saved = run(dir, &format!("{tag}-save"), &argv_of(&write), 0);
            let read = cmd_argvs(&saved);
            let result = run(dir, &format!("{tag}-read"), &argv_of(&read[0]), 0)
                .result
                .unwrap();
            let mass = &result["link_stats"]["annual_disposal"];
            let applied = &mass["if_applied"];
            let expected = filed.map(|amount| {
                json!({"amount":amount,"quantum":quantum,"unit":"t","basis":"as_disposed"})
            });
            assert_eq!(applied.get("annual_2023"), Some(&json!(expected)), "{tag}");
            assert_eq!(applied["annual_2023"], mass["pending"][0]["annual_2023"]);
            for endpoint in ["lo", "hi"] {
                assert_eq!(
                    applied["linked"][endpoint],
                    json!({"amount":total,"quantum":"0.000000001","unit":"t","basis":"as_disposed"}),
                    "{tag} {endpoint}"
                );
            }
        }
    }
}

#[test]
fn the_saved_request_binds_the_grant_and_never_replaces_an_existing_file() {
    let tmp = fresh("review-mandate");
    let dir = &tmp.0;
    permit(dir, json!({}));
    let proposed = plan(dir, "assign-preview", OUT, "assign");
    let other = plan(dir, "withhold-preview", OUT, "withhold");
    let approved = argv_of(&proposed);
    for (name, flag, value, code, refusal) in [
        ("changed-world", "--world", "reality", 7, "FWASTE-REF-300"),
        ("tenant", "--world", "shadow", 7, "FWASTE-REF-300"),
        ("replay", "--world", "replay", 7, "FWASTE-REF-300"),
        ("wrong-reader", "--principal", "other", 7, "FWASTE-REF-301"),
        (
            "changed-choice",
            "--disposition",
            "withhold",
            8,
            "FWASTE-REF-530",
        ),
        (
            "changed-date",
            "--as-of",
            "2026-12-03T00:00:00Z",
            8,
            "FWASTE-REF-530",
        ),
    ] {
        let blocked = run(dir, name, &substitute(&proposed, flag, value), code);
        assert_eq!(blocked.refusals[0].code, refusal);
        assert!(!dir.join(OUT).exists());
    }
    let no_grant = run(
        dir,
        "no-grant",
        &[
            "twin",
            "link",
            "review",
            NEAR,
            "--index",
            "absent",
            "--pin",
            "no",
            "--out",
            OUT,
            "--disposition",
            "assign",
            "--plan",
        ],
        7,
    );
    assert_eq!(no_grant.refusals[0].code, "FWASTE-REF-301");
    let mut unpinned = approved.clone();
    let i = unpinned.iter().position(|v| *v == "--review-pin").unwrap();
    unpinned.drain(i..i + 2);
    let blocked = run(dir, "not-reviewed", &unpinned, 2);
    assert!(why(&blocked).contains("--plan"));
    for (name, edge, exit) in [("not-tied", CLEAN, 2), ("defect", FAR, 4)] {
        let mut changed = unpinned.clone();
        let pos = changed.iter().position(|v| *v == NEAR).unwrap();
        changed[pos] = edge;
        changed.push("--plan");
        let blocked = run(dir, name, &changed, exit);
        if edge == FAR {
            assert_eq!(blocked.refusals[0].code, "FWASTE-REF-903");
        }
        assert!(!dir.join(OUT).exists());
    }
    for (name, change, exit, refusal) in [
        (
            "scope",
            json!({"allowed_verbs":["twin.link.stats"]}),
            7,
            "FWASTE-REF-301",
        ),
        ("expired", json!({"expires_at_secs":1}), 7, "FWASTE-REF-301"),
        (
            "quarantined",
            json!({"policy_quarantined":true}),
            7,
            "FWASTE-REF-306",
        ),
        (
            "other-policy",
            json!({"policy_id":"another"}),
            8,
            "FWASTE-REF-530",
        ),
    ] {
        permit(dir, change);
        let blocked = run(dir, name, &approved, exit);
        assert_eq!(blocked.refusals[0].code, refusal);
        assert!(!dir.join(OUT).exists());
    }
    permit(dir, json!({}));
    run(dir, "authorized", &approved, 0);
    let first = fs::read(dir.join(OUT)).unwrap();
    let conflict = run(dir, "intervening", &argv_of(&other), 8);
    assert_eq!(conflict.refusals[0].code, "FWASTE-REF-530");
    assert_eq!(fs::read(dir.join(OUT)).unwrap(), first);
    permit(dir, json!({"allowed_verbs":["twin.link.review"]}));
    let narrow = plan(dir, "narrow", "mine", "assign");
    let written = run(dir, "no-stats", &argv_of(&narrow), 0);
    assert!(cmd_argvs(&written).is_empty());
    assert!(why(&written).contains("twin.link.stats"));
}

#[test]
fn a_matching_digest_cannot_move_a_choice_to_another_group_or_earlier_cut() {
    let tmp = fresh("review-reopen");
    let dir = &tmp.0;
    permit(dir, json!({}));
    let request = plan(dir, "reviewed", OUT, "assign");
    run(dir, "published", &argv_of(&request), 0);
    let bytes = fs::read(dir.join(OUT)).unwrap();
    let pin = digest(&bytes);
    let flags = site::flags();
    let args = pinned(&flags, OUT, &pin);
    let bad = digest(b"not the review");
    let denied = run(dir, "bad-pin", &pinned(&flags, OUT, &bad), 8);
    assert_eq!(denied.refusals[0].code, "FWASTE-REF-530");
    for (name, field, value) in [
        ("peer", "alternatives", json!([])),
        ("damaged", "edge", json!(FAR)),
        ("group", "reporter", json!("1000002")),
        ("source", "index_digest", json!(bad)),
        ("before-source", "source_cut", json!("2020-01-01T00:00:00Z")),
        ("geography", "scope", json!("bd-000")),
        ("live", "world", json!("reality")),
        ("credit", "certified", json!(true)),
        ("action", "disposition", json!("approve")),
    ] {
        let mut obj: Value = serde_json::from_slice(&bytes).unwrap();
        obj[field] = value;
        let changed = to_canonical_bytes(&obj).unwrap();
        assert_ne!(changed, bytes);
        fs::write(dir.join(name), &changed).unwrap();
        let failed = run(dir, name, &pinned(&flags, name, &digest(&changed)), 8);
        assert_eq!(failed.refusals[0].code, "FWASTE-REF-530");
        assert!(failed.result.is_none());
    }
    let mut old = args.clone();
    *old.last_mut().unwrap() = &flags[5];
    let denied = run(dir, "future", &old, 5);
    assert_eq!(denied.refusals[0].code, "FWASTE-REF-253");
    let mut outside = args.clone();
    outside.extend(["--state", "CA"]);
    run(dir, "other-state", &outside, 2);
    let mut wrong_world = args.clone();
    wrong_world.extend(["--world", "reality"]);
    let denied = run(dir, "reality", &wrong_world, 7);
    assert_eq!(denied.refusals[0].code, "FWASTE-REF-300");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(OUT, dir.join("alias")).unwrap();
        run(dir, "linked-file", &pinned(&flags, "alias", &pin), 8);
    }
    let mut later = args.clone();
    *later.last_mut().unwrap() = "2026-12-03T00:00:00Z";
    let result = run(dir, "later", &later, 0).result.unwrap();
    assert_eq!(result["review"]["scenario"]["source_cut"], CUT);
    assert_eq!(result["review"]["digest"], pin);
    let mut preview = args;
    preview.push("--plan");
    assert_eq!(
        run(dir, "pinned-preview", &preview, 0).result.unwrap()["plan"]["review_pin"],
        pin
    );
    assert_eq!(fs::read(dir.join(OUT)).unwrap(), bytes);
}
