# R1 — FrankenSim and its materials database (matdb), read for FrankenWasteManagement

**Pin.** frankensim `f6ab96274a50349174b4c798664978499f933c53` (HEAD, 2026-11-30). The shared tree has 24 uncommitted entries, so it is not a clean build source. Citations are relative to `~/projects/frankensim` unless prefixed `fm:` (franken_mining plan), `fa:` (franken_aggregates plan), `fc:` (franken_chemistry plan) or `fsw:` (franken_sitework plan).
**Labels.** FACT = verified at the pin. FACT[U] = domain or external knowledge not verified here; check before use. INFERENCE = my reading. DESIGN = proposal. OPEN = owner decision.
**Head start.** fa:`planning/research/R3_frankensim_matdb_and_aggregates_expansion.md` (pin `1db0c116`, 2026-11-28) was re-checked. HEAD is **535 commits** later. R3's matdb facts hold, with updated counts below. The registry grew from 27 to 28 capabilities (fs-acnet).

---

## 0. Decision-relevant findings

1. **Posture (DESIGN): do not link FrankenSim in v1.** Emit **genuine matdb TSV** into a local sealed `wastedb`. Check byte parity by running the pinned `xtask matdb-pack` as a subprocess on the verification runner. Lift a few std-only leaves. Why:
   - nightly toolchain;
   - out-of-repo path dependencies inside fs-matdb's closure;
   - every capability is ≤ L2, and there is no path to `Validated`;
   - the tree churns heavily;
   - routes, MRFs, airspace and markets have no FrankenSim carrier at all.
2. **Sibling fork.** franken_sitework and franken_electrician write physics *into* FrankenSim and link it at a clean SHA. Sitework's FS programme *plans* (none landed) the owners waste needs:
   - FS-02 units; FS-03 TIN volumes;
   - FS-10 groundwater; FS-11 soil laws; FS-12 settlement and slopes; FS-15 solute transport;
   - FS-17 terramechanics; FS-19 discrete-event simulation; FS-21 LP;
   - FS-26 geosynthetic cards; FS-27 one-sided bounds.

   Register waste as a co-consumer.
3. **matdb has no waste-stream data.** It holds 877 seed + 118 kitchen packs, 6,431 claims and 2,739 observations. Grep finds 0 hits for landfill, leachate, biogas, municipal solid, compost, geomembrane, geosynthetic, PFAS or lithium-ion. Contents are virgin engineering materials, gas species, aqueous ions and 68 USDA food composition cards.
4. **All matdb answers are `Estimated`, and 97.2 % of uncertainty rows are `unstated`.**
   - `material_answer` attaches a model card (`crates/fs-matdb/src/query.rs:1971-1993`).
   - "A future typed anchored-source receipt is the admission path for `Validated`" (`crates/fs-evidence/src/color.rs:729-735`).
   - Field monitoring cannot be `Validated` without controlled-condition provenance (`docs/EVIDENCE_PORTFOLIO_DOCTRINE.md:30`). This covers LFG wellfield data.
5. **Best carry-overs:**
   - immutable claims, validity boxes and `*_known` selector axes;
   - coexisting conflicting claims with `SingleClaimOnly`;
   - basis-keyed names (the Bond metric-tonne/short-ton precedent);
   - `constitutive-v1` model cards, with kitchen proximate composition as the template;
   - ordered `InterfaceSystemCard`, an exact fit for liner interface shear;
   - species/NASA-9 cards.
6. **Worst gaps:**
   - SI-only units;
   - no mass basis (wet/dry/VS) and no volume state (loose/compacted/in-place);
   - no sum-to-one composition;
   - no categorical properties;
   - no distributions, per-parameter card uncertainty or MARV/MinAV;
   - CH4 has molar mass only; no H2S gas.
7. **Physics carriers are L2 or unregistered:**
   - P1-tet diffusion (L2);
   - 1D unsaturated liquid transport;
   - fs-porous reactive column (food species);
   - fs-airflow fan/leakage networks (an LFG wellfield analogue);
   - fs-gas networks;
   - fs-em eddy + Maxwell stress (an eddy-current separator seed);
   - EnSRF, UQ, VOI, e-processes, BO, CVaR, Philox.

   **Absent:** consolidation, Mohr–Coulomb/Cam-clay, limit equilibrium, water-table Richards, DEM, vehicle routing, LP/MILP, discrete-event simulation.

---

## 1. What FrankenSim is; postures; sibling choices

### 1.1 What it is (FACT)

FrankenSim is a Rust multiphysics, geometry and optimisation monorepo with 195 `fs-*` crate directories: 174 native and 21 standalone (`README.md:19-21`).

**Decalogue** (`COMPREHENSIVE_PLAN_FOR_FRANKENSIM.md:62-85`):
- P1: Franken-only dependencies.
- P2: bit-identical results "on the same admitted ISA/toolchain profile"; cross-ISA equality needs two-ISA evidence (`:66`).
- P9: provenance-complete.
- P10: agent-first.

**Extension doctrine** (`COMPREHENSIVE_PLAN_TO_EXTEND_FRANKENSIM_TO_NEW_DOMAINS.md:200-286`):
- D6: correlations are `Validated` or `Estimated`, never promoted by verification (`:244`).
- D9: verification is not validation.
- D10: aging is state.

**Upstream rules** (`AGENTS.md:233-296`):
- Compose, do not enumerate. `enumeration-ratchet.json` caps fs-material at `with_fns` 424, `errors` 303 and `traits` 62.
- Accepted work until Component contract v1 is "compile repairs, Component implementations for existing physics owners, adapters, the kernel slices, card data, and oracle tests for existing leaf laws" (`:262-265`).
- Never-compiled source does not land (`:283-296`).

**Maturity** (`capability-maturity.json`; `docs/MATURITY_LEVELS.md:27-86`). There are 28 capabilities, L2 = 18 and L1 = 10. "Nothing here is L4 or L5" (`capability-maturity.json:4`), and L4 is the first level where "validated" may appear (`docs/MATURITY_LEVELS.md:74`). Relevant entries:
- `thermal.conduction-solve` L2, demoted from L3 on 2026-11-24 for a stale receipt;
- `solvers.krylov`, `numerics.sparse-assembly`, `evidence.colour-algebra`, `evidence.packaging`, `geometry.chart-conversion`: L2;
- `cli.cooling-cht` L2 (uses fs-matdb);
- `coupled.multiphysics` L1;
- `ledger.design-ledger` L1 (a FrankenSQLite FK-cascade bug).

**fs-matdb, fs-porous, fs-gas, fs-airflow, fs-assimilate, fs-uq and fs-bo are unregistered.**

### 1.2 Posture options

| Posture | Meaning | Cost / risk |
|---|---|---|
| Link | Cargo dep on FS crates | Nightly `generic_const_exprs` (`crates/fs-qty/src/lib.rs:20`; `rust-toolchain.toml:15` `nightly-2026-07-06`). Path chain fs-matdb → fs-ivl (`crates/fs-matdb/Cargo.toml:16`) → fs-math (`crates/fs-ivl/Cargo.toml:15`) → `../../../frankenscipy/crates/fsci-special` (`crates/fs-math/Cargo.toml:19`). `asupersync = { path = "../asupersync" }` (`Cargo.toml:206`) |
| Bridge | One gated adapter crate holds all FS types | Mining's `fmine-simbridge` "does not exist until GATE-FSIM-RECONV passes" (fm:`:1953-1956`) |
| Lift | Copy std-only leaves + provenance header + golden test | Must carry the MIT + OpenAI/Anthropic rider "unmodified" (`LICENSE:12-44`) |
| Subprocess | Run the pinned `xtask matdb-pack` | Parity with no link; needs a clean clone |
| Oracle | Pinned FS outputs as reference answers | Verification only |
| Pattern | Copy the design | No drift |
| Emit / data-only | Author genuine TSV; consume upstream by `(rev, pack_id, compiled hash)` | fc `UpstreamPackRef` (fc:`:6629, 7181`) |
| Contribute | Card data + oracles via the owner | AGENTS menu + ratchet |

### 1.3 Sibling choices (FACT)

| Sibling | Posture | Reasons |
|---|---|---|
| franken_mining | **Lift-only until re-convergence**; KILL-3 fallback is "lift-only, permanently" (fm:`:6199-6255`). fs-matdb is "Pattern + format-compatible export" (fm:`:1936`). fs-qty is "Don't (nightly)" → `fmine-units` on stable (fm:`:1935`) | A path dep links asupersync 0.6 beside 0.5 (two runtimes); `nightly-2026-07-06` vs the suite's `-08-31`; `cargo check` exits 101 on 15 targets; out-of-repo paths (fm:`:6201-6207`). Wave-0 lifts: `det.rs`, Philox, fs-evidence types, fs-ivl, fs-sparse, eproc/voi/robust/tropical, EnSRF core, fs-blake3 (fm:`:6213-6222`) |
| franken_aggregates | Never linked in v1. Lift leaves by transitive source closure (ADR-SUB-04, fa:`:12117-12123`); local dual-pack aggdb with compiler parity (ADR-QUAL-03, fa:`:12124`) | "linking FrankenSim crates directly pulls nightly `fs-qty` and out-of-repo path edges (`fs-math` → `fsci-special`) into `main`" (fa:`:12122-12123`). `Estimated` ceiling (fa:`:12245-12247`); prices downstream-only (fa:`:12253`); quarterly GATE-FSIM-DRIFT (fa:`:12295`); UA-FSIM-1…4 (fa:`:12317-12322`) |
| franken_chemistry | Emit TSV; `UpstreamPackRef`; NONGOAL-05: no writes under `frankensim/data/matdb/` (fc:`:749`) | "A copy drifts; a bare path compiles FrankenSim's dirty shared tree" (fc:`:7181`) |
| franken_sitework | **"Physics lives in FrankenSim"** (fsw:`:1910-1916`); links at one clean SHA (fsw:`:2308-2318`); FS-01…32 (fsw:`:450-481`) | One owner per phenomenon; interim kernels deleted when the FS item lands |
| franken_electrician | Landed `fs-acnet` (`electrical.acnet-linear-phasor` L2) + `data/matdb/PROPERTY_NAMES.tsv` (commit `ed3e1f2567`) | As sitework |

**Caution (FACT).** Mining's "format-compatible" corpus is JSON with a `schema` string of `frankensim.matdb-manifest.v1` (`franken_mining/crates/fmine-materials/src/corpus.rs:21, 187-385`). The real manifest is tab-separated (`xtask/src/matdb_pack.rs:17-24, 108`). Do not copy this.

### 1.4 Recommendation (DESIGN)

| Item | Posture |
|---|---|
| matdb grammar | **Emit genuine TSV** (`matdb-manifest.v3` + `material-tsv-v1`/`constitutive-v1`/`species-v1`) into a sealed local `wastedb`; subprocess parity from a clean clone on the verification runner |
| matdb query semantics | Pattern on stable Rust; Oracle vs pinned decode |
| Philox, `det.rs`, fs-evidence `color`/`balance` types, fs-blake3 | **Lift** (mining wave 0): gym determinism, colour lattice, mass-balance receipt |
| fs-eproc, fs-voi, fs-robust, EnSRF, fs-sparse | Lift when a consumer exists |
| fs-airflow, fs-gas, fs-porous, fs-thermal heat source, fs-em eddy | Pattern now; Bridge only behind the gate below |
| Geotech / hydrology / ops owners | Wait on sitework FS items with waste-owned interim closed forms; add FWM to "shared with" for FS-02/03/10/11/12/15/17/19/21/26/27 |
| Contributions | Card data + oracle tests via the owner (§5) |

**`fwm-simbridge` gate.** All must hold:
- (a) clean SHA;
- (b) consumed closure has no out-of-repo paths, or is lock-pinned with matching blobs;
- (c) toolchain matches FWM's;
- (d) a single asupersync package id;
- (e) capability ≥ L2 with a consumer probe.

**Does the aggregates posture fit waste? Yes, and more strongly.** Aggregates could reuse FS comminution; waste's physics (settlement, slopes, groundwater, gas transport) is not upstream yet, and its economics (routes, density, airspace, MRF yield, markets) never will be.

---

## 2. matdb anatomy

### 2.1 Pipeline (FACT)

```
data/matdb/<corpus>/<pack>/manifest.tsv + properties.tsv | interface.tsv | constitutive.tsv | species.tsv | nasa9.tsv
 -> cargo run -p xtask -- matdb-pack --manifest M --out X   (xtask/src/main.rs:8518; xtask/src/matdb_pack.rs:702)
    compiles TWICE; refuses input_changed_between_passes / nondeterministic_compilation (:723-779); new file only (:789)
 -> FSMATPK claims | FSINTPK interface | FSMODPK model | FSSPCPK species | FSMCDPK material card
 -> fs-matdb-store: FrankenSQLite index, "derived, regenerable"; seal_corpus/require_sealed (crates/fs-matdb-store/CONTRACT.md:3-12)
 -> ClaimSet::query / query_pinned / query_envelope -> Evidence<PropertySample> + PropertyUsageReceipt
```

- Binary packs are not committed; "the compiler must reproduce them" (`data/matdb/seed-v1/README.md:3-5`).
- The compiler owns source-format and redistribution decisions (`xtask/src/matdb_pack.rs:1-15`).
- `MATDB_PACK_COMPILER_SEMANTICS_VERSION = 13` (`:107`) is the drift sentinel.

### 2.2 Record schema (FACT, `crates/fs-matdb/CONTRACT.md`)

| Type | Semantics | Line |
|---|---|---|
| `PropertyKey` | (name, `fs_qty::Dims`); same name with other dims refuses | `:112` |
| `Provenance` | Source + licence + optional artifact hash; empty source/licence refuses | `:116` |
| `ObservationDataset` | Specimen, method, instrument, hash, caveats; citation-only claims "can never be Validated-class downstream" | `:119` |
| `PropertyValue` | `Scalar`, `Curve` (≥ 2 increasing knots), `Surface2D` | `:125` |
| `UncertaintyModel` | `Unstated` (marked), `HalfWidth`, `RelativeHalfWidth`, confidence in (0,1) | `:130` |
| `InterpolationPolicy` | `LinearInside` / `ConstantWithinValidity` / `TabulatedOnly`; no implicit extrapolation | `:133` |
| `PropertyClaim` | Key + value + `ValidityDomain` + uncertainty + interpolation + observations + provenance; content-addressed | `:135` |
| `ClaimSet` | Append-only; conflicts coexist; `SingleClaimOnly` / `PreferObservationBacked` (`src/query.rs:310-316`) or exact pin | `:227` |
| `MatDbError` | `DimsMismatch`, `MissingLicense`, `MissingSource`, `NonFinite`, `UnusableValidity`, … | `:257` |
| `LawId` / `ConstitutiveModelCard` | (id, version), dimensioned parameters, validity; **data only** | `:263` |
| `MaterialStateId` / `MaterialCard` | Chemistry + phase + process + revision; `supersede` lineage | `:283` |
| `InterfaceSystemCard` | **Ordered** A/B + medium + third body + environment + **named history** | `:329` |
| `JointStatistics` | PSD covariance blocks | `:205` |
| `NormalizationReceipt` | Source literal hash + affine `si = source·scale + offset` | `:215` |
| Hardness context | Only typed test protocol: "must name the complete test, not only its scale" | `src/lib.rs:143` |

### 2.3 Grammar and census (FACT)

| Element | Content | Cite |
|---|---|---|
| Manifest headers | v1 base, v2 map, v3 typed axes, v4 hardness, v5 sample, v6 tensor, v7 strain, v8 stress, v9 surface2d | `xtask/src/matdb_pack.rs:108-116` |
| Manifest records | `pack_id`; `redistribution permitted <terms>` (else refuse); `citation`; `license`; `source id path profile`; `property`; `axis` | `:1413-1442` |
| Profiles | `material-tsv-v1`, `interface-tsv-v1`, `nasa9-v1`, `kinetics-v1`, `species-v1`, `constitutive-v1` | `:123-127` |
| Source rows | `observation scalar curve sample surface2d uncertainty validity frame joint`; every number has its own unit field | `:17-24` |
| Uncertainty | `unstated - - - -` \| `absolute n unit conf 1` \| `relative n unit conf 1` | `:2320-2350` |
| `constitutive-v1` | `model id law ver state_ver zero\|declared bounded\|unconstrained`; `parameter`; `validity`. "carries arbitrary law identities without claiming to implement their laws". **No per-parameter uncertainty** | `xtask/src/matdb_pack/constitutive.rs:1-13` |
| `kinetics-v1` / `species-v1` | One first-order `k(T)=A exp(−T_a/T)` / molar mass, phase, reference state, ideal gas only | `matdb_pack.rs:37-44` |

**Census (FACT, counted):**
- Packs: seed-v1 877; kitchen-v1 118 (68 foods, 8 oils, 16 kinetics, 4 gases, 5 refrigerants, 11 surfaces, 6 dielectrics).
- Claims: 6,431 (5,645 scalar, 746 curve, 37 sample, 3 surface2d). Observations: 2,739.
- Manifest versions: v1 231, v3 638, v5 3, v6 1, v9 4.
- Profiles, seed: `material-tsv-v1` 815, `interface` 37, `species` 10, `nasa9` 8, `contact` 6, `constitutive` 1.
- Profiles, kitchen: `constitutive` 116, `species` 2.

### 2.4 Names, units, licences, colour, uncertainty (FACT)

| Topic | Fact |
|---|---|
| Names | 462 kebab-case canonical names (`thermal-conductivity` 275, `density` 248, `specific-heat-capacity` 241). `data/matdb/PROPERTY_NAMES.tsv` (MP-0, electrician, 2026-11-29): snake-case + `[m,kg,s,K,A,mol]` dims + aliases by majority usage; "A spelling used for two different dimensions is never an alias" (`:1-9`); HVAC acknowledged it (`:8`) |
| Key-naming precedent | Basis-keyed: `bond-ball-mill-work-index-metric-tonne` vs `…-short-ton` "prevent a denominator swap" (`crates/fs-material/src/comminution/source.rs:7, 28-31`). Method-keyed: `compressive_strength_method_unspecified` (fa:R3 §3.4). **Template for wet/dry/VS and volume states** |
| Units | fs-qty parser: `m g s K A mol N Pa J W V C Wb H Ohm S F T Hz L min h rad deg %` only (`crates/fs-qty/src/parse.rs:235-355`). **No lb, ft, yd, short ton, gal, psi, Btu or scf.** INFERENCE: lb/yd³ sources lose their literal until FS-02 (fsw:`:451`, "Bank/Loose/Compacted") |
| Licences | Free text. Compiler requires `permitted`; store refuses empty strings (`crates/fs-matdb-store/src/lib.rs:1049-1060`); no allowlist. Seed counts: Attributed-Numerical-Facts-Only-No-Source-Document-License 462; Work-of-the-US-Government 111; Published-Scientific-Facts-Attribution-Retained 104; NIST-Public-Information 55; CC-BY-4.0 46 (+16 variant spellings); CC BY-NC-ND 2 |
| Colour | `Verified` > `Validated{regime,dataset}` > `Estimated`, weakest-wins (`crates/fs-evidence/src/color.rs:209-234, 448-455`) |
| Unknowns | 3,854/6,431 claims carry a `*_known = [0,0]` axis, so callers must assert unknowns (e.g. `seed-v1/fsri-petg-unconditioned-2021/`) |
| Uncertainty | 6,252 unstated, 172 absolute, 5 relative, 2 bounded (**97.2 % unstated**). Unstated → NoClaim; half-width → `Estimate` interval (`crates/fs-matdb/src/query.rs:1478-1500`). SD is stored as separate claims. No distributions or one-sided bounds (sitework FS-27, fsw:`:476`) |
| Provenance hash | `Evidence` carries an 8-byte prefix of the receipt (`query.rs:1990-1992`) |

### 2.5 How domains added packs (FACT)

| Route | What landed | Lesson for waste |
|---|---|---|
| seed-v1 mining | Packs + 49 `MINING_*/MINERAL_*` guides + `fs-material::comminution` resolvers + `xtask/tests/mining_*.rs` | Pack + guide + transcription test + oracle + refusals |
| **kitchen-v1** (commit `0c0b7c3244`, "KM1-KM10, 57/57 beads") | 116 `constitutive-v1` cards. `foods/carrot-raw`: law `kitchen-food-proximate-porous` with water/protein/fat/carb/fiber/ash fractions, porosity, permeability, vG, GAB. `kinetics/yeast-rosso-fermentation`. Licence `CC0-1.0-USDA-Public-Domain-With-Literature-Citations`. Plus `kitchen-claims.json` + `xtask check-kitchen-claims`; `data/kitchens/descriptions/*/unknowns.tsv` (id, parameter, severity, impact, resolution); a non-waivable "PreOperationalDesignScreen / NoRegulatoryCertification" (`crates/fs-porous/CONTRACT.md:46, 227-231`) | **Best template:** composition card, kinetics card, claims registry, unknowns register, regulatory no-claim |
| Textiles | `scripts/import_franken_textiles.py` turns `ftx-textile-catalog/1` JSON into `material-tsv-v1`. Retains the original JSON; caller supplies rights; estimates need `--allow-estimates`. "No second material database" (`docs/FRANKENTEXTILES_INTEGRATION.md`) | Template for a sibling catalog compiling to FS TSV |
| MP-0 | `PROPERTY_NAMES.tsv` | Adopt these spellings |

**Tools:** `xtask matdb-pack`, `xtask matdb-catalog` (`xtask/src/main.rs:8518-8536`); store `materials_with`, `valid_at`, `discover`; `check-enumeration`, `check-maturity`, `check-kitchen-claims`.

---

## 3. Inventory relevant to waste

### 3.1 Materials (FACT: pack names; INFERENCE: use)

| Waste family | Existing packs | Caveat | Use |
|---|---|---|---|
| Plastics RIC 1–7 | PET: `fsri-pet`, `ensinger-tecapet`. HDPE: `fsri-hdpe`, `hdpe-dr720-abbasgholi2022`. PVC: `fsri-pvc`, `iplex-pvc-u-pipe`. LDPE/LLDPE: `ldpe-2420e02`, `lldpe-22b02`, `sabic-ldpe-2102tx00`. PP: `fsri-pp`, `pp-zr340r`. PS: `fsri-hips`, `eps-nist-srm1453-2013`. #7: PC, nylon, PMMA, PLA, ABS | Virgin grades. FSRI = HFM thermal only. **No heat of combustion** except a gasoline surrogate | Float/sink and air-classifier density oracles |
| Ferrous | A36, 1018, 1045, 4130, 4140, A572/A992/A500, A615, gray iron; stainless 301, 304/304L, 310, 316, 347, 17-4PH, 1.4016, 1.4401/1.4404 | Mill grades; no permeability; austenitic not flagged | Density, resistivity |
| Non-ferrous | Al 1100–7075 series + EC; Cu C11000/OFHC/IACS; brass C26000/C28000/C36000/C46400; bronzes; Pb, Zn, Sn, Ni | **No 3004/5182 (UBC)** | σ/ρ eddy index (e.g. `copper-annealed-iacs-nbs-hb100`, `aluminum-ec-h19-nbs-hb109`) |
| Glass | Soda-lime SRM 1826b, float, borosilicate | Not cullet | Oracles |
| Paper | Homasote, cellulose insulation; **no paper/OCC** (`docs/MATERIAL_DATA_EXPANSION_PLAN.md:318`) | — | Weak |
| Wood / C&D | ~40 FPL species; plywood, OSB, MDF; pallet wood; treated lumber; gypsum board; concretes; brick, mortar, AAC; insulation | **No asphalt, shingles or soils** ("A generic 'soil' modulus would be misleading", `docs/MATERIAL_DATA_EXPANSION_PLAN.md:316`) | Density/thermal; gypsum → sulfide chain |
| Organics | 68 USDA foods (proximate); 8 fats/oils; Rosso yeast; pyrolysis | Not waste | Composition → Buswell CH4 (Estimated); FOG |
| Gases | CH4 **species only** (`seed-v1/methane/species.tsv`); NASA-9 + transport for CO2, N2, O2, H2O, Ar (+He, Ne, SF6); CO; air | **No CH4 NASA-9/transport, H2S/NH3 gas or siloxanes** | LFG/RNG once filled |
| Aqueous | NH3(aq)/NH4⁺, carbonate, Ca/Mg/Na, Fe, Cu, Zn, As, sulfate/sulfide/HS⁻; O2 Henry | Mining hydromet | Leachate pH/alkalinity/NH3 oracles; **no PFAS/COD/BOD** |
| Other | Synthetic textiles; FSRI rebond PU foam; EPDM, NBR; refrigerants R134a, R404A, R448A, R744, R290 | — | White-goods degassing |

### 3.2 Physics, decision and evidence crates (Reg. = `capability-maturity.json` level; "—" = unregistered)

| Crate / module | What it is (FACT) | Reg. | Waste use (INFERENCE) |
|---|---|---|---|
| fs-conduction | P1-tet `ScalarDiffusionOperator` "across heat, moisture, species and charge"; steady + linear-θ (`crates/fs-conduction/CONTRACT.md:3-19`) | **L2** | Landfill heat; steady saturated Darcy twin; linear cover gas |
| fs-thermal heat source | `ImplicitCoupledHeatSourceLaw` with sparse derivatives (`crates/fs-thermal/CONTRACT.md:557-580`) | L1 | Self-heating / ETLF column |
| `porous::wet::liquid::transient` | "Conservative one-dimensional evolution" of wetting liquid, vG–Mualem, Darcy + gravity (`crates/fs-material/src/porous/wet/liquid/transient.rs:1-18`); instantaneous branch "not … a Richards solver" (`…/liquid.rs:10-11`) | — | 1D percolation through cover/waste |
| `porous::permeability`, `porous::wet` | Klinkenberg layered gas permeation (`permeability.rs:1-14`); vG–Mualem k_rg | — | Cover gas permeability vs moisture |
| fs-porous | 1D ALE deformable reactive porous body (Darcy + binary Fick, capillarity, GAB, enthalpy, ROS2) (`crates/fs-porous/CONTRACT.md:3-27`); **hard-coded food species** `(m_s, m_sugar, m_w, m_ice, m_v, m_a, m_o, m_co2, m_etoh_l, m_etoh_v)` (`:53-56`); Michaelis–Menten `FermentationCard` (`src/kinetics.rs:584-589`) | — | Pattern for a waste column |
| fs-airflow | Fan curves, quadratic losses, "requires an explicit leakage branch", operating point (`crates/fs-airflow/CONTRACT.md:1320-1323`) | — | LFG header/well/air-intrusion analogue |
| fs-gas | Multicomponent species transport in 1D networks; finite-rate chemistry (`crates/fs-gas/CONTRACT.md:1053, 2058, 2122`) | — | LFG mixing; flare chemistry |
| fs-thermochem, `gas_mixture` | NASA-9; Wilke/Wassiljewa mixtures (`crates/fs-material/src/gas_mixture.rs:1-12`) | — | LFG ρ, cp, μ, HHV, Wobbe |
| `reaction_flow`, adsorption | CSTR (`reaction_flow.rs:1-12`); Langmuir | — | Leachate tanks; H2S media |
| `separation` | Rosin–Rammler cyclone partition (`separation.rs:1-12`) | — | Stream-accounting pattern; false friend for screens |
| `creep`, `plastic` | Norton; J2/Hill; Deshpande–Fleck "not an asymmetric soil cap" (`plastic/porous.rs:13`) | — | **None.** No MC/Cam-clay/consolidation |
| fs-solid | P1-tet small/finite strain, CutFEM | L2 (via conduction) | Slopes only after FS-11 |
| fs-em | Planar eddy solver (`crates/fs-em/src/induction_component.rs:1-12`); Maxwell-stress wrench (`force.rs:1-7`) | L2 (via `cli.electrothermal`) | Eddy-current separator seed |
| fs-tribo `ArchardLaw` | "Caller-supplied … Archard coefficient with no calibration claim" (`crates/fs-tribo/src/lib.rs:1978`) | — | Compactor/shredder wear cards |
| fs-asbuilt, fs-mesh, fs-geom | Registration with covariance; Delaunay; charts | fs-geom L2 | Survey registration. `fs-geocon::volume_certified` needs an exact-distance chart (`crates/fs-geocon/src/primitives.rs:458-464`), so it is a false friend for TIN airspace |
| fs-assimilate | Linear-Gaussian + Cx-free EnSRF | — | Calibrate L0/k on collected gas |
| fs-uq, fs-voi, fs-eproc, fs-race, fs-robust, fs-bo, fs-surrogate | KL/MLMC, VOI, e-processes, e-racing, CVaR, GP-BO, surrogates | — | Policy comparison, drift monitors, audit VOI, risk-averse dispatch |
| fs-rand, fs-scenario | Philox keyed by logical identity; CRN | — | Deterministic episodes (lift) |
| fs-evidence `balance` | `BalanceDefectReceipt` (`crates/fs-evidence/CONTRACT.md:1563-1600`) | L2 (colour) | Tonnage balance |
| fs-g1-train | Standalone PPO core (`README.md:27`) | — | Only RL; pattern |
| — | **No** LP/MILP, VRP, DES, vehicle dynamics, DEM, MC, consolidation or water-table Richards | — | Waste-owned or sitework FS |

---

## 4. Proposed `wastedb` pack design (DESIGN)

### 4.1 Principles

1. **Five identities, never conflated:** *component* (PET bottle), *grade/spec* (ReMA No. 1 HMS; APR PET bale), *stream* (single-stream, utility X, 2026-Q3), *lot/load* (ticket, bale), *in-place mass* (cell). This extends fa:R3 D-2.
2. **Basis is identity.** Mass basis (as-received, dry, VS, daf) and volume state (loose, cart, truck, trailer, baled, in-place with cover) are distinct keys or required axes.
3. **Regulatory conventions are not properties.** Examples (FACT[U]): CAA LandGEM L0 = 170 m³/Mg, k = 0.05/yr; inventory L0 = 100, k = 0.04 (arid 0.02); GHGRP oxidation 0.10. These go in `authority-parameter-set` packs, never answer measured queries, and are never promoted.
4. **No prices in packs.** Only `market-index-link` ids (fa:`:12253`).
5. **Genuine TSV.** Double-compile parity; `Estimated` ceiling; `*_known` axes plus a kitchen-style `unknowns.tsv`.

### 4.2 Families × properties (members FACT[U]; verify)

| Family | Members | Properties | FS analogue |
|---|---|---|---|
| MSW components (EPA Facts & Figures 2018) | Paper 23.1 %, food 21.6 %, plastics 12.2 %, yard 12.1 %, metals 8.8 %, rubber/leather/textiles 8.9 %, wood 6.2 %, glass 4.2 % of 292.4 Mt | Share by sector/region/year; bulk density by state; moisture; VS; cellulose/hemicellulose/lignin; DOC; BMP; k by climate; HHV/LHV by basis; ultimate analysis | Kitchen proximate → `waste-composition-v1` |
| Paper/OCC (ReMA paper stock) | OCC #11, DLK #13, mixed #54, SRPN #56, SOP, ONP | Bale density; moisture; prohibitives/outthrows %; yield; BMP (Eleazer 1997: OCC ≈ 152, office ≈ 217, newsprint ≈ 74 mL CH4/g dry) | None |
| Plastics (ASTM D7611) | 1 PET, 2 HDPE nat/col, 3 PVC, 4 LDPE/LLDPE film, 5 PP, 6 PS/EPS, 7 other; mixed 3–7 (APR) | Bulk density; **NIR class (carbon black → NIR-blind)**; float/sink; contamination; HHV (PE/PP ≈ 46, PS ≈ 41, PET ≈ 23, PVC ≈ 19 MJ/kg) | Virgin density (oracle) |
| Ferrous (ReMA 200-series) | No. 1/2 HMS, P&S, No. 1 busheling, bundles, shredded, cast, tin cans | Dimensions; Cu/Sn/nonmetallic limits; bulk density; magnetic class | Steel ρ, σ |
| Non-ferrous | UBC *Taldon*, *Taint/Tabor*, *Zorba*, *Twitch*; Cu No. 1 *Barley/Berry/Candy*, No. 2 *Birch/Cliff*; brass *Honey*; stainless | Alloy; recovery %; σ/ρ index; magnetic class (**cold-worked 304 weakly magnetic**) | Al/Cu/brass/SS |
| Glass | Flint, amber, green, 3-mix, fines | Colour purity; CSP limit; density; sorter class | Soda-lime |
| Organics | Food, yard, FOG, biosolids | Moisture, VS, C:N, BMP (protocol axis VDI 4630 / ISO 11734), k; theoretical CH4 (carbohydrate 0.415, protein 0.496, lipid 1.014 L/g VS); compost heat | Kitchen foods; `FermentationCard` |
| C&D | Concrete, shingles/RAP, wood (CCA/ACQ flag), drywall, fines | Density; recovery; sulfate; treated-wood and asbestos flags | Concrete/gypsum/wood |
| Textiles | Cotton, polyester, carpet | Density, moisture, DOC, HHV | FTX adapter |
| E-waste / batteries | Li-ion LCO/NMC/LFP, Pb-acid, CRT, Hg lamps | **Hazard flags** (thermal runaway, EPA 530-R-21-002; universal waste; RCRA D-codes; DOT) | None |
| Cover / ADC | Soil 6 in (40 CFR 258.21), tarps, foam, green waste, ASR, fines, ash | Thickness/areal mass; airspace use; gas k vs moisture; CH4 oxidation | FS-26 planned |
| Liners / geosynthetics | HDPE/LLDPE GM (258.40: ≥ 30 mil FML, ≥ 60 mil HDPE over 2 ft k ≤ 1e-7 cm/s; ≤ 30 cm head), GCL, GT, geonet | GM thickness, density, yield/break, SCR, OIT; GCL mass/k/flux; GT AOS/permittivity/puncture; transmissivity vs σn; **interface δ, c_a per ordered pair + hydration history**; **MARV/MinAV** (GRI-GM13/GCL3, copyrighted) | **`InterfaceSystemCard`**; FS-26/27 |
| Waste geotech | MSW by age/depth | Unit weight vs depth (Zekkos 2006); strength (Kavazanjian 1995, Bray 2009); Cc′, Cα′; k vs stress; vG; field capacity; heat | FS-11/12 |
| Leachate | Acetogenic / methanogenic (Kjeldsen 2002) | COD, BOD5, NH3-N, TDS, Cl, metals, pH, alkalinity, PFAS; axes phase, age | Aqueous ions |
| LFG / RNG | CH4 45–60 %, CO2 40–60 %, N2, O2, H2S, NMOC, siloxanes; tariff specs | Composition; species; HHV/Wobbe; wellhead thresholds (time-sensitive) | species/NASA-9 (CH4 incomplete) |
| PFAS | Treated paper/textiles, AFFF, biosolids, leachate | Flags; concentrations with method axis (EPA 1633). **OPEN (regulation moving)** | None |
| Markets | Fastmarkets RISI/AMM, Argus, Davis, BLS PPI WPU1012 | `market-index-link` only | None |

### 4.3 Carry-over vs new

| Concept | Status | Waste use |
|---|---|---|
| Claim + `ValidityDomain`, no extrapolation | Carry | k only in its climate class; density only in its state |
| Observation vs citation-only | Carry | Sort or BMP assay = observation; handbook value = citation-only |
| Coexisting claims + `SingleClaimOnly`/pin | Carry | Several BMP studies; pin or refuse |
| `*_known` axes | Carry | `moisture_basis_known`, `climate_known`, `compaction_known` |
| Basis-keyed names | **Carry (critical)** | `bmp-per-dry-mass` vs `bmp-per-volatile-solids`; `bulk-density-loose`/`-baled`/`in-place-unit-weight` |
| `constitutive-v1` | Carry | `waste-composition-v1`, `first-order-decay-v1`, `zekkos-unit-weight-v1`, `kavazanjian-bilinear-v1`, `methanotroph-mm-arrhenius-v1`, `langmuir-v1`; waste-owned registry executes |
| `kinetics-v1` | Partial | Fire only; LandGEM k is a climate constant |
| `species-v1`/`nasa9-v1` | Carry | CH4, CO2, N2, O2, H2O, H2S, NH3, siloxanes |
| `InterfaceSystemCard` | Carry (exact) | GM/GCL, GM/GT, waste/GM shear |
| `JointStatistics` | Partial | Composition covariance is singular; no log-ratio semantics |
| `NormalizationReceipt` | Blocked | US units need FS-02 |
| Typed test context | Pattern | BMP-assay and waste-sort protocols |
| `supersede`, `seal_corpus`, confidentiality wall | Carry | Annual re-sorts; customer tonnage sealed |
| **New** | — | Composition vector (basis, sum-to-one); categorical properties (hazard, magnetic, NIR, RCRA, DOT); one-sided bounds; distributions; time-varying state (remaining BMP, age; D10); `authority-parameter-set`; `market-index-link` |

### 4.4 Licence tiers (DESIGN; terms FACT[U])

| Tier | Sources | Rule |
|---|---|---|
| T-OPEN | EPA Facts & Figures, WARM, AP-42 §2.4, LandGEM, Volume-to-Weight Factors (2016), EPA 530-R-21-002; CFR; USDA (CC0); NIST; USGS | Pack with attribution |
| T-FACTS | Journal tables (Eleazer, Barlaz 1998, Kjeldsen, Zekkos, Bray); IPCC 2006 Vol 5 | FS's dominant posture (462 packs); **counsel OPEN** |
| T-SPEC | ReMA Circular, APR, GRI, ASTM | Grade ids/limits as facts at most; never text; **OPEN** |
| T-PROPRIETARY | Price indices; customer data | Never packed |
| T-QUARANTINE | Unclear rights | Never exported |

### 4.5 First oracles and phasing

| Oracle | Known answer |
|---|---|
| FOD closure | ∫₀^∞ kL0M e^(−kt) dt = L0·M; LandGEM 0.1-yr sum vs closed form |
| Units | 100 m³/Mg = 3,204 ft³/short ton; 1,200 lb/yd³ = 0.60 ton/yd³ = 711.9 kg/m³ |
| Buswell | Cellulose → 3 CH4 + 3 CO2: 3 × 22.414/162.14 = 0.4147 L/g |
| Eddy index | σ/ρ: Al ≈ 13 > Cu ≈ 6.6 > brass ≈ 1.8 > stainless ≈ 0.2 MS·m⁻¹ per g·cm⁻³ (INFERENCE, Estimated) |
| MRF balance | Inbound = bales + residue + ΔH2O (`BalanceDefectReceipt` style) |
| Geotech | Giroud head on liner; Zekkos asymptote γ0 + 1/β |
| Negatives | Basis swap; regulatory value as measured; price in pack; missing basis axis; JSON manifest; spec text in an observation |

**Phases:**
- W0: composition + densities + parity.
- W1: LFG authority sets + species + FOD.
- W2: organics, sortability, C&D.
- W3: geosynthetics, cover, geotech.
- W4: leachate, PFAS.

---

## 5. Physics needs → FrankenSim → gaps → asks

| Need | FS carrier (FACT) | Gap | Interim | Ask |
|---|---|---|---|---|
| LFG generation | `constitutive-v1` holds (L0, k); `recovery.rs` first-order | No FOD law/evaluator; no distributions | Closed-form FOD with LandGEM parity | W05 |
| LFG/RNG properties | NASA-9 + mixtures | CH4 molar mass only; no H2S/NH3/siloxanes | Own cards | W06 |
| Wellfield vacuum | fs-airflow (leakage, operating point); fs-gas | Well ROI, valve law, condensate | Pattern network | W07 |
| Cover gas + CH4 oxidation | fs-porous; Klinkenberg; k_rg(S); multicomponent ladder (`…NEW_DOMAINS.md:1981-1998`) | Multicomponent species; methanotroph kinetics | 1D column | W08 |
| Leachate / head on liner | 1D unsaturated transient; Darcy twin | Water table; ET/runoff; lateral drainage | HELP-style + Giroud | FS-10/15 |
| Settlement / airspace | None (`creep` = Norton) | Primary/secondary/biodegradation | Sowers, Park–Lee, Gibson–Lo | FS-12; W09 |
| Slope / liner stability | None | Limit equilibrium; interface shear | Bishop/Spencer | FS-11/12 |
| Heat / ETLF / fire | Conduction L2; coupled heat source; pyrolysis card | Biological heat; Al exotherm; smoulder | 1D enthalpy | W10 |
| AD / composting | `FermentationCard`; CSTR | ADM1-lite; aeration | Pattern | — |
| Leachate chemistry | Aqueous packs; CSTR; Langmuir | COD/BOD/PFAS | Cards | — |
| Routes / fleet | None | VRP, vehicle energy | Waste OR | FS-17/18 |
| Scale/transfer/MRF queues | None | DES | Own DES | FS-19 |
| Flow allocation | None | LP / min-cost flow | Lift `fmine-lp` | FS-21 |
| Eddy / magnetic separation | fs-em eddy + Maxwell stress | Rotating-rotor force; trajectory | Partition cards | W11 |
| Screens / optical / air | Cyclone (false friend) | DEM | Partition cards | — |
| Compaction | None | Density vs pressure/passes | Empirical | — |
| Airspace | fs-asbuilt; Delaunay | Certified TIN differencing | Own TIN | FS-03 |
| Units / spec semantics | SI-only; three uncertainty forms | US customary, bulk states, MARV | Own crate (`fmine-units` precedent) | FS-02/27 |
| `Validated` | No admission path | Anchored-source receipt | `Estimated` ceiling | W12 |

**Asks (DESIGN).** All go through the owner, as card data or oracles unless noted.

| Id | Ask | Witness |
|---|---|---|
| UA-FSIM-W01 | `waste-v1/` namespace + machine-readable licence tier (joins fa UA-FSIM-2) | Compiled pack + guide |
| UA-FSIM-W02 | Composition record: basis, sum-to-one, compositional uncertainty | Closure tests |
| UA-FSIM-W03 | Per-parameter uncertainty/distributions in `constitutive-v1` (joins fa UA-FSIM-4) | Round-trip + refusal |
| UA-FSIM-W04 | Categorical property payload | Typed refusal on numeric read |
| UA-FSIM-W05 | `first-order-decay-v1` law id + LandGEM oracle | Mass closure; parity |
| UA-FSIM-W06 | CH4 NASA-9 + transport; H2S/NH3 species (card data) | NASA TP-2002-211556 transcription |
| UA-FSIM-W07 | Porous-well/valve/leakage Component over fs-airflow/fs-gas | Conservation + operating point |
| UA-FSIM-W08 | Declared-species fs-porous + methanotroph card (owner work) | Elemental balance |
| UA-FSIM-W09 | Waste compressibility/strength law ids on FS-11/12 | Benchmark parity |
| UA-FSIM-W10 | Biological/exothermic heat cards on `ImplicitCoupledHeatSourceLaw` | Energy audit |
| UA-FSIM-W11 | Eddy-current-separator force adapter in fs-em | Sphere in rotating field |
| UA-FSIM-W12 | Anchored-source receipt for `Validated` (shared) | Colour tests |

---

## 6. Risks and pitfalls

| Risk | Evidence (FACT) | Mitigation (DESIGN) |
|---|---|---|
| Unconverged / churn | 535 commits in ~2 days; `coupled.multiphysics` L1; conduction demoted 2026-11-24; R3-era mining facts went stale (fa:R3 finding 14) | One pin; quarterly drift gate re-running this report's checks |
| Toolchain / paths | Nightly; out-of-repo `fsci-special` and asupersync; dirty tree | No link; parity from a clean clone |
| Float determinism | P2 is per ISA/toolchain (`COMPREHENSIVE_PLAN_FOR_FRANKENSIM.md:66`); commit `61c4d4088e` files "the fs-vfit cross-ISA fit/filter golden red on main" | Lifted Philox keyed by entity id; lifted `det`; fixed-order sums; ISA recorded in receipts; no cross-ISA goldens without two-ISA evidence |
| Short hash | 8-byte provenance prefix (`query.rs:1990-1992`) | Key on the full receipt hash |
| Colour laundering | matdb → `Estimated`; field data ≠ `Validated` (`docs/EVIDENCE_PORTFOLIO_DOCTRINE.md:30`) | `Estimated` ceiling |
| Unstated uncertainty | 97.2 % | Separate statistic claims; ratchet; W03 |
| Data licences | Free text; 462 "facts-only" packs | Own tiers (§4.4); counsel; prices never packed |
| Code licence | MIT + AI rider, carried "unmodified" (`LICENSE:12-44`) | Lifted files keep the rider; check FWM distribution |
| Regulatory vs physical | CAA defaults are conservative (FACT[U]) | `authority-parameter-set` tag |
| Regulatory claims | Kitchen HACCP no-claim precedent | "PreOperationalScreen / NoRegulatoryCertification" for NSPS/EG, NESHAP AAAA, Subtitle D, GHGRP outputs |
| **False friends** | matdb `density` is solid (Al 2,700 kg/m³) vs loose UBC ≈ 30 (FACT[U]); `recovery` = flotation; cyclone ≠ screen; `FermentationCard` = dough; FSRI = thermal, not HRR; `methane` = molar mass only; 304 SS weakly magnetic; `volume_certified` ≠ TIN; virgin ≠ post-consumer | `GATE-FWM-FALSE-FRIEND` lint (fa `GATE-AGG-FALSE-FRIEND` precedent) |
| FrankenSQLite | `ledger.design-ledger` L1 (FK-cascade bug) | No runtime dependency on the store/ledger |
| Upstream acceptance | Menu limited; ratchet blocks new error types | Data + oracles first |
| Time-sensitive rules | PFAS, NESHAP AAAA, GHGRP HH may have changed after June 2026 (OPEN) | Date-stamped authority packs with `supersede` |

---

## 7. Sources read

**frankensim:**
- `COMPREHENSIVE_PLAN_FOR_FRANKENSIM.md:1-85`
- `…NEW_DOMAINS.md:200-286, 1981-2017`
- `AGENTS.md:233-300, 530-560`
- `capability-maturity.json`
- `docs/{MATURITY_LEVELS,MATERIAL_DATA_EXPANSION_PLAN,FRANKENTEXTILES_INTEGRATION,EVIDENCE_PORTFOLIO_DOCTRINE}.md`
- `crates/fs-matdb{,-store}`
- `xtask/src/matdb_pack{.rs,/constitutive.rs}`
- `data/matdb/**` (census scripts)
- `crates/fs-evidence`
- Contract headers of the physics and decision crates
- `LICENSE`, `README.md`

**Siblings:**
- fm: `:1885-1975, 6199-6255`, `crates/fmine-materials`
- fa: §37 `:12081-12349`, R3
- fc: `:749, 6629, 7181`
- fsw: `:440-481, 1908-1916, 2300-2318`
- FWM `deep-research-results-chatgpt.md`
