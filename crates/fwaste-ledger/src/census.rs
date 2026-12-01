//! Merkle-folded monthly summaries bound to a census (ADR-LEDGER-04, review A13).
//!
//! A [`Fold`] posts one month of tickets as a summary whose Merkle root lets any ticket be proven *included*.
//! Inclusion is not completeness: a fold that omits a ticket, aliases a duplicate, moves one across a month boundary
//! or drops a reversal still proves every ticket it holds. Completeness is a separate result: the fold is checked
//! against a [`CensusManifest`] built from the source population (the journal's sequence range for the scope), with
//! its count, canonical primary keys, the digest of the tickets' full canonical contents, duplicate policy,
//! exclusions and control totals. A fold with no manifest, or one that disagrees with it, is FWASTE-REF-509; so is
//! a fold whose stated root, count or net total is not the one its own tickets give.

use crate::digest::Digest;
use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_core::time::Date;
use fwaste_wire::canonical::to_canonical_bytes;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A scale ticket as the fold sees it. `id` is the canonical primary key. A reversal carries a negative mass and
/// names the ticket it reverses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ticket {
    pub id: String,
    pub date: Date,
    /// Net custody mass in micrograms, as a canonical decimal string on the wire (ADR-CORE-11).
    #[serde(with = "decimal_i128")]
    pub net_ug: i128,
    pub reverses: Option<String>,
}

mod decimal_i128 {
    use serde::{Deserialize, Deserializer, Serializer, de};

    pub fn serialize<S: Serializer>(v: &i128, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&v.to_string())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<i128, D::Error> {
        let s = String::deserialize(d)?;
        match s.parse::<i128>() {
            Ok(v) if v.to_string() == s => Ok(v),
            _ => Err(de::Error::custom(format!(
                "{s:?} is not a canonical integer"
            ))),
        }
    }
}

/// A calendar month, `YYYY-MM`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Month {
    pub year: i32,
    pub month: u8,
}

impl Month {
    pub fn of(d: Date) -> Month {
        Month {
            year: d.year(),
            month: d.month(),
        }
    }
}

impl std::fmt::Display for Month {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}", self.year, self.month)
    }
}

fn leaf(t: &Ticket) -> Digest {
    Digest::of(
        "census-leaf",
        1,
        &to_canonical_bytes(t).expect("a ticket has a canonical form"),
    )
}

fn node(l: &Digest, r: &Digest) -> Digest {
    Digest::of_parts("census-node", 1, &[l.bytes(), r.bytes()])
}

fn merkle_root(leaves: &[Digest]) -> Digest {
    if leaves.is_empty() {
        return Digest::of("census-empty", 1, b"");
    }
    let mut level = leaves.to_vec();
    while level.len() > 1 {
        level = level
            .chunks(2)
            .map(|p| {
                if p.len() == 2 {
                    node(&p[0], &p[1])
                } else {
                    p[0]
                }
            })
            .collect();
    }
    level[0]
}

/// The sibling hashes from a leaf to the root; `true` means the sibling is on the left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InclusionProof {
    pub index: usize,
    pub path: Vec<(bool, Digest)>,
}

/// One month of tickets, folded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fold {
    pub month: Month,
    pub tickets: Vec<Ticket>,
    pub root: Digest,
    pub count: u64,
    pub net_ug: i128,
}

impl Fold {
    /// Fold `tickets` as given. Nothing is checked here: a fold is only as complete as its census says.
    pub fn build(month: Month, tickets: Vec<Ticket>) -> Fold {
        let leaves: Vec<Digest> = tickets.iter().map(leaf).collect();
        Fold {
            month,
            root: merkle_root(&leaves),
            count: tickets.len() as u64,
            net_ug: tickets.iter().map(|t| t.net_ug).sum(),
            tickets,
        }
    }

    pub fn prove(&self, index: usize) -> Option<InclusionProof> {
        if index >= self.tickets.len() {
            return None;
        }
        let mut level: Vec<Digest> = self.tickets.iter().map(leaf).collect();
        let mut i = index;
        let mut path = Vec::new();
        while level.len() > 1 {
            let sib = i ^ 1;
            if sib < level.len() {
                path.push((sib < i, level[sib]));
            }
            level = level
                .chunks(2)
                .map(|p| {
                    if p.len() == 2 {
                        node(&p[0], &p[1])
                    } else {
                        p[0]
                    }
                })
                .collect();
            i /= 2;
        }
        Some(InclusionProof { index, path })
    }
}

/// Whether `ticket` is included under `root` by `proof`.
pub fn verify_inclusion(root: &Digest, ticket: &Ticket, proof: &InclusionProof) -> bool {
    let mut h = leaf(ticket);
    for (left, sib) in &proof.path {
        h = if *left { node(sib, &h) } else { node(&h, sib) };
    }
    h == *root
}

/// A population member left out of the census on purpose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exclusion {
    pub id: String,
    pub reason: String,
}

/// What a complete fold of a scope and month must match (ADR-LEDGER-04).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CensusManifest {
    pub scope: String,
    pub month: String,
    /// The evidence cut: the journal head the population was read at.
    pub cut: Digest,
    /// The source sequence range read, inclusive.
    pub seq_first: u64,
    pub seq_last: u64,
    pub count: u64,
    /// The digest of the sorted canonical primary keys.
    pub keys_root: Digest,
    /// The digest of the members' full canonical tickets, sorted by key: dates, masses and reversal targets, so
    /// a fold with the right keys but altered contents disagrees.
    pub tickets_root: Digest,
    /// `reject`: a key appears at most once.
    pub duplicate_policy: String,
    pub exclusions: Vec<Exclusion>,
    /// Named totals, as canonical decimal strings: `net_ug` and `reversals`.
    pub control_totals: BTreeMap<String, String>,
}

fn keys_root(ids: &BTreeSet<&str>) -> Digest {
    let ids: Vec<&str> = ids.iter().copied().collect();
    Digest::of(
        "census-keys",
        1,
        &to_canonical_bytes(&ids).expect("ids have a canonical form"),
    )
}

fn tickets_root<'a>(tickets: impl Iterator<Item = &'a Ticket>) -> Digest {
    let mut sorted: Vec<&Ticket> = tickets.collect();
    sorted.sort_by(|a, b| a.id.cmp(&b.id));
    Digest::of(
        "census-tickets",
        1,
        &to_canonical_bytes(&sorted).expect("tickets have a canonical form"),
    )
}

fn totals<'a>(tickets: impl Iterator<Item = &'a Ticket>) -> BTreeMap<String, String> {
    let (mut net, mut rev) = (0i128, 0u64);
    for t in tickets {
        net += t.net_ug;
        rev += u64::from(t.reverses.is_some());
    }
    BTreeMap::from([
        ("net_ug".to_string(), net.to_string()),
        ("reversals".to_string(), rev.to_string()),
    ])
}

impl CensusManifest {
    /// The census of `population` (every ticket the source holds for the scope, read at `cut` over the sequence
    /// range) for `month`, less `exclusions`. Tickets dated in other months are not in this month's census.
    pub fn build(
        scope: &str,
        month: Month,
        cut: Digest,
        seq: (u64, u64),
        population: &[Ticket],
        exclusions: Vec<Exclusion>,
    ) -> Result<CensusManifest, Refusal> {
        if let Some(e) = exclusions.iter().find(|e| e.reason.trim().is_empty()) {
            return Err(Refusal::new(
                RefCode::Ref509,
                format!("exclusion of {} from {scope} {month} gives no reason", e.id),
            )
            .with_arg("<manifest>", "(not built)"));
        }
        let excluded: BTreeSet<&str> = exclusions.iter().map(|e| e.id.as_str()).collect();
        let members: Vec<&Ticket> = population
            .iter()
            .filter(|t| Month::of(t.date) == month && !excluded.contains(t.id.as_str()))
            .collect();
        let ids: BTreeSet<&str> = members.iter().map(|t| t.id.as_str()).collect();
        if ids.len() != members.len() {
            return Err(Refusal::new(
                RefCode::Ref509,
                format!("the source population for {scope} {month} repeats a primary key"),
            )
            .with_arg("<manifest>", "(not built)"));
        }
        Ok(CensusManifest {
            scope: scope.to_string(),
            month: month.to_string(),
            cut,
            seq_first: seq.0,
            seq_last: seq.1,
            count: members.len() as u64,
            keys_root: keys_root(&ids),
            tickets_root: tickets_root(members.iter().copied()),
            duplicate_policy: "reject".into(),
            exclusions,
            control_totals: totals(members.into_iter()),
        })
    }

    pub fn digest(&self) -> Digest {
        Digest::of(
            "census-manifest",
            1,
            &to_canonical_bytes(self).expect("a manifest has a canonical form"),
        )
    }
}

/// Check a fold against its census. Inclusion proofs say nothing here: a fold with no manifest, one whose stated
/// summary is not its tickets' own, or one whose month, dates, keys, ticket contents, duplicates, exclusions, count
/// or control totals disagree with the manifest, is FWASTE-REF-509, every disagreement listed as evidence.
pub fn check_census(fold: &Fold, manifest: Option<&CensusManifest>) -> Result<(), Refusal> {
    let Some(m) = manifest else {
        return Err(Refusal::new(
            RefCode::Ref509,
            format!(
                "the {} fold (root {}) has no census manifest; inclusion proofs do not show completeness",
                fold.month, fold.root
            ),
        )
        .with_arg("<manifest>", "(missing)"));
    };
    let mut why = Vec::new();
    let own = Fold::build(fold.month, fold.tickets.clone());
    if (own.root, own.count, own.net_ug) != (fold.root, fold.count, fold.net_ug) {
        why.push(format!(
            "the fold states root {}, {} tickets and net {} µg; its tickets give {}, {} and {}",
            fold.root, fold.count, fold.net_ug, own.root, own.count, own.net_ug
        ));
    }
    if m.duplicate_policy != "reject" {
        why.push(format!("unknown duplicate policy {:?}", m.duplicate_policy));
    }
    for e in m.exclusions.iter().filter(|e| e.reason.trim().is_empty()) {
        why.push(format!("exclusion of {} gives no reason", e.id));
    }
    if m.month != fold.month.to_string() {
        why.push(format!(
            "the manifest is for {}, the fold for {}",
            m.month, fold.month
        ));
    }
    for t in &fold.tickets {
        if Month::of(t.date) != fold.month {
            why.push(format!(
                "ticket {} is dated {} outside {}",
                t.id, t.date, fold.month
            ));
        }
    }
    let excluded: BTreeSet<&str> = m.exclusions.iter().map(|e| e.id.as_str()).collect();
    let mut ids = BTreeSet::new();
    for t in &fold.tickets {
        if !ids.insert(t.id.as_str()) {
            why.push(format!(
                "ticket {} appears more than once (policy {})",
                t.id, m.duplicate_policy
            ));
        }
        if excluded.contains(t.id.as_str()) {
            why.push(format!("ticket {} is excluded by the census", t.id));
        }
    }
    if own.count != m.count {
        why.push(format!(
            "the fold holds {} tickets, the census {}",
            own.count, m.count
        ));
    }
    if keys_root(&ids) != m.keys_root {
        why.push("the fold's primary keys differ from the census keys".into());
    }
    if tickets_root(fold.tickets.iter()) != m.tickets_root {
        why.push("the fold's ticket contents differ from the census".into());
    }
    let have = totals(fold.tickets.iter());
    for (name, want) in &m.control_totals {
        let got = have.get(name).map_or("(none)", String::as_str);
        if got != want {
            why.push(format!("control total {name}: fold {got}, census {want}"));
        }
    }
    if why.is_empty() {
        return Ok(());
    }
    let mut r = Refusal::new(
        RefCode::Ref509,
        format!(
            "the {} fold for {} is not complete for its census ({} disagreement(s))",
            fold.month,
            m.scope,
            why.len()
        ),
    )
    .with_arg("<manifest>", m.digest().to_string());
    r.evidence = why;
    Err(r)
}
