//! One-period, one-demand disposal LP (KA-WST-86, D.5).
//!
//! Minimize Σ cᵢ xᵢ, with Σ xᵢ = demand and 0 ≤ xᵢ ≤ limitᵢ.
//! Site capacity K enters as K times the placed density in st/cy.
//! Separate duals price the transfer and rival constraints in USD/st.
//! This continuous allocation says nothing about adding a cell or truck.

use super::Span;
use crate::{CoreError, CoreResult, Ratio};
use serde::Serialize;

/// In each array the order is own site, transfer to long haul, rival.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Network {
    pub demand_st: Ratio,
    pub own_st_per_cy: Ratio,
    pub transfer_limit_st: Ratio,
    pub rival_limit_st: Ratio,
    pub cost_per_st: [Ratio; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Witness {
    pub placed_st: [Ratio; 3],
    pub cost_usd: Ratio,
    pub demand_price_per_st: Ratio,
    pub scarcity_per_st: [Ratio; 3],
}

/// Optimal marginal prices for own capacity. An absent upper bound means
/// all outlets are exhausted, not that another yard has infinite value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Prices {
    pub witness: Witness,
    /// Minimum demand price is in the witness. For every μ through
    /// this upper bound use max(0, μ − cᵢ) on each positive-capacity
    /// path. A closed path permits any larger multiplier.
    pub max_demand_price_per_st: Option<Ratio>,
    pub min_per_cy: Ratio,
    pub max_per_cy: Option<Ratio>,
    /// v(K ± 1) − v(K), absent when that perturbation is infeasible.
    pub minus_one_usd: Option<Ratio>,
    pub plus_one_usd: Option<Ratio>,
}

fn invalid(message: &str) -> CoreError {
    CoreError::Invalid(message.into())
}

fn product(a: [Ratio; 3], b: [Ratio; 3]) -> CoreResult<Ratio> {
    let mut sum = Ratio::ZERO;
    for (x, y) in a.into_iter().zip(b) {
        sum = sum.checked_add(x.checked_mul(y)?)?;
    }
    Ok(sum)
}

impl Network {
    pub fn dual_usd(self, own_cy: Ratio, w: &Witness) -> CoreResult<Ratio> {
        Ok(self
            .demand_st
            .checked_mul(w.demand_price_per_st)?
            .checked_sub(product(self.limits(own_cy)?, w.scarcity_per_st)?)?)
    }

    fn limits(self, own_cy: Ratio) -> CoreResult<[Ratio; 3]> {
        if self.demand_st <= Ratio::ZERO || self.own_st_per_cy <= Ratio::ZERO {
            return Err(invalid("demand and placed st/cy must be positive"));
        }
        if own_cy.is_negative()
            || self.transfer_limit_st.is_negative()
            || self.rival_limit_st.is_negative()
        {
            return Err(invalid("path capacity cannot be negative"));
        }
        Ok([
            own_cy.checked_mul(self.own_st_per_cy)?,
            self.transfer_limit_st,
            self.rival_limit_st,
        ])
    }

    /// Check a candidate without trusting the allocator, a reported
    /// objective, the ordering of prices or the choice of dual.
    pub fn verify(self, own_cy: Ratio, w: &Witness) -> CoreResult<()> {
        let limits = self.limits(own_cy)?;
        let mut demand = Ratio::ZERO;
        for (i, &limit) in limits.iter().enumerate() {
            let x = w.placed_st[i];
            let lambda = w.scarcity_per_st[i];
            let reduced = self.cost_per_st[i]
                .checked_add(lambda)?
                .checked_sub(w.demand_price_per_st)?;
            if x.is_negative() || x > limit {
                return Err(invalid("flow outside the feasible interval"));
            }
            if lambda.is_negative() || reduced.is_negative() {
                return Err(invalid("inadmissible dual or reduced cost"));
            }
            if (!x.is_zero() && !reduced.is_zero()) || (x < limit && !lambda.is_zero()) {
                return Err(invalid("complementary slackness failed"));
            }
            demand = demand.checked_add(x)?;
        }
        let primal = product(self.cost_per_st, w.placed_st)?;
        let dual = self.dual_usd(own_cy, w)?;
        if demand != self.demand_st || primal != w.cost_usd || primal != dual {
            return Err(invalid("demand, cost or primal-dual gap disagrees"));
        }
        Ok(())
    }

    /// The demand dual μ is at least every used price and at most
    /// every price with spare capacity. Any value in that interval
    /// gives an optimum with λᵢ = max(μ − cᵢ, 0). The upper bound is
    /// absent when no capacity is spare.
    fn allocate(self, own_cy: Ratio) -> CoreResult<Option<(Witness, Option<Ratio>)>> {
        let limits = self.limits(own_cy)?;
        let mut order = [0, 1, 2];
        order.sort_by_key(|&i| self.cost_per_st[i]);
        let mut left = self.demand_st;
        let mut placed_st = [Ratio::ZERO; 3];
        let mut lower = None;
        let mut upper = None;
        for i in order {
            let tons = left.min(limits[i]);
            placed_st[i] = tons;
            left = left.checked_sub(tons)?;
            if !tons.is_zero() {
                lower = Some(self.cost_per_st[i]);
            }
            if tons < limits[i] && upper.is_none() {
                upper = Some(self.cost_per_st[i]);
            }
        }
        if !left.is_zero() {
            return Ok(None);
        }
        let price = lower.ok_or_else(|| invalid("no outlet for positive demand"))?;
        let mut scarcity = [Ratio::ZERO; 3];
        for (dual, cost) in scarcity.iter_mut().zip(self.cost_per_st) {
            *dual = price.checked_sub(cost)?.max(Ratio::ZERO);
        }
        let witness = Witness {
            placed_st,
            cost_usd: product(self.cost_per_st, placed_st)?,
            demand_price_per_st: price,
            scarcity_per_st: scarcity,
        };
        self.verify(own_cy, &witness)?;
        Ok(Some((witness, upper)))
    }

    /// Solve again for both perturbations. A unit step may cross a
    /// breakpoint even when the current marginal price is unique.
    pub fn prices(self, own_cy: Ratio) -> CoreResult<Option<Prices>> {
        let Some((witness, upper)) = self.allocate(own_cy)? else {
            return Ok(None);
        };
        let min_per_cy = witness.scarcity_per_st[0].checked_mul(self.own_st_per_cy)?;
        // A zero-capacity path has an unrestricted upward multiplier
        // even if μ itself is pinned by a different, partially used path.
        let max_per_cy = if own_cy.is_zero() {
            None
        } else {
            upper
                .map(|price| {
                    price
                        .checked_sub(self.cost_per_st[0])?
                        .max(Ratio::ZERO)
                        .checked_mul(self.own_st_per_cy)
                })
                .transpose()?
        };
        let delta = |k: Ratio| -> CoreResult<Option<Ratio>> {
            if k.is_negative() {
                return Ok(None);
            }
            self.allocate(k)?
                .map(|(other, _)| {
                    other
                        .cost_usd
                        .checked_sub(witness.cost_usd)
                        .map_err(CoreError::from)
                })
                .transpose()
        };
        Ok(Some(Prices {
            witness,
            max_demand_price_per_st: upper,
            min_per_cy,
            max_per_cy,
            minus_one_usd: delta(own_cy.checked_sub(Ratio::ONE)?)?,
            plus_one_usd: delta(own_cy.checked_add(Ratio::ONE)?)?,
        }))
    }

    /// Value lost by giving up a finite block, conditional on the
    /// incumbent having a feasible allocation at both endpoints.
    pub fn displaced_usd(self, stock: Span) -> CoreResult<Option<Ratio>> {
        let Some((less, _)) = self.allocate(stock.lo())? else {
            return Ok(None);
        };
        let Some((more, _)) = self.allocate(stock.hi())? else {
            return Ok(None);
        };
        Ok(Some(less.cost_usd.checked_sub(more.cost_usd)?))
    }
}
