/**
 * What each landfill's 1.6 km of ground looks like: a true-colour photograph from the air (USDA NAIP, 1.6 m to a pixel)
 * and the ground's shape every 6.25 m (USGS 3DEP), both in the public domain and both cut to the square the storm twin
 * runs on. The twin itself still runs on the 25 m grid in data/. These two only draw it.
 *
 *   bun src/aerial.ts [how many at once] [facility numbers, for those only]
 *
 * It takes about 40 minutes the first time and fetches only what is missing. The files stay out of git, in aerial/.
 */
import { existsSync, mkdirSync, readFileSync, renameSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { aerial as dir, fleet } from "./data";
import { ACROSS, FINE, pack, predict, SURVEY } from "./twin";

const PIXELS = 1024;
/**
 * The window of the landfill that was flown twice, in metres of UTM zone 19N (EPSG:6348, the surveys' own): its west,
 * south, east and north. The study's cells are 10 m from a corner at 521200, 4981410, and the scene is drawn from the
 * middle of the first to the middle of the last (tools/week1_capture/lidar_capture.py, `bounds`).
 */
export const FLOWN = { name: "flown", epsg: "26919", box: [521205, 4980415, 522195, 4981405] } as const;
const NAIP = "https://imagery.nationalmap.gov/arcgis/rest/services/USGSNAIPPlus/ImageServer/exportImage";
const DEM = "https://elevation.nationalmap.gov/arcgis/rest/services/3DEPElevation/ImageServer/exportImage";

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
async function get(url: string, params: Record<string, string>, tries = 4): Promise<Uint8Array> {
  const query = new URLSearchParams({ bboxSR: "4326", imageSR: "4326", f: "image", ...params });
  for (let n = 1; ; n++) {
    try {
      const r = await fetch(url + "?" + query, { signal: AbortSignal.timeout(90_000) });
      const type = r.headers.get("content-type") ?? "";
      if (!r.ok || /json|html/.test(type)) throw Error(r.status + " " + type);
      return new Uint8Array(await r.arrayBuffer());
    } catch (e) {
      if (n === tries) throw e;
      await Bun.sleep(3000 * n);
    }
  }
}
const box = ([lon, lat]: [number, number], half: number) => {
  const [x, y] = degrees(lat, half);
  return [lon - x, lat - y, lon + x, lat + y].join(",");
};
const photo = (at: [number, number], to: string) => picture({ bbox: box(at, ACROSS / 2), size: PIXELS + "," + PIXELS }, to);
const window = (_: [number, number], to: string) => picture({ bbox: FLOWN.box.join(","), bboxSR: FLOWN.epsg, imageSR: FLOWN.epsg, size: "1600,1600" }, to);
async function picture(where: Record<string, string>, to: string) {
  const jpg = await get(NAIP, { ...where, format: "jpg", compressionQuality: "92" });
  // Where no survey flew, the service answers with an empty picture.
  if (jpg.length < 14_000) return false;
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

if (import.meta.main) {
  mkdirSync(dir, { recursive: true });
  const only = process.argv.slice(3);
  const flown = { id: FLOWN.name, name: "The landfill flown twice", state: "ME", at: [0, 0] as [number, number] };
  const jobs = [
    ["webp", window, flown] as const,
    ...fleet.sites.filter((s) => s.grid !== undefined).flatMap((s) => [["webp", photo, s] as const, ["ground", shape, s] as const]),
  ]
    .filter(([, , s]) => !only.length || only.includes(s.id))
    .filter(([kind, , s]) => !existsSync(join(dir, s.id + "." + kind)));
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
  await Promise.all(Array.from({ length: Number(process.argv[2] ?? 6) }, lane));
  console.log(done, "done,", (bytes / 1e6).toFixed(1), "MB");
  if (missing.length) console.log("Missing:\n" + missing.join("\n"));
}
