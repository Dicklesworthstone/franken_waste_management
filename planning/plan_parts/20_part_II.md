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
