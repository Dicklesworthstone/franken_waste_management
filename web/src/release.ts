import { accessSync, constants, lstatSync, mkdirSync, readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";

/** Builder, link checker and local browser must use one tree. */
export const output = process.env.OUT_DIR ? resolve(process.env.OUT_DIR) : resolve(import.meta.dir, "../out");

/** Pagefind needs a new output. An explicit destination must never be cleared or merged. */
export function newOutput(dir: string) {
  try {
    mkdirSync(dir);
  } catch {
    throw Error("Set OUT_DIR to a new directory under an existing writable parent.");
  }
}

const install = "Run bun install --frozen-lockfile in web/ with the checked-in package.json and bun.lock.";
const sha256 = (data: Uint8Array) => Bun.SHA256.hash(data, "hex");
export const assetHash = (data: string | Uint8Array) => Bun.hash(data).toString(16).padStart(16, "0").slice(0, 10);

// The illustrated set from nation.ts and aerial.ts on December 24, with the squares of the 84 landfills in
// src/located.json fetched again at their new points on December 26 (168 files) and the surveyed trees of the five of
// them that have lidar (1002471, 1002556, 1002645, 1003691, 1007816), and the squares of the 73 landfills first drawn
// on 2024 rain (146 files), and the squares of the landfills first drawn on nClimGrid-Daily rain (236 files: all 118).
// Each of the 84 was looked at and shows its landfill; the 73 and the 118 are cut at the filed point like the rest, and
// about 20 of the 73 and 35 of the 118 show none plainly (docs/website-twins.md, step 1). On December 27 came the
// squares of 3,478 landfills drawn without a ledger or on Daymet rain, NAIP from the Planetary Computer's copy or,
// where NAIP does not fly, the USGS service's NAIP Plus, and the surveyed trees of 1,066 more landfills. Their points
// are not checked, and about 10 of 24 on a contact sheet show a landfill plainly (step 7). NAIP shows two of those
// squares black, at Edwards Air Force Base CA and the Nevada Test Site NV; aerial.ts now refuses such a square, and
// theirs are left out. Then the squares of the 49 landfills without a ledger that src/located.json moves were fetched
// at their new points, with the surveyed trees of 44 of them, and the square and trees of one listed landfill
// drawn since. Those of 14 now left out as the same landfills were set aside. Then the squares of the 92 landfills
// with a ledger moved next were fetched at their new points, with the surveyed trees of 83 of them; their old
// squares and trees, and those of 43 landfills now left out as the same landfills, were set aside: 9,767 files
// in all. On December 30 src/surveyed.ts drew each square's ground again from the newest USGS lidar over it, and
// 1,770 of the 4,310 grounds changed; src/surveyed.json records each one's SHA-256.
// Then src/flights.ts added the two USGS lidar surveys behind each traced landfill's gain, 1,062 .flights files
// recorded in src/flights.json: 10,829 files in all.
// Hash the sorted public names and digests, independent of filesystem enumeration order.
const illustrated = "a5f88e4cbe9ad627399a873d6eb21e09f3d1866dcf4378553b0e615e1d88f30f";

/** Take only names returned by aerialFiles. Check bytes again when copying so
 * that a long render does not mix two editions or hold all the photos in RAM. */
export function aerialInputs(folder: string, names: string[]) {
  const files = [...names].sort();
  const digests = new Map<string, string>();
  const read = (name: string) => {
    const file = join(folder, name);
    try {
      if (lstatSync(folder).isDirectory() && lstatSync(file).isFile()) return readFileSync(file);
    } catch {
      // Do not print local paths or unknown file contents.
    }
    throw Error("Missing regular aerial input. Restore the selected edition and retry.");
  };
  const versions = files.map((name) => {
    const bytes = read(name);
    digests.set(name, sha256(bytes));
    return name + assetHash(bytes);
  });
  const record = files.length ? { count: files.length, sha256: sha256(Buffer.from(JSON.stringify([...digests]))) } : null;
  const url = record ? `/assets/aerial-${assetHash(versions.join())}/` : "";
  return { files, record, url, bytes(name: string) {
    if (!digests.has(name)) throw Error("Unlisted aerial input. Recheck web/aerial locally.");
    const bytes = read(name);
    if (sha256(bytes) !== digests.get(name)) throw Error("Aerial input changed. Retry with a stable edition.");
    return bytes;
  } };
}

export function checkAerial(record: ReturnType<typeof aerialInputs>["record"], pin?: string) {
  if (!record && pin === undefined) return;
  if (!record || record.sha256 !== (pin ?? illustrated))
    throw Error("Missing or changed aerial edition. Restore the selected set or review a new set with bun src/site-proof.ts --aerial before setting FWASTE_AERIAL_SHA256.");
}

/** The builder and the standalone check each bundle the browser code from source.
 * Keep the selected flight table in memory even if a physics build starts in between. */
export async function browserScripts(root: string, flight?: Uint8Array) {
  const names = ["home", "quote", "packer", "painter", "warm"] as const;
  const bundle = await Bun.build({
    entrypoints: names.map((entry) => join(root, `src/client/${entry}.ts`)),
    target: "browser",
    format: "esm",
    splitting: true,
    minify: true,
    plugins: flight ? [{
      name: "selected-flight-table",
      setup(build) {
        build.onLoad({ filter: /\/models\/gull-flight\.json$/ }, () => ({ contents: flight, loader: "json" }));
      },
    }] : [],
    naming: { entry: "[name]-[hash].[ext]", chunk: "[name]-[hash].[ext]" },
  });
  if (!bundle.success) throw new AggregateError(bundle.logs, "The scripts did not bundle");
  const scripts: Record<string, string> = {};
  const files = new Map<string, Uint8Array>();
  for (const file of bundle.outputs) {
    const path = `/assets/${file.path.replace(/^\.?\//, "")}`;
    if (!/^\/assets\/[\w-]+\.js$/.test(path) || files.has(path)) throw Error("Unexpected browser bundle. Check the Bun installation.");
    if (file.kind === "entry-point") {
      const name = names.find((id) => path.startsWith(`/assets/${id}-`));
      if (!name || scripts[name]) throw Error("Unexpected browser entry point. Check src/client.");
      scripts[name] = path;
    }
    files.set(path, new Uint8Array(await file.arrayBuffer()));
  }
  if (!names.every((name) => scripts[name])) throw Error("Missing browser entry point. Check src/client.");
  return { scripts, files };
}

/** Check the packages that build pages and the local search executable. Do
 * not let a missing package trigger a download halfway through a release. */
export function siteTools(root: string) {
  const platform = process.platform === "win32" ? "windows" : process.platform;
  const native = `@pagefind/${platform}-${process.arch}`;
  const modules = join(root, "node_modules");
  try {
    const manifest = readFileSync(join(root, "package.json"));
    const lock = readFileSync(join(root, "bun.lock"));
    const declared = JSON.parse(manifest.toString());
    const locked = Bun.JSONC.parse(lock.toString()) as {
      workspaces: Record<string, Record<string, Record<string, string>>>;
      packages: Record<string, [string]>;
    };
    const workspace = locked.workspaces[""];
    for (const group of ["dependencies", "devDependencies"]) {
      const expected = declared[group] as Record<string, string>;
      const selected = workspace?.[group];
      if (!selected || Object.keys(selected).length !== Object.keys(expected).length ||
          !Object.entries(expected).every(([name, v]) => selected[name] === v && locked.packages[name]?.[0] === `${name}@${v}`))
        throw Error("Manifest and lockfile disagree");
    }
    const versions: Record<string, string> = {};
    for (const name of ["@fontsource-variable/inter", "@fontsource-variable/jetbrains-mono", "markdown-it", "three", "pagefind", native]) {
      const tool = name === native ? "pagefind" : name;
      const group = tool === "pagefind" ? "devDependencies" : "dependencies";
      const expected = declared[group][tool];
      const actual = JSON.parse(readFileSync(join(modules, name, "package.json"), "utf8"));
      if (typeof expected !== "string" || actual.name !== name || actual.version !== expected || locked.packages[name]?.[0] !== `${name}@${expected}`)
        throw Error("Package mismatch");
      versions[name] = expected;
    }
    const bin = join(modules, native, "bin");
    const indexer = ["pagefind_extended", "pagefind"].map((name) => join(bin, platform === "windows" ? name + ".exe" : name))
      .find((file) => lstatSync(file, { throwIfNoEntry: false })?.isFile());
    if (!indexer) throw Error("Missing search binary");
    accessSync(indexer, constants.X_OK);
    return { indexer, record: { bun: Bun.version, manifest: sha256(manifest), lock: sha256(lock), versions, indexer: sha256(readFileSync(indexer)) } };
  } catch {
    throw Error("Missing or mismatched locked website packages or Pagefind binary. " + install);
  }
}

/** Collect only the named site assets. Never copy a directory tree from a developer's checkout. */
export function siteAssets(root: string, chapters: string[], sections: string[]) {
  const files = new Map<string, Buffer>();
  const include = (source: string, url: string, required: boolean) => {
    const names = source.split("/");
    let path = root;
    for (const [i, name] of names.entries()) {
      if (!/^[a-zA-Z0-9_-]+(?:\.[a-z]+)?$/.test(name)) throw Error("Invalid public asset name. Check the chapter and plan identifiers.");
      path = join(path, name);
      const entry = lstatSync(path, { throwIfNoEntry: false });
      if (!entry && !required) return;
      if (i + 1 === names.length ? !entry?.isFile() : !entry?.isDirectory())
        throw Error(`Restore the regular site asset web/${source} from the checkout or regenerate the pictures with bun run stills.`);
    }
    files.set(url, readFileSync(path));
  };
  for (const name of ["icon.svg", "home.css", "site.css", "site.js", "stage.css"]) include(`static/${name}`, `/${name}`, true);
  const picture = (name: string, required = true) => include(`media/${name}`, `/media/${name}`, required);
  picture("icon-180.png");
  for (const id of ["atlas", "fill", "flown", "gas", "hero", "pack", "storm"]) {
    picture(`${id}.webp`);
    picture(`${id}-tall.webp`);
  }
  // Keep the old chapter cards available at their already shared addresses.
  for (const id of new Set(["home", "plan", "records", "airspace", "status", ...chapters])) {
    picture(`share/${id}.jpg`, id === "home");
    picture(`share/${id}-wide.jpg`, false);
  }
  for (const id of sections) {
    picture(`share/plan/${id}.jpg`, false);
    picture(`share/plan/${id}-wide.jpg`, false);
  }
  return files;
}

/** Read all font files and their licenses before the first output write. */
export function fontAssets(root: string) {
  const files = new Map<string, Buffer>();
  for (const [font, pkg, file] of [
    ["inter-latin", "inter", "inter-latin-opsz-normal"],
    ["inter-greek", "inter", "inter-greek-opsz-normal"],
    ["mono-latin", "jetbrains-mono", "jetbrains-mono-latin-wght-normal"],
    ["mono-greek", "jetbrains-mono", "jetbrains-mono-greek-wght-normal"],
  ] as const) {
    const dir = join(root, "node_modules/@fontsource-variable", pkg);
    const read = (path: string) => {
      try {
        if (lstatSync(path).isFile()) return readFileSync(path);
      } catch {
        // Keep local paths out of the diagnostic.
      }
      throw Error(`Missing regular site font or license for ${pkg}. ${install}`);
    };
    files.set(`/fonts/${font}.woff2`, read(join(dir, "files", file + ".woff2")));
    const license = `/fonts/${pkg}-license.txt`;
    if (!files.has(license)) files.set(license, read(join(dir, "LICENSE")));
  }
  return files;
}

/** The reviewed output of src/extract.ts, last changed when every traced landfill was measured on its 6.25 m square,
 * drawn from the newest USGS lidar over it (docs/website-twins.md, steps 4 and 5): 809 landfills with a
 * ledger and 1,243 drawn by their ground alone gained `measured`, what stands above the ground around their
 * footprint, with the lidar surveys under it at 2,000, and 1,062 of them `grew`, what they gained between
 * two surveys. Compared field by field with the cut before it, nothing else changed; terrain, rain and the lidar pair
 * are byte for byte the same. Changing the federal cut requires reviewing all four public outputs together. */
export const federal = {
  "fleet.json.br": "819618a368a1106b6e9e48e664be6be27bbb2feb5d1422446a3ee0fbe1a8f4c4",
  "flown.json.br": "925e5b977c655e643cfe76cc19ffcd47d929eab959ffb534696f260c45357a57",
  "rain.bin.br": "35c2ec351af2e595433378755e0e2a6dea9453990e6873fffaee1b125cc03eb1",
  "terrain.bin.br": "0994d146edfbf886c31d219a1b05bc2ff69d0af0f7855f4e0978289400725ba6",
} as const;
export type ExtractFile = keyof typeof federal;
export const extractFiles = Object.keys(federal) as ExtractFile[];

/** Check before reading or writing. A filename outside the public set may itself be private. */
export function checkExtract(folder: string, mode: "read" | "write" = "read") {
  const expected = new Set<string>(extractFiles);
  const directory = lstatSync(folder, { throwIfNoEntry: false })?.isDirectory();
  const entries = directory ? readdirSync(folder, { withFileTypes: true }) : [];
  if (!directory || (mode === "read" && entries.length !== expected.size) || entries.some((e) => !e.isFile() || !expected.has(e.name)))
    throw Error("Use only the four regular files from src/extract.ts in web/data. Check the directory locally.");
}

/** A filename and valid Brotli encoding alone cannot establish publication rights. */
export function checkFederal(files: Record<ExtractFile, Uint8Array>) {
  for (const file of extractFiles) {
    if (sha256(files[file]) !== federal[file])
      throw Error(`Unreviewed bytes for web/data/${file}. Restore the four public files together or check the studies locally with bun src/extract.ts <studies folder> <storm.json> <nclimgrid.json> <daymet.json> --check.`);
  }
}
