# FrankenWaste reality check · 18 December 2026

**M0 is in progress. No complete §4 journey has qualifying evidence.** An agent can price a supplied special-waste
profile in closed form. It cannot yet run a commercial season or read a Texas or California site from the
captured data through the promised CLI. A lender can check a receipt without trusting its author. That proves
far less than the completeness of a population, the accuracy of a capacity estimate or the value of a policy.

This is a review of main at `1cee5e5a83dff21cb44cea0a455782ed75d17b32`. The remote main branch matched the
checkout. No tag or GitHub release appeared in the remote listing. There is no evidence here of an installed
release, an independent deployment, operator adoption, cash recovered or a qualified milestone. The M0 lead
and implementers should use this review to decide what to run before claiming §55.2 exit. It prevents fixture
results, missing evidence and records from different builds from being counted as delivery. Retire it as a
status source when a newer candidate has a verified milestone record. This review grants no gate credit.

**The next demonstration should start with a retained public response and end with a decision an agent can
explain.** Import the anchored bytes offline, reconstruct the joins, expose two dated cards via the CLI and
show why a contradiction prevents a point answer. In parallel, make the independent runner reject a captured
bad log and an incomplete set of records. Then replace the ticket fixture with a priced, serviced and
reconciled route-day. These runs test whether public data supports a decision and whether a local saving
survives consolidation.

## The seven promises in §5

| Goal | Evidence at this revision | Missing proof and responsible work |
|---|---|---|
| 1 · Operate a company in Sim | **Partial.** Wire, units, custody, ledger, authority, CLI and one ticket fixture exist. No complete customer-to-closure loop. | BD-060–064, 070–077, 080–095, 113 and 115–118 join pricing, service, disposal, liability and receipts. BD-034–036 and 109/109b must take an agent through levels 10–12 and the 34/40 test with zero Reality effects and no points on indeterminate answers. |
| 2 · Rank policies on long-run value | **Missing ranking.** Seed commitments, sealed storage and forecast scores exist. A forecast leaderboard cannot compare enterprise policies. | BD-020, 099–112, 119/119b and 155 must prove independent isolation, a coupled exact oracle, continuation value, paired uncertainty and withdrawals. Try policies that defer costs, leak truth or neglect service. A funded exit must be able to win. |
| 3 · Support US and Canadian landfill claims | **Partial.** Archives, evidence classes, as-of stores, ingest adapters, ownership and ranking code exist. Real-source reconstruction and publication through the agent interface remain unproved. | BD-001–007, 040–047, 120–126 and 140–149 take the two-state pilot through the holdout, dated ownership, catchments, forecast tape and national coverage. Keep the publishing-state fallback if F3 fails. |
| 4 · Run read-only Replay and Shadow | **Partial.** File readers, a Rust join report and a Python preflight exist. Synthetic replays explicitly leave field acceptance false. | BD-018, 033, 064, 135, 136a and 136–138 must reconcile the two paths on the authorized population, reject cross-tenant access, preserve earlier cuts and show zero writeback. |
| 5 · Measure cash improvement | **Absent.** The preflight can flag a discrepancy. No operator baseline, controlled holdout, realized collections net of reversals or attributable lift was demonstrated. | BD-071, 077, 123, 138 and 179 must compare B-LDC and B-CUR, follow proposed changes through actual cash and costs, report uncertainty and withhold causal claims where the design fails. |
| 6 · Ground materials in FrankenSim | **Local only.** W0 packs and the sidecar have seven CLI operations. Both parity and upstream diff recompile locally (`crates/fwaste-cli/src/wastedb_cmd.rs`, lines 101 and 309). | BD-050/055 then 051–054 must compare to a qualified, pinned upstream tool, route version skew explicitly and track W01–W12. Keep the process boundary. |
| 7 · Post the Sim books | **Absent.** The request set is filed. There is no verified posting of the five seasons. | BD-150–153 must reconcile the local fold, exercise the labelled M2 stub, then post KAT-W1/W2/W3 and the seasons through a pinned external FA Worker. Signed workpapers on bridge failure remain a separate M4 outcome. |

The later capital and remedy decisions, read-only cockpit and Part IX experiments still depend on these paths.
BD-160/161 and 170–188 cover them, including intervention, information value, stress, resilience, public cost,
materials and liability propagation. Their cap decisions must say which capabilities were actually retained.
There is no evidence here of a reduction in decision error against independent oracles or a prospective win.
Real-world actuation, regulatory signoff, live dispatch and linking either sibling engine remain out of scope.

## What a user can do

| Journey | First break and a decisive next test |
|---|---|
| J1 · Commercial season | Discovery is implemented. Opening FL-1, reading a company and running a lever screen are unavailable. BD-113 must carry a price change through churn, route timing, hours, ticket, capacity, service, obligations and a replayed receipt. Repeat after losing an acknowledgement. Score against unchanged policy on the same shocks, with zero residual and no duplicate fee or scarcity credit. |
| J2 · Special waste | Closest to useful. The M0 example at 7% over 8–20 years flips at 13.18 years with a robust threshold of $61.78/st. The separate ticket trace uses an AUF interval of 0.38–0.42 st/cy and gives $84.22/st. Neither proves a certified marginal value. BD-083/084 must switch to a binding annual cap, recompute λ and move the band. Preserve the unprofiled and indeterminate refusals. |
| J3 · Municipal rates | No executable rate-setting cycle. BD-070, 087 and 127 must link enforceable clauses, forecast determinants, revenue requirement, closure costs and a consolidated comparison of in-house, franchise and open-market service. Test a demand shortfall. |
| J4 · Regional scarcity | The first site and set reads are missing. BD-043 must deliver the two cards and their members offline, then BD-044/120/121 and 047 must show contradictions, intervals and abstentions on the frozen population. |
| J5 · Operator month | Synthetic controls work. No consented month through the Shadow command was demonstrated. BD-064/136/138 must show ticket mass, airspace interval, contrast-only leakage and scarcity margins after corrections, with authorization checked again on replay. |

## M0 blockers in order of consequence

### 1. A passing script can leave evidence the runner must reject

`bash tests/e2e/bd-027/run.sh` exited 0 under `bd-027-20261219T035923Z`. The Rust test ran eight steps, including
real ledger admission, receipt verification and byte replay. Node independently recomputed the golden card.
Three emitted steps (REF-400, 532 and 170) contain `next_actions: [""]`. REF-124 still has an unresolved
`<dk>`. The empty strings contradict [the validator](../../crates/fwaste-verify/src/e2e.rs#L16).
The parameter is a separate usability failure. The schema checks string shape only.

[The trace logger](../../crates/fwaste-verify/tests/thin_trace.rs#L99) joins a registry argv and loses the
human explanation. [The wrapper](../../tests/e2e/bd-027/run.sh) filters and counts lines. A count cannot check
a nested action or distinguish a duplicate from an omitted step. This is an observed log defect compared with
source. An independent runner rejection was not executed. BD-023/027 should feed this very output to the
runner validator, then prove distinct steps and bound actions without changing the golden.

### 2. Closure can count too little evidence or demand something unnameable

[The audit](../../crates/fwaste-verify/src/beads.rs#L216) extracts gate and KA tokens from one line. Across
177 tasks that yields 114 single-gate lines, 22 with multiple gates, 3 mixing gates and KAs, 5 KA-only lines
and 33 with neither token. Examples include BD-010a, 027, 113 and 152. Abbreviated KA lists need expansion.
The record check accepts a matching gate or KA and [stops at the first success](../../crates/fwaste-verify/src/beads.rs#L463).
A signature on one check cannot discharge both BD-009 requirements. A command-only task needs a defined route
to evidence after bootstrap. An epic with no children can also pass the empty open-child test.

[The milestone view](../../crates/fwaste-verify/src/gates.rs#L610) takes the expected checkout from each
record and groups without checkout. The [closure predicate](../../crates/fwaste-verify/src/gates.rs#L667)
has a revealing boundary case. With valid trust and a supplied empty record directory, M4 has zero exits,
so zero covered equals zero required. §55.2 still requires GATE-FA-01 or the documented failure and signed
workpapers. These are source findings. The seven existing closures use provisional bundles. BD-008/022/028 must bind
the candidate externally, enumerate required arms, alternatives and active revisions, check the whole set,
and include cap decisions, OPEN dispositions and bootstrap reruns. The tracker integration test in
`crates/fwaste-verify/tests/beads_audit.rs:94` is ignored by default.

### 3. The interface promises more recovery than the build can provide

[The dispatcher](../../crates/fwaste-cli/src/run.rs#L46) lists 34 built verbs of 59 due at M0, among 252
registered (163 M1, 20 M2, 9 M3 and 1 M4 besides M0). The 25 missing M0 verbs cover source (5), geography
(3), site/set/owner (4), market (2), airspace (2) and twin (9). This is a dispatch count. A parsed example,
schema or refusal cannot demonstrate a successful user operation.

Of 248 registry actions, 163 require a person. The 25% limit permits 62, leaving an excess of 101 at fixed
scope. Of 85 command actions, 45 target later milestones, 18 target missing M0 verbs, 14 point to built
verbs and 8 call the verifier or runner. Another overlapping 35 contain placeholders. A template may bind at
runtime. BD-014/031 must cause each failure and exercise the action actually emitted. Require an effective
recovery with exit 0 or 4. Preserve human decisions when evidence or authority is missing. Counting or
relabeling entries cannot accomplish that. The [registry test](../../crates/xtask/tests/refusal_registry.rs)
reports the share without enforcing the ceiling.

**A plan decision is required.** §§12.5 and 13.5 require the MCP projection for M0 checks. §44,
[the allowlist](../../registries/scope.toml#L34) and BD-036 place it at M2. Resolve the timing under §0.5,
including the allowlist and real cross-language tests. The current sequence cannot satisfy both directions.

### 4. The retained median reproduces. Individual sites can still be very wrong.

[The mirror test](../../ingest/crates/fwaste-mirror/tests/mirror_cli.rs#L113) uses a small constructed archive.
[The identity tests](../../ingest/crates/fwaste-ingest/tests/gate_twin_02_bd040.rs#L480) construct
1,120 matches among 1,125 records and a 46/57 owner cohort. [The cumulative test](../../ingest/crates/fwaste-ingest/tests/gate_twin_07_bd041.rs#L607)
constructs ratios around the desired quantiles. These exercise algorithms. The missing step is to regenerate
the cohorts from the actual admitted sources and account for exclusions, duplicates, revisions and ownership
changes. For California, raw name agreement is 41/57. AUD01-C024 reports 46/57 after correction and marks
the claim partially supported. BD-046 needs the evidence for the additional identifications.

I recalculated remaining mass divided by the state measure on the **retained Texas join**. For 54 open A/B
sites without shared permits the median moves from 1.259057 using history alone to 1.014530 using the union.
The inclusive quartiles are 0.711024 and 1.288415. The range is −2.048493 to 246.299428. Two residuals are
negative. Keep those contradictions visible. The comparison does not establish which source is correct.

Using a factor of two as an exploratory diagnostic, **4/10** near-full sites fall in range against **40/44**
elsewhere. Here near-full means the state remainder is under 30% of that remainder plus reconstructed usage.
This is a small, selected subset. The diagnostic neither changes the gate nor estimates generalization.
A near-one portfolio median cannot support a single-site sale, acceptance or expansion decision.

Reproduce from the tracked join (SHA-256 `789a0ab334809e4ea82fa148a4265b13a75405b3e392603dc554227d6c24a8a4`).
This recomputes ratios from existing columns. BD-040/041 must still rebuild the join and the annual union.

```python
import csv, statistics as st
from decimal import Decimal as D
from pathlib import Path
p = Path('.mor/run-20261130T2200Z/repro/P02-SB-landfill-identification')
with (p/'tx_joined.csv').open() as f:
    rows = [r for r in csv.DictReader(f) if r['grade'] in ('A','B')
            and r['is_open']=='Y' and r['permit_shared_with_other_fid']=='False']
hist, union, near = [], [], []
for r in rows:
    s, used = D(r['s_rem_st']), D(r['g_cum_t_asof']) / D('0.90718474')
    hist.append(D(r['g_rem_hist_only_st']) / s)
    union.append((D(r['capacity_t']) / D('0.90718474') - used) / s)
    near.append(s / (s + used) < D('.30'))
print(len(rows), st.median(hist), st.quantiles(union, n=4, method='inclusive'))
print(min(union), max(union), sum(x < 0 for x in union))
for group in (True, False):
    xs = [x for x, low in zip(union, near) if low == group]
    print(group, sum(D('.5') <= x <= 2 for x in xs), len(xs))
```

[The F3 evaluator](../../ingest/crates/fwaste-ingest/src/compile/f3_eval.rs) exists. No qualifying field
result was located. Freeze 20 markets and all 190 pairs before reading the dated MI or NC holdout. Require
at least 95 determinate pairs, market-block agreement LB95 ≥ 0.6, wrong robust order UB95 ≤ 5%, improvement
over GHGRP-only C − W and ≤ 20% typed empty sets. Keep unknowns in the denominator. Even success tests a
capacity-based ranking. Failure narrows publication under KILL-TWIN-CAP. §51 classifies this as an M1 cap.

### 5. Additional evidence and people are on the critical path

* **Field.** BD-136a is owner work. The request target is 15 January 2027 and the minimized sample with
  observed join multiplicities is due 11 April. No request was sent or consent inferred in this review.
  At M1 on 31 May, record KILL-WEDGE-DATA if the sample is absent. Continue Sim, public data and synthetic
  drills, defer FL-1 Shadow to M3 and withhold real lift. A standing monitor cannot block M0.
* **Accounting.** The retained filing matches [issue 19](https://github.com/Dicklesworthstone/franken_accounting/issues/19)
  after trimming whitespace. UA-FA-WM-03 says it has no reference. The [upstream update](https://github.com/Dicklesworthstone/franken_accounting/issues/19#issuecomment-7429693213)
  marks it unstarted at `bb57cdfe`. The test suite for the checker passes while the filing itself refuses.
  BD-152 needs a genuine cross-reference or a §0.5 ruling on the exception. Do not invent a reference.
* **Independence.** All eight boundary rows lack reviewer and date. Obtain actual reviews, a separately
  controlled runner and trust configuration and a denied-read witness from the agent account. Tests with
  temporary keys cannot supply them. Keep the capture and operator data outside remote builds.
* **Reliability.** The new [stream implementation](../../crates/fwaste-core/src/stream/) has no direct
  in-module tests and no Rust test invocation of the ticket-month quickstart or daily/cohort rollup was
  found. A grand-total digest cannot detect offsetting transfers across days. BD-060/064 must check each
  bucket, a million seeded tickets and a parsed 200-ticket month. The production source scan found no
  `todo!` or `unimplemented!` matches. Missing dispatch and constructed populations matter more here.

## What still has to pass for M0

The [M0 task](../beads_gen/desc/M0.md) lists 21 M0 exit rows plus DATA-03 brought forward under §55.3.
No independent candidate records were found in this checkout. The table groups every exit by the check
that would change the assessment. Gate names omit the common `GATE-` prefix.

| Checks | Evidence needed next |
|---|---|
| CORE-01, LEDGER-01, CLAIM-01, AUTH-01 | Rerun the million-ticket and million-entry tests, crash and omission cases, envelope corpus, mandate expiry and non-Sim denials on the candidate. |
| CORE-02, CORE-03, SURF-01 | Execute the refusal census, false-only projections and 40-case wording test. Exercise examples and schemas, the missing reads and triage within one second. |
| DATA-05, TWIN-09 M0, DATA-03 | Restore a committed prefix, verify expired lease and payload behavior, release-specific rights and all dialect negatives. |
| TWIN-02, TWIN-07 | Rebuild both measured cohorts, preserve per-site residuals and reject history-only use. |
| DECIDE-01 M0, SCOPE-02 | Run the closed-form set, the versioned KA assignment and complete validated trace. Nine of 94 KA rows have runner bindings across 121 revisions. Bind the missing M0 twin cases including 63–65, 76 and 92. |
| REG-01, VERIFY-01, VERIFY-02, VERIFY-03 | Validate compiled requirements, independent command selection, clean reruns, candidate matching, full task evidence and malformed logs. |
| SEAL-01, SUB-QUAL-01, SUB-SAFE-01, SUB-STABLE-01 | Verify account isolation and timing, locked dependencies, real cancellation and retries, reviewed boundaries and stable builds with a single runtime per closure. |

Also record DATA-01, SCOPE-01 and SUB-ADMIT-01 cap outcomes, rerun every bootstrap closure and resolve or
re-date OPEN-LFG-3, MAT-2 and TWIN-1/2/4 with the prescribed degraded behavior. Keep the four-decision
architecture comparison six weeks after M0. A self-run or the status view alone cannot close M0.

## Does the graph get us there?

**Every §5 goal has owners. Closing all the tasks can still leave a smaller product.** Cap gates explicitly
allow withheld features. A missed operator sample, failed F3, unavailable upstream pin, weak scoring evidence
or unsuccessful posting bridge can leave a legitimate record and an unmet goal. The current evidence parser
can also accept partial results. Track delivered journeys, decision error, field coverage and prospective
outcomes first. The staffing target of 152 staff-weeks plus 22 for integration assumes roughly three effective
lanes through M2. With no measured independent throughput, the 28 February 2027 M0 target remains unverified.

| Task scope | Open | In progress | Closed provisionally | Exit rows in register |
|---|---:|---:|---:|---:|
| Week 1 | 0 | 0 | 1 | 0 |
| M0 | 14 | 20 | 6 | 21 |
| M1 | 61 | 1 | 0 | 44 |
| M1.5 | 13 | 0 | 0 | 15 |
| M2 | 43 | 0 | 0 | 19 |
| M3 | 13 | 0 | 0 | 2 |
| M4 | 5 | 0 | 0 | 0 |
| **Total** | **149** | **21** | **7** | **101** |

At intake there were 150 open tasks and 20 in progress. Only BD-010a moved to in progress. All seven
closures (BD-000, 010, 011, 012, 015, 021 and 030) remain provisional. The only tracked `record.json` found
was a test fixture. There are also 19 work-package epics and six milestone issues.

The missing work was concentrated at the joins between existing tasks. The changes to
[§57.7–57.20](../plan_parts/80_part_VIII.md#577-prove-the-archive-import) make the following test obligations
part of their owners' generated descriptions. Each requires positive, negative and logged execution in the
same unit of work. No duplicate task, new gate, changed threshold or weakened fallback was needed.

| Owners | Additional acceptance |
|---|---|
| BD-001, 040, 041, 046, 043 | Prove offline import, reproduce identities, errors and dated ownership, then export sets across the workspace boundary and read both cards through the CLI. |
| BD-008, 028, 022 | Compile complete requirements, bind external inputs and candidate, then reject missing evidence and empty decisions. |
| BD-014, 024, 031, 023, 027 | Execute the bound recoveries and KA revisions, count actual dispatch, validate the trace and reject malformed or substituted steps. |
| BD-060, 064, 136 | Check custody by day and year, exercise the real ticket reader, then reconcile authorized controls across preflight and supported ingestion. |
| BD-113 | Require paired economics, service and route feasibility, retry safety, consolidated value and offline verification in J1. |

The added prerequisites are BD-030 for 014, BD-003 for 040, BD-018/030/046 for 043 and BD-034/074/076/106
for 113. The changes preserved the 545 prior blocking edges, all earlier acceptance text, bootstrap eligibility,
estimates, priorities and milestone assignments. The generator updated 24 descriptions including reverse
references. All 202 titles, descriptions and acceptance fields and all 554 blocking edges were compared to
the export. The graph also sorted with all 177 child relationships and the implicit audit prerequisites.

**What to pick up first.** `bv --robot-plan` identifies the active BD-001 import as the immediate blocker for
five tasks. BD-043 and BD-103 are later points of convergence. `br ready --limit 0 --json` shows only two
unclaimed tasks, owner work BD-136a and the M2 projection BD-036. Finish the in-progress archive, recovery
and verification work while the owner handles the dated checkpoint. The graph alone cannot authorize an
early MCP implementation. The 21 items listed as orphans in the active view are all 19 epics and the two
externally driven filings BD-136a/152. Neither a graph forecast nor a count of busy tasks establishes an ETA.

## Verification record

The following are review runs on the same product source. Documentation and generated tracker text changed
during review. All Cargo builds and tests used the remote shim with one job. No operator files were used.

| Command | Observed result |
|---|---|
| `shasum -a 256 -c --quiet MANIFEST.sha256` in each bootstrap directory | 7/7 succeeded. Integrity of the listed files only. |
| `bash tests/e2e/gate-data-01/bd-000.sh week1-20261201` | Exit 0, 8/8 steps. Includes original archive bytes, both timestamp receipts, report reconstruction and three negative cases. No refetch. |
| `bash tests/e2e/bd-027/run.sh` | Exit 0, eight Rust steps and one Node step. Three malformed actions and one unbound argument as described above. |
| `python3 -B -I -m unittest discover -s tools/operator_sample` | 307 passed. |
| `python3 -B -I -m unittest discover -s tests/e2e/bd-152` and `python3 -B -I tests/e2e/bd-152/check.py` | 8 checker tests passed. Filing check exited 8, FWASTE-REF-536. |
| `cargo fmt --all --check` and `cargo fmt --manifest-path ingest/Cargo.toml --all --check` | Both exited 1. The same four core stream files differ in formatting (composition, parcels, quickstart and transform). |
| `cargo clippy --workspace --all-targets -j 1 -- -D warnings` | First attempt refused before execution. Retry exited 101 on `manual_range_contains` at [composition.rs:63](../../crates/fwaste-core/src/stream/composition.rs#L63). |
| `cargo clippy --manifest-path ingest/Cargo.toml --workspace --all-targets -j 1 -- -D warnings` | Exit 0. |
| `cargo test --workspace -j 1` and `cargo test --manifest-path ingest/Cargo.toml --workspace -j 1` | Neither suite produced a result. Remote admission, disk reservations and namespace setup returned 103 or 120. A locked main retry with both debug profiles disabled also returned 103. |
| `cargo test -j 1 --locked -p fwaste-cli --test quote_special --test doc_commands --test robot_docs_bd032 --test triage_doctor_bd031 --no-fail-fast -- --test-threads 1` | 13/13 passed on a compatible worker. Four quote, four command grammar, one robot-docs and four triage/doctor tests, including the one-second fixture and its three suggested actions. This does not measure sustained or national-scale performance. |
| `bash tests/e2e/gate-decide-01-m0-arm/bd-084a.sh` | Two exits of 8 with 0/21 logged steps. The first worker had rustc 1.94 where sysinfo required 1.95. RCH refused the retry for disk capacity before execution. The four passing quote tests above do not qualify the wrapper log. |

The owner preflight also completed 9/9 calls on `synthetic-month`, `synthetic-billing` and
`synthetic-billing-window`. To reproduce with a fresh output path, set `fixture` to one of those directories
under `tools/operator_sample/fixtures` and `inspection` to the path for the complete inspection.
The monthly example reconciled three tickets to 31,751,465,900,000 µg with zero residual.
Both checkpoint flags stayed false. Neither field approval nor a billing determination follows.

```sh
set -- --manifest "$fixture/package/manifest.json" --authorization "$fixture/authorization.json"
python3 -I tools/operator_sample/inspect_sample.py verify "$@"
python3 -I tools/operator_sample/inspect_sample.py inspect "$@" > "$inspection"
python3 -I tools/operator_sample/inspect_sample.py replay "$@" --evidence "$inspection"
```

`python3 planning/plan_tools/assemble.py` and `python3 planning/plan_tools/check12.py` completed. The checker
still prints three family names (GATE-GYM, GATE-SUB, GATE-TWIN) and five long lines. The assembly scan sees
the 19 WP ids in both work-package tables. In `planning/beads_gen`, `python3 gen.py`, `python3 coverage.py`
and `python3 sync.py` found no missing owners or exit/cap arms, no uncovered definitions under the text
heuristic and no remaining milestone inversions. The second sync needed zero changes. The coverage scan
recognizes 150 gate definitions. Direct comparison with all 151 registered ids (158 rows) also finds the
inline GATE-KILL-01 assigned to BD-155.

The changed files are Markdown, JSON and JSONL. After scanner timeouts, `BASH_COMPAT=5.0 ubs --ci
--no-auto-update --no-cache --format=json` on those paths reported no supported languages (exit 3, zero
files scanned). Use the plan, graph, JSON and document checks for this change.

`br sync --flush-only --json` exported 202 issues. `br dep cycles --json` and `bv --robot-insights` reported
zero cycles. The insights, `bv --robot-triage`, `bv --robot-plan` and `bv --robot-forecast all` outputs shared
one data hash. No clean-checkout `xtask check-agents-md`, independent promotion, sealer account drill, live
operator run, upstream parity test or release was performed.
