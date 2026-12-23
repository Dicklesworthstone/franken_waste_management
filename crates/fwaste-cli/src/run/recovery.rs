//! Distinguish Appendix I shorthand from a command a caller can bind, and from a live incident.

use super::{Call, Globals, Mandate, NextAction, VerbDef, context_argv, grammar, w0};
use fwaste_wire::envelope::WireRefusal;

/// Reopen the exact store that produced this refusal. Never turn a requested point into
/// a point estimate or drop an attached mandate to make an alternative command run.
pub(super) fn claim_action(
    call: &Call,
    globals: &Globals,
    mandate: Option<&Mandate>,
    as_of: &str,
    path: &str,
    pin: &str,
    refusal: &WireRefusal,
) -> Option<NextAction> {
    let mut args = context_argv(globals);
    args.extend(["--as-of", as_of, "claim"]);
    let (target, why) = match refusal.code.as_str() {
        "FWASTE-REF-210" => {
            // When a comparison fails on its second operand, diagnose that operand.
            let id = refusal.next.argv.last()?;
            args.extend(["why", id.as_str(), "--check-fields"]);
            (
                "claim.why",
                "List missing evidence or basis fields without returning a claim value.",
            )
        }
        "FWASTE-REF-201" | "FWASTE-REF-217" | "FWASTE-REF-232" => {
            args.extend(["why", call.args.first()?.as_str()]);
            let why = match refusal.code.as_str() {
                "FWASTE-REF-201" => {
                    "Inspect the evidence class and procure an observation before requiring a Known value."
                }
                "FWASTE-REF-217" => {
                    "Inspect the recorded absence and its applicability reference. Keep an unmatched or unknown row unbounded."
                }
                _ => {
                    "Trace the back-cast evidence before citing this claim. It cannot serve as a measurement."
                }
            };
            ("claim.why", why)
        }
        "FWASTE-REF-214" => {
            let other = call
                .flag("--against")
                .or_else(|| call.args.get(1).map(String::as_str))?;
            args.extend(["diff", call.args.first()?.as_str(), other]);
            (
                "claim.diff",
                "Compare both claims with their shared lineage visible, without assuming independence.",
            )
        }
        "FWASTE-REF-213" | "FWASTE-REF-230" | "FWASTE-REF-904" if call.verb.id == "claim.fuse" => {
            args.push("fuse");
            let union = refusal.code == "FWASTE-REF-213";
            if union {
                args.extend(["--rule", "union"]);
            } else if let Some(rule) = call.flag("--rule") {
                args.extend(["--rule", rule]);
            }
            if let Some(id) = call.flag("--set") {
                args.extend(["--set", id]);
            }
            let why = if union {
                "Inspect the union of these members. Their intersection lacks a jointly valid basis."
            } else {
                "Show the same set and any contradiction, retaining every member without requesting a point."
            };
            ("claim.fuse", why)
        }
        _ => return None,
    };
    if let Some(grant) = mandate
        && !grant.allowed_verbs.iter().any(|verb| verb == target)
    {
        return Some(NextAction::human(&format!(
            "Ask the charter owner for authority to use {target} in the same world. {why}"
        )));
    }
    args.extend(["--store", path, "--pin", pin]);
    Some(NextAction::cmd(&args, why))
}

/// Keep the original spelling in next.argv. Include the dispatcher's required flags and
/// explicit alternatives to environment defaults, so a caller can supply values alone.
pub(super) fn template(code: u16, verb: &VerbDef, argv: &[&str]) -> Vec<String> {
    if matches!(code, 105 | 205 | 513) {
        return std::iter::once("fwaste")
            .chain(w0::REFERENCE.iter().copied())
            .map(str::to_owned)
            .collect();
    }
    let mut cmd = vec!["fwaste".to_owned()];
    if verb.id == "forecast.register" {
        cmd.extend(
            [
                "--principal",
                "<principal>",
                "--mandate",
                "<mandate>",
                "--plan",
            ]
            .map(str::to_owned),
        );
    }
    let (words, tail) = argv[1..].split_at(verb.words.len());
    let supplied = tail.iter().take_while(|s| !s.starts_with("--")).count();
    cmd.extend(
        words
            .iter()
            .chain(&tail[..supplied])
            .copied()
            .map(str::to_owned),
    );
    cmd.extend(
        verb.args
            .iter()
            .skip(supplied)
            .map(|slot| format!("<{slot}>")),
    );
    cmd.extend(tail[supplied..].iter().copied().map(str::to_owned));
    let extra: &[&str] = match verb.id {
        "effect.status" => &["--run"],
        "replay.diff" => &["--a", "--b"],
        "claim.fuse" => &["--store", "--set"],
        "claim.why" | "claim.lineage" => &["--store"],
        "forecast.register" => &["--run", "--record"],
        _ => &[],
    };
    for &flag in verb.required.iter().chain(extra) {
        if !cmd.iter().any(|s| s == flag) {
            cmd.push(flag.to_owned());
            if verb
                .flags
                .iter()
                .any(|f| matches!(grammar::split_flag(f), (k, Some(_)) if k == flag))
            {
                cmd.push(format!("<{}>", flag.trim_start_matches("--")));
            }
        }
    }
    if verb.required.contains(&"--index") || verb.required.contains(&"--catalog") {
        cmd.extend(["--as-of".to_owned(), "<as-of>".to_owned()]);
    }
    if code == 210 {
        cmd.push("--check-fields".into());
    }
    cmd
}
