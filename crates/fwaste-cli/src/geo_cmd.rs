//! `fwaste geo snapshot list|show`, `fwaste geo time`, `fwaste market paths` and `fwaste market catchment show` (plan
//! §10.5; BD-039): recorded haul paths over one travel snapshot, read from one pinned file.
//!
//! The paths carry the digest of the snapshot they were worked on. If the file's snapshot is no longer that one, even
//! under the same id and with the same distances, every answer that rests on both is refused (FWASTE-REF-231).

use crate::airspace_cmd::span;
use crate::examples::NETWORK;
use crate::grammar::Call;
use crate::run::{ReadContext, envelope, repeat_action, usage};
use fwaste_core::airspace::Span;
use fwaste_core::geo::{
    Delivery, Haul, Law, Leg, PathKind, Stage, Standing, along, drive, least, standing,
};
use fwaste_core::money::PriceBasis;
use fwaste_core::ratio::{Ratio, Rounding};
use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_core::time::Date;
use fwaste_core::units::parse_literal;
use fwaste_core::{CoreError, CoreResult};
use fwaste_wire::canonical::{canonical_digest, from_strict_json};
use fwaste_wire::envelope::{Envelope, ExitCode, NextAction};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const FORMAT: &str = "fwaste-travel-v1";

type Filed = [String; 2];

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Place {
    Origin,
    Junction,
    Transfer,
    Railhead,
    Dock,
    Landfill,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FiledLeg {
    from: String,
    to: String,
    minutes: Filed,
    miles: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    id: String,
    as_of: Date,
    /// The registered source its roads were cut from.
    source: String,
    license: String,
    /// What was driving, and when: the basis of every minute below.
    vehicle: String,
    clock: String,
    places: BTreeMap<String, Place>,
    legs: Vec<FiledLeg>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FiledStage {
    out: Vec<String>,
    back: Vec<String>,
    usd_per_minute: Filed,
    st_per_load: Filed,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FiledPath {
    id: String,
    kind: PathKind,
    stages: Vec<FiledStage>,
    /// What is paid for each short ton on the way, by name.
    usd_per_st: BTreeMap<String, Filed>,
    law: Vec<Law>,
    contracts: Vec<String>,
    st_per_day: Option<String>,
    service: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PathSet {
    id: String,
    snapshot: String,
    snapshot_digest: String,
    price_basis: PriceBasis,
    priced_on: Date,
    paths: Vec<FiledPath>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: String,
    /// `synthetic` for a worked example, `pilot` for a published pilot export.
    scope: String,
    snapshots: Vec<Snapshot>,
    path_set: PathSet,
}

/// The path set joined to the one snapshot it was worked on.
struct Joined<'a> {
    file: &'a File,
    snapshot: &'a Snapshot,
    pin: &'a str,
    legs: Vec<Leg>,
    hauls: Vec<(Haul, &'a FiledPath)>,
}

fn invalid<T>(why: String) -> CoreResult<T> {
    Err(CoreError::Invalid(why))
}

fn number(s: &str) -> CoreResult<Ratio> {
    Ok(Ratio::from_decimal(parse_literal(s)?)?)
}

fn positive(filed: &Filed) -> CoreResult<Span> {
    let s = span(filed, Ratio::int(1)?)?;
    if s.lo().is_negative() {
        return invalid(format!("[{}, {}] is below zero", filed[0], filed[1]));
    }
    Ok(s)
}

/// A range at `places` decimals, rounded outward.
fn printed(s: Span, places: u8) -> CoreResult<Value> {
    let lo = s.lo().to_decimal(places, Rounding::Floor)?;
    let hi = s.hi().to_decimal(places, Rounding::Ceiling)?;
    Ok(json!({"lo": lo.to_string(), "hi": hi.to_string()}))
}

fn quarantined(why: impl Into<String>) -> CoreError {
    Refusal::new(RefCode::Ref254, why).into()
}

impl Snapshot {
    fn check_basis(&self) -> CoreResult<()> {
        if [
            &self.id,
            &self.source,
            &self.license,
            &self.vehicle,
            &self.clock,
        ]
        .iter()
        .any(|v| v.trim().is_empty())
            || self.places.keys().any(|id| id.trim().is_empty())
        {
            return Err(quarantined(
                "The road snapshot needs a named source, license, vehicle, clock and identifiers.",
            ));
        }
        for leg in &self.legs {
            if !number(&leg.miles).is_ok_and(|v| !v.is_negative())
                || positive(&leg.minutes).is_err()
            {
                return Err(quarantined(format!(
                    "The {} to {} leg needs nonnegative miles and an ordered, nonnegative range of minutes.",
                    leg.from, leg.to
                )));
            }
        }
        Ok(())
    }

    /// A missing road is a path constraint. A place assigned the wrong
    /// role is a different error: the export cannot support this itinerary.
    fn check_path(&self, haul: &Haul) -> CoreResult<()> {
        let mut handoffs = Vec::new();
        for (index, stage) in haul.stages.iter().enumerate() {
            if stage
                .out
                .iter()
                .chain(&stage.back)
                .any(|id| !self.places.contains_key(id))
            {
                return Err(quarantined(format!(
                    "Path {:?} refers to an unlisted place.",
                    haul.id
                )));
            }
            if index > 0 {
                let role = self.places[&stage.out[0]];
                if !matches!(role, Place::Transfer | Place::Railhead | Place::Dock) {
                    return Err(quarantined(format!(
                        "Path {:?} changes vehicles at a place without a transfer facility.",
                        haul.id
                    )));
                }
                handoffs.push(role);
            }
        }
        let matches_kind = match haul.kind {
            PathKind::DirectHaul => handoffs.is_empty(),
            PathKind::TransferLongHaul => handoffs.iter().all(|role| *role == Place::Transfer),
            PathKind::TransferRail => handoffs.contains(&Place::Railhead),
            PathKind::Barge => handoffs.contains(&Place::Dock),
        };
        if !matches_kind {
            return Err(quarantined(format!(
                "Path {:?} lacks the facilities for its recorded mode.",
                haul.id
            )));
        }
        Ok(())
    }
}

impl FiledPath {
    fn quote(&self, haul: &Haul, legs: &[Leg]) -> CoreResult<Delivery> {
        if self.service.trim().is_empty()
            || self.law.iter().any(|rule| rule.source.trim().is_empty())
        {
            return Err(quarantined(format!(
                "Path {:?} needs its service and a source for every law tag.",
                self.id
            )));
        }
        let daily = self
            .st_per_day
            .as_deref()
            .map(|value| {
                number(value)
                    .ok()
                    .filter(|limit| !limit.is_negative())
                    .ok_or_else(|| {
                        quarantined(format!(
                            "Path {:?} needs a nonnegative decimal st_per_day or an absent limit.",
                            self.id
                        ))
                    })
            })
            .transpose()?;
        haul.quote(legs, daily)
    }
}

/// Only compare alternatives for the same service at a given origin.
/// Stopped paths cannot establish the service basis or a price.
#[derive(Default)]
struct OriginCosts<'a> {
    service: Option<&'a str>,
    costs: BTreeMap<&'a str, Vec<Span>>,
}

impl File {
    /// Even loaded minutes depend on the recorded path, not just the road legs.
    /// Snapshots have already been restricted to those visible on this UTC date.
    fn path_snapshot(&self, day: Date) -> Option<&Snapshot> {
        if self.path_set.priced_on > day {
            return None;
        }
        self.snapshots
            .iter()
            .find(|s| s.id == self.path_set.snapshot)
    }

    fn check(&self) -> CoreResult<()> {
        if self.format != FORMAT || !matches!(self.scope.as_str(), "synthetic" | "pilot") {
            return invalid(format!(
                "it is not a {FORMAT} file with a scope of synthetic or pilot"
            ));
        }
        let ids: BTreeSet<&str> = self.snapshots.iter().map(|s| s.id.as_str()).collect();
        if ids.len() != self.snapshots.len() {
            return invalid("two of its snapshots share an id".into());
        }
        for s in &self.snapshots {
            s.check_basis()?;
            let mut ways = BTreeSet::new();
            for l in &s.legs {
                if !s.places.contains_key(&l.from) || !s.places.contains_key(&l.to) {
                    return invalid(format!("a leg of {} joins a place it does not list", s.id));
                }
                if !ways.insert((&l.from, &l.to)) {
                    return invalid(format!("{} has two legs from {} to {}", s.id, l.from, l.to));
                }
            }
        }
        Ok(())
    }

    fn join<'a>(&'a self, pin: &'a str, day: Date) -> CoreResult<Joined<'a>> {
        let set = &self.path_set;
        let Some(snapshot) = self.path_snapshot(day) else {
            return Err(Refusal::new(
                RefCode::Ref253,
                "The requested cut needs both a travel snapshot and paths priced on it by that date.",
            ).into());
        };
        let digest = canonical_digest(snapshot)?;
        if digest != set.snapshot_digest || set.priced_on < snapshot.as_of {
            let why = format!(
                "path set {} was worked on another {} than the one in the file, dated {}: work its paths again",
                set.id, snapshot.id, snapshot.as_of
            );
            return Err(Refusal::new(RefCode::Ref231, why)
                .with_arg("<src>", snapshot.source.clone())
                .with_evidence(format!("worked on {}", set.snapshot_digest))
                .with_evidence(format!("in the file {digest}"))
                .into());
        }
        let legs = snapshot
            .legs
            .iter()
            .map(|l| {
                Ok(Leg {
                    from: l.from.clone(),
                    to: l.to.clone(),
                    minutes: positive(&l.minutes)?,
                    miles: number(&l.miles)?,
                })
            })
            .collect::<CoreResult<Vec<Leg>>>()?;
        let hauls = set
            .paths
            .iter()
            .map(|p| {
                let stages = p.stages.iter().map(|s| {
                    Ok(Stage {
                        out: s.out.clone(),
                        back: s.back.clone(),
                        per_minute: positive(&s.usd_per_minute)?,
                        load: positive(&s.st_per_load)?,
                    })
                });
                let haul = Haul {
                    id: p.id.clone(),
                    kind: p.kind,
                    stages: stages.collect::<CoreResult<Vec<Stage>>>()?,
                    charges: p
                        .usd_per_st
                        .values()
                        .map(positive)
                        .collect::<CoreResult<_>>()?,
                    law: p.law.clone(),
                };
                haul.check()?;
                snapshot.check_path(&haul)?;
                let stops = haul.stops();
                let ends =
                    [stops.first(), stops.last()].map(|s| s.and_then(|s| snapshot.places.get(s)));
                if ends != [Some(&Place::Origin), Some(&Place::Landfill)] {
                    return invalid(format!(
                        "path {:?} does not run from an origin to a landfill",
                        p.id
                    ));
                }
                Ok((haul, p))
            })
            .collect::<CoreResult<Vec<_>>>()?;
        let ids: BTreeSet<&str> = hauls.iter().map(|(h, _)| h.id.as_str()).collect();
        if ids.len() != hauls.len() {
            return invalid("two of its paths share an id".into());
        }
        Ok(Joined {
            file: self,
            snapshot,
            pin,
            legs,
            hauls,
        })
    }
}

fn head(s: &Snapshot) -> CoreResult<Value> {
    Ok(
        json!({"id": s.id, "digest": canonical_digest(s)?, "as_of": s.as_of, "source": s.source, "license": s.license,
        "vehicle": s.vehicle, "clock": s.clock}),
    )
}

impl Joined<'_> {
    fn known(&self, id: &str, kind: Place) -> CoreResult<()> {
        if self.snapshot.places.get(id) == Some(&kind) {
            return Ok(());
        }
        let of_kind = self.snapshot.places.iter().filter(|(_, k)| **k == kind);
        let ids: Vec<&str> = of_kind.map(|(id, _)| id.as_str()).collect();
        invalid(format!(
            "{id:?} is not one of its places; try {}",
            ids.join(", ")
        ))
    }

    /// The hauls between two ends, either of which may be left open.
    fn between(&self, from: Option<&str>, to: Option<&str>) -> Vec<&(Haul, &FiledPath)> {
        let fits = |h: &Haul| {
            let stops = h.stops();
            from.is_none_or(|f| stops.first().is_some_and(|s| s == f))
                && to.is_none_or(|t| stops.last().is_some_and(|s| s == t))
        };
        self.hauls.iter().filter(|(h, _)| fits(h)).collect()
    }

    fn claim(&self, measurand: &str, basis: Value) -> Value {
        json!({"measurand": measurand, "basis": basis,
            "evidence": {"class": if self.file.scope == "synthetic" {"synthetic"} else {"assumed"},
                "file": self.pin, "snapshot": self.snapshot.id, "path_set": self.file.path_set.id,
                "priced_on": self.file.path_set.priced_on},
            "knowledge": {"availability": "recorded_paths", "freshness": self.snapshot.as_of,
                "consistency": "one_snapshot", "visibility": "internal", "estimation": "interval"}})
    }

    /// The time over the loaded way, with every leg it is made of. Law does not change how long a road takes.
    fn time(&self, haul: &Haul) -> CoreResult<Value> {
        let stops = haul.stops();
        let mut claim = self.claim(
            "drive_time",
            json!({"time": "loaded_one_way", "leaves_out": ["loading", "unloading", "waiting"],
                "vehicle": self.snapshot.vehicle, "clock": self.snapshot.clock}),
        );
        claim["path"] = json!(haul.id);
        claim["stops"] = json!(stops);
        match along(&self.legs, &stops) {
            Ok(legs) => {
                let sum = drive(legs.iter().copied())?;
                claim["status"] = json!("answered");
                claim["minutes"] = printed(sum.minutes, 2)?;
                claim["miles"] = json!(sum.miles.to_decimal(2, Rounding::HalfEven)?.to_string());
                let rows = legs.iter().map(|l| {
                    Ok(json!({"from": l.from, "to": l.to, "minutes": printed(l.minutes, 2)?}))
                });
                claim["legs"] = Value::Array(rows.collect::<CoreResult<Vec<Value>>>()?);
            }
            Err(gaps) => {
                claim["status"] = json!("no_road");
                claim["no_road"] = json!(gaps);
            }
        }
        Ok(claim)
    }

    fn cost(&self, haul: &Haul, filed: &FiledPath, quote: &Delivery) -> CoreResult<Value> {
        let set = &self.file.path_set;
        let mut claim = self.claim(
            "delivered_cost",
            json!({"money": "USD", "mass": "as_received", "prices": set.price_basis, "priced_on": set.priced_on,
                "counts": "driving out and back, and every charge on the way"}),
        );
        claim["path"] = json!(haul.id);
        claim["kind"] = json!(haul.kind);
        claim["stops"] = json!(haul.stops());
        claim["usable"] = json!(quote.cost().is_some());
        claim["stopped_by"] = json!(quote.stops());
        claim["usd_per_st"] = match quote.cost() {
            Some(cost) => printed(cost, 2)?,
            None => Value::Null,
        };
        claim["assumes"] = json!({"law": filed.law, "contracts": filed.contracts, "st_per_day": filed.st_per_day,
            "service": filed.service, "charges_usd_per_st": filed.usd_per_st,
            "stages": filed.stages.iter().map(|s| json!({"out": s.out, "back": s.back,
                "usd_per_minute": s.usd_per_minute, "st_per_load": s.st_per_load})).collect::<Vec<_>>()});
        Ok(claim)
    }

    /// One origin's standing with a node: its least cost against each other node's.
    fn origin(
        &self,
        origin: &str,
        node: &str,
        choices: OriginCosts<'_>,
    ) -> CoreResult<(Standing, Value)> {
        let OriginCosts { service, mut costs } = choices;
        let ours = least(&costs.remove(node).unwrap_or_default())?;
        let mut rivals = BTreeMap::new();
        for (id, c) in &costs {
            if let Some(range) = least(c)? {
                rivals.insert(id, range);
            }
        }
        let stands = standing(ours, &rivals.values().copied().collect::<Vec<_>>());
        let shown = rivals
            .iter()
            .map(|(id, r)| Ok((id.to_string(), printed(*r, 2)?)));
        let mut claim = self.claim(
            "delivered_cost",
            json!({"money": "USD", "mass": "as_received", "prices": self.file.path_set.price_basis, "service": service}),
        );
        claim["origin"] = json!(origin);
        claim["standing"] = json!(stands);
        claim["usd_per_st"] = ours
            .map(|c| printed(c, 2))
            .transpose()?
            .unwrap_or(Value::Null);
        claim["others_usd_per_st"] = Value::Object(shown.collect::<CoreResult<_>>()?);
        Ok((stands, claim))
    }

    fn catchment(&self, node: &str, report: &mut Value, show_paths: bool) -> CoreResult<()> {
        self.known(node, Place::Landfill)?;
        let mut options: BTreeMap<_, _> = self
            .snapshot
            .places
            .iter()
            .filter(|(_, role)| **role == Place::Origin)
            .map(|(name, _)| (name.as_str(), OriginCosts::default()))
            .collect();
        let mut paths = Vec::new();
        for (haul, filed) in &self.hauls {
            // File::join checked both endpoints and the continuity of all stages.
            let start = haul.stages.first().and_then(|s| s.out.first());
            let end = haul.stages.last().and_then(|s| s.out.last());
            let (Some(origin), Some(to)) = (start, end) else {
                return invalid("a path has no endpoints".into());
            };
            let quote = filed.quote(haul, &self.legs)?;
            if let Some(cost) = quote.cost() {
                let row = options.entry(origin.as_str()).or_default();
                if row.service.is_some_and(|service| service != filed.service) {
                    return Err(Refusal::new(
                        RefCode::Ref210,
                        format!("The priced paths from {origin:?} lack a common service basis."),
                    )
                    .into());
                }
                row.service = Some(&filed.service);
                row.costs.entry(to).or_default().push(cost);
            }
            if show_paths && to == node {
                paths.push(self.cost(haul, filed, &quote)?);
            }
        }
        let (mut dominated, mut contested, mut rows) = (Vec::new(), Vec::new(), Vec::new());
        for (origin, choices) in options {
            let (stands, claim) = self.origin(origin, node, choices)?;
            rows.push(claim);
            match stands {
                Standing::Dominated => dominated.push(origin),
                Standing::Contested => contested.push(origin),
                Standing::Lost | Standing::Unreachable => {}
            }
        }
        report["catchment"] = json!({"node": node, "path_set": self.file.path_set.id, "price_basis": self.file.path_set.price_basis,
            "legal_market": false, "dominated_origins": dominated, "contested_origins": contested,
            "origins": rows});
        if show_paths {
            report["paths"] = Value::Array(paths);
        }
        Ok(())
    }
}

fn answer(call: &Call, file: &File, pin: &str, day: Date) -> CoreResult<Value> {
    file.check()?;
    if file.snapshots.is_empty() {
        return Err(Refusal::new(
            RefCode::Ref253,
            "No travel snapshot is available at the requested cut.",
        )
        .into());
    }
    let mut report = json!({"kind": "report", "scope": file.scope, "decision_grade": false});
    let snapshot = |id: &str| file.snapshots.iter().find(|s| s.id == id);
    match call.verb.id {
        "geo.snapshot.list" => {
            let rows = file
                .snapshots
                .iter()
                .map(head)
                .collect::<CoreResult<Vec<Value>>>()?;
            report["snapshots"] = Value::Array(rows);
        }
        "geo.snapshot.show" => {
            let id = call.args.first().map_or("", String::as_str);
            let Some(s) = snapshot(id) else {
                let ids: Vec<&str> = file.snapshots.iter().map(|s| s.id.as_str()).collect();
                return invalid(format!("no snapshot {id:?}; it has {}", ids.join(", ")));
            };
            report["snapshot"] = head(s)?;
            report["places"] = json!(s.places);
            report["legs"] = json!(s.legs);
        }
        "geo.time" => {
            let joined = file.join(pin, day)?;
            let (from, to) = (
                call.flag("--from").unwrap_or(""),
                call.flag("--to").unwrap_or(""),
            );
            joined.known(from, Place::Origin)?;
            joined.known(to, Place::Landfill)?;
            let hauls = joined.between(Some(from), Some(to));
            report["snapshot"] = head(joined.snapshot)?;
            report["from"] = json!(from);
            report["to"] = json!(to);
            let rows = hauls.iter().map(|(h, _)| joined.time(h));
            report["paths"] = Value::Array(rows.collect::<CoreResult<Vec<Value>>>()?);
        }
        "market.paths" => {
            let joined = file.join(pin, day)?;
            let origin = call.flag("--origin").unwrap_or("");
            joined.known(origin, Place::Origin)?;
            let hauls = joined.between(Some(origin), None);
            report["snapshot"] = head(joined.snapshot)?;
            report["origin"] = json!(origin);
            let rows = hauls.iter().map(|(h, f)| {
                let quote = f.quote(h, &joined.legs)?;
                joined.cost(h, f, &quote)
            });
            report["paths"] = Value::Array(rows.collect::<CoreResult<Vec<Value>>>()?);
        }
        _ => {
            let joined = file.join(pin, day)?;
            let node = call.args.first().map_or("", String::as_str);
            report["snapshot"] = head(joined.snapshot)?;
            joined.catchment(node, &mut report, call.has("--paths"))?;
        }
    }
    if !matches!(call.verb.id, "geo.snapshot.list" | "geo.snapshot.show") {
        report["path_set"] = json!(file.path_set.id);
        report["priced_on"] = json!(file.path_set.priced_on);
    }
    Ok(report)
}

/// The commands that follow, on the same file.
fn next(
    call: &Call,
    file: &File,
    path: &str,
    pin: &str,
    day: Date,
    context: ReadContext<'_>,
) -> Vec<NextAction> {
    let step = |words: &[&str], why: &str| {
        let mut argv = vec!["fwaste"];
        argv.extend_from_slice(words);
        argv.extend(["--network", path, "--pin", pin]);
        context.action(&argv, why)
    };
    let snapshot = file.path_snapshot(day);
    // Do not recommend pricing an unrelated snapshot or send a stale-path
    // recovery straight back to the same refusal.
    if call.verb.id == "geo.snapshot.show"
        && !snapshot.is_some_and(|s| {
            call.args.first() == Some(&s.id)
                && s.as_of <= file.path_set.priced_on
                && canonical_digest(s).is_ok_and(|d| d == file.path_set.snapshot_digest)
        })
    {
        return vec![NextAction::human(
            "Use paths priced by this cut and bound to this exact snapshot before comparing delivered costs.",
        )];
    }
    let places = snapshot.map(|s| &s.places);
    let of = |kind: Place| {
        let all = places.into_iter().flatten();
        all.filter(move |(_, k)| **k == kind)
            .map(|(id, _)| id.as_str())
            .collect::<Vec<&str>>()
    };
    match call.verb.id {
        "geo.snapshot.list" => {
            let ids = file.snapshots.iter().map(|s| s.id.as_str());
            ids.map(|id| {
                step(
                    &["geo", "snapshot", "show", id],
                    "its places and every leg between them",
                )
            })
            .collect()
        }
        "geo.snapshot.show" | "market.catchment.show" => of(Place::Origin)
            .iter()
            .map(|o| {
                step(
                    &["market", "paths", "--origin", o],
                    "the recorded paths from here, and what each costs",
                )
            })
            .collect(),
        "market.paths" => {
            let from = call.flag("--origin").unwrap_or("");
            of(Place::Landfill)
                .iter()
                .map(|n| {
                    step(
                        &["geo", "time", "--from", from, "--to", n],
                        "how long the loaded drive takes",
                    )
                })
                .collect()
        }
        _ => of(Place::Landfill)
            .iter()
            .map(|n| {
                step(
                    &["market", "catchment", "show", n, "--paths"],
                    "which origins this landfill holds, and why",
                )
            })
            .collect(),
    }
}

fn refused(verb: &str, as_of: &str, refusal: &Refusal, remedy: NextAction) -> Envelope {
    let mut env = refusal.envelope(verb, as_of);
    env.refusals[0].next = remedy.clone();
    env.next_actions = vec![remedy];
    env
}

pub(crate) fn read(call: &Call, context: ReadContext<'_>) -> Envelope {
    let as_of = context.as_of;
    let verb = call.verb.id;
    let bad = |why: String| usage(verb, as_of, why, Vec::new());
    let (Some(path), Some(pin)) = (call.flag("--network"), call.flag("--pin")) else {
        return bad("Supply --network FILE and its --pin sha256:…".into());
    };
    let Ok(day) = Date::parse(as_of.get(..10).unwrap_or_default()) else {
        return bad("Supply a UTC observation time between years 0001 and 9999.".into());
    };
    let bytes = match NETWORK.required(path, pin) {
        Ok(bytes) => bytes,
        Err(RefCode::Ref253) => {
            return crate::examples::missing_release(
                verb,
                as_of,
                "Import the approved travel file at --network and retry with the original --pin.",
            );
        }
        Err(code) => {
            return refused(
                verb,
                as_of,
                &Refusal::new(code, "The travel file cannot be verified against its pin."),
                NextAction::human(
                    "Restore the reviewed travel file and compare its SHA-256 with the original pin before retrying.",
                ),
            );
        }
    };
    let mut file: File = match from_strict_json(&bytes) {
        Ok(file) => file,
        Err(_) => return bad(format!("--network {path:?} is not a {FORMAT} file")),
    };
    // Filter before validating links, listing IDs in errors or suggesting a read.
    file.snapshots.retain(|s| s.as_of <= day);
    match answer(call, &file, pin, day) {
        Ok(_) if context.globals.plan => {
            let report = json!({"kind":"report","scope":file.scope,"decision_grade":false,
                "plan":{"verbs":[verb],"effects":[],"admissions":[],"commit_supported":false,
                    "network":path,"pin":pin,"ready":true,"expected_exit":0,"expected_refusals":[]}});
            let mut env = envelope(verb, as_of, ExitCode::Ok, Some(report));
            env.next_actions.push(repeat_action(
                call,
                context.globals,
                Some(as_of),
                false,
                "Recheck this pinned network and read the result at the same cut.",
            ));
            env
        }
        Ok(report) => {
            let mut env = envelope(verb, as_of, ExitCode::Ok, Some(report));
            env.next_actions = next(call, &file, path, pin, day, context);
            env
        }
        Err(CoreError::Refused(refusal)) => {
            let remedy = match refusal.code {
                RefCode::Ref254 => NextAction::human(
                    "Correct the recorded travel inputs, recompute the paths on that snapshot and verify a new export pin.",
                ),
                RefCode::Ref210 => NextAction::human(
                    "Inspect market paths for this origin. Compare only paths for the same service in a newly pinned export.",
                ),
                RefCode::Ref253 if file.snapshots.is_empty() => NextAction::human(
                    "Obtain a reviewed travel snapshot available by the requested cut and its original pin.",
                ),
                RefCode::Ref253 => context.action(
                    &["fwaste", "geo", "snapshot", "list", "--network", path, "--pin", pin],
                    "Inspect the road snapshots available at this cut before obtaining a matching path set.",
                ),
                RefCode::Ref231 => context.action(
                    &[
                        "fwaste", "geo", "snapshot", "show", &file.path_set.snapshot,
                        "--network", path, "--pin", pin,
                    ],
                    "Inspect the snapshot on which the paths must be recomputed.",
                ),
                _ => NextAction::human(&refusal.cause),
            };
            refused(verb, as_of, &refusal, remedy)
        }
        Err(e) => bad(format!("--network {path:?}: {e}")),
    }
}
