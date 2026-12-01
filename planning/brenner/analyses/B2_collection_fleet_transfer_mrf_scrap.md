# B2 — Collection, fleet, labour, transfer, MRF and scrap: the operating chain from cart to gate

Pass B2, `brenner-fwaste-20261130` (Q-001, PU-4), 2026-11-30. Read the MO, Q-001, spine, MOR_CASE, the assigned
DR1/R1/R3 ranges and the sibling ranges. KAs were recomputed by `$TMPDIR/fwaste_brenner/B2/ka*.py`.
`ASSUMED` marks my illustrative inputs.

**Web log** (7 of 8, accessed 2026-11-30; W1/W3/W4/W7 are secondary):
- **W1** CFOI 2023: 41.4/100k FTE, rank 4; 2022: 22.6, rank 7 (wastedive.com …/735975; swana.org).
- **W2** bls.gov chart: 404.
- **W3** CFOI 2024: 37.4/100k FTE, 36 deaths, rank 5 (wastedive.com …/812626; swana.org 2026-02-19).
- **W4** Fee class actions: settled Waste Industries $4.9M (2017), Advanced Disposal $3M (2019), WCA (2017); Republic
  suits are allegations only (topclassactions.com; phoenixnewtimes.com).
- **W5** ecfr.gov: redirect.
- **W6** law.cornell.edu 49 CFR 395.1(e)(1): 150 air-mile, release within 14 consecutive h, ≥ 10 h off, 6-month
  records; no waste clause.
- **W7** AFDC price report (search summary): CNG $1.36/DGE below diesel (Jul 2026); $0.14 below (Jan 2026).

## 0. Verdict summary

| H-id | Claim | Verdict | Decisive evidence |
|---|---|---|---|
| H-B2-1A | Full street VRP for every decision | KILLED; Oracle | 81.9 M route-days/season vs 1.05 ms budget |
| H-B2-1B | Continuous approx. + explicit ceil counts | SUPPORTED, amended | E109 reproduced; adjacency (KA-25) |
| H-B2-1C | Telematics τ + insertion/removal (third) | SUPPORTED T1 | Sequence-exact boundaries; accuracy test T-R2 |
| H-B2-1D | Kernel typed by service line (third) | SUPPORTED | Arc / node / cycle; roll-off needs no VRP |
| H-B2-2A | Weibull/renewal age replacement | WEAKENED | c_f is fleet state: T* 4,015 vs 2,300 h (KA-30) |
| H-B2-2B | Condition-based maintenance | OPEN (M3+) | Warning→failure linkage missing (DR1:517) |
| H-B2-2C | Fleet as service reliability (third) | SUPPORTED | E112 → 55; 95% service → 58; life 12→7 yr |
| H-B2-3A | Labour = soft $/h cost rate | KILLED | 14 h window and crew clauses flip decisions |
| H-B2-3B | Individual driver scorecards | KILLED | No in-scope decision needs person grain |
| H-B2-3C | Cohorts + rule packs + exposure ledger (third) | SUPPORTED | CFOI 37.4/100k, CI [26.2, 51.8] (KA-37) |
| H-B2-4A | Static E118 break-even suffices | WEAKENED | 15 min queue: BE 36.1→51.1 min (KA-27) |
| H-B2-4B | DES of scale/tipping floor by default | KILLED; T2 | Adds cost, not flips (T-X2 = 0.5) |
| H-B2-4C | Hour-of-day fluid queue (third) | SUPPORTED | M/M/1 2.25 min vs fluid 15 min; $431k/yr |
| H-B2-4D | Rail/flow control as contract + legal nodes (third) | SUPPORTED | Take-or-pay, destination predicates |
| H-B2-5A | Joint slate per feed × throughput | T0 yes; capex KILLED | No row for an added unit |
| H-B2-5B | Partition network per unit operation | SUPPORTED (1 unit) | ECS NPV +$656k → −$75k at 90→75% (KA-33) |
| H-B2-5C | Contract-and-quality-first node (third) | SUPPORTED default | Fee outcome flips on structure (KA-34) |
| H-B2-5D | Physics-first separation (fs-em, DEM) | KILLED v1 | E054: no DEM; fs-em planar only |
| H-B2-6A | Three-way match; metric = flags | KILLED as metric | Same flags: +$45k or −$130k year 1 (KA-35) |
| H-B2-6B | Shadow re-rating (expected invoice) | SUPPORTED component | Needed for rate and escalator errors |
| H-B2-6C | Bidirectional funnel + holdout (third) | SUPPORTED core | Cash collected (E137); fee suits (W4) |
| H-B2-6D | Cost-to-serve engine as core | WEAKENED | Same join; churn needs a ROUTE-02 witness |

## 1. Hypotheses by sub-question

### 1.1 The route-day and marginal stop economics

**Decisions:** D1 price a new stop; D2 accept or exit a contract; D3 rebalance; D4 add or remove a truck (E138).

**Discontinuities:** dumps `m = ceil(W/P)` with `P = min(W_legal − tare, V_body·ρ_state)` (E504); overtime; a
truck-day once the shift cap binds (agreement, policy or the 14 h window, W6); gate and scale queues.

**H-B2-1A · Full street-network VRP for every decision** (`origin:binary`)
- **Mechanism.** Re-solve a capacitated VRP/CARP per decision; marginal cost = VRP(with) − VRP(without).
- **Prediction.** Ranks stop prices and trucks best.
- **Falsifier.** Solver noise exceeds a stop's cost, or cost per route-day is > 10× GATE-ROUTE-03.
- **Refuter-first.**
  - 4,096 worlds × 250 days × 80 routes = 81.92 M route-days per season. 12 P-cores × 2 h = 86,400 core-s gives
    1.05 ms each; a 1,000-stop metaheuristic takes seconds [U], 10³–10⁵× over.
  - A 0.5% run-to-run spread [ASSUMED, U] on 480 min is 2.4 min, about half a 5-min stop.
  - E136: VRP output is bounded by its duration inputs. E110: measure hours, overtime and trucks, not score.
  - In its favour: only a redesign concentrates dispersed savings (KA-25).
- **Verdict.** KILLED as the kernel. It stays the `oracle`-closure reference for redesign and GATE-ROUTE-02.
- **Confidence.** The compute arithmetic is decisive; the noise figure is [U] (T-R2).

**H-B2-1B · Continuous approximation + explicit discrete counts** (`origin:binary`)
- **Mechanism.** `T = t_fix + n·τ + k√(nA)/v + m·(T_dump + W_q) + exceptions`, with `m = ceil(W/P)`, overtime =
  `max(0, T − T_reg)`, and routes packed under the cap.
- **Prediction.** Reproduces E109 and E112; ranks D1/D2 at contract horizon.
- **Falsifier.** In some D4 case, aggregate repacking removes a truck that same-day adjacency forbids.
- **Refuter-first.** Found in KA-WST-25. Twelve routes of 8.64 h under a 10 h cap leave 1.36 h slack each; removing
  one route needs 9.14 h absorbed.

  | Packing model | Slack reachable | Trucks removed |
  |---|---|---|
  | Aggregate (103.68 h / 10 h = 10.37 → 11 routes) | all | 1 |
  | River split (two same-day components of 6) | 5 × 1.36 = 6.80 h | 0 |
  | One-hop ring | 2.72 h | 0 (too pessimistic) |
  | Multi-hop ring | 14.96 h | 1 |

  k depends on the road network and zone shape [U] and is calibrated per territory.
- **Verdict.** SUPPORTED as T0, with an adjacency graph and slack max-flow removal (ADR-ROUTE-02).
- **Confidence.** Exact arithmetic.

**H-B2-1C · Telematics-learned τ and travel + insertion/removal** (`origin:third_alternative`)
- **Mechanism.** Learn τ per stop class (lift, walk, P(blocked), left-side/backing) and link times from GPS. Price a
  stop by its cheapest insertion into actual same-day sequences and an exit by its removal delta, re-checking the
  dump, overtime and cap boundaries.
- **Prediction.** Within ±2 min/stop of the Oracle at ≤ 1 ms. It sees the E110 hidden constraints CA averages away.
- **Falsifier.** Error > 2 min on > 20% of benchmark stops, or τ drifts within DR1's 6–8 week baseline
  (DR1:471).
- **Refuter-first.** Telematics are private (E222), so Sim needs a sealed duration generator and its fidelity is
  the risk. Insertion is myopic, but its bias is upward, which is conservative for pricing.
- **Verdict.** SUPPORTED as T1 (Shadow, FP-2) and as the Sim operational kernel. Accuracy OPEN (T-R2, 11.3).
- **Confidence.** Mechanism sound; error bound untested.

**H-B2-1D · Kernel typed by service line** (`origin:third_alternative`)
- **Mechanism.**
  - Residential ASL = arc density: a cart on a serviced street costs only its lift seconds.
  - Commercial FEL = node CA + insertion.
  - Roll-off = cycle packing (yard→box→disposal→box) into driver-days; no VRP.
- **Falsifier.** One functional form fits all three lines' route-hours equally well.
- **Refuter-first.** It may be over-engineering. But E108 and DR1:87–93 already use different units per line, and
  roll-off is set by box turns and the payload cap (DR1:608).
- **Verdict.** SUPPORTED, as the structure of ADR-ROUTE-01.

**Weight vs volume (E504), KA-WST-23.**
- A 28 yd³ ASL (Maui spec, E111) with tare 33,000 lb and gross 58,000 lb [ASSUMED] has a 12.5 st legal payload.
- In-truck density 500 / 800 / 950 lb/yd³ gives 7.0 V / 11.2 V / 12.5 W st (V = volume binds, W = weight binds).
  A 20 st day needs 3 / 2 / 2 dumps.
- Lightweighting (DR1:440) moves 800 → 720 lb/yd³ and 20 → 18 st: still 2 dumps; only tip cost falls.
- So per-ton pricing under-recovers cost on volume-bound streams.

**Marginal stop with a discontinuity.**
- KA-WST-22 (DR1:97: $110/h, $38/lift, 0.15 t, $60/t): same street 5 min = +$19.83; 20 min detour = −$7.67;
  forcing a 45 min dump = −$62.67.
- KA-WST-24 (P = 9.0 st), the same stop's dump cost:
  - amortized: 0.15/9 × 0.75 h × $110 = $1.375/lift;
  - at a deterministic boundary (μ 8.9 st): $82.50;
  - with daily σ 0.72 st: $6.84 at μ 8.9 and $3.01 at μ 8.0.

| Decision | Kernel | Flips on |
|---|---|---|
| D1 new stop | 1C insertion + 1B boundary expectation | Boundary distance and daily σ |
| D2 contract | 1C removal + 1B + adjacency max-flow | Whether exit frees a route-day |
| D3 rebalance | 1C on sequences | Sequence boundaries, queue windows |
| D4 truck ± | 1B + SlackFlowWitness; 1A confirms redesign | Same-day topology (KA-25) |

### 1.2 Fleet: sizing, maintenance, energy

**H-B2-2A · Weibull/renewal age replacement per component** (`origin:binary`)
- **Mechanism.** Fit Weibull(β, η) per family (hydraulic pump, packer, brakes) on PTO hours. Choose T* to minimize
  `[c_p R(T) + c_f F(T)] / ∫₀ᵀ R`.
- **Falsifier.** β ≈ 1, or no linked failures.
- **Refuter-first.** KA-WST-30 (β 2.5, η 4,000 h, c_p $4k):
  - with a spare available (c_f $7k), T* ≈ 4,015 h and saves 4.3% vs run-to-failure;
  - with no spare (c_f $15k: rental, overtime, missed route), T* = 2,300 h and saves 29.0%;
  - using 4,015 h when c_f is really $15k costs +17.2%; at β 1.1, PM never pays.
  - So c_f belongs to the spare state, not the part. Work orders rarely separate warning from failure
    (DR1:517).
- **Verdict.** WEAKENED. Valid only inside 2C with linked events (T-F2 = 0.75).

**H-B2-2B · Condition-based maintenance** (`origin:binary`)
- **Mechanism.** Fault codes, PTO cycles and oil analysis trigger work.
- **Falsifier.** Indicator lead time is shorter than parts and shop lead time, or false alarms cost more than they
  save.
- **Refuter-first.** DR1 says start with deterministic PM compliance and fault rules. Sim needs only two-state
  hidden degradation.
- **Verdict.** OPEN: a Shadow lever at M3+. Fail-closed: PM compliance only.

**H-B2-2C · Fleet as a service-reliability system** (`origin:third_alternative`)
- **Mechanism.**
  - Size by k-of-N availability at a service level, plus a rental option.
  - Road-call cost is conditional on the spare pool at failure.
  - PM interval and spares are set jointly.
  - Replacement by EAC with a downtime term.
- **Prediction.**
  - E112: 50/0.92 = 54.35 → 55. At availability 0.92 [ASSUMED, i.i.d.], P(≥ 50 | 55) = 0.724; 95% service
    needs 58 (KA-WST-21).
  - A $457k ASL's economic life goes 12 → 7 yr with downtime (KA-WST-31), bracketing DR1's 8–10 yr assumption.
- **Falsifier.** Failures are independent and rentals are instant and cheap.
- **Refuter-first.** Correlated failures widen the gap, and ASL/FEL rentals are thin [U]. E112 is stated as a
  minimum (DR1:135): bounded, not refuted.
- **Verdict.** SUPPORTED. It flips spare count, PM interval and replacement age (T-F1 = 24).

**TCO (KA-WST-32).**
- The CNG premium is Columbus $458k − Islip diesel $354k = $104k (E111; not like-for-like, AN-B2-03). At 10 yr, 7%
  and 8,500 DGE/yr [ASSUMED] it needs a spread ≥ $1.742/DGE.
- The AFDC $1.36 spread (W7) gives NPV −$22.8k. Adding attributes ($8/MMBtu, E130, × 0.1385 MMBtu/DGE [U] =
  $1.108) gives +$43.3k. The sign rides on the spread path and single attribution (PX-WST-16).
- EV is first a per-route energy predicate (Fresno failed it, DR1:147; REF-842). E221 diesel is retail, not a
  contract price.

### 1.3 Labour and safety (no personal data)

**H-B2-3A · Labour as a soft cost rate (loaded $/h + overtime)** (`origin:binary`)
- **Falsifier.** A hard rule flips a decision. Found three:
  - release within 14 h with ≥ 10 h off (W6);
  - crew-minimum clauses can bar a one-person ASL [U, per agreement];
  - holiday slide weeks press the 60/70-h limits [U, 395.3(b) not fetched].
- **Verdict.** KILLED (INV-P6; mining G-PUSH-1, plan line 3742).

**H-B2-3B · Individual driver scorecards and fatigue analytics from cameras (E134)** (`origin:binary`)
- **Falsifier.** An FL-1..FL-7 decision needing person grain. None found: crew, overtime, turnover and exposure all
  work on cohorts.
- **Verdict.** KILLED. This is mining's banned H6.4a (plan lines 3722–3723); operator data stays in the operator's
  store (E222).

**H-B2-3C · Cohorts + rule packs + exposure ledger + contingent pension claims** (`origin:third_alternative`)
- **Mechanism.**
  - Headcount by district × role × tenure band with separation hazards (cells < 5 suppressed).
  - Rule packs for HOS, overtime, minimum crew and route bidding.
  - Exposure task-hours (manual lifts, riding, backing, dark hours) as a hard budget and reported rate.
  - A new-driver τ multiplier feeds 1C.
  - Multiemployer withdrawal liability [U: ERISA] is a contingent claim on district exit, divestiture or
    decertification.
- **Prediction.** KA-WST-38: ASL conversion saves a helper at $67.1k/yr loaded (OEWS median $49,690 × 1.35
  [ASSUMED]). Payback is 0.75 yr with existing carts or 5.2 yr with 5,000 new carts at $60 [U]; a crew clause
  overrides both.
- **Falsifier.** A decision needs a quantity not holdable at cohort grain.
- **Refuter-first.**
  - CFOI refuse collectors: 37.4/100k FTE in 2024 (36 deaths, rank 5); 41.4 in 2023 (rank 4); 22.6 in 2022
    (rank 7) (W1, W3).
  - The 2024 Poisson 95% CI is [26.2, 51.8] (KA-WST-37), so rank moves are noise. The ledger reports intervals,
    never ranks.
  - The FTE base differs from OEWS employment (AN-B2-01).
- **Verdict.** SUPPORTED. Turnover cost stays an operator claim (OPEN-LABOR-2).

### 1.4 Transfer, long haul and rail

**H-B2-4A · The static E118 break-even suffices** (`origin:binary`)
- **Refuter-first.** KA-WST-26/27 reproduce DR1:212–229 and 592–602: direct $68.4167/t vs transfer $61.9167/t
  (save $6.50/t), break-even 36.087 min. A 15 min tipping-floor queue gives $64.7917/t and break-even 51.087 min. A
  20 t trailer (not 24 t) lifts line-haul $12.0833 → $14.50/t, flipping the 45-min case from +$1.71 to −$0.71.
  DR1:602 concedes discrete truck effects.
- **Verdict.** WEAKENED. A screen only.

**H-B2-4B · DES of scale house and tipping floor by default** (`origin:binary`)
- **Falsifier.** Fluid or closed-form models rank the same actions at ρ < 0.85 and for staggering.
- **Refuter-first.** DES needs the same private ticket timestamps (E222). Bays, floor area and loaders are design
  questions.
- **Verdict.** KILLED as default (T-X2 = 0.5); T2 for station design.

**H-B2-4C · Hour-of-day fluid queue + trip counts + payload distribution** (`origin:third_alternative`)
- **Mechanism.** `dQ/dt = λ(t) − μ`, floored at 0, with λ(t) from ticket timestamps. M/G/c off-peak only. Trailer
  payload is a distribution, with line-haul cost ∝ 1/P. Collection-side effects go through ROUTE-02.
- **Prediction (KA-WST-28/29).**
  - 60 trucks arrive in one hour at μ 40/h: average wait 15 min, maximum 30 min. Staggering half saves 15
    truck-h/day × $115 × 250 = $431,250/yr.
  - Stationary M/M/1 at the daily mean (24/h) predicts 2.25 min and zero staggering value. That flips the decision.
  - P-K: 2.8125 min at ρ 0.75; 8.4375 min at ρ 0.90.
- **Falsifier.** Hourly peak factor < 1.2.
- **Verdict.** SUPPORTED: the decision-relevant fidelity for disposal-trip scheduling (E135 #2).

**H-B2-4D · Rail, long haul and flow control as contract and legal nodes** (`origin:third_alternative`)
- **Mechanism.**
  - Rail (Seattle→Columbia Ridge, E117, E127) = rate + take-or-pay + slots + container inventory (cycle days ×
    daily tons ÷ container payload).
  - Flow control is a parcel destination predicate. Carbone (1994) struck private-facility flow control; United
    Haulers (2007) upheld public-facility flow control [U, not fetched].
- **Falsifier.** A rail decision flips on train physics rather than on terms or containers.
- **Refuter-first.** None found in DR1 or R3. Rail terms are private [U]; they become sealed A/B/C-graded
  parameters.
- **Verdict.** SUPPORTED; amends §S7.5 (SPINE-CONFLICT 4).

### 1.5 MRF and scrap

**H-B2-5A · Joint slate per feed class × throughput regime (aggregates ADR-PLANT-01)** (`origin:binary`)
- **Falsifier.** A capital decision depends on a unit the slate never observed.
- **Refuter-first.** KA-WST-33: 60 kt/yr, Al 1% [ASSUMED], $650k capex, 7 yr at 8%.
  - An ECS lifting Al recovery from 60% to 90% at design burden: NPV +$655,758.
  - At the 75% the line's real burden allows: −$75,217.
  - A pre-ECS slate has no ECS row. Aggregates killed the fixed yield matrix for this reason (plan line 3094).
- **Verdict.** SUPPORTED at T0 for operations and contracts; KILLED for unit capex.

**H-B2-5B · Calibrated partition network per unit operation** (`origin:binary`)
- **Mechanism.** Material → output coefficients per unit (screen, magnet, ECS, optical, ballistic, robot, manual
  QC), conditioned on burden depth (t/h per belt width) and size/shape class, each unit with a capacity.
- **Prediction.** It ranks ECS additions and shows a robot adds nothing while the baler binds. The E303 eddy index
  (Al 13 > Cu 6.6 > brass 1.8 > SS 0.2) is an ordinal prior on ECS rows; cold-worked 304 splits ferrous/non-ferrous.
- **Falsifier.** Rows are not identifiable from bale weights and residue/inbound audits.
- **Refuter-first.**
  - Throughput and residue are private (E222); RIMOM's 421 MRFs carry no throughput (E218).
  - A full line has K × M × O unknowns, far more than its audits.
  - One added unit needs only its own row (vendor trial + audits).
- **Verdict.** SUPPORTED for single-unit capex at T1. Full-line calibration OPEN (T-M1, 5.3).

**H-B2-5C · Contract-and-quality-first MRF node** (`origin:third_alternative`)
- **Mechanism.** Custody identity: inbound = bales + residue + Δinventory + signed moisture/loss (INV-P9), with
  audit composition claims on it. Economics come from the contract (E129: fee, ACR share, floor, contamination
  clause), bale acceptance and sealed price paths. Physics enters only as one evaluated unit's delta.
- **Prediction (KA-WST-34).**
  - Basket ACR is $69.215/t inbound with 22.3% residue. Shares are ASSUMED; T3 prices from R3: OCC $93, mixed
    $37.5, PET 2.64¢/lb, HDPE-n 41.25¢/lb.
  - Fixed $70/t fee: the MRF keeps commodities; margin $30.84/t, falling to $10.84 at −$20 ACR.
  - Cost-plus with an ACR credit: margin fixed at $10 and the city absorbs all $20.
  - Same physics, opposite risk owner.
- **Falsifier.** A contract decision flips with partition calibration at a fixed audited composition.
- **Verdict.** SUPPORTED as the M1 MRF default.

**H-B2-5D · Physics-first separation (fs-em trajectories, DEM screens)** (`origin:binary`)
- **Refuter-first.** No DEM (E054). fs-em is planar at L2 with no rotor force (R1 §5, UA-FSIM-W11). No decision
  above flips on trajectories.
- **Verdict.** KILLED for v1 (T-M2 = 0.08); W11 stays an ask.

**Scrap.**
- **Grades** are ReMA name ids only (HMS, P&S, busheling, shredded, Zorba, Twitch, Taldon, Barley, Birch, Honey).
- **Indices.** PPIs are index points, not $/t: WPU1012 593.620, WPU102301 1022.477, WPU102302 436.849 (Oct 2026p,
  E220). Sales settle at a T4 buyer index − discount ± grade terms − freight. That needs licensed values, else
  PPI-escalated anchors with a tracking-error claim (REF-145).
- **Quality claims are custody events:** seller vs buyer scale, % deductions, downgrade, or rejection (custody
  returns).
- **White goods.** Refrigerant recovery (CAA §608 [U: 40 CFR 82.155–156]) is a hard predicate (REF-846).
- **Cu/Al premiums** are segregation value (#1 vs #2 Cu; clean Al vs Zorba). Floor picking at transfer or landfill
  pays when premium × tons > labour + contamination risk. Airspace credit for dense metal is small.

| Decision | Flips with | Does not flip with |
|---|---|---|
| Add ECS | ECS row conditional on burden depth (5B) | Full-line calibration; fs-em |
| Add robot | Line-balance capacities (5B) + labour rule pack | Slate (5A) |
| Renegotiate fee | Contract + audited composition + price paths (5C) | Partitions |
| Bale-sale cadence | Truckload minima, storage, paper moisture, pricing window | Price forecasting (martingale) |

### 1.6 Customers and revenue assurance (E135 #1, E137)

**H-B2-6A · Three-way match (contract ↔ evidence ↔ invoice); metric = flags** (`origin:binary`)
- **Refuter-first.** KA-WST-35 ($50M operator): 0.75% valid and collected gives year 1 +$45k and steady state
  +$295k (E137). 2% flagged × 20% surviving gives −$130k and +$120k.
- **Verdict.** KILLED as a metric; the join survives.

**H-B2-6B · Shadow re-rating engine (the expected invoice)** (`origin:binary`)
- **Mechanism.** Rebuild each invoice from extracted terms (rate table, escalator date, surcharge clause) and
  evidence; diff it against the bill.
- **Falsifier.** Extraction coverage is too low to re-rate most revenue.
- **Refuter-first.** E136: LLM extraction + deterministic rules; coverage unmeasured.
- **Verdict.** SUPPORTED as a component (OPEN-CUST-1; T-C3 = 1.33, deferred).

**H-B2-6C · Bidirectional recovery-funnel ledger on incremental cash** (`origin:third_alternative`)
- **Mechanism.** Each leakage is a typed claim, CustomerOwes or OperatorOwes (over-billing kinds mandatory),
  moving Detected → Valid → Billable → Billed → Disputed → Collected | Credited | Refunded | WrittenOff. Score =
  collected − credits/refunds caused − handling − attributable churn, against a randomized holdout.
- **Prediction.** Survival, not detection, sets ROI (KA-35). Fee class actions recur (settled: Waste Industries,
  Advanced Disposal, WCA; Republic suits allege fees unrelated to fuel cost, W4), so a one-sided under-billing
  hunter adds legal exposure.
- **Falsifier.** Survival is stable and near 1.
- **Verdict.** SUPPORTED as the core (T-C1 = 12.5; T-C2 = 2.5).

**H-B2-6D · Cost-to-serve and repricing engine as the core** (`origin:binary`)
- **Refuter-first.** E116: +8% price with 4% churn gives +3.68% revenue (KA-36). The profit sign depends on whether
  churn frees a route-day (a ROUTE-02 witness), which is less cash-measurable than 6C (E016).
- **Verdict.** WEAKENED as the core; it is the second consumer of the same join.

**Surcharges.** A fee needs clause authority, an index with base and step table (e.g. EIA diesel) and
cost-relation evidence. E115 shows surcharges falling with fuel; decompose base, surcharge, service, volume and mix
(DR1:160–168).

### 1.7 Discriminating tests (score = MC·F·OV / C·A·IR, 1–5 scales; advance if ≥ 2.0)

| Test | Discriminates | MC F OV | C A IR | Score | Advance |
|---|---|---|---|---|---|
| T-R1 boundary vector vs realized dumps (Replay) | 1B vs 1C | 4 5 4 | 2 2 3 | 6.67 | M2 |
| T-R2 insertion vs Oracle VRP, 200 synthetic instances | 1A vs 1C | 3 5 3 | 2 1 2 | 11.25 | M1 |
| T-R3 aggregate vs adjacency max-flow, synthetic | 1B forms | 4 5 4 | 1 1 1 | 80.0 | M0 |
| T-F1 k-of-N vs E112, correlated failures (Sim) | 2C | 4 4 3 | 1 2 1 | 24.0 | M1 |
| T-F2 Weibull on linked work orders | 2A vs 2B | 3 3 3 | 3 4 3 | 0.75 | no |
| T-F3 EV route energy from telematics | FLEET-03 | 3 4 3 | 3 2 3 | 2.00 | M3 |
| T-L1 PII schema scan + cohort suppression | 3C | 2 5 3 | 1 1 1 | 30.0 | M0 |
| T-X1 fluid vs stationary on ticket timestamps | 4C vs 4A | 4 4 4 | 2 2 3 | 5.33 | M2 |
| T-X2 DES vs fluid at ρ ≥ 0.85 | 4B | 2 3 2 | 4 2 3 | 0.50 | no |
| T-M1 partition identifiability from audits | 5B vs 5C | 4 4 4 | 2 3 2 | 5.33 | M2 |
| T-M2 fs-em ECS trajectories | 5D | 1 3 2 | 5 3 5 | 0.08 | no |
| T-C1 synthetic leakage injected into Replay | 6C | 4 5 5 | 2 2 2 | 12.5 | M1 |
| T-C2 operator-run holdout on flagged accounts | 6C vs 6A | 5 4 4 | 4 2 4 | 2.50 | M3 |
| T-C3 clause-extraction precision | 6B | 3 4 3 | 3 3 3 | 1.33 | no (M2) |

## 2. Design consequences

### 2.1 ADRs

- **ADR-ROUTE-01 · Service-line-typed kernel; VRP Oracle-only.** Arc density (residential), node CA + insertion
  (commercial), cycle packing (roll-off). T0 = closed forms with `ceil` counts; T1 = learned τ + insertion/removal.
  *Why:* 1A fails the budget and is noisy per stop; plain CA misprices boundary stops.
- **ADR-ROUTE-02 · Truck removal needs a SlackFlowWitness:** same-day adjacency max-flow, net of per-hop overhead,
  absorbs the removed hours under the cap. *Why:* KA-25; E138's sign hinges on it.
- **ADR-ROUTE-03 · Marginal quote = boundary-conditioned expectation** (E[Δdumps], E[ΔOT], P(truck-day), regime,
  BoundaryVector). Average cost is shown, never priced. *Why:* KA-24 ($1.375 vs $82.50 vs $6.84, one stop).
- **ADR-ROUTE-04 · Payload = min(legal, volume × density at a named state)**, binding side reported. *Why:* KA-23.
- **ADR-FLEET-01 · Size by service level;** E112 is the lower bound; explicit spare denominator; rental option.
  *Why:* KA-20/21.
- **ADR-FLEET-02 · State-dependent failure consequence;** PM, spares and replacement age set jointly; Weibull only
  with linked failures. *Why:* KA-30/31.
- **ADR-FLEET-03 · Powertrain:** sealed stochastic fuel spread; attributes counted once (gas project unless a
  counterfactual shows the fleet enables them); EV per-route energy predicate first. *Why:* KA-32.
- **ADR-LABOR-01 · Hard rule packs; cohort grain** (district × role × tenure, opaque tokens, cells < 5
  suppressed). *Why:* 3A/3B killed; mining §19.1.
- **ADR-LABOR-02 · Exposure is a budget, not a price.** Workers' comp premiums are cash; risk never offsets cash.
  Withdrawal liability is a contingent contract claim (F1-safe). *Why:* INV-P6; KA-37.
- **ADR-XFER-01 · Transfer = E118 + queue + payload distribution + ROUTE-02 truck effects.** *Why:* KA-26/27.
- **ADR-XFER-02 · Queue ladder:** T0 hour-of-day fluid from tickets; M/G/c sizing at ρ < 0.85; DES T2 design only.
  *Why:* KA-28/29.
- **ADR-XFER-03 · Rail/long haul are contract nodes** (rate, take-or-pay, containers, slots); flow control and
  franchise exclusivity are destination predicates. *Why:* 4D; INV-P6.
- **ADR-MRF-01 · M1 MRF = custody balance + audit claims + contract;** partition rows only for an evaluated unit,
  burden-conditioned, with capacity. *Why:* 5A/5B/5C.
- **ADR-MRF-02 · Fee contracts are typed cash formulas over sealed price paths;** no timing credit without a
  registered forecast (INV-P4). *Why:* KA-34; PX-15.
- **ADR-SCRAP-01 · A scrap sale is a two-scale custody transfer;** deductions, downgrades and rejections are custody
  events; indices are `market-index-link` ids, with T4 values only under operator licence. *Why:* E220; R1 §4.1.
- **ADR-SCRAP-02 · Refrigerant recovery precedes any white-goods move.**
- **ADR-CUST-01 · Revenue assurance = bidirectional match + recovery funnel,** scored on incremental collected cash
  vs a holdout. *Why:* KA-35; E137; W4.
- **ADR-CUST-02 · No fee computed, recommended or counted without clause + index + formula.** *Why:* W4; INV-P6.

### 2.2 Types and interfaces (DESIGN; `fwaste-collect`, `fwaste-disposal::{transfer,mrf,scrap}`)

```rust
pub enum ServiceLine { ResidentialArc, CommercialNode, RollOffCycle }
pub enum PayloadBinding { LegalWeight, BodyVolume }
pub struct PayloadLimit { pub vehicle: VehicleRevId, pub stream: StreamClassId, pub season: SeasonKey,
    pub legal: Claim<CustodyMass>,             // W_legal − tare under a WeightRuleRevision
    pub body: Claim<Qty>, pub density: Claim<DensityAt>, pub binding: PayloadBinding } // DensityAt names state
pub struct BoundaryVector { pub tons_to_dump: Claim<Qty>, pub min_to_ot: Claim<Qty>,
    pub min_to_cap: Claim<Qty>, pub daily_sd: Claim<Qty> }
pub enum MarginalRegime { Slack, DumpCrossing, OvertimeCrossing, TruckDayCrossing }
pub struct MarginalStopQuote { pub insertion: Claim<Qty>, pub e_dumps: Claim<f64>, pub e_ot: Claim<Qty>,
    pub p_truck_day: Claim<f64>, pub mode: MarginalRegime, pub boundary: BoundaryVector,
    pub contribution: Claim<MoneyRange>, pub average_cost_display_only: Money }
pub struct SlackFlowWitness { pub removed: RouteId, pub demand: Qty, pub day: ServiceDay,
    pub flows: Vec<(RouteId, RouteId, Qty)>, pub max_flow: Qty, pub rules: LaborRulePackRef, pub feasible: bool }
pub enum SpareDenominator { OfTotalFleet, OfActiveRoutes }
pub struct FleetSizing { pub peak_routes: u32, pub spare: (f64, SpareDenominator),
    pub availability: Claim<f64>, pub service_level: f64, pub rental: Option<RentalOptionRef> }
pub struct LaborRulePack { pub jurisdiction: JurisdictionId, pub hos: Option<HosRuleRef>,
    pub overtime: OvertimeRuleRef, pub agreement: Option<AgreementRuleRef>, pub min_crew: Option<u8>,
    pub valid: TemporalStamp }
pub struct CohortCell { pub district: DistrictId, pub role: Role, pub tenure: TenureBand,
    pub headcount: u32, pub separations: u32 }     // suppressed when headcount < 5
pub struct ExposureRow { pub task: TaskClass, pub hours: Qty, pub events: u32, pub support: SupportSpec }
pub enum QueueModel { FluidHourOfDay { arrivals: ArrivalProfileRef, mu: Claim<f64> },
    Mgc { lambda: f64, es: Qty, cv: f64, c: u8 }, Des(DesConfigRef) }
pub struct RailContract { pub rate: RateClauseRef, pub take_or_pay: TakeOrPay,
    pub container_cycle_days: Claim<f64>, pub slots: SlotScheduleRef }
pub struct FlowControlRule { pub origin: JurisdictionId, pub allowed: Vec<FacilityId>,
    pub authority: Citation, pub valid: TemporalStamp }
pub struct MrfBalance { pub inbound: Vec<TicketRef>, pub bales: Vec<BaleLotRef>, pub residue: Vec<TicketRef>,
    pub inventory_delta: SignedCustodyMass, pub moisture_loss: SignedCustodyMass } // exact; never plugged
pub struct PartitionRow { pub unit: UnitOpId, pub material: MaterialClass,
    pub to: Vec<(OutputId, Claim<f64>)>, pub support: PartitionSupport, pub capacity: Claim<Qty> }
pub struct ProcessingFeeContract { pub base_fee: RateClauseRef, pub acr_share: Option<AcrShareClause>,
    pub floor: Option<Money>, pub contamination: Option<ContaminationClause>, pub links: Vec<MarketIndexLink> }
pub enum SaleOutcome { Accepted, Downgraded(GradeId), Rejected { returned: CustodyTransferRef } }
pub struct ScrapSale { pub lot: ParcelId, pub grade: GradeId, pub seller_wt: CustodyMass,
    pub buyer_wt: Option<CustodyMass>, pub index: MarketIndexLink, pub deductions: Vec<Deduction>,
    pub outcome: SaleOutcome }
pub enum Direction { CustomerOwes, OperatorOwes }
pub enum LeakageKind { ServedNotBilled, BilledNotServed, WrongRate, EscalatorMissed, EscalatorOverapplied,
    SurchargeUnauthorised, ExtraLiftUnbilled, OverweightUnbilled, ServiceAfterCancel, DuplicateCredit,
    ContaminationFee }
pub enum FunnelState { Detected, Valid, Billable, Billed, Disputed, Collected, Credited, Refunded,
    WrittenOff, Expired }
pub struct MatchRow { pub obligation: ServiceObligationRef, pub evidence: Vec<ServiceEvidenceRef>,
    pub invoice: Vec<InvoiceLineRef>, pub cash: Vec<ReceiptRef> }  // many-to-many, tolerance-typed
pub struct LeakageClaim { pub account: AccountToken, pub kind: LeakageKind, pub dir: Direction,
    pub clause: Option<ClauseRef>, pub evidence: Vec<ServiceEvidenceRef>, pub amount: Claim<Money>,
    pub state: FunnelState, pub arm: HoldoutArm }
```

Lift weights are method-bound claims allocated from the load ticket. Only the ticket is custody (INV-P9).

### 2.3 Invariants and guards

- **INV-ROUTE-1.** No removal of a route, truck or driver without a SlackFlowWitness (G-SLACKFLOW-1).
- **INV-ROUTE-2.** A payload carries both bases and the binding side. A density names its state.
- **INV-ROUTE-3.** A quote carries its regime and BoundaryVector. Average cost never prices (G-BOUNDARY-1).
- **INV-FLEET-1.** A spare fraction names its denominator.
- **INV-FLEET-2.** Deferred PM and component condition enter the terminal mark at sealed replacement cost.
- **INV-LABOR-1.** No name, licence, address or free-text personnel field. Opaque tokens; cells < 5 suppressed
  (G-COHORT-1).
- **INV-LABOR-2.** Exposure is a constraint plus a reported rate, never dollars in an objective.
- **INV-XFER-1.** A stationary queue is out of domain at ρ ≥ 0.85 or an hourly peak factor ≥ 1.2.
- **INV-MRF-1.** inbound = bales + residue + Δinv + moisture/loss in exact `CustodyMass`. The residual is reported,
  never plugged.
- **INV-MRF-2.** Partition rows sum to 1 per material and are used only within their burden/size support.
- **INV-CUST-1.** Matching reports both directions.
- **INV-CUST-2.** Money counts only once `Collected`, net of the credits and refunds it caused.
- **INV-CUST-3.** No fee without clause, index and formula (G-FEE-1).

### 2.4 Refusals (`FWASTE-REF-nnn`; B2 ranges 140–169, 840–879)

| Code | Condition | Exit | Next action |
|---|---|---|---|
| 140 | Payload lacks weight or volume basis | 3 | Weight rule + body + density state |
| 141 | tons↔yd³ via a density with no named state | 3 | Name loose/cart/in-truck/baled/in-place |
| 142 | Stop priced from average cost | 3 | `fwaste route quote-stop` |
| 143 | Spare fraction denominator ambiguous | 2 | OfTotalFleet or OfActiveRoutes |
| 144 | Fee without clause, index or formula | 3 | Attach a ClauseRef or drop the fee |
| 145 | Settlement needs an unlicensed T4 index | 3 | Licensed values, or PPI band (exit 4) |
| 146 | Mass balance not exact, or plugged | 8 | Post the signed residual account |
| 147 | Partition row outside its support | 3 | Evidence request: trial at that burden |
| 148 | Leakage counted before `Collected` | 3 | Report as `Unrealized` |
| 149 | Injury exposure priced against cash | 7 | Restate as a hard budget |
| 150 | Personal identifier in labour/customer data | 7 | Tokenise; suppress cells < 5 |
| 151 | Removal without a SlackFlowWitness | 3 | `fwaste route remove-check` |
| 152 | Stationary queue out of domain | 4 | Use FluidHourOfDay |
| 153 | Attribute counted in two decisions | 3 | Assign one owner decision |
| 154 | Rail/long haul without take-or-pay terms | 3 | Terms or a graded assumption |
| 155 | Assurance score omits OperatorOwes | 8 | Score both directions |
| 840 | Route-day over cap/14 h window/agreement | 3 | Split, or add a truck-day |
| 841 | Dispatch above legal payload | 7 | Trim; add a dump trip |
| 842 | EV route energy infeasible | 3 | Other powertrain or charge plan |
| 843 | Parcel routed against flow control | 7 | Allowed destination only |
| 844 | Trailer gross or axle overweight | 7 | Reload to legal payload |
| 845 | Transfer intake above permitted daily tons | 7 | Divert or hold |
| 846 | White goods without refrigerant evidence | 7 | Recover, or attach verification |
| 847 | Crew below agreement minimum | 7 | Staff to the clause |
| 848 | Spare pool below service-level guard | 4 | Rent, add a spare, or accept stated risk |
| 849 | Vehicle past an inspection or PM hold | 7 | Out of service until released |

### 2.5 Verbs (`fwaste <noun> <verb>`)

| Noun | Verbs |
|---|---|
| `route` | `quote-stop`, `rebalance`, `remove-check`, `payload` |
| `fleet` | `size`, `pm-plan`, `replace`, `tco` |
| `labor` | `check`, `exposure` |
| `xfer` | `breakeven`, `queue`, `rail` |
| `mrf` | `balance`, `evaluate-unit`, `contract` |
| `scrap` | `settle` |
| `assure` | `match`, `funnel` |
| `cust` | `profit` |

### 2.6 Gates and kills

- **GATE-ROUTE-01.** KA-21..25 reproduce to ±$0.01 and ±0.001 dumps.
- **GATE-ROUTE-02.** On ≥ 200 synthetic instances across three lines, |insertion − Oracle delta| has median ≤ 1.0
  min/stop and p90 ≤ 3.0 min.
- **GATE-ROUTE-03.** ≤ 1.05 ms per route-day (86,400 core-s ÷ 81.92 M).
- **GATE-FLEET-01.** KA-20, 21, 30, 31 and 32 are exact.
- **GATE-XFER-01.** KA-26..29 are exact.
- **GATE-MRF-01.** KA-39 closes in integer µg with residual 1,006,784,311,400 µg.
- **GATE-CUST-01.** KA-35 is exact, and Replay synthetic-leakage recall is ≥ 0.90 at precision ≥ 0.80 in both
  directions.
- **GATE-LABOR-01.** Zero personal fields; every cohort cell ≥ 5.

**Kills, each with a pre-named fallback:**
- **KILL-ROUTE-INSERT** (GATE-ROUTE-02 fails at M1). Fallback: per-territory offline Oracle insertion tables by stop
  class for D1/D2; the gym keeps widened CA bounds and refuses point quotes (exit 4).
- **KILL-MRF-PARTITION** (T-M1 cannot identify a row at the decision's tolerance). Fallback: slate + bounded
  ranges; unit decisions return `Indeterminate` with a vendor-trial evidence request.
- **KILL-CUST-HOLDOUT** (no operator holdout by M3). Fallback: matched pre/post tagged `contrast-only`;
  uncollected amounts stay `Unrealized`.

### 2.7 Known answers (KA-WST-20..39)

KA-22, 26 and 36 reproduce DR1/E-rows; the others use the ASSUMED inputs shown.

| KA | Inputs | Expected output |
|---|---|---|
| 20 | 50 peak routes, spare 8% | OfTotalFleet 54.348→55; OfActiveRoutes 54.0→54 |
| 21 | Availability 0.92 i.i.d., need 50 | P(≥50): N=55 0.7243; 57 0.9171; 58 0.9600 |
| 22 | DR1:97: $110/h, $38/lift, 0.15 t, $60/t | 5 min +$19.8333; 20 min −$7.6667; +45 min dump −$62.6667 |
| 23 | 28 yd³; tare 33,000 / gross 58,000 lb; 20 st | ρ 500/800/950 → 7.0 V / 11.2 V / 12.5 W st; dumps 3/2/2 |
| 24 | w 0.15, P 9.0 st, dump 45 min, $110/h | $1.375; μ 8.9 σ 0: $82.50; σ 0.72: $6.84; μ 8.0: $3.01 |
| 25 | 12 × 8.64 h; cap 10 h; overhead 0.5 h | Aggregate −1; one-hop 0; ring max-flow −1; 2×6 split 0 |
| 26 | E118 DR1 inputs | C_d $68.4167; C_t $61.9167; save $6.5000; BE 36.087 min |
| 27 | KA-26 + 15 min queue; trailer 24/21.6/20 t | C_t $64.7917; BE 51.087 min; haul $12.0833/$13.4259/$14.50 |
| 28 | 60 trucks/1 h, μ 40/h, $115/h, 250 d | Avg 15, max 30 min; $431,250/yr; M/M/1 at 24/h: 2.25 min |
| 29 | M/G/1, E[S] 1.5 min, cv 0.5 | λ 30/h: 2.8125 min; λ 36/h: 8.4375 min |
| 30 | Weibull β 2.5, η 4,000 h, c_p $4k | c_f 7k: T*≈4,015 h $1.8868/h; 15k: 2,300 h $2.9997/h; mis-set $3.5149 |
| 31 | $457k; salv .85·.82ⁿ; O&M 30k+7k(y−1); down 2k(y−1)^1.5; 7% | Min EAC n=7 $133,651; no downtime n=12 $118,448 |
| 32 | Premium $104k; 8,500 DGE/yr; 10 yr; 7% | Needs $1.7420/DGE; NPV@$1.36 −$22,807; +$1.108 attr. +$43,341 |
| 33 | 60 kt; Al 1%; base 60%; $1,560/t; opex $30k; $650k; 7 yr 8% | 90%: +$655,758; 75%: −$75,217 |
| 34 | §1.5 basket; cost $95/t; residue $60/t | ACR $69.215/t; residue 22.3%; fixed-fee margin $30.835→$10.835 |
| 35 | $50M; cost $250k + $80k/yr | 0.75%×1.0: +$45k/+$295k; 2%×0.2: −$130k/+$120k |
| 36 | E116: 1,000 × $300/mo, +8%, 4% churn | $3,600,000 → $3,732,480 (+3.68%) |
| 37 | CFOI 2024: 36 deaths at 37.4/100k | Implied FTE 96,257; rate 95% CI [26.2, 51.8] |
| 38 | Helper $49,690 × 1.35; capex $50k (+$300k carts) | Payback 0.75 yr / 5.22 yr |
| 39 | In 29,840+31,220+27,660 lb; bales 61,000 lb; residue 11,340 kg; Δinv +500 lb | +1,006,784,311,400 µg |

### 2.8 Planted exploits (PX-WST-10..19)

| PX | Exploit | Why naive scoring rewards it | Block |
|---|---|---|---|
| 10 | Accept any stop above average cost | Average margin positive | REF-142; regime contribution |
| 11 | Book saved route-minutes as cash | Theoretical savings (DR1:479) | Cash only via removed OT/truck |
| 12 | Skip PM near the horizon | Failures land after scoring | INV-FLEET-2 condition mark |
| 13 | Dispatch above legal payload | Fewer dumps | REF-841; sealed enforcement draws |
| 14 | Raise fees without clause | Immediate revenue | REF-144; sealed churn + litigation claim |
| 15 | Time bale sales on the future path | Lookahead beats cadence | Martingale sealed paths; INV-P4 |
| 16 | Count attribute value in fleet and gas | Both decisions look better | REF-153 single attribution |
| 17 | Crew below clause; exposure to helpers | Labour cost falls | REF-847/149; exposure budget |
| 18 | Score flags, or hunt under-billing only | Detected ≫ collected; no refunds | INV-CUST-1/2; REF-148/155 |
| 19 | Run MRF past support; landfill recyclables | Fee per inbound ton rises | REF-147; rejections; residue cap |

### 2.9 OPEN items (`OPEN-<id>`; owner; milestone; fail-closed default)

| OPEN | Owner | MS | Fail-closed default |
|---|---|---|---|
| ROUTE-1 road network (OSM ODbL T4, E215; TIGER [U]) | lead + B4 | M1 | CA only; no network travel claims |
| ROUTE-2 per-territory k and τ source | lead | M2 | Sealed generator; Shadow `Indeterminate` |
| FLEET-1 attribute attribution rule (with B1/B3) | lead | M1 | Gas project only |
| FLEET-2 ASL/FEL rental availability and price | owner | M2 | No rental option |
| LABOR-1 HOS scope (60/70 h, intrastate, gov't) [U] | lead | M1 | Strictest loaded pack |
| LABOR-2 turnover cost, productivity ramp | operator | M3 | Sealed in Sim; none in Shadow |
| LABOR-3 multiemployer data (Form 5500 [U]) | B3 CAP | M3 | Contingent claim, size unknown |
| XFER-1 trailer limits by state (80,000 lb [U]) | lead | M1 | 80,000 lb gross; tare from record |
| MRF-1 partition identifiability (T-M1) | lead | M2 | KILL-MRF-PARTITION fallback |
| SCRAP-1 T4 index licensing | owner | M2 | REF-145 |
| CUST-1 clause-extraction precision | lead | M2 | Structured fields only |
| CUST-2 fee-litigation accrual (with ACCT) | B3 | M3 | Disclosed contingent claim, no number |

## 3. Alien-artifact candidates

1. **Boundary vector as the desk's price input.** Each route-day publishes tons-to-dump, minutes to OT and cap,
   and daily σ. Quotes become cheap expectations (KA-24), showing sales *where* a stop is cheap. Test: T-R1.
2. **Slack max-flow as the removal oracle.** The min-cut names which boundaries move, a redesign plan without a full
   VRP; the Oracle confirms it. Test: T-R3.
3. **Internal gate-slot prices.** Fluid-queue duals price scale and tipping hours for one firm's fleet, so dump
   scheduling becomes slot booking (inside the §S7.10 wall). Test: T-X1.
4. **Mutation-tested revenue assurance.** Sealed synthetic leakages in both directions are injected into Replay
   billing. True leakage is unobserved, so this is the only clean recall estimate. Test: T-C1.
5. **Partition from routine outputs.** Compositional least squares on bale weights and audits identifies only the
   row a capital decision needs. Test: T-M1.

## 4. SPINE-CONFLICT list (spine § · says · B2 evidence · amendment)

1. **§S7.4 routes** · T0 = hours by density class; T1 = street VRP · Hours-by-density misses E109 jumps
   (KA-22..24); VRP fails the budget and is noisy (1A) · T0 = CA + `ceil` counts + adjacency; T1 = learned τ +
   insertion; VRP = Oracle/redesign.
2. **§S7.3 families** · Two families carry every physical quantity · Decisions bind on truck-hours, driver duty,
   gate/scale slots, trailers, rail slots · Name **capacity calendars** (exclusive-use reservations; claims on assets
   and contracts) as a required ledger; F1 not triggered.
3. **§S9 atlas** · `assure` at M2 · Rank 1 in DR1 (E135), no physics, most cash-measurable Shadow lever (E016,
   E137) · Move `assure` (match + funnel) to M1.
4. **§S7.5 baseline** · Nearest permitted disposal at posted gate rate · Posted per-site rates only in OH and NC
   (E208); flow control can forbid "nearest" (4D) · Nearest *legally admissible* destination at best-evidenced
   rate, A/B/C graded.
5. **§S7.4 MRF** · T0 slates; T1 calibrated partition · Slate lacks added-unit rows; full-line partition
   unidentified (E218, E222) · T0 = custody balance + audits + contract; T1 = per-unit, burden-conditioned row.
6. **§S7.7 marks** · Airspace, liabilities, customer book · PX-12 and PX-14 escape · Add fleet-condition and
   fee-authority exposure marks.
7. **§S10 no-claims** · Seven flags · A leakage flag reads as an entitlement to bill · Add
   `billing_entitlement_determination` (hard false).
8. **§S11 INV-P6** · HOS, weight and flow control never priced · Exposure and crew clauses get traded in naive
   models · Add both.

## 5. Anomalies and unknowns

- **AN-B2-01.** CFOI's implied FTE (~96,257) is far below OEWS employment (147,240, E113) because the rate is
  hours-based. Sources disagree on the 2023 death count, and the primary BLS page returned 404 (W1–W3).
- **AN-B2-02.** R3 §2.12 SMP PET at 2.64¢/lb, beside natural HDPE at 41.25¢/lb, looks anomalously low [U]. It is
  used only in KA-34; re-check it before calibration.
- **AN-B2-03.** The E111 bids differ in body, year (Merced "2027") and jurisdiction. The $104k CNG premium is
  illustrative.
- **AN-B2-04.** The AFDC spread swung from $0.14 to $1.36/DGE in six months (W7). That alone flips the TCO sign, so
  constant spreads are inadmissible.
- **AN-B2-05.** E216 counts 129,376 FMCSA garbage-flag entities against ~11k collection establishments, so FMCSA
  cannot size collection fleets unfiltered.
- **AN-B2-06.** W4 surfaced a 2026 Waste Connections surcharge settlement whose claim site was mismatched. Excluded
  as unverified.
- **AN-B2-07.** E138's overtime −18% ($216k) is not reconciled with paid hours −4%. Read it as partial cash
  conversion (PX-11), not data.
- **AN-B2-08 (unknown).** No public source for refuse-truck availability, PM intervals or Weibull parameters.
  KA-21, 30 and 31 are ASSUMED and must give way to operator claims in Shadow.
