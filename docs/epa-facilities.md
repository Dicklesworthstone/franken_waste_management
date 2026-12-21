# Federal facilities and water records

Start at **`data/atlas/current/index.html` → EPA facilities**. Keep that single bookmark.
Find a record by name, city, FRS ID, permit key or pinned row. The original
[United States map](us-waste-twin.md) and the EPA comparison answer different questions.
The first counts 34,267 domestic program records. The comparison tests which of those
records have direct federal leads and where an additional industry code warrants a look.
One place can have several records. Adding the two totals would double count unknown quantities.

## Try a location disagreement

Look up `echo:2202787` in Pennsylvania. That number is a CSV record locator in the
December 1, 2026 capture, including the header. The durable citation includes the
pinned response, member and record number. Locate the same record by identifiers
again before using another export.

1. FRS 110001062493 and the greenhouse gas reporter ID both point to `hh:1003937`.
   The two coordinates differ by **319 metres**. The LMOP lead is 225 metres away.
   Keep the coordinates, reference points and survey windows separate.
2. Examine water key `PAR502205`. It has three dated versions, six feature rows
   and 19 inspection rows. Joining those tables only on the permit key would
   manufacture 342 combinations. The source gives no feature-to-version mapping here.
3. From the HH record, compare `echo:384204`. Its location agrees at the stored
   precision but its FRS ID is 110041216216. The candidate comes from a normalized
   address. Water key `PAG032314` has its own history. The two ECHO records remain
   distinct even when a coordinate agrees.
4. In [Storm operations](storm-operations.md), hold the gauge and hypothetical cell
   fixed while moving to the other reported point. A change in modeled terrain
   exposure shows why choosing the closer coordinate can affect a decision.
   No measured drainage connection follows from an overlap.

## What the reader retained

The [ECHO Exporter](https://echo.epa.gov/tools/data-downloads#exporter) is a dated
summary. The [EPA field guide](https://echo.epa.gov/help/reports/dfr-data-dictionary)
notes that industry codes can reflect prior activities. The reader uses tokens from
`FAC_NAICS_CODES`, `CAA_NAICS`, `CWA_NAICS` and `RCRA_NAICS`. Within a row it counts
each token once and preserves the separate fields. Categories overlap. The
[2022 Census NAICS descriptions](https://www.census.gov/naics/reference_files_tools/2022_NAICS_Manual.pdf#page=505)
explain why 562111 can include collection and transfer work and why 562212 warrants
a landfill comparison.

| Selection in the retained export | Rows |
|---|---:|
| Read with the pinned header and width | 3,242,844 |
| With one or more industry tokens beginning with 562 | 380,848 |
| With a collection, treatment, disposal or recovery token | 16,375 |
| Direct FRS, GHG or RCRA matches of any industry | 5,760 |
| In both preceding selections | 2,600 |
| Union retained individually | 19,535 |
| Remaining sector rows counted by state and code only | 364,388 |
| Selected rows without any 562 token | 3,075 |
| Selected in the 56 US jurisdictions | 19,533 |
| Domestic records in the four selected activity groups | 16,373 |
| Domestic 562212 records | 4,093 |

The exact focus set is 5621, 56211, 562111, 562112, 562119, 5622, 56221, 562211,
562212, 562213, 562219, 56292 and 562920. A broad 56299 tag alone supplies no evidence
for any of these four groups. Of the 380,848 sector rows, 342,160 carry 56299.
The inventory preserves both exceptions to the US summary, one AP code and one
empty state. **83 rows have no FRS ID**. Blank values never form a common join key.

### Candidate rules

The [projection](../tools/decision_checks/facilities.py) tests exact nonempty registry,
GHG reporter and RCRA receiver IDs. Only a focus row can contribute an additional
address candidate. The existing national normalization requires a numbered street,
city and stated jurisdiction and standardizes common road abbreviations. A name, an
owner, a distance or a link through a third record cannot create a match. One pair
can have several methods. A contradictory ID remains visible. Source coordinates
retain the collection method, reference and reported accuracy field. An unknown
or very large accuracy field cannot supply a reliable uncertainty radius.

* 6,960 ECHO rows have a lead. 10,436 direct pairs reach 9,173 original records.
  2,801 pairs rely on an address alone. 1,115 pairs have conflicting nonempty
  registry IDs and 410 have reported points over 10 km apart.
* 1,097 original records have multiple ECHO candidates. Of the 4,093 landfill-coded
  rows, 1,872 have no direct lead. These can include existing sites with different IDs.
* The original map has a landfill point in 1,986 of 3,222 county outlines. The comparison
  finds a 562212 point in **173 additional outlines**. That leaves 1,063 outlines
  without either indication. This measures evidence coverage. It says nothing
  about where waste travels or which facilities receive it.
* A point is assigned only when exactly one same-state generalized county outline
  contains it. Reported county, EPA-derived codes and this map assignment remain
  separate. Four territories have no county geometry in this map.

### Water records

The [ICIS-NPDES dictionary](https://echo.epa.gov/tools/data-downloads/icis-npdes-download-summary)
defines separate facility, permit, component, feature and inspection tables. In this
archive 5,817 selected ECHO rows refer to 8,898 distinct NPDES IDs. A key can refer to
a general permit relationship. Nothing here establishes present authorization.

| Member | Input records | Retained |
|---|---:|---:|
| ICIS_FACILITIES.csv | 1,264,384 | 8,898 |
| ICIS_PERMITS.csv | 1,795,585 | 19,072 |
| NPDES_PERM_COMPONENTS.csv | 786,973 | 5,550 |
| NPDES_PERM_FEATURE_COORDS.csv | 647,489 | 12,412 |
| NPDES_INSPECTIONS.csv | 1,943,181 | 45,308 |

Join whole tokens in `NPDES_IDS` to `NPDES_ID` or `EXTERNAL_PERMIT_NMBR`, keeping leading
zeros. Each facility interest retains its own coordinate. Of all matched keys,
4,574 have multiple versions. Keep original issue, issue, effective, expiration,
retirement and termination dates separate. Show status codes as submitted even
when periods overlap. A version number does not sort the effective dates reliably.
An inspection with one missing date retains the other. A missing history gives no
evidence either way about inspection, authorization or compliance.

The source replay also checks FACILITY_UIN against the ECHO registry ID and compares
the jurisdictions. **26 keys need review**. Twelve have conflicting registry IDs,
five have different jurisdictions and nine lack a registry ID on both sides. The
reader retains their 42 feature rows and 77 inspections under the reported keys.
The 3D view withholds their markers. Each inspection carries its own registry ID.
Of the 8,898 ICIS interests, 8,851 have a usable point, 33 lack coordinates and
14 contain a zero pair. Both kinds of missing point remain unplotted and distinguishable.

Of 12,412 feature records, 10,996 have usable coordinates and 1,416 have neither
coordinate. At least one located feature is associated with 1,095 of the 4,093
landfill-coded rows. A feature location can represent a permitted point. Do not infer
an active outfall, a pipe, a flow, a pollutant measurement or a connection to a
modeled slope. See [EPA's discussion of permitted features](https://echo.epa.gov/tools/data-downloads/icis-npdes-discharge-points-download-summary).

## Rebuild and audit

Use the Bash session, private `out` directory and completed `rcra` index in
[the atlas guide](us-waste-twin.md#build-the-indexes). Reuse the pinned BD-000 ECHO
WARC. This reader has no network step. Its [archive reader](../tools/week1_capture/echo_water.py)
checks the entire WARC before seeking to two gzip boundaries, then verifies the response
headers, entity digests, ZIP members, CSV header hashes, field counts and populations.
Record numbers count CSV records even when text contains quoted newlines. The reader keeps
raw bytes separate from the UTF-8 or legacy display decoding.

```bash
facility=tools/decision_checks/facilities.py
nat=(--national "$out/rcra.json" --national-pin "$(jq -er .pin "$out/rcra.receipt")")
cut=$(jq -er .known_from "$out/rcra.receipt")
python3 -I -B "$facility" build "${nat[@]}" --as-of "$cut" --out "$out/facilities.json" \
  | tee "$out/facilities.receipt"
fargs=(--study "$out/facilities.json" --pin "$(jq -er .pin "$out/facilities.receipt")" --as-of "$cut")
python3 -I -B "$facility" audit "${nat[@]}" "${fargs[@]}"
python3 -I -B tests/e2e/bd-140/facility_sources.py --national "$out/rcra.json" "${fargs[@]}"
python3 -I -B "$facility" search "${fargs[@]}" --state PA --code 562212 --features --linked-to hh:1003937
python3 -I -B "$facility" inspect "${fargs[@]}" --id echo:2202787
```

The second traversal reads named columns to check membership, ID evidence, dates,
inspection events, feature locations and table denominators. It shares the archive
reader. The two implementations do not constitute independent certification. The
release rebuilds the projection from the archive. Earlier cuts, different pins and
unknown locators fail closed. Keep the index, queries, archives and logs private.
This study grants no export approval and closes no identity or water gate.
