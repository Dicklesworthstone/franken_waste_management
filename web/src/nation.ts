/**
 * The ground under the national map: land color from orbit (NASA Blue Marble Next Generation, 500 m), the height of it
 * (USGS 3DEP) and the state outlines (US Census Bureau, 1:5,000,000), all in the public domain, all drawn on the map's
 * own projection (geo.ts). Sun, the shadows mountains cast and the light valleys get from the sky are worked out here
 * from the heights, since the map's sun never moves.
 *
 *   bun src/nation.ts
 *
 * It takes a few minutes the first time. Downloads stay in aerial/nation/ and the four files the page loads go in
 * aerial/, out of git like the photographs of each landfill.
 */
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { aerial, atlas } from "./data";
import { locate, NOWHERE, project, SHEET, upright, type Part } from "./geo";
import { pack, predict } from "./twin";

const DEM = "https://elevation.nationalmap.gov/arcgis/rest/services/3DEPElevation/ImageServer/exportImage";
const MARBLE = "https://gibs.earthdata.nasa.gov/wms/epsg4326/best/wms.cgi";
const CENSUS = "https://www2.census.gov/geo/tiger/GENZ2023/shp/cb_2023_us_state_5m.zip";
/** Pixels to a unit of the map: 1.8 km each in the lower 48. */
const FINE = 28;
/** Toward the sun: the northwest, where readers expect the light on a map of relief to come from, 34° up. */
const SUN = { x: -0.6, y: 0.56, z: -0.57 };

const [W, H] = [Math.round(SHEET.wide * FINE), Math.round(SHEET.deep * FINE)];
const store = join(aerial, "nation");

/* ---------- Downloads ---------- */

async function keep(name: string, url: string, good: (b: Uint8Array) => boolean): Promise<Uint8Array> {
  const file = join(store, name);
  if (existsSync(file)) return new Uint8Array(readFileSync(file));
  for (let n = 1; ; n++) {
    try {
      const r = await fetch(url, { signal: AbortSignal.timeout(90_000) });
      const b = new Uint8Array(await r.arrayBuffer());
      if (!r.ok || !good(b)) throw Error(`${name}: ${r.status}, ${b.length} bytes`);
      writeFileSync(file + ".part", b);
      renameSync(file + ".part", file);
      return b;
    } catch (e) {
      if (n === 8) throw e;
      await Bun.sleep(4000 * n);
    }
  }
}
async function run(cmd: string[], stdin?: Uint8Array): Promise<Uint8Array> {
  const p = Bun.spawn(cmd, { stdin: stdin ?? "ignore", stdout: "pipe", stderr: "pipe" });
  const [out, err] = await Promise.all([new Response(p.stdout).arrayBuffer(), new Response(p.stderr).text()]);
  if (await p.exited) throw Error(`${cmd[0]}: ${err}`);
  return new Uint8Array(out);
}

/** A square-cornered piece of the world: west and south edges, tiles across and up, degrees to a tile and samples to a degree. */
interface Patch {
  part: Part;
  west: number;
  south: number;
  tiles: [number, number];
  size: [number, number];
  high: number;
  sharp: number;
}
const PATCHES: Patch[] = [
  { part: "main", west: -125, south: 24, tiles: [5, 3], size: [12, 9], high: 50, sharp: 80 },
  { part: "AK", west: -180, south: 51, tiles: [4, 3], size: [13, 7], high: 25, sharp: 40 },
  { part: "HI", west: -161, south: 18, tiles: [1, 1], size: [7, 5], high: 100, sharp: 160 },
  { part: "PR", west: -68, south: 17.5, tiles: [1, 1], size: [3, 1.5], high: 120, sharp: 200 },
  { part: "GU", west: 144.5, south: 13.1, tiles: [1, 1], size: [0.6, 0.7], high: 200, sharp: 300 },
];
/** Which part of the map a point of the sheet falls in: the insets stand in corners the lower 48 leave empty. */
const partAt = (x: number, z: number): Part =>
  z > 17.6 && x < -28.1 ? "AK" : z > 25.6 && x < -15 ? "HI" : z > 29.4 && x < -6 ? "GU" : z > 28.6 && x > 36 ? "PR" : "main";

interface Raster {
  wide: number;
  tall: number;
  patch: Patch;
  per: number;
  /** `bands` numbers to a sample, from the north-west corner. */
  data: Float32Array;
  bands: number;
}
async function raster(patch: Patch, kind: "height" | "colour"): Promise<Raster> {
  const per = kind === "height" ? patch.high : patch.sharp;
  const bands = kind === "height" ? 1 : 3;
  const [tw, th] = [Math.round(patch.size[0] * per), Math.round(patch.size[1] * per)];
  const [wide, tall] = [tw * patch.tiles[0], th * patch.tiles[1]];
  const data = new Float32Array(wide * tall * bands);
  const jobs = Array.from({ length: patch.tiles[0] * patch.tiles[1] }, (_, k) => [k % patch.tiles[0], Math.floor(k / patch.tiles[0])] as const);
  const lane = async () => {
    for (let job = jobs.shift(); job; job = jobs.shift()) {
      const [i, j] = job;
      const [w, s] = [patch.west + i * patch.size[0], patch.south + j * patch.size[1]];
      const box = [w, s, w + patch.size[0], s + patch.size[1]].map((v) => +v.toFixed(4)).join(",");
      const name = `${kind}-${patch.part}-${i}-${j}`;
      let tile: ArrayLike<number>;
      if (kind === "height") {
        const query = new URLSearchParams({ bbox: box, bboxSR: "4326", imageSR: "4326", size: `${tw},${th}`, format: "bsq", pixelType: "F32", interpolation: "RSP_BilinearInterpolation", f: "image" });
        const b = await keep(name + ".bin", `${DEM}?${query}`, (b) => b.length >= tw * th * 4);
        tile = new Float32Array(b.slice(0, tw * th * 4).buffer);
      } else {
        const query = new URLSearchParams({ SERVICE: "WMS", VERSION: "1.1.1", REQUEST: "GetMap", LAYERS: "BlueMarble_NextGeneration", SRS: "EPSG:4326", BBOX: box, WIDTH: String(tw), HEIGHT: String(th), FORMAT: "image/jpeg", STYLES: "" });
        const jpg = await keep(name + ".jpg", `${MARBLE}?${query}`, (b) => b[0] === 0xff && b[1] === 0xd8 && b.length > 2000);
        const ppm = await run(["dwebp", "-quiet", "-ppm", "-o", "-", "--", "-"], await run(["cwebp", "-quiet", "-lossless", "-z", "0", "-o", "-", "--", "-"], jpg));
        tile = ppm.subarray(ppm.length - tw * th * 3);
      }
      for (let y = 0; y < th; y++) for (let x = 0; x < tw * bands; x++) data[((patch.tiles[1] - 1 - j) * th + y) * wide * bands + i * tw * bands + x] = tile[y * tw * bands + x]!;
    }
  };
  // The elevation service gives up on a slow tile when it is asked for several.
  await Promise.all([lane(), lane()]);
  return { wide, tall, patch, per, data, bands };
}
/** A raster at a place, from the four samples round it. Gaps in the heights are sea. */
function sample(r: Raster, lon: number, lat: number, band = 0): number {
  const u = Math.min(r.wide - 1.001, Math.max(0, (lon - r.patch.west) * r.per - 0.5));
  const v = Math.min(r.tall - 1.001, Math.max(0, (r.patch.south + r.patch.size[1] * r.patch.tiles[1] - lat) * r.per - 0.5));
  const [i, j] = [Math.floor(u), Math.floor(v)];
  const at = (a: number, b: number) => {
    const s = r.data[(b * r.wide + a) * r.bands + band]!;
    return s > -500 && s < 7000 ? s : 0;
  };
  const [p, q] = [u - i, v - j];
  return (at(i, j) * (1 - p) + at(i + 1, j) * p) * (1 - q) + (at(i, j + 1) * (1 - p) + at(i + 1, j + 1) * p) * q;
}

/* ---------- The outlines ---------- */

/** Every state's rings, on the map: x and z in turn. */
async function outlines(): Promise<number[][][]> {
  await keep("states.zip", CENSUS, (b) => b[0] === 0x50 && b.length > 1e6);
  const part = (ext: string) => run(["unzip", "-p", join(store, "states.zip"), `cb_2023_us_state_5m.${ext}`]);
  const [shp, dbf] = [await part("shp"), await part("dbf")];
  const table = new DataView(dbf.buffer, dbf.byteOffset, dbf.length);
  const [head, long] = [table.getUint16(8, true), table.getUint16(10, true)];
  const text = (from: number, n: number) => new TextDecoder().decode(dbf.subarray(from, from + n)).replace(/\0.*$/, "").trim();
  let [from, size] = [1, 0];
  for (let at = 32; dbf[at] !== 13; at += 32) {
    size = dbf[at + 16]!;
    if (text(at, 11) === "STUSPS") break;
    from += size;
  }
  const wanted = new Set(Object.keys(atlas().states));
  const view = new DataView(shp.buffer, shp.byteOffset, shp.length);
  const states: number[][][] = [];
  for (let at = 100, n = 0; at < shp.length; n++) {
    const next = at + 8 + view.getInt32(at + 4) * 2;
    const state = text(head + n * long + from, size);
    if (wanted.delete(state)) {
      const [parts, points] = [view.getInt32(at + 44, true), view.getInt32(at + 48, true)];
      const starts = Array.from({ length: parts }, (_, k) => view.getInt32(at + 52 + k * 4, true)).concat(points);
      const rings: number[][] = [];
      for (let k = 0; k < parts; k++) {
        const ring: number[] = [];
        for (let p = starts[k]!; p < starts[k + 1]!; p++) ring.push(...project(view.getFloat64(at + 52 + parts * 4 + p * 16, true), view.getFloat64(at + 60 + parts * 4 + p * 16, true), state));
        let area = 0;
        for (let i = 0; i + 3 < ring.length; i += 2) area += ring[i]! * ring[i + 3]! - ring[i + 2]! * ring[i + 1]!;
        // The sheet leaves out the far Aleutians, and islands too small to see.
        if (Math.abs(area / 2) > 0.006 && ring.every((v, i) => i % 2 || v > SHEET.x + 0.3)) rings.push(ring);
      }
      states.push(rings);
    }
    at = next;
  }
  if (wanted.size) throw Error(`No outline for ${[...wanted].join(", ")}`);
  return states;
}
/** The fewest points that keep a ring within `off` of where it was (Douglas and Peucker). */
function thin(ring: number[], off: number): number[] {
  const n = ring.length / 2;
  const kept = new Uint8Array(n);
  // A ring ends where it starts, so it is split at the point farthest from there.
  let far = 0;
  for (let i = 1, most = 0; i < n; i++) {
    const d = Math.hypot(ring[i * 2]! - ring[0]!, ring[i * 2 + 1]! - ring[1]!);
    if (d > most) [far, most] = [i, d];
  }
  kept[0] = kept[far] = kept[n - 1] = 1;
  const spans: [number, number][] = [[0, far], [far, n - 1]];
  for (let s = spans.pop(); s; s = spans.pop()) {
    const [a, b] = s;
    const [ax, az, bx, bz] = [ring[a * 2]!, ring[a * 2 + 1]!, ring[b * 2]!, ring[b * 2 + 1]!];
    const long = Math.hypot(bx - ax, bz - az) || 1e-9;
    let [worst, most] = [0, off];
    for (let i = a + 1; i < b; i++) {
      const d = Math.abs((ring[i * 2]! - ax) * (bz - az) - (ring[i * 2 + 1]! - az) * (bx - ax)) / long;
      if (d > most) [worst, most] = [i, d];
    }
    if (worst) {
      kept[worst] = 1;
      spans.push([a, worst], [worst, b]);
    }
  }
  return ring.filter((_, i) => kept[i >> 1]);
}
/** How much of each pixel is land, 0 to 1. Each row is crossed five times, and each crossing covers its exact width. */
function cover(states: number[][][]): Float32Array {
  const land = new Float32Array(W * H);
  const SUB = 5;
  for (const rings of states) {
    const rows = new Map<number, number[]>();
    for (const ring of rings)
      for (let i = 0; i + 3 < ring.length; i += 2) {
        const [ax, ay, bx, by] = [(ring[i]! - SHEET.x) * FINE, (ring[i + 1]! - SHEET.z) * FINE * SUB, (ring[i + 2]! - SHEET.x) * FINE, (ring[i + 3]! - SHEET.z) * FINE * SUB];
        for (let r = Math.ceil(Math.min(ay, by) - 0.5); r + 0.5 < Math.max(ay, by); r++) {
          const x = ax + ((r + 0.5 - ay) / (by - ay)) * (bx - ax);
          const row = rows.get(r);
          row ? row.push(x) : rows.set(r, [x]);
        }
      }
    for (const [r, xs] of rows) {
      const y = Math.floor(r / SUB);
      if (y < 0 || y >= H) continue;
      xs.sort((a, b) => a - b);
      for (let k = 0; k + 1 < xs.length; k += 2)
        for (let x = Math.max(0, Math.floor(xs[k]!)); x < Math.min(W, xs[k + 1]!); x++) land[y * W + x]! += Math.max(0, Math.min(x + 1, xs[k + 1]!) - Math.max(x, xs[k]!)) / SUB;
    }
  }
  return land.map((v) => Math.min(1, v));
}

/* ---------- The picture ---------- */

if (import.meta.main) {
  mkdirSync(store, { recursive: true });
  const states = await outlines();
  const land = cover(states);
  const rasters = new Map<Part, [height: Raster, colour: Raster]>();
  for (const p of PATCHES) {
    rasters.set(p.part, [await raster(p, "height"), await raster(p, "colour")]);
    console.log("have", p.part);
  }

  const high = new Float32Array(W * H);
  const hue = [0, 1, 2].map(() => new Float32Array(W * H)) as [Float32Array, Float32Array, Float32Array];
  let front: number[] = [];
  const known = new Uint8Array(W * H);
  for (let j = 0; j < H; j++)
    for (let i = 0; i < W; i++) {
      const k = j * W + i;
      if (land[k]! < 0.5) continue;
      const [x, z] = [SHEET.x + (i + 0.5) / FINE, SHEET.z + (j + 0.5) / FINE];
      const part = partAt(x, z);
      const [lon, lat] = locate(part, x, z);
      const [height, colour] = rasters.get(part)!;
      high[k] = sample(height, lon, lat) * upright(part);
      for (const b of [0, 1, 2] as const) hue[b][k] = (sample(colour, lon, lat, b) / 255) ** 2.2;
      known[k] = 1;
      front.push(k);
    }
  // The land carries on a little way past its edges, so that nothing is dark or low where it is cut.
  for (let ring = 0; ring < 14; ring++) {
    const next = new Set<number>();
    for (const k of front) for (const s of [-1, 1, -W, W]) if (k + s >= 0 && k + s < W * H && !known[k + s]) next.add(k + s);
    front = [...next];
    const mean = front.map((k) => {
      const near = [-1, 1, -W, W, -W - 1, -W + 1, W - 1, W + 1].map((s) => k + s).filter((q) => q >= 0 && q < W * H && known[q]);
      return [high, ...hue].map((a) => near.reduce((n, q) => n + a[q]!, 0) / near.length);
    });
    front.forEach((k, i) => {
      known[k] = 1;
      [high[k], hue[0][k], hue[1][k], hue[2][k]] = mean[i] as [number, number, number, number];
    });
  }

  const level = Math.hypot(SUN.x, SUN.z);
  const rise = SUN.y / level;
  const norm = Math.hypot(SUN.x, SUN.y, SUN.z);
  const at = (i: number, j: number) => high[Math.min(H - 1, Math.max(0, j)) * W + Math.min(W - 1, Math.max(0, i))]!;
  const ways = Array.from({ length: 12 }, (_, k) => [Math.cos((k * Math.PI) / 6), Math.sin((k * Math.PI) / 6)] as const);
  const out = Buffer.alloc(W * H * 4);
  for (let j = 0; j < H; j++)
    for (let i = 0; i < W; i++) {
      const k = j * W + i;
      if (!known[k]) continue;
      const h = high[k]!;
      const [dx, dz] = [((at(i + 1, j) - at(i - 1, j)) * FINE) / 2, ((at(i, j + 1) - at(i, j - 1)) * FINE) / 2];
      const facing = Math.max(0, (-dx * SUN.x + SUN.y - dz * SUN.z) / (Math.hypot(dx, 1, dz) * norm));
      let over = -1;
      for (let s = 1.5; s < 64; s += 1 + s * 0.03) over = Math.max(over, ((at(Math.round(i + (SUN.x / level) * s), Math.round(j + (SUN.z / level) * s)) - h) * FINE) / s - rise);
      const lit = 1 - Math.min(1, Math.max(0, over / 0.12 + 0.5));
      let sky = 0;
      for (const [a, b] of ways) {
        let up = 0;
        for (const s of [1, 2, 3, 5, 8, 12, 18, 26]) up = Math.max(up, ((at(Math.round(i + a * s), Math.round(j + b * s)) - h) * FINE) / s);
        sky += 1 / (1 + up * up) / 12;
      }
      // 1 on open, level ground.
      const light = (0.66 * facing * lit * norm) / SUN.y + 0.34 * sky ** 1.5;
      const grey = 0.3 * hue[0][k]! + 0.59 * hue[1][k]! + 0.11 * hue[2][k]!;
      for (const b of [0, 1, 2] as const) {
        const v = (hue[b][k]! * 0.86 + grey * 0.14) * 2.1 * light;
        // Rolls off toward white, so that salt flats and snow keep their shading.
        out[k * 4 + b] = Math.round(255 * (v / (1 + v * 0.55)) ** (1 / 2.2));
      }
      out[k * 4 + 3] = Math.round(land[k]! * 255);
    }

  const pam = Buffer.concat([Buffer.from(`P7\nWIDTH ${W}\nHEIGHT ${H}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n`), out]);
  const put = (name: string, b: Uint8Array | string) => {
    writeFileSync(join(aerial, name + ".part"), b);
    renameSync(join(aerial, name + ".part"), join(aerial, name));
    console.log(name, (b.length / 1000).toFixed(0), "kB");
  };
  for (const [name, size] of [["nation.webp", W], ["nation-small.webp", W / 2]] as const)
    put(name, await run(["cwebp", "-quiet", "-exact", "-q", "76", "-m", "6", "-alpha_q", "90", "-resize", String(size), "0", "-o", "-", "--", "-"], pam));

  // The relief, each sample the mean of the ground round it.
  const [nx, nz] = [Math.round(SHEET.wide / SHEET.step) + 1, Math.round(SHEET.deep / SHEET.step) + 1];
  const relief: number[] = [];
  for (let j = 0; j < nz; j++)
    for (let i = 0; i < nx; i++) {
      let [sum, n] = [0, 0];
      for (let b = -2; b <= 2; b++)
        for (let a = -2; a <= 2; a++) {
          const [p, q] = [Math.round(i * SHEET.step * FINE) + a, Math.round(j * SHEET.step * FINE) + b];
          if (p < 0 || q < 0 || p >= W || q >= H || !known[q * W + p]) continue;
          sum += high[q * W + p]!;
          n++;
        }
      relief.push(n ? Math.round((sum / n) * 2000) : NOWHERE);
    }
  put("nation.ground", pack(predict(relief, nx)));
  // Each point as x and z in hundredths, and 1 where the edge from it to the next has land on one side only.
  const ashore = (x: number, z: number) => (land[Math.floor((z - SHEET.z) * FINE) * W + Math.floor((x - SHEET.x) * FINE)] ?? 0) > 0.5;
  const lines = states.flatMap((rings) =>
    rings.map((ring) => {
      const r = thin(ring, 0.03);
      return r.flatMap((x, i) => {
        if (i % 2) return [];
        const [z, nx = x, nz = r[i + 1]!] = [r[i + 1]!, r[i + 2], r[i + 3]];
        const long = Math.hypot(nx - x, nz - z) || 1;
        const [mx, mz, ox, oz] = [(x + nx) / 2, (z + nz) / 2, ((nz - z) / long) * 0.14, ((x - nx) / long) * 0.14];
        return [Math.round(x * 100), Math.round(z * 100), ashore(mx + ox, mz + oz) && ashore(mx - ox, mz - oz) ? 0 : 1];
      });
    }),
  );
  put("nation.json", JSON.stringify(lines));
  console.log(lines.flat().length / 3, "points in the outlines, heights to", (Math.max(...relief) / 2000).toFixed(2), "units");
}
