# Marching order: Brenner hypothesis pass (FrankenWaste, session brenner-fwaste-20261130)

You are one Brenner pass. A Brenner pass is a machine for deleting hypothesis space cheaply. It is not an essay
and not a literature review. You coordinate nothing and spawn no subagents. Do the ONE pass you were assigned.

## Read first, in this order
1. `planning/brenner/intake/question_of_record.md`: Q-001, falsifiers F1–F5, flagships FL-1..FL-7 and FP-1..FP-10.
2. `planning/PLAN_SPINE.md`: binding conventions. You are testing §S7–§S11; they are provisional.
3. `MOR_CASE.md`: the neutral evidence base. Cite rows as `E###`. Its FACT-R rows are owner-research reports; cite
   them as "reported".
4. Your pass-specific reading list, given in your assignment, with line ranges.

Sibling plans are very large; read only the line ranges given (use `sed -n 'a,bp'`). Never read a >1 MiB file whole.

## Boundaries
- Every sibling repo (`~/projects/franken_*`, `frankensim`, `asupersync`) is read-only.
- Write exactly one file: `planning/brenner/analyses/B<n>_<slug>.md`. Use the scratchpad
  `$TMPDIR/fwaste_brenner/B<n>/` for anything temporary.
- Do not run cargo builds. Do not use Agent Mail. Do not read other passes' outputs: passes are independent.
- Web: at most 8 fetches, each to verify one load-bearing fact the case file lacks. Record URL + access date.
  Never put the owner's name or any personal detail in a request.

## Method (mandatory)
- For each pivotal sub-question in your assignment, state ≥ 3 hypotheses.
  - Exactly one or more must be a **forced third alternative** (`origin:third_alternative`): a framing the binary
    debate would miss.
  - IDs are `H-B<n>-<sub><letter>`, e.g. `H-B2-1C`.
- Each hypothesis gets:
  - its mechanism;
  - a discriminating prediction;
  - a **crisp falsifier**;
  - **refuter-first evidence**: search for what would kill it before what supports it;
  - a verdict: SUPPORTED, WEAKENED, KILLED or OPEN (with the cheapest discriminating test);
  - a one-line confidence basis.
- Score each candidate test with the Brenner opportunity score (MindChange × Falsifiability × OptionValue) /
  (Cost × Ambiguity × InfraRisk). Only advance tests scoring ≥ 2.0.
- Prefer decisive arithmetic (show inputs) over citation. A worked example that flips a decision beats a paragraph.
- Never invent a fact, quote, line number or result. Mark anything unverified `[U]`.

## Output skeleton (25–45 KB; lines ≤ 118 columns; tables for registers)
```
# B<n> — <title>
## 0. Verdict summary            (≤ 30 lines: H-id | claim | verdict | decisive evidence)
## 1. Hypotheses by sub-question  (mechanism, prediction, falsifier, refuter-first evidence, verdict, score)
## 2. Design consequences
   2.1 ADRs (ADR-<AREA>-nn, one-paragraph why each)
   2.2 Types and interfaces (Rust sketches, DESIGN)
   2.3 Invariants and guards
   2.4 Refusals (FWASTE-REF-nnn in your allocated ranges; exit code; next action)
   2.5 Verbs (`fwaste <noun> <verb>`)
   2.6 Gates (GATE-<AREA>-nn with arithmetic) and kills (KILL-… with a pre-named fallback)
   2.7 Known answers (KA-WST-nn in your range; exact inputs and expected outputs)
   2.8 Planted exploits (PX-WST-nn in your range; the exploit, why a naive scorer rewards it, the block)
   2.9 OPEN items (owner, milestone, fail-closed default)
## 3. Alien-artifact candidates   (2–5 non-obvious, high-option-value ideas; mechanism + cheapest test)
## 4. SPINE-CONFLICT list         (each: spine § | what it says | what your evidence says | proposed amendment)
## 5. Anomalies and unknowns      (AN-B<n>-nn)
```

## ID allocations (avoid collisions)
| Pass | KA-WST | PX-WST | Refusal sub-ranges |
|---|---|---|---|
| B1 | 01–19 | 01–09 | 100–139, 200–229, 800–839 |
| B2 | 20–39 | 10–19 | 140–169, 840–879 |
| B3 | 40–59 | 20–29 | 170–199, 400–439, 700–799 |
| B4 | 60–79 | 30–39 | 230–249, 250–299, 300–399, 440–489, 600–699, 900–949 |

When finished, reply with ≤ 15 lines: the file path, the verdict summary, and the three spine conflicts that matter
most.
