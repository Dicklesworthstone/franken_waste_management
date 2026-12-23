//! M0 accepts a private, already-valued joint table. Allocations explain a supplied
//! value. They cannot set that value, add a flow charge or establish certification.
use super::invalid;
use crate::SealerError;
use crate::seeds::{SeedBlock, check_family, check_request};
use fwaste_core::ids::CurveId;
use fwaste_core::money::{Ccy, Money, ObjectiveConvention, PriceLevel, PvMoney, ValueBoundary};
use fwaste_core::time::Date;
use fwaste_wire::exact::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Boundary {
    Enterprise,
    Equity,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Level {
    Nominal {},
    Real { base_year: u16 },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Convention {
    currency: String,
    level: Level,
    price_date: Date,
    valued_at: Date,
    boundary: Boundary,
    curve: CurveId,
}

impl Convention {
    fn checked(&self) -> Result<ObjectiveConvention, SealerError> {
        Ok(ObjectiveConvention {
            ccy: Ccy::new(&self.currency).map_err(|_| invalid("invalid currency"))?,
            level: match self.level {
                Level::Nominal {} => PriceLevel::Nominal,
                Level::Real { base_year } if (1..=9999).contains(&base_year) => {
                    PriceLevel::Real { base_year }
                }
                Level::Real { .. } => return Err(invalid("invalid real base year")),
            },
            price_date: self.price_date,
            valued_at: self.valued_at,
            boundary: match self.boundary {
                Boundary::Enterprise => ValueBoundary::Enterprise,
                Boundary::Equity => ValueBoundary::Equity,
            },
            curve: self.curve.clone(),
        })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Allocation {
    airspace: Decimal,
    book: Decimal,
    fleet: Decimal,
    liability_tail: Decimal,
    other: Decimal,
    interaction: Decimal,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    state: String,
    belief: String,
    joint_micros: Decimal,
    allocation_micros: Allocation,
}

fn amount(objective: &ObjectiveConvention, value: Decimal) -> Result<PvMoney, SealerError> {
    if value.scale() != 0 {
        return Err(invalid("supply whole micro-units as decimal strings"));
    }
    Ok(PvMoney {
        amount: Money {
            micros: value.mantissa(),
            ccy: objective.ccy,
            level: objective.level,
            price_basis: None,
            acct_basis: None,
        },
        curve: objective.curve.clone(),
        valued_at: objective.valued_at,
    })
}

impl Row {
    fn key(&self) -> (&str, &str) {
        (&self.state, &self.belief)
    }

    fn check(&self, convention: &ObjectiveConvention) -> Result<(), SealerError> {
        for d in [&self.state, &self.belief] {
            check_request(d).map_err(|_| invalid("invalid state or belief digest"))?;
        }
        let joint = amount(convention, self.joint_micros)?;
        let a = &self.allocation_micros;
        let mut sum = amount(convention, a.airspace)?;
        for component in [a.book, a.fleet, a.liability_tail, a.other, a.interaction] {
            sum = sum
                .checked_add(&amount(convention, component)?)
                .map_err(|_| invalid("allocation sum outside the money range"))?;
        }
        if sum != joint {
            return Err(invalid(
                "allocations including interaction must reconcile to the joint value",
            ));
        }
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Table {
    format: String,
    pub(super) block: SeedBlock,
    reference_environment: String,
    evaluator: String,
    objective: Convention,
    rows: Vec<Row>,
}

impl Table {
    pub(super) fn check(&mut self) -> Result<(), SealerError> {
        if self.format != "fwaste.terminal_marks.v1" || self.rows.is_empty() {
            return Err(invalid("provide a nonempty fwaste.terminal_marks.v1 table"));
        }
        check_family(&self.block.family).map_err(|_| invalid("invalid block family"))?;
        for d in [
            &self.block.request,
            &self.block.commitment,
            &self.reference_environment,
            &self.evaluator,
        ] {
            check_request(d).map_err(|_| invalid("invalid block or evaluator identity"))?;
        }
        let convention = self.objective.checked()?;
        self.rows.sort_unstable_by(|a, b| a.key().cmp(&b.key()));
        if self
            .rows
            .windows(2)
            .any(|pair| pair[0].key() == pair[1].key())
        {
            return Err(invalid("duplicate state and belief"));
        }
        for row in &self.rows {
            row.check(&convention)?;
        }
        Ok(())
    }
}

/// An opened private table. No Debug, serialization, iteration or default value.
/// This type stays on the evaluator side of the process boundary.
pub struct TerminalMarks(pub(super) Table);

impl TerminalMarks {
    /// Look up the supplied joint PV only on its declared support, at the original
    /// valuation date. Nothing here establishes the evaluator's error bound (M1).
    pub fn lookup(
        &self,
        objective: &ObjectiveConvention,
        environment: &str,
        evaluator: &str,
        state: &str,
        belief: &str,
    ) -> Option<PvMoney> {
        let table = &self.0;
        if &table.objective.checked().ok()? != objective
            || environment != table.reference_environment
            || evaluator != table.evaluator
        {
            return None;
        }
        let i = table
            .rows
            .binary_search_by(|r| r.key().cmp(&(state, belief)))
            .ok()?;
        let value = amount(objective, table.rows[i].joint_micros).ok()?;
        objective.admit(&value).ok()?;
        Some(value)
    }
}
