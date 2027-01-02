//! Contribution, timing, accounting controls and path support (ADR-AIR-08).
//! Each run compares independently calculated values at the published
//! precision. Never change a locked amount to match recomputation.
use super::{Fixture, Refusal, Register, inconsistent, input, measurement, shown};
use fwaste_core::airspace::Span;
use fwaste_core::airspace::paths::Network;
use fwaste_core::airspace::value::{AnnualCurve, Capacity, Demand, Offer, ValuePerCy};
use fwaste_core::ids::RefId;
use fwaste_core::time::Date;
use fwaste_core::units::{MassUnit, SourceQuantity};
use fwaste_core::{CoreError, CoreResult, Ratio, RefCode};
use serde_json::{Value, json};

pub const VALUE_IDS: [&str; 9] = [
    "KA-WST-04",
    "KA-WST-40",
    "KA-WST-41",
    "KA-WST-42",
    "KA-WST-43",
    "KA-WST-44",
    "KA-WST-45",
    "KA-WST-58",
    "KA-WST-86",
];

impl Register {
    fn value_fixture(&self, id: &str, requested: Option<u32>) -> Result<Fixture<'_>, Refusal> {
        let (revision, units, fields) = match id {
            "KA-WST-04" => (3, "st, st/cy, cy, USD/st, USD/cy, USD", 8),
            "KA-WST-40" => (2, "st, st/cy, cy, USD/st, USD/cy, USD", 5),
            "KA-WST-41" | "KA-WST-42" => (2, "cy, cy/yr, USD/yr, USD, yr, percent", 10),
            "KA-WST-43" => (2, "USD/cy, yr, percent", 5),
            "KA-WST-44" => (2, "USD/st, st/cy, USD/cy", 4),
            "KA-WST-45" => (2, "cy, USD/cy, USD", 6),
            "KA-WST-58" => (2, "USD/st, st/cy, USD/cy, USD", 10),
            "KA-WST-86" => (1, "st/yr, cy, USD/cy", 8),
            _ => return Err(inconsistent(format!("{id} is not a value case"))),
        };
        let f = self.fixture(id, requested.unwrap_or(revision))?;
        let row = self.row(id).expect("fixture belongs to a row");
        let module = if id == "KA-WST-04" {
            "fwaste-disposal::{airspace,cell}"
        } else {
            "fwaste-disposal::lambda"
        };
        if f.revision != revision
            || f.inputs.len() != fields
            || row.module.as_deref() != Some(module)
            || row.milestone.as_deref() != Some("M1")
            || row.active().units.as_deref() != Some(units)
        {
            return Err(inconsistent(format!(
                "unsupported revision, assignment, units or inputs for {id}"
            )));
        }
        Ok(f)
    }

    /// Retain the measurements on either side of a numerical disagreement.
    /// A malformed, unlocked or stale case still stops before evaluation.
    pub fn check_value_answers(
        &self,
        requested: Option<(&str, Option<u32>)>,
        mut record: impl FnMut(Value),
    ) -> Result<(), Refusal> {
        let cases = match requested {
            Some((id, rev)) => vec![self.value_fixture(id, rev)?],
            None => VALUE_IDS
                .iter()
                .map(|id| self.value_fixture(id, None))
                .collect::<Result<Vec<_>, _>>()?,
        };
        let mut differences = Vec::new();
        for f in cases {
            let (actual, exact) = evaluate(f).map_err(|error| match error {
                CoreError::Refused(r) => r,
                other => inconsistent(format!("invalid {} fixture: {other}", f.id)),
            })?;
            let check = f.check_values("answer", f.expected, &actual);
            let mut row = measurement(f, actual, exact);
            row["matches"] = json!(check.is_ok());
            row["expected"] = json!(f.expected);
            record(row);
            if let Err(why) = check {
                differences.push(why.cause);
            }
        }
        if differences.is_empty() {
            Ok(())
        } else {
            Err(Refusal::new(RefCode::Ref531, differences.join(", "))
                .with_evidence("Compare the published figures with the full-precision calculation. Rounding individual amounts before subtraction can change the displayed net."))
        }
    }
}

fn evaluate(f: Fixture<'_>) -> CoreResult<(Value, Value)> {
    match f.id {
        "KA-WST-04" | "KA-WST-40" => undiscounted(f),
        "KA-WST-41" | "KA-WST-42" => timing(f),
        "KA-WST-43" => average(f),
        "KA-WST-44" => density(f),
        "KA-WST-45" => accounting(f),
        "KA-WST-58" => long_haul(f),
        "KA-WST-86" => path_limit(f),
        _ => Err(inconsistent("unrecognized value case").into()),
    }
}

fn invalid(why: &str) -> CoreError {
    CoreError::Invalid(why.into())
}

fn refused<T>(result: CoreResult<T>) -> CoreResult<&'static str> {
    match result {
        Err(CoreError::Refused(r)) => Ok(r.code.code()),
        Err(other) => Err(other),
        Ok(_) => Err(invalid("a negative control succeeded")),
    }
}

fn offer(f: Fixture<'_>) -> CoreResult<Offer> {
    Ok(Offer {
        price_per_st: input(f, "price_per_st")?,
        variable_per_st: input(f, "variable_cost_per_st")?,
        accrual_per_cy: Ratio::ZERO,
        st_per_cy: input(f, "auf_st_per_cy")?,
    })
}

fn st(f: Fixture<'_>, field: &str, unit: &str) -> CoreResult<Ratio> {
    let tons = SourceQuantity::parse(f.try_input(field)?, unit)?
        .custody()?
        .in_unit(MassUnit::St)?;
    if tons <= Ratio::ZERO {
        return Err(invalid("expected positive mass"));
    }
    Ok(tons)
}

fn undiscounted(f: Fixture<'_>) -> CoreResult<(Value, Value)> {
    let terms = offer(f)?;
    let displaced = input(f, "displaced_per_cy")?;
    let tons = if f.id == "KA-WST-04" {
        if MassUnit::parse(f.try_input("unit")?)? != MassUnit::St {
            return Err(invalid("the approved E124 basis is st"));
        }
        st(f, "amount", "st")?
    } else {
        st(f, "amount_st", "st")?
    };
    let cy = tons.checked_div(terms.st_per_cy)?;
    let contribution = cy.checked_mul(terms.contribution_per_cy()?)?;
    let opportunity = cy.checked_mul(ValuePerCy::Contribution(displaced).decision_input()?)?;
    let net = contribution.checked_sub(opportunity)?;
    let mut actual = json!({
        "offer_cy":shown(cy,0)?, "contribution_usd":shown(contribution,0)?,
        "displaced_usd":shown(opportunity,0)?, "net_usd":shown(net,0)?
    });
    let mut exact = json!({"offer_cy":cy,"contribution_usd":contribution,"displaced_usd":opportunity,"net_usd":net});
    if f.id == "KA-WST-04" {
        let higher = input(f, "higher_auf")?;
        let margin = terms.price_per_st.checked_sub(terms.variable_per_st)?;
        let higher_net =
            contribution.checked_sub(tons.checked_div(higher)?.checked_mul(displaced)?)?;
        let metric_st = st(f, "amount", "t")?;
        let metric_cy = metric_st.checked_div(terms.st_per_cy)?;
        // The negative fixture quotes gross USD per metric tonne. The
        // measured volume still uses short tons per cubic yard.
        let gross = input(f, "amount")?.checked_mul(input(f, "metric_price_per_t")?)?;
        let metric_net = gross.checked_sub(metric_cy.checked_mul(displaced)?)?;
        let metric_cross = displaced.checked_mul(metric_st)?.checked_div(gross)?;
        actual["break_even_st_per_cy"] = json!(shown(displaced.checked_div(margin)?, 2)?);
        actual["higher_net_million_usd"] =
            json!(shown(higher_net.checked_div(Ratio::int(1_000_000)?)?, 2)?);
        actual["metric_st"] = json!(shown(metric_st, 2)?);
        actual["metric_cy"] = json!(shown(metric_cy, 2)?);
        actual["metric_gross_net_usd"] = json!(shown(metric_net, 0)?);
        actual["metric_break_even_st_per_cy"] = json!(shown(metric_cross, 7)?);
        actual["bare_kt"] = json!(refused(MassUnit::parse("kt"))?);
        exact["negative_metric_control"] = json!({"st":metric_st,"cy":metric_cy,"gross_net_usd":metric_net,"break_even_st_per_cy":metric_cross});
        exact["higher_net_usd"] = json!(higher_net);
    } else {
        let gross = tons.checked_mul(terms.price_per_st)?;
        let mixed = ValuePerCy::GrossGate(gross.checked_div(cy)?);
        actual["gross_control_usd"] = json!(shown(gross.checked_sub(opportunity)?, 0)?);
        actual["gross_basis"] = json!(refused(mixed.decision_input())?);
    }
    Ok((actual, exact))
}

fn whole_years(value: Ratio) -> CoreResult<usize> {
    match value.num() {
        n @ 1..=200 if value.is_integer() => Ok(n as usize),
        _ => Err(invalid("expected 1 to 200 whole reporting years")),
    }
}

fn strict_display(span: Span, scale: u8) -> CoreResult<String> {
    let lo = shown(span.lo(), scale)?;
    if lo != shown(span.hi(), scale)? {
        return Err(invalid("bounds do not establish the displayed precision"));
    }
    Ok(lo)
}

fn bounds(span: Span) -> Value {
    json!({"lo":span.lo(),"hi":span.hi()})
}

/// Payments precede all losses in these two cases. Factoring out the
/// discount at the last payment makes the residual strictly increasing.
/// Search the *half*-unit boundaries of the displayed percent. Never
/// equate the rounded rate with an exact root.
fn crossing(date: Date, flows: &[Ratio], places: u8) -> CoreResult<(String, Value)> {
    let first_loss = flows
        .iter()
        .position(|x| x.is_negative())
        .ok_or_else(|| invalid("no displaced contribution"))?;
    if first_loss == 0 || flows[first_loss..].iter().any(|&x| x > Ratio::ZERO) {
        return Err(invalid("losses must follow the positive receipts"));
    }
    let ticks = 100 * fwaste_core::ratio::pow10(places);
    let net = |r| AnnualCurve::real_usd(date, r)?.present(flows)?.usd();
    if net(Ratio::ZERO)?.hi() >= Ratio::ZERO || net(Ratio::ONE)?.lo() <= Ratio::ZERO {
        return Err(invalid("no strict rate crossover in (0,1)"));
    }
    let edge = |i| Ratio::new(2 * i + 1, 2 * ticks);
    let (mut low, mut high) = (0, ticks);
    while low < high {
        let mid = low + (high - low) / 2;
        let value = net(edge(mid)?)?;
        if value.lo() > Ratio::ZERO {
            high = mid;
        } else if value.hi() <= Ratio::ZERO {
            low = mid + 1;
        } else {
            return Err(invalid("rate crossing unresolved at a rounding boundary"));
        }
    }
    let root_display = Ratio::new(low, ticks)?;
    let left = edge(low - 1)?.max(Ratio::ZERO);
    let right = edge(low)?.min(Ratio::ONE);
    let l = net(left)?;
    let h = net(right)?;
    if l.hi() > Ratio::ZERO || h.lo() <= Ratio::ZERO {
        return Err(invalid("unverified rate bracket"));
    }
    Ok((
        shown(root_display.checked_mul(Ratio::int(100)?)?, places)?,
        json!({
            "lower_rate":left,"upper_rate":right,"lower_net_usd":bounds(l),
            "upper_net_usd":bounds(h),"net_at_displayed_rate_usd":bounds(net(root_display)?)
        }),
    ))
}

fn timing(f: Fixture<'_>) -> CoreResult<(Value, Value)> {
    let stock = input(f, "stock_cy")?;
    let incumbent_cy = input(f, "incumbent_cy_per_year")?;
    let life = whole_years(stock.checked_div(incumbent_cy)?)?;
    let term = whole_years(input(f, "years")?)?;
    let annual = st(f, "offer_st_per_year", "st")?;
    let terms = offer(f)?;
    let orders: Vec<_> = (0..life.max(term))
        .map(|i| Demand {
            incumbent_cy,
            offer_st: if i < term { annual } else { Ratio::ZERO },
        })
        .collect();
    let displaced = ValuePerCy::Contribution(input(f, "displaced_per_cy")?);
    let request = RefId::new(&f.id.to_ascii_lowercase())?;
    let years = Capacity::Lifetime {
        remaining_cy: stock,
    }
    .compare(&request, terms, displaced, &orders)?;
    let date = Date::parse(f.try_input("valued_at")?)?;
    let curve = AnnualCurve::real_usd(date, input(f, "rate")?)?;
    let pv = curve.value(&years)?;
    let mut net = Vec::new();
    let mut gross = Vec::new();
    let mut ledger = Vec::new();
    for (i, (year, order)) in years.iter().zip(&orders).enumerate() {
        net.push(year.offer_usd.checked_sub(year.displaced_usd)?);
        gross.push(
            order
                .offer_st
                .checked_mul(terms.price_per_st)?
                .checked_sub(year.displaced_usd)?,
        );
        ledger.push(json!({
            "year":i+1,"baseline_cy":year.baseline_cy,"retained_cy":year.retained_cy,
            "offer_cy":year.offer_cy,"displaced_cy":year.displaced_cy,"remaining_cy":year.remaining_cy,
            "offer_usd":year.offer_usd,"displaced_usd":year.displaced_usd
        }));
    }
    let mut actual = json!({
        "net_usd":strict_display(pv.net.usd()?,0)?,
        "gross_control_usd":strict_display(curve.present(&gross)?.usd()?,0)?
    });
    let mut exact = json!({
        "years":ledger,"curve":pv.net.lower.curve,"valued_at":date,
        "offer_pv_usd":bounds(pv.offer.usd()?),"displaced_pv_usd":bounds(pv.displaced.usd()?),
        "net_usd":bounds(pv.net.usd()?)
    });
    if f.id == "KA-WST-41" {
        let lost: Vec<_> = years
            .iter()
            .enumerate()
            .filter(|(_, y)| !y.displaced_cy.is_zero())
            .collect();
        let [(first, a), (last, b)] = lost.as_slice() else {
            return Err(invalid("expected two displacement years"));
        };
        actual["first_lost_year"] = json!((first + 1).to_string());
        actual["first_lost_usd"] = json!(shown(a.displaced_usd, 0)?);
        actual["last_lost_year"] = json!((last + 1).to_string());
        actual["last_lost_usd"] = json!(shown(b.displaced_usd, 0)?);
        let incoming = strict_display(pv.offer.usd()?, 0)?;
        let outgoing = strict_display(pv.displaced.usd()?, 0)?;
        let printed = |s: &str| {
            Ratio::from_decimal(fwaste_wire::exact::Decimal::parse(s)?).map_err(CoreError::from)
        };
        exact["difference_of_displayed_usd"] = json!(shown(
            printed(&incoming)?.checked_sub(printed(&outgoing)?)?,
            0
        )?);
        actual["offer_pv_usd"] = json!(incoming);
        actual["displaced_pv_usd"] = json!(outgoing);
    } else {
        let (percent, bracket) = crossing(date, &net, 2)?;
        let (prior, control) = crossing(date, &gross, 3)?;
        actual["break_even_percent"] = json!(percent);
        actual["gross_break_even_percent"] = json!(prior);
        exact["crossing"] = bracket;
        exact["gross_control_crossing"] = control;
    }
    Ok((actual, exact))
}

fn average(f: Fixture<'_>) -> CoreResult<(Value, Value)> {
    let curve = AnnualCurve::real_usd(Date::parse(f.try_input("valued_at")?)?, input(f, "rate")?)?;
    let contribution = input(f, "contribution_per_cy")?;
    let mut actual = json!({});
    let mut exact = json!({});
    for name in ["short", "long"] {
        let count = input(f, &format!("{name}_years"))?;
        let n = whole_years(count)?;
        let mut payments = vec![contribution; n];
        let total = curve.present(&payments)?.usd()?;
        let average = Span::new(
            total.lo().checked_div(count)?,
            total.hi().checked_div(count)?,
        )?;
        payments[..n - 1].fill(Ratio::ZERO);
        let marginal = curve.present(&payments)?.usd()?;
        for (key, span) in [("average", average), ("marginal", marginal)] {
            let id = format!("{name}_{key}");
            actual[&id] = json!(strict_display(span, 2)?);
            exact[id] = bounds(span);
        }
    }
    Ok((actual, exact))
}

fn density(f: Fixture<'_>) -> CoreResult<(Value, Value)> {
    let contribution = |name: &str| {
        Offer {
            price_per_st: input(f, &format!("{name}_per_st"))?,
            st_per_cy: input(f, &format!("{name}_st_per_cy"))?,
            variable_per_st: Ratio::ZERO,
            accrual_per_cy: Ratio::ZERO,
        }
        .contribution_per_cy()
    };
    let first = contribution("first")?;
    let second = contribution("second")?;
    Ok((
        json!({"first_per_cy":shown(first,2)?,"second_per_cy":shown(second,2)?}),
        json!({"first_per_cy":first,"second_per_cy":second}),
    ))
}

fn accounting(f: Fixture<'_>) -> CoreResult<(Value, Value)> {
    let book = input(f, "book_usd")?.checked_div(input(f, "book_cy")?)?;
    let depletion = input(f, "depletion_usd")?.checked_div(input(f, "depleted_cy")?)?;
    let gross = input(f, "gross_usd")?;
    let offer_cy = input(f, "offer_cy")?;
    // Evaluate the historical sign error for display only. Neither
    // benchmark enters an allocation or acceptance calculation.
    let a = gross.checked_sub(offer_cy.checked_mul(book)?)?;
    let b = gross.checked_sub(offer_cy.checked_mul(depletion)?)?;
    Ok((
        json!({
            "book_per_cy":shown(book,4)?,"depletion_per_cy":shown(depletion,4)?,
            "book_control_usd":shown(a,0)?,"depletion_control_usd":shown(b,0)?,
            "book_as_price":refused(ValuePerCy::Book(book).decision_input())?,
            "depletion_as_price":refused(ValuePerCy::Depletion(depletion).decision_input())?
        }),
        json!({"book_per_cy":book,"depletion_per_cy":depletion,"book_control_usd":a,"depletion_control_usd":b}),
    ))
}

fn transfer(f: Fixture<'_>) -> CoreResult<Ratio> {
    Ok(input(f, "transfer_per_st")?.checked_sub(input(f, "haul_saving_per_st")?)?)
}

fn long_haul(f: Fixture<'_>) -> CoreResult<(Value, Value)> {
    if f.try_input("path_capacity")? != "sufficient_for_displacement" {
        return Err(invalid(
            "KA-58 requires spare capacity for the displaced stream",
        ));
    }
    let terms = offer(f)?;
    let tons = st(f, "offer_st_per_year", "st")?;
    let years = whole_years(input(f, "years")?)?;
    let cy = tons.checked_div(terms.st_per_cy)?;
    let own = input(f, "incumbent_cost_per_st")?;
    let rho = input(f, "incumbent_st_per_cy")?;
    let required = cy.checked_mul(rho)?;
    let alternative = transfer(f)?;
    // Price just the block in question. Spare transfer room is sufficient
    // by hypothesis. The more expensive rival is outside this comparison.
    let paths = Network {
        demand_st: required,
        own_st_per_cy: rho,
        transfer_limit_st: required,
        rival_limit_st: Ratio::ZERO,
        cost_per_st: [own, alternative, alternative],
    };
    let finite = paths
        .displaced_usd(Span::new(Ratio::ZERO, cy)?)?
        .ok_or_else(|| invalid("the alternative cannot take the displacement"))?;
    let cap = finite.checked_div(cy)?;
    let request = RefId::new("ka-wst-58")?;
    let demand = vec![
        Demand {
            incumbent_cy: cy,
            offer_st: tons
        };
        years
    ];
    let capacity = Capacity::Contemporaneous { limit_cy: cy };
    let compare = |offer| -> CoreResult<Ratio> {
        let schedule = capacity.compare(&request, offer, ValuePerCy::Contribution(cap), &demand)?;
        let mut sum = Ratio::ZERO;
        for y in schedule {
            sum = sum.checked_add(y.offer_usd.checked_sub(y.displaced_usd)?)?;
        }
        Ok(sum)
    };
    let low = compare(terms)?;
    let local = compare(Offer {
        variable_per_st: own,
        ..terms
    })?;
    let gross = tons
        .checked_mul(terms.price_per_st)?
        .checked_sub(finite)?
        .checked_mul(Ratio::int(years as i128)?)?;
    Ok((
        json!({
            "cap_per_cy":shown(cap,3)?,"minimum_spare_st_per_year":shown(required,0)?,
            "low_cost_net_usd":shown(low,0)?, "local_cost_net_usd":shown(local,0)?,
            "gross_control_usd":shown(gross,0)?
        }),
        json!({"required_spare_st_per_year":required,"volume_cy_per_year":cy,"displaced_usd_per_year":finite,
        "low_cost_net_usd":low,"local_cost_net_usd":local,"cap_per_cy":cap}),
    ))
}

fn path_limit(f: Fixture<'_>) -> CoreResult<(Value, Value)> {
    let own = input(f, "synthetic_own_cy")?;
    let density = input(f, "own_st_per_cy")?;
    let on_site = own.checked_mul(density)?;
    let transfer_limit_st = input(f, "transfer_limit_st")?;
    let rival_limit_st = input(f, "synthetic_rival_limit_st")?;
    let breakpoint = on_site.checked_add(transfer_limit_st)?;
    let base = Network {
        demand_st: breakpoint,
        own_st_per_cy: density,
        transfer_limit_st,
        rival_limit_st,
        cost_per_st: [
            input(f, "own_cost_per_st")?,
            transfer(f)?,
            input(f, "synthetic_rival_per_st")?,
        ],
    };
    let mut states = json!({});
    let mut gap = Ratio::ZERO;
    let mut solve = |name: &str, demand_st| -> CoreResult<fwaste_core::airspace::paths::Prices> {
        let network = Network { demand_st, ..base };
        let record = network
            .prices(own)?
            .ok_or_else(|| invalid("infeasible base allocation"))?;
        let witness = &record.witness;
        let dual = network.dual_usd(own, witness)?;
        let error = witness.cost_usd.checked_sub(dual)?;
        gap = gap.max(error).max(error.negated());
        states[name] = json!({
            "network":network, "own_cy":own, "prices":record,"dual_usd":dual,
            "nonunique":record.max_demand_price_per_st != Some(witness.demand_price_per_st)
        });
        Ok(record)
    };
    let below = solve("below", breakpoint.checked_sub(Ratio::ONE)?)?;
    let kink = solve("kink", breakpoint)?;
    let above = solve("above", breakpoint.checked_add(Ratio::ONE)?)?;
    solve("slack", on_site.checked_sub(Ratio::ONE)?)?;
    solve(
        "crossing",
        breakpoint.checked_sub(density.checked_div(Ratio::int(2)?)?)?,
    )?;
    solve("exhausted", breakpoint.checked_add(rival_limit_st)?)?;
    let delta = |d: Option<Ratio>| shown(d.ok_or_else(|| invalid("infeasible unit change"))?, 3);
    let actual = json!({
        "below_per_cy":shown(below.min_per_cy,3)?,
        "above_per_cy":shown(above.min_per_cy,3)?,
        "kink_plus_one_usd":delta(kink.plus_one_usd)?,
        "kink_minus_one_usd":delta(kink.minus_one_usd)?,
        "below_minus_one_usd":delta(below.minus_one_usd)?,
        "above_plus_one_usd":delta(above.plus_one_usd)?,
        "gap_usd":shown(gap,0)?
    });
    Ok((
        actual,
        json!({"paths":["own","transfer","rival"],"states":states,
        "basis":"one reporting year, USD per short ton, capacity in placed cubic yards",
        "scope":"one continuous demand with synthetic competitor cost, own capacity and demand scenarios"}),
    ))
}
