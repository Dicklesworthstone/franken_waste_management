# Rain cover, drainage and storage

Open **`data/atlas/current/index.html` → Storm operations → Bethlehem pair**.
Scroll to **What if drainage slows below the cell?** The controls use the same
weather and selected point as the daily ledger. Choose A or B above the calendar.
**Peak thickness** sets the day and hour. **Section** and **Orbit in 3D** show
the same stock. Select any day on the lower graph to inspect its highest hour.

**The layer is hypothetical.** The upper map shows sampled ground. The cutaway
shows a conditional calculation on a sloped plane. It supplies no geophysical
section, liner elevation, conductivity measurement, pore survey, flow telemetry
or evidence of an incident at either coordinate. The model has no approved use
for permitting, sizing a system, certifying a design or predicting a discharge.

## Three comparisons to try

1. Keep the mixed square, first gauge and two truck slots in 2025. Compare the
   four conductivities. Read **Dec 31** alongside **Excess**. A low delivery to
   the sump can simply mean water is still held upstream.
2. Select **Even precipitation**. The same total falls in equal daily amounts.
   Interruption dates, temperature inputs and capacities stay fixed. Switch to
   **No interruption** to restore the observed precipitation sequence with all
   three services available. Each run starts empty.
3. Return to **Selected timing**. Set the service interruption to **Pump**.
   Reduce available pore space or the layer thickness. Read the hour of first
   crossing and the first hour beyond the assumed envelope separately. The
   orange line is the 30 cm comparison in KA-WST-13. A model crossing does
   not establish site performance.

The original [storm ledger](storm-operations.md) sends all slow release and
moisture directly to its sump. The alternative routes both through one additional
store. Each has its own treatment, dispatch and residual volumes. **Never add
the two balances.** The national paired table uses the direct-to-sump case.
It has no information about actual subsurface drainage.

## What the geometry means

| Assumption | Initial value | Control range |
|---|---:|---:|
| Horizontal distance to the collector | 30 m | 5–100 m |
| Rise divided by horizontal distance | 2% | 0–10% |
| Fraction of layer volume available to liquid | 30% | 10–60% |
| Layer thickness perpendicular to the slope | 60 cm | 30–120 cm |
| Hydraulic conductivity `k` | 10⁻⁴ m/s selected | 10⁻⁵, 10⁻⁴, 10⁻³, 10⁻² m/s |

The diagram shows one representative span. A triangular wetted section has
mean thickness half its maximum. The model applies that average over the
whole square. Its triangular shape, the position of the peak and the width
of the 3D block are drawing conventions. The height multiplier applies equally
to the grade and the water, with model values shown in real units. The
porosity control changes volume at a fixed thickness.

### A steady reference

Let `A` be horizontal area in m², `L` horizontal run in metres, `s` the slope
as a ratio, `c = 1/√(1+s²)` and `q` the average inflow per horizontal area in
m/s. The screening value in metres follows the original
[Giroud equation, Eq. 16 in Giroud, Zornberg and Zhao](https://sites.utexas.edu/zornberg/wp-content/uploads/sites/5286/2022/03/Giroud_Zornberg_Zhao_2000.pdf#page=16).

```text
h = L [√(s² + 4q/k) − s] / (2c)
```

The Python code uses an algebraically equivalent expression to avoid subtracting
two nearly equal numbers. This is a **steady, free-draining comparison** using
the mean flux entering the layer, including assumed moisture. It has no pump
outages or storage carry. At fixed flux and geometry the lower conductivity
gives the upper thickness. When a conductivity range is missing the standalone
screen returns `FWASTE-REF-807`, exit 4. A zero flux still requires the range.

### A separate hourly hypothesis

The transient extension below is an explicit modeling choice in this project.
It uses the steady relation as a response law. It is neither a transient solution
from the cited paper nor a calibrated model of a landfill.

For a pore fraction `n`, volume `V` in m³ and thickness `h` in metres, set
`C = A n / (2c)` and `V = C h`. Rearranging the steady relation gives a
hypothetical outflow. Let `r = c/L`. For a uniform incoming rate `f` in m³/s
during one hour, use

```text
free outflow = A k r h (s + r h)
dV/dt = f − u V − v V²
u = A k r s / C
v = A k r² / C²
```

The Python integrator subtracts the stationary root and solves for the reciprocal
of the deviation. The browser uses a hyperbolic tangent expression for the same
step. On a flat bed with no inflow the exact recession is `V(t) = V(0) / (1 + v V(0) t)`.
These formulas solve only the free step. The rest of the calculation is discrete.

* Combine the prior volume and this hour's arrivals. The difference between this
  amount and the free-step ending volume is the requested release.
* Admit at most the unused sump space plus what can be pumped into the free
  tank volume this hour. A pump interruption removes that second allowance.
  Outlet and haul interruptions can restrict later pumping through stored water.
  The **Limited** column counts hours when that downstream bound reduces release.
* Retain the balance in the layer up to `C` times its assumed thickness. Record
  excess water once outside the model. Its destination is unknown. In particular,
  the cap does not model leakage, pore pressure above the envelope or a breach.
* Mix incoming and stored tracer mass before distributing this hour's water.
  Move the same proportion of mass to storage, the sump and any excess. The
  [original hourly service rules](storm-operations.md#what-changes-the-result)
  then apply unchanged. Check layer mass at every hour and the combined water
  and tracer ledgers each day. Include snow and both response stores at year end.

The order of these operations matters. They do not resolve within-hour
backwater, travel paths through heterogeneous waste, drain spacing maps,
anisotropy, changing clogging, actual seepage or chemical transport. A constant
conductivity comparison can show which unknowns affect a conclusion. It cannot
identify which one applies at a given point.

## A pump interruption at the Bethlehem pair

Choose 2025, first gauge USW00014737, liquid precipitation, the mixed 225 m
square and two slots per day. Change **Unavailable service** to **Pump** and
**Duration** to **15 days**. Keep the start at the wettest three days. The
interruption spans May 13–27. Keep the four geometry defaults above.

| Reported point | k, m/s | Peak, cm | Hours ≥ 30 cm | Retained Dec 31, m³ | Beyond capacity, m³ |
|---|---:|---:|---:|---:|---:|
| ECHO A | 10⁻⁵ | 55.27 | 5,736 | 3,337.43 | 0 |
| ECHO A | 10⁻⁴ | 24.94 | 0 | 520.85 | 0 |
| ECHO A | 10⁻³ | 13.41 | 0 | 58.94 | 0 |
| ECHO A | 10⁻² | 10.82 | 0 | 3.47 | 0 |
| HH B | 10⁻⁵ | 60.00 | 6,581 | 4,253.52 | 2,849.59 |
| HH B | 10⁻⁴ | 41.13 | 571 | 781.52 | 0 |
| HH B | 10⁻³ | 23.37 | 0 | 91.62 | 0 |
| HH B | 10⁻² | 20.70 | 0 | 5.14 | 0 |

Look at B under **10⁻⁴ m/s**. Spreading the same annual rain evenly gives
18.53 cm at the peak. Restoring pumping with the original rain gives 28.69 cm.
Only the original rain and outage together cross the comparison mark.
The model still fits within the assumed 60 cm layer. Under **10⁻⁵ m/s** at B,
15,492.95 m³ reaches the layer, 8,389.84 reaches the sump and the rest is
retained or beyond capacity. The three destinations account for the original
input before rounding. Zero trips in that case says little about feasibility.

### Inspect the calculations

Use `case_args` from [the archive replay](storm-operations.md#reproduce-from-archives).
The input must match its saved digest and observation time. Use the original
relief study for HH. For `geometry` the grade is in percent. The standalone
`steady` command takes a ratio. The two commands name different inputs.

```bash
drain=tools/decision_checks/storm_drainage.py
for id in echo:2202787 hh:1003937; do
  python3 -I -B "$drain" scenario "${case_args[@]}" --id "$id" \
    --settings '{"outage":"pump","days":15}' --geometry '{"length":30,"grade":2,"pores":30,"thickness":60}' \
    | jq '{record,year,gauge,rows:[.hypotheses[].selected.layer |
           {k,max_height,hours_at_mark,held,outside,inflow,delivery}]}'
done
python3 -I -B "$drain" scenario "${case_args[@]}" --id hh:1003937 \
  --settings '{"outage":"pump","days":15}' --slice 1e-4 --hourly \
  | jq '.hypotheses[] | select(.selected.layer.k==0.0001) |
        .selected | {peak:.layer.max_height, first:.hours[.layer.first_mark], count:(.hours|length)}'
```

`--hourly` includes every hour for the selected conductivity under each timing.
Hour zero is the first modeled hour on January 1. A label gives the starting
hour of the interval and the stock at its end. The annual peak uses the full
unrounded maximum. On a long equilibrium plateau, the last floating digits can
depend on the form of the formula. Choose the first positive hour tied at the
nearest nanometre for the button. That tie rule makes no claim about precision
in the field. A dry year has no peak time.

The [browser replay](../tests/e2e/bd-140/storm_sections.py) checks six cases,
four conductivity choices and three timings, including a flat bed, a winter
case, no downstream storage and a year-end outage. It checks every hour and
each event time against the Python results, as well as cutaway navigation on
desktop and a 320-pixel touch viewport with WebGL disabled.
Run it in [the staged checks](storm-operations.md#verify-the-browser).

## Measured hours and the drainage layer

Would the same daily depth produce the same answer if it arrived before
breakfast? Start from the [hourly gauge screen](hourly-precipitation.md#which-observations-qualify).
The original shared-haulage comparison needs three complete gauge matches.
A single square with its own pickup slots needs only one. This admits 52
additional point-years in 2024 and 35 in 2025.

| Year | Matched points out of 807 | In at least one complete group | Selected gauges |
|---|---:|---:|---:|
| 2024 | 98 | 46 | 55 |
| 2025 | 75 | 40 | 37 |

Across the two years there are 136 different points and 76 gauges. A point
appears once per year at each placement, regardless of how many groups
include it. Some points use the same precipitation series. These counts
cannot estimate how common any outcome is at operating landfills.

For each of the 173 point-years, compare the actual station hours with the
same station's daily depth spread over 24 hours. Keep **all** precipitation
liquid. Use the centered 225 m square, mixed cover, 75% diversion, the
geometry above, two local pickup slots per day and the
[original service settings](storm-operations.md#what-changes-the-result).
Each year starts empty. Run all four conductivities with intact service,
then with the local treatment outlet or pump unavailable for four days.
Use the earliest wettest three consecutive days at that **one gauge**,
moving the start back one day if needed to keep the interruption in the
year. Keep those dates in both runs of each pair. This experiment has
no shared trucks or yard. The shared dispatch calculation has no layer.

### The mark and the capacity answer different questions

In the centered comparison, changing timing alone never changed whether
the layer reached **30 cm**. In 516 of 2,076 pairs both runs reached it.
In the other 1,560 neither did. The number of hours at or above the mark
increased in 263 pairs and decreased in 226. Annual trips changed in 575.
The four conductivities are assumptions. Counts below are out of the same
173 point-years in each row.

| k, m/s | Service | Both reach 30 cm | Both exceed capacity | Only recorded hours exceed capacity | Trips differ |
|---|---|---:|---:|---:|---:|
| 10⁻⁵ | Intact | 165 | 72 | 1 | 0 |
| 10⁻⁵ | Outlet down | 165 | 72 | 1 | 0 |
| 10⁻⁵ | Pump down | 165 | 72 | 1 | 0 |
| 10⁻⁴ | Intact | 4 | 1 | 0 | 14 |
| 10⁻⁴ | Outlet down | 4 | 1 | 0 | 15 |
| 10⁻⁴ | Pump down | 5 | 1 | 0 | 13 |
| 10⁻³ | Intact | 1 | 1 | 0 | 66 |
| 10⁻³ | Outlet down | 1 | 1 | 0 | 67 |
| 10⁻³ | Pump down | 2 | 1 | 0 | 61 |
| 10⁻² | Intact | 1 | 1 | 0 | 115 |
| 10⁻² | Outlet down | 1 | 1 | 0 | 123 |
| 10⁻² | Pump down | 2 | 1 | 0 | 101 |

There were no pairs with excess only under uniform rain. Capacity means
the volume associated with the assumed 60 cm thickness. Excess above
10⁻⁹ m³ counts before rounding. The model stops storing water at the cap.
It cannot determine the height or fate of any additional water.

### A dry hour in Maryland Heights

The three differences in capacity status come from **one** point-year,
`hh:1008252` in Missouri in 2025, under the slowest assumed conductivity.
Station `USC00237452`, 20,330 m from the reported point, recorded
1,081.532 mm for the year. On July 21 it recorded 63.246 mm, all before
09:00 standard time. July 24 was dry. Yet the first excess appeared in
the hour beginning at midnight on July 24 and continued through the hour
beginning at 22:00. Previously stored water was still moving through the
slow response and drainage layer.

| Centered, k = 10⁻⁵ m/s, intact service | Uniform day | Recorded hours |
|---|---:|---:|
| Annual inflow to layer, m³ | 10,869.379 | 10,869.430 |
| Still in slow response at year end, m³ | 0.879 | 0.828 |
| Peak thickness, cm | 59.98268 | 60.00000 |
| Hours at or above 30 cm | 6,475 | 6,473 |
| Delivered to sump, m³ | 7,585.661 | 7,576.453 |
| Retained in layer at year end, m³ | 3,283.718 | 3,281.884 |
| Beyond capacity, m³ | 0.000 | 11.093 |
| Hours with downstream restriction | 0 | 0 |
| Truck trips | 0 | 0 |

The slow response carries a little more water into January in the uniform
case. Adding that stock to layer inflow gives the same 10,870.258 m³
on both sides. The sump delivery, final layer stock and excess sum to layer
inflow. The uniform peak is only **0.173 mm** short of the cap. The extra
digits show how close this calculation is to changing sides. They imply
no such knowledge of drainage at the site.

### When a pump interruption changes the comparison

Hold each rain schedule fixed and compare intact service with each
interruption. The centered pump interruption adds six crossings of the
30 cm mark in 1,384 comparisons. These are the two rain schedules for
each of the three rows below. An outlet interruption adds none in the
other 1,384 comparisons. Neither interruption removes a crossing or
changes whether water exceeds layer capacity. Both points below would
have been missed by requiring a complete shared-haulage group.

| Recorded hours | k, m/s | Intact peak, cm | Outlet down peak, cm | Pump down peak, cm | Hours ≥ 30 cm with pump down | Trips, intact → pump down |
|---|---:|---:|---:|---:|---:|---:|
| Kapolei, HI, 2024 | 10⁻³ | 25.529 | 29.478 | 33.713 | 109 | 96 → 91 |
| Kapolei, HI, 2024 | 10⁻² | 23.306 | 27.256 | 30.588 | 43 | 113 → 106 |
| Evansville, IN, 2025 | 10⁻⁴ | 28.330 | 28.330 | 30.142 | 24 | 0 → 10 |

Kapolei (`hh:1007708`, `USC00518945`, 18,360 m) loses the pump from
May 15 through 18. Without pumping, the receiving sump can fill and
less water can leave the layer. At 10⁻² m/s the uniform comparison also
crosses the mark, for only 15 hours. Evansville (`hh:1003626`,
`USC00126151`, 22,469 m) loses the pump from April 3 through 6.
It crosses for 19 hours with uniform rain. Both the duration and the
direction of the change in trips matter when interpreting a peak.

### Move the square without changing the rain

After seeing the centered cases, we checked the other four placements
already in the terrain study. Each move is four samples on the north-up
25 m grid. The square still covers 50,625 m². Shifting it can change
which exterior samples shed water into it. Hold the original gauge,
depths, interruptions, assumed layer and service rules fixed. Gauge
distance refers to the original point. None of these squares defines
an operating boundary.

For Kapolei in 2024, use the May pump interruption and 10⁻² m/s.
At this site, a move north reduces the simulated uphill area by
238,750 m². A move south adds 35,625 m². Even the number of trips
changes with the placement.

| Center of square | Additional uphill m² | Uniform peak, cm | Recorded peak, cm | Hours ≥ 30 cm, uniform | Hours ≥ 30 cm, recorded | Trips, recorded |
|---|---:|---:|---:|---:|---:|---:|
| 100 m north | 20,000 | 21.364 | 21.952 | 0 | 0 | 67 |
| Original point | 258,750 | 30.070 | 30.588 | 15 | 43 | 106 |
| 100 m south | 294,375 | 31.403 | 31.944 | 66 | 79 | 113 |
| 100 m west | 39,375 | 22.055 | 22.630 | 0 | 0 | 68 |
| 100 m east | 243,750 | 29.511 | 30.019 | 0 | 8 | 102 |

The eastward shift puts the recorded peak **0.19 mm** above the mark.
Both rain schedules require 102 trips there. A trip count alone would
miss the change in peak thickness.

### How much depends on placement?

The five placements give **20,760 annual runs**. There are two ways to
compare them. The first holds the square still and changes rain timing.
The second holds timing still and moves the square.

**Change timing.** Only five of the 10,380 pairs disagree on reaching
30 cm. Three reach it only with recorded hours and two only with uniform
rain. The table includes all five. Apex uses station `USC00310750` in
2024 and `USC00317079` in 2025. The difference between years there
cannot be attributed to the move alone.

| Point and year | Move | k, m/s | Service | Uniform peak, cm | Recorded peak, cm | Hours ≥ 30 cm, uniform → recorded |
|---|---|---:|---|---:|---:|---:|
| Kapolei `hh:1007708`, 2024 | East | 10⁻² | Pump down | 29.511 | 30.019 | 0 → 8 |
| Dallas `hh:1006817`, 2024 | North | 10⁻⁴ | Pump down | 29.753 | 30.136 | 0 → 24 |
| Apex `hh:1004408`, 2024 | South | 10⁻⁴ | Pump down | 29.908 | 30.007 | 0 → 5 |
| Apex `hh:1004408`, 2025 | East | 10⁻⁴ | Intact | 30.153 | 29.875 | 25 → 0 |
| Apex `hh:1004408`, 2025 | East | 10⁻⁴ | Outlet down | 30.153 | 29.875 | 25 → 0 |

Six pairs disagree about excess beyond 60 cm, all under the slowest
conductivity in Maryland Heights in 2025. For each of the three service
settings, recorded hours give 11.093 m³ beyond capacity at the original
`hh:1008252` point and 5.904 m³ at `hh:1006442` shifted east. Uniform
rain gives zero in each case. Both points use the same gauge. Move
`hh:1008252` in **any** of the four directions and both rain schedules
exceed capacity, even with intact service.

**Change location.** Keep the point-year, conductivity, service and
rainfall schedule fixed. Count a difference once if the five placements
do not all agree, even when several directions differ from the center.

| Outcome | Cases that change out of 4,152 | Point-years affected out of 173 |
|---|---:|---:|
| Reaches 30 cm | 22 | 6 |
| Exceeds the assumed layer capacity | 111 | 17 |
| Annual number of trips | 1,995 | 171 |

The second comparison reuses the same water records and many of the
same terrain samples. These are sensitivity checks. The five placements
have no assigned probabilities. In particular the near misses give a
reason to check the actual contributing area before relying on any one
of these thresholds.

### Replay a placement

Use the first Bash block in [Replay the comparison](hourly-precipitation.md#replay-the-comparison)
to check the edition and set `py`, `tool`, `e2e`, `work`, `folder` and
`inputs`. The [point calculation](../tools/decision_checks/hourly_drainage.py)
is a separate command. Its method digest covers the paired model, the
drainage procedure and both implementations of the layer. Check that
digest separately from the original field data. The following command
includes hourly values for the entire station year.

```bash
layer_method=5e73ae725eb531df13071fd5a0abec8ebf95a40056f029fd0b1b6ced95fca3e8
layer=("${py[@]}" "$tool/hourly_drainage.py" "${inputs[@]}" --expect-method "$layer_method")
timeout -k 10 300 "${layer[@]}" --out "$work/point.json" point \
  --id hh:1008252 --year 2025 --position center --k 1e-5 --outage none
jq '{inputs,first:.measured.layer.first_excess,at_first:.measured.hours[4896],
     sent_to_sump:.measured.service_hours[4896].inlet,
     shortfall:[.uniform.layer.outside,.measured.layer.outside]}' "$work/point.json"
```

Change `--position` to `west`, `east`, `north` or `south` to translate
the square by 100 m. Use a fresh `--out` for each comparison. The
`inputs` record identifies the position, station, areas and effective
start. The defaults describe the original local service controls. The
effective outage and conductivity are in `outage` and `k`. The first hour
of January 1 is index zero. The beginning of July 24, 2025 is index 4,896.
For a pump interruption at Kapolei, use `--id hh:1007708 --year 2024
--position center --k 1e-2 --outage pump`. Missing conductivity returns
`FWASTE-REF-807`, exit 4. Missing coverage returns `FWASTE-REF-253`, exit 5.
Using a point that lacks complete neighbors is valid for local pickups only.

For the full set, run the following in the same shell. The
[second calculation](../tests/e2e/bd-140/hourly_layers.py) reads the
dispatch and relief inputs by the pins in the parent studies. In an
offline Chrome process it moves the square over the original elevation
samples, traverses the grid uphill and runs the JavaScript engines used
in Storm operations. It compares annual balances and event times in the
population report and every stored hour in the point report. It does
not establish field agreement. Allow time for a full replay.

```bash
timeout -k 10 10800 "${layer[@]}" --out "$work/placements.json" population
jq '.counts.center.timing, .counts.center.interruptions' "$work/placements.json"
browser=(uv run --no-project --python 3.11 --with playwright python -I -B)
export FWASTE_E2E_RUN_ID="layer-$(uuidgen)"
for file in point placements; do
  report="$work/$file.json"
  digest=$(shasum -a 256 "$report" | cut -d' ' -f1)
  timeout -k 10 3630 "${py[@]}" tests/e2e/harness.py step --gate GATE-LEACH-02 --bead BD-086b \
    --step "layer-$file" --timeout 3600 -- "${browser[@]}" "$e2e/hourly_layers.py" "${inputs[@]}" \
    --dispatch "$folder/dispatch.json" --relief "$folder/relief.json" \
    --report "$report" --report-pin "$digest" --out "$work/$file-checked.json" | tee -a "$work/layers.jsonl"
done
```

For each location `counts` compares the same 173 point-years. In
`timing`, the first member of a pair has uniform rain and the second
has the recorded hours. In `interruptions`, the first has intact service
and the second has the indicated interruption, with the same rainfall
schedule. A key such as `0.001-pump-measured` refers to k = 10⁻³ m/s,
a four-day pump interruption and recorded hours. `marked_second_only`
counts new crossings. `longer` counts increases in duration, including
longer periods at points that already reached the mark.

To reproduce the location comparison from the checked report, group
the runs by everything except position. Compare the unrounded outcomes.

```bash
jq '
  [.rows[] | .inputs as $p | .scenarios[] | . as $s |
    ("uniform","measured") as $rain |
    [$p.id,$p.year,$s.k,$s.outage,$rain,
     ($s[$rain].layer.hours_at_mark > 0),
     ($s[$rain].layer.outside > 1e-9), $s[$rain].service.trips]]
  | group_by(.[0:5]) as $runs
  | def changes($i):
      [$runs[] | select((map(.[$i]) | unique | length) > 1)]
      | {cases:length, point_years:(map(.[0][0:2]) | unique | length)};
    {annual_runs:length, comparisons:($runs|length),
     mark:changes(5), capacity:changes(6), trips:changes(7)}
' "$work/placements.json"
```

## Reference arithmetic

Run from the repository root. These checks use no field data.

```bash
drain=tools/decision_checks/storm_drainage.py
python3 -I -B "$drain" reference
python3 -I -B "$drain" steady --flux 1e-8 --length 30 --grade 0.02 --k 1e-5 1e-2
python3 -I -B "$drain" cover --rain-inches 40 --acres 10 --before active --after covered \
  --extra-mm 60 --before-ce 0.60 --after-ce 0.75
```

For **KA-WST-12**, use 43,560 ft² per acre, 144 in² per ft² and 231 in³ per
US gallon. The fractional arithmetic retains unrounded gallons through the
assumed price calculation and rounds each displayed result once.

| Under 40 inches of rain | Annual gallons | At $0.08 per gallon |
|---|---:|---:|
| Active, 20 acres at 30% | 6,517,029 | $521,362 |
| Capped, 100 acres at 2% | 2,172,343 | — |
| Saved by rain cover, 10 acres from 30% to 5% | 2,715,429 | $217,234 |

The separate cover example assumes an additional 60 mm stays in place over
10 acres and assumed collection efficiency rises from 60% to 75%. The associated
changes are **2,428.114 m³** of extra occupied space and **15 percentage points**.
Neither follows from water savings. Set `--extra-mm 0` and the two efficiencies
equal to remove both changes without altering the water estimate. These are
conditional inputs. They do not specify material behavior, methane recovery
or an observed disposal contract.

For **KA-WST-13**, `q = 10⁻⁸ m/s`, `L = 30 m` and `s = 0.02`.

| k, m/s | Original equation, m | At locked precision, m |
|---:|---:|---:|
| 10⁻² | 0.001496568 | 0.0015 |
| 10⁻⁴ | 0.124288919 | 0.124 |
| 10⁻⁵ | 0.695126421 | 0.695 |

The [locked references](../registries/ka.toml) retain their own precision.
The comparisons and [tests](../tools/decision_checks/test_storm_drainage.py)
do not supply an independent KA run, GateRecord or closure of BD-086 or BD-086b.
