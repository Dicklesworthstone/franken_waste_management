//! Independent checks on mapped rows before the cross-language replay.
use fwaste_ingest::field::join_report::mapped::{MAX_BYTES, PROFILE, reconcile};
use serde_json::{Value, json};

fn sample() -> Value {
    json!({
        "profile": PROFILE, "manifest_sha256": "a".repeat(64),
        "format": "fwaste-operator-sample-v2", "provenance": "synthetic",
        "period_start": "2026-11-01T00:00:00Z", "period_end": "2026-12-01T00:00:00Z",
        "as_known_at": "2026-12-01T00:00:00.000001Z", "extracted_at": "2026-12-01T02:00:00Z",
        "billing_invoice_window": null,
        "datasets": {
            "scale": {"kind": "tickets", "rows": [{
                "id":"T", "revision":"a", "status":"active", "event_at":"2026-11-30T23:00:00Z",
                "known_at":"2026-11-30T23:30:00Z", "lane_id":"1", "tare_source":"weighed",
                "gross":"2.1", "tare":"0.1", "net":"2", "resolution":"0.1", "unit":"lb",
                "scale_class":"CertifiedStatic", "mass_basis":"AsReceived", "movement":"inbound"
            }]},
            "calls": {"kind":"stops","rows":[]},
            "proof": {"kind":"links","rows":[]}
        },
        "joins":[{"id":"association", "kind":"stop_ticket", "left_dataset":"calls", "right_dataset":"scale"}],
        "controls":[{"dataset_id":"scale","kind":"net_mass","unit":"kg","amount":"0.90718474",
                     "movement":"inbound","basis":"AsReceived"}],
    })
}

fn facts(input: &Value) -> Value {
    let output = reconcile(&serde_json::to_vec(input).unwrap()).unwrap();
    assert_eq!(output["production_admission_performed"], false);
    assert_eq!(output["field_checkpoint_met"], false);
    assert_eq!(output["validates_financial_lift"], false);
    output["facts"].clone()
}

fn refused(input: &Value, code: u16) {
    let err = reconcile(&serde_json::to_vec(input).unwrap()).unwrap_err();
    let r = err.refusal().expect("typed refusal");
    assert_eq!(r.code, code);
    assert!(!r.next().why.is_empty());
}

#[test]
fn exactly_at_cut_a_revision_replaces_the_old_observation_even_when_reordered() {
    let mut input = sample();
    let old = input["datasets"]["scale"]["rows"][0].clone();
    let mut edit = old.clone();
    edit["revision"] = json!("b");
    edit["supersedes"] = json!("a");
    edit["known_at"] = json!("2026-11-30T19:00:00.000001-05:00");
    edit["net"] = json!("1.9");
    let mut future = edit.clone();
    future["known_at"] = json!("2026-12-01T00:00:00.000002Z");
    future["status"] = json!("unknown-future-status");
    input["datasets"]["scale"]["rows"] = json!([edit, old, old, future]);
    let after = facts(&input);
    assert_eq!(after["counts"]["scale"]["duplicate"], 1);
    assert_eq!(after["counts"]["scale"]["future"], 1);
    assert_eq!(after["counts"]["scale"]["superseded"], 1);
    assert_eq!(after["selected"]["scale"]["T"], json!([1, true]));
    assert_eq!(
        after["observations"]["scale"]["T"],
        json!(["861825503", "45359237"])
    );
    assert_eq!(
        after["controls"][0],
        json!(["907184740", "861825503", "-45359237", "mismatch"])
    );
    input["as_known_at"] = json!("2026-12-01T00:00:00Z");
    let before = facts(&input);
    assert_eq!(before["counts"]["scale"]["future"], 2);
    assert_eq!(
        before["controls"][0],
        json!(["907184740", "907184740", "0", "matched"])
    );
    input["as_known_at"] = json!("2026-12-01T00:00:00.000002Z");
    refused(&input, 254);
}

#[test]
fn reject_missing_predecessors_forks_clock_reversals_conflicts_and_disconnected_cycles() {
    let mut input = sample();
    let a = input["datasets"]["scale"]["rows"][0].clone();
    let revision = |id: &str, parent: &str| {
        let mut row = a.clone();
        row["revision"] = json!(id);
        row["supersedes"] = json!(parent);
        row
    };
    let b = revision("b", "a");
    let mut earlier = b.clone();
    earlier["known_at"] = json!("2026-11-30T23:29:59Z");
    for chain in [
        json!([b]),
        json!([a, b, revision("c", "a")]),
        json!([a, earlier]),
        json!([a, revision("a", "a")]),
        json!([a, revision("b", "c"), revision("c", "b")]),
    ] {
        input["datasets"]["scale"]["rows"] = chain;
        refused(&input, 532);
    }
}

#[test]
fn links_are_evidence_not_multipliers_and_one_account_is_not_a_scale_reading() {
    let mut input = sample();
    for (i, (id, account, method)) in [
        ("one", "A", "attested"),
        ("two", "A", "direct"),
        ("three", "B", "inferred"),
        ("one", "A", "direct"),
    ]
    .into_iter()
    .enumerate()
    {
        if i < 3 {
            input["datasets"]["calls"]["rows"]
                .as_array_mut()
                .unwrap()
                .push(json!({
                    "id":id, "account_id":account, "revision":"a", "status":"active",
                    "event_at":"2026-11-30T18:00:00Z","known_at":"2026-11-30T18:01:00Z"
                }));
        }
        input["datasets"]["proof"]["rows"]
            .as_array_mut()
            .unwrap()
            .push(json!({
                "id":format!("E{i}"), "revision":"a", "status":"active","method":method,
                "known_at":"2026-11-30T23:59:00Z","relation_kind":"stop_ticket",
                "left_dataset":"calls","left_id":id,"right_dataset":"scale","right_id":"T"
            }));
    }
    let f = facts(&input);
    assert_eq!(f["joins"][0]["observed_pairs"], 2);
    assert_eq!(f["joins"][0]["inferred_pairs"], 1);
    assert_eq!(f["joins"][0]["duplicate_evidence"], 1);
    assert_eq!(f["joins"][0]["attested_pairs"], 0);
    assert_eq!(f["joins"][0]["left"]["unmatched"], 1);
    assert_eq!(
        f["intervals"],
        json!([[
            "A",
            "AsReceived",
            "inbound",
            "0",
            "907184740",
            [["scale", "T"]]
        ]])
    );
    input["datasets"]["proof"]["rows"][1]["method"] = json!("attested");
    let mixed = facts(&input);
    assert_eq!(mixed["joins"][0]["left"]["attested_only_matched"], 1);
    assert_eq!(mixed["intervals"], f["intervals"]);
    input["datasets"]["proof"]["rows"][1]["right_id"] = json!("absent");
    refused(&input, 254);
}

#[test]
fn selected_quantities_must_be_exact_and_dimensions_must_be_supported() {
    for (key, value) in [
        ("unit", "ton"),
        ("resolution", "0"),
        ("resolution", "0.3"),
        ("gross", "0.00000000001"),
        ("scale_class", "Estimated"),
        ("scale_class", "InMotion"),
        ("mass_basis", "ambiguous"),
        ("net", "-1"),
        ("movement", "unknown"),
        ("event_at", "2026-11-31T10:00:00Z"),
        ("known_at", "2026-11-20T08:00:00.0000001Z"),
        ("known_at", "2026-11-20T08:00:00+26:00"),
    ] {
        let mut input = sample();
        input["datasets"]["scale"]["rows"][0][key] = json!(value);
        refused(&input, 254);
    }
    let mut input = sample();
    input["expected_answer"] = json!({"ok":true});
    refused(&input, 254);
    assert!(reconcile(&vec![b' '; MAX_BYTES + 1]).is_err());
}

#[test]
fn duplicate_row_fields_and_invalid_posting_windows_are_not_interpreted() {
    let mut input = sample();
    let bytes = input
        .to_string()
        .replace(r#""net":"2""#, r#""net":"1","net":"2""#);
    assert!(bytes.contains(r#""net":"1","net":"2""#));
    let err = reconcile(bytes.as_bytes()).unwrap_err();
    assert_eq!(err.refusal().unwrap().code, 254);
    input["billing_invoice_window"] = json!({
        "posting_start":"2026-11-01T00:00:00Z",
        "posting_end":"2026-12-01T00:00:00.000001Z",
    });
    refused(&input, 254);
    input["format"] = json!("fwaste-operator-sample-v4");
    assert_eq!(facts(&input)["counts"]["scale"]["active"], 1);
    for (key, time) in [
        ("posting_start", "2026-11-01T00:00:00.000001Z"),
        ("posting_end", "2026-11-30T23:59:59.999999Z"),
        ("posting_end", "2026-12-01T00:00:00.000002Z"),
    ] {
        let mut bad = input.clone();
        bad["billing_invoice_window"][key] = json!(time);
        refused(&bad, 254);
    }
}

#[test]
fn a_future_relationship_cannot_select_rows_or_invalidate_a_historical_cut() {
    let mut input = sample();
    input["datasets"]["proof"]["rows"] = json!([
        {"left_dataset":"calls", "right_dataset":"scale", "relation_kind":"unknown",
         "known_at":"2026-12-01T00:00:00.000002Z"},
        {"left_dataset":"unrelated", "known_at":"2026-12-01T00:00:00.000003Z"}
    ]);
    let result = facts(&input);
    assert_eq!(result["counts"]["proof"]["future"], 2);
    assert_eq!(result["joins"][0]["future_edges"], 1);
    assert_eq!(result["joins"][0]["observed_pairs"], 0);
    assert_eq!(result["intervals"], json!([]));
    input["as_known_at"] = json!("2026-12-01T00:00:00.000002Z");
    refused(&input, 254);
}

#[test]
fn equal_placement_amounts_need_an_inbound_static_ticket_and_a_measured_cohort() {
    let mut input = sample();
    input["datasets"]["site"] = json!({"kind":"placements","rows":[{
        "id":"P", "revision":"a", "status":"active", "event_at":"2026-11-30T23:30:00Z",
        "known_at":"2026-11-30T23:50:00Z", "measurement_kind":"measured",
        "role":"Adc", "cell_id":"1", "zone_id":"2", "lift_id":"3",
        "mass":"2", "unit":"lb", "resolution":"0.1", "mass_basis":"AsReceived"
    }]});
    input["joins"] = json!([{"id":"destination", "kind":"ticket_placement",
        "left_dataset":"scale","right_dataset":"site"}]);
    input["datasets"]["proof"]["rows"] = json!([{
        "id":"L", "revision":"v1", "status":"active", "method":"direct",
        "known_at":"2026-11-30T23:59:00Z", "relation_kind":"ticket_placement",
        "left_dataset":"scale","left_id":"T","right_dataset":"site","right_id":"P"
    }]);
    assert_eq!(
        facts(&input)["placements"],
        json!([[
            [["scale", 1]],
            [["site", 1]],
            "907184740",
            "907184740",
            "0",
            "RecordedAmountsAgree",
            "AsReceived"
        ]])
    );
    for (dataset, field, value) in [
        ("scale", "movement", "outbound"),
        ("scale", "scale_class", "InMotion"),
        ("site", "cell_id", ""),
        ("site", "zone_id", ""),
        ("site", "lift_id", ""),
        ("site", "role", "Unknown"),
        ("site", "measurement_kind", "allocated"),
        ("site", "mass_basis", "Dry"),
    ] {
        let mut bad = input.clone();
        bad["datasets"]["scale"]["rows"][0]["tolerance_ppm"] = json!("10");
        bad["datasets"][dataset]["rows"][0][field] = json!(value);
        refused(&bad, 254);
    }
}

#[test]
fn even_an_unlinked_clause_retains_missing_sides_and_unassigned_evidence() {
    let mut input = sample();
    input["format"] = json!("fwaste-operator-sample-v4");
    input["datasets"]["pricing"] = json!({"kind":"clauses","rows":[{
        "id":"C","revision":"a","status":"active","scope_role":"support",
        "event_at":"2026-01-01T00:00:00Z","effective_to":"2027-01-01T00:00:00Z",
        "known_at":"2026-11-01T00:00:00Z","price_basis":"Contracted","rate":"25",
        "account_id":"a","agreement_id":"b","currency":"USD","service_unit":"Lift",
        "service_kind":"collection","line_kind":"service","rule_edition":"v1",
        "clause_kind":"fixed_unit","dispute_state":"undisputed"
    }]});
    input["datasets"]["calls"]["rows"] = json!([{
        "id":"S","revision":"a","status":"active","event_at":"2026-11-01T00:00:00Z",
        "known_at":"2026-11-01T01:00:00Z","service_unit":"Lift","planned_or_actual":"actual",
        "account_id":"a","agreement_id":"","service_kind":"collection"
    }]);
    let unlinked = facts(&input);
    assert_eq!(
        unlinked["billing"],
        json!([[
            "pricing",
            1,
            [],
            [],
            null,
            null,
            null,
            "IncompleteEvidence",
            0,
            "USD",
            "Contracted",
            [
                "missing_invoice_evidence",
                "missing_service_evidence",
                "unassigned_service_evidence"
            ]
        ]])
    );
    input["datasets"]["calls"]["rows"][0]["account_id"] = json!("other");
    assert_eq!(
        facts(&input)["billing"][0][11],
        json!(["missing_invoice_evidence", "missing_service_evidence"])
    );
    input["datasets"]["pricing"]["rows"][0]["currency"] = json!("usd");
    refused(&input, 254);
}

#[test]
fn positive_credits_sub_microcurrency_and_inexact_controls_are_not_rounded() {
    let mut input = sample();
    input["datasets"]["billing"] = json!({"kind":"invoices", "rows":[{
        "id":"line", "revision":"a", "status":"active", "event_at":"2026-11-15T00:00:00Z",
        "known_at":"2026-11-20T00:00:00Z", "amount":"-0.000001", "currency":"USD",
        "price_basis":"Contracted", "line_kind":"credit"
    }]});
    assert_eq!(
        facts(&input)["invoices"],
        json!([["USD", "Contracted", "credit", 1, "-1"]])
    );
    for v in [
        "1",
        "-0.0000001",
        "1e-10",
        "-9999999999999999999999999999999999999999999",
    ] {
        input["datasets"]["billing"]["rows"][0]["amount"] = json!(v);
        refused(&input, 254);
    }
    let mut input = sample();
    input["controls"][0]["amount"] = json!("0.0000000001");
    refused(&input, 254);
}
