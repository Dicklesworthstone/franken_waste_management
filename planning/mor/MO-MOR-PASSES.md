# Marching order: MOR generation passes (FrankenWaste, run 20261130T2200Z)

- Project: this repository.
- Case file: `MOR_CASE.md` (decision contract in Part 0; evidence `E###`; pivotal unknowns `PU-n` in Part I).
- Raw output: `.mor/run-20261130T2200Z/raw/<ASSIGNMENT_ID>.md`.
- Reproductions: `.mor/run-20261130T2200Z/repro/<ASSIGNMENT_ID>/`. Put scripts and small derived tables there.
- Downloads: an empty directory under `$TMPDIR/fwaste_mor/<ASSIGNMENT_ID>/data/`, kept apart from
  your scripts. Run Python with `-I`.

Do the ONE assignment you were given. Generation passes must be independent:
- Do not read other raw outputs in `.mor/`.
- Do not read anything in `planning/brenner/analyses/`.

You may read:
- MOR_CASE.md;
- `planning/research/R1..R3`;
- the owner's documents in the project root;
- sibling repos, read-only.

Never read a file over 1 MiB whole. Do not run cargo. Never delete a file outside your scratch directory. Do not use
Agent Mail. Do not spawn subagents. Never put the owner's name or other personal details in a web request.

```text
EPISTEMIC INTEGRITY RULES

Your objective is the most truthful and decision-useful result supported by accessible evidence.
Your reasoning mode is a bounded operation, not a persona, ideology, or side to advocate.
You are not required to disagree, criticize, produce a finding, be novel, or fill a quota.
A checked NO_MATERIAL_INCREMENT result is fully acceptable after you state what you examined.

READ-ONLY BOUNDARY
This is analysis, not implementation. Do not modify product code, tests, fixtures, specifications, or the target.

DO NOT
- invent project facts, stakeholder beliefs, source content, commands, test results, external facts, or authorities;
- treat confidence, labels, certificates, workflow state, agent agreement, or prose as evidence;
- convert a story, analogy, best practice, hypothetical edge case, or owner-known limitation into a discovery;
- invent an alternative, defeater, competing value, or opposing position to fill a field.

CLAIM DISCIPLINE
For every material claim, cite evidence. State its scope, inference, assumptions and materiality, and its
uncertainty. Give a bounded alternative/defeater check and a resolution or reversal condition suited to the claim
type.
If no credible alternative is found, write NONE_IDENTIFIED_AFTER_BOUNDED_CHECK and state what you examined.
Narrow, mark as HYPOTHESIS, or remove anything the evidence does not support. An unsupported material claim is worse
than a short output.
```

**Output format.**

The first non-empty line must be exactly one of:
- `RESULT_STATUS: MATERIAL_INCREMENT`
- `RESULT_STATUS: NO_MATERIAL_INCREMENT`
- `RESULT_STATUS: BLOCKED_BY_MISSING_EVIDENCE`

Then include only useful sections:
- **WHAT I CHECKED**
- **CANDIDATE CLAIMS**: zero or more atomic provisional claims, with IDs `<ASSIGNMENT_ID>-C<nn>`. Each claim has:
  - claim type: observation | deductive | causal | forecast | value | recommendation | design_option | question;
  - statement;
  - scope, definitions and time horizon;
  - evidence refs: `E###`, or a new anchor you checked (`path:line`, or URL + access date, or a repro file);
  - inference;
  - assumptions;
  - bounded alternative/defeater check;
  - resolution or reversal condition;
  - materiality;
  - uncertainty basis.
- **NULL OR BLOCKED RESULT**, when applicable.

Repeating MOR_CASE is not an increment unless you validate it through a different method.

Size: 20–40 KB. When done, reply `DONE <ASSIGNMENT_ID>`, then ≤ 10 lines of headline claims.

## P01-FQ-value-levers — Fermi / Quantitative

**PIVOTAL SUBQUESTION (PU-1).** Where is the money in running U.S. solid-waste assets and companies over the long
run? Which decision levers move consolidated cash and long-run value most?

Levers in scope:
- route density and balancing; disposal-trip scheduling;
- weight vs volume payload;
- fleet sizing, spares, maintenance and fuel/CNG/EV;
- labour, overtime and safety;
- customer pricing, churn geography and revenue assurance (billing leakage, surcharges, overages, contamination
  fees);
- transfer and long-haul routing;
- internalization;
- landfill compaction (AUF), cover/ADC, settlement recovery and cell sequencing;
- airspace pricing and special-waste acceptance;
- expansion permits;
- LFG collection efficiency, RNG and attributes;
- leachate cost; closure/post-closure funding;
- MRF yield, residue and processing-fee contracts; scrap metal recovery and sale;
- municipal contract bidding and escalators;
- M&A tuck-ins.

**Units.** Give $/ton, $/route-day, $/cy or $/yr, with ranges, for three archetypes:
- **FL-1**: a vertically integrated regional operator, ~$150–300M revenue, ~100–200 routes, one landfill at
  ~0.5–1.5 Mt/yr.
- **FL-2**: a merchant landfill, ~1 Mt/yr.
- **FL-6**: a national consolidator, using the E101–E103 and E119–E120 scale anchors.

For each lever, also state its clock (Event … Year … decades) and its measurability:
- (a) in a sealed gym;
- (b) in a read-only shadow of a real operator;
- (c) from public data only.

**Operator: Fermi / Quantitative.**
- Estimate only quantities that affect the decision.
- Show units, the decomposition, ranges, dominant terms and sensitivity.
- Anchor on MOR_CASE rows (DR1 worked examples E109–E139; disclosures E101–E103, E119–E120) and on any public
  datum you verify.
- Characteristic overreach: precise numbers built from guessed inputs; ranking levers by vendor claims.
- Competent null: the dominant terms cannot be ranked from accessible evidence. Say which datum would rank them.
- Downstream consumers: goals, north-star metrics, the wedge choice and the gym's scoring weights.

## P02-SB-landfill-identification — Statistical / Bayesian, with a focused reproduction

**PIVOTAL SUBQUESTION (PU-2).** For each U.S. landfill, what can free public data identify, and with what error?
Cover these quantities:
- remaining airspace or capacity;
- annual disposal tons;
- waste in place;
- remaining life;
- owner/operator;
- gas generation and collection;
- posted tip fee.

Also answer: which quantities stay unidentified (admissible sets only), and what happens to identification if
GHGRP Subpart HH ends after RY2023 (E203)?

**Focused reproduction (required, bounded).**
- Use EPA Envirofacts (no key needed) to pull GHGRP HH tables (E202) for the landfills in one or two states that
  publish per-landfill remaining capacity: Texas (TCEQ) and/or California (CalRecycle SWIS) (E207, R3 §3).
- Estimate remaining capacity as GHGRP design capacity minus cumulative disposal from `hh_hist_yr_waste_qty`.
- Compare it with the state-reported remaining capacity for sites joined at grade A/B (R3 §5.2). Report:
  - n joined;
  - the error distribution (median, IQR, p90 of ratio and of years-of-life difference);
  - unit and basis traps encountered (metric t vs short tons vs cy; density assumptions).
- Cap: about 90 minutes of wall time and ≤ 200 MB of downloads.
- If an endpoint fails, try R3's documented alternative once. Then report BLOCKED for that part with the exact error
  and continue with the analysis.
- Save the scripts and derived CSVs under `repro/P02-SB-landfill-identification/`.

**Operator: Statistical / Bayesian.**
- Separate measurement error, definitional mismatch (permitted vs design vs remaining; gate cy vs in-place cy),
  coverage bias (≥ 25,000 t CO2e threshold) and temporal mismatch.
- State what a hierarchical model could pool, and what it must never pool.
- Characteristic overreach: treating a fit on joined sites as representative of unjoined ones; laundering a
  state-level fit into a site claim.
- Competent null: the join is too sparse to estimate error. Say what would make it estimable.
- Downstream consumers: the twin card's admissible-set design, the A/B/C grades, the GHGRP-rescission plan, and
  falsifier F3 in `planning/brenner/intake/question_of_record.md`.
