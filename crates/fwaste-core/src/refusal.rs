//! The typed refusals (§12.3). [`crate::registry`] holds every code in the plan's catalog; this module types the ones
//! raised so far: by the units, money and time layers (BD-012) and the wording guards (BD-014, [`crate::wording`]),
//! all exit 3; by `fwaste-ledger` (BD-015, BD-016), exits 3–9; and by the claim model (BD-013, [`crate::claim`]),
//! exits 3, 4 and 7. Each refusal's exit comes from its registry entry. The wording guards', ledger's and claim
//! model's next actions are read from the registry. The BD-012 codes keep hand-written next actions that spell out
//! the registry's terse text; a test holds each to its registry entry's exit, kind and argv.

use crate::registry::{self, NextDef, RefusalDef};
use fwaste_wire::envelope::{
    Determinism, Envelope, ExitCode, FmtEnv1, NextAction, WireRefusal, World,
};
use fwaste_wire::noclaim::NoClaimFlags;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RefCode {
    /// Mass or energy basis missing or mixed, or a bare "ton".
    Ref100,
    /// Volume without a `VolumeState`, or summed across states.
    Ref101,
    /// Moisture or BMP basis swap.
    Ref103,
    /// Airspace consumed with no ledger entry (INV-LEDGER-1; INV-P11).
    Ref111,
    /// A forecast registered after its resolution data existed (BD-016).
    Ref206,
    /// Calibration and validation share a path (BD-018; GATE-DATA-02).
    Ref207,
    /// Backdated knowledge path in calibration (BD-018; INV-P13 / GATE-DATA-02).
    Ref208,
    /// A public prospective claim backed only by a `LocalSequence` witness (BD-016, OPEN-FCST-1).
    Ref216,
    /// Per-year rate without a `YearBasis`.
    Ref120,
    /// A nominal flow discounted on a real curve, or the reverse (OPEN-AIR-5; review E01).
    Ref121,
    /// A decision that mixes airspace-value bases: contribution on one side, gross gate revenue on the other
    /// (ADR-AIR-08; raised by the E124 card, BD-084a).
    Ref122,
    /// A present value discounted again, or values at different `valued_at` dates added (review E01).
    Ref123,
    /// Marginal λ multiplied by a finite quantity as a stock or finite-change value outside a certified linear region
    /// (review E04; raised first by the thin trace, BD-027).
    Ref124,
    /// Exact mass outside the declared input-resolution domain without a `RoundingResidual` (review A01).
    Ref126,
    /// λ per ton without a measured density (ADR-AIR-05's per-ton form; BD-027).
    Ref170,
    /// A book or depletion average offered as a scarcity price (KA-WST-45).
    Ref171,
    /// The new delivery does not fit the remaining or period capacity.
    Ref302,
    /// A point decision asked for while the λ interval flips it: the answer is `Indeterminate` plus the
    /// discriminating test (ADR-AIR-05; BD-027).
    Ref400,
    /// Internalization rate used as an objective; it is reported only (raised by the E124 card, BD-084a).
    Ref174,
    /// A local KPI used as a desk objective instead of the company score (§42; BD-084a).
    Ref185,
    /// Unprofiled special waste: a profile with no determination (§4.3; raised by the E124 card, BD-084a).
    Ref808,
    /// An unload would finish after the gate closes (BD-239).
    Ref815,
    /// The body is full or the crew would miss its return window (BD-239).
    Ref840,
    /// A pickup would exceed the truck's legal payload (BD-239).
    Ref841,
    /// A stationary wait at or beyond either support boundary (INV-XFER-1).
    Ref152,
    /// Long-haul terms or a graded assumption are missing.
    Ref154,
    /// A transfer intake would exceed the remaining daily limit (INV-XFER-2).
    Ref845,
    /// tons ↔ yd³ via a density with no named state.
    Ref141,
    /// Transfer price used as a decision input.
    Ref173,
    /// Mixed price bases in one series.
    Ref179,
    /// t vs st vs cy without a declared AUF set.
    Ref906,
    /// Wording guard: a regulatory compliance claim ("complies with", "in compliance").
    Ref490,
    /// Wording guard: an engineering sign-off ("certified", "engineered", "safe factor").
    Ref491,
    /// Wording guard: a point capacity disclosure ("remaining capacity is <n>").
    Ref492,
    /// Wording guard: an emissions report ("emissions are", "emissions report").
    Ref493,
    /// Wording guard: a waste acceptance determination ("acceptable waste", "non-hazardous").
    Ref494,
    /// Wording guard: a competition-law clearance ("lawful", "cleared", "safe harbour").
    Ref495,
    /// Wording guard: a billing entitlement determination ("customer owes", "overcharged").
    Ref496,
    /// Wording guard: certainty applied to a forecast ("will reach", "guarantees").
    Ref497,
    /// Mandate scope or exposure exceeded; here, a status lookup by a requester whose mandate has expired (ADR-LEDGER-02).
    Ref301,
    /// Inclusion offered as completeness, or a census manifest missing or mismatched (ADR-LEDGER-04).
    Ref509,
    /// Ledger on an unqualified remote filesystem, or a stale fenced writer (ADR-LEDGER-06).
    Ref510,
    /// Payload expired or its key destroyed under its retention authority (ADR-LEDGER-08).
    Ref511,
    /// CAS digest mismatch: a stored artifact does not re-hash to its address (INV-LEDGER-2).
    Ref530,
    /// Replay mismatch at the same determinism class (ADR-LEDGER-03).
    Ref531,
    /// Occurrence id reused with a different payload (ADR-LEDGER-01).
    Ref532,
    /// Outcome unknown after a lost acknowledgement (ADR-LEDGER-02).
    Ref533,
    /// A verb registered for a later milestone than this build's (BD-030).
    Ref535,
    /// A gate PASS not produced by an independent runner, or a runner attestation that fails offline verification
    /// (ADR-VER-02; BD-021).
    Ref536,
    /// A bead closed without a gate record or KA run id (ADR-VER-05; BD-022).
    Ref537,
    /// A locked KA revision, fixture or note edited in place or removed (ADR-VER-06; BD-024).
    Ref538,
    /// A commit's planned digest differs from the current one; here, an `ExpectedState` that is no longer the ledger head.
    Ref539,
    /// A milestone's exit depends on a gate scheduled after the milestone, or a gate has no class (§60.3; BD-008).
    Ref540,
    /// A plan registry that is inconsistent: here, the KA register (an undefined or stale reference, a broken rule,
    /// an unlocked part; §60.3, BD-024).
    Ref541,
    /// An `Estimated` value used where the consumer's ceiling requires a `Known` one (BD-013).
    Ref201,
    /// Unstated uncertainty, including missing justified bounds after a monitor breach (ADR-FCST-03).
    Ref202,
    /// A claim without an evidence class or basis (INV-P2, INV-CLAIM-1; BD-013).
    Ref210,
    /// Statistical or structural set members intersected without a jointly valid basis or a named fusion rule (ADR-CLAIM-05; BD-013).
    Ref213,
    /// Independence assumed between claims that share an observation event, a common-mode error or a calibration (ADR-CLAIM-04; BD-013).
    Ref214,
    /// An absent source row read as a censored or zero value without applicability evidence (ADR-CLAIM-03; BD-013).
    Ref217,
    /// A point value asked of a set-only quantity; the set is returned instead (G-CLAIM-1; BD-013).
    Ref230,
    /// Back-cast history (reported method OTHER) cited as measured (BD-013).
    Ref232,
    /// Shadow data offered to the twin or another tenant (W10; BD-013 raises it for a Shadow claim offered to the twin store).
    Ref705,
    /// An empty intersection of jointly valid set members, both sides shown (ADR-CLAIM-05; BD-013).
    Ref904,
    /// Two records of one site whose points cannot both be right (BD-038).
    Ref903,
    /// A forecast to be scored by a release that was withheld or rescinded (BD-038).
    Ref902,
    /// Two surveys on different datums, or with stockpiles left in the surface (BD-039).
    Ref114,
    /// Settlement credited as room in a zone that cannot take waste (BD-039).
    Ref115,
    /// Settlement under final cover counted as room with no authorized refill (BD-039).
    Ref165,
    /// A joined-site error scale transferred to an unjoined or sub-threshold site without a coverage indicator and a widened prior (C021, INV-CLAIM-3; BD-013).
    Ref907,
    /// Read of sealed truth, a seed or a mark table (ADR-GYM-04; BD-020).
    Ref604,
    /// A private terminal mark table or its receipt differs from the pinned commitment.
    Ref605,
    /// Sim truth component breach: a kernel bug, and the run is quarantined (INV-STREAM-2; BD-020).
    Ref119,
    /// Composition not closed on one basis (BD-062; GATE-STREAM-02).
    Ref105,
    /// Residual written as a plug, including an MRF residual booked as moisture loss (BD-060, BD-064; INV-STREAM-3).
    Ref108,
    /// Estimated move as CustodyMass, or agent-side conserved composition (BD-060, BD-062; INV-STREAM-1).
    Ref109,
    /// Cell entry without placement cohort (BD-060; ADR-STREAM-04).
    Ref118,
    /// Mass asserted for an Unmeasured parcel, or a later weight back-dated to the collection event (BD-060; INV-STREAM-6).
    Ref127,
    /// Open-system balance with omitted boundary flow absorbed into residual, or carbon closed as inequality (BD-060/061).
    Ref131,
    /// Mass balance not exact, or plugged (BD-060, BD-064; INV-STREAM-3).
    Ref146,
    /// Service measure converted to mass without a weighed disposition (BD-061; INV-STREAM-5, KA-WST-81).
    Ref157,
    /// Wet-mass and carbon budgets cross-balanced (BD-061; INV-STREAM-4, KA-WST-80).
    Ref158,
    /// Stale source, prohibited use, isolated lane and absent snapshot (BD-037).
    Ref231,
    Ref250,
    Ref252,
    Ref253,
    /// Export or ticket quarantined (schema drift or missing scale class / tare / lane; G-TICKET-1).
    Ref254,
    /// Transport or truncation failure, and quarantined semantic drift.
    Ref256,
    Ref257,
    /// Hazardous determination or profile approval requested (BD-063; ADR-STREAM-06).
    Ref443,
    /// A billing finding counted as cash before it settled (BD-071; INV-CUST-2).
    Ref148,
    /// A billing review that never looked for accounts billed too much (BD-071; ADR-CUST-01).
    Ref155,
    /// A headcount offered as a schedule where a shift needs a qualification (BD-076; ADR-LABOR-01).
    Ref160,
    /// A saving that another decision already owns (BD-071; IW-01).
    Ref446,
}

impl RefCode {
    pub const ALL: [RefCode; 94] = [
        RefCode::Ref100,
        RefCode::Ref101,
        RefCode::Ref103,
        RefCode::Ref111,
        RefCode::Ref206,
        RefCode::Ref207,
        RefCode::Ref208,
        RefCode::Ref216,
        RefCode::Ref120,
        RefCode::Ref121,
        RefCode::Ref123,
        RefCode::Ref124,
        RefCode::Ref126,
        RefCode::Ref170,
        RefCode::Ref171,
        RefCode::Ref302,
        RefCode::Ref400,
        RefCode::Ref122,
        RefCode::Ref174,
        RefCode::Ref185,
        RefCode::Ref808,
        RefCode::Ref815,
        RefCode::Ref840,
        RefCode::Ref841,
        RefCode::Ref152,
        RefCode::Ref154,
        RefCode::Ref845,
        RefCode::Ref141,
        RefCode::Ref173,
        RefCode::Ref179,
        RefCode::Ref906,
        RefCode::Ref490,
        RefCode::Ref491,
        RefCode::Ref492,
        RefCode::Ref493,
        RefCode::Ref494,
        RefCode::Ref495,
        RefCode::Ref496,
        RefCode::Ref497,
        RefCode::Ref301,
        RefCode::Ref509,
        RefCode::Ref510,
        RefCode::Ref511,
        RefCode::Ref530,
        RefCode::Ref531,
        RefCode::Ref532,
        RefCode::Ref533,
        RefCode::Ref535,
        RefCode::Ref536,
        RefCode::Ref537,
        RefCode::Ref538,
        RefCode::Ref539,
        RefCode::Ref540,
        RefCode::Ref541,
        RefCode::Ref201,
        RefCode::Ref202,
        RefCode::Ref210,
        RefCode::Ref213,
        RefCode::Ref214,
        RefCode::Ref217,
        RefCode::Ref230,
        RefCode::Ref232,
        RefCode::Ref705,
        RefCode::Ref904,
        RefCode::Ref903,
        RefCode::Ref902,
        RefCode::Ref114,
        RefCode::Ref115,
        RefCode::Ref165,
        RefCode::Ref907,
        RefCode::Ref604,
        RefCode::Ref605,
        RefCode::Ref119,
        RefCode::Ref105,
        RefCode::Ref108,
        RefCode::Ref109,
        RefCode::Ref118,
        RefCode::Ref127,
        RefCode::Ref131,
        RefCode::Ref146,
        RefCode::Ref157,
        RefCode::Ref158,
        RefCode::Ref231,
        RefCode::Ref250,
        RefCode::Ref252,
        RefCode::Ref253,
        RefCode::Ref254,
        RefCode::Ref256,
        RefCode::Ref257,
        RefCode::Ref443,
        RefCode::Ref148,
        RefCode::Ref155,
        RefCode::Ref160,
        RefCode::Ref446,
    ];

    /// The wording guards, in code order.
    pub const WORDING: [RefCode; 8] = [
        RefCode::Ref490,
        RefCode::Ref491,
        RefCode::Ref492,
        RefCode::Ref493,
        RefCode::Ref494,
        RefCode::Ref495,
        RefCode::Ref496,
        RefCode::Ref497,
    ];

    /// The number after `FWASTE-REF-`.
    pub fn number(self) -> u16 {
        match self {
            RefCode::Ref100 => 100,
            RefCode::Ref101 => 101,
            RefCode::Ref103 => 103,
            RefCode::Ref111 => 111,
            RefCode::Ref206 => 206,
            RefCode::Ref207 => 207,
            RefCode::Ref208 => 208,
            RefCode::Ref216 => 216,
            RefCode::Ref120 => 120,
            RefCode::Ref121 => 121,
            RefCode::Ref123 => 123,
            RefCode::Ref124 => 124,
            RefCode::Ref122 => 122,
            RefCode::Ref174 => 174,
            RefCode::Ref185 => 185,
            RefCode::Ref808 => 808,
            RefCode::Ref815 => 815,
            RefCode::Ref840 => 840,
            RefCode::Ref841 => 841,
            RefCode::Ref152 => 152,
            RefCode::Ref154 => 154,
            RefCode::Ref845 => 845,
            RefCode::Ref126 => 126,
            RefCode::Ref170 => 170,
            RefCode::Ref171 => 171,
            RefCode::Ref302 => 302,
            RefCode::Ref400 => 400,
            RefCode::Ref141 => 141,
            RefCode::Ref173 => 173,
            RefCode::Ref179 => 179,
            RefCode::Ref906 => 906,
            RefCode::Ref490 => 490,
            RefCode::Ref491 => 491,
            RefCode::Ref492 => 492,
            RefCode::Ref493 => 493,
            RefCode::Ref494 => 494,
            RefCode::Ref495 => 495,
            RefCode::Ref496 => 496,
            RefCode::Ref497 => 497,
            RefCode::Ref301 => 301,
            RefCode::Ref509 => 509,
            RefCode::Ref510 => 510,
            RefCode::Ref511 => 511,
            RefCode::Ref530 => 530,
            RefCode::Ref531 => 531,
            RefCode::Ref532 => 532,
            RefCode::Ref533 => 533,
            RefCode::Ref535 => 535,
            RefCode::Ref536 => 536,
            RefCode::Ref537 => 537,
            RefCode::Ref538 => 538,
            RefCode::Ref539 => 539,
            RefCode::Ref540 => 540,
            RefCode::Ref541 => 541,
            RefCode::Ref201 => 201,
            RefCode::Ref202 => 202,
            RefCode::Ref210 => 210,
            RefCode::Ref213 => 213,
            RefCode::Ref214 => 214,
            RefCode::Ref217 => 217,
            RefCode::Ref230 => 230,
            RefCode::Ref232 => 232,
            RefCode::Ref705 => 705,
            RefCode::Ref904 => 904,
            RefCode::Ref903 => 903,
            RefCode::Ref902 => 902,
            RefCode::Ref114 => 114,
            RefCode::Ref115 => 115,
            RefCode::Ref165 => 165,
            RefCode::Ref907 => 907,
            RefCode::Ref604 => 604,
            RefCode::Ref605 => 605,
            RefCode::Ref119 => 119,
            RefCode::Ref105 => 105,
            RefCode::Ref108 => 108,
            RefCode::Ref109 => 109,
            RefCode::Ref118 => 118,
            RefCode::Ref127 => 127,
            RefCode::Ref131 => 131,
            RefCode::Ref146 => 146,
            RefCode::Ref157 => 157,
            RefCode::Ref158 => 158,
            RefCode::Ref231 => 231,
            RefCode::Ref250 => 250,
            RefCode::Ref252 => 252,
            RefCode::Ref253 => 253,
            RefCode::Ref254 => 254,
            RefCode::Ref256 => 256,
            RefCode::Ref257 => 257,
            RefCode::Ref443 => 443,
            RefCode::Ref148 => 148,
            RefCode::Ref155 => 155,
            RefCode::Ref160 => 160,
            RefCode::Ref446 => 446,
        }
    }

    /// This code's entry in the registry.
    pub fn def(self) -> &'static RefusalDef {
        registry::lookup(self.number()).expect("every RefCode is registered (tested)")
    }

    pub fn code(self) -> &'static str {
        match self {
            RefCode::Ref100 => "FWASTE-REF-100",
            RefCode::Ref101 => "FWASTE-REF-101",
            RefCode::Ref103 => "FWASTE-REF-103",
            RefCode::Ref111 => "FWASTE-REF-111",
            RefCode::Ref206 => "FWASTE-REF-206",
            RefCode::Ref207 => "FWASTE-REF-207",
            RefCode::Ref208 => "FWASTE-REF-208",
            RefCode::Ref216 => "FWASTE-REF-216",
            RefCode::Ref120 => "FWASTE-REF-120",
            RefCode::Ref121 => "FWASTE-REF-121",
            RefCode::Ref123 => "FWASTE-REF-123",
            RefCode::Ref124 => "FWASTE-REF-124",
            RefCode::Ref122 => "FWASTE-REF-122",
            RefCode::Ref174 => "FWASTE-REF-174",
            RefCode::Ref185 => "FWASTE-REF-185",
            RefCode::Ref808 => "FWASTE-REF-808",
            RefCode::Ref815 => "FWASTE-REF-815",
            RefCode::Ref840 => "FWASTE-REF-840",
            RefCode::Ref841 => "FWASTE-REF-841",
            RefCode::Ref152 => "FWASTE-REF-152",
            RefCode::Ref154 => "FWASTE-REF-154",
            RefCode::Ref845 => "FWASTE-REF-845",
            RefCode::Ref126 => "FWASTE-REF-126",
            RefCode::Ref170 => "FWASTE-REF-170",
            RefCode::Ref171 => "FWASTE-REF-171",
            RefCode::Ref302 => "FWASTE-REF-302",
            RefCode::Ref400 => "FWASTE-REF-400",
            RefCode::Ref141 => "FWASTE-REF-141",
            RefCode::Ref173 => "FWASTE-REF-173",
            RefCode::Ref179 => "FWASTE-REF-179",
            RefCode::Ref906 => "FWASTE-REF-906",
            RefCode::Ref490 => "FWASTE-REF-490",
            RefCode::Ref491 => "FWASTE-REF-491",
            RefCode::Ref492 => "FWASTE-REF-492",
            RefCode::Ref493 => "FWASTE-REF-493",
            RefCode::Ref494 => "FWASTE-REF-494",
            RefCode::Ref495 => "FWASTE-REF-495",
            RefCode::Ref496 => "FWASTE-REF-496",
            RefCode::Ref497 => "FWASTE-REF-497",
            RefCode::Ref301 => "FWASTE-REF-301",
            RefCode::Ref509 => "FWASTE-REF-509",
            RefCode::Ref510 => "FWASTE-REF-510",
            RefCode::Ref511 => "FWASTE-REF-511",
            RefCode::Ref530 => "FWASTE-REF-530",
            RefCode::Ref531 => "FWASTE-REF-531",
            RefCode::Ref532 => "FWASTE-REF-532",
            RefCode::Ref533 => "FWASTE-REF-533",
            RefCode::Ref535 => "FWASTE-REF-535",
            RefCode::Ref536 => "FWASTE-REF-536",
            RefCode::Ref537 => "FWASTE-REF-537",
            RefCode::Ref538 => "FWASTE-REF-538",
            RefCode::Ref539 => "FWASTE-REF-539",
            RefCode::Ref540 => "FWASTE-REF-540",
            RefCode::Ref541 => "FWASTE-REF-541",
            RefCode::Ref201 => "FWASTE-REF-201",
            RefCode::Ref202 => "FWASTE-REF-202",
            RefCode::Ref210 => "FWASTE-REF-210",
            RefCode::Ref213 => "FWASTE-REF-213",
            RefCode::Ref214 => "FWASTE-REF-214",
            RefCode::Ref217 => "FWASTE-REF-217",
            RefCode::Ref230 => "FWASTE-REF-230",
            RefCode::Ref232 => "FWASTE-REF-232",
            RefCode::Ref705 => "FWASTE-REF-705",
            RefCode::Ref904 => "FWASTE-REF-904",
            RefCode::Ref903 => "FWASTE-REF-903",
            RefCode::Ref902 => "FWASTE-REF-902",
            RefCode::Ref114 => "FWASTE-REF-114",
            RefCode::Ref115 => "FWASTE-REF-115",
            RefCode::Ref165 => "FWASTE-REF-165",
            RefCode::Ref907 => "FWASTE-REF-907",
            RefCode::Ref604 => "FWASTE-REF-604",
            RefCode::Ref605 => "FWASTE-REF-605",
            RefCode::Ref119 => "FWASTE-REF-119",
            RefCode::Ref105 => "FWASTE-REF-105",
            RefCode::Ref108 => "FWASTE-REF-108",
            RefCode::Ref109 => "FWASTE-REF-109",
            RefCode::Ref118 => "FWASTE-REF-118",
            RefCode::Ref127 => "FWASTE-REF-127",
            RefCode::Ref131 => "FWASTE-REF-131",
            RefCode::Ref146 => "FWASTE-REF-146",
            RefCode::Ref157 => "FWASTE-REF-157",
            RefCode::Ref158 => "FWASTE-REF-158",
            RefCode::Ref231 => "FWASTE-REF-231",
            RefCode::Ref250 => "FWASTE-REF-250",
            RefCode::Ref252 => "FWASTE-REF-252",
            RefCode::Ref253 => "FWASTE-REF-253",
            RefCode::Ref254 => "FWASTE-REF-254",
            RefCode::Ref256 => "FWASTE-REF-256",
            RefCode::Ref257 => "FWASTE-REF-257",
            RefCode::Ref443 => "FWASTE-REF-443",
            RefCode::Ref148 => "FWASTE-REF-148",
            RefCode::Ref155 => "FWASTE-REF-155",
            RefCode::Ref160 => "FWASTE-REF-160",
            RefCode::Ref446 => "FWASTE-REF-446",
        }
    }

    /// This code's registered next action, `<placeholders>` unresolved ([`Refusal::next`] binds them). The BD-012
    /// codes keep hand-written human steps that spell out the registry's terse text (a test holds them to it).
    pub fn next(self) -> NextAction {
        match self {
            RefCode::Ref100 => NextAction::human(
                "Name the basis, st or t for mass, HHV or LHV for energy. For kt, confirm the basis and multiply the quantity by 1000 before entering st or t.",
            ),
            RefCode::Ref101 => {
                NextAction::human("restate the volume with its VolumeState, or use mass")
            }
            RefCode::Ref103 => NextAction::human(
                "convert to one basis first (KA-WST-03: w_wet = w_dry / (1 + w_dry), w_dry = w_wet / (1 - w_wet))",
            ),
            RefCode::Ref120 => NextAction::human(
                "state the YearBasis: calendar, fiscal with its start month, or reporting year with a stated offset",
            ),
            RefCode::Ref121 => NextAction::human(
                "deflate with the stated PriceLevel: discount real flows on a real curve, nominal on a nominal one",
            ),
            RefCode::Ref123 => NextAction::human("restate every value at one valuation date"),
            RefCode::Ref126 => NextAction::human(
                "keep the source literal and quantize explicitly, recording its RoundingResidual",
            ),
            RefCode::Ref141 => {
                NextAction::human("name the density's volume state, matching the volume's")
            }
            RefCode::Ref173 => {
                NextAction::human("use consolidated cash, not the internal transfer price")
            }
            RefCode::Ref179 => {
                NextAction::human("re-basis the series, or split it by price and accounting basis")
            }
            RefCode::Ref906 => NextAction::cmd(
                &["fwaste", "robot-docs", "units"],
                "declare the AUF set: converting airspace between t, st and cy needs an AUF kind",
            ),
            RefCode::Ref490
            | RefCode::Ref491
            | RefCode::Ref492
            | RefCode::Ref493
            | RefCode::Ref494
            | RefCode::Ref495
            | RefCode::Ref496
            | RefCode::Ref497 => registered_next(self.def()),
            // The ledger's codes (BD-015, BD-016): the registry's action, with `<placeholders>` bound where raised.
            RefCode::Ref111
            | RefCode::Ref206
            | RefCode::Ref207
            | RefCode::Ref208
            | RefCode::Ref216
            | RefCode::Ref301
            | RefCode::Ref509
            | RefCode::Ref510
            | RefCode::Ref511
            | RefCode::Ref530
            | RefCode::Ref531
            | RefCode::Ref532
            | RefCode::Ref533
            | RefCode::Ref535
            | RefCode::Ref536
            | RefCode::Ref539
            // The bead-closure audit's code (BD-022).
            | RefCode::Ref537
            // The KA register's codes (BD-024).
            | RefCode::Ref538
            | RefCode::Ref540
            | RefCode::Ref541
            // The claim codes (BD-013).
            | RefCode::Ref201
            | RefCode::Ref202
            | RefCode::Ref210
            | RefCode::Ref213
            | RefCode::Ref214
            | RefCode::Ref217
            | RefCode::Ref230
            | RefCode::Ref232
            | RefCode::Ref705
            | RefCode::Ref902
            | RefCode::Ref903
            | RefCode::Ref904
            | RefCode::Ref907
            // The survey codes (BD-039).
            | RefCode::Ref114
            | RefCode::Ref115
            | RefCode::Ref165
            // The sealer's codes (BD-020).
            | RefCode::Ref604
            | RefCode::Ref605
            | RefCode::Ref119
            // The thin trace's airspace codes (BD-027), owned by the M1 airspace beads (BD-083, BD-083b).
            | RefCode::Ref124
            | RefCode::Ref170
            | RefCode::Ref171
            | RefCode::Ref302
            | RefCode::Ref400
            // The E124 card's codes (BD-084a): 185 is its own; 122, 174 and 808 are raised at its boundary.
            | RefCode::Ref122
            | RefCode::Ref174
            | RefCode::Ref185
            | RefCode::Ref808
            | RefCode::Ref815
            | RefCode::Ref840
            | RefCode::Ref841
            | RefCode::Ref152
            | RefCode::Ref154
            | RefCode::Ref845
            // WP-06 stream, custody, transformation, composition, and profile codes (BD-060..BD-064).
            | RefCode::Ref105
            | RefCode::Ref108
            | RefCode::Ref109
            | RefCode::Ref118
            | RefCode::Ref127
            | RefCode::Ref131
            | RefCode::Ref146
            | RefCode::Ref157
            | RefCode::Ref158
            | RefCode::Ref231
            | RefCode::Ref250
            | RefCode::Ref252
            | RefCode::Ref253
            | RefCode::Ref254
            | RefCode::Ref256
            | RefCode::Ref257
            | RefCode::Ref443
            | RefCode::Ref148
            | RefCode::Ref155
            | RefCode::Ref160
            | RefCode::Ref446 => registered_next(self.def()),
        }
    }
}

/// The registry's next action as a wire `NextAction`.
pub fn registered_next(def: &RefusalDef) -> NextAction {
    match def.next {
        NextDef::Cmd { argv, text } => NextAction::cmd(argv, text),
        NextDef::Human { text } => NextAction::human(text),
    }
}

impl fmt::Display for RefCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

/// When a refused call may be retried (ADR-CORE-08).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RetryClass {
    /// Only with changed input; the same call refuses again.
    AfterInputChange,
    /// The same call is safe to repeat once the next action has run: it returns the committed result rather than a
    /// second effect (a lost acknowledgement, REF-533).
    Idempotent,
    /// Retrying cannot help: the stored evidence itself failed verification, or the failure is deterministic (a
    /// sim truth breach replays as the same breach).
    Never,
}

impl RetryClass {
    pub fn as_str(self) -> &'static str {
        match self {
            RetryClass::AfterInputChange => "after_input_change",
            RetryClass::Idempotent => "idempotent",
            RetryClass::Never => "never",
        }
    }

    /// The retry class a code is raised with.
    pub fn of(code: RefCode) -> RetryClass {
        match code {
            RefCode::Ref533 => RetryClass::Idempotent,
            RefCode::Ref509
            | RefCode::Ref530
            | RefCode::Ref531
            | RefCode::Ref604
            | RefCode::Ref605
            | RefCode::Ref119 => RetryClass::Never,
            _ => RetryClass::AfterInputChange,
        }
    }
}

/// A typed refusal: the rule that fired, why, and what to do next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub code: RefCode,
    pub cause: String,
    pub evidence: Vec<String>,
    pub retry: RetryClass,
    /// Values for the `<placeholders>` in the registered next action's argv, bound where the refusal is raised.
    pub args: Vec<(String, String)>,
}

impl Refusal {
    pub fn new(code: RefCode, cause: impl Into<String>) -> Refusal {
        Refusal {
            code,
            cause: cause.into(),
            evidence: Vec::new(),
            retry: RetryClass::of(code),
            args: Vec::new(),
        }
    }

    /// Bind `placeholder` (written with its brackets, `"<key>"`) in the next action's argv.
    pub fn with_arg(mut self, placeholder: &str, value: impl Into<String>) -> Refusal {
        self.args.push((placeholder.to_string(), value.into()));
        self
    }

    /// Add one line of evidence.
    pub fn with_evidence(mut self, line: impl Into<String>) -> Refusal {
        self.evidence.push(line.into());
        self
    }

    /// The registered exit: 3 for a rule (units, money, time, wording), 5–9 for the ledger's codes.
    pub fn exit(&self) -> ExitCode {
        ExitCode::from_code(self.code.def().exit).expect("registry exits are 2–9 (tested)")
    }

    /// The next action with this refusal's bound arguments. An unbound `<placeholder>` stays, and the wire check
    /// refuses it, so a raising site cannot forget one silently.
    pub fn next(&self) -> NextAction {
        let mut next = self.code.next();
        for a in &mut next.argv {
            if let Some((_, v)) = self.args.iter().find(|(p, _)| p == a) {
                *a = v.clone();
            }
        }
        next
    }

    pub fn to_wire(&self) -> WireRefusal {
        WireRefusal {
            code: self.code.code().to_string(),
            exit: self.exit(),
            cause: self.cause.clone(),
            evidence: self.evidence.clone(),
            next: self.next(),
            retry: self.retry.as_str().to_string(),
        }
    }

    /// The `FMT-ENV-1` envelope a verb returns when this refusal stops it.
    pub fn envelope(&self, verb: &str, as_of: &str) -> Envelope {
        Envelope {
            fmt: FmtEnv1,
            ok: false,
            exit: self.exit(),
            verb: verb.to_string(),
            world: World::Sim,
            mandate: None,
            principal: None,
            plan_digest: None,
            as_of: as_of.to_string(),
            determinism: Determinism::Bitwise,
            result: None,
            refusals: vec![self.to_wire()],
            next_actions: vec![self.next()],
            receipts: Vec::new(),
            no_claim: NoClaimFlags::NONE,
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.cause)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fwaste_wire::envelope::NextActionKind;

    #[test]
    fn every_code_crosses_the_wire_with_a_checked_next_action() {
        for code in RefCode::ALL {
            let mut r = Refusal::new(code, "test");
            let placeholders: Vec<String> = code
                .next()
                .argv
                .into_iter()
                .filter(|a| a.starts_with('<'))
                .collect();
            if !placeholders.is_empty() {
                // Unbound, the placeholder is refused on the wire; bound, it crosses.
                assert!(r.to_wire().check().is_err(), "{code}: unbound placeholder");
                for p in &placeholders {
                    r = r.with_arg(p, "sha256-0123");
                }
            }
            r.to_wire().check().unwrap();
            let env = r.envelope("ledger.admit", "2027-01-01T00:00:00Z");
            env.check().unwrap();
            assert_eq!(env.exit.code(), code.def().exit, "{code}");
        }
        assert_eq!(Refusal::new(RefCode::Ref100, "t").exit().code(), 3);
        assert_eq!(Refusal::new(RefCode::Ref533, "t").exit().code(), 9);
    }

    #[test]
    fn a_bound_argument_replaces_its_placeholder_and_nothing_else() {
        let r = Refusal::new(RefCode::Ref533, "lost ack").with_arg("<key>", "occ-1:sha256:ab");
        assert_eq!(
            r.next().argv,
            ["fwaste", "effect", "status", "occ-1:sha256:ab"]
        );
        assert_eq!(r.retry, RetryClass::Idempotent);
        let r = Refusal::new(RefCode::Ref533, "lost ack").with_arg("<other>", "x");
        assert_eq!(
            r.next().argv[3],
            "<key>",
            "a wrong placeholder binds nothing"
        );
    }

    /// Whether a raised refusal agrees with a registry entry: code, exit, next-action kind and, for a command, argv.
    fn agrees(code: RefCode, def: &RefusalDef) -> bool {
        let next = code.next();
        format!("FWASTE-REF-{}", def.code) == code.code()
            && def.exit == Refusal::new(code, "t").exit().code()
            && match def.next {
                NextDef::Cmd { argv, .. } => next.kind == NextActionKind::Cmd && next.argv == argv,
                NextDef::Human { .. } => next.kind == NextActionKind::Human,
            }
    }

    #[test]
    fn every_code_matches_its_registry_entry() {
        for code in RefCode::ALL {
            assert!(
                agrees(code, code.def()),
                "{code} disagrees with its registry entry"
            );
        }
        // Planted mismatches are caught: REF-906 held to REF-100's entry (wrong code, and a command where the
        // entry is human), and REF-906 held to a copy of its own entry with a different argv.
        assert!(!agrees(RefCode::Ref906, RefCode::Ref100.def()));
        let mut other_argv = *RefCode::Ref906.def();
        other_argv.next = NextDef::Cmd {
            argv: &["fwaste", "robot-docs", "time"],
            text: "",
        };
        assert!(!agrees(RefCode::Ref906, &other_argv));
    }

    #[test]
    fn the_registry_is_sorted_unique_and_every_exit_is_two_to_nine() {
        let codes: Vec<u16> = registry::REFUSALS.iter().map(|r| r.code).collect();
        assert!(codes.windows(2).all(|w| w[0] < w[1]));
        assert!(registry::REFUSALS.iter().all(|r| (2..=9).contains(&r.exit)));
        assert!(registry::lookup(1).is_none());
    }
}
