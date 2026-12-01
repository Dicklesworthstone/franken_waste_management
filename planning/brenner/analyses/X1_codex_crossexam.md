# X1 — Cross-exam of B1–B4 (Codex)

Scope: adversarial design audit for Q-001, not an implementation, legal opinion, or acceptance test. Inputs read in
order: Q-001, PLAN_SPINE, MOR_CASE, B1, B2, B3, B4. Spine §S7–§S11 is provisional. B1–B4 section and KA labels
below point to those four files; `E###` points to MOR_CASE, whose FACT-R rows are *reported*, not independently
verified here. [U] means not established from the available evidence. All numerical examples are conditional on
stated inputs, not estimates of a real landfill or fleet. `t` = metric tonne; `st` = 2,000 lb; `cy` = yd³.

A source statement that a test or gate is proposed is not evidence it ran. Existing B4 frozen files were read
without mutation. I independently recomputed the B4 California intervals from its retained join and inspected its
aggregation code; numerical counterexamples below were calculated from the passes' published inputs. No Cargo or
network request was made. Where a quantity lacks inputs sufficient for independent calculation, it is [U].

## 0. Top rulings requested (≤ 15 rows)

| ID | Target | Ruling | Reason | Cheapest test |
| --- | --- | --- | --- | --- |
| X1-01 | B4 1A–1C, F3 | downgrade | Combined tables were used, but | Re-run frozen CA with |
|  |  |  | late-date omission, selection | explicit date scenarios, |
|  |  |  | and different pair | same 190 pairs; TX holdout. |
|  |  |  | denominators invalidate an F3 |  |
|  |  |  | pass. |  |
| X1-02 | B1 1A/1C; S7.3, P9 | amend spine | Exact arithmetic is not an | One wet load → MRF → cell → |
|  |  |  | exact observation; cell truth | gas/leachate, independently |
|  |  |  | must conserve mass through | balanced. |
|  |  |  | transformations. |  |
| X1-03 | B1 2A, 2B | downgrade | Three physical latents and | Synthetic identical-survey |
|  |  |  | bias are not identified by one | worlds with different |
|  |  |  | net survey; fixture is not a | cover/settlement, then |
|  |  |  | filter win. | holdout. |
| X1-04 | B1 1B | resurrect | Volume-first *custody where | Loose-volume contract, no |
|  |  |  | legally billed in volume*, | scale, later weighed |
|  |  |  | alongside mass and airspace, | disposition; compare |
|  |  |  | was not tested. | decisions. |
| X1-05 | B2 1A–1C; S7.4 | amend spine | 1.05 ms is an assumed | Time paired insertion and |
|  |  |  | serial-equivalent budget; | full reoptimization on one |
|  |  |  | adjacency flow does not | seeded boundary case. |
|  |  |  | certify feasible routes. |  |
| X1-06 | B2 4B/4C | downgrade | A deterministic queue | Same timestamp tape, finite |
|  |  |  | counterexample beats a daily | bays: fluid vs DES vs |
|  |  |  | average, not DES or all fluid | observed wait and action. |
|  |  |  | models. |  |
| X1-07 | B3 1B, 2B, 2D | downgrade | Delivered-cost ceiling and | Solve three-node models |
|  |  |  | $13.975/cy are conditional, | with a capacity-limited |
|  |  |  | not universal market or dual | alternative and a contract. |
|  |  |  | laws. |  |
| X1-08 | B3 2A, 3B | resurrect | Book value and per-ton | Equal-density case with |
|  |  |  | scarcity can coincidentally be | correctly converted per-ton |
|  |  |  | decision-correct; only | shadow and binding |
|  |  |  | proxy-as-identity fails. | capacity. |
| X1-09 | B3 C1; B4 2B/2C; | amend spine | Flow debit plus terminal stock | Two-period exact |
|  | P11 |  | mark double counts unless one | value-to-go oracle with |
|  |  |  | is diagnostic or compensated. | flow-only/stock-only/both. |
| X1-10 | B4 2B/2C, F2 | downgrade | One burn fixture does not | Paired honest policies with |
|  |  |  | certify stable honest rankings | different remaining |
|  |  |  | or a valid nested value | capacity and exact |
|  |  |  | function. | continuation. |
| X1-11 | B4 1F | resurrect | The rescission threat can kill | One permit-expansion and |
|  |  |  | decision-useful capacity even | one closure change after |
|  |  |  | if an assumed annual-error | the last public snapshot. |
|  |  |  | term is small. |  |
| X1-12 | B4 5A/5F, F4 | downgrade | 11 packages and a seam count | One executable end-to-end |
|  |  |  | establish neither scope nor | vertical slice and explicit |
|  |  |  | delivery of all required KAs | KA-to-owner matrix. |
|  |  |  | by M1. |  |
| X1-13 | B4 5C | resurrect | Collection-first can still | Small collection fixture |
|  |  |  | test F2 through an exogenous | linked to fixed landfill |
|  |  |  | disposal interface; F4 needs | value-to-go and PX set. |
|  |  |  | explicit coverage. |  |
| X1-14 | B2 S9 vs B4 wedge; | amend spine | M1 moves assure, route | Dependency graph, |
|  | B3 C7 |  | insertion, λ, fold, marks and | build-budget benchmark and |
|  |  |  | data plumbing into already | independent M1 trace. |
|  |  |  | full packages. |  |
| X1-15 | B3 7C/7D | downgrade | Public-only inputs and | Counsel review plus |
|  |  |  | distinct policies are useful | cross-tenant output and |
|  |  |  | controls, not proof that | common-shock ablation. |
|  |  |  | exchange or coordination risk |  |
|  |  |  | is absent. |  |

These are recommendations to the lead, not amendments already made. No green status is implied. The most important
negative result is narrower than “B4 used the wrong GHGRP table”: the actual B4 script used *both*, and its reported
CA rank counts are reproducible on that script's selected rows. Its time alignment and inference still fail.

## 1. B1 challenges

### X1-B1-1: exact custody is not a substitute for exact state transitions

**H-B1-1A SUPPORTED, amended; 1C SUPPORTED in truth.** Integer µg make arithmetic exact, not scale observations; tare,
calibration and rounding introduce measurement error. B1 sketches `placed = remaining + gas C + leachate + residual`,
mixing total wet mass and gas carbon. Count all gas/water mass in a physical budget, carbon separately, and keep
unscaled moves as uncertain accounts, not missing quantities (E501–E503).

A 100 st wet input loses 10 st water and 5 st gas: 85 st remains. Removing only gas carbon does not balance mass. Test
that fixture plus a diverted paper branch with independent total-mass and elemental oracles.

### X1-B1-2: killed volume-first is recoverable on a narrower decision

**H-B1-1B KILLED.** Resurrect volume-basis custody for a volume-rated, unscaled service; E142 describes a loose-cy
price basis. Ten versus 12 loose cy at $20/cy gives $200 versus $240 without asserting that loose cy is conserved or
equals in-place cy. Test a volume contract followed by an independently weighed disposition.

**H-B1-1D WEAKENED.** 1,500 × 312 × 40 × 4,096 = 76,677,120,000 load events; this is not measured replay cost. Event
logs can include cover and survey events; compare checkpoints and shared tapes before rejecting event sourcing.

### X1-B1-3: AUF estimation and settlement assumptions

**H-B1-2A SUPPORTED; 2B WEAKENED.** B1 uses `T/â + cover − settlement` without restricting â. If â is gross AUF, it
already includes cover; if net-apparent, it already includes both. KA-05: 500k/.5623 ≈ 889,231 cy; adding 120k cover
and subtracting 90k settlement gives 919,231 instead of 799,231 cy. Only waste-only density supports that additive
equation (E502).

KA-07’s Gaussian update gives mean .62135, sd .01911; it does not establish filter superiority or independence of
survey errors. One survey cannot identify density, cover, settlement and bias. An inactive zone and monuments help
only if the full measurement Jacobian has sufficient rank. KA-16’s 11,541 cy signal is slightly above, not below,
11,228 cy aerial noise. Test two distinct latent triples with identical surveys, then add one identifying measurement
and compare held-out forecasts.

**Final cover claim.** Settlement beneath final cover can affect maintenance without creating usable permitted
airspace. Test one closed zone with subsidence, zero authorized refill and a separate liability effect.

### X1-B1-4: promotion, calibration and physical basis

**H-B1-3A/3D SUPPORTED.** An ε-dominating action need not minimize maximum regret; a measurement narrows a decision
only if its error, delay and bias are bounded. KA-11 does not establish that 3–5 years of gas metering identify k/L0.
Test value of one meter against a model upgrade, including delay. Permit safety-driven fidelity promotion even without
a current rank flip.

**H-B1-4A/4D SUPPORTED.** TSV plus sidecar parity remains unproved; a count of sidecar fields misses whether a single
lost field controls a decision. Round-trip three real candidate cards with moisture basis, year rate and composition
closure. E047/E056 support no main link; a pinned out-of-process oracle remains an option.

KA-10’s carbon bound depends on DOC, DOCf, methane fraction and standard conditions; exceeding 69.75 m³/Mg under one
assumed composition is not a universal contradiction. KA-11 also assumes a constant ten-year gas annuity, while FOD
production changes over time (E301).

## 2. B2 challenges

### X1-B2-1: route methods, adjacency and the compute budget

**H-B2-1A KILLED; 1B/1C SUPPORTED.** 4,096×250×80=81.92M route-days and 12×7,200=86,400 core-seconds imply 1.0547 ms
each only under a 2-hour allocation and a separate solve per route-day. Solver seconds are [U]. Resurrect VRP
selectively at decision boundaries and as an oracle; benchmark both methods.

KA-25: 12×8.64=103.68 h; adding its .5 h redistribution overhead gives 104.18 h, still 11 routes in an aggregate
relaxation. Component slack is 5×1.36=6.8 h vs 9.14 needed. Max-flow alone omits travel, capacity and precedence. Test
a flow-feasible 3-route case with a 40-minute bridge detour and demand an executable schedule.

Insertion is upward-biased only relative to an exact optimum over a strictly larger feasible set under identical
inputs. A noisy baseline or input error can reverse that sign; test against exact small instances.

### X1-B2-2: queue and fleet evidence

**H-B2-4C SUPPORTED; 4B KILLED as default.** KA-28’s deterministic uniform peak yields queue-area ½×1.5h×20=15
truck-hours and 15×$115×250=$431,250/year. That is gross time value; fully eliminating it by staggering and converting
it to cash are [U]. It beats a daily mean M/M/1, not necessarily DES. Replay one subhourly arrival tape through fluid
and finite-bay DES against observed waits.

**H-B2-2C SUPPORTED.** The N=55/57/58 binomial results assume independent 0.92 availability; shared outages, repair
queues and seasonal demand change fleet sizing. The stated falsifier of independent failures plus cheap rentals would
simplify, not falsify, the reliability model. Test one common-shock scenario and operator work orders (E112).

### X1-B2-3: labor, MRF and value realization

**H-B2-3B KILLED.** Individual camera scorecards can remain out of scope, but a cohort cannot schedule one qualified
and one unqualified driver without person-grain qualification state. Opaque tokens suffice without names or cameras.
HOS jurisdiction and exemption are [U]; the 14-hour short-haul exception is not a universal waste rule. Test two
tokens and two qualification requirements.

**H-B2-5C SUPPORTED.** Same contract and audited feed can flip a choice if sorting changes paid residue and bale
yield. A single added-unit row also needs upstream feed and downstream bottleneck interactions. Test two ECS
partitions with a binding baler. B2’s exact moisture-loss field conflicts with B1’s unscaled transformation claims
(E129, E222).

**H-B2-6C SUPPORTED.** Synthetic leakage recall measures injected mutations, not all natural leakage. Test paired
accounts with overbilling, underbilling and a disputed clause, then an operator-authorized holdout net of credits and
refunds (E137).

## 3. B3 challenges

### X1-B3-1: price ceiling is conditional, not a law

**H-B3-1B SUPPORTED; 1A KILLED.** The $48.50 gate indifference point assumes the $61.9167 alternative is feasible,
uncommitted and equivalent in service. Capacity, switching costs and contract restrictions can invalidate it; posted
price is not a transaction or universal ceiling. Test one capped transfer path and one unconstrained rail path (E118,
E222).

A fixed 25–35 mi radius is not a universal market, but can be a useful local screen. Seattle rail does not refute a
radius in an origin without rail or transfer access. Test two explicitly feasible path sets (E140).

### X1-B3-2: the $13.975/cy cap, reference marks and accounting

**H-B3-2B/2D SUPPORTED.** `(61.9167−13.4167−27)×.65=$13.975/cy` is conditional on one unlimited feasible path, not a
universal cap. With 100,000 st of cheap transfer capacity, the next ton can face a dearer path. LP duals are local and
can be nonunique; integer cell openings complicate marginal values. Test a three-node LP, perturb ±1 cy and
independently check primal objectives.

B3’s 5-year-life fixture requires a priority rule: 10 Mcy/(2+.25 Mcy/yr)=4.444 years if both streams continue. Five
years of special revenue require curtailing baseline MSW in the last year, accounting for displacement and prohibiting
overdraw. The 20-year fixture displaces .25 Mcy in year 18 and .5 Mcy in each of years 19–20.

**H-B3-2A KILLED; 3B WEAKENED.** E124’s sign difference assumes $32/cy; it does not prove a real λ or that book can
never give a right decision. A correct stream-specific per-ton scarcity cost equals λ/ρ even at binding capacity:
$6.50/cy ÷ .65 st/cy = $10/st. Resurrect that formulation and test two binding streams with different densities.

**H-B3-5C SUPPORTED.** 330/94=3.5106; 330/100=3.30; 330/3.4−94=3.0588 ($M). Covenant definitions, not accounting
presentation alone, govern the test. A $4.5M revenue contract does not necessarily add $4.5M EBITDA, and waiver,
financing or other cures are omitted. Test specified covenant, incremental opex and alternatives.

### X1-B3-3: contracts, HHI and wall

**H-B3-4B/4C SUPPORTED.** A sufficiently large opening price can outweigh bounded clauses. Four routes hold 960
aggregate stops in KA-52, but only a feasible same-day schedule establishes the removal. Test scattered versus
concentrated exits and two opening bids.

**KA-50:** 6,980−82²=256 is the *sum* of rival share squares; rivals sum to 18%, so a single residual rival would
contribute 18²=324, not 256. The inferred 54.115%/27.885% merging shares depend on exact inputs; rival identities are
not identified (E140).

**H-B3-7C WEAKENED / 7D SUPPORTED-OPEN.** Public unilateral inputs and separate code do not prove absence of
coordination risk: shared weights, outputs or shocks can correlate behavior. Correlation alone does not prove
illegality. Compare independent policies, shared weights and shared outputs; seek counsel for legal conclusions (E019,
E222).

## 4. B4 challenges

### X1-B4-1: the requested GHGRP correction and what was actually reproduced

P02, supplied by the user, says historic rows precede first reporting, annual rows contain reported years, and both
repeat totals by method. Sum one total per facility-year across both tables. P02 reports historical-only overstatement
≈26% median; corrected TX n=54 and CA n=57 ratios median 1.015, IQR .71–1.29, p90 1.73. Its raw data were not
inspected; these are not B4’s different CA sample.

B4 §1.0 and retained `B4/scripts/ca_validate.py` use **both** tables and deduplicate via per-facility-year maximum. An
independent parse of retained bytes found zero parseable cross-table overlaps; B4 says four, so that discrepancy is
[U]. Max is safe only if repeated totals agree; quarantine disagreements. Thus the known hist-only error does not
itself affect B4’s CA test.

A separate date error is reproducible. B4 subtracts actual annual data before SWIS year Y, plus a fraction of Y using
that year or A3. With annual history ending in 2023, it omits full 2024…Y−1 years for 2025/2026 SWIS dates. Of 21
recent records, 6 are after 2023; 4 omit full years. Of 20 positive-R, A3>50k ranking records, 5 are after 2023 and 3
omit full years. Leap years use 365; multi-activity capacities can have different dates but are assigned the latest.
Missing throughput and support need explicit intervals.

**Frozen-input sensitivity:** using retained `ca_join.json` and B4’s bands, I reproduced GHGRP 75/190, state 130/190
and intersection 95/136, with 3 empty of 20 eligible. Subtracting omitted full years at 1×A3 leaves 95/136 and 3
empties; 2×A3 gives 94/136 and 3 empties. These are assumptions, not measured throughput or a validation. The pass’s
3/17 uses surviving sites as denominator; the empty rate is 3/20.

### X1-B4-2: false evidence for supported intersection and F3

**H-B4-1C SUPPORTED** compares 95/136 surviving pairs with 130/190 state pairs. On the *same* survivors, intersection
subsets cannot reverse an already disjoint order; that tautology does not show correct coverage. On all original
pairs, only 95/190 are retained and robust. Three empty sets are incompatibility witnesses, not proven expansions or
proof a particular source is wrong. Shared source errors can persist across different reporters (E014–E015).

F3 asks for decision-useful *regional scarcity* ranking, not site-pair ordering among selected CA matches. States
covering 71% of top-100 tons are not necessarily 71% usable commensurate site records. B4 joins 21 of 70 open CA HH
sites, then selects 20; unmatched sites may differ. Test predeclared top-N markets, retain unmatched as unknown and
use an independently dated holdout (E206–E207, E211).

**H-B4-1F KILLED** should be resurrected: KA-75 computes 5×.1/10=5% and 5×.1/15=3.33% for one correlated annual-rate
error, excluding expansion, closure, capacity and structural change. A missed 5 Mcy expansion on 10 Mcy remaining
changes capacity 50%; small errors can still flip close market rankings. Test a dated permit change and closure after
the last snapshot (E203, E205).

### X1-B4-3: supported marks do not settle F2

**H-B4-2A KILLED** only rejects one constant across different worlds. In KA-61, `ln(40/(4×4.1001974))/ln(1.07)=13.1772
yr`, assuming $40M at one time and $5/t opex. B3 displaces $8M in year 9 and $32M in year 10, with no stated opex;
these are different scenarios.

**H-B4-2B/2C SUPPORTED.** $3M−.5Mcy×$14=−$4M; the burn loses above $6/cy, including at 0.5×$14=$7. That proves one
fixture, not general ranking stability. Two honest policies differing by .1 Mcy and $1.4M in cash tie at $14/cy and
reverse on either side. Test both against an independently enumerated continuation, plus burn and refusal policies.

A per-ton bridge can erase sequencing, dump and queue discontinuities despite conserving tons (E109–E110). Require
value-function and state-transition accuracy against a full-event short-horizon oracle, with reference-world
definitions and held-out cases. Mass alone cannot detect equal-mass loads consuming different volumes, so PX-38 needs
an independent sealed surface/volume state.

**H-B4-2D KILLED** as default: 136h assumes serial arms and unmeasured 2µs/event. Cache, parallelism and aggregation
change cost. Resurrect a full-event two-year oracle for bridge validation. The 13-week estimate is
50×1,000×65×2µs=6.5s/arm, or 34.02 min for 157 serial pairs, before overhead.

**H-B4-2F OPEN.** Normal approximation: n≈(1.960+.842)²×(σd/δ)²=32 for ratio 2, ≈157 for √20. Estimated variance,
multiple endpoints and adaptive stopping change power. Zero escapes in 59 gives 4.95% one-sided upper bound only for
independent identically distributed trials in one prespecified class, not simultaneous assurance across ten classes.

### X1-B4-4: scope, surface and wedge

**H-B4-4C SUPPORTED.** National 2018 combustion of 34.6M tons (E104) does not prove any particular WTE sink changes a
local top-100 market. Add one observed admissible WTE path to a predeclared regional network and check the ranking.

**H-B4-3C/3D SUPPORTED.** Templates need a fresh-agent test; file drops still need tenant isolation and hostile-input
checks. E214’s sample-average 1.4× emissions comparison is not a site-specific LFG-production calibration.

**H-B4-5A/5F SUPPORTED.** 7 M0 + 4 M1 = 11 main crates, excluding xtask; two ingest. But S1–S7 (7), S10–S13 (4), S8–S9
(2) total **13**, not 12, named seams. A crate count does not prove a seam works or KAs fit M1. Version the full M1
KA-to-module, closure and oracle matrix and run one ticket-to-verifier trace.

**H-B4-5C KILLED** can be resurrected as a staged candidate: collection can exercise F2 with a sealed external
landfill stock and continuation value. Test F4 and internalization explicitly before choosing it. A ticket is not
universal: public HH provides annual quantities and cover is often unscaled (E202, E222).

## 5. Cross-pass contradictions

| ID | Conflict | Ruling and discriminating test |
| --- | --- | --- |
| X-C1 | B1 estimates physical debit; B4 charges p(t) per | Use a physical ledger debit and a diagnostic |
|  | ticket; B3 marks only residual stock. | imputed margin; score cash plus stock |
|  |  | continuation once. A two-period Bellman oracle |
|  |  | detects double counting. |
| X-C2 | B3's reference λ suppresses agent-created market | Specify reference world, time numeraire, |
|  | power; B4's nested season emits a world-specific | competing use and whether choices alter demand, |
|  | price. | then compare continuation values under both |
|  |  | marks. |
| X-C3 | S7 T0 route hours/T1 VRP; B2 T0 adjacency | Decide T0 minimum and use a separately |
|  | flow/T1 insertion; B4 assumes T0. | benchmarked redesign oracle. Flow alone cannot |
|  |  | certify a route. |
| X-C4 | B4's M1 wedge counts crates; B2 moves assure to | Eleven packages remain eleven with unlimited |
|  | M1; B3 adds λ and book fold; B1 adds truth | modules. Budget by executable KAs, integration |
|  | vectors and surveys. | seams and staff-time, not package count. |
| X-C5 | B1 estimated mass and unscaled cover; B2 MRF | Define exact integer arithmetic separately from |
|  | exact loss; B4 ticket-implied public GHGRP. | uncertain observations and annual modeled |
|  |  | estimates. Measure residuals at common support. |
| X-C6 | B1 measured-state density, B4 0.50–0.90 t/cy and | Distinguish site-period AUF from stream |
|  | B3 0.65 t/cy. | incremental displacement density and refuse |
|  |  | basis conversion without support. |
| X-C7 | B3 cheapest alternative vs B2 nearest legal | Freeze a feasible least-delivered-cost baseline |
|  | fallback; S7 nearest posted. | with uncertainty in price, contracts, capacity |
|  |  | and law; compare against current-route baseline |
|  |  | separately. |
| X-C8 | B1/B4 truth sealed vs B4 journey returning | Decide what derived interval can be released |
|  | sealed shadow p(t). | without leaking held-out truth; test sequential |
|  |  | probes and receipt timing. |
| X-C9 | B1 credits settlement only in active zones; B4 | Model physical settlement separately from |
|  | cell/closure tail marks; B3 exhaustion schedule. | authorized reusable volume and closure |
|  |  | obligations, then enforce a common time basis. |
| X-C10 | B3 market catchments and B4 F3 ranking; B4 tests | Test a defined origin network and |
|  | site-life pairs only. | capacity-constrained regional ranking with |
|  |  | missing sites retained. |

A computational charge of λ on each load is acceptable as a *diagnostic* if no score simultaneously includes an
unadjusted terminal stock value; cash, time discount and forced displacement must otherwise be reconciled explicitly.
A λ based on a survey interval is an estimate, while the evaluator's truth state must not be revealed by that
estimate.

## 6. Missing hypotheses

| ID | Hypothesis that could change a program decision | Cheapest decisive test and consequence |
| --- | --- | --- |
| X-H1 | A single annual A3 fails because disaster waste | Use a sealed burst vs flat arrival tape with |
|  | and seasonality change both public life and | equal yearly tons; if route/airspace ranks |
|  | route feasibility. | flip, retain seasonal coupling. E131. |
| X-H2 | An expansion permit shares a regulator, labor or | Two-site shared capital/permit counterexample; |
|  | capital constraint across facilities; summing | if market rank flips, include correlated |
|  | independent site intervals overstates market | scenarios, not independent sums. |
|  | capacity. |  |
| X-H3 | Per-unit capacity is not fungible: allowed | Two cells, same aggregate cy, one special-waste |
|  | waste, wet-weather access, sequence, gate rate | prohibition; compare site scalar with feasible |
|  | and annual caps bind before sitewide cy. | cell schedule. |
| X-H4 | Customer contracts and public-service | Enumerate one noncancellable loss-making |
|  | obligations dominate profit and cannot be | contract plus a termination obligation; compare |
|  | represented by a simple customer-book mark. | exact continuation and book mark. |
| X-H5 | Bitemporal data and retrospective corrections | Replay one source as it existed at forecast |
|  | can leak future knowledge into simulator | date, then insert a later revision; reject any |
|  | calibration and prospective twin validation. | backdated knowledge path. |
| X-H6 | A read-only operator study cannot identify a | Randomize a feasible rollout by district/time |
|  | counterfactual because dispatchers select | with preregistered total cost and service |
|  | difficult cases and change behavior. | outcomes; otherwise claim contrast only. |
| X-H7 | The sealed simulator is learnable by repeated | Adaptive probe against a small hidden world, |
|  | queries or traces even without a direct file | held-out worlds and rate-limited releases; |
|  | read, invalidating policy ranking. | audit leakage before scaling. |
| X-H8 | Claims on parcels, assets and contracts lack a | Concurrently propose two individually feasible |
|  | required *joint* concurrency law: individually | actions for one slot; admit at most one |
|  | valid actions overbook a shared scale or crew. | atomically and replay after lost ACK. |
| X-H9 | Identity and ownership errors dominate model | Independently adjudicate a stratified sample of |
|  | uncertainty: one regulatory record may map to | matched and unmatched sites; estimate |
|  | several units with different operators and | missed-merge and false-merge rates. E206. |
|  | dates. |  |
| X-H10 | No real operator can supply the necessary | Obtain one consented schema-only export and map |
|  | crosswalks, permissions and holdout at | ticket–route–invoice–cell identifiers; if it |
|  | reasonable cost by M1/M2. | fails, narrow the wedge to synthetic claims. |
|  |  | E222. |

X-H8 is a potential F1 challenger only if reservations and their causal state cannot be represented as claims on
assets/contracts or the admission mechanism; merely adding a capacity calendar is not an F1 refutation. X-H1–H10
are hypotheses and test designs, not results. A positive answer to X-H10's test does not validate financial lift.

## 7. Recomputed numbers (table: source | stated | recomputed | verdict)

The following compact register covers every enumerated KA whose numerical inputs are in the passes. Arithmetic is
independently transcribed from stated inputs; rounded displayed values need not be cent-exact. `U` means omitted or
unverified input prevents independent checking. `AF(r,n)=Σ(t=1..n)(1+r)^−t`; discounting is end-of-period unless
specified. Section references are B1–B4; dollar amounts are illustrative, not current market observations.

| Source | Stated | Recomputed | Verdict |
| --- | --- | --- | --- |
| B1 KA-01 | 0.60 st/cy, 711.93 kg/m³ | 1,200×0.45359237/0.764554858=711.9317 | Rounds to 711.93; |
|  |  |  | exact integer |
|  |  |  | conversions hold. |
| B1 KA-02 | 3,203.69 ft³/st | 100×35.314667×0.90718474=3,203.69 | Reproduced; per-year |
|  |  |  | conversion needs |
|  |  |  | stated year. |
| B1 KA-03 | 0.20; 0.3333 | .25/1.25=.20; .25/.75=.3333 | Reproduced. |
| B1 KA-04 | −$17.5M; ρ*=.7111 | 500k/.4=1.25Mcy; 22.5−40=−17.5; | Reproduced on same |
|  |  | 32/45=.7111 | ton basis; B1 says |
|  |  |  | st, B3/B4 say t. |
| B1 KA-05 | AUF .5623/.6256/.65 | 500k/(500k/.65+120k−90k)=.62560 | Reproduced; |
|  |  |  | gross=.56228; life |
|  |  |  | 11.25/12.51/13. |
| B1 KA-06 | 8.10/9.01/9.36 mo | 600k×AUF/500k×12 | Reproduced; only if |
|  |  |  | corresponding AUF |
|  |  |  | persists. |
| B1 KA-07 | .6213 ± .0191 | 1/(1/.05²+1/.02068²) → mean .62135, sd | Reproduced as |
|  |  | .01911 | Gaussian |
|  |  |  | approximation. |
| B1 KA-08 | 26,465 cy; 1.59% | .05×100×4046.8564/.764554858=26,465.4 | 26,465×.6/1M=1.588%; |
|  |  |  | st basis. |
| B1 KA-09 | 53.73M/27.53M m³ | 170×500k×(1−e⁻¹)=53.73M; | Reproduced for |
|  |  | 100×500k×(1−e⁻·⁸)=27.53M | continuous uniform |
|  |  |  | input. |
| B1 KA-10 | 50 kg/Mg; 69.75 m³/Mg | .15×.5×1×.5×16/12×1000=50; | Conditional DOC and |
|  |  | 50/.7168=69.75 | gas-volume basis. |
| B1 KA-11 | A/B $12.48/$22.65M | `min(gas,cap)×$7×6.7101−capex` | Conditional; see |
|  |  |  | below for fixed-gas |
|  |  |  | caveat. |
| B1 KA-12 | 6.517M / 2.172M gal | 40/12×43,560×7.48052×20×.30=6.517M | Reproduced; 10-acre |
|  |  |  | cover saves 2.715M |
|  |  |  | gal. |
| B1 KA-13 | .0015/.124/.695 m | `30(√(.02²+4q/k)−.02)/(2cos atan .02)` | Numeric matches; |
|  |  |  | Giroud applicability |
|  |  |  | [U]. |
| B1 KA-14 | 1.399/.804/.583 | tan(25°,15°,11°)/(1/3) | Reproduced; screen |
|  |  |  | is not sign-off. |
| B1 KA-15 | 370,370 cy | .5×100×(3−2.5)×100×4,000/27 | Reproduced; geometry |
|  |  |  | assumed. |
| B1 KA-16 | 95,276 cy | 30×.03×log10(10)×20×4046.8564/.7645548 | Reproduced under |
|  |  | 58 | Sowers assumptions. |
| B1 KA-17 | 126,880 cy | 450k/(.70×.80)−450k/(.70×.95)=126,880 | Reproduced if cover |
|  |  |  | fractions are gross |
|  |  |  | fractions. |
| B1 KA-18 | $180k/$300k/$420k | 100k×share×.20×$1,500 | Reproduced; $250k |
|  |  |  | break-even share |
|  |  |  | .8333%. |
| B1 KA-19 | 9.98–15.42 yr | 20M×[.55,.85]/1,102,311 | Reproduced for |
|  |  |  | st-based AUF. |
| B2 KA-20 | 55 / 54 trucks | ceil(50/.92)=55; ceil(50×1.08)=54 | Reproduced; |
|  |  |  | different |
|  |  |  | denominators. |
| B2 KA-21 | .7243/.9171/.9600 | Σ(k≥50) C(N,k).92ᵏ.08ᴺ⁻ᵏ for | Reproduced; i.i.d. |
|  |  | N=55/57/58 | assumption. |
| B2 KA-22 | 19.83/−7.67/−62.67 | 38−9−110×[5,20,50]/60 | Reproduced; last |
|  |  |  | includes 45 min |
|  |  |  | extra. |
| B2 KA-23 | 7/11.2/12.5 st | min(25,000/2,000; | Reproduced; ceil(20/ |
|  |  | 28×[500,800,950]/2,000) | payload)=3/2/2. |
| B2 KA-24 | $1.375; $82.50; | .15/9×.75×110=1.375; boundary | Normal-tail values |
|  | $6.84/$3.01 | .75×110=82.50 | depend on μ, σ and |
|  |  |  | positive-load model. |
| B2 KA-25 | 11 routes; 6.8h | 12×8.64/10=10.368; 5×1.36=6.8; need | Same ceiling with |
|  | component slack | 9.14 | 0.5h overhead; flow |
|  |  |  | is relaxation. |
| B2 KA-26 | $68.4167/$61.9167 | 115×70/600+55; | Reproduced; |
|  |  | 115×20/600+8+145×2/24+38 | break-even 36.087 |
|  |  |  | min. |
| B2 KA-27 | $64.7917; 51.087 min | 61.9167+115×15/600=64.7917 | 24/21.6/20t haul = |
|  |  |  | 12.083/13.426/14.50. |
| B2 KA-28 | 15 min; $431,250 | ½×1.5h×20 trucks=15h; 15×115×250 | Arithmetic yes; |
|  |  |  | realizable saving |
|  |  |  | [U]. |
| B2 KA-29 | 2.8125/8.4375 min | λE[S²]/[2(1−ρ)], E[S²]=1.25×1.5² | Reproduced for |
|  |  |  | stationary M/G/1. |
| B2 KA-30 | 4,015/2,300 h | minimize `[4000R+cf(1−R)]/∫R` | Near 4,015/2,300 on |
|  |  |  | stated Weibull; |
|  |  |  | inputs assumed. |
| B2 KA-31 | 7/12 yr EAC | PV(capex−salvage+O&M±downtime)/AF(.07, | Reproduced near |
|  |  | n) | $133,651/$118,448. |
| B2 KA-32 | $1.742/DGE | 104,000/(8,500×AF(.07,10))=1.742 | −$22.8k at 1.36; not |
|  |  |  | like-for-like bids. |
| B2 KA-33 | +$655,758/−$75,217 | `[(60k×.01×Δrecovery×1560)−30k]×AF(.08 | Reproduced for |
|  |  | ,7)−650k` | Δ=.30/.15. |
| B2 KA-34 | ACR $69.215; margin | Σ share×price=69.215; | Reproduced; source |
|  | $30.835 | 70+69.215−.223×60−95 | PET [U]. |
| B2 KA-35 | +$45k/−$130k | 50M×.0075−330k=45k; | Reproduced first |
|  |  | 50M×.02×.2−330k=−130k | year, excludes |
|  |  |  | taxes/other effects. |
| B2 KA-36 | +3.68% | 960×324×12/(1,000×300×12)−1=.0368 | Reproduced, revenue |
|  |  |  | only. |
| B2 KA-37 | [26.2,51.8]/100k | FTE=36/37.4×100k=96,257; Poisson count | Approximation; |
|  |  | interval scaled | primary rate [U] |
|  |  |  | here. |
| B2 KA-38 | .75/5.22 yr | 49,690×1.35=67,081.5; 50k/67,081.5; | Reproduced; no |
|  |  | 350k/67,081.5 | discount or added |
|  |  |  | costs. |
| B2 KA-39 | +1,006,784,311,400 µg | (88,720−61,000−500)×453,592,370−11,340 | Reproduced; signed |
|  |  | ×10⁹ | residual, not exact |
|  |  |  | loss. |
| B3 KA-40 | −$17.5M | .5M/.4=1.25Mcy; .5M×45−1.25M×32 | Reproduced; |
|  |  |  | undiscounted. |
| B3 KA-41 | −$2.168M | 4.5M×AF(.07,5)−8M/1.07⁹−32M/1.07¹⁰ | Reproduced under |
|  |  |  | displacement timing. |
| B3 KA-42 | +$1.328M; 8.727% | Same expression at .10; root ≈.08727 | Reproduced. |
| B3 KA-43 | $26.24/$22.82; | 32×AF(.07,L)/L; 32/1.07ᴸ for L=5/40 | Reproduced for |
|  | $10.67/$2.14 |  | assumed regular |
|  |  |  | fill. |
| B3 KA-44 | $32.50/$14 per cy | 50×.65=32.5; 35×.4=14 | Reproduced, |
|  |  |  | contribution vs |
|  |  |  | shadow |
|  |  |  | distinguished. |
| B3 KA-45 | $1.0111 / $6.3605 per cy | 5.083/5.027=1.01114; 547/86=6.36047 | Reproduced book |
|  |  |  | ratios, not marginal |
|  |  |  | values. |
| B3 KA-46 | $33/t; $6.50/cy | 70−15−12−10=33; 10×.65=6.5 | Reproduced; can |
|  |  |  | apply with binding |
|  |  |  | capacity. |
| B3 KA-47 | $27.95/$34.45; $19.20 | (70−27)×.65; (80−27)×.65; (75−27)×.4 | Reproduced given |
|  |  |  | same avoided-cost |
|  |  |  | basis. |
| B3 KA-48 | 14.89 yr | ln(63/23)/ln(1.07)=14.89 | Reproduced; cap and |
|  |  |  | timing are |
|  |  |  | assumptions. |
| B3 KA-49 | $56.17/$53.29/$48.50/$44 | 61.9167−(115/10)×[30,45,70,90]/60 | Reproduced for |
|  | .67 |  | unconstrained |
|  |  |  | alternative. |
| B3 KA-50 | 54.11/27.89%; residual | x+y=82; 2xy=3,018; 6,980−82²=256 | Reproduced shares; |
|  | 256 |  | one residual rival |
|  |  |  | is impossible. |
| B3 KA-51 | +$161,280/+$381,280 | 132,480 extra revenue+40×720 avoided | Reproduced only if |
|  |  | disposal [+220k route] | removal is feasible. |
| B3 KA-52 | +$62,400/−$3,600/+$216,4 | Revenue −46,800; 60×720 saved [and | Reproduced; first |
|  | 00 | +220k route] | uses average cost |
|  |  |  | $1,820. |
| B3 KA-53 | 4.20/7.95%; margin 5.49% | .34×4+.04×20+.09×5+.53×3=4.20 | 1−.85×(1.0795/1.042) |
|  |  |  | ³=5.49%. |
| B3 KA-54 | 6.10× | 32/(4+1.246)=6.1006 | 6.24× variant needs |
|  |  |  | assumed synergy |
|  |  |  | breakdown. |
| B3 KA-55 | $33.01M | .7×[32M×AF(.07,5)/1.07¹⁰−30M/1.07¹⁰]−3 | Reproduced; approval |
|  |  | M | probability assumed. |
| B3 KA-56 | break-even $8.45/MMBtu | 30M/AF(.08,10)/600k+1=8.4515 | NPV at $8 is |
|  |  |  | −$1.818M. |
| B3 KA-57 | 3.5106/3.30; $3.059M | 330/94; 330/100; 330/3.4−94 | Conditional covenant |
|  |  |  | definition. |
| B3 KA-58 | $13.975/cy; +$5.031M | (61.9167−13.4167−27)×.65; | Reproduced for one |
|  |  | (18−13.975)×1.25M | feasible |
|  |  |  | alternative, not |
|  |  |  | universal. |
| B3 KA-59 | −$0.5M / −$3M | .5×(2−3)×2; .5×(−3)×2 | Reproduced; buyer |
|  |  |  | extends only in bad |
|  |  |  | state. |
| B4 KA-60 | −$17.5M | Same as KA-40 | Reproduced. |
| B4 KA-61 | $16.401M; 13.18 yr | 4M×AF(.07,5); ln(40/16.4008)/ln(1.07) | Reproduced, with |
|  |  |  | $5/t opex. |
| B4 KA-61b/c | −6.88/−.20/+6.06/+13.73M | 16.4008−40/1.07ᵀ at T=8/13/20/40 | Reproduced; T*=20.63 |
|  |  |  | at 4%, 10.18 at 10%. |
| B4 KA-62 | $61.78/.40 | 5+32/[.40×1.07⁸×AF(.07,5)/5] | Reproduced; |
|  |  |  | .35→69.89; |
|  |  |  | .45→55.47. |
| B4 KA-63 | R 1.2 Mt, life 6 yr | 10−6−2.8=1.2; 1.2/.2=6 | Reproduced assuming |
|  |  |  | disjoint years. |
| B4 KA-64/b/c | [5,9] yr; [3,3.4]; empty | [18,22]−18.6→[0,3.4]; intersect | Reproduced with |
|  |  | 2/6/9×[.5,.9] | nonnegative |
|  |  |  | remaining |
|  |  |  | constraint. |
| B4 KA-65 | ordered / indeterminate | 9<10; [5,9] overlaps [8,12] | Reproduced; |
|  |  |  | intervals assumed |
|  |  |  | admissible. |
| B4 KA-66 | 1.10231131 st/t | 1/.90718474=1.10231131; | Reproduced. |
|  |  | 10.6×that=11.6845 |  |
| B4 KA-67 | 26,465 cy, 1.85% | 20,234.3/.764554858=26,465; | Reproduced; |
|  |  | /1.43M=1.851% | denominator assumed. |
| B4 KA-68 | n=32/157 etc. | `ceil((z_(1−α)+z_.8)²(σd/δ)²)` | Normal |
|  |  |  | approximation; |
|  |  |  | t/power assumptions |
|  |  |  | matter. |
| B4 KA-69 | 4.951% | 1−.05^(1/59)=.04951 | Reproduced for |
|  |  |  | independent |
|  |  |  | Bernoulli trials. |
| B4 KA-70 | 780M, 26 min, 136h | 50×1,000×260×60=780M; ×2µs/60=26 min | 26×314/60=136.1h |
|  |  |  | serial; throughput |
|  |  |  | assumed. |
| B4 KA-71 | $4,323,008 | 250k×AF(.04,30)=4.323M | Reproduced; payments |
|  |  |  | end-of-year. |
| B4 KA-72 | $318,095; $3.18/HH | 4.323M/AF(.04,20)=318,095; /100k=3.18 | Reproduced on stated |
|  |  |  | funding model. |
| B4 KA-73 | −$1,120/day | 8×110−40×50=−1,120 | Reproduced, cost |
|  |  |  | realization assumed. |
| B4 KA-74 | −$4M | 3M−.5M×14=−4M; break-even mark 3/.5=6 | Reproduced for one |
|  |  |  | fixed fixture. |
| B4 KA-75 | 5% / 3.33% | 5×.1/10=.05; 5×.1/15=.0333 | Reproduced; excludes |
|  |  |  | structural source |
|  |  |  | changes. |
| B4 KA-76 | 95/136; 3/17 | Frozen 20 → 17 nonempty; 95/136; 3/20 | Reproduced with |
|  |  | empty | method/date caveats |
|  |  |  | in §4. |
| B4 KA-77 | $4.2M/$1.2M | 600k×(3+8−4); 600k×(3+3−4) | Reproduced; E130 is |
|  |  |  | an illustration. |

**Boundary of the arithmetic audit.** KA-11's gas and heat-value inputs have standard-condition [U] and its cited
source scripts contain a different intermediate Q than the final continuous formula; use the published KA-09
inputs when independently rebuilding the fixture. KA-24's normal-tail outputs can be reproduced by summing changes
in crossing probabilities across integer payload thresholds, but distribution tails and load truncation remain
assumed. B3 KA-54's complete synergy rows are not all printed in the KA table; only the stated total is checked.
B1/B3 reuse `GATE-AIR-01/02` for different gates: allocate unique global IDs before integration; a gate name alone
is not a pass receipt.

KA-11 independent evaluation: 53,730,247.5 × 35.3146667 × .75 × 1,012 / 10⁶ = 1,440,177 MMBtu/year;
27,533,551.8 similarly gives 738,005. A capacity 3,000 × .5 × 525,600 × 1,012 / 10⁶ = 797,861 MMBtu/year.
With AF(.08,10)=6.7101, NPV A/B is $12.476M/$22.646M for CAA and $9.665M/−$10.335M for inventory.
These are computed values of the assumed fixtures; standard conditions and the flat future flow remain [U].

Test-priority scores are arithmetic, not empirical test results. For example B2 T-X2: 2×3×2/(4×2×3)=0.5;
B3 T-1: 4×4×5/(3×3×2)=4.44; B4 T-8: 5×5×5/(2×2×1)=31.25, displayed as 31. Their subjective factors
do not establish that the test ran or that low-scoring rival hypotheses are false.
