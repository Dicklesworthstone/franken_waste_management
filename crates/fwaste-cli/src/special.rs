//! `fwaste quote special --profile <file>` (BD-084a; plan §4.3 journey J2, §35, GATE-DECIDE-01's M0 arm): the E124
//! special-waste acceptance card in closed form.
//!
//! A special-waste offer brings `tons_per_year` short tons for `years` years at `price_per_st`, with a variable cost
//! of `variable_cost_per_st`. It consumes airspace at the AUF interval `auf_st_per_cy`, and that airspace would
//! otherwise have held other waste worth `displaced_contribution_per_cy` when the site fills, at a remaining life
//! somewhere in `life_years`. Both sides are on one basis, contribution per cy (ADR-AIR-08). At discount rate
//! `rate`:
//! - the offer's value is `(price − variable cost) × tons_per_year × a(years, rate)`, with `a` the annuity factor;
//! - the displaced value is `airspace × displaced contribution`, realised at the life `T` and discounted to today;
//! - the net is the first minus the second. It rises with `T` and with the AUF, so its range over the sets is
//!   reached at their corners: the worst at the lowest AUF and shortest life, the best at the other corner.
//!
//! The card is `robust_accept` when even the worst corner is positive, `robust_reject` when even the best is
//! negative, and otherwise `indeterminate` (ADR-DECIDE-01): it never renders one action then. It reports where the
//! sign flips and both cent thresholds. Appendix D.6's robust-accept price permits a tie. A counteroffer
//! promising a gain requires a strictly positive worst case. Both are $61.78/st in KA-WST-62.
//!
//! **What the $/cy is.** `displaced_contribution_per_cy` is E124's $32/cy read as the displaced stream's
//! contribution (E123; ADR-AIR-08). The closed form treats displacement as linear and values it as a finite change
//! at T. That is an assumption, not a certified λ: M0 has no LP and no dual certificate, so the card marks λ
//! `certified: false`. The λ-certified card is BD-084's (M1).
//!
//! **Arithmetic.** Inputs are exact decimals. Discount factors `(1 + r)^−k` reach `k = 200`, beyond i128 rationals,
//! so intervals of exact rationals rounded outward to 10⁻¹⁸ bound the result. For whole-cent cash flows
//! we can often cancel the discount denominator by working backwards from the last payment. Money prints
//! outward to the cent. T* is a rounded display. Its logarithms use the original profile
//! and preserve small differences near a zero rate. Check rational half-hundredths before rounding.
//! The exact corner signs decide whether the flip is inside.
//!
//! Refusals:
//! - FWASTE-REF-808: the profile has no `determination` (unprofiled special waste). The card is not an acceptance
//!   determination (`waste_acceptance_determination` stays false).
//! - FWASTE-REF-122: the displaced side is stated on another basis (`gross`), so the decision would mix bases.
//! - FWASTE-REF-174: internalization rate as the objective. FWASTE-REF-185: any other local KPI as the objective; the
//!   card's objective is the company score's contribution (§42).

use fwaste_core::ratio::{Ratio, Rounding};
use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_wire::envelope::{Envelope, NextAction};
use fwaste_wire::exact::Decimal;
use serde_json::{Map, Value, json};
use std::cmp::Ordering;

// The WASI engine includes this file by path as well.
#[path = "special/annual.rs"]
mod annual;

/// Native and browser callers use the same strict parser, checked profile
/// bytes and contribution assumptions. Timing needs an explicit flow.
pub(crate) fn price(
    profile: &[u8],
    annual_cy: Option<&str>,
    as_of: &str,
) -> Result<(Value, Vec<NextAction>), CardError> {
    use sha2::{Digest, Sha256};
    let p = parse_profile(profile)?;
    match annual_cy {
        Some(volume) => {
            let pin = format!("sha256:{:x}", Sha256::digest(profile));
            annual::compare_timing(&p, volume, as_of, &pin)
        }
        None => card(&p),
    }
}

pub const FORMAT: &str = "fwaste.special_waste_profile.v1";
/// The objective the card optimizes: the offer's contribution to the company score (§42).
pub const OBJECTIVE: &str = "company_score";
const SCALE: u8 = 18;
const MAX_YEARS: u32 = 200;

/// Pricing cannot supply an acceptance determination. Both native and browser callers
/// need the profile review before they can use a price.
pub fn refusal(r: &Refusal, as_of: &str) -> Envelope {
    let mut env = r.envelope("quote.special", as_of);
    if r.code == RefCode::Ref302 {
        let check = NextAction::human(
            "Check the placed volume, remaining life and delivery dates. The full offer must fit every requested schedule. Do not price a partial delivery as the whole contract.",
        );
        env.refusals[0].next = check.clone();
        env.next_actions = vec![check];
    }
    if r.code == RefCode::Ref808 {
        let review = NextAction::human(
            "Ask the authorized waste acceptance reviewer for a determination on this profile. Only if approved, enter the approval reference in determination and request a new quote. A quote cannot approve waste.",
        );
        env.refusals[0].next = review.clone();
        env.next_actions = vec![review];
    }
    env
}

/// Why a profile produced no card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardError {
    /// The profile is malformed: exit 2, with what to fix.
    Usage(String),
    /// A rule refused it.
    Refused(Refusal),
}

fn usage(why: impl Into<String>) -> CardError {
    CardError::Usage(why.into())
}

/// A special-waste profile, read from its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub id: String,
    pub tons_per_year: Ratio,
    pub years: u32,
    pub price_per_st: Ratio,
    pub variable_cost_per_st: Ratio,
    pub auf: (Ratio, Ratio),
    pub displaced_per_cy: Ratio,
    pub rate: Ratio,
    pub life: (u32, u32),
}

const FIELDS: [&str; 13] = [
    "auf_st_per_cy",
    "determination",
    "displaced_basis",
    "displaced_contribution_per_cy",
    "format",
    "id",
    "life_years",
    "objective",
    "price_per_st",
    "rate",
    "tons_per_year",
    "variable_cost_per_st",
    "years",
];

fn text<'a>(o: &'a Map<String, Value>, k: &str) -> Result<&'a str, CardError> {
    o.get(k)
        .ok_or_else(|| usage(format!("the profile has no {k:?}")))?
        .as_str()
        .ok_or_else(|| {
            usage(format!(
                "{k:?} is a string; exact values are decimal strings"
            ))
        })
}

fn exact(s: &str, k: &str) -> Result<Ratio, CardError> {
    let d = Decimal::parse(s).map_err(|e| {
        usage(format!(
            "{k:?} requires a decimal string with up to {} fractional digits. {e}",
            Decimal::MAX_SCALE
        ))
    })?;
    Ratio::from_decimal(d).map_err(|e| usage(format!("{k:?} = {s:?}: {e:?}")))
}

fn whole(s: &str, k: &str, max: u32) -> Result<u32, CardError> {
    match s.parse::<u32>() {
        Ok(n) if n <= max && !s.starts_with('+') && (s == "0" || !s.starts_with('0')) => Ok(n),
        _ => Err(usage(format!(
            "{k:?} = {s:?} is not a whole number of years from 0 to {max}"
        ))),
    }
}

fn pair<'a>(o: &'a Map<String, Value>, k: &str) -> Result<(&'a str, &'a str), CardError> {
    let p = o
        .get(k)
        .and_then(Value::as_object)
        .ok_or_else(|| usage(format!("{k:?} is an object {{\"lo\": …, \"hi\": …}}")))?;
    if p.len() != 2 {
        return Err(usage(format!("{k:?} has exactly the keys lo and hi")));
    }
    let get = |e: &str| {
        p.get(e)
            .and_then(Value::as_str)
            .ok_or_else(|| usage(format!("{k:?}.{e} is a decimal string")))
    };
    Ok((get("lo")?, get("hi")?))
}

/// Read a profile, applying the card's refusals in order: format and fields, the determination (REF-808), the
/// objective (REF-174, REF-185) and the basis (REF-122).
pub fn parse_profile(bytes: &[u8]) -> Result<Profile, CardError> {
    let v: Value = fwaste_wire::canonical::from_strict_json(bytes)
        .map_err(|e| usage(format!("the profile is not JSON: {e}")))?;
    let o = v
        .as_object()
        .ok_or_else(|| usage("the profile is a JSON object"))?;
    if let Some(k) = o.keys().find(|k| !FIELDS.contains(&k.as_str())) {
        return Err(usage(format!(
            "unknown profile field {k:?}; the fields are {FIELDS:?}"
        )));
    }
    if text(o, "format")? != FORMAT {
        return Err(usage(format!("\"format\" is {FORMAT:?}")));
    }
    let id = text(o, "id")?.to_string();
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(usage(format!(
            "\"id\" = {id:?}: lowercase letters, digits and hyphens"
        )));
    }
    match o.get("determination") {
        None => {
            return Err(CardError::Refused(Refusal::new(
                RefCode::Ref808,
                format!(
                    "profile {id} has no determination: unprofiled special waste. The card prices an approved \
                     profile and is not itself an acceptance determination (waste_acceptance_determination = false)"
                ),
            )));
        }
        Some(Value::String(s)) if !s.trim().is_empty() => {}
        Some(_) => {
            return Err(usage(
                "\"determination\" names the profile approval, as a non-empty string",
            ));
        }
    }
    match o.get("objective").map(Value::as_str) {
        None | Some(Some(OBJECTIVE)) => {}
        Some(Some("internalization_rate")) => {
            return Err(CardError::Refused(Refusal::new(
                RefCode::Ref174,
                "the internalization rate is reported, never optimized: the card's objective is the company score",
            )));
        }
        Some(Some(kpi)) => {
            return Err(CardError::Refused(Refusal::new(
                RefCode::Ref185,
                format!(
                    "{kpi:?} is a local KPI; the card optimizes the company score ({OBJECTIVE:?})"
                ),
            )));
        }
        Some(None) => return Err(usage("\"objective\" is a string")),
    }
    match text(o, "displaced_basis")? {
        "contribution" => {}
        "gross" => {
            return Err(CardError::Refused(Refusal::new(
                RefCode::Ref122,
                "the offer is valued on contribution (price minus variable cost) and the displaced stream on gross \
                 gate revenue: one decision would mix airspace-value bases (ADR-AIR-08)",
            )));
        }
        b => {
            return Err(usage(format!(
                "\"displaced_basis\" is \"contribution\", not {b:?}"
            )));
        }
    }
    let positive = |k: &str| -> Result<Ratio, CardError> {
        let x = exact(text(o, k)?, k)?;
        if x.is_negative() || x.is_zero() {
            return Err(usage(format!("{k:?} is positive")));
        }
        Ok(x)
    };
    let tons_per_year = positive("tons_per_year")?;
    let price_per_st = positive("price_per_st")?;
    let displaced_per_cy = positive("displaced_contribution_per_cy")?;
    let variable_cost_per_st = exact(text(o, "variable_cost_per_st")?, "variable_cost_per_st")?;
    let rate = exact(text(o, "rate")?, "rate")?;
    if variable_cost_per_st.is_negative() || rate.is_negative() {
        return Err(usage(
            "\"variable_cost_per_st\" and \"rate\" are not negative",
        ));
    }
    let years = whole(text(o, "years")?, "years", MAX_YEARS)?;
    if years == 0 {
        return Err(usage("\"years\" is at least 1"));
    }
    let (lo, hi) = pair(o, "auf_st_per_cy")?;
    let auf = (
        exact(lo, "auf_st_per_cy.lo")?,
        exact(hi, "auf_st_per_cy.hi")?,
    );
    if auf.0.is_negative()
        || auf.0.is_zero()
        || auf.1.checked_sub(auf.0).map_or(true, |d| d.is_negative())
    {
        return Err(usage("\"auf_st_per_cy\" has 0 < lo ≤ hi"));
    }
    let (lo, hi) = pair(o, "life_years")?;
    let life = (
        whole(lo, "life_years.lo", MAX_YEARS)?,
        whole(hi, "life_years.hi", MAX_YEARS)?,
    );
    if life.0 > life.1 {
        return Err(usage("\"life_years\" has lo ≤ hi"));
    }
    Ok(Profile {
        id,
        tons_per_year,
        years,
        price_per_st,
        variable_cost_per_st,
        auf,
        displaced_per_cy,
        rate,
        life,
    })
}

// ---------------------------------------------------------------------------------------------------------------
// Outward-rounded intervals of exact rationals.
// ---------------------------------------------------------------------------------------------------------------

/// `[lo, hi]`, exact rationals with lo ≤ hi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Iv {
    pub lo: Ratio,
    pub hi: Ratio,
}

fn overflow(e: impl std::fmt::Debug) -> CardError {
    usage(format!(
        "the profile's amounts overflow exact arithmetic ({e:?}); state them in smaller units"
    ))
}

/// `x` rounded down (`Floor`) or up (`Ceiling`) to a multiple of 10⁻¹⁸, by long division: unlike scaling the
/// numerator, it cannot overflow for any denominator below `i128::MAX / 10`.
fn snap(x: Ratio, r: Rounding) -> Result<Ratio, CardError> {
    let (num, den) = (x.num(), x.den());
    if den > i128::MAX / 10 {
        return Err(overflow("a denominator past i128::MAX / 10"));
    }
    let q = num.div_euclid(den);
    let mut rem = num.rem_euclid(den);
    let mut frac: i128 = 0;
    for _ in 0..SCALE {
        rem *= 10;
        frac = frac * 10 + rem / den;
        rem %= den;
    }
    let unit = 10i128.pow(u32::from(SCALE));
    let mut m = q
        .checked_mul(unit)
        .and_then(|v| v.checked_add(frac))
        .ok_or_else(|| overflow("an amount past 10²⁰"))?;
    if rem != 0 && r == Rounding::Ceiling {
        m = m
            .checked_add(1)
            .ok_or_else(|| overflow("rounding an upper bound"))?;
    }
    Ratio::new(m, unit).map_err(overflow)
}

impl Iv {
    pub fn point(x: Ratio) -> Iv {
        Iv { lo: x, hi: x }
    }

    fn snapped(lo: Ratio, hi: Ratio) -> Result<Iv, CardError> {
        Ok(Iv {
            lo: snap(lo, Rounding::Floor)?,
            hi: snap(hi, Rounding::Ceiling)?,
        })
    }

    fn add(self, o: Iv) -> Result<Iv, CardError> {
        Iv::snapped(
            self.lo.checked_add(o.lo).map_err(overflow)?,
            self.hi.checked_add(o.hi).map_err(overflow)?,
        )
    }

    fn sub(self, o: Iv) -> Result<Iv, CardError> {
        Iv::snapped(
            self.lo.checked_sub(o.hi).map_err(overflow)?,
            self.hi.checked_sub(o.lo).map_err(overflow)?,
        )
    }

    fn mul(self, o: Iv) -> Result<Iv, CardError> {
        let c = [
            self.lo.checked_mul(o.lo),
            self.lo.checked_mul(o.hi),
            self.hi.checked_mul(o.lo),
            self.hi.checked_mul(o.hi),
        ];
        let mut lo = c[0].map_err(overflow)?;
        let mut hi = lo;
        for x in c {
            let x = x.map_err(overflow)?;
            lo = lo.min(x);
            hi = hi.max(x);
        }
        Iv::snapped(lo, hi)
    }

    /// Division by a positive interval: each corner quotient is exact, then the bounds are rounded outward.
    fn div_pos(self, o: Iv) -> Result<Iv, CardError> {
        if o.lo.is_negative() || o.lo.is_zero() {
            return Err(usage("a divisor interval reaches zero"));
        }
        let q = |a: Ratio, b: Ratio| a.checked_div(b).map_err(overflow);
        let c = [
            q(self.lo, o.lo)?,
            q(self.lo, o.hi)?,
            q(self.hi, o.lo)?,
            q(self.hi, o.hi)?,
        ];
        let (lo, hi) = c
            .iter()
            .fold((c[0], c[0]), |(lo, hi), x| (lo.min(*x), hi.max(*x)));
        Iv::snapped(lo, hi)
    }

    fn is_positive(self) -> bool {
        !(self.lo.is_negative() || self.lo.is_zero())
    }

    fn is_negative(self) -> bool {
        self.hi.is_negative()
    }

    /// Printed outward at `places` decimals.
    pub fn json(self, places: u8) -> Value {
        let s = |x: Ratio, r| x.to_decimal(places, r).map(|d| d.to_string()).ok();
        match (s(self.lo, Rounding::Floor), s(self.hi, Rounding::Ceiling)) {
            (Some(lo), Some(hi)) => json!({"lo": lo, "hi": hi}),
            _ => Value::Null,
        }
    }

    fn checked_json(self, places: u8) -> Result<Value, CardError> {
        match self.json(places) {
            Value::Null => Err(overflow("displaying an interval")),
            bounds => Ok(bounds),
        }
    }
}

/// `(1 + r)^−k` for k = 0..=n, each an outward interval.
fn discount(rate: Ratio, n: u32) -> Result<Vec<Iv>, CardError> {
    let step = Iv::point(
        Ratio::ONE
            .checked_add(rate)
            .map_err(overflow)?
            .recip()
            .map_err(overflow)?,
    );
    let mut out = vec![Iv::point(Ratio::ONE)];
    for _ in 0..n {
        let next = out.last().expect("non-empty").mul(step)?;
        out.push(next);
    }
    Ok(out)
}

/// Discount the combined cash flow once per year before rounding. With 107 tons
/// and a one-cent margin at 7%, ($1.07 / 1.07) is exactly $1.00. Discounting
/// the two sides separately can widen that point to $0.99–$1.01.
///
/// Long terms can exceed checked rationals. In that case keep the independently
/// computed outward interval and use the sign proof below when it touches zero.
fn cash_flow_pv(p: &Profile, payment: Ratio, displacement: Ratio, t: u32) -> Option<Iv> {
    let base = Ratio::ONE.checked_add(p.rate).ok()?;
    let mut value = Ratio::ZERO;
    for year in (0..=p.years.max(t)).rev() {
        if year > 0 && year <= p.years {
            value = value.checked_add(payment).ok()?;
        }
        if year == t {
            value = value.checked_sub(displacement).ok()?;
        }
        if year > 0 {
            value = value.checked_div(base).ok()?;
        }
    }
    Iv::snapped(value, value).ok()
}

/// If the outward interval reaches zero, cancel the common discount factors
/// before deciding the sign. For b = 1+r, compare (p-c)d Σ b^(T-k) to n v.
/// Keep negative powers on the other side, so n=T=1 cancels at every rate.
fn exact_sign(
    p: &Profile,
    price: Ratio,
    auf: Ratio,
    t: u32,
    discounts: &[Iv],
) -> Result<Ordering, CardError> {
    if price <= p.variable_cost_per_st {
        return Ok(Ordering::Less);
    }
    let margin = price
        .checked_sub(p.variable_cost_per_st)
        .map_err(overflow)?;
    let revenue = margin.checked_mul(auf).map_err(overflow)?;
    if p.rate.is_zero() || (p.years == 1 && t == 1) {
        return Ok(revenue.cmp(&p.displaced_per_cy));
    }
    // Near zero interest the rounded discount factors can all include 1.
    // Compare life to the mean payment time before forming large powers.
    let life_over_mean =
        Ratio::new(2 * i128::from(t), i128::from(p.years) + 1).map_err(overflow)?;
    if revenue >= p.displaced_per_cy && life_over_mean >= Ratio::ONE {
        // The geometric mean of b^(T-k) is at least one. The arithmetic
        // mean is strictly larger unless n=1 (its tie was handled above).
        return Ok(Ordering::Greater);
    }
    if revenue <= p.displaced_per_cy && life_over_mean <= discounts[p.years as usize].lo {
        // 1 - b^-k = r Σ[j=1..k] b^-j >= r k b^-n. Thus the average
        // payment loses at least r T to discounting. Displacement loses
        // strictly less for T>0, and at T=0 only payments are discounted.
        return Ok(Ordering::Less);
    }
    let right = p
        .displaced_per_cy
        .checked_mul(Ratio::int(i128::from(p.years)).map_err(overflow)?)
        .map_err(overflow)?;
    // Every finite annuity is strictly below 1/r. If even the perpetuity
    // only ties a lower bound on displacement, a finite term loses. This
    // covers tails too small to resolve at 10^-18 without forming b^200.
    if right
        .checked_mul(p.rate)
        .and_then(|x| x.checked_mul(discounts[t as usize].lo))
        .is_ok_and(|bound| revenue <= bound)
    {
        return Ok(Ordering::Less);
    }
    compare_discounted(p, revenue, t, right)
}

/// Compare revenue × Σ b^(t-k) with total displacement, cancelling common factors.
fn compare_discounted(
    p: &Profile,
    revenue: Ratio,
    t: u32,
    mut right: Ratio,
) -> Result<Ordering, CardError> {
    let b = Ratio::ONE.checked_add(p.rate).map_err(overflow)?;
    let mut sum = Ratio::ONE;
    for _ in 1..p.years {
        sum = sum
            .checked_mul(b)
            .and_then(|x| x.checked_add(Ratio::ONE))
            .map_err(overflow)?;
    }
    let mut left = revenue.checked_mul(sum).map_err(overflow)?;
    for _ in p.years..t {
        left = left.checked_mul(b).map_err(overflow)?;
    }
    for _ in t..p.years {
        right = right.checked_mul(b).map_err(overflow)?;
    }
    Ok(left.cmp(&right))
}

/// Cent-grid cuts on one increasing line. The greatest strict loss is one
/// cent below the first nonnegative price, if that price is above one cent.
struct Prices {
    nonnegative: i128,
    profitable: i128,
}

fn prices(
    p: &Profile,
    threshold: Iv,
    auf: Ratio,
    t: u32,
    discounts: &[Iv],
) -> Result<Prices, CardError> {
    // If the interval contains no cent, both first prices are the same.
    // Otherwise test the cent it contains, never a rounded dollar amount.
    let first = threshold
        .lo
        .to_decimal(2, Rounding::Ceiling)
        .map_err(overflow)?
        .mantissa();
    let last = threshold
        .hi
        .to_decimal(2, Rounding::Floor)
        .map_err(overflow)?
        .mantissa();
    if first > last {
        return Ok(Prices {
            nonnegative: first,
            profitable: first,
        });
    }
    if first < last {
        return Err(usage(
            "the break-even interval spans multiple cents. Reduce the input precision before quoting",
        ));
    }
    let sign = if threshold.lo == threshold.hi {
        Ordering::Equal
    } else {
        exact_sign(
            p,
            Ratio::new(first, 100).map_err(overflow)?,
            auf,
            t,
            discounts,
        )?
    };
    let next = first
        .checked_add(1)
        .ok_or_else(|| overflow("price increment"))?;
    Ok(Prices {
        nonnegative: if sign == Ordering::Less { next } else { first },
        profitable: if sign == Ordering::Greater {
            first
        } else {
            next
        },
    })
}

fn cents(amount: i128) -> Result<String, CardError> {
    Ok(Decimal::new(amount, 2).map_err(overflow)?.to_string())
}

/// Display the root of margin × density × a(n,r) × (1+r)^T = n × displacement.
/// At tiny rates, dividing the two present values can round their ratio to
/// exactly one. Even a one-year break-even point then displays as zero.
fn displayed_life(p: &Profile, margin: Ratio, auf: Ratio) -> Result<f64, CardError> {
    let f = |x: Ratio| x.num() as f64 / x.den() as f64;
    let rate = f(p.rate);
    let log_base = rate.ln_1p();
    let n = f64::from(p.years);
    let relative = f(p.displaced_per_cy) / (f(margin) * f(auf));
    let log_relative = if (0.5..=2.0).contains(&relative) {
        // Subtract the two contributions per cy before converting to a float.
        let per_cy = margin.checked_mul(auf).map_err(overflow)?;
        let gap = p.displaced_per_cy.checked_sub(per_cy).map_err(overflow)?;
        (f(gap) / f(per_cy)).ln_1p()
    } else {
        relative.ln()
    };
    // log(a/n). Near one, average the individual changes from one. Far
    // from one the geometric sum is well conditioned, even for a long term.
    let log_average = if n * log_base < 1.0 {
        let change = (1..=p.years)
            .map(|k| (-f64::from(k) * log_base).exp_m1())
            .sum::<f64>();
        (change / n).ln_1p()
    } else {
        (-(-n * log_base).exp_m1() / (n * rate)).ln()
    };
    Ok((log_relative - log_average) / log_base)
}

/// Sign at the midpoint between two hundredths of a year, when expressible
/// in checked rationals. A tie requires b^(odd/200) to be rational because
/// all other factors are rational. Reduce the exponent before taking roots.
fn midpoint_sign(p: &Profile, margin: Ratio, auf: Ratio, lower: u32) -> Option<Ordering> {
    let fraction = Ratio::new(i128::from(2 * (lower % 100) + 1), 200).ok()?;
    let power = fraction.num() as u32;
    let degree = fraction.den() as u32;
    if degree == 200 {
        // b > 1, and even 2^200 cannot be its reduced i128 numerator.
        return None;
    }
    let factor = |value: i128| {
        // The remaining degrees are 8 and 40. Even the eighth root of i128::MAX is below 2^16.
        let (mut lo, mut hi) = (1_i128, 1_i128 << 16);
        while lo < hi {
            let mid = (lo + hi) / 2;
            match mid.checked_pow(degree) {
                Some(x) if x == value => return mid.checked_pow(power),
                Some(x) if x < value => lo = mid + 1,
                _ => hi = mid,
            }
        }
        None
    };
    let b = Ratio::ONE.checked_add(p.rate).ok()?;
    let adjustment = Ratio::new(factor(b.num())?, factor(b.den())?).ok()?;
    let revenue = margin.checked_mul(auf).ok()?.checked_mul(adjustment).ok()?;
    let right = p
        .displaced_per_cy
        .checked_mul(Ratio::int(i128::from(p.years)).ok()?)
        .ok()?;
    compare_discounted(p, revenue, lower / 100, right).ok()
}

fn life_text(p: &Profile, margin: Ratio, auf: Ratio, years: f64) -> String {
    if years <= f64::from(MAX_YEARS) {
        let lower = (years * 100.0).floor() as u32;
        if let Some(sign) = midpoint_sign(p, margin, auf, lower) {
            // A loss at the midpoint puts the root above it. Exact ties go to even.
            let up = sign.is_lt() || (sign.is_eq() && lower % 2 == 1);
            let rounded = lower + u32::from(up);
            return format!("{}.{:02}", rounded / 100, rounded % 100);
        }
    }
    format!("{years:.2}")
}

/// The card's numbers at one corner of the sets.
struct Corner {
    net: Iv,
    displaced_pv: Iv,
    sign: Ordering,
}

/// The E124 card for a profile, as the envelope's `result`, and its next actions.
pub fn card(p: &Profile) -> Result<(Value, Vec<NextAction>), CardError> {
    let n = p.years.max(p.life.1);
    let d = discount(p.rate, n)?;
    let mut annuity =
        (1..=p.years as usize).try_fold(Iv::point(Ratio::ZERO), |acc, k| acc.add(d[k]))?;
    if !p.rate.is_zero() {
        // Tighten the upper endpoint when rounding the discounted tail
        // would otherwise value this contract above a perpetuity.
        annuity.hi = annuity.hi.min(p.rate.recip().map_err(overflow)?);
    }
    let margin = p
        .price_per_st
        .checked_sub(p.variable_cost_per_st)
        .map_err(overflow)?;
    let per_year = margin.checked_mul(p.tons_per_year).map_err(overflow)?;
    let offer_pv = match cash_flow_pv(p, per_year, Ratio::ZERO, 0) {
        Some(exact) => exact,
        None => Iv::point(per_year).mul(annuity)?,
    };
    let tons = p
        .tons_per_year
        .checked_mul(Ratio::int(i128::from(p.years)).map_err(overflow)?)
        .map_err(overflow)?;
    // More airspace at the lower AUF.
    let airspace = Iv {
        lo: tons.checked_div(p.auf.1).map_err(overflow)?,
        hi: tons.checked_div(p.auf.0).map_err(overflow)?,
    };
    // Kept exact (no rounding yet), so that discounting it multiplies one rounded factor, not two.
    let displaced = Iv {
        lo: airspace
            .lo
            .checked_mul(p.displaced_per_cy)
            .map_err(overflow)?,
        hi: airspace
            .hi
            .checked_mul(p.displaced_per_cy)
            .map_err(overflow)?,
    };
    let corner = |auf_low: bool, t: u32| -> Result<Corner, CardError> {
        let value = if auf_low { displaced.hi } else { displaced.lo };
        let displaced_pv = Iv::point(value).mul(d[t as usize])?;
        let net = match cash_flow_pv(p, per_year, value, t) {
            Some(exact) => exact,
            None => offer_pv.sub(displaced_pv)?,
        };
        let sign = if net.is_positive() {
            Ordering::Greater
        } else if net.is_negative() {
            Ordering::Less
        } else if net.lo == net.hi {
            Ordering::Equal
        } else {
            exact_sign(
                p,
                p.price_per_st,
                if auf_low { p.auf.0 } else { p.auf.1 },
                t,
                &d,
            )?
        };
        // Intersect the outward interval with the proven sign. Rounding
        // a tiny gain to cents may reach zero but must never show a loss.
        let net = match sign {
            Ordering::Equal => Iv::point(Ratio::ZERO),
            Ordering::Greater => Iv {
                lo: net.lo.max(Ratio::ZERO),
                ..net
            },
            Ordering::Less => Iv {
                hi: net.hi.min(Ratio::ZERO),
                ..net
            },
        };
        Ok(Corner {
            net,
            displaced_pv,
            sign,
        })
    };
    let worst = corner(true, p.life.0)?;
    let best = corner(false, p.life.1)?;
    let verdict = if worst.sign.is_gt() {
        "robust_accept"
    } else if best.sign.is_lt() {
        "robust_reject"
    } else {
        "indeterminate"
    };
    // Per-ton denominators: tons a year times the annuity factor.
    let per_ton = Iv::point(p.tons_per_year).mul(annuity)?;
    let cost = Iv::point(p.variable_cost_per_st);
    let accept_price = cost.add(worst.displaced_pv.div_pos(per_ton)?)?;
    let reject_price = cost.add(best.displaced_pv.div_pos(per_ton)?)?;
    let worst_prices = prices(p, accept_price, p.auf.0, p.life.0, &d)?;
    let best_prices = prices(p, reject_price, p.auf.1, p.life.1, &d)?;
    let accept_at = cents(worst_prices.profitable)?;
    let loss = best_prices
        .nonnegative
        .checked_sub(1)
        .filter(|n| *n > 0)
        .map(cents)
        .transpose()?;
    // T* is a display only. Consult the exact signs at each density endpoint.
    let mut flips = Vec::new();
    for (is_low, auf) in [(true, p.auf.0), (false, p.auf.1)] {
        if (!is_low && p.auf.0 == p.auf.1) || p.rate.is_zero() || margin <= Ratio::ZERO {
            continue;
        }
        let low = corner(is_low, p.life.0)?.sign;
        let high = corner(is_low, p.life.1)?.sign;
        // A displayed root at an endpoint does not separate a strict gain from a strict loss.
        let t_star = if low.is_eq() {
            f64::from(p.life.0)
        } else if high.is_eq() {
            f64::from(p.life.1)
        } else {
            match corner(is_low, 0)?.sign {
                Ordering::Greater => continue,
                Ordering::Equal => 0.0,
                Ordering::Less => displayed_life(p, margin, auf)?.max(0.0),
            }
        };
        flips.push(json!({
            "variable": "life_years",
            "auf_st_per_cy": auf_text(auf),
            "t_star_years": life_text(p, margin, auf, t_star),
            "inside_life_set": low.is_lt() && high.is_gt(),
        }));
    }
    let money = |x: Iv| x.checked_json(2);
    let mut result = json!({
        "kind": if verdict == "indeterminate" { "indeterminate" } else { "robust" },
        "action": match verdict {
            "robust_accept" => Value::from("accept"),
            "robust_reject" => Value::from("reject"),
            _ => Value::Null,
        },
        "card": "special_waste_acceptance",
        "profile": p.id,
        "verdict": verdict,
        "criterion": "UniformlyDominant",
        "basis": "ContributionPerCy",
        "lambda": {
            "per_cy": dec(p.displaced_per_cy),
            "certified": false,
            "reading": "the displaced stream's contribution per cy (E123, ADR-AIR-08), linear displacement assumed and \
                        valued as a finite change at the life T; no dual certificate at M0",
        },
        "inputs": {
            "tons_per_year": dec(p.tons_per_year),
            "years": p.years.to_string(),
            "price_per_st": dec(p.price_per_st),
            "variable_cost_per_st": dec(p.variable_cost_per_st),
            "auf_st_per_cy": {"lo": auf_text(p.auf.0), "hi": auf_text(p.auf.1)},
            "rate": dec(p.rate),
            "life_years": {"lo": p.life.0.to_string(), "hi": p.life.1.to_string()},
        },
        "annuity_factor": annuity.checked_json(8)?,
        "airspace_cy": airspace.checked_json(2)?,
        "offer_pv": money(offer_pv)?,
        "displaced_value": money(displaced)?,
        "net_pv": {"worst": money(worst.net)?, "best": money(best.net)?},
        "flips": flips,
        "robust_accept_price_per_st": cents(worst_prices.nonnegative)?,
        "first_profitable_price_per_st": accept_at,
        "never_accept_at_or_below_per_st": loss,
        "notes": [
            "money is an outward interval to the cent; t_star_years is a display value computed in binary floating \
             point, while inside_life_set is decided exactly",
        ],
    });
    result["quantity_claims"] = fwaste_wire::claimcheck::quote_claims(&result)
        .map_err(|e| usage(format!("check the quote's displayed quantities ({e})")))?;
    let mut next = Vec::new();
    if verdict == "indeterminate" {
        let at: Vec<String> = flips
            .iter()
            .filter(|v| v["inside_life_set"] == json!(true))
            .filter_map(|v| v["t_star_years"].as_str().map(|t| format!("T* = {t} yr")))
            .collect();
        let review = if worst.sign.is_eq() && best.sign.is_eq() {
            "The offer breaks even throughout the stated ranges. Review the price before deciding."
                .to_owned()
        } else if worst.sign.is_eq() || best.sign.is_eq() {
            "An endpoint breaks even. The stated range does not contain both a strict gain and a strict loss.".to_owned()
        } else if p.auf.0 != p.auf.1 && (p.rate.is_zero() || p.life.0 == p.life.1) {
            "The sign depends on placed density. Verify the tons per cubic yard and quote again."
                .to_owned()
        } else if p.auf.0 != p.auf.1 {
            "Check placed density and remaining life together. Quote again with the supported bounds.".to_owned()
        } else if at.is_empty() {
            "Check remaining life and quote again with the supported bounds.".to_owned()
        } else {
            format!(
                "Check remaining life against {}. The displayed threshold is rounded. Requote with the supported bounds.",
                at.join(", ")
            )
        };
        next.push(NextAction::human(&review));
    }
    if verdict != "robust_accept" {
        next.push(NextAction::human(&format!(
            "Counter at ${accept_at}/st or more for positive net value across every stated life and density."
        )));
    }
    Ok((result, next))
}

fn dec(x: Ratio) -> String {
    let mut places = 0u8;
    while places < SCALE {
        if let Ok(d) = x.to_decimal(places, Rounding::TowardZero)
            && Ratio::from_decimal(d).is_ok_and(|y| y == x)
        {
            return d.to_string();
        }
        places += 1;
    }
    x.to_decimal(SCALE, Rounding::HalfEven)
        .map(|d| d.to_string())
        .unwrap_or_default()
}

fn auf_text(x: Ratio) -> String {
    dec(x)
}
