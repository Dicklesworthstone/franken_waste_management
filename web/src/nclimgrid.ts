/**
 * Daily rain for 2025 where no gauge has it: NOAA's nClimGrid-Daily, a grid of the contiguous states 1/24° (about
 * 4.6 km) across, built by NCEI from every station that reported. A storm twin replays the nearest gauge within 25 km
 * that has a whole year; for a landfill with a whole terrain window and no such gauge, the extract takes this file's
 * year for the grid cell under the middle of the window instead. It does the same for every LMOP landfill (src/located.json
 * may move a filing's square to the LMOP point EPA links to it, and the landfills that file nothing are drawn from LMOP)
 * and for every landfill the storm study holds from EPA's Disaster Debris Recovery Tool, subpart TT and RCRA.
 *
 *   bun src/nclimgrid.ts <studies folder> <storm.json> <out.json>
 *
 * It asks NCEI's THREDDS subset service for one point of each month's file (ncdd-2025MM-grd-scaled.nc), so it reads
 * about 30 KB for each landfill and nothing else. Hawaii, Alaska and Puerto Rico are outside the grid and are reported,
 * as is any point whose cell has no value (water). Where <out.json> already holds a landfill's cell for the same point, it is
 * kept and not asked for again. The file stays out of git, under data/.
 */
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

const YEAR = 2025;
const THREDDS = "https://www.ncei.noaa.gov/thredds/ncss/grid/nclimgrid-daily";
const DAYS = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

const [studies, stormPath, out] = process.argv.slice(2);
if (!studies || !stormPath || !out) throw Error("Usage: bun src/nclimgrid.ts <studies folder> <storm.json> <out.json>");
const storm = (await Bun.file(stormPath).json()) as { records: Record<string, { source: string; full?: boolean; point: [number, number]; rain?: Record<string, unknown[]> }> };
const airspace = (await Bun.file(join(studies, "airspace.json")).json()) as { records: Record<string, unknown> };

/** Landfills that the extract could draw but for rain: a whole window, and no gauge within 25 km with a whole 2025 or 2024. */
const OTHERS = new Set(["lmop", "ddrt", "tt", "rcra"]);
const wanted = [...Object.keys(airspace.records), ...Object.keys(storm.records).filter((id) => OTHERS.has(storm.records[id]!.source))]
  .filter((id) => {
    const s = storm.records[id];
    return s?.full && !["2025", "2024"].some((y) => s.rain?.[y]?.[0]);
  })
  .sort();

/** One month at one point, as tenths of a millimetre a day, and the cell NCEI answered for. */
async function month(m: number, [lon, lat]: [number, number]) {
  const mm = String(m + 1).padStart(2, "0");
  const end = String(DAYS[m]).padStart(2, "0");
  const url = `${THREDDS}/${YEAR}/ncdd-${YEAR}${mm}-grd-scaled.nc?var=prcp&latitude=${lat}&longitude=${lon}&time_start=${YEAR}-${mm}-01T00:00:00Z&time_end=${YEAR}-${mm}-${end}T00:00:00Z&accept=csv`;
  for (let attempt = 1; ; attempt++) {
    const res = await fetch(url, { headers: { "User-Agent": "site-check" }, signal: AbortSignal.timeout(60_000) }).catch((e: Error) => e);
    if (res instanceof Response && res.ok) {
      const rows = (await res.text()).trim().split("\n").slice(1).map((line) => line.split(","));
      if (rows.length !== DAYS[m]) throw Error(`${url}: ${rows.length} days, not ${DAYS[m]}`);
      rows.forEach((r, d) => {
        if (!r[0]!.startsWith(`${YEAR}-${mm}-${String(d + 1).padStart(2, "0")}`)) throw Error(`${url}: day ${d + 1} is ${r[0]}`);
      });
      const cell: [number, number] = [Number(rows[0]![3]), Number(rows[0]![2])];
      const tenths = rows.map((r) => (r[4] === "NaN" || r[4] === "" ? NaN : Math.round(Number(r[4]) * 10)));
      return { cell, tenths };
    }
    // Outside the grid the service answers 400; that is an answer, not a fault.
    if (res instanceof Response && res.status === 400) return undefined;
    if (attempt === 4) throw Error(`${url}: ${res instanceof Response ? res.status : res.message}`);
    await Bun.sleep(2000 * attempt);
  }
}

type Cell = { asked: [number, number]; cell: [number, number]; rain: string };
const had: Record<string, Cell> = existsSync(out) ? JSON.parse(readFileSync(out, "utf8")).cells : {};
const cells: Record<string, Cell> = {};
for (const id of wanted) {
  const old = had[id];
  if (old && old.asked[0] === storm.records[id]!.point[0] && old.asked[1] === storm.records[id]!.point[1]) cells[id] = old;
}
const kept = Object.keys(cells).length;
const asking = wanted.filter((id) => !cells[id]);
const outside: string[] = [];
const empty: string[] = [];
let next = 0;
let fetched = 0;
function save() {
  const sorted = Object.fromEntries(Object.keys(cells).sort().map((id) => [id, cells[id]!]));
  mkdirSync(dirname(out!), { recursive: true });
  writeFileSync(out!, JSON.stringify({ source: `NOAA NCEI nClimGrid-Daily, ${THREDDS}/${YEAR}/ncdd-${YEAR}MM-grd-scaled.nc`, year: YEAR, unit: "0.1 mm a day", cells: sorted }));
}
async function worker() {
  while (next < asking.length) {
    const id = asking[next++]!;
    const asked = storm.records[id]!.point;
    const months = [];
    for (let m = 0; m < 12; m++) months.push(await month(m, asked));
    if (months.some((x) => !x)) { outside.push(id); continue; }
    const tenths = months.flatMap((x) => x!.tenths);
    if (tenths.length !== 365) throw Error(`${id}: ${tenths.length} days`);
    if (tenths.some((v) => !Number.isFinite(v) || v < 0 || v > 32767)) { empty.push(id); continue; }
    const raw = Buffer.alloc(730);
    tenths.forEach((v, i) => raw.writeInt16LE(v, i * 2));
    cells[id] = { asked, cell: months[0]!.cell, rain: raw.toString("base64") };
    // A long run keeps what it has, so a rerun takes up where this one stopped.
    if (++fetched % 25 === 0) save();
  }
}
await Promise.all(Array.from({ length: 10 }, worker));
save();
console.log(`${wanted.length} landfills without a gauge (${kept} kept from ${out}): ${Object.keys(cells).length} with a year of grid rain, ${outside.length} outside the grid (${outside.join(" ")}), ${empty.length} on cells with no value (${empty.join(" ")})`);
