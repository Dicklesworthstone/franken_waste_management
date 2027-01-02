/**
 * Cuts the small federal extract the digital twins run on, from the research studies this repository builds locally.
 *
 *   bun src/extract.ts <folder with national.json, airspace.json, methane.json, relief.json, lidar.json> <storm.json> <nclimgrid.json> <daymet.json> [--check]
 *
 * It keeps works of the US government and nothing else: EPA's landfill filings (GHGRP subparts HH and TT), its Landfill
 * Methane Outreach Program, RCRA reports and Disaster Debris Recovery Tool, USGS elevation and lidar, NOAA daily rain,
 * and Census outlines. From the Disaster Debris Recovery Tool, which EPA compiles from the states' lists, it takes only
 * each landfill's name, place and kind, as EPA publishes them. The studies themselves stay private, as do state
 * records, documents released under FOIA and anything licensed. Rerun it when a study changes, then `bun test src` to
 * compare the engine with the numbers EPA published.
 *
 * Each landfill stands where its GHGRP filing puts it, except those in src/located.json. There the filed point misses
 * the landfill, and the point EPA's Landfill Methane Outreach Program gives for the same landfill finds it. Both NAIP
 * squares were judged by Claude in two passes that did not see each other's answers, and the entry says what each
 * square shows. Such a landfill takes its point, its terrain window and its rain gauge from its LMOP record, which the
 * filing names as its own.
 *
 * A twin replays the newest whole year of daily rain at the nearest NOAA gauge within 25 km, 2025 or else 2024. Where no
 * gauge has either, it replays 2025 in the nClimGrid-Daily cell under the middle of its terrain window: NOAA's grid of
 * the contiguous states, 1/24 degree across, which src/nclimgrid.ts fetches into <nclimgrid.json>. Outside that grid
 * (Alaska, Hawaii, Puerto Rico) and on its cells with no value, it replays 2025 in the 1 km Daymet cell under the middle
 * of the window: NASA's grid of North America, Hawaii and Puerto Rico, which src/daymet.ts fetches into <daymet.json>.
 */
import { existsSync, lstatSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { brotliCompressSync, constants, inflateSync } from "node:zlib";
import { mapped, project, SHEET } from "./geo";
import { checkExtract, checkFederal, extractFiles, type ExtractFile } from "./release";
import { FINE, grewFrom, measure, pack, predict, restore, traceHash, unpack, type Fleet, type Gain, type Plain, type Site } from "./twin";

const [dir, stormPath, gridPath, daymetPath, check, ...extra] = process.argv.slice(2);
if (!dir || !stormPath || !gridPath || !daymetPath || (check !== undefined && check !== "--check") || extra.length)
  throw Error("usage: bun src/extract.ts <studies folder> <storm.json> <nclimgrid.json> <daymet.json> [--check]");
const out = resolve(import.meta.dir, "..", "data");
const read = async (name: string) => {
  try {
    return (await Bun.file(name === "storm.json" ? stormPath : join(dir, name)).json()) as any;
  } catch {
    throw Error(`Cannot read ${name}. Check the local study files.`);
  }
};
const squeeze = (raw: Uint8Array) =>
  brotliCompressSync(raw, { params: { [constants.BROTLI_PARAM_QUALITY]: 11, [constants.BROTLI_PARAM_LGWIN]: 24, [constants.BROTLI_PARAM_SIZE_HINT]: raw.length } });
const int16 = (text: string) => {
  const raw = Buffer.from(text, "base64");
  return Array.from({ length: raw.length / 2 }, (_, i) => raw.readInt16LE(i * 2));
};

const [national, airspace, methane, relief, lidar] = await Promise.all(["national.json", "airspace.json", "methane.json", "relief.json", "lidar.json"].map(read));
const storm = await read("storm.json");
/** A year of nClimGrid-Daily rain for each filing with a whole terrain window and no gauge: see src/nclimgrid.ts. */
const gridded = (await Bun.file(gridPath).json().catch(() => {
  throw Error(`Cannot read ${gridPath}. Fetch it with bun src/nclimgrid.ts.`);
})) as { year: number; unit: string; cells: Record<string, { asked: [number, number]; cell: [number, number]; rain: string }> };
if (gridded.year !== 2025 || gridded.unit !== "0.1 mm a day") throw Error(`Check ${gridPath}: expected 2025 in tenths of a millimetre.`);
/** A year of Daymet rain for each landfill with a whole window and neither a gauge nor an nClimGrid cell: see src/daymet.ts. */
const daymet = (await Bun.file(daymetPath).json().catch(() => {
  throw Error(`Cannot read ${daymetPath}. Fetch it with bun src/daymet.ts.`);
})) as { year: number; unit: string; cells: Record<string, { asked: [number, number]; rain: string }> };
if (daymet.year !== 2025 || daymet.unit !== "0.1 mm a day") throw Error(`Check ${daymetPath}: expected 2025 in tenths of a millimetre.`);
/** Kilometres between two points, near enough for the few kilometres to a grid cell's middle. */
const km = (a: number[], b: number[]) => {
  const d = Math.PI / 180;
  return 6371 * Math.hypot((b[0]! - a[0]!) * d * Math.cos(((a[1]! + b[1]!) / 2) * d), (b[1]! - a[1]!) * d);
};
const records = new Map<string, any>(national.records.filter((r: any) => r.source === "hh").map((r: any) => [r.id, r]));
const outreach = new Map<string, any>(national.records.filter((r: any) => r.source === "lmop").map((r: any) => [r.id, r]));
const located = JSON.parse(readFileSync(join(import.meta.dir, "located.json"), "utf8")) as Record<string, { lmop: string; seen: string }>;
/**
 * Each landfill as traced on the photograph of its square (see docs/website-twins.md, step 3): the point the square was
 * cut around, whether a landfill shows on it, the 50 m cells it covers, and what the tracer was unsure of. A landfill
 * drawn by its ground alone was first looked at among others; one that the look found no landfill on, or could not
 * tell, was not traced, and its entry says so with `glance`.
 */
const footprints = JSON.parse(readFileSync(join(import.meta.dir, "footprints.json"), "utf8")) as Record<
  string,
  { at: [number, number]; seen: "yes" | "edge" | "no" | "unsure"; rows: string; note: string; glance?: true }
>;
/** A footprint belongs to the square it was traced on. A landfill that has moved since needs tracing again. */
const tracedAt = (id: string, at: [number, number]) => {
  const traced = footprints[id];
  if (traced && (traced.at[0] !== at[0] || traced.at[1] !== at[1]))
    throw Error(`src/footprints.json: ${id} was traced around ${traced.at}, and now stands at ${at}. Trace it again.`);
  return traced;
};
/** The record that places a filing: its own, or the LMOP record src/located.json names for it. */
const placing = (id: string) => {
  const filed = records.get(id);
  const moved = located[id.slice(3)];
  if (!moved) return { where: filed, terrain: id };
  // Only the LMOP record that EPA links to this very filing may move it.
  const named = (filed.links ?? []).some((l: any) => l.to === moved.lmop && l.via?.includes("ghgrp"));
  const where = outreach.get(moved.lmop);
  if (!named || !where?.point) throw Error(`src/located.json: ${moved.lmop} is not EPA's LMOP record for ${id}.`);
  return { where, terrain: moved.lmop };
};

/** "CITY OF GRAND PRAIRIE LANDFILL" as a person would write it. */
const SMALL = new Set(["of", "and", "the", "at", "for", "in", "on"]);
const KEEP = new Set(["LLC", "LP", "II", "III", "IV", "USA", "MSW", "WM", "BFI", "DFW", "TX", "NC", "SC", "PA", "NY", "ND", "SD", "NW", "NE", "SW", "SE", "RDF", "MSWLF", "SWMA", "C&D", "LF", "SLF", "CWMI", "CWM", "GROWS", "EQ", "ESG", "DEP", "DPW", "US"]);
const nice = (s: string) => {
  const flat = s.replace(/\s+/g, " ").trim();
  if (/[a-z]/.test(flat)) return flat;
  return flat
    .split(" ")
    .map((w, i) => {
      const bare = w.replace(/[^A-Z&]/g, "");
      if (KEEP.has(bare)) return w;
      const low = w.toLowerCase();
      if (i && SMALL.has(low)) return low;
      // Each part of a hyphenated or slashed word on its own: "LLC-NEKOOSA" is "LLC-Nekoosa".
      return w
        .split(/([-/])/)
        .map((part) => (KEEP.has(part.replace(/[^A-Z&]/g, "")) ? part : part.toLowerCase().replace(/(^|[(.&'])([a-z])/g, (_, a: string, b: string) => a + b.toUpperCase()).replace(/'S\b/, "'s")))
        .join("");
    })
    .join(" ");
};

const sites: Site[] = [];
const grids: Uint8Array[] = [];
const gauges = new Map<string, number>();
/** The years of daily rain a twin may replay, newest first. */
const YEARS = ["2025", "2024"] as const;
const rain: { id: string; name: string; at: [number, number]; year: number; grid?: "nclimgrid" | "daymet"; mm: number[] }[] = [];
const skipped: Record<string, number> = {};
const skip = (why: string) => void (skipped[why] = (skipped[why] ?? 0) + 1);
/** Filings with no ledger to draw a column from. Their ground can still be drawn, after every filed site's. */
const ledgerless: string[] = [];

for (const [id, r] of Object.entries<any>(airspace.records)) {
  if (!/^hh:\d+$/.test(id) || !records.has(id)) throw Error("Use matching federal HH studies for airspace and national records.");
  const f = r.reports.at(-1);
  const g = methane.records[id];
  // A filing whose years don't add up, or add up to more than its design, has no column to draw.
  if (f.submitted_t === null || f.design === null || f.area === null) { skip("incomplete ledger"); ledgerless.push(id); continue; }
  if (Number(f.balance_t) < 0) { skip("more disposed than designed"); ledgerless.push(id); continue; }
  const tons = f.cohorts.map((c: any) => Math.round(Number(c[1])));
  if (tons.length < 2 || !f.cohorts.every((c: any, i: number) => c[0] === f.start + i)) { skip("years out of order"); ledgerless.push(id); continue; }
  const area = Number(f.area);
  // An area entered in acres or square feet would draw a needle or a pancake.
  const depth = Number(f.submitted_t) / 0.8 / area;
  if (!(depth > 1.5 && depth < 130)) { skip("area doesn’t fit the tonnage"); ledgerless.push(id); continue; }
  const { where, terrain } = placing(id);
  const site: Site = {
    id: id.slice(3),
    name: nice(r.name),
    city: nice(records.get(id).city ?? ""),
    state: r.state,
    at: where.point.map((v: number) => Math.round(v * 1e4) / 1e4),
    year: f.year,
    open: f.open === "Y",
    start: f.start,
    area: Math.round(area),
    design: Math.round(Number(f.design)),
    tons,
  };

  // Gas: the potential of each year's waste and how fast it decays, where EPA's own total can be rebuilt from them.
  const gas = g?.reports?.find((x: any) => x.year === 2023);
  if (gas && f.year === 2023 && ["sensitivity"].includes(g.replay?.status)) {
    const kinds: string[] = [];
    const of: number[] = [];
    const factor = Number(gas.mcf) * Number(gas.fraction) * (16 / 12);
    for (const c of g.cohorts) {
      const parts = (c.parts as any[])
        .map((p) => [Number((Number(p.share) * Number(p.doc) * Number(p.docf) * factor).toPrecision(12)), Number(p.k)] as [number, number])
        .filter(([l]) => l > 0);
      const key = JSON.stringify(parts);
      if (!kinds.includes(key)) kinds.push(key);
      of.push(kinds.indexOf(key));
    }
    site.gas = {
      kinds: kinds.map((s) => JSON.parse(s)),
      of,
      model: Number(gas.model),
      recovered: gas.recovered === null ? null : Number(gas.recovered),
      emitted: gas.emitted === null ? null : Number(gas.emitted),
      wells: gas.wells === null ? null : Number(gas.wells),
    };
  }

  Object.assign(site, drawn(terrain, site.at));
  const traced = tracedAt(site.id, site.at);
  if (traced && (traced.seen === "yes" || traced.seen === "edge") && traced.rows && site.grid !== undefined) site.foot = traced.rows;
  sites.push(site);
}

/**
 * Terrain and weather for a record: a whole 1.6 km window, and the newest whole year of daily rain at a gauge within
 * 25 km (the study lists only those): 2025 where there is one, else 2024. Where there is neither, 2025 in the nClimGrid
 * cell, or else in the Daymet cell. Nothing where the window is not whole or there is no rain.
 */
function drawn(terrain: string, at: [number, number]): Pick<Plain, "grid" | "low" | "gauge"> | undefined {
  const s = storm.records[terrain];
  const year = s?.full ? YEARS.find((y) => s.rain[y]?.[0]) : undefined;
  const cell = s?.full && !year ? gridded.cells[terrain] : undefined;
  if (cell && (cell.asked[0] !== s.point[0] || cell.asked[1] !== s.point[1])) throw Error(`Check ${gridPath}: ${terrain} was fetched for another point.`);
  const day = s?.full && !year && !cell ? daymet.cells[terrain] : undefined;
  if (day && (day.asked[0] !== s.point[0] || day.asked[1] !== s.point[1])) throw Error(`Check ${daymetPath}: ${terrain} was fetched for another point.`);
  if (!year && !cell && !day) return undefined;
  const patch = relief.patches[s.grid];
  const z = int16(inflate(patch.heights));
  if (z.length !== 65 * 65) throw Error("Check relief.json for a 65 by 65 grid at each mapped site.");
  const grid = grids.length;
  grids.push(pack(predict(z, 65)));
  if (year) {
    const [station, metres] = s.rain[year][0];
    const key = `${station} ${year}`;
    if (!gauges.has(key)) {
      const w = storm.stations[station];
      const mm = int16(w.years[year].rain).map((v) => Math.max(0, v));
      if (mm.length !== (year === "2024" ? 366 : 365)) throw Error(`Check storm.json: gauge ${station} has ${mm.length} days of ${year}.`);
      gauges.set(key, rain.length);
      rain.push({ id: station, name: w.name, at: w.point, year: Number(year), mm });
    }
    return { low: patch.low_dm, grid, gauge: [gauges.get(key)!, Math.round(metres / 100) / 10] };
  }
  if (day) {
    // The 1 km cell under the window's middle, which is where the study puts the landfill.
    const [lon, lat] = day.asked;
    const key = `daymet ${lon} ${lat}`;
    if (!gauges.has(key)) {
      const mm = int16(day.rain);
      if (mm.length !== 365 || mm.some((v) => v < 0)) throw Error(`Check ${daymetPath}: ${terrain} has ${mm.length} days, or a negative one.`);
      gauges.set(key, rain.length);
      rain.push({ id: `daymet:${lat},${lon}`, name: "Daymet", at: [lon, lat], year: 2025, grid: "daymet", mm });
    }
    return { low: patch.low_dm, grid, gauge: [gauges.get(key)!, Math.round(km(at, day.asked) * 10) / 10] };
  }
  const [lon, lat] = cell!.cell;
  const key = `nclimgrid ${lon} ${lat}`;
  if (!gauges.has(key)) {
    const mm = int16(cell!.rain);
    if (mm.length !== 365 || mm.some((v) => v < 0)) throw Error(`Check ${gridPath}: ${terrain} has ${mm.length} days, or a negative one.`);
    gauges.set(key, rain.length);
    rain.push({ id: `nclimgrid:${lat},${lon}`, name: "nClimGrid-Daily", at: [lon, lat], year: 2025, grid: "nclimgrid", mm });
  }
  return { low: patch.low_dm, grid, gauge: [gauges.get(key)!, Math.round(km(at, cell!.cell) * 10) / 10] };
}
/* ---------- Landfills drawn by their ground and rain alone ---------- */
const plain: Plain[] = [];
const rounded = (point: [number, number]) => point.map((v) => Math.round(v * 1e4) / 1e4) as [number, number];
// A filing whose ledger does not add up still names a landfill, its place and whether it takes waste.
for (const id of ledgerless) {
  const { where, terrain } = placing(id);
  const f = airspace.records[id].reports.at(-1);
  const at = rounded(where.point);
  const ground = drawn(terrain, at);
  if (!ground) { skip("no ledger, and no whole window and rain"); continue; }
  const r = records.get(id);
  plain.push({ id: id.slice(3), name: nice(airspace.records[id].name), city: nice(r.city ?? ""), state: airspace.records[id].state, at, from: "hh", ...(f.open === "Y" || f.open === "N" ? { open: f.open === "Y" } : {}), ...ground });
}
// A moved landfill must still be on the map, with its terrain and rain: with its ledger, or by its ground alone. And it
// must stand apart from every other filer: LMOP puts West and North Miramar at one point, and one square cannot show
// which landfill is which.
const filed = [...sites.filter((s) => s.grid !== undefined), ...plain];
for (const id of Object.keys(located)) {
  if (sites.find((s) => s.id === id)?.grid === undefined && !plain.some((p) => p.from === "hh" && p.id === id))
    throw Error(`src/located.json: ${id} is not drawn with terrain. Check the entry.`);
  const at = filed.find((s) => s.id === id)!.at;
  const other = filed.find((s) => s.id !== id && km(s.at, at) < 0.5);
  if (other) throw Error(`src/located.json: ${id} would stand ${km(other.at, at).toFixed(2)} km from ${other.id}. Leave it at its filed point.`);
}
// LMOP landfills that no HH filing links to file nothing under subpart HH. Their LMOP record names them.
const filedTo = new Set<string>();
for (const r of records.values())
  for (const l of r.links ?? []) if (l.to.startsWith("lmop:") && l.via?.includes("ghgrp")) filedTo.add(l.to);
/** The words of a name that tell one landfill from another: four letters or more, and not ones that many share. */
const GENERIC = new Set(
  "landfill landfills sanitary county city facility disposal waste solid municipal recycling regional center management services company corporation authority district site town valley road avenue street the and cnty mswlf ldfl slf".split(" "),
);
const words = (name: string) => new Set((name.toLowerCase().match(/[a-z]+/g) ?? []).filter((w) => w.length >= 4 && !GENERIC.has(w)));
/** A landfill moved to its LMOP record goes by that record's name too: Toro Energy of Ohio files for American LF. */
const named = (s: { id: string; name: string }) => {
  const moved = located[s.id];
  return words(moved ? `${s.name} ${outreach.get(moved.lmop)?.name ?? ""}` : s.name);
};
/** Every landfill that files under HH, with a ledger or without: where it stands, and its name's words. */
const filers = [...sites, ...plain].map((s) => ({ at: s.at, words: named(s) }));
const sameAs = (at: [number, number], name: Set<string>) =>
  filers.some((f) => km(f.at, at) < 0.5 || (km(f.at, at) < 3 && [...name].some((w) => f.words.has(w))));
/** Where the LMOP landfills drawn so far stand. */
const lmopAt: [number, number][] = [];
const byNumber = [...outreach].sort(([a], [b]) => Number(a.slice(5)) - Number(b.slice(5)));
for (const [id, r] of byNumber) {
  if (filedTo.has(id) || (r.links ?? []).some((l: any) => l.to.startsWith("hh:"))) continue;
  if (!r.point) { skip("LMOP landfill with no point"); continue; }
  const at = rounded(r.point);
  // EPA links each filing to its LMOP record. One it left unlinked this close to a landfill that files is most likely the
  // same landfill: under another name (Southern States-Bolton Road and Bolton Road Landfill, 0.18 km apart), or under part
  // of the same one (Copper Ridge LF and Copper Ridge Landfill, LLC, 0.97 km). It is not drawn twice.
  if (sameAs(at, words(String(r.name)))) { skip("LMOP landfill that is most likely one that files"); continue; }
  if (lmopAt.some((p) => km(p, at) < 0.5)) { skip("LMOP landfill within 0.5 km of another drawn"); continue; }
  const ground = drawn(id, at);
  if (!ground) { skip("LMOP landfill without a whole window and rain"); continue; }
  lmopAt.push(at);
  const status = r.details?.["Status (Sep 2024)"];
  plain.push({ id: "L" + id.slice(5), name: String(r.name).trim(), city: String(r.city ?? "").trim(), state: r.state, at, from: "lmop", ...(status === "Open" || status === "Closed" ? { open: status === "Open" } : {}), ...ground });
}
// Landfills that only EPA's Disaster Debris Recovery Tool (the states' lists of landfills), a subpart TT filing (an industrial
// waste landfill) or a RCRA report (a hazardous waste landfill) lists. The filings come first, then RCRA, then the
// states' lists, each in number order. One that stands where a landfill is already drawn is most likely that landfill, as
// with the sites the LMOP landfills are checked against: the Disaster Debris Recovery Tool lists Juniper Ridge, at the
// filed point, as JUNIPER RIDGE LANDFILL - STATE OF MAINE DECD, and Jefferson County Landfill No. 1 1.7 km from it.
const KIND: Record<string, Plain["kind"]> = { msw_landfill: "msw", cd_landfill: "cd", industrial_landfill: "industrial", hazardous_landfill: "hazardous", rcra_landfill: "hazardous" };
const ORDER = ["msw", "hazardous", "industrial", "cd"] as const;
const known = [...sites, ...plain].map((s) => ({ at: s.at, words: named(s) }));
const listed = national.records
  .filter((r: any) => ["tt", "rcra", "ddrt"].includes(r.source) && (r.kinds ?? []).some((k: string) => KIND[k]))
  .map((r: any) => ({ r, id: r.source === "ddrt" ? "D" + r.details?.["Object ID"] : (r.source === "tt" ? "T" : "R") + r.id.slice(r.id.indexOf(":") + 1) }))
  .sort((a: any, b: any) => (a.r.source === b.r.source ? a.id.localeCompare(b.id, "en", { numeric: true }) : ["tt", "rcra", "ddrt"].indexOf(a.r.source) - ["tt", "rcra", "ddrt"].indexOf(b.r.source)));
const DDRT_ID = /^D\d+$/;
for (const { r, id } of listed) {
  if (r.source === "ddrt" && !DDRT_ID.test(id)) throw Error(`Check national.json: ${r.id} has no Disaster Debris Recovery Tool object number.`);
  const from = r.source as Plain["from"];
  if (!r.point) { skip("listed landfill with no point"); continue; }
  const at = rounded(r.point);
  // The map has parts for the states, Puerto Rico and Guam. American Samoa, the Northern Mariana Islands, Micronesia, Palau
  // and the Marshall Islands are off it, and so are Adak and Shemya, out on the Aleutians past the edge of the map's relief.
  const [x, z] = project(at[0], at[1], String(r.state));
  if (!mapped(...at) || !(x > SHEET.x && x < SHEET.x + SHEET.wide && z > SHEET.z && z < SHEET.z + SHEET.deep)) { skip("listed landfill off the map"); continue; }
  const name = nice(String(r.name));
  const own = words(name);
  if (known.some((k) => km(k.at, at) < 0.5 || (km(k.at, at) < 3 && [...own].some((w) => k.words.has(w))))) { skip("listed landfill that is most likely one already drawn"); continue; }
  const ground = drawn(r.id, at);
  if (!ground) { skip("listed landfill without a whole window and rain"); continue; }
  known.push({ at, words: own });
  const kinds = (r.kinds as string[]).map((k) => KIND[k]).filter((k): k is NonNullable<Plain["kind"]> => !!k);
  const kind = ORDER.find((k) => kinds.includes(k))!;
  const open = r.details?.["Open in filing year"];
  plain.push({ id, name, city: nice(String(r.city ?? "")), state: r.state, at, from, kind, ...(open === "Y" || open === "N" ? { open: open === "Y" } : {}), ...ground });
}
if (new Set(plain.map((p) => p.id)).size !== plain.length) throw Error("Two landfills drawn by their ground alone share an identifier. Check src/extract.ts.");
for (const p of plain) {
  const traced = tracedAt(p.id, p.at);
  if (traced && (traced.seen === "yes" || traced.seen === "edge") && traced.rows) p.foot = traced.rows;
  else if (traced?.seen === "no") p.unseen = true;
}
for (const id of Object.keys(footprints))
  if (!sites.some((s) => s.id === id) && !plain.some((p) => p.id === id)) throw Error(`src/footprints.json: ${id} is not a landfill the extract draws. Check the entry.`);
/**
 * Each looked-at square's ground every 6.25 m is the newest USGS lidar over it, and over a traced landfill the newest
 * survey that covers all of it (web/aerial, which src/surveyed.ts wrote with src/surveyed.json; docs/website-twins.md,
 * steps 4 and 5). What each traced landfill holds above the ground around
 * it is measured on that ground, with the surveys it comes from, and what it gained between the two surveys flown
 * furthest apart: for a landfill with a ledger, within its filings where it can be, with the tonnes filed in between.
 */
type Surveyed = {
  at: [number, number];
  traced?: string;
  surveys: { survey: string; kind: string; flown: [string, string] }[];
  ground: { from: [string, number, number?][]; sha256: string };
  pairs: ({ from: string; to: string } & Gain)[];
};
const surveyed = JSON.parse(readFileSync(join(import.meta.dir, "surveyed.json"), "utf8")) as Record<string, Surveyed>;
const aerial = resolve(import.meta.dir, "../aerial");
for (const t of [...sites, ...plain]) {
  if (!footprints[t.id]) continue;
  const s = surveyed[t.id];
  if (!s?.ground) throw Error(`src/surveyed.json has no ${t.id} in its present form. Run bun src/surveyed.ts.`);
  const rows = footprints[t.id]!.rows && !footprints[t.id]!.glance ? footprints[t.id]!.rows : "";
  if ((s.traced ?? "") !== (rows && traceHash(rows)))
    throw Error(`src/surveyed.json: ${t.id} was surveyed on another footprint than src/footprints.json now holds. Run bun src/surveyed.ts ${t.id}.`);
  if (s.at[0] !== t.at[0] || s.at[1] !== t.at[1]) throw Error(`src/surveyed.json: ${t.id} was surveyed around ${s.at}, and now stands at ${t.at}. Run bun src/surveyed.ts again.`);
  const file = join(aerial, `${t.id}.ground`);
  if (!existsSync(file)) throw Error(`${file} is missing. Copy it from the folder src/surveyed.ts wrote.`);
  const raw = new Uint8Array(readFileSync(file));
  if (Bun.SHA256.hash(raw, "hex") !== s.ground.sha256) throw Error(`${file} is not the ground src/surveyed.json records for ${t.id}. Copy it from the folder src/surveyed.ts wrote, or run it again.`);
  if (!t.foot) continue;
  const measured = measure(restore(unpack(raw), FINE).map((v) => v / 10), t.foot);
  if (!measured) continue;
  const flown = (name: string) => s.surveys.find((v) => v.survey === name)?.flown ?? (() => { throw Error(`src/surveyed.json: ${t.id} names ${name} and has no such survey.`); })();
  const parts = s.ground.from.filter(([, , foot]) => (foot ?? 0) > 0).sort(([, , a], [, , b]) => b! - a!);
  // Named only where lidar gives the footprint: 3DEP's seamless ground under 2 % of it at most.
  const lidar = parts.some(([name, , foot]) => name === "earlier" && foot! >= 0.02)
    ? undefined
    : parts.filter(([name]) => name !== "earlier").map(([name, , foot]) => ({ survey: name, flown: flown(name), share: foot! }));
  // The look at the photograph may have seen it run past the square where the trace stops short of the edge.
  t.measured = { ...measured, ...(footprints[t.id]!.seen === "edge" && { edge: true as const }), ...(lidar && { lidar }) };
  const grew = grewFrom(s.pairs, flown, "tons" in t ? t : undefined);
  if (grew) t.grew = grew;
}
const FROM = ["hh", "lmop", "tt", "rcra", "ddrt"];
plain.sort((a, b) => (a.from === b.from ? a.id.localeCompare(b.id, "en", { numeric: true }) : FROM.indexOf(a.from) - FROM.indexOf(b.from)));
/** The studies deflate some grids and not others. */
function inflate(text: string) {
  const raw = Buffer.from(text, "base64");
  return raw.length === 65 * 65 * 2 ? text : inflateSync(raw).toString("base64");
}
sites.sort((a, b) => Number(a.id) - Number(b.id));

/* ---------- State outlines, thinned to what a 3D map can show ---------- */
const thin = (line: [number, number][], tolerance: number): [number, number][] => {
  if (line.length < 3) return line;
  const [a, b] = [line[0]!, line.at(-1)!];
  let far = 0;
  let at = 0;
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  const len = Math.hypot(dx, dy);
  for (let i = 1; i < line.length - 1; i++) {
    const p = line[i]!;
    const d = len ? Math.abs((p[0] - a[0]) * dy - (p[1] - a[1]) * dx) / len : Math.hypot(p[0] - a[0], p[1] - a[1]);
    if (d > far) [far, at] = [d, i];
  }
  if (far <= tolerance) return [a, b];
  return [...thin(line.slice(0, at + 1), tolerance).slice(0, -1), ...thin(line.slice(at), tolerance)];
};
const outlines: Fleet["states"] = {};
for (const [state, rings] of Object.entries<any>(national.shapes)) {
  const kept = (rings as [number, number][][])
    .map((ring) => {
      const half = ring.length >> 1;
      const t = state === "AK" ? 0.12 : 0.035;
      return [...thin(ring.slice(0, half + 1), t).slice(0, -1), ...thin(ring.slice(half), t)];
    })
    .filter((ring) => {
      const [x, y] = [ring.map((p) => p[0]), ring.map((p) => p[1])];
      return ring.length > 3 && (Math.max(...x) - Math.min(...x)) * (Math.max(...y) - Math.min(...y)) > (state === "AK" ? 0.6 : 0.02);
    });
  outlines[state] = kept.map((ring) => ring.flatMap(([x, y]) => [Math.round(x * 100), Math.round(y * 100)]));
}
// The reviewed extract stores all rounded federal locations. atlas() applies the map
// bounds once, to those same rounded points, when emitting the browser payload.
const others = national.records
  .filter((r: any) => ["ddrt", "lmop", "tt", "efom", "rimom", "eia", "rcra"].includes(r.source) && r.point)
  .map((r: any) => [Math.round(r.point[0] * 20), Math.round(r.point[1] * 20)].join());
const dots = [...new Set<string>(others)].map((s) => s.split(",").map(Number)).sort((a, b) => a[0]! - b[0]! || a[1]! - b[1]!);

/* ---------- One landfill, flown twice ---------- */
const L = "lmop:11240";
const flown = lidar.samples[L];
const units = flown.pair.map((k: string) => lidar.catalog.units[k]);
const pair = {
  id: L.slice(5),
  name: lidar.records[L].name,
  state: lidar.records[L].state,
  spans: units.map((u: any) => [u.collect_start, u.collect_end]),
  surveys: units.map((u: any) => u.project),
  size: 100,
  step: 10,
  net_m3: flown.full.net_m3,
  rise_m3: flown.full.rise_m3,
  fall_m3: flown.full.fall_m3,
  // Millimetres above the lowest cell. A cell only one survey reached is -1.
  ...(() => {
    const all = (flown.mm as (number | null)[][]).flat().filter((v) => v !== null) as number[];
    const low = all.reduce((a, b) => Math.min(a, b));
    return { low_mm: low, mm: (flown.mm as (number | null)[][]).map((g) => g.map((v) => (v === null ? -1 : v - low))) };
  })(),
};

/* ---------- Write ---------- */
const fleet: Fleet = { sites, plain, gauges: rain.map((w) => ({ id: w.id, name: w.name, at: w.at, year: w.year, ...(w.grid && { grid: w.grid }) })), states: outlines, dots: dots.flat() as number[] };
const terrain = new Uint8Array(grids.reduce((n, g) => n + g.length + 2, 0));
let at = 0;
for (const g of grids) {
  terrain.set([g.length & 255, g.length >> 8], at);
  terrain.set(g, at + 2);
  at += g.length + 2;
}
const days = rain.map((w) => pack(w.mm));
const weather = Buffer.concat(days.flatMap((d) => [Uint8Array.of(d.length & 255, d.length >> 8), d]));
const files: Record<ExtractFile, Uint8Array> = {
  "fleet.json.br": squeeze(Buffer.from(JSON.stringify(fleet))),
  "terrain.bin.br": squeeze(terrain),
  "rain.bin.br": squeeze(weather),
  "flown.json.br": squeeze(Buffer.from(JSON.stringify(pair))),
};
// Reject a changed cut before writing even one file. A check never repairs drift.
checkFederal(files);
checkExtract(out, check ? "read" : "write");
if (!check && extractFiles.some((file) => (lstatSync(join(out, file), { throwIfNoEntry: false })?.nlink ?? 1) > 1))
  throw Error("Use an independent copy of each public file in web/data.");
for (const name of extractFiles) {
  const raw = files[name];
  const path = join(out, name);
  const matches = lstatSync(path, { throwIfNoEntry: false })?.isFile() && readFileSync(path).equals(raw);
  if (!matches) {
    if (check) throw Error(`web/data/${name} differs from the verified extraction. Restore the reviewed cut.`);
    await Bun.write(path, raw);
  }
  console.log(name, `${(raw.length / 1024).toFixed(0)} KB`);
}
console.log(`${sites.length} landfills with a ledger, ${sites.filter((s) => s.gas).length} with gas, ${sites.filter((s) => s.foot).length} traced; ${plain.length} drawn by ground and rain alone, ${plain.filter((p) => p.foot).length} traced and ${plain.filter((p) => p.unseen).length} not seen on their photograph; ${[...sites, ...plain].filter((t) => t.measured).length} measured on their square, ${[...sites, ...plain].filter((t) => t.measured?.lidar).length} of them wholly on dated lidar, ${[...sites, ...plain].filter((t) => t.grew).length} with two surveys, ${sites.filter((t) => t.grew?.tonnes).length} of those with the tonnes filed between them (${plain.filter((p) => p.from === "hh").length} filing under HH, ${plain.filter((p) => p.from === "lmop").length} from LMOP, ${["tt", "rcra", "ddrt"].map((f) => `${plain.filter((p) => p.from === f).length} from ${f}`).join(", ")}; by kind ${["msw", "cd", "industrial", "hazardous"].map((k) => `${plain.filter((p) => p.kind === k).length} ${k}`).join(", ")}); ${grids.length} with terrain and rain, ${rain.length} gauges, ${dots.length} other places`);
console.log("left out:", skipped);
