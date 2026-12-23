# COMPREHENSIVE PLAN FOR FRANKENWASTE: a bottom-up waste-enterprise simulator, national landfill twin and agent gym

**Version 1.2 (external deep review integrated)** · planning date 2026-11-30 · status: plan only, no code yet

FrankenWaste is a bottom-up simulation system, public-evidence digital twin and agent gym for the whole waste
enterprise:
- collection routes and truck fleets;
- transfer stations;
- recycling facilities;
- scrap-metal recovery and sale;
- landfills, airspace and tipping fees;
- landfill gas and leachate;
- closure;
- markets, capital and accounting.

It is built so AI agents can run a waste company end to end in simulation. Agents are scored on long-run value, not
on this quarter's cash. Every claim carries its evidence, and every refusal teaches the next step. It builds on
asupersync and the franken suite, takes franken_mining and franken_aggregates as its worked examples, and adds
waste materials to FrankenSim's materials database.

## Part 0 — Document control

### 0.1 How to read this plan

**Labels.**
- **FACT:** sourced, with an `E###` evidence row or a citation.
- **DESIGN:** a decision of this plan.
- **HYPOTHESIS:** believed and testable, with a named test.
- **TARGET:** a goal number to be re-derived from measurement.
- **OPEN:** undecided, with owner, due milestone and fail-closed default.
- **[U]:** unverified at the planning date.

**Anchors.**
- `E###` is an evidence row in `MOR_CASE.md` (Appendix J).
- `C###` is an audited claim in `MOR_CLAIMS.jsonl` (Appendix C).
- `H-Bn-…` is a Brenner hypothesis (Appendix A).
- `ADJ-nn` is an adjudication ruling, which governs on conflict (Appendix A.2).
- `X1-…` is a cross-family cross-examination finding.
- `IW-nn` is an idea-wizard item (Appendix B).
- `L1..L22` are lessons from the sibling projects (§7).
- `review Rnn`, `Xnn`, `Enn`, `Pnn`, `Ann` is an item of the external deep review; Appendix L gives each one's
  disposition. Two digits distinguish them from `E###` evidence rows, and the word "review" from the MOR passes
  P01 and P02.

**ID families.**

| Family | Form | Example |
|---|---|---|
| Goals, non-goals, anti-goals | `GOAL-n`, `NONGOAL-n`, `ANTI-n` | ANTI-4 |
| Bets | `BET-n` | BET-2 |
| Decisions | `ADR-<AREA>-nn` (index in §0.3) | ADR-TWIN-13 |
| Invariants, guards | `INV-P<n>`, `INV-<AREA>-n`; `G-<NAME>-n` | INV-TWIN-1 |
| Refusals | `FWASTE-REF-nnn`, blocks in Appendix I | FWASTE-REF-904 |
| Gates, kills | `GATE-<AREA>-nn` (§51); `KILL-<AREA>-<NAME>` (§52) | GATE-TWIN-01 |
| Open items | `OPEN-<AREA>-n` (§54) | OPEN-WALL-1 |
| Risks, pre-mortem | `RISK-nn`, `PM-n` (§53) | PM-9 |
| Known answers, exploits | `KA-WST-nn`, `KAT-W<n>`; `PX-WST-nn` (Appendix K) | KA-WST-61 |
| Exact oracles, positive baselines | `OR-WST-nn`, `PB-nn` (Appendix K.6) | OR-WST-05 |
| Gate classes | `exit`, `cap`, `review`, `monitor` (ADR-VER-08; §51 Class column) | exit |
| External-review items | `R01..R11`, `X01..X12`, `E01..E39`, `P01..P31`, `A01..A25` (Appendix L) | review E09 |
| Formats | `FMT-<NAME>-n` | FMT-ENV-1 |
| Upstream asks | `UA-FSIM-Wnn`, `UA-FA-WM-nn` (§47, §49) | UA-FA-WM-18 |
| Work packages, beads | `WP-nn`, `BD-nnn` (§56, §57) | BD-084 |
| Milestones | `M0` month 3 · `M1` month 6 · `M1.5` month 9 · `M2` month 12 · `M3` month 18 · `M4` month 24 (§55) | M1 |
| Flagships, programs | `FL-1..7` archetypes; `FP-1..10` programs (§6) | FL-2 |

**Section template.** Every subsystem section follows the same order:
1. what it owns and the decisions it serves, with base rates as FACT;
2. verdicts on method;
3. decisions (ADRs) with their why;
4. types (Rust sketches, DESIGN);
5. invariants and guards;
6. refusals;
7. verbs;
8. gates and kills;
9. OPEN;
10. what it does not claim.

**Reading paths.**
- **An implementing agent** reads:
  - Part 0;
  - §1–§7 (what and why);
  - Part VI (how it is built);
  - §55–§57;
  - the section its bead names.
  The bead table says which gate closes the bead.
- **An operator or investor** reads:
  - Part I;
  - §25 (airspace and λ);
  - §30 (markets);
  - Part IV (the twin);
  - §42 (how agents are scored).
- **A reviewer** reads:
  - Part I;
  - Part VII (every gate, kill and open question);
  - Appendices A, C, K and L (the disposition of the external review).

**Precedence.** A section governs its register rows. An ADJ ruling governs the Brenner pass it amends. This
document governs the planning artifacts it was compiled from.

### 0.2 How this plan was produced

The skills were used in the requested order. Each produced a file that later stages cite:

| Stage | Method | Artifact |
|---|---|---|
| 1. Study the model projects | Direct reading of franken_mining, franken_aggregates and franken_accounting plans; FrankenSim and its matdb; asupersync | `MOR_CASE.md` evidence rows E001–E6xx |
| 2. Targeted research | Three research memos: FrankenSim matdb for waste; FA as book of record; free US/Canada landfill data | `planning/research/R1–R3` |
| 3. Modes of reasoning | Decision contract, neutral case, two targeted passes (P01 value levers, P02 twin bench on TX/CA data), independent audit, validated run | `MOR_CLAIMS.jsonl`, MOR report, `.mor/run-20261130T2200Z/` |
| 4. Brenner method | Four domain passes (B1 material and airspace; B2 collection, fleet, transfer, MRF, scrap; B3 markets, money, capital; B4 twin, gym, agency, wedge), one cross-family cross-exam (X1), lead adjudication ADJ-01..28 | `planning/brenner/analyses/` |
| 5. Idea wizard | 30 → 5 → 15 ideas, each mapped to a section, bead and gate | `planning/idea_wizard/IW_30_5_15.md` |
| 6. Planning workflow | Spine v0.2, then Parts I–VIII and appendices written against the spine; Part IX added in v1.2 | `planning/PLAN_SPINE.md`, `planning/plan_parts/` |
| 7. Fresh-eyes review | {{REVIEW_STAGE}} | {{REVIEW_ARTIFACT}} |
| 8. External deep review | Another model's review of economics, physical operations, architecture and repository pins (R01–R11, X01–X12, E01–E39, P01–P31, A01–A25), integrated in place in v1.2; every item dispositioned | `planning/reviews/EXT-1_deep_review_2026-11-30.md`; Appendix L |

**Token and agent budget.** The user asked for restraint after earlier runs that used dozens of subagents. This plan
used:
{{AGENT_COUNT}}

The lead did all synthesis, adjudication and writing. No swarm ran.

**Brennerbot defaults.** The Brenner skill's Phase 0 options were set to defaults, not asked:
- file-based coordination instead of Agent Mail;
- a Squad-sized roster run as sequential subagents instead of tmux panes;
- tier T3 (strategic).

The method's artifacts (hypotheses with falsifiers, forced third alternatives, refuter-first evidence, a
disagreement register, adjudication) are all present.

### 0.3 Decision register (ADR index)

Compiled from the ADR definitions in Parts I–IX. "§" is the defining section.

| ADR | § | Decision |
|---|---|---|
{{ADR_INDEX}}

### 0.4 Implemented

**Baseline on 2026-11-30.** Implementation had yet to start. See the README for current progress.
The following artifacts existed at the planning cutoff.
- this plan;
- `planning/PLAN_SPINE.md`;
- the research memos R1–R3;
- the Brenner analyses and adjudication;
- the idea-wizard file;
- `MOR_CASE.md`, `MOR_CLAIMS.jsonl` and the MOR report;
- the frozen TX/CA bench inputs behind C013–C025 and KA-WST-76/92;
- the external deep review and the two fresh-eyes reviews in `planning/reviews/`.

**The original implementation sequence**
1. **Week 1 mirror (BD-000, BD-001, BD-002). This cannot wait for review.**
   - EPA states that the current LMOP information-collection approval expires on 2026-12-31, and the GHGRP
     Subpart HH rescission is pending.
   - Neither by itself means the data will vanish (review R10). But a dated, hash-anchored snapshot is cheap now
     and cannot be recreated later (GATE-DATA-01; PM-2).
2. **Further review rounds.** v1.2 integrated one external deep review (Appendix L). Rounds continue, integrated in
   place, until revisions become marginal. In parallel from week 1, the operator-data feasibility study (WP-18).
3. **Convert §57 to `br` beads.** Each bead carries its section text, dependencies and closing gate. Then run
   polish rounds until stable (idea-wizard Phase 6).
4. **M0 work** in WP order, with the swarm budget of §56.3.

Until the registry compiler exists (§60.3, GATE-REG-01), a check script keeps this document consistent: one
wording per refusal code across parts and Appendix I, an acyclic bead graph with no missing dependencies, every
gate defined, registered and closed by a bead, and prose lines of at most 118 columns.

### 0.5 Change control

- **The change unit.** A change is a diff to this document that names the IDs it touches and the evidence for it.
  A change to a gate's arithmetic, a kill's trigger or an OPEN item's default needs a reason in the change log.
- **IDs are never reused.** A removed ID stays as a tombstone with its reason. Renumbered IDs are logged:
  - B3 ADR-AIR-01/02 → ADR-AIR-05/06;
  - B3 GATE-AIR-01/02 → GATE-AIR-05/06;
  - B3 OPEN-AIR-1 → OPEN-AIR-5;
  - refusals 401 → 445, 402 → 446, 841/842 → 151/156, 860 → 808;
  - OPEN-LABOR-3 (B2 duplicate) → OPEN-LABOR-4.
- **Known answers are immutable** (ADR-VER-06). A correction is a new revision citing its ruling.
- **Kills are never reversed silently.** A reversal is a change with new evidence.
- **The spine is frozen.** `planning/PLAN_SPINE.md` v0.2 is history. This document supersedes it where they differ.
- **Change log.**
  - v1.0 (2026-11-30): first complete plan.
{{CHANGELOG}}
  - v1.2 implementation review (2026-12-18). §§57.7–57.20 specify the missing integration checks for
    BD-001, 008, 014, 022–024, 027, 028, 031, 040, 041, 043, 046, 060, 064, 113 and 136.
    `planning/reviews/REALITY_CHECK_2026-12-18.md` records the evidence at `1cee5e5`. Gate arithmetic,
    kill triggers, OPEN defaults and known answers are unchanged.
  - v1.2 integration review (2026-12-18). §§57.21–57.52 assign pilot operations and cross-component
    acceptance runs to the integration reserve. The original package estimates remain intact.
  - v1.2 implementation review (2026-12-23 UTC). The examples at K.6 charge the survey and incident
    at t = 0. An open lower endpoint drops both. §§1.4, 42.5 and D.15 now include those flows once
    (ADR-GYM-09, OR-WST-04/05/07/08). Apply the charter boundary to PX-WST-46. Its legacy net-debt
    treatment is a negative control under enterprise value. §44.4 admits the job required by ADR-SURF-02.
    §§57.7–57.21 and 57.64–57.72 assign the comparisons, early route test and release work from the
    [implementation review][review-20261223] at `2c6ad75`.
    The inputs for BD-084, 113, 114, 150, 153 and 179 now include the producers of their tested
    decisions. BD-025, 087, 123 and 150 identify the early K.5 obligations. §42.4 distinguishes
    the M1 storm test from the M2 extensions. §2.3 T4 follows the external tax boundary in §30.7.
    No known answer, gate arithmetic, kill trigger, OPEN default or milestone date changes.

[review-20261223]:
  https://github.com/Dicklesworthstone/franken_waste_management/blob/main/planning/reviews/REALITY_CHECK_2026-12-18.md
