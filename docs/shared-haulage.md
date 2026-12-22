# Shared haulage

**Open the [verified local atlas](us-waste-twin.md#read-a-current-edition) and choose Shared haulage.**
Start with **Moreno Valley**, **2025**, **Fullest first** and **One more truck**.
The two schedules move the same 120 m³ on February 16. One leaves 7.320 m³
of demand without storage that day. The other leaves 27.320 m³. Look at the
last pickup, which point gets it and how long remains before the next shift.

This is an experiment with three hypothetical cells and one hypothetical yard.
Reported US landfill coordinates, weather and terrain are the observations.
No common owner, actual cell boundary, route, vehicle, pump, storage limit,
receiving agreement, outage, treatment performance or discharge is inferred.
**Unmet storage** is water the model cannot hold or serve under the stated
assumptions. It is removed from the simulated inventory and tracked. It has
no inferred destination. A zero does not certify a facility, a route or a design.

**What if most of a day's rain falls before the first pickup?** Use
[Hourly rain](hourly-precipitation.md) to compare a complete station's
recorded hours against its own daily totals. The new screen retains all
771 anchors. Only 38 groups qualify in 2024 and 33 in 2025. Moreno Valley
has no complete match in 2025. Open Denton for an example with one shared
gauge and Glencoe for three different gauges.

## Follow the February 16 shift

The anchor is a GHGRP Subpart HH record. Each row below uses a centered
50,625 m² square. The cells use the same controls and different public inputs.

| Point | ID | 2025 precipitation station | Gauge distance | Area routing into square | Assumed yard leg | One-way time |
|---|---|---|---:|---:|---:|---:|
| A · Moreno Valley | `hh:1000046` | US1CARV0018 | 9,666 m | 0 m² | 5,000 m | 6 min |
| B · Redlands | `hh:1004692` | USC00047306 | 3,326 m | 0 m² | 19,516 m | 24 min |
| C · Beaumont | `hh:1002134` | US1CARV0100 | 4,615 m | 572,500 m² | 23,246 m | 28 min |

1. Select **Outage start**. Local treatment stops at all three points on
   February 13 for four days. The date comes from the three points' combined
   wettest three-day window under the default rules.
2. Select **Biggest difference**. On February 16 all three gauges show
   0 mm. Earlier infiltration is still draining. The three modeled daily
   sump inflows are 133.684, 72.636 and 148.445 m³, including moisture.
3. Choose a colored trip or focus it and press Enter or Space. Follow the
   recorded request, booking, yard departure, arrival at the cell, pickup,
   return, bay time and finish. The tank gives up water only at pickup.
   **Read every ticket on this shift** lists both runs in booking order.
4. Expand **Delayed calls**. One truck spends 25 point-hours turning
   requests away because it is busy. With two trucks this falls to 10, but
   requests delayed by the daily limit rise from 2 to 17. Each run also
   loses three point-hours because a return before closing is impossible.

| Booking number | One truck, point and pickup | Unloaded by | Two trucks, point and pickup | Truck | Unloaded by |
|---:|---|---|---|---:|---|
| 1 | A · 07:00 | 07:36 | A · 07:00 | 1 | 07:36 |
| 2 | C · 09:00 | 09:58 | C · 07:00 | 2 | 08:06 |
| 3 | A · 11:00 | 11:36 | A · 09:00 | 1 | 09:36 |
| 4 | C · 13:00 | 13:58 | A · 10:00 | 2 | 10:36 |
| 5 | A · 15:00 | 15:36 | C · 11:00 | 1 | 11:58 |
| 6 | C · 17:00 | 17:58 | A · 12:00 | 2 | 12:36 |

The first truck is reserved at 06:00, departs at 06:24 and loads at A from
06:30 to 07:00. It reaches the bay at 07:06. In the second run the other
truck leaves at 06:02, picks up at C at 07:00, gets back at 07:28 and waits
eight minutes for that bay. By 11:00 the two-truck schedule has booked all six
loads. C gets 40 m³ of service instead of 60. A gets 80 instead of 60.
B gets no pickup in either run that day.

The two simulations already have different stocks at midnight. Relative to the
one-truck run, A starts February 16 with 20 m³ more in its tank, B with 20 m³
less in its sump, and C with the same tank and sump. The extra 20 m³ picked
up at A leaves its February 16 unmet volume unchanged. C's rises by 20 m³.
On February 17 its shortfall is 0.448 m³ lower, leaving **19.552 m³ more over
the year**. Each column below starts afresh on January 1.

| Annual outcome, 2025 | One truck | Two trucks | Two trucks with late slots protected |
|---|---:|---:|---:|
| A unmet, m³ | 11.962 | 11.962 | 31.962 |
| B unmet, m³ | 0 | 0 | 0 |
| C unmet, m³ | 9.251 | 28.803 | 28.803 |
| Total unmet, m³ | 21.213 | 40.765 | 60.765 |
| Trips | 211 | 209 | 209 |
| Minutes on trips | 20,296 | 21,028 | 21,528 |
| Days with pickups | 104 | 105 | 96 |

An operator could park the second truck and keep the first book.
Adding capacity expands the feasible choices. These schedules compare how
one greedy rule actually uses those choices. **Hold slots** tests a second
idea suggested by the first result. It protects two of six slots until 14:00
when two trucks share the yard. On this date both late pickups move to 15:00.
The two returns queue differently and A has already missed some service.
This follow-up was chosen after seeing the initial reversal.

## Move the interruption

Open **Did the outage date decide it? → Test every start**. The daily sequence
of weather stays fixed. Each start gets a full annual replay from empty stocks
for both plans. No event may cross the year end. Each bar shows the difference
in annual unmet volume, comparison minus base. The slider, the seven nearby
starts and **Replay this start** take you to a particular shift. Replaying
chooses an explicit start. **Reset** restores retrospective timing.

| Moreno Valley, two vs one, four-day loss of treatment | Possible starts | Less unmet | Tied | More unmet | Starts with a shortfall under either plan |
|---|---:|---:|---:|---:|---:|
| 2024 | 363 | 4 | 354 | 5 | 363 |
| 2025 | 362 | 0 | 360 | 2 | 2 |

* In 2024 the wettest eligible window starts February 5. Two trucks reduce
  the annual shortfall from 1,556.935 to 1,545.760 m³. Starting one day later
  changes the result from 1,607.612 to 1,615.636 m³. February 6 gives the
  largest base shortfall.
* In 2025 only February 13 and 14 give different total volumes. Starting on
  the 14th changes 12.136 to 20.765 m³. The other 360 starts give zero for
  both plans.

The 725 windows overlap. None is weighted by how likely downtime would be on
that day. These counts are a sensitivity check, with no claim about failure
probability. The weather years were selected for coverage. The exercises
were designed after looking at this group. To vary a single condition,
select an explicit date before changing gauges, temperature treatment or
duration. **No interruptions** turns off both the local and shared outage.

## Carry water across New Year

Open **What was in storage on January 1?** for Moreno Valley. Choose
**All liquid**, **Normal service** and **One truck**. The question here
is how many trips a January reset can hide. The two calendars use the
same stations and one unchanged fleet. They do not model buying a truck
on January 1.

This panel takes the three points from the main screen. It uses its own
controls. The dates, gauges and interruptions differ from the February
walkthrough. Beaumont uses US1CARV0018, the same rain gauge as Moreno
Valley, because the pair of years must use one complete station at each
point. Redlands keeps USC00047306. There is no automatic storm date.

1. Start empty on January 1, 2024. Run the 366 days of 2024 alone. Extend
   the run to December 31, 2025, starting from the same empty state. Every
   2024 daily record, delayed call and ticket must agree exactly with the
   shorter run. This tests whether future weather can change earlier work.
2. Keep the 731-day calculation running over midnight. Snow, fast and slow
   stores, sump and tank volumes, tracer and waiting calls carry through.
   A load due before closing cannot cross into tomorrow. Each morning
   has a fresh quota, empty bay calendar and its own treatment allowances.
3. Run 2025 again from empty. The same precipitation, temperatures if
   selected, storage, treatment, dispatch rule, yard hours and interruptions
   apply on each of the 365 days. Compare only the 2025 part of each run.
   For the continuous run subtract the earlier cumulative flows and add
   the opening inventory to the second year's incoming water and tracer.

The modeled opening stock is 263.209 m³ at A, 256.389 m³ at B and
255.011 m³ at C. Summing before rounding gives **774.608 m³**,
including 0.127 m³ in the slow stores. The system also carries
237.596 kg of tracer. Choose **First different pickup day** for January 3
and **Last different pickup day** for February 19. On 36 dates the ordered
list of points, pickup times or volumes differs. The shortfall at every point
on every day matches to the litre. That does not mean the same work was done.

* The empty calculation makes **201 trips**. Carrying water forward takes
  **249**. The difference adds 4,856 minutes on trips and 1,631.208 km of
  modeled driving. The two schedules both show 300.636 m³ unmet at C.
* The additional 48 loads move 960 m³. Local treatment drops from
  10,814.549 to 10,629.157 m³. Subtract the 185.392 m³ reduction from
  those 960 m³ and the difference accounts for the opening stock.
  Both finish with 389.679 m³ in storage.
* Change **Both years** to **Two trucks**. The counts become 204 from
  empty and 250 with continuity. The annual shortfall stays at 300.636 m³.

The plot tracks **tank plus sump** at each day's close. The opening total
also includes snow and the two response stores. Select a date on the plot
or use the slider and arrow keys. An asterisk beside a pickup identifies a
request first seen before January 1. Open **Monthly shortfalls and annual
balances** to reconcile the group. A pickup-day difference concerns
the sequence of point IDs, pickup minutes and volumes in booking order.
It ignores renumbering trucks. A shortfall-day difference requires a
changed rounded volume at one or more points. Months, points and the
year are rounded separately.

**No treatment Dec 31 – Jan 3** tests the same four specified dates in every
group. The continuous calculation loses one day of local treatment in 2024
and three in 2025. Its 2025 comparison from empty loses exactly those three
January days. Trucks and the yard remain available. This comparison holds
the timing fixed across locations, independent of which storm was wettest.
The panel uses no measured starting stock or evidence of an actual outage.
The one-year controls still refuse to run beyond December 31.

## Find comparable groups

**Find a group** searches every HH point, including those that cannot anchor
a run. An excluded result names the reason and links to its storm record.
**Source points, gauge choices and terrain** shows the inputs for each member.
The source point is an identifier in a reporting program. Multiple IDs can
describe one place.

The [projection](../tools/decision_checks/dispatch.py) starts from 1,335 HH
records in the [storm study](storm-operations.md). It checks the coordinates
and grid identifiers against [US terrain](national-terrain.md).

1. Require all 4,225 terrain samples and a complete nearby precipitation
   series in both 2024 and 2025. All 1,335 have the terrain samples.
   Missing rain excludes 279, leaving 1,056.
2. Measure spherical distance between reported coordinates, rounded to whole
   metres. Of 2,663 pairs within 60 km, 44 are less than 3 km apart. Exclude
   close pairs and any that share a direct ECHO link. No additional pair here
   shares such a link. This screen cannot resolve facility identity.
3. For each anchor, order eligible neighbors by distance, then HH identifier.
   Try the first neighbor with each later one before advancing to the next
   pair. Keep the first pair whose members are also at least 3 km apart and
   share no direct ECHO link. **Only the distance to the anchor is capped at
   60 km**. The neighbors need not be within 60 km of each other.
4. Another 285 points cannot anchor a triple. Some can still be neighbors.
   The remaining **771 anchors form 549 distinct unordered triples from 807
   participating records**. Changing the anchor changes the yard position
   and can change the outcome for the same three points.

The [weather rules](storm-operations.md) retain up to two nearest complete
precipitation series per point and year within 25 km. A trace contributes zero
depth. The optional temperature station must have both daily extrema throughout
the selected year. It can differ from the rain gauge. No missing observation is
filled or spliced. There are 3,785 point-year rain links, 1,627 temperature links
and 2,166 distinct stations in the projection.

| Eligible across all three points | 2024 | 2025 |
|---|---:|---:|
| First precipitation choice | 771 | 771 |
| At least one first-choice rain gauge used twice or more within a group | 329 | 347 |
| Second complete rain gauge at each point | 538 | 525 |
| Temperature at each point | 472 | 457 |
| A retained rain gauge usable in both years at each point | 528 | 528 |

**Same station both years** chooses a station separately for each point.
Among the stations retained in both years, minimize the larger distance,
then the sum of both distances, then station ID. A group may use up to three
such stations. Temperature selection remains year-specific. An unsupported
choice keeps the previous run visible with a warning. A nationwide comparison
counts the group as excluded, checking rain first and then temperature.
No fallback to a more convenient source is allowed.

## Compare nationwide

Select **Reset**, **2025**, **One more truck**, then **Compare nationwide →
Run all groups**. Changing a setting invalidates the comparison. Stopping
a calculation clears it. Filter by state, result or overlap, then open a
group to look at its tickets under the same settings. **Lower total, one
worse** finds examples where an apparent group improvement leaves more
unmet storage at one or more points.

The table uses one tanker, one bay, six daily loads and the fullest-first
rule as the base. Only the indicated condition changes. All three points
lose treatment for four days starting at each group's wettest eligible
window. Both years use liquid precipitation. The 2024 base leaves a shortfall
in 568 groups. The 2025 base leaves one in 563. Calls compete in at least one
decision hour in 767 and 771 groups respectively.

| Change from base | 2024 less / tied / more | 2025 less / tied / more | 2025 cleared / introduced | 2025 lower total but a point worse |
|---|---:|---:|---:|---:|
| Second truck | 493 / 254 / 24 | 456 / 288 / 27 | 20 / 0 | 15 |
| Second bay | 0 / 771 / 0 | 0 / 771 / 0 | 0 / 0 | 0 |
| Seventh daily load | 0 / 771 / 0 | 0 / 771 / 0 | 0 / 0 | 0 |
| Oldest call first | 117 / 222 / 432 | 82 / 274 / 415 | 0 / 18 | 76 |
| Shortest drive first | 170 / 161 / 440 | 112 / 208 / 451 | 0 / 51 | 112 |
| Separate yard per point | 497 / 274 / 0 | 433 / 337 / 1 | 27 / 0 | 0 |
| No haulage | 0 / 42 / 729 | 0 / 66 / 705 | 0 / 150 | 0 |
| No interruption | 523 / 248 / 0 | 490 / 281 / 0 | 60 / 0 | 0 |

Each three-way count sums to 771. Less and more refer to annual group
shortfall rounded to the nearest litre before comparison. The last two
columns count subsets. Cleared means positive to zero, introduced means
zero to positive. Point totals are rounded individually, so their displayed
changes may differ from the total by a litre. A tie in volume can hide
changes in trips, delay causes, tracer, stocks or which point carries the
shortfall. For example, with one truck in Moreno Valley, raising the daily
limit to seven moves the 23 annual quota delays to other causes. It adds
no service.

Separate yards assign three complete copies of the resources and retain the
same travel legs. This changes total resources as well as sharing. In 2025
one group, `hh:1007841`, goes from
1,448.871 to 1,456.056 m³ under that greedy replay. A feasible schedule can
still be copied into those larger resources.

### How much does overlap matter?

The 27 second-truck reversals in 2025 include 23 distinct triples. Filtering
to one anchor per triple **before** looking at outcomes gives 17 reversals.
The first count includes a triple if any of its modeled anchor positions
reverses the result. The second fixes one anchor in advance. Neither count
tests all possible yard locations.

| Selection for the second-truck comparison | 2024 less / tied / more | 2025 less / tied / more | 2025 groups |
|---|---:|---:|---:|
| All eligible anchors | 493 / 254 / 24 | 456 / 288 / 27 | 771 |
| First anchor per unordered triple | 357 / 175 / 17 | 335 / 197 / 17 | 549 |
| No reuse of HH points between groups | 128 / 59 / 6 | 118 / 70 / 5 | 193 |
| No reuse of HH points or rain gauges between groups | 123 / 52 / 6 | 107 / 70 / 5 | 182 |

Scan anchors in ascending identifier order, skipping a group if it reuses a
restricted item already accepted. Each restriction starts its own pass.
Apply state and outcome filters afterwards. Gauge restrictions use the
chosen precipitation stations in the displayed year. The strictest 2024
selection has 181 groups. The choice is deterministic, and a different order
could give a different sample. Weather can remain correlated across nearby
stations. Neither the 771 groups nor the smaller selections support an
estimate of total US demand or a claim of statistical independence.

### Would last year's rule work?

For each anchor, choose the priority with the lowest 2024 shortfall in rounded
litres. Resolve ties in the order fullest first, oldest call, shortest drive.
Carry that priority into 2025 and compare it with always sending the fullest
first. The 2025 result never enters the choice. The group screen itself needs
both years, and the automatic storm date uses the entire year being evaluated.
This is a retrospective transfer test. It cannot establish prospective performance.

| Group screen and rain choice | Groups | 2024 selected fullest / oldest / shortest | 2025 less / tied / more | 2025 shortfalls, fixed / carried |
|---|---:|---:|---:|---:|
| All, nearest by year | 771 | 529 / 78 / 164 | 56 / 580 / 135 | 563 / 574 |
| Same eligible subset, nearest by year | 528 | 373 / 52 / 103 | 37 / 406 / 85 | 382 / 390 |
| Same eligible subset, fixed station at each point | 528 | 370 / 51 / 107 | 35 / 403 / 90 | 380 / 382 |

In the full comparison, at least one nearest gauge changes in 565 groups.
There are ties for first in 231 groups in 2024 and 285 in 2025. The chosen
priority misses the lowest 2025 shortfall in 222 groups, including 11 where
one of the other rules leaves no shortfall. Restricting to the same 528
anchors isolates the station rule from changes in the group list. Fixing the
station changes a gauge in 207 groups in 2024 and 227 in 2025, moves the
automatic start in 66 and 72, and changes 43 earlier priority choices.
It therefore changes more than rainfall depth alone.

### What binds at the yard?

**Busy yard** uses three trucks, one bay, eight slots and a 75-minute
unload. **Hold slots** starts with two trucks, one bay, six slots and a
30-minute unload. All other settings return to their defaults. For the
second comparison, protecting slots means holding one third, rounded down,
until the first hourly decision at or after two thirds of the shift.

| Base and change | 2024 less / tied / more | 2025 less / tied / more | 2025 cleared / introduced | 2025 lower total but a point worse |
|---|---:|---:|---:|---:|
| Busy yard, second bay | 371 / 379 / 21 | 302 / 444 / 25 | 4 / 1 | 24 |
| Busy yard, ninth load | 0 / 771 / 0 | 0 / 771 / 0 | 0 / 0 | 0 |
| Busy yard, both | 427 / 339 / 5 | 354 / 406 / 11 | 9 / 0 | 19 |
| Two trucks, protect late slots | 120 / 508 / 143 | 91 / 558 / 122 | 0 / 2 | 73 |
| Two trucks, seventh load | 442 / 326 / 3 | 367 / 398 / 6 | 1 / 0 | 5 |
| Two trucks, seventh load and protection | 426 / 339 / 6 | 352 / 411 / 8 | 1 / 0 | 10 |

The busy yard base leaves shortfalls in 550 and 546 groups. The two-truck
base leaves them in 552 and 543. In 2025 protection yields 152 groups with
point changes of opposite signs. Of these, 73 have a lower total, 34 tie,
and 45 have a higher total. The strictest no-reuse selection gives
21 lower, 128 tied and 33 higher totals for protection.

**How many trips could possibly fit?** gives an optimistic ceiling.
Grant every trip the fastest leg, each truck zero queue and every bay
continuous work after the earliest possible gate arrival. The first possible
arrival is 07:06, leaving 654 minutes to close. One busy bay can unload
at most ⌊654 / 75⌋ = 8 trips. A ninth slot alone cannot help. With a
30-minute unload the earliest completion is 07:36. That truck next books
at 08:00 and can return at most six times. An extra bay cannot help it.
The upper bound is the least of the truck, bay and quota limits. Demand,
distance, one outstanding pickup per point, interruption and the way
reservations interact can make the bound unreachable.

**What would it take to keep the same bookings?** answers the converse for
a fixed schedule. Trucks are busy from booking to completed unload. Bays
are busy only during unloading. If the maximum simultaneous number of
intervals is three, two units cannot execute that book. Assigning intervals
in start order to any free unit attains the bound. End times are free for
reuse. A lost truck adds to the required fleet on affected days with jobs.
For a protected book the smallest quota must cover all accepted loads and
still admit its early bookings before the late slots open. The bounds allow
renumbering identical resources. They do not solve for optimal routes,
work shifts, dispatch times or investment.

### What does an empty January hide?

For **528** groups the same complete precipitation gauge can serve each
point in both years. Use the [New Year panel](#carry-water-across-new-year)
to compare 2025 from empty with the same 365 days after running all of
2024. Keep each fleet size fixed across both years. Use all liquid
precipitation and either normal service or the December 31 to January 3
interruption. The wettest window plays no part in this comparison.

The first two counts in each row compare the continuous run with the empty
start. All four columns count groups. A different pickup day means that
the list of pickups differs on at least one day, even if the trip count
for the year is the same.

| Service in both years | Unmet m³, less / tied / more | Trips, fewer / tied / more | Tied unmet volume but different trip count | At least one different pickup day |
|---|---:|---:|---:|---:|
| Normal, one truck | 6 / 517 / 5 | 69 / 342 / 117 | 181 | 205 |
| Normal, two trucks | 3 / 520 / 5 | 70 / 347 / 111 | 179 | 203 |
| Interrupted, one truck | 6 / 515 / 7 | 59 / 202 / 267 | 314 | 332 |
| Interrupted, two trucks | 3 / 519 / 6 | 62 / 203 / 263 | 317 | 331 |

With one truck and normal service, 18 groups pick up a request from the
previous year. In 18 groups at least one pickup day differs in July or
later. These counts answer different questions. For **Victorville, CA**
(`hh:1007607`), 157 pickup days differ, the last on December 30.
Neither calculation leaves unmet storage. A change in January can still
affect which day a truck is needed at the end of the year.

The 528 groups have 369 distinct triples. With no reuse of HH IDs or gauges
between groups, 134 remain. In that selection, one truck and normal service
give 2 lower annual shortfalls, 131 ties and 1 higher. The group counts are
sensitive to membership. Summing them as independent operations would count
some points and some rain more than once.

**Does continuity change the comparison between one and two trucks?**
Under normal service 85 groups improve, 442 tie and 1 worsens with a second
truck, under both starting conditions. During the specified interruption
the empty start gives the same counts. With continuity one tie becomes an
improvement. Look up **Ennis, TX** (`hh:1002468`) with **Find a group**.

* With empty tanks and response stores both fleets leave 420.069 m³ unmet
  for 2025. Neither visits a point on January 1.
* After operating through 2024 with one truck, C opens January 1 with a
  full 450 m³ tank and 144.966 m³ in its 150 m³ sump. There is no rain
  that day. An additional 49.473 m³ enters the sump. Pickups at 08:00,
  12:00 and 16:00 take 60 m³ in total. Unavailable space earlier in the
  day still leaves 14.921 m³ unmet. Annual shortfall rises to 434.990 m³.
* With two trucks throughout, C opens with 46.402 m³ in the sump. The third
  pickup there is at 14:00. All 60 m³ are hauled and the January 1 shortfall
  disappears. The annual figure is 420.069 m³. Both the opening state and
  service differ, so this does not isolate the effect of dispatching one
  more truck that morning.

**Does the choice of rain or snow matter?** Require a common complete
temperature station for each point as well. The remaining 139 groups
have 92 distinct triples. A separate pass excluding repeated HH IDs and
all station IDs between groups leaves 40. In the 139, one truck and normal
service give 139 ties on annual shortfall under the liquid assumption.
With snow and melt there are 138 ties and a one-litre increase in
Jacksonville (`hh:1006191`). Six groups carry snow over New Year. In
**Lake Orion, MI** (`hh:1003259`), A alone holds about 352 m³ of water
as snow. Comparing the two **continuous** runs on these same 139 groups
instead, adding snow and melt gives 4 lower annual shortfalls, 127 ties
and 8 higher. Changing the weather model and changing when it starts
test different assumptions.

### How can more starting water reduce the shortfall?

**Suisun City, CA** (`hh:1007345`) starts with empty tanks and sumps
under either calendar. The continuous run carries 83.026 m³ in the fast
and slow stores. At A on January 1 the empty start supplies only 4 m³
of assumed moisture at 350 mg/L. It exceeds the model's 175 mg/L limit.
Local treatment takes none. With continuity, slow drainage at 20 mg/L
dilutes the mixture. The total inflow of 16.981 m³ can all be treated.
By February 6 the cumulative treatment at A is 446.690 m³ with continuity
versus 378.126 m³ from empty. Inspect that day's difference at A and B.

Over the year the continuous run treats 163.647 m³ more, makes two fewer
trips and reduces unmet volume from 191.443 to 150.822 m³. These rounded
annual totals differ by 40.621 m³. With the same rules in **Queen Creek,
AZ** (`hh:1003467`), the sign reverses. On October 13, C gets two pickups
from empty and one with continuity. On October 14, C's shortfall rises
from 58.809 to 76.382 m³, even though both cases give C pickups at 08:00
and noon that day.

**Exploratory check.** After seeing the results, select all eleven annual
non-ties in the first row of the [table](#what-does-an-empty-january-hide).
Repeat each pair with four treatment settings. Check that the control
reproduces the original calendars. Seven differences exceed 1 m³. The
other four differ by less than one litre before rounding the two annual
amounts. The table gives changes in rounded litres, continuous minus empty.

| Concentration limit, mg/L | Daily load limit, kg per point | Suisun City | Queen Creek | American Canyon (`hh:1004465`) | Absolute differences above 1 m³ among the eleven |
|---:|---:|---:|---:|---:|---:|
| 175 | 8 | −40,621 | +17,577 | −2,637 | 7 |
| 175 | 100 | −35,610 | +785 | +202 | 2 |
| 1,000 | 8 | 0 | 0 | 0 | 0 |
| 1,000 | 100 | 0 | 0 | 0 | 0 |

At 1,000 mg/L the concentration limit exceeds both modeled source
concentrations. All seven large differences disappear to the litre.
In Suisun City both annual shortfalls fall to zero. A tie elsewhere can
still mean two large shortfalls. These eleven groups were selected by
outcome. This diagnostic identifies dependence on an assumed treatment
rule. It cannot estimate treatment performance or justify changing an
operating limit.

## What runs each hour

The [single-cell solver](../tools/decision_checks/storm_case.py) and its
[browser implementation](../tools/decision_checks/storm_model.js) pause at a
common decision clock. The [Python scheduler](../tools/decision_checks/dispatch_fleet.py)
and [browser scheduler](../tools/decision_checks/dispatch_model.js) coordinate
three independent water balances. They share vehicles and receiving limits.
They do not transfer water between cells.

### Water, treatment and inventory

* Start each one-year comparison empty. The two-calendar study starts
  empty once and carries the full state over midnight. Each day has 24 one-hour
  forcing intervals. The decision clock has no time zones or daylight-saving
  changes. Station observation days may differ. The simulation cannot recover
  the timing of a cloudburst from daily totals. The [hourly comparison](hourly-precipitation.md)
  uses a separate source and one local standard clock per group. It keeps
  the same service rules and water balance.
* Use the 9 × 9 samples centered in a 65 × 65 USGS window on a 25 m grid.
  Trace the steepest downhill neighbor with diagonal distances accounted for.
  A cell with no strictly downhill neighbor stops. Edges stop too. Upslope
  area counts external samples whose path enters the square. Terrain outside
  the 1.6 km window, pipes, culverts, subsurface paths and active-cell boundaries
  are unknown. [Storm operations](storm-operations.md) lets you move the
  footprint to study that sensitivity.
* By default all precipitation is liquid. **Use snow and melt** takes the
  daily midpoint of measured low and high temperatures, in °C. The snow
  fraction is `(2 − T) / 3` clipped to [0, 1]. Add that snow first. Melt
  up to 3 mm per positive degree per day, limited to the snow present.
  Carry the remaining snow through the year.
* Convert liquid depth to volume over the square and the upslope area.
  Of the latter, 25% is runoff and 75% of that runoff is diverted by
  default. The retained fraction is 6.25% of upslope precipitation.
  The rest is excluded. A mixed surface sends 16.9% of the combined
  retained volume to the slow store, from a weighted 50% active, 30% covered,
  20% capped mix. Those three surfaces use 30%, 5% and 2% respectively.
  The remainder goes to the fast store.
* For each store, `next = a × previous + b × hourly input`. Outflow is
  previous plus input minus next. Reuse the coefficient pairs and external
  solver comparison from [the storm study](storm-operations.md). Fast outflow
  becomes surface water. Slow outflow plus assumed moisture enters the sump.
  There is no recirculation or optional drainage layer in this view.
* Mix the sump, then pump up to the hourly rate and the tank space already
  available. Count uncontained sump excess immediately. Mix the tank. Apply
  local treatment to the available stock, subject to hourly volume,
  concentration and remaining daily tracer allowance. A pickup later in the
  hour cannot undo overflow already counted. The illustrative conservative
  tracer enters at 20 mg/L in infiltrating water and 350 mg/L in moisture.
  Concentration is carried with stored, pumped, treated, lost and hauled water.
  These thresholds are model controls with no pollutant or permit determination.
* At day end each cell checks cumulative water in against excluded water,
  surface flow, local treatment, pickups, unmet volume and remaining stocks.
  Stocks include snow, both response stores, sump and tank. The tracer check
  includes residual slow-store, sump and tank mass. The [book checker](../tools/decision_checks/dispatch_book.py)
  joins tickets back to daily volume, annual mass, individual cells and
  portfolio totals. A booked empty run still consumes resources.

### Calls, travel and receiving

The default shift is 06:00 to 18:00 with decisions at the top of the hour,
06:00 through 17:00. Each day has fresh receiving slots. A pending call's
age can carry into the next shift if the point still qualifies at the next
decision. It is the time since the first observed qualifying decision. The threshold may have been crossed between decisions.

1. Process the hour's water and treatment at each point. Complete any
   scheduled pickup using the smaller of 20 m³ and the tank stock now
   available. A pending trip prevents another booking for that point until
   pickup. After pickup it can call again on the same clock.
2. Require a positive tank and at least 60% of tank capacity by default.
   **Fullest first** ranks combined tank and sump volumes in descending
   rounded litres, then earlier call time and HH identifier. **Oldest call**
   ranks earliest request, then fullest and identifier. **Shortest drive**
   ranks travel minutes, then fullest, oldest and identifier. The rule
   can see current stocks and prior reservations. It has no weather forecast.
3. The assumed leg is a 5 km spur plus 130% of the rounded radial distance
   from the anchor, rounded up to the next metre. The spur applies even at A.
   Round travel up to a whole minute at 50 km/h. Use the same leg on return.
   A loading operation takes 30 minutes, with pickup at the first whole hour
   allowing both outbound travel and loading. Delay departure to line up
   that pickup. Reserve a truck immediately from booking through completed
   unloading. Minutes on trips exclude the reservation before departure.
4. Choose the earliest continuous unloading gap after gate arrival, including
   gaps before earlier reservations. Break bay ties by lower ID and use the
   lowest-numbered free truck. Finish by closing time. A bay can turn over
   the moment a prior unload finishes. There are no overnight jobs. The daily
   quota counts accepted bookings, including partial and empty trips.
5. Record one first binding reason per unserved point per decision. Check
   yard or fleet offline, insufficient time even without queueing, quota
   reached, protected slots, no bay by close, then all trucks busy. These
   are ordered explanations. Removing the first limit can expose another.
   Delay counts are point-hours, and conflicts count clock hours with
   multiple requests. They are distinct from a truck's minutes waiting
   between gate arrival and the start of unloading.
6. The automatic outage starts at the earliest eligible maximum of three
   consecutive daily precipitation totals, summed across all three points in
   tenths of a millimetre. A shared station contributes once per point.
   The three-day window and the entire selected outage must fit in the year.
   An explicit start uses a zero-based day index. Day 59 is February 29 in
   2024 and March 1 in 2025. Automatic timing uses the recorded precipitation
   even when the thermal option delays liquid inflow. The local outage
   affects all three cells. A truck loss removes one truck per yard. A
   yard closure blocks every booking in that yard. The two outages may coincide.

### Settings reference

Use integer JSON numbers, a Boolean for `thermal`, and the exact option
strings below. **Weather & limits** edits a draft. Choose **Run these settings**
to apply it. The quick controls apply directly.

| Name | Default | Accepted values |
|---|---|---|
| `policy` | `pressure` | `pressure`, `oldest`, `nearest` |
| `gauge` | `nearest` | `nearest`, `second`, `common` |
| `thermal` | `false` | `true` or `false` |
| `cover` | `mixed` | `active`, `covered`, `capped`, `mixed` |
| `divert` | 75 | 0–100% |
| `moisture` | 4 | 0–40 m³/day |
| `pump` | 180 | 0–1,200 m³/day |
| `sump` | 150 | 0–2,000 m³ |
| `tank` | 450 | 0–5,000 m³ |
| `outlet` | 80 | 0–600 m³/day |
| `concentration` | 175 | 0–1,000 mg/L |
| `load` | 8 | 0–100 kg tracer per day per point |
| `trigger` | 60 | 0–100% of tank capacity |
| `outage` | `outlet` | `none`, `outlet`, `pump` |
| `interruption` | `none` | `none`, `truck`, `yard` |
| `days` | 4 | 0–30 calendar days |
| `start` | −1 | −1 for automatic, otherwise a valid day index that leaves room |
| `fleet` | 1 | 1–4 trucks |
| `bays` | 1 | 1–3 receiving bays |
| `loads` | 6 | 1–16 bookings per day for the yard |
| `booking` | `open` | `open` or `reserve` |
| `unload` | 30 | 15–90 minutes |
| `shift` | 12 | 8–14 hours from 06:00 |
| `speed` | 50 | 25–80 km/h |
| `detour` | 130 | 100–200% of radial distance before adding the spur |

The service figure uses an assumed USD 350 per trip and USD 14 per m³ treated
locally. It omits ownership, staffing, fuel, waiting, handling after receipt,
unmet-volume costs and any measured tariff. A lower figure may reflect
missed service. The yard accounts for unloading time. The fate of the received water is unknown. No costs are posted to a ledger.

## Reproduce the study

Use Bash from the repository root. These examples expect a prepared private
[installation](us-waste-twin.md#stage-test-and-install) with the source
studies retained. A fresh source checkout has no public-data payloads.
Use the receipt saved at publication. By default the checks below use the
separate local installation receipt. For pre-installation testing set
`candidate` to the staging root and `promotion` to its candidate receipt.
Use a fresh shell when switching back to the installed copy.

```bash
set -euo pipefail
umask 077
publisher=tools/decision_checks/atlas_release.py
tool=tools/decision_checks
e2e=tests/e2e/bd-140
py=(python3 -I -B)
if [[ -n ${candidate:-} ]]; then
  root=$candidate
  : "${promotion:?Set promotion to the candidate receipt}"
  role=CANDIDATE
else
  root=data/atlas
  role=CURRENT
  promotion=${promotion:-data/atlas/installed.receipt}
  "${py[@]}" "$publisher" bookmark --receipt "$promotion"
fi
release=$(jq -er .release "$promotion")
edition=$("${py[@]}" "$publisher" verify --root "$root" --expect "$release")
jq -e --arg role "$role" 'select(.edition == $role) | .views.dispatch' <<<"$edition"
atlas_dir="$root/releases/$release"
study=$(jq -er .views.dispatch.pin <<<"$edition")
model=$(jq -er .views.dispatch.model <<<"$edition")
cut=$(jq -er .views.dispatch.known_from <<<"$edition")
storm=$(jq -er .views.storm.pin <<<"$edition")
inputs=(--study "$atlas_dir/dispatch.json" --pin "$study" --as-of "$cut")
parents=(--storm "$atlas_dir/storm.json" --storm-pin "$storm" --relief "$atlas_dir/relief.json")
run=(--id hh:1000046 --year 2025 --expect-model "$model")
work=$(mktemp -d data/dispatch.XXXXXXXX)
"${py[@]}" "$tool/dispatch.py" audit "${inputs[@]}" "${parents[@]}"
"${py[@]}" "$tool/dispatch.py" inspect "${inputs[@]}" --id hh:1000046
"${py[@]}" "$tool/dispatch.py" run "${inputs[@]}" "${run[@]}" --trace --compare |
  tee "$work/base.json" | jq '{book, model, wettest, annual:.operation.deficit,
    tickets:[.operation.tickets[] | select(.day == 46)]}'
"${py[@]}" "$tool/dispatch.py" run "${inputs[@]}" "${run[@]}" \
  --settings '{"fleet":2}' --trace --compare |
  tee "$work/two.json" | jq '[.operation.sites[] | [.rows[46].deficit,.rows[47].deficit,.deficit]]'
"${py[@]}" "$tool/dispatch.py" run "${inputs[@]}" "${run[@]}" \
  --settings '{"fleet":2,"booking":"reserve"}' --trace --compare |
  tee "$work/protected.json" | jq '[.operation.deficit,.operation.trips,.operation.duty_min]'
```

`dispatch.py build` takes the same parent arguments, `--as-of` and a new
`--out`. The publisher performs that projection directly. The study digest
binds its data. The model digest binds the hourly and scheduling implementations
in both languages, control ranges and assumptions. Each shift link stores
both digests, HH anchor, year, nondefault settings, comparison and selected day.
A changed link cannot silently fall back to a different model or location.
A saved date links one shift, without persisting the larger comparison tables.
The timing command in **Reproduce this comparison** also checks the calendar
implementation. Keep links and all generated files local.

Use `--require-feasible` to turn a modeled shortfall above 10⁻⁹ m³ into
`FWASTE-REF-818` with exit 6. This uses the unrounded stock calculation.
The descriptive tables use rounded litres. Missing support or an early cutoff
returns `FWASTE-REF-253` with exit 5. A different input or expected model
returns `FWASTE-REF-530` with exit 8. Invalid settings, duplicate keys and
dates crossing the year boundary return `FWASTE-REF-531` with exit 8.
Recirculation returns `FWASTE-REF-804` with exit 3. A refusal gives a next
action and leaves no successful timing report.

### Repeat the comparisons

The [annual runner](../tools/decision_checks/dispatch_years.py) computes
771 × 2 × 9 service cases, 528 × 2 × 3 fixed-gauge cases and 771 × 2 × 4
cases in each of the yard and reserve experiments. The **29,382** count
includes repeated controls. For instance the two-truck service result is
the open-bookings base in the reserve experiment. The [review](../tools/decision_checks/dispatch_review.py)
checks that those rows match, recomputes support and dates, compares the
same gauges across experiments and reports point changes and overlap
sensitivity. In its output `change_litres` uses sorted nearest ranks, including
the minimum and maximum. Use `--id` on the annual runner for a single-group
exploration. The full review rejects partial cohorts.

The separate [calendar sweep](../tools/decision_checks/dispatch_timing.py)
replays every within-year start for a single specified change. It does not
apply the weather maximum as an eligibility screen. The first day wins
ties for extremes. Each `--out` requires a new file. Use the printed digests
as the expectations for subsequent checks.

```bash
annual=()
for scope in service common yard reserve; do
  "${py[@]}" "$tool/dispatch_years.py" "${inputs[@]}" --scope "$scope" \
    --out "$work/$scope.json" | tee "$work/$scope.receipt"
  annual+=("--$scope" "$work/$scope.json" "--$scope-pin" "$(jq -er .sha256 "$work/$scope.receipt")")
done
"${py[@]}" "$tool/dispatch_review.py" "${inputs[@]}" "${annual[@]}" |
  tee "$work/comparisons.json" | jq '{paired, second_truck:.results.service["2025"].overlap}'
calendars=()
for y in 2024 2025; do
  "${py[@]}" "$tool/dispatch_timing.py" "${inputs[@]}" --expect-model "$model" \
    --id hh:1000046 --year "$y" --versus extra_truck --out "$work/dates-$y.json" |
    tee "$work/dates-$y.receipt"
  calendars+=("--year$y" "$work/dates-$y.json" "--year$y-pin" "$(jq -er .sha256 "$work/dates-$y.receipt")")
done
jq '[.results[] | select(.change_l != 0) | [.start,.change_l]]' "$work/dates-2025.json"
```

### Reproduce the two calendars

Use the same variables. The [continuous replay](../tools/decision_checks/dispatch_continuity.py)
runs each eligible group with a fixed station at each point. It repeats
the comparison with snow and melt only where every point also has the
same complete temperature station in both years. Use `--id hh:1000046`
and optionally `--mode liquid` or `--mode snow` for a single group. The
[population review](../tools/decision_checks/dispatch_continuity_review.py)
requires the full unfiltered result and checks the calendar counts, balances,
station selections, ranges and rounding. The on-screen command pins the
method as well as the model.

```bash
"${py[@]}" "$tool/dispatch_continuity.py" "${inputs[@]}" --expect-model "$model" \
  --out "$work/continuous.json" | tee "$work/continuous.receipt"
joined=(--calendars "$work/continuous.json" --calendars-pin "$(jq -er .sha256 "$work/continuous.receipt")")
"${py[@]}" "$tool/dispatch_continuity_review.py" "${inputs[@]}" "${joined[@]}" |
  tee "$work/continuous-review.json" | jq '.results.rain.all.liquid.normal'
jq '.results["hh:1000046"].liquid.normal.one' "$work/continuous.json"
"${py[@]}" "$tool/dispatch_continuity_review.py" "${inputs[@]}" "${joined[@]}" --treatment |
  tee "$work/treatment.json" | jq '.results.cases["hh:1007345"]'
```

### Verify the browser

Use the same variables and the full cohorts above. Chrome must be available
to Playwright. All study calculations and navigation work offline. The
[switch test](../tests/e2e/bd-140/dispatch_switch.py) points only its own
scratch link at a test landing page and an unreadable marker. Neither target
is a release. The test leaves the installation alone.

```bash
browser=(uv run --no-project --python 3.11 --with playwright python -I -B)
target=(--root "$root" --expect "$release")
export FWASTE_E2E_RUN_ID="dispatch-$(uuidgen)"
dispatch_step() {
  local name=$1
  shift
  "${py[@]}" tests/e2e/harness.py step --gate GATE-LEACH-02 --bead BD-086b \
    --step "$name" --timeout 10800 -- "$@" | tee -a "$work/steps.jsonl"
}
dispatch_step source-reconstruction "${py[@]}" "$e2e/dispatch_sources.py" \
  "${inputs[@]}" --storm "$atlas_dir/storm.json" --relief "$atlas_dir/relief.json"
dispatch_step stock-and-minute-check "${py[@]}" "$e2e/dispatch_witness.py" "${inputs[@]}" --stride 1
dispatch_step year-end-storage "${py[@]}" "$e2e/dispatch_storage.py" "${inputs[@]}" "${joined[@]}"
dispatch_step browser "${browser[@]}" "$e2e/dispatch_browser.py" "${target[@]}"
dispatch_step comparisons "${browser[@]}" "$e2e/dispatch_compare.py" "${target[@]}" "${annual[@]}"
dispatch_step calendar "${browser[@]}" "$e2e/dispatch_calendar.py" "${target[@]}" "${calendars[@]}"
dispatch_step new-year "${browser[@]}" "$e2e/dispatch_newyear.py" "${target[@]}" "${joined[@]}"
dispatch_step selection "${browser[@]}" "$e2e/dispatch_switch.py" "${target[@]}" --scratch "$work"
```

* The [source reconstruction](../tests/e2e/bd-140/dispatch_sources.py)
  rebuilds the terrain catchments by reverse traversal and checks the
  proximity choices against the preserved parents. The projection audit
  checks exact agreement with the production transformation.
* The [minute check](../tests/e2e/bd-140/dispatch_witness.py) uses a
  separate scalar stock calculation with the selected weather and response
  coefficients. It imposes recorded pickups, checks their actual volumes
  and tracer and searches every permissible unloading minute in order.
  It tests each booking and delay in ten settings per anchor and year.
  The default stride of 29 samples 27 anchors in this release. Stride 1
  covers all 771. The [fixed book check](../tools/decision_checks/dispatch_book.py)
  also rejects overlapping assignments, impossible turns and broken balances.
* The [year-end storage check](../tests/e2e/bd-140/dispatch_storage.py)
  reads the retained station observations, totals daily snow and melt,
  and computes each response store from the last day backwards. For an
  hourly coefficient pair `a, b`, one day multiplies the previous stock by
  `a^24` and adds `b × (1 − a^24) / (24 × (1 − a))` times the whole day's
  input. This check can recover the end stock without calling the hourly
  scheduler. It checks the totals sent to collection and the water and
  tracer left after treatment, hauling and unmet storage.
* The [browser tests](../tests/e2e/bd-140/dispatch_browser.py) exercise
  saved shifts, unavailable choices, busy and idle days, coverage filters,
  keyboard navigation, cancellations and responsive layouts.
  [Annual](../tests/e2e/bd-140/dispatch_compare.py),
  [calendar](../tests/e2e/bd-140/dispatch_calendar.py) and
  [continuous](../tests/e2e/bd-140/dispatch_newyear.py) comparisons use
  exact identifiers, ordering, calls, counts and dates. They compare
  continuous outputs before display rounding with absolute tolerance
  10⁻⁸ or relative tolerance 10⁻¹¹. Browser agreement tests implementation
  consistency. These checks share source data and design assumptions.

## What a real operation would have to supply

| Uncertainty | Evidence to request | What would challenge the model |
|---|---|---|
| Identity and water routing | Dated active boundaries, grades, cover changes, diversion and collection drawings | The reported coordinate is outside the active area, or drainage crosses the modeled boundary |
| Incoming water | Local precipitation times, snow records, moisture and measured collection flow | Observed inflow, peak lag or event timing disagrees over held-out storms |
| Available storage | Calibrated level-to-volume curves, minimum operating stock, pump states and timestamps at year start | A measured initial stock or pump outage changes the binding hour |
| Shared service | Call, reservation, arrival, loaded volume, returned volume, queue and completion times with common identifiers | The same truck is unavailable after the assumed return, a slow loading cycle changes the order, or drivers cannot cover the shift |
| Receiving and treatment | Receiver-specific acceptance evidence, schedules, actual throughput, assays and mass records | The yard refuses a load the simulation accepts, or a constraint binds in a different order |
| Decision rule | A rule and cost assumptions fixed before a later season, with outcomes from that season | Lower group shortfall hides harm at a point, or missed trips and standby reverse the ranking |

Reconcile one complete event across the call log, truck tickets, tank levels
and receiver records before fitting anything. Keep a later season out of
the fit. Report per-point and group errors separately, including missed
episodes and false alarms. This local atlas is a research extension of
BD-086b. It supplies no operational authorization, independent gate record,
native company simulation or field calibration.
