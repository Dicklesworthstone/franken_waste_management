//! `GateRecord`s and runner attestations (BD-021; ADR-VER-02, GATE-VERIFY-01; plan §50.3).
//!
//! A gate record is a directory the gate runner (`fwaste-gaterun`, BD-028) writes:
//! - `record.json`: canonical JSON `{"attestation":{"alg","key","sig"},"body":{...}}`;
//! - `log`: the gate command's full log, whose digest (`gate_log`) the body names.
//!
//! The runner signs `fwaste\0gate_record\0v1\0` followed by the canonical body, with Ed25519 (`key` and `sig` in
//! lowercase hex). The verifier's trust root is a file the operator holds, never the record: which runner keys were
//! authorized over which interval, and which command ids are registered.
//!
//! `fwaste-verify record <dir> --gate <id> --checkout <commit> --trust <file>` accepts a record only if it is for that
//! gate at that checkout, names a registered command id and carries no field a runner does not write, is signed by a
//! key authorized for its runner at its instant, and its log is the one signed. Anything else is FWASTE-REF-536
//! (exit 8), whose next action reruns the gate on the runner. A record whose result is not `pass` verifies but does
//! not count (`counts: false`); `pass_self_verified` never counts (PM-8).
//!
//! Does not claim: that the runner ran the command it names (the runner is trusted for that, ADR-VER-02), or that a
//! record is still current: revoking a key later does not reach records signed inside its window.

use crate::{VerifyError, digest, is_digest, is_hex, refusal};
use ed25519_dalek::{Signature, VerifyingKey};
use fwaste_core::refusal::RefCode;
use fwaste_wire::canonical::{from_canonical_json, from_strict_json, to_canonical_bytes};
use fwaste_wire::envelope::check_as_of;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const RECORD_FORMAT: &str = "fwaste.gate_record.v1";
pub const TRUST_FORMAT: &str = "fwaste.gate_trust.v1";
pub const RECORD: &str = "record.json";
pub const LOG: &str = "log";
pub const VERB: &str = "verify.record";
pub const ALG: &str = "ed25519";
/// The digest kind of a gate log (`digest("gate_log", bytes)`).
pub const LOG_KIND: &str = "gate_log";
/// The digest kind of a whole `record.json`: the record id a closure cites.
pub const RECORD_KIND: &str = "gate_record";
const DOMAIN: &[u8] = b"fwaste\0gate_record\0v1\0";

/// The body's fields, in canonical (sorted) order. A runner writes exactly these.
pub const BODY_FIELDS: [&str; 14] = [
    "at",
    "checkout",
    "class",
    "closure",
    "command",
    "format",
    "gate",
    "inputs",
    "log",
    "milestone",
    "result",
    "rung",
    "runner",
    "toolchain",
];
/// Gate classes, evidence rungs and the gate id rule are the plan parser's, defined once ([`crate::plan`]).
pub use crate::plan::{CLASSES, RUNGS, is_gate_id};

/// The bytes a runner signs for `body`.
pub fn signing_message(body: &Value) -> Result<Vec<u8>, String> {
    let mut m = DOMAIN.to_vec();
    m.extend(to_canonical_bytes(body).map_err(|e| format!("{e:?}"))?);
    Ok(m)
}

/// A git commit id: 40 (SHA-1) or 64 (SHA-256) lowercase hex digits.
pub fn is_commit(s: &str) -> bool {
    is_hex(s, 40) || is_hex(s, 64)
}

/// A registered command id: `<kind>` or `<kind>:<arg>`, e.g. `gate:GATE-VERIFY-01` or `ka:KA-WST-61`. Never a
/// command line: no spaces, quotes or shell metacharacters can appear.
pub fn is_command_id(s: &str) -> bool {
    let (kind, arg) = match s.split_once(':') {
        Some((k, a)) => (k, Some(a)),
        None => (s, None),
    };
    let kind_ok = kind.bytes().next().is_some_and(|b| b.is_ascii_lowercase())
        && kind
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    let arg_ok = arg.is_none_or(|a| {
        a.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric())
            && a.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    });
    kind_ok && arg_ok && s.len() <= 128
}

/// A runner id: 1–64 of lowercase letters, digits, `.`, `_` and `-`, starting with a letter or digit.
pub fn is_runner_id(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric())
        && s.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
        })
}

fn hex_array<const N: usize>(s: &str) -> Option<[u8; N]> {
    if !is_hex(s, 2 * N) {
        return None;
    }
    let mut out = [0u8; N];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

/// One authorized runner key and the half-open interval `[from, until)` over which it may sign.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunnerKey {
    pub runner: String,
    pub key: [u8; 32],
    pub from: String,
    pub until: String,
}

/// The verifier's trust root: authorized runner keys and registered command ids. A runner may hold several keys
/// (rotation), each with its own interval.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Trust {
    pub runners: Vec<RunnerKey>,
    pub commands: BTreeSet<String>,
}

fn exact_keys(o: &Map<String, Value>, want: &[&str]) -> Result<(), String> {
    let have: BTreeSet<&str> = o.keys().map(String::as_str).collect();
    let want: BTreeSet<&str> = want.iter().copied().collect();
    if have == want {
        return Ok(());
    }
    let extra: Vec<_> = have.difference(&want).collect();
    let missing: Vec<_> = want.difference(&have).collect();
    Err(format!("fields: unexpected {extra:?}, missing {missing:?}"))
}

fn str_field<'a>(o: &'a Map<String, Value>, k: &str) -> Result<&'a str, String> {
    o.get(k)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("`{k}` is not a string"))
}

impl Trust {
    /// Parse a trust file: `{"format":"fwaste.gate_trust.v1","runners":[{"runner","key","from","until"}],
    /// "commands":["gate:GATE-…", …]}`.
    pub fn parse(bytes: &[u8]) -> Result<Trust, String> {
        let v: Value = from_strict_json(bytes).map_err(|e| format!("not strict JSON: {e:?}"))?;
        let o = v.as_object().ok_or("not a JSON object")?;
        exact_keys(o, &["commands", "format", "runners"])?;
        if str_field(o, "format")? != TRUST_FORMAT {
            return Err(format!("`format` is not {TRUST_FORMAT}"));
        }
        let mut trust = Trust::default();
        for (i, r) in o["runners"]
            .as_array()
            .ok_or("`runners` is not an array")?
            .iter()
            .enumerate()
        {
            let r = r
                .as_object()
                .ok_or_else(|| format!("runners[{i}] is not an object"))?;
            exact_keys(r, &["from", "key", "runner", "until"])
                .map_err(|e| format!("runners[{i}] {e}"))?;
            let runner = str_field(r, "runner")?;
            let key = str_field(r, "key")?;
            let (from, until) = (str_field(r, "from")?, str_field(r, "until")?);
            if !is_runner_id(runner) {
                return Err(format!("runners[{i}]: `{runner}` is not a runner id"));
            }
            let key = hex_array::<32>(key)
                .ok_or_else(|| format!("runners[{i}]: the key is not 64 lowercase hex digits"))?;
            VerifyingKey::from_bytes(&key)
                .map_err(|_| format!("runners[{i}]: the key is not an Ed25519 public key"))?;
            for t in [from, until] {
                check_as_of(t)
                    .map_err(|e| format!("runners[{i}]: {t:?} is not an instant: {e:?}"))?;
            }
            if from >= until {
                return Err(format!("runners[{i}]: `from` is not before `until`"));
            }
            trust.runners.push(RunnerKey {
                runner: runner.to_string(),
                key,
                from: from.to_string(),
                until: until.to_string(),
            });
        }
        for c in o["commands"]
            .as_array()
            .ok_or("`commands` is not an array")?
        {
            let c = c.as_str().ok_or("a command id is not a string")?;
            if !is_command_id(c) {
                return Err(format!("`{c}` is not a command id"));
            }
            if !trust.commands.insert(c.to_string()) {
                return Err(format!("`{c}` is listed twice"));
            }
        }
        Ok(trust)
    }
}

/// What a record that verifies holds.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordReport {
    /// `digest("gate_record", record.json)`: the id a closure cites.
    pub record: String,
    /// The signed body.
    pub body: Map<String, Value>,
    /// True only for a `pass` result.
    pub counts: bool,
}

impl RecordReport {
    pub fn to_json(&self) -> Value {
        let mut m = self.body.clone();
        m.remove("format");
        // FMT-ENV-1 fixes the result kinds; a gate record is a report of kind `gate_record`.
        m.insert("kind".into(), json!("report"));
        m.insert("report".into(), json!("gate_record"));
        m.insert("record".into(), json!(self.record));
        m.insert("counts".into(), json!(self.counts));
        Value::Object(m)
    }
}

/// Verify the gate record in `dir` as evidence for `gate` at `checkout`, against `trust`.
pub fn verify_record(
    dir: &Path,
    gate: &str,
    checkout: &str,
    trust: &Trust,
) -> Result<RecordReport, VerifyError> {
    if !dir.is_dir() {
        return Err(VerifyError::Usage(format!(
            "{}: no such record directory",
            dir.display()
        )));
    }
    let refuse = |findings: Vec<String>| {
        VerifyError::Refused(
            refusal(
                RefCode::Ref536,
                format!(
                    "the gate record does not verify offline as a runner's record of {gate} at {checkout}"
                ),
                findings,
            )
            .with_arg("<id>", gate),
        )
    };
    let bytes =
        std::fs::read(dir.join(RECORD)).map_err(|e| refuse(vec![format!("{RECORD}: {e}")]))?;
    let rec: Value = from_canonical_json(&bytes)
        .map_err(|e| refuse(vec![format!("{RECORD} is not canonical JSON: {e:?}")]))?;
    let Some(rec) = rec.as_object() else {
        return Err(refuse(vec![format!("{RECORD} is not a JSON object")]));
    };
    if let Err(e) = exact_keys(rec, &["attestation", "body"]) {
        return Err(refuse(vec![format!("{RECORD} {e}")]));
    }
    let (Some(body), Some(att)) = (rec["body"].as_object(), rec["attestation"].as_object()) else {
        return Err(refuse(vec![
            "`body` and `attestation` must be objects".into(),
        ]));
    };
    let mut f = Vec::new();
    check_body(body, gate, checkout, trust, &mut f);
    check_attestation(&rec["body"], body, att, trust, &mut f);
    check_log(dir, body, &mut f);
    if !f.is_empty() {
        return Err(refuse(f));
    }
    let counts = body["result"]["kind"] == "pass";
    Ok(RecordReport {
        record: digest(RECORD_KIND, &bytes),
        body: body.clone(),
        counts,
    })
}

fn check_body(
    body: &Map<String, Value>,
    gate: &str,
    checkout: &str,
    trust: &Trust,
    f: &mut Vec<String>,
) {
    for k in body.keys() {
        if !BODY_FIELDS.contains(&k.as_str()) {
            f.push(format!(
                "the body carries `{k}`, which no runner writes: a record names a registered command id and never \
                 supplies a command"
            ));
        }
    }
    let s = |k: &str| body.get(k).and_then(Value::as_str);
    let mut need = |k: &str, ok: bool, what: &str| {
        if !ok {
            f.push(format!("`{k}` is missing or not {what}"));
        }
    };
    need("format", s("format") == Some(RECORD_FORMAT), RECORD_FORMAT);
    need("gate", s("gate").is_some_and(is_gate_id), "a gate id");
    need(
        "milestone",
        s("milestone").is_some_and(|m| fwaste_core::gates::MILESTONES.contains(&m)),
        "a register milestone (Week 1, M0, M1, M1.5, M2, M3, M4 or standing)",
    );
    need(
        "class",
        s("class").is_some_and(|c| CLASSES.contains(&c)),
        "a gate class",
    );
    need(
        "rung",
        s("rung").is_some_and(|r| RUNGS.contains(&r)),
        "an evidence rung",
    );
    need(
        "command",
        s("command").is_some_and(is_command_id),
        "a command id",
    );
    need(
        "checkout",
        s("checkout").is_some_and(is_commit),
        "a commit id",
    );
    need(
        "toolchain",
        s("toolchain")
            .is_some_and(|t| !t.is_empty() && t.len() <= 200 && !t.chars().any(char::is_control)),
        "a toolchain id",
    );
    need(
        "closure",
        s("closure").is_some_and(is_digest),
        "a sha256 digest",
    );
    need("log", s("log").is_some_and(is_digest), "a sha256 digest");
    need(
        "at",
        s("at").is_some_and(|t| check_as_of(t).is_ok()),
        "an instant",
    );
    need(
        "runner",
        s("runner").is_some_and(is_runner_id),
        "a runner id",
    );
    let inputs = body.get("inputs").and_then(Value::as_array);
    need(
        "inputs",
        inputs.is_some_and(|a| {
            a.iter().all(|d| d.as_str().is_some_and(is_digest))
                && a.windows(2).all(|w| w[0].as_str() < w[1].as_str())
        }),
        "a sorted list of distinct sha256 digests",
    );
    need(
        "result",
        body.get("result").is_some_and(result_ok),
        "a gate result",
    );

    if let Some(g) = s("gate")
        && g != gate
    {
        f.push(format!("the record is for {g}, not {gate}"));
    }
    if let Some(c) = s("checkout")
        && c != checkout
    {
        f.push(format!("the record is for checkout {c}, not {checkout}"));
    }
    if let Some(c) = s("command")
        && !trust.commands.contains(c)
    {
        f.push(format!("command `{c}` is not registered in the trust file"));
    }
}

/// `{"kind":"pass"}`, `{"kind":"fail","detail":<text>}`, `{"kind":"pending","reason":"FWASTE-REF-nnn"}` or
/// `{"kind":"pass_self_verified"}`.
fn result_ok(v: &Value) -> bool {
    let Some(o) = v.as_object() else { return false };
    match o.get("kind").and_then(Value::as_str) {
        Some("pass" | "pass_self_verified") => o.len() == 1,
        Some("fail") => {
            o.len() == 2
                && o.get("detail")
                    .and_then(Value::as_str)
                    .is_some_and(|d| !d.is_empty())
        }
        Some("pending") => {
            o.len() == 2
                && o.get("reason").and_then(Value::as_str).is_some_and(|r| {
                    r.strip_prefix("FWASTE-REF-")
                        .is_some_and(|n| n.len() == 3 && n.bytes().all(|b| b.is_ascii_digit()))
                })
        }
        _ => false,
    }
}

fn check_attestation(
    body_value: &Value,
    body: &Map<String, Value>,
    att: &Map<String, Value>,
    trust: &Trust,
    f: &mut Vec<String>,
) {
    if let Err(e) = exact_keys(att, &["alg", "key", "sig"]) {
        f.push(format!("attestation {e}"));
        return;
    }
    if att["alg"] != ALG {
        f.push(format!("attestation `alg` is not {ALG}"));
        return;
    }
    let key = att["key"].as_str().and_then(hex_array::<32>);
    let sig = att["sig"].as_str().and_then(hex_array::<64>);
    let (Some(key), Some(sig)) = (key, sig) else {
        f.push("attestation `key` or `sig` is not lowercase hex of the right length".into());
        return;
    };
    // Authorization: the body's runner, this key, and the body's instant inside the key's interval.
    let runner = body.get("runner").and_then(Value::as_str).unwrap_or("");
    let at = body.get("at").and_then(Value::as_str).unwrap_or("");
    let theirs: Vec<&RunnerKey> = trust
        .runners
        .iter()
        .filter(|r| r.runner == runner)
        .collect();
    if theirs.is_empty() {
        f.push(format!(
            "runner `{runner}` is not authorized in the trust file: self-signed or unknown evidence"
        ));
    } else if !theirs.iter().any(|r| r.key == key) {
        f.push(format!(
            "the signing key is not one authorized for runner `{runner}`"
        ));
    } else if !theirs
        .iter()
        .any(|r| r.key == key && r.from.as_str() <= at && at < r.until.as_str())
    {
        let windows: Vec<String> = theirs
            .iter()
            .filter(|r| r.key == key)
            .map(|r| format!("[{}, {})", r.from, r.until))
            .collect();
        f.push(format!(
            "runner `{runner}`'s key is authorized over {}, which does not include {at}: stale or premature \
             authorization",
            windows.join(", ")
        ));
    }
    // The signature over the body as it stands.
    let Ok(vk) = VerifyingKey::from_bytes(&key) else {
        f.push("attestation `key` is not an Ed25519 public key".into());
        return;
    };
    match signing_message(body_value) {
        Ok(msg) => {
            if vk
                .verify_strict(&msg, &Signature::from_bytes(&sig))
                .is_err()
            {
                f.push(
                    "the signature does not verify over the body: it was altered after signing, or signed by \
                     another key"
                        .into(),
                );
            }
        }
        Err(e) => f.push(format!("the body does not encode canonically: {e}")),
    }
}

fn check_log(dir: &Path, body: &Map<String, Value>, f: &mut Vec<String>) {
    let signed = body.get("log").and_then(Value::as_str).unwrap_or("");
    match std::fs::read(dir.join(LOG)) {
        Err(e) => f.push(format!("{LOG}: {e}")),
        Ok(bytes) => {
            let d = digest(LOG_KIND, &bytes);
            if d != signed {
                f.push(format!(
                    "the log's digest is {d}, the record signs {signed}: the log is not the one the runner signed"
                ));
            }
        }
    }
}

/// The gate register's verdict on a record body (BD-008; `fwaste_core::gates`): a finding when its gate is not
/// registered, or when no register row for that gate has its class, rung and milestone. A record names no arm; those
/// three fields select it, since no two rows of one gate share all three.
pub fn register_findings(body: &Map<String, Value>) -> Vec<String> {
    let s = |k: &str| body.get(k).and_then(Value::as_str).unwrap_or("");
    let (gate, class, rung, milestone) = (s("gate"), s("class"), s("rung"), s("milestone"));
    let rows: Vec<_> = fwaste_core::gates::rows(gate).collect();
    if rows.is_empty() {
        return vec![format!(
            "{gate} is not in the gate register (registries/gates.toml)"
        )];
    }
    if rows
        .iter()
        .any(|r| (r.class, r.rung, r.milestone) == (class, rung, milestone))
    {
        return Vec::new();
    }
    let register: Vec<String> = rows
        .iter()
        .map(|r| {
            format!(
                "{}class {}, rung {}, milestone {}",
                r.arm.map(|a| format!("{a}: ")).unwrap_or_default(),
                r.class,
                r.rung,
                r.milestone
            )
        })
        .collect();
    vec![format!(
        "the record says class {class}, rung {rung}, milestone {milestone} for {gate}; the register says {}",
        register.join("; ")
    )]
}

/// [`verify_record`], then hold the record to the gate register: a record whose gate is unregistered, or whose
/// class, rung or milestone the register does not give that gate, is FWASTE-REF-536. Every operator-facing path
/// (`fwaste-verify record`, `beads audit`, `gates`) checks records this way.
pub fn verify_registered(
    dir: &Path,
    gate: &str,
    checkout: &str,
    trust: &Trust,
) -> Result<RecordReport, VerifyError> {
    let report = verify_record(dir, gate, checkout, trust)?;
    let findings = register_findings(&report.body);
    if findings.is_empty() {
        return Ok(report);
    }
    Err(VerifyError::Refused(
        refusal(
            RefCode::Ref536,
            format!("the gate record for {gate} at {checkout} disagrees with the gate register"),
            findings,
        )
        .with_arg("<id>", gate),
    ))
}

pub const GATES_VERB: &str = "verify.gates";

/// `fwaste-verify gates [--milestone <m>] [--records <dir> --trust <file>]`: the gate register, or one milestone's
/// rows (`M0` includes `Week 1`, which sits inside M0's record), and with records, which rows have a record that
/// counts. Every record under `<dir>` is checked by [`verify_registered`] at the gate and checkout it names; one that
/// does not verify is listed with why and never counts, and neither does a run of anything but the whole gate. A
/// milestone can close when one checkout has a record that counts for each of its `exit` rows (ADR-VER-02, M0's
/// acceptance in §55). `candidates` lists what each checkout still lacks. A milestone with no `exit` row (M4) closes
/// on a decision §55.2 describes, which no record here can show, so it is never `closable`.
pub fn gates_view(
    milestone: Option<&str>,
    records: Option<(&Path, &Trust)>,
) -> Result<Value, VerifyError> {
    use fwaste_core::gates::{GATES, MILESTONES};
    if let Some(m) = milestone
        && !MILESTONES.contains(&m)
    {
        return Err(VerifyError::Usage(format!(
            "--milestone takes one of {MILESTONES:?}, not {m:?}"
        )));
    }
    let in_view = |m: &str| match milestone {
        None => true,
        Some("M0") => m == "M0" || m == "Week 1",
        Some(want) => m == want,
    };
    // Every record under the directory, checked against the register; by (gate, class, rung, milestone), each with
    // its checkout.
    let mut counting: BTreeMap<(String, String, String, String), Vec<(String, String)>> =
        BTreeMap::new();
    let mut not_counting = Vec::new();
    let mut rejected = Vec::new();
    if let Some((dir, trust)) = records {
        let rd = std::fs::read_dir(dir)
            .map_err(|e| VerifyError::Usage(format!("--records {}: {e}", dir.display())))?;
        let mut dirs: Vec<_> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir()))
            .collect();
        dirs.sort();
        for d in dirs {
            let name = d
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let body = std::fs::read(d.join(RECORD))
                .ok()
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                .map(|v| v["body"].clone())
                .unwrap_or(Value::Null);
            let field = |k: &str| body[k].as_str().unwrap_or("").to_string();
            match verify_registered(&d, &field("gate"), &field("checkout"), trust) {
                Ok(r) if r.counts && field("command") == format!("gate:{}", field("gate")) => {
                    counting
                        .entry((
                            field("gate"),
                            field("class"),
                            field("rung"),
                            field("milestone"),
                        ))
                        .or_default()
                        .push((field("checkout"), r.record))
                }
                Ok(r) => not_counting.push(json!({
                    "dir": name,
                    "record": r.record,
                    "gate": field("gate"),
                    "command": field("command"),
                    "result": body["result"]["kind"],
                })),
                Err(VerifyError::Refused(r)) => {
                    rejected.push(json!({"dir": name, "why": r.cause, "findings": r.evidence}))
                }
                Err(VerifyError::Usage(why)) => rejected.push(json!({"dir": name, "why": why})),
            }
        }
    }
    let counted = |g: &fwaste_core::gates::GateDef| {
        let key = (
            g.id.to_string(),
            g.class.to_string(),
            g.rung.to_string(),
            g.milestone.to_string(),
        );
        counting.get(&key).map_or(&[][..], Vec::as_slice)
    };
    let rows: Vec<Value> = GATES
        .iter()
        .filter(|g| in_view(g.milestone))
        .map(|g| {
            json!({
                "gate": g.id,
                "arm": g.arm,
                "section": g.section,
                "class": g.class,
                "rung": g.rung,
                "milestone": g.milestone,
                "pass": g.pass,
                "fail": g.fail,
                "records": counted(g).iter().map(|(_, id)| id).collect::<Vec<_>>(),
            })
        })
        .collect();
    let exit_rows: Vec<&Value> = rows.iter().filter(|r| r["class"] == "exit").collect();
    let exit_passed = exit_rows
        .iter()
        .filter(|r| r["records"].as_array().is_some_and(|a| !a.is_empty()))
        .count();
    // Results from different checkouts are never added together.
    let owed: Vec<_> = GATES
        .iter()
        .filter(|g| milestone.is_some() && in_view(g.milestone) && g.class == "exit")
        .collect();
    let checkouts: BTreeSet<&str> = owed
        .iter()
        .flat_map(|g| counted(g))
        .map(|(checkout, _)| checkout.as_str())
        .collect();
    let candidates: Vec<(&str, Vec<&str>)> = checkouts
        .into_iter()
        .map(|c| {
            let lacks =
                |g: &&&fwaste_core::gates::GateDef| !counted(g).iter().any(|(at, _)| at == c);
            (c, owed.iter().filter(lacks).map(|g| g.id).collect())
        })
        .collect();
    Ok(json!({
        "kind": "report",
        "report": "gates",
        "milestone": milestone,
        "rows": rows.len(),
        "exit_rows": exit_rows.len(),
        "exit_rows_with_record": exit_passed,
        "records_checked": records.is_some(),
        "closable": candidates.iter().any(|(_, missing)| missing.is_empty()),
        "candidates": candidates.iter().map(|(checkout, missing)| json!({
            "checkout": checkout,
            "exit_rows_with_record": owed.len() - missing.len(),
            "missing": missing,
        })).collect::<Vec<_>>(),
        "needs_decision": milestone.filter(|_| owed.is_empty())
            .map(|m| format!("no exit gate is registered for {m}. Plan §55.2 states the decision it closes on")),
        "not_counting": not_counting,
        "rejected": rejected,
        "gates": rows,
    }))
}
