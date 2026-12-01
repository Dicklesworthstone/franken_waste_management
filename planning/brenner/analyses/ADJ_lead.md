# ADJ — Lead adjudication of B1–B4, X1 (Codex cross-exam) and the audited MOR claims

Status: FINAL for plan integration (2026-11-30). Inputs read in full:
- Q-001, PLAN_SPINE v0.1 and MOR_CASE;
- B1–B4;
- X1 (`gpt-6.1-terra`, xhigh);
- MOR raw P01 and P02, the AUD01 audit (25 claims) and the canonical `MOR_CLAIMS.jsonl` (all audited).

Rulings are `ADJ-nn`. Each names the spine section it amends, the passes it accepts or overrides, and the test that
would reverse it. A ruling is a design decision under evidence, not a result. No gate below has run.

## 0. How the lead weighed the inputs

- **Arithmetic.** An X1 recomputation that disagrees with a pass wins only when it shows its inputs. None of X1's
  §7 rows overturns a pass's arithmetic. X1's corrections are about scope and identification, not sums.
- **Evidence over self-report.** An audited MOR claim (AUD01) outranks the raw pass that produced it, and both
  outrank DR1 (FACT-R). A Brenner "SUPPORTED" is a design verdict from a single family. X1 is the second family.
  Where X1 and a pass disagree on a design, the lead rules on mechanism, not on headcount.
- **Kills.** A KILLED hypothesis comes back only when someone names a narrower decision it would serve and a cheap
  test for it. X1 did this for five kills: B1-1B, B3-2A, B4-1F, B4-2D and B4-5C. Each is ruled on below.
- **Falsifier status.**
  - F1 (two state families suffice) survives, amended to three families (ADJ-01). X-H8 is its live challenger.
  - F2 (terminal marks defeat liquidation) is OPEN. B4's fixture is one point, not a proof (ADJ-14).
  - F3 (public data bound top-N capacity) is NOT YET TESTED. B4's CA bench is downgraded (ADJ-16).
  - F4 (the wedge reproduces KAs by M1 in ≤ 12 crates) is OPEN. Crate count is not the budget (ADJ-27).
  - F5 (a fresh agent completes FL-1 from robot-docs by M2) is OPEN. It is tested by GATE-AGENT-01.

## 1. State families, custody and physics (B1; X1-02/03/04; X-C5, X-C6, X-C9)

**ADJ-01 — Three durable families, not two. Amends S7.3 and INV-P9.**
- **(a) Mass custody.**
  - `CustodyMass(i128 µg)` is exact *arithmetic*. A ticket is a *measurement* with a scale class: certified,
    in-motion, estimated or volume-derived.
  - Exact conservation holds only across scaled edges.
  - Unscaled moves are typed `EstimatedMovement` accounts with intervals: borrow soil, ADC, recirculated leachate,
    cover and settlement debits.
  - Transformations post a `TransformationAccount` with a full wet-mass budget (solids, water and gas mass, each
    signed) and a separate elemental carbon budget. A carbon debit never balances a wet-mass budget (X1-02).
    `KA-WST-80` (new) uses 100 st in, 10 st water out and 5 st gas out to give 85 st remaining, with independent
    mass and carbon oracles.
- **(b) Airspace ledgers.** Per unit and cell, unchanged in role. Amended by ADJ-02.
- **(c) Service measures** (new; resurrects H-B1-1B narrowly, X1-04).
  - Lifts, pulls, billed loose cy and container-days are contract quantities on an account.
  - They are never conserved and never converted to mass without a weighed disposition.
  - `KA-WST-81` (new): 10 vs 12 loose cy at $20/cy gives $200 vs $240, then an independently weighed disposition.
- **Sealed truth.** `TruthParcel` holds conserved component vectors (water, VS, DOC, metals, inerts) in the sealer
  only (B1, PX-WST-05). Agents see method-bound claims.
- **Reverses if:** a decision class flips because of a quantity outside these three families. That is F1 and X-H8.
  It does not reverse merely because a capacity calendar is added; calendars are claims (ADJ-24).

**ADJ-02 — AUF is typed, and identification is reported. Amends S7.3; corrects KA-WST-05.**
- **Three AUFs:**
  - `Gross`: tons per cy consumed, including cover.
  - `NetApparent`: after settlement in the survey interval.
  - `WasteOnly`.
- **Basis.** The additive form `V = T/â + cover − settlement` is valid only for `WasteOnly` (X1-B1-3). B1's KA-05
  text is corrected: with gross â = 0.5623, 500k/0.5623 = 889,231 cy already includes cover.
- **Identifiability.** Each estimate reports the rank of the measurement Jacobian over (density, cover, settlement,
  survey bias).
  - `Full` requires identifying measurements: zone-partitioned surveys, settlement monuments, cover logs and an
    inactive control zone.
  - Anything less is `ApparentOnly` with an interval.
- **Filter.** The filter has not yet won anything. GATE-AIR-02 stands (one-step CRPS ≤ 0.8× the survey-ratio
  baseline on ≥ 2 sites × ≥ 8 epochs). The X1 test is added as GATE-AIR-03 (M1): two synthetic worlds with
  identical surveys and different (cover, settlement) must be reported as non-identified, and adding one monument
  series must separate them on held-out epochs.
- **Final cover.** Settlement beneath final cover creates *no* usable permitted airspace unless an authorized refill
  event exists. It changes post-closure maintenance (X-C9). The airspace ledger carries `PhysicalSettlement` and
  `AuthorizedReusableVolume` as separate accounts.
- **KA-16.** The 11,541 cy signal is slightly above the 11,228 cy aerial noise, not below. B1's sentence is
  corrected. The conclusion (one aerial epoch cannot see it) still holds at 1σ.

**ADJ-03 — Promotion operator. Amends S7.4.**
- **Promote a model tier when:**
  - a `FlipWitness` shows the decision ranking changes; and
  - the measurement that would resolve it has bounded error, delay and bias (X1-B1-4).
- **Also promote** on a safety basis without a flip, e.g. slope, gas migration or leachate head. That promotion is
  labelled `SafetyPromotion` and never claims value.
- **Order:** measure first, then an attested study, then a model.
- **Value of information.** "One gas meter vs a k/L0 model upgrade" is decided by a VOI computation that includes
  measurement delay (`KA-WST-82`, new). The claim that 3–5 years of metering identify k/L0 is HYPOTHESIS.
- **Authority parameters** (CAA k = 0.05/yr, L0 = 170 m³/Mg; inventory L0 = 100, k = 0.04) are reference sets,
  never a fidelity tier (B1, E610). KA-09/KA-11 recomputed by X1 stand as conditional fixtures.
- **Carbon closure bound.** It is a refusal only when violated under the record's *own* stated DOC, DOCf, MCF, F
  and standard conditions (X1). It is never a universal constant.

**ADJ-04 — FrankenSim posture unchanged (S7.1). The parity gate is strengthened.**
- No link in v1. Lift + genuine TSV + the `wastedb-ext` sidecar + `xtask matdb-pack` as an Oracle.
- GATE-MAT-01 requires a round trip of 3 real candidate cards (paper/OCC, food waste, ferrous scrap), each with:
  - moisture basis;
  - year-indexed rate;
  - composition closure.
- GATE-MAT-01 also requires a **decision-controlling-field test**: for each sidecar field, a fixture whose decision
  changes if the field is dropped.
- `fwaste-simbridge` is reviewed at M3; a pinned out-of-process oracle remains an option.

## 2. Collection, fleet, transfer, labour, MRF, scrap, assurance (B2; X1-05/06; X-C3)

**ADJ-05 — Route tiers by service line. Amends S7.4.**
- **T0:** continuous approximation, `ceil` counts (dumps, overtime, truck-days) and an adjacency
  `SlackFlowWitness`.
  - The witness is a *relaxation screen*, never a feasibility certificate (X1-05).
  - KA-25 stands as "flow-feasible, not schedule-feasible". `KA-WST-83` (new) adds a 40-minute bridge detour that
    the flow screen passes and the schedule fails.
- **T1:** telematics service times τ plus insertion and removal, each with an **executable schedule witness**
  (sequence, times, capacity, HOS) checked by `fwaste-verify`.
- **T2 / Oracle:** VRP.
  - Resurrected selectively as a *decision-boundary solver*: route-removal claims, territory re-cuts and contract
    bids.
  - It is also the benchmark Oracle.
- **The 1.05 ms per route-day figure is an assumed budget, not a measurement.** GATE-ROUTE-04 (new, M1) times
  insertion and full re-optimization on one seeded boundary case and records both.
- **Insertion bias.** Insertion is upward-biased only against an exact optimum on identical inputs. Test it on exact
  small instances (≤ 12 stops) before relying on the sign.
- **Route removal.** Every route-removal or route-day saving claim (B3 KA-51/52, P01 L01) requires a feasible
  same-day schedule witness. Without one it is `ScreenOnly` and contributes nothing to a score.

**ADJ-06 — Transfer queues.**
- The hour-of-day fluid queue is the T0 default **only after** GATE-XFER-02 (new, M1).
- GATE-XFER-02 replays one sub-hourly arrival tape through the fluid model and through a finite-bay DES, and
  compares both with observed waits where an operator tape exists, or with a sealed synthetic tape otherwise.
- KA-28's $431,250/yr is *gross truck-time value*. Its cash conversion is [U] and needs a labour/OT and fleet model
  to realize it.

**ADJ-07 — Fleet reliability.**
- Sizing uses the binomial availability model plus a **common-shock** scenario family: shared outage, repair-queue
  saturation and seasonal demand.
- KA-21's 55/57/58 hold only under independence.
- Failure cost depends on spare state (KA-30: T* 4,015 h vs 2,300 h). The fleet-condition terminal mark stays.

**ADJ-08 — Labour at person grain, without personal data (overrides B2-3B; X1 kill).**
- Scheduling needs qualification state per person. Opaque tokens carry qualifications, rest state and assignment
  history. They hold no names, contact details, camera scorecards or health data.
- Cohorts remain the planning unit. Tokens are the admission unit.
- HOS and labour rules are jurisdiction-tagged rule packs. The 150 air-mile / 14-hour short-haul exception (E612)
  is one pack, not a waste-wide rule.
- `KA-WST-84` (new): two tokens and two qualification requirements; the cohort-only schedule is refused.

**ADJ-09 — MRF partitions.**
- Rows are per feed class × throughput regime, with the bottleneck stated.
- A single added-unit row must state upstream feed and downstream bottleneck interactions. Test: two eddy-current
  separator (ECS) partitions with a binding baler (X1-B2-3).
- Moisture loss in an MRF is a `TransformationAccount` residual, not an exact field. This resolves the conflict
  between B2 and B1 (X-C5).

**ADJ-10 — Revenue assurance at M1, bidirectional.**
- `assure` is a module of `fwaste-collect` at M1. There is no new crate.
- Synthetic recall measures injected mutations only.
- Real claims are `LeakageClaim`s scored on collected cash, net of credits and refunds, against an
  operator-authorized holdout. Over-billing findings are first-class.
- `KA-WST-85` (new): over-billing, under-billing and a disputed clause on paired accounts.
- New no-claim flag **`billing_entitlement_determination`** (B2): the system never determines what a customer is
  legally owed or must pay. This makes **eight** no-claim flags (amends S10).

## 3. Markets, λ, marks and money (B3; X1-07/08/09; X-C1, X-C2, X-C7)

**ADJ-11 — Prices are conditional delivered-cost limit prices. Amends S7.5.**
- Every limit price is computed over an **explicit feasible path set**. Each path carries:
  - capacity;
  - contract restrictions;
  - switching cost;
  - service equivalence;
  - a law tag (flow control, franchise).
- KA-49's $48.50 gate indifference point is conditional on the $61.9167 alternative being feasible and
  uncommitted (X1-07). A posted rate is a ceiling only on that condition.
- **Catchment** is the dominance set over the feasible path set. A fixed 25–35 mi radius (E140) is a *screen*, not
  a market.
- `LegalMarketDefinition` (HHI, remedy) is a separate object with its own evidence. The two never substitute.
- **KA-50 is corrected.** 6,980 − 82² = 256 is the *sum* of rival share squares (rivals total 18%). One residual
  rival would give 324, so the rivals are several firms, unidentified.
- **Baselines** (X-C7). Two are frozen per claim:
  - `B-LDC`: the feasible least-delivered-cost admissible path at posted or contracted price, with uncertainty in
    price, capacity, contract and law;
  - `B-CUR`: current routes and current dispositions.
  A claim names which baseline it beats. The spine's "nearest posted" baseline is withdrawn.

**ADJ-12 — λ, the airspace shadow price.**
- **Form.** λ is regime-tagged (Contemporaneous / Lifetime / Slack), owner-contingent and an interval.
- **Certificate.** It comes from the disposal-network LP with a dual certificate. The certificate requires a ±1 cy
  primal perturbation check and, if the dual is degenerate, a nonuniqueness flag.
- **Long-haul cap.** $13.975/cy in KA-58 applies only while the cheaper alternative path has spare capacity
  (X1-07). With a capacity-limited alternative, the cap is the next path's cost. `KA-WST-86` (new) is the
  three-node LP with a 100,000 st capacity-limited transfer path.
- **Per-ton scarcity cost** (resurrects H-B3-2A narrowly, X1-08). A stream-specific per-ton cost λ/ρ_stream is a
  correct decision input at binding capacity, e.g. $6.50/cy ÷ 0.65 st/cy = $10/st.
- **Book value.** Book value ($1.01/cy) as an *identity* for λ stays KILLED. It is retained as a reported book mark
  only. "Proxy as identity" is what fails; a proxy that coincides in one case is not wrong there.
- **Displacement density.** Displacement uses the stream's *incremental* density, which is distinct from the
  site-period AUF. Conversion is refused without support (X-C6).

**ADJ-13 — One score, no double counting. Amends S7.7 and INV-P11 (X1-09, X-C1).**
- **Score** = consolidated cash + the sealed continuation value of the *stock* at the horizon: airspace, the
  liability tail, the customer and contract book, and fleet condition.
- A per-load λ charge is a **diagnostic**, shown in receipts as `ImputedScarcityMargin`. It is never added to the
  score.
- **INV-P11 is rewritten:** "Airspace is never consumed without a ledger entry. Each receipt shows an imputed
  scarcity margin per accepted load. The score counts airspace once, through the terminal stock mark."
- **PX-WST-40** (new planted exploit) is a two-period exact Bellman oracle with three variants: flow-only,
  stock-only and both. The scorer must equal the oracle on stock-only and must refuse "both"
  (FWASTE-REF-610, new).

**ADJ-14 — Marks and ranking stability (X1-10; resurrects H-B4-2D as an oracle).**
- A constant $/cy terminal mark stays KILLED. The sealed PV schedule p(t) per world is adopted, with a
  `LiabilityTail` and book and fleet marks, band-certified.
- **F2 is OPEN.** One burn fixture (KA-74) is a point. GATE-GYM-MARK requires:
  - paired honest policies with an exact continuation;
  - a policy pair that ties at the mark and reverses either side (X1: Δ = 0.1 Mcy vs $1.4M ties at $14/cy);
  - burn, refusal and exit-before-liability policies.
- **Full-event oracle.** A short-horizon full-event oracle is resurrected for bridge validation: two years for
  Cell seasons, 13 weeks for Dispatch.
  - X1 recomputes 13 weeks at 34 min for 157 serial pairs at an assumed 2 µs/event, which is affordable.
  - The full horizon remains killed as the *default*. It is not a forbidden *oracle*.
- **PX-WST-38** (B4) gains an independent sealed surface/volume state, because mass alone cannot detect
  equal-mass loads that consume different volumes.

**ADJ-15 — Seasons.**
- Five seasons: Dispatch, Cell, Commercial, Franchise and Airspace. Each runs on the Year clock.
- `LiabilityTail` is an evaluator, not a season.
- Arrival tapes are a misspecification family: flat vs burst (disaster, E131) vs seasonal at equal annual tons
  (X-H1). If ranks flip, the coupling stays.

**ADJ-16 — Accounting binds through covenant definitions.**
- KA-57 (3.51× GAAP breach vs 3.30× IFRS pass) is conditional on a covenant definition object
  `CovenantDefinition` (EBITDA add-backs, lease treatment, cure rights).
- A contract's revenue is not its incremental EBITDA. Cures (waiver, equity, asset sale) are options in the
  decision, not omitted.
- FA remains out of process (S7.9 unchanged). The gym books nothing in FA.

**ADJ-17 — Capital and correlation (X-H2, X-H3).**
- Expansion options share regulators, labour and capital across sites. The market-capacity interval is a
  *correlated* scenario sum, never an independent sum (`KA-WST-87` (new): a two-site shared-permit
  counterexample).
- Capacity is non-fungible below the site. The airspace ledger carries a cell-level schedule with feasibility
  constraints:
  - allowed waste per cell (special-waste prohibitions);
  - wet-weather access;
  - sequence;
  - gate-rate and annual tonnage caps.
- A sitewide scalar is a summary, never an admission input.

**ADJ-18 — Contracts as states (X-H4).**
- Noncancellable contracts, termination obligations and public-service duties are explicit continuation states
  with their own cash schedule.
- A customer-book mark covers only cancellable, price-revisable service.
- `KA-WST-88` (new): a loss-making noncancellable contract, whose exact continuation differs from the book mark.

**ADJ-19 — The wall (B3 W1–W10; X1-15). Amends S7.10.**
- W1–W10 are adopted as **controls**, not as proof of lawful conduct.
- `competition_law_clearance_claim` is confirmed as a no-claim flag.
- Two tests run at M2:
  - **GATE-WALL-03** (new): cross-tenant output correlation and a common-shock ablation. Compare independent
    policies, shared weights and shared outputs.
  - Counsel review (OPEN-WALL-3, owner: the operator's counsel, before any multi-tenant pilot; fail-closed default:
    single-tenant only).
- **Interpretation.** Correlation alone is not evidence of illegality. Absence of correlation is not clearance.

## 4. Twin, gym, agency, scope and wedge (B4; X1-01/10/11/12/13/14; X-C4, X-C8, X-C10; MOR C013–C025)

**ADJ-20 — The national twin carries QuantitySets from separately identified parts. Amends S7.6.**
- **Ingest.**
  - GHGRP cumulative disposal = hist (pre-reporting years) ∪ annual (2010–2023).
  - Both tables are deduplicated to one total per facility-year. Disagreeing repeated totals are quarantined, never
    resolved with `max`.
  - Basis: E609, C013 VERIFIED.
  - A hist-only implementation is refused (FWASTE-REF-260, new).
- **Remaining capacity.**
  - Its admissible set is built from the capacity envelope C(t) and cumulative W(t) separately. The width scales
    with cap/rem (C016 PARTIALLY_SUPPORTED, corrected).
  - GHGRP plus state remaining alone cannot separate C error from W error. A site reaches `DecisionGrade` only
    with a third source: state cumulative, a permit document, or DEM differencing (C025 HYPOTHESIS, corrected).
  - The M0 alternative, an empirical ratio band, is admissible for sites with ≥ 30% remaining. Basis: TX n = 54,
    median 1.015, IQR 0.71–1.29 (C014 VERIFIED); CA corroborates (C015).
- **Transfer limits.** Joined-site error never transfers to unjoined or sub-threshold sites as if observed (C021
  VERIFIED). Those sites carry a wider prior and a coverage indicator.
- **Density.** Density is a site latent: TX p10–p90 675–1,661 lb/cy, and a fixed 1,200 lb/cy biases by +20%
  (C019 VERIFIED). FWASTE-REF-110 refuses a fixed-density conversion as a site fact.
- **Life.** Life is an interval with tails (C018 VERIFIED: TX IQR −6.0 to +3.7 yr; |Δ| p90 63 yr).
- **Join grades** (C020 PARTIALLY_SUPPORTED).
  - Grade A requires the *same* FRS ID or a program crosswalk. Both sides having an FRS ID is not enough.
  - Grade B requires a polygon (inside-polygon) or a ≤ 1 km point plus a distinctive name token.
  - Point-distance rules on 2-dp coordinates are a screen.
  - Even grade A is wrong sometimes (the McCarty Road chain). GATE-TWIN-04 (new, M2), from X-H9: a stratified
    adjudicated sample of matched and unmatched pairs estimates false-merge and missed-merge rates.
- **Owners** (C024 corrected to ~81%). Owner strings are dated relations through an alias table
  (subsidiary → parent with dates), never measurements.
- **Envelope staleness** (C023 HYPOTHESIS, X1-11). Envelope uncertainty grows with time since the last envelope
  observation. Permit events (expansion approvals, Title V revisions, closure notices) are the key update signals.
  - The rescission threat to *capacity* runs through unobserved envelope changes, not annual-tonnage drift. B4's
    "rescission does not kill the capacity twin" is downgraded to "does not kill it *if* envelope events are
    monitored".
  - `KA-WST-89` (new): a 5 Mcy expansion on 10 Mcy remaining, missed after the last snapshot, changes capacity by
    50%.
- **Bitemporal replay (X-H5).** Every calibration and every prospective validation replays each source *as known
  at* the forecast date. GATE-DATA-02 (new, M1) inserts a later revision and must reject any backdated knowledge
  path.

**ADJ-21 — F3 is not yet tested (X1-01 downgrade of B4 1A–1C).**
- **What B4 got right.** Its CA script used both GHGRP tables.
- **What it got wrong.** Its time alignment omitted 2024…Y−1 for SWIS dates after 2023. Its 3/17 empty-set rate
  should be 3/20. And its intersection-vs-state comparison used different denominators (95/136 vs 130/190).
- **What it does not establish.** The CA bench shows that intersections expose contradictions (3 empty sets are
  incompatibility witnesses). It does not show coverage or F3.
- **The F3 test** (GATE-TWIN-01, amended):
  - predeclared top-N disposal markets;
  - unmatched sites retained as unknown;
  - a *regional scarcity ranking* (not site pairs);
  - a dated holdout state (MI, NC or GA);
  - a pass condition stated before data.
- **Rescission data plan** (C022 PARTIALLY_SUPPORTED, corrected):
  - Per-site capacity loses its only free source for ≥ 12.1% of 2023 HH disposal (PA, IN, OR, WA). The durable
    floor is ~17.8% if Florida's one-off study is excluded, and up to ~41.6% if unchecked states publish nothing.
  - Tonnage exposure is lower (IN quarterly, PA Power BI).
  - Acquisition priority by tonnage: PA, IN, CO, AZ, TN, OR, KY.
  - Freeze the HH 2010–2023 series as the last federal observation.

**ADJ-22 — Gym leakage and releases (X-C8, X-H7).**
- Sealed truth is never released.
- An `Indeterminate` result may release only a derived interval: robust-accept price, regime-tagged. Releases are
  rate-limited and logged.
- GATE-SEAL-02 (new, M1) is an adaptive-probe test against a small hidden world: an agent that may query releases
  must not recover the hidden parameter beyond the release's stated interval at the stated rate. Held-out worlds
  are reserved for scoring.

**ADJ-23 — Power and multiplicity.**
- KA-68 sample sizes are normal-approximation planning numbers.
- A gate states its endpoint family and uses α-spending across endpoints, with α_i = 0.05/[i(i+1)] inherited.
- The zero-escapes-in-59 bound (4.95%) applies to one prespecified i.i.d. class. Ten classes need ten bounds or a
  simultaneous procedure.

**ADJ-24 — Joint admission (X-H8). Amends S7.8.**
- Admission is atomic over the joint change in shared state at one durable Sim company cell.
- Two individually feasible actions for one slot (scale lane, crew, cell face, truck) admit at most one. Replay
  after a lost ACK yields the same single admission.
- Capacity calendars are claims on assets and contracts held in a ledger (B2). They do not challenge F1.
- GATE-AUTH-02 (new, M1).

**ADJ-25 — Scope by role. Amends S7.12.**
- **Roles:**
  - `Operated`: full simulation;
  - `Node`: a disposal or processing sink with price, capacity and law tags, not simulated internally;
  - `Catalogue`: an identity-spine record only.
- WTE and Subtitle C enter as `Node` from M0.
- A WTE sink changes a market only through an *observed admissible path* in a predeclared regional network. The
  national 34.6 Mt combustion figure (E104) alone changes nothing (X1 H-B4-4C).
- Operating WTE, hazardous treatment, medical and E&P waste stay OPEN extensions (OPEN-SCOPE-1), each with an entry
  gate.

**ADJ-26 — Study designs (X-H6).**
- A Shadow (read-only) study claims a *contrast* only, unless the operator runs a feasible randomized rollout by
  district × time with preregistered total-cost and service outcomes.
- FWASTE-REF-445 (new) refuses a causal-lift claim from an unrandomized shadow (B4's 444 covers a missing design).

**ADJ-27 — Wedge and M1 budget (X1-12/13/14, X-C4). Amends S7.11 and S9.**
- **Dual track at M0.**
  - `Analog-Vertical-01`: a sealed synthetic regional company with one landfill, one transfer station, one MRF and
    collection.
  - `MVC-0`: a public-data mirror plus a twin card for TX and CA.
  - Ticket-ordered seam build: S2 → S3 → S7 → E124 → S4 → S5 → S6 → S13, then MRF.
- **Budget.** The budget is **executable KAs, integration seams and staff-weeks**, not package count. X1 counts 13
  named seams, not 12. A version-controlled **M1 KA-to-module matrix** (Appendix K) plus one ticket-to-verifier
  trace is an M0 exit criterion.
- **Crate cap.** The crate cap (≤ 12 main through M1) stays as a scope tool. It is never cited as evidence of
  delivery.
- **Collection-first** is resurrected as a *staged candidate* (X1-13). It can exercise F2 against a sealed exogenous
  landfill stock and continuation value.
  - GATE-WEDGE-01 (M0 + 6 weeks) chooses between "integrated vertical" and "collection-first + exogenous disposal".
  - The chooser is: which reaches the KA-to-module matrix's M1 rows with the fewer open seams on the trace.
  - Fail-closed default: integrated vertical.
- **Data feasibility (X-H10).**
  - By M1, obtain one consented, schema-only operator export that maps ticket → route → invoice → cell identifiers.
  - KILL-WEDGE-DATA: if none is obtained by M1 + 8 weeks, the wedge narrows to synthetic + public claims, and FL-1
    Shadow is deferred to M3.
  - A positive answer validates mapping, not financial lift.

**ADJ-28 — Value levers and north-star metrics (P01 via AUD01).**
- **FL-1 top tier** (C005 HYPOTHESIS, model-conditional), each p50 ≈ $0.96–1.21M/yr: pricing with churn geography
  (L07), revenue assurance (L08) and route-day removal (L01).
- **Boundary.** Internalization (L10) sits on the tier boundary.
- **With RNG.** At RNG-equipped sites, D3 attribute value is first-order. That is $21–31/MMBtu gross at
  $1.61–2.40/RIN (C004 VERIFIED; 77,000 Btu LHV/RIN confirmed at 40 CFR 80.1415(b)(5)). It is policy-clocked
  (E604).
- **FL-2.** L14 expansion PV is site *endowment*, not decision delta (C006 corrected). The gym scores decisions on
  expansion (timing, permit spend, cell sequencing) against a sealed permit-state family; it never credits the
  endowment.
- **E124 sign.** T* = 10.4–24.8 yr over r 5–8%, g 0–2% (C002 corrected). The "opposite signs at short vs long life"
  exploit test is conditioned on (r, g, binding constraint). Its long-life arm uses T ≥ 30 yr.
- **No per-lever weights** (C008). North-star metrics are measured improvement fractions, which are cash-converted
  and holdout-scored.
- **Safety/claims cost** (C012) is unsized. OPEN-LABOR-4 sizes it from 10-K self-insurance lines and FMCSA records
  before M1. Fail-closed default: safety is not in the wedge.
- **E134** (WM fleet) is not an anchor (C010 VERIFIED: ~18,900 core collection vehicles reported).

## 5. ID renumbering (integration)

| Old (pass) | New | Reason |
|---|---|---|
| B3 ADR-AIR-01 (λ) | ADR-AIR-05 | Collides with B1 ADR-AIR-01 (ledger) |
| B3 ADR-AIR-02 (terminal mark on stock) | ADR-AIR-06 | Collides with B1 ADR-AIR-02 |
| B3 GATE-AIR-01 (KA-40..45, KA-58 exact) | GATE-AIR-05 | Collides with B1 GATE-AIR-01 |
| B3 GATE-AIR-02 (dual certificate) | GATE-AIR-06 | Collides with B1 GATE-AIR-02 |
| B3 OPEN-AIR-1 (discount-rate convention) | OPEN-AIR-5 | Collides with B1 OPEN-AIR-1 |
| B2 ADR-PLANT-01 reference | agg:ADR-PLANT-01 | A sibling anchor, not a waste ADR |
| B1 ADR-TALLY-04 reference | agg:ADR-TALLY-04 | A sibling anchor |
| Spine S7.3 INV-P9 text | INV-P9 (ADJ-01 text) | Three families |
| Spine INV-P11 text | INV-P11 (ADJ-13 text) | No double counting |

**New IDs allocated by this adjudication:**
- **Known answers:** KA-WST-80..89.
- **Planted exploit:** PX-WST-40.
- **Gates:**
  - GATE-AIR-03, GATE-ROUTE-04, GATE-XFER-02;
  - GATE-WALL-03, GATE-TWIN-04;
  - GATE-DATA-02, GATE-SEAL-02, GATE-AUTH-02, GATE-WEDGE-01.
- **Kill:** KILL-WEDGE-DATA.
- **Refusals:** FWASTE-REF-110, -156, -260, -445, -446, -610.
- **OPEN items:** OPEN-WALL-3, OPEN-LABOR-4.

## 6. Disposition of every X1 row

| X1 | Ruling | Lead disposition |
|---|---|---|
| X1-01 | downgrade B4 1A–1C | Accepted. ADJ-21: F3 untested. |
| X1-02 | amend spine | Accepted. ADJ-01. |
| X1-03 | downgrade B1 2A/2B | Accepted. ADJ-02 (GATE-AIR-03; KA-05 basis). |
| X1-04 | resurrect volume custody | Accepted narrowly as service measures. ADJ-01(c). |
| X1-05 | amend spine (routes) | Accepted. ADJ-05. |
| X1-06 | downgrade queue default | Accepted. ADJ-06. |
| X1-07 | downgrade ceiling | Accepted. ADJ-11, ADJ-12. |
| X1-08 | resurrect per-ton scarcity | Accepted narrowly. ADJ-12. |
| X1-09 | amend spine (double count) | Accepted. ADJ-13. |
| X1-10 | downgrade F2 evidence | Accepted. ADJ-14. |
| X1-11 | resurrect rescission threat | Accepted. ADJ-20 (envelope events). |
| X1-12 | downgrade crate-count evidence | Accepted. ADJ-27. |
| X1-13 | resurrect collection-first | Accepted as a staged candidate. ADJ-27 (GATE-WEDGE-01). |
| X1-14 | amend M1 load | Accepted. ADJ-27 KA-to-module matrix; `assure`, λ and the fold placed as modules. |
| X1-15 | downgrade wall proof | Accepted. ADJ-19. |
| X-C1..C10 | conflicts | C1 → ADJ-13; C2 → ADJ-12 (reference world is a sealed world parameter; continuation compared under both); C3 → ADJ-05; C4 → ADJ-27; C5 → ADJ-01/09; C6 → ADJ-12; C7 → ADJ-11; C8 → ADJ-22; C9 → ADJ-02; C10 → ADJ-21. |
| X-H1..H10 | missing hypotheses | H1 → ADJ-15; H2/H3 → ADJ-17; H4 → ADJ-18; H5 → ADJ-20; H6 → ADJ-26; H7 → ADJ-22; H8 → ADJ-24; H9 → ADJ-20 (GATE-TWIN-04); H10 → ADJ-27. |

## 7. What the adjudication does not claim

- No gate named here has run. No KA beyond the passes' arithmetic (independently recomputed by X1 §7) is verified.
- The legal statements are design constraints, not legal advice (`competition_law_clearance_claim`, OPEN-WALL-3).
- P01 lever values are model-conditional on illustrative inputs (C005, C008). They order the wedge; they do not
  forecast any company's results.
