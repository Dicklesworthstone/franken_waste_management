# Reconcile a month of scale tickets

Start with the 200-row March 2027 example. On March 14 the reported placements
exceed the weighed receipts by 4,000 lb. An April 2 correction removes that
difference. The replay keeps the April 1 answer reproducible. It also finds three
ticket patterns that merit review. None establishes what anyone owes.

This is the [BD-064](../planning/beads_gen/desc/BD-064.md) calculation in
[core](../crates/fwaste-core/src/stream/quickstart.rs), read through the
[field preflight](../ingest/crates/fwaste-ingest/src/field/join_report/ticket_month.rs).
The example only admits synthetic evidence. The registered Shadow command remains
reserved for M1. A real file requires [the approved drop path](field/drop-admission.md).

## Reproduce the example

Use Bash, Python 3.11 or later, GNU timeout and the project Cargo shim. On Apple
silicon use a compatible remote Mac. Keep remote compilation required. A Linux
worker can run the Rust tests there but cannot supply a native Mac executable.
If the runner changes, make a new replay and retain the earlier program pins.

```bash
set -euo pipefail
umask 077
export RCH_REQUIRE_REMOTE=1
target=aarch64-apple-darwin
cargo +1.98.0 build -j 1 --locked --target "$target" -p xtask --example ka_select
cargo +1.98.0 build -j 1 --locked --target "$target" --manifest-path ingest/Cargo.toml \
  -p fwaste-ingest --example ticket_month
export FWASTE_KA_SELECT="$PWD/target/$target/debug/examples/ka_select"
export FWASTE_TICKET_MONTH="$PWD/target/$target/debug/examples/ticket_month"
test -x "$FWASTE_KA_SELECT" && test -x "$FWASTE_TICKET_MONTH"
runner=tests/e2e/gate-stream-04/bd-064.sh
bash "$runner" --fixture | "$FWASTE_TICKET_MONTH" 2027-04-01T00:00:00Z \
  | jq '.result.preflight.reading.report | {total_tickets, input_rows, leakages, monitor_events}'
```

The [replay](../tests/e2e/gate-stream-04/check.py) creates the CSV in Python and
pipes it into the actual Rust example. Every invocation gets a fresh private
`data/bd-064-*` directory. Keep its printed path and the digest of `replay.json`
with the run. The auditor checks program hashes against that receipt, checks the
step stream with `fwaste_verify::e2e::check_steps`, regenerates each input, recomputes
the version and selection hashes, checks every daily mass and reruns both
successful and refused inputs against the original envelope bytes. The receipt can
detect drift. It cannot establish who operated the programs.

```bash
bash "$runner"
python3 -I -B -m unittest discover -v -s tests/e2e/gate-stream-04
# Set EVIDENCE to the exact directory printed by the replay.
bash "$runner" --audit "${EVIDENCE:?use the recorded run directory}"
```

The usual run has 18 steps. Eight accepted inputs exercise 20 days each.
Ten refusals exercise contradictory and orphaned revisions, ambiguous mass units,
an incomplete utilization band, the wrong site, reported data supplied to Sim,
an impossible clock, an unweighed load, inconsistent weights and a missing
special-waste profile. Each refusal carries a next action. The separate
[mutation tests](../tests/e2e/gate-stream-04/test_trace.py) change valid native
reports and recalculate their outer digests before checking rejection.

## Interpret the controls

| Measure | April 1 cut | April 2 cut with correction |
|---|---:|---:|
| Deliveries visible, including all versions | 200 | 201 |
| Rows in the active versions | 200 | 200 |
| Distinct ticket IDs | 199 | 199 |
| Weighed receipts, lb | 4,027,500 | 4,027,500 |
| Attributed placements or outbound mass, lb | 4,031,500 | 4,027,500 |
| Receipts minus placements, lb | −4,000 | 0 |
| Days with negative residual | 1 | 0 |
| Incoming waste scenario, cy | 2,237.50–4,027.50 | 2,237.50–4,027.50 |

Review the following source rows in the output of `--fixture`.

* March 5, `T-202703-0044`. The same paid ticket appears twice. One physical
  ticket contributes mass. A third delivery changes the audit count alone.
* March 11, `T-202703-0103`. A commercial gate-fee load has no price line or
  billed amount. Check the applicable service and later invoices.
* March 14, `T-202703-0140`. Placement is 4,000 lb high until the next-day
  revision of the April 1 export. The original monitor retains −1,814,369,480,000 µg.
* March 16, `T-202703-0158`. Stored tare exceeds that vehicle’s monthly median
  by 2,500 lb. Inspect the tare history before inferring a loss.

The monitor flags each negative day and runs of at least three consecutive
days with the same nonzero sign. Missing dates break a run. The test shifts
100 lb from March 2 to March 1 and verifies that both monthly mass totals still
match while the daily comparison catches the shift.

## Input and time rules

This mapped UTF-8 dialect accepts at most 16 MiB, with fixed column order,
unquoted fields, no padding or embedded controls, and either LF or CRLF endings.
The first 17 columns form the batch dialect. Column 18, `placement_role`, is
optional. Dated reads append the last three fields even without the role.

```text
ticket_id,date,timestamp_minute,lane_id,scale_class,tare_source,vehicle_id,account_token,source_class,commercial_treatment,profile_id,gross_lb,tare_lb,net_lb,placed_lb,billed_usd,price_line_count,placement_role,site_id,known_at,corrects_known_at
```

The [dated reader](../crates/fwaste-core/src/stream/quickstart/replay.rs) takes
one declared site and month. The date and minute are UTC. `known_at` is the
first observable instant for this version. An original has a blank
`corrects_known_at`. A correction supplies a complete replacement row and points
to the immediately preceding version of that ticket. The newest visible version
wins. Identical deliveries of that version count once in mass. Equal payloads
under different ticket IDs remain distinct. Conflicting ties, gaps in the
correction chain and forks fail. A correction after the cut leaves the earlier
result unchanged, even if the file arrives in reverse order.

All calculations retain micrograms, using 453,592,370 µg per lb. The incoming
waste calculation uses short tons, 2,000 lb per st. If W is incoming waste in st,
U is unclassified incoming mass in st and the assumed waste-only utilization
factor lies in [L,H] st/cy, the interval is [W/H,(W+U)/L] cy, rounded outward to
hundredths. Declared ADC and daily cover have their own totals. A missing role
remains unclassified. Gate fees and customer type cannot establish placement role.
The mixed-role example has 3,972,000 lb of waste, 18,000 lb of ADC, 18,500 lb of
daily cover and 19,000 lb unclassified. With L = 0.50 and H = 0.90 the bounds
are 2,206.66 and 3,991.00 cy. These are scenarios. No permitted capacity, cell
depletion or remaining life follows from them.

See [custody](ticket-custody.md) for movements across a site boundary and
[operator sample controls](field/operator-sample-contract.md) for multi-table
reconciliation. These local checks are separate from independent gate qualification.
