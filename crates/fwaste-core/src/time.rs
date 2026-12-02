//! Time (ADR-CORE-07; INV-CORE-5; INV-P13). Every claim has a valid-time interval and a transaction time ("as known
//! at"); per-year rates declare a [`YearBasis`]; a read at an as-known-at cut never sees later knowledge.

use crate::ratio::Ratio;
use crate::refusal::{RefCode, Refusal};
use crate::{CoreError, CoreResult};
use serde::de::{self, Deserialize, Deserializer};
use serde::{Serialize, Serializer};
use std::collections::BTreeMap;
use std::fmt;

/// A proleptic Gregorian calendar date, years 1–9999.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    y: i32,
    m: u8,
    d: u8,
}

fn days_in_month(y: i32, m: u8) -> u8 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        _ => 28,
    }
}

impl Date {
    pub fn new(y: i32, m: u8, d: u8) -> CoreResult<Date> {
        if !(1..=9999).contains(&y) || !(1..=12).contains(&m) || d == 0 || d > days_in_month(y, m) {
            return Err(CoreError::Invalid(format!(
                "{y:04}-{m:02}-{d:02} is not a date"
            )));
        }
        Ok(Date { y, m, d })
    }

    /// `YYYY-MM-DD`.
    pub fn parse(s: &str) -> CoreResult<Date> {
        let b = s.as_bytes();
        let shape = b.len() == 10
            && b.iter().enumerate().all(|(i, c)| match i {
                4 | 7 => *c == b'-',
                _ => c.is_ascii_digit(),
            });
        if !shape {
            return Err(CoreError::Invalid(format!("{s:?} is not YYYY-MM-DD")));
        }
        let n = |r: std::ops::Range<usize>| s[r].parse::<i32>().unwrap_or(-1);
        let (m, d) = (n(5..7), n(8..10));
        Date::new(n(0..4), m.clamp(0, 99) as u8, d.clamp(0, 99) as u8)
    }

    pub fn year(&self) -> i32 {
        self.y
    }

    pub fn month(&self) -> u8 {
        self.m
    }

    pub fn day(&self) -> u8 {
        self.d
    }

    /// The date `days` after 1970-01-01 (H. Hinnant's civil_from_days); `None` outside years 1 to 9999.
    pub fn from_days_since_epoch(days: i64) -> Option<Date> {
        let z = days.checked_add(719_468)?;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = yoe + era * 400 + i64::from(m <= 2);
        Date::new(i32::try_from(y).ok()?, m as u8, d as u8).ok()
    }

    /// Days since 1970-01-01 (H. Hinnant's days_from_civil).
    pub fn days_since_epoch(&self) -> i64 {
        let y = i64::from(self.y) - i64::from(self.m <= 2);
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let m = i64::from(self.m);
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(self.d) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// The first day of the month `months` after this date's month.
    pub fn first_of_month_plus(&self, months: i32) -> CoreResult<Date> {
        let idx = self.y * 12 + i32::from(self.m) - 1 + months;
        Date::new(idx.div_euclid(12), (idx.rem_euclid(12) + 1) as u8, 1)
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.y, self.m, self.d)
    }
}

impl Serialize for Date {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Date {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Date, D::Error> {
        Date::parse(&String::deserialize(d)?).map_err(de::Error::custom)
    }
}

/// A half-open valid-time interval `[start, end)`, `start < end`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeInterval {
    start: Date,
    end: Date,
}

impl TimeInterval {
    pub fn new(start: Date, end: Date) -> CoreResult<TimeInterval> {
        if start >= end {
            return Err(CoreError::Invalid(format!(
                "interval [{start}, {end}) is empty"
            )));
        }
        Ok(TimeInterval { start, end })
    }

    pub fn start(&self) -> Date {
        self.start
    }

    pub fn end(&self) -> Date {
        self.end
    }

    pub fn contains(&self, d: Date) -> bool {
        self.start <= d && d < self.end
    }
}

/// Transaction time: seconds since 1970-01-01T00:00:00Z, written `YYYY-MM-DDTHH:MM:SSZ`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TxTime(i64);

impl TxTime {
    pub const fn from_unix_seconds(s: i64) -> TxTime {
        TxTime(s)
    }

    pub fn unix_seconds(&self) -> i64 {
        self.0
    }

    /// `YYYY-MM-DDTHH:MM:SSZ`, the wire's `as_of` form; `None` outside years 1 to 9999.
    pub fn to_rfc3339(&self) -> Option<String> {
        let date = Date::from_days_since_epoch(self.0.div_euclid(86_400))?;
        let s = self.0.rem_euclid(86_400);
        Some(format!(
            "{date}T{:02}:{:02}:{:02}Z",
            s / 3_600,
            s / 60 % 60,
            s % 60
        ))
    }

    pub fn parse(s: &str) -> CoreResult<TxTime> {
        fwaste_wire::envelope::check_as_of(s)?;
        let date = Date::parse(&s[..10])?;
        let n = |r: std::ops::Range<usize>| s[r].parse::<i64>().unwrap_or(0);
        Ok(TxTime(
            date.days_since_epoch() * 86_400 + n(11..13) * 3_600 + n(14..16) * 60 + n(17..19),
        ))
    }
}

/// The seven clocks (ADR-CORE-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Clock {
    Event,
    Hour,
    Day,
    Week,
    Month,
    Quarter,
    Year,
}

/// How a per-year figure's year is defined (FWASTE-REF-120). A fiscal year is named for the calendar year in which
/// it ends (Texas FY2024 is 2023-09-01 to 2024-08-31). A reporting year has no implied alignment: comparing one
/// needs a stated offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum YearBasis {
    Calendar,
    Fiscal { start_month: u8 },
    Reporting,
}

/// On the wire a year basis is a string, `calendar`, `reporting` or `fiscal-MM` (start month 02–12), so no bare
/// number crosses it (GATE-CLAIM-01).
impl Serialize for YearBasis {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            YearBasis::Calendar => s.serialize_str("calendar"),
            YearBasis::Reporting => s.serialize_str("reporting"),
            YearBasis::Fiscal { start_month } => {
                s.serialize_str(&format!("fiscal-{start_month:02}"))
            }
        }
    }
}

impl<'de> Deserialize<'de> for YearBasis {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<YearBasis, D::Error> {
        let s = String::deserialize(d)?;
        match s.as_str() {
            "calendar" => Ok(YearBasis::Calendar),
            "reporting" => Ok(YearBasis::Reporting),
            _ => {
                let month = s
                    .strip_prefix("fiscal-")
                    .filter(|m| m.len() == 2 && m.bytes().all(|b| b.is_ascii_digit()))
                    .and_then(|m| m.parse::<u8>().ok())
                    .ok_or_else(|| {
                        de::Error::custom(format!(
                            "year basis {s:?} is not calendar, reporting or fiscal-MM"
                        ))
                    })?;
                YearBasis::fiscal(month).map_err(de::Error::custom)
            }
        }
    }
}

impl YearBasis {
    /// A fiscal year starting in `start_month` (2–12; a January start is the calendar year).
    pub fn fiscal(start_month: u8) -> CoreResult<YearBasis> {
        if !(2..=12).contains(&start_month) {
            return Err(CoreError::Invalid(format!(
                "fiscal start month {start_month} is not 2-12"
            )));
        }
        Ok(YearBasis::Fiscal { start_month })
    }

    /// Months from 1 January of the label year to the period's start, when the basis fixes it.
    fn start_offset(self) -> Option<i32> {
        match self {
            YearBasis::Calendar => Some(0),
            YearBasis::Fiscal { start_month } => Some(i32::from(start_month) - 1 - 12),
            YearBasis::Reporting => None,
        }
    }

    /// The valid-time period of label year `y`, when the basis fixes it.
    pub fn period(self, y: i32) -> CoreResult<Option<TimeInterval>> {
        let Some(off) = self.start_offset() else {
            return Ok(None);
        };
        let jan = Date::new(y, 1, 1)?;
        Ok(Some(TimeInterval::new(
            jan.first_of_month_plus(off)?,
            jan.first_of_month_plus(off + 12)?,
        )?))
    }
}

/// Bitemporal time (ADR-CORE-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WasteTime {
    pub valid: TimeInterval,
    pub known_at: TxTime,
    pub clock: Clock,
    pub year_basis: Option<YearBasis>,
}

/// Hours in the year a rate is spread over (KA-WST-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum YearHours {
    /// 365 days.
    H8760,
    /// 365.25 days.
    H8766,
}

impl YearHours {
    pub fn hours(self) -> i128 {
        match self {
            YearHours::H8760 => 8_760,
            YearHours::H8766 => 8_766,
        }
    }
}

/// A per-year rate (for example a first-order decay constant k, 1/yr).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AnnualRate {
    pub per_year: Ratio,
    pub year_basis: Option<YearBasis>,
}

impl AnnualRate {
    /// The hourly rate. Refused without a year basis (FWASTE-REF-120).
    pub fn per_hour(&self, year: YearHours) -> CoreResult<Ratio> {
        if self.year_basis.is_none() {
            return Err(Refusal::new(
                RefCode::Ref120,
                format!("rate {} per year states no YearBasis", self.per_year),
            )
            .into());
        }
        Ok(self.per_year.checked_div(Ratio::int(year.hours())?)?)
    }
}

/// Months by which `b`'s label-year period starts after `a`'s (INV-CORE-5): two annual series are compared only
/// with their offset known. Refused when either basis is missing, or when a reporting-year series has no stated
/// offset (FWASTE-REF-120). A stated offset that contradicts two fixed bases is invalid.
pub fn period_offset_months(
    a: Option<YearBasis>,
    b: Option<YearBasis>,
    stated: Option<i32>,
) -> CoreResult<i32> {
    let (Some(a), Some(b)) = (a, b) else {
        return Err(Refusal::new(
            RefCode::Ref120,
            "an annual series in the comparison has no YearBasis",
        )
        .into());
    };
    match (a.start_offset(), b.start_offset(), stated) {
        (Some(x), Some(y), None) => Ok(y - x),
        (Some(x), Some(y), Some(s)) if s == y - x => Ok(s),
        (Some(x), Some(y), Some(s)) => Err(CoreError::Invalid(format!(
            "stated offset {s} months contradicts {a:?} vs {b:?} ({} months)",
            y - x
        ))),
        (_, _, Some(s)) => Ok(s),
        _ => Err(Refusal::new(
            RefCode::Ref120,
            format!("{a:?} vs {b:?}: a reporting-year comparison needs a stated offset"),
        )
        .into()),
    }
}

/// One revision of a keyed value, with its bitemporal time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Revision<K, V> {
    pub key: K,
    pub value: V,
    pub time: WasteTime,
}

/// The as-known-at read (INV-P13): per key, the revision with the latest `known_at` at or before `cut` (a later
/// position breaks ties). Knowledge recorded after `cut` never appears.
pub fn as_known_at<K: Ord + Clone, V>(
    revs: &[Revision<K, V>],
    cut: TxTime,
) -> BTreeMap<K, &Revision<K, V>> {
    let mut out: BTreeMap<K, &Revision<K, V>> = BTreeMap::new();
    for r in revs.iter().filter(|r| r.time.known_at <= cut) {
        match out.get(&r.key) {
            Some(prev) if prev.time.known_at > r.time.known_at => {}
            _ => {
                out.insert(r.key.clone(), r);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_validate_and_count_days() {
        assert!(Date::new(2024, 2, 29).is_ok());
        assert!(Date::new(2023, 2, 29).is_err());
        assert!(Date::new(1900, 2, 29).is_err());
        assert!(Date::new(2000, 2, 29).is_ok());
        assert_eq!(Date::parse("1970-01-01").unwrap().days_since_epoch(), 0);
        assert_eq!(
            Date::parse("2026-12-01").unwrap().days_since_epoch(),
            20_788
        );
        for bad in ["2026-1-01", "2026-13-01", "20261201", "2026-12-32"] {
            assert!(Date::parse(bad).is_err(), "{bad}");
        }
        assert_eq!(
            TxTime::parse("2026-12-01T05:35:14Z")
                .unwrap()
                .unix_seconds(),
            20_788 * 86_400 + 5 * 3_600 + 35 * 60 + 14
        );
    }

    #[test]
    fn texas_fiscal_year_runs_september_to_august() {
        let p = YearBasis::fiscal(9).unwrap().period(2024).unwrap().unwrap();
        assert_eq!(
            (p.start().to_string(), p.end().to_string()),
            ("2023-09-01".into(), "2024-09-01".into())
        );
        assert_eq!(
            period_offset_months(
                Some(YearBasis::Calendar),
                Some(YearBasis::fiscal(9).unwrap()),
                None
            )
            .unwrap(),
            -4
        );
        assert!(YearBasis::fiscal(1).is_err());
    }

    #[test]
    fn instants_format_as_the_wire_as_of_and_parse_back() {
        let t = |s: &str| TxTime::parse(s).unwrap();
        assert_eq!(t("2027-01-15T08:00:00Z").unix_seconds(), 1_800_000_000);
        for s in [
            "1970-01-01T00:00:00Z",
            "2000-02-29T23:59:59Z",
            "2027-01-15T08:00:00Z",
            "1969-12-31T23:59:59Z",
            "0001-01-01T00:00:00Z",
            "9999-12-31T23:59:59Z",
        ] {
            assert_eq!(t(s).to_rfc3339().as_deref(), Some(s));
        }
        assert_eq!(
            TxTime::from_unix_seconds(1_800_000_000)
                .to_rfc3339()
                .as_deref(),
            Some("2027-01-15T08:00:00Z")
        );
        assert_eq!(
            TxTime::from_unix_seconds(253_402_300_800).to_rfc3339(),
            None
        );
        for d in [-719_162_i64, -1, 0, 59, 10_956, 2_932_896] {
            assert_eq!(
                Date::from_days_since_epoch(d).unwrap().days_since_epoch(),
                d
            );
        }
        assert_eq!(Date::from_days_since_epoch(-719_163), None);
    }

    proptest::proptest! {
        #[test]
        fn every_instant_in_range_round_trips(s in -62_135_596_800_i64..=253_402_300_799) {
            let t = TxTime::from_unix_seconds(s);
            proptest::prop_assert_eq!(TxTime::parse(&t.to_rfc3339().unwrap()).unwrap(), t);
        }
    }
}
