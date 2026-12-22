# When two landfills need the same alternative

A site stops receiving waste for a month. A nearby site stops too. Even if
each could find enough alternatives on paper, do they both fit at once?

The [local atlas](us-waste-twin.md#read-a-current-edition) uses EPA municipal
landfill filings, reported coordinates and historical intake. You supply the
interruption and the extra pace each possible receiver can sustain. The
screen lets waste move in one-kilogram increments. **Truck shifts**
then tests those assignments with [whole trips and timed appointments](intake-truck-shifts.md).
Both calculations lack a road network, permit eligibility, material
compatibility, ownership constraints, prices and service agreements.
Treat each candidate as a question for the next investigation.

## Follow a case on the page

Open **Intake interruptions** at the [verified bookmark](us-waste-twin.md#read-a-current-edition).
The study starts with the final allocation for the two California sites below.
The figures above the diagram always describe that final result. Step backward
twice, or focus the slider and press Home and then right five times. At step
five, assigning Mid-Valley to California Street is cheaper in distance if
Badlands moves 1,043,568 kg from California Street to El Sobrante. **Account
for every kilogram** lists the changes with the exact metre counts.

Choose **Reported points** to compare the locations. North is up. Circles
are approximate in this flat view. Select a point or a name under **Who
could say no?** to check the recorded coordinates, intake, signed balance,
peak, assignments and source row. Points may overlap. The permit and
filing comparisons have their own dates.

Under **What would have to change?**, keep the default cases and choose
50 km and +50%. All displaced kilograms fit. The worst single refusal still
leaves 72,349,611 kg. At 50 km and +100% every single refusal fits. This
exercise changes the assumed throughput. It supplies no evidence a receiver
can operate that fast. Each cell retains exclusions that are still in range.
Directly changing an origin or the radius clears local exclusions.

* **One refusal breaks the fit** uses Badlands and San Timoteo. Withhold
  El Sobrante and the gap grows from zero to 57,925,535 kg.
* **Two IDs, 235 m apart** keeps both Wisconsin program IDs. **No neighbors
  on Kauai** leaves Kekaha without a candidate even at 150 km in this set.
* **Truck shifts** keeps the routes you assigned. In the starting case
  42,921,257 kg of assigned work remains after 30 days with 16 hypothetical
  trucks per origin. This comes on top of the 52,246,954 kg without a
  destination. [Follow a load and test the limits](intake-truck-shifts.md#follow-the-first-truck).
* **Across the U.S.** starts with pairs that would fit if considered
  separately. Select a case to open its exact interruption. Individual
  exclusions apply only to the local calculation.
* **Earlier filings** includes reporters that cannot enter the 2023 test.
  Select a reporter and an ending year. The chart leaves gaps for missing
  amounts. Below it, compare a selected starting year or all 13 national
  starting years with the next filings.

The local address keeps the selected study, comparison and assumptions.
Presentation choices such as the replay step and the map layer reset.
Older links refuse across editions. Never publish one.

## Badlands and Mid-Valley

Start with California reporters `1000046` and `1003918`. In this scenario
each loses all its normal intake for 30 days. Look within 50 km of each
reported point. Allow receivers to take up to 25% more than their 2023
daily average, while leaving room for a normal year. Exclude both original
reporters from both searches, even when checking them separately.

| Quantity | Badlands | Mid-Valley |
| --- | ---: | ---: |
| Reported 2023 intake, metric tons | 793,511.6 | 1,078,073.8617 |
| Displaced in 30 days, kg | 65,220,132 | 88,608,811 |
| Alternative supply accessible only to this origin, kg | 0 | 21,103,994 |
| Supply also accessible to the other origin, kg | 80,477,995 | 80,477,995 |
| Moved in the proportional split, kg | 43,068,558 | 58,513,431 |

Each search alone fits. Taken together they require **153,828,943 kg**.
The shared column can only be used once, leaving **101,581,989 kg**
of distinct supply and a **52,246,954 kg** gap. Giving Badlands priority
moves all its displaced mass and 36,361,857 kg from Mid-Valley. Giving
Mid-Valley priority moves 12,973,178 kg from Badlands. The allocation
changes. The total shortfall stays the same.

Six other program records fall within at least one screen.

| Receiver | Reported point distance in km from Badlands / Mid-Valley | Modeled extra kg | Assigned from Badlands / Mid-Valley in kg |
| --- | --- | ---: | ---: |
| Lamb Canyon | 14.035 / 48.819 | 11,693,449 | 11,693,449 / 0 |
| Olinda Alpha | outside / 44.789 | 0 | 0 / 0 |
| San Timoteo | 11.166 / 23.637 | 6,898,655 | 6,898,655 / 0 |
| Azusa | outside / 47.042 | 21,103,994 | 0 / 21,103,994 |
| El Sobrante | 38.061 / 40.452 | 60,842,323 | 24,476,454 / 36,365,869 |
| California Street | 17.642 / 19.444 | 1,043,568 | 0 / 1,043,568 |

Three details change the interpretation.

* **Olinda Alpha** reports 1,847,193 metric tons of annual intake and
  a calculated balance of 1,723,271 metric tons. The reserve assumption
  leaves zero extra stock there. Using the pace constraint alone would
  reduce the joint shortfall to 14,290,934 kg.
* **Azusa** includes “INERT LF” in its reported name. Treating every
  receiver as interchangeable could be seriously misleading. Excluding
  `1007682` alone increases the gap to 73,350,948 kg. The study cannot
  establish the eligibility of any particular stream.
* **El Sobrante** supplies more than half the modeled total. Excluding
  `1007693` alone raises the gap to 113,089,277 kg. The calculation
  reassigns the remaining supply. Simply subtracting a receiver's original
  assignment can overstate the effect in other cases.

[Check Badlands against the state record](capacity-review.md#compare-california-on-its-own-terms).
The state volume and federal calculation are far apart even when aligned
to the same earlier date. The national interruption uses only the federal
record. A favorable result cannot resolve that disagreement.

## How the calculation works

The [model](../tools/decision_checks/intake_flow.py) uses a 365-day year
and the filed 2023 mass in metric tons. The default loss is 100%. Loss
can be 25%, 50% or 100%, for 7, 30, 90 or 365 days. Each origin displaces
its annual mass × 1,000 × days / 365 × fraction lost. Round up to a whole
kilogram at each origin. Round down the following caps at each receiver.

1. **Pace only.** Multiply normal daily kg by days and 10%, 25%, 50% or
   100%. This is hypothetical extra throughput. Even a negative calculated
   balance stays visible in this permissive comparison.
2. **Reserve a year.** Take the smaller of that extra throughput and the
   positive part of the 2023 signed balance minus a full normal year.
   The balance is design less cumulative reported placement in metric tons.
   Convert to kg before taking the floor. A missing balance contributes zero
   modeled supply. Its source remains unknown. No settlement, expansion or
   recovery of space is assumed.
3. **Prior peak.** Also cap the increase at the excess of the highest
   reported annual intake in 2019–23 over 2023, prorated over the same
   days. Require five consecutive open years with annual reports. Twenty of
   916 active reports lack that history. A high annual total once provides
   no assurance of a sustained surge now.

Each receiver has one common cap for both origins. Set the cap to zero for
a withheld record. A radius of 25, 50, 100 or 150 km uses great-circle
distance between reported points, rounded to the nearest metre, inclusive
at the edge. Keep program IDs separate. Two IDs, 1007212 and 1007725,
have points only 235 m apart. There is no guarantee of two independent
facilities, or even that the point marks an entrance. The radius is a
geographic screen only. There is no claim about a disposal market or
a drivable route.

### Check a maximum without trusting the assignment

Let displaced kg be A and B. Let L be supply only A can reach, R only B
can reach and S the shared pool. The maximum that can move is

```text
F = min(A + B, B + L + S, A + R + S, L + R + S)
```

No assignment can move more than demand or total supply, or send more
through either side than the receivers it can reach. These four bounds
are enough. Fill the exclusive pools first and split S between the
unmet portions. The [second calculation](../tests/e2e/bd-231/intake_sources.py)
uses this construction. It also removes the largest receiver from each
pool in turn to find the worst single withdrawal.

The feasible amount from A is between `max(0, F − B, F − R − S)` and
`min(A, L + S, F)`. Priority selects one end. The proportional split
rounds `F × A / (A + B)` to the nearest kilogram, ties toward A, then
clips to that interval. Among assignments with that split, the solver
minimizes the sum of kilograms times straight-line metres. It fills A's
nearest slots, then either uses free slots for B or moves some A to
another receiver to make room. Ties favor a direct assignment, then the
lower receiver ID. The result contains every exchange and the exact
kg·m total as a decimal string. Divide by one million for metric ton-km.
It is a distance comparison at the chosen split. It omits return journeys.

The checker totals both origins, checks every limit and rejects a cheaper
exchange. Treat idle room as a third user with zero cost. Any improving
redistribution with the same origin totals would contain an improving
cycle among two or three users. The checker tests each such cycle.

## See how often the assumptions matter

The 1,335 historical HH reporters include 1,125 with a 2023 report. Of
these, 192 show closed, ten lack annual intake and seven have zero
intake. All 916 open reporters with positive intake have a point. Of
those 916, 849 have positive calculated balances, 66 have nonpositive
balances and one lacks a balance. Keep every one as an origin. Sweep
each separately, then the **830 distinct unordered pairs within 50 km**
of each other. Keep those pairs fixed when the receiving radius changes.
The separate searches in each pair both exclude the two interrupted
reporters. They can differ from two single-origin runs.

| Receiving rule at 50 km | Singles fit / 916 | Pairs fit / 830 | Each fits separately but joint case fails | Separate searches overcount kg |
| --- | ---: | ---: | ---: | ---: |
| Pace only | 241 | 107 | 30 | 378 |
| Reserve a year | 232 | 94 | 33 | 378 |
| Prior peak | 97 | 21 | 10 | 404 |

The final column counts pairs, including cases where the individual
searches already fell short. At the default radius, 221 single origins
and 70 pairs have no alternative point in range. Recalculate after
losing any one receiver, one at a time. In the table below the reserve,
pace allowance, duration and lost fraction are unchanged.

| Radius | Singles fit | Singles still fit after any one withdrawal | Pairs fit | Pairs still fit after any one withdrawal |
| ---: | ---: | ---: | ---: | ---: |
| 25 km | 57 | 11 | 6 | 1 |
| 50 km | 232 | 72 | 94 | 21 |
| 100 km | 570 | 432 | 432 | 311 |
| 150 km | 758 | 692 | 656 | 584 |

A site can appear in many scenarios. Do not add their tonnage or treat
the counts as independent events or estimated probabilities. The sweep
uses all receivers. Withholding individual receivers is local to the
chosen case.

## Compare with later filings

For every year from 2010 through 2022, start from open reports with
positive annual intake. Test which could absorb a full year's increase of
25% under the same screens, using only that year and the four preceding
years to find the peak. Compare the next reported annual total to 125%
of the starting intake, before rounding. An explicit zero counts as lower.
An absent value stays unknown, including a missing filing. An earlier
reporting year in this retrospective release does not recreate an archive
as it existed then.

| Starting screen | Met the threshold | Lower next report | No next quantity | Met threshold outside screen |
| --- | ---: | ---: | ---: | ---: |
| Pace only | 1,001 | 10,940 | 205 | 0 |
| Reserve a year | 894 | 9,703 | 140 | 107 |
| Prior peak | 233 | 1,200 | 22 | 768 |

There were 12,146 starting observations. The strictest screen missed
768 of the 1,001 later increases. A quiet year can reflect weak demand.
A larger filing can reflect new design or changed reporting. Neither
outcome measures available surge capacity.

A second check follows the **11,494 comparable consecutive balances**
with the same first placement year. Starting with last year's signed
balance, subtract last year's intake again. The difference between this
estimate and the next reported balance equals

```text
new intake − previous intake + revisions to older quantities − design change
```

The estimate was higher 6,007 times and lower 5,446 times, with 41 ties.
It missed 59 later negatives and projected 229 negatives where the next
balance was nonnegative. At Quarantine Road (`1001568`) the 2022 carry
estimate was 7,948,535.0211 metric tons. The 2023 calculation was
−302,008.8382. Design was unchanged, but revisions to 38 earlier years
added 8,194,052.7937 metric tons to the filed cumulative amount. Inspect
the [airspace history](landfill-airspace.md) before treating an abrupt
change in a reported balance as new physical placement.

## Run the same comparisons

Use Bash from the repository root with the retained source archives. The
receipt identifies the current installation. The replay checks the
inventory, EPA history and both state sources before running the comparison.

```bash
tool=tools/decision_checks/capacity.py
python3 -I -B "$tool" --replay interrupt 1000046 1003918
python3 -I -B "$tool" --replay interrupt 1000046 1003918 --exclude 1007682
python3 -I -B "$tool" --replay interrupt 1000046 1003918 --priority second --mode peak
python3 -I -B "$tool" --replay sweep --days 30 --radius 50 --loss 100 --surge 25
python3 -I -B "$tool" --replay history | jq '.result["2022"]'
```

Use `--all` after `sweep` to include the rows. The three numbers under
each receiving rule are missed kg, kg double-counted if evaluated separately,
and worst missed kg after any one receiver declines. Repeated or out-of-range
exclusions and repeated origins refuse with `FWASTE-REF-531`. Restore a
valid list from the unmodified comparison before retrying. Keep results
and saved links local. No data export or dispatch is authorized.
