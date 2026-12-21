# Landfill terrain and stormwater

Open **`data/atlas/current/index.html` → 3D terrain** in a local browser with WebGL 2
and WebAssembly. The study runs offline. The state map also has an **Explore 3D terrain**
link on each account with a disposal polygon. Click **Massachusetts** in the terrain view
to inspect the same account, **Precipitation** for a full year of nearby gauge data,
or **FrankenWaste** to return to the index.

Where a complete year is available, **Rain input** lets you choose a station and year.
It opens on that gauge's wettest day. Choose any other date or follow **Replay this day
on 3D terrain** on the [annual chart](precipitation.md) to carry over the selected day,
gauge, fast share and polygon. The terrain case applies that depth evenly for 24 hours
and drains for another 24. It starts empty to isolate that day's contribution.
The annual chart carries water between days. The same volume and routing guards apply
to both six-hour test storms and 24-hour gauge scenarios in 3D.

## Try a site

1. Search for `ma:172356` or Bourne and select GIS row 648. Tap the terrain to read
   the nearest sample. Drag to orbit, pinch or scroll to zoom, and use two fingers or
   the right mouse button to pan. Double-click to reset. **Plan** looks straight down.
   **Profile** gives a low side view. Choose **1× actual** for true vertical proportions.
   The default 2× scale helps reveal small features. Water calculations use real units at every scale.
2. Compare the 33-acre register entry with 73.4 acres from the mapped footprint dated
   July 1, 2005. The two sources may describe different years or limits. The amber line
   follows the historical polygon. Neither source establishes today's active face.
3. Set **50 mm**, **55%** fast share, and **End of rain**. The horizontal polygon covers
   297,067.08 m². After six hours it has received 14,853.4 m³ in this scenario. The two
   stores contain 8,744.3 m³ and 6,109.0 m³ has left them. Rounding is per figure.
4. Enable **Downhill paths** and drag the time slider. At six hours, 5,581.7 m³
   has left the fast store. A terrain-only split puts 1,309.4 m³ toward the mapped edge.
   The balance reaches interior stops, which include flats created by rounding.
   No field measurement establishes whether water at those points infiltrates, ponds,
   drains through a pipe or flows off site.
5. Inspect GIS row 146 for a large change with grid spacing. Row 184 has a volume
   calculation but too little grid support for a split. Rows 637 and 551 show depth
   only because of a possible default area and a topology error, respectively.
   Row 310 spans two USGS tiles. Use **Source identifiers & software** for the exact
   tile URLs, capture times, payload hashes, account release, solver and scene digests.

## Coverage and uncertainty

These are the results for the December 20, 2026 captures. The state view contains 1,717
records. An account may have several mapped polygons. They can overlap, and some describe
historic disposal areas or other waste classes. Summing the polygons as independent sites
would overstate coverage.

| Check | Count | What the viewer does |
|---|---:|---|
| Mapped polygons with a complete terrain grid | 672 across 661 accounts | Shows all 4,408,992 elevation samples, 6,561 per area, including four grids across tile boundaries |
| Suitable for multiplying assumed depth by area | 631 | Uses projected horizontal area, preserves original reported acres separately |
| Area checks failed | 41 | Keeps depth in mm. 30 possible defaults, 10 GIS acreage disagreements over 2%, one invalid topology |
| Downhill allocation supported | 607 | Requires 25 interior samples and grid area within 5% of polygon area |
| Second spacing also supported | 512 | Reports both edge shares with all other assumptions held fixed |
| Edge share changes by at least 10 percentage points | 193 | Highlights resolution sensitivity. Smaller shifts also remain visible |

The 2%, 5%, 25-sample and 10-point rules are explicit research choices. They supply no
statistical confidence or engineering tolerance. The US inventory's 7,595 landfill-related
records cannot serve as a denominator for physical sites. This polygon study covers mapped
Massachusetts disposal areas. [US terrain](national-terrain.md) separately models the
surroundings of reported points. A point alone cannot define a disposal boundary.

## Geometry and hydrology

The [USGS 3DEP collection](https://data.usgs.gov/datacatalog/data/USGS%3A3a81321b-c153-416f-98b7-cc8e5f0e17c3)
contains bare-earth elevations at ⅓ arc-second spacing, approximately 10 m, compiled from
multiple source surveys. Elevations here are metres relative to NAVD88. The acquisition
timestamp tells when the file was available to this system. It does not date a ground survey.

[Preparation](../tools/decision_checks/landfill.py) projects NAD83 rings to Massachusetts
Mainland metres (EPSG 26986) and treats holes by parity. A square centred on the bounding box
spans 140% of its larger dimension with a 640 m minimum. The 81 × 81 north-up grid samples
the original tiles bilinearly from pixel centres. All four neighbours must be valid. The stored
signed decimetres encode display precision. Resampling cannot recover finer terrain detail.
For example, a road berm or a culvert may be missing. A grid with missing heights loses the
surface and volume calculation. The renderer uses east, up and south axes. The
[FrankenThreeD viewer](../tools/decision_checks/terrain.html) builds the surface in WASM using
`F3dMarchingCubes`. Its closed sides and bottom are for display. They have no geological
meaning. Colour varies with relative elevation within each tile.

The external FrankenSim system solver drives two parallel accumulators, each with a
hydraulic resistor draining to zero gauge pressure. For a unit square metre the capacitance
is `C = 1 / (1000 × 9.80665)` m³/Pa and resistance is `R = τ / C`. Both start empty.
The uniform six-hour pulse is 25, 50 or 100 mm. An assumed 20%, 55% or 85% enters the
two-hour store, and the remainder enters the 36-hour store. These nine cases share the
same linear physics across sites. Scaling by area is valid for this homogeneous,
independent-column assumption. A real site's response can differ substantially.

The reader validates and repeats each scene, then checks all 576 five-minute steps per
scenario. For inflow `q`, elapsed time `t` and rain duration `D`, independent storage is

```text
V(t) = q τ (1 − exp(−min(t,D)/τ)) exp(−max(t−D,0)/τ)
```

The volume change must equal input less integrated outflow within 0.00000001 mm per step.
Each storage must stay within 0.004% of event depth of the analytic solution. The solver
energy residual must be below 1e−9 J in magnitude. The largest observed storage difference
was 0.001509 mm rounded upward. The viewer samples 97 half-hour states including time zero.
The plotted releases are cumulative. A nonzero final storage remains in the balance.

Only the fast release feeds the terrain screen. Each interior sample gets an equal share.
The algorithm chooses the steepest descent to one of eight neighbours with diagonal
distances accounted for. Equal downhill slopes use the first in west-to-east, then
north-to-south iteration order. A path ends at its first step outside the mapped area or
at a sample without a lower neighbour. Contributions accumulate in descending elevation
order. The two destinations must account for every contributing sample exactly once.
The comparison uses every other sample on both axes. At Bourne, 369 of 1,573 samples
reach the edge, compared with 110 of 394 at double spacing. This test omits travel times.
Blue lines show broader terrain paths with at least 32 contributing grid samples, including
surroundings. The dots show up to 12 leading endpoints from inside the polygon alone.

Slow drainage is a scenario quantity. Treating it as measured leachate would omit
important processes. The [EPA HELP model](https://www.epa.gov/land-research/hydrologic-evaluation-landfill-performance-help-model)
describes a broader water balance. Before using results for site design, obtain dated cover
and cell limits, weather and snow history, evaporation, waste moisture, layer conductivity,
drain geometry, liner grades, pump operation and observed outflows. Check predictions against
held-out storms. Waste depth, remaining airspace, liner head, leachate quality, gas generation,
settlement, treatment and hauling remain unresolved. No independent gate or export approval
follows from this replay.

## Build the terrain study

First follow the [national field guide](us-waste-twin.md#build-the-indexes) through the
Massachusetts and RCRA index builds. Use the same private Bash session with `out` defined.
Acquire once on a volume with room for the archives and temporary files. Only this acquisition
contacts USGS. The [collector](../tools/week1_capture/terrain.py) checks seven GeoTIFF byte
digests and retains WARC/CDX pairs. If USGS revises a tile, retain the changed bytes for
review and use the earlier receipt for replay. Never substitute a new payload under an old pin.

```bash
terrain_root=$(mktemp -d data/terrain-capture.XXXXXXXX)
dem="$terrain_root/tiles"
python3 -I -B tools/week1_capture/terrain.py --fetch "$dem" | tee "$terrain_root/tiles.pin"
```

For replay, skip acquisition and point `dem` at the retained tiles directory and
`terrain_root` at the directory containing its `tiles.pin` receipt. Keep the local
archives and all derived files private. The example uses Python 3.11 and uv with cached
geospatial packages. The verified environment used GDAL 3.9.3 and PROJ 9.5.1.

```bash
solver="$HOME/projects/frankensim/target/debug/frankensim"
cut=$(jq -ers 'map(.known_from) | max' "$out/massdep.receipt" "$terrain_root/tiles.pin")
uv run --no-project --offline --python 3.11 --with rasterio==1.4.3 --with shapely==2.1.2 \
  --with pyproj==3.7.2 --with numpy==2.4.6 python -I -B tools/decision_checks/landfill.py \
  --index "$out/massdep.json" --pin "$(jq -er .pin "$out/massdep.receipt")" \
  --capture "$dem" --receipt "$(jq -er .pin "$terrain_root/tiles.pin")" --as-of "$cut" \
  --binary "$solver" --scenes "$out/scenes" --out "$out/terrain.json" | tee "$out/terrain.receipt"
```

The solver runs in a separate process. It receives normalized synthetic storm inputs only.
The verified executable is the arm64 macOS build with SHA-256
`aa4637433697e71dfd5b0493a48e0caf41adfd06cbe4eb8f796ac1236175fdda`.
Use a retained matching binary if the working build changed. The renderer needs the matching
`out/browser-probe` WASM and JS, plus Three.js r186 modules, controls and licence in
`~/projects/franken_threed/upstream/three.js`. The exact file pins are in `landfill.RUNTIME`.
A fresh checkout alone cannot supply these builds. Review changes to either engine before
admitting a replacement. No FrankenSim crate links to FrankenWaste.

### Reuse the verified renderer

If the sibling checkout has moved, use a prior atlas built with those pins.
Set `prior_receipt` to the previous private promotion receipt, outside the digest
directory. Use a fresh `out` directory for the new build. Keep the verified
executable separately. The atlas stores the solver response and digest only.

```bash
publisher=tools/decision_checks/atlas_release.py
previous=$(jq -er .release "$prior_receipt")
renderer="$out/renderer"
python3 -I -B "$publisher" recover-renderer --expect "$previous" --out "$renderer"
```

The command checks the whole archived manifest against the saved digest, checks
every release file and accepts exactly the six compiled-in runtime hashes. It
writes the WebAssembly module, JavaScript, two Three.js modules, orbit controls
and license under the same relative names in a new private directory. It never
runs script code from the snapshot. Pass `--renderer "$renderer"` to the publisher.

Next [build the precipitation study](precipitation.md#build-and-audit), then return to
[verification and publication](us-waste-twin.md#add-terrain-and-verify-inputs).
The manifest binds both inventories, terrain, weather, solver, runtime, templates and the private
HTML files. Save the receipt separately. The current edition cannot silently
lose a view or switch to another state's boundaries. Older digest directories are
historical snapshots. Reopen the canonical entry after any update.

With Chrome and Playwright installed, run the full browser replay from the repository root
using the verified release SHA-256 in `release`. Omit `--all` for the seven-area check.

```bash
FWASTE_E2E_RUN_ID="local-$(uuidgen)" python3 -I -B tests/e2e/harness.py step \
  --gate GATE-DATA-02 --bead BD-140 --step terrain-browser --timeout 650 -- \
  python3 -I -B tests/e2e/bd-140/terrain.py --expect "$release" --all
```

For the next state, preserve the state agency's unit identifiers and acquisition time,
review the appropriate projected CRS, pin the required elevation tiles and report the full
unmatched population. Compare against independent surveyed extents before combining records
across sources. Retain unlocated assets in the national coverage table throughout.
