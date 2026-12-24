/**
 * Builds the whole site into out/: `bun run build`. Needs engine/, which `bun run wasm` and `bun run physics` fill.
 * `--without-machine` leaves out the compactor's chapter and its engine, to work on the rest without FrankenSim.
 */
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { blurbs } from "./blurbs";
import { chapterAlt, sectionAlt } from "./cards";
import { aerial, aerialFiles, atlas, fleet, flown, place } from "./data";
import { Engine } from "./engine";
import { inspectEngines } from "./engines";
import { areas, counts, EXITS, refusals } from "./facts";
import { CHAPTERS, home, homeNav, skyline } from "./home";
import { keep } from "./html";
import { origin, shell, type Shell } from "./layout";
import { bytes, definitions, entries, ref, render, version, words as planWords } from "./plan";
import { answer as lane, built as machineBuilt, files as machine } from "./physics-node";
import { quotePage } from "./quotepage";
import { library, missing, reader, readerDock, search } from "./reader";
import { newOutput, output as out, siteAssets } from "./release";

const root = resolve(import.meta.dir, "..");
// Check both engines before instantiating Wasm or replacing any previous output.
const partial = Bun.argv.includes("--without-machine");
const release = process.env.FWASTE_RELEASE === "1";
if (partial && release) throw Error("A release requires both engines. Omit --without-machine or use a local preview.");
const { found: unmatched, machine: selected, decision } = inspectEngines(resolve(root, ".."), join(root, "engine"), { release, machine: !partial });
for (const p of unmatched) console.warn(`Engine: ${p.what}. Next: ${p.next}.`);
if (release && (unmatched.length || !selected || !decision)) throw Error("A release build needs engines that match their records (src/engines.ts).");
const wasmFile = join(root, "engine/engine.wasm");
if (!decision && !existsSync(wasmFile)) throw Error("The engine is not built: run `bun run wasm` first.");
if (!partial && !selected && !machineBuilt()) throw Error("The machine's engine is not built: run `bun run physics` first.");
const views = aerialFiles();
const assets = siteAssets(root, CHAPTERS.map((c) => c.id), entries.map((e) => e.id));
if (release && selected) await (await import("./gull-flight")).checkFlights(selected);

// Only the standard generated web/out is replaceable. Never remove an explicit OUT_DIR.
if (process.env.OUT_DIR) newOutput(out);
else if (existsSync(join(root, "out"))) rmSync(join(root, "out"), { recursive: true, force: true });

function emit(path: string, data: string | Uint8Array) {
  const dest = join(out, path);
  mkdirSync(dirname(dest), { recursive: true });
  writeFileSync(dest, data);
}
const hash = (data: string | Uint8Array) => Bun.hash(data).toString(16).padStart(16, "0").slice(0, 10);
const versions = new Map<string, string>();
/** A static file's address, with its content hash so that a deploy never mixes two versions. */
function asset(file: string) {
  if (!versions.has(file)) versions.set(file, `${file}?v=${hash(assets.get(file)!)}`);
  return versions.get(file)!;
}

/* ---------- The engine ---------- */
const wasm = decision?.bytes ?? readFileSync(wasmFile);
const engineUrl = `/assets/engine-${hash(wasm)}.wasm`;
// Every number the pages start with comes from the same Rust the visitor will run.
const engine = new Engine(new WebAssembly.Module(wasm));

/* ---------- Scripts ---------- */
const bundle = await Bun.build({
  entrypoints: ["home", "quote", "packer", "painter"].map((entry) => join(root, `src/client/${entry}.ts`)),
  target: "browser",
  format: "esm",
  splitting: true,
  minify: true,
  // Bundle the selected table even if the next physics build has already started.
  plugins: selected ? [{
    name: "selected-flight-table",
    setup(build) {
      build.onLoad({ filter: /\/models\/gull-flight\.json$/ }, () => ({ contents: selected.flight, loader: "json" }));
    },
  }] : [],
  naming: { entry: "[name]-[hash].[ext]", chunk: "[name]-[hash].[ext]" },
});
if (!bundle.success) throw new AggregateError(bundle.logs, "The scripts did not bundle");
const scripts: Record<string, string> = {};
for (const file of bundle.outputs) {
  const path = `/assets/${file.path.replace(/^\.?\//, "")}`;
  if (file.kind === "entry-point") scripts[path.match(/\/(home|quote|packer|painter)-/)![1]!] = path;
  emit(path, new Uint8Array(await file.arrayBuffer()));
}

/* ---------- The machines' engine, from FrankenSim ---------- */
function publishMachine() {
  const door = selected?.script ?? readFileSync(machine.script);
  const solver = selected?.wasm ?? readFileSync(machine.wasm);
  const [doorUrl, solverUrl] = [`/assets/landfill-${hash(door)}.js`, `/assets/landfill-${hash(solver)}.wasm`];
  emit(doorUrl, door);
  emit(solverUrl, solver);
  return `<meta name="fwaste-physics" content="${doorUrl} ${solverUrl} ${scripts.packer}">`;
}
const physicsMeta = partial ? "" : publishMachine();

/* ---------- The catalog of refusals, which its figure fetches when a reader gets near it ---------- */
const catalog = JSON.stringify({ areas: areas.map((a) => a.name), exits: EXITS, rows: refusals });
const catalogUrl = `/assets/refusals-${hash(catalog)}.json`;
emit(catalogUrl, catalog);

/* ---------- The federal data behind the twins ---------- */
const national = JSON.stringify(atlas());
const atlasUrl = `/assets/atlas-${hash(national)}.json`;
emit(atlasUrl, national);
const surveys = JSON.stringify(flown);
const flownUrl = `/assets/lidar-${hash(surveys)}.json`;
emit(flownUrl, surveys);
// One small file for each landfill, fetched when someone picks it.
const each = fleet.sites.map((s): [string, string] => [s.id, JSON.stringify(place(s))]);
const placesUrl = `/assets/twin-${hash(each.map(([, s]) => s).join(""))}/`;
for (const [id, data] of each) emit(`${placesUrl}${id}.json`, data);

/* ---------- What the ground looks like from the air ---------- */
const aerialUrl = `/assets/aerial-${hash(views.map((f) => f + hash(readFileSync(join(aerial, f)))).join())}/`;
for (const f of views) emit(aerialUrl + f, readFileSync(join(aerial, f)));

/* ---------- Pages ---------- */
const HOME_ALT =
  "A 3D map of the United States with a glowing column at each of 894 landfills, as tall as the waste in it. Headline: Run your landfill before you fill it.";
/** A page's share card, drawn by `bun run stills`. A page whose own card hasn't been drawn shows `instead`. */
function share(id: string, alt: string, instead?: Shell["share"]): Shell["share"] {
  const file = (name: string) => {
    const path = `/media/share/${name}.jpg`;
    return assets.has(path) ? asset(path) : undefined;
  };
  const src = file(id);
  if (src) return { src, wide: file(`${id}-wide`), alt };
  if (instead) return instead;
  return { src: file("home") ?? "/media/share/home.jpg", wide: file("home-wide"), alt: HOME_ALT };
}
const page = (o: Omit<Shell, "version">) => emit(`${o.path}index.html`, shell({ ...o, version: asset }));
// The class is set before the first paint, so that content waits for its entrance only where scripts run.
const js = `<script>document.documentElement.classList.add("js")</script>`;
const live = (name: string) =>
  `${js}<meta name="fwaste-engine" content="${engineUrl}"><link rel="stylesheet" href="${asset("/home.css")}"><link rel="modulepreload" href="${scripts[name]}"><script type="module" src="${scripts[name]}" onerror="document.documentElement.classList.remove('js')"></script>`;
const still = (name: string) => {
  return asset(`/media/${name}`);
};
const homeBody = keep(await home(engine, ref, catalogUrl, partial ? undefined : await lane(selected))).replace(/\/media\/([\w-]+\.webp)/g, (_, name) => still(name));
const homeHead = `<meta name="fwaste-painter" content="${scripts.painter}"><meta name="fwaste-atlas" content="${atlasUrl}"><meta name="fwaste-places" content="${placesUrl}"><meta name="fwaste-flown" content="${flownUrl}">${physicsMeta}${views.length ? `<meta name="fwaste-aerial" content="${aerialUrl}">` : ""}${live("home")}<link rel="stylesheet" href="${asset("/stage.css")}">`;
page({ path: "/", share: share("home", HOME_ALT), title: "FrankenWaste · Run your landfill before you fill it", body: homeBody, nav: homeNav, head: homeHead });
// Each chapter has an address of its own, /<id>/, so that a shared link previews the chapter. It is the home page with
// the chapter's title and card in its head. The first script turns the address into /#<id> before anything is drawn,
// and the last line of the body asks for that fragment, so the browser lands where a link to /#<id> would.
const words = (s: string) => s.replace(/[*`]/g, "");
// The quote chapter's address is the calculator's own page.
for (const c of CHAPTERS.filter((c) => c.id !== "quote"))
  page({
    path: c.share,
    canonical: "/",
    share: share(c.id, chapterAlt(c.id)),
    title: words(c.title).replace(/\.$/, ""),
    description: words(c.thesis),
    body: homeBody,
    nav: homeNav,
    head: `<script>history.replaceState(history.state,"","/"+location.search+"#${c.id}")</script>${homeHead}`,
    tail: `<script>location.replace("#${c.id}")</script>`,
  });
page({
  path: "/quote/",
  share: share("quote", chapterAlt("quote")),
  title: "Price a special-waste offer",
  description:
    "Enter the tons, the gate price, how the waste packs and how long the site has left. Get accept, decline or a counter price, worked out in your browser.",
  body: keep(quotePage(engine, ref)),
  head: live("quote"),
});
const plan = share("plan", `The whole FrankenWaste design, open to read: ${Math.round(planWords / 1000)}K words in ${entries.length - 2} linked sections and appendices, drawn as a skyline.`);
for (const entry of entries) {
  const { html, used } = render(entry);
  const cards: Record<string, [string, string]> = {};
  for (const id of used) {
    const d = definitions.get(id)!;
    cards[id] = [d.entry.label, d.text];
  }
  emit(`${entry.url}definitions.json`, JSON.stringify(cards));
  page({
    path: entry.url,
    share: share(`plan/${entry.id}`, sectionAlt(entry), plan),
    title: `${entry.label} · ${entry.title}`,
    description: blurbs[entry.id] ?? (entry.summary || undefined),
    body: reader(entry, html),
    dock: readerDock(entry),
    head: js,
    solid: true,
  });
}
page({ path: "/plan/", share: plan, title: "The plan", description: `Every rule, equation and refusal behind FrankenWaste, in ${entries.length - 2} cross-linked sections and appendices.`, body: library(skyline()), head: js, solid: true });
page({ path: "/search/", share: plan, title: "Search the plan", body: search, head: js, solid: true });
emit("404.html", shell({ path: "/404/", share: share("home", HOME_ALT), title: "Page not found", body: missing, head: js, solid: true, version: asset }));

/* ---------- Files ---------- */
emit("plan.md", bytes);
// What the search palette can jump to without reading the index.
const NUMBERED = /^(\d+(?:\.\d+)+|[A-O]\.\d+(?:\.\d+)*)\.?\s+(.+)$/;
const jumps = entries.flatMap((e) => [
  [e.label, e.title, e.url],
  ...e.sub.flatMap((s) => {
    const m = s.title.match(NUMBERED);
    return m ? [[/^\d/.test(m[1]!) ? `§${m[1]}` : m[1]!, m[2]!, `${e.url}#${s.id}`]] : [];
  }),
]);
emit("jump.json", JSON.stringify({ sections: jumps, ids: Object.fromEntries([...definitions].map(([id, d]) => [id, d.href])) }));
for (const [path, bytes] of assets) emit(path, bytes);
emit(engineUrl, wasm);
for (const [font, pkg, file] of [
  ["inter-latin", "inter", "inter-latin-opsz-normal"],
  ["inter-greek", "inter", "inter-greek-opsz-normal"],
  ["mono-latin", "jetbrains-mono", "jetbrains-mono-latin-wght-normal"],
  ["mono-greek", "jetbrains-mono", "jetbrains-mono-greek-wght-normal"],
] as const) {
  const dir = join(root, "node_modules/@fontsource-variable", pkg);
  emit(`fonts/${font}.woff2`, readFileSync(join(dir, "files", `${file}.woff2`)));
  if (!existsSync(join(out, `fonts/${pkg}-license.txt`))) emit(`fonts/${pkg}-license.txt`, readFileSync(join(dir, "LICENSE")));
}
const urls = ["/", "/quote/", "/plan/", "/search/", ...entries.map((e) => e.url)].map((p) => `<url><loc>${origin}${p}</loc></url>`);
emit("sitemap.xml", `<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">${urls.join("")}</urlset>`);
emit("robots.txt", `User-agent: *\nAllow: /\nSitemap: ${origin}/sitemap.xml\n`);
// Addresses that chapters had before.
emit("_redirects", "/airspace/ /space/ 301\n/records/ /lidar/ 301\n/status/ /agents/ 301\n");
emit(
  "_headers",
  `/*
  X-Content-Type-Options: nosniff
  Referrer-Policy: strict-origin-when-cross-origin
/assets/*
  Cache-Control: public, max-age=31536000, immutable
/fonts/*
  Cache-Control: public, max-age=31536000, immutable
`,
);
console.log(`Built plan ${version}: ${entries.length} entries, ${planWords.toLocaleString("en-US")} words, ${definitions.size} linked identifiers; ${counts.built} of ${counts.verbs} verbs, ${counts.refusals} refusals.`);
if (process.argv.includes("--index")) await Bun.$`bunx pagefind --site ${out} --quiet`;
