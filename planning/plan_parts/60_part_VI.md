# Part VI — Substrate, suite, FrankenSim and data

Part VI fixes how FrankenWaste is built on the franken suite. It answers four questions:
1. What it consumes, lifts, links or never touches (§45).
2. How code is cut into crates without the sibling failure of planning 59 crates before code (§46).
3. How it uses, and adds to, FrankenSim's materials database (§47).
4. How public data and money cross their boundaries (§48, §49).

## 45. Postures, closures, pins and one `Cx`

### 45.1 What it owns

This section owns:
- the posture of every foundation dependency;
- the Cargo closures;
- version pins and `franken-stack.lock`;
- the stack-use admission test;
- the single asupersync runtime owner.

### 45.2 Decisions

- **ADR-SUB-01 (inherited E020; spine S7.1). Six postures.**

| Posture | Meaning | FrankenWaste uses |
|---|---|---|
| Consume | Link and call at a pinned version | asupersync `=0.7.0` (main); fsqlite `=0.5.1` (ingest); fastmcp-rust `=0.14.0` (mcp, M2); frankentui 0.11.1 (M3) |
| Lift | Copy std-only leaf files with hashes and provenance | Selected FrankenSim leaves (§47) |
| Data | Author data in the upstream's own format | `wastedb` as genuine matdb TSV (§47) |
| Worker | Run a pinned binary out of process | `fa --json` (§49); `xtask matdb-pack` on the verification runner |
| Oracle | Dev-only reference implementation | HiGHS, a reference VRP solver, NetworkX, SciPy, fsci-*, PROJ/GDAL/PDAL, EPA LandGEM |
| Pattern | Reuse a design, not code | Aggregates envelope, gym, agency, wall; mining verification doctrine |

- **ADR-SUB-02. Closures.**

| Closure | Contents | From |
|---|---|---|
| `main` | asupersync `=0.7.0` slim-runtime-profile + process; one package id owned by `fwaste-runtime`; stable toolchain | M0 |
| `ingest` | fsqlite `=0.5.1`, isolated; `fwaste-mirror`, `fwaste-ingest` | M0 |
| `mcp` | fastmcp-rust `=0.14.0`; `fwaste-mcp` | M2 |
| `oracle` | dev-only; never a runtime dependency | M0 |

  - A closure is created only when an admitted consumer needs it.
- **ADR-SUB-03 (spine S7.2). Stack-use admission.** A Consume row is admitted only when `xtask check-stack-use`
  proves all of:
  - one runtime package id per closure per target;
  - a non-test `asupersync::Cx` call site that a normal command reaches;
  - exactly one durable event through retry;
  - native timeout and reap;
  - exact retry after a lost acknowledgement that followed a commit;
  - a passing `LabRuntime` determinism protocol.
  - *Why:* lesson L3. Mining declared asupersync and had zero `asupersync::` call sites (E023). That is a dated
    historical finding: at the 2026-11-30 pin `692983af` mining has runtime source and pins asupersync 0.6.2, so
    current status is requalified, never assumed (review A21).
- **ADR-SUB-04. Kernels never see a `Cx`.**
  - Every physics, routing, λ, fold and scoring kernel is a pure function of (inputs, `KernelCtl`).
  - `fwaste-runtime` alone supervises them: regions, budgets, cancellation, and subprocess supervision of
    `fa`, `matdb-pack` and oracles.
- **ADR-SUB-05. Never linked in v1.**
  - FrankenSim: nightly `generic_const_exprs`, out-of-repo paths, churn, every capability ≤ L2 (E047, E054,
    E056).
  - franken_accounting: RED, asupersync 0.5.0, nightly `-Z bindeps` (E043).
  - Both cross a process or data boundary only.
- **ADR-SUB-06 (amended after review A21). Pins live in `franken-stack.lock` as a tested qualification matrix.**
  - Each row: crate; exact commit, source and checksum; toolchain; target; feature set (with
    `default-features = false` explicit where a slim stable closure is intended); protocol or schema version;
    the reachable consumer command; the behavioural test; the fallback; and a qualification expiry.
  - Package ids and source identities are audited from `cargo metadata`, not from `cargo tree` display output.
  - A source read never counts as a green integration. Out-of-process FA and the material compiler stay behind
    their process boundaries unless a concrete integration gate establishes equivalence.
  - **Observed pins (review, 2026-11-30; source-level reads only, no builds or tests):**

| Repo | Commit | Observation | Consequence here |
|---|---|---|---|
| asupersync | `1b6db0c1` | 0.7.0; slim-native profile and `process` feature exist; `deny(unsafe_code)` with permitted low-level modules | Main closure target; its unsafe boundary is inventoried, not hidden (ADR-SUB-07) |
| frankensim | `c07a095d` | Root has path dependencies (incl. `../asupersync`); `fs-matdb` is real; `LawParameter` has value and dimensions but no uncertainty field; `Unstated` maps to no-claim | Never linked (ADR-SUB-05); sidecar half-widths needed until UA-FSIM-W03 lands |
| frankensqlite | `96f1fd15` | main specifies asupersync 0.7; published fsqlite 0.5.1 uses 0.6.2; same package version on main is not registry equivalence | The `ingest` closure carries asupersync 0.6.2 through fsqlite `=0.5.1`; it stays isolated, and the checksum, not the version, is pinned |
| franken_mining | `692983af` | Pins asupersync 0.6.2; runtime source exists | E023's "zero call sites" is historical |
| franken_aggregates | `654ccc4a` | Five workspace members; ledger exposes CAS, cell, effect, frame, journal, reservation; distinguishes synced immutable puts from qualified durable commits | Pattern source for ADR-LEDGER-06; not evidence its simulator is complete |
| franken_accounting | `9ea10a6a` | Pins asupersync 0.5.0 with a source-alignment patch; journal states atomic transactions, first-committer-wins period law, append-only posts; `.dsr/repos.yaml` uses dsr, never GitHub Actions | Supports the Worker boundary (ADR-FA-02); no end-to-end readiness claimed |

  - The asupersync fallback is a bounded std-thread and socket supervisor (aggregates precedent, E042). It is used
    only if the admission test fails at M0.

- **ADR-SUB-07 (new; review A23). Memory safety and release are executable boundaries.**
  - Every FrankenWaste-owned production crate declares `#![forbid(unsafe_code)]`.
  - Native and unsafe substrate boundaries (asupersync's permitted low-level modules, fsqlite, any C or C++ or
    build-time tool) are inventoried per admitted closure and reviewed; Rust syntax alone is never offered as
    proof that the whole stack is safe. Numerical reference tools stay in the Oracle boundary.
  - Build, test, gate and release jobs are registered in dsr (Doodlestein Self-Releaser), as franken_accounting
    does. GitHub Actions is not used: a workflow file in the repository fails the policy gate.

### 45.3 Gates and kills

- **GATE-SUB-STABLE-01 (M0).** Main builds on stable. `cargo metadata` shows one asupersync package id per closure
  (0.7.0 in `main`; the isolated `ingest` closure records its own).
- **GATE-SUB-QUAL-01 (M0; new; review A21).** Every Consume and Worker row of the qualification matrix is
  qualified: the consumer binary is reproduced from the locked closure; one runtime identity is proven where
  required; real cancellation and a durable retry run through the consumer command; the FA and material worker
  protocols are qualified separately. A row past its expiry is re-qualified before use.
- **GATE-SUB-SAFE-01 (M0; new; review A23).** A planted `unsafe` block in product code, an unadmitted native linked
  dependency, and a `.github/workflows` file each fail the policy gate; the inventoried upstream unsafe boundary
  is listed with its reviewer.
- **GATE-SUB-ADMIT-01 (M0).** `xtask check-stack-use` passes all six conditions on `fwaste-runtime`.
- **GATE-FSIM-DRIFT-W (quarterly).** One FrankenSim pin across lifts, readers and parity; pin skew is zero
  (OPEN-MAT-2: today's skew is `f6ab9627` / `ca0860ba` / `fce57c91`).
- **KILL-SUB-ASYNC.** Trigger: GATE-SUB-ADMIT-01 fails at M0 + 4 weeks. Fallback: the bounded std supervisor, with
  asupersync re-admission reviewed at M2.

## 46. Crate atlas and scope control

### 46.1 Decisions

- **ADR-SCOPE-02 (spine S9). Modules first, crates when a boundary is earned.**
  - The main workspace has ≤ 12 crates through M1, excluding `xtask`. Ingest has ≤ 2.
  - Every module is written with its future crate boundary: its own CONTRACT section and no back-edges.
- **ADR-SCOPE-03 (ADJ-27). Delivery is budgeted by executable KAs, seams and staff-weeks.**
  - The crate cap is a scope tool and never evidence of delivery.
  - The M1 KA-to-module matrix (Appendix K.5) and one ticket-to-verifier trace are M0 exit criteria.
- **ADR-SCOPE-04. Milestone-locked allowlists.**
  - `xtask check-allowlist` refuses a crate, verb or dependency not allowed at the current milestone
    (FWASTE-REF-535 for verbs).

### 46.2 The atlas

| Workspace | Crate | From | Modules (→ later crate, unlock) | Owns |
|---|---|---|---|---|
| main | `xtask` | M0 | — | allowlists, lifts, stack-use, registry generation, matdb-pack parity, gate records (the runner binary `fwaste-gaterun`, ADR-VER-02) |
| main | `fwaste-wire` | M0 | `envelope`, `exchange`, `noclaim`, `fa_intent` | std+serde shared types; `NoClaimFlags` |
| main | `fwaste-core` | M0 | `ids`, `units`, `time`, `money`, `refusal`, `kernelctl`, `claim`, `registry`, `authz` (→ M2) | ids, `Qty`, `CustodyMass`, `WasteTime`, `Money(i128)`, Claim, Charter/Mandate |
| main | `fwaste-ledger` | M0 | `cas`, `journal`, `witness`, `replay`, `forecast_registry` | journal, CAS, effect keys, register-before-resolve |
| main | `fwaste-runtime` | M0 | `fa_bridge` (→ M4), `supervise` | sole asupersync owner |
| main | `fwaste-sealer` | M0 | `seeds`, `truth`, `open`, `custody` | own package, binary and OS user |
| main | `fwaste-verify` | M0 | `known_answers`, `oracles`, `scores`, `monitors`, `gates` | std-only offline verification |
| main | `fwaste-cli` | M0 | `verbs` (generated), `envelope`, `robot_docs` | binary `fwaste` |
| main | `fwaste-stream` | M1 | `parcel`, `ticket`, `custody`, `balance`, `wastedb`, `profile` | §14 |
| main | `fwaste-collect` | M1 | `account`, `contract`, `service`, `container`, `route`, `routeday`, `insert`, `fleet`, `labor`, `assure`, `pricing` | §15–§19, §31 |
| main | `fwaste-disposal` | M1 | `landfill`, `cell`, `airspace`, `lambda`, `fold`, `lfg`, `leachate`, `closure`, `obligation`, `transfer`, `mrf` (→ `fwaste-recover` M2), `scrap` | §20–§29, §33 |
| main | `fwaste-gym` | M1 | `world`, `env`, `policy`, `baselines`, `arena`, `exploits`, `school`, `market` (→ `fwaste-market` M2) | §42 |
| ingest | `fwaste-mirror` (bin) | M0 | — | non-agent mirror, CAS snapshots, sentinels |
| ingest | `fwaste-ingest` | M0 | `sources`, `licence`, `quarantine`, `dialects`, `spine`, `crosswalk`, `compile` (`twin_card`, `contradict`, `quantityset`), `field` | §36–§41, §48, §32 collector |

**Unlocks.**
- **M2:** `fwaste-twin`, `fwaste-market`, `fwaste-recover`, `fwaste-authz`, `fwaste-field`, `fwaste-decide`,
  `fwaste-mcp` (own closure), `fwaste-geo` (ingest).
- **M3:** `fwaste-tui`, `fwaste-capital`, `fwaste-remote` (ingest).
- **M4:** `fwaste-fa-bridge`, `fwaste-acctpack`.

### 46.3 Seams and split risks

- **Seams S1–S14** (B4 §1.5):
  - S1 record → claim;
  - S2 parcel → ticket → balance;
  - S3 ticket → airspace at measured AUF;
  - S4 route-day → disposal trip → gate queue;
  - S5 direct vs transfer;
  - S6 internalization;
  - S7 airspace → shadow → mark;
  - S8 gas FOD;
  - S9 ARO → FA workpaper;
  - S10 sealed confirmation → receipt → verifier;
  - S11 verb → envelope → refusal;
  - S12 twin → worlds;
  - S13 account → invoice;
  - S14 MRF slate → commodity → residue.
- The M1 budget counts the seams in the wedge's M1 scope. X1 counted 13 (ADJ-27). Appendix K.5 is the authority.
- **First split risk.** `fwaste-collect` now holds eleven modules. It splits along `assure`/`pricing` (→
  `fwaste-decide` M2) if its compile time or review load exceeds the M1 budget.

### 46.4 Gates and kills

- **GATE-SCOPE-01.** 7 main crates at M0; ≤ 12 through M1 (11 planned); ingest ≤ 2.
- **GATE-SCOPE-02 (M0; ADJ-27).** The KA-to-module matrix is version-controlled, and one ticket-to-verifier trace
  runs: S2 → S3 → S7 → E124 card → receipt → `fwaste-verify`.
- **KILL-SCOPE-1.** Trigger: a crate is added outside the allowlist. Fallback: remove it, or amend the spine through
  change control (§0.5).

## 47. FrankenSim and the `wastedb` expansion

### 47.1 What it owns and decisions served

This section owns how FrankenWaste uses FrankenSim's materials database (matdb) and how it **adds** waste
materials to it:
- the `wastedb` pack design;
- the sidecar;
- authority sets;
- market links;
- lifts;
- the upstream asks UA-FSIM-W01..W12;
- co-consumer registration on the sitework FS programme.

**Decisions served:** every decision that needs a material property:
- composition, moisture, VS, DOC and BMP for gas and diversion;
- bulk densities by state for payload and attribution priors;
- grades and sortability for MRF and scrap;
- geosynthetic interface cards for stability screens;
- leachate chemistry;
- gas species for RNG.

**Base rates.**
- matdb holds 877 seed + 118 kitchen packs, 6,431 claims and 2,739 observations. It has **no waste data**: 0 hits
  for landfill, leachate, biogas, MSW, compost, geomembrane, PFAS or lithium-ion (E051, E053).
- 97.2% of uncertainty rows are `unstated`, which reads as NoClaim at query.
- Units are SI-only: no lb, yd, short ton, gal, psi, Btu or scf.
- Every answer is `Estimated`. There is no admission path to `Validated` (E051; R1 §0.4).
- The matdb pipeline compiles TSV manifests and sources via `xtask matdb-pack` (compiler semantics v13; compiles
  twice, refuses nondeterminism) into binary packs, a FrankenSQLite index and typed queries (E050).

### 47.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| R1 lift + TSV + Oracle, no link (H-B1-4A) | SUPPORTED + sidecar | Default |
| Link FrankenSim now (H-B1-4B) | KILLED for v1 | Reviewed at M3 |
| Waste catalog → TSV (H-B1-4C) | WEAKENED → fallback | KILL-MAT-TSV |
| `wastedb` = matdb-shaped facts only (H-B1-4D) | SUPPORTED | Scope rule |

### 47.3 Decisions

- **ADR-MAT-01. `wastedb` scope is matdb-shaped facts only.**
  - Material properties, authority parameter sets and market index links.
  - Site latents (in-place density, AUF) stay in the claim store, never in packs.
- **ADR-MAT-02 (amended by ADJ-04 and review A22). Genuine TSV + a `wastedb-ext` sidecar, bound as one
  `WasteMaterialBundle`.**
  - The bundle identity binds the pack root, the sidecar root, schema and evaluator versions and every required
    foreign key. A consumer cannot evaluate the pack alone or mix sidecar versions.
  - Each query declares its indispensable fields. A missing sidecar field refuses; it never defaults.
  - The sidecar share is a maintainability signal. Correctness is the complete preservation of every
    decision-controlling field.
  - Packs are authored as genuine matdb TSV.
  - The sidecar holds what matdb cannot yet express: closure, categoricals, US source literals, authority class
    and market links. Entries are keyed by full claim digest.
  - Parity comes from the pinned `xtask matdb-pack` in the oracle closure.
- **ADR-MAT-03. No link in v1.**
  - Lifts go via `LiftRecord`.
  - `fwaste-simbridge` is considered only after R1's five-part gate, reviewed at M3:
    - clean SHA;
    - no out-of-repo paths;
    - same toolchain;
    - one asupersync id;
    - L2 with probe.
  - A pinned out-of-process oracle remains an option.
- **ADR-MAT-04 (new). Expansion is upstream-shaped by construction.**
  - Because packs are genuine matdb TSV compiled by matdb's own compiler, every `wastedb` pack can be filed
    upstream as a `waste-v1/` namespace (UA-FSIM-W01) without translation.
  - The sidecar shrinks as upstream asks land:
    - W02 removes closure;
    - W03 removes half-widths;
    - W04 removes categoricals;
    - W05 adds the FOD law id.
  - This is how FrankenWaste expands FrankenSim's materials database instead of forking it.
- **ADR-MAT-05 (R1 §4.1). Five identities, never conflated.**
  - *Component*: PET bottle.
  - *Grade/spec*: ReMA No. 1 HMS; APR PET bale.
  - *Stream*: single-stream, utility X, 2026-Q3.
  - *Lot/load*: ticket, bale.
  - *In-place mass*: cell.
  - Only the first two are pack material. Streams and lots are claims (§14).
- **ADR-MAT-06. Basis is identity.**
  - Mass basis (as-received, dry, VS, daf) and volume state (loose, cart, truck, trailer, baled, in place with
    cover) are distinct property names or required axes.
  - Examples: `moisture_content_wet_basis` vs `_dry_basis`; `bmp_per_dry_mass` vs `bmp_per_volatile_solids`.
  - `*_known` axes are asserted.
- **ADR-MAT-07. Regulatory conventions are not properties.**
  - `authority-parameter-set` packs (genuine `constitutive-v1` carrying law ids "without claiming to implement"
    them) answer only purpose queries (FWASTE-REF-200).
  - Example (carrot-raw layout): `model fod authority-landgem-nmoc-tier1 1 0 zero bounded`;
    `parameter fod k 5.703856e-6 1/h` (sidecar literal "0.05 per year", `Julian365_25`).
  - Editions supersede: HH-4 oxidation changed in RY2013 (AN-B1-03).
- **ADR-MAT-08. No prices in packs.**
  - `market-index-link` holds an opaque `publisher:series` id with unit basis and licence tier, e.g.
    `bls-ppi:WPU102302`.
  - The grade → index spread is a §22 claim.

### 47.4 Families, properties and phases

| Family | Members (FACT[U] until packed with source) | Properties (basis-keyed) | Phase |
|---|---|---|---|
| MSW composition 2018 | Paper 23.1%, food 21.6%, plastics 12.2%, yard 12.1%, metals 8.8%, RLT 8.9%, wood 6.2%, glass 4.2%, **other 2.9%** (E302; P-S01; rev 1 listed 97.1% and omitted Other, review P09). A complete simplex with an Other/Unknown member carrying honest property uncertainty; never renormalized. `as_generated` only: combusted and landfilled mixes differ, and downstream compositions come from transformations | `component_mass_fraction_as_generated` with closure; moisture; VS; DOC; BMP; HHV/LHV | W0 |
| Bulk density by state | Loose, cart, in-truck compacted, baled | `bulk_density_{loose,cart,in_truck_compacted,baled}` (prior only) | W0 |
| Paper/OCC | OCC #11, DLK #13, mixed #54, SRPN #56, SOP, ONP | Bale density; moisture; prohibitives; BMP (Eleazer: OCC ≈ 152, office ≈ 217, newsprint ≈ 74 mL CH4/g dry; T-FACTS) | W0 |
| Plastics | Resin codes 1–7; mixed 3–7 | Bulk density; NIR class (carbon black → NIR-blind); float/sink; HHV | W2 |
| Ferrous | HMS 1/2, P&S, busheling, bundles, shredded, cast, tin cans | Limits; bulk density; magnetic class | W0 |
| Non-ferrous | Taldon, Taint/Tabor, Zorba, Twitch; Barley/Berry/Candy, Birch/Cliff; Honey; stainless | Alloy; σ/ρ index (E303); magnetic class (cold-worked 304 weakly magnetic) | W2 |
| Glass | Flint, amber, green, 3-mix, fines | Colour purity; density; sorter class | W2 |
| Organics | Food, yard, FOG, biosolids | Moisture, VS, C:N, BMP with protocol axis, k; theoretical CH4 (carbohydrate 0.415, protein 0.496, lipid 1.014 L/g VS) | W2 |
| C&D | Concrete, shingles/RAP, wood (CCA/ACQ flag), drywall, fines | Density; recovery; sulfate; treated-wood and asbestos flags | W2 |
| E-waste/batteries | Li-ion LCO/NMC/LFP, Pb-acid, CRT, Hg lamps | Hazard flags only (categorical) | W2 |
| Cover/ADC | Soil 6 in, tarps, foam, green waste, ASR, fines, ash | Areal mass; airspace use; CH4 oxidation | W3 |
| Liners/geosynthetics | HDPE/LLDPE GM, GCL, GT, geonet | Thickness, SCR, OIT; GCL k; transmissivity; **interface δ, c_a per ordered pair** (`InterfaceSystemCard`); MARV/MinAV | W3 |
| Waste geotech | MSW by age/depth | Unit weight vs depth; strength; Cc′, Cα′; k vs stress | W3 |
| Leachate | Acetogenic/methanogenic | COD, BOD5, NH3-N, TDS, Cl, metals, pH; PFAS (OPEN) | W4 |
| LFG/RNG | CH4, CO2, N2, O2, H2S, NMOC, siloxanes | Composition; species; HHV/Wobbe | W1 |
| FOD authority sets | CAA k, L0, C_NMOC; HH-3, HH-4; inventory | `authority-parameter-set` | W1 |
| Markets | BLS PPI ids | `market-index-link` only | W0 |

**Licence tiers for packs (R1 §4.4).**
- T-OPEN (EPA, CFR, USDA, NIST, USGS): pack with attribution.
- T-FACTS (journal tables): facts with citation; counsel OPEN (OPEN-MAT-1).
- T-SPEC (ReMA, APR, GRI, ASTM): ids and limits as facts at most, never text.
- T-PROPRIETARY: never packed.
- T-QUARANTINE: never exported.

**First oracles.**
- FOD closure: ∫ = L0·M; LandGEM sub-year parity.
- Units: 100 m³/Mg = 3,203.69 ft³/st, with the m³ at stated gas standard conditions.
- Buswell: cellulose → 0.4147 L CH4/g.
- Eddy index ordering.
- MRF balance.
- Giroud head.
- Zekkos asymptote.
- Six negatives: basis swap, authority-as-measured, price, missing axis, JSON manifest, false friend.

### 47.5 Upstream asks (UA-FSIM-W*), prioritized

Opportunity score O = (M·F·O)/(C·A·I), each factor 1–5 (B1 §1.4):

| Rank | Ask | By | Interim | O |
|---|---|---|---|---|
| 1 | W03 per-parameter uncertainty in `constitutive-v1` (else NoClaim) | M1 | Sidecar half-widths | 16 |
| 2 | W01 `waste-v1/` namespace + machine-readable licence tier | M1 | Local pack | 16 |
| 3 | W02 composition record (basis, sum-to-one, compositional uncertainty) | M1 | Sidecar closure | 15 |
| 4 | W06 CH4 NASA-9 + transport; H2S/NH3 species | M2 | Own cards | 12 |
| 5 | W05 `first-order-decay-v1` law id + LandGEM oracle | M1–M2 | Own FOD | 11.3 |
| 6 | W04 categorical payload (grades, hazard, NIR) | M2 | Sidecar enums | 9 |
| 7 | W12 anchored-source receipt (`Validated`) | M3 | `Estimated` ceiling | 2.0 |
| 8–12 | W09 (FS-12 laws), W07 (wellfield component), W11 (ECS force adapter), W10 (biological heat), W08 (methanotroph column) | M3–M4 | Closed forms, flags | < 2: hold |

**Co-consumer registration** on the sitework FS programme (read-only):

| FS item | Waste need | Witness | When |
|---|---|---|---|
| FS-02 | Volume states beyond Bank/Loose/Compacted; short-ton literal | KA-WST-01, -02 | M1 |
| FS-03 | TIN differencing with correlated error + zone masks | KA-WST-08, -16 | M2 |
| FS-11 / FS-12 | Cover soil; Sowers secondary compression; Bishop/Spencer | KA-WST-14, -15, -16 | M3 |
| FS-26 / FS-27 | Geosynthetic, cover, ADC cards; MARV | — | M2 |
| FS-10 / FS-15 | Monitoring wells; leachate and PFAS plumes | — | M4 |
| FS-19 / FS-21 | DES; network LP and airspace shadow price | — | register only |

### 47.6 Invariants, refusals and verbs

**Invariants.**
- **INV-MAT-1.** No price in any pack.
- **INV-MAT-2.** `Estimated` ceiling. Field monitoring is never `Validated`.
- **G-FALSE-FRIEND-W.** matdb solid density (Al 2,700 kg/m³) is refused for bulk or in-place queries.

**Refusals.**

| Code | Exit | Refusal → next action |
|---|---|---|
| 200 | 3 | Authority parameter queried as a measurement → `fwaste lfg authority --purpose` |
| 201 | 3 | `Estimated` ceiling exceeded → procure an observation |
| 202 | 4 | Unstated uncertainty: NoClaim for point use → obtain justified bounds under named assumptions; never wrap a point in an invented interval (review A22) |
| 203 | 3 | Price inside a pack → use a `market-index-link` |
| 204 | 3 | Outside validity (climate, state, depth) → `--validity` |
| 205 | 8 | Pack parity or JSON-manifest failure → `fwaste wastedb parity` |
| 212 | 3 | False friend (solid density as bulk) → `--list-states` |
| 513 | 8 | Material pack and sidecar digests do not form one `WasteMaterialBundle`, or a query's indispensable field is missing (review A22) → `fwaste wastedb bundle check` |

**Verbs.** `fwaste wastedb query|pack|parity|links|sidecar-share|upstream-diff|bundle check`.

### 47.7 Gates, kills and OPEN

- **GATE-MAT-01 (M1; amended by ADJ-04; moved from M0 after review, because FrankenSim's nightly `matdb-pack`
  is outside the M0 closure; fail → the OPEN-MAT-2 default).** Pass:
  - two builds are digest-equal;
  - 6/6 negatives refused;
  - sidecar-only fields ≤ 40% of decision-relevant fields (a maintainability signal; review A22);
  - bundle mutations fail: swapping only a sidecar, omitting a moisture basis, changing an authority purpose,
    substituting a solid density for a bulk density, or dropping a correlation or closure field changes the
    bundle digest or refuses the query; a full valid bundle gives the same claims through the source compiler
    and the local reader;
  - **3 real candidate cards** (paper/OCC, food waste, ferrous scrap) round-trip with moisture basis, a
    year-indexed rate and composition closure (gate fixtures authored with BD-051; they do not wait for the W2
    organics pack, BD-054; added in bead review);
  - a **decision-controlling-field test**: for each sidecar field, a fixture whose decision changes if the field
    is dropped.
- **GATE-MAT-03 (M1; new; review P09).** The W0 composition pack closes to exactly 1 with Other present and no
  normalization. Removing paper at an MRF changes the downstream composition and gas potential while the source
  material is conserved.
- **GATE-MAT-02 (M2; new).** The `waste-v1/` W0 packs are submitted upstream as a namespace proposal with
  parity receipts. Acceptance is not required. Submission with green parity is the gate.
- **KILL-MAT-TSV.** Trigger: sidecar share > 40% after W02/W04 are refused upstream. Fallback: the H-B1-4C
  catalog → TSV with its own oracles.
- **OPEN-MAT-1.** T-FACTS rights (Eleazer, Zekkos, Kjeldsen). Owner: Legal. Due: M1. Fail-closed default: not
  packed.
- **OPEN-MAT-2.** Pin skew `f6ab9627` / `ca0860ba` / `fce57c91`. Owner: Materials lead. Due: M0. Fail-closed default:
  no parity claims.

## 48. The public-data lane

### 48.1 What it owns

This section owns:
- source adapters;
- the non-agent mirror;
- licence enforcement;
- quarantine;
- dialect handling;
- endpoint sentinels;
- the minimum viable corpora MVC-0/1/2.

Part IV owns what the twin *does* with the data. The source catalog is Appendix E.

### 48.2 Decisions

- **ADR-DATA-01. The mirror is a separate non-agent binary** (`fwaste-mirror`).
  - Agents never fetch. They read snapshots.
  - Every snapshot records URL, retrieval time, headers, SHA-256, licence tier, parser version, `valid_from` and
    `known_from` (ADR-TWIN-10).
- **ADR-DATA-02. Polite, identity-safe access.**
  - Fair-access rules are honored, e.g. SEC EDGAR at ≤ 10 requests/s with a declared User-Agent.
  - The User-Agent contact string is configured by the installing operator. It is never defaulted from any
    user's personal details. A generic client name is used where a contact is optional.
  - Census API keys are operator-supplied.
- **ADR-DATA-03. Dialects are code, not cleanup.** Each known defect has a dialect rule with a fixture:
  - SWIS UTF-16LE with no BOM, and a header shifted one column after "ZIP Code";
  - NPRI cp1252;
  - BC AMS positive longitudes and Excel-serial dates;
  - GA (90, 0) placeholders and duplicate capacity rows;
  - TX 2-dp coordinates;
  - NY mixed CRS;
  - closure years up to 3660 / 4158 / 4820;
  - IN 60,000-row exports (a truncation check);
  - GHGRP duplicate method rows (E609).
- **ADR-DATA-04 (IW-15; amended after review A18). Endpoint and semantic sentinels.**
  - Each source has a schema digest, a row-count band and versioned semantic expectations (ADR-TWIN-10).
  - Each fetch ends in one typed status (`FetchFailed`, `IncompleteExport`, `ParserIncompatible`,
    `SemanticChange`, `ValidButContradictory`, `Admitted`). Only parse and semantic failures quarantine the
    snapshot (FWASTE-REF-254, -257); a transport failure never reads as absence (FWASTE-REF-256). Each opens a
    task.
  - P02 hit an HTTP 500 and a schema-qualified-name failure on Envirofacts. Sentinels make that visible.
- **ADR-DATA-05. Minimum viable corpora.**

| Corpus | Contents | By |
|---|---|---|
| MVC-0 | Federal spine (GHGRP HH/TT all tables 2010–2023, `pub_dim_facility`, LMOP files + history zip, FRS, ECHO weekly) + TX (AS-187 FY2016–24, facility list) + CA (SWIS exports weekly, RDRS) | M0 (federal by week 1) |
| MVC-1 | MI, OH, IL, NC, GA, VA, MD, WI, IN, NY, FL, MA, WA files; SEC FY2025 10-K/40-F (WM, RSG, WCN, CWST, GFL, CLH + US Ecology FY2021); DOJ decrees; ECCC GHGRP + NPRI; Ontario landfills + LFG; BC AMS; Quebec LET + leachate; StatCan; EIA-860/923; EMTS; BLS/EIA/Census anchors; RIMOM; EFOM | M1 pilot (one holdout state, BD-140a); full set M2 (BD-140) |
| MVC-2 | Remaining states (acquisition priority PA, IN, CO, AZ, TN, OR, KY); permit-event sources (IW-02); 3DEP epochs for the top 50; NAIP; EMIT V002; Title V documents for top sites | M2–M3 |

- **ADR-DATA-06 (amended after review R10). The at-risk mirror order** (R3 §8.3):
  1. GHGRP HH/TT plus the EIP RY2024 copy (T3, isolated).
  2. LMOP. EPA states that the current LMOP information-collection approval expires on 2026-12-31. That supports
     first-week archiving; it does not by itself establish that the public database will disappear, or that a
     later archive is impossible.
  3. EFOM, the AD survey, RIMOM and Facts & Figures 2018.
  4. State files that are overwritten: SWIS weekly, TCEQ weekly, Ohio FDR, PA legacy, NC edocs, the NJ GIS layer,
     the WA county tip-fee XLSX.
  5. ECHO weekly.
  6. Discontinued BLS series and the archived Microsoft footprints (rights per the mirrored release; the current
     release is CDLA Permissive 2.0, review A17).
  7. Canadian bulk files, quarterly.
  - **Independently monitored risks (review R10).** Collection authority, program continuation, source
    publication, endpoint availability and historical revisions are tracked separately, each with its own
    evidence; the GHGRP reporting change and rescission proposal keep their own status. The capture report says
    precisely what was captured and what remains unavailable, and each at-risk series names an alternate
    authorized source.

### 48.3 Refusals, verbs, gates

| Code | Exit | Refusal → next action |
|---|---|---|
| 250 | 7 | Use not permitted by the dataset release's rights fields, or a derived output dropping its obligations → `fwaste source rights <src> --use <u>` |
| 251 | 3 | Circular validation: same reporter and submission → `fwaste twin bench plan` |
| 252 | 7 | T3 isolated copy (e.g. RY2024 FOIA) requested in a T1 lane → `fwaste source rights <src>` |
| 253 | 5 | Registered source lacks a CAS mirror snapshot → `fwaste source status <src>` |
| 254 | 4 | Export or snapshot quarantined (schema drift or unmapped) → `fwaste field quarantine show` |

- **Verbs.** `fwaste source status|rights|snapshots|sentinel|drift`; `fwaste-mirror run --source <id>` (operator
  only); `fwaste-mirror restore-drill --snapshot <id>`.
- GATE-DATA-01 (week 1; defined in §36.6): federal at-risk mirror complete.
- GATE-DATA-02 (M1; defined in §11.4): bitemporal replay rejects backdated knowledge.
- **GATE-DATA-03 (M1; new).** Every dialect rule in ADR-DATA-03 has a fixture that fails without the rule.
- **GATE-DATA-05 (M0; new; review R10/A15).** A restore drill rebuilds the mirror from backup and replays to the
  same committed prefix; an authorized payload expiry leaves an explicit `Expired` reference, never a cache hit;
  a tenant export with an expired retention lease is refused. The capture report lists captured and
  unavailable series with their alternate sources.

## 49. The franken_accounting bridge and upstream asks

### 49.1 What it owns

This section owns the boundary to franken_accounting (FA), the book of record for money:
- slot families;
- posting granularity;
- the Worker protocol;
- workpaper packaging;
- the close order;
- what FA must never be asked to do;
- the upstream asks UA-FA-WM-01..18.

The local shadow fold and accounting decisions are §33.

### 49.2 Decisions

- **ADR-FA-01 (spine S7.9). FA owns money; FrankenWaste owns tons, cy, lifts, gas, attributes and surveys.**
  - FrankenWaste computes every estimate through versioned policy objects with approvers. A missing policy object
    is a refusal.
  - Every computed amount reaches FA as a reviewed `Workpaper`.
  - FA receipts are the authority for posted money.
- **ADR-FA-02. Out of process.**
  - `fa --json` is run as a digest-pinned Worker supervised by `fwaste-runtime`.
  - The pin is an explicit commit (UA-FA-WM-18: local and origin diverged 48/62).
  - Any re-pin triggers a full KAT rerun.
- **ADR-FA-03. Posting granularity.**

| Slot family | Unit of posting | Evidence |
|---|---|---|
| `coll` | district × month × book | Billing extract, contracts |
| `disp` | landfill × month | Scale-ticket register; airspace survey |
| `xfer` | station × month | Scale tickets, haul invoices |
| `mrf` / `scrap` | facility × month; one per shipment for sales | Buyer settlements, bale weights, index `Rate` |
| `energy` | plant × month | Pipeline/utility statements; EMTS/LCFS statements |
| `aro`, `remed`, `selfins`, `mepp` | site or program × month/quarter | Engineering estimate, actuarial report, plan notice |
| `ic` | entity pair × month | Both sides' Workpapers |

  - Ticket-, lift-, route-day- and truck-level posting are prohibited (E046).
  - Key: `fwaste1:<book>:<family>:<site>:<period>:g<gen>[:p<part>]`, ≤ 64 bytes.
- **ADR-FA-04 (amended after review E26). US GAAP, IFRS and GASB run as separate full books.**
  - GASB is the basis for US municipal systems (FL-4): landfill closure and post-closure follow GASB
    Statement 18 (Codification L10), current cost × capacity used, with enterprise-fund and governmental-fund
    distinctions. A Canadian public-sector profile is added when Canadian municipal books enter scope; it is not
    forced into IFRS.
  - Each functional currency has its own book.
  - IFRS is never derived from GAAP by memo. KAT-W2 shows a +21% gap that can reverse (AN-B3-09).
- **ADR-FA-05. The close order** (FA CloseRun caps at 16 tasks; the rest stay a FrankenWaste workpaper schedule):
  1. Bank and trust reconciliations.
  2. Billing feed / AR tie-out.
  3. Scale-ticket completeness.
  4. Airspace survey true-up.
  5. Depletion.
  6. ARO layers and accretion.
  7. Capping settlements.
  8. Remediation.
  9. Self-insurance.
  10. Multiemployer pension (MEPP).
  11. Deferred revenue release.
  12. Fee accruals.
  13. Commodity NRV.
  14. RIN/LCFS valuation.
  15. Leases.
  16. Intangibles.
  17. Intercompany match.
  18. `fa revalue`.
  19. `fa consolidate --certify`.
  20. Statements and metrics.
- **ADR-FA-07 (new; review E25/E27). Accounting rules are effective-dated packs.**
  - Each pack carries its standard, effective dates by entity type, adoption status and transition method.
    The world's entity type, fiscal year and adoption election select the pack.
  - Changes are classified before treatment (ADR-ACCT-05): `EstimateRevision`, `PriorPeriodError`,
    `PolicyChange`, `LateArrivingEvidence`.
- **ADR-FA-06 (R2 §5.2). FA is never asked to:**
  - decide a treatment;
  - compute an estimate (depletion, PV, accretion, IBNR, NRV);
  - hold operational truth;
  - convert physical measures (ton ↔ cy, wet ↔ dry, gallons ↔ RIN);
  - plug mismatches;
  - accept agent trunk writes or Generated-only evidence;
  - edit or delete entries;
  - treat gym folds as booked;
  - act as a permit, FA-instrument or compliance system of record;
  - be linked, forked or patched.

### 49.3 Treatment map (summary; R2 §3.2; VERIFY against codification)

| Phenomenon | US GAAP | IFRS delta | Bridge |
|---|---|---|---|
| Airspace depletion | Units-of-consumption; rate = (net capitalized + future development) ÷ remaining airspace | IAS 16 UoP; componentization | Pack computes; monthly `Adjusting`; KAT-W1 |
| Capacity revisions | New information: change in estimate, prospective (ASC 250). An error in information that was available (a unit error, a duplicated ticket): prior-period error correction (amended after review E27) | IAS 8 draws the same line; IAS 36 | Classified `AccountingChange` (ADR-ACCT-05): `EstimateRevision` → `Adjusting`; `PriorPeriodError` → approved correction or restated presentation as superseding entries |
| ARO | ASC 410-20 layers at CARFR; accretion usually operating | IAS 37 + IFRIC 1; whole provision; unwinding is finance cost (moves EBITDA) | Layer ledger per book; KAT-W2 |
| Remediation | ASC 410-30/450-20 | IAS 37 | `Accrue`; recoveries gross |
| Financial assurance | Surety/LOC off balance sheet; trusts restricted | IFRS 9 | Restricted-cash leaves; FrankenWaste instrument register |
| Intercompany | Eliminated; invariant to transfer price | IFRS 10 | `fa consolidate --certify`; KAT-W3 |
| Tipping fees, surcharges | ASC 606 point in time; surcharges in transaction price | IFRS 15 | Site-month feed; separate leaves |
| Municipal contracts | Series over time; escalators per 606-10-32-40 | IFRS 15 | AR subledger; `Recognize` (UA-FA-WM-08) |
| Commodities, scrap | Control transfer; scrap at LCM/NRV | IAS 2 reversal allowed | MRF-month `PostEntry`; pack lots |
| RNG attributes | **Corrected after review E25:** ASU 2026-02 (Topic 818, environmental credits and obligations; issued 2026-05-19; RINs among its examples). Effective for public business entities for fiscal years beginning after 2027-12-15, other entities after 2028-12-15; early adoption permitted. Before adoption, a documented policy object (a/b/c). Generated, acquired and regulator-granted credits, intended use and measurement elections are distinct. Income-tax credits (45Z, §6418 transfers) are outside Topic 818 | IAS 20/2/38 | Effective-dated pack (ADR-FA-07); attribute inventory leaves by type, vintage and origin |
| Landfill closure, US municipal | GASB Statement 18 (L10): current cost × cumulative capacity used ÷ total capacity; fund-basis distinctions (review E26) | Canadian PSAS profile when in scope | GASB book; never derived from ASC 410 |
| Self-insurance | Actuarial IBNR | IAS 37 | Monthly accrue; quarterly true-up |
| Leases | ASC 842 | IFRS 16 raises EBITDA | Pack amortization |

### 49.4 Upstream asks UA-FA-WM-*

| ID | Ask | Pri | Interim |
|---|---|---|---|
| WM-01 | Units TON (short), TONNE, YD3, M3, MMBTU, single-sided RIN and LCFS_CREDIT; exact laws; **no ton↔yd³ law** | P1 (P0 scrap) | Money legs; quantities in Workpapers |
| WM-02 | Units-of-consumption schedule with variable denominator and estimate-change lifecycle | P1 | Pack + `Adjusting`/`EstimateChange` |
| WM-03 | ARO/provision layer *contract* (validation, not estimation) | P2 | Pack layer ledger |
| WM-04 | Custom dimension kinds: site, cell, route, contract, vintage | P1 | `region`/`project` encoding |
| WM-05 | Registered dimensions in external-feed rows | P0 | `PostEntry` summaries |
| WM-06 | Posted eliminations; cross-book consolidation with USD/CAD and CTA | P0 | Per-book consolidate + pack translation |
| WM-07 | Reason codes (`Sec468ClosingCosts`, `LandfillDepletionBasis`, `AROTiming`, `Credit45Z`, `IFRSProvisionRate`, …) | P1 | Nearest code + memo |
| WM-08 | `Recognize` multi-period release | P1 | Pack-scheduled `Adjusting` |
| WM-09 | CloseRun cap above 16 | P1 | Split runs |
| WM-10 | Document kinds (ScaleTicketRegister, AirspaceSurvey, EngineeringCostEstimate, Permit, FinancialAssurance, FranchiseAgreement, HostCommunityAgreement, ActuarialReport, EmtsRinStatement, LcfsCreditStatement, CommodityIndex) | P1 | `Workpaper`/`Contract`/`Rate` + tags |
| WM-11 | Instrument kinds SuretyBond, LetterOfCredit, TrustFund, Permit; new roles | P2 | FrankenWaste register |
| WM-12 | Non-currency `Rate` documents; commodity remeasurement law | P1 | Price decks in FrankenWaste |
| WM-13 | Custom REA event kinds; quantity × rate inputs | P2 | Events stay in FrankenWaste |
| WM-14 | Authenticated SoD and delegated reviewer | P0 (Real) | Gym referee; Shadow human |
| WM-15 | Post cost flat in book size; SLOs | P0 (scale) | ≤ 300 publications per book-month |
| WM-16 | Rotation-safe lookup of a committed entry by key | P0 | `Unknown` + read reconcile |
| WM-17 | `PostBatch` with external-feed members | P1 | Per-entry posting |
| WM-18 | One reachable release commit; published binary digests | P0 | Pin an explicit commit |

The asks are filed as one suite ask set, cross-referenced to mining FD-FA-nn and aggregates UA-FA-n/UA-AGG-n.

### 49.5 Refusals, gates and OPEN

| Code | Exit | Refusal → next action |
|---|---|---|
| 501 | 8 | FA binary digest differs from the pin → re-pin with full KAT rerun |
| 502 | 3 | Posting below site-family × month grain → aggregate to the slot family |
| 503 | 3 | Workpaper without a policy object or reviewer → attach both |
| 504 | 3 | Physical conversion requested of FA → convert in FrankenWaste with a measured density |
| 505 | 6 | Period closed (FA period law) → classify first (ADR-ACCT-05): an `EstimateRevision` posts prospectively in the open period; a `PriorPeriodError` follows the approved correction or restatement route (amended after review E27) |
| 506 | 9 | FA outcome unknown after a lost reply → `fwaste acct post-status <key>` (UA-FA-WM-16) |
| 507 | 3 | Gym fold submitted as a posting → `NotBookedInFA` stays local |
| 508 | 3 | IFRS figure derived from GAAP by memo → run the IFRS book |

- **GATE-FA-01 (M4).**
  - KAT-W1/W2/W3 post through `fa --json` at the pin.
  - `fa-verify` certifies them.
  - A lost reply resolves by key lookup, with no double posting.
- **GATE-FA-02 (M2; new).** The Worker protocol works end to end with a stub FA binary: digest check, dry-run,
  idempotency key, typed exit translation to the §12 table.
- **GATE-FA-03 (M2; new; review E25/E26).** One RIN inventory runs through a permitted pre-adoption policy world
  and an adopted Topic 818 world; the mandatory effective dates and an early-adoption election select the
  right pack; a transferable income-tax credit is never classified under Topic 818. One closure schedule
  produces distinct, correctly labelled GASB, ASC 410 and IAS 37 amounts.
- **KILL-FA-BRIDGE.** Trigger: FA remains RED at M3, or UA-FA-WM-18 is unresolved. Fallback: Workpaper export as
  signed CAS bundles for any ledger.
- **OPEN-FA-1.** Which FA commit to pin. Owner: owner. Due: M3. Fail-closed default: stub only; nothing posted.
- **Does not claim:** that any amount is booked, audited or compliant.
