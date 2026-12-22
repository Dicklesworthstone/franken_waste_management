# Can the trucks finish the work?

Open **Intake interruptions → Truck shifts** from the
[verified atlas bookmark](us-waste-twin.md#read-a-current-edition).
The [interruption screen](intake-interruptions.md) answers how many
kilograms could be assigned to alternative receivers. This page asks how
many of those kilograms a specific fleet can move before closing.

Start with Badlands and Mid-Valley in California. In this simulated
30-day shutdown, the origin reports imply **153,828,943 kg** of displaced
material. The alternatives take **101,581,989 kg** on paper. The starting
fleet delivers **58,660,732 kg**. The remaining **95,168,211 kg** consists
of two separate problems.

| Where the work stops | kg | What to investigate |
|---|---:|---|
| No assignment in the first place | 52,246,954 | Which other receivers can actually accept the material? |
| Assigned, still waiting after the last shift | 42,921,257 | Where would additional positions, vehicles, time or better bookings help? |
| Of that waiting amount, already ruled out by the resource ceilings | 25,378,323 | Which fixed assumptions must change? |
| Rest of the waiting amount | 17,542,934 | How much could another order recover? The upper bound cannot answer this. |

Only the first two rows add to the total gap. Changing fleet settings
preserves all origin-to-receiver assignments, including exclusions. Go back
to **Change interruption** to reassign material. A changed assignment resets
the fleet. The local address remembers the edition, origins, allocation
settings, withheld receivers, selected site, truck settings, protected
fleet, closure, response and day. The chart focus, filters and long
comparisons are temporary. A saved address from a different selection
refuses with `FWASTE-REF-530`. Reopen the verified bookmark and choose the
case again.

## Follow the first truck

1. Choose **Interruption → Badlands + Mid-Valley**, then **Can the
   trucks finish?** and **Reset**. Keep the starting Monday and day one.
   Gold on the calendar shows assigned kilograms waiting at the close of
   each day. Material continues to arrive on days off.
2. Select **Inspect trips**. The first load is A1 from Badlands to
   San Timoteo. The points are 11,166 m apart. Multiply by 1.30, round
   up to 14,516 m and allow 16 minutes each way at 55 km/h. Times are
   elapsed since opening. Load 22,000 kg from 00:00 to 00:15, arrive at
   00:31, wait 14 minutes, unload from 00:45 to 01:00 and return empty
   at 01:16. The next start can meet that return exactly.
3. Choose **Bays · El Sobrante**. Trucks from both origins compete for
   the same two positions. Select individual blocks, choose a trip from
   the list or use the horizontal arrow keys on the highlighted booking.
   **Widen timeline** enlarges the intervals. **Every booking on this
   day** lists exact minutes, payload, release day, resources and return.
4. Compare the 100 trips on day one with the off day on day seven. Day
   one releases 3,386,063 kg and delivers 2,172,521 kg in 97 full and three
   partial loads. The remaining 1,213,542 kg waits overnight. The day
   totals include 1,396 truck-minutes of gate waiting. Simultaneous
   waiting by two trucks counts twice.

| Origin | Receiver | Scaled one-way m | Drive min | Assigned kg | Delivered kg |
|---|---|---:|---:|---:|---:|
| Badlands | Lamb Canyon | 18,246 | 20 | 11,693,449 | 9,001,344 |
| Badlands | San Timoteo | 14,516 | 16 | 6,898,655 | 5,539,820 |
| Badlands | El Sobrante | 49,480 | 54 | 24,476,454 | 18,062,000 |
| Mid-Valley | Azusa | 61,155 | 67 | 21,103,994 | 9,152,000 |
| Mid-Valley | El Sobrante | 52,588 | 58 | 36,365,869 | 15,862,000 |
| Mid-Valley | California Street | 25,278 | 28 | 1,043,568 | 1,043,568 |

Olinda Alpha has no assignment in this case. Azusa's reporting name
includes **inert LF**. Eligibility for any actual load needs separate
evidence. [Withhold Azusa](intake-interruptions.md#badlands-and-mid-valley)
to remove it for the entire interruption. That changes which work is
assigned. Closing a gate for one simulated day keeps the assignment fixed.

## Assumptions and the booking rule

The reports supply annual quantities, historical balances and coordinates.
The vehicle, clock and service assumptions below are editable. No
measurements of these resources were available to this study.

| Control | Standard | Options |
|---|---|---|
| Trucks dedicated to each origin | 16 | 1, 2, 4, 8, 12, 16, 24, 32, 48, 64 |
| Payload in metric tons | 22 | 12, 18, 22, 26 |
| Loading positions at each origin | 2 | 1, 2, 4 |
| Unloading bays at each gate | 2 | 1, 2, 4, 8 |
| Loading and unloading time, independently | 15 minutes each | 10, 15, 25, 40 |
| Average speed both ways | 55 km/h | 35, 55, 75 |
| Distance as a share of point distance | 130% | 100%, 130%, 160%, 200% |
| Shift length | 10 hours | 8, 10, 12 |
| Working days | Monday through Saturday | Monday through Friday, Monday through Saturday, every day |
| Day one | Monday | Any weekday |
| Booking order | Oldest work | Oldest work, earliest return, longest drive |
| Protected appointments | None | Any smaller fleet in the truck list |
| One-day closure | None | One assigned gate and an operating day |
| Response | Rebook | Rebook or cancel only affected trips |

Assign one truck to one route per trip. A partial truck occupies a full
loading interval and unloading appointment. If a route has an assignment
of M kg over D calendar days, cumulative released kg on day d equal
`floor(M × d / D)`. Release the daily difference before loading. The last
day releases the remainder. Routes keep their own oldest-first inventories.
Trucks and loaders start each workday free. No load remains on a truck
overnight.

At each origin choose the first available truck and loader, with lower
equipment IDs breaking equal availability. Choose the earliest start across
origins. Equal starts favor A on odd calendar days and B on even ones.
A truck reserves a free bay before it leaves. Actual arrival order can
differ from booking order. Unloads start at multiples of the service
interval. Allow only trips that return by closing.

**Oldest work** prefers the route with the earliest still-waiting release.
**Longest drive** prefers the farthest scaled point. Break ties by earliest
return, larger load and smaller receiver ID. **Earliest return** uses those
last three tests directly. A feasible schedule demonstrates one way of
moving its loads under the assumptions. None of the three rules proves
optimality.

## How much has to wait?

An upper bound on what can move gives a lower bound on what must wait.

* **Truck time.** For each route divide assigned kg by payload and
  round up. Each trip needs both service intervals and two drives.
  To bound delivery generously, pool the available minutes across
  vehicles and shifts. Take the fastest trips first, up to the route's
  rounded trip count, grant full payload even on the last trip and
  ignore waiting. Check loading positions separately. Cap the result
  at the origin's assigned kg. The two origins together allow at most
  **81,040,558 kg** in the starting case.
* **Gate time.** The shortest trip to a particular gate has the widest
  possible booking window. At El Sobrante the first unload can start at
  minute 75. The last starts at 525, finishes at 540 and leaves time
  for the return. That gives 31 possible starts per bay on each of 26
  workdays. Two bays at 22,000 kg per start allow **35,464,000 kg**.
  The assignment is **60,842,323 kg**. Even with perfect appointments,
  this gate alone rules out **25,378,323 kg**. Its 2,766 minimum trips
  require at least four bays at 806 possible starts per bay.
* **Release time.** For each midnight, add all previously released
  kg to the maximum kg that could still move in the remaining slots.
  Keep the smallest sum, first per route and then across the shared
  gate. Use the smaller of the shared ceiling and the sum of the
  separate route ceilings. Off days and closures cannot take a load.
  The gate ceilings add up to **76,203,666 kg** across the five receivers.
* **Combined limits.** Give each origin all of its separate route
  ceilings, even at shared gates. For each origin take the smaller of
  that amount and its truck and loader ceiling. Add the origin results.
  The lower of this sum and the shared gate total is the delivery ceiling.
  The calendar lists the minimum equipment and each limiting cutoff
  under **Could another order work?**.

The starting book contains 2,681 trips, 32 partial loads, 233,277.668 km
including returns and 58,232 minutes of gate waiting. Try 32 trucks, four
loaders, four bays and every day open. In that scenario the entire
101,581,989 kg assignment moves. The 52,246,954 kg intake gap remains.

### Space at the origins

**Holding space** measures assigned material after the morning release and
again after the last departure. The example assumes unlimited holding,
so crossing a reference line cannot discard material or change the schedule.
The one-, three- and seven-day references use displaced kg at each origin
multiplied by the reference days and divided by the interruption length,
rounded down. Only a strict excess counts. These are mass comparisons.
Estimating volume would require density data.

In the starting case, Badlands first exceeds a three-day reference on day
15 and stays below its seven-day reference. Mid-Valley exceeds three days
on day 8 and seven days on day 19. Its peak before loading is **33,308,220
kg** on day 30. After that shift its oldest waiting material dates to day
14. If the unassigned material also accumulates there at its own daily
rate, the peak reaches **63,403,600 kg**. Both figures describe the same
morning. The kg-night total sums closing assigned inventories across
nights within the horizon. A backlog at the final close has no assumed
disposal date.

## Close one gate for a day

With the starting fleet, choose **Test every closure date**, **El Sobrante**
and **Compare dates**. The 26 eligible workdays each get a separate run
under three rules. The comparison retains the current vehicle and calendar
settings. All six response and order combinations start without protected
slots. Selecting a result takes those settings back to the day book.
Changing the plan, fleet resources, calendar or gate invalidates this
comparison. A long calculation can be stopped without displaying a partial
answer.

**Cancel only** starts from the schedule with the gate open. It omits
exactly the trips that would have reached that receiver that day, including
any protected trips there. Every other quantity, appointment, vehicle,
loader and bay stays fixed. The oldest release on a later truck can change
as older material waits. **Rebook** knows the closure before scheduling.
In the individual day book, setting a protected fleet with this response
rebuilds the smaller fleet under the same closure first.

| Booking order | Open kg | Dates cancellation moves more | Rebooking moves more | Ties | Rebooked total beats the open run |
|---|---:|---:|---:|---:|---:|
| Oldest work | 58,660,732 | 20 | 5 | 1 | 1 |
| Earliest return | 57,431,672 | 0 | 26 | 0 | 0 |
| Longest drive | 62,868,302 | 6 | 20 | 0 | 2 |

* **Day 4, oldest work.** Cancel 62 trips totaling 1,364,000 kg.
  The survivors deliver 57,296,732 kg across the month. Rebooking
  delivers 56,398,469 kg. Preserving the other appointments moves
  **898,263 kg more**. Click either row to inspect all trips.
* **Day 30, oldest work.** Rebooking without this gate delivers
  59,166,732 kg. That exceeds the original by **506,000 kg**. The
  rebooked trips would all be possible with the gate open. This is
  evidence that the original rule left a better schedule unused.
* **Recovery.** Once every route has the original cumulative delivered
  kg again at the end of a day, all equipment is back and the rest of
  the open schedule repeats. Matching only the total would miss a
  difference between routes. A blank recovery date means route balances
  still differ at the end.

## Can doubling a fleet reduce service?

The **Colorado** and **Texas** buttons restore the standard interruption
and open two examples. The totals below are kilograms across 30 days.

| Sites and fleet | A | B | Both |
|---|---:|---:|---:|
| Front Range and Tower, 16 each | 26,545,168 | 24,696,594 | 51,241,762 |
| 32 each, rebook everything | 34,610,950 | 21,550,594 | 56,161,544 |
| 32 each, keep the original 16 | 32,032,217 | 24,696,594 | 56,728,811 |
| Hinton and McCommas Bluff, 16 each | 28,335,638 | 34,365,117 | 62,700,755 |
| 32 each, rebook everything | 35,373,213 | 39,843,117 | 75,216,330 |
| 32 each, keep the original 16 | 33,963,480 | 38,259,117 | 72,222,597 |

In Colorado, rebooking raises total delivery by 4,919,782 kg while
Tower loses 3,146,000 kg. Inspect Denver Arapahoe's shared bays to see
the competition. Keeping the smaller fleet's appointments preserves
Tower's service and moves 567,267 kg more overall than rebooking. In
Texas, keeping the original slots moves **2,993,733 kg less** than
rebooking. Both sites still get at least their smaller fleet's service.

To protect an existing fleet, first schedule it under the chosen conditions.
Keep its truck IDs, loads, routes, loader intervals and receiving slots.
Only extra trucks may use gaps. For each route and day calculate the
difference between cumulative releases and the smaller fleet's cumulative
loads. The cumulative amount available for extra trips today is the
smallest such difference from today through the last day. Looking only
at today's unclaimed mass could consume material needed for a later
promise. Use the oldest physical material first once bookings are merged.

### All 1,746 cases

Choose **Across 1,746 cases**. The comparison runs locally with standard
settings and no closure or exclusions. The national frame keeps 916
single origins and 830 distinct pairs within 50 km. At 50 km, +25% extra
pace and one year reserved, 232 singles and 94 pairs fit the intake screen
in full. At least one kg can be assigned in 678 and 743 cases respectively.

| Group and trucks per origin | All demand moved | Positive assignment completed | Delay proved by a bound | Delay without that proof |
|---|---:|---:|---:|---:|
| Singles, 16 | 185 | 547 | 68 | 63 |
| Singles, 32 rebooked | 191 | 572 | 64 | 42 |
| Singles, 32 with 16 kept | 191 | 574 | 64 | 40 |
| Pairs, 16 | 49 | 497 | 170 | 76 |
| Pairs, 32 rebooked | 57 | 542 | 165 | 36 |
| Pairs, 32 with 16 kept | 57 | 540 | 165 | 38 |

All demand moved is a subset of positive assignment completed. The last
three columns partition cases with at least one assigned kg. Rebooking
reduces service at one origin in 15 pairs, including 12 pairs where
the total rises. Keeping the appointments moves more than rebooking in
29 pairs, less in 142 and exactly the same total in 659. Choose a filter
and a fleet total to see a specific case. One reporter can enter several
pairs. The cases are experiments and do not give probabilities, regional
totals or feasible dispatch instructions.

## Check the replay

From the project root, use the verified installation. The first command
also rebuilds the studies from retained archives. Add `--ledger` to
`shifts` to inspect all days in a private local calculation. Otherwise
`detail` gives the selected day. The summary, route balances and daily
totals always cover the entire interruption.

```bash
set -euo pipefail
tool=tools/decision_checks/capacity.py
timeout -k 10 600 python3 -I -B "$tool" --replay shifts 1000046 1003918 --day 1 \
  | jq '.result | {summary, first: .detail.trips[0], bounds}'
timeout -k 10 600 python3 -I -B "$tool" shifts 1000046 1003918 --closed 1007693 \
  --lost-day 4 --response cancel --day 4 --ledger \
  | jq '.result | {summary, removed: (.ledger[3].cancelled | length)}'
timeout -k 10 600 python3 -I -B "$tool" timing 1000046 1003918 --gate 1007693 \
  | jq '.result.strategies.oldest.rows[] | select(.day == 4 or .day == 30)'
timeout -k 10 600 python3 -I -B "$tool" shifts 1003911 1006044 --trucks 32 --hold 16 \
  | jq '.result | {summary, holding: [.holding[].peak]}'
timeout -k 10 1800 python3 -I -B "$tool" fleets --all \
  | jq '.result | {totals, pairs: [.rows[] | select(.loss_kg > 0)]}'
```

`--exclude` removes an alternative from the assignment. `--closed` and
`--lost-day` must occur together. Choose an assigned gate, a working
day and a smaller protected fleet than the total if using `--hold`.
Inconsistent combinations refuse with `FWASTE-REF-531`. Remove the
invalid combination and use the same receipt. A timing comparison already
covers all three rules and uses no protected fleet.

The [full source and browser checks](us-waste-twin.md#check-the-two-capacity-pages)
test different parts of the calculation.

* [The source replay](../tests/e2e/bd-231/truck_ledger.py) audits
  3,801,882 simulated trips over 157,140 case-days in the 5,238 fleet
  runs. It marks each occupied minute at its truck, loader and receiving
  bay, recovers the driving times and remaining inventory, and checks
  all 1,228,453 protected appointments. It also reruns 780 closure
  schedules from day one, covering five assigned receivers, 26 workdays,
  three rules and both responses. Those runs include 2,120,839 trips.
* [The browser replay](../tests/e2e/bd-231/capacity_trucks.py) checks
  every fleet total, both origin amounts and all 390 closure date and
  rule combinations against Python. It opens individual books, exercises
  keyboard controls and checks seven viewport widths. Inconsistent
  assumptions and foreign selection keys must fail before a saved result
  can be read.

The [scheduler](../tools/decision_checks/intake_shifts.py) and
[day-book checks](../tools/decision_checks/intake_book.py) can show that
the integer clocks and loads agree with the stated rules. The two
implementations and replay are project checks. They supply no independent
GateRecord. The simulated schedule assumes identical vehicles, available
drivers, no breaks or failures, unlimited holding and waiting space, fixed
service times, empty returns, no other traffic and no customers competing
for those bays. Material compatibility, actual operating days, route
legality, payload limits, transport time, equipment access, costs and
acceptance remain unknown. Keep results private. No operational instruction
or change to the Texas review queue follows from this exercise.
