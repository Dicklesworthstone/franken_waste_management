# Hourly precipitation for shared haulage

The [shared haulage study](shared-haulage.md) divides a daily gauge reading into
24 equal parts. A storm can deliver most of the water before the trucks start,
while the yard is open, or after the last booking. To measure the effect of
that simplification, take the hours and the comparison daily sum from **one
instrument on the same date**. Switching from a nearby daily gauge to another
instrument for just one side of the comparison would also change the amount.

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
