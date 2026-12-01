//! Money (ADR-CORE-06, ADR-CORE-12; INV-CORE-4). `Money(i128)` is in micro-units of one currency, at one price
//! level, with its price basis and accounting basis. A series carries one of each (FWASTE-REF-179). A discounted
//! value is a [`PvMoney`] that names its valuation date and curve: it is never discounted again, and values at
//! different valuation dates never add (FWASTE-REF-123).

use crate::ids::CurveId;
use crate::ratio::{ArithError, Ratio, Rounding};
use crate::refusal::{RefCode, Refusal};
use crate::time::Date;
use crate::{CoreError, CoreResult};
use fwaste_wire::exact::{Decimal, Exact};
use serde::{Deserialize, Serialize};
use std::fmt;

/// An ISO 4217 alphabetic code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ccy([u8; 3]);

impl Ccy {
    pub fn new(s: &str) -> CoreResult<Ccy> {
        match s.as_bytes() {
            [a, b, c] if [a, b, c].iter().all(|x| x.is_ascii_uppercase()) => Ok(Ccy([*a, *b, *c])),
            _ => Err(CoreError::Invalid(format!("{s:?} is not an ISO 4217 code"))),
        }
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.0).expect("ASCII")
    }
}

impl fmt::Display for Ccy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PriceLevel {
    Nominal,
    Real { base_year: u16 },
}

/// A discount curve and the price level its rates are stated in (OPEN-AIR-5; review E01): real flows are
/// discounted on a real curve, nominal flows on a nominal one, never mixed. A real rate does not depend on the
/// index's base year, so any real curve serves any real flow. The level is whatever the curve's builder states;
/// nothing here checks it against the curve's source.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DiscountCurve {
    pub id: CurveId,
    pub level: PriceLevel,
}

/// What a price observes (B3; review E17).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PriceBasis {
    PostedSchedule,
    PostedQuote,
    Contracted,
    Internal,
    NetOfIntercompany,
}

impl PriceBasis {
    pub fn as_str(self) -> &'static str {
        match self {
            PriceBasis::PostedSchedule => "posted_schedule",
            PriceBasis::PostedQuote => "posted_quote",
            PriceBasis::Contracted => "contracted",
            PriceBasis::Internal => "internal",
            PriceBasis::NetOfIntercompany => "net_of_intercompany",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AcctBasis {
    UsGaap,
    Ifrs,
    Gasb,
}

/// Money in micro-units (10⁻⁶ of the currency unit).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Money {
    pub micros: i128,
    pub ccy: Ccy,
    pub level: PriceLevel,
    pub price_basis: Option<PriceBasis>,
    pub acct_basis: Option<AcctBasis>,
}

impl Money {
    /// Check that `o` may enter the same sum or series as `self`.
    fn compatible(&self, o: &Money) -> CoreResult<()> {
        if self.ccy != o.ccy {
            return Err(CoreError::Invalid(format!(
                "{} money met {} money",
                self.ccy, o.ccy
            )));
        }
        if self.level != o.level {
            return Err(CoreError::Invalid(format!(
                "{:?} money met {:?} money; deflate with the stated PriceLevel first",
                self.level, o.level
            )));
        }
        if self.price_basis != o.price_basis || self.acct_basis != o.acct_basis {
            return Err(Refusal::new(
                RefCode::Ref179,
                format!(
                    "price basis {:?} / accounting basis {:?} met {:?} / {:?}",
                    self.price_basis, self.acct_basis, o.price_basis, o.acct_basis
                ),
            )
            .into());
        }
        Ok(())
    }

    pub fn checked_add(&self, o: &Money) -> CoreResult<Money> {
        self.compatible(o)?;
        let micros = self
            .micros
            .checked_add(o.micros)
            .ok_or(ArithError::Overflow)?;
        Ok(Money { micros, ..*self })
    }

    /// The value as a decision input. An internal transfer price never is one (FWASTE-REF-173; KAT-WST-03).
    pub fn decision_input(&self) -> CoreResult<&Money> {
        if self.price_basis == Some(PriceBasis::Internal) {
            return Err(Refusal::new(
                RefCode::Ref173,
                format!("{} {} is an internal transfer price", self.micros, self.ccy),
            )
            .into());
        }
        Ok(self)
    }

    /// Discount to `valued_at` on `curve` by `factor` (in (0, 1] for a future flow), rounding to whole micro-units
    /// under `rounding`. A flow at one price level on a curve at another is FWASTE-REF-121.
    pub fn discount(
        &self,
        valued_at: Date,
        curve: &DiscountCurve,
        factor: Ratio,
        rounding: Rounding,
    ) -> CoreResult<PvMoney> {
        let real = |l: PriceLevel| matches!(l, PriceLevel::Real { .. });
        if real(curve.level) != real(self.level) {
            return Err(Refusal::new(
                RefCode::Ref121,
                format!(
                    "a {:?} flow discounted on curve {} at {:?} rates",
                    self.level, curve.id, curve.level
                ),
            )
            .into());
        }
        if factor <= Ratio::ZERO {
            return Err(CoreError::Invalid(format!(
                "discount factor {factor} is not positive"
            )));
        }
        let micros = Ratio::int(self.micros)?
            .checked_mul(factor)?
            .round(rounding);
        Ok(PvMoney {
            amount: Money { micros, ..*self },
            valued_at,
            curve: curve.id.clone(),
        })
    }

    /// On the wire: `{amount: "<units with 6 decimals>", quantum: "0.000001", unit: <ccy>, basis: <price basis>}`
    /// (ADR-CORE-11).
    pub fn to_exact(&self) -> CoreResult<Exact> {
        let basis = self.price_basis.map_or("unstated", PriceBasis::as_str);
        Ok(Exact::new(
            Decimal::new(self.micros, 6)?,
            Decimal::new(1, 6)?,
            self.ccy.as_str(),
            basis,
        )?)
    }
}

/// A money series: one currency, price level, price basis and accounting basis (INV-CORE-4).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MoneySeries {
    items: Vec<Money>,
}

impl MoneySeries {
    pub fn new() -> MoneySeries {
        MoneySeries::default()
    }

    /// Refused when `m` mixes price or accounting basis with the series (FWASTE-REF-179).
    pub fn push(&mut self, m: Money) -> CoreResult<()> {
        if let Some(first) = self.items.first() {
            first.compatible(&m)?;
        }
        self.items.push(m);
        Ok(())
    }

    pub fn items(&self) -> &[Money] {
        &self.items
    }

    pub fn total(&self) -> CoreResult<Option<Money>> {
        let mut it = self.items.iter();
        let Some(first) = it.next() else {
            return Ok(None);
        };
        it.try_fold(*first, |acc, m| acc.checked_add(m)).map(Some)
    }
}

/// A discounted value and the date and curve it was discounted to (ADR-CORE-12).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PvMoney {
    pub amount: Money,
    pub valued_at: Date,
    pub curve: CurveId,
}

impl PvMoney {
    /// Always refused: a present value is never discounted again (FWASTE-REF-123).
    pub fn discount(
        &self,
        _valued_at: Date,
        _curve: CurveId,
        _factor: Ratio,
    ) -> CoreResult<PvMoney> {
        Err(Refusal::new(
            RefCode::Ref123,
            format!(
                "{} {} is already discounted to {} on {}",
                self.amount.micros, self.amount.ccy, self.valued_at, self.curve
            ),
        )
        .into())
    }

    /// Present values add only at one valuation date (FWASTE-REF-123) and on one curve.
    pub fn checked_add(&self, o: &PvMoney) -> CoreResult<PvMoney> {
        if self.valued_at != o.valued_at {
            return Err(Refusal::new(
                RefCode::Ref123,
                format!(
                    "value at {} added to value at {}",
                    self.valued_at, o.valued_at
                ),
            )
            .into());
        }
        if self.curve != o.curve {
            return Err(CoreError::Invalid(format!(
                "value on curve {} added to value on curve {}",
                self.curve, o.curve
            )));
        }
        Ok(PvMoney {
            amount: self.amount.checked_add(&o.amount)?,
            ..self.clone()
        })
    }
}

/// Enterprise or equity value (review E02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ValueBoundary {
    Enterprise,
    Equity,
}

/// The gym objective's valuation convention (§42.5; review E01).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ObjectiveConvention {
    pub ccy: Ccy,
    pub level: PriceLevel,
    pub price_date: Date,
    pub valued_at: Date,
    pub boundary: ValueBoundary,
    pub curve: CurveId,
}

impl ObjectiveConvention {
    /// Admit a score component: it must be valued at the convention's date (FWASTE-REF-123), in its currency and
    /// price level, on its curve.
    pub fn admit(&self, pv: &PvMoney) -> CoreResult<()> {
        if pv.valued_at != self.valued_at {
            return Err(Refusal::new(
                RefCode::Ref123,
                format!(
                    "component valued at {}, objective valued at {}",
                    pv.valued_at, self.valued_at
                ),
            )
            .into());
        }
        if pv.amount.ccy != self.ccy || pv.amount.level != self.level || pv.curve != self.curve {
            return Err(CoreError::Invalid(format!(
                "component {} {:?} on {} does not match the objective's {} {:?} on {}",
                pv.amount.ccy, pv.amount.level, pv.curve, self.ccy, self.level, self.curve
            )));
        }
        Ok(())
    }
}
