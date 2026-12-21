# Georgia disposal reports

Open **Georgia** from `data/atlas/current/index.html`. Confirm the header says
**CURRENT**. The [atlas guide](us-waste-twin.md#read-a-current-edition) explains
how to check the installed digest. A file opened inside `releases/` is a snapshot.

The Georgia Environmental Protection Division (EPD) publishes a
[register and two annual series](https://epd.georgia.gov/about-us/land-protection-branch/solid-waste/regulated-solid-waste-facilities).
This study uses the captured December 21, 2026 listing and files. It preserves
7,265 April register entries, 2,275 rows in the 2003–2025 tonnage files and 1,250
rows in the 2013–2025 remaining-capacity files. The 10,790 rows describe interests
and reports. A facility can appear several times in one file.

**Keep the files and queries local.** This is an isolated T3 copy with unresolved
rights. The atlas carries an index for local inspection, excludes street and
contact fields from the projection, and never adds these rows to the national or
EPA totals. No export rights, ownership finding, site identity, operating authority,
available capacity or accepted waste stream follows from this study.

## County coverage

The national layer places 224 Georgia landfill records in 74 of 159 generalized
county outlines. EPA ECHO places 96 records with code 562212 in 54 outlines.
Together they reach 79 counties. The map starts there and tests what the state
register adds in the 80 remaining counties.

| State selection | Rows in scope | Distinct coordinates | Counties | Additional counties | Remaining gaps |
|---|---:|---:|---:|---:|---:|
| Landfill point, any status | 2,593 | 1,489 | 157 | 78 | 2 |
| Also require the reported county to agree | 2,506 | 1,444 | 157 | 78 | 2 |
| Point marked Operating | 772 | 317 | 107 | 33 | 47 |
| Also require the reported county to agree | 722 | 296 | 105 | 31 | 49 |
| Operating municipal solid waste landfill point | 296 | 50 | 48 | 0 | 80 |
| Also require the reported county to agree | 289 | 49 | 47 | 0 | 80 |
| County name only, any landfill status | 4,050 | — | 158 | 79 | 1 |

Use **State landfill rows** to change the test. **Operating** is the literal
status on the April register. The broad filter includes inert landfills and
closed entries. The more specific municipal selection describes a different
population. None of the 80 gaps gains that combination of interest, point and
status. That result cannot tell us where local waste goes or whether a site
can take new waste.

Select **Treutlen County**. A point-only search finds no state landfill lead.
**By name** recovers two rows. Inspect each location check before assuming the
printed county and mapped position agree. **Baker County** has neither kind of
state landfill lead. When the national or EPA layer has a record, the county
panel links back to that view. The link means only that a point lies in the
selected outline.

The register contains 4,240 landfill interests. Across **all** 7,265 interests,
2,782 coordinates are placeholders, 1,290 are missing, 52 fall outside the
reviewed rectangle and one row has extra fields after a shifted name. Row 6464
retains its citation only. Of 3,140 plausible positions, 3,125 fall in exactly one
county outline and 139 of those disagree with a recognized printed county. The
map keeps each source position at six decimal places and never substitutes a
centroid. Coordinate agreement at that precision cannot establish identity.

### Inspect a shared location

Open **Compare records at the same coordinates**. The 2,593 mapped landfill
rows occupy 1,489 distinct points. At 473 points, two or more entries share
the coordinates. These groups account for 1,577 rows.

| At least two distinct nonblank values | Locations | Rows | Map counties |
|---|---:|---:|---:|
| Permit keys | 120 | 483 | 36 |
| Statuses | 48 | 212 | 24 |
| Landfill types | 13 | 68 | 13 |

These sets overlap. Start in Baldwin County with **Different permits**.
At the three-row point, rows 541 and 542 repeat a key and row 543 carries a
different one. Select a row to check its permit history, then return with
**Compare 3 rows at this point**. The point comparison uses all statuses even
if the coverage map currently shows only operating entries. Select a location
from the menu to reach overlapping dots. **Plot all statuses** from the county
panel includes single-row positions. A shared point alone cannot establish a
common operating period or transfer one row's reported quantity to another.

## Why the 2019 sheet balances

Choose **2019** under **Do the quarters add up?**. The workbook reports 91
annual amounts. Five missing quarter cells leave four rows incomplete. Only two
of the 87 complete rows reconcile. The sum of all available quarter cells
nevertheless agrees with the sum of the annual cells within 0.01 ton.

1. Read row 3. The top strip compares the printed total with the four-quarter
   sum and their signed difference. **Full decimal values** exposes the precision
   used by the test. The workbook has Q1–Q3 in L–N, a gap in O, Q4 in P, annual
   disposal in Q and recycling in R.
2. Follow **First three → row 55**. The left endpoint holds the sum of Q1–Q3.
   On the right, subtract Q4 from the printed annual total. Both endpoints use the
   original sheet order. The line requires each amount to have exactly one match
   in the other column within 0.01 ton.
3. Follow the reverse link. Neither annual value moved. All 85 disagreeing
   complete rows have an off-row match. One incomplete row has enough information
   for a further match, for 86 in all. The pattern is consistent with misalignment.
   Arithmetic alone cannot identify which cells belong to which facility.
4. Switch to **2025**. All 87 annual totals agree with four numeric quarters.
   Open **Compare all 23 reporting years** to inspect any other year or select
   a disagreement count. For example, 2022 has two conflicts.

Across 23 files, 2,125 rows agree, 89 disagree and 61 lack a full check. In
addition to 2019, one complete row fails in each of 2010 and 2020 and two fail
in 2022. Available-cell sums differ by more than 0.01 in 2010, 2020, 2022 and
2023. The 2023 sheet illustrates the converse of 2019. Its 83 complete rows
all agree, but four incomplete rows prevent a clean sheet comparison.

The reader uses decimal strings, compares the absolute difference before
display rounding and keeps a numeric zero. A blank, dash, `NA`, `n/a` or
`none rptd` remains missing. A field that does not exist in a given year stays
absent. Recycling is a separate column where supplied. Only a complete,
agreeing row gets a reconciled value. Fiscal-year conventions, annual reporting
and material scope can differ across files.

## Capacity and permit histories

Choose **Review capacity**. The 2025 file contains 81 rows and 77 permit keys.
Select **repeated** to inspect four pairs. Every numeric field matches within
each pair. The remaining-capacity heading omits its unit, even though the rate
column names cubic yards per day. The viewer leaves the missing unit unstated.

A key removes whitespace and folds case. Punctuation, qualifiers and leading
zeros stay intact. There are 5,801 keys across the three series. Only 103 appear
in all three. The 544 unkeyed register rows and ten unkeyed capacity rows
never form a shared history. Shared permit text alone cannot support a physical
site count or a transfer of quantity or status across records.

| Capacity check | Primary rows | Interpretation |
|---|---:|---|
| Single | 1,036 | One entry for the key in that file year |
| Repeated | 24 | Twelve pairs with matching reported quantities |
| Conflict | 179 | 88 pairs and one triple differ on at least one numeric field |
| No permit | 10 | No permit history assigned |
| Wrong year | 1 | Row 36 of the 2023 file reports 2024 and stays outside both year groups |

A group compares gross, cover, net, average daily tons, annual net volume,
fill rate, years, date serial and operating days as supplied. For a row with
cover and net fields, compare gross multiplied by the uncovered fraction with
the printed net. This arithmetic does not estimate remaining operating life.
Of 1,250 rows, 25 have no date, 13 have an estimated date before the file year,
and 71 extrapolate beyond 2200. The display suppresses those far dates. The
other 1,141 entries still represent the reporting party's estimate.

Open a 2019 or 2020 capacity row and expand **Workbook, columns and capture**.
Every one of the 170 primary rows appears on three other sheets across the
2019–2021 workbooks. The reader matches full rows with multiplicity, including
a reordered sheet. The 510 extra appearances retain citations without
increasing any total. The 2024 file carries a tab named for 2023. The year
column governs the check. The 2018 files lack that column, so the viewer
identifies the year as coming from the file.

## Replay the workbooks

Start in the private Bash session in the [atlas guide](us-waste-twin.md#build-the-indexes)
after building the national RCRA and [EPA](epa-facilities.md#rebuild-and-audit)
indexes. Set `ga_archive` to the retained EPD directory. Keep its adjacent
`.pin` receipt. To reuse released parent files, use the saved release directory
and the two pins from its promotion receipt instead of the two `out` paths below.

For a fresh acquisition only, use a new path. The [collector](../tools/week1_capture/georgia_epd.py)
accepts the reviewed listing, exact register redirect and 37 expected spreadsheet
digests. A later or changed edition requires a new review. Leave the retained
observation in place.

```bash
umask 077
ga_archive="$inputs/georgia"
python3 -I -B tools/week1_capture/georgia_epd.py fetch --archive "$ga_archive" | tee "$ga_archive.pin"
```

Resume the offline path here. The retained observation has 39 WARC responses and
39 CDX files. Its known time is `2026-12-21T20:41:29Z`. A sheet year cannot move
that knowledge into the past. The clock for the comparison is the latest of the
three input cutoffs. Set `ga_cut` to that instant or later for a newer capture.

```bash
ga_receipt=$(jq -er .pin "$ga_archive.pin")
python3 -I -B tools/week1_capture/georgia_epd.py check --archive "$ga_archive" --receipt "$ga_receipt"
ga_cut=$(jq -sr 'map(.known_from) | max' "$ga_archive.pin" "$out/rcra.receipt" "$out/facilities.receipt")
ga_sources=(--national "$out/rcra.json" --national-pin "$(jq -er .pin "$out/rcra.receipt")"
            --facilities "$out/facilities.json" --facilities-pin "$(jq -er .pin "$out/facilities.receipt")")
ga_files=(--archive "$ga_archive" --receipt "$ga_receipt")
ga_py=(uv run --no-project --python 3.11 --with xlrd==2.0.2 python -I -B)
ga_tool=tools/decision_checks/georgia.py
"${ga_py[@]}" "$ga_tool" build "${ga_sources[@]}" "${ga_files[@]}" --as-of "$ga_cut" \
  --out "$out/georgia.json" | tee "$out/georgia.receipt"
ga_args=(--study "$out/georgia.json" --pin "$(jq -er .pin "$out/georgia.receipt")" --as-of "$ga_cut")
"${ga_py[@]}" "$ga_tool" audit "${ga_sources[@]}" "${ga_files[@]}" "${ga_args[@]}"
python3 -I -B "$ga_tool" search "${ga_args[@]}" --year 2019 --check conflict --cross-row
python3 -I -B "$ga_tool" inspect "${ga_args[@]}" --id t:2019:3
python3 -I -B "$ga_tool" inspect "${ga_args[@]}" --id c:2023:36
python3 -I -B "$ga_tool" search "${ga_args[@]}" --position statuses
python3 -I -B "$ga_tool" inspect "${ga_args[@]}" --id r:541
```

The [reader](../tools/decision_checks/georgia_tables.py) uses xlrd for the ten
BIFF files and the existing XML reader for cached cells in 27 XLSX files. It
does not execute formulas. The [command](../tools/decision_checks/georgia.py)
binds the index to the capture and both parent pins. Search by `--permit`,
`--county` for the printed label or `--mapped` for a five-digit county FIPS.
Inspect with `r:ROW`, `c:YEAR:ROW` or `t:YEAR:ROW`. Row numbers and sheet
numbers start at one. The `history` object returns the full matching set.
For mapped landfill rows, compare `same_point.rows` with `same_key`. The
`--position` filters are `shared`, `keys`, `statuses` and `types`. Use the study
pin with any saved ID. The browser stores both in the row link. If a link
refers to a known ID but the pin is missing or different, the page clears the
selection and reports `FWASTE-REF-530`. Choose **All records** to start a
fresh search or reopen the corresponding saved edition for the old evidence.

An early cut, missing locator or blank permit filter returns `FWASTE-REF-253`.
Use an explicit row ID for an entry with no permit. An optional
`--max-age-days` compares the query cutoff with receipt time in 24-hour
periods, returning `FWASTE-REF-231` past the limit. It says nothing about
the age of a reported field. A request for `inspect --point` returns
`FWASTE-REF-230`. Altered study bytes fail the supplied digest with
`FWASTE-REF-530`. A changed isolation flag with a recomputed pin still
fails with `FWASTE-REF-252`. A replay against different parents or a wrong
archive reference fails with `FWASTE-REF-531`.

### Cross-checks

With the same Bash variables and a fresh private output path, run both checks.
After the pinned dependencies are cached, add `--offline` to `uv run`.

```bash
export FWASTE_E2E_RUN_ID="georgia-$(uuidgen)"
"${ga_py[@]}" tests/e2e/bd-140/georgia_cards.py "${ga_sources[@]}" "${ga_files[@]}" "${ga_args[@]}" \
  --output "$out/georgia-checked" | tee "$out/georgia-steps.jsonl"
uv run --no-project --python 3.11 --with python-calamine==0.11.0 python -I -B \
  tests/e2e/bd-140/georgia_sources.py "${ga_files[@]}" "${ga_args[@]}"
```

The [card replay](../tests/e2e/bd-140/georgia_cards.py) rebuilds to a separate
path, compares the bytes, checks location and history lookups and inspects eight expected
refusals. The transcript contains output digests in place of source rows. The
[second reader](../tests/e2e/bd-140/georgia_sources.py) uses Calamine and named
headings. It checks 41 data sheets, a blank tab, a correction note, 25,766
numeric cells, 639 missing markers, 51,956 text fields and every copy citation.
It compares Excel numbers at binary double precision and repeats the arithmetic
from the projected decimals. It tests map containment with vertical rays. The
capture verifier and inputs are shared. This is a cross-check, with independent
gate acceptance still outstanding.

## Verify the browser

After [staging](us-waste-twin.md#stage-test-and-install), use the candidate root
and the release digest from its receipt. This requires Chrome. The atlas itself
runs offline from local files.

```bash
FWASTE_E2E_RUN_ID="ga-browser-$(uuidgen)" python3 -I -B tests/e2e/harness.py step \
  --gate GATE-DATA-02 --bead BD-140 --step georgia-browser --timeout 600 -- \
  uv run --no-project --python 3.11 --with playwright python -I -B \
  tests/e2e/bd-140/georgia_browser.py --root "$candidate" --expect "$release"
```

The [browser replay](../tests/e2e/bd-140/georgia_browser.py) exercises 1,113
county classifications, 2,194 amount links across 23 years and 2,143 location
choices across five filters at each of four widths. It also checks permit
navigation, precision, empty results, stale row links and the snapshot warning.
Go back to the [installation steps](us-waste-twin.md#stage-test-and-install)
only after checking the entire candidate. The stable entry remains
`data/atlas/current/index.html`.
