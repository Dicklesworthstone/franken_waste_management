//! Links between LMOP listings and federal reporters, on the synthetic federal index. Two listings there claim
//! reporter 1000001, and one of those two sits a degree of latitude (111 km) from it.
use super::site::flags;
use super::{argv_of, cmd_argvs, fwaste, state, why};
use fwaste_wire::claimcheck::check_result;
use fwaste_wire::envelope::Envelope;
use serde_json::{Value, json};

pub(super) const CLEAN: &str = "lmop:10/hh:1000002";
const NEAR: &str = "lmop:7/hh:1000001";
const FAR: &str = "lmop:8/hh:1000001";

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
