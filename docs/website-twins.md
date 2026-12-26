# What the website's twins are made of

Each twin on [franken-waste.com](https://franken-waste.com) combines three things: US federal data, a design that
fills in what the data does not say, and an engine that computes what happens. This page says which part is which, so a
reader can tell a measurement from a model. It describes the site as deployed on 2026-12-26 (web code at `b3ed609`).
When a twin changes, this page changes with it; an older description is replaced, not kept beside the new one.

## The data

The site publishes only works of the US government (`web/src/extract.ts` cuts them; `AGENTS.md` forbids anything else
in `web/data/`).

| File | What it holds | Source | Coverage |
|---|---|---|---|
| `web/data/fleet.json.br` | Each landfill's name, place, first year, tonnes placed in every year since, waste area, design capacity and filed gas figures | EPA Greenhouse Gas Reporting Program, subpart HH | 894 landfills; 743 with gas figures |
| the same file, `dots` | Other mapped landfill locations | LMOP, EIA, RCRA and four other federal record sets | points only, no twin |
| `web/data/terrain.bin.br` | 65 × 65 heights, 25 m apart, around each landfill | USGS elevation | 699 landfills |
| `web/data/rain.bin.br` | Daily rain for 2025 at the nearest gauge with a whole year | NOAA | 699 landfills |
| `web/aerial/<id>.webp`, `<id>.ground` | A 1.6 km square: an aerial photograph at 1.6 m a pixel, and the ground every 6.25 m | USDA NAIP; USGS 3DEP | 699 landfills |
| `web/aerial/<id>.trees` | Every tree a laser survey met in that square, with its height and crown | USGS lidar | 58 landfills |
| `web/data/flown.json.br` and the `flown` files | One landfill's ground in two lidar surveys, 3 m apart, and the volume between them | USGS lidar projects ME_MidCoast_2021_B21 and ME_MidCentral_B23 | Juniper Ridge Landfill, Maine |

`web/aerial/` stays out of git; `bun src/aerial.ts` fetches it from the USGS map services.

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
surveyed trees are only drawn), and the 2025 daily rain. *Designed:* the cell, which opens on the wettest drainage path
of 40 ha or less (`twin.ts`), and the site plan: pumps, a sump, a tank, two trucks, and a treatment line that the page
opens with down for a week in the wettest spell. *Computed
by:* the site engine's `storm` twin, hour by hour for the year. The tanker's route search is JavaScript.

**Pack** (`figures/pack.ts`). *Measured:* nothing from a filing. The machine is built to the Cat 836K's published
dimensions. *Designed:* the lift, grade, passes, daily tonnes and shift. *Computed by:* FrankenSim's `Machine`, 240 steps
a second, run ahead in a worker. The hours and diesel are JavaScript.

**Space** (`figures/fill.ts`, `figures/mound.ts`). *Measured:* the landfill's filed tonnes for each year, its design
capacity and its area. *Designed:* the landfill's shape. `shapeOf` (`models/landfill-ground.ts`) builds a mound on the
filed footprint from area and capacity: 3:1 sides with a 5 m bench every 9 m of rise, a 4.5 % crown, a haul road and a
lined pit. The page's credit says so. Waste goes in at 0.8 t/m³ with 12 % soil, and future years repeat the last filed
rate. *Computed by:* the site engine's `landfill` twin.

**Gas** (`figures/gas.ts`, `figures/mound.ts`). *Measured:* EPA's equation HH-1 inputs as filed: each kind of waste's
methane potential and decay rate, the 2023 methane, and the recovered and emitted figures. *Designed:* the same model
mound; 60 % capture where no recovered figure is filed; where no well count is filed, one well for every 5,000 m², and at least six; the flare's
size. *Computed by:* the site engine's `landfill` twin with gas, and FrankenSim's `Burner` for the flame.

**Lidar** (`figures/flown.ts`). *Measured:* all of it. Two USGS lidar surveys of Juniper Ridge Landfill, flown in 2021–22
and in 2023, and the 1,276,477 m³ net change between them. *Designed:* only presentation: cells one survey missed take the other's
height, and changes under 0.5 m draw as plain ground. *Computed by:* the site engine's `surveys` twin.

**Hero** (`figures/hero.ts`, `figures/landfill.ts`). *Measured:* nothing. *Designed:* an invented side-hill cell
(`models/landfill-cell.ts`) and its ten-minute traffic round. *Computed by:* the quote engine for the offer, and
FrankenSim for the walking floor, the flare, the trees and the gulls.

## Toward a twin of every US landfill

The goal is a twin of every US landfill from federal data: its real ground, photograph, filings and reports, with
physics wherever something moves. The steps below are in order, and each says where it stands.

1. **Find each landfill's footprint from federal data.** *Not done.* Two tries used elevation alone, and both failed:
   - The first took the region standing above a morphological opening of the 3DEP square. It found 139 ha where 22 ha
     is filed (EPA 1000010), and 247 ha with a 128 m "height" where 54 ha is filed (EPA 1000046).
   - The second grew the most prominent rise near the filed point until its area matched the filing. Drawn over the
     photographs, it was wrong at all four landfills inspected. It traced ridges beside a canyon fill (1000046), a
     factory across a river from the landfill (1000090), one old mound beside the lined cells (1000010), and a 2 ha
     pile (1000287).

   The filed point is often off the waste, and relief and buildings stand higher than the landfill. Canyon fills and
   cells dug below grade have no rise at all. Yet every photograph shows its landfill plainly: graded bare soil,
   benches, lined cells and haul roads. The next method will read the photograph, with the elevation and the filed area
   as checks. It will be checked against Juniper Ridge, whose surveys show where the ground was filled, and by eye
   against the photographs.
2. **Stand Space and Gas on the measured landfill.** *Not started; depends on step 1.* Where a landfill has a footprint
   and a square, its surface will come from 3DEP and its photograph from NAIP, with the base estimated from the ground
   around it. The measured landfill will replace the model mound. The model mound stays only where no square exists,
   with a credit that says so.
3. **Measure the fill between two lidar surveys at every landfill flown twice.** *One landfill so far.* The Lidar twin
   covers Juniper Ridge. Extending it needs two surveys' point clouds per landfill. That waits for disk room: the
   working disk has under 40 GB free.
4. **Run Storm on the 6.25 m ground.** *Not started.* The engine runs on the 25 m grid; the finer square is only drawn.
5. **Cover landfills that do not file under subpart HH.** *Not started.* The 894 reporters are the landfills large
   enough to file. The map's other points have no twin.
6. **Replace the hero's invented cell with a real one.** *Not started.*
