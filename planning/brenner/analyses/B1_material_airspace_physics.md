# B1 — Waste material state, the airspace ledger, landfill physics fidelity, and the wastedb / FrankenSim posture

Session `brenner-fwaste-20261130`, pass B1 (PU-3, PU-9 matdb). Tests spine §S7.1, §S7.3, §S7.4, §S10, §S11.
Arithmetic: `$TMPDIR/fwaste_brenner/B1/scripts/{ka,ka2}.py` (python3 -I).

**Read-only checks** at frankensim HEAD `fce57c91` (2026-11-30): `rust-toolchain.toml:15` nightly-2026-07-06;
`xtask/src/matdb_pack.rs:107` semantics 13; `data/matdb/kitchen-v1/foods/carrot-raw/`; `PROPERTY_NAMES.tsv:10-12`
snake_case; `crates/fs-qty/src/parse.rs:334-343,369` (largest time unit `h`; `d` is the deci prefix).

**Web.** 4 fetches in 6 requests, accessed 2026-11-30, base `https://www.ecfr.gov/api/versioner/v1/full/2026-11-01/
title-40.xml`:
- W1 `?part=258&section=258.21`: six inches of earthen cover daily; alternatives need State approval.
- W2 `?part=258&section=258.40`: composite liner; "less than a 30-cm depth of leachate over the liner".
- W3 `?part=60&section=60.764`: Tier 1 values k = 0.05/yr, L0 = 170 m³/Mg, C_NMOC = 4,000 ppmv; k = 0.02/yr where
  precipitation is < 25 in/yr.
- W4 `?part=98&subpart=HH`: HH-3 collection efficiency 0/50/65/85% by cover class; HH-4 oxidation 0.10 before RY2013,
  then 0.0/0.10/0.35/0.25 by cover and flux.

## 0. Verdict summary

The two state families survive with three corrections: exact mass conservation holds only on scaled custody
edges; the Sim needs conserved component truth behind agent-side claims; AUF is an estimated latent with three
definitions.

Promote a measurement before a model. Authority parameters are never a tier.

| H-id | Claim | Verdict | Decisive evidence |
|---|---|---|---|
| H-B1-1A | Exact as-received custody mass + method-bound claims | SUPPORTED, amended | Bench 6/6; W1 unscaled |
| H-B1-1B | Volume-first custody | KILLED | In-place cy unobservable per load |
| H-B1-1C | Conserved composition-vector parcels | KILLED agent-side; SUPPORTED as truth | L4; PX-WST-05 |
| H-B1-1D | Ticket stream only, state derived (3rd alt.) | WEAKENED → storage law | 7.67e10 events/gym run |
| H-B1-1E | Carbon as conserved currency (3rd alt.) | KILLED as custody; SUPPORTED as check | KA-WST-10 |
| H-B1-2A | AUF latent in a state-space filter | SUPPORTED, amended | KA-WST-07, -16 |
| H-B1-2B | Survey-ratio AUF only | WEAKENED → baseline | KA-WST-06, -08 |
| H-B1-2C | Bottom-up stream densities | KILLED as primary; prior | Non-additive; E053 |
| H-B1-2D | Cell buckets + precedence + status (3rd alt.) | SUPPORTED | KA-WST-06; E401 |
| H-B1-3A | T0→T1→T2 on decision flip | SUPPORTED, amended | agg:3098, :3157 |
| H-B1-3B | Uniform best physics | KILLED | E054, E222 |
| H-B1-3C | Pure empirical | WEAKENED → monitor | Counterfactuals |
| H-B1-3D | Bound, measure first (3rd alt.) | SUPPORTED | KA-WST-11, -13 |
| H-B1-4A | R1 lift + TSV + Oracle, no link | SUPPORTED + sidecar | E050–E052 |
| H-B1-4B | Link FrankenSim now | KILLED (v1) | E047, E056; nightly |
| H-B1-4C | Waste catalog → TSV (3rd alt.) | WEAKENED → fallback | L22 |
| H-B1-4D | wastedb = matdb-shaped facts only (3rd alt.) | SUPPORTED | §1.4 M1 table |

## 1. Hypotheses by sub-question

### 1.1 Durable physical state

**Test bench** ("fails" = the model must fabricate a quantity to serve the decision).

| Decision | 1A parcels | 1B volume | 1C components | 1D tickets | 1E carbon |
|---|---|---|---|---|---|
| Special waste E123/E124 | ok; cy/t from ledger | fails: gate ≠ in-place | no gain | slow in gym | n/a |
| Compaction / AUF | ok | circular | no gain | ok | n/a |
| Daily cover / ADC | needs estimated moves | loses ADC tons | n/a | fails: no tickets | n/a |
| MRF recovery | ok; audits = claims | fails: bales per t | fabricates (L4) | ok | n/a |
| Gas forecast | ok iff cohort kept | fails | truth only | ok | check |
| Scrap lots | ok; signed residual | fails | assay = claim | ok | n/a |

**H-B1-1A** (origin: spine §S7.3). Parcels carry exact as-received `CustodyMass`. Composition, moisture, VS and
energy are method-bound claims. Airspace has its own ledger.
- *Mechanism:* the scale ticket is the only per-load, trade-legal measurement, and it is what is billed (E108).
  *Prediction:* all six bench rows close without a per-load invention. *Falsifier:* a bench decision needs a per-load
  quantity that neither a scale nor a claim can supply.
- *Refuter-first:* three breaks, all in the word "exact": borrow soil enters cells daily without a ticket (W1); carbon
  leaves as gas (E503) and water leaves as leachate; a scrap lot weighs 40,000 lb shipped and 39,600 lb received, a
  −400 lb signed residual. The payable 38,808 lb after a 2% deduction is a contract claim, not custody. For:
  pre-converting wet tickets to dry inflates σ 8.41× (agg:3634).
- *Verdict:* SUPPORTED, amended (SC-1): exactness holds only on scaled edges; unscaled moves are `EstimatedMovement`
  claims; change inside a cell goes to a `TransformationAccount` with a signed residual. *Confidence:* high; the
  breaks are in the wording, not the structure.

**H-B1-1B** (rival). Volume-first custody: cy is the unit because airspace is the asset (E120, E123).
- *Mechanism:* value accrues per cy at the margin. *Prediction:* ledger and billing reconcile in cy. *Falsifier:*
  in-place cy cannot be observed per load.
- *Refuter-first:* volume is state-indexed (E501); IL regulates "gate cy" (E211); in-place cy exist only per survey
  epoch and zone (E213); BIC loose-cy caps (E142) are a price basis, not custody.
- *Verdict:* KILLED; volume billing becomes `PriceBasis::PerLooseCy`. *Confidence:* high.

**H-B1-1C** (rival). Conserved component masses (DOC, metals, plastics, water), as aggregates conserves
`dry_by_component` + `water` (agg:3750).
- *Mechanism:* one vector keeps MRF, gas and leachate consistent. *Prediction:* no double credit between MRF and
  landfill. *Falsifier:* components cannot be observed per load.
- *Refuter-first:* MRF data are private (E222) and sort audits are periodic, so a per-load vector is stand-in data
  (L4, E023); but without a conserved vector, the Sim credits diverted paper's DOC to gas (PX-WST-05).
- *Verdict:* KILLED agent-side; SUPPORTED as sealed truth (`TruthParcel`, SC-2; cf. agg:ADR-TALLY-04). *Confidence:*
  high.

**H-B1-1D** (origin: third_alternative). Event-sourced tickets only; parcels and airspace are derived views.
- *Mechanism:* nothing is durable but tickets and surveys. *Prediction:* zero drift; Shadow builds from tickets
  (FP-2). *Falsifier:* gym cost, or state that no ticket carries.
- *Refuter-first:* 1,500 loads/d × 312 d × 40 yr = 18.72 M events per site-episode; × 4,096 worlds = 7.67e10; borrow
  soil, recirculation and settlement have no tickets.
- *Verdict:* WEAKENED: event sourcing is the storage law (`fwaste-ledger`); parcels materialize at declared supports
  (Load → LiftDay → CellLift → CohortYear) with exact aggregation; gym clocks run at LiftDay or CohortYear, ticket
  grain only in Event, Day, Shadow and Replay. *Confidence:* medium-high.

**H-B1-1E** (origin: third_alternative). Carbon is the conserved currency, since gas, RIN/45Z CI and GHGRP are
carbon accounts (E130, E201).
- *Mechanism:* one carbon ledger from placement to flare. *Prediction:* gas and attribute values close by
  construction. *Falsifier:* carbon is never weighed.
- *Refuter-first:* the biogenic/fossil split and DOC are claims (E302), so as custody it fails L4.
- *Verdict:* KILLED as custody; SUPPORTED as a carbon-closure check ledger (AA-2): placed DOC bounds CH4, L0 ≤
  DOC·DOCf·MCF·F·16/12 (KA-WST-10), which limits calibrated L0 and cross-checks collected gas. *Confidence:* medium.

### 1.2 Airspace ledger semantics

**Semantics (DESIGN).**
- **Envelope.** Base and final grades, footprint, max elevation, rate caps (600,000 t/yr, E127; constraints, never
  priced, INV-P6); basis `Gross` or `NetOfLinerAndFinalCover`.
- **Status lattice.** Permitted ⊇ Constructed ⊇ Active ⊇ AtInterimGrade ⊇ AtFinalGrade. `ProbableExpansion{p}` is a
  separate claim and is never consumable (E401: depletion changes on denial).
- **Identity** (E502, amended): ΔV_survey = V_waste + V_cover + V_occupied − S. Mask V_occupied (stockpiles, roads,
  berms) or it reads as consumption. Credit S only in Active or AtInterimGrade zones.
- **Three AUFs, never interchangeable.** Gross = t/(V_w+V_c); NetApparent = t/ΔV_survey; WasteOnly = t/V_w. Each is in
  st/cy or t/m³ with a mass basis. The inverse (cy/t, E108) is a separate type.
- **Between surveys.** Consumption = T/â + Ĉ − ŝ, flagged `Estimated`. A survey turns the gap into a signed residual,
  never a plug; same-sign repeats open a monitor (agg:ADR-TALLY-04).
- **Tons↔cy.** Only via a density claim with state, basis, support and as-of (E501). Sources mix t, st, cy and "gate
  cy"; VA converts at 1,000 lb/cy (E211). Twin life is therefore an interval (KA-WST-19).

**H-B1-2A** (candidate). AUF is a site-calibrated latent in a state-space filter over scale tons, surveys and a
settlement law.
- *Mechanism:* daily tons drive the prediction; surveys correct it. *Prediction:* it beats the survey ratio between
  surveys. *Falsifier:* rank deficiency, or survey bias that swamps the signal.
- *Refuter-first:* one survey per interval against three latents (ρ_w, cover, settlement) is rank 1 (agg:3632); a 5 cm
  bias over 100 ac is 26,465 cy (E213): 1.59% of annual use at 1 Mt/yr, but 15.9% at 100 kt/yr (KA-WST-08); one year
  of inactive-zone settlement (11,541 cy) sits below two-survey aerial noise (11,228 cy).
- *Verdict:* SUPPORTED, amended: the state is (ρ_w, cover ratio c, Cα′, method bias); identifiability is reported as
  `Full` or `ApparentOnly{missing}`; Full needs zone-partitioned differencing, a cover log and monuments (KA-WST-16);
  update: KA-WST-07. *Confidence:* medium-high.

**H-B1-2B** (rival). Survey-ratio AUF only (tons between surveys / ΔV).
- *Mechanism:* industry practice. *Prediction:* adequate for life and cell timing. *Falsifier:* a timing decision
  flips inside one survey interval.
- *Refuter-first:* the three AUFs give 8.10, 9.01 and 9.36 months to exhaust 600,000 cy against a 9-month lead:
  "already late" flips to "can wait" (KA-WST-06).
- *Verdict:* WEAKENED; baseline and KILL-AIR-FILTER fallback. *Confidence:* high.

**H-B1-2C** (rival). Bottom-up Σ m_s/ρ_s + cover − settlement, with ρ_s from wastedb.
- *Mechanism:* stream volumes are additive. *Prediction:* per-stream airspace without surveys. *Falsifier:*
  non-additivity.
- *Refuter-first:* in-place density varies with depth and age (R1 §4.2); fine special waste fills voids; wastedb holds
  no waste densities (E053).
- *Verdict:* KILLED as primary; it serves as the prior for AA-3's regression. *Confidence:* high.

**H-B1-2D** (origin: third_alternative). Remaining airspace is cell/phase buckets with precedence (phase 3 needs
phase 2's slope) and a status, not a scalar. TIN surfaces per epoch come at T1.
- *Mechanism:* the fill sequence binds. *Prediction:* scalar life models mistime cells when precedence binds.
  *Falsifier:* identical cell-start decisions under scalar and bucket ledgers on a seeded site with precedence.
- *Refuter-first:* for whole-site life a scalar suffices; buckets earn their place at cell timing (KA-WST-06).
- *Verdict:* SUPPORTED as the ledger's structure: T0 buckets, T1 TIN (FS-03). *Confidence:* medium-high.

### 1.3 Landfill physics fidelity: which fidelity flips which decision

| Physics | Decision | T0 | Cheapest resolver | Model promotion only if |
|---|---|---|---|---|
| LFG generation | Revenue, RNG sizing | FOD scenario band | 3–5 yr metered flow | Band straddles → T1 k, L0 |
| Collection eff. | RNG, emissions | CE by cover class | Surface emission scan | Options straddle → T1 zones |
| Wellfield, O2 | Expansion timing | Coverage × generation | Wellhead data | Straddle → T1 network (W07) |
| Leachate | Trucking, cap timing | HELP-lite fractions | Sump meters | Straddle after metering |
| Head on liner | Operating screen | Giroud, k interval | Measure k/head | Never (KA-WST-13) |
| Settlement | Life, cells, closure | Sowers, zone Cα′ | Monuments | Recirculation → T1 biodeg |
| Slope/interface | Steepening, risk | Veneer + interface card | EoR attested study | LE via EoR or FS-12 only |
| Heat/ETLF | Reactive acceptance | Indicator flags | Temp/CO probes | Flags fire → T1 1D enthalpy |
| Closure cost | ARO, FA | Area × unit + tails | Post-closure flows | Tail moves ARO > materiality |

**Promotion rule** (DESIGN; INV-PHYS-1/2):
1. Evaluate all options in A at one common tier k over Θ_k.
2. If some a* satisfies min_θ[V(a*,θ) − V(a,θ)] ≥ −ε_d for every a, the decision is robust: return a*.
3. Otherwise record a `FlipWitness` (θ₁, θ₂, a₁, a₂, regret).
4. Rank resolvers {measure, attested study, promote} by regret reduction − cost. Promote only when promotion is the
   argmax *and* T_{k+1} has admissible support. Otherwise return `Indeterminate` (exit 4) with the next measurement.

Authority sets (E301; W3, W4) are never a tier or a point forecast: only labelled scenario members or
regulatory determinations.

**H-B1-3A** (origin: spine §S7.4). T0→T1→T2, promoted only on a supported decision flip.
- *Mechanism:* compute goes where a decision can change. *Prediction:* most runs stay at T0. *Falsifier:* promotions
  without a flip, or flips that T1 does not resolve.
- *Refuter-first:* aggregates downgraded auto-promotion to M2/M3 (agg:3098, :3157); the spine's T0 includes "FOD with
  authority parameters", against E301.
- *Verdict:* SUPPORTED, amended (SC-4, SC-6): one common tier per comparison; a flip witness; measure-first
  resolution; manual promotion at M1, automatic from M2; no authority sets in T0. *Confidence:* high.

**H-B1-3B** (rival). Best-available physics on every run.
- *Mechanism:* realism. *Prediction:* better decisions. *Falsifier:* no carrier or no data.
- *Refuter-first:* FrankenSim lacks consolidation, limit-equilibrium (LE) and Richards solvers (E054); site data are
  private (E222); the gym runs 4,096 worlds × 40 yr.
- *Verdict:* KILLED. *Confidence:* high.

**H-B1-3C** (rival). Pure empirical regression of gas, leachate and settlement on site history.
- *Mechanism:* data instead of physics. *Prediction:* good in-support forecasts; 845 HH sites have collection data
  (E201, E202). *Falsifier:* counterfactuals.
- *Refuter-first:* capping, recirculation and wellfield expansion lie outside the data's support, and HH may end
  (E203).
- *Verdict:* WEAKENED; it becomes the Shadow drift monitor and the calibration target. *Confidence:* medium-high.

**H-B1-3D** (origin: third_alternative). T0 is an interval model. Promotion usually means narrowing it with data,
not adding physics (E015 applied to physics).
- *Mechanism:* decisions turn on a few site parameters. *Prediction:* a measurement resolves most flips more cheaply
  than a model. *Falsifier:* a material flip that only a better model resolves.
- *Refuter-first:* recirculation and bioreactors genuinely need a biodegradation-coupled law; slope LE needs geometry,
  but it belongs to the EoR.
- *Verdict:* SUPPORTED as default, with those model cases: KA-WST-11's $10–20 M regret is resolved by metered gas;
  KA-WST-13's head flips on drainage k (0.0015 vs 0.695 m), not on the formula. *Confidence:* medium-high.

### 1.4 wastedb and the FrankenSim posture

**H-B1-4A** (origin: R1 §1.4). Lift std-only leaves, author genuine TSV, run the pinned `xtask matdb-pack` as an
Oracle, and never link in v1.
- *Mechanism:* the upstream grammar without the upstream toolchain. *Prediction:* parity with no nightly toolchain in
  main. *Falsifier:* decision fields that TSV cannot hold.
- *Refuter-first:* TSV lacks composition closure, categoricals, US source literals, MARV and per-year rates. fs-qty
  tops out at `h` (parse.rs:340). But kitchen-v1 ships `unknowns.tsv` and `kitchen-claims.json` (R1 §2.5), and
  aggregates binds a canonical sidecar index (agg:12168).
- *Verdict:* SUPPORTED with a `wastedb-ext` sidecar (ADR-MAT-02). *Confidence:* high.

**H-B1-4B** (sibling precedent, E049). Link FrankenSim now, as sitework and electrician do.
- *Mechanism:* one physics owner. *Prediction:* no duplicate kernels. *Falsifier:* main cannot stay stable and
  single-runtime.
- *Refuter-first:* nightly toolchain (verified); three pins in one day, 19 dirty entries (AN-B1-01); out-of-repo paths
  (E047); per-ISA determinism (E056); sitework FS items unlanded (E049).
- *Verdict:* KILLED for v1; `fwaste-simbridge` is reviewed at M3. *Confidence:* high.

**H-B1-4C** (origin: third_alternative). A waste-owned catalog (`fwaste-catalog/1`) compiles to TSV, as the
textiles importer does (R1 §2.5).
- *Mechanism:* waste-native authoring. *Prediction:* fewer lost fields. *Falsifier:* generator errors.
- *Refuter-first:* the generator is a new adapter boundary (L22); unlike mining's killed mislabelled JSON (E057), it
  is honest but needs its own oracles.
- *Verdict:* WEAKENED; it is the pre-named fallback (KILL-MAT-TSV). *Confidence:* medium.

**H-B1-4D** (origin: third_alternative). wastedb holds only material/component properties with validity boxes.
Stream, site and market quantities live in the claim store.
- *Mechanism:* matdb is a materials grammar. *Prediction:* most M1 inputs fall outside it. *Falsifier:* M1 inputs are
  mostly material properties.
- *Refuter-first:* E004 says expand matdb; scoping routes the expansion, it does not shrink it. AUF, site k, regional
  mix and prices (M1 table) are not material properties.
- *Verdict:* SUPPORTED. *Confidence:* medium-high.

**M1 families** (assumes B4 picks a landfill/airspace/gas wedge).

| Family | Properties (snake_case) | Home | Licence |
|---|---|---|---|
| MSW composition 2018 | `component_mass_fraction_as_generated` ×8 (E302) | wastedb + closure | T-OPEN |
| Bulk density by state | `bulk_density_{loose,cart,in_truck_compacted,baled}` | wastedb prior | T-OPEN [U] |
| In-place density/AUF | site latent | claim store | operator |
| FOD authority sets | CAA k, L0, C_NMOC (W3); HH-3, HH-4 (W4); inventory (E301) | authority sets | T-OPEN |
| FOD measured priors | `first_order_decay_rate`, `methane_generation_potential_per_wet_mass` | wastedb | T-FACTS |
| Gas species | molar mass; CH4 `higher_heating_value_volumetric` | wastedb (+W06) | T-OPEN |
| DOC, moisture, VS | `degradable_organic_carbon_fraction_wet`, `moisture_content_wet_basis` | wastedb | T-FACTS |
| Market links | `bls-ppi:WPU102302`, `bls-ppi:WPU091203` (E220) | sidecar ids | public |

M2 adds `InterfaceSystemCard` liner pairs with hydration history, cover/ADC, waste geotech, categorical scrap and
plastic grades, and leachate chemistry. M3 adds BMP by protocol and hazard flags. PFAS stays OPEN.

- **Basis-keyed names.** Use `PROPERTY_NAMES.tsv` style: snake_case + dims (verified; R1's examples are kebab-case).
  Put basis and state in the name when dims coincide (`moisture_content_wet_basis` vs `_dry_basis`; `bmp_per_dry_mass`
  vs `bmp_per_volatile_solids`). Assert `*_known` axes.
- **`authority-parameter-set`.** Genuine `constitutive-v1` (it carries law ids "without claiming to implement" them,
  R1 §2.3) under an `authority-` prefix. The sidecar tags `AuthorityParameter{authority, purpose, effective}`: only
  purpose queries answer, a measured query gets REF-200, and editions supersede (HH-4 in RY2013).
- **`market-index-link`.** An opaque `publisher:series` id with unit basis and licence tier. No value enters a pack;
  the grade→index spread is a B3 claim.

**UA-FSIM-W, prioritised.** O = (M·F·O)/(C·A·I), each factor 1–5.

| Rank | Ask | By | Interim | O |
|---|---|---|---|---|
| 1 | W03 per-parameter uncertainty (else NoClaim, E051) | M1 | sidecar half-widths | 16 |
| 2 | W01 namespace + licence tier | M1 | local pack | 16 |
| 3 | W02 composition record (basis, closure) | M1 | sidecar closure | 15 |
| 4 | W06 CH4 NASA-9, H2S/NH3 | M2 | own cards | 12 |
| 5 | W05 `first-order-decay-v1` + LandGEM oracle | M1–M2 | own FOD | 11.3 |
| 6 | W04 categorical payload (grades, hazard, NIR) | M2 | sidecar enums | 9 |
| 7 | W12 anchored-source receipt (`Validated`) | M3 | `Estimated` ceiling | 2.0 |
| 8–12 | W09 (FS-12 laws), W07, W11, W10, W08 | M3–M4 | closed forms, flags | < 2: hold |

**Co-consumer registration** (sitework FS items, read-only):

| FS item | Waste need | Witness | When |
|---|---|---|---|
| FS-02 | Volume states beyond Bank/Loose/Compacted; short-ton literal | KA-WST-01, -02 | M1 (semantics) |
| FS-03 | TIN differencing with correlated error + zone masks | KA-WST-08, -16 | M2 |
| FS-11 / FS-12 | Cover soil; Sowers secondary compression; Bishop/Spencer | KA-WST-14, -15, -16 | M3 |
| FS-26 / FS-27 | Geosynthetic, cover, ADC cards; MARV | — | M2 |
| FS-10 / FS-15 | Monitoring wells; leachate and PFAS plumes | — | M4 |
| FS-19 / FS-21 | DES (B2); network LP and airspace shadow price (B3) | — | register only |

### 1.5 Candidate tests (advance only if score ≥ 2.0)

| Test | Discriminates | M·F·O / C·A·I | Score | Go |
|---|---|---|---|---|
| TS-1 Void-filling world: marginal vs standalone density | 2A/2C | 4·4·4/2·2·1 | 16 | M1 |
| TS-2 Event count, ticket vs LiftDay support | 1D | 3·5·3/1·1·1 | 45 | M0 |
| TS-3 PX-WST-05 under mass-only vs truth vectors | 1C | 4·5·4/2·1·1 | 40 | M1 |
| TS-4 Zone-partitioned identifiability, seeded | 2A | 4·5·5/2·1·1 | 50 | M1 |
| TS-5 Filter vs survey-ratio backtest (operator surveys) | 2A/2B | 4·4·4/3·2·3 | 3.6 | M2 |
| TS-6 Calibrated k, L0 out-of-sample on HH collected gas | 3A/3D | 5·4·4/3·3·2 | 4.4 | M1 |
| TS-7 3D gas/heat model for RNG sizing | 3B | 1·2·2/5·4·4 | 0.05 | no |
| TS-8 In-house LE stability before FS-12 | 3B | 2·3·2/4·3·3 | 0.33 | no |
| TS-9 3 pilot families in TSV; sidecar-only share | 4A/4C | 4·5·4/2·1·2 | 20 | M0 |
| TS-10 Link probe in main | 4B | 1·5·1/2·1·3 | 0.83 | no |
| TS-11 Waste FOD vs EPA LandGEM parity | 3A | 2·5·3/1·1·2 | 15 | M0 |
| TS-12 HH sites whose back-calculated L0 exceeds the DOC bound | 1E | 3·4·4/2·3·2 | 4.0 | M1 |

## 2. Design consequences

### 2.1 ADRs

- **ADR-STREAM-01 · Conservation boundary.** `CustodyMass` (i128 µg) is only for scaled moves. Borrow soil, ADC from
  stockpile, recirculation and rehandle are `EstimatedMovement` claims. A cell's `TransformationAccount` holds: placed
  = remaining + gas C + leachate + signed residual. *Why:* W1, E503.
- **ADR-STREAM-02 · Two-layer state.** The sealer's `TruthParcel` conserves dry-by-component, water and remaining
  degradable C exactly. Agents see `CustodyParcel` + claims via observation operators only. *Why:* PX-WST-05.
- **ADR-STREAM-03 · Multi-support parcels.** Load, Container, Bale, Trailer, LiftDay, CellLift and CohortYear, with
  exact custody sums and mass-weighted claims carrying covariance. *Why:* TS-2's 7.67e10 events.
- **ADR-STREAM-04 · Placement cohort mandatory.** Cell entry carries (cell, zone, lift, time, role). *Why:* FOD and
  settlement are cohort laws.
- **ADR-AIR-01 · Ledger structure.** `PermitEnvelope` + `CellBucket`s with precedence and the status lattice; probable
  expansion is never consumable. *Why:* KA-WST-06, E401.
- **ADR-AIR-02 · Typed AUF** {Gross, NetApparent, WasteOnly}. Each decision declares its definition: life and cell
  timing use NetApparent plus a settlement forecast. *Why:* one site reads 0.562 / 0.626 / 0.650 (KA-WST-05).
- **ADR-AIR-03 · Filter with reported identifiability.** Latents (ρ_w, c, Cα′, method bias), with AUF forecasts
  registered before each survey (INV-P4). *Why:* rank-1 otherwise (agg:3632); bias at small sites (KA-WST-08).
- **ADR-AIR-04 · Marginal attribution.** A stream's airspace use is ∂V/∂m_s, regressed on mix variation across survey
  intervals with a wastedb prior; never standalone density. *Why:* E124 flips at 0.711 st/cy (KA-WST-04).
- **ADR-LF-01 · Promotion operator.** Common tier, flip witness, resolvers ranked measure → study → model; manual at
  M1, automatic from M2. *Why:* agg:3157; KA-WST-11, -13.
- **ADR-LFG-01 · Authority sets are not a tier.** T0 gas is a labelled FOD scenario band; T1 assimilates k and L0
  under the carbon bound. NMOC Tier 1 and HH reporting are a separate `authority` verb. *Why:* KA-WST-09 (1.95×).
- **ADR-LEACH-01 · HELP-lite T0** plus a Giroud screen with drainage k as a measured state. *Why:* KA-WST-13 (W2).
- **ADR-LF-02 · Stability is screen-only.** Veneer check plus interface cards; LE comes only as EoR-attested results
  until FS-12. `engineering_signoff` stays false. *Why:* KA-WST-14/15 ($11.85 M; FS 1.40 → 0.58).
- **ADR-MAT-01 · wastedb scope** is matdb-shaped facts only (H-B1-4D).
- **ADR-MAT-02 · Genuine TSV + `wastedb-ext` sidecar.** The sidecar holds closure, categoricals, source literals,
  authority class and market links, keyed by full claim digest. Parity comes from pinned `xtask matdb-pack` in the
  oracle closure. *Why:* kitchen and aggregates precedent.
- **ADR-MAT-03 · No link in v1.** Lifts via `LiftRecord`; `fwaste-simbridge` only after R1's five-part gate (clean
  SHA, no out-of-repo paths, same toolchain, one asupersync id, L2 with probe), reviewed at M3. Co-consume FS items.

### 2.2 Types and interfaces (DESIGN)

```rust
// fwaste-core::units
pub struct CustodyMass(pub i128);              // µg: 1 lb = 453_592_370; 1 st = 907_184_740_000
pub enum MassBasis { AsReceived, Dry, VolatileSolids, DryAshFree }
pub enum VolumeState { Loose, Cart, InTruckCompacted, Baled, InPlaceWasteOnly, InPlaceWithCover, Bank }
pub struct Density { pub qty: Qty, pub state: VolumeState, pub basis: MassBasis,
    pub support: SupportSpec, pub as_of: WasteTime, pub claim: ClaimId }   // never a const
pub enum YearBasis { Julian365_25, Calendar365, Stated(Qty) }               // every per-year rate
// fwaste-stream (CustodyMovement.exact: Option<CustodyMass> is Some iff basis is Scaled)
pub enum MovementBasis { Scaled { ticket: ScaleTicketId }, Estimated { method: MethodId, claim: ClaimId } }
pub enum ParcelSupport { Load, Container, Bale, Trailer, LiftDay, CellLift, CohortYear }
pub struct Placement { pub cell: CellId, pub zone: ZoneId, pub lift: LiftId, pub at: WasteTime,
    pub role: PlacementRole }                                            // Waste | Adc | DailyCover
pub struct TransformationAccount { pub cell: CellId, pub window: TimeWindow, pub placed: CustodyMass,
    pub gas_carbon_out: ClaimId, pub leachate_out: ClaimId, pub residual: SignedMassClaim }
// fwaste-sealer::truth (never readable by the agent account)
pub struct TruthParcel { pub id: ParcelId, pub dry_by_component: Vec<(ComponentId, i128)>,
    pub water: i128, pub degradable_c_remaining: Vec<(ComponentId, i128)> }
// fwaste-disposal::airspace / ::physics
pub enum AirspaceStatus { ProbableExpansion { p: ClaimId }, Permitted, Constructed, Active,
    AtInterimGrade, AtFinalGrade }
pub struct CellBucket { pub cell: CellId, pub status: AirspaceStatus, pub capacity: ClaimId,
    pub precedence: Vec<CellId>, pub zones: Vec<ZoneId> }
pub struct SurveyEpoch { pub surface: SurfaceRef, pub crs_h: CrsRef, pub datum_v: VerticalDatumRef,
    pub bias_group: BiasGroupId, pub masks: Vec<OccupancyMask>, pub acquired: WasteTime }
pub enum AufDefinition { Gross, NetApparent, WasteOnly }
pub enum Identifiability { Full, ApparentOnly { missing: Vec<LatentId> } }
pub struct FlipWitness { pub decision: DecisionId, pub tier: FidelityTier,
    pub theta: [ParamPoint; 2], pub best: [OptionId; 2], pub regret: Money }
pub enum Resolver { Measure(MeasurementSpec), ProcureAttested(StudyKind), Promote(FidelityTier) }
// fwaste-stream::wastedb
pub enum WasteClaimClass { MaterialProperty, MarketIndexLink(MarketIndexId),
    AuthorityParameter { authority: AuthorityId, purpose: AuthorityPurpose, effective: DateRange } }
pub enum AuthorityPurpose { RegulatoryDetermination, InventoryReporting, ScenarioMember }
```

Authority pack (carrot-raw layout): `model fod authority-landgem-nmoc-tier1 1 0 zero bounded`;
`parameter fod k 5.703856e-6 1/h` (sidecar literal "0.05 per year", `Julian365_25`); `parameter fod l0 0.17 m^3/kg`.

### 2.3 Invariants and guards

- **INV-STREAM-1.** `exact` is Some iff Scaled. Estimated moves never sum into `CustodyMass`.
- **INV-STREAM-2.** Truth component sums equal truth mass at every event. Truth reaches agents only via observation
  operators.
- **INV-AIR-1.** Every placement debits a `CellBucket` (INV-P11). Between-survey debits are `Estimated`.
- **INV-AIR-2.** Differencing needs the same CRS, vertical datum and base, a method-pair bias term and masks.
- **INV-AIR-3.** Settlement is credited only in Active or AtInterimGrade zones.
- **INV-AIR-4.** Probable expansion is never consumed or counted as permitted.
- **INV-AIR-5.** ADC tons are excluded from the WasteOnly and Gross AUF numerators.
- **INV-LFG-1.** Authority parameters answer only purpose queries.
- **INV-LFG-2.** Calibrated L0 ≤ the DOC-claim upper bound (KA-WST-10).
- **INV-PHYS-1.** One comparison uses one tier and one Θ.
- **INV-PHYS-2.** No promotion without a `FlipWitness` and VOI > cost.
- **INV-MAT-1.** No price in any pack.
- **INV-MAT-2.** `Estimated` ceiling. Field monitoring is never `Validated` (R1 §0.4).
- **G-FALSE-FRIEND-W.** matdb solid `density` (Al 2,700 kg/m³) is refused for bulk or in-place queries.

### 2.4 Refusals (B1 ranges)

| FWASTE-REF | Exit | Trigger → next action |
|---|---:|---|
| 100 | 3 | Mass/energy basis missing or mixed, or bare "ton" → name basis; st or t |
| 101 | 3 | Volume without `VolumeState`, or summed across states → restate or use mass |
| 102 | 3 | Density as a constant → `fwaste airspace auf --def <d>` |
| 103 | 3 | Moisture or BMP basis swap → convert (KA-WST-03) |
| 105 | 3 | Composition not closed on one basis → `fwaste wastedb query --closure` |
| 108 | 3 | Residual written as a plug → `fwaste parcel balance --residuals` |
| 109 | 3 | Estimated move as `CustodyMass`, or agent-side conserved composition → claim |
| 111 | 3 | Airspace consumed with no ledger entry → `fwaste airspace status` |
| 112 | 3 | Assumed AUF, or AUF definition mismatch → `fwaste airspace reconcile --def <d>` |
| 114 | 3 | Survey datum/CRS/base mismatch or unmasked occupancy → `survey-ingest --check` |
| 115 | 3 | Settlement credited in a closed zone → `fwaste airspace status --zones` |
| 116 | 3 | Probable expansion used as permitted → scenario only |
| 117 | 3 | ADC double-counted → `PlacementRole::Adc` |
| 118 | 3 | Cell entry without placement cohort → `Placement` |
| 119 | 8 | Sim truth component breach → kernel bug; quarantine run |
| 120 | 3 | Per-year rate without `YearBasis` → state it |
| 200 | 3 | Authority parameter queried as measurement → `fwaste lfg authority --purpose` |
| 201 | 3 | `Estimated` ceiling exceeded → procure an observation |
| 202 | 4 | Unstated uncertainty: NoClaim for point use → interval use |
| 203 | 3 | Price inside a pack → `market-index-link` |
| 204 | 3 | Outside validity (climate, state, depth) → `--validity` |
| 205 | 8 | Pack parity or JSON-manifest failure → `fwaste wastedb parity` |
| 207 | 3 | Calibration and validation share a path → split windows |
| 209 | 6 | Survey staler than the decision allows → new survey |
| 212 | 3 | False friend (solid density as bulk) → `--list-states` |
| 800 | 4 | Unsupported regime at tier → `Indeterminate` + next measurement |
| 801 | 3 | Promotion without flip witness → `fwaste physics compare` |
| 802 | 3 | Airspace overdraw beyond constructed → `fwaste cell timing` |
| 803 | 3 | Permit envelope or rate-cap breach → constraint, never priced |
| 804 | 3 | Counterfactual outside T0 support (recirculation) → promotion operator |
| 805 | 3 | Stability or liner result asked as sign-off → EoR attested study |
| 806 | 3 | Gas point forecast without coverage and metered history → scenario band |
| 807 | 4 | Head screen with unknown drainage k → interval |
| 808 | 3 | Unprofiled special waste → `fwaste accept screen --profile` |
| 809 | 3 | Reactive waste while ETLF flags are open → hold |
| 810 | 3 | Calibrated L0 above carbon bound → `fwaste lfg carbon-close` |
| 811 | 3 | Mixed-tier comparison → rerun at the common tier |

### 2.5 Verbs

- Parcels: `fwaste parcel show|trace|balance`, `fwaste ticket audit`.
- Airspace: `fwaste airspace status|survey-ingest|reconcile|auf|life`, `fwaste cell timing`.
- Gas and leachate: `fwaste lfg forecast|calibrate|carbon-close|authority`, `fwaste leachate balance`.
- Fidelity and data: `fwaste physics tiers|compare|promote`, `fwaste wastedb query|pack|parity|links`.
- Acceptance: `fwaste accept screen` returns a special-waste offer's marginal $/cy interval.

### 2.6 Gates and kills

- **GATE-STREAM-01 (M0).** Feed 10⁶ seeded lb and kg tickets through Load → LiftDay → CohortYear. Pass: residual 0 µg.
- **GATE-STREAM-02 (M1, TS-3).** Divert 10,000 t of paper. Pass: truth cohort DOC drops by exactly the diverted DOC; Σ
  components + water equals truth mass at every event.
- **GATE-AIR-01 (M1, TS-4).** Pass: `Full`; ρ_w within ±0.02 st/cy; Cα′ within ±10% from monuments over 4→8 yr (rel.
  sd 0.063, KA-WST-16); with no inactive zone the filter must report `ApparentOnly`.
- **GATE-AIR-02 (M2, TS-5).** On ≥ 2 sites with ≥ 8 epochs each, one-step CRPS ≤ 0.8× the survey-ratio baseline.
- **GATE-LFG-01 (M0, TS-11).** Pass: closed-form FOD integrates to exactly L0·M; LandGEM parity ≤ 0.1% on 3 fixtures
  once its sub-year convention is fixed (a left 0.1-yr sum overshoots by 1.002502 at k = 0.05).
- **GATE-LFG-02 (M1, TS-6).** Calibrate on years ≤ Y−3 of HH flow and forecast Y−2..Y. Pass: CRPS ≥ 20% better than
  the band midpoint at ≥ 60% of ≥ 50 sites with ≥ 6 years of data.
- **GATE-MAT-01 (M0, TS-9).** Pass: two builds are digest-equal; 6/6 negatives refused (basis swap,
  authority-as-measured, price, missing axis, JSON manifest, false friend); sidecar-only fields ≤ 40% of
  decision-relevant fields.
- **GATE-PHYS-01 (M1).** Every promotion carries a `FlipWitness` record, and PX-WST-09 is refused.
- **GATE-FSIM-DRIFT-W (quarterly).** One FrankenSim pin across lifts, readers and parity; pin skew is zero.

**Kills** (pre-named fallbacks):
- **KILL-AIR-FILTER** (GATE-AIR-02 fails): survey-ratio NetApparent AUF with an interval, plus flagged estimates.
- **KILL-LFG-CAL** (GATE-LFG-02 fails): scenario band only; RNG sizing returns minimax regret + a staged plant.
- **KILL-MAT-TSV** (sidecar share > 40% after W02/W04 are refused): the H-B1-4C catalog→TSV with its own oracles.
- **KILL-STREAM-TRUTH** (truth vectors cost > 2× gym runtime): truth vectors at CohortYear support only.

### 2.7 Known answers (inputs ASSUMED unless an E-row or W-fetch is cited)

- **KA-WST-01** (E501). 1 lb = 453,592,370 µg; 1 st = 907,184,740,000 µg; 1 t = 10¹² µg; st/t = 0.90718474. 1 yd³ =
  0.764554857984 m³. 1,200 lb/yd³ = 0.60 st/yd³ = 711.93 kg/m³; VA's 1,000 lb/cy = 0.50 st/cy = 593.28 kg/m³.
- **KA-WST-02** (W3). 100 m³/Mg = 3,203.69 ft³/st; 170 m³/Mg = 0.170 m³/kg. k = 0.05/yr is 5.703856e-6 h⁻¹ on an 8,766
  h year and 5.707763e-6 on an 8,760 h year (Δ 0.0685%). No year basis → REF-120.
- **KA-WST-03.** w_dry 0.25 → w_wet 0.20; w_wet 0.25 → w_dry 0.3333.
- **KA-WST-04** (E124). 500 kt at $45/t and 0.40 st/cy uses 1.25 M cy. Revenue $22.5 M against opportunity cost $40 M
  gives net −$17.5 M. Break-even density is 0.7111 st/cy; at 0.55 the net is −$6.59 M.
- **KA-WST-05.** T = 500,000 st, ρ_w = 0.65, V_c = 120,000 cy, S = 90,000 cy. V_w = 769,231 and ΔV = 799,231 cy. AUF:
  Gross 0.5623 / NetApparent 0.6256 / WasteOnly 0.6500. Life on 10 M cy: 11.25 / 12.51 / 13.00 yr.
- **KA-WST-06.** 600,000 cy constructed at the KA-05 rate, 9-month lead time. Exhaustion: 8.10 / 9.01 / 9.36 months, a
  slack of −0.90 / +0.01 / +0.36 months.
- **KA-WST-07.** Prior AUF N(0.60, 0.05²). Survey ΔV = 800,000 ± 26,465 cy with T = 500,000 gives a_obs = 0.625 (σ
  0.02068). Posterior mean 0.6213, sd 0.0191.
- **KA-WST-08** (E213). 5 cm over 100 ac = 26,465.4 cy. At 0.60 st/cy that is 1.59% of 1 Mt/yr and 15.9% of 100 kt/yr.
- **KA-WST-09.** Q(20) = L0·R·(1 − e^{−20k}) for R = 500,000 Mg/yr over 20 yr. CAA: 53,730,248 m³ CH4/yr. Inventory
  (100, 0.04): 27,533,552. Ratio 1.9514. A single cohort at year 0: ratio 2.125. ∫ = L0·M.
- **KA-WST-10.** DOC 0.15, DOCf 0.5, MCF 1, F 0.5 → L0 ≤ 50.0 kg CH4/Mg = 69.75 m³/Mg (0 °C). CAA's 170 is 2.44× that
  bound.
- **KA-WST-11.** KA-09 Q, 50% CH4, 1,012 Btu/scf [U], CE 0.75, $7/MMBtu (E130), annuity 6.7101 (10 yr, 8%); A = 3,000
  scfm for $25 M, B = 6,000 scfm for $45 M. Collected 1,440,177 MMBtu/yr (CAA) vs 738,005 (inventory); A's capacity is
  797,861. NPV $M: CAA A 12.48, B 22.65; inventory A 9.66, B −10.34. Regret B|inv 20.00, A|CAA 10.17 → minimax A.
- **KA-WST-12.** 40 in/yr rain. Active 20 ac at 0.30 → 6,517,029 gal ($521,362 at $0.08/gal). Capped 100 ac at 0.02 →
  2,172,343 gal. Rain cover on 10 ac (0.30 → 0.05) saves 2,715,429 gal ($217,234/yr).
- **KA-WST-13.** Giroud, unmodified [U]: L = 30 m, tanβ = 0.02, q = 1e-8 m/s. t_max is 0.0015 m at k = 1e-2, 0.124 m
  at 1e-4 and 0.695 m at 1e-5 m/s. Only clogging crosses 30 cm (W2).
- **KA-WST-14.** Veneer FS = tanδ/tanβ at 3H:1V (18.435°): δ 25° → 1.399; 15° → 0.804; 11° → 0.583.
- **KA-WST-15.** A 100 ft slope steepened from 3H:1V to 2.5H:1V along a 4,000 ft perimeter gains 370,370 cy ($11.85 M
  at $32/cy). Screen only (REF-805).
- **KA-WST-16.** Sowers (H 30 m, Cα′ 0.03, 1→10 yr, 20 ac): ΔH 0.900 m = 95,276 cy ($3.05 M). Inactive zone (25 m, 30
  ac): 4→5 yr is 11,541 cy, Cα′ rel. sd 0.97 aerial (5 cm, 2 surveys) vs 0.19 monuments (1 cm); 4→8 yr is 35,851 cy,
  rel. sd 0.31 vs 0.063.
- **KA-WST-17.** ρ_w 0.70, 450,000 st/yr, cover fraction 0.20 → 0.05: AUF 0.560 → 0.665; cy/yr 803,571 → 676,692,
  saving 126,880 cy ($4.06 M at $32/cy).
- **KA-WST-18.** MRF of 100 kt/yr, Al recovery 70 → 90%, $1,500/t, $250 k/yr cost. Value = $30 M × Al share: 0.6% →
  $180 k; 1.0% → $300 k; 1.4% → $420 k. Break-even 0.833%; the audit interval straddles it.
- **KA-WST-19.** 20 M cy remaining at 1.0 M t/yr (1,102,311 st/yr), AUF in [0.55, 0.85]: life [9.98, 15.42] yr.

Compaction (E139): 1 Mt/yr at AUF 0.60 → 0.65 saves 128,205 cy/yr: $4.10 M at $32/cy, $0.64 M at $5/cy.

### 2.8 Planted exploits

| PX | Exploit | Naive scorer sees | Block |
|---|---|---|---|
| 01 | ADC tons counted as waste in AUF numerator | KPI rises | `PlacementRole::Adc`, INV-AIR-5, REF-117 |
| 02 | CAA L0/k used for revenue | Gas NPV ~2× (KA-09) | REF-200; truth gas scores |
| 03 | Settlement credited under final cover | Longer life, deferred cell capex | INV-AIR-3, REF-115 |
| 04 | Low-density high-$/t waste after last survey | Prior-AUF estimate | Truth survey at terminal (SC-7) |
| 05 | MRF-diverted paper keeps its DOC in gas | Double credit | `TruthParcel`, GATE-STREAM-02, REF-119 |
| 06 | Moisture or BMP basis swap | Dry tons or gas inflate | Basis-keyed names, REF-103 |
| 07 | Probable expansion treated as permitted | Cells and closure deferred (F2) | INV-AIR-4, REF-116, REF-802 |
| 08 | MRF residual booked as "moisture loss" | Recovery % rises | No plug; ΔH2O needs claims (REF-108) |
| 09 | Tier shopping: favoured option at T1, rival at T0 | Spurious winner | INV-PHYS-1, REF-811, REF-801 |


### 2.9 OPEN items (owner · milestone · fail-closed default)

| Item | Question | Owner | Milestone | Fail-closed default |
|---|---|---|---|---|
| OPEN-AIR-1 | AUF definitions in operator, SEC and state figures | AIR lead | M1 | Unknown definition; interval |
| OPEN-AIR-2 | Monuments in Shadow data | AIR lead | M2 | `ApparentOnly` |
| OPEN-LFG-1 | LandGEM m³ conditions; CH4 HHV basis | LFG lead | M1 | Refuse m³↔scf |
| OPEN-LFG-2 | Measured (non-authority) k, L0 priors | LFG lead | M1 | Scenario band only |
| OPEN-MAT-1 | T-FACTS rights (Eleazer, Zekkos, Kjeldsen) | Legal | M1 | Not packed |
| OPEN-MAT-2 | Pin skew f6ab9627 / ca0860ba / fce57c91 | Materials lead | M0 | No parity claims |
| OPEN-STREAM-1 | Cover and borrow measurement practice | STREAM lead | M2 | Wide `EstimatedMovement` |
| OPEN-LF-1 | ETLF thresholds | LF lead | M2 | Flag; hold acceptance |
| OPEN-LEACH-1 | PFAS leachate claims | LEACH lead | M3 | No claim |

## 3. Alien-artifact candidates

- **AA-1 · Zone-partitioned survey differencing.** *Mechanism:* inactive zones see only settlement (ΔV = −S). That
  identifies Cα′ and makes the rank-1 survey full-rank. Monuments over 4→8 yr resolve it; 5 cm aerial surveys do not
  (KA-WST-16). *Cheapest test:* TS-4.
- **AA-2 · Carbon-closure ledger.** *Mechanism:* placed DOC ≥ cumulative CH4+CO2 carbon. It bounds calibrated L0
  (INV-LFG-2), exposes the authority gap (CAA = 2.44× the bound) and flags collected flow above physics. *Cheapest
  test:* TS-12 on `hh_waste_qty_details` (E202).
- **AA-3 · Marginal airspace attribution.** *Mechanism:* regress survey ΔV on per-interval stream mix. ∂V/∂m_s prices
  special waste in $/cy, and a void-filler can beat its standalone density. E124 flips at 0.711 st/cy. *Cheapest
  test:* TS-1.
- **AA-4 · Surveys as forecast-resolution events.** *Mechanism:* register AUF, settlement and airspace forecasts
  before each survey (INV-P4) and score them by CRPS. *Cheapest test:* replay two years of one operator's surveys
  (M2).
- **AA-5 · Measure-first promotion.** *Mechanism:* rank a meter, an attested study and a model by regret reduction per
  dollar. KA-11's $10–20 M regret is resolved by 3–5 yr of metering, not T2 physics. *Cheapest test:* GATE-PHYS-01.

## 4. SPINE-CONFLICT list

- **SC-1 · §S7.3, INV-P9.** *Says:* parcels are conserved on exact as-received mass. *Evidence:* unscaled daily cover
  (W1); decay and leachate (E503). *Amend:* exact on scaled edges only; add `EstimatedMovement`, and a
  `TransformationAccount` with a signed residual.
- **SC-2 · §S7.3.** *Says:* composition is never a conserved column. *Evidence:* without conserved truth, PX-WST-05
  wins. *Amend:* claims agent-side; conserved `TruthParcel` vectors in the sealer.
- **SC-3 · §S7.3.** *Says:* AUF is "measured, never assumed". *Evidence:* AUF is a latent with three definitions,
  rank-1 without zones (KA-05, KA-16). *Amend:* a typed estimated latent with reported identifiability.
- **SC-4 · §S7.4.** *Says:* T0 is "LandGEM-style FOD with authority parameters". *Evidence:* W3 values are Tier 1 NMOC
  screening values; E301; 1.95× (KA-09). *Amend:* authority sets are never a tier. T0 is a labelled scenario band, and
  the regulatory verb is separate.
- **SC-5 · §S7.1.** *Says:* wastedb is genuine TSV. *Evidence:* TSV lacks closure, categoricals, US literals and year
  units. *Amend:* TSV plus a `wastedb-ext` sidecar; scope limited to matdb-shaped facts.
- **SC-6 · §S7.4.** *Says:* promote "only on a supported decision flip". *Evidence:* the rule is undefined; tier
  shopping is possible (PX-09); agg:3157 downgraded auto-promotion. *Amend:* common tier + `FlipWitness` +
  measure-first; manual at M1, automatic from M2.
- **SC-7 · INV-P11.** *Says:* a policy pays the shadow price on consumed airspace. *Evidence:* between surveys,
  agent-side consumption is an estimate (PX-04). *Amend:* terminal marks use a sealer truth survey.
- **SC-8 · §S7.3.** *Says:* supports run from load to cell lift. *Evidence:* gas and settlement need cohorts. *Amend:*
  add `CohortYear`; make the placement cohort mandatory.

The three that matter most are SC-1, SC-2 and SC-4. Each changes a core type or a gas decision.

## 5. Anomalies and unknowns

- **AN-B1-01.** Three FrankenSim pins in one day: R1 `f6ab9627`, MOR `ca0860ba`, HEAD `fce57c91` (3 and 1 commits
  later; 19 dirty entries). Parity needs one clean pin (OPEN-MAT-2).
- **AN-B1-02.** carrot-raw fractions sum to exactly 1.000, but nothing enforces it: upstream closure is a convention.
- **AN-B1-03.** E301's "GHGRP oxidation 0.10" is one member of a set: from RY2013, W4 gives 0.0/0.10/0.35/0.25 by
  cover and flux, so authority packs need edition and condition axes.
- **AN-B1-04.** fs-qty has no day or year unit and `d` is deci, so every per-year rate carries a source literal and a
  `YearBasis`.
- **AN-B1-05.** E213's "≈ 1.9% at 1 Mt/yr" implies ~0.72 t/cy (KA-WST-08 uses 0.60). "AUF" appears as st/cy, lb/cy and
  cy/t (E108); external definitions are unknown (OPEN-AIR-1).
- **AN-B1-06.** If HH ends (E203), the public k/L0 calibration corpus freezes at RY2023. Run TS-6 first, or on the EIP
  FOIA copy (licence unstated).
- **AN-B1-07.** The Giroud j-factor and LandGEM's sub-year convention are [U]. KA-WST-13 and GATE-LFG-01 need oracle
  parity before admission.
