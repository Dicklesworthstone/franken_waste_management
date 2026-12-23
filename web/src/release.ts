import { lstatSync, mkdirSync, readdirSync, readFileSync } from "node:fs";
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

/** The reviewed output of src/extract.ts in 1c2294f447f36c603988c6eacaec758d79f34200.
 * Changing the federal cut requires reviewing all four public outputs together. */
export const federal = {
  "fleet.json.br": "def388e13ca1c06c6300cb01103dd9c4d4f9fc8b0fd778d5e36dd14917476b76",
  "flown.json.br": "925e5b977c655e643cfe76cc19ffcd47d929eab959ffb534696f260c45357a57",
  "rain.bin.br": "de9ac3855b614f202037f5457fca1c352b31c3ff44b3d82a2a6e6017100a94b2",
  "terrain.bin.br": "97a85a883b1c0221bb7fd2dddadfca45e5945942f2985f558362c82013b3e190",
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
    if (new Bun.CryptoHasher("sha256").update(files[file]).digest("hex") !== federal[file])
      throw Error(`Unreviewed bytes for web/data/${file}. Restore the four public files together or check the studies locally with bun src/extract.ts <studies folder> <storm.json> --check.`);
  }
}
