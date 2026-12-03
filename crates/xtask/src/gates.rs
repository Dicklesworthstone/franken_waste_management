//! The gate register (BD-008; plan §51, §60.3, ADR-VER-08).
//!
//! Until the registry compiler exists, the plan's §51 is the source of truth, as Appendix I is for refusals.
//! [`extract`] reads every gate row, [`render_toml`] writes `registries/gates.toml`, and [`render_rust`] writes the
//! static table `fwaste-core` serves it from (`fwaste_core::gates`). The `gate_register` test keeps both files equal
//! to the plan.
//!
//! A row is `| Gate | § | Class | Rung | Pass | Fail → |`; a gate evaluated in parts has one row per arm
//! (`GATE-DECIDE-01 (M0 arm)`). Its milestone is the one its gate's own definition states
//! (`**GATE-SURF-01 (M0; new).**`, preferring a definition outside §50–54, then an inline `**GATE-… (…)**`): an
//! "Mx exit" anywhere in it, else its first clause's `standing`, M1.5, Week 1, M0, M1, M2, M3 or M4. An arm takes the
//! milestone its label names, else the one the definition puts before the label (`M1 dry run`), else its gate's.
//! A gate whose definition names none takes its §51 group's (51.1 M0, 51.2 M1, 51.3 M2, 51.4 M3); one in §51.5 with
//! none is a defect. The bead generator (`planning/beads_gen/gen.py`) applies the same rules.
//!
//! [`extract`] refuses a register with a defect: a row without six cells, a malformed gate id, a class outside
//! ADR-VER-08's four, a rung outside ADR-VER-01's seven, no derivable milestone, an empty section, pass or fail, or
//! a gate and arm registered twice. [`undefined_references`] lists every `GATE-…` id the plan names that the
//! register lacks (GATE-REG-01's "0 undefined references" for gates).

use std::collections::BTreeSet;

pub const PLAN: &str = "COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md";
pub const TOML_PATH: &str = "registries/gates.toml";
pub const RUST_PATH: &str = "crates/fwaste-core/src/gates.rs";
pub const CLASSES: [&str; 4] = ["exit", "cap", "review", "monitor"];
pub const RUNGS: [&str; 7] = ["KA", "OR", "SC", "FI", "ST", "PF", "AS"];
pub const MILESTONES: [&str; 8] = ["Week 1", "M0", "M1", "M1.5", "M2", "M3", "M4", "standing"];

/// One register row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gate {
    pub id: String,
    pub arm: Option<String>,
    /// The §51 subsection the row sits in (`51.1` … `51.5`).
    pub group: String,
    pub section: String,
    pub class: String,
    pub rung: String,
    pub milestone: String,
    pub pass: String,
    pub fail: String,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `M0`, `M1.5`, … at the start of `s`, and its length.
fn m_token(s: &str) -> Option<(&str, usize)> {
    let b = s.as_bytes();
    if b.len() < 2 || b[0] != b'M' || !b[1].is_ascii_digit() {
        return None;
    }
    let n = if b.len() >= 4 && b[2] == b'.' && b[3] == b'5' {
        4
    } else {
        2
    };
    Some((&s[..n], n))
}

/// The first `M…` token in `s` that stands as a whole word.
fn word_milestone(s: &str) -> Option<String> {
    for (i, _) in s.match_indices('M') {
        if s[..i].chars().next_back().is_some_and(is_word) {
            continue;
        }
        if let Some((m, n)) = m_token(&s[i..])
            && !s[i + n..].chars().next().is_some_and(is_word)
        {
            return Some(m.to_string());
        }
    }
    None
}

/// The `M…` token that stands as a word right before `" " + label` in `s`; with `whole`, the label must end at a
/// word boundary too.
fn milestone_before(s: &str, label: &str, whole: bool) -> Option<String> {
    let needle = format!(" {label}");
    for (i, _) in s.match_indices('M') {
        if s[..i].chars().next_back().is_some_and(is_word) {
            continue;
        }
        if let Some((m, n)) = m_token(&s[i..])
            && s[i + n..].starts_with(&needle)
            && !(whole
                && s[i + n + needle.len()..]
                    .chars()
                    .next()
                    .is_some_and(is_word))
        {
            return Some(m.to_string());
        }
    }
    None
}

struct Plan<'a> {
    lines: Vec<&'a str>,
    /// The top-level section (`## N.`) each line sits in.
    section: Vec<u32>,
}

impl<'a> Plan<'a> {
    fn new(text: &'a str) -> Plan<'a> {
        let lines: Vec<&str> = text.split('\n').collect();
        let mut cur = 0;
        let section = lines
            .iter()
            .map(|l| {
                if let Some(rest) = l.strip_prefix("## ")
                    && let Some((n, _)) = rest.split_once('.')
                    && let Ok(n) = n.parse()
                {
                    cur = n;
                }
                cur
            })
            .collect();
        Plan { lines, section }
    }

    /// The text inside the parentheses that follow the gate's id where it is defined, or "".
    fn definition(&self, gid: &str) -> String {
        let bold = format!("**{gid}");
        let starts = |l: &str| {
            let t = l.trim_start_matches(' ');
            let rest = if let Some(r) = t.strip_prefix("- ") {
                r
            } else if l.starts_with("**") {
                l
            } else {
                return false;
            };
            rest.strip_prefix(&bold)
                .is_some_and(|r| r.starts_with([' ', '.', '(', '*']))
        };
        let inline = format!("**{gid} (");
        let pick = |want: &dyn Fn(&str) -> bool| {
            let mut first = None;
            for (i, l) in self.lines.iter().enumerate() {
                if want(l) {
                    first.get_or_insert(i);
                    if !(50..=54).contains(&self.section[i]) {
                        return Some(i);
                    }
                }
            }
            first
        };
        let line =
            pick(&starts).or_else(|| pick(&|l: &str| l.contains(&inline) && !l.starts_with('|')));
        let Some(i) = line else {
            return String::new();
        };
        let l = self.lines[i];
        l.find(&inline)
            .and_then(|at| {
                let rest = &l[at + inline.len()..];
                rest.find(')').map(|end| rest[..end].to_string())
            })
            .unwrap_or_default()
    }

    fn gate_milestone(&self, gid: &str, group: &str) -> Option<String> {
        let full = self.definition(gid);
        let t = full.split([';', ',']).next().unwrap_or("");
        if let Some(m) = milestone_before(&full, "exit", true) {
            return Some(m);
        }
        if t.contains("standing") {
            return Some("standing".into());
        }
        if t.contains("M1.5") {
            return Some("M1.5".into());
        }
        if t.starts_with("Week 1") || t.contains("week 1") {
            return Some("Week 1".into());
        }
        if t.starts_with("M0") || t.contains("M0 +") {
            return Some("M0".into());
        }
        if t.starts_with("M1") && !t[2..].chars().next().is_some_and(is_word) {
            return Some("M1".into());
        }
        if t.starts_with("M2") {
            return Some("M2".into());
        }
        if t.starts_with("M3") || t.contains("≥ M3") {
            return Some("M3".into());
        }
        if t.starts_with("M4") {
            return Some("M4".into());
        }
        match group {
            "51.1" => Some("M0".into()),
            "51.2" => Some("M1".into()),
            "51.3" => Some("M2".into()),
            "51.4" => Some("M3".into()),
            _ => None,
        }
    }

    fn arm_milestone(&self, gid: &str, arm: &str, group: &str) -> Option<String> {
        word_milestone(arm)
            .or_else(|| milestone_before(&self.definition(gid), arm, false))
            .or_else(|| self.gate_milestone(gid, group))
    }
}

fn is_gate_id(s: &str) -> bool {
    s.strip_prefix("GATE-").is_some_and(|r| {
        !r.is_empty()
            && !r.starts_with('-')
            && !r.ends_with('-')
            && r.bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-')
    })
}

/// Every row of §51, or every defect found.
pub fn extract(plan: &str) -> Result<Vec<Gate>, Vec<String>> {
    let p = Plan::new(plan);
    let mut gates = Vec::new();
    let mut errs = Vec::new();
    let mut seen = BTreeSet::new();
    let mut group = String::new();
    let mut on = false;
    for (i, l) in p.lines.iter().enumerate() {
        if l.starts_with("## 51. Gate register") {
            on = true;
            continue;
        }
        if on && l.starts_with("## ") && !l.starts_with("## 51.") {
            break;
        }
        if !on {
            continue;
        }
        if let Some(rest) = l.strip_prefix("### 51.") {
            group = format!("51.{}", rest.chars().next().unwrap_or('?'));
            continue;
        }
        if !l.starts_with("| GATE") {
            continue;
        }
        let at = format!("plan line {}", i + 1);
        let raw: Vec<&str> = l.trim().trim_matches('|').split('|').collect();
        if raw.len() < 6 {
            errs.push(format!("{at}: a gate row has 6 cells, not {}", raw.len()));
            continue;
        }
        let c: Vec<&str> = raw.iter().map(|x| x.trim()).collect();
        let pass = if raw.len() == 6 {
            c[4].to_string()
        } else {
            raw[4..raw.len() - 1].join("|").trim().to_string()
        };
        let (id, arm) = match c[0].split_once(" (") {
            Some((id, rest)) if rest.ends_with(')') => {
                (id.to_string(), Some(rest[..rest.len() - 1].to_string()))
            }
            _ => (c[0].to_string(), None),
        };
        if !is_gate_id(&id) {
            errs.push(format!("{at}: {id:?} is not a gate id"));
            continue;
        }
        let name = match &arm {
            Some(a) => format!("{id} ({a})"),
            None => id.clone(),
        };
        if !CLASSES.contains(&c[2]) {
            errs.push(format!(
                "{at}: {name} has class {:?}, not one of {CLASSES:?} (ADR-VER-08)",
                c[2]
            ));
        }
        if !RUNGS.contains(&c[3]) {
            errs.push(format!(
                "{at}: {name} has rung {:?}, not one of {RUNGS:?} (ADR-VER-01)",
                c[3]
            ));
        }
        for (what, v) in [
            ("section", c[1]),
            ("pass", pass.as_str()),
            ("fail", c[raw.len() - 1]),
        ] {
            if v.is_empty() {
                errs.push(format!("{at}: {name} has no {what}"));
            }
        }
        let milestone = match &arm {
            Some(a) => p.arm_milestone(&id, a, &group),
            None => p.gate_milestone(&id, &group),
        };
        let Some(milestone) = milestone else {
            errs.push(format!(
                "{at}: {name} has no milestone: its definition names none and §{group} has no default"
            ));
            continue;
        };
        if !seen.insert(name.clone()) {
            errs.push(format!("{at}: {name} is registered twice"));
        }
        gates.push(Gate {
            id,
            arm,
            group: group.clone(),
            section: c[1].to_string(),
            class: c[2].to_string(),
            rung: c[3].to_string(),
            milestone,
            pass,
            fail: c[raw.len() - 1].to_string(),
        });
    }
    if gates.is_empty() && errs.is_empty() {
        errs.push("no §51 gate rows found".into());
    }
    if errs.is_empty() {
        Ok(gates)
    } else {
        Err(errs)
    }
}

/// Every `GATE-…` id the plan names that the register lacks, with its first line. A family written `GATE-SUB-*`
/// stands for the registered gates with that prefix and is reported only when there are none.
pub fn undefined_references(plan: &str, gates: &[Gate]) -> Vec<String> {
    let known: BTreeSet<&str> = gates.iter().map(|g| g.id.as_str()).collect();
    let mut out = Vec::new();
    let mut reported = BTreeSet::new();
    for (n, l) in plan.split('\n').enumerate() {
        for (i, _) in l.match_indices("GATE-") {
            if l[..i]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-')
            {
                continue;
            }
            let raw: String = l[i..]
                .chars()
                .take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '-')
                .collect();
            let id = raw.trim_end_matches('-');
            if id.len() <= 5 {
                continue;
            }
            let family = raw.ends_with('-') && l[i + raw.len()..].starts_with('*');
            let (name, defined) = if family {
                let prefix = format!("{id}-");
                (
                    format!("{id}-*"),
                    known.iter().any(|k| k.starts_with(&prefix)),
                )
            } else {
                (id.to_string(), known.contains(id))
            };
            if defined || !reported.insert(name.clone()) {
                continue;
            }
            out.push(if family {
                format!(
                    "plan line {}: {name} names no gate in the gate register",
                    n + 1
                )
            } else {
                format!("plan line {}: {name} is not in the gate register", n + 1)
            });
        }
    }
    out
}

fn q(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

const TOML_HEAD: &str = "\
# The gate register (BD-008; plan §51, ADR-VER-08): every gate row with its arm, section, class, rung, milestone,
# pass arithmetic and on-fail consequence. Until the registry compiler exists (§60.3), the plan's §51 is the source:
# `xtask::gates` extracts it, and `cargo test -p xtask --test gate_register` fails while this file or
# crates/fwaste-core/src/gates.rs differs from the plan, printing the regenerated file. A row's milestone is the one
# its gate's own definition states (`**GATE-… (M1; …)**`); an arm's is the one its label or that definition names;
# otherwise its §51 group's.
";

/// `registries/gates.toml`.
pub fn render_toml(gates: &[Gate]) -> String {
    let mut out = String::from(TOML_HEAD);
    for g in gates {
        out.push_str("\n[[gate]]\n");
        out.push_str(&format!("id = {}\n", q(&g.id)));
        if let Some(a) = &g.arm {
            out.push_str(&format!("arm = {}\n", q(a)));
        }
        for (k, v) in [
            ("group", &g.group),
            ("section", &g.section),
            ("class", &g.class),
            ("rung", &g.rung),
            ("milestone", &g.milestone),
            ("pass", &g.pass),
            ("fail", &g.fail),
        ] {
            out.push_str(&format!("{k} = {}\n", q(v)));
        }
    }
    out
}

const RUST_HEAD: &str = "\
//! The gate register (BD-008; plan §51, ADR-VER-08): every gate row with its arm, section, class, rung, milestone,
//! pass arithmetic and on-fail consequence. Generated by `xtask::gates` from the plan; do not edit. `cargo test -p
//! xtask --test gate_register` fails while this file differs from the plan, and prints the regenerated file.

/// One row of the register. A gate evaluated in parts has one row per arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GateDef {
    pub id: &'static str,
    pub arm: Option<&'static str>,
    pub group: &'static str,
    pub section: &'static str,
    pub class: &'static str,
    pub rung: &'static str,
    pub milestone: &'static str,
    pub pass: &'static str,
    pub fail: &'static str,
}

/// The classes a row can have (ADR-VER-08).
pub const CLASSES: [&str; 4] = [\"exit\", \"cap\", \"review\", \"monitor\"];

/// The milestones a row can carry, in order; `standing` is a monitor with no milestone of its own.
pub const MILESTONES: [&str; 8] = [\"Week 1\", \"M0\", \"M1\", \"M1.5\", \"M2\", \"M3\", \"M4\", \"standing\"];

/// Every row of the register, in §51 order.
#[rustfmt::skip]
pub static GATES: &[GateDef] = &[
";

const RUST_TAIL: &str = "\
];

/// The register's rows for gate `id`: one, or one per arm.
pub fn rows(id: &str) -> impl Iterator<Item = &'static GateDef> + '_ {
    GATES.iter().filter(move |g| g.id == id)
}
";

/// `crates/fwaste-core/src/gates.rs`.
pub fn render_rust(gates: &[Gate]) -> String {
    let mut out = String::from(RUST_HEAD);
    for g in gates {
        let arm = match &g.arm {
            Some(a) => format!("Some({})", q(a)),
            None => "None".into(),
        };
        out.push_str(&format!(
            "    GateDef {{ id: {}, arm: {arm}, group: {}, section: {}, class: {}, rung: {}, milestone: {}, pass: {}, \
             fail: {} }},\n",
            q(&g.id),
            q(&g.group),
            q(&g.section),
            q(&g.class),
            q(&g.rung),
            q(&g.milestone),
            q(&g.pass),
            q(&g.fail)
        ));
    }
    out.push_str(RUST_TAIL);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn milestone_tokens_stand_as_words() {
        assert_eq!(word_milestone("M0 arm").as_deref(), Some("M0"));
        assert_eq!(word_milestone("M1.5 arm").as_deref(), Some("M1.5"));
        assert_eq!(word_milestone("dry run"), None);
        assert_eq!(word_milestone("XM1 arm"), None);
        assert_eq!(word_milestone("M10"), None);
        assert_eq!(
            milestone_before("M1 dry run; M2 exit; F5", "dry run", false).as_deref(),
            Some("M1")
        );
        assert_eq!(
            milestone_before("M1 dry run; M2 exit; F5", "exit", true).as_deref(),
            Some("M2")
        );
        assert_eq!(milestone_before("M2 exits", "exit", true), None);
    }
}
