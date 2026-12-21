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
