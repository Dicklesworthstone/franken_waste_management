//! A synthetic, read-only two-account day (§57.65). Keep the same integer
//! input units and exact fractions as the independent BD-239 oracle so the
//! entire response can be compared before replaying any movement.
use fwaste_core::route::{Binding, CommercialDay, Leg, Route, Stop, Truck};
use fwaste_core::units::{CustodyMass, UG_PER_ST};
use fwaste_core::{CoreError, CoreResult, Ratio, RefCode, Refusal, Rounding};
use fwaste_wire::canonical::from_strict_json;
use fwaste_wire::envelope::{NextAction, WireRefusal};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const COUNT: i128 = UG_PER_ST / 1000;
const GATE: &str = "gate-1";

fn read(fields: &mut BTreeMap<String, u32>) -> CoreResult<CommercialDay> {
    let mut get = |key: &str| -> CoreResult<u16> {
        fields
            .remove(key)
            .and_then(|v| v.try_into().ok())
            .ok_or_else(|| {
                CoreError::Invalid(format!("supply {key} as a whole number in 0..=65535"))
            })
    };
    let mass = |n: u16| CustodyMass::from_ug(i128::from(n) * COUNT);
    let day = CommercialDay {
        truck: Truck {
            legal: mass(get("legal")?),
            body_cy: Ratio::new(get("body_milli_cy")?.into(), 1000)?,
            in_truck_st_cy: Ratio::new(3, 10)?,
        },
        tare: mass(16_500),
        mandatory: mass(get("mandatory")?),
        lift: mass(get("lift")?),
        placed_st_cy: Ratio::new(1, 2)?,
        detour: get("detour")?,
        gate_opens: get("gate_opens")?,
        gate_closes: get("gate_closes")?,
        crew_back: get("crew_back")?,
        fee_usd: Ratio::int(get("fee_usd")?.into())?,
        crew_usd_hour: Ratio::int(get("crew_usd_hour")?.into())?,
        disposal_usd_st: Ratio::int(get("disposal_usd_st")?.into())?,
        transfer_usd_st: Ratio::int(get("transfer_usd_st")?.into())?,
    };
    if !fields.is_empty() {
        return Err(CoreError::Invalid("unexpected paid-stop input".into()));
    }
    Ok(day)
}

fn name(stop: Stop) -> &'static str {
    match stop {
        Stop::Mandatory => "mandatory",
        Stop::Lift => "lift",
        Stop::Gate => GATE,
        Stop::Yard => "yard",
    }
}

fn leg(l: &Leg) -> Value {
    let mut result = json!({
        "stop": name(l.stop), "arrival": l.arrival, "wait": l.wait, "drive": l.drive,
        "service": l.service, "finish": l.finish, "before": l.before.ug() / COUNT,
    });
    if let Some(load) = l.after {
        result["after"] = json!(load.ug() / COUNT);
    }
    if let Some(pickup) = l.pickup {
        result["pickup"] = json!(pickup.ug() / COUNT);
    }
    if let Some(ticket) = &l.ticket {
        result["ticket"] = json!({
            "cell":"cell-1", "gross":ticket.gross.ug() / COUNT, "tare":ticket.tare.ug() / COUNT,
            "net_ug":ticket.net.ug(), "debit_cy":ticket.debit_cy.to_string(),
        });
    }
    result
}

fn recovery(reason: &Refusal, attempt: &Route) -> &'static str {
    match reason.code {
        RefCode::Ref815 => "Keep mandatory service and reschedule the lift.",
        RefCode::Ref841 => "Unload first or split the day.",
        _ if attempt.legs.last().is_some_and(|l| l.stop == Stop::Yard) => {
            "Split the day or add a truck-day."
        }
        _ => "Unload first or use a larger body.",
    }
}

fn route(r: &Route) -> Value {
    let mut v = match &r.outcome {
        Err(reason) => json!({
            "failed_leg": r.legs.len(), "code":reason.code.number(),
            "why":reason.cause, "next_step": recovery(reason, r),
        }),
        Ok(t) => json!({
            "minutes":t.minutes, "disposed_ug":t.disposed.ug(), "residual_ug":t.residual.ug(),
            "lift_fee_usd": t.fee_usd.num(), "crew_usd": t.crew_usd.to_string(),
            "disposal_usd": t.disposal_usd.to_string(), "external_usd": t.external_usd.to_string(),
            "transfer_usd": t.transfer_usd.map(|amount| amount.to_string()),
        }),
    };
    v["order"] = r.order.iter().map(|s| json!(name(*s))).collect();
    v["legs"] = r.legs.iter().map(leg).collect();
    v
}

pub fn compare(raw: &[u8], require_lift: bool) -> CoreResult<(Value, Option<WireRefusal>)> {
    let fields: BTreeMap<String, u32> = from_strict_json(raw)?;
    let day = read(&mut fields.clone())?;
    let result = day.compare()?;
    let body = result.payload.body_st.checked_mul(Ratio::int(1000)?)?;
    let (binding, payload) = match result.payload.binding() {
        Binding::Legal => ("legal", json!(fields["legal"])),
        Binding::Both => ("both", json!(fields["legal"])),
        Binding::Body => ("body", json!(body.to_string())),
    };
    let mut report = json!({
        "kind":"report", "synthetic":true, "truck":"commercial-FEL-1",
        "ug_per_count":COUNT, "in_truck_counts_cy":300, "placed_counts_cy":500,
        "day":fields, "binding":binding, "payload_counts":payload,
        "routes": result.routes.iter().map(route).collect::<Vec<_>>(),
    });
    if let Err(reason) = &result.routes[0].outcome {
        let mut failure = reason.to_wire();
        failure.next = NextAction::human(if reason.code == RefCode::Ref815 {
            "Reschedule the mandatory stop to use an open gate."
        } else {
            recovery(reason, &result.routes[0])
        });
        report["decision"] = json!("reschedule mandatory");
        return Ok((report, Some(failure)));
    }
    let selected = result
        .selected()
        .ok_or_else(|| CoreError::Invalid("missing original route".into()))?;
    report["selected"] = json!(selected);
    report["decision"] = json!(if selected == 0 { "decline" } else { "accept" });
    if let Some(best) = result.best {
        report["best_insertion"] = json!(best.route);
        report["delta_minutes"] = json!(best.delta_minutes);
        report["delta_usd"] = json!(best.delta_usd.to_string());
        report["display_usd"] = json!(
            best.delta_usd
                .to_decimal(4, Rounding::HalfEven)?
                .to_string()
        );
    } else if require_lift {
        // First attempt with the longest successful prefix.
        let (blocked, reason) = result.routes[1..]
            .iter()
            .rev()
            .filter_map(|r| r.outcome.as_ref().err().map(|reason| (r, reason)))
            .max_by_key(|(r, _)| r.legs.len())
            .ok_or_else(|| CoreError::Invalid("missing insertion alternatives".into()))?;
        let mut failure = reason.to_wire();
        failure.next = NextAction::human(recovery(reason, blocked));
        return Ok((report, Some(failure)));
    }
    Ok((report, None))
}
