/**
 * A square whose survey is missing or not shown comes back black, and it must not be drawn as the landfill's
 * photograph. Dark water must still pass.
 */
import { describe, expect, test } from "bun:test";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { dark } from "./aerial";
import { aerial } from "./data";

/** A 1024 pixel square of grey ground with a patch of the given colour, as `magick` encodes it. */
function square(patch: string, side: number, format: "png" | "jpg") {
  const run = Bun.spawnSync(["magick", "-size", "1024x1024", "xc:gray50", "-fill", patch, "-draw", `rectangle 96,96 ${95 + side},${95 + side}`, ...(format === "jpg" ? ["-quality", "92"] : []), `${format}:-`]);
  if (run.exitCode) throw Error(run.stderr.toString());
  return run.stdout;
}

describe("a square with ground the survey does not show", () => {
  test("is refused where 1% of its blocks are black", () => {
    // 160 pixels on a side is 10 by 10 blocks of 16, 2.4% of the 4,096.
    expect(dark(square("black", 160, "png"), "png")).toBe(true);
    expect(dark(square("black", 160, "jpg"), "jpg")).toBe(true);
    // 64 pixels is 16 blocks, 0.4%.
    expect(dark(square("black", 64, "png"), "png")).toBe(false);
    expect(dark(square("black", 64, "jpg"), "jpg")).toBe(false);
  });
  test("is told from deep water in the lossless picture, which is near black but not black", () => {
    const water = "rgb(2,3,4)";
    expect(dark(square(water, 160, "png"), "png")).toBe(false);
    // The service's JPEG blurs the two together, so there near black counts as missing.
    expect(dark(square(water, 160, "jpg"), "jpg")).toBe(true);
  });
  test("passes the prairie potholes around Devils Lake ND, where the edition has them", () => {
    const file = join(aerial, "D111408.webp");
    if (!existsSync(file)) return;
    const png = Bun.spawnSync(["magick", "webp:-", "png:-"], { stdin: readFileSync(file) });
    expect(png.exitCode).toBe(0);
    expect(dark(png.stdout, "png")).toBe(false);
  });
});
