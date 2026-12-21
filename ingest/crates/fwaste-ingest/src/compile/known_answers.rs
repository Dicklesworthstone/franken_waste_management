//! BD-024 §57.12. Arithmetic for the active twin cases.
//!
//! The register and the expected answers stay in the main workspace. The
//! ingest process receives only the selected inputs and, for the two archive
//! cases, a digest-bound projection of original rows. No network or file I/O.
use super::adapters::{metric_tonnes_to_short_tons, short_tons_to_metric_tonnes};
use super::cumulative::{
    AnnualTableInput, ContradictionKind, DisposalTable, FacilityYearTotal, IntervalOrder,
    MethodMember, MethodScope, ObservationLineage, QtyMethod, RationalInterval as Range,
    compare_life_intervals, compile_cumulative_disposal, compute_remaining_and_life,
    convert_volume_to_mass_with_auf, exact_sorted_quantile, intersect_method_members,
};
use crate::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use fwaste_core::ratio::Ratio;
use fwaste_core::time::{Date, TxTime};
use fwaste_wire::exact::Decimal;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub id: String,
    pub revision: u32,
    inputs: Inputs,
    archive: Option<String>,
}

// Input names encode the units. Reject unused fields, especially "expected".
#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Inputs {
    Cumulative {
        capacity_mt: Decimal,
        historic_mt: Decimal,
        annual_total_mt: Decimal,
        annual_mt: Decimal,
    },
    Intersection {
        capacity_mt: Decimal,
        plus_minus: Decimal,
        disposed_mt: Decimal,
        annual_mt: Decimal,
        low_t_cy: Option<Decimal>,
        high_t_cy: Option<Decimal>,
        state_mcy: Decimal,
    },
    Ordering {
        base_low_yr: Decimal,
        base_high_yr: Decimal,
        far_low_yr: Decimal,
        far_high_yr: Decimal,
        near_low_yr: Decimal,
        near_high_yr: Decimal,
    },
    California {
        basis: String,
        release: String,
        source: String,
        capacity_band: Decimal,
        min_a3_t: Decimal,
        low_st_cy: Decimal,
        high_st_cy: Decimal,
        comparison_sha256: String,
    },
    Texas {
        source: String,
        through: String,
        seed: String,
        draws: String,
        cohort_sha256: String,
    },
}

#[derive(Debug, Default)]
pub struct Calculation {
    /// Reduced rational strings until the separate display check.
    pub values: BTreeMap<&'static str, String>,
    /// A disjoint pair keeps its four exact endpoints alongside the refusal.
    pub refusal: Option<IngestRefusal>,
}

fn checked<T, E: std::fmt::Display>(value: Result<T, E>) -> IngestResult<T> {
    value.map_err(|e| IngestError::Usage(e.to_string()))
}

fn require(condition: bool, reason: &'static str) -> IngestResult<()> {
    if !condition {
        return Err(IngestRefusal::new(codes::REF_SEMANTIC_DRIFT, reason).into());
    }
    Ok(())
}

fn ratio(d: Decimal) -> IngestResult<Ratio> {
    checked(Ratio::from_decimal(d))
}

fn sum(values: impl IntoIterator<Item = Ratio>) -> IngestResult<Ratio> {
    values
        .into_iter()
        .try_fold(Ratio::ZERO, |acc, v| checked(acc.checked_add(v)))
}

fn capacity(c: Ratio, band: Ratio) -> IngestResult<Range> {
    require(
        c > Ratio::ZERO && (Ratio::ZERO..=Ratio::ONE).contains(&band),
        "invalid capacity band",
    )?;
    let half = checked(c.checked_mul(band))?;
    Range::new(checked(c.checked_sub(half))?, checked(c.checked_add(half))?)
}

fn member(
    id: &str,
    interval: Range,
    method: QtyMethod,
    source: &str,
) -> IngestResult<MethodMember> {
    let wire = interval.to_quantity_interval(12, "Mt", "as_disposed")?;
    require(wire.as_rational()? == interval, "inexact method endpoint")?;
    Ok(MethodMember {
        site_id: id.into(),
        interval: wire,
        lineage: ObservationLineage {
            reporter: source.into(),
            submission_id: source.into(),
            source_snapshot: "B4".into(),
            method,
            scope: MethodScope::SiteDirect,
            vintage_year: 2023,
            t3_isolated: false,
        },
    })
}

fn intersection(
    id: &str,
    c: Range,
    used: Range,
    rate: Range,
    state: Range,
) -> IngestResult<Calculation> {
    let (_, raw, _) = compute_remaining_and_life(id, c, used, rate, "Mt", "as_disposed", 12)?;
    let federal = Range::new(Ratio::ZERO.max(raw.lo), raw.hi)?;
    let a = member(
        id,
        federal,
        QtyMethod::GhgrpCapacityMinusCumulative,
        "federal",
    )?;
    let b = member(id, state, QtyMethod::StateReported, "state")?;
    let mut result = Calculation::default();
    match intersect_method_members(&a, &b, 12) {
        Ok(q) => {
            let joint = q.as_rational()?;
            let life = joint.checked_div_positive(rate)?;
            result.values.extend([
                ("low_mt", joint.lo.to_string()),
                ("high_mt", joint.hi.to_string()),
                ("low_yr", life.lo.to_string()),
                ("high_yr", life.hi.to_string()),
            ]);
        }
        Err(IngestError::Refused(r)) if r.code == codes::REF_EMPTY_INTERSECTION => {
            result.values.extend([
                ("federal_low_mt", federal.lo.to_string()),
                ("federal_high_mt", federal.hi.to_string()),
                ("state_low_mt", state.lo.to_string()),
                ("state_high_mt", state.hi.to_string()),
                ("refusal", r.code_str()),
                ("exit", r.exit().code().to_string()),
            ]);
            result.refusal = Some(r);
        }
        Err(e) => return Err(e),
    }
    Ok(result)
}

fn cumulative(
    c: Decimal,
    hist: Decimal,
    annual: Decimal,
    rate: Decimal,
) -> IngestResult<Calculation> {
    // The fixture has two aggregate masses, not two individual annual rates.
    // Use distinct keys for the two table totals in the union.
    let row = |table, year, mt| -> IngestResult<FacilityYearTotal> {
        let mass = checked(ratio(mt)?.checked_mul(checked(Ratio::int(1_000_000))?))?;
        let tonnes = checked(mass.to_decimal(12, fwaste_core::ratio::Rounding::HalfEven))?;
        require(ratio(tonnes)? == mass, "mass scale lost precision")?;
        Ok(FacilityYearTotal {
            facility_id: "B4".into(),
            table,
            year,
            method: "aggregate".into(),
            reporting_vintage: 2023,
            t3_isolated: false,
            tons: tonnes,
        })
    };
    let (_, mass) = compile_cumulative_disposal(
        "B4",
        &[row(DisposalTable::Historic, 2009, hist)?],
        AnnualTableInput::AnnualRows(&[row(DisposalTable::Annual, 2023, annual)?]),
    )?;
    let used = mass.checked_div_positive(Range::exact_ratio(checked(Ratio::int(1_000_000))?))?;
    let (_, remaining, life) = compute_remaining_and_life(
        "B4",
        Range::exact_decimal(c)?,
        used,
        Range::exact_decimal(rate)?,
        "Mt",
        "as_disposed",
        12,
    )?;
    let life = life
        .ok_or_else(|| IngestRefusal::new(codes::REF_QUARANTINED, "negative remaining balance"))?;
    let mut result = Calculation::default();
    result.values.extend([
        ("remaining_mt", remaining.lo.to_string()),
        ("life_yr", life.lo.to_string()),
    ]);
    Ok(result)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Projection {
    sources: BTreeMap<String, String>,
    sites: Vec<Site>,
    captured_at: Option<String>,
    resamples: Option<Vec<Vec<usize>>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Site {
    site_id: String,
    capacity_t: Decimal,
    historic: Vec<FacilityYearTotal>,
    annual: Vec<FacilityYearTotal>,
    day: Option<String>,
    state_st: Option<Decimal>,
    state_cy: Option<Decimal>,
}

fn projection(archive: Option<&str>, digest: &str) -> IngestResult<Projection> {
    let raw = archive
        .ok_or_else(|| IngestRefusal::new(codes::REF_NO_SNAPSHOT, "missing archive projection"))?;
    if format!("{:x}", Sha256::digest(raw.as_bytes())) != digest {
        return Err(
            IngestRefusal::new(codes::REF_CAS_MISMATCH, "archive projection changed").into(),
        );
    }
    let data: Projection = serde_json::from_str(raw)
        .map_err(|_| IngestRefusal::new(codes::REF_QUARANTINED, "invalid archive projection"))?;
    require(
        !data.sources.is_empty()
            && data
                .sources
                .values()
                .all(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())),
        "missing archive digests",
    )?;
    let mut ids = BTreeSet::new();
    require(
        !data.sites.is_empty() && data.sites.iter().all(|s| ids.insert(&s.site_id)),
        "duplicate or missing site",
    )?;
    Ok(data)
}

fn history(s: &Site) -> IngestResult<(BTreeMap<u16, Ratio>, Range)> {
    let (compilation, used) = compile_cumulative_disposal(
        &s.site_id,
        &s.historic,
        AnnualTableInput::AnnualRows(&s.annual),
    )?;
    if !compilation.quarantined_duplicates.is_empty() {
        return Err(
            IngestRefusal::new(codes::REF_QUARANTINED, "conflicting disposal totals").into(),
        );
    }
    let mut years = BTreeMap::new();
    for row in s.historic.iter().chain(&s.annual) {
        require(
            row.facility_id == s.site_id
                && row.reporting_vintage == 2023
                && !row.t3_isolated
                && row.year <= 2023,
            "foreign disposal row or vintage",
        )?;
        years.insert(row.year, ratio(row.tons)?);
    }
    require(
        s.annual.iter().any(|r| r.year == 2023)
            && years
                .first_key_value()
                .is_some_and(|(&first, _)| years.len() == usize::from(2024 - first))
            && used == Range::exact_ratio(sum(years.values().copied())?),
        "incomplete or inconsistent history",
    )?;
    Ok((years, used))
}

// Check every site, even when aggregate order statistics would survive a
// swapped join. Only this digest of the site-level results leaves the process.
fn site_digest(rows: &[Vec<String>]) -> IngestResult<String> {
    let encoded = checked(serde_json::to_vec(rows))?;
    Ok(format!("sha256:{:x}", Sha256::digest(encoded)))
}

fn texas(data: Projection) -> IngestResult<Calculation> {
    let draws = data
        .resamples
        .ok_or_else(|| IngestRefusal::new(codes::REF_NO_SNAPSHOT, "missing resamples"))?;
    require(
        draws.len() == 2000 && data.captured_at.is_none(),
        "wrong P02 resampling design",
    )?;
    let mut values = Vec::new();
    let mut negatives = 0;
    let mut trace = Vec::new();
    for site in &data.sites {
        let hist_only = compile_cumulative_disposal(
            &site.site_id,
            &site.historic,
            AnnualTableInput::OmittedHistOnly,
        );
        require(
            matches!(hist_only,Err(IngestError::Refused(r))
            if r.code == codes::REF_HIST_ONLY_CUMULATIVE && r.exit().code() == 3),
            "historical table alone must refuse",
        )?;
        let (years, used) = history(site)?;
        let state = site
            .state_st
            .ok_or_else(|| IngestRefusal::new(codes::REF_QUARANTINED, "missing state tons"))?;
        let state = short_tons_to_metric_tonnes(ratio(state)?)?;
        require(
            state > Ratio::ZERO && site.day.is_none() && site.state_cy.is_none(),
            "invalid state tons",
        )?;
        // Texas fiscal year ends August 31. Extrapolate eight months at the
        // last observed rate. Keep both negative and nonnegative C-W in the sample.
        let recent = years[&2023];
        let extra = checked(recent.checked_mul(checked(Ratio::new(8, 12))?))?;
        let (eval, balance, _) = compute_remaining_and_life(
            &site.site_id,
            Range::exact_decimal(site.capacity_t)?,
            used.checked_add(Range::exact_ratio(extra))?,
            Range::exact_ratio(recent),
            "t",
            "as_disposed",
            6,
        )?;
        let negative = balance.hi < Ratio::ZERO;
        require(
            eval.negative_remaining_flagged == negative
                && eval
                    .contradictions
                    .iter()
                    .any(|c| c.kind == ContradictionKind::NegativeRemaining)
                    == negative,
            "balance and contradiction disagree",
        )?;
        if negative {
            negatives += 1;
        }
        let relative = checked(balance.lo.checked_div(state))?;
        trace.push(vec![
            site.site_id.clone(),
            used.lo.to_string(),
            extra.to_string(),
            balance.lo.to_string(),
            relative.to_string(),
        ]);
        values.push(relative);
    }
    // The indices address the original CSV order. Sort the full sample last.
    let mut medians = Vec::with_capacity(draws.len());
    for draw in draws {
        require(
            draw.len() == values.len() && draw.iter().all(|&i| i < values.len()),
            "invalid resampling indices",
        )?;
        let mut sample: Vec<_> = draw.into_iter().map(|i| values[i]).collect();
        sample.sort_unstable();
        medians.push(exact_sorted_quantile(&sample, 1, 2)?);
    }
    medians.sort_unstable();
    values.sort_unstable();
    let mut result = Calculation::default();
    result.values.extend([
        ("sites", values.len().to_string()),
        ("site_results_sha256", site_digest(&trace)?),
        ("hist_only_refusals", trace.len().to_string()),
        ("negatives", negatives.to_string()),
        ("p25", exact_sorted_quantile(&values, 1, 4)?.to_string()),
        ("p50", exact_sorted_quantile(&values, 1, 2)?.to_string()),
        ("p75", exact_sorted_quantile(&values, 3, 4)?.to_string()),
        ("low", medians[49].to_string()),
        ("high", medians[1949].to_string()),
    ]);
    Ok(result)
}

fn disjoint(lives: &[Range]) -> usize {
    lives
        .iter()
        .enumerate()
        .map(|(i, &a)| {
            lives[i + 1..]
                .iter()
                .filter(|&&b| compare_life_intervals(a, b) != IntervalOrder::Indeterminate)
                .count()
        })
        .sum()
}

fn california(
    data: Projection,
    band: Ratio,
    density: Range,
    threshold: Ratio,
) -> IngestResult<Calculation> {
    let captured = data
        .captured_at
        .ok_or_else(|| IngestRefusal::new(codes::REF_NO_SNAPSHOT, "missing SWIS observation"))?;
    checked(TxTime::parse(&captured))?;
    require(
        data.resamples.is_none() && threshold >= Ratio::ZERO,
        "invalid B4 comparison",
    )?;
    let mut densities = Vec::new();
    let mut trace = Vec::new();
    let mut fed = Vec::new();
    let mut state = Vec::new();
    let mut joint = Vec::new();
    for site in &data.sites {
        let (years, _) = history(site)?;
        let day = checked(Date::parse(site.day.as_deref().unwrap_or_default()))?;
        let year = day.year();
        require(
            year >= 2019
                && day.to_string().as_str() <= captured.as_str()
                && site.state_st.is_none(),
            "invalid observation date or basis",
        )?;
        let cy = site
            .state_cy
            .ok_or_else(|| IngestRefusal::new(codes::REF_QUARANTINED, "missing state volume"))?;
        let cy = ratio(cy)?;
        require(cy > Ratio::ZERO, "nonpositive state volume")?;
        let recent = years.range(2021..);
        require(recent.clone().count() == 3, "incomplete three-year rate")?;
        let rate = checked(sum(recent.map(|(_, v)| *v))?.checked_div(checked(Ratio::int(3))?))?;
        // Preserve B4's day/365 convention, including its omission of any
        // unobserved full years between 2023 and the year of the SWIS reading.
        let start = checked(Date::new(year, 1, 1))?;
        let ordinal = i128::from(day.days_since_epoch() - start.days_since_epoch() + 1);
        let year = checked(u16::try_from(year))?;
        let partial = checked(
            years
                .get(&year)
                .copied()
                .unwrap_or(rate)
                .checked_mul(checked(Ratio::new(ordinal, 365))?),
        )?;
        let used = sum(years.range(..year).map(|(_, v)| *v).chain([partial]))?;
        let c = ratio(site.capacity_t)?;
        let remaining = checked(c.checked_sub(used))?;
        let implied = checked(metric_tonnes_to_short_tons(remaining)?.checked_div(cy))?;
        densities.push(implied);
        let mut row = vec![
            site.site_id.clone(),
            remaining.to_string(),
            rate.to_string(),
            implied.to_string(),
        ];
        if remaining <= Ratio::ZERO || rate <= threshold {
            trace.push(row);
            continue;
        }
        let a = Range::exact_ratio(rate);
        let (_, federal, _) = compute_remaining_and_life(
            &site.site_id,
            capacity(c, band)?,
            Range::exact_ratio(used),
            a,
            "t",
            "as_disposed",
            6,
        )?;
        let f = Range::new(federal.lo.max(Ratio::ZERO), federal.hi)?.checked_div_positive(a)?;
        let mass = convert_volume_to_mass_with_auf(Range::exact_ratio(cy), Some(density), false)?;
        let s = Range::new(
            short_tons_to_metric_tonnes(mass.lo)?,
            short_tons_to_metric_tonnes(mass.hi)?,
        )?
        .checked_div_positive(a)?;
        fed.push(f);
        state.push(s);
        row.extend([f.lo, f.hi, s.lo, s.hi].map(|v| v.to_string()));
        trace.push(row);
        if let Some(both) = f.intersect(s) {
            joint.push(both);
        }
    }
    densities.sort_unstable();
    let n = joint.len();
    let mut result = Calculation::default();
    result.values.extend([
        ("unit", "st/cy".into()),
        ("site_results_sha256", site_digest(&trace)?),
        ("sites", densities.len().to_string()),
        ("p50", exact_sorted_quantile(&densities, 1, 2)?.to_string()),
        ("eligible", fed.len().to_string()),
        ("empty", (fed.len() - n).to_string()),
        ("survivors", n.to_string()),
        ("pairs", (n * n.saturating_sub(1) / 2).to_string()),
        ("robust", disjoint(&joint).to_string()),
        ("federal_robust", disjoint(&fed).to_string()),
        ("state_robust", disjoint(&state).to_string()),
    ]);
    Ok(result)
}

/// Execute one selected, active input. Dispatch on revision as well as id
/// so matching amounts can never activate an older interpretation.
pub fn evaluate(request: Request) -> IngestResult<Calculation> {
    let archive = request.archive.as_deref();
    let bad_revision = || IngestRefusal::new(541, "unknown twin KA, revision or input set");
    if archive.is_some() && !matches!(request.id.as_str(), "KA-WST-76" | "KA-WST-92") {
        return Err(bad_revision().into());
    }
    match (request.id.as_str(), request.revision, request.inputs) {
        (
            "KA-WST-63",
            1,
            Inputs::Cumulative {
                capacity_mt,
                historic_mt,
                annual_total_mt,
                annual_mt,
            },
        ) => cumulative(capacity_mt, historic_mt, annual_total_mt, annual_mt),
        (
            "KA-WST-64" | "KA-WST-64b" | "KA-WST-64c",
            1,
            Inputs::Intersection {
                capacity_mt,
                plus_minus,
                disposed_mt,
                annual_mt,
                low_t_cy,
                high_t_cy,
                state_mcy,
            },
        ) => {
            let density = match (low_t_cy, high_t_cy) {
                (Some(lo), Some(hi)) => Some(Range::from_decimals(lo, hi)?),
                _ => None,
            };
            let state =
                convert_volume_to_mass_with_auf(Range::exact_decimal(state_mcy)?, density, false)?;
            intersection(
                &request.id,
                capacity(ratio(capacity_mt)?, ratio(plus_minus)?)?,
                Range::exact_decimal(disposed_mt)?,
                Range::exact_decimal(annual_mt)?,
                state,
            )
        }
        (
            "KA-WST-65",
            1,
            Inputs::Ordering {
                base_low_yr,
                base_high_yr,
                far_low_yr,
                far_high_yr,
                near_low_yr,
                near_high_yr,
            },
        ) => {
            let base = Range::from_decimals(base_low_yr, base_high_yr)?;
            let mut result = Calculation::default();
            for (key, lo, hi) in [
                ("far", far_low_yr, far_high_yr),
                ("near", near_low_yr, near_high_yr),
            ] {
                let other = Range::from_decimals(lo, hi)?;
                require(
                    base.lo >= Ratio::ZERO && other.lo >= Ratio::ZERO,
                    "negative life",
                )?;
                result
                    .values
                    .insert(key, format!("{:?}", compare_life_intervals(base, other)));
            }
            Ok(result)
        }
        (
            "KA-WST-76",
            2,
            Inputs::California {
                basis,
                release,
                source,
                capacity_band,
                min_a3_t,
                low_st_cy,
                high_st_cy,
                comparison_sha256,
            },
        ) => {
            if basis != "st/cy" {
                return Err(IngestRefusal::new(
                    codes::REF_NO_AUF_CONVERSION,
                    "rev 2 requires st/cy",
                )
                .into());
            }
            require(
                source == "B4" && release == "2026-11-30",
                "wrong California target",
            )?;
            california(
                projection(archive, &comparison_sha256)?,
                ratio(capacity_band)?,
                Range::from_decimals(low_st_cy, high_st_cy)?,
                ratio(min_a3_t)?,
            )
        }
        (
            "KA-WST-92",
            1,
            Inputs::Texas {
                source,
                through,
                seed,
                draws,
                cohort_sha256,
            },
        ) => {
            require(
                source == "P02" && through == "2024-08-31" && seed == "20261130" && draws == "2000",
                "wrong Texas protocol",
            )?;
            texas(projection(archive, &cohort_sha256)?)
        }
        _ => Err(bad_revision().into()),
    }
}
