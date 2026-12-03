//! Verb schemas for `fwaste robot-docs schema` (BD-030; GATE-SURF-01's schema arm: every verb has a schema, an
//! example and `--json`).
//!
//! A verb's input is an object with one member per positional arg, per flag and per global flag (ADR-SURF-02 rule
//! 2 puts `--json` on every verb). A member is named after its arg, or after its flag without the leading dashes
//! and with `-` read as `_`. `x-fwaste-position` and `x-fwaste-flag` say where the member goes on the command line.
//! - A flag written `--name <a|b|c>` takes one of those values; any other `--name <value>` takes a string; a flag
//!   without a value is a boolean.
//! - The args and the verb's `required` flags are required; no other member is allowed.
//!
//! The example is the shortest call: the verb's words, each arg as `<name>`, and each required flag followed by
//! `<value>`. Its placeholders are listed so an agent knows what to fill in. It shows a call's shape; it is not a run
//! on real inputs.
//!
//! Output is always one `FMT-ENV-1` envelope; its schema is [`fwaste_wire::schema::envelope_schema`]. Everything here
//! is read from [`crate::verbs`], so nothing is maintained by hand (ADR-SURF-01).

use crate::grammar::{self, Call, GLOBAL_FLAGS, Globals};
use crate::verbs::VerbDef;
use fwaste_wire::schema::DIALECT;
use serde_json::{Map, Value, json};

/// The input member a flag or arg is named by: `--as-of` is `as_of`, `run` is `run`.
pub fn member(name: &str) -> String {
    name.trim_start_matches("--").replace('-', "_")
}

/// The value name a global flag shows in a synopsis.
fn global_value(name: &str) -> &'static str {
    match name {
        "--as-of" => "cut",
        "--commit" => "plan_digest",
        "--world" => "sim|replay|shadow|reality",
        "--principal" => "id",
        "--mandate" => "file",
        _ => "value",
    }
}

fn flag_schema(name: &str, value: Option<&str>) -> Value {
    match value {
        None => json!({"type": "boolean", "x-fwaste-flag": name}),
        Some(v) if v.contains('|') => {
            json!({"enum": v.split('|').collect::<Vec<_>>(), "x-fwaste-flag": name, "x-fwaste-value": v})
        }
        Some(v) => json!({"type": "string", "x-fwaste-flag": name, "x-fwaste-value": v}),
    }
}

/// The JSON Schema of a call to `v`.
pub fn input_schema(v: &VerbDef) -> Value {
    let mut props = Map::new();
    for (i, a) in v.args.iter().enumerate() {
        props.insert(
            member(a),
            json!({"type": "string", "x-fwaste-position": i, "x-fwaste-value": a}),
        );
    }
    for f in v.flags {
        let (name, value) = grammar::split_flag(f);
        props.insert(member(name), flag_schema(name, value));
    }
    for (name, valued) in GLOBAL_FLAGS {
        let mut s = flag_schema(name, valued.then(|| global_value(name)));
        let o = s.as_object_mut().expect("a flag schema is an object");
        o.insert("x-fwaste-global".into(), json!(true));
        if name == "--as-of" {
            o.insert("format".into(), json!("date-time"));
            o.insert(
                "description".into(),
                json!("read as known at this UTC instant, YYYY-MM-DDTHH:MM:SSZ"),
            );
        }
        props.insert(member(name), s);
    }
    let required: Vec<String> = v
        .args
        .iter()
        .chain(v.required.iter())
        .map(|n| member(n))
        .collect();
    json!({
        "$schema": DIALECT,
        "$id": format!("fwaste:schema/verb/{}", v.id),
        "title": grammar::synopsis(v),
        "type": "object",
        "properties": props,
        "required": required,
        "additionalProperties": false,
    })
}

/// The shortest call to `v`, with `<name>` placeholders for its args and required flags' values.
pub fn example(v: &VerbDef) -> Vec<String> {
    let mut argv: Vec<String> = std::iter::once("fwaste")
        .chain(v.words.iter().copied())
        .map(str::to_string)
        .collect();
    argv.extend(v.args.iter().map(|a| format!("<{a}>")));
    for f in v.flags {
        let (name, value) = grammar::split_flag(f);
        if v.required.contains(&name) {
            argv.push(name.to_string());
            if let Some(val) = value {
                argv.push(format!("<{val}>"));
            }
        }
    }
    argv
}

/// The placeholders in [`example`]`(v)`, in order.
pub fn placeholders(v: &VerbDef) -> Vec<String> {
    example(v)
        .into_iter()
        .filter(|a| a.starts_with('<') && a.ends_with('>'))
        .collect()
}

/// A parsed call as the input object its verb's schema describes.
pub fn call_object(call: &Call, globals: &Globals) -> Value {
    let mut o = Map::new();
    for (a, value) in call.verb.args.iter().zip(&call.args) {
        o.insert(member(a), json!(value));
    }
    for (name, value) in &call.flags {
        o.insert(
            member(name),
            value.as_ref().map_or(json!(true), |v| json!(v)),
        );
    }
    if globals.json {
        o.insert("json".into(), json!(true));
    }
    if globals.plan {
        o.insert("plan".into(), json!(true));
    }
    if let Some(cut) = &globals.as_of {
        o.insert("as_of".into(), json!(cut));
    }
    if let Some(digest) = &globals.commit {
        o.insert("commit".into(), json!(digest));
    }
    if let Some(world) = &globals.world {
        o.insert("world".into(), json!(world));
    }
    if let Some(principal) = &globals.principal {
        o.insert("principal".into(), json!(principal));
    }
    if let Some(mandate) = &globals.mandate {
        o.insert("mandate".into(), json!(mandate));
    }
    Value::Object(o)
}

/// One verb's entry in `robot-docs schema`.
pub fn entry(v: &VerbDef, built: bool) -> Value {
    json!({
        "id": v.id,
        "command": grammar::synopsis(v),
        "milestone": v.milestone,
        "section": v.section,
        "built": built,
        "input": input_schema(v),
        "example": {"argv": example(v), "placeholders": placeholders(v)},
        "output": "FMT-ENV-1",
    })
}
