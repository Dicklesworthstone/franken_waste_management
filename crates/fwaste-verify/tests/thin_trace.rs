//! BD-027: the M0 thin trace, GATE-SCOPE-02's one ticket-to-verifier run (S2 → S3 → S7 → E124 card → receipt →
//! `fwaste-verify`). The M0 fixture uses the stream reader. M1 replaces its synthetic inputs and economics.
//!
//! - **S2.** A scale ticket weighed gross and tare on a certified-static scale. The truck's custody move is conserved,
//!   and its net mass is what the cell receives (`CustodyMove`).
//! - **S3.** That mass becomes an airspace debit at a measured AUF *interval*, never a point: a density claim is
//!   never zero-uncertainty (ADR-CORE-03). The debit's cubic yards are rounded outward (`AirspaceDebit`, parent: the
//!   ticket).
//! - **S7.** λ is an uncertified, regime-tagged interval: M0 has no LP and so no dual certificate (ADR-AIR-05).
//! - **E124 card.** The special-waste offer (500,000 st at $45/st) is priced against that λ. The record is an
//!   `Admission` effect, since accepting or pricing special waste is the decision §25 serves; parent: the debit.
//! - **Receipt.** The three effects' receipts, exported with the journal, verify offline. A replay re-derives every
//!   payload from the bundle alone, byte for byte.
//!
//! What the card refuses to say. E124's "$40M opportunity cost at $32/cy" is λ × ΔK used as a finite-change value,
//! which FWASTE-REF-124 refuses outside a certified linear region (review E04). The card compares revenue per cubic
//! yard with the λ interval instead. Where that comparison flips inside the interval the result is `indeterminate`,
//! with the break-even λ and the finite-change re-solve as the discriminating test. A point answer is
//! FWASTE-REF-400. λ per ton needs a measured density (FWASTE-REF-170).
//!
//! The card's bytes are pinned by `tests/golden/thin_trace_card.json`, written by an independent implementation
//! (`tests/e2e/bd-027/card_check.js`, BigInt rationals in node). Discounting, the life set and KA-WST-60..62's robust
//! price are BD-084a's; this card is undiscounted and per cubic yard.

use fwaste_core::ids::{ClaimId, SiteId};
use fwaste_core::ratio::{Ratio, Rounding};
use fwaste_core::refusal::{RefCode, Refusal};
use fwaste_core::stream::parcels::{
    CommercialTreatment, CustodyMovement, CustodyParcel, ParcelMeasurement, ParcelSupport,
    Placement, PlacementRole, ScaleTicket, SourceClass, TicketScaleClass, TicketTareSource,
    reconcile_cell_entries_at,
};
use fwaste_core::time::{Date, TimeInterval, TxTime};
use fwaste_core::units::{
    AufKind, CoverInclusion, CustodyMass, DensityClaim, MassBasis, MassMeasurement, Movement,
    SourceQuantity, UG_PER_ST, Volume, VolumeState, cm3_per_cy, parse_literal,
};
use fwaste_ledger::cas::Cas;
use fwaste_ledger::journal::{self, Receipt};
use fwaste_ledger::retention::Retention;
use fwaste_ledger::{EffectKind, Intent, LedgerError, OccurrenceId, StateRoot, Writer};
use fwaste_verify::{envelope, verify_bundle};
use fwaste_wire::canonical::{from_canonical_json, to_canonical_bytes};
use fwaste_wire::envelope::{NextActionKind, World};
use proptest::prelude::*;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

#[path = "support/receipts.rs"]
mod receipts;
use receipts::export;

const T0: i64 = 1_800_000_000;
const AS_OF: &str = "2027-01-15T08:00:00Z";
const COMPANY: &str = "trace-company";
const DISPOSAL_CELL: &str = "cell-1";
const TRACE: &str = "bd-027";

fn at(s: i64) -> TxTime {
    TxTime::from_unix_seconds(T0 + s)
}

/// A scratch directory under `CARGO_TARGET_TMPDIR`, removed when dropped (AGENTS.md).
struct Scratch(PathBuf);

impl std::ops::Deref for Scratch {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fresh(name: &str) -> Scratch {
    static N: AtomicU32 = AtomicU32::new(0);
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("thin-trace")
        .join(format!(
            "{name}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    Scratch(d)
}

/// Relay the raised refusal with its bindings, including human instructions. The step exit
/// describes the operation under test, while the test process succeeds on an expected refusal.
fn step(test: &str, started: Instant, artifact: &[u8], refusal: Option<&Refusal>) {
    let run_id = std::env::var("FWASTE_E2E_RUN_ID").unwrap_or_else(|_| format!("local-{TRACE}"));
    let line = json!({
        "log": "ADR-VER-04", "gate": "GATE-SCOPE-02", "bead": "BD-027",
        "run_id": run_id,
        "step": test,
        "command": format!("cargo test -j 1 --locked -p fwaste-verify --test thin_trace {test}"),
        "exit_code": refusal.map_or(0, |r| r.exit().code()),
        "envelope_digest": format!("sha256:{:x}", Sha256::digest(artifact)),
        "duration_ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        "refusal_codes": refusal.into_iter().map(|r| r.code.code()).collect::<Vec<_>>(),
        "next_actions": refusal.into_iter().map(Refusal::next).collect::<Vec<_>>(),
    });
    if refusal.is_some() {
        let env: Value = serde_json::from_slice(artifact).unwrap();
        assert_eq!(line["next_actions"], env["next_actions"]);
        assert_eq!(line["exit_code"], env["exit"]);
        assert_eq!(line["refusal_codes"][0], env["refusals"][0]["code"]);
    }
    let text = line.to_string();
    assert_eq!(fwaste_verify::e2e::check_steps(&text, &run_id), Ok(1));
    println!("{text}");

    // Only the end-to-end invocation supplies the independent Node result. Emit that
    // ninth step only after the runner's own schema accepts the entire transcript.
    if let Ok(independent) = std::env::var("FWASTE_E2E_CARD_STEP") {
        // RCH runs this test on another machine. Relay the actual bytes separately
        // from the public log. Only the local driver can access the runner's scratch.
        let encoded = artifact
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        println!("BD027-OUTPUT {test} {encoded}");
        static LOG: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
        let mut log = LOG.lock().unwrap();
        log.push(text);
        if log.len() == 8 {
            let transcript = format!("{independent}\n{}", log.join("\n"));
            assert_eq!(fwaste_verify::e2e::check_steps(&transcript, &run_id), Ok(9));
            println!("{independent}");
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The trace's inputs and its exact arithmetic.
// ---------------------------------------------------------------------------------------------------------------

/// Everything the trace reads besides the ledger. Literals stay as written; arithmetic is exact (`Ratio`).
#[derive(Debug, Clone)]
struct Inputs {
    ticket: String,
    gross_st: String,
    tare_st: String,
    auf: Auf,
    lambda: Lambda,
    offer: Offer,
}

/// The measured AUF in st/cy: a point and the interval around it (ADR-CORE-03: never zero-uncertainty).
#[derive(Debug, Clone)]
struct Auf {
    claim: String,
    point: String,
    lo: String,
    hi: String,
}

/// S7's λ in $/cy: an interval, regime-tagged, uncertified in M0.
#[derive(Debug, Clone)]
struct Lambda {
    lo: String,
    hi: String,
    regimes: Vec<String>,
}

#[derive(Debug, Clone)]
struct Offer {
    st: String,
    price_usd_per_st: String,
    years: String,
}

/// E124 (FACT-R): 500 kt over 5 yr at $45/st, 0.40 st/cy; λ from slack ($0) to E124's displaced value ($32/cy).
fn e124() -> Inputs {
    Inputs {
        ticket: "E124-T0001".into(),
        gross_st: "36.000".into(),
        tare_st: "16.000".into(),
        auf: Auf {
            claim: "auf.e124.cell-1".into(),
            point: "0.40".into(),
            lo: "0.38".into(),
            hi: "0.42".into(),
        },
        lambda: Lambda {
            lo: "0".into(),
            hi: "32".into(),
            regimes: vec!["slack".into(), "lifetime".into()],
        },
        offer: Offer {
            st: "500000".into(),
            price_usd_per_st: "45".into(),
            years: "5".into(),
        },
    }
}

fn q(s: &str) -> Ratio {
    Ratio::from_decimal(parse_literal(s).expect("a decimal literal")).expect("in range")
}

/// `r` at two decimals, rounded `rounding` (outward for an interval's ends).
fn d2(r: Ratio, rounding: Rounding) -> String {
    r.to_decimal(2, rounding).expect("in range").to_string()
}

fn interval(lo: Ratio, hi: Ratio) -> Value {
    json!({"lo": d2(lo, Rounding::Floor), "hi": d2(hi, Rounding::Ceiling)})
}

impl Auf {
    fn lo(&self) -> Ratio {
        q(&self.lo)
    }
    fn hi(&self) -> Ratio {
        q(&self.hi)
    }
    fn to_json(&self) -> Value {
        json!({"claim": self.claim, "kind": "net_apparent", "state": "in_place_waste_only",
               "point_st_per_cy": self.point, "lo_st_per_cy": self.lo, "hi_st_per_cy": self.hi})
    }
    fn from_json(v: &Value) -> Auf {
        let s = |k: &str| v[k].as_str().expect("an AUF field").to_string();
        Auf {
            claim: s("claim"),
            point: s("point_st_per_cy"),
            lo: s("lo_st_per_cy"),
            hi: s("hi_st_per_cy"),
        }
    }

    /// The AUF as `fwaste-core`'s density claim in kg/m³: st/cy × (µg per st) / (1,000 × cm³ per cy). Its checks
    /// apply: a named state (FWASTE-REF-141), an AUF kind for airspace (FWASTE-REF-906), and 0 < lo < hi.
    fn density(&self, state: Option<VolumeState>) -> Result<DensityClaim, Refusal> {
        let k = Ratio::int(UG_PER_ST)
            .unwrap()
            .checked_div(
                Ratio::int(1_000)
                    .unwrap()
                    .checked_mul(cm3_per_cy())
                    .unwrap(),
            )
            .unwrap();
        DensityClaim::new(
            ClaimId::new(&self.claim).expect("a claim id"),
            state,
            "cell-1 survey epoch 2026-Q4",
            self.lo().checked_mul(k).unwrap(),
            self.hi().checked_mul(k).unwrap(),
            Some(AufKind::NetApparent),
        )
        .map_err(|e| {
            e.refusal()
                .cloned()
                .expect("a refusal, not malformed input")
        })
    }
}

const AIRSPACE: VolumeState = VolumeState::InPlace {
    cover: CoverInclusion::WasteOnly,
};

impl Lambda {
    fn to_json(&self) -> Value {
        json!({"lo_usd_per_cy": self.lo, "hi_usd_per_cy": self.hi, "regimes": self.regimes,
               "owner_view": "merchant", "certified": false})
    }
    fn from_json(v: &Value) -> Lambda {
        Lambda {
            lo: v["lo_usd_per_cy"].as_str().unwrap().into(),
            hi: v["hi_usd_per_cy"].as_str().unwrap().into(),
            regimes: v["regimes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| r.as_str().unwrap().into())
                .collect(),
        }
    }
}

impl Offer {
    fn to_json(&self) -> Value {
        json!({"st": self.st, "price_usd_per_st": self.price_usd_per_st, "years": self.years})
    }
    fn from_json(v: &Value) -> Offer {
        let s = |k: &str| v[k].as_str().unwrap().to_string();
        Offer {
            st: s("st"),
            price_usd_per_st: s("price_usd_per_st"),
            years: s("years"),
        }
    }
}

fn canonical(v: &Value) -> Vec<u8> {
    to_canonical_bytes(v).expect("a payload encodes canonically")
}

/// S2. Preserve both scale literals and the evidence of actual placement.
fn weighed(lit: &str) -> Result<CustodyMass, Refusal> {
    SourceQuantity::parse(lit, "st")
        .and_then(|s| s.custody())
        .map_err(as_refusal)
}

fn as_refusal(e: fwaste_core::CoreError) -> Refusal {
    e.refusal()
        .cloned()
        .unwrap_or_else(|| Refusal::new(RefCode::Ref254, e.to_string()))
}

fn site() -> SiteId {
    SiteId::new("e124").unwrap()
}

fn ticket_payload(i: &Inputs) -> Result<(Value, i128), Refusal> {
    let gross = weighed(&i.gross_st)?;
    let tare = weighed(&i.tare_st)?;
    let net = gross.checked_sub(tare).map_err(as_refusal)?;
    let day = valid().start();
    let scale = TicketScaleClass::CertifiedStatic;
    let source = TicketTareSource::Weighed;
    let ticket = ScaleTicket {
        id: i.ticket.clone(),
        site_id: site(),
        lane_id: "lane-1".into(),
        scale_class: Some(scale),
        tare_source: Some(source),
        basis: MassBasis::AsReceived,
        gross,
        tare,
        net,
        account_token: format!("{TRACE}:account"),
        vehicle_id: "fixture-truck".into(),
        material_id: "fixture-special".into(),
        source_class: SourceClass::Special,
        commercial_treatment: CommercialTreatment::GateFeePaid,
        profile_id: Some("fixture-profile".into()),
        price_lines: vec![],
        at: day,
        known_from: at(1),
    };
    let mut load = CustodyParcel {
        id: "load-1".into(),
        support: ParcelSupport::Load,
        material_id: ticket.material_id.clone(),
        source_class: ticket.source_class,
        commercial_treatment: ticket.commercial_treatment,
        measurement: ParcelMeasurement::Unmeasured,
        claims: vec![],
        created_at: at(0),
        cohort: Some(Placement {
            cell_id: DISPOSAL_CELL.into(),
            zone_id: "open-1".into(),
            lift_id: "lift-1".into(),
            placed_on: day,
            known_from: at(2),
            role: PlacementRole::Waste,
        }),
        role_events: vec![],
    };
    load.link_later_observation(&ticket.id, net, at(1))
        .map_err(as_refusal)?;
    let movement = CustodyMovement::scaled(
        "entry-1",
        "scale-house",
        DISPOSAL_CELL,
        &load.id,
        &ticket.id,
        scale,
        source,
        &ticket.lane_id,
        net,
        day,
        at(2),
        false,
    )
    .map_err(as_refusal)?;
    let doc = json!({"trace":TRACE,"ticket":i.ticket,"scale":"certified_static",
        "gross_st":i.gross_st,"tare_st":i.tare_st,"net_ug":net.ug().to_string(),
        "scale_ticket":ticket,"movement":movement,"parcel":load});
    let placed = placed_mass(&doc, day, at(2))?;
    Ok((doc, placed))
}

/// The debit uses the weighed waste received by the named cell. Neither the
/// convenient net field nor a signed ledger receipt alone establishes that fact.
fn placed_mass(doc: &Value, day: Date, cut: TxTime) -> Result<i128, Refusal> {
    let malformed =
        |_: serde_json::Error| Refusal::new(RefCode::Ref254, "invalid typed custody evidence");
    let ticket: ScaleTicket =
        serde_json::from_value(doc["scale_ticket"].clone()).map_err(malformed)?;
    let movement: CustodyMovement =
        serde_json::from_value(doc["movement"].clone()).map_err(malformed)?;
    let load: CustodyParcel = serde_json::from_value(doc["parcel"].clone()).map_err(malformed)?;
    let wrong = || {
        Refusal::new(
            RefCode::Ref254,
            "ticket or placement outside the E124 trace",
        )
    };
    if doc["trace"] != TRACE
        || doc["ticket"] != ticket.id
        || doc["scale"] != "certified_static"
        || ticket.scale_class != Some(TicketScaleClass::CertifiedStatic)
        || ticket.tare_source != Some(TicketTareSource::Weighed)
        || movement.at != day
        || movement.to_node != DISPOSAL_CELL
    {
        return Err(wrong());
    }
    let report = reconcile_cell_entries_at(
        &site(),
        day,
        cut,
        std::slice::from_ref(&ticket),
        &[movement],
        &[load],
    )
    .map_err(as_refusal)?
    .ok_or_else(wrong)?;
    if report.entries[0].effective_role != PlacementRole::Waste {
        return Err(Refusal::new(
            RefCode::Ref101,
            "cannot mix cover into a waste-only volume",
        ));
    }
    let measure = |value: &Value| -> Result<MassMeasurement, Refusal> {
        Ok(MassMeasurement {
            mass: weighed(value.as_str().ok_or_else(wrong)?)?,
            basis: ticket.basis,
            scale: ticket.scale_class.ok_or_else(wrong)?.to_core_scale_class(),
            tare: ticket.tare_source.ok_or_else(wrong)?.to_core(),
            instrument: None,
        })
    };
    let (gross, tare) = (measure(&doc["gross_st"])?, measure(&doc["tare_st"])?);
    let Movement::Conserved { residual } = gross.movement_to(&tare).map_err(as_refusal)? else {
        return Err(Refusal::new(RefCode::Ref109, "no conserved scale movement"));
    };
    let placed = report.waste_only.ug();
    if gross.mass != ticket.gross
        || tare.mass != ticket.tare
        || doc["net_ug"] != placed.to_string()
        || placed <= 0
        || residual.ug() != -placed
        || report.placed.cohort_year_total_ug != placed
    {
        return Err(Refusal::new(
            RefCode::Ref146,
            "scale literals, ticket and placed mass disagree",
        ));
    }
    Ok(placed)
}

/// S3: the airspace the net mass occupies, in cy, over the AUF interval and rounded outward.
fn debit_payload(net_ug: i128, auf: &Auf) -> Result<Value, Refusal> {
    auf.density(Some(AIRSPACE))?;
    let st = Ratio::new(net_ug, UG_PER_ST).unwrap();
    Ok(
        json!({"trace": TRACE, "net_ug": net_ug.to_string(), "auf": auf.to_json(),
              "cy": interval(st.checked_div(auf.hi()).unwrap(), st.checked_div(auf.lo()).unwrap())}),
    )
}

/// The E124 card, undiscounted and per cubic yard (see the module notes).
fn card_payload(offer: &Offer, auf: &Auf, lambda: &Lambda) -> Value {
    let (st, price) = (q(&offer.st), q(&offer.price_usd_per_st));
    let (l_lo, l_hi) = (q(&lambda.lo), q(&lambda.hi));
    let rev_lo = price.checked_mul(auf.lo()).unwrap();
    let rev_hi = price.checked_mul(auf.hi()).unwrap();
    let (m_lo, m_hi) = (
        rev_lo.checked_sub(l_hi).unwrap(),
        rev_hi.checked_sub(l_lo).unwrap(),
    );
    let result = if m_lo > Ratio::ZERO {
        json!({"kind": "robust", "action": "accept"})
    } else if m_hi < Ratio::ZERO {
        json!({"kind": "robust", "action": "decline"})
    } else {
        json!({"kind": "indeterminate", "break_even_lambda_usd_per_cy": interval(rev_lo, rev_hi)})
    };
    let point = q(&auf.point);
    json!({
        "trace": TRACE,
        "card": "e124.special_waste",
        "offer": offer.to_json(),
        "auf": auf.to_json(),
        "lambda": lambda.to_json(),
        "revenue_usd": d2(st.checked_mul(price).unwrap(), Rounding::HalfEven),
        "airspace_cy": interval(st.checked_div(auf.hi()).unwrap(), st.checked_div(auf.lo()).unwrap()),
        "revenue_usd_per_cy": interval(rev_lo, rev_hi),
        "margin_usd_per_cy": interval(m_lo, m_hi),
        "lambda_usd_per_st": interval(l_lo.checked_div(auf.hi()).unwrap(), l_hi.checked_div(auf.lo()).unwrap()),
        // The least price at which accepting holds over the whole AUF and λ sets, rounded up.
        "robust_accept_price_usd_per_st": d2(l_hi.checked_div(auf.lo()).unwrap(), Rounding::Ceiling),
        // E124's own figures at the measured point, as a check on the arithmetic only.
        "e124_point": {
            "airspace_cy": d2(st.checked_div(point).unwrap(), Rounding::HalfEven),
            "revenue_usd_per_cy": d2(price.checked_mul(point).unwrap(), Rounding::HalfEven),
        },
        "result": result,
    })
}

/// A point decision from the card: only a robust result has one (FWASTE-REF-400 otherwise).
fn point_decision(card: &Value) -> Result<String, Refusal> {
    match card["result"]["kind"].as_str() {
        Some("robust") => Ok(card["result"]["action"].as_str().unwrap().to_string()),
        _ => Err(Refusal::new(
            RefCode::Ref400,
            format!(
                "the decision flips inside λ [{}, {}] $/cy: break-even λ is {}–{} $/cy",
                card["lambda"]["lo_usd_per_cy"].as_str().unwrap(),
                card["lambda"]["hi_usd_per_cy"].as_str().unwrap(),
                card["result"]["break_even_lambda_usd_per_cy"]["lo"]
                    .as_str()
                    .unwrap(),
                card["result"]["break_even_lambda_usd_per_cy"]["hi"]
                    .as_str()
                    .unwrap(),
            ),
        )),
    }
}

/// The offer's opportunity cost as λ × ΔK. Always refused here: λ is uncertified, so no linear region is certified
/// (FWASTE-REF-124); the next action re-solves the finite change for the offer's airspace.
fn opportunity_cost(card: &Value) -> Result<String, Refusal> {
    let dk = format!(
        "{}..{}",
        card["airspace_cy"]["lo"].as_str().unwrap(),
        card["airspace_cy"]["hi"].as_str().unwrap()
    );
    Err(Refusal::new(
        RefCode::Ref124,
        format!("λ × ΔK for ΔK = {dk} cy with an uncertified λ is not a finite-change value"),
    )
    .with_arg("<dk>", dk))
}

/// λ per short ton: λ / AUF, which needs a measured density (FWASTE-REF-170 without one).
fn lambda_per_st(lambda: &Lambda, auf: Option<&Auf>) -> Result<(Ratio, Ratio), Refusal> {
    let Some(auf) = auf else {
        return Err(Refusal::new(
            RefCode::Ref170,
            "λ per ton asked with no measured density for the airspace",
        ));
    };
    auf.density(Some(AIRSPACE))?;
    Ok((
        q(&lambda.lo).checked_div(auf.hi()).unwrap(),
        q(&lambda.hi).checked_div(auf.lo()).unwrap(),
    ))
}

// ---------------------------------------------------------------------------------------------------------------
// The trace through the real ledger.
// ---------------------------------------------------------------------------------------------------------------

struct Trace {
    receipts: Vec<Receipt>,
    payloads: [Vec<u8>; 3],
    head: StateRoot,
}

fn occ(n: u8) -> OccurrenceId {
    OccurrenceId::from_bytes([n; 16])
}

fn valid() -> TimeInterval {
    TimeInterval::new(
        Date::new(2026, 12, 1).unwrap(),
        Date::new(2026, 12, 2).unwrap(),
    )
    .unwrap()
}

/// Admit one effect; a ledger refusal passes through unchanged.
fn admit(
    w: &mut Writer,
    n: u8,
    kind: EffectKind,
    payload: &[u8],
    parents: &[Receipt],
    tx: TxTime,
) -> Result<Receipt, Refusal> {
    let parents: Vec<_> = parents.iter().map(|r| r.key).collect();
    let it = Intent {
        occurrence: occ(n),
        kind,
        world: World::Sim,
        cell: COMPANY,
        payload,
        parents: &parents,
        valid: valid(),
        expected: None,
    };
    w.admit(&it, tx)
        .map_err(|e: LedgerError| e.refusal().cloned().expect("a ledger refusal"))
}

fn run_trace(ledger: &Path, i: &Inputs) -> Result<Trace, Refusal> {
    let (mut w, _) = Writer::open(ledger, "trace", at(1), 3600).expect("a fresh ledger opens");
    let (ticket, net) = ticket_payload(i)?;
    let ticket = canonical(&ticket);
    let t = admit(&mut w, 1, EffectKind::CustodyMove, &ticket, &[], at(2))?;
    let debit = canonical(&debit_payload(net, &i.auf)?);
    let d = admit(
        &mut w,
        2,
        EffectKind::AirspaceDebit,
        &debit,
        std::slice::from_ref(&t),
        at(3),
    )?;
    let card = canonical(&card_payload(&i.offer, &i.auf, &i.lambda));
    let c = admit(
        &mut w,
        3,
        EffectKind::Admission,
        &card,
        std::slice::from_ref(&d),
        at(4),
    )?;
    Ok(Trace {
        receipts: vec![t, d, c],
        payloads: [ticket, debit, card],
        head: w.head(),
    })
}

fn golden() -> Vec<u8> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/thin_trace_card.json");
    let mut bytes = std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    while bytes.last() == Some(&b'\n') {
        bytes.pop();
    }
    bytes
}

// ---------------------------------------------------------------------------------------------------------------
// Tests.
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn the_trace_runs_from_ticket_to_a_verified_receipt() {
    let started = Instant::now();
    let d = fresh("run");
    let i = e124();
    let t = run_trace(&d.join("ledger"), &i).expect("the trace runs");

    // S2: 36 − 16 = 20 st, conserved, in µg exactly.
    let ticket: Value = from_canonical_json(&t.payloads[0]).unwrap();
    assert_eq!(ticket["net_ug"], json!((20 * UG_PER_ST).to_string()));
    // S3: 20 st over AUF [0.38, 0.42] st/cy is [47.619…, 52.631…] cy, rounded outward.
    let debit: Value = from_canonical_json(&t.payloads[1]).unwrap();
    assert_eq!(debit["cy"], json!({"lo": "47.61", "hi": "52.64"}));
    // fwaste-core's own density arithmetic agrees: the debit's ends bracket the ticket's mass.
    let density = i.auf.density(Some(AIRSPACE)).unwrap();
    let cm3 = |cy: &str, r: Rounding| q(cy).checked_mul(cm3_per_cy()).unwrap().round(r);
    let lo = Volume::from_cm3(cm3("47.61", Rounding::Floor), AIRSPACE)
        .mass_interval(&density)
        .unwrap();
    let hi = Volume::from_cm3(cm3("52.64", Rounding::Ceiling), AIRSPACE)
        .mass_interval(&density)
        .unwrap();
    let net = Ratio::int(20 * UG_PER_ST).unwrap();
    assert!(
        lo.1 <= net && net <= hi.0,
        "the debit does not bracket the ticket"
    );
    // INV-LEDGER-1: the placement's consumption is a committed debit; the ticket alone is not one (FWASTE-REF-111).
    let ledger = d.join("ledger");
    journal::check_airspace_debits(&ledger, COMPANY, &[t.receipts[1].key])
        .expect("the debit covers the placement");
    let e = journal::check_airspace_debits(&ledger, COMPANY, &[t.receipts[0].key]).unwrap_err();
    assert_eq!(e.code(), Some(RefCode::Ref111));
    // Receipts: each holds in the ledger, and the exported bundle verifies offline.
    for r in &t.receipts {
        journal::verify_receipt(&ledger, r).expect("a receipt verifies");
    }
    export(&ledger, &d.join("bundle"), &t.receipts);
    let report = verify_bundle(&d.join("bundle"));
    let (env, code) = envelope(&report, AS_OF);
    assert_eq!(code, 0, "{:?}", env.refusals);
    let report = report.as_ref().unwrap();
    assert_eq!(report.journal_entries, Some(3));
    assert_eq!(report.head, Some(t.head.0.to_string()));
    assert_eq!(
        (
            report.receipts,
            report.payloads_verified,
            report.payloads_expired
        ),
        (3, 3, 0)
    );
    check_trace_receipt(&t, &env);
    step(
        "the_trace_runs_from_ticket_to_a_verified_receipt",
        started,
        &env.to_canonical_bytes().unwrap(),
        None,
    );
}

/// Replay the three related outputs with the registered commands, keeping
/// both the log and its private copy internally consistent after each edit.
fn check_trace_receipt(t: &Trace, env: &fwaste_wire::envelope::Envelope) {
    use fwaste_verify::e2e::{check_registered, expectations};
    let spec = std::process::Command::new("timeout")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args([
            "-k",
            "10",
            "30",
            "python3",
            "-I",
            "-B",
            "tests/e2e/bd-027/check_trace.py",
            "--registration",
        ])
        .output()
        .unwrap();
    assert!(spec.status.success(), "{:?}", spec.stderr);
    let spec: Value = serde_json::from_slice(&spec.stdout).unwrap();
    let rows = &spec["steps"].as_array().unwrap()[2..5];
    let steps = expectations(&json!(rows)).unwrap();
    let run = "trace-receipt-control";
    let check = |head: &str, card: &[u8], response: &[u8]| {
        let mut log = String::new();
        let mut captures = std::collections::BTreeMap::new();
        for (row, output) in rows.iter().zip([head.as_bytes(), card, response]) {
            let mut line = row.clone();
            line.as_object_mut().unwrap().remove("verb");
            line["run_id"] = json!(run);
            line["gate"] = spec["gate"].clone();
            line["log"] = json!("ADR-VER-04");
            line["duration_ms"] = json!(0);
            line["envelope_digest"] = json!(format!("sha256:{:x}", Sha256::digest(output)));
            let text = format!("{line}\n");
            log.push_str(&text);
            captures.insert(
                row["step"].as_str().unwrap(),
                [text.as_bytes(), output].concat(),
            );
        }
        check_registered(&log, run, "GATE-SCOPE-02", &steps, |name| {
            captures
                .remove(name)
                .ok_or_else(|| format!("missing {name}"))
        })
    };
    let head = t.head.0.to_string();
    let card = &t.payloads[2];
    let body = env.to_canonical_bytes().unwrap();
    assert_eq!(check(&head, card, &body), Ok(3));
    for other in ["wrong".to_owned(), format!("sha256:{}", "a".repeat(64))] {
        assert!(
            check(&other, card, &body)
                .unwrap_err()
                .contains("trace root")
        );
    }
    assert!(
        check(&head, b"{}", &body)
            .unwrap_err()
            .contains("reviewed trace card")
    );
    for (field, value) in [
        ("receipts", json!(2)),
        ("journal_entries", json!(4)),
        ("payloads_verified", json!(2)),
        ("payloads_expired", json!(1)),
        ("unattested", json!(["extra"])),
    ] {
        let mut edited: Value = serde_json::from_slice(&body).unwrap();
        edited["result"][field] = value;
        let error = check(&head, card, &to_canonical_bytes(&edited).unwrap()).unwrap_err();
        assert!(error.contains("receipt counts"), "{field}: {error}");
    }
}

#[test]
fn the_card_matches_the_independently_computed_golden() {
    let started = Instant::now();
    let i = e124();
    let card = card_payload(&i.offer, &i.auf, &i.lambda);
    let bytes = canonical(&card);
    assert_eq!(
        String::from_utf8(bytes.clone()).unwrap(),
        String::from_utf8(golden()).unwrap(),
        "the card differs from the golden that tests/e2e/bd-027/card_check.js computes"
    );
    // E124's row (FACT-R): 500 kt at 0.40 st/cy consumes 1.25 M cy for $22.5M, $18/cy.
    assert_eq!(
        card["e124_point"],
        json!({"airspace_cy": "1250000.00", "revenue_usd_per_cy": "18.00"})
    );
    assert_eq!(card["revenue_usd"], json!("22500000.00"));
    // $45/st × [0.38, 0.42] st/cy = [17.10, 18.90] $/cy against λ ∈ [0, 32] $/cy: the sign flips inside.
    assert_eq!(
        card["revenue_usd_per_cy"],
        json!({"lo": "17.10", "hi": "18.90"})
    );
    assert_eq!(
        card["margin_usd_per_cy"],
        json!({"lo": "-14.90", "hi": "18.90"})
    );
    assert_eq!(card["result"]["kind"], json!("indeterminate"));
    // Accepting is robust only at $32 / 0.38 = $84.2105…/st or more.
    assert_eq!(card["robust_accept_price_usd_per_st"], json!("84.22"));
    step(
        "the_card_matches_the_independently_computed_golden",
        started,
        &bytes,
        None,
    );
}

#[test]
fn the_trace_replays_from_the_bundle_alone() {
    let started = Instant::now();
    let d = fresh("replay");
    let t = run_trace(&d.join("ledger"), &e124()).unwrap();
    let bundle = d.join("bundle");
    export(&d.join("ledger"), &bundle, &t.receipts);
    journal::replay(&bundle, true)
        .unwrap()
        .check()
        .expect("the exported journal replays");
    let records = journal::records(&bundle).unwrap();
    assert_eq!(records.len(), 3);
    let (cas, retention) = (Cas::at(&bundle), Retention::load(&bundle).unwrap());
    let read = |n: usize| -> Value {
        from_canonical_json(&cas.get(&records[n].0.payload, &retention).unwrap()).unwrap()
    };
    let (ticket, debit, card) = (read(0), read(1), read(2));
    // Each payload is re-derived from what the bundle holds, and the chain of parents is the trace's.
    let i = Inputs {
        ticket: ticket["ticket"].as_str().unwrap().into(),
        gross_st: ticket["gross_st"].as_str().unwrap().into(),
        tare_st: ticket["tare_st"].as_str().unwrap().into(),
        auf: Auf::from_json(&debit["auf"]),
        lambda: Lambda::from_json(&card["lambda"]),
        offer: Offer::from_json(&card["offer"]),
    };
    let body = &records[0].0;
    assert_eq!(body.cell, COMPANY);
    let net = placed_mass(
        &ticket,
        body.valid_start,
        TxTime::from_unix_seconds(body.tx_time),
    )
    .unwrap();
    let (again, expected_net) = ticket_payload(&i).unwrap();
    assert_eq!(net, expected_net);
    assert_eq!(canonical(&again), t.payloads[0]);
    assert_eq!(
        canonical(&debit_payload(net, &i.auf).unwrap()),
        t.payloads[1]
    );
    assert_eq!(
        canonical(&card_payload(
            &i.offer,
            &Auf::from_json(&card["auf"]),
            &i.lambda
        )),
        t.payloads[2]
    );
    assert_eq!(
        [records[0].0.kind, records[1].0.kind, records[2].0.kind],
        [
            EffectKind::CustodyMove,
            EffectKind::AirspaceDebit,
            EffectKind::Admission
        ]
    );
    assert!(records[0].0.parents.is_empty());
    assert_eq!(records[1].0.parents, [records[0].0.key()]);
    assert_eq!(records[2].0.parents, [records[1].0.key()]);
    // A replay from changed inputs does not reproduce the card.
    let mut other = i.lambda.clone();
    other.hi = "31".into();
    assert_ne!(
        canonical(&card_payload(&i.offer, &i.auf, &other)),
        t.payloads[2]
    );
    step(
        "the_trace_replays_from_the_bundle_alone",
        started,
        &t.payloads[2],
        None,
    );
}

#[test]
fn the_trace_is_bitwise_deterministic() {
    let started = Instant::now();
    let d = fresh("det");
    let a = run_trace(&d.join("a"), &e124()).unwrap();
    let b = run_trace(&d.join("b"), &e124()).unwrap();
    assert_eq!(a.payloads, b.payloads);
    assert_eq!(a.head, b.head, "the same trace gives the same state root");
    assert_eq!(
        a.receipts.iter().map(|r| r.key).collect::<Vec<_>>(),
        b.receipts.iter().map(|r| r.key).collect::<Vec<_>>()
    );
    step(
        "the_trace_is_bitwise_deterministic",
        started,
        a.head.0.to_string().as_bytes(),
        None,
    );
}

#[test]
fn a_verifiable_receipt_does_not_certify_a_cell_entry() {
    let (clean, net) = ticket_payload(&e124()).unwrap();
    let check = |doc: &Value| placed_mass(doc, valid().start(), at(2));
    assert_eq!(check(&clean), Ok(net));
    for (field, bad, code) in [
        ("/gross_st", json!("35.999"), RefCode::Ref146),
        ("/net_ug", json!((net + 1).to_string()), RefCode::Ref146),
        (
            "/movement/exact",
            json!((net - 1).to_string()),
            RefCode::Ref146,
        ),
        (
            "/parcel/measurement/observation_ticket_id",
            json!("E124-T9999"),
            RefCode::Ref254,
        ),
        ("/parcel/cohort", Value::Null, RefCode::Ref118),
        ("/parcel/cohort/role", json!("daily_cover"), RefCode::Ref101),
        ("/scale_ticket/profile_id", Value::Null, RefCode::Ref808),
    ] {
        let mut doc = clean.clone();
        *doc.pointer_mut(field).unwrap() = bad;
        let r = check(&doc).unwrap_err();
        assert_eq!(r.code, code, "{field}");
        r.next().check().unwrap();
    }
    let mut wrong = clean;
    wrong["parcel"]["cohort"]["cell_id"] = json!("cell-2");
    let d = fresh("wrong-cell");
    let ledger = d.join("ledger");
    let bundle = d.join("export");
    let (mut writer, _) = Writer::open(&ledger, "trace", at(1), 3600).unwrap();
    let receipt = admit(
        &mut writer,
        1,
        EffectKind::CustodyMove,
        &canonical(&wrong),
        &[],
        at(2),
    )
    .unwrap();
    drop(writer);
    export(&ledger, &bundle, &[receipt]);
    assert_eq!(envelope(&verify_bundle(&bundle), AS_OF).1, 0);
    let body = &journal::records(&bundle).unwrap()[0].0;
    let bytes = Cas::at(&bundle)
        .get(&body.payload, &Retention::load(&bundle).unwrap())
        .unwrap();
    let committed: Value = from_canonical_json(&bytes).unwrap();
    assert_eq!(wrong, committed);
    assert_eq!(check(&committed).unwrap_err().code, RefCode::Ref254);
}

/// A refusal crosses the wire with its registry exit and next action.
fn on_the_wire(r: &Refusal, code: RefCode) -> Vec<u8> {
    assert_eq!(r.code, code, "{r:?}");
    let env = r.envelope("trace.card", AS_OF);
    env.check().unwrap();
    assert_eq!(env.exit.code(), code.def().exit);
    env.to_canonical_bytes().unwrap()
}

#[test]
fn a_point_decision_inside_the_flip_is_refused() {
    let started = Instant::now();
    let i = e124();
    let card = card_payload(&i.offer, &i.auf, &i.lambda);
    let r = point_decision(&card).unwrap_err();
    let bytes = on_the_wire(&r, RefCode::Ref400);
    assert_eq!(r.next().kind, NextActionKind::Human);
    assert_eq!(
        card["result"]["break_even_lambda_usd_per_cy"],
        json!({"lo": "17.10", "hi": "18.90"})
    );
    // Outside the flip the card is robust and has a point answer.
    let mut low = i.lambda.clone();
    low.hi = "17".into();
    assert_eq!(
        point_decision(&card_payload(&i.offer, &i.auf, &low)).unwrap(),
        "accept"
    );
    let mut high = i.lambda.clone();
    high.lo = "19".into();
    assert_eq!(
        point_decision(&card_payload(&i.offer, &i.auf, &high)).unwrap(),
        "decline"
    );
    step(
        "a_point_decision_inside_the_flip_is_refused",
        started,
        &bytes,
        Some(&r),
    );
}

#[test]
fn lambda_times_airspace_is_never_offered_as_the_opportunity_cost() {
    let started = Instant::now();
    let i = e124();
    let r = opportunity_cost(&card_payload(&i.offer, &i.auf, &i.lambda)).unwrap_err();
    let bytes = on_the_wire(&r, RefCode::Ref124);
    assert_eq!(
        r.next().argv,
        [
            "fwaste",
            "airspace",
            "value",
            "--finite",
            "1190476.19..1315789.48"
        ]
    );
    step(
        "lambda_times_airspace_is_never_offered_as_the_opportunity_cost",
        started,
        &bytes,
        Some(&r),
    );
}

#[test]
fn lambda_per_ton_needs_a_measured_density() {
    let started = Instant::now();
    let i = e124();
    let r = lambda_per_st(&i.lambda, None).unwrap_err();
    let bytes = on_the_wire(&r, RefCode::Ref170);
    let (lo, hi) = lambda_per_st(&i.lambda, Some(&i.auf)).unwrap();
    assert_eq!(
        (d2(lo, Rounding::Floor), d2(hi, Rounding::Ceiling)),
        ("0.00".to_string(), "84.22".to_string())
    );
    // A density with no named state is refused by fwaste-core and passes through unchanged (FWASTE-REF-141).
    assert_eq!(i.auf.density(None).unwrap_err().code, RefCode::Ref141);
    step(
        "lambda_per_ton_needs_a_measured_density",
        started,
        &bytes,
        Some(&r),
    );
}

#[test]
fn a_reused_ticket_occurrence_reaches_the_caller_unchanged() {
    let started = Instant::now();
    let d = fresh("reuse");
    let i = e124();
    let t = run_trace(&d.join("ledger"), &i).unwrap();
    let (mut w, _) = Writer::open(&d.join("ledger"), "trace", at(10), 3600).unwrap();
    // The ticket's occurrence again, with another tare: a different intent under a reused id.
    let mut other = i.clone();
    other.tare_st = "15.000".into();
    let payload = canonical(&ticket_payload(&other).unwrap().0);
    let r = admit(&mut w, 1, EffectKind::CustodyMove, &payload, &[], at(11)).unwrap_err();
    let bytes = on_the_wire(&r, RefCode::Ref532);
    assert_eq!(
        r.next(),
        RefCode::Ref532.next(),
        "the ledger's next action, not a rewritten one"
    );
    assert_eq!(w.head(), t.head, "nothing was written");
    step(
        "a_reused_ticket_occurrence_reaches_the_caller_unchanged",
        started,
        &bytes,
        Some(&r),
    );
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

    /// Over generated AUF intervals, λ intervals, prices and tickets: the debit brackets the ticket's mass in
    /// `fwaste-core`'s own density arithmetic, and the card is robust exactly when the exact margin interval
    /// excludes zero, with the matching action.
    #[test]
    fn the_card_and_debit_agree_with_exact_arithmetic(
        auf_lo in 20u32..60, auf_w in 1u32..20, l_lo in 0u32..40, l_w in 0u32..40,
        price in 1u32..120, net_kst in 1u32..60_000,
    ) {
        let auf = Auf {
            claim: "auf.prop".into(),
            point: format!("0.{:02}", auf_lo),
            lo: format!("0.{:02}", auf_lo),
            hi: format!("0.{:02}", auf_lo + auf_w),
        };
        let lambda = Lambda { lo: l_lo.to_string(), hi: (l_lo + l_w).to_string(), regimes: vec!["lifetime".into()] };
        let offer = Offer { st: "1000".into(), price_usd_per_st: price.to_string(), years: "1".into() };
        let card = card_payload(&offer, &auf, &lambda);
        let p = Ratio::int(i128::from(price)).unwrap();
        let m_lo = p.checked_mul(auf.lo()).unwrap().checked_sub(Ratio::int(i128::from(l_lo + l_w)).unwrap()).unwrap();
        let m_hi = p.checked_mul(auf.hi()).unwrap().checked_sub(Ratio::int(i128::from(l_lo)).unwrap()).unwrap();
        let want = if m_lo > Ratio::ZERO { Some("accept") } else if m_hi < Ratio::ZERO { Some("decline") } else { None };
        match want {
            Some(a) => prop_assert_eq!(point_decision(&card).unwrap(), a),
            None => prop_assert_eq!(point_decision(&card).unwrap_err().code, RefCode::Ref400),
        }
        // The debit for net_kst / 1000 st brackets that mass.
        let net = i128::from(net_kst) * UG_PER_ST / 1000;
        let debit = debit_payload(net, &auf).unwrap();
        let density = auf.density(Some(AIRSPACE)).unwrap();
        let cm3 = |k: &str, r: Rounding| q(debit["cy"][k].as_str().unwrap()).checked_mul(cm3_per_cy()).unwrap().round(r);
        let lo = Volume::from_cm3(cm3("lo", Rounding::Floor), AIRSPACE).mass_interval(&density).unwrap();
        let hi = Volume::from_cm3(cm3("hi", Rounding::Ceiling), AIRSPACE).mass_interval(&density).unwrap();
        let m = Ratio::int(net).unwrap();
        prop_assert!(lo.1 <= m && m <= hi.0, "debit {} does not bracket {} µg", debit["cy"], net);
    }
}
