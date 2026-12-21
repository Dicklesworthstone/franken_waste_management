/** Unpacks the federal extract that src/extract.ts cut, for the build, the tests and the picture scripts. */
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { brotliDecompressSync } from "node:zlib";
import { GRID, pack, restore, unpack, type Atlas, type Fleet, type Flown, type Place, type Site } from "./twin";

const dir = resolve(import.meta.dir, "..", "data");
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
  return { ...rest, ground: { low: low!, z: base64(grids[grid]!), gauge: g.name, km: gauge[1], rain: base64(rain[gauge[0]]!) } };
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

/** What the national map loads: one row per landfill, the outlines, and the other mapped places as steps. */
export function atlas(): Atlas {
  const steps: number[] = [];
  for (let i = 0; i < fleet.dots.length; i += 2) {
    steps.push(fleet.dots[i]! - (fleet.dots[i - 2] ?? 0), fleet.dots[i + 1]! - (fleet.dots[i - 1] ?? 0));
  }
  return {
    sites: fleet.sites.map((s) => [s.id, s.name, s.city, s.state, s.at[0], s.at[1], s.start, s.open ? 1 : 0, s.design, (s.gas ? 1 : 0) + (s.grid === undefined ? 0 : 2), s.tons]),
    states: fleet.states,
    dots: base64(pack(steps)),
  };
}
