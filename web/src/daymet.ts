/**
 * Daily rain for 2025 where neither a gauge nor nClimGrid-Daily has it: Daymet, NASA's grid of daily weather 1 km
 * across over North America, Hawaii and Puerto Rico, built at Oak Ridge National Laboratory from station records and
 * distributed by NASA's ORNL DAAC (Thornton et al., Daymet Version 4 R1, 2022). nClimGrid-Daily covers only the
 * contiguous states, so this is how a landfill in Alaska, Hawaii or Puerto Rico, or on a coastal nClimGrid cell with no
 * value, gets its year. The extract takes this file's year for a landfill with a whole terrain window, no gauge within
 * 25 km with a whole 2025 or 2024, and no nClimGrid cell.
 *
 *   bun src/daymet.ts <studies folder> <storm.json> <nclimgrid.json> <out.json>
 *
 * It asks Daymet's single-pixel service for the 1 km cell under the middle of each window, about 5 KB a landfill. Where
 * <out.json> already holds a landfill's cell for the same point, it is kept and not asked for again. The file stays out
 * of git, under data/.
 */
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

const YEAR = 2025;
const DAYMET = "https://daymet.ornl.gov/single-pixel/api/data";

const [studies, stormPath, gridPath, out] = process.argv.slice(2);
if (!studies || !stormPath || !gridPath || !out) throw Error("Usage: bun src/daymet.ts <studies folder> <storm.json> <nclimgrid.json> <out.json>");
const storm = (await Bun.file(stormPath).json()) as { records: Record<string, { source: string; full?: boolean; point: [number, number]; rain?: Record<string, unknown[]> }> };
const airspace = (await Bun.file(join(studies, "airspace.json")).json()) as { records: Record<string, unknown> };
const gridded = (await Bun.file(gridPath).json()) as { cells: Record<string, { asked: [number, number] }> };

/** Landfills the extract could draw but for rain: a whole window, no gauge with a whole 2025 or 2024, no nClimGrid cell. */
const OTHERS = new Set(["lmop", "ddrt", "tt", "rcra"]);
const wanted = [...Object.keys(airspace.records), ...Object.keys(storm.records).filter((id) => OTHERS.has(storm.records[id]!.source))]
  .filter((id) => {
    const s = storm.records[id];
    const cell = gridded.cells[id];
    return s?.full && !["2025", "2024"].some((y) => s.rain?.[y]?.[0]) && !(cell && cell.asked[0] === s.point[0] && cell.asked[1] === s.point[1]);
  })
  .sort();

/** A year at one point, as tenths of a millimetre a day, or nothing where Daymet has no cell (the sea, or off its grids). */
async function year([lon, lat]: [number, number]) {
  const url = `${DAYMET}?lat=${lat}&lon=${lon}&vars=prcp&years=${YEAR}&format=csv`;
  for (let attempt = 1; ; attempt++) {
    const res = await fetch(url, { headers: { "User-Agent": "site-check" }, signal: AbortSignal.timeout(60_000) }).catch((e: Error) => e);
    if (res instanceof Response && res.ok) {
      const text = await res.text();
      const lines = text.split("\n").map((l) => l.trim());
      const head = lines.indexOf("year,yday,prcp (mm/day)");
      if (head < 0) return undefined;
      const rows = lines.slice(head + 1).filter(Boolean).map((l) => l.split(","));
      // Daymet's years have 365 days; a leap year drops 31 December.
      if (rows.length !== 365) throw Error(`${url}: ${rows.length} days, not 365`);
      rows.forEach((r, d) => {
        if (r[0] !== String(YEAR) || r[1] !== String(d + 1)) throw Error(`${url}: row ${d + 1} is ${r.join(",")}`);
      });
      const tenths = rows.map((r) => Math.round(Number(r[2]) * 10));
      const elevation = Number(/^Elevation: (-?[\d.]+) meters/m.exec(text)?.[1]);
      return { tenths, elevation };
    }
    // Off its grids the service answers 400, "Daymet Tile was not found"; that is an answer, not a fault.
    if (res instanceof Response && res.status === 400) {
      const why = await res.text();
      if (/tile was not found/i.test(why)) return undefined;
      throw Error(`${url}: 400 ${why.slice(0, 200)}`);
    }
    if (attempt === 4) throw Error(`${url}: ${res instanceof Response ? res.status : res.message}`);
    await Bun.sleep(2000 * attempt);
  }
}

type Cell = { asked: [number, number]; rain: string };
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
function save() {
  const sorted = Object.fromEntries(Object.keys(cells).sort().map((id) => [id, cells[id]!]));
  mkdirSync(dirname(out!), { recursive: true });
  writeFileSync(out!, JSON.stringify({ source: `NASA ORNL DAAC Daymet Version 4 R1, ${DAYMET}`, year: YEAR, unit: "0.1 mm a day", cells: sorted }));
}
async function worker() {
  while (next < asking.length) {
    const id = asking[next++]!;
    const asked = storm.records[id]!.point;
    const got = await year(asked);
    if (!got) { outside.push(id); continue; }
    if (got.tenths.some((v) => !Number.isFinite(v) || v < 0 || v > 32767)) { empty.push(id); continue; }
    const raw = Buffer.alloc(730);
    got.tenths.forEach((v, i) => raw.writeInt16LE(v, i * 2));
    cells[id] = { asked, rain: raw.toString("base64") };
  }
}
await Promise.all(Array.from({ length: 4 }, worker));
save();
console.log(`${wanted.length} landfills without a gauge or nClimGrid cell (${kept} kept from ${out}): ${Object.keys(cells).length} with a year of Daymet rain, ${outside.length} off its grids (${outside.join(" ")}), ${empty.length} with a day out of range (${empty.join(" ")})`);
