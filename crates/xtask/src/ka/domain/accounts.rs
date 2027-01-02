//! Drivers, billing reviews and savings: KA-WST-84, 85 and 90. Appendix K states these as rules and prints no amounts,
//! so the amounts and names in their fixtures are made up. What each answer must do is the plan's.
use super::{Fixture, input, refused, shown};
use fwaste_core::ids::RefId;
use fwaste_core::labor::{
    Driver, DriverToken, Shift, TokenSchedule, enough_by_count, schedule_tokens,
};
use fwaste_core::recovery::{Direction, Finding, FindingState, LiftLedger, recovery};
use fwaste_core::{CoreError, CoreResult};
use serde_json::{Value, json};

pub(super) fn drivers_and_shifts(f: Fixture<'_>) -> CoreResult<Value> {
    let words = |key| -> CoreResult<_> {
        let held = f.try_input(key)?.split_whitespace();
        Ok(held.map(String::from).collect())
    };
    let driver = |n: u8, key| -> CoreResult<Driver> {
        Ok(Driver {
            token: DriverToken([n; 16]),
            qualifications: words(key)?,
        })
    };
    let drivers = [driver(1, "driver_1")?, driver(2, "driver_2")?];
    let shifts = [
        Shift {
            needs: words("shift_1")?,
        },
        Shift {
            needs: words("shift_2")?,
        },
    ];
    let cohort = refused(enough_by_count(drivers.len(), &shifts))?;
    let TokenSchedule::Admitted(tokens) = schedule_tokens(&drivers, &shifts)? else {
        return Err(CoreError::Invalid(
            "the two drivers cannot cover both shifts".into(),
        ));
    };
    Ok(json!({
        "cohort_schedule": cohort,
        "token_schedule": "admitted",
        "shift_1_driver": tokens[0].0[0].to_string(),
        "shift_2_driver": tokens[1].0[0].to_string(),
    }))
}

pub(super) fn billing_review(f: Fixture<'_>) -> CoreResult<Value> {
    use Direction::{CustomerOwes, OperatorOwes};
    let finding = |direction, state, key| -> CoreResult<Finding> {
        Ok(Finding {
            direction,
            state,
            usd: input(f, key)?,
        })
    };
    let under = finding(CustomerOwes, FindingState::Settled, "under_billed_usd")?;
    let over = finding(OperatorOwes, FindingState::Settled, "over_billed_usd")?;
    let disputed = finding(CustomerOwes, FindingState::Disputed, "disputed_usd")?;
    let resolved = Finding {
        state: FindingState::Settled,
        ..disputed
    };
    let both = [CustomerOwes, OperatorOwes];
    let now = recovery(&both, &[under, over, disputed])?;
    let later = recovery(&both, &[under, over, resolved])?;
    Ok(json!({
        "net_usd": shown(now.net_usd, 0)?,
        "disputed_usd": shown(now.disputed_usd, 0)?,
        "disputed_as_cash": refused(disputed.cash())?,
        "net_once_resolved_usd": shown(later.net_usd, 0)?,
        "one_sided_review": refused(recovery(&[CustomerOwes], &[under]))?,
    }))
}

pub(super) fn one_saving(f: Fixture<'_>) -> CoreResult<Value> {
    let id = |key| RefId::new(f.try_input(key)?);
    let usd = input(f, "usd_per_yr")?;
    let change = id("change")?;
    let mut ledger = LiftLedger::default();
    ledger.claim(change.clone(), id("first_owner")?, usd)?;
    let second = refused(ledger.claim(change.clone(), id("second_owner")?, usd))?;
    let total = ledger.total_usd_per_yr()?;
    let lifts = ledger.lifts();
    Ok(json!({
        "removals_counted": lifts.len().to_string(),
        "ledger_usd_per_yr": shown(total, 0)?,
        "owner": lifts.get(&change).map(|lift| lift.owner.as_str()),
        "second_claim": second,
    }))
}
