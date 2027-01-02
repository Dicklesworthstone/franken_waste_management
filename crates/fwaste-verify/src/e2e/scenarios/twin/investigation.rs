//! Independent cohort and assignment arithmetic for the small pilot.
use super::{
    Checked, EARLY, EDGE, INDEX, PEER, SET, SITE, STATE, Visit, card_pin, descriptor, require,
};
use fwaste_wire::canonical::from_strict_json;
use serde_json::{Value, json};

const CARDS: &[u8] = include_bytes!("../../../../../../tests/e2e/bd-043/pilot-cards.json");

fn sources(cut: &str, texas: bool) -> Checked<Value> {
    let data: Value = from_strict_json(CARDS).map_err(|_| "invalid reference cards")?;
    let mut result = json!({});
    for kind in ["activity", "operator", "owner"] {
        let key = format!("ca.swis.{kind}@{}", &cut[..10]);
        result[&key] = data["sources"][&key].clone();
    }
    if texas {
        result["tx.as187@fy2024"] = data["sources"]["tx.as187@fy2024"].clone();
    }
    Ok(result)
}

fn interval(lo: &str, hi: &str) -> Value {
    json!({"lo":lo,"hi":hi})
}

fn bench(name: &str, r: &Value) -> Checked<()> {
    require(
        r["coverage"] == json!({"states":["CA","TX"],"national":false,"reporters_in_release":7})
            && r["design_band_bps"] == "0",
        "a pilot is not national",
    )?;
    let planned = json!({"reporters":3,"open_2023":3});
    let mut ca = json!({"state":"CA","planned":planned,"unit":"st/cy","measure":"density_that_would_reconcile_the_two",
        "observed":{"compared":2,"by_grade":{"A":2},"left_out":{"unmatched":1},"state_figure_is_zero":0}});
    let mut tx = json!({"state":"TX","planned":planned,"unit":"ratio","measure":"federal_room_over_state_room",
        "observed":{"compared":1,"by_grade":{"A":1},"left_out":{"shared_permit":2},"state_figure_is_zero":0}});
    if name != "cohort" {
        // TX has only one comparable filing, 661.38 st over 1,000 st.
        // In CA the second denominator changes from 100 to 900 cy. The
        // over-capacity observation remains negative in both samples.
        let early = name == "observed";
        let bounds = if early {
            [
                ("1.8757", "1.8758"),
                ("4.4049", "4.4050"),
                ("6.9341", "6.9342"),
            ]
        } else {
            [
                ("-0.3493", "-0.3492"),
                ("-0.0451", "-0.0450"),
                ("0.2591", "0.2592"),
            ]
        };
        for (k, (lo, hi)) in ["p25", "p50", "p75"].into_iter().zip(bounds) {
            ca[k] = interval(lo, hi);
            tx[k] = interval("0.6613", "0.6614");
        }
        ca["negative"] = json!({"certain":1,"possible":1});
        ca["outside_declared_density"] =
            json!({"hi":"0.90","lo":"0.40","sites":if early {2} else {1}});
        tx["negative"] = json!({"certain":0,"possible":0});
    }
    require(
        r["bench"] == json!([ca, tx]),
        "cohort counts, exclusions, units or quartiles changed",
    )
}

fn queue(tasks: bool, cut: &str, r: &Value) -> Checked<()> {
    let key = if tasks { "tasks" } else { "contradictions" };
    let rows = r[key].as_array().ok_or("no task or contradiction array")?;
    // The queue is ordered by priority, then decreasing whole-short-ton gap.
    // In the CA overfill both bounds are negative. TX permit 12 is excluded.
    // The second filing settles only 2000004, so the other two dated
    // comparisons have to survive both the replacement and its interruption.
    let overfill = json!({"contradiction":"capacity_below_cumulative","design_error_to_reconcile_bps":"4779",
        "federal_st":["-66","-65"],"state_st":["40","90"],"gap_st":"105","higher":"state","measured_on":"2023-06-30"});
    let expansion = json!({"contradiction":"empty_intersection","design_error_to_reconcile_bps":"3072",
        "federal_st":["661","662"],"state_st":["1000","1000"],"gap_st":"338","higher":"state","measured_on":"2024-08-31"});
    let mut cases = vec![
        ("2000005", "CA", "current_design_capacity", overfill),
        ("2000001", "TX", "expansion_record", expansion),
    ];
    if cut == EARLY {
        let older = json!({"contradiction":"empty_intersection","design_error_to_reconcile_bps":"7769",
            "federal_st":["946","947"],"state_st":["40","90"],"gap_st":"856","higher":"federal","measured_on":"2022-06-01"});
        cases.insert(1, ("2000004", "CA", "newer_state_measurement", older));
    }
    let total = cases.len();
    require(
        rows.len() == total
            && r["population"]
                == json!({
        "apart_if_design_is_off_by_bps":{"500":total,"1000":total,"2000":total,"3000":total,"5000":usize::from(cut==EARLY)},
        "compared":3,"conflicts":total,"design_band_bps":"0","left_out":{"shared_permit":2,"unmatched":1},
        "order":"disposal above design capacity first, then the gap in short tons"}),
        "changed conflict population or sensitivity",
    )?;
    for (row, (id, state, resolver, comparison)) in rows.iter().zip(cases) {
        let set = format!("remaining:hh:{id}");
        let site = json!({"county":"Test","id":format!("hh:{id}"),
            "name":format!("Example {id}"),"state":state});
        require(
            row["set_id"] == set && row["site"] == site,
            "different task queue member",
        )?;
        if tasks {
            require(
                row["id"] == format!("task:{set}")
                    && row["priced"] == false
                    && row["resolver"] == resolver
                    && row["kind"] == comparison["contradiction"]
                    && row["gap_st"] == comparison["gap_st"]
                    && row["state_measured_on"] == comparison["measured_on"]
                    && row["next"]
                        == json!({"kind":"cmd","why":"inspect the dated filings without an age limit",
                    "argv":["fwaste","twin","conflict","show",set,"--index","index.json","--pin",INDEX,
                    "--cards","cards.json","--cards-pin",STATE,"--as-of",cut]}),
                "the unpriced task does not lead to its original dispute",
            )?;
        } else {
            require(
                row["comparison"] == comparison,
                "different filed interval, measurement date, design margin or gap",
            )?;
        }
    }
    Ok(())
}

fn tons(n: u32) -> Value {
    json!({"amount":n.to_string(),"quantum":"1","unit":"t","basis":"as_disposed"})
}

fn stats(name: &str, r: &Value) -> Checked<()> {
    let tx = name == "empty";
    let edges = if tx { 1 } else { 3 };
    let mut flags = vec![];
    let mut pending = vec![];
    if !tx {
        for edge in [EDGE, PEER] {
            flags.push(
                json!({"edge":edge,"meters":0,"name":"Example 2000004","state":"CA",
                "reasons":["several_listings_share_the_reporter"]}),
            );
        }
        pending.push(json!({"reporter":SITE,"annual_2023":tons(120),"edges":[EDGE,PEER]}));
    }
    let mut mass = json!({
        "basis":{"mass":"as_disposed","year":"RY2023","geography":"reporter_state","assignment":"at_most_one_listing_per_reporter"},
        "evidence":{"class":"derived","hh_release":"b".repeat(64),"lmop_release":"c".repeat(64)},
        "knowledge":{"availability":"reported_inputs","consistency":if tx {"no_link_conflict"} else {"needs_review"},
            "estimation":"conditional","freshness":"historical","visibility":"internal_t1_lane"},
        "with_annual":if tx {3} else {7},"missing_annual":[],"reported":tons(if tx {360} else {840}),
        "without_listing":tons(if tx {240} else {600}),"awaiting_review":tons(if tx {0} else {120}),
        "linked":{"lo":tons(120),"hi":tons(if tx {120} else {240})},"pending":pending
    });
    if let Some(which) = name.strip_suffix("-stats") {
        // Enumerating (no listing, 24, 25) yields (120, 240, 240).
        let linked = tons(if which == "hold" { 120 } else { 240 });
        mass["if_applied"] = json!({"reporter":SITE,"annual_2023":tons(120),
            "linked":{"lo":linked,"hi":linked},"remaining_reporters":0});
        require(
            r["review"] == descriptor(which)?,
            "another choice was applied",
        )?;
    } else {
        require(
            r.get("review").is_none(),
            "a local decision changed another read",
        )?;
    }
    require(
        r["link_stats"]
            == json!({
                "state":tx.then_some("TX"),"annual_disposal":mass,"needs_review":flags,
                "distance":{"within_1_km":edges,"over_1_to_10_km":0,"over_10_km":0,"no_point":0},
                "links":{"total":edges,"basis":"same_ghgrp_id","grade":"A","shared_reporter":edges-1,"one_to_one":1},
                "listings":{"id_absent_from_this_release":0,"total":if tx {1} else {4},"without_a_reporter_id":if tx {0} else {1}},
                "reporters":{"total":if tx {3} else {7},"without_a_listing":if tx {2} else {5}}
            }),
        "changed reporter queue, conditional bounds or unlinked tonnage",
    )
}

fn review(name: &str, r: &Value) -> Checked<()> {
    let which = match name {
        "tie" => "assign",
        _ => name.strip_suffix("-plan").unwrap_or(name),
    };
    let item = descriptor(which)?;
    let link = &r["link"];
    let relations = link["relations"]
        .as_array()
        .ok_or("missing relation evidence")?;
    let expected = json!([
        ["same_physical_complex", null, null],
        ["co_located", true, null],
        ["covers_unit", false, "FWASTE-REF-255"],
        ["same_legal_entity", false, "FWASTE-REF-900"],
        ["candidate_match", true, null]
    ]);
    let claims: Vec<_> = relations
        .iter()
        .map(|row| json!([row["relation"], row["supported"], row["refusal"]]))
        .collect();
    let (listing, row) = if which == "peer" {
        ("lmop:25", 5)
    } else {
        ("lmop:24", 3)
    };
    require(
        link["edge"] == item["scenario"]["edge"]
            && link["also_claimed_by"] == item["scenario"]["alternatives"]
            && link["listing"]["id"] == listing
            && link["listing"]["record"]["workbook_row"] == row
            && link["reporter"]["id"] == SITE
            && link["compared"]["meters"] == 0
            && link["grade"] == "A"
            && link["basis"] == "same_ghgrp_id"
            && link["needs_review"] == json!(["several_listings_share_the_reporter"])
            && Value::Array(claims) == expected,
        "edge, alternatives or co-location claim changed",
    )?;
    if name == "tie" {
        require(
            r.get("review").is_none() && r.get("plan").is_none(),
            "an unapproved review wrote a disposition",
        )
    } else if name.ends_with("-plan") {
        require(
            r.get("review").is_none()
                && r["plan"]
                    == json!({
            "verbs":["twin.link.review"],"effects":[],"admissions":[],"written":false,"commit_supported":false,"review":item}),
            "unexpected review preview or authority",
        )
    } else {
        require(
            r["review"] == item && r.get("plan").is_none(),
            "different saved decision",
        )
    }
}

impl Visit {
    fn export(&self, name: &str, cut: &str, r: &Value) -> Checked<()> {
        let notices = sources(cut, false)?;
        let withheld: Vec<_>=notices.as_object().ok_or("missing source notices")?.iter().map(|(id,release)|json!({
            "id":id,"release":release,"fields":["remaining_capacity","measured_on","permit_records",
                "owner_and_operator_names","comparison_with_federal_filing"]
        })).collect();
        let prior = (cut != EARLY).then(|| card_pin(EARLY));
        let export = json!({"site":SITE,"file":"card.json","format":"fwaste-card-export-v1","bytes":3761,
            "digest":card_pin(cut),"replaced":prior,"withheld":withheld});
        if name.ends_with("-plan") {
            require(
                r.get("export").is_none()
                    && r["plan"]
                        == json!({"verbs":["twin.card.export"],"written":false,
                "commit_supported":false,"effects":[],"admissions":[],"out_pin":prior.unwrap_or("absent"),"export":export}),
                "unexpected card preview or destination pin",
            )
        } else {
            let plan = self.prior(if cut == EARLY {
                "initial-plan"
            } else {
                "replace-plan"
            })?;
            require(
                r["export"] == export
                    && plan["plan"]["export"] == export
                    && r.get("plan").is_none(),
                "the export changed its prior version or withheld fields",
            )
        }
    }

    fn conflict(&self, cut: &str, r: &Value) -> Checked<()> {
        let early = cut == EARLY;
        let state = &r["state_evidence"];
        let inputs = state["inputs"]
            .as_array()
            .ok_or("missing conflict inputs")?;
        let [capacity, disposed, remaining] = inputs.as_slice() else {
            return Err("expected three conflict inputs");
        };
        require(
            r["site"]["id"] == SITE
                && state["set_id"] == SET
                && state["grade"] == "A"
                && state["known_from"] == cut
                && state["sources"] == sources(cut, false)?
                && capacity["measurand"] == "hh.design_capacity"
                && capacity["value"]["amount"] == "1000"
                && capacity["source"]["citation"]["row"] == 7
                && capacity["value"]["unit"] == "t"
                && disposed["measurand"] == "hh.disposed_to_date"
                && disposed["after_last_report"]["amount"]
                    == if early { "0.000000" } else { "220.080000" }
                && remaining["measurand"] == "swis.remaining_capacity"
                && remaining["value"]["unit"] == "cy"
                && remaining["source"]["id"] == format!("ca.swis.activity@{}", &cut[..10])
                && remaining["source"]["row"] == 3
                && remaining["value"]["amount"] == if early { "100" } else { "900" },
            "changed conflict member, evidence, amount or date",
        )?;
        if early {
            require(
                state["status"] == "conflict"
                    && state["earlier"] == json!([])
                    && r["task"] == self.prior("queue")?["tasks"][1]
                    && state["comparison"]
                        == self.prior("contradictions")?["contradictions"][1]["comparison"],
                "the earlier measurements must disagree",
            )
        } else {
            let initial = &self.prior("inspect")?["state_evidence"];
            require(
                state["status"] == "overlap"
                    && r.get("task").is_none()
                    && state["comparison"]
                        == json!({"contradiction":null,"design_error_to_reconcile_bps":"0",
                    "federal_st":["506","507"],"state_st":["360","810"],"gap_st":"0","higher":null,"measured_on":"2025-11-01"})
                    && state["earlier"]
                        == json!([{"comparison":initial["comparison"],"known_from":EARLY}]),
                "the new filing must settle the dispute and preserve the earlier disagreement",
            )
        }
    }

    pub(super) fn investigate(&self, name: &str, verb: &str, cut: &str, r: &Value) -> Checked<()> {
        if verb == "twin.link.stats" {
            return stats(name, r);
        }
        if verb == "twin.link.review" {
            return review(name, r);
        }
        require(
            r["state_file"]
                == json!({"digest":STATE,"tier":"T3","permitted_use":"internal_state_facts","states":["CA","TX"]}),
            "pilot state inputs changed",
        )?;
        match verb {
            "twin.conflict.show" => return self.conflict(cut, r),
            "twin.card.export" => return self.export(name, cut, r),
            _ => {}
        }
        require(
            r["sources"] == sources(cut, true)?,
            "wrong release citations",
        )?;
        match verb {
            "twin.bench.plan" | "twin.bench" => bench(name, r),
            "twin.contradictions" | "twin.tasks" => queue(verb == "twin.tasks", cut, r),
            _ => Err("unexpected twin verb"),
        }
    }
}
