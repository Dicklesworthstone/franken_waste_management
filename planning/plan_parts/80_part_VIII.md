# Part VIII — Milestones, work packages and beads

Part VIII turns Parts I–VII into an order of work.
- Milestones say what must be true and when (§55).
- Work packages group the work by owner and budget (§56).
- The bead table is the dependency graph that implementation agents pick from (§57).

Dates are TARGET. They are re-derived at M0 from measured velocity, under the budget rule of ADJ-27: executable KAs,
seams and staff-weeks, never crate count. A *month* is calendar elapsed time; a *staff-week* is one supervised
implementation lane working one calendar week (review R04).

## 55. Milestones M0–M4 with exit criteria

### 55.1 Calendar (TARGET; planning date 2026-11-30)

| Milestone | Month | Date | Theme |
|---|---|---|---|
| Week 1 | 0 | 2026-12-07 (hard stop 2026-12-31) | Mirror the at-risk federal series |
| M0 | 3 | 2027-02-28 | Spine and truth |
| 2027-01-15 | 1.5 | 2027-01-15 | GATE-FIELD-02 checkpoint: consented-sample request out (WP-18) |
| M0 + 6 wk | 4.5 | 2027-04-11 | GATE-WEDGE-01 chooser (post-exit review); GATE-FIELD-02 first sample |
| M1 | 6 | 2027-05-31 | The wedge: one vertical company in Sim, TX/CA twin, F3; KILL-WEDGE-DATA decided |
| M1.5 | 9 | 2027-08-31 | Checkpoint: the gates moved out of the M1 exit after review (§51.2) |
| M2 | 12 | 2027-11-30 | Company tier in Sim; national twin; Shadow read-only; MCP |
| M3 | 18 | 2028-05-31 | Capital and M&A; cockpit; remote sensing; scope review |
| M4 | 24 | 2028-11-30 | Books: FA bridge at a pin |

### 55.2 What each milestone delivers

**Week 1.**
- A day-1 `wget --warc` capture (BD-000) needs no Rust code. It takes an enumerated list:
  - GHGRP HH/TT 2010–2023, every table with expected row counts;
  - LMOP files and the history archive;
  - the EIP RY2024 copy (T3, isolated), EFOM and RIMOM;
  - SWIS and ECHO snapshots.
- A SHA-256 manifest is anchored externally (a pushed signed tag or an RFC 3161 timestamp). BD-001 imports the
  WARCs into the CAS mirror later, and GATE-DATA-01 is verified from the manifest, never by re-fetching.
- Nothing else is allowed to delay this. EPA states that the current LMOP information-collection approval expires
  on 2026-12-31, and the GHGRP rescission proposal is pending. Neither by itself means the data will vanish, but
  capture now is cheap and a later capture may be impossible to verify (review R10).
- Exit: GATE-DATA-01.

**M0, spine and truth.**
- Ships:
  - seven crates (`fwaste-wire`, `-core`, `-ledger`, `-runtime`, `-sealer`, `-verify`, `-cli`) and `xtask`;
  - the two ingest crates;
  - MVC-0;
  - the TX/CA twin pilot as `QuantitySet`s;
  - `wastedb` W0 packs (the parity gate, GATE-MAT-01, moved to M1);
  - the KA register as executable fixtures;
  - the KA-to-module matrix;
  - one ticket-to-verifier trace;
  - the E124 card in closed form (BD-084a; λ marked uncertified);
  - the v1.2 foundations: decimal-string wire, occurrence and payload identity, the crash protocol and census,
    `fwaste-gaterun`, the dependency qualification matrix, and the registry compiler (GATE-REG-01).
- In parallel from week 1: the operator-data feasibility study (WP-18), with a consent request out by
  2027-01-15.
- An agent can:
  - quote the E124 special-waste load as a robust-accept band from closed-form arithmetic;
  - run bare `fwaste` triage;
  - read `robot-docs`;
  - read a TX or CA twin card as a set;
  - see every refusal teach its next action.
- Nothing runs a business effect yet.
- Exit: every `exit` gate in §51.1. `cap` gates in §51.1 are evaluated and their kills applied.

**M1, the wedge.**
- Ships:
  - `fwaste-stream`, `-collect`, `-disposal` and `-gym`;
  - Analog-Vertical-01 end to end (ticket → route-day → disposal trip → airspace → λ diagnostic → receipt);
  - FL-1 Commercial season and FL-2 special-waste quote in Sim;
  - flight school levels 1–6;
  - the F3 test on regional rankings;
  - one holdout-state adapter (BD-140a, MI or NC); full MVC-1 is M2 (BD-140).
- An agent can:
  - run FL-1 for a Commercial season;
  - quote a special-waste load as a robust-accept band;
  - remove a route-day with a schedule witness;
  - read a catchment scarcity report;
  - take the GATE-AGENT-01 dry run (scored and recorded; a watch, not an exit gate).
- Exit: every `exit` gate in §51.2 marked "Blocks M1". The rest of §51.2 closes at M1.5. GATE-FIELD-02 is a
  standing monitor and GATE-WEDGE-01 a post-exit review of M0; neither is an M1 prerequisite (review R04).
- KILL-WEDGE-DATA is decided at M1: without a consented sample, FL-1 Shadow moves to M3.
- GATE-TWIN-01 is the go/no-go for the national twin. On failure, KILL-TWIN-CAP narrows Part IV before M2 work
  starts.

**M1.5 checkpoint (month 9; new after review).**
- Closes the gates the review moved out of the M1 exit, because M1 carried 52 gates and ≈ 45 staff-weeks in 13
  weeks: LFG-02, XFER-02, GYM-05/06, SEAL-02, FCST-01, WALL-01, TWIN-03, LEACH-01, CLOSE-01, OBL-01, ACCT-02.
- v1.2 adds: GYM-07, AUTH-03, DECIDE-03/04, KILL-01, CONF-01 and oracle members OR-WST-06..08 of GYM-04.
- Held-out releases stay off until GATE-SEAL-02 passes.
- M2 work may start before M1.5 closes. M2 cannot close until it does.

**M2, company tier in Sim and the national twin.**
- Ships:
  - the M2 crate unlocks: twin, market, recover, authz, field, decide, mcp, geo;
  - national twin cards and catchments;
  - MRF partitions, scrap and organics;
  - municipal bids and rate cases;
  - Shadow read-only connectors with compartments;
  - the wall correlation tests;
  - flight school levels 7–12;
  - the FA stub bridge;
  - the `waste-v1/` upstream submission.
- An agent can run FL-1 through FL-5 for a Year, with five seasons and the `LiabilityTail` evaluator, as a company
  under a Charter with desks and mandates.
- First Part IX slices: X01, X03, X10, X12 and `ImpactOfEvidence` (§58, §60.1).
- Exit: every `exit` gate in §51.3. `cap` gates (including GATE-AGENT-01 at exit and every Part IX gate) are
  evaluated and their kills or withheld capabilities announced.

**M3, capital, cockpit and scope.**
- Ships:
  - capital programs, M&A and remedies;
  - the read-only TUI;
  - remote-sensing members;
  - FL-6 portfolio runs.
- Decisions taken at M3:
  - the GATE-SCOPE-HAZ-01 review;
  - the KILL-CUST-HOLDOUT deadline;
  - the FA pin decision (OPEN-FA-1).
- First Part IX slices: X02, X04, X07, X08, X09, X11, E37, E38, P25, P26, P29, P31.
- Exit: GATE-CAP-01, GATE-CAP-02, plus every M3-due OPEN item resolved or given a new degraded behaviour.

**M4, books.**
- Ships:
  - `fwaste-fa-bridge` and `fwaste-acctpack`;
  - KAT-W1/W2/W3 posted through a pinned `fa`;
  - a five-season company run whose workpapers post.
- First Part IX slices: X05, X06, E39, P28.
- Exit: GATE-FA-01, or KILL-FA-BRIDGE with signed workpaper bundles.

### 55.3 Milestone rules

- Gate classes follow ADR-VER-08 (review R04).
- A gate's milestone is a deadline, not a start date (added in bead review). When a bead scheduled for an earlier
  milestone depends on the bead that closes a gate, that gate must pass by the earlier milestone. BD-005
  (GATE-DATA-03) passes by M0, and BD-087 (GATE-CLOSE-01) and BD-122 (GATE-WALL-01) pass by M1, because M0 and M1
  beads depend on them.
- A milestone closes only when every `exit` gate has a `GateRecord` from an independent `fwaste-gaterun` rerun
  (ADR-VER-02).
- A `cap` gate that fails closes the milestone under its kill's fallback or withholds its capability, with the
  preserved and withdrawn outputs of ADR-KILL-04. That narrowing is announced in the milestone record.
- An `exit` gate that fails holds the milestone. The lead either fixes the failure or changes the plan through
  §0.5.
- A `review` or `monitor` entry is never a prerequisite of the milestone it is measured from. The registry compiler
  refuses such a dependency (FWASTE-REF-540).
- Every OPEN item due at a milestone is resolved, or given a new due date, a reason and a capability-specific
  degraded behaviour (ADR-KILL-04), before close.

## 56. Work packages

### 56.1 The packages

Staff-weeks are TARGET estimates for one human-supervised implementation lane. They are re-estimated at M0 from
measured velocity on delivered decision journeys and gate closures (§56.3), not from KA-row counts alone.

| WP | Title | Sections | Crates / modules | Milestones | Beads | Staff-wk |
|---|---|---|---|---|---|---|
| WP-01 | Spine: wire, core, ledger, runtime | §8–§13, §45 | `fwaste-wire`, `-core`, `-ledger`, `-runtime` | M0 | BD-008, BD-009, BD-010..018, BD-010a | 8 |
| WP-02 | Sealer, verifier, KA register | §13, §42.6, §50 | `fwaste-sealer`, `-verify` | M0 | BD-007, BD-020..029, BD-084a, BD-155 | 8 |
| WP-03 | Agent surface | §44 | `fwaste-cli`, `-mcp` (M2) | M0–M2 | BD-030..036, BD-035b | 4 + 2 |
| WP-04 | Mirror and ingest | §36, §48 | `fwaste-mirror`, `fwaste-ingest` | Week 1–M0 | BD-000..006, BD-006b | 5 |
| WP-05 | Twin cards TX/CA and F3 | §37, §39.4 | `fwaste-ingest::compile` | M0–M1 | BD-040..047, BD-045b, BD-140a | 3 + 3 |
| WP-06 | Stream and custody | §14 | `fwaste-stream` | M1 | BD-060..064 | 4 |
| WP-07 | Collection: accounts to labour | §15–§19 | `fwaste-collect` | M1 | BD-070..077, BD-095 | 8 |
| WP-08 | Disposal: cells to obligations | §24–§29 | `fwaste-disposal` | M1–M2 | BD-080..088, BD-082b, BD-083b, BD-085b, BD-086b, BD-087b, BD-087c, BD-112b | 9 + 1 |
| WP-09 | Transfer, MRF, scrap, organics | §20–§23 | `fwaste-disposal::{transfer,mrf,scrap}` → `fwaste-recover` | M1–M2 | BD-090..094 | 3 + 3 |
| WP-10 | Gym | §42 | `fwaste-gym` | M1–M2 | BD-019, BD-099..114, BD-099b, BD-102b, BD-103b, BD-109b, BD-111b, BD-119, BD-119b, BD-149 | 17 + 5 |
| WP-11 | Agency and decisions | §35, §43 | `fwaste-core::authz` → `fwaste-authz`, `fwaste-decide` | M1–M2 | BD-115..118, BD-115b, BD-116b | 5 + 2 |
| WP-12 | Markets, wall, municipal | §30, §31, §39 | `fwaste-gym::market` → `fwaste-market` | M1–M2 | BD-120..128, BD-127b | 3 + 5 |
| WP-13 | FrankenSim and `wastedb` | §47 | `fwaste-stream::wastedb`; oracle closure | M0–M2 | BD-050..055 | 2 + 1 + 2 |
| WP-14 | Field connectors and Shadow | §32 | `fwaste-ingest::field` → `fwaste-field` | M1–M3 | BD-135, BD-137, BD-138 | 2 + 3 |
| WP-15 | National twin, Canada, remote | §36–§41 | `fwaste-twin`, `-geo`, `-remote` | M1–M3 (BD-146 at M1) | BD-040b, BD-140..148 | 2 + 5 + 2 |
| WP-16 | Capital and cockpit | §34, §44.3 | `fwaste-capital`, `fwaste-tui` | M3 | BD-160..162 | 6 |
| WP-17 | Accounting fold and FA bridge | §33, §49 | `fwaste-disposal`/`-gym` fold → `fwaste-fa-bridge`, `-acctpack` | M1–M4 | BD-150..153, BD-150b, BD-150c, BD-151b | 2 + 1 + 6 |
| WP-18 | Operator-data feasibility: consent, consented sample, `JoinReport`, data contract (review R06) | §32 | owner work + `fwaste-ingest::field` | Week 1–M1 | BD-136a, BD-136 | 1 + 1 |
| WP-19 | Part IX first slices (X01–X12, E37–E39, P25–P31, A24) | §58–§60 | per slice | M2–M4 | BD-170..188 | 6 + 8 + 4 |

"a + b (+ c)" means staff-weeks in successive milestones, as allocated in §56.1a.

### 56.1a Resource-loaded schedule (rewritten in v1.2 after review R04)

Rev 1.1 listed WP rows summing to 113 staff-weeks (107 before WP-10 was re-estimated) against milestone subtotals
summing to 129 (23 + 51 + 35 + 14 + 6). The difference was unallocated. Here every WP week is allocated once, the
v1.2 additions are explicit, and integration and review reserve is its own row.

| WP | M0 | M1–M1.5 | M2 | M3 | M4 | Total | v1.2 change |
|---|---|---|---|---|---|---|---|
| WP-01 | 8 | – | – | – | – | 8 | +2: crash protocol, census, decimal wire, qualification matrix, unsafe policy |
| WP-02 | 6 | 2 | – | – | – | 8 | +4: `fwaste-gaterun`, registry compiler, review bundle, conformance pack |
| WP-03 | 4 | – | 2 | – | – | 6 | – |
| WP-04 | 5 | – | – | – | – | 5 | +1: fetch status, semantic sentinels, restore drill |
| WP-05 | 3 | 3 | – | – | – | 6 | – |
| WP-06 | – | 4 | – | – | – | 4 | – |
| WP-07 | – | 8 | – | – | – | 8 | – |
| WP-08 | – | 9 | 1 | – | – | 10 | +2: `ShadowPriceVector`, liability quantities, incident path |
| WP-09 | – | 3 | 3 | – | – | 6 | – |
| WP-10 | – | 17 | 5 | – | – | 22 | +4: `ObjectiveConvention`, oracle family, fresh blocks, information budget |
| WP-11 | – | 5 | 2 | – | – | 7 | +2: decision criteria, net EVSI, state sufficiency, recovery admission |
| WP-12 | – | 3 | 5 | – | – | 8 | +1: posted schedules, municipal objective classes |
| WP-13 | 2 | 1 | 2 | – | – | 5 | +1: `WasteMaterialBundle`, composition closure |
| WP-14 | – | 2 | 3 | – | – | 5 | – (the feasibility study moved to WP-18) |
| WP-15 | – | 2 | 5 | 2 | – | 9 | +1: identity relations, release-level rights |
| WP-16 | – | – | – | 6 | – | 6 | – |
| WP-17 | – | 2 | 1 | – | 6 | 9 | +1: Topic 818 and GASB packs, accounting change classes |
| WP-18 | 1 | 1 | – | – | – | 2 | new (review R06) |
| WP-19 | – | – | 6 | 8 | 4 | 18 | new (Part IX first slices) |
| **Allocated** | **29** | **62** | **35** | **16** | **10** | **152** | 113 in rev 1.1 + 39 |
| Integration and review reserve (≈ 15%) | 4 | 9 | 5 | 2 | 2 | 22 | Previously implicit |
| **Total** | **33** | **71** | **40** | **18** | **12** | **174** | |

**Staffing implication (TARGET, not proof of feasibility).**
- Week 1 to M0 is 12 calendar weeks: 33 ÷ 12 ≈ 2.75 effective lanes.
- M0 to M1.5 is 26 calendar weeks: 71 ÷ 26 ≈ 2.7 lanes. M2 work may start at M1, so M0 to M2 (39 weeks) carries
  111 ÷ 39 ≈ 2.85 lanes.
- M2 to M4 is 52 weeks: 30 ÷ 52 ≈ 0.6 lanes.
- The plan therefore needs about three effective implementation lanes through M2, before allowing for blocking
  dependencies, and about one after. RISK-17 tracks it. If only two lanes exist, M1 and M2 slip in proportion,
  or scope narrows by K.5 rows through §0.5; neither happens silently.

The generated estimates divide each package total across its original tasks. A task can be funded
before its gate falls due. Summing those estimates by due date does not reproduce these columns.
Use the table for staffing, charge the §57.21 rows only to the reserve, and reconcile actual dated
effort at the §56.3 review. Distinguish waiting on authorization or an independent runner from time
spent implementing. Do not infer a finish date from the tracker alone.

### 56.2 Critical paths

1. **Data path.** BD-000 (week 1) → BD-001 → BD-002 → BD-040 → BD-041 → BD-042 → BD-043 → BD-120 → BD-047
   meets BD-227 → BD-228 and the dated BD-140a holdout at BD-047. GATE-TWIN-01 is a cap evaluated at
   M1. Record failure and its applicable fallback. Any slip in BD-000 costs data that cannot be recovered.
2. **Decision path.** BD-012 → BD-060 → BD-080 → BD-081 → BD-083 → BD-084 (GATE-DECIDE-01). This is the E124
   card: the first decision an agent can make that is worth money. Its closed-form arm ships at M0
   (BD-013 → BD-027 → BD-084a), so that decision does not wait for λ.
3. **Gym path.** BD-015 → BD-020 → BD-100 → BD-101 → BD-102 → BD-103 → BD-105 (GATE-GYM-03). Without it no policy
   can be promoted.
4. **Surface path.** BD-030 → BD-032 → BD-035 (GATE-AGENT-01 dry run). This is F5, the test that the whole system
   is agent-legible.
5. **Objective path (v1.2).** BD-012 → BD-119 → BD-103 → BD-106 (GATE-GYM-MARK-01). The exact-oracle family comes
   before any continuation evaluator is trusted, following the review's revision order: one coupled decision
   with an exact oracle first.
6. **Operator-data path (v1.2).** BD-136a (week 1; consent request by 2027-01-15) → BD-136 (`JoinReport` and data
   contract by M1). It runs in parallel and depends on no simulator work (review R06).

### 56.3 Swarm and token budget (lesson E027)

The user constraint stands for implementation as for planning: no swarms of dozens of agents.
- **Per WP:** at most 2 concurrent implementation agents and 1 reviewer.
- **Per milestone:** one fresh-eyes review by a different model family, run on the milestone diff and gate records.
  It is not run on the whole tree.
- **Planning-space reviews** (beads polish rounds) are capped at 4 per milestone. Stop when a round produces only
  marginal changes.
- **Primary progress indicators (amended after review R11).** The milestone record leads with:
  - complete decision journeys delivered end to end (J1–J5 and the Part IX journeys), each with its `GateRecord`s;
  - reduction in decision error on independent fixtures (regret against the exact-oracle family and KA sets);
  - coverage of important operator decisions (the four GATE-WEDGE-01 reference decisions first);
  - unresolved high-consequence assumptions, with the decisions they control;
  - prospective evidence of usefulness (registered forecasts, operator holdouts).
  Fixtures are weighted by complexity and independence (a distinct mechanism or boundary), never by row count:
  splitting one arithmetic example into ten rows earns nothing; a demonstrated route-airspace interaction does.
- **Effort tracking (secondary).** Each WP records agent-hours and tokens beside the closures it planned (gates,
  KA rows and beads). The milestone record reports actual against planned closures per million tokens, per WP.
  - A WP below half its *own* planned rate is paused for diagnosis before more agents are added. Rev 1 compared
    KA rows across WPs, which would have paused the KA-sparse WP-03 and WP-04.
  - The first response to a stalled WP is a narrower bead, never a bigger swarm.
- **Closures** follow ADR-VER-05. A closure without a record is reopened (GATE-VERIFY-02).
- **Runner.** Build, test, gate and release jobs run on dsr (Doodlestein Self-Releaser) through `fwaste-gaterun`.
  GitHub Actions is not used (ADR-SUB-07).

## 57. Bead table

### 57.1 Conventions

- Columns: `| Bead | Title | Depends on | Done when |`.
- "Done when" specifies the checks for closure. Include the registered command for a dated, signed record
  where ADR-VER-05 calls for one. Keep the bootstrap exception and its rerun obligation explicit.
- The table is a DAG. The planned `xtask check-beads` must verify acyclicity and that every bead has a
  consumer or a gate. The current generation and graph checks are listed in the README.
- Conversion to `br` copies each row with its section text, so a bead stands alone without this document. That
  conversion is the first post-plan step (§0.4).
- Idea-wizard items IW-01..15 appear as beads tagged `(IW-nn)`. Beads added in v1.2 from the external deep review
  are tagged `(v1.2 <review id>)`.
- The current compiler reads this table from the plan. Generating it from `registries/beads.toml` is
  planned under §60.3.

### 57.2 Week 1 and M0

| Bead | Title | Depends on | Done when |
|---|---|---|---|
| BD-000 | Day-1 `wget --warc` of the enumerated list (HH/TT tables with row counts, LMOP + history, EIP RY2024, EFOM, RIMOM, SWIS, ECHO); SHA-256 manifest anchored externally (signed tag or RFC 3161) | — | GATE-DATA-01: manifest complete, timestamps ≤ 2026-12-31 |
| BD-001 | Mirror binary: CAS snapshot writer (URL, headers, SHA-256, tier, parser, `valid_from`/`known_from`) | BD-000 | BD-000 WARCs import into the CAS; one source re-reads byte-identically (§57.7) |
| BD-002 | Federal at-risk mirror run: GHGRP HH/TT 2010–2023, `pub_dim_facility`, LMOP + history, ECHO, SWIS weekly | BD-001 | Mirror run lands in the CAS and repeats weekly; the BD-000 manifest remains the GATE-DATA-01 record |
| BD-003 | `DatasetRights` per release and use + rights lint over every store (v1.2 A17) | BD-001 | REF-250 and REF-252 refusal tests pass; GATE-TWIN-09 rights (M0 arm) |
| BD-004 | Endpoint and semantic sentinels; typed fetch status; quarantine (IW-15; v1.2 A18) | BD-001 | Planted schema drift quarantined with REF-254; a transport failure is never read as absence (REF-256) |
| BD-005 | Dialect rules with fixtures (SWIS UTF-16LE, NPRI cp1252, BC longitude, GA placeholders, closure years, IN truncation, GHGRP duplicate rows) | BD-001 | GATE-DATA-03 |
| BD-006 | Restore drill and payload expiry (v1.2 R10/A15) | BD-001, BD-004 | GATE-DATA-05 (M0) |
| BD-006b | Semantic drift fixtures (v1.2 A18; split from BD-006 in bead review) | BD-001, BD-004 | GATE-DATA-04 (M1) |
| BD-007 | Review bundle: claim ledger, hashes, acquisition instructions, parser versions, join records, commands, expected outputs, correction history (v1.2 R01) | BD-024, BD-043 | GATE-REPRO-01 (M1) |
| BD-008 | Registry compiler: `registries/*.toml`, generated tables, `fwaste-verify plan check` (v1.2 R03) | BD-010, BD-021 | GATE-REG-01 including coverage of closure evidence (§57.8) |
| BD-009 | Dependency qualification matrix in `franken-stack.lock`; `forbid(unsafe_code)` and native-boundary inventory; dsr job registration (v1.2 A21/A23) | BD-010, BD-017 | GATE-SUB-QUAL-01, GATE-SUB-SAFE-01 |
| BD-010 | `xtask` allowlists by milestone (crates, verbs, dependencies) | — | GATE-SCOPE-01 check runs on the dsr-registered runner |
| BD-010a | Project `AGENTS.md` and `README.md` for implementation agents: build, fmt, clippy and test commands; `br`/`bv` workflow; e2e log schema; process-signal rule (added in bead polishing) | BD-010 | `xtask check-agents-md`: every command the files name runs green on a clean checkout with its stated prerequisites and expected exit (§57.71) |
| BD-011 | `fwaste-wire`: `FMT-ENV-1` envelope; decimal-string exact values; `NoClaimFlags` with a hand-written `false` serializer (v1.2 A02/A03) | BD-010 | Compile-fail test for setting a flag true; golden `false` literals; `true`/`null` rejected |
| BD-012 | `fwaste-core`: ids, `Qty` bases, `CustodyMass` µg with input-resolution quanta, `WasteTime`, `Money(i128)`, `PvMoney`, `ObjectiveConvention` (v1.2 A01/E01) | BD-011 | GATE-CORE-01 |
| BD-013 | Claim model: evidence classes, orthogonal knowledge status, set semantics and fusion rules, observation lineage, verification level (v1.2 A04–A06, R01) | BD-012 | GATE-CLAIM-01 |
| BD-014 | Refusal registry, exit codes, wording guards 490–497 | BD-012, BD-030 | GATE-CORE-02, GATE-CORE-03 including executable recovery (§57.9) |
| BD-015 | `fwaste-ledger`: CAS, journal, occurrence and payload identity, crash protocol, census, semantic manifests, retention (v1.2 A09–A13, A15) | BD-012 | GATE-LEDGER-01 |
| BD-016 | Forecast registry (register before resolve) + time witness | BD-015 | Planted late registration refused; OPEN-FCST-1 default in force. Both readers use the same eligible pairs at the same cut (§57.69) |
| BD-017 | `fwaste-runtime`: sole asupersync owner; subprocess supervision; `xtask check-stack-use` | BD-015 | GATE-SUB-ADMIT-01, GATE-SUB-STABLE-01 |
| BD-018 | Bitemporal as-known-at reads across stores | BD-015, BD-001 | GATE-DATA-02 harness passes on the M0 fixture |
| BD-020 | `fwaste-sealer`: own package, binary and OS user; seeds, truth, mark tables | BD-015 | GATE-SEAL-01 |
| BD-021 | `fwaste-verify` (std-only, offline): receipts, proofs, runner attestations, `GateRecord` checks (v1.2 A14) | BD-015 | GATE-VERIFY-01 (verifier arm) |
| BD-028 | `fwaste-gaterun`: registered commands only, clean checkouts, authenticated `GateRecord`s, KA runner, e2e and monitors; registered in dsr (v1.2 A14) | BD-021, BD-010 | GATE-VERIFY-01 (runner arm) including checkout and input binding (§57.10) |
| BD-029 | Conformance packs: units, claims, bitemporal, completeness, authority, admission, idempotence, uncertainty loss (v1.2 A25) | BD-012, BD-015, BD-018, BD-028 | GATE-CONF-01 (M1.5) |
| BD-022 | Bead-closure audit; `PassSelfVerified` handling | BD-021, BD-014 | GATE-VERIFY-02 including complete sets of records and fallback decisions (§57.11) |
| BD-023 | e2e harness and log schema (`tests/e2e/`) | BD-028, BD-030 | GATE-VERIFY-03 including the real trace log (§57.16) |
| BD-024 | KA register (Appendix K) as executable fixtures with revisions | BD-028 | KA-01/02/03, 60–66, 76 and 92 run; REF-538 test (§57.12) |
| BD-025 | KA-to-module matrix + ticket-to-verifier trace | BD-024, BD-027 | GATE-SCOPE-02 including a complete assignment at M0 (§57.72) |
| BD-027 | Thin trace fixture: ticket → airspace debit → λ diagnostic → E124 card → receipt (replaced by M1 modules) | BD-012, BD-015, BD-021 | Trace replays and `fwaste-verify` re-checks its receipt and step log (§57.16) |
| BD-084a | E124 card in closed form (KA-60..62, rev 2 set), λ marked uncertified, profile as an input file | BD-013, BD-027, BD-030, BD-024, BD-238 | GATE-DECIDE-01 closed form (M0 arm) |
| BD-026 | Wedge chooser record: three architectures scored on four reference decisions; superseded verdict recorded (v1.2 R05) | BD-025 | GATE-WEDGE-01 decision recorded at M0 + 6 wk (§57.71) |
| BD-030 | `registries/verbs.toml` → generated CLI, schemas, `robot-docs` | BD-011, BD-012 | GATE-SURF-01 schema and parse arms |
| BD-031 | Bare `fwaste` triage + `fwaste doctor` | BD-030, BD-024 | GATE-SURF-01 triage and refusal-KA arms (triage ≤ 1 s on the M0 fixture) and dispatch census (§57.13) |
| BD-032 | `robot-docs`: tour, nouns, units, refusals, study | BD-030 | Every noun in §44.4 documented with units and verbs |
| BD-033 | Authz: action classes, worlds, mandates | BD-030, BD-015 | GATE-AUTH-01 |
| BD-040 | Identity spine: Site/Unit/RegRecord/LegalEntity/Event/Node; grades A/B/C/U | BD-002, BD-003, BD-005, BD-012, BD-013 | GATE-TWIN-02 on the mirrored cohort (§57.14) |
| BD-040b | Identity relations, geometry claims and candidate-independent identity evidence (v1.2 A16) | BD-040, BD-003 | GATE-TWIN-09 (M1) |
| BD-041 | Cumulative W(t) = hist ∪ annual with duplicate quarantine | BD-040, BD-014 | GATE-TWIN-07; KA-63 and site residuals (§57.15) |
| BD-042 | QuantitySet compiler: members, intersections, contradictions, envelope staleness | BD-041 | KA-64/64b/64c/65 exact |
| BD-043 | TX (AS-187) and CA (SWIS, RDRS) adapters; MVC-0 cards | BD-042, BD-005, BD-018, BD-030, BD-046 | KA-92 and KA-76 reproduce and an agent can read both cards using site.search, site.show, owner.show and set.show (§57.17) |
| BD-046 | Owner alias table with dated edges | BD-040 | C024 share reproduced on CA A/B sites with traceable edges (§57.14) |
| BD-050 | `wastedb` W0 packs (composition, bulk densities, paper/OCC, ferrous, PPI links) + sidecar | BD-012 | W0 packs build digest-equal twice; 6/6 negatives; sidecar ≤ 40% |
| BD-051 | FrankenSim pin + `matdb-pack` parity on the verification runner | BD-050, BD-055 | GATE-MAT-01 (M1) incl. bundle mutations; GATE-FSIM-DRIFT-W first pass; OPEN-MAT-2 closed, or its fail-closed default (no parity claims) recorded |
| BD-052 | W1 packs: LFG authority sets, species, FOD | BD-050, BD-080 | GATE-LFG-01 |
| BD-055 | `WasteMaterialBundle` binding; W0 composition with Other 2.9% and no renormalization (v1.2 A22/P09) | BD-050, BD-061 | GATE-MAT-03 (M1); REF-513 test |
| BD-152 | UA-FA-WM-01..18 filed as one suite ask set | — | Filed with cross-references to FD-FA-nn and UA-FA-n (§57.71) |
| BD-136a | Operator-data feasibility (WP-18; owner work): consent request out by 2027-01-15; consented sample with real join multiplicities by 2027-04-11 (v1.2 R06) | — | GATE-FIELD-02 checkpoints 1 and 2 recorded (§57.19, §57.71) |

- **The CLI before the refusal gates (amended in implementation, 2026-12-01).** The generated CLI (BD-030) no
  longer waits for the refusal registry (BD-014) to close; it needs only the registry and its code table, which
  exist before that bead closes. Three of BD-014's closing arms need the generated CLI:
  - GATE-CORE-02's "every `cmd` action runs in a test";
  - GATE-CORE-02's "every registered verb has ≥ 1 refusal KA";
  - GATE-CORE-03's golden `false` literals through the CLI.

  The blocking graph now records BD-030 as a prerequisite of BD-014. BD-030 depends only on BD-011 and
  BD-012. Keep the reverse dependency out of the graph so the CLI can be built before testing recovery.

### 57.3 M1

| Bead | Title | Depends on | Done when |
|---|---|---|---|
| BD-044 | Contradiction work queue (IW-05) | BD-043 | GATE-TWIN-06 |
| BD-045 | Forecast tape: top-100 sets registered with an external timestamp | BD-043, BD-016, BD-140a | GATE-TWIN-03 registration (M1.5), timestamped before the first TX or MI release after M0 |
| BD-045b | Forecast tape: registered top-100 sets scored (split from BD-045 in bead review) | BD-045 | GATE-TWIN-03 scoring (M2), under its own record |
| BD-047 | F3 test: predeclared markets, holdout state, regional ranking | BD-043, BD-120, BD-140a, BD-228 | GATE-TWIN-01 |
| BD-060 | Parcels, custody movements, scale tickets, placements | BD-012, BD-015 | GATE-STREAM-01 on the M1 types including per-day and per-year checks (§57.20) |
| BD-061 | TransformationAccount: wet and carbon budgets | BD-060, BD-050, BD-024 | GATE-STREAM-03 |
| BD-062 | Truth composition vectors and DOC | BD-061 | GATE-STREAM-02 |
| BD-063 | Special-waste profiles and acceptance refusals | BD-060 | Acceptance refusals tested; `waste_acceptance_determination` stays false |
| BD-064 | Ticket-month quickstart (IW-04) | BD-060, BD-024 | GATE-STREAM-04 through the ticket reader (§57.20) |
| BD-070 | Accounts, service agreements, executable clauses (IW-08) | BD-060, BD-024 | KA-35; GATE-CUST-02 |
| BD-071 | Revenue-assurance funnel + lift ledger (IW-01) | BD-070, BD-024, BD-014 | GATE-CUST-01, GATE-CUST-03 |
| BD-072 | Containers and service design | BD-070 | KA-24 exact |
| BD-073 | Route-days: T0 screen, T1 schedule witness, insertion | BD-072, BD-024, BD-239 | GATE-ROUTE-01, GATE-ROUTE-02 including the independent dump boundary (§57.65) |
| BD-074 | Route kernel cost and boundary timing | BD-073 | GATE-ROUTE-03, GATE-ROUTE-04 |
| BD-075 | Fleet: reliability, common shock, replacement EAC | BD-073, BD-024 | GATE-FLEET-01, GATE-FLEET-02 |
| BD-076 | Labour: driver tokens, qualifications, HOS pack | BD-073, BD-024 | GATE-LABOR-01, GATE-LABOR-02 |
| BD-077 | Pricing against `B-LDC`/`B-CUR`; churn | BD-071, BD-123, BD-024 | GATE-PRICE-01 |
| BD-080 | Landfill, cells, working face, cover; bucket ledger | BD-060, BD-024 | GATE-CELL-01 |
| BD-081 | Airspace ledger: envelope, settlement accounts, typed AUF | BD-080 | GATE-AIR-03 |
| BD-082 | AUF filter (TS-4) | BD-081, BD-024 | GATE-AIR-01 |
| BD-083 | `ShadowPriceVector` with rational dual certificate, one-sided sensitivities, HiGHS oracle (v1.2 E09/E10) | BD-081, BD-024 | GATE-AIR-05 (rev 2 KAs), GATE-AIR-06 |
| BD-083b | Marginal, finite-change and continuation values; piecewise capacity value; AUF representations (v1.2 E04/P05) | BD-083, BD-082, BD-014 | GATE-AIR-07 |
| BD-084 | E124 DecisionCard and `fwaste quote special` (IW-09) | BD-083, BD-083b, BD-033, BD-063, BD-030, BD-084a, BD-024, BD-071 | GATE-DECIDE-01 λ-certified (M1 arm), checked against the actual finite change |
| BD-085 | LFG: FOD bands, collection claims, RNG attributes, VOI with delay | BD-052, BD-080, BD-041, BD-024 | GATE-LFG-02, GATE-LFG-03 |
| BD-086 | Leachate water balance | BD-080, BD-024 | GATE-LEACH-01 |
| BD-087 | Closure, post-closure, `LiabilityTail` | BD-081, BD-024 | GATE-CLOSE-01 including KA-12 and KA-13 at M1 for the leachate effect of capping |
| BD-088 | Obligations calendar and incident processes | BD-080 | GATE-OBL-01 |
| BD-090 | Transfer stations: trailer loads, fluid queue vs DES | BD-073, BD-080, BD-024 | GATE-XFER-01, GATE-XFER-02 |
| BD-091 | MRF slate, bottleneck, mass balance | BD-061, BD-024 | GATE-MRF-01 |
| BD-099 | `verbplan-v1` interpreter (ADR-GYM-18) | BD-030, BD-100 | BL-1a, BL-2, BL-7 and PX-WST-30 replay bitwise on 2 worlds; REF-601 test |
| BD-100 | Event kernel, seven clocks, `KernelCtl` | BD-015, BD-020 | Bitwise replay of a seeded kernel run |
| BD-101 | Analog-Vertical-01 world | BD-100, BD-064, BD-073, BD-081 | B-CUR runs one Commercial season; route-day ↔ airspace residual 0 µg; bitwise replay |
| BD-102 | Seasons, state-conditioned bridges with economic error bounds, full-event oracle (v1.2 E14) | BD-101 | Seasons and bridges replay bitwise; the full-event oracle runs on the 2-yr Cell and 13-wk Dispatch fixtures |
| BD-102b | Absorbing endpoints by level; post-landfill continuation (v1.2 E15) | BD-102, BD-087 | GATE-GYM-07 (M1.5) |
| BD-119 | Exact-oracle family OR-WST-01..05 (v1.2 E08) | BD-100, BD-020 | OR-WST-01..05 exact (M1) including the opening and horizon cuts (§57.70) |
| BD-119b | Exact oracles OR-WST-06..08 (v1.2 E08; split from BD-119 in bead review) | BD-119 | OR-WST-06..08 exact (M1.5) including immediate payments (§57.70) |
| BD-103 | Score under `ObjectiveConvention`; joint continuation; value-error certification (v1.2 E01–E05) | BD-102, BD-087, BD-099, BD-104, BD-119 | GATE-GYM-04 on OR-WST-01..05 (M1); GATE-GYM-STOCK-01 including the charter boundary (§57.70) |
| BD-103b | Arrival-tape coupling and bridge validation against the full-event oracle (split from BD-103 in bead review) | BD-103, BD-111, BD-119b | GATE-GYM-04 on OR-WST-06..08 (M1.5); GATE-GYM-05; GATE-GYM-06 including timed recourse (§57.70) |
| BD-104 | Baseline slate BL-1a..BL-7 with positive-baseline fixtures (v1.2 E06) | BD-101, BD-099 | Refuse-all, accept-all and funded closure each correctly best on one fixture; renaming invariant |
| BD-105 | Planted exploits PX-WST-01..40 and 46..50 with positive controls | BD-103, BD-070, BD-071, BD-075, BD-076, BD-085, BD-091, BD-122 | GATE-GYM-03 |
| BD-106 | Power from paired-difference variance; fresh blocks or reusable holdout; non-resettable α (v1.2 E33) | BD-103, BD-104 | GATE-GYM-POWER-01, GATE-GYM-MARK-01 |
| BD-107 | Season budgets from measured kernel cost | BD-102, BD-074, BD-103 | GATE-GYM-HORIZON-01 |
| BD-108 | Leakage control: threat model, per-world information budget, release coarsening (v1.2 E35) | BD-020, BD-103 | GATE-SEAL-02 |
| BD-109 | Flight school levels 1–6 (IW-03) | BD-104, BD-032, BD-075, BD-084, BD-090 | The reference policy passes each level and BL-6 fails it, with KA anchors |
| BD-110 | Policy diff (IW-07) | BD-103 | INV-GYM-3: decomposition sums exactly |
| BD-111 | Misspecification families sealed; attribute tapes stubbed (IW-11) | BD-101 | Families sealed; GATE-GYM-05 uses them |
| BD-113 | Journey J1 end to end | BD-034, BD-071, BD-074, BD-075, BD-076, BD-077, BD-083, BD-090, BD-091, BD-103, BD-106, BD-110, BD-117, BD-124, BD-149 | `tests/e2e/j1` passes; the KILL-WEDGE-SPLIT monitor reads 0 µg (§57.18) |
| BD-155 | Kill capability map: planted triggers, dependency-graph withdrawal, positive tasks (v1.2 R09) | BD-013, BD-113, BD-047, BD-026, BD-084, BD-118 | GATE-KILL-01 (M1.5) |
| BD-114 | M1 KA-matrix run | BD-024, BD-025, BD-031, BD-062, BD-085, BD-113, BD-150 | GATE-SCOPE-03 including every active K.5 assignment (§57.72) |
| BD-019 | Forecaster frozen before the world draw; ≥ 20 world-quarters | BD-016, BD-101 | GATE-FCST-01 (M1.5) |
| BD-140a | Holdout-state adapter (MI or NC) with a dialect fixture | BD-043, BD-005 | Card bench reproduces the state's own capacity table |
| BD-115 | Joint admission at the company cell | BD-033, BD-100 | GATE-AUTH-02 |
| BD-115b | Recovery-state admission and emergency action sets (v1.2 R08) | BD-115, BD-088, BD-149, BD-103 | GATE-AUTH-03 (M1.5) |
| BD-116 | DecisionCards, PlanOfRecord, Charter, desks | BD-115, BD-084 | GATE-DECIDE-02; editing a PlanOfRecord in place is refused; REF-301 for out-of-mandate desk actions |
| BD-116b | `DecisionCriterion`, `Recommendation`, net EVSI, state-sufficiency contracts (v1.2 E12/E13/R02/R07) | BD-116, BD-103 | GATE-DECIDE-03, GATE-DECIDE-04 (M1.5) |
| BD-117 | Quarantine and portable receipt bundles (IW-10) | BD-021, BD-103 | A bundle re-verifies offline |
| BD-118 | Covenant stress clock with cures (IW-14) | BD-116, BD-150, BD-024 | GATE-ACCT-02 |
| BD-120 | Origin cells, feasible paths, catchment dominance sets (pilot) | BD-043, BD-024 | GATE-MKT-01, M1 arm (KA-49) |
| BD-121 | Catchment scarcity report (IW-12) | BD-120 | `fwaste twin market` runs on TX/CA with intervals |
| BD-122 | Wall controls W1–W10 | BD-033 | GATE-WALL-01 |
| BD-123 | Baselines `B-LDC`/`B-CUR` and conditional limit prices | BD-120, BD-024 | GATE-MKT-04 and the KA-53 index path in the M1 market module |
| BD-124 | Internal transfer price invariance | BD-123 | GATE-MKT-03 |
| BD-135 | Read-only connectors: export drops; call-graph lint | BD-033 | GATE-FIELD-01 |
| BD-136 | `JoinReport` and decision-specific data contract from the consented sample (v1.2 R06) | BD-136a, BD-135, BD-064 | GATE-FIELD-02 M1 checkpoint; with no consented sample by M1, closes on the recorded KILL-WEDGE-DATA disposition (§57.19) |
| BD-146 | Analog-world generator (IW-13) | BD-043, BD-101 | GATE-TWIN-08 |
| BD-149 | World latents, nonanticipative `DecisionRule`, keyed `StreamKey` RNG, `ScenarioField` (v1.2 E11/E34/P30) | BD-100, BD-111 | GATE-WORLD-01 (M1) |
| BD-150 | Local accounting fold, covenant definitions, workpapers | BD-103, BD-124 | Fold CPU < 10% of gym; KAT-W1 and KAT-W3 exact locally, KA-57 covenant contrast at M1 |
| BD-034 | `fwaste ask` templates (first six; `rate-case` stubbed until the M2 municipal verbs) | BD-030, BD-116 | Each template prints its verb plan; OPEN-SURF-1 default |
| BD-035 | GATE-AGENT-01 harness: fresh agent on a pinned model, 40 FL-1 variants, stored transcripts | BD-032, BD-109, BD-034, BD-103, BD-106, BD-071, BD-077, BD-024 | GATE-AGENT-01 dry run, scored from stored transcripts by `fwaste-verify` |

### 57.4 M2

| Bead | Title | Depends on | Done when |
|---|---|---|---|
| BD-036 | MCP projection | BD-030 | GATE-MCP-01 |
| BD-035b | GATE-AGENT-01 exit run on levels 1–12 | BD-035, BD-109b, BD-024 | GATE-AGENT-01 (exit), re-scored from stored transcripts |
| BD-053 | `waste-v1/` upstream submission | BD-051 | GATE-MAT-02 |
| BD-054 | W2–W4 packs (organics, plastics, non-ferrous, glass, C&D, cover, geosynthetics, leachate) | BD-052 | Parity green per phase |
| BD-092 | MRF partitions with a binding baler | BD-091 | GATE-MRF-02 |
| BD-093 | Scrap lots with two-scale residuals | BD-091 | GATE-SCRAP-01 |
| BD-095 | Container right-sizing (KA-38) | BD-072, BD-024 | GATE-CONT-01 |
| BD-094 | Organics diversion | BD-062 | GATE-ORG-01 |
| BD-109b | Flight school levels 7–12 | BD-109, BD-127 | The reference policy passes each level and BL-6 fails it, with KA anchors |
| BD-111b | Attribute-policy tapes: D3 RIN, CWC, 45Z, LCFS (IW-11) | BD-111 | Tapes sealed and shared across paired seeds |
| BD-099b | `wasm-v1` policy interpreter: sandboxed, no host imports (ADR-GYM-18; added in bead review) | BD-099 | A frozen `wasm-v1` artifact replays bitwise on 2 worlds; an artifact requesting a host import is refused with REF-601 (M2) |
| BD-112 | Incident drills PX-WST-41..45 (IW-06) | BD-088, BD-105 | GATE-OBL-02 |
| BD-112b | Honest incident path (ADR-OBL-06) | BD-112, BD-115b | GATE-OBL-03 |
| BD-125 | T-1 test on OH/NC | BD-121, BD-024 | GATE-MKT-01, M2 arm |
| BD-126 | Wall correlation tests | BD-122, BD-105 | GATE-WALL-02, GATE-WALL-03 |
| BD-127 | Municipal bids and rate cases | BD-070, BD-087, BD-024 | GATE-MUNI-01, GATE-MUNI-02 |
| BD-127b | Municipal objective classes; pay-as-you-throw response (v1.2 E20/E21) | BD-127 | GATE-MUNI-03 |
| BD-128 | Posted schedules and quotes on equivalent services; wall read detection (v1.2 E17/E18) | BD-123, BD-122 | GATE-MKT-05 |
| BD-137 | Tenant compartments and overlay | BD-135, BD-043 | GATE-FIELD-03 |
| BD-138 | Shadow evaluation designs and drift monitors | BD-136 | Contrast labels enforced (ADJ-26); GATE-FIELD-04 |
| BD-140 | MVC-1 state adapters (MI, OH, IL, NC, GA, VA, MD, WI, IN, NY, FL, MA, WA) | BD-043, BD-140a | Each adapter has a dialect fixture and a card bench; the holdout state reuses BD-140a's adapter and dialect fixture |
| BD-141 | Envelope-event watcher (IW-02) | BD-043 | GATE-TWIN-05 |
| BD-142 | False-merge and missed-merge sampling | BD-140 | GATE-TWIN-04 |
| BD-143 | National catchments; correlated regional life | BD-121, BD-140 | REF-910 test; KA-87 |
| BD-144 | Canada: catalogue and gas | BD-140 | GATE-CAN-01, GATE-CAN-02 |
| BD-145 | Remote members: DEM epochs, EMIT V002 plumes | BD-140 | GATE-REMOTE-01 |
| BD-082b | TS-5 filter on ≥ 2 sites × ≥ 8 epochs | BD-082, BD-145 | GATE-AIR-02 |
| BD-087b | Exit-before-liability scoring | BD-087, BD-105 | GATE-CLOSE-02 |
| BD-085b | Gas observation operators, process network, standard conditions (v1.2 P04/P19/P20) | BD-085 | GATE-LFG-04 |
| BD-086b | Transient water stocks; storm clustering; outlet outages (v1.2 P21) | BD-086, BD-149 | GATE-LEACH-02 |
| BD-087c | Four liability quantities; assurance and collateral; state-dependent tail (v1.2 P22/P23/E26/E28) | BD-087, BD-150b, BD-024 | GATE-CLOSE-03 |
| BD-148 | Layered time-dependent routing with vehicle legality and exact finite-network oracles (v1.2 A19) | BD-001, BD-003, BD-012 | GATE-GEO-01 |
| BD-150b | Fold in both bases (US GAAP and IFRS) | BD-150, BD-024 | GATE-ACCT-01 |
| BD-150c | Accounting change classes; covenant evaluation at contractual events (v1.2 E27/E32) | BD-150 | GATE-ACCT-03 |
| BD-151b | Effective-dated accounting packs: ASU 2026-02 (Topic 818), GASB 18 (v1.2 E25/E26) | BD-150b | GATE-FA-03 |
| BD-147 | SEC and DOJ events; `LegalMarketDefinition` | BD-046, BD-140 | Decree events dated; REF-402 test |
| BD-151 | FA Worker protocol against a stub binary | BD-017 | GATE-FA-02 |

### 57.5 M3 and M4

| Bead | Title | Depends on | Done when |
|---|---|---|---|
| BD-160 | Capital programs, M&A, remedies | BD-143, BD-116, BD-024 | GATE-CAP-01, GATE-CAP-02 |
| BD-161 | Read-only TUI cockpit | BD-030, BD-031, BD-084, BD-071, BD-121, BD-103 | Every view renders an existing envelope; no effect verbs |
| BD-162 | Hazardous-scope review | BD-160 | GATE-SCOPE-HAZ-01 decision recorded (§57.71) |
| BD-153 | `fwaste-acctpack` and the FA bridge at a pin | BD-151, BD-150, BD-150b, BD-150c, BD-151b, BD-152 | GATE-FA-01 |

### 57.6 Part IX first slices (v1.2)

| Bead | Title | Depends on | Done when |
|---|---|---|---|
| BD-170 | X12 decision frontier on the E124 card | BD-084, BD-116b, BD-024 | GATE-FRONTIER-01 (M2) |
| BD-171 | X01 intervention workbench | BD-110, BD-116b, BD-113 | GATE-BUNDLE-01 (M2) |
| BD-172 | X03 measurement planner | BD-116b, BD-044, BD-236 | GATE-MEASURE-01 (M2) |
| BD-173 | X10 benchmark compiler | BD-149, BD-106 | GATE-BENCH-01 (M2) |
| BD-174 | A24 `ImpactOfEvidence` | BD-018, BD-042, BD-116b, BD-040b, BD-234 | GATE-IMPACT-01 (M2) |
| BD-175 | X02 reverse stress testing | BD-149, BD-118, BD-090 | GATE-STRESS-01 (M3) |
| BD-176 | X04 regional resilience and shortage certificates | BD-143, BD-148, BD-149 | GATE-RESIL-01 (M3) |
| BD-177 | X07 joint gas, water, settlement and cover control | BD-085b, BD-086b, BD-087c | GATE-COUPLE-01 (M3) |
| BD-178 | X08 public-service design | BD-127b | GATE-PUBLIC-01 (M3) |
| BD-179 | X09 learning program and P29 controlled experiments | BD-138, BD-172, BD-219 | GATE-LEARN-01, GATE-EXPT-01 (M3) |
| BD-180 | X11 capital and assurance co-design; E37 capital-and-contract laboratory | BD-160, BD-087c, BD-171 | GATE-ASSURE-01, GATE-LAB-01 (M3) |
| BD-181 | E38 flight-school levels 13–15 | BD-109b, BD-171, BD-172 | GATE-CURRIC-01 (M3) |
| BD-182 | P25 organics and C&D process networks | BD-094, BD-054 | GATE-ORG-02 (M3) |
| BD-183 | P26 battery and fire controls | BD-091, BD-112b | GATE-FIRE-01 (M3) |
| BD-184 | P31 capacity-rights portfolio | BD-176 | GATE-RIGHTS-01 (M3) |
| BD-185 | X05 material passports and beneficial use | BD-182, BD-093, BD-055 | GATE-PASSPORT-01 (M4) |
| BD-186 | X06 constituent and liability propagation | BD-185 | GATE-CONTAM-01 (M4) |
| BD-187 | P28 whole-enterprise transformation network | BD-182, BD-185, BD-171 | GATE-NET-01 (M4) |
| BD-188 | E39 circular-materials and public-value frontier | BD-178, BD-187, BD-170 | GATE-PVF-01 (M4) |

### 57.7 Prove the archive import

BD-001 supplies BD-002 with a reproducible source. On a machine authorized to hold the capture, run the mirror
against the anchored BD-000 inventory offline. Reconcile every response with its source, release, status,
rights tier, parser, digest and two times. Keep restricted evidence isolated. Reopen the store and compare an
admitted payload byte for byte. Repeat the import and require identical identities and no double counting.
Plant truncation, a missing response and a changed digest separately. Require explicit failures with the source
and recovery action, never zero rows. Log inventories, counts and digests under ADR-VER-04 without raw data.
The small WARC used by the unit tests cannot stand in for this run.

For the BD-000 bootstrap rerun, compare `tools/week1_capture/inventory.toml` at capture with the
pinned copy under `evidence/bootstrap/BD-000/`. Run `bash tests/e2e/gate-data-01/bd-000.sh
week1-20261201` on the retained bytes. Verify the complete inventory, both timestamp receipts and
the recomputed report. Use no capture or finalization command in a replay.

### 57.8 Compile the evidence each task needs

BD-008 supplies BD-022 and BD-028 with the same machine-readable requirements. Compile each task and milestone
into its required checks from the registry, including gate arms, full KA ids and active revisions, signed owner
records, registered command ids and any authorized alternatives. Expand ranges and lettered rows explicitly.
Keep conjunctions distinct from alternatives. A check on a command with no named gate must have a registered
route to a record. A bootstrap exception expires under ADR-VER-05. Never infer scope from the first line of prose.
Check all §57 rows in both directions. Plant a missing command, unknown revision, ambiguous arm and an impossible
deadline (including a closure forbidden by the scope allowlist). Require a named diagnostic for each. Compile
twice and diff the result, then run the real plan checker on a clean checkout with ADR-VER-04 logs. The compiler
can be developed against the requirements before the runner and auditor are ready to issue final evidence.
BD-022 must be able to use this definition before BD-008 closes. Reject a cycle that would require the
compiler's own final audit as an input to generating the definition.

For each required check retain the task id, gate and arm where applicable, command kind, complete
ordered step list, input identities, allowed results and evidence consumer. Validate the relation in
both directions. No command may count for a different task solely because it shares a gate. Name
the registered route even for a task with no gate in its title or closing sentence. Include the
filing, receipt, documentation and test-only tasks. Count and publish unmatched requirements.
Recompile after adding a task with no command, removing the last step of a scenario and changing a
gate arm without changing its name. Each mutation must fail. Require the three definitions of the
score to agree on both endpoints. Plant a lost opening payment that would leave every annual test green.

Check each cited §57 scenario in full in every consuming description. A successful search for a few
words in any other task is insufficient. For the record-only tasks in §57.71, require the actual
dated signed record and the authorized check. Exercise the provisional and final routes separately.
Reject an unsigned owner record even if its hash manifest is valid. The existence of a heading in a
description cannot grant the bootstrap exception. For a private record verify in its compartment.

### 57.9 Execute the recovery a user receives

BD-014 uses the BD-030 dispatcher. For each code, cause the refusal and inspect the emitted action, including
arguments bound from the evidence. Run command actions in isolated fixtures and require exit 0 or 4. A later
verb, unresolved argument, syntax-only example, unrelated help page or loop to the same error cannot count as
recovery. Check that the result helps resolve the original condition. Preserve human review where a decision
requires a person. At 248 codes the 25% ceiling permits 62 human actions. Fail the gate on either excess share
or a broken command even when registry generation passes. Exercise all verbs with a refusal KA. Report the
denominators, actual exits and failed transitions under ADR-VER-04.

For the false-only wire checks, test every flag as true and null as well as the positive eight-false case.
§12.5 and §13.5 require MCP while §44 and the scope allowlist admit that closure at M2. Escalate the conflict
under §0.5 before claiming M0. Keep the unresolved legs visible. Neither a JavaScript round trip nor a fixture
without the actual projection satisfies them.

Include a clean working directory with an unavailable W0 pack. Repeating bundle and parity checks
against the same missing files is a loop. Show the correct data root and demonstrate recovery with a
verified pack. For the profile lacking a determination, show the actual approval step. Never offer
an unavailable acceptance command as a working remedy. Run the action exactly as printed, including
quotes, units, ids, positional arguments and file paths, under the same authority and evidence cut.
Do not use a human action as a substitute for an unimplemented command to meet the ceiling.

### 57.10 Bind a runner result to the candidate

BD-028 registers production jobs with dsr under an independently controlled account. The author must be unable
to read its key or change its command set. Reproduce the admitted toolchain, lockfiles for each closure used,
checkout and declared inputs. Verify both log and result against that externally selected candidate. Include
the input identities of off-repository captures through verified manifests. Never put the captures into a build
sync. A rerun of BD-000 verifies retained bytes offline.

Execute the bootstrap commands on a clean checkout and reconcile their records against the census of bootstrap
closures. Test an omitted record, a different checkout, wrong command kind, changed input and expired runner.
Each fails independently. Log the command id, checkout, input and log digests, run id, exit and verifier outcome
under ADR-VER-04. Keep local test keys out of the trust file used for promotion.

Before signing, compare the complete step stream to the caller's selected command. Bind gate, task,
run id, order, expected exit, typed refusal and action, and recomputed envelope digest per step.
Test one genuine successful step in place of a whole script, duplicate success under a different
task, malformed JSON after a valid line, digest with no payload and a final failure following a pass.
Retain expected nonzero exits as evidence of a tested refusal. An unexpected refusal cannot count.
Test a manifest change during execution. Stop publication on uncertainty and make a fresh run
possible without discarding prior evidence.

### 57.11 Require complete evidence in the audit and milestone view

BD-022 consumes BD-008's requirements and BD-028's verified records. Given a candidate selected by the caller,
require every mandatory check for the right task, gate arm, command and revision. Preserve historical results
separately. Do not join results from different checkouts into a milestone. Test BD-009 with just one of its
two gates, BD-084 with only the earlier closed-form arm, BD-024 with one missing KA and BD-152 with a missing
owner signature. All must fail. Reorder complete evidence and require the same answer. Test a stale bootstrap
bundle after rerun, a self-verified pass and an empty epic. Name the missing or mismatched checks in each case.

Run the verifier and agent status view on the same inputs. A milestone with zero exit rows still needs its
§55 decisions. Exercise M4 with an empty directory, verified posting, and a documented bridge failure with
signed workpapers. Only the last two can satisfy the books decision. Keep withdrawals separate from passes,
honour cap-specific triggers, retain due OPEN dispositions, and never require a post-exit review for exit.
Log the candidate, required and matched counts, missing checks, fallback and next actions under ADR-VER-04.

Report the §51 register rows and the effective §55.3 deadlines side by side. At M0 include the
BD-005 dialect gate in addition to the 21 nominal exits. Show BD-018's M0 fixture and the M1
bitemporal gate separately. At M1 require the early closure and wall gates from BD-087 and BD-122.
Retain their scheduled reruns. Keep the field and architecture reviews outside admission. Test an
empty records directory, a candidate missing only an early gate, a failed rerun of a previous success
and a complete candidate in a different directory. An unrequested evidence search must never report
that no evidence exists. Distinguish an inventory, an evaluated failure and a verified passage.

Keep early exits distinct from the register in the generated milestone data. Reconcile both with
the human checklist. Adding an explicit date to a task already due then must not erase its gate
from the early list or remove its later rerun. An early harness check alone gives no gate credit.

### 57.12 Run the twin known answers from the register

BD-024 retains the unit and E124 runs and binds the remaining smoke cases to the real ingest implementation
across the workspace boundary. Include 63, 64, 64b, 64c, 65, 76 and 92. Use their frozen inputs, expected
values and active revisions. Exercise duplicates, contradictions, correlated members, missing density and stale
evidence where applicable. Check exact values before display rounding. A separate passing Rust test does not
prove selection from the register. Run the registered cases singly and as a matrix. Reconcile requested,
selected, executed and verified ids. Reject a stale revision with matching amounts, a missing case and an
edited lock entry. Log revision, input digest, expected and actual result and refusal per case under ADR-VER-04.
The test inputs may be prepared in parallel with the adapters. Do not make the registry depend on the final
pilot's promotion.

Keep KA-WST-76 revision 2 frozen. For the retained December 1 reconstruction, repeat the 21-site
analysis on both mass bases, including the two measurement clocks, missing years and exclusions.
The metric control yields 0.78 t/cy, three empty intersections and 95 strictly ordered pairs of 136.
The short-ton calculation yields 0.86 st/cy, two empty and 113 of 153. Require a visible failure on
the active mismatch. Trace cohort, dimensions and conversions to the November 30 B4 inputs, if
recoverable. Otherwise report the missing provenance. A correction requires a cited ruling and
an additional revision under ADR-VER-06. Preserve the old revision as a negative control. Run the
unaffected cases even when the matrix fails. Never select the historical unit to obtain a pass.

### 57.13 Check the difference between registration and execution

BD-031 enumerates the generated grammar, dispatch and documented examples on a clean checkout. Report counts
by milestone for registered, implemented, successfully exercised and refused calls. Classify every discrepancy
with its owning task. A successful schema lookup or a usage error cannot prove the verb works. Run bare triage
against the M0 fixture within one second and execute every suggested action from a fresh working directory.
Repeat with explicit data roots and a missing or invalid root. Distinguish configuration checks from actual
reachability. Include the BD-032 tour, doctor and the BD-043 card read in the M0 integration run. Plant a stale
example, a missing handler and a broken data path. Log argv, duration, exit, envelope digest and recovery action
under ADR-VER-04. Preserve the current gate arithmetic for all registered verbs.

Exercise all twelve ADR-SURF-02 conventions. Require an owning implementation task and a positive
example for each due verb. Check that all future verbs refuse until their declared milestone. Rerun
this census at each milestone on the admitted binary. At M1 begin with world.open, company.summary
and ask lever-screen. Include the six named decision templates, the site-bound quote, twin.market,
the job id and both polling paths as they come due. The grammar currently lists muni.rates and
shadow.ticket-month at M1. Check those advertised calls at M1 and the full M2 workflows separately.
Resolve any scope conflict explicitly before claiming coverage. A planned template is no executed rate.
Measure triage and dispatch separately from a background job's time to completion.

Run a missing-determination profile and an unauthorized write first as plans. Compare predictions
against the real denial. A receipt export must show its destination and leave it untouched in preview.
Copy the planned forecast commit with the same principal and mandate into a fresh process. Check one
effect, a safe retry and refusal 539 for a different digest. Remove authority separately. Test the
read just before registration with the advertised cut, then at admission and after a correction.
No flag may be silently ignored. Use an explicit refusal for conflicting clocks. Keep all errors on
the §12 exit table with typed actions when output is writable. Test a failed output stream separately.

### 57.14 Reconstruct identity and ownership on evidence

BD-040 decodes the admitted HH and LMOP releases through the real adapters after BD-003 checks rights.
Bind the vintages, row counts, duplicate handling and parser versions. Recompute the 1,120/1,125 Grade A
match on those bytes. Account individually for unmatched and ambiguous ids. This measures reproduction of the
crosswalk, never independent truth. Plant a duplicate, permute rows and change a candidate's geometry. Require
quarantine or stable results as appropriate. Keep the generated cohort as a separate algorithm test.

For the retained December 1 releases, keep both candidates for 1007615 visible. Verify 1,119 unique,
one ambiguous and five absent out of 1,125, with two of the five matched at Grade B on separate
evidence. Check the source reproduction and the 1,120 target separately. Require the latter to fail
on this input. A new release must explain every changed match by row and date. Do not promote an
ambiguous record to fill the gap.

BD-046 starts from the dated CA A/B population. Reconcile the 41 raw agreements with the corrected 46/57
identifications using evidence for each additional brand or legal-entity edge. Keep owners and operators
distinct. Move an acquisition across the knowledge cut and require the earlier report to stay unchanged.
Both runs log input digests, cohort definition, exclusions by reason, numerator, denominator, unresolved ids
and replay comparison under ADR-VER-04.

### 57.15 Preserve the tails of the Texas benchmark

BD-041 rebuilds the 54 open A/B joins without shared permits from the frozen releases. Recompute each remaining
mass in short tons from the capacity and nonduplicated history and annual series, then divide by the matched
state measure. Preserve the two negative residuals as contradictions. Reproduce the history-only diagnostic,
the union median and quartiles at the specified precision. Refuse history-only decision use. Report the
distribution of site errors and the near-full stratum separately. Do not fit a distribution to the median.
Plant a month or year overlap, a conflicting repeated total and a swapped permit that leaves the median intact.
Verify row identities, exclusions and source-to-site residuals against the retained join. Permutation must
preserve the result. Log both input digests, cut, cohort counts, discrepancies and typed outcomes under
ADR-VER-04. The retained CSV is a comparison target, never a replacement for rebuilding the join.

### 57.16 Check the trace as the runner sees it

BD-027 preserves the complete typed action from the raised refusal when logging the trace. A human action
must retain its reason even with an empty argv. A command must bind the actual finite change or other required
argument. Preserve the refusal code, step exit, envelope digest and replay comparison. BD-023 feeds the whole
script output, including the independent card calculation, to the same step validator used by the runner.
Require the expected distinct steps under one run id. Test an empty string, an unresolved argument, a missing
step replaced by a duplicate, a stale id and a lost nested action. The script must fail on each malformed log
even if the test process succeeds. Run the positive and negative cases through the harness with ADR-VER-04
logs. Recheck receipt verification and byte replay without changing the golden card. BD-023 can test the
existing trace output before BD-027 closes. Do not make the harness wait for a closure that requires it.

### 57.17 Deliver the pilot to an agent

BD-043 takes the BD-042 sets and BD-046 ownership at a BD-018 cut and serves them through BD-030's registered
surface. Keep ingest in its own closure. Export a versioned, rights-checked artifact with input digests and read
it from the CLI without linking the ingest crates. Starting in a clean directory, retrieve one real Texas and
one California site through `fwaste site show <id> --set`, then inspect the members with
`fwaste set show <id> --members`. Trace each amount back to the source release, unit, envelope date and
evidence class. Show contradictions and the owner as known then. Require identical results offline.
Plant a missing member, a forbidden use, a stale envelope and a later correction. A point request on a set must
preserve the set and the refusal. The earlier cut must never change. Log input, export and result digests, cut,
refusals and next actions under ADR-VER-04. The regional ranking and its holdout remain separate M1 work.

Rebuild the federal index from the pinned 97 GHGRP pages and LMOP workbook. Match it to the
mirror-backed build byte for byte. Distinguish last payload time (05:46:21 UTC on 2026-12-01) from
archive availability (05:46:24). Check both cuts and the immediately preceding second. Search by
alias, id and distance including the ambiguous pair. For the separate state layer, verify the real
agency dialect, quarter coverage, units and permit-to-program keys. Reconcile native adapter output
to the source-built artifact, including rows with no quantity. A generated CSV or a Python-only
reconstruction cannot prove this path. For the pinned California case, retain the unit diagnosis
in §57.12. Keep the federal export free of the state layer.

### 57.18 Replace the ticket fixture in the Commercial season

BD-113 joins pricing, assurance, route, airspace, scoring and policy through the actual agent commands.
Run the lever screen (BD-034), price relative to the baseline, scan for leakage and require the route witness
to respect kernel timing (BD-074) and driver hours (BD-076). Carry the service decision through the route-day,
scale ticket, disposal cell, remaining capacity, continuation and independently replayed receipt. Link distinct
effects by lineage and keep each occurrence stable on retry. Require zero mass residual, no second
charge after a lost acknowledgement and no double counting of imputed scarcity in consolidated value. Compare
against an unchanged policy on the same shocks. Switch the binding constraint and require a recomputed marginal
value. A local gain that violates service or leaves a liability must not win. Hold an underpowered comparison
indeterminate using BD-106's paired comparison. Log occurrence, policy and permitted evidence digests,
residuals and checks under ADR-VER-04.
Keep held-out truth and seed material sealed. Retire the fixture as journey evidence once this path runs.

Carry BD-239's paired insertion through the production witness and book the exact external difference.
For the other three §6.3 decisions, place a special profile on either side of a binding constraint,
trade internal tons against a paying third party for the same cell, and send a missed fee through
dispute, credit, collection and reversal. The last case includes zero realized cash despite a positive
screen. Give each an unchanged-policy comparison and a named error budget. BD-026 reports disabled
decisions by name before their owners ship. Only the production run can turn a disabled decision on.

Price the route with an available truck and a breakdown. Route loads through the transfer station,
MRF or disposal path the schedule actually selects. Match each shock by world and stream key. Pass
the receipt to a second reader with no access to the author store. Verify that a transfer-price
change cancels for the consolidated company and a real external tax effect remains.

### 57.19 Reconcile the field preflight with the supported result

BD-136a belongs to the owner. Check the unsent request against the approved export contract before
contact. Describe one purpose, site, month and cutoff, consistent opaque keys created by the operator,
units, correction links and source control totals. No identifying key map, names, addresses, free
text, credentials or write access. Agree with the owner and counsel on allowed uses, authority,
channel, expiry, revocation and disposition before receiving anything. A request, a grant, an
authorized receipt and a checked sample are four different events. Record actual dates. Exercise
both checkpoint dates and a missed sample using clearly labelled synthetic inputs first. A missed
checkpoint stays missed. Never infer permission or send an invitation from the exercise.

An AUF interval in a supported placement state is required for an airspace estimate. A leakage
contrast requires both sides, the correct service and posting windows, and all applicable adjustments.
Test an unlinked credit and shared load that prevent a point answer. Withhold unsupported outputs
and explain what could supply them. Require successful independent verification before promising a
verifiable deliverable. The operator retains the identity mapping and only authorized readers see
the private report.

BD-136 compares the owner preflight and the Rust read-only path on the same authorized population, cut and
supported semantics. First use synthetic corrections, shared loads, credits, disputes, out-of-window postings
and unmatched rows. Reconcile native controls, distinct observations, join multiplicities and interval bounds.
Require explicit unsupported fields where the tools differ. Repeat under current authorization and reject
withdrawn consent, tenant mismatch and changed source or evaluator. Keep the authorized real run separate.
Store sensitive evidence only in the permitted compartment. Public logs carry no operator data. Retain
ADR-VER-04 step records and the signed decision privately. An accurate replay alone cannot establish consent,
financial lift or a billing determination. If no sample arrives, record the actual missed date and the M1
fallback without claiming a field result. BD-136a supplies the signed outcome of each dated checkpoint,
including a recorded miss. A miss cannot supply the consent needed for the positive path. It must still
allow BD-136 to record the no-sample decision at M1 and BD-138 to continue on synthetic data.

### 57.20 Check custody by support and the ticket month through its reader

BD-060 exercises the stream implementation directly. Reconcile a million seeded pound and kilogram tickets
with an independent integer sum for every day and cohort year. Require zero micrograms of residual at both
boundaries. Test a leap day, a year transition, invalid day, overflow and a replayed occurrence. Swap equal
and opposite amounts across days so the grand total stays unchanged. A comparison of daily results must catch
the move. A digest of grand totals alone proves no allocation. Permuting input order must preserve every bucket.
Run this test against the M1 types after the move out of core.

BD-064 sends the 200-ticket fixture through CSV parsing and the actual quickstart. Recover all three planted
contrasts and the negative-residual day. Test reordered rows, duplicate ids, an ambiguous mass unit, missing
density and a correction after the cut. Check that a contrast never becomes a billing determination. Preserve
the evidence class when the field preflight consumes a result. Both runs must log the seed or input digest,
denominators, per-support discrepancies, refusals and replay comparisons under ADR-VER-04.

### 57.21 Integration work and companion tests

The pilot needs callable operations. Later users need an independent way to follow a decision across
components. Charge each row once to the integration and review reserve in §56.1a at 40 hours per staff-week.
These are initial engineering estimates. A measured overrun requires a new allocation or a dated slip.
Keep implementation tests with their deliverables. Each companion here checks the indicated dependencies
together. Two dated reviews and the release-only work on the website and private atlas remain outside
milestone admission. Gate owners, budgets and deadlines stand. The release checks govern only the
reproducibility claim for the named artifacts. The release owner retires them when those artifacts retire.

| Bead | Title | Depends on | Done when |
|---|---|---|---|
| BD-037 | Expose the five source operations through the agent CLI | BD-001, BD-003, BD-004, BD-005, BD-018, BD-030, BD-033 | All five handlers reconcile an admitted response and a quarantine (M0) · WP-03 · integration budget 20 h · implementation (§57.22, §57.23) |
| BD-038 | Deliver the nine twin investigation and forecast operations | BD-016, BD-033, BD-037, BD-043 | Investigation, export and one authorized registration survive offline replay (M0) · WP-03 · integration budget 24 h · implementation (§57.22, §57.24) |
| BD-039 | Expose snapshot, market and airspace diagnostics for the pilot | BD-030, BD-033, BD-043 | Seven diagnostic handlers agree with their frozen local inputs (M0) · WP-03 · integration budget 24 h · implementation (§57.22, §57.25) |
| BD-200 | Replay a captured response through outage and restoration | BD-000, BD-001, BD-002, BD-003, BD-004, BD-005, BD-006, BD-037 | One real response remains traceable across offline restore (M0) · WP-04 · integration budget 16 h · companion test (§57.22, §57.26) |
| BD-201 | Reject a mixed or incomplete candidate before promotion | BD-008, BD-009, BD-010, BD-010a, BD-020, BD-021, BD-022, BD-023, BD-028, BD-152 | A clean candidate verifies and each independently damaged candidate fails (M0) · WP-02 · integration budget 16 h · companion test (§57.22, §57.27) |
| BD-202 | Recover an authorized effect and reconstruct the earlier forecast | BD-011, BD-012, BD-013, BD-015, BD-016, BD-017, BD-018, BD-033 | Exactly one charge survives a lost reply and a later correction (M0) · WP-01 · integration budget 12 h · companion test (§57.22, §57.28) |
| BD-203 | Complete the quote and refusal tour from a clean directory | BD-014, BD-024, BD-025, BD-027, BD-030, BD-031, BD-032, BD-050, BD-084a, BD-238 | The CLI tour, exact quote and verified trace agree on shared inputs (M0) · WP-03 · integration budget 12 h · companion test (§57.22, §57.29) |
| BD-204 | Follow a Texas and California site from source to agent decision | BD-040, BD-041, BD-042, BD-043, BD-046, BD-037, BD-038, BD-039, BD-200 | Both cards reconcile to the site rows and expose disagreement (M0) · WP-05 · integration budget 16 h · companion test (§57.22, §57.30) |
| BD-205 | Reproduce the M0 demonstration from a fresh installation | BD-201, BD-202, BD-203, BD-204 | A second user can verify the delivered decision without developer state (M0) · WP-02 · integration budget 12 h · companion test (§57.22, §57.31) |
| BD-206 | Conserve custody, moisture and carbon through the monthly reader | BD-051, BD-052, BD-055, BD-060, BD-061, BD-062, BD-063, BD-064 | Daily and cohort controls agree with the independent source census (M1) · WP-13 · integration budget 20 h · companion test (§57.22, §57.32) |
| BD-207 | Price a route change after labor, fleet and churn constraints | BD-070, BD-071, BD-072, BD-073, BD-074, BD-075, BD-076, BD-077, BD-123, BD-124, BD-239 | A financially attractive infeasible route never wins (M1) · WP-07 · integration budget 20 h · companion test (§57.22, §57.33) |
| BD-208 | Reprice one load when the binding disposal constraint changes | BD-080, BD-081, BD-082, BD-083, BD-083b, BD-084, BD-085, BD-087, BD-090, BD-091 | The finite-change calculation and certified quote agree where applicable (M1) · WP-08 · integration budget 20 h · companion test (§57.22, §57.34) |
| BD-209 | Reproduce a held-out scarcity ranking from the review bundle | BD-006b, BD-007, BD-040b, BD-044, BD-047, BD-120, BD-121, BD-122, BD-140a, BD-204, BD-233, BD-234 | A reviewer reproduces all 190 pair dispositions or the authorized fallback (M1) · WP-05 · integration budget 20 h · companion test (§57.22, §57.35) |
| BD-210 | Challenge the scorer with paired policies and a small exact world | BD-099, BD-100, BD-101, BD-102, BD-103, BD-104, BD-105, BD-106, BD-107, BD-111, BD-119, BD-146, BD-149 | A planted exploit loses while its matched useful policy wins (M1) · WP-10 · integration budget 24 h · companion test (§57.22, §57.36) |
| BD-211 | Run the commercial season from discovery through workpapers | BD-034, BD-035, BD-109, BD-110, BD-113, BD-114, BD-115, BD-116, BD-117, BD-150, BD-206, BD-207, BD-208, BD-210, BD-205 | One agent action reaches an offline receipt and a balanced local fold (M1) · WP-11 · integration budget 24 h · companion test (§57.22, §57.37) |
| BD-212 | Prove the read-only ticket path on a portable export | BD-064, BD-135 | The export replays with matched controls and no writeback (M1) · WP-14 · integration budget 16 h · companion test (§57.22, §57.38) |
| BD-213 | Check the dated field decision against the four-decision review | BD-026, BD-136a, BD-136 | The chronology and signed outcome survive a missed sample (M1) · WP-18 · integration budget 12 h · companion test · nonblocking follow-up (§57.22, §57.39) |
| BD-214 | Replay the frozen forecast and terminal score without leaking truth | BD-019, BD-029, BD-045, BD-102b, BD-103b, BD-108, BD-119b, BD-155, BD-210 | An earlier policy gets identical observations after a future-only change (M1.5) · WP-10 · integration budget 24 h · companion test (§57.22, §57.40) |
| BD-215 | Carry one incident through emergency authority and covenant cure | BD-086, BD-088, BD-115b, BD-116b, BD-118, BD-211 | Emergency action preserves the liability and its funding consequences (M1.5) · WP-11 · integration budget 20 h · companion test (§57.22, §57.41) |
| BD-216 | Reconcile recovered materials with service and attribute claims | BD-053, BD-054, BD-092, BD-093, BD-094, BD-095, BD-111b, BD-206 | One load accounts for every fraction and retires each attribute once (M2) · WP-09 · integration budget 20 h · companion test (§57.22, §57.42) |
| BD-217 | Audit a cross-border catchment after an ownership or permit change | BD-140, BD-141, BD-142, BD-143, BD-144, BD-145, BD-147, BD-148, BD-209 | Legality, geography and dated uncertainty survive a national rebuild (M2) · WP-15 · integration budget 24 h · companion test (§57.22, §57.43) |
| BD-218 | Reconcile a municipal bid to public cost and rates | BD-125, BD-126, BD-127, BD-127b, BD-128, BD-207 | The rate path balances after demand and contract changes (M2) · WP-12 · integration budget 20 h · companion test (§57.22, §57.44) |
| BD-219 | Test tenant isolation and cash attribution on shared routes | BD-137, BD-138, BD-212 | A contrast cannot become a cash claim without the required design (M2) · WP-14 · integration budget 20 h · companion test (§57.22, §57.45) |
| BD-220 | Reconcile post-exit liabilities under a joint physical shock | BD-082b, BD-085b, BD-086b, BD-087b, BD-087c, BD-112, BD-112b, BD-215 | An early exit cannot bury cleanup costs or score twice (M2) · WP-08 · integration budget 20 h · companion test (§57.22, §57.46) |
| BD-221 | Replay accounting changes through the labelled boundary stub | BD-150b, BD-150c, BD-151, BD-151b, BD-152, BD-211 | No posting or covenant state is duplicated or silently backdated (M2) · WP-17 · integration budget 20 h · companion test (§57.22, §57.47) |
| BD-222 | Run the five-season company through both agent projections | BD-036, BD-035b, BD-109b, BD-099b, BD-170, BD-171, BD-172, BD-173, BD-174, BD-214, BD-216, BD-217, BD-218, BD-219, BD-220, BD-221, BD-237 | Re-scored company decisions and withdrawals agree across surfaces (M2) · WP-10 · integration budget 24 h · companion test (§57.22, §57.48) |
| BD-223 | Audit prospective forecast scoring after public release | BD-045, BD-045b | Every registered site has one scored or explicitly unresolved outcome (M2) · WP-05 · integration budget 8 h · companion test · nonblocking follow-up (§57.22, §57.49) |
| BD-224 | Stress the capital portfolio through the read-only cockpit | BD-160, BD-161, BD-162, BD-175, BD-176, BD-177, BD-178, BD-180, BD-184, BD-222 | Funded actions, remedies and displayed downside reconcile (M3) · WP-16 · integration budget 28 h · companion test (§57.22, §57.50) |
| BD-225 | Re-evaluate a learned intervention after a held-out incident | BD-179, BD-181, BD-182, BD-183, BD-219, BD-222 | A training win cannot override harm in a fresh season (M3) · WP-19 · integration budget 20 h · companion test (§57.22, §57.51) |
| BD-226 | Reproduce the complete company decision from customer to posted books | BD-153, BD-185, BD-186, BD-187, BD-188, BD-224, BD-225 | All five seasons reconcile or the signed workpaper fallback is proved (M4) · WP-17 · integration budget 36 h · companion test (§57.22, §57.52) |
| BD-227 | Make the F3 verdict and risk curve independent of row order | BD-011, BD-012 | All permutations preserve the normalized report and fallback digest, and no risk threshold splits equal margins (M1) · WP-05 · integration budget 16 h · P1 · implementation (§57.22, §57.53) |
| BD-228 | Bind a regional claim to its predeclared roster and holdout | BD-227, BD-018, BD-040b, BD-140a | A reviewer verifies pre-label inputs and rejects substitutions, stale cuts and unsealed claims (M1) · WP-05 · integration budget 24 h · P1 · implementation (§57.22, §57.54) |
| BD-229 | Replay the market bootstrap from exact pair multiplicities | BD-227 | Every replicate matches the direct loop and a native comparison decides whether to enable the fast path (M1) · WP-05 · integration budget 16 h · implementation (§57.22, §57.55) |
| BD-230 | Count the exact bootstrap law for clustered and disjoint reversals | BD-012 | Independent enumeration verifies the two exact tails and rejects unsupported error graphs (M1) · WP-05 · integration budget 16 h · P2 · implementation (§57.22, §57.56) |
| BD-231 | Compare Texas review choices by distinct disagreements reached | BD-012 | One fixed vintage reproduces the competing review sets without changing the decision queue (M1) · WP-05 · integration budget 16 h · implementation (§57.22, §57.57) |
| BD-232 | Certify the smallest review cover and stress its stability | BD-231 | Two witnesses establish the minimum cover and interval stress preserves every contradiction (M1) · WP-05 · integration budget 12 h · implementation (§57.22, §57.58) |
| BD-233 | Replay a near-threshold ranking through both cap policies | BD-047, BD-227, BD-228, BD-229, BD-230 | The sealed ranking, disclosure curve and authorized fallback survive an independent permutation challenge (M1) · WP-05 · integration budget 16 h · companion test (§57.22, §57.59) |
| BD-234 | Check that a Texas evidence review cannot displace an active decision | BD-044, BD-204, BD-231, BD-232 | A second reader verifies the conflict witnesses and preserves the original queue and pilot population (M1) · WP-05 · integration budget 12 h · companion test (§57.22, §57.60) |
| BD-235 | Price a decision-changing lifetime observation on the E124 card | BD-084a | An exact loss table identifies the unique separating cut and rejects an unsupported measurement (M2) · WP-19 · integration budget 12 h · P2 · implementation (§57.22, §57.61) |
| BD-236 | Value complementary measurements and stop paying for duplicates | BD-235 | Joint enumeration prices overlapping and complementary reports including the no-purchase option (M2) · WP-19 · integration budget 12 h · P2 · implementation (§57.22, §57.62) |
| BD-237 | Challenge the measurement planner on fresh worlds and stale evidence | BD-172, BD-174, BD-208, BD-234, BD-235, BD-236 | A paired replay proves the registered result or records withdrawal without changing the quote (M2) · WP-19 · integration budget 12 h · companion test (§57.22, §57.63) |
| BD-238 | Separate the E124 break-even price from a profitable counteroffer | BD-012, BD-030 | The quote proves both cent boundaries and names only supported ways to resolve uncertainty (M0) · WP-02 · integration budget 8 h · P0 · implementation (§57.22, §57.64) |
| BD-239 | Enumerate the smallest paid stop that forces a second dump | BD-012, BD-015 | An executable reference prices an insertion, traces the load and exposes a missed window before the season exists (M1) · WP-07 · integration budget 12 h · P1 · implementation (§57.22, §57.65) |
| BD-240 | Rebuild the public site from a known set of inputs | BD-030 | A second builder can account for each executable and each public dataset (M1) · WP-03 · integration budget 8 h · P2 · implementation · nonblocking follow-up (§57.22, §57.66) |
| BD-241 | Reopen a saved private atlas with its matching reader | BD-011 | An authorized reader can verify the previous edition offline after the evaluator changes (M1) · WP-05 · integration budget 8 h · P2 · implementation · nonblocking follow-up (§57.22, §57.67) |
| BD-242 | Rehearse a public rebuild and private rollback in isolation | BD-238, BD-240, BD-241 | The browser and CLI agree on public inputs and the private checks leave no public trace (M1) · WP-02 · integration budget 4 h · P2 · companion test · nonblocking follow-up (§57.22, §57.68) |

### 57.22 Shared execution contract

Run the real consumer on a clean data root. Pin the source revision, toolchain, registry and pack digests,
input cut, seed, units and authorization class. Supply unit tests at the decision boundary, a property test
over changed inputs and the registered end-to-end script. Work from an independently computed expected
answer. Demonstrate a successful use, a specific refusal and recovery. Preserve real data restrictions.
Keep synthetic, pilot, monitored, stub and independently verified results distinct.

Log each step under ADR-VER-04 with one runner-issued run id, gate, bead, command, exit, envelope digest,
elapsed time, refusal codes and typed next actions. Compare the exact ordered step inventory and result
against expectations. Reject a missing, repeated, truncated or foreign step even on exit zero. Check the
log with fwaste-verify. Retain diagnostics for the first divergence. Replay offline where authorized.
For closure require a verified GateRecord or KA run from an independent clean rerun under ADR-VER-05.
Retain the original gate arithmetic, cap triggers, fallback scope and review dates.

BD-008 must compile one required e2e command per row here. BD-028 must bind the registered invocation,
the independent runner identity, its complete step inventory and result to the exact candidate. BD-021
and BD-022 must verify the resulting record and its prerequisites before a row can close. Merely observing
an e2e exit or a completed dependency supplies no such record. For a failed cap, exercise the retained path
and verify every withdrawal. Report the missing capability even when the fallback itself is admissible.
For owner decisions, verify a dated record against the actual deadline. Keep drills separate from live proof.

### 57.23 BD-037 Expose the five source operations through the agent CLI

Implement source.snapshots, source.status, source.rights, source.sentinel and source.drift in the CLI
dispatcher. Read a versioned export produced by fwaste-mirror. Bind release, usage tier, parser,
observation cut and availability. Show what changed between two releases. An outage must leave the last
observation dated. Reject prohibited redistribution and a drifted schema before showing numbers. Test
absent, stale and quarantined responses and reopen offline.

Check status just before, at and after publication. Missing responses must never advance the last
successful cut. Print the permitted local reuse path.

Replace only the rights file under a warm cache. Require revalidation before any preview or export leaks
restricted fields.

Use a two-clock partial order. A record belongs in a cut only if both its admissible observation and its
release precede or equal the respective cut. Test incomparable releases.

### 57.24 BD-038 Deliver the nine twin investigation and forecast operations

Wire twin.bench.plan, twin.bench, twin.card.export, twin.conflict.show, twin.contradictions, twin.tasks,
twin.link.review, twin.link.stats and twin.forecast.register. Reconcile the planned cohort to the observed
one. Follow a contradictory member through the task queue, edge decision, dated stats and redacted export.
Honor the action class for each operation. Register a local forecast once across a lost reply. Refuse
unauthorized edits and prospective claims without a witness. Never present a pilot as national.

Review one tied edge by stable id. Repeat the disposition and require another reader to see exactly the
committed version. Test an empty queue.

Interrupt export mid-record. Reopen the previous complete version and confirm the reviewer queue and
remaining contradictions still agree.

Bound the change in linked mass by assigning each unresolved member to each admissible parent in a tiny
instance. No disposition may create extra mass.

### 57.25 BD-039 Expose snapshot, market and airspace diagnostics for the pilot

Wire geo.snapshot.list, geo.snapshot.show, geo.time, market.paths, market.catchment.show, airspace.auf and
airspace.status. For one origin and two admissible nodes, expose the exact vintage, travel basis and path
assumptions from a small published pilot export. Carry AUF definition, density state and envelope through
the display. Reverse path eligibility and vary the AUF definition. Require recomputation or an explicit
unsupported result. No business effect, optimal route or national ranking is authorized.

Check reciprocal AUF units with a known mass and volume. Round-trip an id from list to show. A one-way
restriction changes only the affected path.

Mix a newer travel snapshot with older paths under unchanged ids. Reject a stale answer even when the
distance is unchanged.

Use exact rational reciprocal intervals for positive density. Crossing zero removes the finite upper
bound. Check that the displayed precision encloses both endpoints.

### 57.26 BD-200 Replay a captured response through outage and restoration

Rebuild an admitted release from the retained archive, run semantic validation and restore the committed
store without network access. Compare body bytes, rights, both clocks, status and query results before and
after restore. Plant HTTP failure, changed columns and lease expiry independently. Distinguish
unavailable, quarantined and expired. Check that a denied export writes no restricted payload.

Match URI, record id and capture time to two responses at one address. Verify decoded body and archive
integrity separately.

Restore while a newer capture is incomplete. Demonstrate that a reader observes one complete release and
can explain why the other was withheld.

Check set equality of source record keys plus multiplicity and a per-key content digest. Equal row counts
and matching unordered body hashes cannot detect swapped keys.

### 57.27 BD-201 Reject a mixed or incomplete candidate before promotion

Run the documentation commands, allowlist and dependency checks on a clean checkout. Verify reviewer
identities, denied sealer access, signed filing and runner records against an independently selected
candidate. Replace one record with a valid older one, omit one mandatory arm, change an input and expire a
reviewer authorization. Refuse each change before counting it. A development key cannot qualify a
candidate.

Check key rotation at authorization expiry. Withdraw a dependency of a valid new record. Invalidate
exactly its descendants.

Replay an exit-zero transcript with a duplicated success replacing a failed step. Require an identified
missing step before any record is signed.

Compute the expected invalidation set independently by transitive reachability on a small diamond. Verify
a shared descendant invalidates once.

### 57.28 BD-202 Recover an authorized effect and reconstruct the earlier forecast

Use a decimal-string quantity beyond JavaScript safe integers. Register an admissible forecast, lose the
reply after ledger admission, restart the writer and reissue the same occurrence. Require the same receipt
and a single census entry. Score only after the resolution cut. Change the payload and expire the mandate
on separate attempts. Both must fail without revealing the original receipt. Earlier claims retain their
original basis.

Separate event, admission and resolution times. Race two retries after restart and compare event ids and
authorized receipt bytes.

Crash between receipt persistence and reply. Verify an expired actor cannot query the occurrence through
error details or timing metadata.

Enumerate legal interleavings of the small retry history. Every observed reply must fit a serial order
with one admissible effect and preserved real-time precedence.

Resolve a 110 median and a 100 baseline against the same 100 observation. Compare monitor and
leaderboard before and after a second 130 baseline, then vary the resolution of the original baseline
alone. Preserve the +10 on the clean pair, withhold both ambiguous or mismatched comparisons and
verify that changing registration order never changes a verdict. Replay at the earlier cut.

### 57.29 BD-203 Complete the quote and refusal tour from a clean directory

Begin with bare triage, use robot-docs to find units, local packs and the special-waste quote, and run
every suggested recovery. Check the one-second triage budget. Exercise the 8–20 year flip at 7 percent and
the separate outward-rounded ticket fixture. Compare only common inputs. Bind the active KA revisions.
Swap the local pack after quoting and require a provenance failure. Check every trace step including the
independent calculation.

Copy a suggested argument vector including a path with spaces. Test both endpoints and the tie. A human
action must explain what to do.

Exchange two same-sized unit packs with different digests. Reject replay even when the rounded ticket
answer matches.

Bracket the break-even root by the adjacent representable inputs. Test both inequalities using unrounded
present values and treat a rounded tie separately.

At zero discount the $85/st counter only breaks even. Verify that the first strictly profitable
cent is $85.01. At 7% check $61.77 and $61.78. Reject a suggestion to measure life when changing life
cannot affect the decision. Inject a missing determination in the preview and follow the emitted remedy.

### 57.30 BD-204 Follow a Texas and California site from source to agent decision

Use a real retained Texas site and a California site at one cut. Retrieve them by search, read their sets,
owner, paths and contradictions, then export the cards. Reconcile each retained or excluded member to the
dated source. Change one permit, unit or ownership date and demand a visible difference only on eligible
cuts. Record the affected site's decision, even if the population median is unchanged.

Check a transfer exactly at the cut and one later. Distinguish operator from parent and keep unresolved
candidates visible.

Compare blocked and authorized exports field by field, including notes and filenames. No restricted row
may escape through diagnostics.

Enumerate admissible memberships for one disputed set. The reported interval must include every feasible
site total without combining incompatible assignments.

### 57.31 BD-205 Reproduce the M0 demonstration from a fresh installation

Using only the admitted checkout, registered input inventories and help, repeat the pilot, quote and
receipt on a new data root. Require the printed command to reopen each artifact on another authorized
machine without private author configuration. Compare independent verification with the gate view.
Distinguish missing evidence from a failed rule. Keep every unqualified surface visible, including any
outstanding MCP conflict.

Use the installed entry point from outside the checkout. Repeat the printed action before and after
import. Reject any author path.

Repeat under a second locale and working directory with networking disabled. Compare typed payloads
excluding only declared run metadata.

Compare normalized results from two cold and two warm runs. Show raw timing, machine class and cache state
separately. Use the registered sample size for any latency claim.

### 57.32 BD-206 Conserve custody, moisture and carbon through the monthly reader

Parse the same 200 rows in two orders, apply one correction, split a load across placements and carry
water and degradable carbon into the gas inputs. Reconcile wet and dry bases to the pinned material
bundle. Detect equal and opposite bucket errors despite a conserved aggregate. Reject a stale pack, an
unapproved profile and missing density. Keep unresolved fractions explicit.

Check dry, saturated and unmeasured loads separately. Correct one load once while preserving earlier cuts.

Offset water errors across two cohorts. The downstream gas feed must fail its per-cohort reconciliation
even at equal annual mass.

Apply a signed incidence matrix to load flows for an independent residual per node, date and material.
Compare the full vector before summing.

### 57.33 BD-207 Price a route change after labor, fleet and churn constraints

Price one service territory under the current and disposal-cost baselines. Compare a proposed lift
deletion with the actual downstream schedule, relief driver, vehicle availability, contract remedy, churn
and external contribution. Set the spare truck unavailable and move a stop across the hours boundary.
Recompute the witness. Change internal transfer prices alone and require zero consolidated change.

Enumerate two stops and two drivers. Cross the hours limit by one minute and identify the first infeasible
leg.

Replay a facility closure during dispatch. Count extra travel and overtime exactly once even when two
affected stops share the detour.

Compare consolidated value against the best feasible enumerated schedule under identical obligation and
horizon assumptions. Report the witness and opportunity loss.

Replay BD-239 exactly, then temporarily tighten the gate window. Match the stop sequence, number and
time of every dump, weight at each leg and external cash. Repeat with the optional stop first.
Check the production kernel's timing on the boundary and on an interior case on the same runner.

### 57.34 BD-208 Reprice one load when the binding disposal constraint changes

Route the same approved load through transfer, recovery and disposal with dated cell, gas and closure
consequences. Switch lifetime to annual capacity and solve both perturbation directions. Compare the band
with a small exhaustive allocation including rejection. Test a kink, exhausted capacity and missing AUF
state. Detect pricing scarcity twice and treating recovered tons as landfilled.

Test two bids for the last cell unit. Report both sides of the switch with a named feasible allocation.

Remove a single permit after allocation. A cached quote must fail revalidation before dispatch even when
remaining tonnage is positive.

Use adjacent feasible finite differences for both increments and decrements. At a discrete jump report the
actual change, never extrapolate from a local multiplier.

Check a certified small annual-cap case separately from the full scope of the optional solver.
A failed cap does not waive the certified M1 quote. If its certificate is unavailable the exit
remains unmet. Test an interval flipping exactly half the eligible twin cards and then one more.
Only the latter triggers the interval kill. Neither result licenses an uncertified point value.

### 57.35 BD-209 Reproduce a held-out scarcity ranking from the review bundle

Predeclare 20 markets, freeze the MI or NC holdout and reconstruct dated catchments from the pilot bundle.
Carry every unknown, contradiction and exclusion. Compare with the GHGRP-only baseline and refuse private
competitor inputs. A changed geometry digest must invalidate the right comparison. Reopen the report
without access to the author store and test the publishing-state fallback.

Hand-check a tie, an abstention and a reversal against the roster. A renamed outlet supplies no
independent corroboration.

Clone one source into two differently named feeds. A shared provenance root cannot increase confidence or
fill the held-out sample.

Keep 20 market blocks and all 190 pair outcomes. Recompute the registered lower bound by its prescribed
method. Use leave-one-market-out influence only as a sensitivity diagnostic.

### 57.36 BD-210 Challenge the scorer with paired policies and a small exact world

Freeze a policy before drawing a sealed world. Run the same shocks through the exact oracle, full event
calendar and accelerated bridge. Compare terminal obligations and joint continuation under the same
numeraire. Permute evaluation order, cross a bridge boundary and rerun. Force one underpowered comparison
and one value reversal outside the certified error bound. The first stays pending and the second
invalidates promotion.

Enumerate a two-period case. Price a policy that improves immediate cash by leaving an unserved
obligation.

Pair each planted exploit with its legitimate counterpart. Reject an implementation that earns a pass
merely by refusing both.

Cut at the first action as well as inside a period. A $1 expense at time zero must reduce enterprise
value by $1 under both discount curves. An opening cash balance and debt draw must create no operating
gain. Repeat a cash-neutral transfer with its two postings in reverse order.

Check the difference of paired returns draw by draw. Bound decision error by the sum of both approximation
errors. Overlap cannot certify a strict ordering.

### 57.37 BD-211 Run the commercial season from discovery through workpapers

Run a fresh agent from the discovery index through the first six levels and a Commercial season. Preserve
the original objective, policy diff and KA selection. Make two desks compete for one cell. Replay the
winning intent across a lost reply and reconcile it to the service witness and fold. Quarantine a corrupt
receipt. Re-score all 40 recorded variants with no credit on indeterminate choices.

Shift one accepted job across periods and keep its pricing basis. Show the desk denied the last cell an
authorized alternative.

Withdraw one approved intent between schedule and admission. Independently check both the resulting
physical state and workpaper entries.

Verify conservation of both resources and external cash using separate signed flows. Every internal price
change must cancel at the consolidated boundary.

Replay §4.2 in order for FL-1. From discovery alone, locate the baseline, compare adjacent price
changes and churn, and follow both an undercharge and an overcharge through the cash estimates.
Compare equal lost volumes clustered on one truck and dispersed across routes. Demand a timed
schedule before removing a day. Freeze the policy, inspect the paired receipt and recover the
event attribution on training data. Report the extra blocks required on an underpowered comparison.
Withhold held-out detail and keep the release disabled until GATE-SEAL-02 passes.

For FL-2, move the same approved profile from an abundant site to a short-lived cell, then bind
the annual cap. Reconcile the §4.3 quote to the binding constraint and the changed cell schedule.
Show that the ability to quote does not confer authority to place the load.

### 57.38 BD-212 Prove the read-only ticket path on a portable export

Pass the synthetic ticket month through the owner preflight, Rust connectors and quickstart. Reconcile
shared loads, corrections and unmatched keys by distinct native observation. Record unsupported fields.
Snapshot source bytes before and after. Change a row under the same filename and require the saved
inspection to fail. Keep field approvals false.

Check unit conversion and many-to-many joins. Each scale observation contributes once to the native total.

Fail midway through parsing a portable file. Confirm no partial preflight is reportable and a corrected
rerun has no duplicate observations.

Compare native totals with inverse-multiplicity weighting on the expanded join as a diagnostic. Count
unmatched records separately before drawing any inference.

### 57.39 BD-213 Check the dated field decision against the four-decision review

Check the real request and first-sample dates against the owner records. Keep real runs private. Compare
the four reference decisions within their declared error budgets using the authorized evidence. Exercise a
missed deadline, a late receipt and withdrawn consent. Preserve a useful synthetic result with no operator
claim. This follow-up never delays an exit.

Test both deadlines and their adjacent dates. Verify the signed reason for withdrawal. Silence cannot
authorize a sample.

Simulate a late but otherwise complete consent file. Keep the missed decision in history and prevent a
retroactive field label.

Propagate declared interval bounds through each decision. Report ambiguous cases separately and retain the
four-decision denominator even when consent limits access.

### 57.40 BD-214 Replay the frozen forecast and terminal score without leaking truth

Freeze forecasts before draw, compare keyed arrivals against full resolution, and run the later exact
oracles through absorbing outcomes. Change a hidden future without changing the observable prefix. Compare
every released transcript field and check the information budget. Withdraw one failed capability
transitively. Reopen the unaffected result and verify the timestamp predates its target.

Reorder unrelated arrivals and preserve keyed draws. Test one decision at release and one just before it.

Compare transcript lengths, refusals and exposed timing buckets after the hidden change. Flag a leak even
when numeric answers match.

Condition on the observed prefix. Couple runs on their revealed random keys and compare all prefix outputs
before any post-cut scoring. Isolate the first divergence.

Cross the opening cut with a cash payment, a balance already held and a signal that arrives after
commitment. Repeat at the decision instant with the declared event order. The late signal cannot
change the committed action. Recompute OR-WST-07 and 08 from the event times in §57.70. Require
identical value for the whole history and its two consecutive segments with the same discount curve.

### 57.41 BD-215 Carry one incident through emergency authority and covenant cure

Combine a storm, blocked outlet and covenant breach. Use only the allowed emergency set and compare acting
now with a delayed measurement. Reconcile water stocks, incident costs, cure deadline and continuation.
Advance the observation one day past the deadline. Detect unavailable cures and concealed obligations.
Repeat after a crash at the admission boundary.

Compare the last lawful emergency action and first unauthorized action from the same pre-incident state.

Replay the emergency with an expired delegation. An action still technically feasible cannot reach the
ledger under that delegation.

Enumerate the tiny contingent decision tree. Compare the value of waiting net of measurement cost and of
forfeiting any cure that expires during the delay.

### 57.42 BD-216 Reconcile recovered materials with service and attribute claims

Pass a mixed load through right-sizing, a binding baler, two-scale scrap settlement and organics
diversion. Reconcile residue, water and cash with material versions and dated credit rules. Substitute a
stale pack and double-claim a retired attribute. Test a zero-price residual fraction. Preserve local work
when upstream parity or submission is withheld.

Hand-reconcile a bale with tare at both scales and costly residue. Attribute ownership may differ from
custody.

Reverse one scale correction after settlement. Verify the affected attribute cannot be sold twice through
a second outlet.

Apply separate conservation equations to mass and to serialized attributes. Include explicit losses,
outstanding claims and retirements. A balanced mass equation cannot prove eligibility.

### 57.43 BD-217 Audit a cross-border catchment after an ownership or permit change

Compare a US and Canadian catchment before and after a permit event. Rebuild owner relationships,
time-dependent vehicle-legal paths, gas observations and correlated regional life. Measure false and
missed links on the sampled frame. Inject a false merge, a route restriction and a remote observation from
the wrong epoch. Neither a catalogue row nor an event may certify capacity or legal clearance.

Check a time-zone crossing, renamed subsidiary and missed link. Include hard negatives in the review
frame.

Close a border link partway through a trip. Rebuild reachable supply at the effective time without
changing earlier evidence.

Estimate linkage error against the sampled frame with the design weights. Keep unsampled strata
unidentified. Compare correlated and independent shocks with equal marginals.

### 57.44 BD-218 Reconcile a municipal bid to public cost and rates

Run the residential rate journey over the full term. Compare in-house, franchise and open-market service
on the same basis. Reconcile revenue requirement, determinant forecast, clause dates and remedies to
consolidated cost. Perturb demand, escalator timing and contamination. Plant prohibited price information
and correlated proxies. Require the market wall to deny the affected comparison.

Shift escalation across renewal. A zero billing determinant must expose the unresolved allocation.

Reintroduce a barred signal under a second column name and through a derived feature. Identify the
affected published comparison.

Independently discount the dated cash schedule. Reconcile the rate solution back to required revenue at
the same horizon, residual value and rounding basis.

### 57.45 BD-219 Test tenant isolation and cash attribution on shared routes

Replay two compartmentalized operators with shared trucks and distinct customer tokens. Reconcile
proposed, billed, reversed, collected and incremental net amounts. Compare naive, exposure-aware and
negative-control estimates under a known assignment. Test tenant substitution, late credit, changed
evaluator and revoked consent. Stop the affected claims and keep synthetic drills runnable after a missed
sample.

Follow a disputed invoice through partial credit and late collection. Match incremental amounts to the
exposure period.

Use the same native id in two tenants. Verify absent cross-tenant rows in counts, failure details, caches
and downloadable reports.

Construct connected components of the shared-truck exposure graph. Test the assignment design by
enumerating allowed reallocations on a tiny case. A single connected block is no independent replication.

### 57.46 BD-220 Reconcile post-exit liabilities under a joint physical shock

Run a site through settlement, gas capture, leachate storage and a delayed incident. Fund a lawful exit
and compare with concealment and abandonment. Reconcile physical requirements, provision, collateral and
assurance independently. Change one storm cluster and observe the downstream treatment requirement. Test a
shared facility outage and verify each consequence enters consolidated value once.

Check the first overflow after an outlet closes. Preserve mass, remedy date and cash schedule through
ownership transfer.

Move a discharge into the next scoring horizon. Check physical carry, accrued liability and cash timing
independently.

Trace one joint shock through a common event tree. Check conditional losses against branch probabilities
and avoid summing separate worst cases as though simultaneous.

### 57.47 BD-221 Replay accounting changes through the labelled boundary stub

Reconcile the same operating events on both accounting bases across one pack effective date and one
estimate change. Exercise the labelled external stub, interrupt only its own Worker after acceptance and
retry from the recorded outcome. Compare covenant timing, cash and receipt identities. Reject stale pack
and duplicate occurrence. Stub outcomes cannot attest to real posting.

Contrast an estimate revision and a prior-period correction on identical cash flows. Reopen both sides of
the pack change.

Return an ambiguous result after acceptance. Require status resolution or explicit unknown outcome before
any second attempt to post.

Reconcile opening balance plus signed movements to closing balance per account and period. A zero net
trial balance cannot clear offsetting classification errors.

### 57.48 BD-222 Run the five-season company through both agent projections

Run levels 1–12 with sealed evaluation, portable policy and real CLI calls.
Compare the authorized MCP projection on identical requests, exact decimal values, typed flags and errors.
Make the agent select a measurement and a contingent intervention. Compare frontier, evidence impact and
benchmark with the same untouched baseline. A missing projection or failed cap must produce an explicit
withdrawal and working retained path.

Compare omitted fields, explicit zero and a quantity above the safe integer range across projections.
Match action authority too.

Inject a timeout after admission on one projection. Read back on the other with the same authority and
check exactly one action.

Enumerate a small feasible frontier. Reject a dominated choice under identical constraints and verify a
widened uncertainty interval never creates unsupported dominance.

Exercise both dimensions of §55. Run a Year for each of FL-1 through FL-5 with its own Charter,
roles and mandates. Across the suite require Dispatch, Cell, Commercial, Franchise and Airspace
at their §42 horizons. Reconcile the Year to the longer commitments and the separate LiabilityTail
evaluator. A single company run in five seasons cannot stand in for the five companies.

- FL-1 loses its own disposal outlet. Keep serving its collection contracts or account for the breach.
- FL-2 changes the last placement date. Reconcile gas rights, aftercare and assurance through closure.
- FL-3 loses its purchased slot. Buy another feasible slot or refuse the schedule. Never dispatch
  a counterparty's assets or earn that party's margin.
- FL-4 loses billable volume. Reconcile rates and reserves to public cost under all three §4.4 options.
- FL-5 loses a buyer. Rebalance recovered grades, inventory, rejects, freight and external receipts.

For each case replay the retained alternative and trace the first changed decision to its witness,
the owner's cash or service objective and a lasting state change. Remove one company and one season
in separate mutations. Neither incomplete run qualifies.

### 57.49 BD-223 Audit prospective forecast scoring after public release

Replay the externally anchored top-100 tape on its dated release. Count missing targets and unmatched
identities, show scores by registration vintage and preserve the original denominator. Plant a late
timestamp and a retrospective substitution. This review reports the score without a threshold or any
effect on milestone admission.

Score a split site, unresolved identity and late target. Preserve every original registration and its
resolution mapping.

Remove a hard-to-score market after publication. A subset score must identify the original missing members
and cannot replace the frozen result.

Report coverage and conditional loss together. Bound unresolved binary outcomes once as all misses and
once as all hits without assigning invented labels.

### 57.50 BD-224 Stress the capital portfolio through the read-only cockpit

Replay a portfolio under an acquisition remedy, outage, funding constraint and simultaneous physical
stress. Reconcile public obligations, rights and assurance to the consolidated downside frontier. Apply
the recorded hazardous-scope decision. Compare the cockpit to each underlying envelope. Deny an attempted
write and repeat under a withdrawal. No screen may certify legal clearance.

Cross the borrowing limit by one monetary unit. Explain the first excluded investment and bind each
display to its receipt.

Withdraw one displayed financing option and exercise a saved link. Stale cockpit state must fail closed
before it can influence a new decision.

Solve a tiny constrained portfolio by enumeration. Compare selected downside and feasibility with the
exact frontier including mutually exclusive remedies.

In FL-6 swap remaining life across site tiers while holding total airspace fixed. Price the lost
access and deferred investment per tier, apply the remedy and test the wall against the withdrawn
owner's observations. The portfolio average cannot substitute for a site decision.

In FL-7 operate an admitted non-hazardous asset through a Cell decision. Leave the adjacent
hazardous asset at Node or Catalogue under the default scope. Retain permitted observations,
refuse operations there and check the still-usable non-hazardous option after each failed cap.
Require a separate recorded scope decision before exercising any expanded role.

### 57.51 BD-225 Re-evaluate a learned intervention after a held-out incident

Compare the trained and unchanged policies on unseen shared-route blocks. Replay advanced flight-school
interventions through organics, C&D and a battery fire. Reconcile throughput, contamination, interruption,
cleanup and delayed demand. Separate training selection from the final estimate. A placebo intervention
must not generate lift and a breached safety constraint must prevent promotion.

Keep a single unsafe route visible despite lower average cost elsewhere. Identify the missed intervention.

Reuse a training block under a renamed route. Reject the overlap before inspecting lift and keep the
evaluation set sealed.

Use paired held-out block differences and the registered uncertainty rule. Count assignments independently
of trips. If the design lacks support, retain the unresolved verdict.

### 57.52 BD-226 Reproduce the complete company decision from customer to posted books

Start with the original service occurrence. Carry its material passport, constituent liability, ownership
transfers, beneficial-use decision and circular public value to the consolidated transformation network.
Replay five seasons through a pinned external accounting Worker. Match all three posting answers, totals
and receipts to signed workpapers. Refuse a wrong pin or lost occurrence. Verify the independent workpaper
path on recorded bridge failure and deny all posted-book claims in that state.

Split a service occurrence across two destinations, transfer title mid-period and return one fraction.
Trace the final statement to both physical records.

Interrupt posting after external acceptance. Recover by occurrence id. Compare the workpaper fallback
against the same physical history and flag ambiguous external outcomes.

Check per-occurrence double-entry residuals and physical flows before consolidation. Reverse traversal
from every posted line must reach the exact authorized source set with no orphan or double use.

### 57.53 BD-227 Make the F3 verdict and risk curve independent of row order

In fwaste-ingest's evaluate_f3_gate_twin_01, validate 20 unique nonblank IDs and sort by the exact
UTF-8 market ID before parsing pairs, drawing positions or emitting ordered fallback lists. Define indexes
by the u64 remainder before converting to an array index. Preserve both kill policies, all 190 point
comparisons, the 200 market resamples, seed 0x00F3000120261203, sorted indices 9 and 190 (zero based),
inclusive limits, empty and abstaining markets, and the GHGRP-only comparator. Do not retry a borderline
sample. A stable diagnostic alone confers no publication authority.

Use IDs 01 through 20, ranks 1 through 20 and life intervals [4+3i,6+3i] years for zero-based i. Exchange
the first four adjacent pairs of intervals and reverse the baseline. Mark the last six markets MI holdouts.
Four wrong out of 190 used to yield 3/58 versus 9/182 after moving the last row to the front. Require
3/58 in both and the same fallback bytes. Test all 20 rotations, 190 swaps, random shuffles, an empty
market, equal ranks, touching endpoints, duplicate IDs, a missing holdout and recovery from valid input.

Sort determined pairs by descending interval separation alone. Extend each quartile through the final
equal-margin pair and coalesce repeated endpoints. On two groups of ten with five ranks exchanged across
groups, require one point at 100/190 coverage and 25/100 wrong. Vary outcome labels at fixed eligibility
and margins. The selected sets must remain identical. Preserve old reports as historical artifacts.

### 57.54 BD-228 Bind a regional claim to its predeclared roster and holdout

At the review boundary, bind a versioned, independently timestamped pre-label commitment to canonical
market IDs, membership and order, state and publishing flags, source vintage, MI or NC holdout identity,
eligibility rule, cut, catchment and geometry digests, and the predictor and baseline definitions. Bind the
fixed-width index rule, seed, draw schedule digest, replicate count, quantile convention and kill policy.
Before labels arrive, bind the realized intervals, typed empties, unmatched counts, baseline values,
units, bases and as-of source cells by stable ID. Use the canonical ID sequence independent of file
order. Reject a one-endpoint edit even if every ID, input date and algorithm definition still agrees.
Held-out ranks arrive separately. Check the original receipt against a trusted earlier cut before joining
by exact ID. Never derive the expected receipt from the candidate being verified.

Keep raw file digests distinct from the permutation-invariant semantic digest. Export all 190 dispositions,
typed empties, retained unknowns, realized draws, bounds and applicable fallback for offline review. An
unbound local evaluation is diagnostic only. Exercise a valid dated join and reject a renamed, swapped,
missing or repeated identity, a false holdout flag, changed geometry, a changed draw, late authorization,
or a label present at freeze time. Restore the original bundle and replay without the author store.
On missing evidence withhold the claim, use the registered refusal and next action, retain prior versions
for inspection and never convert a protocol failure to a scientific failure or a passing cap.

### 57.55 BD-229 Replay the market bootstrap from exact pair multiplicities

Build the reference on the same canonical roster and tie policy as the candidate. For each draw of 20
IDs let c be the multiplicities. Give each distinct pair i < j weight c[i] times c[j]. The denominator
must equal (400 minus the sum of squared counts) divided by two. Skip same-ID copies. Keep the frozen
190 for point coverage. Compute agreement over determined copies and wrong order over all distinct-ID
copies, with the specified zero-denominator behavior. Compare integer counts before rounding every
replicate. The two occurrences can be chosen independently in exactly that many ways.

Compare the plain double loop and cached table on five families (four inversions, a single tie class,
missing estimates, tied ranks and all empty), 20 rotations each and every single swap of the first.
Require all 58,000 replicate triples, both quantiles and normalized report bytes to agree. Include an
all-one-ID draw. Benchmark only this change in alternating order on one native worker with warmup,
100 samples, peak memory, revision and compiler flags. Target p50/p95/p99 ratios at most 0.8/0.9/1.0.
Allow one 250 ms comparison with 8 MiB extra memory per diagnostic. On mismatch, overrun or no native
benefit keep the direct loop, retain the first divergent draw and report the negative result.

### 57.56 BD-230 Count the exact bootstrap law for clustered and disjoint reversals

Construct two all-determinate rankings of 20 markets with exactly four errors. Reverse four disjoint
adjacent pairs in one. In the other move the first market past the next four. Treat the markets as the
sampling units. Both fixtures have 186 correct of 190 but the dependence differs.

Count all length-20 strings with replacement using integer masses. For each added ID with c copies among
u existing positions multiply by C(u+c,c), add C(c,2) to duplicates and count products across error edges.
Retain the hub count through its last leaf. Divide errors by 190 minus duplicates, or use zero if empty.
Check total mass 20^20 and the first value with cumulative mass at least 95%. Expect 1/20 for the matching
and 1/15 for the star. Compare every histogram bin to brute force on two through six markets. Reject an
unsupported graph, an indeterminate comparison or an inconsistent error count. Preserve a zero-error case.

This offline diagnostic tests the inference implementation. It must never override the registered 200
draws or claim field coverage. Stop at 25,000 states per layer or five seconds, report unavailability and
keep the gate unchanged. Verify that identical error counts do not erase sensitivity to shared markets.

### 57.57 BD-231 Compare Texas review choices by distinct disagreements reached

Use the tracked P02-SB-landfill-identification/tx_joined.csv at the 20261130T2200Z cut with SHA-256
789a0ab334809e4ea82fa148a4265b13a75405b3e392603dc554227d6c24a8a4. Keep open A/B rows without a shared
permit. Check unique facility IDs and positive state remainder s. Reconstruct g in short tons as
(capacity_t minus g_cum_t_asof) / 0.90718474. Keep two negative records visible for mandatory review.
For the other 52 count a distinct disagreement only when the two signed differences have opposite signs.
There are 172 among 1,326 comparisons. This is site QA, separate from the regional sample.
The negative rows are 1007276 and 1007894. The gap order begins 1006538, 1002514, 1003044.
Verify the unique optimal triple 1002514, 1006465, 1006817 by ID as well as by edge count.

With one, two and three additional equal-cost reviews, compare largest absolute relative gaps, static
degree, greedy new incident edges and enumeration. Tie by ascending ID. Reconcile bit unions with direct
edge membership. Expect gap reach 2/24/26 and optima 22/42/60. Check 22,100 triples and their unique winner.
Test duplicates, missing values, ties, permutation, overlap and stale digest. Cap at 64 eligible sites,
three choices, 25,000 subsets per budget, 100 ms and 4 MiB working storage for the search. On exhaustion
or mixed costs omit the optional recommendation and optimality claim. Keep all rows in their source
population. Touching an edge proves neither resolution nor monetary value.

### 57.58 BD-232 Certify the smallest review cover and stress its stability

Sort the nonnegative Texas balances by reconstructed remainder, state remainder, then ID. A longest
nondecreasing subsequence on state remainder leaves no reversals. Return its complement and a partition
by longest subsequence length ending at each site. Members of one part must disagree pairwise, so at most
one can remain unreviewed. A separate checker must verify every edge is hit and every part is a clique,
with complete unique membership. Expect 21 independent sites and 31 covering all 172 disagreements.
Reject a forged witness, an omitted endpoint and a duplicate. Compare against all subsets on tiny tied
and disconnected examples, including no conflicts.

Widen each balance independently by 0, 5, 10 and 20 percent. Count only strict opposite separations of
both intervals. Preserve the original cohort, mandatory negatives and original three choices. Also
re-optimize at each width under the same search limits. Expect 172/116/87/48 certain conflicts and
60/58/56/40 reached by the original optimum. At ten percent the gap rule reaches 24. These widths are
stress assumptions. Withdraw the certificate on changed inputs or incomplete verification.
Recompute the first choice at each width. At 5% and 10%, 1002514 and 1006465 tie. At 20%, 1006465
alone wins with 15. A cached nominal winner cannot satisfy this test.

### 57.59 BD-233 Replay a near-threshold ranking through both cap policies

Run the real mirror evaluator and offline verifier on the same sealed roster, then permute the serialized
rows and compare normalized evidence and fallback digests. Retain distinct raw file digests. Independently
recompute all 190 pair dispositions, each resample's denominator and wrong count, indices 9 and 190,
and every equal-margin endpoint. Test the four-error matching, four-error star, one large tie group,
a genuine pass, the narrow-trigger non-kill and the publishing-state fallback. Reopen a prior receipt.

Change only an ID, holdout date, geometry digest or schedule. Reject before publication and recover by
restoring the pin. Check both supported and withdrawn queries. Distinguish an invalid run from a valid
scientific miss. A diagnostic exact tail or speedup must never promote the result. Compare the held-out
pilot separately from synthetic fixtures. Fail on a drifted cap decision even if totals are identical.

### 57.60 BD-234 Check that a Texas evidence review cannot displace an active decision

Rebuild the Texas subset from the pinned join, reproduce all edge sets, the three review choices and
the lower and upper witnesses in a second reader. Mutate a permit, row order, digest, cost, negative
balance and one-to-many identity. Reject stale witnesses, retain unknowns and restore a valid cut.
Check the California pilot still replays and that no site was filtered from either source population.

Insert a high-volume reversal with no live decision beside real acceptance, liability and capital tasks.
The diagnostic must never displace any active task, duplicate evidence credit, or change the published
ranking. Preserve R07 net EVSI, regret and heuristic tiers and GATE-TWIN-06's nine negative sites plus
the 70 lb/cy case in the top 20. The two retained Texas negatives are a different cohort. On timeout
withdraw the extra view and compare the incumbent queue byte for byte.

### 57.61 BD-235 Price a decision-changing lifetime observation on the E124 card

Recompute the E124 decision independently from 100,000 short tons yearly for five years, price 45,
variable cost 5, density 0.40 st/cy, displaced contribution 32 per cy and rate 7%. For integer life t
from 8 to 20 and d=100/107, N(t) is four million times the sum of d^k for k=1..5 minus forty million
times d^t. Compare the actual quote endpoints. In each feasible report cell minimize the maximum of
accept regret max(0,−N) or reject regret max(0,N) over its years, then take the worst cell. Retain exact
fractions and enclose cents outwards. These are deterministic loss bounds, never expected savings.
Use an independent arbitrary-precision oracle. Year 20 exceeds a single i128 fraction. A checked or
factored implementation must handle the standard profile, enclose the exact endpoints and refuse
unsupported precision without silently rounding to a decision or adding an unapproved dependency.

Enumerate all 14 cuts after years 7..20. Only the cut after 13 matches a perfect observation. Require
worst regret about $6,064,030 without information, $888,100 with a ±1 year report, $1,902,949 with ±2
and no benefit at ±6. Include every feasible integer report even outside the life set. Price a duplicate
at zero incremental gain. Test zero rate, no flip, a tie, infeasible and unsupported bounds and changed
density. A mixed-sign cell cannot authorize an action. Keep the original quote indeterminate with no
action, λ uncertified and the human approval boundary intact.

### 57.62 BD-236 Value complementary measurements and stop paying for duplicates

Include the empty portfolio. Enumerate feasible signals jointly over shared latent states before seeing
any outcome. Charge acquisition, delay and disruption once. Compare net reduction in worst regret without
inventing probabilities. Prefer fewer purchases on ties, then stable IDs. A dominated report, missing
authority, unsupported error model or nonpositive net improvement must never trigger a purchase.

Challenge a greedy planner on all 169 combinations of E124 integer life 8..20 and common bias −6..6.
One instrument reports life plus bias and a calibration reports bias. Either report alone leaves the
full worst regret because at least one cell still spans both endpoints. Together they identify life and
reduce residual regret to zero. With a $1,000 cost per signal, choose neither with budget one and the pair
with budget two. A cloned reading adds no information. Test a joint cost equal to the full reduction,
a stale calibration and a second density state that invalidates the apparent separating threshold.

The example is a diagnostic alongside the required survey, scale recalibration and composition audit.
Retain the joint density latent and no-purchase option. Bound the small search to two purchases, 1,024
cells, 100 ms, 4 MiB extra storage and one attempt. On exhaustion disclose unavailability, retain the
quote and do not suggest a purchase. Require independent exhaustive verification of every cell.

### 57.63 BD-237 Challenge the measurement planner on fresh worlds and stale evidence

Replay E124 and a density-sensitive counterexample through the quote, measurement and evidence-impact
surfaces. Match exact cut, signal, cost and regret tables. Include the biased-instrument pair, duplicate
lineage, a useless measurement, changed vintage and unsupported signal. Verify old cuts reproduce and
only affected decisions change. Keep the Texas review heuristic out of acceptance economics.

Freeze the policy, loss horizon, costs, one-sided method and sample size before observation. Derive n
from measured paired pilot variance including pilot uncertainty. Under ADR-GYM-14 seal fresh blocks per
principal family, assign lifetime α_i = 0.05/[i(i+1)] predictably and also enforce the registered lower
bound. Reject a revealed block reused under a renamed policy or account (FWASTE-REF-614). No optional
stopping on fixed-sample bounds. Test survey, scale and composition choices
with a two-measurement budget and joint density uncertainty. Compare realized loss against annual survey
on the same at least 200 held-out worlds. Require paired improvement LB95 above zero at the registered
sample size and no purchase where nothing changes the decision. Never count the 169 diagnostic states
as held-out worlds. Check response to an expired authorization, missing world, duplicate world, leaked
future observation and exhaustion. Recover with the sealed inputs. On a failed cap record planner
withdrawal and verify the quote and manual evidence path still work.

### 57.64 BD-238 Separate the E124 break-even price from a profitable counteroffer

The closed-form CLI and the site's WebAssembly engine share the quote. A customer offered a cent that
only breaks even must never be told that every admissible state earns money. Keep D.6's first price
with worst net present value ≥ 0. Compute the first price with worst net present value > 0 separately.
Check both prices and each predecessor against the unrounded worst case. Use checked amounts in the
declared currency quantum. Refuse unsupported precision or overflow with an actionable explanation.

Use the supplied E124 profile, 100,000 short tons each year for five years, cost $5/st, density
0.40 st/cy, displaced contribution $32/cy and life 8–20 years. At zero rate $84.99 loses $5,000,
$85.00 ties and $85.01 earns $5,000. At 7% both prices are $61.78. Test the adjacent cents.
At zero rate with density 0.40–0.80 and price $70, lifetime cannot resolve the choice. Identify the
controlling dimension. Omit missing roots and unsupported cost rankings. Keep the recommendation
empty on an indeterminate card, the shadow value uncertified and all eight claims false.
Rebuild the site engine through the pinned toolchain. Keep the browser and CLI on one calculation.

Verify the other side of the band as well. The highest price guaranteeing a loss is strictly below
the best-case break-even price. The UI must never label the tie a loss. Test the shared URL, static
render, interactive dial, map edges, display advice and the CLI against the same decimals. A rounded
life threshold is for display only. If the admissible lifetime is constant, or the only root is an
endpoint with a tie on one side, do not promise a separating measurement.

For price p, variable cost c, term n, density d, displacement v per cy and life T, compare
(p − c) d Σ[k=1..n] (1+r)^(T−k) with n v. All cancelled factors are positive. Use exact comparisons
in the reference. A one-year contract with T = 1 at 7% and d = 0.40 still ties at $85.00. Rounding
the two present values separately can lose this equality. Test T = 0, r = 0, the refusal at v = 0
and the longest supported term. A bound that includes zero proves neither strict sign. Report no
strict loss price if none exists on the positive cent grid. Recheck the verdict at the suggested price.

### 57.65 BD-239 Enumerate the smallest paid stop that forces a second dump

The collection team needs a counterexample to average-cost pricing before the season works.
Implement a tiny independent reference under tests/e2e. Use exact time, money and mass, a commercial
truck, one mandatory pickup, one optional pickup and a named gate and cell. Start and end empty.
Enumerate both stop orders and every allowed dump position. Test equality at payload, then add a
single scale quantum. A load may never exceed either the declared legal or volume limit. Require
an actual unload before returning to the depot. Retain the route, arrival, service, wait, disposal,
crew, fee, measured tickets, cell debit and net external contribution for each feasible alternative.

Compare serving the proposed stop with leaving the original service intact. Change the detour,
close the gate a minute early and change only an internal transfer price. Expose the first infeasible
leg and the option to decline. Replay the selected movements through the custody and occurrence
code. Verify zero micrograms of unexplained mass and no duplicate credit on retry. Keep this tiny
case synthetic and read-only. BD-073 must replay it against the production insertion witness. BD-207
must use the same inputs with real resource constraints. Retire any stand-in calculations from the
agent path. Keep the independent enumerator as a test oracle.

Make KA-WST-22 and 24 concrete. At 08:00 leave the yard for two accounts at one address, ten
minutes away. The 8.850 st mandatory stop takes 15 minutes. The $38 lift adds 0.150 st and five
minutes. Each stop is indivisible. A trip from the address to the gate takes 20 minutes, unloading
five and a return to the address or yard 20. An unload must finish by 09:40 inclusive. The crew
can return by 10:00. Test 9 st payload and 32 cy at 0.30 st/cy in the truck. Debit the cell at
0.50 st/cy. Charge $60/st of external cost once and $110/hour of genuinely incremental time.
Exclude internal prices from the consolidated comparison. Keep other service and revenue fixed.

The additional contribution is 38 − 9 − 110 Δminutes/60 dollars. The five-minute insertion earns
$19.8333 to four decimals. At 20 extra minutes it loses $7.6667. Raise mandatory mass by 0.001 st
in both alternatives. Either order now needs a second dump, adding 45 minutes to the five and
losing $62.6667. At 09:39 neither order can finish unloading. Lower the volume limit separately.
Verify that at most one fee is earned and only on service. Compare exact differences before display
rounding. These synthetic inputs fix a regression test. No truck, market or wage claim follows.

### 57.66 BD-240 Rebuild the public site from a known set of inputs

The public site at franken-waste.com uses both the decision engine and a separate machine engine.
Start with an empty build output and no ignored assets. Account for the locked Bun packages, Rust
toolchain, wasm target, generated engine, machine JavaScript and Wasm, pictures, aerial tiles and
terrain. Bind inputs and outputs to their digests and source revisions. Use the approved build shim
with one job. Do not link any sibling engine into a FrankenWaste crate. Distinguish the level-map
fallback from the fully illustrated site. Make each missing prerequisite actionable before writing.

Run the actual web build, link check and offline browser smoke. A missing landfill.js, wrong
companion Wasm, old decision engine or unknown data file must be caught. Allow only public federal
records from the authorized extractor under web/data. Exclude state, FOIA, licensed, atlas and
operator bytes including metadata, filenames and logs. Verify a representative displayed result
against its input. Produce local release evidence without uploading or deploying anything.

Run the documented commands on a clean checkout with no sibling. Diagnose both missing engines.
Then admit a known source or verified artifact for each engine. Record the external landfill build's
source tree, Cargo.lock, compiler, wasm-bindgen and optimizer versions as well as the generated
landfill.js and landfill.wasm. Check a crossed pair and the generated flight table. Run the native
known answers, Bun tests, link scan and Chrome smoke against the rebuilt pages. Distinguish a failed
performance limit from wrong numbers. For the existing deployment compare served module digests
with the candidate and retain a separate result. A matching page title cannot establish parity.

### 57.67 BD-241 Reopen a saved private atlas with its matching reader

Keep the trusted reader revision and its dependencies with the private edition's restore instructions.
The capacity check binds evaluator bytes. A change in texas_review.py can invalidate a saved reader
even if all study inputs match. Require atlas_release verification under the approved revision before
display. Select code independently of the data. Never execute scripts supplied by an untrusted archive.

Exercise the old reader on the old edition, the changed reader on that edition, and both readers on
a new candidate. Check the expected version mismatch, then restore using the original pair. Reconcile
all study pins, selection digest, edition warning and the two capacity reports. Change one saved link,
input and reader separately. Withhold the stale view and name the safe recovery path. Use an isolated
root with no network, keep both editions, and ensure the real installed selection never changes.

Reproduce the 16-view release and the two capacity pages from the preceding 14 views. Keep each
input pin separate from the rendered release digest. Force a failure before confirmation, verify
both snapshots and restore the last confirmed selection. Test a mismatched receipt and a change
between verification and use. In the truck study open, close and reopen the day ledger. Wait for
the disclosure's actual render event before checking all 100 rows against the schedule. Exercise
an empty day and an interrupted day as well. A delayed render can look like zero loads. A truly
missing booking must still fail. Compare the source results and Chrome independently of page text.

### 57.68 BD-242 Rehearse a public rebuild and private rollback in isolation

Reuse the website smoke and capacity audit. On separate clean roots, compare the public quote with
the CLI at zero and seven percent. Check the strict cent, tie, ranges and no-claim flags. Refuse a
stale engine. Run the private audit at the same time, perturb its reader and reopen the original
edition. A public build must be independent of the private tree. Introduce a synthetic forbidden
record with a unique marker. Require refusal before release and scan permitted outputs and logs for
the marker. Repeat with no private tree present. No restricted records go to the build worker.

Require the same generated page and public input identities in the two builds after excluding only
declared build metadata. Withhold release if the build consumed an untracked sibling checkout. The
two release outcomes must be independently reportable. A public failure cannot invalidate a verified
private archive. A private mismatch cannot be remedied by copying data into the public build.
Record only approved public digests outside the private compartment. Verify the release evidence
against an independently supplied expected digest, never one read from the artifact under test.

### 57.69 Compare forecasts on a common outcome

BD-016 must use a single comparison rule in the leaderboard and monitor. Freeze the allowable baseline,
target identity, support, vintage, observation cut, horizon, scoring rule and parameters before release.
Match one eligible forecast to one eligible baseline on the same outcome and resolution. Preserve
unmatched, ambiguous and censored registrations with reasons. A revision must not change an earlier
answer. Never use insertion order, average incompatible units or substitute a different observed value.

Use a point forecast of 110 against an observation of 100, with baseline 100. For absolute error the
excess is +10. Add baseline 130 at the same vintage. One reader used to return −20 while another
returned +10. Reverse registration order, replay and export the bundle. Both readers must expose the
ambiguity identically. A baseline scored against 150 instead must never create a −40 win. Check a
pre-registration cut, corrections, exact ties, loss near the display quantum and a zero-probability
event. Log eligible counts, resolution identity, comparison exclusions and paired loss under ADR-VER-04.
Keep the local sequence witness insufficient for public prospective claims.

Preview, registration, commit and retry must agree on a canonical payload, authority and cut.
Distinguish publication, retrieval and admission, including a timestamp after the requested cut.
Do not confuse a synthetic future calendar with a witnessed real release. Test changed evidence at
the same pathname. A bad plan digest must produce 539 with a fresh preview action. Do not leak
credentials or allow a rejected plan to create a store. A valid registration after recovery must
still appear exactly once in the exported census.

Use the same world, estimand, subject, outcome period, evidence cut, purpose, publication rule,
resolution source and vintage policy. Require a common realized vintage and observation. Match
score families, quantile grids and interval levels numerically. Test 100 against 100.00, split
vintages, mixed units, an added duplicate on either side and an unrelated arrival. A many-to-one
join must never increase the sample. Retain the comparison denominator and every omitted reason.
Compare the mean to the monitor threshold before rounding. Never discard an infinite loss to
manufacture a finite win or let incompatible comparisons produce one headline number.

### 57.70 Count each cash flow once across the opening and closing cuts

Use the post-event state at H. A payment at 0 has unit discount, an opening balance has no flow and
the second segment of a replay cannot repeat a payment at the split. BD-119 and BD-103 must compare
an unsplit history with cuts at 0, before the last payment and at the payment. Repeat the financing
and nominal/real cases. Under enterprise value exclude financing flows, cash and debt from operating
value. Under equity count distributions less contributions plus residual equity. Borrowing alone
cannot create value. The legacy net-debt calculation in PX-WST-46 is a negative control.

BD-119b and BD-103b independently compute the survey and recovery cases at zero and 7% real.
At zero rate the $200,000 survey earns $300,000 net if timely and loses $200,000 if late. The incident
costs $50,000 to recover or $200,000 to shut down at t = 0. A concealed breach remains ineligible.
Drop or double the opening payment in separate negative tests. Reconcile exact dated contributions
and the final comparison through the runner, with input digests and decisions under ADR-VER-04.

For OR-WST-07 each density state has probability one half. The $1M early build is paid at year
one, the $3M stockout in the low state at year two. A survey at time zero reports at 0.5 or 1.5.
Without a timely signal the same action must apply in both states. Early beats late at both rates.
At 7% the timely survey saves $500,000/1.07 before its cost, or $267,289.72 net to the cent.
The late survey still loses $200,000. A decision that knows the state before the report fails
even if the implied cash is arithmetically correct. The incident ranking is rate invariant.

### 57.71 Test the checks that support a dated record or a documented command

Run the applicable checker on its actual input and on isolated mutations. Test each field at the
unit level. Reorder unrelated records, remove a required one and substitute an unrelated signed
record. Check the result and the exact failing field end to end. Keep ADR-VER-04 step logs and
ADR-VER-05 evidence. A synthetic pass tests the checker only. Never manufacture an owner's signature,
transmit a request, execute an example against a live tenant or alter the record to pass the test.

- BD-010a compares the commands in both files with the `sh check` blocks run by xtask. Account for
  every other example by role, inputs, expected exit and registered test. Check the ingest workspace
  as well as the main one. Test a broken untagged example, a missing asset and an expected refusal.
  Use isolated, authorized fixtures for state changes. Never run arbitrary prose as shell commands.
- BD-026 tests all twelve architecture and decision combinations. Catch one omitted combination,
  an unjustified budget and a disabled decision counted as a win. Retain the superseded decision.
- BD-136a verifies both dated outcomes privately. Test an unsigned record, a revoked grant and a
  response presented as a receipt. Publish no tenant material, including paths and identifying hashes.
- BD-152 runs `python3 -I tests/e2e/bd-152/check.py` offline. Preserve the original filing and the
  missing cross-reference for UA-FA-WM-03. Resolve it only on verified upstream evidence or an
  explicit §0.5 disposition. A new annotation cannot retroactively change the filed bytes.
- BD-162 withdraws each of the three required inputs in turn. Confirm that an early operating role
  is removed and the permitted catalogue result remains readable. Record the actual cap outcome.

The registered end-to-end checks belong to the records. Use the documentation check and BD-201
for the docs and filing, BD-213 for the paired reviews, and BD-224 for the scope decision. Keep
an individual checker runnable before its companion. A later companion run cannot supply an earlier
signature or postpone a deadline. Apply the dated-record exception in ADR-VER-05 until BD-028 and
BD-021 close, then require the independent rerun. Never put a private record into a public bundle.

### 57.72 Reconcile the M1 matrix with the modules that run it

BD-025 must enumerate the active assignment for every K.5 row at M0, including lettered cases,
revision, units, module, executable entry point or outstanding provider and date. BD-114 checks the
same inventory against the actual M1 run in both directions. At the December 23 review 80 numbered
and lettered known answers belonged to M1. Only 16 active rows had runner declarations. Recompute
these counts from the register. A declaration without an execution and an independently verified
result is missing evidence. Also require the three accounting cases, the first five exact oracles
and the refusal exercise for each registered verb. Keep these denominators separate.

Run the early water cases through BD-087's capping inputs before the full BD-086 gate. BD-123
supplies the index path before the municipal workflow. BD-124 supplies the internal price change
for BD-150's local fold before the Worker bridge. Use the real modules in the admitted workspaces.
Rerun those cases in their later suites. An early case gives no credit for a later gate.

Withhold one executable, substitute the M0 smoke selection, omit a lettered revision and replay
the same case twice under two labels. Reject each incomplete run even if every selected case passes.
Show missing, duplicate, refused, passed and verified ids with the responsible module and the first
divergent value. Keep the California mismatch visible. A missed mandatory case cannot be averaged
away by other successes. Exercise the clean runner and offline verifier with ADR-VER-04 logs.
