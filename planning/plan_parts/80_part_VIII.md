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
  - the seven main crates (`xtask`, `fwaste-wire`, `-core`, `-ledger`, `-runtime`, `-sealer`, `-verify`, `-cli`);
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

### 56.2 Critical paths

1. **Data path.** BD-000 (week 1) → BD-001 → BD-002 → BD-040 → BD-041 → BD-042 → BD-043 → BD-120 → BD-047
   (GATE-TWIN-01, M1 exit). Any slip in BD-000 costs data that cannot be recovered.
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
- "Done when" names a gate, a KA or a refusal test that `fwaste-gaterun` can run and `fwaste-verify` can check.
  Nothing else closes a bead.
- The table is a DAG. `xtask check-beads` verifies acyclicity and that every bead has a consumer or a gate before the
  table is converted to `br` issues.
- Conversion to `br` copies each row with its section text, so a bead stands alone without this document. That
  conversion is the first post-plan step (§0.4).
- Idea-wizard items IW-01..15 appear as beads tagged `(IW-nn)`. Beads added in v1.2 from the external deep review
  are tagged `(v1.2 <review id>)`.
- After v1.2 the table is generated from `registries/beads.toml` by the registry compiler (§60.3).

### 57.2 Week 1 and M0

| Bead | Title | Depends on | Done when |
|---|---|---|---|
| BD-000 | Day-1 `wget --warc` of the enumerated list (HH/TT tables with row counts, LMOP + history, EIP RY2024, EFOM, RIMOM, SWIS, ECHO); SHA-256 manifest anchored externally (signed tag or RFC 3161) | — | GATE-DATA-01: manifest complete, timestamps ≤ 2026-12-31 |
| BD-001 | Mirror binary: CAS snapshot writer (URL, headers, SHA-256, tier, parser, `valid_from`/`known_from`) | BD-000 | BD-000 WARCs import into the CAS; one source re-reads byte-identically |
| BD-002 | Federal at-risk mirror run: GHGRP HH/TT 2010–2023, `pub_dim_facility`, LMOP + history, ECHO, SWIS weekly | BD-001 | Mirror run lands in the CAS and repeats weekly; the BD-000 manifest remains the GATE-DATA-01 record |
| BD-003 | `DatasetRights` per release and use + rights lint over every store (v1.2 A17) | BD-001 | REF-250 and REF-252 refusal tests pass; GATE-TWIN-09 rights (M0 arm) |
| BD-004 | Endpoint and semantic sentinels; typed fetch status; quarantine (IW-15; v1.2 A18) | BD-001 | Planted schema drift quarantined with REF-254; a transport failure is never read as absence (REF-256) |
| BD-005 | Dialect rules with fixtures (SWIS UTF-16LE, NPRI cp1252, BC longitude, GA placeholders, closure years, IN truncation, GHGRP duplicate rows) | BD-001 | GATE-DATA-03 |
| BD-006 | Restore drill and payload expiry (v1.2 R10/A15) | BD-001, BD-004 | GATE-DATA-05 (M0) |
| BD-006b | Semantic drift fixtures (v1.2 A18; split from BD-006 in bead review) | BD-001, BD-004 | GATE-DATA-04 (M1) |
| BD-007 | Review bundle: claim ledger, hashes, acquisition instructions, parser versions, join records, commands, expected outputs, correction history (v1.2 R01) | BD-024, BD-043 | GATE-REPRO-01 (M1) |
| BD-008 | Registry compiler: `registries/*.toml`, generated tables, `fwaste-verify plan check` (v1.2 R03) | BD-010, BD-021 | GATE-REG-01 |
| BD-009 | Dependency qualification matrix in `franken-stack.lock`; `forbid(unsafe_code)` and native-boundary inventory; dsr job registration (v1.2 A21/A23) | BD-010, BD-017 | GATE-SUB-QUAL-01, GATE-SUB-SAFE-01 |
| BD-010 | `xtask` allowlists by milestone (crates, verbs, dependencies) | — | GATE-SCOPE-01 check runs on the dsr-registered runner |
| BD-010a | Project `AGENTS.md` and `README.md` for implementation agents: build, fmt, clippy and test commands; `br`/`bv` workflow; e2e log schema; process-signal rule (added in bead polishing) | BD-010 | `xtask check-agents-md`: every command the files name runs green on a clean checkout |
| BD-011 | `fwaste-wire`: `FMT-ENV-1` envelope; decimal-string exact values; `NoClaimFlags` with a hand-written `false` serializer (v1.2 A02/A03) | BD-010 | Compile-fail test for setting a flag true; golden `false` literals; `true`/`null` rejected |
| BD-012 | `fwaste-core`: ids, `Qty` bases, `CustodyMass` µg with input-resolution quanta, `WasteTime`, `Money(i128)`, `PvMoney`, `ObjectiveConvention` (v1.2 A01/E01) | BD-011 | GATE-CORE-01 |
| BD-013 | Claim model: evidence classes, orthogonal knowledge status, set semantics and fusion rules, observation lineage, verification level (v1.2 A04–A06, R01) | BD-012 | GATE-CLAIM-01 |
| BD-014 | Refusal registry, exit codes, wording guards 490–497 | BD-012 | GATE-CORE-02, GATE-CORE-03 |
| BD-015 | `fwaste-ledger`: CAS, journal, occurrence and payload identity, crash protocol, census, semantic manifests, retention (v1.2 A09–A13, A15) | BD-012 | GATE-LEDGER-01 |
| BD-016 | Forecast registry (register before resolve) + time witness | BD-015 | Planted late registration refused; OPEN-FCST-1 default in force |
| BD-017 | `fwaste-runtime`: sole asupersync owner; subprocess supervision; `xtask check-stack-use` | BD-015 | GATE-SUB-ADMIT-01, GATE-SUB-STABLE-01 |
| BD-018 | Bitemporal as-known-at reads across stores | BD-015, BD-001 | GATE-DATA-02 harness passes on the M0 fixture |
| BD-020 | `fwaste-sealer`: own package, binary and OS user; seeds, truth, mark tables | BD-015 | GATE-SEAL-01 |
| BD-021 | `fwaste-verify` (std-only, offline): receipts, proofs, runner attestations, `GateRecord` checks (v1.2 A14) | BD-015 | GATE-VERIFY-01 (verifier arm) |
| BD-028 | `fwaste-gaterun`: registered commands only, clean checkouts, authenticated `GateRecord`s, KA runner, e2e and monitors; registered in dsr (v1.2 A14) | BD-021, BD-010 | GATE-VERIFY-01 (runner arm) |
| BD-029 | Conformance packs: units, claims, bitemporal, completeness, authority, admission, idempotence, uncertainty loss (v1.2 A25) | BD-012, BD-015, BD-018, BD-028 | GATE-CONF-01 (M1.5) |
| BD-022 | Bead-closure audit; `PassSelfVerified` handling | BD-021, BD-014 | GATE-VERIFY-02 |
| BD-023 | e2e harness and log schema (`tests/e2e/`) | BD-028, BD-030 | GATE-VERIFY-03 |
| BD-024 | KA register (Appendix K) as executable fixtures with revisions | BD-028 | KA-01/02/03, 60–66, 76 and 92 run; REF-538 test |
| BD-025 | KA-to-module matrix + ticket-to-verifier trace | BD-024, BD-027 | GATE-SCOPE-02 |
| BD-027 | Thin trace fixture: ticket → airspace debit → λ diagnostic → E124 card → receipt (replaced by M1 modules) | BD-012, BD-015, BD-021 | Trace replays and `fwaste-verify` re-checks its receipt |
| BD-084a | E124 card in closed form (KA-60..62, rev 2 set), λ marked uncertified, profile as an input file | BD-013, BD-027, BD-030, BD-024 | GATE-DECIDE-01 closed form (M0 arm) |
| BD-026 | Wedge chooser record: three architectures scored on four reference decisions; superseded verdict recorded (v1.2 R05) | BD-025 | GATE-WEDGE-01 decision recorded at M0 + 6 wk |
| BD-030 | `registries/verbs.toml` → generated CLI, schemas, `robot-docs` | BD-011, BD-012 | GATE-SURF-01 schema and parse arms |
| BD-031 | Bare `fwaste` triage + `fwaste doctor` | BD-030, BD-024 | GATE-SURF-01 triage and refusal-KA arms (triage ≤ 1 s on the M0 fixture) |
| BD-032 | `robot-docs`: tour, nouns, units, refusals, study | BD-030 | Every noun in §44.4 documented with units and verbs |
| BD-033 | Authz: action classes, worlds, mandates | BD-030, BD-015 | GATE-AUTH-01 |
| BD-040 | Identity spine: Site/Unit/RegRecord/LegalEntity/Event/Node; grades A/B/C/U | BD-002, BD-005, BD-012, BD-013 | GATE-TWIN-02 |
| BD-040b | Identity relations, geometry claims and candidate-independent identity evidence (v1.2 A16) | BD-040, BD-003 | GATE-TWIN-09 (M1) |
| BD-041 | Cumulative W(t) = hist ∪ annual with duplicate quarantine | BD-040, BD-014 | GATE-TWIN-07; KA-63 |
| BD-042 | QuantitySet compiler: members, intersections, contradictions, envelope staleness | BD-041 | KA-64/64b/64c/65 exact |
| BD-043 | TX (AS-187) and CA (SWIS, RDRS) adapters; MVC-0 cards | BD-042, BD-005 | KA-92 and KA-76 reproduce |
| BD-046 | Owner alias table with dated edges | BD-040 | C024 share reproduced on CA A/B sites |
| BD-050 | `wastedb` W0 packs (composition, bulk densities, paper/OCC, ferrous, PPI links) + sidecar | BD-012 | W0 packs build digest-equal twice; 6/6 negatives; sidecar ≤ 40% |
| BD-051 | FrankenSim pin + `matdb-pack` parity on the verification runner | BD-050, BD-055 | GATE-MAT-01 (M1) incl. bundle mutations; GATE-FSIM-DRIFT-W first pass; OPEN-MAT-2 closed, or its fail-closed default (no parity claims) recorded |
| BD-052 | W1 packs: LFG authority sets, species, FOD | BD-050, BD-080 | GATE-LFG-01 |
| BD-055 | `WasteMaterialBundle` binding; W0 composition with Other 2.9% and no renormalization (v1.2 A22/P09) | BD-050, BD-061 | GATE-MAT-03 (M1); REF-513 test |
| BD-152 | UA-FA-WM-01..18 filed as one suite ask set | — | Filed with cross-references to FD-FA-nn and UA-FA-n |
| BD-136a | Operator-data feasibility (WP-18; owner work): consent request out by 2027-01-15; consented sample with real join multiplicities by 2027-04-11 (v1.2 R06) | — | GATE-FIELD-02 checkpoints 1 and 2 recorded |

- **The CLI before the refusal gates (amended in implementation, 2026-12-01).** The generated CLI (BD-030) no
  longer waits for the refusal registry (BD-014) to close; it needs only the registry and its code table, which
  exist before that bead closes. Three of BD-014's closing arms need the generated CLI:
  - GATE-CORE-02's "every `cmd` action runs in a test";
  - GATE-CORE-02's "every registered verb has ≥ 1 refusal KA";
  - GATE-CORE-03's golden `false` literals through the CLI.

  With the CLI blocked on that closure, neither bead could close. BD-030 is therefore a closing prerequisite of
  BD-014 outside the blocking graph. An edge back would form a cycle through the WP-01 epic.

### 57.3 M1

| Bead | Title | Depends on | Done when |
|---|---|---|---|
| BD-044 | Contradiction work queue (IW-05) | BD-043 | GATE-TWIN-06 |
| BD-045 | Forecast tape: top-100 sets registered with an external timestamp | BD-043, BD-016, BD-140a | GATE-TWIN-03 registration (M1.5), timestamped before the first TX or MI release after M0 |
| BD-045b | Forecast tape: registered top-100 sets scored (split from BD-045 in bead review) | BD-045 | GATE-TWIN-03 scoring (M2), under its own record |
| BD-047 | F3 test: predeclared markets, holdout state, regional ranking | BD-043, BD-120, BD-140a | GATE-TWIN-01 |
| BD-060 | Parcels, custody movements, scale tickets, placements | BD-012, BD-015 | GATE-STREAM-01 on the M1 types |
| BD-061 | TransformationAccount: wet and carbon budgets | BD-060, BD-050, BD-024 | GATE-STREAM-03 |
| BD-062 | Truth composition vectors and DOC | BD-061 | GATE-STREAM-02 |
| BD-063 | Special-waste profiles and acceptance refusals | BD-060 | Acceptance refusals tested; `waste_acceptance_determination` stays false |
| BD-064 | Ticket-month quickstart (IW-04) | BD-060, BD-024 | GATE-STREAM-04 |
| BD-070 | Accounts, service agreements, executable clauses (IW-08) | BD-060, BD-024 | KA-35; GATE-CUST-02 |
| BD-071 | Revenue-assurance funnel + lift ledger (IW-01) | BD-070, BD-024, BD-014 | GATE-CUST-01, GATE-CUST-03 |
| BD-072 | Containers and service design | BD-070 | KA-24 exact |
| BD-073 | Route-days: T0 screen, T1 schedule witness, insertion | BD-072, BD-024 | GATE-ROUTE-01, GATE-ROUTE-02 |
| BD-074 | Route kernel cost and boundary timing | BD-073 | GATE-ROUTE-03, GATE-ROUTE-04 |
| BD-075 | Fleet: reliability, common shock, replacement EAC | BD-073, BD-024 | GATE-FLEET-01, GATE-FLEET-02 |
| BD-076 | Labour: driver tokens, qualifications, HOS pack | BD-073, BD-024 | GATE-LABOR-01, GATE-LABOR-02 |
| BD-077 | Pricing against `B-LDC`/`B-CUR`; churn | BD-071, BD-123, BD-024 | GATE-PRICE-01 |
| BD-080 | Landfill, cells, working face, cover; bucket ledger | BD-060, BD-024 | GATE-CELL-01 |
| BD-081 | Airspace ledger: envelope, settlement accounts, typed AUF | BD-080 | GATE-AIR-03 |
| BD-082 | AUF filter (TS-4) | BD-081, BD-024 | GATE-AIR-01 |
| BD-083 | `ShadowPriceVector` with rational dual certificate, one-sided sensitivities, HiGHS oracle (v1.2 E09/E10) | BD-081, BD-024 | GATE-AIR-05 (rev 2 KAs), GATE-AIR-06 |
| BD-083b | Marginal, finite-change and continuation values; piecewise capacity value; AUF representations (v1.2 E04/P05) | BD-083, BD-082, BD-014 | GATE-AIR-07 |
| BD-084 | E124 DecisionCard and `fwaste quote special` (IW-09) | BD-083, BD-033, BD-063, BD-030, BD-084a, BD-024, BD-071 | GATE-DECIDE-01 λ-certified (M1 arm) |
| BD-085 | LFG: FOD bands, collection claims, RNG attributes, VOI with delay | BD-052, BD-080, BD-041, BD-024 | GATE-LFG-02, GATE-LFG-03 |
| BD-086 | Leachate water balance | BD-080, BD-024 | GATE-LEACH-01 |
| BD-087 | Closure, post-closure, `LiabilityTail` | BD-081, BD-024 | GATE-CLOSE-01 |
| BD-088 | Obligations calendar and incident processes | BD-080 | GATE-OBL-01 |
| BD-090 | Transfer stations: trailer loads, fluid queue vs DES | BD-073, BD-080, BD-024 | GATE-XFER-01, GATE-XFER-02 |
| BD-091 | MRF slate, bottleneck, mass balance | BD-061, BD-024 | GATE-MRF-01 |
| BD-099 | `verbplan-v1` interpreter (ADR-GYM-18) | BD-030, BD-100 | BL-1a, BL-2, BL-7 and PX-WST-30 replay bitwise on 2 worlds; REF-601 test |
| BD-100 | Event kernel, seven clocks, `KernelCtl` | BD-015, BD-020 | Bitwise replay of a seeded kernel run |
| BD-101 | Analog-Vertical-01 world | BD-100, BD-064, BD-073, BD-081 | B-CUR runs one Commercial season; route-day ↔ airspace residual 0 µg; bitwise replay |
| BD-102 | Seasons, state-conditioned bridges with economic error bounds, full-event oracle (v1.2 E14) | BD-101 | Seasons and bridges replay bitwise; the full-event oracle runs on the 2-yr Cell and 13-wk Dispatch fixtures |
| BD-102b | Absorbing endpoints by level; post-landfill continuation (v1.2 E15) | BD-102, BD-087 | GATE-GYM-07 (M1.5) |
| BD-119 | Exact-oracle family OR-WST-01..05 (v1.2 E08) | BD-100, BD-020 | OR-WST-01..05 exact (M1) |
| BD-119b | Exact oracles OR-WST-06..08 (v1.2 E08; split from BD-119 in bead review) | BD-119 | OR-WST-06..08 exact (M1.5) |
| BD-103 | Score under `ObjectiveConvention`; joint continuation; value-error certification (v1.2 E01–E05) | BD-102, BD-087, BD-099, BD-104, BD-119 | GATE-GYM-04 on OR-WST-01..05 (M1); GATE-GYM-STOCK-01 |
| BD-103b | Arrival-tape coupling and bridge validation against the full-event oracle (split from BD-103 in bead review) | BD-103, BD-111, BD-119b | GATE-GYM-04 on OR-WST-06..08 (M1.5); GATE-GYM-05; GATE-GYM-06 |
| BD-104 | Baseline slate BL-1a..BL-7 with positive-baseline fixtures (v1.2 E06) | BD-101, BD-099 | Refuse-all, accept-all and funded closure each correctly best on one fixture; renaming invariant |
| BD-105 | Planted exploits PX-WST-01..40 and 46..50 with positive controls | BD-103, BD-070, BD-071, BD-075, BD-076, BD-085, BD-091, BD-122 | GATE-GYM-03 |
| BD-106 | Power from paired-difference variance; fresh blocks or reusable holdout; non-resettable α (v1.2 E33) | BD-103, BD-104 | GATE-GYM-POWER-01, GATE-GYM-MARK-01 |
| BD-107 | Season budgets from measured kernel cost | BD-102, BD-074, BD-103 | GATE-GYM-HORIZON-01 |
| BD-108 | Leakage control: threat model, per-world information budget, release coarsening (v1.2 E35) | BD-020, BD-103 | GATE-SEAL-02 |
| BD-109 | Flight school levels 1–6 (IW-03) | BD-104, BD-032, BD-075, BD-084, BD-090 | The reference policy passes each level and BL-6 fails it, with KA anchors |
| BD-110 | Policy diff (IW-07) | BD-103 | INV-GYM-3: decomposition sums exactly |
| BD-111 | Misspecification families sealed; attribute tapes stubbed (IW-11) | BD-101 | Families sealed; GATE-GYM-05 uses them |
| BD-113 | Journey J1 end to end | BD-071, BD-077, BD-083, BD-103, BD-110 | `tests/e2e/j1` passes; the KILL-WEDGE-SPLIT monitor reads 0 µg |
| BD-155 | Kill capability map: planted triggers, dependency-graph withdrawal, positive tasks (v1.2 R09) | BD-013, BD-113, BD-047, BD-026, BD-084, BD-118 | GATE-KILL-01 (M1.5) |
| BD-114 | M1 KA-matrix run | BD-024, BD-113 | GATE-SCOPE-03 |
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
| BD-123 | Baselines `B-LDC`/`B-CUR` and conditional limit prices | BD-120, BD-024 | GATE-MKT-04 |
| BD-124 | Internal transfer price invariance | BD-123 | GATE-MKT-03 |
| BD-135 | Read-only connectors: export drops; call-graph lint | BD-033 | GATE-FIELD-01 |
| BD-136 | `JoinReport` and decision-specific data contract from the consented sample (v1.2 R06) | BD-136a, BD-135, BD-064 | GATE-FIELD-02 M1 checkpoint; with no consented sample by M1, closes on the recorded KILL-WEDGE-DATA disposition |
| BD-146 | Analog-world generator (IW-13) | BD-043, BD-101 | GATE-TWIN-08 |
| BD-149 | World latents, nonanticipative `DecisionRule`, keyed `StreamKey` RNG, `ScenarioField` (v1.2 E11/E34/P30) | BD-100, BD-111 | GATE-WORLD-01 (M1) |
| BD-150 | Local accounting fold, covenant definitions, workpapers | BD-103 | Fold CPU < 10% of gym; KAT-W1 exact locally |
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
| BD-162 | Hazardous-scope review | BD-160 | GATE-SCOPE-HAZ-01 decision recorded |
| BD-153 | `fwaste-acctpack` and the FA bridge at a pin | BD-151, BD-150 | GATE-FA-01 |

### 57.6 Part IX first slices (v1.2)

| Bead | Title | Depends on | Done when |
|---|---|---|---|
| BD-170 | X12 decision frontier on the E124 card | BD-084, BD-116b, BD-024 | GATE-FRONTIER-01 (M2) |
| BD-171 | X01 intervention workbench | BD-110, BD-116b, BD-113 | GATE-BUNDLE-01 (M2) |
| BD-172 | X03 measurement planner | BD-116b, BD-044 | GATE-MEASURE-01 (M2) |
| BD-173 | X10 benchmark compiler | BD-149, BD-106 | GATE-BENCH-01 (M2) |
| BD-174 | A24 `ImpactOfEvidence` | BD-018, BD-042, BD-116b, BD-040b | GATE-IMPACT-01 (M2) |
| BD-175 | X02 reverse stress testing | BD-149, BD-118, BD-090 | GATE-STRESS-01 (M3) |
| BD-176 | X04 regional resilience and shortage certificates | BD-143, BD-148, BD-149 | GATE-RESIL-01 (M3) |
| BD-177 | X07 joint gas, water, settlement and cover control | BD-085b, BD-086b, BD-087c | GATE-COUPLE-01 (M3) |
| BD-178 | X08 public-service design | BD-127b | GATE-PUBLIC-01 (M3) |
| BD-179 | X09 learning program and P29 controlled experiments | BD-138, BD-172 | GATE-LEARN-01, GATE-EXPT-01 (M3) |
| BD-180 | X11 capital and assurance co-design; E37 capital-and-contract laboratory | BD-160, BD-087c, BD-171 | GATE-ASSURE-01, GATE-LAB-01 (M3) |
| BD-181 | E38 flight-school levels 13–15 | BD-109b, BD-171, BD-172 | GATE-CURRIC-01 (M3) |
| BD-182 | P25 organics and C&D process networks | BD-094, BD-054 | GATE-ORG-02 (M3) |
| BD-183 | P26 battery and fire controls | BD-091, BD-112b | GATE-FIRE-01 (M3) |
| BD-184 | P31 capacity-rights portfolio | BD-176 | GATE-RIGHTS-01 (M3) |
| BD-185 | X05 material passports and beneficial use | BD-182, BD-093, BD-055 | GATE-PASSPORT-01 (M4) |
| BD-186 | X06 constituent and liability propagation | BD-185 | GATE-CONTAM-01 (M4) |
| BD-187 | P28 whole-enterprise transformation network | BD-182, BD-185, BD-171 | GATE-NET-01 (M4) |
| BD-188 | E39 circular-materials and public-value frontier | BD-178, BD-187, BD-170 | GATE-PVF-01 (M4) |
