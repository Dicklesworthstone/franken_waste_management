# Hourly precipitation for shared haulage

The [shared haulage study](shared-haulage.md) divides a daily gauge reading into
24 equal parts. A storm can deliver most of the water before the trucks start,
while the yard is open, or after the last booking. To measure the effect of
that simplification, take the hours and the comparison daily sum from **one
instrument on the same date**. Switching from a nearby daily gauge to another
instrument for just one side of the comparison would also change the amount.

## Try two storms

From the [verified private atlas](us-waste-twin.md#read-a-current-edition),
open **Hourly rain**. The daily and hourly views use different sets of
instruments. The uniform control **inside Hourly rain** holds every day's
depth constant. All results below are simulations of three hypothetical
cells with shared tankers and one receiving yard.

### Denton, Texas, April 2024

Start with two tankers. Treatment stops at all three points from April 8
through April 11. The **Storm peak** button goes to April 9 at 01:00
standard time. All three points use station `USC00412404`, 2,013 m,
22,826 m and 23,672 m away respectively. Its inventory entry is row 1,632.
In the station CSV the 366 days occupy rows 26,265–26,630 including the
header in the numbering. At row 26,364 four wet hours account for the
entire day.

| Hour beginning | Hundredths of an inch | Recorded mm |
|---|---:|---:|
| 00:00 | 23 | 5.842 |
| 01:00 | 133 | 33.782 |
| 11:00 | 4 | 1.016 |
| 12:00 | 3 | 0.762 |

The control spreads 41.402 mm across 24 hours, about 1.725 mm per hour.
The measured pulse passes through the drainage stores before reaching a
tank. At point C, storage first runs short in the hour beginning at 23:00
on April 11. At point A, choose **Shortfall gap**. It takes you to a dry
hour at midnight on April 12, when the treatment outlet has already reopened.
The arrow keys move the cursor one hour. Expand **Read the 24 hourly
entries** to check inlet flow, treatment, pickups and the two stocks.

| Annual outcome during the four-day outage experiment | Uniform day | Recorded hours |
|---|---:|---:|
| One truck, shortfall in m³ | 57.941 | 120.932 |
| Two trucks, shortfall in m³ | 0.000 | 20.420 |
| Two trucks, trips | 167 | 167 |
| Two trucks, deferred requests | 463 | 438 |
| Two trucks, yard queue in minutes | 555 | 260 |

There are fewer deferred requests and fewer minutes in the queue under the
recorded hours. Both counts miss the storage failure. Each deferred request
counts one point at one decision hour. A point can ask again. Switch to
**Open all year** and both fleets keep all water within storage under
both schedules. The gauge data say nothing about an actual treatment outage.

### A drier shutdown can leave a bigger shortfall

Keep Denton, 2024 and two trucks. Choose **Move the interruption** and
**Test every start**. Each value on the two curves is the **annual**
shortfall from a separate four-day interruption. The horizontal axis shows
the first day without treatment. The dashed vertical marker is April 8,
chosen by the wettest three days. The marked start is a useful comparison,
but it misses the largest shortfall by **519.343 m³** under recorded hours.

Choose the **Recorded hours** maximum twice to visit both June 1 and
June 2. Open **Where did the water go during the shutdown?** and keep
**All three points** selected. The first two rows below describe the
single common gauge. The water volumes sum the three cells. Each point
has its own 600 m³ of storage and cannot borrow space at another point.

| Recorded hours, two trucks | April 8 start | June 1 start | June 2 start |
|---|---:|---:|---:|
| Rain in preceding seven days, mm | 17.780 | 89.154 | 95.504 |
| Rain in four days without treatment, mm | 90.932 | 51.816 | 79.248 |
| Tank and sump at opening, m³ | 4.809 | 891.725 | 870.988 |
| Water entering sumps, m³ | 2,009.877 | 1,646.904 | 1,877.478 |
| Local treatment, m³ | 0.000 | 0.000 | 0.000 |
| Hauled away, m³ | 220.000 | 480.000 | 480.000 |
| Shortfall during interruption, m³ | 2.274 | 258.629 | 468.466 |
| Tank and sump at closing, m³ | 1,792.412 | 1,800.000 | 1,800.000 |
| Shortfall before interruption, m³ | 0.000 | 0.000 | 0.000 |
| Shortfall after treatment resumes, m³ | 18.146 | 281.134 | 71.297 |
| Whole-year shortfall, m³ | 20.420 | 539.763 | 539.763 |

On June 1 the group already holds 891.725 m³. During the four days a
further 1,646.904 m³ reaches the sumps, including drainage from earlier
rain. The yard takes 480.000 m³. That leaves 2,058.629 m³ to fit in
1,800.000 m³ of storage. The 258.629 m³ excess is just the loss during
the shutdown. A further 281.134 m³ does not fit after the outlet reopens.
The June 2 case has the same annual result but much more of the shortfall
occurs while the outlet is shut. Rounding each term separately can move
the displayed balance by a litre.

| Denton in 2024 | Trucks | Automatic m³ | Maximum m³ | Starts at maximum | Starts above automatic | Starts within storage |
|---|---:|---:|---:|---:|---:|---:|
| Uniform day | 1 | 57.941 | 714.554 | 1 | 13 | 348 |
| Recorded hours | 1 | 120.932 | 795.370 | 2 | 13 | 346 |
| Uniform day | 2 | 0.000 | 456.112 | 2 | 9 | 354 |
| Recorded hours | 2 | 20.420 | 539.763 | 2 | 11 | 350 |

All four rows use the same 363 starts. With one truck and uniform rain,
only June 2 reaches the maximum. The other three rows have two tied
starts. Use the slider or arrow keys to inspect the neighboring days.
These are the largest shortfalls under the tested rules. Changing the
year, control policy or initial storage can change the result.

### Glencoe, Minnesota, June 2024

Choose **Glencoe · three gauges**, then **Move the interruption** and
**Test every start**. The three stations are `USC00213170`,
`USC00211448` and `USC00213202`, respectively 11,482 m, 9,883 m and
18,396 m from the points. Select June 15. Treatment stops through June 18.

| Rain | Trucks | Annual shortfall in m³ | Trips | Deferrals | A held at end of June 18, m³ | A shortfall June 19, m³ |
|---|---:|---:|---:|---:|---:|---:|
| Uniform | 1 | 182.331 | 135 | 751 | 553.649 | 0.060 |
| Uniform | 2 | 204.876 | 150 | 366 | 593.649 | 22.605 |
| Recorded | 1 | 260.199 | 133 | 749 | 583.097 | 9.320 |
| Recorded | 2 | 250.879 | 149 | 394 | 563.097 | 0.000 |

All of this shortfall is at point A. Inspect **What happened on this
date?** for June 17 and 18. Under uniform rain, a single truck uses all
six daily yard slots for A on each day. With two trucks, B gets one of
the six slots each day. The two loads displaced at A leave it holding an
extra 40 m³ on the morning treatment resumes. Annual shortfall **rises by
22.545 m³**. With recorded hours, A gets four loads with either fleet on
June 17. On June 18 it gets four with one truck and five with two. The
second truck frees 20 m³ at A and annual shortfall **falls by 9.320 m³**.
The dispatch rule can change which point gets a booking. It does not
minimize the total shortfall.

June 15 is the only strict reversal among this group's 363 possible
starts. On March 25 a second truck helps only with recorded hours. On
June 16 and 17 it hurts only with uniform rain. The fleets tie under both
schedules on the remaining 359 starts. The calendar reports one-truck
shortfall minus two-truck shortfall, each rounded to the nearest litre
first. A positive value is an improvement. A tie can still involve
different trips or days of exceedance. Each date reruns the full year
from empty stocks, with no carryover from the previous experiment.

**Use wettest window** restores the automatic start for each group.
Choose a specific date to impose that *same* date across **Compare all
supported groups**. In a saved link the date of the outage and the date
on the chart are separate. The command under **Source rows, boundaries
and replay command** reproduces the annual comparison. For a manual
start it writes all four ledgers to a new private file. In each row of
that file, `day` is the effective zero-based start for all four runs.
The shared `settings` block gives the automatic defaults.

## Freeze the hourly archive

NOAA National Centers for Environmental Information publishes
[Cooperative Observer Program hourly precipitation, version 2](https://www.ncei.noaa.gov/access/metadata/landing-page/bin/iso?id=gov.noaa.ncdc%3AC00988),
revision 02, accessed December 22, 2026. The
[CSV field guide](https://www.ncei.noaa.gov/data/coop-hourly-precipitation/v2/doc/readme.csv.txt)
and two files from the [archive](https://www.ncei.noaa.gov/data/coop-hourly-precipitation/v2/archive/)
form one observation. Both filenames include the release date.

| File | Response bytes | Purpose |
|---|---:|---|
| `readme.csv.txt` | 18,793 | Units, timing and quality flags |
| `HPD_v02r02_stationinv_c20261208.csv.gz` | 97,847 | Inventory and time offsets for 2,116 stations |
| `HPD_v02r02_POR_s19400101_e20261112_c20261208.tar.gz` | 335,205,662 | One CSV per station across its period of record |

From the repository root, choose a **new** private directory on a volume
with space for the WARC files. Keep the entire directory and the printed
receipt separately. The tool creates the directory itself. It needs GNU Wget
with WARC support and Python 3.11 or newer.

```bash
umask 077
: "${HPD:?Set HPD to a new private archive directory outside the repository}"
timeout -k 10 16500 python3 -I -B tools/week1_capture/precipitation.py \
  --network hourly --fetch "$HPD"
```

The [capture tool](../tools/week1_capture/precipitation.py) checks each
WARC and its CDX index, response URL, status, timestamp and SHA-256 against
that release. It creates `observation.json` only after the responses pass.
The printed `pin` covers that file, including the six file digests and receipt
time. Use the printed `known_from` as the earliest time this capture can
support. A later capture will have a different receipt even if the response
bodies match. A changed release requires review. Leave the earlier archive
and receipt intact. The default capture still selects GHCN-Daily.

## Read the clock

The NOAA [hourly observations documentation](https://www.ncei.noaa.gov/pub/data/cdo/documentation/coop-hourly-precipitation_documentation.pdf)
describes the local standard clock. The first value in the CSV, `HR00Val`,
covers 00:00–01:00. The last covers 23:00–midnight. A reading of 1 means
0.01 inch, exactly 0.254 mm. Do not shift the row by an hour, move the
last bucket into the next day, or apply a daylight saving time change.
These are gauge observations. Small amounts have measurement uncertainty.
Even a complete nearby record cannot establish when water reached a particular
landfill. Keep the local study and observations out of the public website.

## Which observations qualify?

Start with every point used by the 771 Shared haulage groups. Keep group
membership, centered cells, upslope areas, solver coefficients and assumed
yard legs unchanged. Screen the hourly archive for each calendar year
separately, before computing any outcome.

1. Read all 2,116 station files. Require exactly one row for each local
   calendar date in file order, including leap day. Reject a coordinate
   change within a year. A partial calendar never competes for a match.
2. Require 24 integer readings with blank measurement and quality flags and
   source pair `H`, `C`. Reject missing or accumulated observations. Require
   blank flags and primary source for the daily sum, secondary source `C`
   and exact equality to the integer sum of the 24 readings. A wet-hour
   list can represent a complete year compactly *after* these checks.
   No incomplete station contributes an assumed zero.
3. Use the position on the dated rows for a complete station year. Rank
   stations by spherical distance rounded to the nearest metre, then by
   station ID. Keep alternatives within 25,000 m, including the limit.
   A rejected year has an inventory position for explaining the gap only.
   The full catalog retains screen results even for distant stations.
4. Require matches for all three points and one UTC offset from the
   inventory. Do not splice series across stations or substitute a
   second choice to obtain a common clock. The same station can serve two
   or three points. No group failed the offset screen after matching all
   three under this release.

| First screen result for each station | 2024 | 2025 |
|---|---:|---:|
| No dates that year | 561 | 615 |
| Incomplete calendar | 778 | 837 |
| Missing hour | 365 | 347 |
| Flagged hour | 32 | 20 |
| Complete | 380 | 297 |
| Total | 2,116 | 2,116 |

A year can have several bad days. A row in this table counts the **first**
reason a station year failed. For example, the missing-hour count does
not include any such hours within a year that failed the calendar check.

| Coverage after selection | 2024 | 2025 |
|---|---:|---:|
| Points with a match out of 807 | 98 | 75 |
| Groups missing a match out of 771 | 733 | 738 |
| Groups with all three matches | 38 | 33 |
| Distinct points in those groups | 46 | 40 |
| Distinct unordered sets of three points | 22 | 20 |
| Distinct selected gauges in those groups | 18 | 13 |
| Groups using a single gauge | 28 | 29 |
| Groups using two gauges | 9 | 4 |
| Groups using three gauges | 1 | 0 |

Nineteen anchors qualify in both years. The 71 group-years cover 52
different anchors and 31 distinct sets of points. Changing the anchor
changes the hypothetical yard even when the same three points are
present. The nearest complete station can also change between years.
These groups cannot stand in for a national sample. **Find any group**
shows unsupported anchors, missing station years and first rejected source
rows. A gap stays visible even when another group in the same city works.

## What changed across the supported groups?

For each group-year run one truck and two, with treatment available and
with a four-day interruption at every point. Select the earliest three
consecutive days with the largest sum of integer depths across points.
Count a shared series once for **each point served**. If those three days
end on December 31, move the start back one day to fit the fourth day.
This retrospective rule uses the whole year. The dispatcher sees only
water available at a decision time. It has no storm forecast.

Use all-liquid precipitation, empty initial stocks, a 450 m³ tank and
150 m³ sump per point. There is no temperature pairing, snowmelt, road
closure or shift change in response to rain. Use the
[shared service assumptions](shared-haulage.md), including the 06:00–18:00
shift, priority to the fullest combined tank and sump, one receiving
bay and six daily slots.
Run the same hourly balance twice. Supply either the recorded hours or
one twenty-fourth of the station's daily sum every hour. Compare the
schedules only within a pair. A control with uniform rain in this study
need not reproduce the original GHCN-Daily case.

| Year | Treatment | Trucks | Pairs | Higher | Tied | Lower | Uniform alone fits | Trips change | Deferrals change |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 2024 | Available | 1 | 38 | 24 | 14 | 0 | 7 | 33 | 34 |
| 2024 | Available | 2 | 38 | 24 | 14 | 0 | 7 | 31 | 35 |
| 2024 | Interrupted | 1 | 38 | 21 | 12 | 5 | 3 | 33 | 38 |
| 2024 | Interrupted | 2 | 38 | 18 | 12 | 8 | 6 | 30 | 36 |
| 2025 | Available | 1 | 33 | 19 | 14 | 0 | 0 | 32 | 33 |
| 2025 | Available | 2 | 33 | 19 | 14 | 0 | 0 | 31 | 33 |
| 2025 | Interrupted | 1 | 33 | 20 | 13 | 0 | 1 | 30 | 32 |
| 2025 | Interrupted | 2 | 33 | 19 | 14 | 0 | 0 | 29 | 33 |
| Both | Both | Both | 284 | 164 | 107 | 13 | 24 | 249 | 274 |

Higher and lower refer to annual group shortfall using recorded hours
compared with uniform rain, after rounding each annual total to litres.
Feasibility uses the unrounded 10⁻⁹ m³ tolerance. Rounded point amounts
can differ in sum from a separately rounded total by one litre.

* **24 of 284 pairs** fit only under uniform rain. These cases use ten
  anchors and **five distinct sets of points**. No pair fit only under
  recorded hours in this experiment. These counts describe the tested
  settings. They do not predict how often a real site will run out of room.
* **Both directions occur.** Open Dallas (`hh:1004646`), 2024, two trucks
  and continuous treatment. Annual shortfall rises from 220.221 to
  530.559 m³. At Taylor Ridge (`hh:1011179`), 2024, two trucks with the
  automatic interruption, it falls from 156.801 to 104.218 m³, while
  trips rise from 65 to 73. These are the largest increase and decrease
  in the 284 pairs, selected after seeing the results.
* **The fleet question is different.** For the same 71 group-years and two
  treatment settings compare one and two trucks on each schedule. In 88 of
  142 comparisons both schedules tie on shortfall. In 47 both favor the
  second truck. Four favor it only under uniform rain and two only with
  recorded hours. Glencoe accounts for the remaining comparison. The
  all-dates experiment follows up that single reversal.

## What changes across all shutdown dates?

We followed up the Glencoe result by moving the start through every
four-day window that fits inside its year. The 38 groups in 2024
supply 363 starts each. The 33 in 2025 supply 362 each. That gives
**25,740 group and date combinations**. Each runs a whole year with
one or two trucks and uniform or recorded rain, for 102,960 runs.
These include the 284 interrupted runs at the automatic start. No
year starts with water from the previous year.

### Does the second truck help?

Compare two trucks with one by annual shortfall rounded to litres.
Read across a row to see how the result under uniform rain changes
when using recorded hours. A tie can include two large shortfalls.

| With uniform rain | Recorded hours favor two | Recorded hours tie | Recorded hours favor one | Total starts |
|---|---:|---:|---:|---:|
| Two trucks do better | 3,244 | 1,037 | 0 | 4,281 |
| Tie | 32 | 21,423 | 0 | 21,455 |
| One truck does better | 1 | 3 | 0 | 4 |
| All starts | 3,277 | 22,463 | 0 | 25,740 |

**Glencoe on June 15 was the only strict reversal.** On another
1,072 starts a tie replaced a difference or vice versa. Moving from
one truck to two brought the whole group within storage on 30 starts
under uniform rain and 11 with recorded hours. Those counts use the
unrounded storage test. They say nothing about the price of a second
truck, feasibility of a road route or ability to book receiving space.

### Would storage have failed with the outlet open?

Hold fleet size fixed to get 51,480 comparisons of the two rainfall
schedules. There were 5,039 cases in which only uniform rain fit.
**5,023 already had that disagreement with treatment available all
year.** Counting each as a new failure caused by the shutdown would
count the same underlying problem hundreds of times.

Match each shutdown with the same anchor, year and fleet under
continuous treatment. The second column counts those original pairs
once. The other columns reuse them for every possible start. Each
cell tells which rainfall schedules kept all three points within
storage for the full year.

| Fits with outlet open | Original pairs | Both fit after adding a shutdown | Only uniform fits | Only recorded fits | Neither fits |
|---|---:|---:|---:|---:|---:|
| Both | 56 | 20,225 | 16 | 0 | 59 |
| Only uniform | 14 | 0 | 5,023 | 0 | 59 |
| Only recorded | 0 | 0 | 0 | 0 | 0 |
| Neither | 72 | 0 | 0 | 0 | 26,098 |
| All | 142 | 20,225 | 5,039 | 0 | 26,216 |

Of the 20,300 comparisons starting with two passing controls, both
schedules failed on 59 starts. The **16 new disagreements** involved
seven group-years, four sets of points and five gauges. In all 16
only uniform rain fit. Three occurred at the automatic start.
In two cases the entire shortfall occurred during the four days.
Seven had shortfalls both during and after the shutdown. In the
remaining seven storage first ran out **after treatment resumed**.

The 5,039 disagreements span 14 group-years and seven sets. To see
how reuse matters, take the first anchor per set in each year, then
try a separate selection that avoids reusing points or gauges across
groups. Use the [ID order described below](#move-the-shutdown-across-the-year).
The last column restricts the preceding column to pairs whose controls
both passed.

| Year and selection | Groups | Starts | Fleet and date pairs | Timing disagreements | New disagreements |
|---|---:|---:|---:|---:|---:|
| 2024, all | 38 | 13,794 | 27,588 | 5,036 | 13 |
| 2024, first per set | 22 | 7,986 | 15,972 | 2,162 | 7 |
| 2024, no reuse | 12 | 4,356 | 8,712 | 1,436 | 7 |
| 2025, all | 33 | 11,946 | 23,892 | 3 | 3 |
| 2025, first per set | 20 | 7,240 | 14,480 | 2 | 2 |
| 2025, no reuse | 10 | 3,620 | 7,240 | 0 | 0 |

The no-reuse selection omits the Glencoe anchor. Its zero reversals
therefore cannot refute the Glencoe example. Nearby dates overlap
by up to three days, share the rest of the year's weather and repeat
the same equipment assumptions. These are exploratory comparisons
with no estimated probability of occurrence.

### A shortfall nine days after reopening

Choose **Denton**, 2024, **One** tanker. Set **First day without treatment**
to May 24. Expand **Where did the water go during the shutdown?** The
gauge records only 5.588 mm across those four days. At the end of May
27 the three tanks and sumps hold 276.330 m³ under recorded rain. The
outlet reopens on May 28. The gauge receives **174.752 mm** over the
next nine days.

| Treatment and rain | Held May 27, m³ | Held May 28, m³ | Held June 2, m³ | Held June 5, m³ | Held June 6, m³ | Annual shortfall, m³ |
|---|---:|---:|---:|---:|---:|---:|
| Open, uniform | 0.000 | 152.839 | 1,110.746 | 1,415.068 | 1,530.964 | 0.000 |
| Closed May 24–27, uniform | 276.672 | 400.456 | 1,298.364 | 1,602.685 | 1,698.581 | 0.000 |
| Open, recorded | 0.000 | 326.775 | 1,035.454 | 1,548.466 | 1,594.588 | 0.000 |
| Closed May 24–27, recorded | 276.330 | 567.596 | 1,236.275 | 1,749.287 | 1,745.926 | 29.483 |

Held volumes are end-of-day sums. In the last row only 50.713 m³
remained across the three separate stores at the end of June 5.
Choose **View hourly chart** and inspect June 6. C first runs short
in the hour beginning at 01:00, A at 03:00 and B at 13:00 standard
time. That day's only rain is 0.254 mm in the 06:00 hour. The tanker
picks up at A at 07:00, C at 10:00, B at 14:00 and A again at 17:00.
Earlier water keeps arriving while the truck is unavailable.

During June 6, 346.122 m³ enters the sumps, the outlets treat 240.000 m³
and the truck removes 80.000 m³. The remaining water accounts for the
1,745.926 m³ still held and **29.483 m³** outside the model. The example
was selected for its long delay among the 16 disagreements. It describes
the hypothetical stocks and service rules. The gauge supplies no evidence
of an actual failure.

### How often is the wettest window the hardest?

For each group-year, fleet and rainfall schedule, compare the automatic
start with the largest annual shortfall over all starts. Keep every tie.

| Rain timing | Trucks | Calendars | All starts tied | Automatic alone worst | Another start worse | Automatic fits | Automatic fits but some starts fail |
|---|---:|---:|---:|---:|---:|---:|---:|
| Uniform | 1 | 71 | 26 | 11 | 34 | 29 | 4 |
| Uniform | 2 | 71 | 27 | 9 | 35 | 32 | 5 |
| Recorded | 1 | 71 | 22 | 12 | 37 | 25 | 5 |
| Recorded | 2 | 71 | 28 | 8 | 35 | 26 | 3 |
| All | Both | 284 | 103 | 40 | 141 | 112 | 17 |

In these calendars no automatic maximum tied with just some of the other
starts. **17 of the 112 passing automatic cases** had at least one start
that exceeded storage. The largest gap in annual shortfall was 674.438 m³
at Denton with one truck and recorded hours. Compare April 8 with either
June 1 or June 2 in the [Denton table](#a-drier-shutdown-can-leave-a-bigger-shortfall).
The follow-up was motivated by the Denton result and uses the same records.

## What happens below a single cell?

The [drainage comparison](drainage.md#measured-hours-and-the-drainage-layer)
uses all 173 point-years with a complete local gauge, including those
without two matched neighbors. It keeps local pickups separate from
shared haulage. At one placement the number of hours at or above the
30 cm mark fell even as the available pore space ran out. The
[Maryland Heights calculation](drainage.md#a-dry-hour-in-maryland-heights)
shows how to reconcile the difference.

## Replay the comparison

Run these Bash examples at the repository root. Use one
[verified edition](us-waste-twin.md#read-a-current-edition) with the hourly
view. For a staged edition set `candidate` to the staging root and
`promotion` to its independent receipt. For the installed edition start
in a fresh shell. Keep the receipt outside the release directory.
All generated evidence stays private.

```bash
set -euo pipefail
umask 077
py=(python3 -I -B)
tool=tools/decision_checks
e2e=tests/e2e/bd-140
work=$(mktemp -d data/hourly-replay.XXXXXXXX)
if [[ -n ${candidate:-} ]]; then
  root=$candidate
  : "${promotion:?Set promotion to the candidate receipt}"
  role=CANDIDATE
else
  root=data/atlas
  promotion=${promotion:-data/atlas/installed.receipt}
  role=CURRENT
  timeout -k 10 300 "${py[@]}" "$tool/atlas_release.py" bookmark --receipt "$promotion"
fi
release=$(jq -er .release "$promotion")
timeout -k 10 300 "${py[@]}" "$tool/atlas_release.py" verify --root "$root" --expect "$release" |
  tee "$work/verified.json" | jq -e --arg role "$role" 'select(.edition == $role) | .views.hourly'
folder="$root/releases/$release"
study="$folder/hourly.json"
pin=$(jq -er .views.hourly.pin "$promotion")
model=$(jq -er .views.hourly.model "$promotion")
method=$(jq -er .views.hourly.timing "$promotion")
as_of=$(jq -er .views.hourly.known_from "$promotion")
inputs=(--study "$study" --pin "$pin" --as-of "$as_of")
dent=(--id hh:1000372 --year 2024 --fleet 2 --outage outlet)
timeout -k 10 120 "${py[@]}" "$tool/hourly.py" inspect "${inputs[@]}" --id hh:1000046 --year 2025 |
  jq '{status,points:[.points[] | {id,eligible,rejected}]}'
timeout -k 10 120 "${py[@]}" "$tool/hourly.py" compare "${inputs[@]}" "${dent[@]}" --expect-model "$model" |
  jq '{inputs,settings,change,shortfall_l:[.uniform.deficit_l,.measured.deficit_l]}'
timeout -k 10 180 "${py[@]}" "$tool/hourly_timing.py" "${inputs[@]}" --id hh:1007742 --year 2024 \
  --expect-method "$method" --date 2024-06-15 --trace --out "$work/shift.json"
jq '[.rows[0].uniform[],.rows[0].measured[]] |
    map(.operation | {pickups:[.tickets[] | select(.day==169) | [.site,.pickup,.m3]],
                      held:(.sites[0].rows[169] | .tank+.sump),next:.sites[0].rows[170].deficit})' "$work/shift.json"
```

The first command for a group can explain missing coverage. Requesting a
comparison on that group returns `FWASTE-REF-253`, exit 5. For a supported
pair add `--trace` to `compare` to include every hour, pickup and day.
Add `--require-feasible` to require storage under recorded hours. The
Denton outage returns `FWASTE-REF-818`, exit 6. A different pin or procedure
returns `FWASTE-REF-530`, exit 8. Structural errors use `FWASTE-REF-531`,
exit 8. The calendar command rejects starts outside January 1–December 28
for that year. A single calendar date with `--trace` includes all four
shift books. The annual paired comparison supplies the additional
hour-by-hour chart data for the automatic or uninterrupted case.

For the separate point calculation, keep the same shell and follow
[Replay a placement](drainage.md#replay-a-placement). That command uses
the same pinned hourly study and needs no calendar sweep.

### Check observations, bookings and the browser

The [source replay](../tests/e2e/bd-140/hourly_sources.py) reads every CSV
row with a separate parser and recomputes station choices using spherical
chords. Pass the original `HPD` directory from the capture. The publisher
performs a separate archive rebuild. The
[booking replay](../tests/e2e/bd-140/hourly_witness.py) reconstructs each
decision and checks the balances. The 568 annual runs cover 14,948,928
cell-hours, 2,491,488 decision hours, 43,413 trips and 163,026 deferrals.
[Browser replay](../tests/e2e/bd-140/hourly_browser.py) compares each
annual result with Python plus two full pairs of hourly records. It also
checks the calendar controls, the link back to dispatch, missing coverage,
tampered links and four display widths. These tests compare two
implementations and check internal consistency. They cannot establish
field agreement or independent gate approval.

```bash
export FWASTE_E2E_RUN_ID="rain-$(uuidgen)"
function run_rain_step() {
  local label=$1 seconds=$2
  shift 2
  timeout -k 10 "$((seconds+30))" "${py[@]}" tests/e2e/harness.py step \
    --bead BD-086b --gate GATE-LEACH-02 --step "$label" --timeout "$seconds" -- "$@" |
    tee -a "$work/steps.jsonl"
}
parents=(--dispatch "$folder/dispatch.json" --dispatch-pin "$(jq -er .views.dispatch.pin "$promotion")"
         --archive "${HPD:?Use the original hourly capture}" --receipt "$(jq -er .views.hourly.receipt "$promotion")")
run_rain_step station-rows 7200 "${py[@]}" "$e2e/hourly_sources.py" "${inputs[@]}" "${parents[@]}"
timeout -k 10 3600 "${py[@]}" "$e2e/hourly_cases.py" "${inputs[@]}" --scratch "$work/denials" |
  tee "$work/field.jsonl"
run_rain_step population 1800 "${py[@]}" "$tool/hourly.py" population "${inputs[@]}" \
  --expect-model "$model" --out "$work/population.json"
report_pin=$(shasum -a 256 "$work/population.json" | cut -d' ' -f1)
population=(--report "$work/population.json" --report-pin "$report_pin")
run_rain_step water-book 3600 "${py[@]}" "$e2e/hourly_witness.py" "${inputs[@]}" \
  "${population[@]}" --out "$work/booking.json"
pw=(uv run --no-project --python 3.11 --with playwright python -I -B)
where=(--root "$root" --expect "$release")
run_rain_step hourly-browser 1200 "${pw[@]}" "$e2e/hourly_browser.py" "${where[@]}" \
  "${population[@]}" --out "$work/hourly-browser.json"
```

### Move the shutdown across the year

Every valid start of four whole days gets four runs. Use 363 starts for
each matching 2024 group and 362 for 2025. Keep the same fleet settings
as the paired comparison. Only the start moves. Keep all dates, even
ones that show no shortfall in any run. Running all the years from
scratch can take several hours.

```bash
mkdir -m 700 "$work/dates"
jq -r '.support | to_entries[] | .key as $y | .value | to_entries[] |
       select(.value=="complete") | [$y,.key] | @tsv' "$study" > "$work/groups.tsv"
while read -r year id; do
  number=${id#hh:}
  dest="$work/dates/$year-$number.json"
  run_rain_step "date-$year-$number" 3600 "${py[@]}" "$tool/hourly_timing.py" \
    "${inputs[@]}" --expect-method "$method" --id "$id" --year "$year" --out "$dest"
  shasum -a 256 "$dest" >> "$work/dates.sha256"
done < "$work/groups.tsv"
dates=(--calendars "$work/dates" --manifest "$work/dates.sha256"
       --manifest-pin "$(shasum -a 256 "$work/dates.sha256" | cut -d' ' -f1)")
run_rain_step calendar-review 600 "${py[@]}" "$tool/hourly_review.py" "${inputs[@]}" \
  "${population[@]}" "${dates[@]}" --out "$work/review.json"
jq '.combined' "$work/review.json"
run_rain_step calendar-browser 3600 "${pw[@]}" "$e2e/hourly_calendar.py" "${where[@]}" \
  "${population[@]}" "${dates[@]}" --review "$work/review.json" \
  --review-pin "$(shasum -a 256 "$work/review.json" | cut -d' ' -f1)" --out "$work/calendar-browser.json"
```

Keep the SHA-256 list and its pin with the original receipt and run logs.
The [calendar review](../tools/decision_checks/hourly_review.py) requires
every qualifying group and date exactly once. It checks the automatic
start against each of the four stored wet-window runs and reports the
effect of a second truck by year. For the reduced samples, visit anchors
in ascending ID order within each year. Take the first anchor per
unordered point set, or require no reuse of points **or** gauges across
retained groups. These are sensitivity checks. Even disjoint points
might face a common weather system. The [browser check](../tests/e2e/bd-140/hourly_calendar.py)
compares each start, storage result, rounded shortfall at the three
points and in total, trip and deferral counts, and yard queue minutes.
It also checks the minimum, every tied maximum, the count of dates with
a higher shortfall than the automatic start and the count within storage.
Inspect `.combined.wet_window` in `review.json`. A day index of 0 means
January 1. Each reported gap is the largest rounded annual shortfall
minus the rounded annual shortfall for that group's automatic date,
holding rainfall schedule and fleet size fixed. The first largest gap
in year and anchor order supplies an example if several tie.

### Check the controls and the days after reopening

The version 2 review identifies the review code separately from the
model and calendar calculation. Its `open_outlet` report checks the
continuous-treatment controls against the same three points, weather,
service assumptions and number of trucks. Matrix rows are the open
controls. Columns are the same cases with four days without treatment.
The [browser replay](../tests/e2e/bd-140/hourly_calendar.py) also checks
the original 568 runs, selects the new disagreements on screen and compares
the daily ledgers with the browser's water balances. A version 1 review
needs regenerating from the original calendars before that check.

```bash
jq '.combined.open_outlet' "$work/review.json"
jq '.disagreements_after_both_fit[] |
    [.anchor,.start,.trucks,.fits,.first_hour,
    (.balances.measured | [.before,.during,.after,.annual])]' "$work/calendar-browser.json"
```

The first hour counts from midnight on January 1, starting at zero.
A missing first hour is `null`. For the [May 24 example](#a-shortfall-nine-days-after-reopening),
run the following in the same shell. In a one-date trace, `rows[0].day`
is the requested start, while `settings.start` records the automatic start.
The five day indices below select May 27, May 28, June 2, June 5 and June 6.
Tickets use point indices 0–2 and minutes from local midnight.

```bash
timeout -k 10 300 "${py[@]}" "$tool/hourly.py" compare "${inputs[@]}" \
  --id hh:1000372 --year 2024 --fleet 1 --outage none --trace \
  --expect-model "$model" --require-feasible > "$work/continuous.json"
timeout -k 10 300 "${py[@]}" "$tool/hourly_timing.py" "${inputs[@]}" \
  --id hh:1000372 --year 2024 --date 2024-05-24 --trace \
  --expect-method "$method" --out "$work/may.json"
jq -s '
  def ledger:
    . as $op | {
      held_m3: [147,148,153,156,157 | . as $d |
        [$op.sites[].rows[$d] | .tank+.sump] | add],
      first_hour: [.sites[].first],
      june6: [.tickets[] | select(.day==157) | [.site,.pickup]],
      annual_m3: .deficit};
  . as $evidence | ["uniform","measured"][] as $m |
  {rain:$m,open:($evidence[0][$m].operation | ledger),
   interrupted:($evidence[1].rows[0][$m][0].operation | ledger)}
' "$work/continuous.json" "$work/may.json"
```
