//! BD-238. Two equal responses can still describe the wrong offer. Check each
//! against the registered terms, without calling the CLI or trusting either
//! consumer's price, discount factor, sign or displayed break-even year.

use super::Advice;
use fwaste_wire::exact::Decimal;
use serde_json::{Value, json};
use std::cmp::Ordering;

type Check<T> = Result<T, &'static str>;
const TONS: i128 = 100_000;
const SCALE: i128 = 1_000_000_000_000_000_000; // units per cent
const LIMIT: i128 = 1_000_000; // cents, above every registered probe and cut

struct Offer {
    years: u32,
    life: (u32, u32),
    rate: i128,  // percent
    high: i128,  // hundredths of a short ton per cy, lower end is always 40
    cost: i128,  // cents per short ton
    value: i128, // thousandths of a dollar per cy
}

fn decimal(amount: i128, scale: u8) -> Check<String> {
    Decimal::new(amount, scale)
        .map(|d| d.to_string())
        .map_err(|_| "invalid registered quantity")
}

fn input(amount: i128, scale: u8) -> Check<String> {
    Ok(decimal(amount, scale)?
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned())
}

struct Net {
    sign: Ordering,
    lower: i128,
    upper: i128,
}

fn range(lo: i128, hi: i128, places: u8) -> Check<Value> {
    Ok(json!({"lo":decimal(lo, places)?, "hi":decimal(hi, places)?}))
}

impl Net {
    fn money(&self) -> Check<Value> {
        range(self.lower, self.upper, 2)
    }
}

// Bound the discount for one half-hundredth of a year. Its 200th power
// is 100/(100+rate). All products before division are at most SCALE².
// Stop with the previous bracket if rounding obscures a comparison.
fn half_step(rate: i128) -> (i128, i128) {
    let (mut low, mut high) = (0_i128, SCALE);
    while high - low > 1 {
        let mid = low.midpoint(high);
        let (mut lo, mut hi) = (SCALE, SCALE);
        for _ in 0..200 {
            lo = lo * mid / SCALE;
            hi = (hi * mid + SCALE - 1) / SCALE;
        }
        if hi * (100 + rate) < 100 * SCALE {
            low = mid;
        } else if lo * (100 + rate) > 100 * SCALE {
            high = mid;
        } else {
            break;
        }
    }
    (low, high)
}

impl Offer {
    fn for_case(name: &str) -> Check<(Self, i128)> {
        let (family, cents) = match name {
            "e124" | "restored" => ("normal", 4500),
            _ => {
                let (family, s) = name.split_once('-').ok_or("missing offer family")?;
                (family, s.parse().map_err(|_| "invalid registered price")?)
            }
        };
        let (years, life, rate, high, cost, value) = match family {
            "flat" => (5, (8, 20), 0, 40, 500, 32_000),
            "density" => (5, (8, 20), 0, 80, 500, 32_000),
            "normal" => (5, (8, 20), 7, 40, 500, 32_000),
            "common" => (1, (1, 1), 7, 40, 500, 32_000),
            "today" => (1, (0, 10), 7, 40, 500, 32_000),
            "term" => (200, (0, 200), 0, 40, 500, 32_000),
            "tail" => (200, (0, 200), 25, 40, 500, 32_000),
            "tiny" => (5, (8, 20), 0, 40, 0, 1),
            "wide" => (3, (3, 12), 3, 85, 925, 17_500),
            _ => return Err("unknown offer family"),
        };
        if !(1..=LIMIT).contains(&cents) {
            return Err("registered price outside the reviewed range");
        }
        Ok((
            Self {
                years,
                life,
                rate,
                high,
                cost,
                value,
            },
            cents,
        ))
    }

    /// Undiscounted displacement in cents, before dividing by the density
    /// in hundredths of a ton per cubic yard.
    fn charge(&self) -> i128 {
        i128::from(self.years) * TONS * self.value * 10
    }

    /// Bring each payment and the one displacement charge back a year at a
    /// time. Round the two ends outwards, including negative cash flows.
    /// The largest intermediate is below 10^34: at most 200 payments of
    /// 100,000 tons at 10^6 cents, scaled by 10^18 and multiplied by 100.
    /// Only the fixed inventory supplies operands, never a captured amount.
    fn present(&self, annual: i128, debit: i128, life: u32, density: i128) -> (i128, i128) {
        let payment = annual * SCALE;
        let charge = debit * SCALE;
        let (mut lo, mut hi) = (0_i128, 0_i128);
        for year in (0..=life.max(self.years)).rev() {
            if year > 0 && year <= self.years {
                lo += payment;
                hi += payment;
            }
            if year == life {
                lo += (-charge).div_euclid(density);
                hi -= charge / density;
            }
            if year > 0 {
                lo = (lo * 100).div_euclid(100 + self.rate);
                hi = -(-hi * 100).div_euclid(100 + self.rate);
            }
        }
        // A finite positive annuity earns strictly less than a perpetuity.
        // At 25% over 200 years the missing tail can be smaller than one
        // unit of SCALE. A perpetuity tying today's debit proves a loss.
        if self.rate > 0 && payment > 0 {
            let cap = -(-payment * 100).div_euclid(self.rate);
            hi = hi.min(if life == 0 {
                cap - charge / density
            } else {
                cap
            });
        }
        (lo, hi)
    }

    fn net(&self, cents: i128, life: u32, density: i128) -> Check<Net> {
        let payment = (cents - self.cost) * TONS;
        let charge = self.charge();
        let (lo, hi) = self.present(payment, charge, life, density);
        let sign = if lo > 0 {
            Ordering::Greater
        } else if hi < 0
            || payment <= 0
            || (life == 0 && self.rate > 0 && payment * 100 * density <= charge * self.rate)
        {
            Ordering::Less
        } else if lo == 0 && hi == 0 {
            Ordering::Equal
        } else {
            return Err("cannot establish the sign of the registered offer");
        };
        Ok(Net {
            sign,
            lower: lo.div_euclid(SCALE),
            upper: -(-hi).div_euclid(SCALE),
        })
    }

    fn components(&self, card: &Value, offer: (i128, i128)) -> Check<()> {
        let (lo, hi) = self.present(1, 0, 0, 1);
        let unit = SCALE / 100_000_000;
        let annuity = range(lo / unit, -(-hi).div_euclid(unit), 8)?;
        let value = range(offer.0.div_euclid(SCALE), -(-offer.1).div_euclid(SCALE), 2)?;
        // The highest density consumes the least space. Value the full
        // volume before rounding either projection to hundredths.
        let by_density = |x: i128| range(x / self.high, -(-x).div_euclid(40), 2);
        let space = by_density(i128::from(self.years) * TONS * 10_000)?;
        let displaced = by_density(self.charge())?;
        if card["annuity_factor"] != annuity
            || card["offer_pv"] != value
            || card["airspace_cy"] != space
            || card["displaced_value"] != displaced
        {
            return Err("quote annuity, offer, airspace or displacement differs");
        }
        Ok(())
    }

    /// At each half hundredth compare the discounted charge with the
    /// unrounded offer. The first strict gain gives the displayed year.
    /// The fixed inventory has no half-hundredth ties and every displayed
    /// root is below 200. Refuse an unresolved comparison or missing root.
    fn threshold(&self, offer: (i128, i128), density: i128) -> Check<String> {
        let (a, b) = half_step(self.rate);
        let (mut lo, mut hi) = (SCALE, SCALE);
        for tick in 1..=40_001 {
            lo = lo * a / SCALE;
            hi = (hi * b + SCALE - 1) / SCALE;
            if tick % 2 == 0 {
                continue;
            }
            if offer.0 * density > hi * self.charge() {
                return decimal(tick / 2, 2);
            }
            if offer.1 * density >= lo * self.charge() {
                return Err("cannot resolve the registered break-even year");
            }
        }
        Err("registered break-even year outside the reviewed range")
    }

    /// The net increases with price. Verify the first qualifying whole cent
    /// by searching the positive price grid independently of the reported cuts.
    fn first(&self, life: u32, density: i128, strict: bool) -> Check<i128> {
        let (mut low, mut high) = (1, LIMIT);
        if !self.net(high, life, density)?.sign.is_gt() {
            return Err("price grid does not cover this offer");
        }
        while low < high {
            let m = low.midpoint(high);
            let sign = self.net(m, life, density)?.sign;
            if sign.is_lt() || (strict && sign.is_eq()) {
                low = m + 1;
            } else {
                high = m;
            }
        }
        Ok(low)
    }
}

pub(super) fn check(name: &str, advice: Advice, card: &Value) -> Check<()> {
    let (p, price) = Offer::for_case(name)?;
    let (lo, hi) = p.life;
    let inputs = json!({
        "tons_per_year":TONS.to_string(), "price_per_st":input(price,2)?,
        "variable_cost_per_st":input(p.cost,2)?, "rate":input(p.rate,2)?,
        "years":p.years.to_string(), "life_years":{"lo":lo.to_string(),"hi":hi.to_string()},
        "auf_st_per_cy":{"lo":"0.4","hi":input(p.high,2)?},
    });
    if card["inputs"] != inputs
        || card["lambda"]["per_cy"] != input(p.value, 3)?
        || card["lambda"]["certified"] != false
        || card["basis"] != "ContributionPerCy"
    {
        return Err("quote inputs, price, basis or displacement differ from the registered offer");
    }
    let last_loss = p.first(hi, p.high, false)? - 1;
    let loss = if last_loss == 0 {
        Value::Null
    } else {
        json!(decimal(last_loss, 2)?)
    };
    if card["robust_accept_price_per_st"] != decimal(p.first(lo, 40, false)?, 2)?
        || card["first_profitable_price_per_st"] != decimal(p.first(lo, 40, true)?, 2)?
        || card.get("never_accept_at_or_below_per_st") != Some(&loss)
    {
        return Err("quote break-even, profitable or strict loss price differs");
    }
    let worst = p.net(price, lo, 40)?;
    let best = p.net(price, hi, p.high)?;
    if card["net_pv"] != json!({"worst":worst.money()?, "best":best.money()?}) {
        return Err("quote present values differ from the registered cash flows");
    }
    let offer = p.present((price - p.cost) * TONS, 0, 0, 1);
    p.components(card, offer)?;
    let mut flips = card["flips"]
        .as_array()
        .ok_or("missing quote flips")?
        .iter();
    if p.rate > 0 && price > p.cost {
        for d in std::iter::once(40).chain((p.high != 40).then_some(p.high)) {
            if p.net(price, 0, d)?.sign.is_gt() {
                continue;
            }
            let inside = p.net(price, lo, d)?.sign.is_lt() && p.net(price, hi, d)?.sign.is_gt();
            let flip = flips.next().ok_or("missing quote threshold")?;
            if flip["variable"] != "life_years"
                || flip["auf_st_per_cy"] != input(d, 2)?
                || flip["inside_life_set"] != inside
                || flip["t_star_years"] != p.threshold(offer, d)?
                || matches!(advice, Advice::Life(t) if flip["t_star_years"] != t)
            {
                return Err("quote threshold disagrees with the allowed lives or measurement");
            }
        }
    }
    if flips.next().is_some() {
        return Err("unexpected quote threshold");
    }
    Ok(())
}
