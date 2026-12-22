/**
 * Photographs one model on its own, from as many angles as asked, so that every part can be judged close up.
 *
 *   bun src/studio.ts compactor out.png "35 14 13 0 1.8 0 30" "90 4 4 2.2 1 1.4 28" --light golden --t 2 --size 1400x900
 *
 * A camera is: azimuth and elevation in degrees, distance, the point it looks at (x y z), and the field of view.
 * The model is a file in src/models/ that exports `exhibit(option)`. Several cameras make one contact sheet.
 */
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { chromium } from "playwright-core";

const argv = process.argv.slice(2);
const flag = (name: string, fallback: string) => {
  const i = argv.indexOf(`--${name}`);
  return i < 0 ? fallback : argv.splice(i, 2)[1]!;
};
const light = flag("light", "clear");
const t = Number(flag("t", "0"));
const [w, h] = flag("size", "1400x900").split("x").map(Number) as [number, number];
const columns = Number(flag("columns", "0"));
const ground = flag("ground", "dirt");
const option = flag("option", "");
const [model, out, ...cameras] = argv;
if (!model || !out || !cameras.length) throw Error('usage: bun src/studio.ts <model> <out.png> "az el dist x y z fov" ... [--light clear|golden|overcast] [--t s] [--size WxH]');

const root = resolve(import.meta.dir);
const bundle = await Bun.build({
  entrypoints: ["studio:entry"],
  target: "browser",
  format: "esm",
  sourcemap: "inline",
  plugins: [
    {
      name: "one-model",
      setup(b) {
        b.onResolve({ filter: /^studio:entry$/ }, () => ({ path: "entry", namespace: "studio" }));
        b.onLoad({ filter: /.*/, namespace: "studio" }, () => ({
          contents: `import { exhibit } from "${root}/models/${model}.ts";\nimport "${root}/models/studio-page.ts";\nObject.assign(window, { exhibit });`,
          loader: "ts",
        }));
      },
    },
  ],
});
if (!bundle.success) throw new AggregateError(bundle.logs, "The studio page did not bundle");
const script = await bundle.outputs[0]!.text();
const engine = Bun.file(resolve(root, "../engine/landfill.wasm"));
const server = Bun.serve({
  port: 0,
  async fetch(request) {
    const { pathname } = new URL(request.url);
    if (pathname === "/page.js") return new Response(script, { headers: { "content-type": "text/javascript" } });
    if (pathname === "/landfill.wasm" && (await engine.exists())) return new Response(engine, { headers: { "content-type": "application/wasm" } });
    return new Response("<!doctype html><style>body{margin:0;background:#111}canvas{display:block}</style><body><script type=module src=/page.js></script>", {
      headers: { "content-type": "text/html" },
    });
  },
});
const browser = await chromium.launch({ channel: "chrome", args: ["--use-gl=angle", "--use-angle=metal", "--enable-gpu", "--ignore-gpu-blocklist"] });
try {
  const cols = columns || Math.ceil(Math.sqrt(cameras.length));
  const page = await browser.newPage({ viewport: { width: w, height: h } });
  page.on("pageerror", (e) => console.log("pageerror:", e.message));
  page.on("console", (m) => (m.type() === "error" || m.type() === "warning" || m.text().startsWith("studio:")) && console.log(m.text().slice(0, 1500)));
  await page.goto(server.url.href);
  await page.waitForFunction("window.studio && window.exhibit", undefined, { timeout: 30_000 });
  const shots = cameras.map((c) => c.split(/\s+/).map(Number));
  const png = await page.evaluate(
    async (o) => (window as unknown as { studio(o: unknown): Promise<string> }).studio(o),
    { model, light, t, w, h, cols, shots, ground, option },
  );
  mkdirSync(dirname(resolve(out)), { recursive: true });
  writeFileSync(out, Buffer.from(png.split(",")[1]!, "base64"));
  console.log(out);
} finally {
  await browser.close();
  server.stop(true);
}
