//! Attribution of shared AS-187 permits, holding the source join and type filter fixed.
//! Each permit can be withheld or credited to exactly one linked reporter. A site's
//! high end can therefore be incompatible with another site's high end.
use super::{Study, counted};
use fwaste_core::{CoreError, CoreResult};
use fwaste_wire::exact::Decimal;
use fwaste_wire::site::{Card, Cards, Index};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn shared(card: &Card) -> bool {
    card.excluded_for.iter().any(|r| r == "shared_permit")
}

struct Use<'a> {
    start: &'a str,
    end: Option<&'a str>,
    shared: bool,
}

/// A permit can move between sites. Where two links overlap, both sites must
/// carry the exclusion, even if one site filters the row out by permit type.
fn consistent(uses: &mut [Use<'_>]) -> bool {
    uses.sort_unstable_by_key(|u| u.start);
    let mut end = Some("");
    for (i, u) in uses.iter().enumerate() {
        let earlier = end.is_none_or(|d| d > u.start);
        let later = uses
            .get(i + 1)
            .is_some_and(|v| u.end.is_none_or(|d| d > v.start));
        if !u.shared && (earlier || later) {
            return false;
        }
        end = end.zip(u.end).map(|(a, b)| a.max(b));
    }
    true
}

/// One row means one amount throughout an edition. Its eligibility is local
/// to a reporter because another permit can change that reporter's type filter.
pub(super) fn valid_rows(cards: &Cards, index: &Index) -> bool {
    let mut numbers = BTreeMap::new();
    let mut rows = BTreeMap::new();
    let mut uses = BTreeMap::<_, Vec<Use<'_>>>::new();
    for (key, versions) in &cards.sites {
        let texas = index.hh[key].place.state == "TX";
        for (i, card) in versions.iter().enumerate() {
            let mut seen = BTreeSet::new();
            for r in &card.records {
                let id = (r.source.as_str(), r.row);
                if r.row < 2
                    || !seen.insert(id)
                    || texas != (cards.sources[&r.source].source == "tx.tceq")
                {
                    return false;
                }
                if !texas {
                    continue;
                }
                // A single edition and date define the snapshot summed below.
                let first = &card.records[0];
                let Some(name) = r.record.strip_prefix("permit ") else {
                    return false;
                };
                let fact = (&r.record, r.amount, &r.measured_on);
                if name.is_empty()
                    || name.trim() != name
                    || r.source != first.source
                    || r.measured_on != first.measured_on
                    || r.measured_on.is_none()
                    || r.unit.as_deref() != Some("st")
                    || r.amount.is_none()
                    || r.limit.is_some()
                    || !matches!(r.excluded_for.as_deref(), None | Some("permit_type"))
                    || numbers
                        .insert((&r.source, name), r.row)
                        .is_some_and(|row| row != r.row)
                    || rows.insert(id, fact).is_some_and(|other| other != fact)
                {
                    return false;
                }
                uses.entry(id).or_default().push(Use {
                    start: &card.known_from,
                    end: versions.get(i + 1).map(|c| c.known_from.as_str()),
                    shared: shared(card),
                });
            }
        }
    }
    uses.values_mut().all(|v| consistent(v))
}

struct Permit<'a> {
    row: u32,
    amount: Decimal,
    candidates: Vec<&'a str>,
}

type Totals<'a> = BTreeMap<&'a str, Decimal>;

fn add(a: Decimal, b: Decimal) -> CoreResult<Decimal> {
    let scale = a.scale().max(b.scale());
    let units = |d: Decimal| {
        d.mantissa()
            .checked_mul(10i128.pow(u32::from(scale - d.scale())))
    };
    let sum = units(a)
        .zip(units(b))
        .and_then(|(x, y)| x.checked_add(y))
        .ok_or_else(|| CoreError::Invalid("AS-187 total out of range".into()))?;
    Ok(Decimal::new(sum, scale)?)
}

/// Keep every choice in factored form. Also print the individual assignments
/// for small components. Limit repeated output even for long source labels.
fn alternatives<'a>(
    fixed: &Totals<'a>,
    disputed: &BTreeMap<&str, &Permit<'a>>,
    threshold: Option<u64>,
) -> CoreResult<Option<Vec<Value>>> {
    let size = disputed
        .values()
        .try_fold(1usize, |n, p| n.checked_mul(1 + p.candidates.len()));
    let labels: usize = disputed.keys().map(|s| s.len()).sum();
    let Some(n) = size.filter(|&n| {
        n <= 1024
            && n.saturating_mul(fixed.len()) <= 32_768
            && n.saturating_mul(labels) <= 1_048_576
    }) else {
        return Ok(None);
    };
    let mut cases = Vec::with_capacity(n);
    for mut i in 0..n {
        let mut totals = fixed.clone();
        let mut assignment = BTreeMap::new();
        for (&name, p) in disputed.iter().rev() {
            let radix = p.candidates.len() + 1;
            let recipient = (i % radix).checked_sub(1).map(|j| p.candidates[j]);
            i /= radix;
            if let Some(site) = recipient {
                totals.insert(site, add(totals[site], p.amount)?);
            }
            assignment.insert(name, recipient);
        }
        let mut case = json!({"assigned_to":assignment,"attributed_st":totals});
        if let Some(minimum) = threshold {
            // Decimal has at most 18 places. Even u64::MAX * 10^18 fits in i128.
            let at_least: Vec<_> = totals
                .iter()
                .filter(|(_, total)| {
                    total.mantissa() >= i128::from(minimum) * 10i128.pow(u32::from(total.scale()))
                })
                .map(|(site, _)| site)
                .collect();
            case["at_least"] = json!(at_least);
        }
        cases.push(case);
    }
    Ok(Some(cases))
}

/// Walk the connected component at the requested cut, never a later edition.
/// Only permits passing the type filter connect two sites in this calculation.
pub(super) fn cases(study: &Study<'_>, key: &str, card: &Card) -> CoreResult<Option<Value>> {
    let Some(first) = counted(card).next() else {
        return Ok(None);
    };
    let mut by_name = BTreeMap::new();
    let mut by_site = BTreeMap::<_, Vec<_>>::new();
    for site in study.cards.sites.keys() {
        let Some(current) = study.known(site).last() else {
            continue;
        };
        for row in counted(current).filter(|r| r.source == first.source) {
            let name = row.record.as_str();
            let amount = row
                .amount
                .ok_or_else(|| CoreError::Invalid("missing permit amount".into()))?;
            let p = by_name.entry(name).or_insert_with(|| Permit {
                row: row.row,
                amount,
                candidates: Vec::new(),
            });
            p.candidates.push(site.as_str());
            by_site.entry(site.as_str()).or_default().push(name);
        }
    }
    let mut pending = vec![key];
    let mut members = BTreeSet::new();
    let mut permits = BTreeMap::new();
    while let Some(site) = pending.pop() {
        if members.insert(site) {
            for &name in &by_site[site] {
                let permit = &by_name[name];
                if permits.insert(name, permit).is_none() {
                    pending.extend(permit.candidates.iter().copied());
                }
            }
        }
    }
    let disputed: BTreeMap<_, _> = permits
        .iter()
        .filter(|(_, p)| p.candidates.len() > 1)
        .map(|(&k, &p)| (k, p))
        .collect();
    if disputed.is_empty() {
        return Ok(None);
    }
    let zero = Decimal::new(0, 0)?;
    let mut fixed: Totals<'_> = members.iter().map(|&s| (s, zero)).collect();
    let mut upper = fixed.clone();
    let mut rows = BTreeMap::new();
    for (&name, p) in &permits {
        let amount = p.amount;
        for &site in &p.candidates {
            if p.candidates.len() == 1 {
                fixed.insert(site, add(fixed[site], amount)?);
            }
            upper.insert(site, add(upper[site], amount)?);
        }
        rows.insert(
            name,
            json!({"row":p.row,"amount_st":amount,"candidates":p.candidates}),
        );
    }
    let bounds: BTreeMap<_, _> = members
        .iter()
        .map(|&site| (site, [fixed[site], upper[site]]))
        .collect();
    Ok(Some(
        json!({"source":first.source,"measured_on":first.measured_on,
        "rule":"single_match_fixed_otherwise_unassigned_or_one_candidate",
        "permits":rows,"fixed_st":fixed,"attributed_bounds_st":bounds,
        "assignments":alternatives(&fixed, &disputed, study.threshold)?}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_handoff_at_the_cut_is_exclusive_even_in_reverse_input_order() {
        let entry = |start, end, shared| Use { start, end, shared };
        let before = || entry("1", Some("2"), false);
        let after = || entry("2", None, false);
        assert!(consistent(&mut [after(), before()]));
        assert!(!consistent(&mut [
            after(),
            before(),
            entry("2", Some("3"), true)
        ]));
        // The brief intervening link cannot hide an earlier open-ended claim.
        assert!(!consistent(&mut [
            entry("0", None, true),
            entry("1", Some("2"), true),
            after()
        ]));
        assert!(consistent(&mut [
            entry("0", None, true),
            entry("1", Some("2"), true)
        ]));
    }

    #[test]
    fn expansion_limits_preserve_the_factored_choices_and_never_print_a_prefix() {
        let permit = Permit {
            row: 2,
            amount: Decimal::new(1, 0).unwrap(),
            candidates: vec!["a", "b"],
        };
        let fixed = BTreeMap::from([
            ("a", Decimal::new(0, 0).unwrap()),
            ("b", Decimal::new(0, 0).unwrap()),
        ]);
        let mut choices = BTreeMap::new();
        for name in ["1", "2", "3", "4", "5", "6"] {
            choices.insert(name, &permit);
        }
        assert_eq!(
            alternatives(&fixed, &choices, None).unwrap().unwrap().len(),
            729
        );
        choices.insert("7", &permit);
        assert!(alternatives(&fixed, &choices, None).unwrap().is_none());
        assert_eq!(choices.len(), 7);
        let max = Decimal::new(i128::MAX, 0).unwrap();
        assert!(add(max, Decimal::new(1, 0).unwrap()).is_err());
        assert!(add(max, Decimal::new(1, 1).unwrap()).is_err());
    }
}
