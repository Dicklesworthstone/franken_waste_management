//! Compare two timings on identical volumes. This read is separate from
//! the one-date decision card so its thresholds cannot price a different
//! displacement schedule.

use super::{CardError, Profile, exact, usage};
use crate::units::represent;
use fwaste_core::airspace::value::{
    AnnualCurve, Capacity, Demand, Offer, PresentValue, ValuePerCy,
};
use fwaste_core::claim::{
    Estimation, EvidenceClass, IntervalKind, KnowledgeStatus, Representation,
};
use fwaste_core::ids::RefId;
use fwaste_core::time::{Date, YearBasis};
use fwaste_core::{CoreError, CoreResult, Ratio};
use fwaste_wire::envelope::NextAction;
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn pv(p: &PresentValue) -> CoreResult<Value> {
    let bounds = p.usd()?;
    let sign = if bounds.lo() > Ratio::ZERO {
        "gain"
    } else if bounds.hi() < Ratio::ZERO {
        "loss"
    } else if bounds.lo() == bounds.hi() {
        "tie"
    } else {
        "unresolved"
    };
    let amount = if let Some(value) = p.exact_usd {
        represent(value, "USD", "net_of_intercompany")?
    } else {
        Representation::Interval {
            interval: IntervalKind::CertifiedEnclosure,
            lo: p.lower.amount.to_exact()?,
            hi: p.upper.amount.to_exact()?,
        }
    };
    Ok(json!({"sign":sign, "representation":amount}))
}

fn corner(
    p: &Profile,
    request: &RefId,
    curve: &AnnualCurve,
    incumbent_cy: Ratio,
    life: u32,
    auf: Ratio,
) -> CoreResult<Value> {
    let stock = incumbent_cy.checked_mul(Ratio::int(i128::from(life))?)?;
    let capacity = Capacity::Lifetime {
        remaining_cy: stock,
    };
    let terms = Offer {
        price_per_st: p.price_per_st,
        variable_per_st: p.variable_cost_per_st,
        // As on the original card, the stated cost is all-in.
        accrual_per_cy: Ratio::ZERO,
        st_per_cy: auf,
    };
    let demand: Vec<_> = (1..=life.max(p.years))
        .map(|year| Demand {
            incumbent_cy,
            offer_st: if year <= p.years {
                p.tons_per_year
            } else {
                Ratio::ZERO
            },
        })
        .collect();
    let years = capacity
        .compare(
            request,
            terms,
            ValuePerCy::Contribution(p.displaced_per_cy),
            &demand,
        )
        .map_err(|error| match error {
            CoreError::Refused(r) => CoreError::Refused(
                r.with_evidence(format!("life {life} yr, {auf} st/cy, stock {stock} cy")),
            ),
            other => other,
        })?;
    let actual = curve.value(&years)?;
    // Move only the displaced contributions to the last payment date.
    // Do not round any dollar values or substitute a marginal price.
    let mut one_date: Vec<_> = years.iter().map(|y| y.offer_usd).collect();
    let end = one_date
        .last_mut()
        .ok_or_else(|| CoreError::Invalid("missing last year".into()))?;
    let mut rows = Vec::with_capacity(years.len());
    let cy = |x| represent(x, "cy", "placed");
    let usd = |x| represent(x, "USD", "net_of_intercompany");
    for (i, y) in years.iter().enumerate() {
        *end = end.checked_sub(y.displaced_usd)?;
        rows.push(json!({
            "year":represent(Ratio::int(i as i128 + 1)?, "yr", "reporting")?,
            "baseline":cy(y.baseline_cy)?, "retained":cy(y.retained_cy)?,
            "offer":cy(y.offer_cy)?, "displaced":cy(y.displaced_cy)?,
            "remaining":cy(y.remaining_cy)?, "offer_contribution":usd(y.offer_usd)?,
            "displaced_contribution":usd(y.displaced_usd)?
        }));
    }
    let original = curve.present(&one_date)?;
    Ok(json!({
        "life":represent(Ratio::int(i128::from(life))?, "yr", "reporting")?,
        "auf":represent(auf, "st/cy", "placed")?, "stock":cy(stock)?,
        "curve":actual.net.lower.curve, "years":rows,
        "offer_pv":pv(&actual.offer)?, "displaced_pv":pv(&actual.displaced)?,
        "annual_net_pv":pv(&actual.net)?, "one_date_net_pv":pv(&original)?
    }))
}

fn calculate(p: &Profile, flow: Ratio, as_of: &str, pin: &str) -> CoreResult<Value> {
    let date = Date::parse(as_of.split('T').next().unwrap_or_default())?;
    let request = RefId::new(pin)?;
    let curve = AnnualCurve::real_usd(date, p.rate)?;
    let mut cases = Vec::new();
    for life in BTreeSet::from([p.life.0, p.life.1]) {
        for auf in BTreeSet::from([p.auf.0, p.auf.1]) {
            cases.push(corner(p, &request, &curve, flow, life, auf)?);
        }
    }
    let report = json!({
        "kind":"set", "measurand":"annual_displacement_comparison",
        "profile_sha256":pin,
        "basis":{
            "value":"ContributionPerCy", "volume":"placed", "regime":"lifetime",
            "valued_at":date.to_string(), "year_basis":YearBasis::Reporting,
            "prices":"real USD at the valuation date", "timing":"end of each reporting year",
        },
        "evidence":EvidenceClass::Derived { derivation: RefId::new("special.annual.displacement")? },
        "knowledge":KnowledgeStatus::observed(Estimation::Estimated),
        "incumbent":represent(flow,"cy/yr","placed")?,
        "rate":represent(p.rate,"ratio","real_annual")?,
        "terms":{
            "offer":represent(p.tons_per_year,"st/yr","as_stated")?,
            "duration":represent(Ratio::int(i128::from(p.years))?,"yr","reporting")?,
            "price":represent(p.price_per_st,"USD/st","external")?,
            "variable_cost":represent(p.variable_cost_per_st,"USD/st","all_in")?,
            "displaced_contribution":represent(p.displaced_per_cy,"USD/cy","net_of_intercompany")?
        },
        "cases":cases, "lambda_certified":false, "action":null,
        "assumptions":[
            "Each life endpoint times the constant incumbent volume gives the starting stock. No expansion or other bottleneck is modeled.",
            "All stated costs and displaced contributions include applicable closure and post-closure accruals.",
            "The offer has priority on delivery. Other waste can be displaced without a penalty or backlog.",
            "Annual timing charges losses when they occur. One-date timing charges the same volume at baseline exhaustion."
        ]
    });
    if !fwaste_wire::claimcheck::check_result(&report).is_empty() {
        return Err(CoreError::Invalid(
            "annual comparison failed its quantity checks".into(),
        ));
    }
    Ok(report)
}

pub(crate) fn compare_timing(
    p: &Profile,
    volume: &str,
    as_of: &str,
    pin: &str,
) -> Result<(Value, Vec<NextAction>), CardError> {
    let flow = exact(volume, "--annual-cy")?;
    if flow <= Ratio::ZERO {
        return Err(usage(
            "--annual-cy needs a positive annual incumbent volume in placed cubic yards",
        ));
    }
    let result = calculate(p, flow, as_of, pin).map_err(|e| match e {
        CoreError::Refused(r) => CardError::Refused(r),
        other => usage(format!("cannot compare annual displacement: {other}")),
    })?;
    Ok((
        result,
        vec![NextAction::human(
            "Check the delivery dates, incumbent flow and cost coverage against the site records. This timing comparison cannot authorize waste or certify a price.",
        )],
    ))
}
