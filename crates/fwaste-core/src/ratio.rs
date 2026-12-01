//! Exact rationals over `i128` for unit conversions and residuals (ADR-CORE-01; Appendix D.1).
//!
//! A [`Ratio`] is always reduced with a positive denominator, so equal values compare equal field by field. Every
//! operation is checked: an overflow is an error, never a wrapped or rounded value. Rounding happens only in
//! [`Ratio::round`] and [`Ratio::to_decimal`], each under a named [`Rounding`] policy.

use fwaste_wire::exact::Decimal;
use serde::{Serialize, Serializer};
use std::cmp::Ordering;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArithError {
    Overflow,
    DivideByZero,
}

impl fmt::Display for ArithError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ArithError::Overflow => "exact arithmetic overflowed i128",
            ArithError::DivideByZero => "division by zero",
        })
    }
}

impl std::error::Error for ArithError {}

/// A named rounding policy (ADR-CORE-01: "a named rounding policy"; never an implicit one).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Rounding {
    HalfEven,
    HalfAwayFromZero,
    Floor,
    Ceiling,
    TowardZero,
}

/// 10^n for n ≤ 38.
pub const fn pow10(n: u8) -> i128 {
    let mut r: i128 = 1;
    let mut i = 0;
    while i < n {
        r *= 10;
        i += 1;
    }
    r
}

/// Binary GCD (shifts and subtractions; no 128-bit division). Callers never pass i128::MIN, so the result fits.
fn gcd(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.unsigned_abs(), b.unsigned_abs());
    if a == 0 || b == 0 {
        return (a | b) as i128;
    }
    let shift = (a | b).trailing_zeros();
    a >>= a.trailing_zeros();
    loop {
        b >>= b.trailing_zeros();
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        b -= a;
        if b == 0 {
            return (a << shift) as i128;
        }
    }
}

/// `num / den`, reduced, `den > 0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ratio {
    num: i128,
    den: i128,
}

impl Ratio {
    pub const ZERO: Ratio = Ratio { num: 0, den: 1 };
    pub const ONE: Ratio = Ratio { num: 1, den: 1 };

    pub fn new(num: i128, den: i128) -> Result<Ratio, ArithError> {
        if den == 0 {
            return Err(ArithError::DivideByZero);
        }
        if num == i128::MIN || den == i128::MIN {
            return Err(ArithError::Overflow);
        }
        let (num, den) = if den < 0 { (-num, -den) } else { (num, den) };
        let g = gcd(num, den);
        Ok(Ratio {
            num: num / g,
            den: den / g,
        })
    }

    pub fn int(n: i128) -> Result<Ratio, ArithError> {
        Ratio::new(n, 1)
    }

    /// The exact value of a decimal.
    pub fn from_decimal(d: Decimal) -> Result<Ratio, ArithError> {
        Ratio::new(d.mantissa(), pow10(d.scale()))
    }

    pub fn num(&self) -> i128 {
        self.num
    }

    pub fn den(&self) -> i128 {
        self.den
    }

    pub fn is_integer(&self) -> bool {
        self.den == 1
    }

    pub fn is_zero(&self) -> bool {
        self.num == 0
    }

    pub fn is_negative(&self) -> bool {
        self.num < 0
    }

    pub fn negated(self) -> Ratio {
        Ratio {
            num: -self.num,
            den: self.den,
        }
    }

    pub fn checked_add(self, o: Ratio) -> Result<Ratio, ArithError> {
        let g = gcd(self.den, o.den);
        let l = (self.den / g)
            .checked_mul(o.den)
            .ok_or(ArithError::Overflow)?;
        let a = self
            .num
            .checked_mul(l / self.den)
            .ok_or(ArithError::Overflow)?;
        let b = o.num.checked_mul(l / o.den).ok_or(ArithError::Overflow)?;
        Ratio::new(a.checked_add(b).ok_or(ArithError::Overflow)?, l)
    }

    pub fn checked_sub(self, o: Ratio) -> Result<Ratio, ArithError> {
        self.checked_add(o.negated())
    }

    pub fn checked_mul(self, o: Ratio) -> Result<Ratio, ArithError> {
        let g1 = gcd(self.num, o.den).max(1);
        let g2 = gcd(o.num, self.den).max(1);
        let n = (self.num / g1)
            .checked_mul(o.num / g2)
            .ok_or(ArithError::Overflow)?;
        let d = (self.den / g2)
            .checked_mul(o.den / g1)
            .ok_or(ArithError::Overflow)?;
        Ratio::new(n, d)
    }

    pub fn recip(self) -> Result<Ratio, ArithError> {
        if self.num == 0 {
            return Err(ArithError::DivideByZero);
        }
        Ratio::new(self.den, self.num)
    }

    pub fn checked_div(self, o: Ratio) -> Result<Ratio, ArithError> {
        self.checked_mul(o.recip()?)
    }

    /// The nearest integer under `rounding`.
    pub fn round(self, rounding: Rounding) -> i128 {
        let q = self.num.div_euclid(self.den);
        let r = self.num.rem_euclid(self.den);
        if r == 0 {
            return q;
        }
        // |q| ≤ i128::MAX / 2 whenever r ≠ 0 (den ≥ 2), so q + 1 cannot overflow.
        match rounding {
            Rounding::Floor => q,
            Rounding::Ceiling => q + 1,
            Rounding::TowardZero => {
                if self.num < 0 {
                    q + 1
                } else {
                    q
                }
            }
            Rounding::HalfEven | Rounding::HalfAwayFromZero => match r.cmp(&(self.den - r)) {
                Ordering::Less => q,
                Ordering::Greater => q + 1,
                Ordering::Equal => match rounding {
                    Rounding::HalfAwayFromZero if self.num < 0 => q,
                    Rounding::HalfAwayFromZero => q + 1,
                    _ if q % 2 == 0 => q,
                    _ => q + 1,
                },
            },
        }
    }

    /// A rounded display value at `scale` decimals. It travels beside the exact value and never replaces it
    /// (ADR-CORE-11).
    pub fn to_decimal(self, scale: u8, rounding: Rounding) -> Result<Decimal, ArithError> {
        if scale > Decimal::MAX_SCALE {
            return Err(ArithError::Overflow);
        }
        let scaled = self.checked_mul(Ratio::int(pow10(scale))?)?;
        Decimal::new(scaled.round(rounding), scale).map_err(|_| ArithError::Overflow)
    }
}

/// Compare `a/b` with `c/d` (b, d > 0) by continued fractions, which never overflows.
fn cmp_frac(a: i128, b: i128, c: i128, d: i128) -> Ordering {
    let (qa, qc) = (a.div_euclid(b), c.div_euclid(d));
    if qa != qc {
        return qa.cmp(&qc);
    }
    let (ra, rc) = (a.rem_euclid(b), c.rem_euclid(d));
    match (ra == 0, rc == 0) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        // ra/b vs rc/d, both in (0, 1): compare the reciprocals the other way round.
        (false, false) => cmp_frac(d, rc, b, ra),
    }
}

impl Ord for Ratio {
    fn cmp(&self, o: &Ratio) -> Ordering {
        cmp_frac(self.num, self.den, o.num, o.den)
    }
}

impl PartialOrd for Ratio {
    fn partial_cmp(&self, o: &Ratio) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl fmt::Display for Ratio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.den == 1 {
            write!(f, "{}", self.num)
        } else {
            write!(f, "{}/{}", self.num, self.den)
        }
    }
}

/// On the wire a rational is `{num, den}` as canonical decimal strings (ADR-CORE-11).
impl Serialize for Ratio {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Wire {
            num: String,
            den: String,
        }
        Wire {
            num: self.num.to_string(),
            den: self.den.to_string(),
        }
        .serialize(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(n: i128, d: i128) -> Ratio {
        Ratio::new(n, d).unwrap()
    }

    #[test]
    fn binary_gcd_matches_euclid() {
        fn euclid(a: i128, b: i128) -> i128 {
            let (mut a, mut b) = (a.unsigned_abs(), b.unsigned_abs());
            while b != 0 {
                (a, b) = (b, a % b);
            }
            a as i128
        }
        let xs = [
            0,
            1,
            2,
            6,
            12,
            45_359_237,
            907_184_740_000,
            1 << 100,
            i128::MAX,
            -48,
            -(1 << 90),
        ];
        for a in xs {
            for b in xs {
                assert_eq!(gcd(a, b), euclid(a, b), "gcd({a}, {b})");
            }
        }
    }

    #[test]
    fn reduces_and_normalises_sign() {
        assert_eq!(r(6, -4), r(-3, 2));
        assert_eq!((r(6, -4).num(), r(6, -4).den()), (-3, 2));
        assert_eq!(Ratio::new(1, 0), Err(ArithError::DivideByZero));
        assert_eq!(Ratio::new(i128::MIN, 1), Err(ArithError::Overflow));
    }

    #[test]
    fn rounding_policies_at_ties_and_off_ties() {
        let cases = [
            (r(5, 2), [2, 3, 2, 3, 2]),
            (r(-5, 2), [-2, -3, -3, -2, -2]),
            (r(7, 2), [4, 4, 3, 4, 3]),
            (r(-7, 3), [-2, -2, -3, -2, -2]),
        ];
        let policies = [
            Rounding::HalfEven,
            Rounding::HalfAwayFromZero,
            Rounding::Floor,
            Rounding::Ceiling,
            Rounding::TowardZero,
        ];
        for (x, want) in cases {
            for (p, w) in policies.iter().zip(want) {
                assert_eq!(x.round(*p), w, "{x} under {p:?}");
            }
        }
    }

    #[test]
    fn ordering_never_overflows() {
        let big = r(i128::MAX - 1, i128::MAX);
        let smaller = r(i128::MAX - 2, i128::MAX - 1);
        assert!(smaller < big);
        assert!(r(-1, 3) < r(-1, 4));
        assert_eq!(r(2, 4).cmp(&r(1, 2)), Ordering::Equal);
    }

    #[test]
    fn checked_arithmetic_reports_overflow() {
        assert_eq!(
            r(i128::MAX, 1).checked_add(Ratio::ONE),
            Err(ArithError::Overflow)
        );
        assert_eq!(r(1, 3).checked_add(r(1, 6)).unwrap(), r(1, 2));
        assert_eq!(r(2, 3).checked_mul(r(9, 4)).unwrap(), r(3, 2));
        assert_eq!(Ratio::ZERO.recip(), Err(ArithError::DivideByZero));
    }
}
