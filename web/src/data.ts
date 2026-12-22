/** Unpacks the federal extract that src/extract.ts cut, for the build, the tests and the picture scripts. */
import { existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { brotliDecompressSync } from "node:zlib";
import { mapped } from "./geo";
import { GRID, pack, restore, unpack, type Atlas, type Fleet, type Flown, type Place, type Site } from "./twin";

const dir = resolve(import.meta.dir, "..", "data");
/** Photographs and finer ground, where src/aerial.ts has fetched them. The site builds without any. */
export const aerial = resolve(import.meta.dir, "..", "aerial");
export const photographed = (id: string) => ["webp", "ground"].every((kind) => existsSync(join(aerial, `${id}.${kind}`)));
export const lasered = (id: string) => photographed(id) && existsSync(join(aerial, `${id}.trees`));
const open = (name: string) => brotliDecompressSync(readFileSync(join(dir, `${name}.br`)));
const base64 = (raw: Uint8Array) => Buffer.from(raw).toString("base64");

export const fleet: Fleet = JSON.parse(open("fleet.json").toString());
export const flown: Flown = JSON.parse(open("flown.json").toString());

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
const grids = split(open("terrain.bin"));
const rain = split(open("rain.bin"));

/** Everything one landfill's twins need. */
export function place(site: Site): Place {
  const { grid, low, gauge, ...rest } = site;
  if (grid === undefined || !gauge) return rest;
  const g = fleet.gauges[gauge[0]]!;
  return { ...rest, ...(photographed(site.id) && { aerial: true as const }), ...(lasered(site.id) && { trees: true as const }), ground: { low: low!, z: base64(grids[grid]!), gauge: g.name, km: gauge[1], rain: base64(rain[gauge[0]]!) } };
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
    sites: fleet.sites.map((s) => [s.id, s.name, s.city, s.state, s.at[0], s.at[1], s.start, s.open ? 1 : 0, s.design, (s.gas ? 1 : 0) + (s.grid === undefined ? 0 : 2), s.tons]),
    states: { ...fleet.states, GU: [GUAM] },
    dots: base64(pack(steps)),
  };
}
