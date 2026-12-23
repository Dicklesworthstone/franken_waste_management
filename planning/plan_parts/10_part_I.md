# Part I — Thesis

## 1. What "solving waste management" means here

### 1.1 The job

A waste company takes custody of material that nobody wants. It gets paid to take it, at the curb, at the gate or
under contract. It moves the material at the lowest cost it can, and it either:
- turns some of it back into money (recyclables, scrap, gas, power, attributes); or
- places the rest permanently in an exhausting, permitted, liability-carrying hole.

The owner's question (E001) is how to make "the most productive use and money over the long term" of those assets.
The owner wants AI agents to be able to run such a company end to end (E002). FrankenWaste answers with four parts,
each a means to that end:

1. **A bottom-up simulator** of waste enterprises. Each `Sim` world is a complete company in a complete market:
   customer → service agreement → container → route-day → truck → transfer → MRF/scrap/organics → landfill cell →
   gas → leachate → closure → books → capital.
2. **A gym** that scores agent policies on that simulator for long-run value without rewarding liquidation (§42).
3. **A public digital twin** of every US and Canadian landfill and disposal market. Quantities carry the uncertainty
   their evidence supports (Part IV).
4. **An agent-legible operating layer** that runs the same verbs over an operator's own data, read-only, in `Replay`
   and `Shadow` (§32, §43).

None of the four ever actuates a real truck, scale, invoice, price, permit filing, emissions report, bank or
security (INV-P3).

### 1.2 Why waste is not "aggregates with garbage"

franken_aggregates is the closest sibling (E005, E014–E019). It shares the local-market structure: low value per
ton, transport-bounded catchments, regional disposal oligopolies and a competition-law edge (E140–E143). Waste
differs in five ways, and each one changes the architecture.

| # | Waste-specific property | Consequence for the design |
|---|---|---|
| W1 | **The core asset is exhausted by use and cannot be replenished on the operator's schedule.** A cubic yard of permitted airspace is consumed by every load and comes back only through a multi-year, uncertain expansion permit (E119, E120). | The airspace ledger is a first-class durable state family (§25). Its scarcity value is a regime-tagged shadow price, never a constant (ADJ-12; C001–C002). The gym's terminal mark is on airspace *stock* (ADJ-13). |
| W2 | **Revenue stops decades before liabilities do.** Closure, 30-year post-closure care (state-adjustable), leachate and gas control continue after the last ton (E121, E127). | Liabilities are continuation states with a `LiabilityTail` evaluator (ADJ-15). The gym punishes exit before liabilities mature (PX-WST family, §42). |
| W3 | **The firm is paid to take the input.** Customers pay to be served; the "raw material" carries a negative price. Pricing leaks easily through surcharges, overages, contamination fees, container mismatches and contract escalators. | Revenue assurance is a top-tier lever (P01 L08; C005), and `assure` is in the M1 wedge (ADJ-10). The eighth no-claim flag is `billing_entitlement_determination`. |
| W4 | **Physical quantities change state continuously.** Mass is weighed at some edges and not at others. Volume is loose, in a cart, compacted in the truck, baled or in place. Moisture, gas and settlement move mass and volume out of the custody record. | Three durable families: mass custody with scale classes; airspace ledgers; service measures (ADJ-01). Density is a measured site latent, never a constant (C019; ADJ-02). |
| W5 | **Half the economics is a route-day, not a ton.** A same-street stop, a 20-minute detour and a stop that forces an extra dump trip have discontinuous marginal costs (E109). Average cost misleads. | The route kernel is typed by service line, with marginal quotes, schedule witnesses and VRP at decision boundaries (ADJ-05). |

### 1.3 The asymmetric paradox

Waste inverts the aggregates paradox (E014) in a useful way.

- **Disposal assets are semi-public.**
  - About 1,125 MSW landfills report under GHGRP Subpart HH: capacity, annual tons, a history and modelled gas
    (E201–E202).
  - LMOP covers 2,641 landfills (E205).
  - About a dozen states publish per-landfill remaining capacity (E207).
  - DOJ decrees name disposal markets and divested sites (E140).
  - The national twin can therefore bound remaining capacity for large sites. TX: median GHGRP/state ratio 1.015,
    IQR 0.71–1.29 (C014). Annual tonnage is tighter still: median 0.992, 81% within ±25% (C017).
- **Collection and commercial economics are private.**
  - Routes, stops, lifts, per-account prices, actual (not posted) tip fees, internal transfer prices, scale-house
    transactions and MRF residues are not public (E222).
  - These are exactly the levers P01 ranks top for an integrated operator: pricing with churn geography,
    revenue assurance and route-day removal (C005).

**Resolution.** Inherited from aggregates (E015), with waste-specific additions:

1. **Bound, don't point-identify.**
   - A site quantity is a `QuantitySet`: one member per method, then their intersection, then typed contradictions
     (ADJ-20).
   - Remaining capacity is built from separately identified parts, the capacity envelope C(t) and cumulative
     placement W(t). Its width scales with cap/rem (C016).
2. **Let the gym vary what the public cannot see.** Misspecification families cover:
   - remaining life;
   - binding regime;
   - density;
   - expansion state;
   - churn geography;
   - leakage rates;
   - attribute-price paths (§42).
3. **Give the operator its own evidence.** The private operator twin (FP-2) runs the same verbs over the operator's
   tickets, telematics, surveys and billing, read-only, from a ticket month onward (IW-04).
4. **Act under `Indeterminate` with a policy.**
   - When an interval does not decide, the answer is a robust decision rule, such as a robust-accept price for
     special waste (KA-62: $61.78/st at 0.40 st/cy).
   - Or, when the charter declares a decision criterion (minimax regret, Bayes under a named model, a contingent
     policy), a criterion-conditioned recommendation that shows its residual regret. Only uniform dominance is
     a robust factual order (review E12; ADR-DECIDE-01).
   - The answer is never a refusal to help.
5. **Measure improvement by design.**
   - Every claimed dollar names its baseline (`B-LDC` or `B-CUR`) and its study design.
   - A Shadow study claims a contrast only, unless its design identifies the estimand under interference: shared
     trucks, disposal slots and customers (ADJ-26; INV-P12; review E22).
   - The lift ledger counts each dollar once (IW-01).

### 1.4 What "most money over the long term" means operationally

The objective is fixed by the charter and scored exactly (ADJ-13; rewritten in v1.2 after the external deep
review, E01–E07). FrankenWaste evaluates a frozen, observation-conditioned policy using cash flows and a joint
continuation value expressed at **one valuation date** under an explicit owner or public-system objective:

S_H^π = Σ_{0≤t≤H} D(0,t) · FCF_t^π + D(0,H) · V_H(X_H^π, B_H^π).

Begin immediately before the first action. Count in-boundary payments at time zero once at D(0,0) = 1.
Opening balances are state. Continuation starts after the last included cash flow (§42.5).

- **One valuation date.** An `ObjectiveConvention` fixes currency, nominal or real with base year, price date,
  valuation date, cash-flow boundary and discount curve. A $100 receipt in year 1 and one in year 10 are not
  tied at a positive rate, and the same trajectory cut at two horizons has the same value when continuation is
  exact (§42.5).
- **Enterprise or equity, never both.** An enterprise-value charter counts operating plus investing cash after
  cash tax and excludes debt and equity issuance, repayment and distributions; financing feasibility and
  incremental financing costs are still modelled. An equity charter counts distributions minus contributions
  plus terminal equity. v1.1 added unlevered cash to a stock that also subtracted net debt, which counted
  operating cash twice; that formula is withdrawn.
- **One joint continuation value.** V_H values the whole terminal state X_H with belief B_H: airspace, cells and
  permits, the liability tail, contracts (noncancellable as states, ADJ-18), fleet and other fixed assets,
  working capital, deposits and unperformed-service liabilities, tax obligations, restricted cash, guarantees
  and financing claims as the boundary requires. Airspace, book and fleet "marks" are an explanatory allocation
  of V_H with an explicit interaction residual, because airspace and contract margins are complements (a book
  is worth less once its only disposal outlet closes).
- **Seal the outside world, not the firm.** External rules, reference rival conduct and world parameters are
  sealed. The firm's own investments and obligations (a transfer station built, a cell constructed, an asset let
  decay) are valued as they actually are.
- **Approximations carry error bounds.** Approximate evaluators are certified against exact small oracles on
  their declared support. Legitimate economic sensitivity is reported, not prohibited.

Borrowing, equity injections, internal transfers, asset sales, payables timing and cell deferral therefore
cannot raise the score by themselves. A policy fails an exploit test when it wins through an omitted consequence,
forbidden information or an infeasible action, not because it resembles a named baseline. Planted exploits
PX-WST-46..50 and the exact-oracle family OR-WST-01..08 test these moves (§42).

Hard obligations (permit limits, Subtitle D, NSPS/EG, hours of service, weight limits, flow control, franchise
terms) are checked before cash. They are constraints, never prices (INV-P6).

**What this objective excludes, by construction:**
- EBITDA flattered by burning airspace below its continuation value;
- deferring maintenance into an unpriced fleet cliff;
- shedding customers whose departure removes no route;
- exiting before closure obligations mature *without funding or transferring them* (a funded exit or closure
  can be the right answer and may win);
- counting the same dollar under two levers.

The planted-exploit register (Appendix K) tests every one of these.

## 2. Where the money is

### 2.1 Value levers by clock and measurability

The table condenses P01 (Fermi model, seed 20261130, 20,000 draws) as audited (C001–C012).

**Read it as a model-conditional ordering, not a forecast.**
- Inputs are largely illustrative.
- The decision-attributable improvement fraction dominates 15–19 of 26 rows, and **no evidence row measures any of
  them** (C008, PARTIALLY_SUPPORTED).
- $/yr values are p50, with p10–p90 in brackets.
- FL-1 is an integrated regional operator: ~$150–300M revenue, 100–200 routes, one 0.5–1.5 Mt/yr landfill.
- Measurability is G (gym) / S (read-only shadow) / P (public), graded H/M/L/N.

| Lever | Clock | FL-1 $/yr p50 [p10–p90] | Tier (FL-1, no RNG) | Measurability G/S/P | Where in this plan |
|---|---|---|---|---|---|
| L07 Pricing with churn geography | Month→Year | 1.2M [0.65–2.3M] | **Top** (top-3 in 63% of draws) | M / L–M / N | §30, §15 |
| L08 Revenue assurance | Event→Month | 0.98M [0.50–1.9M] | **Top** (45%) | M / H / N | §15 (`assure`) |
| L01 Route-day removal and disposal-trip scheduling | Day→Month | 0.96M [0.48–1.9M] | **Top** (44%) | H / H / N | §17 |
| L10 Internalization | Month→Decade | 0.62M [0.15–1.7M] | Boundary (26%) | M / M / L | §20, §30 |
| L04 Maintenance | Day→Year | 0.74M [0.42–1.3M] | Mid | M / M / N | §18 |
| L06b Safety, claims, insurance | Event→Year | 0.67M [0.34–1.3M]; **unsized** | Mid; OPEN-LABOR-4 | L / M / L | §19 |
| L06c Crew-size automation (rear-load → ASL) | Year→Decade | 0.65M [0.32–1.3M] | Mid | H / M / L | §16, §19 |
| L11 Compaction, cover, settlement | Day→Decade | 0.40M [0.14–1.0M] | Mid | M / M / L | §24, §25 |
| L12 Cell sequencing and timing | Year→Decade | 0.42M [0.19–0.85M] | Mid | M / L / L | §24, §25 |
| L13 Airspace pricing / special waste | Event→Decade | 0.42M [0.13–1.2M] | Mid; sign depends on T | M / L / L | §25, §30 |
| L15a LFG collection efficiency | Day→Year | 0.39M [0.15–1.0M] | Mid | M / H / M | §26 |
| L13b Gate-rate pricing vs retention | Month→Year | 0.37M [0.15–0.89M] | Mid | L–M / L–M / L | §30 |
| L09 Transfer and long-haul routing | Day→Year | 0.32M [0.13–0.76M] | Bottom | H / H / L | §20 |
| L18 MRF yield and residue | Day→Year | 0.23M [0.11–0.49M] | Bottom | M / M / L | §21 |
| L16 Leachate | Day→Decade | 0.20M [0.04–0.89M] | Bottom/boundary | M / M / L | §27 |
| L03 Fleet sizing and spares | Month→Year | 0.19M [0.10–0.36M] | Bottom | M / M / L | §18 |
| L17 Closure FA instruments | Year→Decades | 0.18M [0.08–0.41M] | Bottom | M / L / M | §28 |
| L19 Scrap recovery and sale | Day→Month | 0.11M [0.06–0.21M] | Bottom | M / M / L | §22 |
| L20 Municipal bids and escalators | Year→Decade | 0.49M [0.25–0.95M] | Mid | L / L / M | §31 |
| L21 M&A tuck-ins (recurring) | Quarter→Decade | 0.35M [0.12–1.0M] | Mid | L / L / L | §34 |
| L15b RNG attributes (**only with an RNG project**) | Month→Year | 1.6M [0.67–4.0M] | **Top lever in 45% of RNG draws** | L / L / M | §26 |
| L14 Expansion (PV, **endowment, not decision delta**) | Decades | PV 41M [10–110M] | Not ranked per year | L / N / M | §25, §34 |

**Overlaps.** L02 (payload), L05a (fuel) and L06a (overtime) overlap L01, so they are reported as parts of L01,
never added to it. The lift ledger enforces this (IW-01).

### 2.2 What the table means for design

1. **The collection and commercial side carries 60–80% of FL-1's per-year delta without RNG (48–72% with RNG).**
   The wedge is a vertical slice, not a landfill-physics program. It still needs the landfill side, because pricing
   and internalization depend on λ, the airspace shadow price (ADJ-12, ADJ-27).
2. **For FL-2 (a merchant landfill), per-year airspace levers are co-equal at $0.4–0.7M p50.**
   - With an RNG project, L15b is FL-2's top lever in 75% of draws (C006).
   - The expansion option is worth p50 $54M PV, but that is site endowment.
   - The gym scores expansion *decisions* (timing, permit spend, cell sequencing) against a sealed permit-state
     family and never credits the endowment (ADJ-28).
3. **For FL-6 (a national consolidator), scarcity value concentrated in short-life sites in P01's model.**
   - Sites with 8–20% of airspace use carry 33–74% (p10–p90) of portfolio PV scarcity value (C007).
   - That is model-conditional, not a law (review E31). With marginal value m/(1+r)^T, equal-use sites with
     (m, T) = (1, 5) and (100, 40) at 7% are worth $0.713 and $6.678/cy: the long-life site carries more.
     Concentration holds only under homogeneous margins, substitute access and rates; heterogeneity and
     dependence between margin, life and use are run as sensitivities.
   - Portfolio averages mislead, so FL-6 policies are scored per site tier.
4. **RNG attributes are first-order where gas is upgraded, and they are policy-clocked.**
   - The conversion is law: 1 MMBtu LHV / 77,000 Btu = 12.987 RIN gallons (40 CFR 80.1415). The price is not
     verified (review E30): E603 is EPA's *cellulosic waiver credit* table ($1.61 for 2024, $1.91 for 2025), and
     CWCs cannot be traded or banked, so they are not D3 RIN observations. An assumed $1.61–2.40/D3 RIN gives an
     illustrative $20.91–31.17 per MMBtu LHV ($18.9–28.1 HHV), gross of RIN sharing: a scenario until a valid D3
     price series and a realized contract netback support it (C004, downgraded to PARTIALLY_SUPPORTED).
   - CWCs are unavailable for 2026–27 absent action (E604).
   - Attribute prices are sealed exogenous tapes shared across paired seeds (IW-11).
5. **The value–measurability inversion holds for FL-2 only.**
   - FL-2: Spearman −0.65. FL-1: −0.11. FL-6: −0.03 (C009, wide intervals).
   - For integrated operators, two top levers (route-day removal, revenue assurance) are both high-value and
     shadow-measurable on Day–Month clocks.
   - This is the main reason FL-1 is the first flagship: it can show measured value early (FL-1 journey, §4.2).
6. **No per-lever weights anywhere** (C008). The gym scores discounted cash flow plus one joint continuation value
   (§1.4). North-star metrics are
   *measured*, cash-converted, holdout-scored improvement fractions. Until those exist, every lever dollar in this
   plan is an ordering, not a promise.

### 2.3 Counterintuitive truths the system must get right (each a known answer)

| # | Statement (DR1 E139 and passes) | Known answer |
|---|---|---|
| T1 | Lower tonnage can improve collection economics | KA-WST-23 payload binding; KA-WST-36 churn |
| T2 | Churn after a price rise can be good or bad depending on geography (scattered vs concentrated) | KA-WST-36, KA-WST-51/52 (route removal needs a schedule witness, ADJ-05) |
| T3 | A landfill with less remaining life can be worth more per cy | KA-WST-43 ($26.24/cy average at 5 yr vs $10.67 at 40 yr; marginal $22.82 vs $2.14) |
| T4 | Internal prices cancel in consolidated cash at fixed external terms. A real cash-tax change enters once under §30.7 | KAT-W3 (E403) |
| T5 | One point of compaction can beat a large route project at a scarce site | KA-WST-05/06 and the L11 vs L01 tie test at T < 10 yr |
| T6 | The highest-margin-per-ton customer is not necessarily the best | KA-WST-44 ($32.50/cy MSW vs $14/cy low-density stream) |
| T7 | The sign of a special-waste contract depends on remaining life, discount rate and binding regime | KA-WST-60/61; T* = 10.18–20.63 yr at r 4–10% with opex (KA-61c); 10.4–24.8 yr at r 5–8%, g 0–2%, no opex (C002) |
| T8 | The book value of airspace ($1.01/cy) is not its shadow price | KA-WST-45; ADJ-12 |
| T9 | Route software can be NPV-negative in year one unless a truck/driver pair is removed | KA-WST-35 (E138) |
| T10 | Under one owner, segment margins range from 26.5% to 45.2% (E107): a portfolio average hides site regimes | FL-6 per-tier scoring |

## 3. Program bets with falsifiers

Each bet carries the falsifier from Q-001 (or a new one), its current status after adjudication, and the gate that
tests it.

| Bet | Statement | Falsifier | Status (2026-11-30) | Test |
|---|---|---|---|---|
| BET-1 | One bottom-up event kernel over three central ledgers (mass custody with scale classes; airspace; service measures) **plus named state families** (fleet, contracts, obligations, construction, cash and credit, permit pipeline) carries every decision class from the marginal stop to the 40-year closure tail. Each decision family declares a state-sufficiency contract (ADR-DECIDE-08; rewritten after review R02: "anything can be a claim" was unfalsifiable) | F1 (rewritten): two histories that agree on the central ledgers' totals and differ in one economically relevant commitment receive the same continuation value, and the family's projection is not declared insufficient | Survives, amended (ADJ-01; review R02). Live challenger: X-H8 joint concurrency (answered by atomic admission, ADJ-24) | GATE-DECIDE-04, GATE-STREAM-01/02, GATE-AUTH-02, the F1 register (§50.4) |
| BET-2 | A sealed gym ranks policies by long-run value using discounted cash flow plus one joint continuation value at one valuation date, without rewarding a win through an omitted consequence | F2 (amended after review E05/E06): a policy wins a planted-exploit fixture by an omitted consequence, and no continuation evaluator with a certified error bound blocks it | **OPEN.** One burn fixture holds (KA-74). The value-error certification is untested (ADJ-14) | GATE-GYM-MARK-01 (value error), GATE-GYM-04 (oracle family), GATE-GYM-STOCK-01, GATE-GYM-HORIZON-01 |
| BET-3 | Free public data bound remaining capacity and annual disposal for top-N landfills tightly enough to change a regional scarcity ranking | F3 | **NOT YET TESTED.** The CA bench is downgraded (ADJ-21). TX/CA identification statistics are in hand (C014–C019) | GATE-TWIN-01 (amended: predeclared markets, unmatched retained, dated holdout) |
| BET-4 | The wedge (`Analog-Vertical-01` + `MVC-0`) reproduces its M1 known-answer rows in ≤ 12 main crates | F4 | OPEN. Budgeted by KAs, 13 seams and staff-weeks (ADJ-27) | GATE-WEDGE-01 (post-exit review at M0 + 6 wk; decision fidelity, §6.3), the M1 KA-to-module matrix |
| BET-5 | A fresh agent completes the FL-1 journey from `fwaste robot-docs` alone | F5: not by M2 | OPEN | GATE-AGENT-01 and flight-school levels (IW-03) |
| BET-6 | The franken suite is consumed for real: one asupersync `Cx` owner; fsqlite in ingest; fastmcp at M2; frankentui at M3; FA out of process | L3 (mining had zero `asupersync::` call sites, E023) | DESIGN | `xtask check-stack-use`, GATE-SUB-* (§45) |
| BET-7 | FrankenSim's materials database grows by genuine `wastedb` TSV packs plus a sidecar, without linking FrankenSim | KILL-MAT-TSV (a decision-controlling field cannot round-trip) | DESIGN | GATE-MAT-01 (strengthened, ADJ-04) |
| BET-8 | Measured improvement fractions, not modelled lever weights, are the program's north star | C008: no fraction is measured today | DESIGN | IW-01 lift ledger; IW-04 ticket-month; first operator holdout (ADJ-27, KILL-WEDGE-DATA) |

## 4. Readers, users and worked journeys

### 4.1 Readers and users

| Who | What they do with FrankenWaste | Entry surface |
|---|---|---|
| **Company-running agent** (primary, E002) | Runs a whole `Sim` company for seasons, then shadows a real operator read-only | `fwaste robot-docs`, `fwaste ask`, verbs, `--json` envelopes, MCP (M2) |
| **Task agent** | Answers one question: quote a special-waste profile, size a fleet, rank three markets | `fwaste ask <template>` (§44) |
| **Operator GM / division president** | Reads DecisionCards and PlanOfRecord; approves Sim experiments; commissions Shadow studies | `fwaste decide card <class>`, TUI (M3) |
| **Landfill engineer / site manager** | Airspace ledger, AUF identification, cell sequencing, gas and leachate screens | `fwaste airspace`, `fwaste cell`, `fwaste lfg` |
| **Pricing / commercial desk** | Marginal stop quotes, churn geography, gate rates, special-waste quotes | `fwaste quote`, `fwaste price` |
| **Municipal finance director (FL-4)** | Rate requirement, determinant forecasts, franchise RFPs, clause options | `fwaste muni` |
| **Investor / analyst** | National twin, market scarcity, M&A screens (no clearance claim) | `fwaste twin`, `fwaste market` |
| **Auditor / lender** | Verifies receipts offline | `fwaste-verify`, portable bundles (IW-10) |

### 4.2 Journey J1 — An agent runs FL-1 for one Commercial season (Sim)

DESIGN. Every command exists in the M1 allowlist unless marked M2. Every output is a `--json` envelope with
`no_claims` populated.

1. **Orient.**
   - `fwaste robot-docs --json` lists nouns, verbs, refusal codes and the four worlds.
   - The agent learns that it is in `Sim`, and that `Reality` verbs do not exist.
2. **Open a world.**
   - Command: `fwaste world open --flagship FL-1 --seed-block sb-2027Q1 --json`.
   - The world is `Analog-Vertical-01`: a regional company with ~150 routes, one transfer station, one MRF and one
     landfill.
   - The world's truth is sealed. The agent sees claims with evidence classes.
3. **Read the company.**
   - Command: `fwaste company summary --json`.
   - Output: route-days, disposal trips, AUF interval (Gross / NetApparent with identifiability), λ interval by
     regime, contract book, covenant definition and liability tail.
4. **Find the money.** `fwaste ask lever-screen --json` runs the lever screen. It returns:
   - candidate decisions ordered by expected value of the decision, not by lever weight;
   - each candidate's evidence class;
   - the cheapest measurement that would change the order (VOI).
5. **Price.**
   - Command: `fwaste price plan --segment commercial --baseline B-LDC --json`.
   - Proposes increases by route-adjacency territory.
   - Reports expected churn geography.
   - Lists which route-days could be removed if churn concentrates, each with a **schedule witness** or marked
     `ScreenOnly` (ADJ-05).
6. **Assure.**
   - Command: `fwaste assure scan --since 90d --json`.
   - Lists `LeakageClaim`s in both directions, each with collectible-cash expectations.
   - Never makes a billing determination (`billing_entitlement_determination = false`).
7. **Route.**
   - Command: `fwaste route remove --candidate rd-0412 --json`.
   - Removal is admitted only with a T1 schedule witness covering sequence, times, capacity and HOS.
   - Otherwise FWASTE-REF-151 (no schedule witness) or FWASTE-REF-156 (saving claimed from the slack-flow screen
     alone).
8. **Commit.**
   - Command: `fwaste policy freeze --name q1-pricing-assure-route --json`, which produces a hashed `PolicyArtifact`.
   - Then: `fwaste gym request --policy <hash> --baseline-slate fl1-default --json`.
9. **Read the receipt.** The scorer returns paired results on shared shock blocks, drawn by the sealer at
   commit. On a training world the receipt shows:
   - consolidated unlevered cash;
   - the stock continuation value;
   - per-load imputed scarcity margins (diagnostic);
   - obligations checked;
   - the **lift ledger**, which counts each dollar once (IW-01).
   `fwaste policy diff <baseline> <mine>` attributes the gap exactly by event family (IW-07). On a held-out
   world the receipt shows only the paired difference, its interval and the verdict (ADR-GYM-15).
10. **Learn.**
    - If the result is `Indeterminate` (insufficient power), the receipt names the extra seed blocks needed (KA-68
      planning numbers) and the policy is not ranked.
    - The agent cannot see sealed truth. Repeated probing is rate-limited (ADJ-22).

**F5 test.** A fresh agent given only step 1's output must reach step 9 with a valid receipt (GATE-AGENT-01).

### 4.3 Journey J2 — A merchant landfill (FL-2) prices a special-waste profile

1. Command: `fwaste quote special --profile prof-0091 --site lf-01 --json`.
   - The profile states its declared density state and moisture basis.
   - The site's AUF set and λ by regime are read.
2. The answer is a **robust-accept price band**.
   - Example: accept at ≥ $61.78/st at 0.40 st/cy, given Lifetime regime, r = 7% and life interval [8, 20] yr
      (KA-62).
   - It also lists the conditions under which the sign flips (KA-61: T* = 13.18 yr at r = 7%, inside the life
     interval).
3. If the site's binding constraint is an annual tonnage cap (Contemporaneous regime), λ is recomputed and the band
   moves.
4. If the profile lacks a determination, FWASTE-REF-808 applies: "unprofiled special waste; acceptance determination
   is out of scope (`waste_acceptance_determination = false`); obtain the profile approval".

### 4.4 Journey J3 — A municipal finance director (FL-4) sets residential rates

1. Command: `fwaste muni rates --system city-01 --years 2027-2029 --json`.
   - Output: revenue requirement ÷ determinant forecast.
   - Tonnage growth is forecast with a registered forecast and a proper score. This guards against E145's
     $22.5M over-projection.
2. Clause options (escalator index, extension options, commodity share) are executable contract objects (IW-08).
3. Output: rate paths with intervals, plus the RFP comparison of in-house vs franchise vs open market on
   consolidated public cost.

### 4.5 Journey J4 — An analyst ranks disposal scarcity in three markets (twin)

1. Command: `fwaste twin market --region tx-dfw,tx-hou,ca-la --json`.
2. Each landfill's card shows QuantitySets for remaining capacity, annual tons, life and owner (dated). Each carries:
   - its coverage tier;
   - its contradictions;
   - its envelope staleness.
3. Output: a regional scarcity ranking with intervals and `Indeterminate` pairs, under
   `capacity_disclosure_claim = false`.
4. Command: `fwaste twin contradictions --market tx-dfw --json` lists the procurement tasks that would most change
   the ranking (IW-05).

### 4.6 Journey J5 — Shadow: one ticket month from a real landfill

1. Command: `fwaste shadow ticket-month --tickets ./jan.csv --map ./schema.toml --json`. The input is a file drop
   with tokenized customer ids.
2. Output:
   - a mass balance with scale classes;
   - airspace burn at the site's AUF interval;
   - a contrast-only leakage screen;
   - imputed scarcity margins by customer class.
3. Nothing is written back. The claim class is `Shadow/contrast` (ADJ-26).

## 5. Goals, non-goals, anti-goals

**Goals.**

| ID | Goal | Measured by |
|---|---|---|
| GOAL-1 | An agent can run a complete `Sim` waste company end to end, from customer to closure, with typed refusals | GATE-AGENT-01; flight school levels 10–12 |
| GOAL-2 | The gym ranks policies by long-run value; no policy wins through an omitted consequence, while correct refusal, acceptance or funded exit can | GATE-GYM-MARK-01; PX-WST register |
| GOAL-3 | A national twin of US and Canadian landfills whose every quantity carries its evidence support | GATE-TWIN-01..05 |
| GOAL-4 | The same verbs run read-only on an operator's data (Replay, Shadow) | GATE-FIELD-01; IW-04 KA-WST-91 |
| GOAL-5 | Measured, cash-converted improvement claims with named baselines and designs | Lift ledger; first operator holdout; delivered decision journeys and decision-error reduction on independent fixtures (§56.3; review R11) |
| GOAL-6 | Physics and materials grounded in genuine `wastedb` packs on FrankenSim's matdb, with upstream asks | GATE-MAT-01; UA-FSIM-W01..W12 |
| GOAL-7 | Books through franken_accounting receipts for the Sim company at M4 | KAT-WST-01..03; GATE-ACCT-01 |

**Non-goals (v1).**
- NONGOAL-1: Real-world actuation of any kind (INV-P3).
- NONGOAL-2: Operating simulation of hazardous (Subtitle C), medical or E&P waste, and WTE plant operations. These
  enter as `Node`/`Catalogue` only (ADJ-25).
- NONGOAL-3: Engineering design certification: liners, slopes, cover and gas systems (`engineering_signoff = false`).
- NONGOAL-4: Regulatory reporting (`emissions_report_claim = false`).
- NONGOAL-5: A real-time dispatch product.
- NONGOAL-6: Linking FrankenSim or franken_accounting into the main binary.

**Anti-goals (things the program must never become).**
- ANTI-1 (amended after review E06): A gym that rewards a win through an omitted consequence, forbidden
  information or an infeasible action, or any scorer an agent can game (loss item 1). A policy's name proves
  nothing: refusing all special waste, accepting all, or a funded closure or sale can be optimal and must be
  allowed to win where the oracle says so.
- ANTI-2: A twin that presents an interval as a site fact (loss item 2).
- ANTI-3: Breadth before the wedge works (sibling L1).
- ANTI-4: A collusion engine. That means no non-public competitor data, no joint pricing and no shared adaptive
  market (INV-P8).
- ANTI-5: Process porn: beads, gates or records that do not represent evidence (sibling L5, L13). Fixture counts
  are not progress: splitting one arithmetic example into ten rows earns nothing (review R11).
- ANTI-6: A surveillance tool for drivers. Person-grain state is opaque tokens without personal data (ADJ-08).

## 6. Flagships and the wedge

### 6.1 Archetypes (where it must work)

| ID | Archetype | First milestone with a scored journey | Why it is in |
|---|---|---|---|
| FL-1 | Vertically integrated regional operator (Casella/WCN-type market) | **M1** (Sim, Commercial season), M2 (Year) | The whole chain plus internalization; top levers are shadow-measurable (C009) |
| FL-2 | Merchant landfill owner | M1 (special-waste quote, Cell season), M2 (Airspace season) | Airspace value, gas/RNG, ARO (E119–E124, E130) |
| FL-3 | Collection-only independent hauler | M2 | Marginal route economics; buys gate access; tuck-in target |
| FL-4 | Public system: city enterprise fund or county authority | M2 | Rates, franchise/RFP, obligations (E144, E145) |
| FL-5 | MRF + scrap and commodity operator | M2 | Sort economics, metal recovery, commodity risk (E129, E220) |
| FL-6 | National consolidator portfolio | M3 | Network internalization, M&A, capital, the wall |
| FL-7 | Industrial/specialty operator (non-hazardous assets in v1) | M3 (as Node/Catalogue for hazardous) | The scope edge (ADJ-25) |

### 6.2 Programs (cross-archetype capabilities)

| ID | Program | Lead sections | First milestone |
|---|---|---|---|
| FP-1 | National landfill and disposal-market twin | Part IV | M0 (MVC-0 TX/CA), M2 (national) |
| FP-2 | Private operator twin (Shadow) | §32 | M1 (ticket month), M3 (full) |
| FP-3 | Airspace stewardship | §24–§25 | M1 |
| FP-4 | Revenue assurance and customer profitability | §15 | M1 |
| FP-5 | Route and fleet | §17–§19 | M1 |
| FP-6 | Disposal network and internalization | §20, §30 | M1 (λ, LP), M2 (network) |
| FP-7 | Materials recovery and scrap | §21–§22 | M2 |
| FP-8 | LFG, RNG and environmental obligations | §26–§29 | M2 |
| FP-9 | Capital and M&A | §34 | M3 |
| FP-10 | Decision cockpit | §35, §44 | M2 (cards), M3 (TUI) |

### 6.3 The wedge (ADJ-27)

**M0 dual track.**

- **`Analog-Vertical-01`** is a sealed synthetic regional company: collection (residential, commercial, roll-off),
  one transfer station, one MRF and one landfill with two cells. It is built in ticket order, because the scale
  ticket is the one artifact every waste business shares:

  | Order | Seam | What it adds |
  |---|---|---|
  | 1 | S2 | parcels and tickets |
  | 2 | S3 | the scaled-edge balance |
  | 3 | S7 | the airspace ledger |
  | 4 | E124 | the special-waste decision (λ diagnostic, regime) |
  | 5 | S4 | route-days and disposal trips |
  | 6 | S5 | transfer |
  | 7 | S6 | pricing and assurance |
  | 8 | S13 | receipts and score |
  | 9 | — | the MRF |

- **`MVC-0`** is the public-data mirror (GHGRP HH/TT, LMOP, FRS, TCEQ AS-187, CalRecycle SWIS) plus twin cards for
  TX and CA, with the union-dedup ingest (E609) and QuantitySets.

**Budgeting the wedge.**
- Delivery is budgeted by the **M1 KA-to-module matrix** (Appendix K.5): executable KAs, 13 seams and staff-weeks.
- One ticket-to-verifier trace is an M0 exit criterion.

**GATE-WEDGE-01 (post-exit review at M0 + 6 weeks; rewritten after review R05)** chooses among three
architectures on **decision fidelity**, not seam counts:
- integrated vertical (default);
- collection-first against a sealed exogenous landfill stock and continuation value;
- landfill-first with collection as a sealed arrival process (the KILL-WEDGE-SPLIT fallback, H-B4-5B).

Each is evaluated on four reference decisions, each with a required executable path and uncertainty contract:
1. a marginal stop that changes dump trips;
2. a special-waste commitment that crosses an airspace constraint;
3. internalization competing with third-party demand;
4. revenue assurance that changes actual collections.

A candidate must preserve each reference decision within a declared error budget for every capability it
retains and advertises. A simplified boundary may replace a subsystem, but a candidate that seals an omitted
control disables the unsupported task explicitly; it never claims equivalent integrated function. The choice
weighs decision fidelity, implementation cost and operator usefulness. Open seams on the trace are a cost
input, not the criterion, because counting seams alone favours the easiest fragment.

**Superseded verdicts are recorded.** Appendix A.1 killed collection-first (H-B4-5C) and weakened landfill-first
(H-B4-5B) on seam counts. The chooser re-opens both on decision fidelity; whichever loses keeps its A.1 verdict,
and a winner other than the integrated default supersedes ADJ-27's default with a dated record (BD-026).

**KILL-WEDGE-DATA (M1; moved earlier after review R06).**
- The operator-data feasibility study is a parallel work package from week 1 (WP-18, ADR-FIELD-02), using
  consented sample records with real join multiplicities, not a schema-only export.
- Trigger: no consented sample by M1.
- Effect: FL-1 Shadow is deferred to M3, and the wedge's real-world claims narrow to synthetic + public.

## 7. What was learned from franken_mining and franken_aggregates

The siblings' lessons (E023, L1–L22) become rules here. Each rule names where it binds.

| Lesson | Rule in FrankenWaste | Binds at |
|---|---|---|
| L1 Breadth before the wedge (mining planned 59 crates before code) | ≤ 12 main crates through M1. Modules first. Delivery budgeted by the KA-to-module matrix, not crate count | §46, GATE-SCOPE-01, ADJ-27 |
| L3 Consume for real (zero `asupersync::` call sites in mining) | `xtask check-stack-use` proves a reachable non-test `Cx` call site, one durable event through retry, a lost-ACK replay and `LabRuntime` determinism | §45, GATE-SUB-ADMIT-01 |
| L4 No stand-in data | Every Sim parameter is sealed or a cited public value with an `E###`. Synthetic data are labelled `Synthetic` and never mixed into twin claims | §8, §48 |
| L5 Process records must represent evidence (87 beads closed in 12 s) | A bead closes only with a gate record or a KA run id. Closures are audited by `fwaste-verify` | §57, GATE-VERIFY-02 |
| L8 Gate arithmetic up front | Every gate carries its pass arithmetic and command before the code exists | §51 |
| L12 Coverage without power | Every comparative claim states power. `Indeterminate` is a valid result | §42, ADJ-23 |
| L13 Self-verified PASS | The verifier is a separate std-only binary; the author cannot write a gate PASS | §50 |
| L16 Allowlists, not LOC budgets | Milestone-locked crate and verb allowlists | GATE-SCOPE-01 |
| L17 Suite version skew | Exact pins (`=0.7.0` etc.) per closure; a skew check in CI | §45 |
| L18 Tooling outgrows the product (xtask 22%) | xtask holds only allowlists, lifts, stack-use, registry generation, matdb-pack parity and gate records. Its size is reported | §46 |
| L21 Catalogue identity ≠ material identity | Identity edges carry grades; materials carry `wastedb` identities with basis keys; a GHGRP ID is not a site | §36, §47 |
| L22 An exact solver can be wrong at its adapter boundary | Every Oracle result is checked at the boundary: dual certificates with primal perturbation (λ), schedule witnesses (routes), round-trip packs (matdb) | ADJ-05, ADJ-12, ADJ-04 |
| Aggregates paradox (E014–E015) | §1.3 resolution, adapted to W1–W5 | Part IV, §42 |
| Aggregates value–measurability inversion (E016) | Holds for FL-2 only (C009). FL-1 leads because its top levers are measurable | §2.2 |
| Aggregates wall (E019) | Kept, plus W1–W10 controls and GATE-WALL-03 correlation tests | §30, ADJ-19 |
| Aggregates token and agent sprawl (E027) | This plan used 4 Brenner passes, 1 cross-family cross-exam, 2 MOR passes, 1 auditor and 2 fresh-eyes reviews | §0.2 |
