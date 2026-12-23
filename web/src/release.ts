import { lstatSync, readdirSync } from "node:fs";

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
