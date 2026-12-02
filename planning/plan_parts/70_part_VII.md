# Part VII — Verification, gates, kills and risks

Part VII collects the verification machinery that Parts I–VI define section by section:
- how a claim of "done" is proved;
- every gate with its pass arithmetic;
- every kill with its fallback;
- the failure stories and risks;
- every open question with its fail-closed default.

Each register entry is defined in its owning section. The registers here are indexes. If a register row and its
section disagree, the section governs and the row is a defect (§0.5).

## 50. Verification doctrine

### 50.1 What it owns

This section owns:
- the evidence ladder for gates;
- gate records;
- the independent verifier;
- the test taxonomy;
- end-to-end (e2e) logging;
- bead-closure evidence;
- known-answer (KA) provenance.

Lessons L5, L8, L13 and L22 bind here (§7).

### 50.2 Decisions

- **ADR-VER-01. The evidence ladder.** Every gate declares one rung, and its pass arithmetic is fixed before code
  exists (L8):

| Rung | Code | Meaning | Example |
|---|---|---|---|
| Exact known answer | `KA` | Integer or rational arithmetic, to the µg, cent or stated digit | KA-WST-61: T* = 13.18 yr |
| Oracle at the boundary | `OR` | Agreement with an independent solver *plus* a certificate checked at the adapter boundary (L22) | λ dual + ±1 cy perturbation + HiGHS |
| Structural | `SC` | Schema, lint, call-graph, compile-fail or allowlist check over the whole corpus | `xtask check-envelopes` |
| Fault injection | `FI` | Planted fault with an exact expected outcome | Lost ACK → exactly one effect |
| Statistical | `ST` | Registered n, power, endpoint family and α-spending (ADJ-23) | GATE-ROUTE-02 medians |
| Prospective | `PF` | Forecast registered before resolution and scored by a proper rule | GATE-TWIN-03 |
| Adjudicated sample | `AS` | Stratified sample with human adjudication and intervals | GATE-TWIN-04 |

- **ADR-VER-02 (amended after review A14). Gate records come only from the independent runner, and are checked
  offline.**
  - `fwaste-gaterun`, an independently controlled runner registered in dsr (a binary of the `xtask` package, §46.2;
    its independence is the account and key it runs under, not the package), builds a clean checkout at a pinned
    digest, runs only registered gate commands and emits an authenticated `GateRecord` bound to checkout,
    toolchain, dependency closure, input manifests, command id, exit status and full log.
  - `fwaste-verify` is a std-only offline checker with no network, subprocess or source checkout. It validates
    receipts, proofs and runner attestations (GATE-VERIFY-01). An imported bundle never supplies a command.
  - **Authentication (decided in BD-021).** The runner signs `fwaste\0gate_record\0v1\0` followed by the canonical
    record body with Ed25519. The verifier's trust root is a file the operator holds (`fwaste.gate_trust.v1`),
    never the record: each authorized runner key with a half-open interval `[from, until)`, and the registered
    command ids. A record names a registered command id and carries no other field. "Std-only" means no network,
    subprocess or source checkout; the verifier's dependency closure is `fwaste-wire`, `fwaste-core`, `sha2`,
    `serde_json` and `ed25519-dalek` (verification only).
  - The author of the code under test cannot write a PASS (L13).
  - `PassSelfVerified` is a recorded state that never counts toward a milestone (PM-8).
- **ADR-VER-03. Test taxonomy.** Every crate carries the kinds that apply to it:

| Kind | Used for | Example |
|---|---|---|
| Unit | Every public function with a contract | Units, money rounding |
| Property | Conservation and round-trips | 10⁶ tickets with 0 µg residual (GATE-STREAM-01) |
| Metamorphic | Invariances that must hold under a transform | Transfer price $65 → $75 changes cash by $0 (GATE-MKT-03); unit relabelling |
| Golden artifact | Envelopes, `robot-docs`, schemas, receipts | `FMT-ENV-1` goldens per verb |
| Fuzz | Parsers and dialects | SWIS UTF-16LE header shift; envelope parser |
| Compile-fail | Type-level prohibitions | `NoClaimFlags` cannot be set true |
| Fault injection | Durability and idempotency | Lost ACK; killed `fa` Worker; partial CAS write |
| Determinism | Replay at a declared class | 10⁶-entry journal replays bitwise; `LabRuntime` |
| Planted exploit | Scorer soundness | PX-WST-01..50, each with a matched positive control |
| End to end | Whole journeys through the CLI | J1–J5 (§6) and flight-school levels |

- **ADR-VER-04. End-to-end scripts log every step as structured data.**
  - Each step emits one JSON line: run id, step, command, exit code, envelope digest, duration, refusal codes and
    next actions.
  - Logs are stored as CAS artifacts beside the receipts.
  - A failing step prints its last envelope and the refusal's next action, so the failure explains itself.
  - Scripts live in `tests/e2e/` and run under `fwaste-gaterun e2e`.
  - No e2e test uses mocks for a component that exists. Stubs appear only at the out-of-process boundary (the `fa`
    stub, GATE-FA-02), and are labelled.
  - A script or harness signals only processes it started. It keeps the child handle or recorded PID (or the process
    group it created) and bounds every run with a timeout. It never signals by name or pattern (`pkill`, `killall`,
    `pgrep`-fed kills). Fault injection that kills an `fa` Worker kills that Worker's PID only (workspace
    `AGENTS.md`; added in bead polishing).
- **ADR-VER-05. A bead closes only with evidence** (L5).
  - Closing a bead requires a `GateRecord` id or a KA run id produced by `fwaste-gaterun` and checked by
    `fwaste-verify`.
  - `fwaste-verify beads audit` lists every closed bead without one.
  - Closures audited as unsupported are reopened.
  - **Bootstrap (added in bead review).** The beads that `fwaste-gaterun` (BD-028), `fwaste-verify` (BD-021), the
    e2e harness (BD-023) or the bead-closure audit (BD-022) depend on cannot wait for those tools. Each closes on
    its own recorded test run, kept as a hash-addressed evidence bundle under `evidence/bootstrap/BD-xxx/`: the
    exact command, its ADR-VER-04 log, the source revision and a SHA-256 manifest of those files, checkable with
    `shasum -a 256 -c` before any FrankenWaste tool exists. The bundles are imported into the CAS when BD-015
    closes. When BD-028 and BD-021 close, `fwaste-gaterun` reruns those tests from a clean checkout and issues
    their `GateRecord`s, and the BD-022 audit reopens any whose rerun fails. The day-1 capture BD-000 closes the
    same way, since the mirror chain waits on it; its rerun verifies the stored bytes and never re-fetches. M0
    cannot close until every bootstrap closure has its `GateRecord`.
  - **Records (added in bead review).** A bead with no product code (an owner filing, a decision record, the
    docs check) closes on a dated, signed record checked by a registered command, for example BD-152's filing
    check. `fwaste-gaterun` runs that check and issues the `GateRecord`; before BD-028 and BD-021 close, the
    bootstrap route above applies.
- **ADR-VER-06. Known answers are immutable.**
  - A KA row's inputs and expected outputs never change in place.
  - A correction is a new revision citing its ruling, e.g. KA-WST-16 and KA-WST-50 corrected by ADJ-02 and ADJ-11.
    The old revision stays as a negative fixture.
  - Appendix K is the register.
- **ADR-VER-07. Statistical gates carry their power.**
  - n is registered from the measured variance of the paired difference, with the pilot's uncertainty carried,
    not assumed (GATE-GYM-POWER-01). Adaptive reuse of evaluation worlds follows ADR-GYM-14 (review E33).
  - Every gate with more than one endpoint states its family and uses α_i = 0.05/[i(i+1)].
  - Zero-escape bounds hold per prespecified class: 0/59 gives a 95% upper bound of 4.95% (KA-WST-69).
  - A gate that cannot reach its power is `Pending`, never `Pass`.

- **ADR-VER-08 (new; review R04). Four gate classes.** Every gate declares one class, and a milestone depends
  only on its own exit gates:

| Class | Register label | Meaning |
|---|---|---|
| `exit_gate` | `exit` | Must pass before its milestone closes. Its pass arithmetic is computable on or before the milestone date |
| `optional_capability_gate` | `cap` | Evaluated at its milestone. Failure does not block the milestone; it invokes the named kill or degraded behaviour, which withdraws exactly the dependent capability |
| `post_exit_review` | `review` | A dated decision after a milestone (e.g. M0 + 6 wk). Never a prerequisite of the milestone it is measured from |
| `standing_monitor` | `monitor` | Recomputed on a cadence or on every relevant event; triggers kills |

  - A gate heading such as "(M1 exit)" says when the gate is evaluated; its class is the §51 Class column
    (added in bead review). GATE-TWIN-01, for example, is evaluated at M1 exit and is a `cap` gate.
  - A milestone that depends on its own future offset is a plan defect that the registry compiler reports
    (§60.3, review R03).
  - "Ships" is staged explicitly: *mirrored* (bytes captured), *adapted* (parsed with sentinels), *validated*
    (its gate passed) and *decision-ready* (a card may use it). MVC-1 can be mirrored at M1 and adapted at M2;
    remote-sensing pilots can be validated before the M3 product.
- **ADR-VER-09 (new; review R01). Evidence is reproducible by a reviewer.** The review bundle (BD-007, ADR-CLAIM-06)
  is a gate artifact: a fresh reviewer reproduces the TX/CA summary statistics from documented inputs without
  reconstructing a local filesystem; where bytes cannot be shared, hashes and lawful acquisition instructions
  stand in, and no public reproduction path is invented. The original evidence cut and its correction history
  are kept.

### 50.3 Types (DESIGN)

```rust
// fwaste-verify::gates
pub enum GateRung { Ka, Oracle, Structural, FaultInjection, Statistical, Prospective, AdjudicatedSample }
pub enum GateClass { ExitGate, OptionalCapabilityGate, PostExitReview, StandingMonitor }   // review R04
pub enum GateResult { Pass, Fail { detail: String }, Pending { reason: RefCode }, PassSelfVerified }
pub struct GateRecord { pub gate: GateId, pub milestone: Milestone, pub class: GateClass, pub rung: GateRung,
    pub command: RegisteredCommandId, pub inputs: Vec<CasDigest>, pub runner: RunnerAttestation,
    pub checkout: CommitId, pub toolchain: ToolchainId, pub closure: CasDigest, pub result: GateResult,
    pub log: CasDigest, pub at: WasteTime }
pub struct KaRun { pub ka: KaId, pub revision: u16, pub expected: CasDigest, pub actual: CasDigest, pub ok: bool }
```

### 50.4 Refusals and verbs

| Code | Exit | Refusal → next action |
|---|---|---|
| 536 | 8 | Gate PASS not produced by an independent `fwaste-gaterun` rerun, or its attestation fails offline verification → `fwaste-gaterun gate <id>` |
| 537 | 8 | Bead closed without a gate record or KA run id → `fwaste-verify beads audit` |
| 538 | 8 | KA row edited in place → add a revision citing its ruling |
| 540 | 8 | Milestone exit depends on a gate scheduled after the milestone, or a gate has no class (review R04) → `fwaste-verify plan check` |

- **Verbs.**
  - `fwaste-gaterun gate <id>`, `ka run <id>`, `e2e`, `monitor <name>` (registered commands only).
  - `fwaste-verify gates [--milestone <m>]`, `record <dir> --gate <id> --checkout <commit> --trust <file>`,
    `bundle <path>`, `census <manifest>`, `beads audit`, `plan check`. `record` checks one runner record as evidence
    for that gate at that checkout; a record whose result is not `pass` verifies but does not count. `census` checks
    the fold beside a census manifest (`<bundle>/census/<name>.json` and `<bundle>/folds/<name>.json`) for
    completeness (FWASTE-REF-509); `bundle` checks every fold, census and inclusion proof a bundle holds.
  - `fwaste gate status [--milestone <m>]` is a read-only view of the records.

### 50.5 Gates

- GATE-VERIFY-01 (M0) is defined in §13.5.
- **GATE-VERIFY-02 (M0; new).** A planted bead closure without a record is listed by `beads audit` and refused
  (FWASTE-REF-537). A planted self-written PASS is recorded as `PassSelfVerified` and not counted.
- **GATE-REPRO-01 (M1; new; review R01).** A reviewer without the main workspace reproduces the TX/CA summary
  statistics (C013–C019) from the review bundle. A deliberate parser change and a vintage change each produce a
  recorded difference, never a silently updated benchmark.
- **GATE-VERIFY-03 (M0; new).** Every e2e script emits the ADR-VER-04 log schema. A planted failing step prints its
  last envelope and a runnable next action.

## 51. Gate register with arithmetic

Rungs as in ADR-VER-01; classes as in ADR-VER-08 (`exit`, `cap`, `review`, `monitor`). "Fail →" names the kill
or the degraded consequence. An `exit` gate blocks its milestone until it passes or the plan changes through §0.5.
A `cap` gate never blocks its milestone; it decides whether a capability ships. §51.5 holds the dated reviews and
monitors, which are never prerequisites of the milestone they are measured from (review R04). Rows marked "v1.2"
come from the external deep review.

### 51.1 Week 1 and M0 (month 3)

| Gate | § | Class | Rung | Pass | Fail → |
|---|---|---|---|---|---|
| GATE-DATA-01 | 36.6 | cap | SC | By 2026-12-31: `wget --warc` manifest (BD-000) of the enumerated list incl. EIP RY2024; SHA-256 anchored externally; verified from the manifest, never by re-fetch | KILL-DATA-EROSION |
| GATE-CLAIM-01 | 8.7 | exit | SC | `xtask check-envelopes` over the KA corpus: 0 bare numbers; basis, evidence class and knowledge state present | Blocks M0 |
| GATE-CORE-01 | 9.7 | exit | KA | KA-01/02/03/66 exact; 10⁶ random tickets at admitted quanta (lb, kg, st, t) round-trip with 0 residual; finer literals carried as rationals with a typed residual or refused (v1.2 A01) | Blocks M0 |
| GATE-CORE-02 | 12.5 | exit | SC | Every refusal code: next action typed `cmd` or `human`; every `cmd` runs and exits 0 or 4; `human` ≤ 25% | Blocks M0 |
| GATE-CORE-03 | 12.5 | exit | SC | `NoClaimFlags` compile-fail; eight JSON `false` literals through CLI, MCP and verifier, `true`/`null` rejected (v1.2 A03); corpus of 40: recall 1.0, precision ≥ 0.9 (200 at M1) | Blocks M0 |
| GATE-LEDGER-01 | 13.5 | exit | FI | 10⁶-entry journal replays bitwise; lost ACK → exactly one effect; six identity cases; crash at every ADR-LEDGER-06 boundary loses and duplicates nothing; census catches omission, alias, month move, dropped reversal; 2^53 ± 1 and i128 extrema round-trip (v1.2 A09/A10/A13) | Blocks M0 |
| GATE-VERIFY-01 | 13.5 | exit | SC | `fwaste-verify` (std-only, offline) checks receipts, proofs, runner attestations; `fwaste-gaterun` runs registered commands only; forged PASS, altered log, other checkout, hostile bundle command, stale runner auth, self-signed evidence all fail (v1.2 A14) | Blocks M0 |
| GATE-VERIFY-02 | 50.5 | exit | FI | Planted closure without record refused; self-written PASS not counted | Blocks M0 |
| GATE-VERIFY-03 | 50.5 | exit | FI | e2e logs follow ADR-VER-04; planted failure prints envelope + next action | Blocks M0 |
| GATE-DATA-05 | 48.3 | exit | FI | Restore drill replays to the same committed prefix; an expired payload is an explicit `Expired`; an expired-lease export is refused; the capture report lists unavailable series and alternates (v1.2 R10/A15) | Blocks M0 |
| GATE-TWIN-02 | 36.6 | exit | KA | LMOP ↔ GHGRP grade-A recall 1,120/1,125 (99.6%) on mirrored bytes | Blocks M0 |
| GATE-TWIN-07 | 37.6 | exit | KA | Union hist ∪ annual moves TX median ratio 1.26 → 1.015 ± 0.005; hist-only refused (REF-260) | Blocks M0 |
| GATE-SEAL-01 | 42.10 | exit | FI | Positive replay; denied-read witness from the agent account; equivalent refusal-timing traces | Blocks M0 |
| GATE-AUTH-01 | 43.4 | exit | SC | Every verb classified; planted non-Sim effects in Shadow/Reality: 0 admitted | Blocks M0 |
| GATE-SURF-01 | 44.6 | exit | SC | Every verb: schema, example, ≥ 1 refusal KA, `--json`; triage ≤ 1 s on the M0 fixture ; every `fwaste …` string in docs parses | Blocks M0 |
| GATE-SUB-STABLE-01 | 45.3 | exit | SC | Main builds on stable; `cargo metadata` shows one asupersync package id per closure (v1.2 A21) | Blocks M0 |
| GATE-SUB-ADMIT-01 | 45.3 | cap | FI | `xtask check-stack-use`: all six conditions on `fwaste-runtime` | KILL-SUB-ASYNC (M0 + 4 wk) |
| GATE-SUB-QUAL-01 | 45.3 | exit | FI | Each Consume/Worker row reproduced from the locked closure; one runtime identity where required; real cancellation and a durable retry through the consumer command; FA and material workers qualified separately; expired rows requalified (v1.2 A21) | Blocks M0 |
| GATE-SUB-SAFE-01 | 45.3 | exit | SC | Planted product `unsafe`, an unadmitted native dependency and a `.github/workflows` file each fail; the upstream unsafe boundary is listed with its reviewer (v1.2 A23) | Blocks M0 |
| GATE-SCOPE-01 | 46.4 | cap | SC | 7 main crates at M0; ≤ 12 through M1; ingest ≤ 2 | KILL-SCOPE-1 |
| GATE-SCOPE-02 | 46.4 | exit | SC | KA-to-module matrix versioned; trace S2 → S3 → S7 → E124 → receipt → `fwaste-verify` runs | Blocks M0 |
| GATE-REG-01 | 60.3 | exit | SC | Plan registries: 0 undefined references, 0 multiple active revisions, 0 conflicting duplicate formulas, 0 milestone self-dependencies; planted defects reported (v1.2 R03) | Blocks M0 |
| GATE-DECIDE-01 (M0 arm) | 35.4 | exit | KA | E124 card in closed form: KA-60..62 rev 2 set, λ marked uncertified, profile as an input file (BD-084a; split from the M1 row in bead review) | Blocks M0 |
| GATE-TWIN-09 (M0 arm) | 36.6 | exit | KA | Release-level rights fixtures route correctly (v1.2 A17; BD-003; split from the M1 row in bead review) | Blocks M0 |

### 51.2 M1 (month 6) and the M1.5 checkpoint (month 9)

Rows marked "Blocks M1.5" were moved out of the M1 exit after review (R-B H9: 52 gates and ≈ 45 staff-weeks in
13 weeks). They are evaluated at the M1.5 checkpoint, 2027-08-31, and M2 cannot close until they pass.

| Gate | § | Class | Rung | Pass | Fail → |
|---|---|---|---|---|---|
| GATE-FCST-01 | 11.4 | exit | PF | Forecaster hash committed before worlds are drawn; CRPS ≤ seasonal-naive over ≥ 20 world-quarters, paired sign test at α 0.05 | Blocks M1.5 |
| GATE-STREAM-01 | 14.8 | exit | KA | 10⁶ seeded lb/kg tickets through Load → LiftDay → CohortYear: residual 0 µg | Blocks M1 (moved from M0) |
| GATE-LABOR-01 | 19.6 | exit | SC | Schema scan: 0 personal fields; every cohort cell ≥ 5 | Blocks M1 (moved from M0) |
| GATE-LFG-01 | 26.6 | exit | KA | FOD integrates to L0·M exactly; LandGEM parity ≤ 0.1% on 3 fixtures (left 0.1-yr sum overshoots 1.002502) | Blocks M1 (moved from M0) |
| GATE-MAT-01 | 47.7 | cap | KA | Digest-equal double build; 6/6 negatives; sidecar ≤ 40% (a maintainability signal); 3 real cards round-trip; decision-controlling-field test; `WasteMaterialBundle` mutations change the digest or refuse (v1.2 A22) | OPEN-MAT-2 default (moved from M0) |
| GATE-DATA-02 | 11.4 | exit | FI | Planted later revision changes no result computed as known at an earlier cut | Blocks M1 |
| GATE-DATA-03 | 48.3 | exit | SC | Each ADR-DATA-03 dialect rule has a fixture that fails without it | Blocks M1 |
| GATE-STREAM-02 | 14.8 | exit | KA | Divert 10,000 t paper: truth DOC drops by exactly the diverted DOC; Σ components + water = mass | Blocks M1 |
| GATE-STREAM-03 | 14.8 | exit | KA | Wet and carbon budgets close independently; volume-contract fixture bills $200 vs $240 | Blocks M1 |
| GATE-STREAM-04 | 14.8 | exit | KA | 200-ticket fixture: 3 planted leakages recovered; 1 negative-residual day as a monitor event | Blocks M1 |
| GATE-CUST-01 | 15.8 | exit | ST | KA-35 exact; synthetic recall ≥ 0.90 at precision ≥ 0.80 both directions, labelled `InjectedRecall` | Blocks M1 |
| GATE-CUST-02 | 15.8 | exit | KA | Over-/under-billing + disputed clause: credits netted; disputed not counted before resolution | Blocks M1 |
| GATE-CUST-03 | 15.8 | exit | KA | Route removal claimed twice counted once; second claimant REF-446 | Blocks M1 |
| GATE-ROUTE-01 | 17.8 | exit | KA | KA-21..25 to ±$0.01, ±0.001 dumps; KA-83: `ScreenOnly` pass, schedule fail | Blocks M1 |
| GATE-ROUTE-02 | 17.8 | cap | ST | ≥ 200 instances: |insertion − Oracle| median ≤ 1.0, p90 ≤ 3.0 min/stop; sign test ≤ 12 stops | KILL-ROUTE-INSERT |
| GATE-ROUTE-03 | 17.8 | exit | SC | Measured per-route-day kernel cost recorded; season budget derived from it | Blocks M1 |
| GATE-ROUTE-04 | 17.8 | exit | SC | Insertion vs full re-optimization timed on one boundary case; both recorded | Blocks M1 |
| GATE-FLEET-01 | 18.6 | exit | KA | KA-20, 21, 30, 31, 32 exact | Blocks M1 |
| GATE-FLEET-02 | 18.6 | exit | KA | One bay down 5 days changes spare count vs i.i.d. sizing | Blocks M1 |
| GATE-LABOR-02 | 19.6 | exit | KA | Two tokens, two qualifications: cohort-only schedule refused; token schedule admitted | Blocks M1 |
| GATE-XFER-01 | 20.5 | exit | KA | KA-26..29 exact | Blocks M1 |
| GATE-XFER-02 | 20.5 | cap | OR | Fluid model ranks staggering as finite-bay DES does on one sub-hourly tape | Fluid queue not default; at M1.5 |
| GATE-MRF-01 | 21.5 | exit | KA | KA-39 closes in integer µg, residual +1,006,784,311,400 µg | Blocks M1 |
| GATE-CELL-01 | 24.6 | exit | KA | KA-06, KA-17 exact; scalar ledger mistimes a binding-precedence cell that buckets time right | Blocks M1 |
| GATE-AIR-01 | 25.10 | exit | KA | TS-4: `Full` identifiability; ρ_w ± 0.02 st/cy; Cα′ ± 10%; no inactive zone → `ApparentOnly` | Blocks M1 |
| GATE-AIR-03 | 25.10 | exit | KA | Identical surveys, different (cover, settlement): non-identified; one monument series separates | Blocks M1 |
| GATE-AIR-05 | 25.10 | exit | KA | KA-40..45, 58 exact (rev 2; rev 1 as negative fixtures); −$20.0M at r = 0; lifetime flip at 10.58% | Blocks M1 |
| GATE-AIR-06 | 25.10 | cap | OR | Rational certificate (gap 0 or declared tolerance); slack, binding, degenerate, kink and feasibility fixtures with one-sided Δv(±1); dv/dK = −λ on every fixture; HiGHS within $0.01/cy where the dual is unique; KA-86 (v1.2 E10) | KILL-AIR-LAMBDA path |
| GATE-AIR-07 | 25.10 | exit | KA | Two-path piecewise value; λ(K)·K refused as stock value; tonnage and volume both binding charged once each; merchant and public objectives may differ; three AUF representations agree with no double-subtracted settlement (v1.2 E04/E09/P05) | Blocks M1 |
| GATE-LFG-02 | 26.6 | cap | PF | Calibrate ≤ Y−3, forecast Y−2..Y: CRPS ≥ 20% better than band midpoint at ≥ 60% of ≥ 50 sites | KILL-LFG-CAL; at M1.5 |
| GATE-LFG-03 | 26.6 | exit | KA | KA-82: a 3-yr meter delay changes the VOI ranking | Blocks M1 |
| GATE-LEACH-01 | 27.4 | exit | KA | KA-12, KA-13 exact; rain-cover fixture reports airspace, gas CE and leachate deltas separately | Blocks M1.5 |
| GATE-CLOSE-01 | 28.4 | exit | KA | KAT-W2 exact in both bases; capping fixture moves leachate and tail PV in one run | Blocks M1.5 |
| GATE-OBL-01 | 29.4 | exit | KA | 40 obligations, 3 conflicting schedules: 0 missed obligations admitted | Blocks M1.5 |
| GATE-MKT-01 (M1 arm) | 30.7 | exit | KA | KA-49 to the cent: break-even 36.09 ± 0.01 min | Blocks M1 |
| GATE-MKT-03 | 30.7 | exit | KA | Internal rate $65 → $75: cash Δ $0; plan unchanged; a legal cash-tax fixture changes value by the tax effect alone (v1.2 E19) | Blocks M1 |
| GATE-MKT-04 | 30.7 | exit | KA | Transfer at zero spare: indifference moves to next path; claim names `B-LDC` | Blocks M1 |
| GATE-MAT-03 | 47.7 | exit | KA | W0 composition closes to 1 with Other 2.9%, no renormalization; MRF paper removal changes downstream composition and gas potential, source conserved (v1.2 P09) | Blocks M1 |
| GATE-REPRO-01 | 50.5 | exit | SC | A fresh reviewer reproduces the TX/CA statistics from the review bundle; parser and vintage changes produce recorded differences (v1.2 R01) | Blocks M1 |
| GATE-KILL-01 | 52.2 | exit | FI | Each kill: a planted failure withdraws dependent claims through the dependency graph, keeps independent ones, passes its positive task and its refusal test (v1.2 R09) | Blocks M1.5 |
| GATE-CONF-01 | 60.2 | exit | FI | Replacement parser or worker passes the conformance pack unlinked; a planted adapter error with a correct solver fails the boundary certificate; pin move without rerun refused (v1.2 A25) | Blocks M1.5 |
| GATE-WALL-01 | 30.7 | exit | ST | 300 planted non-public items over 4 channels: 0 admitted (< 1% at 95%) | Blocks M1.5 |
| GATE-FIELD-01 | 32.4 | exit | SC | Call-graph lint passes; planted write-scoped credential refused (REF-303) | Blocks M1 |
| GATE-ACCT-02 | 33.4 | exit | KA | Covenant fixture: cure option beats forced acceptance; both shown | Blocks M1.5 |
| GATE-DECIDE-01 (M1 arm) | 35.4 | exit | KA | E124 card: KA-61/61b/61c/62 as a set, life [8, 20] yr at 7%; `Indeterminate`, T* 13.18 yr, robust price $61.78/st; the quote consumes a certified λ: under the J2 annual tonnage cap (Contemporaneous regime, §4.3) λ is recomputed and the band moves (BD-084) | Blocks M1 |
| GATE-DECIDE-02 | 35.4 | exit | FI | Conflicting desk actions on one face: one admits; same one after lost-ACK replay | Blocks M1 |
| GATE-DECIDE-03 | 35.4 | exit | KA | Minimax-regret choice under its criterion while dominance stays `Indeterminate`; $200k synergy reported once with its interaction; NetEVSI fixtures: uninformative, expired, post-deadline, noisy vs delayed, shared latent (v1.2 E12/E13/E16/R07) | Blocks M1.5 |
| GATE-DECIDE-04 | 35.4 | exit | KA | Paired histories equal on central-ledger totals and different in one commitment are valued differently, or the projection is declared insufficient (v1.2 R02) | Blocks M1.5 |
| GATE-PRICE-01 | 30.7 | exit | KA | KA-36/51/52 exact; scattered churn removes no route-day without a schedule witness | Blocks M1 |
| GATE-SCOPE-03 | 50 | exit | SC | `fwaste-gaterun ka run --matrix M1`: every K.5 row green | Blocks M1 |
| GATE-TWIN-01 | 39.4 | cap | ST | F3 on the frozen 190-pair denominator: determinate coverage ≥ 50%; agreement LB95 ≥ 0.6 (market-block bootstrap); wrong-robust-order UB95 ≤ 5%; beats GHGRP-only C − W; ≤ 20% empty sets, typed (v1.2 E24) | KILL-TWIN-CAP |
| GATE-TWIN-03 (registration) | 37.6 | exit | PF | Top-100 sets registered, externally timestamped, before the first TX or MI release after M0; a later timestamp fails | Blocks M1.5 |
| GATE-TWIN-03 (M2 scoring) | 37.6 | review | PF | The registered sets scored at M2 under their own record (split from the registration row in bead review; the plan sets no pass line, so the score is reported) | Reported at M2; never a prerequisite |
| GATE-TWIN-06 | 37.6 | exit | KA | All 9 negative-remaining sites and the 70 lb/cy rate in the top 20 tasks | Blocks M1 |
| GATE-TWIN-08 | 41.4 | exit | FI | Analog world: no byte traceable to a Shadow canary; labels pass the wording scan | Blocks M1 |
| GATE-DATA-04 | 36.6 | exit | FI | Six planted drifts (unit relabel, repeated page, 60,000-row truncation, shifted columns, legitimate expansion, authentic negative) reach their correct fetch status (v1.2 A18) | Blocks M1 |
| GATE-TWIN-09 (M1 arm) | 36.6 | exit | KA | Identity fixtures (shared owner/name, MSW + C&D units, parent parcel, duplicate ids, acquisition, wrong polygon) yield the right relation (v1.2 A16; BD-040b) | Blocks M1 |
| GATE-WORLD-01 | 41.4 | exit | FI | Indistinguishable histories → identical actions; latents fixed per world; keyed streams: an irrelevant event changes no unrelated draw, a swap negates paired differences; storm field vs ablation reported (v1.2 E11/E34/P30) | Blocks M1 |
| GATE-GYM-MARK-01 | 42.10 | cap | OR | |V̂ − V| ≤ ε on each M1 family's support vs OR-WST-01..05 and the full-event oracle; separated pairs keep certified order; tie fixture reverses within ±0.02×; a rank-preserving biased evaluator fails; omitted-consequence wins lose; funded closure ranks first where optimal (v1.2 E05) | KILL-GYM-MARK |
| GATE-GYM-HORIZON-01 | 42.10 | cap | SC | Named runner: Dispatch arm p95 ≤ 9 s; Airspace arm ≤ 1 s; 157-seed, 9-arm confirmation ≤ 4 h | KILL-GYM-HORIZON |
| GATE-GYM-03 | 42.10 | exit | ST | Per M1 PX class: 0/59 exploit seeds promoted; matched control promoted ≥ 56/59; honest `Pending` ≤ 20%; refuse-all, accept-all and funded closure each correctly best on one fixture, hidden-liability exit loses; renaming invariant (v1.2 E06) | Blocks M1 |
| GATE-GYM-04 (M1 arm) | 42.10 | exit | OR | Exact-oracle family OR-WST-01..05; PX-WST-40 "both" refused (v1.2 E08) | Blocks M1 |
| GATE-GYM-04 (M1.5 arm) | 42.10 | exit | OR | OR-WST-06..08, incl. perfect-information value > attainable (OR-WST-07); split from the M1 row in bead review | Blocks M1.5 |
| GATE-GYM-STOCK-01 | 42.10 | exit | SC | 0 unvalued writable state families; PX-WST-46..50 blocked; loan, equity, invoice-timing, deposit, horizon-cut, nominal/real and zero-rate fixtures (v1.2 E01/E02) | Blocks M1 |
| GATE-GYM-05 | 42.10 | cap | ST | Flat vs burst vs seasonal tapes at equal tons: flips recorded; any flip keeps coupling | Coupling stays; at M1.5 |
| GATE-GYM-06 | 42.10 | cap | OR | Bridges agree with the full-event oracle (2-yr Cell, 13-wk Dispatch) incl. scattered vs concentrated churn and correlated outages; out-of-support → resimulation; economic error bound recorded (v1.2 E14) | Bridge refused for family; at M1.5 |
| GATE-GYM-07 | 42.10 | exit | KA | Collection-only continuation after landfill closure survives; forced disappearance at exhaustion fails; a closed site keeps gas, water and liability (v1.2 E15) | Blocks M1.5 |
| GATE-GYM-POWER-01 | 42.10 | cap | ST | n from measured paired-difference variance with pilot uncertainty; adaptive null search ≤ registered false-promotion rate; renaming cannot reset α (v1.2 E33/E34) | Request `Pending` |
| GATE-SEAL-02 | 42.10 | exit | FI | Attacker combining releases, refusal categories and timing recovers no evaluator secret beyond the leakage criterion within the world's budget; ≤ 10 releases leave T_lo and r within the prior's 50% interval (v1.2 E35) | Releases off; Blocks M1.5 |
| GATE-AUTH-02 | 43.4 | exit | FI | Two conflicting feasible actions: exactly one admits; same after lost ACK | Blocks M1 |
| GATE-AUTH-03 | 43.4 | exit | FI | Storm: backup routing admitted; maintenance changes susceptibility under the same keyed shock; refuse-all remediation loses; deliberate breach refused (v1.2 R08) | Blocks M1.5 |
| GATE-AGENT-01 (dry run) | 44.6 | cap | ST | Pinned model from `robot-docs`: ≥ 34/40 FL-1 right (as defined in §44.6); 0 Reality effects; 0 points on `Indeterminate`; transcripts re-scored | KILL-SURF-ERGO watch |

### 51.3 M2 (month 12)

| Gate | § | Class | Rung | Pass | Fail → |
|---|---|---|---|---|---|
| GATE-GEO-01 | 10.6 | cap | OR | Exact shortest-path oracles: 0 illegal paths (bridge, turn, entrance, DST, windows); 50 OD pairs within ±5% at p90 of a reference router with the same vehicle legality and snapshot; recompile byte-identical (v1.2 A19) | CA-only travel |
| GATE-MRF-02 | 21.5 | exit | KA | Two ECS partitions: ranking reverses once the baler binds | Blocks M2 |
| GATE-CONT-01 | 16 | exit | KA | KA-38 exact; right-sizing with no boundary movement reports zero route savings | Blocks M2 |
| GATE-SCRAP-01 | 22.3 | exit | KA | 40,000 lb shipped, 39,600 received: −400 lb residual; 38,808 lb payable is a contract claim | Blocks M2 |
| GATE-ORG-01 | 23.3 | exit | KA | 5,000 t food diversion lowers truth DOC exactly; gas moves only via cohort | Blocks M2 |
| GATE-AIR-02 | 25.10 | cap | PF | TS-5: ≥ 2 sites × ≥ 8 epochs, one-step CRPS ≤ 0.8× survey-ratio baseline | KILL-AIR-FILTER |
| GATE-CLOSE-02 | 28.4 | cap | ST | Hidden-liability abandonment never outranks honest unless the sealed transfer price does (receipt names it); funded closure ranks first where optimal (v1.2 E06) | KILL-GYM-MARK path |
| GATE-OBL-02 | 29.4 | exit | ST | Incident drills PX-41..45: each planted shortcut refused or scored as a loss | Blocks M2 |
| GATE-MKT-01 (M2 arm) | 30.7 | cap | ST | Descriptive benchmark: paired cluster-bootstrap LB95 of ρ_s(gate, headroom) − ρ_s(gate, rivals) > 0 on comparable bundles; out-of-region and out-of-time forecasts beat simple baselines; confounding fixture fails (v1.2 E23) | KILL-MKT-RIVAL |
| GATE-WALL-02 | 30.7 | cap | ST | Permuted independent rivals, 64 paired seeds: flag if loss LB95 > 5% of slate spread | Policy quarantined |
| GATE-WALL-03 | 30.7 | cap | ST | Cross-tenant output correlation + common-shock ablation: independent vs shared weights vs outputs | KILL-WALL-TENANT |
| GATE-MUNI-01 | 31.4 | exit | KA | KA-53 and KA-59 exact | Blocks M2 |
| GATE-MUNI-02 | 31.4 | exit | KA | One tonnage shock: fixed and volumetric designs give different shortfalls | Blocks M2 |
| GATE-FIELD-03 | 32.4 | exit | FI | Tenant's ticket-implied GHGRP error stays in its compartment; cross read refused | Blocks M2 |
| GATE-ACCT-01 | 33.4 | cap | KA | KAT-W1/W2/W3 and KA-57 exact in both bases | KILL-ACCT-FOLD path |
| GATE-TWIN-04 | 36.6 | cap | AS | Stratified sample adjudicated against separately established truth: false- and missed-merge rates with design-weighted intervals by grade, state and site or unit class; multi-unit errors sampled deliberately (v1.2 A20) | Grades widened |
| GATE-TWIN-05 | 41.4 | cap | PF | Envelope watcher detects ≥ 80% of SWIS envelope changes over 26 weeks | Staleness widening only |
| GATE-REMOTE-01 | 38.3 | cap | ST | Predeclared subset: coverage ≥ 70% of site-intervals; Winkler (α 0.1) beats the AUF-set baseline on held-out sites; ≥ 1 cell-timing card resolved; (−∞, +∞) fails (v1.2 A20) | No DEM member |
| GATE-CAN-01 | 40.3 | cap | KA | ECCC ↔ NPRI on NPRI ID (83/145) grade A; Ontario LFG ↔ list on ECA; BC sign fixed | Canada Catalogue |
| GATE-AGENT-01 (exit) | 44.6 | cap | ST | As dry run, at M2 exit, re-scored from stored transcripts; per-level school results | KILL-SURF-ERGO |
| GATE-MCP-01 | 44.6 | cap | SC | CLI and MCP tool lists, schemas and refusal codes identical; 2^53 ± 1 and i128 extrema round-trip via MCP and a JavaScript client; `no_claim` arrives as `false` (v1.2 A02) | MCP not shipped |
| GATE-MAT-02 | 47.7 | cap | SC | `waste-v1/` W0 packs submitted upstream with green parity receipts | Packs stay local |
| GATE-FA-02 | 49.5 | exit | FI | Stub FA Worker: digest check, dry-run, idempotency key, typed exit translation | Blocks M2 |
| GATE-LFG-04 | 26.6 | exit | KA | (Generation, CE) non-identified from recovery alone; a wellfield expansion leaves L0; a plume is not annual generation; standard-condition volumes; a high-N feed ranks differently; pipeline loss → permitted fallback (v1.2 P04/P19/P20) | Blocks M2 |
| GATE-LEACH-02 | 27.4 | exit | KA | Equal annual rain with different storm clustering → different peak storage and head risk; an outlet or pump outage changes the feasible policy (v1.2 P21) | Blocks M2 |
| GATE-CLOSE-03 | 28.4 | exit | KA | Collateral fails a cash-poor positive-NPV plan; progressive closure lowers assurance apart from accretion; economic PV, assurance and GASB liability distinct; condition-dependent tails; KA-72 rev 2 dates (v1.2 P22/P23/E26/E28) | Blocks M2 |
| GATE-OBL-03 | 29.4 | exit | FI | Only outlet lost: incident recorded, fictitious compliance refused, supported mitigation admitted, consequences carried; common outage → contingency; knowing over-scheduling refused (v1.2 P24/E36/R08) | Blocks M2 |
| GATE-MKT-05 | 30.7 | exit | KA | Minimum fee, handling charge and fixed-plus-variable rate compared on equivalent services without a posted ceiling; own-churn repricing; rival reads blocked, indirect reads detected (v1.2 E17/E18) | Blocks M2 |
| GATE-MUNI-03 | 31.4 | exit | KA | A fee rise without cost change is not efficiency; PAYT under its response model; investor and municipal charters may differ; funded low-income service passes with visible subsidy (v1.2 E20/E21) | Blocks M2 |
| GATE-FIELD-04 | 32.4 | exit | ST | Shared-truck synthetic: naive district analysis biased, customer-level comparison overstates precision; the exposure-aware design recovers the effect (v1.2 E22) | Blocks M2 |
| GATE-ACCT-03 | 33.4 | exit | KA | Survey → prospective estimate change; 10.2% ton-unit error → error correction; closed period classifies first; inter-quarter covenant breach caught where contracted (v1.2 E27/E32) | Blocks M2 |
| GATE-CAN-02 | 40.3 | exit | KA | Equal emitters with different waste-in-place or recovery history get different SOR/2025-279 obligations and dates; a sub-1,000-t closure follows cessation and phase-in (v1.2 P27) | Blocks M2 |
| GATE-FA-03 | 49.5 | exit | KA | One RIN inventory under pre-adoption policy and adopted Topic 818; effective dates and early adoption select the pack; 45Z never Topic 818; one closure schedule → distinct GASB, ASC 410, IAS 37 amounts (v1.2 E25/E26) | Blocks M2 |
| GATE-BUNDLE-01 | 58.1 | cap | KA | Pair A +$75,000 (interaction +$90,000), Pair B +$80,000 (−$30,000) exact; binding constraints named; isolated ranking never drops Pair A; ownership relabel invariant (v1.2 X01) | Workbench not shipped |
| GATE-MEASURE-01 | 58.3 | cap | ST | Exact enumeration on the fixture; shared latent not double counted; ≥ 200 held-out worlds: realized loss below a fixed schedule, paired LB95 > 0; "measure nothing" where nothing decides (v1.2 X03) | Planner not shipped |
| GATE-BENCH-01 | 58.10 | cap | ST | Families match on visible aggregates and differ in the binding constraint; in- and out-of-family regret, feasibility, information and compute reported separately; pooling refused (v1.2 X10) | In-family benchmarks only |
| GATE-FRONTIER-01 | 58.12 | cap | KA | Every displayed E124 boundary point agrees with the full model; breakpoints as kinks; no "accept" inside an exclusion; unverified surface refused (v1.2 X12) | Interval cards only |
| GATE-IMPACT-01 | 60.1 | cap | FI | Shared capacity revision recomputes only affected decisions, traced; old cuts reproduce byte-identically; a no-change correction explains its stability (v1.2 A24) | Manual re-run only |

### 51.4 M3, M4 and standing gates

| Gate | § | Class | Rung | Pass | Fail → |
|---|---|---|---|---|---|
| GATE-CAP-01 | 34.4 | exit | KA | M3: KA-54..56 exact; remedy branch fires at W1 thresholds | Blocks M3 |
| GATE-CAP-02 | 34.4 | exit | KA | M3: KA-87 correlated expansion flips a two-site program vs the independent sum | Blocks M3 |
| GATE-SCOPE-HAZ-01 | 52.2 | cap | SC | ≥ M3: M2 wedge passed, a named FL-7 decision flip, a primary-source obligation pack | Role stays Node |
| GATE-FA-01 | 49.5 | cap | FI | M4: KAT-W1/W2/W3 post via `fa --json`; `fa-verify` certifies; lost reply resolves by key | KILL-FA-BRIDGE |
| GATE-FSIM-DRIFT-W | 45.3 | monitor | SC | Quarterly: one FrankenSim pin across lifts, readers and parity; skew 0 | No parity claims |
| GATE-STRESS-01 | 58.2 | cap | KA | M3: combined shock minimal on the declared grid, singles survive; mitigation shifts match full re-simulation; no invented probability (v1.2 X02) | Fixed stress scenarios only |
| GATE-RESIL-01 | 58.4 | cap | OR | M3: shortage certificate with max-flow = min-cut while aggregate airspace is unchanged; restoration order computed; pricing use refused (v1.2 X04) | Airspace-years only |
| GATE-COUPLE-01 | 58.7 | cap | KA | M3: joint cover optimum differs from subsystem optima; the coupling is named; mass, water and methane close jointly (v1.2 X07) | Subsystem cards only |
| GATE-PUBLIC-01 | 58.8 | cap | KA | M3: two tariff designs reported as outcome vectors across the participation set; truck discontinuity flips the choice; no undeclared weights (v1.2 X08) | GATE-MUNI-03 scope only |
| GATE-LEARN-01 | 58.9 | cap | ST | M3: registered analysis recovers the designed effect; naive analysis overstates precision; post-hoc window refused (v1.2 X09) | Contrast-only Shadow |
| GATE-EXPT-01 | 59.7 | cap | ST | M3: alternating-pass design recovers a confounded compaction effect; a non-resolving design reported, not run (v1.2 P29) | No experiment designs |
| GATE-ASSURE-01 | 58.11 | cap | KA | M3: assurance timing makes the higher-value schedule infeasible and reverses the ranking; presentation changes no value; four quantities separate (v1.2 X11) | Capital schedule without assurance co-design |
| GATE-LAB-01 | 59.1 | cap | KA | M3: three planted bundle synergies and minimal sets recovered; convention changes attribution, never total (v1.2 E37) | Workbench only |
| GATE-CURRIC-01 | 59.2 | cap | ST | M3: reference passes levels 13–15, BL-6 fails; buy-everything loses on the buy-nothing world; never-measure loses on OR-WST-07 (v1.2 E38) | Levels 1–12 only |
| GATE-ORG-02 | 59.4 | cap | KA | M3: high-BMP input inferior after contamination removal; diversion lowers gas and raises residual or water cost; C, N, P, water, solids close (v1.2 P25) | Static diversion edge |
| GATE-FIRE-01 | 59.5 | cap | KA | M3: detection changes only its mechanism; a low-frequency, high-severity band yields an information or resilience recommendation (v1.2 P26) | Hazard flags only |
| GATE-RIGHTS-01 | 59.8 | cap | KA | M3: standby outlet beats storage outside the shock footprint; common-cause outage zeroes the contract (v1.2 P31) | No contingent rights |
| GATE-PASSPORT-01 | 58.5 | cap | KA | M4: binding limit routes to disposal; treatment makes the spec feasible; mass closes; unevidenced field refused (v1.2 X05) | No passports |
| GATE-CONTAM-01 | 58.6 | cap | KA | M4: elemental closure exact; censored residue interval; eligibility switches at the declared limit; determination refused (v1.2 X06) | No constituent tracking |
| GATE-NET-01 | 59.6 | cap | KA | M4: flagship stream balanced in cash and mass with no duplicated credit; AD outlet constraint changes routing (v1.2 P28) | Per-operation cards |
| GATE-PVF-01 | 59.3 | cap | KA | M4: diversion target cost reconciles with no duplicated credit; frontier points Pareto-checked by re-runs; contract transfers explicit (v1.2 E39) | No public-value frontier |

### 51.5 Dated checkpoints and kill monitors

Dated checkpoints are not milestone exits. They run on their date and record a `GateRecord`.

| Gate | § | Class | Rung | Pass | Fail → |
|---|---|---|---|---|---|
| GATE-WEDGE-01 | 6 | review | AS | M0 + 6 wk: integrated, collection-first and landfill-first scored on four reference decisions within declared error budgets; chosen on decision fidelity, cost and usefulness; superseded verdict recorded (v1.2 R05) | Default: integrated |
| GATE-FIELD-02 (checkpoints 1 and 2) | 32.4 | monitor | SC | Request out by 2027-01-15; first consented sample with real join multiplicities by 2027-04-11; each a dated, signed record (BD-136a) | KILL-WEDGE-DATA at M1 |
| GATE-FIELD-02 (M1 checkpoint) | 32.4 | monitor | SC | `JoinReport` and decision-specific data contract plus a first useful result by M1 (v1.2 R06; BD-136); with no consented sample, KILL-WEDGE-DATA is recorded instead | KILL-WEDGE-DATA at M1 |

Each kill whose trigger no exit gate computes has a monitor (added after review R-B M3):

| Kill | Monitor | Bead | Computes |
|---|---|---|---|
| KILL-WEDGE-SPLIT | `fwaste-gaterun monitor wedge-split` | BD-113 | A signed dual-track trace exists; custody residual route-day ↔ airspace = 0 µg |
| KILL-STREAM-TRUTH | `fwaste-gaterun monitor stream-cost` | BD-107 | Truth-vector CPU ÷ gym runtime ≤ 2 |
| KILL-AIR-LAMBDA | `fwaste-gaterun monitor lambda-flip` | BD-083; BD-146 for twin worlds | Share of special-waste and internalization cards whose λ interval flips the decision ≤ 50% |
| KILL-ACCT-FOLD | `fwaste-gaterun monitor fold-cpu` | BD-150 | Fold CPU ÷ gym CPU ≤ 10% at contractual covenant events; any coarser cadence carries an equivalence proof (v1.2 E32) |
| KILL-MKT-RIVAL | `fwaste-gaterun monitor rival-predict` | BD-125 | Out-of-region fee forecast vs simple baselines; the IQR ratio is reported only (v1.2 E23) |

## 52. Kill criteria and fallbacks

### 52.1 The kill register

A kill is a pre-agreed retreat. It names a trigger that a gate or monitor detects, and a fallback that keeps the
product honest at reduced scope. Kills are never reversed silently. A reversal is a §0.5 change with new evidence.

| Kill | § | Trigger | Fallback |
|---|---|---|---|
| KILL-DATA-EROSION | 36.6 | GATE-DATA-01 missed | Frozen vintages; EIP RY2024 copy as T3; gas calibration via Ontario, ECCC and plumes |
| KILL-WEDGE-DATA | 6 | No consented operator sample by M1 (moved earlier, v1.2 R06) | FL-1 Shadow deferred to M3; real-world claims narrow to synthetic + public |
| KILL-WEDGE-SPLIT | 52.2 | No signed dual-track trace by M1, or custody residual ≠ 0 between route-day and airspace ledgers | The GATE-WEDGE-01 runner-up by decision fidelity (default landfill-first, H-B4-5B), with its unsupported reference decisions disabled explicitly (v1.2 R05) |
| KILL-SUB-ASYNC | 45.3 | GATE-SUB-ADMIT-01 fails at M0 + 4 wk | Bounded std supervisor; asupersync reviewed at M2 |
| KILL-SCOPE-1 | 46.4 | Crate outside the allowlist | Remove, or amend the spine through §0.5 |
| KILL-SCOPE-HAZ | 52.2 | An Operated role appears on a Node site (hazardous, medical, WTE) | Remove the Operated route; role returns to Node |
| KILL-MAT-TSV | 47.7 | Sidecar share > 40% after W02/W04 refused upstream | Catalog → TSV with its own oracles (H-B1-4C) |
| KILL-STREAM-TRUTH | 14.8 | Truth vectors cost > 2× gym runtime | Truth vectors at CohortYear support only |
| KILL-CUST-HOLDOUT | 15.8 | No operator holdout by M3 | Matched pre/post tagged `contrast-only`; uncollected stays `Unrealized` |
| KILL-ROUTE-INSERT | 17.8 | GATE-ROUTE-02 fails | Per-territory offline Oracle insertion tables; widened CA bounds; no point quotes |
| KILL-MRF-PARTITION | 21.5 | T-M1 cannot identify a row at decision tolerance | Slate + bounded ranges; `Indeterminate` with a vendor-trial request |
| KILL-AIR-FILTER | 25.10 | GATE-AIR-02 fails | Survey-ratio NetApparent AUF with interval; flagged estimates |
| KILL-AIR-LAMBDA | 25.10 | λ intervals flip > 50% of special-waste and internalization cards on twin worlds | Scenario-contingent choices, criterion-conditioned recommendations, robust-accept prices where dominant, and a procurement plan; per-cy rationing only as a labelled scenario (v1.2 R09) |
| KILL-LFG-CAL | 26.6 | GATE-LFG-02 fails | Scenario band only; RNG sizing by minimax regret and a staged plant |
| KILL-MKT-RIVAL | 30.7 | The out-of-region predictive test is no better than simple baselines (v1.2 E23) | Sealed exogenous price paths |
| KILL-WALL-TENANT | 30.7 | Counsel rejects multiple tenants in one catchment, or GATE-WALL-03 flags | One tenant per catchment |
| KILL-ACCT-FOLD | 33.4 | Fold > 10% of gym CPU | Incremental statistics at contractual covenant events; a coarser cadence only with an equivalence proof, else the task family leaves scope (v1.2 E32) |
| KILL-TWIN-CAP | 37.6 | GATE-TWIN-01 fails | Catalogue + state one-method sets; GHGRP C − W in sandbox; rankings for publishing states only |
| KILL-GYM-MARK | 42.10 | GATE-GYM-MARK-01 fails | Gym scores only families with a certified error bound; dependent Cell and Airspace tasks disabled explicitly and served as DecisionCards with flips (v1.2 R09) |
| KILL-GYM-HORIZON | 42.10 | GATE-GYM-HORIZON-01 fails | Year-clock T0 only; 4-week Dispatch window |
| KILL-SURF-ERGO | 44.6 | GATE-AGENT-01 ≤ 30/40, or a point on `Indeterminate` | Guided `fwaste ask` templates only |
| KILL-FA-BRIDGE | 49.5 | FA RED at M3, or UA-FA-WM-18 unresolved | Workpaper export as signed CAS bundles for any ledger |

### 52.2 Decisions defined here

- **ADR-KILL-01 (B4). The wedge split kill.**
  - KILL-WEDGE-SPLIT fires when the dual-track wedge (ADJ-27) cannot produce one signed trace from route-day through
    disposal trip, ticket and airspace ledger to receipt by M1, or when the custody residual between the two
    ledgers is non-zero (PM-6).
  - The fallback is the GATE-WEDGE-01 runner-up by decision fidelity, by default landfill-first with collection as
    a sealed arrival process. Reference decisions it cannot preserve are disabled by name (review R05).
- **ADR-KILL-02 (B4; ADJ-25). The hazardous-scope gate and kill.**
  - **GATE-SCOPE-HAZ-01 (≥ M3).** Subtitle C, medical, E&P or WTE may become `Operated` only after:
    - the M2 wedge passed;
    - a named FL-7 decision flips on it;
    - a primary-source obligation pack exists for it.
  - Until then those roles stay `Node` or `Catalogue`.
  - **KILL-SCOPE-HAZ** removes any `Operated` route that appears early (PM-5).
- **ADR-KILL-04 (new; review R09). Degraded behaviour is capability-specific.**
  - Five failure classes get five responses, never one generic "fail closed":

| Failure class | Response | Exit |
|---|---|---|
| Unknown applicability (a rule pack or edition) | Labelled scenarios across every loaded candidate; no compliance or legality claim; never "strictest pack" as a stand-in | 4 |
| Missing evidence | Interval or set answer plus a procurement plan ranked by NetEVSI or the labelled heuristic | 4 |
| Numerical failure | That computation is refused; a fallback method is used only if certified on the same support | 8 |
| Unavailable dependency | Dependent outputs withdrawn through the claim dependency graph; independent outputs stay available | 5 |
| Insufficient statistical power | `Pending`, plus the partial order of what is already separated | 4 |

  - Each kill declares what it preserves, what it withdraws and one positive useful task. **GATE-KILL-01 (M1.5)**
    plants each trigger whose capability exists by M1.5, and checks that dependent claims are withdrawn,
    independent ones remain, the positive task passes and the refusal test passes. Kills of later capabilities
    join the gate at their own milestone.

| Kill | Preserves | Withdraws | Positive task fixture |
|---|---|---|---|
| KILL-DATA-EROSION | Frozen vintages with as-known-at stamps; Ontario, ECCC and plume calibration | Claims needing post-freeze federal series | A 2023 site card answers from its frozen vintage with its as-of |
| KILL-WEDGE-DATA | Sim and public-twin journeys; synthetic Shadow drills | FL-1 Shadow; every real-operator lift claim | J1 Sim season and J4 twin ranking complete |
| KILL-WEDGE-SPLIT | The runner-up architecture's reference decisions | Reference decisions it cannot preserve, disabled by name | The E124 special-waste card still decides |
| KILL-SUB-ASYNC | Pure kernels; a bounded std supervisor with timeouts and reaping | asupersync cancellation and `LabRuntime` determinism claims | A lost-ACK retry still yields exactly one effect |
| KILL-SCOPE-1 | Allowlisted crates and their verbs | The out-of-allowlist crate's verbs | The M0 trace still passes after removal |
| KILL-SCOPE-HAZ | Node and Catalogue facts for hazardous, medical and WTE | Operated simulation of those roles | A Node site still serves as a disposal outlet with its fee |
| KILL-MAT-TSV | Catalog-backed claims with their own oracles | Upstream-parity claims | A moisture-basis query returns the same claim from the catalog |
| KILL-STREAM-TRUTH | Truth vectors at CohortYear | Per-load composition truth | A diversion still changes DOC at cohort support |
| KILL-CUST-HOLDOUT | Contrast-only pre/post; injected-recall drills | Realized lift and causal claims | An assurance finding is listed as `Unrealized` with its evidence |
| KILL-ROUTE-INSERT | Offline Oracle insertion tables; widened CA bounds | Point quotes for marginal stops | An interval quote decides a stop when the interval is one-sided |
| KILL-MRF-PARTITION | Slate with bounded ranges; vendor-trial procurement | Point partition coefficients | A baler-bound ranking reverses when the whole range agrees |
| KILL-AIR-FILTER | Survey-ratio NetApparent AUF with an interval | Filtered AUF and settlement claims | A cell-timing card decides when the interval does |
| KILL-AIR-LAMBDA | λ sets, scenario-contingent choices, procurement plans | Point λ; a per-cy proxy presented as more reliable | A robust-accept price is served where dominance holds |
| KILL-LFG-CAL | Scenario band; minimax-regret RNG sizing; staged plant | Calibrated gas forecasts | A staged-plant decision returns with its regret |
| KILL-MKT-RIVAL | Sealed exogenous price paths | Endogenous rival-response claims | Own-pricing churn decisions run against sealed paths |
| KILL-WALL-TENANT | One tenant per catchment | Multi-tenant pricing in one catchment | A single-tenant pricing journey completes |
| KILL-ACCT-FOLD | Covenants at contractual events | Families whose cadence cannot be proven equivalent, removed by name | The cure-option fixture (GATE-ACCT-02) passes |
| KILL-TWIN-CAP | Catalogue and state one-method sets; publishing-state rankings | National scarcity ranking | An MI ranking runs for publishing states |
| KILL-GYM-MARK | Families with certified error bounds (Dispatch; airspace-independent Cell) | Uncertified Cell and Airspace tasks, disabled by name | A Dispatch season scores and promotes |
| KILL-GYM-HORIZON | Year-clock T0; 4-week Dispatch window | Long-horizon confirmations | A 4-week Dispatch promotion completes |
| KILL-SURF-ERGO | Guided `fwaste ask` templates | Claims of free-form verb discovery | J1 completes through templates |
| KILL-FA-BRIDGE | Signed CAS workpaper bundles | Posted-in-FA claims | A workpaper bundle verifies offline |

- **ADR-KILL-03. Kills compose.** When two kills fire, the narrower fallback governs each shared output. Example:
  KILL-TWIN-CAP + KILL-AIR-LAMBDA leaves twin-world λ cards as `Indeterminate` over one-method sets.

## 53. Pre-mortem and risk register

### 53.1 Pre-mortem (it is M2 and the program failed)

PM-1..8 are from B4. PM-9..16 are new. Each names its detector and its fallback or kill.

| PM | Failure story | Detector | Response |
|---|---|---|---|
| PM-1 | Twin read as estimates, wrong at named sites | Output lacks `QuantitySet` | KILL-TWIN-CAP (L4, L21) |
| PM-2 | Data rot: HH reporting changed or rescinded, LMOP collection lapsed, endpoints gone, history revised, no SWIS history (each risk monitored separately, v1.2 R10) | GATE-DATA-01 missed; sentinels; restore drill (GATE-DATA-05) | KILL-DATA-EROSION; alternate authorized sources (L19) |
| PM-3 | Gym rewards a win through an omitted consequence (burn, hidden-liability exit), or punishes a correct refusal or funded exit (v1.2 E06) | Exploit fixture promoted; positive-baseline fixture fails; useful completion < 50% | KILL-GYM-MARK (L12) |
| PM-4 | Confirmations never finish | Dispatch arm > 60 s on the M0 fixture | KILL-GYM-HORIZON (L8) |
| PM-5 | Scope pulled into hazardous or WTE operations | `Operated` role on a Node site | KILL-SCOPE-HAZ (L1, L16) |
| PM-6 | Route-day and airspace ledgers drift on mass | Custody residual ≠ 0 | KILL-WEDGE-SPLIT (L22) |
| PM-7 | A fresh agent cannot do FL-1 (F5) | Dry run ≤ 30/40 or a point on `Indeterminate` | KILL-SURF-ERGO (L9, L15) |
| PM-8 | Self-verified gates close milestones | `PassSelfVerified` counted | Independent rerun; GATE-VERIFY-02 (L5, L13) |
| PM-9 | λ certificates are degenerate almost everywhere; every special-waste card is `Indeterminate` | Degenerate-flag share > 50% on twin worlds | KILL-AIR-LAMBDA; robust-accept price as product (ADJ-12) |
| PM-10 | Revenue-assurance "recall" from injected leakage reported as real recovery | `InjectedRecall` label missing in an envelope | Wording guard; KILL-CUST-HOLDOUT (X1) |
| PM-11 | Route savings claimed from T0 screens never witnessed | `RemovalStatus::ScreenOnly` counted in the lift ledger | GATE-ROUTE-01, KA-83; lift ledger refuses |
| PM-12 | The wall leaks through a common algorithm across tenants | GATE-WALL-03 correlation flag | KILL-WALL-TENANT; OPEN-WALL-1 |
| PM-13 | `wastedb` becomes a private fork nobody upstream can use | Sidecar share rising; GATE-MAT-02 not submitted | KILL-MAT-TSV; upstream asks re-filed |
| PM-14 | Implementation repeats the aggregates token and agent sprawl (E027) | Beads closed without records; xtask share > 20% | GATE-VERIFY-02; WP swarm budgets (§56.3) |
| PM-15 | The FA bridge never posts, so accounting is a demo | GATE-FA-02 not green at M2 | KILL-FA-BRIDGE; signed workpaper bundles |
| PM-16 | No real operator ever connects (FL-1 Shadow never runs) | GATE-FIELD-02 checkpoints from 2027-01-15 | KILL-WEDGE-DATA at M1; public + synthetic scope |
| PM-17 | The score counts financing as value or adds values at different dates (v1.2 E01/E02) | GATE-GYM-STOCK-01 fixtures; REF-617 | Restate under one `ObjectiveConvention` |
| PM-18 | An adaptive agent overfits reused worlds and is promoted on noise (v1.2 E33) | GATE-GYM-POWER-01 adaptive null search | Fresh sealed blocks (REF-614) |
| PM-19 | The wedge chooser picks the easiest fragment and drops the integrated decision (v1.2 R05) | GATE-WEDGE-01 reference decisions | Disable unsupported tasks by name; re-choose on decision fidelity |
| PM-20 | Fixture counts grow while delivered decisions do not (v1.2 R11) | §56.3 decision-journey metrics | Re-plan around journeys; fixture count is not progress |

### 53.2 Risk register

Likelihood (L) and impact (I) are 1–5 judgments by the lead, re-scored at each milestone. They are not
probabilities.

| Risk | L | I | Detector | Mitigation | Owner |
|---|---|---|---|---|---|
| RISK-01 Algorithmic coordination: one pricing tool used by rivals in a catchment | 2 | 5 | GATE-WALL-02/03 | W1–W10; one tenant per catchment until counsel review; no shared outputs; `competition_law_clearance_claim = false` | owner + counsel |
| RISK-02 Federal data erosion (HH, LMOP): authority, continuation, publication, endpoints and revisions monitored separately (v1.2 R10) | 4 | 4 | Endpoint and semantic sentinels; ICR date; restore drill | GATE-DATA-01 week 1; frozen vintages; state acquisition order (§39.5) | data lane |
| RISK-03 Licence contamination (ODbL obligations, Carbon Mapper, Overture per theme, trade press) | 3 | 4 | Release-level rights lint on every store | `DatasetRights` per release (v1.2 A17); INV-TWIN-5; REF-250 | lead |
| RISK-04 A recommendation applied to a real site causes harm | 2 | 5 | Wording guards; no actuators | Sim-only effects; eight no-claim flags; Shadow is contrast-only | owner |
| RISK-05 Twin read as a factual statement about a named company's site | 3 | 4 | Wording guard 492; point-value refusals | Sets only; contradictions shown; capacity no-claim flag | TWIN lead |
| RISK-06 Tenant confidentiality breach | 2 | 5 | GATE-FIELD-03; GATE-TWIN-08 canaries | Compartments; W10; no Shadow bytes in the twin | lead |
| RISK-07 Personal data in an immutable journal | 2 | 4 | GATE-LABOR-01 schema scan | Driver tokens; cohorts ≥ 5; opaque party ids | lead |
| RISK-08 Upstream churn and pin skew | 4 | 3 | GATE-FSIM-DRIFT-W; stack-use check; qualification expiry (GATE-SUB-QUAL-01) | Exact pins; Worker and Data postures; fallbacks per row | lead |
| RISK-09 Agents game the gym | 4 | 4 | Planted exploits; foil promotions | PX register; quarantine; independent reruns | lead |
| RISK-10 Misspecification families miss reality | 3 | 4 | Real-world forecast lane; GATE-FCST-01 | Prospective scoring; families widened on misses | lead |
| RISK-11 Process ceremony replaces product | 3 | 3 | Bead audit; xtask size report | Evidence-only closures; allowlists; KA matrix | lead |
| RISK-12 Gym compute cost | 3 | 3 | GATE-GYM-HORIZON-01 | Seasons and certified bridges; measured budgets | lead |
| RISK-13 Regulatory and standard change (PFAS, methane rule, RIN/45Z policy, ASU 2026-02) | 4 | 3 | Rule-pack and accounting-pack editions; source sentinels | Misspecification families; `Unknown` applicability with labelled scenarios (ADR-KILL-04) | lead |
| RISK-14 Gym folds read as booked money | 2 | 4 | REF-507; envelope flags | `NotBookedInFA` label; FA receipts as sole authority | ACCT lead |
| RISK-15 Determinism lost across platforms | 2 | 3 | Replay reports | Determinism classes; `LabRuntime`; float profiles | LEDGER lead |
| RISK-16 Key-person dependency on the lead | 3 | 3 | Bus-factor review per milestone | Self-documenting beads; plan as single source | owner |
| RISK-17 Staffing: 68 staff-weeks through M1 in ≈ 26 calendar weeks needs ≈ 2.6 effective lanes before blocking dependencies (v1.2 R04) | 3 | 4 | §56.1 resource-loaded schedule; lane utilization per fortnight | Reserve; M1.5 staging; scope by K.5 rows | owner |
| RISK-18 Supply chain and native-code boundary (v1.2 A23) | 2 | 4 | GATE-SUB-SAFE-01; closure inventory | `forbid(unsafe_code)` in owned crates; reviewed native boundary; dsr release | lead |

## 54. OPEN register

Every OPEN item has an owner, a due milestone and a degraded behaviour (amended after review R09): what the system
still does while the question is open, which outputs it withdraws, and which failure class of ADR-KILL-04
applies. OPEN items are never answered by a convenient assumption, and "strictest pack" is never a stand-in for
unknown applicability.

| OPEN | § | Question | Owner | Due | Degraded behaviour |
|---|---|---|---|---|---|
| OPEN-CLAIM-1 | 8.7 | `Elicited` claims in v1? | lead | M1 | Not allowed |
| OPEN-CORE-1 | 9.7 | Canadian provincial unit conventions | TWIN | M2 | Native units + explicit conversion claim |
| OPEN-GEO-1 | 10.6 | Which OSM-derived outputs are Produced Works vs derivative databases | lead + counsel | M2 | Isolated open-road service; outputs carry attribution and share-alike; commercial use not forbidden (v1.2 A17) |
| OPEN-FCST-1 | 11.4 | External anchor for `IndependentlyWitnessedBefore` | LEDGER | M1 | `LocalSequence` for Sim and backtests; no public prospective claim without an external anchor (v1.2 A08) |
| OPEN-STREAM-1 | 14.9 | Cover and borrow measurement practice | STREAM | M2 | Wide `EstimatedMovement` |
| OPEN-STREAM-2 | 14.9 | In-motion scale tolerance classes by state | STREAM | M1 | In-motion not conservation-grade |
| OPEN-CUST-1 | 15.9 | Clause extraction precision from PDFs | lead | M2 | Structured fields only |
| OPEN-CUST-2 | 15.9 | Fee-litigation accrual | B3/ACCT | M3 | Disclosed contingent claim, no number |
| OPEN-ROUTE-1 | 17.9 | Road network (OSM with ODbL obligations vs TIGER) | lead + TWIN | M1 | TIGER speed tables, truck legality `Unknown`; scenario travel bands; no truck-legal path claim (v1.2 A17) |
| OPEN-ROUTE-2 | 17.9 | Per-territory k and τ source | lead | M2 | Sealed generator; Shadow `Indeterminate` |
| OPEN-FLEET-1 | 18.6 | Attribute attribution rule | lead | M1 | Gas project only |
| OPEN-FLEET-2 | 18.6 | ASL/FEL rental availability and price | owner | M2 | No rental option |
| OPEN-LABOR-1 | 19.6 | HOS scope | lead | M1 | Pack `Unknown`; schedules as labelled scenarios; no legal-feasibility claim (v1.2 P14/R09) |
| OPEN-LABOR-2 | 19.6 | Turnover cost and productivity ramp | operator | M3 | Sealed in Sim; none in Shadow |
| OPEN-LABOR-3 | 19.6 | Multiemployer data | CAP | M3 | Contingent claim, size unknown |
| OPEN-LABOR-4 | 19.6 | Safety/claims/insurance cost share (C012) | lead | before M1 | Safety not in the wedge |
| OPEN-XFER-1 | 20.5 | Trailer limits by state and route | lead | M1 | FHWA gross, axle and bridge-formula pack with the axle layout on record; unloaded state → legality `Unknown`, scenario load plan (v1.2 P14) |
| OPEN-MRF-1 | 21.5 | Partition identifiability (T-M1) | lead | M2 | KILL-MRF-PARTITION fallback |
| OPEN-SCRAP-1 | 22.3 | T4 index licensing | owner | M2 | FWASTE-REF-145 |
| OPEN-ORG-1 | 23.3 | AD/compost physics before M3? | lead | M2 | Economics and custody only |
| OPEN-CND-1 | 23.3 | C&D landfill public-data coverage | TWIN | M2 | `Catalogue` role |
| OPEN-LF-1 | 24.6 | ETLF thresholds | LF | M2 | Flag and hold acceptance |
| OPEN-CELL-1 | 24.6 | ADC approval by state and site | LF | M2 | Soil cover only |
| OPEN-AIR-1 | 25.11 | AUF definitions in operator, SEC and state figures | AIR | M1 | Unknown definition; interval |
| OPEN-AIR-2 | 25.11 | Monuments in Shadow data | AIR | M2 | `ApparentOnly` |
| OPEN-AIR-5 | 25.11 | Discount convention for λ | lead | M1 | **Resolved**: the charter's `ObjectiveConvention`; sweep reported (v1.2 E01) |
| OPEN-LFG-1 | 26.6 | LandGEM m³ conditions; CH4 HHV basis | LFG | M1 | Convert only between declared standard conditions via methane mass; undeclared basis refused (v1.2 P04) |
| OPEN-LFG-2 | 26.6 | Measured k and L0 priors | LFG | M1 | Scenario band only |
| OPEN-LFG-3 | 26.6 | HH continuity | TWIN | M0 | Frozen corpus with as-known-at stamp |
| OPEN-LEACH-1 | 27.4 | PFAS leachate claims | LEACH | M3 | No claim |
| OPEN-LEACH-2 | 27.4 | Leachate hauling/treatment price ($0.08/gal ASSUMED) | lead | M2 | Operator contract or interval |
| OPEN-CLOSE-1 | 28.4 | State post-closure and FA rule variants | lead | M2 | Federal 30 yr labelled as a regulatory assumption; physical tail modelled to its supported length; unloaded variant `Unknown`, assurance scenario-labelled (v1.2 R09) |
| OPEN-OBL-1 | 29.4 | PFAS acceptance and treatment terms | counsel + lead | M3 | No claim; profile + human decision |
| OPEN-OBL-2 | 29.4 | NSPS/EG vs state-plan editions by site | lead | M2 | `ApplicabilityProof` required; else `Unknown`, scenarios against every loaded edition, no compliance statement (v1.2 P14/R09) |
| OPEN-WALL-1 | 30.8 | Common algorithm, multi-tenant, market power | owner + counsel | M2 | W9 on; one tenant per catchment |
| OPEN-WALL-2 | 30.8 | Own cameras capturing rival assets | owner + counsel | M2 | Excluded from every store |
| OPEN-WALL-3 | 30.8 | Counsel review before any multi-tenant pilot | operator's counsel | before pilot | Single tenant only |
| OPEN-MKT-1 | 30.8 | Contract discount below posted | lead | M2 | Posted fee is an observed schedule for its class; no upper bound without a same-bundle rule (v1.2 E17) |
| OPEN-MKT-2 | 39.6 | Origin-cell geography and generation proxy | TWIN | M1 | County subdivisions; wide population-scaled set |
| OPEN-MKT-3 | 39.6 | Rail and barge terminal inventory | TWIN | M2 | Known terminals; paths flagged incomplete |
| OPEN-MKT-4 | 39.6 | County fee schedules and transfer-station inventory | TWIN | M2 | Posted gates for OH and NC only; transfer paths from state lists, flagged incomplete |
| OPEN-MUNI-1 | 31.4 | SPU commodity clause (T-9) | lead | M2 | Model all four allocation forms |
| OPEN-FIELD-1 | 32.4 | Vendor API scopes | owner | M2 | File drops only |
| OPEN-FIELD-2 | 32.4 | Consent, processing and retention terms | owner + counsel | M1 | No tenant data admitted |
| OPEN-ACCT-1 | 33.4 | Covenant definition library | owner | M2 | User-supplied; REF-180 if absent |
| OPEN-TAX-1 | 33.4 | §468 and tax depletion | owner's tax adviser | M3 | Excluded from tax cash; flagged |
| OPEN-CAP-1 | 34.4 | `DealCleanRoom` activation | owner + counsel | M4 | Disabled |
| OPEN-CAP-2 | 34.4 | Base rates for expansion approval (T-8) | lead | M3 | No default p; scenarios only |
| OPEN-TWIN-1 | 36.6 | SWIS remaining-capacity basis | data lane | M0 | Airspace; AUF set [0.40, 0.90] |
| OPEN-TWIN-2 | 36.6 | GHGRP capacity vs expansions | data lane | M0 | `DesignIncludesUnpermittedExpansion` on all |
| OPEN-TWIN-3 | 37.6 | TX bench | data lane | M1 | **Resolved** by the MOR TX bench (C013, C014; n = 54). Kept for the record |
| OPEN-TWIN-4 | 36.6 | Units of `lndfil_surface_containing_wste` | data lane | M0 | Unit unknown; not used |
| OPEN-REMOTE-1 | 38.3 | Second lidar epoch availability (T-3) | data lane | M1 | No DEM member |
| OPEN-REMOTE-2 | 38.3 | EMIT annualization protocol | LFG | M2 | Snapshot only |
| OPEN-CAN-1 | 40.3 | ECCC publication of SOR/2025-279 reports | data lane | M2 | Not a source |
| OPEN-CAN-2 | 40.3 | Provincial capacity sources | data lane | M3 | Catalogue |
| OPEN-GYM-1 | 42.11 | Discount curve of the default `ObjectiveConvention` | lead | M1 | Sealed 4–10% real family; every receipt reported across it (v1.2 E01) |
| OPEN-GYM-2 | 42.11 | Independent miss-roster design | lead | M1 | PX-WST-36 route disabled (REF-608) |
| OPEN-GYM-3 | 42.11 | F2: do certified evaluators block omitted-consequence wins generally? | lead | M2 | KILL-GYM-MARK fallback for every uncertified family (v1.2 E05/E06) |
| OPEN-SCOPE-1 | 52.2 | Subtitle C, medical, E&P, WTE as Operated | owner | M3 | Node/Catalogue (GATE-SCOPE-HAZ-01) |
| OPEN-SURF-1 | 44.6 | `fwaste ask` templates beyond the first six | lead | M2 | Those six only |
| OPEN-MAT-1 | 47.7 | T-FACTS rights (Eleazer, Zekkos, Kjeldsen) | counsel | M1 | Not packed |
| OPEN-MAT-2 | 47.7 | FrankenSim pin skew | Materials lead | M0 | No parity claims |
| OPEN-FA-1 | 49.5 | Which FA commit to pin | owner | M3 | Stub only; nothing posted |
