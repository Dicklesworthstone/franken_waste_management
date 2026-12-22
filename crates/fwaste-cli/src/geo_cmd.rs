//! `fwaste geo snapshot list|show`, `fwaste geo time`, `fwaste market paths` and `fwaste market catchment show` (plan
//! §10.5; BD-039): recorded haul paths over one travel snapshot, read from one pinned file.
//!
//! The paths carry the digest of the snapshot they were worked on. If the file's snapshot is no longer that one, even
//! under the same id and with the same distances, every answer that rests on both is refused (FWASTE-REF-231).

use crate::airspace_cmd::span;
use crate::grammar::Call;
use crate::run::{envelope, usage};
use crate::source_cmd::pinned;
use fwaste_core::airspace::Span;
use fwaste_core::geo::{Haul, Law, Leg, PathKind, Stage, Standing, along, drive, least, standing};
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
use std::path::Path;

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

impl File {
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

    fn join<'a>(&'a self, pin: &'a str) -> CoreResult<Joined<'a>> {
        let set = &self.path_set;
        let Some(snapshot) = self.snapshots.iter().find(|s| s.id == set.snapshot) else {
            return invalid(format!("path set {} names no snapshot in the file", set.id));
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
                "file": self.pin, "snapshot": self.snapshot.id, "path_set": self.file.path_set.id},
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

    fn cost(&self, haul: &Haul, filed: &FiledPath) -> CoreResult<Value> {
        let set = &self.file.path_set;
        let mut claim = self.claim(
            "delivered_cost",
            json!({"money": "USD", "mass": "as_received", "prices": set.price_basis, "priced_on": set.priced_on,
                "counts": "driving out and back, and every charge on the way"}),
        );
        let stopped = haul.stopped_by(&self.legs);
        claim["path"] = json!(haul.id);
        claim["kind"] = json!(haul.kind);
        claim["stops"] = json!(haul.stops());
        claim["usable"] = json!(stopped.is_empty());
        claim["stopped_by"] = json!(stopped);
        claim["usd_per_st"] = match haul.delivered(&self.legs)? {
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
    fn origin(&self, origin: &str, node: &str) -> CoreResult<(Standing, Value)> {
        let mut costs: BTreeMap<String, Vec<Span>> = BTreeMap::new();
        for (haul, _) in self.between(Some(origin), None) {
            if let (Some(cost), Some(to)) = (haul.delivered(&self.legs)?, haul.stops().pop()) {
                costs.entry(to).or_default().push(cost);
            }
        }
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
            json!({"money": "USD", "mass": "as_received", "prices": self.file.path_set.price_basis}),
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

    fn catchment(&self, node: &str) -> CoreResult<Value> {
        self.known(node, Place::Landfill)?;
        let origins: BTreeSet<String> = self
            .hauls
            .iter()
            .filter_map(|(h, _)| h.stops().into_iter().next())
            .collect();
        let (mut dominated, mut contested, mut rows) = (Vec::new(), Vec::new(), Vec::new());
        for origin in origins {
            let (stands, claim) = self.origin(&origin, node)?;
            rows.push(claim);
            match stands {
                Standing::Dominated => dominated.push(origin),
                Standing::Contested => contested.push(origin),
                Standing::Lost | Standing::Unreachable => {}
            }
        }
        Ok(
            json!({"node": node, "path_set": self.file.path_set.id, "price_basis": self.file.path_set.price_basis,
            "legal_market": false, "dominated_origins": dominated, "contested_origins": contested,
            "origins": rows}),
        )
    }
}

fn answer(call: &Call, file: &File, pin: &str) -> CoreResult<Value> {
    file.check()?;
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
            let joined = file.join(pin)?;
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
            let joined = file.join(pin)?;
            let origin = call.flag("--origin").unwrap_or("");
            joined.known(origin, Place::Origin)?;
            let hauls = joined.between(Some(origin), None);
            report["snapshot"] = head(joined.snapshot)?;
            report["origin"] = json!(origin);
            report["path_set"] = json!(file.path_set.id);
            let rows = hauls.iter().map(|(h, f)| joined.cost(h, f));
            report["paths"] = Value::Array(rows.collect::<CoreResult<Vec<Value>>>()?);
        }
        _ => {
            let joined = file.join(pin)?;
            let node = call.args.first().map_or("", String::as_str);
            report["snapshot"] = head(joined.snapshot)?;
            report["catchment"] = joined.catchment(node)?;
            if call.has("--paths") {
                let hauls = joined.between(None, Some(node));
                let rows = hauls.iter().map(|(h, f)| joined.cost(h, f));
                report["paths"] = Value::Array(rows.collect::<CoreResult<Vec<Value>>>()?);
            }
        }
    }
    Ok(report)
}

/// The commands that follow, on the same file.
fn next(call: &Call, file: &File, path: &str, pin: &str) -> Vec<NextAction> {
    let step = |words: &[&str], why: &str| {
        let mut argv = vec!["fwaste"];
        argv.extend_from_slice(words);
        argv.extend(["--network", path, "--pin", pin]);
        NextAction::cmd(&argv, why)
    };
    let places = file
        .snapshots
        .iter()
        .find(|s| s.id == file.path_set.snapshot)
        .map(|s| &s.places);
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

pub(crate) fn read(call: &Call, as_of: &str) -> Envelope {
    let verb = call.verb.id;
    let bad = |why: String| usage(verb, as_of, why, Vec::new());
    let (Some(path), Some(pin)) = (call.flag("--network"), call.flag("--pin")) else {
        return bad("Supply --network FILE and its --pin sha256:…".into());
    };
    let Some(bytes) = pinned(Path::new(path), pin) else {
        let why = "The travel file is missing or is not the one the pin names.";
        let mut env = Refusal::new(RefCode::Ref530, why).envelope(verb, as_of);
        env.next_actions.push(NextAction::human(why));
        return env;
    };
    let file: File = match from_strict_json(&bytes) {
        Ok(file) => file,
        Err(e) => return bad(format!("--network {path:?} is not a {FORMAT} file ({e})")),
    };
    match answer(call, &file, pin) {
        Ok(report) => {
            let mut env = envelope(verb, as_of, ExitCode::Ok, Some(report));
            env.next_actions = next(call, &file, path, pin);
            env
        }
        Err(CoreError::Refused(refusal)) => {
            let mut env = refusal.envelope(verb, as_of);
            env.next_actions.push(NextAction::human(&refusal.cause));
            let show = [
                "fwaste",
                "geo",
                "snapshot",
                "show",
                &file.path_set.snapshot,
                "--network",
                path,
                "--pin",
                pin,
            ];
            env.next_actions
                .push(NextAction::cmd(&show, "the snapshot to work the paths on"));
            env
        }
        Err(e) => bad(format!("--network {path:?}: {e}")),
    }
}
