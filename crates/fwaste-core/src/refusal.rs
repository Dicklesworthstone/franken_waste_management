//! The refusals `fwaste-core` raises (§12.3). All are exit 3, "refused by rule". [`crate::registry`] holds every code
//! in the plan's catalog; this module types the ones the units, money and time layers (BD-012) and the wording guards
//! (BD-014, [`crate::wording`]) raise. The wording guards' next actions are read from the registry. The BD-012 codes
//! keep hand-written next actions that spell out the registry's terse text; a test holds each to its registry entry's
//! exit, kind and argv.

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
    /// Per-year rate without a `YearBasis`.
    Ref120,
    /// A present value discounted again, or values at different `valued_at` dates added (review E01).
    Ref123,
    /// Exact mass outside the declared input-resolution domain without a `RoundingResidual` (review A01).
    Ref126,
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
}

impl RefCode {
    pub const ALL: [RefCode; 18] = [
        RefCode::Ref100,
        RefCode::Ref101,
        RefCode::Ref103,
        RefCode::Ref120,
        RefCode::Ref123,
        RefCode::Ref126,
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
            RefCode::Ref120 => 120,
            RefCode::Ref123 => 123,
            RefCode::Ref126 => 126,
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
            RefCode::Ref120 => "FWASTE-REF-120",
            RefCode::Ref123 => "FWASTE-REF-123",
            RefCode::Ref126 => "FWASTE-REF-126",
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
        }
    }

    /// This code's next action. Of the codes typed here only REF-906's registered action names a verb; the rest
    /// are steps a human or the calling agent takes on its input.
    pub fn next(self) -> NextAction {
        match self {
            RefCode::Ref100 => {
                NextAction::human("name the basis: st or t for mass, HHV or LHV for energy")
            }
            RefCode::Ref101 => {
                NextAction::human("restate the volume with its VolumeState, or use mass")
            }
            RefCode::Ref103 => NextAction::human(
                "convert to one basis first (KA-WST-03: w_wet = w_dry / (1 + w_dry), w_dry = w_wet / (1 - w_wet))",
            ),
            RefCode::Ref120 => NextAction::human(
                "state the YearBasis: calendar, fiscal with its start month, or reporting year with a stated offset",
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

/// When a refused call may be retried.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RetryClass {
    /// Only with changed input; the same call refuses again.
    AfterInputChange,
}

impl RetryClass {
    pub fn as_str(self) -> &'static str {
        match self {
            RetryClass::AfterInputChange => "after_input_change",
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
}

impl Refusal {
    pub fn new(code: RefCode, cause: impl Into<String>) -> Refusal {
        Refusal {
            code,
            cause: cause.into(),
            evidence: Vec::new(),
            retry: RetryClass::AfterInputChange,
        }
    }

    pub fn exit(&self) -> ExitCode {
        ExitCode::Refused
    }

    pub fn next(&self) -> NextAction {
        self.code.next()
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
            let r = Refusal::new(code, "test");
            r.to_wire().check().unwrap();
            let env = r.envelope("units.convert", "2027-01-01T00:00:00Z");
            env.check().unwrap();
            assert_eq!(env.exit.code(), 3);
        }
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
