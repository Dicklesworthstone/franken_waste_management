//! `FMT-ENV-1`, the one envelope every verb returns (ADR-SURF-02 items 9–12; §44.4).
//!
//! Every key is always present: absent values are `null` or `[]`, so a consumer never infers from omission. The
//! envelope is checked on the way out ([`Envelope::to_canonical_bytes`]) and on the way in ([`Envelope::decode`]):
//! - `fmt` is `"FMT-ENV-1"`, and `ok` is true exactly when `exit` is 0;
//! - a successful envelope carries no refusal; an envelope refused by rule (exit 3) carries at least one;
//! - `result.kind`, when there is a result, is one of `robust`, `indeterminate`, `value`, `set`, `report` or `job`;
//! - next actions are typed (`cmd` with a resolved `fwaste` argv, or `human` with none; ADR-SURF-02 item 12);
//! - receipts are CAS references (`cas:<digest>`), and `as_of` is UTC to the second;
//! - `no_claim` carries the eight flags, each the literal `false` (ADR-CORE-10).
//!
//! `next_action.cost` (§44.5, a `Claim<MoneyRange>`) joins when `fwaste-core` defines claims; until then a cost is
//! an unknown field and is rejected.

use crate::canonical::{self, to_canonical_value};
use crate::noclaim::NoClaimFlags;
use crate::{WireError, WireErrorKind};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;
use unicode_normalization::is_nfc;

/// The format id `FMT-ENV-1`, as a type that serializes to it and decodes only from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FmtEnv1;

impl FmtEnv1 {
    pub const ID: &'static str = "FMT-ENV-1";
}

impl Serialize for FmtEnv1 {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(FmtEnv1::ID)
    }
}

impl<'de> Deserialize<'de> for FmtEnv1 {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<FmtEnv1, D::Error> {
        let s = String::deserialize(d)?;
        if s == FmtEnv1::ID {
            Ok(FmtEnv1)
        } else {
            Err(serde::de::Error::custom(format!(
                "fmt {s:?} is not {}",
                FmtEnv1::ID
            )))
        }
    }
}

/// Process exit codes (§12): 0 ok, 2 usage, 3 refused by rule, 4 evidence insufficient, 5 missing input or
/// snapshot, 6 infeasible, 7 not authorized, 8 verification failure, 9 outcome unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExitCode {
    Ok,
    Usage,
    Refused,
    EvidenceInsufficient,
    MissingInput,
    Infeasible,
    NotAuthorized,
    VerificationFailure,
    OutcomeUnknown,
}

impl ExitCode {
    pub const ALL: [ExitCode; 9] = [
        ExitCode::Ok,
        ExitCode::Usage,
        ExitCode::Refused,
        ExitCode::EvidenceInsufficient,
        ExitCode::MissingInput,
        ExitCode::Infeasible,
        ExitCode::NotAuthorized,
        ExitCode::VerificationFailure,
        ExitCode::OutcomeUnknown,
    ];

    pub fn code(self) -> u8 {
        match self {
            ExitCode::Ok => 0,
            ExitCode::Usage => 2,
            ExitCode::Refused => 3,
            ExitCode::EvidenceInsufficient => 4,
            ExitCode::MissingInput => 5,
            ExitCode::Infeasible => 6,
            ExitCode::NotAuthorized => 7,
            ExitCode::VerificationFailure => 8,
            ExitCode::OutcomeUnknown => 9,
        }
    }

    pub fn from_code(code: u8) -> Option<ExitCode> {
        ExitCode::ALL.into_iter().find(|e| e.code() == code)
    }
}

impl Serialize for ExitCode {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u8(self.code())
    }
}

impl<'de> Deserialize<'de> for ExitCode {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<ExitCode, D::Error> {
        let c = u8::deserialize(d)?;
        ExitCode::from_code(c).ok_or_else(|| {
            serde::de::Error::custom(format!("exit code {c} is not one of 0, 2..=9"))
        })
    }
}

/// The world a verb ran in (§8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum World {
    Sim,
    Replay,
    Shadow,
    Reality,
}

impl World {
    pub const ALL: [World; 4] = [World::Sim, World::Replay, World::Shadow, World::Reality];
}

/// The determinism class a result was produced under (§13).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Determinism {
    Bitwise,
    FloatProfile {
        isa: String,
        toolchain: String,
    },
    /// `seed` is a canonical decimal string: a u64 seed may exceed what a JSON number carries.
    Statistical {
        seed: String,
        tol: String,
    },
}

/// The kinds a result may have (§44.4; `job` from ADR-SURF-02 item 10, for verbs that can run past 30 s).
pub const RESULT_KINDS: [&str; 6] = ["robust", "indeterminate", "value", "set", "report", "job"];

/// A next action's kind (ADR-SURF-02 item 12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NextActionKind {
    Cmd,
    Human,
}

/// The programs a `cmd` next action may run: the CLI, the offline verifier and the gate runner (the plan's refusal
/// catalog, Appendix I, names all three).
pub const NEXT_ACTION_PROGRAMS: [&str; 3] = ["fwaste", "fwaste-verify", "fwaste-gaterun"];

/// A typed next action: a resolved argv of one of [`NEXT_ACTION_PROGRAMS`], or a step only a human can take.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NextAction {
    pub kind: NextActionKind,
    pub argv: Vec<String>,
    pub why: String,
}

impl NextAction {
    pub fn cmd(argv: &[&str], why: &str) -> NextAction {
        NextAction {
            kind: NextActionKind::Cmd,
            argv: argv.iter().map(|a| a.to_string()).collect(),
            why: why.into(),
        }
    }

    pub fn human(why: &str) -> NextAction {
        NextAction {
            kind: NextActionKind::Human,
            argv: Vec::new(),
            why: why.into(),
        }
    }

    pub fn check(&self) -> Result<(), WireError> {
        if self.why.trim().is_empty() {
            return Err(WireError::invalid("a next action says why"));
        }
        // Callers check proposed actions before offering them. Reject an
        // unrepresentable argv here, while a human instruction can replace it.
        if !is_nfc(&self.why) || self.argv.iter().any(|arg| !is_nfc(arg)) {
            return Err(WireError::invalid(
                "next action text must be in Unicode NFC",
            ));
        }
        match self.kind {
            NextActionKind::Human if !self.argv.is_empty() => {
                Err(WireError::invalid("a human next action has no argv"))
            }
            NextActionKind::Cmd
                if !self
                    .argv
                    .first()
                    .is_some_and(|p| NEXT_ACTION_PROGRAMS.contains(&p.as_str())) =>
            {
                Err(WireError::invalid(format!(
                    "a cmd next action runs one of {NEXT_ACTION_PROGRAMS:?}, not {:?}",
                    self.argv
                )))
            }
            NextActionKind::Cmd => match self.argv.iter().find(|a| unresolved(a)) {
                Some(a) => Err(WireError::invalid(format!(
                    "argument {a:?} is an unresolved placeholder"
                ))),
                None => Ok(()),
            },
            NextActionKind::Human => Ok(()),
        }
    }
}

fn unresolved(arg: &str) -> bool {
    arg.find('<').is_some_and(|i| arg[i + 1..].contains('>'))
}

/// A refusal as it crosses the wire (the typed `Refusal` with its registries lives in `fwaste-core`, §12.3).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireRefusal {
    /// `FWASTE-REF-nnn`.
    pub code: String,
    pub exit: ExitCode,
    pub cause: String,
    pub evidence: Vec<String>,
    pub next: NextAction,
    pub retry: String,
}

impl WireRefusal {
    pub fn check(&self) -> Result<(), WireError> {
        let digits = self.code.strip_prefix("FWASTE-REF-").unwrap_or("");
        if digits.len() != 3 || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err(WireError::invalid(format!(
                "refusal code {:?} is not FWASTE-REF-nnn",
                self.code
            )));
        }
        if self.exit == ExitCode::Ok {
            return Err(WireError::invalid(format!(
                "refusal {} has exit 0",
                self.code
            )));
        }
        if self.cause.trim().is_empty() || self.retry.trim().is_empty() {
            return Err(WireError::invalid(format!(
                "refusal {} needs a cause and a retry class",
                self.code
            )));
        }
        self.next.check()
    }
}

/// The `FMT-ENV-1` envelope. `R` is the verb's result type; decode with `R = serde_json::Value` when it is unknown.
/// Optional members are still required keys (`null` when absent).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, bound(deserialize = "R: Deserialize<'de>"))]
pub struct Envelope<R = Value> {
    pub fmt: FmtEnv1,
    pub ok: bool,
    pub exit: ExitCode,
    pub verb: String,
    pub world: World,
    #[serde(deserialize_with = "present")]
    pub mandate: Option<String>,
    #[serde(deserialize_with = "present")]
    pub principal: Option<String>,
    #[serde(deserialize_with = "present")]
    pub plan_digest: Option<String>,
    pub as_of: String,
    pub determinism: Determinism,
    #[serde(deserialize_with = "present")]
    pub result: Option<R>,
    pub refusals: Vec<WireRefusal>,
    pub next_actions: Vec<NextAction>,
    pub receipts: Vec<String>,
    pub no_claim: NoClaimFlags,
}

impl<R: Serialize> Envelope<R> {
    /// Check the envelope's invariants (module documentation).
    pub fn check(&self) -> Result<(), WireError> {
        if self.ok != (self.exit == ExitCode::Ok) {
            return Err(WireError::invalid(format!(
                "ok is {} but exit is {}",
                self.ok,
                self.exit.code()
            )));
        }
        if self.ok && !self.refusals.is_empty() {
            return Err(WireError::invalid(
                "a successful envelope carries no refusal",
            ));
        }
        if self.exit == ExitCode::Refused && self.refusals.is_empty() {
            return Err(WireError::invalid(
                "exit 3 (refused by rule) names the refusal",
            ));
        }
        let verb_ok = !self.verb.is_empty()
            && self.verb.split('.').all(|part| {
                part.starts_with(|c: char| c.is_ascii_lowercase())
                    && part
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            });
        if !verb_ok {
            return Err(WireError::invalid(format!(
                "verb {:?} is not a dotted lowercase id",
                self.verb
            )));
        }
        check_as_of(&self.as_of)?;
        for r in &self.refusals {
            r.check()?;
        }
        for n in &self.next_actions {
            n.check()?;
        }
        if let Some(bad) = self
            .receipts
            .iter()
            .find(|r| r.strip_prefix("cas:").is_none_or(str::is_empty))
        {
            return Err(WireError::invalid(format!(
                "receipt {bad:?} is not a cas: reference"
            )));
        }
        if let Some(result) = &self.result {
            let v = to_canonical_value(result)?;
            match v.get("kind").and_then(Value::as_str) {
                Some(k) if RESULT_KINDS.contains(&k) => {}
                other => {
                    return Err(WireError::invalid(format!(
                        "result.kind {other:?} is not one of {RESULT_KINDS:?}"
                    )));
                }
            }
        }
        Ok(())
    }

    /// Check, then encode canonically.
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, WireError> {
        self.check()?;
        canonical::to_canonical_bytes(self)
    }
}

impl<R: Serialize + DeserializeOwned> Envelope<R> {
    /// Decode strictly (canonical rules, unknown fields rejected), then check.
    pub fn decode(bytes: &[u8]) -> Result<Envelope<R>, WireError> {
        let env: Envelope<R> = canonical::from_strict_json(bytes)?;
        env.check()?;
        Ok(env)
    }
}

/// An optional member whose key must be present: with `deserialize_with`, serde reports a missing key instead of
/// reading it as `None`.
fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}

/// `as_of` is `YYYY-MM-DDTHH:MM:SSZ`, a real calendar instant in UTC.
pub fn check_as_of(s: &str) -> Result<(), WireError> {
    let bad = || {
        WireError::new(
            WireErrorKind::Invalid,
            format!("as_of {s:?} is not YYYY-MM-DDTHH:MM:SSZ"),
        )
    };
    let b = s.as_bytes();
    let shape = b.len() == 20
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b'T',
            13 | 16 => *c == b':',
            19 => *c == b'Z',
            _ => c.is_ascii_digit(),
        });
    if !shape {
        return Err(bad());
    }
    let n = |r: std::ops::Range<usize>| s[r].parse::<u32>().unwrap_or(u32::MAX);
    let (y, mo, d, h, mi, se) = (n(0..4), n(5..7), n(8..10), n(11..13), n(14..16), n(17..19));
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match mo {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return Err(bad()),
    };
    if d == 0 || d > days || h > 23 || mi > 59 || se > 59 {
        return Err(bad());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_next_action_must_be_representable_as_written() {
        let bad = "cafe\u{301}";
        assert!(NextAction::human(bad).check().is_err());
        assert!(
            NextAction::cmd(&["fwaste", "--mandate", bad], "retry")
                .check()
                .is_err()
        );
        assert!(
            NextAction::cmd(&["fwaste", "--mandate", "café"], "retry")
                .check()
                .is_ok()
        );
    }

    #[test]
    fn a_cmd_next_action_may_run_the_cli_the_verifier_or_the_gate_runner_only() {
        for p in NEXT_ACTION_PROGRAMS {
            NextAction::cmd(&[p, "status"], "why").check().unwrap();
        }
        for p in ["rm", "fwaste-foo", "sh", ""] {
            assert!(
                NextAction::cmd(&[p, "status"], "why").check().is_err(),
                "{p:?} was accepted"
            );
        }
        assert!(NextAction::cmd(&[], "why").check().is_err());
        assert!(
            NextAction::cmd(&["fwaste-verify", "census", "<manifest>"], "why")
                .check()
                .is_err(),
            "placeholders are still refused"
        );
    }
}
