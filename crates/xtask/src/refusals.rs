//! The refusal registry (BD-014; plan §12, Appendix I).
//!
//! Until the registry compiler exists (BD-008, §60.3), the plan's Appendix I catalog is the source of truth.
//! [`extract`] reads it, [`render_toml`] writes `registries/refusals.toml`, and [`render_rust`] writes the static
//! table `fwaste-core` raises refusals from. The `refusal_registry` test keeps both files equal to the catalog.
//! [`lint`] applies GATE-CORE-02's static conditions. Its other two conditions, that each `cmd` next action runs
//! and exits 0 or 4 and that every registered verb has a refusal KA, need the verbs (BD-030) and are not checked
//! here.

use std::collections::BTreeSet;

pub const PLAN: &str = "COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md";
pub const TOML_PATH: &str = "registries/refusals.toml";
pub const RUST_PATH: &str = "crates/fwaste-core/src/registry.rs";

/// The programs a `cmd` next action may name.
const PROGRAMS: [&str; 3] = ["fwaste", "fwaste-verify", "fwaste-gaterun"];
const EXITS: [u8; 8] = [2, 3, 4, 5, 6, 7, 8, 9];
/// GATE-CORE-02: at most 25% of codes may have a `human` next action.
pub const HUMAN_CAP_PERCENT: usize = 25;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub lo: u16,
    pub hi: u16,
    pub area: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// The first `fwaste…` command in the next-action text, split into argv. `text` keeps the whole action.
    Cmd {
        argv: Vec<String>,
        text: String,
    },
    Human {
        text: String,
    },
}

impl Next {
    pub fn text(&self) -> &str {
        match self {
            Next::Cmd { text, .. } | Next::Human { text } => text,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub code: u16,
    pub exit: u8,
    pub condition: String,
    pub next: Next,
    pub part: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    pub blocks: Vec<Block>,
    pub refusals: Vec<Refusal>,
}

impl Catalog {
    pub fn block_of(&self, code: u16) -> Option<&Block> {
        self.blocks.iter().find(|b| b.lo <= code && code <= b.hi)
    }
}

fn cells(line: &str) -> Vec<String> {
    let inner = line.trim().trim_start_matches('|').trim_end_matches('|');
    inner.split('|').map(|c| c.trim().to_string()).collect()
}

fn parse_next(text: &str) -> Next {
    let mut rest = text;
    while let Some(open) = rest.find('`') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('`') else { break };
        let span = &after[..close];
        let argv: Vec<String> = span.split_whitespace().map(str::to_string).collect();
        if argv.first().is_some_and(|p| PROGRAMS.contains(&p.as_str())) {
            return Next::Cmd {
                argv,
                text: text.to_string(),
            };
        }
        rest = &after[close + 1..];
    }
    Next::Human {
        text: text.to_string(),
    }
}

/// Read Appendix I (blocks I.1, codes I.2) from the plan. Every malformed row is reported, not skipped.
pub fn extract(plan: &str) -> Result<Catalog, Vec<String>> {
    let lines: Vec<&str> = plan.lines().collect();
    let Some(start) = lines.iter().position(|l| l.starts_with("## Appendix I ")) else {
        return Err(vec!["the plan has no \"## Appendix I\" section".into()]);
    };
    let end = lines[start + 1..]
        .iter()
        .position(|l| l.starts_with("## "))
        .map_or(lines.len(), |p| start + 1 + p);

    let mut errors = Vec::new();
    let mut blocks = Vec::new();
    let mut refusals: Vec<Refusal> = Vec::new();
    for (i, line) in lines[start..end].iter().enumerate() {
        let n = start + i + 1;
        if !line.starts_with("| ") {
            continue;
        }
        let c = cells(line);
        let first = c[0].as_str();
        if let Some((lo, hi)) = first.split_once('–') {
            match (lo.parse::<u16>(), hi.parse::<u16>(), c.len()) {
                (Ok(lo), Ok(hi), 2) if lo <= hi => blocks.push(Block {
                    lo,
                    hi,
                    area: c[1].clone(),
                }),
                _ => errors.push(format!("line {n}: malformed block row")),
            }
            continue;
        }
        if first.len() != 3 || !first.bytes().all(|b| b.is_ascii_digit()) {
            continue; // header and separator rows
        }
        if c.len() != 4 {
            errors.push(format!(
                "line {n}: code {first} has {} cells, not 4",
                c.len()
            ));
            continue;
        }
        let code: u16 = first.parse().expect("three digits");
        let Ok(exit) = c[1].parse::<u8>() else {
            errors.push(format!("line {n}: code {code} has exit {:?}", c[1]));
            continue;
        };
        let parts: Vec<&str> = c[2].split(" → ").collect();
        if parts.len() != 2 || parts[0].is_empty() || parts[1].is_empty() {
            errors.push(format!(
                "line {n}: code {code} needs exactly one \"condition → next action\""
            ));
            continue;
        }
        if refusals.iter().any(|r| r.code == code) {
            errors.push(format!("line {n}: code {code} is defined twice"));
            continue;
        }
        refusals.push(Refusal {
            code,
            exit,
            condition: parts[0].to_string(),
            next: parse_next(parts[1]),
            part: c[3].clone(),
        });
    }
    if blocks.is_empty() {
        errors.push("Appendix I has no block table (I.1)".into());
    }
    if refusals.is_empty() {
        errors.push("Appendix I has no code table (I.2)".into());
    }
    if errors.is_empty() {
        refusals.sort_by_key(|r| r.code);
        Ok(Catalog { blocks, refusals })
    } else {
        Err(errors)
    }
}

/// GATE-CORE-02's static conditions on the catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lint {
    /// Structural defects: an exit outside 2–9, a code outside every block, a wording guard not exiting 3.
    pub defects: Vec<String>,
    pub total: usize,
    pub human: Vec<u16>,
    /// `cmd` actions whose argv still holds a `<placeholder>` the raising site must resolve.
    pub cmd_with_placeholders: usize,
}

impl Lint {
    pub fn human_percent(&self) -> f64 {
        100.0 * self.human.len() as f64 / self.total.max(1) as f64
    }
    pub fn human_cap_met(&self) -> bool {
        self.human.len() * 100 <= self.total * HUMAN_CAP_PERCENT
    }
    pub fn passes(&self) -> bool {
        self.defects.is_empty() && self.human_cap_met()
    }
}

pub fn lint(cat: &Catalog) -> Lint {
    let mut defects = Vec::new();
    let mut seen = BTreeSet::new();
    let mut human = Vec::new();
    let mut cmd_with_placeholders = 0;
    for r in &cat.refusals {
        if !seen.insert(r.code) {
            defects.push(format!("FWASTE-REF-{}: defined twice", r.code));
        }
        if !EXITS.contains(&r.exit) {
            defects.push(format!(
                "FWASTE-REF-{}: exit {} is not one of 2–9",
                r.code, r.exit
            ));
        }
        match cat.block_of(r.code) {
            None => defects.push(format!("FWASTE-REF-{}: in no block of I.1", r.code)),
            Some(b) if b.lo == 490 && r.exit != 3 => defects.push(format!(
                "FWASTE-REF-{}: a wording guard must exit 3, not {}",
                r.code, r.exit
            )),
            Some(_) => {}
        }
        match &r.next {
            Next::Human { .. } => human.push(r.code),
            Next::Cmd { argv, .. } => {
                if argv.iter().any(|a| a.contains('<')) {
                    cmd_with_placeholders += 1;
                }
            }
        }
    }
    Lint {
        defects,
        total: cat.refusals.len(),
        human,
        cmd_with_placeholders,
    }
}

fn toml_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c == '\u{7f}' => {
                out.push_str(&format!("\\u{:04X}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `registries/refusals.toml` (Appendix H.3 shape, with the next action typed).
pub fn render_toml(cat: &Catalog) -> String {
    let mut s = String::new();
    s.push_str(
        "# The refusal registry (BD-014). Generated from the plan's Appendix I by xtask::refusals; do not edit.\n\
         # Change the plan, then regenerate: `cargo test -p xtask --test refusal_registry` prints the new file.\n",
    );
    for b in &cat.blocks {
        s.push_str(&format!(
            "\n[[block]]\nlo = {}\nhi = {}\narea = {}\n",
            b.lo,
            b.hi,
            toml_str(&b.area)
        ));
    }
    for r in &cat.refusals {
        s.push_str(&format!(
            "\n[[refusal]]\ncode = {}\nexit = {}\npart = {}\ncondition = {}\n",
            r.code,
            r.exit,
            toml_str(&r.part),
            toml_str(&r.condition)
        ));
        match &r.next {
            Next::Cmd { argv, text } => {
                let argv: Vec<String> = argv.iter().map(|a| toml_str(a)).collect();
                s.push_str(&format!(
                    "next = {{ kind = \"cmd\", argv = [{}], text = {} }}\n",
                    argv.join(", "),
                    toml_str(text)
                ));
            }
            Next::Human { text } => {
                s.push_str(&format!(
                    "next = {{ kind = \"human\", text = {} }}\n",
                    toml_str(text)
                ));
            }
        }
    }
    s
}

/// The static table `fwaste-core` raises refusals from (`crates/fwaste-core/src/registry.rs`).
pub fn render_rust(cat: &Catalog) -> String {
    let mut s = String::new();
    s.push_str(
        "//! The refusal registry (BD-014): every code in the plan's Appendix I with its exit, condition and typed\n\
         //! next action. Generated by `xtask::refusals` from the plan; do not edit. `cargo test -p xtask --test\n\
         //! refusal_registry` fails while this file differs from the catalog, and prints the regenerated file.\n\
         \n\
         /// A registered next action.\n\
         #[derive(Debug, Clone, Copy, PartialEq, Eq)]\n\
         pub enum NextDef {\n\
         \x20   /// Run this argv. A `<placeholder>` is resolved from the refusal's evidence where it is raised.\n\
         \x20   Cmd {\n\
         \x20       argv: &'static [&'static str],\n\
         \x20       text: &'static str,\n\
         \x20   },\n\
         \x20   /// A step a human or the calling agent takes.\n\
         \x20   Human { text: &'static str },\n\
         }\n\
         \n\
         /// One registered refusal code.\n\
         #[derive(Debug, Clone, Copy, PartialEq, Eq)]\n\
         pub struct RefusalDef {\n\
         \x20   pub code: u16,\n\
         \x20   pub exit: u8,\n\
         \x20   pub part: &'static str,\n\
         \x20   pub condition: &'static str,\n\
         \x20   pub next: NextDef,\n\
         }\n\
         \n\
         /// The registered definition of `FWASTE-REF-<code>`.\n\
         pub fn lookup(code: u16) -> Option<&'static RefusalDef> {\n\
         \x20   REFUSALS.iter().find(|r| r.code == code)\n\
         }\n\
         \n\
         /// Every registered code, in code order.\n\
         #[rustfmt::skip]\n\
         pub static REFUSALS: &[RefusalDef] = &[\n",
    );
    for r in &cat.refusals {
        let next = match &r.next {
            Next::Cmd { argv, text } => {
                let argv: Vec<String> = argv.iter().map(|a| format!("{a:?}")).collect();
                format!(
                    "NextDef::Cmd {{ argv: &[{}], text: {:?} }}",
                    argv.join(", "),
                    text
                )
            }
            Next::Human { text } => format!("NextDef::Human {{ text: {text:?} }}"),
        };
        s.push_str(&format!(
            "    RefusalDef {{ code: {}, exit: {}, part: {:?}, condition: {:?}, next: {} }},\n",
            r.code, r.exit, r.part, r.condition, next
        ));
    }
    s.push_str("];\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAN_SNIPPET: &str = "intro\n\
## Appendix I — Refusal catalog\n\
\n\
| Block | Area |\n\
|---|---|\n\
| 100–199 | Domain |\n\
| 490–499 | Wording guards (exit 3) |\n\
| 900–949 | Twin |\n\
\n\
| Code | Exit | Refusal → next action | Part |\n\
|---|---|---|---|\n\
| 906 | 3 | t vs st vs cy without a declared AUF set → `fwaste robot-docs units` | II |\n\
| 100 | 3 | Bare \"ton\" → name the basis: st or t | II |\n\
| 490 | 3 | \"complies with\" → \"screened against <rule edition>; no compliance claim\" | II |\n\
\n\
## Appendix J — next\n\
| 101 | 3 | outside the appendix → ignored | II |\n";

    #[test]
    fn the_catalog_is_read_typed_and_sorted() {
        let cat = extract(PLAN_SNIPPET).unwrap();
        assert_eq!(cat.blocks.len(), 3);
        let codes: Vec<u16> = cat.refusals.iter().map(|r| r.code).collect();
        assert_eq!(codes, [100, 490, 906]);
        assert_eq!(
            cat.refusals[2].next,
            Next::Cmd {
                argv: vec!["fwaste".into(), "robot-docs".into(), "units".into()],
                text: "`fwaste robot-docs units`".into()
            }
        );
        assert!(matches!(cat.refusals[0].next, Next::Human { .. }));
        assert_eq!(cat.refusals[0].condition, "Bare \"ton\"");
        let l = lint(&cat);
        assert!(l.defects.is_empty(), "{:?}", l.defects);
        assert_eq!(l.human, [100, 490]);
        assert!(!l.human_cap_met(), "2 of 3 human is over 25%");
    }

    #[test]
    fn malformed_rows_are_reported_not_skipped() {
        for (bad, want) in [
            ("| 102 | x | a → b | II |", "exit"),
            ("| 102 | 3 | no arrow here | II |", "exactly one"),
            ("| 102 | 3 | a → b → c | II |", "exactly one"),
            ("| 102 | 3 | a → b |", "cells"),
            ("| 906 | 3 | again → `fwaste x` | II |", "defined twice"),
        ] {
            let plan =
                PLAN_SNIPPET.replace("\n\n## Appendix J", &format!("\n{bad}\n\n## Appendix J"));
            let errs = extract(&plan).unwrap_err();
            assert!(
                errs.iter().any(|e| e.contains(want)),
                "{bad}: expected {want:?} in {errs:?}"
            );
        }
        assert!(extract("no appendix").is_err());
    }

    #[test]
    fn planted_structural_defects_are_caught() {
        let mut cat = extract(PLAN_SNIPPET).unwrap();
        cat.refusals[1].exit = 4; // a wording guard that does not exit 3
        cat.refusals[0].exit = 1; // exit 1 is never used (ADR-CORE-09)
        cat.refusals.push(Refusal {
            code: 777,
            exit: 3,
            condition: "c".into(),
            next: Next::Human { text: "n".into() },
            part: "II".into(),
        });
        let l = lint(&cat);
        assert_eq!(l.defects.len(), 3, "{:?}", l.defects);
        assert!(!l.passes());
    }

    #[test]
    fn the_cap_is_twenty_five_percent_inclusive() {
        let mut cat = extract(PLAN_SNIPPET).unwrap();
        for (i, r) in cat.refusals.iter_mut().enumerate() {
            r.next = Next::Cmd {
                argv: vec!["fwaste".into(), format!("v{i}")],
                text: String::new(),
            };
        }
        cat.refusals.push(Refusal {
            code: 101,
            exit: 3,
            condition: "c".into(),
            next: Next::Human { text: "n".into() },
            part: "II".into(),
        });
        assert!(lint(&cat).human_cap_met(), "1 of 4 is exactly 25%");
        cat.refusals.push(Refusal {
            code: 102,
            exit: 3,
            condition: "c".into(),
            next: Next::Human { text: "n".into() },
            part: "II".into(),
        });
        assert!(!lint(&cat).human_cap_met(), "2 of 5 is 40%");
    }

    #[test]
    fn rendered_toml_parses_back_to_the_catalog() {
        let cat = extract(PLAN_SNIPPET).unwrap();
        let v: toml::Value = toml::from_str(&render_toml(&cat)).unwrap();
        let rs = v["refusal"].as_array().unwrap();
        assert_eq!(rs.len(), 3);
        assert_eq!(rs[0]["condition"].as_str(), Some("Bare \"ton\""));
        assert_eq!(rs[2]["next"]["kind"].as_str(), Some("cmd"));
        assert_eq!(rs[2]["next"]["argv"][1].as_str(), Some("robot-docs"));
    }
}
