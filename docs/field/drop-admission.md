# Read an approved scale export

A [ticket month](../ticket-month.md) can establish a daily mass balance for one
site. For an operator export, the collector must also show which file was
approved, under which mapping, and whether access is still allowed. This page
describes the Rust library boundary for [BD-135](../../planning/beads_gen/desc/BD-135.md)
and [BD-136](../../planning/beads_gen/desc/BD-136.md). All repository examples
use fictional data. No operator consent or external access is implied.

## From arrival to use

1. The trusted collector obtains a read-only `ConnectorGrant`. An allowed export
   kind, issuance no later than receipt and an active grant are required at
   intake. An unauthorized kind, a revoked grant and a write-capable scope fail
   before admission. Keep raw credentials out of input fields and error logs.
2. `ingest_file_drop` records a quarantined receipt. Its fingerprint covers the
   drop ID, original bytes and length, arrival time, kind, tenant, grant ID,
   schema mapping and state. `map_drop_schema` needs a positive schema check and
   a stable mapping reference. Remapping an admitted file fails.
3. For `ScaleHouseTickets`, derive the map using `ticket_schema_map` on the
   entire `TicketMonthScope`. The map fixes the declared site, UTC month,
   scale reporter, evidence class and utilization assumptions. The collector
   supplies the mapping review. The actual CSV still passes through the strict
   ticket parser when read.
4. `admit_drop_to_compartment` checks that the same tenant and grant ID still
   cover that kind. Consent must be present with a valid digest, positive
   retention and signing date on or before the UTC receipt date. A calendar
   date alone cannot establish the time of signing within that day. The owner
   must resolve that detail when authorizing the collection.
5. Insert with `TenantCompartment::insert_admitted`. A byte-identical receipt
   retry is harmless. A different receipt under an occupied ID fails. Loading
   a serialized compartment does not waive the receipt, key or tenant checks.
6. The approval authority records `ExportDrop::approval_digest` outside the
   untrusted file. The digest binds `fwaste.drop_approval.v1`, the entire
   approved grant, the admitted receipt fingerprint and the exclusive expiry
   in Unix seconds. The collector must authenticate the approval separately.
   Computing a new digest from whatever arrives cannot establish consent.
7. On each access pass a `DropRead` with the current grant, original drop ID,
   approved digest, expiry, historical `as_of` and current `checked_at`.
   `reported_tickets` calls `verify_bytes` before parsing. Only a matching
   scale export with reported scale evidence can produce a Shadow reading.
   The preflight preserves both fingerprints, tenant, drop, expiry, observation
   cut, evidence class and report. Keep the entire result private.

## Two clocks

Suppose a file arrives April 1 and authorization ends at midnight April 8 UTC.
On April 7 one can inspect its April 1 contents. At midnight April 8 even an
April 1 replay is refused. Changing the grant or extending expiry requires an
independently approved binding. The implementation conservatively caps a
retention day at 86,400 seconds from receipt. Use the earlier authorized limit
if the actual agreement is stricter. Neither the wall clock nor the approval
comes from a row in the export.

The cut must be at or after arrival and no later than the access check. A
revision dated April 2 in bytes received April 1 is invalid even in a later
replay. A later export needs its own arrival receipt. For a synthetic history
the cut can move through all supplied versions without a collector.

## When to stop

| Code | Check before retry |
|---|---|
| `FWASTE-REF-303` | Request a read-only file-drop scope. |
| `FWASTE-REF-250` | Check grant issuance, allowed kinds, consent, approval and revocation with the owner. |
| `FWASTE-REF-705` | Block and audit an attempted tenant or PublicTwin crossing. |
| `FWASTE-REF-254` | Reconcile the schema and evidence class in quarantine. |
| `FWASTE-REF-253` | Supply the expected receipt at a cut where it exists. |
| `FWASTE-REF-511` | Stop access at expiry and request an authorized new collection if needed. |
| `FWASTE-REF-530` | Reopen the approved bytes and compare digests. |
| `FWASTE-REF-532` | Resolve conflicting receipts or revisions at the source. |

The `fwaste.export_drop.v2` digest binds mapping and state. An old digest
cannot vouch for those fields. Preserve older receipts for audit within
retention, then reingest from the authorized source under a fresh review.
Never edit a receipt to make the digest match.

A ticket-only preflight cannot establish account profitability, cell airspace
consumption, route-level leakage or financial lift. The separate
[operator sample contract](operator-sample-contract.md) covers the wider
join, native controls, invoices, credits and disputes. The library does not
obtain a DPA, verify an external signature, provision tenant storage or perform
the operator’s retention workflow.

Use the [two-reader comparison](reader-comparison.md) to check those mapped
populations. It follows the supplied evidence links without inferring a match
from a route day or an account’s invoice period.

## Check a sample at a date

The separate `fwaste-mirror field-join-report` simulation accepts the compact
[sample bundle](../../ingest/crates/fwaste-ingest/src/field/join_report.rs).
It runs locally with synthetic inputs. A consent reference in this file has
no authority to admit an export. Keep the owner’s approval, actual checkpoint
record and private source files in the authorized compartment.

On a Mac with an approved Apple Silicon worker, use its returned binary
or set `mirror` to the verified executable for the target machine.

```bash
export RCH_REQUIRE_REMOTE=1
cargo build -j 1 --locked --target aarch64-apple-darwin \
  --manifest-path ingest/Cargo.toml -p fwaste-mirror --bin fwaste-mirror
mirror=target/aarch64-apple-darwin/debug/fwaste-mirror
for day in 2027-04-11 2027-05-31 2027-06-04
do
  "$mirror" field-join-report --no-sample-m1 --checkpoint-date "$day" \
    --m1-deadline 2027-05-31
done
```

In this example April 11 gives `awaiting_sample`. The May 31 scenario shows
`KILL-WEDGE-DATA`, which defers live Shadow work to M3. The June 4 scenario
retains June 4 as the check date. A sample must have arrived by both dates.
A request made before receipt gives `FWASTE-REF-253` with the requested date.
No run signs a checkpoint. Successful responses carry
`checkpoint_recorded=false` and `owner_consent_verified=false`.

The optional `--m1-deadline` checks the planned date. Moving it earlier or
later returns exit 2. Use `--checkpoint-date` for a different evaluation day.
The CLI has no registry of approved studies. Naming `--design-kind cluster`
alone gives `FWASTE-REF-444`. A contrast-only study cannot establish causal
lift and gives `FWASTE-REF-445` on that request.

The library fixture has one correction and four effective tickets totaling
28.25 short tons. Placement records explain 28, leaving 0.25 unplaced.
Seven observed lifts and six billed lifts leave one lift for review. The
fixture attributes an exact mass to one dedicated account. Two others share
route loads. Asking for either shared account’s exact mass gives
`FWASTE-REF-230`. A coverage threshold is evaluated on integer counts before
display rounding. Even full coverage cannot establish permitted airspace,
a billing entitlement or a causal financial effect.

Ticket replacements need a single chain within one site. The reader refuses
forks, cycles, missing predecessors, negative masses, empty ticket populations
and placements at a different site. It fingerprints all four input tables.
Permuting rows keeps the fingerprint. Moving mass between tickets can leave
the total unchanged and still changes the fingerprint.

## Check the library

Run from the repository root. The tests exercise the
[connector](../../ingest/crates/fwaste-ingest/src/field/connector.rs), read-only
lint, [admission regressions](../../ingest/crates/fwaste-ingest/tests/field_admission.rs)
and [reported and synthetic reads](../../ingest/crates/fwaste-ingest/tests/gate_stream_04.rs).

```bash
export RCH_REQUIRE_REMOTE=1
cargo test -j 1 --locked --manifest-path ingest/Cargo.toml -p fwaste-ingest \
  --test gate_stream_04 --test gate_field_01_bd135 --test field_admission \
  --test gate_field_02_bd136 --test field_timing --test mapped_sample -- --test-threads 1
```

To check the thirteen synthetic steps together, run the following in Bash with
the repository’s Cargo shim. Keep the output in a new private directory.
The [checker](../../tests/e2e/gate-field-02-m1-checkpoint/check.py) derives
join multiplicities from the fixture keys. It checks the residuals, shared
mass bounds, decision scope, refusal actions and the claims withdrawn by both
fallbacks. The second command changes the fresh log and recomputes its digests
to check that an altered decision still fails.

```bash
umask 077
export RCH_REQUIRE_REMOTE=1 FWASTE_E2E_RUN_ID="bd-136-$(date -u +%Y%m%dT%H%M%SZ)-$$"
mkdir -p data
out=$(mktemp -d data/checkpoint.XXXXXXXX) || exit 5
gate=tests/e2e/gate-field-02-m1-checkpoint
bash "$gate/bd-136.sh" >> "$out/steps.jsonl" &&
  python3 -I -B "$gate/test_check.py" < "$out/steps.jsonl"
```

Keep operator data, approvals and replay logs out of git and remote build
inputs. These tests use artificial grants and do not meet the independent field
gate or the owner’s sample requirement.
