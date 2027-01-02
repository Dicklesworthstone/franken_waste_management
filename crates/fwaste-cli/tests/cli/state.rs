//! State evidence beside the federal filing, on the synthetic pair tools/decision_checks/test_state_cards.py builds
//! through the real joins. Expected values are worked by hand in the comments.
use super::source_fixture::digest;
use super::{argv_of, cmd_argvs, fresh, fwaste, why};
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::claimcheck::check_result;
use fwaste_wire::envelope::{Envelope, NextAction};
use serde_json::{Value, json};

const INDEX: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/e2e/bd-043/pilot-index.json"
);
const CARDS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/e2e/bd-043/pilot-cards.json"
);
const LISTED: &str = "2026-12-01T05:46:21Z";
const FIRST: &str = "2026-12-01T05:46:55Z";
const LATER: &str = "2026-12-20T20:36:25Z";
pub(super) const TEXAS: &str = "remaining:hh:2000001";
const REVISED: &str = "remaining:hh:2000004";
const OVERFULL: &str = "remaining:hh:2000005";

fn files(cards: &str, cut: &str) -> Vec<String> {
    let pin = |f: &str| digest(&std::fs::read(f).unwrap());
    let (index_pin, cards_pin) = (pin(INDEX), pin(cards));
    [
        "--index",
        INDEX,
        "--pin",
        &index_pin,
        "--cards",
        cards,
        "--cards-pin",
        &cards_pin,
        "--as-of",
        cut,
    ]
    .map(str::to_owned)
    .to_vec()
}

pub(super) fn flags() -> Vec<String> {
    files(CARDS, FIRST)
}

fn read(step: &str, args: &[&str], cut: &str, expected: i32) -> Envelope {
    let opts = files(CARDS, cut);
    let mut argv = args.to_vec();
    argv.extend(opts.iter().map(String::as_str));
    let (exit, env) = fwaste(step, &argv);
    assert_eq!(exit, expected, "{step}: {}", why(&env));
    if let Some(report) = &env.result {
        assert_eq!(report["scope"], "synthetic");
        for claim in [
            "decision_grade",
            "export_authorized",
            "current_control_claim",
            "capacity_disclosure_claim",
        ] {
            assert_eq!(report[claim], false, "{step} {claim}");
        }
        assert_eq!(check_result(report), vec![], "{step}");
    }
    env
}

fn report(step: &str, args: &[&str], cut: &str) -> Value {
    read(step, args, cut, 0).result.unwrap()
}

fn evidence(step: &str, id: &str, extra: &[&str], cut: &str) -> Value {
    let args = [&["set", "show", id][..], extra].concat();
    report(step, &args, cut)["state_evidence"].take()
}

#[test]
fn each_amount_traces_to_its_release_row_unit_date_and_class() {
    let texas = evidence("texas", TEXAS, &["--members"], FIRST);
    // 1000 t less 400 t is 600 t, or 661.38 st. Texas filed 1000 st.
    assert_eq!(texas["comparison"]["federal_st"], json!(["661", "662"]));
    assert_eq!(texas["comparison"]["state_st"], json!(["1000", "1000"]));
    assert_eq!(texas["comparison"]["gap_st"], "338");
    assert_eq!(texas["comparison"]["higher"], "state");
    assert_eq!(texas["grade"], "A");
    let inputs = texas["inputs"].as_array().unwrap();
    assert_eq!(inputs.len(), 3, "the row of another permit type stays out");
    let cards: Value = serde_json::from_slice(&std::fs::read(CARDS).unwrap()).unwrap();
    assert_eq!(
        texas["excluded_records"],
        json!([cards["sites"]["2000001"][0]["records"][1]])
    );
    assert_eq!(texas["excluded_records"][0]["excluded_for"], "permit_type");
    assert_eq!(inputs[0]["value"]["amount"], "1000");
    assert_eq!(inputs[0]["value"]["unit"], "t");
    assert_eq!(inputs[0]["source"]["citation"]["row"], 7);
    assert_eq!(inputs[1]["lo"]["amount"], "400.000000");
    assert_eq!(inputs[1]["after_last_report"]["amount"], "80.000000");
    let filed = &inputs[2];
    assert_eq!(filed["value"]["unit"], "st");
    assert_eq!(filed["evidence"]["class"], "reported");
    assert_eq!(filed["valid_on"], "2024-08-31");
    assert_eq!(filed["source"]["row"], 2);
    assert_eq!(filed["source"]["record"], "permit 11");
    assert_eq!(filed["source"]["release"]["sha256"], "f".repeat(64));
    assert_eq!(filed["source"]["release"]["attribution"], "Example notice");
    // Filed more than a reporting year before the cut.
    assert_eq!(filed["knowledge"]["freshness"]["state"], "stale");

    // Without --members the set still names its members. site show returns the same evidence.
    let plain = evidence("texas-plain", TEXAS, &[], FIRST);
    assert!(plain.get("inputs").is_none());
    assert!(plain.get("excluded_records").is_none());
    assert_eq!(plain["set"], texas["set"]);
    let shown = report("site", &["site", "show", "2000001", "--set"], FIRST);
    let remaining = &shown["site"]["remaining"];
    assert_eq!(remaining["state_evidence"], plain);
    assert_eq!(remaining["members"][0]["method"], "hh_hist_union_annual");
}

#[test]
fn omitted_activities_follow_the_selected_edition_and_never_contribute_to_the_set() {
    let cards: Value = serde_json::from_slice(&std::fs::read(CARDS).unwrap()).unwrap();
    for (i, cut) in [FIRST, LATER].into_iter().enumerate() {
        let site = report("omissions", &["site", "show", "2000004", "--members"], cut);
        let detail = evidence("omitted-set", REVISED, &["--members"], cut);
        assert_eq!(site["site"]["remaining"]["state_evidence"], detail);
        let records = &cards["sites"]["2000004"][i]["records"];
        assert_eq!(detail["excluded_records"], json!([records[1]]));
        assert_eq!(detail["excluded_records"][0]["excluded_for"], "status");
        assert_eq!(detail["inputs"].as_array().unwrap().len(), 3);
        assert_eq!(detail["inputs"][2]["source"]["row"], records[0]["row"]);
        assert_eq!(detail["inputs"][2]["value"]["amount"], records[0]["amount"]);
        let source = records[1]["source"].as_str().unwrap();
        assert_eq!(detail["sources"][source], cards["sources"][source]);
    }
}

#[test]
fn a_later_capture_changes_later_reads_and_never_the_earlier_cut() {
    // 1000 t less 141.5 t to 2022-06-01 is 946.3 st. The state's 100 cy is 40 to 90 st.
    let then = evidence("then", REVISED, &["--members"], FIRST);
    assert_eq!(then["comparison"]["federal_st"], json!(["946", "947"]));
    assert_eq!(then["comparison"]["state_st"], json!(["40", "90"]));
    assert_eq!(then["comparison"]["contradiction"], "empty_intersection");
    assert_eq!(then["combined"]["result"], "empty");
    assert_eq!(then["earlier"], json!([]));
    // 1000 t less 540.08 t to 2025-11-01 is 506.97 st. The state's 900 cy is 360 to 810 st.
    let now = evidence("now", REVISED, &["--members"], LATER);
    assert_eq!(now["comparison"]["federal_st"], json!(["506", "507"]));
    assert_eq!(now["comparison"]["state_st"], json!(["360", "810"]));
    assert_eq!(now["status"], "overlap");
    assert_eq!(now["combined"]["lo"]["amount"], "506");
    assert_eq!(now["combined"]["hi"]["amount"], "507");
    assert_eq!(now["earlier"][0]["known_from"], FIRST);
    assert_eq!(now["earlier"][0]["comparison"], then["comparison"]);

    // One second earlier the state file has nothing to say about California.
    let before = evidence("before", REVISED, &["--members"], "2026-12-01T05:46:54Z");
    assert_eq!(before["status"], "not_yet_known");
    assert_eq!(before["first_known_from"], FIRST);
    assert!(before.get("comparison").is_none());

    // The file as it stood before the correction gives the same answers at the earlier cut.
    let mut old: Value = serde_json::from_slice(&std::fs::read(CARDS).unwrap()).unwrap();
    for versions in old["sites"].as_object_mut().unwrap().values_mut() {
        versions.as_array_mut().unwrap().truncate(1);
    }
    old["sources"]
        .as_object_mut()
        .unwrap()
        .retain(|id, _| !id.ends_with("@2026-12-20"));
    let dir = fresh("old-cards");
    let file = dir.0.join("cards.json");
    std::fs::write(&file, to_canonical_bytes(&old).unwrap()).unwrap();
    let at_first = |cards: &str, args: &[&str]| {
        let opts = files(cards, FIRST);
        let mut argv = args.to_vec();
        argv.extend(opts.iter().map(String::as_str));
        let (exit, env) = fwaste("earlier-cut", &argv);
        assert_eq!(exit, 0, "{}", why(&env));
        let mut report = env.result.unwrap();
        // The file's own digest and the rerun command name the file. Nothing else may differ.
        report["state_file"].take();
        if let Some(task) = report.get_mut("task") {
            task["next"].take();
        }
        report
    };
    for args in [
        &["set", "show", REVISED, "--members"][..],
        &["twin", "conflict", "show", REVISED],
        &["owner", "show", "2000004"],
        &["site", "show", "2000004", "--set"],
        &["twin", "bench", "plan"],
        &["twin", "bench"],
        &["twin", "contradictions"],
    ] {
        assert_eq!(
            at_first(file.to_str().unwrap(), args),
            at_first(CARDS, args),
            "{args:?}"
        );
    }
}

#[test]
fn a_point_is_refused_with_the_set_and_a_command_that_runs() {
    for (step, id, cut, exit, code) in [
        ("point-overlap", REVISED, LATER, 3, "FWASTE-REF-230"),
        ("point-conflict", TEXAS, LATER, 4, "FWASTE-REF-904"),
    ] {
        let refused = read(step, &["set", "show", id, "--point"], cut, exit);
        assert_eq!(refused.refusals[0].code, code);
        let kept = refused.result.as_ref().unwrap()["state_evidence"].clone();
        assert_eq!(kept, evidence(&format!("{step}-set"), id, &[], cut));
        let (exit, again) = fwaste(step, &argv_of(&refused.next_actions[0].argv));
        assert_eq!(exit, 0, "{step}: {}", why(&again));
        let result = again.result.unwrap();
        let found = if code.ends_with("230") {
            &result["site"]["remaining"]["state_evidence"]
        } else {
            &result["state_evidence"]
        };
        assert_eq!(found["set"], kept["set"], "{step}");
    }
    let args = ["site", "show", "2000001", "--point"];
    let site = read("site-point", &args, FIRST, 4);
    assert_eq!(site.refusals[0].code, "FWASTE-REF-904");
}

#[test]
fn a_figure_past_the_callers_age_limit_is_refused_and_still_shown() {
    // Measured 2024-08-31, read 2026-12-01: 822 days.
    let limit = |days| ["set", "show", TEXAS, "--max-age-days", days];
    let ok = report("age-ok", &limit("822"), FIRST);
    assert_eq!(ok["state_evidence"]["state_age_days"], 822);
    let old = read("age-old", &limit("821"), FIRST, 4);
    assert_eq!(old.refusals[0].code, "FWASTE-REF-231");
    assert!(old.refusals[0].cause.contains("2024-08-31"));
    assert_eq!(
        old.result.as_ref().unwrap()["state_evidence"]["comparison"]["state_st"],
        json!(["1000", "1000"])
    );
    let last = old.next_actions.last().unwrap();
    let (exit, again) = fwaste("age-recover", &argv_of(&last.argv));
    assert_eq!(exit, 0);
    assert_eq!(again.result, old.result);
}

#[test]
fn inspecting_a_refused_point_keeps_the_age_limit_until_the_dated_read() {
    let point = read(
        "old-point",
        &["set", "show", TEXAS, "--point", "--max-age-days", "821"],
        FIRST,
        4,
    );
    assert_eq!(point.refusals[0].code, "FWASTE-REF-904");
    let action = &point.next_actions[0];
    assert_eq!(action, &point.refusals[0].next);
    assert!(
        action
            .argv
            .windows(2)
            .any(|w| w == ["--max-age-days", "821"])
    );
    let (exit, conflict) = fwaste("old-inspect", &argv_of(&action.argv));
    assert_eq!(exit, 4);
    assert_eq!(conflict.refusals[0].code, "FWASTE-REF-231");
    let report = conflict.result.as_ref().unwrap();
    let task = &report["task"]["next"];
    let next: NextAction = serde_json::from_value(task.clone()).unwrap();
    assert!(next.why.contains("without an age limit"));
    let (exit, opened) = fwaste("old-task", &argv_of(&next.argv));
    assert_eq!(exit, 0);
    assert_eq!(opened.result, conflict.result);
}

#[test]
fn whole_ton_tests_use_both_sources_before_display_rounding() {
    // Federal room is 661.38... st. Its display ceiling of 662 cannot clear 662.
    let ask = |st| {
        evidence("whole", TEXAS, &["--threshold-st", st], FIRST)["comparison"]["threshold"].take()
    };
    assert_eq!(
        ask("661"),
        json!({"minimum_st":"661","federal":"at_least","state":"at_least"})
    );
    assert_eq!(
        ask("662"),
        json!({"minimum_st":"662","federal":"below","state":"at_least",
        "review":"source_disagreement"})
    );
    assert_eq!(ask("1000")["state"], "at_least");
    assert_eq!(ask("1001")["state"], "below");
    let band = evidence(
        "within-band",
        TEXAS,
        &["--threshold-st", "662", "--capacity-band-bps", "1"],
        FIRST,
    );
    assert_eq!(band["comparison"]["threshold"]["federal"], "below");
    let wider = evidence(
        "between",
        TEXAS,
        &["--threshold-st", "662", "--capacity-band-bps", "10"],
        FIRST,
    );
    assert_eq!(wider["comparison"]["threshold"]["federal"], "depends");
    assert_eq!(wider["comparison"]["threshold"]["review"], "federal_range");
    let negative = evidence("negative", OVERFULL, &["--threshold-st", "1"], FIRST);
    assert_eq!(
        negative["comparison"]["threshold"],
        json!({"minimum_st":"1","review":"negative_remaining"})
    );
    // At a 507 st requirement, the first reading clears only on the federal side.
    // After the revision even the federal ceiling of 507 is too high.
    let now = evidence(
        "threshold-later",
        REVISED,
        &["--members", "--threshold-st", "507"],
        LATER,
    );
    assert_eq!(
        now["earlier"][0]["comparison"]["threshold"],
        json!({
            "minimum_st":"507","federal":"at_least","state":"below","review":"source_disagreement"
        })
    );
    assert_eq!(
        now["comparison"]["threshold"],
        json!({
            "minimum_st":"507","federal":"below","state":"depends","review":"density_sensitive"
        })
    );
    let plain = evidence("no-screen", REVISED, &["--members"], LATER);
    assert!(plain["comparison"].get("threshold").is_none());
    assert_eq!(now["set"], plain["set"]);
    assert_eq!(now["combined"], plain["combined"]);
}

#[test]
fn the_requirement_travels_with_a_dispute_and_never_with_a_role_query() {
    let site = read(
        "requested",
        &["site", "show", "2000001", "--threshold-st", "662"],
        FIRST,
        0,
    );
    let steps = cmd_argvs(&site);
    let reopen = steps.iter().find(|a| a[1] == "set").unwrap();
    let owner = steps.iter().find(|a| a[1] == "owner").unwrap();
    assert!(!owner.iter().any(|s| s == "--threshold-st"));
    assert!(reopen.windows(2).any(|p| p == ["--threshold-st", "662"]));
    let (code, set) = fwaste("requested-set", &argv_of(reopen));
    assert_eq!(code, 0);
    let result = set.result.unwrap();
    let threshold = &site.result.as_ref().unwrap()["site"]["remaining"]["state_evidence"]["comparison"]
        ["threshold"];
    assert_eq!(
        threshold,
        &result["state_evidence"]["comparison"]["threshold"]
    );
    let next: NextAction = serde_json::from_value(result["task"]["next"].clone()).unwrap();
    let (code, conflict) = fwaste("requested-conflict", &argv_of(&next.argv));
    assert_eq!(code, 0);
    assert_eq!(
        conflict.result.unwrap()["state_evidence"],
        result["state_evidence"]
    );
    let refused = read(
        "over-age",
        &[
            "set",
            "show",
            TEXAS,
            "--threshold-st",
            "662",
            "--max-age-days",
            "821",
        ],
        FIRST,
        4,
    );
    let (code, later) = fwaste(
        "explicit-age",
        &argv_of(&refused.next_actions.last().unwrap().argv),
    );
    assert_eq!(code, 0);
    assert_eq!(later.result, refused.result);
    let shared = evidence(
        "shared-threshold",
        "remaining:hh:2000002",
        &["--threshold-st", "500"],
        FIRST,
    );
    let assignments = shared["permit_cases"]["assignments"].as_array().unwrap();
    assert_eq!(assignments.len(), 3);
    assert_eq!(assignments[0]["at_least"], json!([]));
    assert_eq!(assignments[1]["at_least"], json!(["2000002"]));
    assert_eq!(assignments[2]["at_least"], json!(["2000003"]));
    for value in ["0", "-1", "+1", "01", "1.0", "1000000000000"] {
        let args = ["set", "show", TEXAS, "--threshold-st", value];
        assert!(read("invalid-threshold", &args, FIRST, 2).result.is_none());
    }
    let mut args = vec!["site", "show", "2000001", "--threshold-st", "1"];
    let opts = flags();
    args.extend(opts[..4].iter().map(String::as_str));
    assert_eq!(fwaste("absent-state-threshold", &args).0, 2);
}

#[test]
fn a_band_reconciles_the_two_sides_where_the_report_says_it_will() {
    // 1000 st is 338.61 st above the federal remainder, or 30.72% of the 1102.31 st design capacity.
    let at = |step: &str, bps: &str| evidence(step, TEXAS, &["--capacity-band-bps", bps], FIRST);
    let base = evidence("band-none", TEXAS, &[], FIRST);
    assert_eq!(base["comparison"]["design_error_to_reconcile_bps"], "3072");
    assert_eq!(at("band-short", "3060")["status"], "conflict");
    let meets = at("band-meets", "3072");
    assert_eq!(meets["status"], "overlap");
    assert_eq!(meets["combined"]["lo"]["amount"], "1000");
}

#[test]
fn contradictions_become_ordered_unpriced_work() {
    let first = report("list", &["twin", "contradictions"], FIRST);
    let rows = first["contradictions"].as_array().unwrap();
    let ids: Vec<&str> = rows.iter().filter_map(|c| c["set_id"].as_str()).collect();
    assert_eq!(ids, [OVERFULL, REVISED, TEXAS]);
    assert_eq!(first["population"]["compared"], 3);
    assert_eq!(
        first["population"]["left_out"],
        json!({"shared_permit": 2, "unmatched": 1})
    );
    // The design capacity would have to be wrong by 30.7%, 47.8% and 77.7% for these three to meet.
    assert_eq!(
        first["population"]["apart_if_design_is_off_by_bps"],
        json!({"500": 3, "1000": 3, "2000": 3, "3000": 3, "5000": 1})
    );
    // 200 t of design capacity against 259.28 t disposed.
    let over = &rows[0]["comparison"];
    assert_eq!(over["contradiction"], "capacity_below_cumulative");
    assert_eq!(over["federal_st"], json!(["-66", "-65"]));

    let tasks = report("tasks", &["twin", "tasks", "--state", "ca"], FIRST);
    let tasks = tasks["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 2);
    assert_eq!(tasks[0]["resolver"], "current_design_capacity");
    assert_eq!(tasks[1]["resolver"], "newer_state_measurement");
    assert!(tasks.iter().all(|t| t["priced"] == false));
    let argv: Vec<String> = serde_json::from_value(tasks[1]["next"]["argv"].clone()).unwrap();
    let (exit, shown) = fwaste("task-next", &argv_of(&argv));
    assert_eq!(exit, 0);
    let shown = shown.result.unwrap();
    assert_eq!(shown["task"], tasks[1]);
    assert_eq!(
        shown["state_evidence"]["inputs"].as_array().unwrap().len(),
        3
    );

    // The newer measurement arrived. That contradiction and its task are gone.
    let later = report("list-later", &["twin", "contradictions"], LATER);
    assert_eq!(later["population"]["conflicts"], 2);
    let done = report("settled", &["twin", "conflict", "show", REVISED], LATER);
    assert!(done.get("task").is_none());
    assert_eq!(
        done["state_evidence"]["earlier"][0]["comparison"]["contradiction"],
        "empty_intersection"
    );
}

#[test]
fn owners_are_what_each_source_printed_at_the_cut() {
    let site =
        |cut: &str| report("site-owners", &["owner", "show", "2000004"], cut)["owner"].take();
    let swis_owner = |v: &Value| {
        let all = v["statements"].as_array().unwrap();
        all.iter()
            .find(|s| s["source"] == "ca.swis" && s["role"] == "owner")
            .cloned()
    };
    assert!(swis_owner(&site(LISTED)).is_none());
    let first = site(FIRST);
    assert_eq!(swis_owner(&first).unwrap()["name"], "Example County");
    assert_eq!(swis_owner(&first).unwrap()["timing"], "start_unknown");
    assert_eq!(first["earlier"], json!([]));
    let county = swis_owner(&first).unwrap();
    assert_eq!(county["row"], 8);
    assert_eq!(county["sha256"], "e".repeat(64));
    assert_eq!(county["captured_at"], FIRST);
    assert_eq!(county["release"], "ca.swis.owner@2026-12-01");
    assert_eq!(county["grade"], "A");
    assert_eq!(
        county["parent_comparison"],
        json!({"name":"EXAMPLE COUNTY","brand":null,"signal":"normalized_name"})
    );
    assert_eq!(
        first["parent_statements"]["names"]["EXAMPLE COUNTY"],
        json!([0])
    );
    assert_eq!(first["statements"][0]["role"], "parent");
    assert_eq!(first["statements"][0]["share"], "100");
    // Three sources print the county's name. That is agreement on a name, not three owners.
    assert_eq!(
        first["distinct_names"]["EXAMPLE COUNTY"],
        json!(["ca.swis", "epa.ghgrp_hh_tt", "epa.lmop"])
    );
    let latest = site(LATER);
    let previous = &latest["earlier"][0];
    assert_eq!(latest["earlier"].as_array().unwrap().len(), 1);
    assert_eq!(previous["known_from"], FIRST);
    assert_eq!(previous["next_known_from"], LATER);
    assert_eq!(previous["changed_roles"], json!(["owner"]));
    assert_eq!(swis_owner(previous).unwrap(), county);
    let later = swis_owner(&latest).unwrap();
    assert_eq!(later["name"], "Example Waste Inc");
    assert_eq!(later["started_on"], "2026-12-10");
    assert_eq!(later["timing"], "started");
    assert_eq!(later["parent_comparison"]["signal"], "unresolved");
    let listing = report("same-site", &["owner", "show", "lmop:24"], LATER);
    assert_eq!(listing["owner"]["earlier"], latest["earlier"]);
    assert_eq!(swis_owner(&listing["owner"]).unwrap(), later);

    // By name: one exact organization, whatever its case or commas. Likeness never merges.
    let named =
        |step: &str, name: &str| report(step, &["owner", "show", name], LATER)["owner"].take();
    let owner = named("name", "example waste, inc.");
    let sites = owner["sites"].as_array().unwrap();
    let ids: Vec<&str> = sites
        .iter()
        .filter_map(|s| s["site"]["id"].as_str())
        .collect();
    assert_eq!(
        ids,
        [
            "hh:2000001",
            "hh:2000003",
            "hh:2000004",
            "hh:2000007",
            "lmop:29"
        ]
    );
    let said = sites[0]["statements"].as_array().unwrap();
    assert_eq!((said.len(), &said[0]["share"]), (2, &json!("100")));
    let mut expected = later.clone();
    let fields = expected.as_object_mut().unwrap();
    assert!(fields.remove("parent_comparison").is_some());
    assert_eq!(swis_owner(&sites[2]).unwrap(), expected);
    assert_eq!(named("fractional", "Example Waste Inc (66.7%)"), owner);
    for (step, name) in [
        ("bad-share", "Example Waste Inc (6.6.7%)"),
        ("empty-share", "Example Waste Inc (.%)"),
        ("other-company", "Ｅxample Waste Inc"),
    ] {
        let none = read(step, &["owner", "show", name], LATER, 5);
        assert!(none.result.is_none());
        assert_eq!(none.refusals[0].code, "FWASTE-REF-253");
        assert!(!none.next_actions.is_empty());
    }
    assert_eq!(named("recover-owner", "Example Waste Inc"), owner);
    // A joint owner keeps its own share.
    let county = named("half", "Example County");
    assert_eq!(county["sites"][0]["statements"][0]["share"], "50");
    let brand = named("brand", "Example Waste");
    assert_eq!(brand["site_count"], 1);
    assert_eq!(
        brand["similar_names_not_merged"],
        json!({"EXAMPLE WASTE COMPANY": 1, "EXAMPLE WASTE INC": 6})
    );
    let part = read("part", &["owner", "show", "waste"], LATER, 5);
    assert!(part.result.is_none());
    let next = argv_of(&part.next_actions[1].argv);
    assert_eq!(next[..3], ["owner", "show", "EXAMPLE WASTE INC"]);
    assert_eq!(fwaste("part-next", &next).0, 0);
    // Part of a word is not a name.
    for (step, name) in [("nobody", "Nobody"), ("fragment", "Wast")] {
        let none = read(step, &["owner", "show", name], LATER, 5);
        assert!(!cmd_argvs(&none).iter().any(|a| a[1] == "owner"), "{step}");
    }
}

#[test]
fn publication_and_start_are_independent_and_both_inclusive() {
    let mut body: Value = serde_json::from_slice(&std::fs::read(CARDS).unwrap()).unwrap();
    let roles = body["sites"]["2000004"][1]["roles"].as_array_mut().unwrap();
    let owner = roles.iter_mut().find(|r| r["role"] == "owner").unwrap();
    owner["started_on"] = json!("2026-12-21");
    let mut later = owner.clone();
    later["row"] = json!(12);
    later["started_on"] = json!("2026-12-22");
    later["name"] = json!("Another Company");
    roles.push(later);
    let dir = fresh("transfer");
    let file = dir.0.join("state");
    std::fs::write(&file, to_canonical_bytes(&body).unwrap()).unwrap();
    let look = |cut: &str| {
        let opts = files(file.to_str().unwrap(), cut);
        let mut argv = vec!["owner", "show", "2000004"];
        argv.extend(opts.iter().map(String::as_str));
        let (exit, env) = fwaste("owners-at-cut", &argv);
        assert_eq!(exit, 0, "{}", why(&env));
        let report = env.result.unwrap();
        assert_eq!(report["current_control_claim"], false);
        let mut seen = Vec::new();
        for r in report["owner"]["statements"].as_array().unwrap() {
            if r["source"] == "ca.swis" && r["role"] == "owner" {
                seen.push(json!([r["name"], r["timing"]]));
            }
        }
        json!(seen)
    };
    let before = look("2026-12-20T20:36:24Z");
    assert_eq!(before, json!([["Example County", "start_unknown"]]));
    let pending = json!([
        ["Example Waste Inc", "starts_later"],
        ["Another Company", "starts_later"]
    ]);
    assert_eq!(look(LATER), pending);
    assert_eq!(look("2026-12-20T23:59:59Z"), pending);
    assert_eq!(
        look("2026-12-21T00:00:00Z"),
        json!([
            ["Example Waste Inc", "started"],
            ["Another Company", "starts_later"]
        ])
    );
    assert_eq!(
        look("2026-12-22T00:00:00Z"),
        json!([
            ["Example Waste Inc", "started"],
            ["Another Company", "started"]
        ])
    );
    assert_eq!(look("2026-12-20T20:36:24Z"), before);
}

#[test]
fn a_shared_permit_has_three_alternatives_and_no_joint_double_credit() {
    let summary = read(
        "shared-summary",
        &["site", "show", "hh:2000002", "--set"],
        FIRST,
        0,
    );
    let action = summary
        .next_actions
        .iter()
        .find(|a| a.argv.get(1).is_some_and(|v| v == "set"))
        .unwrap();
    let (exit, env) = fwaste("shared-members", &argv_of(&action.argv));
    assert_eq!(exit, 0);
    let report = env.result.unwrap();
    assert!(check_result(&report).is_empty());
    let shared = &report["state_evidence"];
    assert_eq!(shared["status"], "not_comparable");
    assert!(shared.get("set").is_none());
    let cases = &shared["permit_cases"];
    assert_eq!(
        cases["permits"],
        json!({
        "permit 20":{"row":4,"amount_st":"500","candidates":["2000002","2000003"]}})
    );
    assert_eq!(cases["fixed_st"], json!({"2000002":"0","2000003":"0"}));
    assert_eq!(
        cases["attributed_bounds_st"],
        json!({"2000002":["0","500"],"2000003":["0","500"]})
    );
    assert_eq!(
        cases["assignments"],
        json!([
            {"assigned_to":{"permit 20":null},"attributed_st":{"2000002":"0","2000003":"0"}},
            {"assigned_to":{"permit 20":"2000002"},"attributed_st":{"2000002":"500","2000003":"0"}},
            {"assigned_to":{"permit 20":"2000003"},"attributed_st":{"2000002":"0","2000003":"500"}}
        ])
    );
    let peer = evidence(
        "other-reporter",
        "remaining:hh:2000003",
        &["--members"],
        FIRST,
    );
    assert_eq!(cases, &peer["permit_cases"]);
    assert!(
        summary.result.unwrap()["site"]["remaining"]["state_evidence"]
            .get("permit_cases")
            .is_none()
    );
}

#[test]
fn permit_membership_uses_the_current_rows_across_the_entire_component() {
    let dir = fresh("permit-history");
    let mut cards: Value = serde_json::from_slice(&std::fs::read(CARDS).unwrap()).unwrap();
    // A second dispute links the pair to a third reporter at LATER. Only
    // the third reporter has a fixed contribution. Permit 12 stays excluded.
    let mut addition = cards["sites"]["2000002"][0]["records"][0].clone();
    addition["row"] = json!(5);
    addition["record"] = json!("permit 21");
    addition["amount"] = json!("500.25");
    let mut left = cards["sites"]["2000001"][0].clone();
    left["known_from"] = json!(LATER);
    left["disposed"] = Value::Null;
    left["excluded_for"] = json!(["shared_permit"]);
    left["records"]
        .as_array_mut()
        .unwrap()
        .push(addition.clone());
    cards["sites"]["2000001"].as_array_mut().unwrap().push(left);
    let mut middle = cards["sites"]["2000002"][0].clone();
    middle["known_from"] = json!(LATER);
    middle["records"].as_array_mut().unwrap().push(addition);
    cards["sites"]["2000002"]
        .as_array_mut()
        .unwrap()
        .push(middle);
    let file = dir.0.join("chain.json");
    std::fs::write(&file, to_canonical_bytes(&cards).unwrap()).unwrap();
    let read_cases = |cut: &str| {
        let opts = files(file.to_str().unwrap(), cut);
        let mut args = vec!["set", "show", "remaining:hh:2000003", "--members"];
        args.extend(opts.iter().map(String::as_str));
        let (code, env) = fwaste("chain", &args);
        assert_eq!(code, 0, "{}", why(&env));
        env.result.unwrap()["state_evidence"]["permit_cases"].take()
    };
    let before = read_cases("2026-12-20T20:36:24Z");
    assert_eq!(before["assignments"].as_array().unwrap().len(), 3);
    assert!(!before.to_string().contains("2000001"));
    let at = read_cases(LATER);
    assert_eq!(at["source"], "tx.as187@fy2024");
    assert_eq!(at["measured_on"], "2024-08-31");
    assert_eq!(
        at["attributed_bounds_st"],
        json!({
        "2000001":["1000","1500.25"],"2000002":["0","1000.25"],"2000003":["0","500"]})
    );
    assert!(!at.to_string().contains("permit 12"));
    let rows = at["assignments"].as_array().unwrap();
    assert_eq!(rows.len(), 9);
    let ids = ["2000001", "2000002", "2000003"];
    let mut found = std::collections::BTreeSet::new();
    for choice in rows {
        let a = choice["assigned_to"]["permit 20"].as_str();
        let b = choice["assigned_to"]["permit 21"].as_str();
        assert!(a.is_none_or(|s| ids[1..].contains(&s)));
        assert!(b.is_none_or(|s| ids[..2].contains(&s)));
        assert!(found.insert((a, b)));
        for id in ids {
            let whole = if id == ids[0] { 1000 } else { 0 } + if a == Some(id) { 500 } else { 0 };
            let expected = if b == Some(id) {
                format!("{}.25", whole + 500)
            } else {
                whole.to_string()
            };
            assert_eq!(choice["attributed_st"][id], expected);
        }
    }
    assert_eq!(read_cases("2026-12-20T20:36:24Z"), before);
}

#[test]
fn sites_without_a_comparable_figure_say_why() {
    let shared = evidence("shared", "remaining:hh:2000002", &["--members"], FIRST);
    assert_eq!(shared["status"], "not_comparable");
    assert_eq!(shared["excluded_for"], json!(["shared_permit"]));
    assert_eq!(shared["records"][0]["amount"], "500");
    let none = evidence("unmatched", "remaining:hh:2000006", &[], FIRST);
    assert_eq!(none["status"], "unmatched");
    let outside = evidence("outside", "remaining:hh:2000007", &[], FIRST);
    assert_eq!(outside["status"], "state_not_covered");
    // No state figure means no set, so a point falls back to the federal refusal.
    let args = ["site", "show", "2000006", "--point"];
    let point = read("unmatched-point", &args, FIRST, 3);
    assert_eq!(point.refusals[0].code, "FWASTE-REF-230");
    for (step, args) in [
        ("bad-set", ["set", "show", "remaining:hh:9999999"]),
        ("claim-id", ["set", "show", "claim.x"]),
        ("bad-owner", ["owner", "show", "9999999"]),
    ] {
        assert!(read(step, &args, FIRST, 5).result.is_none());
    }
}

#[test]
fn an_absent_comparison_cannot_answer_a_point_or_strip_the_reread_limits() {
    for (key, cut, status) in [
        ("2000002", FIRST, "not_comparable"),
        ("2000004", LISTED, "not_yet_known"),
        ("2000006", LATER, "unmatched"),
        ("2000007", FIRST, "state_not_covered"),
    ] {
        let site = format!("hh:{key}");
        let set = format!("remaining:{site}");
        for (verb, id) in [("site", &site), ("set", &set)] {
            let args = [
                verb,
                "show",
                id,
                "--point",
                "--max-age-days",
                "1",
                "--capacity-band-bps",
                "100",
            ];
            let answer = read("unavailable-point", &args, cut, 3);
            let refusal = &answer.refusals[0];
            assert_eq!(refusal.code, "FWASTE-REF-230");
            assert_eq!(answer.next_actions[0], refusal.next);
            let next = &refusal.next.argv;
            assert_eq!(
                &next[..5],
                ["fwaste", "site", "show", site.as_str(), "--set"]
            );
            for pair in [
                ["--as-of", cut],
                ["--max-age-days", "1"],
                ["--capacity-band-bps", "100"],
            ] {
                assert!(next.windows(2).any(|w| w == pair));
            }
            let (exit, reopened) = fwaste("unavailable-inspect", &argv_of(next));
            assert_eq!(exit, 0, "{}", why(&reopened));
            let result = answer.result.unwrap();
            let original = if verb == "site" {
                &result["site"]["remaining"]
            } else {
                &result
            };
            let shown = reopened.result.unwrap();
            let after = &shown["site"]["remaining"]["state_evidence"];
            assert_eq!(original["state_evidence"], *after);
            assert_eq!(after["status"], status);
            assert_eq!(shown["index_digest"], result["index_digest"]);
            assert_eq!(shown["state_file"], result["state_file"]);
        }
    }
}

#[test]
fn a_changed_incomplete_or_disallowed_state_file_is_never_read() {
    let raw = std::fs::read(CARDS).unwrap();
    let dir = fresh("cards");
    let run = |step: &str, bytes: &[u8], pin: String| {
        let file = dir.0.join(step);
        std::fs::write(&file, bytes).unwrap();
        let mut opts = files(CARDS, LATER);
        opts[5] = file.to_str().unwrap().into();
        opts[7] = pin;
        let mut argv = vec!["set", "show", TEXAS];
        argv.extend(opts.iter().map(String::as_str));
        let (exit, env) = fwaste(step, &argv);
        assert!(env.result.is_none(), "{step} returned data");
        assert!(!env.next_actions.is_empty());
        (exit, env.refusals[0].code.clone())
    };
    let (corrupt, denied) = ((8, "FWASTE-REF-530"), (7, "FWASTE-REF-250"));
    let is = |got: (i32, String), want: (i32, &str), step: &str| {
        assert_eq!((got.0, got.1.as_str()), want, "{step}");
    };
    is(run("pin", &raw, digest(b"other")), corrupt, "pin");
    let last = "/sites/2000004/1";
    let sets = [
        ("use", "/use", json!("external_export"), denied),
        ("tier", "/tier", json!("T1"), denied),
        (
            "notice",
            "/sources/tx.as187@fy2024/attribution",
            json!(" "),
            denied,
        ),
        ("format", "/format", json!("fwaste-cards-v2"), corrupt),
        ("scope", "/scope", json!("bd-000"), corrupt),
        ("release", "/hh_sha256", json!("9".repeat(64)), corrupt),
        ("empty", "/sites/2000001", json!([]), corrupt),
        (
            "permit-header",
            "/sites/2000001/0/records/1/row",
            json!(1),
            corrupt,
        ),
        (
            "same-row",
            "/sites/2000001/0/records/1/row",
            json!(2),
            corrupt,
        ),
        (
            "same-permit",
            "/sites/2000001/0/records/1/record",
            json!("permit 11"),
            corrupt,
        ),
        (
            "split-amount",
            "/sites/2000002/0/records/0/amount",
            json!("499"),
            corrupt,
        ),
        (
            "split-date",
            "/sites/2000002/0/records/0/measured_on",
            json!("2024-08-30"),
            corrupt,
        ),
        (
            "split-permit",
            "/sites/2000002/0/records/0/record",
            json!("permit 21"),
            corrupt,
        ),
        (
            "split-unit",
            "/sites/2000002/0/records/0/unit",
            json!("cy"),
            corrupt,
        ),
        (
            "hidden-shared",
            "/sites/2000003/0/excluded_for",
            json!(["closed"]),
            corrupt,
        ),
        (
            "activity-reuse",
            &format!("{last}/records/1/row"),
            json!(3),
            corrupt,
        ),
        (
            "no-role-row",
            &format!("{last}/roles/0/row"),
            json!(0),
            corrupt,
        ),
        (
            "role-header",
            &format!("{last}/roles/1/row"),
            json!(1),
            corrupt,
        ),
        (
            "role-channel",
            &format!("{last}/roles/0/role"),
            json!("owner"),
            corrupt,
        ),
        (
            "reused-role",
            &format!("{last}/roles/1/source"),
            json!("ca.swis.owner@2026-12-01"),
            corrupt,
        ),
        ("role-grade", &format!("{last}/grade"), json!("C"), corrupt),
        (
            "role-name",
            &format!("{last}/roles/0/name"),
            json!("., "),
            corrupt,
        ),
        (
            "bad-start",
            &format!("{last}/roles/0/started_on"),
            json!("2026-02-29"),
            corrupt,
        ),
        (
            "density",
            "/auf_st_per_cy",
            json!(["0.90", "0.40"]),
            corrupt,
        ),
        // A correction may not claim to have been known before its source was captured.
        (
            "backdated",
            &format!("{last}/known_from"),
            json!("2026-12-02T00:00:00Z"),
            corrupt,
        ),
        (
            "other-date",
            &format!("{last}/disposed/on"),
            json!("2025-10-31"),
            corrupt,
        ),
        (
            "negative",
            &format!("{last}/records/0/amount"),
            json!("-1"),
            corrupt,
        ),
        (
            "unexplained",
            "/sites/2000006/0/excluded_for",
            json!([]),
            corrupt,
        ),
    ];
    let original: Value = serde_json::from_slice(&raw).unwrap();
    for (step, field, value, expected) in sets {
        let mut v = original.clone();
        *v.pointer_mut(field).unwrap() = value;
        assert_ne!(v, original, "{step} changed nothing");
        let bytes = to_canonical_bytes(&v).unwrap();
        is(run(step, &bytes, digest(&bytes)), expected, step);
    }
    let mut missing = original.clone();
    let removed = missing["sites"].as_object_mut().unwrap().remove("2000006");
    let mut foreign = original.clone();
    foreign["sites"]["2000007"] = removed.unwrap();
    let mut unordered = original.clone();
    let versions = unordered["sites"]["2000004"].as_array_mut().unwrap();
    versions.swap(0, 1);
    for (step, v) in [
        ("missing-member", missing),
        ("foreign-member", foreign),
        ("order", unordered),
    ] {
        let bytes = to_canonical_bytes(&v).unwrap();
        is(run(step, &bytes, digest(&bytes)), corrupt, step);
    }

    for (step, args) in [
        ("age", &["set", "show", TEXAS, "--max-age-days", "x"][..]),
        ("band", &["set", "show", TEXAS, "--capacity-band-bps", "0"]),
        ("market", &["twin", "tasks", "--market", "m"]),
        ("elsewhere", &["twin", "tasks", "--state", "PA"]),
    ] {
        read(step, args, FIRST, 2);
    }
    let mut half = files(CARDS, FIRST);
    half.drain(6..8);
    let mut argv = vec!["site", "show", "2000001"];
    argv.extend(half.iter().map(String::as_str));
    assert_eq!(fwaste("half-a-pair", &argv).0, 2);
}

#[test]
fn the_bench_covers_its_cohort_and_keeps_every_quartile_a_range() {
    let plan = report("bench-plan", &["twin", "bench", "plan"], LATER);
    let rows = plan["bench"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["state"], "CA");
    assert_eq!(rows[0]["planned"], json!({"reporters":3,"open_2023":3}));
    assert_eq!(rows[0]["observed"]["compared"], 2);
    assert_eq!(rows[0]["observed"]["left_out"], json!({"unmatched":1}));
    assert_eq!(rows[1]["observed"]["left_out"], json!({"shared_permit":2}));
    assert!(
        rows.iter().all(|r| r.get("p50").is_none()),
        "a plan has no result"
    );
    assert_eq!(plan["coverage"]["national"], false);
    assert_eq!(plan["coverage"]["reporters_in_release"], 7);

    // Texas: 661.38 st of federal room over 1000 st filed. One site is every quartile.
    let done = report("bench", &["twin", "bench"], LATER);
    let texas = &done["bench"][1];
    assert_eq!(texas["planned"], rows[1]["planned"]);
    for q in ["p25", "p50", "p75"] {
        assert_eq!(texas[q], json!({"lo":"0.6613","hi":"0.6614"}), "{q}");
    }
    assert_eq!(texas["unit"], "ratio");
    // California: 506.975 st over 900 cy is 0.56331, and -65.345 st over 100 cy is -0.65345.
    let ca = &done["bench"][0];
    assert_eq!(ca["unit"], "st/cy");
    assert_eq!(ca["p25"], json!({"lo":"-0.3493","hi":"-0.3492"}));
    assert_eq!(ca["p75"], json!({"lo":"0.2591","hi":"0.2592"}));
    assert_eq!(ca["negative"], json!({"certain":1,"possible":1}));
    assert_eq!(ca["outside_declared_density"]["sites"], 1);

    // Allow 10% either way on design capacity (110.23 st and 22.05 st) and the median becomes a wide range.
    let wide = [
        "twin",
        "bench",
        "--state",
        "ca",
        "--capacity-band-bps",
        "1000",
    ];
    let wide = report("bench-band", &wide, LATER);
    assert_eq!(wide["bench"].as_array().unwrap().len(), 1);
    assert_eq!(
        wide["bench"][0]["p50"],
        json!({"lo":"-0.2166","hi":"0.1264"})
    );

    // Before the California capture its whole cohort is unknown, which is not a result of zero.
    let early = report("bench-early", &["twin", "bench"], "2026-12-01T05:46:54Z");
    let ca = &early["bench"][0];
    assert_eq!(ca["observed"]["left_out"], json!({"not_yet_known":3}));
    assert_eq!(ca.get("unit"), Some(&Value::Null));
    assert_eq!(ca.get("measure"), Some(&Value::Null));
    assert!(ca.get("p50").is_none());

    read(
        "bench-province",
        &["twin", "bench", "--province", "on"],
        LATER,
        2,
    );
    read(
        "bench-elsewhere",
        &["twin", "bench", "--state", "PA"],
        LATER,
        2,
    );
}

#[test]
fn benchmark_units_must_agree_within_each_state_at_the_selected_cut() {
    let mut cards: Value = serde_json::from_slice(&std::fs::read(CARDS).unwrap()).unwrap();
    let dir = fresh("bench-basis");
    let run = |step: &str, path: &std::path::Path, cut: &str, words: &[&str]| {
        let opts = files(path.to_str().unwrap(), cut);
        let mut args = words.to_vec();
        args.extend(opts.iter().map(String::as_str));
        fwaste(step, &args)
    };
    // Only one of the two comparable reporters in CA switches from cy to st.
    // Each record is valid. Combining their normalized values would mix dimensions.
    cards["sites"]["2000005"][1]["records"][0]["unit"] = json!("st");
    let mixed = dir.0.join("mixed.json");
    std::fs::write(&mixed, to_canonical_bytes(&cards).unwrap()).unwrap();
    for (label, words) in [
        ("plan", &["twin", "bench", "plan"][..]),
        ("read", &["twin", "bench"]),
    ] {
        let (exit, before) = run(
            &format!("before-{label}"),
            &mixed,
            "2026-12-20T20:36:24Z",
            words,
        );
        assert_eq!(exit, 0);
        assert_eq!(before.result.unwrap()["bench"][0]["unit"], "st/cy");
        let (exit, blocked) = run(&format!("mixed-{label}"), &mixed, LATER, words);
        assert_eq!(exit, 3);
        assert_eq!(blocked.refusals[0].code, "FWASTE-REF-100");
        assert!(blocked.refusals[0].cause.contains("cubic yards"));
        assert!(blocked.result.is_none() && !blocked.next_actions.is_empty());
    }
    let tx = ["twin", "bench", "--state", "TX"];
    let (exit, other) = run("other-state", &mixed, LATER, &tx);
    assert_eq!(exit, 0);
    assert_eq!(
        other.result.unwrap()["bench"],
        report("original-tx", &tx, LATER)["bench"]
    );

    // The previous edition and excluded records do not set the unit of the new sample.
    cards["sites"]["2000004"][1]["records"][0]["unit"] = json!("st");
    let changed = dir.0.join("uniform.json");
    std::fs::write(&changed, to_canonical_bytes(&cards).unwrap()).unwrap();
    let (exit, env) = run("both-changed", &changed, LATER, &["twin", "bench"]);
    assert_eq!(exit, 0);
    let rows = env.result.unwrap()["bench"].take();
    assert_eq!(rows[0]["unit"], "ratio");
    assert_eq!(rows[0]["measure"], "federal_room_over_state_room");
    assert_eq!(rows[0]["observed"]["compared"], 2);
    assert!(rows[0].get("outside_declared_density").is_none());
    // Mean of 459.92/900 and -59.28/100, divided by 0.90718474 t/st.
    assert_eq!(rows[0]["p50"], json!({"lo":"-0.0451","hi":"-0.0450"}));
}

#[test]
fn state_reports_cite_only_the_selected_releases_in_force_at_the_cut() {
    let mut cards: Value = serde_json::from_slice(&std::fs::read(CARDS).unwrap()).unwrap();
    let sources = cards["sources"].as_object_mut().unwrap();
    // The partial download predates the cut. The completed edition does not.
    for (id, source) in sources.iter_mut() {
        if id.ends_with("@2026-12-20") {
            source["captured_at"] = json!("2026-12-20T20:36:21Z");
        }
    }
    let notices = |suffix: &str| {
        let mut selected = sources.clone();
        selected.retain(|id, _| id.ends_with(suffix));
        Value::Object(selected)
    };
    let initial = notices("@2026-12-01");
    let revision = notices("@2026-12-20");
    let texas = notices("@fy2024");
    assert_eq!(initial.as_object().unwrap().len(), 3);
    assert_eq!(revision.as_object().unwrap().len(), 3);
    assert_eq!(texas.as_object().unwrap().len(), 1);
    let dir = fresh("citations");
    let path = dir.0.join("editions.json");
    std::fs::write(&path, to_canonical_bytes(&cards).unwrap()).unwrap();
    for (verb, words) in [
        ("plan", &["twin", "bench", "plan"][..]),
        ("bench", &["twin", "bench"]),
        ("tasks", &["twin", "tasks"]),
        ("gaps", &["twin", "contradictions"]),
    ] {
        for (label, state, cut, expected) in [
            ("none", "CA", LISTED, &json!({})),
            ("first", "ca", FIRST, &initial),
            ("early", "CA", "2026-12-20T20:36:24Z", &initial),
            ("later", "CA", LATER, &revision),
            ("texas", "TX", LATER, &texas),
        ] {
            let flags = files(path.to_str().unwrap(), cut);
            let mut args = words.to_vec();
            args.extend(["--state", state]);
            args.extend(flags.iter().map(String::as_str));
            let step = format!("notices-{verb}-{label}");
            let (exit, env) = fwaste(&step, &args);
            assert_eq!(exit, 0, "{step}: {}", why(&env));
            assert_eq!(&env.result.unwrap()["sources"], expected, "{step}");
        }
    }
}

fn export(step: &str, id: &str, out: &std::path::Path, cards: &str, cut: &str) -> (i32, Envelope) {
    let opts = files(cards, cut);
    let mut argv = vec!["twin", "card", "export", id, "--out", out.to_str().unwrap()];
    argv.extend(opts.iter().map(String::as_str));
    fwaste(step, &argv)
}

#[test]
fn an_export_holds_the_federal_filing_and_nothing_of_the_states() {
    let dir = fresh("export");
    let out = dir.0.join("card.json");
    let (exit, env) = export("export", "2000004", &out, CARDS, LATER);
    assert_eq!(exit, 0, "{}", why(&env));
    let bytes = std::fs::read(&out).unwrap();
    let card: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(to_canonical_bytes(&card).unwrap(), bytes);
    assert_eq!(check_result(&card), vec![]);
    assert_eq!(card["site"]["id"], "hh:2000004");
    assert_eq!(card["federal"]["design_capacity"]["amount"], "1000");
    assert_eq!(card["federal"]["cumulative"]["amount"], "320");
    assert_eq!(card["federal"]["capacity_source"]["row"], 7);
    assert_eq!(card["listings"]["records"][0]["id"], "lmop:24");
    assert_eq!(card["permitted_use"], "internal_t1_lane");
    assert_eq!(card["export_authorized"], false);
    // What was left out is named with its notice.
    let withheld = card["state"]["withheld"].as_array().unwrap();
    assert!(!withheld.is_empty());
    for w in withheld {
        assert_eq!(w["release"]["attribution"], "Example notice");
        assert!(w["id"].as_str().unwrap().ends_with("@2026-12-20"));
    }
    let report = env.result.as_ref().unwrap();
    assert_eq!(report["export"]["digest"], digest(&bytes));
    assert_eq!(report["export"]["replaced"], Value::Null);
    assert_eq!(report["export"]["withheld"], card["state"]["withheld"]);
    // The command for the rest runs.
    let (exit, _) = fwaste("export-next", &argv_of(&cmd_argvs(&env)[0]));
    assert_eq!(exit, 0);

    // Change every state fact about the site and keep the releases: the file does not move by a byte.
    let mut other: Value = serde_json::from_slice(&std::fs::read(CARDS).unwrap()).unwrap();
    let latest = other["sites"]["2000004"].as_array_mut().unwrap();
    let latest = latest.last_mut().unwrap();
    latest["disposed"]["on"] = json!("2025-10-01");
    latest["disposed"]["lo_t"] = json!("530.000000");
    let records = latest["records"].as_array_mut().unwrap();
    for (i, r) in records.iter_mut().enumerate() {
        r["amount"] = json!("12345");
        r["limit"] = json!("67890");
        r["record"] = json!("99-ZZ-9999 Another name");
        r["measured_on"] = json!("2025-10-01");
        r["row"] = json!(77 + i);
    }
    for r in latest["roles"].as_array_mut().unwrap() {
        r["name"] = json!("Somebody Else Inc");
        r["started_on"] = json!("2001-02-03");
    }
    let changed = dir.0.join("cards.json");
    std::fs::write(&changed, to_canonical_bytes(&other).unwrap()).unwrap();
    let again = dir.0.join("again.json");
    let (exit, env) = export(
        "export-other-facts",
        "hh:2000004",
        &again,
        changed.to_str().unwrap(),
        LATER,
    );
    assert_eq!(exit, 0, "{}", why(&env));
    assert_eq!(std::fs::read(&again).unwrap(), bytes);
    let seen = |cards: &str| {
        let opts = files(cards, LATER);
        let mut argv = vec!["set", "show", REVISED];
        argv.extend(opts.iter().map(String::as_str));
        fwaste("export-facts-differ", &argv).1.result.unwrap()["state_evidence"]["comparison"]
            .take()
    };
    assert_ne!(
        seen(CARDS),
        seen(changed.to_str().unwrap()),
        "the facts did change"
    );

    // Even an excluded activity row must be distinct. A fresh pin cannot authorize its reuse.
    let versions = other["sites"]["2000004"].as_array_mut().unwrap();
    let rows = &mut versions.last_mut().unwrap()["records"];
    assert_ne!(rows[0]["row"], rows[1]["row"]);
    rows[1]["row"] = rows[0]["row"].clone();
    std::fs::write(&changed, to_canonical_bytes(&other).unwrap()).unwrap();
    let bad = dir.0.join("duplicate.json");
    let (exit, env) = export(
        "export-reused-row",
        "hh:2000004",
        &bad,
        changed.to_str().unwrap(),
        LATER,
    );
    assert_eq!(exit, 8, "{}", why(&env));
    assert_eq!(env.refusals[0].code, "FWASTE-REF-530");
    assert!(env.result.is_none() && env.receipts.is_empty());
    assert!(!bad.exists());
    assert_eq!(std::fs::read(&again).unwrap(), bytes);
}

#[test]
fn concurrent_writers_cannot_both_publish_at_the_reviewed_empty_path() {
    let dir = fresh("empty-path");
    let out = dir.0.join("both chose this card.json");
    let path = out.to_str().unwrap();
    let mut words = vec!["twin", "card", "export", "2000004", "--out", path, "--plan"];
    let opts = flags();
    words.extend(opts.iter().map(String::as_str));
    let (exit, plan) = fwaste("race-preview", &words);
    assert_eq!(exit, 0);
    assert!(!out.exists());
    let next = argv_of(&plan.next_actions[0].argv);
    let start = std::sync::Barrier::new(2);
    let attempt = |name| {
        start.wait();
        fwaste(name, &next)
    };
    let (left, right) = std::thread::scope(|s| {
        let worker = s.spawn(|| attempt("race-first"));
        let other = attempt("race-second");
        (worker.join().unwrap(), other)
    });
    let (winner, refused) = if left.0 == 0 {
        (left, right)
    } else {
        (right, left)
    };
    assert_eq!((winner.0, refused.0), (0, 8));
    assert_eq!(refused.1.refusals[0].code, "FWASTE-REF-530");
    let written = winner.1.result.unwrap()["export"].take();
    assert_eq!(written, plan.result.unwrap()["plan"]["export"]);
    assert_eq!(written["digest"], digest(&std::fs::read(&out).unwrap()));
    assert_eq!(std::fs::read_dir(&dir.0).unwrap().count(), 1);
}

#[test]
fn a_card_too_large_to_reopen_is_never_offered_or_written() {
    let dir = fresh("too-large");
    let mut input: Value = serde_json::from_slice(&std::fs::read(CARDS).unwrap()).unwrap();
    input["sources"]["ca.swis.owner@2026-12-01"]["attribution"] = json!("x".repeat(1 << 20));
    let path = dir.0.join("cards");
    std::fs::write(&path, to_canonical_bytes(&input).unwrap()).unwrap();
    let flags = files(path.to_str().unwrap(), FIRST);
    let target = dir.0.join("withheld-marker");
    let mut args = vec![
        "twin",
        "card",
        "export",
        "2000004",
        "--out",
        target.to_str().unwrap(),
    ];
    args.extend(flags.iter().map(String::as_str));
    for step in ["oversize-write", "oversize-plan"] {
        let (code, answer) = fwaste(step, &args);
        assert_eq!(code, 8);
        assert_eq!(answer.refusals[0].code, "FWASTE-REF-530");
        assert!(answer.result.is_none() && !answer.next_actions.is_empty());
        assert!(why(&answer).contains("1 MiB"));
        assert!(!target.exists());
        args.push("--plan");
    }
}

#[test]
fn an_export_leaves_unrecognized_or_newer_bytes_intact_even_with_the_right_site_id() {
    let dir = fresh("keep-card");
    let original = dir.0.join("original.json");
    let id = "hh:2000004";
    assert_eq!(export("kept", id, &original, CARDS, FIRST).0, 0);
    let raw = std::fs::read(&original).unwrap();
    let card: Value = serde_json::from_slice(&raw).unwrap();
    let mut annotated = card.clone();
    annotated["note"] = json!("private annotation");
    let mut edited = card.clone();
    edited["federal"]["annual_2023"]["amount"] = json!("999");
    let mut altered = card.clone();
    altered["state"]["withheld"][0]["release"]["attribution"] = json!("private annotation");
    let mut early = card.clone();
    early["known_at"] = json!("2026-11-30T23:59:59Z");
    let tag = json!({"format":card["format"],"site":{"id":id}});
    let mut duplicate = raw.clone();
    assert_eq!(duplicate.pop(), Some(b'}'));
    duplicate.extend_from_slice(format!(",\"site\":{}}}", card["site"]).as_bytes());
    let newer = dir.0.join("later.json");
    assert_eq!(export("kept-later", id, &newer, CARDS, LATER).0, 0);
    for (case, bytes) in [
        ("tag", to_canonical_bytes(&tag).unwrap()),
        ("note", to_canonical_bytes(&annotated).unwrap()),
        ("change", to_canonical_bytes(&edited).unwrap()),
        ("source", to_canonical_bytes(&altered).unwrap()),
        ("early", to_canonical_bytes(&early).unwrap()),
        ("duplicate", duplicate),
        ("trailing", [raw.as_slice(), b"\n"].concat()),
        ("later", std::fs::read(&newer).unwrap()),
    ] {
        let file = dir.0.join(format!("keep-{case}.json"));
        std::fs::write(&file, &bytes).unwrap();
        let opts = files(CARDS, FIRST);
        let name = file.to_str().unwrap();
        let mut argv = vec!["twin", "card", "export", id, "--out", name];
        argv.extend(opts.iter().map(String::as_str));
        for action in ["write", "preview"] {
            if action == "preview" {
                argv.push("--plan");
            }
            let (exit, env) = fwaste(&format!("keep-{case}-{action}"), &argv);
            assert_eq!(exit, 2, "{case} {action}");
            assert!(env.result.is_none() && cmd_argvs(&env).is_empty());
            assert!(why(&env).contains("Nothing was written"));
            let encoded = serde_json::to_string(&env).unwrap();
            assert!(!encoded.contains("private annotation"));
            assert!(!encoded.contains(file.file_name().unwrap().to_str().unwrap()));
            assert_eq!(std::fs::read(&file).unwrap(), bytes);
        }
    }
}

#[test]
fn an_unrecognized_destination_does_not_identify_the_reporter() {
    let dir = fresh("private-note");
    let note = dir.0.join("inspector's private file");
    let written = b"local annotation to keep";
    std::fs::write(&note, written).unwrap();
    let mut first = None;
    for (i, site) in ["hh:2000001", "hh:2000004"].into_iter().enumerate() {
        let mut args = vec![
            "twin",
            "card",
            "export",
            site,
            "--out",
            note.to_str().unwrap(),
        ];
        for phase in ["write", "preview"] {
            if phase == "preview" {
                args.push("--plan");
            }
            let reply = read(&format!("unrecognized-{i}-{phase}"), &args, LATER, 2);
            let text = serde_json::to_string(&reply).unwrap();
            for private in [
                "2000001",
                "2000004",
                "inspector's private file",
                "local annotation",
            ] {
                assert!(!text.contains(private));
            }
            assert!(why(&reply).contains("Nothing was written"));
            assert!(why(&reply).contains("--out"));
            assert!(reply.result.is_none() && cmd_argvs(&reply).is_empty());
            assert_eq!(std::fs::read(&note).unwrap(), written);
            if let Some(expected) = &first {
                assert_eq!(&reply, expected);
            } else {
                first = Some(reply);
            }
        }
    }
}

#[test]
fn an_export_replaces_only_an_export_of_the_same_site() {
    let dir = fresh("export-over");
    let out = dir.0.join("card.json");
    let (exit, _) = export("export-first", "2000004", &out, CARDS, FIRST);
    assert_eq!(exit, 0);
    let first = std::fs::read(&out).unwrap();
    // Another site's card, a note and a folder are left as they are.
    let note = dir.0.join("note.txt");
    std::fs::write(&note, "kept").unwrap();
    for (step, id, at) in [
        ("export-other-site", "2000001", &out),
        ("export-note", "2000004", &note),
        ("export-folder", "2000004", &dir.0),
    ] {
        let (exit, env) = export(step, id, at, CARDS, LATER);
        assert_eq!(exit, 2, "{step}: {}", why(&env));
        assert!(why(&env).contains("Nothing was written"), "{}", why(&env));
    }
    assert_eq!(std::fs::read(&out).unwrap(), first);
    assert_eq!(std::fs::read(&note).unwrap(), b"kept");
    let (exit, env) = export(
        "export-nowhere",
        "2000004",
        &dir.0.join("no/card.json"),
        CARDS,
        LATER,
    );
    assert_eq!(exit, 5, "{}", why(&env));
    let (exit, env) = export(
        "export-unknown",
        "9999999",
        &dir.0.join("x.json"),
        CARDS,
        LATER,
    );
    assert_eq!((exit, env.refusals[0].code.as_str()), (5, "FWASTE-REF-253"));
    // The same site at a later cut replaces the first and says what it replaced.
    let (exit, env) = export("export-second", "2000004", &out, CARDS, LATER);
    assert_eq!(exit, 0, "{}", why(&env));
    assert_eq!(env.result.unwrap()["export"]["replaced"], digest(&first));
    assert_ne!(std::fs::read(&out).unwrap(), first);
    let left: Vec<_> = std::fs::read_dir(&dir.0)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left.len(), 2, "no part files stay behind: {left:?}");
}

/// The kernel stops the process part of the way through the record: it may not write past a file's first block.
#[cfg(unix)]
#[test]
fn an_export_killed_mid_record_leaves_the_last_one_whole() {
    use std::os::unix::process::ExitStatusExt as _;
    let dir = fresh("export-killed");
    let out = dir.0.join("card.json");
    let (exit, _) = export("export-before", "2000004", &out, CARDS, FIRST);
    assert_eq!(exit, 0);
    let first = std::fs::read(&out).unwrap();
    let ids = |step: &str, verb: &str, field: &str| {
        let r = report(step, &["twin", verb], LATER);
        let rows = r[field].as_array().unwrap().clone();
        rows.iter()
            .map(|x| x["set_id"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let queue = ids("queue-before", "tasks", "tasks");
    let killed = std::process::Command::new("sh")
        .args([
            "-c",
            "ulimit -c 0; ulimit -f 1; exec \"$0\" \"$@\"",
            env!("CARGO_BIN_EXE_fwaste"),
        ])
        .args([
            "twin",
            "card",
            "export",
            "2000004",
            "--out",
            out.to_str().unwrap(),
        ])
        .args(files(CARDS, LATER))
        .output()
        .unwrap();
    // SIGXFSZ is 25 on Linux and macOS.
    assert_eq!(killed.status.signal(), Some(25), "{killed:?}");
    assert_eq!(std::fs::read(&out).unwrap(), first);
    let part = std::fs::read_dir(&dir.0)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|x| x == "part"))
        .expect("the record it was writing");
    let half = std::fs::read(&part).unwrap();
    assert!(!half.is_empty() && serde_json::from_slice::<Value>(&half).is_err());
    use std::os::unix::fs::PermissionsExt as _;
    for path in [&out, &part] {
        assert_eq!(
            std::fs::metadata(path).unwrap().permissions().mode() & 0o077,
            0
        );
    }
    // The reviewer's queue and the contradictions behind it still agree, and the next export completes.
    assert_eq!(ids("queue-after", "tasks", "tasks"), queue);
    assert_eq!(
        ids("contradictions-after", "contradictions", "contradictions"),
        queue
    );
    let (exit, env) = export("export-after", "2000004", &out, CARDS, LATER);
    assert_eq!(exit, 0, "{}", why(&env));
    assert_eq!(env.result.unwrap()["export"]["replaced"], digest(&first));
    let whole = std::fs::read(&out).unwrap();
    assert_eq!(
        std::fs::metadata(&out).unwrap().permissions().mode() & 0o077,
        0
    );
    assert!(whole.starts_with(&half) && whole.len() > half.len());
}
