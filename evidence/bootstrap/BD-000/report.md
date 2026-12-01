# GATE-DATA-01 capture report (BD-000)

- Run: `week1-20261201`; 316 captured responses, 2026-12-01T05:29:38Z to 2026-12-01T05:48:39Z (deadline 2026-12-31: met).
- Verified from the WARC bytes only; nothing was re-fetched.
- Families in the gate list complete: **yes**.

## 1. EPA GHGRP Subparts HH (MSW landfills) and TT (industrial waste landfills): every Envirofacts table, all public reporting years (2010-2023), plus the facility dimension (`epa.ghgrp_hh_tt`, T1, in the gate list)

- Status: **complete**. At risk: GHGRP reporting change and rescission proposal; RY2024 withheld by EPA (plan §48.2, R3 §8.1). Alternate: EPA GHGRP data sets page (annual summary spreadsheets) and FLIGHT; RY2024 only via the EIP FOIA release (family 2).

| Table | Server count | Rows received | Identical rows in source | Rows on two pages | Pages | Complete |
|---|---|---|---|---|---|---|
| `hh_subpart_level_information` | 16484 | 16484 | 0 | 0 | 2 | yes |
| `hh_landfill_info` | 16444 | 16444 | 0 | 0 | 2 | yes |
| `hh_gas_collection_system_detls` | 12176 | 12176 | 0 | 0 | 2 | yes |
| `hh_gas_collection_mnthly_detls` | 6083 | 6083 | 252 | 0 | 1 | yes |
| `hh_ann_waste_disposal_qty` | 116619 | 116619 | 0 | 0 | 12 | yes |
| `hh_hist_yr_waste_qty` | 689312 | 689312 | 2 | 0 | 69 | yes |
| `hh_hist_yr_waste_qty_detl` | 557163 | 557163 | 0 | 0 | 56 | yes |
| `hh_hist_waste_qty_method` | 27203 | 27203 | 0 | 0 | 3 | yes |
| `hh_waste_qty_details` | 155022 | 155022 | 0 | 0 | 16 | yes |
| `hh_cover_type_details` | 26341 | 26341 | 0 | 0 | 3 | yes |
| `hh_active_aeration_sys_detls` | 4 | 4 | 0 | 0 | 1 | yes |
| `tt_subpart_ghg_info` | 8821 | 8821 | 0 | 0 | 1 | yes |
| `tt_landfill_details` | 3082 | 3082 | 0 | 0 | 1 | yes |
| `tt_lf_gas_coll_details` | 132 | 132 | 0 | 0 | 1 | yes |
| `tt_waste_depth_details` | 0 | 0 | 0 | 0 | 1 | yes |
| `tt_wastestream_detls` | 11156 | 11156 | 0 | 0 | 2 | yes |
| `tt_hist_waste_method` | 329834 | 329834 | 128 | 0 | 33 | yes |
| `pub_dim_facility` | 136005 | 136005 | 0 | 0 | 14 | yes |

| Plan check | Plan states | Server count | Captured rows | Agrees |
|---|---|---|---|---|
| hh_landfill_info where reporting_year=2023 (plan §36 E201: 1,125 MSW landfills in RY2023) | 1125 | 1125 | 1125 | yes |
| hh_ann_waste_disposal_qty where reporting_year=2023 (R3 §2.1: 13,146 rows in RY2023) | 13146 | 13146 | 13146 | yes |
| hh_hist_yr_waste_qty where reporting_year=2023 (R3 §2.1: 32,877 rows in RY2023) | 32877 | 32877 | 32877 | yes |

## 2. Environmental Integrity Project FOIA release of GHGRP RY2024: Envirofacts views export, summary workbook, close-out letter (`eip.ghgrp_ry2024`, T3, isolated, in the gate list)

- Status: **complete**. At risk: Third-party Google Drive folder with no stated licence or retention. Alternate: None for RY2024 while EPA withholds it; a later EPA publication would supersede.
- Not captured: RY24_HTML_Submissions and RY24_XML_Submissions (per-facility submission folders) are not enumerated in week 1; EF_Views_20251027.zip carries the tabular views.

| URL | Status | Bytes | SHA-256 (first 16) | Served name |
|---|---|---|---|---|
| https://environmentalintegrity.org/2024-greenhouse-gas-reporting-program-data/ | 200 | 233703 | 1f4669af5b78446b |  |
| https://drive.google.com/embeddedfolderview?id=1ACGjP7VoyEfteeVS-kgPBz3etfBQXY-u | 200 | 3887 | 1e14b7312b95e124 |  |
| https://drive.google.com/embeddedfolderview?id=1IjJdQ83jDj416rKbiUk_swXv8952j8Jr | 200 | 3623 | 7bf4f0b8a2474587 |  |
| https://drive.usercontent.google.com/download?id=1qdGIkGnqFgbv0CHDIbieIBtQByNdNPxi&export=download&confirm=t | 200 | 2650060820 | 1fdebb52415dc9fc | EF_Views_20251027.zip |
| https://drive.usercontent.google.com/download?id=12fJLtZ8vTwKU5Abw5HIxJz9wFe_Rc8dr&export=download&confirm=t | 200 | 1050097 | eca85a0811eaec70 | 2025-EPA-07958 Close Out Letter (SL).pdf |
| https://drive.usercontent.google.com/download?id=1mxxTjqoLaerk7WSfCUrowsIEKRZ7sEXJ&export=download&confirm=t | 200 | 1309156 | cb8908a88b340947 | 2024_GHGRP_Direct_Emitter_Summary_Data_EIP.xlsx |

## 3. EPA LMOP landfill and LFG energy project database: landfill, project and composite workbooks (Sep 2024) and the 2001-2023 history archive (`epa.lmop`, T1, in the gate list)

- Status: **complete**. At risk: LMOP information-collection approval (ICR 1849.10, OMB 2060-0446) expires 2026-12-31. Alternate: Internet Archive snapshots of the same epa.gov URLs.

| URL | Status | Bytes | SHA-256 (first 16) | Served name |
|---|---|---|---|---|
| https://www.epa.gov/lmop/lmop-landfill-and-project-database | 200 | 68419 | f5d6b71a049efca8 |  |
| https://www.epa.gov/lmop/landfill-technical-data | 200 | 64342 | 60ffad70f9431005 |  |
| https://www.epa.gov/lmop/landfill-gas-energy-project-data | 200 | 78387 | 1d9695bbb278e59a |  |
| https://www.epa.gov/lmop/voluntary-data-collection-lmop-partners | 200 | 66388 | 52615bcd69b41219 |  |
| https://www.epa.gov/system/files/documents/2024-09/landfilllmopdata.xlsx | 200 | 768750 | 2fc1d72ca9c022fb |  |
| https://www.epa.gov/system/files/documents/2024-09/lmopdata.xlsx | 200 | 787132 | a5c8bea26e7b5f6e |  |
| https://www.epa.gov/system/files/documents/2024-09/candlfslmopdata.xlsx | 200 | 132985 | 2078bb74d5aed0d7 |  |
| https://www.epa.gov/system/files/documents/2024-09/opprjslmopdata-detailed.xlsx | 200 | 216052 | 9bb0cb4d50c4544f |  |
| https://www.epa.gov/system/files/documents/2024-09/opprjslmopdata-aggregated.xlsx | 200 | 110761 | dc6b61417de738cb |  |
| https://www.epa.gov/system/files/documents/2024-09/underconsplannedlmopdata.xlsx | 200 | 49946 | 6dccad85caf6b54b |  |
| https://www.epa.gov/system/files/documents/2024-09/lmopcompositedata.xlsx | 200 | 1465367 | f6c5354c244e5b23 |  |
| https://www.epa.gov/system/files/other-files/2024-03/national_lmopdata_files_2001-2023.zip | 200 | 10676293 | 3dfe8a3adc948280 |  |

## 4. EPA Excess Food Opportunities Map v3.1 data download (file geodatabase: AD, composting, food banks, generator estimates) (`epa.efom`, T1, in the gate list)

- Status: **complete**. At risk: Program pages under review; the AD survey is EPA's final collection. Alternate: EFOM web map layers on EPA's GeoPlatform.

| URL | Status | Bytes | SHA-256 (first 16) | Served name |
|---|---|---|---|---|
| https://www.epa.gov/sustainable-management-food/excess-food-opportunities-map | 200 | 67961 | 779a18af6a9ff5a0 |  |
| https://www.arcgis.com/sharing/rest/content/items/62103e6a6f004217b9ee49fdfd1c2615?f=json | 200 | 2110 | 0b218c20fb78b85a |  |
| https://www.arcgis.com/sharing/rest/content/items/62103e6a6f004217b9ee49fdfd1c2615/data | 200 | 219677215 | 10b53e246c458c1b | ExcessFoodPublic_USTer_2024_R9.zip |

## 5. EPA anaerobic digestion data collection project: survey reports 2015-2019 data years (`epa.ad_survey`, T1)

- Status: **complete**. At risk: Final collection (R3 §2.4); the facility layer is also in the EFOM geodatabase. Alternate: EFOM AD facility layer (family epa.efom).

| URL | Status | Bytes | SHA-256 (first 16) | Served name |
|---|---|---|---|---|
| https://www.epa.gov/anaerobic-digestion/anaerobic-digestion-data-collection-project | 200 | 63597 | 1b6783f1e4705b15 |  |
| https://www.epa.gov/sites/default/files/2018-08/documents/ad_data_report_final_508_compliant_no_password.pdf | 200 | 5274249 | 2c618bd989c08ca1 |  |
| https://www.epa.gov/sites/default/files/2019-09/documents/ad_data_report_v10_-_508_comp_v1.pdf | 200 | 3331113 | cdf9f398eb9f8bcb |  |
| https://www.epa.gov/sites/default/files/2021-02/documents/2021_final_ad_report_feb_2_with_links.pdf | 200 | 1811314 | 45044308262fe246 |  |
| https://www.epa.gov/system/files/documents/2023-04/Anaerobic_Digestion_Facilities_Processing_Food_Waste_in_the_United_States_2019_20230404_508.pdf | 200 | 3186347 | d45eb20f36cfd658 |  |

## 6. EPA Recycling Infrastructure and Market Opportunities Map: nine facility layers (MRFs, electronics, glass, paper, plastics, textiles, wood) (`epa.rimom`, T1, in the gate list)

- Status: **complete**. At risk: Map v2.0 maintained by a program under review. Alternate: EPA GeoPlatform item for the same layers.

| Layer | Server count | Features | Distinct ids | Plan states | Complete |
|---|---|---|---|---|---|
| 0 ElectronicsRecyclers | 772 | 772 | 772 |  | yes |
| 1 GlassRecyclingFacilities | 31 | 31 | 31 |  | yes |
| 2 GlassSecondaryProcessors | 52 | 52 | 52 |  | yes |
| 3 MRFs | 421 | 421 | 421 | 421 | yes |
| 4 PaperRecyclingFacilities | 57 | 57 | 57 |  | yes |
| 5 PlasticRecyclingFacilities | 203 | 203 | 203 |  | yes |
| 6 TextilesRecyclingFacilities | 77 | 77 | 77 |  | yes |
| 7 WoodRecyclingFacilities | 122 | 122 | 122 |  | yes |
| 8 WoodSecondaryProcessors | 15 | 15 | 15 |  | yes |

| URL | Status | Bytes | SHA-256 (first 16) | Served name |
|---|---|---|---|---|
| https://epa.gov/circulareconomy/recycling-infrastructure-and-market-opportunities-map | 200 | 68657 | e30b3bd6ac52c3a2 |  |

## 7. EPA Facts and Figures about Materials, Waste and Recycling: 2018 data year tables, figures and fact sheet (`epa.ff2018`, T1)

- Status: **complete**. At risk: Latest data year is still 2018; the promised revised report has not appeared. Alternate: Internet Archive snapshots of the same URLs.

| URL | Status | Bytes | SHA-256 (first 16) | Served name |
|---|---|---|---|---|
| https://www.epa.gov/facts-and-figures-about-materials-waste-and-recycling/national-overview-facts-and-figures-materials | 200 | 121313 | e4e67bce92853f3b |  |
| https://www.epa.gov/facts-and-figures-about-materials-waste-and-recycling/advancing-sustainable-materials-management | 200 | 65490 | aa832e0a567fced2 |  |
| https://www.epa.gov/sites/default/files/2021-01/documents/2018_tables_and_figures_dec_2020_fnl_508.pdf | 200 | 8221927 | 0bbfe7f494a7c5a2 |  |
| https://www.epa.gov/sites/default/files/2021-01/documents/2018_ff_fact_sheet_dec_2020_fnl_508.pdf | 200 | 5094287 | 94f6dde3c2305431 |  |

## 8. CalRecycle SWIS facility export snapshot: sites, activities, operators, owners, waste types (CSV) (`ca.swis`, T3, in the gate list)

- Status: **complete**. At risk: Live export overwritten nightly; no vintages are kept. Alternate: SWIS per-facility pages (one snapshot per facility).

| URL | Status | Bytes | SHA-256 (first 16) | Served name |
|---|---|---|---|---|
| https://www2.calrecycle.ca.gov/SolidWaste/Site/DataExport | 200 | 44500 | 8e99811a355a8280 |  |
| https://www2.calrecycle.ca.gov/SolidWaste/Site/SitesExports?format=2 | 200 | 5177332 | 1ccb011ccc442d34 | Sites.csv |
| https://www2.calrecycle.ca.gov/SolidWaste/Site/SiteActivityExports?format=2 | 200 | 4008600 | eda2df6b944d357b | SiteActivities.csv |
| https://www2.calrecycle.ca.gov/SolidWaste/Site/SiteOperatorsExports?format=2 | 200 | 2145758 | 6d6f41feaa6b12c6 | SiteOperators.csv |
| https://www2.calrecycle.ca.gov/SolidWaste/Site/SiteOwnersExports?format=2 | 200 | 2650284 | 35fafafe2b6f7301 | SiteOwners.csv |
| https://www2.calrecycle.ca.gov/SolidWaste/Site/SiteWasteExports?format=2 | 200 | 3680046 | 2e1d8f27d2e69b72 | SiteWaste.csv |

## 9. TCEQ list of MSW facilities in Texas (weekly XLS) (`tx.msw_facilities`, T3)

- Status: **complete**. At risk: Overwritten weekly. Alternate: TCEQ Central Registry per-facility records.

| URL | Status | Bytes | SHA-256 (first 16) | Served name |
|---|---|---|---|---|
| https://www.tceq.texas.gov/assets/public/permitting/waste/msw/msw-facilities-texas.xls | 200 | 857600 | 9c0dab4d87b3dc11 |  |

## 10. EPA ECHO weekly bulk exports: facility exporter, enforcement cases, RCRA, NPDES, ICIS-Air, FRS (`epa.echo`, T1, in the gate list)

- Status: **complete**. At risk: Weekly files replaced in place; no back vintages. Alternate: ECHO web services (per-facility queries).

| URL | Status | Bytes | SHA-256 (first 16) | Served name |
|---|---|---|---|---|
| https://echo.epa.gov/tools/data-downloads | 200 | 99966 | ea5ddf991eae2a2b |  |
| https://echo.epa.gov/files/echodownloads/echo_exporter.zip | 200 | 448423429 | 2f5caed74c958214 |  |
| https://echo.epa.gov/files/echodownloads/case_downloads.zip | 200 | 81325112 | 1b7aac20238e0782 |  |
| https://echo.epa.gov/files/echodownloads/rcra_downloads.zip | 200 | 118914107 | f1c289a446689d37 |  |
| https://echo.epa.gov/files/echodownloads/npdes_downloads.zip | 200 | 360517695 | 6d74d96ae82588aa |  |
| https://echo.epa.gov/files/echodownloads/ICIS-AIR_downloads.zip | 200 | 70079145 | 95f208bbaf10884c |  |
| https://echo.epa.gov/files/echodownloads/frs_downloads.zip | 200 | 375711220 | 8d92a808cc5cb90a |  |
