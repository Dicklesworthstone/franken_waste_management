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
