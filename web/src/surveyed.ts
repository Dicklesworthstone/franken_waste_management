/**
 * The USGS lidar surveys under each landfill's square: the ground every 6.25 m from the newest of them, and what each
 * traced landfill gained from one survey to the next. Writes src/surveyed.json and, into `dir`, a new <id>.ground for
 * each square.
 *
 *   bun src/surveyed.ts <dir> [lanes] [id ...]
 *
 * The 3DEP elevation service keeps each lidar survey as rasters of its own: 1 m DEMs, and before them 1/9 arc-second
 * (about 3 m) ones. Asked for a square as src/aerial.ts asks, it does not draw the newest of them. At Juniper Ridge it
 * drew the 1/9 arc-second survey of 2010, under two surveys flown in 2021–23. So for each square in src/footprints.json
 * the catalog is asked for the rasters over it, and the service draws each survey alone over the same 6.25 m samples
 * (a locked mosaic); the 1/9 arc-second rasters come in quarter-degree tiles, and the tiles of one project are one
 * survey. The new ground is the newest survey, then each older one where the newer have no height, then the ground
 * web/aerial/<id>.ground already holds; each raised or lowered onto the one before it (`layered`, twin.ts). On a traced
 * square, the newest survey that covers the whole footprint is then laid over it and 50 m around it, levelled on the
 * ground 50 to 200 m out (`overlay`): a landfill grows between surveys, and one drawn from two of them would show the
 * fill between them as a cliff where the newer ends. The raster the earlier ground matches, to the decimetre, is
 * recorded as `served`. For each pair of surveys over a traced footprint, `gain` (twin.ts) counts the change on it
 * after levelling the two on the ground around it.
 *
 * Nothing else is kept: the surveys are read into memory and dropped. Four squares at a time unless `lanes` says
 * otherwise. Without ids, a square already in the file around the same point, whose ground is in `dir` as recorded, is
 * not asked again; one named is.
 */
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { box, DEM, get } from "./aerial";
import { ACROSS, apart, FINE, footing, gain, layered, overlay, pack, predict, restore, RING, traceHash, unpack, type Gain } from "./twin";

const here = import.meta.dir;
const CATALOG = DEM.replace(/exportImage$/, "query");
const OUT = join(here, "surveyed.json");
type Traced = { at: [number, number]; seen: string; rows: string; glance?: string };
const footprints = JSON.parse(readFileSync(join(here, "footprints.json"), "utf8")) as Record<string, Traced>;
const aerial = resolve(here, "../aerial");
const sha256 = (b: Uint8Array) => Bun.SHA256.hash(b, "hex") as string;

/**
 * What a catalog raster is: a lidar survey's 1 m DEM, the older 1/9 arc-second DEMs made from lidar, or the seamless
 * 1/3 and 1 arc-second layers stitched from many sources. Only the first two are one survey, with the days it flew. The
 * catalog titles a 1 m DEM "USGS 1 Meter ..." or "USGS one meter ..." (about a third of them, in December 2026).
 */
export type Kind = "1 m" | "1/9″" | "1/3″" | "1″";
export const kindOf = (title: string): Kind | undefined =>
  /^USGS (1|one) meter\b/i.test(title) ? "1 m" : /1\/9 arc-second/i.test(title) ? "1/9″" : /^USGS 1\/3 Arc Second/.test(title) ? "1/3″" : /^USGS 1 Arc Second/.test(title) ? "1″" : undefined;
const dated = (k: Kind) => k === "1 m" || k === "1/9″";
/** A 1/9 arc-second tile's project: ned19_n35x00_w090x00_tn_shelbyco_2012 is ned19_tn_shelbyco_2012. */
export const project = (name: string) => name.replace(/^ned19_n\d+x\d+_w\d+x\d+_/, "ned19_");

/** One lidar survey over a square. */
export interface Survey {
  /** Its name in the 3DEP catalog, what it is, and the first and last days it flew. */
  survey: string;
  kind: Kind;
  flown: [string, string];
  /** The share of the square it has a height for, and of the traced footprint where there is one. */
  square: number;
  cover?: number;
}
export interface Surveyed {
  at: [number, number];
  /** Where a traced footprint is on the square: the footprint it was computed on (`traceHash` of its rows). */
  traced?: string;
  /** Newest first. */
  surveys: Survey[];
  /** The raster the earlier ground (web/aerial/<id>.ground before this) matches on 95 % of samples or more, to the decimetre. */
  served?: { survey: string; kind: Kind; match: number };
  /**
   * Where the new ground comes from: each survey and the share of the square it gave, and of the traced footprint where
   * there is one (the earlier ground as "earlier"); and the new file's SHA-256.
   */
  ground: { from: [string, number, number?][]; sha256: string };
  /** For each pair of surveys over a traced footprint, earlier first: what it gained from one to the other. */
  pairs: ({ from: string; to: string } & Gain)[];
  /** On a traced square, the survey laid over the footprint, and how far it was raised (+) or lowered (−) to meet the rest, in mm. */
  foot?: { survey: string; shift: number };
}

/** The rasters over a square, by survey or seamless layer. */
export async function catalog(at: [number, number]) {
  const [w, s, e, n] = box(at, ACROSS / 2).split(",").map(Number) as [number, number, number, number];
  const q = new URLSearchParams({
    geometry: JSON.stringify({ xmin: w, ymin: s, xmax: e, ymax: n, spatialReference: { wkid: 4326 } }),
    geometryType: "esriGeometryEnvelope",
    spatialRel: "esriSpatialRelIntersects",
    outFields: "OBJECTID,Name,Category,title,StartDate,EndDate,Best",
    returnGeometry: "false",
    f: "json",
  });
  for (let n = 1; ; n++) {
    try {
      const r = await fetch(`${CATALOG}?${q}`, { signal: AbortSignal.timeout(120_000) });
      if (!r.ok) throw Error(`${r.status}`);
      const j = (await r.json()) as { features?: { attributes: Record<string, any> }[]; error?: { message: string } };
      if (j.error || !j.features) throw Error(j.error?.message ?? "no features");
      const groups = new Map<string, { kind: Kind; name: string; ids: number[]; start: string; end: string }>();
      const day = (v: unknown) => String(v ?? "").replace(/^(\d{4})(\d\d)(\d\d)$/, "$1-$2-$3");
      for (const { attributes: f } of j.features) {
        const kind = kindOf(String(f.title ?? ""));
        if (f.Category !== 1 || !kind) continue;
        const name = project(String(f.Name));
        const key = `${kind} ${name}`;
        const g = groups.get(key) ?? { kind, name, ids: [] as number[], start: day(f.StartDate), end: day(f.EndDate) };
        g.ids.push(f.OBJECTID);
        // Tiles of one project may carry different days; the survey spans them all.
        if (day(f.StartDate) < g.start) g.start = day(f.StartDate);
        if (day(f.EndDate) > g.end) g.end = day(f.EndDate);
        groups.set(key, g);
      }
      return [...groups.values()];
    } catch (e) {
      if (n === 4) throw e;
      await Bun.sleep(5000 * n);
    }
  }
}
/** One raster alone over the square, sampled as src/aerial.ts samples it: NaN where it has no height. */
export async function drawn(at: [number, number], ids: number[]) {
  const step = ACROSS / (FINE - 1);
  const raw = await get(DEM, {
    bbox: box(at, ACROSS / 2 + step / 2),
    size: FINE + "," + FINE,
    format: "bsq",
    pixelType: "F32",
    noData: "-9999",
    interpolation: "RSP_BilinearInterpolation",
    mosaicRule: JSON.stringify({ mosaicMethod: "esriMosaicLockRaster", lockRasterIds: ids }),
  });
  if (raw.length < FINE * FINE * 4) throw Error(`expected ${FINE * FINE} heights, got ${raw.length} bytes`);
  const z = new Float32Array(raw.slice(0, FINE * FINE * 4).buffer);
  return Float64Array.from(z, (v) => (v > -200 && v < 6500 ? v : NaN));
}
const share = (part: number, all: number) => Math.round((part / all) * 1000) / 1000;
/** The first and last days a date stands for: 2012, 2012-01 and 200304 (April 2003) are whole years or months. */
const firstDay = (d: string) => (d.length >= 10 ? d : d.length === 6 ? `${d.slice(0, 4)}-${d.slice(4)}-01` : d.length === 7 ? `${d}-01` : `${d.slice(0, 4)}-01-01`);
const lastDay = (d: string) => (d.length >= 10 ? d : d.length === 6 ? `${d.slice(0, 4)}-${d.slice(4)}-31` : d.length === 7 ? `${d}-31` : `${d.slice(0, 4)}-12-31`);

async function one(id: string, t: Traced, dir: string): Promise<Surveyed> {
  const file = join(aerial, `${id}.ground`);
  if (!existsSync(file)) throw Error(`${file} is missing. Run bun src/aerial.ts.`);
  const earlier = restore(unpack(new Uint8Array(readFileSync(file))), FINE);
  const traced = t.rows && !t.glance ? footing(t.rows, FINE) : undefined;
  const all = FINE * FINE;
  const onFoot = traced?.reduce((s, v) => s + v, 0) ?? 0;
  const surveys: (Survey & { z: Float64Array })[] = [];
  let served: Surveyed["served"];
  for (const g of await catalog(t.at)) {
    const z = await drawn(t.at, g.ids);
    let [has, foot, same] = [0, 0, 0];
    for (let k = 0; k < all; k++) {
      if (!Number.isFinite(z[k]!)) continue;
      has++;
      if (traced?.[k]) foot++;
      if (Math.abs(Math.round(z[k]! * 10) - earlier[k]!) <= 1) same++;
    }
    if (!has) continue;
    const match = share(same, has);
    if (match >= 0.95 && share(has, all) >= 0.5 && (!served || match > served.match)) served = { survey: g.name, kind: g.kind, match };
    if (dated(g.kind)) surveys.push({ survey: g.name, kind: g.kind, flown: [g.start, g.end], square: share(has, all), ...(traced && { cover: share(foot, onFoot) }), z });
  }
  // Newest first: by the last day flown, then the one that covers more.
  surveys.sort((a, b) => b.flown[1].localeCompare(a.flown[1]) || b.square - a.square || a.survey.localeCompare(b.survey));
  const { z, which } = layered(
    surveys.map((s) => s.z),
    Float64Array.from(earlier, (v) => v / 10),
  );
  // One survey over the whole landfill: the newest that has a height for nearly all of its footprint.
  let foot: Surveyed["foot"];
  const whole = surveys.findIndex((s) => (s.cover ?? 0) >= 0.98);
  if (traced && whole >= 0) {
    const far = apart(traced, FINE);
    const shift = overlay(z, which, surveys[whole]!.z, whole, far.map((d) => +(d <= RING[0])), far.map((d) => +(d > RING[0] && d <= RING[1])));
    foot = { survey: surveys[whole]!.survey, shift: Math.round(shift * 1000) };
  }
  const from = Array.from({ length: surveys.length + 1 }, (_, i) => which.reduce((c, w) => c + +(w === i), 0) / all);
  const bytes = pack(predict([...z].map((v) => Math.round(v * 10)), FINE));
  writeFileSync(join(dir, `${id}.ground`), bytes);
  const pairs: Surveyed["pairs"] = [];
  if (traced)
    for (let i = surveys.length - 1; i >= 0; i--)
      for (let j = i - 1; j >= 0; j--) {
        const [a, b] = [surveys[i]!, surveys[j]!];
        // Surveys flown in overlapping windows see the same months twice, not a change. A day given by its year or
        // month alone is the whole of it.
        if (lastDay(a.flown[1]) >= firstDay(b.flown[0])) continue;
        const g = gain(a.z, b.z, t.rows);
        if (g) pairs.push({ from: a.survey, to: b.survey, ...g });
      }
  return {
    at: t.at,
    ...(traced && { traced: traceHash(t.rows) }),
    surveys: surveys.map(({ z: _z, ...s }) => s),
    ...(served && { served }),
    ground: {
      from: from
        .map((v, i) => {
          let foot = 0;
          if (traced) for (let k = 0; k < all; k++) if (traced[k] && which[k] === i) foot++;
          const name = i < surveys.length ? surveys[i]!.survey : "earlier";
          return (traced ? [name, Math.round(v * 1000) / 1000, share(foot, onFoot)] : [name, Math.round(v * 1000) / 1000]) as [string, number, number?];
        })
        .filter(([, v, f]) => v > 0 || (f ?? 0) > 0),
      sha256: sha256(bytes),
    },
    pairs,
    ...(foot && { foot }),
  };
}

if (import.meta.main) {
  const [dir, lanes = "4", ...only] = process.argv.slice(2);
  if (!dir) throw Error("Name the folder for the new grounds: bun src/surveyed.ts <dir> [lanes] [id ...]");
  mkdirSync(dir, { recursive: true });
  const done: Record<string, Surveyed> = existsSync(OUT) ? JSON.parse(readFileSync(OUT, "utf8")) : {};
  const kept = (id: string, t: Traced) => {
    const d = done[id];
    if (!d?.ground || d.at[0] !== t.at[0] || d.at[1] !== t.at[1]) return false;
    if ((d.traced ?? "") !== (t.rows && !t.glance ? traceHash(t.rows) : "")) return false;
    const f = join(dir, `${id}.ground`);
    return existsSync(f) && sha256(new Uint8Array(readFileSync(f))) === d.ground.sha256;
  };
  const todo = Object.entries(footprints).filter(([id, t]) => (only.length ? only.includes(id) : !kept(id, t)));
  console.log(todo.length, "to ask,", Object.keys(done).length, "already in", OUT);
  const failed: string[] = [];
  let [next, finished] = [0, 0];
  const save = () => {
    const lines = Object.keys(done)
      .sort()
      .map((id) => `${JSON.stringify(id)}: ${JSON.stringify(done[id])}`);
    writeFileSync(OUT + ".part", `{\n${lines.join(",\n")}\n}\n`);
    renameSync(OUT + ".part", OUT);
  };
  const lane = async () => {
    while (next < todo.length) {
      const [id, t] = todo[next++]!;
      try {
        done[id] = await one(id, t, dir);
      } catch (e) {
        failed.push(`${id}: ${(e as Error).message}`);
      }
      if (++finished % 25 === 0) {
        save();
        console.log(finished, "of", todo.length, new Date().toISOString());
      }
    }
  };
  await Promise.all(Array.from({ length: Number(lanes) }, lane));
  save();
  console.log(finished, "asked,", failed.length, "failed");
  if (failed.length) console.log("Failed:\n" + failed.join("\n"));
}
