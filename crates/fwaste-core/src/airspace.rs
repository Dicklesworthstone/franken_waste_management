//! Landfill airspace between two surveys (BD-039; plan §25.2, ADR-AIR-01, ADR-AIR-02, ADJ-02).
//!
//! One volume identity, ΔV = waste + cover − settlement, gives three utilization factors that are never
//! interchangeable: gross (mass over waste and cover), net apparent (mass over the surveyed change) and waste only
//! (mass over waste). Every input is a range and every answer is the exact range the inputs allow.
//!
//! A zone holds waste only if it is authorized, accepted, not under final cover and has room left (INV-AIR-3). The
//! four are separate facts, so each one that stops it is named.

use crate::ratio::Ratio;
use crate::refusal::{RefCode, Refusal};
use crate::units::{AufKind, CoverInclusion, VolumeState};
use crate::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

pub mod paths;
pub mod value;

/// A closed range of exact values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    lo: Ratio,
    hi: Ratio,
}

/// A quotient of two ranges. It has no upper end when the divisor may be zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quotient {
    pub lo: Ratio,
    pub hi: Option<Ratio>,
}

impl Span {
    pub const ZERO: Span = Span {
        lo: Ratio::ZERO,
        hi: Ratio::ZERO,
    };

    pub fn new(lo: Ratio, hi: Ratio) -> CoreResult<Span> {
        if hi < lo {
            return Err(CoreError::Invalid(format!(
                "the range [{lo}, {hi}] is upside down"
            )));
        }
        Ok(Span { lo, hi })
    }

    pub fn lo(self) -> Ratio {
        self.lo
    }

    pub fn hi(self) -> Ratio {
        self.hi
    }

    pub fn contains(self, v: Ratio) -> bool {
        self.lo <= v && v <= self.hi
    }

    pub fn plus(self, o: Span) -> CoreResult<Span> {
        Span::new(self.lo.checked_add(o.lo)?, self.hi.checked_add(o.hi)?)
    }

    pub fn minus(self, o: Span) -> CoreResult<Span> {
        Span::new(self.lo.checked_sub(o.hi)?, self.hi.checked_sub(o.lo)?)
    }

    /// `self / divisor`, for a range that is nowhere negative. A divisor that reaches zero leaves no upper end; one
    /// that is nowhere positive leaves nothing to say.
    pub fn per(self, divisor: Span) -> CoreResult<Quotient> {
        if self.lo.is_negative() || divisor.hi <= Ratio::ZERO {
            return Err(CoreError::Invalid(format!(
                "[{}, {}] over [{}, {}] has no meaning here: it needs a mass or volume of at least zero over one \
                 that can be positive",
                self.lo, self.hi, divisor.lo, divisor.hi
            )));
        }
        let hi = if divisor.lo > Ratio::ZERO {
            Some(self.hi.checked_div(divisor.lo)?)
        } else {
            None
        };
        Ok(Quotient {
            lo: self.lo.checked_div(divisor.hi)?,
            hi,
        })
    }
}

/// What was placed and what space it took between two surveys: masses in µg, volumes in cm³.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Period {
    pub waste_mass: Span,
    /// Alternative daily cover. It is not waste placed, so the gross and waste-only factors leave it out (INV-AIR-5).
    pub adc_mass: Span,
    pub waste: Span,
    pub cover: Span,
    /// Settlement that made usable room: the sum of [`Zone::credit`].
    pub settled: Span,
    /// The change between the two surveyed surfaces.
    pub surveyed: Span,
}

/// One utilization factor, with what went into it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Auf {
    pub kind: AufKind,
    pub mass: Span,
    pub volume: Span,
    /// µg per cm³.
    pub factor: Quotient,
    /// cm³ per µg.
    pub reciprocal: Quotient,
}

impl AufKind {
    pub const ALL: [AufKind; 3] = [AufKind::Gross, AufKind::NetApparent, AufKind::WasteOnly];

    pub fn name(self) -> &'static str {
        match self {
            AufKind::Gross => "gross",
            AufKind::NetApparent => "net_apparent",
            AufKind::WasteOnly => "waste_only",
        }
    }

    pub fn parse(s: &str) -> Option<AufKind> {
        AufKind::ALL.into_iter().find(|k| k.name() == s)
    }

    /// The one definition the text, the code and the display share (review P05).
    pub fn formula(self) -> &'static str {
        match self {
            AufKind::Gross => "waste mass / (waste volume + cover volume)",
            AufKind::NetApparent => "mass / surveyed change in volume",
            AufKind::WasteOnly => "waste mass / waste volume",
        }
    }

    /// The state its volume is measured in.
    pub fn volume_state(self) -> VolumeState {
        match self {
            AufKind::Gross => VolumeState::InPlace {
                cover: CoverInclusion::Gross,
            },
            AufKind::NetApparent => VolumeState::Permitted,
            AufKind::WasteOnly => VolumeState::InPlace {
                cover: CoverInclusion::WasteOnly,
            },
        }
    }
}

impl Period {
    /// The surveyed change less waste + cover − settlement. A gap stays a signed residual and is never spread over
    /// the inputs (plan §25.2).
    pub fn residual(&self) -> CoreResult<Span> {
        let built = self.waste.plus(self.cover)?.minus(self.settled)?;
        self.surveyed.minus(built)
    }

    pub fn auf(&self, kind: AufKind) -> CoreResult<Auf> {
        let (mass, volume) = match kind {
            AufKind::Gross => (self.waste_mass, self.waste.plus(self.cover)?),
            AufKind::WasteOnly => (self.waste_mass, self.waste),
            // The plan excludes alternative cover from the other two only, so this range holds both readings.
            AufKind::NetApparent => {
                let all = self.waste_mass.plus(self.adc_mass)?;
                (Span::new(self.waste_mass.lo, all.hi)?, self.surveyed)
            }
        };
        Ok(Auf {
            kind,
            mass,
            volume,
            factor: mass.per(volume)?,
            reciprocal: Span::new(volume.lo.max(Ratio::ZERO), volume.hi)?.per(mass)?,
        })
    }
}

impl Auf {
    /// The mass in µg that `room` cm³ of surveyed airspace takes. Only the net apparent factor answers: it already
    /// holds past cover and settlement. The other two need the cover and settlement still to come (FWASTE-REF-112).
    pub fn holds(&self, room: Span) -> CoreResult<Option<Quotient>> {
        if self.kind != AufKind::NetApparent {
            return Ok(None);
        }
        let room = Span::new(room.lo.max(Ratio::ZERO), room.hi.max(Ratio::ZERO))?;
        Ok(Some(Quotient {
            lo: self.factor.lo.checked_mul(room.lo)?,
            hi: match self.factor.hi {
                Some(hi) => Some(hi.checked_mul(room.hi)?),
                None if room.hi.is_zero() => Some(Ratio::ZERO),
                None => None,
            },
        }))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Construction {
    Unbuilt,
    Built,
    Accepted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Placement {
    Accepting,
    Idle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cover {
    None,
    Daily,
    Interim,
    Final,
}

/// One zone of the permit envelope, on independent axes (review P06).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zone {
    pub id: String,
    pub authorized: bool,
    pub construction: Construction,
    pub placement: Placement,
    pub cover: Cover,
    /// Room left under the permitted surface, cm³.
    pub remaining: Span,
    /// How far the waste settled between the surveys, cm³.
    pub settled: Span,
    /// Whether the operator counts that settlement as usable room.
    pub credited: bool,
    /// Whether filling was authorized again after final cover.
    pub refill: bool,
}

impl Zone {
    fn closed(&self) -> bool {
        self.cover == Cover::Final && !self.refill
    }

    /// Every fact that keeps waste out of this zone, or nothing. An idle zone is open; nobody is filling it today.
    pub fn stopped_by(&self) -> Vec<&'static str> {
        let facts = [
            (!self.authorized, "not_authorized"),
            (self.construction != Construction::Accepted, "not_accepted"),
            (self.closed(), "under_final_cover"),
            (self.remaining.hi <= Ratio::ZERO, "no_room_left"),
        ];
        facts
            .iter()
            .filter(|(stops, _)| *stops)
            .map(|(_, why)| *why)
            .collect()
    }

    /// The settlement that made usable room here (INV-AIR-3).
    pub fn credit(&self) -> CoreResult<Span> {
        if !self.credited {
            return Ok(Span::ZERO);
        }
        if self.closed() {
            return Err(Refusal::new(
                RefCode::Ref165,
                format!(
                    "zone {} is under final cover with no authorized refill, so its settlement is physical only",
                    self.id
                ),
            )
            .into());
        }
        if !self.authorized || self.construction != Construction::Accepted {
            return Err(Refusal::new(
                RefCode::Ref115,
                format!(
                    "zone {} is not open to waste, so its settlement makes no usable room",
                    self.id
                ),
            )
            .into());
        }
        Ok(self.settled)
    }
}
