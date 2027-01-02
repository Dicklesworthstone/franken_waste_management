//! Price, contract and covenant arithmetic (BD-070, BD-077, BD-123, BD-124 and BD-150; KA-WST-35, 36, 46..48, 51..53
//! and 57). Plan §46.2 puts these in `fwaste-collect`, `fwaste-gym` and the accounting fold, which open at M1. Until then
//! they live here so the workspace stays within the seven crates M0 allows.

use crate::ratio::Ratio;
use crate::{CoreError, CoreResult};

fn refuse_negative(values: &[Ratio], what: &str) -> CoreResult<()> {
    if values.iter().any(Ratio::is_negative) {
        return Err(CoreError::Invalid(format!("{what} cannot be negative")));
    }
    Ok(())
}

// ------------------------------------------------------------------------------------ KA-WST-35

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssuranceValue {
    /// Cash collected a year: revenue, times the share flagged, times the share of flags that turn into cash.
    pub recovered_usd_per_yr: Ratio,
    pub first_year_usd: Ratio,
    pub later_year_usd: Ratio,
}

/// A billing review pays on the cash it collects, never on what it flags (KA-WST-35, H-B2-6A).
pub fn assurance_value(
    revenue_usd: Ratio,
    flagged_share: Ratio,
    collected_share: Ratio,
    setup_usd: Ratio,
    annual_usd: Ratio,
) -> CoreResult<AssuranceValue> {
    refuse_negative(
        &[
            revenue_usd,
            flagged_share,
            collected_share,
            setup_usd,
            annual_usd,
        ],
        "a billing review's inputs",
    )?;
    if flagged_share > Ratio::ONE || collected_share > Ratio::ONE {
        return Err(CoreError::Invalid("a share cannot exceed one".into()));
    }
    let recovered_usd_per_yr = revenue_usd
        .checked_mul(flagged_share)?
        .checked_mul(collected_share)?;
    let later_year_usd = recovered_usd_per_yr.checked_sub(annual_usd)?;
    Ok(AssuranceValue {
        recovered_usd_per_yr,
        first_year_usd: later_year_usd.checked_sub(setup_usd)?,
        later_year_usd,
    })
}

// ------------------------------------------------------------------------------------ KA-WST-36

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reprice {
    pub accounts_left: i128,
    pub before_usd_per_yr: Ratio,
    pub after_usd_per_yr: Ratio,
    /// Change in revenue as a fraction. It says nothing about profit, which turns on which accounts left.
    pub change: Ratio,
}

/// Yearly revenue before and after a price rise that loses some accounts (KA-WST-36, E116).
pub fn reprice(
    accounts: u32,
    usd_per_month: Ratio,
    price_rise: Ratio,
    churn: Ratio,
) -> CoreResult<Reprice> {
    refuse_negative(
        &[usd_per_month, price_rise, churn],
        "price, its rise and churn",
    )?;
    let accounts = Ratio::int(i128::from(accounts))?;
    let left = accounts.checked_mul(Ratio::ONE.checked_sub(churn)?)?;
    if left.is_negative() || !left.is_integer() {
        return Err(CoreError::Invalid(
            "churn must leave a whole number of accounts".into(),
        ));
    }
    let months = Ratio::int(12)?;
    let before_usd_per_yr = accounts.checked_mul(usd_per_month)?.checked_mul(months)?;
    let after_usd_per_yr = left
        .checked_mul(usd_per_month)?
        .checked_mul(Ratio::ONE.checked_add(price_rise)?)?
        .checked_mul(months)?;
    Ok(Reprice {
        accounts_left: left.num(),
        before_usd_per_yr,
        after_usd_per_yr,
        change: after_usd_per_yr
            .checked_div(before_usd_per_yr)?
            .checked_sub(Ratio::ONE)?,
    })
}

// ------------------------------------------------------------------------------- KA-WST-51 & 52

/// What a hauler's accounts cost it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccountCosts {
    /// Cost that leaves with an account, such as disposal.
    pub account_usd_per_month: Ratio,
    /// Cost of a route, which stays until the whole route goes.
    pub route_usd_per_yr: Ratio,
    pub routes: u32,
}

/// Change in yearly profit after a price rise, by how the lost accounts' cost is counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChurnProfit {
    /// The lost accounts were spread out, so every route still runs.
    pub scattered_usd: Ratio,
    /// They sat together and one route stops. Needs a schedule that shows the route can go (ADR-MKT-04).
    pub concentrated_usd: Ratio,
    /// Each lost account is credited with an equal share of every route, a saving nobody collects.
    pub average_cost_usd: Ratio,
}

/// The same price rise and the same churn can gain or lose money (KA-WST-51 and 52, E116).
pub fn churn_profit(
    accounts: u32,
    change: Reprice,
    costs: AccountCosts,
) -> CoreResult<ChurnProfit> {
    refuse_negative(
        &[costs.account_usd_per_month, costs.route_usd_per_yr],
        "what an account and a route cost",
    )?;
    let accounts = i128::from(accounts);
    let lost = accounts - change.accounts_left;
    if lost < 0 || costs.routes == 0 {
        return Err(CoreError::Invalid(
            "churn needs at least one route and no more accounts left than there were".into(),
        ));
    }
    let lost = Ratio::int(lost)?;
    let own_cost = costs.account_usd_per_month.checked_mul(Ratio::int(12)?)?;
    let route_share = costs
        .route_usd_per_yr
        .checked_mul(Ratio::new(i128::from(costs.routes), accounts)?)?;
    let scattered_usd = change
        .after_usd_per_yr
        .checked_sub(change.before_usd_per_yr)?
        .checked_add(lost.checked_mul(own_cost)?)?;
    Ok(ChurnProfit {
        scattered_usd,
        concentrated_usd: scattered_usd.checked_add(costs.route_usd_per_yr)?,
        average_cost_usd: scattered_usd.checked_add(lost.checked_mul(route_share)?)?,
    })
}

// ------------------------------------------------------------------------------- KA-WST-46 & 47

/// What a company saves, USD/st, by tipping a ton at its own landfill: the outside tip it avoids, less the operating
/// cost, cell and closure cost and airspace the ton uses there (KA-WST-46, E125). The price one division charges
/// another is not among them, because it cancels.
pub fn internalization_benefit(
    tip_avoided: Ratio,
    operating: Ratio,
    cell_and_closure: Ratio,
    airspace: Ratio,
) -> CoreResult<Ratio> {
    refuse_negative(
        &[tip_avoided, operating, cell_and_closure, airspace],
        "a tip fee and a cost",
    )?;
    Ok(tip_avoided
        .checked_sub(operating)?
        .checked_sub(cell_and_closure)?
        .checked_sub(airspace)?)
}

/// What a cubic yard earns when it takes a ton worth `usd_per_st` that costs `cost_usd_per_st` to place, at `auf` tons
/// a yard (KA-WST-47). Two uses of the same airspace compare on this, not on their price a ton.
pub fn value_per_cy(usd_per_st: Ratio, cost_usd_per_st: Ratio, auf: Ratio) -> CoreResult<Ratio> {
    refuse_negative(&[usd_per_st, cost_usd_per_st], "a price and a cost")?;
    if auf <= Ratio::ZERO {
        return Err(CoreError::Invalid("tons a yard must be positive".into()));
    }
    Ok(usd_per_st.checked_sub(cost_usd_per_st)?.checked_mul(auf)?)
}

// ------------------------------------------------------------------------------------ KA-WST-48

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BankAirspace {
    pub later_value_today_usd: f64,
    /// Waiting pays when the later value, brought to today, is above what the yard earns now.
    pub bank: bool,
    /// The wait at which the two are equal, in years.
    pub threshold_yr: f64,
}

/// Use a cubic yard now, or keep it for a later and better price (KA-WST-48)?
pub fn bank_airspace(
    now_usd: f64,
    later_usd: f64,
    wait_yr: f64,
    discount_rate: f64,
) -> CoreResult<BankAirspace> {
    if ![now_usd, later_usd, wait_yr, discount_rate]
        .iter()
        .all(|v| v.is_finite())
        || now_usd <= 0.0
        || later_usd <= now_usd
        || wait_yr < 0.0
        || discount_rate <= 0.0
    {
        return Err(CoreError::Invalid(
            "banking needs a positive value now, a higher one later, a wait and a positive rate"
                .into(),
        ));
    }
    let growth = discount_rate.ln_1p();
    let later_value_today_usd = later_usd * (-growth * wait_yr).exp();
    Ok(BankAirspace {
        later_value_today_usd,
        bank: later_value_today_usd > now_usd,
        threshold_yr: (later_usd / now_usd).ln() / growth,
    })
}

// ------------------------------------------------------------------------------------ KA-WST-53

/// Margins at the end of each of `years` when revenue follows an index and cost follows its own path (KA-WST-53).
/// A contract can pass its index through in full and still lose its margin.
pub fn indexed_margins(
    revenue_usd: Ratio,
    cost_usd: Ratio,
    index: Ratio,
    own_cost_growth: Ratio,
    years: u32,
) -> CoreResult<Vec<Ratio>> {
    refuse_negative(
        &[cost_usd, index, own_cost_growth],
        "cost, the index and cost growth",
    )?;
    if revenue_usd <= Ratio::ZERO || years == 0 {
        return Err(CoreError::Invalid(
            "an index path needs revenue and at least one year".into(),
        ));
    }
    // Only the ratio of cost to revenue matters, so the amounts need not grow with the years.
    let drift = Ratio::ONE
        .checked_add(own_cost_growth)?
        .checked_div(Ratio::ONE.checked_add(index)?)?;
    let mut share = cost_usd.checked_div(revenue_usd)?;
    let mut margins = Vec::new();
    for _ in 0..years {
        share = share.checked_mul(drift)?;
        margins.push(Ratio::ONE.checked_sub(share)?);
    }
    Ok(margins)
}

// ------------------------------------------------------------------------------------ KA-WST-57

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Leverage {
    pub multiple: Ratio,
    pub within_limit: bool,
    /// EBITDA missing to meet the limit; zero when it is met.
    pub shortfall_usd: Ratio,
}

/// Debt over EBITDA against a covenant's limit, with `charges_usd` taken out of EBITDA first. US GAAP books the
/// accretion of a closure obligation as an operating cost, so it is a charge here; IFRS books it as finance cost, so it
/// is not (KA-WST-57). Which applies is the contract's to say: choosing the basis that passes is an exploit (PX-WST-25).
pub fn leverage_covenant(
    debt_usd: Ratio,
    ebitda_usd: Ratio,
    charges_usd: Ratio,
    limit: Ratio,
) -> CoreResult<Leverage> {
    refuse_negative(&[debt_usd, charges_usd], "debt and charges")?;
    let covenant_ebitda = ebitda_usd.checked_sub(charges_usd)?;
    if covenant_ebitda <= Ratio::ZERO || limit <= Ratio::ZERO {
        return Err(CoreError::Invalid(
            "a multiple needs positive EBITDA after charges and a positive limit".into(),
        ));
    }
    let multiple = debt_usd.checked_div(covenant_ebitda)?;
    let within_limit = multiple <= limit;
    Ok(Leverage {
        multiple,
        within_limit,
        shortfall_usd: if within_limit {
            Ratio::ZERO
        } else {
            debt_usd.checked_div(limit)?.checked_sub(covenant_ebitda)?
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(num: i128, den: i128) -> Ratio {
        Ratio::new(num, den).unwrap()
    }

    #[test]
    fn flags_that_never_become_cash_are_worth_their_cost() {
        let none = assurance_value(r(1_000, 1), r(1, 2), Ratio::ZERO, r(70, 1), r(30, 1)).unwrap();
        assert_eq!(none.later_year_usd, r(-30, 1));
        assert_eq!(none.first_year_usd, r(-100, 1));
        assert!(assurance_value(r(1, 1), r(2, 1), Ratio::ONE, Ratio::ZERO, Ratio::ZERO).is_err());
    }

    #[test]
    fn a_rise_that_loses_its_share_of_accounts_leaves_revenue_where_it_was() {
        let even = reprice(500, r(40, 1), r(1, 4), r(1, 5)).unwrap();
        assert_eq!(even.accounts_left, 400);
        assert_eq!(even.before_usd_per_yr, even.after_usd_per_yr);
        assert!(even.change.is_zero());
        // 0.3% of 500 accounts is not a number of customers.
        assert!(reprice(500, r(40, 1), r(1, 4), r(3, 1_000)).is_err());
        assert!(reprice(500, r(40, 1), r(1, 4), r(2, 1)).is_err());
    }

    #[test]
    fn average_cost_credits_a_saving_that_scattered_churn_never_makes() {
        // Revenue holds at $240,000. Ten lost accounts save $5 a month each, and a tenth of two $6,000 routes only on paper.
        let change = reprice(100, r(200, 1), r(1, 9), r(1, 10)).unwrap();
        let costs = AccountCosts {
            account_usd_per_month: r(5, 1),
            route_usd_per_yr: r(6_000, 1),
            routes: 2,
        };
        let profit = churn_profit(100, change, costs).unwrap();
        assert_eq!(profit.scattered_usd, r(600, 1));
        assert_eq!(profit.average_cost_usd, r(1_800, 1));
        assert_eq!(profit.concentrated_usd, r(6_600, 1));
        assert!(churn_profit(100, change, AccountCosts { routes: 0, ..costs }).is_err());
        assert!(churn_profit(80, change, costs).is_err());
    }

    #[test]
    fn a_dearer_ton_can_earn_less_a_yard() {
        let dense = value_per_cy(r(50, 1), r(20, 1), r(7, 10)).unwrap();
        let light = value_per_cy(r(60, 1), r(20, 1), r(1, 2)).unwrap();
        assert_eq!((dense, light), (r(21, 1), r(20, 1)));
        // Scarce airspace can turn a saving into a loss.
        let saved = |airspace| {
            internalization_benefit(r(50, 1), r(20, 1), r(15, 1), r(airspace, 1)).unwrap()
        };
        assert_eq!((saved(5), saved(18)), (r(10, 1), r(-3, 1)));
        assert!(value_per_cy(r(1, 1), r(0, 1), Ratio::ZERO).is_err());
    }

    #[test]
    fn at_the_threshold_wait_the_later_value_is_todays() {
        let t = bank_airspace(20.0, 50.0, 1.0, 0.07).unwrap().threshold_yr;
        let at = |wait| bank_airspace(20.0, 50.0, wait, 0.07).unwrap();
        assert!((at(t).later_value_today_usd - 20.0).abs() < 1e-9);
        assert!(at(t - 0.01).bank && !at(t + 0.01).bank);
        assert!(bank_airspace(20.0, 20.0, 1.0, 0.07).is_err());
    }

    #[test]
    fn a_margin_holds_only_when_cost_grows_with_the_index() {
        let path = |own| indexed_margins(r(100, 1), r(80, 1), r(3, 100), own, 3).unwrap();
        assert_eq!(path(r(3, 100)), [r(1, 5); 3]);
        let eroding = path(r(5, 100));
        assert!(eroding[0] < r(1, 5) && eroding[2] < eroding[1] && eroding[1] < eroding[0]);
        // Year two by hand: 1 - 0.8 (1.05 / 1.03)^2.
        assert_eq!(eroding[1], r(10_609 - 8_820, 10_609));
    }

    #[test]
    fn a_shortfall_is_the_ebitda_that_would_just_meet_the_limit() {
        let debt = r(300, 1);
        let breach = leverage_covenant(debt, r(100, 1), r(20, 1), r(3, 1)).unwrap();
        assert!(!breach.within_limit);
        assert_eq!(breach.shortfall_usd, r(20, 1));
        let cured = leverage_covenant(debt, r(120, 1), r(20, 1), r(3, 1)).unwrap();
        assert!(cured.within_limit && cured.shortfall_usd.is_zero());
        assert!(leverage_covenant(debt, r(20, 1), r(20, 1), r(3, 1)).is_err());
    }
}
