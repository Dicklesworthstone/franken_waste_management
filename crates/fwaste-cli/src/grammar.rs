//! The `fwaste` grammar (ADR-SURF-02 rule 1): `fwaste <words> [args] [flags]`, every word and flag taken from the
//! generated [`crate::verbs`] table, with no synonyms.
//!
//! - [`split_globals`] takes out the flags every verb shares, wherever they stand.
//! - [`resolve`] finds the verb the leading words name; bare `fwaste` is `triage` (ADR-SURF-03). An unknown word
//!   gets the nearest registered word (rule 1's "did you mean").
//! - [`bind`] binds the rest to that verb's args and flags. A missing input names what to add (rule 3).
//! - [`check_reference`] holds a command written in prose (the plan, docs, a refusal's next action) to the registry
//!   (GATE-SURF-01's parse arm): its words must be registered and its flags must belong to its verb. It reads
//!   synopsis notation (`a|b` alternatives, `[optional]` parts, `<placeholder>` values), and it does not demand
//!   every required input, because prose often names a command without spelling out a whole call.

use crate::verbs::{VERBS, VerbDef};
use std::collections::BTreeMap;

/// The flags every verb takes, and whether each takes a value (ADR-SURF-02 rules 2, 4, 6 and 11; ADR-AUTH-01..02).
pub const GLOBAL_FLAGS: [(&str, bool); 7] = [
    ("--json", false),
    ("--plan", false),
    ("--as-of", true),
    ("--commit", true),
    ("--world", true),
    ("--principal", true),
    ("--mandate", true),
];

/// The milestones a verb can be registered for, in order.
pub const MILESTONES: [&str; 6] = ["M0", "M1", "M1.5", "M2", "M3", "M4"];

pub fn milestone_rank(m: &str) -> Option<usize> {
    MILESTONES.iter().position(|x| *x == m)
}

/// The verb registered with exactly these words.
pub fn find(words: &[&str]) -> Option<&'static VerbDef> {
    VERBS.iter().find(|v| v.words == words)
}

pub fn by_id(id: &str) -> Option<&'static VerbDef> {
    VERBS.iter().find(|v| v.id == id)
}

/// Whether some registered verb's words begin with `prefix`.
pub fn is_prefix(prefix: &[&str]) -> bool {
    VERBS
        .iter()
        .any(|v| v.words.len() >= prefix.len() && v.words[..prefix.len()] == *prefix)
}

/// The words that can follow `prefix`, sorted and unique.
pub fn next_words(prefix: &[&str]) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = VERBS
        .iter()
        .filter(|v| v.words.len() > prefix.len() && v.words[..prefix.len()] == *prefix)
        .map(|v| v.words[prefix.len()])
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// A registered flag's name and the name of its value, if it takes one: `--from <q>` is `("--from", Some("q"))`.
pub fn split_flag(f: &'static str) -> (&'static str, Option<&'static str>) {
    match f.split_once(' ') {
        Some((name, value)) => (
            name,
            Some(value.trim_start_matches('<').trim_end_matches('>')),
        ),
        None => (f, None),
    }
}

fn verb_flag(v: &VerbDef, name: &str) -> Option<(&'static str, Option<&'static str>)> {
    v.flags
        .iter()
        .map(|f| split_flag(f))
        .find(|(n, _)| *n == name)
}

fn global_flag(name: &str) -> Option<(&'static str, bool)> {
    GLOBAL_FLAGS.iter().copied().find(|(n, _)| *n == name)
}

/// The command line a verb is called with: `fwaste effect status <key>`, `fwaste units convert --from <q> --to
/// <basis> [--density <claim> [--pin <digest>]]`.
pub fn synopsis(v: &VerbDef) -> String {
    let mut parts = vec!["fwaste".to_string()];
    parts.extend(v.words.iter().map(|w| w.to_string()));
    parts.extend(v.args.iter().map(|a| format!("<{a}>")));
    for f in v.flags {
        let (name, _) = split_flag(f);
        if v.required.contains(&name) {
            parts.push(f.to_string());
        } else {
            parts.push(format!("[{f}]"));
        }
    }
    parts.join(" ")
}

fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let here = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != *cb))
                .min(row[j] + 1)
                .min(here + 1);
            prev = here;
        }
    }
    row[b.len()]
}

/// The candidate nearest `word`, when it is near enough to be what was meant: a prefix of it, or at most a third of
/// its letters (and at least one) away. Ties go to the first candidate.
pub fn suggest<'a>(word: &str, candidates: &[&'a str]) -> Option<&'a str> {
    let limit = (word.chars().count() / 3).max(1);
    let mut best: Option<(usize, &'a str)> = None;
    for c in candidates {
        let d = if c.starts_with(word) && !word.is_empty() {
            0
        } else {
            distance(word, c)
        };
        if d <= limit && best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, c));
        }
    }
    best.map(|(_, c)| c)
}

/// Why an argv does not parse. Each is a usage error (exit 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// `word` is not registered after `after`.
    UnknownWord {
        word: String,
        after: Vec<String>,
        did_you_mean: Option<&'static str>,
        expected: Vec<&'static str>,
    },
    /// The words name a group of verbs, not one verb.
    Incomplete {
        words: Vec<String>,
        expected: Vec<&'static str>,
    },
    UnknownFlag {
        flag: String,
        did_you_mean: Option<&'static str>,
    },
    MissingValue {
        flag: String,
    },
    NoValue {
        flag: String,
    },
    Repeated {
        flag: String,
    },
    MissingArg {
        arg: &'static str,
    },
    ExtraArg {
        value: String,
    },
    MissingFlag {
        flag: &'static str,
    },
}

impl ParseError {
    /// One line that says what is wrong and what to add or change.
    pub fn message(&self, verb: Option<&VerbDef>) -> String {
        let call = verb.map(synopsis).unwrap_or_default();
        match self {
            ParseError::UnknownWord {
                word,
                after,
                did_you_mean,
                expected,
            } => {
                let at = if after.is_empty() {
                    "fwaste".to_string()
                } else {
                    format!("fwaste {}", after.join(" "))
                };
                match did_you_mean {
                    Some(s) => {
                        format!("`{word}` is not registered after `{at}`; did you mean `{s}`?")
                    }
                    None => format!(
                        "`{word}` is not registered after `{at}`; registered: {}",
                        expected.join(", ")
                    ),
                }
            }
            ParseError::Incomplete { words, expected } => format!(
                "`fwaste {}` names a group of verbs; add one of: {}",
                words.join(" "),
                expected.join(", ")
            ),
            ParseError::UnknownFlag { flag, did_you_mean } => match did_you_mean {
                Some(s) => format!("`{call}` has no flag {flag}; did you mean {s}?"),
                None => format!("`{call}` has no flag {flag}"),
            },
            ParseError::MissingValue { flag } => format!("{flag} needs a value: `{call}`"),
            ParseError::NoValue { flag } => format!("{flag} takes no value: `{call}`"),
            ParseError::Repeated { flag } => format!("{flag} is given more than once"),
            ParseError::MissingArg { arg } => format!("add <{arg}>: `{call}`"),
            ParseError::ExtraArg { value } => format!("unexpected argument `{value}`: `{call}`"),
            ParseError::MissingFlag { flag } => format!("add {flag}: `{call}`"),
        }
    }
}

/// The global flags of a call.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Globals {
    pub json: bool,
    pub plan: bool,
    pub as_of: Option<String>,
    pub commit: Option<String>,
    pub world: Option<String>,
    pub principal: Option<String>,
    pub mandate: Option<String>,
}

/// Take the global flags out of `argv`, wherever they stand, and return the rest in order.
pub fn split_globals(argv: &[String]) -> Result<(Globals, Vec<String>), ParseError> {
    let mut g = Globals::default();
    let mut rest = Vec::new();
    let mut it = argv.iter();
    let mut seen: Vec<&str> = Vec::new();
    while let Some(t) = it.next() {
        let (name, inline) = match t.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n, Some(v.to_string())),
            _ => (t.as_str(), None),
        };
        let Some((name, valued)) = global_flag(name) else {
            rest.push(t.clone());
            continue;
        };
        if seen.contains(&name) {
            return Err(ParseError::Repeated { flag: name.into() });
        }
        seen.push(name);
        let value = if valued {
            match inline {
                Some(v) => Some(v),
                None => match it.next() {
                    Some(v) if !v.starts_with("--") => Some(v.clone()),
                    _ => return Err(ParseError::MissingValue { flag: name.into() }),
                },
            }
        } else if inline.is_some() {
            return Err(ParseError::NoValue { flag: name.into() });
        } else {
            None
        };
        match name {
            "--json" => g.json = true,
            "--plan" => g.plan = true,
            "--as-of" => g.as_of = value,
            "--commit" => g.commit = value,
            "--world" => g.world = value,
            "--principal" => g.principal = value,
            "--mandate" => g.mandate = value,
            _ => unreachable!("unhandled global flag {name}"),
        }
    }
    Ok((g, rest))
}

/// The verb the leading words of `argv` (globals already removed) name, and how many words it took.
pub fn resolve(argv: &[String]) -> Result<(&'static VerbDef, usize), ParseError> {
    let lead: Vec<&str> = argv
        .iter()
        .map(String::as_str)
        .take_while(|t| !t.starts_with("--"))
        .collect();
    let mut k = 0;
    while k < lead.len() && is_prefix(&lead[..=k]) {
        k += 1;
    }
    let owned = |ws: &[&str]| ws.iter().map(|w| w.to_string()).collect::<Vec<_>>();
    let unknown = |at: usize| {
        let expected = next_words(&lead[..at]);
        ParseError::UnknownWord {
            word: lead[at].to_string(),
            after: owned(&lead[..at]),
            did_you_mean: suggest(lead[at], &expected),
            expected,
        }
    };
    let j = (0..=k).rev().find(|&j| find(&lead[..j]).is_some());
    match j {
        Some(j) if j == k => {
            let v = find(&lead[..j]).expect("found above");
            // A word past a verb that takes no argument, where longer verbs continue: a mistyped word, not a value.
            if j < lead.len() && v.args.is_empty() && !next_words(&lead[..j]).is_empty() {
                return Err(unknown(j));
            }
            Ok((v, j))
        }
        _ if k < lead.len() => Err(unknown(k)),
        _ => Err(ParseError::Incomplete {
            words: owned(&lead[..k]),
            expected: next_words(&lead[..k]),
        }),
    }
}

/// A parsed call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub verb: &'static VerbDef,
    pub args: Vec<String>,
    /// Flag name → its value (`None` for a flag that takes none).
    pub flags: BTreeMap<&'static str, Option<String>>,
}

impl Call {
    pub fn flag(&self, name: &str) -> Option<&str> {
        self.flags.get(name).and_then(|v| v.as_deref())
    }

    pub fn has(&self, name: &str) -> bool {
        self.flags.contains_key(name)
    }
}

/// Bind the tokens after the verb's words to its args and flags.
pub fn bind(v: &'static VerbDef, rest: &[String]) -> Result<Call, ParseError> {
    let mut args = Vec::new();
    let mut flags = BTreeMap::new();
    let mut it = rest.iter();
    while let Some(t) = it.next() {
        if !t.starts_with("--") {
            if args.len() == v.args.len() {
                return Err(ParseError::ExtraArg { value: t.clone() });
            }
            args.push(t.clone());
            continue;
        }
        let (name, inline) = match t.split_once('=') {
            Some((n, val)) => (n, Some(val.to_string())),
            None => (t.as_str(), None),
        };
        let Some((name, value_name)) = verb_flag(v, name) else {
            let names: Vec<&'static str> = v.flags.iter().map(|f| split_flag(f).0).collect();
            return Err(ParseError::UnknownFlag {
                flag: name.to_string(),
                did_you_mean: suggest(name, &names),
            });
        };
        let value = match (value_name, inline) {
            (Some(_), Some(val)) => Some(val),
            (Some(_), None) => match it.next() {
                Some(val) if !val.starts_with("--") => Some(val.clone()),
                _ => return Err(ParseError::MissingValue { flag: name.into() }),
            },
            (None, Some(_)) => return Err(ParseError::NoValue { flag: name.into() }),
            (None, None) => None,
        };
        if flags.insert(name, value).is_some() {
            return Err(ParseError::Repeated { flag: name.into() });
        }
    }
    if let Some(&arg) = v.args.get(args.len()) {
        return Err(ParseError::MissingArg { arg });
    }
    if let Some(f) = v.flags.iter().copied().find(|&f| {
        let name = split_flag(f).0;
        v.required.contains(&name) && !flags.contains_key(name)
    }) {
        return Err(ParseError::MissingFlag { flag: f });
    }
    Ok(Call {
        verb: v,
        args,
        flags,
    })
}

fn is_word(w: &str) -> bool {
    w.starts_with(|c: char| c.is_ascii_lowercase())
        && w.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Commands written as grammar notation rather than as a command: they describe the grammar itself.
pub const NOTATION: [&str; 2] = ["fwaste <noun> <verb> [args]", "fwaste …"];

/// Check a command written in prose against the registry (module documentation).
pub fn check_reference(s: &str) -> Result<(), String> {
    let toks: Vec<&str> = s.split_whitespace().collect();
    if toks.first() != Some(&"fwaste") {
        return Err(format!("`{s}` is not an fwaste command"));
    }
    if NOTATION.contains(&toks.join(" ").as_str()) {
        return Ok(());
    }
    let toks = &toks[1..];
    let head_len = toks
        .iter()
        .take_while(|t| {
            let t = t.trim_start_matches('[').trim_end_matches(']');
            !t.is_empty() && t.split('|').all(is_word)
        })
        .count();
    let head = toks[..head_len].join(" ");
    let optional = head.contains('[');
    let head = head.replace(['[', ']'], "");
    let parts: Vec<&str> = head.split('|').collect();
    let first: Vec<&str> = parts[0].split_whitespace().collect();
    let base: Vec<&str> = if parts.len() > 1 && !first.is_empty() {
        first[..first.len() - 1].to_vec()
    } else {
        first.clone()
    };
    let mut alts = vec![first];
    for p in &parts[1..] {
        let mut a = base.clone();
        a.extend(p.split_whitespace());
        alts.push(a);
    }
    if optional {
        alts.insert(0, base);
    }
    let tail: Vec<&str> = toks[head_len..]
        .iter()
        .map(|t| t.trim_start_matches('[').trim_end_matches(']'))
        .filter(|t| !t.is_empty() && *t != "|")
        .flat_map(|t| {
            if t.starts_with("--") {
                t.split('|').filter(|x| !x.is_empty()).collect::<Vec<_>>()
            } else {
                vec![t]
            }
        })
        .collect();
    for alt in alts {
        check_alternative(&alt, &tail)?;
    }
    Ok(())
}

fn check_alternative(alt: &[&str], tail: &[&str]) -> Result<(), String> {
    let mut k = 0;
    while k < alt.len() && is_prefix(&alt[..=k]) {
        k += 1;
    }
    let shown = format!("fwaste {}", alt.join(" "));
    if k == 0 && !alt.is_empty() {
        let nouns = next_words(&[]);
        return Err(match suggest(alt[0], &nouns) {
            Some(s) => format!(
                "`{shown}`: `{}` is not a registered noun; did you mean `{s}`?",
                alt[0]
            ),
            None => format!("`{shown}`: `{}` is not a registered noun", alt[0]),
        });
    }
    let j = (0..=k).rev().find(|&j| find(&alt[..j]).is_some());
    match j {
        Some(j) if j == k => {
            let v = find(&alt[..j]).expect("found above");
            let mut words: Vec<&str> = alt[j..].to_vec();
            words.extend_from_slice(tail);
            check_tail(v, &words)
        }
        // A noun or verb group named on its own (`the fwaste lfg verbs`).
        _ if k == alt.len() && tail.is_empty() => Ok(()),
        _ if k == alt.len() => Err(format!(
            "`{shown}` names a group of verbs ({}), not one verb, yet is given `{}`",
            next_words(&alt[..k]).join(", "),
            tail.join(" ")
        )),
        _ => {
            let expected = next_words(&alt[..k]);
            Err(match suggest(alt[k], &expected) {
                Some(s) => format!(
                    "`{shown}`: `{}` is not registered here; did you mean `{s}`?",
                    alt[k]
                ),
                None => format!(
                    "`{shown}`: `{}` is not registered here; registered: {}",
                    alt[k],
                    expected.join(", ")
                ),
            })
        }
    }
}

fn check_tail(v: &VerbDef, toks: &[&str]) -> Result<(), String> {
    let mut positional = 0;
    let mut i = 0;
    while i < toks.len() {
        let t = toks[i];
        if t.starts_with("--") {
            let (name, inline) = match t.split_once('=') {
                Some((n, _)) => (n, true),
                None => (t, false),
            };
            let takes_value = match (global_flag(name), verb_flag(v, name)) {
                (Some((_, valued)), _) => valued,
                (None, Some((_, value))) => value.is_some(),
                (None, None) => {
                    let names: Vec<&'static str> = v
                        .flags
                        .iter()
                        .map(|f| split_flag(f).0)
                        .chain(GLOBAL_FLAGS.iter().map(|(n, _)| *n))
                        .collect();
                    return Err(match suggest(name, &names) {
                        Some(s) => {
                            format!("`{}` has no flag {name}; did you mean {s}?", synopsis(v))
                        }
                        None => format!("`{}` has no flag {name}", synopsis(v)),
                    });
                }
            };
            if takes_value && !inline && toks.get(i + 1).is_some_and(|n| !n.starts_with("--")) {
                i += 1;
            }
        } else {
            positional += 1;
            if positional > v.args.len() {
                return Err(format!(
                    "`{}` takes {} argument(s), but is given `{t}` as argument {positional}",
                    synopsis(v),
                    v.args.len()
                ));
            }
        }
        i += 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_and_suggestions() {
        assert_eq!(distance("status", "stats"), 1);
        assert_eq!(distance("", "abc"), 3);
        assert_eq!(suggest("stats", &["status", "show"]), Some("status"));
        assert_eq!(
            suggest("rob", &["robot-docs", "replay"]),
            Some("robot-docs")
        );
        assert_eq!(suggest("zzzzzz", &["status", "show"]), None);
    }

    #[test]
    fn a_flag_splits_into_name_and_value() {
        assert_eq!(split_flag("--from <q>"), ("--from", Some("q")));
        assert_eq!(split_flag("--zones"), ("--zones", None));
    }
}
