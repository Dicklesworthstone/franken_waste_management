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
