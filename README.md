# FrankenWaste

FrankenWaste aims to simulate a waste company, build a national landfill and disposal-market twin from public
data, and let agents operate the company in a gym. The runtime uses
[asupersync](https://github.com/Dicklesworthstone/asupersync). Posting books through
[franken_accounting](https://github.com/Dicklesworthstone/franken_accounting) and submitting waste materials to
[FrankenSim](https://github.com/Dicklesworthstone/frankensim) are future milestones.

[franken-waste.com](https://franken-waste.com) runs digital twins of 4,330 US landfills in the browser, and prices a
special-waste offer, with this repository's Rust. [Build it](#build-the-website) from `web/`.

Bookmark **`data/atlas/current/index.html`** for the [offline US Waste Atlas](#explore-the-us-waste-atlas).
The atlas has one current edition. Test roots show **CANDIDATE**. Paths under `releases/` are preserved snapshots.
Use [`bookmark` with the installation receipt](docs/us-waste-twin.md#read-a-current-edition)
to check the exact local address before relying on a copy.

Open [**Intake interruptions**](docs/intake-interruptions.md) and go back two steps.
Why move 1,043,568 kg that already had a destination? Follow the reassignment
at California Street, then withhold Azusa. **Across the U.S.** repeats the
same assumptions for 916 single reporters and 830 pairs. Open [**Capacity
review**](docs/capacity-review.md) to see why the state and federal records
can put two sites in the opposite order. Choose three Texas files to check,
widen the ranges and follow the figures to the original rows.

In [**Truck shifts**](docs/intake-truck-shifts.md), try **Colorado**.
Doubling the fleet moves more waste in the simulation, yet one origin
loses 3,146,000 kg of service. Keep its original appointments and replay
the day at the shared gate. Then try **Texas** to see when protecting
the smaller fleet costs deliveries elsewhere.

Try [**Shared haulage → Moreno Valley**](docs/shared-haulage.md). Three hypothetical
cells compete for one receiving yard. On February 16, a second tanker uses the
last booking by noon. The single tanker makes its last pickup at 17:00.
Trace both schedules, then move the four-day interruption through every
possible start in 2025. Only two of 362 starts leave unmet storage in this
example. Test the same change across 771 groups and see who gets worse
even when a group improves. Then [keep December’s water](docs/shared-haulage.md#carry-water-across-new-year)
for a 731-day run. Under fixed gauges and uninterrupted service, restarting
from empty hides 48 trips in 2025 in this example.

Open [**Hourly rain → Denton**](docs/hourly-precipitation.md#denton-texas-april-2024).
Give the same three simulated cells the same daily totals from one NOAA gauge.
With two trucks and four days without treatment, steady rain fits within storage.
When the water arrives at the recorded hours, storage falls short by 20.420 m³
despite the same 167 trips. In [Glencoe](docs/hourly-precipitation.md#glencoe-minnesota-june-2024),
check the one interruption date out of 363 when rainfall timing reverses
which fleet leaves less water uncontained. Across [all 25,740 starts](docs/hourly-precipitation.md#what-changes-across-all-shutdown-dates),
16 comparisons change from adequate storage with both rain schedules to a
shortfall with recorded hours alone. In seven, storage first runs out
[after treatment resumes](docs/hourly-precipitation.md#a-shortfall-nine-days-after-reopening).
The weather and terrain come from public records.
The vehicles, routes, receiving limits and outages are assumptions.

Compare landfill filings, hazardous waste receipts, plant fuel use and county coverage.
The separate Massachusetts register adds disposal polygons and recycling reports.
Open [**Georgia**](docs/georgia-reports.md) to see how 2019's available cells can balance
while 85 of 87 complete rows disagree. Trace a permit through the reports and see
how county coverage changes when you restrict the map to operating municipal entries.
Use [**Test earlier estimates**](docs/georgia-reports.md#how-well-did-earlier-estimates-hold-up)
to compare all 78 pairs of capacity files from 2013 through 2025. One key
goes from 3.56 to 1,288.27 years. Hold net volume or fill rate fixed to
understand the change. Try the [five-year watchlist](docs/georgia-reports.md#what-would-a-five-year-watchlist-miss).
Of 150 initial estimates at five years or less, only 99 had a usable report
the next year. Of those, 90 were short again. Watching the earlier list alone
would miss 61 of the 151 later short estimates.
A later filing cannot establish when a landfill closed.
Start with **Storm operations → Bethlehem pair**. Two program records 319 m apart
give very different uphill areas. With identical rainfall, a hypothetical cell and
two daily truck slots, modeled shortfalls are 34.4 and 716.1 m³. Rotate the two surfaces
together, move the cell, trace a downhill path and inspect every day of the
[water and tracer calculation](docs/storm-operations.md). These are scenarios.
Open [the hourly drainage cutaway](docs/drainage.md) below the calendar to test
how much water would stay upstream of the sump under four conductivity assumptions.
The [single-cell replay](docs/drainage.md#measured-hours-and-the-drainage-layer)
also works where two nearby points lack complete gauges. In the Kapolei
example, moving the square 100 m north changes the modeled time at or above
30 cm from 43 hours to zero. Moving it south gives 79 hours with the same rain.
Select **Compare nationwide** for [4,378 direct links](docs/storm-operations.md#compare-locations-and-gauges-nationwide).
In 2025, 2,392 links have two common gauges. Holding the outage dates fixed,
changing gauges switches the storage outcome in 522 cases. Changing coordinates
switches it in 151 of the same 2,392 cases. Several links can refer to one site.
Open **EPA facilities** to [check the two identifiers](docs/epa-facilities.md)
behind this lead. Compare 19,535 selected ECHO rows with the national records, review
8,898 reported water keys and distinguish feature locations from actual drainage.
Open **Methane from orbit** to inspect NASA EMIT imagery, trace each plume complex
back to the satellite passes and compare the EPA filing for that year. At 1 km,
90 of 99 nearby complexes have multiple candidate records. [The field guide](docs/landfill-plumes.md)
shows how a change of coordinates or search radius can change the result.
Open **Surface change** to compare two USGS lidar surveys, orbit the measured terrain
and move a section through it. [Repeat lidar](docs/landfill-lidar.md) explains why
4,184 records have repeat project coverage but only 26 support paired measurements
under the current checks. Try both Juniper Ridge points to see the direction reverse.
Open **Airspace history** to explore 16,444 municipal filings across 1,335 EPA reporters.
See which disposal years changed, compare the dated landfill listing and vary density,
cover and settlement in a 3D stack. [Airspace history](docs/landfill-airspace.md)
explains the 12,738 illustrative models and why other filings have no geometry.
Open **US terrain** to inspect 3D relief around 7,270 landfill program records,
move a probe along an elevation profile and compare the same storm at two grid spacings.
[National terrain and runoff](docs/national-terrain.md) explains the 322 missing points,
three partial grids and how to replay each window from the original USGS bytes.
Open **Landfill gas** to compare methane generation, recovery and emissions across
18,670 filings. [Landfill gas and methane](docs/landfill-gas.md) shows how to trace
the waste behind each estimate, compare later filings at closed landfills and test
collection changes. A separate FrankenSim experiment shows how a gas header loses suction.
Open **Precipitation** to search two years of nearby NOAA gauge data, compare storm timing
and test a storage or pump outage scenario. [Precipitation and storage](docs/precipitation.md)
shows how to check the original observation and identify coverage gaps.
Open **3D terrain** to orbit 672 mapped Massachusetts disposal areas, inspect
elevations and replay nine test storms or a selected gauge day where supported.
[Landfill terrain and water](docs/landfill-physics.md) explains the FrankenThreeD
surface, the external FrankenSim hydraulic solver,
and where the model withholds site volumes or flags sensitivity to grid spacing.
The [national twin guide](docs/us-waste-twin.md) explains the evidence, remaining
gaps and how to build and verify the current edition.

> **M0 is in progress.** The [December reality check](planning/reviews/REALITY_CHECK_2026-12-18.md) covers the
> executable examples, failed checks and missing evidence as of December 23 UTC. The ticket trace is a fixture.
> The CLI now reads [Texas and California cards](docs/state-records.md). The commercial season and independent
> qualification of the pilot and milestone are still ahead.
>
> The repository holds the design plan (v1.2), the
> evidence it rests on, the full review record and a bead graph of 223 tasks. Implementation began on 2026-12-01:
> - **BD-000** (the day-1 web-archive capture of at-risk public data) is captured, verified and anchored with RFC 3161
>   timestamps ([`evidence/bootstrap/BD-000/`](evidence/bootstrap/BD-000/)).
> - The ask set for franken_accounting (**BD-152**) is filed as
>   [franken_accounting#19](https://github.com/Dicklesworthstone/franken_accounting/issues/19).
>   Run `python3 -I tests/e2e/bd-152/check.py` offline. It checks the full dated
>   record against the archived copy before reading the references. The original
>   still exits 8 for the missing UA-FA-WM-03 cross-reference. Preserve it as filed.
>   Keep any verified upstream reference or explicit §0.5 disposition separate.
> - The Rust workspace has `xtask check-allowlist` (**BD-010**), `xtask check-agents-md` (**BD-010a**),
>   `fwaste-wire` (**BD-011**: the `FMT-ENV-1` envelope, false-only no-claim flags, exact decimal strings and the
>   canonical JSON codec) and `fwaste-core` (**BD-012**: exact custody mass in micrograms over the admitted input
>   quanta, state-indexed volumes, explicit moisture, energy, price and accounting bases, `PvMoney`, bitemporal
>   time, and the typed refusals that stop a basis from being crossed).
> - **BD-014** is in progress. The refusal registry (`registries/refusals.toml`, 248 codes) is generated from the
>   plan's catalog. Wording guards 490–497 refuse phrases that would assert a no-claim flag. GATE-CORE-02 fails on the
>   plan as written: 66% of next actions are `human`, against a 25% cap.
> - **BD-015** (`fwaste-ledger`) is closed on its bootstrap bundle. It provides:
>   - an append-only, hash-chained effect journal and a content-addressed payload store;
>   - exactly-once admission keyed by occurrence id and payload digest;
>   - fencing leases and crash recovery;
>   - retention, legal holds and verified backups;
>   - bitemporal reads, so no read sees what was learned after its cut;
>   - a refusal of airspace consumed with no ledger entry;
>   - a monthly census that inclusion proofs cannot fake.
>
>   GATE-LEDGER-01's Rust and JavaScript legs pass, including a 10⁶-entry journal that replays bitwise. Its verifier
>   leg now passes through `fwaste-verify`. The MCP leg waits for BD-036, and `fwaste-gaterun` reruns the gate once
>   BD-028 closes.
> - **BD-021** (`fwaste-verify`) is closed on its bootstrap bundle. `fwaste-verify bundle <dir>` checks a bundle offline without
>   linking the ledger: the `MANIFEST.sha256`, hostile paths and links, the journal chain, CAS payloads, expiries
>   and receipts. Every parent key must match the occurrence and payload digest of one earlier commit.
>   That link survives payload expiry. Replay and recovery also check the effect kind, world, company
>   cell and writer fence. A fence starts above zero and cannot go backwards.
>   The verifier prints an `FMT-ENV-1` envelope and refuses with REF-530 or REF-531. The committed bootstrap
>   bundles verify with it. `fwaste-verify record <dir> --gate <id> --checkout <commit> --trust <file>` checks a
>   runner's Ed25519-signed `GateRecord` against an operator-held trust file. A forged PASS, an altered log,
>   another checkout, a command in the record, stale authorization and self-signed evidence are each refused
>   (REF-536). Bundles may also carry monthly folds, their census manifests and inclusion proofs. A proof shows
>   inclusion only, and a fold is complete only if its census agrees (REF-509). `fwaste-verify census <manifest>`
>   checks one fold on its own.
> - **BD-028** (`fwaste-gaterun`, a binary of the `xtask` package) is in progress. `fwaste-gaterun init --runner <id>`
>   creates a private runner home (0700) holding an Ed25519 key (0600) and the registered commands; `key` prints the
>   trust-file row. `fwaste-gaterun gate <id>` clones the repository at a pinned commit into a fresh checkout, so
>   uncommitted edits never reach it. It runs only the command the home registers for that gate, with a timeout. It
>   then signs a `GateRecord` over the result, log digest, [dependency locks](#select-a-gate-run-in-advance) and toolchain, and
>   `fwaste-verify record` accepts that record. `ka run <id>`, `ka run --matrix <milestone>`, `e2e <name>` and
>   `monitor <name>` run their own registered kinds the same way. A record binds its registered inputs, hashed
>   from the clean checkout. Before signing it rechecks tracked files, the index, dependency locks, input paths and digests,
>   and the runner's command file. A change leaves a log without a record. Rerun into a new output.
>   An `e2e` script must supply the [complete registered sequence](#check-a-registered-step-sequence).
>   For an individual run, [select the checkout, command and inputs in advance](#select-a-gate-run-in-advance).
>   Production still needs registration in dsr and a separate account whose key the author cannot read.
> - **BD-008** (the registry compiler, GATE-REG-01) is in progress. `registries/gates.toml` holds all 158 rows of
>   the plan's §51 gate register, each with its class, rung, milestone and pass arithmetic. A test keeps it, and the
>   table compiled into `fwaste-core`, equal to the plan. `fwaste-verify record` and `beads audit` hold every record
>   to it, so a runner record that mislabels a gate's class, rung or milestone is refused (REF-536).
>   `fwaste-verify gates --milestone M0 [--records <dir> --trust <file>]` lists a milestone's gates and, with
>   records, which exit gates have one that counts. `fwaste gate status` is the same view on the agent surface.
>   Read `exit_rows` for the §51 schedule and `due_exit_rows` for the total with §55.3 deadlines.
>   M0 has 21 scheduled exits and also needs DATA-03. M1 has 44 and needs CLOSE-01 and WALL-01 early.
>   Run each early gate with the earlier `milestone` in the runner's registration. Register it again
>   at its scheduled date for the rerun. The M0 DATA-02 fixture carries no exit credit.
>   Check `records_checked` first. Without a records directory this is only an inventory. Counts at
>   the top combine builds. Inspect `candidates` for the missing gates on each one. `closable` requires
>   all due exits on one checkout, dependency lock and toolchain. Within the directory the latest
>   verified whole-gate result applies. A conflict in the same second withholds credit. Supply the
>   full history, including failures. The reader cannot detect an omitted run. For a milestone without
>   exit gates, `needs_decision` points to the decision in §55.2.
>   `fwaste-verify plan check [--plan <file>]` checks the plan offline: §51 equals the compiled register, every row
>   that blocks a milestone is an `exit` gate due by it, and every gate, refusal code, KA row and bead the plan
>   names is defined (exit 8 with FWASTE-REF-541 or 540, naming each finding). It derives the four evidence
>   tools and their prerequisites from §57, adds the day-one capture and checks these 11 tasks against
>   the offline verifier's list. See `result.bootstrap_tasks` for their IDs. The checker pairs
>   all 46 integration rows in §57.21 with their scenario sections and required commands.
>   `result.scenario_commands` lists the assignments.
>   [BD-037](#inspect-a-mirror-publication-offline), [BD-038](docs/state-records.md#replay-the-installed-twin),
>   [BD-039](docs/haul-paths.md#check-it), [BD-200](#verify-the-december-outage-drill), BD-202,
>   BD-203, [BD-227](#replay-the-installed-f3-mirror), [BD-228](#check-the-installed-regional-review),
>   [BD-229](#replay-the-installed-market-comparison),
>   [BD-230](#replay-the-exact-bootstrap-diagnostic), [BD-231 and BD-232](#replay-the-texas-review)
>   and BD-238 through BD-241 have compiled
>   step inventories. Run `fwaste-verify plan check | jq '.result.scenarios_without_steps'`
>   to see the 30 remaining scenarios.
>   `fwaste-gaterun`
>   registers commands for every register milestone (M1.5, Week 1 and standing included), and a gate's own
>   command only with a class, rung and milestone the register holds.
> - **BD-022** (the bead-closure audit, GATE-VERIFY-02) is in progress.
>   `fwaste-verify beads audit .beads/issues.jsonl [--records <dir> --trust <file>]` checks that every closed bead
>   cites recognized evidence. The audit and gate status use the same verified run history.
>   One task needs a single checkout, lock and toolchain. Include all failed reruns in the directory.
>   [Approve a specific set of plans](#check-the-approved-runs-for-a-set-of-tasks) to hold every
>   selected task to the same build. The [scenario checks](#audit-a-quote-a-paid-stop-or-a-ticket-trace) and
>   the cases in §57.11 have fixed requirements. Other tasks still use the first line under
>   “Done when”, which can miss a required arm or mistake an example for an obligation. Complete
>   coverage of gates and known answers remains open. A `pass_self_verified` record never
>   counts. Until the export shows both BD-021 and BD-028 closed, an eligible task can cite its own
>   bootstrap bundle provisionally. A heading alone cannot authorize one. Its manifest must cover a
>   command, a source revision and an ADR-VER-04 log for that task under one run ID. The verifier
>   lists provisional closures under `awaiting_gate_record` and rejects a bundle if the latest supplied
>   runner result for a required check failed. A signed owner filing still needs its own check. An epic needs children
>   and all must be closed. REF-537 names each unsupported closure and why.
> - **BD-023** (the e2e harness and log schema, GATE-VERIFY-03) is in progress. `python3 -I tests/e2e/harness.py step
>   --gate … --bead … --step … [--expect N] [--timeout S] -- COMMAND…` runs one step in its own process group with a
>   deadline and prints one ADR-VER-04 line. A failed step returns 8 and prints the last envelope and its next
>   actions. The runner checks that `FMT-ENV-1` exit and ok agree with the child process, including a pipeline
>   that masks a refusal. Check the runner's exit even when the log parses. `fwaste_verify::e2e::check_steps`
>   checks the log structure. The log stores a digest of stdout. `fwaste_verify::e2e::check_registered`
>   also compares each line with the approved sequence and the actual stdout retained for that run.
>   Run [the combined check](tests/e2e/gate-verify-03/bd-023.sh) for the CLI controls, the ticket and
>   receipt trace, and a replay with deliberately altered transcripts.
> - **BD-024** (the known-answer register) is in progress. `registries/ka.toml` holds all 94 KA rows of Appendix K
>   and their 121 revisions, each word for word: a correction is a new revision citing its ruling, and the old one
>   stays. `registries/ka.lock` is append-only. Editing or removing a locked revision, unit summary, fixture or note is refused
>   (REF-538). An executable fixture runs only at its row's active revision, so a stale one is refused even when its
>   amounts match (REF-541). KA-WST-01, 02, 03 and 66 run from their fixtures against `fwaste-core`'s units, and
>   KA-WST-60, 61, 61b, 61c and 62 through the E124 card (`cargo test -j 1 --locked -p xtask --test ka_register`).
>   [Cases 80, 81 and 91](#inspect-the-active-known-answers) exercise the two material balances,
>   unweighed service bills and the before-and-after views of a corrected ticket month. The
>   [landfill replay](docs/twin-known-answers.md) binds 63, 64, 64b, 64c, 65, 76 and 92 to the separate ingest
>   calculator. Case 76 remains unresolved. The California metric control reproduces the historical figures,
>   but the active short-ton calculation changes the median and the set of comparable pairs. The original
>   November 30 B4 source bytes still need authentication.
> - **BD-025** (the KA-to-module matrix, half of GATE-SCOPE-02) is in progress. Each row's module and milestone in
>   `registries/ka.toml` must equal Appendix K.5's assignment for its base number. The 87 assigned base numbers
>   split into 76 at M1 and 11 at M2. Four lettered variants bring M1 to 80 cases. Now 75 have a
>   runner declaration, including the unresolved case 76. The other five still need one.
>   `bash tests/e2e/gate-scope-02/bd-025.sh` runs the matrix check and BD-027's trace under one
>   run id.
> - **BD-084a** (the first decision card, GATE-DECIDE-01's M0 arm) is in progress.
>   `fwaste quote special --profile <file>` prices a special-waste offer from a profile file: E124 in closed form, on
>   one contribution basis, over an AUF interval and a remaining-life set. The answer is `robust` (accept or reject)
>   or `indeterminate` with no action. The card distinguishes break-even from a profitable counter. E124 as
>   journey J2 states it is indeterminate over a life of 8–20 yr, with T* = 13.18 yr and accepting robust at $61.78/st
>   or more. λ (the displaced $32/cy) is marked uncertified. KA-WST-60, 61, 61b, 61c and 62 run through it from the
>   register. A profile with no determination (REF-808), mixed bases (REF-122) or a local-KPI objective (REF-174,
>   REF-185) is refused. The λ-certified card and `--site` are BD-084's, at M1.
>   With `--plan`, the command reads the same profile and returns the same decision and uncertainties.
>   With `--annual-cy`, [compare the years of lost contribution](#compare-the-years-of-lost-contribution)
>   at a stated incumbent volume.
>   Direct and prepared quotes carry [the same quantity claims](#check-the-amounts-on-a-quote).
>   Check `result.plan.profile_sha256` against the file you reviewed. Preparing this quote creates
>   no admission or commit token. REF-808 directs you to the authorized waste acceptance reviewer.
>   Enter a determination reference only after the reviewer approves that profile.
> - **BD-027** (the M0 thin trace, GATE-SCOPE-02) is in progress. A test fixture runs one scale ticket through the
>   real crates to a receipt that `fwaste-verify` checks offline:
>   - the ticket, movement and recorded load reconciled to a waste placement of 20 st;
>   - an airspace debit at the measured AUF interval, [47.61, 52.64] cy rounded outward;
>   - an uncertified λ interval of $0–$32/cy;
>   - the E124 special-waste card, `indeterminate`: revenue of $17.10–$18.90/cy against that λ, with accepting
>     robust only at $84.22/st or more.
>
>   The card refuses λ × ΔK as an opportunity cost (REF-124), a point answer inside the flip (REF-400) and λ per ton
>   without a density (REF-170). The bundle replays byte for byte. A node implementation recomputes the card
>   independently (`bash tests/e2e/bd-027/run.sh`). The script checks the nine-step transcript, including a
>   typed next action for each of four refusals. The [registered run](#check-the-ticket-to-receipt-trace)
>   also checks the original outputs. The M1 airspace modules replace the fixture.
> - **BD-060** now [reconciles scale tickets](docs/ticket-custody.md) by site, day and year in
>   `fwaste-core::stream`. Each load counts once. The same ticket ID with a different payload stops
>   the report. `bash tests/e2e/gate-stream-01/bd-060.sh` exercises a million seeded tickets and
>   compares every day and year with an independent integer calculation. M1 qualification remains open.
> - **BD-064** adds a [ticket-month replay](docs/ticket-month.md). Trace a 4,000 lb
>   discrepancy through a correction, inspect three review flags and vary how incoming
>   loads are classified. The synthetic example checks 200 rows over 20 days. The
>   [approved export path](docs/field/drop-admission.md) checks the grant, receipt,
>   mapping, tenant and expiry again before a reported scale reading enters Shadow.
> - The [BD-136 checkpoint simulation](docs/field/drop-admission.md#check-a-sample-at-a-date)
>   distinguishes a pending request from a missed deadline. Reconcile corrected tickets
>   and split placements, keep shared loads as intervals and inspect the evidence for a
>   refusal. Only the owner can attest to a real sample or record a missed checkpoint.
> - **BD-016** (forecast registry) is in progress. Forecasts are registered as ledger effects before they
>   resolve. A late registration or an early resolution is refused (REF-206). Every witness is `LocalSequence`
>   (OPEN-FCST-1's default), so a public prospective claim is refused without an external anchor (REF-216). Later
>   vintages never reach an earlier cut. Each resolution is scored by its registered rule (CRPS, Brier, interval
>   or log score). The leaderboard and monitor compare unique pairs on the same published outcome.
>   A breach requires downgrading the model's known claims to `Estimated` and widening intervals until
>   recalibration. The [claim check](#check-a-forecast-backed-claim-after-a-breach) can inspect a
>   superseding estimate. Reading the monitor leaves the original claim untouched.
>   [A sample forecast](#register-and-check-a-sample-forecast) stores its draws before registration.
>   The score is the exact CRPS of its empirical distribution. Historical follow-up commands keep the
>   observation cut. The triage list keeps a forecast pending until its declared vintage has one
>   unambiguous observation.
> - **BD-018** exposes [historical calibration](#replay-a-calibration-at-a-historical-cut) through
>   `fwaste replay <run> --as-known-at <t> --calibrate <file>`. The M0 exercise checks the
>   earlier cut after a correction. The M1 exit gate remains open.
> - **BD-013** (claim model) is in progress. A claim cannot exist without an evidence class and a basis (REF-210),
>   and its value is read only together with them and its five-dimension knowledge state. Quantity sets intersect
>   only jointly valid members, return the set when asked for a point (REF-230), and show contradictions rather
>   than averaging them (REF-904). Synthetic and Shadow data stay out of the twin. `xtask check-envelopes` runs
>   GATE-CLAIM-01's check: no bare numbers, and basis, evidence class and knowledge state on every claim.
>   [Follow a claim refusal](#follow-a-claim-refusal) to inspect the missing input, examine shared
>   evidence or read the same set without asking for a point.
> - **BD-009** (the safety and supply-chain policy, GATE-SUB-SAFE-01 and GATE-SUB-QUAL-01) is in progress.
>   `cargo xtask check-safety-policy` fails when a crate of an admitted closure stops inheriting
>   `unsafe_code = "forbid"`, when a `.github/workflows` file exists, or when a natively built dependency or a
>   Consume substrate's unsafe boundary has no row in `registries/boundaries.toml`. It also fails while a row has
>   no reviewer, which holds today: the 8 inventoried boundaries (asupersync and wasm-bindgen-shared in `main`;
>   fsqlite, blake3, psm, stacker, iana-time-zone-haiku and wasm-bindgen-shared in `ingest`) await the owner's
>   review. `cargo xtask check-stack-lock` binds each Consume row of `franken-stack.lock` (asupersync, fsqlite) to
>   the version, `Cargo.lock` checksum, published commit and features the build consumes; qualifying a pin needs a
>   gate-runner record (GATE-SUB-QUAL-01), so it reports `unproven` until one exists.
> - **BD-017** (runtime) is in progress. `fwaste-runtime` is the only crate that links asupersync (`=0.7.0`, slim
>   stable profile). It runs pinned binaries out of process in their own process group, with a cleared
>   environment and a native deadline. At the deadline the whole group is killed and reaped. `Runtime::admit`
>   submits a ledger intent exactly once: through crashes, lost acknowledgements and unknown commit outcomes it
>   reopens the writer and resubmits on the runtime's timer, and it never retries a refusal.
>   `cargo xtask check-stack-use` reports ADR-SUB-03's six admission conditions. The CLI's doctor exercises
>   the lab runtime. Four conditions stay unproven without a [selected runtime run](#check-runtime-admission).
> - **BD-020** (sealer) is in progress. `fwaste-sealer` keeps an evaluator key in a store of mode 0700 and draws
>   seed blocks when a request is committed: never chosen by the agent, never reused within a family, the same
>   block on a retry. Each receipt carries a commitment to its seed, which the sealer re-derives and checks on
>   every load (positive replay). From an account that cannot read the store, every read is denied alike and the
>   sealer refuses with FWASTE-REF-604; `fwaste-sealer witness` is that account's evidence. Sealed truth
>   (`fwaste_sealer::truth::TruthParcel`) holds a parcel's exact dry mass by component, water and degradable
>   carbon. Splits, merges and water removal conserve every component exactly, and a breach is FWASTE-REF-119. A
>   world's truth is sealed in the store under a digest and read back only under it. The sealer can also
>   [seal and replay a terminal valuation](#seal-and-replay-a-terminal-valuation) for a drawn block.
> - **BD-030** (CLI) is closed on its bootstrap bundle. `registries/verbs.toml` registers all 252 verbs the plan and docs name, and
>   the `fwaste` binary parses against it. An unknown word gets a runnable "did you mean"; a verb registered for a
>   later milestone is refused with FWASTE-REF-535. The [dispatcher](crates/fwaste-cli/src/run.rs) lists all
>   59 M0 verbs as built. Run `fwaste robot-docs verb list` to check your build. Gate evidence for each
>   capability is tracked separately. See [how to follow a milestone refusal](#follow-a-milestone-refusal).
>   - `fwaste robot-docs`, the index: the worlds (only `sim` runs here), the grammar, the verb groups and the
>     topics, each saying whether this build has it. The tour, nouns and study topics are available too.
>   - [Airspace surveys](docs/airspace.md) and [haul paths](docs/haul-paths.md) from pinned inputs.
>   - [State records](docs/state-records.md) for ownership, disagreements, tasks, link review, benchmarks
>     and forecasts. A card export withholds the state facts.
>   - [Five offline source operations](#inspect-a-mirror-publication-offline) for status, snapshot history,
>     release rights, sentinel outcomes and changes since the previous publication.
>   - [Federal site search and detail](#search-a-pinned-federal-index) by ID, name, alias or distance.
>   - `fwaste robot-docs refusals` lists the Appendix I actions. `next.argv` preserves the registry
>     shorthand. For a built command, fill the named inputs in `next.template`. For an actual refusal,
>     use the action in that response, which can include the original paths, pins and mandate.
>     Site, source, survey and travel follow-ups keep the caller's world, principal, mandate and cutoff.
>     A restricted grant can leave a human next step. Executing a command rechecks the grant at the current
>     time. A historical cutoff cannot reinstate expired access.
>     `next.built` and the legacy count `runnable_next_actions` tell you which verbs have handlers.
>     Only a successful retry that addresses the original problem counts toward the recovery gate.
>     The registry still has 163 human actions in 248 entries, above the limit of 62.
>   - `fwaste robot-docs schema [--verb <id>]`, the JSON Schema of `FMT-ENV-1` and of every verb's input, with an
>     example call. With `--json`, every one of the 252 verbs prints exactly one envelope that fits that schema;
>   - `fwaste units convert --from <q> --to <basis>`, an exact conversion returned as a checked claim (a point, or
>     a certified enclosure when the decimal does not terminate). A bare ton, a stateless volume, a change of mass
>     basis or a mass ↔ volume conversion without a density is refused. `fwaste robot-docs units` lists the units,
>     qualifiers and examples;
>   - `fwaste replay <run> [--as-known-at <t>] [--calibrate <file>]`;
>   - `fwaste receipt export <run> --out <dir> --plan` checks the committed journal and payloads, then shows the
>     destination, head, receipt count, expired payloads and any torn tail without creating a directory. Choose an
>     absent or empty directory outside the run. Drop `--plan` to export the current committed prefix and have it
>     checked by the offline verifier. Compare the returned head with the preview before handing an auditor the
>     bundle and `fwaste-verify bundle <dir>` (IW-10). The preview reserves nothing. For a historical read use
>     `fwaste replay <run> --as-known-at <t>`. An export cannot take a historical cutoff.
>   - `fwaste forecast show <run>` and `fwaste forecast monitor <run> --monitor <file>`, reads of BD-016's registry
>     at an `--as-known-at` cut: each forecast's record, witness, scored resolutions and whether it may back an
>     internal or public prospective claim, and a declared monitor's state.
>   - The other handlers cover bare triage, doctor, gate status, effect status, replay diff, five claim
>     operations, forecast registration, scoring and leaderboard, and seven W0 material operations.
>     Local W0 digest equality is separate from parity with the pinned upstream tool.
>     [Check or restore the bundled release](#restore-the-w0-material-tables) from outside the checkout.
>     [Look up one material property](#look-up-one-material-property) with its conditions and source.
>     [Export the reviewed W0 sources](#export-the-reviewed-w0-sources) for a local material compiler.
>
>   A test parses every `fwaste …` command in the plan, docs, refusal next actions and e2e scripts against the
>   registry, so a synonym fails it.
> - The separate [ingest workspace](ingest/Cargo.toml) contains the mirror, rights and dialect checks, twin
>   compiler and field connectors. Its test cohorts exercise algorithms. The
>   [archive replay](docs/state-records.md#check-it-against-the-archives) checks the CLI against retained
>   inputs. The original mirrored-byte benchmarks still need qualification.
> - The operator sample preflight (**BD-135 / BD-136**, in progress) checks authorized CSV exports and produces
>   correction-aware ticket and invoice totals, a many-to-many `JoinReport`, and placement comparisons that count
>   each native observation once across all declared sources. Fixed-charge billing screens both discrepancy
>   directions and disputes; an explicit v4 window includes later invoices and credits without changing native
>   posting-month controls. Saved inspections carry source and evaluator fingerprints; `replay` recomputes their
>   complete results under current authorization, loading evaluator source directly instead of bytecode caches.
>   Run the [synthetic example](docs/field/operator-sample-contract.md) and
>   [compare the Python and Rust readers](docs/field/reader-comparison.md). Swapping two
>   links changes account bounds even when both degree distributions and the 35-ton total
>   stay the same. Production ingestion and the real-operator checkpoints remain open.
>
> Agents start from [`AGENTS.md`](AGENTS.md) and `br ready`.

## Why waste

A waste company takes custody of material that nobody wants, and it is paid to take it at the curb, at the gate
or at the landfill. Its value comes from a network: routes and trucks, transfer stations, recycling facilities,
scrap recovery, and above all landfill airspace, a scarce and permitted volume that is used up one ton at a time
and then owes decades of gas, leachate and post-closure care. Much of that network is visible in public data:
EPA's greenhouse-gas reports and landfill gas programme, the facility registry, enforcement records, and state
permit, tonnage and fee files.

FrankenWaste models that chain from the bottom up, so that an agent can operate it and anyone can check the
evidence behind every number. The design follows the pattern of
[franken_mining](https://github.com/Dicklesworthstone/franken_mining) and
[franken_aggregates](https://github.com/Dicklesworthstone/franken_aggregates), two natural-resource systems in
the same suite.

## What it will be

- **A simulator of the waste enterprise**, end to end: collection routes and truck fleets, transfer stations,
  recycling facilities (MRFs), scrap-metal recovery and sale, landfills, airspace and tipping fees, landfill gas
  and leachate, closure and post-closure, markets, capital and accounting.
- **A national landfill and disposal-market twin**, built only from free public data, with every source
  content-addressed, bitemporal and carried with its usage rights.
- **A gym for agents.** Agents are scored on long-run value from one valuation date, not on this quarter's
  cash. Exact oracles and planted exploits catch policies that game the score.
- **An agent surface** of typed verbs whose every refusal names the next action.

Every load-bearing statement in the plan carries a label: FACT (with an evidence anchor), DESIGN (with a decision
record), HYPOTHESIS (with a named test), TARGET (with a gate) or OPEN (with an owner, a due milestone and a
fail-closed default).

### What it is not

- Not a fitted cost-per-ton model. Collection enters the airspace season through state-conditioned bridges, and
  leaving a bridge's support forces a full route-day resimulation.
- Not a source of non-public competitor data. A market wall refuses it (§30).
- Not a guarantee. Kills (§52) state in advance what is withdrawn and what is kept when a capability fails its
  gate.

## Milestones

Dates are targets; gates decide.

| Milestone | Target | What it delivers |
|---|---|---|
| Week 1 | before 2026-12-31 | Day-1 `wget --warc` capture of at-risk public sources, anchored externally (EPA's current LMOP information-collection approval expires on 2026-12-31) |
| M0 | 2027-02-28 | Spine and truth: the core crates (wire, units, ledger, runtime, sealer, verifier, CLI), the two ingest crates, the TX/CA twin pilot, `wastedb` W0 packs and the known-answer register as executable fixtures |
| M1 | 2027-05-31 | The wedge: streams, collection, disposal and the gym; one vertical slice from ticket to route-day to airspace to receipt; the Commercial season and the special-waste quote in simulation; the F3 test of the twin's regional rankings |
| M1.5 | 2027-08-31 | Checkpoint: closes the gates moved out of the M1 exit |
| M2 | 2027-11-30 | Company tier in simulation and the national twin: site cards and catchments, MRF partitions, scrap and organics, municipal bids and rate cases; the first Part IX journeys |
| M3 | 2028-05-31 | Capital programmes, M&A and remedies; the read-only TUI; remote-sensing members; portfolio runs |
| M4 | 2028-11-30 | Books: the franken_accounting bridge and account pack; a five-season company run whose workpapers post |

A gate's milestone is a deadline, not a start date (§55.3). Gates come in four classes (ADR-VER-08): `exit` gates
block their milestone, `cap` gates are evaluated but never block, and `review` and `monitor` entries are never
prerequisites.

## Repository layout

```
AGENTS.md                                            rules and commands for implementation agents
Cargo.toml, crates/                                  the main Rust workspace: xtask, fwaste-wire, fwaste-core, fwaste-ledger, fwaste-runtime, fwaste-sealer, fwaste-verify, fwaste-cli
ingest/                                              isolated fwaste-ingest and fwaste-mirror workspace
wastedb/                                             local W0 packs and extension sidecar
registries/scope.toml                                crate and dependency allowlist per milestone (GATE-SCOPE-01)
registries/refusals.toml                             every refusal code, exit and typed next action (generated; BD-014)
registries/verbs.toml                                every verb, its words, args, flags and milestone; the CLI is generated from it (BD-030)
registries/ka.toml, ka.lock                          every known answer and revision of Appendix K, and its append-only lock (BD-024)
tests/e2e/                                           end-to-end scripts; bootstrap.sh writes evidence/bootstrap/BD-xxx/
evidence/bootstrap/                                  bootstrap closure bundles (ADR-VER-05)
tools/week1_capture/                                 the BD-000 day-1 capture: inventory, wget --warc, WARC-only report, anchoring
tools/decision_checks/                               offline inventory readers, process models, report comparisons and the local atlas publisher
docs/us-waste-twin.md                                the sixteen atlas views, their inputs, worked examples, replay and installation
docs/shared-haulage.md                               shared tankers, shift books, timing, opening stocks and regional comparisons
docs/hourly-precipitation.md                         NOAA gauge hours, station exclusions, paired shifts and outage calendars
docs/drainage.md                                     storage under the cell, hourly gauges and 100 m placement tests
web/                                                 franken-waste.com: a static site whose twins and calculators run this workspace's Rust as WebAssembly
docs/upstream/, docs/field/                          upstream ask filings; owner drafts for field-data requests
COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md   the plan (assembled from planning/plan_parts; do not hand-edit)
MOR_CASE.md                                          neutral evidence case file (E### rows; Appendix J)
MOR_CLAIMS.jsonl                                     audited claims from the modes-of-reasoning run (Appendix C)
MODES_OF_REASONING_REPORT_AND_ANALYSIS_OF_PROJECT.md the modes-of-reasoning report
deep_research_prompt.md, deep-research-results-chatgpt.md   owner documents (inputs, not verified facts)
.beads/issues.jsonl                                  the bead graph (br workspace, prefix fw)
.mor/run-20261130T2200Z/                             modes-of-reasoning run: raw passes, audit, reproductions, final snapshot
planning/
  PLAN_SPINE.md    the frozen v0.2 spine the parts were written against
  plan_parts/      the plan's source parts (00_part_0.md … 90_appendices.md)
  plan_tools/      assemble.py (builds the plan), check12.py (bead-table checks), edit12–17.py (applied plan edits)
  research/        research memos R1–R3: FrankenSim matdb, franken_accounting, US/Canada landfill data
  brenner/         Brenner hypothesis session: passes B1–B4, the X1 cross-exam, lead adjudication ADJ-01..28
  idea_wizard/     30 → 5 → 15 idea generation
  mor/             marching orders for the modes-of-reasoning passes
  reviews/         fresh-eyes reviews R-A and R-B, the external deep review EXT-1, and the bead reviews
  beads_gen/       the plan-to-beads compiler: gen.py, coverage.py, load.py, sync.py, desc/ (one markdown body per bead)
```

The bead bodies in `planning/beads_gen/desc/` are the same text as `.beads/issues.jsonl`, rendered as markdown so
they can be read on GitHub. The `patchNN.py` scripts beside `gen.py` record how the compiler was changed during
bead polishing; they have been applied and do not run again.

<a id="try-two-decisions-with-just-the-installed-cli"></a>

### Try the installed CLI from any directory

Run `fwaste robot-docs tour` from any directory. Its `examples` contain five synthetic input files with
their SHA-256 digests. The tour's commands use the same readers and calculations as local files. The
examples are separate scenarios. The quote uses the density and remaining life in its own profile.

```bash
fwaste quote special --profile fwaste:example/e124 --plan |
  jq '.result | {example, verdict, flips, first_profitable_price_per_st, plan}'

pin="$(fwaste robot-docs tour | jq -r '.result.examples.loads.sha256')"
fwaste airspace status --survey fwaste:example/loads --pin "$pin" \
  --def net_apparent --as-of 2026-01-03T10:00:00Z |
  jq '.result | {scope, custody, holds: .airspace.holds}'
```

The quote changes sign at about 13.18 years. The [three-load survey](docs/airspace.md#follow-placed-loads-back-to-the-scale)
shows 40 to 60 short tons of remaining capacity. Run it one second earlier to see how a late approval changes that range.

With local inputs, a missing `--network` or `--survey` file gives exit 5 when
the supplied digest is well formed. Import the approved file and keep the
original `--pin` on the retry. A mismatched file fails verification with exit 8.

The [haul example](docs/haul-paths.md) follows one origin to two landfills. The roads are dated June 30.
The prices and the recorded paths first appear on July 1. The direct trip north costs $52.80 to $61.07
per short ton delivered. Flow control rules out the transfer to the same landfill.
If the direct route has a daily limit of zero, the northern landfill is unreachable on these terms.
Allowing the transfer would bring it back at $60.24 to $69.14, above the southern route's $45.88 to $57.39.

```bash
pin="$(fwaste robot-docs tour | jq -er '.result.examples.network.sha256')"
fwaste market paths --origin cell-17 --network fwaste:example/network --pin "$pin" \
  --as-of 2026-07-01T00:00:00Z |
  jq '.result | {priced_on, roads: .snapshot.as_of, paths: [.paths[] | {path, usd_per_st, stopped_by}]}'
```

The last two files pair a federal index with dated state records. Find a program listing and inspect
the same filing on either side of a correction. These commands need no network or local data files.

```bash
tour="$(fwaste robot-docs tour)"
sites="$(printf '%s' "$tour" | jq -er '.result.examples.sites.sha256')"
cards="$(printf '%s' "$tour" | jq -er '.result.examples.state_cards.sha256')"
fwaste site search --name 'Listed four' --index fwaste:example/sites --pin "$sites" \
  --cards fwaste:example/state-cards --cards-pin "$cards" \
  --as-of 2026-12-20T20:36:24Z | jq '{hits: .result.search.hits, next: .next_actions}'
for cut in 2026-12-20T20:36:24Z 2026-12-20T20:36:25Z; do
  fwaste site show lmop:24 --set --index fwaste:example/sites --pin "$sites" \
    --cards fwaste:example/state-cards --cards-pin "$cards" --as-of "$cut" |
    jq '{reading: (.result.site.remaining.state_evidence | {status, comparison}), next: .next_actions}'
done
```

The first state range is 40 to 90 short tons, leaving a gap of 856 short tons. One second later
the revised range of 360 to 810 short tons overlaps the federal estimate. Use `--members` in
place of `--set` to see the source rows and earlier comparison. Neither reading identifies
a single physical capacity. The [state records guide](docs/state-records.md) follows the
filings through to the named parties and the evidence needed to resolve a disagreement.

When reading local files, keep both pins from the reviewed release. A missing
index or state file with a valid pin gives exit 5 and `FWASTE-REF-253`. Import
that file and retry the same command. Links and changed bytes give exit 8
and `FWASTE-REF-530`. Check the source before replacing a pin.

Try adding [`--threshold-st 507`](docs/state-records.md#test-a-capacity-requirement)
to both reads. Look at `state_evidence.comparison.threshold`. In the second
reading the federal upper bound displays as 507 short tons, yet the unrounded
balance falls short. Whether the state figure clears 507 depends on density.

The [ownership replay](docs/state-records.md#check-the-57-california-ownership-comparisons)
checks the original 57 California sites. A public-sector label explained
32 of the historical agreements. Only 15 sites have a direct name or brand clue.

To find the reporters that need a fresh look after a SWIS update, use
[`state_cards.py --changes`](docs/state-records.md#find-what-changed-at-each-release).
It compares each release to its predecessor and separates new disagreements,
ranges that now overlap and sites that can no longer be compared.

To understand a term, look it up in the domain list. Each entry explains the units, what the
observation covers and which commands this build implements. The separate `nouns` list groups
all registered commands by their first word.

```bash
fwaste robot-docs nouns | jq '.result.domain_nouns[] | select(.name == "AUF")'
```

To review or vary the quote, save the exact bytes to a new file. The example approval covers only this synthetic
exercise. A real profile requires its own approval. `jq -j` preserves the original final newline without adding one.

```bash
(set -C && fwaste robot-docs tour | jq -j '.result.examples.e124.text' > 'reviewed offer.json') &&
  fwaste quote special --profile 'reviewed offer.json' --plan
```

The `fwaste:example/` names above select packaged inputs explicitly. Prefix a local path with `./` if it
has the same name. An unreadable local file still fails. If `doctor` reports missing material tables, follow
[the W0 restoration steps](#restore-the-w0-material-tables) before checking the installation again.

Pass every argument as UTF-8. An undecodable argument stops the command with exit 2
before it can create files. If you supply `--principal`, use the exact caller name in
Unicode NFC. If a recovery command cannot reproduce a mandate path exactly,
follow the printed instructions with the same caller, mandate and observation time.

For a portable quote, supply the profile and any mandate as regular files in
the working directory. A symbolic link cannot stand in for either import.
A receipt check with `--receipt-pin` also rejects a linked destination. Use
a private directory you control and keep it unchanged during verification.

### Follow a milestone refusal

`fwaste gym baselines` names a later milestone. On M0 it exits 2 with `FWASTE-REF-535`.
The public follow-up, `fwaste robot-docs verb list --milestone M0`, lists what this build can run.

If you specify a world, principal or mandate, the CLI checks whether that caller can read the list.
An allowed action keeps the supplied options and time cut. Pass the returned `argv` as separate
arguments, including any spaces in a filename. The CLI checks the grant again at execution time.
An earlier `--as-of` cannot revive an expired grant. A quarantined policy requires an independent
rerun, so the action is `human` and has no command.

Spelling suggestions check the corrected operation and the fallback listing separately. If
you mistype `status` as `stats` in `fwaste gate status`, a grant limited to the verb list
permits that list and withholds the corrected status read. Only the misspelled word changes. A file or ID
with the same spelling keeps its original value. An export suggestion includes `--plan`
even if the mistyped request omitted it. Review the preview before deciding to write a copy.

The same rule applies after a refusal. For example, converting `10 t` to `cy loose` without
a density claim returns `FWASTE-REF-906`. A grant limited to `units.convert` gets a human
action. If it also permits `robot-docs.units`, the command opens the units guide with the
original caller, grant and cutoff. The CLI checks the grant again when you run the command.

Append `--plan` to `gate status`, `effect status`, `replay diff`, `forecast show`
or `forecast leaderboard`. A successful preview includes `result.plan.read_pin`.
Run `next_actions[0].argv` as individual arguments after checking the inputs.

```bash
fwaste gate status --milestone M0 --plan |
  jq '{review: .result.plan, retry: .next_actions[0].argv}'
```

The command carries `--read-pin` and checks current access. If the result changes,
review the new preview before adopting another pin. A successful review of a gate
inventory can still say `closable: false`. No review grants write access.

After a successful receipt export, `result.bundle` names the copy that was verified. The
check command prefixes a leading dash with `./` so the verifier reads a path. For a name
such as `record <batch1>`, the response gives a human action because the wire format
reserves angle brackets for placeholders. Pass the path as one argument to
`fwaste-verify bundle`. The copy already exists.

To hand off that export, send the verified directory and give the recipient
`result.manifest_digest` through a separate trusted channel. The printed
`result.portable_check.argv` runs from inside the received copy. It has no sender
paths. With the original `sha256:` value in `pin`, run

```bash
fwaste-verify bundle . --receipt-pin "$pin"
```

The digest covers the exact bytes of `MANIFEST.sha256`. The verifier requires
the full receipt sequence, the journal and the listed files. An empty destination
gives exit 5 before import. A different valid export, an unlisted file or a missing
receipt fails verification with exit 8. Keep the original pin when retrying.

To check this against a matching M0 binary on your path, run from the repository root with Python 3.11 or newer.

```bash
timeout -k 10 1590 python3 -I -B tests/e2e/gate-core-02/verbs.py --binary fwaste
```

The exercise tries all 252 published examples under a quarantined Sim policy. It then retries
the 193 later verbs under a grant that permits only the listing and follows each returned command.
It checks the caller, eight claim flags and the exact 59 available verbs. This covers the verb
examples. GATE-CORE-02 also requires checking recovery for every registered refusal code.

To see which verbs do their work, and not only parse or refuse, run the CLI suite and count its logged calls.

```bash
bash tests/e2e/gate-surf-01/census.sh
```

It prints, for each milestone, how many verbs are registered, built, worked and refused. A verb worked only if one of
its own calls exited 0 or 4. Help, a `--plan` preview and a usage error do not count. Exit 8 names each built verb
without such a call and each later verb whose refusal no call shows.

### Trace a result

| Starting point | Follow the evidence |
|---|---|
| A filing | [Reopen its captured page](#reopen-the-epa-page-behind-a-facility). The separate [mirror](ingest/) checks source bytes, access rights and release dates. A later capture can change what was knowable at a given date. |
| A CLI result | [The registry](registries/verbs.toml) supplies the grammar. [Handlers](crates/fwaste-cli/src/run.rs) return a versioned envelope with the result or a refusal and next action. For a journaled run, follow the [ledger](crates/fwaste-ledger/) to the stored bytes and check the exported receipt with the [offline verifier](crates/fwaste-verify/). |
| A private atlas scenario | [The publisher](tools/decision_checks/atlas_release.py) binds local studies and their pages to a release. [Compare the source calculation with offline Chrome](docs/us-waste-twin.md#check-the-two-capacity-pages) before trusting a changed installation. Annual reports fix the inputs. The trucks and closures are assumptions. |
| The [public site](#build-the-website) | [The extractor](web/src/extract.ts) cuts federal data for the site. The [Rust engine](crates/fwaste-verify/examples/site_engine.rs) runs in WebAssembly. State records, private receipts and atlas files stay out of the site. |

### Check a saved response or draft wording

Use the offline verifier on one saved `FMT-ENV-1` response. For example, run these
checks on a private response file and on a separate UTF-8 text draft.

```bash
fwaste-verify envelope "$response"
fwaste-verify wording "$draft"
```

`envelope` checks the frame, the eight false flags, claim fields and the action attached
to each refusal. A valid refusal passes this check. Read `result.operation_exit` and
`result.operation_succeeded` for the outcome of the original operation. The verifier
reports the digest of the input bytes, including any final newline. A valid shape cannot
establish origin or verify a calculation. Use the receipt bundle to check the ledger.

`wording` returns exit 3 for a guarded phrase, with its byte offsets and a suggested
rewrite. Review the draft again after each edit. A clean scan confers no authority.

### Restore the W0 material tables

Set `FWASTE_WASTEDB_ROOT` to choose the installation explicitly. Otherwise the CLI
walks up from the current directory and stops at the first `wastedb` with a
`packs` or `sidecar` entry. If either half is missing, repair that installation
or select another one explicitly. A complete copy higher up the tree cannot
supply a missing measurement. A source directory named `wastedb` with neither
entry leaves discovery unchanged.

If a material query, density conversion or doctor check reports FWASTE-REF-105, 205 or 513,
run the printed reference check. It compiles the five tables and extension sidecar packaged
with this binary twice. It leaves the selected installation alone.

```bash
fwaste wastedb bundle check --reference |
  jq '.result | {source, bundle_digest, sidecar_root_digest, active_root_checked, matches_configured_pins, recovery}'
```

Use the release owner's `FWASTE_WASTEDB_EXPECTED_BUNDLE` and `FWASTE_WASTEDB_EXPECTED_SIDECAR`
pins when available. A successful reference check can report a mismatch. Keep the pins
and obtain the matching release. Without pins, the check establishes internal consistency
only. Every operational read, including a density conversion, checks any configured pins.

To extract a matching copy, choose a **new** directory with a path in Unicode NFC.
The command refuses an existing directory, even if it looks empty. Set the root to
the parent of `packs` and `sidecar`.

```bash
copy="$PWD/w0-release"
fwaste wastedb bundle check --reference --out "$copy" &&
  export FWASTE_WASTEDB_ROOT="$copy" &&
  fwaste wastedb bundle check &&
  fwaste wastedb query --closure
```

Check the selected release's digest, then retry the original operation. The example below
converts 133.5 kg to one cubic meter of loose MSW using the packaged density claim.

```bash
fwaste units convert --from "133.5 kg" --to "m3 loose" --density bd.msw.loose
```

The reverse conversion uses the same checks. For example, the ferrous HMS 1
prior gives 720 kg for one cubic meter of loose material.

```bash
fwaste units convert --from "1 m3 loose" --to "kg as_received" --density ferrous.hms1.density
```

The result is an estimate. Inspect `result.density_claim` for the claim ID,
source, uncertainty interval, claim digest and bundle digest. To compare
the conversion with a lookup, match `result.evidence.from` in both replies.
It identifies the exact claim, so revising a bound changes the reference
even when the claim ID and point estimate stay the same.

To review the conversion first, add `--plan`. The preview checks the evidence
and gives you a command pinned to that release. It withholds the converted value.

```bash
fwaste --plan units convert --from "133.5 kg" --to "m3 loose" --density bd.msw.loose |
  jq '{pin: .result.plan.pin, command: .next_actions[0].argv}'
```

Pass the printed `argv` as separate arguments. The command carries the bundle digest
in `--pin`. If any part of the release changes, even an unrelated prior, the request
stops with FWASTE-REF-513. Restore the reviewed release or inspect the replacement
before preparing another conversion. A pin requires `--density`.

For a quantity reported as “500 kt”, establish which ton the source used before
converting. Enter `500000 t` for metric tons or `500000 st` for short tons. The
ambiguous abbreviation yields FWASTE-REF-100 even in a preview.

For a load of 10 metric tons of loose municipal waste, inspect the numerical
precision of the volume and the uncertainty of the density separately.

```bash
fwaste units convert --from "10 t" --to "m3 loose" --density bd.msw.loose |
  jq '.result | {volume: .representation, density: .density_claim.uncertainty}'
```

At the estimated 133.5 kg/m³, the exact quotient is 20,000/267 m³. The
`certified_enclosure` from 74.906367041198 to 74.906367041199 m³ accounts
only for writing that quotient as a decimal. The density estimate itself
has bounds of 89.0 and 178.0 kg/m³. Substituting those densities gives
about 112.36 and 56.18 m³ respectively for the same load.

The W0 qualifiers `as_received_wet`
and `as_received_dry` both describe material as received. The density keeps
the original qualifier. Converting to dry solids would require a moisture
measurement.

Lookup and conversion preserve the precision of each source measurement.
For example, a density entered as `1.3350e2` in a W0 table carries a value
of `133.50` and a quantum of `0.01` kg/m³. Each bound keeps its own quantum.
On the command line use ordinary decimals, as in `--from "133.5 kg"`.

Use the claim ID for the material and its state. Loose, cart, compacted in
truck and baled volumes have different densities. The CLI spells the truck
state `compacted_in_truck`. The stated uncertainty must span a positive
range containing the estimate. A regulatory convention or a solid crystal
density cannot supply the bulk measurement.

### Look up one material property

Start with `--validity` to see the available bases, conditions and sidecar
fields. Use `--list-states` for bulk densities. Either list accepts optional
`--material` and `--property` filters and reports the active bundle digest.

```bash
fwaste wastedb query --list-states --material occ_11
fwaste wastedb query --validity --material msw_paper --property bmp_per_dry_mass
```

An unfiltered list offers one command per property. A filtered list offers
one action per row, in the same order. For example, inspect the two baled
cardboard sources and the exact command for each.

```bash
fwaste wastedb query --validity --material occ_11 --property bulk_density_baled |
  jq '. as $list | .result.claims | to_entries[] |
      {id: .value.claim_id, source: .value.source_ref, action: $list.next_actions[.key]}'
```

Run a command action as an argument array. It carries the material, property,
basis, conditions, caller, date and `--pin` for this bundle. If the selectors
cannot reopen that row unambiguously, the action asks for a review. An empty
list offers no commands. A changed table or sidecar invalidates the pin
even when the reported value stays the same. The installation's bundle
and sidecar pins still apply.

Add `--plan` to a pinned lookup to check the installed release and selection
without returning a measurement. Follow its command to recheck and read.
Without `--pin`, a plan checks the request syntax before installation.

For example, two estimates of baled OCC-11 have the same value, 593.3 kg/m³.
The EPA prior and the paper grade specification have different sources.
Supplying only `volume_state=baled` leaves two candidates and returns
`FWASTE-REF-100`. Select the grade or the prior explicitly. Quote the
conditions together so the shell passes them as one argument.

Use one `key=value` pair per condition. Whitespace around each pair is
fine. An empty pair, repeated key or second equals sign makes the selector
invalid. The reader checks the same syntax in installed tables so you can
pass the `axis` string from `--validity` straight to `--axes`.

```bash
fwaste wastedb query --material occ_11 --property bulk_density_baled \
  --basis as_received_wet --axes 'volume_state=baled;grade=OCC-11'
fwaste wastedb query --material occ_11 --property bulk_density_baled \
  --basis as_received_wet --axes 'volume_state=baled;role=prior'
```

Use `--require-sidecar` when an attachment is indispensable. For the
loose municipal waste prior, the lookup gives an estimate of 133.5 kg/m³,
bounds of 89.0 to 178.0 kg/m³ and the source literal `225 lb/cy`.

```bash
fwaste wastedb query --material msw_mixed --property bulk_density_loose \
  --basis as_received_wet --axes 'volume_state=loose' --require-sidecar us_source_literal |
  jq '.result | {bundle_digest, claim, basis, representation, uncertainty, evidence, knowledge, sidecar_entries}'
```

The three attachment kinds are `us_source_literal`, `categorical` and
`market_index_link`. A missing required attachment returns `FWASTE-REF-513`.
An index link identifies a series and has no numerical estimate.

The estimate is in `representation.value` and its bounds are in
`uncertainty.lo` and `uncertainty.hi`. Each quantity carries its unit,
basis and two decimal strings for the amount and the smallest step written
in the source. For example, `89.0` has a quantum of `0.1`. The reader checks
the dimensions, range and order of all three quantities. It refuses a
value that would lose precision. The evidence identifies the source claim
by digest. A request for `--require-validated` returns `FWASTE-REF-201`
because W0 supplies estimates.

The bundle check verifies each stated bound before it lists any claims.
For an estimate of `0.100`, a lower bound of `1.00e-1` is equal and valid.
A lower bound of `0.100000000000000001` is too high, even though both
numbers round to the same binary float. This returns `FWASTE-REF-204`
and identifies the claim and field. An `unstated` endpoint still leaves
the other bound in force.

A regulatory convention cannot supply a physical measurement. For that
request, the lookup keeps `FWASTE-REF-200` and its registered purpose
command. That command belongs to M1. The separate `--validity` action
in this build lets you inspect the claim and its conditions without
returning a measurement.

### Check a paper removal calculation

With the packaged 2018 US composition, the example sends 10,000 kg through a
materials recovery facility. Of 2,310 kg of paper, the facility recovers 60%.
The remaining 8,614 kg includes 924 kg of paper and all 290 kg of Other.

```bash
fwaste wastedb query --closure |
  jq '.result | {bundle_digest, removal: .mrf_paper_removal_oracle}'
```

Each component names its fraction, wet-basis moisture and dry-basis methane
potential claims. Its input and residual weights are exact kilograms. The
calculation uses the same claims for both mixtures and weights the methane
potential by **dry** mass. The estimate falls from 105.2305 to 90.3190 m³ of
CH₄ per Mg of dry material at 273.15 K and 101.325 kPa.

To reproduce those estimates, divide methane potential in liters by dry
mass in kilograms. One liter per kilogram equals one cubic meter per
megagram. The two balances in the report preserve the exact ratios.

| Report field | Dry mass (kg) | Methane potential (L) | Exact yield (m³ CH₄/Mg dry) |
|---|---:|---:|---:|
| `upstream_dry_balance` | 7,502.1 | 789,450 | 2,631,500 / 25,007 |
| `residual_dry_balance` | 6,254.7 | 564,918 | 1,883,060 / 20,849 |

Each balance gives `dry_mass_kg`, `methane_potential_l` and `bmp_m3_per_mg`
as numerator and denominator strings (`num` and `den`). Use those ratios
for further calculations. The two display values round to four decimal
places, with ties going to the even last digit (`bmp_rounding`).

The 2018 group must contain each of the nine materials once, including
2.9% Other. Moving the weight of a missing material to another row can
preserve the total while changing the gas estimate. The compiler rejects
that substitution.

Each W0 composition member must give a share of the same wet mass as
generated, in kg/kg. The bundle check requires the 2018 US composition
with `year=2018` and `region=US` in either order. A row limited to one
state or season cannot stand for the national year. The check also
rejects a group made from the moisture estimates for food, wood and
Other. They add to 100%, but each has a different denominator.

The recovery calculation checks the conditions on moisture and methane
potential too. A paper estimate marked `state=CA` can answer a lookup
for California. Using it for the whole US mixture would change the gas
estimate, so `--closure` returns `FWASTE-REF-204` and names the condition.
These inputs may specify `year=2018` or `region=US` or both.

The calculation checks the entire uncertainty interval
for each fraction and wet-basis moisture value against the range from zero
to one. A mixture with zero dry mass has no yield per dry Mg.

The W0 reader expects the `wastedb-ext-v1` sidecar and `fwaste-wastedb-v1`
evaluator. It checks three kinds of entries.

| Entry | What the reader checks |
|---|---|
| Grade | The grade identifier matches the TSV row. Paper names its sorting class and ferrous scrap names its magnetic class. |
| US source literal | A positive density in lb/cy accompanies a kg/m³ row. The exact conversion must satisfy each stated bound, even if the other is `unstated`. An optional note is included in the bundle digest. |
| Market link | The publisher, series and licence tier agree with the TSV row. The unit names an index year and positive base, such as `index_1982_100`. |

For example, the loose waste card has an upper bound of 178 kg/m³.
Attaching the truck's 600 lb/cy source (about 356 kg/m³) fails the bundle
check with `FWASTE-REF-513` even if the lower bound is missing. With a
consistent source, a missing bound still prevents point use (`FWASTE-REF-202`).

Run `fwaste wastedb sidecar-share` to see the 25 entries and one closure
group counted against 97 claims. The pack and installed checks also test
the 40% limit on fields. They count every scalar in the sidecar, including
notes and repeated member IDs. For the tables they count only the four
fields needed to select each claim (material, property, basis and axes).
The result is at most 122/388 (about 31.44%).
Adding descriptive columns to the tables cannot lower this bound.

Run `fwaste wastedb links` to inspect the seven index links. A quote belongs
in a separate claim. Extra price fields and currency units fail the W0 check.

In the paper and ferrous tables, a grade names the same material across its
properties. For example, `srpn_56` joins the density, moisture and 0.020
prohibitives limit for SRPN-56. Correcting the material ID on that last row
changed the bundle digest. If your pinned release differs, keep the pins
and obtain the corresponding release before continuing.

If the command refuses a claim, check its basis, units, conditions and
uncertainty bounds against the reference above. Two equally applicable
claims need disambiguation. Changing their names cannot select one.
`fwaste wastedb upstream-diff` checks the local pack format only. Its
`upstream_compared` field is false.

With Python 3.11 or later at the repository root, [the pack check](tests/e2e/bd-050/run.sh)
and [the mass balance check](tests/e2e/gate-mat-03/bd-055.sh) each run the shared
Rust tests and print their own JSON records. Pipe either successful run into
`python3 -I -B tests/e2e/bd-050/test_trace.py` to challenge the saved results
with changes to the evidence and its digest.

To check an installed `fwaste` against this checkout, run the following in
Bash from the repository root. The check runs all seven material commands
in Sim. It selects each of the 97 claims from the public tables and compares
the evidence, conditions, attachments and decimal precision of every result.
It follows both recovery commands for an ambiguous bale and a solid density
requested as bulk. It also checks that a request for validated evidence
returns no estimate. A wrong bundle pin and a wrong sidecar pin must each
offer a safe comparison with the packaged reference.

First save a proposal for all 114 steps. Generating it reads the executable
and the public tables without running the program. Review the proposed path,
SHA-256 and commands before running the check. Keep the reviewed proposal
separate from the output you will check. It includes the absolute path to
the executable, so keep it private.

```bash
set -euo pipefail
umask 077
mkdir -p data
out=$(mktemp -d "$PWD/data/w0.XXXXXXXX")
mkdir "$out/capture"
run="w0-${out##*.}"
exe=$(command -v fwaste)
timeout -k 10 60 python3 -I -B tests/e2e/bd-050/installed.py \
  --binary "$exe" --registration > "$out/proposal.json"
jq '{argv, steps: [.steps[].command]}' "$out/proposal.json"
pin=$(jq -er '.argv[-1]' "$out/proposal.json")
```

After review, continue in the same shell.

```bash
FWASTE_E2E_CAPTURE="$out/capture" FWASTE_E2E_RUN_ID="$run" \
  timeout -k 10 300 python3 -I -B tests/e2e/bd-050/installed.py \
  --binary "$exe" --binary-sha256 "$pin" | tee -a "$out/steps.jsonl"
timeout -k 10 120 python3 -I -B tests/e2e/bd-050/test_installed.py \
  "$out/capture" "$run" --registration "$out/proposal.json" \
  --binary "$exe" < "$out/steps.jsonl"
```

Replay hashes the copy you supply without executing it. That copy may
live elsewhere. The recorded commands must still use the proposed path,
even if someone changed the log and every capture header together. Replay
checks the original responses and challenges 53 altered copies in memory.
For older runs, omit both replay options to check the responses without
verifying the executable. A proposal alone cannot prove which process ran
or serve as a signed gate record.

### Export the reviewed W0 sources

The five local W0 tables have 13 columns. FrankenSim's material compiler
reads a manifest and a separate properties file for each material.
Preview the export, choose a new directory and verify the files against
the same installation. The preview writes nothing. Use Unicode NFC for
`--out` and `--against`. The report must preserve the path exactly.
Changing its spelling could select a different directory.

```bash
set -euo pipefail
umask 077
work=$(mktemp -d)
src="$work/waste-v1"
fwaste wastedb pack --plan --out "$src" |
  jq '.result | {numeric_claims, market_links, withheld, extension_digest}'
fwaste wastedb pack --out "$src" |
  jq '.result | {written_root, bundle_digest, extension_digest}'
fwaste wastedb upstream-diff --against "$src" |
  jq '.result | {scope, clean, upstream_compared}'
```

The packaged release emits 37 EPA estimates across 11 materials. Open
`msw_paper/manifest.tsv` and `msw_paper/properties.tsv` inside the export.
Each estimate and its two bounds have distinct tabulated values. The W0
range can be asymmetric. It supplies no statistical confidence level, so
the compiler's uncertainty field stays `unstated`. Methane potential in
m³ CH₄ per dry Mg has the same numeric value in L/kg. The gas axes require
273.15 K and 101,325 Pa.

Keep `wastedb-ext.json` with the sources. It binds the file digests, original
decimal strings, units, basis, US literals and composition to the selected
bundle. Look up a row by its full claim digest. The seven BLS links stay
opaque in the companion. No scalar represents a price.

The compiler requires an explicit redistribution statement. The export
withholds 34 specification rows and 19 rows whose source terms need review
(IPCC and the mixed NIST/CRC citation). The report lists each withheld ID.
An edited row or note loses the packaged reference's permission. If one
fraction loses it, the entire composition stays out of the export.

An external `xtask matdb-pack` can write its inputs back with
`--source-inputs`. Put the returned files in a separate directory, one
`<material_id>.json` per material, such as `msw_paper.json`. Keep binary
outputs elsewhere. To check all returned inputs alongside the source tree,
run the following command after collecting the files in `$work/returned`.

```bash
fwaste wastedb upstream-diff --against "$src" --source-inputs "$work/returned" |
  jq '.result | {clean, matched_source_inputs, compiler_execution_verified, upstream_compared}'
```

The comparison checks each manifest and properties file byte for byte.
Missing, extra or changed inputs fail the check. Anyone with the source
files can reconstruct those JSON packets. Qualifying a compiler build and
comparing binary packs still require the pinned verification runner (BD-051).

If the destination exists, leave it intact and preview a new `--out`
directory. If a comparison fails, check the **active** bundle digest and
make sure the source tree and returned packets came from the same export.
When the input bundle or a pin fails its own check, the suggested command
opens the packaged reference for comparison.

### Exercise a local material compiler

For a development check, use Python 3.11 or later and a trusted external
`xtask` that supports `matdb-pack --source-inputs`. Set `MATDB_XTASK` to its
absolute path and `MATDB_XTASK_SHA256` to the expected lowercase SHA-256
from the build you chose. The script executes that binary. Run it from the
repository root with the matching `fwaste` on your path.

```bash
set -euo pipefail
work=$(mktemp -d)
programs=(--binary "$(command -v fwaste)" --compiler "$MATDB_XTASK"
          --compiler-sha256 "$MATDB_XTASK_SHA256")
timeout -k 10 3000 python3 -I -B tests/e2e/bd-050/matdb.py \
  "${programs[@]}" --out "$work/check" |
  tee "$work/steps.jsonl"
timeout -k 10 120 python3 -I -B tests/e2e/bd-050/test_matdb.py "$work/check" \
  --steps "$work/steps.jsonl" "${programs[@]}"
jq '{scope, bundle_digest, compiler_sha256, materials: (.packs | length)}' "$work/check/summary.json"
```

The script exports and compiles each of the 11 materials twice, compares
the returned inputs, checks that both sets of binaries match byte for byte,
and verifies that swapping two input packets triggers a refusal. It keeps
the raw logs in `$work/check/logs`. The second command checks all compiler
decisions against the W0 inputs and tests altered copies in memory.

In the refusal check, the food packet takes the place of the paper packet.
Both commands require `FWASTE-REF-205` to identify the paper mismatch and
the directory used in that run. The recovery command must check the active
bundle at the original observation time. Older recordings that suggest
`--reference` here fail this check. Keep the recording and repeat the run
with the current reader in a fresh directory.

Both commands [read the scalar records](tests/e2e/bd-050/compiled.py)
from each v3 pack. They compare the 111 values, 333 conditions and 777
unit conversions per build with the public data. For example, changing
the paper methane yield in both packs and updating the summary digest
still fails the check. Each source number and unit, such as `273.15 K`,
must have the same nonzero ID wherever it appears in the 11 packs.
Different literals must have different IDs, even when every occurrence
of one ID changes together. The reader accepts only the W0 subset of
this format. By default it checks the references between records and
reports that it did not recompute the content IDs.

`--steps` checks the recorded command order, arguments, exit codes,
response digests and recovery actions. With the same three program options,
the replay also checks both resolved paths against the log, hashes both
files against the summary and checks the compiler against your expected
SHA-256. It never runs either program. Choose these inputs independently
of the run you are checking. Matching files cannot prove which process ran.

If the files have moved or are unavailable, omit `"${programs[@]}"` from the
replay command. That checks the outputs using the paths in the log and
reports that program identities are unchecked.

If that executable also supports `matdb-catalog`, add **`--catalog` to both
Python commands** and use a fresh work directory. The first command gives
the catalog its own seed directory under `$work/check/catalog`. It checks
all 37 estimates and both bounds against the original W0 rows in coherent
SI units. Each catalog claim and observation ID must agree with the
compiled pack. For example, the paper methane yield of **180 L/kg** must come
back as **0.18 m³/kg** at 273.15 K and 101325 Pa on a dry mass basis.
It also checks 259 refusals by omitting, changing or adding a coordinate.
With `--catalog`, the replay requires all 327 steps when checking the log.
Without it the original 29-step run is sufficient.

To [recompute the v3 content IDs](tests/e2e/bd-050/content_ids.py), set
`B3SUM` to the absolute path of a trusted `b3sum` with `--derive-key`,
`--no-names` and `--num-threads`. The replay runs that program on the
record bytes. Use the same work directory and add `--catalog` for a
catalog run.

```bash
timeout -k 10 900 python3 -I -B tests/e2e/bd-050/test_matdb.py "$work/check" \
  --steps "$work/steps.jsonl" "${programs[@]}" --b3sum "$B3SUM"
```

For each build the replay checks 11 packs, 37 observations, 111 claims
and 87 distinct number and unit pairs. It checks which source each of
the 950 decisions cites. A paper estimate that cites the row for its
upper bound fails even if the decision ID matches that citation.
These checks cannot authenticate the compiler or the origin of a log.

The local catalog reports `reuse-basis` as `not-listed`. These checks show
what the chosen executable did with the exported inputs. They confer no
reuse rights. Upstream qualification remains open.

### Follow a claim refusal

To preview any claim read, add `--plan`. The CLI checks the requested operation
at the selected cut, including the evidence and fusion rules. A successful
preview returns `.result.plan.pin` for the bytes it read. The command in
`.next_actions[0].argv` carries that pin and the file path even when the store
came from `FWASTE_CLAIM_STORE`. A pin keeps the two reads on the same bytes.
Review the source separately before relying on its claims.

Keep the store and any mandate private. The response can contain paths to both. For example,
when two methods disagree, inspect the set and both methods before using a single value.

```bash
fwaste claim fuse --store "$store" --set "$set_id" --rule intersect --point
```

The response to a point request includes the set. The next command keeps the same set,
rule and observation cut, with a SHA-256 pin on the store. It leaves out `--point`.
An empty intersection stays visible. If the methods cannot be intersected, FWASTE-REF-213
offers their union. A request for independence that fails takes you to the comparison
with shared evidence visible.

Run a returned command as an argument array. The CLI checks the referenced mandate again.
A change to the store bytes blocks the retry with FWASTE-REF-530. Review the new evidence
before starting a fresh query. Duplicate JSON keys, duplicate claim IDs and duplicate set
IDs are invalid. The observation cut applies to dated claims. A set has no independent
publication clock in this store format.

```bash
fwaste claim why "$claim_id" --store "$store" --check-fields
fwaste claim show "$claim_id" --store "$store" --read-absence censored
```

The first command lists missing evidence and basis fields without exposing the draft's
value. The second checks an absent row. Only a documented A3 absence can support censoring
on generation. Its applicability claim must resolve for the same site, world and period at
the original cut. This check cannot independently verify the threshold or bound capacity.
No absence can be read as zero. FWASTE-REF-217 points back to the search and evidence.

### Register and check a sample forecast

In a forecast record with `"rule":{"kind":"crps"}`, give the draws as decimal strings in their
original order. For example, the following is the value of `dist`.

```json
{"kind":"sample","values":["90.00","110"]}
```

Use an authorized mandate and a private run directory. Keep the complete record and mandate
outside version control. The plan checks the input without writing the draws.

```bash
fwaste --principal "$principal" --mandate "$mandate" --plan forecast register \
  --run "$run" --record "$record" |
  jq '{plan_digest, distribution: .result.record.dist, next_actions}'
```

Review the count and digest, then run the commit command in `next_actions`. The digest binds the
draw order and precision. Repeating the same commit returns the original receipt. To reuse an
existing sample in the same run, supply the returned `kind`, `digest` and `n` in place of the
inline distribution. A landfill forecast requires at least two different outcomes. The values
`"5"` and `"5.00"` describe just one.

A score preview reads the stored draws. Recording the resolution requires authority for
`forecast.score`. Shadow and Replay refuse that write before opening the input files.
For an observation of 100, the two draws above give a score of 5.

Keep the receipt bundle private. It includes the actual draws for committed forecasts.
Cleanup follows those references, and replay and offline verification check the bytes and
count. A missing or altered sample fails verification (FWASTE-REF-530). An authorized expiry
retains the commitment and prevents scoring from those draws (FWASTE-REF-511).

If the reply goes missing, repeat the original authorized commit with the same
occurrence and reviewed plan. For both registrations and resolutions the CLI checks
the journal first. A matching commit returns its original sequence, root and receipt
without taking the active writer’s lease. If the occurrence has a different intent,
FWASTE-REF-532 calls for reconciliation. The refusal withholds the stored digest.
A new occurrence represents a new effect, so check the original before issuing one.

Recovering an acknowledgement does not restore expired data. An unexpired
payload or sample must still match its stored digest. The caller’s copy cannot
silently replace a damaged object.

### Compare forecasts across releases

Use the same observation cut when checking a monitor against the leaderboard.
For example, to look at a final release for one model in a private run:

```bash
cut=2027-05-06T00:00:02Z
fwaste forecast leaderboard --run "$run" --model "$model" --as-known-at "$cut" |
  jq '.result.rows[] | select(.vintage == "final") | .comparison.observations[] |
      {subject, horizon_start, horizon_end, paired_loss, excess, excluded}'
fwaste forecast monitor "$run" --monitor "$monitor" --as-known-at "$cut" |
  jq '.result | {status, comparisons}'
```

The monitor file selects the model, its declared baseline and the final vintage.
The leaderboard includes a revision once either side of a matching target has
received it. If February has a final value but March and April do not, all three
months remain visible. Only eligible pairs contribute to the mean difference.
An explicit `--vintage final` also lets you inspect the waiting list before the
first final release arrives.

For each pair, `paired_loss` shows the common outcome, its publication time in
Unix seconds and the two losses used in the subtraction. With a single median
of 110, an observation of 100 and a baseline of 100, the losses are 10 and 0.
The excess is +10, so the model did worse. An ambiguous baseline or a different
observation leaves both `paired_loss` and `excess` empty and supplies `excluded`.

To follow an outstanding forecast, use its registration key from the row:

```bash
fwaste forecast show "$run" --forecast "$key" --as-known-at "$cut" |
  jq '.result.forecasts[] | {target, resolutions, may_back}'
```

The target is the release declared at registration. A correction cannot satisfy
a missing first release. The publication day runs through 23:59:59 UTC. A release
published at that second and retrieved after midnight was published on time.
The target reports publication, retrieval and ledger admission separately once
the observation is visible. An explicit unresolved entry retains its reason.
Bare triage with `FWASTE_TRIAGE_LEDGER` and `--as-of` uses the same target and
counts outstanding forecasts past their publication day. At the ledger head
`deadline_passed` is null because a simulation can hold future releases.
A local sequence witness alone cannot support a public prospective claim.

To run the synthetic comparison and lost-reply exercises from the repository root, use

```bash
bash tests/e2e/bd-016/run.sh --registration
bash tests/e2e/bd-016/run.sh --registered
bash tests/e2e/bd-202/run.sh --registration
bash tests/e2e/bd-202/run.sh
```

The 19-step registry check compares a forecast of 110 and a baseline of 100
against an observation of 100. The excess loss is 10. A second eligible baseline
of 130 makes the pairing ambiguous even before its score arrives. Using a
different observation for the baseline also withholds the comparison. Reversing
the order of registration must leave these conclusions unchanged.

The 32-step recovery check closes the output pipe before the CLI can deliver
its receipt. After restarting the writer it races two retries with a status read,
then checks the single durable effect. An expired mandate gets the same refusal
for an existing and a missing occurrence, even with an earlier query date.
A later correction changes the available scores. The original dated response and
the earlier claim’s evidence must remain reproducible.

For the closure audit keep both GATE-LEDGER-01 scenarios, `e2e:bd-016` and
`e2e:bd-202`, and each prerequisite’s own evidence. A local run exercises the
commands and offline checks. Only an authorized runner can sign the record.

### Find where two journals first disagree

Run a strict comparison on two ledgers or receipt exports. Add the same
`--as-known-at` cutoff to either command to limit the histories under review.

```bash
fwaste replay diff --a "$left" --b "$right"
fwaste replay diff --a "$left" --b "$right" --common-prefix
```

The strict comparison exits 8 with `FWASTE-REF-531` when verified histories
differ. Follow its printed arguments to inspect that exact difference. They
include `--common-prefix` and a read pin covering both histories. If either
history changes within the cut, review the new comparison.

The second command asks where agreement ends. A successful inspection can
report `match: false`. Compare `common.head` and `common.entries` with each
side’s `first_unmatched`. A null entry means that side ended at the common
root. Sequence numbers distinguish entries committed in the same second.
A damaged input still blocks inspection. Reconcile the source records and
repeat the strict comparison before relying on the disputed entries.

### Replay a calibration at a historical cut

Use a local Sim ledger with read access to both replay and forecast show.
The [monthly example](tests/e2e/gate-data-02/monthly.json) supplies synthetic
observations in the order the operator learned them. Set `run` to an existing
ledger directory. The command opens no writer.

Add `--plan` to the replay below to check the series and the journal at the
requested cut without printing the observations or their aggregate. Run the
argument vector in `next_actions[0].argv` to read the result. It carries
`--calibration-pin` for the exact series bytes and `--ledger-root` for the
prefix. Both reads require the same two permissions. A matching digest
identifies what you supplied. It does not verify source admission.

Historical replay and replay comparisons check the committed journal through its
current head. They verify the payloads and forecast samples needed at the requested
cut. A missing object that first appeared later does not change the earlier answer.
A damaged earlier object blocks it. Recorded retention expiry remains visible.

```bash
series=tests/e2e/gate-data-02/monthly.json
for cut in 2027-04-15T00:00:00Z 2027-06-15T00:00:00Z; do
  fwaste replay "$run" --as-known-at "$cut" --calibrate "$series" |
    jq '.result.calibration | {cut, ledger_head, snapshot_digest, sample_count,
      total, exact_mean, mean_lo, mean_hi}'
done
```

| Information available | January–March total | Monthly mean |
|---|---:|---:|
| April 15 | 3,300 t | 1,100 t |
| June 15 | 4,300 t | 1,433.333333333333 to 1,433.333333333334 t |

The revised January figure was published on April 10 but first obtained on
May 20 at 00:01 UTC. It cannot enter the April result. The later unadmitted
February row cannot replace the accepted value with zero. April belongs to
validation and contributes nothing to either mean.

Each observation states its source, entity, measurand, valid dates, publication
and knowledge dates, vintage, decimal value, unit, basis, source digest and
admission flag. Use one series, increasing vintages per interval, nondecreasing
knowledge times and half-open windows. A row spanning both windows yields
FWASTE-REF-207. Inserting a backdated row into the history yields FWASTE-REF-208.
The JSON input is limited to 8 MiB. Its source and admission flags are supplied
by the caller. The result marks `admission_verified` false.

Read the total and mean bounds with the `source`, `entity`, `measurand` and
`basis` in `result.calibration`. The evidence records how the summary was
derived. Its knowledge state is Estimated, even when the supplied amounts
give an exact mean. The arithmetic cannot establish the accuracy of the
underlying tickets.

Use decimal strings for amounts and give each JSON key once. Both errors
return exit 2 with a repair that omits the input value.

```bash
bash tests/e2e/gate-data-02/bd-018.sh
bash tests/e2e/gate-data-02/bd-018.sh --registration
bash tests/e2e/gate-data-02/bd-018.sh --registered
```

The first command prints all 36 steps. The second prints the registration for
`e2e:bd-018`. The third runs the same checks and emits the six ledger and
fifteen replay steps for GATE-DATA-02. It also requires all fifteen triage
steps on GATE-SURF-01. Those belong to BD-031 and stay out of this record.

Before signing, the runner checks the original responses against the registered
observations. It reconstructs the ticket history at each cut, the stored
forecast witness, the selected revisions and both bounds of the mean.
For the forecast recovery audit, supply the approved M0 fixture record for
BD-018 alongside the BD-016 and BD-202 records and their prerequisites.
The fixture earns no milestone credit. Only the full M1 run can satisfy
the GATE-DATA-02 exit.

### Check a forecast-backed claim after a breach

A bare `claim show` reads the historical record. For a forecast-backed value it shows
`monitor_review.state` as `unchecked`. To use that value as Known internally, review the
linked registration in the same world and run. The grant must allow both `claim.show`
and `forecast.monitor`. Use the ID in the claim store for `$claim` and the corresponding
registration key for `$key`.

To preview just the monitor, add `--plan` to `forecast monitor` below. The
suggested command keeps the selected key, transaction cut, `--monitor-pin`
and `--ledger-root`. Without a cut, it checks the current head. A change to
the file or the selected prefix returns `FWASTE-REF-530`. Review the new
inputs before requesting another plan.

```bash
fwaste forecast monitor "$run" --forecast "$key" --monitor "$monitor" --as-known-at "$cut" |
  jq '.result | {status, first_breach, recalibration_required, comparisons}'
fwaste claim show "$claim" --store "$store" --run "$run" --monitor "$monitor" \
  --as-of "$cut" --require-known
```

The forecast key selects the scoring basis. A different instrument can have the opposite
loss on the same day. Its result cannot cancel a breach on this basis. Read `first_breach`
even when the current status is `within`. The first breach visible at the cut still calls for
recalibration and a new registration. A later good score cannot restore Known status.

After a breach, `--require-known` returns `FWASTE-REF-201`. To inspect a wider estimate,
replace that flag with `--widened "$estimate"`. The store must already contain a record
that supersedes the original, was recorded at or after the breach, and keeps the forecast,
basis, evidence and lineage. The interval under named assumptions must contain the original
point or interval and extend it on at least one side. Missing or inadequate bounds give
`FWASTE-REF-202`. The command writes nothing.

Add `--plan` to review the read before opening the result. The suggested command binds
`--pin` to the store, `--monitor-pin` to the monitor file and `--ledger-root` to the ledger
prefix at that cut. Recheck the files and time if a pin fails. The successful claim read
offers a second command to inspect the exact pairs and loss history.

### Seal and replay a terminal valuation

Run these commands under the sealer account. Keep the store and evaluator input outside
the checkout. The evaluator supplies a joint continuation value for each state and belief
it covers. The sealer checks that airspace, book, fleet, liability tail, other value and
their interaction add exactly to that value. Each amount is a signed string of whole
micro-units under a single valuation convention. The
[working example](tests/e2e/gate-seal-01/marks.py) builds a private input from an actual
draw and runs two fault checks with synthetic amounts.

Use an existing store and the `receipt` returned by `fwaste-sealer draw` as the input's
`block`. Give the evaluator file mode 0600. Choose a new receipt directory outside
the store. Retain the returned `receipt_digest` separately.

```bash
fwaste-sealer seal-marks --store "$store" --input "$private_table" --out "$bundle"
fwaste-verify bundle "$bundle"
fwaste-sealer replay-marks --store "$store" --bundle "$bundle" --receipt "$receipt_digest"
```

Only the block receipt and a digest of the salted private file go in `marks.json`.
The offline verifier checks these public bytes against the manifest. The last command
also checks the saved pin, original draw, private file and all allocations. A mismatch
returns FWASTE-REF-605. The public check can still pass when a pin or store is wrong.
Retrying an identical import gives the same receipt. A different table cannot replace it.

The private [lookup](crates/fwaste-sealer/src/marks/table.rs) returns the joint PV only
for the recorded environment, evaluator, objective, state and belief. Importing a table
does not certify its evaluator, score a policy or authorize a release. To try the local
replay checks, run `python3 -I -B tests/e2e/gate-seal-01/marks.py "$new_private_dir"`
with both binaries on PATH. GATE-SEAL-01 still needs the deployed agent account's
denied-read witness and equivalent timing traces.

### Open a sealed world

`open-world` seals a world's true parcels under a block you have drawn and publishes only
what an agent may see: a scale reading, moisture, a dry-mass sort and degradable carbon,
each with an interval that contains the sealed value. Write the private input as
`fwaste.world_open.v1` with mode 0600
([example](crates/fwaste-sealer/tests/world_observe.rs)) and choose a new public directory
outside the store.

```bash
fwaste-sealer open-world --store "$store" --input "$private_world" --out "$world_bundle"
fwaste-sealer replay-world --store "$store" --bundle "$world_bundle" --receipt "$receipt_digest"
```

The same input gives the same receipt, in any parcel order. A world that is already open,
or whose name already has other sealed truth, is refused. Replay derives the seed again,
checks the sealed truth and repeats every observation. A mismatch returns FWASTE-REF-605.

## Working with the plan and beads

The beads are tracked with [br](https://github.com/Dicklesworthstone/beads_rust) and triaged with bv:

```bash
br ready --json          # unblocked beads
bv --robot-triage        # graph-aware triage (never run bare `bv`; it opens a TUI)
br show <id> --json      # one bead: deliverable, closing evidence, governing decisions, tests, dependencies
```

The graph has 223 task beads, 19 work-package epics and 6 milestone beads, with 888 blocking edges and no
cycles. Each bead quotes the plan text it needs verbatim, so an engineer can work from the bead alone. Closure
requires a `GateRecord` or known-answer run id that `fwaste-verify` checks offline (ADR-VER-05). Eligible bootstrap
tasks can close provisionally on a hash-addressed bundle. All require independent reruns before M0 can close.

The 46 tasks in §57.21 use 796 of the 880 integration hours in §56.1a. All 25 pilot operations
missing on December 18 now have handlers. BD-037–039 and BD-043 still need their qualifying evidence.
BD-200–226 test work across components. Start at [BD-205](planning/beads_gen/desc/BD-205.md) for the clean
M0 demonstration or [BD-226](planning/beads_gen/desc/BD-226.md) for the full service-to-books run.
BD-227–237 cover [F3 replay](planning/beads_gen/desc/BD-233.md),
[Texas review choices](planning/beads_gen/desc/BD-234.md) and
[the value of joint measurements](planning/beads_gen/desc/BD-237.md).
BD-238 and BD-239 test [the first profitable cent](planning/beads_gen/desc/BD-238.md) and
[a paying stop that forces a second dump](planning/beads_gen/desc/BD-239.md).
BD-240–242 cover the [public rebuild](#repeat-both-builds-in-a-second-checkout)
and [private atlas restore](docs/us-waste-twin.md#rehearse-an-evaluator-change-and-roll-back)
separately from milestone admission. The offline verifier checks both retained readers, all 16 study
pins and the two capacity reports before accepting a local recovery transcript.
These are acceptance requirements. A task or test plan alone supplies no evidence of delivery.

### Repeat the installed demonstration

Use the matching checkout and installed `fwaste` and `fwaste-verify` programs in
an isolated Linux environment with only loopback. You need Bash, GNU timeout,
Python 3.11 or later and both `C` and `C.UTF-8` locales. Set `bin` to the installation’s
bin directory and `work` to a new private directory name. Both must be outside the
checkout. Use a nonpersonal description of the machine in `machine`. Run from the
source revision used to build the installation.

```bash
bash tests/e2e/bd-205/run.sh --installed "$bin" --work "$work" \
  --machine-class "$machine" --source-revision "$(git rev-parse HEAD)"
```

The demonstration uses synthetic inputs. It follows the printed commands before
and after import, changes evidence and checks recovery. Each locale gets a fresh
import and a second read with the same application directories. The run records
elapsed times separately. It does not control the operating system cache or
qualify latency. The source revision is a caller declaration. The program hashes
the installed binaries, input files and original replies.

Keep the final summary from stderr. Send `run_id` and `handoff_pin` separately
from the private copy of `handoff.json`, `steps.jsonl` and `captures/`. On another
machine, use the matching scripts and an independently trusted installation.
Set `copy` to the directory holding those three items and run

```bash
bash tests/e2e/bd-205/run.sh --installed "$bin" --replay "$copy" \
  --run-id "$run_id" --handoff-pin "$handoff_pin"
```

Replay checks the original outputs against the expected decisions and invokes
`fwaste-verify steps`. The two gate views compare inventory only. This exercise
has no runner signature, verifies no milestone exit record and leaves MCP
qualification unresolved. It cannot close BD-205.

### Read a facility from the public capture

With the [BD-000](evidence/bootstrap/BD-000/WARC.sha256) EPA rows archive on disk, extract
the RY2023 submission for a GHGRP facility. The archive stays out of git. Pass `--warc PATH`
to read another local copy of the same bytes. The command verifies the SHA-256 before decoding
and never fetches data.

Omit `--out` for stdout only. A new output directory gets two arrays in the Rust
`FacilityYearTotal` format. Run the emitted `mirror_argv` with the original pair,
or pass its checksum explicitly as below.

```bash
id=1005392
dir="data/hh-$id"
receipt=$(python3 -I -B tools/week1_capture/ghgrp.py --facility-id "$id" --out "$dir") &&
pin=$(printf '%s\n' "$receipt" | jq -er .rows_sha256) &&
fwaste-mirror twin-cumulative --site "site:ghgrp-$id" --require-through 2023 \
  --hist "$dir/historic.json" --annual "$dir/annual.json" --rows-sha256 "$pin"
```

The checksum covers the exact historic bytes, one zero byte and the annual bytes.
It catches a lost prefix even when the remaining years have no gaps. Keep the original
receipt. A new checksum computed from edited files cannot establish their origin.
The mirror checks every row for the same reporter, vintage and isolation status.
`--require-through 2023` requires the public release, continuous years since the first
reported year and an annual total in 2023. Without that flag, `w_tons` covers only the
supplied years. Read `coverage.missing_years` and `coverage.last_annual_year` before
using the diagnostic. Conflicting totals stay visible as intervals and contradictions.

The example has 18 historical and 26 annual rows. Twelve annual totals repeat across methods.
The reader preserves both copies and their method labels for the compiler's duplicate checks.
Quantities are metric tons. An empty source marker supplies no tonnage. With no annual evidence
the reader returns `FWASTE-REF-260`. Source rows alone establish neither a site identity match
nor a capacity estimate. Run `python3 -I -B -m unittest discover -s tools/week1_capture` without the archive.

#### Rebuild the native twin inputs from an admitted mirror

With the federal [BD-001 store](#reconcile-a-native-mirror-with-the-public-capture)
available, either adapter can run without the two original WARCs. Pick a new private
page directory or point both commands at the same complete set of 98 responses.
Use a fresh output directory for each pair of arrays.

```bash
store=data/bd001-public/store
pages=data/twin-pages
cut=2026-12-01T05:46:24Z
python3 -I -B tools/week1_capture/ghgrp.py --facility-id 1005392 \
  --from-mirror "$store" --pages "$pages" --as-known-at "$cut" --out data/filing-1005392 |
  jq '{mirror, rows_sha256, mirror_argv}'
python3 -I -B tools/week1_capture/lmop.py \
  --from-mirror "$store" --pages "$pages" --as-known-at "$cut" --out data/identity-arrays |
  jq '{mirror, unique_program_ids, ambiguous, no_program_match, mirror_argv}'
```

Run the returned `mirror_argv` as separate arguments. Pass `--mirror-binary PATH` to use
the same executable for the reads and the calculation. Check that its help lists
`--require-through` and `--rows-sha256` before relying on the cumulative result.
The page reader checks native access again and verifies both digests of each response.
It leaves a partial or changed directory untouched. Use a new path to recover a damaged set.
The original archive digests identify the source release. `mirror.inventory_sha256`
identifies the admitted snapshots and `export_authorized` stays false.

The last HH page arrived at `05:44:05Z` and the workbook at `05:46:21Z`. The full mirror
release became available three seconds later. The restored crosswalk uses the later cut for `--known-from`,
even if copied pages are already on disk. Omit `--out` to inspect a report without
producing the compiler arrays. A new `--pages` directory still receives the response bytes.

### Reopen the EPA page behind a facility

Each entry in `pages` identifies a response by URL, capture time and SHA-256. Feed one entry
to the [offline reader](tools/week1_capture/payload.py) to recover the original HTTP entity.
The example keeps the exact JSON bytes, including the other rows on the page.

```bash
page=$(python3 -I -B tools/week1_capture/ghgrp.py --facility-id 1005392 | jq -ce '.pages[0]')
printf '%s\n' "$page" | python3 -I -B tools/week1_capture/payload.py --out data/hh-page.json
printf '%s\n' "$page" | python3 -I -B tools/week1_capture/payload.py --compare data/hh-page.json
bash tests/e2e/bd-001/payload.sh
```

`--out` requires a new file. To check a mirror read, give `--compare` the file written by
`fwaste-mirror read --out` for that same response. With neither option the reader prints only
metadata. `expected_cas_digest` is the address the mirror would assign. It proves no admission.

The reader checks the full archive and its CDX index against BD-000 before decoding selected
records. It defaults to `epa.ghgrp_hh_tt-rows`. Use `--archive` with another T1 archive name
without the `.warc.gz` suffix. It refuses all three T3 families before opening their files.

If an address appears more than once, include `record_id` in the page reference. Copy the
full WARC record ID from the last CDX column, including the angle brackets. The reader checks
that the ID belongs to the URL, then verifies the capture time and body digest. A unique URL
still works without an ID. This example selects the archived EPA count response.

```bash
printf '%s\n' '{"url":"https://data.epa.gov/efservice/hh_landfill_info/COUNT/JSON",
  "record_id":"<urn:uuid:9503C2E0-A76B-4DCF-BF86-5123CA33DD88>",
  "captured_at":"2026-12-01T05:29:39Z",
  "sha256":"4bc80120391bd21dba45e684c33888a1ebf3f585b822b1d1bc6ec768f77cd6a5"}' |
  python3 -I -B tools/week1_capture/payload.py --archive epa.ghgrp_hh_tt-counts
```

### Stage the public capture for the mirror

With the nine public archives and indexes on disk, [stage.py](tools/week1_capture/stage.py)
puts the exact HTTP entities under the addresses used by `fwaste-mirror`. Choose a new
directory with about 3 GiB free. The parent directory must exist.

```bash
store="${BIG_SCRATCH:-data/week1}/fwaste-week1-t1"
python3 -I -B tools/week1_capture/stage.py "$store"
inventory=$(python3 -I -B tools/week1_capture/stage.py "$store" --check) && printf '%s\n' "$inventory"
python3 -I -B tools/week1_capture/ghgrp.py --facility-id 1005392 |
  jq -ce '.pages[0]' | python3 -I -B tools/week1_capture/payload.py --compare-stage "$store"
```

The December capture has 303 public responses, including two redirects. The stage preserves
them as transport evidence. Only a successful response can satisfy a page citation.
For a small trial, add `--archive epa.ghgrp_hh_tt-counts` to both staging commands in a
separate directory. An existing stage is always read-only. A missing, altered, linked or
extra object fails the check. The summary omits URLs, headers and payloads.

Staging fills only the content-addressed store. After verification, `fwaste-mirror import-warc`
can reuse those objects in the same directory. Snapshot admission still needs the release
rights, parser version and valid and known times. Once the native mirror opens the directory,
use its commands for reads so its fetch status and retention rules apply. Keep the verified
inventory before opening the store. The offline stage checker refuses a native database.

### Reconcile a native mirror with the public capture

Use a mirror built from this checkout. Check the installed binary before
opening any archives. Save its help response in a fresh private directory.

```bash
probe=$(mktemp -d)
fwaste-mirror help > "$probe/help.json" &&
  fwaste-verify envelope "$probe/help.json"
```

The verifier should report `mirror.help`. Older mirrors can emit a verb
with a space, a date without a time and an untyped result. Keep the originals
and repeat the run with the updated binary. Editing a response invalidates
its digest. New reports use `result.kind = "report"` and a UTC `as_of`.
For a date this is midnight UTC. On a read, `as_of` describes the snapshot's
valid date. Use `result.as_known_at` to check the retrieval cut.

Run the [BD-001 replay](tests/e2e/bd-001/admission.py) offline from the repository
root with `fwaste-mirror` on `PATH` or pass `--binary PATH`. Choose a new private
directory with at least 4 GiB free. The replay creates its own stage. For a small
trial, add `--counts-only` to both Python commands and use a separate directory.

For the full replay, use an optimized ingest build. The ECHO archive alone
contains about 1.46 GB of response bodies. An unoptimized build can exceed
the 900-second limit on either import. On an Apple Silicon host with a matching
remote worker, the following builds the mirror with the same locked dependencies
and optimizes just the ingest crate. Set `PATH` for the commands below.

```bash
export RCH_REQUIRE_REMOTE=1
cargo build -j 1 --locked --target aarch64-apple-darwin \
  --manifest-path ingest/Cargo.toml -p fwaste-mirror --bin fwaste-mirror \
  --config profile.dev.package.fwaste-ingest.opt-level=2 &&
  export PATH="$PWD/target/aarch64-apple-darwin/debug:$PATH"
```

```bash
set -o pipefail
work=data/bd001-public
python3 -I -B tests/e2e/bd-001/admission.py "$work" &&
  fwaste-mirror snapshots --store "$work/store" --as-known-at 2026-12-01T05:48:39Z |
  python3 -I -B tools/week1_capture/admission.py
```

The replay imports each T1 archive twice in capture order. It checks the committed
digest and every snapshot field against the pinned WARC and CDX files, tests reads
one second early, and restores the 21 GHGRP count responses into a separate store.
It also checks that truncation, an omitted response and a changed pin publish no
snapshots. The full run reopens Grand Prairie's original capacity filing at row 447.
It compares a [mirror-only site index](#rebuild-the-federal-index-from-a-restored-mirror)
with the archive version byte for byte. It then reuses those pages to check
two disposal histories against the original filings. The lookup must still
refuse a cut one second before admission. Keep the step log, store, pages
and `receipt.json` local.

These snapshots describe HTTP observations. The valid date is the day observed.
Each archive becomes visible at its last captured response. The BD-000 report
identifies the source's tier. It supplies no licence grant for a particular release,
so the replay requires catalog export to fail. The three restricted archives remain
outside this store. Use the release-specific workflow below for business dates and
rights.

To check just the archive import and restore, use a new private directory and
set `FWASTE_WEEK1_SOURCE` to the absolute directory containing `data/week1`.
The checkout still supplies the anchored inventory and both digests.

```bash
mkdir -p data
FWASTE_WEEK1_SOURCE="$source_repo" FWASTE_MIRROR="$mirror_binary" \
  python3 -I -B tests/e2e/bd-001/admission.py data/import-check --transport-only
```

This prints one receipt for nine public archives. The December release has
303 observations and 2,840,820,577 body bytes. Two fetches failed and stay
in the history. The store is under `data/import-check/import/store`.
The private `steps.jsonl` alongside `import/` covers both imports of each
archive, reads before and at admission, backup and restore, three damaged
inputs and the prohibited catalog export. This mode stops before the filing
and site-index checks. It cannot be combined with a smaller trial.

To resolve a filing in the full store, pass `--page PATH` to the second Python
command. Use the [page reference](tools/week1_capture/payload.py) JSON with
`url`, `captured_at` and `sha256`, plus `record_id` for a repeated URL. The verifier
returns `citation.source`, `citation.snapshot_id` and `citation.known_from` for
`fwaste-mirror read` only after matching the whole inventory. This checks metadata.
Compare the actual bytes with `payload.py --compare` as shown below.

For the small offline recovery drill, run
`FWASTE_BD200_WORK=data/bd200-drill bash tests/e2e/bd-200/run.sh` with a new
directory. Set `FWASTE_MIRROR` to select an executable. The drill plants a 503
and a renamed column in a restored copy, checks the export lease at expiry and
recovers the original count from the last complete backup. The faults and lease
are test inputs. The count and its citation come from the retained WARC.

The standard `tests/e2e/bd-001/run.sh` also runs the full local replay after
the Rust tests when `FWASTE_BD001_WORK` names a new directory. The separate
`tests/e2e/bd-002/run.sh` checks the bootstrap manifest and a synthetic revision
test. It provides no evidence of a weekly collection.

### Restore two observations of the same URL

Use a pinned counts directory from the [later capture](#capture-a-later-release-and-reopen-both-dates).
Set `counts_dir` to the directory, `counts_pin` to the saved SHA-256 of its
`observation.json` and `FWASTE_MIRROR` to the absolute path of the installed
mirror. Choose a fresh work directory under the private data root.

```bash
umask 077
export FWASTE_BD200_WORK=data/two-counts
bash tests/e2e/bd-200/run.sh --observation "$counts_dir" "$counts_pin"
```

The drill interrupts the later import before the last response. The original
21 counts must still be readable. After the retry and restore, the mirror must
return all 42. The drill reads every body and checks the URL, record ID and
capture time. Two filings can have identical bytes. Using the later read
receipt with the earlier citation must return FWASTE-REF-531.

To check the later citation yourself, use the same working directory and
relative file names as the original read. The receipt records its output path.

```bash
work=$FWASTE_BD200_WORK
cut=$(jq -er .result.as_known_at "$work/series-2.read")
page=$(jq -er .result.written_to "$work/series-2.read")
"$FWASTE_MIRROR" snapshots --store "$work/both-restored" --as-known-at "$cut" |
  python3 -I -B tools/week1_capture/admission.py --series counts \
    --observation "$counts_dir" "$counts_pin" --page "$work/series-2.page" \
    --read-receipt "$work/series-2.read" --compare "$page"
```

The same reader accepts `--series ghgrp`, `lmop` or `echo`. Supply the full
history using one `--observation DIR SHA256` per later release, oldest first.
Keep the read envelopes, headers and all restored stores private.

### Verify the December outage drill

For this fixed replay use the December 1 count WARC and CDX in their original
BD-000 paths. Put the December 20 `observation.json`, count WARC and CDX in
`data/refresh/counts-20261220/` under the same retained source root. The
expected manifest digest starts with `76e5213d00bd`. The runner checks the
full digest of each file. It uses its own reviewed `bin/fwaste-mirror`.

```bash
bash tests/e2e/bd-200/run.sh --registration
python3 -I -B tests/e2e/bd-200/check_answers.py "$FWASTE_WEEK1_SOURCE/data/refresh/counts-20261220"
fwaste-gaterun e2e bd-200 --repo "$FWASTE_WEEK1_SOURCE" --plan
```

Set `FWASTE_WEEK1_SOURCE` to the absolute retained root for the Python check.
For the runner select that repository with `--repo`. The offline reader
checks ten response digests, including both cuts, both citations and five
refusals. The 93 internal steps stay private. Checking the answers or
running the drill locally grants no export rights. Closure still requires
the approved GATE-DATA-05 scenario record and all eight prerequisites in
§57.21, including a separate weekly mirror run.

### Capture a later release and reopen both dates

The [BD-002 operator replay](tests/e2e/bd-002/refresh.py) uses a new private
directory for each capture and each store. The only network option is
`--fetch NEW_DIR`. Run from the repository root with GNU Wget and
`fwaste-mirror` on `PATH`, or pass `--binary PATH` for the mirror. The
original BD-000 archives and CDX indexes must be available locally.

For a small online check, fetch the 18 Envirofacts table counts and three filtered
counts. Keep the capture, pin and log together in private storage.

```bash
set -euo pipefail
umask 077
run=$(mktemp -d data/refresh.XXXXXXXX)
python3 -I -B tests/e2e/bd-002/refresh.py counts "$run/live" --fetch "$run/input" |
  tee "$run/steps.jsonl"
pin=$(jq -er '.observations[-1].capture_sha256' "$run/live/receipt.json")
python3 -I -B tests/e2e/bd-002/refresh.py counts "$run/offline" --observation "$run/input" "$pin"
```

The second invocation works offline. To add another observation, pass the old
`--observation DIR SHA256` pairs in time order and one new `--fetch NEW_DIR`.
Use a fresh work path each time. Each run builds a separate store from the
original baseline plus those observations. It refuses overlapping or reversed
dates. The single-source command can be called by a weekly job. It installs no
schedule. Retain each successful receipt and both the WARC and CDX files.

| Scope | Inputs and checks |
|---|---|
| `counts` | Counts only. This cannot establish row coverage. |
| `ghgrp` | HH, TT and facility dimension. Derive the exact page list from this capture. Check lengths, overlapping pages, explicit empty pages and three independent RY2023 counts. |
| `lmop` | Four landing pages, seven workbooks and the historical ZIP. Check the download containers before admission. |
| `echo` | Landing page and six bulk ZIP files. Allow several GiB for the two dates and the store. |
| `swis-isolated` | CalRecycle SWIS public facility registry, T3. Use separate local storage. Check five UTF-16LE exports against the original schemas and compare disposal activities by SWIS number and activity. |

The federal stage refuses SWIS. The SWIS run verifies private archive copies
before native import and checks the returned digests and every snapshot field.
The receipt reports aggregate differences, including changes in remaining
capacity, measurement date, maximum permit capacity, units and activity status.
A change is a reason to inspect the source. It does not establish permit approval.

Each later observation becomes available at `known_from`, the UTC second the
completed downloads were hashed. A download can cross midnight. Each response
keeps its own `retrieval_time` and its UTC retrieval day in `valid_from`. The
BD-002 replay adds `--retrieval-days` to `fwaste-mirror import-warc` when the
days differ. In that mode `--valid-from` must match the first day. A response
that predates its predecessor or arrives after the cut stops admission. Ordinary
imports still use one declared effective date.

The replay imports each archive twice, checks the prior view one second before
each new cutoff, and reads both versions after the last import.
Compare the `prefix_digest` values in `receipt.json` across
runs. `body_changes` measures HTTP payload differences by URL. A changed ZIP may
contain unchanged records. No replay authorizes export or changes the pinned
federal site index.

To check a later observation without importing it or making a network request,
use the SHA-256 saved at capture. Use separate directories for federal and state
records. A successful download must also pass the WARC and source checks. A
short HTTP chunk returns `FWASTE-REF-256` even when Wget exited successfully.

```bash
python3 -I -B tools/week1_capture/refresh.py echo "$echo_dir" --check-pin "$echo_pin"
python3 -I -B tools/week1_capture/swis_refresh.py swis-isolated "$swis_dir" --check-pin "$swis_pin"
```

For a clean checkout, `FWASTE_WEEK1_SOURCE` may point to the absolute root of
the retained federal inputs. Set `FWASTE_SWIS_SOURCE` separately for the isolated
SWIS replay. Each root must preserve the relative WARC and CDX paths listed in
`evidence/bootstrap/BD-000/WARC.sha256`. The isolated replay compares the
five export headers and activity changes with the original observation.

### Check the California activity export

The `swis-isolated` replay reads each activity file back by snapshot ID at its
original cut. It checks the payload and store digests, then runs the installed
`fwaste-mirror twin-parse-ca` and compares every disposal activity with a
separate Python reader. Keep the entire work directory private, including
`activity.bin` under each numbered observation.

Look under `observations[].native` in `receipt.json` for the number of
activities, the counts with a remaining volume in cubic yards and a measurement
date, and the count of excluded closure years. A rate or a mass cannot fill a
volume field. The comparison keeps zero distinct from a missing amount and
excludes extrapolated years beyond 2200 from calendar dates.

An export can join ZIP Code and Reporting Agency Legal Name with a period.
The adapter splits only that boundary and marks the repair. A misplaced
separator, duplicate heading or inconsistent width returns `FWASTE-REF-254`.
Keep the original and check the export before retrying. To exercise all nine
dialect rules and the SWIS repair and recovery on synthetic data, run
`bash tests/e2e/gate-data-03/bd-005.sh`.

On failure, keep the download directory and private Wget logs for inspection.
Use a new directory for the next attempt. An incomplete download cannot stand
in for zero facilities. Treat a store without a completed receipt as unfinished.

### Inspect a failed GHGRP page

The [BD-004 diagnostic replay](tests/e2e/bd-004/failure.py) takes the retained
WARC and CDX hashes and one record ID from the last CDX column, including the
angle brackets. Use `rows` or `counts`. For example, with a failed rows download
in `$capture` and a fresh directory name in `$work`, run

```bash
python3 -I -B tests/e2e/bd-004/failure.py rows "$capture" "$work" \
  --pins "$warc_sha256" "$cdx_sha256" --record-id "$record_id"
```

The replay keeps just that failure in a separate private store. It checks that
the mirror opens one task at diagnosis time, preserves the retrieval time and
refuses both reads without writing a result. HTTP errors and empty bodies return
`FWASTE-REF-256` on read. An unrecognized count schema returns `FWASTE-REF-254`.
The original WARC retains the response headers. Inspect the task in
`$work/receipt.json` and retry the whole capture in a new directory.

To exercise the same native checks offline with synthetic inputs, run
`python3 -I -B tests/e2e/bd-004/test_failure.py schema NEW_DIR`, then repeat
with `empty` and another new directory. Both scripts accept `--binary PATH`.

### Read a cited page from an admitted mirror

For the full T1 stage above, an authorized operator can import just the 220 GHGRP row
responses. Set `RIGHTS_REF`, `PARSER`, `VALID_FROM` and `KNOWN_FROM` from the release
record. The business date and knowledge cut need separate evidence. The two staging flags
require the original compressed archive and every referenced object to match the inventory.

```bash
name=epa.ghgrp_hh_tt-rows
pin=$(printf '%s\n' "$inventory" | jq -ce --arg name "$name" '.archives[$name]')
fwaste-mirror import-warc --store "$store" --source epa.ghgrp_hh_tt \
  --warc "data/week1/week1-20261201/warc/$name.warc.gz" --tier T1 \
  --rights-ref "${RIGHTS_REF:?}" --parser "${PARSER:?}" \
  --valid-from "${VALID_FROM:?}" --known-from "${KNOWN_FROM:?}" --baseline-immutable \
  --staged-sha256 "$(printf '%s\n' "$pin" | jq -er .warc_sha256)" \
  --expected-responses "$(printf '%s\n' "$pin" | jq -er .responses)"
```

Several responses share one knowledge cut. Select a single snapshot by the citation's URL,
capture time and payload digest, then compare the exported bytes with the pinned WARC.

```bash
page=$(python3 -I -B tools/week1_capture/ghgrp.py --facility-id 1005392 | jq -ce '.pages[0]')
id=$(fwaste-mirror snapshots --store "$store" --source epa.ghgrp_hh_tt --as-known-at "$KNOWN_FROM" |
  jq -er --argjson page "$page" '[.result.snapshots[] |
    select(.url == $page.url and .retrieval_time == $page.captured_at and .payload_sha256 == $page.sha256) |
    .id] | if length == 1 then .[0] else error("expected one matching snapshot") end')
fwaste-mirror read --store "$store" --source epa.ghgrp_hh_tt --as-known-at "$KNOWN_FROM" \
  --snapshot-id "${id:?}" --out data/hh-mirror-page.json &&
  printf '%s\n' "$page" | python3 -I -B tools/week1_capture/payload.py --compare data/hh-mirror-page.json
```

Omitting `--snapshot-id` requests the latest snapshot at that cut. A supplied ID never falls
back to the latest. Both paths enforce fetch status, retention, integrity and any requested
staleness limit. Choose a new path for each `--out`.

### Read a multi-page release

A source can publish several pages at one instant. If the latest batch contains
a failed, quarantined or expired page, `status` identifies the first such page in
publication order. A source-wide `read` refuses to write a payload. With
`--max-age-days`, the age limit applies to every page at that cut. When the whole
batch passes, the default read returns its last page. Use `--snapshot-id` to inspect
a particular good page without implying the batch was complete.

HTTP responses outside 200–299 enter the store as `fetch_failed` even if a direct
`put` requests `admitted`. A retry at the same cut leaves one diagnostic task.
For an older record with a conflicting label, `status` preserves the original
snapshot and reports `effective_status`. Inspect the task and earlier successful cut
before retrying the fetch.

```bash
fwaste-mirror quarantine --store "$store" --as-known-at "$KNOWN_FROM"
bash tests/e2e/bd-004/run.sh
```

To check the handoff to the agent, run the same two-page example offline with
installed binaries and a new directory. The catalog should retain the outage and
the schema change, then show the clean recovery. The check derives each
snapshot and the cumulative store digest from the example pages, verifies
the original failure bodies in storage and compares both published files
with the expected release and allowed uses.

```bash
python3 -I -B tests/e2e/bd-004/batch.py --binary "$(command -v fwaste-mirror)" \
  --agent "$(command -v fwaste)" --work data/batch-check
```

### Check a release before use

A public tier or a capture manifest alone grants no permission. The mirror can retain
a response until its rights are known. Before using it, match the exact source to its
registered `rights:<source>@<release>` and check the intended use. Repeating an identical
registration is safe. A change to the terms requires a new release key.

```bash
fwaste-mirror check-rights --source overture.transportation \
  --rights-ref rights:overture.transportation@2026-10 --use commercial_internal
fwaste-mirror lint-rights --store "$store" --as-known-at "$KNOWN_FROM"
fwaste-mirror lint-rights --store "$store" --as-known-at "$KNOWN_FROM" --use internal_t1_lane
```

The first command reports the isolated road route, the attribution and the share-alike
obligation. A Places grant on Transportation gives exit 7 and `FWASTE-REF-250`. Asking
to use the isolated EIP copy in the T1 lane gives exit 7 and `FWASTE-REF-252`. Lint checks
every visible snapshot even when you omit `--use`. A mismatched grant blocks publication
of that selection. The refusal identifies the source so you can check its release in the
original store. A later mismatch leaves an earlier clean cut unchanged.

Run `bash tests/e2e/gate-twin-09-m0-arm/bd-003.sh` for the release checks. Use
`--registration` to inspect the proposed M0 command and input paths. Only the independent
runner operator can approve the command. The script exercises two routes, crossed grants,
a private series, an isolated copy, two cuts of a real store and a refused export.
It checks the original replies against the expected sources, obligations, snapshot
contents and explanations for each refusal. It also changes individual fields and
recomputes their digests to check that a different decision fails replay.

### Inspect a mirror publication offline

The operator can hand the agent a metadata catalog without giving it the mirror database.
Choose a new directory. The exporter checks the source, release and tier against the M0
rights registry and rehashes every readable, unexpired payload. It excludes response bodies,
headers, URLs and provenance notes. It refuses unknown rights, private tenant data and T4.
Keep the catalog in the permitted local lane and retain the receipt digest separately.

```bash
catalog=data/hh-catalog
pin=$(fwaste-mirror export-catalog --store "$store" --source epa.ghgrp_hh_tt \
  --as-known-at "$KNOWN_FROM" --out "$catalog" | jq -er .result.catalog_digest)
fwaste source status epa.ghgrp_hh_tt --catalog "$catalog" --pin "${pin:?}" --as-of "$KNOWN_FROM" --valid-at "$VALID_FROM"
fwaste source snapshots epa.ghgrp_hh_tt --catalog "$catalog" --pin "${pin:?}" --as-of "$KNOWN_FROM" --valid-at "$VALID_FROM"
fwaste source rights epa.ghgrp_hh_tt --use commercial_internal --catalog "$catalog" --pin "${pin:?}" --as-of "$KNOWN_FROM" --valid-at "$VALID_FROM"
fwaste source drift epa.ghgrp_hh_tt --catalog "$catalog" --pin "${pin:?}" --as-of "$KNOWN_FROM" --valid-at "$VALID_FROM"
fwaste source sentinel --catalog "$catalog" --pin "${pin:?}" --as-of "$KNOWN_FROM" --valid-at "$VALID_FROM"
```

Each read checks `catalog.json` against the trusted pin and `rights.json` against the catalog.
A changed rights file requires a new export and pin. Omit `--use` to see the permitted local
route and required notices. A matching digest binds these files to the operator's receipt.
It cannot establish that a newer policy has been supplied.

For a source in the M0 registry, the reader also compares every grant with the terms of
that release, including releases outside the current cut. A new digest cannot move an
isolated release into the federal lane or add redistribution rights. The reader returns
`FWASTE-REF-250` even on a preview if the terms differ. Get a fresh pair and its pin
from the operator. For a feed outside the registry, the reader checks the format and
routing rules. The operator remains responsible for its terms.

`--as-of` includes publications and retrievals through that UTC second, capped at the export
cut. `--valid-at` selects business dates up to and including that day and defaults to the UTC
date of `--as-of`. Add `--max-age-days N` to refuse a release older than N days at that
business date. An outage or a quarantined page returns a nonzero exit and preserves
`last_successful_known_from`. Drift compares successive publication batches, including earlier
pages. Sentinel reports the recorded outcomes for the sources in this catalog without fetching.

When an outage, quarantine or expired freshness window prevents a read, check the
recorded cause and the last good release. A local inspection command appears only when
the selected page can be read in its permitted lane.

Run `bash tests/e2e/bd-037/run.sh` to exercise both installed binaries with six synthetic
pages. The mirror checks an initial publication and refuses an overwrite. The script
passes only the two checked files to the reader. It compares both copies, queries the
original and backdated releases, checks an outage and recovery, then changes and restores
the rights file. The returned step log includes the two file reads. No live store or
operator data is needed.

Use `bash tests/e2e/bd-037/run.sh --registration` to inspect the 30 expected commands
without running them. The verifier checks the exact responses, including the page and
prefix digests, refusal codes and next actions. A script run alone does not establish the
upstream gate results.

### Back up the mirror and reopen the same citation

Use two new directories and keep the backup receipt separately. The prefix identifies the
committed snapshots and expiries. The manifest digest also covers quarantine details and
export leases. Two backups can have the same prefix and different leases.

```bash
backup=data/hh-backup
target=data/hh-restored
receipt=$(fwaste-mirror backup --store "$store" --dest "$backup" | jq -ce '.result') &&
  printf '%s\n' "$receipt"
```

Supply both digests from that saved receipt when restoring. The drill checks the files
before opening the target. Use the snapshot ID and page from the preceding example to
compare the restored bytes with the archive.

```bash
fwaste-mirror restore-drill --backup "$backup" --target "$target" \
  --expected-prefix "$(printf '%s\n' "$receipt" | jq -er .prefix_digest)" \
  --expected-manifest "$(printf '%s\n' "$receipt" | jq -er .manifest_digest)" &&
  fwaste-mirror read --store "$target" --source epa.ghgrp_hh_tt --as-known-at "$KNOWN_FROM" \
    --snapshot-id "${id:?}" --out data/hh-restored-page.json &&
  printf '%s\n' "$page" | python3 -I -B tools/week1_capture/payload.py --compare data/hh-restored-page.json
```

Only committed snapshots contribute objects. A shared payload is copied once. Failed
fetches retain their evidence and still refuse reads. Expired payloads stay expired even
if the bytes were staged again. Keep the original WARCs for anything still awaiting import.
For a leased export pass `--lease-id ID --at UTC` to `backup` with the actual export time.

### Explore the US Waste Atlas

Use **`data/atlas/current/index.html`** for the sixteen views. They include the national and
Massachusetts maps, [intake interruptions](docs/intake-interruptions.md),
[capacity review](docs/capacity-review.md), [Georgia reports](docs/georgia-reports.md),
[EPA facilities](docs/epa-facilities.md), [storm operations](docs/storm-operations.md),
[shared haulage](docs/shared-haulage.md), [hourly rain](docs/hourly-precipitation.md),
US terrain, Massachusetts 3D terrain, precipitation, landfill gas, airspace history, repeat
lidar and NASA methane observations. In a fresh checkout,
[build from the retained releases](docs/us-waste-twin.md#reproduce-the-edition) first.
See [how the views fit together](docs/us-waste-twin.md#how-the-views-fit-together)
to tell which observations and simulations a result depends on.
The [inventory reader](tools/decision_checks/us_assets.py) keeps a separate row
for each program record. One site can have several rows, one row can describe
multiple activities, and service listings can appear alongside physical facilities.

The December 20 national inventory covers all 50 states, DC, American Samoa, Guam, the
Northern Mariana Islands, Puerto Rico and the US Virgin Islands.

| Source | US records | What the record represents |
|---|---:|---|
| [EPA disaster debris recovery](https://www.epa.gov/disaster-debris/disaster-debris-recovery-tool) | 20,316 | Landfills, transfers, recovery activities and services |
| [Excess Food Opportunities Map](https://www.epa.gov/sustainable-management-food/excess-food-opportunities-map) | 7,002 | Digesters, composting and organics services |
| [Landfill Methane Outreach Program](https://www.epa.gov/lmop/lmop-landfill-and-project-database) | 2,641 | September 2024 landfill listings, with 3,399 project relationships across multiple statuses |
| [Recycling infrastructure](https://www.epa.gov/circulareconomy/recycling-infrastructure-and-market-opportunities-map) | 1,748 | Nine layers including 420 materials recovery records with a resolved state |
| GHGRP Subpart HH | 1,335 | Municipal landfill reporters across 2010–2023 |
| GHGRP Subpart TT | 193 | Industrial landfill reporters across 2011–2023 |
| [EIA-923 and EIA-860](https://www.eia.gov/electricity/data/eia923/) | 545 | Plant codes with selected fuel rows during 2023–2025 |
| [EPA RCRAInfo](https://rcrapublic.epa.gov/rcra-hwip/data-access/csv-downloads) | 487 | Receiver IDs with included Form WR receipts in 2023 or 2025 |

Of **34,267 US records**, 7,595 carry a landfill subtype and 5,225 include debris
transfer activity. Seven debris records have a general landfill flag without a matching
subtype. They remain flagged for review. The US totals exclude two records with
unresolved state and six in freely associated states. The index retains all eight.

The December 21 terrain comparison preserves the original counts. It adds
4,093 domestic landfill-coded ECHO records as a separate population. Their locations
put an indication in 173 more county outlines. The combined storm view covers
11,688 program records, including 11,362 complete elevation windows. Repeated
coordinates can share terrain. Full-year rain and terrain support 9,092 cases in
2024 and 8,721 in 2025. Records overlap and cannot support a unique site count.

The isolated Georgia study checks 7,265 register entries, 2,275 tonnage rows and
1,250 capacity rows. Of 80 Georgia county outlines missing a landfill point in the
combined national and ECHO layers, 78 gain a state point. Require **Operating** and
the number falls to 33. Also require municipal solid waste and it falls to zero.
The [Georgia guide](docs/georgia-reports.md#county-coverage) explains the effect
of repeated coordinates, placeholder positions and mismatched county names.
These rows stay outside national totals and the storm model.

#### Build from retained releases

Follow the [capture, build and publication sequence](docs/us-waste-twin.md#reproduce-the-edition).
It preserves the original archives and pins each reporting cycle. Keep the HTML,
indexes, evidence logs and capture receipts local. The maps embed data. This
Python research tool runs separately from the Rust CLI and confers no export rights.

To verify an installed edition and query it offline, run this example in Bash
from the repository root. Compare the returned release ID with your saved
publication receipt, or pass it to `verify --expect`.

```bash
set -euo pipefail
tool=tools/decision_checks/us_assets.py
edition=$(python3 -I -B tools/decision_checks/atlas_release.py verify)
echo "$edition" | jq .release
us=(--index data/atlas/current/national.json --pin "$(echo "$edition" | jq -er .views.national.pin)"
    --as-of "$(echo "$edition" | jq -er .views.national.known_from)")
ma=(--index data/atlas/current/massachusetts.json --pin "$(echo "$edition" | jq -er .views.massachusetts.pin)"
    --as-of "$(echo "$edition" | jq -er .views.massachusetts.known_from)")
python3 -I -B "$tool" search "${us[@]}" --receipt-year 2025 --origin PA --state OK --method H132
python3 -I -B "$tool" compare "${us[@]}" --method H132
python3 -I -B "$tool" search "${ma[@]}" --kind landfill --status Active --waste-category MSW
```

#### Read the evidence

- Select **Full inventory** for the latest filing per reporter and the other
  program releases. Search `1000090` for Grand Prairie. The map shows nearby
  records within 10 km and direct candidate links. Only shared program keys,
  registry keys or normalized street, city and state produce a candidate.
  Distance alone never joins records. Dashed lines do not represent waste flows.
- Choose a **GHGRP year** to use only the reporters, addresses, locations and
  operating fields filed for that year. `--as-of` governs when the combined
  release was available. `--year` selects filings within it. The map does not
  reconstruct what an observer could have known in the filing year.
- For HH, compare the original year's total with the 2023 submission. Repeated
  method rows count once on agreement. Blank, missing and conflicting totals
  remain unknown. Across 12,802 comparable annual observations, 4,939 differ,
  including rounding changes. The sensitivity slider varies reported design
  capacity against contiguous cumulative disposal in metric tons. It preserves
  negative balances. It cannot establish remaining permitted space or useful life.
- **County gaps** shades counties without matching points for the current
  filters. **Coverage table → Landfill gaps** shows the full release, with
  transfer listings and county-name leads for follow-up. Of 33,387 US records
  with coordinates, 33,241 map to a single same-state county outline. These
  generalized boundaries cover 3,222 counties and equivalents, including Puerto
  Rico. The files omit AS, GU, MP and VI. Missing points and mismatches stay
  visible in the inventory. No mapped record does not imply no facility.

The inventory cannot certify a count of distinct physical assets, current
control, permit status, accepted materials, utilization or actual hauling
routes. The [identity check](#check-the-national-identity-match) still requires
1,120 unique HH–LMOP links. The observed 1,119 remain below that threshold.

#### Trace reported receipts

Select **Landfill receipts**, then **From PA** and **OK**. The 58 Form WR rows
total 66,576.9975 reported tons, including 119.579 wastewater tons. Select
**Compare national cycles** to see changes across the country for the method.
The comparison resets geographic filters and separates IDs present in both
years from those reporting in one cycle only.

[Management code H132](https://rcrainfo.epa.gov/rcrainfo-help/application/ded/NationallyDefinedValues/BiennialReportModule/NDV-BiennialReportManagementMethod.htm)
identifies a landfill operation. S132 identifies storage and transfer for
subsequent landfilling. The [receipt guide](docs/us-waste-twin.md#follow-a-receipt)
shows how to recover the original rows. Gross receipts can count waste at
successive facilities. Shipper codes alone cannot establish actual routes.

#### Inspect fuel use and state facility records

In **United States**, choose **Energy** and a year. [EIA-923](https://www.eia.gov/electricity/data/eia923/)
supplies monthly fuel and net generation. [EIA-860](https://www.eia.gov/electricity/data/eia860/)
locates a plant only when the same year and plant code match. The 1,546 plant-years
contain 1,854 selected fuel rows. Another 47 state-level rows remain separate.
Some figures may be allocated across months. Missing values, zero consumption
and negative net generation have distinct meanings. Other biomass gas provides
context because its fuel code alone cannot establish a waste feedstock.

**Fuel changes** compares 2023 with 2025. Identified plants reported 1,508,400
fewer short tons of municipal waste fuel across the two components combined.
Of that difference, 859,638 tons came from 58 codes reporting at both endpoints.
Three codes with no 2025 municipal fuel row accounted for the remaining 648,762
tons in 2023. Select one to inspect its earlier filing. A missing row cannot
establish a closure. Fuel consumption also differs from gate receipts.

In **Massachusetts**, select **Register totals** to inspect every county. The
[MassDEP master list and recycling reports](https://www.mass.gov/lists/massachusetts-landfills-transfer-stations-compost-sites-recycling-facilities)
cover 1,410 August 2026 accounts and nine separate 2025 material recovery reports.
The 666 landfill accounts include 16 marked active, split across eight municipal
solid waste, seven ash and one sludge account. The recorded maximum and open days
do not establish actual throughput. **Recycling flows** retains each reported
quantity across all listed destinations together. It assigns no tons to a
specific route or recipient.

[MassGIS](https://www.mass.gov/info-details/massgis-data-massdep-solid-waste-diversion-and-disposal)
adds 298 accounts outside the master and 672 historical disposal polygons linked
to 661 accounts. Five accounts have multiple mapped locations. The county totals
use only single-location accounts. Thirty polygons match the 29.9-acre fallback
used for some buffered points. Check the original map and date before interpreting
any boundary. Six accounts marked inactive in the June 2024 table appear as
closed in the newer register. Both statuses remain visible.

### Search a pinned federal index

An operator with the two local BD-000 EPA archives can prepare a small read-only file once.
The [exporter](tools/decision_checks/site_index.py) verifies the archives, reconciles the
full releases and refuses to overwrite a file. Keep the index under `data/` and retain the
receipt separately. The agent needs only the file, the operator's pin and the desired cut.

With the [reconciled mirror](#reconcile-a-native-mirror-with-the-public-capture)
on disk, add `--check-mirror data/bd001-public/store --as-known-at 2026-12-01T05:46:24Z`
to `site_index.py` below. Use `--mirror-binary PATH` if needed. Before writing the
index the operator tool asks the mirror to read and verify each of the 97 GHGRP
pages and the LMOP workbook. The receipt keeps two clocks. The last individual
input was captured at 05:46:21 UTC (`known_from`). The complete LMOP archive
became visible at 05:46:24 UTC (`mirror.known_from`). Use the later cutoff for
any claim that depends on the mirror. The pinned index itself is unchanged.

```bash
index=data/federal-v1.json
receipt=$(python3 -I -B tools/decision_checks/site_index.py --out "$index") &&
pin=$(printf '%s\n' "$receipt" | jq -er .pin) &&
cut=$(printf '%s\n' "$receipt" | jq -er .known_from)
fwaste site search --index "$index" --pin "$pin" --as-of "$cut" --name GROWS --state PA
fwaste site search --index "$index" --pin "$pin" --as-of "$cut" --near 40.151865,-74.758443,1000
fwaste site search --index "$index" --pin "$pin" --as-of "$cut" --id hh:1007615
fwaste site show lmop:21203 --index "$index" --pin "$pin" --as-of "$cut" --members
fwaste site show 1000090 --index "$index" --pin "$pin" --as-of "$cut" --set --capacity-band-bps 1000
```

To check a lookup before opening it, add `--plan` to any of the commands above.
The same check works for `set show`, `owner show`, read-only `twin` views and
`source` catalog queries. It opens the pinned files and checks the requested
operation at the given cut. An unavailable filing, denied use or request for
a single number from conflicting evidence gives the same exit, evidence and
recovery as the read. A successful preview returns `.result.plan.ready` and
the pins, without copying the report. Run `.next_actions[0].argv` as an
argument array to read it. The CLI rechecks the files and the grant on that
call. These reads have no commit digest. A card export has its own preview
that checks the destination before offering a write.

The earliest complete cut is `2026-12-01T05:46:21Z`. Search results in `.result.search.hits`
identify individual records. A bare seven-digit ID means HH. Use `lmop:` for a program listing.
The radius takes latitude, longitude and inclusive whole meters. Each point competes on its
own, with missing points counted separately. Only Fairless falls inside the sample radius.
Its detail at `.result.site` also retains GROWS, the other candidate for reporter 1007615.
Reported parent, owner and operator refer to their own releases. None establishes current control.
With state cards, `owner show` compares the names each source prints and
shows which roles changed at the next filing. A missing start date stays
unknown. Follow `parent_statements` to read each reporting parent’s share.

Use `--members` for the design capacity, deduplicated cumulative disposal and 2023 annual
disposal in metric tons. The [history lookup](#look-up-a-landfill-nationwide) below traces
individual years to source rows. A missing year withholds the balance. With `--set`, an
optional band of 1 to 10,000 basis points varies design capacity symmetrically while
holding cumulative disposal fixed. The example assumes ±10%. A negative signed balance
stays visible. Without a band the command reports the source inputs and their consistency.
`--point` returns FWASTE-REF-230 with the same evidence and a command to inspect it.
This historical, single-method screen excludes state data. It grants no export rights
and cannot establish remaining physical capacity or service life.

Run `python3 -I -B tests/e2e/bd-043/federal.py --index "$index"` with the CLI on
`PATH`, or pass `--binary PATH`. The replay checks the full population, individual
filings and the recovery command returned by `--point`. To compare Grand Prairie
and Badlands with the [local state evidence](#check-whether-state-evidence-changes-the-answer),
add `--compare-states` from the repository root. This needs the retained TX and CA
archives, including restricted SWIS. It checks the second before capture and the
first eligible second. Keep the JSON log local.

#### Rebuild the federal index from a restored mirror

If the public BD-001 store is available but the original WARCs and CDX files are
elsewhere, use `--from-mirror`. The builder asks the native mirror for the 97 HH
pages and the LMOP workbook by snapshot ID. It checks the selected inventory
against the one derived from BD-000, then checks both digests on every returned
file before parsing it. The mirror still enforces retention and fetch status.
Set `store` to the complete store or its restored copy. Use a new private
directory for the pages and a new file for the index.

```bash
store=data/bd001-public/store
index=data/federal-restored.json
receipt=$(python3 -I -B tools/decision_checks/site_index.py \
  --from-mirror "$store" --as-known-at 2026-12-01T05:46:24Z \
  --pages data/federal-pages --out "$index") &&
pin=$(printf '%s\n' "$receipt" | jq -er .pin) &&
cut=$(printf '%s\n' "$receipt" | jq -er .mirror.known_from) &&
fwaste site show 1000090 --set --index "$index" --pin "$pin" --as-of "$cut"
```

Allow 450 MiB for the response files. Each filename is the HTTP payload SHA-256.
They contain the complete federal responses and must stay private. An incomplete
store or a cut earlier than 05:46:24 UTC cannot produce this index. On failure
keep the diagnostic files and choose new output paths for the retry. The frozen
index preserves the original capture times. Use the later `mirror.known_from`
for a mirror-based lookup. Keep the WARCs and CDX files for a fresh import or
an independent comparison using `--check-mirror`.

### Look up a landfill nationwide

Use the local BD-000 EPA rows and LMOP archives or the complete BD-001 mirror.
With no selector, the [national lookup](tools/decision_checks/national.py) summarizes
1,125 federal reporters and 2,641 program listings. Search by name or alias, state or territory, seven-digit reporting
ID, or LMOP landfill ID. Repeat `--facility-id` for a batch. Every requested ID must match.

```bash
python3 -I -B tools/decision_checks/check.py national | jq '.result.cohort'
python3 -I -B tools/decision_checks/check.py national --state PA --name "GROWS North" |
  jq '.result.sites["1007615"] | {name, open_2023, program_match, lmop_candidates, disposal}'
python3 -I -B tools/decision_checks/check.py national --lmop-id 2295 | jq '.result.lmop_only'
python3 -I -B tools/decision_checks/check.py national --facility-id 1001766 --check-frs |
  jq '.result.sites["1001766"].registry'
```

To inspect the filings from a restored mirror, give `--pages` the private directory
from the [index rebuild](#rebuild-the-federal-index-from-a-restored-mirror) or a new
path outside the store. This example follows the first year that reported disposal
exceeded the 2023 design capacity at one site and the missing years at another.

```bash
python3 -I -B tools/decision_checks/check.py national \
  --from-mirror data/bd001-public/store --pages data/federal-pages \
  --as-of 2026-12-01T05:46:24Z --history --facility-id 1002655 --facility-id 1010693 |
  jq '.result | {known_from, federal_mirror, sites: (.sites | map_values(
    .disposal | {status, missing_years, first_above: .history.first_above_2023_capacity}))}'
```

The reader checks all 98 snapshot IDs with `fwaste-mirror` at the requested cut
and verifies both digests of every page before using it. Pass `--mirror-binary PATH`
if needed. It never repairs or overwrites an existing directory. If the set is
incomplete, choose a new path. The final source response needed for the lookup
arrived at 05:46:21 UTC. The full release became available in the mirror three
seconds later. `federal_mirror` records the inventory digest and admission time.
Do not combine this mode with `--warc`, `--lmop-warc` or `--stage`.

To check a registry ID without the ECHO archive, give the same store a separate
private `--frs-pages` directory. Allow another 360 MiB for the response. Use a
new directory or the complete earlier export. Leave the 98 site pages in place.

```bash
python3 -I -B tools/decision_checks/check.py national --facility-id 1001766 \
  --from-mirror data/bd001-public/store --pages data/federal-pages \
  --frs-pages data/registry-pages --as-of 2026-12-01T05:48:39Z |
  jq '.result | {known_from, receipt: .registry.mirror, link: .sites["1001766"].registry}'
```

The command checks the ECHO snapshot and the pinned ZIP before reading both
tables. It compares all 1,125 reporters even when you request just one.
Reporter 1001766 agrees with its filing, but 1001949 shares the registry ID.
Across the release, 902 IDs agree, 213 differ and 10 filings lack an ID.
Six registry IDs cover multiple reporters. A shared ID cannot settle which
physical unit a filing describes. `registry.mirror` records when the download
became available and which cut the reader checked. Use `--check-frs` or
`--echo-warc` instead of `--frs-pages` for an archive comparison. State
comparisons still need their own local inputs. Keep their results private.

`--all-sites` includes every record. The `sites` map holds RY2023 filings and all candidate
program links. Searching for one candidate keeps its alternatives visible. The `lmop_only`
map holds the other 1,520 workbook listings, including 357 marked open. These have no linked
RY2023 disposal balance. Each listing gives the September 2024 workbook row and keeps its
owner, operator and status separate from the filing's parent and open flag.

For 925 reporters the reader can subtract the sum of reported disposal from design capacity.
It counts equal totals once per year across methods and tables. Conflicting totals go into
`quarantine` and prevent a balance. Values in `_t` are exact metric tons. The 67 negative
remainders stay signed for review. A further 136 filings lack annual data, 63 stop before
2023 and one has a gap. Their cumulative totals and remainders stay null. No balance
establishes usable capacity today. Requesting a single site value with `--point` returns
`FWASTE-REF-230` and exit 3 alongside the evidence.

`--as-of` requires both releases to have been captured by that UTC second, at or after
`2026-12-01T05:46:21Z`. Adding `--check-frs` requires the ECHO archive and moves the cut
to `2026-12-01T05:48:39Z`. Use `--warc`, `--lmop-warc` and `--echo-warc` for other local
copies of the pinned archives. With `--stage "$store"`, the reader also compares all 97
required HH pages, the workbook and any requested registry download against the standalone
stage before returning results. The archives remain required. This checks only the objects
used for the lookup. Use `stage.py --check` for the entire store.

Run `bash tests/e2e/bd-001/national.sh` to replay the lookup. Set `FWASTE_T1_STAGE` to
the standalone stage directory to include every history and the full registry comparison.

#### Trace a balance to the original rows

Add `--history` to any national selection. For example, reporter 1002655 lists two
methods for 1968. Both report 316,700.0102 metric tons. Only one copy contributes to
that year's total. Across its 56 years the filing contains 36 repeated rows.

```bash
python3 -I -B tools/decision_checks/check.py national --facility-id 1002655 --history |
  jq '.result.sites["1002655"].disposal | {repeat_rows, cumulative_t, remainder_t,
      first_year: .history.years[0], first_above_2023_capacity: .history.first_above_2023_capacity}'
```

The running total first exceeds the **fixed 2023 design capacity** in 2000. That
comparison flags a discrepancy. It does not establish what capacity was permitted
in 2000 or when the site filled. A gap, conflicting year or incomplete annual series
withholds all running totals and the crossing year. Missing years have no rows and a
null total. A reported zero keeps its rows. Check `history.empty_tables` for the
source's explicit empty records.

`page` counts from one in the reporter's `pages` list. `row` counts from one in the
original JSON array, including other years and reporters. The same numbering applies
to `history.capacity_source`. Reopen the first 1968 page and verify it against the
standalone T1 stage with the existing payload reader.

```bash
python3 -I -B tools/decision_checks/check.py national --facility-id 1002655 --history |
  jq -ce '.result.sites["1002655"] | .disposal.history.years[0].rows[0] as $r | .pages[$r.page - 1]' |
  python3 -I -B tools/week1_capture/payload.py --compare-stage "$store"
```

To check a cited quantity after restoring the mirror, pass the national history
to `filing.py`. The history supplies the page and row numbers. The reader
resolves each page against the frozen inventory, asks the mirror to read it at
the chosen cut and checks the bytes before looking up the reporter.

```bash
store=data/bd001-public/store
cut=2026-12-01T05:46:24Z
python3 -I -B tools/decision_checks/check.py national --facility-id 1002655 --history \
  --from-mirror "$store" --pages data/federal-pages --as-of "$cut" |
  python3 -I -B tools/decision_checks/filing.py --facility-id 1002655 --year 1968 \
    --from-mirror "$store" --pages data/federal-pages --as-of "$cut" |
  jq '.rows[] | {page, row, method, source_value, snapshot_id}'
```

The two methods appear on separate pages, at rows 7708 and 6859. Read the
amount once when reconstructing the year. The reader reports the cited rows
only. It cannot tell whether someone removed other citations from a saved report.

Use `--report FILE` for a saved history, including one made from the original
archive. If the 98 pages are gone, replace `--pages` on **the filing command**
with `--recover-to NEW_PRIVATE_DIRECTORY` to retrieve just the cited pages.
Keep those source files private. The directory must be new and outside the store.
Use `--capacity` for the reported design capacity, or `--empty-table annual`
or `--empty-table historic` for an explicit empty marker. A reported zero
returns `"0"`, a marker returns `null`, and an uncited year returns
`FWASTE-REF-253` without a quantity.

#### Find nearby reports

```bash
python3 -I -B tools/decision_checks/check.py national --near 40.151865 -74.758443 1000 |
  jq '.result | {nearby, candidates: .sites["1007615"].lmop_candidates}'
```

Give latitude and longitude in decimal degrees with up to six decimal places, then a
positive radius in whole meters. Add `--state` to limit the search to points in one
jurisdiction. In `nearby.hits`, each point is ranked by its great-circle distance
from the query, rounded to the nearest meter. The boundary counts. In
`lmop_candidates`, distances are measured from the HH filing point. Neither measure
establishes road access, haul time or permit boundaries.

Fairless is the only point within 1 km here. The filing still shows GROWS as another
candidate. Two hits can also describe the same landfill. Across both releases, 3,448
points have coordinates and 318 LMOP listings lack them. Check `nearby.missing_points`
even when the search returns no hits.

#### Check whether state evidence changes the answer

Add `--compare-states` to a national search to check the selected Texas and California
reporters against the historical state comparisons. Use `--threshold-st` for a specific
number of whole short tons, or omit it to see the ranges where the answer changes.

```bash
python3 -I -B tools/decision_checks/check.py national --name "Meyers Road Landfill" \
  --compare-states --threshold-st 5000000 |
  jq '.result.state_comparison.sites["1000090"] | {outcome, comparison, permits}'
python3 -I -B tools/decision_checks/check.py national --near 33.9541 -117.1168 1000 \
  --compare-states --threshold-st 5000000 |
  jq '.result | {nearby, badlands: .state_comparison.sites["1000046"]}'
python3 -I -B tools/decision_checks/check.py national --all-sites --compare-states \
  --threshold-st 5000000 | jq '.result.state_comparison.outcomes'
```

Meyers Road is an alias for the Grand Prairie listing. At the August 2024 comparison
date, the federal calculation alone clears thresholds from 3,447,689 through 5,908,585
short tons. At Badlands in California, the state answer depends on the assumed density
from 1,960,001 through 4,410,000 short tons. The `threshold_ranges` bounds are inclusive.
A null range means no positive whole-ton threshold has that outcome. The calculations
use unrounded amounts at the state measurement date, which can differ from year-end 2023.

At five million short tons, 64 reporters clear both calculations, 18 fall below both,
eight clear only the federal calculation and two clear only the state calculation.
Sixteen depend on density. Two negative balances and 81 unavailable comparisons receive
no threshold answer. Inspect `excluded_for`, `screen_unavailable` and any shared permit
group before using a result. These are historical comparisons, with no claim about
current capacity or waste acceptance.

Each HH reporter counts once even if several points matched. Look under
`state_comparison.sites` by its HH ID. Reporters outside the pilot and LMOP listings
without a reporting link stay in the search and are counted separately. The state
checks use the full release to detect shared permits even when only one party was selected.

Texas uses the retained P02 files. Selecting California reporters requires the local
restricted SWIS archive and a cut at or after `2026-12-01T05:46:55Z`. Keep the combined
report local. The T1 label and optional stage check cover only the federal inputs.
Adding `--check-frs` includes `state_comparison.registry_review` at the later ECHO cut.
Run `bash tests/e2e/bd-204/run.sh` to replay both the original cards and these searches.

### Check the national identity match

The September 2024 LMOP workbook and the RY2023 HH data are both in the local BD-000 capture.
The [reader](tools/week1_capture/lmop.py) checks both archive digests and the workbook digest.
It records every unique pair and lists the exceptions. To inspect the exceptions and export
the two arrays for `fwaste-mirror twin-crosswalk`, run

```bash
python3 -I -B tools/week1_capture/lmop.py --out data/hh-lmop |
  jq '{hh_rows, lmop_rows, with_program_id, unique_program_ids, ambiguous, no_program_match, mirror_argv}'
```

Omit `--out` to read without writing files. The emitted `mirror_argv` uses the later capture time
as the observation cut. The two program releases have different vintages.

**The unique-match target is short by one.** The workbook references 1,120 of 1,125 HH facilities.
Only 1,119 have a single match. GHGRP `1007615` occurs on both GROWS (`1249`) and Fairless (`21203`).
Both stay candidates, even though the GROWS coordinates agree. Another five HH facilities have
no matching program ID. The workbook supplies no FRS key for a second exact join.

`bash tests/e2e/gate-twin-02/source.sh` records the diagnostic and then requires 1,120 unique
matches. On these bytes it exits 8 with `FWASTE-REF-531`. The generated Rust cohort is a separate
algorithm test. Neither comparison establishes the accuracy of a physical site match.

To check the native crosswalk first, use the [reconciled store](#reconcile-a-native-mirror-with-the-public-capture)
and a new private output directory. Set `FWASTE_MIRROR` if the binary is outside `PATH`.

```bash
FWASTE_BD040_STORE=data/bd001-public/store FWASTE_BD040_WORK=data/bd040-identity \
  bash tests/e2e/gate-twin-02/source.sh
```

This checks all 98 source inputs, compares the exact Grade A pairs, rejects a duplicate
reporter and reverses both arrays. Moving Fairless onto the GROWS coordinates must
leave both candidates at Grade C. Of the five reporters without matching program IDs,
two have Grade B site matches and three remain unmatched. Neither Grade B match counts
toward the target. The last step still fails on this release.

To repeat all the controls after a restore, also set
`FWASTE_BD040_PAGES=data/twin-pages` in that command and choose a new
`FWASTE_BD040_WORK`. The site index, crosswalk arrays and strict target check all use the
same admitted release. For an index alone, `site_index.py --from-mirror` accepts a
previously recovered `--pages` directory with `--reuse-pages`.

### Compare filings and test an intake interruption

Use the [capacity review](docs/capacity-review.md) to trace the state
comparisons and to see how one suspect conversion can change a review.
Then [test two simultaneous interruptions](docs/intake-interruptions.md).
Badlands and Mid-Valley each fit on their own in a 30-day example. Together
they need 52,246,954 kg more than the modeled receivers can take. Check
what happens when Azusa declines or the receiving radius changes. The
results use reported locations and hypothetical limits. They cannot
establish route feasibility, eligibility or spare capacity.

Keep those assignments and [work through a truck shift](docs/intake-truck-shifts.md).
Set the fleet, loading positions, receiving bays, hours, travel and service
times. Inspect the backlog at each origin, individual round trips and
the ceiling even a perfect booking order would face. Close a gate for
one day and compare cancellation with rebooking. **Across 1,746 cases**
tests the same three fleets on the fixed national set. All schedules
are simulations. The reports supply annual quantities and coordinates.

The first command checks the installation and reads both published studies.
The commands with `--replay` also reconstruct them from the retained EPA and SWIS
archives. Keep all files private. The [upgrade guide](docs/us-waste-twin.md#add-the-capacity-studies)
describes how to add these views to a verified earlier installation.

```bash
python3 -I -B tools/decision_checks/capacity.py check
python3 -I -B tools/decision_checks/capacity.py --replay review 1002514 1006465 1006817
python3 -I -B tools/decision_checks/capacity.py --replay interrupt 1000046 1003918 --exclude 1007682
python3 -I -B tools/decision_checks/capacity.py shifts 1003911 1006044 --trucks 32 --hold 16
python3 -I -B tools/decision_checks/capacity.py timing 1000046 1003918 --gate 1007693
```

### Rebuild the Texas comparison

With the same archive, join 98 Texas facilities to the retained [FRS and AS-187 extracts](.mor/run-20261130T2200Z/repro/P02-SB-landfill-identification/).
The command checks the saved join only after computing the links and balances. Pass `--warc PATH`
if the local copy is elsewhere. The replay script expects the original BD-000 location.

```bash
python3 -I -B tools/decision_checks/check.py texas-source |
  jq '.result | {matched, excluded, unmatched, union, near_full, other, mandatory}'
python3 -I -B tools/decision_checks/check.py texas-source --reviews 3 --stress-pct 10 |
  jq '.result | {conflicts, changed_pairs, review_unavailable, review}'
bash tests/e2e/gate-twin-07/source.sh
python3 -I -B tests/e2e/gate-twin-07/filings.py data/tx-filings
```

The last command needs a new private directory and `fwaste-mirror` on `PATH`
or `--binary PATH`. It replays each filing through the native compiler and checks
both rounded endpoints against that site's retained result. It also exchanges
two permits that leave the median unchanged, swaps annual files and introduces
a conflicting total. Keep the inputs and transcript local.

If you have the admitted BD-001 store, both `texas-source` and the filing replay can read
the 97 Subpart HH pages without the EPA archive or the later LMOP workbook.

```bash
hh=(--hh-store data/bd001-public/store --pages data/twin-pages --as-of 2026-12-01T05:44:05Z)
python3 -I -B tools/decision_checks/check.py texas-source "${hh[@]}" --reviews 3 --stress-pct 10 |
  jq '.result | {federal_mirror, as_of, matched, mandatory, union, review}'
python3 -I -B tests/e2e/gate-twin-07/filings.py data/restored-tx "${hh[@]}"
```

Use a new private page directory or a complete set from an earlier recovery. A national
set works too. The reader leaves the workbook unopened, rechecks every filing against the
store at the requested second, and checks all three retained Texas tables. In the comparison,
`federal_mirror.as_known_at` dates the read. The separate `as_of` still dates the Texas balance.
Pass `--mirror-binary PATH` to the checker or `--binary PATH` to the filing replay if needed.

Of 76 matches, 54 are open A/B sites without a shared permit. The 2023 union counts repeated
facility-year totals once and refuses a point estimate on disagreement. The August 31, 2024 comparison
adds eight months at the 2023 rate. That portion is an extrapolation. Fields ending in `_t` use
metric tons and `_st` use short tons. The comparison uses exact amounts before display rounding.

The median federal-to-state remainder ratio falls from 1.259057 using history alone to 1.014530
with both tables and the extension. The median hides two negative remainders and substantial
site differences. Only 4 of 10 near-full sites fall within a factor of two, versus 40 of 44 others.
Near-full means the state remainder is below 30% of that remainder plus cumulative disposal.

`--reviews` compares one to three additional equal-cost checks after setting aside the two negatives.
Use the same methods and stress widths as `texas-review` below. `changed_pairs` shows where the
saved cumulative tonnage precision changes a strict reversal. The comparison is retrospective site
QA. It cannot establish what was known in 2024 or authorize a decision.

### Rebuild the California comparison

To investigate why the 21-site [B4 comparison](docs/twin-known-answers.md#which-comparisons-change)
misses the locked answer, run `python3 -I -B tools/decision_checks/check.py california-basis` locally.
The result shows how changing the density assumption affects each pair, which disposal years are
missing and which comparisons depend on filling those gaps. This study uses a different cohort
from the 57-site pilot below. Neither study establishes a current capacity or ranking.

Run this locally with the BD-000 EPA and CalRecycle captures. Use `--warc PATH` for a different
location of the same EPA archive and `--swis-warc PATH` for the same SWIS archive.

`california-source`, `california-owners` and `site` can use the
[same federal store and pages](#rebuild-the-texas-comparison). Keep SWIS local. Set
`--as-of` to at least `2026-12-01T05:46:49Z` for the activity records and
`2026-12-01T05:46:55Z` for roles. For a registry check, add `--frs-pages` with a separate
directory at or after the ECHO capture.

```bash
python3 -I -B tools/decision_checks/check.py site --facility-id 1000046 \
  --hh-store data/bd001-public/store --pages data/twin-pages --frs-pages data/registry-pages \
  --as-of 2026-12-01T05:48:39Z |
  jq '.result | {as_of, federal_mirror, registry: .national_frs.mirror, sites}'
```

```bash
python3 -I -B tools/decision_checks/check.py california-source |
  jq '.result | {grades, registry_conflicts, fraction_ratio, conditional_airspace,
                 screen_unavailable, example: .sites["1000046"]}'
bash tests/e2e/bd-043/source.sh
```

The December 1 activity export uses a period between the ZIP and reporting agency fields.
The reader checks this boundary on all 3,217 records and matches the 11 comparison fields on
all 1,821 disposal activities against the November 30 tab export. It keeps 22 unmatched federal
facilities visible alongside 71 matches. The 13 relaxed matches and one closed site are outside
the 57-site pilot. Among 31 name and distance matches, 29 have different registry IDs.
Inspect `frs_conflict` before relying on a match.

For each site, the reader prorates the union of annual and historical disposal through the state
measurement date. Later years use the last submitted rate. The federal fraction is remaining
metric tons divided by design metric tons. The state fraction is remaining cubic yards divided by
permitted cubic yards. The median ratio of those fractions is 1.085270. The earlier P02 calculation
rounds each fraction first and gives 1.0853. Only 47 of 57 ratios are within a factor of two.

The separate airspace check holds the federal balance fixed and applies the assumed range of
0.40–0.90 short tons per cubic yard to the state volume. Site `1004010` combines measurements
from 2002 and 2020, so it has no single-date check. Among the other 56 sites, 20 federal balances
are above the band, nine below and 27 inside. The signed gap rounds outward in short tons.
These are historical comparisons for investigating mismatches. They establish neither present
capacity nor which source is right. SWIS remains T3 and the diagnostic grants no export rights.

### Trace the California owner comparison

Use the same local captures to check the reported federal parent against the state owner and
operator separately. This replays [C024](.mor/run-20261130T2200Z/audit/AUD01.jsonl) on the same
57 open A/B sites, including the mixed-date site. Each role points to the capture digest and
one-based source row. SWIS row numbers include the header. EPA row numbers start within each
JSON page. A missing start date stays unknown.

```bash
python3 -I -B tools/decision_checks/check.py california-owners |
  jq '.result | {p02_agreements, added_roles, corrected_agreements, direct_signals,
                 unresolved, example: .sites["1004123"]}'
bash tests/e2e/bd-046/source.sh
```

The original labels agree on 41 owners and 36 operators, with 41 sites in their union.
Two spelling corrections and three brand matches bring the union to 46. For example, the
original rule treated “County” in the name of a Republic Services operator as proof of a
public agency. Only the operator matches at that site.

**Agreement does not establish control.** The original 41 include 32 matches between broad
public-sector labels. The separate `direct_signals` count requires a normalized organization
name or one of four explicit brand prefixes. It finds 15 of 57 sites and can miss subsidiaries.
The two counts overlap. Neither resolves transactions between the 2023 federal reporting year
and the state snapshot.

`--as-of 2026-12-01T05:46:55Z` sets the earliest complete capture cut. A second earlier
returns `FWASTE-REF-253` and no comparison. A later cut still uses the same frozen releases.

### Investigate one facility across the captured sources

Search the 2023 EPA names or repeat `--facility-id` to compare sites at the same capture cut.
Use `--state TX` or `--state CA` alone for the full state, including unmatched and closed facilities.
Texas needs only the EPA archive and the retained P02 files. California also needs the local SWIS archive.

```bash
python3 -I -B tools/decision_checks/check.py site --name "McCarty Road" --threshold-st 20000000 |
  jq '.result.texas.permit_groups'
python3 -I -B tools/decision_checks/check.py site --facility-id 1000090 --facility-id 1000046 \
  --threshold-st 5000000 --as-of 2026-12-01T05:46:55Z |
  jq '.result.sites | map_values({name, comparison, roles, permits})'
bash tests/e2e/bd-204/run.sh
```

At both Grand Prairie and Badlands the federal calculation clears five million short tons and
the state calculation falls below it. The measurements come from different dates. Thresholds
use exact amounts before rounding outward. A California result of `depends` means the answer
changes within the assumed density range. Negative remainders and mixed dates get no threshold answer.

McCarty Road and Galveston County both link to permit 1149B. The example holds the P02 type
selection fixed and assigns each shared permit to one candidate or leaves it unresolved.
Only one site can reach 20 million attributed short tons in any one assignment. Read the
joint assignments together. Summing individual upper bounds would count 1149B twice.

Follow `pages` to the federal releases. State and FRS row numbers include the header.
Owner and operator starts are compared with each measurement date. A later start rules out
that role at the earlier measurement. An earlier start alone cannot prove control.
SWIS rows remain local. These historical checks confer no right to export data or accept waste.
Requesting `--point` keeps the evidence and returns `FWASTE-REF-230` with exit 3.

### Check which state matches depend on a registry ID

Use the local BD-000 ECHO archive alongside the captures above. The first command compares
all 1,125 landfill reporters to the EPA Facility Registry Service (FRS). The second traces
the state evidence for three sites. Use `--echo-warc PATH` in place of `--check-frs` for
another copy of the same archive.

```bash
python3 -I -B tools/week1_capture/frs.py | jq '{comparisons, shared_ids}'
python3 -I -B tools/decision_checks/check.py site --check-frs \
  --facility-id 1000046 --facility-id 1004882 --facility-id 1002475 |
  jq '.result | {registry_review, badlands: .sites["1000046"].registry}'
bash tests/e2e/bd-001/source.sh
```

Each 2023 reporter has one E-GGRT program link in the December 1 ECHO download. Its FRS ID
agrees with the filing for 902 reporters and differs for 213. Ten filings lack an ID.
Six ECHO IDs each link to multiple reporters. The card keeps those reporters visible even
when you select one site. Record numbers count CSV records from one, including the header.
Distances compare the filing coordinates to the ECHO facility point for each ID. A missing
point or facility record leaves the distance unknown. Neither distance nor a shared key
establishes which permitted units belong together.

`registry_review` lists changes in exact state support among the requested sites. Across
California, three matches including Badlands agree only with the filing ID. One agrees
only with the ECHO ID. Across Texas, the retained P02 extract supports permit links for
39 reporters. Five need a new lookup under the ECHO ID. A null `tx_permit_links` means
the extract has no program rows for that key. An empty object means it has rows but no
matching permit. ECHO itself supplies no Texas permit crosswalk.

This baseline comparison requires a cut at or after `2026-12-01T05:48:39Z`.
It preserves the original grades, balances and thresholds. It grants no export rights.

To compare the same 1,125 reporters to a [later ECHO capture](#capture-a-later-release-and-reopen-both-dates),
set `echo_work` to the ECHO replay directory and `echo_input` to the directory
containing its later WARC. Use the pin and cutoff from the replay receipt. The optional
`--state-review` uses the retained Texas and restricted California sources
locally. It lists which reporters now need another lookup, with no state rows
or contact details in the result.

```bash
pin=$(jq -er '.observations[-1].capture_sha256' "$echo_work/receipt.json")
cut=$(jq -er '.observations[-1].known_from' "$echo_work/receipt.json")
python3 -I -B tools/week1_capture/registry_changes.py "$echo_input" --pin "$pin" \
  --as-known-at "$cut" --state-review |
  jq '{before, after, transitions, changed: (.changed_ids | length), local_review}'
```

An ID can change even when neither ID agrees with the filing. The report
compares the two IDs directly and keeps record numbers as citations. An E-GGRT
link is a candidate match and cannot resolve the ambiguous LMOP link by itself.

For California reporters whose ECHO ID changed, add
`--swis-observation "$swis_input" "$swis_pin"` to `--state-review`. Use a
cut at or after both receipts and include `.swis_review` in the output.
It checks the prior and later registry keys against **each** SWIS release.
The comparison counts distinct sites with active, inactive or closing disposal
activities. Multiple activities at one site count once. No exact match means
that the key needs review. It says nothing about permit validity. The TX/CA
`local_review` still uses the original state evidence.

### Find the first registry change across releases

Pass each earlier ECHO capture with `--prior-echo DIR SHA256` in acquisition
order. Keep the newest directory as the positional argument. Use the capture
pins from the corresponding receipts. The cutoff must include every requested
observation.

```bash
python3 -I -B tools/week1_capture/registry_changes.py "$echo_input" --pin "$pin" \
  --prior-echo "$prior_input" "$prior_pin" --as-known-at "$cut" |
  jq '{changed_since_baseline: (.changed_ids | length),
       by_release: [.history.steps[] | {previous_known_from, known_from,
                    snapshot_id, changed: (.changed_ids | length)}],
       returned_to_baseline: .history.returned_to_baseline}'
```

Each step compares two consecutive observations of the same federal reporters.
The top-level comparison still runs from BD-000 to the last release. An ID may
change twice and return to its original value. `history.changed_again` lists
reporters with multiple changes. The times bound when you learned about a
change. They do not date an ownership transfer or identify a physical site.

With `--state-review`, repeat `--swis-observation DIR SHA256` from oldest to
newest for a separate local comparison. Each `swis_review[].steps[]` pairs the
two federal IDs with that state release. Its `known_from` is the later of the
two availability times. Keep every work directory private.

### Check a site against later registry releases

Use the same pinned directories with `site` to see which selected reporters
need another state lookup. Supply one `--echo-observation` per release, oldest
first. The cutoff must include the last one. This example checks Texas.

```bash
python3 -I -B tools/decision_checks/check.py site --state TX --check-frs \
  --as-of "$cut" --echo-observation "$prior_input" "$prior_pin" \
  --echo-observation "$echo_input" "$pin" |
  jq '.result | {registry_review, releases: [.registry_history[] |
       {known_from, changed_ids, newly_flagged, no_longer_flagged, registry_review}]}'
```

The original cards and top-level `registry_review` keep the December 1 comparison.
Each release tracks changes since the preceding one. Look up a reporter under
`registry_history[].sites` to see its filing ID, ECHO ID and the local records
that support each. An ID can change without adding a review. A persistent
disagreement appears in `registry_review` at each cut and in `newly_flagged`
only when it first appears or returns.

Use `--state CA` for California or repeat `--facility-id` for individual reporters.
To read the baseline from the mirror, replace `--check-frs` with
`--hh-store "$store" --pages "$pages" --frs-pages "$frs_pages"`. Use separate
directories for filings and registry responses. Later captures still come from
the pinned directories. This check holds the state evidence, grades and amounts
fixed. It cannot determine current ownership or grant export permission.

### Find the source records behind the contradiction queue

```bash
python3 -I -B tools/decision_checks/check.py contradictions |
  jq '.result | {open_by_state, incomplete, compared, findings}'
bash tests/e2e/gate-twin-06/source.sh
```

The federal check starts with all 151 open Texas and California reporters, before matching
state records. Of 149 complete series, five Texas and four California sites reported cumulative
disposal above design capacity through 2023. Paris Landfill last reported annual disposal for
2013 and Pecan Prairie has no annual series. Both stay visible without a balance.
The Texas rate check separately finds 70 lb/cy on Whispering Pines permit 1193.

Each finding supplies an ID, kind, site list and suggested evidence to obtain. Keep those first
three fields when preparing tasks with your own costs, priorities and decision inputs.
Given an original queue and the full output from the mirror, check the order and whether
each required task appears in the first 20.

```bash
fwaste-mirror twin-tasks --queue queue.json |
  python3 -I -B tools/decision_checks/check.py contradictions --queue queue.json --report -
```

The check compares the whole supplied queue, including tie breaks before score rounding.
It cannot establish that the queue includes every real decision or that the supplied costs
are accurate. Running without a queue only reconstructs the source evidence.

To recover the filings, add `--hh-store data/bd001-public/store --pages data/twin-pages`
and `--as-of 2026-12-02T00:00:00Z` to `contradictions`. This is the first second of the
native ranking date. For a lifetime task choose a cut that also covers the quote timestamp.
Keep the new ranking directory outside both the store and the page directory.

### Review Texas discrepancies beside the ranked queue

Use `--rank-in` to run the installed mirror and retain the exact input and its checked output
in a new private directory. This [worked scenario](tests/e2e/bd-234/scenario.json) supplies
illustrative costs, decisions and priorities for ten source findings and fourteen other tasks.
The checker fills in the ten identities, sites, kinds and suggested evidence from the pinned
sources. Run it from the repository root with the local EPA archive available.

```bash
work=$(mktemp -d data/tx-review.XXXXXXXX)
python3 -I -B tools/decision_checks/check.py contradictions \
  --scenario tests/e2e/bd-234/scenario.json --rank-in "$work/native" \
  --mirror-binary "${FWASTE_MIRROR:-fwaste-mirror}" --reviews 3 > "$work/review.json"
jq '.result.texas_review | {mandatory, unavailable, selected: .review.selected,
    pairs: .review.new_pairs_by_site, tasks: [.linked_tasks[] | {rank, id, review_sites}]}' "$work/review.json"
```

For an existing full task list, replace `--scenario …` with `--queue FILE`. You can also
reopen the saved ranking, change the width and check a saved Texas comparison in one pass.

```bash
python3 -I -B tools/decision_checks/check.py texas > "$work/comparison.json"
python3 -I -B tools/decision_checks/check.py contradictions \
  --queue "$work/native/queue.json" --report "$work/native/ranked.json" \
  --texas-report "$work/comparison.json" --reviews 1 --stress-pct 20 |
  jq '.result.texas_review | {mandatory, unavailable, selected: .review.selected}'
```

The two mandatory checks use the August 2024 Texas comparison. The nine federal negatives
use year-end 2023. At zero stress, Whispering Pines, Turkey Creek and McCommas Bluff touch
22, 20 and 18 additional pairs respectively. At 20% stress, Turkey Creek alone leads with 15.
The view links existing tasks once per task, retains shared evidence IDs and assigns no dollar
value to a pair. It never changes a rank. Keep the files private.

Each optional review costs one unit by default. With `--review-costs FILE`, supply a JSON
object mapping all 52 optional facility IDs to exact, nonnegative dollar strings. These are
separate from the costs of queued tasks. Unequal or incomplete costs, or hitting the search
limit, leave the queue, populations and mandatory checks visible with an `unavailable` reason.
`--review-ms 0` exercises that path. An incomplete ranking fails verification. When you supply a
saved comparison, the checker verifies the cut, cohort counts and cover even if the optional
reviews have unequal costs or the search has no time left.

The standalone `texas` and `texas-review` commands need a complete comparison. On a search
timeout they withhold the result and explain how to retry. An exploratory run exits 4.
With `--expected-sha256`, an incomplete replay fails verification with `FWASTE-REF-531`
(exit 8). There is no result digest to compare. An actual digest mismatch returns
`FWASTE-REF-530`. Use `--review-ms 0` to exercise the timeout, then omit it to restore
the 100 ms limit per width. You can still check the original ranking with
`contradictions --queue FILE --report FILE` while the search is unavailable.

For `texas-source` and `contradictions`, a withdrawn optional review leaves the audit and
mandatory checks in place. With `--expected-sha256` it also returns `FWASTE-REF-531` and exit 8,
even if the pin matches a previous withdrawal. To retry an existing ranking use its saved
`--queue` and `--report` files. Keep the ranking directory intact.

**Check a task against a quote.** The scenario includes a prospective measurement of remaining
life for the J2 example. The following check uses the same simulation date as the mirror. The
error bound describes the measurement being considered. There is no observed reading yet.

```bash
profile=tests/e2e/gate-decide-01-m0-arm/e124.json
"${FWASTE_BIN:-fwaste}" --as-of 2026-12-02T00:00:00Z quote special --profile "$profile" |
  python3 -I -B tools/decision_checks/check.py contradictions \
    --queue "$work/native/queue.json" --report "$work/native/ranked.json" \
    --lifetime-task task:example-e124 --profile "$profile" --quote - --error-years 1 |
  jq '.result.lifetime_measurement'
```

For this profile, a one-year error bound reduces worst-case regret by $5,175,929.52–$5,175,929.53.
The queue ranks the task with this gross interval. After the example's $10,000 fee, the reduction
is $5,165,929.52–$5,165,929.53. The calculation gives no forecast of expected savings.

`stated_cost_check` subtracts the high cost for the lower bound and the low cost for the upper
bound, then rounds outward to cents. It tests for a strict gain at each cost before rounding.
Breaking even does not count. The example allows three days for the measurement. The check
reports that delay separately, assigns it no price, and cannot verify that the stated costs
cover every expense. It authorizes no purchase.

With `--scenario`, the checker can fill in an absent `task.value` for the named active acceptance
task in `other_tasks`. Supplied values must already agree. It refuses a quote after the simulation
date, a price that only breaks even when the counter promises a gain, or a conflicting task value.
In the example, the first nonnegative price and the first profitable price both round up to
$61.78/st. The last price that loses money in every scenario is $30.21/st. The queue replay
checks the three boundaries separately. If the worst case breaks even at an exact cent,
the first profitable counter is one cent higher.
The caller identifies the affected decision and supplies the cost. Neither the task link nor the
quote's authenticity is established by this arithmetic check.

For the local end-to-end checks, set `FWASTE_KA_SELECT` to the `ka_select` verifier example,
`FWASTE_BIN` to the installed `fwaste` and `FWASTE_MIRROR` to the native mirror.
Run `bash tests/e2e/bd-232/run.sh` with the tracked join and `bash tests/e2e/bd-234/run.sh`
with the EPA and SWIS archives. Only the independent gate runner can issue a closure record.

### Replay the decision examples

The F3 evaluator orders the 20 markets by ID before drawing bootstrap positions. It includes the whole
group when several pairs have the same separation margin. The [regression suite](ingest/crates/fwaste-ingest/tests/gate_twin_01_bd047.rs)
checks the verdict, the fallback digest and the reported risk. A deterministic run still needs a dated
holdout and independently verified pre-label evidence before anyone can rely on a regional claim.

For `fwaste-mirror twin-f3-eval`, mark all rows from the chosen holdout state (MI or NC) and leave every
other row unmarked. Use NFC text for market IDs and states, trim state names and use the same publishing
flag for every market in a state. Both life intervals require nonnegative years (`yr`), with
`regional_life` for the twin and `ghgrp_c_minus_w` for the baseline. Keep signed capacity balances separate.
A baseline without any comparable pairs cannot establish improvement.
Run `bash tests/e2e/bd-227/run.sh` to check all 14 Rust tests through the Cargo shim.
`bash tests/e2e/gate-twin-01/bd-047.sh` also checks the seven individual steps, including the
three refusals and their recovery actions. These digests identify the test fixtures. Checking a fallback
offline verifies the v1 output lists and a partition of 20 distinct market IDs. Verifying the markets
against a predeclared roster requires the [dated review](#replay-the-regional-decision).

#### Compare the two cap policies

```bash
fwaste-mirror twin-f3-eval --markets tests/e2e/bd-227/markets.json --compare-policies |
  jq '.result.comparison | {registered: .report.gate_outcome.outcome,
       sensitivity: .sensitivity_outcome.outcome, allowed: .supported_outputs["11"]}'
```

The original upper bound is 3/58. It exceeds the 5% pass line. The registered trigger
therefore limits rankings to publishing states. Market `11` keeps the catalogue and
state one-method sets. The narrower trigger tests agreement below 40% or a wrong-order
bound above 20%. It records this miss without invoking the fallback. It cannot turn
the miss into a pass or change which outputs survive.

`--compare-policies` includes the 200 draw checks from `--compare-pairs`. Use one mode at
a time. The mirror returns a digest of the input bytes separately from the comparison,
so reordering a file changes its identity while retaining the same decision. The
diagnostic supplies no permission to publish.

**Check an F3 verdict against its markets.** From the repository root, pipe the installed mirror's
output to the Python reader. Both inputs are limited to 2 MiB each. The example uses synthetic
markets. To replay the saved result, use `--report tests/e2e/bd-227/mirror.json` in place of
`--report -` and omit the pipe and the mirror command.

```bash
markets=tests/e2e/bd-227/markets.json
"${FWASTE_MIRROR:-fwaste-mirror}" twin-f3-eval --markets "$markets" |
  python3 -I -B tools/decision_checks/check.py f3 --markets "$markets" --report - --exact-tail |
  jq '.result | {wrong_pairs, wrong_robust_ub95, outcome: .gate_outcome.outcome, exact_diagnostic}'
```

Markets 01 and 02 reverse, as do 03 and 04, 05 and 06, and 07 and 08. The registered 200 draws
give an upper bound of **3/58**, above the 5% limit. The fallback therefore withdraws two rankings.
The optional `--exact-tail` calculation gives **1/20** and leaves that decision intact. It requires
all pairs to be determinate and at most four reversals, either disjoint pairs or pairs sharing one
market. When the exact calculation is unavailable the registered result stands.

A read with `--exact-tail` explains an unavailable result under
`result.exact_diagnostic`. Adding `--expected-sha256` asks to verify a complete
answer. If only the notice is available, the check returns exit 8 with
`FWASTE-REF-531`, even for the digest of that notice. Keep the decision and
fallback. To check the original 200 draws separately, omit `--exact-tail` and
use the independently approved digest for the report without the extra calculation.

The reader counts repeated draws by market ID, checks the full risk curve and both fallback lists,
and recomputes the fallback digest. A changed result is refused with `FWASTE-REF-531`. Matching
arithmetic cannot establish when the holdout was chosen or authorize publication. Run
`bash tests/e2e/bd-227/native.sh` with `FWASTE_MIRROR` set to the installed binary to exercise
226 reorderings, invalid inputs, an altered bound and recovery.

#### Read one year of holdout data

The Michigan volume and North Carolina short-ton readers select the most
recent fiscal year available at both the valid date and the knowledge cut.
A permit absent from that year contributes nothing from prior years. Within
that year, a later filing replaces an earlier one. Two conflicting filings
at the same latest knowledge time require a correction. Every included
record must meet the age limit.

Use `twin-parse-mi --mi-egle` only with a cubic-yard extract and a stated
volume basis. The five-row example in the dialect tests is synthetic.
Michigan's [FY2025 report](https://www.michigan.gov/egle/-/media/Project/Websites/egle/Documents/Legislative/MMD/Part-115/Report-FY25-Landfilled-Solid-Waste.pdf?rev=3f1b35b6d7b745a58d5584698068a971)
gives disposal by origin in tons. Table 4 uses cubic yards for capacity.
Never put the disposal totals in a volume column.

Transcribe Table 4 with this header and a final `TOTAL` row. These two
illustrative rows are synthetic.

```csv
facility_name,remaining_capacity_cy,capacity_used_cy,facility_years,egle_years
North,1250,100,8,13
South,10,101,0,0
TOTAL,1260,201,,
```

Keep both year columns as printed. The reader checks the EGLE value against
remaining capacity divided by capacity used, to the nearest whole year.
A printed zero is a value. Facility names identify rows within this report
only. The raw digest changes with CSV formatting. The digest of sorted cells
changes with a different projection even if both totals stay the same.

#### Freeze the regional predictions

Run the freeze before opening the label release. Supply the full eligibility
list and exactly 20 predictions in `fwaste.f3_predictions.v1`. The reader
ranks disposal short tons in descending order and breaks ties by exact market
ID. The evaluator indexes the selected IDs in ascending order. Market, member
and unknown-site list order have no effect on the commitment.

This synthetic example prints a complete input and prepares a witness request.

```bash
python3 -I -B tests/e2e/bd-228/predictions.py MI |
  python3 -I -B tools/decision_checks/f3_review.py freeze -
```

For a private review, pass the prediction file path in place of `-`. Retain the
original bytes and the request outside the checkout. Record the method digests,
source vintages and cells, both clocks, catchments, geometry, baseline and twin
intervals in years. An empty interval requires a reason. Use the exact site IDs
for unmatched members. Neither missing support nor an unmatched site is zero
capacity. The request cannot establish when an independent observer saw it.

#### Join the state ranks

The reviewer supplies two pins and two UTC cuts. Get `receipt_pin` and
`registered_by` from an archive observed before the state release. Get
`labels_pin` separately from the release custodian. Use the original
`sha256:` digests, including any final newline in each file. Never compute
the expected pins from the files under review.

```bash
set -o pipefail
python3 -I -B tools/decision_checks/f3_review.py join "$predictions" \
  --receipt "$receipt" --receipt-pin "$receipt_pin" --registered-by "$registered_by" \
  --labels "$labels" --labels-pin "$labels_pin" --as-of "$review_cut" |
  jq -ce '.result.result.markets' |
  fwaste-mirror twin-f3-eval --markets /dev/stdin --compare-pairs
```

The receipt binds the pre-label commitment and the original input hash.
Reordering the same predictions changes the file hash but preserves the
commitment. The release must cite that receipt and supply a rank and source
locator for each market. It must come after the trusted cut and be known and
fresh at review. The reader compares evidence against the supplied archive.
It cannot authenticate a custodian, timestamp its own registration or
authorize publication.

For synthetic examples of both file formats run
`python3 -I -B tests/e2e/bd-228/archives.py MI receipt` and repeat with
`labels`. Those records are for the generated example only.

#### Replay the regional decision

Keep the original `--compare-pairs` response in the restricted directory with
the prediction file, witness receipt and state labels. Supply the same external
pins and dates used for the join. This command runs without a mirror process,
network or author store.

```bash
python3 -I -B tools/decision_checks/f3_review.py review "$predictions" \
  --receipt "$receipt" --receipt-pin "$receipt_pin" --registered-by "$registered_by" \
  --labels "$labels" --labels-pin "$labels_pin" --as-of "$review_cut" \
  --report "$mirror_reply"
```

Retain the entire response. To check a transferred review, add
`--check-review "$archived_review"` to the same command. Success reproduces
the review. A changed draw, omitted pair, substituted source, expired
authorization or missing input withholds the claim and returns a next action.
A refusal supplies no scientific verdict.

In `.result.result`, the pair endpoints and the 20 indices in each draw
refer to `ordered_ids`, starting at zero. Inspect `exact` before comparing
rounded percentages. The report includes the typed empties, retained
unknowns and all decisions. A failed comparison against the scientific
thresholds retains the catalogue and state evidence. Rankings remain
available only for publishing states. A successful protocol check alone
provides no publication authority.

#### Check a market after a cap miss

Use a new private directory outside the checkout. Save the exact input sent to
the mirror alongside the reply. The reviewer checks the submitted rows against
the sealed join, replays all 200 draws and checks the two policy outcomes.
Use the same external pins and cuts as in the join.

```bash
set -euo pipefail
umask 077
bundle=$(mktemp -d "${TMPDIR:-/tmp}/capacity.XXXXXXXX")
reader=(python3 -I -B tools/decision_checks/f3_review.py)
inputs=("$predictions" --receipt "$receipt" --receipt-pin "$receipt_pin"
  --registered-by "$registered_by" --labels "$labels" --labels-pin "$labels_pin"
  --as-of "$review_cut")
"${reader[@]}" join "${inputs[@]}" | jq -ce '.result.result.markets' > "$bundle/markets"
fwaste-mirror twin-f3-eval --markets "$bundle/markets" --compare-policies > "$bundle/report"
evidence=("${inputs[@]}" --policy-markets "$bundle/markets" --report "$bundle/report")
"${reader[@]}" review "${evidence[@]}" > "$bundle/review"
```

Archive all three files with the source records. Retain the review's SHA-256
digest separately. To reopen it offline, supply that trusted `sha256:` value as
`review_pin` and use the exact case-sensitive ID. This example queries the
catalogue at market `11`.

```bash
"${reader[@]}" query "${evidence[@]}" --check-review "$bundle/review" \
  --review-pin "$review_pin" --market 11 --output catalogue
```

A verified scientific miss is a valid review. The registered fallback keeps
`catalogue` and `state_one_method_sets`. It refuses `scarcity_ranking` in
non-publishing states (907) and `ghgrp_c_minus_w_scarcity_ranking` everywhere
(901). Either restriction exits 3. A stale digest or changed decision exits 8.
A supported query returns the decision and fallback digests without authorizing
publication or execution. Changing the diagnostic trigger cannot restore a
withdrawn output.

To check that the order of the rows did not decide the outcome, reverse the
rows, run the mirror again and compare the two reviews. `compare` needs a
different order of the same market IDs, and refuses (531) unless everything
but the two file digests is equal. `--scope` names the evidence class you
expect. A mismatch is refused (250) before the ranks are opened.

```bash
jq -ce reverse "$bundle/markets" > "$bundle/reordered"
fwaste-mirror twin-f3-eval --markets "$bundle/reordered" --compare-policies > "$bundle/reordered-report"
"${reader[@]}" compare "${evidence[@]}" --check-review "$bundle/review" \
  --review-pin "$review_pin" --scope synthetic \
  --reordered-markets "$bundle/reordered" --reordered-report "$bundle/reordered-report"
```

`bash tests/e2e/bd-233/run.sh --synthetic`, with `FWASTE_MIRROR` set to the
absolute path of the installed mirror, does this on five synthetic releases
with known answers: four separate errors, four errors on one market, one large
tie, a severe miss and a pass. It also changes one input at a time and checks
each refusal. `fwaste-gaterun` does not offer this exercise yet.

#### Check the installed regional review

This 27-step exercise uses only synthetic markets. Install the reviewed
`fwaste-mirror` in the runner home. Inspect the proposal, approve it separately
and use the digest of the selected plan.

```bash
bash tests/e2e/bd-228/run.sh --registration
fwaste-gaterun e2e bd-228 --plan
fwaste-gaterun e2e bd-228 --candidate "$pin"
```

To check the same replies locally, set `FWASTE_MIRROR` to the absolute path
of the installed binary. Set `FWASTE_E2E_CAPTURE` to a fresh, private directory
with an absolute path. Keep the original files together.

```bash
export FWASTE_MIRROR FWASTE_E2E_CAPTURE
export FWASTE_E2E_RUN_ID="regional-$(date -u +%Y%m%dT%H%M%SZ)-$$"
bash tests/e2e/bd-228/run.sh --registered > "$FWASTE_E2E_CAPTURE.steps"
fwaste-verify steps "$FWASTE_E2E_CAPTURE.steps" --run-id "$FWASTE_E2E_RUN_ID" \
  --captures "$FWASTE_E2E_CAPTURE" --scenario e2e:bd-228
```

`python3 -I -B tests/e2e/bd-228/expected.py` recomputes the expected digests
offline. It uses the market positions for the original 190 pairs and the
200 draws. The Michigan case retains an empty interval. North Carolina
exceeds the wrong-order limit, so removing a withdrawal fails verification.
Both recoveries reproduce the original response. The auditor checks each
digest even when it has only the signed log. Closure also needs BD-227,
BD-018, the M1 rights check in BD-040b and the separate state bench in BD-140a.

#### Check the dated state table

Keep the state files and replies in a local T3 directory outside the checkout.
For Michigan, use all rows from the FY2025 noncaptive table on pages 6–8,
including the final totals. Set `table` to the CSV path and `known` to the
actual UTC knowledge time of the retained release. Keep it distinct from
the valid date. Run the following from the repository root.

```bash
set -o pipefail
pin=71a19e5aefb2ece73b6646b4d2a139cb359f80e6d222cd8cffab68513bec92ad
fwaste-mirror twin-parse-mi --mi-table "$table" --fiscal-year 2025 \
  --rows-sha256 "$pin" --source-snapshot mi.rswl:FY2025:table4 \
  --valid-from 2026-03-11 --known-from "$known" |
  python3 -I -B tools/decision_checks/mi_capacity.py "$table" --report - --known-from "$known"
```

The independent checker reads the input again and compares the entire reply.
Run it with the table path alone to verify the transcribed cells without the
mirror. Neither mode authenticates the PDF, establishes pre-label timing or
authorizes a regional claim.

For a North Carolina survey extract, use a CSV with these columns.

```csv
permit_id,site_name,county,fiscal_year,annual_tons_st,remaining_tons_st,posted_tip_usd_per_st,owner_name
```

```bash
fwaste-mirror twin-parse-nc --nc-deq "$survey" --source-snapshot "$snapshot" \
  --valid-from "$valid" --known-from "$known" --as-of "$date" --max-age-days 365
```

An empty or `N/A` fee is missing. A posted zero counts as an observation.
A posted fee cannot establish a transaction price.

For these state commands, `--valid-from` is the release date. A knowledge
time before that UTC day returns `FWASTE-REF-208`. An earlier valid cut
or an unavailable file returns `FWASTE-REF-253`. The named Michigan
Table 4 release requires FY2025 and March 11, 2026. The mirror checks
the date and year separately from the hash of the cells.

For synthetic checks only, run `bash tests/e2e/bd-140a/run.sh`.
The script checks all 24 original
replies across the two state readers and the mirror, including refusals and
successful recovery.

#### Run the isolated state check

`fwaste-gaterun e2e bd-140a` uses a separate, private runner home. It
never reads the state files from the checkout. Install the reviewed
`bin/fwaste-mirror` and place these three files under
`retained/mi.rswl/` inside that home.

| File | What the operator reviews |
|---|---|
| `rights.json` | The release's [DatasetRights](crates/fwaste-core/src/rights.rs) for `rights:mi.rswl@FY2025:table4`, release `FY2025:table4`, theme absent or `table4`. The rights must admit `internal_t3_isolated_lane` and select that route. |
| `known-from.txt` | The actual UTC observation second in `YYYY-MM-DDTHH:MM:SSZ` followed by one LF. It must fall between publication and the time of the check. |
| `table4.csv` | The private transcription with the facility and agency year columns and the printed totals. Use the [dated table check](#check-the-dated-state-table) first. |

Leave unresolved permissions on hold. Review the original document,
transcription and permission independently before approving a plan.
A digest identifies selected bytes. It cannot authenticate the source PDF.

```bash
bash tests/e2e/bd-140a/run.sh --registration
fwaste-gaterun e2e bd-140a --home "$private_home" --plan
fwaste-gaterun e2e bd-140a --home "$private_home" --candidate "$pin"
```

The runner passes the checked table to the approved command on stdin.
Each successful comparison checks the complete mirror reply locally. Only
the summary or a checked refusal goes to the private step captures.
The record includes the observation time, step details and digests.
Reordering the rows must preserve the summary. Moving one facility's
own projection must fail even if both totals still agree. The last step
must recover the original summary.

To count this record, the auditor also needs the BD-005 dialect check
and both BD-043 known answers. A match alone gives no authority to
publish the state data or use the table as proof of a regional ranking.

#### Check the market draws

Add `--compare-pairs` to `fwaste-mirror twin-f3-eval --markets "$markets"`.
The mirror checks two ways of counting the same 200 market draws. It visits
each pair of positions, then checks the count obtained by multiplying the
number of copies of each market. Two copies of the same market never count.

Read `result.draws` in seed order. Each row gives the pair count across
different IDs, the number with a determined order and the number ordered
incorrectly. The agreement rate uses the second count as its denominator.
The wrong-order rate uses the first. An empty denominator gives zero.
`result.report` is the ordinary decision. The point comparison still has
190 pairs.

A mismatch or an unfinished comparison within 250 ms returns
`FWASTE-REF-531`. Inspect the first affected draw, then omit
`--compare-pairs` to use the original loop. The comparison is diagnostic
and cannot authorize a regional claim.

#### Replay the installed market comparison

Use the saved market input and the complete mirror response to check every draw.
This example uses the synthetic roster. The digest covers 200 consecutive triples,
one byte per count, in draw order.

```bash
set -o pipefail
markets=tests/e2e/bd-227/markets.json
fwaste-mirror twin-f3-eval --markets "$markets" --compare-pairs |
  python3 -I -B tools/decision_checks/check.py f3 --markets "$markets" --report - --compare-pairs

bash tests/e2e/bd-229/run.sh --registration
fwaste-gaterun e2e bd-229 --plan
```

As for BD-227, install the reviewed mirror and approve the registration first.
Run `fwaste-gaterun e2e bd-229 --candidate "$pin"` with the selected digest.
For a standalone run set `FWASTE_MIRROR` to the absolute executable path and
run `bash tests/e2e/bd-229/run.sh --registered`.

Twenty rotations of each family and 190 swaps of the first produce 58,000
triples. The last three steps verify the original, refuse one changed count at
draw 17 (zero based) and accept the original. Both bounds survive that change.
To reproduce the independent response digests without the mirror, run
`python3 -I -B tests/e2e/bd-229/pair_reference.py`. Supply `--check "$run_id"`
and the original ingest test's `--show-output` transcript on stdin to check
actual worker responses instead. Closure requires the verified BD-227 run.

#### Replay the installed F3 mirror

From the repository root, inspect the proposed registration. The runner operator
installs the reviewed executable at `bin/fwaste-mirror` in the runner home and
selects the proposed command in that home's `commands.json`. The checkout cannot
supply the executable. No capture archive or operator data is needed.

```bash
bash tests/e2e/bd-227/run.sh --registration
fwaste-gaterun e2e bd-227 --plan
```

After reviewing the checkout, binary and inputs, run
`fwaste-gaterun e2e bd-227 --candidate "$pin"` with the approved plan digest.
For a standalone check, set `FWASTE_MIRROR` to the absolute path of the installed
executable and run `bash tests/e2e/bd-227/run.sh --registered`.

Expect 257 steps. The first 226 must give the same answer. The driver checks
the ordered inputs sent to the mirror, so repeating the first roster cannot
stand in for the other permutations. Ten boundary cases
run in both directions, then seven invalid rosters return usage errors. The
original roster must work again. Finally the independent reader checks the
actual mirror response, refuses the same response with its bound changed to
5% and accepts the original again. A changed input needs a new comparison.
For a pinned comparison in the wire format add `--wire --expected-sha256 "$digest"`
to the `check.py f3` example above. Use the digest of the independently reviewed
plain diagnostic including its final newline.

The synthetic run checks row order and the fallback. It cannot qualify the
holdout or clear the field gate. Closure also requires verified BD-011 and BD-012
records. The no-argument script still runs the twelve Rust evaluator tests.

Run these offline checks from the repository root with Python 3.10 or later.

```bash
python3 -I tools/decision_checks/check.py bootstrap
python3 -I tools/decision_checks/check.py texas
python3 -I tools/decision_checks/check.py texas | python3 -I tools/decision_checks/check.py texas-review --report -
python3 -I tools/decision_checks/check.py measurement
python3 -I -B -m unittest discover -s tools/decision_checks
```

On a busy Mac, a child process can spend the entire 100 ms search window waiting for
CPU time. Set `FWASTE_REPLAY_TASKPOLICY=1` for the tests or the decision replay scripts
to run the timed Python children under `/usr/sbin/taskpolicy -a`. The step log records
that prefix, so use the same setting when checking the transcript. The deadline still
uses elapsed time and each search runs once. Other operating systems ignore the setting.

Some tests search and replay in the test process itself. On a busy Mac, apply the
same scheduling policy there as well. Run this with the Python environment used for the checks.

```bash
FWASTE_REPLAY_TASKPOLICY=1 /usr/sbin/taskpolicy -a python3 -I -B -m unittest discover -s tools/decision_checks
```

In the bootstrap example, both synthetic rankings get 186 of 190 comparisons right. What changes
is where the four errors fall. With four disjoint pairs, the 95th percentile of the error rate is
1/20. When all four errors involve one market, it rises to 1/15. Drawing that market repeatedly
can repeat several errors together.

The diagnostic counts all 20²⁰ ordered samples in each case. It counts markets outside the errors
separately, then interleaves their draws with those of the affected markets. A second calculation
enumerates how many times each market appears and checks every pair of counts (distinct-market
comparisons and errors). The registered F3 evaluation still uses 200 draws.

#### Replay the exact bootstrap diagnostic

The fixed comparison counts the draws whose error rate exceeds 5%. With four disjoint
pairs, about 4.90% of the draws exceed that limit. With a shared market, about 10.92%
do. The reader checks both integer counts and the first error rate that reaches 95%
of the draws.

The first calculation inserts market copies into the draw. It groups duplicate
counts that allow the same next insertions. Every occupied count still uses one
state, even for a partial draw or a pair with just one endpoint inserted.
The independent reader enumerates how often each market occurs and checks
every count, including the draws in which only one market appears.

```bash
bash tests/e2e/bd-230/run.sh --registration
bash tests/e2e/bd-230/run.sh --registered
```

The first command prints the proposed entry for the runner. The second runs the
calculation, supplies a wrong digest and repeats the original check. The three expected
exits are 0, 8 with `FWASTE-REF-530`, and 0. The `--wire` option on
`tools/decision_checks/check.py bootstrap` wraps the result for the verifier.
The registered run uses `tools/decision_checks/diagnostic.py bootstrap` with the
same arguments and reply bytes. It needs only the eleven declared files, without
the pricing and site adapters.
Its `--expected-sha256` is the digest of the original plain report with its final
newline. If a calculation reaches its five-second or 25,000-state limit, keep the
registered decision and repeat the diagnostic within the same limits.

Under `fwaste-gaterun e2e bd-230`, the runner checks the captured replies. The
offline reader can reconstruct the same bytes from market blocks and check the
signed log. Closure also requires the approved BD-012 core record. This exercise
uses synthetic rankings. It cannot establish field coverage or qualify the F3 gate.

The Texas example uses the retained public comparison and counts distinct disagreements touched by equal-cost reviews.
Its cover certificate does not say which source is right. The E124 example gives deterministic regret
bounds in cents, including a biased reading that needs a separate calibration. It fixes the prices and
payoffs before comparing portfolios and uses each sensor once per possible world. These diagnostics cannot
authorize publication, resequence the live work queue, buy a measurement or accept a load.

The Texas command checks all 76 source identities before selecting the 54 eligible sites. Two need mandatory
review. For the remaining 52, a second reader scores each possible choice by adding the sites' degrees and
subtracting shared edges. It also checks the 31-site cover against 21 disjoint cliques. To inspect a saved
comparison, pass its path to `texas-review --report` in place of `-`. The summary shows how many disagreements
the original choices still reach as both estimates widen, alongside the best choices at each width.
At 20% the best single review changes to `1006465`. The widths are stress assumptions.

#### Replay the Texas review

Run these checks locally in a checkout containing the tracked November 30, 2026 join.
The first command tests the four equal-cost strategies. The second changes the cover and the
stress assumptions one at a time and checks the restored answer.

```bash
bash tests/e2e/bd-231/run.sh --registered
bash tests/e2e/bd-232/run.sh --registered
```

Use `--registration` to inspect either proposal without reading the CSV. The nine comparison
steps and ten certificate steps each log the digest of the actual reply. The reviewer reads
the saved comparison on stdin and reports its digest separately from the checked summary.
A time limit cannot stand in for a rejected certificate. Add `--wire` and `--expected-sha256`
to `texas` or `texas-review` to check the original diagnostic and return a simulation envelope.

The runner and offline verifier require the registered source bytes. BD-231 needs the BD-012
core record. BD-232 also needs the signed comparison. These runs cannot establish the
GATE-TWIN-06 queue ordering or put a price on a disagreement.

To inspect the permits and balances behind a choice, add `--reviews 1`, `2` or `3` to the saved-report
check. For example, this prints the two mandatory reviews followed by the three additional sites.

```bash
python3 -I tools/decision_checks/check.py texas |
  python3 -I tools/decision_checks/check.py texas-review --report - --reviews 3 |
  jq '.result | (.mandatory + .review.selected)[] as $id | {id: $id} + .review.sites[$id]'
```

`--method` selects `optimal` (default), `gap`, `degree` or `greedy`. Use `--stress-pct` for 0 (default),
5, 10 or 20. At zero width the optimal triple touches 60 of 172 disagreements, compared with 26 for
the largest gaps. Each pair in `.result.review.reached` names the site ranked higher by each source
and the smallest leads after widening. The site index retains all 76 identities and exclusion reasons.
Capacity and cumulative amounts are metric tons. Fields ending in `_st` are short tons. Brackets round
outward to whole short tons for display. Negative federal balances stay outside the optional comparison.

#### Compare your own Texas shortlist

Choose one to three distinct IDs from the 52 optional sites. The number of `--compare-site`
arguments sets the review budget. If you also supply `--reviews`, the counts must agree.
The example compares the three largest relative gaps with the best three-site set.

```bash
proposed=(--compare-site 1006538 --compare-site 1002514 --compare-site 1003044)
python3 -I -B tools/decision_checks/check.py texas |
  python3 -I -B tools/decision_checks/check.py texas-review --report - "${proposed[@]}" |
  jq '.result.review | {selected, balance_basis, proposal}'
```

At zero stress the proposed sites touch 26 pairs and the selected sites touch 60. They have
22 pairs in common, even when they reach a pair from different ends. `proposed_only` lists
the four pairs you would give up by switching to the selected sites. `selected_only` lists
the 38 you would gain. The other 108 pairs stay untouched. A review can flag a discrepancy
without resolving it. `fixed_sites_by_stress` holds both lists fixed across all four widths.
Change `--method` or `--stress-pct` to choose a different comparison.

Use the same arguments on `texas-source` for the unrounded disposal series and its eight-month
extension. The saved join uses cumulative metric tons rounded to whole tons. The site IDs
agree in this example, but individual lead bounds can differ by a short ton.

On a [checked queue](#review-texas-discrepancies-beside-the-ranked-queue), add the same
arguments to `contradictions --queue FILE --report FILE`. Compare `.result.texas_review.linked_tasks`
with `.result.texas_review.review.proposal.linked_tasks`. Both lists include the mandatory
checks and preserve the original task ranks. Neither list changes a priority or assigns a
monetary value to a pair.

### Does a $38 lift pay for the extra trip?

Run the [synthetic two-account day](tests/e2e/bd-239/insertion.py). Both accounts share an address.
The truck holds 9 short tons and 32 cubic yards. Keep the mandatory pickup on the route in both
comparisons. The lift adds 0.150 st, five minutes of paid work and $9 in external disposal cost.

```bash
for day in fit detour heavy early volume transfer; do
  python3 -I -B tests/e2e/bd-239/insertion.py "$day" |
    jq '{decision, delta_minutes, display_usd, orders: [.routes[] | {order, minutes, code}]}'
done
bash tests/e2e/bd-239/run.sh --reference-only
python3 -I -B tests/e2e/bd-239/replay.py --registration
bash tests/e2e/bd-239/run.sh
```

With 8.850 st already scheduled, the lift earns $19.8333. With 8.851 st it forces a second
dump and loses $62.6667. A 09:39 gate close prevents either order from unloading on time.
`early --require-lift` returns FWASTE-REF-815 and exit 7. The mandatory route remains feasible.
The two controls change only body volume or the internal transfer price.

Open the lift example in a local [site build](web/). Move the mandatory
load from 8.850 to 8.851 st. The extra 0.001 st matters because a full truck has to
unload before it can take the lift. Compare the extra paid minutes with the time left
before the gate closes. The internal transfer price cancels when measuring contribution
for the business as a whole.

The browser and the [Rust schedule test](crates/fwaste-core/tests/commercial_day.rs)
use the [same trip calculation](crates/fwaste-core/src/route.rs). The native replay
also checks [471 variations](tests/e2e/bd-239/variations.py) against an independent
enumeration. These include the minute on either side of a gate change and loads
one thousandth of a short ton apart.

The reference emits six ordered steps. `--registration` prints the proposed seven-step
`e2e:bd-239` run, including the expected refusal. The full run needs Rust for step seven.
It replays all 20 feasible alternatives in separate journals, including those the hauler
would decline. They are mutually exclusive days. Each ticket weighs the whole truckload.
Only a recorded placement in cell 1 earns a debit. The test retries the service and debit
occurrences, checks the original receipts against an exported journal and compares every
unload in order with the reference. Neither run authorizes service or shows that a customer paid.

The [Rust replay check](crates/fwaste-verify/src/e2e/scenarios/paid_stop.rs) uses the
fixed terms in §57.65 to check all five routes for each day, including the first leg
that fails. It checks the time, gross and tare, cell debit, fee and contribution before
comparing the final journal counts and loads with the six responses. The runner does
this before signing. To inspect the same material locally, keep the original outputs
in a fresh private directory and run the [replay example](crates/fwaste-verify/examples/replay_steps.rs).

```bash
capture=$(mktemp -d)
steps=$(mktemp)
run_id="paid-stop-$(date -u +%Y%m%dT%H%M%SZ)"
FWASTE_E2E_CAPTURE="$capture" FWASTE_E2E_RUN_ID="$run_id" bash tests/e2e/bd-239/run.sh > "$steps"
replay_steps e2e:bd-239 "$run_id" "$capture" < "$steps"
```

The [gate-opening test](tests/e2e/bd-239/test_insertion.py) uses the heavier load, a $120
lift, a 15-minute detour, a 09:55 close and a 10:15 return deadline. With the lift first,
the truck reaches the scale at 08:50. Opening at 08:49 saves a minute only on the route
without the lift, so the lift loses $0.8333. At 08:50 it earns $1. At 08:51 the last
unload finishes one minute too late.

### When does queueing change the cheaper trip?

In the home page’s transfer example, start with a 45-minute direct round trip,
one bay and twenty trucks arriving at 08:59. Each unload takes 90 seconds.

| View of the same hour | Mean wait | Cheaper trip |
|---|---:|---|
| Hourly count, spread uniformly | 0 min | Transfer by $1.71/st |
| Counts in five-minute intervals | 12.50 min | Direct |
| Individual arrivals | 14.25 min | Direct by $1.02/st |

The last truck clears at 09:29. Move **Arrival window** to 60 minutes to space
the trucks three minutes apart. Now the queue drains between arrivals. Try a
second bay, then reduce **Intake left for this truck** to 9 st. The 10 st load
must be held or diverted. That answer carries FWASTE-REF-845 and no prices.

Save the example as `transfer.json`. From the repository root, run

```bash
python3 -I -B tools/decision_checks/check.py transfer --report transfer.json |
  jq '.result | {grouped, recorded, same_arrivals_by_bay_count, arrivals_every_three_minutes}'
```

The [offline reader](tools/decision_checks/transfer.py) reconstructs the twenty waits
and rechecks the original prices before comparing one, two and three bays. A changed
answer fails with FWASTE-REF-531. Truck time is a gross cost in this simulation.
Estimating cash savings would require local schedules, payroll and haul contracts.

### Price a lifetime measurement for an offer

The offline calculation accepts the same profile as `fwaste quote special`. Start with the
[J2 example](tests/e2e/gate-decide-01-m0-arm/e124.json), which uses the test determination from the
Rust integration test. Use only approved inputs for other profiles.

```bash
profile=tests/e2e/gate-decide-01-m0-arm/e124.json
python3 -I tools/decision_checks/check.py measurement --profile "$profile" |
  jq '.result | {separating_cuts, ambiguous_years, one_year_error: .bounded_error["1"]}'
```

For J2, knowing whether remaining life exceeds 13 years separates the signs of net present value
on the integer grid. A reading accurate to one year leaves up to $888,100.11 of worst-case regret.
At 0.35–0.45 st/cy, even perfect lifetime information leaves years 12–15 ambiguous because the
observation says nothing about density. These amounts measure deterministic regret in present dollars.

Each cut or error radius shows residual regret and the reduction from doing nothing, rounded
outward in cents. `max_fee_cents` is the largest whole-cent **total** measurement cost that still
strictly reduces worst-case loss. A null value means even a free observation cannot improve that
bound. Repeating the identical report adds no information. The diagnostic issues no action.

To examine a particular reading, supply its maximum absolute error in whole years. For example,
a 14-year reading with a one-year error leaves 13–15 years feasible. At the example price the
net present value still crosses zero. Inspect the loss on each side before relying on the reading.

```bash
python3 -I -B tools/decision_checks/check.py measurement --profile "$profile" \
  --reading-years 14 --error-years 1 | jq '.result.observation'
bash tests/e2e/bd-235/run.sh
```

Only the observation fields use the narrowed years. They retain the full AUF interval.
An empty intersection returns both intervals and `FWASTE-REF-904` (exit 4). The first
nonnegative price includes break-even under Appendix D. The first strictly positive price
is the counter needed to promise a gain. They differ by a cent when equality lands on a cent.

With a built `fwaste`, use the same file for both commands to compare a simulation quote.

```bash
fwaste quote special --profile "$profile" |
  python3 -I tools/decision_checks/check.py measurement --profile "$profile" --quote -
```

Both inputs are limited to 64 KiB each. For a current quote the reader recomputes the verdict,
offer and displaced values, airspace, annuity factor, net values and three price boundaries.
It checks the no-claim flags and whether the proposed survey and counter follow from those
inputs. At zero discount in J2, $85.00/st is a tie. A counter promising a gain there fails
with `FWASTE-REF-531` (exit 8). The first strictly positive price is $85.01/st.
An older one-price comparison checks its single price as a strict counter and checks the
shape of the human actions. Use a current quote to check the wording too.

Use `quote special --plan` to bind a file, including the determination reference. The reader
checks the exact bytes against the plan and rejects effects, admissions and commit authority.
Even a trailing newline changes the digest. An ordinary file quote without a plan carries
the economic inputs but no digest of the original file. These checks do not authenticate
the author, certify λ or validate approvals.

### Reopen the quote on another machine

From a private directory containing the approved profile, use its local filename.
For the [installed example](#try-the-installed-cli-from-any-directory), run

```bash
fwaste quote special --profile 'reviewed offer.json' --portable --plan |
  jq '{pin: .result.plan.read_pin, reopen: .next_actions[0].argv}'
```

Keep the original command separately from the offer. Give the second reader the
unchanged profile under the same name. Run the printed arguments from the new
directory. The read preserves the effective time, annual volume and caller. A
missing profile gives exit 5. Different bytes can give exit 8 even if the price
still agrees. A withdrawn approval still stops the quote.

Use a local filename for any required mandate. Each reader supplies their own
authorized copy and needs current access. The command conveys no credentials
or permission to accept the waste.

### Compare the years of lost contribution

An offer can crowd out existing business before the last year of a landfill’s life.
Use `--annual-cy` to specify how much placed space existing customers would use per
reporting year. Check the result against the original profile at the same valuation date.

```bash
profile=tests/e2e/gate-decide-01-m0-arm/e124.json
cut=2026-12-02T00:00:00Z
fwaste --as-of "$cut" quote special --profile "$profile" --annual-cy 1000000 |
  python3 -I -B tools/decision_checks/check.py measurement --profile "$profile" \
    --annual-cy 1000000 --as-of "$cut" --quote - | jq '.result.timing'
```

At eight years of remaining life, the baseline has eight million cubic yards left.
Taking the offer displaces existing volume in years seven and eight. Charging each
loss at year end gives a net present loss of about $7.21 million. Moving the same
losses to the last year understates it by about $326,000. At 20 years the losses
move to years 19 and 20 and the annual calculation shows a gain of about $5.92 million.

The annual calculation gives the offer priority, assumes constant incumbent flow,
and allows no extra capacity. It checks the endpoints of the profile’s life and
density ranges. For this profile, 312,500 cy/year just accommodates the scheduled
deliveries at the short life. At 312,499 the fifth delivery needs four more cubic
yards than are available. The comparison stops with FWASTE-REF-302.

The original quote keeps its one-date decision. Review the schedule separately
before relying on the sign. Neither calculation certifies the displacement price
or authorizes a load.

### Check an offer from the calculator

Set the price, packing density and remaining life on the home page. **Open the calculator**
and **Share this offer** carry those terms to the full calculator. The link contains the
assumptions. Share it only with someone allowed to see them. After the last edit, choose
**Save profile** and **Save answer**. Keep both downloads outside the repository and use the
filenames your browser assigned. From the project root, run

```bash
profile="$HOME/Downloads/my-offer.json"
quote="$HOME/Downloads/my-quote.json"
fwaste-verify envelope "$quote"
fwaste quote special --profile "$profile" --as-of "$(jq -r .as_of "$quote")" --json
python3 -I -B tools/decision_checks/check.py measurement --profile "$profile" --quote "$quote"
```

The first command checks the saved envelope. The second runs the profile at the displayed
time. The third compares a successful quote with a separate calculation. With **Waste approval
on file** off, the answer is a refusal. The CLI and the measurement reader return
`FWASTE-REF-808` (exit 3) without a price. Neither the switch nor a download grants approval.

The [quote card](crates/fwaste-cli/src/special.rs) reports three whole-cent boundaries per short ton.

| Field | Meaning | J2 at zero discount | J2 at 7% |
|---|---|---:|---:|
| `never_accept_at_or_below_per_st` | Highest positive price that still loses in the best case, or `null` if none exists | $84.99 | $30.21 |
| `robust_accept_price_per_st` | First price at which the worst case is nonnegative, including a tie | $85.00 | $61.78 |
| `first_profitable_price_per_st` | First price that earns a gain in the worst case | $85.01 | $61.78 |

Use the last field to make a counter that promises a gain under the supplied assumptions. A displayed
break-even year is approximate. Requote with the supported bounds before relying on a measurement.
For a one-year offer at $85/st, the $80 contribution per ton at 0.40 st/cy exactly
matches $32/cy when both cash flows occur in year one. This remains true at a tiny
positive discount rate. A positive value smaller than one cent can print as $0.00 to
$0.01. It still counts as a gain. Only an exact tie has both ends at $0.00.

For the same one-year offer at $85.01/st, suppose the load is 107 tons and the
rate is 7%. The extra cent earns $1.07 in year one, worth exactly $1.00 today.
Both ends of the net present value interval are $1.00. At $84.99/st both are
−$1.00. The [pricing sweep](tests/e2e/bd-238/sweep.py) checks cases like these
with exact fractions. It also checks that a break-even life of exactly 0.125 years
displays as 0.12 and 0.375 displays as 0.38, using ties to even.

Older binaries can label the tie as profitable. BD-238 compares both consumers with an exact
rational reference. It checks the price at the boundary and one cent below it, including
cases where the displayed break-even year rounds to an endpoint.

```bash
bash tests/e2e/bd-238/run.sh
```

The script checks the browser module against the checkout, the pinned WASI toolchain and
the module's own build identifier. If missing or stale, it builds the engine with Bun,
Binaryen and the remote Rust worker. All 37 browser calls must use those same bytes.
`run.sh --wasm` checks only the browser and requires a current build. The full run also
checks the original 37 CLI responses. Only the timestamp can differ, and the native call
must use the requested cutoff. A malformed zero displacement gets a correction at exit 2.
An unapproved profile gets REF-808 at exit 3. Neither response can issue a card or receipt.

To challenge the actual outputs, keep a private copy outside the repository for this run.
The test changes one side at a time and checks that a fresh digest cannot conceal a change.

```bash
capture=$(mktemp -d)
steps=$(mktemp)
run_id="quote-$(date -u +%Y%m%dT%H%M%SZ)"
FWASTE_E2E_CAPTURE="$capture" FWASTE_E2E_RUN_ID="$run_id" bash tests/e2e/bd-238/run.sh > "$steps"
python3 -I -B tests/e2e/bd-238/test_captures.py "$capture" "$run_id" < "$steps"
```

The [Rust replay example](crates/fwaste-verify/examples/replay_steps.rs) reads the same files.
With the example binary on your path, run
`replay_steps e2e:bd-238 "$run_id" "$capture" < "$steps"`. It checks the compiled inventory
and the original responses without a signing key. It checks the term, discount rate,
density, costs and displacement for each offer. The [offline calculation](crates/fwaste-verify/src/e2e/scenarios/quotes/amounts.rs)
also checks the annuity, airspace, displaced contribution, offer and both net values.
It searches the price grid for all three boundaries. To check each displayed break-even
year, it bounds the discount over half a hundredth of a year by raising it to the 200th
power. This also checks thresholds outside the proposed range of remaining lives.
Two matching quotes for the wrong offer fail this check. For a broader pricing sweep, run
`python3 -I -B tests/e2e/bd-238/sweep.py` against a current browser module.

### Check the amounts on a quote

Save the whole response and run both checks against the same profile.

```bash
profile=tests/e2e/gate-decide-01-m0-arm/e124.json
quote=$(mktemp)
fwaste quote special --profile "$profile" --plan --json > "$quote"
fwaste-verify envelope "$quote"
jq '.result.quantity_claims.derived.values["/first_profitable_price_per_st"]' "$quote"
python3 -I tools/decision_checks/check.py measurement --profile "$profile" --quote "$quote"
```

Each key in a claim's `values` is a JSON Pointer into `result`. For the J2 counter,
the corresponding amount is `61.78`, the quantum is `0.01` and the unit is `USD/st`.
The quantum records the last displayed place. It says nothing about the accuracy of
a site measurement. The `inputs` group records profile assumptions, `derived` covers
the interval calculations and prices, and `display` appears only for rounded break-even
years. The decision uses the signs at the endpoints.

`fwaste-verify envelope` checks the displayed quantities, units, bases, evidence and
knowledge states together. The Python comparison recomputes the economics from the
profile. Neither check authenticates a determination or authorizes execution.

### Compare measurements before seeing the results

Use the [example instruments](tests/e2e/bd-236/instruments.json) with the J2 profile to compare
doing nothing, buying one reading and buying a pair. The example prices a hypothetical survey,
scale calibration and composition audit. It grants no authority to purchase or accept waste.

```bash
profile=tests/e2e/gate-decide-01-m0-arm/e124.json
python3 -I -B tools/decision_checks/check.py measurement --profile "$profile" \
  --measurements tests/e2e/bd-236/instruments.json |
  jq '.result.measurements | {states, excluded, unavailable, budgets}'
bash tests/e2e/bd-236/run.sh
```

The survey reports remaining years plus a common integer bias from −6 to 6. Calibration
reports that same bias. Each reading alone can leave the full loss unresolved. With two
readings, subtracting the bias gives the lifetime. At fixed AUF the pair reduces the worst
loss from about $6.064 million to its $2,000 cost. These are modeled bounds across 169
possible states. They give no estimate of expected savings or performance on held-out data.

For a different offer, bind the scenario to the exact profile bytes using the `profile_sha256`
returned by the profile command. Supply costs in present cents as strings, including delay
and disruption. A candidate must have `authorized` set to true in the scenario and be
available at `as_of`, inclusive of its start and exclusive of its expiry. A saved quote must
have the same valuation time. Use `--reading-years` separately after observing a reading.

For uncertain AUF, a composition report needs an explicit split. For example, with a
0.35–0.45 st/cy profile, add the following top-level field to the scenario.

```json
"auf_band": {"cut_st_per_cy": "0.40", "survey_shift_above_years": "3"}
```

The audit reports 0 at or below the cut and 1 above. The example assumes the survey reads
three years higher in the upper band. The calculation retains all AUF values within each band.
Both relationships are scenario assumptions. Identical instruments share the same reading.

`alternatives` shows every eligible subset, its worst report and the net reduction after costs.
The search compares exact payoffs, even when they differ by a fraction of a cent. It breaks
ties by fewer readings, then ID. Replay reconstructs the values in a common integer unit
before rounding the displayed bounds outwards to cents. The search allows
eight candidates, two purchases, 1,024 joint states and 1,024 report cells across subsets.
If it reaches a limit or exceeds 100 ms, the original quote analysis remains available and
`measurements.unavailable` replaces the choices. The unpinned command exits 0 in this case.
Check for `unavailable` before using a budget row.

To reproduce a timeout, add `--measurement-ms 0` to the example with `--measurements`.
Omit the option to restore 100 ms. With `--expected-sha256`, an incomplete search exits 8
with `FWASTE-REF-531` and preserves the quote. Even the digest of that incomplete result
cannot verify a comparison. A completed comparison with a different digest exits 8 with
`FWASTE-REF-530`.

### Check a saved comparison and interpret readings

Use `--report` to check a saved comparison before interpreting a survey or calibration.
The example pipes the original comparison into a second calculation. To replay a file,
replace `--report -` with its path and run only the second command with the same inputs.
If the comparison used `--quote`, supply that same quote on both commands.

```bash
profile=tests/e2e/gate-decide-01-m0-arm/e124.json
instruments=tests/e2e/bd-236/instruments.json
python3 -I -B tools/decision_checks/check.py measurement --profile "$profile" --measurements "$instruments" |
  python3 -I -B tools/decision_checks/check.py measurement --profile "$profile" --measurements "$instruments" \
    --report - --observed survey=15 --observed scale=1 |
  jq '.result.measurement_review | {states, subsets, cells, conditional}'
```

The reader works backward from each possible report to the years and biases that could
produce it. It checks all seven subsets, including no purchase, and reconstructs 247
report cells from 169 states. It checks the saved counts, worst reports, costs, losses and
budget choices. Pinned comparisons also run this check. Both calculations share the quote
and scenario readers. The results are diagnostic and confer no purchase or acceptance authority.

Omit both `--observed` flags to check the comparison alone. Supply up to two eligible
instrument IDs to inspect a particular report. In J2, survey 15 minus calibration 1 gives
14 years and a positive net present value of about $888,100. At 0.35–0.45 st/cy with
the upper-band shift of three years, the same readings allow 14 years in the lower band
or 11 in the upper band. Net present value can now range from a loss of about $2.60
million to a gain of $888,100. `conditional.ranges` keeps the two cases separate. A survey
fixes `life_plus_bias_years` within a band, so the year and bias ranges cannot vary
independently. `infimum_attained` tells you whether the exact lower net value is possible
before rounding to cents. Observations leave the original budget comparison unchanged.

The same `conditional` object gives three prices in cents per short ton. For the
readings above, compare the price of the job with these limits.

| Feasible years and density | Last cent losing money throughout | First cent with no loss | First cent with a strictly positive lower bound |
|---|---:|---:|---:|
| 14 years at 0.40 st/cy | $42.83 | $42.84 | $42.84 |
| 14 years at 0.35–0.40 or 11 years above 0.40 through 0.45 | $42.83 | $51.35 | $51.35 |

The original J2 quote still shows $61.78 for the full 8–20 year range at 0.40 st/cy.
The conditional check prices the feasible combinations together. Pairing 11 years
with 0.35 st/cy would overstate the price needed to cover the risk.
`last_strictly_negative_price_cents_per_st` is null when no positive cent loses
money in every case.

At zero discount, suppose an audit establishes that AUF is strictly above
0.40 st/cy. At $85.00 every feasible case earns something, but the margin
can be arbitrarily small. `first_nonnegative_price_cents_per_st` is 8500,
`tie_possible_at_first_nonnegative_price` is false and
`first_strictly_positive_price_cents_per_st` is 8501. That last price
guarantees a positive lower bound. No price authorizes acceptance.

A conflicting pair exits 4 with `FWASTE-REF-904` and shows the supplied readings and
the feasible reports. A changed or incomplete comparison, an input mismatch or a review
that runs out of time exits 8 with `FWASTE-REF-531`. The saved comparison may be up to
512 KiB. Its digest identifies the reviewed bytes. Instrument authenticity requires separate evidence.

### Select a gate run in advance

Ask the independent runner for a plan. Use its private registration and a full commit ID.
Planning inspects a fresh checkout and the toolchain. It runs no registered command and
issues no signed record. This example assumes a runner home, a separate trusted public
policy file and an empty destination for the record.

```bash
gate=GATE-VERIFY-01
commit=$(git rev-parse HEAD)
fwaste-gaterun gate "$gate" --home "$runner_home" --commit "$commit" --plan
```

For a gate with several rows, use the arm named in the task. For example, a runner
registered for the M0 source-rights checks accepts the following pair.

```bash
fwaste-gaterun gate GATE-TWIN-09 --arm m0-arm --home "$runner_home" --commit "$commit" --plan
# Review the returned plan and set approved to its plan_digest.
fwaste-gaterun gate GATE-TWIN-09 --arm m0-arm --home "$runner_home" --commit "$commit" \
  --candidate "${approved:?}" --out "${record_dir:?}"
```

The runner keeps one command per ID. It reports `result.arm` for a named row even if
you omit the selector. `--arm` checks the registered class, rung and milestone before
launch. It never changes the approved arguments or the candidate digest. A different arm,
a duplicate selector or a selector on a gate without arms returns exit 2. The M1 identity
check needs its own registration and approval. Its record cannot close the M0 rights task.

Check the toolchain and `result.dependency_locks` before approving the candidate. The runner
always reads `Cargo.lock`. It also reads the Cargo locks for `ingest/`, `mcp/` and `oracle/`,
the qualification matrix `franken-stack.lock` and the site's `web/bun.lock` when present.
Each workspace manifest needs its lock, including `web/package.json`. The runner checks
all of them even when the selected command uses only one workspace. A change to tracked
source or a staged edit during the run also stops publication. Untracked build output
can remain in the scratch checkout.

For each lock, hash its exact bytes with the prefix `fwaste\0<kind>\0v1\0`. Use `cargo_lock`
for every Cargo lock, `stack_lock` for the qualification matrix and `bun_lock` for Bun.
For a checkout with just the root lock, `result.candidate.closure` keeps that digest.
Otherwise it hashes the canonical JSON object in `result.dependency_locks` with kind
`gate_dependency_locks`. Two identical locks at different paths count separately.

Review each
path and digest in `result.input_files`. Compare `result.key` with the trusted public key
and `result.registration` with the reviewed command file's digest. For that digest, prefix
the file's exact bytes with `fwaste\0gate_commands\0v1\0` (each `\0` is one NUL), then
take SHA-256. Keep the approved `plan_digest` separately as `approved`. The runner
binds the ordered input paths even when two files have identical bytes. A change to another
entry in the same command file also requires a fresh plan.

```bash
fwaste-gaterun gate "$gate" --home "$runner_home" --commit "$commit" \
  --candidate "$approved" --out "$record_dir"
fwaste-verify record "$record_dir" --gate "$gate" --checkout "$commit" \
  --trust "$trust_file" --candidate "$approved"
```

A mismatch before launch exits 7 with `FWASTE-REF-539`. Offline, a valid signature on a
different candidate exits 8 with `FWASTE-REF-536`. The signed record also covers time,
log and outcome. Check `result.counts` even after verification succeeds. An authentic
failure verifies and earns no credit. Without `--candidate` the verifier checks the gate,
checkout, registration in the trust file, signature and log without that extra comparison.
Individual KA, e2e and monitor runs accept the same options. A KA matrix has multiple runs.

### Check a milestone against your selection

Keep the successful JSON replies from `fwaste-verify record --candidate` separately
from the record directory. For every whole gate due at the milestone, including early
exits, put exactly one reply on one line in `chosen.jsonl`. Keep the full record history,
including failures, in `$records`. Run either reader with the same selection.

```bash
fwaste-verify gates --milestone M0 --records "$records" --trust "$trust_file" --selected chosen.jsonl
fwaste gate status --milestone M0 --records "$records" --trust "$trust_file" --selected chosen.jsonl
```

The replies select runs. The verifier checks each record against the public policy
and reconstructs the reply from the authenticated result. Even a repeat on the same
build has its own record ID. Inspect `result.selection` and `result.closable`. Exit 8
with `FWASTE-REF-536` keeps the diagnostic report when a selected pass is missing,
stale, outside the milestone or incompatible with the other passes. A damaged history
also prevents acceptance. The directory cannot reveal an omitted failure.

### Compare the installed readers before an M0 review

Start with all 22 approved whole-gate replies, including the early GATE-DATA-03
exit. Obtain the expected checkout and both file digests independently. Each
digest is `sha256:` followed by the 64 lowercase hex digits for the exact file
bytes, including the last newline of `chosen.jsonl`. Use a directory containing
the two installed binaries and a new private work path outside this checkout.
The comparison needs Bash, GNU timeout and Python 3.11 or newer.

```bash
bash tests/e2e/bd-201/run.sh --installed "$bin" --records "$records" \
  --trust "$trust_file" --trust-pin "$policy_digest" \
  --selected chosen.jsonl --selected-pin "$selection_digest" \
  --checkout "$commit" --as-of "$at" --work "$private/new-comparison"
```

The comparison copies the full history and checks the read command printed by
the installed CLI against the offline result. Both readers must refuse a missing
early exit, a changed approval and a grant that ends at signing. It then repeats
the original read and checks all ten steps against the captured replies. Keep
the copies, `steps.jsonl`, `captures/` and `inspection.json` private. On failure,
inspect the first failed step, check the originals and use a fresh work path.

Success means the readers agree for these inputs. It grants no release authority.
Independent review, sealer isolation, upstream filing and runner qualification
remain separate requirements.

### Replay the day-one capture offline

Keep the original `data/week1/week1-20261201` under the source repository passed to
`--repo`. Mount the retained data read-only there if necessary. Leave it out of Git
and every build sync. The clean checkout supplies the scripts and anchored manifests.
The command reads the archives in place and writes its report and test copies only in
the scratch checkout. The two reports contain the original relative paths.

The independent runner registers this entry in the `commands` array of its private
`commands.json`.

```json
{
  "id": "gate:GATE-DATA-01",
  "gate": "GATE-DATA-01",
  "milestone": "Week 1",
  "class": "cap",
  "rung": "SC",
  "argv": ["bash", "tests/e2e/gate-data-01/bd-000.sh", "week1-20261201"],
  "inputs": ["evidence/bootstrap/BD-000/MANIFEST.sha256", "evidence/bootstrap/BD-000/WARC.sha256"]
}
```

```bash
gate=GATE-DATA-01
commit=$(git rev-parse HEAD)
fwaste-gaterun gate "$gate" --home "$runner_home" --repo . --commit "$commit" --plan
```

Check both manifest digests in `result.input_files`. The December capture has 24 files
and 1,870,584,660 bytes in `result.retained_capture`. Its `sha256` is the ordinary SHA-256
of `WARC.sha256` recorded in `MANIFEST.sha256`. Use [the selected run and offline check](#select-a-gate-run-in-advance)
with this gate and commit. The runner streams every named archive and index before
launch and again before signing. A missing file needs restoration from backup (exit 5).
A different digest, linked file or extra archive stops the run (exit 8). A mid-run
change leaves the log without a signed record. Use a fresh output after restoration.

For a local check, set `FWASTE_WEEK1_SOURCE` to the absolute directory containing
`data/week1` and run `bash tests/e2e/gate-data-01/bd-000.sh week1-20261201`
from a separate checkout. It checks both timestamp tokens and compares the recomputed
JSON report with the anchored copy. This direct check creates no signed record.

### Prove the public import before calibration

For BD-001, install the reviewed native `fwaste-mirror` as
`bin/fwaste-mirror` in the independent runner's private home. Keep that
executable outside the checkout. Add the proposal from the first command
below to the runner's command list, then inspect the plan.

```bash
python3 -I -B tests/e2e/bd-001/registered.py --registration
commit=$(git rev-parse HEAD)
fwaste-gaterun e2e bd-001 --home "$runner_home" --repo "$source_repo" --commit "$commit" --plan
```

Check the last entry in `result.input_files` against the exact executable
using the `gate_input` digest. Check the other inputs against the selected
checkout. The runner selects the public files from the anchored report before
opening archives. Expect 18 files in `result.retained_capture` for this run.
The separate day-one gate still checks all 24. Keep the approved plan digest
in `approved` and use a fresh `record` directory.

```bash
fwaste-gaterun e2e bd-001 --home "$runner_home" --repo "$source_repo" \
  --commit "$commit" --candidate "$approved" --out "$record"
fwaste-verify record "$record" --gate GATE-DATA-02 --checkout "$commit" \
  --trust "$trust_file" --candidate "$approved"
```

The twelve registered steps reconcile the [transport receipt](#reconcile-a-native-mirror-with-the-public-capture),
reopen every snapshot, read the same page at its release and at the end of
the capture, and check refusals. After each damaged import the test opens
the store again and requires zero published snapshots. Only the runner
sees the original envelopes. The public log identifies each response by digest.

For [the closure audit](#check-the-approved-runs-for-a-set-of-tasks), select
`GATE-DATA-01` for BD-000 and `e2e:bd-001` for BD-001. BD-018 requires both this
chain and the ledger gate for BD-015. BD-202 in turn requires `e2e:bd-018`.
All records must refer to one checkout, dependency closure and toolchain.
The two M0 runs on GATE-DATA-02 leave the M1 exit open.

### Check the approved runs for a set of tasks

Keep the approved plan digests outside the runner's output directory. Supply one entry for
each closed task in the export and a distinct plan digest for each check. Name each check
as it appears in the audit, including the arm
for a multi-arm gate and the full ID for a known answer. For example, an export containing
only BD-009 needs both substrate gates. After reviewing and saving the two plans, run

```bash
jq -en --slurpfile q qual-plan.json --slurpfile s safe-plan.json \
  '{"BD-009": {"GATE-SUB-QUAL-01": $q[0].plan_digest,
               "GATE-SUB-SAFE-01": $s[0].plan_digest}}' > approved.json
fwaste-verify beads audit selected.jsonl --records "$records" --trust "$trust_file" --plans approved.json
```

Each check must have a citation that matches its approved run. The verifier recomputes the
candidate digest from the signed body and signer. A later verified run supersedes the old
citation for that command, arm and build. A non-pass at the same second withholds credit.
The result lists the matched records, checkout, dependency lock and toolchain. Check
`plans_checked` to distinguish a selected run from a historical audit.

Include every blocking prerequisite in the export. A closed task loses credit when
a blocker is absent, open, unsupported or part of an unresolved cycle. An epic also
depends on its listed children. A related issue alone has no effect. Trace each
unsupported task back to the first missing check. Selected audits also enforce
the prerequisites of reviewed scenarios if a tracker link goes missing.

With `--plans`, a bootstrap bundle cannot substitute for a record. A missing check or
different build gives REF-537. An invalid plan file exits 2. Selection cannot recover an
omitted failure. For tasks that still depend on prose, it can miss an omitted requirement. Try the signed test
cases with `bash tests/e2e/gate-verify-02/bd-022.sh`. Append `--registration` to inspect the
seven expected commands and outcomes before running them. The test compares both orders of
the two citations and checks why each negative case failed. It also rewrites nine responses,
recomputes their hashes and requires rejection. To repeat that check without a new build,
use the original seven-line log and the private capture directory from the same run.

```bash
python3 -I -B tests/e2e/gate-verify-02/test_audit.py "$capture" < steps.jsonl
```

### Audit a quote, a paid stop or a ticket trace

Run `fwaste-verify plan check` to see which §57.22 tasks have a command and which still
need a step list. For BD-239, use `fwaste-gaterun e2e bd-239 --plan` with the runner home
and commit as above. Review the six route comparisons and the custody step. If
`result.scenario_mismatch` is present, correct the registration and plan again. The runner
refuses an incomplete paid-stop run with REF-539 whether or not a digest was supplied.

For the audit, include each prerequisite as its own closed task with its own record
citation in the selected export. The three plans for BD-239 must use the same checkout,
lock and toolchain. Use the digests saved before execution.

```bash
jq -en --slurpfile c core-plan.json --slurpfile l ledger-plan.json --slurpfile p paid-plan.json \
  '{"BD-012":{"GATE-CORE-01":$c[0].plan_digest},
    "BD-015":{"GATE-LEDGER-01":$l[0].plan_digest},
    "BD-239":{"e2e:bd-239":$p[0].plan_digest}}' > paid-approved.json
fwaste-verify beads audit paid.jsonl --records "$records" --trust "$trust_file" --plans paid-approved.json
```

BD-203 starts outside the repository with bare triage. It follows the printed
commands through 31 CLI responses, then checks the nine steps of the ticket
trace. To review the proposed sequence before a local exercise, run

```bash
bash tests/e2e/bd-203/run.sh --registration | jq '{id, gate, steps: (.steps | length)}'
bash tests/e2e/bd-203/run.sh
```

The [tour](tests/e2e/bd-203/tour.py) checks the one-second triage budget and
uses a fixed date for the quotes. It distinguishes $85.00/st at break-even from
a profitable $85.01/st at zero discount. A synthetic determination in the example
lets the run test the recovery after a refusal. No operator approval is inferred.
To check just the 31 installed commands, run the following from the project root
with `fwaste` on your path. The script extracts W0 into an empty directory. It
checks the installed density table before changing a different material, then
restores the exact original bytes. The pinned conversion must refuse the changed
pack even though the one-cubic-meter answer stayed the same.

```bash
python3 -I -B tests/e2e/bd-203/tour.py --binary "$(command -v fwaste)"
```

For credit, select `e2e:bd-203` under GATE-SCOPE-02. The audit checks the whole
chain of prerequisites, including both GATE-CORE-02 and GATE-CORE-03 for BD-014.
Listing a parent before the child in the export cannot hide a missing record.
A circular set of citations cannot support itself.

For the 74-step BD-238 quote comparison, use `e2e:bd-238` on the M0 arm of
`GATE-DECIDE-01`. Review the proposal with
`python3 -I -B tests/e2e/bd-238/replay.py --registration`. Its two prerequisites are
BD-012 with `GATE-CORE-01` and BD-030 with `GATE-SURF-01`. Each needs its own
approved plan and passing record. A run of only one consumer leaves the task open.

For the nine-step BD-027 trace, keep BD-012 and BD-015, include BD-021 with
`GATE-VERIFY-01` and use `e2e:bd-027` for BD-027. The runner checks the original private
outputs before signing. It matches the journal head to the deterministic run and checks
all three receipts and payloads. The runner and the offline reader both compare the three
card digests with the [reviewed card](crates/fwaste-verify/tests/golden/thin_trace_card.json).
The offline reader checks the signed log against the approved
registration digest, ordered input paths and hashes, checkout, task, run ID, commands,
exits, refusals and recovery actions. A scenario can earn credit only for its own task.
It grants no whole-gate credit. The [signed controls](crates/fwaste-verify/tests/beads_audit/scenarios.rs)
use test keys and synthetic records. Keep the independent run and its trust file separate.

`fwaste-verify record` checks the signed step sequence of a reviewed scenario
even without `--candidate`. A successful E2E log must be UTF-8 and end in a line
feed. On a truncated pass, keep the original record and rerun the command
under a fresh output path. Editing the log invalidates its signature.

Use the plan digest you approved before execution with `--candidate` to check
that you received the intended run. A complete log alone cannot establish that
approval. A failed or pending attempt may have stopped mid-line. You can still
authenticate it and read the diagnosis with `counts: false`.

### Check a registered step sequence

Use the runner's private `commands.json` to select the step list before a run. The M0 control
in [registered.sh](tests/e2e/gate-verify-01/registered.sh) exercises a successful list and a
later-milestone refusal. It needs a reviewed M0 binary on `PATH`. Run the control directly
to check the CLI and Python harness without signing anything.

```bash
FWASTE_E2E_RUN_ID=local-check bash tests/e2e/gate-verify-01/registered.sh
```

The [integration test](crates/fwaste-cli/tests/registered_steps.rs) shows the two expected
rows in `plan()`. An independent operator reviews those expectations and registers them as
the command's ordered `steps` array. Each step needs `bead`, a distinct `step` name, the exact
`command` string, `verb`, `exit_code`, `refusal_codes` and typed `next_actions`. The command
is compared as text. Only the registered top-level `argv` is launched by the runner. A null
`verb` is for successful tools with ordinary text output. A refusal needs its exact code,
exit and action, including the human reason or resolved arguments. A malformed request
that expects a correction without a refusal must explicitly set `"usage_error": true`.
It requires exit 2, a verb, an empty code list and a typed remedy. The response must
have no result, plan digest or receipts. An older registration
without steps stays readable but cannot run an end-to-end command.

Review `result.expected_steps` in `fwaste-gaterun e2e <name> --plan`. Compare the order,
tasks, commands, verbs, exits, refusals and recovery actions with the scenario before
approving its digest. A command named for a task, such as `e2e:bd-239` or
`e2e:bd-017-admit`, must have at least one step for that task. Prerequisites can keep
their own task IDs. The count alone cannot tell you whether the last step checks custody.
Changing a step invalidates the original approval.

The integration names assigned by §57.21 are reserved. Until a particular
step list has been reviewed, a private registration cannot run under that
required name or earn a passing record for it. Give an exploratory command
its own name. An earlier signed attempt can still document a failure.

On a runner invocation, the harness reserves a private file for each step before starting it.
Scripts relaying remote outputs first match the entire sequence to the original bytes,
then create one private file per step without overwriting existing captures.
The runner compares the exact log line, hashes the original stdout and checks the response
against the wire format and refusal catalog. Print only the step lines on a successful run.
Missing or extra steps, reordered output and unannounced refusals fail. The private captures
expire with the scratch checkout. Registration checks cannot establish who controls the runner.

### Inspect saved steps offline

If you retained the original log and private captures under the applicable policy,
use the installed verifier. Supply the original run ID and reviewed scenario name.

```bash
fwaste-verify steps steps.jsonl --run-id "$run_id" --captures "$capture" --scenario e2e:bd-240
```

Add `--log-pin "$pin"` for a separate `sha256:` digest of the exact log, including
newlines. For an unregistered sequence made entirely of response envelopes, use
`--log-pin` alone with the run ID and captures. This checks the frames, statuses
and recovery actions. It cannot certify the command list or the business results.
Check `result.scenario_checked` and `result.log_pin_checked` to tell which checks
ran. Neither mode verifies a runner signature. Use `fwaste-verify record` for that.

Keep the final line feed in `steps.jsonl` and use the original capture directory.
A symbolic link to it fails even if the path ends in `/` or `/.`. If a reviewed
sequence is short or out of order, look up the reported step number in the
registration. The expected exit and refusal code identify which outcome went
missing. Keep the original log intact and repeat the complete exercise in a new
private directory.

### Inspect the active known answers

From the root, use a build worker matching your host for the [selector](crates/xtask/examples/ka_select.rs).
For example, on Apple Silicon with the matching toolchain and Cargo shim, run

```bash
target=aarch64-apple-darwin
timeout -k 10 1800 cargo +1.99.0 build --locked --target "$target" -p xtask --example ka_select -j 1
export PATH="$PWD/target/$target/debug/examples:$PATH"
timeout -k 10 90 ka_select --synthetic KA-WST-01
timeout -k 10 90 ka_select --stream
timeout -k 10 90 ka_select --stream KA-WST-91 1
timeout -k 10 90 ka_select --airspace
timeout -k 10 90 ka_select --airspace KA-WST-05 4
timeout -k 10 90 ka_select --domain
timeout -k 10 90 ka_select --domain KA-WST-25 1
timeout -k 10 90 ka_select --route
timeout -k 10 90 ka_select --route KA-WST-24 1
timeout -k 10 90 ka_select --transfer
timeout -k 10 90 ka_select --transfer KA-WST-49 2
timeout -k 10 90 ka_select --value KA-WST-41 2
timeout -k 10 90 ka_select --value KA-WST-86 1
timeout -k 10 90 ka_select --assignments
```

For all 68 synthetic cases run `ka_select --synthetic`. Sixty-seven agree with the
active answers. The valuation comparison below
explains why case 41 yields exit 8. The failure retains all calculations in
`answers`, including those that passed. Use `ka_select --synthetic KA-WST-05 4`
to request a specific revision. Asking for an inactive revision or sending one of the
seven landfill cases through the synthetic selector gives FWASTE-REF-541.

The three synthetic stream cases check the computed values against the locked revision.
Case 80 accounts separately for 85 short tons of wet stock and 16 short tons of carbon.
Case 81 bills 10 and 12 loose cubic yards at $20 each and refuses both mass conversions.
Case 91 reads 200 ticket rows, finds three billing problems and shows a 4,000 lb shortfall
on March 14. A later correction clears the shortfall. The earlier view still shows it.

The two airspace cases use one year of synthetic inputs. Case 05 revision 4 computes
volume from the mass and waste density, then adds cover and accounts separately for
settlement. Dividing by a rounded factor changes the result. Case 06 takes the same
unrounded rates into the next cell. Compare 600,000 cubic yards with a nine-month lead.

| Volume counted | Years left at the site | Months left in the cell | Time beyond the lead |
|---|---:|---:|---:|
| Waste plus cover | 11.25 | 8.10 | −0.90 months |
| Net apparent change | 12.51 | 9.01 | +0.01 months |
| Waste only | 13.00 | 9.36 | +0.36 months |

The timing remains indeterminate across these definitions. The site total cannot
establish that a particular cell is ready for waste.

Another 37 cases belong to crates that open at M1. Their arithmetic sits in `fwaste-core` until then:
[disposal, surveys and closure](crates/fwaste-core/src/disposal.rs) (07, 08, 16, 17, 19, 39, 67, 71, 72, 75),
[landfill gas and leachate](crates/fwaste-core/src/gas.rs) (09 to 13),
[fleet size, truck life and route removal](crates/fwaste-core/src/collect.rs) (20, 21, 25, 31, 83),
[contracts, markets and the covenant](crates/fwaste-core/src/market.rs) (35, 36, 46 to 48, 51 to 53, 57),
[drivers and shifts](crates/fwaste-core/src/labor.rs) (84),
[billing reviews and savings](crates/fwaste-core/src/recovery.rs) (85, 90) and the
[gym's statistics and traps](crates/fwaste-core/src/gym_math.rs) (68 to 70, 73, 74).

- Case 11 sizes a gas plant while two authorities disagree on the gas. The large plant earns
  $22.65 M on the Clean Air Act's parameters and loses $10.34 M on the inventory's. The small
  one is never more than $10.17 M from the better choice, so it is the pick until the site is measured.
- Cases 51 and 52 raise prices on 1,000 accounts. A 5% rise that loses 6% of them costs $3,600 a year
  if the losses are scattered and earns $216,400 if they empty a route. Average cost says $62,400. The
  plan prints only the results. The costs used here, $60 an account-month and five $220,000 routes, were
  solved from case 51 and give all three of case 52's results exactly.
- Case 57 puts one company's debt at 3.51 times EBITDA under US GAAP, over its 3.40 limit, and at
  3.30 times under IFRS. The contract says which applies.
- Cases 84, 85 and 90 state rules and print no amounts, so their fixtures use made-up ones. In case 84 two
  drivers hold one certificate each. A headcount cannot show that they cover both shifts, because one
  driver might hold both certificates. Matching drivers to shifts can.

- Case 25 has twelve routes of 8.64 hours. Pooled hours say one truck can go. Its two
  neighbors cannot absorb the work, but all eleven remaining routes on the ring can. Two
  separate rings of six cannot.
- Case 83 adds a 40-minute bridge detour. The flow screen still passes, and no assignment
  of the work fits the shift. Passing the screen is never permission to remove a truck:
  that needs a schedule with times and hours of service for every affected route.

The three route cases ask different questions about the same expense.

- Case 22 charges the extra crew time at $110/hour. A $38 lift earns $19.8333
  after five minutes and disposal. At 20 minutes it loses $7.6667. This fixture
  uses metric tons. The [two-account day](#does-a-38-lift-pay-for-the-extra-trip)
  uses short tons.
- Case 23 fills a 28 yd³ body to 7 or 11.2 short tons at the two lower densities.
  At 950 lb/yd³ the 12.5 st legal payload binds first.
- Case 24 prices the extra dump at $82.50 when the lift takes the load over 9 st.
  For a load with a 0.72 st standard deviation the expected extra cost drops
  from $6.84 to $3.01 as the mean falls from 8.9 to 8.0 st. Dividing the dump
  cost across the full payload would assign $1.375 to each 0.15 st lift.

Use `--transfer` for cases 26–29 and 49. Case 26 uses short tons and case 27
uses metric tons. Keep the rate and payload on the same basis. For the peak
in case 28, sixty arrivals spread over the first hour give 15 minutes of mean
delay in a fluid calculation. Individual arrivals at one-minute intervals give
14.75 minutes. The stationary formula needs utilization below 0.85 and a peak
factor below 1.2. The 36-truck/hour control in case 29 reaches 0.90 utilization.
Its 8.4375 minutes is a diagnostic. Using it as a stationary estimate gives FWASTE-REF-152.

The nine `--value` cases cover 04, 40–45, 58 and 86. **Case 41 revision 2
returns exit 8 with FWASTE-REF-531.** The two printed present values differ by
−$4,217,857. The net before rounding is about −$4,217,857.5452, or −$4,217,858
to the nearest dollar. Inspect `answers` for both calculations. A change to a
locked answer requires a new revision and its ruling.

Case 86 limits the transfer path to 100,000 st/year. At demand of 165,000 st,
adding one cubic yard to the operator’s capacity saves $13.975. Removing one
raises cost by $20.80. Without any slack on the last available path, removing
one can leave no feasible allocation. To check the allocations, prices and
changes against SciPy’s HiGHS solver, run the following in an environment with
SciPy installed.

```bash
timeout -k 10 90 ka_select --value KA-WST-86 1 |
  python3 -I -B tests/e2e/gate-air-06/paths.py --check
```

This example holds demand and path costs fixed for one year. Pricing a real
site over its lifetime also requires the timing and cost of future alternatives.

`--assignments` reads the plan, active revisions and verb registry. Each entry gives the
units, module, milestone target and either a runner declaration or the module that still
owes one, where specified. Dates come from §55.1. Eight M2 rows have no named module.
Cases 14, 15 and 50 have no K.5 assignment. The report counts the three accounting
cases, five exact oracles and one refusal per registered verb separately. It checks no
execution evidence. The [seven landfill cases](docs/twin-known-answers.md) still use
their own calculator and the California discrepancy remains open.

### Read an M1 matrix result

`fwaste-gaterun ka run --matrix M1` executes only the commands in the selected runner home.
It reads the plan, KA register and lock, verb registry and scope at the commit recorded by the
commands. Check `result.records` for each outcome. The `passed` and `failed` counts describe
those commands. The `coverage` section compares their IDs with all 80 M1 assignments.

- `missing` lists assignments absent from this registration. `unexpected` lists registrations
  outside M1, even if they passed. `without_runner` lists missing declarations in the source
  register. One case can appear in both `missing` and `without_runner`.
- If every command passes but the lists disagree, the matrix exits 8 with `FWASTE-REF-541`.
  For example, running just cases 80, 81 and 91 can yield three passing records and 77 missing
  cases. Editing locked text or units in place gives `FWASTE-REF-538`. Compare the recorded commit and runner home
  before changing the registration.
- A failed command keeps exit 4. Its signed record remains available, along with any
  `assignment_error`. If the home has no rows for the milestone, the command exits 5.

The accounting cases, exact oracles and per-verb refusals are separate obligations.
The current KA commands cannot establish them. Even a full set of numerical cases would
leave that evidence outstanding. Use `fwaste-verify record` with the operator's trust file
for each record. A matrix report alone cannot establish GATE-SCOPE-03.

For an approved individual run, [select its candidate](#select-a-gate-run-in-advance)
and run the same case with `--candidate`. Use that digest when verifying the individual record.
A matrix runs the registered commands without selecting individual plans. Passing the digest
from an individual plan to a matrix record check gives `FWASTE-REF-536`, even for the same
case and checkout. Keep both records when you need to show coverage and prior approval.

### Check the M0 assignment table and ticket trace

The M0 exercise checks the assignment table and runs one end-to-end trace. It requires no runner
registration. Use a fresh private capture directory.
The reader checks the original matrix bytes against the local register before saving them.

For direct runs of BD-023, BD-025 and BD-027, the shell allows 30 minutes for each Cargo command
plus the configured RCH wait for a worker. It takes the first positive whole number of seconds
up to 86,400 from `RCH_DAEMON_RESPONSE_TIMEOUT_SECS` or `RCH_DAEMON_WAIT_RESPONSE_TIMEOUT_SECS`.
The independent runner still enforces its registered deadline for the complete command.

```bash
set -eu
umask 077
dir=$(mktemp -d "${TMPDIR:?Set a private scratch directory}/assignments.XXXXXXXX")
mkdir "$dir/outputs"
export FWASTE_E2E_RUN_ID="local-$(python3 -I -B -c 'import uuid; print(uuid.uuid4().hex)')"
source tests/e2e/bd-027/cargo_wait.sh
seconds=$(fwaste_trace_cargo_seconds)
FWASTE_E2E_CAPTURE="$dir/outputs" timeout -k 10 "$((2 * seconds + 740))" \
  bash tests/e2e/gate-scope-02/bd-025.sh > "$dir/steps.jsonl"
timeout -k 10 90 ka_select --check-steps "$FWASTE_E2E_RUN_ID" < "$dir/steps.jsonl"
key=$(printf k5_matrix | shasum -a 256 | cut -d' ' -f1)
timeout -k 10 90 python3 -I -B tests/e2e/gate-scope-02/test_matrix.py "$FWASTE_E2E_RUN_ID" < "$dir/outputs/$key"
```

Expect ten steps with the same run ID. The last command challenges the matrix reader with
altered copies of the captured data. These local checks cannot issue a signed gate record.

### Check the ticket-to-receipt trace

Run `bash tests/e2e/bd-027/run.sh` with Node and Python 3.11 or later. The Rust fixture
records the synthetic scale ticket, custody movement, measured load and placement
in the journal. Replay reads those records back from the exported bundle and checks
their dates, receiving cell, ticket and weight before recomputing the debit. The
[wrong-cell control](crates/fwaste-verify/tests/thin_trace.rs) shows why the link
matters. A receipt can accurately reproduce a record that belongs to the wrong cell.

Before a registered run, review the entry produced by
`python3 -I -B tests/e2e/bd-027/check_trace.py --registration`. It derives the
expected steps from the known card and refusal registry before any test runs.
The operator can include it in the runner's `commands` and use
`fwaste-gaterun e2e bd-027` with [advance selection](#select-a-gate-run-in-advance).
The driver checks the eight original Rust outputs against their step digests and
the card against the Node calculation. It also compares the deterministic journal
head with the head verified offline. Only the nine step lines go to the runner log.

For a local transcript, pass the saved stdout as stdin to
`python3 -I -B tests/e2e/bd-027/test_trace.py`. This checks the reader and its
negative controls. A saved transcript alone lacks the private step outputs needed
to run the gate. GATE-SCOPE-02 also requires the KA-to-module matrix.

To exercise the harness against a fresh trace, run the following from the repository root.
It needs the same tools as BD-027 and a prebuilt `ka_select` on `PATH` for the last line.

```bash
set -eu
umask 077
dir=$(mktemp -d "${TMPDIR:?Set a private scratch directory}/harness.XXXXXXXX")
export FWASTE_E2E_RUN_ID="local-$(python3 -I -B -c 'import uuid; print(uuid.uuid4().hex)')"
timeout -k 10 4340 bash tests/e2e/gate-verify-03/bd-023.sh > "$dir/steps.jsonl"
timeout -k 10 90 ka_select --check-steps "$FWASTE_E2E_RUN_ID" < "$dir/steps.jsonl"
```

Expect 40 steps under one run ID. Five controls cover the real CLI and step timeout.
Nine steps include the independent card calculation and bundle replay. The last 26
check the original transcript and 25 alterations. One repeats the first card before
a long tail of unread steps. The checker must return the refusal promptly even when
it stops reading early. A successful replay preserves the digest of all nine lines.
The final refusal's remedy belongs to its own step.
Check the script exit before using the log. A local run cannot authorize closure.

### Check runtime admission

The two BD-017 scripts have different jobs. From a checkout with Python 3.11 or later, run
`bash tests/e2e/gate-sub-stable-01/bd-017.sh` to inspect the stable compiler, both locked
Cargo dependency graphs and the actual binary targets produced by a workspace build.
Run `bash tests/e2e/gate-sub-admit-01/bd-017.sh` to exercise the CLI, retry, lost
acknowledgement, timeout, reaping and lab checks. It verifies five complete Rust test
suites and prints one step whose digest covers the [observed cases](tests/e2e/gate-sub-admit-01/cases.txt).
An empty or filtered Cargo run earns no credit. Running the scripts by hand issues no signed record.

For admission the independent operator reviews this entry for the runner's `commands` array.
The runner already binds the main lockfile. The additional input binds the ingest lockfile.

```json
{
  "id": "e2e:bd-017-admit", "gate": "GATE-SUB-ADMIT-01", "milestone": "M0",
  "class": "cap", "rung": "FI", "timeout_secs": 3800,
  "argv": ["bash", "tests/e2e/gate-sub-admit-01/bd-017.sh"],
  "inputs": ["ingest/Cargo.lock"],
  "steps": [{
    "bead": "BD-017", "step": "runtime-tests", "verb": null, "exit_code": 0,
    "command": "python3 -I tests/e2e/gate-sub-admit-01/admission.py",
    "refusal_codes": [], "next_actions": []
  }]
}
```

Use the [advance selection procedure](#select-a-gate-run-in-advance) with
`fwaste-gaterun e2e bd-017-admit`. Keep the trust file and signed output outside the
clean source checkout. Verify with a prebuilt `xtask` from the selected revision.

```bash
xtask check-stack-use --root "$checkout_dir" --record "$record_dir" \
  --trust "$trust_file" --candidate "$approved"
```

The checker recomputes both lock digests, the input manifest and the required test digest.
It checks the signed step's command, gate, run ID, bead and outcome. The static checks still
have to pass on that checkout. A signed failed run leaves the four execution conditions
unproven. A mismatched run or changed source exits 8 with `FWASTE-REF-536`.

### Rebuild the task graph

The plan governs and the beads are compiled from it, so change the plan, never a bead by hand:

```bash
# 1. edit planning/plan_parts/ (or add a planning/plan_tools/editNN.py script), then rebuild the plan
python3 planning/plan_tools/assemble.py
python3 planning/plan_tools/check12.py           # §57 bead table: rows, dependencies, gates

# 2. recompile the beads and check that every definition reaches a bead
cd planning/beads_gen
python3 gen.py
python3 coverage.py --self-test                  # check gate owners and reject corrupted graphs in memory
python3 load.py                                  # only when §57 gained new BD rows
python3 sync.py                                  # push changed bodies and dependencies into br
br sync --flush-only
python3 coverage.py --live --self-test           # compare br and its export to the generated records and links
br dep cycles
```

Run `python3 -I -B test_sync.py` in `planning/beads_gen` to exercise competing edits, failed replacements,
stale caches and swapped issue IDs in isolated trackers. Both scripts verify mapped IDs and parents.
Sync checks every managed field against the plan and its last synced value before writing. It requires
`br update --if-unchanged` and keeps existing blockers until it verifies their replacements in `br`.
If a write fails, inspect the reported issue and reconcile changes with the plan before rerunning sync
and the live check. Earlier writes may already have succeeded.

### Build the website

[franken-waste.com](https://franken-waste.com) is generated from `web/` with Bun. Its twins, calculators, ticket month,
unit conversions, price map and ledger checks run [`site_engine.rs`](crates/fwaste-verify/examples/site_engine.rs), an
example target that calls the CLI's and the verifier's own source, compiled to WebAssembly. The build runs the same
engine for the answers a page shows before any script loads. Verbs, gates and refusals are counted from the registries,
and the tests compare the ranked decisions and worked answers on the page with the plan and `registries/ka.toml`.

Four digital twins run on real sites. [`twin.rs`](crates/fwaste-verify/examples/site_engine/twin.rs) puts the studies in
`tools/decision_checks` into Rust, and [`twin.test.ts`](web/src/twin.test.ts) checks the compiled engine against numbers
those Python calculators gave ([`twin.reference.json`](web/src/twin.reference.json)):

| Twin | What it runs | Data |
|---|---|---|
| Storm | A year of hours (8,760, or 8,784 in 2024) of rain, runoff, drainage, pumping, treatment and haulage for a cell you can drag | The landfill from EPA GHGRP subpart HH or TT, EPA LMOP, RCRA, or the states' lists in EPA's Disaster Debris Recovery Tool; USGS 3DEP elevation; NOAA daily rain for 2025, or 2024 where no gauge within 25 km has all of 2025, or else 2025 from the nClimGrid-Daily cell over the landfill, or outside that grid from NASA's Daymet |
| Space | Each year's waste as placed and as it settles, to the month the design is full | EPA GHGRP subpart HH |
| Gas | EPA's equation HH-1 for every buried year, beside the figure the operator filed | EPA GHGRP subpart HH |
| Lidar | The volume that changed between two flights, inside a box you draw | USGS 3DEP point clouds |

```bash
cd web
bun install --frozen-lockfile
bun run wasm      # compile the engine on a remote worker; needed once, and after any change to the Rust it calls
bun run physics   # build from FrankenSim, or use the verified machine files described below instead
FWASTE_RELEASE=1 bun src/engines.ts  # check local engine records without building pages or publishing
bun run build     # write out/, index the plan for search and check every link and share card
bun run test      # types, the engine's and the twins' known answers, and the figures quoted from the plan and registries
bun run smoke     # drive the built site in Chrome; add a URL to check a deployment
bun run stills    # redraw every scene's first frame and every share card from the built site
bun run deploy    # build, draw the section cards, test and publish with wrangler
```

The decision engine's build record names the source revision, toolchain, WASI target and optimizer.
Both `engine/engine.json` and the local site check include the ordered Cargo arguments in `profile`.
`bun run wasm` hashes the input paths and bytes, target, toolchain and Cargo release settings
before submitting the job. It uses the pinned nightly's `-Ztrim-paths` to keep the worker's
local paths out of the public module. The builder and release check also scan the bytes for
home directories and compiler and cache paths. Rebuild older modules with `bun run wasm`.
It sends the digest to the compiler and asks the optimized module for it before replacing the previous
engine. A stale target file or a source edit during the build stops the replacement. A release repeats
the module check and compares the source bytes with the recorded commit. Later unrelated commits are fine.
The digest catches a crossed build. It cannot attest to the remote worker.

On a busy fleet, `RCH_DAEMON_WAIT_RESPONSE_TIMEOUT_SECS=3600 bun run wasm` allows an hour in the queue
in addition to the compiler timeout. A positive `RCH_DAEMON_RESPONSE_TIMEOUT_SECS` takes precedence.

#### Restore the machine without a sibling checkout

From `web/`, put the selected machine into a checkout that has no `landfill.*` files. The decision
engine can already be in `engine/`. For an archived set, point `PAIR` at the directory containing
`landfill.js`, `landfill.wasm` and `landfill.json`.

```bash
bun src/engines.ts restore-landfill "$PAIR"
FWASTE_RELEASE=1 bun src/engines.ts
```

Alternatively, set `RAW` to the retained December 22 Cargo output `fs_landfill.wasm` (SHA-256
`b01a38c96018d08910ab86dfb3864f45c8d260b8abc90ac61cf34fb88b3f02a9`). Install
`wasm-bindgen 0.2.128` and Binaryen 125. The replay needs a fresh output directory. It checks
the raw module, regenerates both files, checks their digests before running the script and
recomputes all six flights without changing the checked-in table.

```bash
(
  scratch=$(mktemp -d) || exit 1
  bun src/landfill-engine.ts --replay "$RAW" "$scratch/pair" &&
    bun src/engines.ts restore-landfill "$scratch/pair" &&
    FWASTE_RELEASE=1 bun src/engines.ts
)
```

The archived pair and the replay have the same public bytes. Their build records differ.
The replay identifies the compiler from the raw module and records the intermediate Wasm
and tools used this time. The decision engine's path check does not cover the machine
module, which can retain compiler paths.

For these two selections, `machineSourceReceipt` in the local site check identifies the
source snapshot from the December 22 remote build. With those Git objects available,
`FRANKENSIM=<path> bun src/engines.ts check-landfill-source` checks the recorded tree,
Cargo.lock digest and nightly at `39fe6c8ee5` without switching revisions. An ordinary clone
may lack this snapshot. The receipt gives the inputs to the Cargo job. It did not include
a digest of the returned binary. Replaying the retained module starts after Cargo.

The [release pins](web/src/machine.ts) cover both files, the flight table and the reported
build details. A new `landfill.json` alone cannot authorize a replacement. For a new build,
`bun src/engines.ts machine-pin` shows the proposed selection without executing it. Check the
files, sources and tool versions independently before setting `FWASTE_MACHINE_PIN` to an
approved digest. An explicit pin replaces the defaults. A dirty source build cannot be selected.
Every release regenerates the flight table in memory and checks every byte against the selected
table before writing pages. A local preview can run with a warning.

#### Check a local release

The indexed build checks that `package.json` and `bun.lock` agree on the direct dependencies.
It checks the installed versions of the packages used to render the pages and run Pagefind,
then reads the fonts and licenses before writing output. It runs the platform's installed
Pagefind binary directly. Restore missing packages with `bun install --frozen-lockfile`.

The release check runs before the build replaces `out/`. For a local rehearsal, set `OUT_DIR` to
a new directory under an existing writable parent. The build, link checker and local Chrome tests
will use that same output. The builder refuses an existing destination. The local smoke test blocks
requests outside its own server.

```bash
(
  preview=$(mktemp -d) || exit 1
  export OUT_DIR="$preview/site"
  FWASTE_RELEASE=1 bun run build &&
    bun src/site-proof.ts &&
    LANES=1 bun run smoke
)
```

The release build follows the asset names in the home and quote pages. It compares the installed engines,
map, survey, site files, pictures, fonts, licenses, styles and any aerial files against the inputs.
It checks the Pagefind version recorded in the index, the verification result for the first four
tickets and the opening offer of “It depends” with a profitable counter at $61.78 a ton.
The check bundles the browser scripts again from the checkout, including the workers and the
chunks that load on demand. It checks the home and quote pages' script addresses and the
refusal catalog, then compares every file in `assets/` with its expected bytes. Extra files
in that directory fail the check. Use the same source checkout, installed packages and optional
images as the build.
`bun src/site-proof.ts` repeats those checks and prints the digests. A null `images` field means
the build used the level map. The check reports `machineRevision` only when the machine record
supplies a full commit ID and says the checkout was clean. Otherwise it reports `null`.
`machineUncommitted` retains the recorded checkout status, with `null` for unknown. For new
builds, `machineBuild` includes the raw and intermediate digests, the target, and the compiler,
Git tree and Cargo.lock digest when known. These fields describe what the external builder
recorded. The local check verifies the files and reports their selection in `machinePin`.
The `packages` field reports the local Bun version, installed build package versions and SHA-256
digests of the manifest, lockfile and Pagefind executable. The `assets` digest covers the sorted
public paths and content hashes of the static files, including any generated plan cards. The
`browser` digest covers the files directly under `assets/`. The two subdirectories have
separate digests in `places` and `images`.

To compare the local candidate with the public site, run `bun src/site-proof.ts --published`.
It downloads the two pages and compares five assets by digest without executing them. Exit 8 names
the differences in `changed`. This read-only check covers the decision module, machine script and
module, map and survey. Run the local check separately to verify the site files and images.

`bun run physics` and the compactor geometry test use the same FrankenSim checkout. Set
`FRANKENSIM` to its root if it is elsewhere. A missing explicit checkout fails both commands.
With no setting and no sibling, Bun reports the source comparison as skipped. A successful
run of the admitted machine pair alone cannot establish that source comparison.

#### Repeat both builds in a second checkout

The [BD-240 script](tests/e2e/bd-240/run.sh) builds a level map and an illustrated map from
the same inputs. Use a clean checkout with no sibling FrankenSim, private data, installed
packages or generated website files. It needs Git, Python 3.11 or later, Bun, Chrome,
`timeout`, and the candidate's `fwaste` and [`replay_steps`](crates/fwaste-verify/examples/replay_steps.rs)
on `PATH`. Give `TMPDIR` a private, writable directory outside the checkout. A normal
clone includes the tracked research files in `.mor/`. The script checks for local changes
and ignored files, then makes a sparse checkout of that same commit under `TMPDIR`.
Only the sparse checkout runs Bun. It excludes `.mor/` and `data/`. The original checkout
stays clean. Local runs print the directory containing `source/`, `level/` and `illustrated/`
at startup. The gate runner keeps paths out of its step log. Nothing gets deployed.

Obtain the following files and two expected digests from the release reviewer. Keep the
kit outside the checkout. The first digest selects `MANIFEST.sha256`, which has one line
per file with a lowercase SHA-256, two spaces and the relative name. The second selects
the aerial inventory. Use the reviewer's digests even when the kit has a checksum file.
Before creating the sparse checkout, the builder checks that the sorted aerial names
and digests in the manifest match the separate aerial selection. It checks both engine
records against the selected programs and reads every file in the kit. It checks the
staged images again with `bun src/site-proof.ts --aerial`.

| Directory in the kit | Reviewed contents |
|---|---|
| `decision/` | `engine.json` and `engine.wasm` from the pinned `bun run wasm` build |
| `machine/` | `landfill.json`, `landfill.js` and `landfill.wasm` from the retained-module replay above, with the compiler and tool versions |
| `illustrated/aerial/` | 9,767 files. Each of 4,310 landfills has a ground file and a photo, and 1,139 also have a tree survey. The national map and the two-flight survey each use four more files. |
| `illustrated/media/share/plan/` | The 74 section cards |

From the root of the second checkout, before installing packages, run

```bash
set -eu
umask 077
export FWASTE_SITE_KIT="${KIT:?Absolute path to the reviewed kit}"
export FWASTE_SITE_MANIFEST_SHA256="${MANIFEST_PIN:?Reviewer's manifest digest}"
export FWASTE_AERIAL_SHA256="${AERIAL_PIN:?Reviewer's aerial digest}"
logdir=$(mktemp -d "${TMPDIR:?Set a private scratch directory}/site-review.XXXXXXXX")
mkdir "$logdir/outputs"
run_id="local-$(python3 -I -B -c 'import uuid; print(uuid.uuid4().hex)')"
FWASTE_E2E_RUN_ID="$run_id" FWASTE_E2E_CAPTURE="$logdir/outputs" \
  timeout -k 10 21100 bash tests/e2e/bd-240/run.sh > "$logdir/steps.jsonl"
timeout -k 10 180 replay_steps e2e:bd-240 "$run_id" "$logdir/outputs" < "$logdir/steps.jsonl"
```

Expect 15 steps and `signed: false`. The exercise checks that missing engines, a crossed
machine pair, an old decision record and an unlisted synthetic input all fail. It checks
the native E124 example, both link scans and all 32 checks in each local Chrome run.
The current builder requires at least 440 distinct passing tests and one skip for
the absent sibling's geometry comparison. It requires results for each test file
in `web/src` and matches Bun's skip summary and final totals to those results. Offline replay
still accepts the original 9,868-file aerial release with its 436 passes.
Replay checks the four federal file digests together with the map
coverage, aerial selection, link count and browser checks for the same edition.
It also recognizes the earlier 894-site and 2,297-site captures and the first
4,386-site Daymet map, which had 1,846 aerial files. The two Daymet maps share
their federal inputs. Keep the aerial selection with its own build reports.
All four use the same reviewed `package.json` and `bun.lock`. Replay checks
the complete ordered Cargo profile, the declared renderers and exactly one
locked native Pagefind package. Both maps must record the Bun and Binaryen
versions. When changing the package selection, update the [offline checks](crates/fwaste-verify/src/e2e/scenarios/site/tools.rs)
and keep the earlier captures replayable. Inspect
`web-tests.log` for that test's name and any failures. For a fresh attempt use another
clean checkout. Preserve the first log and outputs together.

Use `bash tests/e2e/bd-240/run.sh --registration` to inspect the proposed inventory.
It needs separate approval from the independent runner. Compare the deployment
separately with `cd web && bun src/site-proof.ts --published`.

The home page has ten chapters. Each has an address to share, such as `/storm/`, with its own card. `bun run stills`
takes names to redraw some of them: `posters`, `home`, a chapter, `plan`, or `sections` for the plan's 74 sections.
Section cards aren't in git, and a build without them uses the plan's card.

`web/data/` holds exactly the four files `bun src/extract.ts` cuts from the EPA, USGS, NOAA, NASA and Census studies.
The build checks their compressed bytes against the reviewed set in
[`release.ts`](web/src/release.ts) before opening a table. From `web/`, check a local edition without
writing or copying any study files into the website.

```bash
bun src/extract.ts ../data/atlas/current ../data/atlas/current/storm.json ../data/nclimgrid/2025.json ../data/daymet/2025.json --check
```

The third file is the 2025 rain of NOAA's nClimGrid-Daily for the landfills with no gauge within 25 km that has a
whole year. `bun src/nclimgrid.ts ../data/atlas/current ../data/atlas/current/storm.json ../data/nclimgrid/2025.json`
fetches it from NCEI's THREDDS server, twelve small requests a landfill, in well under an hour. The fourth is the
2025 rain of NASA's Daymet for the landfills with neither such a gauge nor an nClimGrid-Daily cell: in Alaska, Hawaii
and Puerto Rico, and on the grid's cells with no value.
`bun src/daymet.ts ../data/atlas/current ../data/atlas/current/storm.json ../data/nclimgrid/2025.json ../data/daymet/2025.json`
fetches it from Daymet's single-pixel service at Oak Ridge, one small request a landfill, in a few minutes.

This repeats the extraction in memory and compares all four outputs byte for byte. A changed cut stops
before any writes. Review its sources and fields before changing the accepted digests. The extract
retains 17,009 rounded federal locations beyond the landfill list. The map draws the 16,999 inside
its bounds.

The optional `web/aerial/` supplies the national map, the two-flight survey and imagery for sites with terrain.
Without those inputs the site uses the level map. The illustrated edition pinned in `release.ts` has 9,767 files.
Run `bun src/site-proof.ts --aerial` in `web/` to inspect the count and SHA-256 of the sorted names
and content digests. It prints `{"images":null}` for the level map. A release checks the selection
before creating output and checks the bytes again as it copies them. To require an illustrated
build, set `FWASTE_AERIAL_SHA256` to the expected digest for both the build and the local check.
This prevents a missing directory from silently producing a level map.

For a new edition, check the inputs to [nation.ts](web/src/nation.ts) and [aerial.ts](web/src/aerial.ts)
and review the resulting files before selecting their digest. A digest identifies the files.
It cannot establish publication rights. The site must never carry atlas files, their indexes,
state records, documents released under FOIA or licensed data.
The builder copies only named pictures, chapter cards, plan cards and static assets. Unrelated files
beside them stay out of the site.

## How the plan was made

1. **Owner intent and deep research** (2026-11-25): the owner's prompt and a deep-research report.
2. **Study of the sibling plans and targeted research**: franken_mining, franken_aggregates, franken_accounting,
   FrankenSim and asupersync; research memos R1–R3.
3. **Modes of reasoning**: a decision contract, a neutral case file, two targeted passes (value levers; a twin
   bench on Texas and California data) and an independent audit.
4. **Brenner hypothesis session**: four domain passes, a cross-family cross-examination and 28 adjudication
   rulings.
5. **Idea wizard**: 30 ideas winnowed to 5, then expanded to 15, each mapped to a section, bead and gate.
6. **Writing**: the v0.2 spine, then Parts I–VIII and the appendices against it.
7. **Reviews**: two fresh-eyes reviews (v1.1) and an external deep review integrated item by item (v1.2,
   Appendix L).
8. **Beads**: compiled from §57 by `planning/beads_gen`, then polished through several review rounds, including
   independent Codex reviews of sampled beads (`planning/reviews/BEADS_REVIEW_*`).

See [CHANGELOG.md](CHANGELOG.md) for the dated history and plan §0.2 for the method in full.

## License

MIT with the OpenAI/Anthropic Rider. See [LICENSE](LICENSE).
