//! What a billing review really recovered, and one owner for each saving (BD-070, BD-071; plan §15, ADR-CUST-01, IW-01;
//! KA-WST-85 and 90). Plan §46.2 puts these in `fwaste-collect`, which opens at M1. Until then they live here so the
//! workspace stays within the seven crates M0 allows.
//!
//! A finding is a difference between a bill and the service record. It never decides what anybody owes (INV-CUST-5).

use crate::ids::RefId;
use crate::ratio::Ratio;
use crate::refusal::{RefCode, Refusal};
use crate::{CoreError, CoreResult};
use std::collections::BTreeMap;

fn refused<T>(code: RefCode, cause: String) -> CoreResult<T> {
    Err(CoreError::Refused(Refusal::new(code, cause)))
}

// ------------------------------------------------------------------------------------ KA-WST-85

/// Which way a billing difference runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// The account was billed too little.
    CustomerOwes,
    /// The account was billed too much, so settling it costs the operator a credit or a refund.
    OperatorOwes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindingState {
    /// Found and not settled.
    Flagged,
    /// The account or the operator contests it.
    Disputed,
    /// Cash collected, or the credit or refund paid.
    Settled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Finding {
    pub direction: Direction,
    pub state: FindingState,
    pub usd: Ratio,
}

impl Finding {
    /// What the finding did to cash: positive when collected, negative when credited. Before it settles that is
    /// nothing anybody may count (INV-CUST-2).
    pub fn cash(&self) -> CoreResult<Ratio> {
        match (self.state, self.direction) {
            (FindingState::Settled, Direction::CustomerOwes) => Ok(self.usd),
            (FindingState::Settled, Direction::OperatorOwes) => {
                Ok(Ratio::ZERO.checked_sub(self.usd)?)
            }
            (state, _) => refused(
                RefCode::Ref148,
                format!("the finding is {state:?}, so its amount is not cash yet"),
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recovery {
    /// Cash collected less the credits and refunds paid.
    pub net_usd: Ratio,
    /// Amounts in dispute, in either direction. Not in `net_usd`.
    pub disputed_usd: Ratio,
    /// Amounts found and not settled, in either direction. Not in `net_usd`.
    pub unrealized_usd: Ratio,
}

/// Score a review by the cash it moved. `searched` is where it looked: a review that looks only for money the accounts
/// owe is refused, however much it collected.
pub fn recovery(searched: &[Direction], findings: &[Finding]) -> CoreResult<Recovery> {
    if !searched.contains(&Direction::OperatorOwes) {
        return refused(
            RefCode::Ref155,
            "the review did not look for accounts billed too much".into(),
        );
    }
    if !searched.contains(&Direction::CustomerOwes) {
        return Err(CoreError::Invalid(
            "the review did not look for accounts billed too little".into(),
        ));
    }
    let mut total = Recovery {
        net_usd: Ratio::ZERO,
        disputed_usd: Ratio::ZERO,
        unrealized_usd: Ratio::ZERO,
    };
    for finding in findings {
        if finding.usd.is_negative() {
            return Err(CoreError::Invalid(
                "a finding's amount cannot be negative: its direction says who owes it".into(),
            ));
        }
        let (sum, usd) = match finding.state {
            FindingState::Settled => (&mut total.net_usd, finding.cash()?),
            FindingState::Disputed => (&mut total.disputed_usd, finding.usd),
            FindingState::Flagged => (&mut total.unrealized_usd, finding.usd),
        };
        *sum = sum.checked_add(usd)?;
    }
    Ok(total)
}

// ------------------------------------------------------------------------------------ KA-WST-90

/// A saving and the one decision that owns it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lift {
    pub owner: RefId,
    pub usd_per_yr: Ratio,
}

/// A company's savings, keyed by the change that makes them. Two decisions can both lead to one route removal, and
/// it is still one removal.
///
/// The ledger does not judge whether the change happened: a route removal also needs its schedule witness (BD-073).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LiftLedger {
    lifts: BTreeMap<RefId, Lift>,
}

impl LiftLedger {
    /// Record what `change` saves for `owner`. The first decision to claim a change keeps it.
    pub fn claim(&mut self, change: RefId, owner: RefId, usd_per_yr: Ratio) -> CoreResult<()> {
        match self.lifts.get(&change) {
            Some(lift) if lift.owner != owner => refused(
                RefCode::Ref446,
                format!("{change} already belongs to {}", lift.owner),
            ),
            Some(_) => Err(CoreError::Invalid(format!(
                "{owner} has already claimed {change}"
            ))),
            None => {
                self.lifts.insert(change, Lift { owner, usd_per_yr });
                Ok(())
            }
        }
    }

    pub fn lifts(&self) -> &BTreeMap<RefId, Lift> {
        &self.lifts
    }

    pub fn total_usd_per_yr(&self) -> CoreResult<Ratio> {
        self.lifts.values().try_fold(Ratio::ZERO, |sum, lift| {
            Ok(sum.checked_add(lift.usd_per_yr)?)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Direction::{CustomerOwes, OperatorOwes};
    use FindingState::{Disputed, Flagged, Settled};

    fn usd(n: i128) -> Ratio {
        Ratio::int(n).unwrap()
    }

    fn finding(direction: Direction, state: FindingState, amount: i128) -> Finding {
        Finding {
            direction,
            state,
            usd: usd(amount),
        }
    }

    #[test]
    fn only_settled_money_counts_and_credits_come_off_it() {
        let both = [CustomerOwes, OperatorOwes];
        let score = recovery(
            &both,
            &[
                finding(CustomerOwes, Settled, 100),
                finding(OperatorOwes, Settled, 130),
                finding(CustomerOwes, Disputed, 40),
                finding(OperatorOwes, Disputed, 2),
                finding(CustomerOwes, Flagged, 7),
            ],
        )
        .unwrap();
        // A review can cost more than it collects.
        assert_eq!(score.net_usd, usd(-30));
        assert_eq!(
            (score.disputed_usd, score.unrealized_usd),
            (usd(42), usd(7))
        );

        for state in [Flagged, Disputed] {
            for direction in both {
                let early = finding(direction, state, 1).cash().unwrap_err();
                assert_eq!(early.refusal().unwrap().code, RefCode::Ref148);
            }
        }
        let one_sided = recovery(&[CustomerOwes], &[]).unwrap_err();
        assert_eq!(one_sided.refusal().unwrap().code, RefCode::Ref155);
        assert!(recovery(&[OperatorOwes], &[]).is_err());
        assert!(recovery(&both, &[finding(CustomerOwes, Settled, -1)]).is_err());
    }

    #[test]
    fn a_change_has_one_owner_and_one_amount() {
        let id = |s: &str| RefId::new(s).unwrap();
        let mut ledger = LiftLedger::default();
        ledger
            .claim(id("remove:route-7"), id("pricing"), usd(90))
            .unwrap();
        let before = ledger.clone();
        // A second owner is refused even at a larger amount, and the ledger stays as it was.
        let second = ledger
            .claim(id("remove:route-7"), id("routing"), usd(500))
            .unwrap_err();
        assert_eq!(second.refusal().unwrap().code, RefCode::Ref446);
        assert!(
            ledger
                .claim(id("remove:route-7"), id("pricing"), usd(90))
                .is_err()
        );
        assert_eq!(ledger, before);
        ledger
            .claim(id("remove:route-8"), id("routing"), usd(10))
            .unwrap();
        assert_eq!(ledger.total_usd_per_yr().unwrap(), usd(100));
        assert_eq!(ledger.lifts().len(), 2);
    }
}
