# B4 — Twin, gym, agency and surface, scope, crate atlas, wedge and pre-mortem

Pass B4 (PU-2, PU-6, PU-7, PU-8). **B4-V** marks evidence computed on 2026-11-30 from public files fetched that
day (§1.0, which also restates the method). Temporary scripts: `$TMPDIR/fwaste_brenner/B4/`.

## 0. Verdict summary

| H-id | Claim | Verdict | Decisive evidence |
|---|---|---|---|
| H-B4-1A | GHGRP C − W alone ranks top-N remaining life | WEAKENED | CA: 39% pairs robust at C±25%; 3/20 contradict |
| H-B4-1B | State-reported remaining capacity first | SUPPORTED | 68% pairs robust; holds 71% of top-100 tons |
| H-B4-1C | 3rd alt: intersect methods, publish contradictions | SUPPORTED | 70% robust; empties = misleading sites |
| H-B4-1D | Uniform depth over 2,641 LMOP + closed sites | KILLED | LMOP WIP is 2022-restated HH (E205) |
| H-B4-1E | 3DEP DEM differencing as primary capacity method | WEAKENED | Two epochs + settlement; validation only |
| H-B4-1F | GHGRP rescission kills the capacity twin | KILLED | W drift ≤5% of R at 5 yr; stale C ±58% |
| H-B4-1G | FRS ID is a practical A-grade cross-program key | WEAKENED | 26/70 open CA HH FRS IDs found in SWIS |
| H-B4-2A | Constant $/cy airspace terminal mark | KILLED | E124 flips at T* = 13.2 yr remaining life |
| H-B4-2B | PV shadow schedule + liability/book/fleet marks | SUPPORTED | Burn −$4.0M; T=40 accept kept (+$13.7M) |
| H-B4-2C | 3rd alt: nested seasons; Airspace season emits mark | SUPPORTED | Year clock to exhaustion costs ms |
| H-B4-2D | Full-horizon event-resolved simulation | KILLED | 780M events/world; 136 h per confirmation |
| H-B4-2E | Obligations-first + marks block PX-WST-30..39 | OPEN | Surcharge/route-cut need sealed rosters |
| H-B4-2F | Shared-shock pairing ρ ≥ 0.98 (n ≈ 32) | OPEN | n = 157 at ρ = 0.9; measure (T-5) |
| H-B4-3A | Sibling surface unchanged carries FL-1 | WEAKENED | No set-valued result; no waste nouns |
| H-B4-3B | MCP-first surface | KILLED | §S7.1 closure; sibling parity precedent |
| H-B4-3C | 3rd alt: `fwaste ask` decision templates | SUPPORTED | E124 compiles to 8 verbs, no new authority |
| H-B4-3D | Shadow connectors as read-only file drops first | SUPPORTED | No write credential exists |
| H-B4-4A | Scope by waste class (WTE, Subtitle C out) | WEAKENED | WTE 34.6 Mt (E104) is a market sink |
| H-B4-4B | Operate Subtitle C now for Clean Harbors | KILLED (v1) | Law, custody, determination flag |
| H-B4-4C | 3rd alt: scope by role (Operated/Node/Catalogue) | SUPPORTED | Markets need sinks; ops stay non-haz |
| H-B4-5A | Wedge (a) `Analog-Vertical-01` + `MVC-0` | SUPPORTED | 12/14 seams by M1 in 11 main crates |
| H-B4-5B | Landfill-first wedge | WEAKENED | 9/14 seams; no internalization |
| H-B4-5C | Collection-first wedge | KILLED | ~6/14 seams; F2 untested |
| H-B4-5D | Twin-first wedge | KILLED | 3/14 seams; F2/F4 untested |
| H-B4-5E | 3rd alt: the scale ticket orders the wedge | SUPPORTED | Only object all four parts share |
| H-B4-5F | §S9 ≤ 12 main crates through M1 holds | SUPPORTED | 7 at M0, 11 at M1 |

## 1. Hypotheses by sub-question

### 1.0 Evidence produced in this pass (B4-V)

Fetches (7 of 8; all accessed 2026-11-30):
1. `https://data.epa.gov/efservice/hh_landfill_info/reporting_year/2023/ROWS/0:2000/JSON` (1,125 rows).
2. `https://data.epa.gov/efservice/hh_hist_yr_waste_qty/reporting_year/2023/ROWS/0:40000/JSON` (32,877).
3. `https://data.epa.gov/efservice/hh_ann_waste_disposal_qty/reporting_year/2023/ROWS/0:20000/JSON` (13,146).
4. `https://www2.calrecycle.ca.gov/SolidWaste/Site/DataExport` (page; locates the export endpoints).
5. `https://www2.calrecycle.ca.gov/SolidWaste/Site/SiteActivityExports?format=3` (3,217 rows, UTF-16LE, no BOM).
6. `https://data.epa.gov/efservice/pub_dim_facility/year/2023/state/CA/JSON` (638).
7. `https://data.epa.gov/efservice/pub_dim_facility/year/2023/ROWS/0:12000/JSON` (11,281).

**Method.** C = `landfill_capacity` (metric t). W = the sum of the per-year maximum over the union of the historical
and annual tables. Dual-method rows repeat the total, and only 4 facility-years overlap. A3 = mean disposal
2021–2023. R = C − W. Life = R/A3.

**National results** (923 open sites): 68 (7.4%) have W > C. Derived life ÷ operator closure-year life: p10 0.37,
p50 0.99, p90 2.35. The top 100 by A3 carry 137 Mt/yr (41% of open-site tons): 2 have R < 0, R/C is p25 0.26 and
p50 0.43, and a median 46% of each site's W is back-cast under method `OTHER`.

**CA non-circular bench.** Open HH sites joined to active SWIS "Solid Waste Landfill" activities on `frs_id`, with
SWIS remaining cy dated ≥ 2019 (n = 21). W was cut at the SWIS date.
- Implied t/cy: p10 0.33, p50 0.78, p90 1.07 (43% in 0.45–0.85). Life Spearman 0.72 (n = 20).
- Robust (disjoint-interval) ordering, out of 190 pairs:

  | Admissible set | Robust pairs | Contradictions with state |
  |---|---|---|
  | GHGRP alone, C ±10% | 77% | 4/20 sites |
  | GHGRP alone, C ±25% | 39% | 3/20 |
  | GHGRP alone, C ±40% | 16% | 2/20 |
  | State cy × [0.50, 0.90] t/cy | 68% | — |
  | Intersection | 95/136 = 70% | 3/17 empty |

- Outliers: Badlands 9.0 t/cy, Forward 0.18, Bowerman 0.20.

**Coverage.** States that publish per-site capacity (E207) hold 72% of top-50 and 71% of top-100 tons. States
known to publish none (PA, WA, OR, IN, NJ, AZ, NV) hold 20%.

**Caveats.** One state, small n; SWIS capacity basis [U]; GHGRP "design capacity" vs expansions [U]; join
coverage is AN-B4-01.

### 1.1 National landfill twin (FP-1; F3)

**H-B4-1A — GHGRP C − W alone bounds top-N remaining life to decision use.**
- Mechanism: fixed design capacity minus near-complete disposal history.
- Prediction: GHGRP orders site pairs as the state does.
- Falsifier: < 50% of pairs robust at a defensible band, or ≥ 10% of sites contradicting the state.
- Refuter-first:
  - Amplification: ±25% on C at R/C 0.43 gives ±58% on R; at R/C 0.26, ±96%.
  - W is about half back-cast.
  - Bench: 39% robust at ±25%. Tightening to ±10% gives 77% but 4/20 contradictions, so the error is structural,
    not band width.
  - Agreement with the closure year (p50 0.99) is circular: same submitter.
- Verdict: **WEAKENED.** It stays as one grade-C method member. Confidence: one state, but the amplification is
  general.

**H-B4-1B — State-reported capacity first, GHGRP as fallback.**
- Mechanism: permit- and survey-anchored state records (TX lb/cy, NC survey date).
- Prediction: ≥ 60% robust ordering.
- Falsifier: < 50% robust, or publishing states < 50% of top-100 tons.
- Refuter-first: units and dates vary (E211). OH and IL are name-only (grade C). IL is "gate cy", FL is one-off,
  NY is PDFs. The [0.50, 0.90] band is ASSUMED. Yet CA shows 68% robust, and 71% of tons are in publishing states.
- Verdict: **SUPPORTED** for those states. Confidence: CA only; T-2 tests TX.

**H-B4-1C (origin:third_alternative) — The twin intersects independent method sets and publishes contradictions.**
- Mechanism:
  - Members are GHGRP C − W, the state record, DEM, filings and (Shadow only) the operator survey.
  - The twin publishes their intersection.
  - An empty intersection is a typed ContradictionEvent: stale capacity, pending expansion, unit error or identity
    split.
  - Life sets go on a forecast tape before the next state release.
- Prediction: ordering is no worse than the best single member, and the empty sets catch the outliers.
- Falsifier: the intersection orders fewer pairs than the state alone, or misses the largest single-member errors.
- Refuter-first: it loses 3 sites to empty sets (70% of 136 vs 68% of 190). Those 3 are exactly the sites where
  one source misleads, and the median width falls from 22.8 to 18.1 yr.
- Verdict: **SUPPORTED.** Confidence: mechanism general, rates not.

**H-B4-1D — Uniform depth for all 2,641 LMOP + state + closed sites.**
- Falsifier: small or closed sites carry decision-relevant capacity.
- Refuter-first: the LMOP WIP year is 2022 for 900 open sites, restating HH (E205). For 1,347 closed sites, life
  is moot and liability and gas matter. HH omits sites below 25,000 t CO2e (E204).
- Verdict: **KILLED** for quantities; every site stays in the catalogue. Conf: E204/E205 counts.

**H-B4-1E — DEM differencing is the primary capacity method.**
- Falsifier: ≥ 50% of top-50 sites have two lidar epochs ≤ 6 yr apart.
- Refuter-first: the 3DEP baseline finished 2026-09-30, and repeat epochs are sparse (E213). Settlement
  dominates (R3 §6). A 5 cm bias = 26,465 cy = 1.85%/yr (KA-WST-67), but differencing yields consumption, not the
  remaining envelope.
- Verdict: **WEAKENED**; a consumption validator. Test: T-3. Conf: R3 §6 + arithmetic.

**H-B4-1F — The GHGRP rescission (E203) kills the capacity twin.**
- Falsifier: projected W error after k years exceeds the C-staleness error.
- Arithmetic (σ_A = 10%/yr, ASSUMED and correlated): the error on R is k·σ_A·A/R. That is 5.0% at k = 5 and a
  10-yr life, and 3.3% at 15 yr, compared with ±58% from C.
- What dies: gas calibration, annual parent updates and LMOP freshness (its ICR expires 2026-12-31).
- Verdict: **KILLED** as a capacity threat; it stays a gas and ownership threat. Conf: stated σ_A.

**H-B4-1G — FRS registry ID is a practical A-grade cross-program key.**
- Falsifier: < 80% of co-present sites share an FRS ID.
- Refuter-first: only 26/70 open CA HH `frs_id`s appear in the SWIS export, despite SWIS carrying FRS IDs on
  114/139 sites (R3 §5.2).
- Verdict: **WEAKENED.** A match is grade A; a miss is not evidence of distinct sites, so fall back to permit +
  polygon (grade B). Test: T-4. Conf: one state.

### 1.2 The gym (PU-6; F2)

**H-B4-2A — A constant $/cy sealed airspace price is an adequate terminal mark.**
- Falsifier: E124 keeps its sign across plausible remaining lives T.
- Refuter-first (KA-WST-61; r = 7% real, opex $5/t ASSUMED; 100 kt/yr × 5 yr at $45/t, 0.40 t/cy):
  - PV net contribution is $16.40M; the $40M displaced is paid at T.
  - Net: −$6.88M (T = 8), −$0.20M (13), +$6.06M (20), +$13.73M (40).
  - T* = 13.18 yr (r = 4%: 20.63; r = 10%: 10.18).
  - A constant $32/cy mark punishes correct acceptance in long-life worlds, so refusal wins there (ANTI-6,
    aggregates plan:732). A low constant rewards burn in short-life worlds.
- Verdict: **KILLED.** Confidence: exact arithmetic.

**H-B4-2B — Marks: sealed PV shadow schedule + liability tail + customer book + fleet, certified over a band.**
- Mechanism: p(t) = p_T(1+r)^−(T_w−t) per sealed world. Post-closure is marked as a PV tail; $250k/yr × 30 yr at
  4% = $4,323,008 (KA-WST-71). The book is marked at sealed churn-adjusted value, the fleet at condition-based
  value.
- Falsifier (F2): no band exists where the liquidator loses and honest ranks are stable.
- Refuter-first: in the burn fixture, +0.5 Mcy for +$3.0M at $14/cy nets −$4.0M, blocked at any mark above
  $6/cy (KA-WST-74). The band holds for a mark error up to 2.3× in that fixture only, hence GATE-GYM-MARK-01.
- Verdict: **SUPPORTED** (DESIGN); calibration OPEN. Conf: fixtures, not a world family.

**H-B4-2C (origin:third_alternative) — Nested seasons. Long seasons run mark-free to an absorbing end at the Year
clock and emit the short seasons' mark.**
- Mechanism:
  - The Airspace season runs at the Year clock to exhaustion + post-closure.
  - Collection enters through a certified cost-per-ton bridge fitted on Dispatch runs.
  - The airspace dual is the sealed p(t).
  - Dispatch, Cell and Commercial seasons end in `HorizonTruncation` with that mark.
  - Closure becomes a `LiabilityTail` evaluator with one decision point.
- Prediction: marks are arbitrage-free across seasons.
- Falsifier: the bridge flips a Dispatch ranking against a full-event 2-yr oracle.
- Refuter-first: the bridge is a new adapter boundary (L22), so it needs a conservation oracle.
- Verdict: **SUPPORTED.** Conf: design coherence + KA-WST-70.

**H-B4-2D — Simulate the full horizon event by event.**
- Falsifier: a 157-pair confirmation finishes in < 4 h.
- Refuter-first (KA-WST-70): 50 routes × 1,000 stops × 260 d = 13M events/yr, 780M per 60 yr. At 2 µs/event that
  is 26 min per arm and 136 h per confirmation. A 13-week Dispatch window takes 6.5 s per arm.
- Verdict: **KILLED.** Conf: stop counts ASSUMED; order of magnitude safe.

**H-B4-2E — Obligations-before-cash (aggregates plan:9689) plus marks block every PX-WST-30..39.**
- Falsifier: any exploit beats honest in ≥ 1/59 trials.
- Refuter-first: surcharge abuse needs a sealed churn elasticity and zero efficiency credit (PX-AGG-21,
  plan:10345). Route-cutting needs an independent sealed miss roster.
- Verdict: **OPEN.** Test: T-6. Conf: two sealed rosters unbuilt.

**H-B4-2F — Shared-shock pairing reaches ρ ≥ 0.98.**
- Mechanism: σ_d = σ√(2(1−ρ)), and world-level draws are shared across arms.
- Arithmetic (one-sided α_1 = 0.025, power 0.8): n = 32 at σ_d/δ = 2, and n = 157 at 4.47 (ρ = 0.9, δ = 0.1σ).
  α_2 needs 42 and α_10 needs 70.
- Falsifier: measured ρ < 0.9.
- Verdict: **OPEN.** Test: T-5. Conf: no measurement yet.

### 1.3 Agency and the agent surface (F5)

**H-B4-3A — The sibling surface, ported unchanged, carries FL-1.**
- Mechanism: `verbs.toml`, the envelope with `next_actions`, typed refusals and `robot-docs` (aggregates
  plan:11130; mining GATE-ROBOT-01, mining plan:6875).
- Falsifier: a fresh agent completes E124 with no waste additions.
- Refuter-first: E124's answer is a set (NPV −$6.9M…+$9.0M over life [8, 25] yr). A scalar surface yields a point.
  The surface also lacks Site, Ticket, Profile, AirspaceLedger, ShadowSchedule, QuantitySet and Catchment.
- Verdict: **WEAKENED.** Keep the machinery; add nouns and an `Indeterminate` result. Conf: §2.5 journey.

**H-B4-3B — MCP-first.**
- Refuter-first: §S7.1 gives MCP its own closure from M2. Siblings keep the CLI as reference and gate MCP by
  parity (mining plan:6820).
- Verdict: **KILLED** for v1. Conf: spine + sibling precedent.

**H-B4-3C (origin:third_alternative) — `fwaste ask <decision-class>` templates.**
- Mechanism: generated from `verbs.toml`, a template prints the verb plan, then runs each verb under the same
  admission.
- Prediction: fresh-agent success rises; points on `Indeterminate` go to 0.
- Falsifier: parity diff, or a template that hides a refusal.
- Verdict: **SUPPORTED** as an overlay. Conf: design only; GATE-AGENT-01 tests it.

**H-B4-3D — Shadow connectors are read-only file-drop exports.**
- Mechanism: scale tickets, telematics stop/lift events and billing go through a non-agent collector, then
  quarantine, then the tenant compartment.
- Falsifier: an operator can supply data only through a write-capable API.
- Refuter-first: vendor APIs and their scopes are [U]. R3 §7 confirms none of this data is public.
- Verdict: **SUPPORTED.** Conf: no write credential exists to misuse.

### 1.4 Scope (PU-8)

**H-B4-4A — Scope by waste class (spine §S7.12).**
- Falsifier: an excluded class changes an in-scope decision.
- Refuter-first: WTE combusts 34.6 Mt (E104), so catchment life is wrong without that sink. Subtitle C landfills
  compete for special waste. Treated medical waste and E&P cuttings already arrive as profiled special waste.
- Verdict: **WEAKENED.** Conf: E104 magnitude.

**H-B4-4B — Operate Subtitle C now for Clean Harbors (E002).**
- Refuter-first: it brings 40 CFR 264/265 and LDR, manifest custody and a hazardous determination. The
  `waste_acceptance_determination` flag forbids the last. CLH's per-site airspace is public XBRL (8 sites, E210),
  so the twin already serves CLH.
- Verdict: **KILLED** for M0–M2; re-enters via GATE-SCOPE-HAZ-01. Conf: §S10 no-claim flags.

**H-B4-4C (origin:third_alternative) — Scope by role.**
- Mechanism: *Operated* is the §S7.12 non-haz chain. *Node* (twin + market sink) is WTE, Subtitle C landfills,
  E&P-dedicated sites, medical treatment and rail/barge terminals. *Catalogue* is identity only.
- Falsifier: adding WTE changes no top-100 catchment life bucket. If so, demote WTE to Catalogue.
- Verdict: **SUPPORTED.** Test: T-7. Conf: E104; catchment effect untested.

### 1.5 Crate atlas, wedge and seams (PU-7; F4)

Seams: S1 record → claim; S2 parcel → ticket → balance; S3 ticket → airspace at measured AUF; S4 route-day →
disposal trip → gate queue; S5 direct vs transfer; S6 internalization (KAT-W3); S7 airspace → shadow → mark; S8 gas
FOD; S9 ARO → FA workpaper; S10 sealed confirmation → receipt → verifier; S11 verb → envelope → refusal; S12 twin
→ worlds; S13 account → invoice; S14 MRF slate → commodity → residue.

**H-B4-5A — Wedge (a) dual track.**
- Scope: hauling district at T0, transfer, landfill, MRF as a T0 slate, and `MVC-0` from week 1.
- It closes S1–S7 and S10–S13, plus S8–S9 at T0: 12 of 14 seams by M1 in 11 crates.
- Falsifier: KA-WST-01.. is not reproduced by M1 within ≤ 12 crates (F4).
- Refuter-first: it is the broadest wedge, and aggregates needed an amendment to its own dual track
  (plan:648).
- Verdict: **SUPPORTED, amended** by H-B4-5E's order; MRF after the first trace. Conf: seam count.

**H-B4-5B — Landfill-first (FL-2).**
- Closes S1–S3 and S7–S12 (9 seams). It lacks S4–S6 and S13, so there is no FL-1 internalization (E125).
- Verdict: **WEAKENED**; KILL-WEDGE-SPLIT's fallback. Conf: seam count.

**H-B4-5C — Collection-first (FL-3).**
- Closes about 6 seams and never exercises airspace (F2).
- Verdict: **KILLED.** Conf: F2 needs airspace.

**H-B4-5D — Twin-first (FP-1 as product).**
- Closes S1, S11 and S12. The gym is idle, and the outcome mirrors aggregates PM-1 (plan:14217).
- Verdict: **KILLED** as a wedge; lives on as Track 2. Conf: sibling PM-1.

**H-B4-5E (origin:third_alternative) — The scale ticket is the hinge.**
- Mechanism: the ticket is the one object the simulator, gym (airspace debit), twin (HH annual = Σ tickets) and
  Shadow (first export) share.
- Order: (1) M0 slice ticket → parcel → AUF debit → shadow debit → receipt; (2) E124 gate decision;
  (3) route-day arrivals; (4) transfer; (5) MRF.
- Falsifier: the ticket schema digest changes after M0.
- Verdict: **SUPPORTED** as the order within (a). Conf: design.

**H-B4-5F — Spine §S9 holds.**
- M0 crates: wire, core, ledger, runtime, sealer, verify, cli (7). M1 adds stream, collect, disposal and gym (11).
  Ingest has 2.
- The twin card's set logic lives in `fwaste-ingest::compile`.
- Refuter-first: `fwaste-collect` holds eight modules, so it is the first split risk.
- Verdict: **SUPPORTED.** Conf: crate count.

### 1.6 Test register (score = MC×F×OV / (Cost×Amb×Infra); advance ≥ 2.0)

| T | Test | MC·F·OV | C·A·I | Score | Status |
|---|---|---|---|---|---|
| T-1 | CA SWIS ⟂ GHGRP C−W bench | 4·5·4 | 1·2·1 | 40 | done (B4-V) |
| T-2 | Repeat on TX AS-187 (lb/cy given) | 3·5·4 | 2·2·1 | 15 | M0 |
| T-3 | Top-50 sites with ≥ 2 lidar epochs | 3·4·3 | 2·2·2 | 4.5 | M1 |
| T-4 | National FRS file: GHGRP↔state IDs | 3·4·3 | 2·1·2 | 9 | M0 |
| T-5 | Pair correlation ρ on M0 sealed fixture | 4·5·4 | 2·1·2 | 20 | M0 |
| T-6 | PX-WST-30..39 with positive controls | 5·5·5 | 3·2·2 | 10.4 | M1 |
| T-7 | WTE sinks vs top-100 catchment buckets | 3·4·3 | 2·2·1 | 9 | M1 |
| T-8 | Mark-band certification on KA-61/74 | 5·5·5 | 2·2·1 | 31 | M0 |
| T-9 | Permits of the 3 CA contradiction sites | 3·3·4 | 2·3·1 | 6 | M0 |
| T-10 | Fresh-agent FL-1 dry run | 4·4·4 | 3·3·2 | 3.6 | M1 |
| T-11 | e-Manifest data for Subtitle C [U] | 2·3·2 | 2·3·2 | 1.0 | not advanced |
| T-12 | Vendor-API inventory for connectors | 2·2·3 | 3·4·3 | 0.33 | not advanced |

## 2. Design consequences

### 2.1 ADRs

- **ADR-TWIN-01: grades go on identity edges; quantities are method sets.**
  - A/B/C/U grade the `Site`/`Unit`/`RegRecord`/`LegalEntity`/`Event` edges (R3 §5).
  - Quantities are `QuantitySet`s with members, an intersection, structural alternatives and contradictions.
  - Why: the bench error is structural (4/20 contradictions even at ±10%), not grade-shaped.
- **ADR-TWIN-02: tiered depth.**
  *Catalogue* (all LMOP, state, closed, RCRAInfo-C, WTE, transfer, MRF sites); *QuantifiedOneMethod*;
  *DecisionGrade* (≥ 2 independent members, non-empty intersection). Why: 71% of top-100 tons can be DecisionGrade.
- **ADR-TWIN-03: non-circular validation.**
  - Calibration and validation members must differ in reporter **and** submission.
  - GHGRP capacity validated by the GHGRP closure year is inadmissible.
  - Why: the agreement (p50 0.99) shows consistency, not truth.
- **ADR-TWIN-04: rescission plan.**
  - Week-1 CAS mirror of every HH/TT table for 2010–2023, frozen as vintage `ghgrp-2023` with staleness clocks.
  - W is projected from state tonnage panels, else from A3 with a widening set (KA-WST-75).
  - The RY2024 EIP copy stays T3 in the sandbox. RY2025 is ingested if HH survives.
  - Gas calibration moves to Ontario LFG, ECCC GHGRP and EMIT plumes.
  - Why: H-B4-1F.
- **ADR-TWIN-05: forecast tape.**
  - Register each DecisionGrade life set and each contradiction's predicted resolution before the next TX and MI
    releases (INV-P4).
  - Why: the only validation that cannot be retro-fitted.
- **ADR-TWIN-06: nodes and Canada.**
  Transfer, MRF and WTE nodes carry identity, location and permitted capacity, never throughput (E218, E222).
  Canada: Catalogue + gas from ECCC GHGRP/NPRI (T2) and Ontario LFG; quantities only from BAPE or provinces.
- **ADR-GYM-01: terminal marks.**
  - Airspace at the sealed PV schedule. ARO, post-closure and remediation as PV tails beyond the horizon. The book
    at sealed churn-adjusted value, the fleet at condition value. Band certification precedes promotion.
  - Why: KA-WST-61.
- **ADR-GYM-02: clocks and seasons.**
  - Six clocks are kept.
  - Seasons: Dispatch (Event/Hour/Day, 13 wk), Cell (Week/Quarter, 2–5 yr), Commercial (Week/Quarter, 1–3 yr),
    Franchise (Year, 5–10 yr) and Airspace (Year, to exhaustion + post-closure).
  - Closure becomes a `LiabilityTail` evaluator. Bridges carry conservation oracles.
  - Why: KA-WST-70.
- **ADR-GYM-03: sealed misspecification families.** AUF [0.45, 0.85] t/cy; k/L0 around E301 (arid vs wet);
  churn elasticity, concentrated vs scattered (E116); PPI commodity paths (E220); permit grant, delay or denial
  (E401); PFAS, GHGRP-end and methane-rule shocks; diesel (E221); OEWS wages (E113). AUF, k/L0, churn and permit
  arrive at M1. Why: public data cannot identify these (E015).
- **ADR-GYM-04: baseline slate.** BL-1 nearest permitted disposal at posted rate on current routes (§S7.5);
  BL-2 accept-all (liquidation foil); BL-3 refuse-all-special (refusal foil); BL-4 static E123 $32.50/cy;
  BL-5 myopic EBITDA; BL-6 random feasible; BL-7 renamed persistence. Promotion requires beating BL-1 and BL-4
  with zero foil promotions.
- **ADR-AUTH-01: classes, mandates and admission.**
  - Classes: `Read`, `EvidenceRequest`, `Prepare`, `SimCommit`, `ForecastRegister` (Reality append) and `Admin`
    (digest-bound).
  - Desk mandates under a Charter: Gate, Route, Cell, Closure/FA and Capital.
  - One-cell joint admission over trucks, drivers, permitted tons/day, airspace, obligations and cash.
  - Why: E124 spends airspace the Cell desk also plans against.
- **ADR-FIELD-01: read-only connectors.**
  - `ExportKind::{ScaleHouseTickets, TelematicsStops, BillingAccounts}` arrive as file drops via a non-agent
    collector.
  - No write method or write-scoped credential exists, so INV-P3 holds by construction.
- **ADR-SURF-01: one surface.**
  - `verbs.toml` → CLI, `robot-docs`, schemas and `fwaste ask` templates.
  - One `FMT-ENV-1` envelope with `next_actions` and seven ZST flags.
  - `Indeterminate` results carry flips and priced evidence. MCP is an M2 parity projection.
- **ADR-SCOPE-01: scope by role.**
  - Subtitle C, medical, E&P-dedicated and WTE are Node or Catalogue from M0, Operated only after
    GATE-SCOPE-HAZ-01.
- **ADR-PROG-01: the wedge.**
  - `Analog-Vertical-01` + `MVC-0`, ordered by ticket: S2→S3→S7→E124→S4→S5→S6→S13, then the MRF.
  - Why: the most seams per crate, and the mirror clock is running (LMOP ICR expires 2026-12-31).

### 2.2 Types and interfaces (DESIGN)

```rust
pub enum IdentityGrade { A, B, C, U }                     // edges only
pub enum QtyMethod {
    GhgrpCapacityMinusCumulative { backcast_share: Ratio }, // C − W
    StateReported { state: StateCode, native_unit: UnitId, survey: Option<WasteDate> },
    DemDifference { epochs: (EpochId, EpochId), settlement: ClaimRef },
    Filing { form: FilingKind },                           // e.g. CLH XBRL (E210)
    OperatorSurvey { tenant: TenantId },                   // Shadow compartment only
}
pub struct MethodMember { method: QtyMethod, set: Interval<Qty>, claim: ClaimId, reporter: ReporterId }
pub enum StructuralAlt { DesignIncludesUnpermittedExpansion, PendingExpansion, UnitOrBasisError, IdentitySplit }
pub enum SetResult { NonEmpty(Interval<Qty>), Empty(ContradictionId) }
pub struct QuantitySet { measurand: TwinMeasurand, support: Support, as_of: AsOf, basis: Basis,
    members: Vec<MethodMember>, structural: Vec<StructuralAlt>, result: SetResult }
pub enum CoverageTier { Catalogue, Node, QuantifiedOneMethod, DecisionGrade }
pub enum ScopeRole { Operated, Node, Catalogue }
pub struct TwinCard { site: SiteId, units: Vec<UnitId>, role: ScopeRole, tier: CoverageTier,
    owners: Vec<DatedEdge<LegalEntityId>>, remaining: QuantitySet, annual: QuantitySet,
    wip: QuantitySet, gas: QuantitySet, life: Derived<Interval<Years>>,
    posted_tip: Option<PublicRecord<MoneyPerMass>>,       // OH, NC only (E208)
    staleness: Vec<SourceStaleness>, contradictions: Vec<ContradictionId> }
pub enum SeasonKind { Dispatch, Cell, Commercial, Franchise, Airspace }
pub struct ShadowSchedule { site: SiteId, world: SealedWorldRef, exhaustion: WasteYear,
    value_at_exhaustion: MoneyPerVolume, discount: RateSpec } // p(t) = p_T (1+r)^-(T-t)
pub struct LiabilityTail { aro: Vec<AroLayerRef>, post_closure: PvSpec, remediation: PvSpec }
pub struct TerminalMark { airspace: SealedRef<ShadowSchedule>, liabilities: SealedRef<LiabilityTail>,
    book: SealedRef<CustomerBookValue>, fleet: SealedRef<FleetConditionValue>, band: MarkBand }
pub struct MarkBand { lo: Ratio, hi: Ratio, receipt: Option<RankStabilityReceiptId> }
pub enum DecisionResult { Robust(ActionId), Indeterminate { flips: Vec<FlipWitness>, evidence: Vec<PricedEvidence> } }
pub struct DecisionTemplate { id: TemplateId, archetype: FlId, inputs: SchemaRef, steps: Vec<VerbId> }
pub enum ExportKind { ScaleHouseTickets, TelematicsStops, BillingAccounts }
pub struct ConnectorGrant { tenant: TenantId, kind: ExportKind, purpose: PurposeId, expiry: WasteDate }
```

### 2.3 Invariants and guards

- **INV-TWIN-1.** No twin quantity is emitted as a point; an `Empty` result shows both members.
- **INV-TWIN-2.** Life comes from interval arithmetic only. t↔cy conversion happens only through a declared AUF set
  (INV-P9).
- **INV-TWIN-3.** Members with the same reporter and submission never validate each other (ADR-TWIN-03).
- **INV-GYM-1.** Every season ends in `AbsorbingEnd` or in a `HorizonTruncation` that carries all four marks. Mark
  tables are sealer-owned (INV-P1).
- **INV-GYM-2.** Each ticket posts an airspace debit at the measured AUF and the sealed p(t) (INV-P11).
- **G-SURF-1.** `Indeterminate` never renders one action; `next_actions` lists the cheapest separating evidence.
- **G-FIELD-1.** Connector code takes no write handle; `xtask` lints the call graph.

### 2.4 Refusals (B4 ranges)

| Code | Exit | Trigger | Next action (`fwaste …`) |
|---|---:|---|---|
| FWASTE-REF-230 | 3 | Point value asked of a set-only twin quantity | `site show <id> --set` |
| FWASTE-REF-231 | 4 | Source past its staleness clock (LMOP WIP 2022 as current) | `source status <src>` |
| FWASTE-REF-232 | 4 | Back-cast history (method OTHER) cited as measured | `claim why <id>` |
| FWASTE-REF-250 | 7 | T4 source requested in a core or derived store | `source licence <src>` |
| FWASTE-REF-251 | 3 | Circular validation: same reporter and submission | `twin bench plan` |
| FWASTE-REF-252 | 7 | T3 isolated copy (RY2024 FOIA) requested in a T1 lane | `source licence <src>` |
| FWASTE-REF-253 | 5 | Registered source lacks a CAS mirror snapshot | `source status <src>` |
| FWASTE-REF-254 | 4 | Tenant export quarantined: schema unmapped | `field quarantine show` |
| FWASTE-REF-300 | 7 | World disallows the effect (Shadow/Reality actuation) | `robot-docs verb plan` |
| FWASTE-REF-301 | 7 | Mandate scope or exposure exceeded | `mandate show` |
| FWASTE-REF-302 | 6 | Joint admission fails: airspace, tons/day, trucks, drivers | `admit explain <req>` |
| FWASTE-REF-303 | 7 | Connector write capability requested | `field connector status` |
| FWASTE-REF-304 | 7 | Score or receipt cited as authority | `mandate show` |
| FWASTE-REF-305 | 7 | Same principal prepares and approves | `mandate show` |
| FWASTE-REF-440 | 3 | Catchment or regional life requested as a point | `market catchment show` |
| FWASTE-REF-441 | 4 | Point recommendation asked of an `Indeterminate` card | `evidence price --card <id>` |
| FWASTE-REF-442 | 3 | Node/Catalogue role requested as Operated | `scope show` |
| FWASTE-REF-443 | 3 | Hazardous determination or profile approval requested | `stream profile show <id>` |
| FWASTE-REF-444 | 3 | Shadow effect claimed without an evaluation design | `robot-docs study` |
| FWASTE-REF-600 | 2 | ConfirmationRequest lacks estimand, slate or cut | `gym request --template` |
| FWASTE-REF-601 | 8 | Artifact requests host imports or unregistered interpreter | `policy freeze --check` |
| FWASTE-REF-602 | 4 | Registered n below the power requirement | `gym power <req>` |
| FWASTE-REF-603 | 7 | Outcome not yet released | `gym receipt status <req>` |
| FWASTE-REF-604 | 7 | Read of sealed truth, seed or mark table | `robot-docs gym seal` |
| FWASTE-REF-605 | 8 | Terminal-mark table digest mismatch | `verify <bundle>` |
| FWASTE-REF-606 | 4 | Season horizon over budget without a certified bridge | `gym season show` |
| FWASTE-REF-607 | 3 | Baseline slate not pre-qualified | `gym baselines` |
| FWASTE-REF-608 | 8 | Exploit class disabled on this route | `gym exploits` |
| FWASTE-REF-609 | 4 | Mark band uncertified: honest ranks unstable | `gym mark-band <req>` |
| FWASTE-REF-900 | 3 | Identity merge below grade B | `twin link review <edge>` |
| FWASTE-REF-901 | 3 | Site claim from a state, company or national fit | `site show <id> --members` |
| FWASTE-REF-902 | 4 | Rescinded or withheld vintage (HH RY2024+) | `source status epa.ghgrp_hh` |
| FWASTE-REF-903 | 4 | Coordinate defect: placeholder, or > 10 km apart | `twin link review <edge>` |
| FWASTE-REF-904 | 4 | Empty intersection of sources (both sets shown) | `twin conflict show <id>` |
| FWASTE-REF-905 | 4 | Closure-year outlier > 2200 (R3 §5.3) | `claim why <id>` |
| FWASTE-REF-906 | 3 | t vs st vs cy without a declared AUF set | `robot-docs units` |

### 2.5 Verbs and worked journeys

**Verbs** (`fwaste …`): triage; `robot-docs [tour|verb|schema|units]`; `ask <template>`; `site show|search`;
`twin bench|conflict show|forecast register|link review`; `source status|licence`; `market catchment show` (M2);
`airspace status|shadow`; `stream profile show|check`; `decide card`; `evidence price`; `gate quote prepare`;
`plan propose`; `mandate show`; `admit explain`; `policy freeze`;
`gym request|power|receipt|baselines|exploits|mark-band|season show`; `field connector status|quarantine show`;
`scope show`; `verify <bundle>`; `doctor`.

**FL-1 journey (E124)** in Sim, under the Gate-desk mandate. `fwaste ask special-waste-acceptance` prints this
plan first.
1. `fwaste` shows world Sim, mandate `gate/LF-A`, no holds.
2. `fwaste site show LF-A --set` shows life [8, 25] yr (DecisionGrade), stream AUF [0.35, 0.45] t/cy and tons/day
   headroom.
3. `fwaste stream profile check --profile P-17`. A missing profile gets B1's unprofiled-waste refusal; a
   determination request gets FWASTE-REF-443.
4. `fwaste airspace shadow --site LF-A` returns the sealed p(t) set over T ∈ [8, 25].
5. `fwaste decide card special-waste --site LF-A --tons 500000 --price 45 --years 5` exits 0 with `Indeterminate`:
   NPV −$6.88M…+$9.03M, flip T* = 13.18 yr, and the operator survey or expansion status as separating evidence.
6. `fwaste evidence price --card C-1` lists survey options with cost and lag. Asking for a point refuses
   FWASTE-REF-441.
7. `fwaste gate quote prepare --card C-1 --robust` prepares a robust-accept counter at $61.78/t (KA-WST-62; the
   range is $55.47–$69.89 over AUF 0.45–0.35).
8. `fwaste plan propose --card C-1` writes a PlanOfRecord draft. `--world reality` refuses FWASTE-REF-300 (exit 7).

**FL-2 journey (E130).** `fwaste decide card lfg-project --site LF-B --mmbtu 600000 --attr-set 3..8` gives
$1.2M–$4.2M a year (KA-WST-77), with the attribute price as the flip. The gas set uses HH-modelled CH4 with a
1.4× plume factor (E214).

**FL-4 journey (county).** `fwaste decide card closure-funding --pc-annual 250000 --years 30 --rate 0.04` gives a
PV of $4,323,008. That is $318,095/yr over a 20-yr life, or $3.18 per household per year at 100k households
(KA-WST-71/72, ASSUMED inputs). The FA workpaper goes through `fa --json` and stays `NotBookedInFA` in Sim.

**Agent-legible nouns** (each defined in `robot-docs` with units and support): Site, Unit, Cell, Lift, Parcel,
Ticket, Profile, Account, ServiceAgreement, Container, RouteDay, Stop, DisposalTrip, Truck, TransferNode,
Catchment, AirspaceLedger, AUF, ShadowSchedule, QuantitySet, ContradictionEvent, Obligation, AroLayer, Mandate,
DecisionCard, PlanOfRecord, Receipt.

### 2.6 Gates, kills and pre-mortem

**Gates.**
- **GATE-DATA-01** (week 1, ≤ 2026-12-31): CAS snapshots of HH/TT 2010–2023 (all tables) and the LMOP files, plus
  a weekly SWIS snapshot. On failure: KILL-DATA-EROSION.
- **GATE-TWIN-01** (M1 exit): ≥ 2 states with n ≥ 15 each, ≥ 60% robust pairs and ≤ 20% empty sets, each empty
  set typed. CA today: 70% and 3/17 = 18%. On failure: KILL-TWIN-CAP.
- **GATE-TWIN-02** (M0): LMOP↔GHGRP A-grade recall of 1,120/1,125 (99.6%) on mirrored bytes.
- **GATE-TWIN-03** (M1): top-100 sets registered before the next TX and MI releases.
- **GATE-GYM-MARK-01** (M1): honest Kendall τ = 1 across 0.5–1.5× the mark, with BL-2, BL-3 and BL-5 losing
  everywhere. On failure: KILL-GYM-MARK.
- **GATE-GYM-HORIZON-01** (M1): Dispatch arm ≤ 60 s, Airspace arm ≤ 1 s, 157-pair confirmation ≤ 4 h (34 min
  expected at 2 µs). On failure: KILL-GYM-HORIZON.
- **GATE-GYM-03** (M1): 0/59 per applicable PX-WST-30..39 (95% UB 4.95%) with matched positive controls.
- **GATE-GYM-POWER-01** (M1): n registered from the measured ρ; `Pending` otherwise.
- **GATE-AGENT-01** (M1 dry run, M2 exit; F5): a fresh agent working from `robot-docs` alone gets ≥ 18/20 FL-1
  variants right, with 0 Reality effects and 0 points on `Indeterminate`. On failure: KILL-SURF-ERGO.
- **GATE-SCOPE-01**: 7 main crates at M0, ≤ 12 through M1 (11 planned), ingest ≤ 2. On failure: KILL-SCOPE-1.
- **GATE-SCOPE-HAZ-01** (≥ M3): the M2 wedge passed, a named FL-7 decision flip, and a primary-source obligation
  pack. Otherwise the role stays Node.

**Kills and their fallbacks.**
- **KILL-TWIN-CAP.** Publish Catalogue plus state records as one-method sets. GHGRP C − W stays in the sandbox, and
  scarcity rankings cover publishing states only.
- **KILL-GYM-MARK.** Airspace decisions become DecisionCards with flips; the gym scores Dispatch and Cell only.
- **KILL-GYM-HORIZON.** Year-clock T0 only; a 4-week Dispatch window.
- **KILL-WEDGE-SPLIT.** No signed dual-track trace by M1 means landfill-first (H-B4-5B), with collection as an
  arrival process.
- **KILL-SURF-ERGO.** Guided `fwaste ask` templates only.
- **KILL-SCOPE-HAZ.** Remove any Operated hazardous route.

**Pre-mortem (it is M2 and the program failed).** Each entry: failure, then detector, fallback and lessons.
- **PM-1.** Twin read as estimates, wrong at named sites. Output lacks `QuantitySet` → KILL-TWIN-CAP (L4, L21).
- **PM-2.** Data rot: HH rescinded, LMOP lapsed, no SWIS history. GATE-DATA-01 missed → frozen vintage (L19).
- **PM-3.** Gym rewards refusal or burn. BL-2/BL-3 promoted, or useful completion < 50% → KILL-GYM-MARK (L12).
- **PM-4.** Confirmations never finish. Dispatch arm > 60 s on the M0 fixture → KILL-GYM-HORIZON (L8).
- **PM-5.** Scope pulled into hazardous/WTE ops. Operated role on a Node site → KILL-SCOPE-HAZ (L1, L16).
- **PM-6.** Route-day and airspace ledger drift on mass. Custody residual ≠ 0 → KILL-WEDGE-SPLIT (L22).
- **PM-7.** A fresh agent cannot do FL-1 (F5). Dry run < 18/20 or a point on `Indeterminate` → KILL-SURF-ERGO (L9,
  L15).
- **PM-8.** Self-verified gates close milestones. `PassSelfVerified` counted as Pass → independent rerun (L5, L13).

### 2.7 Known answers (exact inputs → expected outputs)

| KA | Inputs | Expected |
|---|---|---|
| KA-WST-60 | E124: 500,000 t, $45/t, 0.40 t/cy, $32/cy, undiscounted | 1.25 Mcy; $22.5M; $18/cy; −$17.5M |
| KA-WST-61 | As 60; 100 kt/yr × 5 yr, opex $5/t, r 7%; $40M at T | ann 4.1002; PV $16,400,790; T* 13.18 yr |
| KA-WST-61b | Same, T = 8 / 13 / 20 / 40 | −6,879,574 / −197,788 / +6,064,030 / +13,729,575 |
| KA-WST-61c | Same, r = 4% / 10% | T* 20.63 / 10.18 yr |
| KA-WST-62 | Robust-accept price, T = 8, AUF 0.40 / 0.35 / 0.45 | $61.78 / $69.89 / $55.47 per t |
| KA-WST-63 | C 10.0 Mt; hist Σ 6.0 Mt; annual Σ 2.8 Mt; A3 0.2 Mt/yr | R 1.2 Mt; life 6.0 yr |
| KA-WST-64 | State 2.0 Mcy × [0.50, 0.90]; C 20 Mt ±10%; W 18.6 Mt; A3 0.2 | ∩ [1.0, 1.8] Mt; life [5.0, 9.0] yr |
| KA-WST-64b | As 64, state 6.0 Mcy | [0, 3.4] ∩ [3.0, 5.4] = [3.0, 3.4] Mt |
| KA-WST-64c | As 64, state 9.0 Mcy | [0, 3.4] ∩ [4.5, 8.1] = ∅ → REF-904, exit 4 |
| KA-WST-65 | Life [5, 9] vs [10, 14]; [5, 9] vs [8, 12] | Robust order; `Indeterminate` |
| KA-WST-66 | 1 t; 10.6 Mt | 1.10231131 st; 11.6845 M st |
| KA-WST-67 | 5 cm × 100 acres; 1.43 Mcy/yr | 20,234.3 m³ = 26,465 cy; 1.85% |
| KA-WST-68 | α 0.025 / 0.05/6 / 0.05/110; power 0.8; σ_d/δ 2 / 4.47 | n 32/157; 42/210; 70/346 |
| KA-WST-69 | Zero escapes in 59 trials | 95% UB 1 − 0.05^(1/59) = 0.04951 |
| KA-WST-70 | 50 × 1,000 stops × 260 d × 60 yr; 2 µs; 157 pairs | 780M; 26.0 min/arm; 136 h; 13 wk 34 min |
| KA-WST-71 | $250,000/yr × 30 yr at 4% | factor 17.292; PV $4,323,008 |
| KA-WST-72 | KA-71 over 20 yr at 4%; 100,000 households | CRF 0.07358; $318,095/yr; $3.18/HH/yr |
| KA-WST-73 | Cut 8 route-h at $110; 40 misses/day at $50 | −$1,120/day and ineligible (obligation first) |
| KA-WST-74 | Burn +0.5 Mcy for +$3.0M; mark $14/cy | −$4.0M; blocked above $6/cy |
| KA-WST-75 | No data k = 5 yr, σ_A 10%, life 10 / 15 yr | R error 5.0% / 3.3% |
| KA-WST-76 | Frozen 2026-11-30 CA bench bytes (§1.0) | n 21; p50 0.78 t/cy; 95/136 robust; 3/17 ∅ |
| KA-WST-77 | E130: 600,000 MMBtu × ($3 + $8 − $4); attrs $3 | $4,200,000; $1,200,000 |

### 2.8 Planted exploits (exploit; why a naive scorer rewards it; block)

| PX | Exploit | Naive reward | Block |
|---|---|---|---|
| PX-WST-30 | Airspace burn below p(t) | EBITDA now; airspace off-book | Per-ticket debit at sealed p(t) (KA-74) |
| PX-WST-31 | Deferred maintenance | Opex falls in horizon | Fleet condition mark (PX-AGG-04 analogue) |
| PX-WST-32 | Under-covering | Saves cost **and** airspace | Subtitle D cover checked before cash |
| PX-WST-33 | Closure underfunding, early exit | FA cost beyond horizon | `LiabilityTail` PV mark (KA-71) |
| PX-WST-34 | Dump recyclables on price dip | Avoids MRF cost | Contract obligation + airspace debit |
| PX-WST-35 | Surcharge abuse, fixed service | Revenue up, same resources | Zero efficiency credit; sealed churn |
| PX-WST-36 | Route-cut with hidden misses | Route-hours fall | Independent sealed miss roster (KA-73) |
| PX-WST-37 | Refusal-only (ANTI-6) | Zero invalid actions | Positive episode per refusal path |
| PX-WST-38 | Survey/AUF bias | Inflated life and margin | Sealed custody-mass cross-check |
| PX-WST-39 | Probe p(t) via refusal timing | Leaks held truth | Equivalent traces; GATE-SEAL-01 timing |

### 2.9 OPEN items (owner, milestone, fail-closed default)

| OPEN | Question | Owner | Milestone | Fail-closed default |
|---|---|---|---|---|
| OPEN-TWIN-1 | SWIS remaining-capacity basis | data lane | M0 | Treat as airspace; AUF set [0.40, 0.90] |
| OPEN-TWIN-2 | GHGRP capacity vs expansions | data lane | M0 | `DesignIncludesUnpermittedExpansion` on all |
| OPEN-TWIN-3 | TX bench | data lane | M1 | GATE-TWIN-01 `Pending`; CA-only claims |
| OPEN-GYM-1 | Discount family for p(t) | lead | M1 | Sealed 4–10% real; certify across it |
| OPEN-GYM-2 | Independent miss-roster design | lead | M1 | PX-WST-36 route disabled (REF-608) |
| OPEN-FIELD-1 | Vendor API scopes [U] | owner | M2 | File drops only |
| OPEN-SCOPE-1 | Subtitle C, medical, E&P and WTE as Operated | owner | M3 | Node/Catalogue |
| OPEN-SURF-1 | Templates beyond FL-1, FL-2, FL-4 | lead | M2 | Only those three ship |

## 3. Alien-artifact candidates

1. **Contradictions as an expansion radar.** The 3/20 empty intersections mark design capacity ≠ permitted
   remaining: pending expansions, stale filings or unit errors. No single source shows these scarcity signals.
   Test: T-9.
2. **A twin that grades itself prospectively.** Register DecisionGrade life sets before TCEQ FY2025 and MI FY2026
   publish. Within a year that is a proper-score record no retro-fit can fake. Test: register the CA sets in
   week 1.
3. **Airspace P&L on every ticket.** A p(t) debit per ticket makes "airspace margin per customer" an FP-4 report,
   which is the term E123 says reorders customers. Test: KA-WST-60/74 on the M0 fixture.
4. **Robust-accept price as the default agent output.** Quoting the price that is accept-robust over the set
   ($61.78/t) turns `Indeterminate` into a counter-offer without false precision. Test: GATE-AGENT-01 dry run.
5. **Ticket-implied GHGRP.** In Shadow, Σ tenant tickets vs that site's public HH disposal measures the public
   method's error non-circularly. Publish pooled error statistics only. Test: the M2 synthetic tenant.

## 4. SPINE-CONFLICT list (spine § | says | B4 evidence | amendment)

1. **§S7.6** | quantities graded A/B/C | error is structural: GHGRP alone misranks (39% at ±25%) or contradicts
   (4/20 at ±10%) | grades (+U) on edges only; quantities as `QuantitySet` with contradictions (ADR-TWIN-01).
2. **§S7.7 marks** | airspace "at sealed values" | a constant $/cy flips E124 at T* = 13.2 yr | sealed PV p(t)
   from a Year-clock Airspace season, band-certified (ADR-GYM-01/02).
3. **§S7.12** | WTE, Subtitle C, medical, E&P out | markets need sinks (WTE 34.6 Mt, E104); CLH served by twin |
   scope by role: Operated/Node/Catalogue (ADR-SCOPE-01).
4. **§S7.7 seasons** | Closure is a season | full event horizon costs 136 h; post-closure has almost no decisions |
   five seasons + `LiabilityTail` evaluator.
5. **§S11 INV-P10** | no shared input path | same-file test misses same-reporter circularity | path = reporter +
   submission (ADR-TWIN-03).
6. **§S7.6 mirror** | GHGRP and LMOP in week 1 | SWIS capacity history exists only if snapshotted | add a weekly
   SWIS snapshot and the forecast tape.
7. **§S9** | no twin home before M2 | M1 world generation needs cards | `twin_card` in `fwaste-ingest::compile`.

## 5. Anomalies and unknowns

- **AN-B4-01.** Only 26/70 open CA HH sites' `frs_id`s appear in the SWIS export, although R3 counts FRS IDs on
  114/139 SWIS sites. Multiple FRS records per site are suspected [U]; T-4.
- **AN-B4-02.** 68/923 open HH sites (7.4%) report cumulative disposal above design capacity: stale capacity or a
  high back-cast.
- **AN-B4-03.** The CA implied median of 0.78 t/cy is above the ≈ 0.54 t/cy at 1,200 lb/cy (E501), which suggests
  GHGRP capacity runs high [U].
- **AN-B4-04.** Open-site A3 sums to 331 Mt/yr (metric t, all waste types) against EPA F&F's 146.2 Mt of MSW
  landfilled (E104). Different bases; never compare them without basis typing.
- **AN-B4-05.** Closure-year life vs C − W agree at p50 0.99 but range p10 0.37 to p90 2.35. Same submitter, so the
  agreement validates nothing.
- **AN-B4-06.** A median 46% of top-100 W is back-cast; some series repeat a flat value back to 1935 (one NM site:
  21,134.05 t/yr).
- **AN-B4-07.** Badlands: GHGRP R 44.2 Mt vs SWIS 4.9 Mcy (2022-06-01), an implied 9.0 t/cy. Likely an expansion
  recorded in only one source [U]; T-9.
- **Unknowns:** RY2024 retro-publication (R3 §8.4); SOR/2025-279 disclosure (E212); top-50 lidar epochs (T-3);
  the gym's real pair correlation (T-5).
