RESULT_STATUS: MATERIAL_INCREMENT

# P02-SB-landfill-identification — Statistical / Bayesian, with focused reproduction (PU-2)

Run `.mor/run-20261130T2200Z/`. Pass started 2026-11-30T21:44:17Z. Reproduction finished about 22:07Z on the system
clock, inside the 90-minute cap. Downloads total 33.9 MB on disk (cap 200 MB). Every URL below was accessed on
2026-11-30.

## WHAT I CHECKED

**Read:**
- `planning/mor/MO-MOR-PASSES.md`;
- `MOR_CASE.md` (all parts);
- `planning/research/R3_public_data_sources_landfills_us_canada.md` (all of it, especially §2.1, §3, §5.2–5.3 and
  §8.1).

**Not read:**
- other raw outputs;
- `planning/brenner/**`. Falsifier F3 in `planning/brenner/intake/question_of_record.md` is outside the permitted
  read set, so I state the numbers any capacity falsifier would need and do not adjudicate F3.

**Downloads** (all untrusted) went to `$TMPDIR/fwaste_mor/P02/data/`. The lead directed this path;
the marching order's template would be `.../P02-SB-landfill-identification/data/`. SHA-256 for every file is in
`repro/P02-SB-landfill-identification/download_manifest_sha256.txt`.

| Source | Endpoint (R3 URL) | Result |
|---|---|---|
| GHGRP HH (RY2023 submission) | `https://data.epa.gov/efservice/hh_landfill_info/reporting_year/2023/CSV`; `hh_hist_yr_waste_qty/reporting_year/2023/ROWS/a:b/CSV` (4 pages); `hh_ann_waste_disposal_qty/reporting_year/2023/...`; `pub_dim_facility/state/{TX,CA}/year/2023/CSV`; `pub_dim_facility/year/2023/ROWS/...` | OK. Row counts match R3/E202 exactly: 1,125; 32,877; 13,146. |
| FRS program IDs (TX crosswalk) | `https://data.epa.gov/efservice/frs_program_facility/registry_id/<id>/JSON`, one call per TX HH `frs_id` | 98 calls. One HTTP 500 (`INTERNAL SERVER ERROR`, GHGRP facility 1007852). Its fallback is the R3 spatial grade-B rule. The schema-qualified form `frs.frs_program_facility/...` returns HTTP 500 "query could not be parsed"; the unqualified table name works. |
| TCEQ AS-187/25 (FY2024 = 2023-09-01..2024-08-31) | `https://www.tceq.texas.gov/downloads/permitting/waste-permits/publications/as-187-25-english.pdf` (129 pp) | OK. 206 landfill rows parsed. Totals reconcile with AS-187 Table 5: 41,321,490 vs 41,321,494 tons disposed; 2,126.07 M vs 2,126.07 M remaining tons. |
| TCEQ facility list | `https://www.tceq.texas.gov/assets/public/permitting/waste/msw/msw-facilities-texas.xls` | OK. 1,526 rows: permit, RN, 2-dp lat/long. |
| CalRecycle SWIS | `https://www2.calrecycle.ca.gov/SolidWaste/Site/SiteActivityExports?format=3`, plus `SitesExports`, `SiteOperatorsExports`, `SiteOwnersExports` (`format=3`, tab-delimited). These endpoints come from the JavaScript on R3's DataExport page. | OK. UTF-16LE, no BOM. All 3,217 activity rows are 54 columns wide, so R3's "header shift after ZIP Code" is a CSV-format issue the TXT export avoids. |

**Scripts** are in `.mor/run-20261130T2200Z/repro/P02-SB-landfill-identification/`. All are stdlib Python run as
`python3 -I`, except `xls_dump.py`, which runs as `uv run --no-project --with xlrd==2.0.1 python -I` from a non-data
directory. Run order:
1. `01_ghgrp_sites.py` → `ghgrp_sites_TX_CA.csv`, `ghgrp_national_summary.txt`.
2. `02_frs_tx.py` → `frs_tx_programs.csv`.
3. `xls_dump.py` + `03_tx_as187.py` → `tx_as187_fy2024_landfills.csv`.
4. `04_ca_swis.py` → `ca_swis_disposal_activities.csv`.
5. `05_join_compare.py` → `tx_joined.csv`, `ca_joined.csv`, `summary.json`.
6. `06_diagnostics.py` → `diagnostics.txt`.
7. `07_coverage_owner.py` → `coverage_owner.txt`, `ca_owner_operator_check.csv`.

Every script takes `DATA_DIR OUT_DIR` (or the input file paths) as arguments.

**Method (as run):**
- **GHGRP remaining.** `landfill_capacity` (metric t) minus cumulative disposal. Cumulative = Σ `hh_hist_yr_waste_qty`
  (pre-reporting years) + Σ `hh_ann_waste_disposal_qty` (2010–2023). Both are deduplicated to one total per (facility,
  year) and moved to the state figure's as-of date using the GHGRP annual series (2023 rate extrapolated after
  2023). For TX the as-of date is 2024-08-31.
- **TX comparison.** GHGRP remaining is converted to short tons (×1/0.90718474, E501) and compared with TCEQ "Rem
  Tons". TCEQ Rem Tons = Rem Yds × site-reported Rate (lb/cy) / 2000, which I verified row by row; 193 of 206 rows
  agree within 2 t, and the misses are monofills.
- **CA comparison.** SWIS publishes cy and no density. So the primary metric is density-free: the ratio of fraction
  remaining, `(G_rem/G_cap)/(S_rem_cy/S_maxpermit_cy)`. Density-dependent ratios are given at 1,000/1,200/1,400 lb/cy
  as a sensitivity.
- **Join grades (R3 §5.2).**
  - TX A: `frs_id` → FRS `TX-TCEQ ACR` RN → TCEQ list RN → permit → AS-187 row. The TCEQ list lookup falls back to
    the base permit number when amendment letters differ; this is still a TX-internal key.
  - CA A: GHGRP `frs_id` = SWIS "EPA Federal RegistryID".
  - B (both states): ≤ 1.0 km plus a shared distinctive name token.
  - Tier R is a sensitivity only and is **excluded** from all headline statistics: ≤ 25 km plus a strong name match.
- **Analysis sets.** Open GHGRP sites joined at A/B, excluding any state permit or SWIS site claimed by two GHGRP IDs.
- **Statistics.** Medians carry a percentile bootstrap 95% interval (2,000 resamples, seed 20261130).

## REPRODUCTION RESULTS (headline table)

| Quantity (grade A/B, open sites) | Texas (TCEQ AS-187 FY2024) | California (SWIS live) |
|---|---|---|
| GHGRP HH facilities in state (open) | 98 (81) | 93 (70) |
| Joined open sites at A / B | 38 / 20 (4 dropped: permit shared by 2 GHGRP IDs) | 26 / 31 |
| **n in analysis set** | **54** | **57** (43 with SWIS date ≥ 2020) |
| Remaining-capacity ratio GHGRP/state: median [boot 95%] | **1.015 [0.889, 1.140]** (short tons) | **1.085 [0.926, 1.158]** (fraction-remaining ratio) |
| IQR | 0.711 – 1.289 | 0.792 – 1.276 |
| p10 / p90 | 0.434 / 1.727 | 0.533 / 1.784 |
| Share within ±10% / ±25% / ×2 | 21% / 44% / 85% | 23% / 49% / 83% |
| Negative GHGRP remaining in set | 2 | 0 |
| Same, MO-literal method (hist table only): median, IQR, p90 | 1.259, 1.042–1.995, 3.72 | n/a |
| Annual tons GHGRP CY2023 / TCEQ FY2024: median [95%], IQR, p10/p90 | 0.992 [0.957, 1.069], 0.915–1.139, 0.841/1.317; 81% within ±25% | not run (needs RDRS) |
| Years-of-life Δ, GHGRP est. closure yr − state: median [95%], IQR, p10/p90, \|Δ\| p90 | TX Rem Yrs: −0.67 [−2.67, 0.83]; −6.0 / +3.7; −48.4 / +15.7; 62.7 yr | SWIS est. cease yr: +1.0 [0, 6]; 0 / +18; −8 / +34.8; 34.8 yr |
| Years-of-life Δ, GHGRP rem ÷ 2023 rate − state: median, IQR, \|Δ\| p90 | −0.26; −11.7 / +15.8; 84.2 yr | +8.9 [4.1, 12.6]; −1.6 / +19.9; 55.2 yr |
| Capacity-envelope ratio GHGRP_cap/(state_rem + GHGRP_cum) | median 1.011, IQR 0.861–1.111, p10 0.676, p90 1.310 | implied design density GHGRP_cap_t / SWIS_max_cy: median 1,421 lb/cy, IQR 1,134–1,607 |
| Spearman(\|log2 ratio\|, state fraction remaining) | −0.464 (n=52) | −0.554 (n=57) |
| Relaxed tier R (sensitivity, excluded above) | n=14; median 0.82, p10 −0.66 | n=13 joined |

Sources: `summary.json`, `diagnostics.txt`, `coverage_owner.txt` in the repro directory.

## UNIT AND BASIS TRAPS ENCOUNTERED (each observed in this run)

1. **Pre-reporting history only.** `hh_hist_yr_waste_qty` holds only years before each facility's first reporting
   year (max year ≤ 2022, mostly ≤ 2009). Years 2010–2023 exist only in `hh_ann_waste_disposal_qty`, with zero
   overlap across facilities. Nationally, 2010–2023 is a median 38% of cumulative disposal (IQR 25–50%). The
   hist-only method inflates remaining capacity: TX median ratio 1.26 vs 1.01.
2. **Repeated totals.** Both tables repeat the facility-year total on every method row: 344 duplicate hist keys and
   29 duplicate annual keys, all with identical totals. A plain `SUM` double-counts.
3. **Capacity below cumulative disposal.** Nationally, 123 of 1,125 HH facilities (10.9%) report capacity below
   their own cumulative disposal through 2023; 9 of these are open TX/CA sites. Examples:
   - Edinburg (TX): cap 9.22 Mt vs cum 13.6 Mt, while TCEQ shows 79 years left;
   - DFW RDF: 32.7 vs 65.9 Mt;
   - Calabasas: 2.83 vs 26.5 Mt, a factor of about 9.4.
   This reads as stale design capacity after expansions, or entry errors (HYPOTHESIS; cause unchecked).
4. **Short vs metric tons.** TX tons are short tons; GHGRP is metric t. Left uncorrected this is a 10.2% bias.
5. **Density is a site parameter, not a constant.**
   - TX reported rates for 151 Type I/IAE landfills: median 1,122 lb/cy, IQR 800–1,462, p10 675, p90 1,661,
     min 10, max 2,100.
   - Large GHGRP-joined sites: median 1,455.
   - A fixed 1,200 lb/cy gives a median GHGRP/TX cy ratio of 1.20.
   - CA medians shift from 1.40 to 1.16 to 1.00 as the assumed density moves from 1,000 to 1,200 to 1,400 lb/cy.
6. **State-side errors.**
   - TCEQ Whispering Pines: Rate = 70 lb/cy (implausible), so state Rem Tons is about 20× too low against GHGRP.
   - TCEQ list: 4 rows at (0, 0); coordinates rounded to 2 dp; 9 permits differ from AS-187 only by amendment letter.
   - SWIS: one site with remaining > max permitted (Redwood, figure dated 2008); 7 active rows whose "Capacity UoM" is
     a rate (t/yr, t/day, cy/day, cy/yr).
7. **Temporal mismatch.**
   - TX is a fiscal year (Sep–Aug); GHGRP is a calendar year (8-month offset, corrected).
   - SWIS remaining-capacity dates run 1991–2026; among active rows with a dated figure, only 87 of 134 are dated
     ≥ 2020.
     After date alignment, CA error shows no correlation with the figure's age (Spearman 0.04, n=57).
8. **Unit vs site.** SWIS records capacity per permitted activity (e.g. "CWMI KHF MSW Landfill B-19": 4.2 M cy).
   GHGRP records the whole facility, giving an implied design density of 8,688 lb/cy. GHGRP closure years run past
   2200 for 8 of 151 open TX/CA sites (R3 §5.3 item 7).
9. **Identity traps.**
   - FRS holds several registry IDs per physical site: 29 of 31 CA grade-B pairs carry **different** FRS IDs on the
     two sides.
   - Only 45 of 81 open TX HH sites have a `TX-TCEQ ACR` RN in FRS, and only 38 of those RNs reach an AS-187 permit.
   - Name-matched TX pairs sit 1–19 km apart.

## CANDIDATE CLAIMS

### P02-SB-landfill-identification-C01
- **Type:** observation
- **Statement:** GHGRP `hh_hist_yr_waste_qty` does not contain disposal for reporting years. Cumulative waste
  in place through year Y must be the union of the hist (pre-reporting) and `hh_ann_waste_disposal_qty` (2010..Y)
  series, deduplicated per (facility, year). "Design capacity minus cumulative from `hh_hist_yr_waste_qty`" alone
  overstates remaining capacity: TX median GHGRP/state ratio 1.26 (boot 95% 1.19–1.57; p90 3.72) against 1.01 with
  the union.
- **Scope:** GHGRP HH RY2023 submission tables on Envirofacts, all 1,125 facilities; the bias figure covers the TX
  A/B set (n=54).
- **Evidence:** repro `01_ghgrp_sites.py`, `ghgrp_national_summary.txt`, `summary.json`. R3 §2.1 describes hist as
  "back to the opening year", which is true but incomplete. E202.
- **Inference:** the year ranges never overlap (0 facilities), and the hist maximum year falls before the annual
  minimum. The 2010–2023 share of cumulative disposal is a median 0.38.
- **Assumptions:** none beyond the tables' own facility-year keys.
- **Alternative/defeater check:**
  - Could hist duplicate the annual years in other RY submissions? I checked RY2023 only; earlier-RY hist tables
    were not pulled.
  - Could the 2010–2023 values sit in hist under another year key? 7 rows have a blank year; they are too few to
    matter.
  - NONE_IDENTIFIED_AFTER_BOUNDED_CHECK.
- **Reversal:** a facility-year present in both tables with different totals, or EPA documentation stating that hist
  includes reporting years.
- **Materiality:** high. This is the mirror and ingest spec for the twin's waste-in-place and remaining-airspace
  pipeline, and the plan's GHGRP-rescission mirror (R3 §8.1). A literal implementation is biased by about +26% at
  the median.
- **Uncertainty basis:** direct table structure; low uncertainty.

### P02-SB-landfill-identification-C02
- **Type:** observation (statistical)
- **Statement:** For large Texas landfills that report to GHGRP and join at grade A/B (n=54), GHGRP-derived
  remaining capacity shows no detectable central bias against TCEQ's reported remaining tons. Median ratio 1.015
  (boot 95% 0.89–1.14). Site-level scatter is wide:
  - IQR 0.71–1.29;
  - p10 0.43, p90 1.73;
  - 44% within ±25%; 85% within ×2;
  - 2 of 54 sites have negative GHGRP remaining.
- **Scope:** as of 2024-08-31; open TX HH facilities; TCEQ Type I/IAE permits with ≥ 1 permit per GHGRP ID; short
  tons. "Remaining" = TCEQ's permitted remaining (cy) × site-reported rate, against GHGRP design capacity minus
  cumulative.
- **Evidence:** `tx_joined.csv`, `summary.json` (TX `ratio_rem`, `ratio_rem_bands`); AS-187/25 pp. 37ff; TCEQ list XLS.
- **Inference:** under the error decomposition (C04), an 80% admissible interval for a site's true state-reported
  remaining, given only the GHGRP estimate G, is roughly [G/1.73, G/0.43] = [0.58G, 2.3G], conditional on the site
  looking like this joined set.
- **Assumptions:**
  - TCEQ figures are not ground truth, so this measures **disagreement**, not GHGRP error (C09).
  - The as-of shift uses the GHGRP 2023 rate.
- **Alternative/defeater check:**
  - Join errors could inflate the scatter. B pairs are ≤ 1 km plus a name token. The R tier (looser) is wider:
    median 0.82, p10 negative. So looser joins add error; strict A/B is not obviously contaminated.
  - An earlier pass without the base-permit fallback (n=51) gave the same picture: median 1.0175, IQR 0.73–1.28.
  - Multi-permit aggregation: `ratio_rem_allpermits` is identical to the Type-I-only ratio.
- **Reversal:** a larger join (polygon-based B, or a TCEQ permit-number crosswalk) whose IQR falls outside
  0.7–1.3, or a central bias outside 0.89–1.14.
- **Materiality:** high. This sets the twin card's admissible-set width for GHGRP-only sites and the A/B/C grades.
  A point value presented as a site fact is the owner's loss-function error (2).
- **Uncertainty basis:** n=54 with a bootstrap interval on the median; tails are under-sampled, so treat p10/p90 as
  ±0.1 to ±0.3.

### P02-SB-landfill-identification-C03
- **Type:** observation (statistical replication across a different state basis)
- **Statement:** California, using a density-free fraction-remaining comparison (n=57), shows a similar picture to
  TX. Median 1.085 (boot 95% 0.93–1.16), IQR 0.79–1.28, p10 0.53, p90 1.78, 49% within ±25%. Restricting to SWIS
  figures dated ≥ 2020 (n=43) changes little: median 1.09, IQR 0.79–1.27.
- **Scope:** open CA HH sites joined to active SWIS Disposal activities with remaining capacity in cubic yards. SWIS
  live export 2026-11-30, with remaining-capacity dates 2001–2026.
- **Evidence:** `ca_joined.csv`; `summary.json` (CA `ratio_frac*`).
- **Inference:** two states with different reporting conventions (TX tons via a site rate; CA cy against max
  permitted cy) give the same scatter, about ±30% IQR. Agreement on a median near 1 is consistent with an
  identification error that is mostly site-idiosyncratic rather than a state-wide bias.
- **Assumptions:** GHGRP "design capacity" and SWIS "max permitted capacity" bound the same envelope. This fails at
  some sites (KHF B-19; Sycamore and Forward show implied design densities of 563–597 lb/cy, consistent with
  GHGRP's envelope being older or smaller than the current SWIS permit; HYPOTHESIS).
- **Alternative/defeater check:**
  - In absolute (cy) terms the comparison depends on an assumed density: medians 1.40 / 1.16 / 1.00 at
    1,000 / 1,200 / 1,400 lb/cy (see C07). I therefore did not report a density-based CA ratio as primary.
  - Only 26 of 57 pairs are FRS grade A; 31 are B. A/B mixing is unexamined at this n.
- **Reversal:** a CA analysis on RDRS-derived disposal plus SWIS snapshots giving IQR outside 0.75–1.35.
- **Materiality:** medium–high. A cross-state replication makes C02 less likely to be a TX artefact.
- **Uncertainty basis:** n=57; heterogeneous SWIS dates; bootstrap on the median.

### P02-SB-landfill-identification-C04
- **Type:** deductive + observation
- **Statement:** Most of the disagreement in remaining capacity is capacity-envelope disagreement, amplified by
  1/(fraction remaining). The envelope itself agrees much better: TX GHGRP_cap / (TCEQ_rem + GHGRP_cum) has median
  1.011, IQR 0.861–1.111. Relative error in remaining rises sharply for near-full sites:
  - Spearman(|log2 ratio|, fraction remaining) = −0.46 in TX (n=52) and −0.55 in CA (n=57);
  - TX median |log2 ratio| is 1.33 at < 30% remaining (n=10) vs 0.35 at ≥ 30% (n=44).
- **Scope:** TX and CA A/B sets.
- **Evidence:** `diagnostics.txt`. The algebra is rem = cap − cum, so δrem/rem = (δcap − δcum)/rem, which is
  (cap/rem)·(δcap/cap) when cumulative is well measured. C05 supports a well-measured cumulative.
- **Inference:**
  - The admissible set for remaining capacity should come from separate uncertainty on capacity (about ±12% IQR)
    and cumulative (small), not from a fixed ratio band.
  - Its width should scale with cap/rem.
  - "Negative remaining" is a diagnostic flag (an envelope not updated), not a value.
- **Assumptions:** state remaining reflects the currently permitted envelope.
- **Alternative/defeater check:** errors that scale with fraction remaining could come from the state side (rate
  errors). That would raise scatter in both directions and does not explain the near-full dependence. Bounded
  check: the Spearman sign is the same in both states.
- **Reversal:** larger samples in which relative error does not fall with fraction remaining.
- **Materiality:** high for the twin card's admissible-set design, and it says what the gym must vary (C13).
- **Uncertainty basis:** rank correlations at n ≈ 55; the near-full bin has only n=10.

### P02-SB-landfill-identification-C05
- **Type:** observation (statistical)
- **Statement:** Annual disposal tonnage is the best-identified per-site quantity for GHGRP reporters. GHGRP CY2023 /
  TCEQ FY2024 (short tons):
  - median 0.992 (boot 95% 0.957–1.069);
  - IQR 0.915–1.139; p10 0.84, p90 1.32;
  - 43% within ±10%, 81% within ±25%, 94% within ×2 (n=54).
  This holds despite an uncorrected 8-month period offset.
- **Scope:** TX A/B; 53 of 54 sites declared scales in 2023, so the method-flag effect (scales vs "OTHER") cannot be
  tested here. Nationally, 228 of 1,125 HH sites report no scales.
- **Evidence:** `summary.json` (`ratio_ann_*`).
- **Inference:** part of the IQR is the period mismatch and real year-on-year change. Same-period measurement error
  is plausibly below ±10% (HYPOTHESIS; test against TX FY2023 or CA RDRS calendar quarters).
- **Assumptions:** TCEQ "2024 Tons" means tons disposed in FY2024 (AS-187 key, p. 37).
- **Alternative/defeater check:** GHGRP and TCEQ could both derive from the same scale data, which makes the
  agreement unsurprising. That is likely, and it does not defeat the claim: the claim is identification from public
  data, not independent truth.
- **Reversal:** a same-period comparison with IQR wider than ±15%.
- **Materiality:** medium–high. Annual tons are A-grade for GHGRP sites and drive airspace consumption, gas and gym
  calibration.
- **Uncertainty basis:** n=54, one state, scales-only sites.

### P02-SB-landfill-identification-C06
- **Type:** observation (statistical)
- **Statement:** Remaining life is identified only coarsely, with heavy tails.
  - **TX** (GHGRP estimated closure year − as-of date − TCEQ Rem Yrs, n=54): median −0.7 yr (boot 95% −2.7 to +0.8),
    IQR −6.0 to +3.7, p10 −48, p90 +16, |Δ| p90 63 yr.
  - **CA** (GHGRP estimated closure year − SWIS estimated cease year, n=57): median +1, IQR 0 to +18, p90 +35.
  - **Rate-based life** (GHGRP remaining ÷ 2023 tons) is worse: TX IQR −11.7 to +15.8 with |Δ| p90 84 yr; CA median
    +8.9 yr (boot 95% 4.1–12.6).
- **Scope:** TX and CA A/B sets. Life here means years to closure as each source defines it.
- **Evidence:** `summary.json` (`dyrs_*`, `d_closure_yr`).
- **Inference:**
  - Self-reported closure years agree with state figures at the median because they are probably the same operator
    estimate (HYPOTHESIS).
  - Mechanical rate-based life inherits the C04 envelope error and a constant-rate assumption.
  - A twin should show life as an interval with tails; never as a point.
- **Assumptions:** none beyond the sources' own definitions. TCEQ Rem Yrs is "estimate provided in a facility's annual
  report based on permitted volume" (AS-187 p. 37).
- **Alternative/defeater check:** the CA closure-year gap could be closure dates driven by permit expiry vs
  airspace-driven dates. Not tested.
- **Reversal:** a larger multi-state join with |Δ| IQR inside ±3 yr.
- **Materiality:** medium. Life drives airspace-scarcity value (E123) and the gym's terminal marks.
- **Uncertainty basis:** n ≈ 55 per state; the tails rest on a handful of sites.

### P02-SB-landfill-identification-C07
- **Type:** observation
- **Statement:** Converting between mass and volume with a fixed density is a material error source.
  - **TX** reported waste-to-airspace rates for 151 Type I/IAE landfills span p10 675 to p90 1,661 lb/cy (median
    1,122). Large GHGRP-joined sites run denser (median 1,455). A fixed 1,200 lb/cy adds a +20% median bias.
  - **CA** implied remaining density (GHGRP t / SWIS cy): median 1,396 lb/cy, IQR 972–1,987. Only 47% of sites fall
    in 800–1,800.
- **Scope:** TX AS-187 FY2024 "Rate" (reported compaction, lb/cy) and the CA A/B set.
- **Evidence:** `summary.json` (`tx_rate_lb_cy_*`, `ratio_cy_at_*`, `implied_*_density`); E501, E211.
- **Inference:**
  - Density must be a site-level latent parameter with a prior.
  - The prior can be built from TX by type and size, partially pooled.
  - It may not be imported across states without a state-convention term: VA uses 1,000 lb/cy fixed (E211), and
    TX's "rate" may or may not include cover.
- **Assumptions:** the TX "Rate" is the operator's in-place utilisation factor; AS-187 does not say whether daily
  cover is included (UNK).
- **Alternative/defeater check:** the CA implied-density spread could be envelope error (C04) rather than density
  variation. It is likely a mix. The TX rate spread is a direct observation and is not affected.
- **Reversal:** none needed for the TX spread, which is directly observed.
- **Materiality:** high. This confirms E501 with data and fixes the units design.
- **Uncertainty basis:** direct observation (TX); CA is confounded with C04.

### P02-SB-landfill-identification-C08
- **Type:** observation
- **Statement:** The join, not the arithmetic, limits identification. R3's grade-A FRS keys are far weaker than its
  coverage counts suggest.
  - **TX.** The FRS → TCEQ RN chain yields grade A for 38 of 81 open HH sites. Strict grade B (≤ 1 km plus name) adds
    20. Another 15 open same-name pairs, including Atascocita, Tessman Road, Covel Gardens, Pinehill and DFW RDF, sit
    1.0–19 km apart and fail R3's B rule.
  - **CA.** GHGRP `frs_id` equals SWIS FRS ID for only 26 of 70 open HH sites. Of 31 grade-B pairs, 29 carry
    different FRS IDs on the two sides.
  - **Loose matching is unsafe.** At least 2 of 17 TX R-tier pairs were wrong (McKinney → a C&D permit; Fort Worth
    Regional → Fort Worth SE).
- **Scope:** TX and CA, 2026-11-30 data.
- **Evidence:** `tx_joined.csv`, `ca_joined.csv`, `diagnostics.txt`, `frs_tx_programs.csv`; R3 §5.2 (which reports
  that 114 of 139 SWIS sites carry FRS, not that the IDs agree).
- **Inference:** grade A needs more than "both sides carry an FRS ID"; it needs the same FRS ID or a program crosswalk.
  Landfills span kilometres, so point-distance B rules fail on 2-dp state coordinates. R3's polygon criterion
  (inside polygon) is needed, which means OSM (T4, sandbox) or permit drawings.
- **Assumptions:** the name-matched R pairs I treat as true are the same physical sites. This is from reading names;
  13 of 15 open TX R pairs look like the same site (unverified beyond names).
- **Alternative/defeater check:** GHGRP coordinates could be the problem. 42 LMOP–GHGRP pairs sit > 10 km apart (R3
  §5.2), so both sides contribute. The claim holds either way.
- **Reversal:** an FRS state file showing these sites share a registry ID under a different program acronym. I did
  not check `TX-TCEQ MSW`-type acronyms beyond `TX-TCEQ ACR`.
- **Materiality:** high. This bears on the A/B/C grade design and on the twin's coverage claims.
- **Uncertainty basis:** direct counts; small residual uncertainty about FRS program acronyms.

### P02-SB-landfill-identification-C09
- **Type:** observation
- **Statement:** The error estimates in C02–C07 are conditional on a biased sample and on state data that are not
  truth.
  - Joined TX sites are large: median FY2024 tons 298,644 st vs 9,039 st for the 93 unjoined Type I/IAE permits. The
    A/B join covers 68% of Type I tons (91% including tier R).
  - 53 of 54 joined sites use scales.
  - State figures carry their own gross errors: a TX rate of 70 lb/cy; SWIS remaining > permitted at 1 site; SWIS
    capacity units given as rates on 7 active rows; SWIS remaining-capacity dates back to 1991.
- **Scope:** TX and CA.
- **Evidence:** `summary.json` (TX `coverage`), `diagnostics.txt`, `04_ca_swis.py` output.
- **Inference:** a fit on joined sites says nothing about sites below the 25,000 t CO2e threshold, which are mostly
  small and public (E204). Any measurement model must put error terms on **both** sides.
- **Assumptions:** none.
- **Alternative/defeater check:** NONE_IDENTIFIED_AFTER_BOUNDED_CHECK. I compared the size distributions of joined
  and unjoined sites.
- **Reversal:** n/a (a scope statement).
- **Materiality:** high. This is the operator's characteristic overreach, and the twin must not inherit it.
- **Uncertainty basis:** direct counts.

### P02-SB-landfill-identification-C10
- **Type:** observation + forecast (conditional)
- **Statement:** Mapping each HH facility's state to R3 §3's classes shows how much the rescission would cost. If HH
  ends after RY2023 (E203), per-site capacity and tonnage lose their only free source for **≥ 12%** of HH-reported
  2023 disposal, and for **up to ~42%** if the unchecked states also publish nothing.
  - **R3 found no per-landfill capacity (PA, WA, OR, IN):** 105 facilities, 88 open, 39.9 Mt (12.1%). PA has 16.4 Mt;
    IN 12.0.
  - **States not checked:** 448 facilities, 97.3 Mt (29.5%). The largest are CO 8.8, AZ 8.4, TN 6.8, KY 6.1, SC 5.8,
    LA 5.6 and AL 5.2.
  - **States that publish per-landfill capacity:** 572 facilities, 193.2 Mt (58.5%).
  - Texas is the opposite case. Its state source already identifies more than GHGRP does: 151 Type I/IAE landfills
    (206 in all) against 81 open HH sites.
- **Scope:** RY2023 HH `total_waste_disposal_qty_ry` for 2023, all waste streams, metric t. State classes are R3's
  (E207); "UNK" means not checked, not "none".
- **Evidence:** `coverage_owner.txt`; E203, E207.
- **Inference:** a rescission plan should prioritise state-source acquisition for PA, IN, CO, AZ, TN, OR and KY by
  tonnage, and freeze the HH 2010–2023 series as the last federal observation.
- **Assumptions:** R3's state classification is correct. The UNK class may contain publishing states (R3 lists KY,
  TN, LA and CO as leads).
- **Alternative/defeater check:** the EIP FOIA RY2024 copy (E203, T3) extends the series by one year without changing
  the post-2024 gap.
- **Reversal:** UNK states found to publish per-site capacity; or HH retained in the final rule.
- **Materiality:** high for the GHGRP-rescission plan.
- **Uncertainty basis:** arithmetic on direct data; the classification is the weak link.

### P02-SB-landfill-identification-C11
- **Type:** forecast (HYPOTHESIS)
- **Statement:** After rescission, stale disposal data degrades remaining-capacity identification slowly. The faster
  degradation is unobserved envelope changes (expansions, new cells, permit amendments).
  - Extrapolating 2023 tonnage with about ±12% IQR annual error moves remaining by roughly 0.12 × (1/years
    remaining) per year: about 0.4%/yr for a 30-year site and about 1.2%/yr for a 10-year site.
  - The capacity envelope already disagrees at about ±12% IQR (C04).
  - Every one of the 9 open TX/CA sites with negative GHGRP remaining is a case where the GHGRP envelope lags reality.
- **Scope:** GHGRP-only sites, years after 2023.
- **Evidence:** C04, C05, `diagnostics.txt`; E119 (WM pursuing expansions at 15 sites).
- **Inference:** the twin should grow the capacity-envelope uncertainty with years since the last envelope
  observation, and treat permit events (expansion approvals, Title V revisions with design capacity) as the key
  update signal.
- **Assumptions:** errors in annual tonnage are persistent rather than mean-reverting (conservative). Expansion
  frequency is unknown (UNK).
- **Alternative/defeater check:** a large demand shock (E131 wildfire volumes) would raise drift. That is still
  second-order unless sustained.
- **Reversal:** a panel of state remaining-capacity snapshots (SWIS weekly, R3 §8.3) showing envelope changes rarer
  than about 1 per 20 site-years.
- **Materiality:** medium. It shapes the rescission plan's monitoring design.
- **Uncertainty basis:** derived from small-n rates; HYPOTHESIS.

### P02-SB-landfill-identification-C12
- **Type:** observation
- **Statement:** Owner/operator is identified at the brand level for about 72% of CA A/B sites: GHGRP
  `parent_company` matches a SWIS owner or operator brand for 41 of 57.
  - **Site-named legal entities (12 of the 16 mismatches).** SWIS names a site-named entity where GHGRP names the
    ultimate parent: e.g. "Chiquita Canyon, LLC" vs WCN; "Sycamore Landfill, Inc." and "Imperial Landfill, Inc." vs
    Republic; "Redwood Landfill, Inc." and "Azusa Land Reclamation" vs WM; Recology site entities.
  - **Owner ≠ operator.** 10 of 57 SWIS sites list an owner brand different from the operator brand.
- **Scope:** CA A/B set; brand regexes in `07_coverage_owner.py`; organisation names only.
- **Evidence:** `ca_owner_operator_check.csv`, `coverage_owner.txt`; R3 §5.3 items 1, 3 and 4.
- **Inference:** GHGRP gives the parent (with %), and states give legal entities. Neither gives the dated
  subsidiary → parent map, so owner is identified only through an alias table plus dated events. That these are
  subsidiaries is not verified here (UNK).
- **Assumptions:** the brand regex is adequate. A first version misclassified "Solid Waste Management" county
  departments as WM, and I fixed it. The residual misclassification rate is unknown.
- **Alternative/defeater check:** some mismatches may be stale ownership in either source. Not resolvable without
  dated events.
- **Reversal:** an alias table that resolves fewer than 8 of the 12 to the GHGRP parent.
- **Materiality:** medium. This bears on the owner/operator/parent fields and the competition wall (per-firm
  views).
- **Uncertainty basis:** n=57; regex classification.

### P02-SB-landfill-identification-C13
- **Type:** design_option (Bayesian model for the twin's admissible sets)
- **Statement:** Use a hierarchical measurement model with separate latent states per site i:
  - capacity envelope C_i(t), piecewise constant with change events;
  - cumulative mass W_i(t);
  - in-place density ρ_i;
  - the operator's life estimate L_i.

  Each source is a noisy view with its own bias and scale:
  - GHGRP capacity = C_i·b_G·ε;
  - state remaining (cy) = (C_i − W_i)/ρ_i × b_S·ε, plus a state-convention term;
  - GHGRP annual tons = ΔW_i·ε with a scale tied to the method flag.

  **May pool:**
  - (a) annual-tonnage error scale across sites within a method flag;
  - (b) the envelope-error scale (log C) across sites, with a state × source random effect;
  - (c) density ρ by state convention × landfill type × size class, partially pooled. TX rates supply the
    hyperprior, transported to other states only with a widened state term;
  - (d) the probability of an envelope-change event per site-year.

  **Must never pool:**
  - (1) remaining capacity itself. It is a difference; pool its parts.
  - (2) Joined-site error estimates applied to sub-threshold or unjoined sites as if observed. These need their own
    wider prior and a coverage indicator.
  - (3) Definitions across bases: TX permitted-remaining × site rate, CA permitted cy per activity, and GHGRP design
    capacity per facility.
  - (4) A state-level fit used as a site-level posterior when the site has no direct observation.
  - (5) Owner strings, which are dated relations, not measurements.
- **Scope:** design for the twin card's admissible sets and the gym's misspecification families (E015).
- **Evidence:** C02–C09; E015, E204, E211.
- **Inference:** this reproduces the observed structure: central agreement, ±30% IQR, scatter growing with
  cap/rem, density spread, and both-sided gross errors. A simpler ratio band would be miscalibrated for near-full
  sites.
- **Assumptions:** log-normal error terms suit the scatter. The heavy tails (gross errors on both sides) suggest a
  mixture or Student-t, which is untested.
- **Alternative/defeater check:** a plain empirical-ratio band is simpler and would be adequate for sites with
  ≥ 30% remaining (median |log2| 0.35). This is a credible simpler alternative for M0.
- **Reversal:** posterior-predictive checks on a held-out state (MI, NC or GA) failing coverage.
- **Materiality:** high. This bears on the twin card's design and the gym's misspecification families.
- **Uncertainty basis:** design inference; untested.

## IDENTIFICATION STATUS BY QUANTITY (PU-2), as supported by this run

| Quantity | GHGRP-reporting site (≥ 25 kt CO2e) | Non-reporting / unjoined site | After HH ends (E203) |
|---|---|---|---|
| Annual disposal tons | Identified: about ±12% IQR vs state (C05). | Only where a state publishes (TX: all 206; CA RDRS, not run here). | Frozen at 2023 except in publishing states. |
| Waste in place | Reported cumulative (hist ∪ ann, C01). Not independently tested: TX and CA publish no WIP; LMOP restates GHGRP (E205). | Admissible set only. | Extrapolated; slow drift (C11). |
| Remaining capacity | Interval: about [0.58, 2.3]× the GHGRP estimate at 80% for ≥ ~30% remaining; much wider when near full (C02–C04). | State figure if published, with its own gross-error rate (C09); otherwise admissible set only. | Envelope staleness dominates (C11). |
| Remaining life | Interval: IQR about ±5 yr; tails to ±50 yr (C06). | State figure or admissible set. | Same. |
| Owner/operator | Parent identified at brand level about 72% vs CA state (C12); subsidiary aliasing open. | State permittee only. | Parent string frozen at 2023 (R3 §5.3). |
| Gas generation/collection | Modelled, not measured (E204). Not tested in this run. | Not identified. | Lost; plume data are T4 or snapshot only (E214, E215). |
| Posted tip fee | Not in GHGRP. Facility-level posting only in OH and NC (E208). Not tested in this run. | Admissible set only. | Unchanged. |
| Actual tip fee | Not public (E222). | Not identified. | Not identified. |

## NULL OR BLOCKED RESULT (parts)

- **FRS for GHGRP facility 1007852:** HTTP 500 `INTERNAL SERVER ERROR`, one attempt. The documented fallback (spatial
  grade B) was applied. No grade-A link exists for that site.
- **Not run within this pass's bounds:**
  - CA annual-tons comparison (RDRS);
  - waste-in-place against an independent source;
  - gas;
  - tip fees;
  - MI, NC and GA joins.
  These are what would turn C02–C07 from two-state estimates into a pooled, held-out-validated model (C13). Specific
  inputs that would make the tails estimable:
  - a polygon-based grade B (lifting TX n from 54 toward about 70);
  - a third state as a held-out test;
  - weekly SWIS snapshots to observe envelope changes directly.
