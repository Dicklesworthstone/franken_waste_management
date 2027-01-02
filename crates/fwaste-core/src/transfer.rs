//! Exact direct haul versus transfer screens (E118 and §20). Amounts are
//! scenario costs in USD per declared mass unit. A recovered minute is
//! not a cash saving. These comparisons authorize neither trips nor loads.

use crate::units::{CustodyMass, MassUnit};
use crate::{CoreError, CoreResult, Ratio, RefCode, Refusal};
use serde::Serialize;

pub mod queue;
mod scenario;
pub use scenario::{Assessment, Day, assess};

fn invalid(message: &str) -> CoreError {
    CoreError::Invalid(message.into())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Fee {
    pub usd: Ratio,
    pub per: MassUnit,
}

impl Fee {
    fn check(self, unit: MassUnit) -> CoreResult<Ratio> {
        if self.per != unit || !matches!(unit, MassUnit::St | MassUnit::T) {
            return Err(Refusal::new(
                RefCode::Ref100,
                "state all gate, handling and destination fees on the same st or t basis",
            )
            .into());
        }
        if self.usd.is_negative() {
            return Err(invalid("this screen needs nonnegative fees"));
        }
        Ok(self.usd)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CollectionTrip {
    pub payload: CustodyMass,
    pub usd_per_hour: Ratio,
    pub direct_minutes: Ratio,
    pub gate: Fee,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub struct Comparison {
    pub per: MassUnit,
    pub direct_usd: Ratio,
    pub transfer_usd: Ratio,
    /// Positive if transfer is cheaper.
    pub transfer_advantage_usd: Ratio,
    /// At the supplied direct round trip, conditional on the alternative.
    pub limit_gate_usd: Ratio,
    /// At the supplied gate fee. A negative answer means the equality is
    /// outside the nonnegative time domain, not a zero-minute break-even.
    pub break_even_minutes: Ratio,
}

impl CollectionTrip {
    fn minute_cost(self) -> CoreResult<Ratio> {
        if self.payload <= CustodyMass::ZERO
            || self.usd_per_hour <= Ratio::ZERO
            || self.direct_minutes.is_negative()
        {
            return Err(invalid(
                "expected positive hourly cost and payload, nonnegative trip time",
            ));
        }
        Ok(self
            .usd_per_hour
            .checked_div(Ratio::int(60)?)?
            .checked_div(self.payload.in_unit(self.gate.per)?)?)
    }

    /// KA-49 uses a stated, available alternative. With no such path the
    /// gate has no limit from this comparison.
    pub fn against(self, available: Option<Fee>) -> CoreResult<Comparison> {
        let per = self.gate.per;
        let gate = self.gate.check(per)?;
        let minute = self.minute_cost()?;
        let transfer_usd = available
            .ok_or_else(|| {
                Refusal::new(
                    RefCode::Ref154,
                    "no available alternative with a price and stated terms",
                )
            })?
            .check(per)?;
        let trip = minute.checked_mul(self.direct_minutes)?;
        let direct_usd = trip.checked_add(gate)?;
        Ok(Comparison {
            per,
            direct_usd,
            transfer_usd,
            transfer_advantage_usd: direct_usd.checked_sub(transfer_usd)?,
            limit_gate_usd: transfer_usd.checked_sub(trip)?,
            break_even_minutes: transfer_usd.checked_sub(gate)?.checked_div(minute)?,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Transfer {
    /// Local travel and tipping, excluding the wait.
    pub local_minutes: Ratio,
    pub wait_minutes: Ratio,
    pub handling: Fee,
    pub destination: Fee,
    pub trailer_payload: CustodyMass,
    pub round_trip_minutes: Ratio,
    /// Illustrative hourly terms only, assuming no minimum or other
    /// commitments. A missing rate cannot stand in for free line haul.
    pub assumed_hourly_usd: Option<Ratio>,
    pub remaining_intake: CustodyMass,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Screen {
    pub comparison: Comparison,
    pub local_usd: Ratio,
    pub wait_usd: Ratio,
    pub line_haul_usd: Ratio,
    /// One collection trip, before the fixed-day and overtime checks.
    pub collection_minutes_freed: Ratio,
}

impl Transfer {
    pub fn screen(self, truck: CollectionTrip) -> CoreResult<Screen> {
        let per = truck.gate.per;
        let handling = self.handling.check(per)?;
        let destination = self.destination.check(per)?;
        let minute = truck.minute_cost()?;
        if self.trailer_payload <= CustodyMass::ZERO
            || self.round_trip_minutes.is_negative()
            || self.local_minutes.is_negative()
            || self.wait_minutes.is_negative()
            || self.remaining_intake < CustodyMass::ZERO
        {
            return Err(invalid(
                "expected positive trailer payload, nonnegative minutes and remaining intake",
            ));
        }
        if truck.payload > self.remaining_intake {
            return Err(Refusal::new(
                RefCode::Ref845,
                "the load exceeds the remaining daily transfer intake",
            )
            .into());
        }
        let hourly = self
            .assumed_hourly_usd
            .ok_or_else(|| Refusal::new(RefCode::Ref154, "missing illustrative long-haul terms"))?;
        if hourly.is_negative() {
            return Err(invalid("negative line-haul hourly cost"));
        }
        let line_haul_usd = hourly
            .checked_mul(self.round_trip_minutes)?
            .checked_div(Ratio::int(60)?)?
            .checked_div(self.trailer_payload.in_unit(per)?)?;
        let local_usd = minute.checked_mul(self.local_minutes)?;
        let wait_usd = minute.checked_mul(self.wait_minutes)?;
        let usd = local_usd
            .checked_add(wait_usd)?
            .checked_add(handling)?
            .checked_add(line_haul_usd)?
            .checked_add(destination)?;
        Ok(Screen {
            comparison: truck.against(Some(Fee { usd, per }))?,
            local_usd,
            wait_usd,
            line_haul_usd,
            collection_minutes_freed: truck
                .direct_minutes
                .checked_sub(self.local_minutes)?
                .checked_sub(self.wait_minutes)?,
        })
    }
}
