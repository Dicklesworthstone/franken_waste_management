//! Program IDs that join an LMOP listing to a federal reporter, and what each join can support.
//! A shared ID is a site-level crosswalk. It never joins units, and it says nothing about owners.
use crate::grammar::Call;
use crate::run::{ReadContext, envelope, usage};
use crate::site_cmd::{meters, scaled, tons};
use fwaste_core::{RefCode, Refusal};
use fwaste_wire::envelope::{Determinism, Envelope, ExitCode, NextAction};
use fwaste_wire::exact::Decimal;
use fwaste_wire::site::{Cards, Index, Listing, Place, Reporter};
use serde_json::{Value, json};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

mod review;
pub(crate) use review::{follow, saving};

/// Two records of one site this far apart cannot both be right (FWASTE-REF-903).
const DEFECT_M: u32 = 10_000;
/// Points this close can support a co-location, never prove one.
const NEAR_M: u32 = 1_000;
const GENERIC: [&str; 24] = [
    "landfill",
    "landfills",
    "sanitary",
    "county",
    "city",
    "town",
    "waste",
    "disposal",
    "facility",
    "regional",
    "municipal",
    "solid",
    "management",
    "recycling",
    "center",
    "site",
    "area",
    "company",
    "corporation",
    "authority",
    "district",
    "department",
    "north",
    "south",
];

struct Link<'a> {
    listing: &'a str,
    from: &'a Listing,
    reporter: &'a str,
    to: &'a Reporter,
    meters: Option<u32>,
    /// Other listings that carry the same reporter ID.
    rivals: Vec<String>,
}

fn edge(listing: &str, reporter: &str) -> String {
    format!("lmop:{listing}/hh:{reporter}")
}

fn links(index: &Index) -> Vec<Link<'_>> {
    let mut claimed = BTreeMap::<&str, Vec<&str>>::new();
    for (id, l) in &index.lmop {
        if let Some(h) = l.ghgrp_id.as_deref() {
            claimed.entry(h).or_default().push(id);
        }
    }
    let joined = index.lmop.iter().filter_map(|(id, from)| {
        let reporter = from.ghgrp_id.as_deref()?;
        let to = index.hh.get(reporter)?;
        let points = from.place.location.as_ref().zip(to.place.location.as_ref());
        Some(Link {
            listing: id,
            from,
            reporter,
            to,
            meters: points.map(|(a, b)| meters(a, b)),
            rivals: claimed[reporter]
                .iter()
                .filter(|other| **other != id)
                .map(|other| edge(other, reporter))
                .collect(),
        })
    });
    joined.collect()
}

impl Link<'_> {
    fn id(&self) -> String {
        edge(self.listing, self.reporter)
    }

    fn defect(&self) -> bool {
        self.meters.is_some_and(|m| m > DEFECT_M)
    }

    fn reasons(&self) -> Vec<&'static str> {
        let found = [
            (self.defect(), "more_than_10_km_apart"),
            (
                self.from.place.state != self.to.place.state,
                "state_differs",
            ),
            (
                !self.rivals.is_empty(),
                "several_listings_share_the_reporter",
            ),
            (self.meters.is_none(), "no_point_to_compare"),
        ];
        found
            .iter()
            .filter(|(hit, _)| *hit)
            .map(|(_, why)| *why)
            .collect()
    }

    fn within(&self, state: Option<&str>) -> bool {
        state.is_none_or(|s| self.from.place.state == s || self.to.place.state == s)
    }

    /// What the shared ID, the points and the names can carry for each typed relation (plan §36.3).
    fn relations(&self) -> Value {
        let site = match (self.defect(), self.rivals.is_empty()) {
            (true, _) => (
                None,
                "The two points are more than 10 km apart. Settle the location first.",
            ),
            (_, false) => (
                None,
                "Several listings carry this reporter ID. Settle which of them are one site.",
            ),
            _ if self.from.place.state != self.to.place.state => (
                None,
                "The records report different states. Check both locations before joining sites.",
            ),
            _ if self.meters.is_none() => (
                None,
                "One record lacks a point. Verify the site against both source records.",
            ),
            _ => (
                Some(true),
                "Both records carry the same federal reporter ID.",
            ),
        };
        let near = match self.meters {
            Some(m) if m <= NEAR_M => (Some(true), "The two points are within 1 km."),
            Some(_) => (Some(false), "The two points are more than 1 km apart."),
            None => (None, "One record has no point."),
        };
        let row = |name: &str, (supported, why): (Option<bool>, &str), code: Option<&str>| json!({"relation":name,"supported":supported,"why":why,"refusal":code});
        json!([
            row(
                "same_physical_complex",
                site,
                self.defect().then_some("FWASTE-REF-903")
            ),
            row("co_located", near, None),
            row(
                "covers_unit",
                (
                    Some(false),
                    "A site ID cannot join permitted units. Read the permit for each unit."
                ),
                Some("FWASTE-REF-255"),
            ),
            row(
                "same_legal_entity",
                (
                    Some(false),
                    "A site ID says nothing about who owns or runs it. Use fwaste owner show."
                ),
                Some("FWASTE-REF-900"),
            ),
            row(
                "candidate_match",
                (Some(true), "Any shared ID is enough for a candidate."),
                None
            ),
        ])
    }

    fn compare(&self) -> Value {
        let county = |p: &Place| {
            p.county
                .trim()
                .to_lowercase()
                .trim_end_matches(" county")
                .to_owned()
        };
        let shared: Vec<String> = words(&self.from.place.name)
            .intersection(&words(&self.to.place.name))
            .cloned()
            .collect();
        json!({"meters":self.meters,"same_state":self.from.place.state == self.to.place.state,
            "same_county":county(&self.from.place) == county(&self.to.place),"shared_name_words":shared})
    }
}

/// Words that can tell one site from another. Kind and place words such as "landfill" cannot.
fn words(name: &str) -> BTreeSet<String> {
    name.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 3 && !GENERIC.contains(w))
        .map(str::to_owned)
        .collect()
}

/// Bound only the mass in the annual filings. A cross-state edge is visible
/// from either end, but the reporter's state owns the amount. Every disputed
/// group can contribute nothing or its reporter's amount once, never once per
/// rival. Even the upper bound confers no permission to merge records.
fn annual_disposal(
    index: &Index,
    reporters: &[(&String, &Reporter)],
    listings: &BTreeMap<&str, Vec<&Link<'_>>>,
    choice: Option<&review::Review>,
) -> Option<Value> {
    let scale = reporters
        .iter()
        .filter_map(|(_, r)| r.annual_t.map(|d| d.scale()))
        .max()
        .unwrap_or_default();
    let mut missing = Vec::new();
    let mut pending = Vec::new();
    let mut chosen_mass = None;
    let (mut low, mut high, mut total) = (0i128, 0i128, 0i128);
    for &(key, r) in reporters {
        let candidates = listings.get(key.as_str());
        let disputed = candidates.is_some_and(|set| set.iter().any(|l| !l.reasons().is_empty()));
        if let Some(set) = candidates.filter(|_| disputed) {
            let mut edges: Vec<_> = set.iter().map(|l| l.id()).collect();
            edges.sort();
            pending.push(json!({"reporter":format!("hh:{key}"),
                "annual_2023":r.annual_t.map(tons),"edges":edges}));
        }
        let Some(annual) = r.annual_t else {
            missing.push(format!("hh:{key}"));
            continue;
        };
        let amount = scaled(annual, scale)?;
        total = total.checked_add(amount)?;
        if choice.is_some_and(|c| c.reporter == *key) {
            // Keep the filing's quantum. Only the addition to the cohort
            // needs the common scale of all other reporting sites.
            chosen_mass = Some((annual, amount));
        }
        if candidates.is_some() {
            high = high.checked_add(amount)?;
            if !disputed {
                low = low.checked_add(amount)?;
            }
        }
    }

    let count = reporters.len() - missing.len();
    let amount = |n| {
        // scale comes from a validated Decimal. Zero has meaning only if
        // at least one annual amount was actually reported.
        (count > 0).then(|| tons(Decimal::new(n, scale).expect("scale from annual filing")))
    };
    let linked = (count > 0).then(|| json!({"lo":amount(low),"hi":amount(high)}));
    let mut summary = json!({
        "basis":{"mass":"as_disposed","year":"RY2023","geography":"reporter_state",
            "assignment":"at_most_one_listing_per_reporter"},
        "evidence":{"class":"derived","hh_release":index.hh_sha256,"lmop_release":index.lmop_sha256},
        "knowledge":{"availability":if count > 0 && missing.is_empty() {"reported_inputs"} else {"incomplete"},
            "freshness":"historical","consistency":if pending.is_empty() {"no_link_conflict"} else {"needs_review"},
            "visibility":"internal_t1_lane","estimation":"conditional"},
        "with_annual":count,"missing_annual":missing,"reported":amount(total),
        "without_listing":amount(total - high),"awaiting_review":amount(high - low),
        "linked":linked,"pending":pending
    });
    if let Some(choice) = choice {
        // Restrict an existing interval. An absent filing is outside
        // both totals. Never turn it into a reported zero.
        let (lo, hi) = match chosen_mass {
            Some((_, n)) if choice.assigns() => (low.checked_add(n)?, high),
            Some((_, n)) => (low, high.checked_sub(n)?),
            None => (low, high),
        };
        let conditional = (count > 0).then(|| json!({"lo":amount(lo),"hi":amount(hi)}));
        summary["if_applied"] = json!({
            "reporter":format!("hh:{}", choice.reporter),
            "annual_2023":chosen_mass.map(|(filed, _)| tons(filed)),
            "linked":conditional,"remaining_reporters":pending.len().checked_sub(1)?
        });
    }
    Some(summary)
}

enum StatsError {
    NoRecords,
    Overflow,
}

fn stats(
    index: &Index,
    cards: Option<&Cards>,
    as_of: &str,
    state: Option<&str>,
    all: &[Link<'_>],
    choice: Option<&review::Review>,
) -> Result<Value, StatsError> {
    let here = |p: &Place| state.is_none_or(|s| p.state == s);
    let listings: Vec<_> = index.lmop.values().filter(|l| here(&l.place)).collect();
    let reporters: Vec<_> = index.hh.iter().filter(|(_, r)| here(&r.place)).collect();
    if listings.is_empty() && reporters.is_empty() {
        return Err(StatsError::NoRecords);
    }
    let mut joined = BTreeMap::<&str, Vec<&Link<'_>>>::new();
    for link in all {
        joined.entry(link.reporter).or_default().push(link);
    }
    let annual = annual_disposal(index, &reporters, &joined, choice).ok_or(StatsError::Overflow)?;
    let mut found: Vec<&Link<'_>> = all.iter().filter(|l| l.within(state)).collect();
    let count = |test: &dyn Fn(&Link<'_>) -> bool| found.iter().filter(|l| test(l)).count();
    let far = |lo: u32, hi: u32| count(&|l| l.meters.is_some_and(|m| m > lo && m <= hi));
    let mut out = json!({"state":state,"annual_disposal":annual,
        "listings":{"total":listings.len(),
            "without_a_reporter_id":listings.iter().filter(|l| l.ghgrp_id.is_none()).count(),
            "id_absent_from_this_release":listings.iter()
                .filter(|l| l.ghgrp_id.as_ref().is_some_and(|h| !index.hh.contains_key(h))).count()},
        "reporters":{"total":reporters.len(),
            "without_a_listing":reporters.iter().filter(|(k, _)| !joined.contains_key(k.as_str())).count()},
        "links":{"total":found.len(),"one_to_one":count(&|l| l.rivals.is_empty()),
            "shared_reporter":count(&|l| !l.rivals.is_empty()),"grade":"A","basis":"same_ghgrp_id"},
        "distance":{"within_1_km":count(&|l| l.meters.is_some_and(|m| m <= NEAR_M)),
            "over_1_to_10_km":far(NEAR_M, DEFECT_M),"over_10_km":far(DEFECT_M, u32::MAX),
            "no_point":count(&|l| l.meters.is_none())}});
    found.retain(|l| !l.reasons().is_empty());
    found.sort_by_key(|l| (Reverse(l.meters), l.id()));
    let rows = found.iter().map(|l| {
        json!({"edge":l.id(),"name":l.to.place.name,"state":l.to.place.state,"meters":l.meters,"reasons":l.reasons()})
    });
    out["needs_review"] = rows.collect();
    if let Some(cards) = cards {
        let mut grades = BTreeMap::<&str, BTreeMap<&str, u32>>::new();
        for (key, versions) in &cards.sites {
            let Some(card) = versions.iter().rfind(|c| c.known_from.as_str() <= as_of) else {
                continue;
            };
            let at = &index.hh[key].place;
            if here(at) {
                let grade = card.grade.as_deref().unwrap_or("none");
                *grades
                    .entry(&at.state)
                    .or_default()
                    .entry(grade)
                    .or_default() += 1;
            }
        }
        out["state_record_grades"] = json!(grades);
    }
    Ok(out)
}

pub(crate) fn read(
    call: &Call,
    context: ReadContext<'_>,
    index: &Index,
    cards: Option<&Cards>,
    rerun: &[String],
    mut report: Value,
) -> Envelope {
    let verb = call.verb.id;
    let as_of = context.as_of;
    let mut env = envelope(verb, as_of, ExitCode::Ok, None);
    let all = links(index);
    if verb == "twin.link.stats" {
        let state = call.flag("--state").map(str::to_ascii_uppercase);
        let choice = match review::open(call, as_of, index, &all, state.as_deref(), &mut report) {
            Ok(choice) => choice,
            Err(env) => return *env,
        };
        report["link_stats"] = match stats(
            index,
            cards,
            as_of,
            state.as_deref(),
            &all,
            choice.as_ref(),
        ) {
            Ok(found) => found,
            Err(StatsError::NoRecords) => {
                let why =
                    "No records for this state. Use a two-letter US jurisdiction or omit --state.";
                return usage(verb, as_of, why.to_owned(), Vec::new());
            }
            Err(StatsError::Overflow) => {
                let why = "The annual mass exceeds the exact range. Check the amounts and decimal places in the federal index.";
                let mut blocked = Refusal::new(RefCode::Ref530, why).envelope(verb, as_of);
                blocked.next_actions.push(NextAction::human(why));
                return blocked;
            }
        };
    } else {
        let asked = &call.args[0];
        let Some(link) = all.iter().find(|l| l.id() == *asked) else {
            let why =
                "No link has that ID. Use lmop:N/hh:NNNNNNN as printed by fwaste twin link stats.";
            let mut env = Refusal::new(RefCode::Ref253, why)
                .with_arg("<src>", "epa.ghgrp_hh_tt")
                .envelope(verb, as_of);
            env.next_actions.push(NextAction::human(why));
            return env;
        };
        if link.defect() {
            let why = "The two records put this site more than 10 km apart.";
            env = Refusal::new(RefCode::Ref903, why)
                .with_arg("<edge>", asked)
                .envelope(verb, as_of);
            // The registered action is this command. Point at the listing's own record instead.
            let next = &mut env.refusals[0].next;
            next.argv = ["fwaste", "site", "show"].map(str::to_owned).to_vec();
            next.argv.push(format!("lmop:{}", link.listing));
            next.argv.extend_from_slice(rerun);
            next.why = "read both records and their sources".to_owned();
            env.next_actions = vec![next.clone()];
            env.next_actions.push(NextAction::human(
                "Check each point against the street address and the permit map, then correct the wrong source.",
            ));
        }
        report["link"] = json!({"edge":asked,"grade":"A","basis":"same_ghgrp_id",
            "listing":{"id":format!("lmop:{}", link.listing),"record":link.from},
            "reporter":{"id":format!("hh:{}", link.reporter),"place":link.to.place,"open_2023":link.to.open_2023,
                "reported_parent":link.to.reported_parent,"source":link.to.dimension},
            "compared":link.compare(),"needs_review":link.reasons(),"also_claimed_by":link.rivals});
        if call.has("--relation") {
            report["link"]["relations"] = link.relations();
        }
        if !link.defect()
            && saving(call)
            && let Err(blocked) = review::save(call, context, link, index, &mut report)
        {
            return *blocked;
        }
    }
    // Distances use the platform's sine and square root.
    env.determinism = Determinism::FloatProfile {
        isa: std::env::consts::ARCH.to_owned(),
        toolchain: format!("rust-std-{}-f64-haversine", std::env::consts::OS),
    };
    env.result = Some(report);
    env
}
