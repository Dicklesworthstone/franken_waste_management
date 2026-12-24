//! A survey review must use the same evidence and authority as the read it explains.
use super::{argv_of, checked_in, cmd_argvs, fresh, source_fixture::digest, why};
use fwaste_wire::envelope::{Envelope, NextActionKind, World};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

const CUT: &str = "2026-01-03T10:00:00Z";
const SURVEY: &str = "receiving yard's survey.json";
const GRANT: &str = "review authority.json";
const EXAMPLE: &str = include_str!("../../../../tests/e2e/bd-039/loads.json");

fn permit(dir: &Path, verbs: &[&str]) {
    let grant = json!({
        "id":"mandate.survey","desk":"disposal","world":"shadow","principal":"reviewer",
        "allowed_verbs":verbs,"exposure_limits":[],"expires_at_secs":4_102_444_800i64,
        "granted_by":"charter.lead","policy_id":"policy.survey","policy_quarantined":false
    });
    fs::write(dir.join(GRANT), grant.to_string()).unwrap();
}

fn survey(dir: &Path, edit: impl FnOnce(&mut Value)) -> String {
    let mut file: Value = serde_json::from_str(EXAMPLE).unwrap();
    edit(&mut file);
    let data = serde_json::to_vec(&file).unwrap();
    fs::write(dir.join(SURVEY), &data).unwrap();
    digest(&data)
}

fn args<'a>(verb: &'a str, pin: &'a str, cut: &'a str) -> Vec<&'a str> {
    vec![
        "--world",
        "shadow",
        "--mandate",
        GRANT,
        "--principal",
        "reviewer",
        "airspace",
        verb,
        "--survey",
        SURVEY,
        "--pin",
        pin,
        "--zones",
        "--def",
        "net_apparent",
        "--as-of",
        cut,
    ]
}

fn run(dir: &Path, step: &str, argv: &[&str], expected: i32) -> Envelope {
    let (exit, env) = checked_in("GATE-CORE-02", "BD-014", step, argv, Some(dir));
    assert_eq!(exit, expected, "{step}: {}", why(&env));
    assert_eq!(env.world, World::Shadow);
    assert_eq!(env.principal.as_deref(), Some("reviewer"));
    assert_eq!(env.mandate.as_deref(), Some("mandate.survey"));
    assert!(env.receipts.is_empty() && env.plan_digest.is_none());
    if let Some(refusal) = env.refusals.first() {
        assert_eq!(env.next_actions[0], refusal.next);
    }
    env
}

fn follow(dir: &Path, step: &str, env: &Envelope, expected: i32) -> Envelope {
    let cmds = cmd_argvs(env);
    assert_eq!(cmds.len(), 1);
    assert_eq!(cmds[0][0], "fwaste");
    let next = run(dir, step, &argv_of(&cmds[0]), expected);
    assert_eq!(next.as_of, env.as_of);
    next
}

#[test]
fn flag_like_file_names_stay_values_on_every_follow_up() {
    let scratch = fresh("survey-values");
    let dir = &scratch.0;
    let pin = survey(dir, |_| {});
    permit(dir, &["airspace.status", "airspace.auf"]);
    fs::copy(dir.join(GRANT), dir.join("--plan")).unwrap();
    fs::copy(dir.join(SURVEY), dir.join("--help")).unwrap();
    let argv = [
        "--world",
        "shadow",
        "--principal",
        "reviewer",
        "--mandate=--plan",
        "airspace",
        "auf",
        "--survey=--help",
        "--pin",
        &pin,
        "--def",
        "net_apparent",
        "--as-of",
        CUT,
        "--plan",
    ];
    let plan = run(dir, "literal-flag-plan", &argv, 0);
    let read = follow(dir, "literal-flag-auf", &plan, 0);
    assert_eq!(read.verb, "airspace.auf");
    assert!(read.result.as_ref().unwrap()["auf"].is_object());
    let status = follow(dir, "literal-flag-status", &read, 0);
    assert_eq!(status.verb, "airspace.status");
    assert_eq!(status.result.unwrap()["custody"]["evidence"]["file"], pin);
    fs::copy(dir.join(SURVEY), dir.join("<field>")).unwrap();
    let mut ambiguous = argv[..argv.len() - 1].to_vec();
    ambiguous[7] = "--survey=<field>";
    let original = run(dir, "literal-slot", &ambiguous, 0);
    assert_eq!(original.verb, "airspace.auf");
    assert_eq!(original.next_actions[0].kind, NextActionKind::Human);
    assert!(original.next_actions[0].argv.is_empty());
}

#[test]
fn a_checked_plan_reopens_the_exact_request_under_the_original_grant() {
    let scratch = fresh("survey-grant");
    let dir = &scratch.0;
    let pin = survey(dir, |f| {
        for field in ["movements", "tickets", "parcels"] {
            let rows = f["mass"]["cell_entries"][field].as_array_mut().unwrap();
            rows.push(rows[0].clone());
            rows.reverse();
        }
    });
    for (verb, other) in [("auf", "airspace.status"), ("status", "airspace.auf")] {
        let target = format!("airspace.{verb}");
        permit(dir, &[&target]);
        let mut request = args(verb, &pin, CUT);
        request.push("--plan");
        let plan = run(dir, &format!("{verb}-ready"), &request, 0);
        let report = plan.result.as_ref().unwrap();
        assert_eq!(report["decision_grade"], false);
        assert!(
            report.get("custody").is_none()
                && report.get("airspace").is_none()
                && report.get("auf").is_none()
        );
        let p = &report["plan"];
        assert_eq!(p["verbs"], json!([target]));
        assert_eq!(p["ready"], true);
        assert_eq!(p["mass_source"], "cell_entries");
        assert_eq!(p["expected_exit"], 0);
        assert_eq!(p["expected_refusals"], json!([]));
        assert_eq!(p["survey"], SURVEY);
        assert_eq!(p["pin"], pin);
        assert_eq!(p["definition"], "net_apparent");
        assert_eq!(p["zones"], true);
        assert_eq!(
            p["load_review"],
            json!({
                "expected_loads":3, "visible_movements":3, "visible_tickets":3,
                "visible_parcels":3, "count_matches":true
            })
        );
        let read = follow(dir, &format!("{verb}-read"), &plan, 0);
        let result = read.result.as_ref().unwrap();
        assert_eq!(read.verb, target);
        assert_eq!(result["custody"]["evidence"]["file"], pin);
        assert!(result["zones"].is_array());
        assert_eq!(
            result["custody"]["reconciliation"]["entries"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
        if verb == "status" {
            assert_eq!(
                result["airspace"]["holds"]["st"],
                json!({"lo":"40.000000","hi":"60.000000","bounded":true})
            );
        } else {
            assert_eq!(
                result["auf"]["st_per_yd3"],
                json!({"lo":"0.400000","hi":"0.600000","bounded":true})
            );
        }
        assert!(cmd_argvs(&read).is_empty() && why(&read).contains(other));
        permit(dir, &[other]);
        let denied = follow(dir, &format!("{verb}-recheck"), &plan, 7);
        assert_eq!(denied.refusals[0].code, "FWASTE-REF-301");
        assert!(denied.result.is_none());
    }
}

#[test]
fn a_review_finds_both_sides_of_a_cancelling_error_and_never_adopts_a_new_pin() {
    let scratch = fresh("survey-mass");
    let dir = &scratch.0;
    permit(dir, &["airspace.status", "airspace.auf"]);
    let pin = survey(dir, |f| {
        let loads = &mut f["mass"]["cell_entries"];
        loads["movements"][0]["exact"] = json!("3628738960001");
        loads["movements"][1]["exact"] = json!("1814369479999");
        loads["movements"].as_array_mut().unwrap().reverse();
        let mut hidden = loads["tickets"][0].clone();
        hidden["id"] = json!("later-ticket");
        hidden["known_from"] = json!("2026-01-03T10:00:01Z");
        loads["tickets"].as_array_mut().unwrap().push(hidden);
    });
    for verb in ["status", "auf"] {
        let failed = run(
            dir,
            &format!("{verb}-wrong-mass"),
            &args(verb, &pin, CUT),
            8,
        );
        assert_eq!(failed.refusals[0].code, "FWASTE-REF-146");
        assert!(failed.result.is_none());
        let review = follow(dir, &format!("{verb}-which-movements"), &failed, 8);
        assert_eq!(review.refusals[0].code, "FWASTE-REF-146");
        assert!(cmd_argvs(&review).is_empty());
        let result = review.result.unwrap();
        let p = &result["plan"];
        assert_eq!(p["ready"], false);
        assert_eq!(p["expected_exit"], 8);
        assert_eq!(p["expected_refusals"], json!(["FWASTE-REF-146"]));
        assert_eq!(p["pin"], pin);
        assert_eq!(p["load_review"]["visible_tickets"], 3);
        let issues = &p["load_review"]["issues"];
        assert_eq!(issues.as_array().unwrap().len(), 2);
        for (i, id) in ["place-a", "place-b"].iter().enumerate() {
            assert_eq!(issues[i]["id"], *id);
            assert!(
                issues[i]["why"]
                    .as_str()
                    .unwrap()
                    .contains("FWASTE-REF-146")
            );
        }
        for private in [
            "later-ticket",
            "synthetic-account",
            "synthetic-truck",
            "account_token",
            "price_lines",
        ] {
            assert!(!result.to_string().contains(private));
        }
    }
    let corrected = survey(dir, |_| {});
    assert_ne!(pin, corrected);
    let mut old = args("status", &pin, CUT);
    old.push("--plan");
    let stale = run(dir, "stale-pin", &old, 8);
    assert_eq!(stale.refusals[0].code, "FWASTE-REF-530");
    assert!(stale.result.is_none());
    assert_eq!(stale.next_actions[0].kind, NextActionKind::Human);
    assert!(!why(&stale).contains(&corrected));
    let fixed = run(
        dir,
        "reviewed-correction",
        &args("status", &corrected, CUT),
        0,
    );
    assert_eq!(
        fixed.result.unwrap()["custody"]["reconciliation"]["placed"]["load_total_ug"],
        "6350293180000"
    );
}

#[test]
fn unavailable_evidence_and_bounded_diagnostics_are_distinct() {
    let scratch = fresh("survey-incomplete");
    let dir = &scratch.0;
    permit(dir, &["airspace.auf"]);
    let pin = survey(dir, |f| {
        let loads = &mut f["mass"]["cell_entries"];
        loads["movements"].as_array_mut().unwrap().pop();
        for i in (0..24).rev() {
            let mut extra = loads["tickets"][0].clone();
            extra["id"] = json!(format!("unlinked-{i:02}"));
            loads["tickets"].as_array_mut().unwrap().push(extra);
        }
    });
    for (cut, visible) in [
        ("2026-01-02T08:59:59Z", false),
        ("2026-01-02T09:00:00Z", true),
    ] {
        let failed = run(
            dir,
            &format!("missing-{visible}"),
            &args("auf", &pin, cut),
            4,
        );
        let next = follow(dir, &format!("links-{visible}"), &failed, 4);
        assert_eq!(next.refusals[0].code, "FWASTE-REF-254");
        assert!(cmd_argvs(&next).is_empty());
        let result = next.result.unwrap();
        let p = &result["plan"];
        assert_eq!(p["available_at_cut"], visible);
        assert_eq!(p["ready"], false);
        if !visible {
            assert!(p.get("load_review").is_none() && p.get("surfaces").is_none());
            assert!(!p.to_string().contains("unlinked-"));
            continue;
        }
        let review = &p["load_review"];
        assert_eq!(review["count_matches"], false);
        assert_eq!(review["visible_movements"], 2);
        assert_eq!(review["visible_tickets"], 27);
        assert_eq!(review["issue_count"], 26);
        assert_eq!(review["issues"].as_array().unwrap().len(), 20);
        assert_eq!(review["issues"][0]["id"], "scale-c");
        assert_eq!(review["issues"][19]["id"], "unlinked-18");
        assert_eq!(review["truncated"], true);
    }
}

#[test]
fn the_review_distinguishes_disputed_references_from_missing_ones() {
    let scratch = fresh("survey-disputed");
    let dir = &scratch.0;
    permit(dir, &["airspace.status"]);
    for reverse in [true, false] {
        let pin = survey(dir, |f| {
            let rows = f["mass"]["cell_entries"]["movements"]
                .as_array_mut()
                .unwrap();
            rows[1]["id"] = json!("place-a");
            if reverse {
                rows.reverse();
            }
        });
        let failed = run(dir, "disputed-movement", &args("status", &pin, CUT), 6);
        assert_eq!(failed.refusals[0].code, "FWASTE-REF-532");
        let review = follow(dir, "disputed-review", &failed, 6);
        let result = review.result.unwrap();
        let links = &result["plan"]["load_review"];
        assert_eq!(links["visible_movements"], 2);
        assert_eq!(links["issue_count"], 1);
        assert_eq!(links["issues"][0]["id"], "place-a");
        assert!(
            links["issues"][0]["why"]
                .as_str()
                .unwrap()
                .contains("conflicting")
        );
    }
    let pin = survey(dir, |f| {
        let loads = &mut f["mass"]["cell_entries"];
        loads["movements"][1]["basis"]["ticket_id"] = json!("scale-a");
        loads["parcels"].as_array_mut().unwrap().pop();
    });
    let failed = run(dir, "shared-and-missing", &args("status", &pin, CUT), 4);
    let review = follow(dir, "shared-and-missing-review", &failed, 4);
    let result = review.result.unwrap();
    let links = &result["plan"]["load_review"];
    assert_eq!(links["issue_count"], 3);
    for (i, (id, reason)) in [
        ("place-b", "already assigned"),
        ("place-c", "no visible parcel"),
        ("scale-b", "no visible placement"),
    ]
    .into_iter()
    .enumerate()
    {
        let row = &links["issues"][i];
        assert_eq!(row["id"], id);
        assert!(row["why"].as_str().unwrap().contains(reason), "{row}");
    }
}

#[test]
fn a_filed_range_never_claims_individual_load_support() {
    let scratch = fresh("survey-filed");
    let dir = &scratch.0;
    permit(dir, &["airspace.auf"]);
    let pin = survey(dir, |f| {
        f["mass"] = json!({"unit":"st","basis":"as_received",
                           "waste":["4","6"],"alternative_cover":["0","0"]});
    });
    let mut request = args("auf", &pin, CUT);
    request.push("--plan");
    let ready = run(dir, "filed-review", &request, 0);
    let p = &ready.result.as_ref().unwrap()["plan"];
    assert_eq!(p["mass_source"], "reported_ranges");
    assert!(p.get("load_review").is_none());
    let read = follow(dir, "filed-read", &ready, 0).result.unwrap();
    assert!(read.get("custody").is_none());
    assert_eq!(
        read["auf"]["st_per_yd3"],
        json!({"lo":"0.400000","hi":"0.600000","bounded":true})
    );
}
