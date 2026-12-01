# R2 — franken_accounting (FA) as FrankenWasteManagement's book of record

**Scope.** How FrankenWasteManagement (FWM) should integrate with franken_accounting. Covers what FA is,
how FrankenMining (FM) and FrankenAggregates (FAG) integrated, a proposed waste domain pack, upstream asks,
and risks. Date 2026-11-30.

**Pins examined (FACT).**
- FA local `main` at `38ba5f39`. The working tree is dirty (`.beads/issues.jsonl`, `crates/fa-cli/src/scenario.rs`).
- Local `main` has **diverged** from `origin/main` (`54988ce4`): 48 commits ahead, 62 behind.
- FAG's pin `455fd0fd` is an ancestor of local HEAD (24 commits behind).
- Only `origin/main` has `external_subledger/manifest.rs` (fa-03s, `5c482f45`) and declared intercompany eliminations (fa-22v5, `d9af1f09`).
- FM: crates `fmine-{fa-bridge,acctpack,metalacct,metrics}` and plan §21.
- FAG: plan §25 and §39, plus `planning/research/R4_franken_accounting_and_aggregates_pack.md` (R4-FAG).

**Labels.**
- **FACT** carries a `path:line` citation. FA paths are relative to `franken_accounting/`; "FM" and "FAG" line numbers refer to their plans.
- **INFERENCE** is my reading, not verified.
- **DESIGN** is a proposal for FWM.
- **VERIFY** marks a regulatory or standards detail that must be confirmed in primary sources.
- Nothing was built or run.

---

## 0. Decision-relevant findings

1. **Integration posture: strictly out of process.**
   - FWM calls `fa --json`, optionally through `fad`, as a digest-pinned subprocess, with a signed intent outbox as fallback.
   - FWM never links `fa-*` crates into its main build. This is the FM, FAG and forestry consensus.
2. **FA records; FWM computes.** FA lacks four things waste needs:
   - units-of-consumption depletion;
   - present-value and accretion math;
   - ASC 606 `Recognize`;
   - mass, volume and energy units.

   Canon rules are linear. Every waste estimate (airspace rate, ARO layers, remediation, IBNR, RIN/LCFS) is computed in an FWM pack. It enters FA as a reviewed `Workpaper` behind an `Adjusting` or `Original` entry.
3. **Post monthly site-family summaries, never tickets or lifts.** The binding constraints are human review under FA-INV-12 and an unproven single-writer scale (FM GB-28).
4. **The gym books nothing in FA.** Simulation uses a local exact fold labelled `NotBookedInFA`. FA receipts are authoritative only for sampled audit worlds and real books (FAG ADR-ACCT-02).
5. **FA is evolving and RED.**
   - `README.md:16`: "Verified at 46e48c36102d (2026-11-23): RED".
   - Beads: 529 total; 242 closed, 164 in progress, 123 open (`br stats` at HEAD).
   - Vision rows V34 (performance) and V38 (operability) are UNPROVEN (plan `:1598,1602`).
   - FWM needs its own conformance suite at one explicit FA commit.
6. **Usable today:**
   - one multi-entity, single-currency book with `fa consolidate`. Intercompany revenue and expense are eliminated via role `intercompany_activity` (`registries/account_roles.toml:86-91`); nothing is posted.
   - straight-line fleet and container schedules (`crates/fa-cli/src/asset.rs:23`);
   - separate US GAAP and IFRS full books.
7. **Top upstream asks, mostly shared with FM and FAG:**
   - units;
   - units-of-consumption depletion with prospective revision;
   - dimensions in feeds and custom dimension kinds;
   - posted and cross-book eliminations, including USD/CAD;
   - authenticated SoD;
   - flat posting cost;
   - `Recognize`.

   New for waste:
   - energy and attribute units (MMBtu, RIN, LCFS);
   - an ARO layer contract;
   - waste tax reason codes (IRC §468, landfill depletion).

---

## 1. FA in one page

### 1.1 Core objects and guarantees (FACT; target design per plan)

| Layer | What it is | Load-bearing guarantee | Cite |
|---|---|---|---|
| Thesis | Journal *is* the database. Balances are certified folds at `(book, branch, known-at, effective)` | Append-only; no authoritative balance rows; corrections are lineage | plan `:7-30` |
| Data model | REA on a bitemporal property graph: `Book`, `LegalEntity`, `Account`, `Dimension`, `Unit`, `Period`, `Entry`, `Leg`, `Party`, `Instrument`, `Event`, `Subledger`, `Document`; edges such as `SUPERSEDES`, `SETTLES`, `OWNS`, `INTERCOMPANY_WITH`, `EVIDENCED_BY` | `Book.base_unit` is **one functional currency**; `LegalEntity.functional_unit` must equal it | plan `:241-305`, `:252` |
| Folio (posting kernel) | Sole writer. Pipeline: admit → resolve → canon → abacus → laws → plan → commit → ack | Balanced per unit (and per entity); leaf-only; required dimensions; period admissibility; SoD; idempotency key ≤64 B. Dry run = steps 1–6 plus certificate; a stale plan is `PlanInvalidated`, never silently replanned | plan `:409-444`, `:499-506`; `registries/limits.toml:34-35` |
| Registers | Derived fold cells | Recomputable by `fa verify registers`; never authoritative | plan `:445-458` |
| Subledgers | Native: one control leaf plus `party` dimension. External: summary must fold a reviewed detail Workpaper | FA-INV-12. Caps: 128 rows, 32 legs, 8,192 B | plan `:477-480`; `crates/fa-journal/src/external_subledger.rs:38-40` |
| Abacus (money) | `Amount{unit, mantissa: i128}`. Exact rationals; 9 rounding, 6 allocation and 11+ FX laws; lots FIFO/LIFO/SpecificId/WeightedAverage | No float; JSON numbers refused; implicit conversion forbidden | plan `:517-549`; `registries/conversion_laws.toml:12` |
| Almanac (periods) | Future → Open → SoftClosed → Closed → Locked, each transition journaled and approved; `CloseRun` DAG | `Original` is inadmissible in Closed/Locked; reopening needs a case | plan `:579-596`, `:648-651` |
| Palimpsest | Entry classes: Original, Adjusting, Reversal, Replacement, Reclassification, Revision, Restatement, PriorPeriodAdjustment, …; dual-control `RestatementCase` | Never edit. Reason code `EstimateChange` exists | plan `:611-647`; `registries/reason_codes.toml:90` |
| Docket (evidence) | Content-addressed `Document` in 22 kinds, including `Workpaper`, `Rate`, `Contract`; custody receipts; provenance grades | Self-sourced evidence needs an independent `Reviewed` attestation | `registries/evidence_policy.toml:42-105`; `external_subledger.rs:357-358` |
| Canon | Total, pure rule language mapping events to legs; dual-control activation | Re-derivation must reproduce the entry. The IR is **linear** (`Literal`, `Input`, `Add`, `Sub`, `Scale` by a constant rational); inputs are only `Date` or `Amount` | `crates/fa-canon/src/ir.rs:45-48,60-83` |
| Statements / Concordat | Statement definitions as data; certified replay; multi-book; `fa consolidate` within one book | A certificate establishes replay and arithmetic, "not GAAP conformity" | `README.md:2972-2975` |
| Notary | MMR accumulator, signed checkpoints, `.fab` bundles, std-only `fa-verify` | Offline outsider verification | plan `:857-893` |
| Teller | One verb registry across CLI, `fad` and `fa-mcp` (88 verbs, 132 MCP tools; V23 plan `:1587`). NDJSON envelope; exits 0 and 2–8, never 1 | Agent profile cannot write trunk (FA-REF-013); refusals carry an executable fix | `registries/exit_codes.toml`; plan `:2858-2900`; `crates/fa-cli/src/cli.rs:80-168` |
| Boundary | "Never silently applies a judgment… which GAAP treatment applies… whether a reserve is adequate" | Judgment lives in skills and domain packs | plan `:43-49`; `README.md:3110` |

### 1.2 Implemented vs planned (vision table plan `:1561-1604`; code at HEAD)

| Capability | Status at HEAD | Waste consequence |
|---|---|---|
| Posting, plans, idempotency, reverse/replace, period law | PARTIAL (V01, V04, V10); usable | Core path works |
| CloseRun DAG | PARTIAL (V07); max 16 tasks (`limits.toml:200-201`); automatic tasks still open (fa-4o0) | The waste close has ~20 steps |
| Asset schedules | Straight-line only, immutable spec, one acquisition leg (`crates/fa-model/src/asset_cost.rs:60-71`). "Estimates and replacement corrections require a separate lifecycle protocol" (`crates/fa-journal/src/asset_cost.rs:1752`) | Fleet works. **No UoP and no life revision** |
| Units | 13 rows: 8 currencies, BTC, ETH, SHARE, single-sided HOUR and EACH; `fa unit` is `list` only | **No ton, yd³, MMBtu or RIN** (`registries/units.toml:13-123`; `crates/fa-cli/src/laws.rs:207-210`) |
| Statistical quantities | Single-sided legs only on Statistical accounts, in EACH or HOUR | RIN/LCFS *counts* can sit in EACH today (`crates/fa-journal/src/post.rs:4103`) |
| Dimensions | 8 fixed kinds (cost_center, department, project, product, region, fund, grant, segment) plus legal_entity and party | No site, cell, route or contract kind (`crates/fa-model/src/ids.rs:444`) |
| REA events / instruments | 8 event kinds, no Custom (`crates/fa-model/src/rea.rs:707-716`). Instrument kinds lack surety, LOC and trust (`rea.rs:99-111`) | Waste events and financial assurance stay in FWM |
| External feed rows | Fields limited to `source_digest, account, side, amount, entity, party` | Dimensions are refused (`crates/fa-cli/src/external_subledger.rs:104-115`) |
| Consolidation | Single book, shared functional unit: eliminations, NCI and certificates, none posted. Cross-book and CTA are open (fa-76hy). `Elimination`/`Revaluation` classes are refused as not implemented | US-only groups OK; US+Canada groups not (`README.md:96-99`; `crates/fa-journal/src/post.rs:1131`) |
| Book-to-book reason codes | Closed enum of 9 | No §468, depletion, ARO or self-insurance code (`crates/fa-statements/src/concordat.rs:43-64`) |
| SoD | PARTIAL (V19): keyless `--as` bypass; approvals unsigned (fa-z46b) | Blocks the Real tier |
| Performance | UNPROVEN (V34: 0/20 SLOs; V38: 100k-entry operability) | Gym and per-event posting infeasible |
| Erasure | `ErasureCut` unavailable (V18, plan `:1582`) | No customer PII in the journal |
| Foundations | asupersync `78b64636` (0.5.0); fgdb `1f854205`; `nightly-2026-08-31`; `-Z bindeps` | Drives the subprocess posture (`franken-stack.lock:19-20,31`; `rust-toolchain.toml`; `README.md:3167`) |

---

## 2. The integration pattern FM and FAG converged on

### 2.1 Side by side

| Aspect | FrankenMining (§21, `fmine-fa-bridge`) | FrankenAggregates (§25, §39) | FWM (DESIGN) |
|---|---|---|---|
| Transport | `fa --json` subprocess via `fad`; signed-outbox fallback; agents use `fa-mcp` on drafts (FM `:4310-4318`) | "Strictly out-of-process `fa --json`" (FAG `:15649`); no FA package in any lock (INV-P7, FAG `:11739`) | Same. Check FA revision, binary digest and exit-table digest before every call (forestry ADR-FA-05, R4-FAG `:342`) |
| Linking | "No `franken_accounting` Rust crate is linked here" (`fmine-fa-bridge/CONTRACT.md:4`). `fa::Book` only in `tools/fa-conformance` | Rejected | Embedded API only in an isolated conformance tool |
| Pin | FD-FA-00 rev plus INT-FA-001 suite FA-ACC-01…14 (FM `:4395-4408`, `:8750`) | `455fd0fd`; capability evidence `SourceObserved`/`ApiReachable`/`RuntimeWitnessed`/`Missing` (FAG `:13275`) | One pin, evidence graded per capability; full rerun on any re-pin |
| Exit handling | 3/7 → `Refused` (human triage, never auto-modify); 6 → replan or ALARM; timeout → `Indeterminate`, reconciled by key (FM `:4360-4363`) | FA 0, 2–8 mapped to `FQUARRY-REF-501…507`. **Exit 9 = outcome unknown after possible send** (FAG `:13363-13373`) | Adopt FAG's table and exit 9. A refused or unknown slot never mints a new key (FAG `:13320`) |
| Routes | Mostly `PostEntry`/`PostBatch`; `RecordEvent` only for Shipment/Sale; `fa subledger detail` → Workpaper → `subledger feed` (`CONTRACT.md:27-33`) | `fa invoice`/`fa bill` for native AR/AP; reviewed `PostEntry` with dimensions; feeds within caps (FAG `:13301-13308`) | Same split (§3.4) |
| Granularity | One summary per (site, flow family, month, book). Truck, assay and shift posting prohibited (FM `:4330-4339`) | Tickets never posted; sizing assumes 68 posts per book-month (FAG `:13467-13473`) | One summary per (site, family, month, book) |
| Merkle folding | Each (account, side, dimension tuple) becomes one detail row whose `source_digest` is the MMR root of its ledger slice. Overflow splits by cost_center, then product. Key `fmine1:<book>:<slot>:<site>:<family>:<period>:g<gen>` (FM `:4341-4351`) | `gross_fold` digest in the intent envelope (FAG `:13259`); population roster KAT-AGG-19 (FAG `:13429`) | Same, with an `fwm1:` key |
| Evidence and review | Triple: Workpaper (`Generated`) + one non-self-sourced document + independent human `Reviewed{against}` (FM `:4371-4378`) | Same. In Sim, a world-owned **Referee** labelled "referee-reviewed, not human-audited" (R4-FAG `:121-125`) | Same; Referee only in gym worlds |
| Bottleneck | Monthly review ρ≈0.25 vs daily ρ≈7.5; "the binding server is the human reviewer" (FM `:4712-4728`) | An unresolved slot blocks close (INV-ACCT-4, FAG `:13343-13346`) | Same |
| Gym | — | Local pure-Rust fold labelled `NotBookedInFA`. FA only on sampled audit worlds (FAG `:7114-7121`). 557,056 posts ≈ 65,733 worker-s vs a 43,200 CPU-s budget (FAG `:13467-13473`) | Same |
| Policy QA | Versioned policy objects with approvers (FM `:4285-4291`) | Independent `AccountingPolicyOracle`, because parity cannot catch a shared wrong-but-balanced classification (FAG `:7141-7148`) | Same |
| ERP | `ledger_of_record = fa | erp:<system>`, fixed per book. ERP books never commit to FA trunk (rule I3, `CONTRACT.md:59`; FM `:4272`) | Shadow tier reads operator books only | Same; ERP mode likely the default for real operators (INFERENCE) |
| Kill | KILL-1 (FM `:4409-4416`): scale miss at month 9 → monthly only; fit miss at month 15 → local certified ledger with FA as a draft adapter. "Never fork FA, never build a GL." | KILL-FA-BRIDGE (FAG `:13486-13489`) | Same |

### 2.2 Why aggregates chose "strictly out of process" (still valid at HEAD)

1. **Runtime skew.**
   - FA pins asupersync 0.5.0 (`franken-stack.lock:19-20`).
   - The suite pin is 0.7.0, 4,053 commits later (R4-FAG `:46`, `:350-359`).
   - Expected consequence: FWM and FA could not share a `Cx` or one asupersync package id. FAG's H-SKEW is untested, so this stays INFERENCE. R4-FAG's decision: "treat FA as a binary, whatever the spike shows" (`:359`).
2. **Toolchain.** FA needs `nightly-2026-08-31` and `-Z bindeps` (`rust-toolchain.toml`; `README.md:3167`).
3. **Churn and maturity.** FA is RED with diverged histories. A binary boundary allows pinning by digest and grading each capability without recompiling.
4. **Single-writer lease.** `fad` owns each book's writer lease (`AGENTS.md:83`). An embedded writer would contend with it (FA-REF-018).
5. **Authority by receipt.** Only a verified receipt proves money was booked: entry vid, digest, sequence and certificate (FAG `:13285-13289`). Process isolation turns a lost ack into an explicit `Unknown` instead of an in-memory success.
6. **Dependency hygiene.** INV-P7 keeps FA out of main's lock.
7. **Doctrine.** FA excludes GAAP interpretation (plan `:43-45`), so nothing domain-specific would live in-process anyway.

### 2.3 Slot lifecycle (FM automaton with FAG states)

Main path: `Planned → Prepared{workpaper_digest} → Imported{doc_oid} → Reviewed{attestation} → Planned@FA{plan_digest} → Sent → Committed{EntryRef, cert}`.

Exception states and corrections:
- `Refused{FA-REF}`, `Unknown` (exit 9), `Quarantined`.
- Drift in an open period: `Replace` (Reversal + Replacement, g+1).
- Drift in a closed period: `Adjusting` with `EstimateChange`, in a new slot (FM `:4352-4369`).
- ERP mode ends at `HandedToController → MatchedInErp | Exception`.

### 2.4 Kept vs ruled out

| Kept | Ruled out (why) |
|---|---|
| Monthly Merkle-folded summaries with exact descent to detail | Per-truck, ticket or assay posting: writer time and review (FM `:4338`) |
| Evidence triple and an independent reviewer | Generated-only evidence or the Agent profile on trunk (FA-REF-013) |
| Deterministic keys, generation bumps | Keys derived from wall clock, retry count or the current grant (FAG `:13320`) |
| Interim money-only legs; chart-leaf encodings (FM `:4380-4393`) | Back-posting when units ship; switch in the first open period instead |
| Gym fold labelled `NotBookedInFA` | One FA worker per scored effect (budget overrun) |
| Canon as **account determination only** (FM `:4301`) | Canon doing quantity × price, tables or PV (linear IR) |
| Definition-typed metrics | Headline ASP or EBITDA as accounting inputs (FAG `:13194`) |
| One suite-wide FA pin and conformance workspace (R4-FAG `:1014`) | Forking FA or building a GL (FM `:4416`) |

---

## 3. Proposed waste domain pack (`fwm-acctpack`; DESIGN)

### 3.1 Doctrine (adopting FM `:4270-4292`)

- FA owns money. FWM owns tons, yd³, lifts, gas, attributes and surveys.
- FWM owns every estimate, through versioned policy objects with approvers; a missing policy object is a refusal.
- Every computed amount reaches FA as a reviewed `Workpaper`.
- Density and airspace-utilization factors are *measurements*, never conversion laws (R4-FAG `:60`).
- US GAAP and IFRS run as separate full books (AdjustmentLayer is not surfaced; FD-FA-10).
- Each functional currency gets its own book (plan `:252`; fa-viui).

### 3.2 Phenomenon → treatment → FA mapping

Standards text and issuer practice need VERIFY against the codification and 10-K/annual reports.
"Pack" means FWM computes the figure.

| Phenomenon | US GAAP mechanics | IFRS / Canada delta | FA mapping |
|---|---|---|---|
| **Airspace as depletable asset** | Capitalize land (non-depletable portion excluded), permits, cells, liners, leachate and gas systems. **Units-of-consumption:** rate = (net capitalized + estimated future development) ÷ remaining airspace (yd³, or tons via measured density); charge = rate × surveyed consumption | IAS 16 allows units-of-production; componentization (IAS 16.43) | No UoP in FA (`asset_cost.rs:1`). Pack computes; monthly `Adjusting` Dr depletion / Cr accumulated depletion, `project` = cell. Evidence: survey + scale register. KAT-W1 |
| **Capacity revisions and probable expansion** | Expansion airspace included under issuer criteria (land control, commitment, permit progress, no fatal flaw, feasibility; VERIFY WM/RSG/WCN). Revision is a **change in estimate, applied prospectively** (ASC 250). On denial, remove expansion airspace and future cost; test ASC 360 | IAS 8 prospective; IAS 36 one-step test with reversals (except goodwill) | `Adjusting` + `EstimateChange` in the open period, **never** `Restatement` |
| **Cell development: capitalize vs expense** | Cells, liners, leachate collection capitalized. Daily cover, operating leachate treatment expensed. Interest capitalized (ASC 835-20) | IAS 23 similar | CIP-landfill leaf, `project` = cell; `Reclass` to in-service |
| **Capping, closure and post-closure ARO** | ASC 410-20. Layers are incurred as airspace is consumed: expected cash flows inflated (e.g., 2.5%), discounted at the **credit-adjusted risk-free rate** of the layer's period. Interest-method accretion, usually in operating cost. Upward revision = new layer at current CARFR; downward = weighted-average historical rate. Post-closure care is generally 30 yr (40 CFR 258.61; VERIFY) | IAS 37 + IFRIC 1. **Current pre-tax rate** reflecting liability risk (commonly risk-free, not credit-adjusted). **Whole provision remeasured** each date; change adjusts the asset; unwinding is a **finance cost**, which moves EBITDA. Matters for GFL (IFRS per brief; VERIFY) | FA has no PV engine. Pack layer ledger → `Adjusting` (Dr ARO asset / Cr ARO liability) plus accretion `Adjusting`, separately in each book. KAT-W2: **+21% gap** on identical facts |
| **Environmental remediation** | ASC 410-30 / 450-20: accrue if probable and estimable. Best estimate, else **low end of range**. Discount only if timing and amount are reliably determinable. Recoveries (insurance, other PRPs) recognized gross | IAS 37: more likely than not; expected value; discount if material; reimbursement only when "virtually certain" | `Accrue`/`PostEntry`, `project` = remediation site; recovery as a separate receivable, never netted |
| **Financial assurance** | Surety bonds and LOCs are off balance sheet (disclosed; LOCs consume revolver). Closure trusts are **restricted** cash/investments, not offset against the ARO. Mechanisms under 40 CFR 258.74 (VERIFY) | IFRS 9 classification of trust assets | Restricted-cash and trust leaves; `fa bank` reconciliation of trust statements; cash flow includes restricted cash (ASU 2016-18) via `fa gl cash-flow --policy`. Surety and LOC tracked in an FWM register (UA-FA-WM-11) |
| **Intercompany (collection → transfer → landfill)** | Segments at market-based transfer prices; eliminated on consolidation. WM reports intercompany eliminations (deep-research `:391`). Consolidated result is invariant to the transfer price | IFRS 10 same | One multi-entity USD book: balancing `legal_entity`; roles `intercompany_activity` and `intercompany`; `fa consolidate --certify`. Cross-currency: pack worksheet citing certificates. KAT-W3 |
| **Tipping fees** | ASC 606, recognized at a point in time on disposal. Volume rebates are variable consideration. Profiling fees are separate if distinct | IFRS 15 ≈ | Site-month feed (≤128 rows) or `PostEntry`, `product` = waste stream; tons stay in the Workpaper |
| **Fuel and environmental surcharges** | Part of the transaction price (revenue, not a cost offset). Fee practice carries litigation exposure (INFERENCE) | ≈ | Separate revenue leaves for price-volume decomposition |
| **Franchise fees, host-community fees, royalties** | Gross-receipts franchise fees imposed on the hauler may **not** qualify for the ASC 606-10-32-2A tax exclusion → gross revenue plus expense. Host fees and per-ton royalties are operating cost | Principal/agent judgment | Policy object `FeePresentation` per jurisdiction; `bill`/`Accrue`, `party` = municipality |
| **Municipal contract revenue (ASC 606)** | Series of daily services, over time. CPI/disposal escalators allocated to the period they relate to (606-10-32-40), often via right-to-invoice (606-10-55-18). Penalties are variable consideration. Up-front payments to municipalities are consideration payable (606-10-32-25), amortized against revenue. Commissions per ASC 340-40. Advance billing → contract liability | IFRS 15 ≈ | Native AR subledger for municipal accounts (`fa subledger add … --kind receivables`); `invoice`; deferral release `Adjusting` until `Recognize` (UA-FA-WM-08) |
| **Recyclable commodities and rebates** | Revenue when control transfers. Payments to material **suppliers** are purchases. Where the municipality also pays processing fees, any payment above the material's fair value is consideration payable (contra revenue). Revenue-share indexes are variable consideration | IFRS 15; IAS 2 (no LIFO) | `PostEntry` per MRF-month; policy object splits purchase vs contra revenue; index as a `Rate` document (UA-FA-WM-12) |
| **Scrap metal** | Inventory at lower of cost and NRV (ASC 330); write-downs not reversed | IAS 2 allows reversal | Money-only now; pack lots, like `fmine-acctpack` moving average. FA lots (`registries/lot_laws.toml`) once a mass unit exists |
| **RNG/LFG and attributes (D3 RINs, LCFS, 45Z)** | Gas and power under ASC 606; PPAs may embed a lease or derivative (ASC 842/815, NPNS). No authoritative guidance on self-generated RINs/LCFS; policy options: (a) zero/nominal-cost inventory, revenue on sale; (b) joint-cost allocation; (c) intangible at fair value on generation. D3 requires qualifying transport use; ~77,000 Btu LHV per RIN (VERIFY 40 CFR 80.1415). 45Z for 2025–2029 (deep-research `:342`; VERIFY) and transferable under §6418: ASC 740 vs government-grant analogy (VERIFY FASB grants topic). RIN splits with dispensers raise principal/agent | IAS 20 grants or IAS 2/38 for credits; disclose the policy | Gas revenue via `invoice`. Attribute inventory leaves by type and vintage (`product`). Counts on Statistical accounts in `EACH` (allowed, `post.rs:4103`). Separate tax-credit receivable |
| **Customer and franchise intangibles; goodwill** | ASC 805: customer lists, franchise and municipal contracts, non-competes, permits/airspace inside landfill assets, AROs at acquisition fair value (acquirer's CARFR). Straight-line or accelerated amortization; annual goodwill test (ASC 350). Measurement-period adjustments recognized in the current period, not restated | IFRS 3 full-goodwill NCI option; IAS 36 CGUs | PPA `PostEntry` with Workpaper. Straight-line via `fa schedule asset create --kind amortization`; accelerated patterns computed in the pack. Adjustments are `Adjusting`, not `Restatement` |
| **Fleet and containers; leases** | Straight-line with salvage; life changes prospective. ASC 842 operating/finance; usage-based payments excluded from the liability | IFRS 16 single model puts all leases on balance sheet and **raises EBITDA**; IAS 16 components | `fa schedule asset create … --periods N` per acquisition debit; a batch needs distinct acquisitions (`asset_cost.rs:210`). Life revision is blocked (`:1752`) → UA-FA-WM-02. Lease amortization in the pack |
| **Self-insurance (auto, GL, WC)** | Actuarial IBNR; discounting only if reliably determinable (policy); recoveries gross. Large in waste | IAS 37; discount if material | Monthly `Accrue` per line; quarterly actuarial true-up `Adjusting` |
| **Multiemployer pension** | ASC 715-80 contributions expensed. ERISA withdrawal liability under ASC 450-20 when probable and estimable; installment PV | IAS 19 (DC if insufficient information) / IAS 37 | `Accrue`/`PostEntry` with the plan notice as evidence |
| **Landfill operating, lease and royalty deals** | Operating a municipal site may be: a lease (ASC 842); a service concession (ASC 853), with no PP&E recognized; or purchased airspace rights, capitalized and depleted. Per-ton royalties are variable cost; minimums are fixed | IFRIC 12 intangible or financial-asset model | Policy object per site agreement; `Contract` evidence |
| **Non-GAAP** | Adjusted EBITDA (definition must state how depletion, **accretion**, impairment and M&A costs are treated); adjusted FCF (CFO − capex + asset-sale proceeds ± items); internalization rate; organic decomposition into price/yield, volume, fuel, commodity, acquisitions and FX | Accretion sits in finance cost under IFRS, so EBITDA is not comparable across bases | Definition registry, like `fmine-metrics`. Money inputs are certified FA reads; operational KPIs come from FWM. Use an order-independent decomposition (FM uses LMDI, `fmine-metrics/src/lib.rs:7`) |

### 3.3 Chart families and dimension map

**Chart leaf families.**
- **Landfill assets:** land (non-depletable), landfill development, capping assets, ARO asset, accumulated depletion, CIP-landfill.
- **Obligations and reserves:** ARO liability (current/non-current) per site; remediation liability; self-insurance reserves with gross recoverables; MEPP withdrawal.
- **Restricted funds:** restricted cash and trusts.
- **Revenue and contract balances:** deferred revenue, unbilled AR, contract assets and costs to obtain; revenue by service line, surcharge and commodity.
- **Intangibles:** customer, franchise and contract intangibles; goodwill.
- **Leases:** ROU assets and lease liabilities.
- **Intercompany:** due-to/due-from (`intercompany`); intercompany revenue and cost (`intercompany_activity`).
- **Inventories and attributes:** recyclables, scrap, RIN/LCFS inventory; 45Z receivable.
- **Statistical:** attribute counts (EACH).

**Dimension map.**

| FA dimension | FWM meaning |
|---|---|
| `legal_entity` (balancing) | Collection, transfer, landfill and energy entities |
| `party` | Municipalities, opaque customer ids, landowners/host communities, sureties, offtakers, RIN buyers, MEPPs |
| `region` | Country > state/province > market > district > site |
| `segment` | Reportable segment or line of business |
| `cost_center` | Collection ops, transfer, landfill ops, MRF, LFG/RNG plant, shop, G&A |
| `project` | Cell, capping event, remediation site, RNG build, PPA |
| `product` | Residential, commercial, roll-off, MSW, C&D, special waste, commodity grade, RNG, power, RIN D3, LCFS |
| `department` | Spare (e.g., insurance line) |
| `fund`, `grant` | **Never use**: they drive fund-balance closing (FM `:4302`) |

Site, cell, route and contract would each want a custom kind (UA-FA-WM-04). Until then:
- site is a `region` leaf;
- cell is a `project` value.

**Books.**
- US GAAP in USD.
- US GAAP in CAD for Canadian subsidiaries.
- IFRS where required.
- Tax.
- Management.

### 3.4 Granularity and slot families

| Slot family | Unit of posting | Route | Non-self-sourced evidence |
|---|---|---|---|
| `coll` | district × month × book | Billing-system feed (`subledger detail`/`feed`), plus `invoice` for municipal accounts | Billing extract (Connector), contracts |
| `disp` | landfill × month | Feed or `PostEntry` (tipping fees); `Adjusting` (depletion) | Scale-house ticket register; aerial/topographic survey |
| `xfer` | station × month | Feed or `PostEntry` | Scale tickets, haul invoices |
| `mrf` / `scrap` | facility × month; one per shipment for sales | `PostEntry`; `invoice` per buyer settlement | Buyer settlements, bale weights, index `Rate` |
| `energy` | plant × month | `invoice` for gas and power; `PostEntry` for attributes | Pipeline/utility statements; EMTS/LRT statements |
| `aro`, `remed`, `selfins`, `mepp` | site or program × month/quarter | `Adjusting` | Engineering estimate, actuarial report, plan notice |
| `ic` | entity pair × month | Entity-tagged, role-mapped legs | Both sides' Workpapers |

- Ticket-, lift-, route-day- and truck-level posting are prohibited.
- Key: `fwm1:<book>:<family>:<site>:<period>:g<gen>[:p<part>]`, at most 64 bytes.

### 3.5 Known-answer tests (exact rationals, HalfEven to the cent; computed this session)

**KAT-W1: depletion with a prospective revision.**
- Opening: B = $200,000,000; A = 25,000,000 yd³ (20.0M permitted + 5.0M probable expansion). Rate **$8.00/yd³**.
- Month 1: consumption 150,000 yd³ → **$1,200,000.00**.
- Expansion then denied:
  - A' = 19,850,000 yd³;
  - B' = 200,000,000 − 1,200,000 − 30,000,000 (expansion development) = $168,800,000;
  - new rate = 3376/397 ≈ 8.50377834 $/yd³, prospective, with no catch-up.
- Next 3 months at 150,000 yd³: cumulative targets 1,275,566.75, 2,551,133.50 and 3,826,700.25 → **$1,275,566.75** per month.
- Charge cumulative target less the amount recognized, as FA's straight-line law does (`asset_cost.rs:1-9`), so rounding never drifts.

**KAT-W2: ARO under US GAAP vs IFRS.**
- Facts: $12,000,000 in today's dollars, paid at end of year 10. Inflation 2.5% → $15,361,014.53. Consumption is 10% of capacity per year.
- US GAAP:
  - L1 (end Y1, 6%, 9 yr) = **909,216.09**;
  - Y2 accretion = **54,552.97**;
  - L2 (end Y2, 7%, 8 yr) = **894,025.03**;
  - end-Y2 estimate raised to $13,000,000: the 20% consumed adds $256,016.91 undiscounted → new layer at the current 7% = **149,004.17**;
  - **total $2,006,798.26**.
- IFRS: the whole provision at 4% pre-tax risk-free = **$2,431,897.62** (+21%), with unwinding in finance cost.

**KAT-W3: internalization invariance.**
- Collection bills $150,000 for 1,000 t. It disposes 800 t at its own landfill at an internal $65/t ($52,000) and 200 t externally at $70/t.
- The landfill also takes 2,000 external tons at $60/t.
- Gross revenue $322,000 − elimination $52,000 = consolidated **$270,000**. Internalization = **80%**.
- Metamorphic check: repricing the internal rate to $75/t changes segment margins only; consolidated revenue, cost and cash are unchanged (FAG ADR-ACCT-03 analogue, FAG `:7123-7130`).

### 3.6 Close order (FA CloseRun caps at 16 tasks)

1. Bank and trust reconciliations
2. Billing feed / AR tie-out
3. Scale-ticket completeness
4. Airspace survey true-up
5. Depletion
6. ARO layers and accretion
7. Capping settlements
8. Remediation
9. Self-insurance
10. MEPP
11. Deferred revenue release
12. Fee accruals
13. Commodity NRV
14. RIN/LCFS valuation
15. Leases
16. Intangibles
17. Intercompany match
18. `fa revalue`
19. `fa consolidate --certify`
20. Statements and `IssueStatements`, then metrics

Steps past 16 stay as an FWM Workpaper schedule (FAG `:13460`).

---

## 4. Upstream asks (UA-FA-WM-*)

- The `WM` infix avoids colliding with FAG's UA-FA-1…8 (FAG `:13500-13507`) and forestry's.
- "Shared" cites FM FD-FA-nn (FM `:8772-8788`), FAG UA-FA-n, and R4-FAG UA-AGG-n (`:994-1012`).
- File as one suite ask set (R4-FAG `:1014`).

| ID | Ask | Pri | Already asked? | State at HEAD | Interim |
|---|---|---|---|---|---|
| WM-01 | Units TON (short), TONNE, YD3, M3, **MMBTU**, single-sided **RIN** and **LCFS_CREDIT**; exact ST→kg and yd³→m³ laws; **no ton↔yd³ law** | P1 (P0 for scrap lots) | FD-FA-01, FAG UA-FA-1, UA-AGG-1 cover mass/volume; **energy and attribute units are new** | Missing (`units.toml:13-123`) | Money legs; quantities in Workpapers; counts in EACH |
| WM-02 | **Units-of-consumption** schedule: variable denominator (airspace), basis that includes estimated future cost, multi-acquisition pools, prospective **estimate-change lifecycle** (also covers fleet life revisions) | P1 | FD-FA-09, FAG UA-FA-5, UA-AGG-7 | Straight-line only; estimate changes refused (`asset_cost.rs:1752`) | Pack + `Adjusting`/`EstimateChange` |
| WM-03 | ARO/provision **layer contract**: FA validates layer identity, per-layer rate, accretion = rate × carrying, GAAP-layer vs IFRS-remeasure rule, layers summing to the balance. Not an estimator | P2 | Partial: FM pack part 6 computes AROs (FM `:4448-4470`); UA-AGG-6 asks `AROTaxTiming`. **New as a contract** | Absent | Pack layer ledger |
| WM-04 | Custom dimension kinds: site, cell, route, contract, vintage | P1 | FD-FA-03, UA-AGG-9 | 8 fixed (`ids.rs:444`) | `region`/`project` encoding |
| WM-05 | Registered dimensions in external-feed rows | P0 (cheap) | FAG UA-FA-2, UA-AGG-2, FF OPEN-ACCT-2 | Refused (`fa-cli/src/external_subledger.rs:104-115`) | `PostEntry` summaries with dims |
| WM-06 | Posted eliminations; declared intercompany pairs; cross-book consolidation with USD/CAD translation and CTA; multi-parent | P0 | FD-FA-02, FAG UA-FA-3, UA-AGG-3 | Single-book read only; fa-22v5 only on `origin/main`; fa-76hy open | Per-book `fa consolidate` + pack translation |
| WM-07 | Registry-driven reason codes: `Sec468ClosingCosts`, `LandfillDepletionBasis`, `AROTiming`, `SelfInsuranceTiming`, `Sec197`, `BonusDepreciation`, `Credit45Z`, `IFRSProvisionRate`, `IFRS16Leases` | P1 | FD-FA-10, UA-AGG-6; **codes are new** | Closed enum of 9 (`concordat.rs:43-64`) | Nearest code + memo |
| WM-08 | `Recognize` multi-period release (advance billing, contract costs, consideration payable) | P1 | UA-AGG-10, FF ask 9 | Open (V09/V21, plan `:1573,1585`) | Pack-scheduled `Adjusting` |
| WM-09 | CloseRun automatic tasks and a cap above 16 | P1 | FD-FA-12, UA-AGG-12 | 16 (`limits.toml:200-201`) | Split runs |
| WM-10 | Document kinds: ScaleTicketRegister, AirspaceSurvey, EngineeringCostEstimate, Permit, FinancialAssurance, FranchiseAgreement, HostCommunityAgreement, ActuarialReport, EmtsRinStatement, LcfsCreditStatement, CommodityIndex | P1 | FD-FA-08, FAG UA-FA-7, UA-AGG-8 | 22 fixed (`evidence_policy.toml:42-105`) | `Workpaper`/`Contract`/`Rate` + tags |
| WM-11 | Instrument kinds SuretyBond, LetterOfCredit, TrustFund, Permit; roles `restricted_cash`, `asset_retirement_obligation`, `contract_liability`, `self_insurance_reserve` | P2 | Partly FD-FA-09 (FixedAsset/Derivative) | Fixed (`rea.rs:99-111`; `account_roles.toml`) | FWM register |
| WM-12 | Non-currency `Rate` documents (commodity, RIN and LCFS indexes); commodity remeasurement law | P1 | FD-FA-06 | Absent | Price decks in FWM |
| WM-13 | Custom REA event kinds; Canon quantity × rate and table inputs | P2 | FD-FA-04, FD-FA-05 | 8 kinds; linear IR | Events stay in FWM |
| WM-14 | Authenticated SoD and delegated reviewer (V19) | P0 (Real) | FD-FA-14, FAG UA-FA-4, UA-AGG-4 | PARTIAL (plan `:1583`) | Gym Referee; Shadow human |
| WM-15 | Post cost flat in book size; active SLOs (V34/V38) | P0 (scale) | FD-FA-16, UA-AGG-5 | UNPROVEN | ≤300 publications/book-month (FM KILL-1) |
| WM-16 | Rotation-safe lookup of a committed entry by key and effects | P0 | FAG UA-FA-6, UA-AGG-11 | Capability checked before recorded-plan lookup (FAG `:13326`) | `Unknown` + read reconcile |
| WM-17 | `PostBatch` with external-feed members | P1 | FD-FA-15, UA-AGG-15 | OPEN | Per-entry posting |
| WM-18 | One reachable release commit (resolve the local/origin divergence) and published binary digests | P0 | FAG OPEN-PROG-3 | Diverged 48/62 | Pin an explicit commit |

---

## 5. Risks, and what FA must never be asked to do

### 5.1 Risks

| Risk | Evidence | Mitigation (DESIGN) |
|---|---|---|
| FA verdict RED; claims outrun gates | `README.md:16`; V35 RED (plan `:1599`) | Own suite (FA-ACC analogue + KAT-W1…3) at one pin |
| Diverged FA histories | 48 ahead / 62 behind | Explicit commit pin; full rerun on any re-pin |
| Unproven scale; single writer | V34/V38; FM debug run 118→439 ms over 300 posts (FM `:4299`) | Monthly summaries; gym fold; KILL criteria |
| Review is the bottleneck | FM `:4712-4728` | One reviewer per close step; batch by site-month |
| Wrong-but-balanced classification passes parity | FAG `:7141-7148` | Independent `AccountingPolicyOracle` |
| Large GAAP/IFRS gap (KAT-W2) | IAS 37 vs ASC 410-20 | Separate books; never derive IFRS from GAAP by memo |
| Estimate changes misfiled as restatements | ASC 250 | `EstimateChange` `Adjusting`; cases only for errors |
| PII in an immutable journal | V18; plan `:654` | Opaque party ids; no names or addresses in memos or tags |
| Cross-currency groups | Functional-unit guard; fa-76hy | Per-currency books + pack translation |
| Units arrive mid-life | FM `:4385` | Switch in the first open period; no back-posting |
| asupersync and toolchain skew | `franken-stack.lock:19-20` | Binary boundary only |

### 5.2 FWM must never ask FA to

1. **Decide treatment.** Probable expansion, CARFR, capitalization, principal vs agent, RIN/LCFS policy, impairment, reserve adequacy and GAAP vs IFRS are all judgments (plan `:43-45`).
2. **Compute estimates.** Depletion, PV, accretion, IBNR and NRV are out of scope: Canon is linear, and a certificate is "not GAAP conformity" (`README.md:2975`).
3. **Hold operational truth.** Lifts, tickets, GPS, weights and millions of residential AR accounts stay out; there is no second posting universe (FM `:4283`).
4. **Convert physical measures.** No ton↔yd³, wet↔dry or gallons↔RIN conversion (`conversion_laws.toml:12`).
5. **Plug or auto-balance mismatches.** They go to an exception register.
6. **Let agents write trunk**, or accept Generated-only evidence without independent review.
7. **Edit or delete entries.** Use reversal, replacement or a case.
8. **Treat gym folds or dry-run plans as booked money.**
9. **Use `fund`/`grant`** outside fund accounting.
10. **Act as permit, financial-assurance or EPA/state compliance system of record.**
11. **Be linked, forked or patched** by FWM.

---

## 6. Open questions

- **OPEN-WM-ACCT-1.** Default policy objects: whose expansion criteria and CARFR/inflation conventions (WM, RSG, WCN under US GAAP; GFL under IFRS)? VERIFY in filings.
- **OPEN-WM-ACCT-2.** Is ERP-mirror mode the real-tier default (INFERENCE: yes for mid-size and large haulers)?
- **OPEN-WM-ACCT-3.** RIN/LCFS policy default; 45Z treatment under ASC 740 vs the grant model. Watch the FASB grants topic (VERIFY).
- **OPEN-WM-ACCT-4.** Join FM, FAG and forestry in one shared FA conformance workspace and pin (recommended; R4-FAG `:1014`).
