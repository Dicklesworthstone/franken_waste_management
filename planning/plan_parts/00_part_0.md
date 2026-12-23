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
