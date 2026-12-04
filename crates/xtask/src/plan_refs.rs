//! GATE-REG-01's "0 undefined references" (BD-008; plan §60.3) for the ids the plan's registries define besides
//! gates ([`crate::gates::undefined_references`]): refusal codes (`registries/refusals.toml`, compiled into
//! `fwaste_core::registry`), known-answer rows (`registries/ka.toml`, [`crate::ka`]) and beads (the §57 bead table).
//! [`undefined`] lists each id the plan names that its registry lacks, once, with the first line that names it.
//!
//! An id is read where it starts a word (the character before it is not a letter, a digit or `-`):
//! - `REF-536` or `FWASTE-REF-536`: three digits;
//! - `KA-WST-61b`, or its short form `KA-61b`: two digits and an optional lowercase letter;
//! - `BD-084a`: three digits and an optional lowercase letter.
//!
//! A bare prefix (`KA-WST-…`) is not an id. A range's far end (`KA-60..62`, `REF-490–497`) is not read; its near end
//! is.

use std::collections::BTreeSet;

/// The ids each registry defines.
#[derive(Debug, Clone, Default)]
pub struct Defined {
    pub refusals: BTreeSet<u16>,
    pub ka: BTreeSet<String>,
    pub beads: BTreeSet<String>,
}

/// The beads §57's table defines: the first cell of each `| BD-… |` row under `## 57.`.
pub fn beads(plan: &str) -> BTreeSet<String> {
    let mut inside = false;
    let mut out = BTreeSet::new();
    for l in plan.lines() {
        if l.starts_with("## ") {
            inside = l.starts_with("## 57.");
            continue;
        }
        if !inside {
            continue;
        }
        if let Some(cell) = l.strip_prefix("| ").and_then(|r| r.split(" |").next())
            && cell.starts_with("BD-")
        {
            out.insert(cell.trim().to_string());
        }
    }
    out
}

fn word_start(l: &str, i: usize) -> bool {
    l[..i]
        .chars()
        .next_back()
        .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '-'))
}

/// `n` ASCII digits at the start of `s`, then an optional lowercase letter when `letter`; nothing alphanumeric may
/// follow. Returns the id's tail (digits and letter).
fn tail(s: &str, n: usize, letter: bool) -> Option<&str> {
    let b = s.as_bytes();
    if b.len() < n || !b[..n].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let mut end = n;
    if letter && b.get(n).is_some_and(u8::is_ascii_lowercase) {
        end += 1;
    }
    if b.get(end).is_some_and(u8::is_ascii_alphanumeric) {
        return None;
    }
    Some(&s[..end])
}

/// Every refusal code, KA row and bead the plan names that its registry lacks, once each, with its first line.
pub fn undefined(plan: &str, defined: &Defined) -> Vec<String> {
    let mut out = Vec::new();
    let mut reported = BTreeSet::new();
    let mut report = |n: usize, id: String, registry: &str| {
        if reported.insert(id.clone()) {
            out.push(format!("plan line {}: {id} is not in {registry}", n + 1));
        }
    };
    for (n, l) in plan.split('\n').enumerate() {
        for (i, _) in l.match_indices("REF-") {
            let fwaste = l[..i].ends_with("FWASTE-") && word_start(l, i - "FWASTE-".len());
            if !(word_start(l, i) || fwaste) {
                continue;
            }
            if let Some(code) = tail(&l[i + 4..], 3, false)
                && let Ok(c) = code.parse::<u16>()
                && !defined.refusals.contains(&c)
            {
                report(
                    n,
                    format!("REF-{code}"),
                    "the refusal registry (registries/refusals.toml)",
                );
            }
        }
        for (i, _) in l.match_indices("KA-") {
            if !word_start(l, i) {
                continue;
            }
            let rest = &l[i + 3..];
            let rest = rest.strip_prefix("WST-").unwrap_or(rest);
            if let Some(t) = tail(rest, 2, true) {
                let id = format!("KA-WST-{t}");
                if !defined.ka.contains(&id) {
                    report(n, id, "the known-answer register (registries/ka.toml)");
                }
            }
        }
        for (i, _) in l.match_indices("BD-") {
            if !word_start(l, i) {
                continue;
            }
            if let Some(t) = tail(&l[i + 3..], 3, true) {
                let id = format!("BD-{t}");
                if !defined.beads.contains(&id) {
                    report(n, id, "the §57 bead table");
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_read_where_they_start_a_word() {
        let d = Defined {
            refusals: [536].into(),
            ka: ["KA-WST-61b".to_string()].into(),
            beads: ["BD-008".to_string()].into(),
        };
        let text = "REF-536, FWASTE-REF-536, KA-61b, KA-WST-61b and BD-008 are defined.\n\
                    XREF-999, SUBD-999, BKA-99, REF-5000, KA-6, BD-08 and KA-WST-… are not ids.\n\
                    FWASTE-REF-901 and KA-WST-62 and KA-62c and BD-999z and REF-490–497 are undefined.";
        let found = undefined(text, &d);
        assert_eq!(
            found,
            [
                "plan line 3: REF-901 is not in the refusal registry (registries/refusals.toml)",
                "plan line 3: REF-490 is not in the refusal registry (registries/refusals.toml)",
                "plan line 3: KA-WST-62 is not in the known-answer register (registries/ka.toml)",
                "plan line 3: KA-WST-62c is not in the known-answer register (registries/ka.toml)",
                "plan line 3: BD-999z is not in the §57 bead table",
            ]
        );
    }

    #[test]
    fn beads_come_from_the_section_57_table_only() {
        let plan = "| BD-001 | early |\n## 57. Bead table\n| BD-002 | x | — | y |\n| --- |\n## 58. Next\n| BD-003 | z |\n";
        assert_eq!(beads(plan), ["BD-002".to_string()].into());
    }
}
