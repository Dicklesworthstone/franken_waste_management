//! GATE-CLAIM-01's schema check (BD-013; plan §8.7): every verb's `--json` result has no bare number, and every
//! claim in it carries its basis, evidence class and knowledge state. `xtask check-envelopes` runs it over envelope
//! files.
//!
//! The check reads an envelope's `result`:
//! - In a claim result (`kind` `robust`, `indeterminate`, `value` or `set`), a JSON number anywhere is a bare
//!   number. Numeric strings must be an exact quantity's `amount` or `quantum`, or a checked display of
//!   a typed value on the E124 card (see [`quote_claims`]).
//! - In any result, an exact quantity (an object with `amount` and `quantum`) sits inside a claim.
//! - A claim is an object with a `measurand` key or an `evidence` object. It carries a `basis` object stating at
//!   least one basis, an `evidence` object with a `class`, and a `knowledge` object with all five dimensions
//!   (availability, freshness, consistency, visibility, estimation).
//!
//! `report` and `job` results describe the tool's own run (files checked, a job id), not the world, so their
//! integers are not read as bare numbers. Their exact quantities still need a claim.

use crate::WireError;
use crate::envelope::Envelope;
use serde_json::Value;
use std::fmt;

mod quote;
pub use quote::quote_claims;

/// The result kinds that carry claims about the world.
pub const CLAIM_KINDS: [&str; 4] = ["robust", "indeterminate", "value", "set"];

/// The five knowledge dimensions a claim carries (review A06).
pub const KNOWLEDGE: [&str; 5] = [
    "availability",
    "freshness",
    "consistency",
    "visibility",
    "estimation",
];

/// One violation: where, and which rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// A JSON path into the result, `$` for the result itself.
    pub path: String,
    pub rule: &'static str,
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.rule)
    }
}

pub const BARE_NUMBER: &str = "bare number";
pub const EXACT_OUTSIDE_CLAIM: &str = "exact quantity outside a claim";
pub const NO_BASIS: &str = "claim without a basis";
pub const NO_EVIDENCE: &str = "claim without an evidence class";
pub const NO_KNOWLEDGE: &str = "claim without its knowledge state";

/// Check one envelope's bytes: decode it as `FMT-ENV-1` (which checks the frame) and check its result.
pub fn check_envelope(bytes: &[u8]) -> Result<Vec<Violation>, WireError> {
    let env: Envelope = Envelope::decode(bytes)?;
    Ok(env.result.as_ref().map(check_result).unwrap_or_default())
}

/// Check a result value.
pub fn check_result(result: &Value) -> Vec<Violation> {
    let claims = result
        .get("kind")
        .and_then(Value::as_str)
        .is_some_and(|k| CLAIM_KINDS.contains(&k));
    let mut out = Vec::new();
    let resolved;
    let result = if result["card"] == quote::CARD || result.get("quantity_claims").is_some() {
        match quote::resolve(result) {
            Ok(view) => {
                resolved = view;
                &resolved
            }
            Err(_) => {
                out.push(Violation {
                    path: "$.quantity_claims".to_owned(),
                    rule: "quote display without matching quantity claims",
                });
                result
            }
        }
    } else {
        result
    };
    walk(result, "$".to_string(), claims, false, false, &mut out);
    out
}

/// Only the published FMT-ENV-1 schema describes fields such as `evidence` and `no_claim`.
/// A dialect or an identifier supplied by the input alone cannot exempt an arbitrary subtree.
pub fn is_envelope_schema(value: &Value) -> bool {
    static SCHEMA: std::sync::LazyLock<Value> =
        std::sync::LazyLock::new(crate::schema::envelope_schema);
    value.get("$schema").is_some() && value == &*SCHEMA
}

fn is_claim(o: &serde_json::Map<String, Value>) -> bool {
    o.contains_key("measurand") || o.get("evidence").is_some_and(Value::is_object)
}

fn is_exact(o: &serde_json::Map<String, Value>) -> bool {
    o.contains_key("amount") && o.contains_key("quantum")
}

fn numeric(s: &str) -> bool {
    let digits = s.strip_prefix('-').unwrap_or(s);
    let mut parts = digits.splitn(2, '.');
    let whole = parts.next().unwrap_or("");
    let frac = parts.next();
    !whole.is_empty()
        && whole.bytes().all(|b| b.is_ascii_digit())
        && frac.is_none_or(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))
}

fn walk(
    v: &Value,
    path: String,
    claims: bool,
    in_claim: bool,
    exact_field: bool,
    out: &mut Vec<Violation>,
) {
    match v {
        Value::Number(_) if claims => out.push(Violation {
            path,
            rule: BARE_NUMBER,
        }),
        Value::String(s) if claims && !exact_field && numeric(s) => out.push(Violation {
            path,
            rule: BARE_NUMBER,
        }),
        Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                walk(x, format!("{path}[{i}]"), claims, in_claim, false, out);
            }
        }
        Value::Object(o) => {
            // A draft 2020-12 JSON Schema embedded inside a `report` / `job` envelope (such as `robot-docs schema`)
            // describes wire types (e.g. WireRefusal's `evidence` array property), not domain claims. Claim results
            // (`claims == true`) never skip `$schema` objects.
            if !claims && is_envelope_schema(v) {
                return;
            }
            let claim = is_claim(o);
            if claim {
                check_claim(o, &path, out);
            }
            let exact = is_exact(o);
            if exact && !in_claim && !claim {
                out.push(Violation {
                    path: path.clone(),
                    rule: EXACT_OUTSIDE_CLAIM,
                });
            }
            for (k, x) in o {
                let field = exact && (k == "amount" || k == "quantum");
                walk(
                    x,
                    format!("{path}.{k}"),
                    claims,
                    in_claim || claim,
                    field,
                    out,
                );
            }
        }
        _ => {}
    }
}

fn check_claim(o: &serde_json::Map<String, Value>, path: &str, out: &mut Vec<Violation>) {
    let basis_ok = o
        .get("basis")
        .and_then(Value::as_object)
        .is_some_and(|b| b.values().any(|x| !x.is_null()));
    let evidence_ok = o
        .get("evidence")
        .and_then(|e| e.get("class"))
        .and_then(Value::as_str)
        .is_some_and(|c| !c.is_empty());
    let knowledge_ok = o
        .get("knowledge")
        .and_then(Value::as_object)
        .is_some_and(|k| {
            KNOWLEDGE
                .iter()
                .all(|d| k.get(*d).is_some_and(|x| !x.is_null()))
        });
    for (ok, rule) in [
        (basis_ok, NO_BASIS),
        (evidence_ok, NO_EVIDENCE),
        (knowledge_ok, NO_KNOWLEDGE),
    ] {
        if !ok {
            out.push(Violation {
                path: path.to_string(),
                rule,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn exact(a: &str) -> Value {
        json!({"amount": a, "quantum": "0.1", "unit": "t", "basis": "as_received"})
    }

    fn claim() -> Value {
        json!({
            "measurand": {"id": "ticket.net_mass", "family": "world", "operator": "scale-ticket"},
            "value": {"kind": "point", "value": exact("412.5")},
            "evidence": {"class": "measured", "instrument": "certified_scale"},
            "knowledge": {"availability": {"state": "observed"}, "freshness": {"state": "current"},
                          "consistency": {"state": "consistent"}, "visibility": {"state": "visible"},
                          "estimation": "known"},
            "basis": {"mass": "as_received", "volume": null, "energy": null, "price": null, "acct": null,
                      "year": null}
        })
    }

    fn rules(v: &Value) -> Vec<&'static str> {
        check_result(v).into_iter().map(|x| x.rule).collect()
    }

    #[test]
    fn a_claim_result_passes_and_each_planted_violation_is_named() {
        let good = json!({"kind": "value", "claim": claim()});
        assert_eq!(rules(&good), Vec::<&str>::new());

        let mut bare = good.clone();
        bare["claim"]["tons"] = json!(412);
        assert_eq!(rules(&bare), [BARE_NUMBER]);
        let mut string_number = good.clone();
        string_number["claim"]["tons"] = json!("412.5");
        assert_eq!(rules(&string_number), [BARE_NUMBER]);
        let mut negative = good.clone();
        negative["claim"]["delta"] = json!("-3");
        assert_eq!(rules(&negative), [BARE_NUMBER]);

        for (key, rule) in [
            ("basis", NO_BASIS),
            ("evidence", NO_EVIDENCE),
            ("knowledge", NO_KNOWLEDGE),
        ] {
            let mut v = good.clone();
            v["claim"].as_object_mut().unwrap().remove(key);
            let found = rules(&v);
            assert!(found.contains(&rule), "{key}: {found:?}");
        }
        let mut empty_basis = good.clone();
        empty_basis["claim"]["basis"] = json!({"mass": null, "year": null});
        assert_eq!(rules(&empty_basis), [NO_BASIS]);
        let mut partial = good.clone();
        partial["claim"]["knowledge"]
            .as_object_mut()
            .unwrap()
            .remove("visibility");
        assert_eq!(rules(&partial), [NO_KNOWLEDGE]);

        // An exact quantity outside any claim, in a claim result and in a report.
        let orphan = json!({"kind": "value", "price": exact("55.4")});
        assert_eq!(rules(&orphan), [EXACT_OUTSIDE_CLAIM]);
        let report = json!({"kind": "report", "files": 17, "price": exact("55.4")});
        assert_eq!(rules(&report), [EXACT_OUTSIDE_CLAIM]);
    }

    #[test]
    fn report_integers_ids_dates_and_exact_fields_are_not_bare_numbers() {
        assert!(rules(&json!({"kind": "report", "files": 17, "head": "sha256-01"})).is_empty());
        assert!(rules(&json!({"kind": "job", "id": "job-7"})).is_empty());
        let mut c = claim();
        c["valid_from"] = json!("2026-03-01");
        c["as_of"] = json!("2026-03-02T08:00:00Z");
        c["id"] = json!("c-1");
        assert!(rules(&json!({"kind": "set", "members": [c]})).is_empty());
        for s in ["1", "-0.5", "412.5", "007"] {
            assert!(numeric(s), "{s}");
        }
        for s in [
            "",
            "-",
            "1.",
            ".5",
            "1e3",
            "2026-03-01",
            "c-1",
            "v2",
            "1,200",
        ] {
            assert!(!numeric(s), "{s}");
        }
    }

    #[test]
    fn json_schema_in_report_is_not_misread_as_claim_but_claim_results_cannot_bypass() {
        let report_with_schema = json!({
            "kind": "report",
            "envelope": crate::schema::envelope_schema(),
        });
        assert_eq!(check_result(&report_with_schema), Vec::new());
        for kind in ["report", "job"] {
            let mut fake = crate::schema::envelope_schema();
            fake["extra"] = json!({"measurand":"unbacked"});
            let violations = check_result(&json!({"kind":kind,"nested":[fake]}));
            for rule in [NO_BASIS, NO_EVIDENCE, NO_KNOWLEDGE] {
                assert!(
                    violations
                        .iter()
                        .any(|v| v.rule == rule && v.path == "$.nested[0].extra")
                );
            }
            let hidden = json!({"kind":kind,"$schema":crate::schema::DIALECT,"mass":exact("2.5")});
            assert_eq!(rules(&hidden), [EXACT_OUTSIDE_CLAIM]);
        }

        // A spoofed `$schema` inside a claim result (`kind: "value"`) MUST NOT bypass bare-number or claim checks.
        let spoofed = json!({
            "kind": "value",
            "$schema": crate::schema::DIALECT,
            "bare": 42,
        });
        assert_eq!(rules(&spoofed), [BARE_NUMBER]);
    }
}
