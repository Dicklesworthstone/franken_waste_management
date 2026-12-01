# MOR_CASE — FrankenWaste (neutral case file)

Run: `.mor/run-20261130T2200Z/`. Prepared 2026-11-30 by the lead operator. This file states evidence, owner facts,
derivations and unknowns. It does not state the plan's thesis. Every downstream pass (Brenner B1–B4, MOR P01–P02,
idea wizard, plan writers, auditors) cites rows here as `E###`.

Evidence-status tags on each row:
- **FACT-V** — verified on 2026-11-30 by a direct file read, API call or fetch (by the lead or a research digest that
  states it verified the item).
- **FACT-R** — reported by an owner-supplied document (deep-research report `DR1`) with its own citation; not
  independently re-verified here. Treat as strong prior, not settled fact.
- **FACT-S** — sibling-repo fact at a pinned commit (`repo@sha:path:line` where available).
- **DERIV** — transparent derivation; inputs shown; illustrative unless its inputs are FACT.
- **OWNER** — attributable owner statement, value or constraint.
- **UNK** — unknown; named because it could change a decision.

Pinned sibling commits (2026-11-30): franken_mining `70cb5ad0a10a6fceaf4eb29919ab67d08f218457`; franken_aggregates
`60743afaaf47d733048e145294660c805e93fee7`; frankensim `ca0860babf6c7e3c2e3c84c0266303421cfe27b4`; franken_accounting
`bc855a14fda3779e8ce9b718a2e7f7d33a748ffd`; asupersync `f79b561c744a99385a4c6f10e07661d145ec32aa`.

Research digests (this project): R1 `planning/research/R1_frankensim_matdb_for_waste.md` (FrankenSim/matdb, pinned
`f6ab96274a`), R2 `planning/research/R2_franken_accounting_for_waste.md` (FA), R3
`planning/research/R3_public_data_sources_landfills_us_canada.md` (public data). Owner documents: `deep_research_prompt.md`
(DRP), `deep-research-results-chatgpt.md` (DR1).

---

## Decision Contract

- **Primary question.** What architecture, scope, wedge and sequencing should FrankenWaste adopt so that a bottom-up
  simulator of waste enterprises (customers → routes → trucks → transfer → MRF/scrap/organics → landfill → gas →
  closure → books → capital), a gym that scores agent policies on it, a public digital twin of U.S. and Canadian
  disposal assets, and an agent-legible operating layer that later shadows real operators read-only, deliver the
  most long-run, evidence-honest value per unit of build effort?
- **Decision owner.** The project owner (E001). Plan writers propose; the owner ratifies.
- **Horizon.** 24 months of build (sibling convention: M0 month 3 … M4 month 24, E022); asset decisions modelled
  inside the product span 30–100 simulated years (landfill life plus post-closure, E120, E127).
- **Scope.** Non-hazardous solid waste: residential, commercial, roll-off/industrial collection; transfer; MRFs and
  recyclables; scrap-metal recovery and sale; C&D; organics (compost/AD); MSW and C&D landfills; landfill gas,
  electricity and RNG; leachate; closure/post-closure; municipal contracts and franchises; accounting; capital and
  M&A. U.S. and Canada for data. Exclusions to be decided (OPEN): RCRA Subtitle C hazardous-waste operations,
  medical waste, E&P waste, waste-to-energy operations (E002, E010).
- **Success criterion.** A fresh agent and a human manager can each complete named jobs end to end from the shipped
  surface, on evidence they can inspect, with typed refusals where evidence is missing; the gym's scores cannot be
  gamed by known exploits; the public twin never claims more than its evidence supports (E005–E008).
- **Loss function (owner-weighted, E003–E009).** Most costly errors, in rough order: (1) a gym or agent that is
  rewarded for destroying long-lived value (e.g., consuming scarce airspace for current EBITDA) or for gaming the
  scorer; (2) public-data estimates presented as site facts; (3) building breadth before an end-to-end wedge works
  (sibling lesson L1); (4) an agent surface that agents cannot use unaided; (5) any route to real-world actuation or
  non-public competitor data; (6) wasted build and token effort.
- **Constraints.** Rust; asupersync and the franken suite consumed for real; FrankenSim's materials database
  expanded, not forked; franken_accounting as book of record; sibling repos read-only; no actuator toward real
  systems; competition-law sensitivity (E140–E143).
- **Changeability.** Crate boundaries, verbs and registries are cheap to change before M1; the epistemic core
  (Claim, evidence classes, ledger, sealer) and the integration postures are expensive to change after M0.

---

## Source Access

- Owner documents in the project root (`deep_research_prompt.md`, `deep-research-results-chatgpt.md`) — read in full.
- Research digests `planning/research/R1..R3` — produced by bounded research agents on 2026-11-30 from pinned sibling
  commits and public URLs (access dates inside each digest).
- Sibling repositories under `~/projects/` — read-only at the commits in the header.
- Public web — bounded fetches recorded per pass (URL + access date); no credentials, no personal data sent.
- Reproductions — `.mor/run-20261130T2200Z/repro/` (durable) and scratch under `$TMPDIR/` (not
  durable; B-pass scripts).

## Evidence Index

All evidence rows below (Parts A–H and J) are the Evidence Index; part labels are bold text, not headings.

**Part A — Owner facts and constraints**

| ID | Tag | Statement |
|---|---|---|
| E001 | OWNER | The owner requests `COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md`: a complete bottom-up simulation system and "gym" for landfills, fleets of garbage trucks and routes, recycling facilities, separation of valuable metals for sale to scrap collectors, landfill management, tipping fees, "to make the most productive use and money over the long term of these assets". |
| E002 | OWNER | Target users are AI agents managing entire waste companies end to end autonomously — named: Waste Management, Republic Services, Waste Connections, Casella, Clean Harbors, plus smaller regional players. Clean Harbors is primarily hazardous/industrial (E132), which bears on scope. |
| E003 | OWNER | The system must be "agent-intuitive, agent-ergonomic, agent-legible". |
| E004 | OWNER | Built on asupersync and the franken suite; "should really leverage and expand on frankensim and frankensim's existing elaborate materials database". |
| E005 | OWNER | franken_mining is "a very good worked example"; franken_aggregates "has a lot in common" (local regional monopolies driven by transport cost and low $/ton cargo). |
| E006 | OWNER | Wants a digital twin of every major US landfill "including as many stats as possible", from free sources (EPA, antitrust cases, SEC, FTC, map data). |
| E007 | OWNER | Process: study siblings first, then use planning-workflow, idea-wizard, modes-of-reasoning-project-analysis and brennerbot-with-ntm. |
| E008 | OWNER | Token discipline: prior similar planning runs used "dozens of subagents" and "tens of millions of tokens"; be thoughtful. |
| E009 | OWNER | The owner's research brief (DRP) emphasises: marginal vs average customer economics; payload by weight vs volume; transfer break-even; airspace value and preservation; internalization as avoided external cash; EBITDA-to-cash; AI value measured in eliminated cash cost not minutes; investor diligence questions. |
| E010 | OWNER | DRP §1 scopes MSW, C&D, industrial non-hazardous, and "other permitted waste streams", with recycling, organics and LFG "where they materially affect the core business". |

**Part B — Sibling program facts (pattern and lessons)**

| ID | Tag | Statement |
|---|---|---|
| E011 | FACT-S | Mining plan (841 KB) and aggregates plan (1.41 MB) share a structure: document control with FACT/DESIGN/HYPOTHESIS/TARGET/OPEN labels; thesis with bets and falsifiers; epistemic core (Claim, evidence classes, forecast registry, refusals); domain chain end to end; substrate/suite; verification, gates, kills; milestones and beads. |
| E012 | FACT-S | Mining's "implemented" definition has seven parts (crate, CONTRACT.md, pinned-oracle KATs, Claims at boundaries, LabRuntime tests, robot CLI reachability, recorded gate PASS) (mining plan:41–53). |
| E013 | FACT-S | Mining hard-wires four no-claim flags false in every envelope (`reserve_disclosure_claim`, `execution_authorized`, `geotechnical_signoff`, `regulatory_compliance_claim`); aggregates adds `source_qualification_claim` and provisionally `competition_law_clearance_claim` (aggregates PLAN_SPINE §S10). |
| E014 | FACT-S | Aggregates "paradox": money is made in site decisions that depend on privately held site quantities; public data constrain mostly aggregates, so "a national twin can match every published total and be wrong at every site" (aggregates plan:323–335). |
| E015 | FACT-S | Aggregates resolution: bound, don't point-identify; let the gym vary what the public cannot see (misspecification families); give the operator its own evidence; act under `Indeterminate` with a policy; measure improvement by `EvaluationDesign` (aggregates plan:349–383). |
| E016 | FACT-S | Aggregates "value–measurability inversion": the levers worth most (pricing, reserves, M&A) are the least measurable in a read-only shadow; fast physical levers are most measurable (aggregates plan:449–487). |
| E017 | FACT-S | Aggregates gym: frozen `PolicyArtifact`, sealed `ConfirmationRequest` against a pre-qualified baseline slate, paired seeds/shock blocks, α_i = 0.05/[i(i+1)], six clocks (Event…Year), seasons (Dispatch, Campaign, Commercial, Reserve, Franchise), hard obligations checked before cash, sealed truth in a separate OS user (`fquarry-sealer`) (aggregates PLAN_SPINE §S7.6; plan:9666–10002). |
| E018 | FACT-S | Aggregates agency: one envelope over four worlds `Sim`, `Replay`, `Shadow`, `Reality`; only Sim executes modelled effects; mandates grant scope; admission is a predicate on joint shared-state change in one cell; a score never grants authority (spine §S7.8; plan:10679–10731). |
| E019 | FACT-S | Aggregates competition wall: no non-public competitor data in any store; per-firm pricing; no multi-firm joint optimisation; rivals in the metro twin are frozen synthetic policies (spine §S7.10). |
| E020 | FACT-S | Aggregates postures per foundation use: Consume, Lift, Data, Worker, Oracle, Pattern; four Cargo closures (`main` asupersync `=0.7.0`; `ingest` fsqlite `=0.5.1`; `mcp` fastmcp-rust `=0.14.0`; `oracle` dev-only); FA strictly out of process via `fa --json`; FrankenSim never linked in v1 (spine §S7.1; plan:11583–11650). |
| E021 | FACT-S | Aggregates crate cap: main workspace ≤ 12 crates through M1; modules first, crates when a boundary is earned; scope by milestone allowlists (`xtask check-allowlist`), not LOC budgets (spine §S9; lessons L1, L2, L16). |
| E022 | FACT-S | Sibling milestone convention: M0 month 3, M1 month 6, M2 month 12, M3 month 18, M4 month 24 (aggregates spine §S3). |
| E023 | FACT-S | Lessons L1–L22 (aggregates plan:780–809), including: L1 bind work to the wedge (mining planned 59 crates before code); L3 consume for real (mining had zero `asupersync::` call sites); L4 no stand-in data; L5 process records must represent evidence (87 beads closed in 12 s); L8 gate arithmetic up front; L12 coverage without power; L13 self-verified PASS; L17 suite version skew; L18 tooling outgrows product (xtask 22%); L21 catalogue identity ≠ material identity; L22 an exact solver can be wrong at its adapter boundary. |
| E024 | FACT-S | Aggregates flagships FA-1…FA-5 (archetypes: where it must work) and flagship programs FP-1…FP-8 (capabilities: private operator twin, operator-run studies, downstream functional performance, evidence procurement, topology+capital portfolio, model-in-the-loop confirmation, circular materials enterprise, decision cockpit) (plan:632–713). |
| E025 | FACT-S | Aggregates FP-7 "circular materials enterprise" already sketches inbound custody, contamination testing, sorting, metal recovery, rejects, disposal, gate fees vs purchases vs sales as separate economic events (plan:707). |
| E026 | FACT-S | Exit codes (mining E026, adopted by aggregates): 0 OK; 2 usage; 3 domain-law refusal; 4 degraded; 5 foundation I/O; 6 conflict/stale; 7 safety/authorization; 8 verification failure; 9 outcome unknown; never 1 (spine §S10). |
| E027 | FACT-S | Aggregates' planning run produced: 9 research reports (~1 MB), 8 Brenner passes + 8 cross-exams + adjudication, an idea-wizard pass, MOR passes + audit, ~20 plan-part writers, and many review rounds (planning/ directory listing, 2026-11-30). |
| E028 | FACT-S | Aggregates code at pin: 6 crates + xtask (`fquarry-cli/core/ledger/runtime/verify/wire`); `fquarry-runtime` depends on `asupersync =0.7.0` with `slim-runtime-profile` + `process` (`crates/fquarry-runtime/Cargo.toml:12`). |
| E029 | FACT-S | Mining code at pin: ~50 `fmine-*` crates including `fmine-acctpack`, `fmine-fa-bridge`, `fmine-metalacct`, `fmine-lp`, `fmine-gen` (seal/harness), `fmine-mcp`, `fmine-tui`, `fmine-materials`. |

**Part C — Substrate and suite facts**

| ID | Tag | Statement |
|---|---|---|
| E041 | FACT-V | Current versions (Cargo.toml at HEAD 2026-11-30): asupersync 0.7.0; frankensqlite crates 0.5.1; fastmcp_rust 0.14.0; frankentui 0.11.1; frankenscipy 0.5.2 (aggregates pinned 0.5.1); franken_numpy 0.6.0. |
| E042 | FACT-S | Aggregates `franken-stack.lock` records asupersync `=0.7.0` slim+process as Consume candidate with fallback "Bounded std threads/sockets supervisor"; franken-kernel `=0.7.0` optional (franken_aggregates/franken-stack.lock:17–60). |
| E043 | FACT-S | FA pins asupersync 0.5.0, needs a pinned nightly and `-Z bindeps`; README verdict RED at 46e48c36102d (2026-11-23); 529 beads (242 closed, 164 in progress, 123 open); local `main` diverged from `origin/main` (R2 §0, §2.2). |
| E044 | FACT-S | FA usable today: immutable posting with dry-run and idempotency; period law; Workpapers; certified reports; `fa-verify`; straight-line schedules; external-subledger feeds (≤128 rows, 32 legs, 8,192 bytes); `fa consolidate` within one multi-entity single-currency book with intercompany role `intercompany_activity` (R2 §0.6, §1.2). |
| E045 | FACT-S | FA lacks: mass/volume/energy units (13 units only); units-of-consumption depletion and estimate revision; PV/accretion; multi-period `Recognize`; custom dimensions; cross-book translated consolidation; non-linear Canon rules (R2 §0.2). |
| E046 | FACT-S | Mining and aggregates post monthly site-family summaries with Merkle-folded detail, never per-ticket; daily posting needed ~30× the human review capacity of monthly (R2 summary; mining §21). |
| E047 | FACT-S | FrankenSim requires nightly (`fs-qty` uses `generic_const_exprs`, `nightly-2026-07-06`); fs-matdb's dependency chain reaches out-of-repo paths (`../../../frankenscipy/crates/fsci-special`); 28 registered capabilities, 18 at L2 and 10 at L1, none above L2 (R1 summary). |
| E048 | FACT-S | FrankenSim licence: MIT with an OpenAI/Anthropic rider that must pass unmodified with derivative works (`LICENSE:12-44`, R1). |
| E049 | FACT-S | FrankenSim siblings disagree on posture: mining/aggregates/chemistry lift or copy and never link; sitework/electrician write physics upstream and link at a clean commit; sitework's planned FS-02 (US units, loose/compacted volumes), FS-03 (certified TIN volumes), FS-10 groundwater, FS-11 soil laws, FS-12 settlement/slopes, FS-15 solute transport, FS-19 DES, FS-21 LP, FS-26 geosynthetic cards, FS-27 MARV spec bounds — none landed (R1 summary). |
| E050 | FACT-S | matdb pipeline: TSV manifest + sources → `xtask matdb-pack` (compiler semantics v13; compiles twice, refuses nondeterminism) → binary packs → FrankenSQLite index with seal → typed queries returning `Evidence<PropertySample>` + usage receipt (R1 §2.1). |
| E051 | FACT-S | matdb census: 877 seed packs + 118 kitchen packs; 6,431 claims; 97.2% uncertainty `unstated` (→ NoClaim at query); units SI-only (no lb, yd, short ton, gal, psi, Btu, scf); best template is kitchen-v1 (116 `constitutive-v1` cards, claims registry, unknowns.tsv, non-waivable regulatory no-claim) (R1 §2.3–2.5). |
| E052 | FACT-S | matdb features that fit waste: basis-keyed property names (precedent: Bond work index metric-tonne vs short-ton keys); `InterfaceSystemCard` ordered pairs with named history (liner interface shear); `*_known` axes; coexisting claims with pin/refuse; `supersede`; `seal_corpus` (R1 §2.2, §4.3). |
| E053 | FACT-S | matdb has no waste data: zero hits for landfill, leachate, biogas, MSW, compost, geomembrane, PFAS, lithium-ion; no paper/OCC, soils, asphalt; no UBC alloys 3004/5182; methane has molar mass only (no NASA-9/transport); no H2S/NH3/siloxane gas cards (R1 §3.1). |
| E054 | FACT-S | FrankenSim has no LP/MILP, VRP, discrete-event simulation, vehicle dynamics, DEM, Mohr–Coulomb/Cam-clay, consolidation/settlement, limit-equilibrium slopes, or water-table Richards flow (R1 §3.2). |
| E055 | FACT-S | FrankenSim pieces with waste use (maturity): fs-conduction diffusion L2; fs-thermal coupled heat source L1; fs-material 1D unsaturated liquid transport (unregistered); fs-porous 1D reactive porous body with hard-coded food species (unregistered); fs-airflow networks; fs-gas multicomponent 1D; fs-thermochem NASA-9; fs-em eddy currents with Maxwell stress (L2 indirect); fs-assimilate EnSRF; fs-eproc/fs-race/fs-robust/fs-bo; fs-rand Philox; fs-evidence `BalanceDefectReceipt` (R1 §3.2). |
| E056 | FACT-S | FrankenSim churn: 535 commits in ~2 days before the R1 pin; a cross-ISA golden was red on main; float determinism guaranteed only within one ISA/toolchain profile (R1 summary). |
| E057 | FACT-S | Mining's materials corpus is JSON with a TSV schema name, not genuine matdb TSV (`fmine-materials/src/corpus.rs:21`, R1). |
| E058 | FACT-V | Name check 2026-11-30: crates.io returns 404 for `fwaste`, `fwaste-core`, `fwaste-cli`, `franken-waste`, `ftip`, `fhaul`; 200 (taken) for `fwm`. `fw` is the franken_whisper binary in this workspace. |
| E059 | FACT-V | NTM 1.38.1, codex, gemini, `br`, `bv` installed on the owner's machine (2026-11-30). |

**Part D — Industry facts (owner's deep research DR1; FACT-R unless re-verified)**

| ID | Tag | Statement |
|---|---|---|
| E101 | FACT-R | Waste Connections 9M-2026: $8.71B gross service-line revenue, $1.14B intercompany eliminated, $7.57B consolidated; landfill $1.222B gross → $739M net; transfer $1.189B → $603M (DR1:3, :30). |
| E102 | FACT-R | WM 2025: $25.5B gross collection-and-disposal revenue, $20.7B after $4.84B intercompany; net revenue $25.20B incl. collection $15.42B, landfill $3.78B, transfer $1.50B, recycling $1.49B, renewable energy $478M, healthcare $2.51B (DR1:30, :38). |
| E103 | FACT-R | Republic 2025 revenue $16.59B; Recycling & Waste segment $14.83B revenue, $4.94B adj. EBITDA (DR1:38). |
| E104 | FACT-R | EPA Facts & Figures latest year is 2018: 292.4 Mt generated, 146.2 Mt landfilled, 69 Mt recycled, 24.9 Mt composted, 34.6 Mt combusted (DR1:34; R3 §2.5 confirms latest year still 2018). |
| E105 | FACT-R | NAICS 562111 and 562212 mix activities; no authoritative clean national segment table exists (DR1:36). |
| E106 | FACT-R | Fragmentation is greatest in collection; disposal is structurally less fragmented because landfill entry is harder (DR1:40). |
| E107 | FACT-R | Waste Connections 2025 segment EBITDA margins ranged 26.5% (Eastern) to 45.2% (Canada) under one owner (DR1:77). |
| E108 | FACT-R | Useful operating units: residential stops/hour, households/route-day, minutes/stop; front-load lifts/hour, minutes/lift, revenue/lift, weight/lift; roll-off hauls/day, round-trip minutes, box turns; transfer tons/hour, queue minutes, trailer utilization; landfill tons/day, contribution/ton, cy consumed/ton (DR1:87–93). |
| E109 | FACT-R | "The key route-economics error is treating average cost as marginal cost"; a same-street stop vs a 20-minute detour vs a stop that forces an extra 45-minute dump trip have discontinuously different marginal economics (DR1:95–99; illustrative inputs). |
| E110 | FACT-R | Paid route hours decompose into productive service, between-stop travel, disposal travel, disposal queue/unload, exceptions, breakdown delay, breaks/admin, overtime recovery; correct before/after measures are route hours, overtime, missed services, disposal trips, truck count, complaints — not optimizer score (DR1:103–117). |
| E111 | FACT-R | 2026 municipal truck bids: Maui ASL ~$457k; Columbus CNG ASL ~$458k; Islip diesel ASL ~$354k; Merced FEL ~$394k; Fresno side-loader ~$537k, rear-loader ~$448k (DR1:121). |
| E112 | FACT-R | Required owned trucks ≈ peak daily routes ÷ (1 − spare fraction); 50 routes at 8% → ≥ 55 trucks (DR1:127–135). |
| E113 | FACT-R | BLS May 2025 refuse collectors mean $25.39/h, median $23.89/h; diesel mechanics median $61,770 (DR1:139). R3 §2.8 (Vd) gives OEWS 53-7081 median $49,690/yr, 147,240 employed. |
| E114 | FACT-R | NYC CWZ escalation weights: 34% labor, 4% fuel, 9% truck maintenance, 53% other (DR1:155). |
| E115 | FACT-R | WCN 2025: core price +$537M offset by lower surcharges to +$526.6M price; volume −$238M while shedding low-margin municipal residential work (DR1:157). |
| E116 | FACT-R | Price/churn: 1,000 customers × $300/mo, +8% price, 4% churn → revenue +3.68%; profit effect depends on whether churn is scattered (little cost removed) or concentrated (a route removed) (DR1:172–180; illustrative). |
| E117 | FACT-R | Seattle–Recology contract 2019-04-01 to 2029-03-31 with city options for two 2-year extensions; Seattle rails waste to Columbia Ridge, OR (DR1:184, :284). |
| E118 | FACT-R | Transfer break-even formula C_direct = H_c·T_d/P_c + F_d vs C_transfer = H_c·T_t/P_c + F_xfer + H_l·T_l/P_l + F_dest; illustrative break-even ≈ 36 min direct round trip (DR1:212–229, :593–602). |
| E119 | FACT-R | WM 2025: 127.7 Mt depletable tons received; weighted remaining permitted life ~38 yr (~39 incl. expansions); 16 landfills not accepting waste; expansions pursued at 15 sites (DR1:247). R3 §2.9 (Vd): 4,982 M cy permitted + 144 M cy expansion. |
| E120 | FACT-R | Republic 2025: 5.027 B cy available capacity; net landfill investment $5.083B ≈ $1.01/cy (book ratio, not marginal value); 86 M cy consumed; $547M depletion/amortization; $114M accretion (DR1:249, :377). |
| E121 | FACT-R | 40 CFR Part 258 (Subtitle D): composite liners, leachate collection, groundwater monitoring, gas management, final cover, closure, 30-year post-closure (state-adjustable), financial assurance mechanisms (trusts, surety, LOC, insurance, corporate test, guarantees) (DR1:253, :264). |
| E122 | FACT-R | Illustrative cell: $40M for 5.0 M cy at 0.60 t/cy → $13.33/t capacity-creation cost; 0.50 → $16.00; 0.70 → $11.43 (DR1:268–276). |
| E123 | FACT-R | Airspace scarcity: MSW at $50/t net contribution and 0.65 t/cy → $32.50/cy; low-density stream at $35/t and 0.40 t/cy → $14/cy; the highest-margin-per-ton customer is not necessarily best (DR1:278–280). |
| E124 | FACT-R | Special-waste worked example: 500 kt over 5 yr at $45/t, 0.40 t/cy consumes 1.25 M cy for $22.5M ($18/cy); at $32/cy displaced value the opportunity cost is $40M; net −$17.5M before discounting (DR1:620–624). |
| E125 | FACT-R | Internalization benefit = external tip avoided − (incremental operating + cell/closure + airspace scarcity); e.g., $70 − ($15 + $12 + $10) = $33/t; internal transfer price is irrelevant to consolidated cash (DR1:290–302). |
| E126 | FACT-R | Raising outside tips can push independents toward rival transfer/rail/disposal; external tipping is a portfolio decision (DR1:302). |
| E127 | FACT-R | Columbia Ridge (WM, OR) opened 1990, ~12,000 acres, ~700-acre permitted footprint, ~320 Mt remaining capacity per Oregon material; Apex (Republic Dumpco, NV); Arbor Hills (GFL, MI) with leachate/air enforcement and a 2022 consent judgment; Coventry VT permitted 600,000 t/yr with 18–20 yr remaining (DR1:284–288, :573). R3 §2.4 corrects the Apex Title V date to 2026-06-16. |
| E128 | FACT-R | Methane: GHGRP thresholds; EPA enforcement continues on calculation and control compliance; PFAS: 2024 CERCLA designation of PFOA/PFOS; conventional LFG controls not designed to destroy PFAS (DR1:310–312). |
| E129 | FACT-R | MRF economics = collection fee + processing fee + commodity sales − residue disposal − processing cost; commodity risk allocation is contract-specific; Republic reported ~70 AI sorting robots at 26 sites and ~$1B recycling investment since 2017 (DR1:318–332). |
| E130 | FACT-R | RNG illustration: 600,000 MMBtu/yr × ($3 commodity + $8 attributes − $4 opex) = $4.2M; attributes $3 → $1.2M; D3 RINs under RFS; 45Z credit 2025–2029; IRS Notice 2026-53 updated emissions table (DR1:342–344). |
| E131 | FACT-R | Episodic volumes (2025 western wildfires, LA wildfire remediation, Hurricane Helene) flattered landfill volume (DR1:436). |
| E132 | FACT-R | GFL sold Environmental Services in March 2025 at $8.0B EV, retaining equity; expanded solid waste in 2026 (Frontier TX, SECURE western Canada); Clean Harbors operates hazardous landfills (R3 §2.9: 8 sites, XBRL-tagged). |
| E133 | FACT-R | Private platforms: Apollo–Noble (May 2026), Littlejohn/Ares–IWS, Macquarie–LRS, Kinderhook–Capital Waste (DR1:54). |
| E134 | FACT-R | Technology already deployed by majors: WM >5,000 vehicles with ADAS/AI cameras (~90% of core collection fleet), Smart Truck contamination/overload detection; Republic RISE, MPower, AI sorting; WCN tablets/route optimization/$10M camera upgrade; Casella >2,000 front-line trucks with onboard computers (DR1:446). |
| E135 | FACT-R | DR1 ranks AI opportunities: (1) contract/invoice revenue assurance; (2) route balancing + disposal-trip scheduling; (3) customer profitability + repricing; (4) camera verification/contamination; (5) predictive maintenance; (6) landfill airspace/compaction; (7) customer service; (8) LFG well-field; (9) container fill; (10) MRF sorting; (11) M&A diligence; (12) autonomy. Pilot costs are illustrative underwriting ranges, not quotes (DR1:450–466). |
| E136 | FACT-R | "Clean data and conventional optimization often beat AI"; VRP is operations research; ML predicts stop duration, traffic, weight, blocked-service probability, queue time; LLMs add most in contract extraction (DR1:467). |
| E137 | FACT-R | Revenue assurance illustration: $50M operator, 0.75% valid collectible leakage = $375k vs $250k pilot + $80k/yr; measure cash collected, not flags (DR1:483–498). |
| E138 | FACT-R | Route-software illustration: 80 routes, $1.2M overtime, −18% overtime, one truck deferred → year one negative; positive only if a truck/driver pair is permanently removed (DR1:626–640). |
| E139 | FACT-R | Counterintuitive findings: lower tonnage can improve collection economics; churn after price can be good or bad by geography; a landfill with less life can be worth more per cy; internalization ≠ internal revenue; best AI may look like accounting software; 1 point of compaction can beat a large route project at a scarce site (DR1:686–698). |
| E140 | FACT-V | DOJ waste merger decrees: WM/ADS 2020 (15 landfills + 37 transfer stations divested to GFL, addresses listed; 33 collection + 24 disposal markets by county/municipality); Republic/Santek 2021 (Chattanooga disposal ~82% share, HHI 6,980); Republic/Allied 2008 (disposal competitors within ~25–35 miles); Star Atlantic/Veolia 2012; WM/Deffenbaugh 2015 (R3 §2.10, Vd). |
| E141 | FACT-V | No decree for WCN/Progressive 2016, Republic/US Ecology 2022, GFL/WCA 2020 (R3 §2.10, Vd). |
| E142 | FACT-R | NYC Commercial Waste Zones: 20 zones, 3 authorized carters each; businesses may negotiate below maximum rates; brokers licensed by BIC (DR1:28, :555–561). R3 §2.12 (Vd): BIC caps $26.87/cy loose and $17.64/100 lb (eff. 2024-08-31); CWZ per-awardee max rates only behind a reCAPTCHA calculator. |
| E143 | FACT-R | Waste markets are local: collection competition is drawn in minutes and route adjacency; disposal markets are broader via transfer, rail and barge (DR1:62–77). |
| E144 | FACT-R | Phoenix enterprise fund: 86% of solid-waste revenue from residential fees; $42.32/mo from 2026-07-01, scheduled $47.32 (2027), $51.32 (2028); $5/mo discount for 60-gal vs 90-gal (DR1:563–569). |
| E145 | FACT-R | San Francisco 2026–2028 rate process found ~$22.5M revenue over-projection from tonnage growth that did not materialize (DR1:587). |

**Part E — Public-data facts (R3; tags as in R3)**

| ID | Tag | Statement |
|---|---|---|
| E201 | FACT-V | GHGRP Subpart HH RY2023: 1,125 MSW landfills (933 open, 845 with gas collection, 897 with scales); median design capacity 10.6 Mt, p90 47.6 Mt; reported CH4 3.24 Mt; parent strings WM 262, Republic 177, WCN 48, GFL 30, Rumpke 9, Casella 9; TT 162 industrial landfills (R3 §2.1). |
| E202 | FACT-V | HH tables include `hh_hist_yr_waste_qty` (annual disposal for years **before** the facility's first GHGRP report only — see E609; 32,877 rows RY2023), `hh_ann_waste_disposal_qty` with method flag, `hh_landfill_info` (capacity, open/close, est. closure year), `hh_gas_collection_system_detls` (wells, flow, collection efficiency), `hh_waste_qty_details` (DOC, k), `pub_dim_facility` (FRS ID, parent with %) (R3 §2.1). |
| E203 | FACT-V | GHGRP status: 2025-09-16 proposal (90 FR 44591) would remove HH and TT; no final rule as of 2026-11-30; RY2025 deadline moved to 2027-03-10; RY2024 collected but not published (0 rows); EIP FOIA copy exists (licence unstated) (R3 §8.1). |
| E204 | FACT-V | HH emissions are modelled (first-order decay or recovered gas) with default collection efficiencies; only landfills above 25,000 t CO2e report; quantities self-reported with method flag (R3 §2.1). |
| E205 | FACT-V | LMOP: 2,641 landfills (1,266 open); design capacity filled for 1,347, WIP for 2,175 (mostly year 2022), acceptance for 2,233; latest file Sep 2024; partner ICR expires 2026-12-31; 542 operational LFG projects at 488 landfills (R3 §2.2). |
| E206 | FACT-V | Cross-walk: 1,120 of 1,125 HH sites match LMOP on the 7-digit GHGRP ID; 1,115 carry FRS ID; names match exactly for only 39%; LMOP–GHGRP point distance median 0.54 km, 42 pairs > 10 km; 51 major-owner mismatches (LMOP lags) (R3 §5.2–5.3). |
| E207 | FACT-V | About a dozen states publish per-landfill remaining capacity (CA, TX, MI, OH, IL, NC, GA, VA, MD, WI, FL one-off, NY PDFs) in inconsistent units and dates; PA, WA, OR, IN publish none (R3 §3). |
| E208 | FACT-V | Posted per-facility tipping fees: only Ohio and North Carolina; FL and WA by county; TX and SC statewide averages; EREF is paid (T4) (R3 §2.11). |
| E209 | FACT-V | Origin-of-waste detail: CA RDRS (jurisdiction → facility quarterly), IN (facility × origin state/county quarterly), MI (origin state/country), NC (facility import/export), OH (district flows), WA (tons to OR) (R3 §0.4). |
| E210 | FACT-V | SEC: WM, Republic, WCN, GFL disclose airspace only in aggregate; Casella names 9 landfills, capacity aggregate; Clean Harbors tags per-site airspace in inline XBRL (8 sites); US Ecology FY2021 per-site (R3 §2.9). |
| E211 | FACT-V | Unit heterogeneity: GHGRP metric t; LMOP short tons; CA/MI/IL cy (IL "gate cy"); VA converts cy→t at 1,000 lb/cy; WCN tons; GFL metric tonnes; Clean Harbors cy (R3 §5.3). |
| E212 | FACT-V | Canada: ECCC GHGRP 145 landfills (2024); NPRI; Landfill Methane Regulations SOR/2025-279 final (~180 landfills, ≥98% destruction) with no public-registry clause found; Ontario per-site LFG 2010–2025; Quebec no per-site tonnage (R3 §4). |
| E213 | FACT-V | Remote sensing: 3DEP national baseline complete 2026-09-30, public domain; repeat epochs only where re-flown; DEM differencing 5 cm bias over 100 acres ≈ 26,465 cy ≈ 1.9% of a 1 Mt/yr site's annual use (R3 §2.7, §6). |
| E214 | FACT-V | Cusworth et al. 2024 (Science): airborne survey of 200+ GHGRP landfills; 52% had detectable point sources; emission rates averaged 1.4× GHGRP (R3 §2.7, P). |
| E215 | FACT-V | Licence tiers: Carbon Mapper non-commercial (T4); OSM and Microsoft footprints ODbL (T4; MS repo archived 2026-10-08); state records mostly no licence (T3); federal works T1; Canadian OGL T2 (R3 header, §2.7). |
| E216 | FACT-V | FMCSA Company Census: 129,376 active entities with `crgo_garbage`; fleet size by legal entity (self-reported) (R3 §2.8). |
| E217 | FACT-V | Economic Census 2022: NAICS 562 receipts $138.42B; 562111 $65.76B; 562212 $12.27B; NAPCS landfilling services $11.11B; no landfill PPI exists; collection PPI `PCU562111562111` (R3 §2.8). |
| E218 | FACT-V | EPA RIMOM lists 421 MRFs (no throughput); EFOM v3.1 compost/AD layers; AD survey (2022–2023) is final (R3 §2.5). |
| E219 | FACT-V | EMTS: D3 RINs 1.145B in 2026 through October (2025: 1.292B); landfill vs digester not split in CSVs (R3 §2.6). |
| E220 | FACT-V | Scrap and paper indices: BLS PPI `WPU1012` iron/steel scrap, `WPU1023` nonferrous, `WPU102301` copper base, `WPU102302` aluminum base, `WPU0912` recyclable paper, `WPU091203` corrugated; proprietary SMP/Fastmarkets/Davis are T4 (R3 §2.12). |
| E221 | FACT-V | Diesel EIA weekly $5.695/gal (week of 2026-11-23); CES waste employment 533.8k (Oct 2026) (R3 §2.8). |
| E222 | FACT-V | Not public: routes/stops/lifts; per-account prices; actual (vs posted) tip fees; internal transfer prices; per-site cell schedules and FA instruments (except some state files); scale-house transactions; MRF throughput/residue (R3 §7). |

**Part F — FrankenSim/matdb (cross-ref Part C) and Part G — FA (cross-ref Part C)**

Rows E047–E057 (FrankenSim) and E043–E046 (FA) carry the load. Additional:

| ID | Tag | Statement |
|---|---|---|
| E301 | FACT-S | Regulatory defaults are not measured properties: CAA LandGEM L0 = 170 m³/Mg, k = 0.05/yr; inventory L0 = 100, k = 0.04 (arid 0.02); GHGRP oxidation 0.10 (R1 §4.1; values FACT[U]). |
| E302 | FACT-S | MSW component shares (EPA 2018, FACT[U]): paper 23.1%, food 21.6%, plastics 12.2%, yard 12.1%, metals 8.8%, rubber/leather/textiles 8.9%, wood 6.2%, glass 4.2% (R1 §4.2). |
| E303 | FACT-S | Eddy-current index σ/ρ (Estimated): Al ≈ 13 > Cu ≈ 6.6 > brass ≈ 1.8 > stainless ≈ 0.2 MS·m⁻¹ per g·cm⁻³; cold-worked 304 weakly magnetic (R1 §4.2, §4.5). |
| E401 | FACT-S | KAT-W1 depletion with denied expansion: $200M / 25 M cy = $8.00/cy; after denial rate 3376/397 ≈ $8.5038/cy prospectively (R2 §3.5). |
| E402 | FACT-S | KAT-W2 ARO: same facts, US GAAP layered CARFR $2,006,798.26 vs IFRS whole-provision at 4% $2,431,897.62 (+21%) (R2 §3.5). |
| E403 | FACT-S | KAT-W3 internalization invariance: consolidated revenue $270,000 and cash unchanged when internal rate moves from $65 to $75/t (R2 §3.5). |

**Part H — Transparent derivations (lead; illustrative)**

| ID | Tag | Statement |
|---|---|---|
| E501 | DERIV | Unit identities: 1 short ton = 0.90718474 t; 1 yd³ = 0.764554858 m³; 1,200 lb/yd³ = 0.60 st/yd³ = 711.9 kg/m³ (R1 §4.5 oracle). A density is a measurement at a stated state (loose, cart, compacted in truck, baled, in place with cover), never a conversion constant (R2 §3.1). |
| E502 | DERIV | Airspace balance per period: Δ(used airspace) = waste volume in place + cover volume − settlement gain; tons ↔ cy only through a measured in-place density and a measured cover ratio. |
| E503 | DERIV | First-order decay: methane generation from mass M placed at t0 is Q(t) = k·L0·M·e^{−k(t−t0)}; cumulative ∫ = L0·M (R1 §4.5). |
| E504 | DERIV | Truck payload binds by the tighter of legal weight and body volume × in-truck density: tons per load = min(W_legal − tare, V_body × ρ_truck). For a 25 yd³ body at 1,000 lb/yd³ in-truck, volume binds at 12.5 st only if legal payload > 12.5 st (inputs illustrative). |

**Part J — Evidence added during the run (passes B1–B4, P01–P02; tags as above)**

| ID | Tag | Statement |
|---|---|---|
| E601 | DERIV | P01 Fermi model: `.mor/run-20261130T2200Z/repro/P01-FQ-value-levers/` (`fermi_levers.py`, seed 20261130, 20,000 draws; `lever_table.csv`, `rank_robustness.csv`, `airspace_pv.csv`, `e124_signflip.csv`, `derived_anchors.txt`). Inputs largely illustrative (H). |
| E602 | FACT-V | EPA LMOP overview deck (2022-05), slide 4: "1 million tons of MSW generates LFG that could be used to produce ~0.78 MW … ~432,000 cubic feet per day of LFG … 433,700 GGE per year of CNG" (P01 W3, accessed 2026-11-30, sha256 recorded in P01 raw). |
| E603 | FACT-V | EPA cellulosic waiver credit prices: 2022 $2.31; 2024 $1.61; 2025 $1.91 (epa.gov/node/97225, P01 W8, accessed 2026-11-30). |
| E604 | FACT-V | 91 FR (2026-04-01, doc 2026-06275): 2025 cellulosic volume reduced from 1.38B to 1.21B RINs; for 2026–27 "CWCs would not be available … absent a future action" (P01 W6). |
| E605 | FACT-R | EREF national average MSW tip fee 2024 $62.28/t; 2023 $56.80 unweighted, $57.63 weighted; private sites ~34% above public (trade press citing EREF; T4, secondary; P01 W9). |
| E606 | FACT-V | P02 reproduction: `.mor/run-20261130T2200Z/repro/P02-SB-landfill-identification/` (scripts 01–07, `tx_joined.csv`, `ca_joined.csv`, `summary.json`, `diagnostics.txt`, `coverage_owner.txt`, download manifest with SHA-256). |
| E607 | FACT-V | TCEQ AS-187/25 (FY2024 = 2023-09-01..2024-08-31): 206 landfill rows; totals reconcile with Table 5 (41,321,490 vs 41,321,494 t disposed; 2,126.07M remaining tons); Rem Tons = Rem Yds × site Rate (lb/cy)/2000 for 193/206 rows (P02). |
| E608 | FACT-V | CalRecycle SWIS `SiteActivityExports?format=3` (UTF-16LE, 3,217 activity rows, 54 columns) plus Sites/Operators/Owners exports (P02, B4). |
| E609 | FACT-V | GHGRP `hh_hist_yr_waste_qty` holds only years before each facility's first reporting year; 2010–2023 disposal exists only in `hh_ann_waste_disposal_qty`; both repeat the facility-year total on every method row (344 / 29 duplicate keys). 2010–2023 is a median 38% of cumulative disposal (P02 C01; B4 §1.0 consistent). |
| E610 | FACT-V | eCFR (2026-11-01 versioner, accessed 2026-11-30): 40 CFR 258.21 six inches earthen daily cover (alternatives need State approval); 258.40 composite liner, "< 30-cm depth of leachate over the liner"; 60.764 Tier 1 k = 0.05/yr, L0 = 170 m³/Mg, C_NMOC 4,000 ppmv, k = 0.02 where precipitation < 25 in/yr; Part 98 HH tables HH-3 (collection efficiency by cover class) and HH-4 (oxidation 0.0/0.10/0.35/0.25 from RY2013) (B1 W1–W4). |
| E611 | FACT-R | BLS CFOI via trade press: refuse and recyclable material collectors 2024 fatal injury rate 37.4/100k FTE (36 deaths, rank 5); 2023 41.4 (rank 4); 2022 22.6 (rank 7). Primary BLS page returned 404 (B2 W1, W3). |
| E612 | FACT-V | 49 CFR 395.1(e)(1) short-haul exception: 150 air-mile radius, release within 14 consecutive hours, ≥ 10 h off between shifts (B2 W6, law.cornell.edu). |
| E613 | FACT-V | 2023 Merger Guidelines: HHI > 1,800 highly concentrated; Δ > 100 significant; share > 30% with Δ > 100 presumed harmful (B3 W1, justice.gov). |
| E614 | FACT-V | B4 California bench (n = 21, FRS-joined, SWIS remaining dated ≥ 2019): implied t/cy p10 0.33, p50 0.78, p90 1.07; GHGRP-alone robust pair ordering 39% at C ±25%; intersection of GHGRP and state sets 70% robust with 3/17 empty (contradictions). Files under `$TMPDIR/fwaste_brenner/B4/` (scratch, not durable). |
| E615 | FACT-R | Fee class actions (trade/legal press): settled Waste Industries ($4.9M, 2017), Advanced Disposal ($3M, 2019), WCA (2017); Republic suits are allegations (B2 W4). |
| E616 | FACT-V | AFDC Alternative Fuel Price Report (Jul 2026, search summary): CNG $1.36/DGE below diesel; Jan 2026 $0.14 below (B2 W7; secondary summary). |

## Pivotal Unknowns

| ID | Unknown | Why it could change the answer |
|---|---|---|
| PU-1 | Which value levers dominate long-run value per ton and per asset, by clock, and which are honestly measurable in a sealed gym vs a read-only shadow? | Sets wedge, north-star metrics and gym scoring weights. |
| PU-2 | What can free public data identify per landfill (remaining airspace, annual tons, WIP, owner, gas, tip fee) and with what error, especially if GHGRP HH ends? | Sets the twin's claim ceiling and what the gym must vary. |
| PU-3 | What is the right durable unit of waste state (mass, volume, composition, moisture, energy) and of airspace state, and what physics fidelity is decision-relevant? | Sets the core types and the FrankenSim/matdb expansion. |
| PU-4 | What modelling fidelity for collection, fleet, transfer, MRF and scrap is needed for decisions to flip correctly (marginal vs average cost; weight vs volume; disposal trips; queues)? | Sets the simulator's kernel and its compute budget. |
| PU-5 | How should airspace scarcity, tipping-fee pricing power, internalization, municipal contracts and commodity risk be represented without competitor data and without pricing illegal conduct? | Sets markets, money and the competition wall. |
| PU-6 | What gym, agency and surface design makes waste policies scoreable without rewarding liquidation, airspace burn, deferred maintenance or refusal-as-safety? | Sets the gym's terminal marks, exploits and baselines. |
| PU-7 | Which wedge closes the most seams earliest, and what is the pre-mortem? | Sets M0/M1. |
| PU-8 | Scope: include Subtitle C hazardous (Clean Harbors), medical, E&P, WTE — now, later or never? | Affects users E002 and the data/obligation model. |
| PU-9 | Posture toward FrankenSim and FA given E043, E047, E049: lift/data/worker vs link; co-consumer of sitework FS items? | Affects build graph and upstream asks. |
