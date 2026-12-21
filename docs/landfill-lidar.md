# Repeat lidar at landfill program locations

Open **Surface change** from `data/atlas/current/index.html` or a US landfill
record. The national map and lidar page carry the same program ID. **US terrain**
shows the surrounding relief and storm scenarios. **Airspace history** shows
modeled placements. Only **Surface change** compares two dated elevation grids.

## Three checks to try

1. Start at **Juniper Ridge Landfill** (`lmop:11240`). Select **Difference**.
   The high rust-colored area contributed most of the rise. Click a cell in
   that area or move the crosshair with the arrow keys. The section shows the
   earlier and later elevations through that row. Drag the 3D view to rotate,
   scroll to zoom, and select **True scale** to turn off vertical exaggeration.
2. In **What if the program point moves?**, open the other program's coordinate
   (`hh:1005253`). The address and reporter ID link the records, but their
   points are 2,334 m apart. The same two projects give opposite signs. The
   two maps in this comparison share a color scale. Each main view sets its
   own scale using the 98th percentile of absolute change, with a 0.1 m floor.
   Only the colors saturate.
3. Search for `lmop:897`, Wayne County Landfill. Slide the width from 200 m
   to 1,000 m. The net moves from −831.4 to +28,517.1 m³, including a
   sign change between 400 and 600 m. Both surveys cover the full square.
   Even complete observations can be sensitive to the choice of boundary.

The squares at Juniper Ridge have different masks. The two collection windows
extend from May 13, 2021 through May 11, 2022 and April 28 through May 18, 2023.
These are project periods. The flight dates over an individual cell are unknown.

| 1 km square | Earlier / later cells | Paired area | Rise | Fall | Net | Median change |
|---|---:|---:|---:|---:|---:|---:|
| LMOP 11240 | 10,000 / 7,849 | 78.49 ha | 1,358,378.2 m³ | 81,900.8 m³ | +1,276,477.4 m³ | +13 mm |
| HH 1005253 | 5,287 / 10,000 | 52.87 ha | 1,118.7 m³ | 20,214.1 m³ | −19,095.4 m³ | −20 mm |

Neither coordinate establishes the edge of the waste body. Grading, stockpiles,
roads, vegetation treatment and changes in bare-earth classification can all
affect the comparison. Do not combine these totals or interpret the difference
as intake, excavated waste, settlement or available capacity.

## Coverage

The retained [USGS work-unit inventory](https://www.usgs.gov/3d-elevation-program/3dep-spatial-metadata)
contains 3,325 work units. The reader skips 432 IfSAR units. A spatial join
finds 1,928 lidar work units containing at least one reported point. It projects
the coordinates into the inventory's NAD83 frame and uses strict polygon
interiors, preserving holes and disconnected areas. A point on an edge is
excluded. No distance buffer resolves an uncertain location.

The 7,595 records include 322 without a point. The other 7,273 use 7,010
distinct coordinates. A record counts once per column, however many projects
cover it. Columns describe separate tests. **Short** means a repeat with a
maximum elapsed time of six calendar years. **Aligned** means a repeat with
compatible source metadata, irrespective of span. **Both** requires one pair
to pass both tests. The last column counts records with actual paired cells,
including the two comparisons with a longer possible span.

| Population | Records | Inside lidar | Repeat | Short | Aligned | Both | Compared |
|---|---:|---:|---:|---:|---:|---:|---:|
| All | 7,595 | 7,051 | 4,184 | 1,004 | 47 | 45 | 26 |
| 2023 municipal with reported annual disposal | 926 | 916 | 557 | 131 | 5 | 5 | 2 |
| First 50 by annual disposal | 50 | 50 | 37 | 8 | 0 | 0 | 0 |
| First 50 among repeats | 50 | 50 | 50 | 16 | 0 | 0 | 0 |
| Michigan | 179 | 179 | 72 | 21 | 0 | 0 | 0 |
| Ohio | 213 | 213 | 213 | 14 | 0 | 0 | 0 |
| Illinois | 223 | 215 | 187 | 64 | 0 | 0 | 0 |
| Georgia | 229 | 225 | 109 | 26 | 3 | 3 | 3 |
| North Carolina | 314 | 300 | 239 | 66 | 0 | 0 | 0 |
| California | 569 | 547 | 276 | 126 | 7 | 7 | 2 |

The two top 50 lists rank HH reporting IDs by descending 2023 annual disposal
using decimal tons, then ascending numeric ID. The first list tests coverage
without selecting on availability. The second is the repeat-project inventory
for the T-3 investigation. Missing annual amounts never become zero. Neither
list resolves individual facilities or demonstrates a usable DEM at 50 sites.

### From project to source tile

The [USGS data dictionary](https://www.usgs.gov/ngp-standards-and-specifications/wesm-data-dictionary-general-attributes)
defines the source fields. Use **Survey dates and exclusions** and **Source files
and checksums** to see the evidence for each record.

* A repeat requires different project IDs and names and a later start strictly
  after the earlier end. The work-unit name keys the metadata because the
  numeric work-unit ID can repeat.
* Each source DEM must be listed as `Meets` with a publication date, project
  link and nominal 0.5 or 1 m spacing. Both must specify the same horizontal
  EPSG code, NAVD88 metre heights (5703) and the same supported geoid
  (GEOID12A, GEOID12B or GEOID18). Among eligible pairs take a short pair
  first, then the most recent end dates, then work-unit names. No selection
  uses measured elevations.
* The [capture reader](../tools/week1_capture/lidar_capture.py) parses 41 VRT
  tile lists as XML and reads 174 original GeoTIFFs. It never runs the VRT as
  a raster. In 18 records at least one list lacked matching horizontal and
  vertical CRS codes. In three more, the grid did not match the advertised
  spacing or orientation. These 21 records retain the failed checks.
* For accepted pairs, the list establishes the compound reference. A 2D tile
  CRS is accepted only with that project evidence, matching projected CRS and
  an explicit metre band. A conflicting geoid label fails the list. The
  reader checks file hashes and lengths, the exact tile bounds, pixel
  alignment, band type, scale, offset and valid data. Conflicting overlaps
  stop the build.
* A 1 km square is centered on a point rounded to the nearest projected 10 m.
  Each 10 m cell averages 100 or 400 native samples. A single missing sample
  masks that cell for that date. Only common cells enter the comparison.
  The displayed 3D columns have a shared artificial floor. Their tops carry
  elevation or signed change. A measured zero remains visible.

There are **219,005 paired cell observations** across the 26 record windows.
Twelve are complete. Only 25 combinations of project pair and grid origin
are distinct. Nearby squares may also overlap. The sum does not measure
unique ground area. Six records have both a positive and a negative net
across the 41 nested widths.

## Volume and sensitivity

The [study builder](../tools/decision_checks/lidar.py) stores rounded millimetres.
This encoding precision says nothing about field accuracy. For each shared cell,
multiply later minus earlier elevation by the 100 m² cell area. A millimetre
contributes 0.1 m³. Sum positive changes for rise and the magnitude of negative
changes for fall. Their difference is the signed net. With no common cells the
answer is unavailable. The outer 100 m rim median always refers to the original
1 km square. It is a diagnostic, without an assumption of stable ground.

For a square with N paired cells, a common one-centimetre height error changes
the integral by N cubic metres. The default ±5 cm scenario shifts the HH example
by ±26,435 m³, enough to include zero. At LMOP the same assumption shifts it by
±39,245 m³. The ranges describe changes in the stated assumptions and have no
statistical confidence level.

The optional uniform settlement control assumes an ultimate distance S in
centimetres, beginning at the first survey. It starts at zero. The response
R uses the [checked FrankenSim traces](landfill-airspace.md#physical-assumptions-and-checks)
at 2, 8 or 30 years. The two project periods bound elapsed time between
352 and 735 days at Juniper Ridge. Round outward to half-year samples using
365.25 days per year. With bias magnitude B in centimetres the scenario is

```text
low  = net + N × (S × R(earliest sample) − B)
high = net + N × (S × R(latest sample)   + B)
```

Changing these inputs leaves the observed levels and raw integral untouched.
There is no site calibration, stable control survey or authorization to refill.

[BD-145](../planning/beads_gen/desc/BD-145.md) remains open. The five measured
program records in the six predeclared states still need independently linked
sites and cells, period-specific boundaries and state cubic-yard series.
GATE-REMOTE-01 needs at least 70% interval overlap, a better held-out
Winkler score at α = 0.1 than the state AUF baseline and a resolved held-out
cell-timing decision. No DEM member is admitted. This study does not supply
an EMIT plume member or an independent GateRecord.

## Build and replay

Continue in Bash from [the atlas build session](us-waste-twin.md#reproduce-the-edition)
after building the national and airspace inputs. Use the retained private directory
containing `WESM.gpkg`, `date`, `digest`, `catalog.pin`, `opr/` and `opr.pin`.
The recorded date is the end of the completed download in UTC. Check that the
receipt pins match your independently retained copies. This release used
the following source digests.

| Evidence | SHA-256 |
|---|---|
| WESM, 3,906,363,392 bytes | `3c4dad03b7f0f3591256eca93254ca0b34b5612531ac6b3f4a9ea408d846eb51` |
| Intersection catalog | `0bebceeb852b6a2875ad98dc1ad6b92c49f00a0f6063c613a48dcd0996c68b6a` |
| Original resolution product manifest | `fc34d712b2f79bad5eea7a00e92f0f2dbd0b8b7adf5ac142f92f1e91998295d5` |

The catalog binds the source file, capture time and national inventory. The
OPR manifest binds the catalog and every source file. Use Python 3.11 with
the packages below. After provisioning them, add `--offline` to `uv run` for
a disconnected replay. The installed HTML does not need Python.

```bash
set -euo pipefail
umask 077
export PROJ_NETWORK=OFF
lidar=tools/decision_checks/lidar.py
geo=(uv run --no-project --python 3.11 --with rasterio==1.4.3 --with pyproj==3.7.2 --with shapely==2.1.2 python -I -B)
source_dir=${LIDAR_CAPTURE:?Set LIDAR_CAPTURE to the retained private lidar directory}
opr="$source_dir/opr"
opr_pin=$(jq -er .pin "$source_dir/opr.pin")
national=(--national "$out/rcra.json" --national-pin "$(jq -er .pin "$out/rcra.receipt")")
cut=$(jq -ers 'map(.known_from) | max' "$out/rcra.receipt" "$out/airspace.receipt" "$source_dir/opr.pin")
"${geo[@]}" "$lidar" inventory "${national[@]}" --as-of "$cut" \
  --wesm "$source_dir/WESM.gpkg" --sha256 "$(awk 'NR==1{print $1}' "$source_dir/digest")" \
  --captured-at "$(cat "$source_dir/date")" --out "$out/work-units.json" | tee "$out/work-units.receipt"
catalog_pin=$(jq -er .pin "$out/work-units.receipt")
test "$catalog_pin" = "$(jq -er .pin "$source_dir/catalog.pin")"
"${geo[@]}" "$lidar" build "${national[@]}" --as-of "$cut" \
  --catalog "$out/work-units.json" --catalog-pin "$catalog_pin" \
  --airspace "$out/airspace.json" --airspace-pin "$(jq -er .pin "$out/airspace.receipt")" \
  --archive "$opr" --receipt "$opr_pin" --out "$out/lidar.json" | tee "$out/lidar.receipt"
```

[Publish the full edition](us-waste-twin.md#add-terrain-and-verify-inputs) in the
same session. The publisher repeats tile selection and every grid calculation
using the separate OPR receipt. To repeat the polygon intersection, run
`inventory` again against the original GeoPackage. `verify` checks installed
files and software against the promotion receipt. It does not fetch observations.

### A new observation

The [USGS GeoPackage](https://prd-tnm.s3.amazonaws.com/StagedProducts/Elevation/metadata/WESM.gpkg)
changes as products are released. For a new observation, use a fresh private
directory and save the HTTP headers, complete file, SHA-256 and UTC completion
time before opening it. A partially written SQLite file can look malformed.
Repeat `inventory` with this timestamp and a cutoff admitting the new inputs.
Review the resulting cohorts and retain the new catalog receipt. Then run

```bash
"${geo[@]}" "$lidar" capture "${national[@]}" --as-of "$cut" \
  --catalog "$out/work-units.json" --catalog-pin "$catalog_pin" \
  --out "$out/opr" | tee "$out/opr.pin"
```

Capture uses five concurrent requests at most and a 128 MiB limit per tile
or tile list. Use a new directory on retry. Retain the manifest separately,
set `opr` to this directory and `opr_pin` to the returned pin. Advance the
build cutoff to include all observations before building. Omitting `--id`
uses the entire eligible cohort. A partial capture can support investigation
but cannot replace the full cohort in the atlas. Changed inputs require a new
review of the expected counts.

## Inspect an installed edition

Use the promotion receipt from the build, held outside the release store.
The lidar input first qualifies at `2026-12-21T02:13:17Z`. The combined
edition also needs the later [EMIT capture](landfill-plumes.md#build-the-comparison).
The inspection command returns the work-unit metadata and
source URLs, capture times, digital fingerprints, the 41 raw totals and
the scenario for the chosen width when available.

```bash
release=$(jq -er .release "$out/edition.receipt")
edition=$(python3 -I -B tools/decision_checks/atlas_release.py verify --expect "$release")
study=(--study data/atlas/current/lidar.json --pin "$(echo "$edition" | jq -er .views.lidar.pin)"
       --as-of "$(echo "$edition" | jq -er .views.lidar.known_from)")
python3 -I -B "$lidar" inspect "${study[@]}" --id lmop:11240
python3 -I -B "$lidar" inspect "${study[@]}" --id hh:1005253 --bias-cm 12 --settlement-cm 40 --tau 30
python3 -I -B "$lidar" inspect "${study[@]}" --id lmop:897 --width 400
python3 -I -B "$lidar" inspect "${study[@]}" --id hh:1007591
FWASTE_E2E_RUN_ID="local-$(uuidgen)" python3 -I -B tests/e2e/harness.py step \
  --gate GATE-REMOTE-01 --bead BD-145 --step lidar-browser --timeout 750 -- \
  uv run --no-project --python 3.11 --with playwright python -I -B tests/e2e/bd-140/lidar.py \
  --expect "$release" --all
```

The last inspection shows the missing compound reference in both Texas
project lists and returns a null difference. An unknown ID or early
cutoff returns `FWASTE-REF-253` (exit 5), a wrong study pin returns
`FWASTE-REF-530` (exit 8) and `--remaining-capacity` returns
`FWASTE-REF-909` (exit 3). A changed window with a newly calculated
study pin still fails source replay at publication.

The [Chrome test](../tests/e2e/bd-140/lidar.py) checks both ranking rules,
every excluded record, a touch-enabled phone viewport, offline navigation,
the settlement inputs and all 1,066 record-width combinations. Its direct
row sums check the rendered volume. It uses the original December cohort,
so a new release with different coverage requires investigation.
