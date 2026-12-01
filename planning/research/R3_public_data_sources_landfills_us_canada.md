# R3: Free public data sources for a U.S. + Canada landfill digital twin

**Catalogue, field inventory, identity cross-walk and mirror plan for FrankenWasteManagement**

- Prepared 2026-11-30. **Access date for every URL is 2026-11-30** unless a row says otherwise.
- Scope: MSW, C&D and industrial landfills first; transfer stations, MRFs, compost/AD and waste-to-energy (WTE) second; the hauling companies that own them third. Free sources only. Paid sources are named only to mark them as out of bounds.
- Context file: `deep-research-results-chatgpt.md` (cited as `DR1:line`). Format follows the sibling project's R6a/R6b and Appendix E.
- Method: direct API calls and file parses (Envirofacts GHGRP, LMOP workbook, CalRecycle SWIS, OSM Overpass, FMCSA Socrata, EPA ArcGIS, Federal Register API), plus five same-day delegated passes that opened primary pages for states (×2), Canada, SEC + DOJ, and prices/labour/Census.
- Status labels:
  - **V**: I verified it on 2026-11-30 by direct fetch, API call or file parse.
  - **Vd**: a delegated pass verified it on 2026-11-30 by opening the page or file.
  - **P**: partially verified (the page exists, but fields or the latest period were not confirmed).
  - **U**: UNVERIFIED (from memory, a search snippet, or a blocked site).
  - **DESIGN**: a proposed FWM choice.
  - **HYP**: a hypothesis with a named test.
- Licence tiers, adapted from the sibling Appendix E (one tier per `source_id`):
  - **T1 Public domain**: U.S. federal works (17 U.S.C. §105) or an explicit no-restriction statement (e.g. 3DEP: "free of charge and without use restrictions").
  - **T2 Open-attribution**: OGL-Canada, OGL-Ontario/BC/Alberta/NS, the Statistics Canada Open Licence, CC-BY 4.0 (Données Québec). Attribution travels with each record.
  - **T3 Facts-only / isolated**: state records with no stated licence (nearly every U.S. state source below), SEC filings (company-authored), trade press, and NGO FOIA copies. Extract facts with citations and keep the documents in an isolated store.
  - **T4 Restricted**: paid (EREF tip-fee list, Waste Business Journal, SMP/RecyclingMarkets.net, Fastmarkets/OBM), non-commercial (Carbon Mapper), or share-alike (ODbL: OSM, Microsoft Building Footprints, Overture). Never in the core or derived DB. Research sandbox only, unless legal review clears an ODbL "produced work" path.

---

## 0. Headline findings

1. **Federal spine = GHGRP Subpart HH + LMOP, joined exactly on the 7-digit GHGRP ID** (V). 1,120 of 1,125 RY2023 HH landfills are in LMOP; 1,115 carry an FRS ID; all carry a parent company with %. HH publishes **annual disposal tonnage back to each site's opening year** (`hh_hist_yr_waste_qty`), the best free waste-in-place reconstruction.
2. **GHGRP status (V):** the 2025-09-16 proposal (90 FR 44591) would drop HH and TT, but **no final rule exists as of 2026-11-30**. The RY2025 deadline is now **2027-03-10**. **RY2024 was collected but never published** (Envirofacts has 0 rows for 2024; EIP released a FOIA copy). Public HH history is 2010–2023, so mirror it now (§8.1).
3. **About a dozen states publish per-landfill remaining capacity**, with no common unit or date: CA (live, with FRS ID), TX, MI, OH, IL, NC, GA, VA, MD, WI, FL (one-off 2025 study), NY (PDFs). **PA, WA, OR and IN publish none.**
4. **Origin-of-waste detail:** CA RDRS (jurisdiction → facility, quarterly), IN (facility × origin state/county, quarterly), MI (origin state/country), NC (facility import/export), OH (in/out-of-district/out-of-state), WA (tons sent to OR landfills), PA (Power BI; PDFs end 2019).
5. **Posted tip fees at facility level: only Ohio and North Carolina.** FL and WA publish by county; TX and SC statewide averages. EREF is paid (T4).
6. **SEC: no per-landfill airspace for WM, RSG, WCN or GFL** (Vd). Only Clean Harbors (XBRL-tagged per site) and historical US Ecology do. Casella names its sites but gives capacity in aggregate only.
7. **DOJ decrees give divested-asset street addresses and county-level market definitions** (Vd): WM/ADS 2020, Republic/Santek 2021 (HHIs), Republic/Allied 2008 (25–35-mile disposal radius). WCN/Progressive, Republic/US Ecology and GFL/WCA drew no decree.
8. **Canada:** ECCC GHGRP (145 landfills, 2024) and NPRI are clean T2 bulk files. The **Landfill Methane Regulations are final (SOR/2025-279)**, but no public-disclosure clause was found. Ontario has a 2010–2025 per-site LFG series; Quebec has no per-site tonnage.

---

## 1. Executive table: top sources ranked by value for a landfill digital twin

Rank reflects per-facility field richness × coverage × free reuse × durability.

| # | Source (`source_id`) | Per-facility fields of value | Coverage | Cadence / latest | Access | Tier | Status |
|---|---|---|---|---|---|---|---|
| 1 | EPA GHGRP Subpart HH (`epa.ghgrp_hh`) | CH4 t/yr; design capacity (metric t); open/close years; est. closure year; annual disposal t for every year since opening; GCCS wells, flow, collection efficiency; DOC, k; parent with %; FRS ID; lat/long | 1,125 MSW LFs RY2023 (933 open, 845 with GCCS) | Annual. 2010–2023 public; RY2024 withheld; RY2025 due 2027-03-10 | Envirofacts REST, FLIGHT | T1 | V |
| 2 | EPA LMOP Landfill & LFG Energy DB (`epa.lmop`) | Design capacity, waste in place + year, acceptance t/yr, open/closure year, area/depth, owner/operator, GCCS, LFG collected/flared; project MW, mmscfd, developer | 2,641 LFs (1,266 open); 542 operational projects | Says "2–3×/yr", but the latest file is **Sep 2024**; WIP year mostly 2022 | XLSX | T1 | V |
| 3 | CalRecycle SWIS + RDRS (`ca.swis`, `ca.rdrs`) | Permitted and remaining cy + date, closure date, max t/day, acreage, **EPA FRS ID**, lat/long; RDRS quarterly jurisdiction → facility tons | 139 active LFs (CA) | Live / nightly | CSV/XLSX export, Excel | T3 | V, Vd |
| 4 | TCEQ "MSW in Texas: Year in Review" + MSW data files (`tx.msw`) | Per LF: tons, remaining cy and t, lb/cy, remaining years; permit #, RN, lat/long (2 dp) | All TX MSW LFs | Annual (FY2024 is latest); list weekly | PDF + XLS | T3 | Vd |
| 5 | Michigan EGLE "Report of Solid Waste Landfilled" (`mi.rswl`) | Remaining cy, cy used, facility vs EGLE years; imports by origin state/country/county | 65 LFs | Annual (FY2025, 2026-03-11) | PDF + per-LF web pages | T3 | Vd |
| 6 | Ohio EPA Facility Data Report (`oh.fdr`) | Tons in-district / out-of-district / out-of-state; remaining cy and t; AMDWR; compaction; **posted tip fees per LF and per transfer station** | All OH LFs | Annual (2025) | PDF | T3 | Vd |
| 7 | NC DEQ Solid Waste Annual Report (`nc.swar`) | Remaining permitted/constructed cy and t, density, years, last survey date; facility import/export; **per-facility tip fees**; facility list with lat/long | All NC permitted | Annual (FY24-25) | PDF/XLSX (edocs) | T3 | Vd |
| 8 | Georgia EPD remaining capacity + quarterly tonnage (`ga.epd`) | Remaining capacity, fill rate, years, fill date; quarterly tons; facility list with lat/long | All GA permitted | Annual / quarterly (2025) | XLSX | T3 | Vd |
| 9 | EPA FRS (`epa.frs`) | 12-digit registry ID ↔ program IDs (ICIS-Air, NPDES, RCRAInfo, GHG, TRI), NAICS/SIC, alternative names | All EPA-regulated | Page 2026-04-30 | ZIP (732 MB) | T1 | V |
| 10 | EPA ECHO bulk (`epa.echo`) | Inspections, violations, formal actions, penalties (CAA/CWA/RCRA); air-program flags | All EPA-regulated | Weekly (2026-11-20) | ZIP | T1 | V |
| 11 | DOJ Antitrust waste decrees (`doj.waste`) | Divested LF/TS names **with street addresses**; county-defined markets; shares/HHI; competitor counts | 5 decrees 2008–2021 | Event | HTML/PDF | T1 | Vd |
| 12 | SEC EDGAR 10-K/40-F (`sec.edgar`) | Company aggregates (counts, airspace, life buckets); per-site only for CLH and US Ecology (historical) | WM, RSG, WCN, CWST, GFL, CLH | Annual (FY2025) | EDGAR APIs | T3 | Vd |
| 13 | ECCC GHGRP Canada (`eccc.ghgrp`) | Per-gas t and CO2e, NPRI xref, CRA Business Number, DUNS, lat/long | 145 LFs (2024) | Annual (2024) | CSV | T2 | Vd |
| 14 | ECCC NPRI (`eccc.npri`) | Releases/disposals/transfers; geolocation (39 fields) | 159 NAICS 562210 filers (2025) | Annual (2025) | CSV | T2 | Vd |
| 15 | Ontario Landfills + LFG 2010–2025 (`on.lf`) | ECA #, status, owner; LFG collected m³, flared/used %, MWh, RNG | 2,458 sites; LFG sites | 2026-05 / 2026-07 | CSV/XLSX | T2 | Vd |
| 16 | Indiana IDEM quarterly waste received/sent (`in.idem`) | Facility × origin state × origin county × waste type tons | All IN facilities | Quarterly (to 2025-12-31) | XLSX | T3 | Vd |
| 17 | Wisconsin DNR landfill tonnage (`wi.dnr`) | Tons by 33 fee categories; out-of-state (5 states); capacity cy Jan-25/Jan-26; site life | All WI LFs | Annual (2025) | PDF/XLSX | T3 | Vd |
| 18 | USGS 3DEP lidar/DEM (`usgs.3dep`) | Bare-earth surfaces → volume/airspace change | National baseline complete 2026-09-30 | Project epochs | TNM | T1 | V |
| 19 | EIA-860 / EIA-923 (`eia.860923`) | LFG and MSW power plants: capacity, generation, fuel use | All ≥1 MW plants | Final 2025 (Sep 2026); monthly through Sep 2026 | ZIP | T1 | V |
| 20 | Census CBP / Economic Census / QCEW (`census.econ`) | Establishments, employment, payroll by NAICS 562111/562212/562920; landfilling NAPCS $11.11B (2022) | County / national | Annual / 5-yr | API (key) / ZIP | T1 | Vd |
| 21 | BLS PPI/OEWS/CES + EIA diesel (`bls.*`, `eia.diesel`) | Price and wage indices (no landfill PPI exists) | National / area | Monthly / annual | API, FRED | T1 | Vd |
| 22 | EPA RFS EMTS (`epa.emts`) | D3 RIN generation (national, monthly), RIN prices | National | Monthly (Oct 2026) | CSV / Qlik | T1 | Vd |
| 23 | FMCSA Company Census (`fmcsa.census`) | USDOT #, legal/DBA name, power units, drivers, `crgo_garbage` flag, address, DUNS | 4.54 M entities; 129,376 active with garbage flag | Daily (2026-11-30) | Socrata API | T1 (U: no licence field) | V |
| 24 | EPA recycling-infrastructure layers + Excess Food Opportunities Map (`epa.rimom`, `epa.efom`) | 421 MRFs, other recyclers (name/address/NAICS/feedstock); compost + AD facility layers | National | 2023 MRF edit; EFOM v3.1 (2026-04-22) | ArcGIS REST | T1 | V / P |
| 25 | NASA EMIT CH4 plume complexes V002 (`nasa.emit`) | Plume ppm·m, emission rate where criteria are met | Opportunistic, 60 m | Ongoing (V001 retired 2026-03-26) | LP DAAC | T1 | P |
| 26 | Carbon Mapper portal (`cm.portal`) | Landfill plume emission rates (Tanager, AVIRIS, GAO) | Targeted | Ongoing | Portal / API (account) | **T4** | V (terms) |
| 27 | OSM `landuse=landfill` (`osm.landfill`) | Footprint polygons, names | 3,494 US, 2,921 CA polygons | Continuous | Overpass / PBF | **T4** | V |

---

## 2. Per-source detail

### 2.1 EPA GHGRP Subpart HH (MSW landfills) and TT (industrial waste landfills) — `epa.ghgrp_hh`, `epa.ghgrp_tt`

**URLs:**
- Program: https://www.epa.gov/ghgreporting (updated 2026-11-03).
- FLIGHT: https://ghgdata.epa.gov/flight/ (a JS app).
- API: `https://data.epa.gov/efservice/<table>/<col>/<val>/ROWS/a:b/JSON` (V). The `COUNT/JSON` suffix returns row counts.

**Tables verified, with key columns (V):**
- `pub_dim_facility`: facility_id (7-digit), lat/long, address, county_fips, naics_code, **frs_id**, **parent_company** ("WASTE MANAGEMENT INC (100%)").
- `hh_subpart_level_information`: CH4 t per facility-year.
- `hh_landfill_info`: landfill_capacity (metric t); lndfil_surface_containing_wste (unit U); first/last year accepting waste; estimated_yr_of_lndfil_closure; is_landfill_open; gas collection, passive vents, scales, leachate recirculation flags; annual_modeled_ch4_generation.
- `hh_gas_collection_system_detls`: number_of_wells, system capacity, annual_landfill_gas_flow, est_gas_collection_efficiency, destruction efficiency and location, recovered CH4.
- `hh_ann_waste_disposal_qty`: total_waste_disposal_qty_ry and method_used_to_find_qty, by waste-disposal year (13,146 rows in RY2023).
- `hh_hist_yr_waste_qty`: hist_waste_disposal_year and histyr_ann_wste_disposal_qty, back to the opening year (32,877 rows in RY2023).
- `hh_waste_qty_details`: waste type, DOC, decay rate k, % by weight.
- `tt_subpart_ghg_info`: CH4, CO2, biogenic CO2, N2O.

**RY2023 profile (computed, V):**
- 1,125 HH facilities: 933 open; 845 with gas collection; 897 with scales. All open sites report a closure year (range 2023–**3660**, so filter outliers).
- Median design capacity 10.6 Mt; p90 47.6 Mt. Sum of reported CH4 = 3.24 Mt.
- Parent-company string counts (all statuses): Waste Management 262, Republic 177, Waste Connections 48, GFL 30, Rumpke 9, Casella 9.
- TT: 162 facilities (RY2023).

**Status:** see §8.1. Rows for 2024 and 2025 = 0 (V). RY2024 exists publicly only via the Environmental Integrity Project FOIA release: https://environmentalintegrity.org/2024-greenhouse-gas-reporting-program-data/ (Google Drive download; licence unstated → T3; HH coverage U).

**Quirks:**
- Emissions are **modelled** (first-order decay HH-1 or recovered-gas HH-8), with default collection efficiencies. The 2025 proposal asked whether to revert the April 2024 defaults to 60/75/95% (P).
- Only landfills above 25,000 t CO2e report, so small and closed sites are missing.
- Waste quantities are self-reported with a method flag; scales vs "OTHER" matters.

**Use:** capacity and waste-in-place reconstruction, methane/gas calibration, ownership (parent %), cross-walk key. Licence T1.

### 2.2 EPA LMOP Landfill and LFG Energy Project Database — `epa.lmop`

**URLs:**
- Hub: https://www.epa.gov/lmop/lmop-landfill-and-project-database (updated 2026-07-31).
- Landfill files: https://www.epa.gov/lmop/landfill-technical-data (updated 2026-09-01):
  - `.../2024-09/landfilllmopdata.xlsx` (landfills only, 751 KB, V)
  - `.../2024-09/lmopdata.xlsx` (landfills + projects)
  - `.../2024-09/candlfslmopdata.xlsx` (candidates)
- Project files: https://www.epa.gov/lmop/landfill-gas-energy-project-data (`opprjslmopdata-detailed.xlsx`, `-aggregated.xlsx`, `underconsplannedlmopdata.xlsx`; all Sep 2024).
- History: `national_lmopdata_files_2001-2023.zip`.

**Columns of the landfill sheet, with non-null counts out of 2,641 (V):** GHGRP ID 1,332; Landfill ID; name; alias 888; address 2,182; county; lat/long 2,323; ownership type; owner 2,493; operator 2,016; year opened 2,266; closure year 2,363; status; design/current area (acres) 1,236/1,403; depth (ft) ~520; **design capacity (tons) 1,347; waste in place (tons) 2,175 + year 1,466; annual acceptance (tpy) 2,233 + year 1,710**; leachate recirculation; RD&D; LFG generated/collected/flared (mmscfd); % CH4; flares; wells 1,075; GCCS cfm 1,029.

**Profile (V):**
- 1,266 open, 1,347 closed, 28 unknown; 1,681 public, 866 private. 948 open landfills carry a GHGRP ID.
- Among open sites, the WIP year is 2022 for 900, so LMOP's quantities largely restate GHGRP RY2022.
- Owner strings among open sites: WM 176, Republic 139, WCN 46, GFL 33. WM's 10-K counts 253 solid-waste landfills (§2.9), so LMOP ownership lags.
- Sep 2024 hub counts: 488 landfills supply 542 operational projects; 444 candidates.
- Caveats (quoted): "Not all data are updated each year"; "the database is not exhaustive".

**Risk:** LMOP's voluntary partner ICR (EPA ICR 1849.10, OMB 2060-0446) **expires 2026-12-31** (https://epa.gov/lmop/voluntary-data-collection-lmop-partners, V). The database is 26 months stale despite the "2–3 times a year" claim. Licence T1.

### 2.3 EPA FRS, ECHO, RCRAInfo, TRI — `epa.frs`, `epa.echo`, `epa.rcra`, `epa.tri`

**FRS** (https://www.epa.gov/frs/epa-state-combined-csv-download-files, updated 2026-04-30, V): `https://ordsext.epa.gov/FLA/www3/state_files/national_combined.zip` (~732 MB) plus state ZIPs. The 12-digit registry ID (e.g. `110000490166`) links program IDs and alternative names. GHGRP carries `frs_id` for 99.1% of HH sites, and CalRecycle SWIS for 114 of 139 active landfills (V). Coordinates are often address-geocoded.

**ECHO** (https://echo.epa.gov/tools/data-downloads, updated 2026-11-20, V): `echo_exporter.zip` (392 MB, weekly, FRS-keyed), `frs_downloads.zip` (318 MB), `ICIS-AIR_downloads.zip` (64 MB, weekly), `npdes_downloads.zip` (301 MB), `rcra_downloads.zip` (103 MB), `case_downloads.zip` (73 MB). AFS is frozen at 2014; MSGP AIM ended 2026-02-28. Use for violation and penalty history, leachate/stormwater NPDES permits, and Title V linkage via ICIS-Air (subpart flags for NSPS XXX/WWW: U).

**RCRAInfo:**
- Handler IDs (e.g. `MID985632819`, which appears in Michigan's landfill records, Vd) cross-walk Subtitle C hazardous-waste landfills and TSDFs (Clean Harbors, US Ecology). Weekly via ECHO. T1.

**TRI:**
- https://www.epa.gov/toxics-release-inventory-tri-program/tri-basic-data-files-calendar-years-1987-present (V): latest RY2024, processed 2025-11-05.
- NAICS 562 coverage is limited to RCRA Subtitle C and solvent-recovery facilities per 40 CFR 372.23 (U; eCFR fetch failed). Relevant only for hazardous-waste landfills and incinerators. T1.

### 2.4 Air rules and Title V — `epa.nsps_lf`, `state.titlev`

**Rules:**
- New/modified landfills (after 2014-07-17): NSPS 40 CFR 60 subpart XXX. Existing landfills: Emission Guidelines subpart Cf. Federal plan for states without approved plans: 40 CFR 62 subpart OOO (2021). (Citations from knowledge; U.)
- Harvard EELP tracker (updated 2025-09-16, V): all landfills are subject to the 2016 NSPS/EG via the 2021 federal plan. EPA's planned 2025 NSPS/EG update proposal has not appeared.

**Federal Register API, 2025–2026 (V):** no landfill NSPS revision. Activity is state-plan approvals and delegations: TX final 2026-11-19; WV final 2026-11-05; AZ proposed 2026-11-05; KY proposed 2026-04-23; NC/Forsyth delegation 2025-11-26; San Diego APCD landfill flares 2026-11-27. Separately, a final NSPS/EG for **large municipal waste combustors** (WTE) was signed in March 2026 (P).

**Title V permits:**
- These sit on state and local portals, with no national bulk file. Technical support documents (TSDs) describe GCCS design, flares, design capacity and NMOC. State and local permit documents are T3.
- Example (V): Clark County DAQ, Apex Regional Landfill (source 00395; permittee **Republic Dumpco, Inc.**). Part 70 renewal **issued 2026-06-16, expires 2031-06-15**: https://www.clarkcountynv.gov/assets/documents/government/departments/environment_and_sustainability/division_of_air_quality/permitting/00395-20260616-per.pdf. This **corrects DR1:286** ("January 2026").

### 2.5 EPA national flows, recycling and organics — `epa.ff`, `epa.rimom`, `epa.efom`

**Facts & Figures** (https://www.epa.gov/facts-and-figures-about-materials-waste-and-recycling/national-overview-facts-and-figures-materials; updated 2025-12-19, V):
- **The latest data year is still 2018**: 292.4 Mt generated; ~146 Mt landfilled; 34.6 Mt combusted with energy recovery; ~69 Mt recycled; ~25 Mt composted.
- EPA promised a revised methodology and report "in 2025"; none has appeared (P). There is no successor series, so treat 2018 as a stale national calibration target.

**Recycling infrastructure (RIMOM):**
- Map: https://epa.gov/circulareconomy/recycling-infrastructure-and-market-opportunities-map (v2.0, June 2025; P).
- Facility layers (V): `https://services.arcgis.com/cJ9YHowT8TU7DUyn/ArcGIS/rest/services/High-volume_Recycling_Infrastructure/FeatureServer`.
  - **MRFs 421** (last edited 2023-08-17); electronics 772; plastics 203; paper 57; glass 31 + 52 secondary; textiles 77; wood.
  - Fields: Name, Address, County, contact, NAICS_Code, Infra_Type, Feedstock. **No throughput.**
- `US_Recycling_Infrastructure_2022` covers 33,724 ZIPs × 16 materials (tons generated and recycled).
- The 2024 Recycling Infrastructure Assessment ($36.5–43.4 B needs) has no facility list (V).

**Excess Food Opportunities Map** (https://www.epa.gov/sustainable-management-food/excess-food-opportunities-map; **v3.1**, updated 2026-04-22, V):
- Layers: AD facilities, composting facilities, food banks, generator estimates. Geoplatform item `62103e6a6f004217b9ee49fdfd1c2615`.
- EPA's AD survey (2022–2023 data) is the **final** collection (P).

### 2.6 Energy and RNG — `eia.860923`, `epa.emts`

**EIA-860** (https://www.eia.gov/electricity/data/eia860/, V): **final 2025 data released 2026-09-10** (`xls/eia8602025.zip`). **EIA-923** (https://www.eia.gov/electricity/data/eia923/, V): monthly through **Sep 2026** (released 2026-11-24). LFG and MSW plants are identified by energy-source codes (LFG; MSB/MSN, U). There is no shared key with LMOP, so join on name, county and coordinates (DESIGN).

**EMTS (Vd):**
- https://www.epa.gov/fuels-registration-reporting-and-compliance-help/spreadsheet-rin-generation-data-renewable-fuel (`generationbreakout_<mon><yr>.csv`), posted monthly; latest Oct 2026.
- D3 RINs: 1,144,972,402 in 2026 through October (2025: 1,291,611,019). Of those, fuel category 215 "RNG" = 1,062,411,940.
- **Landfill and digester biogas are not split** in the CSVs; only the Qlik feedstock view separates them.
- RIN prices: weekly, free, at https://www.epa.gov/fuels-registration-reporting-and-compliance-help/rin-trades-and-price-information (Qlik; CSV export U). RFS 2026–2027 volumes were finalized in FR 2026-06275 (2026-04-01, V). T1.

### 2.7 Remote sensing and geospatial — `usgs.3dep`, `usda.naip`, `nasa.emit`, `cm.portal`, `osm.landfill`, `ms.buildings`

**3DEP** (https://www.usgs.gov/3d-elevation-program, V): national baseline **complete as of 2026-09-30**; "available free of charge and without use restrictions"; new Seamless 1 m DEM; next-generation acquisitions tracked in the 3DNTM tracker. Lidar Base Specification is 2025 rev. A (V); QL accuracy numbers U. Repeat epochs exist only where states or counties re-flew; older state lidar (OpenTopography, state portals) supplies "epoch 0" (DESIGN).

**NAIP:** public domain per data.gov (P); re-flown every 2–3 years; 2026 contracts awarded; resolution 60 cm historically, 15–30 cm in some states (U).

**EMIT (NASA):** `EMITL2BCH4PLM` **V001 decommissioned 2026-03-26**; use V002 (DOI 10.5067/EMIT/EMITL2BCH4PLM.002): 60 m COG + GeoJSON plume complexes, with emission rate "N/A" when criteria are not met (P). T1.

**Carbon Mapper:** terms dated 2026-01-13 (V): "you may not use Carbon Mapper's Data Product(s) for any **commercial purpose**". Redistribution must carry the same terms, with attribution; the API needs an account. **T4 for an operating-system product**; research and validation only.

**MethaneSAT** was lost 2025-06-20 (V, multiple outlets); no landfill product. **TROPOMI** (~7 × 5.5 km pixels) suits regional inversions only (U).

**Reference study:** Cusworth et al., *Science* 2024 (doi 10.1126/science.adi7735). Airborne survey of 200+ GHGRP landfills: 52% had detectable point sources, and emission rates averaged **1.4× GHGRP**. The dataset is on data.gov with GHGRP IDs (search, P).

**OSM** (Overpass, V): `landuse=landfill` = **3,494 US** (3,321 ways + 173 relations) and **2,921 Canada** (2,815 + 106). Global taginfo: `amenity=waste_transfer_station` 8,708. Polygons mix active sites, closed sites and dumps. ODbL → T4; candidate generation and QA only.

**Microsoft US Building Footprints** (https://github.com/microsoft/USBuildingFootprints, V): ODbL; 129,591,852 footprints; **repo archived 2026-10-08**. T4.

### 2.8 Economic, labour and transport — `census.*`, `bls.*`, `eia.diesel`, `fmcsa.census`, `faa`, `noaa`

**Census (Vd):** the API now needs a key; bulk files on www2.census.gov do not.
- **CBP 2023** is the latest (`cbp24` returns 404). 562111: 10,982 establishments, 238,764 employees. 562212: 1,559 / 23,871. 562920: 1,399 establishments.
- **Economic Census 2022:** NAICS 562 receipts $138.42 B; 562111 $65.76 B; 562212 $12.27 B. NAPCS 6000350003 "Landfilling services for non-hazardous waste" = $11.11 B within 562212. Government-owned landfills are out of scope (U).
- **QCEW 2025** (private): 562111 has 11,148 establishments / 190,291 employees; 562212 has 1,675 / 39,009.
- Landfill employment differs by source (QCEW 39.0k, EC 26.6k, CBP 23.9k), so reconcile before use.

**BLS (Vd):**
- **OEWS May 2025:** 53-7081 refuse collectors, 147,240 employed, median $49,690 (in NAICS 562100: median $50,600). 49-3031 truck mechanics, median $61,770. 53-3032 heavy truck drivers, median $58,640.
- **CES:** `CEU6056200001` 533.8k employed (Oct 2026); `CEU6056200003` average hourly earnings $34.74.
- **PPI:** `PCU562111562111` solid waste collection 209.657 (Oct 2026p), with residential, nonresidential and transfer-operation subindexes. **There is no landfill PPI** (`PCU562212562212` does not exist).

**EIA diesel (Vd):** `EMD_EPD2D_PTE_NUS_DPG`, weekly: **$5.695/gal** for the week of 2026-11-23 (FRED `GASDESW`).

**FMCSA Company Census (V):** https://data.transportation.gov/d/az4n-8mr2, 4,537,275 rows, refreshed 2026-11-30.
- Fields: `dot_number`, `legal_name`, `dba_name`, `power_units`, `truck_units`, `total_drivers`, `total_cdl`, `mcs150_mileage`, `dun_bradstreet_no`, address, MC dockets, `crgo_garbage`.
- 129,376 active entities tick `crgo_garbage`, against ~11k collection establishments, because dump-truck and roll-off operators tick it too.
- Counts are self-reported and `power_units` is text. Use for fleet size per legal entity only. No licence field; federal work, so presumptively T1 (U).

**Airports (P):** 40 CFR 258.10 requires a bird-hazard demonstration within 10,000 ft of a turbojet runway (5,000 ft piston-only). AIR-21 §503 bars new MSWLFs within 6 miles of certain small public airports. FAA AC 150/5200-33 and -34 apply (current revision U). Use as a siting-constraint layer (DESIGN).

**NOAA:** Atlas 14 is still the precipitation-frequency standard; Atlas 15 status for late 2026 is U. GHCN-Daily / nClimGrid supply leachate water-balance precipitation (T1, U this session).

### 2.9 SEC EDGAR — `sec.edgar` (Vd; T3)

| Issuer (CIK) | FY2025 filing | Per-site capacity? | Aggregates disclosed |
|---|---|---|---|
| WM (823768) | 10-K 2026-02-09 | No | 253 solid-waste + 4 hazardous LFs. 4,982 M cy permitted + 144 M expansion = 5,126 M cy. ~38/39-yr weighted life; life buckets 0–5 yrs: 24 sites, 41+: 94. 342 solid-waste transfer stations; 162 recycling/organics facilities. |
| Republic (1060391) | 10-K 2026-02-18 | No | 207 active LFs; 255 transfer stations; 79 recycling centres; 124 closed LFs. 4,872 M cy permitted + 155 M probable expansion = 5,027 M cy (12 sites). Average 56 yrs. |
| Waste Connections (1318220) | 10-K 2026-02-12 | No | 77 MSW + 20 E&P + 17 non-MSW LFs. Capacity in **tons**: 1,726,672 k permitted + 126,759 k expansion. ~31/34 yrs. |
| Casella (911177) | 10-K 2026-02-20 | **Names** 9 LFs (NCES, Juniper Ridge, Waste USA/Coventry, Clinton Co., Hyland, Ontario Co., Chemung, Hakes, McKean) with town, acreage and permitted t/yr | Capacity in aggregate only: 48,545 k t permitted + 49,650 k t permittable. NCES stops accepting waste by end-2027; Ontario County closes end-2028. |
| GFL (1780232) | 40-F 2026-02-18, Ex. 99.2 | No | Metric t: 397.5 M permitted + 133.2 M probable (10 LFs). ~24.0 yrs. |
| Clean Harbors (822818) | 10-K 2026-02-18 | **Yes**, per-site years + airspace, tagged in inline XBRL (`clh:RemainingHighlyProbableAirspace`, `clh:ButtonwillowMember`) | 8 sites, 36,619 k cy (e.g. Lone Mountain OK 52 yrs / 13,528 k cy). |
| US Ecology (1783400) | Last 10-K FY2021 | **Yes** (9 sites: acreage, cy, life) | 72.3 M cy permitted (historical). |
| Montrose → **Onterris** (1643615) | 10-K 2026-02-26 | n/a | No landfills; renamed after 2026-04-21. |

**Access:**
- `data.sec.gov/submissions/CIK##########.json`.
- Full-text search: `efts.sec.gov/LATEST/search-index?q=...`.
- Company-facts XBRL does **not** carry airspace; it is in company-specific inline tags.
- Fair-access rules: 10 requests/s and a declared User-Agent.

**Use:** calibration totals (airspace, counts, life distribution) and ownership. **Do not expect site-level airspace** for the four majors.

### 2.10 DOJ/FTC merger enforcement — `doj.waste` (Vd; T1)

| Case | URL | Divested / remedied | Market definition and metrics |
|---|---|---|---|
| US + 5 states v. WM & Advanced Disposal (2020, 1:20-cv-3063) | https://www.justice.gov/atr/case/us-and-plaintiff-states-v-waste-management-inc-and-advanced-disposal-services-inc ; FR notice https://www.govinfo.gov/content/pkg/FR-2020-11-03/html/2020-24221.htm | To GFL: 15 LFs with street addresses (e.g. Arbor Hills MI, Zion IL, Hoosier IN, Eagle Point GA, Greentree and Chestnut Valley PA, five in WI); 37 transfer stations; Orchard Hills disposal contract | 33 small-container collection + 24 MSW-disposal markets, defined by county/municipality. Competitor counts only, no HHI. |
| US + AL, TN v. Republic & Santek (2021) | https://www.justice.gov/atr/case/us-and-state-alabama-v-republic-services-inc-and-santek-waste-services-llc | Rhea Co. LF (TN), Murray Co. LF & TS (GA), Chattanooga TS, Pineview disposal contract; TX routes to WCN | HHIs given, e.g. Chattanooga disposal ~82% share, HHI 6,980 (+3,018) |
| US + 7 states v. Republic & Allied (2008) | https://www.justice.gov/atr/case/us-et-al-v-republic-services-inc-and-allied-waste-industries-inc | 87 routes, 9 LFs, 10 TS; Blue Ridge TX disposal rights | Shares and HHI per market. **Disposal competitors "no farther than roughly 25 to 35 miles" outside the area.** |
| US v. WM & Deffenbaugh (2015) | https://www.justice.gov/atr/case/us-v-waste-management-inc-and-deffenbaugh-disposal-inc | Routes only (Topeka, Fort Smith, Springdale) | Collection only |
| US v. Star Atlantic & Veolia (2012) | https://www.govinfo.gov/content/pkg/FR-2012-11-27/html/2012-28730.htm | NJ and GA transfer stations, Taylor Co. LF (GA) | Macon collection HHI 6,595 |

- **No decree:** WCN/Progressive 2016 (HSR early termination); Republic/US Ecology 2022; GFL/WCA 2020 ("approved"); Clean Harbors/Safety-Kleen 2012 (FTC early termination); WM/Stericycle 2024. No 2025–2026 DOJ solid-waste merger case was found (absence U).
- **Trap:** the justice.gov slug `us-v-republic-services-inc-and-allied-waste-industries-inc` is the **2000** Akron/Canton case, not the 2008 merger.

### 2.11 Tipping-fee panel sources — `tip.*`

| Source | Grain | Latest | Tier | Status |
|---|---|---|---|---|
| Ohio EPA FDR Table 16 (LF) / 17 (transfer): $/t, $/compacted cy, $/uncompacted cy | Facility | 2025 | T3 | Vd |
| NC DEQ "Tipping Fees" (edocs docid 2297794): ~250 rows, $/t, tax flag | Facility | FY24-25 | T3 | Vd |
| Florida DEP 2025 Disposal Fees: 9 classes (Class I Hillsborough $104.00, Miami-Dade $76.12) | County | 2025 | T3 | Vd |
| Washington Ecology `county-tipping-fees-2025.xlsx` | County | 2012–2025 | T3 | Vd |
| Texas AS-187 average $45.15/t (148 LFs); South Carolina Class 1/2/3 $23/$30/$44 per t | State | FY2024 / FY2025 | T3 | Vd |
| Wisconsin DNR `lftipfees.pdf` | Facility | **2019 (stale)** | T3 | Vd |
| CalRecycle DRRR-2015-1520 study | Study | 2015 | T3 | Vd |
| King County: $243.38/t (2026); 2027 self-haul $264.01, contract hauler $194.00 | Facility | 2027 | T3 | Vd |
| LA County Sanitation Districts fee page | Facility | 2026 | T3 | U (403) |
| EREF tip-fee analysis + "Landfill Tip Fee List" (~350 LFs). Second-hand: 2024 $62.28/t (351 LFs); 2023 $56.80 unweighted / $57.63 weighted; Northeast $84.44 | National / regional | 2025 | **T4** | U (403) |
| Waste Business Journal | Regional | — | **T4** | U |

**How to build a gate-rate panel (DESIGN):**
1. Seed with Ohio and North Carolina facility rows and the Florida and Washington county rows.
2. For every publicly owned landfill and transfer station, find the rate ordinance or fee schedule (search `"<site>" "tipping fee" OR "gate rate" filetype:pdf`, plus county budget books). Ordinance effective dates give the time series.
3. Per row: posted $/t or $/cy; waste class; customer class (self-haul / commercial / contract / franchise); minimum charge; surcharges and taxes broken out; effective date; URL; capture hash.
4. Private sites rarely post rates: mark them `posted=unknown` and never impute from public neighbours without a flag.
5. Treat posted rates as a **ceiling**. Contract and internal (vertically integrated) prices are not public (§7).

### 2.12 Commodity and cost indices — `bls.ppi`, `fred`, `rr.smp` (Vd unless noted)

**BLS PPI** (monthly; FRED mirror `fred.stlouisfed.org/series/<ID>`; Oct 2026 preliminary values):
- Scrap: `WPU1012` iron and steel 593.620; `WPU101211` carbon steel 547.396; `WPU1023` nonferrous 723.393; `WPU102301` copper base 1022.477; `WPU102302` aluminum base 436.849. `WPU10230205` UBC scrap's last observation is May 2026.
- Paper: **`WPU0912` recyclable paper 263.456**; `WPU091203` corrugated 268.410; `WPU091207` high-grade 117.933; `PCU4299304299303` material recyclers' recyclable paper 125.745. **`WPU091201` (news/low-grade) ended Jul 2025.**
- Plastics: `WPU066` resins, `WPU0662` thermoplastic resins. No PE/PP/PET-specific PPI was found (U).

**Free republications of proprietary indices (T3/T4):**
- Resource Recycling's monthly articles quote SMP national averages. Nov 2026: PET 2.64¢/lb, natural HDPE 41.25¢/lb, OCC $93/t, mixed paper $35–40/t.
- Republic's monthly "RPC Historic Table" PDF quotes OBM OCC: $89/t in Oct 2026.

**Paid (T4):** SMP, Fastmarkets RISI/OBM/AMM, Davis Index. LME and COMEX delayed quotes can be viewed, but redistribution needs a licence (U).

**NYC price panels (Vd):**
- BIC trade-waste caps: **$26.87/cy loose and $17.64/100 lb**, effective 2024-08-31 (https://www.nyc.gov/site/bic/industries/maximum-rates.page).
- Commercial Waste Zones (https://www.nyc.gov/cwz): per-awardee maximum rates are exposed **only** through a reCAPTCHA calculator; there is no machine-readable table. Zones went live in phases from 2025-01-03 (Queens Central); Brooklyn N + Upper Manhattan go live 2026-12-01.

---

## 3. State-by-state matrix

**Key:** Cap = remaining capacity published per landfill; Tons = per-facility tons received; Orig = origin detail; Tip = posted tip fees; Coord = coordinates in the facility list. "—" = not published / not found. All entries are Vd unless marked. **No state source states an open licence (T3 default).**

| State | Primary source(s) and URL | Cap | Tons | Orig | Tip | Coord | Format / latest / cadence | IDs | Notes and quality |
|---|---|---|---|---|---|---|---|---|---|
| **CA** | SWIS exports https://www2.calrecycle.ca.gov/SolidWaste/Site/DataExport ; RDRS https://www2.calrecycle.ca.gov/RecyclingDisposalReporting/Reports ; tonnage https://www2.calrecycle.ca.gov/LandfillTipFees | cy + date + closure date | Quarterly, Q1 1990–Q2 2026 | Jurisdiction → destination, quarterly; out-of-state exports | 2015 study only | Y | CSV/XLSX live; RDRS Excel nightly | SWIS `NN-AA-NNNN`; separate RDRS ID; **FRS ID (114/139)** | UTF-16LE CSV; header shifted one column after "ZIP Code"; capacity dates 2001–2026 |
| **TX** | AS-187/25 https://www.tceq.texas.gov/downloads/permitting/waste-permits/publications/as-187-25-english.pdf ; list https://www.tceq.texas.gov/assets/public/permitting/waste/msw/msw-facilities-texas.xls | cy + t + lb/cy + years | Y | Statewide only (Mexico 2,215 t; 8 states 242,624 t) | State average only | Y (2 dp) | PDF annual (FY2024; FY2025 not yet posted); list weekly | Permit `1009A`; RN | Per-facility reports in Central Registry |
| **PA** | SSRS CSV `cedatareporting.pa.gov/...Waste_Landfills&rs:Format=CSV` ; Power BI disposal info | **—** | Power BI (P) | Power BI by origin (P); legacy PDFs by county/state of origin end **2019 Q1** | — | Y | CSV live | 6-digit permit `100xxx` | Average and max daily volume and closure date only |
| **NY** | data.ny.gov `2fni-raj8` ; annual-report PDFs `extapps.dec.ny.gov/fs/projects/SWMF/...` ; 2020 capacity chart | Per-LF PDF (constructed cy, remaining life, permitted-not-built) | PDF | Service area incl. NJ, PA | — | Y (mixed CRS) | Socrata (2026-04-21); PDFs through 2024 | `50S08`-style | 79 rows have implausible northings |
| **FL** | 2025 SW Mgmt Report https://floridadep.gov/waste/waste-reduction/content/2025-solid-waste-management-report ; 2025 Capacity Study appendix ; ArcGIS `ca.dep.state.fl.us/.../DWM_WASTE_ICR_BACKG/MapServer/1` | 39 Class I LFs (one-off, as of 2025-01-01) | County | — | **County** | Y (DMS) | PDF / XLSX / REST (14,068 records) | WACS ID | Capacity study is not recurring |
| **MI** | FY2025 report https://www.michigan.gov/egle/-/media/Project/Websites/egle/Documents/Legislative/MMD/Part-115/Report-FY25-Landfilled-Solid-Waste.pdf ; per-LF WDS pages | cy + facility vs EGLE years | Y | **Origin state/country; MI county** | — | — | PDF annual (FY Oct–Sep) | WDS # + EPA ID | 22.6 Mt FY25; 18% imported (Canada 14%) |
| **OH** | 2025 FDR https://dam.assets.ohio.gov/image/upload/epa.ohio.gov/Portals/34/document/general/2025-Facility-Data-Report.pdf | cy + t + years + AMDWR | Y | In/out-of-district/out-of-state; district flows | **Facility** | — | PDF annual (2025) | **Name only** | Old edition URLs return 404, so mirror; some negative volumes |
| **IL** | 2025 Landfill Capacity Report https://epa.illinois.gov/content/dam/soi/en/web/epa/topics/waste-management/landfills/landfill-capacity/documents/2025LandfillCapacityReportFinal.pdf | cy + years | cy only | — | — | — | PDF annual (39th ed.) | **Name only** | "Gate cy"; method changed in 2024 |
| **VA** | 2025 Annual SW Report (CY2024), read via RD1017 https://rga.lis.virginia.gov/Published/2025/RD1017/PDF | t + years | Y | Statewide by state (MD 44.8%, NY 18.4%, DC 12.5%) | — | — | PDF annual | `SWP###` | DEQ converts cy → t at 1,000 lb/cy; deq.virginia.gov returns 403 |
| **GA** | https://epd.georgia.gov/permitted-solid-waste-facilities (remaining-capacity XLSX 2013–2025; tonnage by quarter 2003–2025; facility list) | cy + fill rate + years | Quarterly | — | — | Y | XLSX | `002-009D(MSWL)` | Duplicate capacity rows; (90, 0) coordinates |
| **NC** | FY24-25 report page (deq.nc.gov) + edocs XLSX/PDF | cy + t + years + survey date | 5-yr | **Import/export by facility** | **Facility** | Y | Annual FY | `0104-MSWLF-1994` | edocs needs a cookie |
| **WA** | https://ecology.wa.gov/research-data/data-resources/solid-waste-recycling-data | **—** | Y (incl. OR LFs receiving WA waste) | WA-origin only | County 2012–2025 | — | XLSX (2024) | SiteActivityId | Annual status report discontinued |
| **OR** | 2024 MRWG report + Disposal Study supplements | — | Wasteshed / Metro | Excludes out-of-state | — | — | PDF/XLSX (P) | Permit # | Out-of-state tons are reported to DEQ but not published (records request) |
| **IN** | https://www.in.gov/idem/waste/resources/solid-waste-reporting | — (survey maps not posted) | Quarterly | **Origin state + county** | — | — | XLSX 1991–2025 | `CC-NN` | 60,000 rows exactly (check truncation) |
| **WI** | https://dnr.wisconsin.gov/topic/Landfills/fees.html (2025 tonnage PDF/XLSX) | cy + life | Y (33 categories) | 5 neighbour states | 2019 PDF | — | Annual (2025) | 4-digit license | Life "methods vary" |
| **MN** | MPCA GIS https://gisdata.mn.gov/dataset/util-solid-waste ; Metro Policy Plan | Metro only | — | Metro → WI/IA | — (U) | Y | REST daily | `SW-56` | pca.state.mn.us blocks bots |
| **MA** | Facility lists (Aug 2026) https://www.mass.gov/doc/list-of-active-landfills-in-massachusetts-august-2026/download ; 2024 SW Data Update | Permitted t/day + closure year | Y | Exports/imports by state | — | — | PDF annual | Reg Obj Acct | Exports 3.11 Mt |
| **NJ** | ArcGIS `mapsdep.nj.gov/.../Utilities/MapServer/28` (stale, 2021) | — (U) | — (U) | — | — | Y | REST | NJEMS PI, 5-char SW ID | **dep.nj.gov blocks bots (403); disposal-rate PDFs ≤2022 (U)** |
| **MD** | CY2024 report https://dlslibrary.state.md.us/publications/Exec/MDE/WMA/EN9-204(n)(5)_CY2024.pdf | cy + t + year reached | Y | Imports/exports by state | — | — | PDF annual | — | Capacity reached year "4158" |
| **VT** | 2024 Diversion & Disposal Report ; Capacity Report (2026-08-03) | NEWSVT ~20 yr | Y | Out-of-state | — | — | PDF | — | Coventry 600,000 t/yr permitted |
| **SC** | FY2025 report https://www.scstatehouse.gov/reports/DES/OR-2834%20FY2025%20SW%20Annual%20Report.pdf | Life by class | (P) | Import/export | State average | — | PDF | — | — |

**Leads (P or U):** KY annual waste-quantity XLSX (P); TN Class I remaining-life survey 2023 (P); LA biennial capacity report 2023 (P); CO disposal statistics (P); AL, UT, NV, MO, AZ (U). Not checked: CT, NH, ME, RI, DE, WV, KS, NE, OK, AR, MS, IA, SD, ND, MT, ID, NM, WY, HI, AK. Secondary: NEWMOA "Solid Waste Disposal Capacity in the Northeast" (2026-08), https://www.newmoa.org/wp-content/uploads/2026/08/Solid-Waste-Disposal-Capacity-in-the-Northeast-2024-amended.pdf (its NJ total appears copied from NY).

---

## 4. Canada (Vd unless marked)

| Source | URL | Fields / grain | Latest | Licence | Notes |
|---|---|---|---|---|---|
| **ECCC GHGRP** | https://open.canada.ca/data/en/dataset/a8ba14b7-7f23-462a-bdbb-83b0ef629823 (`PDGES-GHGRP-GHGEmissionsGES-2004-Present.csv`) | 82 fields: GHGRP ID (`G#####`), NPRI ID, NAICS, legal/trade name, **CRA Business Number, DUNS**, lat/long, per-gas t, CO2e | **2024** (1,879 facilities; file 2026-07-24) | OGL-Canada (T2) | 145 NAICS 562210 LFs ≈ 7.59 Mt CO2e CH4; 62 have NPRI ID = 0; Cowansville coordinates off ~100 km |
| **ECCC NPRI** | https://open.canada.ca/data/en/dataset/40e01423-7728-429c-ac9d-2954385ccdfb (bulk CSVs on ECCC Data Mart) | Releases/disposals/transfers 1993–present; geolocation (39 fields) | **2025** (dataset 2026-11-26) | OGL-Canada (T2) | **No landfill-specific trigger**; 562210 mixes oilfield and hazardous-waste firms; cp1252 |
| **Landfill Methane Regulations SOR/2025-279** | https://laws.justice.gc.ca/eng/regulations/SOR-2025-279/FullText.html | ~180 LFs; triggers at ≥664 t CH4/yr (open) or ≥1,000 (closed); surface surveys; ≥98% destruction; annual report to ECCC by June 1 | Final, registered 2025-12-12 | Crown (T2) | **No public registry clause found** (U whether ECCC will publish) |
| **StatCan 38-10-0032-01** Disposal of waste by source | https://www150.statcan.gc.ca/n1/tbl/csv/38100032-eng.zip | Province × residential / non-residential, 2002–2024 (biennial) | 2024 (released 2026-06-17) | StatCan Open Licence (T2) | Canada 27.50 Mt; ON 11.42 Mt; QC 5.74; AB 4.12; BC 2.99. Diversion: 38-10-0179-01. 38-10-0036 (local-government landfill costs) ends 2018. |
| **Ontario Landfills** | https://files.ontario.ca/moe_mapping/downloads/3Land/Landfills/Ontario_Landfills.csv | ECA_NUMBER, status, client, site, municipality: 2,458 rows (641 open) | File 2026-05-21 | OGL-Ontario (T2) | **No coordinates, no capacity** |
| **Ontario LFG 2010–2025** | https://files.ontario.ca/moe_mapping/downloads/1Air/Landfill_Gas_2010-2025.xlsx | ECA, approved volume, LFG m³, % flared/used, destruction efficiency, MWh, RNG m³, % CH4 | 2026-07-27 | OGL-Ontario (T2) | Best Canadian per-site time series |
| Ontario large landfills (historical) | https://files.ontario.ca/opendata/large_landfills.csv | Approved and remaining capacity m³, lat/long (31 sites) | 2014 | OGL-Ontario | Data 2010–11 |
| Ontario ECA search | https://www.ontario.ca/page/list-environmental-approvals-and-registrations | ECA PDFs (`accessenvironment.ene.gov.on.ca/instruments/<ECA>-<nn>.pdf`) | Live | Crown (T3) | Map search capped at 1,000 results; no bulk export (P) |
| W2RO (ex-OWMA) State of Waste | https://www.w2ro.org/articles/2025-w2ro-state-of-waste-in-ontario-landfill-report | 12.75 Mt landfilled; 27% exported to US; 125.61 Mt remaining; run-out 2037 | 2025-12 (2024 data) | © (T3) | Aggregates only |
| **Alberta DRAS EPEA waste** | https://geospatial.alberta.ca/mimas/rest/services/dras/epea_waste_management/MapServer | 1,508 active authorizations (157 landfill registrations ≤10 kt) | Live | "Obtain permission before reusing" (T3) | Large landfills are under EPEA approvals in the Authorization Viewer (P) |
| **BC AMS authorizations** | https://www2.gov.bc.ca/assets/gov/environment/waste-management/waste-discharge-authorization/datamart/all_ams_authorizations.xlsx | 9,137 rows; 268 active MSW management; lat/long | 2026-11-10 | OGL-BC (T2) | **Longitudes stored positive**; Excel-serial dates |
| BC MSW disposal rates | https://catalogue.data.gov.bc.ca/dataset/d21ed158-0ac7-4afd-a03b-ce22df0096bc | Regional district × year tonnes, 1990–2024 | 2024 | OGL-BC (T2) | — |
| Metro Vancouver / Vancouver LF | `metrovancouver.org/services/solid-waste/Documents/`; `vancouver.ca/files/cov/2025-annual-report-vancouver-landfill.PDF` | WTE annual reports; Vancouver LF 741,654 t (2025) vs 750,000 t/yr limit (P) | 2025 | © (T3) | — |
| **Quebec LET list** | https://www.environnement.gouv.qc.ca/matieres/reglement/LET-autorise-exploitation.pdf | Region, MRC, municipality, NAD83 coordinates, holder (~38 LETs) | 2024-03-19 | © (T3) | No tonnage; no ID |
| Québec LET leachate | https://www.donneesquebec.ca/recherche/dataset/2b945a95-e65e-4cf4-8792-b73e291c0919 | `ID_SITE_INDUSTRIEL`, effluent volumes and loads, 1996–2023 (40 LETs) | 2026-01-06 | CC-BY 4.0 (T2) | Gives a stable Quebec site ID |
| RECYC-QUÉBEC Bilan GMR 2023 | https://www.recyc-quebec.gouv.qc.ca/sites/default/files/documents/bilan-gmr-2023-elimination.pdf | 39 LETs received 5.33 Mt (aggregated) | 2025-06-17 | © (T3) | Per-site "redevances" tonnage not public |
| BAPE reports | e.g. Rapport 394, https://voute.bape.gouv.qc.ca/dl?id=00000747715 | Expansion capacity, e.g. 4,592,994 m³ to 2048 | Event | © (T3) | The best Quebec per-site capacity facts |
| SK / MB / NS | SK `gis.saskatchewan.ca/egis/rest/services/Saskatchewan_Solid_Waste_Management/FeatureServer/0`; MB permit registry `manitoba.ca/sd/eal/registries/6000wmfpermits/...`; NS https://data.novascotia.ca/d/mp68-kdz7 | SK 837 points with permit #; MB permit PDFs; NS municipal totals | 2025–26 | SK U; MB T3; NS T2 | No facility capacity anywhere |

**Company side:** Clean Harbors' Lambton (ON) and Ryley (AB) hazardous landfills appear in its 10-K table. GFL reports Canadian airspace only in aggregate.

---

## 5. Identity cross-walk design

### 5.1 Entity model (DESIGN)

- **`Site`**: a physical landfill complex (polygon = union of permitted footprint, OSM polygon and parcel); the digital-twin node.
- **`Unit`**: a permitted unit or cell. MSW, C&D, industrial and closed units can share a site.
- **`RegRecord`**: one row per (program, identifier, effective interval).
- **`LegalEntity`**: permittee, owner, operator, parent. Edges are effective-dated with ownership %.
- **`Event`**: acquisition, divestiture (decree), permit renewal, expansion, closure.

### 5.2 Join keys, observed coverage and confidence grades

Grades: **A** = exact shared key; **B** = key or address plus spatial match (inside the polygon or ≤1 km) and name; **C** = fuzzy name + county only. Nothing below B merges without review (DESIGN).

| Link | Key | Observed (V unless noted) | Grade |
|---|---|---|---|
| LMOP ↔ GHGRP | 7-digit GHGRP facility ID | 1,120 of 1,125 RY2023 HH sites matched. 1,332 LMOP rows carry an ID. **1 GHGRP ID is shared by 2 LMOP landfills** (multi-unit site). | A (exact) |
| GHGRP ↔ FRS | `pub_dim_facility.frs_id` | 1,115 / 1,125 | A |
| FRS ↔ ICIS-Air / NPDES / RCRAInfo / TRI | FRS program-interest linkage (`frs_downloads.zip`) | National | A |
| CalRecycle SWIS ↔ FRS | "EPA Federal RegistryID" | 114 / 139 active LFs | A |
| MI WDS ↔ RCRAInfo | EPA ID on the WDS page (e.g. `406671 / MID985632819`) (Vd) | MI | A |
| State permit ↔ Site | TX permit + RN; NC `CCNN-TYPE-YYYY`; GA `###-###D(MSWL)`; PA `100xxx`; WI license; IN `CC-NN`; VA `SWP###`; FL WACS; NY authorization; ON ECA; BC AMS # | Per state | A within state; B to federal (spatial ≤1 km + name) |
| OH / IL / MD reports ↔ Site | **Name only** | — | C (needs fuzzy name + county) |
| LMOP / GHGRP coordinates ↔ each other | Haversine | Median **0.54 km**; p90 4.7 km; **198 > 2 km; 42 > 10 km** | Use the polygon, not the point |
| LMOP name ↔ GHGRP name | Exact string | **Only 439 of 1,120 equal (39%)** | Names are never keys |
| OSM way ↔ Site | Point-in-polygon or ≤500 m to polygon edge, plus name similarity | 3,494 US polygons | B (T4 data, so the link stays in the sandbox) |
| SEC 10-K ↔ Site | Casella / CLH / US Ecology site names; CLH XBRL members | 26 sites | B |
| WM / RSG / WCN / GFL ↔ Site | GHGRP `parent_company` (with %), LMOP owner, state permittee, Title V permittee | GHGRP: WM 262, RSG 177, WCN 48, GFL 30 | B |
| DOJ decree asset ↔ Site | Geocoded street address from the proposed final judgment, plus name | 15 + 9 + 3 LFs, plus transfer stations | B |
| Canada GHGRP ↔ NPRI | NPRI ID column | 83 / 145 landfills non-zero | A; else C |
| Canada ↔ provincial | ECA / AMS / DRAS # by name + coordinates (check GHGRP coordinates against provincial ones) | — | B/C |
| LegalEntity ↔ FMCSA | `legal_name` / `dba_name` / DUNS ↔ GHGRP parent; Canadian GHGRP DUNS / BN | — | C (fuzzy) |

### 5.3 Pitfalls and rules (DESIGN)

1. **Names.** LMOP and GHGRP disagree on 61% of joined names. Legacy brands persist: BFI, Allied, ADS, Santek, WCA, Progressive, Waste Industries. Permittee names are subsidiaries ("Republic Dumpco, Inc."). Keep an alias table keyed by `Site`, populated from every source, and never key on names.
2. **Multiple permits and units per site.** GA lists combined MSW/C&D permits twice with the same capacity. One GHGRP ID can cover two LMOP landfills. NC and TX issue separate permits per unit type. Aggregate capacity at the `Unit` level and de-duplicate before summing.
3. **Owner vs operator vs parent.** Public owner with private operator is common. LMOP has 2,016 operator fills against 2,493 owner fills. Store all three with dates.
4. **Ownership changes.** GHGRP `parent_company` is annual (latest 2023). LMOP owner strings lag; there are 51 major-company mismatches with GHGRP. Override both with dated `Event`s from DOJ decrees, 8-Ks and press releases. Examples: ADS → WM (2020-11) with 15 landfills to GFL; WCA → GFL (2020); US Ecology → Republic (2022).
5. **Coordinates.** Prefer polygon centroids. Known errors: FRS address geocodes; TX 2-decimal coordinates; NY mixed CRS; GA (90, 0) placeholders; BC positive longitudes; Canada GHGRP 100 km error at Cowansville; 42 LMOP/GHGRP pairs more than 10 km apart.
6. **Units and dates.** GHGRP capacity is metric t; LMOP short tons; CA, MI and IL cy (IL "gate cy"); VA converts at 1,000 lb/cy; WCN tons; GFL metric tonnes; Clean Harbors cy. Store native value + unit + as-of date, and convert only in derived views that declare a density.
7. **Closure-year outliers.** GHGRP goes up to 3660, GA 4820, MD 4158. Cap them and flag.

---

## 6. What can be estimated remotely, and how reliably

| Quantity | Method | Inputs (tier) | Reliability | Validation target |
|---|---|---|---|---|
| **Airspace consumed (cy/yr)** | DEM differencing between lidar epochs inside the permitted footprint, minus settlement | 3DEP + older state lidar (T1); footprint polygon | **Medium–high** where two lidar epochs exist; none otherwise | State per-LF cy used: MI, OH, IL, GA, NC, CA (remaining-capacity history from SWIS snapshots) |
| **Tons from volume** | Volume × density | State densities: TX example 944 lb/cy; VA assumes 1,000 lb/cy; OH compaction ratio; FL utilization factor; NC density column | Medium (density is site-specific; ±20% HYP) | GHGRP annual disposal t (scaled sites) |
| **Footprint and active face** | Classify NAIP (0.15–1 m) and Sentinel-2 (10 m; U) for bare soil / cover / vegetation; time-series of footprint growth | NAIP (T1), OSM polygons (T4 → candidate only) | High for boundaries; low for volume | Permit drawings, SWIS acreage |
| **Methane** | Plume-based snapshot rates (Tanager / AVIRIS / EMIT) vs GHGRP modelled | EMIT V002 (T1); Carbon Mapper (T4, research only); TROPOMI regional (U) | Snapshots are intermittent; annualizing needs many overpasses. Cusworth 2024 average = **1.4× GHGRP** | GHGRP HH (2010–2023); Ontario LFG collected |
| **Gas collection and energy** | LFG flow and RNG output inferred from EIA-923 plant generation (monthly) and LMOP project MW / mmscfd | EIA (T1), LMOP (T1) | High for electricity projects; RNG pipeline-injection projects are not in EIA | GHGRP `annual_landfill_gas_flow` |
| **Truck traffic / daily tons** | Annual tons ÷ operating days (GA and OH publish operating days and AMDWR); permit daily limits (PA max daily volume; MA t/day; CA t/day) | State reports (T3) | Medium for daily averages; no peaking data | Scale data (not public) |
| **Fleet capacity by owner** | FMCSA `power_units` by legal entity | FMCSA (T1) | Low–medium (self-reported; MCS-150 updated biennially) | 10-K fleet counts |
| **Leachate generation** | Water balance: precipitation × open/closed area × infiltration factors (HELP model; U) | NOAA (T1), footprint | Low–medium | NPDES DMR flows in ECHO, where leachate is discharged under a permit |

**Volume-error arithmetic** (DESIGN): a 5 cm systematic vertical bias over a 100-acre fill (404,686 m²) is ~20,234 m³ = **26,465 cy**. A 1 Mt/yr site at ~0.70 t/cy uses ~1.43 M cy/yr, so the bias is ~1.9% of one year; random per-point error averages out. The dominant errors are settlement of older lifts (HYP: material over multi-year gaps; test on sites with ≥3 epochs), 5–10-year epoch spacing, side-slope vegetation and cover classification, and footprint mismatch. Use differencing for *multi-year average* consumption and remaining-capacity sanity checks, not annual tracking.

---

## 7. Gaps: what is not public, and the best proxies

| Gap | Why | Best proxy |
|---|---|---|
| Collection routes, stops, lifts, route hours | Private operational data | CBP/QCEW establishments; OEWS wages; FMCSA fleet; NYC CWZ awards; municipal franchise contracts |
| Customer contracts and price per account | Private | NYC BIC caps and CWZ calculator; municipal franchise rate schedules; PPI 562111 (index only) |
| **Actual tip fees paid** (vs posted); volume discounts; special-waste pricing | Private; vertically integrated firms internalize | Posted gate rates (OH, NC, FL, WA, municipal sheets); EREF averages (T4); Economic Census NAPCS landfilling receipts ÷ tons (national implied $/t) |
| **Internal transfer pricing** (collection → own landfill) | Intra-company | 10-K "intercompany revenue" totals; DOJ decrees (vertical foreclosure narrative) |
| Remaining airspace for private sites in PA, WA, OR, IN, NJ, AZ, NV | Not published | DEM differencing; GHGRP design capacity minus cumulative disposal (from `hh_hist_yr_waste_qty`); permit documents; records requests |
| Per-site cell construction schedule and capex; closure / post-closure financial assurance | In permit files, not datasets | FL financial-assurance XLSX (316 facilities; Vd); state permit dockets; 10-K aggregate capping/closure |
| Scale-house transactions, daily peaks, truck mix | Private | Permit daily limits; AMDWR; operating days |
| Waste composition by site | Rare | GHGRP `hh_waste_qty_details` (DOC, waste types); state waste characterization studies (not catalogued here) |
| MRF throughput, residue %, bale sales | Private / paid | EPA RIMOM list (no throughput); NERC MRF commodity value survey (U); SMP via Resource Recycling (T3/T4) |
| GHGRP RY2024+; Quebec per-site tonnage; Canadian methane-regulation reports | Withheld or unpublished | EIP FOIA copy (T3); BAPE reports; access-to-information requests |

---

## 8. Recommended minimum viable corpus (month 1) and at-risk mirrors

### 8.1 GHGRP status finding (V; for the summary)

- **Proposal:** 2025-09-16, 90 FR 44591, "Reconsideration of the Greenhouse Gas Reporting Program". It would remove obligations for most source categories (EPA's page says 46), which **includes Subparts HH and TT**. It would suspend the remaining Subpart W segments until RY2034 and require **no reports for CY2025**. Comments closed 2025-11-03; there were over 50,000.
- **Final rule: none as of 2026-11-30.** The Federal Register API lists no final reconsideration rule. The reginfo target of July 2026 passed.
- **Deadline extensions:** RY2025 went from 2026-03-31 to 2026-10-30 (91 FR 9712, 2026-02-27), then to **2027-03-10** (interim final rule FR 2026-20982, published 2026-10-14). EPA says this leaves room either to finalize "all or most of the proposed rescissions" or to retain reporting.
- **Data:** Envirofacts HH and TT return **0 rows for 2024 and 2025**. EPA's GHGRP page (2026-11-03) still headlines 2023 data and says data are released "in October of each year"; the RY2024 release never happened. EIP obtained RY2024 by FOIA.
- **Implications for FWM:**
  1. Treat HH 2010–2023 as the authoritative public series and mirror every HH/TT table now.
  2. RY2024 exists only as a T3 NGO copy.
  3. RY2025 may never be collected. If reporting is retained, publication would come late 2027 at the earliest.
  4. LMOP's waste-in-place figures depend on HH, so LMOP freezes too.
  5. Methane calibration must shift to plume data plus Ontario and Canadian GHGRP analogues.

### 8.2 Month-1 MVC (DESIGN)

| # | Dataset | Expected size | Purpose |
|---|---|---|---|
| 1 | Envirofacts GHGRP: `pub_dim_facility` (all years) + every `hh_*` and `tt_*` table, 2010–2023 | ~10⁵ rows | Site spine, capacity, disposal history, gas |
| 2 | LMOP `landfilllmopdata.xlsx`, `lmopdata.xlsx`, project files, `national_lmopdata_files_2001-2023.zip` | 2,641 LFs; 23 annual files | Owners, WIP, projects, closed sites |
| 3 | EPA FRS `national_combined.zip` + ECHO `frs_downloads`, `echo_exporter`, `ICIS-AIR`, `rcra`, `case` | ~1.7 GB | ID cross-walk |
| 4 | CalRecycle SWIS 5 exports + RDRS Report 2/5 (2019–2026) | ~6k sites | Best state capacity + flow panel |
| 5 | TX AS-187 (FY2016–24) + `msw-facilities-texas.xls` | — | Capacity + coordinates |
| 6 | MI, OH, IL, NC, GA, VA, MD, WI, IN, NY (annual-report PDFs 2017–24), FL, MA, WA files | ~400 files | State capacity, tonnage, origin, tip fees |
| 7 | SEC FY2025 10-K/40-F for WM, RSG, WCN, CWST, GFL, CLH (+ US Ecology FY2021) | 7 filings | Calibration totals |
| 8 | DOJ decree documents (WM/ADS, RSG/Santek, RSG/Allied 2008, Star Atlantic, WM/Deffenbaugh) | 5 dockets | Market definitions, divested-asset addresses |
| 9 | ECCC GHGRP + NPRI; Ontario Landfills + LFG; BC AMS; Quebec LET list + leachate CSV; StatCan 38-10-0032 | ~0.5 GB | Canadian spine |
| 10 | EIA-860 2025 + EIA-923 2025/2026; EMTS generation CSVs | — | Energy projects |
| 11 | Census CBP 2023, EC 2022 NAPCS, QCEW 2025; BLS PPI/OEWS/CES series listed in §2.8 and §2.12; EIA diesel | — | Cost and price anchors |
| 12 | EPA RIMOM MRF/recycler layers; EFOM v3.1 compost/AD layers | ~2k points | Non-landfill nodes |
| 13 | OSM landfill + transfer-station extract (US/CA) | ~6.4k polygons | **Sandbox only (T4)**: footprint candidates |
| 14 | 3DEP lidar/DEM tiles for the top 50 landfills by HH 2023 disposal, plus any prior state lidar epoch | Per-site tiles | Airspace pilot |

### 8.3 Mirror immediately (at-risk), in priority order

1. **GHGRP HH/TT (Envirofacts + FLIGHT exports)**: final rule pending; RY2024 already withheld. Also capture the EIP RY2024 FOIA files (T3, isolated).
2. **LMOP files**: depend on HH; ICR expires 2026-12-31; 26 months stale.
3. **EPA EFOM v3.1 + AD survey (final), RIMOM layers, Facts & Figures 2018 tables**: low maintenance; no successor.
4. **State files that are overwritten or disappear:** CalRecycle SWIS (live; snapshot weekly to build a remaining-capacity history); TCEQ weekly list; Ohio FDR (older editions already 404); PA legacy PDFs (2019+ already 404); NC edocs bundle; NJ GIS layer; Washington county tip-fee XLSX.
5. **ECHO weekly exports**: ECHO overwrites; history exists only if snapshotted.
6. **BLS discontinued-series histories** (WPU091201 and the paper subindexes ended Jul 2025) and **Microsoft US Building Footprints** (repo archived 2026-10-08).
7. **Canadian bulk CSVs and the Ontario LFG workbook**: low risk under OGL; snapshot quarterly.

Each mirror captures URL, retrieval timestamp, HTTP headers, SHA-256, licence tier and parser version (DESIGN, as in sibling `FMT-DATASRC-1`).

### 8.4 Open questions

1. Will ECCC publish Landfill Methane Regulation reports?
2. Does the EPA RIN Qlik app allow CSV export of D3 prices?
3. Exact units of GHGRP `lndfil_surface_containing_wste`.
4. Which states have a second lidar epoch over the top-50 sites?
5. Can Ohio and Illinois name-only rows be keyed through their permit records?
6. NJ DEP access (blocked to bots) and Oregon out-of-state tonnage by records request.
7. Whether EPA will retroactively publish RY2024 HH data if HH is retained.
