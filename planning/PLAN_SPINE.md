# PLAN SPINE — FrankenWaste (binding conventions for every plan writer)

Status: v0.2 (2026-11-30), post-adjudication (ADJ-01..28 in `planning/brenner/analyses/ADJ_lead.md`). Owner: lead operator. Every writer of
`COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md` follows this file. A deviation goes back to the lead, not into
prose. Brenner passes B1–B4 and the cross-exam may amend §S7–§S10. The lead's adjudication
(`planning/brenner/analyses/ADJ_lead.md`) records each amendment, and §S12 lists them by ruling id.

## S1. Names (ADR-NAME-01)

- Product: **FrankenWaste**. Repo: `~/projects/franken_waste_management`.
- Crate prefix: **`fwaste-`**.
- Binaries:
  - `fwaste`: the CLI.
  - `fwasted`: optional service.
  - `fwaste-sealer`: sealed truth. Its own package and binary, running under its own OS user from M0.
  - `fwaste-verify`: offline auditor, std-only.
  - `fwaste-mirror`: non-agent public-data mirror, own account, ingest closure.
  - `fwaste-mcp`: MCP projection, own closure.
  - `fwaste-tui`: read views, M2+.
- Refusal codes: **`FWASTE-REF-nnn`**. Env vars: `FWASTE_*`. File magic: `FWST`.
- Why (E058):
  - `fw` is franken_whisper's binary in this workspace.
  - `fa`/`fad` belong to franken_accounting, which the integration invokes as `fa --json`.
  - `fwm` is taken on crates.io.
  - `fwaste`, `fwaste-core`, `fwaste-cli` and `franken-waste` returned 404 on crates.io on 2026-11-30.
  - "Waste" is the domain word every agent and operator already uses for the whole chain, from cart to closure.
- Default if the owner does not ratify by M0: keep `fwaste-` (OPEN-NAME-1; fail-closed default is `fwaste-`).
- Flagship archetypes are **`FL-n`**, not `FA-n`. In this program `FA` always means franken_accounting.

## S2. Labels and tags (inherited from franken_mining and franken_aggregates, unchanged)

**Labels.**
- **FACT**: verified. Cite `path:line@commit`, a command, a URL with access date, or a MOR_CASE `E###`.
- **DESIGN**: proposed.
- **HYPOTHESIS**: testable, untested.
- **TARGET**: a measurable goal.
- **OPEN**: unresolved. Always carries an owner, a deadline milestone and a **fail-closed default**.
- **[U]**: literature or source not verified locally.

**Anchors.**
- MOR_CASE `E###`. FACT-R rows are owner-research reports, so cite them as "reported".
- Brenner hypotheses `H-B<n>-<x>`; cross-exam `X<n>`; adjudication rulings `ADJ-<n>`.
- MOR audited claims `C###`; idea-wizard ideas `IW-nn`.

**No naked numbers.** Every number carries:
- units;
- support: stop, lift, route-day, truck, load, cell, site, market, state, nation;
- basis:
  - short ton vs metric tonne;
  - as-received vs dry vs volatile solids;
  - loose vs compacted vs in-place volume;
  - posted vs contracted vs internal vs net-of-intercompany price;
  - gross vs net revenue;
  - US GAAP vs IFRS;
- as-of date;
- whether it is FACT, DERIVATION (inputs shown) or ASSUMED.

## S3. ID families

| Family | Form | Example |
|---|---|---|
| Goals / non-goals / anti-goals | `GOAL-n`, `NONGOAL-n`, `ANTI-n` | ANTI-4 |
| Program bets | `BET-n`; area bets `BET-<AREA>-n` | BET-TWIN-2 |
| Architecture decisions | `ADR-<AREA>-nn` | ADR-LF-03 |
| Invariants | `INV-P<n>` (program), `INV-<AREA>-n` | INV-AIR-2 |
| Guards | `G-<NAME>-n` | G-WALL-1 |
| Refusals | `FWASTE-REF-nnn` (blocks in §S10) | FWASTE-REF-712 |
| Gates | `GATE-<AREA>-nn` | GATE-SEAL-01 |
| Kills | `KILL-<AREA>-<n|NAME>`, each with a pre-named fallback | KILL-WEDGE-SPLIT |
| Open items | `OPEN-<AREA>-n` (owner, deadline milestone, fail-closed default) | OPEN-SCOPE-1 |
| Risks / pre-mortem | `RISK-nn`, `PM-n` | PM-3 |
| Known answers | `KA-WST-nn` (domain), `KAT-WST-nn` (accounting/tax via FA) | KA-WST-07 |
| Planted exploits | `PX-WST-nn` | PX-WST-04 |
| Formats | `FMT-<NAME>-n` | FMT-ENV-1 |
| Upstream asks | `UA-<REPO>-<n>` (FSIM, FA, AS, FSQL, FMCP, FTUI, FSCI, SITEWORK) | UA-FSIM-W05 |
| Work packages | `WP-nn` | WP-06 |
| Beads (plan) | `BD-nnn`; table `\| Bead \| Title \| Depends on \| Done when \|` | BD-031 |
| Milestones | `M0` month 3 · `M1` month 6 · `M2` month 12 · `M3` month 18 · `M4` month 24 | M2 |
| Flagship archetypes | `FL-1`…`FL-7` (where it must work; question_of_record.md) | FL-2 |
| Flagship programs | `FP-1`…`FP-10` (cross-archetype capabilities) | FP-3 |

**Areas.** Use these, not synonyms. Writers keep them in this order:

- Program and substrate:
  - `NAME`: naming.
  - `PROG`: program-level kills and OPEN items.
  - `CORE`: ids, units, time, money.
  - `CLAIM`: claims, evidence classes, absence.
  - `LEDGER`: journal, CAS, replay.
  - `RT`: runtime.
  - `SUB`: substrate postures and closures.
  - `DATA`: public-data lane.
  - `GEO`: geography, road network, drive time.
  - `TWIN`: national and market twin.
  - `MAT`: wastedb, materials, composition.
- The waste chain:
  - `STREAM`: waste parcels, custody, scale tickets, mass balance.
  - `CUST`: accounts, service agreements, billing, revenue assurance.
  - `CONT`: carts, containers, compactors.
  - `ROUTE`: collection routing and route-days.
  - `FLEET`: trucks, maintenance, fuel/CNG/EV, spares.
  - `LABOR`: drivers, helpers, mechanics, safety, labour agreements.
  - `XFER`: transfer stations, long haul, rail and barge.
  - `MRF`: recycling facilities and sort lines.
  - `SCRAP`: metal recovery, commodity grades, sale to buyers.
  - `ORG`: organics, compost and AD.
  - `CND`: construction and demolition.
  - `LF`: landfill operations, cells, compaction, cover.
  - `AIR`: the airspace ledger, surveys and capacity.
  - `LFG`: landfill gas, flare, power, RNG, environmental attributes.
  - `LEACH`: leachate and water.
  - `CLOSE`: closure, post-closure, financial assurance.
  - `OBL`: permits, compliance, PFAS, enforcement, community.
- Commercial, money and decisions:
  - `MKT`: pricing, tipping fees, churn, commercial desk.
  - `MUNI`: municipal contracts, franchises, RFPs, rate cases.
  - `WALL`: competition wall.
  - `FIELD`: connectors and the Shadow twin of record.
  - `ACCT`, `TAX`.
  - `CAP`: capital, M&A, expansion.
  - `DEC`: DecisionCards, PlanOfRecord.
- Gym, agents and verification:
  - `GYM`, `SEAL`, `FCST`.
  - `AUTH`: agency, mandates.
  - `SURF`: agent surface.
  - `LIC`: licensing.
  - `SCOPE`: allowlists.
  - `VERIFY`.
  - `PROC`: evidence procurement.
  - `STUDY`: operator-run studies, evaluation designs.

## S4. Plan outline (parts)

- Part 0 Document control
- Part I Thesis
- Part II Epistemic core
- Part III The waste enterprise end to end
- Part IV The national landfill and disposal-market twin
- Part V The gym, agency and the agent surface
- Part VI Substrate, suite, FrankenSim and data
- Part VII Verification, gates, kills and risks
- Part VIII Milestones, work packages and beads
- Appendices

§S8 gives the section-level outline.

## S5. "Implemented" (seven parts; inherited)

A capability is Implemented only when all seven hold:
1. Its code is merged.
2. Its CONTRACT.md states inputs, outputs, invariants, refusals and no-claims.
3. It has unit tests and at least one known-answer or oracle test.
4. Its gate record exists, with the arithmetic and the command that produced it.
5. It is reachable from a registered verb, or is a library used by one.
6. Its claims carry evidence class and provenance.
7. A fresh agent can use it from `fwaste robot-docs` alone.

Anything less is "exists", "scaffolded" or "planned". Say which.

## S6. Style

Decisions, not essays. Short paragraphs; tables for registers. Each subsystem section follows this order:
1. **What it owns and decisions served** (base rates as FACT).
2. **Verdicts on method**: candidate | verdict | role, with `H-B` and `X` anchors.
3. **Decisions**: each ADR with a one-paragraph why.
4. **Types and interfaces**: Rust sketches, DESIGN.
5. **Invariants and guards**.
6. **Refusals**: code, exit, next action.
7. **Verbs**: `fwaste <noun> <verb>`.
8. **Gates and kills**: arithmetic shown or cited.
9. **OPEN**.
10. **What it does not claim**.

Lines ≤ 118 columns. No process history in body prose beyond anchor tags.

## S7. Program-level choices (v0.2: adjudicated; each item names its ADJ ruling, which governs on any conflict)

1. **Postures** (inherited from aggregates E020; B4 tests).
   - Six postures: Consume, Lift, Data, Worker, Oracle, Pattern.
   - Cargo closures:
     - `main`: `asupersync =0.7.0` slim-runtime-profile + process; one package id, owned by `fwaste-runtime`;
       stable toolchain.
     - `ingest`: `fsqlite =0.5.1`, isolated.
     - `mcp`: `fastmcp-rust =0.14.0`, from M2.
     - `oracle`: dev-only. HiGHS; a reference VRP solver; NetworkX; SciPy; `fsci-*`; PROJ/GDAL/PDAL; EPA LandGEM.
     - A closure is created only when an admitted consumer needs it.
   - franken_accounting runs strictly out of process (`fa --json`, digest-pinned Worker) (E043–E046).
   - FrankenSim is never linked in v1 (E047, E049, E056). Instead:
     - stable leaf files are lifted with hashes;
     - the `wastedb` packs are authored as genuine matdb TSV and compiled by `xtask matdb-pack` as an Oracle on the
       verification runner;
     - physics FrankenSim lacks is waste-owned, with its upstream asks filed (UA-FSIM-W01..W12).
   - Kernels never see a `Cx`.
2. **Admission** (inherited). A Consume row is admitted only when `xtask check-stack-use` proves all of:
   - one runtime package id per closure per target;
   - a non-test `asupersync::Cx` call site that a normal command reaches;
   - exactly one durable event through retry;
   - native timeout and reap;
   - exact retry after a lost acknowledgement that followed a commit;
   - a passing `LabRuntime` determinism protocol.
3. **Three durable state families** (ADJ-01, ADJ-02 govern; text below amended). Every quantity lives in one of:
   - **Waste parcels**: support-typed lots with append-only custody movements. Integer µg arithmetic is exact; a
     ticket is a measurement with a scale class; exact conservation holds across scaled edges only; unscaled
     moves are `EstimatedMovement` intervals; transformations post a `TransformationAccount` (wet-mass budget plus
     separate carbon budget). Sealed `TruthParcel` component vectors live only in the sealer.
     Supports include a load, a lift aggregate, a bale, a trailer, a roll-off box and a cell lift. Composition,
     moisture, volatile solids and energy content are method-bound claims on a parcel, never conserved columns.
   - **Airspace ledgers**: one per disposal unit and cell. Permitted envelope, surveyed surfaces by epoch,
     consumption by surface differencing, a settlement-recovery claim, and an airspace utilization factor (AUF, tons
     placed per cy consumed) that is *measured*, never assumed; typed Gross / NetApparent / WasteOnly with reported
     identifiability (Full vs ApparentOnly); `PhysicalSettlement` separate from `AuthorizedReusableVolume`.
   - **Service measures** (ADJ-01c): lifts, pulls, billed loose cy, container-days. Contract quantities, never
     conserved, never converted to mass without a weighed disposition.
   - Volume is never conserved. It is a state-indexed measurement: loose, cart, compacted in truck, baled, in place
     with cover. Tons convert to cy only through a measured density at a named state.
4. **Fidelity tiers** (ADJ-03, ADJ-05). Every physical model starts at T0 and is promoted on a FlipWitness whose
   resolving measurement has bounded error/delay/bias, or as a labelled `SafetyPromotion`; never for realism.
   Routes: T0 CA + ceil counts + adjacency slack *screen*; T1 τ + insertion/removal with executable schedule
   witness; VRP is the decision-boundary solver and Oracle. Original tier text:
   - **T0**: regime-conditioned empirical (route-hours by density class, AUF by site, LandGEM-style FOD with
     authority parameters, HELP-lite water balance, MRF partition slates).
   - **T1**: site-calibrated (street-network VRP with weight and volume capacity, calibrated FOD with assimilated
     collection, settlement laws, Giroud head, calibrated sort-line partition).
   - **T2**: fields and stochastic DES (traffic and queues, 2D/3D gas and heat, slope stability).
5. **Markets** (B3 tests).
   - Disposal markets are drive-time and transfer-reach catchments, never states or counties. The DOJ precedent
     is 25–35 mi (E140).
   - Collection markets are route-adjacency territories.
   - **Airspace scarcity** is a shadow price from a long-horizon disposal-network problem: value per cy at the
     margin of exhaustion, discounted. It is never a market quote.
   - **Internalization** is decided on consolidated incremental cash. Internal transfer prices are reporting
     choices and are invariant for consolidated cash (KAT-W3, E125, E403).
   - Prices are conditional delivered-cost limit prices over an explicit feasible path set (capacity, contract,
     switching cost, law tags); catchment = dominance set; radius is a screen; `LegalMarketDefinition` separate
     (ADJ-11). λ regime-tagged interval with dual certificate; long-haul cap conditional on alternative capacity;
     per-ton λ/ρ_stream admissible; book value never an identity (ADJ-12).
   - Baselines (ADJ-11): every claim names `B-LDC` (feasible least-delivered-cost) or `B-CUR` (current routes and
     dispositions). The v0.1 "nearest posted" baseline is withdrawn.
6. **Twin** (B4 tests). One public evidence spine, with two views:
   - a **national disposal-asset view**: every US/Canadian landfill as a `Site` with `Unit`s, `RegRecord`s, dated
     `LegalEntity` edges and `Event`s (E206, R3 §5);
   - a **market view**: catchments, regional disposal life, transfer reach.
   - Site quantities are **QuantitySets** (one member per method; intersection; typed contradictions); grades A/B/C
     sit on identity edges only (ADJ-20). Coverage tiers Catalogue / QuantifiedOneMethod / DecisionGrade.
   - GHGRP cumulative = hist ∪ annual, deduped per facility-year (E609). Remaining = C(t) − W(t) built from parts;
     DecisionGrade needs a third source. Envelope staleness grows with time since last envelope event.
   - Bitemporal as-known-at replay for all calibration and validation (GATE-DATA-02).
   - Mirror GHGRP HH/TT and LMOP in week 1 (E203, E205); state acquisition priority PA, IN, CO, AZ, TN, OR, KY.
7. **Gym** (inherited E017; B4 tests the waste terminal marks).
   - The scored unit is a committed **ConfirmationRequest** over a hashed **PolicyArtifact**, against a
     pre-qualified baseline slate. Runs are paired on seed × season or shared-shock blocks, α_i = 0.05/[i(i+1)],
     and the scorer sees receipts only.
   - Six clocks: Event, Hour, Day, Week, Quarter, Year. Five season kinds: Dispatch, Cell, Commercial, Franchise,
     Airspace; `LiabilityTail` is an evaluator (ADJ-15).
   - Score = consolidated cash + sealed continuation value of stock at horizon; per-load λ is a diagnostic only
     (ADJ-13). Constant $/cy marks are killed; sealed PV schedule p(t) (ADJ-14).
   - Hard obligations are checked before cash.
   - Terminal marks value remaining airspace, open liabilities (ARO, post-closure, remediation) and the customer
     book at sealed values. A policy cannot win by burning airspace, deferring maintenance or exiting before its
     liabilities mature.
   - Sealed truth lives in `fwaste-sealer` under a separate OS user.
8. **Agency** (inherited E018).
   - One envelope over four worlds: `Sim`, `Replay`, `Shadow`, `Reality`. Only Sim executes modelled business
     effects.
   - No production actuation exists in any build. That includes dispatch, scale, billing, pricing, permit filing,
     emissions reporting, banking and securities.
   - A mandate grants scope. Admission is an atomic predicate on the joint change in shared state at one durable
     Sim company cell: trucks, driver tokens, scale lanes, gate capacity, cell faces, airspace, obligations; at most
     one of two conflicting feasible actions admits, identically after lost-ACK replay (ADJ-24).
   - A score never grants authority.
9. **Money** (inherited; E043–E046).
   - FA receipts are the authority for posted money.
   - FrankenWaste computes every estimate and passes it as a reviewed Workpaper: depletion, ARO layers, accretion,
     remediation, self-insurance, RIN/LCFS, NRV.
   - Postings are monthly site-family summaries, never tickets, lifts or route-days.
   - The gym books nothing in FA (`NotBookedInFA`).
10. **Competition wall** (inherited E019; B3 tests the waste specifics).
    - No non-public competitor data enters any store.
    - Pricing is scoped per firm.
    - No multi-firm joint optimisation, and no shared adaptive market in operator benchmarks.
    - Rivals are frozen synthetic policies.
    - Legal constraints are constraints, never priced.
    - Public DOJ decrees and public filings are admissible evidence. A rival's posted gate rate is admissible only
      as a public record with its as-of date.
    - W1–W10 (B3) are controls, not proof of lawful conduct (ADJ-19); counsel review before any multi-tenant pilot.
11. **Scope control.** Milestone-locked crate and verb allowlists (`xtask check-allowlist`, GATE-SCOPE-01), not LOC
    budgets. The main workspace stays ≤ 12 crates through M1 (§S9). Delivery is budgeted by executable KAs, seams
    (13) and staff-weeks via the M1 KA-to-module matrix, never by crate count (ADJ-27).
12. **Scope of waste** (B4 tests).
    - In: non-hazardous solid waste — MSW, C&D, industrial non-hazardous, special waste under a profile —
      collection, transfer, recycling, scrap, organics, landfill, LFG/RNG, closure.
    - Scope by role (ADJ-25): `Operated` / `Node` / `Catalogue`. WTE and Subtitle C facilities enter as `Node`
      from M0. Operating WTE, hazardous treatment, medical and E&P waste are OPEN extensions with entry gates
      (OPEN-SCOPE-1).
    - Clean Harbors-type users are served for their non-hazardous assets and through the national twin.

## S8. Section-level outline (DRAFT; numbering fixed at integration)

**Part 0 Document control.**
- §0.1 How to read: labels, anchors, tags.
- §0.2 How this plan was produced: MOR_CASE, research R1–R3, Brenner B1–B4 + cross-exam, idea wizard, MOR P01–P02
  and audit, fresh-eyes reviews.
- §0.3 Decision register (ADR index).
- §0.4 "Implemented".
- §0.5 Change control.

**Part I Thesis.**
- §1 What "solving waste management" means:
  - the asymmetric paradox (disposal assets are semi-public, collection economics are private);
  - its resolution.
- §2 Where the money is: value levers by clock and measurability, from P01.
- §3 Program bets with falsifiers.
- §4 Readers and users, with worked journeys (agent and human).
- §5 Goals, non-goals, anti-goals.
- §6 Flagships FL-1…FL-7, programs FP-1…FP-10, and the wedge.
- §7 What was learned from franken_mining and franken_aggregates (rules).

**Part II Epistemic core.**
- §8 Claim, evidence classes, knowledge states, measurand families, absence classes, UU forms.
- §9 Units and bases:
  - mass (short ton, tonne, lb);
  - volume states (loose, cart, compacted, baled, in place);
  - moisture basis;
  - energy (MMBtu, kWh, RIN gallons);
  - money; time (`WasteTime`, six clocks, as-of, bitemporal).
- §10 Spatial support: road network, drive time, catchments.
- §11 Forecast registry, proper scores, monitors.
- §12 Guards, refusals, exit codes, no-claim flags.
- §13 Ledger, CAS, provenance, determinism classes, replay.

**Part III The waste enterprise end to end.**
- §14 Waste streams, parcels and custody (scale house, tickets, mass balance).
- §15 Customers, service agreements, billing and revenue assurance.
- §16 Containers and service design.
- §17 Collection routing and the route-day (marginal vs average cost).
- §18 Fleet: trucks, maintenance, fuel and energy, spares.
- §19 Labour and safety.
- §20 Transfer, long haul, rail and barge.
- §21 MRFs and sort lines.
- §22 Scrap metal and commodity sales.
- §23 Organics and C&D.
- §24 Landfill operations: cells, compaction, cover, daily operations.
- §25 The airspace ledger: surveys, density, settlement, capacity, expansion.
- §26 Landfill gas, power, RNG and environmental attributes.
- §27 Leachate and water.
- §28 Closure, post-closure and financial assurance.
- §29 Obligations: permits, compliance, PFAS, enforcement, community.
- §30 Markets, tipping fees, pricing and churn (with the wall).
- §31 Municipal contracts, franchises and RFPs.
- §32 Field operations, connectors and the Shadow twin of record.
- §33 Accounting, tax and the FA bridge.
- §34 Valuation, capital allocation, expansion and M&A.
- §35 DecisionCards, PlanOfRecord and the company tier.

**Part IV The national landfill and disposal-market twin.**
- §36 The public evidence spine and identity.
- §37 Per-landfill twin cards: admissible sets for capacity, tons, WIP, gas, owner, life, tip fee.
- §38 Remote estimation: 3DEP DEM differencing, imagery, plumes.
- §39 Disposal markets: catchments, regional life, transfer reach, the scarcity index.
- §40 Canada.
- §41 Twin-to-gym world generation and twin-to-decision rules.

**Part V The gym, agency and the agent surface.**
- §42 The gym: unit of work, event kernel, clocks and seasons, worlds and misspecification families, baselines,
  terminal marks, planted exploits, power, the real-world forecast lane.
- §43 Agency and assurance: four worlds, mandates, action classes, admission, scorecards, quarantine.
- §44 The agent surface: verb registry, CLI, envelope, robot-docs, triage, MCP, TUI, GATE-AGENT-01.

**Part VI Substrate, suite, FrankenSim and data.**
- §45 Postures, closures, pins, one `Cx`.
- §46 Crate atlas and scope control.
- §47 FrankenSim and the wastedb expansion (packs, laws, UA-FSIM-W*).
- §48 Public-data lane: sources, mirrors, licence tiers T1–T4, MVC-0/1/2.
- §49 franken_accounting bridge and upstream asks (UA-FA-WM-*).

**Part VII Verification, gates, kills and risks.**
- §50 Verification doctrine.
- §51 Gate register with arithmetic.
- §52 Kill criteria and fallbacks.
- §53 Pre-mortem and risk register.
- §54 OPEN register.

**Part VIII Milestones, work packages and beads.**
- §55 Milestones M0–M4 with exit criteria.
- §56 Work packages.
- §57 Bead table.

**Appendices.**
- A Brenner register.
- B Idea-wizard outcomes.
- C MOR audited findings.
- D Math compendium.
- E Public-data catalog.
- F Licensing and confidentiality.
- G Glossary.
- H Registry schemas.
- I Refusal catalog.
- J Calibration anchors.
- K Known answers and planted exploits.

## S9. Crate atlas (PROVISIONAL; B4 tests). Modules first, crates when a boundary is earned.

**Rules.**
- The main workspace has ≤ 12 crates through M1, excluding `xtask`; ingest has ≤ 2.
- Every module is written with its future crate boundary: its own CONTRACT section and no back-edges.
- Main targets stable Rust (GATE-SUB-STABLE-01).
- A package is never evidence of a seal. GATE-SEAL-01 needs a positive replay and a denied-read witness.

| Workspace | Crate | From | Modules → later crate (unlock) | Owns |
|---|---|---|---|---|
| main | `xtask` | M0 | — | allowlists, lifts, stack-use check, registry generation, matdb-pack parity, gate records |
| main | `fwaste-wire` | M0 | `envelope`, `exchange`, `noclaim`, `fa_intent` | std+serde types shared by all closures; `NoClaimFlags` |
| main | `fwaste-core` | M0 | `ids`, `units`, `time`, `money`, `refusal`, `kernelctl`, `claim`, `registry`, `authz` (→ M2) | ids, `Qty` with mass/volume-state/moisture/energy bases, `CustodyMass`, `WasteTime`, `Money(i128)`, Claim, Charter/Mandate types |
| main | `fwaste-ledger` | M0 | `cas`, `journal`, `witness`, `replay`, `forecast_registry` | journal, CAS, effect keys, register-before-resolve |
| main | `fwaste-runtime` | M0 | `fa_bridge` (→ M4), `supervise` | sole asupersync owner; regions, budgets, cancellation, subprocess supervision |
| main | `fwaste-sealer` | M0 | `seeds`, `truth`, `open`, `custody` | own package/binary/OS user; sealed seeds, misspecification parameters, terminal-mark tables |
| main | `fwaste-verify` | M0 | `known_answers`, `oracles`, `scores`, `monitors`, `gates` | std-only offline verification and gate records |
| main | `fwaste-cli` | M0 | `verbs` (generated from `registries/verbs.toml`), `envelope`, `robot_docs` | binary `fwaste` |
| main | `fwaste-stream` | M1 | `parcel`, `ticket`, `custody`, `balance`, `wastedb` (lift + pack reader), `profile` | parcels, scale tickets, mass balance, composition claims, special-waste profiles |
| main | `fwaste-collect` | M1 | `account`, `service`, `container`, `route`, `routeday`, `fleet`, `labor`, `assure` (→ M2) | customers, service agreements, route-days, VRP, disposal trips, fleet, revenue assurance |
| main | `fwaste-disposal` | M1 | `landfill`, `airspace`, `cell`, `lfg`, `leachate`, `closure`, `transfer`, `mrf` (→ `fwaste-recover` M2), `scrap` | disposal and processing nodes, the airspace ledger, gas, closure liabilities |
| main | `fwaste-gym` | M1 | `world`, `env`, `policy`, `baselines`, `arena`, `exploits`, `market` (→ `fwaste-market` M2) | event kernel, PolicyArtifacts, ConfirmationRequests, receipts; synthetic rivals |
| ingest | `fwaste-mirror` (bin) | M0 | — | non-agent mirror, CAS snapshots, endpoint sentinel |
| ingest | `fwaste-ingest` | M0 | `sources`, `licence`, `quarantine`, `dialects`, `spine`, `crosswalk`, `compile` | adapters, tiers, the landfill identity spine, A/B/C cross-walk |
| M2 unlock | `fwaste-twin`, `fwaste-market`, `fwaste-recover`, `fwaste-authz`, `fwaste-field`, `fwaste-decide`, `fwaste-mcp` (own closure), `fwaste-geo` (ingest; road network) | | | |
| M3 unlock | `fwaste-tui`, `fwaste-capital`, `fwaste-remote` (ingest; lidar/imagery) | | | |
| M4 unlock | `fwaste-fa-bridge`, `fwaste-acctpack` | | | |
| oracle | `fwaste-oracles` (dev-only) | M0 | | HiGHS, a reference VRP solver, NetworkX, SciPy, fsci-*, LandGEM, PROJ/GDAL/PDAL, `xtask matdb-pack` |

## S10. Refusal code blocks (writers allocate inside their block; Appendix I consolidates)

| Block | Meaning | Owner part |
|---|---|---|
| 100–199 | Domain law and semantics: units, mass basis, volume state, density-as-conversion, moisture basis, energy basis, composition closure | II, III |
| 200–249 | Evidence, provenance, staleness, claim support; matdb `Estimated` answers; authority parameters queried as measurements | II, VI |
| 250–299 | Data lane: licence tiers, confidentiality, quarantine, mirrors, circular validation | VI |
| 300–399 | Authority, mandate, worlds, shared-resource admission, SoD, release | V |
| 400–489 | Claim limits: counterfactual not observable, contrast-only, twin support exceeded, legal constraint priced, unbudgeted unknowns | III, IV |
| 490–499 | No-claim wording guards | II |
| 500–599 | Integration: substrate, FA bridge (501–529), workers, oracles, MCP transport | VI |
| 600–699 | Gym: invalid request, insufficient power, unreleased outcome, sealed-truth access, terminal-mark tampering | V |
| 700–799 | Market wall and commercial: non-public competitor input, joint pricing, below-cost predatory quote, rival tracking, customer-data confidentiality | III |
| 800–899 | Operations and physics: route and fleet infeasibility, out-of-validity physics, unsupported regime, airspace overdraw, permit-limit breach, unprofiled special waste | III |
| 900–949 | Twin: identity merge below grade B, site claim from aggregate fit, rescinded/withheld source, coordinate defect | IV |

**Exit codes** (E026):

| Code | Meaning |
|---|---|
| 0 | OK |
| 2 | Usage |
| 3 | Domain-law refusal |
| 4 | Degraded (partial result, reasons listed) |
| 5 | Foundation I/O |
| 6 | Conflict / stale |
| 7 | Safety / authorization |
| 8 | Verification failure |
| 9 | Outcome unknown; never retry blindly |

- An `Indeterminate` claim is a successful result (0 or 4), not 9. Never use exit 1.
- franken_accounting's exit table differs; the bridge translates it.

**No-claim flags (eight).** Each is hard-wired `false` as a ZST with no setter:
- `execution_authorized`
- `regulatory_compliance_claim`
- `engineering_signoff`: no PE seal; liner, slope, cover and gas-system design are never certified.
- `capacity_disclosure_claim`: airspace figures are not SEC/IFRS disclosures and not permit capacity
  determinations.
- `emissions_report_claim`: not a GHGRP, Title V or NSPS/EG report.
- `waste_acceptance_determination`: never a hazardous/non-hazardous determination or profile approval.
- `competition_law_clearance_claim`: confirmed (ADJ-19).
- `billing_entitlement_determination`: never determines what a customer is legally owed or must pay (ADJ-10).

## S11. Program invariants every part respects

- **INV-P1.** Sealed truth, world seeds, misspecification parameters, terminal-mark tables and scorer secrets live
  in `fwaste-sealer` under a separate OS user. They are never in files readable by the agent account. GATE-SEAL-01
  attacks this.
- **INV-P2.** No number exists without units, support, basis, as-of time and evidence class.
- **INV-P3.** Sim/Replay/Shadow receipts never satisfy a Reality release guard. No actuator toward real dispatch,
  scale, billing, pricing, permitting, reporting, banking or securities systems exists in any build.
- **INV-P4.** Forecasts are registered before their resolution data exist, under an independent time witness.
- **INV-P5.** Kernels are pure functions of (inputs, KernelCtl). The same inputs, build and determinism class give
  identical outputs.
- **INV-P6.** Legal constraints are constraints, never priced: permit limits, Subtitle D, NSPS/EG, Title V, hours
  of service, weight limits, flow control, franchise exclusivity. None of the seven no-claim properties is ever
  asserted.
- **INV-P7.** One asupersync package id exists in the main closure. FrankenSim and franken_accounting are never
  linked.
- **INV-P8.** No non-public competitor data enters any store. There is no joint pricing across firms and no shared
  adaptive market in an operator benchmark.
- **INV-P9.** Custody arithmetic is exact integer micrograms (`CustodyMass(i128)`), so lb and kg tickets convert
  exactly; conservation is asserted only across scaled edges; every unscaled move and transformation is a typed
  interval or signed residual account (ADJ-01).
  - Volume is never conserved.
  - Tons ↔ cy happens only through a measured density at a named volume state.
  - No plug closes a mass balance. A residual is a signed, reported account.
- **INV-P10.** A public-twin claim never exceeds the support of its evidence: unit, site, market, state, nation.
  Calibration and validation never share an input path.
- **INV-P11.** Airspace is never consumed without a ledger entry. Each receipt shows an imputed scarcity margin per
  accepted load (diagnostic). The score counts airspace once, through the sealed terminal stock mark (ADJ-13).
- **INV-P12.** Every claim of lift names its baseline (`B-LDC` or `B-CUR`) and its study design; a Shadow study
  claims contrast only unless randomized (ADJ-11, ADJ-26).
- **INV-P13.** Every calibration and validation reads sources as known at the forecast date (bitemporal; ADJ-20).

## S12. Amendments log

- v0.1 (2026-11-30): initial spine from MOR_CASE E001–E503 and R1–R3, before the Brenner passes.
- v0.2 (2026-11-30): ADJ-01 (S7.3, INV-P9), ADJ-02 (S7.3), ADJ-03/05 (S7.4), ADJ-10 (S10 eighth flag),
  ADJ-11/12 (S7.5), ADJ-13/14/15 (S7.7, INV-P11), ADJ-19 (S7.10, S10), ADJ-20 (S7.6, INV-P13), ADJ-24 (S7.8),
  ADJ-25 (S7.12), ADJ-26 (INV-P12), ADJ-27 (S7.11, S9). ID renumbering per ADJ §5. S9 module placement:
  `assure` and `insert` in `fwaste-collect` at M1; `lambda` (LP + certificate) and `fold` (`NotBookedInFA`) in
  `fwaste-disposal` and `fwaste-gym` at M1; `quantityset` in `fwaste-ingest::compile`.
