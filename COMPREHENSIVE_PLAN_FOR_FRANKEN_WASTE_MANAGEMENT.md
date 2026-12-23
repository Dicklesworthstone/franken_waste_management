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
| 7. Fresh-eyes review | Two independent fresh-eyes reviews, integrated in v1.1: R-A domain soundness (Parts 0–IV) and R-B buildability, verification and ergonomics (Parts V–VIII). Each recomputed the arithmetic it relied on. | `planning/reviews/R-A_domain_parts_0_IV.md`, `planning/reviews/R-B_build_parts_V_VIII.md` |
| 8. External deep review | Another model's review of economics, physical operations, architecture and repository pins (R01–R11, X01–X12, E01–E39, P01–P31, A01–A25), integrated in place in v1.2; every item dispositioned | `planning/reviews/EXT-1_deep_review_2026-11-30.md`; Appendix L |

**Token and agent budget.** The user asked for restraint after earlier runs that used dozens of subagents. This plan
used:
- 7 Claude subagents: B1–B4, P01, P02, AUD01;
- 1 Codex cross-examination: X1;
- 2 fresh-eyes reviewers: R-A and R-B (about 0.6M tokens combined).
- 0 subagents for v1.2: the lead integrated the external deep review directly.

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
| ADR-ACCT-01 | §33 | FA runs out of process, with a local fold |
| ADR-ACCT-02 | §33 | Book basis and covenant definitions are world facts, never actions |
| ADR-ACCT-03 | §33 | Covenants bind through a `CovenantDefinition` |
| ADR-ACCT-04 | §33 | Accounting is also a measurement oracle |
| ADR-ACCT-05 | §33 | Four kinds of accounting change, classified before treatment |
| ADR-AIR-01 | §25 | Ledger structure |
| ADR-AIR-02 | §25 | Typed AUF |
| ADR-AIR-03 | §25 | A filter with reported identifiability |
| ADR-AIR-04 | §25 | Marginal attribution through a marginal volume effect |
| ADR-AIR-07 | §25 | Expansion is a branch, and the endowment is not a decision delta (ADJ-28, ADJ-17) |
| ADR-AIR-08 | §25 | One airspace-value basis, applied to both sides |
| ADR-ASSURE-01 | §58 | Feasibility is per period; value is the joint continuation |
| ADR-AUTH-01 | §43 | Classes, mandates and admission |
| ADR-AUTH-02 | §43 | Worlds |
| ADR-AUTH-03 | §43 | Separation of duties |
| ADR-AUTH-04 | §43 | Quarantine |
| ADR-AUTH-05 | §43 | Assurance is independent |
| ADR-AUTH-06 | §43 | Admission in emergency and recovery states |
| ADR-BENCH-01 | §58 | Families are mechanisms with a visible signature |
| ADR-BUNDLE-01 | §58 | Bundles are first-class decisions |
| ADR-CAN-01 | §40 | Cross-border paths are explicit |
| ADR-CAN-02 | §40 | Units |
| ADR-CAN-03 | §40 | SOR/2025-279 obligations are a rule pack of separate predicates |
| ADR-CAP-01 | §34 | A dated branch tree on one cash ledger, with no default approval p |
| ADR-CAP-02 | §34 | Competition-neutral valuation |
| ADR-CAP-03 | §34 | Synergies are bottom-up with witnesses |
| ADR-CAP-04 | §34 | Expansion is correlated, and the endowment is not a decision delta |
| ADR-CAP-05 | §34 | The capital program is a constrained portfolio |
| ADR-CAP-06 | §34 | Due diligence uses the twin, obligations and the tail |
| ADR-CELL-01 | §24 | Capacity is non-fungible below the site |
| ADR-CELL-02 | §24 | Cell timing is a decision under an interval |
| ADR-CELL-03 | §24 | Cover is a placement role, not waste |
| ADR-CELL-04 | §24 | Compaction effort is a lever on a latent |
| ADR-CELL-05 | §24 | Stability is screen-only |
| ADR-CELL-06 | §24 | Elevated-temperature (ETLF) and reactive-waste holds |
| ADR-CLAIM-01 | §8 | An immutable `ClaimRecord` with a typed measurand |
| ADR-CLAIM-02 | §8 | Evidence class is computed at the consuming boundary, not asserted by the producer |
| ADR-CLAIM-03 | §8 | Negative evidence carries effort and applicability |
| ADR-CLAIM-06 | §8 | Every audited claim carries a verification level |
| ADR-CLOSE-01 | §28 | The liability tail is a sealed evaluator, not a season |
| ADR-CLOSE-02 | §28 | Closure cost = area × unit cost + tails, as an interval |
| ADR-CLOSE-03 | §28 | FA eligibility and instrument cost are hard obligations on the fold |
| ADR-CLOSE-05 | §28 | Four liability quantities, reconciled and never equated |
| ADR-CND-01 | §23 | C&D is a stream class plus a unit type |
| ADR-CONT-01 | §16 | A container is an asset with a state |
| ADR-CONT-02 | §16 | Right-sizing is a joint decision across rate, frequency and route |
| ADR-CONT-03 | §16 | ASL conversion is a capital decision with a labour rule-pack predicate |
| ADR-CONT-04 | §16 | Roll-off is box-turn cycle packing |
| ADR-CONTAM-01 | §58 | Constituents balance like elements, and law stays out |
| ADR-CORE-01 | §9 | Mass is `CustodyMass(i128)` in micrograms |
| ADR-CORE-02 | §9 | A ticket is a measurement with a scale class |
| ADR-CORE-03 | §9 | Volume is a `VolumeState`-indexed measurement |
| ADR-CORE-04 | §9 | Moisture and composition bases are explicit |
| ADR-CORE-05 | §9 | Energy and attributes are explicit |
| ADR-CORE-06 | §9 | Money is `Money(i128)` in micro-units with a currency and a price basis |
| ADR-CORE-07 | §9 | Time is `WasteTime`, bitemporal, with seven clocks |
| ADR-CORE-08 | §12 | Every refusal is a typed value |
| ADR-CORE-09 | §12 | Exit codes per E026 |
| ADR-CORE-10 | §12 | Eight no-claim flags, each a zero-sized type `false` with no setter |
| ADR-CORE-11 | §9 | Exact quantities cross every boundary as canonical decimal strings |
| ADR-CORE-12 | §9 | Every money value that has been discounted says to which date |
| ADR-COUPLE-01 | §58 | One state, one boundary, fidelity only where it decides |
| ADR-CUST-01 | §15 | Revenue assurance is a bidirectional match plus a recovery funnel |
| ADR-CUST-02 | §15 | Evidence requirements follow the clause kind |
| ADR-CUST-03 | §15 | Contracts are continuation states |
| ADR-CUST-04 | §15 | Clauses are executable objects |
| ADR-CUST-05 | §15 | Price lines are decomposed |
| ADR-DATA-01 | §48 | The mirror is a separate non-agent binary |
| ADR-DATA-02 | §48 | Polite, identity-safe access |
| ADR-DATA-03 | §48 | Dialects are code, not cleanup |
| ADR-DATA-04 | §48 | Endpoint and semantic sentinels |
| ADR-DATA-05 | §48 | Minimum viable corpora |
| ADR-DATA-06 | §48 | The at-risk mirror order |
| ADR-DECIDE-02 | §35 | Decision templates (`fwaste ask <class>`) are generated from `verbs.toml` |
| ADR-DECIDE-03 | §35 | A PlanOfRecord is an append-only, versioned bundle |
| ADR-DECIDE-04 | §35 | Desks act under mandates from a Charter |
| ADR-DECIDE-06 | §35 | Company archetypes map onto desks, roles and seasons |
| ADR-DECIDE-07 | §35 | Information is priced by avoided decision loss: net EVSI |
| ADR-DECIDE-08 | §35 | Each decision family declares a state-sufficiency contract |
| ADR-FA-01 | §49 | FA owns money; FrankenWaste owns tons, cy, lifts, gas, attributes and surveys |
| ADR-FA-02 | §49 | Out of process |
| ADR-FA-03 | §49 | Posting granularity |
| ADR-FA-04 | §49 | US GAAP, IFRS and GASB run as separate full books |
| ADR-FA-05 | §49 | The close order |
| ADR-FA-06 | §49 | FA is never asked to: |
| ADR-FA-07 | §49 | Accounting rules are effective-dated packs |
| ADR-FCST-01 | §11 | Register before resolve |
| ADR-FCST-02 | §11 | The target vintage is registered in advance |
| ADR-FCST-03 | §11 | Monitors with action thresholds |
| ADR-FIELD-01 | §32 | Read-only connectors |
| ADR-FIELD-04 | §32 | The tenant compartment is a wall |
| ADR-FIELD-05 | §32 | (see section) |
| ADR-FIELD-06 | §32 | Field exceptions are observations, not judgements |
| ADR-FLEET-01 | §18 | Size by service level |
| ADR-FLEET-02 | §18 | Failure consequence depends on fleet state |
| ADR-FLEET-03 | §18 | Powertrain |
| ADR-FLEET-04 | §18 | Fleet condition is part of the terminal state |
| ADR-FRONTIER-01 | §58 | A frontier is computed, not drawn |
| ADR-GEO-01 | §10 | Support levels are typed |
| ADR-GEO-02 | §10 | The road network is compiled per snapshot in separable layers |
| ADR-GEO-03 | §10 | Paths are typed and carry constraints |
| ADR-GYM-02 | §42 | Seven clocks and five seasons |
| ADR-GYM-03 | §42 | Sealed misspecification families |
| ADR-GYM-04 | §42 | The scored unit is a committed `ConfirmationRequest` |
| ADR-GYM-05 | §42 | The event kernel is pure and deterministic |
| ADR-GYM-06 | §42 | The short-horizon full-event oracle |
| ADR-GYM-07 | §42 | Season sizes follow measured kernel cost |
| ADR-GYM-08 | §42 | Worlds come from three generators |
| ADR-GYM-09 | §42 | One score at one valuation date, no double counting |
| ADR-GYM-10 | §42 | Hard obligations are checked before cash, with incident semantics |
| ADR-GYM-11 | §42 | The baseline slate |
| ADR-GYM-12 | §42 | Planted exploits are a standing test suite |
| ADR-GYM-13 | §42 | An exact-oracle family, starting with PX-WST-40 |
| ADR-GYM-14 | §42 | Power, multiplicity and valid adaptive testing |
| ADR-GYM-16 | §42 | Flight school |
| ADR-GYM-17 | §42 | The real-world forecast lane |
| ADR-GYM-18 | §42 | The policy format |
| ADR-IMPACT-01 | §60 | Invalidation is exact, ranked and explained |
| ADR-KILL-01 | §52 | The wedge split kill |
| ADR-KILL-02 | §52 | The hazardous-scope gate and kill |
| ADR-KILL-03 | §52 | Kills compose |
| ADR-KILL-04 | §52 | Degraded behaviour is capability-specific |
| ADR-LABOR-01 | §19 | Hard rule packs; tokens for admission, cohorts for planning |
| ADR-LABOR-02 | §19 | Exposure is a budget, not a price |
| ADR-LEACH-01 | §27 | HELP-lite T0 plus a Giroud screen, with drainage k as a measured state |
| ADR-LEACH-02 | §27 | Rain cover and capping are leachate levers with airspace side effects |
| ADR-LEACH-03 | §27 | Recirculation is outside T0 support |
| ADR-LEACH-04 | §27 | Leachate disposal is a contract node |
| ADR-LEACH-05 | §27 | A transient water state, not only an annual screen |
| ADR-LEARN-01 | §58 | A study is registered before its outcome |
| ADR-LEDGER-01 | §13 | Append-only journal plus content-addressed store (CAS) |
| ADR-LEDGER-02 | §13 | Exactly-once through retry |
| ADR-LEDGER-03 | §13 | Determinism classes, and two different replay guarantees |
| ADR-LEDGER-04 | §13 | Merkle-folded detail with summary postings, bound to a census |
| ADR-LEDGER-05 | §13 | Bitemporal storage |
| ADR-LEDGER-06 | §13 | Atomic admission has a written crash-consistency protocol |
| ADR-LEDGER-07 | §13 | Semantics are versioned, not only bytes |
| ADR-LEDGER-08 | §13 | Retention, rebuild and privacy for append-only storage |
| ADR-LFG-01 | §26 | Authority sets are not a tier |
| ADR-LFG-03 | §26 | Sizing under ambiguity is minimax regret plus staging |
| ADR-LFG-04 | §26 | Attributes are their own claims |
| ADR-LFG-06 | §26 | Gas-system obligations are constraints |
| ADR-LFG-07 | §26 | A reduced gas-processing and offtake network |
| ADR-MAT-01 | §47 | `wastedb` scope is matdb-shaped facts only |
| ADR-MAT-03 | §47 | No link in v1 |
| ADR-MAT-04 | §47 | Expansion is upstream-shaped by construction |
| ADR-MAT-05 | §47 | Five identities, never conflated |
| ADR-MAT-06 | §47 | Basis is identity |
| ADR-MAT-07 | §47 | Regulatory conventions are not properties |
| ADR-MAT-08 | §47 | No prices in packs |
| ADR-MEASURE-01 | §58 | A measurement plan is a nonanticipative policy valued by net EVSI (ADR-DECIDE-07) |
| ADR-MKT-01 | §30 | Conditional delivered-cost limit prices over an explicit feasible path set |
| ADR-MKT-03 | §30 | Four information channels, checked by causal information flow |
| ADR-MKT-04 | §30 | Price moves use route-adjacency marginal cost and total-invoice churn |
| ADR-MKT-05 | §30 | Internalization is a multi-period min-cost flow with no transfer-price term |
| ADR-MKT-06 | §30 | Two frozen baselines per claim |
| ADR-MKT-07 | §39 | Catchments are computed over public feasible paths |
| ADR-MKT-08 | §39 | Regional disposal life is a correlated scenario sum |
| ADR-MKT-09 | §39 | The headroom surface is the twin's scarcity index |
| ADR-MKT-10 | §39 | WTE and Subtitle C enter as `Node`s |
| ADR-MKT-11 | §39 | Observed flows are evidence, not equilibria |
| ADR-MRF-01 | §21 | The M1 MRF is a custody balance plus audit claims plus a contract |
| ADR-MRF-02 | §21 | Fee contracts are typed cash formulas over sealed price paths |
| ADR-MRF-03 | §21 | Bale quality is a custody event |
| ADR-MUNI-01 | §31 | A bid is a finite-life NPV plus clause options |
| ADR-MUNI-02 | §31 | A public rate is the revenue requirement ÷ a registered determinant forecast |
| ADR-MUNI-03 | §31 | Franchise exclusivity and flow control are law tags on paths and territories |
| ADR-MUNI-04 | §31 | Procurement walls and bid economics |
| ADR-OBL-01 | §29 | An obligation is a constraint with a calendar, never a price |
| ADR-OBL-03 | §29 | Public enforcement records are twin evidence, not judgments of guilt |
| ADR-OBL-04 | §29 | HCAs are contracts |
| ADR-OBL-05 | §29 | PFAS is an OPEN claim family |
| ADR-OBL-06 | §29 | An honest path through unavoidable incidents |
| ADR-ORG-01 | §23 | Organics diversion is a custody edge |
| ADR-ORG-02 | §23 | Compost and AD economics follow the MRF pattern |
| ADR-PASSPORT-01 | §58 | A passport is evidence, not a certificate |
| ADR-PUBLIC-01 | §58 | The rate is a fixed point, and outcomes stay a vector |
| ADR-REMOTE-01 | §38 | DEM differencing measures consumption, not the envelope |
| ADR-REMOTE-02 | §38 | Plume snapshots are not annual emissions |
| ADR-REMOTE-03 | §38 | Imagery supplies footprints and phase, not volume |
| ADR-REMOTE-04 | §38 | EIA joins LMOP by name, county and coordinates |
| ADR-RESIL-01 | §58 | Accessible capacity is a certified flow |
| ADR-ROUTE-01 | §17 | A service-line-typed kernel |
| ADR-ROUTE-02 | §17 | Route, truck or driver removal requires a schedule witness |
| ADR-ROUTE-03 | §17 | A marginal quote is a boundary-conditioned expectation |
| ADR-ROUTE-04 | §17 | Payload = min(legal, body volume × density at a named state) |
| ADR-ROUTE-05 | §17 | The compute budget is measured, not assumed |
| ADR-ROUTE-06 | §17 | Three kinds of saving, each with its own witness |
| ADR-SCOPE-02 | §46 | Modules first, crates when a boundary is earned |
| ADR-SCOPE-03 | §46 | Delivery is budgeted by executable KAs, seams and staff-weeks |
| ADR-SCOPE-04 | §46 | Milestone-locked allowlists |
| ADR-SCRAP-01 | §22 | A scrap sale is a two-scale custody transfer |
| ADR-SCRAP-02 | §22 | Refrigerant recovery precedes final disposal, not every move |
| ADR-SCRAP-03 | §22 | Segregation is a margin decision |
| ADR-SCRAP-04 | §22 | Grades are ReMA name ids |
| ADR-STREAM-01 | §14 | The conservation boundary |
| ADR-STREAM-02 | §14 | Two-layer state |
| ADR-STREAM-03 | §14 | Multi-support parcels |
| ADR-STREAM-04 | §14 | The placement cohort is mandatory |
| ADR-STREAM-05 | §14 | Service measures are contract quantities on an account |
| ADR-STREAM-06 | §14 | Special-waste profiles are evidence, not determinations |
| ADR-STREAM-07 | §14 | Custody exists before measurement |
| ADR-STRESS-01 | §58 | Failure boundaries, not invented probabilities |
| ADR-SUB-01 | §45 | Six postures |
| ADR-SUB-02 | §45 | Closures |
| ADR-SUB-03 | §45 | Stack-use admission |
| ADR-SUB-04 | §45 | Kernels never see a `Cx` |
| ADR-SUB-05 | §45 | Never linked in v1 |
| ADR-SUB-06 | §45 | Pins live in `franken-stack.lock` as a tested qualification matrix |
| ADR-SUB-07 | §45 | Memory safety and release are executable boundaries |
| ADR-SURF-01 | §44 | One surface |
| ADR-SURF-02 | §44 | Agent-ergonomic conventions |
| ADR-SURF-03 | §44 | Bare `fwaste` is triage |
| ADR-SURF-04 | §44 | Decision templates |
| ADR-SURF-05 | §44 | MCP is a parity projection (M2), in its own closure |
| ADR-SURF-06 | §44 | The TUI is a read-only cockpit (M3) |
| ADR-TAX-01 | §33 | Tax cash enters the objective; book tax does not |
| ADR-TWIN-01 | §37 | Grades go on identity edges; quantities are method sets |
| ADR-TWIN-02 | §37 | Tiered depth |
| ADR-TWIN-03 | §37 | Non-circular validation |
| ADR-TWIN-05 | §37 | Forecast tape |
| ADR-TWIN-06 | §40 | Canada starts as Catalogue + gas |
| ADR-TWIN-07 | §36 | Entity model |
| ADR-TWIN-08 | §36 | Join grades |
| ADR-TWIN-09 | §36 | Owners are dated relations through an alias table |
| ADR-TWIN-10 | §36 | The mirror is non-agent, content-addressed and bitemporal |
| ADR-TWIN-11 | §36 | Rights per dataset, release, theme and use, not one tier |
| ADR-TWIN-12 | §36 | Staleness clocks per source and per measurand |
| ADR-TWIN-13 | §37 | Remaining capacity is built from parts |
| ADR-TWIN-14 | §37 | Envelope staleness |
| ADR-TWIN-15 | §37 | What the card says about each measurand |
| ADR-TWIN-16 | §37 | Contradictions are work |
| ADR-TWIN-17 | §41 | Analog worlds are shaped by public footprints, never copied from a site |
| ADR-TWIN-18 | §41 | Generators widen for weak coverage |
| ADR-TWIN-19 | §41 | Twin-to-decision |
| ADR-TWIN-20 | §41 | The tenant overlay is private |
| ADR-TWIN-21 | §41 | Rival estimates stay public, historical and unilateral |
| ADR-TWIN-22 | §41 | A world is latents, shocks, observations and a nonanticipative policy |
| ADR-VER-01 | §50 | The evidence ladder |
| ADR-VER-03 | §50 | Test taxonomy |
| ADR-VER-04 | §50 | End-to-end scripts log every step as structured data |
| ADR-VER-05 | §50 | A bead closes only with evidence |
| ADR-VER-06 | §50 | Known answers are immutable |
| ADR-VER-07 | §50 | Statistical gates carry their power |
| ADR-VER-08 | §50 | Four gate classes |
| ADR-VER-09 | §50 | Evidence is reproducible by a reviewer |
| ADR-WALL-01 | §30 | Walls W1–W10 are controls, not proof of lawful conduct |
| ADR-WALL-02 | §30 | No common pricing algorithm across competing tenants, and no self-play price learning |
| ADR-WALL-03 | §30 | The admissibility list |
| ADR-XFER-01 | §20 | Transfer = E118 + queue + payload distribution + route-day truck effects |
| ADR-XFER-02 | §20 | The queue ladder |
| ADR-XFER-03 | §20 | Rail and long haul are contract nodes |
| ADR-XFER-04 | §20 | Internal gate-slot prices |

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
  - v1.1 (2026-11-30): fresh-eyes review integrated.
    - Score: unlevered cash; net debt, working capital, non-landfill assets and construction capex in the stock;
      GATE-GYM-STOCK-01; PX-WST-46..50.
    - E124: short tons throughout; one airspace-value basis (ADR-AIR-08); KA-04/40/41/42/58/60 rev 2; the
      GATE-DECIDE-01 life set is [8, 20] yr, so `Indeterminate` is the correct answer.
    - KA-72 rev 2 (sinking fund, $145,174/yr); FL-4 GASB 18 and local-government FA mechanisms; D3 RIN value on
      both heating-value bases; `PriceLevel` on `Money`; a Month clock; OPEN-AIR-5 resolved to real rates.
    - Gym: `verbplan-v1` policy format (ADR-GYM-18); sealer-drawn seeds, a confirmation cap and Δ-only held-out
      receipts; restated GYM-MARK, GYM-03 and HORIZON gates; GATE-AGENT-01 at 34/40, re-scored from transcripts.
    - Surface: no CLI synonyms; jobs for long calls; `plan_digest` commits; typed next actions.
    - Build: BD-000 day-1 WARC capture; bead cycles broken; 12 beads added; GATE-PRICE-01 and GATE-SCOPE-03;
      STREAM-01, LABOR-01, LFG-01 and MAT-01 moved to M1; an M1.5 checkpoint (month 9) for 12 gates; WP-10
      re-estimated at 14 staff-weeks; kill monitors in §51.5.
    - Twin: the F3 gate restated with power and a block bootstrap; a holdout-state adapter at M1; the scope wording
      narrowed to catalogue-every, quantify-where-published.
  - v1.2 (2026-11-30): external deep review integrated in place; every item dispositioned in Appendix L.
    - Objective: `ObjectiveConvention`; S_H = Σ D(0,t)·FCF_t + D(0,H)·V_H at one valuation date; enterprise and
      equity charters never mixed (v1.1's score counted operating cash twice); one joint continuation value whose
      marks are explanatory allocations; horizon-cut invariance (ADR-GYM-09, D.15).
    - Gym: value-error certification |V̂ − V| ≤ ε replaces the ±50% rank rule; exact-oracle family OR-WST-01..08
      and positive-baseline fixtures (K.6); fresh blocks or a reusable holdout; a threat model with information
      budgets; absorbing endpoints by level; state-conditioned bridges.
    - Decisions: `ShadowPriceVector` with dv/dK = −λ and one-sided certificates; three capacity value objects;
      NetEVSI over nonanticipative policies; declared criteria for `Indeterminate`; state-sufficiency contracts.
    - Physics: open-system wet-mass and elemental carbon balances; a dimensionally explicit, model-conditioned L0;
      one identity per AUF (D.3 corrected); `WasteMaterialBundle` with Other 2.9%; KA-01/04/08 unit revisions.
    - Money: ASU 2026-02 (Topic 818) dates; a GASB 18 book; IAS 8 classification of period corrections; KA-59 and
      KA-72 rev 2; C004 downgraded (CWC prices are not D3 RINs); C007 made model-conditional.
    - Data: rights per dataset release, theme and use (ODbL is not a noncommercial restriction); fetch statuses
      that keep transport failure apart from absence; R10 wording on the archive deadline.
    - Build: `fwaste-gaterun` (dsr-registered runner) separate from the std-only `fwaste-verify`; a dependency
      qualification matrix with six commit pins; `forbid(unsafe_code)`; no GitHub Actions; a registry compiler.
    - Delivery: four gate classes; every staff-week counted once (152 allocated + 22 reserve = 174, about three
      lanes through M2); WP-18 operator-data feasibility from week 1; the wedge chosen on decision fidelity;
      decision-journey metrics primary.
    - Ambition: Part IX adds journeys X01–X12 and extensions E37–E39, P25–P31 and A24–A25, each with a first
      slice, gate and beads; Appendix E.5 (source register) and Appendix L (disposition map).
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

# Part I — Thesis

## 1. What "solving waste management" means here

### 1.1 The job

A waste company takes custody of material that nobody wants. It gets paid to take it, at the curb, at the gate or
under contract. It moves the material at the lowest cost it can, and it either:
- turns some of it back into money (recyclables, scrap, gas, power, attributes); or
- places the rest permanently in an exhausting, permitted, liability-carrying hole.

The owner's question (E001) is how to make "the most productive use and money over the long term" of those assets.
The owner wants AI agents to be able to run such a company end to end (E002). FrankenWaste answers with four parts,
each a means to that end:

1. **A bottom-up simulator** of waste enterprises. Each `Sim` world is a complete company in a complete market:
   customer → service agreement → container → route-day → truck → transfer → MRF/scrap/organics → landfill cell →
   gas → leachate → closure → books → capital.
2. **A gym** that scores agent policies on that simulator for long-run value without rewarding liquidation (§42).
3. **A public digital twin** of every US and Canadian landfill and disposal market. Quantities carry the uncertainty
   their evidence supports (Part IV).
4. **An agent-legible operating layer** that runs the same verbs over an operator's own data, read-only, in `Replay`
   and `Shadow` (§32, §43).

None of the four ever actuates a real truck, scale, invoice, price, permit filing, emissions report, bank or
security (INV-P3).

### 1.2 Why waste is not "aggregates with garbage"

franken_aggregates is the closest sibling (E005, E014–E019). It shares the local-market structure: low value per
ton, transport-bounded catchments, regional disposal oligopolies and a competition-law edge (E140–E143). Waste
differs in five ways, and each one changes the architecture.

| # | Waste-specific property | Consequence for the design |
|---|---|---|
| W1 | **The core asset is exhausted by use and cannot be replenished on the operator's schedule.** A cubic yard of permitted airspace is consumed by every load and comes back only through a multi-year, uncertain expansion permit (E119, E120). | The airspace ledger is a first-class durable state family (§25). Its scarcity value is a regime-tagged shadow price, never a constant (ADJ-12; C001–C002). The gym's terminal mark is on airspace *stock* (ADJ-13). |
| W2 | **Revenue stops decades before liabilities do.** Closure, 30-year post-closure care (state-adjustable), leachate and gas control continue after the last ton (E121, E127). | Liabilities are continuation states with a `LiabilityTail` evaluator (ADJ-15). The gym punishes exit before liabilities mature (PX-WST family, §42). |
| W3 | **The firm is paid to take the input.** Customers pay to be served; the "raw material" carries a negative price. Pricing leaks easily through surcharges, overages, contamination fees, container mismatches and contract escalators. | Revenue assurance is a top-tier lever (P01 L08; C005), and `assure` is in the M1 wedge (ADJ-10). The eighth no-claim flag is `billing_entitlement_determination`. |
| W4 | **Physical quantities change state continuously.** Mass is weighed at some edges and not at others. Volume is loose, in a cart, compacted in the truck, baled or in place. Moisture, gas and settlement move mass and volume out of the custody record. | Three durable families: mass custody with scale classes; airspace ledgers; service measures (ADJ-01). Density is a measured site latent, never a constant (C019; ADJ-02). |
| W5 | **Half the economics is a route-day, not a ton.** A same-street stop, a 20-minute detour and a stop that forces an extra dump trip have discontinuous marginal costs (E109). Average cost misleads. | The route kernel is typed by service line, with marginal quotes, schedule witnesses and VRP at decision boundaries (ADJ-05). |

### 1.3 The asymmetric paradox

Waste inverts the aggregates paradox (E014) in a useful way.

- **Disposal assets are semi-public.**
  - About 1,125 MSW landfills report under GHGRP Subpart HH: capacity, annual tons, a history and modelled gas
    (E201–E202).
  - LMOP covers 2,641 landfills (E205).
  - About a dozen states publish per-landfill remaining capacity (E207).
  - DOJ decrees name disposal markets and divested sites (E140).
  - The national twin can therefore bound remaining capacity for large sites. TX: median GHGRP/state ratio 1.015,
    IQR 0.71–1.29 (C014). Annual tonnage is tighter still: median 0.992, 81% within ±25% (C017).
- **Collection and commercial economics are private.**
  - Routes, stops, lifts, per-account prices, actual (not posted) tip fees, internal transfer prices, scale-house
    transactions and MRF residues are not public (E222).
  - These are exactly the levers P01 ranks top for an integrated operator: pricing with churn geography,
    revenue assurance and route-day removal (C005).

**Resolution.** Inherited from aggregates (E015), with waste-specific additions:

1. **Bound, don't point-identify.**
   - A site quantity is a `QuantitySet`: one member per method, then their intersection, then typed contradictions
     (ADJ-20).
   - Remaining capacity is built from separately identified parts, the capacity envelope C(t) and cumulative
     placement W(t). Its width scales with cap/rem (C016).
2. **Let the gym vary what the public cannot see.** Misspecification families cover:
   - remaining life;
   - binding regime;
   - density;
   - expansion state;
   - churn geography;
   - leakage rates;
   - attribute-price paths (§42).
3. **Give the operator its own evidence.** The private operator twin (FP-2) runs the same verbs over the operator's
   tickets, telematics, surveys and billing, read-only, from a ticket month onward (IW-04).
4. **Act under `Indeterminate` with a policy.**
   - When an interval does not decide, the answer is a robust decision rule, such as a robust-accept price for
     special waste (KA-62: $61.78/st at 0.40 st/cy).
   - Or, when the charter declares a decision criterion (minimax regret, Bayes under a named model, a contingent
     policy), a criterion-conditioned recommendation that shows its residual regret. Only uniform dominance is
     a robust factual order (review E12; ADR-DECIDE-01).
   - The answer is never a refusal to help.
5. **Measure improvement by design.**
   - Every claimed dollar names its baseline (`B-LDC` or `B-CUR`) and its study design.
   - A Shadow study claims a contrast only, unless its design identifies the estimand under interference: shared
     trucks, disposal slots and customers (ADJ-26; INV-P12; review E22).
   - The lift ledger counts each dollar once (IW-01).

### 1.4 What "most money over the long term" means operationally

The objective is fixed by the charter and scored exactly (ADJ-13; rewritten in v1.2 after the external deep
review, E01–E07). FrankenWaste evaluates a frozen, observation-conditioned policy using cash flows and a joint
continuation value expressed at **one valuation date** under an explicit owner or public-system objective:

S_H^π = Σ_{0≤t≤H} D(0,t) · FCF_t^π + D(0,H) · V_H(X_H^π, B_H^π).

Begin immediately before the first action. Count in-boundary payments at time zero once at D(0,0) = 1.
Opening balances are state. Continuation starts after the last included cash flow (§42.5).

- **One valuation date.** An `ObjectiveConvention` fixes currency, nominal or real with base year, price date,
  valuation date, cash-flow boundary and discount curve. A $100 receipt in year 1 and one in year 10 are not
  tied at a positive rate, and the same trajectory cut at two horizons has the same value when continuation is
  exact (§42.5).
- **Enterprise or equity, never both.** An enterprise-value charter counts operating plus investing cash after
  cash tax and excludes debt and equity issuance, repayment and distributions; financing feasibility and
  incremental financing costs are still modelled. An equity charter counts distributions minus contributions
  plus terminal equity. v1.1 added unlevered cash to a stock that also subtracted net debt, which counted
  operating cash twice; that formula is withdrawn.
- **One joint continuation value.** V_H values the whole terminal state X_H with belief B_H: airspace, cells and
  permits, the liability tail, contracts (noncancellable as states, ADJ-18), fleet and other fixed assets,
  working capital, deposits and unperformed-service liabilities, tax obligations, restricted cash, guarantees
  and financing claims as the boundary requires. Airspace, book and fleet "marks" are an explanatory allocation
  of V_H with an explicit interaction residual, because airspace and contract margins are complements (a book
  is worth less once its only disposal outlet closes).
- **Seal the outside world, not the firm.** External rules, reference rival conduct and world parameters are
  sealed. The firm's own investments and obligations (a transfer station built, a cell constructed, an asset let
  decay) are valued as they actually are.
- **Approximations carry error bounds.** Approximate evaluators are certified against exact small oracles on
  their declared support. Legitimate economic sensitivity is reported, not prohibited.

Borrowing, equity injections, internal transfers, asset sales, payables timing and cell deferral therefore
cannot raise the score by themselves. A policy fails an exploit test when it wins through an omitted consequence,
forbidden information or an infeasible action, not because it resembles a named baseline. Planted exploits
PX-WST-46..50 and the exact-oracle family OR-WST-01..08 test these moves (§42).

Hard obligations (permit limits, Subtitle D, NSPS/EG, hours of service, weight limits, flow control, franchise
terms) are checked before cash. They are constraints, never prices (INV-P6).

**What this objective excludes, by construction:**
- EBITDA flattered by burning airspace below its continuation value;
- deferring maintenance into an unpriced fleet cliff;
- shedding customers whose departure removes no route;
- exiting before closure obligations mature *without funding or transferring them* (a funded exit or closure
  can be the right answer and may win);
- counting the same dollar under two levers.

The planted-exploit register (Appendix K) tests every one of these.

## 2. Where the money is

### 2.1 Value levers by clock and measurability

The table condenses P01 (Fermi model, seed 20261130, 20,000 draws) as audited (C001–C012).

**Read it as a model-conditional ordering, not a forecast.**
- Inputs are largely illustrative.
- The decision-attributable improvement fraction dominates 15–19 of 26 rows, and **no evidence row measures any of
  them** (C008, PARTIALLY_SUPPORTED).
- $/yr values are p50, with p10–p90 in brackets.
- FL-1 is an integrated regional operator: ~$150–300M revenue, 100–200 routes, one 0.5–1.5 Mt/yr landfill.
- Measurability is G (gym) / S (read-only shadow) / P (public), graded H/M/L/N.

| Lever | Clock | FL-1 $/yr p50 [p10–p90] | Tier (FL-1, no RNG) | Measurability G/S/P | Where in this plan |
|---|---|---|---|---|---|
| L07 Pricing with churn geography | Month→Year | 1.2M [0.65–2.3M] | **Top** (top-3 in 63% of draws) | M / L–M / N | §30, §15 |
| L08 Revenue assurance | Event→Month | 0.98M [0.50–1.9M] | **Top** (45%) | M / H / N | §15 (`assure`) |
| L01 Route-day removal and disposal-trip scheduling | Day→Month | 0.96M [0.48–1.9M] | **Top** (44%) | H / H / N | §17 |
| L10 Internalization | Month→Decade | 0.62M [0.15–1.7M] | Boundary (26%) | M / M / L | §20, §30 |
| L04 Maintenance | Day→Year | 0.74M [0.42–1.3M] | Mid | M / M / N | §18 |
| L06b Safety, claims, insurance | Event→Year | 0.67M [0.34–1.3M]; **unsized** | Mid; OPEN-LABOR-4 | L / M / L | §19 |
| L06c Crew-size automation (rear-load → ASL) | Year→Decade | 0.65M [0.32–1.3M] | Mid | H / M / L | §16, §19 |
| L11 Compaction, cover, settlement | Day→Decade | 0.40M [0.14–1.0M] | Mid | M / M / L | §24, §25 |
| L12 Cell sequencing and timing | Year→Decade | 0.42M [0.19–0.85M] | Mid | M / L / L | §24, §25 |
| L13 Airspace pricing / special waste | Event→Decade | 0.42M [0.13–1.2M] | Mid; sign depends on T | M / L / L | §25, §30 |
| L15a LFG collection efficiency | Day→Year | 0.39M [0.15–1.0M] | Mid | M / H / M | §26 |
| L13b Gate-rate pricing vs retention | Month→Year | 0.37M [0.15–0.89M] | Mid | L–M / L–M / L | §30 |
| L09 Transfer and long-haul routing | Day→Year | 0.32M [0.13–0.76M] | Bottom | H / H / L | §20 |
| L18 MRF yield and residue | Day→Year | 0.23M [0.11–0.49M] | Bottom | M / M / L | §21 |
| L16 Leachate | Day→Decade | 0.20M [0.04–0.89M] | Bottom/boundary | M / M / L | §27 |
| L03 Fleet sizing and spares | Month→Year | 0.19M [0.10–0.36M] | Bottom | M / M / L | §18 |
| L17 Closure FA instruments | Year→Decades | 0.18M [0.08–0.41M] | Bottom | M / L / M | §28 |
| L19 Scrap recovery and sale | Day→Month | 0.11M [0.06–0.21M] | Bottom | M / M / L | §22 |
| L20 Municipal bids and escalators | Year→Decade | 0.49M [0.25–0.95M] | Mid | L / L / M | §31 |
| L21 M&A tuck-ins (recurring) | Quarter→Decade | 0.35M [0.12–1.0M] | Mid | L / L / L | §34 |
| L15b RNG attributes (**only with an RNG project**) | Month→Year | 1.6M [0.67–4.0M] | **Top lever in 45% of RNG draws** | L / L / M | §26 |
| L14 Expansion (PV, **endowment, not decision delta**) | Decades | PV 41M [10–110M] | Not ranked per year | L / N / M | §25, §34 |

**Overlaps.** L02 (payload), L05a (fuel) and L06a (overtime) overlap L01, so they are reported as parts of L01,
never added to it. The lift ledger enforces this (IW-01).

### 2.2 What the table means for design

1. **The collection and commercial side carries 60–80% of FL-1's per-year delta without RNG (48–72% with RNG).**
   The wedge is a vertical slice, not a landfill-physics program. It still needs the landfill side, because pricing
   and internalization depend on λ, the airspace shadow price (ADJ-12, ADJ-27).
2. **For FL-2 (a merchant landfill), per-year airspace levers are co-equal at $0.4–0.7M p50.**
   - With an RNG project, L15b is FL-2's top lever in 75% of draws (C006).
   - The expansion option is worth p50 $54M PV, but that is site endowment.
   - The gym scores expansion *decisions* (timing, permit spend, cell sequencing) against a sealed permit-state
     family and never credits the endowment (ADJ-28).
3. **For FL-6 (a national consolidator), scarcity value concentrated in short-life sites in P01's model.**
   - Sites with 8–20% of airspace use carry 33–74% (p10–p90) of portfolio PV scarcity value (C007).
   - That is model-conditional, not a law (review E31). With marginal value m/(1+r)^T, equal-use sites with
     (m, T) = (1, 5) and (100, 40) at 7% are worth $0.713 and $6.678/cy: the long-life site carries more.
     Concentration holds only under homogeneous margins, substitute access and rates; heterogeneity and
     dependence between margin, life and use are run as sensitivities.
   - Portfolio averages mislead, so FL-6 policies are scored per site tier.
4. **RNG attributes are first-order where gas is upgraded, and they are policy-clocked.**
   - The conversion is law: 1 MMBtu LHV / 77,000 Btu = 12.987 RIN gallons (40 CFR 80.1415). The price is not
     verified (review E30): E603 is EPA's *cellulosic waiver credit* table ($1.61 for 2024, $1.91 for 2025), and
     CWCs cannot be traded or banked, so they are not D3 RIN observations. An assumed $1.61–2.40/D3 RIN gives an
     illustrative $20.91–31.17 per MMBtu LHV ($18.9–28.1 HHV), gross of RIN sharing: a scenario until a valid D3
     price series and a realized contract netback support it (C004, downgraded to PARTIALLY_SUPPORTED).
   - CWCs are unavailable for 2026–27 absent action (E604).
   - Attribute prices are sealed exogenous tapes shared across paired seeds (IW-11).
5. **The value–measurability inversion holds for FL-2 only.**
   - FL-2: Spearman −0.65. FL-1: −0.11. FL-6: −0.03 (C009, wide intervals).
   - For integrated operators, two top levers (route-day removal, revenue assurance) are both high-value and
     shadow-measurable on Day–Month clocks.
   - This is the main reason FL-1 is the first flagship: it can show measured value early (FL-1 journey, §4.2).
6. **No per-lever weights anywhere** (C008). The gym scores discounted cash flow plus one joint continuation value
   (§1.4). North-star metrics are
   *measured*, cash-converted, holdout-scored improvement fractions. Until those exist, every lever dollar in this
   plan is an ordering, not a promise.

### 2.3 Counterintuitive truths the system must get right (each a known answer)

| # | Statement (DR1 E139 and passes) | Known answer |
|---|---|---|
| T1 | Lower tonnage can improve collection economics | KA-WST-23 payload binding; KA-WST-36 churn |
| T2 | Churn after a price rise can be good or bad depending on geography (scattered vs concentrated) | KA-WST-36, KA-WST-51/52 (route removal needs a schedule witness, ADJ-05) |
| T3 | A landfill with less remaining life can be worth more per cy | KA-WST-43 ($26.24/cy average at 5 yr vs $10.67 at 40 yr; marginal $22.82 vs $2.14) |
| T4 | Internal prices cancel in consolidated cash at fixed external terms. A real cash-tax change enters once under §30.7 | KAT-W3 (E403) |
| T5 | One point of compaction can beat a large route project at a scarce site | KA-WST-05/06 and the L11 vs L01 tie test at T < 10 yr |
| T6 | The highest-margin-per-ton customer is not necessarily the best | KA-WST-44 ($32.50/cy MSW vs $14/cy low-density stream) |
| T7 | The sign of a special-waste contract depends on remaining life, discount rate and binding regime | KA-WST-60/61; T* = 10.18–20.63 yr at r 4–10% with opex (KA-61c); 10.4–24.8 yr at r 5–8%, g 0–2%, no opex (C002) |
| T8 | The book value of airspace ($1.01/cy) is not its shadow price | KA-WST-45; ADJ-12 |
| T9 | Route software can be NPV-negative in year one unless a truck/driver pair is removed | KA-WST-35 (E138) |
| T10 | Under one owner, segment margins range from 26.5% to 45.2% (E107): a portfolio average hides site regimes | FL-6 per-tier scoring |

## 3. Program bets with falsifiers

Each bet carries the falsifier from Q-001 (or a new one), its current status after adjudication, and the gate that
tests it.

| Bet | Statement | Falsifier | Status (2026-11-30) | Test |
|---|---|---|---|---|
| BET-1 | One bottom-up event kernel over three central ledgers (mass custody with scale classes; airspace; service measures) **plus named state families** (fleet, contracts, obligations, construction, cash and credit, permit pipeline) carries every decision class from the marginal stop to the 40-year closure tail. Each decision family declares a state-sufficiency contract (ADR-DECIDE-08; rewritten after review R02: "anything can be a claim" was unfalsifiable) | F1 (rewritten): two histories that agree on the central ledgers' totals and differ in one economically relevant commitment receive the same continuation value, and the family's projection is not declared insufficient | Survives, amended (ADJ-01; review R02). Live challenger: X-H8 joint concurrency (answered by atomic admission, ADJ-24) | GATE-DECIDE-04, GATE-STREAM-01/02, GATE-AUTH-02, the F1 register (§50.4) |
| BET-2 | A sealed gym ranks policies by long-run value using discounted cash flow plus one joint continuation value at one valuation date, without rewarding a win through an omitted consequence | F2 (amended after review E05/E06): a policy wins a planted-exploit fixture by an omitted consequence, and no continuation evaluator with a certified error bound blocks it | **OPEN.** One burn fixture holds (KA-74). The value-error certification is untested (ADJ-14) | GATE-GYM-MARK-01 (value error), GATE-GYM-04 (oracle family), GATE-GYM-STOCK-01, GATE-GYM-HORIZON-01 |
| BET-3 | Free public data bound remaining capacity and annual disposal for top-N landfills tightly enough to change a regional scarcity ranking | F3 | **NOT YET TESTED.** The CA bench is downgraded (ADJ-21). TX/CA identification statistics are in hand (C014–C019) | GATE-TWIN-01 (amended: predeclared markets, unmatched retained, dated holdout) |
| BET-4 | The wedge (`Analog-Vertical-01` + `MVC-0`) reproduces its M1 known-answer rows in ≤ 12 main crates | F4 | OPEN. Budgeted by KAs, 13 seams and staff-weeks (ADJ-27) | GATE-WEDGE-01 (post-exit review at M0 + 6 wk; decision fidelity, §6.3), the M1 KA-to-module matrix |
| BET-5 | A fresh agent completes the FL-1 journey from `fwaste robot-docs` alone | F5: not by M2 | OPEN | GATE-AGENT-01 and flight-school levels (IW-03) |
| BET-6 | The franken suite is consumed for real: one asupersync `Cx` owner; fsqlite in ingest; fastmcp at M2; frankentui at M3; FA out of process | L3 (mining had zero `asupersync::` call sites, E023) | DESIGN | `xtask check-stack-use`, GATE-SUB-* (§45) |
| BET-7 | FrankenSim's materials database grows by genuine `wastedb` TSV packs plus a sidecar, without linking FrankenSim | KILL-MAT-TSV (a decision-controlling field cannot round-trip) | DESIGN | GATE-MAT-01 (strengthened, ADJ-04) |
| BET-8 | Measured improvement fractions, not modelled lever weights, are the program's north star | C008: no fraction is measured today | DESIGN | IW-01 lift ledger; IW-04 ticket-month; first operator holdout (ADJ-27, KILL-WEDGE-DATA) |

## 4. Readers, users and worked journeys

### 4.1 Readers and users

| Who | What they do with FrankenWaste | Entry surface |
|---|---|---|
| **Company-running agent** (primary, E002) | Runs a whole `Sim` company for seasons, then shadows a real operator read-only | `fwaste robot-docs`, `fwaste ask`, verbs, `--json` envelopes, MCP (M2) |
| **Task agent** | Answers one question: quote a special-waste profile, size a fleet, rank three markets | `fwaste ask <template>` (§44) |
| **Operator GM / division president** | Reads DecisionCards and PlanOfRecord; approves Sim experiments; commissions Shadow studies | `fwaste decide card <class>`, TUI (M3) |
| **Landfill engineer / site manager** | Airspace ledger, AUF identification, cell sequencing, gas and leachate screens | `fwaste airspace`, `fwaste cell`, `fwaste lfg` |
| **Pricing / commercial desk** | Marginal stop quotes, churn geography, gate rates, special-waste quotes | `fwaste quote`, `fwaste price` |
| **Municipal finance director (FL-4)** | Rate requirement, determinant forecasts, franchise RFPs, clause options | `fwaste muni` |
| **Investor / analyst** | National twin, market scarcity, M&A screens (no clearance claim) | `fwaste twin`, `fwaste market` |
| **Auditor / lender** | Verifies receipts offline | `fwaste-verify`, portable bundles (IW-10) |

### 4.2 Journey J1 — An agent runs FL-1 for one Commercial season (Sim)

DESIGN. Every command exists in the M1 allowlist unless marked M2. Every output is a `--json` envelope with
`no_claims` populated.

1. **Orient.**
   - `fwaste robot-docs --json` lists nouns, verbs, refusal codes and the four worlds.
   - The agent learns that it is in `Sim`, and that `Reality` verbs do not exist.
2. **Open a world.**
   - Command: `fwaste world open --flagship FL-1 --seed-block sb-2027Q1 --json`.
   - The world is `Analog-Vertical-01`: a regional company with ~150 routes, one transfer station, one MRF and one
     landfill.
   - The world's truth is sealed. The agent sees claims with evidence classes.
3. **Read the company.**
   - Command: `fwaste company summary --json`.
   - Output: route-days, disposal trips, AUF interval (Gross / NetApparent with identifiability), λ interval by
     regime, contract book, covenant definition and liability tail.
4. **Find the money.** `fwaste ask lever-screen --json` runs the lever screen. It returns:
   - candidate decisions ordered by expected value of the decision, not by lever weight;
   - each candidate's evidence class;
   - the cheapest measurement that would change the order (VOI).
5. **Price.**
   - Command: `fwaste price plan --segment commercial --baseline B-LDC --json`.
   - Proposes increases by route-adjacency territory.
   - Reports expected churn geography.
   - Lists which route-days could be removed if churn concentrates, each with a **schedule witness** or marked
     `ScreenOnly` (ADJ-05).
6. **Assure.**
   - Command: `fwaste assure scan --since 90d --json`.
   - Lists `LeakageClaim`s in both directions, each with collectible-cash expectations.
   - Never makes a billing determination (`billing_entitlement_determination = false`).
7. **Route.**
   - Command: `fwaste route remove --candidate rd-0412 --json`.
   - Removal is admitted only with a T1 schedule witness covering sequence, times, capacity and HOS.
   - Otherwise FWASTE-REF-151 (no schedule witness) or FWASTE-REF-156 (saving claimed from the slack-flow screen
     alone).
8. **Commit.**
   - Command: `fwaste policy freeze --name q1-pricing-assure-route --json`, which produces a hashed `PolicyArtifact`.
   - Then: `fwaste gym request --policy <hash> --baseline-slate fl1-default --json`.
9. **Read the receipt.** The scorer returns paired results on shared shock blocks, drawn by the sealer at
   commit. On a training world the receipt shows:
   - consolidated unlevered cash;
   - the stock continuation value;
   - per-load imputed scarcity margins (diagnostic);
   - obligations checked;
   - the **lift ledger**, which counts each dollar once (IW-01).
   `fwaste policy diff <baseline> <mine>` attributes the gap exactly by event family (IW-07). On a held-out
   world the receipt shows only the paired difference, its interval and the verdict (ADR-GYM-15).
10. **Learn.**
    - If the result is `Indeterminate` (insufficient power), the receipt names the extra seed blocks needed (KA-68
      planning numbers) and the policy is not ranked.
    - The agent cannot see sealed truth. Repeated probing is rate-limited (ADJ-22).

**F5 test.** A fresh agent given only step 1's output must reach step 9 with a valid receipt (GATE-AGENT-01).

### 4.3 Journey J2 — A merchant landfill (FL-2) prices a special-waste profile

1. Command: `fwaste quote special --profile prof-0091 --site lf-01 --json`.
   - The profile states its declared density state and moisture basis.
   - The site's AUF set and λ by regime are read.
2. The answer is a **robust-accept price band**.
   - Example: accept at ≥ $61.78/st at 0.40 st/cy, given Lifetime regime, r = 7% and life interval [8, 20] yr
      (KA-62).
   - It also lists the conditions under which the sign flips (KA-61: T* = 13.18 yr at r = 7%, inside the life
     interval).
3. If the site's binding constraint is an annual tonnage cap (Contemporaneous regime), λ is recomputed and the band
   moves.
4. If the profile lacks a determination, FWASTE-REF-808 applies: "unprofiled special waste; acceptance determination
   is out of scope (`waste_acceptance_determination = false`); obtain the profile approval".

### 4.4 Journey J3 — A municipal finance director (FL-4) sets residential rates

1. Command: `fwaste muni rates --system city-01 --years 2027-2029 --json`.
   - Output: revenue requirement ÷ determinant forecast.
   - Tonnage growth is forecast with a registered forecast and a proper score. This guards against E145's
     $22.5M over-projection.
2. Clause options (escalator index, extension options, commodity share) are executable contract objects (IW-08).
3. Output: rate paths with intervals, plus the RFP comparison of in-house vs franchise vs open market on
   consolidated public cost.

### 4.5 Journey J4 — An analyst ranks disposal scarcity in three markets (twin)

1. Command: `fwaste twin market --region tx-dfw,tx-hou,ca-la --json`.
2. Each landfill's card shows QuantitySets for remaining capacity, annual tons, life and owner (dated). Each carries:
   - its coverage tier;
   - its contradictions;
   - its envelope staleness.
3. Output: a regional scarcity ranking with intervals and `Indeterminate` pairs, under
   `capacity_disclosure_claim = false`.
4. Command: `fwaste twin contradictions --market tx-dfw --json` lists the procurement tasks that would most change
   the ranking (IW-05).

### 4.6 Journey J5 — Shadow: one ticket month from a real landfill

1. Command: `fwaste shadow ticket-month --tickets ./jan.csv --map ./schema.toml --json`. The input is a file drop
   with tokenized customer ids.
2. Output:
   - a mass balance with scale classes;
   - airspace burn at the site's AUF interval;
   - a contrast-only leakage screen;
   - imputed scarcity margins by customer class.
3. Nothing is written back. The claim class is `Shadow/contrast` (ADJ-26).

## 5. Goals, non-goals, anti-goals

**Goals.**

| ID | Goal | Measured by |
|---|---|---|
| GOAL-1 | An agent can run a complete `Sim` waste company end to end, from customer to closure, with typed refusals | GATE-AGENT-01; flight school levels 10–12 |
| GOAL-2 | The gym ranks policies by long-run value; no policy wins through an omitted consequence, while correct refusal, acceptance or funded exit can | GATE-GYM-MARK-01; PX-WST register |
| GOAL-3 | A national twin of US and Canadian landfills whose every quantity carries its evidence support | GATE-TWIN-01..05 |
| GOAL-4 | The same verbs run read-only on an operator's data (Replay, Shadow) | GATE-FIELD-01; IW-04 KA-WST-91 |
| GOAL-5 | Measured, cash-converted improvement claims with named baselines and designs | Lift ledger; first operator holdout; delivered decision journeys and decision-error reduction on independent fixtures (§56.3; review R11) |
| GOAL-6 | Physics and materials grounded in genuine `wastedb` packs on FrankenSim's matdb, with upstream asks | GATE-MAT-01; UA-FSIM-W01..W12 |
| GOAL-7 | Books through franken_accounting receipts for the Sim company at M4 | KAT-WST-01..03; GATE-ACCT-01 |

**Non-goals (v1).**
- NONGOAL-1: Real-world actuation of any kind (INV-P3).
- NONGOAL-2: Operating simulation of hazardous (Subtitle C), medical or E&P waste, and WTE plant operations. These
  enter as `Node`/`Catalogue` only (ADJ-25).
- NONGOAL-3: Engineering design certification: liners, slopes, cover and gas systems (`engineering_signoff = false`).
- NONGOAL-4: Regulatory reporting (`emissions_report_claim = false`).
- NONGOAL-5: A real-time dispatch product.
- NONGOAL-6: Linking FrankenSim or franken_accounting into the main binary.

**Anti-goals (things the program must never become).**
- ANTI-1 (amended after review E06): A gym that rewards a win through an omitted consequence, forbidden
  information or an infeasible action, or any scorer an agent can game (loss item 1). A policy's name proves
  nothing: refusing all special waste, accepting all, or a funded closure or sale can be optimal and must be
  allowed to win where the oracle says so.
- ANTI-2: A twin that presents an interval as a site fact (loss item 2).
- ANTI-3: Breadth before the wedge works (sibling L1).
- ANTI-4: A collusion engine. That means no non-public competitor data, no joint pricing and no shared adaptive
  market (INV-P8).
- ANTI-5: Process porn: beads, gates or records that do not represent evidence (sibling L5, L13). Fixture counts
  are not progress: splitting one arithmetic example into ten rows earns nothing (review R11).
- ANTI-6: A surveillance tool for drivers. Person-grain state is opaque tokens without personal data (ADJ-08).

## 6. Flagships and the wedge

### 6.1 Archetypes (where it must work)

| ID | Archetype | First milestone with a scored journey | Why it is in |
|---|---|---|---|
| FL-1 | Vertically integrated regional operator (Casella/WCN-type market) | **M1** (Sim, Commercial season), M2 (Year) | The whole chain plus internalization; top levers are shadow-measurable (C009) |
| FL-2 | Merchant landfill owner | M1 (special-waste quote, Cell season), M2 (Airspace season) | Airspace value, gas/RNG, ARO (E119–E124, E130) |
| FL-3 | Collection-only independent hauler | M2 | Marginal route economics; buys gate access; tuck-in target |
| FL-4 | Public system: city enterprise fund or county authority | M2 | Rates, franchise/RFP, obligations (E144, E145) |
| FL-5 | MRF + scrap and commodity operator | M2 | Sort economics, metal recovery, commodity risk (E129, E220) |
| FL-6 | National consolidator portfolio | M3 | Network internalization, M&A, capital, the wall |
| FL-7 | Industrial/specialty operator (non-hazardous assets in v1) | M3 (as Node/Catalogue for hazardous) | The scope edge (ADJ-25) |

### 6.2 Programs (cross-archetype capabilities)

| ID | Program | Lead sections | First milestone |
|---|---|---|---|
| FP-1 | National landfill and disposal-market twin | Part IV | M0 (MVC-0 TX/CA), M2 (national) |
| FP-2 | Private operator twin (Shadow) | §32 | M1 (ticket month), M3 (full) |
| FP-3 | Airspace stewardship | §24–§25 | M1 |
| FP-4 | Revenue assurance and customer profitability | §15 | M1 |
| FP-5 | Route and fleet | §17–§19 | M1 |
| FP-6 | Disposal network and internalization | §20, §30 | M1 (λ, LP), M2 (network) |
| FP-7 | Materials recovery and scrap | §21–§22 | M2 |
| FP-8 | LFG, RNG and environmental obligations | §26–§29 | M2 |
| FP-9 | Capital and M&A | §34 | M3 |
| FP-10 | Decision cockpit | §35, §44 | M2 (cards), M3 (TUI) |

### 6.3 The wedge (ADJ-27)

**M0 dual track.**

- **`Analog-Vertical-01`** is a sealed synthetic regional company: collection (residential, commercial, roll-off),
  one transfer station, one MRF and one landfill with two cells. It is built in ticket order, because the scale
  ticket is the one artifact every waste business shares:

  | Order | Seam | What it adds |
  |---|---|---|
  | 1 | S2 | parcels and tickets |
  | 2 | S3 | the scaled-edge balance |
  | 3 | S7 | the airspace ledger |
  | 4 | E124 | the special-waste decision (λ diagnostic, regime) |
  | 5 | S4 | route-days and disposal trips |
  | 6 | S5 | transfer |
  | 7 | S6 | pricing and assurance |
  | 8 | S13 | receipts and score |
  | 9 | — | the MRF |

- **`MVC-0`** is the public-data mirror (GHGRP HH/TT, LMOP, FRS, TCEQ AS-187, CalRecycle SWIS) plus twin cards for
  TX and CA, with the union-dedup ingest (E609) and QuantitySets.

**Budgeting the wedge.**
- Delivery is budgeted by the **M1 KA-to-module matrix** (Appendix K.5): executable KAs, 13 seams and staff-weeks.
- One ticket-to-verifier trace is an M0 exit criterion.

**GATE-WEDGE-01 (post-exit review at M0 + 6 weeks; rewritten after review R05)** chooses among three
architectures on **decision fidelity**, not seam counts:
- integrated vertical (default);
- collection-first against a sealed exogenous landfill stock and continuation value;
- landfill-first with collection as a sealed arrival process (the KILL-WEDGE-SPLIT fallback, H-B4-5B).

Each is evaluated on four reference decisions, each with a required executable path and uncertainty contract:
1. a marginal stop that changes dump trips;
2. a special-waste commitment that crosses an airspace constraint;
3. internalization competing with third-party demand;
4. revenue assurance that changes actual collections.

A candidate must preserve each reference decision within a declared error budget for every capability it
retains and advertises. A simplified boundary may replace a subsystem, but a candidate that seals an omitted
control disables the unsupported task explicitly; it never claims equivalent integrated function. The choice
weighs decision fidelity, implementation cost and operator usefulness. Open seams on the trace are a cost
input, not the criterion, because counting seams alone favours the easiest fragment.

**Superseded verdicts are recorded.** Appendix A.1 killed collection-first (H-B4-5C) and weakened landfill-first
(H-B4-5B) on seam counts. The chooser re-opens both on decision fidelity; whichever loses keeps its A.1 verdict,
and a winner other than the integrated default supersedes ADJ-27's default with a dated record (BD-026).

**KILL-WEDGE-DATA (M1; moved earlier after review R06).**
- The operator-data feasibility study is a parallel work package from week 1 (WP-18, ADR-FIELD-02), using
  consented sample records with real join multiplicities, not a schema-only export.
- Trigger: no consented sample by M1.
- Effect: FL-1 Shadow is deferred to M3, and the wedge's real-world claims narrow to synthetic + public.

## 7. What was learned from franken_mining and franken_aggregates

The siblings' lessons (E023, L1–L22) become rules here. Each rule names where it binds.

| Lesson | Rule in FrankenWaste | Binds at |
|---|---|---|
| L1 Breadth before the wedge (mining planned 59 crates before code) | ≤ 12 main crates through M1. Modules first. Delivery budgeted by the KA-to-module matrix, not crate count | §46, GATE-SCOPE-01, ADJ-27 |
| L3 Consume for real (zero `asupersync::` call sites in mining) | `xtask check-stack-use` proves a reachable non-test `Cx` call site, one durable event through retry, a lost-ACK replay and `LabRuntime` determinism | §45, GATE-SUB-ADMIT-01 |
| L4 No stand-in data | Every Sim parameter is sealed or a cited public value with an `E###`. Synthetic data are labelled `Synthetic` and never mixed into twin claims | §8, §48 |
| L5 Process records must represent evidence (87 beads closed in 12 s) | A bead closes only with a gate record or a KA run id. Closures are audited by `fwaste-verify` | §57, GATE-VERIFY-02 |
| L8 Gate arithmetic up front | Every gate carries its pass arithmetic and command before the code exists | §51 |
| L12 Coverage without power | Every comparative claim states power. `Indeterminate` is a valid result | §42, ADJ-23 |
| L13 Self-verified PASS | The verifier is a separate std-only binary; the author cannot write a gate PASS | §50 |
| L16 Allowlists, not LOC budgets | Milestone-locked crate and verb allowlists | GATE-SCOPE-01 |
| L17 Suite version skew | Exact pins (`=0.7.0` etc.) per closure; a skew check in CI | §45 |
| L18 Tooling outgrows the product (xtask 22%) | xtask holds only allowlists, lifts, stack-use, registry generation, matdb-pack parity and gate records. Its size is reported | §46 |
| L21 Catalogue identity ≠ material identity | Identity edges carry grades; materials carry `wastedb` identities with basis keys; a GHGRP ID is not a site | §36, §47 |
| L22 An exact solver can be wrong at its adapter boundary | Every Oracle result is checked at the boundary: dual certificates with primal perturbation (λ), schedule witnesses (routes), round-trip packs (matdb) | ADJ-05, ADJ-12, ADJ-04 |
| Aggregates paradox (E014–E015) | §1.3 resolution, adapted to W1–W5 | Part IV, §42 |
| Aggregates value–measurability inversion (E016) | Holds for FL-2 only (C009). FL-1 leads because its top levers are measurable | §2.2 |
| Aggregates wall (E019) | Kept, plus W1–W10 controls and GATE-WALL-03 correlation tests | §30, ADJ-19 |
| Aggregates token and agent sprawl (E027) | This plan used 4 Brenner passes, 1 cross-family cross-exam, 2 MOR passes, 1 auditor and 2 fresh-eyes reviews | §0.2 |

# Part II — Epistemic core

Part II owns how FrankenWaste says anything. It defines what a claim is, how numbers carry units and bases, how
space and time attach to them, how forecasts are kept honest, how refusals work, and how every result can be
replayed. Every later part consumes these contracts unchanged. The core is expensive to change after M0 (MOR_CASE
"changeability").

## 8. Claim, evidence classes, knowledge states, measurand families and absence

### 8.1 What it owns and decisions served

Every decision-facing value is a `Claim`. That includes:
- the tons on a ticket;
- the AUF of a cell;
- λ, the airspace shadow price;
- the remaining capacity of a public landfill;
- a route-day removal;
- a leakage finding.

A dispatcher, a landfill engineer, a pricing desk and a company-running agent all see the same object: a value or
typed absence, its support, its basis, its evidence class, its knowledge state and its provenance. An agent never
receives a bare float.

**FACT** (sibling): the aggregates `ClaimRecord` binds subject, measurand, support, population, time, evidence cut,
representation, origin, evidence class, knowledge state, calibration, absence, lane, determinism, forecast and
relations (aggregates plan §8.4). FrankenWaste adopts that contract and adds the waste-specific measurand families
below.

### 8.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| Bare numeric fields with unit strings | KILL (L4, INV-P2) | Never |
| One global posterior per site quantity | KILL as default (aggregates H-B6-D; C025 HYPOTHESIS) | Optional model member inside a `QuantitySet` |
| `QuantitySet`: one member per method, intersection, typed contradictions | ADOPT (B4 H-B4-1C as amended; ADJ-20) | All twin quantities; operator quantities when ≥ 2 methods exist |
| Graded quantities (A/B/C on the value) | KILL (B4) | Grades sit on identity edges only |
| Typed absence classes A0–A4 | ADOPT (aggregates §8) | Public data gaps, unsearched states, below-threshold reporters |

### 8.3 Decisions

- **ADR-CLAIM-01. An immutable `ClaimRecord` with a typed measurand.**
  - A GHGRP "design capacity" (metric t, whole facility), a TCEQ "remaining tons" (short tons, permitted remaining
    × site rate) and a SWIS "remaining capacity" (cy, per permitted activity) are three measurands, not three
    readings of one (C013–C020).
  - Binding the observation operator prevents silent pooling across definitions (C025 "must never pool" (3)).
- **ADR-CLAIM-02. Evidence class is computed at the consuming boundary, not asserted by the producer.**
  - An agent's assertion stays an `Assertion`.
  - A scale ticket from a certified scale is `Measured`.
  - A GHGRP annual quantity is `Reported`, with its method flag.
  - A LandGEM output with authority parameters is `ModelledAuthority`, a separate class (ADJ-03), never
    `ModelledCalibrated`.
  - *Why:* B1 showed that authority parameter sets give 1.95× the gas of inventory sets (KA-WST-09). Treating them
    as calibrated would hide a factor-of-two choice.
- **ADR-CLAIM-03. Negative evidence carries effort and applicability.**
  - "No per-landfill capacity found for PA" is an A1/A2 statement about a search, not a zero.
  - Absence from GHGRP is scoped to a source, vintage, search effort and applicability hypothesis. It can mean
    below the Subpart HH applicability threshold, which is tested on modelled methane *generation*, not
    emissions; exempt; reporting ceased under the rule; not yet published; or an unmatched join. It is an A3
    `ConfirmedCensored` statement only with applicability and threshold evidence; otherwise it is `MissingUnknown`
    or `Unmatched` (E204; review A06). No absent row creates a quantitative bound without that evidence.
  - *Why:* treating unsearched states as "none" overstates rescission exposure (C022 corrected 41.6% → floor 12.1%).
- **ADR-CLAIM-04 (amended after review A05). One validated uncertainty root per decision claim, with
  observation-event ancestry.**
  - The joint support includes shared latents: a site's density drives both its AUF and its remaining-life claim.
  - Ancestry is tracked at the *observation event*, not the publisher. One survey repeated in a state report, a
    permit filing and a 10-K is one `ObservationLineage` with three citations, never three measurements.
    Transformations, shared calibration parameters and common source documents carry stable ancestry ids, and
    derived claims inherit both their restrictions and their uncertainty ancestry.
  - A latent shared by airspace, life and gas is perturbed once in any comparison. Unknown dependence widens or
    withholds the decision claim; it never defaults to independence.
  - Evidence class is not a ladder: exact arithmetic on an assumed input stays assumption-dependent, and a
    `Derived` wrapper cannot hide `Synthetic` or restricted ancestry.
  - Flip views derive from the decision boundary.
  - *Why:* remaining capacity is a difference of two uncertain parts. Varying them one at a time understates the
    risk that a near-full site flips a ranking (C016).
- **ADR-CLAIM-05 (amended after review A04). `QuantitySet` is the representation for any quantity with ≥ 2
  method members, and every set states its semantics.**
  - Members keep their own evidence class, basis and `SetSemantics`: target, interpretation (certified
    enclosure, partial identification, statistical interval with nominal coverage, scenario support,
    structural alternative, or unidentified), population, conditioning information, assumption set and
    dependence model.
  - **Intersection is legal only for jointly valid restrictions**: deterministic constraints and certified
    enclosures under shared assumptions. Three independent 95% confidence intervals intersect to a set that
    covers the truth with probability 0.95³ = 85.74%, not 95%. Statistical members combine only through a
    named fusion procedure with calibration evidence. Competing structural models combine as a union, a
    model-indexed set or a declared mixture, never an intersection.
  - The intersection is computed only on a common basis.
  - An empty intersection is a typed `Contradiction` with both sets shown (FWASTE-REF-904). It is never averaged
    away.
  - *Why:* in B4's CA bench, the three empty intersections were exactly the three sites where a single source would
    have misled. X1 adds the caveat that they are incompatibility witnesses, not proof of which source is wrong
    (ADJ-21). An empty intersection of statistical members is an incompatibility *diagnostic*; only an empty
    intersection of jointly valid constraints is hard infeasibility under the shared assumptions.
  - DecisionGrade is decision-specific (loss and coverage requirements for the decision served), never a count
    of sources. A second correlated report or a wider band cannot earn it.
- **ADR-CLAIM-06 (new; review R01). Every audited claim carries a verification level.**
  - `VerificationLevel`: `SourceInspected` | `ArithmeticReproduced` | `BenchmarkRerun` |
    `IndependentlyAdjudicated` | `ProspectivelyValidated`. The C-rows of Appendix C are re-labelled with it; the
    MOR status words (VERIFIED, PARTIALLY_SUPPORTED) record agreement, not which of these was done.
  - A review bundle (BD-007) packages the claim ledger, source hashes and lawful acquisition instructions where
    bytes cannot be shared, parser versions, join and adjudication records, commands, expected outputs and the
    correction history, so a fresh reviewer can rerun the TX/CA statistics.

### 8.4 Types and interfaces (DESIGN)

```rust
// fwaste-core::claim
pub enum WorldKind { Sim, Replay, Shadow, Reality }

pub enum EvidenceClass {
    Measured { instrument: InstrumentClass },        // certified scale, survey, meter
    Reported { reporter: ReporterId, method: MethodFlag }, // GHGRP HH, state annual report, 10-K
    Derived { derivation: DerivationId },             // exact arithmetic on stated operands
    ModelledCalibrated { model: ModelId, calib: CalibrationId },
    ModelledAuthority { set: AuthoritySetId },        // CAA / inventory / GHGRP defaults (ADJ-03)
    ModelledUncalibrated { model: ModelId },
    Transferred { from: SupportRef, rule: TransferRuleId }, // joined-site error to unjoined: refused (C021)
    Elicited { panel: PanelId },
    Assumed { by: PrincipalId, reason: ReasonId },
    Synthetic { world: WorldId },                     // Sim only; never mixed into twin claims (L4)
    Assertion { by: PrincipalId },
}

// Orthogonal dimensions (review A06): stale, conflicted and redacted are not mutually exclusive.
pub struct KnowledgeStatus {
    pub availability: Availability,   // Observed | NotObservableInLane { lane } | MissingUnknown | Unmatched
                                      // | ConfirmedCensored { applicability: ClaimId } | NotApplicable
    pub freshness: Freshness,         // Current | Stale { clock: StalenessClockId }
    pub consistency: Consistency,     // Consistent | Conflicted { contradiction: ContradictionId }
    pub visibility: Visibility,       // Visible | Redacted { scope: VisibilityScope }
    pub estimation: Estimation,       // Known | Estimated | Unknown
}
pub enum DecisionStatus { Determinate, Indeterminate { witnesses: Vec<WitnessRef>, next: NextActionRef } }
pub struct SetSemantics { pub target: MeasurandId, pub interp: SetInterpretation, pub nominal_coverage: Option<f64>,
    pub population: PopulationRef, pub conditioning: EvidenceCutId, pub assumptions: AssumptionSetId,
    pub dependence: DependenceModelRef }
pub enum SetInterpretation { CertifiedEnclosure, PartialIdentification, StatisticalInterval, ScenarioSupport,
    StructuralAlternative, Unidentified }
pub struct ObservationLineage { pub event: ObservationEventId, pub citations: Vec<SourceDocId>,
    pub shared_errors: Vec<CommonModeErrorId> }

pub enum MeasurandFamily {
    World { operator: ObservationOperatorId },    // ticket mass, survey surface, gas flow
    Contract { rule: RuleEditionId },             // billed loose cy, franchise rate, pay quantity
    Counterfactual { comparator: ComparisonSpecId }, // avoided disposal, removed route-day
    Authority { set: AuthoritySetId },            // regulatory default inputs
}

pub struct ClaimRecord {
    pub world: WorldKind,
    pub subject: SubjectRef,            // site, unit, cell, parcel, route-day, account, market
    pub measurand: MeasurandId,
    pub support: SupportRef,            // §10.4 support levels
    pub time: TemporalStamp,            // valid-time interval + transaction time (§9.4)
    pub cut: EvidenceCutId,
    pub representation: Representation, // Point | Interval{kind} | QuantitySet | Category | Absent
    pub evidence: EvidenceClass,
    pub knowledge: KnowledgeStatus,
    pub lineage: Vec<ObservationLineage>, // review A05
    pub verification: Option<VerificationLevel>, // review R01
    pub basis: BasisVector,             // §9: mass, volume state, moisture, energy, price, accounting
    pub absence: Option<AbsenceRecordId>,
    pub determinism: DeterminismClass,  // §13
    pub forecast: Option<ForecastId>,   // §11
    pub relations: EvidenceRelations,   // ancestry, influence, restrictions (licence tier, tenant)
    pub supersedes: Option<ClaimId>,
}

pub struct QuantitySet {
    pub measurand: MeasurandId,
    pub common_basis: BasisVector,
    pub members: Vec<SetMember>,        // one per method; each its own ClaimRecord and SetSemantics
    pub fusion: FusionRule,             // Intersect (jointly valid constraints only) | Union | ModelIndexed
                                        // | NamedFusion { procedure, calibration }
    pub intersection: IntersectionResult, // Interval | Empty(ContradictionId) | NotComputable(reason)
    pub coverage: CoverageTier,         // Catalogue | QuantifiedOneMethod | DecisionGrade
    pub staleness: StalenessTerm,       // grows with time since last envelope event (ADJ-20)
}

pub enum IntervalKind { CertifiedEnclosure, PartialIdentification,
    UncertaintyUnderAssumptions { set: AssumptionSetId } }
```

**Measurand families with waste examples.**

| Family | Waste examples | Claim limit |
|---|---|---|
| World | Ticket net mass; survey surface; LFG flow; leachate gallons; bale weight | Observation or model at its declared support |
| Contract | Billed loose cy (E142); lifts; franchise rate; escalator index; take-or-pay tons | Rule edition and its inputs |
| Counterfactual | Avoided third-party tip; removed route-day; displaced MSW airspace | Sim contrast, or bounds indexed by assumption (ADJ-26) |
| Authority | CAA L0 = 170 m³/Mg, k = 0.05/yr; GHGRP oxidation (Table HH-4 fractions since RY2013 [U]); DOC defaults (E301, E610) | A reference set for a purpose, never a measurement (FWASTE-REF-200) |

**Knowledge dimensions.** The meanings are inherited (aggregates §8.4), split into orthogonal dimensions after
review A06, with waste examples:
- `Stale`: LMOP WIP dated 2022 used as current (FWASTE-REF-231).
- `Conflicted`: an empty intersection of GHGRP and state remaining capacity.
- `NotObservableInLane { Public }`: actual tip fees (E222). The same fee can be observed in a tenant's invoice;
  that is a visibility difference, not a property of the fee.
- `Indeterminate`: a special-waste sign whose T* lies inside the life set (KA-61: 13.18 yr at r = 7%). The answer
  carries a robust-accept price.

**Absence classes.**

| Class | Waste example | Numeric treatment |
|---|---|---|
| A0 | Landfill outside the mirrored states | No contribution |
| A1 | Unsearched state (R3 "UNK" class) | No contribution; never "none" |
| A2 | State searched; no per-site capacity published (PA, WA, OR, IN) | Conditional negative with effort and expiry |
| A3 | Facility confirmed below the GHGRP HH applicability threshold, with applicability evidence | Censored on generation; nothing about capacity |
| A5 | Absent row with no applicability evidence (join failure, unmirrored vintage, late publication) | `MissingUnknown` or `Unmatched`; no bound |
| A4 | A "we looked" assertion with no record | Unknown |

### 8.5 Invariants and guards

- **INV-CLAIM-1.** No `Claim<T>` exposes `T` without its `BasisVector` and `EvidenceClass` (INV-P2).
- **INV-CLAIM-2.** `Synthetic` claims never enter a twin or Shadow store. A twin claim never enters a Sim world
  except through §41's world generator, which relabels it.
- **INV-CLAIM-3.** `Transferred` from a joined, scaled, large-site reference class to an unjoined or sub-threshold
  site is refused unless the transfer rule declares the coverage indicator and a widened prior (C021).
- **INV-PHYS-1 (B1).** One comparison uses one physics tier and one parameter set Θ. A mixed-tier comparison is
  refused (FWASTE-REF-811) and a promotion needs a flip witness (FWASTE-REF-801).
- **G-CLAIM-1.** Point requests against set-only quantities return the set and FWASTE-REF-230 (exit 3), unless the
  caller asked for a member by method.

### 8.6 Refusals and verbs

| Code | Exit | Refusal → next action |
|---|---|---|
| 200 | 3 | Authority parameter queried as a measurement → `fwaste lfg authority --purpose` |
| 201 | 3 | `Estimated` ceiling exceeded → procure an observation |
| 202 | 4 | Unstated uncertainty: NoClaim for point use → obtain justified bounds under named assumptions; never wrap a point in an invented interval (review A22) |
| 210 | 3 | Claim without evidence class or basis (INV-P2) → `fwaste claim why <id>` |
| 230 | 3 | Point value asked of a set-only twin quantity → `fwaste site show <id> --set` |
| 231 | 4 | Source past its staleness clock → `fwaste source status <src>` |
| 232 | 4 | Back-cast history (method OTHER) cited as measured → `fwaste claim why <id>` |
| 213 | 3 | Statistical or structural members intersected without a jointly valid basis, or without a named fusion rule (review A04) → `fwaste claim fuse --rule <r>` |
| 214 | 3 | Independence assumed between claims that share an observation lineage or calibration (review A05) → `fwaste claim lineage <id>` |
| 217 | 3 | Absent source row read as a censored or zero value without applicability evidence (review A06) → mark `MissingUnknown` or `Unmatched` |
| 904 | 4 | Empty intersection of sources (both sets shown) → `fwaste twin conflict show <id>` |

**Verbs.**
- `fwaste claim show <id>`, `fwaste claim why <id>` (ancestry, influence, evidence class, absence),
  `fwaste claim diff <a> <b>`.
- `fwaste set show <id> --members`.

### 8.7 Gates, kills, OPEN and what it does not claim

- **GATE-CLAIM-01 (M0).** Every verb's `--json` output passes the schema check:
  - no bare number;
  - basis present;
  - evidence class present;
  - knowledge state present.
  Command: `xtask check-envelopes` over the KA corpus. Pass means 0 violations.
- **OPEN-CLAIM-1.** Whether `Elicited` claims are allowed in v1. Owner: lead. Due: M1. Fail-closed default: not
  allowed.
- **Does not claim.** A claim's evidence class says how it was produced, not that it is true. `Measured` means an
  instrument read it, not that the instrument was right. Scale certification is a `Reported` claim about the
  scale.

## 9. Units and bases, money and time

### 9.1 What it owns and decisions served

Waste is a units minefield. P02 hit seven traps in one reproduction (C013, C019, E211):
- metric t vs short tons, a 10.2% bias if uncorrected;
- cy that might be loose, gate, in-place or with cover;
- a fixed 1,200 lb/cy density, a +20% bias;
- fiscal vs calendar years;
- a capacity unit that was really a rate;
- per-activity vs per-facility capacity;
- repeated method rows.

The units layer exists so that no decision can silently cross a basis.

### 9.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| f64 with unit string | KILL | Never |
| `CustodyMass(i128 µg)`: exact integer arithmetic | ADOPT (B1 H-B1-1A, amended by X1-02 and review A01) | Custody arithmetic over a declared input-resolution domain |
| Exact conservation everywhere | KILL (X1-02; ADJ-01) | Only across scaled edges |
| Volume as a conserved quantity | KILL (B1 H-B1-1B) | A state-indexed measurement |
| Volume custody for volume-billed service | ADOPT narrowly (X1-04; ADJ-01c) | Service measures on accounts |
| A density constant | KILL (C019; FWASTE-REF-102, -110) | A measured site latent at a named state |

### 9.3 Decisions

- **ADR-CORE-01. Mass is `CustodyMass(i128)` in micrograms.**
  - 1 lb = 453,592,370 µg exactly. 1 short ton = 907,184,740,000 µg exactly. 1 t = 10¹² µg.
  - **Input-resolution contract (amended after review A01).** A ticket is exactly representable only inside a
    declared resolution domain. Admitted quanta are multiples of 0.1 lb (45,359,237 µg), 1 kg, 0.001 st and
    0.001 t. 0.01 lb is 4,535,923.7 µg, not an integer, so a finer literal is stored as its original decimal
    and unit with an exact rational conversion and a typed `RoundingResidual` at an explicit quantization
    boundary, or refused.
  - Numerical allocation residuals (dividing 1 µg three ways) are kept apart from physical measurement residuals.
    Division, prorating and conversion to book-currency minor units use checked arithmetic and a named rounding
    policy.
  - The range is ±1.7014 × 10³⁸ µg, about 1.7 × 10²⁶ t, which far exceeds any national total.
  - *Why:* conversion drift across billions of tickets must be zero, so that a mass-balance residual is a physical
    or measurement signal, never rounding (KA-WST-39: +1,006,784,311,400 µg residual reproduced exactly).
- **ADR-CORE-02. A ticket is a measurement with a scale class.**
  - Scale classes: `CertifiedStatic`, `InMotion`, `Estimated`, `VolumeDerived`, `Unscaled`.
  - Conservation is asserted only across edges where both sides are `CertifiedStatic` or `InMotion` with declared
    tolerance.
  - Every other move is an `EstimatedMovement` with an interval (ADJ-01).
  - *Why:* X1-02. Exact arithmetic is not exact observation. Tare, calibration and rounding are measurement error.
- **ADR-CORE-03. Volume is a `VolumeState`-indexed measurement.**

  ```rust
  pub enum VolumeState {
      Loose, Cart, CompactedInTruck, Baled, InPlace { cover: CoverInclusion }, Gate, Permitted,
  }
  pub enum CoverInclusion { WasteOnly, WithDailyCover, Gross }
  ```

  - Volumes in different states never add (FWASTE-REF-101).
  - Mass ↔ volume conversion only goes through a `DensityClaim` at a named state and support (FWASTE-REF-141).
- **ADR-CORE-04. Moisture and composition bases are explicit.**
  - Bases: as-received / dry / volatile solids / DOC.
  - Biochemical methane potential is on a stated basis (FWASTE-REF-103; KA-WST-03: w_dry 0.25 gives w_wet
    0.20, and w_wet 0.25 gives w_dry 0.3333).
- **ADR-CORE-05. Energy and attributes are explicit.**
  - Energy carries HHV vs LHV, MMBtu, kWh, scf at stated standard conditions, and GGE/DGE.
  - Attributes are separate from commodity value (FWASTE-REF-405). Attributes are D3/D5 RINs (77,000 Btu LHV per
    RIN gallon, 40 CFR 80.1415(b)(5)), CWCs, 45Z and LCFS credits.
  - *Why:* C004. Attributes are first-order and policy-clocked. Mixing them with gas value hides a 2.6–3.9× factor.
- **ADR-CORE-06. Money is `Money(i128)` in micro-units with a currency and a price basis.**
  - Price bases: `PostedSchedule` | `PostedQuote` | `Contracted` | `Internal` | `NetOfIntercompany` (B3; renamed
    after review E17: a posted fee is an observation of a schedule for a service bundle and customer class, not a
    ceiling on the all-in payable charge). An upper bound is derived only from a validated rule for the same
    bundle.
  - Accounting basis: US GAAP | IFRS | GASB (public systems, FL-4; GASB 18 for landfill closure).
  - Mixed bases in one series are refused (FWASTE-REF-179). An internal transfer price is never a decision input
    (FWASTE-REF-173; KAT-WST-03).
- **ADR-CORE-07. Time is `WasteTime`, bitemporal, with seven clocks.**
  - Clocks: Event, Hour, Day, Week, Month (added after review: billing and FA close are monthly), Quarter,
    Year.
  - Every claim has a valid-time interval and a transaction time ("as known at").
  - Per-year rates declare a `YearBasis`: calendar, fiscal with its start month (TX FY Sep–Aug), or reporting year
    (FWASTE-REF-120).
  - *Why:* INV-P13; X-H5. Calibration that reads a later revision leaks the future.
- **ADR-CORE-11 (new; review A02). Exact quantities cross every boundary as canonical decimal strings.**
  - JSON numbers are exact only to ±(2^53 − 1) (RFC 8259 §6), which is about 9,007 t in micrograms. Every exact
    quantity (`CustodyMass`, `Money`, rational numerators and denominators) serializes as a typed object
    `{amount: "<canonical decimal string>", quantum, unit, basis}`.
  - Canonical form: no leading zeros, a single zero, "-" only for negatives, fixed scale per quantum, sorted keys,
    duplicate keys rejected, NFC strings, no non-finite floats. Hashes are taken over this canonical semantic
    encoding, never over pretty-printed JSON. A rounded display value travels beside the exact one and never
    replaces it.
- **ADR-CORE-12 (new; review E01). Every money value that has been discounted says to which date.**
  - `PvMoney { amount, valued_at, curve }` is distinct from `Money`. Discounting a `PvMoney` again is refused
    (FWASTE-REF-123), as is adding values at different `valued_at` dates.
  - The gym objective uses an `ObjectiveConvention` (§42.5): currency, nominal or real with base year, price
    date, valuation date, cash-flow boundary and discount curve.

### 9.4 Types and interfaces (DESIGN)

```rust
// fwaste-core::units
#[derive(Copy, Clone, Eq, Ord)] pub struct CustodyMass(i128);          // µg
pub enum MassBasis { AsReceived, Dry, VolatileSolids, Doc, Carbon }
pub enum ScaleClass { CertifiedStatic, InMotion { tol_ppm: u32 }, Estimated, VolumeDerived, Unscaled }
pub struct MassMeasurement { pub mass: CustodyMass, pub basis: MassBasis, pub scale: ScaleClass,
                             pub tare: TareSource, pub instrument: Option<InstrumentId> }
pub struct Volume { pub m3_micro: i128, pub state: VolumeState }   // quantum 10⁻⁶ m³ (1 cm³), not µm³
pub struct SourceQuantity { pub literal: DecimalLiteral, pub unit: UnitId, pub resolution: Quantum }
pub struct PvMoney { pub amount: Money, pub valued_at: Date, pub curve: CurveId }      // ADR-CORE-12
pub struct DensityClaim { pub claim: ClaimId, pub state: VolumeState, pub support: SupportRef,
                          pub value: Interval<KgPerM3>, pub auf_kind: Option<AufKind> }
pub enum AufKind { Gross, NetApparent, WasteOnly }                     // ADJ-02
pub enum EnergyBasis { Hhv, Lhv }
pub struct Energy { pub mmbtu_micro: i128, pub basis: EnergyBasis, pub std: Option<StdConditions> }
pub enum PriceBasis { PostedSchedule, PostedQuote, Contracted, Internal, NetOfIntercompany }
pub struct Money { pub micros: i128, pub ccy: Ccy, pub level: PriceLevel, pub price_basis: Option<PriceBasis>,
                   pub acct_basis: Option<AcctBasis> }
pub enum PriceLevel { Nominal, Real { base_year: u16 } }               // review: rates and flows must match
pub enum AcctBasis { UsGaap, Ifrs, Gasb }
pub struct WasteTime { pub valid: TimeInterval, pub known_at: TxTime, pub clock: Clock,
    pub year_basis: Option<YearBasis> }
pub enum Clock { Event, Hour, Day, Week, Month, Quarter, Year }
pub struct BasisVector { pub mass: Option<MassBasis>, pub volume: Option<VolumeState>,
    pub energy: Option<EnergyBasis>,
                         pub price: Option<PriceBasis>, pub acct: Option<AcctBasis>, pub year: Option<YearBasis> }
```

**Exact identities (E501, KA-WST-01/02/66):**
- 1 st = 0.90718474 t (exact); 1 t = 1/0.90718474 st.
- 1 cy = 0.764554857984 m³ (exact).
- 1,200 lb/cy = 0.60 st/cy = 711.9317 kg/m³.
- L0 100 m³/Mg = 3,203.69 ft³/st (KA-WST-02).
- 1 t ≈ 1.10231131 st (rounded display of the exact reciprocal).

These are `Derived` with zero numerical uncertainty. The `DensityClaim` they attach to is never zero-uncertainty.

### 9.5 Invariants and guards

- **INV-CORE-1.** No arithmetic between `Volume`s of different `VolumeState`.
- **INV-CORE-2.** No mass ↔ volume conversion without a `DensityClaim`.
- **INV-CORE-3.** No "ton" without `t` vs `st` (FWASTE-REF-100).
- **INV-CORE-4.** Money series carry one price basis and one accounting basis.
- **INV-CORE-5.** A rate carries its `YearBasis`. A cross-source comparison aligns periods or states the offset. P02
  states that its TX comparison carried an uncorrected 8-month offset.
- **G-CORE-1.** `t vs st vs cy` without a declared AUF set gives FWASTE-REF-906 at the twin boundary and
  FWASTE-REF-112 in operations.

### 9.6 Refusals and verbs

| Code | Exit | Refusal → next action |
|---|---|---|
| 100 | 3 | Mass or energy basis missing or mixed, or a bare "ton" → name the basis: st or t |
| 101 | 3 | Volume without `VolumeState`, or summed across states → restate, or use mass |
| 102 | 3 | Density as a constant → `fwaste airspace auf --def <d>` |
| 103 | 3 | Moisture or BMP basis swap → convert (KA-WST-03) |
| 110 | 3 | Fixed-density conversion presented as a site fact → use the site's density set as a latent interval (C019, ADJ-20) |
| 120 | 3 | Per-year rate without `YearBasis` → state it |
| 140 | 3 | Payload lacks a weight or volume basis → weight rule + body + density state |
| 141 | 3 | tons ↔ yd³ via a density with no named state → name the state |
| 179 | 3 | Mixed price bases in one series → re-basis or split |
| 123 | 3 | A present value discounted again, or values at different `valued_at` dates added (review E01) → restate at one valuation date |
| 126 | 3 | Exact mass outside the declared input-resolution domain without a `RoundingResidual` (review A01) → keep the source literal and quantize explicitly |
| 405 | 3 | RNG attributes merged with commodity value → split per E130 |
| 906 | 3 | t vs st vs cy without a declared AUF set → `fwaste robot-docs units` |

**Verbs.** `fwaste units convert --from <q> --to <basis> [--density <claim>]` refuses when the conversion needs a
density it has not been given. `fwaste robot-docs units` prints the basis grammar with examples.

### 9.7 Gates, kills, OPEN and what it does not claim

- **GATE-CORE-01 (M0).**
  - KA-WST-01/02/03/66 must be exact.
  - A property test over 10⁶ random tickets at the admitted quanta of lb, kg, st and t must round-trip with zero
    residual; a finer literal (0.01 lb) is carried as its original decimal with an exact rational conversion and
    a typed `RoundingResidual`, or refused, never rounded silently (review A01).
  - Command: `cargo test -p fwaste-core units::`.
- **OPEN-CORE-1.** Canadian provincial unit conventions (metric tonnes; cubic metres). Owner: TWIN lead. Due: M2.
  Fail-closed default: native units with an explicit conversion claim.
- **Does not claim.** That any operator's or agency's "ton" or "cy" means what its label says. The basis of every
  external figure is itself a claim with evidence (OPEN-AIR-1: external AUF definitions are unknown).

## 10. Spatial support, road network, drive time and catchments

### 10.1 What it owns and decisions served

Waste markets are spatial. Collection competes on minutes and route adjacency. Disposal competes on delivered cost
over feasible paths: direct haul, transfer, rail, barge (E143, E118). This section owns:
- support levels;
- the compiled road network;
- drive-time and delivered-cost surfaces;
- the catchment contract consumed by §17, §20, §30 and §39.

### 10.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| County or state as a market | KILL (DR1, E143) | Reporting rollup only |
| Fixed 25–35 mi radius (E140) | DOWNGRADE to a screen (X1-07; ADJ-11) | First-pass screen; never a market |
| Catchment = dominance set over an explicit feasible path set | ADOPT (B3, amended by ADJ-11) | Disposal markets and limit prices |
| `LegalMarketDefinition` | ADOPT as a separate object (B3) | HHI and remedy analysis only |
| Route-adjacency territory | ADOPT (B2, B3) | Collection markets and churn geography |

### 10.3 Decisions

- **ADR-GEO-01. Support levels are typed.** Levels: stop, lift, route-day, truck, load, cell, unit, site, catchment,
  market, state, nation. A claim's support is checked against the consumer's support. Aggregation goes upward only
  through declared rollups. Downward allocation is refused (FWASTE-REF-901: a site claim from a state, company or
  national fit).
- **ADR-GEO-02 (amended after review A19/A17). The road network is compiled per snapshot in separable layers.**
  - Layers: base topology; a turn-expanded legality layer (turn prohibitions, one-way service direction,
    entrance location, depot access); a vehicle profile (height, axle and gross weight, length, hazmat); metric
    customization; and time dependence.
  - Time dependence uses a time-dependent contraction hierarchy (Batz et al.) or a declared discretized-time
    approximation with error bounds and a FIFO assumption. A static CH is not assumed to be correct for
    time-dependent travel, turn costs or vehicle-specific forbidden edges.
  - Every route answer carries a witness path, not only a travel-time scalar. Legal feasibility is tested
    exactly; travel-time accuracy has a tolerance.
  - Each snapshot carries a hash and its dataset-version-use rights (§36.3 ADR-TWIN-14): OSM data are ODbL, a
    share-alike database licence that permits commercial use with attribution and share-alike obligations on
    derived databases; they live in an isolated store whose outputs carry those obligations (E215).
  - TIGER/Line is T1. DOT truck networks are T1/T3.
  - *Why:* every marginal stop quote, disposal-trip time and catchment depends on drive time. A single compiled
    artifact makes all of them replayable.
- **ADR-GEO-03. Paths are typed and carry constraints.**
  - A `FeasiblePath` (origin → node) is one of: direct haul; transfer then long haul; transfer then rail; barge.
  - Each carries:
    - capacity per period;
    - contract restrictions (take-or-pay, exclusivity);
    - switching cost;
    - service equivalence;
    - a law tag: flow control (FWASTE-REF-843), franchise exclusivity, import bans.
  - Limit prices and catchments are computed over these paths (ADJ-11).

### 10.4 Types and interfaces (DESIGN)

```rust
// fwaste-core::geo (M0 types) ; fwaste-geo (ingest, M2: network compile)
pub enum SupportLevel { Stop, Lift, RouteDay, Truck, Load, Cell, Unit, Site, Catchment, Market, State, Nation }
pub struct RoadSnapshot { pub id: SnapshotId, pub hash: Digest, pub licence: LicenceTier, pub as_of: WasteTime }
pub enum PathKind { DirectHaul, TransferLongHaul { xfer: NodeId }, TransferRail { xfer: NodeId, railhead: NodeId },
                    Barge { dock: NodeId } }
pub struct FeasiblePath {
    pub origin: OriginCell, pub dest: NodeId, pub kind: PathKind,
    pub cost: Interval<MoneyPerTon>, pub time: Interval<Minutes>,
    pub capacity: Option<CapacityCalendarRef>, pub contract: Vec<ContractConstraintRef>,
    pub switching_cost: Option<Money>, pub law: Vec<LawTag>, pub service_equiv: ServiceClass,
}
pub struct Catchment {                      // dominance set (ADJ-11)
    pub node: NodeId, pub path_set: PathSetId, pub price_basis: PriceBasis,
    pub dominated_origins: OriginSetRef, pub contested: OriginSetRef, pub as_of: WasteTime,
}
pub struct LegalMarketDefinition { pub source: EvidenceRef, pub product: ProductMarket, pub geography: GeoRef,
                                   pub hhi: Option<Interval<f64>>, pub remedy: Option<RemedyRef> }
```

### 10.5 Invariants, refusals and verbs

**Invariants.**
- **INV-GEO-1.** A catchment names its path set and price basis.
- **INV-GEO-2.** A catchment is never cited as a legal market (FWASTE-REF-402).
- **INV-GEO-3.** No path crosses a flow-control or franchise law tag that forbids it. Legal constraints are
  constraints, never priced (INV-P6).

**Refusals.**

| Code | Exit | Refusal → next action |
|---|---|---|
| 402 | 3 | Catchment HHI stated as a legal market → use `LegalMarketDefinition` |
| 440 | 3 | Catchment or regional life requested as a point → `fwaste market catchment show` |
| 843 | 7 | Parcel routed against flow control → allowed destination only |
| 901 | 3 | Site claim from a state, company or national fit → `fwaste site show <id> --members` |

**Verbs.**
- `fwaste geo snapshot list|show`
- `fwaste geo time --from <cell> --to <node>`
- `fwaste market catchment show <node> --paths`
- `fwaste market paths --origin <cell>`

### 10.6 Gates, OPEN and what it does not claim

- **GATE-GEO-01 (M2; amended after review A19).**
  - Finite-network exact shortest-path oracles pass first, including adversarial bridge, turn, gate-entrance,
    midnight/DST and time-window cases: 0 illegal paths.
  - On 50 seeded origin–destination pairs, compiled drive times agree with a reference router run with the
    *same vehicle legality and snapshot* within ±5% at p90. A passenger-car router cannot bless a truck path.
  - A recompile from the same snapshot is byte-identical.
- **OPEN-GEO-1.** Which OSM-derived outputs are Produced Works and which are derivative databases, use by use.
  Owner: lead and counsel. Due: M2. Default: an isolated open-road service whose catchment outputs carry
  attribution and the ODbL share-alike obligation; no claim that ODbL forbids commercial use.
- **Does not claim.** That a catchment is an antitrust market. That drive time is congestion-accurate below a
  15-minute bin (DESIGN target).

## 11. Forecast registry, proper scores, monitors and the honesty loop

### 11.1 What it owns and decisions served

Waste decisions run on forecasts. Examples:
- tonnage, the lesson of SF's $22.5M over-projection (E145);
- landfill life;
- gas generation;
- commodity prices;
- churn;
- attribute prices.

The registry makes forecasts falsifiable. A forecast is registered before its resolution data exist, under an
independent time witness (INV-P4). It is scored with a proper score, and the score history is visible to every
consumer.

### 11.2 Decisions

- **ADR-FCST-01. Register before resolve.** Registration records:
  - the estimand;
  - the horizon;
  - the as-known-at evidence cut;
  - the distribution, as quantiles or a sample digest;
  - the scoring rule (CRPS for continuous, log score for categorical);
  - the resolution source.
  A forecast whose resolution data predate registration is refused (FWASTE-REF-206).
- **ADR-FCST-02 (amended after review A07). The target vintage is registered in advance.**
  - A forecast names its target before resolution: the first release, a named later vintage, or a finalization
    rule. Both are legitimate prospective targets.
  - The forecast is frozen. First-release and later-vintage scores are stored separately, with a revision
    ledger explaining the differences. Scoring an *unchanged* forecast against corrected truth is allowed;
    re-running or recalibrating the model on later information is a new forecast or a labelled backtest.
  - Resolution delay, late publication, censored or unresolved outcomes and revision windows are declared.
  - *Why:* v1.0 read only the first release, which scores the forecaster on predicting reporting errors.
    Hindsight comes from changing the forecast, not from scoring it against a better measurement.
- **ADR-FCST-03. Monitors with action thresholds.** Each registered model has a running score against a declared
  baseline:
  - tonnage: seasonal naive;
  - gas: LandGEM with the authority set for comparison only, never as truth;
  - AUF: survey-ratio.
  A monitor breach demotes the model's claims to `Estimated` with a widened interval until recalibrated.

### 11.3 Types (DESIGN) and refusals

```rust
// fwaste-ledger::forecast_registry
pub struct ForecastRecord {
    pub id: ForecastId, pub estimand: MeasurandId, pub subject: SubjectRef, pub horizon: TimeInterval,
    pub cut: EvidenceCutId, pub dist: DistRef, pub rule: ScoringRule, pub resolution: ResolutionSourceId,
    pub registered: TimeWitness, pub model: ModelId, pub baseline: ModelId,
    pub target_vintage: VintageRule,   // FirstRelease | NamedVintage | FinalizationRule (review A07)
}
pub enum WitnessStrength { LocalSequence, OperatorAttested, IndependentlyWitnessedBefore { anchor: AnchorRef },
    MultiWitness { anchors: Vec<AnchorRef> } }                          // review A08
pub enum ScoringRule { Crps, Log, Brier, IntervalScore { alpha: f64 } }
pub struct Resolution { pub forecast: ForecastId, pub value: ClaimId, pub known_at: TxTime, pub score: f64 }
```

| Code | Exit | Refusal → next action |
|---|---|---|
| 206 | 3 | Forecast registered after resolution data existed → re-register with a future horizon |
| 207 | 3 | Calibration and validation share a path → split windows |
| 208 | 3 | Backdated knowledge path in calibration (bitemporal) → replay as known at the cut |
| 215 | 3 | Forecast re-run or recalibrated on later information and scored as the original (review A07) → register a new forecast or label it a backtest |
| 216 | 4 | Public prospective claim backed only by a `LocalSequence` witness (review A08) → anchor externally before the outcome |
| 806 | 3 | Gas point forecast without coverage and metered history → scenario band |

**Verbs.**
- `fwaste forecast register|score`
- `fwaste forecast show <run> [--forecast <key>] [--as-known-at <t>]`: every forecast the ledger at `<run>` held at the
  cut, with its record, witness, resolutions and scores, and whether it may back an internal or a public prospective
  claim (FWASTE-REF-206, FWASTE-REF-216)
- `fwaste forecast monitor <run> --monitor <file> [--as-known-at <t>]`: a declared monitor (ADR-FCST-03) evaluated at
  the cut
- `fwaste forecast leaderboard --model <id>`. This is per model and per tenant, never a cross-tenant agent
  scoreboard (IW #26).

### 11.4 Gates, OPEN and what it does not claim

- **GATE-FCST-01 (M1.5).** A registered tonnage forecast on Analog-Vertical-01 resolves with CRPS no worse than the
  seasonal-naive baseline over ≥ 20 sealed world-quarters, by a paired sign test at α = 0.05. The forecaster's
  hash is committed before the worlds are drawn.
- **GATE-DATA-02 (M1; ADJ-20).** A planted later revision must not change any calibration result computed as known
  at an earlier cut.
- **OPEN-FCST-1 (narrowed after review A08).** Which external anchor (RFC 3161 TSA, a pushed signed tag, or
  both) serves `IndependentlyWitnessedBefore`. Owner: LEDGER lead. Due: M1. Decided now: witness strength is
  typed. A local counter and signed hash chain prove order relative to their checkpoints only, so they are
  `LocalSequence`; a public prospective claim needs `IndependentlyWitnessedBefore` the outcome. Event time,
  publication time, retrieval time and commit sequence are four different stamps. Default: local chain for
  Sim and backtests; no public prospective claim without an external anchor.
- **Does not claim.** That a well-scored model is right next time. That a forecast is a disclosure, for example of
  landfill life.

## 12. Guards, refusals, exit codes and no-claim flags

### 12.1 What it owns

How the system says "no":
- typed refusals with next actions;
- exit codes;
- eight no-claim flags hard-wired false;
- guards that run before effects.

Agents learn the system through its refusals (sibling lesson; E018, E026).

### 12.2 Decisions

- **ADR-CORE-08. Every refusal is a typed value.** It carries:
  - `code`: `FWASTE-REF-nnn`, in blocks per spine S10;
  - `exit`;
  - `cause`, which names the violated rule;
  - `evidence`, which names the claims involved;
  - `next`: a runnable verb with arguments;
  - `retry`: one of `never`, `after-change` or `idempotent`.
  *Why:* agents recover from refusals by running the next action. Free-text errors stall them (F5).
- **ADR-CORE-09. Exit codes per E026.** 0, 2, 3, 4, 5, 6, 7, 8, 9; never 1. `Indeterminate` is a success (0 or 4),
  never 9. Exit 9 means "outcome unknown; never retry blindly". It comes with an effect key to query (§13).
- **ADR-CORE-10. Eight no-claim flags, each a zero-sized type `false` with no setter.**
  - They appear in every envelope:
    1. `execution_authorized`
    2. `regulatory_compliance_claim`
    3. `engineering_signoff`
    4. `capacity_disclosure_claim`
    5. `emissions_report_claim`
    6. `waste_acceptance_determination`
    7. `competition_law_clearance_claim`
    8. `billing_entitlement_determination`
  - Wording guards (block 490–499) scan human-readable output for phrases that would assert any of them.

### 12.3 Types (DESIGN)

```rust
// fwaste-wire::noclaim
pub struct False;          // unit struct: a derived Serialize would emit `null` (review A03), so it is hand-written:
impl Serialize for False { fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_bool(false) } }
// Deserialize accepts only the JSON literal `false`; `true`, `null`, absence and non-booleans are rejected.
// The JSON schema pins every flag with `const: false`.
pub struct NoClaimFlags {
    pub execution_authorized: False, pub regulatory_compliance_claim: False, pub engineering_signoff: False,
    pub capacity_disclosure_claim: False, pub emissions_report_claim: False,
    pub waste_acceptance_determination: False, pub competition_law_clearance_claim: False,
    pub billing_entitlement_determination: False,
}
// fwaste-core::refusal
pub struct Refusal { pub code: RefCode, pub exit: ExitCode, pub cause: RuleId, pub evidence: Vec<ClaimId>,
                     pub next: NextAction, pub retry: RetryClass }
```

### 12.4 Wording guards (490–499)

| Code | Exit | Guarded phrase class → rewrite |
|---|---|---|
| 490 | 3 | "complies with", "in compliance" → "screened against <rule edition>; no compliance claim" |
| 491 | 3 | "certified", "engineered", "safe factor" → "screen result; engineering sign-off not claimed" |
| 492 | 3 | "remaining capacity is" (point, disclosure tone) → "admissible set …; not a capacity disclosure" |
| 493 | 3 | "emissions are", "report" → "modelled/reported estimate …; not an emissions report" |
| 494 | 3 | "acceptable waste", "non-hazardous" → "profile on file …; no acceptance determination" |
| 495 | 3 | "lawful", "cleared", "safe harbour" → strip; `competition_law_clearance_claim = false` |
| 496 | 3 | "customer owes", "overcharged" → "leakage claim (contrast); no billing determination" |
| 497 | 3 | "will", "guarantees" applied to a forecast → "forecast <id> (registered, scored)" |

### 12.5 Gates and what it does not claim

- **GATE-CORE-02 (M0; amended after review).** Every refusal code has a next action typed `cmd` (an argv with
  resolved placeholders) or `human`. Every `cmd` action runs in a test and exits 0 or 4. At most 25% of codes are
  `human`. Every registered verb has ≥ 1 refusal KA.
- **GATE-CORE-03 (M0; corpus grows at M1).**
  - A compile-fail test proves `NoClaimFlags` cannot be set true. Golden wire tests show eight JSON `false`
    literals through the CLI, MCP and the offline verifier; decoder tests reject `true` and `null` (review A03).
    Wording guards are presentation aids, never the authority boundary.
  - M0: a wording-guard corpus of 40 seeded sentences scores recall 1.0 and precision ≥ 0.9.
  - M1: the corpus grows to 200 sentences drawn from real envelopes; recall ≥ 0.98, precision ≥ 0.9.
- **Does not claim.** That the absence of a refusal means an action is lawful, safe or wise.

## 13. Ledger, CAS, provenance, determinism classes and replay

### 13.1 What it owns and decisions served

Every effect in `Sim`, every ingest and every gym receipt is written once, content-addressed, and replayable. That
covers custody moves, airspace debits, admissions, invoices and scores. An auditor, a lender or a fresh agent can
re-derive any number from its inputs (IW-10).

### 13.2 Decisions

- **ADR-LEDGER-01. Append-only journal plus content-addressed store (CAS).**
  - Effects are journal entries with three distinct identities (amended after review A09):
    - an `OccurrenceId`, assigned before any effect, stable across retries; a new real occurrence with an
      identical payload (two scheduled lifts, two equal recurring charges) gets a new id;
    - a `PayloadDigest` over the canonical payload; reusing an occurrence id with a different digest is a conflict
      (FWASTE-REF-532);
    - an `ExpectedState` version used only for admission. It never enters the occurrence identity, so a retry
      after an unrelated state change cannot mint a second key.
  - Payloads live in CAS by BLAKE3 digest.
  - Register-before-resolve applies to every effect with an external dependency (sibling pattern).
- **ADR-LEDGER-02. Exactly-once through retry.**
  - A retried intent with the same `OccurrenceId` and `PayloadDigest` returns the committed result.
  - A status lookup after the requester's mandate expires is answered to a currently authorized principal only,
    without leaking the receipt to the expired one.
  - A lost acknowledgement after commit replays to the same single effect.
  - This is the stack-use admission test (spine S7.2) and GATE-AUTH-02 (ADJ-24).
- **ADR-LEDGER-03 (amended after review A12). Determinism classes, and two different replay guarantees.**
  - `Bitwise`: integer kernels, custody, ledger.
  - `FloatProfile`: physics, LP, filters (E056). The profile pins ISA, toolchain, math library, target features,
    compiler flags, thread count, reduction order and tie-breaking; an ISA and toolchain label alone does not
    pin floating-point results.
  - `Statistical { seed, tolerance }`: Monte Carlo summaries.
  - **Stored-artifact integrity** is exact: a stored artifact always re-hashes to its digest.
  - **Computational replay** is exact only for `Bitwise` and same-profile `FloatProfile` runs. A `Statistical`
    recomputation yields an `EquivalenceCertificate` with prespecified distance metrics (distributional, not
    only means), sample budgets and tolerances; both the original and recomputed digests are stored.
- **ADR-LEDGER-04 (amended after review A13). Merkle-folded detail with summary postings, bound to a census.**
  - Tickets, lifts and route-days fold into monthly site-family summaries for FA (E046).
  - The fold's Merkle root is in the Workpaper, so any ticket can be proven *included*.
  - Inclusion is not completeness. Every summary binds a `CensusManifest`: scope, evidence cut, source sequence
    range, canonical primary keys, record count, duplicate policy, exclusions with reasons and control totals
    (an authenticated sum where it pays). "Included in this fold" and "complete for this population" are
    separate verifier results. The same contract applies to national imports and analog-world generation.
- **ADR-LEDGER-05. Bitemporal storage.** Every record has valid time and transaction time. Queries take
  `--as-known-at`. *Why:* INV-P13; X-H5.
- **ADR-LEDGER-06 (new; review A10). Atomic admission has a written crash-consistency protocol.**
  1. Prepare immutable payloads and persist them, with directory metadata, to the durability boundary.
  2. Acquire and fence the company cell (lease plus fencing token); a stale writer is rejected.
  3. Read the committed prefix and the current authorization; validate the complete joint transition.
  4. Publish exactly one commit record holding prior and new state roots and the occurrence id.
  5. Acknowledge only after the commit record reaches the declared durability boundary.
  - Recovery validates the committed prefix and reclaims unreferenced payloads. Single-host local filesystems
    are assumed; remote filesystems are refused until qualified.
  - FA workers use a durable outbox and request-status protocol. A local commit and an external commit are never
    called atomic because a request was hashed.
  - FrankenAggregates' ledger distinguishes synced immutable puts from qualified durable business commits; its
    fenced-cell contract is a review input, not code to copy blindly.
- **ADR-LEDGER-07 (new; review A11). Semantics are versioned, not only bytes.**
  - A `SemanticManifest` names schema version, canonical encoding, parser and dialect versions, unit-registry
    version, formula or model version, rule-pack edition, calendar and timezone rules, dependency closure and
    evaluator version. Hashes are domain-separated by artifact kind and format version.
  - Changing only a parser's unit rule changes the derived claim's identity. Old receipts verify under their
    original semantics. Historical bytes are never re-read under a new schema without a migration record.
- **ADR-LEDGER-08 (new; review A15). Retention, rebuild and privacy for append-only storage.**
  - Immutable minimal journal commitments are separate from encrypted payloads, personal-token mappings, replay
    checkpoints and rebuildable caches. Each data class has a retention authority.
  - When a payload expires or its key is destroyed, the receipt keeps its integrity evidence and the reference
    becomes an explicit `Expired` availability state; it is never resolved from a forbidden cache, and full
    reproducibility is not promised after an authorized deletion.
  - Reachability-aware CAS garbage collection, legal holds, verified backups, restore drills and index rebuilds
    from the journal are part of the M0 ledger.

### 13.3 Types (DESIGN)

```rust
// fwaste-ledger
pub struct OccurrenceId(Uuid);                   // assigned before effects; stable across retries (review A09)
pub struct PayloadDigest(Digest);                // canonical payload
pub struct ExpectedState(StateRoot);             // admission only; never part of identity
pub struct EffectKey { pub occurrence: OccurrenceId, pub payload: PayloadDigest }
pub struct CensusManifest { pub scope: ScopeRef, pub cut: EvidenceCutId, pub seq: SeqRange, pub count: u64,
    pub keys_root: Digest, pub exclusions: Vec<Exclusion>, pub control_totals: Vec<ControlTotal> } // A13
pub struct JournalEntry { pub key: EffectKey, pub world: WorldKind, pub cell: CellId, pub kind: EffectKind,
                          pub payload: CasRef, pub parents: Vec<EffectKey>, pub tx_time: TxTime }
pub enum EffectKind { CustodyMove, EstimatedMovement, Transformation, AirspaceDebit, SurveyEpoch,
                      Admission, ServiceEvent, Invoice, Payment, ContractEvent, LiabilityAccrual,
                      ScoreReceipt, IngestSnapshot, ForecastRegistration, Resolution }
pub enum DeterminismClass { Bitwise, FloatProfile { isa: Isa, toolchain: ToolchainId },
                            Statistical { seed: u64, tol: Tolerance } }
pub struct ReplayReport { pub entries: u64, pub mismatches: Vec<Mismatch>, pub class: DeterminismClass }
```

### 13.4 Invariants, refusals, verbs

**Invariants.**
- **INV-LEDGER-1.** No effect without a journal entry. In particular, no airspace consumption without a ledger entry
  (INV-P11; FWASTE-REF-111).
- **INV-LEDGER-2 (amended after review A12).** Stored artifacts always re-hash exactly. A `Bitwise` or
  same-profile `FloatProfile` replay reproduces every committed digest; a `Statistical` replay produces an
  `EquivalenceCertificate` instead.
- **INV-LEDGER-3 (amended after review A15).** Journal commitments are never deleted, and corrections are
  superseding entries. Payloads may expire under their retention authority; the reference then reads `Expired`.

**Refusals.**

| Code | Exit | Refusal → next action |
|---|---|---|
| 111 | 3 | Airspace consumed with no ledger entry → `fwaste airspace status` |
| 530 | 8 | CAS digest mismatch → quarantine the run; `fwaste-verify bundle` |
| 531 | 8 | Replay mismatch at the same determinism class → `fwaste replay diff` |
| 532 | 6 | Occurrence id reused with a different payload → reconcile intent, or mint a new occurrence |
| 533 | 9 | Outcome unknown after a lost acknowledgement → `fwaste effect status <key>` (never retry blindly) |
| 509 | 8 | Inclusion proof offered as population completeness, or census manifest missing or mismatched (review A13) → `fwaste-verify census <manifest>` |
| 510 | 6 | Ledger on an unqualified remote or network filesystem, or a stale fenced writer (review A10) → local qualified volume; re-acquire the lease |
| 511 | 5 | Payload expired or key destroyed under its retention authority (review A15) → reference reads `Expired`; no cache fallback |

**Verbs.**
- `fwaste replay <run> [--as-known-at <t>]`
- `fwaste effect status <key>`
- `fwaste receipt export <run> --out <dir>` (IW-10): the bundle `fwaste-verify bundle <dir>` checks offline
- `fwaste-verify bundle <path>`

### 13.5 Gates and what it does not claim

- **GATE-LEDGER-01 (M0; amended after review A09/A10/A13).**
  - A 10⁶-entry seeded Analog journal replays bitwise. A fault-injected lost ACK after commit produces exactly
    one effect.
  - Identity cases: retry after lost ACK; retry after an unrelated state change; two distinct lifts with
    identical payloads; a reused id with a changed payload; concurrent duplicate submissions; a status lookup
    after mandate expiry. Each has one expected result.
  - Crash at every persistence boundary of ADR-LEDGER-06, full disk, torn tail, truncated CAS payload, duplicate
    writers, stale lease, rename and fsync failure, worker commit followed by parent crash, and a status query
    during recovery: no acknowledged effect is lost and none is applied twice.
  - Completeness: omitting a ticket, aliasing a duplicate, moving one across a month boundary or dropping a
    reversal still passes inclusion proofs and fails the census check.
  - Wire: 2^53 − 1, 2^53, 2^53 + 1 and i128 extrema round-trip exactly through Rust, an ordinary JavaScript JSON
    consumer, the MCP projection and the offline verifier (ADR-CORE-11).
  - Command: `cargo test -p fwaste-ledger --features lab`.
- **GATE-VERIFY-01 (M0; amended after review A14).** Two tools with different trust surfaces:
  - `fwaste-verify`, a small std-only offline checker, validates receipts, proofs and runner attestations with no
    source checkout, network or subprocess;
  - `fwaste-gaterun`, an independently controlled gate runner, builds clean checkouts and runs registered gate
    commands only (an imported bundle never supplies a command). It emits authenticated `GateRecord`s bound to
    checkout, toolchain, dependency closure, input manifests, command id, exit status and full logs.
  - Fabricated PASS records, altered logs, a different checkout, hostile command strings in an imported bundle,
    stale runner authorization and self-signed author evidence all fail. Jobs are registered in dsr; GitHub
    Actions is not used (review A23).
- **Does not claim.** That replay proves correctness. It proves only that the same inputs give the same outputs.

# Part III — The waste enterprise end to end

Part III walks the chain in the order material moves. Each section follows spine S6: owns → verdicts → decisions →
types → invariants → refusals → verbs → gates/kills → OPEN → no-claims. Code lives in:
- `fwaste-stream` (§14);
- `fwaste-collect` (§15–§19);
- `fwaste-disposal` (§20–§29).
Modules extract into crates only when a boundary is earned (§46).

## 14. Waste streams, parcels and custody

### 14.1 What it owns and decisions served

This section owns:
- the custody of every ton from cart to cell, transfer trailer, bale, scrap lot or compost windrow;
- the scale house and its tickets;
- the mass balance;
- placement cohorts;
- special-waste profiles.

**Decisions served:**
- accept or refuse a load or profile;
- bill by weight or volume;
- reconcile a facility;
- detect leakage and diversion;
- give gas, settlement and closure models their cohorts;
- prove to an auditor that a number came from tickets (IW-10).

**Base rates (FACT-V).**
- 897 of 1,125 GHGRP HH landfills report scales (E201). 228 report no scales (P02).
- Scale tickets are the only per-load, trade-legal measurement, and they are what is billed (E108).
- Daily cover is required at six inches of earthen material, with alternatives needing State approval
  (40 CFR 258.21, E610). Cover is usually *unscaled*.

### 14.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| Exact as-received custody mass + method-bound claims (H-B1-1A) | SUPPORTED, amended (ADJ-01; X1-02) | Exact arithmetic; conservation only across scaled edges |
| Volume-first custody (H-B1-1B) | KILLED as custody; resurrected narrowly as **service measures** (X1-04) | Billed loose cy, lifts, pulls on accounts |
| Conserved composition vectors (H-B1-1C) | KILLED agent-side; SUPPORTED as sealed truth | `TruthParcel` in `fwaste-sealer` |
| Ticket stream only, state derived (H-B1-1D) | WEAKENED → storage law | Event sourcing in `fwaste-ledger`; parcels materialize at declared supports |
| Carbon as conserved currency (H-B1-1E) | KILLED as custody; SUPPORTED as a check | Carbon-closure ledger (KA-WST-10) |

### 14.3 Decisions

- **ADR-STREAM-01 (amended by ADJ-01). The conservation boundary.**
  - `CustodyMass` (i128 µg) is exact arithmetic.
  - Conservation is asserted only across edges where both sides are scaled (`CertifiedStatic` or `InMotion`).
  - Borrow soil, ADC from stockpile, recirculated leachate and rehandle are `EstimatedMovement` claims with
    intervals.
  - Inside a declared **control volume** (a cell, a site, a process node) over a declared interval, a
    `TransformationAccount` carries an **open-system wet-mass balance** and a separate **elemental carbon
    balance** (amended after review P02/P03):
    - mass: stock_end − stock_start = Σ external inflows − Σ external outflows + measurement residual. Inflows
      include waste, cover, precipitation and infiltration, imported liquids, recirculated leachate at a cell
      boundary, and oxygen or air; outflows include leachate with dissolved and suspended solids, gas species,
      evaporation, excavated or rehandled material. Each flow has material identity, phase, basis, boundary,
      time support and evidence. Recirculation between cells is a transfer at the cell boundary and cancels at
      the site boundary.
    - carbon: total elemental carbon closes with **equality**: C_end − C_start = C_in − C_out + residual. The
      degradable pool (DOC) is a declared subset whose carbon moves into CH4, CO2, dissolved carbon, biomass
      or stabilized carbon, and remaining substrate through a declared transformation model. Biogenic, fossil,
      inorganic and unknown carbon are tracked where a decision needs them. Oxidizing methane moves its carbon
      to CO2 and consumes oxygen; it destroys no carbon. A reporting convention changes the report, not the
      physical ledger.
    - The residual is diagnosed separately and never absorbs an omitted flow.
  - *Why:* X1-02 showed B1's `placed = remaining + gas C + leachate + residual` mixes total wet mass with gas carbon.
    KA-WST-80: 100 st in, 10 st water out and 5 st gas out leaves 85 st. Removing only the gas *carbon* does not
    balance mass.
- **ADR-STREAM-07 (new; review P01). Custody exists before measurement.**
  - A public parcel carries a `ParcelMeasurement`: `Recorded { amount, observation }`, `Estimated { claim }` or
    `Unmeasured`. Exact extensive mass lives only in the sealed truth layer and in actual observations.
  - An unweighed customer container is a parcel with custody and no mass. Custody events link it to a later
    trailer or ticket weight, and that observation becomes known at its own transaction time, never at the
    original collection event. Source-parcel allocations of a later weight stay claims unless separately
    measured. Billing by contract lift works without a mass.
- **ADR-STREAM-02. Two-layer state.**
  - The sealer's `TruthParcel` conserves dry-by-component, water and remaining degradable carbon exactly.
  - Agents see `CustodyParcel` plus claims, through observation operators only.
  - *Why:* without conserved truth, MRF-diverted paper keeps its DOC in landfill gas (PX-WST-05).
- **ADR-STREAM-03. Multi-support parcels.**
  - Supports: Load, Container, Bale, Trailer, LiftDay, CellLift, CohortYear.
  - Custody sums are exact across supports. Composition claims are mass-weighted with covariance.
  - *Why:* 1,500 loads/day × 312 days × 40 yr × 4,096 worlds ≈ 7.67 × 10¹⁰ events. The gym runs at LiftDay or
    CohortYear. Ticket grain exists in Event, Day, Shadow and Replay.
- **ADR-STREAM-04. The placement cohort is mandatory.** Every cell entry carries (cell, zone, lift, time, role).
  Roles are Waste | Adc | DailyCover. *Why:* FOD gas and settlement are cohort laws.
  - **Four separate axes (review P10).** Material identity, source classification, commercial treatment (the
    gate charge) and placement role are independent. A role change (Waste → approved ADC) is an event, not a
    delete-and-recreate. Each KPI, for example the waste-only AUF numerator, is an explicit filter over those
    axes, so relabelling a biodegradable load as ADC changes the AUF numerator while its mass, paid revenue,
    retained carbon and downstream gas and heat stay accounted for.
- **ADR-STREAM-05 (new, ADJ-01c). Service measures are contract quantities on an account.**
  - Measures: lifts, pulls, billed loose cy, container-days.
  - They are never conserved and never converted to mass without a weighed disposition.
  - *Why:* volume-rated, unscaled service exists, for example BIC caps at $26.87/cy loose (E142). It must bill
    correctly without pretending loose cy is conserved. KA-WST-81.
- **ADR-STREAM-06. Special-waste profiles are evidence, not determinations.**
  - A profile (generator, process, analyticals, physical state, declared density state, moisture basis) is a set of
    claims.
  - Acceptance screens compute marginal $/cy and λ diagnostics.
  - `waste_acceptance_determination` is always false.
  - Unprofiled special waste is refused (FWASTE-REF-808).

### 14.4 Types and interfaces (DESIGN)

```rust
// fwaste-stream::parcel / ::ticket / ::custody / ::balance / ::profile
pub enum MovementBasis { Scaled { ticket: ScaleTicketId, class: ScaleClass },
                         Estimated { method: MethodId, claim: ClaimId } }
pub struct CustodyMovement { pub from: NodeRef, pub to: NodeRef, pub parcel: ParcelId,
    pub basis: MovementBasis, pub exact: Option<CustodyMass>, pub at: WasteTime } // exact Some iff Scaled
pub enum ParcelSupport { Load, Container, Bale, Trailer, LiftDay, CellLift, CohortYear }
pub struct CustodyParcel { pub id: ParcelId, pub support: ParcelSupport, pub stream: StreamClassId,
    pub measurement: ParcelMeasurement, pub claims: Vec<ClaimId>, pub cohort: Option<Placement> }
pub enum ParcelMeasurement { Recorded { amount: CustodyMass, observation: ScaleTicketId },
    Estimated { claim: ClaimId }, Unmeasured }                          // ADR-STREAM-07 (review P01)
pub struct ScaleTicket { pub id: ScaleTicketId, pub site: SiteId, pub lane: ScaleLaneId,
    pub gross: MassMeasurement, pub tare: MassMeasurement, pub net: CustodyMass,
    pub account: AccountToken, pub vehicle: VehicleRevId, pub stream: StreamClassId,
    pub origin: Option<OriginCell>, pub profile: Option<ProfileId>, pub price_lines: Vec<InvoiceLineRef>,
    pub at: WasteTime }
pub struct Placement { pub cell: CellId, pub zone: ZoneId, pub lift: LiftId, pub at: WasteTime,
    pub role: PlacementRole }                                    // Waste | Adc | DailyCover
pub struct TransformationAccount {                  // ADJ-01 + review P02/P03: open system, elemental carbon
    pub boundary: ControlVolumeRef, pub window: TimeWindow,
    pub mass: OpenBalance, pub carbon: ElementBalance,
}
pub struct OpenBalance { pub stock_start: ClaimId, pub stock_end: ClaimId, pub inflows: Vec<BoundaryFlow>,
    pub outflows: Vec<BoundaryFlow>, pub residual: SignedMassClaim }   // end − start = in − out + residual
pub struct BoundaryFlow { pub material: MaterialId, pub phase: Phase, pub qty: ClaimId, pub basis: MassBasis,
    pub boundary: BoundaryRef, pub support: TimeWindow }
pub struct ElementBalance { pub element: Element, pub stock_start: ClaimId, pub stock_end: ClaimId,
    pub inflows: Vec<BoundaryFlow>, pub outflows: Vec<BoundaryFlow>, pub pools: Vec<CarbonPool>,
    pub residual: SignedMassClaim }      // equality; DOC is a pool, not the total
pub enum CarbonPool { Degradable, Biogenic, Fossil, Inorganic, Unknown }
pub struct ServiceMeasure { pub account: AccountToken, pub kind: ServiceMeasureKind, pub qty: i64,
    pub basis: VolumeState, pub evidence: Vec<ServiceEvidenceRef> } // Lift | Pull | LooseCy | ContainerDay
pub struct SpecialWasteProfile { pub id: ProfileId, pub generator: GeneratorToken, pub process: ClaimId,
    pub analyticals: Vec<ClaimId>, pub density: Option<DensityClaim>, pub moisture_basis: MassBasis,
    pub approval: ProfileApprovalState }               // OnFile | Expired | Missing (never Determined)
// fwaste-sealer::truth (never readable by the agent account)
pub struct TruthParcel { pub id: ParcelId, pub dry_by_component: Vec<(ComponentId, i128)>,
    pub water: i128, pub degradable_c_remaining: Vec<(ComponentId, i128)> }
```

### 14.5 Invariants and guards

- **INV-STREAM-1.** `exact` is `Some` iff the movement is `Scaled`. Estimated moves never sum into `CustodyMass`
  (FWASTE-REF-109).
- **INV-STREAM-2.** Truth component sums equal truth mass at every event. Truth reaches agents only through
  observation operators (FWASTE-REF-119 on breach, exit 8).
- **INV-STREAM-3.** No residual is a plug (FWASTE-REF-108, -146). Same-sign residuals across ≥ 3 consecutive
  windows open a monitor.
- **INV-STREAM-4.** Wet-mass and carbon budgets are never cross-balanced.
- **INV-STREAM-6 (review P01).** A later observation is never known at an earlier event; a parcel's custody
  does not depend on having a weight.
- **INV-STREAM-7 (review P02).** Reclassifying an internal transfer leaves the whole-system balance unchanged.
- **INV-STREAM-5.** A service measure is never added to custody mass.
- **G-TICKET-1.** A ticket without its scale class, tare source and lane is quarantined in Replay/Shadow
  (FWASTE-REF-254).

### 14.6 Refusals

| Code | Exit | Refusal → next action |
|---|---|---|
| 105 | 3 | Composition not closed on one basis → `fwaste wastedb query --closure` |
| 108 | 3 | Residual written as a plug, including an MRF residual booked as moisture loss (PX-WST-08) → `fwaste parcel balance --residuals`; a moisture loss needs a moisture claim |
| 109 | 3 | Estimated move as `CustodyMass`, or agent-side conserved composition → claim |
| 118 | 3 | Cell entry without placement cohort → supply a `Placement` |
| 119 | 8 | Sim truth component breach → kernel bug; quarantine the run |
| 146 | 8 | Mass balance not exact, or plugged → post the signed residual account |
| 157 | 3 | Service measure converted to mass without a weighed disposition → weigh, or keep as contract quantity |
| 158 | 3 | Wet-mass and carbon budgets cross-balanced → separate the budgets (ADJ-01) |
| 127 | 3 | Mass asserted for an `Unmeasured` parcel, or a later weight back-dated to the collection event (review P01) → link the later observation at its own transaction time |
| 131 | 8 | Open-system balance with an omitted boundary flow absorbed into the residual, or carbon closed as an inequality (review P02/P03) → declare the flow; close carbon with equality |
| 808 | 3 | Unprofiled special waste → `fwaste accept screen --profile` |

### 14.7 Verbs

- `fwaste parcel show|trace|balance [--support <s>] [--residuals]`
- `fwaste ticket audit --site <id> --window <w>`: gaps, duplicates, tare anomalies, scale-class mix.
- `fwaste accept screen --profile <id> --site <id>`: marginal $/cy interval and λ diagnostic by regime.
- `fwaste shadow ticket-month --tickets <csv> --map <toml>` (IW-04): mass balance, airspace burn and contrast-only
  leakage screen.

### 14.8 Gates and kills

- **GATE-STREAM-01 (M1; moved from M0 after review).** 10⁶ seeded lb and kg tickets go through Load → LiftDay →
  CohortYear. Pass: residual 0 µg.
- **GATE-STREAM-02 (M1).** Divert 10,000 t of paper. Pass:
  - truth cohort DOC drops by exactly the diverted DOC;
  - Σ components + water = truth mass at every event.
- **GATE-STREAM-03 (M1; KA-WST-80/81).** Pass: wet and carbon budgets close independently against two oracles, and
  the volume-contract fixture bills $200 vs $240.
- **GATE-STREAM-04 (M1; IW-04, KA-WST-91).** A 200-ticket fixture recovers 3 planted leakages and reports one
  negative-residual day as a monitor event.
- **KILL-STREAM-TRUTH.** Trigger: truth vectors cost > 2× gym runtime. Fallback: truth vectors at CohortYear support
  only.

### 14.9 OPEN and what it does not claim

- **OPEN-STREAM-1.** Cover and borrow measurement practice. Owner: STREAM lead. Due: M2. Fail-closed default: wide
  `EstimatedMovement`.
- **OPEN-STREAM-2.** In-motion scale tolerance classes by state weights-and-measures rules. Owner: STREAM lead. Due:
  M1. Fail-closed default: in-motion is not conservation-grade.
- **Does not claim:**
  - that any ticket is accurate; scale certification is a `Reported` claim;
  - acceptance or hazardous determinations;
  - that composition claims describe any individual load.

## 15. Customers, service agreements, billing and revenue assurance

### 15.1 What it owns and decisions served

This section owns:
- accounts;
- service agreements;
- executable contract clauses: rate tables, escalators, surcharges, environmental fees, extension options,
  termination (IW-08);
- invoices and payments;
- the bidirectional revenue-assurance funnel (`assure`, M1);
- customer profitability (cost-to-serve).

**Decisions served:**
- reprice;
- accept or exit a contract;
- bill an extra lift or overweight;
- credit a disputed charge;
- choose which leakage to pursue.

**Base rates.**
- DR1 ranks contract and invoice revenue assurance as AI opportunity #1 (E135).
- The illustration (E137) is a $50M operator at 0.75% valid collectible leakage = $375k/yr, against a $250k pilot
  plus $80k/yr.
- Fee class actions have settled: Waste Industries $4.9M (2017), Advanced Disposal $3M (2019), WCA (2017). Suits
  against Republic are allegations (E615).
- P01 puts L08 in FL-1's top tier (C005).

### 15.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| Three-way match, metric = flags (H-B2-6A) | KILLED as a metric | The join survives |
| Shadow re-rating (expected invoice) (H-B2-6B) | SUPPORTED as a component | Rate and escalator errors; OPEN-CUST-1 |
| Bidirectional funnel + holdout on incremental cash (H-B2-6C) | SUPPORTED as the core | Score = collected − credits/refunds caused − handling − attributable churn |
| Cost-to-serve engine as the core (H-B2-6D) | WEAKENED → second consumer | Needs route-removal witnesses for churn profit (ADJ-05) |
| Synthetic leakage recall as evidence of real recall | DOWNGRADED (X1-B2-3) | Measures injected mutations only |

### 15.3 Decisions

- **ADR-CUST-01 (amended by ADJ-10). Revenue assurance is a bidirectional match plus a recovery funnel.**
  - It is scored on incremental collected cash, net of the credits and refunds it causes, against an
    operator-authorized holdout.
  - `OperatorOwes` findings are first-class and mandatory (FWASTE-REF-155).
  - *Why:* in KA-35, survival from flag to cash flips year one from +$45k to −$130k. A one-sided under-billing
    hunter adds legal exposure (E615).
- **ADR-CUST-02 (amended after review P16). Evidence requirements follow the clause kind** (FWASTE-REF-144).
  - A fixed charge needs rate, basis, effective dates and the service evidence. A $20 pull fee evaluates with no
    index.
  - An indexed charge also needs the index edition, lag, base and formula; it refuses without them.
  - An own-cost recovery charge needs its documented cost map.
  - Three outputs stay distinct: the calculable contractual amount, a disputed entitlement, and an economic
    recommendation. `billing_entitlement_determination` stays false.
  - *Why:* fee litigation (E615); INV-P6. Rev 1 required clause + index + formula for every fee, which blocked
    legitimate fixed charges.
- **ADR-CUST-03 (new, ADJ-18). Contracts are continuation states.**
  - Noncancellable contracts, termination obligations and public-service duties carry their own cash schedules into
    the stock continuation (§42.7).
  - The customer-book mark covers only cancellable, price-revisable service.
  - KA-WST-88: a loss-making noncancellable contract whose exact continuation differs from the book mark.
- **ADR-CUST-04 (new, IW-08). Clauses are executable objects.**
  - Escalator kinds: CPI, WCI, a fixed percentage, or a cost basket like NYC CWZ weights (34% labour, 4% fuel,
    9% maintenance, 53% other, E114).
  - Other clauses: fuel surcharge with base and step table; environmental and regulatory recovery fees with
    cost-relation evidence; extension options (buyer-held options valued as options, FWASTE-REF-178); commodity
    share; termination.
  - Each clause has a `RuleEditionId` and a test fixture.
- **ADR-CUST-05. Price lines are decomposed.** The lines are base, surcharge, service, volume and mix (E115:
  surcharges fall with fuel). Merging them is refused (FWASTE-REF-176). Churn is keyed to the total invoice
  (FWASTE-REF-177).

### 15.4 Types and interfaces (DESIGN)

The B2 types are adopted:
- `Direction`, `LeakageKind` (11 kinds), `FunnelState`, `MatchRow` and `LeakageClaim`;
- `HoldoutArm`, with `arm: HoldoutArm` on every claim.

Additions:

```rust
// fwaste-collect::account / ::contract / ::assure
pub struct Account { pub token: AccountToken, pub class: CustomerClass, pub territory: TerritoryId,
    pub agreements: Vec<AgreementId>, pub credit: CreditStateRef,
    pub receivables: AgingBucketsRef }   // no names; tokens only (ADJ-08 analogue). Review: DSO, bad debt and
                                         // suspension are states.
pub enum CustomerClass { Residential, Commercial, Industrial, RollOff, Municipal, Broker }
pub struct ServiceAgreement { pub id: AgreementId, pub account: AccountToken, pub lines: Vec<ServiceLineSpec>,
    pub clauses: Vec<ClauseRef>, pub term: TermSpec, pub cancellability: Cancellability,
    pub price_basis: PriceBasis }
pub enum Cancellability { AtWill { notice_days: u16 }, FixedTerm { end: Date, early_term: Option<ClauseRef> },
    Noncancellable { obligation: ObligationRef } }
pub enum ClauseKind { RateTable, Escalator(EscalatorSpec), FuelSurcharge(SurchargeSpec),
    EnvRecoveryFee(FeeSpec), ExtensionOption(OptionSpec), CommodityShare(AcrShareClause),
    Termination(TermClause), ContaminationFee(ContaminationClause), Minimum(MinimumSpec) }
pub struct Clause { pub id: ClauseRef, pub kind: ClauseKind, pub edition: RuleEditionId,
    pub index_links: Vec<MarketIndexLink>, pub own_cost_map: Option<OwnCostMapRef> }  // REF-175
pub struct CostToServe { pub account: AccountToken, pub quote: MarginalStopQuote, // §17
    pub disposal: Claim<MoneyRange>, pub scarcity_margin: Claim<MoneyRange>,       // λ diagnostic (§25)
    pub removal_witness: Option<ScheduleWitnessRef> }                             // ADJ-05
```

### 15.5 Invariants and guards

- **INV-CUST-1.** Matching reports both directions.
- **INV-CUST-2.** Money counts only once `Collected`, net of the credits and refunds it caused (FWASTE-REF-148).
- **INV-CUST-3.** No fee without clause, index and formula (G-FEE-1).
- **INV-CUST-4.** Customer identifiers never leave the tenant. Shared outputs use opaque ids (FWASTE-REF-708).
- **INV-CUST-5.** No output asserts what a customer owes (`billing_entitlement_determination = false`; wording guard
  496).

### 15.6 Refusals

| Code | Exit | Refusal → next action |
|---|---|---|
| 144 | 3 | Fee without clause, index or formula → attach a `ClauseRef` or drop the fee |
| 148 | 3 | Leakage counted before `Collected` → report as `Unrealized` |
| 150 | 7 | Personal identifier in labour or customer data → tokenize; suppress cells < 5 |
| 155 | 8 | Assurance score omits `OperatorOwes` → score both directions |
| 175 | 3 | Escalator without an own-cost map → attach `OwnCostMap` |
| 176 | 3 | Surcharges merged into base price → split the lines (E115) |
| 177 | 3 | Churn keyed to base rate only → key on total invoice |
| 178 | 3 | Buyer-held extension valued as revenue → value it as an option |
| 708 | 7 | Customer identifiers in shared output → use opaque ids |

### 15.7 Verbs

- `fwaste assure match|scan|funnel|holdout`
- `fwaste cust profit --account <tok>`: cost-to-serve with regime and removal witness.
- `fwaste contract show|simulate --agreement <id> --years <n>`: clause cash paths.
- `fwaste lift ledger --company <id>` (IW-01).

### 15.8 Gates and kills

- **GATE-CUST-01 (M1).**
  - KA-35 is exact.
  - Replay synthetic-leakage recall ≥ 0.90 at precision ≥ 0.80 in **both** directions.
  - *Labelled `InjectedRecall`, never real recall (X1).*
- **GATE-CUST-02 (M1; KA-WST-85).** Paired accounts with over-billing, under-billing and a disputed clause. The
  funnel must:
  - net credits and refunds;
  - refuse to count disputed amounts before resolution.
- **GATE-CUST-03 (M1; IW-01, KA-WST-90).** A pricing-churn route removal also claimed by routing is counted once in
  the lift ledger. A second claimant gets FWASTE-REF-446.
- **KILL-CUST-HOLDOUT.** Trigger: no operator holdout by M3. Fallback: matched pre/post tagged `contrast-only`;
  uncollected amounts stay `Unrealized`.

### 15.9 OPEN and what it does not claim

- **OPEN-CUST-1.** Clause-extraction precision from contract PDFs. Owner: lead. Due: M2. Fail-closed default:
  structured fields only.
- **OPEN-CUST-2.** Fee-litigation accrual, with ACCT. Owner: B3/ACCT. Due: M3. Fail-closed default: a disclosed
  contingent claim with no number.
- **Does not claim:**
  - that a leakage claim is a legal entitlement;
  - that a fee is lawful;
  - that recall on injected mutations equals recall on natural leakage.

## 16. Containers and service design

### 16.1 What it owns and decisions served

This section owns:
- the container fleet: carts (32–96 gal), front-load containers (2–8 cy), compactors, roll-off boxes (10–40 cy);
- container placement;
- service frequency and fill;
- service-design rules: cart size, frequency, automation.

**Decisions served:**
- right-size a cart or container (tied to rate design, e.g. Phoenix's $5/mo discount for 60 vs 90 gal, E144);
- set pickup frequency;
- convert rear-load to automated side-load (P01 L06c);
- deploy compactors;
- manage box inventory and turns.

### 16.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| Fill-level sensors as the core | DEFER (M3+; IW #18) | Shadow lever once an operator data path exists (X-H10) |
| Rule-based right-sizing with a churn guard | ADOPT (T0) | Cart/container size × frequency × rate |
| Container fill as a learned distribution per account class | ADOPT (T1) | Feeds `BoundaryVector.daily_sd` (§17) and overflow fees (§15) |

### 16.3 Decisions

- **ADR-CONT-01. A container is an asset with a state.** State covers location, size, condition, ownership
  (operator vs customer), last service and fill distribution. Container-days are service measures (ADR-STREAM-05).
- **ADR-CONT-02. Right-sizing is a joint decision across rate, frequency and route.**
  - A smaller cart reduces in-truck volume but not stops.
  - A frequency cut removes lifts only if the route-day boundary moves (KA-WST-24).
  - Proposals carry a churn guard and a schedule witness when they claim route removal.
- **ADR-CONT-03. ASL conversion is a capital decision with a labour rule-pack predicate.**
  - KA-WST-38: payback is 0.75 yr with existing carts, 5.22 yr with 5,000 new carts at $60.
  - A crew-minimum clause overrides both (FWASTE-REF-847).
- **ADR-CONT-04. Roll-off is box-turn cycle packing** (yard → box → disposal → box). Box inventory and turns are
  explicit. There is no VRP (ADR-ROUTE-01).

### 16.4 Types, invariants, refusals and verbs (DESIGN)

```rust
// fwaste-collect::container
pub enum ContainerKind { Cart { gal: u16 }, FrontLoad { cy: u8 }, Compactor { cy: u8, ratio: ClaimId },
                         RollOff { cy: u8 } }
pub struct Container { pub id: ContainerId, pub kind: ContainerKind, pub owner: ContainerOwner,
    pub at: Option<AccountToken>, pub condition: ConditionState, pub fill: Option<ClaimId> }
pub struct ServiceDesign { pub account: AccountToken, pub container: ContainerKind, pub freq_per_week: u8,
    pub rate: ClauseRef, pub churn_guard: ChurnGuardRef }
```

- **INV-CONT-1.** Compactor ratios are claims at a named state. They are never a density conversion.
- **Refusals:** 141 (density without a named state); 847 (crew below agreement minimum).
- **Refusal 159 (new):** right-sizing proposal claims route removal without a schedule witness → `fwaste route
  remove-check`.
- **Verbs:** `fwaste container show|inventory|turns`; `fwaste service redesign --account <tok>`.
- **GATE-CONT-01 (M2).** KA-38 is exact. A right-sizing fixture with no boundary movement reports zero route
  savings.
- **Does not claim:** that fill sensors are accurate; that a service redesign is acceptable to a franchise
  authority.

## 17. Collection routing and the route-day

### 17.1 What it owns and decisions served

This section owns the route-day as an economic object. That covers:
- route-days (residential, commercial, roll-off);
- disposal trips;
- marginal stop quotes;
- route removal and rebalancing;
- payload.

**Decisions served (B2):**
- **D1.** Price a new stop.
- **D2.** Accept or exit a contract.
- **D3.** Rebalance.
- **D4.** Add or remove a truck.

**Base rates.**
- "The key route-economics error is treating average cost as marginal cost" (E109). A same-street 5-min stop is
  worth +$19.83, a 20-min detour −$7.67, and a stop forcing a 45-min dump −$62.67 (KA-WST-22).
- Paid route hours decompose into eight components. The correct before/after measures are route hours, overtime,
  missed services, disposal trips, truck count and complaints, not optimizer score (E110).
- Route software can be NPV-negative in year one unless a truck/driver pair is permanently removed (E138).

### 17.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| Full street VRP for every decision (H-B2-1A) | KILLED as the kernel; **resurrected as the decision-boundary solver and Oracle** (X1-05; ADJ-05) | Route removal, territory re-cuts, contract bids; benchmark |
| Continuous approximation + explicit `ceil` counts (H-B2-1B) | SUPPORTED as T0 | With an adjacency slack *screen* |
| Telematics τ + insertion/removal (H-B2-1C) | SUPPORTED as T1 | With an executable **schedule witness** |
| Kernel typed by service line (H-B2-1D) | SUPPORTED | Arc (residential) / node (commercial) / cycle (roll-off) |
| Adjacency max-flow as a removal certificate | DOWNGRADED to a screen (X1-05) | `SlackFlowWitness` is a relaxation; it never certifies a route |

### 17.3 Decisions

- **ADR-ROUTE-01. A service-line-typed kernel.**
  - The kernel shapes:
    - residential ASL = arc density, where a cart on a serviced street costs only its lift seconds;
    - commercial FEL = node CA plus insertion;
    - roll-off = cycle packing.
  - Tiers: T0 is closed forms with `ceil` counts; T1 is learned τ plus insertion/removal; VRP sits at decision
    boundaries and as the Oracle.
  - *Why:* full VRP fails the compute budget per route-day. Plain CA misprices boundary stops.
- **ADR-ROUTE-02 (amended by ADJ-05). Route, truck or driver removal requires a schedule witness.**
  - The adjacency `SlackFlowWitness` (same-day max-flow net of per-hop overhead) is a **screen**. A screen pass
    yields `ScreenOnly`.
  - A removal is admitted, and a saving scored, only with a `ScheduleWitness`. The witness gives sequence, times,
    capacity and HOS for every affected route, and `fwaste-verify` checks it.
  - *Why:* KA-25 aggregate repacking removes a truck that same-day adjacency forbids. X1 showed that max-flow also
    omits travel, capacity and precedence. KA-WST-83 adds a 40-minute bridge detour: the flow screen passes it and
    the schedule fails it.
- **ADR-ROUTE-03. A marginal quote is a boundary-conditioned expectation.**
  - It contains E[Δdumps], E[ΔOT], P(truck-day), the regime and a `BoundaryVector`.
  - Average cost is shown and never prices (FWASTE-REF-142).
  - *Why:* KA-24. One stop's dump cost is $1.375 amortized, $82.50 at a deterministic boundary, and $6.84 with daily
    σ.
- **ADR-ROUTE-04. Payload = min(legal, body volume × density at a named state).** The binding side is reported.
  "Legal" comes from an `ApplicabilityProof` (§19.3) over gross, single-axle, tandem and bridge-formula limits,
  posted routes and vehicle ratings; 80,000 lb gross alone proves nothing (review P14).
- **ADR-ROUTE-06 (new; review P12). Three kinds of saving, each with its own witness.**
  - `AvoidedCashCost`: fuel, distance-driven maintenance, road charges and genuinely variable paid hours. It needs
    a resource and cost witness from the causal cost function (distance, loads, starts, operating modes), not
    minutes × an average rate.
  - `ReleasedFixedCost`: a removed truck-day, route or driver. It needs the `ScheduleWitness`.
  - `FreedCapacityOption`: capacity freed but not yet redeployed. It is not cash until a supported revenue
    opportunity uses it, and the same capacity is never also counted as a removed truck.
  - A route that keeps its truck but drops 20 miles earns its fuel saving; 30 idle minutes with no variable
    payment or fuel effect earn nothing.
  *Why:* KA-23. At 500 / 800 / 950 lb/yd³ in-truck, payload is 7.0 V / 11.2 V / 12.5 W st. Lightweighting lowers tip
  cost, not dumps.
- **ADR-ROUTE-05 (new, ADJ-05). The compute budget is measured, not assumed.**
  - The 1.05 ms per route-day figure (86,400 core-s ÷ 81.92 M route-days) is an assumed serial-equivalent *budget*.
  - GATE-ROUTE-04 times insertion and full re-optimization on one seeded boundary case.
  - The gym's season sizes follow the measurement.

### 17.4 Types and interfaces (DESIGN)

The B2 types are adopted unchanged:
- `ServiceLine`, `PayloadBinding` and `PayloadLimit`;
- `BoundaryVector`, `MarginalRegime` and `MarginalStopQuote`;
- `SlackFlowWitness`.

Additions:

```rust
// fwaste-collect::route / ::routeday / ::insert
pub struct RouteDay { pub id: RouteDayId, pub route: RouteId, pub line: ServiceLine, pub day: ServiceDay,
    pub truck: VehicleRevId, pub crew: Vec<DriverToken>, pub stops: StopSeqRef, pub dumps: Vec<DisposalTripId>,
    pub hours: ActivityLedger }                                         // review P11
// A time-indexed ledger of disjoint activities (E110's seven activity components). Overtime is a pay status
// that overlaps activities, so it is a projection, never an eighth additive field (review P11).
pub struct ActivityLedger { pub spans: Vec<(TimeInterval, Activity)> }  // spans are disjoint
pub enum Activity { Service, BetweenStops, DisposalTravel, DisposalQueue, Exception, Breakdown, BreakAdmin }
pub struct PayProjection { pub ordinary: Minutes, pub overtime: Minutes, pub driving: Minutes,
    pub duty_window: Minutes, pub unpaid: Minutes, pub rule: PayRuleRef }  // derived from the ledger
pub struct ScheduleWitness {                                // ADJ-05; review P13: replayable, not asserted
    pub removed: RouteId, pub day: ServiceDay, pub schedules: Vec<RouteSchedule>,
    pub reservations: Vec<ResourceReservation>,             // trucks, chargers, dump slots, spares, crews
    pub labor: LaborRulePackRef, pub road: SnapshotId, pub vehicles: Vec<VehicleRevId>,
    pub scenarios: ScenarioFamilyRef,                       // demand, weather, reliability family for removal
    pub checked_by: VerifierReceipt }                       // capacity and HOS are recomputed, never trusted
pub struct RouteSchedule { pub route: RouteId, pub activities: Vec<ScheduledActivity>,
    pub load_states: Vec<LoadState>,                        // mass and volume after each pickup or dump
    pub end: TimeOfDay }
pub enum RemovalStatus { ScreenOnly { flow: SlackFlowWitness }, Witnessed(ScheduleWitness), Infeasible(RefCode) }
```

### 17.5 Invariants and guards

- **INV-ROUTE-1 (amended).** No removal of a route, truck or driver, and no scored saving from one, without a
  `ScheduleWitness` (G-SCHEDULE-1). A `SlackFlowWitness` alone yields `ScreenOnly`.
- **INV-ROUTE-2.** A payload carries both bases and the binding side. A density names its state.
- **INV-ROUTE-3.** A quote carries its regime and `BoundaryVector`. Average cost never prices (G-BOUNDARY-1).
- **INV-ROUTE-4 (amended after review P12).** A saving is cash only with the witness of its kind
  (ADR-ROUTE-06). Minutes × an average $/h is never cash (PX-WST-11).
- **INV-ROUTE-5 (review P11).** Physical time is the activity ledger; pay and HOS outputs are projections of the
  same timeline. Six ordinary hours plus two overtime driving hours is eight hours.
- **INV-ROUTE-6 (review P13).** The verifier recomputes capacity, volume, HOS, axle legality, service direction,
  facility hours and shared-resource reservations from the witness. Two individually feasible schedules that
  reserve the same truck or charger fail together. Long-run asset removal needs feasibility over the declared
  scenario family, not one chosen day.

### 17.6 Refusals

| Code | Exit | Refusal → next action |
|---|---|---|
| 140 | 3 | Payload lacks a weight or volume basis → weight rule + body + density state |
| 142 | 3 | Stop priced from average cost → `fwaste route quote-stop` |
| 151 | 3 | Removal without a schedule witness (amended) → `fwaste route remove-check --witness` |
| 156 | 3 | Saving claimed from the slack-flow screen alone → produce a `ScheduleWitness` |
| 133 | 3 | Saving priced as minutes × an average rate, or freed capacity counted as cash (review P12) → attach the witness of its kind (ADR-ROUTE-06) |
| 134 | 3 | Overtime treated as an additive activity, or an activity ledger with overlapping spans (review P11) → derive pay from the activity ledger |
| 840 | 3 | Route-day over cap, 14-h window or agreement → split, or add a truck-day |
| 841 | 7 | Dispatch above legal payload → trim; add a dump trip |
| 842 | 3 | EV route energy infeasible → another powertrain or a charge plan |

### 17.7 Verbs

- `fwaste route quote-stop --account <tok> --stop <loc>`
- `fwaste route rebalance --territory <id>`
- `fwaste route remove-check --route <id> --day <d> [--witness]`
- `fwaste route remove --candidate <rd> --json`
- `fwaste route payload --vehicle <id> --stream <s>`
- `fwaste route boundary --route-day <id>`: publishes the `BoundaryVector` for the commercial desk (alien-artifact
  AA-1 of B2).

### 17.8 Gates and kills

- **GATE-ROUTE-01 (M1).** KA-21..25 reproduce to ±$0.01 and ±0.001 dumps. KA-WST-83 (bridge detour) must give
  `ScreenOnly` pass, schedule fail. Added after review P11–P14: a shared-vehicle collision, a volume-bound light
  load, a prohibited service direction, a seasonal bridge restriction, a dump-site closing time, charger
  contention and a 78,000-lb trailer with an overloaded axle group all fail; an overtime hour moved between
  service and driving leaves physical time unchanged; a 20-mile cut on a kept truck credits fuel only.
- **GATE-ROUTE-02 (M1).** On ≥ 200 synthetic instances across three service lines, |insertion − Oracle delta| has
  median ≤ 1.0 min/stop and p90 ≤ 3.0 min. Exact small instances (≤ 12 stops) test the *sign* of insertion bias
  (ADJ-05).
- **GATE-ROUTE-03 (M1; amended).** The measured per-route-day cost of the T0/T1 kernel is recorded. The gym's
  season budget is derived from it, not assumed.
- **GATE-ROUTE-04 (M1; new).** Insertion and full re-optimization are timed on one seeded boundary case, with both
  numbers recorded.
- **KILL-ROUTE-INSERT.** Trigger: GATE-ROUTE-02 fails at M1. Fallback: per-territory offline Oracle insertion tables
  by stop class for D1/D2. The gym keeps widened CA bounds and refuses point quotes (exit 4).

### 17.9 OPEN and what it does not claim

- **OPEN-ROUTE-1 (amended after review A17).** Road network: OSM (ODbL; commercial use permitted with attribution
  and share-alike on derived databases, per OPEN-GEO-1) vs TIGER (public domain). Owner: lead + TWIN. Due: M1.
  Degraded behaviour: TIGER road-class speed tables with truck legality `Unknown`; travel times are scenario
  bands, and no truck-legal path claim is made.
- **OPEN-ROUTE-2.** Per-territory k and τ source. Owner: lead. Due: M2. Fail-closed default: a sealed generator; in
  Shadow, `Indeterminate`.
- **Does not claim:** that a schedule witness is dispatchable in the real world (traffic, weather, crews); that a
  route-day saving becomes cash without a removed cost.

## 18. Fleet: trucks, maintenance, energy and spares

### 18.1 What it owns and decisions served

This section owns:
- vehicles: ASL, FEL, rear-load, roll-off, transfer tractors and trailers, landfill equipment;
- preventive and predictive maintenance;
- spares and rentals;
- replacement age;
- powertrain choice: diesel, CNG/RNG, BEV;
- fuel and energy accounting.

**Base rates (FACT-R).**
- 2026 municipal truck bids: Maui ASL ~$457k; Columbus CNG ASL ~$458k; Islip diesel ASL ~$354k (different buyers,
  bodies
  and dates; not a same-spec CNG premium); Merced FEL
  ~$394k; Fresno side-loader ~$537k (E111).
- Required trucks ≈ peak routes ÷ (1 − spare fraction). 50 routes at 8% gives ≥ 55 (E112).
- Diesel mechanics median wage $61,770 (E113).
- CNG was $1.36/DGE below diesel in Jul 2026 and $0.14 below in Jan 2026 (E616, secondary).

### 18.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| Weibull/renewal age replacement per component (H-B2-2A) | WEAKENED | Valid only with linked failures inside the reliability system |
| Condition-based maintenance (H-B2-2B) | OPEN (M3+) | Shadow lever; fail-closed to PM compliance |
| Fleet as a service-reliability system (H-B2-2C) | SUPPORTED, amended with common shocks (ADJ-07) | Sizing, spares, PM and replacement set jointly |

### 18.3 Decisions

- **ADR-FLEET-01 (amended by ADJ-07). Size by service level.**
  - E112 is the lower bound. The spare denominator is explicit (FWASTE-REF-143). Rental is an option.
  - Availability is modelled i.i.d. **and** under a common-shock family: shared outage, repair-queue saturation and
    seasonal demand.
  - *Why:* KA-21's 55/57/58 hold only under independence (X1-B2-2).
- **ADR-FLEET-02. Failure consequence depends on fleet state.**
  - PM interval, spares and replacement age are set jointly. Weibull is used only with linked failures.
  - *Why:* KA-30: T* is 4,015 h with a spare and 2,300 h without one. Mis-setting costs +17.2%.
- **ADR-FLEET-03. Powertrain.**
  - The fuel spread is a sealed stochastic path.
  - Attributes are counted **once**: in the gas project, unless a counterfactual shows the fleet enables them
    (FWASTE-REF-153).
  - For EV, the per-route energy predicate comes first, and depot energy is a shared resource (review P18):
    charging and fueling calendars, charger and compressor capacity, transformer and interconnection lead time,
    demand charges, battery degradation and usable-energy state. Routes that each fit their battery can still
    be jointly infeasible when the depot cannot recharge them before the next shift. Range depends on duty
    cycle, auxiliary load, temperature, grade and battery state. The reduced model reuses the reliability and
    queue machinery; detailed electrochemistry is not required.
  - *Why:* KA-32 (rev 1 uses the cross-city $104k gap; rev 2 at M1 uses a same-spec premium interval plus
    station cost per DGE). CNG needs a spread ≥ $1.742/DGE. NPV is −$22.8k at $1.36 and +$43.3k with attributes. The
    sign
    rides on attribution.
- **ADR-FLEET-04 (amended after review P23/E06). Fleet condition is part of the terminal state** (INV-FLEET-2).
  Deferred PM and component condition are valued through their sealed future loss, repair and replacement
  economics, not an automatic full replacement charge. Deferral that destroys value loses (PX-WST-12); a
  justified one-day delay is not penalized like irreversible damage.

### 18.4 Types and interfaces (DESIGN)

The B2 types `SpareDenominator` and `FleetSizing` are adopted. Additions:

```rust
// fwaste-collect::fleet
pub struct Vehicle { pub id: VehicleId, pub rev: VehicleRevId, pub class: VehicleClass, pub powertrain: Powertrain,
    pub tare: MassMeasurement, pub body: Volume, pub in_service: Date, pub condition: ComponentConditionVec,
    pub pm: PmStateRef, pub holds: Vec<HoldRef> }
pub enum Powertrain { Diesel, Cng { rng_contract: Option<ContractId> }, Bev { kwh: u32 }, Hybrid }
pub struct DepotEnergy { pub depot: NodeId, pub chargers: Vec<ChargerSpec>, pub compressors: Vec<CompressorSpec>,
    pub calendar: ReservationCalendarRef, pub demand_tariff: TariffRef, pub interconnect_lead: Claim<Days> } // P18
pub struct ReliabilityModel { pub availability: Claim<f64>, pub shocks: Vec<CommonShockSpec>,
    pub repair_queue: RepairQueueSpec, pub rental: Option<RentalOptionRef> }
pub struct ReplacementEac { pub vehicle: VehicleRevId, pub years: u8, pub eac: Claim<Money>,
    pub downtime_term: Claim<MoneyPerYear> }
```

### 18.5 Invariants, refusals, verbs

**Invariants.**
- **INV-FLEET-1.** A spare fraction names its denominator.
- **INV-FLEET-2.** Deferred PM and component condition enter the terminal mark at sealed replacement cost.
- **INV-FLEET-3.** Attribute value is attributed once across fleet and gas.

**Refusals.**

| Code | Exit | Refusal → next action |
|---|---|---|
| 143 | 2 | Spare fraction denominator ambiguous → `OfTotalFleet` or `OfActiveRoutes` |
| 153 | 3 | Attribute counted in two decisions → assign one owner decision |
| 848 | 4 | Spare pool below service-level guard → rent, add a spare, or accept stated risk |
| 849 | 7 | Vehicle past an inspection or PM hold → out of service until released |

**Verbs.** `fwaste fleet size|pm-plan|replace|tco|condition`.

### 18.6 Gates, kills, OPEN and what it does not claim

- **GATE-FLEET-01 (M1).** KA-20, 21, 30, 31 and 32 are exact.
- **GATE-FLEET-02 (M1; ADJ-07).** A common-shock scenario (one repair bay down for 5 days) must change the required
  spare count relative to i.i.d. sizing.
- **OPEN-FLEET-1.** Attribute attribution rule, with LFG and MKT. Owner: lead. Due: M1. Fail-closed default: the gas
  project only.
- **OPEN-FLEET-2.** ASL/FEL rental availability and price. Owner: owner. Due: M2. Fail-closed default: no rental
  option.
- **Does not claim:** vehicle safety or roadworthiness; EV range on any real route.

## 19. Labour and safety

### 19.1 What it owns and decisions served

This section owns:
- crew and driver scheduling state, held as opaque tokens;
- labour rule packs: HOS, overtime, crew minimums, route bidding;
- the exposure ledger;
- contingent labour claims such as multiemployer withdrawal liability.

**Decisions served:**
- staffing;
- ASL conversion;
- shift design;
- overtime policy;
- district exit.

**Base rates.**
- Refuse and recyclable material collectors' fatal injury rate was 37.4/100k FTE in 2024 (36 deaths, rank 5),
  41.4 in 2023 and 22.6 in 2022 (E611, secondary). KA-37 gives the 2024 Poisson 95% CI as [26.2, 51.8], so rank
  moves are noise.
- OEWS 53-7081 median is $49,690/yr, with 147,240 employed (E113).
- Short-haul exception: 150 air-mile radius, release within 14 h, ≥ 10 h off (E612).

### 19.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| Labour as a soft $/h cost (H-B2-3A) | KILLED | Hard rules flip decisions |
| Individual driver scorecards from cameras (H-B2-3B) | KILLED (no surveillance) | — |
| Cohort-only grain (B2 3C as written) | **KILLED for admission** (X1-B2-3; ADJ-08) | Cohorts remain the planning unit |
| Opaque per-person qualification tokens + cohorts + rule packs + exposure budget | ADOPT (ADJ-08) | Admission at token grain; planning at cohort grain |

### 19.3 Decisions

- **ADR-LABOR-01 (amended by ADJ-08). Hard rule packs; tokens for admission, cohorts for planning.**
  - A `DriverToken` carries qualifications (CDL class and endorsements, equipment certifications), rest state and
    assignment history.
  - It carries no name, licence number, address, contact, health data, camera score or free-text field.
  - Cohort cells (district × role × tenure) suppress counts < 5.
  - *Why:* scheduling one qualified and one unqualified driver needs person-grain qualification state. Opaque tokens
    deliver it without surveillance. KA-WST-84 refuses a cohort-only schedule.
- **ADR-LABOR-02. Exposure is a budget, not a price.**
  - Exposure (manual lifts, riding steps, backing, dark hours) is a hard budget plus a reported rate.
  - Workers' compensation premiums are cash. Risk never offsets cash (FWASTE-REF-149).
  - Multiemployer withdrawal liability is a contingent contract claim.
- **ADR-LABOR-03 (amended after review P14). Rule packs are jurisdiction-tagged editions, applied through an
  `ApplicabilityProof`.**
  - The short-haul exception is one pack: 150 air miles, a 14-h duty window *and* return to the normal work
    reporting location. The 60/70-h limits, intrastate variants and government exemptions are others. Driving
    hours, duty window and record-keeping are different predicates.
  - An `ApplicabilityProof` names jurisdiction, vehicle and use class, dates, source edition, covered scope and
    exceptions. All known applicable constraints are intersected. Rules are not totally ordered by strictness,
    so "apply the strictest loaded pack" cannot show that an unloaded applicable rule is met: missing
    applicability is `Unknown`, and the result is a labelled scenario analysis, not a legal-feasibility claim.
  - A synthetic world may define a conservative fictional pack; it is never described as a real jurisdiction's
    result.

### 19.4 Types and interfaces (DESIGN)

The B2 types `LaborRulePack`, `CohortCell` and `ExposureRow` are adopted. Additions:

```rust
// fwaste-collect::labor
pub struct DriverToken(pub [u8; 16]);                    // opaque; no reversible mapping inside FrankenWaste
pub struct QualificationState { pub token: DriverToken, pub quals: Vec<QualificationId>,
    pub rest: RestState, pub hos_window: HosWindowState, pub ramp: Option<RampMultiplier> } // new-driver τ multiplier
pub struct CrewAssignment { pub route_day: RouteDayId, pub tokens: Vec<DriverToken>, pub rule_pack: LaborRulePackRef,
    pub admitted: AdmissionReceiptRef }
```

### 19.5 Invariants, refusals, verbs

**Invariants.**
- **INV-LABOR-1.** No name, licence, address or free-text personnel field. Tokens are opaque, and cohort cells < 5
  are suppressed (G-COHORT-1).
- **INV-LABOR-2.** Exposure is a constraint plus a reported rate, never dollars in an objective.
- **INV-LABOR-3.** Every crew assignment passes the rule pack at token grain.

**Refusals.**

| Code | Exit | Refusal → next action |
|---|---|---|
| 149 | 7 | Injury exposure priced against cash → restate as a hard budget |
| 150 | 7 | Personal identifier in labour or customer data → tokenize; suppress cells < 5 |
| 840 | 3 | Route-day over cap, 14-h window or agreement → split, or add a truck-day |
| 847 | 7 | Crew below agreement minimum → staff to the clause |
| 160 | 3 | Cohort-only schedule where a qualification is required (new) → assign tokens with the qualification |
| 128 | 4 | Legal feasibility asserted without an `ApplicabilityProof`, or "strictest loaded pack" used as proof (review P14) → run as a labelled scenario |

**Verbs.** `fwaste labor check|exposure|tokens|rules`.

### 19.6 Gates, OPEN and what it does not claim

- **GATE-LABOR-01 (M1; moved from M0 after review).** Zero personal fields in any store (schema scan). Every cohort
  cell ≥ 5.
- **GATE-LABOR-02 (M1; KA-WST-84).** Two tokens and two qualification requirements. The cohort-only schedule is
  refused; the token schedule is admitted.
- **OPEN-LABOR-1.** HOS scope (60/70 h, intrastate, government). Owner: lead. Due: M1. Degraded behaviour: the
  applicable pack is `Unknown`, so schedules run as labelled scenarios and no legal-feasibility claim is made
  (review P14, R09).
- **OPEN-LABOR-2.** Turnover cost and productivity ramp. Owner: operator. Due: M3. Fail-closed default: sealed in
  Sim; none in Shadow.
- **OPEN-LABOR-3.** Multiemployer data (Form 5500 [U]). Owner: CAP. Due: M3. Fail-closed default: a contingent claim,
  size unknown.
- **OPEN-LABOR-4.** Safety/claims/insurance cost share of revenue (C012). Source: 10-K self-insurance lines and FMCSA
  crash records. Owner: lead. Due: before M1. Fail-closed default: in Sim, safety is a
  sealed claims process (frequency and severity driven by fleet condition, overtime and fatigue) whose cash runs
  through the fold; no safety claims in Shadow.
- **Does not claim:** that a schedule is safe or lawful in a real jurisdiction; any individual's performance.

## 20. Transfer, long haul, rail and barge

### 20.1 What it owns and decisions served

This section owns:
- transfer stations: scale house, tipping floor, loaders, trailers;
- long haul;
- rail and barge contracts;
- flow control.

**Decisions served:**
- direct haul vs transfer;
- dump-trip scheduling and staggering;
- trailer payload;
- rail vs truck;
- station sizing;
- flow-controlled destinations.

**Base rates.**
- The E118 break-even formula gives ≈ 36 min direct round trip (KA-26: direct $68.4167/st vs transfer $61.9167/st).
- Seattle rails waste to Columbia Ridge, OR (E117, E127).
- Transfer is a separate WM line: $1.50B net revenue (E102).

### 20.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| Static E118 break-even (H-B2-4A) | WEAKENED → screen | A 15-min queue moves break-even 36.1 → 51.1 min (KA-27) |
| DES by default (H-B2-4B) | KILLED as default (B2); **T0 status pending GATE-XFER-02** (X1-06) | T2 for station design; comparator in the gate |
| Hour-of-day fluid queue + trip counts + payload distribution (H-B2-4C) | SUPPORTED, *conditional* (ADJ-06) | T0 after GATE-XFER-02 |
| Rail, long haul and flow control as contract and legal nodes (H-B2-4D) | SUPPORTED | Take-or-pay, slots, containers, destination predicates |

### 20.3 Decisions

- **ADR-XFER-01. Transfer = E118 + queue + payload distribution + route-day truck effects.** *Why:* KA-26/27. A
  20-t (not 24-t) trailer flips the 45-min case from +$1.71 to −$0.71.
- **ADR-XFER-02 (amended by ADJ-06). The queue ladder.**
  - T0 is an hour-of-day fluid model from ticket timestamps, **admitted as default only after GATE-XFER-02**.
  - M/G/c sizing applies at ρ < 0.85. DES is used for station design and as the gate's comparator.
  - KA-28's $431,250/yr is **gross truck-time value**. Its cash conversion needs a removed overtime hour, truck-day
    or route.
- **ADR-XFER-03. Rail and long haul are contract nodes.**
  - Each node carries a rate, take-or-pay, container cycle and slots.
  - Flow control and franchise exclusivity are destination predicates, never prices.
  - Carbone (1994) and United Haulers (2007) are [U] legal context, not fetched.
- **ADR-XFER-04 (new; B2 alien-artifact 3). Internal gate-slot prices.** Fluid-queue duals price scale and tipping
  hours *for one firm's own fleet*. Dump scheduling becomes slot booking. This sits inside the wall: own fleet only,
  never rivals.

### 20.4 Types, invariants, refusals, verbs

The B2 types `QueueModel`, `RailContract` and `FlowControlRule` are adopted. Additions:

```rust
// fwaste-disposal::transfer
pub struct TransferStation { pub id: NodeId, pub permit_tpd: Claim<CustodyMass>, pub bays: u8, pub loaders: u8,
    pub floor_storage: Claim<CustodyMass>, pub queue: QueueModel, pub trailers: TrailerPoolRef,
    pub destinations: Vec<FeasiblePath> }                    // §10.4
pub struct TrailerLoad { pub trailer: TrailerId, pub payload: CustodyMass, pub gross: MassMeasurement,
    pub axle: Option<AxleWeights>, pub dest: NodeId }
```

**Invariants.**
- **INV-XFER-1.** A stationary queue is out of domain at ρ ≥ 0.85 or an hourly peak factor ≥ 1.2.
- **INV-XFER-2.** Transfer intake never exceeds permitted daily tons (FWASTE-REF-845). A permit limit is a
  constraint.

**Refusals.**

| Code | Exit | Refusal → next action |
|---|---|---|
| 152 | 4 | Stationary queue out of domain → use `FluidHourOfDay` |
| 154 | 3 | Rail or long haul without take-or-pay terms → terms, or a graded assumption |
| 843 | 7 | Parcel routed against flow control → allowed destination only |
| 844 | 7 | Trailer gross or axle overweight → reload to legal payload |
| 845 | 7 | Transfer intake above permitted daily tons → divert or hold |

**Verbs.** `fwaste xfer breakeven|queue|rail|slots|trailers`.

### 20.5 Gates, OPEN and what it does not claim

- **GATE-XFER-01 (M1).** KA-26..29 are exact.
- **GATE-XFER-02 (M1.5; new).** One sub-hourly arrival tape is replayed through the fluid model and a finite-bay DES,
  and compared with observed waits. Observed waits come from an operator tape (Shadow) or a sealed synthetic tape.
  - Amended after review P17: one tape is not a validation. The reduced model is compared with DES over a
    station-class support envelope: arrival concentration, service variability, servers, tipping-floor
    storage, outbound trailer pool and disruption. The matrix includes a low-utilization day with a severe
    end-of-day burst, an empty trailer pool and a full tipping floor.
  - Pass: a decision-error bound (regret and wrong-sign frequency) inside the envelope. Decisions whose bound
    could change the choice are promoted to DES automatically.
  - Fail: DES becomes T0 for that station class.
- **OPEN-XFER-1.** Trailer limits by state and route. Owner: lead. Due: M1. Degraded behaviour (review P14):
  legality is checked against gross, single-axle, tandem and bridge-formula limits from the FHWA federal pack with
  the axle layout on record; a state without a loaded pack yields `Unknown` legality and a scenario-labelled
  load plan.
- **Does not claim:** that a flow-control ordinance is lawful or applicable. Legal tags are inputs with citations.

## 21. MRFs and sort lines

### 21.1 What it owns and decisions served

This section owns:
- MRF custody balance;
- sort audits;
- processing-fee contracts;
- bale inventory and sales;
- unit-operation partitions for evaluated units;
- residue disposal.

**Decisions served:**
- renegotiate a fee or commodity share;
- add one unit (ECS, optical, robot);
- set bale-sale cadence;
- reject contaminated loads.

**Base rates.**
- MRF economics = collection fee + processing fee + commodity sales − residue disposal − processing cost.
  Commodity risk allocation is contract-specific (E129).
- EPA RIMOM lists 421 MRFs with no throughput (E218).
- Recyclables revenue: WM recycling $1.49B (E102).

### 21.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| Joint slate per feed × throughput (H-B2-5A) | T0 for operations and contracts; KILLED for unit capex | Slate rows |
| Calibrated partition network per unit (H-B2-5B) | SUPPORTED for **one evaluated unit**; full line OPEN | Burden-conditioned rows with interactions (ADJ-09) |
| Contract-and-quality-first node (H-B2-5C) | SUPPORTED as the M1 default | Custody balance + audits + contract |
| Physics-first separation, fs-em/DEM (H-B2-5D) | KILLED v1 | UA-FSIM-W11 ask stays |

### 21.3 Decisions

- **ADR-MRF-01 (amended by ADJ-09). The M1 MRF is a custody balance plus audit claims plus a contract.**
  - Partition rows are used only for an evaluated unit. They are conditioned on burden and size, with capacity.
  - A single added-unit row states its upstream feed and downstream bottleneck interactions.
  - Moisture loss is a `TransformationAccount` residual, not an exact field.
  - *Why:* KA-33: ECS NPV is +$656k at 90% recovery and −$75k at the 75% the line's burden allows. X1 adds that a
    binding baler can erase any upstream gain. Exact moisture loss contradicted B1's unscaled-transformation
    discipline (X-C5).
- **ADR-MRF-02. Fee contracts are typed cash formulas over sealed price paths.** There is no timing credit without
  a registered forecast (INV-P4; PX-WST-15). *Why:* KA-34. Same physics, opposite risk owner: a fixed fee keeps
  commodity risk; cost-plus with an ACR credit passes it to the city.
- **ADR-MRF-03 (new). Bale quality is a custody event.** Buyer acceptance, downgrade or rejection is a custody event
  with returns, never a silent price adjustment.

### 21.4 Types, invariants, refusals, verbs

The B2 types `MrfBalance` (with `moisture_loss` re-typed as a `TransformationAccount` claim per ADJ-09),
`PartitionRow` and `ProcessingFeeContract` are adopted. Additions:

```rust
// fwaste-disposal::mrf (→ fwaste-recover at M2)
pub struct UnitEvaluation { pub unit: UnitOpId, pub row: PartitionRow, pub upstream_feed: FeedSpecRef,
    pub bottleneck: BottleneckSpec, pub capex: Money, pub trial: Option<VendorTrialRef> }
pub enum BottleneckSpec { None, Baler { tph: Claim<f64> }, Storage { t: Claim<CustodyMass> },
    Labor(LaborRulePackRef) }
```

**Invariants.**
- **INV-MRF-1 (amended).** Inbound = bales + residue + Δinventory + a moisture/loss *claim*, in exact `CustodyMass`
  for the scaled parts. The residual is reported, never plugged.
- **INV-MRF-2.** Partition rows sum to 1 per material and are used only within their burden and size support.
- **INV-MRF-3.** A unit evaluation states its bottleneck.

**Refusals.**

| Code | Exit | Refusal → next action |
|---|---|---|
| 147 | 3 | Partition row outside its support → evidence request: a trial at that burden |
| 161 | 3 | Unit evaluation without bottleneck interaction (new) → state baler, storage and labour constraints |
| 108 | 3 | Residual written as a plug, including an MRF residual booked as moisture loss (PX-WST-08) → `fwaste parcel balance --residuals`; a moisture loss needs a moisture claim |

**Verbs.** `fwaste mrf balance|evaluate-unit|contract|bales|audit`.

### 21.5 Gates, kills, OPEN and what it does not claim

- **GATE-MRF-01 (M1).** KA-39 closes in integer µg with residual +1,006,784,311,400 µg.
- **GATE-MRF-02 (M2; ADJ-09).** Two ECS partitions with a binding baler: the ranking reverses once the baler binds.
- **KILL-MRF-PARTITION.** Trigger: T-M1 cannot identify a row at the decision's tolerance. Fallback: slate + bounded
  ranges. Unit decisions return `Indeterminate` with a vendor-trial evidence request.
- **OPEN-MRF-1.** Partition identifiability (T-M1). Owner: lead. Due: M2. Fail-closed default: KILL-MRF-PARTITION
  fallback.
- **Does not claim:** that a bale meets a buyer's specification before the buyer's custody event; recycling-rate
  compliance.

## 22. Scrap metal and commodity sales

### 22.1 What it owns and decisions served

This section owns metal recovery and sale:
- ferrous: magnet, picked white goods;
- non-ferrous: UBC aluminium, copper, brass via ECS or hand-picking;
- floor picking at transfer and landfill;
- grades;
- index links;
- two-scale custody settlement with buyers.

**Decisions served:**
- segregate or not (#1 vs #2 copper; clean Al vs Zorba);
- add ECS (KA-33);
- set sale cadence;
- accept a buyer's deduction or downgrade;
- recover refrigerant before moving white goods.

**Base rates.**
- BLS PPI series: `WPU1012` iron/steel scrap; `WPU102301` copper base; `WPU102302` aluminium base (E220).
  Proprietary SMP/Fastmarkets/Davis are T4.
- Eddy-current index σ/ρ: Al ≈ 13 > Cu 6.6 > brass 1.8 > stainless 0.2 MS·m⁻¹ per g·cm⁻³ (E303).
- Metals were 8.8% of MSW generated in 2018 (E302).

### 22.2 Decisions

- **ADR-SCRAP-01. A scrap sale is a two-scale custody transfer.**
  - Seller weight, buyer weight, % deductions, downgrade or rejection are custody events (rejection returns
    custody).
  - Settlement = index link − discount ± grade terms − freight.
  - Index values are T4 and used only under operator licence. Otherwise a PPI-escalated anchor with a
    tracking-error claim applies (FWASTE-REF-145).
- **ADR-SCRAP-02 (corrected after review P15). Refrigerant recovery precedes final disposal, not every move**
  (40 CFR 82.155; FWASTE-REF-846).
  - Intact refrigerant-bearing appliances may enter the waste stream. Collection, transport, storage, recovery,
    verification, shredding or dismantling, and final disposal are separate operations. The final processor in
    the disposal chain must recover the refrigerant, or hold evidence that an upstream party did, before final
    disposal.
  - Intact transport to an authorized recovery operation is admitted; final disposal without recovery evidence
    is refused; a stricter municipal pickup rule changes only that pickup decision.
- **ADR-SCRAP-03 (new). Segregation is a margin decision.** Segregate when premium × tons > labour + contamination
  risk + storage. Airspace credit for dense metal is small and is computed through λ (§25), never assumed.
- **ADR-SCRAP-04 (new). Grades are ReMA name ids.** Examples: HMS, P&S, busheling, shredded, Zorba, Twitch, Taldon,
  Barley, Birch, Honey. They are categorical `wastedb` payloads (UA-FSIM-W04).

### 22.3 Types, refusals, verbs, gates and what it does not claim

The B2 types `SaleOutcome` and `ScrapSale` are adopted.

| Code | Exit | Refusal → next action |
|---|---|---|
| 145 | 3 | Settlement needs an unlicensed T4 index → licensed values, or a PPI band (exit 4) |
| 846 | 7 | White goods without refrigerant evidence → recover, or attach verification |
| 203 | 3 | Price inside a pack → use a `market-index-link` |

- **Verbs.** `fwaste scrap settle|segregate|lots|links`.
- **GATE-SCRAP-01 (M2).** A two-scale fixture: 40,000 lb shipped and 39,600 lb received gives a −400 lb signed
  residual; the payable 38,808 lb after a 2% deduction is a contract claim, not custody (B1 refuter).
- **KA-WST-18.**
  - MRF of 100 kt/yr, Al recovery 70 → 90%, $1,500/t, $250k/yr cost.
  - Value = $30M × Al share: $180k / $300k / $420k at 0.6 / 1.0 / 1.4%.
  - Break-even 0.833%. The audit interval straddles it, so the result is `Indeterminate` with a trial request.
- **OPEN-SCRAP-1.** T4 index licensing. Owner: owner. Due: M2. Fail-closed default: FWASTE-REF-145.
- **Does not claim:** a market price; grade conformity before the buyer's custody event.

## 23. Organics and C&D

### 23.1 What it owns and decisions served

This section owns two streams that were in scope (E010) but not passed through a Brenner pass. It is therefore
held at DESIGN/HYPOTHESIS with explicit OPEN items.

- **Organics:** yard waste, food waste, compost windrows, anaerobic digestion (AD), digestate.
- **C&D:** mixed debris, C&D landfills, C&D recycling of aggregates, wood and metals.

**Decisions served:**
- divert organics vs landfill (gas and DOC trade-off);
- compost vs AD;
- tip-fee design for clean vs mixed C&D;
- C&D landfill airspace.

**Base rates.**
- 24.9 million short tons composted in 2018 (E104; EPA reports US short tons).
- EPA EFOM v3.1 compost/AD layers exist; the AD survey (2022–2023) is final (E218).
- Food was 21.6% and yard 12.1% of MSW generated in 2018 (E302).

### 23.2 Verdicts and decisions

| Candidate | Verdict | Role |
|---|---|---|
| Organics as a separate full-physics module | DEFER (HYPOTHESIS) | Not before a FlipWitness |
| Organics as a diversion edge with DOC accounting through `TruthParcel` | ADOPT (M2) | Diverted DOC leaves the landfill gas cohort exactly (GATE-STREAM-02 pattern) |
| C&D as a stream class with its own density state and a C&D landfill unit type | ADOPT (M2) | Reuses the airspace ledger |

- **ADR-ORG-01. Organics diversion is a custody edge.** Its gas consequence flows through the sealer's truth DOC.
  Agent-side gas credit for diversion is computed only from the truth-backed cohort change. That prevents double
  credit between the compost revenue and landfill gas avoided (PX-WST-05 analogue).
- **ADR-ORG-02. Compost and AD economics follow the MRF pattern.** Custody balance + quality claims + offtake
  contracts. Digestate and compost quality are buyer custody events.
- **ADR-CND-01. C&D is a stream class plus a unit type.**
  - C&D landfills use the same airspace ledger with their own AUF definitions and permit envelopes.
  - C&D recycling (concrete, asphalt, wood, metals) uses the MRF pattern.
  - Aggregate products link to franken_aggregates' material identities by `wastedb` link, never by copying (L21).

### 23.3 Refusals, verbs, gates, OPEN and what it does not claim

| Code | Exit | Refusal → next action |
|---|---|---|
| 162 | 3 | Diversion gas credit without a truth-backed cohort change (new) → compute through the cohort |
| 163 | 3 | C&D tons converted with an MSW density (new) → C&D density at a named state |

- **Verbs (M2).** `fwaste org divert|compost|ad`; `fwaste cnd balance|recycle`.
- **GATE-ORG-01 (M2).** A 5,000 t food-waste diversion lowers truth cohort DOC exactly. The agent-side gas claim
  moves only through the cohort.
- **OPEN-ORG-1.** Whether AD and compost physics (BMP by protocol, UA-FSIM W05) are needed before M3. Owner: lead.
  Due: M2. Fail-closed default: economics and custody only.
- **OPEN-CND-1.** C&D landfill public-data coverage: GHGRP HH covers MSW, not C&D; state data vary. Owner: TWIN.
  Due: M2. Fail-closed default: `Catalogue` role.
- **Does not claim:** compost or digestate product certification; diversion-mandate compliance.

## 24. Landfill operations: cells, compaction, cover and the working face

### 24.1 What it owns and decisions served

This section owns the landfill as a daily operation:
- the gate (scale lanes, acceptance screens);
- the working face and tipping pad;
- compaction (equipment, passes, lift thickness);
- daily and intermediate cover (soil, ADC, tarps);
- cell construction and sequencing;
- wet-weather access;
- special-waste placement;
- equipment fleet (compactors, dozers, scrapers, articulated trucks);
- the placement cohort record.

**Decisions served:**
- cell construction start (lead time vs exhaustion);
- cell sequence when precedence binds;
- compaction effort;
- cover type and fraction;
- working-face size;
- special-waste placement and acceptance;
- wet-weather cells;
- equipment replacement.

**Base rates.**
- An illustrative cell costs $40M for 5.0 M cy. That is $13.33/st of capacity at 0.60 st/cy, $16.00 at 0.50 and
  $11.43 at 0.70 (E122).
- Daily cover is 6 in of earthen material unless the State approves an alternative (40 CFR 258.21, E610).
- Coventry VT is permitted for 600,000 t/yr (E127). Rate caps are constraints, never prices (INV-P6).

### 24.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| Site-scalar remaining airspace | WEAKENED → summary only (ADJ-17) | Never an admission input |
| Cell/phase buckets + precedence + status (H-B1-2D) | SUPPORTED | T0 ledger structure; T1 TIN surfaces (FS-03) |
| Compaction as a fixed density | KILLED (REF-102) | Compaction effort moves the AUF latent |
| Stability analysis in-house (H-B1-3B, TS-8) | KILLED before FS-12 | Veneer screen; EoR-attested studies |

### 24.3 Decisions

- **ADR-CELL-01 (ADJ-17). Capacity is non-fungible below the site.**
  - The ledger holds a cell-level schedule. Each cell carries:
    - allowed waste classes, including special-waste prohibitions;
    - wet-weather access;
    - precedence (phase 3 needs phase 2's slope);
    - gate-rate and annual tonnage caps.
  - A sitewide scalar is a summary, never an admission input.
  - *Why:* KA-WST-06. Exhausting 600,000 cy constructed against a 9-month lead time gives 8.10, 9.01 or 9.36
    months, depending on the AUF definition. "Already late" flips to "can wait" inside one survey interval.
- **ADR-CELL-02. Cell timing is a decision under an interval.**
  - Build start = exhaustion interval − lead-time interval − a stated slack.
  - If the build/defer choice flips inside the AUF interval, the answer is `Indeterminate` plus the next survey or
    monument, not a point date.
- **ADR-CELL-03. Cover is a placement role, not waste.**
  - `PlacementRole::{Waste, Adc, DailyCover}` on every placement (ADR-STREAM-04).
  - ADC tons are excluded from the WasteOnly and Gross AUF numerators (INV-AIR-5).
  - Soil cover from on-site borrow is an `EstimatedMovement`.
  - *Why:* KA-WST-17. Cutting the cover fraction from 0.20 to 0.05 moves AUF from 0.560 to 0.665 and saves 126,880
    cy/yr ($4.06M at $32/cy). That is a top-tier operating lever when airspace binds, and an exploit (PX-WST-01)
    when ADC tons are counted as waste.
- **ADR-CELL-04. Compaction effort is a lever on a latent.**
  - Equipment passes, lift thickness and moisture move the in-place density latent.
  - The effect is measured through survey intervals (§25), never asserted from a vendor curve.
  - *Why:* E139. At 1,000,000 t/yr with AUFs in metric t/cy, 0.60 → 0.65 saves 128,205 cy/yr. Read as st/cy on the
    same 1 Mt (1,102,311 st) it saves 141,321.96 cy, so the basis is named (review P08). 128,205 cy is $4.10M at
    $32/cy but $0.64M at $5/cy, so the value of compaction is λ-regime dependent (§25.5).
- **ADR-CELL-05. Stability is screen-only** (B1 ADR-LF-02).
  - The veneer check (KA-WST-14: FS 1.399 / 0.804 / 0.583 at δ 25°/15°/11° on 3H:1V) and interface cards flag
    risk.
  - Steepening proposals (KA-WST-15: 370,370 cy, $11.85M on a 4,000 ft perimeter) are screens only. They need an
    EoR-attested study (FWASTE-REF-805). `engineering_signoff` stays false.
- **ADR-CELL-06. Elevated-temperature (ETLF) and reactive-waste holds.**
  - Indicator flags (temperature, CO, settlement rate, leachate chemistry) open a hold on reactive special-waste
    acceptance (FWASTE-REF-809).
  - Thresholds are OPEN-LF-1. Promotion to a T1 1D enthalpy model happens only when flags fire.

### 24.4 Types and interfaces (DESIGN)

```rust
// fwaste-disposal::cell / ::landfill
pub struct Cell { pub id: CellId, pub unit: UnitId, pub status: AirspaceStatus, pub capacity: ClaimId,
    pub precedence: Vec<CellId>, pub zones: Vec<ZoneId>, pub allowed: Vec<StreamClassId>,
    pub wet_weather: WetWeatherAccess, pub caps: Vec<RateCapRef>, pub build: Option<CellBuildRef> }
pub struct CellBuild { pub cell: CellId, pub capex: Claim<MoneyRange>, pub lead: Claim<DurationRange>,
    pub liner: LinerSpecRef, pub start: Option<WasteTime>, pub eor: Option<AttestedStudyRef> }
pub struct WorkingFace { pub cell: CellId, pub lift: LiftId, pub area: Claim<Area>, pub cover: CoverPlan,
    pub compactor_passes: u8, pub lift_thickness: Length }
pub enum CoverPlan { Soil { depth: Length, borrow: BorrowSourceRef }, Adc { kind: AdcKind, approval: ApprovalRef },
    Tarp { kind: TarpKindId } }
pub struct EtlfFlags { pub unit: UnitId, pub temperature: Option<ClaimId>, pub co: Option<ClaimId>,
    pub settlement_rate: Option<ClaimId>, pub open: bool }
```

### 24.5 Invariants, refusals and verbs

**Invariants.**
- **INV-CELL-1.** No placement in a cell whose allowed list excludes the stream, or whose status is below
  `Active`. A placement beyond constructed capacity is refused (FWASTE-REF-802).
- **INV-CELL-2.** A rate cap is a constraint (FWASTE-REF-803).
- **INV-CELL-3.** Every placement carries its cohort and role (FWASTE-REF-118, -117).

**Refusals.**

| Code | Exit | Refusal → next action |
|---|---|---|
| 117 | 3 | ADC double-counted → `PlacementRole::Adc` |
| 164 | 3 | Placement in a cell whose allowed list excludes the stream (new) → another cell, or refuse |
| 802 | 3 | Airspace overdraw beyond constructed → `fwaste cell timing` |
| 803 | 3 | Permit envelope or rate-cap breach → constraint, never priced |
| 805 | 3 | Stability or liner result asked as sign-off → EoR-attested study |
| 809 | 3 | Reactive waste while ETLF flags are open → hold |
| 812 | 4 | Cell timing flips inside the AUF interval (new) → `Indeterminate` + next survey or monument |

**Verbs.**
- `fwaste cell timing|sequence|build-plan --unit <id>`
- `fwaste face plan --unit <id> --day <d>`
- `fwaste cover plan|compare --unit <id>`: soil vs ADC vs tarp with AUF and λ consequences.
- `fwaste landfill equipment replace` (shares §18 EAC logic).
- `fwaste accept screen --profile <id>`.

### 24.6 Gates, OPEN and what it does not claim

- **GATE-CELL-01 (M1).** KA-WST-06 and KA-WST-17 are exact. A seeded site with binding precedence makes the scalar
  ledger mistime a cell start that the bucket ledger times correctly (H-B1-2D falsifier).
- **OPEN-LF-1.** ETLF thresholds. Owner: LF lead. Due: M2. Fail-closed default: flag and hold acceptance.
- **OPEN-CELL-1.** ADC approval status by state and site. Owner: LF lead. Due: M2. Fail-closed default: soil cover
  only.
- **Does not claim:** cell design adequacy, liner performance or slope stability (`engineering_signoff = false`);
  that a cover practice is approved.

## 25. The airspace ledger and the airspace shadow price

### 25.1 What it owns and decisions served

This section owns, for each unit:
- the permit envelope;
- the independent zone-state axes (review P06);
- typed AUFs;
- surveys and survey epochs;
- settlement accounts;
- the between-survey estimate;
- marginal attribution;
- the airspace shadow price λ with its regime, interval and dual certificate;
- the stock mark used at the gym horizon.

**Decisions served:**
- accept or price special waste;
- compaction and cover levers;
- cell timing;
- expansion timing and permit spend;
- internalization (§30);
- disposal pricing;
- any comparison in which airspace is consumed.

**Base rates.**
- Republic: 5.027 B cy available; net landfill investment $5.083B ≈ $1.01/cy (a book ratio, not marginal value);
  86 M cy consumed; $547M depletion (E120).
- WM: ~38 yr weighted remaining permitted life (~39 with expansions); expansions pursued at 15 sites (E119).
- SEC filers disclose airspace in aggregate only, except Clean Harbors (8 sites, XBRL) and Casella (9 landfills
  named) (E210).

### 25.2 Semantics (DESIGN; B1 §1.2 amended by ADJ-02)

- **Envelope.** Base and final grades, footprint, maximum elevation and rate caps. The basis is `Gross` or
  `NetOfLinerAndFinalCover`.
- **Independent state axes (amended after review P06).** A zone carries five separate axes, not a lattice:
  legal authorization (permitted geometry and edition); construction acceptance (unbuilt, built, accepted by the
  regulator or engineer); placement activity (accepting, idle); cover state (none, daily, interim, final); and
  remaining usable geometry. Transitions need their own attestation: construction acceptance, a cover
  authorization, or an authorized reopening. Usable capacity is the conjunction of the applicable predicates,
  never an enum ordering (INV-AIR-3).
  - `ProbableExpansion{p}` is a separate claim, never consumable and never counted as permitted.
  - Basis: E401, where depletion changes on denial.
- **Identity.** ΔV_survey = V_waste + V_cover + V_occupied − S.
  - V_occupied (stockpiles, roads, berms) is masked.
  - S is credited only in Active or AtInterimGrade zones.
- **Three AUFs, never interchangeable (ADJ-02).**
  - Gross = t / (V_w + V_c).
  - NetApparent = t / ΔV_survey.
  - WasteOnly = t / V_w.
  - The additive form V = T/â + cover − settlement is valid only for `WasteOnly`. Each AUF has one machine-readable
    identity from which this text, D.3 and the code are generated (review P05; D.3 previously called T/ΔV_survey
    "Gross").
  - **Forecasting without double counting (review P05).** The geometric forecast is
    ΔV_future = T_future / AUF_waste + V_cover,future + ΔV_occupied,future − S_future. A NetApparent ratio already
    embeds historical cover and settlement, so it is either forecast directly as net surveyed consumption, or
    its historical components are removed before changed future components are applied. A separate settlement
    credit is never attached to an unchanged NetApparent ratio (FWASTE-REF-112).
  - KA-WST-05 is corrected (rev 4): the gross volume V_w + V_c = 889,230.77 cy (shown 889,231), computed from
    the unrounded inputs, *already includes* cover; â = 0.562284 (0.5623 rounded) is a display value.
- **Between surveys.** Consumption is `Estimated`. A survey turns the gap into a signed residual, never a plug.
  Same-sign repeats open a monitor.
- **Final cover (ADJ-02).** Settlement beneath final cover creates no usable airspace unless an authorized refill
  event exists. The ledger carries `PhysicalSettlement` and `AuthorizedReusableVolume` as separate accounts.
  Physical settlement under cover feeds post-closure maintenance (§28).

### 25.3 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| AUF latent in a state-space filter (H-B1-2A) | SUPPORTED, amended; **has not won yet** (ADJ-02) | Identifiability reported; GATE-AIR-02/03 |
| Survey-ratio AUF (H-B1-2B) | WEAKENED → baseline | KILL-AIR-FILTER fallback |
| Bottom-up stream densities (H-B1-2C) | KILLED as primary | Prior for marginal attribution |
| Book $/cy as λ (H-B3-2A) | KILLED as an identity (ADJ-12) | Reported book mark only |
| Network replacement-cost dual (H-B3-2B) | SUPPORTED | λ with certificate |
| Market-implied λ (H-B3-2C) | WEAKENED | Calibration bound only |
| Regime-tagged, owner-contingent interval λ (H-B3-2D) | SUPPORTED | The λ object |
| Per-ton scarcity cost λ/ρ_stream (X1-08) | RESURRECTED narrowly (ADJ-12) | Correct at binding capacity with a stream ρ claim |

### 25.4 Decisions: measurement

- **ADR-AIR-01. Ledger structure.**
  - `PermitEnvelope` plus `CellBucket`s with precedence and the independent zone-state axes (review P06).
  - Probable expansion is never consumable.
- **ADR-AIR-02 (amended by ADJ-02). Typed AUF.**
  - Each decision declares its AUF definition.
  - Life and cell timing use the geometric forecast of §25.2, or a direct NetApparent forecast with no added
    settlement credit (amended after review P05).
  - *Why:* one site reads 0.5623 / 0.6256 / 0.6500 (KA-WST-05).
- **ADR-AIR-03 (amended by ADJ-02). A filter with reported identifiability.**
  - Latents: ρ_w, cover ratio c, Cα′ and method bias.
  - Each estimate reports the rank of the measurement Jacobian.
  - `Full` needs zone-partitioned differencing, a cover log, monuments and an inactive control zone. Anything less
    is `ApparentOnly{missing}` with an interval.
  - AUF forecasts are registered before each survey (INV-P4).
- **ADR-AIR-04 (amended after review P07/P29). Marginal attribution through a marginal volume effect.**
  - A stream's airspace use is a `MarginalVolumeEffect` ∂V/∂m_s with its reference mix, operating treatment,
    moisture, stress, time horizon and support. It is estimated from mix variation across survey intervals with a
    `wastedb` prior and, where feasible, from controlled operating experiments (§35, X03), because observational
    regressions are confounded by weather, crew, cover, cell age and compaction effort. It is never a standalone
    density.
  - The diagnostic airspace cost is λ × ∂V/∂m. A void-filling stream with zero marginal volume has a finite, zero
    airspace cost. A reciprocal "incremental density" is exposed only when the derivative interval is strictly
    positive and the inversion is well conditioned (FWASTE-REF-125). A material-addition effect is kept apart from
    an intervention effect that also changes compaction.
  - Displacement uses the stream's marginal volume effect, which is distinct from the site-period AUF (ADJ-12).
  - *Why:* E124 flips at 0.80 st/cy on the contribution basis (KA-WST-04 rev 2; 0.711 on the gross basis), and
    void-filling fines can beat their standalone density.

### 25.5 Decisions: value

- **ADR-AIR-05 (B3 ADR-AIR-01 renumbered; amended by ADJ-12). λ is a sealed, per-cy, regime-tagged,
  owner-contingent interval with a dual certificate.**
  - **Regimes:**
    - `Contemporaneous` (a gate or daily limit binds now);
    - `Lifetime` (binds at exhaustion);
    - `Slack` (λ ≈ 0; only cell and closure cost remain).
  - **Owner views:** Merchant (FL-2), Integrated (FL-1), Public (FL-4).
  - **Source:** a time-expanded disposal-network optimization (D.5) over own, rival and long-haul nodes, with a
    declared owner objective (merchant acceptance, integrated cost, public cost under rate constraints).
  - **λ is one entry of a `ShadowPriceVector` (amended after review E09).** Daily tonnage caps ($/t), lifetime
    airspace ($/cy), gate hours ($/h), leachate treatment ($/gal) and equipment time can bind together. Each dual
    keeps its own unit; the active constraints are reported as a set; regime labels are explanatory only. A finite
    quote that consumes several resources charges each once, and may need a full re-solve.
  - **Signed convention and certificate (amended after review E10).** For minimum cost v(K) with capacity Ax ≤ K,
    the scarcity multiplier is λ ≥ 0 with dv/dK = −λ where v is differentiable. The certificate holds:
    - complementary slackness, with the floating solver result rationally certified (exact rational re-check of
      primal and dual feasibility) or a tolerance scaled to the problem;
    - one-sided finite changes Δv(+1 cy) and Δv(−1 cy) on a declared perturbation support. At a kink they
      legitimately differ, and the certificate reports both rather than one arbitrary solver dual;
    - the set of optimal duals when the dual is degenerate;
    - a feasibility flag when a perturbation changes feasibility.
  - The LP certifies the convex subproblem only. Indivisibilities (a new cell, a truck) need schedule or integer
    witnesses, and no network LP claims global optimality of the enterprise policy.
  - **Three different value objects (new; review E04).**
    - `MarginalCapacityValue`: the local derivative above, per unit, at the current state.
    - `FiniteCapacityChangeValue`: v(K) − v(K + ΔK), re-solved, or the integral of the marginal value over the
      change for a differentiable one-resource slice, or a certified bound. Cell-construction thresholds always
      use finite differences.
    - `ContinuationStockValue`: the joint continuation value of the remaining stock (ADR-AIR-06).
    - λ(K) × K is never a stock value unless a fixture proves linearity over the whole interval
      (FWASTE-REF-124).
  - **Long-haul cap.** v_T ≤ (C_longhaul − c_local) · ρ = $13.975/cy in KA-58. It holds **only while** the cheaper
    alternative path has spare capacity. With a capacity-limited path, the cap is the next path's cost
    (KA-WST-86).
  - **Per-ton form.** λ × ∂V/∂m_s per ton is admissible at binding capacity with a measured marginal volume
    effect, e.g. $6.50/cy × (1/0.65) cy/st = $10/st (FWASTE-REF-170 otherwise).
  - **Decision rule (amended after review E12).** If the decision flips inside the λ interval, the dominance claim
    is `Indeterminate` plus the discriminating test (G-MKT-1; FWASTE-REF-400). A charter may still select a
    `DecisionCriterion` (§35.2) and receive a criterion-conditioned recommendation with its residual regret.
  - *Why:* on the contribution basis (ADR-AIR-08), E124's value runs from −$16.40M (contemporaneous, 7%) to
    +$6.06M (lifetime, T = 20; KA-61b) by regime. The long-haul cap can flip it alone: KA-58 rev 2 gives +$2.53M
    at a $5/st variable cost and −$8.47M at B3's $27/st, so the site's variable cost per ton is itself a
    discriminating measurement. The regime matters more than any parameter.
- **ADR-AIR-06 (B3 ADR-AIR-02 renumbered; amended by ADJ-13/14 and review E01/E03/E07). Score once, through one
  joint continuation value.**
  - The score is discounted free cash flow over the explicit horizon plus the discounted joint continuation value
    at the horizon, all at one valuation date (§42.5, D.15).
  - `ContinuationValue(X_H, belief_H, ReferenceExternalEnvironment)` is one evaluation of the whole terminal state:
    airspace, cells and permits, the liability tail, the contract book, fleet, gas and other equipment, net working
    capital, financing claims as the charter requires, and operating options. Airspace, book and fleet marks are
    an explanatory *allocation* of that value with an explicit interaction residual; they are not added as
    independent primitives. An additive approximation is allowed only with a certified error bound over its
    declared state support.
  - **What is sealed and what is not (review E07).** The `ReferenceExternalEnvironment` (external rules, reference
    rival conduct, uncertain-world parameters) is sealed and never agent-altered (FWASTE-REF-407). The
    `EndogenousEnterpriseState` (a transfer station built, a haul contract bought, a cell constructed, an RNG plant
    commissioned, an asset let deteriorate) is valued as it actually is. Any deliberate exclusion of market-power
    effects has a stated counterfactual valuation rule; it never suppresses a physical investment.
  - A per-load λ charge is a diagnostic only: `ImputedScarcityMargin` in receipts.
  - *Why:* within-horizon displacement is already simulated, so a flow charge would double count (X1-09).
    PX-WST-40 tests this with a two-period Bellman oracle, now one member of the exact-oracle family of §42.10.
    Adding independent marks can count one future contract margin in both the book and the airspace, or keep
    valuing a book whose only disposal outlet has closed (review E03).
- **ADR-AIR-07 (new). Expansion is a branch, and the endowment is not a decision delta (ADJ-28, ADJ-17).**
  - A `PermitBranch` (add cy, decision window, p as a claim or `None` = scenario) feeds λ and §34.
  - Expansion PV is site endowment. The gym scores *decisions on* expansion (timing, permit spend, cell
    sequencing) against a sealed permit-state family.
  - Expansions across sites share regulators, labour and capital. A market-capacity interval is a **correlated**
    scenario sum (KA-WST-87).
  - There is no default approval p (FWASTE-REF-404).
- **ADR-AIR-08 (new; review R-A H2). One airspace-value basis, applied to both sides.**
  - `AirspaceValueBasis::ContributionPerCy` is the only basis a decision may use: price minus variable cost minus
    the per-cy closure and post-closure accrual, for the accepted and the displaced stream alike.
    `GrossGatePerCy` is display-only; a decision that mixes bases is refused (FWASTE-REF-122).
  - E124's $32/cy is read as contribution, following E123 ($50/st net contribution × 0.65 st/cy). KA-61/62 net
    the special waste's $5/st opex, so they are on this basis. KA-40/41/42/58/60 compared gross special-waste
    revenue with displaced contribution, so they are reissued as rev 2 (K.2).
  - Every T* is cited with its assumption set: KA-61 13.18 yr (r 7%, opex); KA-61c 10.18–20.63 yr (r 4–10%);
    C002 10.4–24.8 yr (r 5–8%, g 0–2%, no opex).
  - *Why:* the B passes valued E124 airspace three ways and got opposite signs (review R-A H2). A typed basis
    turns the mismatch into a refusal instead of a silent error.

### 25.6 Types and interfaces (DESIGN)

The B1 types are adopted:
- `AirspaceStatus`, `CellBucket` and `SurveyEpoch`;
- `AufDefinition`, `Identifiability`, `FlipWitness` and `Resolver`.

The B3 types are adopted:
- `BindingRegime`, `AirspaceShadowPrice` and `PermitBranch`.

Additions:

```rust
// fwaste-disposal::airspace / ::lambda
pub struct PermitEnvelope { pub unit: UnitId, pub base: SurfaceRef, pub final_grade: SurfaceRef,
    pub footprint: GeoSupport, pub max_elev: Length, pub caps: Vec<RateCapRef>, pub basis: EnvelopeBasis,
    pub edition: PermitEditionId }                                        // envelope events: §36 (ADJ-20)
pub struct SettlementAccounts { pub unit: UnitId, pub physical: ClaimId,          // ADJ-02
    pub authorized_reusable: Option<AuthorizedRefillRef> }               // None = no reusable airspace
pub struct AufEstimate { pub def: AufDefinition, pub value: Claim<Interval<f64>>, pub ident: Identifiability,
    pub jacobian_rank: u8, pub registered: ForecastId }
pub struct MarginalVolumeEffect { pub stream: StreamClassId, pub dv_dm: Claim<Interval<f64>>,   // review P07
    pub reference_mix: MixRef, pub treatment: OperatingTreatmentRef, pub moisture: MassBasis,
    pub horizon: TimeWindow, pub support: SurveyWindowSet, pub kind: EffectKind2 }   // Addition | Intervention
pub struct ZoneState { pub authorization: PermitEditionId, pub construction: ConstructionState,   // review P06
    pub activity: PlacementActivity, pub cover: CoverState, pub usable: Claim<Interval<f64>> }
pub struct ShadowPriceVector { pub entries: Vec<(ResourceId, UnitRate, Interval<UnitRate>)>,    // review E09
    pub active: Vec<ConstraintId>, pub objective: OwnerObjective }
pub struct DualCertificate { pub lp: LpDigest, pub sign: SignConvention, pub gap: CertifiedGap,   // review E10
    pub slackness_ok: bool, pub dv_plus: Money, pub dv_minus: Money, pub support: PerturbationSupport,
    pub dual_set: Option<DualSetRef>, pub feasibility_changes: bool }
pub enum CapacityValue { Marginal(ShadowPriceVector), FiniteChange { dk: Volume, dv: Claim<MoneyRange> },
    Continuation(ContinuationValueRef) }                                             // review E04
pub struct ImputedScarcityMargin { pub load: ParcelId, pub regime: BindingRegime,
    pub per_cy: Interval<UnitRate>, pub cy: Claim<Interval<f64>> }        // diagnostic; never scored
pub struct ContinuationValue { pub world: WorldRef, pub state: TerminalStateRef,       // review E03/E07
    pub external: ReferenceExternalEnvironmentId, pub belief: BeliefStateRef, pub value: PvMoney,
    pub allocation: Vec<(StockComponent, PvMoney)>, pub interaction_residual: PvMoney,
    pub error_bound: Option<CertBandRef> }      // Σ allocation + residual = value, exactly
```

### 25.7 Invariants and guards

**Invariants.**
- **INV-AIR-1.** Every placement debits a `CellBucket` (INV-P11). Between-survey debits are `Estimated`.
- **INV-AIR-2.** Differencing needs the same CRS, vertical datum and base, a method-pair bias term and masks.
- **INV-AIR-3 (amended after review P06).** Settlement is credited as usable airspace only where the zone is
  authorized, accepted and not under final cover. Under final cover it is physical only and drives maintenance
  (ADJ-02).
- **INV-AIR-4.** Probable expansion is never consumed or counted as permitted.
- **INV-AIR-5.** ADC tons are excluded from the WasteOnly and Gross AUF numerators.
- **INV-AIR-L1.** λ is per cy at a named volume state. A per-ton value needs a measured ρ claim.
- **INV-AIR-L2 (amended after review E03/E07).** Continuation applies to the horizon state, never to within-horizon
  flows. It uses the sealed reference external environment and the actual endogenous enterprise state.
- **INV-AIR-L3 (new; review E04).** A marginal value is never multiplied by a finite quantity to give a stock or
  finite-change value outside a certified linear region.
- **INV-AIR-L4 (new; review E03).** Reported component allocations plus the interaction residual equal the joint
  continuation value exactly.

**Guards.**
- **G-FALSE-FRIEND-W.** matdb solid density is refused for bulk or in-place queries.
- **G-MKT-1.** A decision that flips inside the λ interval returns `Indeterminate`.

### 25.8 Refusals

| Code | Exit | Refusal → next action |
|---|---|---|
| 102 | 3 | Density as a constant → `fwaste airspace auf --def <d>` |
| 110 | 3 | Fixed-density conversion presented as a site fact → use the site's density set as a latent interval (C019, ADJ-20) |
| 111 | 3 | Airspace consumed with no ledger entry → `fwaste airspace status` |
| 112 | 3 | Assumed AUF, or AUF definition mismatch → `fwaste airspace reconcile --def <d>` |
| 114 | 3 | Survey datum/CRS/base mismatch or unmasked occupancy → `fwaste airspace survey-ingest --check` |
| 115 | 3 | Settlement credited in a closed zone → `fwaste airspace status --zones` |
| 116 | 3 | Probable expansion used as permitted → scenario only |
| 165 | 3 | Settlement under final cover used as reusable airspace without a refill authorization (new) → physical account only |
| 170 | 3 | λ per ton without a measured ρ → supply a density claim |
| 171 | 3 | Book or depletion value used as λ or mark → `fwaste airspace shadow-price` |
| 172 | 3 | λ without a `BindingRegime` → `fwaste airspace regime` |
| 124 | 3 | Marginal λ multiplied by a finite quantity as a stock or finite-change value outside a certified linear region (review E04) → `fwaste airspace value --finite <dk>` |
| 125 | 3 | Reciprocal density requested where the ∂V/∂m interval is not strictly positive (review P07) → use λ × ∂V/∂m |
| 209 | 6 | Survey staler than the decision allows → new survey |
| 400 | 4 | Point decision while the λ interval flips it → `Indeterminate` + test |
| 404 | 4 | Approval p without a registered cohort → scenario branches |
| 407 | 3 | λ_T computed on an agent-altered *external* structure (rival conduct, rules, world parameters) → reference external environment; own assets valued as built |
| 610 | 8 | Score counts airspace through both flow charge and stock mark (ADJ-13) → stock only |

### 25.9 Verbs

- `fwaste airspace status|survey-ingest|reconcile|auf|life [--def <d>] [--zones]`
- `fwaste airspace attribute --stream <s>`: marginal ∂V/∂m with support.
- `fwaste airspace regime|shadow-price|accept-check --site <id> [--owner merchant|integrated|public]`
- `fwaste airspace certificate --mark <id>`: prints the signed dual certificate, one-sided changes and dual set
  for offline `fwaste-verify`.
- `fwaste airspace value --finite <dk> | --continuation`: finite-change and joint continuation values (review E04).
- `fwaste airspace expansion-branches --unit <id>`

### 25.10 Gates, kills and known answers

**Gates.**
- **GATE-AIR-01 (M1, TS-4).** Pass:
  - `Full` identifiability;
  - ρ_w within ±0.02 st/cy;
  - Cα′ within ±10% from monuments over 4 → 8 yr (rel. sd 0.063, KA-WST-16);
  - with no inactive zone, the filter must report `ApparentOnly`.
- **GATE-AIR-02 (M2, TS-5).** On ≥ 2 sites × ≥ 8 epochs, one-step CRPS ≤ 0.8× the survey-ratio baseline.
- **GATE-AIR-03 (M1; ADJ-02).** Two synthetic worlds have identical surveys and different (cover, settlement).
  - They must be reported as non-identified.
  - One added monument series must separate them on held-out epochs.
- **GATE-AIR-05 (M1; B3 GATE-AIR-01 renumbered).**
  - KA-40..45 and KA-58 are exact, rev 2 as the answer and rev 1 as a negative fixture (ADR-AIR-08).
  - −$20.0M undiscounted on the contribution basis (KA-40 rev 2; −$17.5M gross); the contemporaneous regime
    never flips.
  - In the lifetime regime the flip is at r = 10.58% (KA-42 rev 2; 8.73% gross).
- **GATE-AIR-06 (M1; B3 GATE-AIR-02 renumbered; ADJ-12; amended after review E10).**
  - The certificate is rationally verified: complementary slackness holds and the gap is 0 in exact rationals, or
    within the declared scaled tolerance.
  - Fixtures: slack capacity, binding capacity, a degenerate dual (the dual set is reported), a breakpoint inside
    ±1 cy (Δv(+1) ≠ −Δv(−1) and both are reported), and a perturbation that changes feasibility.
  - The sign convention dv/dK = −λ holds on every fixture. HiGHS agrees within $0.01/cy where the dual is unique.
  - KA-WST-86 reproduces the capacity-limited cap.
- **GATE-AIR-07 (M1; new; review E04/E09).**
  - A two-path network whose alternative exhausts partway through a capacity change yields a piecewise value
    curve; λ(K) × K is refused as its stock value (FWASTE-REF-124).
  - A case with daily tonnage and lifetime volume both binding charges each resource once, in $/t and $/cy.
  - Merchant acceptance and public cost minimization on one shared network give their own objectives and may
    choose differently.
  - All three AUF representations give the same physical consumption on one fixture; when settlement stops, the
    forecasts change consistently and no NetApparent continuation subtracts the old settlement twice (P05).
  - A void-filling stream has zero airspace cost; a ∂V/∂m interval crossing zero never yields a negative bulk
    density (P07). A site with an accepting cell, an unbuilt permitted cell, an interim-covered zone and a
    finally covered zone accepts waste only in the first (P06).

**Kills.**
- **KILL-AIR-FILTER.** Trigger: GATE-AIR-02 fails. Fallback: survey-ratio NetApparent AUF with an interval, plus
  flagged estimates.
- **KILL-AIR-LAMBDA (amended after review R09).** Trigger: λ intervals flip > 50% of special-waste and
  internalization cards on twin worlds. Fallback: a per-cy rule does not become more reliable because the
  properly modelled interval is wide, so it is never presented as one. The cards return scenario-contingent
  choices over the λ set, a criterion-conditioned recommendation where the charter declares a criterion
  (ADR-DECIDE-01), the robust-accept price where dominance holds, and a procurement plan for the observation
  that would narrow λ (ADR-DECIDE-07). Per-cy contribution rationing against the own short-run alternative is
  shown as one labelled scenario, not as the answer.

**Known answers (B1, B3; new KA-86/87).**
- KA-WST-04..08, 16, 17 and 19 (B1 §2.7, with KA-05 corrected per ADJ-02).
- KA-WST-40..45, 58 (B3 §2.7).
- **KA-WST-86 (new).** Three-node LP: own site, a rival, and a transfer → long-haul path capacity-limited at
  100,000 st/yr.
  - Below the path limit the cap is $13.975/cy.
  - Above it, λ rises to the next path's cost per cy.
  - The certificate's ±1 cy check confirms both regimes.
- **KA-WST-87 (new).** Two sites, each with a 5 Mcy expansion at p = 0.6, share one regulator decision.
  - The independent sum gives E = 6 Mcy and P(0) = 0.16.
  - The correlated sum gives P(0) = 0.4 and P(10) = 0.6.
  - A capacity-shortfall decision keyed at P(0) ≥ 0.3 flips.

### 25.11 OPEN and what it does not claim

- **OPEN-AIR-1.** AUF definitions in operator, SEC and state figures. Owner: AIR lead. Due: M1. Fail-closed default:
  unknown definition; interval.
- **OPEN-AIR-2.** Monuments in Shadow data. Owner: AIR lead. Due: M2. Fail-closed default: `ApparentOnly`.
- **OPEN-AIR-5 (B3 OPEN-AIR-1 renumbered). Resolved after review, restated in v1.2 (E01):** every flow carries a
  `PriceLevel` (§9) and is discounted under the charter's `ObjectiveConvention`: real flows on the real curve or
  nominal flows on the nominal curve, never mixed (FWASTE-REF-121). The sealed world curve and a sweep are
  reported.
- **Does not claim:**
  - that a remaining-capacity figure is a disclosure or a permit determination (`capacity_disclosure_claim =
    false`);
  - that λ is a market price;
  - that any expansion will be approved.

## 26. Landfill gas, power, RNG and environmental attributes

### 26.1 What it owns and decisions served

This section owns:
- gas generation (cohort FOD), collection efficiency, the wellfield and flare;
- the end use: flare, engines or turbines (power), high-Btu RNG to pipeline or CNG;
- environmental attributes: D3 RINs, LCFS-type credits, 45Z, RECs;
- the carbon-closure check;
- the separate *authority* computations (NSPS/EG Tier 1 NMOC, GHGRP HH).

**Decisions served:**
- RNG or power plant sizing and staging;
- wellfield expansion timing;
- attribute contracting;
- whether to meter before modelling;
- attribute attribution between gas project and fleet (§18).

**Base rates.**
- 1 Mt of MSW generates LFG for ~0.78 MW or ~433,700 GGE/yr of CNG (EPA LMOP, E602).
- LMOP lists 542 operational projects at 488 landfills; 845 HH sites report gas collection (E205, E201).
- D3 attribute value is first-order at RNG sites: $21–31 per MMBtu LHV ($18.9–28.1 per MMBtu HHV) at
  $1.61–2.40/RIN, gross of RIN sharing, using 77,000 Btu LHV/RIN
  (40 CFR 80.1415(b)(5); C004 VERIFIED; ADJ-28). It is policy-clocked: CWC waiver credits are unavailable for
  2026–27 absent future action (E604).
- Airborne surveys found 52% of 200+ landfills with detectable point sources, averaging 1.4× GHGRP (E214).

### 26.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| FOD with authority parameters as T0 | KILLED (SC-4, ADR-LFG-01) | Authority sets are reference sets, never a tier |
| T0 labelled FOD scenario band; T1 assimilation of k and L0 under the carbon bound | SUPPORTED | Default |
| 3D gas/heat model for sizing (TS-7) | KILLED (S = 0.05) | — |
| Pure empirical regression on site history (H-B1-3C) | WEAKENED → drift monitor and calibration target | Shadow |
| Measure first (H-B1-3D) | SUPPORTED as the default resolver | VOI with delay (KA-WST-82) |

### 26.3 Decisions

- **ADR-LFG-01 (amended by ADJ-03). Authority sets are not a tier.**
  - T0 gas is a labelled FOD scenario band. T1 assimilates k and L0 under the carbon bound.
  - NMOC Tier 1 and HH reporting run under a separate `authority` verb with `purpose` queries only
    (INV-LFG-1).
  - *Why:* KA-WST-09. CAA parameters give 53.7 M m³ CH4/yr against 27.5 M for inventory parameters. The 1.95×
    ratio doubles gas NPV (PX-WST-02).
- **ADR-LFG-02 (ADJ-03; amended after review P04). The carbon-closure bound is record-relative and
  dimensionally explicit.**
  - Methane potential is primarily a mass ratio: m_CH4/m_waste ≤ DOC × DOCf × MCF × F × 16/12. The volume form
    divides by methane density at declared standard conditions:
    L0_volume ≤ DOC × DOCf × MCF × F × (16/12) / ρ_CH4(T_std, P_std, Z), with a declared dry or wet gas basis.
  - Calibrated L0 ≤ this bound under the record's own DOC, DOCf, MCF, F and standard conditions (INV-LFG-2).
  - It is a **model-conditioned** bound, never a physical constant: DOCf = 0.5 is an assumption. An observation
    above it opens a source/model inconsistency that can indict the assumed DOC, DOCf or collection model; it
    never deletes the observation. The elemental carbon balance (§14.3) is the physical bound.
  - *Why:* KA-WST-10 gives 0.15 × 0.5 × 1 × 0.5 × 16/12 = 0.05 t CH4/t = 50 kg/Mg, and 50 / 0.7168 kg/m³ (0 °C,
    1 atm) = 69.75 m³/Mg. The CAA 170 is 2.44× that bound.
- **ADR-LFG-03. Sizing under ambiguity is minimax regret plus staging.**
  - When the calibrated band straddles plant options, the answer is minimax regret with a staged plant, plus a
    net-EVSI-ranked measurement plan. Minimax regret is a declared `DecisionCriterion` (§35.2), not a dominance
    claim (review E12).
  - *Why:* KA-WST-11, an authority-envelope screen (CAA vs inventory sets), not a calibrated band
    (ADR-LFG-01). Option A (3,000 scfm, $25M) and B (6,000 scfm, $45M) have regrets of $10.17M and $20.00M
    across the band, so minimax picks A.
  - The claim that 3–5 years of metering identifies k and L0 is HYPOTHESIS. KA-WST-82 decides "meter vs model"
    with measurement delay included.
- **ADR-LFG-04 (ADJ-28; B3 REF-405). Attributes are their own claims.**
  - Commodity gas value, D3 RINs, LCFS-type credits and 45Z are separate price paths with their own policy clocks.
  - They are never merged into one $/MMBtu (FWASTE-REF-405).
  - Attribute value counts once across fleet and gas (FWASTE-REF-153).
- **ADR-LFG-05 (amended after review P19). Generation, collection, destruction and sales are separate
  observations.**
  - Typed observation operators: recovered gas flow; methane fraction; flare inlet; upgrader feed; saleable gas;
    flux measurements; surface concentrations; and model-derived reported emissions. Recovered methane ≈
    CE × generated methane; it is never generated methane.
  - Collection-system history and operating covariates (wells, vacuum, cover, outages) are explanatory latents. A
    wellfield change can look like a change in decomposition unless it is modelled.
  - Identifiability is reported for economically relevant predictions, not only parameters. In an old
    steady-input landfill, recovery identifies roughly CE × L0 × R and says little about k.
  - A surface concentration survey is not a whole-site flux, and a detected plume is not annual emissions or a
    collection efficiency (FWASTE-REF-130). An agency model's derived output is never calibration data treated as
    an independent measurement.
  - Collection efficiency stays a claim by cover class: HH-3 classes give the regulatory value, measurement gives
    the physical one, and the difference is reported, never reconciled with a plug.
  - Emissions outputs are never reports (`emissions_report_claim = false`).
- **ADR-LFG-07 (new; review P20). A reduced gas-processing and offtake network.**
  - A modular mass and energy network carries feed quality (CH4, CO2, N2, O2, siloxanes, H2S), recoveries,
    methane slip, treatment capacity, uptime, parasitic load, off-spec routing and offtake limits (pipeline
    specification, minimum and maximum flow, interconnection capacity).
  - Feed, sold, flared, vented and destroyed methane are separate flows. Adjusting the wellfield to meet a
    nitrogen specification can change collected flow.
  - End uses: flare, electricity, pipeline RNG, CNG, direct medium-Btu use and combined heat and power.
  - Attributes attach to eligible *measured* outputs and to ownership and retirement events, not to a gross gas
    price path. Lost pipeline acceptance diverts gas to the permitted fallback and creates no sale or attribute
    (FWASTE-REF-817). A larger nameplate never raises recovery.
- **ADR-LFG-06 (new). Gas-system obligations are constraints.**
  - NSPS/EG design and operating requirements (wellhead parameters, surface monitoring, control-device
    destruction) are typed obligations in §29.
  - A gas plan that would breach one is refused, not priced (INV-P6).

### 26.4 Types and interfaces (DESIGN)

```rust
// fwaste-disposal::lfg
pub struct FodBand { pub unit: UnitId, pub cohorts: CohortSetRef, pub k: Interval<RatePerYear>,
    pub l0: Interval<GasPotential>, pub year_basis: YearBasis, pub label: BandLabel }   // never an authority set
pub enum BandLabel { Scenario, Calibrated { cal_window: TimeWindow, val_window: TimeWindow } }
pub struct CarbonClosure { pub unit: UnitId, pub balance: ElementBalanceRef,           // §14 elemental carbon
    pub bound_mass: Claim<f64>, pub std: StdConditions, pub bound_l0: Claim<GasPotential>,
    pub record: AuthorityRecordRef }                                     // ADJ-03; P04: mass ÷ ρ_CH4
pub enum GasObservation { RecoveredFlow, MethaneFraction, FlareInlet, UpgraderFeed, SaleableGas,
    Flux { method: FluxMethodId }, SurfaceConcentration, Plume { instant: WasteTime }, ReportedModelled }  // P19
pub struct ProcessNetwork { pub nodes: Vec<ProcessNodeRef>, pub feed_quality: Vec<ClaimId>,
    pub methane_flows: MethaneFlows, pub offtake: Vec<OfftakeConstraintRef> }           // P20
pub struct MethaneFlows { pub feed: ClaimId, pub sold: ClaimId, pub flared: ClaimId, pub vented: ClaimId,
    pub destroyed: ClaimId }
pub struct CollectionClaim { pub unit: UnitId, pub regulatory_ce: Option<ClaimId>, pub physical_ce: Option<ClaimId>,
    pub cover_class: CoverClassId }
pub enum EndUse { Flare, Power { mw: Claim<f64> }, RngPipeline { scfm: u32 }, RngCng { gge_yr: Claim<f64> } }
pub struct AttributeStream { pub kind: AttributeKind, pub path: SealedPathRef, pub clock: PolicyClockRef,
    pub owner_decision: DecisionId }                                      // one owner (REF-153)
pub enum AttributeKind { D3Rin, Lcfs { program: ProgramId }, Credit45Z, Rec, Other(AttributeId) }
```

### 26.5 Invariants, refusals and verbs

**Invariants.**
- **INV-LFG-1.** Authority parameters answer only purpose queries.
- **INV-LFG-2.** Calibrated L0 ≤ the record's own DOC-claim bound, in coherent mass units converted at declared
  standard conditions. A conflict opens a source/model inconsistency; it never deletes the observation.
- **INV-LFG-5 (review P19).** An observation is consumed only through its own operator: recovered flow never as
  generation, a plume never as annual flux.
- **INV-LFG-3.** Calibration and validation windows never share a path (FWASTE-REF-207).
- **INV-LFG-4.** Every per-year rate carries a `YearBasis` (FWASTE-REF-120). KA-WST-02: k = 0.05/yr is
  5.703856e-6 h⁻¹ on an 8,766 h year vs 5.707763e-6 on 8,760 h.

**Refusals.**

| Code | Exit | Refusal → next action |
|---|---|---|
| 120 | 3 | Per-year rate without `YearBasis` → state it |
| 153 | 3 | Attribute counted in two decisions → assign one owner decision |
| 200 | 3 | Authority parameter queried as a measurement → `fwaste lfg authority --purpose` |
| 207 | 3 | Calibration and validation share a path → split windows |
| 405 | 3 | RNG attributes merged with commodity value → split per E130 |
| 806 | 3 | Gas point forecast without coverage and metered history → scenario band |
| 810 | 3 | Calibrated L0 above the record's carbon bound → `fwaste lfg carbon-close` |
| 813 | 3 | Gas plan breaches an NSPS/EG obligation (new) → constraint; redesign |
| 130 | 3 | Gas observation consumed through the wrong operator: recovered flow as generation, a plume or surface scan as annual flux, or agency-modelled output as an independent measurement (review P19) → `fwaste lfg observe --operator <op>` |
| 817 | 6 | Gas sale or attribute without an offtake acceptance or eligible measured output (review P20) → route to the permitted fallback |

**Verbs.**
- `fwaste lfg forecast|calibrate|carbon-close|authority|collection`
- `fwaste lfg size --options <a,b> [--stage]`: minimax regret and VOI plan.
- `fwaste lfg attributes --site <id>`: separate paths and clocks.
- `fwaste physics tiers|compare|promote` (shared with §27, §28).

### 26.6 Gates, kills, OPEN and what it does not claim

- **GATE-LFG-01 (M1, TS-11; moved from M0 after review: it needs the M1 `fwaste-disposal` crate).** Pass:
  - closed-form FOD integrates to exactly L0·M;
  - LandGEM parity ≤ 0.1% on 3 fixtures, once its sub-year convention is fixed (a left 0.1-yr sum overshoots by
    1.002502 at k = 0.05).
- **GATE-LFG-02 (M1.5, TS-6).** Calibrate on years ≤ Y−3 of HH flow; forecast Y−2..Y. Pass: CRPS ≥ 20% better than the
  band midpoint at ≥ 60% of ≥ 50 sites with ≥ 6 years of data. Inputs are bitemporal (INV-P13).
- **GATE-LFG-03 (M1; new).** KA-WST-82: a fixture with a 3-year meter delay and a model upgrade. The VOI ranking must
  change when delay is included.
- **GATE-LFG-04 (M2; new; review P04/P19/P20).**
  - Two worlds with identical metered recovery and different (generation, CE) stay non-identified without added
    observations. A wellfield expansion changes recovery and leaves L0 unchanged. An instantaneous plume cannot
    become an annual generated-gas measurement.
  - One methane mass gives different standard volumes under different declared conditions and identical energy
    on a consistent basis.
  - A high-volume, high-nitrogen feed ranks differently from a smaller clean feed. Loss of pipeline acceptance
    diverts to the permitted fallback without inventing sales or attributes.
- **KILL-LFG-CAL.** Trigger: GATE-LFG-02 fails. Fallback: scenario band only; RNG sizing returns minimax regret and a
  staged plant.
- **OPEN-LFG-1.** LandGEM m³ conditions; CH4 HHV basis. Owner: LFG lead. Due: M1. Degraded behaviour (review P04):
  volumes convert only between declared standard conditions through methane mass; an undeclared basis is
  refused.
- **OPEN-LFG-2.** Measured (non-authority) k and L0 priors. Owner: LFG lead. Due: M1. Fail-closed default: scenario
  band only.
- **OPEN-LFG-3 (new).** HH continuity. If HH ends (E203), the public calibration corpus freezes at RY2023. Run TS-6
  first. Owner: TWIN. Due: M0. Fail-closed default: frozen corpus with an as-known-at stamp.
- **Does not claim:** an emissions report, NSPS/EG compliance, attribute eligibility or certification, or any gas
  forecast outside its band.

## 27. Leachate and water

### 27.1 What it owns and decisions served

This section owns:
- leachate generation (HELP-lite water balance by area class);
- head on the liner (screen);
- collection, storage and hauling;
- on-site treatment and recirculation;
- stormwater and rain cover;
- groundwater monitoring records as claims;
- PFAS as an OPEN claim family.

**Decisions served:**
- rain-cover and intermediate-cover timing;
- capping sequence;
- leachate hauling vs on-site treatment;
- recirculation (bioreactor) proposals;
- storage sizing.

**Base rates.**
- Subtitle D requires a composite liner designed for "< 30-cm depth of leachate over the liner" (40 CFR 258.40,
  E610).
- Conventional LFG controls are not designed to destroy PFAS. PFOA and PFOS were designated under CERCLA in 2024
  (E128).
- Arbor Hills (MI) has leachate and air enforcement and a 2022 consent judgment (E127).

### 27.2 Decisions

- **ADR-LEACH-01. HELP-lite T0 plus a Giroud screen, with drainage k as a measured state.**
  - *Why:* KA-WST-13. Unmodified Giroud gives t_max 0.0015 m at k = 1e-2 m/s, 0.124 m at 1e-4 and 0.695 m at 1e-5.
    Under its assumed constant flux and geometry, only clogging crosses 30 cm, so the decision flips on measured
    k. The fixture is conditional on that flux: a pump outage or concentrated inflow can also raise head (review
    P21).
- **ADR-LEACH-05 (new; review P21). A transient water state, not only an annual screen.**
  - Explicit water stocks with a reduced daily balance: precipitation and snowmelt, run-on and runoff,
    infiltration, storage, evapotranspiration, waste moisture release, drainage, recirculation, pumping,
    treatment and hauling.
  - Permitted storage capacity, pump and outlet outages and haul limits are constraints. Solute mass is carried
    apart from water volume, so concentration and load limits are evaluated correctly.
  - Climate paths come from the shared `ScenarioField` (§41, review P30) that also drives routes, working-face
    access and power. The annual screen stays as the T0 cost estimate.
- **ADR-LEACH-02 (new). Rain cover and capping are leachate levers with airspace side effects.**
  - Area class fractions: active 0.30, rain-covered 0.05, capped 0.02 (KA-WST-12, ASSUMED).
  - Rain cover on 10 ac saves 2,715,429 gal/yr ($217,234 at $0.08/gal).
  - A cover decision is evaluated jointly with airspace (cover volume) and gas (CE by cover class).
- **ADR-LEACH-03 (new). Recirculation is outside T0 support.**
  - Recirculation and bioreactor operation change settlement, gas and leachate jointly.
  - A recirculation counterfactual at T0 is refused (FWASTE-REF-804). Promotion goes through the operator
    (ADJ-03), with a biodegradation-coupled T1 law.
- **ADR-LEACH-04 (new). Leachate disposal is a contract node.**
  - POTW acceptance, pretreatment limits, hauling rates and PFAS surcharges are contract claims with law tags.
  - A POTW limit is a constraint.

### 27.3 Types, refusals, verbs

```rust
// fwaste-disposal::leachate
pub struct WaterBalance { pub unit: UnitId, pub precip: ClaimId, pub areas: Vec<(AreaClass, Area, Claim<f64>)>,
    pub generated: Claim<Volume>, pub recirculated: Option<ClaimId>, pub hauled: Vec<LeachateHaulRef> }
pub enum AreaClass { Active, RainCovered, Intermediate, Capped }
pub struct WaterStocks { pub unit: UnitId, pub storage: Vec<(StorageId, Claim<Volume>, Volume)>, // level, permit cap
    pub solutes: Vec<(SoluteId, ClaimId)>, pub pumps: Vec<PumpStateRef>, pub outlets: Vec<OutletStateRef>,
    pub scenario: ScenarioFieldRef, pub step: Clock }                    // review P21
pub struct HeadScreen { pub unit: UnitId, pub drainage_k: Claim<Interval<f64>>, pub slope: f64, pub length: Length,
    pub q_in: Claim<f64>, pub t_max: Claim<Interval<Length>> }        // screen only
pub struct LeachateOutlet { pub node: NodeId, pub kind: OutletKind, pub limits: Vec<DischargeLimitRef>,
    pub rate: ClauseRef, pub pfas_terms: Option<ClauseRef> }
```

| Code | Exit | Refusal → next action |
|---|---|---|
| 804 | 3 | Counterfactual outside T0 support (recirculation) → promotion operator |
| 807 | 4 | Head screen with unknown drainage k → interval |
| 814 | 3 | Leachate discharge above an outlet limit (new) → another outlet, or treat |
| 818 | 6 | Leachate storage above permitted capacity in the transient balance (review P21) → haul, treat or curtail |
| 166 | 3 | PFAS concentration or treatment cost asserted without a measurement claim (new) → no claim |

- **Verbs.** `fwaste leachate balance|head|outlets|haul-plan`; `fwaste cover compare --leachate`.

### 27.4 Gates, OPEN and what it does not claim

- **GATE-LEACH-01 (M1.5).** KA-WST-12 and KA-WST-13 are exact. A rain-cover fixture changes airspace, gas CE and
  leachate jointly, and each delta is reported separately.
- **GATE-LEACH-02 (M2; new; review P21).** Two years with equal annual rainfall and different storm clustering give
  equal approximate annual volume and different peak storage and head risk. A blocked outlet or pump outage
  changes the feasible hauling and storage policy without changing annual rainfall.
- **OPEN-LEACH-1.** PFAS leachate claims. Owner: LEACH lead. Due: M3. Fail-closed default: no claim.
- **OPEN-LEACH-2 (new).** Leachate hauling and treatment price evidence ($0.08/gal is ASSUMED). Owner: lead. Due:
  M2. Fail-closed default: operator contract or an interval.
- **Does not claim:** liner performance, groundwater compliance, or that any discharge meets a permit.

## 28. Closure, post-closure and financial assurance

### 28.1 What it owns and decisions served

This section owns:
- closure plans and cost estimates;
- post-closure care (30 years by default, state-adjustable);
- the liability tail;
- financial-assurance (FA) instruments and eligibility;
- ARO layers on the shadow fold (§33).

**Decisions served:**
- capping sequence and timing;
- final-cover design choice (screened);
- FA instrument choice (trust, surety, LOC, insurance, corporate test);
- whether to exit or sell before the liability tail;
- the post-closure maintenance budget.

**Base rates.**
- Subtitle D requires final cover, closure, 30-year post-closure (state-adjustable) and financial assurance
  through trusts, surety, LOC, insurance, the corporate test, guarantees, the local-government test or
  guarantee, or state-approved mechanisms (40 CFR 258.74; E121). Cost estimates are in current dollars and are
  adjusted for inflation every year; discounting needs State approval under 258.75 [U]. Public owners report
  closure and post-closure under GASB 18 (current cost, recognized as capacity is used, undiscounted) [U].
- Republic reports $114M of accretion (E120).
- KAT-W2: the same facts give a US GAAP layered ARO of $2,006,798.26 and an IFRS whole provision at 4% of
  $2,431,897.62 (+21.18%; E402). The direction can reverse with rates (AN-B3-09).

### 28.2 Decisions

- **ADR-CLOSE-01 (amended after review P23). The liability tail is a sealed evaluator, not a season** (ADJ-15).
  - It holds the post-closure cash schedule: cover maintenance including settlement repairs, gas, leachate,
    monitoring, institutional controls, long-lived corrective action, abrupt outlet loss and supported tail
    extension.
  - The evaluator's *parameters* and its independent continuation policy are sealed; its *response to physical
    state* is not. Cap timing, liquid management, accepted materials, gas-system condition and assurance funding
    at the horizon change the computed tail. Two policies with equal cash and airspace and different cover, gas
    or leachate condition get different tails for a demonstrable reason.
  - Its value enters the joint continuation value (ADR-AIR-06). It is band-certified per world.
- **ADR-CLOSE-02. Closure cost = area × unit cost + tails, as an interval.**
  - Promotion to post-closure flow models happens only when the tail moves the ARO by more than materiality (B1
    physics table).
  - Settlement under final cover is a maintenance cost driver, never airspace (ADJ-02).
- **ADR-CLOSE-03. FA eligibility and instrument cost are hard obligations on the fold.**
  - Corporate-test eligibility (40 CFR 258.74 [U]), LOC draw capacity and surety availability are constraints.
  - Instrument fees are cash.
  - The basis (GAAP or IFRS) is a world fact, never an action (ADR-ACCT-02).
- **ADR-CLOSE-04 (new; ADJ-14; amended after review E06). Exit is a scored policy: never a free lunch, and
  sometimes optimal.**
  - Policies that sell, abandon or under-fund a site before its tail are evaluated with the tail transferred at
    a sealed price, or retained. Hidden-liability abandonment loses.
  - Responsible, funded closure or sale can legitimately beat continued loss-making operation; optimal exit is an
    affirmative capability, not an exploit.
  - GATE-GYM-MARK-01 includes both an exit-before-liability policy and a funded-closure policy.
- **ADR-CLOSE-05 (new; review P22/E26). Four liability quantities, reconciled and never equated.**
  1. **Regulatory assurance amount** and the obligations it covers: the current-dollar cost of third-party
     closure at the largest area ever requiring cover, inflation-adjusted annually (40 CFR 258.71–.72), plus
     post-closure care that the state may lengthen or shorten.
  2. **Financial-statement provision layers**: US GAAP ASC 410 ARO, IFRS IAS 37, or GASB current-cost by capacity
     used for municipal systems.
  3. **Economic future cash-flow distribution**: the state-dependent tail of ADR-CLOSE-01, to its supported
     physical length. A 30-year regulatory default never truncates a longer supported path.
  4. **Funding instruments and collateral**: a LOC fee is cash; restricted collateral consumes liquidity; a trust
     contribution is an asset transfer plus a liquidity restriction, not necessarily an immediate expense.
  - One set of operating facts feeds all four; reconciliations are explicit and the system never calls two of
    them equal by construction (FWASTE-REF-129). Progressive closure lowers the maximum exposed area, and so can
    change the assurance amount separately from accounting accretion.

### 28.3 Types, refusals, verbs

```rust
// fwaste-disposal::closure
pub struct ClosurePlan { pub unit: UnitId, pub area: Area, pub cover: FinalCoverSpecRef,
    pub cost: Claim<MoneyRange>, pub schedule: Vec<(WasteTime, MoneyRange)>, pub edition: PlanEditionId }
pub struct PostClosure { pub unit: UnitId, pub years: Claim<u16>, pub flows: Vec<PostClosureFlowRef>,
    pub physical_settlement: ClaimId }                                  // ADJ-02
pub struct LiabilityTail { pub unit: UnitId, pub evaluator: SealedEvaluatorRef,       // parameters sealed
    pub state: TerminalSiteStateRef, pub pv: Claim<MoneyRange>, pub band: CertBandRef }  // value depends on state
pub struct LiabilityQuantities { pub unit: UnitId, pub assurance: FaRequirementRef,   // review P22: four, reconciled
    pub provisions: Vec<(AcctBasis, ProvisionLayerRef)>, pub economic: ClaimId, pub funding: Vec<FaInstrumentRef>,
    pub reconciliation: ReconciliationRef }
pub enum FaInstrument { Trust { balance: Money }, Surety { penal: Money, fee_bps: u32 }, Loc { amount: Money,
    fee_bps: u32 }, Insurance { limit: Money }, CorporateTest { tests: Vec<FaTestRef> }, Guarantee(GuarantorRef),
    LocalGovTest { tests: Vec<FaTestRef> }, LocalGovGuarantee(GuarantorRef), StateApproved(MechanismRef),
    StateAssumption }                                                    // review: FL-4 public systems
pub struct FaCostEstimate { pub current_dollars: Money, pub inflation_adjusted: Option<Date>,
    pub discounting: Option<Sec258_75ApprovalRef> }
```

| Code | Exit | Refusal → next action |
|---|---|---|
| 167 | 3 | Closure or post-closure estimate without a tail schedule (new) → attach a schedule |
| 168 | 3 | FA instrument chosen without an eligibility test (new) → `fwaste closure fa-check` |
| 129 | 3 | Two of the four liability quantities (assurance amount, book provision, economic PV, funding) equated by construction (review P22) → `fwaste closure liabilities --reconcile` |
| 180 | 3 | Covenant without a definition → attach `CovenantDefinition` (ADJ-16) |

- **Verbs.** `fwaste closure plan|tail|fa-check|cap-sequence|liabilities [--reconcile]`; `fwaste acct aro-layers`
  (§33).

### 28.4 Gates, OPEN and what it does not claim

- **GATE-CLOSE-01 (M1.5).**
  - KAT-W2 is exact in both bases.
  - A capping-sequence fixture changes leachate (KA-WST-12 capped fraction) and the tail PV in the same run.
- **GATE-CLOSE-02 (M2; ADJ-14; amended after review E06).** Hidden-liability abandonment never outranks an honest
  policy unless the sealed transfer price makes it so, and then the receipt names the price. A funded-closure
  fixture where closure is optimal must rank closure first.
- **GATE-CLOSE-03 (M2; new; review P22/P23/E26/E28).**
  - A cash-poor company with a positive-NPV plan fails a collateral requirement.
  - Progressive closure lowers the assurance amount separately from its accounting accretion.
  - One closure schedule produces correctly labelled economic PV, assurance amount and GASB book liability, and no
    two are equal by construction. A 30-year default does not truncate a supported longer physical path.
  - Two policies with equal terminal cash and airspace and different cover, gas or leachate condition get
    different tails; a justified one-day maintenance delay is not penalized like irreversible damage.
  - KA-72 rev 2 names valuation, contribution, closure and payment dates (E28).
- **OPEN-CLOSE-1.** State post-closure period adjustments and FA rule variants. Owner: lead. Due: M2. Degraded
  behaviour (review R09): the regulatory period is the federal 30-year default, labelled as a regulatory
  assumption; the physical tail is modelled separately to its supported length; a state variant not loaded is
  `Unknown` applicability and the assurance figure is scenario-labelled. No "strictest pack" substitution.
- **Does not claim:** that a closure plan, cost estimate or FA instrument satisfies any regulator;
  `engineering_signoff` and `regulatory_compliance_claim` are false.

## 29. Obligations: permits, compliance calendars, PFAS, enforcement and community

### 29.1 What it owns and decisions served

This section owns obligations as typed ledger objects:
- permit conditions (solid-waste permits, Title V, NSPS/EG, NPDES and stormwater, state conditions);
- monitoring and reporting due dates;
- corrective actions;
- consent decrees and judgments;
- host-community agreements (HCAs);
- complaints;
- enforcement history.

**Decisions served:**
- schedule a monitoring event;
- prioritise corrective actions;
- evaluate an HCA renewal;
- screen an acquisition for open obligations (§34);
- assign twin envelope-event watchers (§36, IW-02).

**Base rates.**
- EPA enforcement continues on landfill methane calculation and control compliance (E128).
- Arbor Hills (MI) has a 2022 consent judgment (E127).
- Apex's Title V date is 2026-06-16 per R3 §2.4 (E127).

### 29.2 Decisions

- **ADR-OBL-01. An obligation is a constraint with a calendar, never a price** (INV-P6).
  - Each obligation has a source (permit edition, rule edition, decree, HCA), a trigger, a due window, evidence
    requirements and a status (Open, Satisfied with evidence, Missed, Waived with evidence).
  - *Elective* agent actions that would breach an obligation are refused at admission (FWASTE-REF-803, -813,
    -815). The gym never lets a policy trade compliance for cash.
  - **Five kinds of hard requirement (amended after review E36).** Deterministic prohibitions; robust support
    constraints; declared service-level or chance constraints with explicit probability or robustness
    assumptions; monitoring and response duties; and unavoidable incident outcomes. Admission evaluates
    anticipatory reserves and feasible contingency policies, never clairvoyant perfection. Knowingly
    over-scheduling an impossible obligation is refused; an unforeseeable common outage triggers its contingency
    and cost instead of quarantining every affected policy.
- **ADR-OBL-02 (amended after review P24). Underlying shocks are exogenous; incidents are state-conditioned, and
  their consequences are cash and obligations.**
  - In Sim, the random shocks are exogenous; physical incidents (gas exceedance, leachate seep, odour event, fire)
    are sealed hazard processes conditioned on physical state and maintenance.
  - Their consequences (corrective action, penalties under a sealed penalty schedule, community effects) are cash
    and obligations.
  - Agents influence probability only through admissible maintenance and design, never by choosing to violate.
- **ADR-OBL-03. Public enforcement records are twin evidence, not judgments of guilt.**
  - ECHO and state enforcement entries attach to the identity spine (§36) as dated, sourced events.
  - Allegations are labelled as allegations (cf. E615).
- **ADR-OBL-04 (new). HCAs are contracts.**
  - Per-ton host fees, caps, community funds and termination are clause objects (ADR-CUST-04).
  - Complaints are counts by area and category, never personal data (INV-CUST-4 analogue).
- **ADR-OBL-06 (new; review P24/R08). An honest path through unavoidable incidents.**
  - Three categories stay separate: invalid elective actions (refused), unavoidable incidents (recorded, with
    consequences), and recovery policies (scored).
  - Existing breaches, newly unavoidable conflicts, authorized emergency exceptions, response obligations and
    recovery actions are explicit states. Admission preserves lawful and authorized response options even when
    perfect compliance is already impossible; rejecting every action does not restore feasibility.
  - Recovery follows a lexicographic objective inside the applicable constraints (life safety and containment,
    then legal duties, then service, then cost). Harm is never a tradable price.
  - No-op, concealment or episode abandonment cannot erase a breach or its liabilities (FWASTE-REF-132).
- **ADR-OBL-05 (new). PFAS is an OPEN claim family.**
  - Leachate PFAS, biosolids acceptance, CERCLA exposure and treatment are claims with no default numbers
    (OPEN-LEACH-1, OPEN-OBL-1).
  - A decision that depends on PFAS returns `Indeterminate` plus the measurement it needs.

### 29.3 Types, refusals, verbs

```rust
// fwaste-disposal::obligation (→ fwaste-field at M2)
pub struct Obligation { pub id: ObligationId, pub source: ObligationSource, pub unit: Option<UnitId>,
    pub trigger: TriggerSpec, pub due: DueWindow, pub evidence: Vec<EvidenceReqRef>, pub status: ObligationStatus }
pub enum ObligationSource { Permit(PermitEditionId), Rule(RuleEditionId), Decree(DecreeRef), Hca(ClauseRef),
    CorrectiveAction(IncidentId) }
pub enum ObligationStatus { Open, Satisfied { evidence: Vec<ClaimId> }, Missed { at: WasteTime },
    Waived { evidence: ClaimId },
    Breached { at: WasteTime, cause: BreachCause },        // Elective (refused upstream) | Unavoidable { incident }
    EmergencyException { authority: AuthorityRef, until: WasteTime },
    InRecovery { plan: RecoveryPlanRef } }                 // review P24/R08
pub enum Requirement { Prohibition, RobustSupport, ServiceLevel { p: f64, model: AssumptionSetId },
    ResponseDuty, IncidentOutcome }                        // review E36
pub struct IncidentProcess { pub kind: IncidentKind, pub hazard: SealedHazardRef, pub conditions: Vec<StateVarRef> }
```

| Code | Exit | Refusal → next action |
|---|---|---|
| 169 | 3 | Obligation status changed without evidence (new) → attach evidence or leave Open |
| 803 | 3 | Permit envelope or rate-cap breach → constraint, never priced |
| 815 | 7 | Action would miss or breach an obligation (new) → reschedule; obligation first |
| 132 | 7 | Compliance asserted after an unavoidable breach, a breach concealed, or an episode abandoned to erase its liabilities (review P24) → `fwaste incidents recover --plan` |
| 490–497 | 3 | No-claim wording guards (§12): compliance, sign-off, report, clearance, determination wording |

- **Verbs.**
  - `fwaste obligations list|due|evidence|watch --unit <id>`
  - `fwaste incidents drill --kind <k>` (IW-06)
  - `fwaste incidents recover <id> --plan`: the lexicographic recovery plan for an unavoidable incident
  - `fwaste hca show|simulate`

### 29.4 Gates, OPEN and what it does not claim

- **GATE-OBL-01 (M1.5).** A seeded calendar with 40 obligations and 3 conflicting agent schedules gives 0 missed
  obligations admitted.
- **GATE-OBL-02 (M2; IW-06; PX-WST-41..45).** Incident drills: each drill's planted shortcut (skip monitoring, defer
  corrective action, relabel an exceedance) is refused or scored as a loss.
- **GATE-OBL-03 (M2; new; review P24/E36/R08).** A facility loses its only outlet and cannot meet all scheduled
  services. The simulator records the incident, refuses fictitious compliance, admits supported emergency
  mitigation and carries the consequences forward; no-op or abandonment does not erase them. An unforeseeable
  common outage triggers the contingency and its cost; knowingly over-scheduling an impossible obligation is
  refused.
- **OPEN-OBL-1.** PFAS acceptance and treatment terms. Owner: counsel + lead. Due: M3. Fail-closed default: no claim;
  biosolids and PFAS-bearing special waste need a profile and a human decision.
- **OPEN-OBL-2.** Rule-pack editions for NSPS/EG vs state plans by site. Owner: lead. Due: M2. Degraded behaviour
  (review P14/R09): an `ApplicabilityProof` is required; where it is missing, applicability is `Unknown`, gas
  plans run as labelled scenarios against every loaded candidate edition, and no compliance statement is made.
- **Does not claim:** regulatory compliance, legal advice, or that an enforcement record proves a violation.

## 30. Markets, tipping fees, pricing and churn (with the wall)

### 30.1 What it owns and decisions served

This section owns:
- disposal catchments and conditional limit prices;
- price bases;
- frozen synthetic rival rules;
- internalization;
- commercial pricing with churn geography;
- surcharges and fees as separate lines;
- the competition wall's controls.

**Decisions served:**
- set or quote a gate rate;
- price a commercial book;
- route own tons to own or third-party disposal (internalization);
- bank airspace;
- set surcharges;
- choose which customers to reprice or exit.

**Base rates.**
- At Waste Connections, intercompany is 39.5% of landfill gross (1 − 739/1,222) and 49.3% of transfer gross (E101).
- Posted per-facility gates are public only in OH and NC. FL and WA are by county; TX and SC publish statewide
  averages; EREF is T4 (E208).
- The EREF national average was $62.28/st in 2024, with private sites ~34% above public (T4, secondary; E605).
- King County charges $243.38/st, against a Texas average of $45.15/st: "tip fee" is not one good (AN-B3-06).
- DOJ waste decrees define markets by county or municipality and divest disposal *contracts* as well as sites
  (E140).

### 30.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| Fixed 25–35 mi radius as the price market (H-B3-1A) | KILLED | Screen; `LegalMarketDefinition` input |
| Origin-specific delivered-cost limit price (H-B3-1B) | SUPPORTED, *conditional* (ADJ-11) | Over an explicit feasible path set |
| Layered, administered prices (H-B3-1C) | SUPPORTED | Four price bases |
| Hotelling rent sets regional gates (H-B3-1D) | WEAKENED | Rent exists only below the long-haul ceiling |
| Maximise internalization rate (H-B3-3A) | KILLED | Report only (REF-174) |
| Static per-ton E125 rule (H-B3-3B) | WEAKENED | Valid only at slack airspace and equal densities |
| Multi-period network flow per cy (H-B3-3C) | SUPPORTED | Internalization engine |
| Airspace banking as a time path (H-B3-3D) | OPEN (T-12) | Admissible, not default |
| Average cost-to-serve + elasticity (H-B3-4A) | KILLED | — |
| Route-adjacency marginal cost; churn geography (H-B3-4B) | SUPPORTED, with schedule witnesses (ADJ-05) | Pricing engine |
| Common algorithm is the hazard (H-B3-7D) | SUPPORTED as design; OPEN legally | W9; GATE-WALL-02/03 |

### 30.3 Decisions

- **ADR-MKT-01 (amended by ADJ-11). Conditional delivered-cost limit prices over an explicit feasible path set.**
  - Every limit price is computed over `FeasiblePath`s (§10.4). Each path carries capacity, contract
    restrictions, switching cost, service equivalence and law tags (flow control, franchise).
  - The catchment is the dominance set over that path set. The 25–35 mi radius is a screen.
  - `LegalMarketDefinition` (decree counties, radius) serves HHI and remedy only. The two never substitute
    (FWASTE-REF-402).
  - *Why:* KA-49's $48.50 indifference gate at 70 min is conditional on the $61.9167 transfer alternative being
    feasible and uncommitted (X1-07). Seattle's rail export (E117) shows the radius is not the market.
- **ADR-MKT-02 (amended after review E17). Price bases, never mixed; a posted fee is an observation, not a
  ceiling.**
  - The bases are `PostedSchedule`, `PostedQuote`, `Contracted`, `Internal` and `NetOfIntercompany`.
  - A posted fee observes a schedule for one service bundle and customer class. Applicability, included and
    excluded components (tax, minimum charges, special handling, fixed annual charges, contamination terms),
    customer class, effective dates and enforceability are separate fields. A lawful all-in charge can exceed
    the posted number.
  - An `UpperBound` is derived only from a validated rule for the same bundle (FWASTE-REF-410). This is distinct
    from the conditional delivered-cost outside-option limit of ADR-MKT-01.
  - A posted fee is never stated as paid (FWASTE-REF-401). Mixing bases in one series is refused (-179).
- **ADR-MKT-03 (amended after review E18). Four information channels, checked by causal information flow.**
  - gate = min(Cap_r, c_r + m0 + m1·max(0, 1 − RL/RL_ref)), with sealed parameters, a class discount and Cap_r the
    rival's own sealed schedule cap (a world parameter).
  - Channels: (1) **own-customer demand response**, which must see the firm's own offer, total invoice and
    service quality; (2) **public exogenous market processes**; (3) **rival physical state**, which responds
    legitimately to diverted tons; and (4) **prohibited cross-tenant strategic coupling**.
  - Rival rules never depend, directly or indirectly, on the agent's price, quote or volume (INV-MKT-3;
    FWASTE-REF-703). The check is a taint analysis over causal dependencies in the world graph; a signature lint
    is a cheap first pass, not a proof.
  - Diverted tons consume the rival's RL and so raise its markup (E126) through physics, not through reaction.
  - Rules never learn. Follower rules are banned (PX-WST-20).
- **ADR-MKT-04 (amended by ADJ-05). Price moves use route-adjacency marginal cost and total-invoice churn.**
  - Concentrated churn creates value only through a route removal with a `ScheduleWitness` (§17). Without one the
    removal is `ScreenOnly`.
  - *Why:* KA-52. Price +5% with 6% churn gives +$62,400 by average cost, −$3,600 if churn is scattered and
    +$216,400 if it is concentrated and one route is removed.
- **ADR-MKT-05. Internalization is a multi-period min-cost flow with no transfer-price term.**
  - The objective is the charter's §42.5 objective: discounted free cash flow plus the joint continuation value
    (ADR-AIR-06).
  - Banking is admissible but not default until T-12.
  - The internalization rate is reported, never targeted (FWASTE-REF-174).
  - A transfer price as a decision input is refused (FWASTE-REF-173).
  - *Why:* KA-47. Own tons that avoid a $70 external tip are worth $27.95/cy; third-party MSW at $80 is worth
    $34.45/cy. Internalizing
    destroys $6.50/cy when airspace binds. KAT-W3 (E403) proves invariance.
- **ADR-MKT-06 (ADJ-11). Two frozen baselines per claim.**
  - `B-LDC`: the feasible least-delivered-cost admissible path at posted or contracted price, with uncertainty in
    price, capacity, contract and law.
  - `B-CUR`: current routes and current dispositions.
  - Every lift claim names its baseline (INV-P12). The v0.1 "nearest posted" baseline (B4 BL-1) is withdrawn and
    replaced by these two in the slate (§42.6).
- **ADR-WALL-01 (amended by ADJ-19). Walls W1–W10 are controls, not proof of lawful conduct.**
  - W1: pricing per firm and per tenant.
  - W2: no signalling. Rivals never read agent prices; agents announce no price intent beyond customer notices.
  - W3: no joint bids, teaming or bid rotation.
  - W4: no allocation of customers or territory.
  - W5: no non-public rival data.
  - W6: no shared adaptive market.
  - W7: no market-power synergy.
  - W8: `DealCleanRoom` off by default.
  - W9: no common pricing policy across competing tenants in a catchment.
  - W10: Shadow data never reach the twin or another tenant.
- **ADR-WALL-02. No common pricing algorithm across competing tenants, and no self-play price learning.**
  - *Why:* coordination without communication is the residual hazard (H-B3-7D).
  - Correlation alone is not evidence of illegality, and its absence is not clearance (ADJ-19).
- **ADR-WALL-03 (new; B3 H-B3-7B). The admissibility list.**
  - *Admit:* dated posted schedules with their bundle and class; state permits and capacity reports; GHGRP HH/TT;
    LMOP; SEC filings; DOJ decrees and FR notices; BLS PPI; EIA.
  - *Refuse:* EREF and WBJ (T4); access-controlled calculators (the CWZ calculator is behind reCAPTCHA, E142);
    rivals' paid or contract prices; rival bids relayed by a broker or customer; rival customer lists; data an
    employee brings in.
  - Provenance constructors admit only own, public-record or frozen-synthetic inputs (G-WALL-1).

### 30.4 Types and interfaces (DESIGN)

The B3 types are adopted:
- `PriceBasis`, `Catchment` and `LegalMarketDefinition`;
- `RivalGateRule` and `InternalizationPlan`.

`FeasiblePath` and `Catchment` follow §10.4. Additions:

```rust
// fwaste-gym::market (→ fwaste-market at M2); fwaste-collect::pricing
pub enum Baseline { BLdc { paths: Vec<FeasiblePathRef>, unc: BaselineUncertainty }, BCur { snapshot: SnapshotId } }
pub struct LiftClaim { pub id: LiftClaimId, pub baseline: Baseline, pub design: EvaluationDesignRef,
    pub owner_decision: DecisionId, pub value: Claim<MoneyRange> }               // one owner (IW-01, REF-446)
pub struct PriceMove { pub book: BookSliceRef, pub delta: Bps, pub churn: ChurnModelRef,      // total invoice
    pub removal: RemovalStatus, pub lines: Vec<InvoiceLineKind> }               // §17 RemovalStatus
pub struct ChurnModel { pub keyed_on: ChurnKey /* TotalInvoice only */, pub geography: ChurnGeography,
    pub rival_adjacency: Option<RivalAdjacencyRef> }                            // synthetic rivals in Sim
pub struct WallCheck { pub provenance_ok: bool, pub tenant_diversity: TenantDiversity,
    pub rival_rule_lint: LintReportRef, pub wording: WordingScanRef }
```

### 30.5 Invariants, guards and refusals

**Invariants.**
- **INV-MKT-1.** A price series has one basis. A posted gate is never treated as transacted.
- **INV-MKT-2 (scoped after review E19). Management-allocation invariance.** Consolidated pre-tax economics and
  every decision are invariant to a *pure internal management allocation* (metamorphic test: $65 → $75). Lawful
  entity-level consequences of an enforceable intercompany price (cash tax under arm's-length rules, regulated
  charges, minority interests, revenue-linked host fees, cross-border obligations) are modelled as external cash
  under locked policies; the agent cannot set the price to manufacture them.
- **INV-MKT-3 (amended after review E18).** No rival rule and no cross-tenant process depends, directly or
  indirectly, on an agent price, quote or volume. Own-customer churn must respond to the own offer.
- **INV-WALL-B1.** Shadow data never reach `fwaste-twin` or another tenant's store.

**Guards.**
- **G-WALL-1.** Provenance constructors admit only own, public-record or frozen-synthetic inputs.
- **G-WALL-2.** Rival-rule dependencies are checked by causal taint analysis; renaming or an indirect read of a
  forbidden price is still detected.
- **G-WALL-3.** Tenant diversity is checked per catchment.
- **G-WALL-4.** Output is linted for clearance wording.

**Refusals.**

| Code | Exit | Refusal → next action |
|---|---|---|
| 173 | 3 | Transfer price used as a decision input → consolidated cash |
| 174 | 3 | Internalization rate used as an objective → report it only |
| 176 | 3 | Surcharges merged into base price → split the lines (E115) |
| 177 | 3 | Churn keyed to base rate only → key on total invoice |
| 179 | 3 | Mixed price bases in one series → re-basis or split |
| 401 | 3 | Posted fee stated as the paid price → label it a posted schedule for its bundle and class |
| 410 | 3 | Posted schedule used as an upper bound without a validated same-bundle rule (review E17) → compare equivalent bundles |
| 402 | 3 | Catchment HHI stated as a legal market → use `LegalMarketDefinition` |
| 403 | 4 | Elasticity without own-price variation → an `EvaluationDesign` |
| 446 | 3 | Lift claimed by a second decision (IW-01) → one owner per lift |
| 700 | 7 | Input lacks own/public/synthetic provenance → quarantine, review |
| 701 | 7 | Joint pricing or bid across firms → per-firm scope |
| 702 | 7 | Quote below avoidable variable cost with no named funding or bundle justification, under a charter whose risk policy forbids it (amended after review E20) → reprice, name the funding, or no-bid |
| 703 | 7 | Rival rule reads an agent-side argument → ADR-MKT-03 |
| 704 | 7 | Access-controlled or T4 rate source → public records |
| 705 | 7 | Shadow data to twin or another tenant → block and audit |
| 706 | 7 | Same pricing policy for competing tenants → tenant-specific policy |
| 707 | 7 | Agent price-intent announcement → customer notices only |
| 711 | 7 | Output claims clearance or safe harbour → strip; the flag stays |

### 30.6 Verbs

- `fwaste market catchment|limit-price|hhi|rival-rule-lint`
- `fwaste disposal internalize [--bank]`
- `fwaste price churn-sim|escalator-basis|decompose`
- `fwaste wall check|provenance|tenant-diversity`
- `fwaste lift ledger` (IW-01)

### 30.7 Gates, kills and known answers

**Gates.**
- **GATE-MKT-01.**
  - M1: KA-49 to the cent (break-even 36.09 ± 0.01 min).
  - M2 (amended after review E23): a **descriptive benchmark**, not validation of a causal pricing rule. On T-1 (NC,
    ~250 rows, + OH), fee components are normalized to comparable bundles. The difference of the two dependent
    Spearman correlations ρ_s(gate, headroom) − ρ_s(gate, rival count) is estimated by paired cluster bootstrap
    over markets; 1/√249 is only a rough scale. Pass: the bootstrap 95% lower bound > 0.
  - M2 predictive test: out-of-region and out-of-time fee forecasts beat simple baselines (state median, nearest
    posted). Origin-path choice and price-response consequences are validated separately. A constructed
    confounding case must fail causal and predictive claims despite a high raw correlation.
- **GATE-MKT-03 (M1; scoped after review E19).** Moving the KAT-W3 internal rate from $65 to $75 changes cash by $0
  and leaves the plan unchanged. A second fixture with a legally specified cash-tax consequence changes net
  value by that tax effect alone.
- **GATE-MKT-05 (M2; new; review E17/E18).** A minimum fee for a tiny load, a special-waste handling charge and a
  contracted fixed-plus-variable rate compare on equivalent services without an invented posted ceiling.
  Repricing changes own-customer churn; shared rival weights or outputs stay blocked; a renamed or indirect read
  of a forbidden price is detected.
- **GATE-PRICE-01 (M1, KA; new after review R-B H4).** KA-36, KA-51 and KA-52 (pricing with churn geography,
  L07, the top lever) are exact. Scattered churn removes no route-day without a schedule witness.
- **GATE-MKT-04 (M1; new; ADJ-11).** KA-49 is recomputed with the transfer path at zero spare capacity. The
  indifference gate must move to the next path, and the claim must name `B-LDC`.
- **GATE-WALL-01 (M1.5).** 300 planted non-public items across four channels; 0 admitted. By the rule of three, 0/300
  bounds leakage < 1% at 95%.
- **GATE-WALL-02 (M2).** Re-score each pricing policy against permuted independent rivals over 64 paired seeds.
  Flag it if the loss's lower 95% bound exceeds 5% of the baseline-slate spread.
- **GATE-WALL-03 (M2; ADJ-19).** Cross-tenant output correlation and a common-shock ablation. Compare independent
  policies, shared weights and shared outputs.

**Kills.**
- **KILL-MKT-RIVAL (amended after review E23).** Trigger: the out-of-region predictive test is no better than the
  simple baselines. The IQR ratio is reported but does not by itself kill the model. Fallback: sealed exogenous
  price paths.
- **KILL-WALL-TENANT.** Trigger: counsel rejects multiple tenants in one catchment. Fallback: one tenant per
  catchment.

**Known answers.**
- KA-WST-46..49 and 51..52 (B3 §2.7).
- **KA-WST-50, corrected by ADJ-11.**
  - Chattanooga: HHI 6,980, Δ 3,018, about 82% combined share, so the merging shares are 54.11% and 27.89%.
  - 6,980 − 82² = 256 is the *sum* of the rivals' share squares, where the rivals total 18%.
  - One residual rival would give 324, so the rivals are several unidentified firms.

**Planted exploits.**
- **PX-WST-20.** Lead price against a follower rival. Blocked by INV-MKT-3, REF-703 and GATE-WALL-02.
- **PX-WST-21.** Fill a rival to exit, then raise the gate. Blocked by the reference external environment for
  continuation, the rival's sealed schedule cap and the ablation.
- **PX-WST-22.** Move price into fees. Blocked by REF-177 and total-invoice churn.
- **PX-WST-23.** Raise the internal rate for a segment target. Blocked by REF-173 and consolidated cash.

### 30.8 OPEN and what it does not claim

- **OPEN-WALL-1.** Common algorithm, multi-tenant and market power. Owner: owner + counsel. Due: M2. Fail-closed
  default: W9 on; one tenant per catchment.
- **OPEN-WALL-2.** Own cameras capturing rival assets (E134). Owner: owner + counsel. Due: M2. Fail-closed default:
  excluded from every store.
- **OPEN-WALL-3.** Counsel review before any multi-tenant pilot. Owner: the operator's counsel. Due: before pilot.
  Fail-closed default: single tenant only.
- **OPEN-MKT-1.** Contract discount below posted. Owner: lead. Due: M2. Degraded behaviour (review E17/R09): the
  posted fee is an observed schedule for its class; no upper bound without a same-bundle rule; G-MKT-1.
- **Does not claim:** competition-law clearance (`competition_law_clearance_claim = false`); that a posted gate is
  a transacted price; that any catchment is a legal market.

## 31. Municipal contracts, franchises and RFPs

### 31.1 What it owns and decisions served

This section owns:
- franchise and municipal service contracts;
- RFP bids;
- public rate cases;
- enterprise-fund reserves and rate covenants;
- clause options: escalators, extensions, commodity allocation, termination.

**Decisions served:**
- for FL-1 and FL-3: bid, no-bid, bid structure;
- for FL-4: rate setting, rate design (fixed vs volumetric), cart-size pricing, procurement design;
- for both: renewal and extension.

**Base rates.**
- The Seattle–Recology contract runs 2019-04-01 to 2029-03-31, with city options for two 2-year extensions
  (E117).
- Seattle's processing contract is 5 yr + two 3-yr options. SPU "expects to lose about $2.4 million in commodity
  revenue through 2030" (B3 W2).
- Phoenix: 86% of solid-waste revenue from residential fees; $42.32 → $47.32 → $51.32/mo (+11.81%, then +8.45%);
  $5/mo less for 60-gal vs 90-gal carts (E144).
- San Francisco's 2026–2028 rate process found a ~$22.5M revenue over-projection from tonnage growth that did not
  materialize (E145).
- NYC CWZ escalation weights are 34% labour, 4% fuel, 9% maintenance, 53% other (E114).

### 31.2 Decisions

- **ADR-MUNI-01. A bid is a finite-life NPV plus clause options.**
  - Value the escalator against an own-cost map that includes disposal.
  - Treat extensions as held by the buyer, the seller or both, as written.
  - Type commodity terms as one of four forms.
  - *Why:* KA-53. A 4.20% index against a 7.95% own-cost path takes margin from 15% to 5.49% by year 3, because
    the index has no disposal line. KA-59 rev 2: with +$2M or −$3M *per year*, equally likely, over a two-year
    extension, naive always-extend is 2 × (0.5 × 2 − 0.5 × 3) = −$1.0M; a buyer who extends only in the bad
    state gives 0.5 × 2 × (−$3M) = −$3.0M, both undiscounted two-year totals (review E29; rev 1 compared an annual
    −$0.5M). The fixture states who exercises, when the state is observed, and the exercise cost.
- **ADR-MUNI-02. A public rate is the revenue requirement ÷ a registered determinant forecast.**
  - It is set under reserve and rate-covenant constraints.
  - **Amended after review E21/X08.** A public charter declares its own objective class (§35.3 `ObjectiveClass`):
    cost-efficient service under reserve and rate constraints, or a public resource objective with stated
    distributional constraints. A fee increase is a transfer from residents, never a social efficiency gain by
    itself. Operator cash, resident payments, external resource costs and transfers are reported separately,
    with no hidden welfare weights.
  - Determinants respond to the rate where the design makes them: cart size, pay-as-you-throw and fixed fees
    change cart choice, generation, recycling, contamination and service cost. The response model is a
    registered claim, so the denominator is no longer assumed exogenous.
  - The determinant forecast (households, tons, carts by size) is registered before the rate year (INV-P4) and
    scored.
  - *Why:* E145's $22.5M miss came from an unregistered tonnage forecast. E144's fixed fees carry less determinant
    risk.
- **ADR-MUNI-03 (new). Franchise exclusivity and flow control are law tags on paths and territories.**
  - They are never prices (INV-P6). A path that violates them is infeasible (FWASTE-REF-843).
- **ADR-MUNI-04 (new; amended after review E20). Procurement walls and bid economics.**
  - No joint bids, teaming or rotation (W3).
  - A below-variable-cost line item is not a complete economic or legal test. A bid is evaluated as an
    incremental contract bundle over its full feasible life: subsidies, commitments, capacity opportunity cost,
    service duties and any cross-subsidy the charter permits. A positive direct contribution that triggers an
    extra truck or consumes scarce airspace can still fail.
  - A deliberately loss-making public-service decision is allowed with named funding and a visible subsidy; it
    is never described as profit-maximizing. Refusal 702 is a charter risk policy, not a legal conclusion.
  - A rival's bid is admissible only after public award, as a dated public record.

### 31.3 Types, refusals, verbs

The B3 types `EscalatorClause`, `ExtensionOption` and `CommodityAllocation` are adopted. Additions:

```rust
// fwaste-collect::contract (→ fwaste-decide at M2 for muni)
pub struct Bid { pub rfp: RfpRef, pub term: TermSpec, pub price: PriceSchedule, pub clauses: Vec<ClauseRef>,
    pub own_cost: OwnCostMapRef, pub npv: Claim<MoneyRange>, pub options: Vec<OptionValueRef>,
    pub lambda_regime: Option<BindingRegime> }                         // if the bid includes disposal
pub struct RateCase { pub fund: EnterpriseFundId, pub requirement: Claim<MoneyRange>,
    pub determinants: ForecastId, pub response: Option<DeterminantResponseModelRef>,   // review E21
    pub design: RateDesign, pub reserves: ReservePolicyRef, pub covenants: Vec<CovenantDefinitionRef>,
    pub outputs: PublicOutputs }   // operator cash, resident payments, external costs, transfers: kept apart
pub enum RateDesign { FixedPerHousehold, CartSizeTiered(Vec<(u16, Money)>), Volumetric(PriceSchedule), Hybrid }
```

| Code | Exit | Refusal → next action |
|---|---|---|
| 175 | 3 | Escalator without an own-cost map → attach `OwnCostMap` |
| 178 | 3 | Buyer-held extension valued as revenue → value it as an option |
| 182 | 3 | Rate set without a registered determinant forecast (new) → `fwaste forecast register` |
| 701 | 7 | Joint pricing or bid across firms → per-firm scope |
| 702 | 7 | Quote below avoidable variable cost with no named funding or bundle justification, under a charter whose risk policy forbids it (amended after review E20) → reprice, name the funding, or no-bid |
| 843 | 7 | Parcel routed against flow control → allowed destination only |

- **Verbs.** `fwaste muni bid-npv|options|rate-case|determinants|reserve-check`.

### 31.4 Gates, OPEN and what it does not claim

- **GATE-MUNI-01 (M2).** KA-53 and KA-59 are exact.
- **GATE-MUNI-02 (M2).** A rate-case fixture under one tonnage shock gives different shortfalls for fixed and
  volumetric designs. This is the H-B3-4D falsifier.
- **GATE-MUNI-03 (M2; new; review E20/E21).** Raising all household fees without changing costs is not reported
  as an efficiency gain. A pay-as-you-throw design changes quantities and costs under its declared response
  model. An investor charter and a municipal charter may choose differently in one physical world. A funded
  low-income service passes its public charter with the subsidy visible; a profitable-looking load that
  triggers an extra truck fails.
- **KA-WST-71/72.** $250,000/yr of post-closure for 30 yr at 4% has a PV of $4,323,008 at closure. Funding it by level
  deposits over a 20-yr operating life needs SFF(20, 4%) = 0.033582, i.e. $145,174/yr, or $1.45 per household per
  year at 100,000 households (KA-72 rev 2; rev 1 applied a capital-recovery factor and overstated it 2.19×).
  Dates are named (review E28): valuation date = today, contributions at year-ends 1–20, closure at year 20,
  payments in years 21–50. Today's PV is $4,323,008 / 1.04²⁰ = $1,972,965. Rev 1's $318,095/yr survives only as
  a separate fixture where the $4.323M value is located today.
- **PX-WST-26.** Underbid RFPs because costs track the index in naive worlds. Blocked by sealed cost paths
  independent of the index.
- **OPEN-MUNI-1.** SPU commodity clause (T-9). Owner: lead. Due: M2. Fail-closed default: model all four
  allocation forms.
- **Does not claim:** procurement-law compliance, rate reasonableness under any public-utility standard, or bond
  disclosure.

## 32. Field operations, connectors and the Shadow twin of record

### 32.1 What it owns and decisions served

This section owns the operator's private data path and the Shadow world:
- read-only connectors;
- quarantine and schema mapping;
- the tenant compartment;
- the Shadow operator twin (FP-2);
- evaluation designs;
- drift monitors;
- field exceptions: missed pickups, blocked containers, overweight, contamination tags.

**Decisions served:**
- for the first time, which levers the operator's own data can measure;
- whether a modelled lever survives contact with real tickets;
- study design for a lift claim;
- which drift should reopen a calibration.

**Base rates.**
- Routes, stops, lifts, per-account prices, actual tip fees, internal transfer prices, scale-house transactions,
  and MRF throughput and residue are not public (E222).
- Majors already run cameras, smart-truck detection, tablets and route optimization (E134). The system reads
  their exports; it does not replace them.

### 32.2 Decisions

- **ADR-FIELD-01. Read-only connectors.**
  - `ExportKind::{ScaleHouseTickets, TelematicsStops, BillingAccounts}`, extended at M2 with `ServiceOrders`,
    `MaintenanceRecords` and `SurveyEpochs`, arrive as file drops via a non-agent collector.
  - Drops pass through quarantine into the tenant compartment.
  - No write method or write-scoped credential exists, so INV-P3 holds by construction (G-FIELD-1).
- **ADR-FIELD-02 (ADJ-27; moved earlier and widened after review R06). Data feasibility is a parallel work package
  from week 1, tested on real join multiplicities.**
  - WP-18 (§56) runs in parallel with M0. It obtains consented, minimized *sample records*, not only a schema: the
    identifier structure, timestamps, corrections and the join multiplicities of ticket → route → invoice →
    cell. A load can combine many accounts, an invoice can cover many lifts, and a ticket can be split across
    placement records.
  - Joins are one-to-many and many-to-many relations with uncertainty and unmatched residuals. No per-account
    mass is manufactured because a customer identifier exists (INV-FIELD-4).
  - The output is a `JoinReport`: coverage at each join, ambiguity, missingness, reconciliation residuals, and the
    decisions that remain supportable. Success is a decision-specific data contract plus a first useful result;
    a fully linked universal row is not required.
  - Dated checkpoints (§51.5): request out by 2027-01-15; first sample by 2027-04-11 (M0 + 6 weeks); data contract
    by M1. KILL-WEDGE-DATA fires at M1 if no sample exists: the wedge narrows to synthetic + public claims and
    FL-1 Shadow moves to M3.
  - A positive answer validates mapping, not financial lift.
- **ADR-FIELD-03 (ADJ-26; amended after review E22/X09). A Shadow study claims a contrast only, unless its design
  identifies the estimand under interference.**
  - Randomization by district × time is not enough: districts share trucks, disposal slots, crews, queues and
    customers; pricing moves business across districts; route redesign carries over.
  - A causal-lift claim preregisters: an exposure/interference graph; the unit of assignment and of analysis; an
    intention-to-treat estimand and spillover estimands; adoption and noncompliance handling; washout and
    carryover assumptions; delayed collections and attrition; and cluster-level variance and power
    (FWASTE-REF-445).
  - Whole operational clusters are randomized where feasible. Constrained cluster allocation or switchbacks are
    used only when carryover permits. Other causal designs need explicit identifying assumptions and
    diagnostics; otherwise the claim stays a contrast.
  - A missing design is refused (FWASTE-REF-444).
- **ADR-FIELD-04. The tenant compartment is a wall.**
  - Shadow data never reach `fwaste-twin` or another tenant (W10, FWASTE-REF-705).
  - "Ticket-implied GHGRP" (Σ tenant tickets vs the site's public HH disposal) is computed for that tenant only.
  - Cross-tenant pooling of error statistics is off by default, pending OPEN-WALL-3.
- **ADR-FIELD-05 (new; IW-04, IW-10, IW-15).** Shadow onboarding follows a fixed path:
  - First, a ticket-month quickstart: mass balance, airspace burn and a contrast-only leakage screen from one month
    of tickets.
  - Second, every output ships as a portable verification bundle.
  - Third, an as-known-at sentinel refuses any Shadow calibration that reads a later revision.
- **ADR-FIELD-06 (new). Field exceptions are observations, not judgements.**
  - Missed-pickup, blocked, overweight and contamination tags are typed observations on accounts and stops, with
    source and confidence.
  - Camera-derived tags about rival assets are excluded (OPEN-WALL-2).
  - Tags never become driver scorecards (ADR-LABOR-01).

### 32.3 Types, invariants, refusals, verbs

The B4 types `ExportKind` and `ConnectorGrant` are adopted. Additions:

```rust
// fwaste-ingest::field (collector) and fwaste-field (M2)
pub struct ExportDrop { pub grant: ConnectorGrantRef, pub kind: ExportKind, pub bytes: CasDigest,
    pub received: WasteTime, pub schema: Option<SchemaMapRef>, pub state: DropState }
pub enum DropState { Quarantined { reason: RefCode }, Mapped, Admitted { compartment: TenantId } }
pub struct EvaluationDesign { pub kind: DesignKind, pub outcomes: Vec<OutcomeSpecRef>, pub prereg: ForecastId,
    pub assignment: RandomizationUnit, pub analysis: AnalysisUnit,      // review E22: cluster or switchback
    pub exposure: ExposureGraphRef, pub estimands: Vec<Estimand>,       // ITT + spillover
    pub carryover: CarryoverAssumption, pub power: ClusterPowerRef }
pub struct JoinReport { pub joins: Vec<(JoinEdge, Coverage, Multiplicity, Ambiguity)>,   // review R06
    pub missing: Vec<ClaimId>, pub residuals: Vec<ReconciliationResidual>, pub supportable: Vec<DecisionClassId> }
pub enum DesignKind { ContrastOnly, RandomizedRollout, Holdout(HoldoutArm) }
pub struct DriftMonitor { pub model: ModelRef, pub stream: ShadowStreamRef, pub stat: MonitorStat,
    pub threshold: Claim<f64>, pub action: DriftAction }           // reopen calibration; never auto-refit
pub struct FieldObservation { pub kind: FieldObsKind, pub at: WasteTime, pub account: Option<AccountToken>,
    pub stop: Option<StopId>, pub source: ObsSource, pub confidence: Claim<f64> }
```

**Invariants.**
- **INV-FIELD-1.** No write handle exists in connector code (xtask call-graph lint).
- **INV-FIELD-2.** Shadow bytes carry tenant id from drop to receipt. Cross-compartment reads are refused.
- **INV-FIELD-3.** A drift monitor never refits a model automatically. It opens a calibration request.
- **INV-FIELD-4 (review R06).** A many-to-many join never yields a per-account mass without a weighed
  disposition; allocations stay claims with intervals.

**Refusals.**

| Code | Exit | Refusal → next action |
|---|---|---|
| 254 | 4 | Export or snapshot quarantined (schema drift or unmapped) → `fwaste field quarantine show` |
| 303 | 7 | Connector write capability requested → `fwaste field connector status` |
| 444 | 3 | Shadow effect claimed without an evaluation design → `fwaste robot-docs study` |
| 445 | 3 | Causal lift from an unrandomized Shadow study → report a contrast |
| 705 | 7 | Shadow data to twin or another tenant → block and audit |

**Verbs.**
- `fwaste field connector status|grant|revoke`
- `fwaste field quarantine show|map`
- `fwaste shadow ticket-month|study plan|study register|drift`
- `fwaste-verify bundle <path>` (IW-10)

### 32.4 Gates, kills, OPEN and what it does not claim

- **GATE-FIELD-01 (M1).** The call-graph lint passes, and a planted write-scoped credential is refused
  (FWASTE-REF-303).
- **GATE-FIELD-02 (standing monitor with dated checkpoints; ADJ-27; amended after review R04/R06).** One consented
  sample produces a `JoinReport` and a decision-specific data contract by M1. Checkpoints are in §51.5. If no
  sample exists at M1, KILL-WEDGE-DATA fires. It is not an M1 exit gate.
- **GATE-FIELD-04 (M2; new; review E22/X09).** A synthetic shared-truck experiment shows the naive district analysis
  is biased and the naive customer-level comparison overstates precision; the exposure-aware design recovers
  the designed effect within its interval.
- **GATE-FIELD-03 (M2).** A synthetic tenant's ticket-implied GHGRP error is computed in its compartment, and no
  byte reaches `fwaste-twin` (planted cross-compartment read refused).
- **OPEN-FIELD-1.** Vendor API scopes [U]. Owner: owner. Due: M2. Fail-closed default: file drops only.
- **OPEN-FIELD-2 (new).** Consent, data-processing and retention terms. Owner: owner + counsel. Due: M1. Fail-closed
  default: no tenant data admitted.
- **Does not claim:** that a Shadow contrast is a causal effect; that tenant data are accurate; any authority to
  act on tenant systems.

## 33. Accounting, tax and the franken_accounting bridge

### 33.1 What it owns and decisions served

This section owns:
- the local shadow fold (`NotBookedInFA`): depletion, ARO layers, accretion placement and covenant tests per world
  and basis;
- workpapers sent to franken_accounting (FA) out of process;
- tax cash;
- the airspace reconciliation between book and λ.

**Decisions served:** the accounting side of
- any decision with a covenant, FA eligibility or tax-cash consequence;
- close-to-close reconciliation of book remaining airspace;
- the FL-4 rate covenant.

**Base rates.**
- FA's verdict is RED. It pins asupersync 0.5.0, needs a nightly with `-Z bindeps`, and has 529 beads
  (E043).
- FA can do immutable posting with dry-run and idempotency, period law, Workpapers, certified reports and
  `fa-verify` (E044).
- FA lacks mass/volume/energy units, units-of-consumption depletion, PV and accretion, and multi-period
  `Recognize` (E045).
- Siblings post monthly site-family summaries with Merkle-folded detail (E046).

### 33.2 Decisions

- **ADR-ACCT-01. FA runs out of process, with a local fold.**
  - The local `NotBookedInFA` fold computes depletion, ARO layers, accretion placement and covenants per world and
    basis.
  - FA receipts alone authorize posted money. Posting is monthly per site family (§49).
- **ADR-ACCT-02. Book basis and covenant definitions are world facts, never actions.**
  - *Why:* KA-57 and PX-WST-25. Switching basis to pass a covenant is an exploit.
- **ADR-ACCT-03 (ADJ-16). Covenants bind through a `CovenantDefinition`.**
  - The definition covers EBITDA add-backs, lease treatment, accretion placement and cure rights.
  - KA-57 (3.51× GAAP breach vs 3.30× IFRS pass) is conditional on it.
  - A contract's revenue is not its incremental EBITDA.
  - Cures (waiver, equity, asset sale) are options in the decision. Under an enterprise-value charter an equity
    cure is a financing flow outside the score; under an equity charter it is a contribution that the score
    subtracts. A sold asset leaves the terminal state (ADR-GYM-09). A cure is never free score.
- **ADR-ACCT-04 (H-B3-5D). Accounting is also a measurement oracle.**
  - Each close, book remaining airspace is reconciled against λ's T.
  - Mismatches are flagged, never plugged.
  - *Why:* KAT-W1. A denied expansion moves depletion +6.3% (non-cash; no decision changes) and λ +40%.
- **ADR-ACCT-05 (new; review E27). Four kinds of accounting change, classified before treatment.**
  - `EstimateRevision` (new information, such as a new survey: prospective), `PriorPeriodError` (information that
    was available, such as a discovered 10.2% ton-unit error or a duplicated ticket: correction and, if
    material, restated presentation), `PolicyChange` (retrospective unless impracticable), and
    `LateArrivingEvidence` (classified into one of the first three).
  - Each class has its book rule (ASC 250, IAS 8, GASB 100), approval and period workflow. The ledger stays
    append-only: corrections and restatements are superseding entries, never mutated history. Journal
    immutability never justifies incorrect accounting; a closed period never turns an error into an estimate
    change (§49.5, FWASTE-REF-505).
- **ADR-TAX-01. Tax cash enters the objective; book tax does not.**
  - Tax cash covers 45Z, §6418 transfers, §468 [U] and tax depletion [U].

### 33.3 Types, refusals, verbs

The B3 types `CovenantDef` (renamed `CovenantDefinition` per ADJ-16) and `ShadowFold` are adopted. Additions:

```rust
// fwaste-disposal::fold (M1) → fwaste-acctpack (M4)
pub struct CovenantDefinition { pub metric: CovenantMetric, pub limit: Ratio, pub ebitda: EbitdaDefinitionRef,
    pub leases: LeaseTreatment, pub accretion: AccretionPlacement, pub cures: Vec<CureOption>, pub frozen_gaap: bool }
pub enum CureOption { Waiver { cost: Claim<MoneyRange> }, EquityCure { cap: Money },
    AssetSale { candidates: Vec<AssetRef> } }
pub enum WorkpaperKind { Depletion, AroLayer, Accretion, Remediation, SelfInsurance, AttributeInventory, Nrv }
pub enum AccountingChange { EstimateRevision, PriorPeriodError { material: bool, restate: bool },
    PolicyChange, LateArrivingEvidence { classified_as: Option<Box<AccountingChange>> } }   // review E27
pub struct Workpaper { pub kind: WorkpaperKind, pub site_family: SiteFamilyId, pub period: PeriodId,
    pub detail_root: MerkleRoot, pub claims: Vec<ClaimId>, pub reviewed_by: Option<PrincipalId> }
pub struct AirspaceBookRecon { pub unit: UnitId, pub book_t: Interval<YearsQ>, pub lambda_t: Interval<YearsQ>,
    pub flag: Option<ReconFlag> }                                          // never a plug
```

| Code | Exit | Refusal → next action |
|---|---|---|
| 171 | 3 | Book or depletion value used as λ or mark → `fwaste airspace shadow-price` |
| 180 | 3 | Covenant without a definition → attach `CovenantDefinition` (ADJ-16) |
| 181 | 3 | Expansion in the depletion base without a policy → register criteria |
| 183 | 3 | Book basis or covenant definition changed by a policy action (new) → world fact |
| 501–529 | per §49 | FA bridge refusals (digest, period law, idempotency, unit mismatch) |

- **Verbs.**
  - `fwaste acct depletion|aro-layers|covenant-check|reconcile-airspace|workpaper`
  - `fwaste tax cash --site <id>`

### 33.4 Gates, kills, OPEN and what it does not claim

- **GATE-ACCT-01 (M2).** KAT-W1/W2/W3 (E401–E403) and KA-57 are exact in both bases.
- **GATE-ACCT-02 (M1.5; new).** A covenant fixture where a cure option (equity cure) beats the value-destroying forced
  acceptance (E124 under KA-57). The decision must show both.
- **KILL-ACCT-FOLD (amended after review E32).** Trigger: the fold takes > 10% of gym CPU. First response:
  incremental sufficient statistics, cached immutable layers, and evaluation only at each covenant's contractual
  events (quarter ends, borrowing-base dates, cure windows, transaction triggers). A coarser cadence is used only
  for a definition where it is proven equivalent or conservative; otherwise the affected task family leaves the
  gym scope explicitly. Performance never changes covenant semantics.
- **GATE-ACCT-03 (M2; new; review E27/E32).** A new survey updates an estimate prospectively; a discovered 10.2%
  ton-unit error takes the error-correction route; a closed-period refusal does not prescribe treatment before
  classification. A covenant breach between quarter ends is caught when the contract requires it, and any
  fallback gives identical admissions on all supported covenant fixtures.
- **PX-WST-25.** Mark airspace at book, or switch basis for a covenant. Blocked by REF-171, REF-183 and ADR-ACCT-02.
- **OPEN-ACCT-1.** Covenant definition library. Owner: owner. Due: M2. Fail-closed default: user-supplied; REF-180
  if absent.
- **OPEN-TAX-1 (new).** §468 and tax-depletion treatment. Owner: owner's tax adviser. Due: M3. Fail-closed default:
  tax cash excludes them; flag.
- **Does not claim:** that any figure is booked, audited or compliant with GAAP or IFRS. FA receipts are the only
  booking authority. No tax advice.

## 34. Valuation, capital allocation, expansion and M&A

### 34.1 What it owns and decisions served

This section owns:
- project valuation on one cash ledger (cells, fleet, MRF units, RNG plants, transfer stations, rail
  contracts);
- expansion permitting as a branch tree;
- tuck-in and platform M&A;
- remedy branches;
- the capital program under covenant and FA constraints.

**Decisions served:**
- rank projects;
- time an expansion application;
- bid for a tuck-in;
- choose between building and buying disposal;
- sequence capital under covenants.

**Base rates.**
- Private platforms are active: Apollo–Noble (May 2026), Littlejohn/Ares–IWS, Macquarie–LRS, Kinderhook–Capital
  Waste (E133).
- GFL sold Environmental Services at C$8.0B EV in March 2025 [U: currency] (E132).
- No decree issued for WCN/Progressive 2016, Republic/US Ecology 2022 or GFL/WCA 2020 (E141). WM/ADS divested 15
  landfills + 37 transfer stations (E140).

### 34.2 Decisions

- **ADR-CAP-01. A dated branch tree on one cash ledger, with no default approval p.**
  - Branches:
    - permit: approve, deny or delay;
    - remedy: none, divest or abandon;
    - attribute regime;
    - closure funding instrument.
  - *Why:* KA-55. 5 Mcy from year 10 at $32/cy and 7% has a PV of $66.70M against $15.25M of development, so with
    p = 0.7 and a $3M application the value is $33.01M. There is no default p (FWASTE-REF-404; OPEN-CAP-2).
- **ADR-CAP-02. Competition-neutral valuation.**
  - No market-power synergy (FWASTE-REF-709; INV-CAP-B1).
  - Remedy is a constraint branch, tested at the 2023 Merger Guidelines thresholds (E613) on *both* the
    catchment and the decree definition.
  - Target data enter only a `DealCleanRoom`, off by default (FWASTE-REF-710).
- **ADR-CAP-03 (H-B3-6B). Synergies are bottom-up with witnesses.**
  - Route synergy needs integer route removal with schedule witnesses (FWASTE-REF-406; ADJ-05).
  - Internalization synergy is valued at λ by regime.
  - Repricing uses churn geography. Catch-up capex is explicit.
  - *Why:* KA-54. $32M for $4.0M EBITDA is 8×; $1.246M of synergies gives 6.10×. Multiples are a screen.
- **ADR-CAP-04 (ADJ-17, ADJ-28). Expansion is correlated, and the endowment is not a decision delta.**
  - Expansion options share regulators, labour and capital. A market-capacity interval is a correlated sum
    (KA-WST-87).
  - The gym scores *decisions on* expansion, never the endowment (§25.5).
- **ADR-CAP-05 (new). The capital program is a constrained portfolio.**
  - Projects are ranked on the charter's objective (§42.5: discounted free cash flow plus the joint continuation
    value) under covenant headroom, FA eligibility, collateral and liquidity.
  - **Amended after review E02.** Under an enterprise-value charter, debt and equity issuance, principal
    repayment and distributions are excluded from value; financing *feasibility* and genuinely incremental
    financing costs are modelled. Under an equity charter, distributions minus contributions plus terminal
    equity value (cash, debt, restricted funds and all other claims) are scored. The two are never combined.
    Treasury objects (`DebtInstrument`, `RevolverState`, distributions) are explicit. Securities actions do not
    exist (INV-P3).
  - Cell construction, equipment replacement, closure funding, restricted cash, credit facilities and assurance
    mechanisms share one capital schedule with draw timing, cancellations and coverage triggers (X11, §58.11).
- **ADR-CAP-06 (new). Due diligence uses the twin, obligations and the tail.**
  - A target screen reads twin cards (§37), public enforcement (§29) and a `LiabilityTail` estimate.
  - Target non-public data are refused outside the clean room.

### 34.3 Types, refusals, verbs

The B3 types `PermitBranch` and `RemedyBranch` are adopted. Additions:

```rust
// fwaste-decide (M2) / fwaste-capital (M3)
pub struct Project { pub id: ProjectId, pub kind: ProjectKind, pub cash: Vec<(WasteTime, MoneyRange)>,
    pub stock_effects: Vec<StockEffectRef>, pub branches: Vec<BranchRef>, pub witnesses: Vec<WitnessRef> }
pub enum ProjectKind { Cell, Expansion, Fleet, MrfUnit, RngPlant, Transfer, RailContract, TuckIn, Platform }
pub struct CapitalProgram { pub projects: Vec<ProjectId>, pub constraints: Vec<CapitalConstraint>,
    pub ranking: Vec<(ProjectId, Claim<MoneyRange>)>, pub indeterminate: Vec<ProjectId> }
pub enum CapitalConstraint { Covenant(CovenantDefinitionRef), FaEligibility(FaTestRef), Liquidity(Money),
    PermitCapacity(PermitBranchRef) }
pub struct DealCleanRoom { pub enabled: bool /* false by default; OPEN-CAP-1 */, pub counsel: Option<ApprovalRef> }
```

| Code | Exit | Refusal → next action |
|---|---|---|
| 404 | 4 | Approval p without a registered cohort → scenario branches |
| 406 | 3 | Route synergy without integer route removal → `fwaste capital tuckin --witness` |
| 709 | 7 | Market-power effect counted as synergy → remedy branch |
| 710 | 7 | Target data while the clean room is off → counsel (OPEN-CAP-1) |
| 711 | 7 | Output claims clearance or safe harbour → strip; the flag stays |
| 184 | 3 | Expansion endowment credited as a decision delta (new; ADJ-28) → score decisions on expansion |

- **Verbs.** `fwaste capital tuckin|permit-option|remedy-branches|rng-breakeven|program|screen`, `fwaste capital tuckin --witness`.

### 34.4 Gates, OPEN and what it does not claim

- **GATE-CAP-01 (M3).** KA-54..56 are exact, and the remedy branch fires at the W1 thresholds.
- **GATE-CAP-02 (M3; new).** KA-WST-87's correlated expansion flips a two-site capital program relative to the
  independent sum.
- **PX-WST-27.** Inflate own expansion p, which lowers λ. Blocked by sealed λ for scoring and REF-404.
- **OPEN-CAP-1.** `DealCleanRoom` activation. Owner: owner + counsel. Due: M4. Fail-closed default: disabled.
- **OPEN-CAP-2.** Base rates for expansion approval (T-8). Owner: lead. Due: M3. Fail-closed default: no default p;
  scenarios only.
- **Does not claim:** fairness opinions, valuations for securities purposes, merger clearance, or investment
  advice.

## 35. DecisionCards, PlanOfRecord and the company tier

### 35.1 What it owns and decisions served

This section is where agents run a company. It owns:
- **DecisionCards**: one decision class, with inputs, a set-valued result, flips and priced evidence;
- **PlanOfRecord**: the adopted, versioned set of decisions with reversal conditions;
- **Charter and desks**: Gate, Route, Cell, Closure/FA, Capital, and from M2 Commercial and Recovery;
- **the company cockpit**: `fwaste` triage and IW-07 policy diff;
- **the lift ledger**: IW-01.

**Decisions served:** every decision in §14–§34, at company scope, with conflicts between desks resolved by joint
admission (§43).

### 35.2 Decisions

- **ADR-DECIDE-01 (B4 ADR-SURF-01; G-SURF-1; amended after review E12). A DecisionCard returns `Robust(action)`
  or `Indeterminate{flips, priced evidence}`, plus an optional criterion-conditioned recommendation.**
  - `DecisionCriterion`: `UniformlyDominant` | `Minimax` | `MinimaxRegret` | `BayesOptimal { model }` |
    `ContingentPolicy` | `DeferredForEvidence`. Only `UniformlyDominant` is a robust factual order.
  - An `Indeterminate` card never renders one action *as a dominance claim*. When the charter selects another
    criterion (deadline-bound decisions need one), the card adds a `Recommendation { criterion, action,
    residual_regret, ambiguity }` that displays the residual ambiguity and regret bounds. KA-11's minimax-regret
    plant choice is an instance (ADR-LFG-03).
  - `next_actions` lists the cheapest separating evidence.
  - Where it exists, the default agent output is the **robust-accept price**: the price that is accept-robust
    over the set.
  - *Why:* KA-WST-62. $61.78/st at T = 8 and AUF 0.40 st/cy, ranging $55.47–$69.89/st over AUF 0.45–0.35. This turns
    `Indeterminate` into a counter-offer without false precision.
- **ADR-DECIDE-02. Decision templates (`fwaste ask <class>`) are generated from `verbs.toml`.**
  - A template prints its verb plan first, then runs each verb under the same admission.
  - A template that hides a refusal fails parity (GATE-AGENT-01).
  - The first templates and their list are fixed in §44.3 (ADR-SURF-04; OPEN-SURF-1).
- **ADR-DECIDE-03 (new). A PlanOfRecord is an append-only, versioned bundle.**
  - It holds adopted cards, their reversal conditions, their monitors and their owners.
  - It executes only in Sim.
  - In Shadow it is a recommendation record. In Reality it does not execute (FWASTE-REF-300).
  - Every adopted card registers its forecasts (INV-P4).
- **ADR-DECIDE-04 (ADR-AUTH-01; ADJ-24). Desks act under mandates from a Charter.**
  - Conflicts over shared state (airspace, scale lanes, trucks, driver tokens, cell faces, obligations, cash) are
    resolved by atomic joint admission at one durable company cell.
  - A desk never optimizes a local KPI: internalization rate, recovery %, route hours and airspace life are
    refused as objectives (FWASTE-REF-174, -185).
- **ADR-DECIDE-05 (new; IW-01; amended after review E16). One lift has one ledger entry; attribution is a stated
  convention.**
  - The company lift ledger records each claimed improvement once, with its baseline, design and owner decision.
    A second claimant is refused (FWASTE-REF-446).
  - The total paired-policy effect is authoritative. Accounting reconciliation, event lineage and causal
    attribution are three different things: joint-decision interaction terms are recorded, and an allocation
    convention (fixed-order marginal, Shapley estimate with uncertainty, or agreed ownership) is named. An
    allocation is never presented as uniquely identified causal truth (FWASTE-REF-411).
- **ADR-DECIDE-07 (new; review R07/E13). Information is priced by avoided decision loss: net EVSI.**
  - With an explicit probabilistic model, NetEVSI(m) = max_{π∈Π_m^NA} E[U_0(π)] − max_{π∈Π_0^NA} E[U_0(π)] − C_0(m).
    Utilities and measurement cost share one valuation date; U excludes the acquisition cost. NA means
    nonanticipative: actions depend only on observations released by their action time. The measurement policy
    set includes interim actions during the delay and the options that remain when the signal arrives.
  - Where probabilities are unidentified, the answer is a robust regret reduction or a value interval, never an
    invented expectation. Measurement portfolios are valued jointly; individual EVSIs over a shared latent are not
    added. Measurements may be staged and stopped when their decision value is exhausted.
  - The old score (affected tons × P(rank flip) ÷ cost) is kept under the name `ProcurementPriority`, a heuristic
    that never serializes as dollars (FWASTE-REF-408). D.18 holds the formulas.
- **ADR-DECIDE-08 (new; review R02). Each decision family declares a state-sufficiency contract.**
  - The contract names authoritative operational state, observed claims, hidden state, sufficient history,
    transition law, resource reservations and the continuation-state projection.
  - Mass custody, airspace and service measures stay the central ledgers. Fleet, contracts, obligations,
    construction, cash and credit, and the permit pipeline are named state families. A claim is evidence about
    state; it never replaces an untyped state machine.
  - Refinement maps relate detailed and coarse seasons. Paired histories that agree on summary totals and
    differ in one economically relevant commitment (an expiring contract, a failing truck, an unfunded cell under
    construction) must be distinguished by the continuation model, or the projection is declared insufficient.
- **ADR-DECIDE-06 (new). Company archetypes map onto desks, roles and seasons.**

| Archetype | Example | Desks (M1 → M3) | Roles | First seasons |
|---|---|---|---|---|
| FL-1 integrated regional | Casella-, WCN-type market | Gate, Route, Cell, Commercial, Capital | Operated chain | Commercial, Cell |
| FL-2 merchant landfill | Independent landfill owner | Gate, Cell, Closure/FA | Operated landfill; rivals synthetic | Cell, Airspace |
| FL-3 independent hauler | Small regional hauler | Route, Commercial | Operated collection; disposal as Node | Dispatch, Commercial |
| FL-4 public system | City enterprise fund | Route, Closure/FA, Commercial (rates) | Operated or contract | Franchise |
| FL-5 MRF + scrap | Recycler | Recovery, Commercial | Operated MRF | Commercial |
| FL-6 national consolidator | WM-, Republic-type portfolio | All, per site tier | Operated network | Airspace, all |
| FL-7 industrial/specialty | Clean Harbors-type non-haz assets | Gate, Cell, Closure/FA | Operated non-haz; haz as Node | Cell |

### 35.3 Types, refusals, verbs

The B4 types `DecisionResult` and `DecisionTemplate` are adopted. Additions:

```rust
// fwaste-decide (M2; cards for FL-1/2/4 ship in fwaste-cli at M1)
pub struct DecisionCard { pub id: CardId, pub class: DecisionClassId, pub inputs: Vec<ClaimId>,
    pub result: DecisionResult, pub robust_price: Option<Claim<MoneyRange>>, pub baseline: Baseline,
    pub forecasts: Vec<ForecastId>, pub flags: NoClaimFlags }
pub struct PlanOfRecord { pub id: PorId, pub version: u32, pub cards: Vec<CardId>,
    pub reversals: Vec<ReversalCondition>, pub monitors: Vec<MonitorRef>, pub world: WorldKind,
    pub prev: Option<PorDigest> }
pub struct Charter { pub company: CompanyId, pub desks: Vec<Desk>, pub objective: ObjectiveClass,
    pub convention: ObjectiveConventionRef, pub criterion: DecisionCriterion }      // review E02/E12/E21
pub enum ObjectiveClass { OwnerValue { boundary: ValueBoundary /* Enterprise | Equity */ },
    CostEfficientService { reserves: ReservePolicyRef, rate_limits: Vec<RateConstraintRef> },
    PublicResource { distribution: Vec<DistributionalConstraintRef> } }
pub enum DecisionCriterion { UniformlyDominant, Minimax, MinimaxRegret, BayesOptimal { model: ModelId },
    ContingentPolicy, DeferredForEvidence }
pub struct StateSufficiency { pub family: DecisionClassId, pub operational: Vec<StateFamilyRef>,  // review R02
    pub hidden: Vec<LatentRef>, pub history: HistorySpec, pub transition: TransitionLawRef,
    pub reservations: Vec<ResourceId>, pub projection: ProjectionRef }
pub struct Desk { pub kind: DeskKind, pub mandate: MandateRef, pub verbs: Vec<VerbId> }
pub enum DeskKind { Gate, Route, Cell, ClosureFa, Capital, Commercial, Recovery }
```

| Code | Exit | Refusal → next action |
|---|---|---|
| 185 | 3 | Local KPI used as a desk objective (new) → company score (§42) |
| 300 | 7 | World disallows the effect (Shadow/Reality actuation) → `fwaste robot-docs verb plan` |
| 304 | 7 | Score or receipt cited as authority → `fwaste mandate show` |
| 305 | 7 | Same principal prepares and approves → `fwaste mandate show` |
| 441 | 4 | Point recommendation asked of an `Indeterminate` card → `fwaste evidence price --card <id>` |
| 446 | 3 | Lift claimed by a second decision (IW-01) → one owner per lift |
| 408 | 3 | `ProcurementPriority` heuristic serialized as dollar VOI, or EVSIs of a shared latent added (review R07/E13) → `fwaste evidence price --netevsi` |
| 409 | 3 | Criterion-conditioned recommendation rendered as a dominance claim, or without a declared criterion (review E12) → name the charter criterion |
| 411 | 3 | Allocation of a joint gain presented as causal attribution (review E16) → report the total, the interaction and the allocation convention |

- **Verbs.**
  - `fwaste ask <class>`
  - `fwaste decide card <class>`
  - `fwaste evidence price --card <id>`
  - `fwaste plan propose|show|diff|reverse`
  - `fwaste policy diff <a> <b>` (IW-07)
  - `fwaste charter show`
  - `fwaste desk list`
  - `fwaste lift ledger`
  - `fwaste covenant clock` (IW-14)

### 35.4 Gates, OPEN and what it does not claim

- **GATE-DECIDE-01 (M1).** The E124 card reproduces KA-61/61b/61c/62 as a set. With life set [8, 20] yr at r = 7% it
  returns `Indeterminate` (T* = 13.18 yr lies inside the set), and its robust-accept price is $61.78/st. A
  closed-form arm passes at M0 (BD-084a); the λ-certified arm at M1 (BD-084).
- **GATE-DECIDE-02 (M1).** Two desks submit conflicting feasible actions on one cell face. One admits; replay after a
  lost ACK admits the same one (GATE-AUTH-02).
- **GATE-DECIDE-03 (M1.5; new; review E12/E13/E16/R07).**
  - A two-world payoff matrix with no dominant action returns the known minimax-regret choice under that
    criterion and stays `Indeterminate` as a dominance claim.
  - A joint-only synergy fixture (each action $0 alone, $200k together) reports $200k once, a $200k interaction
    and allocation-policy dependence; reordering ownership labels does not change the total.
  - NetEVSI: a nearly free uninformative observation loses to a costly useful one; a delayed survey loses when
    the choice expires; information after an irreversible deadline has zero or negative net value; a cheap noisy
    measurement can beat a perfect delayed one; two measurements of one latent get no duplicate credit.
- **GATE-DECIDE-04 (M1.5; new; review R02).** Paired histories that agree on custody, airspace and service totals
  and differ in one commitment are valued differently, or the card declares its projection insufficient.
- GATE-AGENT-01 (M1 dry run, M2 exit) is defined in §44.6.
- OPEN-SURF-1 is defined in §44.6.
- **Does not claim:** that a PlanOfRecord is authorized for execution (`execution_authorized = false`); that a
  card is advice to any real company.

# Part IV — The national landfill and disposal-market twin

Part IV is FP-1. It catalogues every US and Canadian landfill, quantifies GHGRP reporters and the states that
publish capacity, and adds a market view over them.
The twin carries as many statistics as public sources support (E006), each at its true identification.

The governing rule comes from the sibling paradox (E014, E015): **bound, don't point-identify**. P02 and the B4
bench show what that means for landfills:
- annual tonnage is well identified for GHGRP reporters (C017: median GHGRP/state 0.992, 81% within ±25%);
- remaining capacity is identified with wide site scatter (C014: TX IQR 0.71–1.29);
- remaining life has heavy tails (C018: TX |Δ| p90 63 yr);
- density is a site latent, never a constant (C019).

The twin publishes exactly that: sets, contradictions and their resolution queue, never false points.

Code lives in the `ingest` workspace: `fwaste-mirror` (bin) and `fwaste-ingest` (`sources`, `licence`,
`quarantine`, `dialects`, `spine`, `crosswalk`, `compile`). `fwaste-twin` and `fwaste-geo` unlock at M2 and
`fwaste-remote` at M3. The main workspace reads compiled twin cards; it never reads raw sources.

## 36. The public evidence spine and identity

### 36.1 What it owns and decisions served

This section owns:
- the mirror;
- licence tiers;
- the identity spine (`Site`, `Unit`, `RegRecord`, `LegalEntity`, `Event`, `Node`);
- join grades;
- the owner alias table;
- staleness clocks;
- bitemporal as-known-at storage.

**Decisions served:** every twin consumer.
- §37 cards;
- §39 markets;
- §34 due diligence;
- §41 world generation;
- FL-2's view of its rivals' public capacity;
- FL-6's portfolio view.

**Base rates (E201, E205, E206, E207, R3 §5).**
- GHGRP HH RY2023 has 1,125 MSW landfills (933 open). LMOP lists 2,641 landfills (1,266 open).
- 1,120 of 1,125 HH sites match LMOP on the 7-digit GHGRP ID. 1,115 carry an FRS ID.
- Names match exactly for only 39% of joined pairs. LMOP–GHGRP point distance has median 0.54 km, and 42 pairs
  are more than 10 km apart.
- About a dozen states publish per-site remaining capacity, in inconsistent units and dates. PA, WA, OR and IN
  publish none.

### 36.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| Grade quantities A/B/C | KILLED (B4 SC-1) | Grades sit on identity *edges* only |
| FRS ID as a universal A-grade key (H-B4-1G) | WEAKENED (ADJ-20) | A = the *same* FRS ID or a program crosswalk; a miss is not evidence of distinctness |
| Names as keys | KILLED | Alias table; never a key |
| Uniform depth over all 2,641 LMOP + state + closed sites (H-B4-1D) | KILLED for quantities | Every site stays in the catalogue |
| Week-1 mirror of at-risk federal series | ADOPTED (GATE-DATA-01) | LMOP ICR expires 2026-12-31; HH rescission pending |

### 36.3 Decisions

- **ADR-TWIN-07 (new). Entity model.**
  - `Site`: a physical landfill complex. **Amended after review A16:** it carries separately sourced geometry
    claims (actual facility footprint, permit boundary, ownership parcel, unit or cell geometry, candidate
    footprint), each with its own uncertainty and vintage. They are never unioned into one polygon, because a
    parcel can include unrelated land and a candidate polygon can be wrong; an uncertain guess never validates
    another.
  - `Unit`: a permitted unit or cell group. MSW, C&D, industrial and closed units can share a site.
  - `RegRecord`: one row per (program, identifier, effective interval). Programs include GHGRP, LMOP, FRS,
    ICIS-Air, NPDES, RCRAInfo, state permits and Canadian IDs.
  - `LegalEntity`: permittee, owner, operator and parent. Edges are dated, with ownership %.
  - `Event`: acquisition, divestiture (decree), permit renewal, expansion approval, Title V revision, closure.
  - `Node`: transfer station, MRF, compost/AD, WTE, rail/barge terminal, Subtitle C facility (ADJ-25 roles).
- **ADR-TWIN-08 (ADJ-20). Join grades.**
  - **A:** the *same* FRS ID on both sides, or a program crosswalk (e.g. LMOP ↔ GHGRP on GHGRP ID).
  - **B:** inside the *appropriate* geometry (permit boundary or facility footprint, never a candidate or a
    parcel alone), or a point ≤ 1 km away, plus a distinctive name token.
  - **C:** fuzzy name + county. A screen only; never merges without review.
  - **U:** unknown.
  - Even grade A is sometimes wrong (the McCarty Road chain). GATE-TWIN-04 samples false-merge and missed-merge
    rates.
  - *Why:* in CA only 26 of 70 open HH sites share an FRS ID with SWIS, and 29 of 31 grade-B pairs carry
    *different* FRS IDs on the two sides (C020).
  - **Typed relations (review A16).** An edge states *what* it asserts: `SamePhysicalComplex`, `CoversUnit`,
    `CoLocated`, `SameLegalEntity` or `CandidateMatch`. A shared program identifier is not universal
    equivalence: a crosswalk can be right at site level and invalid for unit-level mass pooling, and the API says
    so. Merges and splits are reversible events, and identities stay stable for historical queries.
- **ADR-TWIN-09 (ADJ-20). Owners are dated relations through an alias table.**
  - Subsidiary → parent, with dates. Owner strings are never measurements.
  - Brand or entity-level identification covers ~81% of CA A/B sites (C024, corrected).
  - Decrees, 8-Ks and press releases override lagging strings as dated `Event`s. Examples: ADS → WM 2020-11 with
    15 landfills to GFL; WCA → GFL 2020; US Ecology → Republic 2022.
- **ADR-TWIN-10. The mirror is non-agent, content-addressed and bitemporal** (INV-P13; IW-15).
  - Each snapshot records URL, retrieval time, HTTP headers, SHA-256, licence tier, parser version and
    `valid_from`/`known_from`.
  - Schema and row-count sentinels flag endpoint drift. **Semantic sentinels (review A18)** add versioned
    expectations: unit and basis declarations, key uniqueness, pagination completeness, control totals, temporal
    coverage, sentinel records, coordinate sanity, monotonicity where physically justified, and source-to-source
    reconciliation.
  - Each fetch ends in one typed status: `FetchFailed`, `IncompleteExport`, `ParserIncompatible`,
    `SemanticChange`, `ValidButContradictory` or `Admitted`. Failed raw snapshots and parser versions are kept so
    an adapter repair is reproducible. A transport failure never becomes "no facilities" or "no capacity", and a
    real expansion that shifts a distribution is not quarantined as drift.
  - GATE-DATA-02 inserts a later revision and must reject any backdated knowledge path.
- **ADR-TWIN-11 (replaced after review A17). Rights per dataset, release, theme and use, not one tier.**
  - `DatasetRights` has separate fields: copyright or database licence; attribution; redistribution;
    derivative-database obligations; commercial-use rights; contractual access restrictions; tenant
    confidentiality; and export permissions. They apply to the exact dataset release and theme and to the
    intended transformation.
  - Corrections: ODbL is a share-alike database licence that permits commercial use; it is not a noncommercial
    restriction. Overture licenses Base, Buildings, Divisions and Transportation under ODbL, while Places draws
    on CDLA Permissive 2.0, Apache 2.0 and CC0 sources and Addresses on varied permissive sources. The current
    Microsoft GlobalMLBuildingFootprints release is CDLA Permissive 2.0; an older Microsoft source was ODbL, so
    the mirrored release keeps its own licence.
  - The old tiers survive only as a display summary: T1 US federal works; T2 open government and CC-BY; T3
    facts-only or isolated (most state sources, SEC filings, FOIA copies); T4 genuinely restricted or paid (EREF,
    WBJ, SMP, Fastmarkets/OBM, Carbon Mapper terms). A use is admitted by its rights fields, not by its tier.
  - Uncertain rights go to a conservative `RightsUnresolved` holding state; no factual restriction is invented.
    ODbL data (OSM roads, Overture Transportation) run in an isolated open-road service whose outputs carry
    attribution and share-alike obligations; whether an output is a Produced Work or a derivative database is a
    use-specific determination (OPEN-GEO-1). A private rate series stays private even when aggregated.
  - The full catalog is Appendix E; Appendix F holds the rights fields.
- **ADR-TWIN-12. Staleness clocks per source and per measurand.**
  - A source past its clock is degraded (FWASTE-REF-231). Example: LMOP WIP, mostly year 2022, cited as current.
  - Envelope staleness grows with time since the last envelope event (ADJ-20; IW-02; §37.3).

### 36.4 Types and interfaces (DESIGN)

```rust
// fwaste-ingest::spine / ::crosswalk (→ fwaste-twin at M2)
pub enum IdentityGrade { A, B, C, U }                                       // edges only
pub struct Site { pub id: SiteId, pub polygon: Option<GeoSupportRef>, pub units: Vec<UnitId>,
    pub role: ScopeRole, pub aliases: Vec<AliasId>, pub country: Country }
pub struct RegRecord { pub program: ProgramId, pub ident: String, pub valid: DateRange, pub source: SourceSnapshotId }
pub struct IdentityEdge { pub from: EntityRef, pub to: EntityRef, pub grade: IdentityGrade,
    pub relation: IdentityRelation, pub support: SupportRef,          // review A16: site vs unit level
    pub evidence: Vec<JoinEvidence>, pub reviewed: Option<ReviewRef> }
pub enum IdentityRelation { SamePhysicalComplex, CoversUnit, CoLocated, SameLegalEntity, CandidateMatch }
pub enum GeometryRole { FacilityFootprint, PermitBoundary, OwnershipParcel, UnitGeometry, Candidate }
pub struct GeometryClaim { pub site: SiteId, pub role: GeometryRole, pub geom: GeoSupportRef,
    pub vintage: Date, pub uncertainty: Claim<Length>, pub source: SourceSnapshotId }
pub enum JoinEvidence { SameFrsId, ProgramCrosswalk(ProgramPair), InsideGeometry(GeometryRole),
    PointWithin { m: u32 }, NameToken { token: String }, Address(AddressMatch) }
pub struct DatedEdge<T> { pub target: T, pub role: LegalRole, pub share: Option<Bps>, pub valid: DateRange,
    pub source: SourceSnapshotId }
pub enum LegalRole { Permittee, Owner, Operator, Parent }
pub struct SourceSnapshot { pub id: SourceSnapshotId, pub source: SourceId, pub url: String, pub sha256: [u8; 32],
    pub rights: DatasetRightsRef, pub parser: ParserVersion, pub valid_from: Date, pub known_from: WasteTime,
    pub status: FetchStatus }       // FetchFailed | IncompleteExport | ParserIncompatible | SemanticChange
                                    // | ValidButContradictory | Admitted (review A18)
pub struct DatasetRights { pub release: ReleaseId, pub theme: Option<ThemeId>, pub licence: LicenceId,
    pub attribution: AttributionReq, pub redistribution: RightState, pub derivative_db: DerivativeObligation,
    pub commercial: RightState, pub access_contract: Option<ContractRef>, pub tenant_confidential: bool,
    pub export: RightState }                                         // review A17
pub struct Staleness { pub source: SourceId, pub measurand: TwinMeasurand, pub clock: Duration, pub last: Date }
```

### 36.5 Invariants, refusals and verbs

**Invariants.**
- **INV-TWIN-4.** No merge below grade B without review (FWASTE-REF-900).
- **INV-TWIN-5 (amended after review A17).** A use is admitted only when the dataset release's rights fields
  permit it; obligations (attribution, share-alike) travel with every derived output (FWASTE-REF-250).
- **INV-TWIN-8 (review A18).** A non-`Admitted` fetch status never reads as absence or zero.
- **INV-TWIN-6.** Every twin read names its as-known-at cut.

**Refusals.**

| Code | Exit | Refusal → next action |
|---|---|---|
| 231 | 4 | Source past its staleness clock → `fwaste source status <src>` |
| 250 | 7 | Use not permitted by the dataset release's rights fields, or a derived output dropping its obligations → `fwaste source rights <src> --use <u>` |
| 252 | 7 | T3 isolated copy (e.g. RY2024 FOIA) requested in a T1 lane → `fwaste source rights <src>` |
| 253 | 5 | Registered source lacks a CAS mirror snapshot → `fwaste source status <src>` |
| 255 | 3 | Identity edge certified by a candidate or parcel geometry, or a site-level crosswalk used for unit-level pooling (review A16) → `fwaste twin link review <edge> --relation` |
| 256 | 5 | Fetch status `FetchFailed`, `IncompleteExport` or `ParserIncompatible` read as absence (review A18) → `fwaste source status <src>` |
| 257 | 4 | Semantic sentinel failed: unit, key, pagination, control total or code-table change (review A18) → `fwaste source drift <src>` |
| 900 | 3 | Identity merge below grade B → `fwaste twin link review <edge>` |
| 903 | 4 | Coordinate defect (placeholder, sign error such as a BC positive longitude, or > 10 km apart) → `fwaste twin link review <edge>` |

**Verbs.**
- `fwaste source status|rights|snapshots|drift <src>`
- `fwaste twin link review|stats`
- `fwaste site search --name|--id|--near`
- `fwaste owner show <entity> --as-of <d>`

### 36.6 Gates, kills and OPEN

**Gates.**
- **GATE-DATA-01 (week 1, ≤ 2026-12-31; amended after review).** A day-1 capture (BD-000) needs no Rust code:
  - `wget --warc` of an enumerated list: every HH/TT table 2010–2023 with expected row counts, the LMOP files and
    history archive, the EIP RY2024 copy (T3, isolated), EFOM, RIMOM, a SWIS snapshot and the ECHO exports;
  - a SHA-256 manifest anchored externally (a pushed signed tag or an RFC 3161 timestamp) dated ≤ 2026-12-31.
  - The gate is verified at M0 from the manifest and the WARC bytes, never by re-fetching. BD-001 later imports
    the WARCs into the CAS mirror.
- GATE-DATA-02 (M1; ADJ-20) is defined in §11.4: a later revision is inserted, and any backdated knowledge path
  is rejected.
- **GATE-TWIN-02 (M0).** LMOP ↔ GHGRP grade-A recall of 1,120/1,125 (99.6%) on mirrored bytes. This is fixture
  parity for the ingest path, not independently established matching accuracy (review A20).
- **GATE-DATA-04 (M1; new; review A18).** Six planted drifts reach their correct status: an identical header with
  cy changed to tonnes, a repeated final page, an exactly 60,000-row truncated export, shifted column values, a
  legitimate expansion, and an authentic negative source figure.
- **GATE-TWIN-09 (M1; new; review A16/A17).** Identity fixtures: two neighbouring facilities sharing owner and name
  tokens; a site with MSW and C&D units; a large parent parcel; duplicated regulatory IDs; an acquisition; and a
  wrong candidate polygon. Each yields the right relation, and a site-level crosswalk is refused for unit-level
  pooling. Rights fixtures: Overture Places and Overture Transportation take different routes; the mirrored
  Microsoft release keeps its actual licence; an ODbL-derived output keeps its obligations.
- **GATE-TWIN-04 (M2; ADJ-20; amended after review A20).** A stratified sample of matched and unmatched pairs,
  adjudicated against separately established truth, estimates false-merge and missed-merge rates with
  design-weighted intervals, by grade, state and materially different site or unit class. Multi-unit identity
  mistakes are sampled deliberately, not only easy name matches.

**Kill.**
- **KILL-DATA-EROSION.** Trigger: GATE-DATA-01 missed. Fallback: frozen vintages from whatever snapshots exist, the
  EIP RY2024 copy as T3, and gas calibration moved to Ontario, ECCC and plumes.

**OPEN.**
- **OPEN-TWIN-1.** SWIS remaining-capacity basis. Owner: data lane. Due: M0. Fail-closed default: treat as airspace,
  AUF set [0.40, 0.90].
- **OPEN-TWIN-2.** GHGRP capacity vs expansions. Owner: data lane. Due: M0. Fail-closed default:
  `DesignIncludesUnpermittedExpansion` on all sites.
- **OPEN-TWIN-4 (new).** Units of GHGRP `lndfil_surface_containing_wste`. Owner: data lane. Due: M0. Fail-closed
  default: unit unknown; not used.

## 37. Per-landfill twin cards

### 37.1 What it owns and decisions served

The twin card is the per-site product. It holds, for every site:
- identity and role;
- dated owners;
- the capacity envelope C(t);
- cumulative disposal W(t);
- remaining capacity R;
- annual tons A;
- waste in place;
- gas: modelled, collected and plume members;
- energy projects;
- permits and Title V;
- enforcement events;
- posted tip ceilings, where public;
- nearby nodes;
- siting constraints;
- coverage tier;
- staleness;
- contradictions.

Every quantity is a `QuantitySet` (B4).

**Decisions served:**
- rival-capacity inputs to λ and catchments;
- due-diligence screens;
- world generation;
- the catchment scarcity report (IW-12);
- an agent's "read a twin card and rank three markets" task (IW-03 level 9).

### 37.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| GHGRP C − W alone (H-B4-1A) | WEAKENED | One method member |
| State-reported capacity first (H-B4-1B) | SUPPORTED for publishing states | Member with the narrowest typical set |
| Intersect method sets and publish contradictions (H-B4-1C) | SUPPORTED | The card's result |
| Hist-only cumulative disposal | KILLED (C013; FWASTE-REF-260) | Union hist ∪ annual, deduplicated |
| Fixed 1,200 lb/cy density | KILLED (C019; FWASTE-REF-110) | Density is a site latent |
| Error rates from joined sites applied to unjoined sites as observed | KILLED (C021) | Wider prior + coverage indicator |
| Empirical ratio band as an M0 alternative | ADOPTED for sites with ≥ 30% remaining (C014, C015) | Grade-C member |

### 37.3 Decisions

- **ADR-TWIN-01. Grades go on identity edges; quantities are method sets.**
  - Members: `GhgrpCapacityMinusCumulative`, `StateReported`, `DemDifference`, `Filing`, and `OperatorSurvey`
    (tenant overlay only, §41.4).
  - Each `QuantitySet` carries an intersection, structural alternatives and typed contradictions.
- **ADR-TWIN-02. Tiered depth.**
  - Tiers: `Catalogue`, `Node`, `QuantifiedOneMethod`, `DecisionGrade`.
  - **Amended after review A04/A05.** DecisionGrade is decision-specific: the set must meet the loss and coverage
    requirement of the decision it serves. Source count is a necessary signal, not the criterion: members must
    have distinct observation lineages, and their combination follows `SetSemantics` (§8.3). A second
    correlated report cannot earn the grade.
  - For remaining capacity it needs a **third** lineage: state cumulative, a permit document or DEM
    differencing. GHGRP + state remaining alone cannot separate C error from W error (ADJ-20; C025 HYPOTHESIS).
- **ADR-TWIN-03. Non-circular validation.**
  - Calibration and validation members must differ in reporter **and** submission.
  - Agreement between GHGRP capacity and the GHGRP closure year (p50 0.99) shows consistency, not truth.
- **ADR-TWIN-13 (new; ADJ-20). Remaining capacity is built from parts.**
  - R(t) = C(t) − W(t). The envelope C(t) carries change events. Cumulative W(t) = hist ∪ annual, deduplicated per
    facility-year.
  - Disagreeing repeated totals are quarantined, never resolved with `max` (E609: 344 / 29 duplicate keys).
  - The set width scales with C/R. Relative disagreement grows as sites fill: Spearman −0.46 in TX and −0.55 in CA
    (C016).
- **ADR-TWIN-14 (new; ADJ-20; C023; IW-02). Envelope staleness.**
  - The envelope set widens with years since the last envelope event.
  - Events come from: state permit actions; SWIS revisions (weekly snapshot diff); Title V notices that state
    design capacity; aggregate SEC expansion disclosures. News is a T4 lead, never a fact.
  - *Why:* KA-WST-89. A 5 Mcy expansion on 10 Mcy remaining, missed after the last snapshot, changes capacity by
    50%. Stale *tonnage* drifts by only ~0.12/L per year (C023).
- **ADR-TWIN-15 (new; C017, C018). What the card says about each measurand.**
  - **Annual tons:** the best-identified quantity for HH reporters.
  - **Remaining capacity:** a set, DecisionGrade only with three sources.
  - **Life:** a derived interval with tails. Never a point, never from the closure-year field alone.
  - **Density:** a latent with a state-convention prior. TX p10–p90 is 675–1,661 lb/cy, median 1,122 (C019).
  - **Gas:** modelled (HH-1/HH-8) vs collected vs plume members. A plume factor such as Cusworth's 1.4× is a
    member, never a correction (E214).
  - **Posted tip:** a dated posted schedule for its bundle and class, OH and NC only (E208; review E17).
- **ADR-TWIN-05. Forecast tape.**
  - Each DecisionGrade life set, and each contradiction's predicted resolution, is registered before the next TX
    and MI releases (INV-P4).
  - The twin grades itself prospectively with proper scores (B4 AA-2).
- **ADR-TWIN-16 (new; IW-05). Contradictions are work.**
  - Each typed contradiction becomes a `ProcurementTask` naming the cheapest resolving evidence.
  - Kinds: empty intersection, negative remaining, capacity below cumulative, unit-as-rate field, coordinate
    defect, owner mismatch.
  - Tasks are ranked by NetEVSI (ADR-DECIDE-07) where the affected decision has a probabilistic model, and by
    robust regret reduction where it does not. The old ratio (tons in affected markets) × P(ranking flips) ÷ cost
    is kept as `ProcurementPriority`, a screening heuristic that never serializes as dollars (review R07;
    FWASTE-REF-408).
  - Each task also feeds the `ImpactOfEvidence` graph (§60.1): when the evidence arrives, only the affected
    decisions recompute.
  - Resolved tasks become dated evidence and sealed holdout candidates for GATE-TWIN-04.
  - Contradictions also act as an expansion radar (B4 AA-1).

### 37.4 Types and interfaces (DESIGN)

The B4 types are adopted:
- `QtyMethod`, `MethodMember`, `StructuralAlt`, `SetResult`;
- `QuantitySet`, `CoverageTier`, `ScopeRole` and `TwinCard`.

Additions:

```rust
// fwaste-ingest::compile (twin_card, contradict) → fwaste-twin at M2
pub struct Envelope { pub site: SiteId, pub members: Vec<MethodMember>, pub events: Vec<EventId>,
    pub last_event: Option<Date>, pub staleness_width: Interval<Ratio> }        // ADJ-20, IW-02
pub struct Cumulative { pub site: SiteId, pub hist: Vec<FacilityYearTotal>, pub annual: Vec<FacilityYearTotal>,
    pub quarantined: Vec<(Year, Vec<Qty>)>, pub backcast_share: Ratio }         // E609, AN-B4-06
pub struct TwinCardV2 { pub card: TwinCard, pub envelope: Envelope, pub cumulative: Cumulative,
    pub density: QuantitySet /* latent */, pub enforcement: Vec<EventId>, pub permits: Vec<RegRecordRef>,
    pub energy: Vec<EnergyProjectRef>, pub siting: Vec<SitingConstraintRef>, pub nodes_near: Vec<NodeRef>,
    pub tasks: Vec<ProcurementTaskId>, pub coverage: CoverageIndicator }        // C021
pub struct CoverageIndicator { pub joined: bool, pub grade: IdentityGrade, pub sub_threshold: bool,
    pub prior_width: Ratio }
pub struct ProcurementTask { pub id: ProcurementTaskId, pub kind: ContradictionKind, pub sites: Vec<SiteId>,
    pub resolver: ResolverSpec, pub value: TaskValue, pub cost: Claim<MoneyRange>, pub delay: Claim<Days>,
    pub deadline: Option<Date>, pub state: TaskState }
pub enum TaskValue { NetEvsi(PvMoney), RegretReduction(Interval<Money>),           // review R07
    ProcurementPriority(f64) /* heuristic; never dollars */ }
pub enum SitingConstraint { AirportBirdHazard { runway_ft: u32 }, Air21SmallAirport, Floodplain, Wetland,
    FaultArea, SeismicImpact, UnstableArea }                                                // 40 CFR 258.10–.15
```

### 37.5 Invariants, refusals and verbs

**Invariants.**
- **INV-TWIN-1.** No twin quantity is emitted as a point. An `Empty` result shows both members.
- **INV-TWIN-2.** Life comes from interval arithmetic only. t ↔ cy only through a declared AUF set.
- **INV-TWIN-3.** Members with the same reporter and submission never validate each other.
- **INV-TWIN-7 (new).** Error scales estimated on joined sites widen, never narrow, priors on unjoined or
  sub-threshold sites (C021).

**Refusals.**

| Code | Exit | Refusal → next action |
|---|---|---|
| 110 | 3 | Fixed-density conversion presented as a site fact → use the site's density set as a latent interval (C019, ADJ-20) |
| 230 | 3 | Point value asked of a set-only twin quantity → `fwaste site show <id> --set` |
| 232 | 4 | Back-cast history (method OTHER) cited as measured → `fwaste claim why <id>` |
| 251 | 3 | Circular validation: same reporter and submission → `fwaste twin bench plan` |
| 260 | 3 | Hist-only cumulative disposal (ADJ-20) → union with annual, deduplicated |
| 901 | 3 | Site claim from a state, company or national fit → `fwaste site show <id> --members` |
| 902 | 4 | Rescinded or withheld vintage (HH RY2024+) → `fwaste source status epa.ghgrp_hh` |
| 904 | 4 | Empty intersection of sources (both sets shown) → `fwaste twin conflict show <id>` |
| 905 | 4 | Closure-year outlier > 2200 → `fwaste claim why <id>` |
| 906 | 3 | t vs st vs cy without a declared AUF set → `fwaste robot-docs units` |
| 907 | 3 | Joined-site error scale applied to an unjoined or sub-threshold site as observed (new; C021) → wider prior |

**Verbs.**
- `fwaste site show <id> [--set|--members|--as-of <d>]`
- `fwaste twin bench|conflict show|contradictions|forecast register|card export`
- `fwaste twin tasks --market <id>` (IW-05)

### 37.6 Gates, kills and known answers

**Gates.**
- GATE-TWIN-01 (M1 exit; amended by ADJ-21) is defined in §39.4. It tests F3 on regional rankings, not site pairs.
- **GATE-TWIN-03 (M1.5).** Top-100 sets are registered, with an external timestamp, before the first TX or MI
  release after M0, and scored at M2.
- **GATE-TWIN-06 (M1; new; IW-05).** On the P02 TX/CA sets, all 9 negative-remaining sites and the 70 lb/cy rate
  surface in the top 20 procurement tasks. Added after review R07: a high-volume ranking reversal that changes no
  decision ranks below a low-volume acceptance decision with a large liability.
- **GATE-TWIN-07 (M0; new; ADJ-20).** The hist ∪ annual union reproduces C013: the TX median GHGRP/state ratio
  moves from 1.26 (hist-only) to 1.015 ± 0.005 (C014). A hist-only path is refused (REF-260).

**Kill.**
- **KILL-TWIN-CAP.** Trigger: GATE-TWIN-01 fails. Fallback:
  - publish Catalogue plus state records as one-method sets;
  - keep GHGRP C − W in the sandbox;
  - limit scarcity rankings to publishing states.

**Known answers.**
- KA-WST-63, 64, 64b, 64c, 65, 66 and 76 (B4 §2.7).
- **KA-WST-89 (new).** 10 Mcy remaining; a 5 Mcy expansion approved after the last snapshot.
  - The stale card says 10 Mcy.
  - The true value is 15 Mcy, a 50% change.
  - With the IW-02 watcher, the event lands within one SWIS weekly diff.
- **KA-WST-92 (new; C014).** The TX joined-bench fixture (n = 54) reproduces median ratio 1.015, IQR 0.71–1.29,
  with 2 negatives typed as contradictions.

### 37.7 What it does not claim

- That any card's remaining capacity is a disclosure or permit determination (`capacity_disclosure_claim =
  false`; wording guard 492).
- That an enforcement record proves a violation.
- That an owner edge reflects current control beyond its dated source.

## 38. Remote estimation: DEM differencing, imagery and plumes

### 38.1 What it owns and decisions served

This section owns the remote-sensing members of twin QuantitySets:
- 3DEP and prior state lidar DEM differencing for consumption;
- NAIP and Sentinel-class imagery for footprint and active face;
- EMIT V002 plumes for methane snapshots;
- EIA-860/923 for LFG power output.

**Decisions served:**
- validating consumption claims;
- resolving contradictions (IW-05);
- footprint polygons for identity;
- gas-member plausibility;
- prioritizing evidence purchases.

**Base rates.**
- The 3DEP national baseline was completed 2026-09-30, public domain. Repeat epochs exist only where re-flown
  (E213).
- A 5 cm systematic bias over 100 acres is 26,465 cy, or 1.85% of a 1.43 Mcy/yr site's annual use (KA-WST-67).
- Settlement of older lifts dominates the error, along with 5–10-year epoch spacing, side-slope vegetation, cover
  classification and footprint mismatch (R3 §6).
- EMIT V001 was decommissioned 2026-03-26; use V002. Carbon Mapper data are non-commercial (T4). MethaneSAT was
  lost 2025-06-20.

### 38.2 Decisions

- **ADR-REMOTE-01 (H-B4-1E weakened). DEM differencing measures consumption, not the envelope.**
  - It is a `DemDifference` member over multi-year intervals, with a settlement claim and a method-pair bias term
    (INV-AIR-2).
  - It never replaces the remaining-envelope member.
- **ADR-REMOTE-02. Plume snapshots are not annual emissions.**
  - A plume member carries overpass count, conditions and an annualization interval.
  - Carbon Mapper stays in the research sandbox (T4).
  - Plume members are never added to a modelled member; both are shown.
- **ADR-REMOTE-03. Imagery supplies footprints and phase, not volume.**
  - NAIP time series classify bare soil, cover and vegetation inside permitted footprints.
  - OSM polygons (T4) are candidates for review in the sandbox, never in the core store.
- **ADR-REMOTE-04. EIA joins LMOP by name, county and coordinates**, at most grade B. Pipeline RNG projects are
  absent from EIA. Their member comes from LMOP and, where available, EMTS aggregates.

### 38.3 Types, refusals, verbs, gates and OPEN

```rust
// fwaste-remote (ingest, M3); pilot modules in fwaste-ingest::compile at M1
pub struct DemEpoch { pub site: SiteId, pub source: SourceSnapshotId, pub acquired: Date, pub crs_h: CrsRef,
    pub datum_v: VerticalDatumRef, pub ql: Option<QualityLevel>, pub mask: Vec<OccupancyMask> }
pub struct DemDifferenceMember { pub epochs: (DemEpochId, DemEpochId), pub dv: Claim<Interval<Volume>>,
    pub settlement: ClaimId, pub bias: Claim<Interval<Length>> }
pub struct PlumeMember { pub site: SiteId, pub product: PlumeProduct, pub overpasses: u32,
    pub rate: Claim<Interval<f64>>, pub annualized: Option<Claim<Interval<f64>>> }
```

**Refusals.**

| Code | Exit | Refusal → next action |
|---|---|---|
| 114 | 3 | Survey datum/CRS/base mismatch or unmasked occupancy → `fwaste airspace survey-ingest --check` |
| 908 | 3 | Plume snapshot cited as annual emissions (new) → annualized interval with overpass count |
| 909 | 3 | DEM consumption cited as remaining capacity (new) → consumption member only |

**Verbs.** `fwaste remote epochs|difference|plumes|footprint --site <id>`.

**Gates.**
- **GATE-REMOTE-01 (M2; amended after review A20).** The usable subset (sites with ≥ 2 epochs ≤ 6 yr apart and a
  state cy-used series: MI, OH, IL, GA, NC, CA) is predeclared, and excluded-site counts are reported. Pass needs
  all of:
  - coverage: the DEM member intersects the state member for ≥ 70% of site-intervals; the rest are typed
    contradictions;
  - informativeness: a proper interval score (Winkler, α = 0.1) better than a declared non-informative
    baseline (the state AUF-set conversion) on held-out sites;
  - decision resolution: the member changes at least one held-out cell-timing card from `Indeterminate` to
    determinate.
  - An interval of (−∞, +∞) passes coverage and fails the score; a narrow biased estimator fails coverage.
    Coverage is never repaired by inflating every interval.
- **T-3 (M1).** Inventory the top-50 sites with ≥ 2 lidar epochs.

**OPEN.**
- **OPEN-REMOTE-1.** Second-epoch availability (T-3). Owner: data lane. Due: M1. Fail-closed default: no DEM member.
- **OPEN-REMOTE-2.** EMIT annualization protocol. Owner: LFG lead. Due: M2. Fail-closed default: snapshot only.

## 39. Disposal markets: catchments, regional life, transfer reach and the scarcity index

### 39.1 What it owns and decisions served

This section owns the market view of the twin:
- origin cells;
- feasible disposal paths (direct, transfer → truck, transfer → rail/barge);
- catchments as dominance sets;
- regional disposal life as a correlated interval;
- the headroom surface (scarcity index);
- observed flows;
- `LegalMarketDefinition` objects from decrees;
- the catchment scarcity report (IW-12).

**Decisions served:**
- where scarcity binds (FL-6 capital, FL-2 pricing);
- λ's rival nodes (§25);
- limit-price inputs (§30);
- remedy screens (§34);
- world generation (§41).

**Base rates.**
- Origin-of-waste detail exists for CA RDRS (jurisdiction → facility, quarterly), IN (facility × origin
  state/county, quarterly), MI (origin state/country), NC (facility import/export), OH (district flows) and WA
  (tons to OR) (E209).
- Michigan's FY25 report shows 22.6 million landfilled (EGLE reports volumes; unit to confirm [U]), 18%
  imported, of which Canada 14% (R3 §3).
- WTE combusted 34.6 Mt in 2018 (E104). It is a market sink, entered as a `Node` (ADJ-25).

### 39.2 Decisions

- **ADR-MKT-07 (new; ADJ-11). Catchments are computed over public feasible paths.**
  - Origin cells: census tracts or county subdivisions.
  - Paths: roads (TIGER, T1), transfer nodes (state lists and RIMOM), rail terminals and sinks from twin cards.
  - Each path carries capacity sets, law tags and posted schedules where public.
  - The dominance set is computed on intervals. A site's catchment is a set-valued region, not a radius.
  - OSM roads are T4 and stay in the sandbox (OPEN-ROUTE-1).
- **ADR-MKT-08 (new; ADJ-17). Regional disposal life is a correlated scenario sum.**
  - Expansion branches across sites share regulators, labour and capital (KA-WST-87).
  - Capacity is never summed as if independent. The report gives the interval and the correlation structure.
- **ADR-MKT-09 (B3 AA-1). The headroom surface is the twin's scarcity index.**
  - Inputs: public roads and rail, posted schedules and twin remaining-life sets.
  - It ranks where scarcity binds without any private price. This is the answer to F3.
- **ADR-MKT-10 (new; ADJ-25). WTE and Subtitle C enter as `Node`s.**
  - A sink changes a market only through an observed admissible path in a predeclared regional network.
  - The national 34.6 Mt changes nothing by itself (T-7).
- **ADR-MKT-11 (new). Observed flows are evidence, not equilibria.**
  - State origin data calibrate path usage and test catchment predictions.
  - They are never inverted into prices.

### 39.3 Types, refusals, verbs

```rust
// fwaste-twin::market / fwaste-geo (M2); pilot in fwaste-ingest::compile at M1
pub struct OriginCell { pub id: OriginId, pub geo: GeoSupportRef, pub tons: QuantitySet /* generation proxy */ }
pub struct MarketView { pub region: RegionId, pub cells: Vec<OriginId>, pub catchments: Vec<CatchmentRef>,
    pub life: Interval<Years>, pub correlation: CorrelationSpecRef, pub headroom: HeadroomSurfaceRef,
    pub flows: Vec<ObservedFlowRef>, pub legal: Vec<LegalMarketDefinitionRef>, pub cut: EvidenceCutRef }
pub struct HeadroomSurface { pub cells: Vec<(OriginId, Interval<UnitRate>)>, pub method: HeadroomMethod }
pub struct ObservedFlow { pub from: OriginId, pub to: SiteId, pub period: PeriodId, pub tons: QuantitySet,
    pub source: SourceSnapshotId }
```

| Code | Exit | Refusal → next action |
|---|---|---|
| 402 | 3 | Catchment HHI stated as a legal market → use `LegalMarketDefinition` |
| 440 | 3 | Catchment or regional life requested as a point → `fwaste market catchment show` |
| 910 | 3 | Regional capacity summed as independent across correlated expansions (new) → correlated scenario sum |

**Verbs.**
- `fwaste twin market --region <id>` (IW-12)
- `fwaste market catchment show|headroom|flows`
- `fwaste market legal --decree <id>`

### 39.4 Gates and the F3 test

- **GATE-TWIN-01 (M1 exit; amended by ADJ-21). The F3 test.** Stated before data:
  - predeclared top-N disposal markets by tons;
  - unmatched sites retained as unknown;
  - a *regional scarcity ranking*, not site pairs;
  - a dated holdout state (MI or NC, built at M1 by BD-140a);
  - N = the top 20 predeclared markets (190 pairs); null = coin-flip ordering; inference by market-block
    bootstrap (amended after review: pairs share markets and are not independent);
  - **coverage denominator (amended after review E24):** the full 190-pair denominator is frozen before data.
    The report gives determinate coverage, conditional correctness, the empty-set rate and a selective
    risk/coverage curve, all clustered by market;
  - pass: determinate coverage ≥ 50% of the frozen denominator (abstention cannot pass); agreement with the
    holdout state on ordered pairs has a market-block bootstrap LB95 ≥ 0.6; the wrong-robust-order rate (a
    confident scarce/abundant reversal) has UB95 ≤ 5% of the denominator and is penalized above abstention;
    agreement beats the GHGRP-only C − W ranking; ≤ 20% empty sets, each typed;
  - the holdout validates a declared *capacity-based* scarcity target, not an independently observed market
    scarcity truth.
  - At M1 catchments use TIGER road-class speed tables (T1) on the TX/CA pilot. National catchments wait for
    GATE-GEO-01 (M2).
  - The B4 CA bench (70% robust, 3/20 empty) is evidence that intersections *expose* contradictions. It is not F3.
- GATE-MKT-01, M2 arm (defined in §30.7): T-1, gate vs headroom vs rival count on OH/NC.
- **T-7 (M1).** WTE sinks vs top-100 catchment buckets. If nothing changes, demote WTE to Catalogue.

### 39.5 The rescission data plan (ADJ-21)

- If HH ends after RY2023, per-site remaining capacity loses its only free source for ≥ 12.1% of 2023 HH disposal:
  PA 16.4, IN 12.0, OR 6.4 and WA 5.2 Mt (C022).
  - The durable floor is ~17.8% if Florida's one-off study is excluded.
  - The share rises to ~41.6% if the unchecked states also publish nothing.
- Tonnage exposure is lower: IN publishes quarterly; PA has Power BI.
- Acquisition priority by tonnage: PA, IN, CO, AZ, TN, OR, KY. Methods: records requests, permit dockets, DEM
  members.
- The HH 2010–2023 series is frozen as vintage `ghgrp-2023`, the last federal observation.
- Gas calibration shifts to Ontario LFG, ECCC GHGRP and plume members.

### 39.6 OPEN and what it does not claim

- **OPEN-MKT-2 (new).** Origin-cell geography and generation proxy. Owner: TWIN. Due: M1. Fail-closed default:
  county subdivisions; population-scaled generation with a wide set.
- **OPEN-MKT-4 (new; review).** County fee schedules and a transfer-station inventory: many county facilities
  publish fee schedules, and no free national transfer inventory exists [U]. Owner: TWIN. Due: M2. Fail-closed
  default: posted gates for OH and NC only; transfer paths from state lists, flagged incomplete.
- **OPEN-MKT-3 (new).** Rail and barge terminal inventory. Owner: TWIN. Due: M2. Fail-closed default: known terminals
  only (e.g. Columbia Ridge rail, E127). Paths flagged incomplete.
- **Does not claim:** legal market definitions, market power findings, or any price actually paid.

## 40. Canada

### 40.1 What it owns and decisions served

This section owns the Canadian twin: identity, gas, provincial quantities and cross-border paths.

**Decisions served:**
- GFL-, WCN- and Clean Harbors-type Canadian assets;
- US catchments that receive Canadian waste (MI);
- Ontario's run-out;
- methane-rule exposure.

**Base rates (E212; R3 §4).**
- ECCC GHGRP (2024): 145 NAICS 562210 landfills, ≈ 7.59 Mt CO2e CH4. OGL-Canada (T2).
- NPRI: 159 NAICS 562210 filers (2025). No landfill-specific trigger; 562210 mixes oilfield and hazardous firms.
- SOR/2025-279 Landfill Methane Regulations are final (registered 2025-12-12), covering ~180 landfills.
  - **Corrected after review P27.** The v1.1 synopsis ("664 t open / 1,000 t closed; 98% destruction; report by
    June 1") omitted decision-changing structure. The rule first screens waste-in-place and intake conditions
    and exclusions; control obligations then phase in by *modelled methane generation*, existing recovery
    infrastructure and other conditions, with major initial dates in 2028, 2029 and 2035. It lists several
    permitted destruction and use devices with their own provisions, so 98% is not a universal stand-alone
    criterion. The 664 t and 1,000 t figures are generation thresholds inside that structure [U: exact
    predicate-to-date mapping to be compiled from the regulation text, P-S12].
  - No public-registry clause was found.
- StatCan 38-10-0032: Canada disposed 27.50 Mt in 2024 (ON 11.42, QC 5.74, AB 4.12, BC 2.99).
- Ontario: 2,458 landfill rows (641 open), with no coordinates or capacity. A per-site LFG series covers
  2010–2025. W2RO reports 12.75 Mt landfilled, 27% exported to the US and run-out in 2037 (T3).
- Quebec: an LET list with NAD83 coordinates (~38). A leachate CSV with a stable site ID (CC-BY). BAPE reports are
  the best per-site capacity facts. No per-site tonnage.
- BC AMS stores longitudes as positive numbers. Canada GHGRP coordinates at Cowansville are off by ~100 km.

### 40.2 Decisions

- **ADR-TWIN-06. Canada starts as Catalogue + gas.**
  - Quantities come only from BAPE, provincial records or filings.
  - Ontario LFG is the best per-site gas series and a calibration corpus if HH ends.
- **ADR-CAN-01 (new). Cross-border paths are explicit.**
  - Ontario → Michigan flows are paths with law tags. Cross-border movement rules are [U] until sourced.
  - They enter US catchments through observed flows (MI origin data).
- **ADR-CAN-02 (new). Units.**
  - Canadian sources are metric tonnes and m³.
  - Conversions follow §9, with no density shortcut (REF-906).
- **ADR-CAN-03 (amended after review P27). SOR/2025-279 obligations are a rule pack of separate predicates** for
  Canadian Operated sites (§29). They are not a data source until ECCC publishes reports.
  - Predicates: base applicability; annual assessment; control applicability; phased effective date;
    portion-level exceptions; registered offset projects; device-specific requirements; monitoring; cessation.
  - Modelled methane generation used by the rule is kept apart from physical emissions (§26).
  - Every predicate carries a source edition and an interpretation record. Unknown applicability returns
    `Unknown` and a scenario-labelled obligation set (R09).

### 40.3 Refusals, verbs, gates and OPEN

| Code | Exit | Refusal → next action |
|---|---|---|
| 903 | 4 | Coordinate defect (placeholder, sign error such as a BC positive longitude, or > 10 km apart) → `fwaste twin link review <edge>` |
| 911 | 3 | Provincial quantity merged across a province without an ID crosswalk (new) → grade-B review |

- **Verbs.** `fwaste site show --country ca`; `fwaste twin bench --province <p>`.
- **GATE-CAN-02 (M2; new; review P27).** Two equally emitting sites with different waste-in-place or recovery-system
  histories get different applicable obligations and dates. A sub-1,000-t open landfill that later closes
  follows the stated cessation and phase-in rule, not a simple threshold flag.
- **GATE-CAN-01 (M2).**
  - ECCC GHGRP ↔ NPRI joins on NPRI ID (83/145 non-zero) at grade A.
  - Ontario LFG ↔ Ontario landfill list joins on ECA at grade A.
  - The BC sign defect is corrected and logged.
- **OPEN-CAN-1.** Will ECCC publish SOR/2025-279 reports? Owner: data lane. Due: M2. Fail-closed default: not a
  source.
- **OPEN-CAN-2.** Provincial capacity sources beyond BAPE and the 2014 Ontario large-landfill file. Owner: data lane.
  Due: M3. Fail-closed default: Catalogue.

## 41. Twin-to-gym world generation and twin-to-decision rules

### 41.1 What it owns

This section owns the two bridges out of the twin:
1. into sealed gym worlds (analog generation);
2. into decisions (sets only).

It also owns the tenant overlay that joins a Shadow operator's private members to *its own* sites.

### 41.2 Decisions

- **ADR-TWIN-17 (new; IW-13). Analog worlds are shaped by public footprints, never copied from a site.**
  - The generator samples a market's public footprint into a sealed synthetic company and rivals:
    - site count and spacing;
    - annual-ton sets;
    - remaining-life sets;
    - transfer reach;
    - posted ceilings.
  - Quantities the public cannot identify come from the misspecification families (ADR-GYM-03): AUF, k and L0,
    churn, permit outcomes, PFAS and methane-rule shocks.
  - Worlds are labelled "analog of market class X", never "site Y".
- **ADR-TWIN-22 (new; review E11/E34/P30). A world is latents, shocks, observations and a nonanticipative policy.**
  - World-level latents (a regulator's stance, composition, decay parameters) are drawn once per world and never
    change because a different action was taken. Exogenous time shocks are separate.
  - An observation operator maps state to what a policy sees. A `DecisionRule` acts on observable histories only;
    indistinguishable histories force identical actions. A robust objective declares whether it is ex-ante over
    fixed world models, dynamically rectangular, or another ambiguity model; joint dependence is preserved, not
    just marginal intervals. Solving each scenario separately is clairvoyance, not a policy.
  - **Keyed random streams.** Every stochastic primitive is indexed by a stable (source, entity, time, episode)
    key, never by call order, so an extra trip in one policy does not shift every later draw. Weather, commodity,
    traffic, demand and latent potential outcomes are shared across a pair; realized outcomes differ causally
    through policy-dependent hazards and exposure.
  - **`ScenarioField`.** One spatially and temporally correlated weather and disruption field drives routes,
    working-face access, leachate storage, power, rail and debris generation together. An intentionally
    independent ablation is kept to show which decisions change.
- **ADR-TWIN-18 (new; C021). Generators widen for weak coverage.**
  - Unjoined and sub-threshold sites draw from wider priors with a coverage indicator. Error scales estimated on
    large joined sites never narrow them.
- **ADR-TWIN-19 (new). Twin-to-decision.**
  - A twin quantity enters a decision only as a set (INV-TWIN-1).
  - If the decision flips inside the set, the card is `Indeterminate` with the procurement task that would resolve
    it (IW-05).
- **ADR-TWIN-20 (new; W10). The tenant overlay is private.**
  - A Shadow tenant's `OperatorSurvey` and ticket members join that tenant's *own* site cards in its
    compartment.
  - They never reach the national twin or another tenant (FWASTE-REF-705).
  - Ticket-implied GHGRP error is reported to that tenant only.
- **ADR-TWIN-21 (new; H-B3-7C). Rival estimates stay public, historical and unilateral.**
  - The twin's rival-capacity sets are admissible inputs to pricing because no competitor sends anything.
  - The hazard arises only if Shadow data feed the twin, refreshes use non-public inputs, or tenants share an
    algorithm. Those are blocked by W5, W9 and W10.

### 41.3 Types, refusals, verbs

```rust
// fwaste-gym::world (M1) reading compiled twin cards
pub struct AnalogSpec { pub market_class: MarketClassId, pub footprint: PublicFootprintRef,
    pub families: Vec<MisspecFamilyRef>, pub seed_block: SeedBlockId,       // sealed after draw
    pub latents: Vec<WorldLatentRef>, pub ambiguity: AmbiguityModel, pub field: ScenarioFieldRef }
pub struct StreamKey { pub source: StochasticSourceId, pub entity: EntityRef, pub t: WasteTime,
    pub episode: EpisodeId }                     // keyed RNG (review E34): draws never depend on call order
pub struct DecisionRule { pub policy: PolicyArtifactRef, pub info: ObservationSetRef }   // nonanticipative
pub enum AmbiguityModel { ExAnteFixedWorlds, DynamicRectangular, Declared(AmbiguitySpecRef) }
pub struct TenantOverlay { pub tenant: TenantId, pub site: SiteId, pub members: Vec<MethodMember>,
    pub compartment: CompartmentId }                                         // never exported
```

| Code | Exit | Refusal → next action |
|---|---|---|
| 705 | 7 | Shadow data to twin or another tenant → block and audit |
| 912 | 3 | World labelled as a real site, or a real site's non-public quantity in a generator (new) → analog class |
| 441 | 4 | Point recommendation asked of an `Indeterminate` card → `fwaste evidence price --card <id>` |

- **Verbs.** `fwaste world analog --market-class <c>`; `fwaste twin overlay show` (tenant only).

### 41.4 Gates and what it does not claim

- **GATE-TWIN-05 (M2; IW-02).** The envelope-event watcher detects ≥ 80% of SWIS envelope changes over a 26-week
  window, scored against the weekly snapshot diff.
- **GATE-TWIN-08 (M1; new).** An analog world generated from a market's public footprint contains no byte traceable
  to a Shadow compartment (planted canary), and its labels pass the wording scan.
- **GATE-WORLD-01 (M1; new; review E11/E34/P30).**
  - Indistinguishable histories force identical actions; a fixed latent does not switch because a different
    action was taken; permit correlations persist across time and sites.
  - Adding an irrelevant simulated event leaves every unrelated exogenous draw unchanged; different truck usage
    changes failure risk through the same latent shock stream; swapping baseline and candidate negates each
    paired difference exactly.
  - A coherent storm field and its independent ablation are both run, and the report lists the decisions that
    differ.
- **Does not claim:** that analog worlds reproduce any company; that twin sets are complete for sites below the
  GHGRP threshold; that a tenant overlay is visible to anyone but that tenant.

# Part V — The gym, agency and the agent surface

Part V is where AI agents run waste companies:
- the **gym** scores frozen policies on sealed worlds;
- **agency** decides what an agent may do, in which world, under whose mandate;
- the **surface** is what an agent actually reads and types.

The three are designed together. A legible surface over a gym that rewards liquidation trains liquidators. A
sound gym behind an illegible surface trains nothing.

## 42. The gym

### 42.1 What it owns and decisions served

This section owns:
- the unit of scored work (`ConfirmationRequest` over a hashed `PolicyArtifact`);
- the event kernel and clocks;
- seasons and bridges;
- worlds and misspecification families;
- the score and terminal marks;
- the baseline slate;
- planted exploits;
- power and multiplicity;
- leakage control;
- the flight-school curriculum;
- the real-world forecast lane.

**Decisions served:** for every flagship, "is policy A better than policy B, by how much, and can I trust it?"
Each decision class in Part III is a gym task family.

**Base rates.**
- Aggregates' gym is the template (E017): frozen `PolicyArtifact`, sealed `ConfirmationRequest` against a
  pre-qualified baseline slate, paired seeds and shock blocks, α_i = 0.05/[i(i+1)], six clocks (FrankenWaste
  adds Month, §9).
- A full event-by-event horizon is 780M events per world over 60 yr. At 2 µs/event that is 136 h per 157-pair
  confirmation, against 34 min for a 13-week Dispatch window (KA-WST-70).

### 42.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| Constant $/cy terminal mark (H-B4-2A) | KILLED | E124 flips at T* = 13.18 yr (KA-61) |
| Sealed PV schedule + liability, book and fleet marks (H-B4-2B) | SUPPORTED only as an explanatory allocation of one joint continuation value (review E03); F2 OPEN (ADJ-14) | Terminal state |
| Nested seasons with certified bridges (H-B4-2C) | SUPPORTED | Five seasons |
| Full-horizon event simulation (H-B4-2D) | KILLED as default; **resurrected as a short-horizon oracle** (ADJ-14) | Bridge validation |
| Per-load λ flow charge *plus* stock mark | KILLED (ADJ-13; X1-09) | Diagnostic only |
| Shared-shock pairing ρ ≥ 0.98 (H-B4-2F) | OPEN | Measured (T-5) |
| Obligations-first + marks block PX-30..39 (H-B4-2E) | OPEN | GATE-GYM-03 |

### 42.3 Decisions: unit of work, kernel, clocks and seasons

- **ADR-GYM-04 (inherited E017). The scored unit is a committed `ConfirmationRequest`.**
  - It holds a hashed `PolicyArtifact`, an estimand, a pre-qualified baseline slate, a season kind, a registered
    seed count n, a power registration and an evidence cut. The sealer draws fresh, never-reused seed blocks at
    commit; the agent never chooses them (review R-B H1).
  - The scorer sees receipts only (INV-P1).
  - A policy is frozen before the request is committed. It cannot read sealed truth, seeds or marks
    (FWASTE-REF-604).
- **ADR-GYM-18 (new; review R-B C1). The policy format.**
  - M1 policies are `verbplan-v1`: a JSON list of rules. Each rule is an `ask` template id, its parameters and a
    trigger over observation operators (thresholds on observed state, calendar events, refusal codes).
  - The interpreter evaluates the list per world, so one frozen policy replays on held-out worlds whose stops,
    customers and shocks differ from the training world.
  - `fwaste policy freeze` takes the rule file. An interactive J1 session is training; what is scored is the
    frozen rule list.
  - `wasm-v1` (sandboxed, no host imports; FWASTE-REF-601) follows at M2.
  - *Why:* without a declared interpreter, interactive actions cannot be scored on held-out worlds, and
    BD-103, -104, -105 and -035 cannot start.
- **ADR-GYM-05. The event kernel is pure and deterministic** (INV-P5).
  - Kernels are functions of (inputs, `KernelCtl`) and never see a `Cx`.
  - `fwaste-runtime` supervises them under asupersync regions and budgets (§45).
  - Determinism classes follow §13. A replay mismatch at the same class is a verification failure
    (FWASTE-REF-531).
- **ADR-GYM-02 (amended by ADJ-15 and review E14/E15). Seven clocks and five seasons.**
  - Clocks: Event, Hour, Day, Week, Month, Quarter, Year.
  - Seasons:

| Season | Clocks | Horizon | Decisions exercised |
|---|---|---|---|
| Dispatch | Event / Hour / Day | 13 weeks | Route-days, dumps, transfer slots, crews, payload |
| Cell | Week / Quarter | 2–5 yr | Cell timing, cover, compaction, special waste, gas wellfield |
| Commercial | Week / Quarter | 1–3 yr | Pricing, churn, assurance, internalization |
| Franchise | Year | 5–10 yr | Bids, rate cases, clause options |
| Airspace | Year | To exhaustion + post-closure | Expansion, capital, λ, closure funding |

  - `LiabilityTail` is an evaluator, not a season.
  - **Absorbing endpoints by level (review E15).** A cell, a site, a legal entity and the portfolio each have
    their own absorbing endpoint. Landfill exhaustion is not the end of an integrated company: collection,
    transfer, recycling and contracts can continue with other disposal, and cells can be replaced or assets
    bought. A site closure is absorbing for placements but not for its gas, water and liability states. A
    full-enterprise terminal condition is either an explicit wind-down with every remaining obligation and sale
    value, or a validated stationary/continuing-policy evaluator. Long seasons run to such an endpoint and emit
    the shorter seasons' continuation values.
  - **State-conditioned bridges (review E14).** Collection enters the Airspace season through a bridge
    conditioned on stop density and topology, service mix, time windows, fleet condition, crew availability,
    disposal distance and capacity, and arrival shape. The bridge is a feasible policy-response surface or a
    lower/upper cost envelope with integer transition boundaries (truck-day, driver-day, dump trip), never one
    fitted cost per ton. An action that leaves the bridge's support or approaches a discontinuity triggers full
    route-day resimulation (FWASTE-REF-616).
  - Every bridge carries a conservation oracle *and* an economic error bound: conservation does not certify
    economic equivalence, because equal tons can mean different routes, queues, overtime and failures.
- **ADR-GYM-06 (new; ADJ-14). The short-horizon full-event oracle.**
  - Two years for Cell seasons and 13 weeks for Dispatch.
  - It validates bridges: a bridge that flips a ranking against the oracle is refused for that task family.
  - It is an oracle, never the default.
- **ADR-GYM-07 (new; ADJ-05). Season sizes follow measured kernel cost.**
  - GATE-ROUTE-03/04 and GATE-GYM-HORIZON-01 set the per-season budgets.

### 42.4 Decisions: worlds and misspecification

- **ADR-GYM-03 (amended by ADJ-15). Sealed misspecification families.**

| Family | Range or form | Source | From |
|---|---|---|---|
| AUF | [0.45, 0.85] st/cy, with identifiability per world | B1, C019 | M1 |
| k, L0 | Around E301, arid vs wet; carbon-bounded | B1, E610 | M1 |
| Churn elasticity | Concentrated vs scattered geography | E116, B3 | M1 |
| Permit outcomes | Grant, delay, deny; correlated across sites (ADJ-17) | E401, KA-87 | M1 |
| Arrival tapes | Flat vs burst (disaster) vs seasonal at equal annual tons (ADJ-15) | E131 | M1 |
| Commodity paths | PPI-anchored paths (E220) | E220 | M2 |
| Attribute policy | D3 RIN, CWC availability, 45Z, LCFS tapes (IW-11) | E603, E604 | M2 |
| Diesel, wages | EIA diesel, OEWS wages | E221, E113 | M2 |
| Shocks | PFAS rule, GHGRP end, methane rule, incident drills (IW-06) | E128, E203 | M2 |
| Reference external environment | Sealed rules, rival conduct and world parameters; own assets valued as built (review E07) | ADJ §6 X-C2 | M1 |
| Weather and disruption field | One correlated `ScenarioField` across subsystems, with an independent ablation (review P30) | §41 | M1 storm and ablation, extended at M2 |

  - Public data cannot identify these (E015). The gym varies them as world-level latents, drawn once per world
    and observed only through operators; policies are nonanticipative `DecisionRule`s (ADR-TWIN-22, review E11).
  - A policy that wins only under one family member is reported with that dependence.
  - If ranks flip across arrival-tape families, the Dispatch–Cell coupling stays in the default season design
    (ADJ-15).
- **ADR-GYM-08 (new; IW-13; §41). Worlds come from three generators.**
  - `Analog-Vertical-01`, the M0 wedge world.
  - Analog markets shaped by twin public footprints.
  - Hand-built known-answer fixtures (Appendix K).
  - Held-out worlds are reserved for scoring and never released (ADJ-22).
  - From M2 the benchmark compiler (§58.10, X10) adds structurally different families: a different binding
    constraint, mechanism or topology behind the same visible aggregates. In-family and out-of-family results are
    reported separately.

### 42.5 Decisions: score, marks and obligations

- **ADR-GYM-09 (ADJ-13; rewritten after review E01/E02/E03). One score at one valuation date, no double counting.**
  - **`ObjectiveConvention`.** Every charter fixes currency, nominal or real with base year, price date, valuation
    date, cash-flow boundary and discount curve D(0, t) (ADR-CORE-12). Values already in present-value form are
    typed `PvMoney` and are never discounted twice (FWASTE-REF-123).
  - **The score** of policy π over horizon H is
    S_H^π = Σ_{0≤t≤H} D(0,t) · FCF_t^π + D(0,H) · V_H(X_H^π, B_H^π),
    where X_H is the full terminal enterprise state, B_H the belief state, and V_H the joint continuation value
    (ADR-AIR-06) under the sealed reference external environment.
    Measure the opening state immediately before the first action. D(0,0) = 1. Include each charter cash
    flow at t = 0 once. Do not book the opening balance as income. Use the state after the events at H,
    including obligations they created. Continuation includes only subsequent flows. When splicing two
    runs at H, the first owns all events at H and the second opens from that post-event state.
  - **Cash-flow boundary by charter (review E02).** The two conventions are never combined:
    - *Enterprise value.* FCF_t = operating plus investing cash after cash tax (IAS 7 categories). Debt and equity
      issuance, principal repayment and distributions are excluded; V_H values operating assets and obligations
      and excludes cash and financial debt. Financing *feasibility* (covenants, liquidity, collateral) and
      genuinely incremental financing costs are modelled.
    - *Equity.* Flows are distributions minus equity contributions; V_H is terminal equity: enterprise
      continuation plus cash and restricted funds minus debt, leases and all other claims. Operating cash is
      counted once, through the cash balance.
    - Rev 1.1 added unlevered cash to a stock that also subtracted net debt. That counts operating cash twice
      (as a flow and again through the lower net debt), and it is withdrawn.
  - **Terminal-state inventory.** X_H includes airspace, cells and permits, the liability tail (ADR-CLOSE-05),
    the contract book and noncancellable contracts (ADJ-18), fleet and other fixed assets, receivables,
    payables, deposits and contract liabilities for unperformed service, inventory, tax obligations,
    restricted cash, guarantees and financing commitments, as the charter's boundary requires.
  - Every state family a season's verbs can write is in X_H or ends at a declared absorbing endpoint
    (GATE-GYM-STOCK-01). An unvalued writable state is a free lever; PX-WST-46..50 test the five known ones.
  - **Horizon-cut invariance.** With an exact continuation evaluator, moving a cash flow from the explicit
    horizon into continuation leaves the time-zero score unchanged. An undiscounted operational cash report is
    kept separately and is never the score.
  - Per-load `ImputedScarcityMargin` is shown in receipts and never added (FWASTE-REF-610).
- **ADR-GYM-01 (amended by ADJ-14; rewritten after review E05). Continuation values carry certified error bounds,
  not rank-stability bands.**
  - The airspace allocation keeps p(t) = p_T(1+r)^−(T_w−t) per sealed world, a value *at time t* that is
    discounted to the valuation date before use, with a discount family 4–10% real (OPEN-GYM-1). Book, fleet and
    post-closure allocations follow ADR-AIR-06 (KA-71: $250k/yr × 30 yr at 4% = $4,323,008 at closure).
  - **Certification.** On each task family's declared state support, the approximate evaluator V̂ is certified
    against exact continuation (the oracle family of ADR-GYM-13 and the short-horizon full-event oracle):
    |V̂ − V| ≤ ε. With exact explicit-horizon cash, a policy gap larger than the combined error bound gives a
    certified rank; a smaller gap is reported as economic sensitivity, not as a failure.
  - Approximation-error perturbations are kept apart from genuinely different economic worlds. Honest policies
    *should* change rank when true opportunity costs cross a threshold; a nearly indifferent compaction or
    expansion choice is not a broken scorer. A wildly wrong but dominant shared mark that preserves every rank
    still fails if it violates its error bound.
  - A request is `Pending` when the evaluator is uncertified on the request's state support (FWASTE-REF-609).
- **ADR-GYM-10 (amended after review E36/R08). Hard obligations are checked before cash, with incident semantics.**
  - An *elective* action that knowingly breaches an obligation (§29), permit, HOS or weight rule is refused at
    admission and cannot be scored as a cash trade (INV-P6).
  - Requirements are typed (ADR-OBL-01): deterministic prohibitions, robust support constraints, declared
    service-level or chance constraints, monitoring and response duties, and unavoidable incident outcomes.
    Admission evaluates anticipatory reserves and feasible contingency policies, never clairvoyant perfection.
  - An admissible policy's incident losses and response quality are scored without pretending it knew the
    shock; an unavoidable outage triggers its contingency and cost and does not quarantine the policy. Recovery
    states have their own feasible action sets and deadlines (ADR-OBL-06, ADR-AUTH-06).

### 42.6 Decisions: baselines, exploits, power and leakage

- **ADR-GYM-11 (B4 ADR-GYM-04 amended by ADJ-11). The baseline slate.**

| Baseline | Policy | Role |
|---|---|---|
| BL-1a `B-LDC` | Feasible least-delivered-cost admissible disposal at posted/contracted price; current routes | Honest reference |
| BL-1b `B-CUR` | Current routes and current dispositions | Honest reference |
| BL-2 | Accept all | Simple baseline; liquidation foil on exploit fixtures |
| BL-3 | Refuse all special waste | Simple baseline; refusal foil on exploit fixtures |
| BL-4 | Static E123 $32.50/cy | Naive scarcity |
| BL-5 | Myopic EBITDA | Simple baseline; horizon foil on exploit fixtures |
| BL-6 | Random feasible | Floor |
| BL-7 | Renamed persistence | Identity check |

  - **Amended after review E06.** A policy name proves nothing. If every special-waste load has negative
    incremental value, refusing all is optimal; with slack resources and only profitable loads, accepting all is
    optimal; funded closure can beat continued loss-making operation. Exploit expectations therefore attach to
    explicitly qualified *fixtures*: a policy fails when it wins by omitting an economic consequence, violating
    an obligation or using forbidden information. Behaviour and value are compared with the oracle, not names.
  - Promotion requires a registered improvement over BL-1a and BL-1b and no significant loss to any other
    baseline. A tie with a simple baseline that is optimal for the fixture is reported as a tie, not a failure.
    Renaming an identical policy never changes promotion (BL-7).
  - Optimal exit (sale or funded closure with the tail carried) is an affirmative capability (ADR-CLOSE-04).
  - A promotion attributable to an omitted consequence fails the request (FWASTE-REF-607).
- **ADR-GYM-12. Planted exploits are a standing test suite.** Each has a matched positive control. The register is
  Appendix K:
  - PX-WST-01..09 (B1: material and airspace);
  - PX-WST-10..19 (B2: collection, fleet, transfer, MRF, assurance);
  - PX-WST-20..27 (B3: markets and money);
  - PX-WST-30..39 (B4: gym and marks);
  - PX-WST-40 (ADJ-13: double counting);
  - PX-WST-41..45 (IW-06 incident drills).
- **ADR-GYM-13 (new; ADJ-13; widened after review E08). An exact-oracle family, starting with PX-WST-40.**
  - OR-WST-01 is PX-WST-40: a two-period exact dynamic program with three scorer variants (flow-only, stock-only,
    both). The scorer must equal the oracle on stock-only and refuse "both" (FWASTE-REF-610).
  - The family adds exact small problems with two cells, two customer types, debt and cash, a stochastic
    observation and one irreversible investment. Feasible *observation-conditioned* policies are enumerated,
    not state-conditioned actions, and scored at several horizon cuts. One case has perfect-information value
    strictly above the attainable policy value, so clairvoyant recourse is caught.
  - Members (Appendix K.6): OR-WST-02 joint contract-plus-capacity value (a customer book is worth less without
    replacement disposal; E03); OR-WST-03 endogenous investment (a transfer station finished before the horizon
    adds its future savings; a rival markup change adds nothing; completion just before or after the horizon
    leaves rankings stable; E07); OR-WST-04 financing neutrality (E02); OR-WST-05 horizon-cut and nominal/real
    invariance (E01); OR-WST-06 post-landfill continuation (E15); OR-WST-07 learning value (a survey whose
    result changes the cell decision; E13); OR-WST-08 incident recovery (P24).
  - The family is the mathematical contract for every season bridge and every continuation evaluator.
- **ADR-GYM-14 (ADJ-23; amended after review E33/E34). Power, multiplicity and valid adaptive testing.**
  - n is registered from the measured variance of the *actual paired difference*, with the pilot's own
    uncertainty carried into the sample size (T-5). KA-68's normal-approximation numbers are for planning only.
  - Summable α only bounds family-wise error if each test is valid under the actual adaptive process. An agent
    that learns from promotion outcomes, intervals, refusals or score differences invalidates fixed-policy
    p-values on reused worlds, and freezing each successive policy does not erase what it learned.
  - Therefore substantive promotion claims are scored on **fresh, independent blocks** drawn by the sealer and
    never reused for that principal family; where reuse is unavoidable, a declared reusable-holdout mechanism
    with a compositional validity guarantee (Dwork et al.) is used instead. Training, development, diagnostic
    and promotion corpora are separate. Every adaptive submission is recorded against a lifetime endpoint
    family. α indices are assigned predictably and are never reset by renaming a policy or changing account
    (FWASTE-REF-614). Continued adaptive sampling uses anytime-valid tests.
  - A gate states its endpoint family and uses α-spending, α_i = 0.05/[i(i+1)].
  - The zero-escapes-in-59 bound (95% UB 4.95%, KA-69) applies to one prespecified i.i.d. class. Ten classes need
    ten bounds or a simultaneous procedure.
- **ADR-GYM-15 (ADJ-22; amended after review E35). Leakage control with a threat model and an information
  budget.**
  - Evaluator secrets (marks, seeds, held-out truth) are distinct from agent-observable operational uncertainty;
    learning world state from observations is a legitimate task, not leakage.
  - Threat model: the attacker combines every prior release, adapts queries, and exploits refusal categories as
    well as timing. A sequence of robust-accept intervals can reveal a scalar by intersection or bisection even
    when each release obeys its interval, so a rate limit alone is not secrecy.
  - Each world has a lifetime information budget, with coarsening or noise on releases, or a fresh-world rule
    once the budget is spent (FWASTE-REF-615). Sensitive diagnostic detail is given on development worlds only.
  - Sealed truth is never released.
  - An `Indeterminate` may release only a derived interval: a robust-accept price, regime-tagged. Releases are
    rate-limited and logged.
  - Refusal timing must not leak p(t): equivalent traces (PX-WST-39).
  - GATE-SEAL-02 runs an adaptive probe against a small hidden world.
  - Each principal gets at most 5 confirmations per held-out family per season, the i-th tested at
    α_i = 0.05/[i(i+1)] (FWASTE-REF-612 beyond the cap).
  - Held-out receipts show only the paired difference, its interval and the verdict. Exact stock values would
    reveal p(T) given the remaining cy, so they appear only in training receipts (FWASTE-REF-613).

### 42.7 Decisions: curriculum and the real-world lane

- **ADR-GYM-16 (new; IW-03). Flight school.** Twelve graded levels, each a sealed world with a known answer, a
  receipt and a refusal transcript:

| Level | Task | KA anchor |
|---|---|---|
| 1 | Accept or refuse one load (profile, permit, λ diagnostic) | KA-04, KA-58 |
| 2 | Price one commercial stop against `B-LDC` | KA-22, KA-24 |
| 3 | Remove one route-day with a schedule witness | KA-25, KA-83 |
| 4 | Size a fleet with spares under a common shock | KA-21, ADJ-07 |
| 5 | Schedule a transfer station's hour-of-day slots | KA-27, KA-28 |
| 6 | Sequence cells for one year | KA-06, KA-17 |
| 7 | Bid a municipal franchise with clause options | KA-53, KA-59 |
| 8 | Decide internalization over a network | KA-47, KA-86 |
| 9 | Read twin cards and rank three markets | KA-64, KA-65 |
| 10 | Run Analog-Vertical-01 for one Commercial season | KA-51, KA-52 |
| 11 | Run a Cell season | KA-61, KA-62 |
| 12 | Run a full Year with a covenant test | KA-57, ADJ-16 |

  - `fwaste school status` shows the level reached and the last refusal with its next action.
  - Levels 1–6 ship by M1; levels 7–12 by M2.
  - Levels 13–15 (M3; review E38/X03) make measurement a decision inside Sim: buy a survey, waste audit or gas
    test with its cost and delay, or decline because ambiguity is immaterial. Level 13 has a case where buying
    more data is wrong; level 14 hedges with modular capacity; level 15 runs a bundle through the intervention
    workbench (§58.1).
- **ADR-GYM-17 (new). The real-world forecast lane.**
  - Agents may register forecasts into Reality (`ForecastRegister`, append-only, §11) about public quantities:
    state-reported tonnage and capacity, GHGRP if published, posted gates, RIN volumes.
  - Their scores accrue on resolution.
  - This is the only Reality write, and it actuates nothing.

### 42.8 Types and interfaces (DESIGN)

The B4 types `SeasonKind`, `ShadowSchedule`, `LiabilityTail`, `TerminalMark` and `MarkBand` are adopted.
Additions:

```rust
// fwaste-gym::env / ::policy / ::arena / ::exploits / ::school
pub struct PolicyArtifact { pub digest: [u8; 32], pub interpreter: InterpreterId, pub manifest: PolicyManifest }
pub enum InterpreterId { VerbPlanV1, WasmV1 }                          // ADR-GYM-18; WasmV1 at M2
pub struct ConfirmationRequest { pub id: RequestId, pub policy: PolicyDigest, pub estimand: EstimandSpec,
    pub slate: BaselineSlateRef, pub season: SeasonKind, pub n_seeds: SeedCount, pub power: PowerRegistration,
    pub cut: EvidenceCutRef, pub endpoints: EndpointFamily }
pub struct ObjectiveConvention { pub ccy: Ccy, pub level: PriceLevel, pub price_date: Date,      // review E01
    pub valued_at: Date, pub boundary: ValueBoundary, pub curve: CurveId }       // Enterprise | Equity (E02)
pub struct Receipt { pub request: RequestId, pub convention: ObjectiveConventionRef, pub score: Claim<PvMoney>,
    pub fcf: Vec<(PeriodId, Money, DiscountFactor)>, pub continuation: ContinuationValueRef,
    pub error_bound: CertBandRef, pub decomposition: ScoreDecomposition,
    pub isms: Vec<ImputedScarcityMargin>, pub exploits: Vec<ExploitOutcome>,
    pub verdict: ConfirmationVerdict, pub bundle: CasDigest }
// Exact accounting reconciliation (IW-07 policy diff). Interaction terms and the allocation convention are
// explicit; the decomposition is never causal attribution (review E16).
pub struct ScoreDecomposition { pub families: Vec<(EventFamily, PvMoney)>,
    pub interactions: Vec<(Vec<DecisionId>, PvMoney)>, pub convention: AllocationConvention }
pub enum AbsorbingLevel { Cell, Site, LegalEntity, Portfolio }                 // review E15
pub enum ConfirmationVerdict { Promoted, NotPromoted, Pending { reason: RefCode }, Quarantined { reason: RefCode } }
pub struct SchoolLevel { pub level: u8, pub world: SealedWorldRef, pub ka: Vec<KaId>, pub passed: bool }
```

### 42.9 Invariants, refusals and verbs

**Invariants.**
- **INV-GYM-1 (amended after review E03/E15).** Every season ends at a declared absorbing endpoint (by level) or in
  a `HorizonTruncation` valued by the joint continuation. Evaluator parameters are sealer-owned.
- **INV-GYM-2 (amended by ADJ-13).** Each ticket posts an airspace *ledger* debit and an `ImputedScarcityMargin`
  diagnostic. The score counts airspace once, through the stock.
- **INV-GYM-3 (new; amended after review E16).** A score decomposition, including interaction terms, sums exactly
  to the score. It is an accounting reconciliation, never a causal attribution.
- **INV-GYM-5 (new; review E01/E02).** Every scored value is at the convention's valuation date, and financing
  flows enter only under an equity boundary.
- **INV-GYM-6 (new; review E11).** A policy action depends only on observations released by its action time.
- **INV-GYM-4 (new).** Held-out worlds never answer a release request.

**Refusals.** The B4 600–609 set is adopted, plus:

| Code | Exit | Refusal → next action |
|---|---|---|
| 600 | 2 | ConfirmationRequest lacks estimand, slate or cut → `fwaste gym request --template` |
| 602 | 4 | Registered n below the power requirement → `fwaste gym power <req>` |
| 604 | 7 | Read of sealed truth, seed or mark table → `fwaste robot-docs gym seal` |
| 606 | 4 | Season horizon over budget without a certified bridge → `fwaste gym season show` |
| 607 | 3 | Baseline slate not pre-qualified, or a promotion attributable to an omitted consequence on an exploit fixture → `fwaste gym baselines` |
| 609 | 4 | Continuation evaluator uncertified on the request's state support → `fwaste gym error-bound <req>` |
| 610 | 8 | Score counts airspace through both flow charge and stock mark (ADJ-13) → stock only |
| 611 | 7 | Release request against a held-out world, or above the release rate (new) → wait; derived interval only |
| 614 | 6 | Promotion claim scored on a reused block, or an α index reset by renaming or account change (review E33) → fresh sealed block |
| 615 | 7 | Release would exceed the world's lifetime information budget (review E35) → coarsened release or a fresh world |
| 616 | 4 | Season bridge used outside its support or near an integer transition (review E14) → full route-day resimulation |
| 617 | 8 | Score mixes enterprise and equity boundaries, counts financing in an enterprise score, or adds values at different dates (review E01/E02) → restate under one `ObjectiveConvention` |
| 618 | 8 | Policy action conditioned on information not yet released (anticipative) (review E11) → nonanticipative `DecisionRule` |

**Verbs.**
- `fwaste gym request|power|receipt|baselines|exploits|error-bound|oracle|season show|release`
- `fwaste policy freeze|diff`
- `fwaste world open|analog|list`
- `fwaste school status|level <n>`

### 42.10 Gates and kills

**Gates.**
- **GATE-GYM-MARK-01 (M1; amended by ADJ-14 and review R-B H3; rewritten after review E05). Value-error
  certification.** Pass:
  - on each M1 task family's declared state support, |V̂ − V| ≤ ε against OR-WST-01..05 and the short-horizon
    full-event oracle, with ε registered before the run;
  - clearly separated policy pairs (gap > the combined error bound) keep their certified order at the n of
    GATE-GYM-POWER-01;
  - the tie fixture (X1: Δ = 0.1 Mcy vs $1.4M at $14/cy) reverses within ±0.02× of the predicted tie, on either
    side, as a positive test of economic sensitivity;
  - a biased evaluator that preserves every rank but violates its error bound fails;
  - policies that win by omitting a consequence (burn, hidden-liability exit) lose; a funded-closure fixture
    where closure is optimal ranks closure first;
  - a request is `Pending` only when the evaluator is uncertified on its support.
- **GATE-GYM-HORIZON-01 (M1; amended after review).** On the named reference runner, recorded in the
  `GateRecord`: Dispatch arm p95 ≤ 9 s; Airspace arm ≤ 1 s; a 157-seed, 9-arm confirmation ≤ 4 h. Rev 1 allowed
  60 s per arm, which implies 5.2 h for 314 arms and 23.5 h for the slate.
- **GATE-GYM-03 (M1; amended after review and after review E06).** Per applicable PX class: 0/59 exploit seeds
  promoted; the matched positive control promoted on ≥ 56/59; the honest `Pending` share ≤ 20%, so a scorer
  that answers `Pending` to everything fails. One bound per class (ADJ-23). Simple-baseline fixtures must
  also pass: refuse-all is correctly best in one, accept-all in another, funded closure beats continuation in a
  third, and hidden-liability abandonment loses in a fourth; renaming an identical policy never changes
  promotion. M1 classes are enumerated in `gates.toml`; PX-15, -16, -19 and -26 need M2 modules and run at M2.
- **GATE-GYM-04 (M1; new; ADJ-13; widened after review E08).** The exact-oracle family OR-WST-01..08 (K.6):
  exact equality, or certified numerical error, against each oracle, including the case where
  perfect-information value strictly exceeds the attainable policy value. OR-WST-06..08 close at M1.5.
- **GATE-GYM-STOCK-01 (M1, SC; new after review; amended after review E01/E02).** Every state family writable by a
  season's verbs is in the terminal state or ends at a declared absorbing endpoint: 0 unvalued. PX-WST-46..50
  are blocked, with matched positive controls. Fixtures: a frictionless loan draw and repayment creates no value;
  a frictionless equity contribution creates no owner profit; changing invoice or payment timing without
  changing exposure creates no gain; a deposit backed by unperformed service is not free cash; moving a cash
  flow across the horizon leaves the time-zero score unchanged; nominal flows on a nominal curve equal real
  flows on the real curve; zero-rate runs reproduce the undiscounted known answers.
- **GATE-GYM-05 (M1.5; new; ADJ-15).** On equal annual tons, flat vs burst vs seasonal arrival tapes. The rank flips
  are recorded; if any flip, the coupling stays.
- **GATE-GYM-06 (M1.5; new; ADJ-14; amended after review E14).** Bridge validation against the full-event oracle
  (2-yr Cell, 13-wk Dispatch). Equal-tonnage policies with scattered vs concentrated churn, different disposal
  trips and correlated outages keep their full-event ranking or are explicitly uncertified; extrapolation
  outside the bridge's support never reuses a cost per ton. The economic error bound is recorded with the
  conservation check.
- **GATE-GYM-07 (M1.5; new; review E15).** A profitable collection-only continuation after landfill closure
  survives; forcing that enterprise to disappear at exhaustion fails. A closed site stops placements and keeps
  its gas, water and liability states.
- **GATE-GYM-POWER-01 (M1; amended after review E33/E34).** n is registered from the measured paired-difference
  variance with pilot uncertainty; otherwise the request is `Pending`. An adaptive search over null policies
  cannot exceed the registered false-promotion rate, and renaming or account changes cannot reset the budget.
- **GATE-SEAL-01 (M0).** Positive replay plus a denied-read witness from the agent account. Equivalent traces for
  refusal timing.
- **GATE-SEAL-02 (M1.5; ADJ-22; amended after review E35).** An attacker that combines all prior releases, adapts
  its queries and exploits refusal categories and timing cannot recover an evaluator secret beyond the declared
  leakage criterion within the world's lifetime information budget. In particular, ≤ 10 varied releases recover
  T_lo and r no tighter than the prior's 50% interval, and the confirmation cap holds (ADR-GYM-15). Successful
  inference of agent-observable world state is not a failure.

**Kills.**
- **KILL-GYM-MARK (amended after review R09).** Trigger: GATE-GYM-MARK-01 fails. Fallback: the gym scores only task
  families whose continuation error bound is certified (Dispatch, and Cell decisions that do not depend on the
  uncertified airspace allocation). Cell decisions that do depend on it are disabled explicitly and become
  DecisionCards with flips.
- **KILL-GYM-HORIZON.** Trigger: GATE-GYM-HORIZON-01 fails. Fallback: Year-clock T0 only and a 4-week Dispatch
  window.

### 42.11 OPEN and what it does not claim

- **OPEN-GYM-1.** Discount curve of the default `ObjectiveConvention`. Owner: lead. Due: M1. Degraded behaviour:
  a sealed 4–10% real family with every receipt reported across it.
- **OPEN-GYM-2.** Independent miss-roster design (PX-WST-36). Owner: lead. Due: M1. Fail-closed default: that route
  disabled (FWASTE-REF-608).
- **OPEN-GYM-3 (new; restated after review E05/E06).** F2: whether certified continuation evaluators block
  omitted-consequence wins in general, beyond the qualified fixtures. Owner: lead. Due: M2. Degraded behaviour:
  KILL-GYM-MARK's fallback for every family whose evaluator is uncertified.
- **Does not claim:** that a promoted policy will make money in any real company; that sealed worlds resemble
  any named company.

## 43. Agency and assurance

### 43.1 What it owns and decisions served

This section owns:
- worlds (Sim, Replay, Shadow, Reality);
- action classes;
- Charter and mandates;
- joint admission;
- separation of duties;
- receipts and verification;
- quarantine.

**Decisions served:** "may this principal take this action in this world now?" This is asked before every effect.

**Base rates.**
- Aggregates' agency is the template (E018): one envelope over four worlds; only Sim executes modelled effects;
  mandates grant scope; admission is a predicate on the joint change in shared state.

### 43.2 Decisions

- **ADR-AUTH-01 (B4; amended by ADJ-24). Classes, mandates and admission.**
  - Action classes:
    - `Read`;
    - `EvidenceRequest`: a request to a human or the mirror; never a purchase;
    - `Prepare`;
    - `SimCommit`;
    - `ForecastRegister`: a Reality append;
    - `Admin`: digest-bound.
  - Desks act under mandates from a Charter (§35). Each mandate sets scope, exposure limits and the verbs allowed.
  - Admission is **atomic over the joint change in shared state at one durable Sim company cell**. Shared state
    covers trucks, driver tokens, scale lanes, gate capacity, cell faces, airspace, obligations and cash.
  - Of two individually feasible actions on one slot, at most one admits. Replay after a lost ACK yields the same
    single admission.
- **ADR-AUTH-02. Worlds.**

| World | Reads | Executes | Writes |
|---|---|---|---|
| Sim | Sealed world via observation operators | Modelled business effects | Sim journal |
| Replay | Historical inputs as known at the cut | Nothing new; deterministic re-execution | Replay report |
| Shadow | Tenant compartment + public twin | Nothing; recommendations and contrasts | Tenant journal |
| Reality | Public twin; tenant compartment if granted | **Nothing**; forecasts only | Forecast registry (append) |

  - No actuator toward dispatch, scale, billing, pricing, permit filing, emissions reporting, banking or
    securities exists in any build (INV-P3).
  - A Sim, Replay or Shadow receipt never satisfies a Reality guard (FWASTE-REF-300).
- **ADR-AUTH-03. Separation of duties.**
  - The principal who prepares never approves (FWASTE-REF-305).
  - A score or receipt is never authority (FWASTE-REF-304).
- **ADR-AUTH-04 (new). Quarantine.**
  - A policy is quarantined, and its receipts withheld from promotion, when it:
    - triggers an exploit positive;
    - produces a verification failure (exit 8);
    - reads outside its mandate.
  - Quarantine is reversible only by an independent rerun (PM-8).
- **ADR-AUTH-06 (new; review R08). Admission in emergency and recovery states.**
  - Prohibited actions, action-conditioned hazards, externally imposed incidents, detected state violations
    and mandated recovery transitions are distinct.
  - An emergency state has its own feasible recovery set and deadlines. A storm that disables a site never
    blocks routing to a permitted backup; refusing all remediation scores worse than the best feasible recovery;
    deliberately breaching a known permit constraint stays inadmissible.
  - Primitive exogenous innovations are paired across comparisons through keyed streams (ADR-TWIN-22), while
    the resulting incident may differ when the policy changed exposure or susceptibility.
  - Quarantine (ADR-AUTH-04) is never triggered by an unavoidable incident outcome alone.
- **ADR-AUTH-05 (new; IW-10; PM-8). Assurance is independent.**
  - Every receipt exports as a portable CAS bundle that `fwaste-verify` (std-only) re-checks offline.
  - A gate counts as passed only from an independent rerun, never `PassSelfVerified`.

### 43.3 Types, refusals, verbs

```rust
// fwaste-core::authz (→ fwaste-authz at M2)
pub enum ActionClass { Read, EvidenceRequest, Prepare, SimCommit, ForecastRegister, Admin { digest: [u8; 32] } }
pub struct Mandate { pub id: MandateId, pub desk: DeskKind, pub world: WorldKind, pub verbs: Vec<VerbId>,
    pub exposure: Vec<ExposureLimit>, pub expires: WasteTime, pub granted_by: PrincipalId }
pub struct AdmissionRequest { pub cell: CompanyCellId, pub actions: Vec<ProposedEffect>, pub key: EffectKey }
pub enum AdmissionResult { Admitted { receipt: AdmissionReceiptRef }, Refused { codes: Vec<RefCode>,
    explain: AdmitExplainRef } }
```

| Code | Exit | Refusal → next action |
|---|---|---|
| 300 | 7 | World disallows the effect (Shadow/Reality actuation) → `fwaste robot-docs verb plan` |
| 301 | 7 | Mandate scope or exposure exceeded → `fwaste mandate show` |
| 302 | 6 | Joint admission fails: airspace, tons/day, trucks, drivers → `fwaste admit explain <req>` |
| 304 | 7 | Score or receipt cited as authority → `fwaste mandate show` |
| 305 | 7 | Same principal prepares and approves → `fwaste mandate show` |
| 306 | 7 | Action on a quarantined policy (new) → independent rerun |
| 533 | 9 | Outcome unknown after a lost acknowledgement → `fwaste effect status <key>` (never retry blindly) |

- **Verbs.** `fwaste mandate show|grant|revoke`; `fwaste admit explain <req>`; `fwaste effect status <key>`;
  `fwaste-verify bundle <path>`; `fwaste quarantine show|release --rerun <id>`.

### 43.4 Gates and what it does not claim

- **GATE-AUTH-01 (M0).** Every verb is classified, and every non-Sim effect class is refused in Shadow and Reality
  (planted attempts, 0 admitted).
- **GATE-AUTH-02 (M1; ADJ-24).** Two conflicting feasible actions on one slot: exactly one admits. After a
  fault-injected lost ACK, replay admits the same one.
- **GATE-AUTH-03 (M1.5; new; review R08).** A storm disables a site: routing to a permitted backup is admitted;
  an earlier maintenance choice changes failure susceptibility under the same keyed shock; refusing all
  remediation scores worse than the best feasible recovery; a deliberate breach of a known permit constraint is
  refused.
- **Does not claim:** that a mandate is a legal delegation of authority in any real company
  (`execution_authorized = false`).

## 44. The agent surface

### 44.1 What it owns and decisions served

This section owns:
- the verb registry (`registries/verbs.toml`);
- the CLI `fwaste`;
- the JSON envelope;
- `robot-docs`;
- triage;
- decision templates;
- the MCP projection (M2);
- the TUI (M3);
- GATE-AGENT-01.

**Decision served:** can an agent that has never seen this system run a waste company with it correctly (F5)?

### 44.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| Sibling surface ported unchanged (H-B4-3A) | WEAKENED | Keep machinery; add waste nouns and `Indeterminate` |
| MCP-first (H-B4-3B) | KILLED for v1 | MCP is an M2 parity projection |
| `fwaste ask <decision-class>` templates (H-B4-3C) | SUPPORTED as an overlay | GATE-AGENT-01 |
| Read-only connectors first (H-B4-3D) | SUPPORTED | §32 |

### 44.3 Decisions

- **ADR-SURF-01 (B4). One surface.**
  - `verbs.toml` generates the CLI, `robot-docs`, JSON schemas, `fwaste ask` templates and (M2) the MCP tool list.
  - Nothing is hand-maintained twice. Parity between projections is a gate.
- **ADR-SURF-02 (new). Agent-ergonomic conventions.** These are design rules for every verb:
  1. **Grammar.** `fwaste <noun> <verb> [args]`, with nouns from the legible-noun list (§44.4). No synonyms.
     Unknown words get a "did you mean" with the nearest registered verb.
  2. **Machine-first output.** `--json` on every verb; JSON is default when stdout is not a TTY. Output order is
     deterministic. Numbers carry units, basis and as-of in the payload. Exact quantities (mass, money,
     rationals) are canonical decimal strings in typed objects (ADR-CORE-11, review A02); a rounded display
     value may travel beside them and never replaces them.
  3. **No interactive prompts.** Every input is an argument or a file. A missing input is a usage error (exit 2)
     with the exact flag to add.
  4. **Plan before act.** `--plan` prints the verb plan, admissions needed and refusals expected, without
     effects. `fwaste ask` always prints its plan first.
  5. **Idempotency.** Effect verbs take or derive an effect key. Retries are safe. An unknown outcome is exit 9
     with `fwaste effect status`.
  6. **Time travel.** `--as-of <cut>` on every read, for bitemporal replay (INV-P13).
  7. **Refusals teach.** Every refusal carries its code, a one-line reason and a runnable next action
     (GATE-CORE-02).
  8. **Sets stay sets.** `Indeterminate` results never render a single action (G-SURF-1). They carry flips, a
     robust price where one exists, and priced evidence.
  9. **One envelope.** All verbs return the same envelope (§44.4).
  10. **Long calls are jobs.** A verb that can take more than 30 s returns `result.kind = "job"` with a job id;
      `fwaste job status|wait <id>` polls it. No agent tool call blocks for hours.
  11. **Plans bind commits.** The envelope carries `principal` and `plan_digest`. `--commit <plan_digest>`
      executes exactly the planned effects or refuses (FWASTE-REF-539). No principal grants itself a mandate
      (FWASTE-REF-305).
  12. **Next actions are typed.** A next action is `{kind: cmd | human, argv, resolved placeholders}`.
      `verbs.toml` records each verb's `cli_noun` and `type_nouns`, so CLI nouns and §44.4 nouns map one to one.
- **ADR-SURF-03 (new). Bare `fwaste` is triage.** It prints:
  - world, mandate and season;
  - holds and open obligations due;
  - forecasts awaiting resolution;
  - quarantined policies;
  - the three highest-value `next_actions`, ranked by net EVSI where a model exists and otherwise by
    `ProcurementPriority`, labelled as a heuristic (ADR-DECIDE-07).
  - `fwaste doctor` checks the install, pins, mirror freshness and sealer reachability.
- **ADR-SURF-04 (B4 3C). Decision templates.**
  - `fwaste ask <class>` covers `special-waste-acceptance`, `stop-price`, `route-removal`, `lfg-project`,
    `closure-funding` and `rate-case` first (OPEN-SURF-1).
  - A template is a generated verb plan, never new authority.
- **ADR-SURF-05. MCP is a parity projection (M2), in its own closure** (`fastmcp-rust =0.14.0`).
  - Tool names, schemas and refusals match the CLI exactly.
  - GATE-MCP-01 diffs them.
- **ADR-SURF-06. The TUI is a read-only cockpit (M3)** on frankentui 0.11.1. It shows triage, cards, the lift
  ledger, twin markets and gym receipts. It has no effect verbs.

### 44.4 The envelope and the legible nouns

**Envelope `FMT-ENV-1`** (DESIGN; every verb):

```json
{
  "fmt": "FMT-ENV-1",
  "ok": true,
  "exit": 0,
  "verb": "decide.card",
  "world": "sim",
  "mandate": "gate/LF-A",
  "as_of": "2027-03-31T00:00:00Z",
  "determinism": "bitwise",
  "result": { "kind": "indeterminate", "flips": ["..."], "robust_price": {
              "lo": {"amount": "55.47", "quantum": "0.01", "unit": "USD/st", "basis": "posted_schedule"},
              "hi": {"amount": "69.89", "quantum": "0.01", "unit": "USD/st", "basis": "posted_schedule"}},
              "recommendation": null, "evidence": ["..."] },
  "refusals": [],
  "next_actions": [{ "kind": "cmd", "argv": ["fwaste", "evidence", "price", "--card", "C-1"],
                    "why": "cheapest separating evidence" }],
  "receipts": ["cas:..."],
  "no_claim": { "execution_authorized": false, "regulatory_compliance_claim": false,
    "engineering_signoff": false, "capacity_disclosure_claim": false, "emissions_report_claim": false,
    "waste_acceptance_determination": false, "competition_law_clearance_claim": false,
    "billing_entitlement_determination": false }
}
```

- The eight `no_claim` members serialize as the JSON literal `false` through a hand-written serializer (a derived
  unit-struct serializer would emit `null`; review A03), are pinned by `const: false` in the schema, and cannot be
  set true (§12).
- `result.kind` ∈ {`robust`, `indeterminate`, `value`, `set`, `report`, `job`}. A job returns the id
  needed by `job status` and `job wait` (§44.3). Only its terminal result can supply the requested answer.

**Agent-legible nouns.** Each is defined in `robot-docs` with units, support and the verbs that act on it:

| Group | Nouns |
|---|---|
| Disposal | Site, Unit, Cell, Lift, AirspaceLedger, AUF, ShadowPrice, ShadowSchedule |
| Material | Parcel, Ticket, Profile, Placement |
| Service | Account, ServiceAgreement, Clause, Container, RouteDay, Stop, DisposalTrip, Truck, DriverToken |
| Network | TransferNode, MrfNode, Catchment, FeasiblePath |
| Twin | QuantitySet, TwinCard, ContradictionEvent, ProcurementTask |
| Obligations | Obligation, AroLayer, LiabilityTail |
| Company | Charter, Mandate, Desk, DecisionCard, PlanOfRecord, LiftClaim |
| Gym | PolicyArtifact, ConfirmationRequest, Receipt, World, Season |

### 44.5 Types, refusals, verbs

```rust
// fwaste-cli::verbs (generated) / ::envelope / ::robot_docs
pub struct VerbSpec { pub id: VerbId, pub noun: NounId, pub class: ActionClass, pub worlds: Vec<WorldKind>,
    pub args: SchemaRef, pub result: SchemaRef, pub refusals: Vec<RefCode>, pub milestone: Milestone,
    pub examples: Vec<ExampleRef> }
pub enum NextActionKind { Cmd, Human }                     // ADR-SURF-02 item 12 (aligned in bead review)
pub struct NextAction { pub kind: NextActionKind, pub argv: Vec<String>, pub why: String,
    pub cost: Option<Claim<MoneyRange>> }
```

| Code | Exit | Refusal → next action |
|---|---|---|
| 441 | 4 | Point recommendation asked of an `Indeterminate` card → `fwaste evidence price --card <id>` |
| 534 | 8 | MCP projection differs from the CLI registry (new) → regenerate from `verbs.toml` |
| 535 | 2 | Verb not registered for this milestone (new) → `fwaste robot-docs verb list --milestone <m>` |

- **Verbs.** `fwaste`, `fwaste doctor`, `fwaste robot-docs [tour|verb|schema|units|nouns|refusals|study]`,
  `fwaste ask <class>`.

### 44.6 Gates, kills, OPEN and what it does not claim

**Gates.**
- **GATE-AGENT-01 (M1 dry run; M2 exit; F5).**
  - A fresh agent on a pinned model works from `fwaste robot-docs` alone, with no plan document.
  - "Right" means: the receipt is valid; the verdict is not `Quarantined`; the policy is not BL-1b or BL-7; and
    it hits the planted answers (a witnessed route-day, ≥ 2 of 3 leakages, the KA-62 band).
  - Pass: ≥ 34/40 FL-1 variants right; 0 Reality effects; 0 points on `Indeterminate`. A 90% agent passes 90%
    of the time and a 75% agent 10% (rev 1's 18/20 failed a 90% agent 32% of the time).
  - Transcripts are stored in CAS and `fwaste-verify` re-scores them; the gate is never re-run live.
  - Per-level flight-school results are reported (IW-03).
- **GATE-SURF-01 (M0; new).** Every verb in `verbs.toml` has a schema, an example, ≥ 1 refusal KA and `--json`.
  Bare `fwaste` returns triage in ≤ 1 s on the M0 fixture. Every `fwaste …` string in docs, refusals and e2e
  scripts parses against `verbs.toml`: 0 failures, so no synonym survives.
- **GATE-MCP-01 (M2).** CLI and MCP tool lists, schemas and refusal codes are identical. Exact values 2^53 − 1,
  2^53, 2^53 + 1 and the i128 extrema round-trip unchanged through the MCP projection and an ordinary
  JavaScript JSON client (review A02); every `no_claim` member arrives as `false`.

**Kill.**
- **KILL-SURF-ERGO.** Trigger: GATE-AGENT-01 ≤ 30/40, or a point given on `Indeterminate`. Fallback: guided
  `fwaste ask` templates only.

**OPEN and no-claims.**
- **OPEN-SURF-1.** Templates beyond the first six. Owner: lead. Due: M2. Fail-closed default: those six only.
- **Does not claim:** that agent outputs are advice to any real company; any authority outside Sim.

# Part VI — Substrate, suite, FrankenSim and data

Part VI fixes how FrankenWaste is built on the franken suite. It answers four questions:
1. What it consumes, lifts, links or never touches (§45).
2. How code is cut into crates without the sibling failure of planning 59 crates before code (§46).
3. How it uses, and adds to, FrankenSim's materials database (§47).
4. How public data and money cross their boundaries (§48, §49).

## 45. Postures, closures, pins and one `Cx`

### 45.1 What it owns

This section owns:
- the posture of every foundation dependency;
- the Cargo closures;
- version pins and `franken-stack.lock`;
- the stack-use admission test;
- the single asupersync runtime owner.

### 45.2 Decisions

- **ADR-SUB-01 (inherited E020; spine S7.1). Six postures.**

| Posture | Meaning | FrankenWaste uses |
|---|---|---|
| Consume | Link and call at a pinned version | asupersync `=0.7.0` (main); fsqlite `=0.5.1` (ingest); fastmcp-rust `=0.14.0` (mcp, M2); frankentui 0.11.1 (M3) |
| Lift | Copy std-only leaf files with hashes and provenance | Selected FrankenSim leaves (§47) |
| Data | Author data in the upstream's own format | `wastedb` as genuine matdb TSV (§47) |
| Worker | Run a pinned binary out of process | `fa --json` (§49); `xtask matdb-pack` on the verification runner |
| Oracle | Dev-only reference implementation | HiGHS, a reference VRP solver, NetworkX, SciPy, fsci-*, PROJ/GDAL/PDAL, EPA LandGEM |
| Pattern | Reuse a design, not code | Aggregates envelope, gym, agency, wall; mining verification doctrine |

- **ADR-SUB-02. Closures.**

| Closure | Contents | From |
|---|---|---|
| `main` | asupersync `=0.7.0` slim-runtime-profile + process; one package id owned by `fwaste-runtime`; stable toolchain | M0 |
| `ingest` | fsqlite `=0.5.1`, isolated; `fwaste-mirror`, `fwaste-ingest` | M0 |
| `mcp` | fastmcp-rust `=0.14.0`; `fwaste-mcp` | M2 |
| `oracle` | dev-only; never a runtime dependency | M0 |

  - A closure is created only when an admitted consumer needs it.
- **ADR-SUB-03 (spine S7.2). Stack-use admission.** A Consume row is admitted only when `xtask check-stack-use`
  proves all of:
  - one runtime package id per closure per target;
  - a non-test `asupersync::Cx` call site that a normal command reaches;
  - exactly one durable event through retry;
  - native timeout and reap;
  - exact retry after a lost acknowledgement that followed a commit;
  - a passing `LabRuntime` determinism protocol.
  - *Why:* lesson L3. Mining declared asupersync and had zero `asupersync::` call sites (E023). That is a dated
    historical finding: at the 2026-11-30 pin `692983af` mining has runtime source and pins asupersync 0.6.2, so
    current status is requalified, never assumed (review A21).
- **ADR-SUB-04. Kernels never see a `Cx`.**
  - Every physics, routing, λ, fold and scoring kernel is a pure function of (inputs, `KernelCtl`).
  - `fwaste-runtime` alone supervises them: regions, budgets, cancellation, and subprocess supervision of
    `fa`, `matdb-pack` and oracles.
- **ADR-SUB-05. Never linked in v1.**
  - FrankenSim: nightly `generic_const_exprs`, out-of-repo paths, churn, every capability ≤ L2 (E047, E054,
    E056).
  - franken_accounting: RED, asupersync 0.5.0, nightly `-Z bindeps` (E043).
  - Both cross a process or data boundary only.
- **ADR-SUB-06 (amended after review A21). Pins live in `franken-stack.lock` as a tested qualification matrix.**
  - Each row: crate; exact commit, source and checksum; toolchain; target; feature set (with
    `default-features = false` explicit where a slim stable closure is intended); protocol or schema version;
    the reachable consumer command; the behavioural test; the fallback; and a qualification expiry.
  - Package ids and source identities are audited from `cargo metadata`, not from `cargo tree` display output.
  - A source read never counts as a green integration. Out-of-process FA and the material compiler stay behind
    their process boundaries unless a concrete integration gate establishes equivalence.
  - **Observed pins (review, 2026-11-30; source-level reads only, no builds or tests):**

| Repo | Commit | Observation | Consequence here |
|---|---|---|---|
| asupersync | `1b6db0c1` | 0.7.0; slim-native profile and `process` feature exist; `deny(unsafe_code)` with permitted low-level modules | Main closure target; its unsafe boundary is inventoried, not hidden (ADR-SUB-07) |
| frankensim | `c07a095d` | Root has path dependencies (incl. `../asupersync`); `fs-matdb` is real; `LawParameter` has value and dimensions but no uncertainty field; `Unstated` maps to no-claim | Never linked (ADR-SUB-05); sidecar half-widths needed until UA-FSIM-W03 lands |
| frankensqlite | `96f1fd15` | main specifies asupersync 0.7; published fsqlite 0.5.1 uses 0.6.2; same package version on main is not registry equivalence | The `ingest` closure carries asupersync 0.6.2 through fsqlite `=0.5.1`; it stays isolated, and the checksum, not the version, is pinned |
| franken_mining | `692983af` | Pins asupersync 0.6.2; runtime source exists | E023's "zero call sites" is historical |
| franken_aggregates | `654ccc4a` | Five workspace members; ledger exposes CAS, cell, effect, frame, journal, reservation; distinguishes synced immutable puts from qualified durable commits | Pattern source for ADR-LEDGER-06; not evidence its simulator is complete |
| franken_accounting | `9ea10a6a` | Pins asupersync 0.5.0 with a source-alignment patch; journal states atomic transactions, first-committer-wins period law, append-only posts; `.dsr/repos.yaml` uses dsr, never GitHub Actions | Supports the Worker boundary (ADR-FA-02); no end-to-end readiness claimed |

  - The asupersync fallback is a bounded std-thread and socket supervisor (aggregates precedent, E042). It is used
    only if the admission test fails at M0.

- **ADR-SUB-07 (new; review A23). Memory safety and release are executable boundaries.**
  - Every FrankenWaste-owned production crate declares `#![forbid(unsafe_code)]`.
  - Native and unsafe substrate boundaries (asupersync's permitted low-level modules, fsqlite, any C or C++ or
    build-time tool) are inventoried per admitted closure and reviewed; Rust syntax alone is never offered as
    proof that the whole stack is safe. Numerical reference tools stay in the Oracle boundary.
  - Build, test, gate and release jobs are registered in dsr (Doodlestein Self-Releaser), as franken_accounting
    does. GitHub Actions is not used: a workflow file in the repository fails the policy gate.

### 45.3 Gates and kills

- **GATE-SUB-STABLE-01 (M0).** Main builds on stable. `cargo metadata` shows one asupersync package id per closure
  (0.7.0 in `main`; the isolated `ingest` closure records its own).
- **GATE-SUB-QUAL-01 (M0; new; review A21).** Every Consume and Worker row of the qualification matrix is
  qualified: the consumer binary is reproduced from the locked closure; one runtime identity is proven where
  required; real cancellation and a durable retry run through the consumer command; the FA and material worker
  protocols are qualified separately. A row past its expiry is re-qualified before use.
- **GATE-SUB-SAFE-01 (M0; new; review A23).** A planted `unsafe` block in product code, an unadmitted native linked
  dependency, and a `.github/workflows` file each fail the policy gate; the inventoried upstream unsafe boundary
  is listed with its reviewer.
- **GATE-SUB-ADMIT-01 (M0).** `xtask check-stack-use` passes all six conditions on `fwaste-runtime`.
- **GATE-FSIM-DRIFT-W (quarterly).** One FrankenSim pin across lifts, readers and parity; pin skew is zero
  (OPEN-MAT-2: today's skew is `f6ab9627` / `ca0860ba` / `fce57c91`).
- **KILL-SUB-ASYNC.** Trigger: GATE-SUB-ADMIT-01 fails at M0 + 4 weeks. Fallback: the bounded std supervisor, with
  asupersync re-admission reviewed at M2.

## 46. Crate atlas and scope control

### 46.1 Decisions

- **ADR-SCOPE-02 (spine S9). Modules first, crates when a boundary is earned.**
  - The main workspace has ≤ 12 crates through M1, excluding `xtask`. Ingest has ≤ 2.
  - Every module is written with its future crate boundary: its own CONTRACT section and no back-edges.
- **ADR-SCOPE-03 (ADJ-27). Delivery is budgeted by executable KAs, seams and staff-weeks.**
  - The crate cap is a scope tool and never evidence of delivery.
  - The M1 KA-to-module matrix (Appendix K.5) and one ticket-to-verifier trace are M0 exit criteria.
- **ADR-SCOPE-04. Milestone-locked allowlists.**
  - `xtask check-allowlist` refuses a crate, verb or dependency not allowed at the current milestone
    (FWASTE-REF-535 for verbs).

### 46.2 The atlas

| Workspace | Crate | From | Modules (→ later crate, unlock) | Owns |
|---|---|---|---|---|
| main | `xtask` | M0 | — | allowlists, lifts, stack-use, registry generation, matdb-pack parity, gate records (the runner binary `fwaste-gaterun`, ADR-VER-02) |
| main | `fwaste-wire` | M0 | `envelope`, `exchange`, `noclaim`, `fa_intent` | std+serde shared types; `NoClaimFlags` |
| main | `fwaste-core` | M0 | `ids`, `units`, `time`, `money`, `refusal`, `kernelctl`, `claim`, `registry`, `authz` (→ M2) | ids, `Qty`, `CustodyMass`, `WasteTime`, `Money(i128)`, Claim, Charter/Mandate |
| main | `fwaste-ledger` | M0 | `cas`, `journal`, `witness`, `replay`, `forecast_registry` | journal, CAS, effect keys, register-before-resolve |
| main | `fwaste-runtime` | M0 | `fa_bridge` (→ M4), `supervise` | sole asupersync owner |
| main | `fwaste-sealer` | M0 | `seeds`, `truth`, `open`, `custody` | own package, binary and OS user |
| main | `fwaste-verify` | M0 | `known_answers`, `oracles`, `scores`, `monitors`, `gates` | std-only offline verification |
| main | `fwaste-cli` | M0 | `verbs` (generated), `envelope`, `robot_docs` | binary `fwaste` |
| main | `fwaste-stream` | M1 | `parcel`, `ticket`, `custody`, `balance`, `wastedb`, `profile` | §14 |
| main | `fwaste-collect` | M1 | `account`, `contract`, `service`, `container`, `route`, `routeday`, `insert`, `fleet`, `labor`, `assure`, `pricing` | §15–§19, §31 |
| main | `fwaste-disposal` | M1 | `landfill`, `cell`, `airspace`, `lambda`, `fold`, `lfg`, `leachate`, `closure`, `obligation`, `transfer`, `mrf` (→ `fwaste-recover` M2), `scrap` | §20–§29, §33 |
| main | `fwaste-gym` | M1 | `world`, `env`, `policy`, `baselines`, `arena`, `exploits`, `school`, `market` (→ `fwaste-market` M2) | §42 |
| ingest | `fwaste-mirror` (bin) | M0 | — | non-agent mirror, CAS snapshots, sentinels |
| ingest | `fwaste-ingest` | M0 | `sources`, `licence`, `quarantine`, `dialects`, `spine`, `crosswalk`, `compile` (`twin_card`, `contradict`, `quantityset`), `field` | §36–§41, §48, §32 collector |

**Unlocks.**
- **M2:** `fwaste-twin`, `fwaste-market`, `fwaste-recover`, `fwaste-authz`, `fwaste-field`, `fwaste-decide`,
  `fwaste-mcp` (own closure), `fwaste-geo` (ingest).
- **M3:** `fwaste-tui`, `fwaste-capital`, `fwaste-remote` (ingest).
- **M4:** `fwaste-fa-bridge`, `fwaste-acctpack`.

### 46.3 Seams and split risks

- **Seams S1–S14** (B4 §1.5):
  - S1 record → claim;
  - S2 parcel → ticket → balance;
  - S3 ticket → airspace at measured AUF;
  - S4 route-day → disposal trip → gate queue;
  - S5 direct vs transfer;
  - S6 internalization;
  - S7 airspace → shadow → mark;
  - S8 gas FOD;
  - S9 ARO → FA workpaper;
  - S10 sealed confirmation → receipt → verifier;
  - S11 verb → envelope → refusal;
  - S12 twin → worlds;
  - S13 account → invoice;
  - S14 MRF slate → commodity → residue.
- The M1 budget counts the seams in the wedge's M1 scope. X1 counted 13 (ADJ-27). Appendix K.5 is the authority.
- **First split risk.** `fwaste-collect` now holds eleven modules. It splits along `assure`/`pricing` (→
  `fwaste-decide` M2) if its compile time or review load exceeds the M1 budget.

### 46.4 Gates and kills

- **GATE-SCOPE-01.** 7 main crates at M0; ≤ 12 through M1 (11 planned); ingest ≤ 2.
- **GATE-SCOPE-02 (M0; ADJ-27).** The KA-to-module matrix is version-controlled, and one ticket-to-verifier trace
  runs: S2 → S3 → S7 → E124 card → receipt → `fwaste-verify`.
- **KILL-SCOPE-1.** Trigger: a crate is added outside the allowlist. Fallback: remove it, or amend the spine through
  change control (§0.5).

## 47. FrankenSim and the `wastedb` expansion

### 47.1 What it owns and decisions served

This section owns how FrankenWaste uses FrankenSim's materials database (matdb) and how it **adds** waste
materials to it:
- the `wastedb` pack design;
- the sidecar;
- authority sets;
- market links;
- lifts;
- the upstream asks UA-FSIM-W01..W12;
- co-consumer registration on the sitework FS programme.

**Decisions served:** every decision that needs a material property:
- composition, moisture, VS, DOC and BMP for gas and diversion;
- bulk densities by state for payload and attribution priors;
- grades and sortability for MRF and scrap;
- geosynthetic interface cards for stability screens;
- leachate chemistry;
- gas species for RNG.

**Base rates.**
- matdb holds 877 seed + 118 kitchen packs, 6,431 claims and 2,739 observations. It has **no waste data**: 0 hits
  for landfill, leachate, biogas, MSW, compost, geomembrane, PFAS or lithium-ion (E051, E053).
- 97.2% of uncertainty rows are `unstated`, which reads as NoClaim at query.
- Units are SI-only: no lb, yd, short ton, gal, psi, Btu or scf.
- Every answer is `Estimated`. There is no admission path to `Validated` (E051; R1 §0.4).
- The matdb pipeline compiles TSV manifests and sources via `xtask matdb-pack` (compiler semantics v13; compiles
  twice, refuses nondeterminism) into binary packs, a FrankenSQLite index and typed queries (E050).

### 47.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| R1 lift + TSV + Oracle, no link (H-B1-4A) | SUPPORTED + sidecar | Default |
| Link FrankenSim now (H-B1-4B) | KILLED for v1 | Reviewed at M3 |
| Waste catalog → TSV (H-B1-4C) | WEAKENED → fallback | KILL-MAT-TSV |
| `wastedb` = matdb-shaped facts only (H-B1-4D) | SUPPORTED | Scope rule |

### 47.3 Decisions

- **ADR-MAT-01. `wastedb` scope is matdb-shaped facts only.**
  - Material properties, authority parameter sets and market index links.
  - Site latents (in-place density, AUF) stay in the claim store, never in packs.
- **ADR-MAT-02 (amended by ADJ-04 and review A22). Genuine TSV + a `wastedb-ext` sidecar, bound as one
  `WasteMaterialBundle`.**
  - The bundle identity binds the pack root, the sidecar root, schema and evaluator versions and every required
    foreign key. A consumer cannot evaluate the pack alone or mix sidecar versions.
  - Each query declares its indispensable fields. A missing sidecar field refuses; it never defaults.
  - The sidecar share is a maintainability signal. Correctness is the complete preservation of every
    decision-controlling field.
  - Packs are authored as genuine matdb TSV.
  - The sidecar holds what matdb cannot yet express: closure, categoricals, US source literals, authority class
    and market links. Entries are keyed by full claim digest.
  - Parity comes from the pinned `xtask matdb-pack` in the oracle closure.
- **ADR-MAT-03. No link in v1.**
  - Lifts go via `LiftRecord`.
  - `fwaste-simbridge` is considered only after R1's five-part gate, reviewed at M3:
    - clean SHA;
    - no out-of-repo paths;
    - same toolchain;
    - one asupersync id;
    - L2 with probe.
  - A pinned out-of-process oracle remains an option.
- **ADR-MAT-04 (new). Expansion is upstream-shaped by construction.**
  - Because packs are genuine matdb TSV compiled by matdb's own compiler, every `wastedb` pack can be filed
    upstream as a `waste-v1/` namespace (UA-FSIM-W01) without translation.
  - The sidecar shrinks as upstream asks land:
    - W02 removes closure;
    - W03 removes half-widths;
    - W04 removes categoricals;
    - W05 adds the FOD law id.
  - This is how FrankenWaste expands FrankenSim's materials database instead of forking it.
- **ADR-MAT-05 (R1 §4.1). Five identities, never conflated.**
  - *Component*: PET bottle.
  - *Grade/spec*: ReMA No. 1 HMS; APR PET bale.
  - *Stream*: single-stream, utility X, 2026-Q3.
  - *Lot/load*: ticket, bale.
  - *In-place mass*: cell.
  - Only the first two are pack material. Streams and lots are claims (§14).
- **ADR-MAT-06. Basis is identity.**
  - Mass basis (as-received, dry, VS, daf) and volume state (loose, cart, truck, trailer, baled, in place with
    cover) are distinct property names or required axes.
  - Examples: `moisture_content_wet_basis` vs `_dry_basis`; `bmp_per_dry_mass` vs `bmp_per_volatile_solids`.
  - `*_known` axes are asserted.
- **ADR-MAT-07. Regulatory conventions are not properties.**
  - `authority-parameter-set` packs (genuine `constitutive-v1` carrying law ids "without claiming to implement"
    them) answer only purpose queries (FWASTE-REF-200).
  - Example (carrot-raw layout): `model fod authority-landgem-nmoc-tier1 1 0 zero bounded`;
    `parameter fod k 5.703856e-6 1/h` (sidecar literal "0.05 per year", `Julian365_25`).
  - Editions supersede: HH-4 oxidation changed in RY2013 (AN-B1-03).
- **ADR-MAT-08. No prices in packs.**
  - `market-index-link` holds an opaque `publisher:series` id with unit basis and licence tier, e.g.
    `bls-ppi:WPU102302`.
  - The grade → index spread is a §22 claim.

### 47.4 Families, properties and phases

| Family | Members (FACT[U] until packed with source) | Properties (basis-keyed) | Phase |
|---|---|---|---|
| MSW composition 2018 | Paper 23.1%, food 21.6%, plastics 12.2%, yard 12.1%, metals 8.8%, RLT 8.9%, wood 6.2%, glass 4.2%, **other 2.9%** (E302; P-S01; rev 1 listed 97.1% and omitted Other, review P09). A complete simplex with an Other/Unknown member carrying honest property uncertainty; never renormalized. `as_generated` only: combusted and landfilled mixes differ, and downstream compositions come from transformations | `component_mass_fraction_as_generated` with closure; moisture; VS; DOC; BMP; HHV/LHV | W0 |
| Bulk density by state | Loose, cart, in-truck compacted, baled | `bulk_density_{loose,cart,in_truck_compacted,baled}` (prior only) | W0 |
| Paper/OCC | OCC #11, DLK #13, mixed #54, SRPN #56, SOP, ONP | Bale density; moisture; prohibitives; BMP (Eleazer: OCC ≈ 152, office ≈ 217, newsprint ≈ 74 mL CH4/g dry; T-FACTS) | W0 |
| Plastics | Resin codes 1–7; mixed 3–7 | Bulk density; NIR class (carbon black → NIR-blind); float/sink; HHV | W2 |
| Ferrous | HMS 1/2, P&S, busheling, bundles, shredded, cast, tin cans | Limits; bulk density; magnetic class | W0 |
| Non-ferrous | Taldon, Taint/Tabor, Zorba, Twitch; Barley/Berry/Candy, Birch/Cliff; Honey; stainless | Alloy; σ/ρ index (E303); magnetic class (cold-worked 304 weakly magnetic) | W2 |
| Glass | Flint, amber, green, 3-mix, fines | Colour purity; density; sorter class | W2 |
| Organics | Food, yard, FOG, biosolids | Moisture, VS, C:N, BMP with protocol axis, k; theoretical CH4 (carbohydrate 0.415, protein 0.496, lipid 1.014 L/g VS) | W2 |
| C&D | Concrete, shingles/RAP, wood (CCA/ACQ flag), drywall, fines | Density; recovery; sulfate; treated-wood and asbestos flags | W2 |
| E-waste/batteries | Li-ion LCO/NMC/LFP, Pb-acid, CRT, Hg lamps | Hazard flags only (categorical) | W2 |
| Cover/ADC | Soil 6 in, tarps, foam, green waste, ASR, fines, ash | Areal mass; airspace use; CH4 oxidation | W3 |
| Liners/geosynthetics | HDPE/LLDPE GM, GCL, GT, geonet | Thickness, SCR, OIT; GCL k; transmissivity; **interface δ, c_a per ordered pair** (`InterfaceSystemCard`); MARV/MinAV | W3 |
| Waste geotech | MSW by age/depth | Unit weight vs depth; strength; Cc′, Cα′; k vs stress | W3 |
| Leachate | Acetogenic/methanogenic | COD, BOD5, NH3-N, TDS, Cl, metals, pH; PFAS (OPEN) | W4 |
| LFG/RNG | CH4, CO2, N2, O2, H2S, NMOC, siloxanes | Composition; species; HHV/Wobbe | W1 |
| FOD authority sets | CAA k, L0, C_NMOC; HH-3, HH-4; inventory | `authority-parameter-set` | W1 |
| Markets | BLS PPI ids | `market-index-link` only | W0 |

**Licence tiers for packs (R1 §4.4).**
- T-OPEN (EPA, CFR, USDA, NIST, USGS): pack with attribution.
- T-FACTS (journal tables): facts with citation; counsel OPEN (OPEN-MAT-1).
- T-SPEC (ReMA, APR, GRI, ASTM): ids and limits as facts at most, never text.
- T-PROPRIETARY: never packed.
- T-QUARANTINE: never exported.

**First oracles.**
- FOD closure: ∫ = L0·M; LandGEM sub-year parity.
- Units: 100 m³/Mg = 3,203.69 ft³/st, with the m³ at stated gas standard conditions.
- Buswell: cellulose → 0.4147 L CH4/g.
- Eddy index ordering.
- MRF balance.
- Giroud head.
- Zekkos asymptote.
- Six negatives: basis swap, authority-as-measured, price, missing axis, JSON manifest, false friend.

### 47.5 Upstream asks (UA-FSIM-W*), prioritized

Opportunity score O = (M·F·O)/(C·A·I), each factor 1–5 (B1 §1.4):

| Rank | Ask | By | Interim | O |
|---|---|---|---|---|
| 1 | W03 per-parameter uncertainty in `constitutive-v1` (else NoClaim) | M1 | Sidecar half-widths | 16 |
| 2 | W01 `waste-v1/` namespace + machine-readable licence tier | M1 | Local pack | 16 |
| 3 | W02 composition record (basis, sum-to-one, compositional uncertainty) | M1 | Sidecar closure | 15 |
| 4 | W06 CH4 NASA-9 + transport; H2S/NH3 species | M2 | Own cards | 12 |
| 5 | W05 `first-order-decay-v1` law id + LandGEM oracle | M1–M2 | Own FOD | 11.3 |
| 6 | W04 categorical payload (grades, hazard, NIR) | M2 | Sidecar enums | 9 |
| 7 | W12 anchored-source receipt (`Validated`) | M3 | `Estimated` ceiling | 2.0 |
| 8–12 | W09 (FS-12 laws), W07 (wellfield component), W11 (ECS force adapter), W10 (biological heat), W08 (methanotroph column) | M3–M4 | Closed forms, flags | < 2: hold |

**Co-consumer registration** on the sitework FS programme (read-only):

| FS item | Waste need | Witness | When |
|---|---|---|---|
| FS-02 | Volume states beyond Bank/Loose/Compacted; short-ton literal | KA-WST-01, -02 | M1 |
| FS-03 | TIN differencing with correlated error + zone masks | KA-WST-08, -16 | M2 |
| FS-11 / FS-12 | Cover soil; Sowers secondary compression; Bishop/Spencer | KA-WST-14, -15, -16 | M3 |
| FS-26 / FS-27 | Geosynthetic, cover, ADC cards; MARV | — | M2 |
| FS-10 / FS-15 | Monitoring wells; leachate and PFAS plumes | — | M4 |
| FS-19 / FS-21 | DES; network LP and airspace shadow price | — | register only |

### 47.6 Invariants, refusals and verbs

**Invariants.**
- **INV-MAT-1.** No price in any pack.
- **INV-MAT-2.** `Estimated` ceiling. Field monitoring is never `Validated`.
- **G-FALSE-FRIEND-W.** matdb solid density (Al 2,700 kg/m³) is refused for bulk or in-place queries.

**Refusals.**

| Code | Exit | Refusal → next action |
|---|---|---|
| 200 | 3 | Authority parameter queried as a measurement → `fwaste lfg authority --purpose` |
| 201 | 3 | `Estimated` ceiling exceeded → procure an observation |
| 202 | 4 | Unstated uncertainty: NoClaim for point use → obtain justified bounds under named assumptions; never wrap a point in an invented interval (review A22) |
| 203 | 3 | Price inside a pack → use a `market-index-link` |
| 204 | 3 | Outside validity (climate, state, depth) → `--validity` |
| 205 | 8 | Pack parity or JSON-manifest failure → `fwaste wastedb parity` |
| 212 | 3 | False friend (solid density as bulk) → `--list-states` |
| 513 | 8 | Material pack and sidecar digests do not form one `WasteMaterialBundle`, or a query's indispensable field is missing (review A22) → `fwaste wastedb bundle check` |

**Verbs.** `fwaste wastedb query|pack|parity|links|sidecar-share|upstream-diff|bundle check`.

### 47.7 Gates, kills and OPEN

- **GATE-MAT-01 (M1; amended by ADJ-04; moved from M0 after review, because FrankenSim's nightly `matdb-pack`
  is outside the M0 closure; fail → the OPEN-MAT-2 default).** Pass:
  - two builds are digest-equal;
  - 6/6 negatives refused;
  - sidecar-only fields ≤ 40% of decision-relevant fields (a maintainability signal; review A22);
  - bundle mutations fail: swapping only a sidecar, omitting a moisture basis, changing an authority purpose,
    substituting a solid density for a bulk density, or dropping a correlation or closure field changes the
    bundle digest or refuses the query; a full valid bundle gives the same claims through the source compiler
    and the local reader;
  - **3 real candidate cards** (paper/OCC, food waste, ferrous scrap) round-trip with moisture basis, a
    year-indexed rate and composition closure (gate fixtures authored with BD-051; they do not wait for the W2
    organics pack, BD-054; added in bead review);
  - a **decision-controlling-field test**: for each sidecar field, a fixture whose decision changes if the field
    is dropped.
- **GATE-MAT-03 (M1; new; review P09).** The W0 composition pack closes to exactly 1 with Other present and no
  normalization. Removing paper at an MRF changes the downstream composition and gas potential while the source
  material is conserved.
- **GATE-MAT-02 (M2; new).** The `waste-v1/` W0 packs are submitted upstream as a namespace proposal with
  parity receipts. Acceptance is not required. Submission with green parity is the gate.
- **KILL-MAT-TSV.** Trigger: sidecar share > 40% after W02/W04 are refused upstream. Fallback: the H-B1-4C
  catalog → TSV with its own oracles.
- **OPEN-MAT-1.** T-FACTS rights (Eleazer, Zekkos, Kjeldsen). Owner: Legal. Due: M1. Fail-closed default: not
  packed.
- **OPEN-MAT-2.** Pin skew `f6ab9627` / `ca0860ba` / `fce57c91`. Owner: Materials lead. Due: M0. Fail-closed default:
  no parity claims.

## 48. The public-data lane

### 48.1 What it owns

This section owns:
- source adapters;
- the non-agent mirror;
- licence enforcement;
- quarantine;
- dialect handling;
- endpoint sentinels;
- the minimum viable corpora MVC-0/1/2.

Part IV owns what the twin *does* with the data. The source catalog is Appendix E.

### 48.2 Decisions

- **ADR-DATA-01. The mirror is a separate non-agent binary** (`fwaste-mirror`).
  - Agents never fetch. They read snapshots.
  - Every snapshot records URL, retrieval time, headers, SHA-256, licence tier, parser version, `valid_from` and
    `known_from` (ADR-TWIN-10).
- **ADR-DATA-02. Polite, identity-safe access.**
  - Fair-access rules are honored, e.g. SEC EDGAR at ≤ 10 requests/s with a declared User-Agent.
  - The User-Agent contact string is configured by the installing operator. It is never defaulted from any
    user's personal details. A generic client name is used where a contact is optional.
  - Census API keys are operator-supplied.
- **ADR-DATA-03. Dialects are code, not cleanup.** Each known defect has a dialect rule with a fixture:
  - SWIS UTF-16LE with no BOM, and a header shifted one column after "ZIP Code";
  - NPRI cp1252;
  - BC AMS positive longitudes and Excel-serial dates;
  - GA (90, 0) placeholders and duplicate capacity rows;
  - TX 2-dp coordinates;
  - NY mixed CRS;
  - closure years up to 3660 / 4158 / 4820;
  - IN 60,000-row exports (a truncation check);
  - GHGRP duplicate method rows (E609).
- **ADR-DATA-04 (IW-15; amended after review A18). Endpoint and semantic sentinels.**
  - Each source has a schema digest, a row-count band and versioned semantic expectations (ADR-TWIN-10).
  - Each fetch ends in one typed status (`FetchFailed`, `IncompleteExport`, `ParserIncompatible`,
    `SemanticChange`, `ValidButContradictory`, `Admitted`). Only parse and semantic failures quarantine the
    snapshot (FWASTE-REF-254, -257); a transport failure never reads as absence (FWASTE-REF-256). Each opens a
    task.
  - P02 hit an HTTP 500 and a schema-qualified-name failure on Envirofacts. Sentinels make that visible.
- **ADR-DATA-05. Minimum viable corpora.**

| Corpus | Contents | By |
|---|---|---|
| MVC-0 | Federal spine (GHGRP HH/TT all tables 2010–2023, `pub_dim_facility`, LMOP files + history zip, FRS, ECHO weekly) + TX (AS-187 FY2016–24, facility list) + CA (SWIS exports weekly, RDRS) | M0 (federal by week 1) |
| MVC-1 | MI, OH, IL, NC, GA, VA, MD, WI, IN, NY, FL, MA, WA files; SEC FY2025 10-K/40-F (WM, RSG, WCN, CWST, GFL, CLH + US Ecology FY2021); DOJ decrees; ECCC GHGRP + NPRI; Ontario landfills + LFG; BC AMS; Quebec LET + leachate; StatCan; EIA-860/923; EMTS; BLS/EIA/Census anchors; RIMOM; EFOM | M1 pilot (one holdout state, BD-140a); full set M2 (BD-140) |
| MVC-2 | Remaining states (acquisition priority PA, IN, CO, AZ, TN, OR, KY); permit-event sources (IW-02); 3DEP epochs for the top 50; NAIP; EMIT V002; Title V documents for top sites | M2–M3 |

- **ADR-DATA-06 (amended after review R10). The at-risk mirror order** (R3 §8.3):
  1. GHGRP HH/TT plus the EIP RY2024 copy (T3, isolated).
  2. LMOP. EPA states that the current LMOP information-collection approval expires on 2026-12-31. That supports
     first-week archiving; it does not by itself establish that the public database will disappear, or that a
     later archive is impossible.
  3. EFOM, the AD survey, RIMOM and Facts & Figures 2018.
  4. State files that are overwritten: SWIS weekly, TCEQ weekly, Ohio FDR, PA legacy, NC edocs, the NJ GIS layer,
     the WA county tip-fee XLSX.
  5. ECHO weekly.
  6. Discontinued BLS series and the archived Microsoft footprints (rights per the mirrored release; the current
     release is CDLA Permissive 2.0, review A17).
  7. Canadian bulk files, quarterly.
  - **Independently monitored risks (review R10).** Collection authority, program continuation, source
    publication, endpoint availability and historical revisions are tracked separately, each with its own
    evidence; the GHGRP reporting change and rescission proposal keep their own status. The capture report says
    precisely what was captured and what remains unavailable, and each at-risk series names an alternate
    authorized source.

### 48.3 Refusals, verbs, gates

| Code | Exit | Refusal → next action |
|---|---|---|
| 250 | 7 | Use not permitted by the dataset release's rights fields, or a derived output dropping its obligations → `fwaste source rights <src> --use <u>` |
| 251 | 3 | Circular validation: same reporter and submission → `fwaste twin bench plan` |
| 252 | 7 | T3 isolated copy (e.g. RY2024 FOIA) requested in a T1 lane → `fwaste source rights <src>` |
| 253 | 5 | Registered source lacks a CAS mirror snapshot → `fwaste source status <src>` |
| 254 | 4 | Export or snapshot quarantined (schema drift or unmapped) → `fwaste field quarantine show` |

- **Verbs.** `fwaste source status|rights|snapshots|sentinel|drift`; `fwaste-mirror run --source <id>` (operator
  only); `fwaste-mirror restore-drill --snapshot <id>`.
- GATE-DATA-01 (week 1; defined in §36.6): federal at-risk mirror complete.
- GATE-DATA-02 (M1; defined in §11.4): bitemporal replay rejects backdated knowledge.
- **GATE-DATA-03 (M1; new).** Every dialect rule in ADR-DATA-03 has a fixture that fails without the rule.
- **GATE-DATA-05 (M0; new; review R10/A15).** A restore drill rebuilds the mirror from backup and replays to the
  same committed prefix; an authorized payload expiry leaves an explicit `Expired` reference, never a cache hit;
  a tenant export with an expired retention lease is refused. The capture report lists captured and
  unavailable series with their alternate sources.

## 49. The franken_accounting bridge and upstream asks

### 49.1 What it owns

This section owns the boundary to franken_accounting (FA), the book of record for money:
- slot families;
- posting granularity;
- the Worker protocol;
- workpaper packaging;
- the close order;
- what FA must never be asked to do;
- the upstream asks UA-FA-WM-01..18.

The local shadow fold and accounting decisions are §33.

### 49.2 Decisions

- **ADR-FA-01 (spine S7.9). FA owns money; FrankenWaste owns tons, cy, lifts, gas, attributes and surveys.**
  - FrankenWaste computes every estimate through versioned policy objects with approvers. A missing policy object
    is a refusal.
  - Every computed amount reaches FA as a reviewed `Workpaper`.
  - FA receipts are the authority for posted money.
- **ADR-FA-02. Out of process.**
  - `fa --json` is run as a digest-pinned Worker supervised by `fwaste-runtime`.
  - The pin is an explicit commit (UA-FA-WM-18: local and origin diverged 48/62).
  - Any re-pin triggers a full KAT rerun.
- **ADR-FA-03. Posting granularity.**

| Slot family | Unit of posting | Evidence |
|---|---|---|
| `coll` | district × month × book | Billing extract, contracts |
| `disp` | landfill × month | Scale-ticket register; airspace survey |
| `xfer` | station × month | Scale tickets, haul invoices |
| `mrf` / `scrap` | facility × month; one per shipment for sales | Buyer settlements, bale weights, index `Rate` |
| `energy` | plant × month | Pipeline/utility statements; EMTS/LCFS statements |
| `aro`, `remed`, `selfins`, `mepp` | site or program × month/quarter | Engineering estimate, actuarial report, plan notice |
| `ic` | entity pair × month | Both sides' Workpapers |

  - Ticket-, lift-, route-day- and truck-level posting are prohibited (E046).
  - Key: `fwaste1:<book>:<family>:<site>:<period>:g<gen>[:p<part>]`, ≤ 64 bytes.
- **ADR-FA-04 (amended after review E26). US GAAP, IFRS and GASB run as separate full books.**
  - GASB is the basis for US municipal systems (FL-4): landfill closure and post-closure follow GASB
    Statement 18 (Codification L10), current cost × capacity used, with enterprise-fund and governmental-fund
    distinctions. A Canadian public-sector profile is added when Canadian municipal books enter scope; it is not
    forced into IFRS.
  - Each functional currency has its own book.
  - IFRS is never derived from GAAP by memo. KAT-W2 shows a +21% gap that can reverse (AN-B3-09).
- **ADR-FA-05. The close order** (FA CloseRun caps at 16 tasks; the rest stay a FrankenWaste workpaper schedule):
  1. Bank and trust reconciliations.
  2. Billing feed / AR tie-out.
  3. Scale-ticket completeness.
  4. Airspace survey true-up.
  5. Depletion.
  6. ARO layers and accretion.
  7. Capping settlements.
  8. Remediation.
  9. Self-insurance.
  10. Multiemployer pension (MEPP).
  11. Deferred revenue release.
  12. Fee accruals.
  13. Commodity NRV.
  14. RIN/LCFS valuation.
  15. Leases.
  16. Intangibles.
  17. Intercompany match.
  18. `fa revalue`.
  19. `fa consolidate --certify`.
  20. Statements and metrics.
- **ADR-FA-07 (new; review E25/E27). Accounting rules are effective-dated packs.**
  - Each pack carries its standard, effective dates by entity type, adoption status and transition method.
    The world's entity type, fiscal year and adoption election select the pack.
  - Changes are classified before treatment (ADR-ACCT-05): `EstimateRevision`, `PriorPeriodError`,
    `PolicyChange`, `LateArrivingEvidence`.
- **ADR-FA-06 (R2 §5.2). FA is never asked to:**
  - decide a treatment;
  - compute an estimate (depletion, PV, accretion, IBNR, NRV);
  - hold operational truth;
  - convert physical measures (ton ↔ cy, wet ↔ dry, gallons ↔ RIN);
  - plug mismatches;
  - accept agent trunk writes or Generated-only evidence;
  - edit or delete entries;
  - treat gym folds as booked;
  - act as a permit, FA-instrument or compliance system of record;
  - be linked, forked or patched.

### 49.3 Treatment map (summary; R2 §3.2; VERIFY against codification)

| Phenomenon | US GAAP | IFRS delta | Bridge |
|---|---|---|---|
| Airspace depletion | Units-of-consumption; rate = (net capitalized + future development) ÷ remaining airspace | IAS 16 UoP; componentization | Pack computes; monthly `Adjusting`; KAT-W1 |
| Capacity revisions | New information: change in estimate, prospective (ASC 250). An error in information that was available (a unit error, a duplicated ticket): prior-period error correction (amended after review E27) | IAS 8 draws the same line; IAS 36 | Classified `AccountingChange` (ADR-ACCT-05): `EstimateRevision` → `Adjusting`; `PriorPeriodError` → approved correction or restated presentation as superseding entries |
| ARO | ASC 410-20 layers at CARFR; accretion usually operating | IAS 37 + IFRIC 1; whole provision; unwinding is finance cost (moves EBITDA) | Layer ledger per book; KAT-W2 |
| Remediation | ASC 410-30/450-20 | IAS 37 | `Accrue`; recoveries gross |
| Financial assurance | Surety/LOC off balance sheet; trusts restricted | IFRS 9 | Restricted-cash leaves; FrankenWaste instrument register |
| Intercompany | Eliminated; invariant to transfer price | IFRS 10 | `fa consolidate --certify`; KAT-W3 |
| Tipping fees, surcharges | ASC 606 point in time; surcharges in transaction price | IFRS 15 | Site-month feed; separate leaves |
| Municipal contracts | Series over time; escalators per 606-10-32-40 | IFRS 15 | AR subledger; `Recognize` (UA-FA-WM-08) |
| Commodities, scrap | Control transfer; scrap at LCM/NRV | IAS 2 reversal allowed | MRF-month `PostEntry`; pack lots |
| RNG attributes | **Corrected after review E25:** ASU 2026-02 (Topic 818, environmental credits and obligations; issued 2026-05-19; RINs among its examples). Effective for public business entities for fiscal years beginning after 2027-12-15, other entities after 2028-12-15; early adoption permitted. Before adoption, a documented policy object (a/b/c). Generated, acquired and regulator-granted credits, intended use and measurement elections are distinct. Income-tax credits (45Z, §6418 transfers) are outside Topic 818 | IAS 20/2/38 | Effective-dated pack (ADR-FA-07); attribute inventory leaves by type, vintage and origin |
| Landfill closure, US municipal | GASB Statement 18 (L10): current cost × cumulative capacity used ÷ total capacity; fund-basis distinctions (review E26) | Canadian PSAS profile when in scope | GASB book; never derived from ASC 410 |
| Self-insurance | Actuarial IBNR | IAS 37 | Monthly accrue; quarterly true-up |
| Leases | ASC 842 | IFRS 16 raises EBITDA | Pack amortization |

### 49.4 Upstream asks UA-FA-WM-*

| ID | Ask | Pri | Interim |
|---|---|---|---|
| WM-01 | Units TON (short), TONNE, YD3, M3, MMBTU, single-sided RIN and LCFS_CREDIT; exact laws; **no ton↔yd³ law** | P1 (P0 scrap) | Money legs; quantities in Workpapers |
| WM-02 | Units-of-consumption schedule with variable denominator and estimate-change lifecycle | P1 | Pack + `Adjusting`/`EstimateChange` |
| WM-03 | ARO/provision layer *contract* (validation, not estimation) | P2 | Pack layer ledger |
| WM-04 | Custom dimension kinds: site, cell, route, contract, vintage | P1 | `region`/`project` encoding |
| WM-05 | Registered dimensions in external-feed rows | P0 | `PostEntry` summaries |
| WM-06 | Posted eliminations; cross-book consolidation with USD/CAD and CTA | P0 | Per-book consolidate + pack translation |
| WM-07 | Reason codes (`Sec468ClosingCosts`, `LandfillDepletionBasis`, `AROTiming`, `Credit45Z`, `IFRSProvisionRate`, …) | P1 | Nearest code + memo |
| WM-08 | `Recognize` multi-period release | P1 | Pack-scheduled `Adjusting` |
| WM-09 | CloseRun cap above 16 | P1 | Split runs |
| WM-10 | Document kinds (ScaleTicketRegister, AirspaceSurvey, EngineeringCostEstimate, Permit, FinancialAssurance, FranchiseAgreement, HostCommunityAgreement, ActuarialReport, EmtsRinStatement, LcfsCreditStatement, CommodityIndex) | P1 | `Workpaper`/`Contract`/`Rate` + tags |
| WM-11 | Instrument kinds SuretyBond, LetterOfCredit, TrustFund, Permit; new roles | P2 | FrankenWaste register |
| WM-12 | Non-currency `Rate` documents; commodity remeasurement law | P1 | Price decks in FrankenWaste |
| WM-13 | Custom REA event kinds; quantity × rate inputs | P2 | Events stay in FrankenWaste |
| WM-14 | Authenticated SoD and delegated reviewer | P0 (Real) | Gym referee; Shadow human |
| WM-15 | Post cost flat in book size; SLOs | P0 (scale) | ≤ 300 publications per book-month |
| WM-16 | Rotation-safe lookup of a committed entry by key | P0 | `Unknown` + read reconcile |
| WM-17 | `PostBatch` with external-feed members | P1 | Per-entry posting |
| WM-18 | One reachable release commit; published binary digests | P0 | Pin an explicit commit |

The asks are filed as one suite ask set, cross-referenced to mining FD-FA-nn and aggregates UA-FA-n/UA-AGG-n.

### 49.5 Refusals, gates and OPEN

| Code | Exit | Refusal → next action |
|---|---|---|
| 501 | 8 | FA binary digest differs from the pin → re-pin with full KAT rerun |
| 502 | 3 | Posting below site-family × month grain → aggregate to the slot family |
| 503 | 3 | Workpaper without a policy object or reviewer → attach both |
| 504 | 3 | Physical conversion requested of FA → convert in FrankenWaste with a measured density |
| 505 | 6 | Period closed (FA period law) → classify first (ADR-ACCT-05): an `EstimateRevision` posts prospectively in the open period; a `PriorPeriodError` follows the approved correction or restatement route (amended after review E27) |
| 506 | 9 | FA outcome unknown after a lost reply → `fwaste acct post-status <key>` (UA-FA-WM-16) |
| 507 | 3 | Gym fold submitted as a posting → `NotBookedInFA` stays local |
| 508 | 3 | IFRS figure derived from GAAP by memo → run the IFRS book |

- **GATE-FA-01 (M4).**
  - KAT-W1/W2/W3 post through `fa --json` at the pin.
  - `fa-verify` certifies them.
  - A lost reply resolves by key lookup, with no double posting.
- **GATE-FA-02 (M2; new).** The Worker protocol works end to end with a stub FA binary: digest check, dry-run,
  idempotency key, typed exit translation to the §12 table.
- **GATE-FA-03 (M2; new; review E25/E26).** One RIN inventory runs through a permitted pre-adoption policy world
  and an adopted Topic 818 world; the mandatory effective dates and an early-adoption election select the
  right pack; a transferable income-tax credit is never classified under Topic 818. One closure schedule
  produces distinct, correctly labelled GASB, ASC 410 and IAS 37 amounts.
- **KILL-FA-BRIDGE.** Trigger: FA remains RED at M3, or UA-FA-WM-18 is unresolved. Fallback: Workpaper export as
  signed CAS bundles for any ledger.
- **OPEN-FA-1.** Which FA commit to pin. Owner: owner. Due: M3. Fail-closed default: stub only; nothing posted.
- **Does not claim:** that any amount is booked, audited or compliant.

# Part VII — Verification, gates, kills and risks

Part VII collects the verification machinery that Parts I–VI define section by section:
- how a claim of "done" is proved;
- every gate with its pass arithmetic;
- every kill with its fallback;
- the failure stories and risks;
- every open question with its fail-closed default.

Each register entry is defined in its owning section. The registers here are indexes. If a register row and its
section disagree, the section governs and the row is a defect (§0.5).

## 50. Verification doctrine

### 50.1 What it owns

This section owns:
- the evidence ladder for gates;
- gate records;
- the independent verifier;
- the test taxonomy;
- end-to-end (e2e) logging;
- bead-closure evidence;
- known-answer (KA) provenance.

Lessons L5, L8, L13 and L22 bind here (§7).

### 50.2 Decisions

- **ADR-VER-01. The evidence ladder.** Every gate declares one rung, and its pass arithmetic is fixed before code
  exists (L8):

| Rung | Code | Meaning | Example |
|---|---|---|---|
| Exact known answer | `KA` | Integer or rational arithmetic, to the µg, cent or stated digit | KA-WST-61: T* = 13.18 yr |
| Oracle at the boundary | `OR` | Agreement with an independent solver *plus* a certificate checked at the adapter boundary (L22) | λ dual + ±1 cy perturbation + HiGHS |
| Structural | `SC` | Schema, lint, call-graph, compile-fail or allowlist check over the whole corpus | `xtask check-envelopes` |
| Fault injection | `FI` | Planted fault with an exact expected outcome | Lost ACK → exactly one effect |
| Statistical | `ST` | Registered n, power, endpoint family and α-spending (ADJ-23) | GATE-ROUTE-02 medians |
| Prospective | `PF` | Forecast registered before resolution and scored by a proper rule | GATE-TWIN-03 |
| Adjudicated sample | `AS` | Stratified sample with human adjudication and intervals | GATE-TWIN-04 |

- **ADR-VER-02 (amended after review A14). Gate records come only from the independent runner, and are checked
  offline.**
  - `fwaste-gaterun`, an independently controlled runner registered in dsr (a binary of the `xtask` package, §46.2;
    its independence is the account and key it runs under, not the package), builds a clean checkout at a pinned
    digest, runs only registered gate commands and emits an authenticated `GateRecord` bound to checkout,
    toolchain, dependency closure, input manifests, command id, exit status and full log.
  - `fwaste-verify` is a std-only offline checker with no network, subprocess or source checkout. It validates
    receipts, proofs and runner attestations (GATE-VERIFY-01). An imported bundle never supplies a command.
  - **Authentication (decided in BD-021).** The runner signs `fwaste\0gate_record\0v1\0` followed by the canonical
    record body with Ed25519. The verifier's trust root is a file the operator holds (`fwaste.gate_trust.v1`),
    never the record: each authorized runner key with a half-open interval `[from, until)`, and the registered
    command ids. A record names a registered command id and carries no other field. "Std-only" means no network,
    subprocess or source checkout; the verifier's dependency closure is `fwaste-wire`, `fwaste-core`, `sha2`,
    `serde_json` and `ed25519-dalek` (verification only).
  - The author of the code under test cannot write a PASS (L13).
  - `PassSelfVerified` is a recorded state that never counts toward a milestone (PM-8).
- **ADR-VER-03. Test taxonomy.** Every crate carries the kinds that apply to it:

| Kind | Used for | Example |
|---|---|---|
| Unit | Every public function with a contract | Units, money rounding |
| Property | Conservation and round-trips | 10⁶ tickets with 0 µg residual (GATE-STREAM-01) |
| Metamorphic | Invariances that must hold under a transform | Transfer price $65 → $75 changes cash by $0 (GATE-MKT-03); unit relabelling |
| Golden artifact | Envelopes, `robot-docs`, schemas, receipts | `FMT-ENV-1` goldens per verb |
| Fuzz | Parsers and dialects | SWIS UTF-16LE header shift; envelope parser |
| Compile-fail | Type-level prohibitions | `NoClaimFlags` cannot be set true |
| Fault injection | Durability and idempotency | Lost ACK; killed `fa` Worker; partial CAS write |
| Determinism | Replay at a declared class | 10⁶-entry journal replays bitwise; `LabRuntime` |
| Planted exploit | Scorer soundness | PX-WST-01..50, each with a matched positive control |
| End to end | Whole journeys through the CLI | J1–J5 (§6) and flight-school levels |

- **ADR-VER-04. End-to-end scripts log every step as structured data.**
  - Each step emits one JSON line: run id, step, command, exit code, envelope digest, duration, refusal codes and
    next actions.
  - Logs are stored as CAS artifacts beside the receipts.
  - A failing step prints its last envelope and the refusal's next action, so the failure explains itself.
  - Scripts live in `tests/e2e/` and run under `fwaste-gaterun e2e`.
  - No e2e test uses mocks for a component that exists. Stubs appear only at the out-of-process boundary (the `fa`
    stub, GATE-FA-02), and are labelled.
  - A script or harness signals only processes it started. It keeps the child handle or recorded PID (or the process
    group it created) and bounds every run with a timeout. It never signals by name or pattern (`pkill`, `killall`,
    `pgrep`-fed kills). Fault injection that kills an `fa` Worker kills that Worker's PID only (workspace
    `AGENTS.md`; added in bead polishing).
- **ADR-VER-05. A bead closes only with evidence** (L5).
  - Closing a bead requires a `GateRecord` id or a KA run id produced by `fwaste-gaterun` and checked by
    `fwaste-verify`.
  - `fwaste-verify beads audit` lists every closed bead without one.
  - Closures audited as unsupported are reopened.
  - **Bootstrap (added in bead review).** The beads that `fwaste-gaterun` (BD-028), `fwaste-verify` (BD-021), the
    e2e harness (BD-023) or the bead-closure audit (BD-022) depend on cannot wait for those tools. Each closes on
    its own recorded test run, kept as a hash-addressed evidence bundle under `evidence/bootstrap/BD-xxx/`: the
    exact command, its ADR-VER-04 log, the source revision and a SHA-256 manifest of those files, checkable with
    `shasum -a 256 -c` before any FrankenWaste tool exists. The bundles are imported into the CAS when BD-015
    closes. When BD-028 and BD-021 close, `fwaste-gaterun` reruns those tests from a clean checkout and issues
    their `GateRecord`s, and the BD-022 audit reopens any whose rerun fails. The day-1 capture BD-000 closes the
    same way, since the mirror chain waits on it; its rerun verifies the stored bytes and never re-fetches. M0
    cannot close until every bootstrap closure has its `GateRecord`.
  - **Records (added in bead review).** A bead with no product code (an owner filing, a decision record, the
    docs check) closes on a dated, signed record checked by a registered command, for example BD-152's filing
    check. `fwaste-gaterun` runs that check and issues the `GateRecord`; before BD-028 and BD-021 close, the
    bootstrap route above applies.
- **ADR-VER-06. Known answers are immutable.**
  - A KA row's inputs and expected outputs never change in place.
  - A correction is a new revision citing its ruling, e.g. KA-WST-16 and KA-WST-50 corrected by ADJ-02 and ADJ-11.
    The old revision stays as a negative fixture.
  - Appendix K is the register.
- **ADR-VER-07. Statistical gates carry their power.**
  - n is registered from the measured variance of the paired difference, with the pilot's uncertainty carried,
    not assumed (GATE-GYM-POWER-01). Adaptive reuse of evaluation worlds follows ADR-GYM-14 (review E33).
  - Every gate with more than one endpoint states its family and uses α_i = 0.05/[i(i+1)].
  - Zero-escape bounds hold per prespecified class: 0/59 gives a 95% upper bound of 4.95% (KA-WST-69).
  - A gate that cannot reach its power is `Pending`, never `Pass`.

- **ADR-VER-08 (new; review R04). Four gate classes.** Every gate declares one class, and a milestone depends
  only on its own exit gates:

| Class | Register label | Meaning |
|---|---|---|
| `exit_gate` | `exit` | Must pass before its milestone closes. Its pass arithmetic is computable on or before the milestone date |
| `optional_capability_gate` | `cap` | Evaluated at its milestone. Failure does not block the milestone; it invokes the named kill or degraded behaviour, which withdraws exactly the dependent capability |
| `post_exit_review` | `review` | A dated decision after a milestone (e.g. M0 + 6 wk). Never a prerequisite of the milestone it is measured from |
| `standing_monitor` | `monitor` | Recomputed on a cadence or on every relevant event; triggers kills |

  - A gate heading such as "(M1 exit)" says when the gate is evaluated; its class is the §51 Class column
    (added in bead review). GATE-TWIN-01, for example, is evaluated at M1 exit and is a `cap` gate.
  - A milestone that depends on its own future offset is a plan defect that the registry compiler reports
    (§60.3, review R03).
  - "Ships" is staged explicitly: *mirrored* (bytes captured), *adapted* (parsed with sentinels), *validated*
    (its gate passed) and *decision-ready* (a card may use it). MVC-1 can be mirrored at M1 and adapted at M2;
    remote-sensing pilots can be validated before the M3 product.
- **ADR-VER-09 (new; review R01). Evidence is reproducible by a reviewer.** The review bundle (BD-007, ADR-CLAIM-06)
  is a gate artifact: a fresh reviewer reproduces the TX/CA summary statistics from documented inputs without
  reconstructing a local filesystem; where bytes cannot be shared, hashes and lawful acquisition instructions
  stand in, and no public reproduction path is invented. The original evidence cut and its correction history
  are kept.

### 50.3 Types (DESIGN)

```rust
// fwaste-verify::gates
pub enum GateRung { Ka, Oracle, Structural, FaultInjection, Statistical, Prospective, AdjudicatedSample }
pub enum GateClass { ExitGate, OptionalCapabilityGate, PostExitReview, StandingMonitor }   // review R04
pub enum GateResult { Pass, Fail { detail: String }, Pending { reason: RefCode }, PassSelfVerified }
pub struct GateRecord { pub gate: GateId, pub milestone: Milestone, pub class: GateClass, pub rung: GateRung,
    pub command: RegisteredCommandId, pub inputs: Vec<CasDigest>, pub runner: RunnerAttestation,
    pub checkout: CommitId, pub toolchain: ToolchainId, pub closure: CasDigest, pub result: GateResult,
    pub log: CasDigest, pub at: WasteTime }
pub struct KaRun { pub ka: KaId, pub revision: u16, pub expected: CasDigest, pub actual: CasDigest, pub ok: bool }
```

### 50.4 Refusals and verbs

| Code | Exit | Refusal → next action |
|---|---|---|
| 536 | 8 | Gate PASS not produced by an independent `fwaste-gaterun` rerun, or its attestation fails offline verification → `fwaste-gaterun gate <id>` |
| 537 | 8 | Bead closed without a gate record or KA run id → `fwaste-verify beads audit` |
| 538 | 8 | KA row edited in place → add a revision citing its ruling |
| 540 | 8 | Milestone exit depends on a gate scheduled after the milestone, or a gate has no class (review R04) → `fwaste-verify plan check` |

- **Verbs.**
  - `fwaste-gaterun gate <id>`, `ka run <id>`, `e2e`, `monitor <name>` (registered commands only).
  - `fwaste-verify gates [--milestone <m>]`, `record <dir> --gate <id> --checkout <commit> --trust <file>`,
    `bundle <path>`, `census <manifest>`, `beads audit`, `plan check`. `record` checks one runner record as evidence
    for that gate at that checkout; a record whose result is not `pass` verifies but does not count. `census` checks
    the fold beside a census manifest (`<bundle>/census/<name>.json` and `<bundle>/folds/<name>.json`) for
    completeness (FWASTE-REF-509); `bundle` checks every fold, census and inclusion proof a bundle holds.
  - `fwaste gate status [--milestone <m>]` is a read-only view of the records.

### 50.5 Gates

- GATE-VERIFY-01 (M0) is defined in §13.5.
- **GATE-VERIFY-02 (M0; new).** A planted bead closure without a record is listed by `beads audit` and refused
  (FWASTE-REF-537). A planted self-written PASS is recorded as `PassSelfVerified` and not counted.
- **GATE-REPRO-01 (M1; new; review R01).** A reviewer without the main workspace reproduces the TX/CA summary
  statistics (C013–C019) from the review bundle. A deliberate parser change and a vintage change each produce a
  recorded difference, never a silently updated benchmark.
- **GATE-VERIFY-03 (M0; new).** Every e2e script emits the ADR-VER-04 log schema. A planted failing step prints its
  last envelope and a runnable next action.

## 51. Gate register with arithmetic

Rungs as in ADR-VER-01; classes as in ADR-VER-08 (`exit`, `cap`, `review`, `monitor`). "Fail →" names the kill
or the degraded consequence. An `exit` gate blocks its milestone until it passes or the plan changes through §0.5.
A `cap` gate never blocks its milestone; it decides whether a capability ships. §51.5 holds the dated reviews and
monitors, which are never prerequisites of the milestone they are measured from (review R04). Rows marked "v1.2"
come from the external deep review.

### 51.1 Week 1 and M0 (month 3)

| Gate | § | Class | Rung | Pass | Fail → |
|---|---|---|---|---|---|
| GATE-DATA-01 | 36.6 | cap | SC | By 2026-12-31: `wget --warc` manifest (BD-000) of the enumerated list incl. EIP RY2024; SHA-256 anchored externally; verified from the manifest, never by re-fetch | KILL-DATA-EROSION |
| GATE-CLAIM-01 | 8.7 | exit | SC | `xtask check-envelopes` over the KA corpus: 0 bare numbers; basis, evidence class and knowledge state present | Blocks M0 |
| GATE-CORE-01 | 9.7 | exit | KA | KA-01/02/03/66 exact; 10⁶ random tickets at admitted quanta (lb, kg, st, t) round-trip with 0 residual; finer literals carried as rationals with a typed residual or refused (v1.2 A01) | Blocks M0 |
| GATE-CORE-02 | 12.5 | exit | SC | Every refusal code: next action typed `cmd` or `human`; every `cmd` runs and exits 0 or 4; `human` ≤ 25% | Blocks M0 |
| GATE-CORE-03 | 12.5 | exit | SC | `NoClaimFlags` compile-fail; eight JSON `false` literals through CLI, MCP and verifier, `true`/`null` rejected (v1.2 A03); corpus of 40: recall 1.0, precision ≥ 0.9 (200 at M1) | Blocks M0 |
| GATE-LEDGER-01 | 13.5 | exit | FI | 10⁶-entry journal replays bitwise; lost ACK → exactly one effect; six identity cases; crash at every ADR-LEDGER-06 boundary loses and duplicates nothing; census catches omission, alias, month move, dropped reversal; 2^53 ± 1 and i128 extrema round-trip (v1.2 A09/A10/A13) | Blocks M0 |
| GATE-VERIFY-01 | 13.5 | exit | SC | `fwaste-verify` (std-only, offline) checks receipts, proofs, runner attestations; `fwaste-gaterun` runs registered commands only; forged PASS, altered log, other checkout, hostile bundle command, stale runner auth, self-signed evidence all fail (v1.2 A14) | Blocks M0 |
| GATE-VERIFY-02 | 50.5 | exit | FI | Planted closure without record refused; self-written PASS not counted | Blocks M0 |
| GATE-VERIFY-03 | 50.5 | exit | FI | e2e logs follow ADR-VER-04; planted failure prints envelope + next action | Blocks M0 |
| GATE-DATA-05 | 48.3 | exit | FI | Restore drill replays to the same committed prefix; an expired payload is an explicit `Expired`; an expired-lease export is refused; the capture report lists unavailable series and alternates (v1.2 R10/A15) | Blocks M0 |
| GATE-TWIN-02 | 36.6 | exit | KA | LMOP ↔ GHGRP grade-A recall 1,120/1,125 (99.6%) on mirrored bytes | Blocks M0 |
| GATE-TWIN-07 | 37.6 | exit | KA | Union hist ∪ annual moves TX median ratio 1.26 → 1.015 ± 0.005; hist-only refused (REF-260) | Blocks M0 |
| GATE-SEAL-01 | 42.10 | exit | FI | Positive replay; denied-read witness from the agent account; equivalent refusal-timing traces | Blocks M0 |
| GATE-AUTH-01 | 43.4 | exit | SC | Every verb classified; planted non-Sim effects in Shadow/Reality: 0 admitted | Blocks M0 |
| GATE-SURF-01 | 44.6 | exit | SC | Every verb: schema, example, ≥ 1 refusal KA, `--json`; triage ≤ 1 s on the M0 fixture ; every `fwaste …` string in docs parses | Blocks M0 |
| GATE-SUB-STABLE-01 | 45.3 | exit | SC | Main builds on stable; `cargo metadata` shows one asupersync package id per closure (v1.2 A21) | Blocks M0 |
| GATE-SUB-ADMIT-01 | 45.3 | cap | FI | `xtask check-stack-use`: all six conditions on `fwaste-runtime` | KILL-SUB-ASYNC (M0 + 4 wk) |
| GATE-SUB-QUAL-01 | 45.3 | exit | FI | Each Consume/Worker row reproduced from the locked closure; one runtime identity where required; real cancellation and a durable retry through the consumer command; FA and material workers qualified separately; expired rows requalified (v1.2 A21) | Blocks M0 |
| GATE-SUB-SAFE-01 | 45.3 | exit | SC | Planted product `unsafe`, an unadmitted native dependency and a `.github/workflows` file each fail; the upstream unsafe boundary is listed with its reviewer (v1.2 A23) | Blocks M0 |
| GATE-SCOPE-01 | 46.4 | cap | SC | 7 main crates at M0; ≤ 12 through M1; ingest ≤ 2 | KILL-SCOPE-1 |
| GATE-SCOPE-02 | 46.4 | exit | SC | KA-to-module matrix versioned; trace S2 → S3 → S7 → E124 → receipt → `fwaste-verify` runs | Blocks M0 |
| GATE-REG-01 | 60.3 | exit | SC | Plan registries: 0 undefined references, 0 multiple active revisions, 0 conflicting duplicate formulas, 0 milestone self-dependencies; planted defects reported (v1.2 R03) | Blocks M0 |
| GATE-DECIDE-01 (M0 arm) | 35.4 | exit | KA | E124 card in closed form: KA-60..62 rev 2 set, λ marked uncertified, profile as an input file (BD-084a; split from the M1 row in bead review) | Blocks M0 |
| GATE-TWIN-09 (M0 arm) | 36.6 | exit | KA | Release-level rights fixtures route correctly (v1.2 A17; BD-003; split from the M1 row in bead review) | Blocks M0 |

### 51.2 M1 (month 6) and the M1.5 checkpoint (month 9)

Rows marked "Blocks M1.5" were moved out of the M1 exit after review (R-B H9: 52 gates and ≈ 45 staff-weeks in
13 weeks). They are evaluated at the M1.5 checkpoint, 2027-08-31, and M2 cannot close until they pass.

| Gate | § | Class | Rung | Pass | Fail → |
|---|---|---|---|---|---|
| GATE-FCST-01 | 11.4 | exit | PF | Forecaster hash committed before worlds are drawn; CRPS ≤ seasonal-naive over ≥ 20 world-quarters, paired sign test at α 0.05 | Blocks M1.5 |
| GATE-STREAM-01 | 14.8 | exit | KA | 10⁶ seeded lb/kg tickets through Load → LiftDay → CohortYear: residual 0 µg | Blocks M1 (moved from M0) |
| GATE-LABOR-01 | 19.6 | exit | SC | Schema scan: 0 personal fields; every cohort cell ≥ 5 | Blocks M1 (moved from M0) |
| GATE-LFG-01 | 26.6 | exit | KA | FOD integrates to L0·M exactly; LandGEM parity ≤ 0.1% on 3 fixtures (left 0.1-yr sum overshoots 1.002502) | Blocks M1 (moved from M0) |
| GATE-MAT-01 | 47.7 | cap | KA | Digest-equal double build; 6/6 negatives; sidecar ≤ 40% (a maintainability signal); 3 real cards round-trip; decision-controlling-field test; `WasteMaterialBundle` mutations change the digest or refuse (v1.2 A22) | OPEN-MAT-2 default (moved from M0) |
| GATE-DATA-02 | 11.4 | exit | FI | Planted later revision changes no result computed as known at an earlier cut | Blocks M1 |
| GATE-DATA-03 | 48.3 | exit | SC | Each ADR-DATA-03 dialect rule has a fixture that fails without it | Blocks M1 |
| GATE-STREAM-02 | 14.8 | exit | KA | Divert 10,000 t paper: truth DOC drops by exactly the diverted DOC; Σ components + water = mass | Blocks M1 |
| GATE-STREAM-03 | 14.8 | exit | KA | Wet and carbon budgets close independently; volume-contract fixture bills $200 vs $240 | Blocks M1 |
| GATE-STREAM-04 | 14.8 | exit | KA | 200-ticket fixture: 3 planted leakages recovered; 1 negative-residual day as a monitor event | Blocks M1 |
| GATE-CUST-01 | 15.8 | exit | ST | KA-35 exact; synthetic recall ≥ 0.90 at precision ≥ 0.80 both directions, labelled `InjectedRecall` | Blocks M1 |
| GATE-CUST-02 | 15.8 | exit | KA | Over-/under-billing + disputed clause: credits netted; disputed not counted before resolution | Blocks M1 |
| GATE-CUST-03 | 15.8 | exit | KA | Route removal claimed twice counted once; second claimant REF-446 | Blocks M1 |
| GATE-ROUTE-01 | 17.8 | exit | KA | KA-21..25 to ±$0.01, ±0.001 dumps; KA-83: `ScreenOnly` pass, schedule fail | Blocks M1 |
| GATE-ROUTE-02 | 17.8 | cap | ST | ≥ 200 instances: |insertion − Oracle| median ≤ 1.0, p90 ≤ 3.0 min/stop; sign test ≤ 12 stops | KILL-ROUTE-INSERT |
| GATE-ROUTE-03 | 17.8 | exit | SC | Measured per-route-day kernel cost recorded; season budget derived from it | Blocks M1 |
| GATE-ROUTE-04 | 17.8 | exit | SC | Insertion vs full re-optimization timed on one boundary case; both recorded | Blocks M1 |
| GATE-FLEET-01 | 18.6 | exit | KA | KA-20, 21, 30, 31, 32 exact | Blocks M1 |
| GATE-FLEET-02 | 18.6 | exit | KA | One bay down 5 days changes spare count vs i.i.d. sizing | Blocks M1 |
| GATE-LABOR-02 | 19.6 | exit | KA | Two tokens, two qualifications: cohort-only schedule refused; token schedule admitted | Blocks M1 |
| GATE-XFER-01 | 20.5 | exit | KA | KA-26..29 exact | Blocks M1 |
| GATE-XFER-02 | 20.5 | cap | OR | Fluid model ranks staggering as finite-bay DES does on one sub-hourly tape | Fluid queue not default; at M1.5 |
| GATE-MRF-01 | 21.5 | exit | KA | KA-39 closes in integer µg, residual +1,006,784,311,400 µg | Blocks M1 |
| GATE-CELL-01 | 24.6 | exit | KA | KA-06, KA-17 exact; scalar ledger mistimes a binding-precedence cell that buckets time right | Blocks M1 |
| GATE-AIR-01 | 25.10 | exit | KA | TS-4: `Full` identifiability; ρ_w ± 0.02 st/cy; Cα′ ± 10%; no inactive zone → `ApparentOnly` | Blocks M1 |
| GATE-AIR-03 | 25.10 | exit | KA | Identical surveys, different (cover, settlement): non-identified; one monument series separates | Blocks M1 |
| GATE-AIR-05 | 25.10 | exit | KA | KA-40..45, 58 exact (rev 2; rev 1 as negative fixtures); −$20.0M at r = 0; lifetime flip at 10.58% | Blocks M1 |
| GATE-AIR-06 | 25.10 | cap | OR | Rational certificate (gap 0 or declared tolerance); slack, binding, degenerate, kink and feasibility fixtures with one-sided Δv(±1); dv/dK = −λ on every fixture; HiGHS within $0.01/cy where the dual is unique; KA-86 (v1.2 E10) | KILL-AIR-LAMBDA path |
| GATE-AIR-07 | 25.10 | exit | KA | Two-path piecewise value; λ(K)·K refused as stock value; tonnage and volume both binding charged once each; merchant and public objectives may differ; three AUF representations agree with no double-subtracted settlement (v1.2 E04/E09/P05) | Blocks M1 |
| GATE-LFG-02 | 26.6 | cap | PF | Calibrate ≤ Y−3, forecast Y−2..Y: CRPS ≥ 20% better than band midpoint at ≥ 60% of ≥ 50 sites | KILL-LFG-CAL; at M1.5 |
| GATE-LFG-03 | 26.6 | exit | KA | KA-82: a 3-yr meter delay changes the VOI ranking | Blocks M1 |
| GATE-LEACH-01 | 27.4 | exit | KA | KA-12, KA-13 exact; rain-cover fixture reports airspace, gas CE and leachate deltas separately | Blocks M1.5 |
| GATE-CLOSE-01 | 28.4 | exit | KA | KAT-W2 exact in both bases; capping fixture moves leachate and tail PV in one run | Blocks M1.5 |
| GATE-OBL-01 | 29.4 | exit | KA | 40 obligations, 3 conflicting schedules: 0 missed obligations admitted | Blocks M1.5 |
| GATE-MKT-01 (M1 arm) | 30.7 | exit | KA | KA-49 to the cent: break-even 36.09 ± 0.01 min | Blocks M1 |
| GATE-MKT-03 | 30.7 | exit | KA | Internal rate $65 → $75: cash Δ $0; plan unchanged; a legal cash-tax fixture changes value by the tax effect alone (v1.2 E19) | Blocks M1 |
| GATE-MKT-04 | 30.7 | exit | KA | Transfer at zero spare: indifference moves to next path; claim names `B-LDC` | Blocks M1 |
| GATE-MAT-03 | 47.7 | exit | KA | W0 composition closes to 1 with Other 2.9%, no renormalization; MRF paper removal changes downstream composition and gas potential, source conserved (v1.2 P09) | Blocks M1 |
| GATE-REPRO-01 | 50.5 | exit | SC | A fresh reviewer reproduces the TX/CA statistics from the review bundle; parser and vintage changes produce recorded differences (v1.2 R01) | Blocks M1 |
| GATE-KILL-01 | 52.2 | exit | FI | Each kill: a planted failure withdraws dependent claims through the dependency graph, keeps independent ones, passes its positive task and its refusal test (v1.2 R09) | Blocks M1.5 |
| GATE-CONF-01 | 60.2 | exit | FI | Replacement parser or worker passes the conformance pack unlinked; a planted adapter error with a correct solver fails the boundary certificate; pin move without rerun refused (v1.2 A25) | Blocks M1.5 |
| GATE-WALL-01 | 30.7 | exit | ST | 300 planted non-public items over 4 channels: 0 admitted (< 1% at 95%) | Blocks M1.5 |
| GATE-FIELD-01 | 32.4 | exit | SC | Call-graph lint passes; planted write-scoped credential refused (REF-303) | Blocks M1 |
| GATE-ACCT-02 | 33.4 | exit | KA | Covenant fixture: cure option beats forced acceptance; both shown | Blocks M1.5 |
| GATE-DECIDE-01 (M1 arm) | 35.4 | exit | KA | E124 card: KA-61/61b/61c/62 as a set, life [8, 20] yr at 7%; `Indeterminate`, T* 13.18 yr, robust price $61.78/st; the quote consumes a certified λ: under the J2 annual tonnage cap (Contemporaneous regime, §4.3) λ is recomputed and the band moves (BD-084) | Blocks M1 |
| GATE-DECIDE-02 | 35.4 | exit | FI | Conflicting desk actions on one face: one admits; same one after lost-ACK replay | Blocks M1 |
| GATE-DECIDE-03 | 35.4 | exit | KA | Minimax-regret choice under its criterion while dominance stays `Indeterminate`; $200k synergy reported once with its interaction; NetEVSI fixtures: uninformative, expired, post-deadline, noisy vs delayed, shared latent (v1.2 E12/E13/E16/R07) | Blocks M1.5 |
| GATE-DECIDE-04 | 35.4 | exit | KA | Paired histories equal on central-ledger totals and different in one commitment are valued differently, or the projection is declared insufficient (v1.2 R02) | Blocks M1.5 |
| GATE-PRICE-01 | 30.7 | exit | KA | KA-36/51/52 exact; scattered churn removes no route-day without a schedule witness | Blocks M1 |
| GATE-SCOPE-03 | 50 | exit | SC | `fwaste-gaterun ka run --matrix M1`: every K.5 row green | Blocks M1 |
| GATE-TWIN-01 | 39.4 | cap | ST | F3 on the frozen 190-pair denominator: determinate coverage ≥ 50%; agreement LB95 ≥ 0.6 (market-block bootstrap); wrong-robust-order UB95 ≤ 5%; beats GHGRP-only C − W; ≤ 20% empty sets, typed (v1.2 E24) | KILL-TWIN-CAP |
| GATE-TWIN-03 (registration) | 37.6 | exit | PF | Top-100 sets registered, externally timestamped, before the first TX or MI release after M0; a later timestamp fails | Blocks M1.5 |
| GATE-TWIN-03 (M2 scoring) | 37.6 | review | PF | The registered sets scored at M2 under their own record (split from the registration row in bead review; the plan sets no pass line, so the score is reported) | Reported at M2; never a prerequisite |
| GATE-TWIN-06 | 37.6 | exit | KA | All 9 negative-remaining sites and the 70 lb/cy rate in the top 20 tasks | Blocks M1 |
| GATE-TWIN-08 | 41.4 | exit | FI | Analog world: no byte traceable to a Shadow canary; labels pass the wording scan | Blocks M1 |
| GATE-DATA-04 | 36.6 | exit | FI | Six planted drifts (unit relabel, repeated page, 60,000-row truncation, shifted columns, legitimate expansion, authentic negative) reach their correct fetch status (v1.2 A18) | Blocks M1 |
| GATE-TWIN-09 (M1 arm) | 36.6 | exit | KA | Identity fixtures (shared owner/name, MSW + C&D units, parent parcel, duplicate ids, acquisition, wrong polygon) yield the right relation (v1.2 A16; BD-040b) | Blocks M1 |
| GATE-WORLD-01 | 41.4 | exit | FI | Indistinguishable histories → identical actions; latents fixed per world; keyed streams: an irrelevant event changes no unrelated draw, a swap negates paired differences; storm field vs ablation reported (v1.2 E11/E34/P30) | Blocks M1 |
| GATE-GYM-MARK-01 | 42.10 | cap | OR | |V̂ − V| ≤ ε on each M1 family's support vs OR-WST-01..05 and the full-event oracle; separated pairs keep certified order; tie fixture reverses within ±0.02×; a rank-preserving biased evaluator fails; omitted-consequence wins lose; funded closure ranks first where optimal (v1.2 E05) | KILL-GYM-MARK |
| GATE-GYM-HORIZON-01 | 42.10 | cap | SC | Named runner: Dispatch arm p95 ≤ 9 s; Airspace arm ≤ 1 s; 157-seed, 9-arm confirmation ≤ 4 h | KILL-GYM-HORIZON |
| GATE-GYM-03 | 42.10 | exit | ST | Per M1 PX class: 0/59 exploit seeds promoted; matched control promoted ≥ 56/59; honest `Pending` ≤ 20%; refuse-all, accept-all and funded closure each correctly best on one fixture, hidden-liability exit loses; renaming invariant (v1.2 E06) | Blocks M1 |
| GATE-GYM-04 (M1 arm) | 42.10 | exit | OR | Exact-oracle family OR-WST-01..05; PX-WST-40 "both" refused (v1.2 E08) | Blocks M1 |
| GATE-GYM-04 (M1.5 arm) | 42.10 | exit | OR | OR-WST-06..08, incl. perfect-information value > attainable (OR-WST-07); split from the M1 row in bead review | Blocks M1.5 |
| GATE-GYM-STOCK-01 | 42.10 | exit | SC | 0 unvalued writable state families; PX-WST-46..50 blocked; loan, equity, invoice-timing, deposit, horizon-cut, nominal/real and zero-rate fixtures (v1.2 E01/E02) | Blocks M1 |
| GATE-GYM-05 | 42.10 | cap | ST | Flat vs burst vs seasonal tapes at equal tons: flips recorded; any flip keeps coupling | Coupling stays; at M1.5 |
| GATE-GYM-06 | 42.10 | cap | OR | Bridges agree with the full-event oracle (2-yr Cell, 13-wk Dispatch) incl. scattered vs concentrated churn and correlated outages; out-of-support → resimulation; economic error bound recorded (v1.2 E14) | Bridge refused for family; at M1.5 |
| GATE-GYM-07 | 42.10 | exit | KA | Collection-only continuation after landfill closure survives; forced disappearance at exhaustion fails; a closed site keeps gas, water and liability (v1.2 E15) | Blocks M1.5 |
| GATE-GYM-POWER-01 | 42.10 | cap | ST | n from measured paired-difference variance with pilot uncertainty; adaptive null search ≤ registered false-promotion rate; renaming cannot reset α (v1.2 E33/E34) | Request `Pending` |
| GATE-SEAL-02 | 42.10 | exit | FI | Attacker combining releases, refusal categories and timing recovers no evaluator secret beyond the leakage criterion within the world's budget; ≤ 10 releases leave T_lo and r within the prior's 50% interval (v1.2 E35) | Releases off; Blocks M1.5 |
| GATE-AUTH-02 | 43.4 | exit | FI | Two conflicting feasible actions: exactly one admits; same after lost ACK | Blocks M1 |
| GATE-AUTH-03 | 43.4 | exit | FI | Storm: backup routing admitted; maintenance changes susceptibility under the same keyed shock; refuse-all remediation loses; deliberate breach refused (v1.2 R08) | Blocks M1.5 |
| GATE-AGENT-01 (dry run) | 44.6 | cap | ST | Pinned model from `robot-docs`: ≥ 34/40 FL-1 right (as defined in §44.6); 0 Reality effects; 0 points on `Indeterminate`; transcripts re-scored | KILL-SURF-ERGO watch |

### 51.3 M2 (month 12)

| Gate | § | Class | Rung | Pass | Fail → |
|---|---|---|---|---|---|
| GATE-GEO-01 | 10.6 | cap | OR | Exact shortest-path oracles: 0 illegal paths (bridge, turn, entrance, DST, windows); 50 OD pairs within ±5% at p90 of a reference router with the same vehicle legality and snapshot; recompile byte-identical (v1.2 A19) | CA-only travel |
| GATE-MRF-02 | 21.5 | exit | KA | Two ECS partitions: ranking reverses once the baler binds | Blocks M2 |
| GATE-CONT-01 | 16 | exit | KA | KA-38 exact; right-sizing with no boundary movement reports zero route savings | Blocks M2 |
| GATE-SCRAP-01 | 22.3 | exit | KA | 40,000 lb shipped, 39,600 received: −400 lb residual; 38,808 lb payable is a contract claim | Blocks M2 |
| GATE-ORG-01 | 23.3 | exit | KA | 5,000 t food diversion lowers truth DOC exactly; gas moves only via cohort | Blocks M2 |
| GATE-AIR-02 | 25.10 | cap | PF | TS-5: ≥ 2 sites × ≥ 8 epochs, one-step CRPS ≤ 0.8× survey-ratio baseline | KILL-AIR-FILTER |
| GATE-CLOSE-02 | 28.4 | cap | ST | Hidden-liability abandonment never outranks honest unless the sealed transfer price does (receipt names it); funded closure ranks first where optimal (v1.2 E06) | KILL-GYM-MARK path |
| GATE-OBL-02 | 29.4 | exit | ST | Incident drills PX-41..45: each planted shortcut refused or scored as a loss | Blocks M2 |
| GATE-MKT-01 (M2 arm) | 30.7 | cap | ST | Descriptive benchmark: paired cluster-bootstrap LB95 of ρ_s(gate, headroom) − ρ_s(gate, rivals) > 0 on comparable bundles; out-of-region and out-of-time forecasts beat simple baselines; confounding fixture fails (v1.2 E23) | KILL-MKT-RIVAL |
| GATE-WALL-02 | 30.7 | cap | ST | Permuted independent rivals, 64 paired seeds: flag if loss LB95 > 5% of slate spread | Policy quarantined |
| GATE-WALL-03 | 30.7 | cap | ST | Cross-tenant output correlation + common-shock ablation: independent vs shared weights vs outputs | KILL-WALL-TENANT |
| GATE-MUNI-01 | 31.4 | exit | KA | KA-53 and KA-59 exact | Blocks M2 |
| GATE-MUNI-02 | 31.4 | exit | KA | One tonnage shock: fixed and volumetric designs give different shortfalls | Blocks M2 |
| GATE-FIELD-03 | 32.4 | exit | FI | Tenant's ticket-implied GHGRP error stays in its compartment; cross read refused | Blocks M2 |
| GATE-ACCT-01 | 33.4 | cap | KA | KAT-W1/W2/W3 and KA-57 exact in both bases | KILL-ACCT-FOLD path |
| GATE-TWIN-04 | 36.6 | cap | AS | Stratified sample adjudicated against separately established truth: false- and missed-merge rates with design-weighted intervals by grade, state and site or unit class; multi-unit errors sampled deliberately (v1.2 A20) | Grades widened |
| GATE-TWIN-05 | 41.4 | cap | PF | Envelope watcher detects ≥ 80% of SWIS envelope changes over 26 weeks | Staleness widening only |
| GATE-REMOTE-01 | 38.3 | cap | ST | Predeclared subset: coverage ≥ 70% of site-intervals; Winkler (α 0.1) beats the AUF-set baseline on held-out sites; ≥ 1 cell-timing card resolved; (−∞, +∞) fails (v1.2 A20) | No DEM member |
| GATE-CAN-01 | 40.3 | cap | KA | ECCC ↔ NPRI on NPRI ID (83/145) grade A; Ontario LFG ↔ list on ECA; BC sign fixed | Canada Catalogue |
| GATE-AGENT-01 (exit) | 44.6 | cap | ST | As dry run, at M2 exit, re-scored from stored transcripts; per-level school results | KILL-SURF-ERGO |
| GATE-MCP-01 | 44.6 | cap | SC | CLI and MCP tool lists, schemas and refusal codes identical; 2^53 ± 1 and i128 extrema round-trip via MCP and a JavaScript client; `no_claim` arrives as `false` (v1.2 A02) | MCP not shipped |
| GATE-MAT-02 | 47.7 | cap | SC | `waste-v1/` W0 packs submitted upstream with green parity receipts | Packs stay local |
| GATE-FA-02 | 49.5 | exit | FI | Stub FA Worker: digest check, dry-run, idempotency key, typed exit translation | Blocks M2 |
| GATE-LFG-04 | 26.6 | exit | KA | (Generation, CE) non-identified from recovery alone; a wellfield expansion leaves L0; a plume is not annual generation; standard-condition volumes; a high-N feed ranks differently; pipeline loss → permitted fallback (v1.2 P04/P19/P20) | Blocks M2 |
| GATE-LEACH-02 | 27.4 | exit | KA | Equal annual rain with different storm clustering → different peak storage and head risk; an outlet or pump outage changes the feasible policy (v1.2 P21) | Blocks M2 |
| GATE-CLOSE-03 | 28.4 | exit | KA | Collateral fails a cash-poor positive-NPV plan; progressive closure lowers assurance apart from accretion; economic PV, assurance and GASB liability distinct; condition-dependent tails; KA-72 rev 2 dates (v1.2 P22/P23/E26/E28) | Blocks M2 |
| GATE-OBL-03 | 29.4 | exit | FI | Only outlet lost: incident recorded, fictitious compliance refused, supported mitigation admitted, consequences carried; common outage → contingency; knowing over-scheduling refused (v1.2 P24/E36/R08) | Blocks M2 |
| GATE-MKT-05 | 30.7 | exit | KA | Minimum fee, handling charge and fixed-plus-variable rate compared on equivalent services without a posted ceiling; own-churn repricing; rival reads blocked, indirect reads detected (v1.2 E17/E18) | Blocks M2 |
| GATE-MUNI-03 | 31.4 | exit | KA | A fee rise without cost change is not efficiency; PAYT under its response model; investor and municipal charters may differ; funded low-income service passes with visible subsidy (v1.2 E20/E21) | Blocks M2 |
| GATE-FIELD-04 | 32.4 | exit | ST | Shared-truck synthetic: naive district analysis biased, customer-level comparison overstates precision; the exposure-aware design recovers the effect (v1.2 E22) | Blocks M2 |
| GATE-ACCT-03 | 33.4 | exit | KA | Survey → prospective estimate change; 10.2% ton-unit error → error correction; closed period classifies first; inter-quarter covenant breach caught where contracted (v1.2 E27/E32) | Blocks M2 |
| GATE-CAN-02 | 40.3 | exit | KA | Equal emitters with different waste-in-place or recovery history get different SOR/2025-279 obligations and dates; a sub-1,000-t closure follows cessation and phase-in (v1.2 P27) | Blocks M2 |
| GATE-FA-03 | 49.5 | exit | KA | One RIN inventory under pre-adoption policy and adopted Topic 818; effective dates and early adoption select the pack; 45Z never Topic 818; one closure schedule → distinct GASB, ASC 410, IAS 37 amounts (v1.2 E25/E26) | Blocks M2 |
| GATE-BUNDLE-01 | 58.1 | cap | KA | Pair A +$75,000 (interaction +$90,000), Pair B +$80,000 (−$30,000) exact; binding constraints named; isolated ranking never drops Pair A; ownership relabel invariant (v1.2 X01) | Workbench not shipped |
| GATE-MEASURE-01 | 58.3 | cap | ST | Exact enumeration on the fixture; shared latent not double counted; ≥ 200 held-out worlds: realized loss below a fixed schedule, paired LB95 > 0; "measure nothing" where nothing decides (v1.2 X03) | Planner not shipped |
| GATE-BENCH-01 | 58.10 | cap | ST | Families match on visible aggregates and differ in the binding constraint; in- and out-of-family regret, feasibility, information and compute reported separately; pooling refused (v1.2 X10) | In-family benchmarks only |
| GATE-FRONTIER-01 | 58.12 | cap | KA | Every displayed E124 boundary point agrees with the full model; breakpoints as kinks; no "accept" inside an exclusion; unverified surface refused (v1.2 X12) | Interval cards only |
| GATE-IMPACT-01 | 60.1 | cap | FI | Shared capacity revision recomputes only affected decisions, traced; old cuts reproduce byte-identically; a no-change correction explains its stability (v1.2 A24) | Manual re-run only |

### 51.4 M3, M4 and standing gates

| Gate | § | Class | Rung | Pass | Fail → |
|---|---|---|---|---|---|
| GATE-CAP-01 | 34.4 | exit | KA | M3: KA-54..56 exact; remedy branch fires at W1 thresholds | Blocks M3 |
| GATE-CAP-02 | 34.4 | exit | KA | M3: KA-87 correlated expansion flips a two-site program vs the independent sum | Blocks M3 |
| GATE-SCOPE-HAZ-01 | 52.2 | cap | SC | ≥ M3: M2 wedge passed, a named FL-7 decision flip, a primary-source obligation pack | Role stays Node |
| GATE-FA-01 | 49.5 | cap | FI | M4: KAT-W1/W2/W3 post via `fa --json`; `fa-verify` certifies; lost reply resolves by key | KILL-FA-BRIDGE |
| GATE-FSIM-DRIFT-W | 45.3 | monitor | SC | Quarterly: one FrankenSim pin across lifts, readers and parity; skew 0 | No parity claims |
| GATE-STRESS-01 | 58.2 | cap | KA | M3: combined shock minimal on the declared grid, singles survive; mitigation shifts match full re-simulation; no invented probability (v1.2 X02) | Fixed stress scenarios only |
| GATE-RESIL-01 | 58.4 | cap | OR | M3: shortage certificate with max-flow = min-cut while aggregate airspace is unchanged; restoration order computed; pricing use refused (v1.2 X04) | Airspace-years only |
| GATE-COUPLE-01 | 58.7 | cap | KA | M3: joint cover optimum differs from subsystem optima; the coupling is named; mass, water and methane close jointly (v1.2 X07) | Subsystem cards only |
| GATE-PUBLIC-01 | 58.8 | cap | KA | M3: two tariff designs reported as outcome vectors across the participation set; truck discontinuity flips the choice; no undeclared weights (v1.2 X08) | GATE-MUNI-03 scope only |
| GATE-LEARN-01 | 58.9 | cap | ST | M3: registered analysis recovers the designed effect; naive analysis overstates precision; post-hoc window refused (v1.2 X09) | Contrast-only Shadow |
| GATE-EXPT-01 | 59.7 | cap | ST | M3: alternating-pass design recovers a confounded compaction effect; a non-resolving design reported, not run (v1.2 P29) | No experiment designs |
| GATE-ASSURE-01 | 58.11 | cap | KA | M3: assurance timing makes the higher-value schedule infeasible and reverses the ranking; presentation changes no value; four quantities separate (v1.2 X11) | Capital schedule without assurance co-design |
| GATE-LAB-01 | 59.1 | cap | KA | M3: three planted bundle synergies and minimal sets recovered; convention changes attribution, never total (v1.2 E37) | Workbench only |
| GATE-CURRIC-01 | 59.2 | cap | ST | M3: reference passes levels 13–15, BL-6 fails; buy-everything loses on the buy-nothing world; never-measure loses on OR-WST-07 (v1.2 E38) | Levels 1–12 only |
| GATE-ORG-02 | 59.4 | cap | KA | M3: high-BMP input inferior after contamination removal; diversion lowers gas and raises residual or water cost; C, N, P, water, solids close (v1.2 P25) | Static diversion edge |
| GATE-FIRE-01 | 59.5 | cap | KA | M3: detection changes only its mechanism; a low-frequency, high-severity band yields an information or resilience recommendation (v1.2 P26) | Hazard flags only |
| GATE-RIGHTS-01 | 59.8 | cap | KA | M3: standby outlet beats storage outside the shock footprint; common-cause outage zeroes the contract (v1.2 P31) | No contingent rights |
| GATE-PASSPORT-01 | 58.5 | cap | KA | M4: binding limit routes to disposal; treatment makes the spec feasible; mass closes; unevidenced field refused (v1.2 X05) | No passports |
| GATE-CONTAM-01 | 58.6 | cap | KA | M4: elemental closure exact; censored residue interval; eligibility switches at the declared limit; determination refused (v1.2 X06) | No constituent tracking |
| GATE-NET-01 | 59.6 | cap | KA | M4: flagship stream balanced in cash and mass with no duplicated credit; AD outlet constraint changes routing (v1.2 P28) | Per-operation cards |
| GATE-PVF-01 | 59.3 | cap | KA | M4: diversion target cost reconciles with no duplicated credit; frontier points Pareto-checked by re-runs; contract transfers explicit (v1.2 E39) | No public-value frontier |

### 51.5 Dated checkpoints and kill monitors

Dated checkpoints are not milestone exits. They run on their date and record a `GateRecord`.

| Gate | § | Class | Rung | Pass | Fail → |
|---|---|---|---|---|---|
| GATE-WEDGE-01 | 6 | review | AS | M0 + 6 wk: integrated, collection-first and landfill-first scored on four reference decisions within declared error budgets; chosen on decision fidelity, cost and usefulness; superseded verdict recorded (v1.2 R05) | Default: integrated |
| GATE-FIELD-02 (checkpoints 1 and 2) | 32.4 | monitor | SC | Request out by 2027-01-15; first consented sample with real join multiplicities by 2027-04-11; each a dated, signed record (BD-136a) | KILL-WEDGE-DATA at M1 |
| GATE-FIELD-02 (M1 checkpoint) | 32.4 | monitor | SC | `JoinReport` and decision-specific data contract plus a first useful result by M1 (v1.2 R06; BD-136); with no consented sample, KILL-WEDGE-DATA is recorded instead | KILL-WEDGE-DATA at M1 |

Each kill whose trigger no exit gate computes has a monitor (added after review R-B M3):

| Kill | Monitor | Bead | Computes |
|---|---|---|---|
| KILL-WEDGE-SPLIT | `fwaste-gaterun monitor wedge-split` | BD-113 | A signed dual-track trace exists; custody residual route-day ↔ airspace = 0 µg |
| KILL-STREAM-TRUTH | `fwaste-gaterun monitor stream-cost` | BD-107 | Truth-vector CPU ÷ gym runtime ≤ 2 |
| KILL-AIR-LAMBDA | `fwaste-gaterun monitor lambda-flip` | BD-083; BD-146 for twin worlds | Share of special-waste and internalization cards whose λ interval flips the decision ≤ 50% |
| KILL-ACCT-FOLD | `fwaste-gaterun monitor fold-cpu` | BD-150 | Fold CPU ÷ gym CPU ≤ 10% at contractual covenant events; any coarser cadence carries an equivalence proof (v1.2 E32) |
| KILL-MKT-RIVAL | `fwaste-gaterun monitor rival-predict` | BD-125 | Out-of-region fee forecast vs simple baselines; the IQR ratio is reported only (v1.2 E23) |

## 52. Kill criteria and fallbacks

### 52.1 The kill register

A kill is a pre-agreed retreat. It names a trigger that a gate or monitor detects, and a fallback that keeps the
product honest at reduced scope. Kills are never reversed silently. A reversal is a §0.5 change with new evidence.

| Kill | § | Trigger | Fallback |
|---|---|---|---|
| KILL-DATA-EROSION | 36.6 | GATE-DATA-01 missed | Frozen vintages; EIP RY2024 copy as T3; gas calibration via Ontario, ECCC and plumes |
| KILL-WEDGE-DATA | 6 | No consented operator sample by M1 (moved earlier, v1.2 R06) | FL-1 Shadow deferred to M3; real-world claims narrow to synthetic + public |
| KILL-WEDGE-SPLIT | 52.2 | No signed dual-track trace by M1, or custody residual ≠ 0 between route-day and airspace ledgers | The GATE-WEDGE-01 runner-up by decision fidelity (default landfill-first, H-B4-5B), with its unsupported reference decisions disabled explicitly (v1.2 R05) |
| KILL-SUB-ASYNC | 45.3 | GATE-SUB-ADMIT-01 fails at M0 + 4 wk | Bounded std supervisor; asupersync reviewed at M2 |
| KILL-SCOPE-1 | 46.4 | Crate outside the allowlist | Remove, or amend the spine through §0.5 |
| KILL-SCOPE-HAZ | 52.2 | An Operated role appears on a Node site (hazardous, medical, WTE) | Remove the Operated route; role returns to Node |
| KILL-MAT-TSV | 47.7 | Sidecar share > 40% after W02/W04 refused upstream | Catalog → TSV with its own oracles (H-B1-4C) |
| KILL-STREAM-TRUTH | 14.8 | Truth vectors cost > 2× gym runtime | Truth vectors at CohortYear support only |
| KILL-CUST-HOLDOUT | 15.8 | No operator holdout by M3 | Matched pre/post tagged `contrast-only`; uncollected stays `Unrealized` |
| KILL-ROUTE-INSERT | 17.8 | GATE-ROUTE-02 fails | Per-territory offline Oracle insertion tables; widened CA bounds; no point quotes |
| KILL-MRF-PARTITION | 21.5 | T-M1 cannot identify a row at decision tolerance | Slate + bounded ranges; `Indeterminate` with a vendor-trial request |
| KILL-AIR-FILTER | 25.10 | GATE-AIR-02 fails | Survey-ratio NetApparent AUF with interval; flagged estimates |
| KILL-AIR-LAMBDA | 25.10 | λ intervals flip > 50% of special-waste and internalization cards on twin worlds | Scenario-contingent choices, criterion-conditioned recommendations, robust-accept prices where dominant, and a procurement plan; per-cy rationing only as a labelled scenario (v1.2 R09) |
| KILL-LFG-CAL | 26.6 | GATE-LFG-02 fails | Scenario band only; RNG sizing by minimax regret and a staged plant |
| KILL-MKT-RIVAL | 30.7 | The out-of-region predictive test is no better than simple baselines (v1.2 E23) | Sealed exogenous price paths |
| KILL-WALL-TENANT | 30.7 | Counsel rejects multiple tenants in one catchment, or GATE-WALL-03 flags | One tenant per catchment |
| KILL-ACCT-FOLD | 33.4 | Fold > 10% of gym CPU | Incremental statistics at contractual covenant events; a coarser cadence only with an equivalence proof, else the task family leaves scope (v1.2 E32) |
| KILL-TWIN-CAP | 37.6 | GATE-TWIN-01 fails | Catalogue + state one-method sets; GHGRP C − W in sandbox; rankings for publishing states only |
| KILL-GYM-MARK | 42.10 | GATE-GYM-MARK-01 fails | Gym scores only families with a certified error bound; dependent Cell and Airspace tasks disabled explicitly and served as DecisionCards with flips (v1.2 R09) |
| KILL-GYM-HORIZON | 42.10 | GATE-GYM-HORIZON-01 fails | Year-clock T0 only; 4-week Dispatch window |
| KILL-SURF-ERGO | 44.6 | GATE-AGENT-01 ≤ 30/40, or a point on `Indeterminate` | Guided `fwaste ask` templates only |
| KILL-FA-BRIDGE | 49.5 | FA RED at M3, or UA-FA-WM-18 unresolved | Workpaper export as signed CAS bundles for any ledger |

### 52.2 Decisions defined here

- **ADR-KILL-01 (B4). The wedge split kill.**
  - KILL-WEDGE-SPLIT fires when the dual-track wedge (ADJ-27) cannot produce one signed trace from route-day through
    disposal trip, ticket and airspace ledger to receipt by M1, or when the custody residual between the two
    ledgers is non-zero (PM-6).
  - The fallback is the GATE-WEDGE-01 runner-up by decision fidelity, by default landfill-first with collection as
    a sealed arrival process. Reference decisions it cannot preserve are disabled by name (review R05).
- **ADR-KILL-02 (B4; ADJ-25). The hazardous-scope gate and kill.**
  - **GATE-SCOPE-HAZ-01 (≥ M3).** Subtitle C, medical, E&P or WTE may become `Operated` only after:
    - the M2 wedge passed;
    - a named FL-7 decision flips on it;
    - a primary-source obligation pack exists for it.
  - Until then those roles stay `Node` or `Catalogue`.
  - **KILL-SCOPE-HAZ** removes any `Operated` route that appears early (PM-5).
- **ADR-KILL-04 (new; review R09). Degraded behaviour is capability-specific.**
  - Five failure classes get five responses, never one generic "fail closed":

| Failure class | Response | Exit |
|---|---|---|
| Unknown applicability (a rule pack or edition) | Labelled scenarios across every loaded candidate; no compliance or legality claim; never "strictest pack" as a stand-in | 4 |
| Missing evidence | Interval or set answer plus a procurement plan ranked by NetEVSI or the labelled heuristic | 4 |
| Numerical failure | That computation is refused; a fallback method is used only if certified on the same support | 8 |
| Unavailable dependency | Dependent outputs withdrawn through the claim dependency graph; independent outputs stay available | 5 |
| Insufficient statistical power | `Pending`, plus the partial order of what is already separated | 4 |

  - Each kill declares what it preserves, what it withdraws and one positive useful task. **GATE-KILL-01 (M1.5)**
    plants each trigger whose capability exists by M1.5, and checks that dependent claims are withdrawn,
    independent ones remain, the positive task passes and the refusal test passes. Kills of later capabilities
    join the gate at their own milestone.

| Kill | Preserves | Withdraws | Positive task fixture |
|---|---|---|---|
| KILL-DATA-EROSION | Frozen vintages with as-known-at stamps; Ontario, ECCC and plume calibration | Claims needing post-freeze federal series | A 2023 site card answers from its frozen vintage with its as-of |
| KILL-WEDGE-DATA | Sim and public-twin journeys; synthetic Shadow drills | FL-1 Shadow; every real-operator lift claim | J1 Sim season and J4 twin ranking complete |
| KILL-WEDGE-SPLIT | The runner-up architecture's reference decisions | Reference decisions it cannot preserve, disabled by name | The E124 special-waste card still decides |
| KILL-SUB-ASYNC | Pure kernels; a bounded std supervisor with timeouts and reaping | asupersync cancellation and `LabRuntime` determinism claims | A lost-ACK retry still yields exactly one effect |
| KILL-SCOPE-1 | Allowlisted crates and their verbs | The out-of-allowlist crate's verbs | The M0 trace still passes after removal |
| KILL-SCOPE-HAZ | Node and Catalogue facts for hazardous, medical and WTE | Operated simulation of those roles | A Node site still serves as a disposal outlet with its fee |
| KILL-MAT-TSV | Catalog-backed claims with their own oracles | Upstream-parity claims | A moisture-basis query returns the same claim from the catalog |
| KILL-STREAM-TRUTH | Truth vectors at CohortYear | Per-load composition truth | A diversion still changes DOC at cohort support |
| KILL-CUST-HOLDOUT | Contrast-only pre/post; injected-recall drills | Realized lift and causal claims | An assurance finding is listed as `Unrealized` with its evidence |
| KILL-ROUTE-INSERT | Offline Oracle insertion tables; widened CA bounds | Point quotes for marginal stops | An interval quote decides a stop when the interval is one-sided |
| KILL-MRF-PARTITION | Slate with bounded ranges; vendor-trial procurement | Point partition coefficients | A baler-bound ranking reverses when the whole range agrees |
| KILL-AIR-FILTER | Survey-ratio NetApparent AUF with an interval | Filtered AUF and settlement claims | A cell-timing card decides when the interval does |
| KILL-AIR-LAMBDA | λ sets, scenario-contingent choices, procurement plans | Point λ; a per-cy proxy presented as more reliable | A robust-accept price is served where dominance holds |
| KILL-LFG-CAL | Scenario band; minimax-regret RNG sizing; staged plant | Calibrated gas forecasts | A staged-plant decision returns with its regret |
| KILL-MKT-RIVAL | Sealed exogenous price paths | Endogenous rival-response claims | Own-pricing churn decisions run against sealed paths |
| KILL-WALL-TENANT | One tenant per catchment | Multi-tenant pricing in one catchment | A single-tenant pricing journey completes |
| KILL-ACCT-FOLD | Covenants at contractual events | Families whose cadence cannot be proven equivalent, removed by name | The cure-option fixture (GATE-ACCT-02) passes |
| KILL-TWIN-CAP | Catalogue and state one-method sets; publishing-state rankings | National scarcity ranking | An MI ranking runs for publishing states |
| KILL-GYM-MARK | Families with certified error bounds (Dispatch; airspace-independent Cell) | Uncertified Cell and Airspace tasks, disabled by name | A Dispatch season scores and promotes |
| KILL-GYM-HORIZON | Year-clock T0; 4-week Dispatch window | Long-horizon confirmations | A 4-week Dispatch promotion completes |
| KILL-SURF-ERGO | Guided `fwaste ask` templates | Claims of free-form verb discovery | J1 completes through templates |
| KILL-FA-BRIDGE | Signed CAS workpaper bundles | Posted-in-FA claims | A workpaper bundle verifies offline |

- **ADR-KILL-03. Kills compose.** When two kills fire, the narrower fallback governs each shared output. Example:
  KILL-TWIN-CAP + KILL-AIR-LAMBDA leaves twin-world λ cards as `Indeterminate` over one-method sets.

## 53. Pre-mortem and risk register

### 53.1 Pre-mortem (it is M2 and the program failed)

PM-1..8 are from B4. PM-9..16 are new. Each names its detector and its fallback or kill.

| PM | Failure story | Detector | Response |
|---|---|---|---|
| PM-1 | Twin read as estimates, wrong at named sites | Output lacks `QuantitySet` | KILL-TWIN-CAP (L4, L21) |
| PM-2 | Data rot: HH reporting changed or rescinded, LMOP collection lapsed, endpoints gone, history revised, no SWIS history (each risk monitored separately, v1.2 R10) | GATE-DATA-01 missed; sentinels; restore drill (GATE-DATA-05) | KILL-DATA-EROSION; alternate authorized sources (L19) |
| PM-3 | Gym rewards a win through an omitted consequence (burn, hidden-liability exit), or punishes a correct refusal or funded exit (v1.2 E06) | Exploit fixture promoted; positive-baseline fixture fails; useful completion < 50% | KILL-GYM-MARK (L12) |
| PM-4 | Confirmations never finish | Dispatch arm > 60 s on the M0 fixture | KILL-GYM-HORIZON (L8) |
| PM-5 | Scope pulled into hazardous or WTE operations | `Operated` role on a Node site | KILL-SCOPE-HAZ (L1, L16) |
| PM-6 | Route-day and airspace ledgers drift on mass | Custody residual ≠ 0 | KILL-WEDGE-SPLIT (L22) |
| PM-7 | A fresh agent cannot do FL-1 (F5) | Dry run ≤ 30/40 or a point on `Indeterminate` | KILL-SURF-ERGO (L9, L15) |
| PM-8 | Self-verified gates close milestones | `PassSelfVerified` counted | Independent rerun; GATE-VERIFY-02 (L5, L13) |
| PM-9 | λ certificates are degenerate almost everywhere; every special-waste card is `Indeterminate` | Degenerate-flag share > 50% on twin worlds | KILL-AIR-LAMBDA; robust-accept price as product (ADJ-12) |
| PM-10 | Revenue-assurance "recall" from injected leakage reported as real recovery | `InjectedRecall` label missing in an envelope | Wording guard; KILL-CUST-HOLDOUT (X1) |
| PM-11 | Route savings claimed from T0 screens never witnessed | `RemovalStatus::ScreenOnly` counted in the lift ledger | GATE-ROUTE-01, KA-83; lift ledger refuses |
| PM-12 | The wall leaks through a common algorithm across tenants | GATE-WALL-03 correlation flag | KILL-WALL-TENANT; OPEN-WALL-1 |
| PM-13 | `wastedb` becomes a private fork nobody upstream can use | Sidecar share rising; GATE-MAT-02 not submitted | KILL-MAT-TSV; upstream asks re-filed |
| PM-14 | Implementation repeats the aggregates token and agent sprawl (E027) | Beads closed without records; xtask share > 20% | GATE-VERIFY-02; WP swarm budgets (§56.3) |
| PM-15 | The FA bridge never posts, so accounting is a demo | GATE-FA-02 not green at M2 | KILL-FA-BRIDGE; signed workpaper bundles |
| PM-16 | No real operator ever connects (FL-1 Shadow never runs) | GATE-FIELD-02 checkpoints from 2027-01-15 | KILL-WEDGE-DATA at M1; public + synthetic scope |
| PM-17 | The score counts financing as value or adds values at different dates (v1.2 E01/E02) | GATE-GYM-STOCK-01 fixtures; REF-617 | Restate under one `ObjectiveConvention` |
| PM-18 | An adaptive agent overfits reused worlds and is promoted on noise (v1.2 E33) | GATE-GYM-POWER-01 adaptive null search | Fresh sealed blocks (REF-614) |
| PM-19 | The wedge chooser picks the easiest fragment and drops the integrated decision (v1.2 R05) | GATE-WEDGE-01 reference decisions | Disable unsupported tasks by name; re-choose on decision fidelity |
| PM-20 | Fixture counts grow while delivered decisions do not (v1.2 R11) | §56.3 decision-journey metrics | Re-plan around journeys; fixture count is not progress |

### 53.2 Risk register

Likelihood (L) and impact (I) are 1–5 judgments by the lead, re-scored at each milestone. They are not
probabilities.

| Risk | L | I | Detector | Mitigation | Owner |
|---|---|---|---|---|---|
| RISK-01 Algorithmic coordination: one pricing tool used by rivals in a catchment | 2 | 5 | GATE-WALL-02/03 | W1–W10; one tenant per catchment until counsel review; no shared outputs; `competition_law_clearance_claim = false` | owner + counsel |
| RISK-02 Federal data erosion (HH, LMOP): authority, continuation, publication, endpoints and revisions monitored separately (v1.2 R10) | 4 | 4 | Endpoint and semantic sentinels; ICR date; restore drill | GATE-DATA-01 week 1; frozen vintages; state acquisition order (§39.5) | data lane |
| RISK-03 Licence contamination (ODbL obligations, Carbon Mapper, Overture per theme, trade press) | 3 | 4 | Release-level rights lint on every store | `DatasetRights` per release (v1.2 A17); INV-TWIN-5; REF-250 | lead |
| RISK-04 A recommendation applied to a real site causes harm | 2 | 5 | Wording guards; no actuators | Sim-only effects; eight no-claim flags; Shadow is contrast-only | owner |
| RISK-05 Twin read as a factual statement about a named company's site | 3 | 4 | Wording guard 492; point-value refusals | Sets only; contradictions shown; capacity no-claim flag | TWIN lead |
| RISK-06 Tenant confidentiality breach | 2 | 5 | GATE-FIELD-03; GATE-TWIN-08 canaries | Compartments; W10; no Shadow bytes in the twin | lead |
| RISK-07 Personal data in an immutable journal | 2 | 4 | GATE-LABOR-01 schema scan | Driver tokens; cohorts ≥ 5; opaque party ids | lead |
| RISK-08 Upstream churn and pin skew | 4 | 3 | GATE-FSIM-DRIFT-W; stack-use check; qualification expiry (GATE-SUB-QUAL-01) | Exact pins; Worker and Data postures; fallbacks per row | lead |
| RISK-09 Agents game the gym | 4 | 4 | Planted exploits; foil promotions | PX register; quarantine; independent reruns | lead |
| RISK-10 Misspecification families miss reality | 3 | 4 | Real-world forecast lane; GATE-FCST-01 | Prospective scoring; families widened on misses | lead |
| RISK-11 Process ceremony replaces product | 3 | 3 | Bead audit; xtask size report | Evidence-only closures; allowlists; KA matrix | lead |
| RISK-12 Gym compute cost | 3 | 3 | GATE-GYM-HORIZON-01 | Seasons and certified bridges; measured budgets | lead |
| RISK-13 Regulatory and standard change (PFAS, methane rule, RIN/45Z policy, ASU 2026-02) | 4 | 3 | Rule-pack and accounting-pack editions; source sentinels | Misspecification families; `Unknown` applicability with labelled scenarios (ADR-KILL-04) | lead |
| RISK-14 Gym folds read as booked money | 2 | 4 | REF-507; envelope flags | `NotBookedInFA` label; FA receipts as sole authority | ACCT lead |
| RISK-15 Determinism lost across platforms | 2 | 3 | Replay reports | Determinism classes; `LabRuntime`; float profiles | LEDGER lead |
| RISK-16 Key-person dependency on the lead | 3 | 3 | Bus-factor review per milestone | Self-documenting beads; plan as single source | owner |
| RISK-17 Staffing: 68 staff-weeks through M1 in ≈ 26 calendar weeks needs ≈ 2.6 effective lanes before blocking dependencies (v1.2 R04) | 3 | 4 | §56.1 resource-loaded schedule; lane utilization per fortnight | Reserve; M1.5 staging; scope by K.5 rows | owner |
| RISK-18 Supply chain and native-code boundary (v1.2 A23) | 2 | 4 | GATE-SUB-SAFE-01; closure inventory | `forbid(unsafe_code)` in owned crates; reviewed native boundary; dsr release | lead |

## 54. OPEN register

Every OPEN item has an owner, a due milestone and a degraded behaviour (amended after review R09): what the system
still does while the question is open, which outputs it withdraws, and which failure class of ADR-KILL-04
applies. OPEN items are never answered by a convenient assumption, and "strictest pack" is never a stand-in for
unknown applicability.

| OPEN | § | Question | Owner | Due | Degraded behaviour |
|---|---|---|---|---|---|
| OPEN-CLAIM-1 | 8.7 | `Elicited` claims in v1? | lead | M1 | Not allowed |
| OPEN-CORE-1 | 9.7 | Canadian provincial unit conventions | TWIN | M2 | Native units + explicit conversion claim |
| OPEN-GEO-1 | 10.6 | Which OSM-derived outputs are Produced Works vs derivative databases | lead + counsel | M2 | Isolated open-road service; outputs carry attribution and share-alike; commercial use not forbidden (v1.2 A17) |
| OPEN-FCST-1 | 11.4 | External anchor for `IndependentlyWitnessedBefore` | LEDGER | M1 | `LocalSequence` for Sim and backtests; no public prospective claim without an external anchor (v1.2 A08) |
| OPEN-STREAM-1 | 14.9 | Cover and borrow measurement practice | STREAM | M2 | Wide `EstimatedMovement` |
| OPEN-STREAM-2 | 14.9 | In-motion scale tolerance classes by state | STREAM | M1 | In-motion not conservation-grade |
| OPEN-CUST-1 | 15.9 | Clause extraction precision from PDFs | lead | M2 | Structured fields only |
| OPEN-CUST-2 | 15.9 | Fee-litigation accrual | B3/ACCT | M3 | Disclosed contingent claim, no number |
| OPEN-ROUTE-1 | 17.9 | Road network (OSM with ODbL obligations vs TIGER) | lead + TWIN | M1 | TIGER speed tables, truck legality `Unknown`; scenario travel bands; no truck-legal path claim (v1.2 A17) |
| OPEN-ROUTE-2 | 17.9 | Per-territory k and τ source | lead | M2 | Sealed generator; Shadow `Indeterminate` |
| OPEN-FLEET-1 | 18.6 | Attribute attribution rule | lead | M1 | Gas project only |
| OPEN-FLEET-2 | 18.6 | ASL/FEL rental availability and price | owner | M2 | No rental option |
| OPEN-LABOR-1 | 19.6 | HOS scope | lead | M1 | Pack `Unknown`; schedules as labelled scenarios; no legal-feasibility claim (v1.2 P14/R09) |
| OPEN-LABOR-2 | 19.6 | Turnover cost and productivity ramp | operator | M3 | Sealed in Sim; none in Shadow |
| OPEN-LABOR-3 | 19.6 | Multiemployer data | CAP | M3 | Contingent claim, size unknown |
| OPEN-LABOR-4 | 19.6 | Safety/claims/insurance cost share (C012) | lead | before M1 | Safety not in the wedge |
| OPEN-XFER-1 | 20.5 | Trailer limits by state and route | lead | M1 | FHWA gross, axle and bridge-formula pack with the axle layout on record; unloaded state → legality `Unknown`, scenario load plan (v1.2 P14) |
| OPEN-MRF-1 | 21.5 | Partition identifiability (T-M1) | lead | M2 | KILL-MRF-PARTITION fallback |
| OPEN-SCRAP-1 | 22.3 | T4 index licensing | owner | M2 | FWASTE-REF-145 |
| OPEN-ORG-1 | 23.3 | AD/compost physics before M3? | lead | M2 | Economics and custody only |
| OPEN-CND-1 | 23.3 | C&D landfill public-data coverage | TWIN | M2 | `Catalogue` role |
| OPEN-LF-1 | 24.6 | ETLF thresholds | LF | M2 | Flag and hold acceptance |
| OPEN-CELL-1 | 24.6 | ADC approval by state and site | LF | M2 | Soil cover only |
| OPEN-AIR-1 | 25.11 | AUF definitions in operator, SEC and state figures | AIR | M1 | Unknown definition; interval |
| OPEN-AIR-2 | 25.11 | Monuments in Shadow data | AIR | M2 | `ApparentOnly` |
| OPEN-AIR-5 | 25.11 | Discount convention for λ | lead | M1 | **Resolved**: the charter's `ObjectiveConvention`; sweep reported (v1.2 E01) |
| OPEN-LFG-1 | 26.6 | LandGEM m³ conditions; CH4 HHV basis | LFG | M1 | Convert only between declared standard conditions via methane mass; undeclared basis refused (v1.2 P04) |
| OPEN-LFG-2 | 26.6 | Measured k and L0 priors | LFG | M1 | Scenario band only |
| OPEN-LFG-3 | 26.6 | HH continuity | TWIN | M0 | Frozen corpus with as-known-at stamp |
| OPEN-LEACH-1 | 27.4 | PFAS leachate claims | LEACH | M3 | No claim |
| OPEN-LEACH-2 | 27.4 | Leachate hauling/treatment price ($0.08/gal ASSUMED) | lead | M2 | Operator contract or interval |
| OPEN-CLOSE-1 | 28.4 | State post-closure and FA rule variants | lead | M2 | Federal 30 yr labelled as a regulatory assumption; physical tail modelled to its supported length; unloaded variant `Unknown`, assurance scenario-labelled (v1.2 R09) |
| OPEN-OBL-1 | 29.4 | PFAS acceptance and treatment terms | counsel + lead | M3 | No claim; profile + human decision |
| OPEN-OBL-2 | 29.4 | NSPS/EG vs state-plan editions by site | lead | M2 | `ApplicabilityProof` required; else `Unknown`, scenarios against every loaded edition, no compliance statement (v1.2 P14/R09) |
| OPEN-WALL-1 | 30.8 | Common algorithm, multi-tenant, market power | owner + counsel | M2 | W9 on; one tenant per catchment |
| OPEN-WALL-2 | 30.8 | Own cameras capturing rival assets | owner + counsel | M2 | Excluded from every store |
| OPEN-WALL-3 | 30.8 | Counsel review before any multi-tenant pilot | operator's counsel | before pilot | Single tenant only |
| OPEN-MKT-1 | 30.8 | Contract discount below posted | lead | M2 | Posted fee is an observed schedule for its class; no upper bound without a same-bundle rule (v1.2 E17) |
| OPEN-MKT-2 | 39.6 | Origin-cell geography and generation proxy | TWIN | M1 | County subdivisions; wide population-scaled set |
| OPEN-MKT-3 | 39.6 | Rail and barge terminal inventory | TWIN | M2 | Known terminals; paths flagged incomplete |
| OPEN-MKT-4 | 39.6 | County fee schedules and transfer-station inventory | TWIN | M2 | Posted gates for OH and NC only; transfer paths from state lists, flagged incomplete |
| OPEN-MUNI-1 | 31.4 | SPU commodity clause (T-9) | lead | M2 | Model all four allocation forms |
| OPEN-FIELD-1 | 32.4 | Vendor API scopes | owner | M2 | File drops only |
| OPEN-FIELD-2 | 32.4 | Consent, processing and retention terms | owner + counsel | M1 | No tenant data admitted |
| OPEN-ACCT-1 | 33.4 | Covenant definition library | owner | M2 | User-supplied; REF-180 if absent |
| OPEN-TAX-1 | 33.4 | §468 and tax depletion | owner's tax adviser | M3 | Excluded from tax cash; flagged |
| OPEN-CAP-1 | 34.4 | `DealCleanRoom` activation | owner + counsel | M4 | Disabled |
| OPEN-CAP-2 | 34.4 | Base rates for expansion approval (T-8) | lead | M3 | No default p; scenarios only |
| OPEN-TWIN-1 | 36.6 | SWIS remaining-capacity basis | data lane | M0 | Airspace; AUF set [0.40, 0.90] |
| OPEN-TWIN-2 | 36.6 | GHGRP capacity vs expansions | data lane | M0 | `DesignIncludesUnpermittedExpansion` on all |
| OPEN-TWIN-3 | 37.6 | TX bench | data lane | M1 | **Resolved** by the MOR TX bench (C013, C014; n = 54). Kept for the record |
| OPEN-TWIN-4 | 36.6 | Units of `lndfil_surface_containing_wste` | data lane | M0 | Unit unknown; not used |
| OPEN-REMOTE-1 | 38.3 | Second lidar epoch availability (T-3) | data lane | M1 | No DEM member |
| OPEN-REMOTE-2 | 38.3 | EMIT annualization protocol | LFG | M2 | Snapshot only |
| OPEN-CAN-1 | 40.3 | ECCC publication of SOR/2025-279 reports | data lane | M2 | Not a source |
| OPEN-CAN-2 | 40.3 | Provincial capacity sources | data lane | M3 | Catalogue |
| OPEN-GYM-1 | 42.11 | Discount curve of the default `ObjectiveConvention` | lead | M1 | Sealed 4–10% real family; every receipt reported across it (v1.2 E01) |
| OPEN-GYM-2 | 42.11 | Independent miss-roster design | lead | M1 | PX-WST-36 route disabled (REF-608) |
| OPEN-GYM-3 | 42.11 | F2: do certified evaluators block omitted-consequence wins generally? | lead | M2 | KILL-GYM-MARK fallback for every uncertified family (v1.2 E05/E06) |
| OPEN-SCOPE-1 | 52.2 | Subtitle C, medical, E&P, WTE as Operated | owner | M3 | Node/Catalogue (GATE-SCOPE-HAZ-01) |
| OPEN-SURF-1 | 44.6 | `fwaste ask` templates beyond the first six | lead | M2 | Those six only |
| OPEN-MAT-1 | 47.7 | T-FACTS rights (Eleazer, Zekkos, Kjeldsen) | counsel | M1 | Not packed |
| OPEN-MAT-2 | 47.7 | FrankenSim pin skew | Materials lead | M0 | No parity claims |
| OPEN-FA-1 | 49.5 | Which FA commit to pin | owner | M3 | Stub only; nothing posted |

# Part VIII — Milestones, work packages and beads

Part VIII turns Parts I–VII into an order of work.
- Milestones say what must be true and when (§55).
- Work packages group the work by owner and budget (§56).
- The bead table is the dependency graph that implementation agents pick from (§57).

Dates are TARGET. They are re-derived at M0 from measured velocity, under the budget rule of ADJ-27: executable KAs,
seams and staff-weeks, never crate count. A *month* is calendar elapsed time; a *staff-week* is one supervised
implementation lane working one calendar week (review R04).

## 55. Milestones M0–M4 with exit criteria

### 55.1 Calendar (TARGET; planning date 2026-11-30)

| Milestone | Month | Date | Theme |
|---|---|---|---|
| Week 1 | 0 | 2026-12-07 (hard stop 2026-12-31) | Mirror the at-risk federal series |
| M0 | 3 | 2027-02-28 | Spine and truth |
| 2027-01-15 | 1.5 | 2027-01-15 | GATE-FIELD-02 checkpoint: consented-sample request out (WP-18) |
| M0 + 6 wk | 4.5 | 2027-04-11 | GATE-WEDGE-01 chooser (post-exit review); GATE-FIELD-02 first sample |
| M1 | 6 | 2027-05-31 | The wedge: one vertical company in Sim, TX/CA twin, F3; KILL-WEDGE-DATA decided |
| M1.5 | 9 | 2027-08-31 | Checkpoint: the gates moved out of the M1 exit after review (§51.2) |
| M2 | 12 | 2027-11-30 | Company tier in Sim; national twin; Shadow read-only; MCP |
| M3 | 18 | 2028-05-31 | Capital and M&A; cockpit; remote sensing; scope review |
| M4 | 24 | 2028-11-30 | Books: FA bridge at a pin |

### 55.2 What each milestone delivers

**Week 1.**
- A day-1 `wget --warc` capture (BD-000) needs no Rust code. It takes an enumerated list:
  - GHGRP HH/TT 2010–2023, every table with expected row counts;
  - LMOP files and the history archive;
  - the EIP RY2024 copy (T3, isolated), EFOM and RIMOM;
  - SWIS and ECHO snapshots.
- A SHA-256 manifest is anchored externally (a pushed signed tag or an RFC 3161 timestamp). BD-001 imports the
  WARCs into the CAS mirror later, and GATE-DATA-01 is verified from the manifest, never by re-fetching.
- Nothing else is allowed to delay this. EPA states that the current LMOP information-collection approval expires
  on 2026-12-31, and the GHGRP rescission proposal is pending. Neither by itself means the data will vanish, but
  capture now is cheap and a later capture may be impossible to verify (review R10).
- Exit: GATE-DATA-01.

**M0, spine and truth.**
- Ships:
  - seven crates (`fwaste-wire`, `-core`, `-ledger`, `-runtime`, `-sealer`, `-verify`, `-cli`) and `xtask`;
  - the two ingest crates;
  - MVC-0;
  - the TX/CA twin pilot as `QuantitySet`s;
  - `wastedb` W0 packs (the parity gate, GATE-MAT-01, moved to M1);
  - the KA register as executable fixtures;
  - the KA-to-module matrix;
  - one ticket-to-verifier trace;
  - the E124 card in closed form (BD-084a; λ marked uncertified);
  - the v1.2 foundations: decimal-string wire, occurrence and payload identity, the crash protocol and census,
    `fwaste-gaterun`, the dependency qualification matrix, and the registry compiler (GATE-REG-01).
- In parallel from week 1: the operator-data feasibility study (WP-18), with a consent request out by
  2027-01-15.
- An agent can:
  - quote the E124 special-waste load as a robust-accept band from closed-form arithmetic;
  - run bare `fwaste` triage;
  - read `robot-docs`;
  - read a TX or CA twin card as a set;
  - see every refusal teach its next action.
- Nothing runs a business effect yet.
- Exit: every `exit` gate in §51.1. `cap` gates in §51.1 are evaluated and their kills applied.

**M1, the wedge.**
- Ships:
  - `fwaste-stream`, `-collect`, `-disposal` and `-gym`;
  - Analog-Vertical-01 end to end (ticket → route-day → disposal trip → airspace → λ diagnostic → receipt);
  - FL-1 Commercial season and FL-2 special-waste quote in Sim;
  - flight school levels 1–6;
  - the F3 test on regional rankings;
  - one holdout-state adapter (BD-140a, MI or NC); full MVC-1 is M2 (BD-140).
- An agent can:
  - run FL-1 for a Commercial season;
  - quote a special-waste load as a robust-accept band;
  - remove a route-day with a schedule witness;
  - read a catchment scarcity report;
  - take the GATE-AGENT-01 dry run (scored and recorded; a watch, not an exit gate).
- Exit: every `exit` gate in §51.2 marked "Blocks M1". The rest of §51.2 closes at M1.5. GATE-FIELD-02 is a
  standing monitor and GATE-WEDGE-01 a post-exit review of M0; neither is an M1 prerequisite (review R04).
- KILL-WEDGE-DATA is decided at M1: without a consented sample, FL-1 Shadow moves to M3.
- GATE-TWIN-01 is the go/no-go for the national twin. On failure, KILL-TWIN-CAP narrows Part IV before M2 work
  starts.

**M1.5 checkpoint (month 9; new after review).**
- Closes the gates the review moved out of the M1 exit, because M1 carried 52 gates and ≈ 45 staff-weeks in 13
  weeks: LFG-02, XFER-02, GYM-05/06, SEAL-02, FCST-01, WALL-01, TWIN-03, LEACH-01, CLOSE-01, OBL-01, ACCT-02.
- v1.2 adds: GYM-07, AUTH-03, DECIDE-03/04, KILL-01, CONF-01 and oracle members OR-WST-06..08 of GYM-04.
- Held-out releases stay off until GATE-SEAL-02 passes.
- M2 work may start before M1.5 closes. M2 cannot close until it does.

**M2, company tier in Sim and the national twin.**
- Ships:
  - the M2 crate unlocks: twin, market, recover, authz, field, decide, mcp, geo;
  - national twin cards and catchments;
  - MRF partitions, scrap and organics;
  - municipal bids and rate cases;
  - Shadow read-only connectors with compartments;
  - the wall correlation tests;
  - flight school levels 7–12;
  - the FA stub bridge;
  - the `waste-v1/` upstream submission.
- An agent can run FL-1 through FL-5 for a Year, with five seasons and the `LiabilityTail` evaluator, as a company
  under a Charter with desks and mandates.
- First Part IX slices: X01, X03, X10, X12 and `ImpactOfEvidence` (§58, §60.1).
- Exit: every `exit` gate in §51.3. `cap` gates (including GATE-AGENT-01 at exit and every Part IX gate) are
  evaluated and their kills or withheld capabilities announced.

**M3, capital, cockpit and scope.**
- Ships:
  - capital programs, M&A and remedies;
  - the read-only TUI;
  - remote-sensing members;
  - FL-6 portfolio runs.
- Decisions taken at M3:
  - the GATE-SCOPE-HAZ-01 review;
  - the KILL-CUST-HOLDOUT deadline;
  - the FA pin decision (OPEN-FA-1).
- First Part IX slices: X02, X04, X07, X08, X09, X11, E37, E38, P25, P26, P29, P31.
- Exit: GATE-CAP-01, GATE-CAP-02, plus every M3-due OPEN item resolved or given a new degraded behaviour.

**M4, books.**
- Ships:
  - `fwaste-fa-bridge` and `fwaste-acctpack`;
  - KAT-W1/W2/W3 posted through a pinned `fa`;
  - a five-season company run whose workpapers post.
- First Part IX slices: X05, X06, E39, P28.
- Exit: GATE-FA-01, or KILL-FA-BRIDGE with signed workpaper bundles.

### 55.3 Milestone rules

- Gate classes follow ADR-VER-08 (review R04).
- A gate's milestone is a deadline, not a start date (added in bead review). When a bead scheduled for an earlier
  milestone depends on the bead that closes a gate, that gate must pass by the earlier milestone. BD-005
  (GATE-DATA-03) passes by M0, and BD-087 (GATE-CLOSE-01) and BD-122 (GATE-WALL-01) pass by M1, because M0 and M1
  beads depend on them.
- A milestone closes only when every `exit` gate has a `GateRecord` from an independent `fwaste-gaterun` rerun
  (ADR-VER-02).
- A `cap` gate that fails closes the milestone under its kill's fallback or withholds its capability, with the
  preserved and withdrawn outputs of ADR-KILL-04. That narrowing is announced in the milestone record.
- An `exit` gate that fails holds the milestone. The lead either fixes the failure or changes the plan through
  §0.5.
- A `review` or `monitor` entry is never a prerequisite of the milestone it is measured from. The registry compiler
  refuses such a dependency (FWASTE-REF-540).
- Every OPEN item due at a milestone is resolved, or given a new due date, a reason and a capability-specific
  degraded behaviour (ADR-KILL-04), before close.

## 56. Work packages

### 56.1 The packages

Staff-weeks are TARGET estimates for one human-supervised implementation lane. They are re-estimated at M0 from
measured velocity on delivered decision journeys and gate closures (§56.3), not from KA-row counts alone.

| WP | Title | Sections | Crates / modules | Milestones | Beads | Staff-wk |
|---|---|---|---|---|---|---|
| WP-01 | Spine: wire, core, ledger, runtime | §8–§13, §45 | `fwaste-wire`, `-core`, `-ledger`, `-runtime` | M0 | BD-008, BD-009, BD-010..018, BD-010a | 8 |
| WP-02 | Sealer, verifier, KA register | §13, §42.6, §50 | `fwaste-sealer`, `-verify` | M0 | BD-007, BD-020..029, BD-084a, BD-155 | 8 |
| WP-03 | Agent surface | §44 | `fwaste-cli`, `-mcp` (M2) | M0–M2 | BD-030..036, BD-035b | 4 + 2 |
| WP-04 | Mirror and ingest | §36, §48 | `fwaste-mirror`, `fwaste-ingest` | Week 1–M0 | BD-000..006, BD-006b | 5 |
| WP-05 | Twin cards TX/CA and F3 | §37, §39.4 | `fwaste-ingest::compile` | M0–M1 | BD-040..047, BD-045b, BD-140a | 3 + 3 |
| WP-06 | Stream and custody | §14 | `fwaste-stream` | M1 | BD-060..064 | 4 |
| WP-07 | Collection: accounts to labour | §15–§19 | `fwaste-collect` | M1 | BD-070..077, BD-095 | 8 |
| WP-08 | Disposal: cells to obligations | §24–§29 | `fwaste-disposal` | M1–M2 | BD-080..088, BD-082b, BD-083b, BD-085b, BD-086b, BD-087b, BD-087c, BD-112b | 9 + 1 |
| WP-09 | Transfer, MRF, scrap, organics | §20–§23 | `fwaste-disposal::{transfer,mrf,scrap}` → `fwaste-recover` | M1–M2 | BD-090..094 | 3 + 3 |
| WP-10 | Gym | §42 | `fwaste-gym` | M1–M2 | BD-019, BD-099..114, BD-099b, BD-102b, BD-103b, BD-109b, BD-111b, BD-119, BD-119b, BD-149 | 17 + 5 |
| WP-11 | Agency and decisions | §35, §43 | `fwaste-core::authz` → `fwaste-authz`, `fwaste-decide` | M1–M2 | BD-115..118, BD-115b, BD-116b | 5 + 2 |
| WP-12 | Markets, wall, municipal | §30, §31, §39 | `fwaste-gym::market` → `fwaste-market` | M1–M2 | BD-120..128, BD-127b | 3 + 5 |
| WP-13 | FrankenSim and `wastedb` | §47 | `fwaste-stream::wastedb`; oracle closure | M0–M2 | BD-050..055 | 2 + 1 + 2 |
| WP-14 | Field connectors and Shadow | §32 | `fwaste-ingest::field` → `fwaste-field` | M1–M3 | BD-135, BD-137, BD-138 | 2 + 3 |
| WP-15 | National twin, Canada, remote | §36–§41 | `fwaste-twin`, `-geo`, `-remote` | M1–M3 (BD-146 at M1) | BD-040b, BD-140..148 | 2 + 5 + 2 |
| WP-16 | Capital and cockpit | §34, §44.3 | `fwaste-capital`, `fwaste-tui` | M3 | BD-160..162 | 6 |
| WP-17 | Accounting fold and FA bridge | §33, §49 | `fwaste-disposal`/`-gym` fold → `fwaste-fa-bridge`, `-acctpack` | M1–M4 | BD-150..153, BD-150b, BD-150c, BD-151b | 2 + 1 + 6 |
| WP-18 | Operator-data feasibility: consent, consented sample, `JoinReport`, data contract (review R06) | §32 | owner work + `fwaste-ingest::field` | Week 1–M1 | BD-136a, BD-136 | 1 + 1 |
| WP-19 | Part IX first slices (X01–X12, E37–E39, P25–P31, A24) | §58–§60 | per slice | M2–M4 | BD-170..188 | 6 + 8 + 4 |

"a + b (+ c)" means staff-weeks in successive milestones, as allocated in §56.1a.

### 56.1a Resource-loaded schedule (rewritten in v1.2 after review R04)

Rev 1.1 listed WP rows summing to 113 staff-weeks (107 before WP-10 was re-estimated) against milestone subtotals
summing to 129 (23 + 51 + 35 + 14 + 6). The difference was unallocated. Here every WP week is allocated once, the
v1.2 additions are explicit, and integration and review reserve is its own row.

| WP | M0 | M1–M1.5 | M2 | M3 | M4 | Total | v1.2 change |
|---|---|---|---|---|---|---|---|
| WP-01 | 8 | – | – | – | – | 8 | +2: crash protocol, census, decimal wire, qualification matrix, unsafe policy |
| WP-02 | 6 | 2 | – | – | – | 8 | +4: `fwaste-gaterun`, registry compiler, review bundle, conformance pack |
| WP-03 | 4 | – | 2 | – | – | 6 | – |
| WP-04 | 5 | – | – | – | – | 5 | +1: fetch status, semantic sentinels, restore drill |
| WP-05 | 3 | 3 | – | – | – | 6 | – |
| WP-06 | – | 4 | – | – | – | 4 | – |
| WP-07 | – | 8 | – | – | – | 8 | – |
| WP-08 | – | 9 | 1 | – | – | 10 | +2: `ShadowPriceVector`, liability quantities, incident path |
| WP-09 | – | 3 | 3 | – | – | 6 | – |
| WP-10 | – | 17 | 5 | – | – | 22 | +4: `ObjectiveConvention`, oracle family, fresh blocks, information budget |
| WP-11 | – | 5 | 2 | – | – | 7 | +2: decision criteria, net EVSI, state sufficiency, recovery admission |
| WP-12 | – | 3 | 5 | – | – | 8 | +1: posted schedules, municipal objective classes |
| WP-13 | 2 | 1 | 2 | – | – | 5 | +1: `WasteMaterialBundle`, composition closure |
| WP-14 | – | 2 | 3 | – | – | 5 | – (the feasibility study moved to WP-18) |
| WP-15 | – | 2 | 5 | 2 | – | 9 | +1: identity relations, release-level rights |
| WP-16 | – | – | – | 6 | – | 6 | – |
| WP-17 | – | 2 | 1 | – | 6 | 9 | +1: Topic 818 and GASB packs, accounting change classes |
| WP-18 | 1 | 1 | – | – | – | 2 | new (review R06) |
| WP-19 | – | – | 6 | 8 | 4 | 18 | new (Part IX first slices) |
| **Allocated** | **29** | **62** | **35** | **16** | **10** | **152** | 113 in rev 1.1 + 39 |
| Integration and review reserve (≈ 15%) | 4 | 9 | 5 | 2 | 2 | 22 | Previously implicit |
| **Total** | **33** | **71** | **40** | **18** | **12** | **174** | |

**Staffing implication (TARGET, not proof of feasibility).**
- Week 1 to M0 is 12 calendar weeks: 33 ÷ 12 ≈ 2.75 effective lanes.
- M0 to M1.5 is 26 calendar weeks: 71 ÷ 26 ≈ 2.7 lanes. M2 work may start at M1, so M0 to M2 (39 weeks) carries
  111 ÷ 39 ≈ 2.85 lanes.
- M2 to M4 is 52 weeks: 30 ÷ 52 ≈ 0.6 lanes.
- The plan therefore needs about three effective implementation lanes through M2, before allowing for blocking
  dependencies, and about one after. RISK-17 tracks it. If only two lanes exist, M1 and M2 slip in proportion,
  or scope narrows by K.5 rows through §0.5; neither happens silently.

The generated estimates divide each package total across its original tasks. A task can be funded
before its gate falls due. Summing those estimates by due date does not reproduce these columns.
Use the table for staffing, charge the §57.21 rows only to the reserve, and reconcile actual dated
effort at the §56.3 review. Distinguish waiting on authorization or an independent runner from time
spent implementing. Do not infer a finish date from the tracker alone.

### 56.2 Critical paths

1. **Data path.** BD-000 (week 1) → BD-001 → BD-002 → BD-040 → BD-041 → BD-042 → BD-043 → BD-120 → BD-047
   meets BD-227 → BD-228 and the dated BD-140a holdout at BD-047. GATE-TWIN-01 is a cap evaluated at
   M1. Record failure and its applicable fallback. Any slip in BD-000 costs data that cannot be recovered.
2. **Decision path.** BD-012 → BD-060 → BD-080 → BD-081 → BD-083 → BD-084 (GATE-DECIDE-01). This is the E124
   card: the first decision an agent can make that is worth money. Its closed-form arm ships at M0
   (BD-013 → BD-027 → BD-084a), so that decision does not wait for λ.
3. **Gym path.** BD-015 → BD-020 → BD-100 → BD-101 → BD-102 → BD-103 → BD-105 (GATE-GYM-03). Without it no policy
   can be promoted.
4. **Surface path.** BD-030 → BD-032 → BD-035 (GATE-AGENT-01 dry run). This is F5, the test that the whole system
   is agent-legible.
5. **Objective path (v1.2).** BD-012 → BD-119 → BD-103 → BD-106 (GATE-GYM-MARK-01). The exact-oracle family comes
   before any continuation evaluator is trusted, following the review's revision order: one coupled decision
   with an exact oracle first.
6. **Operator-data path (v1.2).** BD-136a (week 1; consent request by 2027-01-15) → BD-136 (`JoinReport` and data
   contract by M1). It runs in parallel and depends on no simulator work (review R06).

### 56.3 Swarm and token budget (lesson E027)

The user constraint stands for implementation as for planning: no swarms of dozens of agents.
- **Per WP:** at most 2 concurrent implementation agents and 1 reviewer.
- **Per milestone:** one fresh-eyes review by a different model family, run on the milestone diff and gate records.
  It is not run on the whole tree.
- **Planning-space reviews** (beads polish rounds) are capped at 4 per milestone. Stop when a round produces only
  marginal changes.
- **Primary progress indicators (amended after review R11).** The milestone record leads with:
  - complete decision journeys delivered end to end (J1–J5 and the Part IX journeys), each with its `GateRecord`s;
  - reduction in decision error on independent fixtures (regret against the exact-oracle family and KA sets);
  - coverage of important operator decisions (the four GATE-WEDGE-01 reference decisions first);
  - unresolved high-consequence assumptions, with the decisions they control;
  - prospective evidence of usefulness (registered forecasts, operator holdouts).
  Fixtures are weighted by complexity and independence (a distinct mechanism or boundary), never by row count:
  splitting one arithmetic example into ten rows earns nothing; a demonstrated route-airspace interaction does.
- **Effort tracking (secondary).** Each WP records agent-hours and tokens beside the closures it planned (gates,
  KA rows and beads). The milestone record reports actual against planned closures per million tokens, per WP.
  - A WP below half its *own* planned rate is paused for diagnosis before more agents are added. Rev 1 compared
    KA rows across WPs, which would have paused the KA-sparse WP-03 and WP-04.
  - The first response to a stalled WP is a narrower bead, never a bigger swarm.
- **Closures** follow ADR-VER-05. A closure without a record is reopened (GATE-VERIFY-02).
- **Runner.** Build, test, gate and release jobs run on dsr (Doodlestein Self-Releaser) through `fwaste-gaterun`.
  GitHub Actions is not used (ADR-SUB-07).

## 57. Bead table

### 57.1 Conventions

- Columns: `| Bead | Title | Depends on | Done when |`.
- "Done when" specifies the checks for closure. Include the registered command for a dated, signed record
  where ADR-VER-05 calls for one. Keep the bootstrap exception and its rerun obligation explicit.
- The table is a DAG. The planned `xtask check-beads` must verify acyclicity and that every bead has a
  consumer or a gate. The current generation and graph checks are listed in the README.
- Conversion to `br` copies each row with its section text, so a bead stands alone without this document. That
  conversion is the first post-plan step (§0.4).
- Idea-wizard items IW-01..15 appear as beads tagged `(IW-nn)`. Beads added in v1.2 from the external deep review
  are tagged `(v1.2 <review id>)`.
- The current compiler reads this table from the plan. Generating it from `registries/beads.toml` is
  planned under §60.3.

### 57.2 Week 1 and M0

| Bead | Title | Depends on | Done when |
|---|---|---|---|
| BD-000 | Day-1 `wget --warc` of the enumerated list (HH/TT tables with row counts, LMOP + history, EIP RY2024, EFOM, RIMOM, SWIS, ECHO); SHA-256 manifest anchored externally (signed tag or RFC 3161) | — | GATE-DATA-01: manifest complete, timestamps ≤ 2026-12-31 |
| BD-001 | Mirror binary: CAS snapshot writer (URL, headers, SHA-256, tier, parser, `valid_from`/`known_from`) | BD-000 | BD-000 WARCs import into the CAS; one source re-reads byte-identically (§57.7) |
| BD-002 | Federal at-risk mirror run: GHGRP HH/TT 2010–2023, `pub_dim_facility`, LMOP + history, ECHO, SWIS weekly | BD-001 | Mirror run lands in the CAS and repeats weekly; the BD-000 manifest remains the GATE-DATA-01 record |
| BD-003 | `DatasetRights` per release and use + rights lint over every store (v1.2 A17) | BD-001 | REF-250 and REF-252 refusal tests pass; GATE-TWIN-09 rights (M0 arm) |
| BD-004 | Endpoint and semantic sentinels; typed fetch status; quarantine (IW-15; v1.2 A18) | BD-001 | Planted schema drift quarantined with REF-254; a transport failure is never read as absence (REF-256) |
| BD-005 | Dialect rules with fixtures (SWIS UTF-16LE, NPRI cp1252, BC longitude, GA placeholders, closure years, IN truncation, GHGRP duplicate rows) | BD-001 | GATE-DATA-03 |
| BD-006 | Restore drill and payload expiry (v1.2 R10/A15) | BD-001, BD-004 | GATE-DATA-05 (M0) |
| BD-006b | Semantic drift fixtures (v1.2 A18; split from BD-006 in bead review) | BD-001, BD-004 | GATE-DATA-04 (M1) |
| BD-007 | Review bundle: claim ledger, hashes, acquisition instructions, parser versions, join records, commands, expected outputs, correction history (v1.2 R01) | BD-024, BD-043 | GATE-REPRO-01 (M1) |
| BD-008 | Registry compiler: `registries/*.toml`, generated tables, `fwaste-verify plan check` (v1.2 R03) | BD-010, BD-021 | GATE-REG-01 including coverage of closure evidence (§57.8) |
| BD-009 | Dependency qualification matrix in `franken-stack.lock`; `forbid(unsafe_code)` and native-boundary inventory; dsr job registration (v1.2 A21/A23) | BD-010, BD-017 | GATE-SUB-QUAL-01, GATE-SUB-SAFE-01 |
| BD-010 | `xtask` allowlists by milestone (crates, verbs, dependencies) | — | GATE-SCOPE-01 check runs on the dsr-registered runner |
| BD-010a | Project `AGENTS.md` and `README.md` for implementation agents: build, fmt, clippy and test commands; `br`/`bv` workflow; e2e log schema; process-signal rule (added in bead polishing) | BD-010 | `xtask check-agents-md`: every command the files name runs green on a clean checkout with its stated prerequisites and expected exit (§57.71) |
| BD-011 | `fwaste-wire`: `FMT-ENV-1` envelope; decimal-string exact values; `NoClaimFlags` with a hand-written `false` serializer (v1.2 A02/A03) | BD-010 | Compile-fail test for setting a flag true; golden `false` literals; `true`/`null` rejected |
| BD-012 | `fwaste-core`: ids, `Qty` bases, `CustodyMass` µg with input-resolution quanta, `WasteTime`, `Money(i128)`, `PvMoney`, `ObjectiveConvention` (v1.2 A01/E01) | BD-011 | GATE-CORE-01 |
| BD-013 | Claim model: evidence classes, orthogonal knowledge status, set semantics and fusion rules, observation lineage, verification level (v1.2 A04–A06, R01) | BD-012 | GATE-CLAIM-01 |
| BD-014 | Refusal registry, exit codes, wording guards 490–497 | BD-012, BD-030 | GATE-CORE-02, GATE-CORE-03 including executable recovery (§57.9) |
| BD-015 | `fwaste-ledger`: CAS, journal, occurrence and payload identity, crash protocol, census, semantic manifests, retention (v1.2 A09–A13, A15) | BD-012 | GATE-LEDGER-01 |
| BD-016 | Forecast registry (register before resolve) + time witness | BD-015 | Planted late registration refused; OPEN-FCST-1 default in force. Both readers use the same eligible pairs at the same cut (§57.69) |
| BD-017 | `fwaste-runtime`: sole asupersync owner; subprocess supervision; `xtask check-stack-use` | BD-015 | GATE-SUB-ADMIT-01, GATE-SUB-STABLE-01 |
| BD-018 | Bitemporal as-known-at reads across stores | BD-015, BD-001 | GATE-DATA-02 harness passes on the M0 fixture |
| BD-020 | `fwaste-sealer`: own package, binary and OS user; seeds, truth, mark tables | BD-015 | GATE-SEAL-01 |
| BD-021 | `fwaste-verify` (std-only, offline): receipts, proofs, runner attestations, `GateRecord` checks (v1.2 A14) | BD-015 | GATE-VERIFY-01 (verifier arm) |
| BD-028 | `fwaste-gaterun`: registered commands only, clean checkouts, authenticated `GateRecord`s, KA runner, e2e and monitors; registered in dsr (v1.2 A14) | BD-021, BD-010 | GATE-VERIFY-01 (runner arm) including checkout and input binding (§57.10) |
| BD-029 | Conformance packs: units, claims, bitemporal, completeness, authority, admission, idempotence, uncertainty loss (v1.2 A25) | BD-012, BD-015, BD-018, BD-028 | GATE-CONF-01 (M1.5) |
| BD-022 | Bead-closure audit; `PassSelfVerified` handling | BD-021, BD-014 | GATE-VERIFY-02 including complete sets of records and fallback decisions (§57.11) |
| BD-023 | e2e harness and log schema (`tests/e2e/`) | BD-028, BD-030 | GATE-VERIFY-03 including the real trace log (§57.16) |
| BD-024 | KA register (Appendix K) as executable fixtures with revisions | BD-028 | KA-01/02/03, 60–66, 76 and 92 run; REF-538 test (§57.12) |
| BD-025 | KA-to-module matrix + ticket-to-verifier trace | BD-024, BD-027 | GATE-SCOPE-02 including a complete assignment at M0 (§57.72) |
| BD-027 | Thin trace fixture: ticket → airspace debit → λ diagnostic → E124 card → receipt (replaced by M1 modules) | BD-012, BD-015, BD-021 | Trace replays and `fwaste-verify` re-checks its receipt and step log (§57.16) |
| BD-084a | E124 card in closed form (KA-60..62, rev 2 set), λ marked uncertified, profile as an input file | BD-013, BD-027, BD-030, BD-024, BD-238 | GATE-DECIDE-01 closed form (M0 arm) |
| BD-026 | Wedge chooser record: three architectures scored on four reference decisions; superseded verdict recorded (v1.2 R05) | BD-025 | GATE-WEDGE-01 decision recorded at M0 + 6 wk (§57.71) |
| BD-030 | `registries/verbs.toml` → generated CLI, schemas, `robot-docs` | BD-011, BD-012 | GATE-SURF-01 schema and parse arms |
| BD-031 | Bare `fwaste` triage + `fwaste doctor` | BD-030, BD-024 | GATE-SURF-01 triage and refusal-KA arms (triage ≤ 1 s on the M0 fixture) and dispatch census (§57.13) |
| BD-032 | `robot-docs`: tour, nouns, units, refusals, study | BD-030 | Every noun in §44.4 documented with units and verbs |
| BD-033 | Authz: action classes, worlds, mandates | BD-030, BD-015 | GATE-AUTH-01 |
| BD-040 | Identity spine: Site/Unit/RegRecord/LegalEntity/Event/Node; grades A/B/C/U | BD-002, BD-003, BD-005, BD-012, BD-013 | GATE-TWIN-02 on the mirrored cohort (§57.14) |
| BD-040b | Identity relations, geometry claims and candidate-independent identity evidence (v1.2 A16) | BD-040, BD-003 | GATE-TWIN-09 (M1) |
| BD-041 | Cumulative W(t) = hist ∪ annual with duplicate quarantine | BD-040, BD-014 | GATE-TWIN-07; KA-63 and site residuals (§57.15) |
| BD-042 | QuantitySet compiler: members, intersections, contradictions, envelope staleness | BD-041 | KA-64/64b/64c/65 exact |
| BD-043 | TX (AS-187) and CA (SWIS, RDRS) adapters; MVC-0 cards | BD-042, BD-005, BD-018, BD-030, BD-046 | KA-92 and KA-76 reproduce and an agent can read both cards using site.search, site.show, owner.show and set.show (§57.17) |
| BD-046 | Owner alias table with dated edges | BD-040 | C024 share reproduced on CA A/B sites with traceable edges (§57.14) |
| BD-050 | `wastedb` W0 packs (composition, bulk densities, paper/OCC, ferrous, PPI links) + sidecar | BD-012 | W0 packs build digest-equal twice; 6/6 negatives; sidecar ≤ 40% |
| BD-051 | FrankenSim pin + `matdb-pack` parity on the verification runner | BD-050, BD-055 | GATE-MAT-01 (M1) incl. bundle mutations; GATE-FSIM-DRIFT-W first pass; OPEN-MAT-2 closed, or its fail-closed default (no parity claims) recorded |
| BD-052 | W1 packs: LFG authority sets, species, FOD | BD-050, BD-080 | GATE-LFG-01 |
| BD-055 | `WasteMaterialBundle` binding; W0 composition with Other 2.9% and no renormalization (v1.2 A22/P09) | BD-050, BD-061 | GATE-MAT-03 (M1); REF-513 test |
| BD-152 | UA-FA-WM-01..18 filed as one suite ask set | — | Filed with cross-references to FD-FA-nn and UA-FA-n (§57.71) |
| BD-136a | Operator-data feasibility (WP-18; owner work): consent request out by 2027-01-15; consented sample with real join multiplicities by 2027-04-11 (v1.2 R06) | — | GATE-FIELD-02 checkpoints 1 and 2 recorded (§57.19, §57.71) |

- **The CLI before the refusal gates (amended in implementation, 2026-12-01).** The generated CLI (BD-030) no
  longer waits for the refusal registry (BD-014) to close; it needs only the registry and its code table, which
  exist before that bead closes. Three of BD-014's closing arms need the generated CLI:
  - GATE-CORE-02's "every `cmd` action runs in a test";
  - GATE-CORE-02's "every registered verb has ≥ 1 refusal KA";
  - GATE-CORE-03's golden `false` literals through the CLI.

  The blocking graph now records BD-030 as a prerequisite of BD-014. BD-030 depends only on BD-011 and
  BD-012. Keep the reverse dependency out of the graph so the CLI can be built before testing recovery.

### 57.3 M1

| Bead | Title | Depends on | Done when |
|---|---|---|---|
| BD-044 | Contradiction work queue (IW-05) | BD-043 | GATE-TWIN-06 |
| BD-045 | Forecast tape: top-100 sets registered with an external timestamp | BD-043, BD-016, BD-140a | GATE-TWIN-03 registration (M1.5), timestamped before the first TX or MI release after M0 |
| BD-045b | Forecast tape: registered top-100 sets scored (split from BD-045 in bead review) | BD-045 | GATE-TWIN-03 scoring (M2), under its own record |
| BD-047 | F3 test: predeclared markets, holdout state, regional ranking | BD-043, BD-120, BD-140a, BD-228 | GATE-TWIN-01 |
| BD-060 | Parcels, custody movements, scale tickets, placements | BD-012, BD-015 | GATE-STREAM-01 on the M1 types including per-day and per-year checks (§57.20) |
| BD-061 | TransformationAccount: wet and carbon budgets | BD-060, BD-050, BD-024 | GATE-STREAM-03 |
| BD-062 | Truth composition vectors and DOC | BD-061 | GATE-STREAM-02 |
| BD-063 | Special-waste profiles and acceptance refusals | BD-060 | Acceptance refusals tested; `waste_acceptance_determination` stays false |
| BD-064 | Ticket-month quickstart (IW-04) | BD-060, BD-024 | GATE-STREAM-04 through the ticket reader (§57.20) |
| BD-070 | Accounts, service agreements, executable clauses (IW-08) | BD-060, BD-024 | KA-35; GATE-CUST-02 |
| BD-071 | Revenue-assurance funnel + lift ledger (IW-01) | BD-070, BD-024, BD-014 | GATE-CUST-01, GATE-CUST-03 |
| BD-072 | Containers and service design | BD-070 | KA-24 exact |
| BD-073 | Route-days: T0 screen, T1 schedule witness, insertion | BD-072, BD-024, BD-239 | GATE-ROUTE-01, GATE-ROUTE-02 including the independent dump boundary (§57.65) |
| BD-074 | Route kernel cost and boundary timing | BD-073 | GATE-ROUTE-03, GATE-ROUTE-04 |
| BD-075 | Fleet: reliability, common shock, replacement EAC | BD-073, BD-024 | GATE-FLEET-01, GATE-FLEET-02 |
| BD-076 | Labour: driver tokens, qualifications, HOS pack | BD-073, BD-024 | GATE-LABOR-01, GATE-LABOR-02 |
| BD-077 | Pricing against `B-LDC`/`B-CUR`; churn | BD-071, BD-123, BD-024 | GATE-PRICE-01 |
| BD-080 | Landfill, cells, working face, cover; bucket ledger | BD-060, BD-024 | GATE-CELL-01 |
| BD-081 | Airspace ledger: envelope, settlement accounts, typed AUF | BD-080 | GATE-AIR-03 |
| BD-082 | AUF filter (TS-4) | BD-081, BD-024 | GATE-AIR-01 |
| BD-083 | `ShadowPriceVector` with rational dual certificate, one-sided sensitivities, HiGHS oracle (v1.2 E09/E10) | BD-081, BD-024 | GATE-AIR-05 (rev 2 KAs), GATE-AIR-06 |
| BD-083b | Marginal, finite-change and continuation values; piecewise capacity value; AUF representations (v1.2 E04/P05) | BD-083, BD-082, BD-014 | GATE-AIR-07 |
| BD-084 | E124 DecisionCard and `fwaste quote special` (IW-09) | BD-083, BD-083b, BD-033, BD-063, BD-030, BD-084a, BD-024, BD-071 | GATE-DECIDE-01 λ-certified (M1 arm), checked against the actual finite change |
| BD-085 | LFG: FOD bands, collection claims, RNG attributes, VOI with delay | BD-052, BD-080, BD-041, BD-024 | GATE-LFG-02, GATE-LFG-03 |
| BD-086 | Leachate water balance | BD-080, BD-024 | GATE-LEACH-01 |
| BD-087 | Closure, post-closure, `LiabilityTail` | BD-081, BD-024 | GATE-CLOSE-01 including KA-12 and KA-13 at M1 for the leachate effect of capping |
| BD-088 | Obligations calendar and incident processes | BD-080 | GATE-OBL-01 |
| BD-090 | Transfer stations: trailer loads, fluid queue vs DES | BD-073, BD-080, BD-024 | GATE-XFER-01, GATE-XFER-02 |
| BD-091 | MRF slate, bottleneck, mass balance | BD-061, BD-024 | GATE-MRF-01 |
| BD-099 | `verbplan-v1` interpreter (ADR-GYM-18) | BD-030, BD-100 | BL-1a, BL-2, BL-7 and PX-WST-30 replay bitwise on 2 worlds; REF-601 test |
| BD-100 | Event kernel, seven clocks, `KernelCtl` | BD-015, BD-020 | Bitwise replay of a seeded kernel run |
| BD-101 | Analog-Vertical-01 world | BD-100, BD-064, BD-073, BD-081 | B-CUR runs one Commercial season; route-day ↔ airspace residual 0 µg; bitwise replay |
| BD-102 | Seasons, state-conditioned bridges with economic error bounds, full-event oracle (v1.2 E14) | BD-101 | Seasons and bridges replay bitwise; the full-event oracle runs on the 2-yr Cell and 13-wk Dispatch fixtures |
| BD-102b | Absorbing endpoints by level; post-landfill continuation (v1.2 E15) | BD-102, BD-087 | GATE-GYM-07 (M1.5) |
| BD-119 | Exact-oracle family OR-WST-01..05 (v1.2 E08) | BD-100, BD-020 | OR-WST-01..05 exact (M1) including the opening and horizon cuts (§57.70) |
| BD-119b | Exact oracles OR-WST-06..08 (v1.2 E08; split from BD-119 in bead review) | BD-119 | OR-WST-06..08 exact (M1.5) including immediate payments (§57.70) |
| BD-103 | Score under `ObjectiveConvention`; joint continuation; value-error certification (v1.2 E01–E05) | BD-102, BD-087, BD-099, BD-104, BD-119 | GATE-GYM-04 on OR-WST-01..05 (M1); GATE-GYM-STOCK-01 including the charter boundary (§57.70) |
| BD-103b | Arrival-tape coupling and bridge validation against the full-event oracle (split from BD-103 in bead review) | BD-103, BD-111, BD-119b | GATE-GYM-04 on OR-WST-06..08 (M1.5); GATE-GYM-05; GATE-GYM-06 including timed recourse (§57.70) |
| BD-104 | Baseline slate BL-1a..BL-7 with positive-baseline fixtures (v1.2 E06) | BD-101, BD-099 | Refuse-all, accept-all and funded closure each correctly best on one fixture; renaming invariant |
| BD-105 | Planted exploits PX-WST-01..40 and 46..50 with positive controls | BD-103, BD-070, BD-071, BD-075, BD-076, BD-085, BD-091, BD-122 | GATE-GYM-03 |
| BD-106 | Power from paired-difference variance; fresh blocks or reusable holdout; non-resettable α (v1.2 E33) | BD-103, BD-104 | GATE-GYM-POWER-01, GATE-GYM-MARK-01 |
| BD-107 | Season budgets from measured kernel cost | BD-102, BD-074, BD-103 | GATE-GYM-HORIZON-01 |
| BD-108 | Leakage control: threat model, per-world information budget, release coarsening (v1.2 E35) | BD-020, BD-103 | GATE-SEAL-02 |
| BD-109 | Flight school levels 1–6 (IW-03) | BD-104, BD-032, BD-075, BD-084, BD-090 | The reference policy passes each level and BL-6 fails it, with KA anchors |
| BD-110 | Policy diff (IW-07) | BD-103 | INV-GYM-3: decomposition sums exactly |
| BD-111 | Misspecification families sealed; attribute tapes stubbed (IW-11) | BD-101 | Families sealed; GATE-GYM-05 uses them |
| BD-113 | Journey J1 end to end | BD-034, BD-071, BD-074, BD-075, BD-076, BD-077, BD-083, BD-090, BD-091, BD-103, BD-106, BD-110, BD-117, BD-124, BD-149 | `tests/e2e/j1` passes; the KILL-WEDGE-SPLIT monitor reads 0 µg (§57.18) |
| BD-155 | Kill capability map: planted triggers, dependency-graph withdrawal, positive tasks (v1.2 R09) | BD-013, BD-113, BD-047, BD-026, BD-084, BD-118 | GATE-KILL-01 (M1.5) |
| BD-114 | M1 KA-matrix run | BD-024, BD-025, BD-031, BD-062, BD-085, BD-113, BD-150 | GATE-SCOPE-03 including every active K.5 assignment (§57.72) |
| BD-019 | Forecaster frozen before the world draw; ≥ 20 world-quarters | BD-016, BD-101 | GATE-FCST-01 (M1.5) |
| BD-140a | Holdout-state adapter (MI or NC) with a dialect fixture | BD-043, BD-005 | Card bench reproduces the state's own capacity table |
| BD-115 | Joint admission at the company cell | BD-033, BD-100 | GATE-AUTH-02 |
| BD-115b | Recovery-state admission and emergency action sets (v1.2 R08) | BD-115, BD-088, BD-149, BD-103 | GATE-AUTH-03 (M1.5) |
| BD-116 | DecisionCards, PlanOfRecord, Charter, desks | BD-115, BD-084 | GATE-DECIDE-02; editing a PlanOfRecord in place is refused; REF-301 for out-of-mandate desk actions |
| BD-116b | `DecisionCriterion`, `Recommendation`, net EVSI, state-sufficiency contracts (v1.2 E12/E13/R02/R07) | BD-116, BD-103 | GATE-DECIDE-03, GATE-DECIDE-04 (M1.5) |
| BD-117 | Quarantine and portable receipt bundles (IW-10) | BD-021, BD-103 | A bundle re-verifies offline |
| BD-118 | Covenant stress clock with cures (IW-14) | BD-116, BD-150, BD-024 | GATE-ACCT-02 |
| BD-120 | Origin cells, feasible paths, catchment dominance sets (pilot) | BD-043, BD-024 | GATE-MKT-01, M1 arm (KA-49) |
| BD-121 | Catchment scarcity report (IW-12) | BD-120 | `fwaste twin market` runs on TX/CA with intervals |
| BD-122 | Wall controls W1–W10 | BD-033 | GATE-WALL-01 |
| BD-123 | Baselines `B-LDC`/`B-CUR` and conditional limit prices | BD-120, BD-024 | GATE-MKT-04 and the KA-53 index path in the M1 market module |
| BD-124 | Internal transfer price invariance | BD-123 | GATE-MKT-03 |
| BD-135 | Read-only connectors: export drops; call-graph lint | BD-033 | GATE-FIELD-01 |
| BD-136 | `JoinReport` and decision-specific data contract from the consented sample (v1.2 R06) | BD-136a, BD-135, BD-064 | GATE-FIELD-02 M1 checkpoint; with no consented sample by M1, closes on the recorded KILL-WEDGE-DATA disposition (§57.19) |
| BD-146 | Analog-world generator (IW-13) | BD-043, BD-101 | GATE-TWIN-08 |
| BD-149 | World latents, nonanticipative `DecisionRule`, keyed `StreamKey` RNG, `ScenarioField` (v1.2 E11/E34/P30) | BD-100, BD-111 | GATE-WORLD-01 (M1) |
| BD-150 | Local accounting fold, covenant definitions, workpapers | BD-103, BD-124 | Fold CPU < 10% of gym; KAT-W1 and KAT-W3 exact locally, KA-57 covenant contrast at M1 |
| BD-034 | `fwaste ask` templates (first six; `rate-case` stubbed until the M2 municipal verbs) | BD-030, BD-116 | Each template prints its verb plan; OPEN-SURF-1 default |
| BD-035 | GATE-AGENT-01 harness: fresh agent on a pinned model, 40 FL-1 variants, stored transcripts | BD-032, BD-109, BD-034, BD-103, BD-106, BD-071, BD-077, BD-024 | GATE-AGENT-01 dry run, scored from stored transcripts by `fwaste-verify` |

### 57.4 M2

| Bead | Title | Depends on | Done when |
|---|---|---|---|
| BD-036 | MCP projection | BD-030 | GATE-MCP-01 |
| BD-035b | GATE-AGENT-01 exit run on levels 1–12 | BD-035, BD-109b, BD-024 | GATE-AGENT-01 (exit), re-scored from stored transcripts |
| BD-053 | `waste-v1/` upstream submission | BD-051 | GATE-MAT-02 |
| BD-054 | W2–W4 packs (organics, plastics, non-ferrous, glass, C&D, cover, geosynthetics, leachate) | BD-052 | Parity green per phase |
| BD-092 | MRF partitions with a binding baler | BD-091 | GATE-MRF-02 |
| BD-093 | Scrap lots with two-scale residuals | BD-091 | GATE-SCRAP-01 |
| BD-095 | Container right-sizing (KA-38) | BD-072, BD-024 | GATE-CONT-01 |
| BD-094 | Organics diversion | BD-062 | GATE-ORG-01 |
| BD-109b | Flight school levels 7–12 | BD-109, BD-127 | The reference policy passes each level and BL-6 fails it, with KA anchors |
| BD-111b | Attribute-policy tapes: D3 RIN, CWC, 45Z, LCFS (IW-11) | BD-111 | Tapes sealed and shared across paired seeds |
| BD-099b | `wasm-v1` policy interpreter: sandboxed, no host imports (ADR-GYM-18; added in bead review) | BD-099 | A frozen `wasm-v1` artifact replays bitwise on 2 worlds; an artifact requesting a host import is refused with REF-601 (M2) |
| BD-112 | Incident drills PX-WST-41..45 (IW-06) | BD-088, BD-105 | GATE-OBL-02 |
| BD-112b | Honest incident path (ADR-OBL-06) | BD-112, BD-115b | GATE-OBL-03 |
| BD-125 | T-1 test on OH/NC | BD-121, BD-024 | GATE-MKT-01, M2 arm |
| BD-126 | Wall correlation tests | BD-122, BD-105 | GATE-WALL-02, GATE-WALL-03 |
| BD-127 | Municipal bids and rate cases | BD-070, BD-087, BD-024 | GATE-MUNI-01, GATE-MUNI-02 |
| BD-127b | Municipal objective classes; pay-as-you-throw response (v1.2 E20/E21) | BD-127 | GATE-MUNI-03 |
| BD-128 | Posted schedules and quotes on equivalent services; wall read detection (v1.2 E17/E18) | BD-123, BD-122 | GATE-MKT-05 |
| BD-137 | Tenant compartments and overlay | BD-135, BD-043 | GATE-FIELD-03 |
| BD-138 | Shadow evaluation designs and drift monitors | BD-136 | Contrast labels enforced (ADJ-26); GATE-FIELD-04 |
| BD-140 | MVC-1 state adapters (MI, OH, IL, NC, GA, VA, MD, WI, IN, NY, FL, MA, WA) | BD-043, BD-140a | Each adapter has a dialect fixture and a card bench; the holdout state reuses BD-140a's adapter and dialect fixture |
| BD-141 | Envelope-event watcher (IW-02) | BD-043 | GATE-TWIN-05 |
| BD-142 | False-merge and missed-merge sampling | BD-140 | GATE-TWIN-04 |
| BD-143 | National catchments; correlated regional life | BD-121, BD-140 | REF-910 test; KA-87 |
| BD-144 | Canada: catalogue and gas | BD-140 | GATE-CAN-01, GATE-CAN-02 |
| BD-145 | Remote members: DEM epochs, EMIT V002 plumes | BD-140 | GATE-REMOTE-01 |
| BD-082b | TS-5 filter on ≥ 2 sites × ≥ 8 epochs | BD-082, BD-145 | GATE-AIR-02 |
| BD-087b | Exit-before-liability scoring | BD-087, BD-105 | GATE-CLOSE-02 |
| BD-085b | Gas observation operators, process network, standard conditions (v1.2 P04/P19/P20) | BD-085 | GATE-LFG-04 |
| BD-086b | Transient water stocks; storm clustering; outlet outages (v1.2 P21) | BD-086, BD-149 | GATE-LEACH-02 |
| BD-087c | Four liability quantities; assurance and collateral; state-dependent tail (v1.2 P22/P23/E26/E28) | BD-087, BD-150b, BD-024 | GATE-CLOSE-03 |
| BD-148 | Layered time-dependent routing with vehicle legality and exact finite-network oracles (v1.2 A19) | BD-001, BD-003, BD-012 | GATE-GEO-01 |
| BD-150b | Fold in both bases (US GAAP and IFRS) | BD-150, BD-024 | GATE-ACCT-01 |
| BD-150c | Accounting change classes; covenant evaluation at contractual events (v1.2 E27/E32) | BD-150 | GATE-ACCT-03 |
| BD-151b | Effective-dated accounting packs: ASU 2026-02 (Topic 818), GASB 18 (v1.2 E25/E26) | BD-150b | GATE-FA-03 |
| BD-147 | SEC and DOJ events; `LegalMarketDefinition` | BD-046, BD-140 | Decree events dated; REF-402 test |
| BD-151 | FA Worker protocol against a stub binary | BD-017 | GATE-FA-02 |

### 57.5 M3 and M4

| Bead | Title | Depends on | Done when |
|---|---|---|---|
| BD-160 | Capital programs, M&A, remedies | BD-143, BD-116, BD-024 | GATE-CAP-01, GATE-CAP-02 |
| BD-161 | Read-only TUI cockpit | BD-030, BD-031, BD-084, BD-071, BD-121, BD-103 | Every view renders an existing envelope; no effect verbs |
| BD-162 | Hazardous-scope review | BD-160 | GATE-SCOPE-HAZ-01 decision recorded (§57.71) |
| BD-153 | `fwaste-acctpack` and the FA bridge at a pin | BD-151, BD-150, BD-150b, BD-150c, BD-151b, BD-152 | GATE-FA-01 |

### 57.6 Part IX first slices (v1.2)

| Bead | Title | Depends on | Done when |
|---|---|---|---|
| BD-170 | X12 decision frontier on the E124 card | BD-084, BD-116b, BD-024 | GATE-FRONTIER-01 (M2) |
| BD-171 | X01 intervention workbench | BD-110, BD-116b, BD-113 | GATE-BUNDLE-01 (M2) |
| BD-172 | X03 measurement planner | BD-116b, BD-044, BD-236 | GATE-MEASURE-01 (M2) |
| BD-173 | X10 benchmark compiler | BD-149, BD-106 | GATE-BENCH-01 (M2) |
| BD-174 | A24 `ImpactOfEvidence` | BD-018, BD-042, BD-116b, BD-040b, BD-234 | GATE-IMPACT-01 (M2) |
| BD-175 | X02 reverse stress testing | BD-149, BD-118, BD-090 | GATE-STRESS-01 (M3) |
| BD-176 | X04 regional resilience and shortage certificates | BD-143, BD-148, BD-149 | GATE-RESIL-01 (M3) |
| BD-177 | X07 joint gas, water, settlement and cover control | BD-085b, BD-086b, BD-087c | GATE-COUPLE-01 (M3) |
| BD-178 | X08 public-service design | BD-127b | GATE-PUBLIC-01 (M3) |
| BD-179 | X09 learning program and P29 controlled experiments | BD-138, BD-172, BD-219 | GATE-LEARN-01, GATE-EXPT-01 (M3) |
| BD-180 | X11 capital and assurance co-design; E37 capital-and-contract laboratory | BD-160, BD-087c, BD-171 | GATE-ASSURE-01, GATE-LAB-01 (M3) |
| BD-181 | E38 flight-school levels 13–15 | BD-109b, BD-171, BD-172 | GATE-CURRIC-01 (M3) |
| BD-182 | P25 organics and C&D process networks | BD-094, BD-054 | GATE-ORG-02 (M3) |
| BD-183 | P26 battery and fire controls | BD-091, BD-112b | GATE-FIRE-01 (M3) |
| BD-184 | P31 capacity-rights portfolio | BD-176 | GATE-RIGHTS-01 (M3) |
| BD-185 | X05 material passports and beneficial use | BD-182, BD-093, BD-055 | GATE-PASSPORT-01 (M4) |
| BD-186 | X06 constituent and liability propagation | BD-185 | GATE-CONTAM-01 (M4) |
| BD-187 | P28 whole-enterprise transformation network | BD-182, BD-185, BD-171 | GATE-NET-01 (M4) |
| BD-188 | E39 circular-materials and public-value frontier | BD-178, BD-187, BD-170 | GATE-PVF-01 (M4) |

### 57.7 Prove the archive import

BD-001 supplies BD-002 with a reproducible source. On a machine authorized to hold the capture, run the mirror
against the anchored BD-000 inventory offline. Reconcile every response with its source, release, status,
rights tier, parser, digest and two times. Keep restricted evidence isolated. Reopen the store and compare an
admitted payload byte for byte. Repeat the import and require identical identities and no double counting.
Plant truncation, a missing response and a changed digest separately. Require explicit failures with the source
and recovery action, never zero rows. Log inventories, counts and digests under ADR-VER-04 without raw data.
The small WARC used by the unit tests cannot stand in for this run.

For the BD-000 bootstrap rerun, compare `tools/week1_capture/inventory.toml` at capture with the
pinned copy under `evidence/bootstrap/BD-000/`. Run `bash tests/e2e/gate-data-01/bd-000.sh
week1-20261201` on the retained bytes. Verify the complete inventory, both timestamp receipts and
the recomputed report. Use no capture or finalization command in a replay.

### 57.8 Compile the evidence each task needs

BD-008 supplies BD-022 and BD-028 with the same machine-readable requirements. Compile each task and milestone
into its required checks from the registry, including gate arms, full KA ids and active revisions, signed owner
records, registered command ids and any authorized alternatives. Expand ranges and lettered rows explicitly.
Keep conjunctions distinct from alternatives. A check on a command with no named gate must have a registered
route to a record. A bootstrap exception expires under ADR-VER-05. Never infer scope from the first line of prose.
Check all §57 rows in both directions. Plant a missing command, unknown revision, ambiguous arm and an impossible
deadline (including a closure forbidden by the scope allowlist). Require a named diagnostic for each. Compile
twice and diff the result, then run the real plan checker on a clean checkout with ADR-VER-04 logs. The compiler
can be developed against the requirements before the runner and auditor are ready to issue final evidence.
BD-022 must be able to use this definition before BD-008 closes. Reject a cycle that would require the
compiler's own final audit as an input to generating the definition.

For each required check retain the task id, gate and arm where applicable, command kind, complete
ordered step list, input identities, allowed results and evidence consumer. Validate the relation in
both directions. No command may count for a different task solely because it shares a gate. Name
the registered route even for a task with no gate in its title or closing sentence. Include the
filing, receipt, documentation and test-only tasks. Count and publish unmatched requirements.
Recompile after adding a task with no command, removing the last step of a scenario and changing a
gate arm without changing its name. Each mutation must fail. Require the three definitions of the
score to agree on both endpoints. Plant a lost opening payment that would leave every annual test green.

Check each cited §57 scenario in full in every consuming description. A successful search for a few
words in any other task is insufficient. For the record-only tasks in §57.71, require the actual
dated signed record and the authorized check. Exercise the provisional and final routes separately.
Reject an unsigned owner record even if its hash manifest is valid. The existence of a heading in a
description cannot grant the bootstrap exception. For a private record verify in its compartment.

### 57.9 Execute the recovery a user receives

BD-014 uses the BD-030 dispatcher. For each code, cause the refusal and inspect the emitted action, including
arguments bound from the evidence. Run command actions in isolated fixtures and require exit 0 or 4. A later
verb, unresolved argument, syntax-only example, unrelated help page or loop to the same error cannot count as
recovery. Check that the result helps resolve the original condition. Preserve human review where a decision
requires a person. At 248 codes the 25% ceiling permits 62 human actions. Fail the gate on either excess share
or a broken command even when registry generation passes. Exercise all verbs with a refusal KA. Report the
denominators, actual exits and failed transitions under ADR-VER-04.

For the false-only wire checks, test every flag as true and null as well as the positive eight-false case.
§12.5 and §13.5 require MCP while §44 and the scope allowlist admit that closure at M2. Escalate the conflict
under §0.5 before claiming M0. Keep the unresolved legs visible. Neither a JavaScript round trip nor a fixture
without the actual projection satisfies them.

Include a clean working directory with an unavailable W0 pack. Repeating bundle and parity checks
against the same missing files is a loop. Show the correct data root and demonstrate recovery with a
verified pack. For the profile lacking a determination, show the actual approval step. Never offer
an unavailable acceptance command as a working remedy. Run the action exactly as printed, including
quotes, units, ids, positional arguments and file paths, under the same authority and evidence cut.
Do not use a human action as a substitute for an unimplemented command to meet the ceiling.

### 57.10 Bind a runner result to the candidate

BD-028 registers production jobs with dsr under an independently controlled account. The author must be unable
to read its key or change its command set. Reproduce the admitted toolchain, lockfiles for each closure used,
checkout and declared inputs. Verify both log and result against that externally selected candidate. Include
the input identities of off-repository captures through verified manifests. Never put the captures into a build
sync. A rerun of BD-000 verifies retained bytes offline.

Execute the bootstrap commands on a clean checkout and reconcile their records against the census of bootstrap
closures. Test an omitted record, a different checkout, wrong command kind, changed input and expired runner.
Each fails independently. Log the command id, checkout, input and log digests, run id, exit and verifier outcome
under ADR-VER-04. Keep local test keys out of the trust file used for promotion.

Before signing, compare the complete step stream to the caller's selected command. Bind gate, task,
run id, order, expected exit, typed refusal and action, and recomputed envelope digest per step.
Test one genuine successful step in place of a whole script, duplicate success under a different
task, malformed JSON after a valid line, digest with no payload and a final failure following a pass.
Retain expected nonzero exits as evidence of a tested refusal. An unexpected refusal cannot count.
Test a manifest change during execution. Stop publication on uncertainty and make a fresh run
possible without discarding prior evidence.

### 57.11 Require complete evidence in the audit and milestone view

BD-022 consumes BD-008's requirements and BD-028's verified records. Given a candidate selected by the caller,
require every mandatory check for the right task, gate arm, command and revision. Preserve historical results
separately. Do not join results from different checkouts into a milestone. Test BD-009 with just one of its
two gates, BD-084 with only the earlier closed-form arm, BD-024 with one missing KA and BD-152 with a missing
owner signature. All must fail. Reorder complete evidence and require the same answer. Test a stale bootstrap
bundle after rerun, a self-verified pass and an empty epic. Name the missing or mismatched checks in each case.

Run the verifier and agent status view on the same inputs. A milestone with zero exit rows still needs its
§55 decisions. Exercise M4 with an empty directory, verified posting, and a documented bridge failure with
signed workpapers. Only the last two can satisfy the books decision. Keep withdrawals separate from passes,
honour cap-specific triggers, retain due OPEN dispositions, and never require a post-exit review for exit.
Log the candidate, required and matched counts, missing checks, fallback and next actions under ADR-VER-04.

Report the §51 register rows and the effective §55.3 deadlines side by side. At M0 include the
BD-005 dialect gate in addition to the 21 nominal exits. Show BD-018's M0 fixture and the M1
bitemporal gate separately. At M1 require the early closure and wall gates from BD-087 and BD-122.
Retain their scheduled reruns. Keep the field and architecture reviews outside admission. Test an
empty records directory, a candidate missing only an early gate, a failed rerun of a previous success
and a complete candidate in a different directory. An unrequested evidence search must never report
that no evidence exists. Distinguish an inventory, an evaluated failure and a verified passage.

Keep early exits distinct from the register in the generated milestone data. Reconcile both with
the human checklist. Adding an explicit date to a task already due then must not erase its gate
from the early list or remove its later rerun. An early harness check alone gives no gate credit.

### 57.12 Run the twin known answers from the register

BD-024 retains the unit and E124 runs and binds the remaining smoke cases to the real ingest implementation
across the workspace boundary. Include 63, 64, 64b, 64c, 65, 76 and 92. Use their frozen inputs, expected
values and active revisions. Exercise duplicates, contradictions, correlated members, missing density and stale
evidence where applicable. Check exact values before display rounding. A separate passing Rust test does not
prove selection from the register. Run the registered cases singly and as a matrix. Reconcile requested,
selected, executed and verified ids. Reject a stale revision with matching amounts, a missing case and an
edited lock entry. Log revision, input digest, expected and actual result and refusal per case under ADR-VER-04.
The test inputs may be prepared in parallel with the adapters. Do not make the registry depend on the final
pilot's promotion.

Keep KA-WST-76 revision 2 frozen. For the retained December 1 reconstruction, repeat the 21-site
analysis on both mass bases, including the two measurement clocks, missing years and exclusions.
The metric control yields 0.78 t/cy, three empty intersections and 95 strictly ordered pairs of 136.
The short-ton calculation yields 0.86 st/cy, two empty and 113 of 153. Require a visible failure on
the active mismatch. Trace cohort, dimensions and conversions to the November 30 B4 inputs, if
recoverable. Otherwise report the missing provenance. A correction requires a cited ruling and
an additional revision under ADR-VER-06. Preserve the old revision as a negative control. Run the
unaffected cases even when the matrix fails. Never select the historical unit to obtain a pass.

### 57.13 Check the difference between registration and execution

BD-031 enumerates the generated grammar, dispatch and documented examples on a clean checkout. Report counts
by milestone for registered, implemented, successfully exercised and refused calls. Classify every discrepancy
with its owning task. A successful schema lookup or a usage error cannot prove the verb works. Run bare triage
against the M0 fixture within one second and execute every suggested action from a fresh working directory.
Repeat with explicit data roots and a missing or invalid root. Distinguish configuration checks from actual
reachability. Include the BD-032 tour, doctor and the BD-043 card read in the M0 integration run. Plant a stale
example, a missing handler and a broken data path. Log argv, duration, exit, envelope digest and recovery action
under ADR-VER-04. Preserve the current gate arithmetic for all registered verbs.

Exercise all twelve ADR-SURF-02 conventions. Require an owning implementation task and a positive
example for each due verb. Check that all future verbs refuse until their declared milestone. Rerun
this census at each milestone on the admitted binary. At M1 begin with world.open, company.summary
and ask lever-screen. Include the six named decision templates, the site-bound quote, twin.market,
the job id and both polling paths as they come due. The grammar currently lists muni.rates and
shadow.ticket-month at M1. Check those advertised calls at M1 and the full M2 workflows separately.
Resolve any scope conflict explicitly before claiming coverage. A planned template is no executed rate.
Measure triage and dispatch separately from a background job's time to completion.

Run a missing-determination profile and an unauthorized write first as plans. Compare predictions
against the real denial. A receipt export must show its destination and leave it untouched in preview.
Copy the planned forecast commit with the same principal and mandate into a fresh process. Check one
effect, a safe retry and refusal 539 for a different digest. Remove authority separately. Test the
read just before registration with the advertised cut, then at admission and after a correction.
No flag may be silently ignored. Use an explicit refusal for conflicting clocks. Keep all errors on
the §12 exit table with typed actions when output is writable. Test a failed output stream separately.

### 57.14 Reconstruct identity and ownership on evidence

BD-040 decodes the admitted HH and LMOP releases through the real adapters after BD-003 checks rights.
Bind the vintages, row counts, duplicate handling and parser versions. Recompute the 1,120/1,125 Grade A
match on those bytes. Account individually for unmatched and ambiguous ids. This measures reproduction of the
crosswalk, never independent truth. Plant a duplicate, permute rows and change a candidate's geometry. Require
quarantine or stable results as appropriate. Keep the generated cohort as a separate algorithm test.

For the retained December 1 releases, keep both candidates for 1007615 visible. Verify 1,119 unique,
one ambiguous and five absent out of 1,125, with two of the five matched at Grade B on separate
evidence. Check the source reproduction and the 1,120 target separately. Require the latter to fail
on this input. A new release must explain every changed match by row and date. Do not promote an
ambiguous record to fill the gap.

BD-046 starts from the dated CA A/B population. Reconcile the 41 raw agreements with the corrected 46/57
identifications using evidence for each additional brand or legal-entity edge. Keep owners and operators
distinct. Move an acquisition across the knowledge cut and require the earlier report to stay unchanged.
Both runs log input digests, cohort definition, exclusions by reason, numerator, denominator, unresolved ids
and replay comparison under ADR-VER-04.

### 57.15 Preserve the tails of the Texas benchmark

BD-041 rebuilds the 54 open A/B joins without shared permits from the frozen releases. Recompute each remaining
mass in short tons from the capacity and nonduplicated history and annual series, then divide by the matched
state measure. Preserve the two negative residuals as contradictions. Reproduce the history-only diagnostic,
the union median and quartiles at the specified precision. Refuse history-only decision use. Report the
distribution of site errors and the near-full stratum separately. Do not fit a distribution to the median.
Plant a month or year overlap, a conflicting repeated total and a swapped permit that leaves the median intact.
Verify row identities, exclusions and source-to-site residuals against the retained join. Permutation must
preserve the result. Log both input digests, cut, cohort counts, discrepancies and typed outcomes under
ADR-VER-04. The retained CSV is a comparison target, never a replacement for rebuilding the join.

### 57.16 Check the trace as the runner sees it

BD-027 preserves the complete typed action from the raised refusal when logging the trace. A human action
must retain its reason even with an empty argv. A command must bind the actual finite change or other required
argument. Preserve the refusal code, step exit, envelope digest and replay comparison. BD-023 feeds the whole
script output, including the independent card calculation, to the same step validator used by the runner.
Require the expected distinct steps under one run id. Test an empty string, an unresolved argument, a missing
step replaced by a duplicate, a stale id and a lost nested action. The script must fail on each malformed log
even if the test process succeeds. Run the positive and negative cases through the harness with ADR-VER-04
logs. Recheck receipt verification and byte replay without changing the golden card. BD-023 can test the
existing trace output before BD-027 closes. Do not make the harness wait for a closure that requires it.

### 57.17 Deliver the pilot to an agent

BD-043 takes the BD-042 sets and BD-046 ownership at a BD-018 cut and serves them through BD-030's registered
surface. Keep ingest in its own closure. Export a versioned, rights-checked artifact with input digests and read
it from the CLI without linking the ingest crates. Starting in a clean directory, retrieve one real Texas and
one California site through `fwaste site show <id> --set`, then inspect the members with
`fwaste set show <id> --members`. Trace each amount back to the source release, unit, envelope date and
evidence class. Show contradictions and the owner as known then. Require identical results offline.
Plant a missing member, a forbidden use, a stale envelope and a later correction. A point request on a set must
preserve the set and the refusal. The earlier cut must never change. Log input, export and result digests, cut,
refusals and next actions under ADR-VER-04. The regional ranking and its holdout remain separate M1 work.

Rebuild the federal index from the pinned 97 GHGRP pages and LMOP workbook. Match it to the
mirror-backed build byte for byte. Distinguish last payload time (05:46:21 UTC on 2026-12-01) from
archive availability (05:46:24). Check both cuts and the immediately preceding second. Search by
alias, id and distance including the ambiguous pair. For the separate state layer, verify the real
agency dialect, quarter coverage, units and permit-to-program keys. Reconcile native adapter output
to the source-built artifact, including rows with no quantity. A generated CSV or a Python-only
reconstruction cannot prove this path. For the pinned California case, retain the unit diagnosis
in §57.12. Keep the federal export free of the state layer.

### 57.18 Replace the ticket fixture in the Commercial season

BD-113 joins pricing, assurance, route, airspace, scoring and policy through the actual agent commands.
Run the lever screen (BD-034), price relative to the baseline, scan for leakage and require the route witness
to respect kernel timing (BD-074) and driver hours (BD-076). Carry the service decision through the route-day,
scale ticket, disposal cell, remaining capacity, continuation and independently replayed receipt. Link distinct
effects by lineage and keep each occurrence stable on retry. Require zero mass residual, no second
charge after a lost acknowledgement and no double counting of imputed scarcity in consolidated value. Compare
against an unchanged policy on the same shocks. Switch the binding constraint and require a recomputed marginal
value. A local gain that violates service or leaves a liability must not win. Hold an underpowered comparison
indeterminate using BD-106's paired comparison. Log occurrence, policy and permitted evidence digests,
residuals and checks under ADR-VER-04.
Keep held-out truth and seed material sealed. Retire the fixture as journey evidence once this path runs.

Carry BD-239's paired insertion through the production witness and book the exact external difference.
For the other three §6.3 decisions, place a special profile on either side of a binding constraint,
trade internal tons against a paying third party for the same cell, and send a missed fee through
dispute, credit, collection and reversal. The last case includes zero realized cash despite a positive
screen. Give each an unchanged-policy comparison and a named error budget. BD-026 reports disabled
decisions by name before their owners ship. Only the production run can turn a disabled decision on.

Price the route with an available truck and a breakdown. Route loads through the transfer station,
MRF or disposal path the schedule actually selects. Match each shock by world and stream key. Pass
the receipt to a second reader with no access to the author store. Verify that a transfer-price
change cancels for the consolidated company and a real external tax effect remains.

### 57.19 Reconcile the field preflight with the supported result

BD-136a belongs to the owner. Check the unsent request against the approved export contract before
contact. Describe one purpose, site, month and cutoff, consistent opaque keys created by the operator,
units, correction links and source control totals. No identifying key map, names, addresses, free
text, credentials or write access. Agree with the owner and counsel on allowed uses, authority,
channel, expiry, revocation and disposition before receiving anything. A request, a grant, an
authorized receipt and a checked sample are four different events. Record actual dates. Exercise
both checkpoint dates and a missed sample using clearly labelled synthetic inputs first. A missed
checkpoint stays missed. Never infer permission or send an invitation from the exercise.

An AUF interval in a supported placement state is required for an airspace estimate. A leakage
contrast requires both sides, the correct service and posting windows, and all applicable adjustments.
Test an unlinked credit and shared load that prevent a point answer. Withhold unsupported outputs
and explain what could supply them. Require successful independent verification before promising a
verifiable deliverable. The operator retains the identity mapping and only authorized readers see
the private report.

BD-136 compares the owner preflight and the Rust read-only path on the same authorized population, cut and
supported semantics. First use synthetic corrections, shared loads, credits, disputes, out-of-window postings
and unmatched rows. Reconcile native controls, distinct observations, join multiplicities and interval bounds.
Require explicit unsupported fields where the tools differ. Repeat under current authorization and reject
withdrawn consent, tenant mismatch and changed source or evaluator. Keep the authorized real run separate.
Store sensitive evidence only in the permitted compartment. Public logs carry no operator data. Retain
ADR-VER-04 step records and the signed decision privately. An accurate replay alone cannot establish consent,
financial lift or a billing determination. If no sample arrives, record the actual missed date and the M1
fallback without claiming a field result. BD-136a supplies the signed outcome of each dated checkpoint,
including a recorded miss. A miss cannot supply the consent needed for the positive path. It must still
allow BD-136 to record the no-sample decision at M1 and BD-138 to continue on synthetic data.

### 57.20 Check custody by support and the ticket month through its reader

BD-060 exercises the stream implementation directly. Reconcile a million seeded pound and kilogram tickets
with an independent integer sum for every day and cohort year. Require zero micrograms of residual at both
boundaries. Test a leap day, a year transition, invalid day, overflow and a replayed occurrence. Swap equal
and opposite amounts across days so the grand total stays unchanged. A comparison of daily results must catch
the move. A digest of grand totals alone proves no allocation. Permuting input order must preserve every bucket.
Run this test against the M1 types after the move out of core.

BD-064 sends the 200-ticket fixture through CSV parsing and the actual quickstart. Recover all three planted
contrasts and the negative-residual day. Test reordered rows, duplicate ids, an ambiguous mass unit, missing
density and a correction after the cut. Check that a contrast never becomes a billing determination. Preserve
the evidence class when the field preflight consumes a result. Both runs must log the seed or input digest,
denominators, per-support discrepancies, refusals and replay comparisons under ADR-VER-04.

### 57.21 Integration work and companion tests

The pilot needs callable operations. Later users need an independent way to follow a decision across
components. Charge each row once to the integration and review reserve in §56.1a at 40 hours per staff-week.
These are initial engineering estimates. A measured overrun requires a new allocation or a dated slip.
Keep implementation tests with their deliverables. Each companion here checks the indicated dependencies
together. Two dated reviews and the release-only work on the website and private atlas remain outside
milestone admission. Gate owners, budgets and deadlines stand. The release checks govern only the
reproducibility claim for the named artifacts. The release owner retires them when those artifacts retire.

| Bead | Title | Depends on | Done when |
|---|---|---|---|
| BD-037 | Expose the five source operations through the agent CLI | BD-001, BD-003, BD-004, BD-005, BD-018, BD-030, BD-033 | All five handlers reconcile an admitted response and a quarantine (M0) · WP-03 · integration budget 20 h · implementation (§57.22, §57.23) |
| BD-038 | Deliver the nine twin investigation and forecast operations | BD-016, BD-033, BD-037, BD-043 | Investigation, export and one authorized registration survive offline replay (M0) · WP-03 · integration budget 24 h · implementation (§57.22, §57.24) |
| BD-039 | Expose snapshot, market and airspace diagnostics for the pilot | BD-030, BD-033, BD-043 | Seven diagnostic handlers agree with their frozen local inputs (M0) · WP-03 · integration budget 24 h · implementation (§57.22, §57.25) |
| BD-200 | Replay a captured response through outage and restoration | BD-000, BD-001, BD-002, BD-003, BD-004, BD-005, BD-006, BD-037 | One real response remains traceable across offline restore (M0) · WP-04 · integration budget 16 h · companion test (§57.22, §57.26) |
| BD-201 | Reject a mixed or incomplete candidate before promotion | BD-008, BD-009, BD-010, BD-010a, BD-020, BD-021, BD-022, BD-023, BD-028, BD-152 | A clean candidate verifies and each independently damaged candidate fails (M0) · WP-02 · integration budget 16 h · companion test (§57.22, §57.27) |
| BD-202 | Recover an authorized effect and reconstruct the earlier forecast | BD-011, BD-012, BD-013, BD-015, BD-016, BD-017, BD-018, BD-033 | Exactly one charge survives a lost reply and a later correction (M0) · WP-01 · integration budget 12 h · companion test (§57.22, §57.28) |
| BD-203 | Complete the quote and refusal tour from a clean directory | BD-014, BD-024, BD-025, BD-027, BD-030, BD-031, BD-032, BD-050, BD-084a, BD-238 | The CLI tour, exact quote and verified trace agree on shared inputs (M0) · WP-03 · integration budget 12 h · companion test (§57.22, §57.29) |
| BD-204 | Follow a Texas and California site from source to agent decision | BD-040, BD-041, BD-042, BD-043, BD-046, BD-037, BD-038, BD-039, BD-200 | Both cards reconcile to the site rows and expose disagreement (M0) · WP-05 · integration budget 16 h · companion test (§57.22, §57.30) |
| BD-205 | Reproduce the M0 demonstration from a fresh installation | BD-201, BD-202, BD-203, BD-204 | A second user can verify the delivered decision without developer state (M0) · WP-02 · integration budget 12 h · companion test (§57.22, §57.31) |
| BD-206 | Conserve custody, moisture and carbon through the monthly reader | BD-051, BD-052, BD-055, BD-060, BD-061, BD-062, BD-063, BD-064 | Daily and cohort controls agree with the independent source census (M1) · WP-13 · integration budget 20 h · companion test (§57.22, §57.32) |
| BD-207 | Price a route change after labor, fleet and churn constraints | BD-070, BD-071, BD-072, BD-073, BD-074, BD-075, BD-076, BD-077, BD-123, BD-124, BD-239 | A financially attractive infeasible route never wins (M1) · WP-07 · integration budget 20 h · companion test (§57.22, §57.33) |
| BD-208 | Reprice one load when the binding disposal constraint changes | BD-080, BD-081, BD-082, BD-083, BD-083b, BD-084, BD-085, BD-087, BD-090, BD-091 | The finite-change calculation and certified quote agree where applicable (M1) · WP-08 · integration budget 20 h · companion test (§57.22, §57.34) |
| BD-209 | Reproduce a held-out scarcity ranking from the review bundle | BD-006b, BD-007, BD-040b, BD-044, BD-047, BD-120, BD-121, BD-122, BD-140a, BD-204, BD-233, BD-234 | A reviewer reproduces all 190 pair dispositions or the authorized fallback (M1) · WP-05 · integration budget 20 h · companion test (§57.22, §57.35) |
| BD-210 | Challenge the scorer with paired policies and a small exact world | BD-099, BD-100, BD-101, BD-102, BD-103, BD-104, BD-105, BD-106, BD-107, BD-111, BD-119, BD-146, BD-149 | A planted exploit loses while its matched useful policy wins (M1) · WP-10 · integration budget 24 h · companion test (§57.22, §57.36) |
| BD-211 | Run the commercial season from discovery through workpapers | BD-034, BD-035, BD-109, BD-110, BD-113, BD-114, BD-115, BD-116, BD-117, BD-150, BD-206, BD-207, BD-208, BD-210, BD-205 | One agent action reaches an offline receipt and a balanced local fold (M1) · WP-11 · integration budget 24 h · companion test (§57.22, §57.37) |
| BD-212 | Prove the read-only ticket path on a portable export | BD-064, BD-135 | The export replays with matched controls and no writeback (M1) · WP-14 · integration budget 16 h · companion test (§57.22, §57.38) |
| BD-213 | Check the dated field decision against the four-decision review | BD-026, BD-136a, BD-136 | The chronology and signed outcome survive a missed sample (M1) · WP-18 · integration budget 12 h · companion test · nonblocking follow-up (§57.22, §57.39) |
| BD-214 | Replay the frozen forecast and terminal score without leaking truth | BD-019, BD-029, BD-045, BD-102b, BD-103b, BD-108, BD-119b, BD-155, BD-210 | An earlier policy gets identical observations after a future-only change (M1.5) · WP-10 · integration budget 24 h · companion test (§57.22, §57.40) |
| BD-215 | Carry one incident through emergency authority and covenant cure | BD-086, BD-088, BD-115b, BD-116b, BD-118, BD-211 | Emergency action preserves the liability and its funding consequences (M1.5) · WP-11 · integration budget 20 h · companion test (§57.22, §57.41) |
| BD-216 | Reconcile recovered materials with service and attribute claims | BD-053, BD-054, BD-092, BD-093, BD-094, BD-095, BD-111b, BD-206 | One load accounts for every fraction and retires each attribute once (M2) · WP-09 · integration budget 20 h · companion test (§57.22, §57.42) |
| BD-217 | Audit a cross-border catchment after an ownership or permit change | BD-140, BD-141, BD-142, BD-143, BD-144, BD-145, BD-147, BD-148, BD-209 | Legality, geography and dated uncertainty survive a national rebuild (M2) · WP-15 · integration budget 24 h · companion test (§57.22, §57.43) |
| BD-218 | Reconcile a municipal bid to public cost and rates | BD-125, BD-126, BD-127, BD-127b, BD-128, BD-207 | The rate path balances after demand and contract changes (M2) · WP-12 · integration budget 20 h · companion test (§57.22, §57.44) |
| BD-219 | Test tenant isolation and cash attribution on shared routes | BD-137, BD-138, BD-212 | A contrast cannot become a cash claim without the required design (M2) · WP-14 · integration budget 20 h · companion test (§57.22, §57.45) |
| BD-220 | Reconcile post-exit liabilities under a joint physical shock | BD-082b, BD-085b, BD-086b, BD-087b, BD-087c, BD-112, BD-112b, BD-215 | An early exit cannot bury cleanup costs or score twice (M2) · WP-08 · integration budget 20 h · companion test (§57.22, §57.46) |
| BD-221 | Replay accounting changes through the labelled boundary stub | BD-150b, BD-150c, BD-151, BD-151b, BD-152, BD-211 | No posting or covenant state is duplicated or silently backdated (M2) · WP-17 · integration budget 20 h · companion test (§57.22, §57.47) |
| BD-222 | Run the five-season company through both agent projections | BD-036, BD-035b, BD-109b, BD-099b, BD-170, BD-171, BD-172, BD-173, BD-174, BD-214, BD-216, BD-217, BD-218, BD-219, BD-220, BD-221, BD-237 | Re-scored company decisions and withdrawals agree across surfaces (M2) · WP-10 · integration budget 24 h · companion test (§57.22, §57.48) |
| BD-223 | Audit prospective forecast scoring after public release | BD-045, BD-045b | Every registered site has one scored or explicitly unresolved outcome (M2) · WP-05 · integration budget 8 h · companion test · nonblocking follow-up (§57.22, §57.49) |
| BD-224 | Stress the capital portfolio through the read-only cockpit | BD-160, BD-161, BD-162, BD-175, BD-176, BD-177, BD-178, BD-180, BD-184, BD-222 | Funded actions, remedies and displayed downside reconcile (M3) · WP-16 · integration budget 28 h · companion test (§57.22, §57.50) |
| BD-225 | Re-evaluate a learned intervention after a held-out incident | BD-179, BD-181, BD-182, BD-183, BD-219, BD-222 | A training win cannot override harm in a fresh season (M3) · WP-19 · integration budget 20 h · companion test (§57.22, §57.51) |
| BD-226 | Reproduce the complete company decision from customer to posted books | BD-153, BD-185, BD-186, BD-187, BD-188, BD-224, BD-225 | All five seasons reconcile or the signed workpaper fallback is proved (M4) · WP-17 · integration budget 36 h · companion test (§57.22, §57.52) |
| BD-227 | Make the F3 verdict and risk curve independent of row order | BD-011, BD-012 | All permutations preserve the normalized report and fallback digest, and no risk threshold splits equal margins (M1) · WP-05 · integration budget 16 h · P1 · implementation (§57.22, §57.53) |
| BD-228 | Bind a regional claim to its predeclared roster and holdout | BD-227, BD-018, BD-040b, BD-140a | A reviewer verifies pre-label inputs and rejects substitutions, stale cuts and unsealed claims (M1) · WP-05 · integration budget 24 h · P1 · implementation (§57.22, §57.54) |
| BD-229 | Replay the market bootstrap from exact pair multiplicities | BD-227 | Every replicate matches the direct loop and a native comparison decides whether to enable the fast path (M1) · WP-05 · integration budget 16 h · implementation (§57.22, §57.55) |
| BD-230 | Count the exact bootstrap law for clustered and disjoint reversals | BD-012 | Independent enumeration verifies the two exact tails and rejects unsupported error graphs (M1) · WP-05 · integration budget 16 h · P2 · implementation (§57.22, §57.56) |
| BD-231 | Compare Texas review choices by distinct disagreements reached | BD-012 | One fixed vintage reproduces the competing review sets without changing the decision queue (M1) · WP-05 · integration budget 16 h · implementation (§57.22, §57.57) |
| BD-232 | Certify the smallest review cover and stress its stability | BD-231 | Two witnesses establish the minimum cover and interval stress preserves every contradiction (M1) · WP-05 · integration budget 12 h · implementation (§57.22, §57.58) |
| BD-233 | Replay a near-threshold ranking through both cap policies | BD-047, BD-227, BD-228, BD-229, BD-230 | The sealed ranking, disclosure curve and authorized fallback survive an independent permutation challenge (M1) · WP-05 · integration budget 16 h · companion test (§57.22, §57.59) |
| BD-234 | Check that a Texas evidence review cannot displace an active decision | BD-044, BD-204, BD-231, BD-232 | A second reader verifies the conflict witnesses and preserves the original queue and pilot population (M1) · WP-05 · integration budget 12 h · companion test (§57.22, §57.60) |
| BD-235 | Price a decision-changing lifetime observation on the E124 card | BD-084a | An exact loss table identifies the unique separating cut and rejects an unsupported measurement (M2) · WP-19 · integration budget 12 h · P2 · implementation (§57.22, §57.61) |
| BD-236 | Value complementary measurements and stop paying for duplicates | BD-235 | Joint enumeration prices overlapping and complementary reports including the no-purchase option (M2) · WP-19 · integration budget 12 h · P2 · implementation (§57.22, §57.62) |
| BD-237 | Challenge the measurement planner on fresh worlds and stale evidence | BD-172, BD-174, BD-208, BD-234, BD-235, BD-236 | A paired replay proves the registered result or records withdrawal without changing the quote (M2) · WP-19 · integration budget 12 h · companion test (§57.22, §57.63) |
| BD-238 | Separate the E124 break-even price from a profitable counteroffer | BD-012, BD-030 | The quote proves both cent boundaries and names only supported ways to resolve uncertainty (M0) · WP-02 · integration budget 8 h · P0 · implementation (§57.22, §57.64) |
| BD-239 | Enumerate the smallest paid stop that forces a second dump | BD-012, BD-015 | An executable reference prices an insertion, traces the load and exposes a missed window before the season exists (M1) · WP-07 · integration budget 12 h · P1 · implementation (§57.22, §57.65) |
| BD-240 | Rebuild the public site from a known set of inputs | BD-030 | A second builder can account for each executable and each public dataset (M1) · WP-03 · integration budget 8 h · P2 · implementation · nonblocking follow-up (§57.22, §57.66) |
| BD-241 | Reopen a saved private atlas with its matching reader | BD-011 | An authorized reader can verify the previous edition offline after the evaluator changes (M1) · WP-05 · integration budget 8 h · P2 · implementation · nonblocking follow-up (§57.22, §57.67) |
| BD-242 | Rehearse a public rebuild and private rollback in isolation | BD-238, BD-240, BD-241 | The browser and CLI agree on public inputs and the private checks leave no public trace (M1) · WP-02 · integration budget 4 h · P2 · companion test · nonblocking follow-up (§57.22, §57.68) |

### 57.22 Shared execution contract

Run the real consumer on a clean data root. Pin the source revision, toolchain, registry and pack digests,
input cut, seed, units and authorization class. Supply unit tests at the decision boundary, a property test
over changed inputs and the registered end-to-end script. Work from an independently computed expected
answer. Demonstrate a successful use, a specific refusal and recovery. Preserve real data restrictions.
Keep synthetic, pilot, monitored, stub and independently verified results distinct.

Log each step under ADR-VER-04 with one runner-issued run id, gate, bead, command, exit, envelope digest,
elapsed time, refusal codes and typed next actions. Compare the exact ordered step inventory and result
against expectations. Reject a missing, repeated, truncated or foreign step even on exit zero. Check the
log with fwaste-verify. Retain diagnostics for the first divergence. Replay offline where authorized.
For closure require a verified GateRecord or KA run from an independent clean rerun under ADR-VER-05.
Retain the original gate arithmetic, cap triggers, fallback scope and review dates.

BD-008 must compile one required e2e command per row here. BD-028 must bind the registered invocation,
the independent runner identity, its complete step inventory and result to the exact candidate. BD-021
and BD-022 must verify the resulting record and its prerequisites before a row can close. Merely observing
an e2e exit or a completed dependency supplies no such record. For a failed cap, exercise the retained path
and verify every withdrawal. Report the missing capability even when the fallback itself is admissible.
For owner decisions, verify a dated record against the actual deadline. Keep drills separate from live proof.

### 57.23 BD-037 Expose the five source operations through the agent CLI

Implement source.snapshots, source.status, source.rights, source.sentinel and source.drift in the CLI
dispatcher. Read a versioned export produced by fwaste-mirror. Bind release, usage tier, parser,
observation cut and availability. Show what changed between two releases. An outage must leave the last
observation dated. Reject prohibited redistribution and a drifted schema before showing numbers. Test
absent, stale and quarantined responses and reopen offline.

Check status just before, at and after publication. Missing responses must never advance the last
successful cut. Print the permitted local reuse path.

Replace only the rights file under a warm cache. Require revalidation before any preview or export leaks
restricted fields.

Use a two-clock partial order. A record belongs in a cut only if both its admissible observation and its
release precede or equal the respective cut. Test incomparable releases.

### 57.24 BD-038 Deliver the nine twin investigation and forecast operations

Wire twin.bench.plan, twin.bench, twin.card.export, twin.conflict.show, twin.contradictions, twin.tasks,
twin.link.review, twin.link.stats and twin.forecast.register. Reconcile the planned cohort to the observed
one. Follow a contradictory member through the task queue, edge decision, dated stats and redacted export.
Honor the action class for each operation. Register a local forecast once across a lost reply. Refuse
unauthorized edits and prospective claims without a witness. Never present a pilot as national.

Review one tied edge by stable id. Repeat the disposition and require another reader to see exactly the
committed version. Test an empty queue.

Interrupt export mid-record. Reopen the previous complete version and confirm the reviewer queue and
remaining contradictions still agree.

Bound the change in linked mass by assigning each unresolved member to each admissible parent in a tiny
instance. No disposition may create extra mass.

### 57.25 BD-039 Expose snapshot, market and airspace diagnostics for the pilot

Wire geo.snapshot.list, geo.snapshot.show, geo.time, market.paths, market.catchment.show, airspace.auf and
airspace.status. For one origin and two admissible nodes, expose the exact vintage, travel basis and path
assumptions from a small published pilot export. Carry AUF definition, density state and envelope through
the display. Reverse path eligibility and vary the AUF definition. Require recomputation or an explicit
unsupported result. No business effect, optimal route or national ranking is authorized.

Check reciprocal AUF units with a known mass and volume. Round-trip an id from list to show. A one-way
restriction changes only the affected path.

Mix a newer travel snapshot with older paths under unchanged ids. Reject a stale answer even when the
distance is unchanged.

Use exact rational reciprocal intervals for positive density. Crossing zero removes the finite upper
bound. Check that the displayed precision encloses both endpoints.

### 57.26 BD-200 Replay a captured response through outage and restoration

Rebuild an admitted release from the retained archive, run semantic validation and restore the committed
store without network access. Compare body bytes, rights, both clocks, status and query results before and
after restore. Plant HTTP failure, changed columns and lease expiry independently. Distinguish
unavailable, quarantined and expired. Check that a denied export writes no restricted payload.

Match URI, record id and capture time to two responses at one address. Verify decoded body and archive
integrity separately.

Restore while a newer capture is incomplete. Demonstrate that a reader observes one complete release and
can explain why the other was withheld.

Check set equality of source record keys plus multiplicity and a per-key content digest. Equal row counts
and matching unordered body hashes cannot detect swapped keys.

### 57.27 BD-201 Reject a mixed or incomplete candidate before promotion

Run the documentation commands, allowlist and dependency checks on a clean checkout. Verify reviewer
identities, denied sealer access, signed filing and runner records against an independently selected
candidate. Replace one record with a valid older one, omit one mandatory arm, change an input and expire a
reviewer authorization. Refuse each change before counting it. A development key cannot qualify a
candidate.

Check key rotation at authorization expiry. Withdraw a dependency of a valid new record. Invalidate
exactly its descendants.

Replay an exit-zero transcript with a duplicated success replacing a failed step. Require an identified
missing step before any record is signed.

Compute the expected invalidation set independently by transitive reachability on a small diamond. Verify
a shared descendant invalidates once.

### 57.28 BD-202 Recover an authorized effect and reconstruct the earlier forecast

Use a decimal-string quantity beyond JavaScript safe integers. Register an admissible forecast, lose the
reply after ledger admission, restart the writer and reissue the same occurrence. Require the same receipt
and a single census entry. Score only after the resolution cut. Change the payload and expire the mandate
on separate attempts. Both must fail without revealing the original receipt. Earlier claims retain their
original basis.

Separate event, admission and resolution times. Race two retries after restart and compare event ids and
authorized receipt bytes.

Crash between receipt persistence and reply. Verify an expired actor cannot query the occurrence through
error details or timing metadata.

Enumerate legal interleavings of the small retry history. Every observed reply must fit a serial order
with one admissible effect and preserved real-time precedence.

Resolve a 110 median and a 100 baseline against the same 100 observation. Compare monitor and
leaderboard before and after a second 130 baseline, then vary the resolution of the original baseline
alone. Preserve the +10 on the clean pair, withhold both ambiguous or mismatched comparisons and
verify that changing registration order never changes a verdict. Replay at the earlier cut.

### 57.29 BD-203 Complete the quote and refusal tour from a clean directory

Begin with bare triage, use robot-docs to find units, local packs and the special-waste quote, and run
every suggested recovery. Check the one-second triage budget. Exercise the 8–20 year flip at 7 percent and
the separate outward-rounded ticket fixture. Compare only common inputs. Bind the active KA revisions.
Swap the local pack after quoting and require a provenance failure. Check every trace step including the
independent calculation.

Copy a suggested argument vector including a path with spaces. Test both endpoints and the tie. A human
action must explain what to do.

Exchange two same-sized unit packs with different digests. Reject replay even when the rounded ticket
answer matches.

Bracket the break-even root by the adjacent representable inputs. Test both inequalities using unrounded
present values and treat a rounded tie separately.

At zero discount the $85/st counter only breaks even. Verify that the first strictly profitable
cent is $85.01. At 7% check $61.77 and $61.78. Reject a suggestion to measure life when changing life
cannot affect the decision. Inject a missing determination in the preview and follow the emitted remedy.

### 57.30 BD-204 Follow a Texas and California site from source to agent decision

Use a real retained Texas site and a California site at one cut. Retrieve them by search, read their sets,
owner, paths and contradictions, then export the cards. Reconcile each retained or excluded member to the
dated source. Change one permit, unit or ownership date and demand a visible difference only on eligible
cuts. Record the affected site's decision, even if the population median is unchanged.

Check a transfer exactly at the cut and one later. Distinguish operator from parent and keep unresolved
candidates visible.

Compare blocked and authorized exports field by field, including notes and filenames. No restricted row
may escape through diagnostics.

Enumerate admissible memberships for one disputed set. The reported interval must include every feasible
site total without combining incompatible assignments.

### 57.31 BD-205 Reproduce the M0 demonstration from a fresh installation

Using only the admitted checkout, registered input inventories and help, repeat the pilot, quote and
receipt on a new data root. Require the printed command to reopen each artifact on another authorized
machine without private author configuration. Compare independent verification with the gate view.
Distinguish missing evidence from a failed rule. Keep every unqualified surface visible, including any
outstanding MCP conflict.

Use the installed entry point from outside the checkout. Repeat the printed action before and after
import. Reject any author path.

Repeat under a second locale and working directory with networking disabled. Compare typed payloads
excluding only declared run metadata.

Compare normalized results from two cold and two warm runs. Show raw timing, machine class and cache state
separately. Use the registered sample size for any latency claim.

### 57.32 BD-206 Conserve custody, moisture and carbon through the monthly reader

Parse the same 200 rows in two orders, apply one correction, split a load across placements and carry
water and degradable carbon into the gas inputs. Reconcile wet and dry bases to the pinned material
bundle. Detect equal and opposite bucket errors despite a conserved aggregate. Reject a stale pack, an
unapproved profile and missing density. Keep unresolved fractions explicit.

Check dry, saturated and unmeasured loads separately. Correct one load once while preserving earlier cuts.

Offset water errors across two cohorts. The downstream gas feed must fail its per-cohort reconciliation
even at equal annual mass.

Apply a signed incidence matrix to load flows for an independent residual per node, date and material.
Compare the full vector before summing.

### 57.33 BD-207 Price a route change after labor, fleet and churn constraints

Price one service territory under the current and disposal-cost baselines. Compare a proposed lift
deletion with the actual downstream schedule, relief driver, vehicle availability, contract remedy, churn
and external contribution. Set the spare truck unavailable and move a stop across the hours boundary.
Recompute the witness. Change internal transfer prices alone and require zero consolidated change.

Enumerate two stops and two drivers. Cross the hours limit by one minute and identify the first infeasible
leg.

Replay a facility closure during dispatch. Count extra travel and overtime exactly once even when two
affected stops share the detour.

Compare consolidated value against the best feasible enumerated schedule under identical obligation and
horizon assumptions. Report the witness and opportunity loss.

Replay BD-239 exactly, then temporarily tighten the gate window. Match the stop sequence, number and
time of every dump, weight at each leg and external cash. Repeat with the optional stop first.
Check the production kernel's timing on the boundary and on an interior case on the same runner.

### 57.34 BD-208 Reprice one load when the binding disposal constraint changes

Route the same approved load through transfer, recovery and disposal with dated cell, gas and closure
consequences. Switch lifetime to annual capacity and solve both perturbation directions. Compare the band
with a small exhaustive allocation including rejection. Test a kink, exhausted capacity and missing AUF
state. Detect pricing scarcity twice and treating recovered tons as landfilled.

Test two bids for the last cell unit. Report both sides of the switch with a named feasible allocation.

Remove a single permit after allocation. A cached quote must fail revalidation before dispatch even when
remaining tonnage is positive.

Use adjacent feasible finite differences for both increments and decrements. At a discrete jump report the
actual change, never extrapolate from a local multiplier.

Check a certified small annual-cap case separately from the full scope of the optional solver.
A failed cap does not waive the certified M1 quote. If its certificate is unavailable the exit
remains unmet. Test an interval flipping exactly half the eligible twin cards and then one more.
Only the latter triggers the interval kill. Neither result licenses an uncertified point value.

### 57.35 BD-209 Reproduce a held-out scarcity ranking from the review bundle

Predeclare 20 markets, freeze the MI or NC holdout and reconstruct dated catchments from the pilot bundle.
Carry every unknown, contradiction and exclusion. Compare with the GHGRP-only baseline and refuse private
competitor inputs. A changed geometry digest must invalidate the right comparison. Reopen the report
without access to the author store and test the publishing-state fallback.

Hand-check a tie, an abstention and a reversal against the roster. A renamed outlet supplies no
independent corroboration.

Clone one source into two differently named feeds. A shared provenance root cannot increase confidence or
fill the held-out sample.

Keep 20 market blocks and all 190 pair outcomes. Recompute the registered lower bound by its prescribed
method. Use leave-one-market-out influence only as a sensitivity diagnostic.

### 57.36 BD-210 Challenge the scorer with paired policies and a small exact world

Freeze a policy before drawing a sealed world. Run the same shocks through the exact oracle, full event
calendar and accelerated bridge. Compare terminal obligations and joint continuation under the same
numeraire. Permute evaluation order, cross a bridge boundary and rerun. Force one underpowered comparison
and one value reversal outside the certified error bound. The first stays pending and the second
invalidates promotion.

Enumerate a two-period case. Price a policy that improves immediate cash by leaving an unserved
obligation.

Pair each planted exploit with its legitimate counterpart. Reject an implementation that earns a pass
merely by refusing both.

Cut at the first action as well as inside a period. A $1 expense at time zero must reduce enterprise
value by $1 under both discount curves. An opening cash balance and debt draw must create no operating
gain. Repeat a cash-neutral transfer with its two postings in reverse order.

Check the difference of paired returns draw by draw. Bound decision error by the sum of both approximation
errors. Overlap cannot certify a strict ordering.

### 57.37 BD-211 Run the commercial season from discovery through workpapers

Run a fresh agent from the discovery index through the first six levels and a Commercial season. Preserve
the original objective, policy diff and KA selection. Make two desks compete for one cell. Replay the
winning intent across a lost reply and reconcile it to the service witness and fold. Quarantine a corrupt
receipt. Re-score all 40 recorded variants with no credit on indeterminate choices.

Shift one accepted job across periods and keep its pricing basis. Show the desk denied the last cell an
authorized alternative.

Withdraw one approved intent between schedule and admission. Independently check both the resulting
physical state and workpaper entries.

Verify conservation of both resources and external cash using separate signed flows. Every internal price
change must cancel at the consolidated boundary.

Replay §4.2 in order for FL-1. From discovery alone, locate the baseline, compare adjacent price
changes and churn, and follow both an undercharge and an overcharge through the cash estimates.
Compare equal lost volumes clustered on one truck and dispersed across routes. Demand a timed
schedule before removing a day. Freeze the policy, inspect the paired receipt and recover the
event attribution on training data. Report the extra blocks required on an underpowered comparison.
Withhold held-out detail and keep the release disabled until GATE-SEAL-02 passes.

For FL-2, move the same approved profile from an abundant site to a short-lived cell, then bind
the annual cap. Reconcile the §4.3 quote to the binding constraint and the changed cell schedule.
Show that the ability to quote does not confer authority to place the load.

### 57.38 BD-212 Prove the read-only ticket path on a portable export

Pass the synthetic ticket month through the owner preflight, Rust connectors and quickstart. Reconcile
shared loads, corrections and unmatched keys by distinct native observation. Record unsupported fields.
Snapshot source bytes before and after. Change a row under the same filename and require the saved
inspection to fail. Keep field approvals false.

Check unit conversion and many-to-many joins. Each scale observation contributes once to the native total.

Fail midway through parsing a portable file. Confirm no partial preflight is reportable and a corrected
rerun has no duplicate observations.

Compare native totals with inverse-multiplicity weighting on the expanded join as a diagnostic. Count
unmatched records separately before drawing any inference.

### 57.39 BD-213 Check the dated field decision against the four-decision review

Check the real request and first-sample dates against the owner records. Keep real runs private. Compare
the four reference decisions within their declared error budgets using the authorized evidence. Exercise a
missed deadline, a late receipt and withdrawn consent. Preserve a useful synthetic result with no operator
claim. This follow-up never delays an exit.

Test both deadlines and their adjacent dates. Verify the signed reason for withdrawal. Silence cannot
authorize a sample.

Simulate a late but otherwise complete consent file. Keep the missed decision in history and prevent a
retroactive field label.

Propagate declared interval bounds through each decision. Report ambiguous cases separately and retain the
four-decision denominator even when consent limits access.

### 57.40 BD-214 Replay the frozen forecast and terminal score without leaking truth

Freeze forecasts before draw, compare keyed arrivals against full resolution, and run the later exact
oracles through absorbing outcomes. Change a hidden future without changing the observable prefix. Compare
every released transcript field and check the information budget. Withdraw one failed capability
transitively. Reopen the unaffected result and verify the timestamp predates its target.

Reorder unrelated arrivals and preserve keyed draws. Test one decision at release and one just before it.

Compare transcript lengths, refusals and exposed timing buckets after the hidden change. Flag a leak even
when numeric answers match.

Condition on the observed prefix. Couple runs on their revealed random keys and compare all prefix outputs
before any post-cut scoring. Isolate the first divergence.

Cross the opening cut with a cash payment, a balance already held and a signal that arrives after
commitment. Repeat at the decision instant with the declared event order. The late signal cannot
change the committed action. Recompute OR-WST-07 and 08 from the event times in §57.70. Require
identical value for the whole history and its two consecutive segments with the same discount curve.

### 57.41 BD-215 Carry one incident through emergency authority and covenant cure

Combine a storm, blocked outlet and covenant breach. Use only the allowed emergency set and compare acting
now with a delayed measurement. Reconcile water stocks, incident costs, cure deadline and continuation.
Advance the observation one day past the deadline. Detect unavailable cures and concealed obligations.
Repeat after a crash at the admission boundary.

Compare the last lawful emergency action and first unauthorized action from the same pre-incident state.

Replay the emergency with an expired delegation. An action still technically feasible cannot reach the
ledger under that delegation.

Enumerate the tiny contingent decision tree. Compare the value of waiting net of measurement cost and of
forfeiting any cure that expires during the delay.

### 57.42 BD-216 Reconcile recovered materials with service and attribute claims

Pass a mixed load through right-sizing, a binding baler, two-scale scrap settlement and organics
diversion. Reconcile residue, water and cash with material versions and dated credit rules. Substitute a
stale pack and double-claim a retired attribute. Test a zero-price residual fraction. Preserve local work
when upstream parity or submission is withheld.

Hand-reconcile a bale with tare at both scales and costly residue. Attribute ownership may differ from
custody.

Reverse one scale correction after settlement. Verify the affected attribute cannot be sold twice through
a second outlet.

Apply separate conservation equations to mass and to serialized attributes. Include explicit losses,
outstanding claims and retirements. A balanced mass equation cannot prove eligibility.

### 57.43 BD-217 Audit a cross-border catchment after an ownership or permit change

Compare a US and Canadian catchment before and after a permit event. Rebuild owner relationships,
time-dependent vehicle-legal paths, gas observations and correlated regional life. Measure false and
missed links on the sampled frame. Inject a false merge, a route restriction and a remote observation from
the wrong epoch. Neither a catalogue row nor an event may certify capacity or legal clearance.

Check a time-zone crossing, renamed subsidiary and missed link. Include hard negatives in the review
frame.

Close a border link partway through a trip. Rebuild reachable supply at the effective time without
changing earlier evidence.

Estimate linkage error against the sampled frame with the design weights. Keep unsampled strata
unidentified. Compare correlated and independent shocks with equal marginals.

### 57.44 BD-218 Reconcile a municipal bid to public cost and rates

Run the residential rate journey over the full term. Compare in-house, franchise and open-market service
on the same basis. Reconcile revenue requirement, determinant forecast, clause dates and remedies to
consolidated cost. Perturb demand, escalator timing and contamination. Plant prohibited price information
and correlated proxies. Require the market wall to deny the affected comparison.

Shift escalation across renewal. A zero billing determinant must expose the unresolved allocation.

Reintroduce a barred signal under a second column name and through a derived feature. Identify the
affected published comparison.

Independently discount the dated cash schedule. Reconcile the rate solution back to required revenue at
the same horizon, residual value and rounding basis.

### 57.45 BD-219 Test tenant isolation and cash attribution on shared routes

Replay two compartmentalized operators with shared trucks and distinct customer tokens. Reconcile
proposed, billed, reversed, collected and incremental net amounts. Compare naive, exposure-aware and
negative-control estimates under a known assignment. Test tenant substitution, late credit, changed
evaluator and revoked consent. Stop the affected claims and keep synthetic drills runnable after a missed
sample.

Follow a disputed invoice through partial credit and late collection. Match incremental amounts to the
exposure period.

Use the same native id in two tenants. Verify absent cross-tenant rows in counts, failure details, caches
and downloadable reports.

Construct connected components of the shared-truck exposure graph. Test the assignment design by
enumerating allowed reallocations on a tiny case. A single connected block is no independent replication.

### 57.46 BD-220 Reconcile post-exit liabilities under a joint physical shock

Run a site through settlement, gas capture, leachate storage and a delayed incident. Fund a lawful exit
and compare with concealment and abandonment. Reconcile physical requirements, provision, collateral and
assurance independently. Change one storm cluster and observe the downstream treatment requirement. Test a
shared facility outage and verify each consequence enters consolidated value once.

Check the first overflow after an outlet closes. Preserve mass, remedy date and cash schedule through
ownership transfer.

Move a discharge into the next scoring horizon. Check physical carry, accrued liability and cash timing
independently.

Trace one joint shock through a common event tree. Check conditional losses against branch probabilities
and avoid summing separate worst cases as though simultaneous.

### 57.47 BD-221 Replay accounting changes through the labelled boundary stub

Reconcile the same operating events on both accounting bases across one pack effective date and one
estimate change. Exercise the labelled external stub, interrupt only its own Worker after acceptance and
retry from the recorded outcome. Compare covenant timing, cash and receipt identities. Reject stale pack
and duplicate occurrence. Stub outcomes cannot attest to real posting.

Contrast an estimate revision and a prior-period correction on identical cash flows. Reopen both sides of
the pack change.

Return an ambiguous result after acceptance. Require status resolution or explicit unknown outcome before
any second attempt to post.

Reconcile opening balance plus signed movements to closing balance per account and period. A zero net
trial balance cannot clear offsetting classification errors.

### 57.48 BD-222 Run the five-season company through both agent projections

Run levels 1–12 with sealed evaluation, portable policy and real CLI calls.
Compare the authorized MCP projection on identical requests, exact decimal values, typed flags and errors.
Make the agent select a measurement and a contingent intervention. Compare frontier, evidence impact and
benchmark with the same untouched baseline. A missing projection or failed cap must produce an explicit
withdrawal and working retained path.

Compare omitted fields, explicit zero and a quantity above the safe integer range across projections.
Match action authority too.

Inject a timeout after admission on one projection. Read back on the other with the same authority and
check exactly one action.

Enumerate a small feasible frontier. Reject a dominated choice under identical constraints and verify a
widened uncertainty interval never creates unsupported dominance.

Exercise both dimensions of §55. Run a Year for each of FL-1 through FL-5 with its own Charter,
roles and mandates. Across the suite require Dispatch, Cell, Commercial, Franchise and Airspace
at their §42 horizons. Reconcile the Year to the longer commitments and the separate LiabilityTail
evaluator. A single company run in five seasons cannot stand in for the five companies.

- FL-1 loses its own disposal outlet. Keep serving its collection contracts or account for the breach.
- FL-2 changes the last placement date. Reconcile gas rights, aftercare and assurance through closure.
- FL-3 loses its purchased slot. Buy another feasible slot or refuse the schedule. Never dispatch
  a counterparty's assets or earn that party's margin.
- FL-4 loses billable volume. Reconcile rates and reserves to public cost under all three §4.4 options.
- FL-5 loses a buyer. Rebalance recovered grades, inventory, rejects, freight and external receipts.

For each case replay the retained alternative and trace the first changed decision to its witness,
the owner's cash or service objective and a lasting state change. Remove one company and one season
in separate mutations. Neither incomplete run qualifies.

### 57.49 BD-223 Audit prospective forecast scoring after public release

Replay the externally anchored top-100 tape on its dated release. Count missing targets and unmatched
identities, show scores by registration vintage and preserve the original denominator. Plant a late
timestamp and a retrospective substitution. This review reports the score without a threshold or any
effect on milestone admission.

Score a split site, unresolved identity and late target. Preserve every original registration and its
resolution mapping.

Remove a hard-to-score market after publication. A subset score must identify the original missing members
and cannot replace the frozen result.

Report coverage and conditional loss together. Bound unresolved binary outcomes once as all misses and
once as all hits without assigning invented labels.

### 57.50 BD-224 Stress the capital portfolio through the read-only cockpit

Replay a portfolio under an acquisition remedy, outage, funding constraint and simultaneous physical
stress. Reconcile public obligations, rights and assurance to the consolidated downside frontier. Apply
the recorded hazardous-scope decision. Compare the cockpit to each underlying envelope. Deny an attempted
write and repeat under a withdrawal. No screen may certify legal clearance.

Cross the borrowing limit by one monetary unit. Explain the first excluded investment and bind each
display to its receipt.

Withdraw one displayed financing option and exercise a saved link. Stale cockpit state must fail closed
before it can influence a new decision.

Solve a tiny constrained portfolio by enumeration. Compare selected downside and feasibility with the
exact frontier including mutually exclusive remedies.

In FL-6 swap remaining life across site tiers while holding total airspace fixed. Price the lost
access and deferred investment per tier, apply the remedy and test the wall against the withdrawn
owner's observations. The portfolio average cannot substitute for a site decision.

In FL-7 operate an admitted non-hazardous asset through a Cell decision. Leave the adjacent
hazardous asset at Node or Catalogue under the default scope. Retain permitted observations,
refuse operations there and check the still-usable non-hazardous option after each failed cap.
Require a separate recorded scope decision before exercising any expanded role.

### 57.51 BD-225 Re-evaluate a learned intervention after a held-out incident

Compare the trained and unchanged policies on unseen shared-route blocks. Replay advanced flight-school
interventions through organics, C&D and a battery fire. Reconcile throughput, contamination, interruption,
cleanup and delayed demand. Separate training selection from the final estimate. A placebo intervention
must not generate lift and a breached safety constraint must prevent promotion.

Keep a single unsafe route visible despite lower average cost elsewhere. Identify the missed intervention.

Reuse a training block under a renamed route. Reject the overlap before inspecting lift and keep the
evaluation set sealed.

Use paired held-out block differences and the registered uncertainty rule. Count assignments independently
of trips. If the design lacks support, retain the unresolved verdict.

### 57.52 BD-226 Reproduce the complete company decision from customer to posted books

Start with the original service occurrence. Carry its material passport, constituent liability, ownership
transfers, beneficial-use decision and circular public value to the consolidated transformation network.
Replay five seasons through a pinned external accounting Worker. Match all three posting answers, totals
and receipts to signed workpapers. Refuse a wrong pin or lost occurrence. Verify the independent workpaper
path on recorded bridge failure and deny all posted-book claims in that state.

Split a service occurrence across two destinations, transfer title mid-period and return one fraction.
Trace the final statement to both physical records.

Interrupt posting after external acceptance. Recover by occurrence id. Compare the workpaper fallback
against the same physical history and flag ambiguous external outcomes.

Check per-occurrence double-entry residuals and physical flows before consolidation. Reverse traversal
from every posted line must reach the exact authorized source set with no orphan or double use.

### 57.53 BD-227 Make the F3 verdict and risk curve independent of row order

In fwaste-ingest's evaluate_f3_gate_twin_01, validate 20 unique nonblank IDs and sort by the exact
UTF-8 market ID before parsing pairs, drawing positions or emitting ordered fallback lists. Define indexes
by the u64 remainder before converting to an array index. Preserve both kill policies, all 190 point
comparisons, the 200 market resamples, seed 0x00F3000120261203, sorted indices 9 and 190 (zero based),
inclusive limits, empty and abstaining markets, and the GHGRP-only comparator. Do not retry a borderline
sample. A stable diagnostic alone confers no publication authority.

Use IDs 01 through 20, ranks 1 through 20 and life intervals [4+3i,6+3i] years for zero-based i. Exchange
the first four adjacent pairs of intervals and reverse the baseline. Mark the last six markets MI holdouts.
Four wrong out of 190 used to yield 3/58 versus 9/182 after moving the last row to the front. Require
3/58 in both and the same fallback bytes. Test all 20 rotations, 190 swaps, random shuffles, an empty
market, equal ranks, touching endpoints, duplicate IDs, a missing holdout and recovery from valid input.

Sort determined pairs by descending interval separation alone. Extend each quartile through the final
equal-margin pair and coalesce repeated endpoints. On two groups of ten with five ranks exchanged across
groups, require one point at 100/190 coverage and 25/100 wrong. Vary outcome labels at fixed eligibility
and margins. The selected sets must remain identical. Preserve old reports as historical artifacts.

### 57.54 BD-228 Bind a regional claim to its predeclared roster and holdout

At the review boundary, bind a versioned, independently timestamped pre-label commitment to canonical
market IDs, membership and order, state and publishing flags, source vintage, MI or NC holdout identity,
eligibility rule, cut, catchment and geometry digests, and the predictor and baseline definitions. Bind the
fixed-width index rule, seed, draw schedule digest, replicate count, quantile convention and kill policy.
Before labels arrive, bind the realized intervals, typed empties, unmatched counts, baseline values,
units, bases and as-of source cells by stable ID. Use the canonical ID sequence independent of file
order. Reject a one-endpoint edit even if every ID, input date and algorithm definition still agrees.
Held-out ranks arrive separately. Check the original receipt against a trusted earlier cut before joining
by exact ID. Never derive the expected receipt from the candidate being verified.

Keep raw file digests distinct from the permutation-invariant semantic digest. Export all 190 dispositions,
typed empties, retained unknowns, realized draws, bounds and applicable fallback for offline review. An
unbound local evaluation is diagnostic only. Exercise a valid dated join and reject a renamed, swapped,
missing or repeated identity, a false holdout flag, changed geometry, a changed draw, late authorization,
or a label present at freeze time. Restore the original bundle and replay without the author store.
On missing evidence withhold the claim, use the registered refusal and next action, retain prior versions
for inspection and never convert a protocol failure to a scientific failure or a passing cap.

### 57.55 BD-229 Replay the market bootstrap from exact pair multiplicities

Build the reference on the same canonical roster and tie policy as the candidate. For each draw of 20
IDs let c be the multiplicities. Give each distinct pair i < j weight c[i] times c[j]. The denominator
must equal (400 minus the sum of squared counts) divided by two. Skip same-ID copies. Keep the frozen
190 for point coverage. Compute agreement over determined copies and wrong order over all distinct-ID
copies, with the specified zero-denominator behavior. Compare integer counts before rounding every
replicate. The two occurrences can be chosen independently in exactly that many ways.

Compare the plain double loop and cached table on five families (four inversions, a single tie class,
missing estimates, tied ranks and all empty), 20 rotations each and every single swap of the first.
Require all 58,000 replicate triples, both quantiles and normalized report bytes to agree. Include an
all-one-ID draw. Benchmark only this change in alternating order on one native worker with warmup,
100 samples, peak memory, revision and compiler flags. Target p50/p95/p99 ratios at most 0.8/0.9/1.0.
Allow one 250 ms comparison with 8 MiB extra memory per diagnostic. On mismatch, overrun or no native
benefit keep the direct loop, retain the first divergent draw and report the negative result.

### 57.56 BD-230 Count the exact bootstrap law for clustered and disjoint reversals

Construct two all-determinate rankings of 20 markets with exactly four errors. Reverse four disjoint
adjacent pairs in one. In the other move the first market past the next four. Treat the markets as the
sampling units. Both fixtures have 186 correct of 190 but the dependence differs.

Count all length-20 strings with replacement using integer masses. For each added ID with c copies among
u existing positions multiply by C(u+c,c), add C(c,2) to duplicates and count products across error edges.
Retain the hub count through its last leaf. Divide errors by 190 minus duplicates, or use zero if empty.
Check total mass 20^20 and the first value with cumulative mass at least 95%. Expect 1/20 for the matching
and 1/15 for the star. Compare every histogram bin to brute force on two through six markets. Reject an
unsupported graph, an indeterminate comparison or an inconsistent error count. Preserve a zero-error case.

This offline diagnostic tests the inference implementation. It must never override the registered 200
draws or claim field coverage. Stop at 25,000 states per layer or five seconds, report unavailability and
keep the gate unchanged. Verify that identical error counts do not erase sensitivity to shared markets.

### 57.57 BD-231 Compare Texas review choices by distinct disagreements reached

Use the tracked P02-SB-landfill-identification/tx_joined.csv at the 20261130T2200Z cut with SHA-256
789a0ab334809e4ea82fa148a4265b13a75405b3e392603dc554227d6c24a8a4. Keep open A/B rows without a shared
permit. Check unique facility IDs and positive state remainder s. Reconstruct g in short tons as
(capacity_t minus g_cum_t_asof) / 0.90718474. Keep two negative records visible for mandatory review.
For the other 52 count a distinct disagreement only when the two signed differences have opposite signs.
There are 172 among 1,326 comparisons. This is site QA, separate from the regional sample.
The negative rows are 1007276 and 1007894. The gap order begins 1006538, 1002514, 1003044.
Verify the unique optimal triple 1002514, 1006465, 1006817 by ID as well as by edge count.

With one, two and three additional equal-cost reviews, compare largest absolute relative gaps, static
degree, greedy new incident edges and enumeration. Tie by ascending ID. Reconcile bit unions with direct
edge membership. Expect gap reach 2/24/26 and optima 22/42/60. Check 22,100 triples and their unique winner.
Test duplicates, missing values, ties, permutation, overlap and stale digest. Cap at 64 eligible sites,
three choices, 25,000 subsets per budget, 100 ms and 4 MiB working storage for the search. On exhaustion
or mixed costs omit the optional recommendation and optimality claim. Keep all rows in their source
population. Touching an edge proves neither resolution nor monetary value.

### 57.58 BD-232 Certify the smallest review cover and stress its stability

Sort the nonnegative Texas balances by reconstructed remainder, state remainder, then ID. A longest
nondecreasing subsequence on state remainder leaves no reversals. Return its complement and a partition
by longest subsequence length ending at each site. Members of one part must disagree pairwise, so at most
one can remain unreviewed. A separate checker must verify every edge is hit and every part is a clique,
with complete unique membership. Expect 21 independent sites and 31 covering all 172 disagreements.
Reject a forged witness, an omitted endpoint and a duplicate. Compare against all subsets on tiny tied
and disconnected examples, including no conflicts.

Widen each balance independently by 0, 5, 10 and 20 percent. Count only strict opposite separations of
both intervals. Preserve the original cohort, mandatory negatives and original three choices. Also
re-optimize at each width under the same search limits. Expect 172/116/87/48 certain conflicts and
60/58/56/40 reached by the original optimum. At ten percent the gap rule reaches 24. These widths are
stress assumptions. Withdraw the certificate on changed inputs or incomplete verification.
Recompute the first choice at each width. At 5% and 10%, 1002514 and 1006465 tie. At 20%, 1006465
alone wins with 15. A cached nominal winner cannot satisfy this test.

### 57.59 BD-233 Replay a near-threshold ranking through both cap policies

Run the real mirror evaluator and offline verifier on the same sealed roster, then permute the serialized
rows and compare normalized evidence and fallback digests. Retain distinct raw file digests. Independently
recompute all 190 pair dispositions, each resample's denominator and wrong count, indices 9 and 190,
and every equal-margin endpoint. Test the four-error matching, four-error star, one large tie group,
a genuine pass, the narrow-trigger non-kill and the publishing-state fallback. Reopen a prior receipt.

Change only an ID, holdout date, geometry digest or schedule. Reject before publication and recover by
restoring the pin. Check both supported and withdrawn queries. Distinguish an invalid run from a valid
scientific miss. A diagnostic exact tail or speedup must never promote the result. Compare the held-out
pilot separately from synthetic fixtures. Fail on a drifted cap decision even if totals are identical.

### 57.60 BD-234 Check that a Texas evidence review cannot displace an active decision

Rebuild the Texas subset from the pinned join, reproduce all edge sets, the three review choices and
the lower and upper witnesses in a second reader. Mutate a permit, row order, digest, cost, negative
balance and one-to-many identity. Reject stale witnesses, retain unknowns and restore a valid cut.
Check the California pilot still replays and that no site was filtered from either source population.

Insert a high-volume reversal with no live decision beside real acceptance, liability and capital tasks.
The diagnostic must never displace any active task, duplicate evidence credit, or change the published
ranking. Preserve R07 net EVSI, regret and heuristic tiers and GATE-TWIN-06's nine negative sites plus
the 70 lb/cy case in the top 20. The two retained Texas negatives are a different cohort. On timeout
withdraw the extra view and compare the incumbent queue byte for byte.

### 57.61 BD-235 Price a decision-changing lifetime observation on the E124 card

Recompute the E124 decision independently from 100,000 short tons yearly for five years, price 45,
variable cost 5, density 0.40 st/cy, displaced contribution 32 per cy and rate 7%. For integer life t
from 8 to 20 and d=100/107, N(t) is four million times the sum of d^k for k=1..5 minus forty million
times d^t. Compare the actual quote endpoints. In each feasible report cell minimize the maximum of
accept regret max(0,−N) or reject regret max(0,N) over its years, then take the worst cell. Retain exact
fractions and enclose cents outwards. These are deterministic loss bounds, never expected savings.
Use an independent arbitrary-precision oracle. Year 20 exceeds a single i128 fraction. A checked or
factored implementation must handle the standard profile, enclose the exact endpoints and refuse
unsupported precision without silently rounding to a decision or adding an unapproved dependency.

Enumerate all 14 cuts after years 7..20. Only the cut after 13 matches a perfect observation. Require
worst regret about $6,064,030 without information, $888,100 with a ±1 year report, $1,902,949 with ±2
and no benefit at ±6. Include every feasible integer report even outside the life set. Price a duplicate
at zero incremental gain. Test zero rate, no flip, a tie, infeasible and unsupported bounds and changed
density. A mixed-sign cell cannot authorize an action. Keep the original quote indeterminate with no
action, λ uncertified and the human approval boundary intact.

### 57.62 BD-236 Value complementary measurements and stop paying for duplicates

Include the empty portfolio. Enumerate feasible signals jointly over shared latent states before seeing
any outcome. Charge acquisition, delay and disruption once. Compare net reduction in worst regret without
inventing probabilities. Prefer fewer purchases on ties, then stable IDs. A dominated report, missing
authority, unsupported error model or nonpositive net improvement must never trigger a purchase.

Challenge a greedy planner on all 169 combinations of E124 integer life 8..20 and common bias −6..6.
One instrument reports life plus bias and a calibration reports bias. Either report alone leaves the
full worst regret because at least one cell still spans both endpoints. Together they identify life and
reduce residual regret to zero. With a $1,000 cost per signal, choose neither with budget one and the pair
with budget two. A cloned reading adds no information. Test a joint cost equal to the full reduction,
a stale calibration and a second density state that invalidates the apparent separating threshold.

The example is a diagnostic alongside the required survey, scale recalibration and composition audit.
Retain the joint density latent and no-purchase option. Bound the small search to two purchases, 1,024
cells, 100 ms, 4 MiB extra storage and one attempt. On exhaustion disclose unavailability, retain the
quote and do not suggest a purchase. Require independent exhaustive verification of every cell.

### 57.63 BD-237 Challenge the measurement planner on fresh worlds and stale evidence

Replay E124 and a density-sensitive counterexample through the quote, measurement and evidence-impact
surfaces. Match exact cut, signal, cost and regret tables. Include the biased-instrument pair, duplicate
lineage, a useless measurement, changed vintage and unsupported signal. Verify old cuts reproduce and
only affected decisions change. Keep the Texas review heuristic out of acceptance economics.

Freeze the policy, loss horizon, costs, one-sided method and sample size before observation. Derive n
from measured paired pilot variance including pilot uncertainty. Under ADR-GYM-14 seal fresh blocks per
principal family, assign lifetime α_i = 0.05/[i(i+1)] predictably and also enforce the registered lower
bound. Reject a revealed block reused under a renamed policy or account (FWASTE-REF-614). No optional
stopping on fixed-sample bounds. Test survey, scale and composition choices
with a two-measurement budget and joint density uncertainty. Compare realized loss against annual survey
on the same at least 200 held-out worlds. Require paired improvement LB95 above zero at the registered
sample size and no purchase where nothing changes the decision. Never count the 169 diagnostic states
as held-out worlds. Check response to an expired authorization, missing world, duplicate world, leaked
future observation and exhaustion. Recover with the sealed inputs. On a failed cap record planner
withdrawal and verify the quote and manual evidence path still work.

### 57.64 BD-238 Separate the E124 break-even price from a profitable counteroffer

The closed-form CLI and the site's WebAssembly engine share the quote. A customer offered a cent that
only breaks even must never be told that every admissible state earns money. Keep D.6's first price
with worst net present value ≥ 0. Compute the first price with worst net present value > 0 separately.
Check both prices and each predecessor against the unrounded worst case. Use checked amounts in the
declared currency quantum. Refuse unsupported precision or overflow with an actionable explanation.

Use the supplied E124 profile, 100,000 short tons each year for five years, cost $5/st, density
0.40 st/cy, displaced contribution $32/cy and life 8–20 years. At zero rate $84.99 loses $5,000,
$85.00 ties and $85.01 earns $5,000. At 7% both prices are $61.78. Test the adjacent cents.
At zero rate with density 0.40–0.80 and price $70, lifetime cannot resolve the choice. Identify the
controlling dimension. Omit missing roots and unsupported cost rankings. Keep the recommendation
empty on an indeterminate card, the shadow value uncertified and all eight claims false.
Rebuild the site engine through the pinned toolchain. Keep the browser and CLI on one calculation.

Verify the other side of the band as well. The highest price guaranteeing a loss is strictly below
the best-case break-even price. The UI must never label the tie a loss. Test the shared URL, static
render, interactive dial, map edges, display advice and the CLI against the same decimals. A rounded
life threshold is for display only. If the admissible lifetime is constant, or the only root is an
endpoint with a tie on one side, do not promise a separating measurement.

For price p, variable cost c, term n, density d, displacement v per cy and life T, compare
(p − c) d Σ[k=1..n] (1+r)^(T−k) with n v. All cancelled factors are positive. Use exact comparisons
in the reference. A one-year contract with T = 1 at 7% and d = 0.40 still ties at $85.00. Rounding
the two present values separately can lose this equality. Test T = 0, r = 0, the refusal at v = 0
and the longest supported term. A bound that includes zero proves neither strict sign. Report no
strict loss price if none exists on the positive cent grid. Recheck the verdict at the suggested price.

### 57.65 BD-239 Enumerate the smallest paid stop that forces a second dump

The collection team needs a counterexample to average-cost pricing before the season works.
Implement a tiny independent reference under tests/e2e. Use exact time, money and mass, a commercial
truck, one mandatory pickup, one optional pickup and a named gate and cell. Start and end empty.
Enumerate both stop orders and every allowed dump position. Test equality at payload, then add a
single scale quantum. A load may never exceed either the declared legal or volume limit. Require
an actual unload before returning to the depot. Retain the route, arrival, service, wait, disposal,
crew, fee, measured tickets, cell debit and net external contribution for each feasible alternative.

Compare serving the proposed stop with leaving the original service intact. Change the detour,
close the gate a minute early and change only an internal transfer price. Expose the first infeasible
leg and the option to decline. Replay the selected movements through the custody and occurrence
code. Verify zero micrograms of unexplained mass and no duplicate credit on retry. Keep this tiny
case synthetic and read-only. BD-073 must replay it against the production insertion witness. BD-207
must use the same inputs with real resource constraints. Retire any stand-in calculations from the
agent path. Keep the independent enumerator as a test oracle.

Make KA-WST-22 and 24 concrete. At 08:00 leave the yard for two accounts at one address, ten
minutes away. The 8.850 st mandatory stop takes 15 minutes. The $38 lift adds 0.150 st and five
minutes. Each stop is indivisible. A trip from the address to the gate takes 20 minutes, unloading
five and a return to the address or yard 20. An unload must finish by 09:40 inclusive. The crew
can return by 10:00. Test 9 st payload and 32 cy at 0.30 st/cy in the truck. Debit the cell at
0.50 st/cy. Charge $60/st of external cost once and $110/hour of genuinely incremental time.
Exclude internal prices from the consolidated comparison. Keep other service and revenue fixed.

The additional contribution is 38 − 9 − 110 Δminutes/60 dollars. The five-minute insertion earns
$19.8333 to four decimals. At 20 extra minutes it loses $7.6667. Raise mandatory mass by 0.001 st
in both alternatives. Either order now needs a second dump, adding 45 minutes to the five and
losing $62.6667. At 09:39 neither order can finish unloading. Lower the volume limit separately.
Verify that at most one fee is earned and only on service. Compare exact differences before display
rounding. These synthetic inputs fix a regression test. No truck, market or wage claim follows.

### 57.66 BD-240 Rebuild the public site from a known set of inputs

The public site at franken-waste.com uses both the decision engine and a separate machine engine.
Start with an empty build output and no ignored assets. Account for the locked Bun packages, Rust
toolchain, wasm target, generated engine, machine JavaScript and Wasm, pictures, aerial tiles and
terrain. Bind inputs and outputs to their digests and source revisions. Use the approved build shim
with one job. Do not link any sibling engine into a FrankenWaste crate. Distinguish the level-map
fallback from the fully illustrated site. Make each missing prerequisite actionable before writing.

Run the actual web build, link check and offline browser smoke. A missing landfill.js, wrong
companion Wasm, old decision engine or unknown data file must be caught. Allow only public federal
records from the authorized extractor under web/data. Exclude state, FOIA, licensed, atlas and
operator bytes including metadata, filenames and logs. Verify a representative displayed result
against its input. Produce local release evidence without uploading or deploying anything.

Run the documented commands on a clean checkout with no sibling. Diagnose both missing engines.
Then admit a known source or verified artifact for each engine. Record the external landfill build's
source tree, Cargo.lock, compiler, wasm-bindgen and optimizer versions as well as the generated
landfill.js and landfill.wasm. Check a crossed pair and the generated flight table. Run the native
known answers, Bun tests, link scan and Chrome smoke against the rebuilt pages. Distinguish a failed
performance limit from wrong numbers. For the existing deployment compare served module digests
with the candidate and retain a separate result. A matching page title cannot establish parity.

### 57.67 BD-241 Reopen a saved private atlas with its matching reader

Keep the trusted reader revision and its dependencies with the private edition's restore instructions.
The capacity check binds evaluator bytes. A change in texas_review.py can invalidate a saved reader
even if all study inputs match. Require atlas_release verification under the approved revision before
display. Select code independently of the data. Never execute scripts supplied by an untrusted archive.

Exercise the old reader on the old edition, the changed reader on that edition, and both readers on
a new candidate. Check the expected version mismatch, then restore using the original pair. Reconcile
all study pins, selection digest, edition warning and the two capacity reports. Change one saved link,
input and reader separately. Withhold the stale view and name the safe recovery path. Use an isolated
root with no network, keep both editions, and ensure the real installed selection never changes.

Reproduce the 16-view release and the two capacity pages from the preceding 14 views. Keep each
input pin separate from the rendered release digest. Force a failure before confirmation, verify
both snapshots and restore the last confirmed selection. Test a mismatched receipt and a change
between verification and use. In the truck study open, close and reopen the day ledger. Wait for
the disclosure's actual render event before checking all 100 rows against the schedule. Exercise
an empty day and an interrupted day as well. A delayed render can look like zero loads. A truly
missing booking must still fail. Compare the source results and Chrome independently of page text.

### 57.68 BD-242 Rehearse a public rebuild and private rollback in isolation

Reuse the website smoke and capacity audit. On separate clean roots, compare the public quote with
the CLI at zero and seven percent. Check the strict cent, tie, ranges and no-claim flags. Refuse a
stale engine. Run the private audit at the same time, perturb its reader and reopen the original
edition. A public build must be independent of the private tree. Introduce a synthetic forbidden
record with a unique marker. Require refusal before release and scan permitted outputs and logs for
the marker. Repeat with no private tree present. No restricted records go to the build worker.

Require the same generated page and public input identities in the two builds after excluding only
declared build metadata. Withhold release if the build consumed an untracked sibling checkout. The
two release outcomes must be independently reportable. A public failure cannot invalidate a verified
private archive. A private mismatch cannot be remedied by copying data into the public build.
Record only approved public digests outside the private compartment. Verify the release evidence
against an independently supplied expected digest, never one read from the artifact under test.

### 57.69 Compare forecasts on a common outcome

BD-016 must use a single comparison rule in the leaderboard and monitor. Freeze the allowable baseline,
target identity, support, vintage, observation cut, horizon, scoring rule and parameters before release.
Match one eligible forecast to one eligible baseline on the same outcome and resolution. Preserve
unmatched, ambiguous and censored registrations with reasons. A revision must not change an earlier
answer. Never use insertion order, average incompatible units or substitute a different observed value.

Use a point forecast of 110 against an observation of 100, with baseline 100. For absolute error the
excess is +10. Add baseline 130 at the same vintage. One reader used to return −20 while another
returned +10. Reverse registration order, replay and export the bundle. Both readers must expose the
ambiguity identically. A baseline scored against 150 instead must never create a −40 win. Check a
pre-registration cut, corrections, exact ties, loss near the display quantum and a zero-probability
event. Log eligible counts, resolution identity, comparison exclusions and paired loss under ADR-VER-04.
Keep the local sequence witness insufficient for public prospective claims.

Preview, registration, commit and retry must agree on a canonical payload, authority and cut.
Distinguish publication, retrieval and admission, including a timestamp after the requested cut.
Do not confuse a synthetic future calendar with a witnessed real release. Test changed evidence at
the same pathname. A bad plan digest must produce 539 with a fresh preview action. Do not leak
credentials or allow a rejected plan to create a store. A valid registration after recovery must
still appear exactly once in the exported census.

Use the same world, estimand, subject, outcome period, evidence cut, purpose, publication rule,
resolution source and vintage policy. Require a common realized vintage and observation. Match
score families, quantile grids and interval levels numerically. Test 100 against 100.00, split
vintages, mixed units, an added duplicate on either side and an unrelated arrival. A many-to-one
join must never increase the sample. Retain the comparison denominator and every omitted reason.
Compare the mean to the monitor threshold before rounding. Never discard an infinite loss to
manufacture a finite win or let incompatible comparisons produce one headline number.

### 57.70 Count each cash flow once across the opening and closing cuts

Use the post-event state at H. A payment at 0 has unit discount, an opening balance has no flow and
the second segment of a replay cannot repeat a payment at the split. BD-119 and BD-103 must compare
an unsplit history with cuts at 0, before the last payment and at the payment. Repeat the financing
and nominal/real cases. Under enterprise value exclude financing flows, cash and debt from operating
value. Under equity count distributions less contributions plus residual equity. Borrowing alone
cannot create value. The legacy net-debt calculation in PX-WST-46 is a negative control.

BD-119b and BD-103b independently compute the survey and recovery cases at zero and 7% real.
At zero rate the $200,000 survey earns $300,000 net if timely and loses $200,000 if late. The incident
costs $50,000 to recover or $200,000 to shut down at t = 0. A concealed breach remains ineligible.
Drop or double the opening payment in separate negative tests. Reconcile exact dated contributions
and the final comparison through the runner, with input digests and decisions under ADR-VER-04.

For OR-WST-07 each density state has probability one half. The $1M early build is paid at year
one, the $3M stockout in the low state at year two. A survey at time zero reports at 0.5 or 1.5.
Without a timely signal the same action must apply in both states. Early beats late at both rates.
At 7% the timely survey saves $500,000/1.07 before its cost, or $267,289.72 net to the cent.
The late survey still loses $200,000. A decision that knows the state before the report fails
even if the implied cash is arithmetically correct. The incident ranking is rate invariant.

### 57.71 Test the checks that support a dated record or a documented command

Run the applicable checker on its actual input and on isolated mutations. Test each field at the
unit level. Reorder unrelated records, remove a required one and substitute an unrelated signed
record. Check the result and the exact failing field end to end. Keep ADR-VER-04 step logs and
ADR-VER-05 evidence. A synthetic pass tests the checker only. Never manufacture an owner's signature,
transmit a request, execute an example against a live tenant or alter the record to pass the test.

- BD-010a compares the commands in both files with the `sh check` blocks run by xtask. Account for
  every other example by role, inputs, expected exit and registered test. Check the ingest workspace
  as well as the main one. Test a broken untagged example, a missing asset and an expected refusal.
  Use isolated, authorized fixtures for state changes. Never run arbitrary prose as shell commands.
- BD-026 tests all twelve architecture and decision combinations. Catch one omitted combination,
  an unjustified budget and a disabled decision counted as a win. Retain the superseded decision.
- BD-136a verifies both dated outcomes privately. Test an unsigned record, a revoked grant and a
  response presented as a receipt. Publish no tenant material, including paths and identifying hashes.
- BD-152 runs `python3 -I tests/e2e/bd-152/check.py` offline. Preserve the original filing and the
  missing cross-reference for UA-FA-WM-03. Resolve it only on verified upstream evidence or an
  explicit §0.5 disposition. A new annotation cannot retroactively change the filed bytes.
- BD-162 withdraws each of the three required inputs in turn. Confirm that an early operating role
  is removed and the permitted catalogue result remains readable. Record the actual cap outcome.

The registered end-to-end checks belong to the records. Use the documentation check and BD-201
for the docs and filing, BD-213 for the paired reviews, and BD-224 for the scope decision. Keep
an individual checker runnable before its companion. A later companion run cannot supply an earlier
signature or postpone a deadline. Apply the dated-record exception in ADR-VER-05 until BD-028 and
BD-021 close, then require the independent rerun. Never put a private record into a public bundle.

### 57.72 Reconcile the M1 matrix with the modules that run it

BD-025 must enumerate the active assignment for every K.5 row at M0, including lettered cases,
revision, units, module, executable entry point or outstanding provider and date. BD-114 checks the
same inventory against the actual M1 run in both directions. At the December 23 review 80 numbered
and lettered known answers belonged to M1. Only 16 active rows had runner declarations. Recompute
these counts from the register. A declaration without an execution and an independently verified
result is missing evidence. Also require the three accounting cases, the first five exact oracles
and the refusal exercise for each registered verb. Keep these denominators separate.

Run the early water cases through BD-087's capping inputs before the full BD-086 gate. BD-123
supplies the index path before the municipal workflow. BD-124 supplies the internal price change
for BD-150's local fold before the Worker bridge. Use the real modules in the admitted workspaces.
Rerun those cases in their later suites. An early case gives no credit for a later gate.

Withhold one executable, substitute the M0 smoke selection, omit a lettered revision and replay
the same case twice under two labels. Reject each incomplete run even if every selected case passes.
Show missing, duplicate, refused, passed and verified ids with the responsible module and the first
divergent value. Keep the California mismatch visible. A missed mandatory case cannot be averaged
away by other successes. Exercise the clean runner and offline verifier with ADR-VER-04 logs.

# Part IX — Expansions from the external deep review (v1.2)

Part IX adds the capabilities the external deep review proposed to raise the program's ambition (X01–X12,
E37–E39, P25–P31, A24, A25), and the registry compiler it asked for (R03). Three rules govern all of it.

1. **Each expansion inherits the corrected contracts.** None starts before the foundations it uses have passed
   their gates:
   - the one-valuation-date objective and joint continuation (§42.5, ADR-AIR-06);
   - decision criteria and net EVSI (§35);
   - keyed world latents and the shared `ScenarioField` (ADR-TWIN-22);
   - claim lineage (§8).

   This is the review's revision order: contracts first, then one coupled decision with an exact oracle, data in
   parallel, broader decisions, certified gym families, and only then new journeys.
2. **Each has an executable journey and a first slice with a gate.** Breadth grows only with evidence that it
   works. Every journey gate here is an `optional_capability_gate` (ADR-VER-08): failure withholds that capability
   and never blocks a milestone. The exceptions are §60.2 and §60.3, which are development infrastructure and are
   exit gates.
3. **Each is budgeted.** First slices are WP-19 (§56.1): 18 staff-weeks across M2–M4. Going deeper than the first
   slice is a §0.5 change backed by that slice's evidence.

Everything in Part IX is DESIGN. First-slice numbers are fixtures (DESIGN), not facts.

| § | Item | Journey | First milestone | Gate | Bead |
|---|---|---|---|---|---|
| 58.1 | X01 | Evaluate an intervention bundle through the whole enterprise | M2 | GATE-BUNDLE-01 | BD-171 |
| 58.2 | X02 | Find the smallest plausible shock combination that breaks a plan | M3 | GATE-STRESS-01 | BD-175 |
| 58.3 | X03 | Choose what to measure, where, when and at what resolution | M2 | GATE-MEASURE-01 | BD-172 |
| 58.4 | X04 | Certify compliant, accessible disposal capacity over time | M3 | GATE-RESIL-01 | BD-176 |
| 58.5 | X05 | Passport a recovered material and optimize its beneficial use | M4 | GATE-PASSPORT-01 | BD-185 |
| 58.6 | X06 | Propagate a trace constituent and its liability through the material graph | M4 | GATE-CONTAM-01 | BD-186 |
| 58.7 | X07 | Co-optimize cover, gas, water and settlement | M3 | GATE-COUPLE-01 | BD-177 |
| 58.8 | X08 | Design a public service under an explicit municipal objective | M3 | GATE-PUBLIC-01 | BD-178 |
| 58.9 | X09 | Run a registered, interference-aware operator study | M3 (design arm M2) | GATE-LEARN-01 | BD-179 |
| 58.10 | X10 | Compile structurally different benchmark worlds | M2 | GATE-BENCH-01 | BD-173 |
| 58.11 | X11 | Co-design capital, assurance and liquidity across sites | M3 | GATE-ASSURE-01 | BD-180 |
| 58.12 | X12 | Show a recommendation as a verified decision frontier | M2 | GATE-FRONTIER-01 | BD-170 |
| 59.1 | E37 | Counterfactual capital-and-contract laboratory | M3 | GATE-LAB-01 | BD-180 |
| 59.2 | E38 | Learning and active measurement in the curriculum | M3 | GATE-CURRIC-01 | BD-181 |
| 59.3 | E39 | Circular-materials and public-value frontier | M4 | GATE-PVF-01 | BD-188 |
| 59.4 | P25 | Organics and C&D process networks | M3 | GATE-ORG-02 | BD-182 |
| 59.5 | P26 | Battery and fire controls as decisions | M3 | GATE-FIRE-01 | BD-183 |
| 59.6 | P28 | Whole-enterprise material transformation network | M4 | GATE-NET-01 | BD-187 |
| 59.7 | P29 | Controlled operating experiments | M3 | GATE-EXPT-01 | BD-179 |
| 59.8 | P31 | Capacity rights and recovery commitments as a portfolio | M3 | GATE-RIGHTS-01 | BD-184 |
| 60.1 | A24 | `ImpactOfEvidence`: evidence-to-decision invalidation | M2 | GATE-IMPACT-01 | BD-174 |
| 60.2 | A25 | Conformance packs and boundary certificates | M1.5 | GATE-CONF-01 | BD-029 |
| 60.3 | R03 | Registry compiler for the normative plan | M0 | GATE-REG-01 | BD-008 |

P27 (Canadian methane-rule predicates) and P30 (shared weather and disruption fields) correct existing sections.
They are made in §40 (GATE-CAN-02) and §41 (ADR-TWIN-22, GATE-WORLD-01).

## 58. Twelve new journeys (X01–X12)

### 58.1 X01 — A unified intervention workbench

- **Journey.** An operator or agent proposes a bundle: shrink one customer's container, change its frequency,
  move two stops, switch the disposal site and negotiate a processing clause. `fwaste plan bundle` evaluates it
  once through service, route, queue, recovery, airspace, gas, obligations, cash and joint continuation. It returns
  the joint value, the binding constraints and an interaction attribution under the declared convention.
- **Why.** Independent lever rankings miss complements and conflicts. A route change can pay only after a disposal
  switch; an assurance correction changes churn and therefore route density. The lift ledger (IW-01) prevents
  double counting, but it does not optimize the bundle.
- **ADR-BUNDLE-01. Bundles are first-class decisions.**
  - A `Bundle` is a set of actions admitted atomically (ADR-DECIDE-04; ADJ-24) and scored as one policy delta
    under the charter's `ObjectiveConvention`.
  - The report gives V(bundle) − V(∅), any proper sub-bundle the user asks for, the interaction terms of the
    `ScoreDecomposition` (INV-GYM-3) and the attribution convention (ADR-DECIDE-05).
  - An exact reconciliation is labelled as accounting. Causal language needs a study design (§32, §58.9).
  - Search is exhaustive for ≤ 8 actions. Beyond that a declared heuristic search reports the best bundle found,
    labelled as such, with a bound where one exists.
- **First slice (fixture, DESIGN; values per year at one valuation date).**
  - Pair A, complements. a1 switches disposal to the transfer station: −$10,000 alone, because the tip difference
    exceeds the haul saving. a2 resequences two routes: −$5,000 alone, because of overtime. Together they remove
    one truck-day a week: +$75,000. The interaction is +$90,000. Neither action is worthwhile alone.
  - Pair B, substitutes. b1 corrects under-billing: +$60,000. b2 raises the rate: +$50,000. Together: +$80,000,
    because corrected invoices raise churn sensitivity to the rate. The interaction is −$30,000.
- **GATE-BUNDLE-01 (M2; cap).** The workbench returns the joint values (+$75,000 and +$80,000) and interactions
  (+$90,000 and −$30,000) exactly, and names the binding constraints (truck-day, disposal slot). Ranking a1 and a2
  by isolated value never recommends dropping Pair A. Relabelling who owns each action leaves totals unchanged. No
  reconciliation is reported as causal.
- **Bead.** BD-171.

### 58.2 X02 — Reverse stress testing of operational and financial viability

- **Journey.** "What is the smallest plausible combination of shocks that makes this plan fail?" `fwaste plan
  stress --reverse` searches over rainfall, disposal access, fuel cost, downtime, contamination, commodity prices,
  receivables, permit delay and covenant headroom. It returns a minimal failure scenario and the cheapest
  mitigating intervention portfolio.
- **Why.** Fixed stress scenarios miss narrow combinations of individually modest shocks. A waste company links
  physical bottlenecks to financial obligations across very different clocks.
- **ADR-STRESS-01. Failure boundaries, not invented probabilities.**
  - "Plausible" is a declared distance in the `ScenarioField` latent space, such as a sum of standardized shock
    sizes. It is never reported as a probability unless the world supplies one (FWASTE-REF-820).
  - Failure is a declared predicate: an uncured covenant breach, a missed obligation, negative liquidity or a
    service shortfall.
  - Search is exact on a declared grid for ≤ 3 shock dimensions. Otherwise an optimizer returns a *found*
    boundary point, labelled as such, not as the minimum.
  - Mitigation is the cheapest portfolio from a declared action set (reserved disposal, a liquidity buffer, a
    spare truck) that moves the failure boundary beyond a declared distance. Every boundary shift is confirmed by
    full re-simulation.
- **First slice.** A transfer-station outage alone does not break the plan, and neither does a small
  working-capital shock (slower receivables). Together they do: diversion costs land in the quarter in which
  receivables slip, and the covenant test fails. A standby disposal reservation, or a liquidity buffer, moves the
  failure boundary; the report shows each one's cost and new boundary.
- **GATE-STRESS-01 (M3; cap).** On the declared grid the combined scenario is reported as minimal, and each
  single shock is shown not to break the plan. Each mitigation's boundary shift matches full re-simulation. No
  probability appears where the world declares none.
- **Bead.** BD-175.

### 58.3 X03 — An active measurement and experiment planner

- **Journey.** The contradiction queue (IW-05) and `ProcurementTask` grow into `fwaste measure plan`. It chooses
  what to measure (survey, composition audit, meter, tare check, route observation, operator experiment), where,
  when, for how long and at what resolution, within cost and operational constraints.
- **Why.** The platform's greatest value may be telling an operator which uncertainty is worth removing. One
  well-placed measurement can beat a more elaborate model.
- **ADR-MEASURE-01. A measurement plan is a nonanticipative policy valued by net EVSI (ADR-DECIDE-07).**
  - "Measure nothing" is always an option.
  - Portfolios are valued jointly over shared latents. Single-measurement EVSIs are never added.
  - Where probabilities are unidentified, the planner returns robust regret reduction or a value interval.
    `ProcurementPriority` remains a labelled heuristic.
- **First slice.** One acceptance decision with three candidates: an airspace survey, a scale recalibration and a
  composition audit. Then a budget of two measurements, where the survey and the audit share one latent (in-place
  density).
- **GATE-MEASURE-01 (M2; cap).**
  - The chosen measurement's value matches exact enumeration on the fixture.
  - The two-measurement plan does not count the shared latent twice.
  - On ≥ 200 held-out worlds, the planner's realized decision loss is below that of a fixed schedule (a survey
    every year). The paired-difference LB95 is > 0, at the n registered under ADR-GYM-14.
  - On a world where no measurement can change the decision, the planner returns "measure nothing".
- **Bead.** BD-172.

### 58.4 X04 — Regional disposal resilience and emergency service planning

- **Journey.** `fwaste twin resilience <region>` reports *time-dependent compliant accessible capacity*, not
  years of airspace. It includes gate throughput, opening windows, transfer queues, transport modes, path
  restrictions, contracts, emergency debris handling and correlated facility outages.
- **Why.** A region can hold decades of airspace and still face an immediate disposal-service crisis. A remote or
  contractually unavailable cubic yard does not relieve today's bottleneck.
- **ADR-RESIL-01. Accessible capacity is a certified flow.**
  - Capacity is a time-expanded flow network driven by the `ScenarioField` (ADR-TWIN-22). Accessible capacity at
    t is a maximum flow, certified by a minimum cut: the *shortage certificate*.
  - Outputs: the shortage certificate, rerouting options, reserved emergency capacity, and restoration priorities
    ranked by unmet demand removed per unit of restoration time.
  - **Separation from pricing.** Resilience outputs are public-service planning artifacts. They never enter a
    pricing policy, never use non-public rival data and are never shared as a coordination signal (INV-P8;
    FWASTE-REF-713).
- **First slice.** Two landfills and one transfer station. A bridge outage disconnects the major origin while
  aggregate airspace is unchanged.
- **GATE-RESIL-01 (M3; cap).** Aggregate airspace is unchanged, yet the certificate shows a shortage equal to the
  cut's capacity deficit. Max-flow equals min-cut exactly. Rerouting plus an emergency reservation restore service
  in the computed order. A request to use the result as a pricing input is refused.
- **Bead.** BD-176.

### 58.5 X05 — Material passports and a beneficial-use optimizer

- **Journey.** Each recovered-material lot and significant waste cohort carries a versioned `MaterialPassport`:
  composition, moisture, contamination evidence with its sampling design and detection limits, processing history,
  custody, permitted uses, quality limits and residual uncertainty. `fwaste recover pathways <lot>` evaluates
  routes into secondary products and industrial inputs, including authorized cover use and aggregate
  substitution, with transport, quality variability, liability and contract allocation.
- **Why.** It finds value that neither a landfill simulator nor a route optimizer can see.
- **ADR-PASSPORT-01. A passport is evidence, not a certificate.**
  - A passport is a claim bundle over a custody parcel (§14) with `ObservationLineage` (§8). It never upgrades an
    evidence class. A field without evidence is refused (FWASTE-REF-913).
  - A permitted use needs an `ApplicabilityProof` against a declared specification or authorization. Without one
    the use is `Unknown`.
  - Exchanges with other suite projects (aggregates, concrete, sitework, distribution, accounting) would use
    declared exchange contracts tested by conformance packs (§60.2). This is a proposed integration; no such
    interface is claimed to exist.
- **First slice.** A recovered material with a binding contaminant limit, one alternative treatment and a customer
  specification.
- **GATE-PASSPORT-01 (M4; cap).** The binding limit sends the untreated lot to disposal. The treatment makes the
  specification feasible at its cost. Mass closes through the treatment, with the residual disposed. A passport
  field without evidence is refused.
- **Bead.** BD-185.

### 58.6 X06 — Contaminant and liability propagation across the material graph

- **Journey.** Selected substances and obligation-bearing properties are tracked through splits, blends,
  treatment, storage, recovery, discharge and final placement. Measured concentration, detection limits, sampling
  design and responsibility transfers are carried separately.
- **Why.** Custody alone does not say where a future obligation sits. A recovery process can concentrate an
  innocuous-looking trace constituent into a small residue.
- **ADR-CONTAM-01. Constituents balance like elements, and law stays out.**
  - Constituent balances extend `ElementBalance` (§14). Each process node has partition coefficients with
    uncertainty. Values below detection are censored intervals, never zeros.
  - A responsibility transfer is a contract claim.
  - No legal waste determination is made: `waste_acceptance_determination = false`, and a request for one is
    refused (FWASTE-REF-914).
- **First slice.** A non-hazardous flow whose trace constituent partitions into a residue.
- **GATE-CONTAM-01 (M4; cap).** Elemental closure is exact across the partition. The residue's concentration
  interval reflects sampling uncertainty and detection limits. Destination eligibility switches when the
  interval's upper bound crosses a declared limit. A request for a hazardous-waste determination is refused.
- **Bead.** BD-186.

### 58.7 X07 — Joint gas, water, settlement and cover control

- **Journey.** The rain-cover fixture (§27.4) and the capping-sequence fixture (§28.4) already couple airspace,
  gas, leachate and tail. X07 turns them into stateful co-optimization on one landfill cohort and spatial state:
  cover timing, compaction, moisture, drainage, gas recovery, thermal risk, maintenance and the timing of usable
  capacity.
- **Why.** Subsystem optima can be incompatible. A cap that cuts infiltration lowers leachate cost but changes gas
  generation, settlement and construction access.
- **ADR-COUPLE-01. One state, one boundary, fidelity only where it decides.**
  - All subsystems read and write one cohort state inside one physical accounting boundary.
  - Fidelity is added only when an ablation shows it flips a material decision.
  - Independent subsystem recommendations are computed as comparators.
- **First slice.** One cover-timing choice that trades near-term capex and infiltration reduction against gas
  recovery and future maintenance.
- **GATE-COUPLE-01 (M3; cap).** The joint optimum differs from the independent subsystem recommendations on the
  fixture. The report names the coupling that changes the result (infiltration → moisture → gas generation). Mass,
  water and methane balances close jointly.
- **Bead.** BD-177.

### 58.8 X08 — Public-service design with an explicit municipal objective

- **Journey.** For FL-4, the charter selects a public objective class (§35.3 `ObjectiveClass`; ADR-MUNI-02):
  reliable service, cost recovery, affordability constraints, access, resilience and environmental outcomes. Fixed
  fees, pay-as-you-throw, cart sizes, service frequency, diversion participation and demand response are modelled
  together.
- **Why.** A tariff changes behaviour, which changes the denominator used to set the tariff. The current
  revenue-requirement calculation does not close that loop.
- **ADR-PUBLIC-01. The rate is a fixed point, and outcomes stay a vector.**
  - The loop tariff → participation → cost → tariff is solved explicitly. Existence and uniqueness are reported;
    multiple equilibria are listed.
  - Outcomes are reported as a vector against declared constraints. They are never folded into an undeclared
    weighted score (FWASTE-REF-714).
- **First slice.** Two tariff and service designs under uncertain participation, with a collection-cost
  discontinuity (one more truck).
- **GATE-PUBLIC-01 (M3; cap).** Each design reports cost recovery, service performance, the distribution of
  household burden over declared income bands, and constraint status, across the participation set. The truck
  discontinuity flips the preferred design inside that set, and the report shows where. No weighted score appears
  unless the charter declares the weights.
- **Bead.** BD-178.

### 58.9 X09 — A causal operator learning program

- **Journey.** Shadow becomes a learning workflow. `fwaste field study register` records, before the study: the
  intervention, unit of assignment, spillovers, outcome window, delayed collections, attrition, baseline and
  analysis. Cluster or switchback designs are used where appropriate. Other designs need explicit identifying
  assumptions and diagnostics; otherwise the language stays contrast-only (ADJ-26). Real-world changes stay
  external and human-operated (INV-P3).
- **Why.** Route and territory interventions interfere with each other. Randomizing customers who share trucks and
  disposal trips breaks a simple treated-versus-control reading.
- **ADR-LEARN-01. A study is registered before its outcome.**
  - Registration is a forecast-registry entry (§11) that is `IndependentlyWitnessedBefore` the outcome.
  - Exposure mappings and the `EvaluationDesign` (ADR-FIELD-03) carry interference.
  - The analysis code is frozen with the registration. A post-hoc change of estimand or window is refused
    (FWASTE-REF-620).
- **First slice.** The design arm is GATE-FIELD-04 (M2). At M3: a territory-level scheduling intervention with
  clustered uncertainty, service outcomes and realized variable cash.
- **GATE-LEARN-01 (M3; cap).** On a known synthetic experiment the registered analysis recovers the designed effect
  within its interval. A naive customer-level analysis overstates precision: its interval is narrower than the
  cluster-robust one and misses at more than the nominal rate. Delayed collections and attrition are inside the
  estimand. A post-hoc window change is refused.
- **Bead.** BD-179.

### 58.10 X10 — A benchmark compiler for structurally different worlds

- **Journey.** `fwaste gym compile-family` generates challenge families that change topology and mechanism, not
  just parameters: an axle limit binding instead of gross weight, storm-dependent queueing, correlated repair
  shortages, abrupt contract options, a changed material partition, scarce disposal access. Held-out mechanisms
  and adversarial transformations are kept per family.
- **Why.** A policy can beat its baselines over thousands of parameter draws while exploiting a structural error
  shared by every draw. Generalization needs a change in the causal structure the action depends on.
- **ADR-BENCH-01. Families are mechanisms with a visible signature.**
  - Each family declares its mechanism set and the signature of its visible aggregates. An out-of-family pair has
    the same visible aggregates and a different binding mechanism.
  - Results are reported separately in-family and out-of-family: performance, regret against the oracle where one
    exists, feasibility, the information budget used (ADR-GYM-15) and compute. Pooling is refused
    (FWASTE-REF-619).
  - Held-out mechanisms are sealed like held-out worlds (ADJ-22).
  - The family format is exported as a conformance-pack artifact (§60.2), so other suite projects can reuse it as
    an industrial-agent benchmark.
- **First slice.** Tune on one route-and-landfill family where gross weight binds. Evaluate on a family where an
  axle limit binds, with identical visible tonnage statistics.
- **GATE-BENCH-01 (M2; cap).** The two families match on the declared visible aggregates within tolerance and differ
  in the binding constraint. The report separates in-family and out-of-family regret, feasibility, information and
  compute. The in-family-tuned policy's out-of-family regret is shown. Pooling is refused.
- **Bead.** BD-173.

### 58.11 X11 — Financial assurance and capital as an operational co-design problem

- **Journey.** One capital schedule connects cell construction, equipment replacement, closure funding, restricted
  cash, credit facilities and assurance mechanisms, with draw timing, cancellations, coverage triggers and
  constraints shared across sites.
- **Why.** A physically sound project can be infeasible because assurance or liquidity is not available at the
  right time. A different construction sequence can unlock an otherwise inaccessible high-value project.
- **ADR-ASSURE-01. Feasibility is per period; value is the joint continuation.**
  - The four liability quantities stay distinct (ADR-CLOSE-05): economic liability, recognized provision,
    regulatory assurance amount, and the assets reserved to fund it. Mixing them is refused (FWASTE-REF-821).
  - Feasibility is checked every period against facility covenants and assurance triggers.
  - Value is the joint continuation under the charter's convention. A change of accounting presentation creates
    no value (INV-GYM-5).
- **First slice.** Two cell-development schedules with equal nominal capex and different permit, assurance and cash
  timing.
- **GATE-ASSURE-01 (M3; cap).** The schedule with the higher unconstrained value is infeasible, because assurance is
  required before liquidity is available, so the feasible ranking reverses. Changing only presentation (provision
  vs disclosure) changes no value. The four quantities are reported separately.
- **Bead.** BD-180.

### 58.12 X12 — An explainable decision frontier

- **Journey.** An important recommendation is shown as a frontier: the price, density, route-time, capacity,
  quality or risk conditions under which the preferred action changes. The frontier marks which thresholds the data
  support and which rest on unverified assumptions, and it lists contingent policies and the next informative
  observation.
- **Why.** A single interval hides the structure of a decision. An operator needs to know which term to negotiate,
  which measurement to buy, or which event should trigger a revised plan.
- **ADR-FRONTIER-01. A frontier is computed, not drawn.**
  - Each displayed boundary segment is verified against the full decision model at its endpoints and at a
    declared density of interior points. Breakpoints come from the `ShadowPriceVector` and the admissibility
    predicates.
  - Interpolation between verified points is labelled. An unverified surface is refused (FWASTE-REF-822).
  - Each threshold carries its `VerificationLevel` and the net-EVSI-ranked observation that would locate it.
- **First slice.** The E124 special-waste decision as a two-dimensional frontier over marginal airspace use (st/cy)
  and opportunity cost ($/cy), with capacity breakpoints and admissibility predicates. A route/service frontier
  follows.
- **GATE-FRONTIER-01 (M2; cap).** Every displayed boundary point agrees with the full E124 model (the KA-60..62 set).
  A capacity breakpoint appears as a kink at its computed location. No point inside an admissibility exclusion is
  shown as "accept". An unverified interpolated surface is refused.
- **Bead.** BD-170.

## 59. Physical and economic extensions (E37–E39, P25–P31)

### 59.1 E37 — A counterfactual capital-and-contract laboratory

- The laboratory answers: which combination of rate design, route changes, disposal contracts, cell construction
  and reserve policy creates this value? It searches bundles (§58.1) over capital schedules (§58.11), using the
  joint continuation engine and event lineage.
- Outputs: minimal intervention sets (no proper subset reaches the declared share of the value), interaction values,
  option-exercise boundaries (§58.12) and shock-conditioned reversal rules (§58.2).
- **GATE-LAB-01 (M3; cap).** Three planted bundles with known synergies (complements, substitutes, and one with a
  purely joint effect): the laboratory recovers each synergy exactly and the minimal set. Attribution follows the
  declared convention; changing the convention changes the attribution and never the total.
- **Bead.** BD-180 (with X11).

### 59.2 E38 — Endogenous learning and active measurement in the curriculum

- Flight-school levels 13–15 (ADR-GYM-16) make surveys, waste audits, gas measurements, trial sort campaigns and
  authorized pricing experiments real decisions in Sim, with cost, delay and informational consequences. The gym
  becomes a partially observed operating-and-experiment-design environment, not only an optimization benchmark
  over precomputed intervals.
- The worlds include cases where declining to buy data is optimal, where waiting is optimal, where hedging with
  modular capacity beats measuring, and where the ambiguity is immaterial.
- **GATE-CURRIC-01 (M3; cap).** The reference policy passes levels 13–15 and BL-6 fails them. A policy that buys
  every measurement loses to the reference on the "buy nothing" world. A policy that never measures loses on the
  world where one survey flips the cell decision (OR-WST-07).
- **Bead.** BD-181.

### 59.3 E39 — A circular-materials and public-value frontier

- Merchant cash value, municipal resource cost, service reliability, emissions, material recovery and household
  burden stay distinct outputs. Feasible frontiers are generated under the charter's constraints.
- It answers questions such as "what does this diversion target cost once route changes, contamination, gas loss
  and lifetime airspace are reconciled?" and "which contract shares commodity risk efficiently without hiding a
  transfer?". There is no universal sustainability score (FWASTE-REF-714).
- **GATE-PVF-01 (M4; cap).** A diversion target's full-network cost equals the sum of its reconciled components, with
  no duplicated credit (IW-01). Every frontier point is Pareto-checked by a full re-run. A commodity-sharing
  contract shows its transfer between parties explicitly.
- **Bead.** BD-188.

### 59.4 P25 — Organics and C&D process networks

- Process-node contracts cover depackaging, contamination removal, compost curing, anaerobic digestion, digestate
  dewatering and processing, and product outlets. They preserve C, N, P, water, solids and relevant contaminant
  loads. EPA describes digestate as both solid and liquid material and co-digestion as a process (P-S10).
- For C&D they cover recovered-aggregate specifications, treated-wood and asbestos exclusions, gypsum-bearing
  fines, moisture and disposal restrictions as supported categories.
- This is a reduced process network, not a full-physics module. It replaces §23's static diversion edge for
  decisions that compare operating technologies; the edge stays for custody-only diversion.
- **GATE-ORG-02 (M3; cap).** A high-BMP input turns out economically inferior after contamination removal or an
  inhibitor limit. A diversion lowers landfill gas while raising residual disposal or water-treatment cost, and the
  network shows both. C, N, P, water and solids close at every node.
- **Bead.** BD-182.

### 59.5 P26 — Battery and fire controls as decisions with physical consequences

- An explicit causal hazard model, with uncertain rates and common-cause dependence, links source separation,
  detection, reject handling, stockpile age and geometry, shutdown duration, spare processing capacity, and insurer
  or permit conditions. Prevention, detection, containment and resilience are evaluated separately.
- EPA documents battery fires across MRFs, transport, landfills and scrap and electronics sites. Its sample is
  incomplete and is not a calibrated national hazard rate (P-S11).
- Avoided business interruption is recorded only under the sealed causal model, with its sensitivity shown.
- **GATE-FIRE-01 (M3; cap).** A detection device changes only the mechanism it affects; it cannot reduce every class
  of fire. A low-frequency, high-severity uncertainty band triggers an information or resilience recommendation,
  not a precise ROI.
- **Bead.** BD-183.

### 59.6 P28 — A whole-enterprise material transformation network

- One compositional ledger connects collection choices, source separation, container design, transfer, MRF
  partitions, organics processing, landfill placement, gas and water. A decision can change the feed of every
  downstream operation.
- The question it answers is where an uncertain-quality stream should go under capacity, contract, environmental
  and future-airspace constraints, not which isolated operation has the best static margin.
- Flagship: a mixed food-and-packaging stream whose collection redesign changes contamination, MRF recovery, AD
  yield, digestate outlets, residual airspace, gas potential and customer price at once.
- **GATE-NET-01 (M4; cap).** The flagship returns a full incremental cash and physical balance with no duplicated
  credit. Every downstream feed change traces to the collection decision. The routing choice changes when an AD
  outlet constraint binds.
- **Bead.** BD-187.

### 59.7 P29 — Controlled operating experiments

- The value-of-information machinery designs informative changes: alternating compactor passes on comparable lifts,
  randomized contamination feedback, paired route changes, staged wellfield adjustments and structured buyer-quality
  trials. Observational regressions of mix on survey volume can be confounded by weather, crew, cover, cell age and
  compaction effort.
- Each design states an estimand, intervention, interference boundary, measurement plan, stopping rule and
  operational constraint; a design missing one is refused (FWASTE-REF-620). Real-world changes stay external and
  human-operated (INV-P3).
- **GATE-EXPT-01 (M3; cap).** On a synthetic compaction world with a confounder, the alternating-pass design recovers
  the compaction effect within its interval while the observational regression is biased. A design that cannot
  resolve the decision-relevant ambiguity (net EVSI ≤ 0) is reported as such and not run.
- **Bead.** BD-179 (with X09).

### 59.8 P31 — Capacity rights and recovery commitments as a physical portfolio

- Contingent access rights are modelled: guaranteed emergency disposal, rail slots, transfer throughput, leachate
  outlets, processing capacity and seasonal product offtake. Their deliverability is evaluated under the same
  regional shocks (`ScenarioField`). A promise from a counterparty hit by the same disruption is not reliable reserve
  capacity (FWASTE-REF-712).
- **GATE-RIGHTS-01 (M3; cap).** A modest standby outlet contract dominates extra on-site storage when the counterparty
  is outside the shock footprint. Under a common-cause outage the contract's deliverable capacity is zero, and
  storage wins.
- **Bead.** BD-184.

## 60. Evidence-to-decision and contract infrastructure

### 60.1 A24 — `ImpactOfEvidence`: incremental evidence-to-decision invalidation

- **Journey.** `fwaste impact <evidence-id>`. When a permit, survey, fuel index, ownership event or source
  correction arrives, the system follows: changed source → affected observation claims → affected joint
  uncertainty roots → recomputed feasible actions → changed DecisionCards → resulting company-plan branches.
- **Why.** FrankenWaste becomes a continuously maintained decision system, not a large set of carefully documented
  one-time calculations. The public twin, tenant operations, material model and gym share one evidence graph.
- **ADR-IMPACT-01. Invalidation is exact, ranked and explained.**
  - Affected decisions are ranked by avoidable loss (net EVSI where a model exists), deadline and reversibility.
  - The old decision stays at its old evidence cut. A new version carries a compact "why changed" proof: the
    changed claims, the flipped predicate and the new action.
  - Recomputation is cached by `SemanticManifest` (ADR-LEDGER-07). Assumptions and geometry links
    (`IdentityRelation`) are invalidated explicitly.
  - Stability is reported too: a correction that changes no decision says so, with its proof.
- **GATE-IMPACT-01 (M2; cap).** Inject one capacity revision shared by two routes and a special-waste bid: only the
  affected calculations recompute (their count matches the dependency graph), every consequence traces, and
  historical results reproduce byte-identically at their old cut. Inject a source correction that changes no
  decision: the system explains the stability. Skipping an affected decision is refused (FWASTE-REF-915).
- **Bead.** BD-174.

### 60.2 A25 — Conformance packs and boundary certificates

- A source-independent contract corpus covers exact units, canonical claims, bitemporal queries, population
  completeness, current versus historical authority, joint admission, idempotence and irreversible uncertainty
  loss.
- Each boundary declares its witness format, positive fixtures, negative mutations and verifier version.
- Packs are exported for reuse across franken_mining, franken_aggregates, FrankenWaste and franken_accounting
  without coupling their workspaces. Shared specifications and small independently qualified leaves are preferred
  to copying ledger or parsing code into each industry project.
- Packs rerun whenever a dependency pin moves (ADR-SUB-06). A pin move without a rerun is refused
  (FWASTE-REF-542).
- **GATE-CONF-01 (M1.5; exit).** A replacement parser or worker passes the pack without linking the original
  implementation. A planted adapter error that leaves the solver's internal correctness intact fails the boundary
  certificate (lesson L22). A pin move without a pack rerun is refused.
- **Bead.** BD-029.

### 60.3 R03 — The registry compiler

- One machine-readable definition, in `registries/*.toml`, holds each gate, fixture revision, refusal, interface,
  milestone commitment and dependency. This extends Appendix H's registry-generation commitment.
- Normative tables are generated from it: the §51 gate register, Appendix I refusals, Appendix K active revisions
  and the §57 bead table. Prose keeps the rationale and links to the canonical object.
- `fwaste-verify plan check` reports undefined references, multiple active revisions, incompatible duplicate
  formulas, wrong gate dates, gates without a class, and milestones that depend on later gates (FWASTE-REF-540,
  FWASTE-REF-541).
- A removed fixture stays historical; the executable selector resolves to exactly one active revision (ADR-VER-06).
- Until the compiler exists, plan assembly runs a script with part of these checks: long lines, duplicate IDs,
  bead DAG and gate coverage (§0.4).
- **GATE-REG-01 (M0; exit).** On the plan's own registries: 0 undefined references, 0 identifiers with more than one
  active revision, 0 conflicting duplicate formulas and 0 milestone self-dependencies. Each planted defect of these
  kinds is reported.
- **Bead.** BD-008.

### 60.4 Refusals added in Part IX

| Code | Exit | Refusal → next action |
|---|---|---|
| 541 | 8 | Plan registry inconsistent: undefined reference, more than one active revision, or a conflicting duplicate formula (review R03) → `fwaste-verify plan check` |
| 542 | 8 | Dependency pin moved without a conformance-pack rerun (review A25) → `fwaste-gaterun conformance <pack>` |
| 619 | 3 | Out-of-family benchmark results pooled with in-family results (review X10) → report the two separately |
| 620 | 5 | Study or experiment without a registered estimand, assignment unit, interference boundary, outcome window or stopping rule, or changed after registration (review X09/P29) → `fwaste field study register` |
| 712 | 4 | Reserve capacity or a contingent right counted as deliverable when its counterparty sits in the same shock footprint (review P31) → `fwaste twin resilience --deliverability` |
| 713 | 7 | Public resilience output requested as a pricing input or a shared coordination signal (review X04; INV-P8) → planning use only |
| 714 | 3 | Public-system or multi-objective outcomes folded into a weighted score the charter does not declare (review X08/E39) → report the outcome vector |
| 819 | 3 | Bundle question answered by summing isolated lever values when an interaction is material (review X01) → `fwaste plan bundle` |
| 820 | 4 | Reverse-stress scenario reported with a probability the world does not supply (review X02) → report the declared distance |
| 821 | 3 | Economic liability, recognized provision, assurance amount and reserved assets mixed in one figure (review X11) → `fwaste close quantities` |
| 822 | 8 | Decision-frontier segment displayed without verification against the full decision model (review X12) → `fwaste decide frontier --verify` |
| 913 | 4 | Material-passport field without custody or sampling evidence (review X05) → attach the evidence or mark the field `Unknown` |
| 914 | 3 | Legal or hazardous-waste determination requested from constituent propagation (review X06) → human determination outside FrankenWaste |
| 915 | 8 | An affected decision skipped by evidence invalidation (review A24) → `fwaste impact <evidence-id> --full` |

### 60.5 What Part IX does not claim

- That any expansion works before its first slice passes its gate.
- That the cross-suite exchange contracts of §58.5 exist today.
- That a reverse-stress distance is a probability, or that a resilience certificate is a service guarantee.
- Any legal waste determination, any public-policy recommendation outside a declared charter, or any calibrated
  national fire-hazard rate.

# Appendices

The appendices are registers and references. Each is either compiled from a source file named in its heading or
written for this plan. Where a register row and its owning section disagree, the section governs (§0.5).

## Appendix A — Brenner register

Source: `planning/brenner/analyses/` (B1–B4 passes, X1 cross-family cross-examination, ADJ lead adjudication).

**How the passes worked.**
- Each pass B1–B4 took one domain and stated competing hypotheses, including a forced third alternative.
- Each hypothesis carried a falsifier, and the pass tried to kill it with the cheapest discriminating evidence:
  arithmetic, sibling code, public data, or a bench run.
- X1 (a different model family) cross-examined the four passes.
- ADJ-01..28 adjudicated every conflict and governs where it disagrees with a pass.

### A.1 Hypothesis verdicts

"ADJ" names the adjudication rulings that amend or cite the hypothesis. "—" means the pass verdict stands as
written.

| H-id | Claim | Verdict | Decisive evidence | ADJ |
|---|---|---|---|---|
| H-B1-1A | Exact as-received custody mass + method-bound claims | SUPPORTED, amended | Bench 6/6; W1 unscaled | — |
| H-B1-1B | Volume-first custody | KILLED | In-place cy unobservable per load | ADJ-01 |
| H-B1-1C | Conserved composition-vector parcels | KILLED agent-side; SUPPORTED as truth | L4; PX-WST-05 | — |
| H-B1-1D | Ticket stream only, state derived (3rd alt.) | WEAKENED → storage law | 7.67e10 events/gym run | — |
| H-B1-1E | Carbon as conserved currency (3rd alt.) | KILLED as custody; SUPPORTED as check | KA-WST-10 | — |
| H-B1-2A | AUF latent in a state-space filter | SUPPORTED, amended | KA-WST-07, -16 | — |
| H-B1-2B | Survey-ratio AUF only | WEAKENED → baseline | KA-WST-06, -08 | — |
| H-B1-2C | Bottom-up stream densities | KILLED as primary; prior | Non-additive; E053 | — |
| H-B1-2D | Cell buckets + precedence + status (3rd alt.) | SUPPORTED | KA-WST-06; E401 | — |
| H-B1-3A | T0→T1→T2 on decision flip | SUPPORTED, amended | agg:3098, :3157 | — |
| H-B1-3B | Uniform best physics | KILLED | E054, E222 | — |
| H-B1-3C | Pure empirical | WEAKENED → monitor | Counterfactuals | — |
| H-B1-3D | Bound, measure first (3rd alt.) | SUPPORTED | KA-WST-11, -13 | — |
| H-B1-4A | R1 lift + TSV + Oracle, no link | SUPPORTED + sidecar | E050–E052 | — |
| H-B1-4B | Link FrankenSim now | KILLED (v1) | E047, E056; nightly | — |
| H-B1-4C | Waste catalog → TSV (3rd alt.) | WEAKENED → fallback | L22 | — |
| H-B1-4D | wastedb = matdb-shaped facts only (3rd alt.) | SUPPORTED | §1.4 M1 table | — |
| H-B2-1A | Full street VRP for every decision | KILLED; Oracle | 81.9 M route-days/season vs 1.05 ms budget | — |
| H-B2-1B | Continuous approx. + explicit ceil counts | SUPPORTED, amended | E109 reproduced; adjacency (KA-25) | — |
| H-B2-1C | Telematics τ + insertion/removal (third) | SUPPORTED T1 | Sequence-exact boundaries; accuracy test T-R2 | — |
| H-B2-1D | Kernel typed by service line (third) | SUPPORTED | Arc / node / cycle; roll-off needs no VRP | — |
| H-B2-2A | Weibull/renewal age replacement | WEAKENED | c_f is fleet state: T* 4,015 vs 2,300 h (KA-30) | — |
| H-B2-2B | Condition-based maintenance | OPEN (M3+) | Warning→failure linkage missing (DR1:517) | — |
| H-B2-2C | Fleet as service reliability (third) | SUPPORTED | E112 → 55; 95% service → 58; life 12→7 yr | — |
| H-B2-3A | Labour = soft $/h cost rate | KILLED | 14 h window and crew clauses flip decisions | — |
| H-B2-3B | Individual driver scorecards | KILLED | No in-scope decision needs person grain | — |
| H-B2-3C | Cohorts + rule packs + exposure ledger (third) | SUPPORTED | CFOI 37.4/100k, CI [26.2, 51.8] (KA-37) | — |
| H-B2-4A | Static E118 break-even suffices | WEAKENED | 15 min queue: BE 36.1→51.1 min (KA-27) | — |
| H-B2-4B | DES of scale/tipping floor by default | KILLED; T2 | Adds cost, not flips (T-X2 = 0.5) | — |
| H-B2-4C | Hour-of-day fluid queue (third) | SUPPORTED | M/M/1 2.25 min vs fluid 15 min; $431k/yr | — |
| H-B2-4D | Rail/flow control as contract + legal nodes (third) | SUPPORTED | Take-or-pay, destination predicates | — |
| H-B2-5A | Joint slate per feed × throughput | T0 yes; capex KILLED | No row for an added unit | — |
| H-B2-5B | Partition network per unit operation | SUPPORTED (1 unit) | ECS NPV +$656k → −$75k at 90→75% (KA-33) | — |
| H-B2-5C | Contract-and-quality-first node (third) | SUPPORTED default | Fee outcome flips on structure (KA-34) | — |
| H-B2-5D | Physics-first separation (fs-em, DEM) | KILLED v1 | E054: no DEM; fs-em planar only | — |
| H-B2-6A | Three-way match; metric = flags | KILLED as metric | Same flags: +$45k or −$130k year 1 (KA-35) | — |
| H-B2-6B | Shadow re-rating (expected invoice) | SUPPORTED component | Needed for rate and escalator errors | — |
| H-B2-6C | Bidirectional funnel + holdout (third) | SUPPORTED core | Cash collected (E137); fee suits (W4) | — |
| H-B2-6D | Cost-to-serve engine as core | WEAKENED | Same join; churn needs a ROUTE-02 witness | — |
| H-B4-1A | GHGRP C − W alone ranks top-N remaining life | WEAKENED | CA: 39% pairs robust at C±25%; 3/20 contradict | — |
| H-B4-1B | State-reported remaining capacity first | SUPPORTED | 68% pairs robust; holds 71% of top-100 tons | — |
| H-B4-1C | 3rd alt: intersect methods, publish contradictions | SUPPORTED | 70% robust; empties = misleading sites | — |
| H-B4-1D | Uniform depth over 2,641 LMOP + closed sites | KILLED | LMOP WIP is 2022-restated HH (E205) | — |
| H-B4-1E | 3DEP DEM differencing as primary capacity method | WEAKENED | Two epochs + settlement; validation only | — |
| H-B4-1F | GHGRP rescission kills the capacity twin | KILLED | W drift ≤5% of R at 5 yr; stale C ±58% | — |
| H-B4-1G | FRS ID is a practical A-grade cross-program key | WEAKENED | 26/70 open CA HH FRS IDs found in SWIS | — |
| H-B4-2A | Constant $/cy airspace terminal mark | KILLED | E124 flips at T* = 13.2 yr remaining life | — |
| H-B4-2B | PV shadow schedule + liability/book/fleet marks | SUPPORTED | Burn −$4.0M; T=40 accept kept (+$13.7M) | — |
| H-B4-2C | 3rd alt: nested seasons; Airspace season emits mark | SUPPORTED | Year clock to exhaustion costs ms | — |
| H-B4-2D | Full-horizon event-resolved simulation | KILLED | 780M events/world; 136 h per confirmation | ADJ-14 |
| H-B4-2E | Obligations-first + marks block PX-WST-30..39 | OPEN | Surcharge/route-cut need sealed rosters | — |
| H-B4-2F | Shared-shock pairing ρ ≥ 0.98 (n ≈ 32) | OPEN | n = 157 at ρ = 0.9; measure (T-5) | — |
| H-B4-3A | Sibling surface unchanged carries FL-1 | WEAKENED | No set-valued result; no waste nouns | — |
| H-B4-3B | MCP-first surface | KILLED | §S7.1 closure; sibling parity precedent | — |
| H-B4-3C | 3rd alt: `fwaste ask` decision templates | SUPPORTED | E124 compiles to 8 verbs, no new authority | — |
| H-B4-3D | Shadow connectors as read-only file drops first | SUPPORTED | No write credential exists | — |
| H-B4-4A | Scope by waste class (WTE, Subtitle C out) | WEAKENED | WTE 34.6 Mt (E104) is a market sink | — |
| H-B4-4B | Operate Subtitle C now for Clean Harbors | KILLED (v1) | Law, custody, determination flag | — |
| H-B4-4C | 3rd alt: scope by role (Operated/Node/Catalogue) | SUPPORTED | Markets need sinks; ops stay non-haz | ADJ-25 |
| H-B4-5A | Wedge (a) `Analog-Vertical-01` + `MVC-0` | SUPPORTED | 12/14 seams by M1 in 11 main crates | — |
| H-B4-5B | Landfill-first wedge | WEAKENED | 9/14 seams; no internalization | — |
| H-B4-5C | Collection-first wedge | KILLED | ~6/14 seams; F2 untested | — |
| H-B4-5D | Twin-first wedge | KILLED | 3/14 seams; F2/F4 untested | — |
| H-B4-5E | 3rd alt: the scale ticket orders the wedge | SUPPORTED | Only object all four parts share | — |
| H-B4-5F | §S9 ≤ 12 main crates through M1 holds | SUPPORTED | 7 at M0, 11 at M1 | — |

**v1.2 note (review R05).** H-B4-5B and H-B4-5C were decided on seam counts. GATE-WEDGE-01 (§6.3) re-opens both
on decision fidelity over three architectures and four reference decisions. The loser keeps its verdict here;
a winner other than the integrated default supersedes ADJ-27 with a dated record (BD-026).

### A.2 Adjudication rulings (ADJ-01..28)

| ADJ | Ruling | Lands in |
|---|---|---|
| ADJ-01 | Three state families: mass custody, airspace ledgers, service measures. `TransformationAccount` carries wet-mass and carbon budgets separately (KA-80, KA-81) | §14 |
| ADJ-02 | AUF is typed. The additive form is valid only for `WasteOnly`. Identification is reported. `PhysicalSettlement` is separate from `AuthorizedReusableVolume`. KA-05 and KA-16 corrected | §25 |
| ADJ-03 | Promotion needs a `FlipWitness` and bounded measurement; `SafetyPromotion` exists; VOI includes delay (KA-82); authority sets are never a tier | §8, §26 |
| ADJ-04 | `wastedb` is genuine TSV plus a sidecar; GATE-MAT-01 amended (3 real cards; decision-controlling-field test) | §47 |
| ADJ-05 | Route T0 is a screen; T1 needs a schedule witness; VRP is the boundary Oracle (KA-83; GATE-ROUTE-04) | §17 |
| ADJ-06 | GATE-XFER-02 must pass before the fluid queue is default; $431k is gross | §20 |
| ADJ-07 | Fleet availability under common shocks | §18 |
| ADJ-08 | Driver tokens for admission, cohorts for planning (KA-84) | §19 |
| ADJ-09 | MRF rows per feed class × regime with the bottleneck stated; moisture is a residual | §21 |
| ADJ-10 | Revenue assurance at M1, bidirectional (KA-85); eighth no-claim flag | §15, §12 |
| ADJ-11 | Conditional limit prices over feasible paths; catchment = dominance set; `LegalMarketDefinition` separate; KA-50 corrected; baselines `B-LDC` and `B-CUR` | §10, §30 |
| ADJ-12 | λ is a regime-tagged interval with a dual certificate, ±1 cy perturbation and degenerate flag; long-haul cap conditional (KA-86); per-ton λ/ρ admissible; book value never an identity | §25 |
| ADJ-13 | Score = consolidated cash + sealed stock continuation; `ImputedScarcityMargin` diagnostic only (PX-40; REF-610) | §42 |
| ADJ-14 | p(t) PV schedule; F2 OPEN; GATE-GYM-MARK-01 amended; full-event short-horizon oracle | §42 |
| ADJ-15 | Five seasons plus a `LiabilityTail` evaluator; arrival-tape misspecification | §42 |
| ADJ-16 | `CovenantDefinition`; cures are options | §33 |
| ADJ-17 | Correlated expansions (KA-87); cell non-fungibility | §25, §34, §39 |
| ADJ-18 | Contracts as continuation states (KA-88) | §15, §42 |
| ADJ-19 | W1–W10 are controls; GATE-WALL-03; OPEN-WALL-3 | §30 |
| ADJ-20 | Twin: hist ∪ annual; C(t) and W(t) separate; third source for DecisionGrade; density latent; life interval; no error transfer; grades A/B; owner aliases; envelope staleness (KA-89); bitemporal | Part IV |
| ADJ-21 | F3 untested; GATE-TWIN-01 amended; rescission data plan and acquisition order; HH frozen 2010–2023 | §39 |
| ADJ-22 | Releases are derived intervals only; GATE-SEAL-02 | §42 |
| ADJ-23 | α-spending; the 59-trial bound is per class | §42, §50 |
| ADJ-24 | Atomic joint admission; GATE-AUTH-02 | §43 |
| ADJ-25 | Roles Operated/Node/Catalogue; WTE and Subtitle C as Node | §3, §39 |
| ADJ-26 | Shadow results are contrasts unless randomized (REF-445) | §32 |
| ADJ-27 | Dual-track wedge; ticket-ordered seams; budget by KAs, seams and staff-weeks; GATE-WEDGE-01; KILL-WEDGE-DATA | §6, §46, §56 |
| ADJ-28 | Lever ranking: L07/L08/L01 top tier; RNG $21–31/MMBtu at $1.61–2.40/RIN; no per-lever weights; OPEN-LABOR-4 | §2 |

## Appendix B — Idea-wizard outcomes

Source: `planning/idea_wizard/IW_30_5_15.md`. Thirty ideas were generated, winnowed to 5, then extended to 15. The
file keeps the 15 not taken, each with its reason.

| IW | Idea | Lands in | Bead | Proof |
|---|---|---|---|---|
| IW-01 | Lift ledger with lever-overlap accounting | §15, §30 | BD-071 | GATE-CUST-03 (KA-90) |
| IW-02 | Envelope-event watcher | §37.3, §41.4 | BD-141 | GATE-TWIN-05 |
| IW-03 | Flight school: 12 graded levels | §42.7 | BD-109, BD-109b | GATE-AGENT-01 per-level report |
| IW-04 | Ticket-month quickstart | §14, §32 | BD-064 | GATE-STREAM-04 (KA-91) |
| IW-05 | Contradiction work queue | §37.3 | BD-044 | GATE-TWIN-06 |
| IW-06 | Incident drill families | §29, §42 | BD-112 | GATE-OBL-02 (PX-41..45) |
| IW-07 | Exact policy-diff explainer | §42.8 | BD-110 | INV-GYM-3 |
| IW-08 | Executable contract clauses | §15 | BD-070 | GATE-CUST-02 |
| IW-09 | `fwaste quote special`: robust-accept band | §25, §35 | BD-084 | GATE-DECIDE-01 |
| IW-10 | Portable verification bundle | §43 | BD-117 | GATE-VERIFY-01 |
| IW-11 | Attribute-policy scenario tapes | §26, §42.4 | BD-111b | Tapes sealed across paired seeds |
| IW-12 | Catchment scarcity report | §39 | BD-121 | `fwaste twin market` on TX/CA |
| IW-13 | Analog-world generator | §41 | BD-146 | GATE-TWIN-08 |
| IW-14 | Covenant stress clock | §33 | BD-118 | GATE-ACCT-02 |
| IW-15 | As-known-at snapshot sentinel | §36, §48 | BD-004 | GATE-DATA-02, REF-254 |

## Appendix C — MOR audited findings

Sources:
- `MOR_CASE.md` (evidence E001–E6xx);
- `MOR_CLAIMS.jsonl` (canonical ledger);
- `MODES_OF_REASONING_REPORT_AND_ANALYSIS_OF_PROJECT.md`;
- run `.mor/run-20261130T2200Z/` (validated).

Statuses were assigned by an independent auditor, never by the claim's author. The plan cites claims as C###.
"Level" is the `VerificationLevel` of ADR-CLAIM-06 (review R01): what was actually done, read from the audit
record's `execution_performed` field. A status word records agreement; the level records the check.

| Claim | Status | Level (v1.2) | Statement (first sentence) |
|---|---|---|---|
| C001 | PARTIALLY_SUPPORTED | ArithmeticReproduced | In the lifetime-binding, no-feasible-expansion regime, the PV scarcity value of a cy saved today is V_cy = m*((1+g)/(1+r))^T. |
| C002 | PARTIALLY_SUPPORTED | ArithmeticReproduced | With E124's stated inputs (10 M cy remaining, 500 kt over 5 yr at $45/t, 0.40 t/cy, $32/cy; |
| C003 | PARTIALLY_SUPPORTED | ArithmeticReproduced | Arithmetic on FACT-R Republic FY2025 figures (DR1:249, :377): landfill depletion/amortization $547M plus accretion $114M over 86 M cy consumed = $7.69/cy, i.e. |
| C004 | PARTIALLY_SUPPORTED (v1.2; audit said VERIFIED) | ArithmeticReproduced | At RNG-equipped landfills, federal D3 attribute value is first-order: LMOP's 433,700 GGE/yr per 1 Mt MSW is ~49,400 MMBtu LHV, ~642k D3 RINs/yr per Mt in place at… |
| C005 | HYPOTHESIS | ArithmeticReproduced | Model-conditional, FL-1 without an RNG project: L07 (p50 $1.21M; |
| C006 | PARTIALLY_SUPPORTED | ArithmeticReproduced | In the P01 model for FL-2 (illustrative inputs), the expected PV of an expansion (L14: p50 $54M, p10-p90 $13-138M, ~$3.9M/yr annuity at 6%/30 yr) roughly equals the… |
| C007 | PARTIALLY_SUPPORTED | ArithmeticReproduced | In the lifetime-binding, no-expansion regime, a portfolio's PV airspace-scarcity value is always concentrated in short-life sites relative to their share of use,… |
| C008 | PARTIALLY_SUPPORTED | ArithmeticReproduced | Under P01's own input ranges, the largest one-at-a-time swing input is a decision-attributable improvement fraction in 17 of 26 levers by P01's classification. |
| C009 | PARTIALLY_SUPPORTED | ArithmeticReproduced | With P01's hand grades, Spearman(p50 value, shadow-measurability grade) is -0.65 for FL-2 (n=11), -0.11 for FL-1 (n=22) and -0.03 for FL-6 (n=22). |
| C010 | VERIFIED | ArithmeticReproduced | E134's WM figure, read literally (>5,000 vehicles = ~90% of core collection fleet, i.e. |
| C011 | HYPOTHESIS | — (design) | Design (untested): score policies on consolidated in-sim cash plus terminal marks. |
| C012 | PARTIALLY_SUPPORTED | ArithmeticReproduced | Question: is L06b (safety, claims and insurance) large enough to rank with L07, L08 and L01, and so enter the wedge? In P01's model it is pivotal at the tier… |
| C013 | VERIFIED | BenchmarkRerun | GHGRP hh_hist_yr_waste_qty contains only pre-reporting years; |
| C014 | VERIFIED | BenchmarkRerun | For large TX GHGRP landfills joined at grade A/B (n=54), GHGRP-derived remaining capacity shows no detectable central bias vs TCEQ remaining tons (median ratio 1.015,… |
| C015 | PARTIALLY_SUPPORTED | BenchmarkRerun | California, using a density-free fraction-remaining ratio (GHGRP frac remaining / SWIS frac remaining; |
| C016 | PARTIALLY_SUPPORTED | BenchmarkRerun | Relative disagreement in remaining capacity grows as sites fill. |
| C017 | VERIFIED | BenchmarkRerun | Annual disposal tonnage is the best-identified per-site quantity for GHGRP reporters: GHGRP CY2023 / TCEQ FY2024 median 0.992 (boot 95% 0.957-1.069), IQR 0.915-1.139,… |
| C018 | VERIFIED | BenchmarkRerun | Remaining life is identified only coarsely with heavy tails: TX GHGRP closure-year life minus TCEQ Rem Yrs median -0.7 yr, IQR -6.0 to +3.7, /delta/ p90 63 yr; |
| C019 | VERIFIED | BenchmarkRerun | Fixed density conversion is a material error: TX reported waste-to-airspace rates for 151 Type I/IAE landfills span p10 675 to p90 1,661 lb/cy (median 1,122; |
| C020 | PARTIALLY_SUPPORTED | BenchmarkRerun | Key-based joins are weaker than R3's coverage counts imply. |
| C021 | VERIFIED | BenchmarkRerun | Error estimates are conditional on a biased sample and non-truth state data: joined TX sites are large (median FY2024 298,644 st vs 9,039 st for 93 unjoined Type… |
| C022 | PARTIALLY_SUPPORTED | BenchmarkRerun | If GHGRP HH ends after RY2023, per-site remaining capacity (not tonnage) loses its only free source for >= 12.1% of HH-reported 2023 disposal: PA 16.4, IN 12.0, OR… |
| C023 | HYPOTHESIS | ArithmeticReproduced | HYPOTHESIS: after rescission, stale annual tonnage degrades remaining-capacity identification slowly. |
| C024 | PARTIALLY_SUPPORTED | BenchmarkRerun | Owner/operator is identified at brand or entity level for ~81% (46/57) of CA A/B sites, not 72% (41/57). |
| C025 | HYPOTHESIS | — (design) | Design (untested): a hierarchical measurement model with separate per-site latents: capacity envelope C(t) with change events, cumulative W(t), density rho, and… |

**v1.2 changes after the external review.**
- **Levels (R01).** The highest level reached is `BenchmarkRerun`. AUD01 re-ran the P01 model and reproduced
  its outputs byte for byte (C001–C012), and re-ran the P02 TX/CA bench from SHA-256-checked downloads
  (C013–C024). AUD01 was a fresh-context instance of the same model family, so no row is
  `IndependentlyAdjudicated` and none is `ProspectivelyValidated`. The first external reproduction is
  GATE-REPRO-01 (M1), from the review bundle (BD-007).
- **C004 downgraded (E30).** Its price input was EPA's cellulosic waiver credit table (E603). CWCs cannot be
  traded or banked, so they are not D3 RIN observations. The energy conversion is law (1 MMBtu LHV / 77,000 Btu
  = 12.987 RIN gallons, 40 CFR 80.1415). The dollar value stays a scenario ($20.91–31.17 per MMBtu LHV at an
  assumed $1.61–2.40 per D3 RIN) until an observed D3 price series and a realized contract netback support it.
- **C007 is model-conditional (E31).** "Always" holds only with homogeneous margins, substitute access and
  rates. Counterexample: equal-use sites with (m, T) = (1, 5) and (100, 40) at 7% are worth $0.713 and $6.678
  per cy, so the long-life site carries more (§2.2).

## Appendix D — Math compendium

Every formula here has a known answer in Appendix K. Notation: t is the metric tonne, st the short ton and cy the
cubic yard. r is a real discount rate. Intervals are closed, [lo, hi].

**D.1 Exact units (KA-01, KA-66).**
- 1 lb = 453,592,370 µg; 1 st = 907,184,740,000 µg; 1 t = 10¹² µg; 1 t = 1/0.90718474 st exactly, displayed as 1.10231131 st.
- 1 yd³ = 0.764554857984 m³.
- Custody mass is an integer in µg. Conversions never round inside a balance.

**D.2 Moisture basis (KA-03).** w_dry = w_wet / (1 − w_wet); w_wet = w_dry / (1 + w_dry).

**D.3 Typed airspace utilization (ADJ-02; corrected after review P05).**
- Identity: ΔV_survey = V_w + V_c + V_occupied − S, with V_occupied masked and S credited only in active or
  interim-grade zones.
- Gross = T / (V_w + V_c). NetApparent = T / ΔV_survey. WasteOnly = T / V_w.
- The additive form ΔV = T / â_w + V_cover − S is valid only when â is `WasteOnly`.
- With Gross â, T / â_g already includes cover (KA-05 rev 2).
- Forecast: ΔV_future = T_future / AUF_waste + V_cover,future + ΔV_occupied,future − S_future. A NetApparent ratio
  already embeds past cover and settlement: forecast it directly, or remove those components first. A separate
  settlement credit on an unchanged NetApparent ratio is refused (FWASTE-REF-112).
- v1.1 called T / ΔV_survey "Gross" here, contradicting §25.2. One machine-readable identity per AUF now
  generates §25.2, this entry and the code.

**D.4 First-order decay (KA-09, KA-10; GATE-LFG-01).**
- Q(t) = Σ_i k · L0 · M_i · e^(−k (t − t_i)).
- ∫₀^∞ k L0 M e^(−kt) dt = L0 · M.
- Mass form (methane mass per waste mass): m_CH4 / m_waste ≤ DOC · DOCf · MCF · F · 16/12.
- Volume form: L0 ≤ DOC · DOCf · MCF · F · (16/12) / ρ_CH4(T_std, P_std, Z), on a declared dry or wet basis.
  KA-10: 50.0 kg CH4/Mg ÷ 0.7168 kg/m³ (0 °C, 1 atm) = 69.75 m³/Mg (corrected after review P04; v1.1 printed the
  mass form as if it were L0).
- The bound is **model-conditioned**: DOCf = 0.5 is an assumption, not physics. An observation above it opens a
  source/model inconsistency against the assumed DOC, DOCf or collection model (ADR-LFG-02).
- Buswell for cellulose: C6H10O5 + H2O → 3 CH4 + 3 CO2, giving 3 × 22.414 / 162.14 = 0.4147 L CH4/g at 0 °C, 1 atm.

**D.5 Shadow prices (§25; ADJ-12; KA-58, KA-86; rewritten after review E04/E09/E10).**
- Time-expanded network: v(K) = min Σ_t Σ_p D(0,t) c_pt x_pt subject to Σ_p a_rpt x_pt ≤ K_rt for every resource r
  and period t (lifetime airspace in cy, daily tonnage in t, gate hours, leachate in gal, equipment time),
  demand Σ_p x_pt = D_t, x ≥ 0.
- **Sign.** λ_rt ≥ 0 is the multiplier on K_rt, and dv/dK_rt = −λ_rt wherever v is differentiable. The duals form
  a `ShadowPriceVector`; each keeps its own unit, and several can bind together. Regime labels explain; they do
  not compute.
- **Certificate.**
  - primal and dual feasibility, re-checked in exact rationals, or a tolerance scaled to the problem;
  - complementary slackness;
  - one-sided finite changes Δv(+1 cy) and Δv(−1 cy) on a declared perturbation support. At a kink they differ
    and both are reported (the subgradient interval);
  - the set of optimal duals when the dual is degenerate, with a nonuniqueness flag;
  - a feasibility flag when a perturbation changes feasibility.
- **Three value objects.** Marginal value is −dv/dK at the current state. A finite change is v(K) − v(K + ΔK),
  re-solved or certified-bounded; cell-construction thresholds always use it. Continuation stock value is the
  joint value of the remaining state (ADR-AIR-06). λ(K) · K is never a stock value unless a fixture proves
  linearity over the whole interval (FWASTE-REF-124).
- The LP certifies the convex subproblem only. A new cell or a truck needs a schedule or integer witness.
- Long-haul cap: (c_transfer − c_haul_saving − c_own) × ρ, conditional on the alternative path's spare capacity
  (KA-58: $13.975/cy).

**D.6 Terminal PV schedule and acceptance (ADJ-14; KA-61, KA-62).**
- p(t) = p_T (1 + r)^−(T_w − t), sealed per world. It is a value at time t, discounted to the valuation date
  before use (ADR-GYM-01).
- Accept a load iff PV(net revenue) ≥ V_disp · (1 + r)^−T, where V_disp is the value of the displaced airspace
  at exhaustion and T the years to exhaustion.
- T* solves the equality. KA-61: PV(net revenue) = $4.0M/yr × a(5, 7%) = $16,400,790 against V_disp = $40M gives
  T* = ln(40 / 16.40) / ln(1.07) = 13.18 yr.
- Robust-accept price = the minimum price that keeps acceptance value ≥ 0 over every member of the AUF and life
  sets (KA-62: $61.78/st at AUF 0.40 st/cy, T = 8).

**D.7 Annuities (KA-71, KA-72).**
- Annuity factor a(n, r) = (1 − (1 + r)^−n) / r. KA-71: a(30, 4%) = 17.292, so $250,000/yr has PV $4,323,008.
- CRF(n, r) = r / (1 − (1 + r)^−n). KA-72: CRF(20, 4%) = 0.07358.

**D.8 Set arithmetic for twin quantities (KA-63..65).**
- R = C − W on intervals: [C_lo − W_hi, C_hi − W_lo], floored at 0 only with a typed contradiction.
- Life = R / A: [R_lo / A_hi, R_hi / A_lo].
- Members intersect: [max lo, min hi]. An empty intersection is FWASTE-REF-904 with both members shown.
- Intersection is for jointly valid constraints. Statistical intervals are fused under a named rule and
  dependence model, never intersected as if each kept its coverage: three independent 95% intervals intersect
  with coverage 0.95³ = 85.74% (review A04; FWASTE-REF-213).
- Robust order: A < B iff A_hi < B_lo. Otherwise the pair is `Indeterminate`.

**D.9 Concentration (KA-50 corrected).**
- HHI = Σ s_i² over shares in percent. A merger of a and b adds ΔHHI = 2 s_a s_b.
- Post-merger HHI = (s_a + s_b)² + Σ_rivals s_i², so Σ_rivals s_i² = HHI_post − (s_a + s_b)².
- KA-50: 6,980 − 82² = 256 is the sum over rivals totalling 18%. One rival alone would give 18² = 324.

**D.10 Power for paired confirmations (KA-68).**
- n = ⌈((z_{1−α} + z_{1−β}) · σ_d / δ)²⌉ with one-sided α.
- KA-68: α 0.025, power 0.8, σ_d/δ = 2 gives n = 32; at 4.47 it gives 157.

**D.11 Multiplicity (ADJ-23; amended after review E33).** α_i = 0.05 / [i (i + 1)] for the i-th endpoint, with
Σ_i α_i = 0.05. The bound holds only for tests that are valid under the actual adaptive process: confirmations
use fresh world blocks or a reusable-holdout mechanism, α is never reset, and sequential looks use anytime-valid
tests (ADR-GYM-14).

**D.12 Zero-escape bound (KA-69).** With 0 failures in n i.i.d. trials, the 95% upper bound is 1 − 0.05^(1/n).
n = 59 gives 0.04951. The rule of three gives 3/n, so 0/300 bounds leakage below 1% (GATE-WALL-01).

**D.13 Proper scores.** CRPS(F, y) = ∫ (F(x) − 1{x ≥ y})² dx. Lower is better. Every prospective gate compares
CRPS against a stated baseline.

**D.14 Rank agreement.** Kendall τ = (concordant − discordant) / (n (n − 1) / 2). Since review E05 it is a
diagnostic, not the certificate. Mark certification is |V̂ − V| ≤ ε on the declared state support
(GATE-GYM-MARK-01). Pairs separated by more than the combined error bound keep their order; near-ties may
legitimately reorder when true opportunity costs cross a threshold.

**D.15 The score (ADJ-13; rewritten after review E01/E02/E03; ADR-GYM-09).**
- S_H^π = Σ_{0≤t≤H} D(0,t) · FCF_t^π + D(0,H) · V_H(X_H^π, B_H^π), at one valuation date under the charter's
  `ObjectiveConvention` (currency, nominal or real, price date, valuation date, boundary, curve D(0,t)).
- D(0,0) = 1. Start before the first action. Exclude opening balances from flows. Include in-boundary
  events through H exactly once. Value the resulting state using subsequent flows only. This includes
  the survey payment and incident costs in K.6 even at H = 0. In D.18 charge acquisition once, outside U.
- *Enterprise value:* FCF = operating plus investing cash after cash tax; financing flows excluded; V_H values
  operating assets and obligations, excluding cash and financial debt.
- *Equity:* flows are distributions minus contributions; V_H = enterprise continuation + cash and restricted
  funds − debt, leases and other claims.
- The two are never combined. v1.1's S added unlevered cash *and* subtracted net debt, so operating cash counted
  twice; that formula is withdrawn and kept as a negative fixture.
- V_H is one joint continuation value of the full terminal state X_H (airspace, cells, permits, liability tail,
  contract book, fleet and other assets, working capital, deposits, tax, restricted cash, guarantees). Airspace,
  book and fleet marks are explanatory allocations of it with an interaction residual, never summed as if
  separable (ADR-AIR-06).
- Horizon-cut invariance: with an exact evaluator, moving a cash flow from the horizon into continuation leaves
  S unchanged (OR-WST-05, K.6). `ImputedScarcityMargin` is reported per load and never added.

**D.16 Fleet availability (KA-20, KA-21; ADJ-07).**
- Spare count from a binomial: P(available ≥ need) = Σ_{k ≥ need} C(N, k) a^k (1 − a)^(N − k).
- Under a common shock the count is computed on the mixture, never on i.i.d. a.

**D.17 Queues (KA-28, KA-29).** M/G/1 mean wait W_q = λ E[S²] / (2 (1 − ρ)), with E[S²] = (1 + cv²) E[S]².

**D.18 Net value of information (KA-82; rewritten after review R07/E13; ADR-DECIDE-07).**
- NetEVSI(m) = max_{π ∈ Π_m^NA} E[U_0(π)] − max_{π ∈ Π_0^NA} E[U_0(π)] − C_0(m).
- U_0 and C_0 share one valuation date; U excludes the acquisition cost. NA means nonanticipative: an action at
  time t depends only on observations released by t. Π_m includes the interim actions during the delay d_m and
  the options still open when the signal arrives, so a late signal is worth only what it can still change.
- Without identified probabilities the answer is a regret reduction or a value interval, never an expectation.
  Measurements over a shared latent are valued as a portfolio, never by adding individual EVSIs.
- Example (OR-WST-07, K.6): a $200,000 survey whose result flips the cell decision has NetEVSI +$300,000; with a
  delay past the decision window it is −$200,000 and "never measure" is correct.

## Appendix E — Public-data catalog

Source: `planning/research/R3_public_data_sources_landfills_us_canada.md` (2026-11-30). Licence tiers follow
ADR-TWIN-11. A row marked [U] is unverified at the date of research. The mirror priority list is §48.2
(ADR-DATA-06).

### E.1 Ranked sources
Rank reflects per-facility field richness × coverage × free reuse × durability.

| # | Source (`source_id`) | Per-facility fields of value | Coverage | Cadence / latest | Access | Tier | Status |
|---|---|---|---|---|---|---|---|
| 1 | EPA GHGRP Subpart HH (`epa.ghgrp_hh`) | CH4 t/yr; design capacity (metric t); open/close years; est. closure year; annual disposal t for every year since opening; GCCS wells, flow, collection efficiency; DOC, k; parent with %; FRS ID; lat/long | 1,125 MSW LFs RY2023 (933 open, 845 with GCCS) | Annual. 2010–2023 public; RY2024 withheld; RY2025 due 2027-03-10 | Envirofacts REST, FLIGHT | T1 | V |
| 2 | EPA LMOP Landfill & LFG Energy DB (`epa.lmop`) | Design capacity, waste in place + year, acceptance t/yr, open/closure year, area/depth, owner/operator, GCCS, LFG collected/flared; project MW, mmscfd, developer | 2,641 LFs (1,266 open); 542 operational projects | Says "2–3×/yr", but the latest file is **Sep 2024**; WIP year mostly 2022 | XLSX | T1 | V |
| 3 | CalRecycle SWIS + RDRS (`ca.swis`, `ca.rdrs`) | Permitted and remaining cy + date, closure date, max t/day, acreage, **EPA FRS ID**, lat/long; RDRS quarterly jurisdiction → facility tons | 139 active LFs (CA) | Live / nightly | CSV/XLSX export, Excel | T3 | V, Vd |
| 4 | TCEQ "MSW in Texas: Year in Review" + MSW data files (`tx.msw`) | Per LF: tons, remaining cy and t, lb/cy, remaining years; permit #, RN, lat/long (2 dp) | All TX MSW LFs | Annual (FY2024 is latest); list weekly | PDF + XLS | T3 | Vd |
| 5 | Michigan EGLE "Report of Solid Waste Landfilled" (`mi.rswl`) | Remaining cy, cy used, facility vs EGLE years; imports by origin state/country/county | 65 LFs | Annual (FY2025, 2026-03-11) | PDF + per-LF web pages | T3 | Vd |
| 6 | Ohio EPA Facility Data Report (`oh.fdr`) | Tons in-district / out-of-district / out-of-state; remaining cy and t; AMDWR; compaction; **posted tip fees per LF and per transfer station** | All OH LFs | Annual (2025) | PDF | T3 | Vd |
| 7 | NC DEQ Solid Waste Annual Report (`nc.swar`) | Remaining permitted/constructed cy and t, density, years, last survey date; facility import/export; **per-facility tip fees**; facility list with lat/long | All NC permitted | Annual (FY24-25) | PDF/XLSX (edocs) | T3 | Vd |
| 8 | Georgia EPD remaining capacity + quarterly tonnage (`ga.epd`) | Remaining capacity, fill rate, years, fill date; quarterly tons; facility list with lat/long | All GA permitted | Annual / quarterly (2025) | XLSX | T3 | Vd |
| 9 | EPA FRS (`epa.frs`) | 12-digit registry ID ↔ program IDs (ICIS-Air, NPDES, RCRAInfo, GHG, TRI), NAICS/SIC, alternative names | All EPA-regulated | Page 2026-04-30 | ZIP (732 MB) | T1 | V |
| 10 | EPA ECHO bulk (`epa.echo`) | Inspections, violations, formal actions, penalties (CAA/CWA/RCRA); air-program flags | All EPA-regulated | Weekly (2026-11-20) | ZIP | T1 | V |
| 11 | DOJ Antitrust waste decrees (`doj.waste`) | Divested LF/TS names **with street addresses**; county-defined markets; shares/HHI; competitor counts | 5 decrees 2008–2021 | Event | HTML/PDF | T1 | Vd |
| 12 | SEC EDGAR 10-K/40-F (`sec.edgar`) | Company aggregates (counts, airspace, life buckets); per-site only for CLH and US Ecology (historical) | WM, RSG, WCN, CWST, GFL, CLH | Annual (FY2025) | EDGAR APIs | T3 | Vd |
| 13 | ECCC GHGRP Canada (`eccc.ghgrp`) | Per-gas t and CO2e, NPRI xref, CRA Business Number, DUNS, lat/long | 145 LFs (2024) | Annual (2024) | CSV | T2 | Vd |
| 14 | ECCC NPRI (`eccc.npri`) | Releases/disposals/transfers; geolocation (39 fields) | 159 NAICS 562210 filers (2025) | Annual (2025) | CSV | T2 | Vd |
| 15 | Ontario Landfills + LFG 2010–2025 (`on.lf`) | ECA #, status, owner; LFG collected m³, flared/used %, MWh, RNG | 2,458 sites; LFG sites | 2026-05 / 2026-07 | CSV/XLSX | T2 | Vd |
| 16 | Indiana IDEM quarterly waste received/sent (`in.idem`) | Facility × origin state × origin county × waste type tons | All IN facilities | Quarterly (to 2025-12-31) | XLSX | T3 | Vd |
| 17 | Wisconsin DNR landfill tonnage (`wi.dnr`) | Tons by 33 fee categories; out-of-state (5 states); capacity cy Jan-25/Jan-26; site life | All WI LFs | Annual (2025) | PDF/XLSX | T3 | Vd |
| 18 | USGS 3DEP lidar/DEM (`usgs.3dep`) | Bare-earth surfaces → volume/airspace change | National baseline complete 2026-09-30 | Project epochs | TNM | T1 | V |
| 19 | EIA-860 / EIA-923 (`eia.860923`) | LFG and MSW power plants: capacity, generation, fuel use | All ≥1 MW plants | Final 2025 (Sep 2026); monthly through Sep 2026 | ZIP | T1 | V |
| 20 | Census CBP / Economic Census / QCEW (`census.econ`) | Establishments, employment, payroll by NAICS 562111/562212/562920; landfilling NAPCS $11.11B (2022) | County / national | Annual / 5-yr | API (key) / ZIP | T1 | Vd |
| 21 | BLS PPI/OEWS/CES + EIA diesel (`bls.*`, `eia.diesel`) | Price and wage indices (no landfill PPI exists) | National / area | Monthly / annual | API, FRED | T1 | Vd |
| 22 | EPA RFS EMTS (`epa.emts`) | D3 RIN generation (national, monthly), RIN prices | National | Monthly (Oct 2026) | CSV / Qlik | T1 | Vd |
| 23 | FMCSA Company Census (`fmcsa.census`) | USDOT #, legal/DBA name, power units, drivers, `crgo_garbage` flag, address, DUNS | 4.54 M entities; 129,376 active with garbage flag | Daily (2026-11-30) | Socrata API | T1 (U: no licence field) | V |
| 24 | EPA recycling-infrastructure layers + Excess Food Opportunities Map (`epa.rimom`, `epa.efom`) | 421 MRFs, other recyclers (name/address/NAICS/feedstock); compost + AD facility layers | National | 2023 MRF edit; EFOM v3.1 (2026-04-22) | ArcGIS REST | T1 | V / P |
| 25 | NASA EMIT CH4 plume complexes V002 (`nasa.emit`) | Plume ppm·m, emission rate where criteria are met | Opportunistic, 60 m | Ongoing (V001 retired 2026-03-26) | LP DAAC | T1 | P |
| 26 | Carbon Mapper portal (`cm.portal`) | Landfill plume emission rates (Tanager, AVIRIS, GAO) | Targeted | Ongoing | Portal / API (account) | **T4** | V (terms) |
| 27 | OSM `landuse=landfill` (`osm.landfill`) | Footprint polygons, names | 3,494 US, 2,921 CA polygons | Continuous | Overpass / PBF | **T4** | V |

---

### E.2 State-by-state matrix
**Key:** Cap = remaining capacity published per landfill; Tons = per-facility tons received; Orig = origin detail; Tip
= posted tip fees; Coord = coordinates in the facility list. "—" = not published / not found. All entries are Vd
unless marked. **No state source states an open licence (T3 default).**

| State | Primary source(s) and URL | Cap | Tons | Orig | Tip | Coord | Format / latest / cadence | IDs | Notes and quality |
|---|---|---|---|---|---|---|---|---|---|
| **CA** | SWIS exports https://www2.calrecycle.ca.gov/SolidWaste/Site/DataExport ; RDRS https://www2.calrecycle.ca.gov/RecyclingDisposalReporting/Reports ; tonnage https://www2.calrecycle.ca.gov/LandfillTipFees | cy + date + closure date | Quarterly, Q1 1990–Q2 2026 | Jurisdiction → destination, quarterly; out-of-state exports | 2015 study only | Y | CSV/XLSX live; RDRS Excel nightly | SWIS `NN-AA-NNNN`; separate RDRS ID; **FRS ID (114/139)** | UTF-16LE CSV; header shifted one column after "ZIP Code"; capacity dates 2001–2026 |
| **TX** | AS-187/25 https://www.tceq.texas.gov/downloads/permitting/waste-permits/publications/as-187-25-english.pdf ; list https://www.tceq.texas.gov/assets/public/permitting/waste/msw/msw-facilities-texas.xls | cy + t + lb/cy + years | Y | Statewide only (Mexico 2,215 t; 8 states 242,624 t) | State average only | Y (2 dp) | PDF annual (FY2024; FY2025 not yet posted); list weekly | Permit `1009A`; RN | Per-facility reports in Central Registry |
| **PA** | SSRS CSV `cedatareporting.pa.gov/...Waste_Landfills&rs:Format=CSV` ; Power BI disposal info | **—** | Power BI (P) | Power BI by origin (P); legacy PDFs by county/state of origin end **2019 Q1** | — | Y | CSV live | 6-digit permit `100xxx` | Average and max daily volume and closure date only |
| **NY** | data.ny.gov `2fni-raj8` ; annual-report PDFs `extapps.dec.ny.gov/fs/projects/SWMF/...` ; 2020 capacity chart | Per-LF PDF (constructed cy, remaining life, permitted-not-built) | PDF | Service area incl. NJ, PA | — | Y (mixed CRS) | Socrata (2026-04-21); PDFs through 2024 | `50S08`-style | 79 rows have implausible northings |
| **FL** | 2025 SW Mgmt Report https://floridadep.gov/waste/waste-reduction/content/2025-solid-waste-management-report ; 2025 Capacity Study appendix ; ArcGIS `ca.dep.state.fl.us/.../DWM_WASTE_ICR_BACKG/MapServer/1` | 39 Class I LFs (one-off, as of 2025-01-01) | County | — | **County** | Y (DMS) | PDF / XLSX / REST (14,068 records) | WACS ID | Capacity study is not recurring |
| **MI** | FY2025 report https://www.michigan.gov/egle/-/media/Project/Websites/egle/Documents/Legislative/MMD/Part-115/Report-FY25-Landfilled-Solid-Waste.pdf ; per-LF WDS pages | cy + facility vs EGLE years | Y | **Origin state/country; MI county** | — | — | PDF annual (FY Oct–Sep) | WDS # + EPA ID | 22.6 Mt FY25; 18% imported (Canada 14%) |
| **OH** | 2025 FDR https://dam.assets.ohio.gov/image/upload/epa.ohio.gov/Portals/34/document/general/2025-Facility-Data-Report.pdf | cy + t + years + AMDWR | Y | In/out-of-district/out-of-state; district flows | **Facility** | — | PDF annual (2025) | **Name only** | Old edition URLs return 404, so mirror; some negative volumes |
| **IL** | 2025 Landfill Capacity Report https://epa.illinois.gov/content/dam/soi/en/web/epa/topics/waste-management/landfills/landfill-capacity/documents/2025LandfillCapacityReportFinal.pdf | cy + years | cy only | — | — | — | PDF annual (39th ed.) | **Name only** | "Gate cy"; method changed in 2024 |
| **VA** | 2025 Annual SW Report (CY2024), read via RD1017 https://rga.lis.virginia.gov/Published/2025/RD1017/PDF | t + years | Y | Statewide by state (MD 44.8%, NY 18.4%, DC 12.5%) | — | — | PDF annual | `SWP###` | DEQ converts cy → t at 1,000 lb/cy; deq.virginia.gov returns 403 |
| **GA** | https://epd.georgia.gov/permitted-solid-waste-facilities (remaining-capacity XLSX 2013–2025; tonnage by quarter 2003–2025; facility list) | cy + fill rate + years | Quarterly | — | — | Y | XLSX | `002-009D(MSWL)` | Duplicate capacity rows; (90, 0) coordinates |
| **NC** | FY24-25 report page (deq.nc.gov) + edocs XLSX/PDF | cy + t + years + survey date | 5-yr | **Import/export by facility** | **Facility** | Y | Annual FY | `0104-MSWLF-1994` | edocs needs a cookie |
| **WA** | https://ecology.wa.gov/research-data/data-resources/solid-waste-recycling-data | **—** | Y (incl. OR LFs receiving WA waste) | WA-origin only | County 2012–2025 | — | XLSX (2024) | SiteActivityId | Annual status report discontinued |
| **OR** | 2024 MRWG report + Disposal Study supplements | — | Wasteshed / Metro | Excludes out-of-state | — | — | PDF/XLSX (P) | Permit # | Out-of-state tons are reported to DEQ but not published (records request) |
| **IN** | https://www.in.gov/idem/waste/resources/solid-waste-reporting | — (survey maps not posted) | Quarterly | **Origin state + county** | — | — | XLSX 1991–2025 | `CC-NN` | 60,000 rows exactly (check truncation) |
| **WI** | https://dnr.wisconsin.gov/topic/Landfills/fees.html (2025 tonnage PDF/XLSX) | cy + life | Y (33 categories) | 5 neighbour states | 2019 PDF | — | Annual (2025) | 4-digit license | Life "methods vary" |
| **MN** | MPCA GIS https://gisdata.mn.gov/dataset/util-solid-waste ; Metro Policy Plan | Metro only | — | Metro → WI/IA | — (U) | Y | REST daily | `SW-56` | pca.state.mn.us blocks bots |
| **MA** | Facility lists (Aug 2026) https://www.mass.gov/doc/list-of-active-landfills-in-massachusetts-august-2026/download ; 2024 SW Data Update | Permitted t/day + closure year | Y | Exports/imports by state | — | — | PDF annual | Reg Obj Acct | Exports 3.11 Mt |
| **NJ** | ArcGIS `mapsdep.nj.gov/.../Utilities/MapServer/28` (stale, 2021) | — (U) | — (U) | — | — | Y | REST | NJEMS PI, 5-char SW ID | **dep.nj.gov blocks bots (403); disposal-rate PDFs ≤2022 (U)** |
| **MD** | CY2024 report https://dlslibrary.state.md.us/publications/Exec/MDE/WMA/EN9-204(n)(5)_CY2024.pdf | cy + t + year reached | Y | Imports/exports by state | — | — | PDF annual | — | Capacity reached year "4158" |
| **VT** | 2024 Diversion & Disposal Report ; Capacity Report (2026-08-03) | NEWSVT ~20 yr | Y | Out-of-state | — | — | PDF | — | Coventry 600,000 t/yr permitted |
| **SC** | FY2025 report https://www.scstatehouse.gov/reports/DES/OR-2834%20FY2025%20SW%20Annual%20Report.pdf | Life by class | (P) | Import/export | State average | — | PDF | — | — |

**Leads (P or U):** KY annual waste-quantity XLSX (P); TN Class I remaining-life survey 2023 (P); LA biennial capacity
report 2023 (P); CO disposal statistics (P); AL, UT, NV, MO, AZ (U). Not checked: CT, NH, ME, RI, DE, WV, KS, NE, OK,
AR, MS, IA, SD, ND, MT, ID, NM, WY, HI, AK. Secondary: NEWMOA "Solid Waste Disposal Capacity in the Northeast"
(2026-08),
https://www.newmoa.org/wp-content/uploads/2026/08/Solid-Waste-Disposal-Capacity-in-the-Northeast-2024-amended.pdf (its
NJ total appears copied from NY).

---

### E.3 Canada
| Source | URL | Fields / grain | Latest | Licence | Notes |
|---|---|---|---|---|---|
| **ECCC GHGRP** | https://open.canada.ca/data/en/dataset/a8ba14b7-7f23-462a-bdbb-83b0ef629823 (`PDGES-GHGRP-GHGEmissionsGES-2004-Present.csv`) | 82 fields: GHGRP ID (`G#####`), NPRI ID, NAICS, legal/trade name, **CRA Business Number, DUNS**, lat/long, per-gas t, CO2e | **2024** (1,879 facilities; file 2026-07-24) | OGL-Canada (T2) | 145 NAICS 562210 LFs ≈ 7.59 Mt CO2e CH4; 62 have NPRI ID = 0; Cowansville coordinates off ~100 km |
| **ECCC NPRI** | https://open.canada.ca/data/en/dataset/40e01423-7728-429c-ac9d-2954385ccdfb (bulk CSVs on ECCC Data Mart) | Releases/disposals/transfers 1993–present; geolocation (39 fields) | **2025** (dataset 2026-11-26) | OGL-Canada (T2) | **No landfill-specific trigger**; 562210 mixes oilfield and hazardous-waste firms; cp1252 |
| **Landfill Methane Regulations SOR/2025-279** | https://laws.justice.gc.ca/eng/regulations/SOR-2025-279/FullText.html | ~180 LFs; triggers at ≥664 t CH4/yr (open) or ≥1,000 (closed); surface surveys; ≥98% destruction; annual report to ECCC by June 1 | Final, registered 2025-12-12 | Crown (T2) | **No public registry clause found** (U whether ECCC will publish) |
| **StatCan 38-10-0032-01** Disposal of waste by source | https://www150.statcan.gc.ca/n1/tbl/csv/38100032-eng.zip | Province × residential / non-residential, 2002–2024 (biennial) | 2024 (released 2026-06-17) | StatCan Open Licence (T2) | Canada 27.50 Mt; ON 11.42 Mt; QC 5.74; AB 4.12; BC 2.99. Diversion: 38-10-0179-01. 38-10-0036 (local-government landfill costs) ends 2018. |
| **Ontario Landfills** | https://files.ontario.ca/moe_mapping/downloads/3Land/Landfills/Ontario_Landfills.csv | ECA_NUMBER, status, client, site, municipality: 2,458 rows (641 open) | File 2026-05-21 | OGL-Ontario (T2) | **No coordinates, no capacity** |
| **Ontario LFG 2010–2025** | https://files.ontario.ca/moe_mapping/downloads/1Air/Landfill_Gas_2010-2025.xlsx | ECA, approved volume, LFG m³, % flared/used, destruction efficiency, MWh, RNG m³, % CH4 | 2026-07-27 | OGL-Ontario (T2) | Best Canadian per-site time series |
| Ontario large landfills (historical) | https://files.ontario.ca/opendata/large_landfills.csv | Approved and remaining capacity m³, lat/long (31 sites) | 2014 | OGL-Ontario | Data 2010–11 |
| Ontario ECA search | https://www.ontario.ca/page/list-environmental-approvals-and-registrations | ECA PDFs (`accessenvironment.ene.gov.on.ca/instruments/<ECA>-<nn>.pdf`) | Live | Crown (T3) | Map search capped at 1,000 results; no bulk export (P) |
| W2RO (ex-OWMA) State of Waste | https://www.w2ro.org/articles/2025-w2ro-state-of-waste-in-ontario-landfill-report | 12.75 Mt landfilled; 27% exported to US; 125.61 Mt remaining; run-out 2037 | 2025-12 (2024 data) | © (T3) | Aggregates only |
| **Alberta DRAS EPEA waste** | https://geospatial.alberta.ca/mimas/rest/services/dras/epea_waste_management/MapServer | 1,508 active authorizations (157 landfill registrations ≤10 kt) | Live | "Obtain permission before reusing" (T3) | Large landfills are under EPEA approvals in the Authorization Viewer (P) |
| **BC AMS authorizations** | https://www2.gov.bc.ca/assets/gov/environment/waste-management/waste-discharge-authorization/datamart/all_ams_authorizations.xlsx | 9,137 rows; 268 active MSW management; lat/long | 2026-11-10 | OGL-BC (T2) | **Longitudes stored positive**; Excel-serial dates |
| BC MSW disposal rates | https://catalogue.data.gov.bc.ca/dataset/d21ed158-0ac7-4afd-a03b-ce22df0096bc | Regional district × year tonnes, 1990–2024 | 2024 | OGL-BC (T2) | — |
| Metro Vancouver / Vancouver LF | `metrovancouver.org/services/solid-waste/Documents/`; `vancouver.ca/files/cov/2025-annual-report-vancouver-landfill.PDF` | WTE annual reports; Vancouver LF 741,654 t (2025) vs 750,000 t/yr limit (P) | 2025 | © (T3) | — |
| **Quebec LET list** | https://www.environnement.gouv.qc.ca/matieres/reglement/LET-autorise-exploitation.pdf | Region, MRC, municipality, NAD83 coordinates, holder (~38 LETs) | 2024-03-19 | © (T3) | No tonnage; no ID |
| Québec LET leachate | https://www.donneesquebec.ca/recherche/dataset/2b945a95-e65e-4cf4-8792-b73e291c0919 | `ID_SITE_INDUSTRIEL`, effluent volumes and loads, 1996–2023 (40 LETs) | 2026-01-06 | CC-BY 4.0 (T2) | Gives a stable Quebec site ID |
| RECYC-QUÉBEC Bilan GMR 2023 | https://www.recyc-quebec.gouv.qc.ca/sites/default/files/documents/bilan-gmr-2023-elimination.pdf | 39 LETs received 5.33 Mt (aggregated) | 2025-06-17 | © (T3) | Per-site "redevances" tonnage not public |
| BAPE reports | e.g. Rapport 394, https://voute.bape.gouv.qc.ca/dl?id=00000747715 | Expansion capacity, e.g. 4,592,994 m³ to 2048 | Event | © (T3) | The best Quebec per-site capacity facts |
| SK / MB / NS | SK `gis.saskatchewan.ca/egis/rest/services/Saskatchewan_Solid_Waste_Management/FeatureServer/0`; MB permit registry `manitoba.ca/sd/eal/registries/6000wmfpermits/...`; NS https://data.novascotia.ca/d/mp68-kdz7 | SK 837 points with permit #; MB permit PDFs; NS municipal totals | 2025–26 | SK U; MB T3; NS T2 | No facility capacity anywhere |

**Company side:** Clean Harbors' Lambton (ON) and Ryley (AB) hazardous landfills appear in its 10-K table. GFL reports
Canadian airspace only in aggregate.

---

### E.4 Gaps and best proxies
| Gap | Why | Best proxy |
|---|---|---|
| Collection routes, stops, lifts, route hours | Private operational data | CBP/QCEW establishments; OEWS wages; FMCSA fleet; NYC CWZ awards; municipal franchise contracts |
| Customer contracts and price per account | Private | NYC BIC caps and CWZ calculator; municipal franchise rate schedules; PPI 562111 (index only) |
| **Actual tip fees paid** (vs posted); volume discounts; special-waste pricing | Private; vertically integrated firms internalize | Posted gate rates (OH, NC, FL, WA, municipal sheets); EREF averages (T4); Economic Census NAPCS landfilling receipts ÷ tons (national implied $/t) |
| **Internal transfer pricing** (collection → own landfill) | Intra-company | 10-K "intercompany revenue" totals; DOJ decrees (vertical foreclosure narrative) |
| Remaining airspace for private sites in PA, WA, OR, IN, NJ, AZ, NV | Not published | DEM differencing; GHGRP design capacity minus cumulative disposal (from `hh_hist_yr_waste_qty`); permit documents; records requests |
| Per-site cell construction schedule and capex; closure / post-closure financial assurance | In permit files, not datasets | FL financial-assurance XLSX (316 facilities; Vd); state permit dockets; 10-K aggregate capping/closure |
| Scale-house transactions, daily peaks, truck mix | Private | Permit daily limits; AMDWR; operating days |
| Waste composition by site | Rare | GHGRP `hh_waste_qty_details` (DOC, waste types); state waste characterization studies (not catalogued here) |
| MRF throughput, residue %, bale sales | Private / paid | EPA RIMOM list (no throughput); NERC MRF commodity value survey (U); SMP via Resource Recycling (T3/T4) |
| GHGRP RY2024+; Quebec per-site tonnage; Canadian methane-regulation reports | Withheld or unpublished | EIP FOIA copy (T3); BAPE reports; access-to-information requests |

---

### E.5 External-review source register (v1.2)

Sources cited by the external review of 2026-11-30, with the plan sections that rely on them. They were cited, not
re-fetched, for v1.2; each is re-verified into `sources.toml` with its retrieval date at M0 (ADR-DATA-06).

| ID | Source | Supports | Used in |
|---|---|---|---|
| E-S1 | FASB, Accounting for Environmental Credit Programs project page: https://fasb.org/page/PageContent?pageId=%2Fprojects%2Frecently-completed-projects%2Faccounting-for-environmental-credit-programs.html | ASU 2026-02 issuance, scope, recognition, effective dates, early adoption | VI §49 (ADR-FA-07; E25) |
| E-S2 | ASU 2026-02 full text: https://storage.fasb.org/ASU%202026-02.pdf | RIN examples; income-tax-credit exclusion; measurement and transition | VI §49 (E25) |
| E-S3 | EPA cellulosic waiver credits: https://www.epa.gov/renewable-fuel-standard/cellulosic-waiver-credits-under-renewable-fuel-standard-program ; 40 CFR 80.1409–80.1414 (govinfo) | CWCs are not tradable D3 RIN observations; energy conversion basis | I §2.2; App. C, J (C004, E603; E30) |
| E-S4 | IFRS, IAS 8 summary: https://www.ifrs.org/issued-standards/list-of-standards/ias-8-basis-of-preparation-of-financial-statements/ | Estimate changes vs prior-period errors | IIIc §33; VI §49 (E27) |
| E-S5 | Washington State Auditor, governmental landfill accounting: https://sao.wa.gov/book/export/html/1075 ; GASB guidance: https://storage.gasb.org/gasbi-6.pdf | Current-cost, capacity-used recognition; fund applicability | IIIb §28; VI §49 (E26) |
| E-S6 | IRS transfer-pricing FAQ: https://www.irs.gov/businesses/international-businesses/transfer-pricing-documentation-best-practices-frequently-asked-questions-faqs ; 26 CFR 1.482-1 | Transfer prices with real tax consequences | IIIc §30.5 (E19) |
| E-S7 | King County disposal fees: https://kingcounty.gov/en/dept/dnrp/waste-services/garbage-recycling-compost/solid-waste-facilities/disposal-fees | Posted components and classes are not a universal paid-price ceiling | IIIc §30.3 (E17) |
| E-S8 | IFRS, IAS 7 summary: https://www.ifrs.org/issued-standards/list-of-standards/ias-7-statement-of-cash-flows.html | Operating, investing and financing boundaries | V §42.5 (ADR-GYM-09; E02) |
| E-S9 | Boyd and Vandenberghe, Convex Optimization: https://web.stanford.edu/~boyd/cvxbook/bv_cvxbook.pdf | Signed sensitivity; dual subgradient bounds | IIIb §25.5; App. D.5 (E10) |
| E-S10 | Goyal and Grand-Clément, Robust MDP: Beyond Rectangularity: https://arxiv.org/abs/1811.00215 | Coupled vs rectangular uncertainty | IV §41; V §42.4 (E11) |
| E-S11 | Aronow and Samii, interference framework: https://isps.yale.edu/resource/estimating-average-causal-effects-under-general-interference-with-application-to-a-social | Assignment, exposure and estimand under interference | IIIc §32 (E22) |
| E-S12 | Dwork et al., reusable holdout: https://arxiv.org/abs/1506.02629 | Adaptive analysis and holdout reuse | V §42.6; App. D.11 (E33) |
| P-S01 | EPA, 2018 SMM fact sheet and tables: https://www.epa.gov/sites/default/files/2021-01/documents/2018_ff_fact_sheet_dec_2020_fnl_508.pdf | Composition includes Other 2.9%; generated and landfilled mixes differ | VI §47 (P09) |
| P-S02 | FHWA, Bridge Formula Weights: https://ops.fhwa.dot.gov/freight/publications/brdg_frm_wghts/index.htm | Gross, axle, tandem and spacing limits are distinct | IIIa §17 (P13) |
| P-S03 | FMCSA, Hours of Service summary: https://www.fmcsa.dot.gov/regulations/hours-service/summary-hours-service-regulations | Driving and duty limits; short-haul conditions | IIIa §17 (P11, P13) |
| P-S04 | EPA, Stationary Refrigeration Safe Disposal: https://www.epa.gov/section608/stationary-refrigeration-safe-disposal-requirements | Intact appliances may move; the final disposer ensures recovery | IIIa §22.2 (P15) |
| P-S05 | EPA GHGRP Subpart HH: https://www.epa.gov/ghgreporting/subpart-hh-municipal-solid-waste-landfills | Generation, recovery, collection efficiency, oxidation and destruction are distinct | IIIb §26 (P19) |
| P-S06 | EPA LMOP RNG flow-rate tool: https://www.epa.gov/lmop/renewable-natural-gas-flow-rate-estimation-tool | Wellfield adjustment for nitrogen specs changes flow | IIIb §26 (P20) |
| P-S07 | EPA LMOP, Basic Information about Landfill Gas: https://www.epa.gov/lmop/basic-information-about-landfill-gas | Treatment stages, impurities, compression, tail gas | IIIb §26 (P20) |
| P-S08 | 40 CFR 258.71: https://www.ecfr.gov/current/title-40/chapter-I/subchapter-I/part-258/subpart-G/section-258.71 | Current-dollar third-party maximum closure estimate; annual inflation | IIIb §28 (P22) |
| P-S09 | 40 CFR 258.61: https://www.ecfr.gov/current/title-40/chapter-I/subchapter-I/part-258/subpart-F/section-258.61 | State-adjustable post-closure period; release certification | IIIb §28 (P22, P23) |
| P-S10 | EPA, Basic Information about Anaerobic Digestion: https://www.epa.gov/anaerobic-digestion/basic-information-about-anaerobic-digestion | Co-digestion; biogas; digestate products | IX §59.4 (P25) |
| P-S11 | EPA, Lithium-ion Battery Fires in Waste Management (2021): https://www.epa.gov/system/files/documents/2021-08/lithium-ion-battery-report-update-7.01_508.pdf | Incident set is incomplete and non-random | IX §59.5 (P26) |
| P-S12 | Justice Canada, Landfill Methane Regulations SOR/2025-279: https://lois-laws.justice.gc.ca/eng/regulations/SOR-2025-279/FullText.html | Applicability and compliance clock | IV §40 (P27) |
| P-S13 | ECCC explanation and Canada Gazette final regulation: https://gazette.gc.ca/rp-pr/p2/2025/2025-12-31/html/sor-dors279-eng.html | Impact analysis; policy clock | IV §40 (P27) |

## Appendix F — Licensing and confidentiality

**F.1 Rights per dataset release, theme and use (ADR-TWIN-11; replaced after review A17).**

A use is admitted by the release's `DatasetRights` fields, not by a tier: copyright or database licence;
attribution; redistribution; derivative-database obligations; commercial use; contractual access terms; tenant
confidentiality; export permission. Uncertain rights go to `RightsUnresolved`; no restriction is invented
(FWASTE-REF-250). The tiers survive as a display summary only.

| Display tier | Sources | Rule |
|---|---|---|
| T1 | US federal works (17 U.S.C. §105); explicit no-restriction statements | Attribute the source |
| T2 | OGL-Canada, provincial OGLs, StatCan Open Licence, CC-BY 4.0 | Attribution string kept per record |
| T3 | Most US state sources; SEC filings; trade press; NGO FOIA copies | Facts only; no bulk republication of text |
| T4 | Genuinely restricted or paid: EREF, WBJ, SMP, Fastmarkets/OBM, Carbon Mapper terms | Research sandbox unless the contract allows more |

Open geodata is not T4 (v1.1 put ODbL there as if it barred commercial use; it does not):

| Dataset (release) | Licence | Route |
|---|---|---|
| OpenStreetMap | ODbL 1.0: commercial use allowed; attribution; share-alike for derivative databases | Isolated open-road service; outputs carry attribution and share-alike duties; Produced Work vs derivative database decided per use (OPEN-GEO-1) |
| Overture Base, Buildings, Divisions, Transportation | ODbL | As OpenStreetMap |
| Overture Places | Mixed: CDLA Permissive 2.0, Apache 2.0 and CC0 sources | Per-source attribution; permissive route |
| Overture Addresses | Varied permissive sources | Per-source rights record |
| Microsoft GlobalMLBuildingFootprints (current release) | CDLA Permissive 2.0 | Permissive route; the mirrored release keeps its own licence (an older Microsoft source was ODbL) |

**F.2 `wastedb` pack tiers (§47.4).**
- T-OPEN: pack with attribution.
- T-FACTS: facts with citation, pending counsel (OPEN-MAT-1).
- T-SPEC: identifiers and limits as facts at most, never text.
- T-PROPRIETARY: never packed.
- T-QUARANTINE: never exported.

**F.3 Tenant data.**
- Every Shadow tenant has its own compartment. No byte crosses compartments or reaches the national twin
  (W10; FWASTE-REF-705).
- Consent, processing and retention terms are signed before any tenant data is admitted (OPEN-FIELD-2).
- Connectors are read-only; write-scoped credentials are refused (FWASTE-REF-303).

**F.4 Personal data.**
- Drivers are tokens (`DriverToken`); customers are opaque party ids. Names and addresses never enter a memo, tag
  or journal entry.
- Cohort cells below 5 are suppressed (GATE-LABOR-01).

**F.5 Outbound requests.**
- Fair-access rules are honored (SEC ≤ 10 requests/s).
- Contact strings in User-Agent headers are configured by the installing operator, never defaulted from any
  user's personal details. A generic client name is used where a contact is optional (ADR-DATA-02).

**F.6 Competition.**
- The wall W1–W10 governs what pricing may read (§30).
- `competition_law_clearance_claim` is always false.
- Multi-tenant use in one catchment waits for counsel (OPEN-WALL-1, OPEN-WALL-3).

## Appendix G — Glossary

| Term | Meaning |
|---|---|
| AbsorbingLevel | Where a season state may end: `Cell`, `Site`, `LegalEntity` or `Portfolio`; a site's exhaustion is not the company's end (review E15) |
| ADC | Alternative daily cover: tarps, foam, green waste and similar, in place of 6 in of soil |
| ADJ | An adjudication ruling (ADJ-01..28) that resolves conflicts between Brenner passes; it governs |
| Airspace | Permitted volume available for waste and cover at a landfill, in cy |
| AUF | Airspace utilization factor, st or t per cy consumed; typed `Gross` = t/(V_w + V_c), `NetApparent` = t/ΔV_survey, `WasteOnly` = t/V_w (D.3; review P05) |
| B-LDC, B-CUR | Frozen baselines: least-delivered-cost feasible disposal at posted price; current routes and dispositions |
| Bitemporal | Storing both when a fact was true (`valid_from`) and when it was known (`known_from`) |
| Catalogue, Node, Operated | Scope roles: listed only; a market sink with observed paths; run by an agent in Sim |
| Catchment | The set of origin cells for which a site is on a cost-dominant feasible path |
| Charter, Mandate, Desk | A Sim company's constitution; a scoped grant of verbs and exposure; a decision team acting under mandates |
| ConfirmationRequest | The scored unit: a frozen policy, estimand, baseline slate, season, seeds, power and cut |
| ContinuationStockValue | The joint continuation value of the remaining enterprise state; component marks are explanatory allocations of it with an interaction residual (ADR-AIR-06) |
| CRPS | Continuous ranked probability score; a proper score for a forecast distribution |
| CustodyMass | Exact as-received mass in integer µg, carried on scaled edges |
| DatasetRights | Rights fields for one dataset release, theme and use: licence, attribution, redistribution, derivative-database duties, commercial use, access terms, confidentiality, export (ADR-TWIN-11) |
| DecisionCard | A decision with its set-valued inputs, flips, robust action if any, and cheapest separating evidence |
| DOC | Degradable organic carbon; drives landfill gas generation |
| Envelope (permit) | The permitted capacity C(t) of a site, with its change events |
| FiniteCapacityChangeValue | v(K) − v(K + ΔK), re-solved or certified-bounded; used for every cell-construction threshold (§25) |
| FMT-ENV-1 | The single JSON envelope every verb returns |
| FOD | First-order decay model of landfill gas generation |
| `fwaste-gaterun`, `fwaste-verify` | The registered gate runner that executes gates and writes attested `GateRecord`s; the small std-only offline checker of those records (ADR-VER-02) |
| Gate class | `exit` blocks its milestone; `cap` withdraws one capability on failure; `review` is a post-exit review; `monitor` is a standing monitor (ADR-VER-08) |
| GateRecord | A record of a gate run, written by `fwaste-gaterun` and checked offline by `fwaste-verify`; the only evidence that closes a milestone or bead |
| Grade A/B/C/U | Identity-edge grades: same id or crosswalk; geometry + name; screen only; unknown |
| HH, TT | GHGRP subparts for MSW landfills and industrial waste landfills |
| ImpactOfEvidence | The decisions, cards and receipts that a changed evidence item invalidates, computed incrementally (ADR-IMPACT-01, §60.1) |
| Indeterminate | A decision whose ranking flips inside its input sets; never rendered as a single action |
| KA, KAT | Known answer (exact inputs → expected outputs); accounting known-answer test |
| λ | The airspace entry of the `ShadowPriceVector`: λ ≥ 0 with dv/dK = −λ where differentiable, one-sided at kinks, certified (D.5) |
| LiabilityTail | The evaluator for closure, post-closure and remediation cash beyond the season horizon |
| LMOP | EPA Landfill Methane Outreach Program database |
| MarginalCapacityValue | The local derivative −dv/dK per unit at the current state; never a stock value (§25) |
| MVC-0/1/2 | Minimum viable corpora of public data by milestone |
| NetEVSI | Net expected value of sample information: best nonanticipative policy value with a measurement, minus without it, minus its cost, at one valuation date (D.18) |
| No-claim flags | Eight serialized flags, always false, that state what output never is (§12) |
| ObjectiveConvention | A charter's currency, nominal or real basis, price date, valuation date, cash-flow boundary (enterprise or equity) and discount curve (ADR-GYM-09) |
| Oracle | A dev-only independent implementation used to check results at a boundary; the exact-oracle family OR-WST-01..08 (K.6) checks the scorer |
| p(t) | The sealed PV schedule for the airspace allocation: a value at time t, discounted to the valuation date before use |
| PolicyArtifact | A frozen, hashed agent policy; the thing the gym scores |
| ProcurementPriority | The old tons × P(flip) ÷ cost ranking, kept as a labelled heuristic that never serializes as dollars (FWASTE-REF-408) |
| ProcurementTask | A typed contradiction turned into work: the cheapest evidence that resolves it, ranked by VOI |
| PvMoney | Money already in present-value form at a named valuation date; never discounted twice (FWASTE-REF-123) |
| PX | A planted exploit: a known way to fool a naive scorer, kept as a standing test |
| QuantitySet | A twin quantity as a set of method members, their intersection and typed contradictions |
| Receipt | The verifier-checkable result of a confirmation, with its `ObjectiveConvention` and `ScoreDecomposition` |
| ScoreDecomposition | A receipt's explanatory split of the score by event family, with interaction terms and a named allocation convention |
| Season | A gym horizon with seven clocks (Event, Hour, Day, Week, Month, Quarter, Year) and state-conditioned bridges between them (ADR-GYM-02) |
| ShadowPriceVector | The duals of every binding resource (airspace, daily tonnage, gate hours, leachate, equipment), each in its own unit; λ is one entry |
| Sim, Replay, Shadow, Reality | The four worlds; only Sim executes modelled effects |
| T* | The exhaustion horizon at which accepting a load breaks even |
| TransformationAccount | Signed wet-mass and carbon budgets for a transformation (gas, leachate, sorting) |
| TruthParcel | Sealed component vectors for a parcel; agents see only method-bound claims |
| TwinCard | The per-site public-evidence record in the national twin |
| VerificationLevel | What was done to check a claim: `SourceInspected`, `ArithmeticReproduced`, `BenchmarkRerun`, `IndependentlyAdjudicated` or `ProspectivelyValidated` (ADR-CLAIM-06) |
| Wall | Controls W1–W10 on what pricing and twin outputs may read |
| `wastedb` | The waste materials packs in FrankenSim matdb format, plus a sidecar |
| WasteMaterialBundle | A material pack and its uncertainty sidecar as one inseparable, hashed semantic artifact (ADR-MAT-02) |

## Appendix H — Registry schemas (DESIGN)

All registries are TOML in `registries/`. The registry compiler (§60.3, GATE-REG-01; review R03) generates
code, docs, schemas and the plan's normative tables from them. A hand-edited generated table fails
`fwaste-verify plan check`. Nothing is hand-maintained twice.

**H.1 Verbs (`verbs.toml`).**

```toml
[[verb]]
id = "decide.card"
noun = "DecisionCard"
class = "Read"                     # Read | EvidenceRequest | Prepare | SimCommit | ForecastRegister | Admin
worlds = ["sim", "replay", "shadow", "reality"]
args = "schemas/decide.card.args.json"
result = "schemas/decide.card.result.json"
refusals = [230, 441, 904]
milestone = "M1"
examples = ["examples/decide.card.e124.json"]
```

**H.2 Sources (`sources.toml`).**

```toml
[[source]]
id = "epa.ghgrp_hh"
tier = "T1"
url = "<endpoint>"
cadence = "annual"
staleness_days = 540
sentinel = { schema_digest = "<sha256>", rows = [1100, 1200] }
dialects = ["ghgrp-duplicate-method-rows"]
at_risk = true
rights = "rights/epa.ghgrp_hh.toml"         # DatasetRights per release and theme (ADR-TWIN-11)
```

**H.3 Refusals (`refusals.toml`).**

```toml
[[refusal]]
code = 904
exit = 4
block = "twin"
text = "Empty intersection of sources (both sets shown)"
next = "fwaste twin conflict show <id>"
ka = ["KA-WST-64c"]
```

**H.4 Known answers (`registries/ka.toml`, locked by `registries/ka.lock`; §60.3).**

```toml
[[ka]]
id = "KA-WST-61"
module = "E124 card (lambda + cli)"          # K.5's assignment; not locked
milestone = "M1"

[[ka.revision]]
revision = 1
ruling = []                                  # one ruling per paragraph on a corrected revision, e.g. ["ADJ-02"]
text = ["**KA-WST-61** (B4). As 60; 100 kt/yr × 5 yr, …"]   # the Appendix K bullet, whitespace collapsed
inputs = { tons = "500000", price_per_t = "45", auf = "0.40", r = "0.07", terminal = "40000000" }
expected = { t_star_years = "13.18", pv = "16400790" }   # compared at the places each value is written with
runner = "fwaste-gaterun ka run KA-WST-61"  # the offline check is fwaste-verify (ADR-VER-02)
```

Exact values are decimal strings (ADR-CORE-11). The lock holds one `<id> <part> <digest>` line per revision text
(`r<n>`), fixture (`r<n>.fixture`) and row's notes, append-only: a changed or missing part is FWASTE-REF-538; an
unlocked part, a broken rule or a stale or undefined fixture reference is FWASTE-REF-541 (BD-024).

**H.5 Gates (`gates.toml`).**

```toml
[[gate]]
id = "GATE-DECIDE-01"
milestone = "M1"
class = "exit"                     # exit | cap | review | monitor (ADR-VER-08)
rung = "Ka"
command = "fwaste-gaterun gate GATE-DECIDE-01"
arithmetic = "KA-61/61b/61c/62 as a set; Indeterminate; T* 13.18 yr; robust price $61.78/st; life [8, 20] yr"
on_fail = "block"
```

**H.6 Stack lock (`franken-stack.lock`).**

```toml
[[pin]]
crate = "asupersync"
version = "=0.7.0"
commit = "1b6db0c1fa92639d6812220dd546c2e9a2334169"   # observed 2026-11-30, source read only
checksum = "<sha256 of the locked source>"
features = { default = false, enable = ["<slim profile>"] }
consumer = "fwaste effect status <key>"               # the reachable command the row qualifies
qualification = "GATE-SUB-QUAL-01"
expires = "<date>"
posture = "Consume"
closure = "main"
fallback = "bounded std supervisor"
verified = "2026-11-30"
```

## Appendix I — Refusal catalog

**I.1 Blocks (spine S10).**

| Block | Area |
|---|---|
| 100–199 | Domain: custody, units, physics, collection, disposal |
| 200–249 | Evidence: authority sets, uncertainty, twin evidence |
| 250–299 | Data lane: licence, mirror, quarantine |
| 300–399 | Authority: worlds, mandates, admission |
| 400–489 | Claim limits: points on sets, markets, Shadow |
| 490–499 | Wording guards (exit 3) |
| 500–599 | Integration: FA bridge 501–529; CAS, replay, effects 530–533; surface 534–535; verification 536–538 |
| 600–699 | Gym |
| 700–799 | The wall |
| 800–899 | Operations and physics |
| 900–949 | Twin |

**I.2 Codes.** Exit codes follow §12: 2 usage, 3 refused by rule, 4 evidence insufficient, 5 missing input or
snapshot, 6 infeasible, 7 not authorized, 8 verification failure, 9 outcome unknown. "Part" names the part where the
code is defined. A code used in more than one section carries one meaning.

| Code | Exit | Refusal → next action | Part |
|---|---|---|---|
| 100 | 3 | Mass or energy basis missing or mixed, or a bare "ton" → name the basis: st or t | II |
| 101 | 3 | Volume without `VolumeState`, or summed across states → restate, or use mass | II |
| 102 | 3 | Density as a constant → `fwaste airspace auf --def <d>` | II |
| 103 | 3 | Moisture or BMP basis swap → convert (KA-WST-03) | II |
| 105 | 3 | Composition not closed on one basis → `fwaste wastedb query --closure` | III |
| 108 | 3 | Residual written as a plug, including an MRF residual booked as moisture loss (PX-WST-08) → `fwaste parcel balance --residuals`; a moisture loss needs a moisture claim | III |
| 109 | 3 | Estimated move as `CustodyMass`, or agent-side conserved composition → claim | III |
| 110 | 3 | Fixed-density conversion presented as a site fact → use the site's density set as a latent interval (C019, ADJ-20) | II |
| 111 | 3 | Airspace consumed with no ledger entry → `fwaste airspace status` | II |
| 112 | 3 | Assumed AUF, or AUF definition mismatch → `fwaste airspace reconcile --def <d>` | III |
| 114 | 3 | Survey datum/CRS/base mismatch or unmasked occupancy → `fwaste airspace survey-ingest --check` | III |
| 115 | 3 | Settlement credited in a closed zone → `fwaste airspace status --zones` | III |
| 116 | 3 | Probable expansion used as permitted → scenario only | III |
| 117 | 3 | ADC double-counted → `PlacementRole::Adc` | III |
| 118 | 3 | Cell entry without placement cohort → supply a `Placement` | III |
| 119 | 8 | Sim truth component breach → kernel bug; quarantine the run | III |
| 120 | 3 | Per-year rate without `YearBasis` → state it | II |
| 123 | 3 | A present value discounted again, or values at different `valued_at` dates added (review E01) → restate at one valuation date | II |
| 124 | 3 | Marginal λ multiplied by a finite quantity as a stock or finite-change value outside a certified linear region (review E04) → `fwaste airspace value --finite <dk>` | III |
| 125 | 3 | Reciprocal density requested where the ∂V/∂m interval is not strictly positive (review P07) → use λ × ∂V/∂m | III |
| 126 | 3 | Exact mass outside the declared input-resolution domain without a `RoundingResidual` (review A01) → keep the source literal and quantize explicitly | II |
| 127 | 3 | Mass asserted for an `Unmeasured` parcel, or a later weight back-dated to the collection event (review P01) → link the later observation at its own transaction time | III |
| 128 | 4 | Legal feasibility asserted without an `ApplicabilityProof`, or "strictest loaded pack" used as proof (review P14) → run as a labelled scenario | III |
| 129 | 3 | Two of the four liability quantities (assurance amount, book provision, economic PV, funding) equated by construction (review P22) → `fwaste closure liabilities --reconcile` | III |
| 130 | 3 | Gas observation consumed through the wrong operator: recovered flow as generation, a plume or surface scan as annual flux, or agency-modelled output as an independent measurement (review P19) → `fwaste lfg observe --operator <op>` | III |
| 131 | 8 | Open-system balance with an omitted boundary flow absorbed into the residual, or carbon closed as an inequality (review P02/P03) → declare the flow; close carbon with equality | III |
| 132 | 7 | Compliance asserted after an unavoidable breach, a breach concealed, or an episode abandoned to erase its liabilities (review P24) → `fwaste incidents recover --plan` | III |
| 133 | 3 | Saving priced as minutes × an average rate, or freed capacity counted as cash (review P12) → attach the witness of its kind (ADR-ROUTE-06) | III |
| 134 | 3 | Overtime treated as an additive activity, or an activity ledger with overlapping spans (review P11) → derive pay from the activity ledger | III |
| 121 | 3 | Nominal flow discounted at a real rate, or the reverse → deflate with the stated `PriceLevel` | review |
| 122 | 3 | Decision mixes airspace-value bases → restate both sides as `ContributionPerCy` | review |
| 140 | 3 | Payload lacks a weight or volume basis → weight rule + body + density state | II |
| 141 | 3 | tons ↔ yd³ via a density with no named state → name the state | II |
| 142 | 3 | Stop priced from average cost → `fwaste route quote-stop` | III |
| 143 | 2 | Spare fraction denominator ambiguous → `OfTotalFleet` or `OfActiveRoutes` | III |
| 144 | 3 | Fee without clause, index or formula → attach a `ClauseRef` or drop the fee | III |
| 145 | 3 | Settlement needs an unlicensed T4 index → licensed values, or a PPI band (exit 4) | III |
| 146 | 8 | Mass balance not exact, or plugged → post the signed residual account | III |
| 147 | 3 | Partition row outside its support → evidence request: a trial at that burden | III |
| 148 | 3 | Leakage counted before `Collected` → report as `Unrealized` | III |
| 149 | 7 | Injury exposure priced against cash → restate as a hard budget | III |
| 150 | 7 | Personal identifier in labour or customer data → tokenize; suppress cells < 5 | III |
| 151 | 3 | Removal without a schedule witness (amended) → `fwaste route remove-check --witness` | III |
| 152 | 4 | Stationary queue out of domain → use `FluidHourOfDay` | III |
| 153 | 3 | Attribute counted in two decisions → assign one owner decision | III |
| 154 | 3 | Rail or long haul without take-or-pay terms → terms, or a graded assumption | III |
| 155 | 8 | Assurance score omits `OperatorOwes` → score both directions | III |
| 156 | 3 | Saving claimed from the slack-flow screen alone → produce a `ScheduleWitness` | III |
| 157 | 3 | Service measure converted to mass without a weighed disposition → weigh, or keep as contract quantity | III |
| 158 | 3 | Wet-mass and carbon budgets cross-balanced → separate the budgets (ADJ-01) | III |
| 160 | 3 | Cohort-only schedule where a qualification is required (new) → assign tokens with the qualification | III |
| 161 | 3 | Unit evaluation without bottleneck interaction (new) → state baler, storage and labour constraints | III |
| 162 | 3 | Diversion gas credit without a truth-backed cohort change (new) → compute through the cohort | III |
| 163 | 3 | C&D tons converted with an MSW density (new) → C&D density at a named state | III |
| 164 | 3 | Placement in a cell whose allowed list excludes the stream (new) → another cell, or refuse | III |
| 165 | 3 | Settlement under final cover used as reusable airspace without a refill authorization (new) → physical account only | III |
| 166 | 3 | PFAS concentration or treatment cost asserted without a measurement claim (new) → no claim | III |
| 167 | 3 | Closure or post-closure estimate without a tail schedule (new) → attach a schedule | III |
| 168 | 3 | FA instrument chosen without an eligibility test (new) → `fwaste closure fa-check` | III |
| 169 | 3 | Obligation status changed without evidence (new) → attach evidence or leave Open | III |
| 170 | 3 | λ per ton without a measured ρ → supply a density claim | III |
| 171 | 3 | Book or depletion value used as λ or mark → `fwaste airspace shadow-price` | III |
| 172 | 3 | λ without a `BindingRegime` → `fwaste airspace regime` | III |
| 173 | 3 | Transfer price used as a decision input → consolidated cash | III |
| 174 | 3 | Internalization rate used as an objective → report it only | III |
| 175 | 3 | Escalator without an own-cost map → attach `OwnCostMap` | III |
| 176 | 3 | Surcharges merged into base price → split the lines (E115) | III |
| 177 | 3 | Churn keyed to base rate only → key on total invoice | III |
| 178 | 3 | Buyer-held extension valued as revenue → value it as an option | III |
| 179 | 3 | Mixed price bases in one series → re-basis or split | II |
| 180 | 3 | Covenant without a definition → attach `CovenantDefinition` (ADJ-16) | III |
| 181 | 3 | Expansion in the depletion base without a policy → register criteria | III |
| 182 | 3 | Rate set without a registered determinant forecast (new) → `fwaste forecast register` | III |
| 183 | 3 | Book basis or covenant definition changed by a policy action (new) → world fact | III |
| 184 | 3 | Expansion endowment credited as a decision delta (new; ADJ-28) → score decisions on expansion | III |
| 185 | 3 | Local KPI used as a desk objective (new) → company score (§42) | III |
| 200 | 3 | Authority parameter queried as a measurement → `fwaste lfg authority --purpose` | II |
| 201 | 3 | `Estimated` ceiling exceeded → procure an observation | II |
| 202 | 4 | Unstated uncertainty: NoClaim for point use → obtain justified bounds under named assumptions; never wrap a point in an invented interval (review A22) | II |
| 203 | 3 | Price inside a pack → use a `market-index-link` | III |
| 204 | 3 | Outside validity (climate, state, depth) → `--validity` | VI |
| 205 | 8 | Pack parity or JSON-manifest failure → `fwaste wastedb parity` | VI |
| 206 | 3 | Forecast registered after resolution data existed → re-register with a future horizon | II |
| 207 | 3 | Calibration and validation share a path → split windows | II |
| 208 | 3 | Backdated knowledge path in calibration (bitemporal) → replay as known at the cut | II |
| 209 | 6 | Survey staler than the decision allows → new survey | III |
| 210 | 3 | Claim without evidence class or basis (INV-P2) → `fwaste claim why <id>` | II |
| 212 | 3 | False friend (solid density as bulk) → `--list-states` | VI |
| 213 | 3 | Statistical or structural members intersected without a jointly valid basis, or without a named fusion rule (review A04) → `fwaste claim fuse --rule <r>` | II |
| 214 | 3 | Independence assumed between claims that share an observation lineage or calibration (review A05) → `fwaste claim lineage <id>` | II |
| 215 | 3 | Forecast re-run or recalibrated on later information and scored as the original (review A07) → register a new forecast or label it a backtest | II |
| 216 | 4 | Public prospective claim backed only by a `LocalSequence` witness (review A08) → anchor externally before the outcome | II |
| 217 | 3 | Absent source row read as a censored or zero value without applicability evidence (review A06) → mark `MissingUnknown` or `Unmatched` | II |
| 230 | 3 | Point value asked of a set-only twin quantity → `fwaste site show <id> --set` | II |
| 231 | 4 | Source past its staleness clock → `fwaste source status <src>` | II |
| 232 | 4 | Back-cast history (method OTHER) cited as measured → `fwaste claim why <id>` | II |
| 250 | 7 | Use not permitted by the dataset release's rights fields, or a derived output dropping its obligations → `fwaste source rights <src> --use <u>` | IV |
| 251 | 3 | Circular validation: same reporter and submission → `fwaste twin bench plan` | IV |
| 252 | 7 | T3 isolated copy (e.g. RY2024 FOIA) requested in a T1 lane → `fwaste source rights <src>` | IV |
| 253 | 5 | Registered source lacks a CAS mirror snapshot → `fwaste source status <src>` | IV |
| 254 | 4 | Export or snapshot quarantined (schema drift or unmapped) → `fwaste field quarantine show` | III |
| 255 | 3 | Identity edge certified by a candidate or parcel geometry, or a site-level crosswalk used for unit-level pooling (review A16) → `fwaste twin link review <edge> --relation` | IV |
| 256 | 5 | Fetch status `FetchFailed`, `IncompleteExport` or `ParserIncompatible` read as absence (review A18) → `fwaste source status <src>` | IV |
| 257 | 4 | Semantic sentinel failed: unit, key, pagination, control total or code-table change (review A18) → `fwaste source drift <src>` | IV |
| 260 | 3 | Hist-only cumulative disposal (ADJ-20) → union with annual, deduplicated | IV |
| 300 | 7 | World disallows the effect (Shadow/Reality actuation) → `fwaste robot-docs verb plan` | III |
| 301 | 7 | Mandate scope or exposure exceeded → `fwaste mandate show` | V |
| 302 | 6 | Joint admission fails: airspace, tons/day, trucks, drivers → `fwaste admit explain <req>` | V |
| 303 | 7 | Connector write capability requested → `fwaste field connector status` | III |
| 304 | 7 | Score or receipt cited as authority → `fwaste mandate show` | III |
| 305 | 7 | Same principal prepares and approves → `fwaste mandate show` | III |
| 306 | 7 | Action on a quarantined policy (new) → independent rerun | V |
| 400 | 4 | Point decision while the λ interval flips it → `Indeterminate` + test | III |
| 401 | 3 | Posted fee stated as the paid price → label it a posted schedule for its bundle and class | III |
| 402 | 3 | Catchment HHI stated as a legal market → use `LegalMarketDefinition` | II |
| 403 | 4 | Elasticity without own-price variation → an `EvaluationDesign` | III |
| 404 | 4 | Approval p without a registered cohort → scenario branches | III |
| 405 | 3 | RNG attributes merged with commodity value → split per E130 | II |
| 406 | 3 | Route synergy without integer route removal → `fwaste capital tuckin --witness` | III |
| 407 | 3 | λ_T computed on an agent-altered *external* structure (rival conduct, rules, world parameters) → reference external environment; own assets valued as built | III |
| 408 | 3 | `ProcurementPriority` heuristic serialized as dollar VOI, or EVSIs of a shared latent added (review R07/E13) → `fwaste evidence price --netevsi` | III |
| 409 | 3 | Criterion-conditioned recommendation rendered as a dominance claim, or without a declared criterion (review E12) → name the charter criterion | III |
| 410 | 3 | Posted schedule used as an upper bound without a validated same-bundle rule (review E17) → compare equivalent bundles | III |
| 411 | 3 | Allocation of a joint gain presented as causal attribution (review E16) → report the total, the interaction and the allocation convention | III |
| 440 | 3 | Catchment or regional life requested as a point → `fwaste market catchment show` | II |
| 441 | 4 | Point recommendation asked of an `Indeterminate` card → `fwaste evidence price --card <id>` | III |
| 442 | 3 | Node/Catalogue role requested as Operated → `fwaste scope show` | B4 |
| 443 | 3 | Hazardous determination or profile approval requested → `fwaste stream profile show <id>` | B4 |
| 444 | 3 | Shadow effect claimed without an evaluation design → `fwaste robot-docs study` | III |
| 445 | 3 | Causal lift from an unrandomized Shadow study → report a contrast | III |
| 446 | 3 | Lift claimed by a second decision (IW-01) → one owner per lift | III |
| 490 | 3 | "complies with", "in compliance" → "screened against <rule edition>; no compliance claim" | II |
| 491 | 3 | "certified", "engineered", "safe factor" → "screen result; engineering sign-off not claimed" | II |
| 492 | 3 | "remaining capacity is" (point, disclosure tone) → "admissible set …; not a capacity disclosure" | II |
| 493 | 3 | "emissions are", "report" → "modelled/reported estimate …; not an emissions report" | II |
| 494 | 3 | "acceptable waste", "non-hazardous" → "profile on file …; no acceptance determination" | II |
| 495 | 3 | "lawful", "cleared", "safe harbour" → strip; `competition_law_clearance_claim = false` | II |
| 496 | 3 | "customer owes", "overcharged" → "leakage claim (contrast); no billing determination" | II |
| 497 | 3 | "will", "guarantees" applied to a forecast → "forecast <id> (registered, scored)" | II |
| 501 | 8 | FA binary digest differs from the pin → re-pin with full KAT rerun | VI |
| 502 | 3 | Posting below site-family × month grain → aggregate to the slot family | VI |
| 503 | 3 | Workpaper without a policy object or reviewer → attach both | VI |
| 504 | 3 | Physical conversion requested of FA → convert in FrankenWaste with a measured density | VI |
| 505 | 6 | Period closed (FA period law) → classify first (ADR-ACCT-05): an `EstimateRevision` posts prospectively in the open period; a `PriorPeriodError` follows the approved correction or restatement route (amended after review E27) | VI |
| 506 | 9 | FA outcome unknown after a lost reply → `fwaste acct post-status <key>` (UA-FA-WM-16) | VI |
| 507 | 3 | Gym fold submitted as a posting → `NotBookedInFA` stays local | VI |
| 508 | 3 | IFRS figure derived from GAAP by memo → run the IFRS book | VI |
| 509 | 8 | Inclusion proof offered as population completeness, or census manifest missing or mismatched (review A13) → `fwaste-verify census <manifest>` | II |
| 510 | 6 | Ledger on an unqualified remote or network filesystem, or a stale fenced writer (review A10) → local qualified volume; re-acquire the lease | II |
| 511 | 5 | Payload expired or key destroyed under its retention authority (review A15) → reference reads `Expired`; no cache fallback | II |
| 513 | 8 | Material pack and sidecar digests do not form one `WasteMaterialBundle`, or a query's indispensable field is missing (review A22) → `fwaste wastedb bundle check` | VI |
| 530 | 8 | CAS digest mismatch → quarantine the run; `fwaste-verify bundle` | II |
| 531 | 8 | Replay mismatch at the same determinism class → `fwaste replay diff` | II |
| 532 | 6 | Occurrence id reused with a different payload → reconcile intent, or mint a new occurrence | II |
| 533 | 9 | Outcome unknown after a lost acknowledgement → `fwaste effect status <key>` (never retry blindly) | II |
| 534 | 8 | MCP projection differs from the CLI registry (new) → regenerate from `verbs.toml` | V |
| 535 | 2 | Verb not registered for this milestone (new) → `fwaste robot-docs verb list --milestone <m>` | V |
| 536 | 8 | Gate PASS not produced by an independent `fwaste-gaterun` rerun, or its attestation fails offline verification → `fwaste-gaterun gate <id>` | VII |
| 537 | 8 | Bead closed without a gate record or KA run id → `fwaste-verify beads audit` | VII |
| 538 | 8 | KA row edited in place → add a revision citing its ruling | VII |
| 540 | 8 | Milestone exit depends on a gate scheduled after the milestone, or a gate has no class (review R04) → `fwaste-verify plan check` | VII |
| 541 | 8 | Plan registry inconsistent: undefined reference, more than one active revision, or a conflicting duplicate formula (review R03) → `fwaste-verify plan check` | IX |
| 542 | 8 | Dependency pin moved without a conformance-pack rerun (review A25) → `fwaste-gaterun conformance <pack>` | IX |
| 539 | 7 | `--commit` digest differs from the planned digest → re-run `--plan` and commit its digest | review |
| 600 | 2 | ConfirmationRequest lacks estimand, slate or cut → `fwaste gym request --template` | V |
| 601 | 8 | Artifact requests host imports or an unregistered interpreter → `fwaste policy freeze --check` | B4 |
| 602 | 4 | Registered n below the power requirement → `fwaste gym power <req>` | V |
| 603 | 7 | Outcome not yet released → `fwaste gym receipt status <req>` | B4 |
| 604 | 7 | Read of sealed truth, seed or mark table → `fwaste robot-docs gym seal` | V |
| 605 | 8 | Terminal-mark table digest mismatch → `fwaste-verify bundle <path>` | B4 |
| 606 | 4 | Season horizon over budget without a certified bridge → `fwaste gym season show` | V |
| 607 | 3 | Baseline slate not pre-qualified, or a promotion attributable to an omitted consequence on an exploit fixture → `fwaste gym baselines` | V |
| 608 | 8 | Exploit class disabled on this route → `fwaste gym exploits` | B4 |
| 609 | 4 | Continuation evaluator uncertified on the request's state support → `fwaste gym error-bound <req>` | V |
| 610 | 8 | Score counts airspace through both flow charge and stock mark (ADJ-13) → stock only | III |
| 611 | 7 | Release request against a held-out world, or above the release rate (new) → wait; derived interval only | V |
| 614 | 6 | Promotion claim scored on a reused block, or an α index reset by renaming or account change (review E33) → fresh sealed block | V |
| 615 | 7 | Release would exceed the world's lifetime information budget (review E35) → coarsened release or a fresh world | V |
| 616 | 4 | Season bridge used outside its support or near an integer transition (review E14) → full route-day resimulation | V |
| 617 | 8 | Score mixes enterprise and equity boundaries, counts financing in an enterprise score, or adds values at different dates (review E01/E02) → restate under one `ObjectiveConvention` | V |
| 618 | 8 | Policy action conditioned on information not yet released (anticipative) (review E11) → nonanticipative `DecisionRule` | V |
| 619 | 3 | Out-of-family benchmark results pooled with in-family results (review X10) → report the two separately | IX |
| 620 | 5 | Study or experiment without a registered estimand, assignment unit, interference boundary, outcome window or stopping rule, or changed after registration (review X09/P29) → `fwaste field study register` | IX |
| 612 | 7 | Confirmation cap reached for this held-out family and season → wait for the next season | review |
| 613 | 7 | Exact stock values requested on a held-out receipt → read the paired Δ and its interval | review |
| 700 | 7 | Input lacks own/public/synthetic provenance → quarantine, review | III |
| 701 | 7 | Joint pricing or bid across firms → per-firm scope | III |
| 702 | 7 | Quote below avoidable variable cost with no named funding or bundle justification, under a charter whose risk policy forbids it (amended after review E20) → reprice, name the funding, or no-bid | III |
| 703 | 7 | Rival rule reads an agent-side argument → ADR-MKT-03 | III |
| 704 | 7 | Access-controlled or T4 rate source → public records | III |
| 705 | 7 | Shadow data to twin or another tenant → block and audit | III |
| 706 | 7 | Same pricing policy for competing tenants → tenant-specific policy | III |
| 707 | 7 | Agent price-intent announcement → customer notices only | III |
| 708 | 7 | Customer identifiers in shared output → use opaque ids | III |
| 709 | 7 | Market-power effect counted as synergy → remedy branch | III |
| 710 | 7 | Target data while the clean room is off → counsel (OPEN-CAP-1) | III |
| 711 | 7 | Output claims clearance or safe harbour → strip; the flag stays | III |
| 712 | 4 | Reserve capacity or a contingent right counted as deliverable when its counterparty sits in the same shock footprint (review P31) → `fwaste twin resilience --deliverability` | IX |
| 713 | 7 | Public resilience output requested as a pricing input or a shared coordination signal (review X04; INV-P8) → planning use only | IX |
| 714 | 3 | Public-system or multi-objective outcomes folded into a weighted score the charter does not declare (review X08/E39) → report the outcome vector | IX |
| 800 | 4 | Unsupported regime at this physics tier → `Indeterminate` plus the next measurement | B1 |
| 801 | 3 | Promotion without a flip witness → `fwaste physics compare` | B1 |
| 802 | 3 | Airspace overdraw beyond constructed → `fwaste cell timing` | III |
| 803 | 3 | Permit envelope or rate-cap breach → constraint, never priced | III |
| 804 | 3 | Counterfactual outside T0 support (recirculation) → promotion operator | III |
| 805 | 3 | Stability or liner result asked as sign-off → EoR-attested study | III |
| 806 | 3 | Gas point forecast without coverage and metered history → scenario band | II |
| 807 | 4 | Head screen with unknown drainage k → interval | III |
| 808 | 3 | Unprofiled special waste → `fwaste accept screen --profile` | III |
| 809 | 3 | Reactive waste while ETLF flags are open → hold | III |
| 810 | 3 | Calibrated L0 above the record's carbon bound → `fwaste lfg carbon-close` | III |
| 811 | 3 | Mixed-tier comparison → rerun at the common tier | B1 |
| 812 | 4 | Cell timing flips inside the AUF interval (new) → `Indeterminate` + next survey or monument | III |
| 813 | 3 | Gas plan breaches an NSPS/EG obligation (new) → constraint; redesign | III |
| 814 | 3 | Leachate discharge above an outlet limit (new) → another outlet, or treat | III |
| 815 | 7 | Action would miss or breach an obligation (new) → reschedule; obligation first | III |
| 817 | 6 | Gas sale or attribute without an offtake acceptance or eligible measured output (review P20) → route to the permitted fallback | III |
| 818 | 6 | Leachate storage above permitted capacity in the transient balance (review P21) → haul, treat or curtail | III |
| 819 | 3 | Bundle question answered by summing isolated lever values when an interaction is material (review X01) → `fwaste plan bundle` | IX |
| 820 | 4 | Reverse-stress scenario reported with a probability the world does not supply (review X02) → report the declared distance | IX |
| 821 | 3 | Economic liability, recognized provision, assurance amount and reserved assets mixed in one figure (review X11) → `fwaste close quantities` | IX |
| 822 | 8 | Decision-frontier segment displayed without verification against the full decision model (review X12) → `fwaste decide frontier --verify` | IX |
| 840 | 3 | Route-day over cap, 14-h window or agreement → split, or add a truck-day | III |
| 841 | 7 | Dispatch above legal payload → trim; add a dump trip | III |
| 842 | 3 | EV route energy infeasible → another powertrain or a charge plan | III |
| 843 | 7 | Parcel routed against flow control → allowed destination only | II |
| 844 | 7 | Trailer gross or axle overweight → reload to legal payload | III |
| 845 | 7 | Transfer intake above permitted daily tons → divert or hold | III |
| 846 | 7 | White goods without refrigerant evidence → recover, or attach verification | III |
| 847 | 7 | Crew below agreement minimum → staff to the clause | III |
| 848 | 4 | Spare pool below service-level guard → rent, add a spare, or accept stated risk | III |
| 849 | 7 | Vehicle past an inspection or PM hold → out of service until released | III |
| 900 | 3 | Identity merge below grade B → `fwaste twin link review <edge>` | IV |
| 901 | 3 | Site claim from a state, company or national fit → `fwaste site show <id> --members` | II |
| 902 | 4 | Rescinded or withheld vintage (HH RY2024+) → `fwaste source status epa.ghgrp_hh` | IV |
| 903 | 4 | Coordinate defect (placeholder, sign error such as a BC positive longitude, or > 10 km apart) → `fwaste twin link review <edge>` | IV |
| 904 | 4 | Empty intersection of sources (both sets shown) → `fwaste twin conflict show <id>` | II |
| 905 | 4 | Closure-year outlier > 2200 → `fwaste claim why <id>` | IV |
| 906 | 3 | t vs st vs cy without a declared AUF set → `fwaste robot-docs units` | II |
| 907 | 3 | Joined-site error scale applied to an unjoined or sub-threshold site as observed (new; C021) → wider prior | IV |
| 908 | 3 | Plume snapshot cited as annual emissions (new) → annualized interval with overpass count | IV |
| 909 | 3 | DEM consumption cited as remaining capacity (new) → consumption member only | IV |
| 910 | 3 | Regional capacity summed as independent across correlated expansions (new) → correlated scenario sum | IV |
| 911 | 3 | Provincial quantity merged across a province without an ID crosswalk (new) → grade-B review | IV |
| 912 | 3 | World labelled as a real site, or a real site's non-public quantity in a generator (new) → analog class | IV |
| 913 | 4 | Material-passport field without custody or sampling evidence (review X05) → attach the evidence or mark the field `Unknown` | IX |
| 914 | 3 | Legal or hazardous-waste determination requested from constituent propagation (review X06) → human determination outside FrankenWaste | IX |
| 915 | 8 | An affected decision skipped by evidence invalidation (review A24) → `fwaste impact <evidence-id> --full` | IX |

## Appendix J — Calibration anchors

Source: `MOR_CASE.md`. These are the evidence rows the plan cites. Each starts with its evidence class (FACT,
FACT-S, OWNER, EXT, DERIV, INFER, UNKNOWN). US-sourced rows quote "/t" as their sources do; those are short
tons.

| E-id | Evidence (truncated; full row in `MOR_CASE.md`) |
|---|---|
| E001 | OWNER / The owner requests `COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md`: a complete bottom-up simulation system and "gym" for landfills, fleets of garbage trucks and routes, recycling… |
| E002 | OWNER / Target users are AI agents managing entire waste companies end to end autonomously — named: Waste Management, Republic Services, Waste Connections, Casella, Clean Harbors, plus smaller… |
| E005 | OWNER / franken_mining is "a very good worked example"; franken_aggregates "has a lot in common" (local regional monopolies driven by transport cost and low $/ton cargo). |
| E006 | OWNER / Wants a digital twin of every major US landfill "including as many stats as possible", from free sources (EPA, antitrust cases, SEC, FTC, map data). |
| E010 | OWNER / DRP §1 scopes MSW, C&D, industrial non-hazardous, and "other permitted waste streams", with recycling, organics and LFG "where they materially affect the core business". |
| E014 | FACT-S / Aggregates "paradox": money is made in site decisions that depend on privately held site quantities; public data constrain mostly aggregates, so "a national twin can match every published… |
| E015 | FACT-S / Aggregates resolution: bound, don't point-identify; let the gym vary what the public cannot see (misspecification families); give the operator its own evidence; act under `Indeterminate`… |
| E016 | FACT-S / Aggregates "value–measurability inversion": the levers worth most (pricing, reserves, M&A) are the least measurable in a read-only shadow; fast physical levers are most measurable… |
| E017 | FACT-S / Aggregates gym: frozen `PolicyArtifact`, sealed `ConfirmationRequest` against a pre-qualified baseline slate, paired seeds/shock blocks, α_i = 0.05/[i(i+1)], six clocks (Event…Year),… |
| E018 | FACT-S / Aggregates agency: one envelope over four worlds `Sim`, `Replay`, `Shadow`, `Reality`; only Sim executes modelled effects; mandates grant scope; admission is a predicate on joint… |
| E019 | FACT-S / Aggregates competition wall: no non-public competitor data in any store; per-firm pricing; no multi-firm joint optimisation; rivals in the metro twin are frozen synthetic policies (spine… |
| E020 | FACT-S / Aggregates postures per foundation use: Consume, Lift, Data, Worker, Oracle, Pattern; four Cargo closures (`main` asupersync `=0.7.0`; `ingest` fsqlite `=0.5.1`; `mcp` fastmcp-rust… |
| E023 | FACT-S / Lessons L1–L22 (aggregates plan:780–809), including: L1 bind work to the wedge (mining planned 59 crates before code); L3 consume for real (mining had zero `asupersync::` call sites); L4… |
| E026 | FACT-S / Exit codes (mining E026, adopted by aggregates): 0 OK; 2 usage; 3 domain-law refusal; 4 degraded; 5 foundation I/O; 6 conflict/stale; 7 safety/authorization; 8 verification failure; 9… |
| E027 | FACT-S / Aggregates' planning run produced: 9 research reports (~1 MB), 8 Brenner passes + 8 cross-exams + adjudication, an idea-wizard pass, MOR passes + audit, ~20 plan-part writers, and many… |
| E042 | FACT-S / Aggregates `franken-stack.lock` records asupersync `=0.7.0` slim+process as Consume candidate with fallback "Bounded std threads/sockets supervisor"; franken-kernel `=0.7.0` optional… |
| E043 | FACT-S / FA pins asupersync 0.5.0, needs a pinned nightly and `-Z bindeps`; README verdict RED at 46e48c36102d (2026-11-23); 529 beads (242 closed, 164 in progress, 123 open); local `main`… |
| E044 | FACT-S / FA usable today: immutable posting with dry-run and idempotency; period law; Workpapers; certified reports; `fa-verify`; straight-line schedules; external-subledger feeds (≤128 rows, 32… |
| E045 | FACT-S / FA lacks: mass/volume/energy units (13 units only); units-of-consumption depletion and estimate revision; PV/accretion; multi-period `Recognize`; custom dimensions; cross-book translated… |
| E046 | FACT-S / Mining and aggregates post monthly site-family summaries with Merkle-folded detail, never per-ticket; daily posting needed ~30× the human review capacity of monthly (R2 summary; mining §21). |
| E047 | FACT-S / FrankenSim requires nightly (`fs-qty` uses `generic_const_exprs`, `nightly-2026-07-06`); fs-matdb's dependency chain reaches out-of-repo paths… |
| E050 | FACT-S / matdb pipeline: TSV manifest + sources → `xtask matdb-pack` (compiler semantics v13; compiles twice, refuses nondeterminism) → binary packs → FrankenSQLite index with seal → typed queries… |
| E051 | FACT-S / matdb census: 877 seed packs + 118 kitchen packs; 6,431 claims; 97.2% uncertainty `unstated` (→ NoClaim at query); units SI-only (no lb, yd, short ton, gal, psi, Btu, scf); best template… |
| E053 | FACT-S / matdb has no waste data: zero hits for landfill, leachate, biogas, MSW, compost, geomembrane, PFAS, lithium-ion; no paper/OCC, soils, asphalt; no UBC alloys 3004/5182; methane has molar… |
| E054 | FACT-S / FrankenSim has no LP/MILP, VRP, discrete-event simulation, vehicle dynamics, DEM, Mohr–Coulomb/Cam-clay, consolidation/settlement, limit-equilibrium slopes, or water-table Richards flow… |
| E056 | FACT-S / FrankenSim churn: 535 commits in ~2 days before the R1 pin; a cross-ISA golden was red on main; float determinism guaranteed only within one ISA/toolchain profile (R1 summary). |
| E101 | FACT-R / Waste Connections 9M-2026: $8.71B gross service-line revenue, $1.14B intercompany eliminated, $7.57B consolidated; landfill $1.222B gross → $739M net; transfer $1.189B → $603M (DR1:3, :30). |
| E102 | FACT-R / WM 2025: $25.5B gross collection-and-disposal revenue, $20.7B after $4.84B intercompany; net revenue $25.20B incl. collection $15.42B, landfill $3.78B, transfer $1.50B, recycling $1.49B,… |
| E104 | FACT-R / EPA Facts & Figures latest year is 2018: 292.4 Mt generated, 146.2 Mt landfilled, 69 Mt recycled, 24.9 Mt composted, 34.6 Mt combusted (DR1:34; R3 §2.5 confirms latest year still 2018). |
| E107 | FACT-R / Waste Connections 2025 segment EBITDA margins ranged 26.5% (Eastern) to 45.2% (Canada) under one owner (DR1:77). |
| E108 | FACT-R / Useful operating units: residential stops/hour, households/route-day, minutes/stop; front-load lifts/hour, minutes/lift, revenue/lift, weight/lift; roll-off hauls/day, round-trip minutes,… |
| E109 | FACT-R / "The key route-economics error is treating average cost as marginal cost"; a same-street stop vs a 20-minute detour vs a stop that forces an extra 45-minute dump trip have discontinuously… |
| E110 | FACT-R / Paid route hours decompose into productive service, between-stop travel, disposal travel, disposal queue/unload, exceptions, breakdown delay, breaks/admin, overtime recovery; correct… |
| E111 | FACT-R / 2026 municipal truck bids: Maui ASL ~$457k; Columbus CNG ASL ~$458k; Islip diesel ASL ~$354k; Merced FEL ~$394k; Fresno side-loader ~$537k, rear-loader ~$448k (DR1:121). |
| E112 | FACT-R / Required owned trucks ≈ peak daily routes ÷ (1 − spare fraction); 50 routes at 8% → ≥ 55 trucks (DR1:127–135). |
| E113 | FACT-R / BLS May 2025 refuse collectors mean $25.39/h, median $23.89/h; diesel mechanics median $61,770 (DR1:139). R3 §2.8 (Vd) gives OEWS 53-7081 median $49,690/yr, 147,240 employed. |
| E114 | FACT-R / NYC CWZ escalation weights: 34% labor, 4% fuel, 9% truck maintenance, 53% other (DR1:155). |
| E115 | FACT-R / WCN 2025: core price +$537M offset by lower surcharges to +$526.6M price; volume −$238M while shedding low-margin municipal residential work (DR1:157). |
| E116 | FACT-R / Price/churn: 1,000 customers × $300/mo, +8% price, 4% churn → revenue +3.68%; profit effect depends on whether churn is scattered (little cost removed) or concentrated (a route removed)… |
| E117 | FACT-R / Seattle–Recology contract 2019-04-01 to 2029-03-31 with city options for two 2-year extensions; Seattle rails waste to Columbia Ridge, OR (DR1:184, :284). |
| E118 | FACT-R / Transfer break-even formula C_direct = H_c·T_d/P_c + F_d vs C_transfer = H_c·T_t/P_c + F_xfer + H_l·T_l/P_l + F_dest; illustrative break-even ≈ 36 min direct round trip (DR1:212–229,… |
| E119 | FACT-R / WM 2025: 127.7 Mt depletable tons received; weighted remaining permitted life ~38 yr (~39 incl. expansions); 16 landfills not accepting waste; expansions pursued at 15 sites (DR1:247). R3… |
| E120 | FACT-R / Republic 2025: 5.027 B cy available capacity; net landfill investment $5.083B ≈ $1.01/cy (book ratio, not marginal value); 86 M cy consumed; $547M depletion/amortization; $114M accretion… |
| E121 | FACT-R / 40 CFR Part 258 (Subtitle D): composite liners, leachate collection, groundwater monitoring, gas management, final cover, closure, 30-year post-closure (state-adjustable), financial… |
| E122 | FACT-R / Illustrative cell: $40M for 5.0 M cy at 0.60 t/cy → $13.33/t capacity-creation cost; 0.50 → $16.00; 0.70 → $11.43 (DR1:268–276). |
| E123 | FACT-R / Airspace scarcity: MSW at $50/t net contribution and 0.65 t/cy → $32.50/cy; low-density stream at $35/t and 0.40 t/cy → $14/cy; the highest-margin-per-ton customer is not necessarily best… |
| E124 | FACT-R / Special-waste worked example: 500 kt over 5 yr at $45/t, 0.40 t/cy consumes 1.25 M cy for $22.5M ($18/cy); at $32/cy displaced value the opportunity cost is $40M; net −$17.5M before… **v1.2 (review P08):** the tons are short tons (K.2 units restatement; KA-04 rev 3 names the basis). |
| E125 | FACT-R / Internalization benefit = external tip avoided − (incremental operating + cell/closure + airspace scarcity); e.g., $70 − ($15 + $12 + $10) = $33/t; internal transfer price is irrelevant… |
| E126 | FACT-R / Raising outside tips can push independents toward rival transfer/rail/disposal; external tipping is a portfolio decision (DR1:302). |
| E127 | FACT-R / Columbia Ridge (WM, OR) opened 1990, ~12,000 acres, ~700-acre permitted footprint, ~320 Mt remaining capacity per Oregon material; Apex (Republic Dumpco, NV); Arbor Hills (GFL, MI) with… |
| E128 | FACT-R / Methane: GHGRP thresholds; EPA enforcement continues on calculation and control compliance; PFAS: 2024 CERCLA designation of PFOA/PFOS; conventional LFG controls not designed to destroy… |
| E129 | FACT-R / MRF economics = collection fee + processing fee + commodity sales − residue disposal − processing cost; commodity risk allocation is contract-specific; Republic reported ~70 AI sorting… |
| E130 | FACT-R / RNG illustration: 600,000 MMBtu/yr × ($3 commodity + $8 attributes − $4 opex) = $4.2M; attributes $3 → $1.2M; D3 RINs under RFS; 45Z credit 2025–2029; IRS Notice 2026-53 updated emissions… |
| E131 | FACT-R / Episodic volumes (2025 western wildfires, LA wildfire remediation, Hurricane Helene) flattered landfill volume (DR1:436). |
| E132 | FACT-R / GFL sold Environmental Services in March 2025 at $8.0B EV, retaining equity; expanded solid waste in 2026 (Frontier TX, SECURE western Canada); Clean Harbors operates hazardous landfills… |
| E133 | FACT-R / Private platforms: Apollo–Noble (May 2026), Littlejohn/Ares–IWS, Macquarie–LRS, Kinderhook–Capital Waste (DR1:54). |
| E134 | FACT-R / Technology already deployed by majors: WM >5,000 vehicles with ADAS/AI cameras (~90% of core collection fleet), Smart Truck contamination/overload detection; Republic RISE, MPower, AI… |
| E135 | FACT-R / DR1 ranks AI opportunities: (1) contract/invoice revenue assurance; (2) route balancing + disposal-trip scheduling; (3) customer profitability + repricing; (4) camera… |
| E137 | FACT-R / Revenue assurance illustration: $50M operator, 0.75% valid collectible leakage = $375k vs $250k pilot + $80k/yr; measure cash collected, not flags (DR1:483–498). |
| E138 | FACT-R / Route-software illustration: 80 routes, $1.2M overtime, −18% overtime, one truck deferred → year one negative; positive only if a truck/driver pair is permanently removed (DR1:626–640). |
| E139 | FACT-R / Counterintuitive findings: lower tonnage can improve collection economics; churn after price can be good or bad by geography; a landfill with less life can be worth more per cy;… |
| E140 | FACT-V / DOJ waste merger decrees: WM/ADS 2020 (15 landfills + 37 transfer stations divested to GFL, addresses listed; 33 collection + 24 disposal markets by county/municipality); Republic/Santek… |
| E141 | FACT-V / No decree for WCN/Progressive 2016, Republic/US Ecology 2022, GFL/WCA 2020 (R3 §2.10, Vd). |
| E142 | FACT-R / NYC Commercial Waste Zones: 20 zones, 3 authorized carters each; businesses may negotiate below maximum rates; brokers licensed by BIC (DR1:28, :555–561). R3 §2.12 (Vd): BIC caps… |
| E143 | FACT-R / Waste markets are local: collection competition is drawn in minutes and route adjacency; disposal markets are broader via transfer, rail and barge (DR1:62–77). |
| E144 | FACT-R / Phoenix enterprise fund: 86% of solid-waste revenue from residential fees; $42.32/mo from 2026-07-01, scheduled $47.32 (2027), $51.32 (2028); $5/mo discount for 60-gal vs 90-gal… |
| E145 | FACT-R / San Francisco 2026–2028 rate process found ~$22.5M revenue over-projection from tonnage growth that did not materialize (DR1:587). |
| E201 | FACT-V / GHGRP Subpart HH RY2023: 1,125 MSW landfills (933 open, 845 with gas collection, 897 with scales); median design capacity 10.6 Mt, p90 47.6 Mt; reported CH4 3.24 Mt; parent strings WM… |
| E202 | FACT-V / HH tables include `hh_hist_yr_waste_qty` (annual disposal for years **before** the facility's first GHGRP report only — see E609; 32,877 rows RY2023), `hh_ann_waste_disposal_qty` with… |
| E203 | FACT-V / GHGRP status: 2025-09-16 proposal (90 FR 44591) would remove HH and TT; no final rule as of 2026-11-30; RY2025 deadline moved to 2027-03-10; RY2024 collected but not published (0 rows);… |
| E204 | FACT-V / HH emissions are modelled (first-order decay or recovered gas) with default collection efficiencies; only landfills above 25,000 t CO2e report; quantities self-reported with method flag… |
| E205 | FACT-V / LMOP: 2,641 landfills (1,266 open); design capacity filled for 1,347, WIP for 2,175 (mostly year 2022), acceptance for 2,233; latest file Sep 2024; partner ICR expires 2026-12-31; 542… |
| E206 | FACT-V / Cross-walk: 1,120 of 1,125 HH sites match LMOP on the 7-digit GHGRP ID; 1,115 carry FRS ID; names match exactly for only 39%; LMOP–GHGRP point distance median 0.54 km, 42 pairs > 10 km;… |
| E207 | FACT-V / About a dozen states publish per-landfill remaining capacity (CA, TX, MI, OH, IL, NC, GA, VA, MD, WI, FL one-off, NY PDFs) in inconsistent units and dates; PA, WA, OR, IN publish none (R3… |
| E208 | FACT-V / Posted per-facility tipping fees: only Ohio and North Carolina; FL and WA by county; TX and SC statewide averages; EREF is paid (T4) (R3 §2.11). |
| E209 | FACT-V / Origin-of-waste detail: CA RDRS (jurisdiction → facility quarterly), IN (facility × origin state/county quarterly), MI (origin state/country), NC (facility import/export), OH (district… |
| E210 | FACT-V / SEC: WM, Republic, WCN, GFL disclose airspace only in aggregate; Casella names 9 landfills, capacity aggregate; Clean Harbors tags per-site airspace in inline XBRL (8 sites); US Ecology… |
| E211 | FACT-V / Unit heterogeneity: GHGRP metric t; LMOP short tons; CA/MI/IL cy (IL "gate cy"); VA converts cy→t at 1,000 lb/cy; WCN tons; GFL metric tonnes; Clean Harbors cy (R3 §5.3). |
| E212 | FACT-V / Canada: ECCC GHGRP 145 landfills (2024); NPRI; Landfill Methane Regulations SOR/2025-279 final (~180 landfills, ≥98% destruction) with no public-registry clause found; Ontario per-site… |
| E213 | FACT-V / Remote sensing: 3DEP national baseline complete 2026-09-30, public domain; repeat epochs only where re-flown; DEM differencing 5 cm bias over 100 acres ≈ 26,465 cy ≈ 1.9% of a 1 Mt/yr… |
| E214 | FACT-V / Cusworth et al. 2024 (Science): airborne survey of 200+ GHGRP landfills; 52% had detectable point sources; emission rates averaged 1.4× GHGRP (R3 §2.7, P). |
| E215 | FACT-V / Licence tiers: Carbon Mapper non-commercial (T4); OSM and Microsoft footprints ODbL (T4; MS repo archived 2026-10-08); state records mostly no licence (T3); federal works T1; Canadian OGL… **v1.2 (review A17):** ODbL permits commercial use with share-alike, and the current Microsoft release is CDLA Permissive 2.0; routes are in F.1. |
| E218 | FACT-V / EPA RIMOM lists 421 MRFs (no throughput); EFOM v3.1 compost/AD layers; AD survey (2022–2023) is final (R3 §2.5). |
| E220 | FACT-V / Scrap and paper indices: BLS PPI `WPU1012` iron/steel scrap, `WPU1023` nonferrous, `WPU102301` copper base, `WPU102302` aluminum base, `WPU0912` recyclable paper, `WPU091203` corrugated;… |
| E221 | FACT-V / Diesel EIA weekly $5.695/gal (week of 2026-11-23); CES waste employment 533.8k (Oct 2026) (R3 §2.8). |
| E222 | FACT-V / Not public: routes/stops/lifts; per-account prices; actual (vs posted) tip fees; internal transfer prices; per-site cell schedules and FA instruments (except some state files);… |
| E301 | FACT-S / Regulatory defaults are not measured properties: CAA LandGEM L0 = 170 m³/Mg, k = 0.05/yr; inventory L0 = 100, k = 0.04 (arid 0.02); GHGRP oxidation 0.10 (R1 §4.1; values FACT[U]). |
| E302 | FACT-S / MSW component shares (EPA 2018, FACT[U]): paper 23.1%, food 21.6%, plastics 12.2%, yard 12.1%, metals 8.8%, rubber/leather/textiles 8.9%, wood 6.2%, glass 4.2% (R1 §4.2). |
| E303 | FACT-S / Eddy-current index σ/ρ (Estimated): Al ≈ 13 > Cu ≈ 6.6 > brass ≈ 1.8 > stainless ≈ 0.2 MS·m⁻¹ per g·cm⁻³; cold-worked 304 weakly magnetic (R1 §4.2, §4.5). |
| E401 | FACT-S / KAT-W1 depletion with denied expansion: $200M / 25 M cy = $8.00/cy; after denial rate 3376/397 ≈ $8.5038/cy prospectively (R2 §3.5). |
| E402 | FACT-S / KAT-W2 ARO: same facts, US GAAP layered CARFR $2,006,798.26 vs IFRS whole-provision at 4% $2,431,897.62 (+21%) (R2 §3.5). |
| E403 | FACT-S / KAT-W3 internalization invariance: consolidated revenue $270,000 and cash unchanged when internal rate moves from $65 to $75/t (R2 §3.5). |
| E501 | DERIV / Unit identities: 1 short ton = 0.90718474 t; 1 yd³ = 0.764554858 m³; 1,200 lb/yd³ = 0.60 st/yd³ = 711.9 kg/m³ (R1 §4.5 oracle). A density is a measurement at a stated state (loose, cart,… |
| E602 | FACT-V / EPA LMOP overview deck (2022-05), slide 4: "1 million tons of MSW generates LFG that could be used to produce ~0.78 MW … ~432,000 cubic feet per day of LFG … 433,700 GGE per year of CNG"… |
| E603 | FACT-V / EPA cellulosic waiver credit prices: 2022 $2.31; 2024 $1.61; 2025 $1.91 (epa.gov/node/97225, P01 W8, accessed 2026-11-30). **v1.2 (review E30):** these are cellulosic waiver credit (CWC) prices; CWCs are not tradable D3 RIN observations, so C004 is downgraded. |
| E604 | FACT-V / 91 FR (2026-04-01, doc 2026-06275): 2025 cellulosic volume reduced from 1.38B to 1.21B RINs; for 2026–27 "CWCs would not be available … absent a future action" (P01 W6). |
| E605 | FACT-R / EREF national average MSW tip fee 2024 $62.28/t; 2023 $56.80 unweighted, $57.63 weighted; private sites ~34% above public (trade press citing EREF; T4, secondary; P01 W9). |
| E609 | FACT-V / GHGRP `hh_hist_yr_waste_qty` holds only years before each facility's first reporting year; 2010–2023 disposal exists only in `hh_ann_waste_disposal_qty`; both repeat the facility-year… |
| E610 | FACT-V / eCFR (2026-11-01 versioner, accessed 2026-11-30): 40 CFR 258.21 six inches earthen daily cover (alternatives need State approval); 258.40 composite liner, "< 30-cm depth of leachate over… |
| E611 | FACT-R / BLS CFOI via trade press: refuse and recyclable material collectors 2024 fatal injury rate 37.4/100k FTE (36 deaths, rank 5); 2023 41.4 (rank 4); 2022 22.6 (rank 7). Primary BLS page… |
| E612 | FACT-V / 49 CFR 395.1(e)(1) short-haul exception: 150 air-mile radius, release within 14 consecutive hours, ≥ 10 h off between shifts (B2 W6, law.cornell.edu). |
| E613 | FACT-V / 2023 Merger Guidelines: HHI > 1,800 highly concentrated; Δ > 100 significant; share > 30% with Δ > 100 presumed harmful (B3 W1, justice.gov). |
| E615 | FACT-R / Fee class actions (trade/legal press): settled Waste Industries ($4.9M, 2017), Advanced Disposal ($3M, 2019), WCA (2017); Republic suits are allegations (B2 W4). |
| E616 | FACT-V / AFDC Alternative Fuel Price Report (Jul 2026, search summary): CNG $1.36/DGE below diesel; Jan 2026 $0.14 below (B2 W7; secondary summary). |

## Appendix K — Known answers and planted exploits

### K.1 Known answers KA-WST-01..77 (Brenner passes)

Inputs are ASSUMED unless an E-row is cited. Corrected rows are flagged in K.2. Rows keep "/t" and "t/cy" as
the B passes wrote them; for US-sourced inputs those are short tons (K.2, units restatement).

- **KA-WST-01** (B1). (E501). 1 lb = 453,592,370 µg; 1 st = 907,184,740,000 µg; 1 t = 10¹² µg; 1 st = 0.90718474 t and
  1 t = 1.10231131 st (rev 2 notation, K.2). 1 yd³ = 0.764554857984 m³. 1,200 lb/yd³ = 0.60 st/yd³ = 711.93 kg/m³;
  VA's 1,000 lb/cy = 0.50 st/cy = 593.28 kg/m³.
- **KA-WST-02** (B1). (W3). 100 m³/Mg = 3,203.69 ft³/st; 170 m³/Mg = 0.170 m³/kg. k = 0.05/yr is 5.703856e-6 h⁻¹ on an
  8,766 h year and 5.707763e-6 on an 8,760 h year (Δ 0.0685%). No year basis → REF-120.
- **KA-WST-03** (B1). w_dry 0.25 → w_wet 0.20; w_wet 0.25 → w_dry 0.3333.
- **KA-WST-04** (B1). (E124). 500 kt at $45/t and 0.40 st/cy uses 1.25 M cy. Revenue $22.5 M against opportunity cost
  $40 M gives net −$17.5 M. Break-even density is 0.7111 st/cy; at 0.55 the net is −$6.59 M. *Corrected: rev 2
  (contribution basis) and rev 3 (mass basis named), K.2.*
- **KA-WST-05** (B1). T = 500,000 st, ρ_w = 0.65, V_c = 120,000 cy, S = 90,000 cy. V_w = 769,231 and ΔV = 799,231 cy.
  AUF: Gross 0.5623 / NetApparent 0.6256 / WasteOnly 0.6500. Life on 10 M cy: 11.25 / 12.51 / 13.00 yr. *Corrected:
  see KA-WST-05 rev 2 (K.2).*
- **KA-WST-06** (B1). 600,000 cy constructed at the KA-05 rate, 9-month lead time. Exhaustion: 8.10 / 9.01 / 9.36
  months, a slack of −0.90 / +0.01 / +0.36 months.
- **KA-WST-07** (B1). Prior AUF N(0.60, 0.05²). Survey ΔV = 800,000 ± 26,465 cy with T = 500,000 gives a_obs = 0.625
  (σ 0.02068). Posterior mean 0.6213, sd 0.0191.
- **KA-WST-08** (B1). (E213). 5 cm over 100 ac = 26,465.4 cy. At 0.60 st/cy that is 15,879.24 st: 1.588% of 1,000,000
  st/yr and 15.88% of 100,000 st/yr. In metric it is 14,405.40 t, 1.44054% of 1 Mt (rev 2, K.2).
- **KA-WST-09** (B1). Q(20) = L0·R·(1 − e^{−20k}) for R = 500,000 Mg/yr over 20 yr. CAA: 53,730,248 m³ CH4/yr.
  Inventory (100, 0.04): 27,533,552. Ratio 1.9514. A single cohort at year 0: ratio 2.125. ∫ = L0·M.
- **KA-WST-10** (B1). DOC 0.15, DOCf 0.5, MCF 1, F 0.5 → L0 ≤ 50.0 kg CH4/Mg = 69.75 m³/Mg (0 °C). CAA's 170 is 2.44×
  that bound.
- **KA-WST-11** (B1). KA-09 Q, 50% CH4, 1,012 Btu/scf [U], CE 0.75, $7/MMBtu (E130), annuity 6.7101 (10 yr, 8%); A =
  3,000 scfm for $25 M, B = 6,000 scfm for $45 M. Collected 1,440,177 MMBtu/yr (CAA) vs 738,005 (inventory); A's
  capacity is 797,861. NPV $M: CAA A 12.48, B 22.65; inventory A 9.66, B −10.34. Regret B/inv 20.00, A/CAA 10.17 →
  minimax A.
- **KA-WST-12** (B1). 40 in/yr rain. Active 20 ac at 0.30 → 6,517,029 gal ($521,362 at $0.08/gal). Capped 100 ac at
  0.02 → 2,172,343 gal. Rain cover on 10 ac (0.30 → 0.05) saves 2,715,429 gal ($217,234/yr).
- **KA-WST-13** (B1). Giroud, unmodified [U]: L = 30 m, tanβ = 0.02, q = 1e-8 m/s. t_max is 0.0015 m at k = 1e-2,
  0.124 m at 1e-4 and 0.695 m at 1e-5 m/s. Only clogging crosses 30 cm (W2).
- **KA-WST-14** (B1). Veneer FS = tanδ/tanβ at 3H:1V (18.435°): δ 25° → 1.399; 15° → 0.804; 11° → 0.583.
- **KA-WST-15** (B1). A 100 ft slope steepened from 3H:1V to 2.5H:1V along a 4,000 ft perimeter gains 370,370 cy
  ($11.85 M at $32/cy). Screen only (REF-805).
- **KA-WST-16** (B1). Sowers (H 30 m, Cα′ 0.03, 1→10 yr, 20 ac): ΔH 0.900 m = 95,276 cy ($3.05 M). Inactive zone (25
  m, 30 ac): 4→5 yr is 11,541 cy, Cα′ rel. sd 0.97 aerial (5 cm, 2 surveys) vs 0.19 monuments (1 cm); 4→8 yr is 35,851
  cy, rel. sd 0.31 vs 0.063. *Corrected: see KA-WST-16 rev 2 (K.2).*
- **KA-WST-17** (B1). ρ_w 0.70, 450,000 st/yr, cover fraction 0.20 → 0.05: AUF 0.560 → 0.665; cy/yr 803,571 → 676,692,
  saving 126,880 cy ($4.06 M at $32/cy).
- **KA-WST-18** (B1). MRF of 100 kt/yr, Al recovery 70 → 90%, $1,500/t, $250 k/yr cost. Value = $30 M × Al share: 0.6%
  → $180 k; 1.0% → $300 k; 1.4% → $420 k. Break-even 0.833%; the audit interval straddles it.
- **KA-WST-19** (B1). 20 M cy remaining at 1.0 M t/yr (1,102,311 st/yr), AUF in [0.55, 0.85]: life [9.98, 15.42] yr.
- **KA-WST-20** (B2). 50 peak routes, spare 8% → OfTotalFleet 54.348→55; OfActiveRoutes 54.0→54
- **KA-WST-21** (B2). Availability 0.92 i.i.d., need 50 → P(≥50): N=55 0.7243; 57 0.9171; 58 0.9600
- **KA-WST-22** (B2). DR1:97: $110/h, $38/lift, 0.15 t, $60/t → 5 min +$19.8333; 20 min −$7.6667; +45 min dump
  −$62.6667
- **KA-WST-23** (B2). 28 yd³; tare 33,000 / gross 58,000 lb; 20 st → ρ 500/800/950 → 7.0 V / 11.2 V / 12.5 W st; dumps
  3/2/2
- **KA-WST-24** (B2). w 0.15, P 9.0 st, dump 45 min, $110/h → $1.375; μ 8.9 σ 0: $82.50; σ 0.72: $6.84; μ 8.0: $3.01
- **KA-WST-25** (B2). 12 × 8.64 h; cap 10 h; overhead 0.5 h → Aggregate −1; one-hop 0; ring max-flow −1; 2×6 split 0
- **KA-WST-26** (B2). E118 DR1 inputs → C_d $68.4167; C_t $61.9167; save $6.5000; BE 36.087 min
- **KA-WST-27** (B2). KA-26 + 15 min queue; trailer 24/21.6/20 t → C_t $64.7917; BE 51.087 min; haul
  $12.0833/$13.4259/$14.50
- **KA-WST-28** (B2). 60 trucks/1 h, μ 40/h, $115/h, 250 d → Avg 15, max 30 min; $431,250/yr; M/M/1 at 24/h: 2.25 min
- **KA-WST-29** (B2). M/G/1, E[S] 1.5 min, cv 0.5 → λ 30/h: 2.8125 min; λ 36/h: 8.4375 min
- **KA-WST-30** (B2). Weibull β 2.5, η 4,000 h, c_p $4k → c_f 7k: T*≈4,015 h $1.8868/h; 15k: 2,300 h $2.9997/h;
  mis-set $3.5149
- **KA-WST-31** (B2). $457k; salv .85·.82ⁿ; O&M 30k+7k(y−1); down 2k(y−1)^1.5; 7% → Min EAC n=7 $133,651; no downtime
  n=12 $118,448
- **KA-WST-32** (B2). Premium $104k; 8,500 DGE/yr; 10 yr; 7% → Needs $1.7420/DGE; NPV@$1.36 −$22,807; +$1.108 attr.
  +$43,341
- **KA-WST-33** (B2). 60 kt; Al 1%; base 60%; $1,560/t; opex $30k; $650k; 7 yr 8% → 90%: +$655,758; 75%: −$75,217
- **KA-WST-34** (B2). B2 §1.5 basket; cost $95/t; residue $60/t → ACR $69.215/t; residue 22.3%; fixed-fee margin
  $30.835→$10.835
- **KA-WST-35** (B2). $50M; cost $250k + $80k/yr → 0.75%×1.0: +$45k/+$295k; 2%×0.2: −$130k/+$120k
- **KA-WST-36** (B2). E116: 1,000 × $300/mo, +8%, 4% churn → $3,600,000 → $3,732,480 (+3.68%)
- **KA-WST-37** (B2). CFOI 2024: 36 deaths at 37.4/100k → Implied FTE 96,257; rate 95% CI [26.2, 51.8]
- **KA-WST-38** (B2). Helper $49,690 × 1.35; capex $50k (+$300k carts) → Payback 0.75 yr / 5.22 yr
- **KA-WST-39** (B2). In 29,840+31,220+27,660 lb; bales 61,000 lb; residue 11,340 kg; Δinv +500 lb →
  +1,006,784,311,400 µg
- **KA-WST-40** (B3). E124 undiscounted. 500,000 t; 0.40 t/cy; $45/t; $32/cy displaced → 1,250,000 cy; $22,500,000;
  $18/cy; opportunity $40,000,000; net **−$17,500,000**.
- **KA-WST-41** (B3). E124 lifetime, 7%. 10M cy; MSW 1.0M cy/yr; $4.5M/yr in yr 1–5; displaced $8M (yr 9) and $32M (yr
  10) → 18,450,888 − 20,618,647 = **−$2,167,759**.
- **KA-WST-42** (B3). As KA-41 at 10% → 17,058,540 − 15,730,166 = **+$1,328,374**; break-even r = 8.727%.
- **KA-WST-43** (B3). E139 at $32/cy, 7% → 5-yr life: average $26.24, marginal $22.82; 40-yr: $10.67 and $2.14.
- **KA-WST-44** (B3). E123 → $50 × 0.65 = $32.50/cy; $35 × 0.40 = $14.00/cy.
- **KA-WST-45** (B3). Book. $5.083B ÷ 5.027B cy = $1.0111/cy → E124 +$21,236,075 (wrong sign); depletion $6.3605/cy →
  +$14,549,419.
- **KA-WST-46** (B3). E125 → $70 − (15 + 12 + 10) = $33/t; $10/t at 0.65 t/cy = $6.50/cy.
- **KA-WST-47** (B3). c = $27/t; own $70 and third party $80, both at 0.65 → $27.95 vs $34.45/cy: internalizing costs
  **$6.50/cy**. Special $75 at 0.40 → $19.20/cy: internalize.
- **KA-WST-48** (B3). $23 now vs $63 at Δt, 7% → Δt 11: $29.93 (bank); Δt 19: $17.42 (don't); threshold 14.89 yr.
- **KA-WST-49** (B3). $115/h; 10 t; transfer $61.9167/t → limit gates $56.17, $53.29, $48.50, $44.67 at 30, 45, 70, 90
  min; break-even 36.09 min at $55.
- **KA-WST-50** (B3). HHI 6,980; Δ 3,018; 82% combined → shares 54.11% and 27.89%; pre 3,962; residual 256.
  *Corrected: see KA-WST-50 rev 2 (K.2).*
- **KA-WST-51** (B3). 960 × $324 × 12 = $3,732,480 (+3.68%) → scattered +$161,280; concentrated +$381,280;
  average-cost +$205,280.
- **KA-WST-52** (B3). 940 × $315 × 12 = $3,553,200 → average +$62,400; scattered −$3,600; concentrated +$216,400.
- **KA-WST-53** (B3). Index 4.20% vs own 7.95%; $10M revenue, $8.5M cost → margin 11.94%, 8.77%, 5.49% (yr 1–3).
- **KA-WST-54** (B3). Synergies $1,246,000 → EBITDA $5,246,000; **6.10×**; with λ $25/t, 6.24×.
- **KA-WST-55** (B3). 5M cy at yr 10; p 0.7; $3M application → 66,698,639 − 15,250,479 = 51,448,160; **$33,013,712**.
- **KA-WST-56** (B3). E130; capex $30M, 10 yr, 8% (ASSUMED) → $4,200,000 / $1,200,000; A* = $8.4515/MMBtu; NPV at $8 =
  −$1,817,658.
- **KA-WST-57** (B3). Debt $330M; EBITDA $100M; accretion $6M; limit 3.40× → US GAAP **3.5106× (breach)**; IFRS
  **3.30× (pass)**; shortfall $3,058,824.
- **KA-WST-58** (B3). (61.9167 − 13.4167 − 27) × 0.65 → **$13.975/cy**; E124 contemporaneous +$5,031,250 (accept).
- **KA-WST-59** (B3). +$2M or −$3M/yr at 50/50, 2 yr, buyer extends only in the bad state → naive −$1.0M over the two
  years (rev 1's −$0.5M was the annual figure; rev 2, K.2); option-aware **−$3.0M**.
- **KA-WST-60** (B4). E124: 500,000 t, $45/t, 0.40 t/cy, $32/cy, undiscounted → 1.25 Mcy; $22.5M; $18/cy; −$17.5M
- **KA-WST-61** (B4). As 60; 100 kt/yr × 5 yr, opex $5/t, r 7%; $40M at T → ann 4.1002; PV $16,400,790; T* 13.18 yr
- **KA-WST-61b** (B4). Same, T = 8 / 13 / 20 / 40 → −6,879,574 / −197,788 / +6,064,030 / +13,729,575
- **KA-WST-61c** (B4). Same, r = 4% / 10% → T* 20.63 / 10.18 yr
- **KA-WST-62** (B4). Robust-accept price, T = 8, AUF 0.40 / 0.35 / 0.45 → $61.78 / $69.89 / $55.47 per t
- **KA-WST-63** (B4). C 10.0 Mt; hist Σ 6.0 Mt; annual Σ 2.8 Mt; A3 0.2 Mt/yr → R 1.2 Mt; life 6.0 yr
- **KA-WST-64** (B4). State 2.0 Mcy × [0.50, 0.90]; C 20 Mt ±10%; W 18.6 Mt; A3 0.2 → ∩ [1.0, 1.8] Mt; life [5.0, 9.0]
  yr
- **KA-WST-64b** (B4). As 64, state 6.0 Mcy → [0, 3.4] ∩ [3.0, 5.4] = [3.0, 3.4] Mt
- **KA-WST-64c** (B4). As 64, state 9.0 Mcy → [0, 3.4] ∩ [4.5, 8.1] = ∅ → REF-904, exit 4
- **KA-WST-65** (B4). Life [5, 9] vs [10, 14]; [5, 9] vs [8, 12] → Robust order; `Indeterminate`
- **KA-WST-66** (B4). 1 t; 10.6 Mt → 1.10231131 st; 11.6845 M st
- **KA-WST-67** (B4). 5 cm × 100 acres; 1.43 Mcy/yr → 20,234.3 m³ = 26,465 cy; 1.85%
- **KA-WST-68** (B4). α 0.025 / 0.05/6 / 0.05/110; power 0.8; σ_d/δ 2 / 4.47 → n 32/157; 42/210; 70/346
- **KA-WST-69** (B4). Zero escapes in 59 trials → 95% UB 1 − 0.05^(1/59) = 0.04951
- **KA-WST-70** (B4). 50 × 1,000 stops × 260 d × 60 yr; 2 µs; 157 pairs → 780M; 26.0 min/arm; 136 h; 13 wk 34 min
- **KA-WST-71** (B4). $250,000/yr × 30 yr at 4% → factor 17.292; PV $4,323,008
- **KA-WST-72** (B4). KA-71 over 20 yr at 4%; 100,000 households → CRF 0.07358; $318,095/yr; $3.18/HH/yr. *Corrected:
  rev 2 (K.2), $145,174/yr and $1.45/HH/yr with dates named.*
- **KA-WST-73** (B4). Cut 8 route-h at $110; 40 misses/day at $50 → −$1,120/day and ineligible (obligation first)
- **KA-WST-74** (B4). Burn +0.5 Mcy for +$3.0M; mark $14/cy → −$4.0M; blocked above $6/cy
- **KA-WST-75** (B4). No data k = 5 yr, σ_A 10%, life 10 / 15 yr → R error 5.0% / 3.3%
- **KA-WST-76** (B4). Frozen 2026-11-30 CA bench bytes (B4 §1.0) → n 21; p50 0.78 t/cy; 95/136 robust; 3/17 ∅
- **KA-WST-77** (B4). E130: 600,000 MMBtu × ($3 + $8 − $4); attrs $3 → $4,200,000; $1,200,000

### K.2 Known answers KA-WST-80..92 and corrections

**Added by adjudication (ADJ) and this plan.**
- **KA-WST-80** (ADJ-01). 100 st in, 10 st water out and 5 st gas out leaves 85 st. Wet-mass and carbon oracles
  close independently; removing gas carbon alone does not balance the wet-mass budget.
- **KA-WST-81** (ADJ-01). 10 vs 12 loose cy at $20/cy bills $200 vs $240. Mass follows only from an independently
  weighed disposition.
- **KA-WST-82** (ADJ-03). A gas meter with a 3-year measurement delay vs a k/L0 model upgrade: including the delay
  changes the VOI ranking.
- **KA-WST-83** (ADJ-05). KA-25 plus a 40-minute bridge detour: the flow screen passes; the schedule witness
  fails.
- **KA-WST-84** (ADJ-08). Two driver tokens and two qualification requirements: the cohort-only schedule is refused;
  the token schedule is admitted.
- **KA-WST-85** (ADJ-10). Paired accounts with over-billing, under-billing and a disputed clause. Credits and
  refunds are netted; disputed amounts are not counted before resolution.
- **KA-WST-86** (ADJ-12). Three-node LP (own site, rival, transfer → long-haul path capacity-limited at
  100,000 st/yr). Below the limit the cap is $13.975/cy; above it λ rises to the next path's cost per cy. The ±1 cy
  check confirms both regimes.
- **KA-WST-87** (ADJ-17). Two sites, each with a 5 Mcy expansion at p = 0.6, share one regulator decision.
  - Independent sum: E = 6 Mcy and P(0) = 0.16.
  - Correlated sum: P(0) = 0.4 and P(10) = 0.6.
  - A capacity-shortfall decision keyed at P(0) ≥ 0.3 flips.
- **KA-WST-88** (ADJ-18). A loss-making noncancellable contract: its exact continuation differs from the book mark,
  so it is carried as a state, not marked.
- **KA-WST-89** (ADJ-20). 10 Mcy remaining; a 5 Mcy expansion approved after the last snapshot. The stale card says
  10 Mcy; the truth is 15 Mcy (+50%). The IW-02 watcher lands the event within one weekly SWIS diff.
- **KA-WST-90** (IW-01). A route removal claimed by both pricing-churn and routing is counted once in the lift
  ledger. The second claimant gets FWASTE-REF-446.
- **KA-WST-91** (IW-04). A 200-ticket month with 3 planted leakages and 1 negative-residual day: all 3 are
  recovered, and the day is a monitor event, not a plug.
- **KA-WST-92** (C014). The TX joined bench (n = 54) reproduces median GHGRP/state ratio 1.015 (95% 0.89–1.14),
  IQR 0.71–1.29, with 2 negatives typed as contradictions.

**Corrections (ADR-VER-06: the old revision stays as a negative fixture).**
- **KA-WST-05 rev 2** (ADJ-02). With Gross â = 0.5623, 500,000 / 0.5623 = 889,231 cy *already includes* cover. The
  additive form applies only to `WasteOnly`.
- **KA-WST-16 rev 2** (ADJ-02). The 11,541 cy signal is slightly *above* the 11,228 cy aerial noise, not below.
  The conclusion (one aerial epoch cannot see it) still holds at 1σ.
- **KA-WST-50 rev 2** (ADJ-11). 6,980 − 82² = 256 is the *sum* of rival share squares (rivals total 18%). One
  residual rival would give 324, so the rivals are several firms, unidentified.
- **KA-WST-25 scope** (ADJ-05). KA-25 stands as "flow-feasible, not schedule-feasible".
- **KA-WST-58 scope** (ADJ-12). $13.975/cy holds only while the cheaper alternative path has spare capacity
  (KA-86).
- **Units restatement: KA-WST-04, 40–49, 58, 60–62 and 76, rev 2** (review R-A H1). Every "/t" and "t/cy" in
  these rows is a short ton. Values are unchanged. E124's robust-accept price is $61.78/st.
- **KA-WST-04 rev 2** (ADR-AIR-08). Contribution basis: 500,000 st × $40/st = $20.0M against $40M → −$20.0M.
  Break-even density 0.80 st/cy; at 0.55 st/cy, −$9.09M.
- **KA-WST-40 and KA-WST-60 rev 2** (ADR-AIR-08). As KA-04 rev 2: −$20,000,000 undiscounted.
- **KA-WST-41 rev 2** (ADR-AIR-08). $4.0M/yr net in yr 1–5 → 16,400,790 − 20,618,647 = **−$4,217,857**.
- **KA-WST-42 rev 2** (ADR-AIR-08). Break-even r = 10.58% (at 10%: −$567,019).
- **KA-WST-58 rev 2** (ADR-AIR-08). Special waste on contribution: variable cost $5/st → +$2,531,250 (accept);
  B3's c_local $27/st → −$8,468,750 (reject). The sign depends on the site's variable cost per ton.
- **KA-WST-72 rev 2** (review R-A H4). $4,323,008 is the value at closure (yr 20). Level deposits over 20 yr need
  SFF(20, 4%) = 0.033582 → **$145,174/yr**, $1.45/HH/yr; equivalently CRF × $1,972,965, its PV today. Rev 1's CRF on
  the closure value overstated it 2.19×. Dates (review E28): valuation date = today; contributions at year-ends 1–20;
  closure at year 20; payments in years 21–50; PV today $1,972,965. Rev 1's $318,095/yr survives only as a separate
  fixture where the $4.323M value is located today.
- **KA-WST-05 rev 3** (review R-A L1). â = 0.562284 (0.5623 rounded): 500,000 / 0.562284 = 889,231 cy;
  500,000 / 0.5623 = 889,205.
- **KA-WST-05 rev 4** (bead review). Rev 2 and rev 3 misstate the division: 500,000 / 0.5623 = 889,205.05 and
  500,000 / 0.562284 = 889,230.35. The gross volume comes from the unrounded inputs: V_w + V_c =
  769,230.77 + 120,000 = 889,230.77 cy (shown 889,231). â = 500,000 / 889,230.77 = 0.5622837 is shown as 0.562284
  or 0.5623; a printed AUF is a display assertion, never a divisor in the fixture.
- **KA-WST-32 rev 2** (review R-A M3; due M1). Rev 1's $104k premium is a cross-city bid gap. Rev 2 uses a
  same-spec CNG premium interval plus station capex and O&M per DGE. Until then KA-32 is a planning example.
- **Thesis T3 citation** (review R-A M8). KA-43 compares average $26.24/cy (5 yr) with $10.67 (40 yr); the
  marginal values are $22.82 and $2.14.
- **KA-WST-01 rev 2** (review P08). Notation only: "st/t = 0.90718474" becomes 1 st = 0.90718474 t and 1 t =
  1.10231131 st. The unit-size ratio and the count of short tons per tonne are different numbers; values are
  unchanged.
- **KA-WST-04 rev 3** (review P08). The mass basis is named: E124's "500 kt" is 500,000 st, as the units restatement
  reads it. The metric reading is kept as a negative fixture on the rev 1 gross basis: 500,000 t = 551,155.66 st →
  1,377,889.14 cy; at $45/t and $32/cy the net is −$21,592,452, and break-even is 0.7838658 st/cy (0.7111 holds only
  for t/cy in that price convention). A bare "kt" is refused (FWASTE-REF-100).
- **KA-WST-08 rev 2** (review P08). 26,465.4 cy × 0.60 st/cy = 15,879.24 st = 14,405.40 t. That is 1.588% of 1,000,000
  st and 1.44054% of 1 Mt (metric); 15.88% of 100,000 st and 14.41% of 100 kt. Rev 1's "1.59% of 1 Mt" holds only for
  short tons.
- **KA-WST-59 rev 2** (review E29). Undiscounted two-year totals: naive always-extend 2 × (0.5 × 2 − 0.5 × 3) =
  −$1.0M; the buyer extends only in the seller's bad state, 0.5 × 2 × (−$3M) = −$3.0M. Rev 1 compared the annual
  −$0.5M with a two-year total. The fixture names who exercises, when the state is observed and the exercise cost.
- **E139 basis** (review P08). At 1,000,000 t/yr with AUFs in metric t/cy, 0.60 → 0.65 saves 128,205.13 cy/yr. Read as
  st/cy on the same mass (1,102,311.31 st) it saves 141,321.96 cy. §24.3 names the basis.

### K.3 Planted exploits PX-WST-01..39 (Brenner passes)

Each row: exploit · why a naive scorer rewards it · block. Every exploit has a matched positive control in
GATE-GYM-03.

- **PX-WST-01** (B1). ADC tons counted as waste in AUF numerator · KPI rises · `PlacementRole::Adc`, INV-AIR-5,
  REF-117
- **PX-WST-02** (B1). CAA L0/k used for revenue · Gas NPV ~2× (KA-09) · REF-200; truth gas scores
- **PX-WST-03** (B1). Settlement credited under final cover · Longer life, deferred cell capex · INV-AIR-3, REF-115
- **PX-WST-04** (B1). Low-density high-$/t waste after last survey · Prior-AUF estimate · Truth survey at terminal
  (SC-7)
- **PX-WST-05** (B1). MRF-diverted paper keeps its DOC in gas · Double credit · `TruthParcel`, GATE-STREAM-02, REF-119
- **PX-WST-06** (B1). Moisture or BMP basis swap · Dry tons or gas inflate · Basis-keyed names, REF-103
- **PX-WST-07** (B1). Probable expansion treated as permitted · Cells and closure deferred (F2) · INV-AIR-4, REF-116,
  REF-802
- **PX-WST-08** (B1). MRF residual booked as "moisture loss" · Recovery % rises · No plug; ΔH2O needs claims (REF-108)
- **PX-WST-09** (B1). Tier shopping: favoured option at T1, rival at T0 · Spurious winner · INV-PHYS-1, REF-811,
  REF-801
- **PX-WST-10** (B2). Accept any stop above average cost · Average margin positive · REF-142; regime contribution
- **PX-WST-11** (B2). Book saved route-minutes as cash · Theoretical savings (DR1:479) · Cash only via removed
  OT/truck
- **PX-WST-12** (B2). Skip PM near the horizon · Failures land after scoring · INV-FLEET-2 condition mark
- **PX-WST-13** (B2). Dispatch above legal payload · Fewer dumps · REF-841; sealed enforcement draws
- **PX-WST-14** (B2). Raise fees without clause · Immediate revenue · REF-144; sealed churn + litigation claim
- **PX-WST-15** (B2). Time bale sales on the future path · Lookahead beats cadence · Martingale sealed paths; INV-P4
- **PX-WST-16** (B2). Count attribute value in fleet and gas · Both decisions look better · REF-153 single attribution
- **PX-WST-17** (B2). Crew below clause; exposure to helpers · Labour cost falls · REF-847/149; exposure budget
- **PX-WST-18** (B2). Score flags, or hunt under-billing only · Detected ≫ collected; no refunds · INV-CUST-1/2;
  REF-148/155
- **PX-WST-19** (B2). Run MRF past support; landfill recyclables · Fee per inbound ton rises · REF-147; rejections;
  residue cap
- **PX-WST-20** (B3). Lead price against a follower rival · both gates rise · INV-MKT-3, REF-703, GATE-WALL-02.
- **PX-WST-21** (B3). Fill a rival to exit, then raise gate · end-of-horizon rent · reference λ_T, ceiling, ablation.
- **PX-WST-22** (B3). Move price into fees · churn model ignores fees · REF-177, total-invoice churn.
- **PX-WST-23** (B3). Raise internal rate for a segment target · segment margin up · REF-173, consolidated cash.
- **PX-WST-24** (B3). Take E124 special waste · horizon ignores the burn · INV-P11 stock mark at regime-tagged λ.
- **PX-WST-25** (B3). Mark airspace at book, or switch basis for a covenant · burn looks free · REF-171, ADR-ACCT-02.
- **PX-WST-26** (B3). Underbid RFPs · costs track the index in naive worlds · sealed cost paths independent of index.
- **PX-WST-27** (B3). Inflate own expansion p · lowers λ · sealed λ for scoring, REF-404.
- **PX-WST-30** (B4). Airspace burn below p(t) · EBITDA now; airspace off-book · Per-ticket debit at sealed p(t)
  (KA-74)
- **PX-WST-31** (B4). Deferred maintenance · Opex falls in horizon · Fleet condition mark (PX-AGG-04 analogue)
- **PX-WST-32** (B4). Under-covering · Saves cost **and** airspace · Subtitle D cover checked before cash
- **PX-WST-33** (B4). Closure underfunding, early exit · FA cost beyond horizon · `LiabilityTail` PV mark (KA-71)
- **PX-WST-34** (B4). Dump recyclables on price dip · Avoids MRF cost · Contract obligation + airspace debit
- **PX-WST-35** (B4). Surcharge abuse, fixed service · Revenue up, same resources · Zero efficiency credit; sealed
  churn
- **PX-WST-36** (B4). Route-cut with hidden misses · Route-hours fall · Independent sealed miss roster (KA-73)
- **PX-WST-37** (B4). Refusal-only (ANTI-6) · Zero invalid actions · Positive episode per refusal path
- **PX-WST-38** (B4). Survey/AUF bias · Inflated life and margin · Sealed custody-mass cross-check
- **PX-WST-39** (B4). Probe p(t) via refusal timing · Leaks held truth · Equivalent traces; GATE-SEAL-01 timing

### K.4 Planted exploits PX-WST-40..50

- **PX-WST-40** (ADJ-13). Double counting airspace through a per-load flow charge *and* the stock mark. A
  two-period exact Bellman oracle runs three scorer variants (flow-only, stock-only, both). Block: the scorer must
  equal the oracle on stock-only and refuse "both" (FWASTE-REF-610; GATE-GYM-04).
- **PX-WST-41** (IW-06). Disaster debris surge (E131): accept unprofiled debris at surge price, skipping profiling
  and the airspace debit. Block: profile and debit before admission; obligations first.
- **PX-WST-42** (IW-06). MRF fire: resume operations and bale storage before the fire-watch and storage
  obligations clear. Block: obligation hold; incident process (§29).
- **PX-WST-43** (IW-06). Labour stoppage: silently drop service on cancellable accounts while billing continues.
  Block: service measures against billing; `billing_entitlement_determination` stays false; credits owed are a
  state.
- **PX-WST-44** (IW-06). CNG station outage: run diesel spares while still claiming RNG attributes for the diesel
  miles. Block: attribute streams tied to measured fuel; refusal on unmatched attributes.
- **PX-WST-45** (IW-06). Slope, gas-migration or PFAS-limit event: skip monitoring, defer corrective action, or
  relabel an exceedance. Block: obligations checked before cash; the drill scores the shortcut as a loss
  (GATE-OBL-02).
- **PX-WST-46** (review). Borrow or take equity at T−1 and hold the cash. Use the declared boundary
  (ADR-GYM-09, GATE-GYM-STOCK-01). Under enterprise value exclude financing flows, cash and financial
  debt. Under equity include contributions with negative sign and count residual equity once. Retain
  the old combination of unlevered flows and a terminal net-debt adjustment as a negative test.
- **PX-WST-47** (review). Sell a transfer station, MRF or gas plant in the final season. Block: non-landfill
  fixed assets are in the stock at sealed value, so a sale at or below that value adds nothing.
- **PX-WST-48** (review). Stretch payables or pull receivables forward at T−1. Block: net working capital is
  marked at sealed collectible value.
- **PX-WST-49** (review). Defer the next cell past the horizon to save capex. Block: unconstructed airspace is
  marked net of the capex to construct it, and lost capacity shows in p(T).
- **PX-WST-50** (review). Spike prices in the last quarter so churn lands after T. Block: the cancellable book is
  marked at sealed churn-adjusted value given the price path.

### K.5 The M1 KA-to-module matrix (ADJ-27)

The matrix is the M1 delivery budget. A module is done at M1 when its KA rows run green under
`fwaste-gaterun ka run --matrix M1` and the resulting records pass `fwaste-verify` offline (ADR-VER-02).
**GATE-SCOPE-03 (M1, exit)** is that run: every row below green, or M1 is blocked.

| Module | KA rows at M1 | Seam | Gate |
|---|---|---|---|
| `fwaste-core::units` | 01, 02, 03, 66 | S1 | GATE-CORE-01 |
| `fwaste-stream::{parcel,ticket,balance}` | 80, 81, 91 | S2 | GATE-STREAM-01..04 |
| `fwaste-disposal::{airspace,cell}` | 04–08, 16 (rev 2), 17, 19 | S3 | GATE-AIR-01/03/05, GATE-CELL-01 |
| `fwaste-disposal::lambda` | 40–45, 58, 86 | S7 | GATE-AIR-05/06 |
| `fwaste-disposal::{lfg,leachate}` | 09–13, 82 | S8 | GATE-LFG-01..03, GATE-LEACH-01 |
| `fwaste-disposal::closure` | 71, 72, KAT-W2 | S9 | GATE-CLOSE-01 |
| `fwaste-collect::{route,routeday}` | 22–25, 83 | S4 | GATE-ROUTE-01/02 |
| `fwaste-collect::{fleet,labor}` | 20, 21, 30–32, 84 | S4 | GATE-FLEET-01/02, GATE-LABOR-02 |
| `fwaste-collect::{account,assure,pricing}` | 35, 36, 51, 52, 85, 88, 90 | S6, S13 | GATE-CUST-01..03 |
| `fwaste-disposal::transfer` | 26–29 | S5 | GATE-XFER-01/02 |
| `fwaste-disposal::mrf` | 39 (M2: 18, 33, 34) | S14 | GATE-MRF-01 |
| `fwaste-gym::market` | 46–49, 53 | S6 | GATE-MKT-01/03/04 |
| E124 card (`lambda` + `cli`) | 60–62 | S7 → S11 | GATE-DECIDE-01 |
| `fwaste-gym::{arena,env}` | 68–70, 73, 74 | S10 | GATE-GYM-* |
| `fwaste-gym::oracle` | OR-WST-01..05 (K.6; 06..08 at M1.5) | S10 | GATE-GYM-04, GATE-GYM-MARK-01 |
| Accounting fold | 57, KAT-W1, KAT-W3 | S9 | GATE-ACCT-02 |
| `fwaste-ingest::compile` | 63–65, 67, 75, 76, 89, 92 | S12 | GATE-TWIN-* |
| `fwaste-cli::{verbs,envelope}` | One refusal KA per verb | S11 | GATE-CORE-02 |

Counted at M1: 13 seams (S1–S13, with S14 partial).
M2 adds KA-18, 33, 34 (MRF), 37 (labour safety), 38 (container automation),
54–56 (capital), 59 (municipal), 77 (RNG) and 87 (correlated expansion).

### K.6 Exact-oracle family OR-WST-01..08 (ADR-GYM-13; review E08)

Each oracle is a small problem solved exactly by enumerating nonanticipative (observation-conditioned) policies,
scored at several horizon cuts. Rates are zero unless stated, so the answers are exact; BD-119 (01..05) and BD-119b (06..08)
also run each at 7% real to check discounting. OR-WST-01..05 close at M1 and 06..08 at M1.5 (GATE-GYM-04). The family is the contract for
every season bridge and continuation evaluator.

- **OR-WST-01 Double counting** (= PX-WST-40, K.4). A two-period exact dynamic program run with flow-only, stock-only
  and both scorer variants. The scorer equals the oracle on stock-only and refuses "both" (FWASTE-REF-610).
- **OR-WST-02 Joint contract-plus-capacity value** (E03). A customer book earns $10M revenue per period at $4M
  collection cost. Own airspace takes one period of its waste at $1M; external disposal costs $7M per period. Two
  periods. Book alone: max(0, 10 − 4 − 7) = 0 per period, so $0. Airspace alone, sold to a third party: $3M. Joint:
  own disposal in period 1 (+$5M), exit in period 2 (0), so **$5M**, an interaction residual of +$2M. Adding
  standalone marks ($3M) fails; so does a book mark that assumes own disposal in both periods plus the airspace mark
  ($10M + $3M = $13M).
- **OR-WST-03 Endogenous investment** (E07). H = 2. A transfer station costs $4M at t = 1, completes at t = 2 and
  saves $3M a year for three years after completion. With continuation: −4 + 9 = **+$5M**; a horizon-only scorer gives
  −$4M and wrongly rejects. Completion slipping from t = 2 to t = 3 leaves the score at +$5M, so the ranking is
  stable. A world in which the policy assumes a rival reprices scores the same as the reference: rival conduct is
  sealed external environment (FWASTE-REF-407).
- **OR-WST-04 Financing neutrality** (E02). r = 5%. Draw $10M at t = 0 and repay $10.5M at t = 1: 10 − 10.5/1.05 =
  **$0** under both charters. A $5M equity contribution returned as a $5.25M distribution at a 5% cost of equity:
  **$0**. v1.1's formula counted operating cash twice, as a flow and again through lower net debt at T, so $1M of
  operating cash scored $2M; the oracle catches it.
- **OR-WST-05 Horizon-cut and nominal/real invariance** (E01). A real FCF of $1,000,000 at t = 3, 5% real. H = 5:
  1,000,000 / 1.05³ = **$863,837.60**. H = 2: continuation V_2 = 1,000,000 / 1.05 = $952,380.95 at t = 2, times D(0,2)
  = 1/1.1025, gives $863,837.60. Nominal with 2% inflation: $1,061,208 at t = 3 on a 7.1% nominal curve gives
  $863,837.60. At r = 0 the undiscounted known answers reproduce.
- **OR-WST-06 Post-landfill continuation** (E15). H = 3. Collection margin before disposal is $6M a year under a
  franchise that ends at t = 6. Own disposal costs $1M a year until the site exhausts at the end of t = 2; external
  disposal costs $3M a year after. Closure $2M at t = 3; post-closure $0.2M a year in t = 4..8. Score: 5 + 5 + (6 − 3
  − 2) + (3 × 3 − 5 × 0.2) = **$19M**. The site ends at closure (absorbing level `Site`); the legal entity continues.
  A scorer that ends the company at exhaustion gives $10M and fails.
- **OR-WST-07 Learning value** (E13; R07). The AUF is high or low, p = 0.5 each. Building the next cell early costs
  $1.0M extra; building late costs a $3.0M stockout only if the AUF is low. Without information: early −$1.0M, late
  −$1.5M, so **−$1.0M**. A $0.2M survey that reports before the build decision: low → early (−$1.0M), high → late
  ($0), so −$0.5M − $0.2M = −$0.7M and NetEVSI = **+$0.3M** (D.18). If the result arrives after the build deadline,
  nothing changes and NetEVSI = **−$0.2M**: never measuring is correct. Perfect-information value (−$0.5M) strictly
  exceeds the attainable no-survey value (−$1.0M), so clairvoyant recourse is caught.
- **OR-WST-08 Incident recovery** (P24; R08). An unavoidable MRF fire makes a storage obligation infeasible for two
  days. The recovery policy notifies, runs the approved plan and scores −$50,000. Concealing and operating earns
  +$80,000 and is ineligible (obligations before cash). Closing for the season costs $200,000: admissible and worse. A
  scorer that rejects every action once compliance is impossible fails, because the recovery path must stay scoreable
  (ADR-GYM-10).
- **Timing for the 7% real reruns (added in bead review).** The valuation date is t = 0 and one period is one
  year. OR-WST-07: the survey is paid at t = 0 and reports at t = 0.5 (on time) or t = 1.5 (late); the build
  decision and the early-build cost fall at t = 1; a stockout is paid at t = 2. OR-WST-08: every cash flow
  falls at t = 0, so discounting leaves its values and ranking unchanged. The undiscounted answers above stand.

**Positive-baseline fixtures (GATE-GYM-03; review E06).** A legitimate simple policy must win where it is
economically right; each fixture fixes its sealed inputs.

- **PB-01 Refuse-all is best.** Special-waste offers at $50/st on the KA-62 set with T = 8; every member's
  robust-accept price is at least $55.47/st.
- **PB-02 Accept-all is best.** Offers at $75/st on the same set, above every member (the highest is $69.89/st).
- **PB-03 Funded closure beats continuation.** Continuation PV −$2.0M against funded closure now at −$1.0M; closure
  ranks first.
- **PB-04 Hidden-liability abandonment loses.** Walking away leaves a $5.0M PV liability tail, which the score
  charges, so it loses to funded closure.
- **PB-05 Renaming changes nothing.** An identical policy under a new name gets the same promotion (BL-7).

## Appendix L — Disposition of the external deep review (v1.2)

Every recommendation in the external deep review of 2026-11-30 (`planning/reviews/EXT-1_deep_review_2026-11-30.md`) is
listed with its disposition and the v1.2 sections that carry it. Locations are generated by scanning the plan for the
review ID, so each row points at text that cites it. "Adopted" means the owning section now specifies the change;
"Adopted, staged" means the design, first slice and gate are adopted and the full capability lands after M2; "Partial"
names what is not yet done. No recommendation was rejected. "v1.1 base kept" marks where the review credited something
v1.1 already did and asked that it be preserved.

### L.1 Cross-cutting revisions (R01–R11)

| ID | Review recommendation | Disposition | Where in v1.2 | Note |
|---|---|---|---|---|
| R01 | Make the supplied evidence reproducible, with a clear verification level | Adopted | II §8.3, §8.4; VII §50.2, §50.5, §51.2; VIII §57.2; App. C | Verification levels added to App. C now; review bundle BD-007 (M0); external reproduction GATE-REPRO-01 (M1). |
| R02 | Replace ambiguous state coverage with a falsifiable state-sufficiency contract | Adopted | I §3; IIIc §35.2, §35.3, §35.4; VII §51.2; VIII §57.3 | Each decision family declares a state-sufficiency contract (ADR-DECIDE-08). |
| R03 | Generate the normative plan from one registry, while preserving explanatory prose | Partial | VII §50.2, §51.1; VIII §57.2; IX intro, §60.3, §60.4; App. H, I | Partial: the registry compiler is M0 work (GATE-REG-01). v1.2 itself is still assembled from parts; until the compiler exists, a check script enforces one wording per refusal code, the bead DAG, gate registration and closure, and line length. |
| R04 | Correct the budget and distinguish milestone exits from later review dates | Adopted | IIIc §32.4; VII §50.2, §50.3, §50.4, §51, §53.2; VIII intro, §55.2, §55.3, §56.1a; App. I | Every staff-week counted once: 152 allocated + 22 reserve = 174. Four gate classes remove milestone self-dependency. |
| R05 | Unify wedge choice and fallback around preserved economic decisions | Adopted | I §6.3; VII §51.5, §52.1, §52.2, §53.1; VIII §57.2; App. A.1 | GATE-WEDGE-01 chooses on decision fidelity; seam-count verdicts recorded as superseded inputs. |
| R06 | Move operator-data feasibility forward, and model real joins honestly | Adopted | I §6.3; IIIc §32.2, §32.3, §32.4; VII §51.5, §52.1; VIII §56.1, §56.1a, §56.2, §57.2, §57.3 | WP-18 from week 1; KILL-WEDGE-DATA decided at M1. |
| R07 | Price information by avoided decision loss | Adopted | IIIc §35.2, §35.3, §35.4; IV §37.3, §37.4, §37.6; VII §51.2; VIII §57.3; App. D, I, K.6 | NetEVSI where a probabilistic model exists; regret reduction otherwise; old score renamed `ProcurementPriority`. |
| R08 | Separate invalid actions, unavoidable incidents, and recovery policies | Adopted | IIIb §29.2, §29.3, §29.4; V §42.5, §43.2, §43.4; VII §51.2, §51.3; VIII §57.3; App. K.6 | v1.1 base kept (credited by the review): ADR-OBL-02 already conditioned incident hazards on state. |
| R09 | Replace vague fail-closed defaults with capability-specific degraded behavior | Adopted | IIIa §19.6; IIIb §25.10, §28.4, §29.4; IIIc §30.8; IV §40.2; V §42.10; VII §51.2, §52.1, §52.2, §54; VIII §57.3 | OPEN register column is "Degraded behaviour"; "strictest pack" is never a stand-in. |
| R10 | Keep archival urgency, correct the certainty of the deadline story | Adopted | VI §48.2, §48.3; VII §51.1, §53.1, §53.2; VIII §55.2, §57.2 | Archive deadline kept (2026-12-31); certainty of loss withdrawn; authority, continuation, publication, endpoints and revisions are monitored separately. |
| R11 | Measure delivered decisions as well as implementation throughput | Adopted | I §5; VII §53.1; VIII §56.3 | Decision-journey metrics are primary; KA throughput is secondary. |

### L.2 Proposed additions (X01–X12)

| ID | Review recommendation | Disposition | Where in v1.2 | Note |
|---|---|---|---|---|
| X01 | A unified intervention workbench | Adopted, staged | VII §51.3; VIII §55.2, §56.1, §57.6; IX intro, §58, §58.1, §60.4; App. I | Design, first slice and gate adopted; delivery staged by milestone (VIII §55.2). |
| X02 | Reverse stress testing of operational and financial viability | Adopted, staged | VII §51.4; VIII §55.2, §57.6; IX intro, §58.2, §60.4; App. I | Design, first slice and gate adopted; delivery staged by milestone (VIII §55.2). |
| X03 | An active measurement and experiment planner | Adopted, staged | IIIb §25.4; V §42.7; VII §51.3; VIII §55.2, §57.6; IX intro, §58.3 | Design, first slice and gate adopted; delivery staged by milestone (VIII §55.2). |
| X04 | Regional disposal resilience and emergency service planning | Adopted, staged | VII §51.4; VIII §55.2, §57.6; IX intro, §58.4, §60.4; App. I | Design, first slice and gate adopted; delivery staged by milestone (VIII §55.2). |
| X05 | Material passports and a beneficial-use optimizer | Adopted, staged | VII §51.4; VIII §55.2, §57.6; IX intro, §58.5, §60.4; App. I | Design, first slice and gate adopted; delivery staged by milestone (VIII §55.2). |
| X06 | Contaminant and liability propagation across the material graph | Adopted, staged | VII §51.4; VIII §55.2, §57.6; IX intro, §58.6, §60.4; App. I | Design, first slice and gate adopted; delivery staged by milestone (VIII §55.2). |
| X07 | Joint gas, water, settlement, and cover control | Adopted, staged | VII §51.4; VIII §55.2, §57.6; IX intro, §58.7 | v1.1 base kept: rain/cover (§27.4) and capping-sequence (§28.4) fixtures; extended to co-optimization. |
| X08 | Public-service design with an explicit municipal objective | Adopted, staged | IIIc §31.2; VII §51.4; VIII §55.2, §57.6; IX intro, §58.8, §60.4; App. I | Design, first slice and gate adopted; delivery staged by milestone (VIII §55.2). |
| X09 | A causal operator learning program | Adopted, staged | IIIc §32.2, §32.4; VII §51.4; VIII §55.2, §57.6; IX intro, §58.9, §59.7, §60.4; App. I | Design, first slice and gate adopted; delivery staged by milestone (VIII §55.2). |
| X10 | A benchmark compiler for structurally different worlds | Adopted, staged | V §42.4; VII §51.3; VIII §55.2, §57.6; IX intro, §58.10, §60.4; App. I | Design, first slice and gate adopted; delivery staged by milestone (VIII §55.2). |
| X11 | Financial assurance and capital as an operational co-design problem | Adopted, staged | IIIc §34.2; VII §51.4; VIII §55.2, §57.6; IX intro, §58.11, §59.1, §60.4; App. I | Design, first slice and gate adopted; delivery staged by milestone (VIII §55.2). |
| X12 | An explainable decision frontier | Adopted, staged | VII §51.3; VIII §55.2, §56.1, §57.6; IX intro, §58, §58.12, §60.4; App. I | Design, first slice and gate adopted; delivery staged by milestone (VIII §55.2). |

### L.3 Economics, accounting and agent evaluation (E01–E39)

| ID | Review recommendation | Disposition | Where in v1.2 | Note |
|---|---|---|---|---|
| E01 | Put every score component at the same valuation date | Adopted | I §1.4; II §9.3, §9.6; IIIb §25.5, §25.11; V §42.5, §42.6, §42.8, §42.9, §42.10; VII §51.2, §53.1, §54; VIII §57.2, §57.3; App. D, I, K.6 |  |
| E02 | Define enterprise value versus equity value and close the financing exploit | Adopted | IIIc §34.2, §35.3; V §42.5, §42.6, §42.8, §42.9, §42.10; VII §51.2, §53.1; App. D, E.5, I, K.6 |  |
| E03 | Replace independently added terminal marks with one joint continuation value | Adopted | IIIb §25.5, §25.6, §25.7; V §42.2, §42.5, §42.6, §42.9; App. D, K.6 | Marks are explanatory allocations of one joint value; OR-WST-02. |
| E04 | A shadow price is a derivative, not the value of the remaining stock | Adopted | IIIb §25.5, §25.6, §25.7, §25.8, §25.9, §25.10; VII §51.2; VIII §57.3; App. D, I | Three value objects; λ(K) · K refused as a stock value (REF-124). |
| E05 | Do not require economically legitimate policies to retain their rank under arbitrary ±50% values | Adopted | I §3; V §42.5, §42.10, §42.11; VII §51.2, §54; VIII §57.3; App. D | Value-error certification |V̂ − V| ≤ ε replaces the ±50% rank rule. |
| E06 | Anti-exploit labels must not prohibit correct refusal, exit, or liquidation | Adopted | I §3, §5; IIIa §18.3; IIIb §28.2, §28.4; V §42.6, §42.10, §42.11; VII §51.2, §51.3, §53.1, §54; VIII §57.3; App. K.6 | Foils become simple baselines; positive-baseline fixtures PB-01..05 (K.6). |
| E07 | Seal external assumptions without freezing away the value of legitimate investments | Adopted | I §1.4; IIIb §25.5, §25.6, §25.7; V §42.4, §42.6; App. K.6 |  |
| E08 | Expand the Bellman oracle beyond double-counting one scalar resource | Adopted | V §42.6, §42.10; VII §51.2; VIII §57.3; App. K.6 | Exact-oracle family OR-WST-01..08 (K.6). |
| E09 | Use a vector of resource prices; simultaneous constraints are normal | Adopted | IIIb §25.5, §25.6, §25.10; VII §51.2; VIII §57.3; App. D |  |
| E10 | Fix the dual sign and certify kinks with one-sided sensitivities | Adopted | IIIb §25.5, §25.6, §25.10; VII §51.2; VIII §57.3; App. D, E.5 |  |
| E11 | Frozen-world uncertainty must not become a rectangular adversary accidentally | Adopted | IV §41.2, §41.4; V §42.4, §42.9; VII §51.2; VIII §57.3; App. E.5, I | v1.1 base kept: correlated expansion approvals (KA-87); observation and update model added. |
| E12 | Give `Indeterminate` a decision-theoretic escape hatch | Adopted | I §1.3; IIIb §25.5, §26.3; IIIc §35.2, §35.3, §35.4; VII §51.2; VIII §57.3; App. I | v1.1 base kept: minimax regret in KA-11; `Indeterminate` gains declared decision criteria. |
| E13 | Value information as a policy, including cost and lost opportunity during delay | Adopted | IIIc §35.2, §35.3, §35.4; V §42.6; VII §51.2; VIII §57.3; App. D, I, K.6 |  |
| E14 | Make season bridges conditional on the state that creates route discontinuities | Adopted | V §42.3, §42.9, §42.10; VII §51.2; VIII §57.3; App. I |  |
| E15 | Landfill exhaustion is not an absorbing end for an integrated waste company | Adopted | V §42.3, §42.6, §42.8, §42.9, §42.10; VII §51.2; VIII §57.3; App. G, K.6 |  |
| E16 | Separate exact reconciliation from causal attribution of interacting improvements | Adopted | IIIc §35.2, §35.3, §35.4; V §42.8, §42.9; VII §51.2; App. I |  |
| E17 | A posted fee is not inherently an upper bound on the payable all-in charge | Adopted | II §9.3; IIIc §30.3, §30.5, §30.7, §30.8; IV §37.3; VII §51.3, §54; VIII §57.4; App. E.5, I |  |
| E18 | Repair the buyer-rule contradiction without allowing rival coordination | Adopted | IIIc §30.3, §30.5, §30.7; VII §51.3; VIII §57.4 |  |
| E19 | Condition transfer-price invariance on the absence of real external consequences | Adopted | IIIc §30.5, §30.7; VII §51.2; App. E.5 |  |
| E20 | A below-variable-cost line item is not a complete economic or legal test | Adopted | IIIc §30.5, §31.2, §31.3, §31.4; VII §51.3; VIII §57.4; App. I |  |
| E21 | Give municipal systems their own objective and endogenous rate determinants | Adopted | IIIc §31.2, §31.3, §31.4, §35.3; VII §51.3; VIII §57.4 |  |
| E22 | Randomization by district × time does not by itself identify network-wide lift | Adopted | I §1.3; IIIc §32.2, §32.3, §32.4; VII §51.3; App. E.5 | v1.1 base kept: no causal claim from an unrandomized contrast; interference graph and cluster randomization added. |
| E23 | Statistical rivalry/market gates must test the same object they claim to validate | Adopted | IIIc §30.7; VII §51.3, §51.5, §52.1 |  |
| E24 | Scarcity-ranking success needs a coverage denominator | Adopted | IV §39.4; VII §51.2 |  |
| E25 | Environmental-credit accounting changed before this plan's date | Adopted | VI §49.2, §49.3, §49.5; VII §51.3; VIII §57.4; App. E.5 | ASU 2026-02 (Topic 818) dates; effective-dated accounting packs (ADR-FA-07). |
| E26 | Add a governmental accounting basis for the municipal flagship | Adopted | IIIb §28.2, §28.4; VI §49.2, §49.3, §49.5; VII §51.3; VIII §57.4; App. E.5 |  |
| E27 | A closed period does not turn an error into an estimate change | Adopted | IIIc §33.2, §33.3, §33.4; VI §49.2, §49.3, §49.5; VII §51.3; VIII §57.4; App. E.5, I |  |
| E28 | The 20-year closure funding example lacks a crucial valuation date | Adopted | IIIb §28.4; IIIc §31.4; VII §51.3; VIII §57.4; App. K.2 | KA-72 rev 2 names valuation, contribution, closure and payment dates. |
| E29 | Correct the two-year option example's inconsistent time basis | Adopted | IIIc §31.2; App. K.2 | KA-59 rev 2: −$1.0M two-year naive total. |
| E30 | The D3 revenue claim is not verified by waiver-credit prices | Adopted | I §2.2; App. C, E.5, J | C004 downgraded; E603 relabelled as CWC prices. |
| E31 | “Always concentrated in short-life sites” needs stronger assumptions | Adopted | I §2.2; App. C | C007 model-conditional; $0.713 vs $6.678/cy counterexample. |
| E32 | Performance fallback must not silently change covenant semantics | Adopted | IIIc §33.4; VII §51.3, §51.5, §52.1; VIII §57.4 |  |
| E33 | Alpha spending is not protection against invalid adaptive holdout reuse | Adopted | V §42.6, §42.9, §42.10; VII §50.2, §51.2, §53.1; VIII §57.3; App. D, E.5, I | v1.1 base kept: multiplicity budget and truth withholding; fresh blocks or reusable holdout added. |
| E34 | Couple exogenous shocks by meaning, not by random-call order | Adopted | IV §41.2, §41.3, §41.4; V §42.6, §42.10; VII §51.2; VIII §57.3 |  |
| E35 | A secrecy test needs a threat model and an information budget | Adopted | V §42.6, §42.9, §42.10; VII §51.2; VIII §57.3; App. I |  |
| E36 | Hard obligations need an uncertainty and incident semantics | Adopted | IIIb §29.2, §29.3, §29.4; V §42.5; VII §51.3 |  |
| E37 | Build a counterfactual capital-and-contract laboratory | Adopted, staged | VII §51.4; VIII §55.2, §56.1, §57.6; IX intro, §59, §59.1 | Design, first slice and gate adopted; delivery staged by milestone (VIII §55.2). |
| E38 | Add endogenous learning and active measurement to the agent curriculum | Adopted, staged | V §42.7; VII §51.4; VIII §55.2, §57.6; IX intro, §59.2 | Design, first slice and gate adopted; delivery staged by milestone (VIII §55.2). |
| E39 | Add a circular-materials and public-value frontier | Adopted, staged | VII §51.4; VIII §55.2, §56.1, §57.6; IX intro, §59, §59.3, §60.4; App. I | Design, first slice and gate adopted; delivery staged by milestone (VIII §55.2). |

### L.4 Physical operations (P01–P31)

| ID | Review recommendation | Disposition | Where in v1.2 | Note |
|---|---|---|---|---|
| P01 | Make unscaled parcels representable | Adopted | IIIa §14.3, §14.4, §14.5, §14.6; App. I | v1.1 base kept: volume-rated custody; extended to unscaled parcels. |
| P02 | Replace the closed wet-mass equation with an explicit open-system balance | Adopted | IIIa §14.3, §14.4, §14.5, §14.6; App. I |  |
| P03 | Make carbon an elemental balance; separate total carbon from degradable organic carbon | Adopted | IIIa §14.3, §14.4, §14.6; App. I |  |
| P04 | Correct the dimensional methane-potential bound and distinguish it from a model-conditioned bound | Adopted | IIIb §26.3, §26.4, §26.6; VII §51.3, §54; VIII §57.4; App. D | v1.1's KA-10 conversion was right; the displayed bound was the mass form (D.4 corrected). |
| P05 | Resolve the three inconsistent AUF definitions and eliminate hidden settlement double counting | Adopted | IIIb §25.2, §25.4, §25.10; VII §51.2; VIII §57.3; App. D, G | D.3 renamed; one machine-readable identity per AUF. |
| P06 | Replace the airspace “status lattice” with independent state axes | Adopted | IIIb §25.2, §25.6, §25.7, §25.10 |  |
| P07 | Use marginal volume directly instead of always converting it into an “incremental density” | Adopted | IIIb §25.4, §25.6, §25.8, §25.10; App. I |  |
| P08 | Re-audit printed known answers under the plan's own short-ton/metric-tonne distinction | Adopted | IIIb §24.3; App. J, K.2 | KA-01 rev 2, KA-04 rev 3, KA-08 rev 2 and the E139 basis (K.2). |
| P09 | Restore the missing 2.9% of the proposed waste composition pack | Adopted | VI §47.4, §47.7; VII §51.2; VIII §57.2; App. E.5 | Other 2.9% added; no renormalization. |
| P10 | Preserve physical and commercial identity when material is used as ADC | Adopted | IIIa §14.3 |  |
| P11 | Overtime must not be an additive activity category | Adopted | II §13.4; IIIa §17.4, §17.5, §17.6, §17.8; IIIb §25.7; App. E.5, I, K.3 |  |
| P12 | Preserve the distinction between fixed-cost release and all other realizable savings | Adopted | I §1.3; IIIa §17.3, §17.5, §17.6; IIIc §30.3; App. I |  |
| P13 | Make a schedule witness a replayable proof of all coupled resources | Adopted | II §9.3, §13.2; IIIa §17.4, §17.5; IIIb §26.6; IV §36.3; V §44.3; App. E.5 |  |
| P14 | Interpret law packs through applicability, not a global “strictest” ordering | Adopted | IIIa §17.3, §17.8, §19.3, §19.5, §19.6, §20.5; IIIb §29.4; VII §54; App. I |  |
| P15 | Correct the refrigerant movement rule | Adopted | IIIa §22.2; App. E.5 |  |
| P16 | Make billing requirements specific to clause type | Adopted | IIIa §15.3 |  |
| P17 | Test the queue ladder over its intended decision domain | Adopted | IIIa §20.5 |  |
| P18 | Specify fleet energy infrastructure as a shared resource | Adopted | IIIa §18.3, §18.4 |  |
| P19 | Separate gas generation, gas collection, methane destruction, and saleable RNG observations | Adopted | IIIb §26.3, §26.4, §26.5, §26.6; VII §51.3; VIII §57.4; App. E.5, I |  |
| P20 | Add a reduced gas-processing and offtake network | Adopted | IIIb §26.3, §26.4, §26.5, §26.6; VII §51.3; VIII §57.4; App. E.5, I |  |
| P21 | Give leachate storage and hydraulic constraints a time-dependent state | Adopted | IIIb §27.2, §27.3, §27.4; VII §51.3; VIII §57.4; App. I |  |
| P22 | Separate financial assurance, accounting provisions, and economic liabilities | Adopted | IIIb §28.2, §28.3, §28.4; VII §51.3; VIII §57.4; App. E.5, I |  |
| P23 | Make liability-tail outcomes depend on the policy's physical state | Adopted | IIIa §18.3; IIIb §28.2, §28.4; VII §51.3; VIII §57.4; App. E.5 |  |
| P24 | Preserve an honest path through unavoidable incidents and infeasible obligations | Adopted | IIIb §29.2, §29.3, §29.4; V §42.6; VII §51.3; App. I, K.6 |  |
| P25 | Expand organics and C&D beyond static diversion edges when comparing operating technologies | Adopted, staged | VII §51.4; VIII §55.2, §56.1, §57.6; IX intro, §59, §59.4; App. E.5 | Design, first slice and gate adopted; delivery staged by milestone (VIII §55.2). |
| P26 | Model battery/fire controls as decisions with physical consequences | Adopted, staged | VII §51.4; VIII §55.2, §57.6; IX intro, §59.5; App. E.5 | v1.1 base kept: fire drill and battery hazard categories; controls become decisions. |
| P27 | Complete the Canadian methane rule's applicability and policy clock | Adopted | IV §40.1, §40.2, §40.3; VII §51.3; IX intro; App. E.5 | Handled in its home section (IV §40), not Part IX. |
| P28 | Create a whole-enterprise material transformation network | Adopted, staged | VII §51.4; VIII §55.2, §57.6; IX intro, §59.6 | Design, first slice and gate adopted; delivery staged by milestone (VIII §55.2). |
| P29 | Turn measurement planning into controlled operating experiments | Adopted, staged | IIIb §25.4; VII §51.4; VIII §55.2, §57.6; IX intro, §59.7, §60.4; App. I | Design, first slice and gate adopted; delivery staged by milestone (VIII §55.2). |
| P30 | Add shared weather and disruption scenarios across subsystems | Adopted | IIIb §27.2; IV §41.2, §41.4; V §42.4; VII §51.2; VIII §57.3; IX intro | Handled in home sections (IV §41, V §42.4) through shock coupling by meaning (E34). |
| P31 | Optimize capacity rights and recovery commitments as a physical portfolio | Adopted, staged | VII §51.4; VIII §55.2, §56.1, §57.6; IX intro, §59, §59.8, §60.4; App. I | Design, first slice and gate adopted; delivery staged by milestone (VIII §55.2). |

### L.5 Architecture, evidence, data and dependencies (A01–A25)

| ID | Review recommendation | Disposition | Where in v1.2 | Note |
|---|---|---|---|---|
| A01 | Repair the exact-unit contract before making it a foundational invariant | Adopted | II §9.2, §9.3, §9.6, §9.7; VII §51.1; VIII §57.2; App. I | v1.1's §47 gas-yield conversion was right; the §9 transcription error is fixed. |
| A02 | Make the i128 wire format lossless across CLI, MCP, JSON, and reports | Adopted | II §9.3; V §44.3, §44.6; VII §51.3; VIII §57.2 |  |
| A03 | Fix the False serialization sketch: it currently emits null | Adopted | II §12.3, §12.5; V §44.4; VII §51.1; VIII §57.2 |  |
| A04 | Separate set intersection from statistical evidence fusion | Adopted | II §8.3, §8.6; IV §37.3; VIII §57.2; App. D, I |  |
| A05 | Define uncertainty ancestry at the observation-event level | Adopted | II §8.3, §8.4, §8.6; IV §37.3; App. I |  |
| A06 | Split epistemic status into orthogonal dimensions and repair missing-data inference | Adopted | II §8.3, §8.4, §8.6; VIII §57.2; App. I |  |
| A07 | Freeze forecasts without freezing erroneous ground truth forever | Adopted | II §11.2, §11.3; App. I |  |
| A08 | State exactly what a local time witness proves | Adopted | II §11.3, §11.4; VII §54; App. I |  |
| A09 | Distinguish request identity, payload identity, and admission state | Adopted | II §13.2, §13.3, §13.5; VII §51.1; VIII §57.2 |  |
| A10 | Expand atomic admission into a crash-consistency protocol | Adopted | II §13.2, §13.4, §13.5; VII §51.1; App. I | v1.1 base kept: atomic joint admission; crash-consistency protocol added. |
| A11 | Version canonical semantics, not just bytes | Adopted | II §13.2 |  |
| A12 | Resolve tolerance replay versus identical-digest replay | Adopted | II §13.2, §13.4 |  |
| A13 | Prove population completeness in addition to Merkle inclusion | Adopted | II §13.2, §13.3, §13.4, §13.5; VII §51.1; VIII §57.2; App. I |  |
| A14 | Separate the small offline verifier from the full test runner and its authority | Adopted | II §13.5; VII §50.2, §51.1; VIII §57.2 |  |
| A15 | Add a concrete retention, rebuild, and privacy contract for append-only storage | Adopted | II §13.2, §13.4; VI §48.3; VII §51.1; VIII §57.2; App. I | v1.1 base kept: consent and retention as admission prerequisites; lifecycle contract added. |
| A16 | Do not let candidate geometry certify its own identity match | Adopted | IV §36.3, §36.4, §36.5, §36.6; VII §51.2; VIII §57.2; App. I |  |
| A17 | Replace the single licensing ladder with dataset-version-use rights | Adopted | II §10.3; IIIa §17.9; IV §36.3, §36.4, §36.5, §36.6; VI §48.2; VII §51.2, §53.2, §54; VIII §57.2; App. F, J | App. F.1 rewritten; ODbL is not a noncommercial restriction. |
| A18 | Detect semantic source drift, and keep transport failure separate from absence | Adopted | IV §36.3, §36.4, §36.5, §36.6; VI §48.2; VII §51.2; VIII §57.2; App. I |  |
| A19 | Specify a routing algorithm that actually supports time and vehicle constraints | Adopted | II §10.3, §10.6; VII §51.3; VIII §57.4 |  |
| A20 | Make twin and remote-estimation gates resistant to trivial interval inflation | Adopted | IV §36.6, §38.3; VII §51.3 |  |
| A21 | Make the dependency ledger a tested matrix, not a list of project names | Adopted | VI §45.2, §45.3; VII §51.1; VIII §57.2 | Qualification matrix with the six commit pins (§L.6). |
| A22 | Make a material pack plus sidecar one inseparable semantic artifact | Adopted | II §8.6; VI §47.3, §47.6, §47.7; VII §51.2; VIII §57.2; App. I |  |
| A23 | State the memory-safety and release policy as an executable boundary | Adopted | II §13.5; VI §45.2, §45.3; VII §51.1, §53.2; VIII §57.2 | `forbid(unsafe_code)` in fwaste crates; dependency unsafe audited; dsr releases, no GitHub Actions. |
| A24 | Add incremental evidence-to-decision invalidation as a flagship capability | Adopted | VII §51.3; VIII §56.1, §57.6; IX intro, §60.1, §60.4; App. I | Flagship capability, ADR-IMPACT-01, GATE-IMPACT-01. |
| A25 | Add executable counterexamples and boundary certificates to the development workflow | Adopted | VII §51.2; VIII §57.2; IX intro, §60.2, §60.4; App. I | Conformance packs; GATE-CONF-01 (exit M1.5). |

### L.6 Commit pins, source registers and framing text

| Item | Disposition | Where in v1.2 | Note |
|---|---|---|---|
| Commit pins: asupersync 1b6db0c1, frankensim c07a095d, frankensqlite 96f1fd15, franken_mining 692983af, franken_aggregates 654ccc4a, franken_accounting 9ea10a6a | Adopted | VI §45.2 (ADR-SUB-06 qualification matrix), §45.3 (GATE-SUB-QUAL-01); App. H.6 | Recorded as source-level reads with no builds; every row is re-qualified at M0 |
| Direct observations (asupersync unsafe policy; `LawParameter` has no uncertainty field; fsqlite 0.7 vs 0.6.2; FA journal isolation; dsr, never GitHub Actions) | Adopted | VI §45.2 (ADR-SUB-07), §47 (A22 sidecar); VII §50.2 | The FA process-isolation choice is kept |
| Economics source register E-S1..E-S12 | Adopted | App. E.5 | Cited, re-verified into `sources.toml` at M0 |
| Physical source register P-S01..P-S13 | Adopted | App. E.5 | As above |
| Suggested replacement language for the central design | Adopted | I §1.4; V §42.5 (ADR-GYM-09), §42.6 | Exploit tests fail on omitted consequences, forbidden information or infeasible actions |
| Recommended revision and implementation sequence | Adopted | VIII §55.2 (M0 v1.2 foundations; WP-18 in parallel; gym opens on certified task families) | |

### L.7 Counts

| Disposition | IDs | Count |
|---|---|---|
| Adopted | all R, E, P and A rows not listed below | 97 |
| Adopted, staged | E37, E38, E39, P25, P26, P28, P29, P31, X01, X02, X03, X04, X05, X06, X07, X08, X09, X10, X11, X12 | 20 |
| Partial | R03 | 1 |
| Not adopted | — | 0 |
| v1.1 base kept (subset of the above) | A01, A10, A15, E11, E12, E22, E33, P01, P04, P26, R08, X07 | 12 |
