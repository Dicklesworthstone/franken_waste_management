//! Follow the actual argv from each pinned reader in a fresh process.
use super::{argv_of, checked_in, cmd_argvs, fresh, geo, site, source_fixture, state, why};
use fwaste_wire::envelope::{Envelope, NextAction, NextActionKind, World};
use serde_json::json;
use std::fs;
use std::path::Path;

const GRANT: &str = "reviewer's grant.json";
const WHO: [&str; 6] = [
    "--world",
    "shadow",
    "--principal",
    "reviewer",
    "--mandate",
    GRANT,
];

fn permit(dir: &Path, verbs: &[&str]) {
    let grant = json!({
        "id":"mandate.reader","desk":"disposal","world":"shadow","principal":"reviewer",
        "allowed_verbs":verbs,"exposure_limits":[],"expires_at_secs":4_102_444_800i64,
        "granted_by":"charter.lead","policy_id":"policy.reader","policy_quarantined":false
    });
    fs::write(dir.join(GRANT), grant.to_string()).unwrap();
}

fn run(dir: &Path, step: &str, args: &[&str], want: i32) -> Envelope {
    let (exit, env) = checked_in("GATE-AUTH-01", "BD-033", step, args, Some(dir));
    assert_eq!(exit, want, "{step}: {}", why(&env));
    assert_eq!(env.world, World::Shadow);
    assert_eq!(env.principal.as_deref(), Some("reviewer"));
    assert_eq!(env.mandate.as_deref(), Some("mandate.reader"));
    if let Some(refusal) = env.refusals.first() {
        assert!(env.next_actions.contains(&refusal.next));
    }
    env
}

fn follow(dir: &Path, step: &str, next: &NextAction, origin: &Envelope, want: i32) -> Envelope {
    assert_eq!(next.kind, NextActionKind::Cmd, "{}", next.why);
    assert_eq!(next.argv[0], "fwaste");
    let env = run(dir, step, &argv_of(&next.argv), want);
    assert_eq!(env.as_of, origin.as_of);
    env
}

fn ask(dir: &Path, step: &str, words: &[&str], flags: &[String], want: i32) -> Envelope {
    let mut args = WHO.to_vec();
    args.extend_from_slice(words);
    args.extend(flags.iter().map(String::as_str));
    run(dir, step, &args, want)
}

#[test]
fn an_imported_pair_is_missing_until_it_arrives_and_must_still_match_both_pins() {
    let author = fresh("site-author");
    let guest = fresh("site-reviewer");
    let mut files = state::flags();
    let index = fs::read(&files[1]).unwrap();
    let cards = fs::read(&files[5]).unwrap();
    files[1] = "pilot index.json".into();
    files[5] = "state evidence.json".into();
    fs::write(author.0.join(&files[1]), &index).unwrap();
    fs::write(author.0.join(&files[5]), &cards).unwrap();
    permit(&author.0, &["site.show"]);
    let preview = ask(
        &author.0,
        "plan-pair",
        &["site", "show", "lmop:24", "--set", "--plan"],
        &files,
        0,
    );
    let action = &preview.next_actions[0];
    let expected = follow(&author.0, "original-pair", action, &preview, 0);
    assert!(!action.argv.iter().any(|a| a.contains('/')));
    let retry = |name: &str, want: i32| follow(&guest.0, name, action, &preview, want);
    permit(&guest.0, &["site.search"]);
    assert_eq!(
        retry("no-import-authority", 7).refusals[0].code,
        "FWASTE-REF-301"
    );
    permit(&guest.0, &["site.show"]);
    let absent = |name: &str, which: &str| {
        let env = retry(name, 5);
        assert_eq!(env.refusals[0].code, "FWASTE-REF-253");
        assert!(why(&env).contains(which));
        assert!(env.result.is_none() && env.receipts.is_empty());
    };
    absent("need-index", "--index");
    let mut wrong = files.clone();
    wrong[3] = "sha256:bad".to_string();
    let bad = ask(
        &guest.0,
        "malformed-before-import",
        &["site", "show", "lmop:24", "--set", "--plan"],
        &wrong,
        8,
    );
    assert_eq!(bad.refusals[0].code, "FWASTE-REF-530");
    fs::write(guest.0.join(&files[1]), &index).unwrap();
    absent("need-state-release", "--cards");
    let destination = guest.0.join(&files[5]);
    fs::write(&destination, b"unverified").unwrap();
    assert_eq!(
        retry("substituted-evidence", 8).refusals[0].code,
        "FWASTE-REF-530"
    );
    fs::write(&destination, &cards).unwrap();
    assert_eq!(retry("verified-release", 0), expected);
    fs::write(guest.0.join(&files[1]), b"different").unwrap();
    assert_eq!(
        retry("different-index", 8).refusals[0].code,
        "FWASTE-REF-530"
    );
    fs::write(guest.0.join(&files[1]), &index).unwrap();
    assert_eq!(retry("restored-index", 0), expected);
    #[cfg(unix)]
    {
        fs::rename(&destination, guest.0.join("original cards")).unwrap();
        std::os::unix::fs::symlink("not present", &destination).unwrap();
        assert_eq!(
            retry("dangling-release-link", 8).refusals[0].code,
            "FWASTE-REF-530"
        );
    }
}

#[test]
fn search_result_actions_need_permission_to_open_the_dated_filing() {
    let scratch = fresh("site-search-grant");
    let dir = &scratch.0;
    let words = ["site", "search", "--name", "Example"];
    permit(dir, &["site.search"]);
    let limited = ask(dir, "search-only", &words, &site::flags(), 0);
    assert_eq!(limited.next_actions.len(), 1);
    assert!(cmd_argvs(&limited).is_empty() && why(&limited).contains("site.show"));
    permit(dir, &["site.search", "site.show"]);
    let found = ask(dir, "search-authorized", &words, &site::flags(), 0);
    assert_eq!(found.next_actions.len(), 3);
    let next = &found.next_actions[0];
    let shown = follow(dir, "search-open", next, &found, 0);
    assert_eq!(shown.verb, "site.show");
    assert_eq!(shown.result.unwrap()["site"]["id"], "hh:1000001");
    permit(dir, &["site.search"]);
    let denied = follow(dir, "search-revoked", next, &found, 7);
    assert_eq!(denied.refusals[0].code, "FWASTE-REF-301");
    assert!(denied.result.is_none());
}

#[test]
fn search_keeps_the_record_pins_but_grants_no_state_read() {
    let scratch = fresh("paired-search-grant");
    let dir = &scratch.0;
    let files = state::flags();
    let words = ["site", "search", "--id", "lmop:24"];
    permit(dir, &["site.search"]);
    let limited = ask(dir, "paired-search-only", &words, &files, 0);
    assert!(cmd_argvs(&limited).is_empty() && why(&limited).contains("site.show"));
    let report = limited.result.unwrap();
    assert_eq!(report["search"]["hits"][0]["id"], "lmop:24");
    assert!(report.get("site").is_none());
    assert!(report.get("owner").is_none());
    assert!(!report.to_string().contains("Example Operator LLC"));
    permit(dir, &["site.search", "site.show"]);
    let found = ask(dir, "paired-search", &words, &files, 0);
    assert_eq!(found.next_actions.len(), 1);
    let next = &found.next_actions[0];
    for pair in files.as_chunks::<2>().0 {
        assert_eq!(next.argv.windows(2).filter(|w| *w == pair).count(), 1);
    }
    let shown = follow(dir, "paired-open", next, &found, 0);
    assert!(cmd_argvs(&shown).is_empty());
    assert!(why(&shown).contains("set.show") && why(&shown).contains("owner.show"));
    let value = shown.result.unwrap();
    assert_eq!(value["site"]["id"], "lmop:24");
    assert_eq!(
        value["site"]["remaining"]["state_evidence"]["comparison"]["gap_st"],
        "856"
    );
    permit(dir, &["site.search"]);
    let denied = follow(dir, "paired-revoked", next, &found, 7);
    assert_eq!(denied.refusals[0].code, "FWASTE-REF-301");
    assert!(denied.result.is_none());
}

#[test]
fn option_shaped_paths_survive_the_whole_site_investigation() {
    let scratch = fresh("literal-pins");
    let dir = &scratch.0;
    let inputs = state::flags();
    fs::copy(&inputs[1], dir.join("--plan")).unwrap();
    fs::copy(&inputs[5], dir.join("-h")).unwrap();
    let flags = vec![
        "--index=--plan".into(),
        "--pin".into(),
        inputs[3].clone(),
        "--cards=-h".into(),
        "--cards-pin".into(),
        inputs[7].clone(),
        "--as-of".into(),
        inputs[9].clone(),
    ];
    permit(
        dir,
        &[
            "site.search",
            "site.show",
            "owner.show",
            "set.show",
            "twin.conflict.show",
            "twin.card.export",
        ],
    );
    let found = ask(
        dir,
        "literal-find",
        &["site", "search", "--id", "lmop:24"],
        &flags,
        0,
    );
    let open = |step: &str, action: &NextAction, from: &Envelope| {
        for token in ["--index=--plan", "--cards=-h"] {
            assert!(action.argv.iter().any(|word| word == token), "{step}");
        }
        assert!(
            !action
                .argv
                .iter()
                .any(|w| matches!(w.as_str(), "--plan" | "-h" | "--commit"))
        );
        follow(dir, step, action, from, 0)
    };
    let shown = open("literal-read", &found.next_actions[0], &found);
    assert_eq!(shown.result.as_ref().unwrap()["site"]["id"], "lmop:24");
    let set = open("literal-set", &shown.next_actions[0], &shown);
    let names = open("literal-owner", &shown.next_actions[1], &shown);
    assert_eq!(names.result.unwrap()["owner"]["site"]["id"], "lmop:24");
    let details = set.result.as_ref().unwrap();
    let inspect = serde_json::from_value(details["task"]["next"].clone()).unwrap();
    let gap = open("literal-gap", &inspect, &set);
    assert_eq!(
        gap.result.unwrap()["state_evidence"],
        details["state_evidence"]
    );
    let words = [
        "twin",
        "card",
        "export",
        "2000004",
        "--out=--commit",
        "--plan",
    ];
    let before = ask(dir, "literal-preview", &words, &flags, 0);
    assert!(!dir.join("--commit").exists());
    let save = &before.next_actions[0];
    assert!(save.argv.iter().any(|w| w == "--out=--commit"));
    let done = open("literal-write", save, &before);
    assert_eq!(
        done.result.as_ref().unwrap()["export"]["digest"],
        source_fixture::digest(&fs::read(dir.join("--commit")).unwrap())
    );
    let again = open("literal-withheld", &done.next_actions[0], &done);
    assert_eq!(
        again.result.unwrap()["state_evidence"],
        details["state_evidence"]
    );
}

#[test]
fn a_site_review_keeps_both_pins_and_only_the_applicable_conditions() {
    let scratch = fresh("site-evidence-grant");
    let dir = &scratch.0;
    let words = [
        "site",
        "show",
        "lmop:24",
        "--set",
        "--max-age-days",
        "2000",
        "--capacity-band-bps",
        "25",
    ];
    let files = state::flags();
    permit(dir, &["site.show"]);
    let limited = ask(dir, "site-limited", &words, &files, 0);
    assert!(cmd_argvs(&limited).is_empty());
    assert!(why(&limited).contains("set.show") && why(&limited).contains("owner.show"));
    permit(
        dir,
        &["site.show", "owner.show", "set.show", "twin.conflict.show"],
    );
    let site = ask(dir, "site-with-grant", &words, &files, 0);
    let inspect = &site.next_actions[0];
    let role = &site.next_actions[1];
    let detailed = follow(dir, "site-drill", inspect, &site, 0);
    let owner = follow(dir, "site-roles", role, &site, 0);
    assert_eq!(owner.verb, "owner.show");
    assert_eq!(detailed.verb, "set.show");
    let result = detailed.result.as_ref().unwrap();
    assert_eq!(
        result["state_evidence"]["comparison"],
        site.result.as_ref().unwrap()["site"]["remaining"]["state_evidence"]["comparison"]
    );
    let next: NextAction = serde_json::from_value(result["task"]["next"].clone()).unwrap();
    for action in [inspect, &next, role] {
        for pair in files.as_chunks::<2>().0 {
            assert_eq!(action.argv.windows(2).filter(|w| *w == pair).count(), 1);
        }
    }
    for flag in [["--max-age-days", "2000"], ["--capacity-band-bps", "25"]] {
        assert!(inspect.argv.windows(2).any(|w| w == flag));
        assert!(next.argv.windows(2).any(|w| w == flag));
        assert!(!role.argv.iter().any(|w| w == flag[0]));
    }
    let conflict = follow(dir, "site-resolver", &next, &detailed, 0);
    assert_eq!(
        conflict.result.unwrap()["state_evidence"],
        result["state_evidence"]
    );
}

#[test]
fn a_point_refusal_cannot_escape_to_an_anonymous_site_read() {
    let scratch = fresh("set-grant");
    let dir = &scratch.0;
    let mut flags = state::flags();
    *flags.last_mut().unwrap() = "2026-12-20T20:36:25Z".into();
    let point = [
        "set",
        "show",
        "remaining:hh:2000004",
        "--point",
        "--capacity-band-bps",
        "25",
    ];
    permit(dir, &["set.show"]);
    let restricted = ask(dir, "set-limited", &point, &flags, 3);
    assert_eq!(restricted.refusals[0].code, "FWASTE-REF-230");
    assert!(cmd_argvs(&restricted).is_empty() && why(&restricted).contains("site.show"));
    permit(dir, &["set.show", "site.show"]);
    let allowed = ask(dir, "set-read", &point, &flags, 3);
    let next = &allowed.refusals[0].next;
    let shown = follow(dir, "set-follow", next, &allowed, 0);
    assert_eq!(shown.verb, "site.show");
    let report = shown.result.unwrap();
    assert_eq!(
        report["site"]["remaining"]["state_evidence"]["set"],
        allowed.result.as_ref().unwrap()["state_evidence"]["set"]
    );
    assert!(
        next.argv
            .windows(2)
            .any(|v| v == ["--capacity-band-bps", "25"])
    );
    permit(dir, &["set.show"]);
    let denied = follow(dir, "set-revoked", next, &allowed, 7);
    assert_eq!(denied.refusals[0].code, "FWASTE-REF-301");
    assert!(denied.result.is_none());
}

#[test]
fn a_task_keeps_authority_even_when_nested_in_another_report() {
    let scratch = fresh("task-grant");
    let dir = &scratch.0;
    let words = ["twin", "tasks", "--state", "ca"];
    permit(dir, &["twin.tasks"]);
    let queue = ask(dir, "tasks-limited", &words, &state::flags(), 0)
        .result
        .unwrap();
    let tasks = queue["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 2);
    for task in tasks {
        assert_eq!(task["next"]["kind"], "human");
        assert_eq!(task["next"]["argv"], json!([]));
        assert!(
            task["next"]["why"]
                .as_str()
                .unwrap()
                .contains("twin.conflict.show")
        );
    }
    permit(dir, &["twin.tasks", "twin.conflict.show"]);
    let queue = ask(dir, "tasks-allowed", &words, &state::flags(), 0);
    let task = &queue.result.as_ref().unwrap()["tasks"][1];
    let next: NextAction = serde_json::from_value(task["next"].clone()).unwrap();
    let detail = follow(dir, "task-conflict", &next, &queue, 0);
    assert_eq!(detail.verb, "twin.conflict.show");
    assert_eq!(&detail.result.unwrap()["task"], task);
}

#[test]
fn federal_links_and_travel_paths_use_their_original_pins_and_cut() {
    let scratch = fresh("links-grant");
    let dir = &scratch.0;
    let words = ["twin", "link", "review", "lmop:8/hh:1000001", "--relation"];
    permit(dir, &["twin.link.review", "site.show"]);
    let link = ask(dir, "link-allowed", &words, &site::flags(), 4);
    assert_eq!(link.refusals[0].code, "FWASTE-REF-903");
    let site = follow(dir, "link-site", &link.refusals[0].next, &link, 0);
    assert_eq!(site.result.unwrap()["site"]["id"], "lmop:8");

    let list = ["geo", "snapshot", "list", "--as-of", "2026-07-01T00:00:00Z"];
    permit(dir, &["geo.snapshot.list", "geo.snapshot.show"]);
    let found = ask(dir, "travel-list", &list, &geo::flags(), 0);
    let selected = follow(dir, "travel-selected", &found.next_actions[0], &found, 0);
    assert_eq!(
        selected.result.as_ref().unwrap()["snapshot"],
        found.result.as_ref().unwrap()["snapshots"][0]
    );
    assert!(cmd_argvs(&selected).is_empty() && why(&selected).contains("market.paths"));
    permit(
        dir,
        &["geo.snapshot.list", "geo.snapshot.show", "market.paths"],
    );
    let selected = follow(dir, "travel-again", &found.next_actions[0], &found, 0);
    let paths = follow(dir, "travel-paths", &selected.next_actions[0], &selected, 0);
    assert_eq!(paths.verb, "market.paths");
    assert!(cmd_argvs(&paths).is_empty() && why(&paths).contains("geo.time"));
}

#[test]
fn a_travel_preview_and_its_recovery_recheck_the_original_grant() {
    let scratch = fresh("price-dates");
    let dir = &scratch.0;
    let mut words = [
        "market",
        "paths",
        "--origin",
        "cell-17",
        "--as-of",
        "2026-06-30T23:59:59Z",
        "--plan",
    ];
    let network = geo::flags();
    permit(dir, &["market.paths"]);
    let limited = ask(dir, "no-list", &words, &network, 5);
    assert_eq!(limited.refusals[0].code, "FWASTE-REF-253");
    assert!(cmd_argvs(&limited).is_empty() && why(&limited).contains("geo.snapshot.list"));
    permit(dir, &["market.paths", "geo.snapshot.list"]);
    let early = ask(dir, "prior-roads", &words, &network, 5);
    let action = &early.refusals[0].next;
    let roads = follow(dir, "inspect-roads", action, &early, 0);
    assert_eq!(roads.verb, "geo.snapshot.list");
    assert!(cmd_argvs(&roads).is_empty());
    permit(dir, &["market.paths"]);
    let (exit, denied) = checked_in(
        "GATE-AUTH-01",
        "BD-033",
        "lost-list",
        &argv_of(&action.argv),
        Some(dir),
    );
    assert_eq!(exit, 7);
    assert_eq!(denied.refusals[0].code, "FWASTE-REF-301");
    words[5] = "2026-07-01T00:00:00Z";
    let ready = ask(dir, "price-plan", &words, &network, 0);
    let read = &ready.next_actions[0];
    let prices = follow(dir, "read-prices", read, &ready, 0);
    assert_eq!(prices.verb, "market.paths");
    assert!(cmd_argvs(&prices).is_empty() && why(&prices).contains("geo.time"));
    permit(dir, &["geo.snapshot.list"]);
    let (exit, denied) = checked_in(
        "GATE-AUTH-01",
        "BD-033",
        "lost-prices",
        &argv_of(&read.argv),
        Some(dir),
    );
    assert_eq!(exit, 7);
    assert_eq!(denied.refusals[0].code, "FWASTE-REF-301");
}

#[test]
fn a_card_preview_rechecks_authority_and_predicts_the_exact_redacted_file() {
    let scratch = fresh("card-review");
    let dir = &scratch.0;
    let name = "client's card.json";
    let file = dir.join(name);
    let words = ["twin", "card", "export", "2000004", "--out", name, "--plan"];
    permit(dir, &["twin.card.export"]);
    let plan = ask(dir, "card-ready", &words, &state::flags(), 0);
    assert!(!file.exists());
    assert!(plan.receipts.is_empty() && plan.plan_digest.is_none());
    let report = plan.result.as_ref().unwrap();
    assert_eq!(report["export_authorized"], false);
    assert!(report.get("export").is_none());
    let preview = &report["plan"];
    assert_eq!(preview["written"], false);
    assert_eq!(preview["verbs"], json!(["twin.card.export"]));
    assert_eq!(preview["effects"], json!([]));
    assert_eq!(preview["export"]["site"], "hh:2000004");
    assert_eq!(preview["out_pin"], "absent");
    assert!(preview["export"]["replaced"].is_null());
    let omitted = preview["export"]["withheld"].as_array().unwrap();
    assert_eq!(omitted.len(), 3);
    for release in omitted {
        assert_eq!(
            release["fields"],
            json!([
                "remaining_capacity",
                "measured_on",
                "permit_records",
                "owner_and_operator_names",
                "comparison_with_federal_filing"
            ])
        );
    }
    let next = &plan.next_actions[0];
    assert!(next.argv.windows(2).any(|w| w == ["--out-pin", "absent"]));
    permit(dir, &["site.show"]);
    let denied = follow(dir, "card-revoked", next, &plan, 7);
    assert_eq!(denied.refusals[0].code, "FWASTE-REF-301");
    assert!(denied.result.is_none());
    assert!(!serde_json::to_string(&denied).unwrap().contains(name));
    assert!(!file.exists());
    permit(dir, &["twin.card.export"]);
    let written = follow(dir, "card-write", next, &plan, 0);
    assert!(cmd_argvs(&written).is_empty() && why(&written).contains("twin.conflict.show"));
    assert_eq!(written.result.unwrap()["export"], preview["export"]);
    let raw = fs::read(&file).unwrap();
    assert_eq!(source_fixture::digest(&raw), preview["export"]["digest"]);
    let saved: serde_json::Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(saved["state"]["visibility"], "redacted");
    assert!(saved["state"].get("records").is_none());
    let again = ask(dir, "card-replace-preview", &words, &state::flags(), 0);
    assert_eq!(
        again.result.unwrap()["plan"]["export"]["replaced"],
        source_fixture::digest(&raw)
    );
    assert_eq!(fs::read(&file).unwrap(), raw);
}

#[test]
fn the_card_action_binds_the_destination_through_intervening_valid_writes() {
    let scratch = fresh("review-card-destination");
    let dir = &scratch.0;
    permit(dir, &["twin.card.export"]);
    let name = "reviewer's copy.json";
    let path = dir.join(name);
    let words = ["twin", "card", "export", "2000004", "--out", name, "--plan"];
    let early = state::flags();
    let mut later = early.clone();
    let time = later.iter().position(|a| a == "--as-of").unwrap() + 1;
    later[time] = "2026-12-20T20:36:25Z".into();
    let empty = ask(dir, "absent-at-review", &words, &later, 0);
    assert!(!path.exists());
    let mut invalid = later.clone();
    invalid.extend(["--out-pin".into(), "changed".into()]);
    let bad = ask(dir, "malformed-out-pin", &words, &invalid, 2);
    assert!(why(&bad).contains("--out-pin") && !path.exists());
    let reject = |env: Envelope| {
        assert_eq!(env.refusals[0].code, "FWASTE-REF-530");
        assert!(env.result.is_none() && cmd_argvs(&env).is_empty());
        assert!(why(&env).contains("--plan"));
    };
    let mut missing = later.clone();
    missing.extend([
        "--out-pin".into(),
        source_fixture::digest(b"not at this path"),
    ]);
    reject(ask(dir, "gone-at-review", &words, &missing, 8));
    assert!(!path.exists());

    // A different caller creates a *valid* export of this very site.
    ask(dir, "earlier-file", &words[..6], &early, 0);
    let original = fs::read(&path).unwrap();
    let pin = source_fixture::digest(&original);
    reject(follow(dir, "appeared", &empty.next_actions[0], &empty, 8));
    assert_eq!(fs::read(&path).unwrap(), original);
    let mut matching = later.clone();
    matching.extend(["--out-pin".into(), pin.clone()]);
    let reviewed = ask(dir, "new-review", &words, &matching, 0);
    let next = &reviewed.next_actions[0];
    assert_eq!(next.argv.iter().filter(|a| *a == "--out-pin").count(), 1);
    assert!(
        next.argv
            .windows(2)
            .any(|w| w == ["--out-pin", pin.as_str()])
    );
    let plan = &reviewed.result.as_ref().unwrap()["plan"];
    assert_eq!(plan["out_pin"], pin);
    assert_eq!(plan["export"]["replaced"], pin);
    assert_eq!(fs::read(&path).unwrap(), original);
    let applied = follow(dir, "replace-matching", next, &reviewed, 0);
    assert_eq!(applied.result.unwrap()["export"], plan["export"]);
    let changed = fs::read(&path).unwrap();
    assert_ne!(changed, original);
    assert_eq!(source_fixture::digest(&changed), plan["export"]["digest"]);
    reject(follow(dir, "changed-again", next, &reviewed, 8));
    reject(ask(dir, "changed-at-review", &words, &matching, 8));
    assert_eq!(fs::read(&path).unwrap(), changed);
}

#[test]
fn an_unusable_destination_or_a_missing_card_cannot_pass_preview() {
    let scratch = fresh("card-blocked");
    let dir = &scratch.0;
    let flags = state::flags();
    permit(dir, &["twin.card.export"]);
    let name = "protected.txt";
    let good = ["twin", "card", "export", "2000004", "--out", name, "--plan"];
    let early = ask(dir, "card-before", &good, &flags, 0);
    fs::write(dir.join(name), b"keep").unwrap();
    follow(dir, "card-late-file", &early.next_actions[0], &early, 2);
    for (step, id, dest, exit) in [
        ("card-other", "2000004", name, 2),
        ("card-parent", "2000004", "missing/out.json", 5),
        ("card-missing", "9999999", "unknown.json", 5),
    ] {
        let argv = ["twin", "card", "export", id, "--out", dest, "--plan"];
        let blocked = ask(dir, step, &argv, &flags, exit);
        let direct = ask(dir, &format!("{step}-write"), &argv[..6], &flags, exit);
        assert_eq!(blocked.refusals, direct.refusals);
        assert!(blocked.result.is_none() && cmd_argvs(&blocked).is_empty());
        for answer in [blocked, direct] {
            assert!(!serde_json::to_string(&answer).unwrap().contains(dest));
        }
    }
    let mut changed = flags.clone();
    changed[3] = format!("sha256:{}", "0".repeat(64));
    let bad = ask(dir, "card-stale", &good, &changed, 8);
    assert_eq!(bad.refusals[0].code, "FWASTE-REF-530");
    assert!(cmd_argvs(&bad).is_empty());
    assert_eq!(fs::read(dir.join(name)).unwrap(), b"keep");
    assert!(!dir.join("missing").exists() && !dir.join("unknown.json").exists());
}

#[test]
fn denied_use_reopens_the_same_release_only_to_inspect_its_local_rights() {
    let scratch = fresh("source-grant");
    let dir = &scratch.0;
    let (catalog, rights) = source_fixture::expected();
    let raw = serde_json::to_vec(&catalog).unwrap();
    let pin = source_fixture::digest(&raw);
    fs::write(dir.join("catalog.json"), raw).unwrap();
    fs::write(
        dir.join("rights.json"),
        serde_json::to_vec(&rights).unwrap(),
    )
    .unwrap();
    permit(dir, &["source.rights"]);
    for (intended, code) in [
        ("internal_t1_lane", "FWASTE-REF-252"),
        ("redistribute_derived_database", "FWASTE-REF-250"),
    ] {
        let words = [
            "source",
            "rights",
            source_fixture::ISOLATED,
            "--catalog",
            ".",
            "--pin",
            &pin,
            "--as-of",
            source_fixture::CUT,
            "--valid-at",
            "2026-01-07",
            "--max-age-days",
            "20",
            "--use",
            intended,
        ];
        let denied = preview(dir, intended, &words, &[], 7);
        assert_eq!(denied.refusals[0].code, code);
        assert!(denied.result.is_none());
        let next = &denied.refusals[0].next;
        assert!(!next.argv.iter().any(|s| s == "--use"));
        let local = follow(dir, "show-local-route", next, &denied, 0)
            .result
            .unwrap();
        assert_eq!(local["source"]["use"], "internal_t3_isolated_lane");
        assert_eq!(local["catalog_digest"], pin);
        assert_eq!(local["valid_at"], "2026-01-07");
    }
    let words = [
        "source",
        "rights",
        source_fixture::ISOLATED,
        "--catalog",
        ".",
        "--pin",
        &pin,
        "--as-of",
        source_fixture::CUT,
        "--valid-at",
        "2026-01-07",
    ];
    let planned = preview(dir, "rights-local", &words, &[], 0);
    let result = planned.result.unwrap();
    assert!(result.get("source").is_none());
    assert_eq!(result["plan"]["pin"], pin);
    assert!(result["plan"].get("cards_pin").is_none());
}

fn preview(dir: &Path, name: &str, words: &[&str], files: &[String], exit: i32) -> Envelope {
    let read = ask(dir, name, words, files, exit);
    let args = [&["--plan"][..], words].concat();
    let planned = ask(dir, &format!("{name}-plan"), &args, files, exit);
    if exit != 0 {
        // Partial results, including conflicting sets, belong to the refusal.
        assert_eq!(planned, read, "{name}");
        return planned;
    }
    let result = planned.result.as_ref().unwrap();
    assert_eq!(result["plan"]["verbs"], json!([read.verb]));
    assert_eq!(result["plan"]["ready"], true);
    assert_eq!(result["plan"]["expected_exit"], 0);
    assert_eq!(result["plan"]["expected_refusals"], json!([]));
    assert_eq!(result["plan"]["effects"], json!([]));
    assert_eq!(result["plan"]["admissions"], json!([]));
    assert_eq!(result["plan"]["commit_supported"], false);
    assert!(planned.plan_digest.is_none() && planned.receipts.is_empty());
    assert_eq!(planned.next_actions.len(), 1);
    let next = &planned.next_actions[0];
    assert!(
        !next
            .argv
            .iter()
            .any(|s| matches!(s.as_str(), "--plan" | "--commit"))
    );
    assert_eq!(
        follow(dir, &format!("{name}-follow"), next, &planned, 0),
        read
    );
    planned
}

#[test]
fn a_read_preview_rechecks_both_pins_and_authority_at_the_same_cut() {
    let scratch = fresh("plan-pinned");
    let dir = &scratch.0;
    let files = state::flags();
    let cards = "reviewed records.json";
    // A flag-shaped file must stay a value when the preview is followed.
    fs::copy(&files[1], dir.join("--plan")).unwrap();
    fs::copy(&files[5], dir.join(cards)).unwrap();
    let words = [
        "site",
        "show",
        "lmop:24",
        "--set",
        "--max-age-days",
        "2000",
        "--capacity-band-bps",
        "25",
        "--index=--plan",
        "--pin",
        &files[3],
        "--cards",
        cards,
        "--cards-pin",
        &files[7],
        "--as-of",
        "2026-12-20T20:36:24Z",
    ];
    permit(dir, &["site.show"]);
    let planned = preview(dir, "paired", &words, &[], 0);
    let result = planned.result.as_ref().unwrap();
    assert!(result.get("site").is_none() && result.get("state_file").is_none());
    assert_eq!(result["plan"]["pin"], files[3]);
    assert_eq!(result["plan"]["cards_pin"], files[7]);
    assert_eq!(fs::read_dir(dir).unwrap().count(), 3);
    let next = &planned.next_actions[0];
    assert!(next.argv.iter().any(|w| w == "--index=--plan"));
    permit(dir, &["owner.show"]);
    let revoked = follow(dir, "paired-revoked", next, &planned, 7);
    assert_eq!(revoked.refusals[0].code, "FWASTE-REF-301");
    permit(dir, &["site.show"]);
    fs::write(dir.join(cards), b"{}").unwrap();
    let changed = follow(dir, "paired-changed", next, &planned, 8);
    assert_eq!(changed.refusals[0].code, "FWASTE-REF-530");
    assert_eq!(preview(dir, "paired-expired", &words, &[], 8), changed);
}

#[test]
fn evidence_plans_preserve_usage_cuts_conflict_witnesses_and_recovery() {
    let scratch = fresh("plan-checks");
    let dir = &scratch.0;
    permit(dir, &["site.show", "set.show", "twin.link.review"]);
    let files = state::flags();
    let site = ["site", "show", "2000001", "--set"];
    for (step, at, flag) in [
        ("absent-index", 1, "--index"),
        ("absent-cards", 5, "--cards"),
    ] {
        let mut missing = files.clone();
        missing[at] = "unknown.json".into();
        let result = preview(dir, step, &site, &missing, 5);
        assert_eq!(result.refusals[0].code, "FWASTE-REF-253");
        assert!(why(&result).contains(flag));
        assert!(result.result.is_none() && result.receipts.is_empty());
    }
    // Receiving the wrong file at that same path must switch both reads to verification failure.
    fs::copy(&files[5], dir.join("unknown.json")).unwrap();
    for (step, at, value, exit, code) in [
        ("substituted-index", 1, "unknown.json", 8, "FWASTE-REF-530"),
        ("wrong-index", 3, files[7].as_str(), 8, "FWASTE-REF-530"),
        ("wrong-cards", 7, files[3].as_str(), 8, "FWASTE-REF-530"),
        ("too-early", 9, "2020-01-01T00:00:00Z", 5, "FWASTE-REF-253"),
    ] {
        let mut changed = files.clone();
        changed[at] = value.into();
        let result = preview(dir, step, &site, &changed, exit);
        assert_eq!(result.refusals[0].code, code);
    }
    let stale = ["set", "show", state::TEXAS, "--max-age-days", "821"];
    let old = preview(dir, "stale", &stale, &files, 4);
    assert_eq!(old.refusals[0].code, "FWASTE-REF-231");
    let point = ["site", "show", "2000001", "--point"];
    let conflict = preview(dir, "point", &point, &files, 4);
    assert_eq!(conflict.refusals[0].code, "FWASTE-REF-904");
    assert!(conflict.result.is_some());
    let link = ["twin", "link", "review", "lmop:8/hh:1000001", "--relation"];
    let unresolved = preview(dir, "no-relation", &link, &site::flags(), 4);
    assert_eq!(unresolved.refusals[0].code, "FWASTE-REF-903");
    let invalid = ["site", "show", "2000001", "--capacity-band-bps", "0"];
    preview(dir, "zero-band", &invalid, &files, 2);
}
