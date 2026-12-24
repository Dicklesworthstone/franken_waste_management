import { expect, test } from "bun:test";
import { checkRendered, machineSource, references } from "./site-proof";

test("the machine commit can describe the build only when its recorded checkout was clean", () => {
  const note = "local checkout details";
  const revision = "f2".repeat(20);
  for (const uncommitted of [true, null] as const) {
    expect(machineSource({ revision, uncommitted, note })).toEqual({ machineRevision: null, machineUncommitted: uncommitted });
  }
  for (const id of [revision, "98".repeat(32)]) {
    expect(machineSource({ revision: id, uncommitted: false, note })).toEqual({ machineRevision: id, machineUncommitted: false });
  }
  for (const id of [null, "f2f2f2f", "0".repeat(40), "0".repeat(64), revision + "-dirty", "private metadata"]) {
    expect(machineSource({ revision: id, uncommitted: false, note })).toEqual({ machineRevision: null, machineUncommitted: false });
  }
  for (const source of [null, undefined, { revision }, { revision: null, uncommitted: null, note },
    { revision, uncommitted: "false" }, { revision, uncommitted: 0 }]) {
    expect(machineSource(source)).toEqual({ machineRevision: null, machineUncommitted: null });
  }
});

// Parser controls only. The release build repeats these checks on both rendered pages and their assets.
const engine = '<meta name="fwaste-engine" content="/assets/engine-0000000001.wasm">';
const paths = [
  engine,
  '<meta name="fwaste-atlas" content="/assets/atlas-0000000002.json">',
  '<meta name="fwaste-flown" content="/assets/lidar-0000000003.json">',
  '<meta name="fwaste-places" content="/assets/twin-0000000004/">',
  '<meta name="fwaste-physics" content="/assets/landfill-0000000005.js /assets/landfill-0000000006.wasm /assets/packer-jfkw238l.js">',
].join("");

test("the comparison is bound to the modules each page actually names", async () => {
  const assets = await references(paths, engine);
  expect(assets.decision).toBe("/assets/engine-0000000001.wasm");
  expect(assets.machine).toBe("/assets/landfill-0000000006.wasm");
  expect(assets.views).toBe("");
  expect((await references(paths + '<meta name="fwaste-aerial" content="/assets/aerial-bbbbbbbbbb/">', engine)).views).toBe("/assets/aerial-bbbbbbbbbb/");
  for (const [home, quote] of [
    [paths, ""],
    [paths, engine.replace("0000000001", "0000000000")],
    [paths + engine, engine],
    [paths, engine + engine],
    [paths.replace("fwaste-physics", "unrelated"), engine],
    [paths.replace("packer-", "https://example.invalid/"), engine],
    [paths.replace("/assets/twin-", "/../../assets/twin-"), engine],
    [paths.replace(".js ", ".wasm "), engine],
    [paths.replace("lidar-", "lidar-deadbeef?"), engine],
  ] as const) await expect(references(home, quote)).rejects.toThrow();
});

test("a correct number elsewhere in the HTML cannot cover a wrong or missing answer", async () => {
  const home = '<div id="fig-evidence"><p data-ruling><b>Verified</b><span class="exit">exit 0</span><strong>Nothing to report.</strong></p></div>';
  const quote = '<div id="fig-quote"><b data-word>It depends</b><p data-advice>Counter at <strong>$61.78 a ton</strong> or more.</p></div>';
  await checkRendered(home, quote);
  const distraction = "<p>Nothing to report. Verified exit 0 It depends Counter at $61.78 a ton</p>";
  for (const wrong of [home + home, home.replace("Verified", "Refused"), home.replace("Verified", "Not Verified"),
    home.replace("exit 0", "exit 8"), home.replace("exit 0", "exit 08"), home.replace("Nothing", "Error. Nothing"), ""])
    await expect(checkRendered(wrong + distraction, quote)).rejects.toThrow();
  for (const wrong of [quote + quote, quote.replace("61.78", "61.77"), quote.replace("It depends", "Accept"),
    quote.replace("Counter", "Do not Counter"), quote.replace("or more", "or less"), ""])
    await expect(checkRendered(home, wrong + distraction)).rejects.toThrow();
});
