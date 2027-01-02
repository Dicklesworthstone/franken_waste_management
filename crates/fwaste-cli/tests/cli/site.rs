//! Shared with tools/decision_checks/test_site_index.py. All data in this file are synthetic.
use super::{argv_of, fresh, fwaste, source_fixture::digest};
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::claimcheck::check_result;
use fwaste_wire::envelope::Envelope;
use serde_json::{Value, json};

const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/e2e/bd-043/federal.json"
);
const CUT: &str = "2026-12-01T05:46:21Z";

pub(super) fn flags() -> [String; 6] {
    [
        "--index".into(),
        FILE.into(),
        "--pin".into(),
        digest(&std::fs::read(FILE).unwrap()),
        "--as-of".into(),
        CUT.into(),
    ]
}

fn invoke(step: &str, args: &[&str], expected: i32) -> Envelope {
    let opts = flags();
    let mut argv = vec!["site"];
    argv.extend_from_slice(args);
    argv.extend(opts.iter().map(String::as_str));
    let (exit, env) = fwaste(step, &argv);
    assert_eq!(exit, expected, "{step}: {env:?}");
    if let Some(report) = &env.result {
        assert_eq!(report["scope"], "synthetic");
        assert_eq!(report["decision_grade"], false);
        assert_eq!(report["export_authorized"], false);
        assert_eq!(check_result(report), vec![]);
    }
    env
}

fn lookup(step: &str, args: &[&str]) -> Value {
    invoke(step, args, 0).result.unwrap()
}

#[test]
fn alias_and_radius_do_not_resolve_ambiguous_links() {
    let name = lookup(
        "alias",
        &["search", "--name", " OLD road ", "--state", "tx"],
    );
    let hits = name["search"]["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["id"], "lmop:8");
    assert_eq!(hits[0]["lmop_candidates"], json!(["lmop:7", "lmop:8"]));
    assert_eq!(hits[0]["reporter"], "hh:1000001");
    let shown = lookup("by-listing", &["show", "lmop:8", "--members"]);
    let card = &shown["site"];
    assert_eq!(card["program_match"], "ambiguous");
    assert_eq!(card["lmop"].as_array().unwrap().len(), 2);
    assert_eq!(card["reporter"]["reported_parent"], "Example parent");
    assert_eq!(
        card["lmop"][0]["record"]["reported_operator"],
        "Example operator"
    );
    assert_eq!(card["lmop"][0]["record"]["reported_owner"], "Example owner");
    let near = lookup(
        "radius",
        &["search", "--near", "42,-74,111194", "--state", "TX"],
    );
    assert_eq!(near["search"]["hits"].as_array().unwrap().len(), 2);
    let inclusive = lookup(
        "radius-edge",
        &["search", "--near", "42,-74,111195", "--state", "TX"],
    );
    let hits = inclusive["search"]["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 3);
    assert_eq!(hits[0]["id"], "hh:1000001");
    assert_eq!(hits[1]["id"], "lmop:7");
    assert_eq!(hits[2]["meters"], 111195);
    let empty = lookup("empty-radius", &["search", "--near", "0,0,1"]);
    assert_eq!(empty["search"]["hits"], json!([]));
    assert_eq!(empty["search"]["skipped_missing_points"], 1);
    let solo = lookup("outside", &["show", "lmop:9", "--set"]);
    assert!(solo["site"]["reporter"].is_null());
    assert_eq!(solo["site"]["remaining"]["status"], "no_hh_reporter");
    assert_eq!(solo["site"]["lmop"][0]["record"]["ghgrp_id"], "1999999");
}

#[test]
fn search_opens_the_matching_source_without_choosing_between_candidates() {
    let follow = |step: &str, args: &[&str], id: &str| {
        let found = invoke(step, args, 0);
        assert_eq!(found.next_actions.len(), 1);
        let argv = &found.next_actions[0].argv;
        for pair in flags().as_chunks::<2>().0 {
            assert_eq!(argv.windows(2).filter(|w| *w == pair).count(), 1);
        }
        let (exit, opened) = fwaste(&format!("{step}-follow"), &argv_of(argv));
        assert_eq!(exit, 0);
        assert_eq!(opened.as_of, found.as_of);
        let result = opened.result.unwrap();
        assert_eq!(
            result["index_digest"],
            found.result.unwrap()["index_digest"]
        );
        assert_eq!(result["site"]["id"], id);
        assert_eq!(result["export_authorized"], false);
        result
    };
    let alias = follow("by-alias", &["search", "--name", "OLD road"], "lmop:8");
    assert_eq!(alias["site"]["program_match"], "ambiguous");
    assert_eq!(alias["site"]["lmop"].as_array().unwrap().len(), 2);
    let near = follow(
        "three-hits",
        &["search", "--near", "42,-74,111195", "--state", "TX"],
        "hh:1000001",
    );
    assert_eq!(near["site"]["lmop"], alias["site"]["lmop"]);
    let outside = follow("listing-only", &["search", "--id", "lmop:9"], "lmop:9");
    assert_eq!(outside["site"]["remaining"]["status"], "no_hh_reporter");
    let empty = invoke("no-results", &["search", "--near", "0,0,1"], 0);
    assert!(empty.next_actions.is_empty());
    let all = invoke("all", &["search", "--name", "Example"], 0);
    assert_eq!(
        all.result.unwrap()["search"]["hits"]
            .as_array()
            .unwrap()
            .len(),
        7
    );
    assert_eq!(all.next_actions.len(), 3);
    for (action, id) in all
        .next_actions
        .iter()
        .zip(["hh:1000001", "hh:1000002", "hh:1000003"])
    {
        assert!(action.argv.windows(3).any(|w| w == ["site", "show", id]));
    }
}

#[test]
fn a_point_refusal_preserves_the_exact_conditional_interval_and_reruns() {
    let refused = invoke(
        "point",
        &["show", "1000001", "--capacity-band-bps", "1000", "--point"],
        3,
    );
    assert_eq!(refused.refusals[0].code, "FWASTE-REF-230");
    let (exit, read) = fwaste("recover", &argv_of(&refused.next_actions[0].argv));
    assert_eq!(exit, 0);
    assert_eq!(refused.result, read.result);
    let card = &read.result.unwrap()["site"];
    let member = &card["remaining"]["members"][0];
    // W is 30 + 66 exactly once. (100.50 ± 10%) - 96 crosses zero.
    assert_eq!(member["cumulative"]["amount"], "96");
    assert_eq!(member["repeated_rows"], 1);
    assert_eq!(member["signed_balance"]["lo"]["amount"], "-5.550000");
    assert_eq!(member["signed_balance"]["hi"]["amount"], "14.550000");
    assert_eq!(member["signed_balance"]["lo"]["unit"], "t");
    assert_eq!(member["capacity_source"]["row"], 7);
    assert_eq!(card["remaining"]["independent_validation"], false);
    let neg = lookup(
        "negative",
        &["show", "1000002", "--capacity-band-bps", "10"],
    );
    assert_eq!(
        neg["site"]["remaining"]["members"][0]["signed_balance"]["entirely_negative"],
        true
    );
    let gap = lookup("gap", &["show", "1000003", "--capacity-band-bps", "10"]);
    let remaining = &gap["site"]["remaining"];
    assert_eq!(remaining["status"], "incomplete_history");
    assert!(remaining["members"][0]["signed_balance"].is_null());
    assert_eq!(remaining["members"][0]["annual_2023"]["amount"], "0");
    assert_eq!(remaining["members"][0]["missing_years"], json!([2022]));
    assert_eq!(gap["site"]["program_match"], "unmatched");
}

#[test]
fn release_cut_pins_and_malformed_selections_fail_closed() {
    let mut opts = flags();
    opts[5] = "2026-12-01T05:46:20Z".into();
    let mut argv = vec!["site", "show", "1000001"];
    argv.extend(opts.iter().map(String::as_str));
    let (exit, early) = fwaste("early", &argv);
    assert_eq!(
        (exit, early.refusals[0].code.as_str()),
        (5, "FWASTE-REF-253")
    );
    assert!(early.result.is_none());
    let hit = lookup("on-cut", &["search", "--id", "1000001"]);
    assert_eq!(hit["known_from"], CUT);
    assert_eq!(hit["search"]["hits"][0]["id"], "hh:1000001");
    let missing = invoke("missing", &["show", "1000004"], 5);
    assert!(missing.result.is_none());
    for (i, args) in [
        &["search"][..],
        &["search", "--id", "1000001", "--name", "Example"],
        &["search", "--name", " "],
        &["search", "--near", "42,-74,0"],
        &["search", "--near", "42,-181,1"],
        &["search", "--near", "NaN,0,1"],
        &["search", "--near", "42.0000001,-74,1"],
        &["show", "1000001", "--country", "CA"],
        &["show", "1000001", "--capacity-band-bps", "0"],
        &["show", "1000001", "--capacity-band-bps", "10001"],
    ]
    .into_iter()
    .enumerate()
    {
        invoke(&format!("usage-{i}"), args, 2);
    }
    let dir = fresh("index");
    let raw = std::fs::read(FILE).unwrap();
    for (step, field, replacement, expected) in [
        ("wrong-pin", "/hh/1000001/place/name", json!("changed"), 8),
        ("wrong-tier", "/tier", json!("T3"), 7),
        ("use", "/use", json!("external_export"), 7),
        ("false-release", "/scope", json!("bd-000"), 8),
        ("duplicate-row", "/lmop/8/workbook_row", json!(2), 8),
        (
            "wrong-sign",
            "/hh/1000002/balance",
            json!("nonnegative_remainder"),
            8,
        ),
        ("future", "/hh/1000001/dimension/captured_at", json!(CUT), 8),
        (
            "foreign",
            "/lmop/8/place/location/lat_e6",
            json!(999999999),
            8,
        ),
    ] {
        let mut v: Value = serde_json::from_slice(&raw).unwrap();
        *v.pointer_mut(field).unwrap() = replacement;
        let bytes = to_canonical_bytes(&v).unwrap();
        let file = dir.0.join(step);
        std::fs::write(&file, &bytes).unwrap();
        let pin = if step == "wrong-pin" {
            digest(&raw)
        } else {
            digest(&bytes)
        };
        let (exit, env) = fwaste(
            step,
            &[
                "site",
                "show",
                "1000001",
                "--index",
                file.to_str().unwrap(),
                "--pin",
                &pin,
                "--as-of",
                CUT,
            ],
        );
        assert_eq!(exit, expected, "{step}");
        assert_eq!(
            env.refusals[0].code,
            if exit == 7 {
                "FWASTE-REF-250"
            } else {
                "FWASTE-REF-530"
            }
        );
        assert!(env.result.is_none());
    }
}
