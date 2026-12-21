# Methane from orbit

Open **Methane from orbit** from `data/atlas/current/index.html`, a national
landfill record or an [EPA gas history](landfill-gas.md). The map compares
reported points with outlines in NASA's Earth Surface Mineral Dust Source
Investigation (EMIT) catalog. A candidate is a location worth checking. A
single pass cannot establish who emitted the methane or how much a facility
emitted over a year.

## Explore two contrasting cases

**Forward Landfill, California.** Start with Forward Landfill
(`hh:1004010`) and a 1 km radius. The 27 enhancement scenes containing the
point come from 24 orbits. Nine of those orbits have nearby plume complexes.
Choose #323 on June 22, 2023. Use **Fit outline**, then **Local**, toggle
**Relief** and compare the other program locations. The municipal point
is about 10 m outside the catalog outline. Three other points fall inside.
These identifiers may refer to related operations. None identifies an emitter.

* Read the **NASA preview** in its own crop. The archive preserves the original
  PNG. It has no quantitative color scale in this viewer. The map uses the
  catalog polygon, with [USGS elevation](national-terrain.md) for context where
  available. The image is never stretched onto that terrain.
* Inspect orbit `2317313`. Two source scenes start at 19:32:01 and 19:32:13 UTC.
  Their cloud cover fields are 16% and 5%. The plume product reports 4%. The
  products cover different areas. None of those values establishes visibility
  at a specific location.
* The 2023 HH filing gives 23,224.26 metric tonnes of modeled methane generation,
  20,502.72 recovered and 4,362.73 emitted. These are separate annual fields.
  Open **Landfill gas** to inspect the underlying methods and model. The
  satellite pass contributes nothing to the arithmetic of those fields.

**Newton County Landfill, Indiana.** Select the example in **National comparison**.
The municipal record `hh:1003691` and `lmop:2421` share an address match and
a GHGRP identifier, yet their reported locations are 6,568 m apart. Switching
locations changes the selection at 1 km from zero complexes to five. Complex
#3397 is just inside the second threshold at about 999.75 m. Try 500 m and then
2 km. Investigate a permit boundary and the source of each coordinate before
choosing which location to use. Zero nearby outlines cannot establish zero emissions.

## Coverage and ambiguity

The December 21, 2026 capture covers 39,005 enhancement scenes and 663 plume
complexes from three search boxes, including areas outside the US. All 663
images are searchable via **All NASA complexes**. The register has 7,595
landfill program records. The 7,273 located records occupy 7,010 distinct
coordinates. Of those records, 7,031 have a scene containing the point and
242 have none. Another 322 records lack a point. They remain in the selector.

| Radius | Distinct coordinates near an outline | Program records | Records near multiple orbits | Complexes | Complexes near multiple records | Record–complex links | Links sharing a source scene |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 250 m | 139 | 147 | 25 | 80 | 62 | 214 | 214 |
| 500 m | 155 | 164 | 30 | 88 | 72 | 243 | 243 |
| **1 km** | **191** | **200** | **44** | **99** | **90** | **312** | **312** |
| 2 km | 216 | 227 | 54 | 109 | 102 | 370 | 370 |
| 5 km | 248 | 263 | 61 | 119 | 112 | 446 | 441 |

The primary radius was fixed at 1 km before comparing results. A shared scene
means at least one enhancement scene listed by that plume also contains the
program point. At 5 km, five links fail this check. They still appear as
nearby. The counts describe proximity, with no inference about wind direction,
source location, site control or operating status.

There are 2,634 direct candidate pairs between landfill records in the
[national register](us-waste-twin.md), of which 2,632 have both coordinates.
At 1 km, 46 pairs have different sets of nearby complexes and 36 change between
some and none. Among 1,330 located pairs with a GHGRP match, 19 have different
sets and 14 switch between some and none. **Coordinates change result**
retains these differences without merging records or picking a preferred point.

## What is being compared

The [NASA guide](https://github.com/emit-sds/emit-sds-tgp/blob/develop/docs/EMIT_L2B_TRACE_GAS_User_Guide.md)
describes the [V002 enhancement product](https://doi.org/10.5067/EMIT/EMITL2BCH4ENH.002)
and [V002 plume complexes](https://doi.org/10.5067/EMIT/EMITL2BCH4PLM.002).
The [reader](../tools/decision_checks/plumes.py) uses granule metadata in
NASA's Common Metadata Repository (CMR) and the public LP DAAC previews.
The collection time, catalog revision and date the reader obtained the
information are separate. Later revisions can describe earlier acquisitions.
The archive does not reconstruct the public information set on an earlier date.

1. Preserve the catalog polygons and unwrap longitudes across the antimeridian
   for 22 footprints. Require a closed, valid ring. A point must be strictly
   inside an enhancement scene to count as covered. Multiple scenes from the
   same orbit count once per coordinate. In particular, an orbit that crosses
   UTC midnight still counts once.
2. Resolve the exact source scene IDs in each complex. Of 663 complexes,
   631 cite one scene and 32 cite two. Check spatial intersection, orbit and
   time. Keep each product's cloud and solar fields. Of 695 links, 689 have
   different cloud fields and 97 have at least one different solar angle.
3. At each point project plume vertices into a local plane using the WGS84
   inverse geodesic azimuth and distance. Measure to the polygon with straight
   edges between projected vertices. Interior points have distance zero.
   Round upward to whole millimetres before the inclusive comparison at
   each radius. Millimetres encode threshold decisions, with no implication
   of millimetre positional accuracy.
4. Retain the 19,366 enhancement scenes that cover a point or are cited by
   a complex. They yield 124,496 distinct coordinate–orbit pairs, or 129,884
   record–orbit pairs after accounting for shared points. An orbit count
   measures possible observations. The fraction with nearby outlines would
   confound visibility, screening, sampling times, detection limits and
   intermittent emission.

No protected raster or plume flux data enter this comparison. Raw radiance,
retrieval masks, local wind fields, source attribution, calibrated detection
limits and a sampling model would be needed to investigate rates. Per
[BD-145](../planning/beads_gen/desc/BD-145.md), the annualization question
stays open. The reader leaves both `annual_interval` and `rate_kg_h` null.
It refuses `--as-annual` with `FWASTE-REF-908` and `--add-to-model` with
`FWASTE-REF-130`. Both return exit 3 and a runnable inspection command.
No gate, decision or export authorization follows from this study.

## Build the comparison

Continue in the [Bash build session](us-waste-twin.md#add-terrain-and-verify-inputs)
after [landfill gas](landfill-gas.md) and [lidar](landfill-lidar.md#build-and-replay).
Set `EMIT_CAPTURE` to the retained private directory containing `cmr/`,
`browse/`, `cmr.receipt` and `browse.receipt`. Retain the original receipts
separately from the files they authenticate. Replay needs no network access.

| Input | Retained SHA-256 |
|---|---|
| CMR manifest | `6ab94e902f867187947dcb81febdf51b1f94a8c2bb91790df97e6e0e6a08832b` |
| Preview manifest binding that CMR manifest | `a3a578e90adce5e677bd37b51e80286637dcd13b12279d2cd82ae964df6291a0` |
| Study at `2026-12-21T03:20:00Z` | `a85f21d1cb1038b269c15b5ec5ed373cb31a610de972dc37324e1ec7c553f18e` |

```bash
set -euo pipefail
umask 077
emit_archive=${EMIT_CAPTURE:?Set EMIT_CAPTURE to the private EMIT capture directory}
emit_pin=$(jq -er .pin "$emit_archive/browse.receipt")
plumes=tools/decision_checks/plumes.py
cut=$(jq -ers 'map(.known_from) | max' "$out/rcra.receipt" "$out/methane.receipt" "$emit_archive/browse.receipt")
"${geo[@]}" "$plumes" build --national "$out/rcra.json" \
  --national-pin "$(jq -er .pin "$out/rcra.receipt")" \
  --methane "$out/methane.json" --methane-pin "$(jq -er .pin "$out/methane.receipt")" \
  --archive "$emit_archive" --receipt "$emit_pin" --as-of "$cut" \
  --out "$out/plumes.json" | tee "$out/plumes.receipt"
```

Return to [publish the combined edition](us-waste-twin.md#add-terrain-and-verify-inputs).
The publisher reopens the original archive, reconstructs the study, and compares
canonical bytes before switching the single `current` pointer. A fresh digest
on an altered study cannot replace that source check. Preserve the local source
archives and logs. A historical release path stays a snapshot. After publication
reload `data/atlas/current/index.html` to see the installed edition.

## Inspect and verify

Use the external promotion receipt. The `inspect` command returns the selected
record, every covering scene, the candidate records by complex and the filing
history where present. Add `--original-rows` to retrieve the cited CMR entries
and verify each selected preview. For Forward at 1 km this recovers 36 entries.
Add `--plume 323` to focus on one complex and its context.

```bash
release=$(jq -er .release "$out/edition.receipt")
edition=$(python3 -I -B tools/decision_checks/atlas_release.py verify --expect "$release")
study=(--study data/atlas/current/plumes.json --pin "$(echo "$edition" | jq -er .views.plumes.pin)"
       --as-of "$(echo "$edition" | jq -er .views.plumes.known_from)")
python3 -I -B "$plumes" inspect "${study[@]}" --id hh:1004010 --radius 1000 \
  --original-rows "$emit_archive" | jq '{screen,originals:(.citations|length),annual_interval,rate_kg_h}'
for id in hh:1003691 lmop:2421; do
  python3 -I -B "$plumes" inspect "${study[@]}" --id "$id" --radius 1000 | jq '{id,screen}'
done
export FWASTE_E2E_RUN_ID="remote-$(date -u +%Y%m%dT%H%M%SZ)"
step=(python3 -I -B tests/e2e/harness.py step --gate GATE-REMOTE-01 --bead BD-145)
"${step[@]}" --step emit-sources --timeout 300 -- "${geo[@]}" \
  tests/e2e/bd-140/emit_sources.py --expect "$release" --archive "$emit_archive"
"${step[@]}" --step plume-browser --timeout 750 -- python3 -I -B \
  tests/e2e/bd-140/plumes.py --expect "$release" --all
```

The [source replay](../tests/e2e/bd-140/emit_sources.py) checks the original
pages using a second point-in-polygon calculation and segment distances.
The [browser replay](../tests/e2e/bd-140/plumes.py) needs Chrome and Playwright.
It exercises every record at 1 km, all four other radii for the 263 records
near any outline at 5 km, and every preview. It checks offline operation,
alternate coordinates, program links and the narrow screen layout.
These are local checks. Independent verification and the held-out
[landfill survey gate](landfill-lidar.md#coverage) remain open.

## Capture a new observation

Only this step contacts NASA. Use a new private directory. The
[capture tool](../tools/week1_capture/emit_capture.py) requests the PLM and
ENH V002 collections from July 1, 2022 through November 30, 2026 UTC.
The boxes are west, south, east, north in degrees. They are
`(-180,15,-60,74)`, `(140,10,180,74)` and `(-175,-20,-165,-10)`.
The fixed range and boxes make the search reproducible. The upstream catalog
can still change. Investigate any changed population before accepting it.

```bash
set -euo pipefail
umask 077
fresh=$(mktemp -d data/emit.XXXXXXXX)
capture=tools/week1_capture/emit_capture.py
python3 -I -B "$capture" --out "$fresh/cmr" | tee "$fresh/cmr.receipt"
python3 -I -B "$capture" --cmr "$fresh/cmr" --cmr-pin "$(jq -er .pin "$fresh/cmr.receipt")" \
  --out "$fresh/browse" | tee "$fresh/browse.receipt"
```

The retained observation has 43 response pages, including the two empty
terminal pages. The reader follows [CMR Search After](https://cmr.earthdata.nasa.gov/search/site/docs/search/api.html)
and checks the result count, cursor, ordering and unique granules. A catalog
revision must fall between the end of the observation and the capture of its
own page at whole-second precision. Previews must follow the catalog. Every
PNG has a NASA SHA-512 checksum and a locally calculated SHA-256 digest.
The downloader saves public identifiers and file receipts. It omits temporary
redirect queries. A new capture has its own timestamp even if the observations
are unchanged.
