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

## How well did earlier estimates hold up?

Open **Test earlier estimates**. The question is whether the next report on the
same permit key bears out a simple countdown. There is no observed closure
event in this comparison. Every result is retrospective. All 13 annual capacity
files became available to this study at the December 2026 capture.

### One permit, two strikingly different estimates

Select **3.56 → 1,288.27 years**. Open row 70 of 2023 and row 63 of 2024. The
permit text, reported name and type agree. Compare the quantities printed in
the files before trying to infer any physical change.

| Quantity | 2023 row 70 | 2024 row 63 |
|---|---:|---:|
| Reported years remaining | 3.56 | 1,288.27 |
| Gross volume, yd³ | 69,153.00 | 199,896.00 |
| Estimated cover | 10% | 10% |
| Net remaining, yd³ | 62,237.70 | 179,906.40 |
| Net volume per year, yd³ | 17,500.00 | 139.65 |
| Average daily tons | 25.00 | 0.21 |
| Operating days | 266 | 266 |

The stock rose by 117,668.70 yd³ while the stated annual volume fell by more
than 99%. Taking the earlier annual volume out of the earlier stock leaves
44,737.70 yd³. The next report exceeds that simple projection by **135,168.70 yd³**.
The file alone cannot establish whether the explanation is a different
boundary, an expansion, a reporting change or actual operating conditions.

Select each of the four combinations under **What changed in the volume
calculation?**. Keeping the earlier rate and replacing only the stock gives
10.2804 years. Keeping the earlier stock and replacing only the rate gives
445.6692 years. Replacing both gives 1,288.2664 years. The interaction is
large, so the order of substitution matters.

With stocks `N₀, N₁` and positive annual volumes `A₀, A₁`, the display averages
the two possible replacement orders. The stock contribution is
`(N₁ − N₀) × (1/A₀ + 1/A₁) / 2`. The rate contribution is
`(N₀ + N₁) × (1/A₁ − 1/A₀) / 2`. Here they are +424.66 and +860.05 years.
The remaining −0.00356 year is the difference between the reported change
and the change in the two ratios. This arithmetic assigns no cause. The
calculation keeps the printed decimal stocks and rates, with each ratio and
component rounded to 12 decimal places before shorter display rounding.
Missing units, missing stocks or nonpositive rates preclude that breakdown.

Choose **Link to this comparison** to restore the earlier source row, both
file years, cohort and result filter. The study digest travels with the link.
Switch to **Both implied end years through 2200** to see the example drop out.
This limit is a sensitivity test. The source values remain accessible.

### What happens across the full series

The [comparison code](../tools/decision_checks/georgia_history.py) indexes
1,137 observations on 168 permit keys. It accounts for all 1,250 primary
rows by excluding ten with no key and one with a contradictory year, grouping
matching repeats and keeping conflicts together. Each of the 78 increasing
file pairs starts with every key from its earlier file. A key present only
in the later file counts as an addition. It cannot enter an earlier cohort.

Of 7,195 starting observations across windows, 4,614 have a usable later
estimate, 1,934 have no later key and 647 involve conflicting quantities.
Only 117 keys contribute a usable pair. A matching key may still span units,
and one key may enter many windows. These counts describe comparisons.
They cannot be interpreted as a count of independent businesses or sites.

For elapsed years `d` and printed years remaining `Y₀, Y₁`, the countdown
rule computes `max(0, Y₀ − d)`. The unchanged rule retains `Y₀`. Both use
the earlier report alone. The absolute errors compare each result with
`Y₁` on the same eligible pairs. The separate **implied end year** shift
is `d + Y₁ − Y₀`, without the floor at zero. This can differ from the
countdown error once the earlier estimate has elapsed. Conflicting rows
show the minimum and maximum shift across every possible pair when all
year values are present. They contribute no preferred estimate or score.

| Years apart | Starts | Compared | Median absolute error, countdown | Median absolute error, unchanged | End year shifted by more than a year |
|---:|---:|---:|---:|---:|---:|
| 1 | 1,060 | 804 | 3.00 | 3.07 | 558 |
| 3 | 905 | 606 | 6.00 | 8.00 | 541 |
| 5 | 734 | 447 | 9.00 | 11.00 | 410 |
| 12 | 100 | 49 | 16.23 | 21.57 | 48 |

For adjacent years, the countdown came closer 461 times, keeping the estimate
unchanged came closer 327 times and 16 tied. The median signed shift was zero.
The absolute movement tells a different story. Of 31 countdowns that reached
zero, 16 had a positive later report. Revisions, operating pauses or new
permitted space could all affect a report. Those 16 do not prove continued
operation. The 162 absent keys and 94 conflicts also preclude any estimate
of a closure rate.

The filter changes the population on **both** charts. The left chart pools
each interval across all available starting years. The right chart shows one
pair of files, with countdown on the horizontal axis and reported years on the
vertical. Both axes use `log(1 + years)` to keep zero and very large values on
one plot. Pick a dot or use **Starting permit** to reach overlapping points.
**Inspect a result** changes the case list without changing the scores.

| One-year comparison | Selected starts | Compared | Countdown error, years | Unchanged error, years |
|---|---:|---:|---:|---:|
| Every starting key | 1,060 | 804 | 3.00 | 3.07 |
| At most five years at the start | 150 | 99 | 0.75 | 0.58 |
| Both implied end years through 2200 | 724 | 724 | 2.56 | 3.00 |
| Same nonblank name and type on all endpoint rows | 691 | 650 | 2.95 | 3.00 |
| Comparable estimates every year including endpoints | 804 | 804 | 3.00 | 3.07 |

Among the 150 short initial estimates, 49 keys were absent in the next file
and two had conflicts. Nine of the 99 comparable cases later reported more
than five years. Five years out only 35 of 101 such starts have a usable
follow-up. Missing reports can change the conclusion. The bounded, label
and continuous filters all use later information and cannot serve as an
advance selection rule. At twelve years only 23 of 49 comparable endpoints
also have a comparable observation every intervening year.

### What would a five-year watchlist miss?

Set **Years between files** to **1 year** and expand **What would a five-year
watchlist miss?**. A short estimate means five years or less, including zero.
Each pair of files contributes one observation per qualifying permit key. The
watchlist pools the starting files at the selected distance. Changing the
starting file, scatterplot filter or case selection leaves this check alone.

Suppose an analyst wants to follow every report that gives a landfill five
years or less. Checking only the keys already on last year's list produces two
very different numbers.

* **90 of 99** usable pairs stayed short, or 90.9%. The earlier lists had 150
  short estimates on 51 distinct keys. Nine later estimates went above five,
  49 keys were absent and two had conflicting rows.
* **90 of 151** short estimates in the later files were on the earlier lists,
  or 59.6%. The 151 estimates cover 56 distinct keys. Of the 61 observations
  missed, 27 previously reported more than five years, 33 had no earlier key
  and one had conflicting rows. Use **No key** on the right to find the 33.
  The later file can still be inspected when no earlier comparison is possible.

Looking only at complete pairs discards new keys and hides gaps. For each
interval the viewer takes the union of keys with a usable short estimate at
either endpoint. A shared short estimate appears once in that table. Over all
78 pairs it contains 1,648 comparisons. The same key can enter several pairs.

| Years apart | Earlier short | Both short | Later above five | Unresolved later | Later short | Outside earlier list |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 150 | 90 | 9 | 51 | 151 | 61 |
| 3 | 123 | 44 | 13 | 66 | 122 | 78 |
| 5 | 101 | 25 | 10 | 66 | 97 | 72 |
| 12 | 12 | 2 | 0 | 10 | 13 | 11 |

#### Revisit a gap

Choose **Usable again** at one year. In 2018, row 98 reports one year remaining.
That key has no qualifying record in 2019 or 2020. Open 2021 row 76 to see
36.39 years. Select **Compare** to inspect 2018 and 2019 alongside the full
history. The 2022 report gives about 2.45 years. Neither a
closure nor an expansion can be established from that sequence.

Of the 51 unresolved outcomes, 42 have two further files available after
the gap. Thirteen have a usable estimate on the same key in at least one
of those two files. The table links the first such estimate. The other 29
have none in those files. Nine gaps have fewer than two later files, so
the comparison excludes all nine even if a value appeared after just one
year. That rule gives every tested gap the same follow-up period. A return
never fills an earlier gap or changes an earlier score.

#### Bound the effect of missing reports

Use **Assume this many gaps were short** to move just the hypothetical
count. With one year between files, the proportion of initial estimates
that would stay short spans 90/150 to 141/150, or 60% to 94%. The lower
endpoint counts the 90 confirmed repeats. The upper endpoint adds every
unresolved case. Conflicts stay unresolved even if some printed values
would give the same classification. This exercise leaves the rows intact.
It makes no assumption that missing outcomes resemble observed outcomes.

Open **Could the better rule change?**. The countdown wins 38 comparisons
and loses 45 in the observed subset, a margin of −7. Of 51 unknown outcomes,
ten began at zero, where the rules agree whatever happens. Assigning the
other 41 unknowns first to one rule and then to the other gives limits of
−48 and +34. Thus the apparent advantage of keeping the earlier value could
reverse. Neither endpoint is a prediction.

For a single rule, the best possible median absolute error sets every
unobserved error to zero. For the worst case, put every unknown above the
largest known error. If either middle rank then falls among those unknowns,
the data supply no finite upper bound. This happens at five years, where
only 35 of 101 short starts have usable follow-up. At one year the ranges
are 0–1 year for the countdown and 0–1.06 years for the unchanged estimate.
They are calculated separately. The missing values that minimize one error
can differ from those that minimize the other. These limits have no assigned
probability and say nothing about an actual closure.

#### How many extra reviews would catch more short reports?

Suppose a reviewer can look up one permit key at a time, starting with
an earlier file. The standard list catches 90 of the 151 short estimates
reported a year later. Extending the list from five to six years adds **25
reviews for 10 more short reports**. Ten of those 25 later reports exceed
five years. Five keys have no later entry. The extra reviews add a short
report in seven of the twelve year pairs. In the last pair, 2024 to 2025,
the one extra review has no later entry.

The command-line option `followup --years 1 --workload` checks three ways
to extend the list. The rows below are disjoint. Each case is one key in
one pair of files. A key can cost another review in a different year.
The first four groups form the wider list. The other four rows account
for every later report it misses and for keys outside the selection.

| Group | Cases | Later short | Later above five | No later key | Later conflict | Later years missing |
|---|---:|---:|---:|---:|---:|---:|
| Original list (`listed`) | 150 | 90 | 9 | 49 | 2 | 0 |
| Above five through six (`countdown`) | 25 | 10 | 10 | 5 | 0 | 0 |
| Last seen one file before the start, within range (`one_gap`) | 51 | 6 | 2 | 43 | 0 | 0 |
| Last seen still earlier, within range (`older`) | 158 | 9 | 5 | 144 | 0 | 0 |
| Above six in starting file (`above`) | 796 | 17 | 668 | 98 | 13 | 0 |
| Earlier report outside range (`older_above`) | 219 | 1 | 42 | 176 | 0 | 0 |
| Latest earlier report unusable (`unusable`) | 109 | 2 | 19 | 24 | 64 | 0 |
| No key through the start (`unseen`) | 68 | 16 | 51 | 0 | 1 | 0 |

For each key use its **last occurrence through the starting file**. Stop on
conflict or missing years even when an older entry has a number. An estimate
is within range when the printed years remaining are at most five plus the
years from that occurrence to the target file. The estimate on row 56 in
2024 is 6.0051311881188116 years. Rounding it to one decimal first would put
it on the wider list. It stays out, even though row 56 in 2025 reports 2.69.

Checking keys missing from the start adds **209 more reviews for 15 more
short reports** after the six-year screen. For example, row 58 in 2018
reports six years. The key is absent in 2019 and 2020. For the 2020 to 2021
pair, the three years since the last report give a threshold of eight. The
key qualifies for review. Row 44 in 2021 gives 4.32 years. The 2020 gap stays
open. The earlier [two-file check](#revisit-a-gap) asks about a return after
a missing outcome. Here the reviewer has to choose a list before that outcome.

Together the four groups take 384 reviews to catch 115 of 151 later short
estimates. For 243 of the 384 there is no usable outcome. Sixteen of the
remaining 36 short estimates have no keyed history through the starting
year. Even a review of **every** previously seen key would miss those 16.
Inspect new keys when the next file arrives. A new key need not mean a new
facility. These counts measure work in key lookups and agreement with later
reports. They cannot estimate staff hours, avoided costs or closures.

To check the result on an installed atlas, set `promotion` to the separate
installation receipt. Run this in Bash at the repository root. The command
checks the bookmark and then reads the exact study from that edition, even
if another installation begins during the analysis. It needs no spreadsheets
or network access. Use [the full replay](#replay-the-workbooks) to check
the underlying cells.

```bash
set -euo pipefail
edition=$(python3 -I -B tools/decision_checks/atlas_release.py bookmark \
  --receipt "${promotion:?Set promotion to the saved installation receipt}")
release=$(jq -er .release <<<"$edition")
ga=$(jq -ec --arg r "$release" 'select(.release == $r) | .views.georgia' "$promotion")
python3 -I -B tools/decision_checks/georgia.py followup --years 1 --workload \
  --study "data/atlas/releases/$release/georgia.json" --pin "$(jq -er .pin <<<"$ga")" \
  --as-of "$(jq -er .known_from <<<"$ga")" | jq -e '.workload.groups'
```

### Check volume and tons separately

Only 2021–2024 name cubic yards in **both** net headings. That leaves 387
comparisons over six windows. With explicit units, the fixed-rate stock
rule is `max(0, N₀ − d × A₀)`. The 202 later reports one year apart show
15 increases. The median absolute discrepancy from the fixed-rate calculation
is 36,420.975 yd³, against 137,419.1155 yd³ for keeping the stock unchanged.
The comparison is between filings. It cannot measure occupied airspace.

The table below the selected case shows all 13 file years. Each gap stays
visible. Its schedule column multiplies daily tons by operating days and
compares that product with the separately reconciled annual disposal tons
under the same key. Of 1,137 observations, 89 have conflicting capacity rows,
94 lack a usable schedule, 108 lack a matching disposal report and 59 have an
unreconciled one. The 787 comparable products differ by a median absolute
5,819.01 tons. Four have zero annual tons, so the relative test excludes them.
Only 47 of the other 783 agree within 1% of annual tons. That band is a
diagnostic choice. Differences can reflect reporting periods or the averaging
convention. The study never derives a density or a remaining volume from this
product. For the worked example, the 2023 product is 6,650 tons and the
reconciled amount on row 68 is 4,176.38 tons. The 2024 key has no matched
tonnage report.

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
python3 -I -B "$ga_tool" compare "${ga_args[@]}" --from-year 2023 --to-year 2024 --cohort near
python3 -I -B "$ga_tool" compare "${ga_args[@]}" --from-year 2013 --to-year 2025 --cohort continuous
python3 -I -B "$ga_tool" followup "${ga_args[@]}" --years 1 | jq 'del(.items)'
python3 -I -B "$ga_tool" followup "${ga_args[@]}" --years 5 | jq '{starts, ends, gaps, countdown_bounds}'
python3 -I -B "$ga_tool" followup "${ga_args[@]}" --years 1 --workload | jq '.workload.groups'
python3 -I -B "$ga_tool" followup "${ga_args[@]}" --years 1 --workload |
  jq '.workload.cases[] | select(.start == 2020 and .source == ["c:2018:58"])'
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

For `compare`, choose `all`, `near`, `bounded`, `labels` or `continuous`. Each
`cohort_score` describes the selected cohort before the optional `--permit`
lookup and `--limit`. The `items` contain endpoint row IDs and arithmetic for
the requested cases. A missing starting key or reversed interval returns
`FWASTE-REF-253`. Rebuild older Georgia studies from their retained capture.
The current `fwaste-ga-reports-v2` reader checks the permit history, location
sets and all comparison results when opening the file.

`followup --years N` derives both directions from that same study. Use an
integer from 1 to 12. `at_end` describes the later outcomes for short starts.
`at_start` describes the earlier observations for short ends. An omitted
category has count zero. Each `items` entry supplies both years, the key,
both classifications and any two-file result. Inspect the key with `search
--permit` to find the rows, including a key present only in the later file.
A null upper error bound means no finite limit. If the entire range is null
there are no short starts. A distance outside the series returns
`FWASTE-REF-253`.

Add `--workload` for the [review comparison](#how-many-extra-reviews-would-catch-more-short-reports).
It adds a `workload` object to the same response. `groups` pools all pairs
at that distance. `windows` splits counts by starting year. The `cases`
array includes every key seen through the start or present at the target.
It gives both lists of row IDs, the last earlier year, the estimate where
usable, the review group and the later outcome. Between the start and target,
no intervening file can affect selection. The command reads the selected
study and leaves the installed pages and report scores unchanged.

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
  tests/e2e/bd-140/georgia_sources.py "${ga_files[@]}" "${ga_args[@]}" --guide docs/georgia-reports.md
```

The [card replay](../tests/e2e/bd-140/georgia_cards.py) rebuilds to a separate
path, compares the bytes and exercises 36 steps including 13 expected refusals.
One test changes a computed median and supplies a matching new digest. The
reader still refuses the altered result. The transcript contains output digests
in place of source rows. The
[second reader](../tests/e2e/bd-140/georgia_sources.py) uses Calamine and named
headings. It checks 41 data sheets, a blank tab, a correction note, 25,766
numeric cells, 639 missing markers, 51,956 text fields and every copy citation.
It compares Excel numbers at binary double precision and repeats the arithmetic
from the projected decimals. It tests map containment with vertical rays. The
separate [rational calculation](../tests/e2e/bd-140/georgia_intervals.py)
checks 7,195 comparisons and 450 sets of scores, every schedule and the 387
stock and rate decompositions. It also rebuilds all 1,648 watchlist comparisons
from source rows. To check for an unbounded median, it raises the unknown
errors above every observed error twice and tests whether the median moves.
It also searches backward through the checked workbook rows for each start
and verifies all 9,684 workload cases and both sets of counts across 78 pairs.
The optional `--guide` check compares 183 entries across the eight tables in
this guide with the verified release.
It reports a differing row without rewriting the document. The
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
county classifications and 2,194 amount links across 23 years at desktop
width. It exercises 2,143 location choices across five filters at each of four
widths. At desktop width it checks
all 390 window and cohort combinations, including 14,716 plotted points with
overlap between the filters. The watchlist tests compare both directions and
every listed row, including the year of return and the two extremes for
missing estimates. It also checks permit navigation, all four ratio
substitutions, precision, empty results, stale links and the snapshot warning.
Go back to the [installation steps](us-waste-twin.md#stage-test-and-install)
only after checking the entire candidate. The stable entry remains
`data/atlas/current/index.html`.
