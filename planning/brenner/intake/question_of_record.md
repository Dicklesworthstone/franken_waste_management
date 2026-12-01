# Q-001 — Question of record (FrankenWaste)

Session: `brenner-fwaste-20261130`. Tier: **T4 (high-stakes design)**. The architecture fixed here decides
24 months of build and the epistemic posture of every agent that later runs on it.

**Roster:**
- Pair, with Claude subagents for passes B1–B4.
- One cross-family cross-exam pass: Codex via NTM, or a fresh Claude adversary as a recorded fallback.
- The lead adjudicates.

**Coordination:**
- File-based artifacts under `planning/brenner/`.
- No Agent Mail threads. This is a recorded degraded path, chosen for token discipline (E008).

**Phase 0 defaults** (recorded rather than asked):
- workspace `planning/brenner/`;
- no beads ledger during design (beads are created after plan steady state);
- the owner can override any of them.

## Question

What architecture, scope, wedge and sequencing should FrankenWaste adopt so that its four parts deliver the most
long-run, evidence-honest value per unit of build effort? The four parts are:

1. a bottom-up simulator of waste enterprises: customer → route → truck → transfer → MRF/scrap/organics → landfill
   → gas → closure → books → capital;
2. a gym that scores agent policies on that simulator;
3. a public digital twin of every U.S. and Canadian landfill and disposal market;
4. an agent-legible operating layer that shadows real operators read-only.

## Falsifiers of the program thesis

The thesis is: one bottom-up event kernel over two durable state families (waste parcels with exact custody mass;
airspace ledgers per disposal unit) can carry every decision class from the marginal stop to the 40-year closure
liability, and a sealed gym can rank policies by long-run value without rewarding liquidation.

Any one of these kills or forces revision of the thesis:

- **F1.** A named, material decision class whose correct ranking flips when a quantity outside the two state
  families is added, where that quantity cannot be represented as a claim on parcels, airspace, accounts,
  contracts or assets.
- **F2.** A planted-exploit set where the scored winner is a liquidation policy, and no terminal-mark design both
  blocks it and keeps honest policies' ranking stable. A liquidation policy consumes airspace below shadow value,
  defers maintenance or closure funding, or sheds customers to flatter margin.
- **F3.** Free public data cannot bound remaining airspace or annual disposal for the top-N landfills to within a
  decision-useful interval. Decision-useful means it changes a regional scarcity ranking. The national twin would
  then be catalogue-only.
- **F4.** The wedge cannot reproduce its known-answer set (KA-WST-01..) by M1 with ≤ 12 main crates.
- **F5.** A fresh agent cannot complete the FL-1 journey from `robot-docs` alone by M2.

## Flagship archetypes (where it must work)

| ID | Archetype | Why it is in |
|---|---|---|
| FL-1 | Vertically integrated regional operator: collection + transfer + owned landfill (Casella/WCN-type market) | The whole value chain and internalization (E101, E125) |
| FL-2 | Merchant landfill owner: tipping fees, airspace, LFG/RNG, closure | Airspace value, gas, ARO (E119–E124, E130) |
| FL-3 | Collection-only independent hauler: no owned disposal; buys gate access from rivals | Marginal route economics; tuck-in target (E109–E116) |
| FL-4 | Public system: city enterprise fund or county landfill authority | Rate setting, franchise/RFP, public obligations (E117, E144, E145) |
| FL-5 | MRF + scrap and commodity operator | Sort economics, metal recovery, commodity risk (E129, E220) |
| FL-6 | National consolidator portfolio (WM/RSG-scale) | Network internalization, M&A, capital allocation, the wall (E101–E103, E140) |
| FL-7 | Industrial/specialty operator (Clean Harbors-type), non-hazardous assets only in v1 | Scope edge; OPEN-SCOPE-1 (E132) |

## Flagship programs (cross-archetype capabilities)

| ID | Program |
|---|---|
| FP-1 | National landfill and disposal-market twin |
| FP-2 | Private operator twin (Shadow) from the operator's own tickets, telematics, surveys and billing |
| FP-3 | Airspace stewardship: density, cover, settlement, cell sequencing, expansion |
| FP-4 | Revenue assurance and customer profitability |
| FP-5 | Route and fleet: balancing, disposal-trip scheduling, sizing, maintenance |
| FP-6 | Disposal network and internalization: transfer, rail, own vs third-party, gate pricing |
| FP-7 | Materials recovery and scrap |
| FP-8 | Landfill gas, RNG and environmental obligations: wellfield, attributes, leachate, PFAS, closure |
| FP-9 | Capital and M&A: tuck-ins, diligence, expansion, divestiture remedies |
| FP-10 | Decision cockpit: DecisionCards, PlanOfRecord, agent and human journeys |

## Pass plan (pivotal unknowns from MOR_CASE Part I)

| Pass | Scope | PUs |
|---|---|---|
| B1 | Material and airspace state; landfill physics fidelity; wastedb and the FrankenSim posture | PU-3, PU-9 (matdb) |
| B2 | Collection, fleet, labour, transfer, MRF and scrap fidelity; the route-day; disposal trips | PU-4 |
| B3 | Markets, tipping fees, airspace scarcity value, internalization, municipal contracts, the wall, money/FA, capital | PU-5, PU-9 (FA) |
| B4 | Twin, gym, agency, surface, scope, crate atlas, the wedge and pre-mortem | PU-2, PU-6, PU-7, PU-8 |
| X1 | Cross-exam of B1–B4 by a different model family or a fresh adversary | all |

Every pass must deliver:
- ≥ 3 hypotheses, including a forced third alternative (`origin:third_alternative`);
- a crisp falsifier per hypothesis;
- refuter-first evidence with `E###` or `path:line` anchors;
- a verdict per hypothesis;
- design consequences: ADRs, types, refusals, gates, KAs, PXs;
- a SPINE-CONFLICT list against `planning/PLAN_SPINE.md` §S7–§S11.
