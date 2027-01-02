//! Time of day matters (ADR-XFER-02). Compare a fluid approximation
//! with a finite number of identical bays on the same synthetic tape.
//! No floor blocking or outbound trailer delays are inferred.

use super::invalid;
use crate::{CoreResult, Ratio, RefCode, Refusal};
use serde::Serialize;
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug)]
pub struct SingleBay {
    pub arrivals_per_hour: Ratio,
    pub mean_service_min: Ratio,
    pub service_cv: Ratio,
    /// Peak hourly arrivals divided by the mean, at least one.
    pub peak_factor: Ratio,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Diagnostic {
    pub utilization: Ratio,
    pub second_moment_min2: Ratio,
    pub formula_wait_min: Ratio,
}

fn out_of_domain() -> Refusal {
    Refusal::new(
        RefCode::Ref152,
        "stationary queue needs utilization below 0.85 and hourly peak factor below 1.2",
    )
}

impl SingleBay {
    fn utilization(self) -> CoreResult<Ratio> {
        if self.arrivals_per_hour.is_negative()
            || self.mean_service_min <= Ratio::ZERO
            || self.service_cv.is_negative()
            || self.peak_factor < Ratio::ONE
        {
            return Err(invalid(
                "invalid arrival rate, service time, variation or peak factor",
            ));
        }
        Ok(self
            .arrivals_per_hour
            .checked_mul(self.mean_service_min)?
            .checked_div(Ratio::int(60)?)?)
    }

    /// D.17, for comparison only. KA-29 deliberately includes a stable
    /// formula outside the narrower support for using it in a decision.
    pub fn diagnostic(self) -> CoreResult<Diagnostic> {
        let utilization = self.utilization()?;
        if utilization >= Ratio::ONE {
            return Err(out_of_domain().into());
        }
        let second_moment_min2 = self
            .mean_service_min
            .checked_mul(self.mean_service_min)?
            .checked_mul(Ratio::ONE.checked_add(self.service_cv.checked_mul(self.service_cv)?)?)?;
        let formula_wait_min = self
            .arrivals_per_hour
            .checked_mul(second_moment_min2)?
            .checked_div(Ratio::int(120)?.checked_mul(Ratio::ONE.checked_sub(utilization)?)?)?;
        Ok(Diagnostic {
            utilization,
            second_moment_min2,
            formula_wait_min,
        })
    }

    pub fn stationary_wait_min(self) -> CoreResult<Ratio> {
        if self.utilization()? >= Ratio::new(17, 20)? || self.peak_factor >= Ratio::new(6, 5)? {
            return Err(out_of_domain().into());
        }
        Ok(self.diagnostic()?.formula_wait_min)
    }
}

/// The fluid model spreads this count uniformly over the band.
/// Adjacent bands share an edge which belongs to the later band.
#[derive(Clone, Copy, Debug)]
pub struct Band {
    pub minutes: Ratio,
    pub arrivals: u32,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub struct Delays {
    pub total_truck_min: Ratio,
    pub average_min: Ratio,
    pub maximum_min: Ratio,
    /// Minutes to finish the last service beyond the tape, zero if empty.
    pub drain_min: Ratio,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Replay {
    pub arrivals: Ratio,
    pub minutes: Ratio,
    pub bays: u8,
    pub service_min: Ratio,
    pub mean_per_hour: Ratio,
    /// Largest truck count in any half-open hour of the event tape,
    /// divided by mean hourly arrivals. Shorter tapes have no full hour.
    pub peak_factor: Option<Ratio>,
    pub fluid: Delays,
    pub events: Delays,
}

impl Replay {
    /// Value of vehicle time alone. No cash conversion without a
    /// resource-release witness. The two tapes must serve the same count.
    pub fn gross_time_usd(
        self,
        staggered: Self,
        usd_per_hour: Ratio,
        days: Ratio,
    ) -> CoreResult<Ratio> {
        if self.arrivals != staggered.arrivals
            || self.minutes != staggered.minutes
            || self.bays != staggered.bays
            || self.service_min != staggered.service_min
            || usd_per_hour.is_negative()
            || days.is_negative()
            || !days.is_integer()
        {
            return Err(invalid(
                "compare the same station, duration and truck count at nonnegative rates over whole days",
            ));
        }
        Ok(self
            .fluid
            .total_truck_min
            .checked_sub(staggered.fluid.total_truck_min)?
            .checked_mul(usd_per_hour)?
            .checked_mul(days)?
            .checked_div(Ratio::int(60)?)?)
    }
}

/// Unfinished service time per bay. The delay is linear while busy and
/// zero after the queue drains. Integrate it against *arrivals*, not time.
fn advance(
    wait: Ratio,
    duration: Ratio,
    arrivals: Ratio,
    per_truck: Ratio,
) -> CoreResult<(Ratio, Ratio)> {
    let end = wait
        .checked_add(arrivals.checked_mul(per_truck)?)?
        .checked_sub(duration)?;
    let remaining = end.max(Ratio::ZERO);
    let fraction_busy = if end.is_negative() {
        wait.checked_div(wait.checked_sub(end)?)?
    } else {
        Ratio::ONE
    };
    let total = wait
        .checked_add(remaining)?
        .checked_mul(fraction_busy)?
        .checked_mul(arrivals)?
        .checked_div(Ratio::int(2)?)?;
    Ok((remaining, total))
}

/// First-come, first-served with fixed service time and identical bays.
/// The first free bay cycles in order even for ties. This is a comparator
/// for the illustrative screen, not a station design or a default model.
pub fn replay(bands: &[Band], bays: u8, service_min: Ratio) -> CoreResult<Replay> {
    compare(bands, bays, service_min, None)
}

/// Replay a time-ordered arrival tape, in minutes from the beginning of
/// the first band. Equal times retain their input order. Reconcile against
/// the declared band counts so both models actually see the same trucks.
pub fn replay_recorded(
    bands: &[Band],
    bays: u8,
    service_min: Ratio,
    arrival_minutes: &[Ratio],
) -> CoreResult<Replay> {
    compare(bands, bays, service_min, Some(arrival_minutes))
}

fn compare(
    bands: &[Band],
    bays: u8,
    service_min: Ratio,
    tape: Option<&[Ratio]>,
) -> CoreResult<Replay> {
    if bays == 0 || service_min <= Ratio::ZERO {
        return Err(invalid(
            "expected a positive service time and at least one bay",
        ));
    }
    let per_truck = service_min.checked_div(Ratio::int(i128::from(bays))?)?;
    let mut free = vec![Ratio::ZERO; usize::from(bays)];
    let mut count = 0_usize;
    let mut clock = Ratio::ZERO;
    let hour = Ratio::int(60)?;
    let mut recent = VecDeque::<Ratio>::new();
    let mut peak = 0;
    let mut wait = Ratio::ZERO;
    let mut fluid_sum = Ratio::ZERO;
    let mut fluid_max = Ratio::ZERO;
    let mut event_sum = Ratio::ZERO;
    let mut event_max = Ratio::ZERO;
    for band in bands {
        if band.minutes <= Ratio::ZERO || band.arrivals as usize > 1_000_000 - count {
            return Err(invalid(
                "use positive-length bands with at most one million arrivals in total",
            ));
        }
        let n = Ratio::int(i128::from(band.arrivals))?;
        let until = clock.checked_add(band.minutes)?;
        let (end, total) = advance(wait, band.minutes, n, per_truck)?;
        if band.arrivals > 0 {
            fluid_max = fluid_max.max(wait).max(end);
            let times = if let Some(arrivals) = tape {
                let slice = arrivals
                    .get(count..count + band.arrivals as usize)
                    .ok_or_else(|| invalid("missing arrival times"))?;
                if !slice.is_sorted() || slice[0] < clock || slice[slice.len() - 1] >= until {
                    return Err(invalid(
                        "arrival times must be ordered and inside the declared band",
                    ));
                }
                Some(slice)
            } else {
                None
            };
            for i in 0..band.arrivals {
                let at = if let Some(times) = times {
                    times[i as usize]
                } else {
                    // Synthetic, equally spaced from the left edge.
                    clock.checked_add(
                        band.minutes
                            .checked_mul(Ratio::new(i128::from(i), i128::from(band.arrivals))?)?,
                    )?
                };
                let cutoff = at.checked_sub(hour)?;
                while recent.front().is_some_and(|&time| time <= cutoff) {
                    recent.pop_front();
                }
                recent.push_back(at);
                peak = peak.max(recent.len());
                let bay = count % free.len();
                let start = free[bay].max(at);
                let delay = start.checked_sub(at)?;
                event_sum = event_sum.checked_add(delay)?;
                event_max = event_max.max(delay);
                free[bay] = start.checked_add(service_min)?;
                count += 1;
            }
        }
        fluid_sum = fluid_sum.checked_add(total)?;
        wait = end;
        clock = until;
    }
    if tape.is_some_and(|times| times.len() != count) {
        return Err(invalid("more arrival times than declared arrivals"));
    }
    if count == 0 {
        return Err(invalid("mean wait is undefined without arrivals"));
    }
    let arrivals = Ratio::int(count as i128)?;
    let mean_per_hour = arrivals.checked_mul(hour)?.checked_div(clock)?;
    let finish = free.into_iter().fold(clock, Ratio::max);
    Ok(Replay {
        arrivals,
        minutes: clock,
        bays,
        service_min,
        mean_per_hour,
        peak_factor: if clock >= hour {
            Some(Ratio::int(peak as i128)?.checked_div(mean_per_hour)?)
        } else {
            None
        },
        fluid: Delays {
            total_truck_min: fluid_sum,
            average_min: fluid_sum.checked_div(arrivals)?,
            maximum_min: fluid_max,
            drain_min: wait,
        },
        events: Delays {
            total_truck_min: event_sum,
            average_min: event_sum.checked_div(arrivals)?,
            maximum_min: event_max,
            drain_min: finish.checked_sub(clock)?,
        },
    })
}
