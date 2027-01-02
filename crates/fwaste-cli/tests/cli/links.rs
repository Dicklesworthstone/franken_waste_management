//! Links between LMOP listings and federal reporters, on the synthetic federal index. Two listings there claim
//! reporter 1000001, and one of those two sits a degree of latitude (111 km) from it.
use super::site::flags;
use super::{argv_of, cmd_argvs, fwaste, state, why};
use fwaste_wire::claimcheck::check_result;
use fwaste_wire::envelope::Envelope;
use serde_json::{Value, json};

pub(super) const CLEAN: &str = "lmop:10/hh:1000002";
pub(super) const NEAR: &str = "lmop:7/hh:1000001";
pub(super) const FAR: &str = "lmop:8/hh:1000001";

fn read(step: &str, args: &[&str], expected: i32) -> Envelope {
    let opts = flags();
    let mut argv = vec!["twin", "link"];
    argv.extend_from_slice(args);
    argv.extend(opts.iter().map(String::as_str));
    let (exit, env) = fwaste(step, &argv);
    assert_eq!(exit, expected, "{step}: {}", why(&env));
    if let Some(report) = &env.result {
        assert_eq!(check_result(report), vec![], "{step}");
        assert_eq!(report["decision_grade"], false);
    }
    env
}

fn supported(link: &Value, relation: &str) -> Value {
    let rows = link["relations"].as_array().unwrap();
    rows.iter().find(|r| r["relation"] == relation).unwrap()["supported"].clone()
}

fn federal() -> Value {
    serde_json::from_slice(&std::fs::read(&flags()[1]).unwrap()).unwrap()
}

fn check_index(label: &str, index: &Value, words: &[&str], status: i32) -> Envelope {
    let scratch = super::fresh("reported-mass");
    let file = scratch.0.join("sites.json");
    let bytes = fwaste_wire::canonical::to_canonical_bytes(index).unwrap();
    let pin = super::source_fixture::digest(&bytes);
    std::fs::write(&file, bytes).unwrap();
    let opts = flags();
    let mut args = vec!["twin", "link"];
    args.extend_from_slice(words);
    args.extend([
        "--index",
        file.to_str().unwrap(),
        "--pin",
        &pin,
        "--as-of",
        &opts[5],
    ]);
    let (rc, env) = super::checked_in("GATE-TWIN-04", "BD-038", label, &args, None);
    assert_eq!(rc, status, "{label}: {}", why(&env));
    if let Some(result) = &env.result {
        assert_eq!(check_result(result), vec![]);
        assert_eq!(result["index_digest"], pin);
        assert_eq!(result["decision_grade"], false);
    }
    env
}

fn mass(label: &str, index: &Value, options: &[&str]) -> Value {
    let mut args = vec!["stats"];
    args.extend_from_slice(options);
    check_index(label, index, &args, 0).result.unwrap()["link_stats"]["annual_disposal"].take()
}

#[test]
fn links_bound_each_reporters_mass_by_enumerating_its_possible_listings() {
    // Two reporters can each have zero, one or two listings. Make all their
    // locations agree, so the only remaining uncertainty comes from ties.
    for a in 0_i32..=2 {
        for b in 0_i32..=2 {
            let mut index = federal();
            let mut entries = serde_json::Map::new();
            for (id, n) in [(1, a), (2, b)] {
                let reporter = format!("100000{id}");
                for j in 0..n {
                    let lid = id * 10 + j;
                    let mut listing = index["lmop"]["7"].clone();
                    listing["workbook_row"] = json!(lid);
                    listing["ghgrp_id"] = json!(reporter);
                    listing["place"] = index["hh"][&reporter]["place"].clone();
                    entries.insert(lid.to_string(), listing);
                }
            }
            // Keep the index nonempty without adding a possible assignment.
            entries.insert("9".into(), index["lmop"]["9"].clone());
            index["lmop"] = json!(entries);
            let id = format!("listing-count-{a}-{b}");
            let out = check_index(&id, &index, &["stats"], 0).result.unwrap();
            let stats = &out["link_stats"];
            let annual = &stats["annual_disposal"];
            let mut totals = Vec::new();
            // A single clean site is linked. For a tie try each listing, and
            // also leaving the reporter out. The third reporter filed zero.
            for first in 0..=a {
                for second in 0..=b {
                    if (a == 1 && first == 0) || (b == 1 && second == 0) {
                        continue;
                    }
                    totals.push(66 * i32::from(first != 0) + 2 * i32::from(second != 0));
                }
            }
            let lo = totals.iter().min().unwrap();
            let hi = totals.iter().max().unwrap();
            assert_eq!(annual["linked"]["lo"]["amount"], lo.to_string());
            assert_eq!(annual["linked"]["hi"]["amount"], hi.to_string());
            assert_eq!(annual["awaiting_review"]["amount"], (hi - lo).to_string());
            assert_eq!(annual["without_listing"]["amount"], (68 - hi).to_string());
            assert_eq!(annual["reported"]["amount"], "68");
            assert_eq!(annual["with_annual"], 3);
            let ties = usize::from(a == 2) + usize::from(b == 2);
            assert_eq!(stats["needs_review"].as_array().unwrap().len(), 2 * ties);
            assert_eq!(annual["pending"].as_array().unwrap().len(), ties);
            if ties == 0 {
                assert_eq!(annual["linked"]["hi"], annual["linked"]["lo"]);
            }
        }
    }
}

#[test]
fn listing_state_and_missing_location_do_not_decide_identity_or_duplicate_tonnage() {
    let mut index = federal();
    // Move just the CA listing across the state line.
    index["lmop"]["10"]["place"]["state"] = json!("OR");
    let review = |label: &str, data: &Value| {
        let env = check_index(label, data, &["review", CLEAN, "--relation"], 0);
        let link = &env.result.as_ref().unwrap()["link"];
        assert_eq!(supported(link, "same_physical_complex"), Value::Null);
        assert_eq!(supported(link, "covers_unit"), false);
        link["needs_review"].clone()
    };
    assert_eq!(review("crossed", &index), json!(["state_differs"]));
    let other = mass("listing-only", &index, &["--state", "OR"]);
    assert_eq!(other["with_annual"], 0);
    assert_eq!(other["pending"], json!([]));
    assert!(other["reported"].is_null() && other["linked"].is_null());
    let report = mass("reporter-only", &index, &["--state", "CA"]);
    assert_eq!(report["linked"]["lo"]["amount"], "0");
    assert_eq!(report["linked"]["hi"]["amount"], "2");
    assert_eq!(report["pending"][0]["edges"], json!([CLEAN]));
    index["lmop"]["10"]["place"]["state"] = json!("CA");
    index["lmop"]["10"]["place"]["location"] = Value::Null;
    assert_eq!(
        review("no-coordinates", &index),
        json!(["no_point_to_compare"])
    );
    assert_eq!(mass("unknown-point", &index, &["--state", "CA"]), report);
}

#[test]
fn annual_coverage_distinguishes_unknown_from_zero_and_refuses_overflow() {
    let mut index = federal();
    let zero = mass("zero-amount", &index, &["--state", "PA"]);
    assert_eq!(zero["reported"]["amount"], "0");
    assert_eq!(zero["with_annual"], 1);
    index["hh"]["1000003"]["annual_t"] = Value::Null;
    let missing = mass("no-amount", &index, &["--state", "PA"]);
    assert_eq!(missing["missing_annual"], json!(["hh:1000003"]));
    assert_eq!(missing["knowledge"]["availability"], "incomplete");
    for field in ["reported", "without_listing", "awaiting_review", "linked"] {
        assert!(missing[field].is_null(), "{field}");
    }
    // A timestamped annual filing can exist even where the cumulative
    // balance is incomplete. Keep its decimal places beyond JavaScript's 2^53.
    index["hh"]["1000003"]["annual_t"] = json!("9007199254740993.001");
    let all = mass("mixed-precision", &index, &[]);
    assert_eq!(
        all["reported"],
        json!({"amount":"9007199254741061.001",
        "quantum":"0.001","unit":"t","basis":"as_disposed"})
    );
    assert_eq!(all["linked"]["lo"]["amount"], "2.000");
    assert_eq!(all["linked"]["hi"]["amount"], "68.000");
    assert_eq!(all["pending"][0]["edges"], json!([NEAR, FAR]));
    assert_eq!(all["pending"][0]["annual_2023"]["amount"], "66");
    index["hh"]["1000003"]["annual_t"] = json!(i128::MAX.to_string());
    let blocked = check_index("sum-overflow", &index, &["stats"], 8);
    assert_eq!(blocked.refusals[0].code, "FWASTE-REF-530");
    assert!(blocked.result.is_none() && !blocked.next_actions.is_empty());
    index["hh"]["1000001"]["annual_t"] = json!("66.0");
    let blocked = check_index("scale-overflow", &index, &["stats"], 8);
    assert_eq!(blocked.refusals[0].code, "FWASTE-REF-530");
    assert!(blocked.result.is_none() && !blocked.next_actions.is_empty());
}

#[test]
fn every_listing_and_reporter_is_counted_once() {
    let all = read("stats", &["stats"], 0).result.unwrap()["link_stats"].take();
    assert_eq!(
        all["listings"],
        json!({"total":4,"without_a_reporter_id":0,"id_absent_from_this_release":1})
    );
    assert_eq!(all["reporters"], json!({"total":3,"without_a_listing":1}));
    assert_eq!(all["links"]["total"], 3);
    assert_eq!(all["links"]["one_to_one"], 1);
    assert_eq!(all["links"]["shared_reporter"], 2);
    assert_eq!(
        all["distance"],
        json!({"within_1_km":2,"over_1_to_10_km":0,"over_10_km":1,"no_point":0})
    );
    let review = all["needs_review"].as_array().unwrap();
    let edges: Vec<_> = review.iter().map(|r| &r["edge"]).collect();
    assert_eq!(edges, [FAR, NEAR], "the farthest pair comes first");
    assert_eq!(
        review[0]["reasons"],
        json!([
            "more_than_10_km_apart",
            "several_listings_share_the_reporter"
        ])
    );
    // One degree on a sphere of 6,371,008.8 m is 111,195 m.
    assert_eq!(review[0]["meters"], 111_195);

    // The states add up to the whole.
    let part = |s: &str| {
        read("stats-state", &["stats", "--state", s], 0)
            .result
            .unwrap()["link_stats"]
            .take()
    };
    let parts = ["tx", "ca", "pa"].map(part);
    for path in [
        "/listings/total",
        "/reporters/total",
        "/links/total",
        "/reporters/without_a_listing",
    ] {
        let sum: u64 = parts
            .iter()
            .map(|p| p.pointer(path).unwrap().as_u64().unwrap())
            .sum();
        assert_eq!(all.pointer(path).unwrap().as_u64(), Some(sum), "{path}");
    }
    read("stats-nowhere", &["stats", "--state", "ZZ"], 2);
}

#[test]
fn a_shared_id_joins_sites_and_never_units_or_owners() {
    let args = ["review", CLEAN, "--relation"];
    let link = read("clean", &args, 0).result.unwrap()["link"].take();
    assert_eq!(link["needs_review"], json!([]));
    assert_eq!(link["compared"]["meters"], 0);
    assert_eq!(link["compared"]["same_county"], true);
    // Both names say "example". The kind word "listing" appears on one side only.
    assert_eq!(link["compared"]["shared_name_words"], json!(["example"]));
    assert_eq!(supported(&link, "same_physical_complex"), true);
    assert_eq!(supported(&link, "co_located"), true);
    assert_eq!(supported(&link, "covers_unit"), false);
    assert_eq!(supported(&link, "same_legal_entity"), false);

    // A tie leaves the site relation open even when the points agree.
    let tied = read("tied", &["review", NEAR, "--relation"], 0)
        .result
        .unwrap()["link"]
        .take();
    assert_eq!(tied["also_claimed_by"], json!([FAR]));
    assert_eq!(supported(&tied, "same_physical_complex"), Value::Null);
    assert_eq!(supported(&tied, "co_located"), true);
}

#[test]
fn a_pair_too_far_apart_is_refused_with_both_records_and_a_command_that_runs() {
    let env = read("far", &["review", FAR, "--relation"], 4);
    assert_eq!(env.refusals[0].code, "FWASTE-REF-903");
    let link = &env.result.as_ref().unwrap()["link"];
    assert_eq!(link["compared"]["meters"], 111_195);
    assert_eq!(supported(link, "same_physical_complex"), Value::Null);
    assert_eq!(supported(link, "co_located"), false);
    let commands = cmd_argvs(&env);
    assert_eq!(commands.len(), 1);
    let (exit, shown) = fwaste("far-next", &argv_of(&commands[0]));
    assert_eq!(exit, 0, "{}", why(&shown));
    let site = &shown.result.unwrap()["site"];
    assert_eq!(site["id"], "lmop:8");
    assert_eq!(site["reporter"]["id"], "hh:1000001");

    let absent = read("absent", &["review", "lmop:9/hh:1999999"], 5);
    assert_eq!(absent.refusals[0].code, "FWASTE-REF-253");
}

#[test]
fn state_grades_follow_the_cut() {
    let opts = state::flags();
    let mut argv = vec!["twin", "link", "stats"];
    argv.extend(opts.iter().map(String::as_str));
    let (exit, env) = fwaste("state-grades", &argv);
    assert_eq!(exit, 0, "{}", why(&env));
    let stats = &env.result.unwrap()["link_stats"];
    assert_eq!(
        stats["state_record_grades"],
        json!({"CA":{"A":2,"none":1},"TX":{"A":3}})
    );
    // Texas was captured before California. A cut between the two sees Texas alone.
    let at = argv.iter().position(|a| *a == "--as-of").unwrap() + 1;
    argv[at] = "2026-12-01T05:46:30Z";
    let (exit, env) = fwaste("state-grades-early", &argv);
    assert_eq!(exit, 0, "{}", why(&env));
    let stats = &env.result.unwrap()["link_stats"];
    assert_eq!(stats["state_record_grades"], json!({"TX":{"A":3}}));
}
