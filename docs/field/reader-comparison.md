# Compare the two sample readers

Two tickets and three stops share one route day in the
[synthetic month](../../tools/operator_sample/fixtures/synthetic-month/README.md).
Matching every stop to every ticket would create six pairs. The exported links
support four. The fourth stop has two candidates and no observed match.

The [comparison command](../../tools/operator_sample/compare_readers.py) checks
the owner inspection and the [Rust field reader](../../ingest/crates/fwaste-ingest/src/field/join_report/mapped.rs)
against the same source occurrences. Both readers can agree while a declared
control is wrong. Check `controls_reconciled`, every residual and the unsupported
fields before interpreting `status: agreed`.

## Run the synthetic comparison

Use a verified executable for the machine running the comparison. Build before
bringing any private data into scope. On an Apple Silicon host with a matching
remote worker, run these commands from the repository root in Bash.

```bash
set -euo pipefail
umask 077
export RCH_REQUIRE_REMOTE=1
target=aarch64-apple-darwin
cargo +1.98.0 build -j 1 --locked --target "$target" -p xtask --example ka_select
cargo +1.98.0 build -j 1 --locked --target "$target" --manifest-path ingest/Cargo.toml \
  -p fwaste-ingest --example mapped_sample
export FWASTE_KA_SELECT="$PWD/target/$target/debug/examples/ka_select"
export FWASTE_MAPPED_SAMPLE="$PWD/target/$target/debug/examples/mapped_sample"
export FWASTE_E2E_RUN_ID="bd-136-diff-$(date -u +%Y%m%dT%H%M%SZ)-$$"
gate=tests/e2e/gate-field-02-m1-checkpoint
timeout -k 10 720 python3 -I -B "$gate/compare.py"
```

The 53 steps cover seven comparable synthetic populations, a sample whose
mass is estimated, and authorization and replay checks. The script creates
a fresh private directory under `data/`, records inspection, replay and
comparison results, and checks the ADR-VER-04 step log with `fwaste-verify`
through `ka_select`. Preserve the emitted directory within the approved retention
period. No operator file belongs in that directory.

To exercise different source orders, run the seeded variation check with the
same two executables. Each of the three shipped samples is shuffled 12 times
across four currencies. The ticket cases cover all 12 combinations of currency
and mass basis and vary which stops share an account. Every case includes an
exact link retry and an additional observation
of one pair. The expected upper bound counts each distinct ticket once per
account. These are new synthetic labels and amounts, with no currency conversion
or physical conversion between mass bases.

```bash
export FWASTE_E2E_RUN_ID="bd-136-permute-$(date -u +%Y%m%dT%H%M%SZ)-$$"
timeout -k 10 720 python3 -I -B "$gate/permute.py"
```

Seed `13620261221` exercises 36 variations. Expect 72 verified steps, one
owner inspection and one two-reader comparison per variation.

To inspect just the shipped month and replay its comparison, reuse the native
binary above. Computing the pin here assumes you just built the executable from
reviewed source for this fictional example.

```bash
mkdir -p data
out=$(mktemp -d data/comparison.XXXXXXXX)
tool=tools/operator_sample
source_dir=$tool/fixtures/synthetic-month
inputs=(--manifest "$source_dir/package/manifest.json" --authorization "$source_dir/authorization.json")
python3 -I -B "$tool/inspect_sample.py" inspect "${inputs[@]}" >> "$out/inspection.json"
pin=$(shasum -a 256 "$FWASTE_MAPPED_SAMPLE" | cut -d' ' -f1)
args=("${inputs[@]}" --evidence "$out/inspection.json" --reader "$FWASTE_MAPPED_SAMPLE" --reader-sha256 "$pin")
python3 -I -B "$tool/compare_readers.py" "${args[@]}" >> "$out/comparison.json"
python3 -I -B "$tool/compare_readers.py" "${args[@]}" --replay "$out/comparison.json" |
  jq '{status, controls_reconciled, controls, intervals, unsupported}'
```

## Read the results

| Population | Expected evidence |
|---|---|
| Synthetic month | Seven delivered ticket rows yield three active tickets. One duplicate, two superseded revisions and a void account for the rest. Native net is 35 short tons and native signed invoices total $165. Two linked ticket components balance. The unplaced five-ton ticket has no measured placement difference. |
| Shared loads | The three linked accounts have bounds of 0–10, 0–30 and 0–20 short tons. The same load can appear in multiple upper bounds. Never sum those bounds. No observed link supports a bound for the fourth account. |
| Revised links | Exchanging two links changes the bounds to 0–20, 0–30 and 0–10 short tons. Both degree histograms and all native totals stay the same. A duplicate attestation adds evidence without increasing the number of pairs. |
| Billing | Six signed lines total $223. A $70 charge, a $10 credit and a $5 refund net to $55. A $20 possible customer shortfall and a $15 possible operator excess stay separate. Another $20 difference is disputed. Two cases lack one side of the comparison. |
| Wider posting window | Native November lines total $198. Three later postings contribute a net $25 to the service comparison only. A posting exactly at the exclusive end and a row known one microsecond after the cut cannot affect these totals. |
| Unassigned evidence | A known $7 credit for the first account falls exactly at the exclusive end. It stays out of the $198 control. It still blocks the $20 shortfall. An unlinked service blocks the $15 excess. The disputed case keeps its original $20 difference. |
| Incorrect control | The declared 34 short tons differ from the observed 35. Both readers retain the positive one-ton residual and `controls_reconciled=false`. |
| Estimated scale data | The owner records three estimates and no measured total. The comparator refuses with `FWASTE-REF-254` before treating the estimates as observations. |

All monetary fields ending in `_micro` are signed millionths of the stated
currency. Mass fields ending in `_ug` are micrograms. A missing observation
stays absent. A negative billing difference is recorded net invoiced minus
the expected fixed charge. A recorded payment, a right to collect and an
improvement in financial performance each require separate evidence.

## Scope and refusal behavior

The [owner contract](operator-sample-contract.md) governs authorization,
manifest integrity, CSV decoding and mapping. The comparison first loads the
current package and replays the complete saved inspection with that evaluator.
It passes the mapped physical rows through a private pipe to Rust. The request
contains no Python totals, selected revisions, inferred allocations or expected
answers. The two paths share the CSV mapping. This check cannot catch a mapping
mistake that affected both.

Rust independently selects visible revisions and recalculates the native
controls, distinct observations, direct and attested pairs, inferred candidates,
both degree distributions, measured placement components and fixed-unit cases.
The owner report omits account mass intervals. The comparator derives the
reference intervals separately from owner-selected ticket masses and observed
links. Each load contributes at most once to an account within a mass basis and
movement. These bounds cover the observed links only. A link cannot establish
an exclusive weighed disposition. The compact
[checkpoint simulation](drop-admission.md#check-a-sample-at-a-date) has different
inputs and cannot substitute for this comparison.

The shared profile accepts up to 100,000 rows and 32 MiB of mapped JSON in
one invocation. It accepts measured primary tickets and placements, exact
microgram and microcurrency amounts, and unambiguous fixed-unit comparisons.
Placement comparisons require static inbound tickets and measured records
that name the cell, zone, lift and role. The mapped reader requires NFC text
and canonical decimals. The owner report must have untruncated details for
each comparison. Read the billing `blockers` before using an amount. A missing
scope label on an unassigned credit cannot exclude an affected agreement.
Retain the original report for unsupported or incomplete populations. Do not
discard rows, round amounts, infer missing links or net disputed differences
to force agreement.

| Refusal | Next action |
|---|---|
| 250, 303, 511 or 705 | Stop and resolve withdrawn, write-scoped, expired or wrong-tenant authorization with the owner. |
| 254 | Review unsupported fields, unresolved histories, truncated evidence or evaluator changes. Use the matching trusted version. |
| 530 | Check source bytes, saved results, binary and comparison fingerprints privately. Reconcile a changed input before comparing again. |

The comparison keeps the grant recorded at inspection in
`original_authorization_sha256` and the grant checked on this run in
`authorization_sha256`. A valid renewal for the same tenant, purpose and
manifest can change the latter and the receipt digest. The computation,
inspection and evaluator commitments must still match. Replay checks the
receipt checksum and recomputes every substantive field, including unsupported
claims and individual account bounds. A checksum cannot authenticate a
historical grant.

For an actual sample, use only an approved, access-controlled compartment and a
trusted reader pin obtained separately from the drop. Keep the grant, input
files, signed decision, output, row references and hashes there. Never send
them to remote builds, a public step log, another tenant or the public twin.
The owner must authenticate consent and keep the grant current. The comparator
checks the grant again before opening each saved result, passing rows to Rust
and returning a receipt. The synthetic replay withdraws access during the
initial load, during inspection replay, at handoff, when the reader starts
and during the final read.
These checks cannot reverse a read that already occurred. An agreed comparison
does not record a checkpoint, prove the population is complete, authorize a
billing change or close BD-136.
