//! Pinned, read-only federal source records. A program ID links records, never owners or units.
use crate::examples::{SITES, STATE_CARDS};
use crate::grammar::Call;
use crate::run::{ReadContext, envelope, push_option, usage};
use crate::source_cmd::hex;
use crate::twin_cmd::{self, Study};
use fwaste_core::{RefCode, Refusal};
use fwaste_wire::canonical::{from_canonical_json, to_canonical_bytes};
use fwaste_wire::envelope::{Determinism, Envelope, ExitCode, NextAction, check_as_of};
use fwaste_wire::exact::{Decimal, Exact};
use fwaste_wire::site::{Index, Place, Point, Reporter};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn hh_id(id: &str) -> bool {
    id.len() == 7 && digits(id)
}

fn valid_place(p: &Place) -> bool {
    !p.name.trim().is_empty()
        && p.state.len() == 2
        && p.state.bytes().all(|b| b.is_ascii_uppercase())
        && p.location.as_ref().is_none_or(|pt| {
            (1..=90_000_000).contains(&pt.lat_e6)
                && (1..=180_000_000).contains(&pt.lon_e6.unsigned_abs())
        })
}

// Keep the reported decimal scale and multiply before dividing. The two optional
// scenario endpoints use an extra four places so a basis point is exact.
pub(crate) fn scaled(value: Decimal, scale: u8) -> Option<i128> {
    let places = scale.checked_sub(value.scale())?;
    value
        .mantissa()
        .checked_mul(10i128.checked_pow(places.into())?)
}

fn valid_report(r: &Reporter) -> bool {
    let cap = r.capacity_t;
    if cap.mantissa() < 0 || r.annual_t.is_some_and(|a| a.mantissa() < 0) {
        return false;
    }
    match (r.cumulative_t, r.annual_t) {
        (Some(w), Some(a)) => {
            let scale = cap.scale().max(w.scale()).max(a.scale());
            let (Some(c), Some(w), Some(a)) =
                (scaled(cap, scale), scaled(w, scale), scaled(a, scale))
            else {
                return false;
            };
            a <= w
                && r.missing_years.is_empty()
                && r.balance
                    == if c < w {
                        "negative_remainder"
                    } else {
                        "nonnegative_remainder"
                    }
        }
        (Some(_), None) => false,
        (None, annual) => match r.balance.as_str() {
            "missing_annual" | "missing_2023_annual" => annual.is_none(),
            "gap" => !r.missing_years.is_empty(),
            "conflicting_totals" => true,
            _ => false,
        },
    }
}

fn load(path: &str, pin: &str) -> Result<Index, RefCode> {
    let bad = RefCode::Ref530;
    let bytes = SITES.required(path, pin)?;
    let index: Index = from_canonical_json(&bytes).map_err(|_| bad)?;
    if index.tier != "T1" || index.permitted_use != "internal_t1_lane" {
        return Err(RefCode::Ref250);
    }
    // A new public capture needs its own reviewed release. Never let a caller
    // present a subset, a re-dated release or a synthetic example as BD-000.
    if index.format != "fwaste-sites-v1"
        || !matches!(index.scope.as_str(), "bd-000" | "synthetic")
        || (index.scope == "bd-000" && pin != "sha256:76e0bb809901a6643c5e09c970ec6e1e7d66aaf4a0ff4fcf034438acd052a9f7")
        || index.hh.is_empty() || index.lmop.is_empty()
        || check_as_of(&index.hh_at).is_err() || check_as_of(&index.lmop_at).is_err()
        || [&index.hh_sha256, &index.lmop_sha256, &index.workbook_sha256].iter().any(|h| !hex(h,64))
        // Missing nullable fields must not silently become unknowns.
        || to_canonical_bytes(&index).map_err(|_| bad)? != bytes
    {
        return Err(bad);
    }
    for (id, r) in &index.hh {
        if !hh_id(id)
            || !valid_place(&r.place)
            || !valid_report(r)
            || [&r.capacity_source, &r.dimension].iter().any(|cite| {
                check_as_of(&cite.captured_at).is_err()
                    || cite.captured_at > index.hh_at
                    || cite.row == 0
                    || !hex(&cite.sha256, 64)
                    || cite.url.trim().is_empty()
            })
        {
            return Err(bad);
        }
    }
    let mut rows = BTreeSet::new();
    for (id, l) in &index.lmop {
        if !digits(id)
            || !valid_place(&l.place)
            || l.workbook_row < 2
            || !rows.insert(l.workbook_row)
            || !matches!(l.status.as_str(), "Open" | "Closed" | "Unknown")
            || l.ghgrp_id.as_deref().is_some_and(|h| !hh_id(h))
        {
            return Err(bad);
        }
    }
    Ok(index)
}

fn near(text: &str) -> Option<(Point, u32)> {
    fn degrees(s: &str, limit: i32) -> Option<i32> {
        let number = s.strip_prefix('-').unwrap_or(s);
        let (whole, frac) = number.split_once('.').unwrap_or((number, "0"));
        if !digits(whole) || !digits(frac) || whole.len() > 3 || frac.len() > 6 {
            return None;
        }
        let n = whole.parse::<i32>().ok()? * 1_000_000
            + frac.parse::<i32>().ok()? * 10i32.pow(6 - frac.len() as u32);
        (n <= limit * 1_000_000).then_some(if s.starts_with('-') { -n } else { n })
    }
    let mut parts = text.split(',');
    let lat_e6 = degrees(parts.next()?, 90)?;
    let lon_e6 = degrees(parts.next()?, 180)?;
    let rad = parts.next()?;
    if parts.next().is_some() || !digits(rad) || rad.starts_with('0') || rad.len() > 8 {
        return None;
    }
    Some((Point { lat_e6, lon_e6 }, rad.parse().ok()?))
}

// Match the public release reader's inclusive radius and nearest-even metre.
pub(crate) fn meters(a: &Point, b: &Point) -> u32 {
    let rad = |n| (f64::from(n) / 1e6).to_radians();
    let (x, y) = (rad(a.lat_e6), rad(b.lat_e6));
    let h = ((y - x) / 2.0).sin().powi(2)
        + x.cos() * y.cos() * (rad(b.lon_e6 - a.lon_e6) / 2.0).sin().powi(2);
    (2.0 * 6_371_008.8 * h.min(1.0).sqrt().asin()).round_ties_even() as u32
}

struct Record<'a> {
    id: String,
    place: &'a Place,
    alias: Option<&'a str>,
    reporter: Option<&'a str>,
}

fn search(index: &Index, call: &Call) -> Result<(Value, Vec<String>), &'static str> {
    let state = call.flag("--state").map(str::to_ascii_uppercase);
    let id = call.flag("--id").map(qualified);
    let query = call.flag("--name").map(|n| n.trim().to_lowercase());
    let area = match call.flag("--near") {
        None => None,
        Some(raw) => Some(near(raw).ok_or(
            "Use --near LAT,LON,METERS with up to six decimal places and a positive whole radius.",
        )?),
    };
    if [id.is_some(), query.is_some(), area.is_some()]
        .into_iter()
        .filter(|b| *b)
        .count()
        != 1
        || query.as_deref() == Some("")
    {
        return Err("Select exactly one nonempty --id, --name or --near.");
    }
    let mut links = BTreeMap::<&str, Vec<String>>::new();
    for (k, l) in &index.lmop {
        if let Some(h) = l.ghgrp_id.as_deref() {
            links.entry(h).or_default().push(format!("lmop:{k}"));
        }
    }
    let reporters = index.hh.iter().map(|(k, r)| Record {
        id: format!("hh:{k}"),
        place: &r.place,
        alias: None,
        reporter: Some(k),
    });
    let listings = index.lmop.iter().map(|(k, l)| Record {
        id: format!("lmop:{k}"),
        place: &l.place,
        alias: l.alias.as_deref(),
        reporter: l.ghgrp_id.as_deref(),
    });
    let mut hits = Vec::new();
    let mut missing = 0;
    let mut in_scope = 0;
    for row in reporters.chain(listings) {
        if state.as_ref().is_some_and(|s| s != &row.place.state) {
            continue;
        }
        in_scope += 1;
        if id.as_ref().is_some_and(|s| s != &row.id)
            || query.as_ref().is_some_and(|q| {
                !row.place.name.to_lowercase().contains(q)
                    && !row.alias.is_some_and(|a| a.to_lowercase().contains(q))
            })
        {
            continue;
        }
        let mut distance = None;
        if let Some((ref origin, radius)) = area {
            let Some(pt) = &row.place.location else {
                missing += 1;
                continue;
            };
            let m = meters(origin, pt);
            if m > radius {
                continue;
            }
            distance = Some(m);
        }
        let candidates = row
            .reporter
            .and_then(|k| links.get(k))
            .map_or(&[][..], Vec::as_slice);
        let reporter = row
            .reporter
            .filter(|k| index.hh.contains_key(*k))
            .map(|k| format!("hh:{k}"));
        let hit = json!({"id":row.id,"place":row.place,"alias":row.alias,"meters":distance,
            "reporter":reporter,"lmop_candidates":candidates,"ambiguous":candidates.len()>1});
        hits.push((distance, row.id, reporter, hit));
    }
    if in_scope == 0 {
        return Err("No records for this state. Use a two-letter US jurisdiction or omit --state.");
    }
    hits.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    // Page the actions, never the evidence. A filing can account for several
    // aliases. Keep the first matching listing so its exact ID opens the card.
    let mut seen = BTreeSet::new();
    let follow = hits
        .iter()
        .filter(|(_, id, reporter, _)| seen.insert(reporter.as_ref().unwrap_or(id)))
        .take(3)
        .map(|(_, id, _, _)| id.clone())
        .collect();
    Ok((
        json!({"hits":hits.into_iter().map(|(_,_,_,hit)|hit).collect::<Vec<_>>(),
        "records_in_scope":in_scope,"skipped_missing_points":missing,"state":state}),
        follow,
    ))
}

pub(crate) fn valid_digest(s: &str) -> bool {
    hex(s, 64)
}

pub(crate) fn qualified(s: &str) -> String {
    if hh_id(s) {
        format!("hh:{s}")
    } else {
        s.to_owned()
    }
}

pub(crate) fn tons(d: Decimal) -> Exact {
    let quantum = Decimal::new(1, d.scale()).expect("scale from validated decimal");
    Exact::new(d, quantum, "t", "as_disposed").expect("one decimal quantum")
}

// Only the explicit sensitivity scenario varies design capacity. W stays fixed.
// Preserve a negative signed balance as a diagnostic, never clip it to zero.
fn scenario(r: &Reporter, bps: u16) -> Option<Value> {
    let w = r.cumulative_t?;
    let scale = w.scale().max(r.capacity_t.scale());
    let c = scaled(r.capacity_t, scale)?;
    let used = scaled(w, scale)?.checked_mul(10_000)?;
    let endpoint = |factor: i128| {
        Decimal::new(c.checked_mul(factor)?.checked_sub(used)?, scale + 4)
            .ok()
            .map(tons)
    };
    let lo = endpoint(10_000 - i128::from(bps))?;
    let hi = endpoint(10_000 + i128::from(bps))?;
    Some(
        json!({"method":"C*(1±bps/10000)-W","interpretation":"scenario_support",
        "capacity_band_bps":bps,"lo":lo,"hi":hi,
        "entirely_negative":hi.amount().mantissa()<0,"includes_negative":lo.amount().mantissa()<0}),
    )
}

/// What a reporter filed, with the basis, evidence and knowledge state its amounts need to stand on their own.
pub(crate) fn filing(index: &Index, key: &str, r: &Reporter) -> Value {
    json!({"basis":{"mass":"as_disposed","year":"RY2023"},
        "evidence":{"class":"derived","reporter":format!("hh:{key}"),"release":index.hh_sha256},
        "knowledge":{"availability":if r.cumulative_t.is_some() {"reported_inputs"} else {"incomplete"},
            "freshness":"historical","consistency":r.balance,"visibility":"internal_t1_lane","estimation":"conditional"},
        "capacity_source":r.capacity_source,"design_capacity":tons(r.capacity_t),
        "cumulative":r.cumulative_t.map(tons),"annual_2023":r.annual_t.map(tons),
        "missing_years":r.missing_years,"repeated_rows":r.repeated_rows})
}

fn show(index: &Index, id: &str, call: &Call, band: Option<u16>) -> Option<Value> {
    let (source, key) = id.split_once(':')?;
    let hh = match source {
        "hh" => Some((key, index.hh.get(key)?)),
        "lmop" => index
            .lmop
            .get(key)?
            .ghgrp_id
            .as_deref()
            .and_then(|k| index.hh.get(k).map(|r| (k, r))),
        _ => return None,
    };
    let mut listings = Vec::new();
    for (lid, l) in &index.lmop {
        if (source == "lmop" && lid == key)
            || hh.is_some_and(|(k, _)| l.ghgrp_id.as_deref() == Some(k))
        {
            listings.push(json!({"id":format!("lmop:{lid}"),"record":l}));
        }
    }
    let relation = match (hh, listings.len()) {
        (None, _) => "lmop_only",
        (_, 0) => "unmatched",
        (_, 1) => "unique",
        _ => "ambiguous",
    };
    let mut card = json!({"id":id,"program_match":relation,"lmop":listings,
        "reporter":hh.map(|(k,r)|json!({"id":format!("hh:{k}"),"place":r.place,"open_2023":r.open_2023,
            "frs_id":r.frs_id,"reported_parent":r.reported_parent,"dimension":r.dimension,"balance":r.balance}))});
    if call.has("--members")
        || call.has("--set")
        || call.has("--point")
        || call.has("--max-age-days")
        || call.has("--threshold-st")
        || band.is_some()
    {
        let Some((k, r)) = hh else {
            card["remaining"] = json!({"status":"no_hh_reporter","members":[]});
            return Some(card);
        };
        let mut member = filing(index, k, r);
        member["method"] = json!("hh_hist_union_annual");
        let status = match (band, r.cumulative_t) {
            (_, None) => "incomplete_history",
            (None, _) => "no_capacity_band",
            (Some(bps), _) => match scenario(r, bps) {
                Some(interval) => {
                    member["signed_balance"] = interval;
                    "single_method_scenario"
                }
                None => "outside_exact_range",
            },
        };
        card["remaining"] = json!({"status":status,"members":[member],"independent_validation":false,
            "physical_capacity":null});
    }
    Some(card)
}

/// A refusal of a pinned input, with what to do about it.
fn refused(verb: &str, as_of: &str, code: RefCode, why: &str) -> Envelope {
    let mut env = Refusal::new(code, why)
        .with_arg("<src>", "epa.ghgrp_hh_tt")
        .with_arg("<u>", "internal_t1_lane")
        .envelope(verb, as_of);
    env.next_actions.push(NextAction::human(why));
    env
}

fn missing_release(verb: &str, as_of: &str, why: &str) -> Envelope {
    // A local import never grants access or establishes a replacement digest.
    // An EPA catalog lookup cannot supply a missing pair of state cards.
    let mut env = Refusal::new(RefCode::Ref253, why).envelope(verb, as_of);
    let next = NextAction::human(why);
    for r in &mut env.refusals {
        r.next = next.clone();
    }
    env.next_actions = vec![next];
    env
}

/// The federal index a call names, checked against the operator's pin, with the file and the pin.
pub(crate) fn opened<'a>(
    call: &'a Call,
    as_of: &str,
) -> Result<(Index, &'a str, &'a str), Box<Envelope>> {
    let verb = call.verb.id;
    let (Some(path), Some(pin)) = (call.flag("--index"), call.flag("--pin")) else {
        let why = "Supply --index FILE and the operator's --pin sha256:…";
        return Err(Box::new(usage(verb, as_of, why.into(), Vec::new())));
    };
    let found = load(path, pin).map(|index| (index, path, pin));
    found.map_err(|code| {
        Box::new(match code {
            RefCode::Ref253=>missing_release(verb,as_of,"Import the approved federal site index at --index and retry with the original --pin."),
            RefCode::Ref250 => refused(
                verb,
                as_of,
                code,
                "Use the approved internal T1 publication for both sources.",
            ),
            _ => refused(
                verb,
                as_of,
                RefCode::Ref530,
                "Rebuild the federal site index from the anchored archives and check the operator pin.",
            ),
        })
    })
}

/// Without a comparable pair, neither a site nor its remaining set can give
/// a point. Keep the selected listing and the caller's limits on inspection.
pub(crate) fn no_point(
    verb: &str,
    as_of: &str,
    id: &str,
    rerun: &[String],
    max_age: Option<i64>,
) -> Envelope {
    let mut env = Refusal::new(
        RefCode::Ref230,
        "Remaining capacity is not identified as a point.",
    )
    .with_arg("<id>", id)
    .envelope(verb, as_of);
    let next = &mut env.refusals[0].next;
    next.argv.extend_from_slice(rerun);
    if let Some(age) = max_age {
        next.argv.extend(["--max-age-days".into(), age.to_string()]);
    }
    env.next_actions[0] = next.clone();
    env
}

pub(crate) fn read(call: &Call, context: ReadContext<'_>) -> Envelope {
    let as_of = context.as_of;
    let verb = call.verb.id;
    let bad = |why: &str| usage(verb, as_of, why.to_owned(), Vec::new());
    let refuse = |code, why: &str| refused(verb, as_of, code, why);
    let band = match call.flag("--capacity-band-bps") {
        Some(s) => match s.parse::<u16>() {
            Ok(n @ 1..=10_000) if digits(s) => Some(n),
            _ => {
                return bad(
                    "Use a positive design-capacity sensitivity of 1 to 10000 basis points.",
                );
            }
        },
        None => None,
    };
    if call
        .flag("--country")
        .is_some_and(|c| !c.eq_ignore_ascii_case("us"))
    {
        return bad("This federal release covers the US only. Use --country US or omit the flag.");
    }
    let (index, path, pin) = match opened(call, as_of) {
        Ok(i) => i,
        Err(env) => return *env,
    };
    let cards = match (call.flag("--cards"), call.flag("--cards-pin")) {
        (None, None) => None,
        (Some(file), Some(digest)) => {
            let loaded = STATE_CARDS
                .required(file, digest)
                .and_then(|bytes| twin_cmd::load(&bytes, &index));
            match loaded {
                Ok(c) => Some((c, file, digest)),
                Err(RefCode::Ref253) => {
                    return missing_release(
                        verb,
                        as_of,
                        "Import the approved state release at --cards and retry with the original --cards-pin.",
                    );
                }
                Err(RefCode::Ref250) => {
                    return refuse(
                        RefCode::Ref250,
                        "The state records allow internal use with their notices attached. Rebuild the file with state_cards.py.",
                    );
                }
                Err(_) => {
                    return refuse(
                        RefCode::Ref530,
                        "Rebuild the state file from the same federal release as the index and check both pins.",
                    );
                }
            }
        }
        _ => return bad("Supply --cards FILE and its --cards-pin sha256:… together."),
    };
    let max_age = match call.flag("--max-age-days") {
        None => None,
        Some(s) => match s.parse::<u32>() {
            Ok(n) if digits(s) && cards.is_some() => Some(i64::from(n)),
            _ => return bad("Use --max-age-days with a whole number of days and a state file."),
        },
    };
    let threshold = match call.flag("--threshold-st") {
        None => None,
        Some(s) => match s.parse::<u64>() {
            Ok(n) if cards.is_some() && s.len() <= 12 && !s.starts_with('0') && digits(s) => {
                Some(n)
            }
            _ => {
                return bad(
                    "Use --threshold-st with a state file and a positive whole number of short tons (1 to 12 digits, no leading zero).",
                );
            }
        },
    };
    let cut = (&index.hh_at).max(&index.lmop_at);
    if cut.as_str() > as_of {
        return refuse(
            RefCode::Ref253,
            "Select an --as-of at or after both federal captures.",
        );
    }
    let missing = || {
        refuse(
            RefCode::Ref253,
            "Check the source ID and state. Use hh:NNNNNNN or lmop:N, or search by a shorter name.",
        )
    };
    let mut env = envelope(verb, as_of, ExitCode::Ok, None);
    let mut report = json!({"kind":"report","scope":index.scope,"index_digest":pin,"known_from":cut,
        "hh":{"vintage":"RY2023","warc_sha256":index.hh_sha256,"last_page_at":index.hh_at},
        "lmop":{"release":"2024-09","warc_sha256":index.lmop_sha256,"workbook_sha256":index.workbook_sha256,
            "captured_at":index.lmop_at},
        "permitted_use":index.permitted_use,"export_authorized":false,"current_control_claim":false,
        "capacity_disclosure_claim":false,"decision_grade":false});
    let mut rerun = Vec::new();
    push_option(&mut rerun, "--index", path);
    push_option(&mut rerun, "--pin", pin);
    if let Some((c, file, digest)) = &cards {
        push_option(&mut rerun, "--cards", file);
        push_option(&mut rerun, "--cards-pin", digest);
        report["state_file"] = json!({"digest":digest,"tier":c.tier,"permitted_use":c.permitted_use,
            "states":c.states});
    }
    let sources = rerun.len();
    if let Some(bps) = band {
        rerun.extend(["--capacity-band-bps".to_owned(), bps.to_string()]);
    }
    if let Some(st) = threshold {
        rerun.extend(["--threshold-st".to_owned(), st.to_string()]);
        report["threshold_st"] = json!(st.to_string());
    }
    if verb.starts_with("twin.link.") {
        let state = cards.as_ref().map(|(c, _, _)| c);
        return crate::link_cmd::read(call, context, &index, state, &rerun, report);
    }
    let study = cards.as_ref().map(|(cards, _, _)| Study {
        index: &index,
        cards,
        as_of,
        band: band.unwrap_or(0),
        threshold,
        max_age,
        rerun: &rerun,
    });
    if !matches!(verb, "site.search" | "site.show") {
        return match study {
            Some(s) => s.read(call, report, context),
            None => bad("Supply --cards FILE and its --cards-pin sha256:… from state_cards.py."),
        };
    }
    if verb == "site.search" {
        let (hits, follow) = match search(&index, call) {
            Ok(v) => v,
            Err(msg) => return bad(msg),
        };
        if follow.is_empty() && !call.has("--near") {
            return missing();
        }
        if call.has("--near") {
            env.determinism = Determinism::FloatProfile {
                isa: std::env::consts::ARCH.to_owned(),
                toolchain: format!("rust-std-{}-f64-haversine", std::env::consts::OS),
            };
        }
        // ReadContext binds each command to the caller and cut at dispatch.
        for id in follow {
            if let Some(denied) = context.denied("site.show") {
                env.next_actions.push(denied);
                break;
            }
            let mut next = NextAction::cmd(
                &["fwaste", "site", "show", &id, "--set"],
                "Inspect the dated source records, candidate links and any gaps in the filing.",
            );
            next.argv.extend_from_slice(&rerun);
            env.next_actions.push(next);
        }
        report["search"] = hits;
    } else {
        let id = qualified(&call.args[0]);
        let Some(card) = show(&index, &id, call, band) else {
            return missing();
        };
        let key = card["reporter"]["id"]
            .as_str()
            .and_then(|s| s.strip_prefix("hh:"))
            .map(str::to_owned);
        report["site"] = card;
        let sets = [
            "--members",
            "--set",
            "--point",
            "--max-age-days",
            "--threshold-st",
        ];
        let mut refused = None;
        if let (Some(s), Some(key), true) = (&study, key, sets.iter().any(|f| call.has(f))) {
            match s.show(&key, call, &mut env.next_actions) {
                Ok((v, r)) => {
                    report["site"]["remaining"]["state_evidence"] = v;
                    refused = r;
                }
                Err(_) => {
                    return refuse(
                        RefCode::Ref530,
                        "A state figure is outside the exact range. Rebuild the state file.",
                    );
                }
            }
        }
        if let Some(r) = refused {
            env = r;
        } else if call.has("--point") {
            env = no_point(verb, as_of, &id, &rerun, max_age);
        } else if cards.is_some() {
            // Look up the exact listing the caller selected. The owner
            // reader takes the source pins, but no capacity assumptions.
            let mut next = NextAction::cmd(
                &["fwaste", "owner", "show", &id],
                "See who each source names at this cut. A recorded role alone cannot establish current control.",
            );
            next.argv.extend_from_slice(&rerun[..sources]);
            env.next_actions.push(next);
        }
    }
    env.result = Some(report);
    env
}
