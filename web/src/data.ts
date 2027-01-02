/** Unpacks the federal extract that src/extract.ts cut, for the build, the tests and the picture scripts. */
import { existsSync, lstatSync, readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { brotliDecompressSync } from "node:zlib";
import { mapped } from "./geo";
import { checkExtract, checkFederal, extractFiles, type ExtractFile } from "./release";
import { GRID, pack, restore, STUDIED, treesIn, unpack, type Atlas, type Fleet, type Flown, type Bare, type Filed, type Place, type Plain, type Row, type Site } from "./twin";

const dir = resolve(import.meta.dir, "..", "data");
export { checkExtract };

/** Photographs and finer ground, where src/aerial.ts has fetched them. The site builds without any. */
export const aerial = resolve(import.meta.dir, "..", "aerial");
export const photographed = (id: string) => ["webp", "ground"].every((kind) => existsSync(join(aerial, `${id}.${kind}`)));
export const lasered = (id: string) => photographed(id) && existsSync(join(aerial, `${id}.trees`));
/** Where src/flights.ts has drawn both lidar surveys of what the landfill gained between them. */
export const flies = (id: string) => photographed(id) && existsSync(join(aerial, `${id}.flights`));
/** How many trees the laser survey of a square found (src/laser.ts), where there is one. Each file is read once:
 * place() asks again for every landfill each time it is called. */
const counted = new Map<string, number>();
export function surveyed(id: string) {
  let n = counted.get(id);
  if (n === undefined) counted.set(id, (n = treesIn(readFileSync(join(aerial, `${id}.trees`)))));
  return n;
}
const base64 = (raw: Uint8Array) => Buffer.from(raw).toString("base64");

/** Consume the same bytes we verified, even if a file is replaced while the build runs. */
export function publicExtract(folder: string) {
  checkExtract(folder);
  const bytes = {} as Record<ExtractFile, Buffer>;
  for (const file of extractFiles) {
    try {
      bytes[file] = readFileSync(join(folder, file));
    } catch {
      throw Error(`Cannot read web/data/${file}. Restore the four public files together.`);
    }
  }
  checkFederal(bytes);
  return bytes;
}

/** Bun's JSON error may quote input. Only the fixed public filename belongs in the build log. */
export function readExtractTables(bytes: Pick<Record<ExtractFile, Uint8Array>, "fleet.json.br" | "flown.json.br">): { fleet: Fleet; flown: Flown } {
  const read = (file: "fleet.json.br" | "flown.json.br") => {
    try {
      return JSON.parse(brotliDecompressSync(bytes[file]).toString());
    } catch {
      throw Error(`Cannot read web/data/${file}. Rebuild the federal extract with bun src/extract.ts <studies folder> <storm.json> <nclimgrid.json> <daymet.json>.`);
    }
  };
  return { fleet: read("fleet.json.br"), flown: read("flown.json.br") };
}
const extract = publicExtract(dir);
export const { fleet, flown } = readExtractTables(extract);
const ids = new Set([...fleet.sites, ...fleet.plain].map((s) => s.id));
/** How each kind of record numbers a landfill. */
const ID: Record<Plain["from"], RegExp> = { hh: /^\d+$/, lmop: /^L\d+$/, ddrt: /^D\d+$/, tt: /^T\d+$/, rcra: /^R[A-Z0-9]+$/ };
if (ids.size !== fleet.sites.length + fleet.plain.length || fleet.sites.some((s) => typeof s.id !== "string" || !/^\d+$/.test(s.id)) ||
  fleet.plain.some((s) => typeof s.id !== "string" || !ID[s.from].test(s.id)))
  throw Error("The federal extract needs a distinct EPA identifier for each landfill: a facility number, or a letter for its record and that record's number. Check src/extract.ts.");
/** Every landfill a twin can stand on: those with a ledger and terrain, and those drawn by their ground alone. */
export const drawn = [...fleet.sites.filter((s) => s.grid !== undefined), ...fleet.plain];

/** Only files produced by nation.ts and aerial.ts. Neither their caches nor arbitrary JSON belong in out/. */
export function aerialFiles(folder = aerial): string[] {
  const info = lstatSync(folder, { throwIfNoEntry: false });
  if (!info) return [];
  const message = "Unexpected aerial input. Check web/aerial locally against src/nation.ts and src/aerial.ts.";
  if (!info.isDirectory()) throw Error(message);
  const allowed = new Set([
    "nation.ground", "nation.webp", "nation-small.webp", "nation.json",
    "flown-before.ground", "flown-after.ground", "flown.webp", "flown.trees",
  ]);
  for (const site of drawn) for (const ext of ["webp", "ground", "trees", "flights"]) allowed.add(`${site.id}.${ext}`);
  const files: string[] = [];
  for (const entry of readdirSync(folder, { withFileTypes: true })) {
    if (entry.isDirectory()) continue;
    if (!entry.isFile() || !allowed.has(entry.name)) throw Error(message);
    files.push(entry.name);
  }
  return files.sort();
}

/** A file of byte strings, each behind its length. */
function split(raw: Uint8Array) {
  const parts: Uint8Array[] = [];
  for (let at = 0; at < raw.length; ) {
    const n = raw[at]! + raw[at + 1]! * 256;
    parts.push(raw.subarray(at + 2, at + 2 + n));
    at += 2 + n;
  }
  return parts;
}
const grids = split(brotliDecompressSync(extract["terrain.bin.br"]));
const rain = split(brotliDecompressSync(extract["rain.bin.br"]));

/** Everything one landfill's twins need. */
export function place(site: Site): Filed;
export function place(site: Plain): Bare;
export function place(site: Site | Plain): Place;
export function place(site: Site | Plain): Place {
  const { grid, low, gauge, ...rest } = site;
  if (grid === undefined || !gauge) {
    if ("from" in rest) throw Error(`${site.name} is drawn by its ground alone and has none. Check src/extract.ts.`);
    return rest;
  }
  const g = fleet.gauges[gauge[0]]!;
  return { ...rest, ...(photographed(site.id) && { aerial: true as const }), ...(lasered(site.id) && { trees: surveyed(site.id) }), ...(flies(site.id) && { flights: true as const }), ground: { low: low!, z: base64(grids[grid]!), gauge: g.name, km: gauge[1], ...(g.grid && { grid: g.grid }), year: g.year, rain: base64(rain[gauge[0]]!) } };
}
/** Heights in decimetres above sea level, and daily rain in tenths of a millimetre. */
export function ground(p: Place) {
  if (!p.ground) throw Error(`${p.name} has no terrain`);
  const { z, low, rain } = p.ground;
  return { z: restore(unpack(Buffer.from(z, "base64")), GRID).map((v) => v + low), rain: unpack(Buffer.from(rain, "base64")) };
}
export const byId = (id: string) => {
  const site = fleet.sites.find((s) => s.id === id);
  if (!site) throw Error(`No landfill ${id} in the extract`);
  return site;
};
/** A landfill drawn by its ground alone. */
export const plainById = (id: string) => {
  const site = fleet.plain.find((s) => s.id === id);
  if (!site) throw Error(`No plain landfill ${id} in the extract`);
  return site;
};

/** Guam, from the Census Bureau's generalized 2023 boundaries. The studies' outlines stop at the states and Puerto Rico. */
const GUAM = [14462, 1345, 14466, 1340, 14464, 1334, 14466, 1327, 14473, 1325, 14477, 1330, 14478, 1342, 14493, 1352, 14496, 1360, 14491, 1361, 14486, 1365, 14480, 1352, 14477, 1350, 14477, 1348, 14464, 1346, 14462, 1345];
/** What the national map loads: one row per landfill, the outlines, and the other mapped places as steps. */
export function atlas(): Atlas {
  const steps: number[] = [];
  let [x, y] = [0, 0];
  for (let i = 0; i < fleet.dots.length; i += 2) {
    const [a, b] = [fleet.dots[i]!, fleet.dots[i + 1]!];
    if (!mapped(a / 20, b / 20)) continue;
    steps.push(a - x, b - y);
    [x, y] = [a, b];
  }
  return {
    sites: [
      ...fleet.sites.map((s): Row => [s.id, s.name, s.city, s.state, s.at[0], s.at[1], s.start, s.open ? 1 : 0, s.design, (s.gas ? 1 : 0) + (s.grid === undefined ? 0 : 2) + 4 + (flies(s.id) || s.id === STUDIED ? 8 : 0), s.tons]),
      ...fleet.plain.map((s): Row => [s.id, s.name, s.city, s.state, s.at[0], s.at[1], 0, s.open ? 1 : 0, 0, 2 + (flies(s.id) ? 8 : 0), []]),
    ],
    states: { ...fleet.states, GU: [GUAM] },
    dots: base64(pack(steps)),
  };
}
