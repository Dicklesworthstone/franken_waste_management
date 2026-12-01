# Operator sample contract and executable preflight

This is the owner-side sample specification for **BD-136a / BD-136**, with a
working Python preflight in [`tools/operator_sample`](../../tools/operator_sample/).
Its consumers are the operator's data custodian and the FrankenWaste owner. It
prevents unsupported joins, duplicated quantities, premature field-gate claims
and access outside the reviewed sample grant. It remains useful until the
production field-ingest path can enforce the same contract and reproduce these
reports.

The tool reads local files and returns JSON. It does not alter source files,
contact operator systems, post billing entries, admit records to the production
Rust ledger, authenticate signatures, or close a bead. Its synthetic fixture is
an executable example, not operator evidence.

## Dates and acceptance

The governing plan is [§32, §51.5 and §57](../../COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md).

| Date | Required evidence |
|---|---|
| **2027-01-15** | Request sent, with its actual date and a signed checkpoint record. Keep delivery evidence; record the recipient's acknowledgement when received. |
| **2027-04-11** | First consented, minimized real sample with observable native join multiplicities; signed receipt and inventory. |
| **2027-05-31 (M1)** | `JoinReport`, decision-specific contract and first useful supported result, or the documented no-sample fallback. |

The April checkpoint concerns real sample receipt. It is distinct from accepting
every record for calculation. Missing links, corrections, voids and ambiguous
relationships are findings to preserve. A schema-only export, synthetic fixture
or access promise is insufficient. There is no required real-sample ticket count
or universal percentage-match threshold in the plan.

`GATE-FIELD-02` is a monitor, not an M1 exit gate. Record an actually missed April
date; do not backdate it. If no consented sample exists at M1, record
`KILL-WEDGE-DATA`: FL-1 Shadow moves to M3 and real-world claims narrow to public
and synthetic evidence. Receipt alone does not complete BD-136's M1 result.

## Requested population

Request one complete recent calendar month from one operator and one named site
or hauling district. Request the existing scale-house tickets, telematics stops
and billing-account exports for that population, together with existing
relationships and placement records where held. Preserve corrections, voids,
credits, exceptions and records that fail to match.

Select the population before looking at whether its rows join. Keep the source
control report, export filters, omissions and selection rule with the private
sample record. A smaller declared population can be useful, but cannot be called
complete for a larger site or district. Include only referenced out-of-period
records necessary to interpret the month, and mark them as supporting records.

The operator may initially supply CSV or a documented native export, as in the
[request draft](BD-136a-consent-request-DRAFT.md). **This preflight currently reads
CSV only.** A native-format adapter must produce an explicitly reviewed CSV copy
and mapping before it can use this tool; retain the original evidence privately.
The canonical fields below are mapping targets, not a requirement to replace the
operator's systems.

Before transfer, agree the authorized custodian, purpose, allowed processors,
storage location, retention and withdrawal/deletion terms. Preserve consistent
opaque customer, vehicle, site and driver tokens across files; the operator keeps
the reidentification mapping. Do not request names, contact details, addresses,
raw GPS trails, camera images or employee evaluations for this base sample.
An ignored CSV column is **not** redacted: remove excluded personal information
before transfer.

## Run the implemented commands

Requires Python 3.10 or later on a host supporting directory-relative,
no-symlink file opens. No third-party Python dependency is required. Use `-I` so
the current working directory and `PYTHONPATH` cannot replace the trusted tool's
modules. The CLI also disables bytecode writes.

```sh
python3 -I tools/operator_sample/inspect_sample.py verify \
  --manifest tools/operator_sample/fixtures/synthetic-month/package/manifest.json \
  --authorization tools/operator_sample/fixtures/synthetic-month/authorization.json

python3 -I tools/operator_sample/inspect_sample.py inspect \
  --manifest tools/operator_sample/fixtures/synthetic-month/package/manifest.json \
  --authorization tools/operator_sample/fixtures/synthetic-month/authorization.json
```

`verify` checks the separate authorization, exact file digests, CSV census,
declared headers and mapping. Its output contains inventory metadata, not source
rows. `inspect` also projects the correction history at the requested knowledge
cut, computes exact ticket and signed invoice totals at native record grain, and
reports relationship coverage, multiplicity, ambiguity, control residuals and
ticket-to-placement recorded-amount comparisons.
The analysis appears under the envelope's `report` member.

Each command emits one JSON object on stdout, including errors and `--help`.
The tool creates no report file. Redirect output only to an approved private
destination; reports remain tenant-private even when they contain only totals.
Keep operator inputs, grants and reports out of git and remote build sync.
The repository's `data/` directory is excluded from both; approved retention and
access controls remain the owner's responsibility.

| Exit | Meaning |
|---|---|
| `0` | Command completed. Inspect may contain discrepancies, quarantined records and unsupported decisions. **Not a pass or acceptance decision.** |
| `2` | Invalid CLI usage. |
| `4` | Unavailable input, unsupported schema/mapping, or inspection could not complete. |
| `5` | Authorization expired (`FWASTE-REF-511`). |
| `7` | Authorization, tenant-boundary or write-capability refusal. |
| `8` | Byte-digest or declared row-census verification failure. |

The envelope always has `field_checkpoint_met: false`, `m1_checkpoint_met: false`
and all eight plan no-claim flags set to false. The owner must assess the actual
sample and create the required authenticated checkpoint evidence separately.

## Package layout and trust boundary

Use a dedicated directory for the manifest and its CSV files. Supply the reviewed
authorization by a separate CLI path **outside that directory**. A package cannot
authorize itself. The real fixture illustrates the layout:

- [`package/manifest.json`](../../tools/operator_sample/fixtures/synthetic-month/package/manifest.json)
- [`package/tickets.csv`](../../tools/operator_sample/fixtures/synthetic-month/package/tickets.csv),
  stops, invoices, placements and links CSVs beside it
- [`authorization.json`](../../tools/operator_sample/fixtures/synthetic-month/authorization.json)
  in the package directory's parent

The manifest and authorization are UTF-8 JSON objects. Duplicate JSON keys,
non-finite numbers and unexpected schema fields are refused. File paths are
relative to the manifest directory: no absolute paths, `..`, symlink traversal,
URLs or archive extraction. CSV digests are lowercase SHA-256 over the **exact
bytes parsed**. Every physical CSV data record counts toward `rows`, including
duplicate occurrences and older revisions; the header is not a row.

CSV uses a comma delimiter, standard quoted fields, UTF-8 with an optional BOM,
and one header record. Header names must be unique. Every source column must be
mapped or explicitly declared ignored; unexpected columns or unmapped native
codes are schema drift. Blank source values remain blank for the report to
classify; they never become zero.

Current bounds are 64 MiB per CSV, 256 MiB total CSV bytes, 256 files, one million
total data rows, 128 columns, 4,096 characters per cell, a 1 MiB manifest and a
64 KiB authorization. Larger exports require an explicitly redesigned supported
profile, not bypassing these limits.

## Manifest schema: v1 and v2

Use `fwaste-operator-sample-v1` for immutable relationship observations, or
`fwaste-operator-sample-v2` when the source supplies corrections or retractions
of those relationships. Both profiles use the same entity, package and grant
rules. V2 additionally requires relationship revision and status fields; it does
not infer missing history from a current export. Existing v1 packages remain
valid without modification.

Required top-level keys:

| Key | Meaning |
|---|---|
| `format` | `fwaste-operator-sample-v1` or `fwaste-operator-sample-v2`. |
| `sample_id`, `tenant_id` | Stable non-personal scope tokens. |
| `provenance` | `operator` or `synthetic`. This is a declaration, not authenticated provenance. |
| `period_start`, `period_end` | Event/service period, start inclusive and end exclusive. |
| `as_known_at` | Inclusive evidence cut for source knowledge and corrections. |
| `extracted_at` | Time this source snapshot was extracted; cannot precede the evidence cut or be in the future at receipt. |
| `files` | One or more file specifications below. |

Optional top-level keys are `joins` and `controls`; both profiles reject other keys.
Timestamps must include an explicit offset, for example
`2026-11-01T00:00:00-05:00` or `2026-11-01T05:00:00Z`. Preserve source timezone
interpretation in the private source dictionary. Record IDs are native strings;
manifest scope/dataset/source tokens use up to 128 characters from letters,
digits, underscore, period, colon and hyphen, starting with a letter or digit.

Each `files` entry requires `dataset_id`, `kind`, `source_system`, `path`,
`sha256`, `rows` and `columns`. `kind` is `tickets`, `stops`, `invoices`,
`placements` or `links`. The optional keys are `defaults`, `ignored_columns`
and `value_maps`.

- `columns` maps **canonical field to native CSV header**, for example
  `{"id": "ticket_no", "event_at": "weigh_time"}`.
- `defaults` supplies already-canonical string values for fields absent from the
  column map. It must not overlap `columns`. A default is an explicit source
  assertion for the whole file; scale class, tare source and lane cannot be
  guessed merely to produce a usable row.
- `ignored_columns` lists the remaining native header names. It is a schema
  declaration, not a permission to include sensitive fields.
- `value_maps` maps sourced nonblank native values to canonical strings, for
  example `{"status": {"POSTED": "active", "VOID": "void"}}`. Every nonblank
  native value in that field must be mapped. Defaults are not remapped.

There is at most **one dataset per `(source_system, kind)`**. V1 has no shard
declaration: merge the relevant history from one source/type into one reviewed
CSV before packaging. Different source systems must represent disjoint primary
populations, or the duplicate reference data must be marked `support`.
The owner declares the authoritative source and overlap policy; the tool cannot
discover that two different systems describe the same physical event.

## Canonical record fields

All entity kinds require mappings/defaults for `id`, `revision`, `event_at` and
`status`. `status` is `active` or `void`. Optional common fields are `known_at`,
`supersedes` and `scope_role` (`primary` or `support`, with `primary` the default).
An entity ID must identify one genuine occurrence within its source/type. If the
native ticket number repeats across sites or years, supply a reviewed export
whose ID column represents that composite identity. Do not infer identity from
equal amounts or row order.

| Kind | Additional supported fields |
|---|---|
| `tickets` | `gross`, `tare`, `net`, `unit`, `resolution`, `mass_basis`, `scale_class`, `tare_source`, `lane_id`, `site_id`, `truck_id`, `movement`, `material_code`, `profile_id`, `load_id`, `trip_id`, `account_id`, `role`, `tolerance_ppm` |
| `stops` | `route_id`, `route_day_id`, `truck_id`, `stop_sequence`, `arrival_at`, `departure_at`, `account_id`, `container_id`, `service_kind`, `service_quantity`, `service_unit`, `planned_or_actual`, `load_id`, `trip_id`, `exception_kind` |
| `invoices` | `account_id`, `invoice_id`, `line_kind`, `amount`, `currency`, `billed_quantity`, `billed_unit`, `unit_rate`, `price_basis`, `agreement_id`, `service_start`, `service_end` |
| `placements` | `ticket_id`, `cell_id`, `zone_id`, `lift_id`, `role`, `mass`, `unit`, `resolution`, `mass_basis`, `measurement_kind` |

These field lists define what v1 can map. Presence in the list does not mean the
tool validates every domain-specific meaning or implements the corresponding
decision. Account/agreement reference exports and payment evidence remain
separate private evidence; v1 calculates invoice-line totals only.

### Ticket quantities

Qualified measured primary tickets need `gross`, `tare`, `net`, a supported
`unit` (`lb`, `kg`, `st`, `t`), positive decimal `resolution`, explicit
`mass_basis`, `scale_class`, `tare_source`, `lane_id` and `movement` (`inbound`,
`outbound`, `internal`). Bare `ton` is not a unit. Mass bases are `AsReceived`,
`Dry`, `VolatileSolids`, `Doc` and `Carbon`.

Scale classes are `CertifiedStatic`, `InMotion`, `Estimated`, `VolumeDerived`
and `Unscaled`. In-motion measurements require positive `tolerance_ppm` up to
1,000,000. Estimated, volume-derived and unscaled observations are reported
separately and do not become measured totals. Missing mandatory ticket metadata
remains an explicit quality finding under G-TICKET-1.

Amounts are decimal strings, never binary floating point. V1 admits only
nonnegative weights and declared quanta that are exactly representable in integer
micrograms and within the checked range. Source values must be multiples of the
declared resolution. It refuses finer non-integral-microgram inputs such as
0.01 lb; it does not silently quantize or implement a rounding-residual adapter.
Gross minus tare minus reported net is a signed diagnostic. The reported net is
not overwritten to force a zero residual.

### Invoice quantities

The calculation needs `amount`, uppercase three-letter `currency`, `price_basis`
and `line_kind`. Price bases are `PostedSchedule`, `PostedQuote`, `Contracted`,
`Internal` and `NetOfIntercompany`. Line kinds are `base`, `service`, `volume`,
`surcharge`, `tax`, `credit`, `refund` and `other`. Credits and refunds must be
nonpositive amounts. Values must be exactly representable in currency
micro-units; currencies, price bases and line kinds remain separate groups.

A billed line is not collected cash or a billing-entitlement determination.
The tool does not evaluate agreement clauses, price indexes, customer debts,
collection outcomes or causal financial lift. A separate credit/reversal line
is a distinct signed occurrence; it is not silently removed from the total.

## Revision and knowledge-time rules

`supersedes` names the earlier **revision of the same entity ID**. A correction
does not erase the older row. A void revision removes the occurrence from active
quantities at cuts where that void is known. Branching history, missing
predecessors, conflicting reused revisions and backward correction knowledge
times are reported rather than resolved by lexical order or the last row.

Exact redelivery of one occurrence/revision is a duplicate. Two genuine events
with equal values require different IDs and both count. Future knowledge is
excluded before it can affect an older projection. If `known_at` is absent, the
tool uses `extracted_at`, never the event date; historical replay before that
extraction cannot be claimed from a current corrected snapshot.

Primary rows outside the event interval are excluded from period quantities.
Supporting rows may remain available for relationships, but do not enter primary
ticket or invoice totals. The report accounts for each physical row as active,
supporting, out of scope, superseded, voided, future, duplicate or quarantined.
Ticket/invoice quality counts then separately explain whether an active row can
contribute to a quantity calculation.

## Relationships and control totals

Each `joins` declaration has exactly `id`, `left_dataset`, `right_dataset` and
`kind`. Both endpoints name entity datasets. IDs and the tuple
`(left_dataset, right_dataset, kind)` must be unique.

Each link row requires `id`, `left_dataset`, `left_id`, `right_dataset`,
`right_id`, `relation_kind` and `method`. Optional fields are `known_at`,
`candidate_set`, `confidence` and `evidence_ref`. `method` is `direct`,
`attested` or `inferred`. `relation_kind` and endpoints must match a declaration.
Source IDs are resolved against the active visible endpoint population.

Direct and attested links are reported separately; inferred pairs remain
candidates. A candidate-set label or confidence string is not calibrated
probability. Native one-to-many and many-to-many relations are valid.

V1 links are immutable evidence observations and reject history fields. V2 link
rows additionally require `revision` and `status` (`active` or `void`) and permit
`supersedes`, which names the preceding revision of the same link ID in the same
source dataset. The endpoint, relation kind and evidence method can be corrected
by a new revision. A void retracts that link when the void becomes known; it does
not rewrite the earlier report. No relationship event timestamp is fabricated:
relationship knowledge is selected first, then endpoints are resolved against
the selected entity populations.

The v2 fold follows explicit parent edges, not row order or revision spelling.
Future corrections cannot poison a historical view. Conflicting payloads for a
revision, missing predecessors, branches, cycles and backward knowledge times
quarantine the affected visible history. Only its terminal active revision is
checked for a current orphan endpoint; a superseded bad endpoint leaves no stale
orphan, and a bad corrected endpoint does not revive the old edge. Exact
redeliveries count once. A void does not require its historical endpoint to remain
present. Missing `known_at` still uses extraction time, so it cannot manufacture
earlier relationship knowledge.

All v2 relationship history rows are included in the physical `rows` count and
file digest. Changing the profile, history or mapping requires a newly reviewed
manifest-bound grant. The report includes `sample_format` and a tool version so
its relationship semantics are explicit.

Each join reports eligible entities on both sides, observed matches, unmatched
counts, inferred ambiguity, degree histograms, duplicate evidence and invalid,
future or orphan edges. Every count has its own population; joined row counts
are not ticket or invoice counts. Membership never establishes per-account mass.
Amounts are aggregated once at their own occurrence grain, not after a Cartesian
join. Placement comparisons use the component rules below; airspace remains
unsupported.

Optional `controls` entries have `dataset_id`, `kind`, decimal-string `amount`,
`unit` and `basis`, plus:

- For `kind: "net_mass"`: a ticket dataset, `movement`, mass unit and mass basis.
  The amount is nonnegative. Comparison uses active measured primary tickets in
  that exact basis and direction, converted exactly to micrograms.
- For `kind: "invoice_amount"`: an invoice dataset, `price_basis`, currency in
  `unit`, and `basis: "nominal"`. The amount is signed. Comparison uses active
  primary invoice lines for that currency/price basis, including credits.

Controls refer to the same event period, evidence cut and primary population as
the manifest. Reconciliation reports actual minus expected. Missing controls
mean completeness is unverified. Matching declared controls are not independent
attestation of completeness; a hash proves bytes, not population coverage.

## Ticket-to-placement recorded amounts

The report's `placement_comparison` evaluates declarations whose `kind` is
`ticket_placement`, with a ticket dataset on the left and placement dataset on
the right. A placement's optional `ticket_id` field does not create an implicit
relationship. Use explicit link observations with the reviewed source mapping.

After entity and relationship history are projected at the same knowledge cut,
the tool finds connected components of direct and attested relationships. It
counts each ticket and placement once per comparison, including isolated
records. A single ticket can split into several placements, several tickets can
feed one placement, and a fully connected many-to-many graph does not multiply
either side's mass. An inferred pair already established by observed evidence
adds no ambiguity; remaining candidates do not merge components or allocate mass.

Placement `measurement_kind` is explicitly mapped to `measured`, `estimated`,
`allocated` or `unmeasured`. Only `measured` primary records with a valid cell,
zone, lift and role contribute a recorded amount. Roles are `Waste`, `Adc` and
`DailyCover`; all three retain their mass. The shared exact quantity checker
requires a supported unit/basis and source resolution, just as for tickets.
Numeric estimates, ticket allocations, blank measurements and unknown kinds
cannot become measured mass. Qualification counts are computed once per dataset,
even if it participates in several comparison requests.

Comparable ticket observations must be qualified primary inbound tickets.
In-motion source quantities remain visible, but comparison is blocked while
their conservation qualification is unresolved (OPEN-STREAM-2). Supporting or
out-of-period contributors, missing observations, unresolved endpoints and invalid
current relationship evidence leave the affected comparison incomplete. Future
invalid evidence cannot invalidate an earlier knowledge-cut comparison.

Each component reports exact recorded amounts by mass basis, missing-amount
counts, source row references and one of these statuses:

| Status | Meaning |
|---|---|
| `RecordedAmountsAgree` | Both complete sets of supplied recorded amounts use one basis and have zero numerical difference. |
| `RecordedAmountsDiffer` | Both supplied sets are comparable; the signed difference is retained. |
| `IncompleteObservations` | A counterpart, qualified amount or required support is missing or invalid. |
| `IncompatibleMassBasis` | Different mass bases cannot be summed into one comparison. |
| `AmbiguousRelationships` | Unresolved candidate relationships affect the component. |

For a comparable component, `observed_difference_ug` equals ticket recorded mass
minus placement recorded mass. Otherwise it is `null`. A known numeric zero
remains zero; an absent side is `null`. Partial known totals are accompanied by
missing-amount counts and cannot establish a complete comparison.

These are source-recorded amount comparisons. A measured label does not prove
independent weighing, accurate certification, complete source populations, aligned
physical boundaries or absence of storage/rehandling. Every component and summary
keeps `conservation_claim: false` and `airspace_claim: false`. No residual is
plugged, no tonnage is assigned to a customer, and no mass-to-volume conversion
is inferred.

Detail is bounded to 1,000 components across the report and 128 source row
references per side of a component. Full component counts, unmatched counts and
status histograms remain available when detail is truncated. Component identities
are hashes; native record identifiers are not echoed in these diagnostics.

## Authorization schema and lifecycle

The separate file has exactly these keys:

| Key | Requirement |
|---|---|
| `format` | `fwaste-operator-authorization-v1` |
| `grant_id`, `tenant_id`, `sample_id` | Bounded tokens; tenant and sample must match the manifest. |
| `manifest_sha256` | Exact lowercase SHA-256 of the reviewed manifest bytes. |
| `consent_ref`, `reviewed_by` | Reference to the private signed terms and the accountable reviewer's token. |
| `purpose` | `sample_feasibility` |
| `capabilities` | Exactly `["read_files"]`; write-scoped grants are refused. |
| `valid_from`, `expires_at` | Explicit-offset validity interval, start inclusive and expiry exclusive. |
| `revoked` | Exactly `false` for a usable grant. |

The caller supplies this trusted file; the package must not create or nominate
its own authority. The tool checks scope and validity **before opening CSVs**.
It does not authenticate the custodian, validate a digital signature, contact a
revocation service or prove the referenced consent exists. Protect the grant
outside untrusted package storage and update its revocation state through the
owner's process. Changing a manifest requires a newly reviewed bound grant.

Authorization uses the current receipt clock, not `as_known_at`; the CLI has no
clock-override option. A historical evidence cut cannot revive expired access.
The long-lived grant shipped with the fixture is solely for synthetic testing.

Set real expiry from signed retention terms and ensure the intended M1 analysis
falls within that authorization, or obtain an explicit extension before expiry.
On withdrawal, stop substantive use and restrict access to authorized deletion
and record-handling work. Payloads, mappings, caches, reports and backups need
their own enforceable retention handling. Minimal journal commitments may remain
only under explicitly agreed authority, duration and access rules. This tool
checks an access grant; it does not implement deletion, legal holds, key erasure
or post-deletion replay. Those are not implied by a successful inspection.

## Interpreting the first useful result

The preflight implements a source-accounting and relationship-feasibility slice.
Use it to identify which records support ticket or invoice totals and which
joins need correction or additional evidence. It does not promise the whole
ticket-month quickstart: airspace burn needs site/state/period-specific evidence;
billing discrepancy calculations need applicable terms and service evidence;
causal lift needs a separately identified evaluation design.

The M1 decision contract must identify each supported decision's eligible
population, evidence, permitted relations, ambiguity policy and error budget.
The operator sample may support a useful subset. Missing density is not a
universal tons-to-cubic-yards factor; missing placement is not a fabricated cell;
unmatched accounts are not zero tonnage; invoice differences are not collected
cash. No private byte or derived tenant statistic may enter another tenant or
the public national twin. Never derive worker scorecards from these records.

For the executable synthetic example, the correct effective totals are 35 short
tons and 165 USD, including the signed credit. The graph deliberately includes
missing and ambiguous links. See its [fixture notes](../../tools/operator_sample/fixtures/synthetic-month/README.md)
and the CLI/analysis tests. Passing those tests demonstrates the specified
software behavior on test inputs; it does not complete either field checkpoint.
