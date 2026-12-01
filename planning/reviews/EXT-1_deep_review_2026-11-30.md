# FrankenWaste: deep technical review and proposed revisions

**Review date:** November 30, 2026. **Reviewed document:** `COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md`, version 1.0, 7,615 lines and approximately 79,000 words.

## Contents

- [Executive assessment](#executive-assessment)
- [Priority revision map](#priority-revision-map)
- [Cross-cutting revisions R01–R11](#cross-cutting-revisions-to-the-program-and-plan)
- [Proposed additions X01–X12](#proposed-additions-that-increase-the-ambition)
- [Implementation sequence](#recommended-revision-and-implementation-sequence)
- [Economics, accounting, and agent evaluation: E01–E39](#detailed-review-economics-accounting-and-agent-evaluation)
- [Physical operations: P01–P31](#detailed-review-physical-operations)
- [Architecture, evidence, data, and dependencies: A01–A25](#detailed-review-architecture-evidence-data-and-dependencies)
- [Commit-pinned repository evidence](#commit-pinned-repository-evidence)

The 95 numbered domain findings include related issues viewed from different system boundaries; they are not presented as 95 unrelated bugs. R01–R11 address the program as a whole, and X01–X12 describe additional capabilities. Each detailed finding states the relevant plan location, diagnosis, proposed change, and a way to establish that the change works.

## Executive assessment

The central opportunity is compelling: connect the physical movement and transformation of waste to contracts, scarce disposal capacity, long-lived obligations, cash flows, and agent decisions in one executable system. The plan already understands several difficult problems unusually well: collection costs are discontinuous; airspace is an economic stock; reported capacity is not an engineering fact; methods can disagree; uncertainty has shared causes; company accounts require consolidation; and a short-horizon simulator can reward the destruction of long-horizon value.

The next revision should preserve that ambition and strengthen the mathematical contracts beneath it. The most consequential weaknesses are not missing feature lists. They are places where a label, interval, typed flag, test fixture, or terminal mark is asked to establish more than it actually establishes. Several printed known answers are wrong or underspecified. Several tests would enforce an incorrect economic result. Some critical interfaces are described in prose but do not yet have executable semantics.

I would make five changes the center of version 1.1:

1. **Define one coherent economic objective.** Choose the valuation date, cash-flow convention, decision information set, continuation policy, and treatment of financing. Value the joint continuation state, then explain its components. Separate local scarcity derivatives from finite contract values and total asset values.
2. **Give uncertainty operations explicit logical meanings.** A certified enclosure, a confidence interval, an alternative model, and a plausible scenario are different objects. Intersect only jointly valid restrictions. Preserve alternative hypotheses and shared evidence lineage.
3. **Repair physical and numerical semantics before freezing the fixtures.** The mass unit, airspace definitions, open-system balances, state transitions, and serialization format must agree across every section, adapter, and known answer.
4. **Make evidence of usefulness distinct from evidence of conformance.** A deterministic run, a verified signature, and a passed arithmetic fixture do not establish that a policy predicts real operations or produces a causal dollar of improvement.
5. **Make the platform better at discovering valuable actions.** Build measurement planning, reverse stress testing, material reuse, regional resilience, and coordinated operational experiments on top of the corrected core.

This review proposes corrections and additions. It does not change the source plan or repositories.

## How to interpret the findings

The detailed reviews distinguish four kinds of findings:

| Kind | Meaning | Required response |
|---|---|---|
| Demonstrated error | Arithmetic, type behavior, a factual statement, or two normative requirements conflict | Correct the specification and affected fixtures |
| Missing contract | Two competent implementations could follow the text and produce materially different behavior | Add the missing semantics, ownership, and adversarial example |
| Unproven hypothesis | An ambitious method might work, but its stated test does not establish the intended claim | Retain the method and improve the discriminating test |
| Extension | A proposed capability increases usefulness or creates a new source of value | Add a decision journey, minimal executable slice, and measurable success criterion |

Severity reflects the consequence if the issue reaches implementation, not an assertion that unimplemented code already contains a production bug. Source and manifest inspection was performed on the referenced repositories at recorded commits. Dependencies were not built. The attachment summarizes `MOR_CASE.md`, `MOR_CLAIMS.jsonl`, research memos, and TX/CA benchmark runs without supplying their complete bytes or scripts; their reported numerical results therefore remain claims of the supplied plan, rather than independently reproduced benchmarks in this review.

All section numbers, ADRs, KAs, and gates below refer to the supplied plan unless explicitly identified as review sections. Primary-source links support external factual corrections. Mathematical counterexamples and proposed design changes are reasoned from the plan's own definitions.

## Priority revision map

| Priority | Revision | Why it comes first | Principal locations |
|---|---|---|---|
| P0 | Time-consistent cash and joint continuation value | Otherwise the gym can rank the wrong policy while every ledger balances | §§1.4, 25.5, 34, 42.5; D.15 |
| P0 | Separate local duals, finite opportunity costs, and terminal values | A one-cubic-yard derivative does not price a million-cubic-yard commitment | §25; D.5–D.6; KA-58/86 |
| P0 | Type uncertainty semantics and evidence dependence | Automatic intersections can create unjustified certainty | §§8, 37; D.8 |
| P0 | Correct units and AUF definitions | The main special-waste example and material balances otherwise embed incompatible dimensions | §§9, 25; D.1/D.3/D.4; K |
| P0 | Repair serialized invariants and occurrence identity | Compile-time labels and hashes do not by themselves protect the wire protocol or exactly-once effects | §§12–13, 43–45 |
| P0 | Separate cash, accounting provisions, assurance amounts, and restricted assets | These quantities affect decisions differently and can be counted twice | §§28, 33, 49; KA-71/72 |
| P1 | Complete stateful gas/water/quality coupling, recovery admission, and route-response contracts | Otherwise important interventions and incident responses remain underspecified despite existing coupled fixtures and action-conditioned hazards | §§14–29, 42 |
| P1 | Repair foil, mark, holdout, and ranking gates | A correct result can currently fail, while a selectively reported weak result can pass | §§39, 42, 50–51 |
| P1 | Treat evidence acquisition and usefulness as first-class workflows | A large public twin and a synthetic gym do not automatically produce operator value | §§6, 32, 37, 41 |
| P1 | Version accounting, obligations, and data rights precisely | Several current summaries omit applicable distinctions or contain outdated claims | §§29, 36, 40, 49; F |
| P1 | Reconcile milestone dates, budgets, and semantic dependencies | The written delivery contract currently has contradictory exit timing and totals | §§51–57 |
| P2 | Add ambitious capabilities on the corrected core | This converts correctness work into a stronger product rather than a larger compliance framework | New journeys proposed below |

## Cross-cutting revisions to the program and plan

### R01. Make the supplied evidence reproducible, with a clear verification level

**Locations:** §§0.2–0.4; Appendices C and J; every C014–C025-dependent gate.

The plan deserves credit for explicitly labeling illustrative economics and biased joined samples. Its evidence packaging nevertheless prevents an external reviewer from checking many claims independently. Appendix J explicitly truncates the underlying evidence rows. A label such as `VERIFIED` can currently mean that an earlier reviewer agreed with a statement, that a script ran, that arithmetic was checked, or that source bytes were inspected. Those are different accomplishments.

**Revision:** provide a review bundle containing the source plan, complete evidence and claim ledgers, exact benchmark inputs where redistribution permits, retrieval metadata, parser versions, join/adjudication records, commands, environment manifests, expected outputs, and hashes. Where source bytes cannot be shared, provide their hashes and lawful acquisition instructions; do not invent a public reproduction path. Add a verification-level field distinguishing source inspected, arithmetic reproduced, benchmark rerun, independently adjudicated, and prospectively validated. Keep the original evidence cut and the later correction history.

**Why:** agreement with a TX ratio cannot establish the join selection, vintage handling, or density conversion that produced it. Independent reproduction is especially valuable here because the plan's core thesis depends on those choices.

**Acceptance:** a fresh reviewer can reproduce the TX/CA summary statistics from the documented inputs without reconstructing an undocumented local filesystem. A deliberate parser or vintage change produces a recorded difference, not a silently updated benchmark.

### R02. Replace ambiguous state coverage with a falsifiable state-sufficiency contract

**Locations:** BET-1; §§8, 13–14, 35, 42–43.

BET-1 says three durable state families plus claims can carry every decision, and is falsified only by a quantity that cannot be represented as a claim. Almost anything can be encoded in a sufficiently general claim, so this is not a useful test of the architecture.

**Revision:** for each decision family, declare its authoritative operational state, observed claims, hidden state, sufficient history, transition law, resource reservations, and continuation-state projection. Keep mass custody, airspace, and service measures as central ledgers, while explicitly naming fleet, contracts, obligations, construction, cash/credit, and permit pipeline state. A claim is evidence about state; it should not become an untyped replacement for the state machine.

**Why:** two histories with the same aggregate mass, airspace, and service totals can have different future value because one has an expiring contract, a failing truck, or an unfunded cell under construction. A correct simulator must preserve that distinction.

**Acceptance:** construct paired histories that agree on current summary totals and differ in one economically relevant commitment. The continuation model must either distinguish them or declare its state projection insufficient. Add refinement maps between detailed and coarse seasons.

### R03. Generate the normative plan from one registry, while preserving explanatory prose

**Locations:** §0.3; §§44, 50–57; Appendices A, D, H, I, K.

The document repeats gate predicates, milestone dates, units, refusal identifiers, and known-answer values in many places. Precedence rules help a human arbitrate a disagreement, but they do not stop implementing agents from following different copies.

**Revision:** implement and extend Appendix H's existing registry-generation commitment to one machine-readable definition of each gate, fixture revision, refusal, interface, milestone commitment, and dependency. Generate all normative registries and summary tables from it. Keep detailed rationale in prose linked to the canonical object. A removed fixture stays historical, but the executable selector resolves to one explicitly active revision.

**Acceptance:** plan validation reports undefined references, multiple active revisions, incompatible duplicate formulas, wrong gate dates, and declared gates whose prerequisites arrive later. This is a small specification compiler with direct product value, not a separate bureaucracy.

### R04. Correct the budget and distinguish milestone exits from later review dates

**Locations:** §§51.1–51.2, 55.2–55.3, 56.1, 57.

The work-package rows sum to **107 staff-weeks**. The stated milestone subtotals sum to **123**: 23 + 45 + 35 + 14 + 6. The missing 16 staff-weeks may represent contingency or unallocated integration work, but the document does not say so.

M0 is also said to require every gate in §51.1, which includes a chooser scheduled at M0 + 6 weeks. M1 is said to require every gate in §51.2, which includes an operator-data gate scheduled at M1 + 8 weeks. A future review date cannot simultaneously be a prerequisite for closing the milestone from which it is measured. Other apparent date differences can be legitimate staging: MVC-1 can be mirrored at M1 before its M2 state adapters, and remote-sensing pilots can be validated before the M3 product shipment. Label those states explicitly rather than treating every use of "ships" as decision-ready functionality.

**Revision:** separate `exit_gate`, `post_exit_review`, `standing_monitor`, and `optional_capability_gate`. Reconcile staff-weeks into an explicit resource-loaded schedule, including integration and review reserve. Define whether a month means calendar elapsed time or labor effort. With 68 nominal staff-weeks stated through M1 and roughly 26 calendar weeks available, the plan needs approximately 2.6 effective lanes before allowing for blocking dependencies; this is a staffing implication, not proof the date is impossible.

**Acceptance:** the generated schedule has no milestone that depends on its own future offset. Every work-package week is allocated once. Independent parsing found **116 bead rows, no missing explicitly listed bead dependency, and no explicit dependency cycle**; the required fix is therefore temporal and semantic completeness, not an invented graph-cycle problem.

### R05. Unify wedge choice and fallback around preserved economic decisions

**Locations:** §6.3; §§52.1–52.2; Appendix A.1.

The M0 + 6-week chooser considers integrated versus collection-first, while the M1 split kill chooses landfill-first. The hypothesis register also records an earlier rejection of collection-first. These are reconcilable only if the circumstances and superseding decision are made explicit. Counting open seams alone can favor the easiest fragment even if it removes the integrated decision that makes the product valuable.

**Revision:** evaluate the three architectures against a common small set of business decisions: a marginal stop that changes dump trips; a special-waste commitment that crosses an airspace constraint; internalization competing with third-party demand; and revenue assurance that changes actual collections. Give each a required executable path and uncertainty contract. A simplified boundary may replace a subsystem, but it must preserve the consequences relevant to those decisions.

**Acceptance:** each candidate preserves the reference decision within a declared error budget for every capability it retains and advertises. A candidate that seals an omitted control must explicitly disable the corresponding unsupported task, rather than claim equivalent integrated functionality. Choose on evidence of decision fidelity, implementation cost, and operator usefulness. Record which earlier verdict the chooser supersedes.

### R06. Move operator-data feasibility forward, and model real joins honestly

**Locations:** §§6.3, 14, 15, 32; BD-064/135/136.

The existing data kill is sensible, but waiting until eight weeks after M1 to discover whether the joins exist is too late for the commercial wedge. A schema-only export is also insufficient to prove that a useful ticket → route → invoice → cell join can be made. A load may combine many accounts, an invoice may cover many lifts, and a ticket may be allocated across placement records.

**Revision:** make an early data-feasibility study a parallel development work package. Obtain consented, minimized sample records with the identifier structure, timestamps, corrections, and join multiplicities needed to characterize the problem. Support one-to-many and many-to-many relations with uncertainty and unmatched residuals; do not manufacture a per-account mass allocation because a customer identifier exists. Keep file drops and read-only operation.

**Acceptance:** report coverage at each join, ambiguity, missingness, reconciliation residuals, and which decisions remain supportable. Success is a decision-specific data contract and a first useful result. A fully linked universal row is not the only acceptable outcome.

### R07. Price information by avoided decision loss

**Locations:** §37.3; D.18; `ProcurementTask`; `fwaste ask`.

The stated procurement score, affected tons × probability of ranking reversal ÷ cost, is a useful screening heuristic. It is not economic value of information. It omits the size of the consequence, signal accuracy, delay, whether the user can still act, and what happens while waiting. A high-volume ranking reversal can be economically irrelevant; a low-volume acceptance decision can create a large liability.

**Revision:** retain that score under a descriptive heuristic name. For decisions with an explicit probabilistic model, compute net expected value of sample information:

\[
\operatorname{NetEVSI}(m)=
\max_{\pi\in\Pi_m^{\mathrm{NA}}}\mathbb{E}[U_0(\pi)]
-\max_{\pi\in\Pi_0^{\mathrm{NA}}}\mathbb{E}[U_0(\pi)]-C_0(m).
\]

All utilities and measurement costs use the same valuation date; U excludes the acquisition cost subtracted separately. The superscript NA requires nonanticipative policies: actions may depend only on observations released by their action time. The measurement policy set includes actions during the delay and the options that remain when the observation arrives. If evaluated by conditioning on the eventual signal, only post-signal continuation actions may be optimized inside that conditional calculation; the waiting-period policy must be chosen before the signal. This prevents retrospective selection of an advantageous waiting action using information not yet available. Where probabilities are unidentified, return robust regret reduction or a value interval, not a fabricated expectation. For measurement portfolios, evaluate joint information and shared latents; individual EVSIs generally cannot be added.

**Acceptance:** a nearly free but uninformative observation loses to a costly useful one when its expected loss reduction warrants the cost; a delayed survey loses when the relevant choice expires; two measurements of the same latent do not receive duplicate value credit.

### R08. Separate invalid actions, unavoidable incidents, and recovery policies

**Locations:** §§19, 29, 42.5, 43; incident drills.

Hard admissibility constraints are appropriate for knowingly infeasible actions. ADR-OBL-02 already conditions incident hazards on physical state and maintenance and assigns corrective cash and obligations; preserve that protection. The remaining gap is recovery-state admission and the distinction between exogenous shocks and action-conditioned exposure. Hard guards cannot eliminate every future failure caused by weather, equipment failures, or already inherited noncompliance. Otherwise an agent may be unable to take a corrective action precisely when the simulator needs to evaluate recovery.

**Revision:** distinguish prohibited actions, action-conditioned hazards, externally imposed incidents, detected state violations, and mandated recovery transitions. An emergency state has its own feasible recovery set and deadlines. A policy is accountable for its preventive and corrective choices. Pair primitive exogenous innovations across comparisons, while allowing the resulting incident to differ when the policy changes exposure or susceptibility. Make the residual risk treatment explicit in the objective profile.

**Acceptance:** a storm that disables a site does not prevent the agent from routing to a permitted backup; an earlier maintenance choice changes failure susceptibility; refusing all remediation is worse than the best feasible recovery. Deliberately breaching a known permit constraint remains inadmissible.

### R09. Replace vague fail-closed defaults with capability-specific degraded behavior

**Locations:** §§52–54 and the OPEN register.

Some fallbacks are useful, but several are not demonstrably conservative. `30 years; strictest pack` cannot safely stand in for an unknown care duration. A per-cubic-yard rule does not automatically become more reliable when the properly modeled shadow-price interval is wide. An Airspace/Cell mark failure can also affect the proposed fallback that continues scoring Cell decisions.

**Revision:** map every fallback to the assumptions and outputs it preserves. Unknown applicability, missing evidence, numerical failure, unavailable dependencies, and insufficient statistical power need different responses. The system should still return supported actions, scenario-contingent choices, procurement plans, and partial-order comparisons where possible. Declare unsupported outputs precisely.

**Acceptance:** propagate the failed assumption through a dependency graph and demonstrate that affected claims are withdrawn while independently supported claims remain available. Every fallback has a positive useful task as well as a refusal test.

### R10. Keep archival urgency, correct the certainty of the deadline story

**Locations:** §§0.4, 48, 55; PM-2.

EPA states that the current LMOP information-collection approval expires on December 31, 2026. That supports immediate archival work, but does not by itself establish that the public database will disappear or that an archive after that date is impossible. The separate GHGRP reporting change and rescission proposal should keep their own status and evidence. [EPA LMOP participation and ICR](https://www.epa.gov/lmop/join-landfill-methane-outreach-program); [EPA GHGRP](https://www.epa.gov/ghgreporting).

**Revision:** retain the first-week mirror priority, with independently monitored risks for collection authority, program continuation, source publication, endpoint availability, and historical revisions. Say precisely what was captured and what remains unavailable. Make failure recovery testable through restore drills and alternate authorized sources.

### R11. Measure delivered decisions as well as implementation throughput

**Locations:** §56.3; GOAL-5; ANTI-5.

KA rows per million tokens can detect process bloat, but it rewards small or easily manufactured fixtures and penalizes difficult model identification. The plan already recognizes that gates should stand for evidence; its productivity measure should reflect the same principle.

**Revision:** retain resource tracking, while making the primary progress indicators complete decision journeys, reduction in decision error on independent fixtures, coverage of important operator decisions, unresolved high-consequence assumptions, and prospective evidence of usefulness. Track the complexity and independence of a fixture, not just its existence.

**Acceptance:** splitting one arithmetic example into ten rows does not improve the primary metric. A demonstrated improvement in a difficult route/airspace interaction does. Record DSR as the delivery and verification runner, with GitHub Actions explicitly excluded.

## Proposed additions that increase the ambition

These additions build on the plan's existing DecisionCards, provenance, gym, and material database. Each should have its own executable journey, so breadth increases alongside evidence that it works.

### X01. A unified intervention workbench

An operator or agent should be able to propose a bundle such as: reduce a customer's container size, change collection frequency, move two stops, change the disposal site, and negotiate a processing clause. The workbench evaluates the full bundle through service, route, queue, recovery, airspace, gas, obligations, cash, and continuation value.

**Why it matters:** independent lever rankings systematically miss complementarities and conflicts. A route improvement may be valuable only after a disposal switch; an assurance correction can change churn and route density. The existing lift ledger prevents duplicate attribution, but does not optimize the interacting bundle.

**First slice:** two action pairs with known positive and negative interactions, including one pair where neither action is worthwhile alone. Produce the joint outcome, the violated or binding constraints, and a clearly labeled interaction attribution. Exact bookkeeping reconciliation must not be mislabeled causal attribution.

### X02. Reverse stress testing of operational and financial viability

Ask: “What is the smallest plausible combination of shocks that makes this plan fail?” Search over rainfall, disposal access, fuel cost, downtime, contamination, commodity prices, receivables, permit delay, and covenant headroom. Return a minimal failure scenario and the cheapest mitigating intervention portfolio.

**Why it matters:** fixed stress scenarios can miss narrow combinations of individually modest shocks. Waste companies connect physical bottlenecks to financial obligations across very different time scales. That structure makes reverse stress testing particularly valuable.

**First slice:** reproduce a case where neither a transfer outage nor a small working-capital shock alone breaks the plan, but their combination does. Show how a reserved disposal alternative or liquidity buffer changes the failure boundary. Keep unknown scenario probabilities explicit.

### X03. An active measurement and experiment planner

Extend the contradiction queue into a planner for surveys, composition audits, meters, tare checks, route observations, and operator experiments. It should choose what to measure, where, when, for how long, and at what resolution, subject to cost and operational constraints.

**Why it matters:** the platform's greatest value may be telling an operator which uncertainty is worth removing. A better decision can come from one well-placed measurement rather than a more elaborate model.

**First slice:** select between a survey, a scale recalibration, and a composition audit for one acceptance decision. Then add a two-measurement budget with shared information. Compare realized decision loss with a fixed measurement schedule on held-out worlds.

### X04. Regional disposal resilience and emergency service planning

Add a time-dependent network view of compliant accessible capacity, rather than reporting only years of regional airspace. Include gate throughput, opening windows, transfer queues, transport modes, path restrictions, contracts, emergency debris handling, and correlated facility outages.

**Why it matters:** a region can have decades of aggregate airspace and still experience an immediate disposal-service crisis. A geographically remote or contractually unavailable cubic yard does not resolve today's bottleneck.

**First slice:** a two-landfill, one-transfer network in which aggregate capacity is unchanged but a bridge outage disconnects a major origin. Return a shortage certificate, rerouting options, reserved emergency capacity, and restoration priorities. Keep this public resilience capability separate from any joint competitor pricing function.

### X05. Material passports and a beneficial-use optimizer

Give recovered materials and significant waste cohorts a versioned passport containing composition, moisture, contamination evidence, processing history, ownership/custody, permitted uses, quality limits, and the residual uncertainty attached to them. Evaluate material pathways into appropriate secondary products and industrial inputs.

**Why it matters:** the system can discover value that neither a landfill simulator nor a route optimizer can see. A stream may become feedstock for a neighboring facility, cover material where authorized, or an aggregate substitute after processing. Transportation, quality variability, liability, and contract allocation can make or break the opportunity.

**First slice:** a recovered-material pathway with a binding contaminant or quality limit, one alternative treatment, and a customer specification. Show the economic and physical outcome, including residual disposal. Future adapters to the user's aggregates, concrete, sitework, distributor, and accounting projects should use declared exchange contracts; this is a proposed integration, not a claim that those interfaces already exist.

### X06. Contaminant and liability propagation across the material graph

Extend the composition ledger to track selected substances and obligation-bearing properties through splits, blends, treatment, storage, recovery, discharge, and final placement. Carry measured concentration, detection limits, sampling design, and responsibility transfers separately.

**Why it matters:** custody alone does not tell the operator where a future obligation resides. A recovery process can concentrate a contaminant into a small residue even when the input concentration appears innocuous. This materially changes acceptance, treatment, sampling, insurance, and product-sale decisions.

**First slice:** a non-hazardous material flow with a trace constituent that partitions into a residue. Demonstrate elemental closure, sampling uncertainty, destination eligibility, and liability treatment without pretending to make an unsupported legal waste determination. It adds value even while hazardous operations remain a future capability.

### X07. Joint gas, water, settlement, and cover control

Extend the existing rain/cover fixture (§27.4) and capping-sequence fixture (§28.4), which already connect airspace, gas, leachate, and tail outcomes, into stateful co-optimization. Use the same landfill cohort and spatial state to evaluate cover timing, compaction, moisture, drainage, gas recovery, thermal risk, maintenance, and the timing of usable capacity. Add fidelity only when it changes a material decision, while keeping a common physical accounting boundary.

**Why it matters:** optimizing each subsystem independently can select incompatible actions. A cap that reduces infiltration can improve leachate costs while altering gas behavior, settlement, and construction access. The innovative capability is the coupled decision, not merely adding a more elaborate equation to each subsystem.

**First slice:** one cover-timing choice that trades near-term capex and infiltration reduction against gas recovery and future maintenance. Compare the joint optimum with independent subsystem recommendations and expose the coupling that changes the result.

### X08. Public-service design with an explicit municipal objective

For FL-4, let the charter select an objective appropriate to a public system: reliable service, cost recovery, affordability constraints, access, resilience, and environmental outcomes. Model fixed fees, pay-as-you-throw, cart sizes, service frequency, diversion participation, and demand response together.

**Why it matters:** maximizing the operator's cash is not a complete public-service objective. A tariff changes both revenue and behavior, which changes the denominator used to set the tariff. The current revenue-requirement calculation is useful but does not close that feedback loop.

**First slice:** compare two tariff/service designs under uncertain participation and collection-cost discontinuities. Report cost recovery, service performance, household-burden distribution, and the stated charter constraints. Do not silently convert those outcomes into an arbitrary weighted score.

### X09. A causal operator learning program

Turn Shadow into a disciplined learning workflow: define the intervention, unit of assignment, spillovers, outcome window, delayed collections, attrition, baseline, and analysis before the study. Use randomized cluster or switchback designs where appropriate. Permit other causal designs only with explicit identifying assumptions and diagnostics; otherwise retain contrast-only language.

**Why it matters:** route and territory interventions interfere with one another. Randomizing individual customers can invalidate a simple treatment-versus-control interpretation because both groups share trucks and disposal trips. The system should help design experiments that match the physical network.

**First slice:** a territory-level scheduling intervention with clustered uncertainty, service outcomes, and realized variable cash. Demonstrate that a naive customer-level comparison overstates precision, and that spillover-aware analysis recovers the designed effect in a known synthetic experiment.

### X10. A benchmark compiler for structurally different worlds

Create challenge generators that vary topology and mechanism, not only parameter values: binding axle rather than gross-weight constraints, storm-dependent queueing, correlated repair shortages, abrupt contract options, changes in material partition, and scarce disposal access. Maintain family-level held-out mechanisms and adversarial transformations.

**Why it matters:** a policy can outperform its baselines in thousands of parameter draws while exploiting a shared structural error in the simulator. Generalization requires tests that change the causal structure relevant to the action.

**First slice:** train or tune against one route and landfill family, then evaluate a different binding constraint with the same visible aggregate statistics. Report in-family performance, out-of-family performance, regret, feasibility, information budget, and compute budget separately. This could become a reusable industrial-agent benchmark across the suite.

### X11. Financial assurance and capital as an operational co-design problem

Connect cell construction, equipment replacement, closure funding, restricted cash, credit facilities, and assurance mechanisms in one capital schedule. Include draw timing, cancellations, coverage triggers, and shared constraints across sites.

**Why it matters:** a physically sound project can be infeasible because the required assurance or liquidity is unavailable at the right time. Conversely, a different construction sequence can unlock an otherwise inaccessible high-value project.

**First slice:** two cell-development schedules with equal nominal capex but different permit, assurance, and cash timing. Demonstrate a reversal in feasible value without relying on accounting presentation changes. Preserve a clean distinction among the economic liability, recognized provision, regulatory assurance amount, and assets reserved to fund it.

### X12. An explainable decision frontier

Present each important recommendation as a frontier: the price, density, route-time, capacity, quality, or risk conditions under which the preferred action changes. Identify which thresholds are supported by data and which depend on unverified assumptions. Include contingent policies and the next informative observation.

**Why it matters:** a single interval can hide the structure of a decision. A practical operator needs to know which contract term to negotiate, which measurement to obtain, or what event should trigger a revised plan.

**First slice:** the special-waste decision as a two-dimensional frontier over marginal airspace use and opportunity cost, with capacity breakpoints and admissibility predicates. Extend to a route/service frontier. Verify each displayed boundary against the full decision model rather than interpolating a visually appealing but unsupported surface.

## Recommended revision and implementation sequence

1. **Repair the executable specification.** Correct the dimensional fixtures, AUF semantics, uncertainty algebra, cash time basis, serialization, and occurrence identity. Do this before the existing known answers become immutable implementation targets.
2. **Build one coupled decision with a trustworthy oracle.** Use a small route/transfer/landfill example that exercises marginal cost, capacity, a future obligation, and a joint continuation value. Require both a correct decision and an independently checkable result.
3. **Advance public-data preservation and operator-data feasibility in parallel.** The archive is time-sensitive; the operator join problem is commercially decisive. Neither should wait for the full simulator.
4. **Validate progressively broader decisions.** Add route and queue interaction, collections and working capital, gas/water/cover coupling, and capital/assurance timing. Certify state-conditioned bridges against decision loss, not merely mass conservation.
5. **Open the gym only on certified task families.** Separate practice feedback from fresh confirmation worlds. Let legitimate refusals, acceptances, closures, and divestitures win when they are economically correct. Grow the benchmark through structural challenges.
6. **Expand the product through the new journeys.** Regional resilience, materials reuse, municipal design, and active measurement become distinctive capabilities once they inherit the corrected contracts.

The destination remains a complete waste-enterprise simulator, evidence-backed twin, and agent gym. The proposed revisions make its decisions more defensible and give it more ways to create value.

---

## Detailed review: economics, accounting, and agent evaluation

The plan already gets several unusually important things right: marginal route economics instead of average cost; typed AUF definitions; separate custody/measurement concepts; genuine schedule witnesses; accounting receipts rather than informal booking claims; named baselines; correlated expansion branches; separate public and tenant data; explicit noncancellable contracts; long liability tails; and acknowledgement that the terminal-mark thesis remains unproved. The following revisions preserve that architecture and make its central claims executable.

Priority meanings: **P0** changes the mathematical answer or permits systematic scorer exploitation; **P1** is needed before a relevant capability earns a substantive claim; **P2** is an ambition-increasing extension. Confidence refers to the diagnosis, not an assertion that the proposed implementation is uniquely best.

### A. Correct the value function before calibrating the gym

#### E01 — Put every score component at the same valuation date

**Location:** §1.4, lines 487–506; §§25.5, 42.5; Appendix D.6 and D.15, especially lines 6715–6718. **P0; definite specification defect; high confidence.**

The score is explicitly written as `Σ cash_t + V_air(p(T)) + ... − PV(LiabilityTail)`. The cash sum is undiscounted; the terminal schedule `p(t)=p_T(1+r)^−(T_w−t)` is a value as of time `t`, not necessarily time zero. Consequently cash in year 1, cash in year 20, and a continuation value at the season boundary can be added without a common date. §9 gives Money a currency and price/accounting bases but no valuation date or real-price base year.

**Revision:** require an `ObjectiveConvention` with currency, real/nominal basis, price date, valuation date, cashflow boundary, and discount curve. For a free-cash-flow convention write:

\[
S_H^\pi=\sum_{0<t\le H}D(0,t)\,FCF_t^\pi+D(0,H)V_H(X_H^\pi,B_H^\pi).
\]

Define `FCF` precisely rather than renaming an ambiguous cash sum. If all entries are already present values, encode that fact in their type and forbid discounting twice. Keep an undiscounted operational cash report separately.

**Why:** a $100 receipt at year 1 and at year 10 cannot be tied at a positive discount rate. The same trajectory scored at two truncation dates should have the same value when the continuation evaluator is exact.

**Acceptance:** moving a cashflow from the explicit horizon into continuation leaves time-zero value unchanged; nominal cashflows with a consistent nominal curve equal real cashflows with the consistent real curve; zero-rate fixtures reproduce undiscounted known answers.

#### E02 — Define enterprise value versus equity value and close the financing exploit

**Location:** §34.2 ADR-CAP-05, lines 3849–3853; §42.5; Appendix D.15. **P0; missing economically essential contract; high confidence.**

The plan says financing and distributions are cashflows, yet its terminal stock lists airspace, contracts, fleet, and liabilities without an explicit debt/cash/equity boundary. A policy can otherwise borrow immediately before the horizon, count cash proceeds, and leave repayment outside the listed marks. Issuing equity, stretching payables, or collecting deposits creates analogous ambiguity.

**Revision:** choose one coherent convention per charter. An enterprise-value score excludes debt issuance, principal repayment, equity issuance, and owner distributions from operating/project value, while modelling financing feasibility and any genuinely incremental financing costs explicitly. An equity-wealth score counts distributions minus equity contributions and adds terminal equity value, including cash, debt, restricted funds, and all other claims. Do not combine enterprise continuation with financing inflows. Add receivables, payables, deposits, inventory, tax obligations, restricted cash, guarantees, and financing commitments to the terminal-state inventory as applicable.

**Acceptance:** a frictionless loan draw/repayment creates no value; a frictionless equity contribution creates no owner profit; changing invoice or payment timing without changing economic exposure cannot manufacture gain; a deposit backed by an unperformed service obligation is not free cash. IAS 7 distinguishes operating, investing, and financing cashflows; this distinction must survive into the scorer [E-S8].

#### E03 — Replace independently added terminal marks with one joint continuation value

**Location:** §25.5 ADR-AIR-06; §25.6 `StockMark`; §42.5; Appendix D.15. **P0; structural modelling defect unless separability is proved; high confidence.**

Airspace, fleet, contracts, gas equipment, and liability tails are complementary assets and obligations. Adding independently marked components can count the same future contract margin in both the customer-book mark and the airspace mark. Conversely, closing the only landfill can destroy a contract margin that an independent churn-adjusted book mark continues to recognize. The plan correctly moves noncancellable contracts into continuation states, but splitting cancellable and noncancellable contracts does not establish additive separability.

**Revision:** define a joint `ContinuationValue(X_H, belief_H, reference_external_structure)`. The state includes all economically relevant assets, commitments, permits, operating options, and obligations. Component marks become an explanatory allocation of that joint value, with an explicit interaction residual; they are not automatically additive valuation primitives. A cheap additive approximation is allowed only with a certified error bound over its declared state support.

**Acceptance:** two otherwise identical worlds with/without replacement disposal must value the same customer book differently when its service margin depends on disposal access. Evaluate combined contract-plus-capacity value against an exact small dynamic program. Require the sum of reported component allocations plus interaction residual to equal joint value.

#### E04 — A shadow price is a derivative, not the value of the remaining stock

**Location:** §§25.5–25.7; §42.5; D.5–D.6. **P0; missing mathematical contract; high confidence.**

The plan alternates between a per-cubic-yard shadow price and the stock continuation value. Even a perfectly certified marginal λ at the current state generally cannot be multiplied by all remaining cubic yards. Marginal value changes as another path fills, a daily limit binds, an additional cell is opened, or a project threshold is crossed. A price schedule indexed only by calendar/exhaustion time does not capture those state changes.

**Revision:** distinguish `MarginalCapacityValue`, `FiniteCapacityChangeValue`, and `ContinuationStockValue`. For a differentiable one-resource slice, use the integral of marginal value across capacity; for discrete/nonconvex changes, re-solve finite changes or use certified bounds. Define the subtraction of retained liabilities and future required capex consistently.

**Acceptance:** a two-path network whose alternative exhausts partway through a capacity change must produce a piecewise value curve. `λ(K) × K` must be rejected as total stock value unless the fixture proves linearity over the entire interval. Cell-construction thresholds require finite-difference valuation rather than a local derivative.

#### E05 — Do not require economically legitimate policies to retain their rank under arbitrary ±50% values

**Location:** §42.5 ADR-GYM-01, lines 4767–4772; §42.10 GATE-GYM-MARK-01; §51 line 5920. **P0; contradictory gate and invalid sufficiency criterion; high confidence.**

The plan requires honest ranks to be stable across 0.5–1.5× each mark with Kendall τ=1, while requiring a tie fixture to reverse on either side of its correct mark. More fundamentally, honest policies should change rank when true opportunity costs cross a decision threshold. A nearly indifferent compaction or expansion choice is not a failed scorer. Conversely, a wildly wrong but dominant shared mark can preserve all ranks and pass the test.

**Revision:** certify approximation error against exact continuation on supported states. If `|Vhat−V|≤ε`, and explicit-horizon cash is exact, compare the estimated policy gap with the combined terminal error bound. Report robust rank only when the gap exceeds that bound; otherwise report economic sensitivity. Separate approximation-error perturbations from genuinely different economic-world assumptions.

**Acceptance:** clearly separated policies retain certified rank; near-tie policies correctly become undecided or reverse under changed economics; biased marks that preserve rankings but violate value error bounds fail. Retain the existing tie fixture as a positive test of sensitivity, not an exception to universal τ=1.

#### E06 — Anti-exploit labels must not prohibit correct refusal, exit, or liquidation

**Location:** §5 ANTI-1; §42.6 baseline slate, especially lines 4793–4794; §42.10; K.3 PX-24/30/37. **P0; definite logical overreach; high confidence.**

The blanket requirement for zero promotion of `AcceptAll`, `RefuseAllSpecialWaste`, myopic EBITDA, and liquidation foils can reject the optimum. If every special-waste load has negative incremental value, refusing all is optimal. With slack resources and all loads profitable, accepting all is optimal. Responsible closure and asset disposal can dominate continued loss-making operations after funding every tail. A policy name does not prove an exploit.

**Revision:** attach exploit expectations to explicitly qualified fixtures. The condition is that no policy wins *by omitting an economic consequence or violating an obligation*. Compare behavior and value with the oracle, not names. Allow ties with a simple baseline where the simple baseline is optimal. Include optimal exit as an affirmative capability.

**Acceptance:** one fixture where refuse-all is correctly best; one where accept-all is correctly best; one where funded closure beats continuation; one where hidden-liability abandonment loses. Renaming an identical policy must not change promotion. Existing matched controls should prove these distinctions.

#### E07 — Seal external assumptions without freezing away the value of legitimate investments

**Location:** §25.5 λ_T reference structure, REF-407; §§34.2, 42.4. **P0/P1; ambiguous boundary; high confidence.**

Computing the terminal mark on a sealed reference structure is useful for excluding manipulation of rival prices, but the phrase “never an agent-altered one” also covers a new transfer station, a purchased lawful haul contract, a constructed cell, or an RNG plant. If the mark ignores those changes, a short-horizon agent is systematically penalized for investing and rewarded for letting an unmarked asset deteriorate.

**Revision:** freeze external rules, reference competitive conduct, and uncertain-world parameters, while valuing actual endogenous own assets and obligations. Use `ReferenceExternalEnvironment` and `EndogenousEnterpriseState` as distinct inputs. Any deliberate exclusion of market-power effects should have a stated counterfactual valuation rule, not suppress physical investments.

**Acceptance:** completing an admissible transfer investment before the horizon changes continuation value by its future cost savings; changing a rival's strategic markup alone produces no forbidden synergy; project rankings are stable when completion falls just before versus just after the horizon.

#### E08 — Expand the Bellman oracle beyond double-counting one scalar resource

**Location:** §42.6 PX-WST-40; §42.10; K.4. **P1; insufficient test scope, not a missing oracle; high confidence.**

The existing two-period flow-versus-stock oracle is valuable but too narrow to validate the proposed company objective. It will not detect contract/airspace interaction, financing artifacts, learning value, endogenous investment, or the difference between clairvoyant recourse and an admissible policy.

**Revision:** make a family of exact small problems with two cells, two customer types, debt/cash, a stochastic observation, and one irreversible investment. Enumerate feasible observation-conditioned policies, not merely state-conditioned actions. Score at several horizon cuts. Use these problems as the mathematical contract for every season bridge.

**Acceptance:** exact equality or certified numerical error against each oracle, including a case where perfect-information value is strictly above attainable policy value. This is more informative than adding many further decorative known-answer rows.

### B. Repair the optimization and decision contracts

#### E09 — Use a vector of resource prices; simultaneous constraints are normal

**Location:** §25.5 `BindingRegime`, D.5, §30.3 ADR-MKT-05. **P1; missing general formulation; high confidence.**

`Contemporaneous`, `Lifetime`, and `Slack` are useful explanatory labels, but a daily tonnage cap, lifetime airspace cap, leachate-treatment limit, and equipment/time constraint can bind simultaneously. A tonnage dual has dollars/ton; a gate-hour dual has dollars/hour; neither becomes dollars/cy merely because it is called a λ regime. The displayed D.5 LP has no time index or owner-revenue terms even though the advertised engine is multi-period and serves merchant, integrated, and public owners.

**Revision:** define a time-expanded optimization contract with objective/owner perspective, demand/admission decisions, physical coefficients, temporal availability, revenue and disposal alternatives, and a typed `ShadowPriceVector`. A finite quote consumes several resources and may need a full re-solve. Label active constraints as a set. Use LP certificates for the convex subproblem and schedule/integer witnesses for indivisibilities; do not imply a network LP proves global optimality of the enterprise policy.

**Acceptance:** a case with both daily tons and lifetime volume binding must charge each incremental resource once, with correct units. Merchant acceptance and public cost-minimization need distinct objectives even when they share the same feasible network.

#### E10 — Fix the dual sign and certify kinks with one-sided sensitivities

**Location:** D.5, lines 6668 onward; §25.10 GATE-AIR-06. **P1; mathematical ambiguity likely to cause implementation bugs; high confidence.**

For minimum cost `v(K)` with capacity `Ax≤K`, a nonnegative scarcity multiplier satisfies `dv/dK=−λ` where differentiable. Increasing capacity decreases cost. The plan asks a ±1 cy perturbation to agree with “the dual” without a signed convention, and wants both sides to agree even when a marginal alternative switches. At a kink the two directional slopes can legitimately differ; one arbitrary solver dual is not both slopes.

**Revision:** specify the Lagrangian sign, quantity scaling, directional derivative/subgradient convention, perturbation support, and tolerance. Report the set of optimal dual values where relevant, together with plus/minus finite-change values. For exact rational verification, state how a floating solver result is rationally certified; otherwise scale tolerances instead of requiring an unexplained exact zero gap.

**Acceptance:** test slack capacity, binding capacity, degeneracy, a breakpoint inside ±1 cy, and a capacity perturbation that changes feasibility. Boyd–Vandenberghe's sensitivity inequality has the required negative sign [E-S9].

#### E11 — Frozen-world uncertainty must not become a rectangular adversary accidentally

**Location:** §§25.5, 34.2, 39.2, 42.4; K.2 KA-87. **P1; missing stochastic-control semantics; high confidence.**

The plan correctly correlates expansion approvals, but correlated scenario sums alone do not specify how a policy observes and updates uncertainty. A regulator's unknown stance, material composition, or gas-decay parameter may be drawn once for the world. Re-optimizing independently over a worst-case interval every period can let nature change that fixed latent after every action, creating physically impossible paths. Solving each scenario separately can instead give the policy foresight.

**Revision:** define world-level latent variables, exogenous time shocks, an observation operator, policy memory/beliefs, and nonanticipativity. State whether a robust objective is ex-ante over fixed world models, dynamically rectangular, or another declared ambiguity model. Preserve joint dependence, not just marginal intervals. Introduce a `DecisionRule` object whose actions are functions of observable histories.

**Acceptance:** indistinguishable histories force identical actions; a fixed latent cannot switch merely because a different action was taken; permit correlations persist across time and sites. Robust-MDP literature makes clear that rectangular and coupled uncertainty imply different policy/value problems [E-S10].

#### E12 — Give `Indeterminate` a decision-theoretic escape hatch

**Location:** §§1.3, 35.2, 41.2, 44.3; REF-441; §26 already uses minimax regret. **P1; internal conceptual inconsistency; high confidence.**

The plan promises action under uncertainty but generally forbids any single action if the action ordering flips over the set. Yet it already selects an RNG plant by minimax regret in KA-11. Uniform dominance is only one criterion. A deadline-bound decision may require choosing a policy even though neither action dominates every possible world.

**Revision:** distinguish `UniformlyDominant`, `Minimax`, `MinimaxRegret`, `BayesOptimal` under a declared probability model, `ContingentPolicy`, and `DeferredForEvidence`. Only the first is a robust factual order. A criterion-conditioned recommendation may select one action while displaying residual ambiguity and regret bounds. Preserve the no-false-precision rule rather than equating all choice with false precision.

**Acceptance:** a two-world payoff matrix with no dominant action returns the known minimax-regret choice when the charter selects that criterion; it remains `Indeterminate` as a dominance claim. The robust-accept counteroffer is a special case, not the only useful result.

#### E13 — Value information as a policy, including cost and lost opportunity during delay

**Location:** §35.2; §37 procurement ranking around line 4251; D.18, lines 6726–6728; KA-82. **P1; formula incomplete; high confidence.**

The plan's VOI expression includes a future signal and mentions discounting, but does not explicitly subtract acquisition cost or compare against the best feasible policy during the waiting period. Waiting three years can itself lose a contract, allow a permit deadline to pass, or consume scarce capacity. The procurement score `tons × P(rank flips) / cost` is a useful heuristic but is not monetary VOI, and `P(rank flips)` needs a probability model that some QuantitySets do not provide.

**Revision:** separate expected sample information, net information value, and heuristic procurement priority. Evaluate `best policy with measurement and delay − best policy without it − measurement cost`, with both policies allowed interim actions. For probability-free sets, provide worst-case regret reduction or bounds rather than inventing probabilities. Let measurements be staged and stopped when their decision value is exhausted.

**Acceptance:** information that arrives after an irreversible deadline has zero or negative net decision value; a cheap noisy measurement can beat a perfect delayed one; the heuristic never serializes as dollar VOI.

#### E14 — Make season bridges conditional on the state that creates route discontinuities

**Location:** §42.3, lines 4719–4721; §1.2 W5; §30.3 pricing. **P1; major internal modelling tension; high confidence.**

The plan's central route insight is that economics change discontinuously when a truck/driver/day or dump trip can be removed. Passing collection into the Airspace season through a fitted cost-per-ton bridge can erase precisely those effects. Conservation does not certify economic equivalence: two policies can move the same tons and have different routes, queues, overtime, spare needs, and service failures.

**Revision:** define a state-conditioned bridge over stop density/topology, service mix, time windows, fleet condition, crew availability, disposal distance/capacity, and arrival shape. Prefer feasible policy-response surfaces or lower/upper cost envelopes with integer transition boundaries. Trigger full route-day resimulation when an action leaves support or approaches a discontinuity. Record an economic error bound alongside conservation.

**Acceptance:** equal-tonnage policies with scattered versus concentrated churn, different disposal trips, and correlated outages must retain their full-event ranking or become explicitly uncertified. Extrapolation outside training support must not silently reuse a cost/ton number.

#### E15 — Landfill exhaustion is not an absorbing end for an integrated waste company

**Location:** §42.3 Airspace season; §42.9 `AbsorbingEnd`; §1.1 full enterprise. **P1; missing lifecycle boundary; high confidence.**

Collection, transfer, recycling, and customer contracts can continue after an owned landfill closes by using other disposal. Conversely, cells can be replaced and new assets acquired. An enterprise with reinvestment opportunities need not ever reach the absorbing end invoked to produce mark-free long-season values.

**Revision:** define absorbing endpoints separately for a cell, site, legal entity, and portfolio. A full-enterprise terminal condition needs either explicit wind-down with all remaining obligations and sale values, or a validated stationary/continuing policy evaluator. Closed-site gas and water obligations persist independently of the operating portfolio.

**Acceptance:** a profitable collection-only continuation after landfill closure survives; forcing that enterprise to disappear at landfill exhaustion fails. A site closure can be absorbing for placements without being absorbing for its liability or gas states.

#### E16 — Separate exact reconciliation from causal attribution of interacting improvements

**Location:** §35.2 “one lift has one owner”; §42.8 `ScoreDecomposition`; J1 policy diff. **P1; semantic overclaim; high confidence.**

One owner per lift prevents duplicate entries but does not identify which decision caused a joint gain. If pricing-induced clustered churn and a route redesign each save $0 alone but save $200k together, allocating all $200k to one owner is a convention. An event-family decomposition can sum exactly to the score while saying nothing unique about causal attribution to decisions.

**Revision:** keep total paired-policy effect as the authoritative gain. Distinguish accounting reconciliation, event lineage, and causal attribution. Record joint-decision interaction terms and an explicit allocation convention—fixed-order marginal, Shapley estimate with uncertainty, or agreed ownership—without presenting the allocation as uniquely identified causal truth.

**Acceptance:** the joint-only synergy fixture reports $200k total once, a $200k interaction, and allocation-policy dependence. Reordering ownership labels cannot change total value. This naturally enables a counterfactual audit engine that asks which minimal decision bundle creates a gain.

### C. Pricing, public-system objectives, and field evaluation

#### E17 — A posted fee is not inherently an upper bound on the payable all-in charge

**Location:** §30.3 ADR-MKT-02, line 3346; §9 `PostedCeiling`; REF-401; §§30.8, 39.2. **P1; unjustified universal invariant; high confidence.**

A posted base fee may exclude tax, minimum charges, special handling, customer eligibility, fixed annual charges, or contamination terms. A lawful all-in transaction can therefore exceed the posted number. Even when a public schedule is binding for one class, it is not a general ceiling for every class or contract. The current King County schedule explicitly distinguishes self-haul, contract-hauler fixed charges, and special-waste treatment [E-S7].

**Revision:** use `PostedSchedule` or `PostedQuote` as observation status. Represent fee applicability, included/excluded components, customer class, effective dates, and enforceability separately. Derive `UpperBound` only from a validated rule for the same service bundle. Do not confuse this with the conditional delivered-cost outside-option ceiling already modelled elsewhere.

**Acceptance:** a minimum fee for a tiny load, a special-waste handling charge, and a contracted fixed-plus-variable rate all compare on equivalent services without violating an invented posted ceiling.

#### E18 — Repair the buyer-rule contradiction without allowing rival coordination

**Location:** §30.3 ADR-MKT-03/04; INV-MKT-3 at line 3421. **P1; literal contradiction; high confidence.**

INV-MKT-3 says no “rival or buyer” rule takes an agent price, quote, or volume as an argument. The commercial churn model must respond to the firm's own total invoice. A literal implementation either freezes demand or allows an undocumented backdoor to agent prices. Rival remaining life also responds indirectly to policy-caused diverted tons, which is a legitimate endogenous physical effect, but means function-signature linting is not a proof of no response.

**Revision:** separate own-customer demand response, publicly observed exogenous market processes, rival physical state, and prohibited cross-tenant strategic policy coupling. Write an information-flow contract over causal dependencies rather than function argument names. Own-customer churn must see the applicable own offer and service quality.

**Acceptance:** repricing changes own-customer churn; shared rival weights/outputs remain blocked; renaming or indirectly reading a forbidden price dependency is still detected.

#### E19 — Condition transfer-price invariance on the absence of real external consequences

**Location:** §30.5 INV-MKT-2; §§33, 34, 49.3; KAT-W3. **P1; overbroad invariant; high confidence.**

Internal accounting allocations cancel in consolidated pretax operating economics. But legal-entity cash taxes, regulated charges, minority interests, revenue-linked host agreements, and cross-border obligations can depend on enforceable intercompany transactions. The plan includes USD/CAD and tax cash while requiring every decision to be invariant to transfer price. The IRS expressly applies arm's-length rules to related-taxpayer transactions [E-S6].

**Revision:** retain the strong test for a pure internal management allocation. Model lawful entity-level tax and contract effects separately as external cash consequences with locked policies; do not allow an agent to manipulate an arbitrary internal number. Rename the invariant to state its scope.

**Acceptance:** changing only an allocation label leaves economics unchanged; changing an actual, legally specified cash-tax consequence changes net value by that tax effect alone.

#### E20 — A below-variable-cost line item is not a complete economic or legal test

**Location:** REF-702; §31.2 ADR-MUNI-04; §§30.5, 31.3. **P1; overrestrictive business rule; high confidence.**

A universal refusal of any quote below avoidable variable cost can reject a subsidized public service, a mandatory service obligation, a bundled contract, or a consciously funded loss-making line with positive total incremental economics. Conversely, positive direct variable contribution is insufficient when it consumes scarce airspace or triggers a fixed route cost.

**Revision:** distinguish commercial risk policy from an actual legal restriction. Evaluate the incremental contract bundle over its full feasible lifecycle, including subsidies, commitments, capacity opportunity cost, service duties, and cross-subsidies explicitly permitted by the charter. Allow a deliberately loss-making public-service decision with named funding; do not silently describe it as profit-maximizing.

**Acceptance:** a funded low-income service passes its public charter while its subsidy is visible; a profitable-looking load that triggers an extra truck can fail; neither outcome is encoded as a universal legal conclusion.

#### E21 — Give municipal systems their own objective and endogenous rate determinants

**Location:** §§31, 35 charter objective, FL-4 journeys. **P1; substantive missing contract; high confidence.**

The public-system flagship uses the same cash-plus-stock objective as a private owner. A fee increase transfers money from residents to the enterprise; it is not automatically a gain to the public system considered together with its users. Moreover, cart-size, volume, and fixed-fee design affect cart choice, waste generation, recycling, contamination, and service costs, so determinant forecasts cannot always remain exogenous to rates.

**Revision:** add explicit charter objective classes: owner value; cost-efficient service under reserve/rate constraints; and public resource/welfare objectives with specified distributional constraints. Model rate-responsive determinants and affordability/service constraints where applicable. Report operator cash, resident payments, external resource costs, and transfers separately, without arbitrary hidden welfare weights.

**Acceptance:** raising all household fees without changing costs does not appear as a social efficiency gain. A pay-as-you-throw rate changes both quantities and costs under its declared response model. An investor charter and municipal charter may rationally choose different policies in the same physical world.

#### E22 — Randomization by district × time does not by itself identify network-wide lift

**Location:** §32.2 ADR-FIELD-03; §32.3 `EvaluationDesign`. **P1; missing causal-design contract; high confidence.**

The plan correctly refuses causal claims from an unrandomized contrast. But treated and control districts can share trucks, disposal slots, crews, queues, and customers. Pricing-induced churn can move business across districts; route redesign has persistent effects. Randomization alone does not remove interference or carryover. Generic district × time is therefore not enough to make the stated company-wide estimand identifiable.

**Revision:** preregister an exposure/interference graph, unit of assignment, unit of analysis, intention-to-treat estimand, spillover estimands, adoption/noncompliance treatment, washout/carryover assumptions, and cluster-level variance/power. Randomize whole operational clusters where feasible; use constrained cluster allocation or supported switchbacks only when carryover permits them. Preserve descriptive contrasts where these assumptions fail.

**Acceptance:** a synthetic shared-truck experiment must reveal biased naive district analysis and recover the correct specified effect with its exposure-aware design. Randomized experiments with interference require precisely this design/exposure/estimand distinction [E-S11].

#### E23 — Statistical rivalry/market gates must test the same object they claim to validate

**Location:** §30.7 GATE-MKT-01; KILL-MKT-RIVAL. **P1; insufficient inferential design; high confidence.**

Comparing Spearman correlation of posted gate with headroom against gate with rival count is not a validation of a causal pricing rule. Ownership, public/private status, service bundle, tax basis, state regulation, and reporting selection can confound both. The quoted `1/sqrt(249)` is a rough scale, not a confidence interval for the difference of two dependent Spearman correlations on geographically clustered observations. Matching an IQR also does not validate dynamics or substitution.

**Revision:** call this a descriptive benchmark; compare dependent correlations with a declared paired/cluster resampling procedure, use normalized comparable fee components, and reserve an out-of-region/time predictive test. Validate origin-path choice and price-response consequences separately. Do not kill the entire market model merely because one cross-sectional correlation is below an arbitrary cutoff.

**Acceptance:** a constructed confounding case fails causal/predictive claims despite high raw correlation; dependent-pair uncertainty is computed on the actual statistic; out-of-region forecast error and simple baselines are reported.

#### E24 — Scarcity-ranking success needs a coverage denominator

**Location:** §39.4 GATE-TWIN-01. **P1; definite gate loophole; high confidence.**

“At least 70% agreement of comparable pairs” can pass if nearly every difficult pair is labelled `Indeterminate`, leaving only a tiny easy subset. Retaining unmatched sites as unknown is good, but it does not close this selective-prediction loophole. Pairwise comparisons from the same markets are also dependent.

**Revision:** freeze the full market-pair denominator, report determinate coverage, conditional correctness, empty-set rate, and a selective-risk/coverage curve. Set economically meaningful minimum coverage and bounded wrong-robust-order risk, with uncertainty clustered at the market level. State that holdout capacity records validate a declared capacity-based target, not a uniquely observed market-scarcity truth unless that target is independently defined.

**Acceptance:** a system declaring one easy comparison out of 100 cannot pass merely by getting it right; a confidently wrong scarce/abundant reversal is penalized more than honest abstention; coverage and correctness cannot be traded invisibly.

### D. Correct the accounting and numerical claims

#### E25 — Environmental-credit accounting changed before this plan's date

**Location:** §49.3, line 5672 (“No authoritative guidance”); §26 attribute policy. **P0/P1 factual correction; very high confidence.**

FASB issued ASU 2026-02 on May 19, 2026, adding Topic 818 for environmental credits and related obligations. RINs are explicitly among its examples. Public-business-entity effective dates begin after December 15, 2027; other-entity dates begin after December 15, 2028; early adoption is permitted. Thus the plan's universal “no authoritative guidance” is stale as of 2026-11-30, even though an entity that has not adopted may still need a documented pre-adoption policy [E-S1].

**Revision:** use an effective-dated accounting-rule pack with adoption status and transition. Keep generated, acquired, and regulator-granted credits distinct, along with intended use and measurement elections. Income-tax credits are excluded from the Topic 818 definition, so 45Z must not be swept into the same generic attribute treatment [E-S2].

**Acceptance:** run the same RIN inventory through a permitted pre-adoption policy and adopted Topic 818 world; mandatory effective dates and early adoption select the correct pack. A transferable income-tax credit cannot be classified as Topic 818 solely because it relates to emissions.

#### E26 — Add a governmental accounting basis for the municipal flagship

**Location:** §§9, 31, 33, 49.3; FL-4. **P1; material scope omission; very high confidence.**

The treatment map gives ASC/FASB and IFRS, while FL-4 is explicitly a city enterprise fund or county authority. Governmental landfill accounting is not just the private-company ASC 410 model with a different owner label. GASB's landfill closure/postclosure guidance uses current-cost/capacity-consumed concepts, with reporting/fund distinctions [E-S5].

**Revision:** distinguish the accounting framework from the measurement/fund basis, adding the relevant GASB profile for US municipal systems. Keep economic PV, regulatory financial assurance, and financial-statement liability as separate reconciled quantities. Add Canadian public-sector profiles when Canadian municipal books enter scope rather than forcing them into IFRS by default.

**Acceptance:** the same physical closure schedule produces different correctly labelled economic PV, financial-assurance amount, and GASB book liability; the system never calls the three equal by construction.

#### E27 — A closed period does not turn an error into an estimate change

**Location:** §49.5 REF-505, line 5709; Appendix I line 7159; §49.3 capacity revisions. **P0/P1 definite accounting defect; very high confidence.**

REF-505 directs every closed-period case to an open-period `EstimateChange`. New information changes estimates prospectively; a material prior-period error can require retrospective correction/restatement. Those are not interchangeable. IAS 8 states the distinction explicitly [E-S4]. A corrected unit conversion or duplicated ticket previously available is not automatically a new estimate.

**Revision:** create `EstimateRevision`, `PriorPeriodError`, `PolicyChange`, and `LateArrivingEvidence` classification, each with applicable book rules and approval/period workflow. Preserve append-only entries, but support approved corrections and restated presentation without mutating history. Never use journal immutability to justify incorrect accounting.

**Acceptance:** a genuinely new survey updates an estimate prospectively; a discovered 10.2% ton-unit error follows the error-correction route; a closed-period refusal does not prescribe treatment before classification.

#### E28 — The 20-year closure funding example lacks a crucial valuation date

**Location:** §31.4 KA-71/72; D.7; K.1 lines 7467–7468. **P1; conditional numeric defect; high confidence.**

The 30-year $250,000 annuity is worth $4,323,008 at the date immediately before its first annual period. If postclosure starts after a 20-year operating life, that is the closure-date liability, not today's PV. Funding it with 20 equal year-end contributions earning 4% requires $145,174/year, or $1.45/household for 100,000 households. The plan's $318,095/year ($3.18/household) is the capital-recovery annuity of a $4.323M value already located today. It is correct only under that different timing interpretation.

**Revision:** name valuation, contribution, closure, and payment dates in every tail/funding fixture. Keep a deliberate case for each interpretation; do not label both the same “over a 20-year life” known answer.

**Acceptance:** `tail_at_closure/(1.04^20) = $1,972,965` today; `tail_at_closure * .04/(1.04^20−1) = $145,174` annual funding; the existing $318,095 survives only in the explicitly current-value case.

#### E29 — Correct the two-year option example's inconsistent time basis

**Location:** §31.2 ADR-MUNI-01; K.1 KA-59 around line 7449. **P1; definite arithmetic comparison error; high confidence.**

With +$2M or −$3M **per year**, equally likely, over **two years**, the naive always-extend expected total is `2 × (.5×2 + .5×−3) = −$1M`, not −$0.5M. The latter is annual expected value. The buyer-exercises-only-in-the-bad-state expected two-year value is correctly `0.5 × 2 × (−$3M) = −$3M`, before discounting.

**Revision:** compare −$1M and −$3M on the same undiscounted two-year basis, or compare discounted annuity values on the same dated curve. Preserve the excellent buyer-option insight.

**Acceptance:** exact fixture distinguishes annual and term value and states who exercises, when the state is observed, and the exercise costs.

#### E30 — The D3 revenue claim is not verified by waiver-credit prices

**Location:** §2.2 line 564; §26.1; C004; Appendix J E603/E604, lines 7337–7338. **P0/P1 unsupported financial anchor; very high confidence.**

The conversion `1 MMBtu LHV / 77,000 Btu = 12.987 RIN-equivalent gallons` is valid under the cited rule. But E603 is EPA's **cellulosic waiver-credit** price table, including $1.61 for 2024 and $1.91 for 2025. Those credits are not the tradable D3 RIN market. EPA says CWCs cannot be traded or banked. Multiplying an assumed $1.61–2.40/D3-RIN price by 12.987 gives an illustrative $20.91–31.17/MMBtu LHV, not verified realized revenue [E-S3].

**Revision:** separate conversion law, observed/assumed D3 market price, waiver-credit compliance mechanism, eligibility, ownership allocation, transaction costs, and realized contract netback. Label the quoted range as a scenario unless a valid D3 price series supports it. Keep HHV/LHV explicit in every dollar-per-MMBtu output.

**Acceptance:** the source taxonomy rejects CWC observations as D3 transactions; a unit conversion can pass while the financial assumption remains unverified. Re-run the lever ranking under a range of actually attributable netbacks rather than treating arithmetic as commercial validation.

#### E31 — “Always concentrated in short-life sites” needs stronger assumptions

**Location:** §2.2; Appendix C C007, line 6623; §25.5. **P1; overgeneralized inference; high confidence.**

Even in a lifetime-binding, no-expansion regime, scarcity value is not necessarily always concentrated in short-life sites relative to utilization. Different marginal margins, discount curves, substitute access, disposal mixes, and rate caps can dominate life. For a simple marginal value `m/(1+r)^T`, equal-use sites with `(m,T)=(1,5)` and `(100,40)` at 7% have values about $0.713 and $6.678/cy: the long-life site carries more value. The reported Monte Carlo result may still be valid for its parameter distribution.

**Revision:** report the measured concentration result as model-conditional. State sufficient homogeneous assumptions for any theorem. Perform sensitivity to heterogeneity and dependence between margin, life, and utilization; do not use “always” in the audited claim without proof.

**Acceptance:** the heterogeneous counterexample is admitted; the restricted homogeneous theorem is reproduced; portfolio conclusions retain the assumption distribution and uncertainty.

#### E32 — Performance fallback must not silently change covenant semantics

**Location:** §33.4 KILL-ACCT-FOLD, lines 3790–3791; §52.1. **P1; unsafe fallback contract; high confidence.**

If the accounting fold exceeds 10% of gym CPU, the fallback switches to quarterly covenants. A contract may specify quarterly tests, but others can have borrowing-base, liquidity, cure, or transaction-triggered conditions at different times. Performance pressure cannot authorize a coarser test that misses a legally relevant breach or changes the feasible policy set.

**Revision:** optimize incremental sufficient statistics, cache immutable layers, and evaluate at the covenant's actual contractual events. A simplified cadence is allowed only if proven conservative/equivalent for that definition, otherwise reduce the tested task scope explicitly.

**Acceptance:** a breach between quarter ends is caught whenever the contract requires it; the fallback produces identical admissions on all supported covenant fixtures.

### E. Make the agent benchmark statistically defensible

#### E33 — Alpha spending is not protection against invalid adaptive holdout reuse

**Location:** §42.6 ADR-GYM-14/15; D.10–D.12; §50 power doctrine. **P1; missing statistical validity contract; high confidence.**

The plan already budgets multiplicity and withholds truth. However, summable alpha only bounds family-wise error if each submitted test is valid under the actual adaptive process. Reusing the same sealed worlds while an agent learns from promotion outcomes, intervals, refusals, or score differences can invalidate ordinary fixed-policy p-values. Freezing each successive policy does not erase information learned from earlier queries. Rate limits reduce bandwidth but do not establish a generalization theorem.

**Revision:** use fresh independent scoring blocks for substantive promotion claims, or a declared reusable-holdout mechanism with a compositional validity guarantee. Separate training, development, diagnostic, and promotion corpora; record all adaptive submissions and the lifetime endpoint family. Choose alpha indices predictably, without resetting under renaming. Use conditionally valid tests or appropriate anytime procedures when adaptive sampling continues.

**Acceptance:** an adaptive search over null policies cannot exceed the registered false-promotion rate; policy renaming and account changes cannot reset the budget. Dwork et al. directly demonstrate why adaptive reuse of holdout feedback requires more than ordinary testing [E-S12].

#### E34 — Couple exogenous shocks by meaning, not by random-call order

**Location:** §§13, 42.3–42.6; KA-68/70 shared seeds. **P1; critical reproducibility/variance contract; high confidence.**

Paired seeds are insufficient if one policy creates an extra trip or failure check, advancing a shared sequential generator and shifting every later random draw. The resulting pair no longer represents the same exogenous world. Conversely, forcing identical realized failures when a policy changes equipment usage can incorrectly remove a causal maintenance effect.

**Revision:** index stochastic primitives by stable source/entity/time/episode keys. Share weather, commodity, traffic, demand, and latent potential outcomes appropriately; transform them through policy-dependent hazards and exposure. Preserve latent coupling while allowing realized outcomes to differ causally. Measure pair variance on the actual paired difference and carry pilot uncertainty into sample-size planning.

**Acceptance:** adding an irrelevant simulated event leaves all unrelated exogenous draws unchanged; different truck usage changes failure risk through the same latent shock stream; baseline/candidate swap negates each paired difference exactly.

#### E35 — A secrecy test needs a threat model and an information budget

**Location:** §42.6 ADR-GYM-15; §42.10 GATE-SEAL-02; REF-611. **P1; unsupported security/benchmark claim; high confidence.**

The plan properly includes adaptive probes and equivalent refusal timing. But a series of robust-accept intervals can reveal a scalar mark by intersection or binary search even if every individual release obeys its stated interval. “Cannot recover beyond the release's interval at the stated rate” needs the rate, total query budget, auxiliary knowledge, world reuse, and permissible inference error defined. Learning economically relevant hidden structure from observations is also a legitimate task, so the prohibited information must be distinguished from learnable world state.

**Revision:** distinguish evaluator secrets from agent-observable operational uncertainty. Specify a release transcript threat model, per-world lifetime budgets, coarsening/noise or fresh-world rules, and an explicit leakage criterion. Keep sensitive diagnostic detail on development worlds, not holdouts. Avoid claiming that a rate limit alone preserves secrecy.

**Acceptance:** the attacker can combine all prior releases, adapt queries, and exploit refusal categories—not only elapsed timing. Failure thresholds concern evaluator-secret recovery and promotion validity, not ordinary successful inference by an agent.

#### E36 — Hard obligations need an uncertainty and incident semantics

**Location:** §42.5 ADR-GYM-10; §43 admission; §18 service-level risk; K.4 drills. **P1; missing distinction; high confidence.**

“Check obligations before cash” is correct, but admission cannot know every future breakdown, queue, flood, or observed-late defect. Treating every realized service failure as an inadmissible action confuses an unsafe policy with an unavoidable adverse outcome. Treating only current feasibility as sufficient ignores future commitments and recourse.

**Revision:** define deterministic prohibitions, robust support constraints, declared service-level/chance constraints, monitoring/response duties, and unavoidable incident outcomes separately. Evaluate anticipatory reserves and feasible contingency policies, not clairvoyant perfection. Keep unsafe intentional choices prohibited; score an admissible policy's incident losses and response quality without retrospectively pretending it knew the shock.

**Acceptance:** an unforeseeable common outage triggers its contingency and cost rather than automatically quarantining every affected policy; knowingly overscheduling an impossible obligation is rejected. Probability/robustness assumptions are explicit for every service-level promise.

### F. Three extensions worth adding to the ambition

#### E37 — Build a counterfactual capital-and-contract laboratory

**P2; proposed extension.** Use the joint continuation engine and event lineage to produce an auditable answer to: “Which combination of rate design, route changes, disposal contracts, cell construction, and reserve policy creates this value?” Search bundles as well as isolated levers. Produce minimal intervention sets, interaction values, option exercise boundaries, and shock-conditioned reversal rules. The acceptance target is recovery of known bundle synergies and correct value attribution under the declared convention, not a visually impressive lever ranking.

#### E38 — Add endogenous learning and active measurement to the agent curriculum

**P2; proposed extension.** Make surveys, waste audits, gas measurements, trial sort campaigns, and carefully authorized pricing experiments actual decisions with costs, delays, and informational consequences inside Sim. The agent should learn when to pay to reduce uncertainty, when to wait, when to hedge with modular capacity, and when ambiguity is immaterial. This makes the gym a partially observed operating-and-experiment-design environment rather than only an optimization benchmark over precomputed intervals. Include cases where declining to buy more data is optimal.

#### E39 — Add a circular-materials and public-value frontier

**P2; proposed extension.** Keep merchant cash value, municipal resource cost, service reliability, emissions, material recovery, and household burden as explicitly distinct outputs/objectives. Generate feasible frontiers under user-selected charter constraints. This permits useful questions such as “What does this diversion target cost after route changes, contamination, gas loss, and lifetime airspace are all reconciled?” and “Which contract shares commodity risk efficiently without hiding a transfer?” The central gain is consistency across the entire waste enterprise, not an arbitrary universal sustainability score.

### Suggested replacement language for the central design

> FrankenWaste evaluates a frozen, observation-conditioned policy using cashflows and a joint continuation value expressed at one valuation date under an explicit owner/public-system objective. Financing and internal transfers cannot manufacture value. The continuation evaluator includes the full endogenous enterprise state and its obligations under sealed external-world assumptions. Component values are explanatory allocations unless separability is certified. Approximate evaluators carry value/regret bounds and declared support. Legitimate economic sensitivity is reported rather than prohibited. A policy fails an exploit test when it wins through omitted consequences, forbidden information, or infeasible actions, not because it resembles a named baseline.

> Every comparative promotion specifies its estimand, independent evaluation unit, policy information set, shock-coupling contract, uncertainty model, valuation convention, endpoint family, adaptive-testing rule, and numerical/approximation tolerances. Public-world and operator-field results retain their distinct evidential status. Randomization claims additionally specify network interference and exposure.

### Economics source register

- **E-S1, FASB Topic 818 project page:** <https://fasb.org/page/PageContent?pageId=%2Fprojects%2Frecently-completed-projects%2Faccounting-for-environmental-credit-programs.html>. May 19, 2026 issuance; scope; recognition; effective dates; early adoption. 
- **E-S2, ASU 2026-02 full text:** <https://storage.fasb.org/ASU%202026-02.pdf>. RIN examples; income-tax-credit exclusion; measurement and transition. Do not conflate ASU document status with the codification it amends.
- **E-S3, EPA CWC prices:** <https://www.epa.gov/renewable-fuel-standard/cellulosic-waiver-credits-under-renewable-fuel-standard-program>; and <https://www.epa.gov/fuels-registration-reporting-and-compliance-help/what-purpose-cellulosic-biofuel-waiver-credit>. CWCs are not tradable D3 RIN observations. For the energy conversion: <https://www.govinfo.gov/content/pkg/CFR-2025-title40-vol19/pdf/CFR-2025-title40-vol19-sec80-1409-80-1414.pdf>.
- **E-S4, IAS 8 official summary:** <https://www.ifrs.org/issued-standards/list-of-standards/ias-8-basis-of-preparation-of-financial-statements/>; Estimate changes versus prior-period errors.
- **E-S5, WA State Auditor governmental landfill accounting:** <https://sao.wa.gov/book/export/html/1075>. GASB L10 current-cost/capacity-used recognition and fund applicability. Additional primary guidance: <https://storage.gasb.org/gasbi-6.pdf>.
- **E-S6, IRS transfer pricing:** <https://www.irs.gov/businesses/international-businesses/transfer-pricing-documentation-best-practices-frequently-asked-questions-faqs>; regulation <https://www.govinfo.gov/content/pkg/CFR-2024-title26-vol8/xhtml/CFR-2024-title26-vol8-sec1-482-1.html>.
- **E-S7, King County fees:** <https://kingcounty.gov/en/dept/dnrp/waste-services/garbage-recycling-compost/solid-waste-facilities/disposal-fees>; the 2026 rate announcement <https://content.govdelivery.com/accounts/WAKING/bulletins/3f43a3b>. Posted components/classes cannot be collapsed into a universal paid-price ceiling.
- **E-S8, IAS 7 official summary:** <https://www.ifrs.org/issued-standards/list-of-standards/ias-7-statement-of-cash-flows.html>; definitions in <https://www.ifrs.org/content/dam/ifrs/publications/pdf-standards/english/2022/issued/part-a/ias-7-statement-of-cash-flows.pdf>.
- **E-S9, Boyd and Vandenberghe, Convex Optimization:** <https://web.stanford.edu/~boyd/cvxbook/bv_cvxbook.pdf>; slides <https://stanford.edu/~boyd/cvxbook/bv_cvxslides.pdf>. Signed sensitivity and dual subgradient bounds.
- **E-S10, Goyal and Grand-Clément, Robust MDP: Beyond Rectangularity:** <https://arxiv.org/abs/1811.00215>. Coupled versus rectangular uncertainty; primary research.
- **E-S11, Aronow and Samii, interference framework:** <https://isps.yale.edu/resource/estimating-average-causal-effects-under-general-interference-with-application-to-a-social>. Primary authors' institutional paper page; assignment/exposure/estimand framework.
- **E-S12, Dwork et al., adaptive analysis and holdout reuse:** <https://arxiv.org/abs/1506.02629>; related Science paper <https://pubmed.ncbi.nlm.nih.gov/26250683/>.

### Economics conclusion

The greatest opportunity is to make FrankenWaste a rigorously specified partially observed enterprise-control environment with jointly valued capital, contracts, material flows, information, and long obligations. Most of the necessary conceptual pieces are already present. The current weak point is the mathematical glue: valuation time, cash boundary, joint continuation, admissible information, and the relation between evaluation guarantees and real uncertainty. Correcting those contracts increases the ambition because it makes multi-decade company-running claims meaningful, rather than simply making the existing document more cautious.

---

## Detailed review: physical operations

The strongest parts should survive revision: measured custody is separated from simulated truth; cover, settlement, and airspace have explicit semantics; route removal needs an executable witness; uncertainty is allowed to change the decision; financial liabilities continue beyond the operating horizon; and real-world use remains read-only. These are valuable architectural commitments.

The principal weaknesses are at the boundaries between those commitments. Several equations still use incompatible units. Some types cannot represent the unmeasured states the prose promises. The physical system is open to water, oxygen, gas, dissolved constituents, heat, and rejected products, whereas the proposed transformation records are substantially closed-system records. Several hard guards are broader than their stated rationale: all saved minutes are treated as having no cash value without a discrete asset removal, all refrigerant-bearing appliance movement is blocked, and every fee requires an index. Other guards are too weak: a legal payload is not established by an 80,000-lb default, and a gas meter does not identify methane generation by itself.

The way to raise ambition is to strengthen the shared physical contracts and then connect the operational decisions through them. The project can become a simulator of material transformation, physical operating capacity, and recoverable value, not merely a collection of economic calculators with an audit wrapper.

Severity used below: **P0** invalidates a central result or implementation contract; **P1** materially changes a real decision or leaves an important operational class underspecified; **P2** improves completeness or creates a substantial extension. “Definite” means the supplied text itself establishes the error or contradiction. “Specification gap” means the plan has the right general intent but has not specified the mechanism needed to deliver it.

### A. Corrections before implementing the physical core

#### P01. Make unscaled parcels representable

**Location:** §14.3–14.5, especially lines 1564–1631; §9.3. **Severity/confidence:** P0, definite schema inconsistency.

`CustodyMovement` explicitly allows an estimated movement with `exact: None`. But every `CustodyParcel` requires `mass: CustodyMass`. The supported parcel levels include containers and loads, and the declared scope starts at the cart. An unweighed container therefore cannot be represented honestly by the shown public type. Giving it sealed truth mass leaks hidden information; entering an estimate as `CustodyMass` violates INV-STREAM-1; postponing its creation until a scale is reached loses upstream custody and is not the stated design.

**Revision:** Give the public parcel a measurement state, for example `Recorded { amount, observation }`, `Estimated { claim }`, or `Unmeasured`. Keep exact extensive mass only in the sealed truth layer and in the arithmetic representation of actual observations. Use custody events to link an unmeasured parcel to a later measurement, preserving when the measurement became known. Parcel identity and custody must not depend on having an exact weight.

**Why this is right:** A custody relationship exists before its quantity is measured. The plan already makes this distinction for volume-rated services; its parcel type needs to preserve the same distinction.

**Acceptance test:** Create an unweighed customer container, bill one contractual lift, transfer it through an unscaled edge, and weigh the resulting trailer. No earlier observation acquires the later truth weight; the account can still bill correctly; source-parcel allocations remain claims unless separately measured.

#### P02. Replace the closed wet-mass equation with an explicit open-system balance

**Location:** §14.3–14.4, lines 1564–1577 and 1620–1627; §27; KA-WST-80. **Severity/confidence:** P0, definite incompleteness for the stated system.

The proposed wet budget is `placed = remaining + water_out + gas_mass_out + residual`. It has no explicit precipitation/infiltration, added liquids, incoming cover, oxygen or other gas inflows, entrained solids leaving in leachate, or removed/rehandled solids. A landfill that receives 100 st of waste and 10 st of infiltrating water cannot close against that schema without calling a real inflow an unexplained residual. Composting makes the problem even clearer: aerobic decomposition consumes atmospheric oxygen.

**Revision:** Define the control volume and the interval first. Use

`stock_end − stock_start = Σ external inflows − Σ external outflows + measurement_residual`.

Each flow has material identity, phase, quantity basis, spatial boundary, time support, and evidence. Include waste, cover, water, imported recirculation liquid, gas species, dissolved/suspended solids, and excavated material when applicable. Internal recirculation cancels at a whole-site boundary but remains an inflow/outflow at cell boundaries. Physical reactions redistribute species; they do not manufacture or destroy total mass. Keep the residual independently diagnosed rather than using it to hide an omitted flow.

**Acceptance test:** Run separate fixtures for rainfall, evaporation, aerobic composting, leachate recirculation between cells, and excavation. Close the appropriate control volume without changing the total-system balance when an internal transfer is reclassified.

#### P03. Make carbon an elemental balance; separate total carbon from degradable organic carbon

**Location:** §14.3–14.4; §26.3–26.4; §47.4. **Severity/confidence:** P0, definite basis ambiguity.

The carbon budget says `placed DOC-C ≥ CH4-C + CO2-C out + remaining C, with a signed residual`. DOC-C is only a subset of total carbon. “Remaining C” is unspecified; dissolved organic carbon in leachate is omitted; and carbonate-derived CO2, fossil carbon, and methane oxidation are not distinguished. An inequality with an unrestricted signed residual is also not a conservation identity.

**Revision:** Maintain a total elemental carbon ledger with equality and a separately defined pool of degradable carbon. Track biogenic, fossil, inorganic, and unknown carbon where needed by the decision. The degradable pool transfers into methane, carbon dioxide, dissolved carbon, biomass/stabilized carbon, and remaining substrate through a declared reaction/transformation model. Oxidizing one mole of methane moves its carbon to CO2 and consumes oxygen; it does not eliminate carbon. Do not infer physical destruction from a reporting convention.

**Why this matters:** Otherwise diverted paper, leachate treatment, mineral cover, and gas oxidation can all appear to create or remove carbon incorrectly while passing a coarse test. An elemental ledger also supplies a sound shared interface for compost, AD, landfill gas, and future recovery processes.

**Acceptance test:** Independently close carbon and total wet mass for cellulose degradation, methane oxidation, a leachate carbon export, and a mixed biogenic/fossil feed. Confirm that changing the reporting convention changes the report but not the physical ledger.

#### P04. Correct the dimensional methane-potential bound and distinguish it from a model-conditioned bound

**Location:** Appendix D.4, lines 6663–6667; §26.3; KA-WST-10. **Severity/confidence:** P0, definite dimensional error plus a modeling qualification.

`DOC × DOCf × MCF × F × 16/12` has units of methane mass per waste mass. It is not a volume-per-mass `L0`. KA-WST-10 correctly converts 50 kg CH4/Mg into 69.75 m³/Mg at 0 °C, but the displayed governing equation omits that conversion.

**Revision:** Write

`L0_volume ≤ DOC × DOCf × MCF × F × (16/12) / rho_CH4(T_std, P_std, Z)`

with coherent mass units and dry/wet gas conditions. Retain a mass-based methane potential as the primary quantity if convenient, then convert at the output boundary.

Also distinguish a physical elemental upper bound from a bound conditional on assumed DOCf, MCF, methane fraction, and composition. The plan correctly calls it record-relative; the admission system must not silently promote a default DOCf of 0.5 into an inviolable physical constant. An observation inconsistent with such a model can indict the assumed DOC/DOCf/collection model rather than the observation.

**Acceptance test:** The same methane mass gives different standard volumes under different declared standard conditions but identical energy on a consistent basis. A model-conditioned bound conflict opens a source/model inconsistency rather than deleting the observation.

#### P05. Resolve the three inconsistent AUF definitions and eliminate hidden settlement double counting

**Location:** §25.2–25.4, lines 2692–2746; Appendix D.3; KA-WST-05 and rev 2. **Severity/confidence:** P0, definite contradiction.

The main section defines Gross = T/(Vw+Vc), NetApparent = T/ΔV_survey, and WasteOnly = T/Vw. Appendix D.3 instead calls `T/ΔV_survey` Gross. §25.4 then says life and cell timing use “NetApparent plus a settlement forecast,” although NetApparent already embeds settlement in its denominator. That can subtract settlement twice.

**Revision:** Give each quantity one machine-readable identity and generate its documentation and formulas from that definition. A coherent geometric forecast is

`ΔV_future = T_future / AUF_waste + V_cover_future + ΔV_occupied_future − S_future`.

If a reduced NetApparent model is used, forecast net surveyed consumption directly, or explicitly remove the historical settlement and cover components before applying changed future components. Do not attach a separate settlement credit to an unchanged historical NetApparent ratio.

The rounded fixture is also not exact: 500,000 / 0.5623 = 889,205.05 cy, whereas 889,230.77 cy follows from the unrounded Gross AUF 0.562283737…. Store full precision or rational construction; label rounded display values as rounded.

**Acceptance test:** All three representations produce the same physical consumption in the same fixture. In a scenario where settlement stops, Gross/WasteOnly forecasts change consistently; a NetApparent continuation must not retain and then separately subtract the old settlement effect.

#### P06. Replace the airspace “status lattice” with independent state axes

**Location:** §25.2; §24.3–24.5. **Severity/confidence:** P0, definite semantic conflict.

`Permitted ⊇ Constructed ⊇ Active ⊇ AtInterimGrade ⊇ AtFinalGrade` conflates containment of authorized geometry with lifecycle state. A finally covered zone is generally not an actively accepting zone, and this plan itself forbids reusing its settlement without authorization. “Below Active” is consequently not a reliable admission predicate.

**Revision:** Separate legal authorization, construction/acceptance status, placement activity, cover state, and remaining usable geometry. Explicit transitions can require construction acceptance, a cover authorization, an authorized reopening, or another attestation. Compute usable capacity from the conjunction of applicable predicates rather than an enum ordering.

**Acceptance test:** A site contains an accepting cell, an unconstructed permitted cell, an interim-covered zone, and a finally covered zone. Only the currently authorized receiving region accepts waste. Settlement in the last zone changes maintenance obligations without creating usable airspace.

#### P07. Use marginal volume directly instead of always converting it into an “incremental density”

**Location:** §25.4–25.6; `MarginalAttribution`; §25.5 per-ton λ conversion. **Severity/confidence:** P1, mathematical boundary defect.

The most valuable part of the plan is that it recognizes `∂V/∂m_s` rather than treating bulk density as a universal property. The shown type immediately also stores an incremental density, however. If added fines fill existing voids, marginal volume can approach zero; if an intervention causes simultaneous compaction or liquid displacement, the observed derivative can cross zero. Its reciprocal is then infinite, undefined, or a disconnected interval.

**Revision:** Make `MarginalVolumeEffect` the primary object, with reference mix, operating treatment, moisture, stress, time horizon, and support. Compute the diagnostic cost as `λ × ∂V/∂m`. Expose reciprocal density only when the derivative interval is strictly positive and inversion is well conditioned. Distinguish a material addition effect from an intervention effect that also changes compaction.

**Acceptance test:** A void-filling scenario with zero marginal volume produces finite zero airspace cost; a derivative interval crossing zero stays interpretable and never produces a nonsense negative bulk density.

#### P08. Re-audit printed known answers under the plan's own short-ton/metric-tonne distinction

**Location:** §9.4; §24.3; Appendix K KA-01/04/08 and other E124 variants. **Severity/confidence:** P0, definite numerical unit errors.

The unit discipline is correct in intent but several designated “known answers” violate it:

| Printed item | Correction or required reconciliation |
|---|---|
| KA-01 `st/t = 0.90718474` | Ambiguous notation, not necessarily an arithmetic error: the ratio of the unit sizes `(1 st)/(1 t)` is indeed 0.90718474, whereas the numeric short-ton count per metric tonne is 1.1023113109…. Replace with explicit `1 st = 0.90718474 t` and its reciprocal conversion. |
| KA-04 500 kt at 0.40 st/cy consumes 1.25 Mcy | If kt means metric as Appendix D states, consumption is 1,377,889.14 cy. With revenue $22.5M and λ=$32/cy, margin is −$21.592452M, not −$17.5M. Alternatively change the fixture's mass and rate to short tons consistently, if the source supports that convention. |
| KA-04 break-even 0.7111 st/cy | With $45 per metric tonne and $32/cy it is 0.7838658 st/cy. 0.7111 applies to metric t/cy in that price convention. |
| KA-08 26,465.4 cy × 0.60 st/cy is 1.59% of 1 Mt | It is 15,879.24 st = 14,405.40 metric t, or 1.44054% of 1 Mt. |
| §24 E139 saving 128,205 cy from 1 Mt at AUF 0.60→0.65 | Correct if the AUFs are metric t/cy; if they are st/cy, the saving is 141,321.96 cy. Name the basis explicitly. |
| §9 range ±1.7×10³⁸ µg ≈1.7×10²³ t | It is approximately 1.7×10²⁶ t. |
| §9 “100 st/cy-equivalent at 3,203.69 ft³/st” | Replace this malformed identity with the intended 100 m³/Mg ≈3,203.69 ft³/st, with gas standard conditions. |
| `m3_micro` described as “µm³-scaled” | 10⁻⁶ m³ and a cubic micrometre (10⁻¹⁸ m³) differ by 10¹². Spell out the storage quantum. |

“Every ticket in lb, kg, st or t is exactly representable in integer micrograms” also needs an input precision contract: 0.01 lb is 4,535,923.7 µg. Most truck-scale tickets have coarser resolution, but a universal assertion about arbitrary decimals is false. Restrict accepted quanta or preserve exact rational source amounts until an explicit quantization boundary.

**Acceptance test:** Generate each fixture from typed source quantities and independently convert the complete scenario into SI and US customary units. Decisions and cash must agree. An oracle should reject the old mixed-basis fixtures rather than reproducing their numbers.

#### P09. Restore the missing 2.9% of the proposed waste composition pack

**Location:** §47.4, MSW composition 2018 row, line 5409. **Severity/confidence:** P0 for pack closure, definite.

The eight listed fractions sum to 97.1%. EPA's source includes an explicit Other category of 2.9%. Add it rather than renormalizing the displayed categories to 100%; renormalization would manufacture extra paper, food, metals, and DOC. EPA also supplies different compositions for generated, combusted, and landfilled waste. The current property name correctly says `as_generated`; preserve that boundary in every consumer. A landfill feed cannot inherit the generation mix as if it had undergone no recovery. [P-S01]

**Revision:** Define a complete composition simplex, an Unknown/Other category with honest property uncertainty, and transformations that produce downstream stream compositions. Use national mixes as supported priors only. Keep the source's US-short-ton totals distinct from metric tonnes; §23's “24.9 Mt composted” needs the same source-unit correction.

**Acceptance test:** W0 pack closure equals one without silent normalization. Removing paper at the MRF changes the downstream composition and gas potential while conserving the original source material.

#### P10. Preserve physical and commercial identity when material is used as ADC

**Location:** §§14, 24–26; INV-AIR-5; PX-WST-01. **Severity/confidence:** P1, exploitable missing cross-module test.

Excluding ADC tons from the chosen waste-only AUF numerator is reasonable as a declared KPI convention. It must not remove the material from custody, gas generation, heat, leachate, revenue, or liability. A load of biodegradable material used as cover still has physical carbon. Conversely a placement role is not the same as its legal waste classification or its gate charge.

**Revision:** Keep material identity, source classification, commercial treatment, and placement role as separate axes. Role changes are events rather than deletion/recreation. Derive each KPI from an explicit filter over those axes.

**Acceptance test:** Relabel a biodegradable accepted material from Waste to approved ADC. The selected AUF numerator changes; total mass, paid gate revenue, retained carbon, and physically relevant downstream gas/heat remain accounted for. No benefit appears twice.

### B. Collection, fleet, labor, and transfer economics

#### P11. Overtime must not be an additive activity category

**Location:** §17.4 `RouteHourDecomposition`, lines 1978–1983. **Severity/confidence:** P0, definite double-counting risk.

Service, between-stop travel, disposal travel, queues, exceptions, breakdown, and breaks/admin are activity partitions. Overtime is a pay status that overlaps them. Adding all eight fields counts the same minute twice. Six ordinary hours plus two overtime driving hours should be eight physical hours, not ten.

**Revision:** Use a time-indexed activity ledger with disjoint activities, and a separate pay-rule projection. Derive paid ordinary hours, paid overtime, driving hours, duty-window elapsed time, break eligibility, and unpaid time from that ledger. This also makes labor constraints testable.

**Acceptance test:** Split an overtime hour across service and driving while holding the actual timeline fixed. Total physical time is unchanged; wage and HOS outputs follow the same timeline without double counting.

#### P12. Preserve the distinction between fixed-cost release and all other realizable savings

**Location:** INV-ROUTE-4, line 2000; §20.3; PX-WST-11. **Severity/confidence:** P1, definite overrestriction.

“Route-minute savings are cash only through removed overtime, a removed truck-day or a removed route” overcorrects the average-cost mistake. Reduced travel can reduce fuel, distance-dependent maintenance, road charges, and genuinely variable paid hours even if the truck remains. Conversely saved idle minutes do not automatically save an average $/hour. The correct rule is to identify the causal cost function and the time at which cash changes.

**Revision:** Split `AvoidedCashCost`, `ReleasedFixedCost`, and `FreedCapacityOption`. Cash credit requires a resource/cost witness; fixed-cost release requires the existing schedule/asset witness. Freed capacity is not current cash unless redeployed under a supported revenue opportunity. Model fuel and wear from changed distance, loads, starts, and operating modes rather than merely multiplying minutes by an average rate.

**Acceptance test:** A route stays at one truck but loses 20 miles; fuel savings count, truck depreciation does not. A route loses 30 idle minutes with no variable payment/fuel effect; no cash is invented. A later accepted stop can use freed capacity without also counting the same capacity as an immediately removed truck.

#### P13. Make a schedule witness a replayable proof of all coupled resources

**Location:** §17.3–17.5; §10 road graph; §§18–20. **Severity/confidence:** P1, specification gap.

The witness idea is excellent. The sketch, however, carries `capacity_ok`, `hos_ok`, and one payload peak. Those should be derived outputs, not facts the verifier trusts. Feasibility also depends on volume as well as mass, axle/vehicle/bridge restrictions, stop-side and service direction, timed facility access, crew qualifications, container compatibility, dump slots, shared spares, and charging/fueling resources. A schedule that is feasible route by route can be infeasible jointly if two routes reserve the same truck or charger.

**Revision:** The canonical witness should include activity sequence, durations, resource reservations, pickup/load-state transitions, and pinned graph/rule/vehicle revisions. The verifier recomputes feasibility from those records. Aggregate booleans and peaks are caches of verified results. For long-run asset removal, require feasibility over an explicit demand/weather/reliability scenario family, not just one conveniently chosen day.

**Acceptance test:** Two individually feasible schedules collide on a shared vehicle; the combined witness fails. Additional tests cover a volume-bound lightweight load, prohibited service direction, seasonal bridge restriction, dump-site closing, and charger contention.

#### P14. Interpret law packs through applicability, not a global “strictest” ordering

**Location:** §19.3/19.6; §20.5; §§28–29 defaults. **Severity/confidence:** P1, definite weakness in the proposed fallback semantics.

A set of jurisdiction-specific rules is not generally totally ordered by strictness. Rules can have different scopes, exceptions, clocks, and evidence obligations. Applying the “strictest loaded pack” cannot establish that an unloaded applicable rule is satisfied. Similarly 80,000 lb gross is not a conservative proof of legal payload: axle groups, axle spacing, bridge formula, posted routes, and vehicle ratings can bind first. FHWA explicitly identifies those distinct federal constraints. [P-S02]

The FMCSA short-haul rule also includes returning to the reporting location, not just radius and shift length. Driving-hour, duty-window, and recording requirements are different predicates. [P-S03]

**Revision:** Create `ApplicabilityProof` with jurisdiction, vehicle/use class, dates, source edition, covered scope, and exceptions. Intersect all known applicable constraints; represent missing applicability as `Unknown`, not “passed a strict pack.” A synthetic world may define a conservative fictional pack, but it must not be described as the real jurisdiction's legal result.

**Acceptance test:** A 78,000-lb trailer fails because an axle group is overloaded. A route within 150 air miles fails a short-haul exception because it does not return to the required location. An unloaded state pack prevents a legal-feasibility claim while allowing explicitly labeled scenario analysis.

#### P15. Correct the refrigerant movement rule

**Location:** §22.2 ADR-SCRAP-02, line 2449; FWASTE-REF-846. **Severity/confidence:** P1, definite overstatement of the federal rule.

The plan says refrigerant recovery precedes “any white-goods move.” EPA expressly describes household refrigerators and similar appliances entering the waste stream with refrigerant intact. The final person in the disposal chain must ensure recovery before final disposal, with evidence if an upstream party performed the recovery. Local pickup requirements can be stricter, but that is a separate rule. [P-S04]

**Revision:** Model intact collection/transport, storage, recovery, verification, shredding/dismantling, and final disposal as distinct operations. Attach the recovery prerequisite to the operations and jurisdictions that require it. Keep recovery evidence and chain-of-custody requirements; do not require a nonexistent recovery event just to move an intact refrigerator to the facility that performs recovery.

**Acceptance test:** Intact transport to an authorized recovery operation is admitted under the applicable rule pack; final disposal without recovery evidence is refused; an explicitly stricter municipal pickup rule changes only that pickup decision.

#### P16. Make billing requirements specific to clause type

**Location:** §15.3 ADR-CUST-02; FWASTE-REF-144/175; §15.4 `ClauseKind`. **Severity/confidence:** P1, definite overbroad invariant.

“No fee is computed … without clause + index + formula” blocks legitimate fixed rates and fixed-dollar charges that have no external index. An own-cost map is useful for profitability and cost-basket clauses, but a fixed CPI escalator can be evaluated under its contract even if the operator's own-cost map is missing. Disallowing that computation confuses contractual calculation with a recommendation about its economic adequacy.

**Revision:** Define evidence requirements by clause kind. A fixed charge requires rate, basis, effective dates, and applicable service evidence; an indexed charge additionally requires the stated index edition/lag/base and formula; an own-cost recovery charge requires its documented cost map. Distinguish “calculable contractual amount,” “disputed entitlement,” and “economic recommendation.” Preserve the plan's refusal to assert legal entitlement.

**Acceptance test:** A fixed $20 pull fee evaluates without an index; a CPI-linked fee refuses when its required reference series is missing; an own-cost surcharge refuses without its own-cost support.

#### P17. Test the queue ladder over its intended decision domain

**Location:** §20.3–20.5; GATE-XFER-02; KA-26–29. **Severity/confidence:** P1, validation gap.

One arrival tape on which an hourly fluid approximation and DES rank one staggering decision the same way does not establish that the approximation preserves rankings for a station class. The decision can flip with finite floor storage, trailer starvation, parallel-bay breakdowns, scale/tipping tandem queues, timed closures, and correlated route arrivals. These are precisely the boundary events the route model needs.

**Revision:** Define a station-class support envelope and compare the reduced model over a matrix of arrival concentration, service variability, servers, storage, outbound capacity, and disruption. Certify a decision-error or regret bound, including wrong-sign frequency, rather than just rank agreement on one tape. Retain fluid models for aggregate screening and promote individual decisions when the error bound can change the choice.

**Acceptance test:** Include a case with low average utilization but a severe end-of-day burst, another with an empty trailer pool, and another with tipping-floor storage full. At least one must invalidate the fluid approximation or trigger promotion for a stated reason.

#### P18. Specify fleet energy infrastructure as a shared resource

**Location:** §§18–20; `Powertrain::Bev { kwh }`; FWASTE-REF-842; PX-WST-44. **Severity/confidence:** P1, specification gap.

Per-route energy feasibility is necessary but not sufficient. Several BEVs can each have enough nominal battery capacity while the depot cannot recharge them before the next shift. CNG compression or fueling queues can similarly bind. Payload changes as equipment mass and fuel vary, and range depends on stop/start duty, auxiliary loads, temperature, grade, and battery condition.

**Revision:** Add depot power/fueling capacity calendars, charging/fueling reservations, transformer/interconnection lead time, demand charges, degradation, and usable-energy state. Reuse the fleet reliability and transfer queue machinery. Keep this a reduced engineering model with explicit support, rather than requiring detailed electrochemistry before a fleet choice can be analyzed.

**Acceptance test:** Individually feasible routes become jointly infeasible under a charger outage; the optimizer can stagger, substitute, or rent capacity. Infrastructure capex and operating cost appear once in the consolidated ledger.

### C. Recovery, gas, water, and liability tails

#### P19. Separate gas generation, gas collection, methane destruction, and saleable RNG observations

**Location:** §26.3 ADR-LFG-01/02/05; GATE-LFG-02; §38 plume use. **Severity/confidence:** P0 for calibration credibility, specification gap.

The plan recognizes that three to five years may not identify k and L0, but the required observation model is still missing. Recovered methane is approximately collection efficiency times generated methane; it is not generated methane. In an old, steady-input landfill, recovered flow can identify something close to `CE × L0 × R` while saying little about k. A change in wellfield operation can look like a change in decomposition. Surface concentration surveys are not whole-site flux measurements, and a detected plume is not total annual emissions or collection efficiency.

EPA itself distinguishes modeled generation, measured recovery, estimated collection efficiency, oxidation, and destruction in Subpart HH. [P-S05]

**Revision:** Add typed observation operators for recovered gas, methane fraction, flare inlet, upgrader feed, saleable gas, flux measurements, surface concentrations, and model-derived reported emissions. Include collection-system history and operating covariates as latent/explanatory variables. Report identifiability of economically relevant predictions, not only parameters. Do not calibrate a physical model against an agency model's derived output as if it were independent measurement.

**Acceptance test:** Two worlds with identical metered recovery but different generation/collection efficiency remain nonidentified without additional observations. A wellfield expansion changes recovery without falsely changing L0. An instantaneous plume observation cannot directly become an annual generated-gas measurement.

#### P20. Add a reduced gas-processing and offtake network

**Location:** §26 end-use/attribute model; §47 LFG/RNG pack family. **Severity/confidence:** P1, material economic omission.

FOD gas plus a scalar collection efficiency does not determine saleable RNG or electricity. Upgrading removes contaminants and can lose methane; parasitic electricity, treatment uptime, inlet composition, pipeline specifications, minimum/maximum flow, and interconnection capacity alter the choice. EPA's RNG flow tool explicitly notes that adjusting the wellfield to satisfy nitrogen specifications can change collected flow. [P-S06] EPA's gas-processing description also distinguishes primary/secondary/advanced treatment and tail gas routing. [P-S07]

**Revision:** Add a modular mass/energy process network with feed quality, recoveries, methane slip, treatment capacity, uptime, parasitic loads, off-spec routing, and offtake constraints. Separate feed methane, sold methane, flared methane, vented methane, and destroyed methane. Associate attributes with eligible measured outputs and ownership/retirement events, not just a gross gas price path. Direct medium-Btu use and combined heat/power are useful options in addition to flare, electricity, and pipeline RNG.

**Acceptance test:** A high-volume/high-nitrogen gas case ranks differently from a smaller cleaner feed; loss of pipeline acceptance diverts gas to the permitted fallback without inventing sales or attributes. A plant's larger nameplate rating alone cannot increase gas recovery.

#### P21. Give leachate storage and hydraulic constraints a time-dependent state

**Location:** §27.1–27.4; KA-12/13; `WaterBalance`. **Severity/confidence:** P1, major decision-support gap.

Annual rainfall times area times an infiltration factor is a useful screen for average hauling cost. It cannot size storage, predict overflow during a storm, or demonstrate that liner head remains below a limit. The constant-flux Giroud fixture is conditional on its assumed flux and drainage geometry; clogging is not the only possible reason for excessive head. A pump outage or concentrated inflow can also matter.

**Revision:** Add explicit water stocks and a transient reduced balance: precipitation/snowmelt, runoff/run-on, infiltration, storage, evapotranspiration, waste moisture release, drainage, recirculation, pumping, treatment, and hauling. Model permitted storage capacity and outage/haul constraints. Keep solute mass separate from water volume so concentration and load-based outlet constraints are evaluated correctly. Link climate paths to the same paths used by routes, working-face access, and power.

**Acceptance test:** Two years with equal annual rainfall but different storm clustering have equal approximate annual volume and different peak storage/head risks. A blocked outlet or pump outage changes feasible hauling/storage policy without changing the assumed annual rainfall.

#### P22. Separate financial assurance, accounting provisions, and economic liabilities

**Location:** §28; §§33/49 interfaces; KAT-W2. **Severity/confidence:** P0 for financing/capital allocation, missing contract.

The plan has all three concepts but does not yet provide a strong enough boundary between them. Regulatory financial assurance is not simply the discounted accounting ARO or the economic continuation PV. The federal closure estimate is a current-dollar estimate of third-party closure at the most expensive applicable extent of open area, with annual inflation adjustments. [P-S08] Post-closure obligations are state-adjustable and include maintenance and monitoring; a calendar period does not itself prove that all physical liabilities cease. [P-S09]

**Revision:** Maintain distinct records for (1) the applicable regulatory assurance amount and covered obligations; (2) GAAP/IFRS provision layers; (3) economic future cash-flow distribution; and (4) the instruments and collateral that fund/secure them. Use the same underlying operating facts where appropriate, but expose explicit reconciliations instead of equating the amounts. A LOC fee is cash; restricted collateral also consumes liquidity; a trust contribution is an asset transfer plus liquidity restriction, not necessarily an immediate economic expense.

**Acceptance test:** A cash-poor company with positive NPV fails a collateral requirement. Progressive closure lowers maximum exposed area and therefore can alter assurance requirements separately from its accounting accretion. A 30-year regulatory default does not forcibly truncate a supported longer physical cost path.

#### P23. Make liability-tail outcomes depend on the policy's physical state

**Location:** §28.2; §42 terminal stock; PX-WST-12/33. **Severity/confidence:** P1, specification gap.

A sealed evaluator prevents an agent from editing its own valuation, which is good. It must nevertheless be a function of state resulting from the agent's actions. Cap timing, liquid management, accepted material, gas-system condition, and financial assurance affect the future. A preselected sealed PV attached only to a site would leave the decisive cross-period consequences outside the score. Conversely marking every deferred maintenance item at full replacement cost can punish economically rational maintenance timing.

**Revision:** Seal the evaluator's parameters and independent continuation policy, not its response to physical state. Compute future costs from the resulting state under a declared continuation model and material uncertainty family. Include abrupt loss of an outlet, long-lived corrective action, institutional-control costs, and tail extension when supported. Tie condition marks to future loss/repair/replacement economics rather than an automatic full replacement charge.

**Acceptance test:** Two policies with equal terminal cash and nominal airspace but different cover/gas/leachate condition have different tails for an independently demonstrable reason. A one-day justified maintenance delay does not get the same penalty as irreversibly damaging the asset.

#### P24. Preserve an honest path through unavoidable incidents and infeasible obligations

**Location:** §29.2; GATE-OBL-01/02; §43 admission. **Severity/confidence:** P1, operational specification gap.

“Never admit an action that breaches an obligation” works for elective violations but is incomplete when an exogenous storm, outage, labor stoppage, or newly observed condition has already made perfect compliance impossible. Rejecting every action does not restore feasibility. The plan correctly makes hazards state-conditioned; call only the underlying random shocks exogenous, not the complete incident distribution.

**Revision:** Represent existing breaches, newly unavoidable conflicts, authorized emergency exceptions, response obligations, and recovery actions explicitly. Admission checks must preserve lawful/authorized response options and prevent an agent from concealing the breach or exploiting infeasibility to end the episode. Use a lexicographic recovery objective within the applicable constraints; do not turn harm into a freely tradable price.

**Acceptance test:** A facility loses its only outlet and cannot meet all previously scheduled services. The simulator records the incident, refuses fictitious compliance, permits supported emergency mitigation, and carries consequences forward. No-op or episode abandonment cannot erase the liabilities.

#### P25. Expand organics and C&D beyond static diversion edges when comparing operating technologies

**Location:** §23; §47.4. **Severity/confidence:** P2, high-value extension, not a criticism of the explicitly limited M2 scope.

The plan is candid that these streams did not receive the same domain analysis. A custody edge is sufficient to prevent diverted DOC from remaining in the landfill. It is insufficient to decide compost versus AD, co-digestion feed acceptance, or a recovery plant's throughput. Those choices depend on residence time, input quality, inhibition, output contamination, water handling, storage, and actual outlets. EPA describes digestate as both solid and liquid material and identifies co-digestion as a process, not merely a price transformation. [P-S10]

**Revision:** Add process-node contracts for depackaging, contamination removal, compost curing, AD, digestate dewatering/processing, and product outlets. Preserve C/N/P, water, solids, and relevant contaminant loads through these nodes. For C&D, model recovered aggregate specification, treated wood/asbestos exclusions, gypsum-bearing fines, moisture, and disposal restrictions as supported categories. A single full-physics module is unnecessary; a reduced process network can already answer valuable decisions.

**Acceptance test:** A high-BMP input can be economically inferior after contamination removal or inhibitor limits. A material diversion can reduce landfill gas while increasing residual disposal or water treatment cost, and the full network reflects both effects.

#### P26. Model battery/fire controls as decisions with physical consequences

**Location:** §21 MRF; §29 incidents; §47 e-waste/battery hazard flags; PX-WST-42. **Severity/confidence:** P2, useful ambitious extension.

The plan already includes a fire drill and battery hazard categories. Connect them to source separation, detection, reject handling, stockpile age/geometry, shutdown duration, spare processing capacity, and insurer/permit conditions. A categorical flag alone cannot compare a detection investment or storage practice. EPA documents battery fires across MRFs, transport facilities, landfills, and scrap/electronics sites; its sample is incomplete and must not be treated as a calibrated national hazard rate. [P-S11]

**Revision:** Use an explicit causal hazard model with uncertain rates and common-cause dependence, then evaluate prevention, detection, containment, and resilience separately. Record avoided expected business interruption only under the sealed causal model and expose its sensitivity.

**Acceptance test:** A detection device changes the mechanism it actually affects; it cannot reduce every kind of fire. A low-frequency/high-severity uncertainty band can trigger an information or resilience recommendation rather than a spurious precise ROI.

#### P27. Complete the Canadian methane rule's applicability and policy clock

**Location:** §40.1/40.2; §29 obligation packs. **Severity/confidence:** P1, materially incomplete legal synopsis.

The final regulation number and 2025-12-12 registration date are correct. But the summary “664 t open / 1,000 t closed; 98% destruction; annual report June 1” leaves out decision-changing applicability, exceptions, and start dates. The rule first screens waste-in-place/intake conditions and exclusions. Control obligations phase in according to methane generation, existing recovery infrastructure, and other conditions; major initial dates are 2028, 2029, and 2035. The regulation lists several permitted destruction/use devices; the 98% criterion is not a universal standalone replacement for those specific device provisions. [S12, S13]

**Revision:** Compile separate predicates for base applicability, annual assessment, control applicability, phased effective date, portion-level exceptions, registered offset projects, device-specific requirements, monitoring, and cessation. Distinguish modeled methane generation used by the rule from actual physical emissions. Keep a source edition and interpretation record on every predicate.

**Acceptance test:** Two equally emitting sites with different waste-in-place or recovery-system histories can have different applicable obligations/dates. A sub-1,000-t open landfill that later closes follows the stated cessation/phase-in rule rather than a simplistic threshold flag.

### D. Ambition-increasing additions enabled by these repairs

#### P28. Create a whole-enterprise material transformation network

Connect collection choices, source separation, container design, transfer, MRF partitions, organics processing, landfill placement, gas, and water through one compositional material ledger. Allow a decision to change the feed of every downstream operation. The hard problem worth solving is often “Where should this uncertain-quality stream go, under capacity, contract, environmental, and future-airspace constraints?” rather than “Which isolated operation has the best static margin?”

A strong flagship is a mixed food/packaging stream whose collection redesign changes contamination, MRF recovery, AD yield, digestate outlets, residual airspace, gas potential, and customer price simultaneously. Require a full incremental cash and physical balance with no duplicated credit. This adds capability directly to the existing architecture rather than creating an unrelated product.

#### P29. Turn measurement planning into controlled operating experiments

The plan's VOI machinery becomes much more valuable if it can design informative changes: alternating compactor passes on comparable lifts, randomized contamination feedback, paired route changes, staged wellfield adjustments, or structured buyer-quality trials. Observational regressions of mix against survey volume can be confounded by weather, crew, cover, cell age, and compaction effort. A controlled, supported experiment can distinguish those effects much more efficiently.

Give every experimental design an estimand, intervention, interference boundary, measurement plan, stopping rule, and operational constraint. Keep any real-world changes external and human-operated, consistent with the plan's read-only scope. Test whether the proposed experiment actually resolves a decision-relevant ambiguity, including cases where it does not.

#### P30. Add shared weather and disruption scenarios across subsystems

The plan mentions wet-weather access, disasters, common fleet shocks, and leachate; those should not be sampled independently. One storm can delay routes, flood a working face, increase liquid storage, disrupt power, interrupt rail, and generate debris. Independent subsystem draws can make resilience investments appear far less valuable than they are under a coherent disturbance.

Create a `ScenarioField` or equivalent that supplies spatially correlated weather and disruption paths to all affected modules, with versioned climate/forecast assumptions. An enterprise resilience policy can then reserve disposal/outlet capacity, stage equipment, protect inventories, and change routing. The gate should compare coherent joint scenarios with an intentionally independent ablation and report exactly which decisions differ.

#### P31. Optimize capacity rights and recovery commitments as a physical portfolio

The existing capital program and contract nodes can be extended to contingent access rights: guaranteed emergency disposal, rail slots, transfer throughput, leachate outlets, processing capacity, and seasonal product offtake. Those rights are often more useful than owning an additional asset. Model their actual deliverability under the same regional shocks; a promise from an equally disrupted counterparty is not reliable reserve capacity.

A benchmark could show when a modest standby outlet contract dominates extra on-site storage, and when common-cause outage makes the contract ineffective. This creates a practical bridge between the national disposal twin and operator decisions while remaining grounded in concrete physical quantities and contract clauses.

### Physical operations source register

P-S01. EPA, *Advancing Sustainable Materials Management: 2018 Fact Sheet*, Figure 4; and detailed tables Figure 14. Composition includes Other 2.9%; generated and landfilled mixes differ. <https://www.epa.gov/sites/default/files/2021-01/documents/2018_ff_fact_sheet_dec_2020_fnl_508.pdf>; <https://www.epa.gov/sites/default/files/2021-01/documents/2018_tables_and_figures_dec_2020_fnl_508.pdf>.

P-S02. FHWA, *Bridge Formula Weights*. Gross, axle, tandem, and axle-spacing restrictions are distinct. <https://ops.fhwa.dot.gov/freight/publications/brdg_frm_wghts/index.htm>.

P-S03. FMCSA, *Summary of Hours of Service Regulations*. Different driving/duty limits and short-haul return/radius requirements. <https://www.fmcsa.dot.gov/regulations/hours-service/summary-hours-service-regulations>.

P-S04. EPA, *Stationary Refrigeration Safe Disposal Requirements*. Intact refrigerant-bearing appliances may enter the waste stream; final disposer ensures recovery. <https://www.epa.gov/section608/stationary-refrigeration-safe-disposal-requirements>. Related EPA explanation: <https://www.epa.gov/section608/appliance-disposal>.

P-S05. EPA, *Subpart HH – Municipal Solid Waste Landfills*. Generation, recovery, collection efficiency, oxidation, and destruction have distinct roles. <https://www.epa.gov/ghgreporting/subpart-hh-municipal-solid-waste-landfills>.

P-S06. EPA, *Renewable Natural Gas Flow Rate Estimation Tool*. Wellfield adjustments for nitrogen specifications can alter gas flow. <https://www.epa.gov/lmop/renewable-natural-gas-flow-rate-estimation-tool>.

P-S07. EPA, *Basic Information about Landfill Gas*. Treatment stages, impurities, compression, and tail gas. <https://www.epa.gov/lmop/basic-information-about-landfill-gas>. More technical source: <https://www.epa.gov/lmop/landfill-gas-energy-project-development-handbook>.

P-S08. eCFR, 40 CFR 258.71, *Financial assurance for closure*. Current-dollar third-party maximum closure estimate and annual inflation. <https://www.ecfr.gov/current/title-40/chapter-I/subchapter-I/part-258/subpart-G/section-258.71>.

P-S09. eCFR, 40 CFR 258.61, *Post-closure care requirements*. State-adjustable period, maintenance and monitoring, and release certification. <https://www.ecfr.gov/current/title-40/chapter-I/subchapter-I/part-258/subpart-F/section-258.61>.

P-S10. EPA, *Basic Information about Anaerobic Digestion*. Co-digestion, biogas, and liquid/solid digestate products. <https://www.epa.gov/anaerobic-digestion/basic-information-about-anaerobic-digestion>. Operator guide for inhibitory feed constituents: <https://nepis.epa.gov/Exe/ZyPURL.cgi?Dockey=P1010C3D.TXT>.

P-S11. EPA, *An Analysis of Lithium-ion Battery Fires in Waste Management and Recycling* (2021). Its incident set is explicitly incomplete/non-random. <https://www.epa.gov/system/files/documents/2021-08/lithium-ion-battery-report-update-7.01_508.pdf>.

P-S12. Justice Canada, final *Landfill Methane Regulations*, SOR/2025-279. <https://lois-laws.justice.gc.ca/eng/regulations/SOR-2025-279/FullText.html>.

P-S13. ECCC official explanation and Canada Gazette final regulation/impact analysis. <https://www.canada.ca/en/environment-climate-change/services/managing-reducing-waste/municipal-solid/waste-greenhouse-gases-canada-actions/landfill-methane-regulations.html>; <https://gazette.gc.ca/rp-pr/p2/2025/2025-12-31/html/sor-dors279-eng.html>.

---

## Detailed review: architecture, evidence, data, and dependencies

The strongest parts of the plan should remain: pure domain kernels; explicit observation operators; separation of reported quantities from authority defaults; no point-estimate substitution for unidentified quantities; process isolation for incompatible substrate versions; no automatic promotion of simulation results into operational authority; explicit uncertainty in airspace; and the insistence on verifier-produced evidence. The revisions below turn those commitments into operational contracts.

“Defect” denotes a demonstrated arithmetic, serialization, or internal semantic error. “Specification gap” denotes an important behavior not fixed sufficiently by the current design; it does not allege a bug in nonexistent implementation.

### A01. Repair the exact-unit contract before making it a foundational invariant

**Location:** §9.2–9.4, lines 1065–1156; GATE-CORE-01; Appendix D.1.  
**Priority:** P0. **Confidence:** certain arithmetic defect.

The international-pound and short-ton conversion constants are correct, but “every ticket in lb, kg, st or t is exactly representable” by integer micrograms is not true without a declared resolution domain. A ticket carrying 0.01 lb represents exactly 4,535,923.7 micrograms. Integer micrograms cannot store it exactly. Similarly, dividing one integer microgram among three equal components requires either an allocation policy or exact rational intermediates.

Five further corrections are straightforward:

- The positive i128 limit corresponds to approximately 1.7014 × 10^26 metric tonnes, not 10^23 tonnes.
- One cubic yard is exactly 0.764554857984 cubic metres; 0.764554858 is a rounded display value.
- 1 tonne = 1.10231131 short tons is rounded, not an exact identity. The exact conversion should remain a rational ratio.
- “100 st/cy-equivalent at 3,203.69 ft³/st” is a dimensional transcription error. §47 correctly gives the intended gas-yield conversion: 100 m³/Mg ≈ 3,203.69 ft³/short ton.
- The comment “µm³-scaled integer” beside m3_micro is ambiguous by a factor of 10^12: 10^-6 m³ and (10^-6 m)^3 are different quantities.

**Revision:** Retain the original decimal literal, unit, source resolution, and exact rational conversion. Specify an admissible set of source resolutions for integer custody storage. If conversion cannot be exact in the custody quantum, either refuse that representation or retain a separately typed numerical rounding residual. Keep numerical allocation residuals distinct from physical measurement residuals. Use checked arithmetic and explicit rounding policies for divisions, conversion to book-currency minor units, and prorating.

**Why:** The aim of “zero numerical drift” is excellent, but its proof must specify the number system. A million random integers will not detect a claim that fails on a valid decimal input.

**Acceptance:** Include 0.01 lb; nonintegral fractional micrograms; maximum values and multiplication overflow; cubic-yard round-trips; rational three-way allocation; negative correction entries; and cross-currency rounding. Exact tests must cover the declared input domain, with explicit rejection outside it.

### A02. Make the i128 wire format lossless across CLI, MCP, JSON, and reports

**Location:** §9.4; §44 envelope; Appendix H.  
**Priority:** P0. **Confidence:** specification gap with a direct counterexample.

A correct integer kernel can lose precision at its first JSON boundary. RFC 8259 identifies the interoperable exact integer range around ±(2^53−1). National custody totals easily exceed it in micrograms. Even 10,000 tonnes equals 10^16 micrograms. A JavaScript consumer can silently erase a one-microgram difference despite receiving a valid JSON number.

**Revision:** Serialize exact quantities as canonical decimal strings inside typed objects, for example amount plus quantum plus unit/basis. Do the same for i128 money and exact rational numerators/denominators. Define canonical signs, zero, decimal scales, key order, duplicate-key rejection, Unicode normalization where relevant, and treatment of nonfinite floats. Hash canonical semantic encodings, not arbitrary pretty JSON. A human display representation may be rounded; its exact underlying quantity must remain separately available.

**Acceptance:** Round-trip 2^53−1, 2^53, 2^53+1, i128 extrema, mixed-unit tickets, and very small adjustments through a Rust producer, ordinary JavaScript JSON consumer, MCP projection, and offline verifier. Mutation of a rounded display must not alter the canonical quantity.

**Primary source:** RFC 8259 §6, <https://www.rfc-editor.org/rfc/rfc8259.html>.

### A03. Fix the False serialization sketch: it currently emits null

**Location:** §12.3, lines 1404–1418.  
**Priority:** P0. **Confidence:** definite Rust/Serde behavior.

The sketch `#[derive(Serialize)] pub struct False;` does not serialize as JSON false. A Serde unit struct serializes as null under serde_json. The nearby comment asserts behavior the code does not provide.

**Revision:** Implement Serialize explicitly using serialize_bool(false). If the type is deserialized anywhere, reject true, null, missing required fields, and nonboolean values; do not permit a generic permissive deserializer to recreate authority flags. Add JSON schema constraints requiring const:false on all eight fields. Keep the no-claim vocabulary separate from actual authorization capabilities.

**Why:** A compile-fail test showing that the Rust type cannot contain true will pass while the external contract is still wrong. The receiving system sees wire bytes, not Rust type intent.

**Acceptance:** Exact JSON golden tests must show eight false booleans, and negative decoder tests must reject null and true. Also verify that wording guards are presentation aids, never the boundary enforcing authority.

**Primary sources:** <https://serde.rs/impl-serializer.html>; serde_json serializer implementation <https://docs.rs/serde_json/latest/src/serde_json/value/ser.rs.html>.

### A04. Separate set intersection from statistical evidence fusion

**Location:** §8.3–8.4; §37.2–37.5; §38.3.  
**Priority:** P0. **Confidence:** mathematical specification defect.

The plan thoughtfully distinguishes exact enclosures, partial identification, and assumed uncertainty sets. It nevertheless makes intersection the universal method-combination operation and makes nonempty intersections plus source counts a principal route to DecisionGrade. Those rules need a stronger contract.

If three methods independently produce 95% confidence intervals, their intersection covers the true value with probability 0.95^3 = 85.7375%, not 95%. Dependence changes that calculation; it does not restore an automatic guarantee. Intersecting physical admissibility sets is legitimate when all their assumptions hold. Intersecting confidence, credible, prediction, and judgement bands has different semantics. An empty intersection can be a diagnostic of disagreement without being a logical proof that the world is inconsistent; the plan already partly acknowledges this caveat and should encode it.

**Revision:** Add a SetSemantics object: target parameter, uncertainty interpretation, nominal coverage, population, conditioning information, assumption-set identity, and dependence model. Permit guaranteed intersection only for jointly valid constraint sets. Statistical combination must name a fusion procedure and its calibration evidence. Keep all original members. Separate “incompatibility diagnostic” from “hard infeasibility under shared assumptions.” Replace source-count-only DecisionGrade with decision-specific loss/coverage requirements.

**Acceptance:** Independent and perfectly correlated 95% fixtures, copied-source fixtures, incompatible measurands, partially overlapping assumptions, and deliberately overwide bands. A method cannot become DecisionGrade merely by adding a second correlated report or increasing interval width.

### A05. Define uncertainty ancestry at the observation-event level

**Location:** ADR-CLAIM-04; ClaimRecord/EvidenceRelations; §37.3 noncircular validation.  
**Priority:** P0. **Confidence:** substantive specification gap.

“One validated uncertainty root” is the right intention, but neither the joint support representation nor its projection rules are specified. Reporter and submission identity are insufficient independence tests. An operator survey can be repeated in a state report, a permit filing, and a corporate filing; these may have different publishers and submission identifiers yet share the same measurement error.

**Revision:** Give primary observation events, transformations, shared calibration parameters, and common source documents stable ancestry identities. Attach dependency edges and explicit common-mode errors to method members. Derived claims inherit both restrictions and uncertainty ancestry. Evidence class is not a ladder: exact arithmetic on an assumed input remains assumption-dependent. Structural alternatives should be mutually exclusive or combinable only under explicit rules, not treated as independent coordinates of a Cartesian box.

**Why:** Incorrect independence creates precisely the narrow, authoritative-looking intervals the plan is intended to prevent. It also enables a Derived wrapper to obscure Synthetic or restricted ancestry unless propagation rules are executable.

**Acceptance:** Three differently published copies of one survey must count as one observation lineage. A density latent shared between airspace, life, and gas must be perturbed once in a decision comparison. Unsupported dependence must widen or withhold the decision claim, not quietly default to independence.

### A06. Split epistemic status into orthogonal dimensions and repair missing-data inference

**Location:** §8.3–8.4; KnowledgeState; A0–A4; §37 CoverageIndicator.  
**Priority:** P1, with the GHGRP inference correction P0. **Confidence:** clear semantic gap.

Known, stale, conflicted, redacted, and estimated are not mutually exclusive states. A reported quantity can be both stale and conflicted; a precisely known record can be redacted for a particular viewer. A single enum forces information loss or arbitrary precedence. “Actual tipping fees” are not inherently NotObservable: they may be observed in a tenant’s contract or invoice while unavailable in the public lane.

The statement that absence from GHGRP means “below the threshold or exempt” is too strong. A missing row can also arise from a join failure, an unmirrored vintage, delayed publication, reporting cessation under specific rules, or other missingness. Moreover, the HH applicability trigger concerns methane generation, not simply actual emitted methane. EPA explicitly distinguishes generation from collected/destroyed gas.

**Revision:** Separate availability, freshness, consistency, visibility, and estimation status. Make absence scoped to a source, vintage, search effort, and applicability hypothesis. Use ConfirmedCensored only when applicability and threshold evidence support it; otherwise use MissingUnknown or Unmatched. Keep reporting applicability separate from a naive Boolean sub_threshold.

**Acceptance:** Missing facility identity, missing vintage, exempt facility, actual below-threshold generation, and a stale/conflicted/redacted report all remain distinguishable. No absent row creates a quantitative upper bound without supporting applicability evidence.

**Primary source:** <https://www.epa.gov/ghgreporting/subpart-hh-information-sheet>; <https://www.epa.gov/ghgreporting/subpart-hh-municipal-solid-waste-landfills>.

### A07. Freeze forecasts without freezing erroneous ground truth forever

**Location:** §11.2, especially ADR-FCST-02.  
**Priority:** P1. **Confidence:** conceptual correction.

The claim that scoring against a later data revision necessarily rewards hindsight is wrong if the forecast itself and its evidence cut were frozen before resolution. There are two different targets: what the first release will say, and what the final or specified later vintage will estimate. Both can be valid prospective forecasting problems.

**Revision:** Register the target vintage or finalization rule in advance. Preserve the forecast unchanged. Store first-release and later-vintage scores separately, with a revision ledger explaining the differences. Forbid rerunning the model or recalibrating it with future information; do not forbid evaluating an unchanged forecast against corrected truth. Declare resolution delay, late publication, unresolved/censored outcomes, and revision windows explicitly.

**Why:** Otherwise a model forecasting the eventual corrected value can be permanently penalized for an administrative reporting error, and the accuracy claim becomes accuracy at predicting first-release bureaucracy rather than the physical or economic target.

**Acceptance:** An ex ante frozen forecast is scored against first and corrected releases without changing its inputs. Re-running the model after the correction is rejected as a new forecast or labeled backtest. The leaderboard never mixes vintage targets.

### A08. State exactly what a local time witness proves

**Location:** §11.4 OPEN-FCST-1; §13 journal; SourceSnapshot known_from.  
**Priority:** P1. **Confidence:** specification gap.

A monotonic local counter and locally signed hash chain establish ordering and tamper evidence relative to a known checkpoint. They do not, by themselves, prove that a forecast existed before an external real-world outcome. A local operator can construct an entire chain later and backdate its human-readable timestamps.

**Revision:** Type witness strength: LocalSequence, OperatorAttested, IndependentlyWitnessedBefore, and optionally MultiWitness. Distinguish event time, source publication time, retrieval time, and journal commit sequence. Public prospective claims require a pre-outcome independently witnessed commitment; local-only evidence can still support simulation/backtest ordering. This does not require making external timestamping mandatory for every internal operation.

**Acceptance:** Restore an old filesystem image, roll the host wall clock backward, recreate a signed local chain, and attempt a prospective claim. It must remain local-attested. A trusted external checkpoint should establish only the bound it actually proves.

### A09. Distinguish request identity, payload identity, and admission state

**Location:** §13.2–13.3 EffectKey; §43.2 joint admission.  
**Priority:** P0. **Confidence:** missing operational contract, not an implemented bug.

Hashing intent and admission context can implement idempotency only after the stability of both terms is defined. If context includes a refreshed state version, a retry after an uncertain commit can receive a new key and duplicate an effect. If all identical business intents share a key, two legitimate repeated lifts or identical recurring charges can collapse into one.

**Revision:** Use three distinct concepts: a stable logical operation/occurrence ID assigned before effects; a canonical payload digest; and an expected state/version used for admission. A retry reuses the occurrence ID and payload digest. A new real occurrence gets a new ID even when its payload is identical. Reuse with different payload is a conflict. Decide how status-query authorization behaves after a mandate expires or is revoked, without leaking receipts.

**Acceptance:** Same request after lost ACK; same request after unrelated state change; identical payload for two distinct scheduled lifts; reused ID with changed payload; concurrent duplicate submissions; expired authorization followed by an authorized status lookup. Each has one precise expected result.

### A10. Expand atomic admission into a crash-consistency protocol

**Location:** §13; §35.2; §43.2; GATE-LEDGER-01 and GATE-AUTH-02.  
**Priority:** P0. **Confidence:** implementation-critical specification gap.

The plan already requires atomic joint admission; that should not be criticized as missing. What is missing is the persistence protocol that makes it true across process crash and storage failure. The invariant “no effect without a journal entry” does not say when CAS objects become durable, when journal publication becomes visible, or how a stale writer is fenced.

**Revision:** Specify a state machine: prepare immutable payloads; durably persist payloads and required directory metadata; acquire/fence the company cell; read the current prefix and authorization; validate the complete joint transition; publish exactly one commit record containing prior/new state roots and request identity; acknowledge only after the chosen durability boundary. Recovery validates a committed prefix and ignores/reclaims uncommitted payloads. Specify single-host versus remote filesystem assumptions. For FA workers, use a durable outbox/request status protocol; local and external commits cannot be made atomic merely by hashing a request.

**Acceptance:** Crash at every persistence boundary, full disk, torn tail, truncated CAS payload, duplicate writers, stale lease, rename failure, fsync failure, worker commit followed by parent crash, and status query during recovery. Preserve the existing lost-ACK case, but do not treat it as a complete durability proof.

**Sibling evidence:** FrankenAggregates ledger source explicitly distinguishes synced immutable puts from qualified durable business commits; use its fenced-cell contracts as a concrete review input rather than copying only the headline pattern.

### A11. Version canonical semantics, not just bytes

**Location:** §13 CAS/replay; §36 SourceSnapshot; §47 sidecar; Appendix H registry generation.  
**Priority:** P1. **Confidence:** specification gap.

The same source bytes interpreted by a changed parser, equation implementation, unit rule, timezone database, or accounting policy can produce different semantics. Current records mention some parser and toolchain versions, but the identity of the whole derivation is not fully closed.

**Revision:** Define a semantic manifest containing schema version, canonical encoding, parser/dialect versions, unit-registry version, formula/model version, policy/rule-pack edition, calendar/timezone rules, dependency closure, and evaluator version. Journal corrections and schema migrations are append-only transformations with their own provenance. Never re-interpret historical committed bytes under a new schema without an explicit migration record. Domain-separate hashes by artifact kind and format version.

**Acceptance:** Change only a parser’s unit interpretation or duplicate-row rule while leaving source bytes unchanged: the derived claim and receipt must change identity. Old receipts remain verifiable with their original semantics. Reject ambiguous unknown schema versions and duplicate JSON keys.

### A12. Resolve tolerance replay versus identical-digest replay

**Location:** ADR-LEDGER-03 and INV-LEDGER-2, lines 1461–1492.  
**Priority:** P0/P1. **Confidence:** internal contract inconsistency.

Statistical determinism is defined by seed and tolerance, yet INV-LEDGER-2 requires replay at the same determinism class to reproduce every committed digest. Numerically close outputs normally have different byte digests. Likewise, an ISA and toolchain label alone may not pin floating-point behavior if math-library versions, target features, reduction order, or compiler options differ.

**Revision:** Separate stored-artifact integrity from computational replay equivalence. Exact artifacts must reproduce identical bytes. FloatProfile must define all variables necessary for the claimed reproducibility, including deterministic reduction and tie-breaking rules. Statistical recomputation yields an equivalence certificate with prespecified distance metrics, sample budgets, and tolerances; it need not reproduce a content hash unless exact seeded execution is separately promised. Store both original and recomputed artifact identities.

**Acceptance:** A harmless one-ULP variation should behave according to the declared contract, not accidentally fail hash equality or silently pass a bitwise claim. Test different thread counts and reduction orders. Monte Carlo tolerances should not let a different distribution pass merely because its mean is similar.

### A13. Prove population completeness in addition to Merkle inclusion

**Location:** ADR-LEDGER-04; §49 monthly summaries; §50 verifier.  
**Priority:** P1. **Confidence:** gap in what the proof establishes.

A Merkle inclusion proof shows that a ticket is in a committed set. It does not show that every required ticket is present, that no ticket appears twice under different identifiers, or that the committed set is the correct accounting population.

**Revision:** Bind every summary to a census manifest: scope, evidence cut, source sequence range, canonical primary keys, record count, duplicate policy, exclusions with reasons, and reconciliation totals. Use an authenticated sum structure or independently recomputed totals where valuable. Separate “included in this fold” from “complete for this source population.” Apply the same completeness contract to national imports and analog-world generation.

**Acceptance:** Omit a valid ticket, duplicate one under an alias, move one across month boundaries, or exclude a reversal. Ordinary inclusion proofs may still verify, but completeness verification must fail. A legitimate late correction must produce a new version without changing the old population.

**Sibling direction:** The inspected FrankenMining head commit specifically concerns reconciliation to a sealed worksheet census; the broader lesson is population identity, not just item membership.

### A14. Separate the small offline verifier from the full test runner and its authority

**Location:** §§13.5, 43.2, 50.2; Appendix H.5.  
**Priority:** P1. **Confidence:** specification gap.

A std-only offline receipt checker and a tool that builds clean checkouts, invokes Cargo/oracles, runs simulation seasons, and audits all gates have very different trust and execution surfaces. Naming both fwaste-verify obscures the distinction. A digest of a verifier binary also does not prove an independent principal ran it: the author can fabricate a JSON GateRecord unless the record has authenticated origin and provenance.

**Revision:** Use a minimal verifier for bounded, deterministic proof/receipt validation, and an independently controlled gate runner for building and execution. Bind authenticated records to exact checkout, toolchain, dependency closure, input manifests, command definition, exit status, and complete logs. Trust only commands from a reviewed registry; an imported artifact must never supply an arbitrary shell command. The checker should verify runner attestations without executing them. Avoid a gate command that recursively invokes its own dispatcher unless that dispatch distinction is explicit.

**Acceptance:** Fabricated PASS records, altered logs, different checkout, hostile command strings inside imported bundles, stale runner authorization, and self-signed author evidence must not count. Good proofs must validate offline without a source checkout, network, or arbitrary subprocess execution.

**Release workflow:** Register these gates with dsr. The inspected FrankenAccounting .dsr/repos.yaml provides an existing suite-compatible pattern and explicitly excludes GitHub Actions.

### A15. Add a concrete retention, rebuild, and privacy contract for append-only storage

**Location:** INV-LEDGER-3; §32 consent/retention; §36 snapshots; §48 data lane.  
**Priority:** P1. **Confidence:** necessary operational gap.

“Journal entries are never deleted” is not yet a complete lifecycle policy for a system ingesting tenant records, evidence documents, repeated public snapshots, and large simulator traces. The plan already makes consent and retention an admission prerequisite, but leaves the technical reconciliation with append-only storage unspecified.

**Revision:** Define data classes and retention authority. Keep immutable minimal journal commitments separate from encrypted payloads, personal token mappings, replay checkpoints, and reproducible caches. Document what happens when a payload expires or a key is destroyed: the receipt may retain integrity evidence while becoming not fully reproducible. Provide reachability-aware CAS garbage collection, legal-hold handling where applicable, verified backups, restore drills, and index rebuilds from authoritative journals. Never promise full reproducibility after intentional deletion of required data.

**Acceptance:** Delete only an authorized expiring payload; verify that references become an explicit availability state and are not silently resolved from a forbidden cache. Restore a snapshot and replay to the same committed prefix. Exercise a tenant export with an expired retention lease.

### A16. Do not let candidate geometry certify its own identity match

**Location:** §36.3 Site polygon union and identity grades; §38 imagery footprints.  
**Priority:** P1. **Confidence:** concrete modeling risk.

The proposed Site polygon unions permitted footprints, land parcels, and candidate polygons. Those geometries answer different questions. A parcel may include unrelated land or adjacent facilities; a candidate polygon may itself be wrong. Using that union as an InsidePolygon identity witness can let an uncertain guess validate another uncertain guess.

**Revision:** Keep separately sourced geometry claims for actual facility footprint, permit boundary, ownership parcel, unit/cell geometry, and candidate footprint. Match against the appropriate support and retain each geometry’s uncertainty and vintage. Distinguish relations such as SamePhysicalComplex, CoversUnit, CoLocated, SameLegalEntity, and CandidateMatch. Do not treat every shared program identifier as universal equivalence. Provide reversible merge/split events and stable identities for historical queries.

**Acceptance:** Two neighboring facilities sharing owner/name tokens; a site with MSW and C&D units; a large parent parcel; duplicated regulatory IDs; an acquisition; and a wrong candidate polygon. A crosswalk can be correct at site level and invalid for unit-level mass pooling, and the API must express that difference.

### A17. Replace the single licensing ladder with dataset-version-use rights

**Location:** §36.3; §10.3/10.6; Appendix F; §48.  
**Priority:** P1. **Confidence:** verified current factual correction plus design inconsistency.

ODbL is not a noncommercial-use prohibition. The existing T4 bucket mixes genuinely restricted data, open share-alike data, and sources with permissive subsets. More specifically, current Overture documentation licenses Base, Buildings, Divisions, and Transportation under ODbL, while Places contains CDLA Permissive 2.0, Apache 2.0, and CC0 sources, and Addresses uses varied permissive sources. Current Microsoft GlobalMLBuildingFootprints README and LICENSE say CDLA Permissive 2.0. The Overture page still refers to an older Microsoft ODbL source, making versioned provenance particularly important.

The plan also both prohibits T4 from all derived stores and contemplates OSM-derived catchments with inherited restrictions. It must choose an explicit permitted architecture for each use.

**Revision:** Model copyright/database license, attribution, redistribution, derivative-database obligations, commercial-use rights, contractual access restrictions, tenant confidentiality, and export permissions as distinct fields. Apply them to exact dataset release/theme and intended transformation. Keep a conservative holding state for uncertain rights, but do not invent a factual restriction. An isolated open-road service producing attributed outputs can be a governed option; whether a particular output is a Produced Work or derived database is a use-specific determination, not a numerical tier.

**Acceptance:** Overture Places and Overture Transportation take different routes; Microsoft’s exact mirrored release retains its actual license; an ODbL-derived output cannot escape its applicable obligations; a private rate series remains private even when statistically aggregated.

**Sources:** <https://docs.overturemaps.org/attribution/>; <https://overturemaps.org/about/faq/>; <https://github.com/microsoft/GlobalMLBuildingFootprints>; <https://github.com/microsoft/GlobalMLBuildingFootprints/blob/main/LICENSE>; <https://opendatacommons.org/licenses/odbl/1-0/index.html>.

### A18. Detect semantic source drift, and keep transport failure separate from absence

**Location:** ADR-DATA-03/04; SourceSnapshot and source registry; GATE-DATA-03.  
**Priority:** P1. **Confidence:** specification gap.

Schema and row-count sentinels catch useful failures, but a source can silently switch units, redefine capacity, alter effective dates, repeat a page, or change a code table while preserving both schema and row count. Quarantining an entire source because a real facility expansion changes a distribution is also undesirable.

**Revision:** Add semantic sentinels with versioned expectations: unit/basis declarations, key uniqueness, pagination completeness, control totals, temporal coverage, sentinel records, coordinate sanity, monotonicity where physically justified, and source-to-source reconciliation. Distinguish FetchFailed, IncompleteExport, ParserIncompatible, SemanticChange, and ValidButContradictory. Retain failed raw snapshots and parser versions so an adapter repair is reproducible. A transport failure must never become “no facilities/no capacity.”

**Acceptance:** Same header with cy changed to tonnes; a repeated final page; an exactly 60,000-row truncated export; shifted column values; a legitimate expansion; and an authentic negative source figure. Each should reach the correct status rather than one generic quarantine outcome.

### A19. Specify a routing algorithm that actually supports time and vehicle constraints

**Location:** ADR-GEO-02; GATE-GEO-01.  
**Priority:** P1. **Confidence:** technical specification gap.

“Compile once into a contraction hierarchy carrying time-of-day speeds and truck restrictions” hides substantive algorithm choices. Ordinary static contraction hierarchies are not automatically correct for time-dependent travel times, turn costs, vehicle-specific forbidden edges, or temporary restrictions. A passenger-car router agreement gate can bless a truck-illegal path.

**Revision:** Separate base topology, turn-expanded legality, vehicle profile, metric customization, time dependence, and snapshot vintage. Choose a documented time-dependent hierarchy or an explicit discretized-time approximation with bounds and FIFO assumptions. Carry a witness path, not only travel-time scalar. Treat time-limited restrictions, clearance, axle/load restrictions, turn prohibitions, depot access, one-way service direction, and entrance location as independent constraints. Legal feasibility requires exact tests even when travel-time accuracy has tolerance.

**Acceptance:** Adversarial bridge, turn, gate entrance, midnight/DST, and time-window cases; cross-check against a reference router using the same vehicle legality and data snapshot. Add finite-network exact shortest-path oracles before national performance testing.

**Primary papers:** Batz et al., Time-Dependent Contraction Hierarchies, <https://doi.org/10.1137/1.9781611972894.10>; Buchhold et al., Customizable Contraction Hierarchies with Turn Costs, <https://drops.dagstuhl.de/entities/document/10.4230/OASIcs.ATMOS.2020.9>.

### A20. Make twin and remote-estimation gates resistant to trivial interval inflation

**Location:** GATE-REMOTE-01; GATE-TWIN-02/04; DecisionGrade.  
**Priority:** P1. **Confidence:** mathematical test-design gap.

A rule that DEM intervals must intersect state intervals for 70% of cases is passed trivially by returning extremely broad intervals. It measures compatibility but not useful information. The fixed 1,120/1,125 shared-ID reproduction is a good ingest regression test, but should not be read as independently established matching accuracy.

**Revision:** Evaluate coverage, interval width or a proper interval score, useful decision resolution, and population applicability together. Predeclare the subset with usable repeat epochs and report excluded-site counts. Treat shared-ID reproduction as fixture parity. Use separately adjudicated truth for false-merge and missed-merge estimates, weighted for the sample design and reported by materially different site/unit classes. Failed coverage must not be “repaired” solely by inflating all intervals until a gate passes.

**Acceptance:** A [-infinity,+infinity] estimator passes no utility gate. A deliberately narrow biased estimator fails coverage. A useful calibrated estimator must outperform a declared noninformative baseline on held-out sites or intervals. Identity mistakes involving multiple units must be sampled, not only easy name matches.

### A21. Make the dependency ledger a tested matrix, not a list of project names

**Location:** §§45–47; Appendix H.6.  
**Priority:** P1. **Confidence:** grounded in inspected repository source.

Current source supports the plan’s process boundaries. It does not support substituting “the sibling exists” for a capability qualification. At the inspected pins:

- asupersync is 0.7.0; slim-native and process features exist.
- FrankenAccounting pins asupersync 0.5.0 and has real journal/batch/period-law source.
- FrankenMining pins 0.6.2.
- FrankenSQLite main specifies asupersync 0.7.0, while its manifest expressly states that published fsqlite 0.5.1 uses 0.6.2 and that unchanged package version on main is not registry equivalence.
- FrankenSim root still has local path dependencies; its fs-matdb layer and query receipts are implemented source, and LawParameter still lacks its own uncertainty field.
- FrankenAggregates has five main workspace members at this snapshot and an implemented ledger boundary; that is not evidence that its full planned simulator is complete.

**Revision:** For each capability record exact commit/source/checksum, toolchain, target, feature set, protocol/schema version, reachable consumer command, behavioral test, fallback, and qualification expiry. Audit package IDs and source identities from cargo metadata, not merely display output from cargo tree. Make default-features=false explicit where slim stable closure is intended. Distinguish historical findings such as “zero asupersync call sites” from current repository status. Preserve out-of-process FA and material compiler boundaries unless a concrete integration gate establishes equivalence.

**Acceptance:** Reproduce the consumer binary from the locked closure; prove one runtime identity where required; exercise real cancellation and durable retry through the consumer; and separately qualify the FA or material worker protocol. Do not claim a green integration from a source read.

Commit-pinned source links appear in the repository-evidence appendix of this report.

### A22. Make a material pack plus sidecar one inseparable semantic artifact

**Location:** §47.3/47.7; REF-202; GATE-MAT-01.  
**Priority:** P1. **Confidence:** specification gap; upstream limitation verified.

The sidecar strategy is sensible. Actual FrankenSim source confirms that constitutive LawParameter currently has value and dimensions but no uncertainty field, and its query path converts Unstated uncertainty into an explicit no-claim. The danger is not that a sidecar exists; it is that consumers can accidentally evaluate the pack alone or mix sidecar versions.

**Revision:** Bind pack root, sidecar root, schema/evaluator versions, and all required foreign keys into one WasteMaterialBundle identity. Declare which fields are indispensable for each query. Missing sidecar fields must refuse, not default. “Use as an interval” in REF-202 must mean obtain justified bounds with named assumptions; wrapping an unsupported point in an invented interval is not a remedy. The 40% sidecar share can remain a maintainability signal but should not be a correctness criterion. Correctness requires complete preservation of every decision-controlling semantic field.

**Acceptance:** Swap only a sidecar, omit moisture basis, change authority purpose, substitute a solid density for bulk density, or lose a correlation/closure field. The bundle digest or query must fail. A full valid bundle must produce the same claims through both the source compiler and local reader.

### A23. State the memory-safety and release policy as an executable boundary

**Location:** §45 closures, §46 atlas, §50 verification.  
**Priority:** P1. **Confidence:** policy omission.

The plan is Rust-oriented but does not visibly state the user’s production safety and release requirements as gates. Upstream manifests also show why a blanket claim about an entire dependency graph would be misleading: asupersync and FrankenSim use deny(unsafe_code) with intentional low-level exceptions, while relevant application crates can use forbid(unsafe_code).

**Revision:** Forbid unsafe code in FrankenWaste-owned production crates. Inventory native/unsafe substrate boundaries and any C/C++ or build-time tooling by admitted dependency closure, rather than implying Rust syntax alone proves the entire stack safe. Keep numerical reference tools in the Oracle boundary. Register build/test/release jobs in dsr, explicitly excluding GitHub Actions. Treat safety and dependency policy as exact closure checks with retained receipts.

**Acceptance:** A new unsafe block in product code, an unadmitted native linked dependency, or a GitHub Actions workflow fails the relevant repository policy gate. An authorized low-level upstream runtime boundary is described accurately and reviewed rather than hidden.

### A24. Add incremental evidence-to-decision invalidation as a flagship capability

**Location:** §§8, 13, 35–38, 48.  
**Priority:** P1/P2 expansion. **Confidence:** design proposal.

The plan has rich claim ancestry and contradiction queues, but the most commercially useful next step is to make that graph executable in both directions. When a permit, survey, fuel index, landfill ownership event, or source correction arrives, the system should identify every affected decision and show which conclusions change.

**Revision:** Add an ImpactOfEvidence service: changed source → affected observation claims → affected joint uncertainty roots → recomputed feasible actions → changed decision cards → resulting company-plan branches. Rank affected decisions by avoidable loss, value of information, deadline, and reversibility. Preserve the old decision at its old evidence cut; issue a new version with a compact “why changed” proof. Cache recomputation by semantic manifests and explicitly invalidate assumptions and geometry links.

**Why this raises ambition:** FrankenWaste becomes a continuously maintained decision system rather than a large collection of meticulously documented one-time calculations. The public twin, tenant operations, material model, and agent gym reinforce one another through a single evidence graph.

**Acceptance:** Inject one capacity revision shared by two routes and a special-waste bid; only affected calculations recompute, all consequences remain traceable, and historical results stay reproducible. Inject a source correction that changes no decision: the system should explain that stability too.

### A25. Add executable counterexamples and boundary certificates to the development workflow

**Location:** §50 verification; cross-suite reuse; §§45–47.  
**Priority:** P2 expansion. **Confidence:** design proposal.

The KA and exploit corpus is a strong starting point. Extend it into a library of minimal counterexamples for each semantic boundary, with certificates that can be consumed independently of the original implementation. This makes reuse across FrankenMining, Aggregates, Waste, and Accounting more valuable without coupling their entire workspaces.

**Revision:** Maintain a source-independent contract corpus for exact units, canonical claims, bitemporal queries, population completeness, current versus historical authority, joint admission, idempotence, and irreversible uncertainty loss. Each boundary declares its witness format, positive fixtures, negative mutations, and verifier version. Prefer shared specifications and small independently qualified leaves over duplicating critical ledger/parsing code into each industry project. Export these as conformance packs and rerun them whenever dependency pins move.

**Acceptance:** A replacement parser or worker can pass the same conformance pack without linking the original implementation. A planted adapter error that preserves the solver’s internal correctness must still fail the boundary certificate.

---

## Commit-pinned repository evidence

Read through the selected GitHub connector on 2026-11-30. Source-level review only: no dependency builds or test runs were performed. GitHub then returned an authenticated API rate limit; further requests stopped. Repository head commits below are snapshots, not claims that all repository capabilities are implemented or verified.

### asupersync

Commit: 1b6db0c1fa92639d6812220dd546c2e9a2334169

- [Cargo.toml](https://github.com/Dicklesworthstone/asupersync/blob/1b6db0c1fa92639d6812220dd546c2e9a2334169/Cargo.toml)
- [src/lib.rs](https://github.com/Dicklesworthstone/asupersync/blob/1b6db0c1fa92639d6812220dd546c2e9a2334169/src/lib.rs)

### frankensim

Commit: c07a095dce9c44728911df76e56f1ebda7b7426a

- [Cargo.toml](https://github.com/Dicklesworthstone/frankensim/blob/c07a095dce9c44728911df76e56f1ebda7b7426a/Cargo.toml)
- [crates/fs-matdb/src/lib.rs](https://github.com/Dicklesworthstone/frankensim/blob/c07a095dce9c44728911df76e56f1ebda7b7426a/crates/fs-matdb/src/lib.rs)
- [crates/fs-matdb/src/cards.rs](https://github.com/Dicklesworthstone/frankensim/blob/c07a095dce9c44728911df76e56f1ebda7b7426a/crates/fs-matdb/src/cards.rs)
- [crates/fs-matdb/src/query.rs](https://github.com/Dicklesworthstone/frankensim/blob/c07a095dce9c44728911df76e56f1ebda7b7426a/crates/fs-matdb/src/query.rs)
- [crates/fs-matdb/Cargo.toml](https://github.com/Dicklesworthstone/frankensim/blob/c07a095dce9c44728911df76e56f1ebda7b7426a/crates/fs-matdb/Cargo.toml)

### frankensqlite

Commit: 96f1fd15b4615b6e251c81f7dbab58099eef482d

- [Cargo.toml](https://github.com/Dicklesworthstone/frankensqlite/blob/96f1fd15b4615b6e251c81f7dbab58099eef482d/Cargo.toml)

### franken_mining

Commit: 692983af49f2a25b585ee5abef701326082a8c07

- [Cargo.toml](https://github.com/Dicklesworthstone/franken_mining/blob/692983af49f2a25b585ee5abef701326082a8c07/Cargo.toml)
- [crates/fmine-runtime/src/lib.rs](https://github.com/Dicklesworthstone/franken_mining/blob/692983af49f2a25b585ee5abef701326082a8c07/crates/fmine-runtime/src/lib.rs)

### franken_aggregates

Commit: 654ccc4ae9004d2b2ab674868843d19d277ca486

- [Cargo.toml](https://github.com/Dicklesworthstone/franken_aggregates/blob/654ccc4ae9004d2b2ab674868843d19d277ca486/Cargo.toml)
- [crates/fquarry-ledger/src/lib.rs](https://github.com/Dicklesworthstone/franken_aggregates/blob/654ccc4ae9004d2b2ab674868843d19d277ca486/crates/fquarry-ledger/src/lib.rs)

### franken_accounting

Commit: 9ea10a6a2434bee3dd3ff580e3462d86a4fe324e

- [Cargo.toml](https://github.com/Dicklesworthstone/franken_accounting/blob/9ea10a6a2434bee3dd3ff580e3462d86a4fe324e/Cargo.toml)
- [crates/fa-journal/src/lib.rs](https://github.com/Dicklesworthstone/franken_accounting/blob/9ea10a6a2434bee3dd3ff580e3462d86a4fe324e/crates/fa-journal/src/lib.rs)
- [.dsr/repos.yaml](https://github.com/Dicklesworthstone/franken_accounting/blob/9ea10a6a2434bee3dd3ff580e3462d86a4fe324e/.dsr/repos.yaml)

### Direct observations

- Asupersync manifest is version 0.7.0. Native slim profile and process feature exist; unsafe policy is deny with explicitly permitted low-level modules, not a blanket forbid throughout the dependency. No claim of successful stable compilation was established here.
- FrankenSim root has path dependencies, including ../asupersync. fs-matdb is a real typed immutable data layer. LawParameter currently contains value and dimensions, with no uncertainty field. query.rs explicitly maps Unstated uncertainty to NumericalCertificate::no_claim and StatisticalCertificate::None. This supports the plan's sidecar/parameter-uncertainty work, rather than showing it already solved.
- FrankenSQLite main manifest says asupersync 0.7 while published fsqlite 0.5.1 uses 0.6.2 and unchanged package version on main does not mean registry equivalence. The exact source checksum matters.
- FrankenMining pins Asupersync 0.6.2. Runtime source exists; historical claim of zero call sites must remain dated to the earlier audit rather than read as current status.
- FrankenAggregates has five main workspace members at this pin and implemented ledger source exposing CAS, cell, effect, frame, journal, reservation and reservation_cell. Its source explicitly distinguishes synced immutable puts from qualified durable business commit. Do not infer the complete planned simulator is implemented.
- FrankenAccounting pins Asupersync 0.5.0 with explicit source alignment patch. Journal source exists and states atomic substrate transactions, first-committer-wins period law, immutable append-only posts, and exported batch/outcome APIs. This supports the process isolation choice. No end-to-end readiness or green build is claimed. .dsr/repos.yaml explicitly uses Doodlestein Self-Releaser and never GitHub Actions.

[E-S1]: https://fasb.org/page/PageContent?pageId=%2Fprojects%2Frecently-completed-projects%2Faccounting-for-environmental-credit-programs.html

[E-S2]: https://storage.fasb.org/ASU%202026-02.pdf

[E-S3]: https://www.epa.gov/renewable-fuel-standard/cellulosic-waiver-credits-under-renewable-fuel-standard-program

[E-S4]: https://www.ifrs.org/issued-standards/list-of-standards/ias-8-basis-of-preparation-of-financial-statements/

[E-S5]: https://sao.wa.gov/book/export/html/1075

[E-S6]: https://www.irs.gov/businesses/international-businesses/transfer-pricing-documentation-best-practices-frequently-asked-questions-faqs

[E-S7]: https://kingcounty.gov/en/dept/dnrp/waste-services/garbage-recycling-compost/solid-waste-facilities/disposal-fees

[E-S8]: https://www.ifrs.org/issued-standards/list-of-standards/ias-7-statement-of-cash-flows.html

[E-S9]: https://web.stanford.edu/~boyd/cvxbook/bv_cvxbook.pdf

[E-S10]: https://arxiv.org/abs/1811.00215

[E-S11]: https://isps.yale.edu/resource/estimating-average-causal-effects-under-general-interference-with-application-to-a-social

[E-S12]: https://arxiv.org/abs/1506.02629

[P-S01]: https://www.epa.gov/sites/default/files/2021-01/documents/2018_ff_fact_sheet_dec_2020_fnl_508.pdf

[P-S02]: https://ops.fhwa.dot.gov/freight/publications/brdg_frm_wghts/index.htm

[P-S03]: https://www.fmcsa.dot.gov/regulations/hours-service/summary-hours-service-regulations

[P-S04]: https://www.epa.gov/section608/stationary-refrigeration-safe-disposal-requirements

[P-S05]: https://www.epa.gov/ghgreporting/subpart-hh-municipal-solid-waste-landfills

[P-S06]: https://www.epa.gov/lmop/renewable-natural-gas-flow-rate-estimation-tool

[P-S07]: https://www.epa.gov/lmop/basic-information-about-landfill-gas

[P-S08]: https://www.ecfr.gov/current/title-40/chapter-I/subchapter-I/part-258/subpart-G/section-258.71

[P-S09]: https://www.ecfr.gov/current/title-40/chapter-I/subchapter-I/part-258/subpart-F/section-258.61

[P-S10]: https://www.epa.gov/anaerobic-digestion/basic-information-about-anaerobic-digestion

[P-S11]: https://www.epa.gov/system/files/documents/2021-08/lithium-ion-battery-report-update-7.01_508.pdf

[P-S12]: https://lois-laws.justice.gc.ca/eng/regulations/SOR-2025-279/FullText.html

[P-S13]: https://www.canada.ca/en/environment-climate-change/services/managing-reducing-waste/municipal-solid/waste-greenhouse-gases-canada-actions/landfill-methane-regulations.html
