//! Execute the synthetic part of Appendix K. A declared runner alone
//! supplies neither an answer nor a signed record.
#[path = "e124.rs"]
mod e124;

use fwaste_core::{RefCode, Refusal};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use xtask::ka::{
    AIRSPACE_IDS, DOMAIN_IDS, ROUTE_IDS, Register, STREAM_IDS, TRANSFER_IDS, TWIN_IDS, UNIT_IDS,
    VALUE_IDS,
};

pub(super) fn run(
    reg: &Register,
    requested: Option<(&str, Option<u32>)>,
    measured: &mut Vec<Value>,
) -> Result<(), Refusal> {
    let invalid = |why| Refusal::new(RefCode::Ref541, why);
    let mut wanted = BTreeSet::new();
    if let Some((id, rev)) = requested {
        if TWIN_IDS.contains(&id) {
            let fixture = reg.twin_fixtures(requested)?[0];
            return Err(invalid(format!(
                "{id} requires ka_twin in the separate ingest workspace. Run python3 -I tests/e2e/bd-024/run.py {id} {}.",
                fixture.revision
            )));
        }
        let row = reg
            .row(id)
            .ok_or_else(|| invalid(format!("unknown KA id {id}")))?;
        reg.fixture(id, rev.unwrap_or(row.active().revision))?;
        wanted.insert(id);
    } else {
        for row in reg.rows() {
            if row.active().runner.is_some() && !TWIN_IDS.contains(&row.id.as_str()) {
                wanted.insert(row.id.as_str());
            }
        }
    }
    let includes = |ids: &[&str]| requested.is_none_or(|(id, _)| ids.contains(&id));
    let revision = requested.and_then(|(_, rev)| rev);
    for id in UNIT_IDS {
        if includes(&[id]) {
            measured.push(reg.unit_answer(id, revision)?);
        }
    }
    if includes(&AIRSPACE_IDS) {
        measured.extend(reg.airspace_answers(requested)?);
    }
    if includes(&DOMAIN_IDS) {
        measured.extend(reg.domain_answers(requested)?);
    }
    if includes(&ROUTE_IDS) {
        measured.extend(reg.route_answers(requested)?);
    }
    if includes(&TRANSFER_IDS) {
        measured.extend(reg.transfer_answers(requested)?);
    }
    for id in e124::IDS {
        if includes(&[id]) {
            measured.push(e124::run(reg, id, revision)?);
        }
    }
    if includes(&STREAM_IDS) {
        measured.extend(reg.stream_answers(requested)?);
    }
    // Preserve every measurement when the value comparison reports a
    // discrepancy. An incomplete or duplicated set is still an error.
    let result = if includes(&VALUE_IDS) {
        reg.check_value_answers(requested, |row| measured.push(row))
    } else {
        Ok(())
    };
    if let Err(why) = &result
        && why.code != RefCode::Ref531
    {
        return result;
    }
    for row in measured {
        let id = row["id"].as_str().unwrap_or_default();
        if !wanted.remove(id) {
            return Err(invalid(format!(
                "duplicate or unexpected synthetic answer {id}"
            )));
        }
        let rev = row["revision"]
            .as_u64()
            .and_then(|r| u32::try_from(r).ok())
            .ok_or_else(|| invalid(format!("missing revision for {id}")))?;
        let f = reg.fixture(id, rev)?;
        let expected = json!(f.expected);
        let matches = row["actual"] == expected;
        if !matches && result.is_ok() {
            return Err(invalid(format!(
                "unreported answer difference for {id} rev {rev}"
            )));
        }
        row["matches"] = json!(matches);
        row["expected"] = expected;
    }
    if !wanted.is_empty() {
        return Err(invalid(format!("missing synthetic answers for {wanted:?}")));
    }
    result
}
