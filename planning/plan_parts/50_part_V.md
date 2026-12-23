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
