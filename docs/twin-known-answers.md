# Landfill known answers

A replay answers two distinct questions. Does the calculation agree with an
independent arithmetic check? Does it reproduce the active answer from the
specified inputs? A case can answer yes to the first and fail the second.

The [register](../registries/ka.toml) binds the seven cases in
[BD-024 §57.12](../planning/beads_gen/desc/BD-024.md) to the
[append-only lock](../registries/ka.lock). The [selector](../crates/xtask/examples/ka_select.rs)
checks the whole register, the requested ID, the active revision and the fixture
before returning any inputs. The [calculator](../ingest/crates/fwaste-ingest/src/compile/known_answers.rs)
lives in the separate ingest workspace. It receives the inputs and, when needed,
the pinned projection of the source rows over standard input. The expected values
stay on the caller's side of that boundary.

| KA-WST | What to check |
|---|---|
| 63 | Count historical and annual disposal once each. The remainder of 1.2 million metric tons supports six years at the specified rate. |
| 64 | Joint support from 1.0 to 1.8 million metric tons implies 5 to 9 years. |
| 64b | The second state observation narrows the result to 3.0 to 3.4 million metric tons and 15 to 17 years. |
| 64c | The federal range ends at 3.4. The state range starts at 4.5. Expect exit 4 and `FWASTE-REF-904` with both members and the next action. |
| 65 | The interval from 5 to 9 years ends strictly before 10 to 14. Comparison with 8 to 12 is indeterminate. |
| 76 rev 2 | Compare the California unit ruling with the retained archive. The active answer does **not** reproduce. Original B4 bytes also remain unauthenticated. |
| 92 | Retain both negative balances in the 54-site Texas comparison. Check quartiles and both endpoints of the median interval. |

These are arithmetic and provenance checks. None establishes a facility's usable
capacity, authority to accept waste, calibrated density or closure date.

## Reproduce the checks

Use the repository root. Build both examples through the configured Cargo shim on
a worker matching the host. These commands use an Apple Silicon host. On Linux
set `target` to the worker's matching Linux target. The separate workspace has
its own lock. Here RCH returns both examples under the repository target
directory. If the worker returns executables to another directory, set the
two paths to those returned artifacts.

```bash
target=aarch64-apple-darwin
cargo +1.98.0 build -j 1 --locked --target "$target" -p xtask --example ka_select
cargo +1.98.0 build -j 1 --locked --target "$target" --manifest-path ingest/Cargo.toml \
  -p fwaste-ingest --example ka_twin
export FWASTE_KA_SELECT="$PWD/target/$target/debug/examples/ka_select"
export FWASTE_KA_TWIN="$PWD/target/$target/debug/examples/ka_twin"
test -x "$FWASTE_KA_SELECT" && test -x "$FWASTE_KA_TWIN"
bash tests/e2e/bd-024/run.sh KA-WST-64c
bash tests/e2e/bd-024/run.sh --negative
```

Cases 63 through 65 and the three negative tests need no source captures.
`--negative` uses private copies to exercise stale revision 1 of case 76,
a missing case 64c with its lock rows removed, and a changed lock. Rejection
requires the expected code (541, 541 and 538 respectively) and exit 8.

Cases 76 and 92 need the December 1, 2026 EPA filings and the P02 tables in
`.mor/run-20261130T2200Z/repro/P02-SB-landfill-identification/`. California reads
`data/week1/week1-20261201/warc/ca.swis-fetch.warc.gz` and `ca_swis_disposal_activities.csv`
in P02. Texas needs `frs_tx_programs.csv`, `tx_as187_fy2024_landfills.csv` and
`tx_joined.csv`. By default the driver reads `epa.ghgrp_hh_tt-rows.warc.gz`
and its index beside the California archive. You can also
[read the admitted federal mirror](#replay-from-the-admitted-federal-mirror).
Keep the files in the local, excluded trees. The runner works
offline. It verifies the original input digests, rebuilds the joins and checks
a second digest over the complete calculation inputs. An unavailable source
cannot pass a case.

```bash
bash tests/e2e/bd-024/run.sh KA-WST-92
bash tests/e2e/bd-024/run.sh KA-WST-76 2
bash tests/e2e/bd-024/run.sh --matrix
```

The last two commands should exit 8 on the retained comparison. The matrix
continues through Texas after the California failure. Do not discard nonzero
exits. The run prints the private evidence directory on stderr. There,
`steps.jsonl` contains ADR-VER-04 records and each SHA-256 filename contains the
corresponding envelope. Inspect the case envelope for revision, digests, exact
values, display precision, controls and any differences. The final record
reconciles requested, selected, executed and verified IDs. An expected refusal
such as 64c counts only when its exit, evidence, values and next action agree.

On December 21, 2026, both local matrix runs selected and executed **7 of 7**
and verified **6 of 7**. Each case produced exactly the same envelope bytes
alone and in each matrix. The 11 runs included the negative tests and a
direct request for stale revision 1. All 43 logged steps matched their
saved envelopes. Both matrices exited 8 for case 76.

The [driver](../tests/e2e/bd-024/run.py) passes every log back through
`fwaste_verify::e2e::check_steps` and reopens each envelope. These are local
checks. The independent runner must still supply the trusted command bindings,
execute the cases from a clean checkout and verify the resulting records.
The matrix cannot close BD-024.

## Replay from the admitted federal mirror

If the original federal capture is offline, use the
[restored store](../README.md#rebuild-the-native-twin-inputs-from-an-admitted-mirror)
with the same private state files and the two native examples above.
Supply a new directory for the pages or reuse a complete, private export.

```bash
hh=(--hh-store data/bd001-public/store --pages data/twin-pages
    --mirror-binary data/bin/fwaste-mirror)
bash tests/e2e/bd-024/run.sh KA-WST-92 "${hh[@]}" --as-of 2026-12-01T05:44:05Z
bash tests/e2e/bd-024/run.sh --matrix "${hh[@]}" --as-of 2026-12-01T05:46:49Z
```

The first command reproduces the 54-site Texas calculation, including
both negative balances. The second runs seven cases and returns exit 8.
California still differs on the median, empty intersections, survivors,
pair count and robust orders. The original B4 file remains unauthenticated.
At a cut between those commands the California case returns exit 5 with
the earliest SWIS capture time and the matrix continues through Texas.
The cut applies to the admitted federal pages and California capture.
It does not redate the P02 benchmarks or the historical B4 release.

The driver checks the inventory and asks the native mirror to read all
97 HH pages at the requested cut, even with saved pages. Both calculations
use that one set of observations. An available EPA archive cannot stand
in for a failed mirror read. Restore missing inputs on `FWASTE-REF-253`.
On `FWASTE-REF-530`, compare the inventory and page digests with the
admitted release before retrying in a fresh directory.

Inspect `federal_mirror` for the actual cut, admission time, count and
inventory digest. `programs` includes the mirror executable digest.
`locked_projection_sources` retains the original archive identifiers that
the register binds to the calculation. On this path `federal_archive_read`
and `export_authorized` are both false. Keep the private evidence local.

## California and the unit conflict

The [B4 analysis](../planning/brenner/analyses/B4_twin_gym_agency_wedge.md)
and [cross-examination](../planning/brenner/analyses/X1_codex_crossexam.md)
describe the historical comparison. For 2023 open municipal reporters, join
by Federal Registry ID to active solid waste landfill activities. Require
cubic yards and known capacity on every included activity, a positive sum
and a latest measurement dated 2019 or later. This is a different cohort
from the P02 join that permits a spatial fallback.

The archived state disposal projection agrees with P02 field for field,
including multiplicities. That agreement does not authenticate the original
November 30 B4 file. The pinned December 1 comparison uses 21 sites and 1,118
disposal source rows. The earlier clock subtracts all available years before
the state date's year, then a fraction of the current year using the ordinal
day divided by 365. When the current year is missing it uses the 2021–23 mean
rate. Six dates fall after 2023. For four of those the historical calculation
omits at least one whole intervening year. The envelope also shows separate
sensitivity checks filling the gap with one or two times that mean.

The median uses all 21 sites. Require positive remaining mass and a mean rate
above 50,000 metric tons per year for the 20 interval comparisons. Vary reported
design mass by ±25%, floor the federal lower bound at zero and convert state
volume using the 0.50–0.90 band on the specified mass basis. Divide by the
same annual rate to express each member in years. Intersect the two intervals.
Two sites have a strict order only if the earlier upper endpoint is below the
later lower endpoint.

| Basis | Median mass per cubic yard | Empty intersections | Retained sites | Strictly ordered pairs |
|---|---:|---:|---:|---:|
| Historical metric control | 0.777726 t | 3 | 17 | 95 / 136 |
| Active short-ton basis | 0.857296 st | 2 | 18 | 113 / 153 |

One short ton is exactly 0.90718474 metric tons. The active revision specifies
short tons while retaining the earlier numerical answers. The metric control
reproduces the published numbers. Relabeling that control would change the
meaning of both the median and the interval test. The driver reports
`FWASTE-REF-531` and keeps revision 2 locked. Even a numerical match to this
comparison alone would still lack the requested B4 source authentication.
Recover those source bytes and resolve the unit and date treatment by a new
ruling before qualifying case 76.

### Which comparisons change?

Keep the same 20 eligible sites on both sides. Among their 190 pairs, 95 keep
their strict order, 38 still overlap and 37 still lack two nonempty intervals.
All 17 pairs involving one newly comparable site become readable. Fifteen
have a strict order and two overlap. Three other pairs move from overlap to
strict order. **No pair reverses.** An endpoint shared by two intervals counts
as overlap.

To see the changes, run the local diagnostic on the two pinned archives.
Keep the output private under the SWIS terms. For a restored federal mirror,
add the `"${hh[@]}"` arguments from the [mirror example](#replay-from-the-admitted-federal-mirror)
instead of supplying `--warc`. Use `--swis-warc` for a different location of
the same state archive.

```bash
python3 -I -B tools/decision_checks/check.py california-basis --as-of 2026-12-01T05:46:49Z |
  jq '.result.sensitivity | {metric_to_short, metric_to_two_rates, omitted_site_years}'
```

Each changed pair identifies the left and right federal reporters.
`left_shorter` means the entire left interval ends before the right interval
begins. Read the two entries in `.result.sensitivity.sites` for the measurement
dates, exclusion reasons, exact intervals in years and missing whole years.
A null intersection cannot support an order. The only excluded reporter
misses the mean-rate threshold. The median still includes it.

There are two separate questions.

- **What does the band mean?** A range of 0.50–0.90 st/cy is
  0.45359237–0.816466266 metric t/cy. Converting both endpoints preserves
  every site's interval. Reusing 0.50 and 0.90 with a different unit changes
  the physical assumption and produces the 20 changed pairs above.
- **What fills the missing years?** Four sites lack seven whole years in
  total. Subtracting one or two annual loads at the 2021–23 mean for each
  omitted year changes two short-ton intersections and no short-ton pair
  relation. At twice the mean, one historical metric ordering becomes an
  overlap, leaving 94 of 136. The checks hold eligibility fixed and assume a rate
  for years without observations.

The case 76 receipt includes aggregate counts under `controls.sensitivity`.
The local diagnostic also shows the changed pairs and the site calculations.
It can complete while the benchmark correctly refuses the comparison.

## Texas and the denominator

Rebuild the Texas grade A/B links and compare them against the saved P02 rows.
Use the historical and annual EPA tables together. Repeated reports of the
same total for a disposal year count once. The projection includes 2,121
source rows. Carry eight months of the 2023 annual mass to August 31, 2024,
convert the signed remainder to short tons and divide by the state quantity.
Both negative balances are contradictions. Retaining them gives a median
of 1.014530. Removing them would leave 52 ratios and change the median to
1.026991. Omitting the annual table yields a historical diagnostic of
1.259057 and fails the coverage check at every site.

The [archive reader](../tools/decision_checks/twin_bench.py) preserves the
saved row order and draws 2,000 samples of size 54 with replacement using
Python `Random(20261130)`. Both implementations use the same explicit index
vectors and compute the medians separately. Sorted bootstrap ranks 50 and
1,950 (one-based) give 0.89 to 1.14 at the required precision. Interpolated
quartiles give 0.71 and 1.29. The driver checks the exact fractions and the
digest of per-site results before rounding. Agreement on a printed median
alone cannot pass this check.
