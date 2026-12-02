//! The verb registry (BD-030; plan §44, Appendix H.1).
//!
//! `registries/verbs.toml` is the source (ADR-SURF-01). [`parse`] reads and checks it; [`render_rust`] writes the
//! table `fwaste-cli` parses and dispatches from, with the milestone `registries/scope.toml` declares. The
//! `verb_registry` test keeps the generated file equal to the registries.

use crate::allowlist::Milestone;
use serde::Deserialize;
use std::collections::BTreeSet;

pub const TOML_PATH: &str = "registries/verbs.toml";
pub const SCOPE_PATH: &str = "registries/scope.toml";
pub const RUST_PATH: &str = "crates/fwaste-cli/src/verbs.rs";

/// Flags every verb takes (ADR-SURF-02 rules 2, 4, 6 and 11); a verb may not register one of these names.
pub const GLOBAL_FLAGS: [&str; 4] = ["--json", "--plan", "--as-of", "--commit"];

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Verb {
    pub id: String,
    pub words: Vec<String>,
    pub milestone: String,
    pub section: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub flags: Vec<String>,
    #[serde(default)]
    pub required: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    verb: Vec<Verb>,
}

#[derive(Debug, Deserialize)]
struct Scope {
    milestone: String,
}

/// The registry, checked, in id order, and the current milestone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registry {
    pub milestone: Milestone,
    pub verbs: Vec<Verb>,
}

fn is_word(w: &str) -> bool {
    w.starts_with(|c: char| c.is_ascii_lowercase())
        && w.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A flag's name, and its value's name when it takes one: `--from <q>` is `("--from", Some("q"))`.
pub fn split_flag(f: &str) -> Option<(&str, Option<&str>)> {
    let (name, value) = match f.split_once(' ') {
        None => (f, None),
        Some((n, v)) => {
            let v = v.strip_prefix('<')?.strip_suffix('>')?;
            if v.is_empty() || v.contains(['<', '>', ' ']) {
                return None;
            }
            (n, Some(v))
        }
    };
    is_word(name.strip_prefix("--")?).then_some((name, value))
}

/// Read `verbs.toml` and the milestone in `scope.toml`, and check the registry. Every problem is reported, one per
/// line.
pub fn parse(verbs_toml: &str, scope_toml: &str) -> Result<Registry, Vec<String>> {
    let file: File = toml::from_str(verbs_toml).map_err(|e| vec![format!("{TOML_PATH}: {e}")])?;
    let scope: Scope =
        toml::from_str(scope_toml).map_err(|e| vec![format!("{SCOPE_PATH}: {e}")])?;
    let mut errs = Vec::new();
    let milestone = Milestone::parse(&scope.milestone).unwrap_or_else(|| {
        errs.push(format!(
            "{SCOPE_PATH}: milestone {:?} is not a milestone",
            scope.milestone
        ));
        Milestone::M0
    });
    let mut ids = BTreeSet::new();
    let mut paths = BTreeSet::new();
    for v in &file.verb {
        let at = format!("verb {:?}", v.id);
        let want = if v.words.is_empty() {
            "triage".to_string()
        } else {
            v.words.join(".")
        };
        if v.id != want {
            errs.push(format!("{at}: the id of words {:?} is {want:?}", v.words));
        }
        if let Some(w) = v.words.iter().find(|w| !is_word(w)) {
            errs.push(format!(
                "{at}: word {w:?} is not lowercase letters, digits and hyphens"
            ));
        }
        if !ids.insert(v.id.clone()) {
            errs.push(format!("{at}: registered twice"));
        }
        if !paths.insert(v.words.clone()) {
            errs.push(format!("{at}: words {:?} registered twice", v.words));
        }
        if Milestone::parse(&v.milestone).is_none() {
            errs.push(format!(
                "{at}: milestone {:?} is not a milestone",
                v.milestone
            ));
        }
        if v.section.is_empty() {
            errs.push(format!("{at}: no declaring section"));
        }
        let mut args = BTreeSet::new();
        for a in &v.args {
            if !is_word(a) || !args.insert(a) {
                errs.push(format!("{at}: arg {a:?} is not a unique lowercase name"));
            }
        }
        let mut names = BTreeSet::new();
        for f in &v.flags {
            match split_flag(f) {
                None => errs.push(format!(
                    "{at}: flag {f:?} is not `--name` or `--name <value>`"
                )),
                Some((name, _)) => {
                    if GLOBAL_FLAGS.contains(&name) {
                        errs.push(format!(
                            "{at}: flag {name} is global and cannot be registered per verb"
                        ));
                    }
                    if !names.insert(name) {
                        errs.push(format!("{at}: flag {name} registered twice"));
                    }
                }
            }
        }
        for r in &v.required {
            if !names.contains(r.as_str()) {
                errs.push(format!("{at}: required flag {r} is not among its flags"));
            }
        }
    }
    if !ids.contains("triage") {
        errs.push("no `triage` verb: bare `fwaste` is triage (ADR-SURF-03)".into());
    }
    if !errs.is_empty() {
        return Err(errs);
    }
    let mut verbs = file.verb;
    verbs.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(Registry { milestone, verbs })
}

fn list(items: &[String]) -> String {
    let items: Vec<String> = items.iter().map(|i| format!("{i:?}")).collect();
    format!("&[{}]", items.join(", "))
}

/// `crates/fwaste-cli/src/verbs.rs`.
pub fn render_rust(r: &Registry) -> String {
    let mut s = String::new();
    s.push_str(
        "//! The verb registry (BD-030): every verb in `registries/verbs.toml` and the milestone in\n\
         //! `registries/scope.toml`. Generated by `xtask::verbs`; do not edit. `cargo test -p xtask --test\n\
         //! verb_registry` fails while this file differs from the registries, and prints the regenerated file.\n\
         \n\
         /// One registered verb. `flags` are `--name` or `--name <value>`; `required` names the flags a call must carry.\n\
         #[derive(Debug, Clone, Copy, PartialEq, Eq)]\n\
         pub struct VerbDef {\n\
         \x20   pub id: &'static str,\n\
         \x20   pub words: &'static [&'static str],\n\
         \x20   pub milestone: &'static str,\n\
         \x20   pub section: &'static str,\n\
         \x20   pub args: &'static [&'static str],\n\
         \x20   pub flags: &'static [&'static str],\n\
         \x20   pub required: &'static [&'static str],\n\
         }\n\
         \n",
    );
    s.push_str(&format!(
        "/// The milestone this build is at.\npub const MILESTONE: &str = {:?};\n\n",
        r.milestone.as_str()
    ));
    s.push_str("/// Every registered verb, in id order.\n#[rustfmt::skip]\npub static VERBS: &[VerbDef] = &[\n");
    for v in &r.verbs {
        s.push_str(&format!(
            "    VerbDef {{ id: {:?}, words: {}, milestone: {:?}, section: {:?}, args: {}, flags: {}, required: {} }},\n",
            v.id,
            list(&v.words),
            v.milestone,
            v.section,
            list(&v.args),
            list(&v.flags),
            list(&v.required),
        ));
    }
    s.push_str("];\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCOPE: &str = "milestone = \"M0\"\n";

    fn verb(extra: &str) -> String {
        format!(
            "[[verb]]\nid = \"triage\"\nwords = []\nmilestone = \"M0\"\nsection = \"44.5\"\n\n{extra}"
        )
    }

    #[test]
    fn a_clean_registry_renders_sorted() {
        let t = verb(
            "[[verb]]\nid = \"units.convert\"\nwords = [\"units\", \"convert\"]\nmilestone = \"M0\"\nsection = \"9.6\"\n\
             flags = [\"--from <q>\", \"--to <basis>\"]\nrequired = [\"--from\"]\n",
        );
        let r = parse(&t, SCOPE).unwrap();
        assert_eq!(r.milestone, Milestone::M0);
        assert_eq!(r.verbs[0].id, "triage");
        let rust = render_rust(&r);
        assert!(rust.contains(
            "VerbDef { id: \"units.convert\", words: &[\"units\", \"convert\"], milestone: \"M0\", section: \"9.6\", \
             args: &[], flags: &[\"--from <q>\", \"--to <basis>\"], required: &[\"--from\"] },"
        ));
        assert!(rust.contains("pub const MILESTONE: &str = \"M0\";"));
    }

    #[test]
    fn every_defect_is_reported() {
        let t = verb(
            "[[verb]]\nid = \"units.cvt\"\nwords = [\"units\", \"convert\"]\nmilestone = \"M9\"\nsection = \"\"\n\
             args = [\"q\", \"q\"]\nflags = [\"--json\", \"--to basis\", \"-x\", \"--to <basis>\", \"--to\"]\n\
             required = [\"--from\"]\n\n\
             [[verb]]\nid = \"units.convert\"\nwords = [\"units\", \"convert\"]\nmilestone = \"M0\"\nsection = \"9.6\"\n\n\
             [[verb]]\nid = \"Bad.Word\"\nwords = [\"Bad\", \"Word\"]\nmilestone = \"M0\"\nsection = \"1\"\n",
        );
        let errs = parse(&t, "milestone = \"M7\"\n").unwrap_err();
        let has = |s: &str| errs.iter().any(|e| e.contains(s));
        for want in [
            "milestone \"M7\" is not a milestone",
            "the id of words [\"units\", \"convert\"] is \"units.convert\"",
            "words [\"units\", \"convert\"] registered twice",
            "milestone \"M9\" is not a milestone",
            "no declaring section",
            "arg \"q\" is not a unique lowercase name",
            "flag --json is global",
            "flag \"--to basis\" is not",
            "flag \"-x\" is not",
            "flag --to registered twice",
            "required flag --from is not among its flags",
            "word \"Bad\" is not lowercase",
        ] {
            assert!(has(want), "missing {want:?} in {errs:#?}");
        }
        let no_triage = "[[verb]]\nid = \"doctor\"\nwords = [\"doctor\"]\nmilestone = \"M0\"\nsection = \"44.5\"\n";
        assert!(parse(no_triage, SCOPE).unwrap_err()[0].contains("bare `fwaste` is triage"));
    }

    #[test]
    fn flags_split_into_name_and_value() {
        assert_eq!(split_flag("--from <q>"), Some(("--from", Some("q"))));
        assert_eq!(split_flag("--zones"), Some(("--zones", None)));
        assert_eq!(
            split_flag("--owner <merchant|integrated|public>"),
            Some(("--owner", Some("merchant|integrated|public")))
        );
        for bad in [
            "--from q",
            "--from <>",
            "--",
            "-f",
            "--From",
            "--from <a b>",
        ] {
            assert_eq!(split_flag(bad), None, "{bad}");
        }
    }
}
