# Storm operations at a reported landfill point

Open **`data/atlas/current/index.html` → Storm operations**. Start with Bethlehem,
Pennsylvania. Turn on the alternate location, move the cell and compare service
policies. The surface is observed topography. The cell, piping, water movement and
dispatch rules are hypothetical. **A shortfall measures unmet storage in a scenario.**
No screen output determines treatment suitability, actual discharge,
drainage design or compliance.

To share vehicles between three cells, open [**Shared haulage**](shared-haulage.md)
from the same atlas. The two views use the same hourly water and tracer balance.
Storm operations assigns slots at a single point and can vary the footprint and drainage
layer. Shared haulage fixes the centered footprint, uses the basic drainage calculation
and schedules individual trips against a finite fleet and receiving yard. Its automatic
outage uses the three points together. A return link to a terrain window carries the
point identifier alone.

## The decision that changes with the point

Use `echo:2202787`, year 2025, first gauge, liquid precipitation, the centered mixed
cell and the default four-day outlet interruption. The [ECHO record](epa-facilities.md)
and `hh:1003937` have two direct identifier links. They report points **319 m apart**.
Both use station USW00014737 in this comparison. It recorded 953.7 mm in the retained
series. Hold the 225 m square, assumed hydrology, service and weather fixed.

| Variable | ECHO coordinate | HH coordinate |
|---|---:|---:|
| Additional terrain draining into the square in the grid model | 15,625 m² | 585,000 m² |
| Annual shortfall at two truck slots a day | 34.4 m³ | 716.1 m³ |
| With the service interruption removed | 0 | 396.1 m³ |
| With the same annual precipitation spread evenly | 0 | 0 |
| With six truck slots a day during the original case | 0 | 153.5 m³ |

At the ECHO coordinate the first shortfall comes on May 16. Three daily slots
are sufficient in this scenario. The HH point first exceeds the assumed limit on
May 10, three days **before** the interruption starts. See how the uninterrupted
case still leaves 396.1 m³ above storage there. Moving the ECHO square 100 m east changes
the additional contributing area to 40,625 m². At the HH point even six slots
are insufficient. Before using this analysis for a site, ask for **the cell survey,
run-on controls, actual flow measurements and service records**. An address,
reporter ID, matched point or permit feature cannot supply those inputs.

### Read the annual ledger

At the ECHO point 64,642.625 m³ enters the modeled domain. It includes precipitation
on both the square and the selected uphill cells plus assumed moisture release.
Rounded entries can differ in the last decimal.

| Account | Water, m³ | Conservative tracer, kg |
|---|---:|---:|
| External water excluded before reaching the cell | 13,970.215 | 0 |
| Fast branch released | 40,895.513 | 0 |
| Treated | 9,350.928 | 663.202 |
| Hauled in 19 loads | 380.000 | 12.874 |
| Above assumed storage | 34.414 | 1.031 |
| Still in the system on December 31 | 11.555 | 0.231 |

The pump moves 9,730.928 m³ between modeled stores. It does not add another
outgoing volume. Treatment faces two separate limits. Under these assumptions
concentration prevents service for 3,384 hours with water available and the
daily mass limit restricts another 76. Charges are a worked arithmetic example.
They exclude storage, capital, energy, remediation and the value of unmet service.
Comparing cost alone would reward some infeasible schedules.

## Compare locations and gauges nationwide

Open **Compare nationwide**. Filter to `echo:2202787 hh:1003937`. The two rows
in the shortfall table use the same May 13–16, 2025 interruption.

| Daily precipitation | ECHO point A | HH point B | B minus A |
|---|---:|---:|---:|
| USW00014737 | 34.4 m³ | 716.1 m³ | 681.7 m³ |
| US1NJWR0001 | 0 | 357.3 m³ | 357.3 m³ |

Switching gauges changes the answer to **would storage suffice?** at A. At B
the shortfall drops by almost half and storage is still insufficient. Averaged
over the gauges, moving from A to B adds 519.5 m³. Averaged over the points,
switching gauges removes 196.6 m³. The interaction is −324.4 m³, the second
row's difference less the first. It quantifies how much the effect of changing
the point depends on the gauge. All three numbers use unrounded volumes.

**Run gauge 2 in 3D** applies these controls and opens both terrain windows.
Check the outage start in the scenario panel. Changing the gauge in this run
retains that date. Selecting **Wettest three days** instead allows the start
to move with the weather. A link to the fixed comparison includes the two
records, year, station, zero-based day and digest of the paired calculations.
If those no longer agree with the installed comparison the reader refuses the
link. For other scenarios use **Reproduce the scenario**. A point link alone
does not save arbitrary operating changes.

### Denominators and omissions

The [paired calculation](../tools/decision_checks/storm_pairs.py) starts with
all direct links from an ECHO landfill code to a record with a landfill subtype
in the original inventory. It retains 4,378 links between 2,040 ECHO records and
3,756 original records. Of these links, 725 have a registry conflict, 520 have
only address evidence with no registry conflict, and 3,133 have an identifier
link with no registry conflict. Select **ID without FRS conflict** to isolate
that last group. An address-only search can overlap the conflict group.

The exclusion counts are mutually exclusive, in the order below. The geography
filter refers to the ECHO state. The **Show in list** filter narrows the list
after the counts at the top are calculated.

| Link support | 2024 | 2025 |
|---|---:|---:|
| All direct links | 4,378 | 4,378 |
| At least one incomplete terrain window | 3 | 3 |
| Of those remaining, missing complete local rain at one or both points | 722 | 873 |
| Both have rain but no common station in the retained lists | 55 | 47 |
| At least one common station | 3,598 | 3,455 |
| Of those, two common stations | 2,615 | 2,392 |
| Different ECHO rows in comparisons | 1,692 | 1,627 |
| Different original records in comparisons | 3,108 | 2,967 |
| Different gauges in comparisons | 1,760 | 1,627 |

Rank common stations by their larger distance to either point, then by the
sum of distances, then by station code. This rule gives the same order if the
points are exchanged. Use the first gauge's wettest three days to set the
start for **all** runs of that pair and year. The four-day treatment outage
stops at year end if necessary. The 225 m square, liquid input and two daily
truck slots stay fixed. A change means zero shortfall in one case and a
positive shortfall in the other. The list is sorted by the largest absolute
volume difference between points under any one shared gauge.

| Model outcome | 2024 | 2025 |
|---|---:|---:|
| Point changes outcome at the first gauge | 122 / 3,598 | 119 / 3,455 |
| Point changes outcome at any supported gauge | 190 / 3,598 | 196 / 3,455 |
| Point changes outcome among pairs with two gauges | 163 / 2,615 | 151 / 2,392 |
| Gauge changes outcome at either point | 422 / 2,615 | 522 / 2,392 |
| Both changes matter | 136 / 2,615 | 131 / 2,392 |
| Strict reversal in which point has the larger shortfall | 33 / 2,615 | 15 / 2,392 |

Use the two-gauge subset to compare sensitivity to location and weather on
equal footing. The rows overlap. Multiple links share coordinates, weather,
outage dates or entire results. The fractions describe these model runs.
They do not estimate incident rates or independent probabilities.

For a reversal with no change in storage sufficiency, select 2025 and search
`echo:2351964 lmop:1976`. The two reports are 724 m apart. With USW00093205,
A has 132.3 m³ above storage and B has 123.5 m³. With US1CAYB0003 they have
187.1 and 197.2 m³ respectively. The larger value moves from A to B. All four
cases exceed the assumed limit.

## The observation window

The [US terrain study](national-terrain.md) still has its original 7,595 records.
A second [EPA population](epa-facilities.md) contributes 4,093 domestic records coded
562212. The point study keeps both. Repeated coordinates can share terrain. The
11,688 records cannot serve as a count of distinct operating facilities.

* A new [USGS 3DEP](https://www.usgs.gov/3d-elevation-program) capture reopens
  4,573 byte ranges on 675 tiles, totaling 4,497,460,465 bytes, for 3,910 distinct
  ECHO coordinates. The reader checks ETags, range bounds, tile geometry and source
  digests. It samples a north-up 65 × 65 grid every 25 m across 1,600 m, just as
  in the original terrain study. The display uses stored decimetres.
* 4,092 ECHO records and 7,270 records from the earlier study have all 4,225
  samples. Four windows have gaps. Another 322 original records lack a point.
  They remain searchable. The reader refuses a model for these records.
* Water features are plotted only from the selected ECHO row's own reviewed key,
  at their stated geographic positions when they fall within the window. A map
  marker describes horizontal location. Its plotted height follows the ground for
  display. It gives no invert elevation, pipe routing or hydraulic connection.
* The [NOAA archive](precipitation.md) supplies daily precipitation and, separately,
  daily temperature minima and maxima. The [GHCN field reference](https://www.ncei.noaa.gov/pub/data/ghcn/daily/readme.txt)
  defines the units and flags. The weather reader replays both full years, checks
  the original station assignments and verifies shared series byte for byte.
  A trace contributes zero depth to this calculation but retains its trace flag.

| Support | 2024 | 2025 |
|---|---:|---:|
| Full-year precipitation within 25 km | 9,094 | 8,723 |
| Full terrain and a usable rain year | 9,092 | 8,721 |
| Of those, a second complete rain gauge | 6,744 | 6,254 |
| Full terrain, rain and a temperature pair | 6,788 | 6,315 |

For each point and year use up to two nearest complete precipitation series by
rounded spherical distance, breaking ties by station code. Temperatures use the
nearest eligible station within 25 km with both extrema on every day, no quality
flag and no inverted pair. Blank measurement flags and hourly-extrema flag H are
accepted. Hourly-derived observations are counted. The temperature station can
differ from the rain gauge. No synthetic filling, station splicing or cross-year
carry is used. Local observation times can differ. Daily totals cannot establish
peak hourly intensities. The separate [Hourly rain comparison](hourly-precipitation.md)
uses complete NOAA hourly station years for a subset of Shared haulage.
Its control sums those same hours by date. The nearest daily gauge in Storm
operations may be a different instrument.

## What changes the result

The [Python calculation](../tools/decision_checks/storm_case.py) and
[browser calculation](../tools/decision_checks/storm_model.js) run separately.
The input study pins the same response coefficients, terrain, gauge values and
available years. Times follow an assumed 24-hour operating day. Initial snow,
water and tracer stores are empty.

1. **Place a square.** Each interior sample represents 625 m². Include a sample
   when both index offsets from the selected center are at most the half-width.
   Four samples each side gives nine by nine, or 50,625 m². Move the center up to
   200 m east, west, north or south. Additional checks translate it 100 m in each
   cardinal direction. They are sensitivity tests, with no probabilities attached.
   The grid is north-up. The five areas are for the selected center, west,
   east, north and south, in that order. In the Bethlehem example the HH
   point gives 550,625 m² uphill at 100 m north and 603,750 m² at 100 m
   south. Earlier copies reversed those last two row labels. To check the
   directions directly, set **North (+) / south (−)** to +100 m and then
   −100 m and read the selected area each time.
2. **Trace run-on.** From every interior point take the steepest strictly
   downhill step to one of eight neighbours, allowing for diagonal distance.
   Ties keep the first west-to-east, then north-to-south candidate. Stop at a flat
   or the window edge. Count an exterior sample once if its path first enters the
   square. The Python path propagates uphill in height order. The browser traverses
   a reverse adjacency list. Roads, culverts, berms and terrain beyond the window
   are unknown. Flat-ground ponding and travel times into the square are unresolved.
3. **Apply weather.** The default treats water equivalent as liquid. The optional
   temperature case uses the midpoint T of the daily extrema in °C. The assumed
   snow fraction is (2 − T) / 3 clipped to [0, 1]. Potential melt is 3 mm per
   positive degree per day, limited by stored snow including today's addition.
   Snow stays in the ledger at year end. The even case redistributes the same
   annual total with the observed temperature sequence and the same outage dates.
4. **Partition incoming water.** Assume 25% of uphill liquid runs toward the
   square. Diversion defaults to 75% of that runoff. Retain the remainder of
   exterior precipitation as excluded water. Apply assumed slow fractions of
   30% active, 5% rain-covered or 2% capped, from plan §27.2. Mixed means
   50% active, 30% covered and 20% capped, for a slow fraction of 16.9%.
   Fast release combines unresolved non-percolating water. It cannot distinguish
   surface runoff, evaporation and other losses.
5. **Route each hour.** Each day's liquid input is spread over 24 hours. The two
   linear reservoirs have residence times 2 h and 36 h. The external FrankenSim
   system solver runs the verified 50 mm, 55% scene twice. Its first two hourly
   states give the gain and retention of each linear branch. For rate q and prior
   stock S, new stock is retention × S + gain × q. Release is S + q − new stock
   for the hour. The reader checks all 576 five-minute intervals against conservation
   and the analytic solution and verifies the hourly recurrence through wet and dry
   periods. This uses an external process. The browser advances a reduced model.
6. **Operate the sump and tank.** Add slow release and assumed waste moisture
   of 4 m³/day to a completely mixed sump. Pump at up to 180 m³/day, using only
   tank space available before this hour's service. Record any amount above the
   150 m³ sump limit separately. The tank holds 450 m³. The daily plot uses
   pre-service tank highs. End-of-day stocks appear separately.
7. **Limit treatment and hauling.** Model a conservative tracer at 20 mg/L in slow
   input and 350 mg/L in moisture. For each transfer, kg = m³ × mg/L ÷ 1,000.
   An outlet takes up to 80 m³/day evenly by hour when concentration is at most
   175 mg/L, subject to 8 kg/day. Daily allowance resets at midnight. After treatment,
   each slot can take up to 20 m³ when the tank reaches 60%. Slots start at 07:00
   every two hours. Test all counts from zero to six. Trips cost an assumed $350
   each and treatment $14/m³. No concentration or cost is attributed to a pollutant
   or a real contract.
8. **Stress a service.** The default interruption begins on the first day of the
   wettest three-day period, with the earliest tie winning. This retrospective
   stress deliberately uses the whole observation. A manual start is zero-based.
   Operation resumes after the selected days. The calculation stops on December 31
   even when an interruption extends beyond it. A pump stoppage, an outlet interruption,
   loss of haul access and loss of all three services are distinct cases.

Water and tracer balances are checked daily, including snow, both linear stores,
sump, tank and uncontained inventory. Service and capacity constraints apply hourly.
Above-limit volumes leave the modeled storage account once. They have no assumed
downstream fate. No model here supports recirculation, measured liner head, a
chemical risk determination, independent verification or a claim about site operation.

### What if drainage slows below the cell?

The [hourly drainage experiment](drainage.md) routes slow release and moisture
through a separate store. It tests a free response, a limited collector and a
full layer upstream of the service system. Compare the three timings at one
conductivity, then hold timing fixed to compare the four conductivities. The
experiment leaves the reference ledger and the national paired results intact.

## Reproduce from archives

Use the private Bash session from [the atlas guide](us-waste-twin.md#reproduce-the-edition).
First build [EPA facilities](epa-facilities.md#rebuild-and-audit), the national terrain
and NOAA studies. Set `noaa` to the original NOAA directory with its `observation.json`.
Use the pinned solver and its 50–55 scene from the [3D terrain build](landfill-physics.md#build-the-terrain-study).
Only the first block contacts USGS. To replay, skip it and use the retained `basin`
directory and its external receipt.

```bash
basin=$(mktemp -d "${BIG_SCRATCH:-${TMPDIR:-/tmp}}/fwaste-basin.XXXXXXXX")
python3 -I -B tools/decision_checks/storm.py capture \
  --facilities "$out/facilities.json" --facilities-pin "$(jq -er .pin "$out/facilities.receipt")" \
  --tiles "$basin/tiles" --as-of "$(date -u +%FT%TZ)" --jobs 4 | tee "$basin/terrain.pin"
```

```bash
storm=tools/decision_checks/storm.py
scene="$out/scenes/50-55.json"
cut=$(jq -ers 'map(.known_from) | max' "$basin/terrain.pin" "$out/relief.receipt" "$out/weather.receipt" "$out/facilities.receipt")
sources=(--facilities "$out/facilities.json" --facilities-pin "$(jq -er .pin "$out/facilities.receipt")"
         --relief "$out/relief.json" --relief-pin "$(jq -er .pin "$out/relief.receipt")"
         --weather "$out/weather.json" --weather-pin "$(jq -er .pin "$out/weather.receipt")"
         --tiles "$basin/tiles" --receipt "$(jq -er .receipt "$basin/terrain.pin")"
         --noaa "$noaa" --binary "$solver" --scene "$scene" --as-of "$cut")
"${geo[@]}" "$storm" build "${sources[@]}" --out "$out/storm.json" | tee "$out/storm.receipt"
study=(--study "$out/storm.json" --pin "$(jq -er .pin "$out/storm.receipt")")
"${geo[@]}" "$storm" audit "${sources[@]}" "${study[@]}"
case_args=("${study[@]}" --as-of "$cut" --relief "$out/relief.json")
for id in echo:2202787 hh:1003937; do
  python3 -I -B tools/decision_checks/storm_case.py "${case_args[@]}" --id "$id" \
    | jq '{record, gauge, cell, first_shortfall, deficits_by_daily_slots}'
done
python3 -I -B tools/decision_checks/storm_case.py "${case_args[@]}" --id echo:2202787 \
  --settings '{"thermal":true,"cover":"covered","outage":"pump","days":3}' --days
```

Add `--require-feasible` to refuse the first excess under the assumed limits
(`FWASTE-REF-818`, exit 6). Without it the diagnostic retains all days. Unsupported
station-years and incomplete windows give `FWASTE-REF-253`. Keep inputs, reports and
release artifacts private. These exercises are research cases for BD-086 and BD-086b.
Field checks need independently measured boundaries, weather, water, service and quality data.

### Check the reduction against full weather years

Use the same `case_args`, pinned `solver` and a new private output path. The
[full circuit check](../tests/e2e/bd-140/storm_solver.py) constructs 16 input
tables from the two Bethlehem points, the two gauges at each point, the two
calendar years and the two treatments of snow. Each table specifies the daily
input as a constant rate on a square metre. Each passes external validation
and is solved twice. The program compares the raw responses within each pair.
It also requires the emitted absolute scene path to match the actual file.
Only that path is omitted from the portable result hash. Moving an archived
input cannot by itself change the study.

```bash
python3 -I -B tests/e2e/bd-140/storm_solver.py "${case_args[@]}" \
  --binary "$solver" --out "$out/annual-circuits" | tee "$out/annual-circuits.receipt"
jq '{steps, hours, repetitions, cases:(.cases|length),
     reduced_mm:([.cases[].stores[].max_reduced_error_mm]|max),
     continuous_mm:([.cases[].stores[].max_continuous_error_mm]|max)}' "$out/annual-circuits.receipt"
```

Each pass covers **1,684,224 five-minute steps** and **140,352 hours per
store**. In the retained cases the largest difference between the reduced
stock and the solver was 6.44 × 10⁻¹² mm. Against a continuous exponential
response the five-minute solver differed by up to 0.000554 mm. At year end
the program reconciles both stocks and releases to the service ledger in m³.
This checks the linear reservoir calculation. The downstream treatment,
trucking and optional drainage layer have their own checks. None of these
numerical comparisons establishes the behavior of the actual site.

## Verify the browser

After [staging the edition](us-waste-twin.md#stage-test-and-install), keep `candidate` and
`release` in the same Bash session. To retest an installed copy, use `candidate=data/atlas`
and read `release` from its saved receipt. These checks expect Chrome. Each full
population traversal can take several minutes. Use fresh, private paths for the results.

```bash
root="$candidate/current"
audit=$(mktemp -d "$out/storm-audit.XXXXXXXX")
meta=$(python3 -I -B tools/decision_checks/atlas_release.py verify --root "$candidate" --expect "$release")
study=(--study "$root/storm.json" --pin "$(jq -er .views.storm.pin <<< "$meta")"
       --as-of "$(jq -er .views.storm.known_from <<< "$meta")" --relief "$root/relief.json")
python3 -I -B tools/decision_checks/storm_pairs.py "${study[@]}" \
  --expect "$(jq -er .views.storm.pairs <<< "$meta")" --out "$audit/pairs.json" | tee "$audit/pairs.receipt"
jq '.years."2025"[] | select(.a == "echo:2202787" and .b == "hh:1003937")' "$audit/pairs.json"
for mode in liquid thermal; do
  flag=()
  if [[ $mode == thermal ]]; then flag=(--thermal); fi
  python3 -I -B tests/e2e/bd-140/storm_cohort.py "${study[@]}" "${flag[@]}" \
    --out "$audit/$mode.json" | tee "$audit/$mode.receipt"
done
check=(--root "$candidate" --expect "$release")
pw=(uv run --no-project --python 3.11 --with playwright python -I -B)
export FWASTE_E2E_RUN_ID="storm-$(uuidgen)"
step=(python3 -I -B tests/e2e/harness.py step --gate GATE-LEACH-02 --bead BD-086b)
"${step[@]}" --step storm-browser --timeout 900 -- "${pw[@]}" tests/e2e/bd-140/storm_browser.py \
  "${check[@]}" | tee "$audit/steps.jsonl"
"${step[@]}" --step storm-sections --timeout 2400 -- "${pw[@]}" tests/e2e/bd-140/storm_sections.py \
  "${check[@]}" | tee -a "$audit/steps.jsonl"
"${step[@]}" --step storm-cohort --timeout 1800 -- "${pw[@]}" tests/e2e/bd-140/storm_compare.py \
  "${check[@]}" --liquid "$audit/liquid.json" --liquid-pin "$(jq -er .sha256 "$audit/liquid.receipt")" \
  --thermal "$audit/thermal.json" --thermal-pin "$(jq -er .sha256 "$audit/thermal.receipt")" \
  | tee -a "$audit/steps.jsonl"
```

The [Python cohort](../tests/e2e/bd-140/storm_cohort.py) computes 17,813 liquid and
13,103 temperature cases. The [browser comparison](../tests/e2e/bd-140/storm_compare.py)
checks the complete set before checking individual values. The 772,900 comparisons
include exact event hours and counts. Floating values use absolute tolerance
10⁻⁸ or relative tolerance 10⁻¹¹. Another 154,580 area comparisons cover
the five placements at every point and year. The two cohorts overlap. A paired
temperature run represents an alternative interpretation of that year's weather.

### Select the right retained comparison

The terrain receipt can stay constant while a new study changes the calculation.
Select the private comparison directory by **both** digests. In the retained
installation the terrain directory is `data/atlas/archive/storm-<terrain receipt>`.
Its study subdirectory contains `pairs.json`, `liquid.json`, `thermal.json`, their
receipts and the annual circuit results. Earlier files directly beside the
terrain receipt belong to older calculations. Keep them with their snapshots.
Never select a comparison by filename or modification time alone.

For the installed atlas, run the following checks against the saved installation
digest. If there is no matching directory, generate the cohorts above in a fresh
directory. Store the verified result under the new study pin.

```bash
meta=$(python3 -I -B tools/decision_checks/atlas_release.py verify --expect "$release")
storm_pin=$(jq -er .views.storm.pin <<< "$meta")
terrain_pin=$(jq -er .views.storm.receipt <<< "$meta")
retained="data/atlas/archive/storm-$terrain_pin/$storm_pin"
test "$(jq -er .pin "$retained/pairs.receipt")" = "$(jq -er .views.storm.pairs <<< "$meta")"
for file in pairs liquid thermal; do
  test "$(jq -er .study "$retained/$file.json")" = "$storm_pin"
  test "$(shasum -a 256 "$retained/$file.json" | cut -d' ' -f1)" = \
       "$(jq -er '.sha256 // .pin' "$retained/$file.receipt")"
done
test "$(jq -er .study "$retained/annual.receipt")" = "$storm_pin"
```

### Paired comparisons

The [paired replay](../tests/e2e/bd-140/storm_contrasts.py) checks the embedded
table digest and reconstructs the expected link list from the source studies.
It rechecks exclusions, common stations and dates before comparing 24,120
volumes and 17,067 differences. A reused point, year, station and start rule
needs only one integration. The 16,296 unique integrations include both
automatically chosen and manually fixed dates.

The [interaction check](../tests/e2e/bd-140/storm_browser.py) follows the US map,
compares candidate IDs, reopens features and inspections, orbits and probes the
paired terrain and checks daily and annual values against the Python calculation.
It exercises missing and partial data, a leap year, an interrupted service and
zero capacity, plus touch emulation and the WebGL-disabled plan view.
These checks verify implementation consistency. They cannot substitute for
independent site observations or a verified closure record.
