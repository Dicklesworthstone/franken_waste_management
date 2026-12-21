# Municipal landfill airspace history

Open **Airspace history** from `data/atlas/current/index.html` or from an HH record
on the [national map](us-waste-twin.md). Start at **City of Grand Prairie Landfill**
(`hh:1000090`) and switch between 2022 and 2023. Choose a bar to see the disposal year,
the preceding filing’s value and the EPA page and row. Drag to orbit, select **Section**
for a side view or **Separate layers** to see the cover between placements. **True
proportions** disables vertical exaggeration. Turn spacing off to see the modeled thickness.

Three questions have different answers.

* **How much waste did a filing report?** The mass account uses wet metric tons.
* **How much volume might those placements occupy?** The interactive layers use a
  common, assumed density, cover ratio and age response. The square has the reported
  waste surface area. Its outline, vertical profile and internal layers are illustrative.
* **Can another load be accepted?** These observations cannot establish permitted
  airspace, available cells, current operations or authority to accept waste. No
  modeled settlement becomes available capacity.

For measured surrounding elevation use [US terrain](national-terrain.md).
For mapped Massachusetts areas see [3D terrain](landfill-physics.md). Neither supplies
the bottom of a liner, the approved final grades or repeated waste surface surveys.

## Reading the retained release

The atlas contains 1,335 distinct US municipal reporter IDs across 2010–2023. It
preserves reporting years separately from placement years and archive capture time.
A 2023 filing can restate disposal from 1978. The retained archive may include
amendments, so the comparison cannot recover an earlier public information set.
The combined national input first qualifies at `2026-12-20T22:19:53Z` in this edition.

| Evidence | Count | Interpretation |
|---|---:|---|
| HH filings | 16,444 | One municipal program ID in one reporting year |
| Historical + annual disposal rows | 689,312 + 116,619 | All source rows remain addressable, including 2,737 undated rows with blank mass |
| Cover rows | 26,341 | Type and any reported area. Neither provides volume or thickness. |
| Contiguous submitted histories | 12,743 | Through the filing year with an annual total. Only 12,258 begin at the stated first acceptance year. |
| Signed mass differences | 12,739 | Four histories lack design capacity. The 806 negative results stay signed. |
| Layer models | 12,738 | Five otherwise supported submissions lack positive area. Geometry is withheld for 3,706 filings overall. |
| Comparable adjacent pairs | 11,494 | Same first placement year and supported balances. In 2,061 pairs at least one earlier amount changed. In 267 the balance crossed between negative and nonnegative. |

The [reader](../tools/decision_checks/airspace.py) checks four complete EPA tables,
compares each filing with the national index and reconciles every supported 2023
sum with the existing disposal calculation. [40 CFR 98.346(a) and (f)](https://www.law.cornell.edu/cfr/text/40/98.346)
define the capacity, disposal mass and area fields. Each placement year contributes
one facility total even if several methods repeat it. Identical decimal amounts at
different scales agree. Conflicts, blanks, missing years, future placements and
missing same-year annual rows withhold the sum. A zero remains a measured input.
Issue counts can overlap. A missing opening year or different starting year limits
the interpretation to the submitted span.

`cohorts` entries store placement year, decimal tons and source positions. An
absolute position is a one-based offset in its table. Negative selects
`hh_hist_yr_waste_qty`, positive selects `hh_ann_waste_disposal_qty`. The sign
never applies to the tonnage. Each 10,000-row page has its own response digest,
capture date, WARC ID and URL. The inspection command below resolves the original
rows including the method fields.

## Changes in the reported balance

Let `B = C − Σm` for reported design mass C and submitted annual totals m. Hold the
first disposal year fixed and compare adjacent reporting years.

```text
change in B = change in C − current-year disposal − revisions to prior disposal
```

Grand Prairie’s 2023 submission shows 10,768,174 t of design capacity and
5,259,537 t of disposal from 1978 onward. Its signed difference fell from
5,731,324 to 5,508,637 t. Current disposal explains all 222,687 t of that change.
For a counterexample, open `hh:1005384` in 2018. The submission revised 51 earlier
years downward by a combined 2.961 billion t and increased reported design by
2.517 million t. Investigate the cited years and units before interpreting the change.
The study preserves the outlier without inferring an excavation or correcting the source.

Under **National evidence**, compare two one-year rules. The carry rule subtracts
the earlier filing’s last annual disposal from its balance. The flat rule holds that
balance constant. In the 910 comparable pairs ending in 2023, carry was closer
795 times. Median absolute errors were 27,202 t and 250,650 t respectively.
Mean absolute errors were much larger at 987,483 t and 1,218,046 t. The retrospective
screen measures disagreement with later filings, including revisions and changes in
design. It excludes noncomparable pairs and cannot validate an airspace forecast.

## Check the second EPA program

Use the dated rows below the model. The retained [September 2024 LMOP workbook](https://www.epa.gov/system/files/documents/2024-09/landfilllmopdata.xlsx)
identifies short tons in **Field Descriptions**, rows 24, 25 and 27. Its rows 22–23
allow maximum or average depth. No automatic match to a particular HH surface year
or mean thickness is justified. For mass use the [NIST conversion](https://www.nist.gov/system/files/documents/2025/12/23/2026_NIST_HB133_AppendixE-20251222.pdf)
of 0.90718474 metric tons per short ton. Compare the listing’s waste in place with
the same-year HH submitted sum, and intake with the HH annual amount for its own
date. The gap is converted LMOP minus HH. Missing dates stay unresolved.

Across all filing years 1,326 HH IDs have one LMOP candidate, eight have none and
`hh:1007615` has two. Both candidates are visible and neither enters the aggregate
comparison. Restricting to 2023 still gives 1,119 unique matches among 1,125
reporters. The wider panel leaves the 1,120 identity target unmet.

| Unique links with both dated amounts | Pairs | LMOP higher / lower / equal | Median absolute gap |
|---|---:|---:|---:|
| Waste in place | 997 | 850 / 147 / 0 | 1,172.92 t |
| Annual intake | 996 | 825 / 165 / 6 | 38.57 t |

A pattern found after inspecting this release suggests possible reuse. Of the
positive HH amounts, 801 of 997 stock comparisons and 827 of 990 intake comparisons
match `1.1025 × HH` within half a short ton. At Grand Prairie, `5,036,850 × 1.1025`
rounds to the 2022 listing’s 5,553,127 short tons. Exact unit conversion still leaves
a positive 862.07 t gap. This diagnostic cannot establish how either program produced
the numbers. Treat matching values cautiously when looking for independent confirmation.

## Physical assumptions and checks

Every placement enters at midyear. For mass m, placement density ρ, retained
cover fraction c, ultimate waste strain s and normalized age response R, the
scenario uses the following quantities.

```text
compacted waste        V = m / ρ
cover                      c V
modeled settlement         s V R(age)
occupied volume            V (1 + c − s R(age))
equivalent depth           sum of occupied volumes / reported waste surface area
```

The controls allow 0.30–1.50 t/m³ density, 0–50% cover and 0–50% strain.
These are scenario controls, with no probabilities assigned. The initial values
are 0.80 t/m³, 12% and 15% with an eight-year time scale. For Grand Prairie the
modeled 2023 volume is 6,654,886 m³, or 14.73 m equivalent depth. Compared with
2022, the new layer contributes 310,482 m³ and older waste loses 32,621 m³.
There is no historical revision. The net gain is 277,860 m³ before display rounding.
Both years use the same assumptions. Historical changes use the revised age, so
the interaction of age and restatement enters once. A change in the reported area
can change depth without changing modeled volume.

[FrankenSim](https://github.com/Dicklesworthstone/frankensim) runs as a separate
pinned process. A 1 m spring extension relaxes against a mass and damper. With
one simulation second representing a scenario year, each time scale τ of 2, 8 or
30 uses mass 0.04τ² kg, damping τ N·s/m and stiffness 1 N/m. This normalized response
is an assumption about time dependence. The experiment supplies no geotechnical
parameters for a particular site. Decomposition, stress transfer, lift sequence,
water content, differential settlement and changing cover conditions need separate
evidence.

The builder validates three unit-bearing v1 scenes, runs each twice and compares
the bytes. Each run advances 7,500 steps of 0.02 s and supplies 301 half-second
samples. With roots `a,b = (1 ± √0.84)/(0.08τ)`, the analytical displacement is
`1 − (b exp(−a t) − a exp(−b t))/(b − a)`. All samples must agree within 0.000005
and the energy residual must be below 10⁻¹⁰ J. The browser uses
[FrankenThreeD](https://github.com/Dicklesworthstone/franken_threed) WebAssembly
to solve each layer’s transform. The sum of transformed box volumes, after undoing
the display scale, must reproduce the account. No download is needed in the browser.

**Why a survey alone cannot explain settlement** uses two fictional cases.
The first three periods give the same net surface gains with two different
cover and settlement fractions. The survey sensitivities are proportional to
`[1, −1]`, rank one. Under uniform settlement over 2,000 m² a monument adds a
second direction, proportional to `[0, 1]`. Select 18 and 22 cm in the last two
periods to isolate case A, 36 and 44 cm for B, or 18 and 44 cm to reject both
at ±2 cm. This two-parameter exercise cannot identify settlement at an actual
facility. That requires dated zone surveys, a stable reference, cover logs,
monuments, inactive controls and independent checks of density and method bias.
The study does not infer permitted cell geometry, refill authorization, or
a survey-based airspace utilization factor.

## Build and inspect

Continue in the [atlas build session](us-waste-twin.md#reproduce-the-edition) with
the retained EPA archive, national inventory, [external solver](landfill-physics.md#build-the-terrain-study)
and a fresh private output directory. No network access is required.

```bash
air=tools/decision_checks/airspace.py
python3 -I -B "$air" build --national "$out/rcra.json" \
  --national-pin "$(jq -er .pin "$out/rcra.receipt")" \
  --as-of "$(jq -er .known_from "$out/rcra.receipt")" \
  --binary "$solver" --scenes "$out/airspace-scenes" --out "$out/airspace.json" \
  | tee "$out/airspace.receipt"
```

[Publish and verify the full edition](us-waste-twin.md#add-terrain-and-verify-inputs)
before using the commands below. Retain the publication receipt separately.
Only `data/atlas/current/index.html` is the entry point. Reload open tabs after
a change. Prior editions are immutable snapshots. Verification with a previous
edition’s digest must fail after a switch.

```bash
release=$(jq -er .release "$out/edition.receipt")
edition=$(python3 -I -B tools/decision_checks/atlas_release.py verify --expect "$release")
study=(--study data/atlas/current/airspace.json --pin "$(echo "$edition" | jq -er .views.airspace.pin)"
       --as-of "$(echo "$edition" | jq -er .views.airspace.known_from)")
python3 -I -B "$air" inspect "${study[@]}" --id hh:1000090 --year 2023 --original-rows
python3 -I -B "$air" inspect "${study[@]}" --id hh:1005384 --year 2018 \
  --density 0.95 --cover 0.08 --strain 0.2 --tau 30
FWASTE_E2E_RUN_ID="air-$(date -u +%Y%m%dT%H%M%SZ)" python3 -I -B tests/e2e/harness.py step \
  --gate GATE-AIR-03 --bead BD-081 --step airspace-browser --timeout 650 -- \
  python3 -I -B tests/e2e/bd-140/airspace.py --expect "$release" --all
```

`--original-rows` needs the local HH WARC. It returns the selected HH filing,
cover and disposal rows. The listing candidates carry workbook row references.
The [Chrome replay](../tests/e2e/bd-140/airspace.py) requires Playwright and checks
the source positions, exact mass totals, both screen widths, program links, synthetic
monument choices and the annual volume calculations. Keep the logs and data local.
These checks inform [BD-080](../planning/beads_gen/desc/BD-080.md) and
[BD-081](../planning/beads_gen/desc/BD-081.md). Independent gate evidence remains open.
