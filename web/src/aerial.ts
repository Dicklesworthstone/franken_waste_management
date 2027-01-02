/**
 * What each landfill's 1.6 km of ground looks like: a true-colour photograph from the air (USDA NAIP, 1.6 m to a pixel,
 * or where NAIP does not fly, in Alaska, Hawaii and Puerto Rico, the orthoimagery of the USGS NAIP Plus service) and
 * the ground's shape every 6.25 m (USGS 3DEP), all in the public domain and all cut to the square the storm twin runs on.
 * The twin itself still runs on the 25 m grid in data/. These two only draw it.
 *
 *   bun src/aerial.ts [how many at once] [facility numbers, for those only]
 *
 * It takes an hour or two the first time and fetches only what is missing, and any landfill that is named. The files stay
 * out of git, in aerial/.
 *
 * With --trees it does the same for the trees: where a USGS laser survey has flown over the whole square, each one it met,
 * with its height and the width of its crown. That reads some 100 MB and takes a minute or two for each landfill.
 */
import { existsSync, mkdirSync, readFileSync, renameSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { aerial as dir, drawn } from "./data";
import { type Corners, lonLat, mercator, read, surveys as flights, treetops } from "./laser";
import { ACROSS, FINE, pack, packTrees, predict, SURVEY } from "./twin";

const PIXELS = 1024;
/**
 * The window of the landfill that was flown twice, in metres of UTM zone 19N (EPSG:6348, the surveys' own): its west,
 * south, east and north. The study's cells are 10 m from a corner at 521200, 4981410, and the scene is drawn from the
 * middle of the first to the middle of the last (tools/week1_capture/lidar_capture.py, `bounds`).
 */
export const FLOWN = { name: "flown", epsg: "26919", box: [521205, 4980415, 522195, 4981405] } as const;
const NAIP = "https://imagery.nationalmap.gov/arcgis/rest/services/USGSNAIPPlus/ImageServer/exportImage";
export const DEM = "https://elevation.nationalmap.gov/arcgis/rest/services/3DEPElevation/ImageServer/exportImage";

/** Degrees across for a distance at a point: the same radii the terrain capture used (tools/decision_checks/relief.py). */
export function degrees(lat: number, metres: number): [lon: number, lat: number] {
  const angle = (lat * Math.PI) / 180;
  const f = 1 / 298.257223563;
  const e2 = f * (2 - f);
  const den = 1 - e2 * Math.sin(angle) ** 2;
  const east = (6378137 * Math.cos(angle)) / Math.sqrt(den);
  const north = (6378137 * (1 - e2)) / den ** 1.5;
  return [(metres / east) * (180 / Math.PI), (metres / north) * (180 / Math.PI)];
}
/**
 * What a map service has of a box. Left to itself, it adds ground to the north and south of a box that isn't as wide in
 * degrees as it is tall, so it is told not to, and then asked what it gave.
 */
export async function get(url: string, params: { bbox: string; size: string } & Record<string, string>, tries = 4): Promise<Uint8Array> {
  const query = (f: string) => `${url}?${new URLSearchParams({ bboxSR: "4326", imageSR: "4326", adjustAspectRatio: "false", f, ...params })}`;
  const asked = params.bbox.split(",").map(Number);
  for (let n = 1; ; n++) {
    try {
      const told = await fetch(query("json"), { signal: AbortSignal.timeout(90_000) });
      if (!told.ok) throw Error(`${told.status}`);
      const { extent: e, error } = (await told.json()) as { extent: Record<"xmin" | "ymin" | "xmax" | "ymax", number>; error?: { message: string } };
      if (error) throw Error(error.message);
      const given = [e.xmin, e.ymin, e.xmax, e.ymax];
      if (given.some((v, i) => Math.abs(v - asked[i]!) > (asked[2]! - asked[0]!) / 1000)) throw Error(`asked for ${asked} and was given ${given}`);
      const r = await fetch(query("image"), { signal: AbortSignal.timeout(90_000) });
      const type = r.headers.get("content-type") ?? "";
      if (!r.ok || /json|html/.test(type)) throw Error(r.status + " " + type);
      return new Uint8Array(await r.arrayBuffer());
    } catch (e) {
      if (n === tries) throw e;
      await Bun.sleep(3000 * n);
    }
  }
}
export const box = ([lon, lat]: [number, number], half: number) => {
  const [x, y] = degrees(lat, half);
  return [lon - x, lat - y, lon + x, lat + y].join(",");
};
/**
 * The newest NAIP flight over the square, from the Planetary Computer's copy of USDA's quarter quads, which answers far
 * faster than the USGS service and cuts the same pixels. Where it has no whole square, the USGS service's NAIP Plus,
 * which adds the orthoimagery that states and the USGS fly where NAIP does not go.
 */
const photo = async (at: [number, number], to: string) =>
  (await mosaic(box(at, ACROSS / 2), to)) || (await picture({ bbox: box(at, ACROSS / 2), size: PIXELS + "," + PIXELS }, to, true));
const STAC = "https://planetarycomputer.microsoft.com/api/stac/v1/search";
const CROP = "https://planetarycomputer.microsoft.com/api/data/v1/item/crop/";
async function ask(url: string, init?: RequestInit, tries = 4): Promise<Response> {
  for (let n = 1; ; n++) {
    try {
      const r = await fetch(url, { ...init, signal: AbortSignal.timeout(90_000) });
      if (!r.ok) throw Error(`${r.status} ${(await r.text()).slice(0, 200)}`);
      return r;
    } catch (e) {
      if (n === tries) throw e;
      await Bun.sleep(3000 * n);
    }
  }
}
/** Sixteen work folders, each used by one mosaic at a time and written over by the next, so that nothing piles up. */
const slots = Array.from({ length: 16 }, (_, i) => i);
async function mosaic(bbox: string, to: string) {
  const slot = slots.pop()!;
  try {
    return await layered(join(tmpdir(), "fwaste-naip", String(slot)), bbox, to);
  } finally {
    slots.push(slot);
  }
}
/**
 * Each quarter quad of the newest year cut to the box in degrees, as the USGS service cuts it, and laid under the newer
 * ones. Older years fill only what the newest leaves empty, and a square that is still not whole is not NAIP's.
 */
async function layered(work: string, bbox: string, to: string) {
  const b = bbox.split(",").map(Number);
  const found = (await (await ask(STAC, { method: "POST", headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ collections: ["naip"], bbox: b, sortby: [{ field: "datetime", direction: "desc" }], limit: 40 }) })).json()) as { features: { id: string; properties: { datetime: string } }[] };
  if (!found.features.length) return false;
  mkdirSync(work, { recursive: true });
  const layers: string[] = [];
  let whole = 0;
  for (const year of [...new Set(found.features.map((f) => f.properties.datetime.slice(0, 4)))]) {
    for (const f of found.features.filter((f) => f.properties.datetime.startsWith(year))) {
      const png = join(work, layers.length + ".png");
      const q = new URLSearchParams({ collection: "naip", item: f.id, assets: "image", asset_bidx: "image|1,2,3", resampling: "bilinear" });
      writeFileSync(png, new Uint8Array(await (await ask(`${CROP}${bbox}/${PIXELS}x${PIXELS}.png?${q}`)).arrayBuffer()));
      layers.push(png);
    }
    const run = Bun.spawnSync(["magick", ...layers, "-background", "none", "-compose", "DstOver", "-layers", "flatten", join(work, "all.png")]);
    if (run.exitCode) throw Error(run.stderr.toString());
    whole = Number(Bun.spawnSync(["magick", join(work, "all.png"), "-alpha", "extract", "-format", "%[fx:mean]", "info:"]).stdout.toString());
    if (whole > 0.999) break;
  }
  if (!(whole > 0.98)) return false;
  const flat = Bun.spawnSync(["magick", join(work, "all.png"), "-background", "black", "-alpha", "remove", "-alpha", "off", "png:-"]);
  if (flat.exitCode) throw Error(flat.stderr.toString());
  // Over some bases the quads are whole but black: the survey is not shown there.
  if (dark(flat.stdout, "png")) return false;
  const run = Bun.spawn(["cwebp", "-quiet", "-q", "68", "-m", "6", "-o", to, "--", "-"], { stdin: flat.stdout, stderr: "pipe" });
  if (await run.exited) throw Error(await new Response(run.stderr).text());
  return true;
}
/**
 * Whether a square has black where the survey is missing or not shown: a square with more than 1% of its blocks of 16
 * by 16 pixels black is not whole. The service's JPEG leaves missing ground near black, under 1.5%; dark water is near
 * black too, but not across a whole block. The Planetary Computer's lossless PNG leaves it exactly black, which deep
 * water is not: the prairie potholes around Devils Lake ND fill 2% of its blocks under 1.5%, and none at 0.
 */
export function dark(image: Uint8Array, format: "jpg" | "png") {
  const below = format === "png" ? "0" : "1.5%";
  const black = Bun.spawnSync(["magick", format + ":-", "-colorspace", "gray", "-scale", "64x64", "-threshold", below, "-negate", "-format", "%[fx:mean]", "info:"], { stdin: image });
  return black.exitCode !== 0 || !(Number(black.stdout.toString()) < 0.01);
}
const window = (_: [number, number], to: string) => picture({ bbox: FLOWN.box.join(","), bboxSR: FLOWN.epsg, imageSR: FLOWN.epsg, size: "1600,1600" }, to);
async function picture(where: { bbox: string; size: string } & Record<string, string>, to: string, whole = false) {
  const jpg = await get(NAIP, { ...where, format: "jpg", compressionQuality: "92" });
  // Where no survey flew, the service answers with an empty picture.
  if (jpg.length < 14_000) return false;
  // And where one flew over only part of the square, the rest comes back black.
  if (whole && dark(jpg, "jpg")) return false;
  const run = Bun.spawn(["cwebp", "-quiet", "-q", "68", "-m", "6", "-o", to, "--", "-"], { stdin: jpg, stderr: "pipe" });
  if (await run.exited) throw Error(await new Response(run.stderr).text());
  return true;
}
async function shape(at: [number, number], to: string) {
  // The samples sit on the corners of the square, so the picture reaches half a sample past it.
  const step = ACROSS / (FINE - 1);
  const raw = await get(DEM, { bbox: box(at, ACROSS / 2 + step / 2), size: FINE + "," + FINE, format: "bsq", pixelType: "F32", interpolation: "RSP_BilinearInterpolation" });
  const z = new Float32Array(raw.slice(0, FINE * FINE * 4).buffer);
  if (z.length !== FINE * FINE || !z.every((v) => v > -200 && v < 6500)) return false;
  writeFileSync(to, pack(predict([...z].map((v) => Math.round(v * 10)), FINE)));
  return true;
}
/**
 * The two lidar surveys over the same window, 3 m apart, from the surveys' own published surfaces (USGS Original Product
 * Resolution tiles, 1 m and 0.5 m). The study compares 10 m cells of these. Ground the later flight missed keeps the
 * height the earlier one gave it.
 */
const TILES = {
  "flown-before": ["520980", "522980"].map((t) => "ME_MidCoast_2021_B21/ME_MidCoast_2_2021/TIFF/USGS_OPR_ME_MidCoast_2021_B21_19TEK" + t),
  "flown-after": ["521980", "521981", "522980", "522981"].map((t) => "ME_MidCentral_B23/ME_MidCentral_1_B23/TIFF/USGS_OPR_ME_MidCentral_B23_19TEK" + t),
};
const READ = `
import sys, numpy as np, rasterio
from rasterio.enums import Resampling
from rasterio.transform import from_origin
from rasterio.vrt import WarpedVRT
n, out, west, south, east, north = int(sys.argv[1]), sys.argv[2], *map(float, sys.argv[3:7])
step = (east-west)/(n-1)
z = np.full((n, n), np.nan)
for t in sys.argv[7:]:
    url = "/vsicurl/https://prd-tnm.s3.amazonaws.com/StagedProducts/Elevation/OPR/Projects/"+t+".tif"
    with rasterio.Env(GDAL_DISABLE_READDIR_ON_OPEN="EMPTY_DIR", GDAL_HTTP_MAX_RETRY="3"), rasterio.open(url) as ds:
        with WarpedVRT(ds, crs=ds.crs, transform=from_origin(west-step/2, north+step/2, step, step), width=n, height=n,
                       resampling=Resampling.average, nodata=ds.nodata) as v:
            a = v.read(1, masked=True).filled(np.nan)
    z = np.where(np.isnan(z), a, z)
np.where(np.isnan(z), -9999, z).astype("<f4").tofile(out)
`;
async function surveys() {
  const found: Float32Array[] = [];
  for (const [name, tiles] of Object.entries(TILES)) {
    const raw = join(tmpdir(), name + "-" + process.pid + ".f32");
    const run = Bun.spawn(
      ["uv", "run", "--no-project", "--python", "3.11", "--with", "rasterio==1.4.3", "python", "-I", "-c", READ, String(SURVEY), raw, ...FLOWN.box.map(String), ...tiles],
      { stderr: "pipe" },
    );
    if (await run.exited) throw Error(await new Response(run.stderr).text());
    found.push(new Float32Array(new Uint8Array(readFileSync(raw)).buffer));
  }
  const [before, after] = found as [Float32Array, Float32Array];
  if (!before.every((v) => v > -200)) throw Error("The earlier survey has gaps in it");
  const later = after.map((v, i) => (v > -200 ? v : before[i]!));
  for (const [name, z] of [["flown-before", before], ["flown-after", later]] as const)
    writeFileSync(join(dir, name + ".ground"), pack(predict([...z].map((v) => Math.round(v * 10)), SURVEY)));
}

/** The trees on a landfill's square. Of the surveys that cover all of it, the newest that is dense enough. */
let published: ReturnType<typeof flights> | undefined;
async function wood(at: [number, number], to: string) {
  const [x, y] = degrees(at[1], ACROSS / 2);
  const corner = (i: number, j: number) => [at[0] + i * x, at[1] + j * y] as const;
  const over = (await (published ??= flights())).filter((s) => ([[-1, -1], [1, -1], [-1, 1], [1, 1], [0, 0]] as const).every(([i, j]) => s.covers(corner(i, j))));
  const corners: Corners = [mercator(...corner(-1, 1)), mercator(...corner(1, 1)), mercator(...corner(-1, -1))];
  for (const { name } of over) {
    const sheet = await read(name, corners, ACROSS);
    if (!sheet) continue;
    writeFileSync(to, packTrees(treetops(sheet, ACROSS), ACROSS));
    return true;
  }
  return false;
}
/** The same for the landfill that was flown twice, from the later flight. */
async function twice(_: [number, number], to: string) {
  const [west, south, east, north] = FLOWN.box;
  const sheet = await read("ME_MidCentral_1_B23", [mercator(...lonLat(west, north, 19)), mercator(...lonLat(east, north, 19)), mercator(...lonLat(west, south, 19))], east - west);
  if (!sheet) return false;
  writeFileSync(to, packTrees(treetops(sheet, east - west), east - west));
  return true;
}

if (import.meta.main) {
  mkdirSync(dir, { recursive: true });
  const trees = process.argv.includes("--trees");
  const [lanes = "6", ...only] = process.argv.slice(2).filter((a) => a !== "--trees");
  const flown = { id: FLOWN.name, name: "The landfill flown twice", state: "ME", at: [0, 0] as [number, number] };
  const grounds = drawn;
  const jobs = (trees
    ? [["trees", twice, flown] as const, ...grounds.map((s) => ["trees", wood, s] as const)]
    : [["webp", window, flown] as const, ...grounds.flatMap((s) => [["webp", photo, s] as const, ["ground", shape, s] as const])])
    .filter(([, , s]) => !only.length || only.includes(s.id))
    .filter(([kind, , s]) => only.length || !existsSync(join(dir, s.id + "." + kind)));
  console.log(jobs.length, "files to fetch");
  if ((!only.length || only.includes(FLOWN.name)) && !Object.keys(TILES).every((n) => existsSync(join(dir, n + ".ground")))) await surveys();
  let [done, bytes] = [0, 0];
  const missing: string[] = [];
  const lane = async () => {
    for (let job = jobs.shift(); job; job = jobs.shift()) {
      const [kind, fetcher, s] = job;
      const file = join(dir, s.id + "." + kind);
      const part = file + "." + process.pid + ".part";
      const what = [s.id + "." + kind, s.name, s.state].join(" ");
      try {
        if (await fetcher(s.at, part)) {
          renameSync(part, file);
          bytes += statSync(file).size;
        } else missing.push(what);
      } catch (e) {
        missing.push(what + ": " + (e as Error).message);
      }
      if (++done % 50 === 0) console.log(done, "done,", (bytes / 1e6).toFixed(1), "MB,", missing.length, "missing");
    }
  };
  await Promise.all(Array.from({ length: Number(lanes) }, lane));
  console.log(done, "done,", (bytes / 1e6).toFixed(1), "MB");
  if (missing.length) console.log("Missing:\n" + missing.join("\n"));
}
