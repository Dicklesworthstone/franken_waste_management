# From scale receipts to daily and yearly mass

A retry must never create a second load. Two trucks with different ticket IDs can
legitimately bring the same weight on the same day. A reused ID with a changed
weight, lane or source literal needs reconciliation before either version can
support a total.

## Site receipts

Use [`rollup_scale_tickets_at`](../crates/fwaste-core/src/stream/parcels.rs) with
a slice of effective `ScaleTicket` observations, one `SiteId` and a transaction
time. Select the applicable version of any corrected ticket in the journal first.
The reader neither chooses a winner among conflicting versions nor writes a
correction.

1. Select the site and rows whose `known_from` is at or before the cut. With no
   visible rows the answer is `None`. A weighed zero remains an observation.
2. Group the selected rows by ticket ID. Compare every field before aggregating.
   Identical retries count once. A changed payload returns `FWASTE-REF-532`.
3. Require a complete ticket, nonnegative gross, tare and net, and exact
   `gross − tare = net`. Special waste needs a profile reference. Its presence
   alone gives no authority to accept waste.
4. For this account, use as-received mass with a certified static scale or a
   state-cleared in-motion scale. The tare may be weighed or stored. An estimated
   tare, a volume-derived quantity or an uncleared scale cannot supply exact mass.
5. Add integer micrograms on the receipt date. Sum those days by calendar year.
   Check both boundaries. The report stores exact quantities as decimal strings.
   The pound and kilogram counters only count explicit source literals. Full
   scale tickets already carry converted micrograms, so both counters are zero.

For example, the [site test](../crates/fwaste-core/tests/gate_stream_01.rs)
delivers five rows. One belongs to another site, one is a retry and one is a
later change to the lane. At the first cut there is one 12 t receipt on December
31. At the second there is another 12 t receipt on January 1. Only when the new
lane becomes visible does the report refuse the conflict. The dates and loads are
synthetic. Receipt dates cannot establish the lift, cell, role or placement time
needed for a settlement or gas model.

## Which load entered the cell?

Use [`reconcile_cell_entries_at`](../crates/fwaste-core/src/stream/parcels/entries.rs)
for directly weighed, whole loads. Supply a receiving site, the date and knowledge
cut, effective scale tickets, the site's cell-entry movements and the corresponding
parcels. The movements select the loads. A receipt with no movement cannot establish
a placement. With no visible movement the function returns `None`.

The [year-boundary test](../crates/fwaste-core/tests/gate_stream_01/entries.rs)
uses two tiny amounts so that every microgram is visible. Both tickets are dated
December 31, 2024. The arrivals are on different days in 2025.

| Evidence available | All placed (µg) | Waste only (µg) |
|---|---:|---:|
| January 1 entry | 10 | 10 |
| Both entries | 40 | 40 |
| Both entries and the first load's approved cover role | 40 | 30 |

Each returned entry names its movement, scale ticket, parcel and original placement.
The effective role can change after approval. The receipt date, amount, source,
material and gate treatment remain fixed. `placed` groups **all** roles by placement
day and year. `waste_only` applies the role filter at the requested date and cut.

Use separate evidence for a split, rehandle or blend. This reader rejects a second
movement that tries to reuse a ticket or parcel, even under a new movement ID.
Scale, lane, tare, ticket observation, source axes, receiving cell and dates must
agree. It compares all three weights on each load before adding any of them.
Two opposite discrepancies still fail with FWASTE-REF-146. The evidence identifies
the first affected movement, ticket and parcel in movement-ID order. This check
cannot establish that every movement was supplied.

## Facility and cell boundaries

Pass `external_custody_at` the movements, the node names inside the boundary, a
half-open date interval `[start, end)` and an inclusive transaction cut. Replays
use the movement ID. Both endpoints inside means an internal movement. Only one
endpoint inside means a crossing. A label such as `internal_transfer` cannot
override the endpoints.

The [boundary example](../crates/fwaste-core/tests/gate_stream_01/custody.rs)
uses these events for January 1, 2025.

| Event | System consisting of the yard and cell | Cell alone |
|---|---:|---:|
| Road to yard, 10 kg | +10 kg | Outside |
| Repeated delivery of the same receipt | No change | Outside |
| Yard to cell, estimated soil | Internal | Unweighed crossing |
| Cell to road, 1.25 kg | −1.25 kg | −1.25 kg |

The site report counts one entry, one exit and one internal movement. The net
is 8.75 kg. At the cell, `FWASTE-REF-109` withholds the exact result because the
soil crosses the boundary. An empty observation window returns `None`. An
internal movement alone gives a known zero contribution to the boundary. Neither
answer proves journal completeness. This account covers custody movements only.
A physical site balance also needs water, gas, stocks and other boundary flows.

## Reading an earlier parcel

Use `measurement_as_known_at` to see whether a parcel existed, was unmeasured,
had a claim interval or had a recorded weight. `custody_mass_as_known_at`
returns exact mass only in the last case. Linking a scale observation preserves
the earlier interval even if the measurement falls outside it. Before the
observation, the reader exposes neither its amount nor its ticket ID or time.
An identical retry is safe. A different observation requires a journal correction.
Billed lifts, pulls, loose cubic yards and container-days remain contract quantities.

Every cell placement needs a cell, zone, lift, date and role. Use
`placement_role_as_of(valid_on, known_at)` to ask which approval applied on a
date according to the record available then. For example, a January 3 approval
for alternative daily cover followed by a January 5 daily-cover decision can
later acquire a January 4 amendment. That amendment changes January 4 only
after it arrives. January 5 keeps its own role. The history checks the parcel
and previous role of each event against the approvals known when it was entered.
The original material, source and commercial treatment remain separate.

## Reproduce the check

Run in Bash at the repository root with the configured Cargo shim and Python 3.11
or later. The script runs the Rust implementation directly under
[§57.20](../planning/beads_gen/desc/BD-060.md).
It checks every step against the run ID, recomputes the evidence digests and checks
each expected refusal and action. The second command challenges that reader with
the same transcript, including shifts of one microgram between dates that leave
the total intact. Keep the output in the ignored data directory. The direct
run allows 30 minutes for Cargo plus the configured RCH wait for a worker.

```bash
set -euo pipefail
umask 077
mkdir -p data
out=$(mktemp -d data/tickets.XXXXXXXX)
export FWASTE_E2E_RUN_ID="bd-060-${out##*.}"
source tests/e2e/bd-027/cargo_wait.sh
seconds=$(fwaste_trace_cargo_seconds)
timeout -k 10 "$((seconds + 100))" bash tests/e2e/gate-stream-01/bd-060.sh | tee -a "$out/steps.jsonl"
timeout -k 10 160 python3 -I -B tests/e2e/gate-stream-01/test_trace.py < "$out/steps.jsonl"
```

The seed is 60. The load identifier combines the seed and the original sequence
number before delivery. Store this identity with each input when permuting it.
The reference calculation converts tenths of a pound with 45,359,237 µg per
tenth and whole kilograms with 1,000,000,000 µg per kilogram. It totals the
original day indices and years independently. It converts the engine's reported
dates back to indices by counting month lengths, including leap years.

| Check | Expected result |
|---|---:|
| Distinct source loads | 1,000,000 |
| Pound / kilogram literals | 500,663 / 499,337 |
| Occupied reporting days | 936 |
| 2025 mass (µg) | 3,728,588,979,319,558,026 |
| 2026 mass (µg) | 3,727,288,345,680,092,712 |
| 2027 mass (µg) | 3,720,296,294,154,450,019 |
| Total (µg) | 11,176,173,619,154,100,757 |
| Load to day / day to year residual (µg) | 0 / 0 |
| Reordered deliveries including three retries | 1,000,003 |
| Day / year discrepancies after replay | 0 / 0 |

The total exceeds signed 64-bit range. The report must survive a canonical JSON
round trip and reproduce identical bytes after replay. Its digest identifies the
allocation by support. Retain the source observations separately to establish
which tickets contributed.

In a second test, shifting one kilogram from December 31 to February 29 preserves
the annual and grand totals. Exactly two days must disagree. Moving that
kilogram from January 1 of the next year instead changes two days and two years.
Additional cases exercise invalid days, negative loads, sub-quantum weights,
conversion overflow and overflow while adding two individually valid loads.
Both overflow paths return the core arithmetic error. The corresponding test step
succeeds only when neither call produces a report.

The script expects 28 named steps. Five report successful checks and 23 exercise
typed refusals. The [reader](../tests/e2e/gate-stream-01/check.py) regenerates the
million source weights from seed 60 and computes each calendar day's total with
Python integers. It compares the three years separately and uses all 936 days to
reconstruct the report digest. It also recalculates the leap-day example and both
receipt reports in observation order.

The reader must accept the original and reject each damaged copy, even when
the evidence digest is recalculated. One moves a microgram between years. Another moves it
between two days of the same year and supplies that new report digest for both
passes. Both changes preserve the grand total.

Two refusals use the same code for different one-microgram errors. A scale
ticket declares a net weight one microgram above gross minus tare. A separate
boundary account declares a residual one microgram below inflow minus outflow.
The reader checks the full reason for each refusal and the next action.
Changing an amount to balance either account must fail the check. Replacing
the inequality with an equals sign must fail even if all the amounts agree
with the original transcript.
The reader also rejects unexpected fields. For example, an added success flag
would contradict a refusal even if the rest of the record were intact.

The same Cargo run generates and shrinks cases for allocation, scaled versus
estimated movements, service measures, observation cuts and transfer boundaries.

These are development runs in `fwaste-core::stream`. BD-060 stays open until the
M1 stream types pass the check after migration and an independent gate record
passes offline verification. The tests use generated inputs. They establish no
operator's actual load volume, billing or regulatory compliance.
