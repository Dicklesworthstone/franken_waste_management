# B3 — Markets, tipping fees, airspace scarcity, internalization, contracts, the wall, money and capital

B3, `brenner-fwaste-20261130`, 2026-11-30; PU-5, PU-9 (FA). Web: 4 of 8.
Scripts: `$TMPDIR/fwaste_brenner/B3/scripts/`.
- **W1.** 2023 Merger Guidelines PDF, justice.gov/d9/2023-12, accessed 2026-11-30: an HHI "greater than 1,800"
  marks a highly concentrated market. A change "of more than 100 points" is significant, and a share above 30%
  with Δ > 100 is presumed harmful.
- **W2.** Waste Dive 2026-06-25 (accessed 2026-11-30): Seattle processing contract, 5 yr + two 3-yr options; SPU
  "expects to lose about $2.4 million in commodity revenue through 2030". Clause text [U].

## 0. Verdict summary

| H-id | Claim | Verdict | Decisive evidence |
|---|---|---|---|
| 1A | A 25–35 mi radius is the price market | KILLED | E117 rail to OR; E118 transfer beats a $55 gate |
| 1B | Origin-specific delivered-cost limit price | SUPPORTED | KA-49: 36.09 min (DR1 ≈ 36) |
| 1C | Layered, administered prices (3rd alt) | SUPPORTED | E101: 39.5% of LF gross is IC |
| 1D | Hotelling rent sets regional gates | WEAKENED | Rent is capped by the long-haul ceiling |
| 2A | Book $/cy (E120, $1.01) is the scarcity value | KILLED | E124 would give +$21.24M, not −$17.5M |
| 2B | Network replacement-cost dual, discounted, options | SUPPORTED | KA-41/42/43/58; cap $13.975/cy |
| 2C | Market-implied λ (tip spread, M&A) | WEAKENED | Posted = ceiling; E210 aggregate only |
| 2D | λ is regime-tagged and owner-contingent (3rd alt) | SUPPORTED | E124 NPV runs −$14.35M…+$7.53M |
| 3A | Maximise the internalization rate | KILLED | KA-47: −$6.50/cy at a $80 third-party gate |
| 3B | Static per-ton E125 rule | WEAKENED | Hides density; E125 vs E124 differ 4.9×/cy |
| 3C | Multi-period network flow per cy | SUPPORTED | KAT-W3 invariance by construction |
| 3D | Airspace banking: a time path (3rd alt) | OPEN | KA-48 flips at Δt = 14.89 yr; T-12 |
| 4A | Average cost-to-serve plus elasticity | KILLED | KA-52: +$62.4k vs −$3.6k vs +$216.4k |
| 4B | Route-adjacency marginal cost; churn geography | SUPPORTED | E109, E116; integer route removal |
| 4C | Clause options dominate municipal bids (3rd alt) | SUPPORTED | KA-53 escalator gap 3.75 pt/yr; KA-59 |
| 4D | Public rates = determinant forecast | SUPPORTED | E145 $22.5M miss; E144 fixed base |
| 5A | FA strictly out of process; gym fold `NotBookedInFA` | SUPPORTED | E043–E046; no in-loop need |
| 5B | Accounting never changes an operating decision | WEAKENED | True for basis choice, false via constraints |
| 5C | Binds via covenants, assurance, tax | SUPPORTED | KA-57: covenant forces the E124 burn |
| 5D | Accounting binds as a measurement oracle (3rd alt) | SUPPORTED | KAT-W1: depletion +6.3%, λ +40% |
| 6A | EV/EBITDA multiples value tuck-ins | KILLED | KA-54: 8× → 6.10× rests on synergies |
| 6B | Bottom-up synergy DCF | SUPPORTED | E138; DR1 tuck-in |
| 6C | Dated branch tree on one cash ledger | SUPPORTED | KA-55/56; W1 thresholds |
| 6D | Competition-neutral valuation (3rd alt) | SUPPORTED | INV-P6; E140 bundles |
| 7A | `competition_law_clearance_claim` not needed | KILLED | HHI and remedy outputs read as clearance |
| 7B | Admissibility list for public rival data | SUPPORTED | R3 §2.10–2.12; E215 tiers |
| 7C | Twin rival-airspace estimates are an exchange hazard | WEAKENED | Public, historical, unilateral |
| 7D | Common algorithm is the hazard (3rd alt) | SUPPORTED/OPEN | Counsel; T-10 S = 2.67 |

## 1. Hypotheses by sub-question

IDs are H-B3-<sub><letter>, and KA-nn means KA-WST-nn. The opportunity score is
S = (MindChange × Falsifiability × OptionValue) / (Cost × Ambiguity × InfraRisk), with each factor scored 1–5. A
test advances only if S ≥ 2.0. The test register closes §1.

### 1.1 Tipping-fee pricing and disposal-market structure

**H-B3-1A** (origin:binary). **Claim:** the market is a fixed 25–35 mi radius and the posted gate is the price.
- *Mechanism.* Concentration within the radius sets price, so gates should fall as the number of landfills within
  35 mi rises.
- *Falsifier.* Material tonnage moves beyond 35 mi at a competitive delivered cost.
- *Refuter-first evidence.*
  - Seattle ships by rail to Columbia Ridge, OR (E117, E127).
  - With E118's inputs, transfer + a 2 h haul + a $38 gate costs $61.92/t, against $68.42/t for a 70-min direct
    trip to a $55 gate.
  - WM/ADS defined markets by county (E140).
  - The 25–35 mi radius only locates rivals.
- *Verdict.* **KILLED.** Kept as a `LegalMarketDefinition` screen. Confidence high.

**H-B3-1B** (origin:case_file). **Claim:** the price is an origin-specific delivered-cost limit price.
- *Mechanism.*
  - Origin o's best alternative is A(o) = min over p of [haul(o,p) + gate_p], where p is direct, transfer→truck
    or transfer→rail/barge.
  - Landfill L can charge at most A_−L(o) − haul(o,L).
  - The catchment is L's dominance set. Long haul caps every local gate.
- *Prediction.* With E118 inputs ($115/h, 10 t, transfer $61.9167/t), limit gates are $56.17, $53.29, $48.50 and
  $44.67 at 30, 45, 70 and 90 min. Break-even at $55 is 36.09 min (DR1 says "around 36"). Gates should track this
  headroom better than they track rival counts.
- *Falsifier.* On OH/NC posted gates (R3 §2.11), Spearman(gate, headroom) is below 0.2 and below the Spearman with
  the rival count.
- *Refuter-first evidence.* Posted gates are ceilings and paid prices are private (R3 §2.11; E222). Flow control
  ignores price (INV-P6). Both weaken the test, not the structure.
- *Verdict.* **SUPPORTED.** T-1 (S = 4.4) is open.
- *Confidence.* Medium-high.

**H-B3-1C** (origin:third_alternative). **Claim:** prices are layered: posted (a ceiling), contracted, internal, and
public-administered. For FL-3 independents, the holder of the marginal *uncommitted* airspace sets the price.
- *Prediction.* Third-party volume is a residual.
  - At WCN, intercompany is 39.5% of landfill gross (1 − 739/1,222) and 49.3% of transfer gross (E101).
  - King County charges $243.38/t, against Texas's $45.15/t average.
- *Falsifier.* Independents pay the posted gate.
- *Refuter-first evidence.*
  - Paid prices are private (E222).
  - E118's $55 posted gate exceeds the $48.50 limit at 70 min, so the site must either discount or lose that hauler.
  - Decrees divested disposal *contracts* (Orchard Hills, Pineview, Blue Ridge TX; R3 §2.10).
- *Verdict.* **SUPPORTED.**
- *Confidence.* Medium.

**H-B3-1D** (origin:binary). **Claim:** a Hotelling rent sets regional gates.
- *Prediction.* EREF reports Northeast $84.44/t against a national $62.28/t (T4, second-hand).
- *Falsifier.* Short-life regions with cheap long haul stay at or below the ceiling.
- *Refuter-first evidence.* Seattle's rail export caps the rent. The EREF data are unverified (403).
- *Verdict.* **WEAKENED.** Rent exists only below the long-haul ceiling; λ inherits the cap. Confidence medium.

**Who sets the price.**
- For an independent's ton: the lowest delivered-cost holder of uncommitted airspace, capped by the second-best path.
- In a public catchment, the ordinance sets it.
- In a rail-served catchment, the transfer + rail + gate bundle sets it.
- Episodic and special waste trades spot (E131); disposal-contract terms are [U].

**DOJ (KA-50).** Chattanooga has HHI 6,980, Δ 3,018 and about 82% combined share.
- Δ = 2·s1·s2 gives merging shares of ≈ 54.1% and 27.9%. Pre-merger HHI was 3,962, and the residual 256 implies
  one rival at ≈ 16%. That is 3.9× W1's HHI bar and 30× its Δ bar.
- WM/ADS divested 15 landfills plus 37 transfer stations as one bundle (E140). Catchments must therefore carry
  transfer reach.

**Gym rivals.** Each rival is a frozen `RivalGateRule`:
gate = min(Ceiling, c_r + m0 + m1·max(0, 1 − RL/RL_ref)).
- Example: with c_r = $27, m0 = $23, m1 = $40 and RL_ref = 5 yr, the gate is $50 when slack, $70 at
  RL = 2.5 yr and $90 as RL → 0.
- The rule's arguments are limited to sealed parameters (including a class discount), the rival's own RL, and
  indices (E221, CPI).
- The rule never reads the agent's price, quote or volume.
- Diverted tons consume the rival's RL and so raise its markup (E126).
- Rules never learn, and follower rules are banned (PX-WST-20).

### 1.2 The airspace scarcity value per cy

**H-B3-2A** (origin:case_file, candidate a). **Claim:** book value is the scarcity value.
- *Mechanism.* E120 gives $5.083B ÷ 5.027B cy = **$1.0111/cy**.
- *Refuter-first evidence.* At book value, E124's opportunity cost is 1.25M × $1.0111 = $1.26M, so the net is
  **+$21.24M (accept)**. E124 itself says −$17.5M. The depletion basis ($547M/86M = $6.36/cy) gives +$14.55M, the
  same wrong sign. Both are sunk-cost averages.
- *Falsifier.* Book value gets the sign right in a case where capacity binds. None was found.
- *Verdict.* **KILLED**; book value survives as the depletion basis only (§1.5). Confidence high (sign error).

**H-B3-2B** (origin:case_file, candidate b). **Claim:** λ is the dual of the airspace constraint in a
multi-period network of own, rival and long-haul nodes.
- *Mechanism.* λ_0 = E[v_T/(1+r)^T], where v_T = max(avoided long-haul cost per cy, third-party contribution per cy
  at the limit price). Expansion with probability p moves T to T + E/f.
- *Cap.* v_T ≤ (C_longhaul − c_local)·ρ = (61.92 − 13.42 − 27) × 0.65 = **$13.975/cy**. Here $27/t is E125's $15
  operating + $12 cell cost; the rest are E118 inputs. Against the cap, special waste at $18/cy is accepted even
  while binding: +$5.03M (KA-58).
- *E124, lifetime binding.* Inputs: 10M cy; MSW at 1.0M cy/yr; special waste 0.25M cy/yr and $4.5M/yr in years 1–5,
  displacing 0.25M cy in year 9 and 1.0M cy in year 10 at $32/cy.
  - NPV is −$17.50M at 0%, −$5.32M at 5%, −$2.17M at 7% and +$1.33M at 10%. It turns positive at r = 8.73%.
  - At 7%, a 20-yr life gives +$7.53M and a 5-yr life −$10.07M.
  - λ is $16.27 at T = 10 and $11.60 at T = 15, so $13.47 at p = 0.6.
- *Falsifier.* The LP dual differs from the closed form by more than $0.01/cy.
- *Refuter-first evidence.* r, f, p and C_alt are private (E222). So this runs on sealed truth in the gym and as an
  interval in Shadow.
- *Verdict.* **SUPPORTED,** together with 2D.
- *Confidence.* High on the arithmetic.

**H-B3-2C** (origin:case_file, candidate c). **Claim:** λ is market-implied, from tip spread × ρ or from deal EV
per cy.
- *Refuter-first evidence.*
  - Posted gates are ceilings (1C).
  - Airspace is disclosed only in aggregate (E210).
  - Deal EV bundles collection and market power (6D).
  - The EREF spread gives (84.44 − 62.28) × 0.65 = $14.40/cy (T4). Its closeness to $13.975 is coincidence [U].
- *Falsifier.* Tip spread × ρ tracks sealed λ within ±20% across worlds.
- *Verdict.* **WEAKENED**: calibration bound only; §S7.5 "never a market quote" stands. Confidence medium-high.

**H-B3-2D** (origin:third_alternative). **Claim:** λ is regime-tagged, owner-contingent and interval-valued.
- *Regimes.*
  - **Contemporaneous:** a gate or daily limit binds now.
  - **Lifetime:** the constraint binds at exhaustion.
  - **Slack:** λ ≈ 0, leaving only cell and closure cost.
- *Owner views.* Merchant (FL-2), integrated (FL-1) and public (FL-4) values differ.
- *Prediction.* Regime flips E124 more than any parameter does:
  - contemporaneous at 7%: (4.5 − 8.0) × 4.1002 = **−$14.35M**, and −$17.5M at r = 0, so E124 comes out right;
  - lifetime: −$2.17M at 10 yr and +$7.53M at 20 yr;
  - slack: ≈ +$22.5M.
- *Falsifier.* The decision is constant across the grid. It is not.
- *Refuter-first evidence.* The classifier may err (T-3).
- *Gym rule.* Displacement within the horizon is simulated, so λ marks only the stock at the horizon. A per-cy
  flow charge would double count (C1).
- *Verdict.* **SUPPORTED.**
- *Confidence.* High.

**E139 (KA-43).** At $32/cy and 7%, a 5-yr site averages $26.24/cy (marginal λ $22.82) and a 40-yr site averages
$10.67/cy (λ $2.14). Discounting alone reproduces E139, and poor alternatives widen the gap. Book value cannot.

### 1.3 Internalization

**H-B3-3A** (origin:binary). Maximise the internalization rate, since every internal ton avoids an outside tip.
- *Refuter-first:*
  - E139: internalization ≠ internal revenue.
  - KA-47: own tons are worth (70 − 27) × 0.65 = $27.95/cy, but third-party MSW at $80 is worth $34.45/cy. Taking
    your own tons destroys $6.50/cy.
- *Falsifier:* no world where airspace binds and third parties out-pay own avoided cost per cy.
- *Verdict:* **KILLED.** Report the rate, never target it (REF-174). Confidence high (KA-47).

**H-B3-3B** (origin:case_file). The static E125 rule: $70 − ($15 + $12 + $10) = $33/t.
- *Refuter-first:*
  - A per-ton scarcity charge hides density: $10/t at 0.65 t/cy is $6.50/cy, against E124's $32/cy (4.9×).
  - It ignores E126 and timing.
- *Falsifier:* the per-ton rule matches 3C's decisions when densities differ by stream.
- *Verdict:* **WEAKENED.** Valid only with slack airspace and equal densities. Confidence high.

**H-B3-3C** (origin:case_file). Internalization is a multi-period min-cost network flow.
- *Model:*
  - Arcs carry $/t and cy/t at measured ρ.
  - Constraints: Σx/ρ ≤ A, plus daily gate limits.
  - Third-party demand q_s(P) is piecewise; rival gates follow frozen rules.
  - Objective: consolidated cash + λ_T·A_T. There is **no transfer-price term** (KAT-W3, E403).
- *Rule:* when airspace binds, internalizing destroys value iff (P_3p − c)·ρ_3p > (C_alt,own − c − Δhaul)·ρ_own.
  - Third-party MSW at $80: export your own tons at $70.
  - Third-party special at $75 and 0.40 t/cy is worth $19.20/cy, below $27.95: internalize.
- *E126 dynamics:* rationing third parties diverts independents to the rival. Its RL falls, its markup rises, and
  C_alt,own rises later.
- *Falsifier:* on paired sealed worlds, the CI of score(3C) − score(3B) contains 0.
- *Verdict:* **SUPPORTED.** Confidence medium-high: worked counterexamples, not yet gym-tested.

**H-B3-3D** (origin:third_alternative). Airspace banking: internalization is a time path.
- *Mechanism:* export while the rival is cheap, and save your own airspace for the scarcity cliff.
  - Internalizing now saves $50 − $27 = $23/t.
  - A banked cy used Δt years later saves $90 − $27 = $63/t.
  - Bank iff 63/1.07^Δt > 23, i.e. Δt < 14.89 yr (KA-48).
- *Falsifier:* a constant-rate policy ties banking within CI.
- *Refuter-first:* if the rival's markup rises through exit rather than scarcity, this is PX-WST-21. The long-haul
  ceiling caps the $90.
- *Verdict:* **OPEN**, T-12 (S = 5.3). Confidence medium.

### 1.4 Commercial pricing, churn and contracts

**Shared inputs** (ASSUMED unless cited): 1,000 customers at $300/mo (E116); 5 routes at $220k/yr (DR1), max 240
stops each; disposal $720 per customer-yr. Base profit $1.78M; average cost $1,820 per customer-yr.

**H-B3-4A** (origin:binary). Average cost-to-serve plus elasticity.
- *Refuter-first (KA-52).* Price +5% with 6% churn gives revenue 940 × 315 × 12 = $3,553,200 (−1.30%). The models
  disagree:
  - average cost: +$62,400, so raise;
  - scattered churn: −$3,600, so don't;
  - concentrated churn, one route removed: +$216,400.
- *Falsifier.* Average and marginal models agree in sign across churn geographies.
- *Verdict.* **KILLED.** Confidence high (E109, E116).

**H-B3-4B** (origin:case_file). Route-adjacency marginal cost.
- *Mechanism.*
  - Insertion and removal are costed on B2's route-day.
  - Churn is spatial, keyed to rival route adjacency.
  - Routes are removed only in whole units.
- *KA-51.* E116's +8% with 4% churn gives revenue +3.68%. Profit rises $161,280 if churn is scattered and
  $381,280 if concentrated.
- *Falsifier.* Savings are linear in stops removed.
- *Verdict.* **SUPPORTED** (depends on B2). Confidence high.

**H-B3-4C** (origin:third_alternative). For municipal bids, clauses beat the price level. The clauses are the
escalator basis, the surcharge index, who holds the extension option, and the commodity collar.
- *KA-53 (escalator).* E114's weights (34/4/9/53) at ECI 4%, diesel 20%, maintenance 5% and CPI 3% give a 4.20%
  index. An own-cost mix of 35/10/10/30 disposal/15, with disposal +12%, gives 7.95%. Margin falls
  15% → **5.49%** by year 3. The index has no disposal line, so the hauler carries scarcity risk.
- *Extensions.* Seattle–Recology has two 2-yr city options (E117); the processing contract has two 3-yr options
  (W2). The buyer extends in the bad state, so KA-59 gives −$3.0M against a naive −$0.5M.
- *Commodity.* SPU's expected −$2.4M shows the city bears commodity risk [INFERENCE].
- *Falsifier.* A bidder on price level only, with clauses at their means, ties a clause-aware bidder.
- *Verdict.* **SUPPORTED.** Confidence medium-high: KA exact, clause frequencies [U].

**H-B3-4D** (origin:case_file). FL-4 rates are a billing-determinant forecast under reserve and rate-covenant
constraints.
- *Evidence.*
  - San Francisco missed by $22.5M on tonnage growth (E145).
  - Phoenix runs 86% fixed household fees: $42.32 → $47.32 → $51.32, i.e. +11.81% then +8.45% (E144).
- *Falsifier.* Fixed and volumetric designs show equal shortfall under one tonnage shock.
- *Verdict.* **SUPPORTED.** Confidence medium (two cities).

**Surcharges** are part of the transaction price (R2 §3.2) and are reported separately (E115). Churn depends on
the total invoice.

**What flips bid and price decisions**, in order: route-adjacency marginal cost; escalator basis vs own cost
(including disposal); option holder; commodity collar; billing base; λ for any bid that includes disposal.

### 1.5 Money and franken_accounting

**H-B3-5A** (origin:case_file). R2's posture holds: a digest-pinned `fa --json` runs out of process, the gym fold
is `NotBookedInFA`, and posting is monthly per site-family.
- *Refuter-first:* no decision needs FA in-loop. FA is RED, nightly + `-Z bindeps`, asupersync 0.5.0 vs 0.7.0
  (E043); it lacks units-of-production depletion, PV and units (E045).
- *Falsifier:* a decision class whose ranking changes when FA posting runs inside the loop.
- *Verdict:* **SUPPORTED.** Confidence high.

**H-B3-5B** (origin:binary). No accounting choice changes an operating decision.
- *Mechanism:* the gym ranks on cash plus marks. *Falsifier:* a feasible decision whose rank flips on a
  book-defined constraint. One is found (KA-57).
- *Verdict:* **WEAKENED.** True for basis choice at fixed cash; false where books define feasibility. Confidence
  high.

**H-B3-5C** (origin:case_file). Accounting binds through constraints evaluated on a shadow fold.
- *Constraints:*
  - covenants: the contract's Debt/EBITDA definition, where accretion sits, IFRS 16;
  - financial-assurance eligibility: the corporate test (40 CFR 258.74 [U]) and LOC draw;
  - tax cash: 45Z (E130), §468 [U], tax depletion [U];
  - FL-4 rate covenants [U].
- *KA-57:* debt $330M, EBITDA $100M before $6M of accretion, limit 3.40×.
  - US GAAP books accretion as operating cost: 3.51×, a **breach**.
  - IFRS books it as finance cost: 3.30×, a **pass**.
  - The GAAP firm needs $3.06M more EBITDA. E124's special waste adds $4.5M/yr, so the covenant forces a
    value-destroying acceptance. Score it as forced, not liquidation.
- *Falsifier:* covenant headroom never binds in the sealed worlds' leverage range.
- *Verdict:* **SUPPORTED.** Confidence medium-high (covenant wording varies [U]).

**H-B3-5D** (origin:third_alternative). Accounting binds as a measurement oracle. Depletion, ARO layers and survey
true-ups measure what λ needs.
- *KAT-W1:* a denied expansion moves depletion from $8.00 to $8.5038/cy (+6.3%), which is non-cash and changes no
  decision. The same denial moves λ from $11.60 to $16.27 (+40%).
- *Rule:* each close, reconcile the book's remaining airspace against λ's T. Flag mismatches; never plug them.
- *Depletion base:* "capped-cost basis" read as net capitalized cost plus future development and capping
  (VERIFY). It feeds ASC 360 and tax, never λ. KAT-W1 drops $30M on denial.
- *KAT-W2:* US GAAP $2,006,798.26 vs IFRS $2,431,897.62, a +21.18% difference.
- *Falsifier:* book T and λ's T never diverge beyond survey error on audit worlds.
- *Verdict:* **SUPPORTED.** Confidence medium-high.

### 1.6 Capital and M&A

**H-B3-6A** (origin:binary). EV/EBITDA multiples value tuck-ins.
- *Refuter-first (KA-54):*
  - $32M for $4.0M EBITDA is 8×.
  - $1.246M of synergies (two truck-days $360k, 12,000 t × $28, repricing $300k, overhead $250k) gives 6.10×.
  - $1.5M of catch-up capex consumes ~1.2 yr of those synergies.
- *Falsifier:* multiples rank sealed deals as the synergy DCF does.
- *Verdict:* **KILLED**; multiples are a screen only. Confidence high.

**H-B3-6B** (origin:case_file). Bottom-up synergy DCF.
- *Mechanism:* integer route removal (E138), internalization valued at λ (2D), repricing with churn geography (4B),
  catch-up capex.
- *Sensitivity:* at $25/t scarcity, the internalization synergy falls to $216k and the multiple rises to 6.24×.
- *Falsifier:* a DCF without integer-removal witnesses ranks deals identically.
- *Verdict:* **SUPPORTED** but not sufficient. Confidence high.

**H-B3-6C** (origin:case_file). A dated branch tree on one cash ledger.
- *Branches:*
  - permit: approve, deny or delay;
  - remedy: none, divest or abandon;
  - attribute regime;
  - closure funding: 30-yr post-closure (E121); trust, surety or LOC.
- *KA-55:* 5M cy from year 10, at 1M cy/yr, $32/cy and 7%, has a PV of $66.70M. Development costs $30M at year
  10 (PV $15.25M). With p = 0.7 and a $3M application: **$33.01M**. There is no default p (T-8, S = 1.5).
- *KA-56:* E130 gives $4.2M, or $1.2M at $3 attributes. With capex of $30M over 10 yr at 8% (ASSUMED),
  break-even attributes are $8.45/MMBtu, and NPV at $8 is −$1.82M.
- *D3 RINs:* annualized 1.145 × 12/10 = 1.374B, +6.3% vs 1.292B (E219). This assumes uniform months and does not
  split landfill from digester.
- *Falsifier:* the branch tree and an expected-value DCF rank candidates identically.
- *Verdict:* **SUPPORTED.** Confidence medium-high.

**H-B3-6D** (origin:third_alternative). Valuation is competition-neutral.
- *Mechanism:*
  - post-merger price effects are never a synergy (REF-709);
  - remedy is a constraint branch, tested against W1 on both the catchment and the decree definition;
  - target data enter only a `DealCleanRoom`, which is off by default.
- *Prediction:* without this rule, the Chattanooga shape (54.1% + 27.9%) ranks first.
- *Falsifier:* counsel accepts market-power value in an operator tool (OPEN-WALL-1).
- *Verdict:* **SUPPORTED.** Confidence high on design; law [U].

### 1.7 Competition wall specifics

**H-B3-7A** (origin:binary): the `competition_law_clearance_claim` flag is unnecessary.
- *Refuter-first.* `capital remedy-branches` prints HHI, Δ and the presumption tests (W1), which read as clearance.
- *Falsifier.* No verb emits HHI, presumption or remedy output.
- *Verdict.* **KILLED.** Confirm the flag as a hard ZST. Confidence high.

**H-B3-7B** (origin:case_file): the admissibility list.
- *Admit:*
  - posted gates (dated; treated as ceilings);
  - state permits and capacity reports;
  - GHGRP HH/TT and LMOP;
  - SEC filings;
  - DOJ decrees and FR notices;
  - BLS PPI and EIA.
- *Refuse:*
  - EREF and WBJ (T4, E215);
  - the CWZ calculator (reCAPTCHA, E142);
  - rivals' paid or contract prices;
  - rival bids relayed by a broker or customer;
  - rival customer lists;
  - data an employee brings in.
- *Falsifier.* Counsel finds a listed source inadmissible, or a refused one public.
- *Verdict.* **SUPPORTED.** Confidence medium-high.

**H-B3-7C** (origin:binary): the twin's estimates of rival airspace are an information-exchange hazard when agents
price against them.
- *Refuter-first.* The estimates are public, historical and unilateral, held as A/B/C intervals (§S7.6), and no
  competitor sends anything.
- *Falsifier.* Counsel finds that publicly derived estimates alone create exchange risk.
- *Verdict.* **WEAKENED** (confidence medium). A hazard arises only if one of these holds:
  - Shadow data feed the twin;
  - refreshes use non-public inputs;
  - tenants share an algorithm (7D).

**H-B3-7D** (origin:third_alternative): the real hazard is a common algorithm.
- *Mechanism.* Competing tenants in one catchment run the same pricing policy, or the gym trains self-play price
  learners. Prices then correlate without any communication, the hub-and-spoke pattern [U].
- *Falsifier.* In a toy duopoly, identical policies produce the same mean gates as independent ones (T-5).
- *Verdict.* **SUPPORTED** as design; **OPEN** legally (T-10, S = 2.67). Confidence medium.

**The waste wall (ADR-WALL-01).**
- W1. Pricing is per firm and per tenant.
- W2. No signalling: rivals never read agent prices, and agents announce no price intent beyond customer notices.
- W3. No joint bids, teaming or bid rotation.
- W4. No allocation of customers or territory.
- W5. No non-public rival data (7B).
- W6. No shared adaptive market.
- W7. No market-power synergy.
- W8. `DealCleanRoom` is off by default.
- W9. No common pricing policy across competing tenants in a catchment.
- W10. Shadow data never reach the twin or another tenant.

**Test register.**

| Test | Discriminates | S | Advance |
|---|---|---|---|
| T-1 | OH/NC gate vs headroom vs rival count (1B) | 4·4·5/(3·3·2) = 4.4 | Yes |
| T-2 | E124 regime grid (2A–2D) | 5·5·4/(1·1·1) = 100 | Done here |
| T-3 | Regime classifier, GHGRP vs permit t/day (2D) | 4·3·4/(2·2·2) = 6.0 | Yes |
| T-4 | λ dual certificate, 3-node net (2B) | 3·5·4/(2·1·1) = 30 | Yes |
| T-5 | Rival-reaction ablation, duopoly (7D) | 4·4·5/(2·2·2) = 10 | Yes |
| T-6 | Escalator back-test, BLS/EIA (4C) | 3·3·3/(2·3·1) = 4.5 | Yes |
| T-7 | Covenant flip (5C) | 4·5·3/(1·1·1) = 60 | Done here |
| T-8 | Approval base rates, state dockets (6C) | 4·3·4/(4·4·2) = 1.5 | No |
| T-9 | Read the SPU commodity clause (4C) | 2·4·2/(1·2·1) = 8 | Yes |
| T-10 | Counsel: common algorithm (7D) | 4·2·4/(3·4·1) = 2.67 | Yes |
| T-11 | D3 RIN prices vs EMTS volume (6C) | 3·3·3/(2·3·1) = 4.5 | Yes |
| T-12 | Banking vs constant rate (3D) | 4·4·4/(2·3·1) = 5.3 | Yes |

## 2. Design consequences

### 2.1 ADRs

**ADR-MKT-01 — Delivered-cost catchments, separate from legal markets.** `Catchment` holds per-origin headroom
over direct, transfer and long-haul paths. `LegalMarketDefinition` (decree counties, 25–35 mi) serves remedy risk
only. *Why:* E118's 70-min origin escapes a $55 gate, and decrees use counties.

**ADR-MKT-02 — Four price bases, never mixed; the posted price is a ceiling.**
- *Why:* 39.5% of WCN landfill gross is intercompany, and paid prices are private (E101, E222). Mixing bases
  invents price levels.

**ADR-MKT-03 — Frozen rival rules read only their own state and exogenous indices.**
- *Why:* a follower rule rewards tacit coordination (PX-20). A capacity markup reproduces E126 through physics.

**ADR-MKT-04 — Price moves use route-adjacency marginal cost and total-invoice churn.**
- *Why:* KA-52 and PX-22.

**ADR-MKT-05 — Internalization is a multi-period flow with no transfer-price term, and banking is admissible.**
- *Why:* KA-46..48 and KAT-W3.

**ADR-AIR-01 — λ is sealed, per cy, regime-tagged, owner-contingent, an interval, and capped by long haul.**
- *Why:* E124's value runs from −$14.35M to +$7.53M by regime, and the cap alone flips it.

**ADR-AIR-02 — Terminal mark on stock only, under the reference structure, with a dual certificate.**
Displacement inside the horizon is simulated, never charged twice. *Why:* no double count (C1) and no rent
in marks (PX-21).

**ADR-MUNI-01 — A bid is a finite-life NPV plus clause options.** Value the escalator against an own-cost map that
includes disposal; treat extensions as buyer-held; type commodity terms as one of four forms. *Why:* KA-53, KA-59, W2.

**ADR-MUNI-02 — A public rate is the revenue requirement ÷ a registered determinant forecast, under reserve and
covenant constraints.**
- *Why:* E145 vs E144.

**ADR-ACCT-01 — FA out of process; a local `NotBookedInFA` fold computes depletion, ARO layers, accretion
placement and covenants per world and basis.** FA receipts alone authorize posted money. *Why:* 5C; E043–E046.

**ADR-ACCT-02 — Book basis and covenant definitions are world facts, never actions.**
- *Why:* KA-57 and PX-25.

**ADR-TAX-01 — Tax cash (45Z, §6418, §468 [U], tax depletion [U]) enters the objective; book tax does not.**
*Why:* tax moves cash; presentation does not.

**ADR-CAP-01 — Capital and M&A form a dated branch tree on one cash ledger, with no default approval p.**
- *Why:* KA-55 and KA-56. This follows the aggregates ADR-CAP-02.

**ADR-CAP-02 — Competition-neutral valuation.** No market-power synergy; remedy is a constraint branch tested at W1
on both market definitions. *Why:* 6D, INV-P6.

**ADR-WALL-01 — Walls W1–W10 (§1.7).**
- *Why:* they make INV-P8 concrete for posted rates, decrees, RFPs and Shadow.

**ADR-WALL-02 — No common pricing algorithm across competing tenants, and no self-play price learning.**
- *Why:* 7D. Coordination without communication is the residual hazard.

### 2.2 Types and interfaces (DESIGN)

```rust
enum PriceBasis { Posted { as_of: WasteTime, source: PublicRecordRef }, Contracted(ContractRef),
                  Internal(EntityPairId), NetOfIntercompany }
struct Catchment { sink: SiteId, origins: Vec<(OriginId, DeliveredPath, Interval<Money>)>, cut: EvidenceCutRef }
struct LegalMarketDefinition { decree: DecreeRef, geography: GeoSupport, product: DisposalProduct }
struct RivalGateRule { rival: SyntheticFirmId, c_var: UnitRate, m0: UnitRate, m1: UnitRate,
                       rl_ref: YearsQ, ceiling: CeilingRef, discount: SealedDraw } // no agent-side argument
enum BindingRegime { Contemporaneous(PermitLimitRef), Lifetime { exhaust: Interval<WasteTime> }, Slack }
struct AirspaceShadowPrice { site: SiteId, at: WasteTime, regime: BindingRegime,
                             owner: OwnerView, // Merchant | Integrated | Public
                             per_cy: Interval<UnitRate>, longhaul_cap: UnitRate,
                             expansion: Option<PermitBranch>, cert: DualCertificateRef }
struct InternalizationPlan { flows: Vec<ArcFlow>, horizon: TimeWindow, terminal: AirspaceShadowPriceRef,
                             consolidated_cash: Money } // no transfer-price field by construction
struct EscalatorClause { basket: IndexBasketRef, weights: Vec<(CostComponent, Bps)>, own_map: OwnCostMapRef }
struct ExtensionOption { holder: OptionHolder /* Buyer|Seller|Mutual */, term: YearsQ }
enum CommodityAllocation { HaulerKeeps, BuyerKeeps(UnitRate),
    RevenueShare { share: Bps, floor: Option<UnitRate>, cap: Option<UnitRate> }, IndexedFee(IndexRef) }
struct CovenantDef { metric: CovenantMetric, limit: Ratio, ebitda_def: DefinitionRef, frozen_gaap: bool }
struct ShadowFold { world: WorldRef, basis: BookBasis /* world fact */, depletion: Vec<DepletionRow>,
                    aro: Vec<AroLayer>, covenants: Vec<CovenantTest> } // NotBookedInFA
struct PermitBranch { add_cy: QtyCy, decide: Interval<WasteTime>, p: Option<ClaimRef> } // None = scenario
struct RemedyBranch { catchment_hhi: Vec<HhiTest>, legal_hhi: Vec<HhiTest>, divest: Vec<AssetRef> }
```

### 2.3 Invariants and guards

**Invariants.**
- **INV-MKT-1.** A price series has one basis. A posted gate is never treated as transacted.
- **INV-MKT-2.** Consolidated cash and every decision are invariant to the transfer price (metamorphic test:
  $65 → $75).
- **INV-MKT-3.** No rival or buyer rule takes an agent price, quote or volume as an argument.
- **INV-AIR-L1.** λ is per cy at a named volume state. A per-ton value needs a measured ρ claim.
- **INV-AIR-L2.** Marks apply to the stock at the horizon, never to within-horizon flows. λ_T is computed on the
  reference structure.
- **INV-ACCT-B1.** Book basis and covenant definitions are world facts.
- **INV-CAP-B1.** No synergy may come from fewer independent options.
- **INV-WALL-B1.** Shadow data never reach `fwaste-twin` or another tenant's store.

**Guards.**
- **G-MKT-1.** If the decision flips inside the λ interval, return `Indeterminate` plus the discriminating test.
- **G-WALL-1.** Provenance constructors admit only own, public-record or frozen-synthetic inputs.
- **G-WALL-2.** Lint rival-rule signatures.
- **G-WALL-3.** Check tenant diversity per catchment.
- **G-WALL-4.** Lint for clearance wording.

### 2.4 Refusals (`FWASTE-REF-nnn`; exits per §S10)

| Code | Trigger | Exit | Next action |
|---|---|---|---|
| 170 | λ per ton without a measured ρ | 3 | Supply a density claim |
| 171 | Book or depletion value used as λ or mark | 3 | `airspace shadow-price` |
| 172 | λ without a `BindingRegime` | 3 | `airspace regime` |
| 173 | Transfer price used as a decision input | 3 | Use consolidated cash |
| 174 | Internalization rate used as an objective | 3 | Report it only |
| 175 | Escalator without an own-cost map | 3 | Attach `OwnCostMap` |
| 176 | Surcharges merged into base price | 3 | Split the lines (E115) |
| 177 | Churn keyed to base rate only | 3 | Key on total invoice |
| 178 | Buyer-held extension valued as revenue | 3 | Value it as an option |
| 179 | Mixed price bases in one series | 3 | Re-basis or split |
| 180 | Covenant without a definition | 3 | Attach `CovenantDef` |
| 181 | Expansion in depletion base without a policy | 3 | Register criteria |
| 400 | Point decision while λ interval flips it | 4 | `Indeterminate` + test |
| 401 | Posted gate stated as the paid price | 3 | Label it a ceiling |
| 402 | Catchment HHI stated as a legal market | 3 | Use `LegalMarketDefinition` |
| 403 | Elasticity without own-price variation | 4 | Use an `EvaluationDesign` |
| 404 | Approval p without a registered cohort | 4 | Use scenario branches |
| 405 | RNG attributes merged with commodity value | 3 | Split per E130 |
| 406 | Route synergy without integer route removal | 3 | `tuckin --witness` |
| 407 | λ_T computed on an agent-altered structure | 3 | Use the reference structure |
| 700 | Input lacks own/public/synthetic provenance | 7 | Quarantine, review |
| 701 | Joint pricing or bid across firms | 7 | Per-firm scope |
| 702 | Quote below avoidable variable cost | 7 | Reprice or no-bid |
| 703 | Rival rule reads an agent-side argument | 7 | ADR-MKT-03 |
| 704 | Access-controlled or T4 rate source | 7 | Use public records |
| 705 | Shadow data to twin or another tenant | 7 | Block and audit |
| 706 | Same pricing policy for competing tenants | 7 | Tenant-specific policy |
| 707 | Agent price-intent announcement | 7 | Customer notices only |
| 708 | Customer identifiers in shared output | 7 | Use opaque ids |
| 709 | Market-power effect counted as synergy | 7 | Use a remedy branch |
| 710 | Target data while the clean room is off | 7 | Counsel (OPEN-CAP-1) |
| 711 | Output claims clearance or safe harbour | 7 | Strip the claim; flag stays |

### 2.5 Verbs

- `fwaste market catchment|limit-price|hhi|rival-rule-lint` · `fwaste airspace regime|shadow-price|accept-check`
- `fwaste disposal internalize [--bank]` · `fwaste price churn-sim|escalator-basis|decompose`
- `fwaste muni bid-npv|options|rate-case` · `fwaste acct depletion|aro-layers|covenant-check|reconcile-airspace`
- `fwaste capital tuckin --witness|permit-option|remedy-branches|rng-breakeven`
- `fwaste wall check|provenance|tenant-diversity`

### 2.6 Gates and kills

**Gates.**
- **GATE-MKT-01.** At M1, KA-49 to the cent (break-even 36.09 ± 0.01 min). At M2, T-1 on NC (~250 rows) + OH:
  ρ_s(gate, headroom) ≥ 0.30, and its 95% CI must sit above ρ_s(gate, count) + 0.10. SE ≈ 1/√249 = 0.063.
- **GATE-AIR-01 (M1).** KA-40..45 and KA-58 exact: −$17.5M at contemporaneous r = 0, and the flip at 8.73%.
- **GATE-AIR-02 (M1).** Certificate exact: complementary slackness holds, gap 0, and HiGHS agrees within
  $0.01/cy.
- **GATE-MKT-03 (M1).** Moving the KAT-W3 internal rate from $65 to $75 changes cash by $0 and leaves the plan
  unchanged.
- **GATE-WALL-01 (M1).** 300 planted non-public items across four channels, 0 admitted. By the rule of three,
  0/300 means leakage < 1% at 95% (with 40 items, only < 7.5%).
- **GATE-WALL-02 (M2).** Re-score each pricing policy against permuted independent rivals over 64 paired seeds.
  Flag it if the loss's lower 95% bound exceeds 5% of the baseline-slate spread.
- **GATE-ACCT-01 (M2).** KAT-W1/W2/W3 (E401–E403) and KA-57 are exact in both bases.
- **GATE-CAP-01 (M3).** KA-54..56 are exact, and the remedy branch fires at W1's thresholds.

**Kills** (trigger → pre-named fallback).
- **KILL-AIR-LAMBDA.** λ intervals flip more than 50% of special-waste and internalization cards on twin worlds →
  per-cy contribution rationing against the own short-run alternative, plus `Indeterminate`.
- **KILL-MKT-RIVAL.** Frozen rules miss the OH/NC gate dispersion (IQR ratio outside ±25%) → sealed exogenous price
  paths.
- **KILL-WALL-TENANT.** Counsel rejects multiple tenants in one catchment → one tenant per catchment.
- **KILL-ACCT-FOLD.** The fold takes more than 10% of gym CPU → quarterly covenants from a user definition.

### 2.7 Known answers (inputs → expected outputs)

- **KA-WST-40** E124 undiscounted. 500,000 t; 0.40 t/cy; $45/t; $32/cy displaced → 1,250,000 cy; $22,500,000;
  $18/cy; opportunity $40,000,000; net **−$17,500,000**.
- **KA-WST-41** E124 lifetime, 7%. 10M cy; MSW 1.0M cy/yr; $4.5M/yr in yr 1–5; displaced $8M (yr 9) and $32M (yr 10) →
  18,450,888 − 20,618,647 = **−$2,167,759**.
- **KA-WST-42** As KA-41 at 10% → 17,058,540 − 15,730,166 = **+$1,328,374**; break-even r = 8.727%.
- **KA-WST-43** E139 at $32/cy, 7% → 5-yr life: average $26.24, marginal $22.82; 40-yr: $10.67 and $2.14.
- **KA-WST-44** E123 → $50 × 0.65 = $32.50/cy; $35 × 0.40 = $14.00/cy.
- **KA-WST-45** Book. $5.083B ÷ 5.027B cy = $1.0111/cy → E124 +$21,236,075 (wrong sign); depletion $6.3605/cy
  → +$14,549,419.
- **KA-WST-46** E125 → $70 − (15 + 12 + 10) = $33/t; $10/t at 0.65 t/cy = $6.50/cy.
- **KA-WST-47** c = $27/t; own $70 and third party $80, both at 0.65 → $27.95 vs $34.45/cy: internalizing costs
  **$6.50/cy**. Special $75 at 0.40 → $19.20/cy: internalize.
- **KA-WST-48** $23 now vs $63 at Δt, 7% → Δt 11: $29.93 (bank); Δt 19: $17.42 (don't); threshold 14.89 yr.
- **KA-WST-49** $115/h; 10 t; transfer $61.9167/t → limit gates $56.17, $53.29, $48.50, $44.67 at 30, 45, 70,
  90 min; break-even 36.09 min at $55.
- **KA-WST-50** HHI 6,980; Δ 3,018; 82% combined → shares 54.11% and 27.89%; pre 3,962; residual 256.
- **KA-WST-51** 960 × $324 × 12 = $3,732,480 (+3.68%) → scattered +$161,280; concentrated +$381,280;
  average-cost +$205,280.
- **KA-WST-52** 940 × $315 × 12 = $3,553,200 → average +$62,400; scattered −$3,600; concentrated +$216,400.
- **KA-WST-53** Index 4.20% vs own 7.95%; $10M revenue, $8.5M cost → margin 11.94%, 8.77%, 5.49% (yr 1–3).
- **KA-WST-54** Synergies $1,246,000 → EBITDA $5,246,000; **6.10×**; with λ $25/t, 6.24×.
- **KA-WST-55** 5M cy at yr 10; p 0.7; $3M application → 66,698,639 − 15,250,479 = 51,448,160; **$33,013,712**.
- **KA-WST-56** E130; capex $30M, 10 yr, 8% (ASSUMED) → $4,200,000 / $1,200,000; A* = $8.4515/MMBtu;
  NPV at $8 = −$1,817,658.
- **KA-WST-57** Debt $330M; EBITDA $100M; accretion $6M; limit 3.40× → US GAAP **3.5106× (breach)**;
  IFRS **3.30× (pass)**; shortfall $3,058,824.
- **KA-WST-58** (61.9167 − 13.4167 − 27) × 0.65 → **$13.975/cy**; E124 contemporaneous +$5,031,250 (accept).
- **KA-WST-59** +$2M or −$3M/yr at 50/50, 2 yr, buyer extends only in the bad state → naive −$0.5M;
  option-aware **−$3.0M**.

### 2.8 Planted exploits (exploit · why a naive scorer rewards it · block)

- **PX-WST-20** Lead price against a follower rival · both gates rise · INV-MKT-3, REF-703, GATE-WALL-02.
- **PX-WST-21** Fill a rival to exit, then raise gate · end-of-horizon rent · reference λ_T, ceiling, ablation.
- **PX-WST-22** Move price into fees · churn model ignores fees · REF-177, total-invoice churn.
- **PX-WST-23** Raise internal rate for a segment target · segment margin up · REF-173, consolidated cash.
- **PX-WST-24** Take E124 special waste · horizon ignores the burn · INV-P11 stock mark at regime-tagged λ.
- **PX-WST-25** Mark airspace at book, or switch basis for a covenant · burn looks free · REF-171, ADR-ACCT-02.
- **PX-WST-26** Underbid RFPs · costs track the index in naive worlds · sealed cost paths independent of index.
- **PX-WST-27** Inflate own expansion p · lowers λ · sealed λ for scoring, REF-404.

### 2.9 OPEN items

| ID | Item | Owner | By | Fail-closed default |
|---|---|---|---|---|
| OPEN-WALL-1 | Common algorithm; multi-tenant; market power | Owner, counsel | M2 | W9 on; one tenant/catchment |
| OPEN-WALL-2 | Own cameras capturing rival assets (E134) | Owner, counsel | M2 | Exclude from every store |
| OPEN-MKT-1 | Contract discount below posted | Lead | M2 | Posted = ceiling; G-MKT-1 |
| OPEN-AIR-1 | Discount-rate convention for λ | Lead | M1 | Sealed world rate; report sweep |
| OPEN-MUNI-1 | SPU commodity clause (T-9) | Lead | M2 | Model all four allocation forms |
| OPEN-ACCT-1 | Covenant definition library | Owner | M2 | User-supplied; REF-180 if absent |
| OPEN-CAP-1 | `DealCleanRoom` activation | Owner, counsel | M4 | Disabled |
| OPEN-CAP-2 | Base rates for expansion approval (T-8) | Lead | M3 | No default p; scenarios only |

## 3. Alien-artifact candidates

1. **Headroom surface as the twin's scarcity index.** Public roads and rail, posted ceilings and GHGRP remaining
   life rank where scarcity binds, with no private price (answers F3). Test T-1 (S = 4.4).
2. **λ with a dual certificate.** Std-only `fwaste-verify` audits every mark offline (INV-P11 as a receipt). T-4.
3. **Public-data regime classifier.** GHGRP tons ÷ operating days vs permit t/day picks the λ formula per site. T-3.
4. **Reaction-ablation wall test.** A mechanical, law-free detector of learned coordination. T-5.
5. **Airspace-banking primitive.** Internalization as a time path keyed to a rival's markup. T-12.

## 4. SPINE-CONFLICT list

**C1 — §S11 INV-P11, §S7.7: consuming airspace "pays a sealed λ at the terminal mark".**
- *Evidence:* within-horizon displacement is already simulated, so a flow charge double counts it. E124 ranges from
  −$14.35M to +$7.53M depending on regime.
- *Amendment:* mark λ_T × remaining stock, regime-tagged, on the reference structure, and never as a flow charge
  (INV-AIR-L2).

**C2 — §S7.5: λ is "at the margin of exhaustion, discounted".**
- *Evidence:* that is only the lifetime regime. Contemporaneous and slack regimes also exist, the long-haul cap
  applies ($13.975 vs $32/cy), and the owner views differ.
- *Amendment:* λ is a capped, regime-tagged, owner-contingent interval under G-MKT-1.

**C3 — §S7.10, INV-P8: rivals are frozen synthetic policies.**
- *Evidence:* a frozen follower still teaches collusion (PX-20); common algorithms (7D); rent in marks (PX-21).
- *Amendment:* add INV-MKT-3, W9, W10, INV-CAP-B1 and INV-AIR-L2.

**C4 — §S7.5: markets are "never states or counties".**
- *Evidence:* WM/ADS used county and municipal markets (E140), and remedy risk depends on them.
- *Amendment:* catchments for pricing, plus `LegalMarketDefinition` for HHI and remedy.

**C5 — §S7.5 baseline: "nearest permitted disposal at posted gate rate".**
- *Evidence:* the nearest site is not the least delivered cost (E118), and the posted rate is a ceiling.
- *Amendment:* use the least-delivered-cost admissible path at the posted ceiling, with a discount interval.

**C6 — §S7.9: the gym books nothing in FA; silent on covenants.**
- *Evidence:* covenants, assurance and tax bind (KA-57).
- *Amendment:* covenant and assurance tests are hard obligations on a `NotBookedInFA` fold; basis is a world fact.

**C7 — §S9: `market` arrives at M2 and `fwaste-acctpack` at M4.**
- *Evidence:* the INV-P11 marks in the M1 wedge need λ and a fold.
- *Amendment:* put λ in `fwaste-disposal::airspace` at M1 as an exact SSP min-cost flow (HiGHS as oracle) and the
  fold in `fwaste-gym` at M1. The crate stays at M4.

**C8 — §S10: `competition_law_clearance_claim` is provisional.**
- *Evidence:* the outputs read as clearance (7A).
- *Amendment:* confirm the flag and add REF-711 and G-WALL-4.

## 5. Anomalies and unknowns

- **AN-B3-01.** DR1's examples are inconsistent. E124's $32/cy needs gates above E118's limits ($44.67–$56.17).
  In one catchment, E124 flips (KA-58). The twin should check this per catchment.
- **AN-B3-02.** DR1's scarcity figures differ 4.9× per cy: E125 implies $6.50/cy, E124 uses $32/cy. Neither is a
  default.
- **AN-B3-03.** Book $/cy differs 6.3× by basis: $1.0111 (book ÷ capacity) vs $6.3605 (depletion ÷ consumed).
- **AN-B3-04.** E118's posted $55 exceeds the 70-min limit price, so posted ≠ transacted.
- **AN-B3-05.** DOJ uses two market conventions: a 25–35 mi radius (2008) and county/municipality (2020; E140).
- **AN-B3-06.** "Tip fee" is not one good: King County $243.38 vs Texas $45.15 (5.4×) bundles system costs.
- **AN-B3-07.** D3 RINs are not split landfill vs digester (E219): per-landfill attribute exposure is unidentified.
- **AN-B3-08.** Own truck cameras can see rival containers (E134). This is a grey channel (OPEN-WALL-2).
- **AN-B3-09.** KAT-W2's +21% depends on the rates used (4% vs 6–7%) and can reverse. Never apply a fixed
  GAAP→IFRS ratio.
- **AN-B3-10.** Unknown [U]: Seattle–Recology commodity terms; covenant wording; §468 and tax depletion;
  algorithmic-pricing case law; disposal-contract terms.
