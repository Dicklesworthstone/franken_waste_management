//! BD-229. Compare two counts of the same market draws before taking any ratios.

use super::{F3_BOOTSTRAP_REPLICATES as DRAWS, F3_PREDECLARED_MARKETS as N, SplitMix64};
use crate::refusals::{IngestError, IngestRefusal, IngestResult, codes};
use fwaste_core::ratio::Ratio;
use std::time::{Duration, Instant};

type Draw = [usize; N];
// Even the largest count fits in one byte: C(20, 2) = 190.
type Counts = [u8; 3];

pub(super) enum Method<'a> {
    Direct,
    Compare(&'a mut Vec<Counts>),
    #[cfg(test)]
    Cached,
}

fn direct(sample: &Draw, correct: &impl Fn(usize, usize) -> Option<bool>) -> Counts {
    let mut counts = [0; 3];
    for (pos, &i) in sample.iter().enumerate() {
        for &j in &sample[pos + 1..] {
            if i != j {
                counts[0] += 1;
                if let Some(ok) = correct(i, j) {
                    counts[1] += 1;
                    counts[2] += u8::from(!ok);
                }
            }
        }
    }
    counts
}

struct Pairs([[Option<bool>; N]; N]);

impl Pairs {
    fn new(correct: impl Fn(usize, usize) -> Option<bool>) -> Self {
        let mut pairs = [[None; N]; N];
        for (i, row) in pairs.iter_mut().enumerate() {
            for (j, entry) in row.iter_mut().enumerate().skip(i + 1) {
                *entry = correct(i, j);
            }
        }
        Self(pairs)
    }

    fn count(&self, sample: &Draw) -> Counts {
        let mut copies = [0u8; N];
        for &i in sample {
            copies[i] += 1;
        }
        // Count ordered copies with different IDs, then remove orientation.
        // Even abstaining pairs contribute to this denominator.
        let squares: usize = copies.iter().map(|&n| usize::from(n).pow(2)).sum();
        let distinct = (N * N - squares) / 2;
        let mut determined = 0;
        let mut wrong = 0;
        for (i, &a) in copies.iter().enumerate() {
            if a == 0 {
                continue;
            }
            for (j, &b) in copies.iter().enumerate().skip(i + 1) {
                if let Some(ok) = self.0[i][j] {
                    // Each of the a occurrences can pair with each of the b occurrences.
                    let weight = a * b;
                    determined += weight;
                    if !ok {
                        wrong += weight;
                    }
                }
            }
        }
        [distinct as u8, determined, wrong]
    }
}

fn compare(
    index: usize,
    sample: &Draw,
    direct: Counts,
    cached: Counts,
    elapsed: Duration,
) -> IngestResult<Counts> {
    if direct != cached || elapsed >= Duration::from_millis(250) {
        let reason = if direct != cached {
            "different counts"
        } else {
            "250 ms budget exhausted"
        };
        return Err(IngestError::Refused(IngestRefusal::new(
            codes::REF_REPLAY_MISMATCH,
            format!(
                "F3 {reason} at draw {index} (zero based): {sample:?}, direct {direct:?}, cached {cached:?}"
            ),
        )));
    }
    Ok(direct)
}

pub(super) fn bounds(
    method: Method<'_>,
    correct: impl Fn(usize, usize) -> Option<bool>,
) -> IngestResult<(Ratio, Ratio)> {
    match method {
        Method::Direct => resample(|sample| Ok(direct(sample, &correct))),
        Method::Compare(trace) => {
            let started = Instant::now();
            let pairs = Pairs::new(&correct);
            resample(|sample| {
                let expected = direct(sample, &correct);
                let actual = pairs.count(sample);
                let counts = compare(trace.len(), sample, expected, actual, started.elapsed())?;
                trace.push(counts);
                Ok(counts)
            })
        }
        #[cfg(test)]
        Method::Cached => {
            let pairs = Pairs::new(correct);
            resample(|sample| Ok(pairs.count(sample)))
        }
    }
}

fn ratio(numerator: u8, denominator: u8) -> IngestResult<Ratio> {
    if denominator == 0 {
        return Ok(Ratio::ZERO);
    }
    Ratio::new(i128::from(numerator), i128::from(denominator))
        .map_err(|e| IngestError::Usage(e.to_string()))
}

fn resample(mut count: impl FnMut(&Draw) -> IngestResult<Counts>) -> IngestResult<(Ratio, Ratio)> {
    let mut rng = SplitMix64(0x00F3_0001_2026_1203);
    let mut agreements = Vec::with_capacity(DRAWS);
    let mut wrongs = Vec::with_capacity(DRAWS);
    for _ in 0..DRAWS {
        let sample = std::array::from_fn(|_| rng.next_index(N));
        let [distinct, determined, wrong] = count(&sample)?;
        agreements.push(ratio(determined - wrong, determined)?);
        wrongs.push(ratio(wrong, distinct)?);
    }
    agreements.sort();
    wrongs.sort();
    // The frozen zero-based indices are 9 (agreement) and 190 (wrong order).
    Ok((agreements[DRAWS / 20 - 1], wrongs[DRAWS * 19 / 20]))
}

#[cfg(test)]
mod tests;
