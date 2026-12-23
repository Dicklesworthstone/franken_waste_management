//! Wording guards 490–497 (plan §12.4, ADR-CORE-10): scan human-readable output for phrases that would assert a
//! no-claim flag (490–496) or state a forecast as certain (497), and refuse them with the registry's rewrite as the
//! next action.
//!
//! The guards are a presentation aid, never the authority boundary: the flags themselves are zero-sized `false`
//! types in `fwaste-wire::noclaim`. Matching is on lower-cased word sequences, so "Complies with" and "complies
//! with" are one phrase, and spans are byte offsets into the original text. Two disclaimer forms do not count:
//! a phrase directly after "no" ("no guarantee") or after "not a"/"not an" ("not an emissions report"), which is
//! how the registry's own rewrites read. A bare "not" still counts: "not in compliance" is a compliance
//! determination too.
//!
//! The rules read the plan's phrase lists (Appendix I, 490–497) with two narrowings, because the bare words would
//! refuse ordinary text: 493's "report" counts only next to "emissions" ("emissions report", "reported total
//! emissions"), and 497's "will" only before a quantity verb, "be" with a number, or an end state ("will reach",
//! "will be 4.2", "will be full"). "Guarantee" counts in any form. Rules beyond the lists ("compliant", "approved
//! for disposal", "overbilled") cover the same claims in other words.
//!
//! The M0 corpus is 40 seeded sentences (GATE-CORE-03: recall 1.0, precision ≥ 0.9); M1 grows it to 200 drawn
//! from real envelopes.

use crate::refusal::{RefCode, Refusal};

#[derive(Debug, Clone, Copy)]
enum Pat {
    Word(&'static str),
    Any(&'static [&'static str]),
    /// A token starting with a digit: "4.2", "3,100,000", "2031".
    Num,
}

use Pat::{Any, Num, Word};

struct Rule {
    code: RefCode,
    pattern: &'static [Pat],
}

const RULES: &[Rule] = &[
    // 490: regulatory compliance claims.
    Rule {
        code: RefCode::Ref490,
        pattern: &[Any(&["complies", "comply", "complied"]), Word("with")],
    },
    Rule {
        code: RefCode::Ref490,
        pattern: &[Word("in"), Word("compliance")],
    },
    Rule {
        code: RefCode::Ref490,
        pattern: &[Word("compliant")],
    },
    // 491: engineering sign-off.
    Rule {
        code: RefCode::Ref491,
        pattern: &[Any(&["certified", "certifies", "certify"])],
    },
    Rule {
        code: RefCode::Ref491,
        pattern: &[Word("engineered")],
    },
    Rule {
        code: RefCode::Ref491,
        pattern: &[Word("safe"), Word("factor")],
    },
    // 492: a point capacity in disclosure tone.
    Rule {
        code: RefCode::Ref492,
        pattern: &[
            Word("remaining"),
            Any(&["capacity", "airspace"]),
            Any(&["is", "of", "equals"]),
            Num,
        ],
    },
    Rule {
        code: RefCode::Ref492,
        pattern: &[
            Word("remaining"),
            Any(&["capacity", "airspace"]),
            Word("is"),
            Any(&["about", "approximately", "roughly"]),
            Num,
        ],
    },
    // 493: emissions reports.
    Rule {
        code: RefCode::Ref493,
        pattern: &[
            Word("emissions"),
            Any(&[
                "are", "were", "total", "totaled", "totalled", "equal", "equalled",
            ]),
        ],
    },
    Rule {
        code: RefCode::Ref493,
        pattern: &[Word("emissions"), Any(&["report", "reports"])],
    },
    Rule {
        code: RefCode::Ref493,
        pattern: &[
            Any(&["report", "reports", "reported", "reporting"]),
            Any(&["our", "the", "its", "these", "total"]),
            Word("emissions"),
        ],
    },
    // 494: waste acceptance determinations.
    Rule {
        code: RefCode::Ref494,
        pattern: &[Word("acceptable"), Word("waste")],
    },
    Rule {
        code: RefCode::Ref494,
        pattern: &[Any(&["non-hazardous", "nonhazardous"])],
    },
    Rule {
        code: RefCode::Ref494,
        pattern: &[Word("non"), Word("hazardous")],
    },
    Rule {
        code: RefCode::Ref494,
        pattern: &[
            Any(&["acceptable", "approved"]),
            Word("for"),
            Any(&["disposal", "acceptance", "landfilling"]),
        ],
    },
    // 495: competition-law clearance.
    Rule {
        code: RefCode::Ref495,
        pattern: &[Word("lawful")],
    },
    Rule {
        code: RefCode::Ref495,
        pattern: &[Word("cleared")],
    },
    Rule {
        code: RefCode::Ref495,
        pattern: &[Word("safe"), Any(&["harbour", "harbor"])],
    },
    // 496: billing entitlement determinations.
    Rule {
        code: RefCode::Ref496,
        pattern: &[
            Any(&[
                "customer",
                "customers",
                "hauler",
                "haulers",
                "generator",
                "you",
                "they",
            ]),
            Any(&["owes", "owe"]),
        ],
    },
    Rule {
        code: RefCode::Ref496,
        pattern: &[Any(&[
            "overcharged",
            "over-charged",
            "overbilled",
            "over-billed",
        ])],
    },
    // 497: certainty applied to a forecast.
    Rule {
        code: RefCode::Ref497,
        pattern: &[
            Word("will"),
            Any(&[
                "reach", "exceed", "rise", "fall", "increase", "decrease", "decline", "grow",
                "double", "triple", "total", "hit", "fill", "drop", "climb", "deplete", "run",
            ]),
        ],
    },
    Rule {
        code: RefCode::Ref497,
        pattern: &[
            Word("will"),
            Word("be"),
            Any(&["full", "exhausted", "closed", "depleted"]),
        ],
    },
    Rule {
        code: RefCode::Ref497,
        pattern: &[Word("will"), Word("be"), Num],
    },
    Rule {
        code: RefCode::Ref497,
        pattern: &[Any(&["guarantee", "guarantees", "guaranteed"])],
    },
];

/// One guarded phrase found in a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuardHit {
    pub code: RefCode,
    /// Byte offsets of the phrase in the scanned text.
    pub start: usize,
    pub end: usize,
}

impl GuardHit {
    pub fn phrase<'a>(&self, text: &'a str) -> &'a str {
        &text[self.start..self.end]
    }
}

struct Token {
    norm: String,
    start: usize,
    end: usize,
    /// A disclaimer can reach an adjacent phrase, never the next sentence or line.
    follows_word: bool,
}

/// Words joined by an inner `-` or `'`, and numbers with inner `.` or `,` ("non-hazardous", "3,100,000").
fn tokens(text: &str) -> Vec<Token> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut out = Vec::new();
    let mut i = 0;
    let mut previous_end = 0;
    while i < chars.len() {
        if !chars[i].1.is_alphanumeric() {
            i += 1;
            continue;
        }
        let start = chars[i].0;
        let mut j = i + 1;
        while j < chars.len() {
            let c = chars[j].1;
            let next_alnum = chars.get(j + 1).is_some_and(|&(_, n)| n.is_alphanumeric());
            let joins = match c {
                c if c.is_alphanumeric() => true,
                '-' | '‐' | '‑' | '\'' | '’' => next_alnum,
                '.' | ',' => {
                    chars[j - 1].1.is_ascii_digit()
                        && chars.get(j + 1).is_some_and(|&(_, n)| n.is_ascii_digit())
                }
                _ => false,
            };
            if !joins {
                break;
            }
            j += 1;
        }
        let end = chars.get(j).map_or(text.len(), |&(b, _)| b);
        out.push(Token {
            norm: text[start..end].to_lowercase().replace(['‐', '‑'], "-"),
            start,
            end,
            follows_word: previous_end != 0
                && text[previous_end..start]
                    .chars()
                    .all(|c| matches!(c, ' ' | '\t' | '\u{a0}' | '\u{202f}')),
        });
        previous_end = end;
        i = j;
    }
    out
}

fn matches(p: Pat, t: &Token) -> bool {
    match p {
        Word(w) => t.norm == w,
        Any(ws) => ws.contains(&t.norm.as_str()),
        Num => t.norm.starts_with(|c: char| c.is_ascii_digit()),
    }
}

fn disclaimed(toks: &[Token], i: usize) -> bool {
    let prev = |k: usize| i.checked_sub(k).map(|j| toks[j].norm.as_str());
    toks[i].follows_word
        && (prev(1) == Some("no")
            || (prev(2) == Some("not")
                && matches!(prev(1), Some("a" | "an"))
                && toks[i - 1].follows_word))
}

/// Whether `rule` matches the tokens starting at `i`, outside a disclaimer.
fn rule_matches_at(rule: &Rule, toks: &[Token], i: usize) -> bool {
    let n = rule.pattern.len();
    i + n <= toks.len()
        && !disclaimed(toks, i)
        && rule
            .pattern
            .iter()
            .zip(&toks[i..i + n])
            .all(|(&p, t)| matches(p, t))
}

/// Every guarded phrase in `text`, in text order, using only the rules of `codes`.
pub fn scan_codes(text: &str, codes: &[RefCode]) -> Vec<GuardHit> {
    let toks = tokens(text);
    let mut hits: Vec<GuardHit> = Vec::new();
    for i in 0..toks.len() {
        // Only this token can have duplicate hits at the current byte offset.
        let first_here = hits.len();
        for rule in RULES.iter().filter(|r| codes.contains(&r.code)) {
            if rule_matches_at(rule, &toks, i) {
                let hit = GuardHit {
                    code: rule.code,
                    start: toks[i].start,
                    end: toks[i + rule.pattern.len() - 1].end,
                };
                if !hits[first_here..].iter().any(|h| h.code == hit.code) {
                    hits.push(hit);
                }
            }
        }
    }
    hits
}

/// Every guarded phrase in `text`.
pub fn scan(text: &str) -> Vec<GuardHit> {
    scan_codes(text, &RefCode::WORDING)
}

/// Refuse `text` at its first guarded phrase: exit 3, the guard's code, a cause naming the guarded phrasing, the
/// phrase and its byte span as evidence, and the registry's rewrite as the next action.
pub fn check(text: &str) -> Result<(), Refusal> {
    match scan(text).first() {
        None => Ok(()),
        Some(h) => {
            let mut r = Refusal::new(
                h.code,
                format!(
                    "wording guard: {:?} matches {}",
                    h.phrase(text),
                    h.code.def().condition
                ),
            );
            r.evidence = vec![format!(
                "phrase {:?} at bytes {}..{}",
                h.phrase(text),
                h.start,
                h.end
            )];
            Err(r)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_keep_inner_joiners_and_byte_spans() {
        let text = "Ö: non-hazardous, 3,100,000 cy; it's 4.2.";
        let t: Vec<&str> = tokens(text).iter().map(|t| &text[t.start..t.end]).collect();
        assert_eq!(t, ["Ö", "non-hazardous", "3,100,000", "cy", "it's", "4.2"]);
    }

    #[test]
    fn disclaimers_are_not_hits_but_a_bare_not_is() {
        assert!(scan("Modelled estimate; not an emissions report.").is_empty());
        assert!(scan("There is no guarantee of tonnage.").is_empty());
        let h = scan("The cell is not in compliance with its permit.");
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].code, RefCode::Ref490);
        for prefix in ["No. ", "No! ", "No\n", "No: ", "Not an. "] {
            assert_eq!(
                scan(&format!("{prefix}Emissions report."))[0].code,
                RefCode::Ref493
            );
        }
        assert!(scan("Not an\u{a0}emissions report.").is_empty());
    }

    #[test]
    fn typeset_hyphens_preserve_the_original_span_and_repeated_hits() {
        for phrase in ["NON‑HAZARDOUS", "non‐hazardous", "non hazardous"] {
            let text = format!("À: {phrase}. {phrase}.");
            let hits = scan(&text);
            assert_eq!(hits.len(), 2);
            for h in hits {
                assert_eq!(h.code, RefCode::Ref494);
                assert_eq!(h.phrase(&text), phrase);
            }
        }
    }

    /// Labelled sentences for the rules the M0 corpus leaves unexercised.
    const EXTRA: &[(u16, &str)] = &[
        (492, "Remaining capacity is about 4 million cy."),
        (493, "We reported total emissions of 41,000 tCO2e."),
        (494, "This material is non hazardous."),
        (497, "Tonnage will be 1.3 million tons in 2028."),
    ];

    fn fires(rule: &Rule, sentence: &str) -> bool {
        let t = tokens(sentence);
        (0..t.len()).any(|i| rule_matches_at(rule, &t, i))
    }

    fn uncovered<'a>(rules: &'a [Rule], labelled: &[(u16, &str)]) -> Vec<&'a Rule> {
        rules
            .iter()
            .filter(|r| {
                !labelled
                    .iter()
                    .any(|&(code, s)| code == r.code.number() && fires(r, s))
            })
            .collect()
    }

    #[test]
    fn every_rule_fires_on_a_sentence_labelled_with_its_guard() {
        let corpus: Vec<(u16, &str)> = include_str!("../tests/fixtures/wording_corpus_m0.tsv")
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let (label, s) = l.split_once('\t')?;
                Some((label.parse().ok()?, s))
            })
            .collect();
        assert_eq!(corpus.len(), 26, "the corpus's labelled positives");
        // The corpus alone leaves exactly the rules EXTRA covers, so EXTRA hides nothing else.
        assert_eq!(uncovered(RULES, &corpus).len(), EXTRA.len());
        let all = [corpus.as_slice(), EXTRA].concat();
        let dead: Vec<String> = uncovered(RULES, &all)
            .iter()
            .map(|r| format!("{} {:?}", r.code, r.pattern))
            .collect();
        assert!(
            dead.is_empty(),
            "rules no labelled sentence exercises: {dead:?}"
        );
        // A planted dead rule (a misspelt word) is caught.
        let typo = [Rule {
            code: RefCode::Ref490,
            pattern: &[Word("complys"), Word("with")],
        }];
        assert_eq!(uncovered(&typo, &all).len(), 1);
    }

    #[test]
    fn spans_are_byte_exact_after_multibyte_text() {
        let text = "Größe — the cell Complies With the liner rule";
        let h = scan(text);
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].phrase(text), "Complies With");
    }
}
