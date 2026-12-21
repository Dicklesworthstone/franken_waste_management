# Landfill gas and methane

Open **Landfill gas** from `data/atlas/current/index.html` or follow the gas link on a
national HH or TT record. **National record** returns to that program ID. The two views
share a pinned inventory. Keep the study, source rows, queries and logs local. Use the
[atlas publication receipt](us-waste-twin.md#add-terrain-and-verify-inputs) to identify the
current edition. A file under `releases/` is a historical snapshot unless its digest matches
that receipt and the verified current pointer.

Choose **Methane from orbit** to compare this record with [NASA EMIT overpasses](landfill-plumes.md).
The two studies share a program ID. A plume may have other nearby sources, and
one satellite pass cannot establish an annual emissions rate.

## Start with a filing

Try Grand Prairie, Texas (`hh:1000090`). For 2023 the filing shows 7,308.25 t of modeled
methane generation, 3,544.2 t recovered and 2,893.92 t emitted. The gas system record lists
103 wells and 51.6% methane by volume. Expand **Filing evidence** for page addresses,
capture times, digests and one-based row numbers. The quantity and waste composition tables
have their own references. Select a different year in **Inspect filing** to see that year's
system, cover types, available monthly inputs and equation outputs. The panels marked
2020 or 2023 always use those submissions.

These numbers answer different questions.

| Field | Interpretation | Common mistake |
|---|---|---|
| Modeled | Estimated annual generation in metric tonnes of CH₄ from HH-1 or TT-1 | Treating it as measured gas available to a plant |
| Recovered | Reported HH-4 methane mass | Treating an absent row as zero or as proof of no collection |
| Emitted | Subpart greenhouse gas quantity for METHANE, once per program and year | Adding alternative equation results or interpreting tonnes as CO₂ equivalent |
| Gas flow | Annual mixed gas volume in cubic feet at the reporting reference conditions of 60 °F and 1 atm | Multiplying an annual average concentration by flow without checking time weighting, water content and measurement basis |
| Collection efficiency | Filed estimate, expressed as a fraction | Inferring efficiency uniquely from recovered methane |

For equation definitions see [40 CFR §98.343, 2024 edition](https://www.govinfo.gov/content/pkg/CFR-2024-title40-vol23/pdf/CFR-2024-title40-vol23-sec98-343.pdf).
The [municipal reporting fields](https://www.govinfo.gov/content/pkg/CFR-2024-title40-vol23/pdf/CFR-2024-title40-vol23-sec98-346.pdf)
and [industrial reporting fields in §98.466](https://www.govinfo.gov/content/pkg/CFR-2024-title40-vol23/xhtml/CFR-2024-title40-vol23-part98.html)
explain the relationship between the tables. This reader preserves submitted values.
It does not apply a single regulatory vintage to recalculate past compliance.

For example, even assuming full uptime and no loss upstream of the meter, 3,544.2 t recovered
is consistent with 7,088.4 t generated at 50% collection or 4,430.25 t at 80%.
Both are illustrative. In **Review**, select **Recovery above model**. This happens in
1,070 filing years including 49 in 2023. Check history revisions, model parameters, gas
boundaries, meter coverage and time basis before drawing conclusions.

## Coverage and identity

The retained BD-000 EPA GHGRP archive contains 16,444 municipal HH and 2,226 industrial TT
filing years. The latter span 3,082 detail rows because cover types repeat facility totals.
The reader requires identical repeated scalars and retains each cover citation. It keeps
the programs separate even for the two reporter IDs found in both.

| Population | Count |
|---|---:|
| Subpart records across all 50 states, Guam and Puerto Rico | 1,528 |
| Distinct reporter numbers | 1,526 |
| Municipal records from 2010–2023 | 1,335 |
| Industrial records from 2011–2023 | 193 |
| Municipal and industrial records reporting in 2023 | 1,125 and 162 |
| Filing years with missing modeled generation | 121 |
| Filing years with missing recovery | 6,498 |

**Latest per record** mixes years and ranks by reported emissions. Select one filing year to
get a total over that filtered population. It excludes absent filings. A line break in a
chart indicates missing information. Search uses the national record's latest name and place.
Records can refer to overlapping physical facilities. No map or sum establishes comprehensive
coverage, current ownership, legal operating status or a nationwide emissions total.

## Reconstruct 2023 generation

The municipal calculation pairs the 2023 submission's deduplicated annual disposal totals
with 57,993 waste component rows. It uses the reporting year's methane correction factor
(MCF) and methane fraction (F). For each material in disposal year x, multiply wet tonnes by
its weight share, degradable organic carbon fraction (DOC), dissimilated fraction (DOCf),
MCF, F and the molecular mass ratio 16/12. Call this methane potential P. Its contribution
to year T is

```text
T ≤ x    0
T > x    P × exp(−k × (T − x − 1)) × (1 − exp(−k))
```

The annual decay rate k has units of inverse years. The reader uses decimal arithmetic for
weights and potential, then sums the annual increments with a stable exponential difference.
A zero rate contributes zero. It never divides a duplicated disposal total across methods
or silently rescales material shares. A zero-tonne year needs no material composition.
A blank quantity cannot serve as a zero-tonne year.

Of the 1,125 municipal reporters in 2023, 200 lack a usable annual series and 87 more have
component shares that fail exact closure. For example, `hh:1000291` sums to 0.9999999 in 2018.
The remaining 838 have a numerical replay. Of those, 605 agree within 0.01 t and 802 agree
within 1% of the filing. The 1% screen is a research diagnostic, with exact agreement
required for a zero reference. It supplies no regulatory tolerance or calibration guarantee.

* The 36 larger discrepancies stay visible. At `hh:1007274`, compare 211,119.82 t rebuilt
  with 18,787.44 t filed. Inspect source revisions before attributing a cause.
* A further 58 close matches have negative design capacity minus cumulative disposal.
  The **Negative balance** filter also includes nine cases excluded earlier in the checks.
* At 744 records, the study shows 2024–2053 sensitivities assuming no receipts after 2023.
  It applies 0.75, 1 or 1.25 times each rate from placement onward. Older, faster-decaying
  material may generate less gas later. The paths are scenarios with no assigned probabilities.
  Current operations, future composition, moisture changes and gas system performance remain unknown.

Select a year to see each disposal decade's contribution at the filed rate. Expand the
material table to find which waste types drive it. At Grand Prairie the 2024 value is
7,589.31 t CH₄. Holding collection at 65% throughout gives 89,987.43 t collected over 30 years.
Changing to 80% in 2030 adds 14,541.88 t under these assumptions. The collection slider
only partitions modeled generation. Uncollected gas still requires evidence on oxidation,
transport and storage. Collected gas still requires a mass balance through flares, power
generation or upgrading before attributing benefits.

## Test a past projection

Expand **2020 closed landfills**. The selection uses the 186 HH records marked closed in
their 2020 submission. The calculation reads disposal years, composition, site coefficients,
receiving dates, capacity and modeled generation from that submission alone. It preserves
undated blank row references, requires every operating year and rejects nonzero disposal
outside the reported operating window. Repeated identical totals count once. Later values
cannot select parameters or change a projection.

| Step | Count |
|---|---:|
| Marked closed in 2020 | 186 |
| Withheld for incomplete years, conflicting dates or weights | 26, 1 and 1 |
| Withheld for disagreement over 1% with 2020 generation | 12 |
| Withheld by the capacity check | 55 |
| Projections for 2021, 2022 and 2023 | 91 |
| Missing at least one later modeled value | 5 |
| Scored over all three years | 86 |

Compute absolute error against each later reported generation value. Average the three
errors per record, then give each record equal weight. Holding 2020 generation constant
gave 401.79 t CH₄ average annual absolute error. Decay gave 88.00 t and improved on the
flat baseline at 84 of 86 scored records. Use **Where decay did worse** for
`hh:1001595` and `hh:1006107`. **Unscored records** includes every exclusion.

This is a retrospective comparison using one archived release that can contain revisions.
Similar equations in later filings can produce close agreement. The comparison supplies
no independent measurement of methane, no proof of what was public in 2020 and no
probabilistic calibration score. The exclusions may select unusually consistent sites.

## Test pressure equalization

The separate FrankenSim experiment starts a 1 m³ header at 99,325 Pa and a sealed 20 m³
reservoir at 101,325 Pa. Both begin at 293.15 K. A passive tracer marks reservoir gas.
Both volumes use one ideal gas with specific gas constant 287 J/(kg K) and heat capacity
ratio 1.4. After suction stops, a linear restriction passes mass proportional to the
pressure difference. No heat enters from outside. The tracer is a mass fraction of incoming
gas. It represents neither measured air intrusion nor actual methane concentration.

| Conductance, g/s/MPa | Remaining pressure difference after 120 s |
|---:|---:|
| 50 | 952.32 Pa |
| 200 | 102.84 Pa |
| 600 | 0.27 Pa |

The pinned external executable validates each scene and runs it twice at 0.25 s steps.
The reader checks identical output bytes, scene identity, ideal gas states, mass, energy,
tracer conservation and one-second mass increments against endpoint rates. The atlas
stores all 121 samples per run. No site geometry, well spacing, blower curve or pressure
reading determines these assumed conductances. Do not use them to set operating limits.

## Build and inspect

Continue in the [atlas build session](us-waste-twin.md#reproduce-the-edition) after preparing
the national inventory and [pinned solver](landfill-physics.md#build-the-terrain-study).
Use a fresh private output directory. The build reads the original T1 archive locally and
executes FrankenSim as a separate process. It needs no network.

```bash
gas=tools/decision_checks/methane.py
python3 -I -B "$gas" build --national "$out/rcra.json" \
  --national-pin "$(jq -er .pin "$out/rcra.receipt")" \
  --as-of "$(jq -er .known_from "$out/rcra.receipt")" \
  --binary "$solver" --scenes "$out/gas-scenes" --out "$out/methane.json" \
  | tee "$out/methane.receipt"
```

Next [build the national terrain study](national-terrain.md#build-and-replay), then
[publish the full edition](us-waste-twin.md#add-terrain-and-verify-inputs).
The following examples use that publication receipt, a Chrome installation and Playwright
for Python. The inspection command itself needs only Python and the local study.
Adding `--original-rows` also requires the retained WARC. It resolves citations against
the archive, checks page identity, subpart, reporter and year, then returns the source rows.

```bash
release=$(jq -er .release "$out/edition.receipt")
edition=$(python3 -I -B tools/decision_checks/atlas_release.py verify --expect "$release")
study=(--study data/atlas/current/methane.json --pin "$(echo "$edition" | jq -er .views.methane.pin)"
       --as-of "$(echo "$edition" | jq -er .views.methane.known_from)")
python3 -I -B "$gas" inspect "${study[@]}" --id hh:1000090 --year 2023 --original-rows \
  | jq '{id, filing, generation: .replay.rebuilt, rows: (.original_rows | length)}'
python3 -I -B "$gas" inspect "${study[@]}" --id hh:1000370 --year 2020 --original-rows \
  | jq '{id, predictions: .trial.predicted, errors: .trial.mae, rows: (.original_rows | length)}'
FWASTE_E2E_RUN_ID="gas-$(date -u +%Y%m%dT%H%M%SZ)" python3 -I -B tests/e2e/harness.py step \
  --gate GATE-LFG-04 --bead BD-085b --step methane-browser --timeout 160 -- \
  python3 -I -B tests/e2e/bd-140/methane.py --expect "$release"
```

The [browser replay](../tests/e2e/bd-140/methane.py) recomputes the 838 annual replays,
66,960 future values and 273 retrospective values from changes in remaining potential.
It checks both viewport sizes, cross-program IDs, reported zeros, missing values,
the national map round trip and the pressure traces offline. This is a software check.
BD-085 and BD-085b still need independent gate evidence, including calibration,
the value of delayed meter information, process limits and verified gas disposition.
