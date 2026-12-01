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
| 252 | 7 | T3 isolated copy (e.g. RY2024 FOIA) requested in a T1 lane → `fwaste source licence <src>` |
| 253 | 5 | Registered source lacks a CAS mirror snapshot → `fwaste source status <src>` |
| 255 | 3 | Identity edge certified by a candidate or parcel geometry, or a site-level crosswalk used for unit-level pooling (review A16) → `fwaste twin link review <edge> --relation` |
| 256 | 5 | Fetch status `FetchFailed`, `IncompleteExport` or `ParserIncompatible` read as absence (review A18) → `fwaste source status <src>` |
| 257 | 4 | Semantic sentinel failed: unit, key, pagination, control total or code-table change (review A18) → `fwaste source drift show <src>` |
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
