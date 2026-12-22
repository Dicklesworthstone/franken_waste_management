/** The usual map of the United States: an equal-area cone for the lower 48, with Alaska, Hawaii, Puerto Rico and Guam moved in. */
const RAD = Math.PI / 180;
interface Cone {
  there(lon: number, lat: number): [x: number, y: number];
  back(x: number, y: number): [lon: number, lat: number];
}
function albers(lon0: number, lat0: number, lat1: number, lat2: number): Cone {
  const [s1, s2] = [Math.sin(lat1 * RAD), Math.sin(lat2 * RAD)];
  const n = (s1 + s2) / 2;
  const c = Math.cos(lat1 * RAD) ** 2 + 2 * n * s1;
  const rho = (lat: number) => Math.sqrt(c - 2 * n * Math.sin(lat * RAD)) / n;
  const r0 = rho(lat0);
  return {
    there(lon, lat) {
      // Past the date line, the Aleutians carry on west.
      let d = lon - lon0;
      if (d > 180) d -= 360;
      const r = rho(lat);
      const a = n * d * RAD;
      return [r * Math.sin(a), r0 - r * Math.cos(a)];
    },
    back(x, y) {
      const r = Math.hypot(x, r0 - y);
      return [lon0 + Math.atan2(x, r0 - y) / n / RAD, Math.asin((c - (r * n) ** 2) / (2 * n)) / RAD];
    },
  };
}
/** What each piece of the map covers: west, east, south, north. */
const PIECES = [[-125, -66.5, 24, 49.7], [-180, -129, 50.5, 72], [172, 180, 50.5, 72], [-161, -154, 18.5, 22.5], [-68, -64, 17.5, 18.7], [144.5, 145.1, 13.1, 13.8]] as const;
/** Whether the map has a place for a point. It leaves out the smaller Pacific islands, and a few misfiled locations. */
export const mapped = (lon: number, lat: number) => PIECES.some(([w, e, s, n]) => lon >= w && lon <= e && lat >= s && lat <= n);
/** Units across for a radian. The lower 48 come out about 100 wide. */
const SIZE = 128;
/** The parts of the map, each with its own cone, its scale against the lower 48, and where its middle goes. */
export const PARTS = {
  main: { cone: albers(-96, 38, 29.5, 45.5), scale: 1, at: [0, 0] },
  AK: { cone: albers(-154, 62, 55, 65), scale: 0.36, at: [-39, 25.5] },
  HI: { cone: albers(-157, 20.6, 8, 18), scale: 1, at: [-21, 29.5] },
  PR: { cone: albers(-66.4, 18.2, 8, 18), scale: 1.3, at: [40, 30] },
  GU: { cone: albers(144.8, 13.45, 8, 18), scale: 3.6, at: [-8.5, 31.5] },
} as const satisfies Record<string, { cone: Cone; scale: number; at: readonly [number, number] }>;
export type Part = keyof typeof PARTS;

export function partOf(lon: number, lat: number, state = ""): Part {
  if (state === "AK" || lat > 50.5) return "AK";
  if (state === "GU" || lon > 140) return "GU";
  if (state === "HI" || lon < -140) return "HI";
  if (state === "PR" || state === "VI" || lat < 20) return "PR";
  return "main";
}
/** East and south of the middle of the map. */
export function project(lon: number, lat: number, state = ""): [x: number, z: number] {
  const { cone, scale, at } = PARTS[partOf(lon, lat, state)];
  const [x, y] = cone.there(lon, lat);
  return [x * SIZE * scale + at[0], -y * SIZE * scale + at[1]];
}
/** Where a point of the map is on the ground, given the part it belongs to. */
export function locate(part: Part, x: number, z: number): [lon: number, lat: number] {
  const { cone, scale, at } = PARTS[part];
  return cone.back((x - at[0]) / (SIZE * scale), -(z - at[1]) / (SIZE * scale));
}

/** The map as src/nation.ts draws it: its west and north edges, its size, and how finely its relief is sampled, all in units. */
export const SHEET = { x: -50, z: -31.4, wide: 96, deep: 65.6, step: 0.2 };
/** Its relief is in 2,000ths of a unit, and this where there is no land near. */
export const NOWHERE = -400;
/** Relief stands this many times its true height. The country is 4,600 km wide and its highest peak 6, so at 1 it is flat. */
export const RELIEF = 18;
/** Units of height for a metre, in a part of the map. */
export const upright = (part: Part) => (SIZE * PARTS[part].scale * RELIEF) / 6_371_000;
