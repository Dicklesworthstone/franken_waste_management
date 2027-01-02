//! Check the admitted December release without opening the mirror or loading
//! an archive. All HTTP details stay in the runner's private captures.
use fwaste_core::{RefCode, Refusal};
use fwaste_wire::{
    canonical::{from_strict_json, to_canonical_bytes},
    envelope::{Determinism, Envelope, NextAction, World},
};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

type Checked<T> = Result<T, &'static str>;
pub(super) const INPUTS: &[&str] = &[
    "evidence/bootstrap/BD-000/MANIFEST.sha256",
    "evidence/bootstrap/BD-000/WARC.sha256",
    "evidence/bootstrap/BD-000/report.json",
    "registries/refusals.toml",
    "tests/e2e/bd-001/admission.py",
    "tests/e2e/bd-001/registered.py",
    "tests/e2e/mirror_steps.py",
    "tests/e2e/step_log.py",
    "tests/e2e/harness.py",
    "tools/week1_capture/admission.py",
    "tools/week1_capture/stage.py",
    "tools/week1_capture/payload.py",
    "tools/week1_capture/warcread.py",
    "bin/fwaste-mirror",
];
pub(super) const ARGV: &[&str] = &[
    "python3",
    "-I",
    "-B",
    "tests/e2e/bd-001/registered.py",
    "--registered",
];

const ROOT: &str = "data/retained-admission";
pub(super) const SOURCE: &str = "epa.ghgrp_hh_tt";
const FIRST: &str = "snap:e321cef62865488b47af8a8d";
const END: &str = "2026-12-01T05:48:39Z";
const START: &str = "2026-12-01T05:29:54Z";
const PREFIX: &str = "sha256:384bdd236855954186072ca97f143816d39fb72cab642927c73dd6c938710aee";
// The public transport receipt on stdout, excluding run id and backup.
// Derived from the previously admitted release before this run. Check this
// digest even when only the signed step log is available.
pub(in crate::e2e) const INVENTORY: &str =
    "sha256:4058015c34d7db80f2e234cc80d6cd32f5988ea98177065843dea21d7e96923d";
// SHA-256 of the first complete canonical snapshot, without LF.
const SNAPSHOT: &str = "f97f5fdba126521583c494ade8946da3c8c186e9f967eff8399f211347f1b18b";
const WARC: &str = "6465d3950dafe93c3b7d93a235ca081bc4c6e08cda987987ef7278eada64d7d6";
const REPORT: &str = "6192f115d168c09df14803feba39637720ca2697d9030df4b6164b2e46ecaafe";

fn step(name: &str, verb: &str, command: String, code: Option<RefCode>) -> Value {
    mirror_step("BD-001", name, verb, command, code)
}

pub(super) fn mirror_step(
    bead: &str,
    name: &str,
    verb: &str,
    command: String,
    code: Option<RefCode>,
) -> Value {
    let mut row = json!({"bead":bead,"step":name,"command":command,"verb":verb,
        "exit_code":0,"refusal_codes":[],"next_actions":[]});
    if verb.is_empty() {
        row["verb"] = Value::Null;
    }
    if let Some(c) = code {
        let next = match c {
            RefCode::Ref250 => NextAction::human(
                "Run fwaste-mirror lint-rights on the same store and cut. Check the source, registered release, tier and local use before exporting a new catalog.",
            ),
            RefCode::Ref254 => NextAction::human(
                "Run fwaste-mirror quarantine on the same store and cut. Inspect the schema and revalidate the parser before reading this release.",
            ),
            RefCode::Ref256 => NextAction::human(
                "Run fwaste-mirror quarantine on the same store and cut. Retry the failed or incomplete fetch before treating this release as complete.",
            ),
            _ => Refusal::new(c, "mirror proof")
                .with_arg("<src>", SOURCE)
                .next(),
        };
        row["exit_code"] = json!(c.def().exit);
        row["refusal_codes"] = json!([c.code()]);
        row["next_actions"] = json!([next]);
    }
    row
}

pub(super) fn steps() -> Vec<Value> {
    use RefCode::{Ref250, Ref253, Ref530, Ref531};
    let store = format!("--store {ROOT}/import/store");
    let read =
        format!("fwaste-mirror read {store} --source {SOURCE} --snapshot-id {FIRST} --as-known-at");
    let mut rows = vec![
        step(
            "admit",
            "",
            format!("python3 -I -B tests/e2e/bd-001/admission.py {ROOT} --transport-only"),
            None,
        ),
        step(
            "membership",
            "mirror.snapshots",
            format!("fwaste-mirror snapshots {store} --as-known-at {END}"),
            None,
        ),
        step(
            "too-early",
            "mirror.read",
            format!("{read} 2026-12-01T05:29:53Z"),
            Some(Ref253),
        ),
        step(
            "first",
            "mirror.read",
            format!("{read} {START} --out {ROOT}/first.bin"),
            None,
        ),
        step(
            "last",
            "mirror.read",
            format!("{read} {END} --out {ROOT}/last.bin"),
            None,
        ),
        step(
            "no-grant",
            "mirror.export-catalog",
            format!(
                "fwaste-mirror export-catalog {store} --as-known-at {END} --out {ROOT}/catalog"
            ),
            Some(Ref250),
        ),
    ];
    for name in ["truncated", "missing-response", "changed-pin"] {
        let (folder, pin, code) = if name == "changed-pin" {
            (ROOT.to_owned(), format!("1{}", &WARC[1..]), Ref530)
        } else {
            (format!("{ROOT}/import/{name}"), WARC.to_owned(), Ref531)
        };
        rows.push(step(name,"mirror.import-warc",format!(
            "fwaste-mirror import-warc --store {ROOT}/check --source {SOURCE} --warc {folder}/{SOURCE}-counts.warc.gz \
             --tier T1 --rights-ref 'bd-000:{REPORT}#{SOURCE}' --parser fwaste-mirror/warc-v1 --valid-from 2026-12-01 \
             --known-from {START} --baseline-immutable --staged-sha256 {pin} --expected-responses 21"),Some(code)));
        rows.push(step(
            &format!("{name}-empty"),
            "mirror.snapshots",
            format!("fwaste-mirror snapshots --store {ROOT}/check --as-known-at {END}"),
            None,
        ));
    }
    rows
}

fn canonical(value: &Value) -> Checked<Vec<u8>> {
    to_canonical_bytes(value).map_err(|_| "noncanonical admission receipt")
}

pub(in crate::e2e) fn receipt(name: &str, out: &[u8]) -> Checked<()> {
    let r: Value = from_strict_json(out).map_err(|_| "invalid admission report")?;
    if name != "admit"
        || r["snapshots"] != 303
        || r["bytes"] != 2_840_820_577_u64
        || r["export_authorized"] != false
        || r["prefix_digest"] != PREFIX
        || format!("sha256:{:x}", Sha256::digest(out)) != INVENTORY
    {
        return Err("expected all nine anchored public archives and the original admitted prefix");
    }
    Ok(())
}

fn membership(result: &Value) -> Checked<()> {
    let rows = result["snapshots"].as_array().ok_or("missing snapshots")?;
    if result.as_object().is_none_or(|o| o.len() != 4)
        || result["kind"] != "report"
        || rows.len() != 303
        || result["count"] != 303
        || result["as_known_at"] != END
    {
        return Err("incomplete mirror or wrong cut");
    }
    // MirrorStore::prefix_of, with the empty expiration log of a fresh store.
    let mut prefix = Sha256::new();
    prefix.update(b"fwaste\0mirror_prefix\0v1\0");
    for row in rows {
        if row["tier"] != "T1" || row["baseline_immutable"] != true {
            return Err("nonpublic or mutable snapshot");
        }
        prefix.update(canonical(row)?);
        prefix.update(b"\n");
    }
    prefix.update(b"--expiries--\n");
    if format!("sha256:{:x}", prefix.finalize()) != PREFIX {
        return Err("snapshot order, provenance or content changed");
    }
    Ok(())
}

pub(in crate::e2e) fn response(name: &str, env: Envelope) -> Checked<()> {
    let clock = match name {
        "first" | "last" => "2026-12-01T00:00:00Z",
        "no-grant" => END,
        _ => "2026-12-02T00:00:00Z",
    };
    if env.world != World::Sim
        || env.determinism != Determinism::Bitwise
        || env.as_of != clock
        || env.plan_digest.is_some()
        || env.principal.is_some()
        || env.mandate.is_some()
        || !env.receipts.is_empty()
    {
        return Err("unexpected mirror clock, authority or effects");
    }
    if !env.ok {
        let [failure] = env.refusals.as_slice() else {
            return Err("expected one archive refusal");
        };
        let reason = match name {
            "truncated" => "unexpected EOF in gzip",
            "missing-response" => "expected 21 responses, found 20",
            "changed-pin" => "archive digest differs",
            "too-early" => FIRST,
            "no-grant" => "catalog requires matching registered release",
            _ => return Err("unexpected mirror refusal"),
        };
        if env.result.is_some()
            || !failure.cause.contains(reason)
            || (name == "no-grant" && failure.evidence != [format!("source={SOURCE}")])
            || (name != "no-grant"
                && !failure.cause.contains(SOURCE)
                && !failure.evidence.iter().any(|e| e.contains(SOURCE)))
        {
            return Err("wrong mirror refusal cause or source");
        }
        return Ok(());
    }
    let result = env.result.ok_or("missing mirror result")?;
    match name {
        "membership" => membership(&result),
        "first" | "last" => {
            let cut = if name == "first" { START } else { END };
            let row = &result["snapshot"];
            if format!("{:x}", Sha256::digest(canonical(row)?)) == SNAPSHOT
                && result
                    == json!({"kind":"report","snapshot":row,"byte_len":36,"as_known_at":cut,
                    "written_to":format!("{ROOT}/{name}.bin")})
            {
                return Ok(());
            }
            Err("the original page was not re-read at the selected cut")
        }
        _ if name.ends_with("-empty")
            && result == json!({"kind":"report","count":0,"as_known_at":END,"snapshots":[]}) =>
        {
            Ok(())
        }
        _ => Err("expected an empty store after a failed import"),
    }
}
