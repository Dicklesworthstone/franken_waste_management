# US terrain and runoff

Open **US terrain** from [the current atlas](us-waste-twin.md) or from a US landfill
record. Start with **Badlands Sanitary Landfill** in Moreno Valley, California
(`hh:1000046`). Its reported point lies at a sampled elevation of 736.4 m. The ground
in the window ranges from 600.6 m to 787.5 m. Click on a ridge, switch the section
to north–south and follow the dark blue path. Use the arrow keys with the canvas
focused to move by 25 m. **Center probe** returns to the reported location.

The orange marker belongs to a source record. A 1.6 km square centered there can
include roads, hills, water, other operations and land outside the facility. A
coordinate can identify an office, gate or approximate reporting location. This
view provides no estimate of fill depth, remaining airspace, capacity, permitted
extent or ownership. For mapped disposal areas, use the separate
[Massachusetts polygon study](landfill-physics.md). Keep all captures, data and HTML local.

## Coverage at the retained cutoff

The national inventory contains 34,267 domestic records across 50 states, DC and five
territories. The screen includes every domestic record with at least one landfill
subtype. The five contributing programs supply 3,395 disaster debris records, 2,641
LMOP listings, 1,335 municipal HH records, 193 industrial TT records and 31 RCRA
receivers. The terrain capture closed at `2026-12-21T00:44:48Z`. This is the time
the observation was available locally. The source tiles have different vintages.

| Measurement | Count | Interpretation |
|---|---:|---|
| Eligible records | 7,595 | Program IDs remain separate even when the names or coordinates agree |
| Missing point | 322 | Searchable, with a link back to the record |
| Center elevation | 7,273 | Every located record has a usable center sample |
| Complete terrain | 7,270 | Full 65 × 65 grids available for 3D and storm replay |
| Distinct coordinates | 7,010 | Equal coordinates share a grid. Nearby coordinates remain separate |
| Multi-tile grids | 224 | Includes four-tile intersections |
| Complete distinct grids | 7,007 | Denominator for the drainage comparison |

Three partial grids preserve their valid samples. Gambell West has 3,705 valid
samples, Hyder has 2,511 and Camino Real has 4,095. Select **Partial** to see the
source, center and missing coverage. A partial grid cannot enter the 3D or
drainage model. The missing-point and partial states show `FWASTE-REF-253` and
a recovery action. A blank selection never substitutes another program.

## Read the storm comparison

For Badlands, choose 50 mm, 55% fast share and **End of rain**. The total over
the 2.56 km² square is 128,000 m³. The external FrankenSim run leaves 75,354.8 m³
in two stores, with 4,544.1 m³ of slow release and 48,101.2 m³ of fast release.
The display rounds each term separately. At 25 m spacing, the fast component
sends 26,728.1 m³ to grid edges and 21,373.0 m³ to internal stops. The share
reaching the edge changes from 55.6% to 37.9% when spacing doubles.

Open **Compare drainage sensitivity across the US**, run the comparison and
choose a jurisdiction and a minimum change. Results rank the absolute change in
edge share and show both percentages. The calculation uses unrounded values.
The population counts distinguish repeated program records from distinct points.

| Absolute change in percentage points | Distinct coordinates out of 7,007 | Records out of 7,270 |
|---|---:|---:|
| At least 10 | 2,565 | 2,662 |
| At least 25 | 550 | 579 |
| At least 50 | 46 | 47 |

These thresholds help prioritize better elevation surveys. A large difference can
come from lost channels, flats, the edge convention or rounding. A small
difference cannot validate the modeled route. No result gives flood probability
or measured discharge. Overlapping windows must never be summed as a national
water budget.

### How the view is calculated

1. The [collector](../tools/week1_capture/relief_tiles.py) reads the
   [USGS 3DEP one-third arc-second product](https://data.usgs.gov/datacatalog/data/USGS%3A3a81321b-c153-416f-98b7-cc8e5f0e17c3)
   by HTTP byte range. It parses the main TIFF directory and block tables,
   verifies the raster scale and origin, and includes bilinear neighbors across
   degree seams. It handles both pixel-center and pixel-area tie points. A changed
   ETag, inconsistent length, wrong content range or modified body fails the replay.
   The retained set has 939 tiles, 6,464 HTTP responses and 6,177,684,876 body
   bytes. Source URLs, headers, capture times and per-body SHA-256 hashes stay
   with the bytes. The receipt binds the ordered range digests to the national pin.
2. [The reader](../tools/decision_checks/relief.py) opens the retained blocks
   with Rasterio. It checks EPSG 4269 and uses source-native heights in metres.
   [USGS describes the datums and geographic grids](https://www.usgs.gov/faqs/what-projection-horizontal-datum-vertical-datum-and-resolution-a-usgs-digital-elevation-model).
   Vertical references vary, especially outside the contiguous states. Compare
   local relief within a window. A single national vertical reference and a
   common survey epoch have not been established.
3. The local grid uses the WGS84 parallel and meridian radii at the reported point.
   Geographic degrees are treated as coincident with the NAD83 raster for this
   screen. No survey-grade datum or epoch correction is inferred. Across the
   28,040 corners, the largest difference from the nominal 800√2 m geodesic
   radius is 0.104 m. That check measures grid construction only. It says nothing
   about the accuracy of the source coordinates or terrain.
4. Each sample uses all four neighboring elevations, with no extrapolation across
   missing cells. The reader rounds to decimetres, stores signed little-endian
   offsets from the minimum and reserves −32,768 for missing data. This precision
   is a storage choice. The source heights carry their own uncertainty.
5. The pinned FrankenThreeD WebAssembly marching-cubes runtime constructs the
   surface. Wall and floor geometry close the illustration. Use **True scale**
   to judge slopes. Vertical exaggeration affects only the display. The section
   reads the sampled grid and computes directional grade over the neighboring
   pair, using a one-sided difference at edges.
6. The atlas verifies the nine [external FrankenSim simulations](landfill-physics.md)
   before using their per-area traces. Uniform 25, 50 or 100 mm rain falls over
   six hours. Fast fractions of 20%, 55% or 85% feed two linear stores with 2 h
   and 36 h residence times. The replay shows half-hour increments through hour
   48. The site elevation does not tune those parameters. The nearby gauge link
   opens a separate observation, with its own distance and gaps.
7. The browser routes only the fast release. Each interior node contributes a
   full cell, each edge node a half cell and each corner a quarter cell.
   Flow takes the steepest strictly descending neighbor among eight, dividing
   diagonal drops by √2. Ties take the first neighbor in west-to-east then
   north-to-south order. Edges absorb flow. Flats and pits stop it. There is no
   travel time, overtopping, depression filling, subsurface transport or pipe
   network. The coarser run takes every second sample on the same extent.
   Both partitions must conserve the full area. The screen checks the water
   balance before display. Flow lines with at least 28 contributing cell
   equivalents are drawn alongside the selected probe path.

Better physical estimates require dated disposal boundaries, recent ground and
cap surveys, liner and drain networks, measured rain, flow and storage levels,
and tests against withheld events. Site-specific volumes should use the mapped
area and its survey date. Participation in the same EPA program cannot supply
those observations.

## Build and replay

Continue from the [inventory build](us-waste-twin.md#reproduce-the-edition) in
Bash with a private `out` directory and the pinned national inventory. The first
command group uses the network. Allow space for the retained ranges and the
resulting study. Back up the sealed directory and its receipt together.

```bash
umask 077
tool=tools/decision_checks/relief.py
national=(--national "$out/rcra.json" --national-pin "$(jq -er .pin "$out/rcra.receipt")")
relief_root=$(mktemp -d data/relief.XXXXXXXX)
python3 -I -B "$tool" capture "${national[@]}" --as-of "$(date -u +%FT%TZ)" \
  --capture "$relief_root/tiles" --jobs 4 | tee "$relief_root/seal.pin"
```

To resume an interrupted download, reuse the unsealed directory with the same
national inventory. Existing bundles are checked during sealing. Preserve a
failed or changed source for investigation and use a fresh directory for a
replacement. To replay this observation offline, skip capture, set `relief_root`
to the retained directory and use its original receipt. The USGS current URLs
can change. The original digest identifies the retained bytes.

```bash
source_args=("${national[@]}" --capture "$relief_root/tiles"
  --receipt "$(jq -er .receipt "$relief_root/seal.pin")"
  --as-of "$(jq -er .known_from "$relief_root/seal.pin")")
geo=(uv run --no-project --python 3.11 --with rasterio==1.4.3 python -I -B)
"${geo[@]}" "$tool" build "${source_args[@]}" --out "$out/relief.json" | tee "$out/relief.receipt"
"${geo[@]}" "$tool" inspect "${source_args[@]}" --id hh:1005834 \
  --study "$out/relief.json" --pin "$(jq -er .pin "$out/relief.receipt")"
python3 -I -B "$tool" compare "${source_args[@]}" --whole "$dem" \
  --whole-pin "$(jq -er .pin "$terrain_root/tiles.pin")"
```

The Texas inspection replays all four intersecting tiles. `compare` uses the full
Massachusetts GeoTIFF archives from the [terrain build](landfill-physics.md#build-the-terrain-study).
All 110 overlapping responses matched those independent files byte for byte
(131,520,768 bytes). A later USGS revision may legitimately differ.

Next [build airspace history](landfill-airspace.md#build-and-inspect) before
[publication](us-waste-twin.md#add-terrain-and-verify-inputs). The placement layers
are an equal-area schematic. They have no elevation datum and cannot be laid over
this USGS window as a surveyed waste body.
Use only `data/atlas/current/index.html` as the entry point. Verify with the
promotion receipt from the same build. Older digest directories are snapshots.
Reopen existing tabs after switching editions.

```bash
release=$(jq -er .release "$out/edition.receipt")
python3 -I -B tools/decision_checks/atlas_release.py verify --expect "$release"
FWASTE_E2E_RUN_ID="local-$(uuidgen)" python3 -I -B tests/e2e/harness.py step \
  --gate GATE-DATA-02 --bead BD-040b --step relief-browser --timeout 1100 -- \
  uv run --no-project --python 3.11 --with playwright --with numpy --with pyproj \
  python -I -B tests/e2e/bd-140/relief.py --expect "$release" --all
```

The [offline Chrome test](../tests/e2e/bd-140/relief.py) compares the browser's
accumulation algorithm against a separate calculation that follows every origin
to its terminal cell. It checks all 7,007 complete grids, threshold membership,
the nine storm budgets, the four-tile and partial cases, return links, and the
phone layout. `--all` additionally selects every program record and checks its
mesh or refusal. This regression uses the retained observation. It does not
supply an independent GateRecord.
