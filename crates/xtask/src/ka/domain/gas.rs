//! Landfill gas and leachate: KA-WST-09..13.
use super::{Fixture, input, number, shown};
use fwaste_core::disposal::value_liability_tail;
use fwaste_core::gas::{
    Decay, GasPlant, collected_mmbtu, liner_head_m, methane_potential_bound, minimax_regret,
    rain_to_leachate_gal,
};
use fwaste_core::{CoreError, CoreResult};
use serde_json::{Value, json};

/// The Clean Air Act's parameters, then the inventory's.
fn authorities(f: Fixture<'_>) -> CoreResult<[Decay; 2]> {
    Ok([
        Decay::new(number(f, "caa_l0_m3_per_mg")?, number(f, "caa_k_per_yr")?)?,
        Decay::new(
            number(f, "inventory_l0_m3_per_mg")?,
            number(f, "inventory_k_per_yr")?,
        )?,
    ])
}

fn generated(f: Fixture<'_>) -> CoreResult<[f64; 2]> {
    let (intake, years) = (number(f, "intake_mg_per_yr")?, number(f, "years")?);
    let [caa, inventory] = authorities(f)?;
    Ok([
        caa.steady_intake(intake, years)?,
        inventory.steady_intake(intake, years)?,
    ])
}

pub(super) fn decay(f: Fixture<'_>) -> CoreResult<Value> {
    let [caa, inventory] = generated(f)?;
    // One load on the day it is placed differs by k times L0 alone.
    let [fast, slow] = authorities(f)?;
    let one_load = fast.cohort(1.0, 0.0)? / slow.cohort(1.0, 0.0)?;
    Ok(json!({
        "caa_m3_per_yr": format!("{caa:.0}"),
        "inventory_m3_per_yr": format!("{inventory:.0}"),
        "ratio": format!("{:.4}", caa / inventory),
        "one_load_ratio": format!("{one_load:.3}"),
    }))
}

pub(super) fn methane_bound(f: Fixture<'_>) -> CoreResult<Value> {
    let bound = methane_potential_bound(
        input(f, "doc")?,
        input(f, "doc_f")?,
        input(f, "mcf")?,
        input(f, "methane_fraction")?,
    )?;
    let volume = bound.checked_div(input(f, "ch4_kg_per_m3")?)?;
    Ok(json!({
        "bound_kg_per_mg": shown(bound, 1)?,
        "bound_m3_per_mg": shown(volume, 2)?,
        "caa_over_bound": shown(input(f, "caa_l0_m3_per_mg")?.checked_div(volume)?, 2)?,
    }))
}

pub(super) fn gas_plant_choice(f: Fixture<'_>) -> CoreResult<Value> {
    let heat = number(f, "btu_per_scf")?;
    let share = number(f, "methane_fraction")?;
    let efficiency = number(f, "collection_efficiency")?;
    let price = number(f, "usd_per_mmbtu")?;
    // The factor for a dollar a year, paid from now.
    let annuity = value_liability_tail(
        1.0,
        number(f, "annuity_years")?,
        0,
        number(f, "discount_rate")?,
        None,
    )?
    .pv_factor_at_closure;
    let [caa, inventory] = generated(f)?;
    let gas = [
        collected_mmbtu(caa, heat, efficiency)?,
        collected_mmbtu(inventory, heat, efficiency)?,
    ];
    let mut payoffs = Vec::new();
    let mut capacities = Vec::new();
    for (size, cost) in [("a_scfm", "a_capex_usd"), ("b_scfm", "b_capex_usd")] {
        let plant = GasPlant {
            scfm: number(f, size)?,
            capex_usd: number(f, cost)?,
        };
        let capacity = plant.capacity_mmbtu(share, heat)?;
        payoffs.push(
            gas.iter()
                .map(|g| plant.npv_usd(*g, capacity, price, annuity))
                .collect::<CoreResult<Vec<f64>>>()?,
        );
        capacities.push(capacity);
    }
    let regret = minimax_regret(&payoffs)?;
    let millions = |usd: f64| format!("{:.2}", usd / 1e6);
    Ok(json!({
        "annuity": format!("{annuity:.4}"),
        "caa_collected_mmbtu": format!("{:.0}", gas[0]),
        "inventory_collected_mmbtu": format!("{:.0}", gas[1]),
        "a_capacity_mmbtu": format!("{:.0}", capacities[0]),
        "caa_a_npv_musd": millions(payoffs[0][0]),
        "caa_b_npv_musd": millions(payoffs[1][0]),
        "inventory_a_npv_musd": millions(payoffs[0][1]),
        "inventory_b_npv_musd": millions(payoffs[1][1]),
        "a_worst_regret_musd": millions(regret.worst_regret[0]),
        "b_worst_regret_musd": millions(regret.worst_regret[1]),
        "minimax": match regret.choice {
            Some(0) => "A",
            Some(1) => "B",
            _ => "tie",
        },
    }))
}

pub(super) fn leachate(f: Fixture<'_>) -> CoreResult<Value> {
    let rain = input(f, "rain_in_per_yr")?;
    let usd_per_gal = input(f, "treatment_usd_per_gal")?;
    let gallons = |acres, share| rain_to_leachate_gal(rain, input(f, acres)?, input(f, share)?);
    let active = gallons("active_acres", "active_share")?;
    let saved = gallons("covered_acres", "active_share")?
        .checked_sub(gallons("covered_acres", "covered_share")?)?;
    Ok(json!({
        "active_gal": shown(active, 0)?,
        "active_usd": shown(active.checked_mul(usd_per_gal)?, 0)?,
        "capped_gal": shown(gallons("capped_acres", "capped_share")?, 0)?,
        "saved_gal": shown(saved, 0)?,
        "saved_usd": shown(saved.checked_mul(usd_per_gal)?, 0)?,
    }))
}

pub(super) fn liner_head(f: Fixture<'_>) -> CoreResult<Value> {
    let (length, slope) = (number(f, "length_m")?, number(f, "slope_tan")?);
    let (inflow, limit): (_, f64) = (number(f, "inflow_m_per_s")?, number(f, "limit_m")?);
    let head = |k| liner_head_m(length, slope, inflow, number(f, k)?);
    let heads = [
        ("clean", head("clean_m_per_s")?),
        ("silted", head("silted_m_per_s")?),
        ("clogged", head("clogged_m_per_s")?),
    ];
    let over: Vec<&str> = heads
        .iter()
        .filter(|(_, h)| *h > limit)
        .map(|(name, _)| *name)
        .collect();
    if over.is_empty() {
        return Err(CoreError::Invalid("no drain in the case fails".into()));
    }
    Ok(json!({
        "clean_head_m": format!("{:.4}", heads[0].1),
        "silted_head_m": format!("{:.3}", heads[1].1),
        "clogged_head_m": format!("{:.3}", heads[2].1),
        "over_limit": over.join(" "),
    }))
}
