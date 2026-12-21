# US waste twin field guide

**Open `data/atlas/current/index.html` in a local browser.** Use the United States map for the national
inventory and the Massachusetts map for the state register. **US terrain** opens
[national elevation profiles and storm routing](national-terrain.md) for the areas around
reported landfill coordinates. Open **3D terrain** from the landing
page or from a disposal polygon on a state record. The [terrain and water guide](landfill-physics.md)
covers the site controls, data quality, assumptions and replay. **Precipitation** opens
[nearby gauge records and annual storage scenarios](precipitation.md) for either inventory
or a selected polygon. **Landfill gas** opens [the methane history and decay study](landfill-gas.md)
from the landing page or a municipal or industrial landfill filing. **Airspace history**
opens [disposal revisions and illustrative 3D layers](landfill-airspace.md) for municipal
reporters. **Surface change** compares [two USGS lidar surveys](landfill-lidar.md)
around a reported location. **Methane from orbit** shows [NASA EMIT imagery and overpass
history](landfill-plumes.md) alongside annual EPA filings. Use the atlas link to return to the same edition.
These files contain embedded data. Keep them, the original archives, queries and
logs private. A fresh clone contains the reader and tests. It needs the source captures to build the maps.

## What the inventory can establish

The December 20, 2026 observation has **34,267 US program records** across 50 states, DC and five
territories. They include **7,595 records with a landfill subtype**. Both numbers count records.
The same physical site can have several identifiers, and a service listing may have no disposal site.
The [source table](../README.md#explore-the-us-waste-atlas) defines each population.

| Question | Available evidence | What remains uncertain |
|---|---|---|
| Where is the site? | 33,387 single points, 33,241 assigned to one same-state generalized county | 880 missing points, 146 points without one such county, exact property boundaries |
| Where are the blind spots? | 2,792 of 3,222 county outlines contain a point, 1,986 a landfill point | 430 lack a point, 1,236 lack a landfill point. Four territories also lack outlines. Absence from a layer cannot prove absence of service. |
| Which records might describe one site? | 6,479 direct candidate pairs, keyed by program ID, FRS ID or normalized address, city and state | 428 records have multiple candidates within a source. 391 have a candidate over 10 km away. No transitive or distance-only joins. |
| Is a site operating? | Dated filings and separately attributed state account statuses | A receipt, power row or registry point cannot prove present operations, legal authority, control or acceptance. |
| How much waste moves? | Reported annual disposal, Form WR receipts, EIA fuel use, and separate state reports | Each has its own unit, material definition and coverage. The same waste can appear at multiple stages. |
| How much room remains? | HH scenario ranges from reported design capacity and contiguous disposal history | Usable airspace, density, daily cover, permit changes and engineering sign-off require additional evidence. |
| What surrounds a reported landfill point? | 7,273 center elevations and 7,270 complete terrain windows covering 7,007 distinct coordinates. Browse the largest changes in modeled runoff when spacing doubles. | Three windows have holes and 322 records lack a point. The window cannot establish a boundary, waste thickness or water discharge. |
| How did the surface change? | 4,184 records have repeat lidar project coverage. Inspect 26 measurements across 25 distinct windows. | Six signed totals reverse as the square grows. The surveys alone cannot identify waste, consumption or remaining capacity. |
| Where could rain travel on mapped disposal areas? | 672 Massachusetts terrain grids, 631 polygon volume scenarios and 607 downhill screens | Unknown current limits, cover fractions, subsurface flows and actual drainage networks. 193 of 512 comparable grids show a material resolution change. |
| Does daily timing matter? | In 2025, 27,739 national records have a complete precipitation series within 25 km. Compare daily totals with an even annual input and a pump outage. | A nearby gauge can serve many records. Annual simulations use assumed rates. Only 619 mapped Massachusetts areas support volume scaling for 2025. |
| How much methane does the waste generate? | 18,670 EPA filings. Replay 838 municipal models, change collection assumptions at 744 records and check the 2020 assumptions against three later filings at 86 closed landfills. | Generation, metered recovery and emissions have different meanings. Later filings provide a check on reported models. They cannot validate physical gas production. |
| What did EMIT see nearby? | 7,031 landfill records have a satellite scene footprint. At 1 km, 99 plume complexes are near 200 records. Compare the image, overpass timing, cloud fields, solar angles and alternative coordinates. | Multiple records lie near 90 of those complexes. A footprint cannot establish visibility, a source, a flux or an annual total. |

## Read a current edition

Run the examples in Bash from the repository root. The unqualified verification checks internal
consistency. To check a specific edition, also pass `--expect` with a trusted SHA-256 from the
publication receipt stored separately. The header on each map displays its own index digest prefix.

```bash
set -euo pipefail
umask 077
tool=tools/decision_checks/us_assets.py
edition=$(python3 -I -B tools/decision_checks/atlas_release.py verify)
release=$(echo "$edition" | jq -er .release)
us=(--index data/atlas/current/national.json --pin "$(echo "$edition" | jq -er .views.national.pin)"
    --as-of "$(echo "$edition" | jq -er .views.national.known_from)")
ma=(--index data/atlas/current/massachusetts.json --pin "$(echo "$edition" | jq -er .views.massachusetts.pin)"
    --as-of "$(echo "$edition" | jq -er .views.massachusetts.known_from)")
```

`--as-of` is the instant when the combined index must already be known. The year switches
select observations within that index. They are mutually exclusive. A report for 2023 discovered
later does not recreate knowledge available in 2023. **Full inventory** uses the latest included
observation per source ID. It is a mixed-vintage catalogue. Choose a specific reporting year
for a population or quantity comparison.

### Follow a receipt

Choose **Landfill receipts**, **From PA** and **OK**. Open the receiver. The table gives the
reported method, gross tons, row count and first contributing CSV record for each group.
Choose **Compare national cycles** to compare the method across all origins and receivers.
Select a tonnage to open its year and receiver. An asterisk marks changed address text.
The CLI can also restrict a comparison to a particular shipper code and receiver state.

```bash
python3 -I -B "$tool" summary "${us[@]}" --receipt-year 2025
python3 -I -B "$tool" search "${us[@]}" --receipt-year 2025 --state OK --origin PA --method H132
python3 -I -B "$tool" compare "${us[@]}" --origin PA --state OK --method H132
python3 -I -B "$tool" show rcra:OKD065438376 "${us[@]}" | jq '.record.receipt_history[].year'
```

Set `rcra` to the retained directory containing the RCRA observation manifest and its two
WARC/CDX pairs. The following call reopens the complete capture, checks its pin and releases,
then scans both CSV shards for the selected year. It checks the first record, count, gross tons
and wastewater subtotal against the index before returning the matching lines.

```bash
python3 -I -B "$tool" show rcra:OKD065438376 "${us[@]}" --receipt-year 2025 \
  --origin PA --method H132 --capture "$rcra" | jq '.trace | {group, count:(.lines|length), first:.lines[0]}'
```

In the retained release, shard 1, record 186,144 starts the 2025 group. Its 58 records sum to
66,576.9975 tons, of which 119.579 tons carry the wastewater flag. The 2023 group starts at
shard 1, record 284,272 and totals 636.6345 tons across 43 rows. This is evidence of different
reported quantities. It cannot explain the operational cause. The same 2025 receiver also has
six PA rows for H141 totaling 0.642 tons. Those do not enter the H132 subtotal.

### How the receipt evidence works

The [capture adapter](../tools/week1_capture/operations.py) pins the December 13 production
export from [EPA RCRAInfo](https://rcrapublic.epa.gov/rcra-hwip/data-access/csv-downloads).
The [reader](../tools/decision_checks/rcra.py) checks both shards and all 61 columns. It keeps
[receiver Form WR](https://www.epa.gov/system/files/documents/2025-09/biennial_report_excerpt_expires2028.pdf#page=31)
and generator Form GM in separate accounts.

| Measure | 2023 | 2025 |
|---|---:|---:|
| Production rows scanned | 1,769,790 | 1,615,017 |
| WR rows included | 1,261,102 | 1,054,725 |
| WR rows outside the two inclusion flags | 108,652 | 133,714 |
| Receiver IDs with included observations | 450 | 411 |
| Receivers with a registry point | 450 | 410 |
| Gross received tons | 6,019,807.3539756 | 6,074,351.3210108 |
| H132 receiver IDs | 32 | 30 |
| H132 tons | 1,020,770.8632013 | 990,492.6709462 |
| Included GM shipment rows | 333,555 | 345,693 |
| ID pairs present on both forms | 43,780 | 43,359 |
| Pairs with exactly equal annual totals | 12,601 | 12,867 |

- **Receipt selection.** Both `RECV ID INCLUDED IN NBR` and `RECV WASTE INCLUDED IN NBR` must
  equal Y on WR. Group by cycle, receiver, shipper state code and management method. Apply
  origin and method filters to the same group. Totals cover the entire selection before paging.
  `--near` excludes unlocated records and counts them separately. An empty selection has null tons.
- **Quantities.** Use the source's `RECEIVED TONS` with decimal arithmetic, including values as
  small as 0.0000001. Wastewater is a subset. Source precision describes the export, not the
  accuracy of a scale. The map uses fixed-point sums. Never add these tons to GHGRP metric tons,
  short tons of fuel, gas volumes or net MWh.
- **Methods.** [EPA management codes](https://rcrainfo.epa.gov/rcrainfo-help/application/ded/NationallyDefinedValues/BiennialReportModule/NDV-BiennialReportManagementMethod.htm)
  separate H132 landfill management, H040 incineration, H050 energy recovery, H061 fuel blending,
  H134 injection and H141 transfers. S codes preserve a downstream method while describing
  storage and transfer here. The 305 S132 rows in 2025 total 236.2651242 tons and stay out of H132.
  No S132 observation exists in the retained 2023 cycle. Its change is unknown.
- **Location.** Join each receiver ID to RCRAINFO links in the [EPA ECHO FRS archive](https://echo.epa.gov/files/echodownloads/frs_downloads.zip)
  captured December 1, 2026. Use only a single registry link and single same-state facility.
  Store link and facility row numbers. All 487 IDs linked, 486 have usable points. The snapshot
  supplies context for earlier filings. Historical coordinates remain unverified.
- **Counterparties.** Sum GM `SHIPPED TONS` only when both shipment flags equal Y, then compare
  annual totals by shipper ID and receiver ID. Some shipper IDs are aggregate codes. Foreign and
  other origin codes stay as supplied. Neither pair agreement nor disagreement proves that two
  rows describe the same shipment. The map shows no inferred routes.
- **Provenance.** `receipts[].first` is a two-element array. The first number is the suffix of
  `BR_REPORTING_<year>_<shard>.csv`. The second is the CSV record number, counting the header as
  1 and respecting quoted newlines. `receipt_history` preserves each qualifying year. `trace.lines`
  retains shard, record, shipper, waste form, wastewater flag and quantity. Hashes and acquisition
  times appear under `citations`.

### Why the totals moved

Across all methods the 374 IDs with receipts in **both** cycles reported 184,162.4002070 fewer
tons in 2025. The 37 IDs observed only in 2025 added 324,183.7232287 reported tons, while 76 IDs
seen only in 2023 accounted for 85,477.3559865 earlier tons. This reconciles the overall **increase**
of 54,543.9670352 tons. Nineteen common IDs changed address or city text. Check the filings before
interpreting any change as growth at the same physical facility.

For H132 alone, 26 common IDs reported 58,021.3873999 fewer tons. Four later-only and six
earlier-only IDs account for the difference between that decline and the full drop of
30,278.1922551 tons. The full map has 31 latest-observation H132 records. Use the 2025 cycle
for the 30 reporting in that year. Absence from a cycle does not establish entry or closure.

### Check other asset evidence

```bash
python3 -I -B "$tool" search "${us[@]}" --kind landfill --near 32.771292,-96.96002,10
python3 -I -B "$tool" search "${us[@]}" --county 48113 --kind transfer
python3 -I -B "$tool" show hh:1000090 "${us[@]}" --year 2010
python3 -I -B "$tool" gaps "${us[@]}" --kind landfill --state ME
python3 -I -B "$tool" show eia:50290 "${us[@]}" --energy-year 2025
python3 -I -B "$tool" summary "${us[@]}" | jq .power_trends.MSW
python3 -I -B "$tool" search "${ma[@]}" --kind landfill --status Active --waste-category MSW
python3 -I -B "$tool" show ma:172356 "${ma[@]}"
```

See [filing and geography rules](../README.md#read-the-evidence) and
[power and Massachusetts definitions](../README.md#inspect-fuel-use-and-state-facility-records).
The Massachusetts view contains 1,410 master accounts, 298 additional GIS accounts and nine
recycling reports. The 672 disposal polygons have their own vintage, and 30 match a possible
default area. Keep the 122,942.97 tons of reported recycling residue across the listed
destinations together. There is no defensible allocation to individual destinations in those rows.

## Reproduce the edition

The [base reader](../tools/decision_checks/asset_sources.py) uses the retained BD-000 T1
WARCs and CDX files for GHGRP, LMOP, RIMOM and EFOM. RCRA location lookup additionally
requires the BD-000 ECHO WARC. See [the original capture](../tools/week1_capture/).
Use Python 3, Bash and jq. Only acquisition uses the network and GNU Wget with WARC support.

### Acquire or reuse the four captures

These four captures build the two inventories. The studies below add two USGS observations
and a NOAA observation.

For a fresh acquisition use a new private directory. The [debris collector](../tools/week1_capture/debris.py)
compares the server edit times, full ID lists and counts before and after paging the
[EPA facility layer](https://services.arcgis.com/cJ9YHowT8TU7DUyn/arcgis/rest/services/EPA_Disaster_Debris_Recovery_Data/FeatureServer/0).
It also captures the [2024 Census outlines](https://www.census.gov/geographies/mapping-files/time-series/geo/carto-boundary-file.html).
A changed release requires review. In particular, EPA can retire an earlier production download.

```bash
set -euo pipefail
umask 077
inputs=$(mktemp -d data/atlas-inputs.XXXXXXXX)
debris="$inputs/release"
eia="$inputs/eia"
massdep="$inputs/massdep"
rcra="$inputs/rcra"
python3 -I -B tools/week1_capture/debris.py --fetch "$debris" | tee "$debris.pin"
for scope in eia massdep rcra; do
  python3 -I -B tools/week1_capture/operations.py "$scope" --fetch "$inputs/$scope" | tee "$inputs/$scope.pin"
done
```

For an offline replay, skip acquisition. Set `debris`, `eia`, `massdep` and `rcra` to the four
original directories. Each has an adjacent receipt with the suffix `.pin`. Retain the
capture directories and their receipts with the original archives. A new download may
have identical data but a different observation time and capture pin.

### Build the indexes

```bash
set -euo pipefail
umask 077
out=$(mktemp -d data/atlas-build.XXXXXXXX)
tool=tools/decision_checks/us_assets.py
python3 -I -B "$tool" build --capture "$debris" --pin "$(jq -er .pin "$debris.pin")" \
  --out "$out/base.json" | tee "$out/base.receipt"
for scope in eia massdep rcra; do
  case "$scope" in
    eia) source_dir="$eia"; parent=base ;;
    massdep) source_dir="$massdep"; parent=base ;;
    rcra) source_dir="$rcra"; parent=eia ;;
  esac
  cut=$(jq -ers 'map(.known_from) | max' "$out/$parent.receipt" "$source_dir.pin")
  python3 -I -B "$tool" extend --source "$scope" --index "$out/$parent.json" \
    --pin "$(jq -er .pin "$out/$parent.receipt")" --capture "$source_dir" \
    --receipt "$(jq -er .pin "$source_dir.pin")" --as-of "$cut" \
    --out "$out/$scope.json" | tee "$out/$scope.receipt"
done
```

The base and EIA indexes are required build inputs and regression targets. Neither is a
current edition. Extend the base with EIA, then extend EIA with RCRA. Build Massachusetts
from the original base using only its Census geography. The state reader and national
reader reject each other's data. Each step uses the later of its input cutoffs.

### Add terrain and verify inputs

For the full edition, [prepare the terrain study](landfill-physics.md#build-the-terrain-study)
now using the same Bash session and `out` directory. This adds a fifth, separately pinned
USGS observation. Next [build the precipitation study](precipitation.md#build-and-audit)
with a sixth observation from NOAA. Then [build the gas study](landfill-gas.md#build-and-inspect)
from the national index and the existing municipal and industrial EPA archive.
[Capture and sample the national terrain](national-terrain.md#build-and-replay) using the
national inventory. It adds a seventh observation and reuses the nine verified storm runs
from the state study. [Build airspace history](landfill-airspace.md#build-and-inspect)
from the same national inventory and retained EPA inputs. Then [replay the lidar archive](landfill-lidar.md#build-and-replay)
in the same session. This sets the geospatial Python command, the archive directory and the source receipt used below.
Finally, [build the EMIT comparison](landfill-plumes.md#build-the-comparison) to set `emit_archive` and
`emit_pin` and create the ninth study from the same inventory and gas history.
Use the same pinned external solver throughout. Keep partial previews under separate
scratch roots. The publisher refuses to drop a previously published view.

The replay scripts below check the retained December observation. A later source release
may change measured populations and must be investigated separately. Keep the raw logs local.

```bash
"${geo[@]}" -m unittest discover -s tools/week1_capture -v
"${geo[@]}" -m unittest discover -s tools/decision_checks -v
python3 -I -B tests/e2e/bd-040/national.py --index "$out/base.json" --pin "$(jq -er .pin "$out/base.receipt")"
python3 -I -B tests/e2e/bd-140/operations.py --federal "$out/eia.json" --federal-pin "$(jq -er .pin "$out/eia.receipt")" \
  --state "$out/massdep.json" --state-pin "$(jq -er .pin "$out/massdep.receipt")"
python3 -I -B tests/e2e/bd-140/flows.py --index "$out/rcra.json" --pin "$(jq -er .pin "$out/rcra.receipt")" --capture "$rcra"
publisher=tools/decision_checks/atlas_release.py
cut=$(jq -ers 'map(.known_from) | max' "$out/rcra.receipt" "$out/massdep.receipt" "$out/terrain.receipt" "$out/weather.receipt" "$out/methane.receipt" "$out/relief.receipt" "$out/airspace.receipt" "$out/lidar.receipt" "$out/plumes.receipt")
"${geo[@]}" "$publisher" publish --national "$out/rcra.json" \
  --national-pin "$(jq -er .pin "$out/rcra.receipt")" --massachusetts "$out/massdep.json" \
  --massachusetts-pin "$(jq -er .pin "$out/massdep.receipt")" --as-of "$cut" \
  --terrain "$out/terrain.json" --terrain-pin "$(jq -er .pin "$out/terrain.receipt")" \
  --weather "$out/weather.json" --weather-pin "$(jq -er .pin "$out/weather.receipt")" \
  --methane "$out/methane.json" --methane-pin "$(jq -er .pin "$out/methane.receipt")" \
  --relief "$out/relief.json" --relief-pin "$(jq -er .pin "$out/relief.receipt")" \
  --airspace "$out/airspace.json" --airspace-pin "$(jq -er .pin "$out/airspace.receipt")" \
  --lidar "$out/lidar.json" --lidar-pin "$(jq -er .pin "$out/lidar.receipt")" \
  --lidar-archive "$opr" --lidar-receipt "$opr_pin" \
  --plumes "$out/plumes.json" --plumes-pin "$(jq -er .pin "$out/plumes.receipt")" \
  --plumes-archive "$emit_archive" --plumes-receipt "$emit_pin" \
  --renderer "$HOME/projects/franken_threed" | tee "$out/edition.receipt"
release=$(jq -er .release "$out/edition.receipt")
python3 -I -B "$publisher" verify --expect "$release"
```

The [publisher](../tools/decision_checks/atlas_release.py) writes only local files. It checks
pins, dates, scopes, source coverage, shared base, terrain and gauge links and claim limits.
It reconstructs the methane and airspace studies from the national inventory and archived EPA data and
checks the solver traces before publishing. The US terrain receipt binds the national
inventory and the storm study. For lidar, the publisher checks the separate archive receipt,
derives the windows again and reopens the source tiles. For EMIT it replays the CMR searches,
verifies each NASA preview and reconstructs the spatial comparisons.
A full release contains a landing page, nine JSON
files with matching HTML views and a manifest. Its name is the manifest's
SHA-256. After verifying every file it switches one relative `current` symlink. Repeating the
same inputs reuses the same edition. A capture cutoff regression in any view, conflicting
indexes at one cutoff, an unmanaged pointer or a damaged current edition stops promotion.
A template change requires republishing even when both inventories are unchanged.

Save the promotion receipt outside the release directory. Verification detects damaged files
and template drift. A stored external pin also guards against a pointer to another intact
edition. If verification fails, preserve the suspect files, rebuild into a fresh `--root`
and compare with the saved receipt before using that copy. For inspection of a prior edition
use its digest path, where maps show **Snapshot**. A direct `us_assets.py atlas` render is
marked **Preview**. Reopen the current path after publication to refresh an already open tab.

To exercise the real browser, install Chrome and the Playwright Python package in the test
environment. The atlas itself needs neither Python nor Playwright once built. The optional
[offline browser replay](../tests/e2e/bd-140/atlas_browser.py) checks the pins, two viewport
widths, filters, drilldowns and both maps, and fails on page errors or network requests.

```bash
FWASTE_E2E_RUN_ID="atlas-$(date -u +%Y%m%dT%H%M%SZ)" python3 -I -B tests/e2e/harness.py step \
  --gate GATE-DATA-02 --bead BD-140 --step atlas-browser --timeout 100 -- \
  python3 -I -B tests/e2e/bd-140/atlas_browser.py --expect "$release"
```

## Remaining evidence for a national twin

For repeat lidar, see [the coverage table and gate limits](landfill-lidar.md#coverage).
The state comparison still needs matched operating periods, measured occupied volume
and an independently checked site boundary.

For methane, [the overpass history](landfill-plumes.md#coverage-and-ambiguity) distinguishes
potential viewing opportunities from evidence of a plume. Source attribution and a qualified
annualization interval remain unresolved.

### Where to check state records first

These six states have the most county outlines without a landfill point in this edition.
Together they account for 497 of the 1,236 such outlines. The ranking depends on the number
of county equivalents in each state. It measures a map gap, not a shortage of disposal capacity.
The last three columns count records across each whole state.

| State | Outlines without a landfill point | All outlines | Landfill records | Debris transfers | Records missing points, all types |
|---|---:|---:|---:|---:|---:|
| TX | 152 | 254 | 387 | 105 | 11 |
| GA | 85 | 159 | 229 | 350 | 93 |
| MO | 77 | 115 | 161 | 71 | 63 |
| KY | 66 | 120 | 164 | 138 | 6 |
| VA | 64 | 133 | 186 | 59 | 3 |
| IL | 53 | 102 | 223 | 32 | 10 |

Use **Coverage table → Landfill gaps** to inspect the evidence before acquiring more data.
Check reported county names on unlocated records, then look for transfer records in the same
county. An outbound transfer may lead to a facility in another county or state. For territories
without outlines, start with the source records directly. The inventory includes three in
American Samoa, 16 in Guam, four in the Northern Mariana Islands and five in the US Virgin
Islands. Puerto Rico has 118 records and county-equivalent outlines.

### Evidence needed for stronger claims

| Priority | Evidence still needed | How to test it |
|---|---|---|
| [Identity and geometry](../planning/beads_gen/desc/BD-040b.md) | Independent site, unit, permit, polygon and time relations for shared IDs and co-located facilities | Keep the 1,119 unique HH–LMOP links visible against the 1,120 target. Inspect the five unmatched reporters and the two-candidate reporter without resolving them by distance. |
| [State adapters](../planning/beads_gen/desc/BD-140.md) | Dated operating registers and closure histories for the remaining states, including transfer, C&D, ash and industrial facilities | Reconcile each original account population, compare state names and counties with federal leads, check statuses against permits, and retain missing classes as unknown. |
| [Facility cards](../planning/beads_gen/desc/BD-043.md) | Unit-specific permitted capacity, airspace surveys, accepted materials, ownership and effective operating periods | Replay a dated conflict between sources. Preserve alternative quantities and refuse unsupported point estimates. |
| [Observed operations](../planning/beads_gen/desc/BD-136a.md) | Consented gate tickets, origin evidence, transfers, residues and final disposition | Reconcile scale tickets to receipts and inventories without counting a transfer twice. Preserve unexplained residuals. |
| [Hazardous scope](../planning/beads_gen/desc/BD-162.md) | Reviewed source roles and scope evidence | Keep the RCRA catalogue descriptive. Do not derive operational authorizations from historical methods. |

The atlas is an offline research surface. These checks supply no independent GateRecord,
engineering certification, export clearance or decision-grade estimate.
