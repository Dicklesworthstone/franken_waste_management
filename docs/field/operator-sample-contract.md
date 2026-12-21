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

Requires CPython 3.10 or later on a host supporting directory-relative,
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
reports relationship coverage, multiplicity, ambiguity, control residuals,
ticket-to-placement recorded-amount comparisons and fixed-charge billing
comparisons when the package supplies reviewed clauses and service evidence.
The analysis appears under the envelope's `report` member.
Successful `inspect` output also contains an `evidence` member that binds the
complete report, source inventory and supported evaluator semantics. Save the
whole JSON object when a later reviewer needs computational replay.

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
| `8` | Input/report digest, declared row-census or computational replay mismatch. |

The envelope always has `field_checkpoint_met: false`, `m1_checkpoint_met: false`
and all eight plan no-claim flags set to false. The owner must assess the actual
sample and create the required authenticated checkpoint evidence separately.

## Portable evidence and computational replay

The portable review set consists of the original package, the complete saved
`inspect` JSON, and a separately selected current authorization. The reviewer
also needs a trusted inspector with the matching supported semantics. Moving
these files to another directory does not change their identities. The saved
JSON contains commitments and the report, not raw CSV records, grant contents,
executable code, commands or absolute filesystem paths.

For the entirely synthetic billing fixture, run from the repository root:

```sh
mkdir -p data/synthetic-review
python3 -I tools/operator_sample/inspect_sample.py inspect \
  --manifest tools/operator_sample/fixtures/synthetic-billing/package/manifest.json \
  --authorization tools/operator_sample/fixtures/synthetic-billing/authorization.json \
  > data/synthetic-review/inspection.json

python3 -I tools/operator_sample/inspect_sample.py replay \
  --manifest tools/operator_sample/fixtures/synthetic-billing/package/manifest.json \
  --authorization tools/operator_sample/fixtures/synthetic-billing/authorization.json \
  --evidence data/synthetic-review/inspection.json
```

For operator data, save and transfer the report only within the approved tenant
compartment and retention policy. The inspector itself opens inputs read-only
and writes JSON to stdout; shell redirection is the caller's explicit action.
Neither inspection nor replay creates a cache, copies source records or changes
the package. The saved evidence and successful stdout output are bounded to
64 MiB, including the output newline.

### What the evidence binds

The evidence profile is `fwaste-operator-sample-evidence-v1`. It commits to:

- the exact manifest bytes and the verified dataset inventory, with each file's
  digest and physical row count;
- the entire analysis report, including quantities, relationship findings,
  refusals, supportability, truncation indicators and no-claim flags;
- the fixed trusted evaluator file set, Python implementation/version, canonical
  JSON profile and exact derivation comparison rules.

Hashes are SHA-256 with artifact-kind and format domain separation. Canonical
JSON sorts object keys, uses compact separators and ASCII escaping, and rejects
floating-point values. Type distinctions remain significant: numeric zero cannot
replace a false claim flag. Duplicate keys and malformed, excessively nested or
oversized saved artifacts are refused.

The trusted code set is fixed by the inspector: `analysis.py`, `billing.py`,
`contract.py`, `evidence.py`, `inspect_sample.py`, `placement.py` and `replay.py`.
The CLI compiles imported evaluator modules directly from bounded regular source
files without following symlinks or reading bytecode caches. It also compares
the compiled-source digests with the fingerprinted files. A timestamp-valid stale
`.pyc` cannot substitute different calculations under unchanged source hashes.
The saved artifact cannot select a module, file to execute, network location or
command. Changing a parser, unit table, formula or evaluator file changes the
semantic fingerprint even if a human version string is unchanged. A changed
supported runtime or evaluator is an explicit incompatibility; the tool does not
silently reinterpret an old report under new rules. Use a matching trusted
installation or produce a separately reviewed new inspection.

### What replay verifies

Replay checks the current external authorization and loads the exact manifest
and CSV bytes through the existing bounded loader before reading the saved
private report. It verifies the saved structure, report and evidence digests,
input identity and semantic compatibility. It then calls the actual analysis
again and compares the complete canonical derivation. Editing an amount,
finding or no-claim flag and recalculating the artifact's self-declared checksums
does not evade this recomputation.

Two top-level report fields describe the original execution rather than its
calculation: `received_at` and `authorization_sha256`. Both remain bound in the
saved report's integrity digest. Only those two fields are excluded from the
derivation comparison so a later replay can use a renewed valid grant. Their
nested namesakes, the sample period, evidence cutoff, tenant, sample identity,
source hashes and every substantive result remain compared.

The replay receipt records the current authorization and receipt separately from
the original commitments. It does not authenticate the original receipt time or
original consent. Current expiry and revocation always apply; the saved timestamp
and `as_known_at` never override the authorization clock. A report cannot replace
missing or expired access to source payloads, and replay has no cache fallback.

Success reports artifact integrity, matching supported semantics and successful
computational replay. Those results do not prove that the operator's records are
true or complete, authenticate signatures, provide an independent runner
attestation, issue a `GateRecord`, or close a field checkpoint. Findings and
unsupported decisions remain findings after a successful replay. Production
receipt verification and gate attestation remain BD-021 / BD-117 work.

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

## Manifest schema: v1 through v4

Use `fwaste-operator-sample-v1` for immutable relationship observations, or
`fwaste-operator-sample-v2` when the source supplies corrections or retractions
of those relationships. Both profiles use the same entity, package and grant
rules. V2 additionally requires relationship revision and status fields; it does
not infer missing history from a current export. Existing v1 packages remain
valid without modification. Use `fwaste-operator-sample-v3` to add structured
fixed-charge clauses and service agreement references for the billing screen.
V3 retains v2 relationship history and adds no write capability. Changing the
profile requires a newly reviewed grant bound to the new manifest bytes.
V4 retains these rules and optionally adds `billing_invoice_window`, allowing
later invoice postings to contribute to the service-month billing comparison
while leaving native posting-month totals and controls unchanged.

Required top-level keys:

| Key | Meaning |
|---|---|
| `format` | `fwaste-operator-sample-v1`, `fwaste-operator-sample-v2`, `fwaste-operator-sample-v3` or `fwaste-operator-sample-v4`. |
| `sample_id`, `tenant_id` | Stable non-personal scope tokens. |
| `provenance` | `operator` or `synthetic`. This is a declaration, not authenticated provenance. |
| `period_start`, `period_end` | Event/service period, start inclusive and end exclusive. |
| `as_known_at` | Inclusive evidence cut for source knowledge and corrections. |
| `extracted_at` | Time this source snapshot was extracted; cannot precede the evidence cut or be in the future at receipt. |
| `files` | One or more file specifications below. |

Optional top-level keys are `joins` and `controls`. V4 alone also permits
`billing_invoice_window`, described below; all profiles reject other keys.
Timestamps must include an explicit offset, for example
`2026-11-01T00:00:00-05:00` or `2026-11-01T05:00:00Z`. Preserve source timezone
interpretation in the private source dictionary. Record IDs are native strings;
manifest scope/dataset/source tokens use up to 128 characters from letters,
digits, underscore, period, colon and hyphen, starting with a letter or digit.

Each `files` entry requires `dataset_id`, `kind`, `source_system`, `path`,
`sha256`, `rows` and `columns`. `kind` is `tickets`, `stops`, `invoices`,
`placements` or `links`; v3 and v4 also permit `clauses`. The optional keys are `defaults`, `ignored_columns`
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

V3 and v4 additionally permit `agreement_id` on stops and the `clauses` fields described
under fixed-charge billing below. V1 and v2 reject these additions.

These field lists define what v1 can map. Presence in the list does not mean the
tool validates every domain-specific meaning or implements the corresponding
decision. Account/agreement reference exports and payment evidence remain
separate private evidence; v1 calculates invoice-line totals only. V3 and v4 can evaluate
the narrow structured fixed-charge profile below.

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

V1 links are immutable evidence observations and reject history fields. V2 through v4 link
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

All v2 through v4 relationship history rows are included in the physical `rows` count and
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
the tool builds one graph of direct and attested relationships across all valid
`ticket_placement` declarations. Identity is `(dataset_id, native_id)`, and each
ticket and placement counts once globally, including isolated records from
declared populations. A single ticket can split into several placements, several tickets can
feed one placement, and a fully connected many-to-many graph does not multiply
either side's mass. An inferred pair already established by observed evidence
adds no ambiguity; remaining candidates do not merge components or allocate mass.

The subreport format is `fwaste-operator-placement-comparison-v2`. Its canonical
numeric `components` and `status_counts` live directly under `placement_comparison`.
The `joins` array retains per-declaration topology only; it contains no duplicated
numeric components. Source row references include both `dataset_id` and `row`.
For example, two separate 10-short-ton ticket sources linked to one 10-short-ton
placement produce one 20-to-10 comparison, not two agreements. One 10-short-ton
ticket split into two 5-short-ton placement sources produces one agreement.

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
Component sums and differences must remain in the supported i128 range; an
overflow is an explicit blocker with a null amount, never a wrapped number.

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

## Fixed-charge billing comparison (v3 and v4)

The report's `billing_comparison` implements a source-supported fixed-charge
screen for BD-070 / BD-071 / BD-136. Its consumer is the operator reviewing which
recorded charge discrepancies merit investigation. It evaluates supplied
structured terms; it does not extract clauses from PDFs or determine a legal
entitlement. A fixed $20 pull charge evaluates without an index. Indexed,
own-cost, minimum, tiered and other clause kinds remain unsupported.

### Clause records and service evidence

A `clauses` CSV uses the common versioned entity fields and requires mappings or
explicit defaults for every field in this table. References to the actual
reviewed terms remain private source evidence.

| Field | Meaning |
|---|---|
| `scope_role` | Exactly `support`. Clauses are reference evidence and may predate the sampled month. |
| `event_at`, `effective_to` | Effective interval, start inclusive and end exclusive; both have explicit time offsets. |
| `account_id`, `agreement_id` | The account and agreement to which this charge applies. |
| `rule_edition` | Explicit edition of the supplied structured rule. |
| `clause_kind` | The implemented calculation is `fixed_unit`. |
| `service_kind`, `service_unit` | Required kind and measure of the actual service. Units are `Lift`, `Pull`, `LooseCy` or `ContainerDay`. |
| `rate`, `currency`, `price_basis` | Nonnegative decimal rate per service unit, uppercase three-letter currency, and `Contracted`. |
| `line_kind` | The charge component: `base`, `service`, `volume`, `surcharge`, `tax` or `other`. Components remain separate. |
| `dispute_state` | `undisputed` or `disputed`; an unknown or missing state cannot authorize a counted candidate. |

Every clause still has `id`, `revision` and `status`, and may have `known_at` and
`supersedes`. Revision means correction of that occurrence. A new rate covering a
different effective interval needs its own clause occurrence; do not erase a
historical rate by overwriting its effective interval. Missing knowledge times
still use extraction time. Future corrections and dispute resolutions cannot
change a report at an earlier evidence cut.

Actual primary stop records need `planned_or_actual: "actual"`, `account_id`,
`agreement_id`, `service_kind`, `service_unit` and nonnegative `service_quantity`.
The account, agreement, kind and unit must match the linked clause, and the
service event must lie inside its effective interval. Lift, pull and
container-day quantities are whole numbers; loose cubic yards may be decimal.
There is no conversion between these service measures or from service measures
to mass. Planned or supporting services do not become actual billable quantities.
An unresolved service exception or a service event later than the evidence cut
also blocks the comparison; a missing pickup is not silently priced as completed.

Each service amount is calculated as exact quantity × rate. The result must be
representable in currency micro-units within the checked range. The tool does not
round to a currency's minor unit or infer a contractual rounding policy.

### Explicit assignment and comparison population

Declare `service_clause` joins from stops to clauses and `invoice_clause` joins
from invoices to clauses. Supply direct or attested links for those declarations.
Equal account identifiers, an invoice's `unit_rate`, and existing service/invoice
membership do not create a clause assignment.

This profile admits at most one clause per service occurrence and invoice-line
occurrence. It cannot allocate one aggregated invoice amount across clauses or
interpret multiple clause links as additive fees. Inferred candidates,
conflicting assignment histories, unresolved endpoints and multiple assignments
block the affected comparisons. Duplicate observed evidence still counts the
native service or invoice once. Corrected assignments use the same knowledge-cut
rules as all other versioned relationships.

Invoice lines need qualified signed amounts from the selected population. Account,
agreement, currency and contracted price basis must match the clause. Ordinary
charge lines must match its `line_kind`; explicitly linked credits and refunds
are netted as separate nonpositive occurrences. They do not disappear because
their amounts are negative.

For this initial monthly profile, each contributing invoice line's
`service_start` and `service_end` must equal the manifest period. This prevents a
prior-period credit or a differently scoped invoice from creating a false
comparison. The full period must have ended by the evidence cut; otherwise a
partial month of actual services cannot be compared with a full-month invoice.
V3, and v4 without an explicit billing window, admit only primary invoice
observations in the native event period. Supporting or out-of-period invoice
records do not enter their numeric comparison.

An unassigned primary observation that could contribute to a clause's account,
agreement and charge scope blocks that comparison. This is a completeness guard:
matching identifiers do not assign the record or allocate its quantity. An
unmatched charge therefore cannot disappear while its remaining linked credits
are treated as the whole invoice population. Visible quarantined histories and
records assigned to an incompatible account or agreement also keep their
potential source scope incomplete. Future histories never block an earlier cut.

### V4: invoices and adjustments posted after the service month

V4 may declare a separate, reviewed posting window:

```json
"billing_invoice_window": {
  "posting_start": "2026-11-01T00:00:00Z",
  "posting_end": "2026-12-01T02:00:00Z"
}
```

Both keys are required, and no others are accepted. Bounds are explicit-offset
instants satisfying `posting_start <= period_start < period_end <= posting_end
<= as_known_at`. The posting window includes its start and excludes its end.
It must contain the full native month, so a window cannot select only its credits
or only its charges. The service cohort remains exactly the manifest period.

An otherwise out-of-period current invoice inside this window is retained as a
supporting relationship endpoint. When its source `scope_role` is absent or
`primary`, this retained authoritative observation can contribute to billing
when its service period exactly
matches the cohort, its posting is within the window and known by the cut,
and its observed clause assignment, account, agreement, currency and line kind
pass the same checks as primary invoices. The shared exact signed-amount validator
applies to both populations. Actual service quantities still come only from the
primary service month; supporting service quantities never become billable.

An explicit source `scope_role: "support"` remains reference-only even in v4.
It may describe a duplicate copy from another source and never supplies billing
money. Unassigned reference copies do not make an authoritative population
incomplete; linking one as a billing quantity blocks that case. This differs from
the inspector's **supporting disposition**, which can retain an authoritative
source-primary invoice solely because it was posted outside the native month.

`invoice_totals`, `invoice_quality` and invoice source controls continue to use
only primary observations posted in the native event period. A later invoice or
credit never changes those posting-month totals. The billing report separately
states its `service_period`, `native_invoice_period`, `billing_invoice_window`
and `as_known_at`. Each case counts native, supporting and late-posting invoice
observations, and separately counts supporting/late amounts actually admitted.

Known applicable unassigned authoritative invoices and credits remain completeness
blockers, including retained late postings, visible quarantined histories and selected records
outside the posting window. A shortened window cannot silently discard a supplied
same-cohort refund to create a candidate. Future, superseded, voided and duplicate
rows retain their normal knowledge-cut treatment. A well-formed disjoint service
period can establish that an unassigned line is irrelevant; missing, overlapping
or contradictory periods cannot. No partial-period amount is allocated.

The window is covered by the manifest digest and current authorization. Expanding
or shortening it requires a newly reviewed authorization. This declaration does
not establish that every relevant invoice was exported or that no future credit
will arrive; the comparison stays conditional on the supplied evidence.

### Results and their limits

Each visible clause produces a bounded case with source row references,
`expected_amount`, `net_billed_amount`, `difference`, missing-evidence counts and
blockers. `difference` is net billed minus calculated expected amount. An absent
side stays `null`; an explicit observed zero stays zero. Known partial amounts
are separately identified and do not establish a complete comparison.

| Status | Meaning |
|---|---|
| `RecordedAmountsAgree` | Comparable supplied service and billing evidence yields zero difference. |
| `CustomerOwesCandidate` | Recorded billing is below the calculated fixed charge; investigate the candidate. |
| `OperatorOwesCandidate` | Recorded billing exceeds the calculated fixed charge; investigate the candidate. |
| `Disputed` | The supplied clause is disputed. Valid arithmetic can remain visible, but no candidate amount is counted. |
| `IncompleteEvidence` | Required service, invoice or applicable supporting evidence is missing or invalid. |
| `AmbiguousRelationships` | The supplied relationships cannot establish one unambiguous assignment. |
| `UnsupportedClause` | The clause kind or required terms cannot be evaluated by this profile. |

Candidate totals keep both directions and currencies separate. They are detected
recorded-charge differences, not collectible money, refunds paid, recovery
forecasts or causal lift. Every case and the summary keep billing-entitlement,
collected-cash and financial-lift claims false. A dispute-resolution correction
can make a later comparison eligible; it cannot retroactively change an earlier
view. Missing rows never prove that a service or invoice did not exist.

Detail is bounded to 1,000 cases and 128 source row references per type per case.
Complete status counts, population counts and candidate totals remain available
when detail is truncated. Case identities are hashes; diagnostics do not echo
native account, agreement or clause identifiers. As with all sample outputs,
the report remains tenant-private.

The [synthetic billing example](../../tools/operator_sample/fixtures/synthetic-billing/README.md)
demonstrates both directions, signed credits/refunds, a disputed difference and
missing counterparts through the real CLI. It supplies no operator consent or
field-gate evidence.
The [v4 later-posting example](../../tools/operator_sample/fixtures/synthetic-billing-window/README.md)
demonstrates a $198 native posting-month control and $25 in later signed postings,
with the same $20 customer-direction and $15 operator-direction candidates.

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
fixed-charge billing comparisons need applicable reviewed terms and service evidence;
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

The [two-reader comparison](reader-comparison.md) replays the inspection and
checks native controls, links, shared-load intervals and billing evidence against
a Rust projection of the same mapped rows. Keep the comparison and its input
fingerprints in the same authorized compartment.
