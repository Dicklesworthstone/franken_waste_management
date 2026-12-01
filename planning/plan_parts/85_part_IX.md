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
