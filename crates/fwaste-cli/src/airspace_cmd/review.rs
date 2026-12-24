//! Inspect a pinned survey without authorizing any placement. The ordinary read determines
//! readiness. Per-load diagnostics below can explain failures, never override one.

use super::loads::Loads;
use super::{Call, Date, Envelope, File, Globals, Mass, NextAction, TxTime};
use crate::run::repeat_action;
use fwaste_core::ids::SiteId;
use fwaste_core::stream::parcels::{MovementBasis, reconcile_cell_entries_at};
use serde_json::{Value, json};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn remedy(env: &mut Envelope, action: NextAction) {
    for refusal in &mut env.refusals {
        refusal.next = action.clone();
    }
    env.next_actions = vec![action];
}

pub(super) fn bind(env: &mut Envelope, file: &File, call: &Call, globals: &Globals, cut: TxTime) {
    if env.refusals.is_empty() && (!globals.plan || !env.ok) {
        return;
    }
    if !globals.plan {
        let next = repeat_action(
            call,
            globals,
            Some(&env.as_of),
            true,
            "Inspect the same survey and its visible load links. A blocked plan keeps the original refusal and identifies the evidence to correct.",
        );
        remedy(env, next);
        return;
    }
    let mut plan = json!({
        "verbs": [call.verb.id], "effects": [], "admissions": [], "commit_supported": false,
        "survey": call.flag("--survey"), "pin": call.flag("--pin"), "definition": call.flag("--def"),
        "zones": call.has("--zones"), "ready": env.ok, "expected_exit": env.exit.code(),
        "expected_refusals": env.refusals.iter().map(|r| r.code.as_str()).collect::<Vec<_>>(),
    });
    let visible = file.available(cut).unwrap_or(false);
    plan["available_at_cut"] = json!(visible);
    // Never reveal a future register's count, surfaces or identifiers to an earlier review.
    if visible {
        let [first, last] = &file.surveys;
        plan["surfaces"] = json!({
            "distinct": first.id != last.id, "same_datum": first.datum == last.datum,
            "masked": [first.masked, last.masked], "from": first.flown_on, "to": last.flown_on,
        });
        let mut ids = BTreeSet::new();
        plan["distinct_zones"] = json!(
            file.zones
                .iter()
                .all(|z| !z.id.trim().is_empty() && ids.insert(&z.id))
        );
        match &file.mass {
            Mass::Measured { cell_entries } => {
                plan["mass_source"] = json!("cell_entries");
                plan["load_review"] = links(file, cell_entries, cut, !env.ok);
            }
            Mass::Reported { .. } => plan["mass_source"] = json!("reported_ranges"),
        }
    }
    env.result =
        Some(json!({"kind":"report", "scope":file.scope, "decision_grade":false, "plan":plan}));
    let action = if env.ok {
        repeat_action(
            call,
            globals,
            Some(&env.as_of),
            false,
            "Read the checked survey at this cut.",
        )
    } else if !visible {
        NextAction::human(
            "Obtain both completed surveys and the placement register that were available at the requested cutoff. Do not backdate later evidence.",
        )
    } else {
        NextAction::human(
            "Check the reported surfaces, zones and load identifiers against the original surveys and scale register. Obtain a reviewed correction and its independent pin before retrying.",
        )
    };
    remedy(env, action);
}

const LIMIT: usize = 20;

/// Borrow single records. Only a repeated ID needs a copy for the core's
/// comparison of observations at this cut.
fn group<'a, T: Clone + 'a>(
    records: impl Iterator<Item = &'a T>,
    key: impl Fn(&T) -> &str,
) -> BTreeMap<&'a str, Cow<'a, [T]>> {
    let mut groups = BTreeMap::<_, Cow<'_, [T]>>::new();
    for record in records {
        groups
            .entry(key(record))
            .and_modify(|rows| rows.to_mut().push(record.clone()))
            .or_insert_with(|| Cow::Borrowed(std::slice::from_ref(record)));
    }
    groups
}

fn links(file: &File, loads: &Loads, cut: TxTime, diagnose: bool) -> Value {
    let [first, last] = &file.surveys;
    let tickets = group(loads.tickets.iter().filter(|t| t.known_from <= cut), |t| {
        &t.id
    });
    let parcels = group(loads.parcels.iter().filter(|p| p.created_at <= cut), |p| {
        &p.id
    });
    let movements = group(
        loads.movements.iter().filter(|m| m.known_from <= cut),
        |m| &m.id,
    );
    let mut result = json!({
        "expected_loads": loads.expected_loads, "visible_movements": movements.len(),
        "visible_tickets": tickets.len(), "visible_parcels": parcels.len(),
        "count_matches": movements.len() == loads.expected_loads,
    });
    if !diagnose {
        return result;
    }
    let (Ok(site), Some(through)) = (
        SiteId::new(&file.site),
        Date::from_days_since_epoch(last.flown_on.days_since_epoch() - 1),
    ) else {
        return result;
    };
    let cells: BTreeMap<_, _> = file
        .zones
        .iter()
        .filter_map(|z| Some((&z.id, z.cell_id.as_ref()?)))
        .collect();
    let mut used_tickets = BTreeSet::new();
    let mut used_parcels = BTreeSet::new();
    let mut issues = Vec::new();
    let mut found = 0usize;
    let mut add = |kind: &str, id: &str, why: &str| {
        found += 1;
        if issues.len() < LIMIT {
            issues.push(json!({"kind":kind, "id":id, "why":why}));
        }
    };
    for (id, group) in &movements {
        let m = &group[0];
        if group.iter().any(|other| other != m) {
            // A disputed reference is still a reference. No ordering of the conflicting
            // rows should label one of their tickets or parcels as unlinked.
            for row in group.iter() {
                used_parcels.insert(row.parcel_id.as_str());
                if let MovementBasis::Scaled { ticket_id, .. } = &row.basis {
                    used_tickets.insert(ticket_id.as_str());
                }
            }
            add(
                "movement",
                id,
                "conflicting records with the same movement ID",
            );
            continue;
        }
        let fresh_parcel = used_parcels.insert(m.parcel_id.as_str());
        let MovementBasis::Scaled { ticket_id, .. } = &m.basis else {
            add("movement", id, "a whole load requires a scale ticket");
            continue;
        };
        let fresh_ticket = used_tickets.insert(ticket_id.as_str());
        if !fresh_ticket || !fresh_parcel {
            add(
                "movement",
                id,
                "ticket or parcel already assigned to another movement",
            );
            continue;
        }
        if m.internal_transfer || m.at < first.flown_on || m.at >= last.flown_on {
            add(
                "movement",
                id,
                "expected a direct placement inside the survey period",
            );
            continue;
        }
        // No repeated scan of the full register. Each ticket/parcel group enters at most
        // one check. Reuse the actual scale, parcel, chronology and mass checks.
        let at_scale = tickets
            .get(ticket_id.as_str())
            .map_or(&[][..], AsRef::as_ref);
        let observed = parcels
            .get(m.parcel_id.as_str())
            .map_or(&[][..], AsRef::as_ref);
        match reconcile_cell_entries_at(&site, through, cut, at_scale, group, observed) {
            Ok(Some(rows)) => {
                let Some(entry) = rows.entries.first() else {
                    add("movement", id, "no placement at this cut");
                    continue;
                };
                let placement = &entry.placement;
                if cells.get(&placement.zone_id).copied() != Some(&placement.cell_id) {
                    add(
                        "movement",
                        id,
                        "receiving cell and surveyed zone do not match",
                    );
                }
            }
            Ok(None) => add("movement", id, "no placement at this cut"),
            Err(e) => add("movement", id, &e.to_string()),
        }
    }
    for id in tickets.keys().filter(|id| !used_tickets.contains(**id)) {
        add("ticket", id, "no visible placement references this ticket");
    }
    for id in parcels.keys().filter(|id| !used_parcels.contains(**id)) {
        add("parcel", id, "no visible placement references this parcel");
    }
    result["issues"] = json!(issues);
    result["issue_count"] = json!(found);
    result["truncated"] = json!(found > LIMIT);
    result
}
