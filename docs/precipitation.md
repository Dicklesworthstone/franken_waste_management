# Precipitation and storage

Open **`data/atlas/current/index.html` → Precipitation**. This is the same private
edition as the two maps and the [3D terrain viewer](landfill-physics.md). Use the
current entry for work. A folder named by a release digest is a historical snapshot.
Keep the index files, queries, captures and results local.

## Inspect a storm

1. Search for `terrain/648` to inspect the historical Bourne disposal polygon. From
   either map, use **Precipitation & storage** on a record to inspect its own point.
   An account and a polygon may have different points. National and state IDs stay separate.
2. Select **2025**. The nearest reporting station is 1.94 km away and lacks 171 days.
   Select it to see the gaps in orange. Annual storage results disappear. Select
   E Wareham, 8.50 km away, for the closest complete series. Its annual total is
   1,297.0 mm, with 122 measurable days and one trace.
3. Move the chart cursor or use the day slider. May 23 reports 117.6 mm. Use
   **Replay this day on 3D terrain** for a 24-hour input followed by 24 dry hours.
   The selected fast share carries over. Change the date to October 10 for a dry
   comparison. Each 3D replay isolates one day by starting with empty stores.
4. In the annual view set the fast share to 55%, capacity to 10 mm and pump rate
   to 3 mm/day. Start a 72-hour outage on May 23. The annual view retains stored
   water between days. The shaded interval shows when service is unavailable.
   The first two cases use identical annual totals. The second and third cases
   use identical daily measurements. The fourth uses another gauge and can have
   a different total. All depths in the table are millimetres.

| Bourne scenario | Peak in tank | Pumped | Unhandled | Peak with unlimited tank |
|---|---:|---:|---:|---:|
| E Wareham, even supply all year | 0.00 | 581.25 | 0.00 | 0.00 |
| E Wareham, recorded daily totals | 10.00 | 509.02 | 72.52 | 50.07 |
| Same days, three-day outage | 10.00 | 500.15 | 81.39 | 50.07 |

The outage increases unhandled depth by 8.87 mm. The maximum storage requirement
stays the same in this example because a different event controls that maximum.
The nearby E Sandwich series gives 68.02 mm unhandled with the same outage.
Gauge choice, storm timing and interrupted service are separate questions.

These are hypothetical water balances. The 297,067.08 m² polygon gives about
34,935 m³ of gross input for May 23 if the gauge amount applies uniformly. The
historical mapped extent differs from the 33-acre register entry. Neither proves
the active receiving footprint or the area draining to a tank. The example gives
no evidence of actual spills, leachate production, head on a liner or pump performance.

## Find gaps and unusually wet weeks

Choose a year, search by place, name or source ID and select a coverage filter.
**Wettest 7 days first** sorts matches by the largest sum over consecutive
seven-day windows within that calendar year, at the closest complete gauge.
The list shows the first 60 matches. Narrow the query to see others. The order
can change across years as station eligibility changes. Several records can
share one station or one physical site. A high sum is a reason to inspect
the source, with no inference about a facility's operations or exposure.

The December 20 capture attached 15,817 distinct gauges and 27,843 station-years
to 36,656 separately addressed map records and polygons. Counts below overlap.
A record without a unique point stays in its inventory. Its polygon can still
have a mapped point of its own.

| View and year | Records | Points | Report within 25 km | Complete year | Two complete | Closest has gaps, alternate used | Volume supported |
|---|---:|---:|---:|---:|---:|---:|---:|
| National 2024 | 34,267 | 33,387 | 32,920 | 28,684 | 23,026 | 21,817 | — |
| National 2025 | 34,267 | 33,387 | 32,922 | 27,739 | 21,671 | 21,664 | — |
| Massachusetts register 2024 | 1,717 | 1,237 | 1,237 | 1,175 | 1,066 | 1,002 | — |
| Massachusetts register 2025 | 1,717 | 1,237 | 1,237 | 1,216 | 1,095 | 1,058 | — |
| Massachusetts polygons 2024 | 672 | 672 | 672 | 632 | 571 | 537 | 593 |
| Massachusetts polygons 2025 | 672 | 672 | 672 | 660 | 584 | 564 | 619 |

[The reader](../tools/decision_checks/weather.py) uses the atlas jurisdiction set
for NOAA station metadata. It indexes quarter-degree bins across the antimeridian,
then tests great-circle distance rounded to the nearest metre. Ties break by station ID.
The 25 km radius is a screening choice. Mountains, coasts, elevation and localized
storms can make two nearby stations disagree. The reader retains the nearest reporting
station and the first two complete stations each year. It never splices gauges.
The source archives retain every other candidate.

## Evidence and time

The [NOAA GHCN-Daily documentation](https://www.ncei.noaa.gov/pub/data/ghcn/daily/readme.txt)
defines stations, units and flags. The [annual file layout](https://www.ncei.noaa.gov/pub/data/ghcn/daily/by_year/readme-by_year.txt)
defines the columns. Cite Menne et al., [Global Historical Climatology Network – Daily,
version 3](https://doi.org/10.7289/V5D21VHZ), National Centers for Environmental
Information. The [collector](../tools/week1_capture/precipitation.py) pins these two
documents, the station list and the 2024 and 2025 compressed annual files.
The importer checked 38,456,072 and 36,431,093 global records respectively.
The station subset contributed 8,320,463 and 8,168,492 PRCP records.
A reporting date is distinct from the date this release became available for replay.

* Store PRCP as integer tenths of a millimetre. Keep zero, trace, missing, quality
  failures and unsupported measurement flags distinct. Accept blank and D measurement
  flags for numerical values. A T with zero is a trace, treated as zero in arithmetic.
  A nonblank quality flag excludes a reading. Do not fill a missing day.
* Preserve leap day. Require 366 or 365 eligible days. The daily series uses little-endian
  signed 16-bit integers in base64. The four negative codes are −1 missing, −2 trace,
  −3 quality failure and −4 unsupported. Use the original row for raw flags and time.
* Observation times vary. The model distributes the recorded amount evenly over 24 hours
  on its reporting date. That assumption cannot recover short bursts, actual storm
  boundaries or a snowmelt hydrograph. A wettest day can straddle two civil dates.

## Water ledger

Each depth is relative to a horizontal square metre. Every year starts with empty
fast, slow and downstream stores. There is no cross-year carry, evaporation,
infiltration loss or explicit snow storage. Some water can remain stored on December 31.
With hourly input rate `q` to a branch, time constant `τ` in hours and step `h = 1/12`
hour, the implicit midpoint recurrence over one hour is

```text
a = ((2τ − h) / (2τ + h))¹²
new store = a × old store + τ × (1 − a) × q
release = old store + input depth − new store
```

Fast runoff leaves the model. Slow drainage enters the tank. For each hour the pump
can take the lesser of available water or the hourly service limit, zero during an
outage. Water above the tank limit after pumping counts as unhandled. The model
assumes pumping can use this hour's inflow. The peak of a parallel unlimited
tank gives the ideal minimum storage depth at that service rate for this period.
It excludes reserve, freeboard and all engineering margins. Every hour the reader
checks the following identity to within 0.000001 mm.

```text
input = fast runoff + pumped + unhandled + fast store + slow store + tank
```

The [FrankenSim boundary](landfill-physics.md#geometry-and-hydrology) uses the
pinned executable out of process. The builder runs a 55% fast case for the wettest
seven-day E Wareham sequence of 2025, October 9–15, with 183.1 mm total. It checks
both branch flows and stores at each of 2,016 five-minute steps and compares
hourly endpoints with the recurrence. The largest difference was below 0.0000001 mm.
The release requires identical output on repeat runs. The 3D viewer uses six steps
per half hour and scales a unit-depth response. Tank and pump arithmetic runs
outside the solver. This checks numerical agreement for the specified model.
Site calibration requires measured drainage areas, cover, climate, storage,
pump and discharge histories. Hydraulic head and operational feasibility remain open.

## Build and audit

Use the same private Bash session as the [inventory builds](us-waste-twin.md#build-the-indexes)
and the [terrain build](landfill-physics.md#build-the-terrain-study). Keep `out` and
`solver` set. Only `--fetch` needs the network. For replay set `climate` to a directory
with the retained `noaa` folder and `noaa.pin` receipt and skip this first block.
NOAA revises its annual files. A payload change stops admission pending review.

```bash
set -euo pipefail
umask 077
climate=$(mktemp -d data/climate.XXXXXXXX)
python3 -I -B tools/week1_capture/precipitation.py --fetch "$climate/noaa" | tee "$climate/noaa.pin"
```

Use a fresh output path for each build. The receipt binds the study to all three input
pins, the NOAA observation, the solver and the source clocks.

```bash
weather=tools/decision_checks/weather.py
cut=$(jq -ers 'map(.known_from) | max' "$out/rcra.receipt" "$out/massdep.receipt" "$out/terrain.receipt" "$climate/noaa.pin")
python3 -I -B "$weather" build --capture "$climate/noaa" --receipt "$(jq -er .pin "$climate/noaa.pin")" \
  --national "$out/rcra.json" --national-pin "$(jq -er .pin "$out/rcra.receipt")" \
  --massachusetts "$out/massdep.json" --massachusetts-pin "$(jq -er .pin "$out/massdep.receipt")" \
  --terrain "$out/terrain.json" --terrain-pin "$(jq -er .pin "$out/terrain.receipt")" \
  --binary "$solver" --scenes "$out/weather-scenes" --as-of "$cut" \
  --out "$out/weather.json" | tee "$out/weather.receipt"
python3 -I -B "$weather" day --capture "$climate/noaa" --study "$out/weather.json" \
  --pin "$(jq -er .pin "$out/weather.receipt")" --as-of "$cut" --station USC00192451 --date 2025-05-23
```

The audit verifies the station metadata and scans the original annual file. The
example matches decompressed line 14,757,967, a value of 1,176 tenths at 0600,
source flag 7, blank measurement and quality flags. The returned row hash includes
its line ending. An absent observation returns a missing status with no invented row.

Return to [the remaining studies and publication](us-waste-twin.md#add-terrain-and-verify-inputs).
Publish the full edition together and keep the trusted promotion receipt outside the release.
Then run the [offline browser test](../tests/e2e/bd-140/weather.py) with Chrome,
Playwright and the release digest. It exercises the maps, storage controls, original
day selection, 3D replay, missing inputs and both screen widths.

```bash
FWASTE_E2E_RUN_ID="local-$(uuidgen)" python3 -I -B tests/e2e/harness.py step \
  --gate GATE-LEACH-02 --bead BD-086b --step weather-browser --timeout 180 -- \
  python3 -I -B tests/e2e/bd-140/weather.py --expect "$release" --all
```

With `--all`, the browser checked 4,435 complete retained gauges in 2024 and 4,067
in 2025. Under the default assumptions, an outage starting on the wettest day
(or the latest start fitting three days in December) increased unhandled water in
4,214 and 3,867 runs. This comparison weights each retained gauge once per year.
It provides no national facility failure rate. Independent gate verification remains open.
