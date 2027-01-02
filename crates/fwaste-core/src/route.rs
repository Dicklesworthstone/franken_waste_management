//! The commercial insertion in §57.65 (BD-239). One truck leaves empty at
//! 08:00 for two accounts at one address. There is one gate and one cell.
//! No queue, overtime, resource release, or collection of a receivable.
//! The declared payload is an input to this Sim day, never a legal determination.
//!
//! Times are minutes after midnight. Keep USD rational through the comparison:
//! even one minute of variable pay can cost a fraction of a microdollar.

use crate::units::{CustodyMass, MassUnit};
use crate::{CoreError, CoreResult, Ratio, RefCode, Refusal, Rounding};

#[derive(Debug, Clone, Copy)]
pub struct Truck {
    pub legal: CustodyMass,
    pub body_cy: Ratio,
    pub in_truck_st_cy: Ratio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Binding {
    Legal,
    Body,
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Payload {
    pub legal_st: Ratio,
    pub body_st: Ratio,
}

impl Truck {
    pub fn payload(self) -> CoreResult<Payload> {
        if self.legal <= CustodyMass::ZERO
            || self.body_cy <= Ratio::ZERO
            || self.in_truck_st_cy <= Ratio::ZERO
        {
            return Err(CoreError::Invalid(
                "supply positive legal payload, body volume and in-truck density".into(),
            ));
        }
        Ok(Payload {
            legal_st: self.legal.in_unit(MassUnit::St)?,
            body_st: self.body_cy.checked_mul(self.in_truck_st_cy)?,
        })
    }
}

impl Payload {
    pub fn limit_st(self) -> Ratio {
        self.legal_st.min(self.body_st)
    }

    pub fn binding(self) -> Binding {
        use std::cmp::Ordering;
        match self.legal_st.cmp(&self.body_st) {
            Ordering::Less => Binding::Legal,
            Ordering::Equal => Binding::Both,
            Ordering::Greater => Binding::Body,
        }
    }

    /// Lower bound for a divisible stream (KA-WST-23). An indivisible pickup
    /// needs a schedule, even if the total fits in this many trips.
    pub fn minimum_dumps(self, total: CustodyMass) -> CoreResult<i128> {
        if total < CustodyMass::ZERO || self.limit_st() <= Ratio::ZERO {
            return Err(CoreError::Invalid("invalid stream mass or payload".into()));
        }
        Ok(total
            .in_unit(MassUnit::St)?
            .checked_div(self.limit_st())?
            .round(Rounding::Ceiling))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CommercialDay {
    pub truck: Truck,
    pub tare: CustodyMass,
    pub mandatory: CustodyMass,
    pub lift: CustodyMass,
    pub placed_st_cy: Ratio,
    /// Paid approach to the optional lift, exactly once in either order.
    pub detour: u16,
    pub gate_opens: u16,
    pub gate_closes: u16,
    pub crew_back: u16,
    pub fee_usd: Ratio,
    /// Only genuinely incremental pay for elapsed time belongs here.
    pub crew_usd_hour: Ratio,
    pub disposal_usd_st: Ratio,
    pub transfer_usd_st: Ratio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    Mandatory,
    Lift,
    Gate,
    Yard,
}

use Stop::{Gate, Lift, Mandatory, Yard};

// Dump after the last pickup, optionally between indivisible pickups.
// A trip with no pickup is dominated by waiting at the gate.
const ORDERS: [&[Stop]; 5] = [
    &[Mandatory, Gate, Yard],
    &[Mandatory, Lift, Gate, Yard],
    &[Mandatory, Gate, Lift, Gate, Yard],
    &[Lift, Mandatory, Gate, Yard],
    &[Lift, Gate, Mandatory, Gate, Yard],
];
const START: u32 = 8 * 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ticket {
    pub gross: CustodyMass,
    pub tare: CustodyMass,
    pub net: CustodyMass,
    pub debit_cy: Ratio,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leg {
    pub stop: Stop,
    pub drive: u32,
    pub arrival: u32,
    pub wait: u32,
    pub service: u32,
    pub finish: u32,
    pub before: CustodyMass,
    pub pickup: Option<CustodyMass>,
    pub ticket: Option<Ticket>,
    /// Absent on the first failed leg. No subsequent leg is scheduled.
    pub after: Option<CustodyMass>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Totals {
    pub minutes: u32,
    pub disposed: CustodyMass,
    pub residual: CustodyMass,
    pub fee_usd: Ratio,
    pub crew_usd: Ratio,
    pub disposal_usd: Ratio,
    pub transfer_usd: [Ratio; 2],
    pub external_usd: Ratio,
}

#[derive(Debug)]
pub struct Route {
    pub order: &'static [Stop],
    pub legs: Vec<Leg>,
    /// A failed prefix can explain a refusal but contributes no fee or margin.
    pub outcome: Result<Totals, Refusal>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Insertion {
    pub route: usize,
    pub delta_minutes: i64,
    pub delta_usd: Ratio,
}

#[derive(Debug)]
pub struct Comparison {
    pub payload: Payload,
    /// The first route serves only the mandatory account.
    pub routes: [Route; 5],
    /// Present even if serving the lift would lose money. Requires a
    /// feasible original schedule and at least one feasible insertion.
    pub best: Option<Insertion>,
}

impl Comparison {
    /// Preserve the original schedule on a tie. If mandatory service
    /// itself fails, there is no baseline to price against.
    pub fn selected(&self) -> Option<usize> {
        self.routes[0].outcome.as_ref().ok()?;
        Some(
            self.best
                .filter(|x| x.delta_usd > Ratio::ZERO)
                .map_or(0, |x| x.route),
        )
    }
}

impl CommercialDay {
    pub fn compare(&self) -> CoreResult<Comparison> {
        let payload = self.truck.payload()?;
        for amount in [self.mandatory, self.lift, self.tare] {
            if amount <= CustodyMass::ZERO {
                return Err(CoreError::Invalid(
                    "supply positive pickups and tare".into(),
                ));
            }
            amount.to_admitted_literal(MassUnit::St)?;
        }
        if self.placed_st_cy <= Ratio::ZERO
            || [
                self.fee_usd,
                self.crew_usd_hour,
                self.disposal_usd_st,
                self.transfer_usd_st,
            ]
            .iter()
            .any(Ratio::is_negative)
        {
            return Err(CoreError::Invalid(
                "supply a positive placed density and nonnegative prices".into(),
            ));
        }
        if self.gate_opens > self.gate_closes
            || self.gate_closes >= 1440
            || !(START..1440).contains(&u32::from(self.crew_back))
        {
            return Err(CoreError::Invalid(
                "use one day with ordered windows".into(),
            ));
        }

        let [original, together, split, reverse, reverse_split] =
            ORDERS.map(|order| self.schedule(order, payload));
        let routes = [original?, together?, split?, reverse?, reverse_split?];
        let mut best = None;
        if let Ok(before) = &routes[0].outcome {
            for (index, route) in routes.iter().enumerate().skip(1) {
                if let Ok(after) = &route.outcome {
                    let delta_usd = after.external_usd.checked_sub(before.external_usd)?;
                    // Prefer mandatory-first service on equal contributions.
                    if best.is_none_or(|x: Insertion| delta_usd > x.delta_usd) {
                        best = Some(Insertion {
                            route: index,
                            delta_minutes: i64::from(after.minutes) - i64::from(before.minutes),
                            delta_usd,
                        });
                    }
                }
            }
        }
        Ok(Comparison {
            payload,
            routes,
            best,
        })
    }

    fn schedule(&self, order: &'static [Stop], payload: Payload) -> CoreResult<Route> {
        let mut legs = Vec::with_capacity(order.len());
        let mut load = CustodyMass::ZERO;
        let mut disposed = CustodyMass::ZERO;
        let mut now = START;
        let mut previous = Yard;
        for &stop in order {
            // At most five short legs plus one u16 detour. Waiting until
            // opening is paid; an earlier arrival cannot delay a departure.
            let drive = match (previous, stop) {
                (Yard, _) => 10,
                (Gate, _) | (_, Gate) => 20,
                _ => 0,
            } + if stop == Lift {
                u32::from(self.detour)
            } else {
                0
            };
            let arrival = now + drive;
            let wait = if stop == Gate {
                u32::from(self.gate_opens).saturating_sub(arrival)
            } else {
                0
            };
            let (service, pickup) = match stop {
                Mandatory => (15, Some(self.mandatory)),
                Lift => (5, Some(self.lift)),
                Gate => (5, None),
                Yard => (0, None),
            };
            now = arrival + wait + service;
            let mut leg = Leg {
                stop,
                drive,
                arrival,
                wait,
                service,
                finish: now,
                before: load,
                pickup,
                ticket: None,
                after: None,
            };
            let failure = match stop {
                Gate if now > u32::from(self.gate_closes) => Some(Refusal::new(
                    RefCode::Ref815,
                    "unload finishes after closing",
                )),
                Gate => {
                    let gross = self.tare.checked_add(load)?;
                    let net = gross.checked_sub(self.tare)?;
                    let debit_cy = net.in_unit(MassUnit::St)?.checked_div(self.placed_st_cy)?;
                    leg.ticket = Some(Ticket {
                        gross,
                        tare: self.tare,
                        net,
                        debit_cy,
                    });
                    disposed = disposed.checked_add(net)?;
                    load = load.checked_sub(net)?;
                    None
                }
                Yard if now > u32::from(self.crew_back) => {
                    Some(Refusal::new(RefCode::Ref840, "late return"))
                }
                Yard => None,
                Mandatory | Lift => {
                    let next = load.checked_add(pickup.expect("pickup stop"))?;
                    if next > self.truck.legal {
                        Some(Refusal::new(RefCode::Ref841, "legal payload exceeded"))
                    } else if next.in_unit(MassUnit::St)? > payload.body_st {
                        Some(Refusal::new(RefCode::Ref840, "truck body full"))
                    } else {
                        load = next;
                        None
                    }
                }
            };
            if let Some(reason) = failure {
                legs.push(leg);
                return Ok(Route {
                    order,
                    legs,
                    outcome: Err(reason),
                });
            }
            leg.after = Some(load);
            legs.push(leg);
            previous = stop;
        }

        let (expected, fee_usd) = if order.contains(&Lift) {
            (self.mandatory.checked_add(self.lift)?, self.fee_usd)
        } else {
            (self.mandatory, Ratio::ZERO)
        };
        let residual = expected.checked_sub(disposed)?;
        if load != CustodyMass::ZERO || residual != CustodyMass::ZERO {
            return Err(Refusal::new(RefCode::Ref146, "pickups and gate tickets differ").into());
        }
        let minutes = now - START;
        let crew_usd = self
            .crew_usd_hour
            .checked_mul(Ratio::new(minutes.into(), 60)?)?;
        let mass = disposed.in_unit(MassUnit::St)?;
        let disposal_usd = self.disposal_usd_st.checked_mul(mass)?;
        let transfer = self.transfer_usd_st.checked_mul(mass)?;
        let external_usd = fee_usd.checked_sub(disposal_usd)?.checked_sub(crew_usd)?;
        Ok(Route {
            order,
            legs,
            outcome: Ok(Totals {
                minutes,
                disposed,
                residual,
                fee_usd,
                crew_usd,
                disposal_usd,
                transfer_usd: [transfer.negated(), transfer],
                external_usd,
            }),
        })
    }
}
