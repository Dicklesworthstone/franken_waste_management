//! JSON Schemas (draft 2020-12) for what crosses the wire, and a validator for the keywords they use (BD-030; plan
//! §44.4, ADR-SURF-01).
//!
//! - [`envelope_schema`] is `FMT-ENV-1`. It is built from the constants the envelope's own checks use
//!   ([`ExitCode::ALL`], [`World::ALL`], [`RESULT_KINDS`], [`NEXT_ACTION_PROGRAMS`] and the no-claim
//!   [`FLAG_NAMES`]), and it pins each `no_claim` member with `const: false` (§44.4).
//! - [`validate`] checks a value against a schema written with the keywords below. It fails closed on any other
//!   keyword, so a schema can never assert something this validator silently skips.
//!
//! Asserted keywords: `type`, `const`, `enum`, `properties`, `required`, `additionalProperties`, `prefixItems`,
//! `items`, `minItems`, `maxItems`, `minLength`, `maxLength`, `oneOf` and `$ref` (to `#/$defs/<name>` only).
//! Annotations, which assert nothing: `$schema`, `$id`, `$defs`, `$comment`, `title`, `description`, `format`,
//! `examples` and every `x-` keyword.
//!
//! The schema states the envelope's shape. The rules that tie fields together (`ok` exactly when `exit` is 0, a
//! refusal on exit 3, no unresolved placeholder in a command, `as_of` a real instant, receipts that are `cas:`
//! references) are [`crate::envelope::Envelope::check`]'s, which every envelope passes on its way out.

use crate::envelope::{ExitCode, NEXT_ACTION_PROGRAMS, RESULT_KINDS, World};
use crate::noclaim::FLAG_NAMES;
use serde_json::{Map, Value, json};

/// The JSON Schema dialect every schema here is written in.
pub const DIALECT: &str = "https://json-schema.org/draft/2020-12/schema";

const ASSERTED: [&str; 14] = [
    "type",
    "const",
    "enum",
    "properties",
    "required",
    "additionalProperties",
    "prefixItems",
    "items",
    "minItems",
    "maxItems",
    "minLength",
    "maxLength",
    "oneOf",
    "$ref",
];

const ANNOTATIONS: [&str; 8] = [
    "$schema",
    "$id",
    "$defs",
    "$comment",
    "title",
    "description",
    "format",
    "examples",
];

/// The keys of an `FMT-ENV-1` envelope, in the order the plan's example shows them (§44.4).
pub const ENVELOPE_KEYS: [&str; 15] = [
    "fmt",
    "ok",
    "exit",
    "verb",
    "world",
    "mandate",
    "principal",
    "plan_digest",
    "as_of",
    "determinism",
    "result",
    "refusals",
    "next_actions",
    "receipts",
    "no_claim",
];

fn closed(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

/// The JSON Schema of `FMT-ENV-1`.
pub fn envelope_schema() -> Value {
    let exits: Vec<u8> = ExitCode::ALL.iter().map(|e| e.code()).collect();
    let refusal_exits: Vec<u8> = exits.iter().copied().filter(|c| *c != 0).collect();
    let worlds: Vec<Value> = World::ALL
        .iter()
        .map(|w| serde_json::to_value(w).expect("a world serializes"))
        .collect();
    let no_claim: Map<String, Value> = FLAG_NAMES
        .iter()
        .map(|n| (n.to_string(), json!({"const": false})))
        .collect();
    let text = json!({"type": "string", "minLength": 1});
    let nullable = json!({"type": ["string", "null"]});
    let float_profile = closed(
        json!({"float_profile": closed(
            json!({"isa": {"type": "string"}, "toolchain": {"type": "string"}}),
            &["isa", "toolchain"],
        )}),
        &["float_profile"],
    );
    let statistical = closed(
        json!({"statistical": closed(
            json!({
                "seed": {"type": "string", "description": "a canonical decimal string (a u64 seed can exceed a JSON number)"},
                "tol": {"type": "string"},
            }),
            &["seed", "tol"],
        )}),
        &["statistical"],
    );
    let cmd = closed(
        json!({
            "kind": {"const": "cmd"},
            "argv": {
                "type": "array",
                "prefixItems": [{"enum": NEXT_ACTION_PROGRAMS}],
                "items": {"type": "string"},
                "minItems": 1,
                "description": "a resolved argv: no <placeholder> is left in it",
            },
            "why": text,
        }),
        &["kind", "argv", "why"],
    );
    let human = closed(
        json!({
            "kind": {"const": "human"},
            "argv": {"type": "array", "maxItems": 0},
            "why": text,
        }),
        &["kind", "argv", "why"],
    );
    let refusal = closed(
        json!({
            "code": {"type": "string", "minLength": 14, "maxLength": 14, "description": "FWASTE-REF-nnn"},
            "exit": {"enum": refusal_exits},
            "cause": text,
            "evidence": {"type": "array", "items": {"type": "string"}},
            "next": {"$ref": "#/$defs/next_action"},
            "retry": text,
        }),
        &["code", "exit", "cause", "evidence", "next", "retry"],
    );
    let properties = json!({
        "fmt": {"const": "FMT-ENV-1"},
        "ok": {"type": "boolean", "description": "true exactly when exit is 0"},
        "exit": {"enum": exits, "description": "the process exit: 0 ok, 2 usage, 3 refused by rule, 4 evidence insufficient, 5 missing input, 6 infeasible, 7 not authorized, 8 verification failure, 9 outcome unknown"},
        "verb": {"type": "string", "minLength": 1, "description": "the verb's dotted id"},
        "world": {"enum": worlds},
        "mandate": nullable,
        "principal": nullable,
        "plan_digest": nullable,
        "as_of": {"type": "string", "format": "date-time", "description": "UTC to the second: YYYY-MM-DDTHH:MM:SSZ"},
        "determinism": {"oneOf": [{"const": "bitwise"}, float_profile, statistical]},
        "result": {"oneOf": [
            {"type": "null"},
            {"type": "object", "properties": {"kind": {"enum": RESULT_KINDS}}, "required": ["kind"]},
        ]},
        "refusals": {"type": "array", "items": {"$ref": "#/$defs/refusal"}},
        "next_actions": {"type": "array", "items": {"$ref": "#/$defs/next_action"}},
        "receipts": {"type": "array", "items": {"type": "string", "minLength": 5, "description": "cas:<digest>"}},
        "no_claim": {
            "type": "object",
            "properties": no_claim,
            "required": FLAG_NAMES,
            "additionalProperties": false,
        },
    });
    let mut schema = closed(properties, &ENVELOPE_KEYS);
    let o = schema.as_object_mut().expect("an object schema");
    o.insert("$schema".into(), json!(DIALECT));
    o.insert("$id".into(), json!("fwaste:schema/FMT-ENV-1"));
    o.insert("title".into(), json!("FMT-ENV-1"));
    o.insert(
        "description".into(),
        json!(
            "The one envelope every fwaste verb returns (plan §44.4). Every key is always present."
        ),
    );
    o.insert(
        "$defs".into(),
        json!({"next_action": {"oneOf": [cmd, human]}, "refusal": refusal}),
    );
    schema
}

/// Check `value` against `schema`. Returns every violation, each as `<json path>: <rule>`; a keyword this module
/// does not assert is a violation too.
pub fn validate(schema: &Value, value: &Value) -> Vec<String> {
    let mut out = Vec::new();
    walk(schema, schema, value, "$", &mut out);
    out
}

fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(n) if n.is_i64() || n.is_u64() => "integer",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn is_type(v: &Value, t: &str) -> bool {
    let found = type_name(v);
    found == t || (t == "number" && found == "integer")
}

fn walk(root: &Value, schema: &Value, v: &Value, at: &str, out: &mut Vec<String>) {
    let Some(s) = schema.as_object() else {
        out.push(format!("{at}: the schema is not an object"));
        return;
    };
    for (k, sub) in s {
        if k.starts_with("x-") || ANNOTATIONS.contains(&k.as_str()) {
            continue;
        }
        if !ASSERTED.contains(&k.as_str()) {
            out.push(format!(
                "{at}: schema keyword {k:?} is not one this validator asserts"
            ));
            continue;
        }
        keyword(root, s, k, sub, v, at, out);
    }
}

fn bad_schema(at: &str, k: &str, out: &mut Vec<String>) {
    out.push(format!("{at}: the schema's {k:?} is malformed"));
}

fn keyword(
    root: &Value,
    s: &Map<String, Value>,
    k: &str,
    sub: &Value,
    v: &Value,
    at: &str,
    out: &mut Vec<String>,
) {
    let count = |n: &Value| n.as_u64().and_then(|n| usize::try_from(n).ok());
    match k {
        "type" => {
            let types: Vec<&str> = match sub {
                Value::String(t) => vec![t.as_str()],
                Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
                _ => return bad_schema(at, k, out),
            };
            if !types.iter().any(|t| is_type(v, t)) {
                out.push(format!(
                    "{at}: expected {}, found {}",
                    types.join(" or "),
                    type_name(v)
                ));
            }
        }
        "const" if v != sub => out.push(format!("{at}: must be {sub}, found {v}")),
        "const" => {}
        "enum" => match sub.as_array() {
            Some(a) if a.contains(v) => {}
            Some(a) => out.push(format!(
                "{at}: {v} is not one of {}",
                Value::Array(a.clone())
            )),
            None => bad_schema(at, k, out),
        },
        "properties" => {
            let Some(props) = sub.as_object() else {
                return bad_schema(at, k, out);
            };
            if let Some(obj) = v.as_object() {
                for (name, ps) in props {
                    if let Some(x) = obj.get(name) {
                        walk(root, ps, x, &format!("{at}.{name}"), out);
                    }
                }
            }
        }
        "required" => {
            let Some(names) = sub.as_array() else {
                return bad_schema(at, k, out);
            };
            if let Some(obj) = v.as_object() {
                for name in names {
                    match name.as_str() {
                        Some(n) if !obj.contains_key(n) => {
                            out.push(format!("{at}: {n:?} is required"))
                        }
                        Some(_) => {}
                        None => bad_schema(at, k, out),
                    }
                }
            }
        }
        "additionalProperties" => {
            let Some(obj) = v.as_object() else { return };
            let declared = s.get("properties").and_then(Value::as_object);
            for (name, x) in obj {
                if declared.is_some_and(|p| p.contains_key(name)) {
                    continue;
                }
                match sub {
                    Value::Bool(false) => {
                        out.push(format!("{at}: {name:?} is not a declared property"))
                    }
                    Value::Bool(true) => {}
                    other => walk(root, other, x, &format!("{at}.{name}"), out),
                }
            }
        }
        "prefixItems" => {
            let Some(schemas) = sub.as_array() else {
                return bad_schema(at, k, out);
            };
            if let Some(items) = v.as_array() {
                for (i, (ps, x)) in schemas.iter().zip(items).enumerate() {
                    walk(root, ps, x, &format!("{at}[{i}]"), out);
                }
            }
        }
        "items" => {
            let skip = s
                .get("prefixItems")
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            if let Some(items) = v.as_array() {
                for (i, x) in items.iter().enumerate().skip(skip) {
                    walk(root, sub, x, &format!("{at}[{i}]"), out);
                }
            }
        }
        "minItems" | "maxItems" => {
            let Some(n) = count(sub) else {
                return bad_schema(at, k, out);
            };
            if let Some(items) = v.as_array() {
                let short = k == "minItems" && items.len() < n;
                if short || (k == "maxItems" && items.len() > n) {
                    out.push(format!("{at}: {} items breaks {k} {n}", items.len()));
                }
            }
        }
        "minLength" | "maxLength" => {
            let Some(n) = count(sub) else {
                return bad_schema(at, k, out);
            };
            if let Some(text) = v.as_str() {
                let len = text.chars().count();
                if (k == "minLength" && len < n) || (k == "maxLength" && len > n) {
                    out.push(format!("{at}: length {len} breaks {k} {n}"));
                }
            }
        }
        "oneOf" => {
            let Some(branches) = sub.as_array() else {
                return bad_schema(at, k, out);
            };
            let results: Vec<Vec<String>> = branches
                .iter()
                .map(|b| {
                    let mut e = Vec::new();
                    walk(root, b, v, at, &mut e);
                    e
                })
                .collect();
            match results.iter().filter(|e| e.is_empty()).count() {
                1 => {}
                0 => out.push(format!(
                    "{at}: matches none of {} oneOf branches ({})",
                    branches.len(),
                    results
                        .iter()
                        .map(|e| e.join(", "))
                        .collect::<Vec<_>>()
                        .join(" | ")
                )),
                n => out.push(format!("{at}: matches {n} oneOf branches, not exactly one")),
            }
        }
        "$ref" => {
            let target = sub
                .as_str()
                .and_then(|r| r.strip_prefix("#/$defs/"))
                .and_then(|name| root.get("$defs")?.get(name));
            match target {
                Some(t) => walk(root, t, v, at, out),
                None => out.push(format!(
                    "{at}: $ref {sub} does not resolve to #/$defs/<name>"
                )),
            }
        }
        _ => unreachable!("{k} is asserted"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::envelope::{Determinism, Envelope, FmtEnv1, NextAction, WireRefusal};
    use crate::noclaim::NoClaimFlags;

    fn base() -> Envelope {
        Envelope {
            fmt: FmtEnv1,
            ok: true,
            exit: ExitCode::Ok,
            verb: "robot-docs.schema".into(),
            world: World::Sim,
            mandate: None,
            principal: None,
            plan_digest: None,
            as_of: "2026-12-03T00:00:00Z".into(),
            determinism: Determinism::Bitwise,
            result: Some(json!({"kind": "report", "n": "1"})),
            refusals: Vec::new(),
            next_actions: vec![NextAction::cmd(&["fwaste", "robot-docs"], "the index")],
            receipts: vec!["cas:abc".into()],
            no_claim: NoClaimFlags::NONE,
        }
    }

    fn refused() -> Envelope {
        let mut e = base();
        e.ok = false;
        e.exit = ExitCode::Refused;
        e.result = None;
        e.refusals.push(WireRefusal {
            code: "FWASTE-REF-808".into(),
            exit: ExitCode::Refused,
            cause: "no determination".into(),
            evidence: vec!["profile prof-1".into()],
            next: NextAction::human("file a determination"),
            retry: "after_input".into(),
        });
        e.determinism = Determinism::FloatProfile {
            isa: "x86_64".into(),
            toolchain: "1.95".into(),
        };
        e
    }

    fn value(e: &Envelope) -> Value {
        e.check().expect("the sample envelope passes its own check");
        serde_json::to_value(e).unwrap()
    }

    #[test]
    fn the_schema_names_every_key_an_envelope_serializes_and_requires_all_of_them() {
        let s = envelope_schema();
        let props: Vec<&String> = s["properties"].as_object().unwrap().keys().collect();
        let sample = value(&base());
        let keys: Vec<&String> = sample.as_object().unwrap().keys().collect();
        assert_eq!(props, keys);
        let mut required: Vec<&str> = s["required"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| k.as_str().unwrap())
            .collect();
        required.sort_unstable();
        let mut all = ENVELOPE_KEYS.to_vec();
        all.sort_unstable();
        assert_eq!(required, all);
        assert_eq!(
            s["properties"]["no_claim"]["properties"]
                .as_object()
                .unwrap()
                .len(),
            8
        );
        for n in FLAG_NAMES {
            assert_eq!(
                s["properties"]["no_claim"]["properties"][n],
                json!({"const": false})
            );
        }
    }

    #[test]
    fn envelopes_that_pass_their_check_validate() {
        let s = envelope_schema();
        let mut stat = base();
        stat.determinism = Determinism::Statistical {
            seed: "18446744073709551615".into(),
            tol: "1e-9".into(),
        };
        stat.next_actions
            .push(NextAction::human("ask the operator"));
        for (name, e) in [
            ("ok", base()),
            ("refused", refused()),
            ("statistical", stat),
        ] {
            assert_eq!(validate(&s, &value(&e)), Vec::<String>::new(), "{name}");
        }
    }

    #[test]
    fn each_planted_defect_is_reported() {
        let s = envelope_schema();
        let ok = value(&base());
        let bad = value(&refused());
        let plant = |from: &Value, path: &[&str], to: Option<Value>| {
            let mut v = from.clone();
            let (last, parents) = path.split_last().unwrap();
            let mut cur = &mut v;
            for p in parents {
                cur = match p.parse::<usize>() {
                    Ok(i) => &mut cur[i],
                    Err(_) => &mut cur[*p],
                };
            }
            match to {
                Some(x) => match last.parse::<usize>() {
                    Ok(i) => cur[i] = x,
                    Err(_) => cur[*last] = x,
                },
                None => {
                    cur.as_object_mut().unwrap().remove(*last);
                }
            }
            v
        };
        let cases = [
            (
                "no_claim true",
                plant(&ok, &["no_claim", "engineering_signoff"], Some(json!(true))),
            ),
            (
                "no_claim null",
                plant(
                    &ok,
                    &["no_claim", "execution_authorized"],
                    Some(Value::Null),
                ),
            ),
            (
                "a ninth no_claim",
                plant(&ok, &["no_claim", "safe"], Some(json!(false))),
            ),
            (
                "result kind card",
                plant(&ok, &["result", "kind"], Some(json!("card"))),
            ),
            ("result without kind", plant(&ok, &["result", "kind"], None)),
            ("exit 1", plant(&ok, &["exit"], Some(json!(1)))),
            ("exit as a string", plant(&ok, &["exit"], Some(json!("0")))),
            ("unknown key", plant(&ok, &["extra"], Some(json!(1)))),
            ("missing receipts", plant(&ok, &["receipts"], None)),
            ("mandate a number", plant(&ok, &["mandate"], Some(json!(7)))),
            ("world mars", plant(&ok, &["world"], Some(json!("mars")))),
            ("fmt 2", plant(&ok, &["fmt"], Some(json!("FMT-ENV-2")))),
            (
                "next action shell",
                plant(&ok, &["next_actions", "0", "kind"], Some(json!("shell"))),
            ),
            (
                "cmd runs rm",
                plant(&ok, &["next_actions", "0", "argv", "0"], Some(json!("rm"))),
            ),
            (
                "cmd with empty argv",
                plant(&ok, &["next_actions", "0", "argv"], Some(json!([]))),
            ),
            (
                "cmd without why",
                plant(&ok, &["next_actions", "0", "why"], Some(json!(""))),
            ),
            (
                "human with argv",
                plant(
                    &bad,
                    &["refusals", "0", "next", "argv"],
                    Some(json!(["fwaste"])),
                ),
            ),
            (
                "refusal exit 0",
                plant(&bad, &["refusals", "0", "exit"], Some(json!(0))),
            ),
            (
                "refusal code short",
                plant(&bad, &["refusals", "0", "code"], Some(json!("REF-808"))),
            ),
            (
                "refusal without retry",
                plant(&bad, &["refusals", "0", "retry"], None),
            ),
            (
                "float profile without toolchain",
                plant(&bad, &["determinism", "float_profile", "toolchain"], None),
            ),
            (
                "determinism unknown",
                plant(&ok, &["determinism"], Some(json!("chaotic"))),
            ),
            (
                "receipt a number",
                plant(&ok, &["receipts", "0"], Some(json!(5))),
            ),
        ];
        for (name, v) in cases {
            let found = validate(&s, &v);
            assert!(
                !found.is_empty(),
                "planted defect {name:?} was not reported"
            );
        }
    }

    #[test]
    fn the_validator_fails_closed_on_keywords_it_does_not_assert() {
        let pattern = json!({"type": "string", "pattern": "^a"});
        assert_eq!(
            validate(&pattern, &json!("b")),
            vec![r#"$: schema keyword "pattern" is not one this validator asserts"#.to_string()]
        );
        let dangling = json!({"$ref": "#/$defs/missing"});
        assert_eq!(validate(&dangling, &json!(1)).len(), 1);
        let remote = json!({"$defs": {"a": {}}, "$ref": "https://example.org/a"});
        assert_eq!(validate(&remote, &json!(1)).len(), 1);
        // Annotations assert nothing; an `x-` keyword is an annotation.
        let annotated = json!({"title": "t", "format": "date-time", "x-fwaste-flag": "--as-of", "type": "string"});
        assert!(validate(&annotated, &json!("not a date")).is_empty());
        // oneOf demands exactly one branch.
        let both = json!({"oneOf": [{"type": "integer"}, {"type": "number"}]});
        assert_eq!(validate(&both, &json!(3)).len(), 1);
        assert!(validate(&both, &json!(3.5)).is_empty());
    }
}
