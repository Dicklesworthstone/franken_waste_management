//! Recorded haul paths over one travel snapshot (BD-039; plan §10.3, ADR-GEO-02, ADR-GEO-03, ADJ-11).
//!
//! A leg runs one way. A path is a list of stops, and it can be driven only if every leg between them is in the
//! snapshot, out and back. Law is a constraint and never a price (INV-GEO-3), so a path the law forbids has reasons
//! and no cost. Nothing here searches for a route or picks one: a node's standing with an origin compares cost ranges.

use crate::airspace::Span;
use crate::ratio::Ratio;
use crate::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

/// One way along one road.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leg {
    pub from: String,
    pub to: String,
    pub minutes: Span,
    pub miles: Ratio,
}

/// Minutes and miles over a list of stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Drive {
    pub minutes: Span,
    pub miles: Ratio,
}

/// The least and most of a product, for two ranges that are nowhere negative.
fn times(a: Span, b: Span) -> CoreResult<Span> {
    Span::new(a.lo().checked_mul(b.lo())?, a.hi().checked_mul(b.hi())?)
}

/// The legs that join `stops`, or the pairs with no road between them.
pub fn along<'a>(legs: &'a [Leg], stops: &[String]) -> Result<Vec<&'a Leg>, Vec<[String; 2]>> {
    let mut found = Vec::new();
    let mut missing = Vec::new();
    for pair in stops.windows(2) {
        match legs.iter().find(|l| l.from == pair[0] && l.to == pair[1]) {
            Some(leg) => found.push(leg),
            None => missing.push([pair[0].clone(), pair[1].clone()]),
        }
    }
    if missing.is_empty() {
        Ok(found)
    } else {
        Err(missing)
    }
}

pub fn drive<'a>(legs: impl IntoIterator<Item = &'a Leg>) -> CoreResult<Drive> {
    let mut sum = Drive {
        minutes: Span::ZERO,
        miles: Ratio::ZERO,
    };
    for leg in legs {
        sum.minutes = sum.minutes.plus(leg.minutes)?;
        sum.miles = sum.miles.checked_add(leg.miles)?;
    }
    Ok(sum)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PathKind {
    DirectHaul,
    TransferLongHaul,
    TransferRail,
    Barge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LawKind {
    FlowControl,
    Franchise,
    ImportBan,
}

/// A rule that applies to a path, and whether it lets the path be used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Law {
    pub kind: LawKind,
    pub allows: bool,
    pub source: String,
}

/// One vehicle's part of a path: loaded out, empty back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stage {
    pub out: Vec<String>,
    pub back: Vec<String>,
    /// Dollars for each minute the vehicle is driving.
    pub per_minute: Span,
    /// Short tons in each load.
    pub load: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Haul {
    pub id: String,
    pub kind: PathKind,
    pub stages: Vec<Stage>,
    /// Dollars a short ton paid on the way: transfer, gate.
    pub charges: Vec<Span>,
    pub law: Vec<Law>,
}

/// What keeps a path from being used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stop {
    Law(LawKind),
    NoRoad([String; 2]),
}

impl Haul {
    /// Each stage starts where the last one ended, returns to its own start, and carries something.
    pub fn check(&self) -> CoreResult<()> {
        let wrong = |why: &str| Err(CoreError::Invalid(format!("path {:?} {why}", self.id)));
        if (self.kind == PathKind::DirectHaul) != (self.stages.len() == 1) || self.stages.is_empty()
        {
            return wrong("needs one stage for a direct haul and two or more for a transfer");
        }
        for s in &self.stages {
            if s.out.len() < 2 || s.back.first() != s.out.last() || s.back.last() != s.out.first() {
                return wrong("has a stage that does not go out and come back to its start");
            }
            if s.load.lo() <= Ratio::ZERO || s.per_minute.lo().is_negative() {
                return wrong("has a stage with no load or a cost below zero");
            }
        }
        if self
            .stages
            .windows(2)
            .any(|w| w[0].out.last() != w[1].out.first())
        {
            return wrong("has a stage that does not start where the one before it ended");
        }
        if self.charges.iter().any(|c| c.lo().is_negative()) {
            return wrong("has a charge below zero");
        }
        Ok(())
    }

    /// Every stop on the loaded way, end to end. [`Haul::check`] has shown the stages join.
    pub fn stops(&self) -> Vec<String> {
        let mut stops: Vec<String> = Vec::new();
        for s in &self.stages {
            stops.extend(s.out.iter().skip(usize::from(!stops.is_empty())).cloned());
        }
        stops
    }

    pub fn stopped_by(&self, legs: &[Leg]) -> Vec<Stop> {
        let law = self.law.iter().filter(|l| !l.allows);
        let mut why: Vec<Stop> = law.map(|l| Stop::Law(l.kind)).collect();
        for way in self.stages.iter().flat_map(|s| [&s.out, &s.back]) {
            if let Err(gaps) = along(legs, way) {
                why.extend(gaps.into_iter().map(Stop::NoRoad));
            }
        }
        why
    }

    /// Dollars a short ton, delivered: driving out and back over the load, and every charge on the way. A path that
    /// cannot be used has none.
    pub fn delivered(&self, legs: &[Leg]) -> CoreResult<Option<Span>> {
        if !self.stopped_by(legs).is_empty() {
            return Ok(None);
        }
        let mut sum = Span::ZERO;
        for s in &self.stages {
            let ways = [&s.out, &s.back].map(|way| along(legs, way).unwrap_or_default());
            let trip = times(drive(ways.concat())?.minutes, s.per_minute)?.per(s.load)?;
            let Some(most) = trip.hi else {
                return Err(CoreError::Invalid(format!(
                    "path {:?} has a load of zero",
                    self.id
                )));
            };
            sum = sum.plus(Span::new(trip.lo, most)?)?;
        }
        for c in &self.charges {
            sum = sum.plus(*c)?;
        }
        Ok(Some(sum))
    }
}

/// Where a node stands with one origin (ADJ-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    /// It costs less than every other node over the whole of both ranges.
    Dominated,
    /// The ranges overlap, so either node may cost less.
    Contested,
    /// Another node costs less over the whole of both ranges.
    Lost,
    /// No usable path reaches it.
    Unreachable,
}

/// The least a node can cost, as a range: whichever of its paths turns out cheapest.
pub fn least(costs: &[Span]) -> CoreResult<Option<Span>> {
    let lo = costs.iter().map(|c| c.lo()).min();
    let hi = costs.iter().map(|c| c.hi()).min();
    lo.zip(hi).map(|(lo, hi)| Span::new(lo, hi)).transpose()
}

pub fn standing(ours: Option<Span>, rivals: &[Span]) -> Standing {
    match ours {
        None => Standing::Unreachable,
        Some(us) if rivals.iter().any(|r| r.hi() < us.lo()) => Standing::Lost,
        Some(us) if rivals.iter().all(|r| us.hi() < r.lo()) => Standing::Dominated,
        Some(_) => Standing::Contested,
    }
}
