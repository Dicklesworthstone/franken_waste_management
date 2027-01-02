//! Offline recovery of the December 1 and December 20 counts. The two
//! citations have identical body bytes but different capture and filing keys.
use super::mirror::{SOURCE, mirror_step};
use fwaste_core::RefCode;
use serde_json::Value;

pub(super) const INPUTS: &[&str] = &[
    "evidence/bootstrap/BD-000/MANIFEST.sha256",
    "evidence/bootstrap/BD-000/WARC.sha256",
    "evidence/bootstrap/BD-000/report.json",
    "registries/refusals.toml",
    "tests/e2e/bd-001/admission.py",
    "tests/e2e/mirror_steps.py",
    "tests/e2e/step_log.py",
    "tests/e2e/harness.py",
    "tests/e2e/bd-200/answers.sha256",
    "tests/e2e/bd-200/proof.py",
    "tests/e2e/bd-200/registered.py",
    "tests/e2e/bd-200/outage.py",
    "tests/e2e/bd-200/repeated.py",
    "tools/week1_capture/admission.py",
    "tools/week1_capture/stage.py",
    "tools/week1_capture/payload.py",
    "tools/week1_capture/warcread.py",
    "tools/week1_capture/refresh.py",
    "tools/week1_capture/ghgrp.py",
    "tools/week1_capture/report.py",
    "tools/week1_capture/inventory.toml",
    "bin/fwaste-mirror",
];

const ROOT: &str = "data/retained-outage";
const BEFORE: &str = "2026-12-20T20:26:56Z";
const CUT: &str = "2026-12-20T20:26:57Z";
const FIRST: &str = "snap:22932dca1c3775dfa4b87c30";
const LATER: &str = "snap:d456b34b7c26c3141e224fdc";

// SHA-256 of the receipt and canonical envelopes including LF. Recompute
// directly from the WARC/CDX pairs with tests/e2e/bd-200/check_answers.py.
// No mirror, log, captured stdout or runner signature supplies these values.
pub(in crate::e2e) const REPLIES: &str =
    include_str!("../../../../../tests/e2e/bd-200/answers.sha256");

pub(in crate::e2e) fn steps() -> Vec<Value> {
    use RefCode::{Ref250, Ref253, Ref254, Ref256, Ref511};

    let faults = format!("--store {ROOT}/trial/restored");
    let both = format!("--store {ROOT}/trial/both-restored");
    let mut rows = vec![mirror_step(
        "BD-200",
        "drill",
        "",
        "python3 -I -B tests/e2e/bd-200/proof.py".into(),
        None,
    )];
    let mut add = |name: &str, verb: &str, args: String, code| {
        rows.push(mirror_step(
            "BD-200",
            name,
            &format!("mirror.{verb}"),
            format!("fwaste-mirror {verb} {args}"),
            code,
        ));
    };

    for (name, at, refusal) in [
        ("outage", "2026-12-02T12:00:00Z", Ref256),
        ("column", "2026-12-02T12:00:02Z", Ref254),
    ] {
        add(
            name,
            "read",
            format!("{faults} --source {SOURCE} --as-known-at {at} --out {ROOT}/{name}.bin"),
            Some(refusal),
        );
    }
    add(
        "expired",
        "backup",
        format!("{faults} --lease-id bd-200-local --at 2026-12-02T12:00:02Z --dest {ROOT}/expired"),
        Some(Ref511),
    );
    for (name, at) in [("previous", BEFORE), ("complete", CUT)] {
        add(
            name,
            "snapshots",
            format!("{both} --as-known-at {at}"),
            None,
        );
    }
    for (name, snap, at, refusal) in [
        ("early", LATER, BEFORE, Some(Ref253)),
        ("first", FIRST, CUT, None),
        ("later", LATER, CUT, None),
    ] {
        add(
            name,
            "read",
            format!(
                "{both} --source {SOURCE} --snapshot-id {snap} --as-known-at {at} --out {ROOT}/{name}.bin"
            ),
            refusal,
        );
    }
    add(
        "no-grant",
        "export-catalog",
        format!("{both} --as-known-at {CUT} --out {ROOT}/catalog"),
        Some(Ref250),
    );
    rows
}
