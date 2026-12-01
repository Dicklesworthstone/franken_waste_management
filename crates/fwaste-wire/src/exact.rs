//! Exact quantities as canonical decimal strings (ADR-CORE-11; review A02).
//!
//! JSON numbers are exact only to ±(2^53 − 1), about 9,007 t in micrograms, so every exact quantity crosses the
//! wire as a typed object `{amount, quantum, unit, basis}` whose amount and quantum are canonical decimal strings:
//! - no leading zeros, a single `0` before a fraction, `-` only for negatives (never `-0`), no `+`, no exponent;
//! - the amount's scale is fixed by its quantum (`"55.47"` with quantum `"0.01"`, `"1.10"` likewise), and the
//!   amount is a whole multiple of the quantum;
//! - a quantum is positive and has no trailing fractional zero (`"0.1"`, never `"0.10"`).
//!
//! The units and bases registries live in `fwaste-core`; here a unit and a basis are non-empty trimmed strings.

use crate::WireError;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

/// A decimal `mantissa × 10^-scale`, written and parsed only in canonical form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Decimal {
    mantissa: i128,
    scale: u8,
}

impl Decimal {
    /// The largest scale a decimal may carry (10^-18 of a unit).
    pub const MAX_SCALE: u8 = 18;

    pub fn new(mantissa: i128, scale: u8) -> Result<Decimal, WireError> {
        if scale > Decimal::MAX_SCALE {
            return Err(WireError::invalid(format!(
                "scale {scale} exceeds {}",
                Decimal::MAX_SCALE
            )));
        }
        Ok(Decimal { mantissa, scale })
    }

    pub fn mantissa(&self) -> i128 {
        self.mantissa
    }

    pub fn scale(&self) -> u8 {
        self.scale
    }

    /// Parse a canonical decimal string; anything else is rejected, never repaired.
    pub fn parse(s: &str) -> Result<Decimal, WireError> {
        let bad =
            |why: &str| WireError::invalid(format!("{s:?} is not a canonical decimal: {why}"));
        let (negative, body) = match s.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, s),
        };
        let (int, frac) = match body.split_once('.') {
            Some((i, f)) => (i, Some(f)),
            None => (body, None),
        };
        if int.is_empty() || !int.bytes().all(|b| b.is_ascii_digit()) {
            return Err(bad("the integer part must be ASCII digits"));
        }
        if int.len() > 1 && int.starts_with('0') {
            return Err(bad("leading zero"));
        }
        let frac = frac.unwrap_or("");
        if body.contains('.') && (frac.is_empty() || !frac.bytes().all(|b| b.is_ascii_digit())) {
            return Err(bad("the fraction must be one or more ASCII digits"));
        }
        let scale = u8::try_from(frac.len()).map_err(|_| bad("scale too large"))?;
        if scale > Decimal::MAX_SCALE {
            return Err(bad("scale too large"));
        }
        let digits = format!("{int}{frac}");
        // The magnitude is read unsigned: |i128::MIN| = 2^127 does not fit an i128, but i128::MIN is a value.
        let magnitude: u128 = digits
            .parse()
            .map_err(|_| bad("more digits than an i128 holds"))?;
        if negative && magnitude == 0 {
            return Err(bad("negative zero"));
        }
        let mantissa = if negative {
            0i128.checked_sub_unsigned(magnitude)
        } else {
            i128::try_from(magnitude).ok()
        }
        .ok_or_else(|| bad("outside the i128 range"))?;
        Ok(Decimal { mantissa, scale })
    }
}

impl fmt::Display for Decimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.mantissa < 0 { "-" } else { "" };
        let digits = self.mantissa.unsigned_abs().to_string();
        let scale = usize::from(self.scale);
        if scale == 0 {
            return write!(f, "{sign}{digits}");
        }
        let padded = format!("{digits:0>width$}", width = scale + 1);
        let (int, frac) = padded.split_at(padded.len() - scale);
        write!(f, "{sign}{int}.{frac}")
    }
}

impl Serialize for Decimal {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Decimal {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Decimal, D::Error> {
        let s = String::deserialize(d)?;
        Decimal::parse(&s).map_err(serde::de::Error::custom)
    }
}

/// An exact quantity on the wire: `{amount, quantum, unit, basis}`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct Exact {
    amount: Decimal,
    quantum: Decimal,
    unit: String,
    basis: String,
}

impl Exact {
    /// Build and check an exact quantity.
    pub fn new(
        amount: Decimal,
        quantum: Decimal,
        unit: &str,
        basis: &str,
    ) -> Result<Exact, WireError> {
        let e = Exact {
            amount,
            quantum,
            unit: unit.to_string(),
            basis: basis.to_string(),
        };
        e.check()?;
        Ok(e)
    }

    /// `count` quanta of `quantum` (for example 5547 × 0.01 USD/st = 55.47 USD/st).
    pub fn from_quanta(
        count: i128,
        quantum: Decimal,
        unit: &str,
        basis: &str,
    ) -> Result<Exact, WireError> {
        let mantissa = count
            .checked_mul(quantum.mantissa)
            .ok_or_else(|| WireError::invalid(format!("{count} × {quantum} overflows")))?;
        Exact::new(Decimal::new(mantissa, quantum.scale)?, quantum, unit, basis)
    }

    pub fn amount(&self) -> Decimal {
        self.amount
    }

    pub fn quantum(&self) -> Decimal {
        self.quantum
    }

    pub fn unit(&self) -> &str {
        &self.unit
    }

    pub fn basis(&self) -> &str {
        &self.basis
    }

    /// The amount as a whole number of quanta.
    pub fn quanta(&self) -> i128 {
        self.amount.mantissa / self.quantum.mantissa
    }

    fn check(&self) -> Result<(), WireError> {
        let q = self.quantum;
        if q.mantissa <= 0 {
            return Err(WireError::invalid(format!("quantum {q} must be positive")));
        }
        if q.scale > 0 && q.mantissa % 10 == 0 {
            return Err(WireError::invalid(format!(
                "quantum {q} has a trailing fractional zero"
            )));
        }
        if self.amount.scale != q.scale {
            return Err(WireError::invalid(format!(
                "amount {} has scale {}, but quantum {q} fixes scale {}",
                self.amount, self.amount.scale, q.scale
            )));
        }
        if self.amount.mantissa % q.mantissa != 0 {
            return Err(WireError::invalid(format!(
                "amount {} is not a whole multiple of quantum {q}",
                self.amount
            )));
        }
        for (what, s) in [("unit", &self.unit), ("basis", &self.basis)] {
            if s.is_empty() || s.trim() != s {
                return Err(WireError::invalid(format!(
                    "{what} {s:?} must be non-empty and trimmed"
                )));
            }
        }
        Ok(())
    }
}

impl<'de> Deserialize<'de> for Exact {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Exact, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Raw {
            amount: Decimal,
            quantum: Decimal,
            unit: String,
            basis: String,
        }
        let r = Raw::deserialize(d)?;
        Exact::new(r.amount, r.quantum, &r.unit, &r.basis).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_i128_extrema_round_trip_and_one_past_them_is_refused() {
        // Found by GATE-LEDGER-01 (BD-015): the parser had read the magnitude as an i128, so i128::MIN, which the
        // encoder writes, could not be read back.
        for m in [i128::MIN, i128::MIN + 1, -1, 0, 1, i128::MAX] {
            for scale in [0, 2, 18] {
                let d = Decimal::new(m, scale).unwrap();
                assert_eq!(Decimal::parse(&d.to_string()).unwrap(), d, "{d}");
            }
        }
        assert!(Decimal::parse("-170141183460469231731687303715884105729").is_err());
        assert!(Decimal::parse("170141183460469231731687303715884105728").is_err());
        assert!(Decimal::parse("-340282366920938463463374607431768211456").is_err());
    }

    #[test]
    fn canonical_decimals_round_trip() {
        for s in [
            "0",
            "7",
            "-7",
            "0.05",
            "-0.05",
            "55.47",
            "1.10",
            "100",
            "9007199254740993",
            "-123456789.000001",
        ] {
            let d = Decimal::parse(s).unwrap();
            assert_eq!(d.to_string(), s);
        }
        // A deterministic sweep: every (mantissa, scale) formats to a string that parses back to itself.
        let mut x: i128 = 1;
        for i in 0..2000u32 {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407)
                % 10_i128.pow(30);
            let d = Decimal::new(if i % 2 == 0 { x } else { -x }, (i % 19) as u8).unwrap();
            assert_eq!(Decimal::parse(&d.to_string()).unwrap(), d, "{d}");
        }
    }

    #[test]
    fn non_canonical_decimals_are_rejected() {
        for s in [
            "", "-", "+1", "01", "-01", "00.5", ".5", "5.", "-0", "-0.00", "1e3", "1,000", " 1",
            "1 ", "0x10", "1.2.3", "١",
        ] {
            assert!(Decimal::parse(s).is_err(), "{s:?} parsed");
        }
        assert!(
            Decimal::parse(&format!("0.{}", "1".repeat(19))).is_err(),
            "scale above 18"
        );
    }

    #[test]
    fn the_quantum_fixes_the_scale_and_divides_the_amount() {
        let cent = Decimal::parse("0.01").unwrap();
        assert!(
            Exact::new(
                Decimal::parse("55.47").unwrap(),
                cent,
                "USD/st",
                "posted_schedule"
            )
            .is_ok()
        );
        assert!(
            Exact::new(
                Decimal::parse("55.5").unwrap(),
                cent,
                "USD/st",
                "posted_schedule"
            )
            .is_err()
        );
        let twenty = Decimal::parse("20").unwrap();
        assert!(Exact::new(Decimal::parse("140").unwrap(), twenty, "lb", "scale_ticket").is_ok());
        assert!(Exact::new(Decimal::parse("150").unwrap(), twenty, "lb", "scale_ticket").is_err());
        assert!(
            Exact::new(
                Decimal::parse("1.10").unwrap(),
                Decimal::parse("0.10").unwrap(),
                "t",
                "b"
            )
            .is_err()
        );
        assert!(
            Exact::new(
                Decimal::parse("0").unwrap(),
                Decimal::parse("0").unwrap(),
                "t",
                "b"
            )
            .is_err()
        );
        assert!(
            Exact::new(
                Decimal::parse("1").unwrap(),
                Decimal::parse("1").unwrap(),
                " t",
                "b"
            )
            .is_err()
        );
        let e = Exact::from_quanta(5547, cent, "USD/st", "posted_schedule").unwrap();
        assert_eq!(e.amount().to_string(), "55.47");
        assert_eq!(e.quanta(), 5547);
    }
}
