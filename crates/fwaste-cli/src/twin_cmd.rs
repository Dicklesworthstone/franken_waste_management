//! A state's remaining-capacity figure beside the federal filing for the same landfill, who is on record for it, and
//! where the two sources disagree (BD-043, BD-038). Everything is read at one cut from two pinned files, offline.
//!
//! Each side is a range in short tons on the state's measurement date. Federal: filed design capacity, give or take
//! the caller's band, less disposal to that date. State: filed tons (Texas), or filed cubic yards times the density
//! range (California). They combine as a [`QuantitySet`], so a point is refused and an empty intersection is a
//! contradiction. It shows that the stated assumptions cannot all hold. It does not say which source is wrong.
use crate::grammar::Call;
use crate::run::{ReadContext, usage};
use crate::site_cmd::{qualified, valid_digest};
use fwaste_core::claim::{
    Availability, Combined, Consistency, CoverageTier, Estimation, EvidenceClass, Freshness,
    FusionRule, KnowledgeStatus, MethodFlag, PointRefused, QuantitySet, SetInterpretation,
    SetMember, SetSemantics, Visibility,
};
use fwaste_core::ids::{ClaimId, MeasurandId, MethodId, RefId, SourceId};
use fwaste_core::ratio::{Ratio, Rounding};
use fwaste_core::time::{Date, YearBasis};
use fwaste_core::units::{BasisVector, MassBasis, UG_PER_ST, UG_PER_T};
use fwaste_core::{CoreError, CoreResult, RefCode, Refusal};
use fwaste_wire::canonical::{from_canonical_json, to_canonical_bytes};
use fwaste_wire::envelope::{Envelope, ExitCode, NextAction, check_as_of};
use fwaste_wire::exact::{Decimal, Exact};
use fwaste_wire::site::{Card, Cards, Index, Listing, Place, Reporter, StateRecord};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

mod permits;

/// Both sources are annual filings. A figure older than one reporting year is marked stale. Only `--max-age-days`
/// turns that mark into a refusal.
const REPORTING_YEAR_DAYS: i64 = 366;
/// The end of the last federal reporting year in the index.
const FEDERAL_YEAR_END: &str = "2023-12-31";
/// Errors in the filed design capacity, in basis points, at which the disagreements are counted again. Two exact
/// filings almost never agree to the ton, so the count at zero says little without these.
const DESIGN_ERRORS_BPS: [i128; 5] = [500, 1_000, 2_000, 3_000, 5_000];

/// Check the state file against the federal index it was joined to.
pub(crate) fn load(bytes: &[u8], index: &Index) -> Result<Cards, RefCode> {
    let bad = RefCode::Ref530;
    let cards: Cards = from_canonical_json(bytes).map_err(|_| bad)?;
    if cards.tier != "T3"
        || cards.permitted_use != "internal_state_facts"
        || cards.sources.is_empty()
        || cards
            .sources
            .values()
            .any(|s| s.attribution.trim().is_empty())
    {
        return Err(RefCode::Ref250);
    }
    let [low, high] = cards.auf_st_per_cy.map(Ratio::from_decimal);
    let (low, high) = (low.map_err(|_| bad)?, high.map_err(|_| bad)?);
    if cards.format != "fwaste-cards-v1"
        || cards.scope != index.scope
        || cards.hh_sha256 != index.hh_sha256
        || cards.states.is_empty()
        || low <= Ratio::ZERO
        || high < low
        || cards
            .sources
            .values()
            .any(|s| !valid_digest(&s.sha256) || check_as_of(&s.captured_at).is_err())
        // A field left out must not turn into an unknown without a word.
        || to_canonical_bytes(&cards).map_err(|_| bad)? != bytes
    {
        return Err(bad);
    }
    // A covered reporter with no card is a broken file. An unmatched site says so on its own card.
    let covered = |r: &Reporter| cards.states.contains(&r.place.state);
    if index
        .hh
        .iter()
        .any(|(k, r)| covered(r) != cards.sites.contains_key(k))
        || cards.sites.keys().any(|k| !index.hh.contains_key(k))
    {
        return Err(bad);
    }
    let mut role_rows = BTreeSet::new();
    for (key, versions) in &cards.sites {
        if versions.is_empty()
            || versions
                .windows(2)
                .any(|w| w[0].known_from >= w[1].known_from)
            || !versions.iter().all(|c| valid_card(c, &cards, index))
        {
            return Err(bad);
        }
        // The v1 compiler attaches each SWIS role row to at most one reporter. The owner and
        // operator exports have separate row numbers, even when both print the same name.
        for card in versions {
            for r in &card.roles {
                let release = &cards.sources[&r.source];
                if index.hh[key].place.state != "CA"
                    || !matches!(card.grade.as_deref(), Some("A" | "B"))
                    || release.source != "ca.swis"
                    || r.source != format!("ca.swis.{}@{}", r.role, &release.captured_at[..10])
                    || r.row < 2
                    || !role_rows.insert((&r.source, r.row))
                {
                    return Err(bad);
                }
            }
        }
    }
    if !permits::valid_rows(&cards, index) {
        return Err(bad);
    }
    Ok(cards)
}

fn counted(card: &Card) -> impl Iterator<Item = &StateRecord> {
    card.records.iter().filter(|r| r.excluded_for.is_none())
}

fn valid_card(card: &Card, cards: &Cards, index: &Index) -> bool {
    let known = |source: &str| {
        cards
            .sources
            .get(source)
            .is_some_and(|s| s.captured_at <= card.known_from)
    };
    let date = |d: &str| Date::parse(d).is_ok_and(|_| d <= &card.known_from[..10]);
    if check_as_of(&card.known_from).is_err()
        || card.known_from < index.hh_at
        || card.records.iter().any(|r| {
            !known(&r.source)
                || r.row == 0
                || r.amount.is_some_and(|a| a.mantissa() < 0)
                || r.measured_on.as_deref().is_some_and(|d| !date(d))
        })
        || card.roles.iter().any(|r| {
            !known(&r.source)
                || !matches!(r.role.as_str(), "owner" | "operator")
                || organization(&r.name).is_empty()
                || r.started_on
                    .as_deref()
                    .is_some_and(|d| Date::parse(d).is_err())
        })
    {
        return false;
    }
    let Some(waste) = &card.disposed else {
        return !card.excluded_for.is_empty();
    };
    let unit = counted(card).next().and_then(|r| r.unit.as_deref());
    card.excluded_for.is_empty()
        && waste.lo_t.mantissa() >= 0
        && Ratio::from_decimal(waste.lo_t).ok() <= Ratio::from_decimal(waste.hi_t).ok()
        && matches!(unit, Some("st" | "cy"))
        && counted(card).all(|r| {
            r.unit.as_deref() == unit
                && r.amount.is_some()
                && r.measured_on.as_ref() == Some(&waste.on)
        })
}

/// One reading of the two files: the cut, the caller's assumptions and the flags that repeat it.
pub(crate) struct Study<'a> {
    pub index: &'a Index,
    pub cards: &'a Cards,
    pub as_of: &'a str,
    pub band: u16,
    pub threshold: Option<u64>,
    pub max_age: Option<i64>,
    pub rerun: &'a [String],
}

struct Comparison {
    set: QuantitySet,
    combined: Combined,
    on: Date,
    federal: [i128; 2],
    state: [i128; 2],
    source: String,
    /// The error in the filed design capacity, in basis points, at which the two ranges would just touch.
    design_error: Option<i128>,
    threshold: Option<Value>,
}

impl Comparison {
    fn kind(&self) -> Option<&'static str> {
        matches!(self.combined, Combined::Empty { .. }).then_some(if self.federal[1] < 0 {
            "capacity_below_cumulative"
        } else {
            "empty_intersection"
        })
    }

    fn gap(&self) -> i128 {
        (self.federal[0] - self.state[1])
            .max(self.state[0] - self.federal[1])
            .max(0)
    }

    fn brief(&self) -> Value {
        let text = |r: [i128; 2]| r.map(|n| n.to_string());
        let mut result = json!({"measured_on":self.on, "federal_st":text(self.federal), "state_st":text(self.state),
            "contradiction":self.kind(), "gap_st":self.gap().to_string(),
            "higher":match (self.kind(), self.federal[0] > self.state[1]) {
                (None, _) => None, (_, true) => Some("federal"), (_, false) => Some("state")},
            "design_error_to_reconcile_bps":self.design_error.map(|n| n.to_string())});
        if let Some(threshold) = &self.threshold {
            result["threshold"] = threshold.clone();
        }
        result
    }
}

/// A whole-ton requirement applies to the unrounded bounds. A ceiling
/// printed for display can otherwise turn a definite shortfall into doubt.
fn screen(minimum: u64, federal: [Ratio; 2], state: [Ratio; 2]) -> CoreResult<Value> {
    let target = Ratio::int(i128::from(minimum))?;
    let classify = |[lo, hi]: [Ratio; 2]| {
        if lo >= target {
            "at_least"
        } else if hi < target {
            "below"
        } else {
            "depends"
        }
    };
    let mut answer = json!({"minimum_st":minimum.to_string()});
    if federal[1].is_negative() {
        answer["review"] = json!("negative_remaining");
        return Ok(answer);
    }
    let a = classify(federal);
    let b = classify(state);
    answer["federal"] = json!(a);
    answer["state"] = json!(b);
    let review = match (a, b) {
        ("depends", _) => Some("federal_range"),
        (_, "depends") => Some("density_sensitive"),
        _ if a != b => Some("source_disagreement"),
        _ => None,
    };
    if let Some(reason) = review {
        answer["review"] = json!(reason);
    }
    Ok(answer)
}

/// One site's two filings before any density, design band or rounding.
struct Filed {
    /// Room left in short tons: design capacity less disposal to the state's date.
    federal: [Ratio; 2],
    /// Design capacity in short tons.
    design: Ratio,
    /// The state's figure, in short tons or in cubic yards.
    amount: Ratio,
    volume: bool,
}

/// The federal reporters of the states these files cover, and the cards that can be compared.
struct Cohort<'a> {
    reporters: u32,
    open: u32,
    left_out: BTreeMap<&'a str, u32>,
    sites: Vec<(&'a String, &'a Reporter, &'a Card)>,
}

/// Quartile `quarter` of values in order, interpolated between neighbors.
fn quartile(ordered: &[Ratio], quarter: usize) -> CoreResult<Ratio> {
    let at = (ordered.len() - 1) * quarter;
    let (low, part) = (ordered[at / 4], at % 4);
    if part == 0 {
        return Ok(low);
    }
    let step = ordered[at / 4 + 1].checked_sub(low)?;
    Ok(low.checked_add(step.checked_mul(Ratio::new(part as i128, 4)?)?)?)
}

fn whole_st(lo: Ratio, hi: Ratio) -> [i128; 2] {
    [lo.round(Rounding::Floor), hi.round(Rounding::Ceiling)]
}

fn short_tons(n: i128) -> CoreResult<Exact> {
    Ok(Exact::from_quanta(
        n,
        Decimal::new(1, 0)?,
        "st",
        "as_received",
    )?)
}

fn source_amount(d: Decimal, unit: &str, basis: &str) -> Value {
    let quantum = Decimal::new(1, d.scale()).expect("scale from a validated decimal");
    json!(Exact::new(d, quantum, unit, basis).expect("one decimal quantum"))
}

fn knowledge(stale: bool, conflict: Option<&RefId>) -> CoreResult<KnowledgeStatus> {
    Ok(KnowledgeStatus {
        availability: Availability::Observed,
        freshness: if stale {
            Freshness::Stale {
                clock: RefId::new("one-reporting-year")?,
            }
        } else {
            Freshness::Current
        },
        consistency: match conflict {
            Some(set) => Consistency::Conflicted {
                contradiction: set.clone(),
            },
            None => Consistency::Consistent,
        },
        visibility: Visibility::Visible,
        estimation: Estimation::Estimated,
    })
}

impl Study<'_> {
    fn today(&self) -> Date {
        Date::parse(&self.as_of[..10]).expect("checked cut")
    }

    fn age(&self, on: Date) -> i64 {
        self.today().days_since_epoch() - on.days_since_epoch()
    }

    /// Cards already known at the cut, oldest first. The last one stands.
    pub(crate) fn known(&self, key: &str) -> &[Card] {
        let all = self.cards.sites.get(key).map_or(&[][..], Vec::as_slice);
        &all[..all.partition_point(|c| c.known_from.as_str() <= self.as_of)]
    }

    fn cohort(&self, state: Option<&str>) -> Cohort<'_> {
        let mut out = Cohort {
            reporters: 0,
            open: 0,
            left_out: BTreeMap::new(),
            sites: Vec::new(),
        };
        for (key, reporter) in &self.index.hh {
            if !self.cards.states.contains(&reporter.place.state)
                || state.is_some_and(|s| s != reporter.place.state)
            {
                continue;
            }
            out.reporters += 1;
            out.open += u32::from(reporter.open_2023);
            match self.known(key).last() {
                None => *out.left_out.entry("not_yet_known").or_default() += 1,
                Some(card) if card.excluded_for.is_empty() => out.sites.push((key, reporter, card)),
                Some(card) => {
                    for why in &card.excluded_for {
                        *out.left_out.entry(why).or_default() += 1;
                    }
                }
            }
        }
        out
    }

    fn filed(&self, reporter: &Reporter, card: &Card) -> CoreResult<Filed> {
        let dec = Ratio::from_decimal;
        let missing = || CoreError::Invalid("no comparable state figure".into());
        let waste = card.disposed.as_ref().ok_or_else(missing)?;
        let first = counted(card).next().ok_or_else(missing)?;
        let per_t = Ratio::new(UG_PER_T, UG_PER_ST)?;
        let design = dec(reporter.capacity_t)?;
        let mut amount = Ratio::ZERO;
        for r in counted(card) {
            amount = amount.checked_add(dec(r.amount.ok_or_else(missing)?)?)?;
        }
        Ok(Filed {
            federal: [
                design.checked_sub(dec(waste.hi_t)?)?.checked_mul(per_t)?,
                design.checked_sub(dec(waste.lo_t)?)?.checked_mul(per_t)?,
            ],
            design: design.checked_mul(per_t)?,
            amount,
            volume: first.unit.as_deref() == Some("cy"),
        })
    }

    /// The caller's allowance for an error in the filed design capacity, in short tons.
    fn slack(&self, filed: &Filed) -> CoreResult<Ratio> {
        let share = Ratio::new(i128::from(self.band), 10_000)?;
        Ok(filed.design.checked_mul(share)?)
    }

    fn compare(&self, key: &str, reporter: &Reporter, card: &Card) -> CoreResult<Comparison> {
        let dec = Ratio::from_decimal;
        let missing = || CoreError::Invalid("no comparable state figure".into());
        let waste = card.disposed.as_ref().ok_or_else(missing)?;
        let first = counted(card).next().ok_or_else(missing)?;
        let read = self.filed(reporter, card)?;
        let slack = self.slack(&read)?;
        let (filed, design, total, volume) = (read.federal, read.design, read.amount, read.volume);
        let adjusted = [filed[0].checked_sub(slack)?, filed[1].checked_add(slack)?];
        let federal = whole_st(adjusted[0], adjusted[1]);
        let state = if volume {
            let [lo, hi] = self.cards.auf_st_per_cy;
            [total.checked_mul(dec(lo)?)?, total.checked_mul(dec(hi)?)?]
        } else {
            [total, total]
        };
        let short = if filed[0] > state[1] {
            filed[0].checked_sub(state[1])?
        } else if filed[1] < state[0] {
            state[0].checked_sub(filed[1])?
        } else {
            Ratio::ZERO
        };
        let design_error = if design.is_zero() {
            None
        } else {
            let error = short.checked_div(design)?;
            Some(
                error
                    .checked_mul(Ratio::int(10_000)?)?
                    .round(Rounding::Ceiling),
            )
        };
        let threshold = self
            .threshold
            .map(|st| screen(st, adjusted, state))
            .transpose()?;
        let state = whole_st(state[0], state[1]);

        let id = RefId::new(&format!("remaining:hh:{key}"))?;
        let on = Date::parse(&waste.on)?;
        let conflict = (federal[0] > state[1] || state[0] > federal[1]).then_some(&id);
        let stale = self.age(on) > REPORTING_YEAR_DAYS;
        let basis = BasisVector {
            mass: Some(MassBasis::AsReceived),
            year: Some(YearBasis::Reporting),
            ..BasisVector::default()
        };
        // Both members are bounds under one list of assumptions, so they may be intersected (ADR-CLAIM-05).
        let mut assumptions = if self.band == 0 {
            "design-as-filed".to_owned()
        } else {
            format!("design-within-{}bps", self.band)
        };
        if volume {
            let [lo, hi] = self.cards.auf_st_per_cy;
            assumptions += &format!(".density-{lo}-{hi}-st-cy");
        }
        assumptions += ".state-as-filed.last-annual-rate-held";
        let member = |method: &str, evidence, range: [i128; 2]| -> CoreResult<SetMember> {
            Ok(SetMember {
                method: MethodId::new(method)?,
                claim: ClaimId::new(&format!("{id}:{method}"))?,
                evidence,
                basis,
                knowledge: knowledge(stale, conflict)?,
                semantics: SetSemantics {
                    target: MeasurandId::new("landfill.remaining_mass")?,
                    interp: SetInterpretation::PartialIdentification,
                    nominal_coverage: None,
                    population: RefId::new(&format!("hh:{key}"))?,
                    conditioning: RefId::new(&format!("on-{on}"))?,
                    assumptions: RefId::new(&assumptions)?,
                    dependence: RefId::new("separate-filings")?,
                },
                lo: short_tons(range[0])?,
                hi: short_tons(range[1])?,
            })
        };
        let state_evidence = if volume {
            EvidenceClass::Derived {
                derivation: RefId::new("swis-volume-times-density")?,
            }
        } else {
            EvidenceClass::Reported {
                reporter: SourceId::new("tx.tceq")?,
                method: MethodFlag::Calculated,
            }
        };
        let set = QuantitySet::new(
            id.clone(),
            RefId::new(&format!("hh:{key}"))?,
            MeasurandId::new("landfill.remaining_mass")?,
            basis,
            vec![
                member(
                    "federal-design-minus-disposed",
                    EvidenceClass::Derived {
                        derivation: RefId::new("design-minus-disposed")?,
                    },
                    federal,
                )?,
                member(
                    if volume {
                        "state-volume-times-density"
                    } else {
                        "state-reported-tons"
                    },
                    state_evidence,
                    state,
                )?,
            ],
            FusionRule::Intersect,
            // Two lineages. A decision-grade set needs a third (ADR-TWIN-02).
            CoverageTier::QuantifiedOneMethod,
        )?;
        Ok(Comparison {
            combined: set.combine()?,
            set,
            on,
            federal,
            state,
            source: self.cards.sources[&first.source].source.clone(),
            design_error,
            threshold,
        })
    }

    /// Each filed amount behind the set, with the release, row, unit, date and notice it came with.
    fn inputs(&self, reporter: &Reporter, card: &Card) -> CoreResult<Vec<Value>> {
        let state = |on: &str| -> CoreResult<Value> {
            Ok(json!(knowledge(
                self.age(Date::parse(on)?) > REPORTING_YEAR_DAYS,
                None
            )?))
        };
        let filed = FEDERAL_YEAR_END;
        let mut out = vec![
            json!({"measurand":"hh.design_capacity","basis":{"mass":"as_received"},
            "evidence":{"class":"reported","reporter":"epa.ghgrp_hh_tt"},"knowledge":state(filed)?,
            "value":source_amount(reporter.capacity_t, "t", "as_received"),"valid_on":filed,
            "source":{"release":self.index.hh_sha256,"citation":reporter.capacity_source}}),
        ];
        if let Some(w) = &card.disposed {
            out.push(
                json!({"measurand":"hh.disposed_to_date","basis":{"mass":"as_received"},
                "evidence":{"class":"derived","derivation":"hh-hist-union-annual-carried-to-date"},
                "knowledge":state(&w.on)?,"lo":source_amount(w.lo_t, "t", "as_received"),
                "hi":source_amount(w.hi_t, "t", "as_received"),"valid_on":w.on,
                "after_last_report":source_amount(w.extrapolated_t, "t", "as_received"),
                "source":{"release":self.index.hh_sha256}}),
            );
        }
        for r in counted(card) {
            let (Some(amount), Some(unit), Some(on)) = (r.amount, &r.unit, &r.measured_on) else {
                continue;
            };
            let volume = unit == "cy";
            out.push(json!({"measurand":if volume {"swis.remaining_capacity"} else {"as187.remaining_tons"},
                "basis":if volume {json!({"volume":"permitted"})} else {json!({"mass":"as_received"})},
                "evidence":{"class":"reported","reporter":self.cards.sources[&r.source].source},
                "knowledge":state(on)?,
                "value":source_amount(amount, unit, if volume {"airspace"} else {"as_received"}),
                "permitted_limit":r.limit.map(|l| source_amount(l, unit, if volume {"airspace"} else {"as_received"})),
                "valid_on":on,
                "source":{"id":r.source,"record":r.record,"row":r.row,"release":self.cards.sources[&r.source]}}));
        }
        Ok(out)
    }

    /// The state evidence for one federal reporter at the cut, and the comparison if there is one.
    fn site(&self, key: &str, detail: bool) -> CoreResult<(Value, Option<Comparison>)> {
        let id = format!("remaining:hh:{key}");
        let reporter = &self.index.hh[key];
        if !self.cards.states.contains(&reporter.place.state) {
            let v = json!({"set_id":null,"status":"state_not_covered","states":self.cards.states});
            return Ok((v, None));
        }
        let Some((card, earlier)) = self.known(key).split_last() else {
            let first = &self.cards.sites[key][0].known_from;
            let v = json!({"set_id":id,"status":"not_yet_known","first_known_from":first});
            return Ok((v, None));
        };
        let mut v = json!({"set_id":id,"known_from":card.known_from,"grade":card.grade,
            "sources":self.cited(card)});
        if !card.excluded_for.is_empty() {
            v["status"] = json!(if card.grade.is_none() {
                "unmatched"
            } else {
                "not_comparable"
            });
            v["excluded_for"] = json!(card.excluded_for);
            v["records"] = json!(card.records);
            if (detail || self.threshold.is_some())
                && reporter.place.state == "TX"
                && permits::shared(card)
                && let Some(cases) = permits::cases(self, key, card)?
            {
                v["permit_cases"] = cases;
            }
            return Ok((v, None));
        }
        let c = self.compare(key, reporter, card)?;
        v["status"] = json!(if c.kind().is_some() {
            "conflict"
        } else {
            "overlap"
        });
        v["comparison"] = c.brief();
        v["state_age_days"] = json!(self.age(c.on));
        v["set"] = serde_json::to_value(&c.set).map_err(|e| CoreError::Invalid(e.to_string()))?;
        v["combined"] =
            serde_json::to_value(&c.combined).map_err(|e| CoreError::Invalid(e.to_string()))?;
        if detail {
            v["inputs"] = json!(self.inputs(reporter, card)?);
            // A comparable site can also have a closed cell, an unmeasured activity or a
            // permit of another type. Keep the citation without making it a set member.
            let excluded: Vec<_> = card
                .records
                .iter()
                .filter(|r| r.excluded_for.is_some())
                .collect();
            v["excluded_records"] = json!(excluded);
            let mut before = Vec::new();
            for old in earlier.iter().filter(|o| o.excluded_for.is_empty()) {
                let then = self.compare(key, reporter, old)?;
                before.push(json!({"known_from":old.known_from,"comparison":then.brief()}));
            }
            v["earlier"] = json!(before);
        }
        Ok((v, Some(c)))
    }

    /// The notices and digests travel with the records they cover, including exclusions and roles.
    pub(crate) fn cited(&self, card: &Card) -> Value {
        self.citations([card])
    }

    fn citations<'a>(&self, cards: impl IntoIterator<Item = &'a Card>) -> Value {
        let ids = cards.into_iter().flat_map(|card| {
            let records = card.records.iter().map(|r| &r.source);
            records.chain(card.roles.iter().map(|r| &r.source))
        });
        json!(
            ids.map(|id| (id, &self.cards.sources[id]))
                .collect::<BTreeMap<_, _>>()
        )
    }

    pub(crate) fn again(&self, words: &[&str], why: &str) -> NextAction {
        let mut argv = vec!["fwaste"];
        argv.extend_from_slice(words);
        argv.extend(self.rerun.iter().map(String::as_str));
        NextAction::cmd(&argv, why)
    }

    /// Resolving a point refusal or opening a more detailed view does not
    /// relax the caller's age limit.
    fn keep_age(&self, next: &mut NextAction) {
        if let Some(age) = self.max_age {
            next.argv.extend(["--max-age-days".into(), age.to_string()]);
        }
    }

    fn inspect(&self, words: &[&str], why: &str) -> NextAction {
        let mut next = self.again(words, why);
        self.keep_age(&mut next);
        next
    }

    /// The refusal a reading earns, or none. The caller keeps the evidence either way.
    fn refusal(&self, verb: &str, words: &[&str], c: &Comparison, point: bool) -> Option<Envelope> {
        if point {
            let refused: Box<PointRefused> = c.set.point().err()?;
            let mut env = refused.refusal.envelope(verb, self.as_of);
            let next = &mut env.refusals[0].next;
            next.argv.extend(self.rerun.iter().cloned());
            self.keep_age(next);
            env.next_actions[0] = next.clone();
            return Some(env);
        }
        let limit = self.max_age.filter(|days| self.age(c.on) > *days)?;
        let mut env = Refusal::new(
            RefCode::Ref231,
            format!(
                "The state figure was measured on {}, {} days before the cut. The limit is {limit}.",
                c.on,
                self.age(c.on)
            ),
        )
        .with_arg("<src>", &c.source)
        .envelope(verb, self.as_of);
        env.next_actions
            .push(self.again(words, "read the dated evidence without the age limit"));
        Some(env)
    }

    /// `site show` with a state file: the state evidence for the card, and any refusal it earns.
    pub(crate) fn show(
        &self,
        key: &str,
        call: &Call,
        actions: &mut Vec<NextAction>,
    ) -> Result<(Value, Option<Envelope>), CoreError> {
        let (v, comparison) = self.site(key, call.has("--members"))?;
        let Some(c) = comparison else {
            if !call.has("--members")
                && self.index.hh[key].place.state == "TX"
                && self.known(key).last().is_some_and(permits::shared)
            {
                let id = format!("remaining:hh:{key}");
                actions.push(self.inspect(
                    &["set", "show", &id, "--members"],
                    "Inspect the linked permits and check who could receive each reported amount.",
                ));
            }
            return Ok((v, None));
        };
        let id = format!("hh:{key}");
        let detail = if call.has("--members") {
            "--members"
        } else {
            "--set"
        };
        let words = ["site", "show", id.as_str(), detail];
        let refused = self.refusal("site.show", &words, &c, call.has("--point"));
        if refused.is_none() {
            let set = format!("remaining:{id}");
            actions.push(self.inspect(
                &["set", "show", &set, "--members"],
                "Trace each amount to its source row, compare earlier readings and inspect any disagreement.",
            ));
        }
        Ok((v, refused))
    }

    /// Every site whose two ranges do not meet: disposal past the design capacity first, then the widest gap.
    fn conflicts(&self, state: Option<&str>) -> CoreResult<(Value, Vec<(String, Comparison)>)> {
        let mut found = Vec::new();
        let mut apart = DESIGN_ERRORS_BPS.map(|bps| (bps.to_string(), 0u32));
        let cohort = self.cohort(state);
        for (key, reporter, card) in &cohort.sites {
            let c = self.compare(key, reporter, card)?;
            for (bps, (_, count)) in DESIGN_ERRORS_BPS.iter().zip(&mut apart) {
                *count += u32::from(c.design_error.is_none_or(|needed| needed > *bps));
            }
            if c.kind().is_some() {
                found.push(((*key).clone(), c));
            }
        }
        found.sort_by_key(|(key, c)| {
            (
                c.kind() != Some("capacity_below_cumulative"),
                -c.gap(),
                key.clone(),
            )
        });
        let counts = json!({"compared":cohort.sites.len(),"conflicts":found.len(),"left_out":cohort.left_out,
            "apart_if_design_is_off_by_bps":BTreeMap::from(apart),
            "design_band_bps":self.band.to_string(),
            "order":"disposal above design capacity first, then the gap in short tons"});
        Ok((counts, found))
    }

    /// Who a state's comparison covers and, unless only planning it, how the two sources compare across them.
    ///
    /// Each quartile is a range. A quartile of the low ends and one of the high ends bound it, because raising
    /// any site's value can only raise a quartile.
    fn bench(&self, state: &str, plan: bool) -> CoreResult<Value> {
        let cohort = self.cohort(Some(state));
        let mut grades = BTreeMap::<&str, u32>::new();
        let mut ends = [Vec::new(), Vec::new()];
        let mut volume = None;
        let mut zero = 0;
        for (_, reporter, card) in &cohort.sites {
            let grade = card.grade.as_deref().unwrap_or("none");
            *grades.entry(grade).or_default() += 1;
            let filed = self.filed(reporter, card)?;
            // Room divided by short tons is a ratio. Room divided by cubic yards is a
            // density. A single ordered sample cannot contain both kinds of result.
            if volume.is_some_and(|previous| previous != filed.volume) {
                return Err(Refusal::new(
                    RefCode::Ref100,
                    "This state mixes short tons and cubic yards. Use one reporting unit per state before comparing quartiles.",
                )
                .into());
            }
            volume = Some(filed.volume);
            if filed.amount.is_zero() {
                zero += 1;
                continue;
            }
            let slack = self.slack(&filed)?;
            let (low, high) = (
                filed.federal[0].checked_sub(slack)?,
                filed.federal[1].checked_add(slack)?,
            );
            ends[0].push(low.checked_div(filed.amount)?);
            ends[1].push(high.checked_div(filed.amount)?);
        }
        let (measure, unit) = match volume {
            Some(true) => (Some("density_that_would_reconcile_the_two"), Some("st/cy")),
            Some(false) => (Some("federal_room_over_state_room"), Some("ratio")),
            None => (None, None),
        };
        let mut out = json!({"state":state,"measure":measure,"unit":unit,
            "planned":{"reporters":cohort.reporters,"open_2023":cohort.open},
            "observed":{"compared":cohort.sites.len(),"by_grade":grades,"left_out":cohort.left_out,
                "state_figure_is_zero":zero}});
        if plan || ends[0].is_empty() {
            return Ok(out);
        }
        let below = |values: &[Ratio], floor: Ratio| values.iter().filter(|v| **v < floor).count();
        out["negative"] = json!({"certain":below(&ends[1], Ratio::ZERO),
            "possible":below(&ends[0], Ratio::ZERO)});
        if volume == Some(true) {
            let [lo, hi] = self.cards.auf_st_per_cy;
            let (least, most) = (Ratio::from_decimal(lo)?, Ratio::from_decimal(hi)?);
            let pairs = ends[0].iter().zip(&ends[1]);
            let apart = pairs.filter(|(a, b)| **a > most || **b < least).count();
            out["outside_declared_density"] = json!({"sites":apart,"lo":lo,"hi":hi});
        }
        for values in &mut ends {
            values.sort();
        }
        for (name, quarter) in [("p25", 1), ("p50", 2), ("p75", 3)] {
            out[name] = json!({"lo":quartile(&ends[0], quarter)?.to_decimal(4, Rounding::Floor)?,
                "hi":quartile(&ends[1], quarter)?.to_decimal(4, Rounding::Ceiling)?});
        }
        Ok(out)
    }

    /// What would settle one contradiction. It is unpriced: no cost or value is known for any of these.
    fn task(&self, key: &str, c: &Comparison, context: ReadContext<'_>) -> Value {
        let (resolver, why) = if c.kind() == Some("capacity_below_cumulative") {
            (
                "current_design_capacity",
                "Disposal to date is above the design capacity filed with EPA. Get the current permit or expansion approval.",
            )
        } else if c.on.to_string().as_str() < FEDERAL_YEAR_END {
            (
                "newer_state_measurement",
                "The state figure predates the last federal report. Get a newer measurement from the state registry.",
            )
        } else if c.federal[0] > c.state[1] {
            (
                "permitted_limit",
                "EPA's design capacity leaves more room than the state reports. Check it against the permitted limit.",
            )
        } else {
            (
                "expansion_record",
                "The state reports more room than the federal filing leaves. Look for an expansion after that filing.",
            )
        };
        let set = format!("remaining:hh:{key}");
        let words = ["twin", "conflict", "show", &set];
        // The dated evidence on REF-231 is the same report the caller
        // can explicitly reopen. Do not embed the failed limit in its
        // investigation task and send them straight back to REF-231.
        let mut next = if self.max_age.is_some_and(|limit| self.age(c.on) <= limit) {
            self.inspect(&words, "see both sides and the filings behind them")
        } else {
            self.again(&words, "inspect the dated filings without an age limit")
        };
        context.bind(&mut next);
        json!({"id":format!("task:{set}"),"set_id":set,"site":self.name(key),"kind":c.kind(),"gap_st":c.gap().to_string(),
            "resolver":resolver,"why":why,"state_measured_on":c.on,"priced":false,
            "next":next})
    }

    fn name(&self, key: &str) -> Value {
        let p = &self.index.hh[key].place;
        json!({"id":format!("hh:{key}"),"name":p.name,"state":p.state,"county":p.county})
    }

    // ------------------------------------------------------------------------------------------------- owners

    /// Every name on record for one site at the cut. A name is what a source printed, not proof of control.
    fn statements(&self, hh: Option<&str>, lmop: &[(&String, &Listing)]) -> Vec<Statement> {
        let mut out = Vec::new();
        if let Some(r) = hh.and_then(|k| self.index.hh.get(k)) {
            for part in r.reported_parent.iter().flat_map(|p| p.split(';')) {
                let (name, share) = split_share(part);
                out.push(Statement::new(
                    "parent", name, "epa.ghgrp_hh_tt",
                    json!({"share":share,"reporting_year":"2023","known_from":r.dimension.captured_at,
                        "citation":r.dimension}),
                ));
            }
        }
        for (id, l) in lmop {
            for (role, name) in [
                ("owner", &l.reported_owner),
                ("operator", &l.reported_operator),
            ] {
                if let Some(name) = name {
                    out.push(Statement::new(
                        role, name, "epa.lmop",
                        json!({"release":"2024-09","known_from":self.index.lmop_at,"record":format!("lmop:{id}"),
                            "workbook_row":l.workbook_row}),
                    ));
                }
            }
        }
        out.retain(|s| !s.key.is_empty());
        if let Some(card) = hh.and_then(|k| self.known(k).last()) {
            out.extend(self.state_roles(card, self.as_of));
        }
        out
    }

    /// A capture can precede the date printed in its Started On column. Neither date implies
    /// when the previous owner stopped, or who controls the facility today.
    fn state_roles(&self, card: &Card, cut: &str) -> Vec<Statement> {
        card.roles
            .iter()
            .map(|r| {
                let timing = match r.started_on.as_deref() {
                    None => "start_unknown",
                    Some(d) if d > &cut[..10] => "starts_later",
                    Some(_) => "started",
                };
                let release = &self.cards.sources[&r.source];
                Statement::new(
                    &r.role,
                    &r.name,
                    &release.source,
                    json!({"started_on":r.started_on,"timing":timing,"known_from":card.known_from,
                    "release":r.source,"row":r.row,"attribution":release.attribution,
                    "captured_at":release.captured_at,"sha256":release.sha256,"grade":card.grade}),
                )
            })
            .collect()
    }

    fn owner(&self, asked: &str) -> Result<Value, Vec<String>> {
        let mut listings = BTreeMap::<&str, Vec<(&String, &Listing)>>::new();
        for (id, l) in &self.index.lmop {
            if let Some(h) = l.ghgrp_id.as_deref() {
                listings.entry(h).or_default().push((id, l));
            }
        }
        let linked = |k: &str| listings.get(k).map_or(&[][..], Vec::as_slice);
        // A site: everyone on record for it.
        let id = qualified(asked);
        if let Some((source @ ("hh" | "lmop"), key)) = id.split_once(':') {
            let (hh, place, rows) = if source == "hh" {
                let r = self.index.hh.get(key).ok_or_else(Vec::new)?;
                (Some(key), &r.place, linked(key).to_vec())
            } else {
                let (row_id, l) = self.index.lmop.get_key_value(key).ok_or_else(Vec::new)?;
                let hh = l
                    .ghgrp_id
                    .as_deref()
                    .filter(|k| self.index.hh.contains_key(*k));
                (hh, &l.place, vec![(row_id, l)])
            };
            let mut said = self.statements(hh, &rows);
            // The federal parents are common to all observations in this pinned index. Compare
            // each role with them independently, including when no parent name matches.
            let n = said
                .iter()
                .take_while(|s| s.body["role"] == "parent")
                .count();
            let (parents, others) = said.split_at_mut(n);
            let index = Parents::from_statements(parents);
            index.compare(others);
            let mut earlier = Vec::new();
            if let Some(k) = hh {
                for pair in self.known(k).windows(2) {
                    let prev = &pair[0];
                    let mut roles = self.state_roles(prev, &prev.known_from);
                    index.compare(&mut roles);
                    earlier.push(
                        json!({"known_from":prev.known_from, "next_known_from":pair[1].known_from,
                        "statements":roles.into_iter().map(|r| r.body).collect::<Vec<_>>(),
                        "changed_roles":changed_roles(prev, &pair[1])}),
                    );
                }
            }
            let mut names = BTreeMap::<&str, Vec<&str>>::new();
            for s in &said {
                names
                    .entry(&s.key)
                    .or_default()
                    .push(s.body["source"].as_str().unwrap_or(""));
            }
            for sources in names.values_mut() {
                sources.sort_unstable();
                sources.dedup();
            }
            return Ok(
                json!({"site":site_line(&id, place),"distinct_names":names,"earlier":earlier,
                "parent_statements":{"names":index.names,"brands":index.brands},
                "statements":said.iter().map(|s| &s.body).collect::<Vec<_>>()}),
            );
        }
        // A name: every site where a source printed exactly that organization.
        let wanted = organization(asked);
        let mut sites = Vec::new();
        let mut spelled = BTreeMap::<String, u32>::new();
        let mut similar = BTreeMap::<String, u32>::new();
        let mut visit = |id: String, place: &Place, said: Vec<Statement>| {
            let mut hits = Vec::new();
            for s in said {
                if s.key == wanted {
                    *spelled.entry(s.name).or_default() += 1;
                    hits.push(s.body);
                } else if format!(" {} ", s.key).contains(&format!(" {wanted} ")) {
                    *similar.entry(s.key).or_default() += 1;
                }
            }
            if !hits.is_empty() {
                sites.push(json!({"site":site_line(&id, place),"statements":hits}));
            }
        };
        for (key, r) in &self.index.hh {
            visit(
                format!("hh:{key}"),
                &r.place,
                self.statements(Some(key), linked(key)),
            );
        }
        for (key, l) in &self.index.lmop {
            let joined = l
                .ghgrp_id
                .as_ref()
                .is_some_and(|h| self.index.hh.contains_key(h));
            if !joined {
                visit(
                    format!("lmop:{key}"),
                    &l.place,
                    self.statements(None, &[(key, l)]),
                );
            }
        }
        if wanted.is_empty() || sites.is_empty() {
            let mut near: Vec<(u32, String)> = similar.into_iter().map(|(n, c)| (c, n)).collect();
            near.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
            return Err(if wanted.is_empty() {
                Vec::new()
            } else {
                near.into_iter().map(|(_, n)| n).take(3).collect()
            });
        }
        Ok(
            json!({"name":wanted,"spelled":spelled,"site_count":sites.len(),"sites":sites,
            "similar_names_not_merged":similar}),
        )
    }

    pub(crate) fn read(
        &self,
        call: &Call,
        mut report: Value,
        context: ReadContext<'_>,
    ) -> Envelope {
        let verb = call.verb.id;
        let bad = |why: &str| usage(verb, self.as_of, why.to_owned(), Vec::new());
        let done = |report: Value| {
            let mut env = crate::run::envelope(verb, self.as_of, ExitCode::Ok, None);
            env.result = Some(report);
            env
        };
        let absent = |why: &str, names: Vec<String>| {
            let mut env = Refusal::new(RefCode::Ref253, why)
                .with_arg("<src>", "epa.ghgrp_hh_tt")
                .envelope(verb, self.as_of);
            for name in &names {
                env.next_actions.push(self.again(
                    &["owner", "show", name],
                    "this recorded name contains yours",
                ));
            }
            env.next_actions.push(NextAction::human(why));
            env
        };
        let beyond = |_: CoreError| {
            let why = "A figure is outside the exact range. Rebuild the state file.";
            let mut env = Refusal::new(RefCode::Ref530, why).envelope(verb, self.as_of);
            env.next_actions.push(NextAction::human(why));
            env
        };
        match verb {
            "twin.card.export" => self.export(call, report, context.globals.plan),
            "owner.show" => match self.owner(&call.args[0]) {
                Ok(v) => {
                    report["owner"] = v;
                    done(report)
                }
                Err(names) => absent(
                    "No source printed that exact name at this cut. Names are never merged by likeness. Use a site ID or the full recorded name.",
                    names,
                ),
            },
            "set.show" | "twin.conflict.show" => {
                let id = &call.args[0];
                let Some(key) = id
                    .strip_prefix("remaining:hh:")
                    .filter(|k| self.index.hh.contains_key(*k))
                else {
                    return absent(
                        "Use a set ID such as remaining:hh:1000046, printed as set_id by fwaste site show.",
                        Vec::new(),
                    );
                };
                let detail = verb == "twin.conflict.show" || call.has("--members");
                let (v, c) = match self.site(key, detail) {
                    Ok(x) => x,
                    Err(e) => return beyond(e),
                };
                report["site"] = self.name(key);
                if let Some(c) = c.as_ref().filter(|c| c.kind().is_some()) {
                    report["task"] = self.task(key, c, context);
                }
                report["state_evidence"] = v;
                let mut words: Vec<&str> = call.verb.words.to_vec();
                words.push(id);
                if call.has("--members") {
                    words.push("--members");
                }
                let point = call.has("--point");
                let refusal = match c {
                    Some(c) => self.refusal(verb, &words, &c, point),
                    None if point => Some(crate::site_cmd::no_point(
                        verb,
                        self.as_of,
                        &format!("hh:{key}"),
                        self.rerun,
                        self.max_age,
                    )),
                    None => None,
                };
                let mut env = refusal.unwrap_or_else(|| done(Value::Null));
                env.result = Some(report);
                env
            }
            _ => {
                if call.has("--market") {
                    return bad("No market is defined in these files. Select sites with --state.");
                }
                let state = call.flag("--state").map(str::to_ascii_uppercase);
                if state
                    .as_ref()
                    .is_some_and(|s| !self.cards.states.contains(s))
                {
                    return bad(&format!(
                        "--state takes one of {}.",
                        self.cards.states.join(", ")
                    ));
                }
                // An individual download can precede admission of its complete release.
                // Use the standing cards at this cut, including those explaining exclusions.
                let selected = self.cards.sites.keys().filter(|key| {
                    state
                        .as_deref()
                        .is_none_or(|s| s == self.index.hh[*key].place.state)
                });
                report["sources"] =
                    self.citations(selected.filter_map(|key| self.known(key).last()));
                if verb.starts_with("twin.bench") {
                    if call.has("--province") {
                        return bad(
                            "These files hold no Canadian records. Select one of their states with --state.",
                        );
                    }
                    let plan = verb == "twin.bench.plan";
                    let asked = |s: &&String| state.as_ref().is_none_or(|w| w == *s);
                    let states = self.cards.states.iter().filter(asked);
                    let rows: CoreResult<Vec<_>> = states.map(|s| self.bench(s, plan)).collect();
                    match rows {
                        Ok(rows) => report["bench"] = json!(rows),
                        Err(CoreError::Refused(reason)) => {
                            return reason.envelope(verb, self.as_of);
                        }
                        Err(e) => return beyond(e),
                    }
                    report["coverage"] = json!({"states":self.cards.states,"national":false,
                        "reporters_in_release":self.index.hh.len()});
                    report["design_band_bps"] = json!(self.band.to_string());
                    return done(report);
                }
                let (counts, found) = match self.conflicts(state.as_deref()) {
                    Ok(x) => x,
                    Err(e) => return beyond(e),
                };
                report["population"] = counts;
                let rows = found.iter().map(|(key, c)| {
                    if verb == "twin.tasks" {
                        self.task(key, c, context)
                    } else {
                        json!({"set_id":format!("remaining:hh:{key}"),"site":self.name(key),"comparison":c.brief()})
                    }
                });
                let field = if verb == "twin.tasks" {
                    "tasks"
                } else {
                    "contradictions"
                };
                report[field] = json!(rows.collect::<Vec<_>>());
                done(report)
            }
        }
    }
}

fn site_line(id: &str, p: &Place) -> Value {
    json!({"id":id,"name":p.name,"state":p.state,"county":p.county})
}

struct Statement {
    key: String,
    name: String,
    body: Value,
}

/// Reordering a table or citing a new release is not a change of role. Preserve multiplicity,
/// spelling and missing dates so that even a correction to one of two identical rows is visible.
fn changed_roles(before: &Card, after: &Card) -> Vec<&'static str> {
    fn entries<'a>(card: &'a Card, role: &str) -> Vec<(&'a str, Option<&'a str>)> {
        let mut rows: Vec<_> = card
            .roles
            .iter()
            .filter(|r| r.role == role)
            .map(|r| (r.name.as_str(), r.started_on.as_deref()))
            .collect();
        rows.sort_unstable();
        rows
    }
    ["owner", "operator"]
        .into_iter()
        .filter(|role| entries(before, role) != entries(after, role))
        .collect()
}

/// Group parent statement positions once. Each role can cite the matching names and
/// brands without expanding all possible pairs of shareholders and role rows.
#[derive(Default)]
struct Parents {
    names: BTreeMap<String, Vec<usize>>,
    brands: BTreeMap<&'static str, Vec<usize>>,
}

impl Parents {
    fn from_statements(parents: &[Statement]) -> Self {
        let mut out = Self::default();
        for (index, parent) in parents.iter().enumerate() {
            out.names.entry(parent.key.clone()).or_default().push(index);
            if let Some(prefix) = brand(&parent.key) {
                out.brands.entry(prefix).or_default().push(index);
            }
        }
        out
    }

    fn compare(&self, others: &mut [Statement]) {
        for row in others {
            let name = self
                .names
                .contains_key(row.key.as_str())
                .then_some(&row.key);
            let prefix = brand(&row.key).filter(|b| self.brands.contains_key(b));
            let signal = if name.is_some() {
                "normalized_name"
            } else if prefix.is_some() {
                "shared_brand"
            } else if self.names.is_empty() {
                "no_reported_parent"
            } else {
                "unresolved"
            };
            row.body["parent_comparison"] = json!({"signal":signal,"name":name,"brand":prefix});
        }
    }
}

/// C024's four explicit prefixes, matched on whole words. The broad PUBLIC
/// category used in the original tabulation supplies no evidence of identity.
fn brand(name: &str) -> Option<&'static str> {
    [
        "REPUBLIC SERVICES",
        "RECOLOGY",
        "WASTE MANAGEMENT",
        "WASTE CONNECTIONS",
    ]
    .into_iter()
    .find(|&prefix| {
        name.strip_prefix(prefix)
            .is_some_and(|tail| tail.is_empty() || tail.starts_with(' '))
    })
}

impl Statement {
    fn new(role: &str, name: &str, source: &str, mut body: Value) -> Statement {
        body["role"] = json!(role);
        body["name"] = json!(name);
        body["source"] = json!(source);
        Statement {
            key: organization(name),
            name: name.to_owned(),
            body,
        }
    }
}

/// `EXAMPLE INC (66.7%)` is a name and a share. A share left blank in the filing stays unknown.
fn split_share(part: &str) -> (&str, Option<&str>) {
    let part = part.trim();
    match part.strip_suffix("%)").and_then(|p| p.rsplit_once('(')) {
        Some((name, share)) if printed_share(share) => {
            (name.trim(), (!share.is_empty()).then_some(share))
        }
        _ => (part, None),
    }
}

fn printed_share(share: &str) -> bool {
    // The source uses (%) for an unknown share. A malformed suffix
    // belongs to the printed name and must not create an alias.
    let mut point = false;
    for byte in share.bytes() {
        match byte {
            b'0'..=b'9' => {}
            b'.' if !point => point = true,
            _ => return false,
        }
    }
    share != "."
}

/// The whole organization name with its legal suffix. Only case, periods, commas and spacing are set aside, and a
/// final CO is COMPANY. A brand is never enough to call two names one.
fn organization(name: &str) -> String {
    let text = split_share(name).0.to_uppercase().replace(['.', ','], " ");
    let mut words: Vec<&str> = text.split_whitespace().collect();
    if words.last() == Some(&"CO") {
        *words.last_mut().expect("just read") = "COMPANY";
    }
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_each_rational_endpoint_to_the_requirement_inclusively() {
        for minimum in 1..=8 {
            let target = i128::from(minimum) * 10;
            for low in 0..=90 {
                for width in [0, 1, 3, 10] {
                    let high = low + width;
                    let range = [Ratio::new(low, 10).unwrap(), Ratio::new(high, 10).unwrap()];
                    let answer = screen(minimum, range, range).unwrap();
                    let n = (low..=high).filter(|&x| x >= target).count();
                    let want = if n == 0 {
                        "below"
                    } else if n == (low..=high).count() {
                        "at_least"
                    } else {
                        "depends"
                    };
                    assert_eq!(answer["federal"], want);
                    assert_eq!(answer["state"], want);
                }
            }
        }
    }

    #[test]
    fn name_signals_keep_the_parent_citation_and_the_unresolved_alternative() {
        let parent = |name| Statement::new("parent", name, "epa.ghgrp_hh_tt", json!({}));
        let parents = [
            parent("Recology Example, Co."),
            parent("Recology Two LLC"),
            parent("Example City"),
        ];
        let mut roles = [Statement::new(
            "operator",
            "Recology Example Company",
            "ca.swis",
            json!({}),
        )];
        let index = Parents::from_statements(&parents);
        index.compare(&mut roles);
        assert_eq!(
            roles[0].body["parent_comparison"],
            json!({
                "signal":"normalized_name","name":"RECOLOGY EXAMPLE COMPANY","brand":"RECOLOGY"
            })
        );
        assert_eq!(index.names["RECOLOGY EXAMPLE COMPANY"], [0]);
        assert_eq!(index.brands["RECOLOGY"], [0, 1]);
        for (name, signal) in [
            ("Recology Two", "shared_brand"),
            ("RecologyX", "unresolved"),
            ("Example County", "unresolved"),
            ("Example City", "normalized_name"),
        ] {
            let mut others = [Statement::new("owner", name, "ca.swis", json!({}))];
            index.compare(&mut others);
            assert_eq!(others[0].body["parent_comparison"]["signal"], signal);
        }
        Parents::default().compare(&mut roles);
        assert_eq!(
            roles[0].body["parent_comparison"]["signal"],
            "no_reported_parent"
        );
        assert_eq!(brand("REPUBLIC SERVICES INC"), Some("REPUBLIC SERVICES"));
        assert_eq!(brand("WM"), None);
        assert_eq!(brand("WASTE MANAGEMENT"), Some("WASTE MANAGEMENT"));
        assert_eq!(brand("WASTE CONNECTIONS US"), Some("WASTE CONNECTIONS"));
    }

    #[test]
    fn an_added_or_corrected_filing_changes_only_its_role() {
        let file = || serde_json::from_str::<Cards>(crate::examples::STATE_CARDS.text).unwrap();
        let first = file();
        let before = &first.sites["2000004"][0];
        let mut later = file();
        let after = &mut later.sites.get_mut("2000004").unwrap()[0];
        after.roles.reverse();
        for r in &mut after.roles {
            r.row += 10;
            r.source.push_str("-reissued");
        }
        assert!(changed_roles(before, after).is_empty());
        let duplicate = file().sites.get_mut("2000004").unwrap()[0]
            .roles
            .pop()
            .unwrap();
        after.roles.push(duplicate);
        after.roles[2].row += 1;
        assert_eq!(changed_roles(before, after), ["owner"]);
        after.roles[1].started_on = Some("2026-12-01".to_owned());
        assert_eq!(changed_roles(before, after), ["owner", "operator"]);
        after.roles.truncate(2);
        assert_eq!(changed_roles(before, after), ["operator"]);
        after.roles.clear();
        assert_eq!(changed_roles(before, after), ["owner", "operator"]);
    }

    #[test]
    fn a_name_keeps_its_suffix_and_gives_up_only_its_share() {
        assert_eq!(split_share(" A B INC (66.7%) "), ("A B INC", Some("66.7")));
        assert_eq!(split_share("A B INC (.5%)"), ("A B INC", Some(".5")));
        for printed in ["A B INC (6.6.7%)", "A B INC (.%)", "A B INC (０%)"] {
            assert_eq!(split_share(printed), (printed, None));
            assert_ne!(organization(printed), organization("A B INC"));
        }
        assert_ne!(
            organization("Example １ Inc"),
            organization("Example 1 Inc")
        );
        assert_ne!(organization("Example ① Inc"), organization("Example 1 Inc"));
        assert_eq!(split_share("US GOVERNMENT (%)"), ("US GOVERNMENT", None));
        assert_eq!(split_share("ACME (USA) INC"), ("ACME (USA) INC", None));
        assert_eq!(organization("Acme  Waste, Co."), "ACME WASTE COMPANY");
        assert_ne!(organization("Acme Waste Inc"), organization("Acme Waste"));
        assert_ne!(organization("WM"), organization("Waste Management"));
    }

    /// Every comparison agrees with whole-number arithmetic done another way, and the reported design error is a
    /// band at which the two sides meet.
    #[test]
    fn comparisons_match_integer_arithmetic_over_a_grid() {
        let read = |f: &str| {
            let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/e2e/bd-043/");
            std::fs::read(format!("{dir}{f}")).unwrap()
        };
        let mut index: Index = from_canonical_json(&read("pilot-index.json")).unwrap();
        let mut cards = load(&read("pilot-cards.json"), &index).unwrap();
        // 1 t is 50000000/45359237 st.
        let (up, down) = (50_000_000i128, 45_359_237i128 * 10_000);
        let (mut met, mut apart) = (0, 0);
        for capacity in (1..1_500i128).step_by(61) {
            for filed in (0..1_400i128).step_by(97) {
                index.hh.get_mut("2000001").unwrap().capacity_t =
                    Decimal::new(capacity, 0).unwrap();
                let card = &mut cards.sites.get_mut("2000001").unwrap()[0];
                card.records[0].amount = Some(Decimal::new(filed, 0).unwrap());
                let at = |band: u16| {
                    let study = Study {
                        index: &index,
                        cards: &cards,
                        as_of: "2026-12-20T20:36:25Z",
                        band,
                        threshold: None,
                        max_age: None,
                        rerun: &[],
                    };
                    let card = &cards.sites["2000001"][0];
                    study
                        .compare("2000001", &index.hh["2000001"], card)
                        .unwrap()
                };
                for band in [0, 1, 500, 3_000, 10_000] {
                    let c = at(band);
                    let b = i128::from(band);
                    let low = (capacity * (10_000 - b) - 4_000_000) * up;
                    let high = (capacity * (10_000 + b) - 4_000_000) * up;
                    let want = [low.div_euclid(down), -(-high).div_euclid(down)];
                    assert_eq!((c.federal, c.state), (want, [filed, filed]));
                    let disjoint = want[0] > filed || want[1] < filed;
                    assert_eq!(c.kind().is_some(), disjoint, "{capacity} {filed} {band}");
                    assert_eq!(c.gap() > 0, disjoint);
                    if disjoint { apart += 1 } else { met += 1 }
                }
                let error = at(0).design_error.unwrap();
                if let Ok(band @ 0..=10_000) = u16::try_from(error) {
                    assert!(at(band).kind().is_none(), "{capacity} {filed} {error}");
                }
            }
        }
        assert!(met > 100 && apart > 100, "{met} met, {apart} apart");
    }
}
