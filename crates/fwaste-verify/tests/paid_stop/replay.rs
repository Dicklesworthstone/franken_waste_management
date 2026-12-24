//! Challenge the runner's private replay with the actual six responses and
//! reopened journal census. Update both levels of digest after every edit.
#![cfg(test)]

use fwaste_verify::e2e::scenarios;
use fwaste_wire::canonical::{from_strict_json, to_canonical_bytes};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;

pub(super) fn challenge(stream: &str, run: &str, outputs: &[(&str, &[u8])]) {
    let replay = |change: Option<(&str, &str, Value)>| {
        let mut lines = String::new();
        let mut captures = BTreeMap::new();
        let mut source = Sha256::new();
        for (line, &(name, original)) in stream.lines().zip(outputs) {
            let mut row: Value = from_strict_json(line.as_bytes()).unwrap();
            let mut payload: Value = from_strict_json(original).unwrap();
            if name == "custody" {
                payload["source"] = json!(format!("sha256:{:x}", source.clone().finalize()));
            }
            if let Some((step, path, value)) = &change
                && name == *step
            {
                let target = payload.pointer_mut(path).unwrap();
                assert_ne!(target, value);
                *target = value.clone();
            }
            let mut body = to_canonical_bytes(&payload).unwrap();
            if name != "custody" {
                body.push(b'\n');
                source.update(&body);
            }
            if change.is_none() {
                assert_eq!(body, original);
            }
            row["envelope_digest"] = json!(format!("sha256:{:x}", Sha256::digest(&body)));
            let header = format!("{row}\n");
            lines.push_str(&header);
            captures.insert(name, [header.as_bytes(), &body].concat());
        }
        scenarios::replay("e2e:bd-239", run, &lines, |step| {
            captures
                .remove(step)
                .ok_or_else(|| format!("missing {step}"))
        })
    };
    assert_eq!(replay(None), Ok(7));
    for (step, path, value, expected) in [
        ("fit", "/as_of", json!("2026-12-01T08:01:00Z"), "read-only"),
        ("fit", "/result/selected", json!(3), "selection"),
        (
            "fit",
            "/result/routes/0/legs/1/ticket/net_ug",
            json!(8_028_584_949_001_i64),
            "ticket",
        ),
        (
            "fit",
            "/result/routes/0/legs/1/ticket/cell",
            json!("cell-2"),
            "ticket",
        ),
        (
            "fit",
            "/result/routes/1/lift_fee_usd",
            json!(76),
            "route value",
        ),
        (
            "fit",
            "/result/routes/1/legs/1/arrival",
            json!(506),
            "timing",
        ),
        (
            "detour",
            "/result/delta_usd",
            json!("119/6"),
            "contribution",
        ),
        (
            "detour",
            "/result/routes/2/failed_leg",
            json!(3),
            "blocked leg",
        ),
        (
            "volume",
            "/result/day/body_milli_cy",
            json!(30_000),
            "inputs",
        ),
        ("volume", "/result/routes/1/code", json!(841), "blocked leg"),
        (
            "transfer",
            "/result/routes/1/external_usd",
            json!("0"),
            "route value",
        ),
        (
            "transfer",
            "/result/routes/1/transfer_usd/0",
            json!("891"),
            "route value",
        ),
        (
            "early",
            "/result/routes/2/legs/3/finish",
            json!(579),
            "blocked leg",
        ),
        (
            "early",
            "/refusals/0/cause",
            json!("truck absent"),
            "refusal",
        ),
        ("heavy", "/result/best_insertion", json!(4), "selection"),
        (
            "heavy",
            "/result/routes/2/legs/3/ticket/debit_cy",
            json!("1"),
            "ticket",
        ),
        ("custody", "/routes", json!([]), "journal census"),
        (
            "custody",
            "/source",
            json!(format!("sha256:{}", "0".repeat(64))),
            "journal census",
        ),
        ("custody", "/routes/0/placed_ug", json!(0), "journal census"),
        ("custody", "/routes/1/services", json!(2), "journal census"),
        ("custody", "/routes/2/entries", json!(1), "journal census"),
        (
            "custody",
            "/routes/2/loads_ug/0",
            json!(1),
            "journal census",
        ),
    ] {
        let error = replay(Some((step, path, value))).unwrap_err();
        assert!(error.contains(expected), "{step}{path}: {error}");
    }
}
