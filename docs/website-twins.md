# What the website's twins are made of

Each twin on [franken-waste.com](https://franken-waste.com) combines three things: US federal data, a design that
fills in what the data does not say, and an engine that computes what happens. This page says which part is which, so a
reader can tell a measurement from a model. It describes the twins as this repository builds them on 2026-12-28,
with the 225 landfills moved in step 1, the 195 added in step 2, and the 3,436 without a ledger added in step 7.
When a twin changes, this page changes with it; an older description is replaced, not kept beside the new one.

## The data

The site publishes only works of the US government (`web/src/extract.ts` cuts them; `AGENTS.md` forbids anything else
in `web/data/`).

| File | What it holds | Source | Coverage |
|---|---|---|---|
| `web/data/fleet.json.br` | Each landfill's name, place, first year, tonnes placed in every year since, waste area, design capacity and filed gas figures; for a traced landfill, what stands above the ground around its footprint on its 6.25 m square and the USGS lidar surveys that ground comes from (step 4), and what it gained between two surveys (step 5) | EPA Greenhouse Gas Reporting Program, subpart HH; for 176 landfills whose filed point misses them, the place from EPA's LMOP record for the same landfill (`web/src/located.json`) | 894 landfills; 743 with gas figures |
| the same file, `plain` | Each other landfill's name, place, whether it still takes waste, and what it takes where its record says | EPA subpart HH, for 441 landfills whose filings do not add up to a ledger; EPA LMOP, for 968 landfills that no subpart HH filing links to; EPA subpart TT, for 185 industrial waste landfills; RCRA, for 27 hazardous waste landfills; EPA's Disaster Debris Recovery Tool, which gathers the states' lists of landfills, for 1,815 more | 3,436 landfills; no tonnes |
| the same file, `dots` | Other mapped landfill locations | LMOP, EIA, RCRA and four other federal record sets | points only, no twin |
| `web/data/terrain.bin.br` | 65 × 65 heights, 25 m apart, around each landfill | USGS elevation | 4,330 landfills |
| `web/data/rain.bin.br` | A year of daily rain at the nearest gauge within 25 km that has all of it: 2025, or 2024 where none has all of 2025. Where no gauge has either, 2025 in the nClimGrid-Daily cell that holds the landfill, or outside that grid the 1 km Daymet cell under it | NOAA; NOAA NCEI nClimGrid-Daily; NASA ORNL DAAC Daymet | 4,330 landfills |
| `web/aerial/<id>.webp`, `<id>.ground` | A 1.6 km square: an aerial photograph at 1.6 m a pixel, and the ground every 6.25 m from the newest USGS lidar over each part of it, or 3DEP's seamless ground where no survey reaches (`web/src/surveyed.ts`, which records each survey and file in `web/src/surveyed.json`) | USDA NAIP, from the Planetary Computer's copy or the USGS service; where NAIP does not fly (Alaska, Hawaii, Puerto Rico), the orthoimagery of the USGS NAIP Plus service; USGS 3DEP | 4,310 landfills |
| `web/aerial/<id>.trees` | Every tree a laser survey met in that square, with its height and crown | USGS lidar | 1,139 landfills |
| `web/aerial/<id>.flights` | At a traced landfill flown twice, the two USGS lidar surveys its gain was measured between, each drawn alone every 6.25 m and kept to the decimetre, the later levelled onto the earlier (`web/src/flights.ts`, which records each file in `web/src/flights.json`) | USGS 3DEP lidar | 1,062 landfills |
| `web/data/flown.json.br` and the `flown` files | One landfill's ground in two lidar surveys, 3 m apart, and the volume between them | USGS lidar projects ME_MidCoast_2021_B21 and ME_MidCentral_B23 | Juniper Ridge Landfill, Maine |

`web/aerial/` stays out of git; `bun src/aerial.ts` fetches it from the Planetary Computer's copy of NAIP and the USGS
map services.

## The engines

Two WebAssembly modules run in the page, and the build runs the same modules to write the numbers each page opens with.

- **The site engine** is `crates/fwaste-verify/examples/site_engine.rs` (`web/engine/engine.wasm`). The figures call its
  twins by name: `fleet`, `terrain`, `storm`, `sweep`, `landfill`, `surveys`, and the quotes.
- **FrankenSim** (`web/engine/landfill.wasm`) runs the machines and living things as physics: the compactor (`Machine`),
  the flare (`Burner`), the trailer's walking floor (`Floor`), trees in the wind (`Trees`), and the gulls. The gulls'
  flights are worked out ahead by `bun run physics` and kept in `gull-flight.json`.

Anything else that moves, such as the haul rigs following their routes, is plain JavaScript.

## Twin by twin

**Atlas** (`web/src/figures/atlas.ts`). *Measured:* where each of the 894 landfills is, when it opened, and the tonnes it
filed each year. The relief is NASA Blue Marble over USGS 3DEP, with Census outlines. *Designed:* the years after the
filings, to 2070, which grow at a rate the reader sets. *Computed by:* the site engine's `fleet` twin, which works out when each landfill
fills.

**Storm** (`figures/storm.ts`). *Measured:* the ground (25 m for the engine; the 6.25 m square, the photograph and any
surveyed trees are only drawn), and a year of daily rain: 2025 at the nearest gauge within 25 km that has all of it,
or all 366 days of 2024 at the 366 landfills where none has, or 2025 in the nClimGrid-Daily cell over the 701 with no
gauge that has either, or outside that grid 2025 in the 1 km Daymet cell under the 186 in Alaska, Hawaii and Puerto
Rico and on nClimGrid cells with no value (steps 2 and 7). It runs at 4,330 landfills: all 894 with a ledger, and the
3,436 drawn by their ground and rain alone (step 7). For a traced landfill the source line adds what stands above the
ground around it on the 6.25 m square, the years its lidar flew, and what it gained between two surveys (steps 4 and
5). The square is centred on the filed point, which misses some
landfills (step 1 below), or on the point that the landfill's LMOP record or list gives. *Designed:* the cell, which
opens on the landfill as traced on its photograph (step 3), on the busiest drainage path of 40 ha or less where at
least half the cell lies on the footprint, and elsewhere on the busiest such path near the middle (`twin.ts`), and the
site plan: pumps, a sump, a tank, two trucks,
and a treatment line that the page opens with down for a week in the wettest spell. *Computed by:* the site engine's
`storm` twin, hour by hour for the year. The tanker's route search is JavaScript.

**Pack** (`figures/pack.ts`). *Measured:* nothing from a filing. The machine is built to the Cat 836K's published
dimensions. *Designed:* the lift, grade, passes, daily tonnes and shift. *Computed by:* FrankenSim's `Machine`, 240 steps
a second, run ahead in a worker. The hours and diesel are JavaScript.

**Space** (`figures/fill.ts`, `figures/mound.ts`). *Measured:* the landfill's filed tonnes for each year, its design
capacity and its area; for a traced landfill, what stands above the ground around it on its 6.25 m square and the
years its USGS lidar flew (step 4), and what it gained between two surveys against the tonnes it filed in between (step
5). The credit sets the measurement beside the volume its filings make by that year at the middle case. *Designed:*
the landfill's shape. `shapeOf` (`models/landfill-ground.ts`) builds a mound on the
filed footprint from area and capacity: 3:1 sides with a 5 m bench every 9 m of rise, a 4.5 % crown, a haul road and a
lined pit. The page's credit says so. Waste goes in at 0.8 t/m³ with 12 % soil, and future years repeat the last filed
rate. *Computed by:* the site engine's `landfill` twin.

**Gas** (`figures/gas.ts`, `figures/mound.ts`). *Measured:* EPA's equation HH-1 inputs as filed: each kind of waste's
methane potential and decay rate, the 2023 methane, and the recovered and emitted figures. *Designed:* the same model
mound; 60 % capture where no recovered figure is filed; where no well count is filed, one well for every 5,000 m², and at least six; the flare's
size. *Computed by:* the site engine's `landfill` twin with gas, and FrankenSim's `Burner` for the flame.

**Lidar** (`figures/flown.ts`). *Measured:* all of it. Two USGS lidar surveys of Juniper Ridge Landfill, flown in 2021–22
and in 2023, and the 1,276,477 m³ net change between them. Picked in its own search box or in any other twin, each of
the 1,061 other traced landfills flown twice (step 5): the two USGS surveys its gain was measured between, each
drawn alone every 6.25 m and the later levelled onto the earlier, measured on 10 m cells, the 161 a side the engine
takes. *Designed:* only presentation: cells one survey missed take the other's height, and changes under 0.5 m draw as
plain ground. *Computed by:* the site engine's `surveys` twin.

**Hero** (`figures/hero.ts`, `figures/landfill.ts`). *Measured:* nothing. *Designed:* an invented side-hill cell
(`models/landfill-cell.ts`) and its ten-minute traffic round. *Computed by:* the quote engine for the offer, and
FrankenSim for the walking floor, the flare, the trees and the gulls.

## Toward a twin of every US landfill

The goal is a twin of every US landfill from federal data: its real ground, photograph, filings and reports, with
physics wherever something moves. The steps below are in order, and each says where it stands.

1. **Put each landfill's square on the landfill.** *225 moved: 176 with a ledger and 49 without. Every ledger landfill whose LMOP point lies outside its square has been judged.* The square is cut around the point
   in the landfill's GHGRP filing. EPA's Landfill Methane Outreach Program (LMOP) gives its own point for the same
   landfill, and the filing links to it. Of the 772 squares, 298 have the LMOP point 0.8 km or more from the filed
   point, which puts it outside the square; 153 have it beyond 1.6 km.

   Neither point is reliably right. In a sample of 48 squares judged by eye, 4 showed no landfill and 3 only an edge of
   one. At Maloy TX, Daviess County IN and Hayes IN the GHGRP square shows the landfill while LMOP is 3 to 7.5 km off;
   at Ontario County NY, McCombs TX and Osage OK it is the other way round. A colour classifier choosing between the two
   squares agreed with the readers on only 18 of 23 pairs, sometimes wrongly and with a wide margin.

   So the photographs decide. The judging is done by Claude, the AI model that maintains this site, in two separate
   passes that do not see each other's answers. In the first round a helper agent looked at both squares for 24
   landfills and the main session looked again. Since then each pair is drawn side by side as "a" and "b" in random
   order, so neither pass knows which square comes from which point, and the key is opened only after both have
   answered. On the 131 pairs of the second round the passes gave the same answer 110 times and never chose opposite
   squares; in the other 21 one pass was unsure, saw no landfill, or saw it in both squares.

   Where both passes saw the landfill only in the LMOP square, `web/src/located.json` moves the twin there and records
   what each square shows: 16 landfills from the first round and 68 from the second. The squares they left showed
   downtown Irving TX and downtown Midland TX, for example, the homes and hills beside Simi Valley CA, and a limestone
   quarry 6.5 km from the Conestoga landfill in Morgantown PA. Las Pulgas, at Camp Pendleton CA, was filed 66 km from
   where it lies, and Salt Lake Valley UT 15 km. The extract takes such a landfill's point, terrain window and rain
   gauge from its LMOP record, and it accepts only the LMOP record the filing itself names. Three more landfills, Apex
   Regional in Las Vegas NV among them (filed 38 km away, its square a highway interchange), were seen only in the LMOP
   square but stay put for now: at the LMOP points of two of them no gauge within 25 km has a whole year of rain, and at
   the third, Camino Real in Sunland Park NM, the relief study has no whole terrain window, so the extract cannot draw
   them there. Some squares show no landfill at either point. The 191
   landfills first drawn in step 2 are cut at the filed point too. On contact sheets of their squares about 20 of the
   first 73 show no landfill plainly (a lakeshore suburb, open water at Baytown TX, forest, desert), and about 35 of the
   118 drawn on gridded rain (towns, fields and forest); they were judged in the third round below.

   The same test now covers the 441 landfills that file under subpart HH without a ledger (step 7). For 141 of them the
   LMOP record their filing names lies outside the square and has a whole terrain window and a year of rain. The main
   session and a separate helper agent judged the 141 blind pairs and gave the same answer 116 times: the landfill only
   in the LMOP square 50 times, only in the filed square 16, in both 9 and in neither 41. 49 of the 50 have moved, 0.8
   to 78 km, half of them 2.5 km or less. Mayaguez PR was filed on Mona Island, 78 km west in the Mona Passage;
   Lexington/Fayette KY in downtown Lexington, 17 km from its landfill; Fajardo PR on open water. The fiftieth, North
   Miramar in San Diego CA, stays at its filed point: LMOP gives it the same point as West Miramar, moved in the first
   round, and one square cannot show which landfill is which. The extract now refuses a move that would bring a
   landfill within 0.5 km of another that files. With the 49 on their landfills, 14 records drawn beside them as other
   landfills are left out as the same ones by step 7's rules: 2 from LMOP, among them Haley Pike, 0.1 km from
   Lexington/Fayette, and 12 from the states' lists, among them the 4 in Puerto Rico, which the lists place at LMOP's
   points. A site in Moncks Corner SC that the states' lists name for construction debris, hidden until now by a filed
   point, is drawn.

   A third round judged every other landfill with a ledger whose filing names an LMOP record outside its square, where
   that record has a whole terrain window: 199 pairs, the landfills of step 2 among them. The main session and a fresh
   helper agent gave the same answer 178 times and again never chose opposite squares: the landfill only in the LMOP
   square 93 times, only in the filed square 37, in both 26 and in neither 22. 92 of the 93 have moved, 0.8 to 50 km,
   half of them 2.3 km or less. Lea County NM was filed among oil pads 50 km from its landfill at Eunice, Otero/Greentree
   NM in Alamogordo 38 km away, Broad Canyon CO in forest 35 km away and Medley FL in a suburb 19 km away. The
   ninety-third, Altamont in California, stays at its filed point, though its square shows hills and wind turbines: the
   answers from the Python studies that the Storm twin is checked against were computed on that window, and they are
   not recomputed here. A landfill moved to its LMOP record now also goes by that record's name when step 7 looks for
   the same landfill in other lists. Toro Energy of Ohio files for American LF, which the states' lists call American
   Landfill Inc, 1.13 km from LMOP's point; the same rule finds Chaffee Landfill 1.39 km from the filing of Waste
   Management of New York, moved in the first round and until now drawn twice. With the 92 on their landfills, 43
   records drawn beside moved landfills as other landfills are left out as the same ones: 42 from the states' lists,
   such as Kirby Canyon CA, 0.0 km from its moved filing, and Jeffco #1 from LMOP, at the same point as Foothills CO.
2. **Give a square to the 195 reporting landfills that had none.** *Done: all 195 drawn.* Each of them has a whole
   1.6 km terrain window in the relief study. What they lacked was rain: the Storm twin replays a year at the nearest
   NOAA gauge within 25 km that has all of that year's daily rain, and none of them had such a gauge for 2025. Each twin
   now replays the newest whole year a gauge within 25 km has, so 73 replay 2024, all 366 days and 8,784 hours of it,
   each on its own photographed square like the rest; their gauges are 4 to 25 km away, 15 km at the median. The other
   122 have no gauge within 25 km with a whole year of either. 118 of them, all in the contiguous states (14 in
   Georgia, 8 each in Texas and Louisiana), now replay 2025 from NOAA's nClimGrid-Daily: daily rain on a grid 1/24
   degree (about 4.6 km) across, which NCEI builds from every station that reported. Each takes the cell that holds its
   filed point. The cell centers are 0.2 to 2.9 km away. Annual rainfall at the 118 sites ranges from 103.9 to
   1,604.5 mm. The two middle totals are 1,085.6 and 1,092.2 mm, giving a median of 1,088.9 mm.
   The grid was checked first against 29 landfills that have a whole 2025 gauge within 3 km. At the
   median the grid's year is 0.98 of the gauge's (0.73 to 1.35), and the two agree day by day with a correlation of
   0.84 (0.27 to 0.96). Most of the worst agreement is the day a storm is filed under: paired with the grid's next
   day, the gauge at Texas 1007852 correlates at 0.70 instead of 0.27, and the one at California 1005092 at 0.90
   instead of 0.54. A twin on the grid names its source as the cell, not a gauge. All 118 have their photographed
   squares. The last 4 are outside that grid, 3 in Hawaii and 1 in Puerto Rico. They replay 2025 from Daymet: daily
   weather on a grid 1 km across over North America, Hawaii and Puerto Rico, which Oak Ridge National Laboratory
   builds from station records and NASA's ORNL DAAC distributes (Daymet Version 4 R1). Each takes the cell under its
   filed point. Their years run from 348.3 mm at West Hawaii Landfill to 1,186.7 mm at Cabo Rojo. Daymet was checked
   against the 10 NOAA gauges that have a whole 2025 within 3 km of a landfill in Alaska, Hawaii or Puerto Rico. At
   the median its year is 1.15 of the gauge's (0.59 to 1.97). Day by day they correlate at 0.51, and at 0.91 (0.60 to
   0.95) when a gauge may file a day's rain under the next morning, as an observer who reads it at dawn does. All 4
   now have their photographed squares, from the USGS NAIP Plus service, since NAIP does not fly Hawaii or Puerto
   Rico.
3. **Find each landfill's footprint.** *Done for the 894 with a ledger, 809 traced where the square shows the
   landfill, and for the 3,416 photographed squares without one: 1,243 traced, 1,081 marked as showing none.* Four
   methods were tried, scored against footprints traced by eye on a 16 by 16 grid of 100 m cells over
   each square:
   - Elevation alone, twice. The region above a morphological opening of the 3DEP square found 139 ha where 22 ha is
     filed (EPA 1000010). Growing the most prominent rise until it matched the filed area traced ridges, a factory and a
     2 ha pile at the four landfills drawn over their photographs.
   - A cell classifier on the photograph's colour and texture and the ground's slope, trained on 46 landfills traced by
     eye. Tested on each landfill with the others as training, its footprints overlapped the traced ones by 0.42 at
     best (intersection over union; a random forest and a boosted model did the same). Capped grass mounds look like
     pasture, and working faces look like quarries.
   - Tracing by eye, by Claude. A helper agent traced 48 landfills in 12 minutes, about 3,100 tokens each. Where it and
     the main session traced the same square without seeing each other's, the footprints overlapped by 0.73 on average
     (0.51 to 0.91).

   Tracing read the photograph well, and the classifier did not, so every landfill with a ledger was traced. Helper
   agents marked the 50 m cells of a 32 by 32 grid that are more than half waste (capped mounds, working faces, lined
   cells; not ponds, stockpiles, borrow pits, buildings, yards or roads) on a sheet that set the NAIP photograph beside
   a hillshade of the 6.25 m 3DEP ground, each with the grid drawn over it and without the filed area. 452 squares show
   the whole landfill, 357 show it running past an edge, 37 show none and 48 were left unsure. A second helper traced
   50 squares drawn at random without seeing the first traces. The two agreed on all 50 about whether a landfill shows,
   and where both marked one, their footprints overlapped by 0.80 on average (median 0.85, lowest 0.31). Both are the
   same model, so that is agreement, not an independent check. Where the whole landfill shows, the traced area is 0.65
   to 1.98 times the filed area from the 10th to the 90th percentile, median 1.19. The 809 footprints are in
   `web/src/footprints.json`, each with the point its square was cut around and the tracer's note, and the extract
   refuses one whose landfill has moved since. The Storm cell opens on the footprint, and the Storm ground draws its
   edge. The next step sets each edge from the 6.25 m ground and the photograph, since a 50 m cell is too coarse for a
   volume.

   The landfills drawn without a ledger were looked at before any was traced. Helper agents judged all 3,416
   photographed squares eight to a sheet, each square's photograph beside its hillshade, in an order shuffled across
   the sources and without the record's name or source: 1,278 show a landfill plainly, 1,059 may show one and 1,079
   show none (step 7 has them by source). A second look at the 64 squares of 8 sheets drawn at random agreed on 50,
   and neither look ever answered yes where the other answered no. The 1,278 were then traced as the ledger landfills
   were, with a note in the brief that many of them are small: 960 show the whole landfill, 283 show it running past
   an edge, 33 were left unsure and 2 show none. A second trace of 30 of them drawn at random agreed on 28 about whether
   a landfill shows, and where both marked one, the footprints overlapped by 0.88 on average (median 0.90, lowest
   0.69). Every look and trace is again the same model, so this too is agreement, not an independent check. The 1,243
   footprints ride in the extract with the others, and Storm opens on them: at least half the cell lies on the
   footprint at 1,239, which is every one where any spot allows it. The 1,081 squares that show no landfill are marked
   `unseen` in the extract, and their Storm source line says that the record's point is likely off the landfill.
   Each look is in `web/src/footprints.json` too; one that found no landfill, or could not tell, carries `glance`.
4. **Stand Space and Gas on the measured landfill.** *Measured at the 2,052 traced landfills, on the newest lidar;
   Space and Gas still draw the model mound.* Where a landfill has a footprint
   and a square, its surface will come from 3DEP and its photograph from NAIP, with the base estimated from the ground
   around it. The measured landfill will replace the model mound. The model mound stays only where no square exists,
   with a credit that says so. The edge alone is not enough: over the 451 landfills a square shows whole, the ground
   above a surface stretched across the footprint from its edge holds the filed tonnes at a median 1.69 t/m³ (0.89 to
   5.19 from the 10th to the 90th percentile), where compacted waste weighs about 0.9 to 1.2. Most fill lies below the
   old grade, or went in after the survey, so the base has to be estimated, not taken from the edge.

   The ground every 6.25 m is now the newest lidar over each square. Asked for a 6.25 m square, the 3DEP elevation
   service does not always serve its newest survey. Matched sample by sample against each survey drawn alone, 1,616
   of the 4,310 squares came back as an older lidar DEM at 1/9 arc-second (about 3 m), flown 2001 to 2024,
   where the newest survey over them is a median 10 years newer; 2,338 came back as their
   newest survey, and 356 matched no one survey. Juniper Ridge's square was its 2010 survey, not the 2021
   and 2023 surveys the Lidar twin shows. `src/surveyed.ts` now asks the service's catalog for every survey over each
   square (the quarter-degree tiles of one project count as one), has the service draw each one alone, and lays them
   newest first, each older one shifted by its median offset where it meets the newer; 3DEP's seamless ground fills
   what no survey reaches. Over a traced landfill and 50 m around it, the newest survey that covers the whole footprint
   is laid instead, levelled on the ground 50 to 200 m out: a landfill grows between surveys, and one drawn from two of
   them would show the fill in between as a cliff where the newer survey ends. 2,052 of the 2,117
   traced footprints lie on one survey that way. 3,761 squares are one survey throughout, 50
   take part of their ground from the seamless layer, and 267 have no lidar at all. Under the footprints, the survey that gives most of the ground flew in 2020 at the median,
   and 93 % of them in 2015 or later. Each ground's SHA-256 is in `src/surveyed.json` with a fingerprint
   of the footprint it was laid for, and the extract refuses a ground or a footprint that does not match.

   `measure` (`twin.ts`) takes the footprint's samples on that ground, lays the smoothest surface through the ground
   just outside them (Laplace's equation, with the square's own edge left free), and counts what stands above that
   surface and what lies below it. The extract does this for the 809 traced landfills with a ledger and the
   1,243 without one; 689 landfills run past the square's edge, by their footprint or by the look at their
   photograph, and for those only the part on the square counts. `tools/decision_checks/measured_reference.py` solves 14 of them directly with SciPy, and the extract's
   figures agree with it to within 0.05 %. 2,000 footprints stand wholly on dated lidar, and
   the page names the years it flew; the others say "USGS 3DEP ground". At the 408 ledger landfills that lie
   wholly on their square, nine tenths or more of the footprint on one survey, the ground above that surface is a
   median 0.62 of the volume the landfill twin's middle case (0.8 t/m³, 12 % soil) gives the tonnes filed up to
   that survey's year, and 0.27 to 1.05 from the 10th to the 90th percentile. The surface through the edge
   cannot see waste below the old grade, so neither figure is the landfill's volume. The drawing comes next: the
   6.25 m surface and its photograph in place of the model mound.
5. **Measure the fill between two lidar surveys at every landfill flown twice.** *Measured at 1,062 traced
   landfills, and the Lidar twin shows each of them.* The Lidar twin
   covers Juniper Ridge. USGS has flown two or more surveys over 557 of the 926 EPA-reporting landfills in the lidar
   study, which so far has compared the 1 m elevation of two surveys at 47 places. Only at Juniper Ridge is the change
   around the edge of the 1 km window near zero (8 mm). Elsewhere the ground at the edge moved 3 to 9 cm between
   surveys, about as much as the average change inside, so most of the apparent fill there is a difference between
   the surveys rather than waste. The next steps are to correct each pair by its edge, to centre each window on the
   landfill once step 1 has placed it, and to read the elevation tiles (about 3.5 MB each) in memory so that nothing
   piles up on disk.

   On the 6.25 m squares that is now done for every traced landfill flown twice. `src/surveyed.ts` compares each pair
   of surveys over a traced footprint whose flights do not overlap (a survey dated by its year or month alone takes
   all of it). `gain` (`twin.ts`) takes the change between the two on the footprint and levels it on a plane fitted to the change 50 to 200 m outside it, after dropping ring
   samples more than 0.5 m from the ring's median (new cells, stockpiles, trees). It refuses where both surveys cover
   less than 98 % of the footprint or the ring keeps fewer than 500 samples. 1,571 pairs at 1,062 landfills qualify
   whose two surveys the catalog gives days for.
   The plane moves the change on the footprint by a median 65 mm, and the ring scatters about it by a median
   140 mm. `tools/decision_checks/surveyed_reference.py` fetches the surveys again for 6 of them and levels
   them with NumPy's least squares; the volumes agree to the cubic metre. For each landfill the extract keeps
   the two surveys flown furthest apart, within its filings where it has a ledger: 794 gained more than
   10,000 m³ between them, 201 sank by more than that, and 67 changed by less. Juniper Ridge gained
   6,734,568 m³ between its 2010 and 2021–22 surveys. At the 102 ledger landfills wholly on their square that
   gained 50,000 m³ or more, between flights dated to the day within the filed years, the tonnes filed between the two
   flights come to a median 1.18 t for each m³ gained (0.95 to 1.58 from the 25th to the 75th
   percentile). Compacted waste with its cover weighs about 0.9 to 1.2 t/m³; settling of the older fill, and waste
   placed outside the footprint, pull the figure either way. The Space credit and Storm's source line give the gain.

   The Lidar twin shows them. `src/flights.ts` asks the 3DEP service again for the two surveys behind each landfill's
   gain, each drawn alone, and refuses a landfill where `gain` on what comes back is not the gain the extract recorded.
   It levels the later survey onto the earlier by the plane `gain` fitted, keeps both to the decimetre in
   `web/aerial/<id>.flights` with each survey's total on the footprint held within half a decimetre (`decimetres`),
   so that a pond a survey flattened to one height does not tip it, and refuses again where the file's change on the
   footprint stands more than 5 m³ from the recorded gain: it stands a median 1 m³ from it, and 4 m³ at most.
   1,062 landfills have the file. The later survey began a median 8 years
   after the earlier ended (0.2 to 23.7). The twin's engine takes 200 cells a side at most, 10 m apart, so each
   square is measured on 161 cells resampled from the 6.25 m samples; the box it opens on, the footprint and 50 m round
   it, reads close to the footprint's gain but not exactly it.
6. **Run Storm on the 6.25 m ground.** *Not started.* The engine runs on the 25 m grid; the finer square is only drawn.
7. **Cover landfills that do not file under subpart HH.** *3,436 drawn for Storm; Space and Gas need tonnes.* The 894
   reporters with a ledger are the landfills large enough to file whose filings add up. 441 more file under subpart HH
   but have no ledger: 363 report an incomplete run of years, 76 have disposed of more than their design holds, and 2
   have an area that does not fit their tonnage. And 1,309 landfills in EPA's Landfill Methane Outreach Program have
   no subpart HH filing linked to them. Each of these now has a Storm twin on its own ground and rain wherever it has
   a whole window and a year of rain, 441 from a filing and 968 from LMOP. It is named as its filing or LMOP record
   names it, and stands on that record's point, or for 49 filings on the LMOP point step 1 moved them to; LMOP's own
   points are not checked. Left out are 316 LMOP landfills with no point. So are 17 LMOP landfills that are most likely ones that file: within 0.5
   km of one (Southern States-Bolton Road and Bolton Road Landfill, 0.18 km apart), or within 3 km and sharing a word
   of its name (Copper Ridge LF and Copper Ridge Landfill, LLC, 0.97 km). And so are 8 within 0.5 km of an LMOP
   landfill drawn before them, such as Tooele Army Depot LF #2 beside #1; the first of each group by LMOP number is
   drawn. Smaller landfills do not file under subpart HH, and LMOP lists only some of them. The states list them, and
   EPA's Disaster Debris Recovery Tool gathers the states' lists into one; subpart TT filings name industrial waste
   landfills, and RCRA reports name hazardous waste landfills. 2,027 more landfills from these have a Storm twin: 185
   from subpart TT, 27 from RCRA and 1,815 from the states' lists, of which 839 take household waste, 971 construction
   and demolition debris, 185 industrial waste and 32 hazardous waste. Each is named and placed as its record names
   and places it, and the filings come first, then RCRA, then the states' lists. 1,581 listed records are left out as
   most likely a landfill already drawn, by the rule LMOP's are: the states' lists name Juniper Ridge, at its filed
   point, as JUNIPER RIDGE LANDFILL - STATE OF MAINE DECD. So are 10 off the map, on Pacific islands it has no part
   for and at Adak and Shemya, out on the Aleutians past its relief; 3 without a whole window and rain; and 4 with no
   point. Of all the landfills drawn without a ledger, 183 replay Daymet's 2025 as in step 2, 168 of them in Alaska.
   3,416 of them now stand on a photographed square and the ground every 6.25 m, fetched as the ledger landfills'
   were, and 334 on the trees a USGS laser survey found there. NAIP shows two squares black, both on bases (Edwards Air
   Force Base CA and the Nevada Test Site NV), so those two stand on the 25 m window alone. Apart from the 49
   moved in step 1, their points are not checked, and most of the squares miss their landfill. On contact sheets of 18 squares from each source, spread
   through its list and judged by Claude in one pass, the landfill shows plainly in 8 from subpart HH, 4 from LMOP, 1
   from the states' lists and 7 from RCRA. Counting squares that may show one, the figures rise to 10, 10, 8 and 10.
   Subpart TT's points are on the
   plant a landfill serves, and its landfill shows in 2 to 4. The rest show towns, farms, woods, desert, an airport
   and a highway interchange. Weighted by the size of each source, 16% to 48% of the 3,474 squares first drawn
   showed their landfill; samples of 18 leave each figure uncertain by several squares. A look at all 3,416 squares
   (step 3) then found the landfill plainly on 1,278 of them, 37%: 78% of those from subpart HH, 50% from LMOP, 42%
   from RCRA, 23% from the states' lists and 18% from subpart TT. 1,059 more may show one, and 1,079 show none. Step 1's method, a second point for the
   same landfill with the photographs deciding, has moved 49 of the filings and is the way to move the rest. They have no years of tonnes, so they have no
   column on the map, and Space and Gas do not run on them; LMOP's own figures (waste in place, the tonnes it accepts
   a year, its design) could seed both. Most of the map's other points are not landfills: transfer stations,
   compost sites, recyclers and the like. 286 of EIA's 329 landfill gas power plants stand within 2 km of a landfill
   with a twin.
8. **Replace the hero's invented cell with a real one.** *Not started.*
