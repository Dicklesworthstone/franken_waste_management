//! The four locked units controls. Decimal places follow the published
//! revision, never the contents of a prospective answer.
use super::{Fixture, Refusal, Register, answer, inconsistent, input, shown};
use fwaste_core::time::{AnnualRate, YearBasis, YearHours};
use fwaste_core::units::{
    MassUnit, Moisture, MoistureBasis, SourceQuantity, UG_PER_KG, UG_PER_LB, UG_PER_ST, UG_PER_T,
    cm3_per_cy, cm3_per_ft3,
};
use fwaste_core::{CoreError, CoreResult, Ratio};
use serde_json::{Value, json};

pub const UNIT_IDS: [&str; 4] = ["KA-WST-01", "KA-WST-02", "KA-WST-03", "KA-WST-66"];

impl Register {
    pub fn unit_answer(&self, id: &str, requested: Option<u32>) -> Result<Value, Refusal> {
        let (revision, units, fields) = match id {
            "KA-WST-01" => (2, "lb, st, t, µg, m³, cy, lb/cy, st/cy, kg/m³", 2),
            "KA-WST-02" => (1, "m³/Mg, ft³/st, m³/kg, yr⁻¹, h⁻¹", 3),
            "KA-WST-03" => (1, "dry and wet mass fractions", 2),
            "KA-WST-66" => (1, "t, Mt, st", 2),
            _ => return Err(inconsistent(format!("{id} is not a units case"))),
        };
        let f = self.fixture(id, requested.unwrap_or(revision))?;
        let row = self.row(id).expect("fixture belongs to a row");
        if f.revision != revision
            || f.inputs.len() != fields
            || row.module.as_deref() != Some("fwaste-core::units")
            || row.milestone.as_deref() != Some("M1")
            || row.active().units.as_deref() != Some(units)
        {
            return Err(inconsistent(format!(
                "unsupported revision, assignment, units or inputs for {id}"
            )));
        }
        evaluate(f).map_err(|error| match error {
            CoreError::Refused(r) => r,
            other => inconsistent(format!("invalid {id} fixture: {other}")),
        })
    }
}

fn evaluate(f: Fixture<'_>) -> CoreResult<Value> {
    let mut exact = json!({});
    let mut actual = json!({});
    let mut measure = |name: &str, value: Ratio, places: u8| -> CoreResult<()> {
        exact[name] = json!(value);
        actual[name] = json!(shown(value, places)?);
        Ok(())
    };
    let million = Ratio::new(1_000_000, 1)?;
    match f.id {
        "KA-WST-01" => {
            measure("ug_per_lb", Ratio::new(UG_PER_LB, 1)?, 0)?;
            measure("ug_per_st", Ratio::new(UG_PER_ST, 1)?, 0)?;
            measure("ug_per_t", Ratio::new(UG_PER_T, 1)?, 0)?;
            measure("t_per_st", Ratio::new(UG_PER_ST, UG_PER_T)?, 8)?;
            measure("st_per_t", Ratio::new(UG_PER_T, UG_PER_ST)?, 8)?;
            let m3 = cm3_per_cy().checked_div(million)?;
            measure("m3_per_cy", m3, 12)?;
            for prefix in ["density", "va_density"] {
                let lb = input(f, &format!("{prefix}_lb_per_cy"))?;
                let st = lb.checked_mul(Ratio::new(UG_PER_LB, UG_PER_ST)?)?;
                let kg = lb.checked_mul(Ratio::new(UG_PER_LB, UG_PER_KG)?)?;
                measure(&format!("{prefix}_st_per_cy"), st, 2)?;
                measure(&format!("{prefix}_kg_per_m3"), kg.checked_div(m3)?, 2)?;
            }
        }
        "KA-WST-02" => {
            let per_st =
                input(f, "yield_m3_per_mg")?.checked_mul(Ratio::new(UG_PER_ST, UG_PER_T)?)?;
            measure(
                "yield_ft3_per_st",
                per_st.checked_mul(million)?.checked_div(cm3_per_ft3())?,
                2,
            )?;
            measure(
                "yield_b_m3_per_kg",
                input(f, "yield_b_m3_per_mg")?.checked_mul(Ratio::new(UG_PER_KG, UG_PER_T)?)?,
                3,
            )?;
            let rate = AnnualRate {
                per_year: input(f, "k_per_year")?,
                year_basis: Some(YearBasis::Calendar),
            };
            let a = rate.per_hour(YearHours::H8766)?;
            let b = rate.per_hour(YearHours::H8760)?;
            measure("k_per_hour_8766", a, 12)?;
            measure("k_per_hour_8760", b, 12)?;
            let delta = b.checked_div(a)?.checked_sub(Ratio::ONE)?;
            measure("delta_pct", delta.checked_mul(Ratio::new(100, 1)?)?, 4)?;
            let bare = AnnualRate {
                year_basis: None,
                ..rate
            };
            let Err(CoreError::Refused(r)) = bare.per_hour(YearHours::H8766) else {
                return Err(inconsistent("missing year basis must produce a typed refusal").into());
            };
            actual["no_year_basis"] = json!(r.code.code());
            exact["no_year_basis"] = json!({"code":r.code.code(),"next":r.next()});
        }
        "KA-WST-03" => {
            let dry = Moisture::new(input(f, "w_dry")?, MoistureBasis::Dry)?;
            let wet = Moisture::new(input(f, "w_wet")?, MoistureBasis::Wet)?;
            measure(
                "w_wet_of_dry",
                dry.to_basis(MoistureBasis::Wet)?.fraction(),
                2,
            )?;
            measure(
                "w_dry_of_wet",
                wet.to_basis(MoistureBasis::Dry)?.fraction(),
                4,
            )?;
        }
        "KA-WST-66" => {
            let st = |name: &str| {
                SourceQuantity::parse(f.try_input(name)?, "t")?
                    .custody()?
                    .in_unit(MassUnit::St)
            };
            measure("st_a", st("tonnes_a")?, 8)?;
            measure("million_st_b", st("tonnes_b")?.checked_div(million)?, 4)?;
        }
        _ => return Err(inconsistent("unrecognized units case").into()),
    }
    answer(f, actual, exact)
}
