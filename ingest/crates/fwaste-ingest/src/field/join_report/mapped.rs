//! Independent projection of an owner-mapped sample (BD-136, §57.19).
//!
//! The collector verifies the current grant, package and mapping before supplying
//! these rows. The interchange contains physical observations in source order,
//! including retries, voids and future revisions. Never infer a relationship from
//! a route, account, month or another convenient join key.
use super::invalid_population;
use crate::refusals::{IngestError, IngestRefusal, IngestResult};
use fwaste_core::ratio::Ratio;
use fwaste_core::time::TxTime;
use fwaste_core::units::MassUnit;
use fwaste_wire::canonical::from_strict_json;
use fwaste_wire::exact::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap as Map, BTreeSet as Set};

pub const PROFILE: &str = "fwaste-mapped-comparison-v1";
pub const MAX_BYTES: usize = 32 * 1024 * 1024;
const MAX_ROWS: usize = 100_000;

fn unsupported() -> IngestError {
    invalid_population("outside the mapped comparison profile; review the owner report privately")
}

fn history() -> IngestError {
    IngestRefusal::new(532, "conflicting or incomplete visible source history").into()
}

fn ensure(ok: bool) -> IngestResult<()> {
    if ok { Ok(()) } else { Err(unsupported()) }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    profile: String,
    manifest_sha256: String,
    format: String,
    provenance: String,
    period_start: String,
    period_end: String,
    as_known_at: String,
    extracted_at: String,
    billing_invoice_window: Option<Window>,
    datasets: Map<String, Dataset>,
    joins: Vec<Join>,
    controls: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Window {
    posting_start: String,
    posting_end: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Dataset {
    kind: String,
    rows: Vec<Row>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Join {
    id: String,
    kind: String,
    left_dataset: String,
    right_dataset: String,
}

#[derive(Deserialize, Eq, PartialEq)]
#[serde(transparent)]
struct Row(Map<String, String>);

impl Row {
    fn get(&self, field: &str) -> &str {
        self.0.get(field).map(String::as_str).unwrap_or_default()
    }

    fn need(&self, field: &str) -> IngestResult<&str> {
        let s = self.get(field);
        ensure(!s.is_empty())?;
        Ok(s)
    }

    fn event(&self) -> IngestResult<i64> {
        instant(self.get("event_at"))
    }
}

// Preserve the owner's explicit offsets and up to six fractional digits.
// A seconds-only conversion can expose a correction one microsecond early.
fn instant(s: &str) -> IngestResult<i64> {
    ensure(s.is_ascii() && (20..=32).contains(&s.len()))?;
    let (time, offset) = if let Some(utc) = s.strip_suffix('Z') {
        (utc, 0)
    } else {
        let (time, zone) = s.split_at(s.len() - 6);
        let digits = |text: &str| -> IngestResult<i64> {
            ensure(text.bytes().all(|b| b.is_ascii_digit()))?;
            text.parse().map_err(|_| unsupported())
        };
        let (hours, minutes) = (digits(&zone[1..3])?, digits(&zone[4..])?);
        ensure(hours < 24 && minutes < 60 && zone.as_bytes()[3] == b':')?;
        let sign = match zone.as_bytes()[0] {
            b'+' => 1,
            b'-' => -1,
            _ => return Err(unsupported()),
        };
        (time, sign * (hours * 60 + minutes) * 60)
    };
    let (whole, micros) = if let Some((whole, fraction)) = time.split_once('.') {
        ensure((1..=6).contains(&fraction.len()) && fraction.bytes().all(|b| b.is_ascii_digit()))?;
        (
            whole,
            format!("{fraction:0<6}")
                .parse::<i64>()
                .map_err(|_| unsupported())?,
        )
    } else {
        (time, 0)
    };
    ensure(whole.len() == 19 && whole.as_bytes()[10] == b'T')?;
    let seconds = TxTime::parse(&format!("{whole}Z"))
        .map_err(|_| unsupported())?
        .unix_seconds();
    Ok((seconds - offset) * 1_000_000 + micros)
}

struct Cut {
    extracted: i64,
    known: i64,
    start: i64,
    end: i64,
    posting: Option<std::ops::Range<i64>>,
    legacy_links: bool,
}

impl Cut {
    fn new(request: &Request) -> IngestResult<Self> {
        let known = instant(&request.as_known_at)?;
        let extracted = instant(&request.extracted_at)?;
        let start = instant(&request.period_start)?;
        let end = instant(&request.period_end)?;
        let version = request
            .format
            .strip_prefix("fwaste-operator-sample-v")
            .ok_or_else(unsupported)?;
        ensure(matches!(version, "1" | "2" | "3" | "4") && known <= extracted && start < end)?;
        ensure(
            matches!(version, "3" | "4") || !request.datasets.values().any(|d| d.kind == "clauses"),
        )?;
        let posting = if let Some(w) = &request.billing_invoice_window {
            let window = instant(&w.posting_start)?..instant(&w.posting_end)?;
            ensure(
                version == "4" && window.start <= start && end <= window.end && window.end <= known,
            )?;
            Some(window)
        } else {
            None
        };
        Ok(Self {
            extracted,
            known,
            start,
            end,
            posting,
            legacy_links: version == "1",
        })
    }
}

#[derive(Default, Serialize)]
struct Counts {
    input: usize,
    duplicate: usize,
    future: usize,
    quarantined: usize,
    superseded: usize,
    voided: usize,
    out_of_scope: usize,
    supporting: usize,
    active: usize,
}

#[derive(Clone, Copy)]
struct Occurrence<'a> {
    row: &'a Row,
    number: usize,
    primary: bool,
}

struct Projection<'a> {
    kind: &'a str,
    counts: Counts,
    active: Map<&'a str, Occurrence<'a>>,
    future_links: Vec<&'a Row>,
    outside_invoices: Vec<&'a Row>,
}

type Population<'a> = Map<&'a str, Projection<'a>>;

fn project<'a>(data: &'a Dataset, cut: &Cut) -> IngestResult<Projection<'a>> {
    let kind = data.kind.as_str();
    ensure(matches!(
        kind,
        "tickets" | "stops" | "invoices" | "placements" | "clauses" | "links"
    ))?;
    let links = kind == "links";
    let legacy = links && cut.legacy_links;
    let mut counts = Counts {
        input: data.rows.len(),
        ..Counts::default()
    };
    let mut future_links = Vec::new();
    let mut outside_invoices = Vec::new();
    let mut groups = Map::<_, Map<_, _>>::new();
    for (index, row) in data.rows.iter().enumerate() {
        let known = match row.get("known_at") {
            "" => cut.extracted,
            value => instant(value)?,
        };
        if known > cut.known {
            counts.future += 1;
            if links {
                future_links.push(row);
            }
            continue;
        }
        if !links {
            row.event()?;
            ensure(matches!(row.get("scope_role"), "" | "primary" | "support"))?;
            ensure(kind != "clauses" || row.get("scope_role") == "support")?;
        }
        ensure(legacy || matches!(row.get("status"), "active" | "void"))?;
        let revision = if legacy { "" } else { row.need("revision")? };
        let chain = groups.entry(row.need("id")?).or_default();
        if let Some((_, previous, _)) = chain.get(&revision) {
            if *previous != row {
                return Err(history());
            }
            counts.duplicate += 1;
        } else {
            chain.insert(revision, (index + 1, row, known));
        }
    }
    let mut active = Map::new();
    for (id, chain) in groups {
        // Exactly one root and no branch, missing parent, time reversal or
        // disconnected cycle. Never use input order to choose a revision.
        let mut next = Map::new();
        let mut root = None;
        for (&revision, &(_, row, known)) in &chain {
            let parent = row.get("supersedes");
            if parent.is_empty() {
                if root.replace(revision).is_some() {
                    return Err(history());
                }
            } else if chain.get(parent).is_none_or(|p| p.2 > known)
                || next.insert(parent, revision).is_some()
            {
                return Err(history());
            }
        }
        let mut last = root.ok_or_else(history)?;
        while let Some(child) = next.remove(last) {
            counts.superseded += 1;
            last = child;
        }
        if !next.is_empty() {
            return Err(history());
        }
        let &(number, row, _) = chain.get(last).ok_or_else(history)?;
        if !legacy && row.get("status") == "void" {
            counts.voided += 1;
            continue;
        }
        let mut primary = true;
        if !links {
            let event = row.event()?;
            if row.get("scope_role") == "support" {
                primary = false;
            } else if !(cut.start..cut.end).contains(&event) {
                if kind != "invoices" || !cut.posting.as_ref().is_some_and(|w| w.contains(&event)) {
                    // Exclude from money totals. A known, applicable line can
                    // still show that the chosen posting window is incomplete.
                    if kind == "invoices" && cut.posting.is_some() && event <= cut.known {
                        outside_invoices.push(row);
                    }
                    counts.out_of_scope += 1;
                    continue;
                }
                primary = false;
            }
        }
        if primary {
            counts.active += 1;
        } else {
            counts.supporting += 1;
        }
        active.insert(
            id,
            Occurrence {
                row,
                number,
                primary,
            },
        );
    }
    ensure(
        counts.input
            == counts.active
                + counts.supporting
                + counts.future
                + counts.duplicate
                + counts.superseded
                + counts.voided
                + counts.out_of_scope,
    )?;
    Ok(Projection {
        kind,
        counts,
        active,
        future_links,
        outside_invoices,
    })
}

fn scaled(s: &str, factor: i128) -> IngestResult<i128> {
    let d = Decimal::parse(s).map_err(|_| unsupported())?;
    let r = Ratio::from_decimal(d)
        .and_then(|r| r.checked_mul(Ratio::int(factor)?))
        .map_err(|_| unsupported())?;
    ensure(r.is_integer())?;
    Ok(r.num())
}

fn add(a: i128, b: i128) -> IngestResult<i128> {
    a.checked_add(b).ok_or_else(unsupported)
}

fn diff(a: i128, b: i128) -> IngestResult<i128> {
    a.checked_sub(b).ok_or_else(unsupported)
}

fn unit(row: &Row) -> IngestResult<i128> {
    let s = row.need("unit")?;
    let unit = MassUnit::parse(s).map_err(|_| unsupported())?;
    ensure(unit.symbol() == s)?;
    Ok(unit.ug_per_unit())
}

fn mass(row: &Row, field: &str) -> IngestResult<i128> {
    let factor = unit(row)?;
    let quantum = scaled(row.need("resolution")?, factor)?;
    let value = scaled(row.need(field)?, factor)?;
    ensure(quantum > 0 && value >= 0 && value % quantum == 0)?;
    ensure(matches!(
        row.get("mass_basis"),
        "AsReceived" | "Dry" | "VolatileSolids" | "Doc" | "Carbon"
    ))?;
    Ok(value)
}

fn currency(row: &Row) -> IngestResult<&str> {
    let currency = row.need("currency")?;
    ensure(currency.len() == 3 && currency.bytes().all(|b| b.is_ascii_uppercase()))?;
    Ok(currency)
}

fn charge_kind(row: &Row) -> bool {
    matches!(
        row.get("line_kind"),
        "base" | "service" | "volume" | "surcharge" | "tax" | "other"
    )
}

fn money(row: &Row) -> IngestResult<i128> {
    let amount = scaled(row.need("amount")?, 1_000_000)?;
    currency(row)?;
    ensure(matches!(
        row.get("price_basis"),
        "PostedSchedule" | "PostedQuote" | "Contracted" | "Internal" | "NetOfIntercompany"
    ))?;
    ensure(match row.get("line_kind") {
        "credit" | "refund" => amount <= 0,
        _ => charge_kind(row),
    })?;
    Ok(amount)
}

type Key<'a> = (&'a str, &'a str);
type Measures<'a> = Map<Key<'a>, i128>;

/// Native occurrence totals are deliberately computed before any join.
fn accounting<'a>(
    request: &Request,
    pop: &Population<'a>,
    facts: &mut Value,
) -> IngestResult<Measures<'a>> {
    let mut measures = Measures::new();
    let mut tickets = Map::<_, (usize, i128, i128)>::new();
    let mut invoices = Map::<_, (usize, i128)>::new();
    let mut native = Map::<_, i128>::new();
    let mut observations = Map::new();
    let mut counts = Map::new();
    let mut selected = Map::new();
    for (&dataset, p) in pop {
        counts.insert(dataset, &p.counts);
        if p.kind == "links" {
            continue;
        }
        let mut amounts = Map::new();
        let mut indices = Map::new();
        for (&id, occ) in &p.active {
            indices.insert(id, (occ.number, occ.primary));
            let r = occ.row;
            let (amount, residual) = match p.kind {
                "tickets" => {
                    ensure(
                        occ.primary
                            && !r.get("lane_id").is_empty()
                            && !r.get("tare_source").is_empty(),
                    )?;
                    match r.get("scale_class") {
                        "CertifiedStatic" => (),
                        "InMotion" => ensure(
                            r.get("tolerance_ppm")
                                .parse::<u32>()
                                .is_ok_and(|t| (1..=1_000_000).contains(&t)),
                        )?,
                        _ => return Err(unsupported()),
                    }
                    let group = (r.need("mass_basis")?, r.need("movement")?);
                    ensure(matches!(group.1, "inbound" | "outbound" | "internal"))?;
                    let net = mass(r, "net")?;
                    let residual = diff(diff(mass(r, "gross")?, mass(r, "tare")?)?, net)?;
                    let total = tickets.entry(group).or_default();
                    total.0 += 1;
                    total.1 = add(total.1, net)?;
                    total.2 = add(total.2, residual)?;
                    let subtotal = native.entry((dataset, group.0, group.1)).or_default();
                    *subtotal = add(*subtotal, net)?;
                    (net, Some(residual.to_string()))
                }
                "invoices" => {
                    ensure(r.get("scope_role") != "support")?;
                    let amount = money(r)?;
                    if occ.primary {
                        let key = (
                            r.need("currency")?,
                            r.need("price_basis")?,
                            r.need("line_kind")?,
                        );
                        let total = invoices.entry(key).or_default();
                        total.0 += 1;
                        total.1 = add(total.1, amount)?;
                        let subtotal = native.entry((dataset, key.0, key.1)).or_default();
                        *subtotal = add(*subtotal, amount)?;
                    }
                    (amount, None)
                }
                "placements" => {
                    ensure(
                        occ.primary
                            && r.get("measurement_kind") == "measured"
                            && matches!(r.get("role"), "Waste" | "Adc" | "DailyCover")
                            && ["cell_id", "zone_id", "lift_id"]
                                .iter()
                                .all(|f| !r.get(f).is_empty()),
                    )?;
                    (mass(r, "mass")?, None)
                }
                _ => continue,
            };
            measures.insert((dataset, id), amount);
            amounts.insert(id, (amount.to_string(), residual));
        }
        if !amounts.is_empty() {
            observations.insert(dataset, amounts);
        }
        selected.insert(dataset, indices);
    }
    let mut controls = Vec::new();
    for c in &request.controls {
        let dataset = c.need("dataset_id")?;
        let kind = pop.get(dataset).ok_or_else(unsupported)?.kind;
        let (factor, a, b) = match (c.get("kind"), kind) {
            ("net_mass", "tickets") => (unit(c)?, c.need("basis")?, c.need("movement")?),
            ("invoice_amount", "invoices") => (1_000_000, c.need("unit")?, c.need("price_basis")?),
            _ => return Err(unsupported()),
        };
        let expected = scaled(c.need("amount")?, factor)?;
        let actual = native.get(&(dataset, a, b)).copied().unwrap_or_default();
        let residual = diff(actual, expected)?;
        controls.push((
            expected.to_string(),
            actual.to_string(),
            residual.to_string(),
            if residual == 0 { "matched" } else { "mismatch" },
        ));
    }
    *facts = json!({
        "counts": counts, "selected": selected, "observations": observations, "controls": controls,
        "tickets": tickets.into_iter().map(|((b, m), (n, total, residual))|
            (b, m, n, total.to_string(), residual.to_string())).collect::<Vec<_>>(),
        "invoices": invoices.into_iter().map(|((c, b, k), (n, total))|
            (c, b, k, n, total.to_string())).collect::<Vec<_>>(),
    });
    Ok(measures)
}

#[derive(Default)]
struct Edges<'a> {
    direct: Set<Key<'a>>,
    attested: Set<Key<'a>>,
    inferred: Set<Key<'a>>,
    evidence: usize,
    future: usize,
}

impl<'a> Edges<'a> {
    fn observed(&self) -> impl Iterator<Item = Key<'a>> + '_ {
        self.direct.iter().chain(&self.attested).copied()
    }

    fn side(&self, p: &Projection<'_>, endpoint: fn(Key<'a>) -> &'a str) -> Value {
        let mut degrees = Map::new();
        for edge in self.observed() {
            *degrees.entry(endpoint(edge)).or_insert(0_usize) += 1;
        }
        let mut histogram = Map::new();
        for id in p.active.keys() {
            let degree = degrees.get(id).copied().unwrap_or_default();
            *histogram.entry(degree.to_string()).or_insert(0_usize) += 1;
        }
        let direct = self
            .direct
            .iter()
            .copied()
            .map(endpoint)
            .collect::<Set<_>>()
            .len();
        let ambiguous = self
            .inferred
            .iter()
            .copied()
            .map(endpoint)
            .collect::<Set<_>>()
            .len();
        json!({
            "eligible": p.active.len(), "eligible_primary": p.counts.active,
            "eligible_supporting": p.counts.supporting, "matched": degrees.len(),
            "unmatched": p.active.len() - degrees.len(), "direct_matched": direct,
            "attested_only_matched": degrees.len() - direct,
            "ambiguous": ambiguous, "degree_histogram": histogram,
        })
    }
}

struct Graph<'a> {
    declaration: &'a Join,
    edges: Edges<'a>,
}

fn graphs<'a>(
    request: &'a Request,
    pop: &Population<'a>,
    facts: &mut Value,
) -> IngestResult<Vec<Graph<'a>>> {
    let mut ids = Map::new();
    // Each allowed pair of dataset kinds has just one relation kind.
    let mut endpoints = Map::new();
    let mut eligible = 0;
    for j in &request.joins {
        let left = j.left_dataset.as_str();
        let right = j.right_dataset.as_str();
        let a = pop.get(left).ok_or_else(unsupported)?;
        let b = pop.get(right).ok_or_else(unsupported)?;
        ensure(matches!(
            (j.kind.as_str(), a.kind, b.kind),
            ("stop_ticket", "stops", "tickets")
                | ("service_invoice", "stops", "invoices")
                | ("ticket_placement", "tickets", "placements")
                | ("invoice_clause", "invoices", "clauses")
                | ("service_clause", "stops", "clauses")
        ))?;
        eligible += a.active.len() + b.active.len();
        ensure(eligible <= MAX_ROWS * 8)?;
        ensure(endpoints.insert((left, right), j.id.as_str()).is_none())?;
        ensure(
            ids.insert(
                j.id.as_str(),
                Graph {
                    declaration: j,
                    edges: Edges::default(),
                },
            )
            .is_none(),
        )?;
    }
    for p in pop.values().filter(|p| p.kind == "links") {
        for (row, future) in p
            .future_links
            .iter()
            .map(|&r| (r, true))
            .chain(p.active.values().map(|o| (o.row, false)))
        {
            let (left, right) = (row.get("left_dataset"), row.get("right_dataset"));
            let Some(id) = endpoints.get(&(left, right)) else {
                // A future payload is never allowed to invalidate a historical cut.
                if future {
                    continue;
                }
                return Err(unsupported());
            };
            let graph = ids.get_mut(id).ok_or_else(unsupported)?;
            let edges = &mut graph.edges;
            if future {
                edges.future += 1;
                continue;
            }
            ensure(graph.declaration.kind == row.get("relation_kind"))?;
            let pair = (row.need("left_id")?, row.need("right_id")?);
            ensure(
                pop.get(left).is_some_and(|p| p.active.contains_key(pair.0))
                    && pop
                        .get(right)
                        .is_some_and(|p| p.active.contains_key(pair.1)),
            )?;
            match row.get("method") {
                "direct" => {
                    edges.direct.insert(pair);
                    edges.evidence += 1;
                }
                "attested" => {
                    edges.attested.insert(pair);
                    edges.evidence += 1;
                }
                "inferred" => {
                    edges.inferred.insert(pair);
                }
                _ => return Err(unsupported()),
            }
        }
    }
    let mut summaries = Vec::new();
    let mut pairs = Map::new();
    for (&id, graph) in &mut ids {
        let j = graph.declaration;
        let edges = &mut graph.edges;
        edges.attested.retain(|pair| !edges.direct.contains(pair));
        edges
            .inferred
            .retain(|pair| !edges.direct.contains(pair) && !edges.attested.contains(pair));
        let observed = edges.direct.len() + edges.attested.len();
        let left = pop.get(j.left_dataset.as_str()).ok_or_else(unsupported)?;
        let right = pop.get(j.right_dataset.as_str()).ok_or_else(unsupported)?;
        let mut summary = json!({
            "observed_pairs": observed, "direct_pairs": edges.direct.len(),
            "attested_pairs": edges.attested.len(), "inferred_pairs": edges.inferred.len(),
            "duplicate_evidence": edges.evidence - observed,
            "orphan_edges": 0, "invalid_edges": 0, "future_edges": edges.future,
            "left": edges.side(left, |pair| pair.0), "right": edges.side(right, |pair| pair.1),
        });
        for (field, value) in json!(j).as_object().ok_or_else(unsupported)? {
            summary[field] = value.clone();
        }
        summaries.push(summary);
        pairs.insert(id, json!([edges.direct, edges.attested, edges.inferred]));
    }
    facts["joins"] = json!(summaries);
    facts["edges"] = json!(pairs);
    Ok(ids.into_values().collect())
}

fn lookup<'a>(pop: &Population<'a>, key: Key<'_>) -> IngestResult<Occurrence<'a>> {
    pop.get(key.0)
        .and_then(|p| p.active.get(key.1))
        .copied()
        .ok_or_else(unsupported)
}

fn measure(values: &Measures<'_>, key: Key<'_>) -> IngestResult<i128> {
    values.get(&key).copied().ok_or_else(unsupported)
}

fn intervals<'a>(
    pop: &Population<'a>,
    graphs: &[Graph<'a>],
    values: &Measures<'a>,
) -> IngestResult<Value> {
    // Account identity on a stop says nothing about exclusive use of the
    // vehicle. Each linked load contributes [0, net] at most once per account.
    let mut pools = Map::<_, Set<Key<'a>>>::new();
    for g in graphs
        .iter()
        .filter(|g| g.declaration.kind == "stop_ticket")
    {
        let j = g.declaration;
        for (stop, ticket) in g.edges.observed() {
            let who = lookup(pop, (&j.left_dataset, stop))?
                .row
                .need("account_id")?;
            let key = (j.right_dataset.as_str(), ticket);
            let t = lookup(pop, key)?.row;
            pools
                .entry((who, t.need("mass_basis")?, t.need("movement")?))
                .or_default()
                .insert(key);
        }
    }
    let mut bounds = Vec::new();
    for ((account, basis, movement), keys) in pools {
        let mut hi = 0;
        for &key in &keys {
            hi = add(hi, measure(values, key)?)?;
        }
        bounds.push((account, basis, movement, "0", hi.to_string(), keys));
    }
    Ok(json!(bounds))
}

fn placements<'a>(
    pop: &Population<'a>,
    graphs: &[Graph<'a>],
    values: &Measures<'a>,
) -> IngestResult<Value> {
    // Work at connected component grain. A split or a co-mingled placement
    // must contribute only once, regardless of the number of evidence links.
    let mut adj = Map::<Key<'a>, Set<Key<'a>>>::new();
    for g in graphs
        .iter()
        .filter(|g| g.declaration.kind == "ticket_placement")
    {
        ensure(g.edges.inferred.is_empty())?;
        let j = g.declaration;
        let (a, b) = (j.left_dataset.as_str(), j.right_dataset.as_str());
        for ds in [a, b] {
            for id in pop.get(ds).ok_or_else(unsupported)?.active.keys() {
                adj.entry((ds, id)).or_default();
            }
        }
        for (t, p) in g.edges.observed() {
            adj.entry((a, t)).or_default().insert((b, p));
            adj.entry((b, p)).or_default().insert((a, t));
        }
    }
    let mut components = Vec::new();
    while let Some(&first) = adj.keys().next() {
        let mut pending = vec![first];
        let mut tickets = Set::new();
        let mut placed = Set::new();
        let mut bases = Set::new();
        let (mut inbound, mut recorded) = (0, 0);
        while let Some(key) = pending.pop() {
            let Some(neighbors) = adj.remove(&key) else {
                continue;
            };
            pending.extend(neighbors);
            let occ = lookup(pop, key)?;
            bases.insert(occ.row.need("mass_basis")?);
            let amount = measure(values, key)?;
            if pop.get(key.0).ok_or_else(unsupported)?.kind == "tickets" {
                ensure(
                    occ.row.get("movement") == "inbound"
                        && occ.row.get("scale_class") == "CertifiedStatic",
                )?;
                tickets.insert((key.0, occ.number));
                inbound = add(inbound, amount)?;
            } else {
                placed.insert((key.0, occ.number));
                recorded = add(recorded, amount)?;
            }
        }
        ensure(bases.len() == 1)?;
        let lhs = (!tickets.is_empty()).then(|| inbound.to_string());
        let rhs = (!placed.is_empty()).then(|| recorded.to_string());
        let (residual, status) = if lhs.is_none() || rhs.is_none() {
            (None, "IncompleteObservations")
        } else {
            (
                Some(diff(inbound, recorded)?.to_string()),
                if inbound == recorded {
                    "RecordedAmountsAgree"
                } else {
                    "RecordedAmountsDiffer"
                },
            )
        };
        let basis = *bases.first().ok_or_else(unsupported)?;
        components.push((tickets, placed, lhs, rhs, residual, status, basis));
    }
    components.sort();
    Ok(json!(components))
}

fn charge(row: &Row, clause: &Row, rate: i128, known: i64) -> IngestResult<i128> {
    ensure(
        row.get("planned_or_actual") == "actual"
            && row.get("exception_kind").is_empty()
            && row.need("service_kind")? == clause.need("service_kind")?
            && row.need("service_unit")? == clause.need("service_unit")?,
    )?;
    let when = row.event()?;
    ensure(
        when <= known && clause.event()? <= when && when < instant(clause.need("effective_to")?)?,
    )?;
    let quantity = row.need("service_quantity")?;
    ensure(!quantity.starts_with('-'))?;
    if clause.get("service_unit") != "LooseCy" {
        scaled(quantity, 1)?;
    }
    scaled(quantity, rate)
}

fn line(row: &Row, clause: &Row, cut: &Cut, primary: bool) -> IngestResult<bool> {
    ensure(
        row.need("currency")? == clause.need("currency")?
            && row.need("price_basis")? == clause.need("price_basis")?
            && (row.need("line_kind")? == clause.need("line_kind")?
                || matches!(row.get("line_kind"), "credit" | "refund"))
            && instant(row.need("service_start")?)? == cut.start
            && instant(row.need("service_end")?)? == cut.end,
    )?;
    let posting = row.event()?;
    if let Some(w) = &cut.posting {
        ensure(w.contains(&posting) && posting <= cut.known)?;
    } else {
        ensure(primary)?;
    }
    Ok(posting >= cut.end)
}

// A missing scope label cannot prove that an unassigned observation belongs
// to someone else. Index such labels as wildcards. At most 16 service and
// eight invoice lookups per clause, even if a large export has no links.
#[derive(Default)]
struct Omissions<'a> {
    services: Set<[&'a str; 4]>,
    invoices: Set<[&'a str; 3]>,
}

fn matches_scope<const N: usize>(index: &Set<[&str; N]>, labels: [&str; N]) -> bool {
    (0..(1_usize << N)).any(|mask| {
        let key = std::array::from_fn(|i| if mask & (1 << i) == 0 { labels[i] } else { "" });
        index.contains(&key)
    })
}

fn scope_label(s: &str) -> &str {
    if s.trim().is_empty() { "" } else { s }
}

fn service_unit(row: &Row) -> &str {
    match row.get("service_unit") {
        s @ ("Lift" | "Pull" | "LooseCy" | "ContainerDay") => s,
        _ => "",
    }
}

fn omissions<'a>(
    pop: &Population<'a>,
    assigned: &Set<Key<'a>>,
    cut: &Cut,
) -> IngestResult<Omissions<'a>> {
    let mut missing = Omissions::default();
    for (&dataset, p) in pop {
        if !matches!(p.kind, "stops" | "invoices") {
            continue;
        }
        let unassigned = p.active.iter().filter_map(|(&id, o)| {
            let eligible = o.primary || (p.kind == "invoices" && cut.posting.is_some());
            (eligible && !assigned.contains(&(dataset, id))).then_some(o.row)
        });
        for row in unassigned.chain(p.outside_invoices.iter().copied()) {
            let account = scope_label(row.get("account_id"));
            let agreement = scope_label(row.get("agreement_id"));
            if p.kind == "stops" {
                if row.get("planned_or_actual") != "planned" {
                    missing.services.insert([
                        account,
                        agreement,
                        scope_label(row.get("service_kind")),
                        service_unit(row),
                    ]);
                }
            } else {
                if cut.posting.is_some() && row.event()? > cut.known {
                    continue;
                }
                if let (Ok(start), Ok(end)) = (
                    instant(row.get("service_start")),
                    instant(row.get("service_end")),
                ) && start < end
                    && (end <= cut.start || start >= cut.end)
                {
                    continue;
                }
                let kind = if charge_kind(row) {
                    row.get("line_kind")
                } else {
                    ""
                };
                missing.invoices.insert([account, agreement, kind]);
            }
        }
    }
    Ok(missing)
}

fn billing<'a>(
    pop: &Population<'a>,
    graphs: &[Graph<'a>],
    values: &Measures<'a>,
    cut: &Cut,
) -> IngestResult<Value> {
    let mut groups = Map::<Key<'a>, Set<Key<'a>>>::new();
    let mut assigned = Set::new();
    for (&dataset, p) in pop.iter().filter(|(_, p)| p.kind == "clauses") {
        for &id in p.active.keys() {
            groups.entry((dataset, id)).or_default();
        }
    }
    if groups.is_empty() {
        return Ok(json!([]));
    }
    for g in graphs.iter().filter(|g| {
        matches!(
            g.declaration.kind.as_str(),
            "invoice_clause" | "service_clause"
        )
    }) {
        ensure(g.edges.inferred.is_empty())?;
        let j = g.declaration;
        let (a, b) = (j.left_dataset.as_str(), j.right_dataset.as_str());
        for (source, clause) in g.edges.observed() {
            ensure(assigned.insert((a, source)))?;
            groups.entry((b, clause)).or_default().insert((a, source));
        }
    }
    let missing = omissions(pop, &assigned, cut)?;
    let mut cases = Vec::new();
    for (key, group) in groups {
        let occ = lookup(pop, key)?;
        let clause = occ.row;
        let rate = scaled(clause.need("rate")?, 1_000_000)?;
        let currency = currency(clause)?;
        let basis = clause.need("price_basis")?;
        ensure(
            rate >= 0
                && clause.get("clause_kind") == "fixed_unit"
                && basis == "Contracted"
                && charge_kind(clause)
                && clause.event()? < instant(clause.need("effective_to")?)?
                && ["rule_edition", "account_id", "agreement_id", "service_kind"]
                    .iter()
                    .all(|f| !clause.get(f).trim().is_empty())
                && !service_unit(clause).is_empty()
                && matches!(clause.get("dispute_state"), "undisputed" | "disputed"),
        )?;
        let (mut expected, mut billed, mut late) = (0, 0, 0_usize);
        let mut services = Set::new();
        let mut invoices = Set::new();
        for source in group {
            let item = lookup(pop, source)?;
            let r = item.row;
            ensure(
                r.need("account_id")? == clause.need("account_id")?
                    && r.need("agreement_id")? == clause.need("agreement_id")?,
            )?;
            if pop.get(source.0).ok_or_else(unsupported)?.kind == "stops" {
                ensure(item.primary)?;
                expected = add(expected, charge(r, clause, rate, cut.known)?)?;
                services.insert((source.0, item.number));
            } else {
                late += usize::from(line(r, clause, cut, item.primary)?);
                billed = add(billed, measure(values, source)?)?;
                invoices.insert((source.0, item.number));
            }
        }
        let lhs = (!services.is_empty()).then(|| expected.to_string());
        let rhs = (!invoices.is_empty()).then(|| billed.to_string());
        let account = clause.get("account_id");
        let agreement = clause.get("agreement_id");
        let mut blockers = Set::new();
        if cut.end > cut.known {
            blockers.insert("billing_period_not_closed");
        }
        if lhs.is_none() {
            blockers.insert("missing_service_evidence");
        }
        if rhs.is_none() {
            blockers.insert("missing_invoice_evidence");
        }
        if matches_scope(
            &missing.services,
            [
                account,
                agreement,
                clause.get("service_kind"),
                service_unit(clause),
            ],
        ) {
            blockers.insert("unassigned_service_evidence");
        }
        if matches_scope(
            &missing.invoices,
            [account, agreement, clause.get("line_kind")],
        ) {
            blockers.insert("unassigned_invoice_evidence");
        }
        let incomplete = !blockers.is_empty();
        let disputed = clause.get("dispute_state") == "disputed";
        if disputed {
            blockers.insert("disputed_clause");
        }
        let (delta, status) = if incomplete {
            (None, "IncompleteEvidence")
        } else {
            let d = diff(billed, expected)?;
            let status = if disputed {
                "Disputed"
            } else if d < 0 {
                "CustomerOwesCandidate"
            } else if d > 0 {
                "OperatorOwesCandidate"
            } else {
                "RecordedAmountsAgree"
            };
            (Some(d.to_string()), status)
        };
        cases.push((
            key.0, occ.number, services, invoices, lhs, rhs, delta, status, late, currency, basis,
            blockers,
        ));
    }
    cases.sort();
    Ok(json!(cases))
}

/// Compute private comparison facts from one already-authorized mapping.
/// This API cannot verify a grant, sign a checkpoint, or admit an operator export.
pub fn reconcile(bytes: &[u8]) -> IngestResult<Value> {
    ensure(bytes.len() <= MAX_BYTES)?;
    let request: Request = from_strict_json(bytes).map_err(|_| unsupported())?;
    ensure(
        request.profile == PROFILE
            && matches!(request.provenance.as_str(), "synthetic" | "operator")
            && request.manifest_sha256.len() == 64
            && request
                .manifest_sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit())
            && !request.datasets.is_empty()
            && request.datasets.len() <= 256
            && request.controls.len() <= 4096
            && request.joins.len() <= 4096
            && request
                .datasets
                .values()
                .map(|d| d.rows.len())
                .sum::<usize>()
                <= MAX_ROWS,
    )?;
    let cut = Cut::new(&request)?;
    let pop: Population<'_> = request
        .datasets
        .iter()
        .map(|(id, d)| Ok((id.as_str(), project(d, &cut)?)))
        .collect::<IngestResult<_>>()?;
    let mut facts = Value::Null;
    let measures = accounting(&request, &pop, &mut facts)?;
    let graphs = graphs(&request, &pop, &mut facts)?;
    facts["intervals"] = intervals(&pop, &graphs, &measures)?;
    facts["placements"] = placements(&pop, &graphs, &measures)?;
    facts["billing"] = billing(&pop, &graphs, &measures, &cut)?;
    Ok(json!({
        "profile": PROFILE, "request_sha256": format!("{:x}", Sha256::digest(bytes)), "facts": facts,
        "production_admission_performed": false, "field_checkpoint_met": false,
        "validates_financial_lift": false,
    }))
}
