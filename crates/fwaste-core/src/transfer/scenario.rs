//! A hypothetical collection truck, one remaining intake budget, and
//! either a supplied wait, a supported stationary model or two explicit
//! readings of the same station day. Never pick a default queue model.

use super::queue::{Band, Diagnostic, Replay, SingleBay, replay, replay_recorded};
use super::{CollectionTrip, Fee, Screen, Transfer, invalid};
use crate::units::{MassUnit, SourceQuantity};
use crate::{CoreResult, Ratio, RefCode, Refusal};
use fwaste_wire::canonical::from_strict_json;
use fwaste_wire::exact::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scenario {
    basis: String,
    truck_payload: String,
    truck_usd_hour: String,
    direct_min: String,
    direct_gate: String,
    local_min: String,
    handling: String,
    trailer_payload: String,
    assumed_haul_usd_hour: Option<String>,
    round_trip_min: String,
    destination_fee: String,
    /// Remaining at this truck, after accounting for other loads.
    intake_left: String,
    queue: Queue,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Window {
    minutes: String,
    arrivals: u32,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Queue {
    Fixed {
        wait_min: String,
    },
    Stationary {
        arrivals_per_hour: String,
        mean_service_min: String,
        service_cv: String,
        peak_factor: String,
    },
    Uniform {
        bands: Vec<Window>,
        bays: u8,
        service_min: String,
    },
    Recorded {
        bands: Vec<Window>,
        bays: u8,
        service_min: String,
        arrival_minutes: Vec<String>,
    },
}

/// Two average-wait prices for the same focal truck. A disagreement
/// can change the cost ranking even at identical daily tonnage.
#[derive(Clone, Debug, Serialize)]
pub struct Day {
    pub recorded: bool,
    pub waits: Replay,
    pub fluid: Screen,
    pub events: Screen,
    pub ranking_changes: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Assessment {
    Fixed { wait_min: Ratio, screen: Screen },
    Stationary { control: Diagnostic, screen: Screen },
    Replay { day: Box<Day> },
}

fn decimal(s: &str) -> CoreResult<Ratio> {
    Ok(Ratio::from_decimal(Decimal::parse(s)?)?)
}

/// Read a bounded, strict synthetic scenario. No caller-supplied effects,
/// alternate time units, unknown terms or implicit spreading of a tape.
pub fn assess(bytes: &[u8]) -> CoreResult<Assessment> {
    if bytes.len() > 262144 {
        return Err(invalid("transfer scenario exceeds 256 KiB"));
    }
    let s: Scenario = from_strict_json(bytes)?;
    let per = MassUnit::parse(&s.basis)?;
    if !matches!(per, MassUnit::St | MassUnit::T) {
        return Err(Refusal::new(RefCode::Ref100, "transfer prices need st or t").into());
    }
    let mass = |value: &str| SourceQuantity::parse(value, per.symbol())?.custody();
    let fee = |value: &str| -> CoreResult<Fee> {
        Ok(Fee {
            usd: decimal(value)?,
            per,
        })
    };
    let truck = CollectionTrip {
        payload: mass(&s.truck_payload)?,
        usd_per_hour: decimal(&s.truck_usd_hour)?,
        direct_minutes: decimal(&s.direct_min)?,
        gate: fee(&s.direct_gate)?,
    };
    let terms = Transfer {
        local_minutes: decimal(&s.local_min)?,
        wait_minutes: Ratio::ZERO,
        handling: fee(&s.handling)?,
        destination: fee(&s.destination_fee)?,
        trailer_payload: mass(&s.trailer_payload)?,
        round_trip_minutes: decimal(&s.round_trip_min)?,
        assumed_hourly_usd: s
            .assumed_haul_usd_hour
            .as_deref()
            .map(decimal)
            .transpose()?,
        remaining_intake: mass(&s.intake_left)?,
    };
    // Enforce capacity and terms before spending time on the queue.
    terms.screen(truck)?;
    let price = |wait_minutes| {
        Transfer {
            wait_minutes,
            ..terms
        }
        .screen(truck)
    };
    let compare = |windows: Vec<Window>,
                   bays,
                   service_min: &str,
                   tape: Option<Vec<String>>|
     -> CoreResult<Assessment> {
        let bands = windows
            .into_iter()
            .map(|w| {
                Ok(Band {
                    minutes: decimal(&w.minutes)?,
                    arrivals: w.arrivals,
                })
            })
            .collect::<CoreResult<Vec<_>>>()?;
        let count: u64 = bands.iter().map(|b| u64::from(b.arrivals)).sum();
        if count > 10_000 {
            return Err(invalid("use at most 10000 trucks in a transfer scenario"));
        }
        let service = decimal(service_min)?;
        let recorded = tape.is_some();
        let waits = if let Some(values) = tape {
            let times = values
                .iter()
                .map(|s| decimal(s))
                .collect::<CoreResult<Vec<_>>>()?;
            replay_recorded(&bands, bays, service, &times)?
        } else {
            replay(&bands, bays, service)?
        };
        let fluid = price(waits.fluid.average_min)?;
        let events = price(waits.events.average_min)?;
        let sign = |s: Screen| s.comparison.transfer_advantage_usd.cmp(&Ratio::ZERO);
        Ok(Assessment::Replay {
            day: Box::new(Day {
                recorded,
                waits,
                fluid,
                events,
                ranking_changes: sign(fluid) != sign(events),
            }),
        })
    };
    match s.queue {
        Queue::Fixed { wait_min } => {
            let wait_min = decimal(&wait_min)?;
            Ok(Assessment::Fixed {
                wait_min,
                screen: price(wait_min)?,
            })
        }
        Queue::Stationary {
            arrivals_per_hour,
            mean_service_min,
            service_cv,
            peak_factor,
        } => {
            let model = SingleBay {
                arrivals_per_hour: decimal(&arrivals_per_hour)?,
                mean_service_min: decimal(&mean_service_min)?,
                service_cv: decimal(&service_cv)?,
                peak_factor: decimal(&peak_factor)?,
            };
            let wait = model.stationary_wait_min()?;
            Ok(Assessment::Stationary {
                control: model.diagnostic()?,
                screen: price(wait)?,
            })
        }
        Queue::Uniform {
            bands,
            bays,
            service_min,
        } => compare(bands, bays, &service_min, None),
        Queue::Recorded {
            bands,
            bays,
            service_min,
            arrival_minutes,
        } => compare(bands, bays, &service_min, Some(arrival_minutes)),
    }
}
