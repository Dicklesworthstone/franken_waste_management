//! `fwaste airspace auf` and `fwaste airspace status` (plan §13.4, §25; BD-039): what one landfill placed between two
//! surveys, the space it took and the room that is left, read from one pinned file.
//!
//! The arithmetic is exact ([`fwaste_core::airspace`]). Every printed range is rounded outward, so it encloses the
//! exact one. Nothing here values space, picks a next cell or writes to a ledger.

use crate::examples::LOADS;
use crate::grammar::{Call, Globals};
use crate::run::{context_action, envelope, usage};
use crate::units::state_name;
use fwaste_core::airspace::{Auf, Construction, Cover, Period, Placement, Quotient, Span, Zone};
use fwaste_core::authz::Mandate;
use fwaste_core::ratio::{Ratio, Rounding};
use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_core::time::{Date, TxTime};
use fwaste_core::units::{AufKind, MassUnit, UG_PER_ST, VolumeUnit, parse_literal};
use fwaste_core::{CoreError, CoreResult};
use fwaste_wire::canonical::from_strict_json;
use fwaste_wire::envelope::{Envelope, ExitCode, NextAction};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

mod loads;
mod review;

const FORMAT: &str = "fwaste-airspace-v1";
/// Decimal places a range is printed at.
const PLACES: u8 = 6;

/// A range as filed: two decimal literals, the same one twice for a figure given without a range.
type Filed = [String; 2];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Survey {
    id: String,
    flown_on: Date,
    /// Coordinate system, vertical datum and base, as one name: two surveys compare only when it is the same.
    datum: String,
    /// Whether stockpiles, roads and berms were taken out of the surface.
    masked: bool,
}

/// Exactly one source. An export cannot override its scale records with a filed total.
#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Mass {
    Reported {
        unit: String,
        basis: String,
        waste: Filed,
        alternative_cover: Filed,
    },
    Measured {
        cell_entries: Box<loads::Loads>,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Volume {
    unit: String,
    waste: Filed,
    cover: Filed,
    surveyed: Filed,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FiledZone {
    id: String,
    cell_id: Option<String>,
    authorized: bool,
    construction: Construction,
    placement: Placement,
    cover: Cover,
    remaining: Filed,
    settled: Filed,
    settlement_credited: bool,
    refill_authorized: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expansion {
    id: String,
    volume: Filed,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: String,
    /// Whose figures these are: `synthetic` for a worked example, `operator` for a site's own.
    scope: String,
    site: String,
    permit: String,
    surveys: [Survey; 2],
    mass: Mass,
    volume: Volume,
    zones: Vec<FiledZone>,
    /// Space applied for and not yet permitted.
    expansion: Vec<Expansion>,
}

/// The file in exact units, with everything its surveys must share checked.
struct Site<'a> {
    file: &'a File,
    zones: Vec<Zone>,
    expansion: Span,
    period: Period,
    custody: Option<loads::Reconciled>,
}

pub(crate) fn span(filed: &Filed, per_unit: Ratio) -> CoreResult<Span> {
    let end = |s: &str| -> CoreResult<Ratio> {
        Ok(Ratio::from_decimal(parse_literal(s)?)?.checked_mul(per_unit)?)
    };
    Span::new(end(&filed[0])?, end(&filed[1])?)
}

fn total(spans: impl IntoIterator<Item = CoreResult<Span>>) -> CoreResult<Span> {
    spans
        .into_iter()
        .try_fold(Span::ZERO, |sum, s| sum.plus(s?))
}

impl File {
    fn available(&self, cut: TxTime) -> CoreResult<bool> {
        let end = self.surveys[1].flown_on;
        if self
            .surveys
            .iter()
            .any(|s| s.flown_on.days_since_epoch() > cut.unix_seconds().div_euclid(86_400))
        {
            return Ok(false);
        }
        match &self.mass {
            Mass::Measured { cell_entries } => cell_entries.available(end, cut),
            Mass::Reported { .. } => Ok(true),
        }
    }
}

impl<'a> Site<'a> {
    fn read(file: &'a File, cut: TxTime) -> CoreResult<Self> {
        let wrong = |why: String| Err(CoreError::Invalid(why));
        if file.format != FORMAT || !matches!(file.scope.as_str(), "synthetic" | "operator") {
            return wrong(format!(
                "the file is not a {FORMAT} file with a scope of synthetic or operator"
            ));
        }
        if !file.available(cut)? {
            return Err(Refusal::new(
                RefCode::Ref254,
                "supply both completed surveys and any load count available at this cut",
            )
            .into());
        }
        let [before, after] = &file.surveys;
        if before.id.trim().is_empty()
            || after.id.trim().is_empty()
            || before.id == after.id
            || before.datum.trim().is_empty()
            || after.datum.trim().is_empty()
        {
            return Err(Refusal::new(
                RefCode::Ref114,
                "supply two distinct survey IDs and the datum of each surface",
            )
            .into());
        }
        if after.flown_on <= before.flown_on {
            return wrong(format!(
                "survey {} was not flown after {}",
                after.id, before.id
            ));
        }
        if before.datum != after.datum {
            let why = format!(
                "survey {} is on {:?} and survey {} on {:?}, so the difference between them is not a volume",
                before.id, before.datum, after.id, after.datum
            );
            return Err(Refusal::new(RefCode::Ref114, why).into());
        }
        if let Some(s) = file.surveys.iter().find(|s| !s.masked) {
            let why = format!("survey {} still holds stockpiles, roads or berms", s.id);
            return Err(Refusal::new(RefCode::Ref114, why).into());
        }
        let mut ids = BTreeSet::new();
        if file
            .zones
            .iter()
            .any(|z| z.id.trim().is_empty() || !ids.insert(&z.id))
        {
            return Err(Refusal::new(
                RefCode::Ref254,
                "each survey zone needs its own nonempty ID",
            )
            .into());
        }
        let (waste_mass, adc_mass, custody) = match &file.mass {
            Mass::Reported {
                unit,
                basis,
                waste,
                alternative_cover,
            } => {
                if basis != "as_received" {
                    return wrong(format!("mass is placed as received, not {basis:?}"));
                }
                let ug = Ratio::int(MassUnit::parse(unit)?.ug_per_unit())?;
                (span(waste, ug)?, span(alternative_cover, ug)?, None)
            }
            Mass::Measured { cell_entries } => {
                let loads = cell_entries.reconcile(file, cut)?;
                (loads.waste()?, loads.adc()?, Some(loads))
            }
        };
        let cm3 = VolumeUnit::parse(&file.volume.unit)?.cm3_per_unit();
        let zones = file
            .zones
            .iter()
            .map(|z| {
                Ok(Zone {
                    id: z.id.clone(),
                    authorized: z.authorized,
                    construction: z.construction,
                    placement: z.placement,
                    cover: z.cover,
                    remaining: span(&z.remaining, cm3)?,
                    settled: span(&z.settled, cm3)?,
                    credited: z.settlement_credited,
                    refill: z.refill_authorized,
                })
            })
            .collect::<CoreResult<Vec<Zone>>>()?;
        let period = Period {
            waste_mass,
            adc_mass,
            waste: span(&file.volume.waste, cm3)?,
            cover: span(&file.volume.cover, cm3)?,
            settled: total(zones.iter().map(Zone::credit))?,
            surveyed: span(&file.volume.surveyed, cm3)?,
        };
        let inputs = [
            period.waste_mass,
            period.adc_mass,
            period.waste,
            period.cover,
        ];
        let kept = zones.iter().flat_map(|z| [z.remaining, z.settled]);
        if inputs.into_iter().chain(kept).any(|s| s.lo().is_negative()) {
            return wrong(
                "a mass, a volume placed, the room left and the settlement are zero or more".into(),
            );
        }
        let mut applications = BTreeSet::new();
        let expansion = total(file.expansion.iter().map(|e| {
            let space = span(&e.volume, cm3)?;
            if e.id.trim().is_empty() || !applications.insert(&e.id) || space.lo().is_negative() {
                return Err(CoreError::Invalid(
                    "each expansion requires a distinct nonempty ID and a nonnegative volume"
                        .into(),
                ));
            }
            Ok(space)
        }))?;
        Ok(Site {
            file,
            zones,
            expansion,
            period,
            custody,
        })
    }
}

/// One end of a range times `k`, rounded away from the middle.
fn end(v: Ratio, k: Ratio, way: Rounding) -> CoreResult<String> {
    Ok(v.checked_mul(k)?.to_decimal(PLACES, way)?.to_string())
}

fn printed(s: Span, k: Ratio) -> CoreResult<Value> {
    Ok(json!({"lo": end(s.lo(), k, Rounding::Floor)?, "hi": end(s.hi(), k, Rounding::Ceiling)?}))
}

/// A quotient with no upper end says so instead of printing one.
fn quotient(q: Quotient, k: Ratio) -> CoreResult<Value> {
    let hi = q.hi.map(|hi| end(hi, k, Rounding::Ceiling)).transpose()?;
    Ok(json!({"lo": end(q.lo, k, Rounding::Floor)?, "hi": hi, "bounded": hi.is_some()}))
}

/// Yards in a cm³, short tons in a µg, and the rates made of them.
struct Per {
    yd3: Ratio,
    st: Ratio,
}

impl Per {
    fn new() -> CoreResult<Per> {
        Ok(Per {
            yd3: VolumeUnit::Cy.cm3_per_unit().recip()?,
            st: Ratio::int(UG_PER_ST)?.recip()?,
        })
    }

    fn auf(&self, a: &Auf) -> CoreResult<[(&'static str, Value); 5]> {
        // A µg in a cm³ is a thousandth of a kilogram in a cubic meter.
        let kg_per_m3 = Ratio::new(1, 1000)?;
        Ok([
            ("mass_st", printed(a.mass, self.st)?),
            ("volume_yd3", printed(a.volume, self.yd3)?),
            (
                "st_per_yd3",
                quotient(a.factor, self.st.checked_div(self.yd3)?)?,
            ),
            ("kg_per_m3", quotient(a.factor, kg_per_m3)?),
            (
                "yd3_per_st",
                quotient(a.reciprocal, self.yd3.checked_div(self.st)?)?,
            ),
        ])
    }
}

impl Site<'_> {
    fn claim(&self, measurand: &str, volume: &str, pin: &str) -> CoreResult<Value> {
        let [before, after] = &self.file.surveys;
        let closes = self.period.residual()?.contains(Ratio::ZERO);
        Ok(json!({"measurand": measurand,
            "basis": {"mass": "as_received", "volume": volume},
            "evidence": {"class": if self.file.scope == "synthetic" {"synthetic"} else {"derived"}, "file": pin,
                "surveys": [before.id, after.id]},
            "knowledge": {"availability": "reported_inputs", "freshness": after.flown_on,
                "consistency": if closes {"volumes_close"} else {"volumes_leave_a_residual"},
                "visibility": "internal", "estimation": "interval"}}))
    }

    fn auf(&self, kind: AufKind, pin: &str) -> CoreResult<Value> {
        let a = self.period.auf(kind)?;
        let mut claim = self.claim(
            "airspace_utilization_factor",
            state_name(kind.volume_state()),
            pin,
        )?;
        claim["definition"] = json!(kind.name());
        claim["formula"] = json!(kind.formula());
        for (name, v) in Per::new()?.auf(&a)? {
            claim[name] = v;
        }
        Ok(claim)
    }

    /// The zones' room, summed: everything permitted, what can take waste, and what is open today.
    fn room(&self, pin: &str) -> CoreResult<Value> {
        let yd3 = Per::new()?.yd3;
        let sum = |keep: &dyn Fn(&Zone) -> bool| {
            let kept = self.zones.iter().filter(|z| keep(z));
            total(kept.map(|z| Ok(z.remaining))).and_then(|s| printed(s, yd3))
        };
        let mut claim = self.claim("usable_airspace", "permitted", pin)?;
        claim["permitted_yd3"] = sum(&|z| z.authorized)?;
        claim["usable_yd3"] = sum(&|z| z.stopped_by().is_empty())?;
        claim["accepting_today_yd3"] =
            sum(&|z| z.stopped_by().is_empty() && z.placement == Placement::Accepting)?;
        claim["settlement_credited_yd3"] = printed(self.period.settled, yd3)?;
        claim["permit"] = json!(self.file.permit);
        claim["not_counted"] = json!({"expansion_yd3": printed(self.expansion, yd3)?,
            "applications": self.file.expansion.iter().map(|e| &e.id).collect::<Vec<_>>(),
            "why": "not permitted yet"});
        Ok(claim)
    }

    /// The tons the usable room takes, or why this definition cannot say.
    fn tons(&self, kind: AufKind) -> CoreResult<Value> {
        let usable = self.zones.iter().filter(|z| z.stopped_by().is_empty());
        let room = total(usable.map(|z| Ok(z.remaining)))?;
        Ok(match self.period.auf(kind)?.holds(room)? {
            Some(q) => json!({"definition": kind.name(), "status": "answered",
                "assumes": "the next loads pack, are covered and settle as the last ones did",
                "st": quotient(q, Per::new()?.st)?}),
            None => json!({"definition": kind.name(), "status": "unsupported",
                "needs": ["future_cover", "future_settlement"],
                "why": "this definition leaves out cover or settlement that the remaining room will also have"}),
        })
    }

    fn zones(&self) -> CoreResult<Value> {
        let yd3 = Per::new()?.yd3;
        let rows = self.zones.iter().map(|z| {
            let stopped = z.stopped_by();
            Ok(json!({"id": z.id, "authorized": z.authorized, "construction": z.construction,
                "placement": z.placement, "cover": z.cover, "usable": stopped.is_empty(), "stopped_by": stopped,
                "remaining_yd3": printed(z.remaining, yd3)?, "settled_yd3": printed(z.settled, yd3)?,
                "settlement_credited": z.credited}))
        });
        Ok(Value::Array(rows.collect::<CoreResult<Vec<Value>>>()?))
    }
}

fn definitions() -> String {
    AufKind::ALL.map(AufKind::name).join(", ")
}

pub(crate) fn read(
    call: &Call,
    globals: &Globals,
    grant: Option<&Mandate>,
    as_of: &str,
) -> Envelope {
    let verb = call.verb.id;
    let bad = |why: String| usage(verb, as_of, why, Vec::new());
    let (Some(path), Some(pin)) = (call.flag("--survey"), call.flag("--pin")) else {
        return bad("Supply --survey FILE and its --pin sha256:…".into());
    };
    let Ok(cut) = TxTime::parse(as_of) else {
        return bad("Use a valid UTC observation time between years 0001 and 9999.".into());
    };
    let kind = match call.flag("--def").map(|d| AufKind::parse(d).ok_or(d)) {
        None => None,
        Some(Ok(kind)) => Some(kind),
        Some(Err(d)) => {
            return bad(format!(
                "--def {d:?} is none of the three definitions: {}",
                definitions()
            ));
        }
    };
    let bytes = match LOADS.required(path, pin) {
        Ok(bytes) => bytes,
        Err(RefCode::Ref253) => {
            return crate::examples::missing_release(
                verb,
                as_of,
                "Import the approved survey at --survey and retry with the original --pin.",
            );
        }
        Err(code) => {
            let mut env = Refusal::new(code, "The survey file cannot be verified against its pin.")
                .envelope(verb, as_of);
            review::remedy(
                &mut env,
                NextAction::human(
                    "Restore the original survey from its producer and check its recorded SHA-256 against --pin. Review any replacement independently before trusting a new pin.",
                ),
            );
            return env;
        }
    };
    let file = match from_strict_json::<File>(&bytes) {
        Ok(file) => file,
        Err(e) => return bad(format!("--survey {path:?} is not a {FORMAT} file ({e})")),
    };
    let report = Site::read(&file, cut).and_then(|site| {
        let mut report = json!({"kind": "report", "scope": site.file.scope, "site": site.file.site,
            "decision_grade": false,
            "period": {"from": site.file.surveys[0].flown_on, "to": site.file.surveys[1].flown_on},
            "residual_yd3": printed(site.period.residual()?, Per::new()?.yd3)?});
        if let Some(loads) = &site.custody {
            let mut claim = site.claim("mass_placed", "survey_period", pin)?;
            claim["basis"] = json!({"mass": "as_received", "unit": "ug",
                "support": "direct_whole_load", "placed_on": "[from,to)"});
            claim["knowledge"]["estimation"] = json!("recorded");
            claim["knowledge"]["availability"] = json!("reconciled_inputs");
            claim["knowledge"]["consistency"] = json!("balanced_per_load");
            loads.describe(&mut claim)?;
            report["custody"] = claim;
        }
        if verb == "airspace.auf" {
            let Some(kind) = kind else {
                return Err(CoreError::Invalid(format!(
                    "name the definition with --def: {}",
                    definitions()
                )));
            };
            report["auf"] = site.auf(kind, pin)?;
        } else {
            report["airspace"] = site.room(pin)?;
            if let Some(kind) = kind {
                report["airspace"]["holds"] = site.tons(kind)?;
            }
        }
        if call.has("--zones") {
            report["zones"] = site.zones()?;
        }
        Ok(report)
    });
    let mut outcome = match report {
        Ok(report) => {
            let mut env = envelope(verb, as_of, ExitCode::Ok, Some(report));
            let step = |words: &[&str], why: &str| {
                let mut argv = vec!["airspace"];
                argv.extend_from_slice(words);
                context_action(
                    globals,
                    &argv,
                    &[("--survey", path), ("--pin", pin), ("--as-of", as_of)],
                    why,
                )
            };
            let target = if verb == "airspace.auf" {
                "airspace.status"
            } else {
                "airspace.auf"
            };
            env.next_actions =
                if grant.is_some_and(|m| !m.allowed_verbs.iter().any(|v| v == target)) {
                    vec![NextAction::human(&format!(
                        "Ask the charter owner for {target} access to compare the companion report."
                    ))]
                } else if verb == "airspace.auf" {
                    let words = [
                        "status",
                        "--def",
                        call.flag("--def").expect("required definition"),
                        "--zones",
                    ];
                    vec![step(
                        &words,
                        "the room left, zone by zone, and the tons it takes",
                    )]
                } else {
                    AufKind::ALL
                        .map(|k| step(&["auf", "--def", k.name()], k.formula()))
                        .to_vec()
                };
            env
        }
        Err(CoreError::Refused(refusal)) => refusal.envelope(verb, as_of),
        Err(e) => bad(format!("--survey {path:?}: {e}")),
    };
    review::bind(&mut outcome, &file, call, globals, cut);
    outcome
}
