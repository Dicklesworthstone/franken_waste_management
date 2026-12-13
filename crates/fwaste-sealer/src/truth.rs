//! Sealed truth (BD-020; ADR-STREAM-02, INV-STREAM-2, FWASTE-REF-119).
//!
//! A [`TruthParcel`] holds one parcel's exact composition as the sealer knows it: dry mass by component, water and
//! the degradable carbon each component still holds. Masses are whole counts of the world's truth quantum, so every
//! operation on them is exact. The agent side never sees a parcel. It sees a custody parcel and claims made by
//! observation operators (not here yet), and the store that holds truth refuses every other account
//! (FWASTE-REF-604).
//!
//! INV-STREAM-2: truth component sums equal truth mass at every event. Here that means:
//! - a parcel is well formed ([`TruthParcel::check`]): no negative mass, and no component holding more degradable
//!   carbon than dry mass (the carbon is part of that dry mass);
//! - an event conserves every component ([`check_event`]): what the parcels held before equals what they hold after
//!   plus what left them, component by component, for dry mass, water and degradable carbon alike. Wet mass and
//!   carbon are separate budgets and are never balanced against each other (INV-STREAM-4).
//!
//! A breach is a kernel bug: FWASTE-REF-119 (exit 8), and the run is quarantined.
//!
//! [`TruthParcel::split`] divides every component exactly, by largest remainder, so the parts always sum to the
//! whole. Degradable carbon and the rest of each component's dry mass are divided separately and then added, so no
//! part can hold more carbon than dry mass. [`TruthParcel::merge`] adds parcels, and
//! [`TruthParcel::remove_water`] takes water out (drainage or drying) and reports what left.
//!
//! The plan's sketch writes components as `Vec<(ComponentId, i128)>`. Here they are maps, which makes each
//! component appear once and in one order. On the wire every mass is a canonical decimal string, because JSON
//! numbers are exact only to 2^53.

use crate::SealerError;
use fwaste_core::refusal::{RefCode, Refusal};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A material component (`paper`, `food`, `glass`).
pub type ComponentId = String;

/// Masses by component, in truth quanta.
pub type Masses = BTreeMap<ComponentId, i128>;

/// FWASTE-REF-119: sealed truth broke its own conservation. The cause names what broke.
pub fn truth_breach(detail: impl Into<String>) -> SealerError {
    let detail = detail.into();
    let mut r = Refusal::new(
        RefCode::Ref119,
        format!("sim truth component breach: {detail}"),
    );
    r.evidence.push(detail);
    SealerError::Refused(r)
}

/// One parcel's sealed truth.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TruthParcel {
    pub id: String,
    #[serde(with = "masses")]
    pub dry_by_component: Masses,
    #[serde(with = "mass")]
    pub water: i128,
    #[serde(with = "masses")]
    pub degradable_c_remaining: Masses,
}

/// What a set of parcels holds, or what left them in an event.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Totals {
    pub dry: Masses,
    pub water: i128,
    pub degradable_c: Masses,
}

fn add_into(into: &mut Masses, from: &Masses, what: &str) -> Result<(), SealerError> {
    for (c, m) in from {
        let slot = into.entry(c.clone()).or_insert(0);
        *slot = slot
            .checked_add(*m)
            .ok_or_else(|| truth_breach(format!("{what} of {c} overflows")))?;
    }
    Ok(())
}

/// The masses with zero entries dropped, so equal holdings compare equal however they were built.
fn nonzero(m: &Masses) -> Masses {
    m.iter()
        .filter(|(_, v)| **v != 0)
        .map(|(k, v)| (k.clone(), *v))
        .collect()
}

impl Totals {
    /// Everything `parcels` hold.
    pub fn of(parcels: &[TruthParcel]) -> Result<Totals, SealerError> {
        let mut t = Totals::default();
        for p in parcels {
            t.add(&Totals {
                dry: p.dry_by_component.clone(),
                water: p.water,
                degradable_c: p.degradable_c_remaining.clone(),
            })?;
        }
        Ok(t)
    }

    pub fn add(&mut self, other: &Totals) -> Result<(), SealerError> {
        add_into(&mut self.dry, &other.dry, "dry mass")?;
        add_into(
            &mut self.degradable_c,
            &other.degradable_c,
            "degradable carbon",
        )?;
        self.water = self
            .water
            .checked_add(other.water)
            .ok_or_else(|| truth_breach("water overflows"))?;
        Ok(())
    }

    fn normalized(&self) -> Totals {
        Totals {
            dry: nonzero(&self.dry),
            water: self.water,
            degradable_c: nonzero(&self.degradable_c),
        }
    }
}

fn check_component(c: &str) -> Result<(), SealerError> {
    if c.is_empty() || c.len() > 64 || !c.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(SealerError::Usage(format!(
            "component {c:?}: 1 to 64 printable ASCII characters, no spaces"
        )));
    }
    Ok(())
}

/// Divide `total` (≥ 0) in proportion to `weights` exactly: each part gets its floor, and the units left over go
/// one each to the parts with the largest remainders, ties to the earlier part.
fn allocate(total: i128, weights: &[u64], sum: i128) -> Result<Vec<i128>, SealerError> {
    let mut parts = Vec::with_capacity(weights.len());
    let mut rems = Vec::with_capacity(weights.len());
    for &w in weights {
        let num = total.checked_mul(i128::from(w)).ok_or_else(|| {
            SealerError::Usage(format!("{total} × {w} is too large to split exactly"))
        })?;
        parts.push(num / sum);
        rems.push(num % sum);
    }
    let left = total - parts.iter().sum::<i128>();
    let mut order: Vec<usize> = (0..weights.len()).collect();
    order.sort_by(|a, b| rems[*b].cmp(&rems[*a]).then(a.cmp(b)));
    for &i in order
        .iter()
        .take(usize::try_from(left).unwrap_or(usize::MAX))
    {
        parts[i] += 1;
    }
    Ok(parts)
}

impl TruthParcel {
    /// The parcel's wet mass: every component's dry mass plus water.
    pub fn mass(&self) -> Result<i128, SealerError> {
        self.dry_by_component
            .values()
            .try_fold(self.water, |acc, m| acc.checked_add(*m))
            .ok_or_else(|| truth_breach(format!("{}'s mass overflows", self.id)))
    }

    /// INV-STREAM-2 for one parcel: no negative mass, and no component with more degradable carbon than dry mass.
    pub fn check(&self) -> Result<(), SealerError> {
        if self.id.is_empty() {
            return Err(SealerError::Usage("a truth parcel needs an id".into()));
        }
        for c in self
            .dry_by_component
            .keys()
            .chain(self.degradable_c_remaining.keys())
        {
            check_component(c)?;
        }
        let id = &self.id;
        if self.water < 0 {
            return Err(truth_breach(format!("{id} holds {} water", self.water)));
        }
        if let Some((c, m)) = self.dry_by_component.iter().find(|(_, m)| **m < 0) {
            return Err(truth_breach(format!("{id} holds {m} dry {c}")));
        }
        for (c, carbon) in &self.degradable_c_remaining {
            let dry = self.dry_by_component.get(c).copied().unwrap_or(0);
            if *carbon < 0 || *carbon > dry {
                return Err(truth_breach(format!(
                    "{id} holds {carbon} degradable carbon in {c}, whose dry mass is {dry}"
                )));
            }
        }
        self.mass().map(|_| ())
    }

    /// Divide this parcel among `parts` (child id, weight), every component exactly in proportion to the weights.
    /// The parts sum to the parcel, component by component.
    pub fn split(&self, parts: &[(&str, u64)]) -> Result<Vec<TruthParcel>, SealerError> {
        self.check()?;
        let weights: Vec<u64> = parts.iter().map(|(_, w)| *w).collect();
        let sum: i128 = weights.iter().map(|w| i128::from(*w)).sum();
        if parts.is_empty() || sum == 0 {
            return Err(SealerError::Usage(
                "a split needs at least one part with a positive weight".into(),
            ));
        }
        let mut ids = BTreeSet::new();
        if let Some((id, _)) = parts
            .iter()
            .find(|(id, _)| id.is_empty() || !ids.insert(*id))
        {
            return Err(SealerError::Usage(format!(
                "split part id {id:?} is empty or repeated"
            )));
        }
        let mut out: Vec<TruthParcel> = parts
            .iter()
            .map(|(id, _)| TruthParcel {
                id: (*id).to_string(),
                dry_by_component: Masses::new(),
                water: 0,
                degradable_c_remaining: Masses::new(),
            })
            .collect();
        for (c, dry) in &self.dry_by_component {
            let carbon = self.degradable_c_remaining.get(c).copied().unwrap_or(0);
            let carbon_parts = allocate(carbon, &weights, sum)?;
            let rest_parts = allocate(dry - carbon, &weights, sum)?;
            for (p, (cp, rp)) in out.iter_mut().zip(carbon_parts.into_iter().zip(rest_parts)) {
                if cp + rp != 0 {
                    p.dry_by_component.insert(c.clone(), cp + rp);
                }
                if cp != 0 {
                    p.degradable_c_remaining.insert(c.clone(), cp);
                }
            }
        }
        for (p, w) in out.iter_mut().zip(allocate(self.water, &weights, sum)?) {
            p.water = w;
        }
        check_event(std::slice::from_ref(self), &out, &Totals::default())?;
        Ok(out)
    }

    /// One parcel `id` holding everything `parts` hold.
    pub fn merge(id: &str, parts: &[TruthParcel]) -> Result<TruthParcel, SealerError> {
        for p in parts {
            p.check()?;
        }
        let t = Totals::of(parts)?.normalized();
        let merged = TruthParcel {
            id: id.to_string(),
            dry_by_component: t.dry,
            water: t.water,
            degradable_c_remaining: t.degradable_c,
        };
        merged.check()?;
        check_event(parts, std::slice::from_ref(&merged), &Totals::default())?;
        Ok(merged)
    }

    /// Take `amount` of water out of the parcel (drainage, drying). Returns the parcel after and what left it.
    pub fn remove_water(&self, amount: i128) -> Result<(TruthParcel, Totals), SealerError> {
        self.check()?;
        if amount < 0 || amount > self.water {
            return Err(truth_breach(format!(
                "removing {amount} water from {}, which holds {}",
                self.id, self.water
            )));
        }
        let mut after = self.clone();
        after.water -= amount;
        let left = Totals {
            water: amount,
            ..Totals::default()
        };
        check_event(
            std::slice::from_ref(self),
            std::slice::from_ref(&after),
            &left,
        )?;
        Ok((after, left))
    }

    /// Total remaining degradable organic carbon across all components in truth quanta.
    pub fn total_degradable_c(&self) -> Result<i128, SealerError> {
        self.degradable_c_remaining
            .values()
            .try_fold(0i128, |acc, m| acc.checked_add(*m))
            .ok_or_else(|| truth_breach(format!("{}'s degradable carbon overflows", self.id)))
    }

    /// Divert `dry_divert` of `component` (plus `water_divert` water and exact proportional
    /// degradable carbon of `component`) into a separate parcel (`BD-062`, `GATE-STREAM-02`,
    /// `INV-STREAM-2`). Returns `(remaining, diverted)` verified by [`check_event`].
    pub fn divert_component(
        &self,
        component: &str,
        dry_divert: i128,
        water_divert: i128,
        remaining_id: &str,
        diverted_id: &str,
    ) -> Result<(TruthParcel, TruthParcel), SealerError> {
        self.check()?;
        check_component(component)?;
        if remaining_id.is_empty() || diverted_id.is_empty() || remaining_id == diverted_id {
            return Err(SealerError::Usage(
                "divert_component requires distinct non-empty remaining_id and diverted_id".into(),
            ));
        }
        let dry_avail = self.dry_by_component.get(component).copied().unwrap_or(0);
        let carbon_avail = self
            .degradable_c_remaining
            .get(component)
            .copied()
            .unwrap_or(0);
        if dry_divert < 0 || dry_divert > dry_avail || water_divert < 0 || water_divert > self.water
        {
            return Err(truth_breach(format!(
                "diverting {dry_divert} dry {component} + {water_divert} water from {} (holds {dry_avail} dry, {} water)",
                self.id, self.water
            )));
        }

        // Exact integer proportional carbon split so remaining_c + diverted_c == carbon_avail.
        let carbon_divert = if dry_avail == 0 || dry_divert == 0 {
            0
        } else {
            let num = carbon_avail.checked_mul(dry_divert).ok_or_else(|| {
                truth_breach(format!(
                    "degradable carbon overflow diverting {dry_divert} of {component}"
                ))
            })?;
            // Half-up / exact division bounded strictly by carbon_avail and dry_divert.
            let q = num / dry_avail;
            let r = num % dry_avail;
            let rounded = if r * 2 >= dry_avail { q + 1 } else { q };
            rounded.min(carbon_avail).min(dry_divert)
        };

        let mut remaining = self.clone();
        remaining.id = remaining_id.to_string();
        remaining.water -= water_divert;
        let rem_dry = dry_avail - dry_divert;
        if rem_dry == 0 {
            remaining.dry_by_component.remove(component);
        } else {
            remaining
                .dry_by_component
                .insert(component.to_string(), rem_dry);
        }
        let rem_c = carbon_avail - carbon_divert;
        if rem_c == 0 {
            remaining.degradable_c_remaining.remove(component);
        } else {
            remaining
                .degradable_c_remaining
                .insert(component.to_string(), rem_c);
        }

        let mut div_dry = Masses::new();
        if dry_divert > 0 {
            div_dry.insert(component.to_string(), dry_divert);
        }
        let mut div_c = Masses::new();
        if carbon_divert > 0 {
            div_c.insert(component.to_string(), carbon_divert);
        }
        let diverted = TruthParcel {
            id: diverted_id.to_string(),
            dry_by_component: div_dry,
            water: water_divert,
            degradable_c_remaining: div_c,
        };

        check_event(
            std::slice::from_ref(self),
            &[remaining.clone(), diverted.clone()],
            &Totals::default(),
        )?;
        Ok((remaining, diverted))
    }
}

/// INV-STREAM-2 across one event: every parcel after it is well formed, and the parcels before it held exactly what
/// the parcels after it hold plus what left (dry mass and degradable carbon by component, and water).
pub fn check_event(
    before: &[TruthParcel],
    after: &[TruthParcel],
    left: &Totals,
) -> Result<(), SealerError> {
    for p in after {
        p.check()?;
    }
    let had = Totals::of(before)?.normalized();
    let mut has = Totals::of(after)?;
    has.add(left)?;
    let has = has.normalized();
    if had.water != has.water {
        return Err(truth_breach(format!(
            "water: {} before, {} after and out",
            had.water, has.water
        )));
    }
    for (what, a, b) in [
        ("dry", &had.dry, &has.dry),
        ("degradable carbon", &had.degradable_c, &has.degradable_c),
    ] {
        let keys: BTreeSet<&ComponentId> = a.keys().chain(b.keys()).collect();
        for c in keys {
            let (x, y) = (
                a.get(c).copied().unwrap_or(0),
                b.get(c).copied().unwrap_or(0),
            );
            if x != y {
                return Err(truth_breach(format!(
                    "{what} {c}: {x} before, {y} after and out"
                )));
            }
        }
    }
    Ok(())
}

/// A mass as a canonical decimal integer string.
mod mass {
    use fwaste_wire::exact::Decimal;
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &i128, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&v.to_string())
    }

    pub fn parse(t: &str) -> Result<i128, String> {
        let d = Decimal::parse(t).map_err(|e| format!("{t:?}: {e:?}"))?;
        if d.scale() != 0 {
            return Err(format!("{t:?} is not a whole number of truth quanta"));
        }
        Ok(d.mantissa())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<i128, D::Error> {
        parse(&String::deserialize(d)?).map_err(D::Error::custom)
    }
}

/// Masses by component, each a canonical decimal integer string.
mod masses {
    use super::Masses;
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serializer};
    use std::collections::BTreeMap;

    pub fn serialize<S: Serializer>(m: &Masses, s: S) -> Result<S::Ok, S::Error> {
        s.collect_map(m.iter().map(|(k, v)| (k, v.to_string())))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Masses, D::Error> {
        BTreeMap::<String, String>::deserialize(d)?
            .into_iter()
            .map(|(k, v)| Ok::<_, D::Error>((k, super::mass::parse(&v).map_err(D::Error::custom)?)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parcel(id: &str, dry: &[(&str, i128)], water: i128, carbon: &[(&str, i128)]) -> TruthParcel {
        TruthParcel {
            id: id.into(),
            dry_by_component: dry.iter().map(|(c, m)| ((*c).to_string(), *m)).collect(),
            water,
            degradable_c_remaining: carbon.iter().map(|(c, m)| ((*c).to_string(), *m)).collect(),
        }
    }

    fn code(e: &SealerError) -> Option<RefCode> {
        match e {
            SealerError::Refused(r) => Some(r.code),
            _ => None,
        }
    }

    #[test]
    fn largest_remainder_is_exact_and_breaks_ties_to_the_earlier_part() {
        assert_eq!(allocate(10, &[1, 1, 1], 3).unwrap(), [4, 3, 3]);
        assert_eq!(allocate(2, &[1, 1, 1], 3).unwrap(), [1, 1, 0]);
        assert_eq!(allocate(5, &[2, 1], 3).unwrap(), [3, 2]);
        assert_eq!(allocate(0, &[5, 7], 12).unwrap(), [0, 0]);
        assert_eq!(allocate(7, &[0, 1], 1).unwrap(), [0, 7]);
    }

    #[test]
    fn a_split_conserves_every_component_for_many_parcels_and_weights() {
        // A deterministic generator, so a failure names its case.
        let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next = |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x % n
        };
        for case in 0..2_000 {
            let dry_paper = i128::from(next(1_000_000));
            let dry_food = i128::from(next(1_000));
            let p = parcel(
                "p",
                &[("paper", dry_paper), ("food", dry_food)],
                i128::from(next(500_000)),
                &[
                    (
                        "paper",
                        i128::from(next(1 + dry_paper.unsigned_abs() as u64)),
                    ),
                    ("food", dry_food),
                ],
            );
            let n = 1 + next(6) as usize;
            let names: Vec<String> = (0..n).map(|i| format!("p{i}")).collect();
            let parts: Vec<(&str, u64)> = names.iter().map(|s| (s.as_str(), next(10))).collect();
            if parts.iter().all(|(_, w)| *w == 0) {
                continue;
            }
            let out = p
                .split(&parts)
                .unwrap_or_else(|e| panic!("case {case}: {e}"));
            assert_eq!(out.len(), n);
            let t = Totals::of(&out).unwrap().normalized();
            assert_eq!(t.water, p.water, "case {case}");
            assert_eq!(t.dry, nonzero(&p.dry_by_component), "case {case}");
            assert_eq!(
                t.degradable_c,
                nonzero(&p.degradable_c_remaining),
                "case {case}"
            );
            let back = TruthParcel::merge("p", &out).unwrap();
            assert_eq!(back.mass().unwrap(), p.mass().unwrap(), "case {case}");
        }
    }

    #[test]
    fn a_zero_weight_part_gets_nothing_and_a_split_into_one_is_the_parcel() {
        let p = parcel("p", &[("paper", 100)], 40, &[("paper", 30)]);
        let out = p.split(&[("a", 0), ("b", 3)]).unwrap();
        assert_eq!(out[0].mass().unwrap(), 0);
        assert_eq!(out[1].mass().unwrap(), 140);
        let one = p.split(&[("p", 1)]).unwrap();
        assert_eq!(one, std::slice::from_ref(&p));
        assert!(matches!(p.split(&[]), Err(SealerError::Usage(_))));
        assert!(matches!(p.split(&[("a", 0)]), Err(SealerError::Usage(_))));
        assert!(matches!(
            p.split(&[("a", 1), ("a", 1)]),
            Err(SealerError::Usage(_))
        ));
    }

    #[test]
    fn malformed_truth_is_refused_with_119() {
        for bad in [
            parcel("p", &[("paper", -1)], 0, &[]),
            parcel("p", &[("paper", 10)], -5, &[]),
            parcel("p", &[("paper", 10)], 0, &[("paper", 11)]),
            parcel("p", &[("paper", 10)], 0, &[("food", 1)]),
            parcel("p", &[("paper", i128::MAX)], 1, &[]),
        ] {
            let e = bad.check().unwrap_err();
            assert_eq!(code(&e), Some(RefCode::Ref119), "{bad:?}: {e}");
            assert_eq!(e.exit(), 8);
        }
        let water = parcel("p", &[("paper", 10)], 5, &[]);
        assert_eq!(
            code(&water.remove_water(6).unwrap_err()),
            Some(RefCode::Ref119)
        );
        assert_eq!(
            code(&water.remove_water(-1).unwrap_err()),
            Some(RefCode::Ref119)
        );
    }

    #[test]
    fn an_event_that_loses_or_makes_mass_is_a_breach_naming_the_component() {
        let a = parcel("a", &[("paper", 100), ("food", 50)], 30, &[("food", 20)]);
        let (dried, left) = a.remove_water(10).unwrap();
        assert_eq!(left.water, 10);
        assert_eq!(dried.water, 20);
        // The same event without what left it is a breach.
        let e = check_event(
            std::slice::from_ref(&a),
            std::slice::from_ref(&dried),
            &Totals::default(),
        )
        .unwrap_err();
        assert!(e.to_string().contains("water: 30 before, 20 after"), "{e}");
        // Carbon cannot be balanced against water or dry mass of another component.
        let mut moved = a.clone();
        moved.degradable_c_remaining.insert("food".into(), 10);
        moved.water += 10;
        let e = check_event(
            std::slice::from_ref(&a),
            std::slice::from_ref(&moved),
            &Totals::default(),
        )
        .unwrap_err();
        assert_eq!(code(&e), Some(RefCode::Ref119));
        let mut relabelled = a.clone();
        relabelled.dry_by_component.insert("paper".into(), 90);
        relabelled.dry_by_component.insert("glass".into(), 10);
        let e = check_event(&[a], &[relabelled], &Totals::default()).unwrap_err();
        assert!(
            e.to_string().contains("dry glass: 0 before, 10 after"),
            "{e}"
        );
    }

    #[test]
    fn masses_cross_the_wire_as_canonical_decimal_strings() {
        let p = parcel(
            "p",
            &[("paper", 12_345_678_901_234_567_890)],
            0,
            &[("paper", 7)],
        );
        let bytes = fwaste_wire::canonical::to_canonical_bytes(&p).unwrap();
        let text = String::from_utf8(bytes.clone()).unwrap();
        assert!(
            text.contains("\"paper\":\"12345678901234567890\""),
            "{text}"
        );
        let back: TruthParcel = fwaste_wire::canonical::from_canonical_json(&bytes).unwrap();
        assert_eq!(back, p);
        for bad in ["\"007\"", "\"1.5\"", "\"+3\"", "7"] {
            let json = format!(
                "{{\"id\":\"p\",\"dry_by_component\":{{}},\"water\":{bad},\"degradable_c_remaining\":{{}}}}"
            );
            assert!(serde_json::from_str::<TruthParcel>(&json).is_err(), "{bad}");
        }
    }
}
