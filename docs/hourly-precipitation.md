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
