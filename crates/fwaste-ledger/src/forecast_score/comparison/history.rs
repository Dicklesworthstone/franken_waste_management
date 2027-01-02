//! Reconstruct the first actionable monitor breach (ADR-FCST-03).
//!
//! For a target and vintage, the number of visible registrations on each
//! side and the number of visible resolutions can only grow. A pair can
//! contribute over at most one time interval. Price that interval once
//! with the same Group::add as the point-in-time monitor.

use super::{
    ForecastView, Group, LedgerError, Ratio, RawOf, Sum, Target, Vintage, arith, indexed, key,
    matching, usage,
};
use crate::forecast_score::{Monitor, MonitorStatus};
use std::collections::BTreeMap;

struct Window {
    first: ForecastView,
    start: i64,
    stop: Option<i64>,
}

fn side(registrations: &[&ForecastView], vintage: &Vintage) -> Option<Window> {
    let mut entries = registrations.to_vec();
    entries.sort_by_key(|v| (v.witness.tx_time, v.witness.seq));
    let view = *entries.first()?;
    let mut observations = matching(view, vintage);
    let visible = |r: &crate::forecast_registry::ResolutionView| {
        r.tx_time.max(r.record.published).max(r.record.retrieved)
    };
    observations.sort_by_key(|r| (visible(r), r.seq));
    let observation = *observations.first()?;
    let start = view.witness.tx_time.max(visible(observation));
    let stop = entries
        .get(1)
        .map(|v| v.witness.tx_time)
        .into_iter()
        .chain(observations.get(1).map(|r| visible(r)))
        .min();
    if stop.is_some_and(|t| t <= start) {
        return None;
    }
    let first = ForecastView {
        resolutions: vec![observation.clone()],
        ..view.clone()
    };
    Some(Window { first, start, stop })
}

fn pair(target: &Target<'_>, m: &Monitor) -> Option<(Window, Window)> {
    let a = side(target.registrations.get(m.model.as_str())?, &m.vintage)?;
    if a.first.record.baseline != m.baseline {
        return None;
    }
    Some((
        a,
        side(target.registrations.get(m.baseline.as_str())?, &m.vintage)?,
    ))
}

enum Change {
    Enter(Ratio),
    Leave(Ratio),
}

pub(in crate::forecast_score) fn first_breach(
    monitor: &Monitor,
    views: &[ForecastView],
    raw_of: &RawOf<'_>,
) -> Result<Option<(i64, MonitorStatus)>, LedgerError> {
    let mut events = BTreeMap::<i64, Vec<_>>::new();
    for target in indexed(views)?.into_values() {
        let Some((a, b)) = pair(&target, monitor) else {
            continue;
        };
        let start = a.start.max(b.start);
        let stop = a.stop.into_iter().chain(b.stop).min();
        if stop.is_some_and(|t| t <= start) {
            continue;
        }
        let mut group = Group::new(&a.first, &target.basis, &monitor.vintage);
        group.add(&a.first, true, &[&b.first], raw_of)?;
        let Some(excess) = group.differences.value else {
            continue;
        };
        let basis = key(&target.basis)?;
        events
            .entry(start)
            .or_default()
            .push((basis.clone(), Change::Enter(excess)));
        if let Some(end) = stop {
            events
                .entry(end)
                .or_default()
                .push((basis, Change::Leave(excess)));
        }
    }

    let mut active = BTreeMap::<_, Sum>::new();
    for (at, changes) in events {
        // A transaction-time read sees all the changes at a second together.
        // Never trigger a transient breach halfway through a tied timestamp.
        for (basis, change) in changes {
            match change {
                Change::Enter(x) => active.entry(basis).or_default().add(x)?,
                Change::Leave(x) => {
                    let sum = active
                        .get_mut(&basis)
                        .ok_or_else(|| usage("missing active score"))?;
                    sum.count = sum
                        .count
                        .checked_sub(1)
                        .ok_or_else(|| usage("missing active pair"))?;
                    if sum.count == 0 {
                        active.remove(&basis);
                    } else {
                        let value = sum.value.ok_or_else(|| usage("missing active sum"))?;
                        sum.value = Some(value.checked_sub(x).map_err(arith)?);
                    }
                }
            }
        }
        // Multiple eligible bases are incomparable, exactly as in evaluate_with.
        if active.len() == 1
            && let Some(total) = active.values().next()
        {
            let status = monitor.classify(total.count, total.mean()?)?;
            if matches!(status, MonitorStatus::Breached { .. }) {
                return Ok(Some((at, status)));
            }
        }
    }
    Ok(None)
}
