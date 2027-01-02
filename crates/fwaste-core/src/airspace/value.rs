//! Price a finite delivery schedule twice, with and without the offer.
//!
//! This is a conditional calculation (ADR-AIR-08), not a shadow price.
//! The same volume definition must be used for the stock, the incoming
//! streams and the contribution per cy. No expansion, deferred deliveries,
//! or terminal value is inferred. All payments are at reporting year end.

use super::Span;
use crate::ids::{CurveId, RefId};
use crate::money::{Ccy, DiscountCurve, Money, PriceBasis, PriceLevel, PvMoney};
use crate::time::Date;
use crate::{CoreError, CoreResult, Ratio, RefCode, Refusal, Rounding};

/// The contribution of the existing stream already nets variable cost and
/// closure/post-closure accruals. The other three are display bases only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValuePerCy {
    Contribution(Ratio),
    GrossGate(Ratio),
    Book(Ratio),
    Depletion(Ratio),
}

impl ValuePerCy {
    pub fn decision_input(self) -> CoreResult<Ratio> {
        match self {
            Self::Contribution(value) => Ok(value),
            Self::GrossGate(_) => Err(Refusal::new(
                RefCode::Ref122,
                "a gross gate price cannot displace a contribution",
            )
            .into()),
            Self::Book(_) | Self::Depletion(_) => Err(Refusal::new(
                RefCode::Ref171,
                "a sunk accounting average cannot price the next cubic yard",
            )
            .into()),
        }
    }
}

/// Real external USD on one reporting basis. Accrual is the combined
/// incremental closure and post-closure cost excluded from operating cost.
#[derive(Debug, Clone, Copy)]
pub struct Offer {
    pub price_per_st: Ratio,
    pub variable_per_st: Ratio,
    pub accrual_per_cy: Ratio,
    pub st_per_cy: Ratio,
}

impl Offer {
    pub fn contribution_per_cy(self) -> CoreResult<Ratio> {
        if self.st_per_cy <= Ratio::ZERO {
            return Err(CoreError::Invalid("offer requires positive st/cy".into()));
        }
        if self.variable_per_st.is_negative() || self.accrual_per_cy.is_negative() {
            return Err(CoreError::Invalid("negative cost or accrual".into()));
        }
        Ok(self
            .price_per_st
            .checked_sub(self.variable_per_st)?
            .checked_mul(self.st_per_cy)?
            .checked_sub(self.accrual_per_cy)?)
    }
}

/// Exactly one constraint is tested. An annual gate allowance resets and
/// cannot be banked. A lifetime stock never resets.
#[derive(Debug, Clone, Copy)]
pub enum Capacity {
    Lifetime { remaining_cy: Ratio },
    Contemporaneous { limit_cy: Ratio },
}

#[derive(Debug, Clone, Copy)]
pub struct Demand {
    pub incumbent_cy: Ratio,
    pub offer_st: Ratio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Year {
    pub baseline_cy: Ratio,
    pub retained_cy: Ratio,
    pub offer_cy: Ratio,
    pub displaced_cy: Ratio,
    pub remaining_cy: Ratio,
    pub offer_usd: Ratio,
    pub displaced_usd: Ratio,
}

impl Capacity {
    /// Incumbent volume is interruptible. The new offer has priority in
    /// its delivery year, never earlier. If any promised delivery cannot
    /// be placed in full, there is no price for a truncated contract.
    pub fn compare(
        self,
        request: &RefId,
        offer: Offer,
        incumbent: ValuePerCy,
        orders: &[Demand],
    ) -> CoreResult<Vec<Year>> {
        let accepted = offer.contribution_per_cy()?;
        let displaced = incumbent.decision_input()?;
        let room = match self {
            Self::Lifetime { remaining_cy } => remaining_cy,
            Self::Contemporaneous { limit_cy } => limit_cy,
        };
        if room.is_negative() || orders.is_empty() {
            return Err(CoreError::Invalid(
                "negative capacity or empty schedule".into(),
            ));
        }
        let (mut before, mut after) = (room, room);
        let mut years = Vec::with_capacity(orders.len());
        for (i, demand) in orders.iter().enumerate() {
            if demand.offer_st.is_negative() || demand.incumbent_cy.is_negative() {
                return Err(CoreError::Invalid(format!(
                    "negative demand in year {}",
                    i + 1
                )));
            }
            if let Self::Contemporaneous { .. } = self {
                (before, after) = (room, room);
            }
            let offer_cy = demand.offer_st.checked_div(offer.st_per_cy)?;
            if offer_cy > after {
                return Err(Refusal::new(
                    RefCode::Ref302,
                    format!(
                        "year {} needs {offer_cy} cy for the offer but has {after} cy",
                        i + 1
                    ),
                )
                .with_arg("<req>", request.as_str())
                .into());
            }
            let baseline_cy = before.min(demand.incumbent_cy);
            before = before.checked_sub(baseline_cy)?;
            after = after.checked_sub(offer_cy)?;
            let retained_cy = after.min(demand.incumbent_cy);
            after = after.checked_sub(retained_cy)?;
            let displaced_cy = baseline_cy.checked_sub(retained_cy)?;
            years.push(Year {
                baseline_cy,
                retained_cy,
                offer_cy,
                displaced_cy,
                remaining_cy: after,
                offer_usd: offer_cy.checked_mul(accepted)?,
                displaced_usd: displaced_cy.checked_mul(displaced)?,
            });
        }
        // Without exhaustion, a delivery could displace a payment outside
        // the supplied horizon. Do not quietly value the residual at zero.
        if matches!(self, Self::Lifetime { .. }) && !before.is_zero() {
            return Err(CoreError::Invalid(format!(
                "baseline has {before} cy left. Extend the lifetime schedule through exhaustion"
            )));
        }
        Ok(years)
    }
}

/// A constant annual effective real USD rate, with reporting years
/// measured forward from the valuation date. The rate is part of the id.
#[derive(Debug, Clone)]
pub struct AnnualCurve {
    curve: DiscountCurve,
    valued_at: Date,
    growth: Ratio,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresentValue {
    pub lower: PvMoney,
    pub upper: PvMoney,
    pub exact_usd: Option<Ratio>,
}

impl PresentValue {
    pub fn usd(&self) -> CoreResult<Span> {
        if let Some(value) = self.exact_usd {
            return Span::new(value, value);
        }
        Span::new(
            Ratio::new(self.lower.amount.micros, 1_000_000)?,
            Ratio::new(self.upper.amount.micros, 1_000_000)?,
        )
    }
}

#[derive(Debug, Clone)]
pub struct Comparison {
    pub offer: PresentValue,
    pub displaced: PresentValue,
    pub net: PresentValue,
}

impl AnnualCurve {
    pub fn real_usd(valued_at: Date, rate: Ratio) -> CoreResult<Self> {
        if rate.is_negative() {
            return Err(CoreError::Invalid("negative annual rate".into()));
        }
        let base_year = valued_at.year() as u16;
        let curve = DiscountCurve {
            id: CurveId::new(&format!(
                "real.usd.annual.{base_year}.{}.{}",
                rate.num(),
                rate.den()
            ))?,
            level: PriceLevel::Real { base_year },
        };
        Ok(Self {
            curve,
            valued_at,
            growth: Ratio::ONE.checked_add(rate)?,
        })
    }

    /// Preserve an exact rational whenever the backwards recurrence fits.
    /// The independent forward valuation also covers very long horizons.
    /// Direct rounding outwards at each factor, payment and micro-USD sum.
    pub fn present(&self, payments: &[Ratio]) -> CoreResult<PresentValue> {
        let zero = Money {
            micros: 0,
            ccy: Ccy::new("USD")?,
            level: self.curve.level,
            price_basis: Some(PriceBasis::NetOfIntercompany),
            acct_basis: None,
        };
        let initial = PvMoney {
            amount: zero,
            valued_at: self.valued_at,
            curve: self.curve.id.clone(),
        };
        let mut lower = initial.clone();
        let mut upper = initial.clone();
        let mut factor = Span::new(Ratio::ONE, Ratio::ONE)?;
        let step = |x: Ratio, round| {
            Ratio::from_decimal(x.checked_div(self.growth)?.to_decimal(18, round)?)
        };
        for &payment in payments {
            factor = Span::new(
                step(factor.lo(), Rounding::Floor)?,
                step(factor.hi(), Rounding::Ceiling)?,
            )?;
            let endpoint = |bound: Ratio, round| -> CoreResult<PvMoney> {
                // A strictly positive discount factor can have a zero
                // lower bound after outward rounding on a long horizon.
                if bound.is_zero() {
                    return Ok(initial.clone());
                }
                let amount = Money {
                    micros: payment.to_decimal(6, round)?.mantissa(),
                    ..zero
                };
                amount.discount(self.valued_at, &self.curve, bound, round)
            };
            let (lo, hi) = if payment.is_negative() {
                (factor.hi(), factor.lo())
            } else {
                (factor.lo(), factor.hi())
            };
            lower = lower.checked_add(&endpoint(lo, Rounding::Floor)?)?;
            upper = upper.checked_add(&endpoint(hi, Rounding::Ceiling)?)?;
        }
        let mut pv = PresentValue {
            lower,
            upper,
            exact_usd: None,
        };
        // The only possible failure is i128 overflow: growth is >= 1.
        let exact = payments.iter().rev().try_fold(Ratio::ZERO, |acc, &x| {
            acc.checked_add(x)?.checked_div(self.growth)
        });
        if let Ok(amount) = exact {
            if !pv.usd()?.contains(amount) {
                return Err(CoreError::Invalid(
                    "discounted bounds exclude the exact sum".into(),
                ));
            }
            pv.exact_usd = Some(amount);
        }
        Ok(pv)
    }

    pub fn value(&self, years: &[Year]) -> CoreResult<Comparison> {
        let mut incoming = Vec::with_capacity(years.len());
        let mut displaced = Vec::with_capacity(years.len());
        let mut net = Vec::with_capacity(years.len());
        for row in years {
            incoming.push(row.offer_usd);
            displaced.push(row.displaced_usd);
            // Subtract before discounting and rounding, even for a loss.
            net.push(row.offer_usd.checked_sub(row.displaced_usd)?);
        }
        Ok(Comparison {
            offer: self.present(&incoming)?,
            displaced: self.present(&displaced)?,
            net: self.present(&net)?,
        })
    }
}
