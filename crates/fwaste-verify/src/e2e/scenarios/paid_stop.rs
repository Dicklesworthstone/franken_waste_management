//! Replay BD-239's fixed, synthetic day before signing. Check all alternatives,
//! including the first impossible leg. Only complete routes enter the custody
//! census. Its source digest covers the six original responses, in order.

use fwaste_core::ratio::{Ratio, Rounding};
use fwaste_core::units::UG_PER_ST;
use fwaste_wire::canonical::to_canonical_bytes;
use fwaste_wire::envelope::{Determinism, Envelope, World};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

pub(super) const CASES: [&str; 6] = ["fit", "detour", "volume", "transfer", "early", "heavy"];
const UG: i128 = UG_PER_ST / 1_000;
const GATE: &str = "gate-1";
const ORDERS: [&[&str]; 5] = [
    &["mandatory", GATE, "yard"],
    &["mandatory", "lift", GATE, "yard"],
    &["mandatory", GATE, "lift", GATE, "yard"],
    &["lift", "mandatory", GATE, "yard"],
    &["lift", GATE, "mandatory", GATE, "yard"],
];

type Check<T> = Result<T, &'static str>;

#[derive(Default)]
pub(in crate::e2e) struct PaidStop {
    source: Sha256,
    count: usize,
    routes: Vec<Value>,
}

impl PaidStop {
    pub(in crate::e2e) fn report(&mut self, name: &str, bytes: &[u8], env: Envelope) -> Check<()> {
        if CASES.get(self.count) != Some(&name) {
            return Err("wrong paid-stop comparison or order");
        }
        if env.world != World::Sim
            || env.determinism != Determinism::Bitwise
            || env.as_of != "2026-12-01T08:00:00Z"
            || env.principal.is_some()
            || env.mandate.is_some()
            || env.plan_digest.is_some()
            || !env.receipts.is_empty()
        {
            return Err("expected a read-only synthetic paid-stop comparison at the declared cut");
        }
        if env.refusals.iter().any(|r| {
            r.cause != "unload finishes after closing"
                || !r.evidence.is_empty()
                || r.retry != "after_input_change"
        }) {
            return Err("wrong paid-stop refusal cause or recovery");
        }
        let report = env.result.ok_or("missing paid-stop alternatives")?;
        Day::for_case(name).check(report, &mut self.routes)?;
        self.source.update(bytes);
        self.count += 1;
        Ok(())
    }

    pub(in crate::e2e) fn custody(&self, bytes: &[u8]) -> Check<()> {
        let source = format!("sha256:{:x}", self.source.clone().finalize());
        let expected = json!({"source": source, "routes": self.routes});
        if self.count != CASES.len()
            || !to_canonical_bytes(&expected).is_ok_and(|body| body == bytes)
        {
            return Err("paid-stop journal census differs from the original routes or source");
        }
        Ok(())
    }
}

// All arithmetic below uses bounded constants from §57.65, never numbers
// supplied by a captured result. Loads are in thousandths of a short ton.
struct Day<'a> {
    name: &'a str,
    mandatory: i128,
    body: i128,
    detour: i128,
    closes: i128,
    transfer: i128,
}

fn ratio(n: i128, d: i128) -> Check<Ratio> {
    Ratio::new(n, d).map_err(|_| "invalid paid-stop fraction")
}

/// Incremental external dollars. Transfer charges cancel inside the company.
fn contribution(fee: i128, mass: i128, minutes: i128) -> Check<Ratio> {
    ratio(
        (fee * 1_000 - mass * 60) * 60 - minutes * 110 * 1_000,
        60_000,
    )
}

impl<'a> Day<'a> {
    fn for_case(name: &'a str) -> Self {
        Self {
            name,
            mandatory: if matches!(name, "heavy" | "early") {
                8_851
            } else {
                8_850
            },
            body: if name == "volume" { 29_999 } else { 32_000 },
            detour: if name == "detour" { 15 } else { 0 },
            closes: if name == "early" { 579 } else { 580 },
            transfer: if name == "transfer" { 99 } else { 0 },
        }
    }

    fn check(&self, mut report: Value, census: &mut Vec<Value>) -> Check<()> {
        let routes = report
            .as_object_mut()
            .and_then(|o| o.remove("routes"))
            .ok_or("missing paid-stop routes")?;
        let routes = routes
            .as_array()
            .filter(|r| r.len() == ORDERS.len())
            .ok_or("expected mandatory service and four paid-stop alternatives")?;
        let mut times = Vec::new();
        for (index, route) in routes.iter().enumerate() {
            times.push(self.route(index, route, census)?);
        }
        let original = times[0].ok_or("mandatory service must be feasible")?;
        let volume = self.body * 300 < 9_000 * 1_000;
        let payload = if volume {
            json!(ratio(self.body * 300, 1_000)?.to_string())
        } else {
            json!(9000)
        };
        let mut expected = json!({
            "kind":"report", "synthetic":true, "truck":"commercial-FEL-1",
            "ug_per_count":UG, "in_truck_counts_cy":300, "placed_counts_cy":500,
            "binding":if volume {"body"} else {"legal"}, "payload_counts":payload,
            "day":{"mandatory":self.mandatory, "lift":150, "legal":9000, "body_milli_cy":self.body,
                   "detour":self.detour, "gate_opens":480, "gate_closes":self.closes, "crew_back":600,
                   "fee_usd":38, "crew_usd_hour":110, "disposal_usd_st":60, "transfer_usd_st":self.transfer},
            "selected":0, "decision":"decline",
        });
        // Every completed insertion serves the same load for the same fee.
        // The earliest return maximizes net dollars. Keep the first order on ties.
        if let Some((minutes, index)) = times
            .into_iter()
            .enumerate()
            .skip(1)
            .filter_map(|(i, t)| t.map(|t| (t, i)))
            .min()
        {
            let extra = minutes - original;
            let delta = contribution(38, 150, extra)?;
            expected["best_insertion"] = json!(index);
            expected["delta_minutes"] = json!(extra);
            expected["delta_usd"] = json!(delta.to_string());
            let shown = delta
                .to_decimal(4, Rounding::HalfEven)
                .map_err(|_| "invalid paid-stop display")?;
            expected["display_usd"] = json!(shown.to_string());
            if delta > Ratio::ZERO {
                expected["decision"] = json!("accept");
                expected["selected"] = json!(index);
            }
        }
        if report != expected {
            return Err("paid-stop inputs, selection or incremental contribution differ");
        }
        Ok(())
    }

    fn route(&self, index: usize, route: &Value, census: &mut Vec<Value>) -> Check<Option<i128>> {
        let order = ORDERS[index];
        let mut now = 480;
        let mut load = 0;
        let mut loads = Vec::new();
        let mut legs = Vec::new();
        for &stop in order {
            // The two accounts share an address. After either pickup the
            // other is zero minutes away unless the truck first visits the gate.
            let drive = if legs.is_empty() {
                10
            } else if stop == GATE || load == 0 {
                20
            } else {
                0
            } + if stop == "lift" { self.detour } else { 0 };
            let service = match stop {
                "mandatory" => 15,
                "yard" => 0,
                _ => 5,
            };
            let arrival = now + drive;
            now = arrival + service;
            let mut leg = json!({"stop":stop,"drive":drive,"arrival":arrival,"service":service,
                                 "wait":0,"finish":now,"before":load});
            let failure = match stop {
                GATE if now > self.closes => Some((
                    815,
                    "unload finishes after closing",
                    "Keep mandatory service and reschedule the lift.",
                )),
                GATE => {
                    leg["ticket"] = json!({"cell":"cell-1", "gross":16_500+load,"tare":16_500,
                                           "net_ug":load*UG, "debit_cy":ratio(load, 500)?.to_string()});
                    loads.push(load * UG);
                    load = 0;
                    None
                }
                "yard" => {
                    if load != 0 || now > 600 {
                        return Err("paid-stop route returns loaded or after 10:00");
                    }
                    None
                }
                _ => {
                    let pickup = if stop == "lift" { 150 } else { self.mandatory };
                    leg["pickup"] = json!(pickup);
                    load += pickup;
                    if load > 9_000 {
                        Some((
                            841,
                            "legal payload exceeded",
                            "Unload first or split the day.",
                        ))
                    } else if load * 1_000 > self.body * 300 {
                        Some((840, "truck body full", "Unload first or use a larger body."))
                    } else {
                        None
                    }
                }
            };
            if let Some((code, why, remedy)) = failure {
                legs.push(leg);
                let prefix = json!({"order":order,"legs":legs,"failed_leg":legs.len(),"code":code,
                                    "why":why,"next_step":remedy});
                if *route != prefix {
                    return Err("paid-stop blocked leg or unearned service differs");
                }
                return Ok(None);
            }
            leg["after"] = json!(load);
            legs.push(leg);
        }
        let services = i128::from(index != 0);
        let mass = self.mandatory + services * 150;
        let fee = services * 38;
        let minutes = now - 480;
        let transfer = ratio(mass * self.transfer, 1_000)?;
        let complete = json!({
            "order":order, "legs":legs, "minutes":minutes, "disposed_ug":mass*UG, "residual_ug":0,
            "crew_usd":ratio(minutes*110,60)?.to_string(), "disposal_usd":ratio(mass*60,1_000)?.to_string(),
            "transfer_usd":[transfer.negated().to_string(),transfer.to_string()], "lift_fee_usd":fee,
            "external_usd":contribution(fee,mass,minutes)?.to_string(),
        });
        if *route != complete {
            return Err(
                "paid-stop order, timing, measured ticket, cell debit or route value differs",
            );
        }
        census.push(json!({
            "case":self.name, "route":index, "loads_ug":loads, "placed_ug":mass*UG,
            "debits":loads.len(), "services":services, "entries":1 + 2*(services + loads.len() as i128),
        }));
        Ok(Some(minutes))
    }
}
