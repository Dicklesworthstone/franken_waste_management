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
  - `fwaste incidents recover --plan <id>`: the lexicographic recovery plan for an unavoidable incident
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
