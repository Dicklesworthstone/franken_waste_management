//! K.5 assigns base numbers. The runnable set also includes the lettered cases.
//! Derive the inventory from the whole appendix before consulting any runner declarations.
use super::{Refusal, Register, appendix_k, inconsistent, k5_matrix, matrix_findings};
use crate::verbs;
use fwaste_core::time::Date;
use serde_json::{Value, json};
use std::path::Path;

const PLAN: &str = "COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md";

impl Register {
    /// Use the same plan, current scope and verb definitions as the selected checkout.
    pub fn assignments_at(&self, root: &Path) -> Result<Value, Refusal> {
        let read = |path: &str| {
            std::fs::read_to_string(root.join(path))
                .map_err(|_| inconsistent(format!("cannot read {path} for the K.5 inventory")))
        };
        let surface = verbs::parse(&read(verbs::TOML_PATH)?, &read(verbs::SCOPE_PATH)?)
            .map_err(|issues| inconsistent(issues.join(", ")))?;
        self.assignments(&read(PLAN)?, &surface)
    }

    /// A declaration is not an execution. Only independent verification of the actual
    /// records could establish coverage. No record or operator registration is loaded here.
    pub fn assignments(&self, plan: &str, surface: &verbs::Registry) -> Result<Value, Refusal> {
        let matrix = k5_matrix(plan).map_err(inconsistent)?;
        if let Some(first) = matrix_findings(self.rows(), &matrix).first() {
            return Err(inconsistent(first.clone()));
        }
        let bullets = appendix_k(plan).map_err(inconsistent)?;
        let cases = bullets.iter().filter(|b| b.is_row());
        if !cases
            .clone()
            .map(|b| &b.heading)
            .eq(self.rows().iter().map(|r| &r.id))
        {
            return Err(inconsistent(
                "active KA ids differ from Appendix K, including the lettered cases",
            ));
        }
        let m1_target = milestone_target(plan, "M1")?;
        let m2_target = milestone_target(plan, "M2")?;
        let mut entries = Vec::new();
        for (case, row) in cases.zip(self.rows()) {
            let active = row.active();
            let revisions = bullets
                .iter()
                .filter(|b| b.revision.is_some() && b.ids.contains(&row.id));
            let latest = revisions
                .clone()
                .filter_map(|b| b.revision)
                .max()
                .unwrap_or(1);
            if latest != active.revision
                || row.revision[0].text.as_slice() != std::slice::from_ref(&case.text)
                || (latest > 1
                    && !revisions
                        .filter(|b| b.revision == Some(latest))
                        .map(|b| &b.text)
                        .eq(active.text.iter()))
            {
                return Err(inconsistent(format!(
                    "{} differs from the active Appendix K ruling",
                    row.id
                )));
            }
            let units = active.units.as_deref().ok_or_else(|| {
                inconsistent(format!(
                    "{} needs a unit review at revision {latest}",
                    row.id
                ))
            })?;
            let target = match row.milestone.as_deref() {
                Some("M1") => Some(m1_target),
                Some("M2") => Some(m2_target),
                None => None,
                _ => return Err(inconsistent(format!("{} has no K.5 target", row.id))),
            };
            entries.push(json!({
                "id":row.id, "revision":latest, "module":row.module, "milestone":row.milestone,
                "units":units, "declared_runner":active.runner, "milestone_target":target,
                "outstanding_provider":row.module.as_ref().filter(|_| active.runner.is_none())
            }));
        }
        let group = |milestone: &str, target: &str| {
            let rows: Vec<_> = self
                .rows()
                .iter()
                .filter(|r| r.milestone.as_deref() == Some(milestone))
                .collect();
            let without_runner: Vec<_> = rows
                .iter()
                .filter(|r| r.active().runner.is_none())
                .map(|r| &r.id)
                .collect();
            let without_module: Vec<_> = rows
                .iter()
                .filter(|r| r.module.is_none())
                .map(|r| &r.id)
                .collect();
            json!({
                "milestone_target":target,
                "base_numbers":matrix.iter().filter(|a|a.milestone==milestone).count(),
                "cases":rows.len(), "declared":rows.len()-without_runner.len(),
                "without_runner":without_runner, "without_module":without_module
            })
        };
        let unassigned: Vec<_> = self
            .rows()
            .iter()
            .filter(|r| r.milestone.is_none())
            .map(|r| &r.id)
            .collect();
        let k5 = plan
            .split_once("### K.5 ")
            .and_then(|(_, rest)| rest.split_once("### K.6 "))
            .map(|(table, _)| table)
            .ok_or_else(|| inconsistent("missing K.5 assignments"))?;
        let accounting = ["KAT-W1", "KAT-W2", "KAT-W3"];
        if !accounting.iter().all(|id| {
            k5.split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
                .any(|token| token == *id)
        }) || !k5.contains("OR-WST-01..05")
            || !k5.contains("One refusal KA per verb")
        {
            return Err(inconsistent(
                "missing separate accounting, oracle or refusal assignment in K.5",
            ));
        }
        Ok(json!({
            "rows":entries, "M1":group("M1",m1_target), "M2":group("M2",m2_target), "outside_k5":unassigned,
            "other_m1_requirements":{
                "accounting":accounting,
                "exact_oracles":(1..=5).map(|i|format!("OR-WST-{i:02}")).collect::<Vec<_>>(),
                "verb_refusals":surface.verbs.iter().map(|v| &v.id).collect::<Vec<_>>()
            },
            "execution_evidence_checked":false, "signed":false
        }))
    }
}

fn milestone_target<'a>(plan: &'a str, milestone: &str) -> Result<&'a str, Refusal> {
    let missing = || inconsistent(format!("expected one §55.1 target date for {milestone}"));
    let calendar = plan.split_once("### 55.1 ").ok_or_else(missing)?.1;
    let mut dates = calendar
        .lines()
        .take_while(|line| !line.starts_with("### "))
        .filter_map(|line| {
            let mut columns = line.split('|').skip(1).map(str::trim);
            if columns.next()? == milestone {
                columns.nth(1)
            } else {
                None
            }
        });
    let date = dates.next().ok_or_else(missing)?;
    if dates.next().is_some() || Date::parse(date).is_err() {
        return Err(missing());
    }
    Ok(date)
}
