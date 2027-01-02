/**
 * The two USGS lidar surveys behind each traced landfill's `grew` (src/extract.ts), each drawn alone over the 6.25 m
 * square as src/surveyed.ts draws it, for the Lidar twin. Writes <id>.flights into `dir`: the earlier survey's heights
 * and then the later's, in decimetres, predicted and packed as a .ground is. The later is levelled onto the earlier by
 * the plane `gain` takes off, so that the change in the file is the one `grew` measured, and each is kept to decimetres
 * by `decimetres` over the footprint's samples both have, so that water a survey flattened to one height does not tip
 * that change by a few thousand cubic metres the way rounding each sample alone does. A sample one survey has no
 * height for takes the other's, and one that neither has takes the square's own ground, so that nothing seems to move
 * there. Writes src/flights.json: for each landfill the two surveys, the square's middle, the footprint's fingerprint,
 * the share of the square filled in, and the file's SHA-256. Refuses a landfill where `gain` on what came back is not
 * the `grew` the extract recorded, or the footprint's change in the file stands further from it than rounding allows.
 *
 *   bun src/flights.ts <dir> [lanes] [id ...]
 *
 * Run it after the extract. Copy the files into web/aerial when they are reviewed: they are a new aerial edition.
 */
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fleet } from "./data";
import { catalog, drawn } from "./surveyed";
import { decimetres, FINE, footing, gain, levelling, onFootprint, pack, predict, restore, surveysIn, traceHash, unpack, type Gain } from "./twin";

const OUT = join(import.meta.dir, "flights.json");
const aerial = resolve(import.meta.dir, "../aerial");
const sha256 = (b: Uint8Array) => Bun.SHA256.hash(b, "hex") as string;
type Traced = { at: [number, number]; rows: string };
const footprints = JSON.parse(readFileSync(join(import.meta.dir, "footprints.json"), "utf8")) as Record<string, Traced>;
export interface Flights {
  from: string;
  to: string;
  /** The middle of the square, and the fingerprint of the footprint the later survey was levelled for (`traceHash`). */
  at: [number, number];
  traced: string;
  /** The share of the square neither survey had a height for, or only one did. */
  filled: number;
  sha256: string;
}

async function one(id: string, t: Traced, g: { from: string; to: string } & Gain, dir: string): Promise<Flights> {
  const groups = await catalog(t.at);
  const [a, b] = await Promise.all(
    [g.from, g.to].map((name) => {
      const found = groups.find((s) => s.name === name);
      if (!found) throw Error(`the service no longer lists ${name}`);
      return drawn(t.at, found.ids);
    }),
  );
  const again = gain(a!, b!, t.rows);
  for (const k of ["gained", "rise", "fall", "bias", "rms", "ring"] as const)
    if (again?.[k] !== g[k]) throw Error(`${k} is ${again?.[k]} on what came back, and ${g[k]} in the extract`);
  const { plane } = levelling(a!, b!, t.rows)!;
  const later = Float64Array.from(b!, (v, k) => v - plane(k));
  const ground = restore(unpack(new Uint8Array(readFileSync(join(aerial, `${id}.ground`)))), FINE);
  const on = footing(t.rows, FINE);
  const both = (k: number) => !!on[k] && Number.isFinite(a![k]!) && Number.isFinite(later[k]!);
  const [early, late] = [decimetres(a!, both), decimetres(later, both)];
  let filled = 0;
  const whole = (z: number[], other: number[]) =>
    z.map((v, k) => {
      if (Number.isFinite(v)) return v;
      filled++;
      return Number.isFinite(other[k]!) ? other[k]! : ground[k]!;
    });
  const bytes = pack([...predict(whole(early, late), FINE), ...predict(whole(late, early), FINE)]);
  const kept = onFootprint(...surveysIn(bytes), t.rows);
  if (Math.abs(kept.gained - g.gained) > kept.within) throw Error(`the file's footprint gained ${kept.gained} m³, and the extract ${g.gained}`);
  writeFileSync(join(dir, `${id}.flights`), bytes);
  return { from: g.from, to: g.to, at: t.at, traced: traceHash(t.rows), filled: Math.round((filled / (2 * FINE * FINE)) * 1000) / 1000, sha256: sha256(bytes) };
}

if (import.meta.main) {
  const [dir, lanes = "4", ...only] = process.argv.slice(2);
  if (!dir) throw Error("Name the folder for the new files: bun src/flights.ts <dir> [lanes] [id ...]");
  mkdirSync(dir, { recursive: true });
  const done: Record<string, Flights> = existsSync(OUT) ? JSON.parse(readFileSync(OUT, "utf8")) : {};
  const grew = [...fleet.sites, ...fleet.plain].filter((t) => t.grew);
  // One the extract no longer gives a pair goes.
  for (const id of Object.keys(done)) if (!grew.some((t) => t.id === id)) delete done[id];
  const kept = (id: string, g: { from: string; to: string }) => {
    const d = done[id];
    const f = join(dir, `${id}.flights`);
    const t = footprints[id];
    return (
      d?.from === g.from &&
      d.to === g.to &&
      !!t &&
      d.at?.[0] === t.at[0] &&
      d.at[1] === t.at[1] &&
      d.traced === traceHash(t.rows) &&
      existsSync(f) &&
      sha256(new Uint8Array(readFileSync(f))) === d.sha256
    );
  };
  const todo = grew.filter((t) => (only.length ? only.includes(t.id) : !kept(t.id, t.grew!)));
  console.log(todo.length, "to draw of", grew.length);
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
      const t = todo[next++]!;
      try {
        const traced = footprints[t.id];
        if (!traced) throw Error("src/footprints.json has no footprint for it");
        const { flown: _flown, tonnes: _tonnes, ...pair } = t.grew!;
        done[t.id] = await one(t.id, traced, pair, dir);
      } catch (e) {
        failed.push(`${t.id}: ${(e as Error).message}`);
      }
      if (++finished % 25 === 0) {
        save();
        console.log(finished, "of", todo.length, new Date().toISOString());
      }
    }
  };
  await Promise.all(Array.from({ length: Number(lanes) }, lane));
  save();
  console.log(finished, "drawn,", failed.length, "failed");
  if (failed.length) console.log("Failed:\n" + failed.join("\n"));
}
