//! Who can take which shift (BD-076; plan §19, ADR-LABOR-01; KA-WST-84). Plan §46.2 puts this in `fwaste-collect`,
//! which opens at M1. Until then it lives here so the workspace stays within the seven crates M0 allows.
//!
//! This checks qualifications only. Hours of service and rest need a rule pack whose applicability is settled
//! (OPEN-LABOR-1), so an admitted schedule is not a claim that it is legal to run.

use crate::refusal::{RefCode, Refusal};
use crate::{CoreError, CoreResult};
use std::collections::BTreeSet;

/// One driver, known only by an opaque token. Nothing here can turn a token into a person (INV-LABOR-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DriverToken(pub [u8; 16]);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Driver {
    pub token: DriverToken,
    pub qualifications: BTreeSet<String>,
}

/// A shift that takes one driver, and every qualification that driver must hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shift {
    pub needs: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenSchedule {
    /// A different qualified driver for each shift, in the order the shifts were given.
    Admitted(Vec<DriverToken>),
    /// No assignment exists. These shifts, by position, have only `qualified` drivers among them.
    Short {
        shifts: Vec<usize>,
        qualified: usize,
    },
}

/// Schedule from a headcount. It works only while no shift needs a qualification. Counts do not say whether the two
/// certificates in a pool of two are held by two people or by one, and only the first can run both shifts.
pub fn enough_by_count(drivers: usize, shifts: &[Shift]) -> CoreResult<bool> {
    let needing = shifts.iter().filter(|s| !s.needs.is_empty()).count();
    if needing > 0 {
        return Err(CoreError::Refused(Refusal::new(
            RefCode::Ref160,
            format!(
                "{needing} of {} shifts need a qualification, and a headcount does not say who holds it",
                shifts.len()
            ),
        )));
    }
    Ok(drivers >= shifts.len())
}

/// Give every shift its own qualified driver, or name the shifts that cannot all be covered. Moves drivers already
/// placed when that frees one, so it finds an assignment whenever there is one.
pub fn schedule_tokens(drivers: &[Driver], shifts: &[Shift]) -> CoreResult<TokenSchedule> {
    let tokens: BTreeSet<_> = drivers.iter().map(|d| d.token).collect();
    if tokens.len() != drivers.len() {
        return Err(CoreError::Invalid(
            "a driver is listed twice and can take only one shift".into(),
        ));
    }
    let mut driver_of: Vec<Option<usize>> = vec![None; shifts.len()];
    let mut shift_of: Vec<Option<usize>> = vec![None; drivers.len()];
    for start in 0..shifts.len() {
        // Breadth first from this shift, through drivers who qualify, to the shifts those drivers hold now.
        let mut reached_from: Vec<Option<usize>> = vec![None; drivers.len()];
        let mut waiting = vec![start];
        let mut at = 0;
        let mut free = None;
        while free.is_none() && at < waiting.len() {
            let shift = waiting[at];
            at += 1;
            for (d, driver) in drivers.iter().enumerate() {
                if reached_from[d].is_some()
                    || !shifts[shift].needs.is_subset(&driver.qualifications)
                {
                    continue;
                }
                reached_from[d] = Some(shift);
                match shift_of[d] {
                    Some(held) => waiting.push(held),
                    None => {
                        free = Some(d);
                        break;
                    }
                }
            }
        }
        if free.is_none() {
            waiting.sort_unstable();
            return Ok(TokenSchedule::Short {
                shifts: waiting,
                qualified: reached_from.iter().flatten().count(),
            });
        }
        // Walk back to the start, handing each shift its new driver and its old driver on.
        let mut moving = free;
        while let Some((d, shift)) = moving.and_then(|d| Some((d, reached_from[d]?))) {
            shift_of[d] = Some(shift);
            moving = driver_of[shift].replace(d);
        }
    }
    Ok(TokenSchedule::Admitted(
        driver_of
            .into_iter()
            .flatten()
            .map(|d| drivers[d].token)
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(words: &str) -> BTreeSet<String> {
        words.split_whitespace().map(String::from).collect()
    }

    fn drivers(held: &[&str]) -> Vec<Driver> {
        (1..)
            .zip(held)
            .map(|(n, words)| Driver {
                token: DriverToken([n; 16]),
                qualifications: set(words),
            })
            .collect()
    }

    fn shifts(needed: &[&str]) -> Vec<Shift> {
        needed.iter().map(|w| Shift { needs: set(w) }).collect()
    }

    #[test]
    fn the_same_headcount_can_cover_the_work_or_not() {
        let work = shifts(&["roll_off", "front_load"]);
        // Two drivers, one certificate of each kind, both times.
        let split = schedule_tokens(&drivers(&["front_load", "roll_off"]), &work).unwrap();
        assert_eq!(
            split,
            TokenSchedule::Admitted(vec![DriverToken([2; 16]), DriverToken([1; 16])])
        );
        let one_holds_both = schedule_tokens(&drivers(&["front_load roll_off", ""]), &work);
        assert_eq!(
            one_holds_both.unwrap(),
            TokenSchedule::Short {
                shifts: vec![0, 1],
                qualified: 1
            }
        );
        let refusal = enough_by_count(2, &work).unwrap_err();
        assert_eq!(refusal.refusal().unwrap().code, RefCode::Ref160);
        assert_eq!(enough_by_count(2, &shifts(&["", ""])), Ok(true));
        assert_eq!(enough_by_count(1, &shifts(&["", ""])), Ok(false));
    }

    #[test]
    fn a_placed_driver_moves_when_that_covers_every_shift() {
        // The third shift needs the first driver, who was already placed on the first shift.
        let crew = drivers(&["a b c", "a b", "a"]);
        let placed = schedule_tokens(&crew, &shifts(&["a", "b", "c"])).unwrap();
        let expected = [3, 2, 1].map(|n| DriverToken([n; 16])).to_vec();
        assert_eq!(placed, TokenSchedule::Admitted(expected));
        // Only the two shifts that compete for one driver are named, not the one that is covered.
        let short = schedule_tokens(&crew, &shifts(&["a", "c", "c"])).unwrap();
        assert_eq!(
            short,
            TokenSchedule::Short {
                shifts: vec![1, 2],
                qualified: 1
            }
        );
        let twice = [crew[0].clone(), crew[0].clone()];
        assert!(schedule_tokens(&twice, &shifts(&["a"])).is_err());
        assert_eq!(
            schedule_tokens(&crew, &[]).unwrap(),
            TokenSchedule::Admitted(vec![])
        );
    }

    /// Against trying every assignment: all crews of three and all workloads of three over two qualifications.
    #[test]
    fn it_admits_exactly_when_some_assignment_works() {
        const KINDS: [&str; 4] = ["", "a", "b", "a b"];
        let triples = || (0..64).map(|n: usize| [KINDS[n % 4], KINDS[n / 4 % 4], KINDS[n / 16]]);
        let orders = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        let (mut admitted, mut short) = (0, 0);
        for held in triples() {
            let crew = drivers(&held);
            for needed in triples() {
                let work = shifts(&needed);
                let fits = |order: &[usize; 3]| {
                    (0..3).all(|s| work[s].needs.is_subset(&crew[order[s]].qualifications))
                };
                match schedule_tokens(&crew, &work).unwrap() {
                    TokenSchedule::Admitted(tokens) => {
                        let order = [0, 1, 2].map(|s| usize::from(tokens[s].0[0]) - 1);
                        assert!(orders.contains(&order) && fits(&order));
                        admitted += 1;
                    }
                    TokenSchedule::Short { shifts, qualified } => {
                        assert!(!orders.iter().any(fits), "{held:?} {needed:?}");
                        let able = crew
                            .iter()
                            .filter(|d| {
                                shifts
                                    .iter()
                                    .any(|s| work[*s].needs.is_subset(&d.qualifications))
                            })
                            .count();
                        assert_eq!(able, qualified);
                        assert_eq!(qualified + 1, shifts.len());
                        short += 1;
                    }
                }
            }
        }
        assert_eq!(admitted + short, 64 * 64);
        assert!(admitted > 0 && short > 0);
    }
}
