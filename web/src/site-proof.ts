/** Check what the two pages actually load. An optional deployment comparison never executes remote code. */
import { lstatSync, readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { aerial, aerialFiles, atlas, fleet, flown, place } from "./data";
import { Engine } from "./engine";
import { inspectEngines, sha256, type LandfillRecord } from "./engines";
import { escape } from "./html";
import { origin } from "./layout";
import { E124, profile } from "./model";
import { EXAMPLE_CUT, quoteCommand } from "./workbench";
import { aerialInputs, assetHash, browserScripts, checkAerial, federal, fontAssets, output, siteAssets, siteTools } from "./release";

const web = resolve(import.meta.dir, "..");
const engines = join(web, "engine");
const keys = ["decision", "machine", "script", "atlas", "survey"] as const;
type Key = (typeof keys)[number];
type Digests = Record<Key, string>;
const byKey = <T>(get: (key: Key) => T) => Object.fromEntries(keys.map((key) => [key, get(key)])) as Record<Key, T>;

/** Accept only the builder's own asset names, including when reading untrusted HTML. */
export async function references(home: string, quote: string) {
  const meta = async (html: string) => {
    const tags = new Map<string, string>();
    let duplicate = false;
    const page = new HTMLRewriter().on("meta[name]", { element(el) {
      const name = el.getAttribute("name")!;
      if (!name.startsWith("fwaste-")) return;
      if (tags.has(name)) duplicate = true;
      tags.set(name, el.getAttribute("content") ?? "");
    } }).transform(new Response(html));
    await page.text();
    if (duplicate) throw Error("Duplicate site metadata. Rebuild the affected page.");
    return (name: string) => tags.get("fwaste-" + name) ?? "";
  };
  const root = await meta(home);
  const offer = await meta(quote);
  const decision = root("engine");
  if (decision !== offer("engine")) throw Error("The home and quote pages load different decision engines.");
  const [script = "", machine = "", packer = "", ...extra] = root("physics").split(" ");
  const atlas = root("atlas"), survey = root("flown"), places = root("places"), views = root("aerial");
  if (extra.length || !/^\/assets\/engine-[a-f0-9]{10}\.wasm$/.test(decision) ||
    !/^\/assets\/landfill-[a-f0-9]{10}\.js$/.test(script) || !/^\/assets\/landfill-[a-f0-9]{10}\.wasm$/.test(machine) ||
    !/^\/assets\/packer-[a-z0-9]+\.js$/.test(packer) || !/^\/assets\/atlas-[a-f0-9]{10}\.json$/.test(atlas) ||
    !/^\/assets\/lidar-[a-f0-9]{10}\.json$/.test(survey) || !/^\/assets\/twin-[a-f0-9]{10}\/$/.test(places) ||
    (views && !/^\/assets\/aerial-[a-f0-9]{10}\/$/.test(views)))
    throw Error("Incomplete or invalid site assets. Build the full site with both engines.");
  return { decision, machine, script, packer, atlas, survey, places, views };
}

function candidate(): Digests {
  return {
    decision: sha256(readFileSync(join(engines, "engine.wasm"))),
    machine: sha256(readFileSync(join(engines, "landfill.wasm"))),
    script: sha256(readFileSync(join(engines, "landfill.js"))),
    atlas: sha256(JSON.stringify(atlas())),
    survey: sha256(JSON.stringify(flown)),
  };
}

const differences = (expected: Digests, actual: Digests) => keys.filter((key) => expected[key] !== actual[key]);

/** Check the bytes even for URLs that still resolve. Only the two data collections
 * may have separate inventories, checked below against the public extract. */
export function checkAssets(out: string, expected: ReadonlyMap<string, Uint8Array>, collections: string[] = []) {
  const dirs = new Set<string>();
  const rows = [...expected.entries()].sort(([a], [b]) => a < b ? -1 : a > b ? 1 : 0).map(([name, source]) => {
    const parts = name.split("/").slice(1);
    let path = "";
    for (const [i, part] of parts.entries()) {
      path += "/" + part;
      if (dirs.has(path)) continue;
      const entry = lstatSync(join(out, path), { throwIfNoEntry: false });
      if (i + 1 === parts.length ? !entry?.isFile() : !entry?.isDirectory())
        throw Error(`Missing regular site asset ${name}. Rebuild into a new OUT_DIR.`);
      if (entry?.isDirectory()) dirs.add(path);
    }
    const hash = sha256(readFileSync(join(out, name)));
    if (hash !== sha256(source)) throw Error(`Site asset ${name} differs from its source. Rebuild into a new OUT_DIR.`);
    return [name, hash];
  });
  for (const dir of dirs) {
    for (const child of readdirSync(join(out, dir))) {
      const path = dir + "/" + child;
      if (expected.has(path) || dirs.has(path) || collections.includes(path + "/")) continue;
      if (dir === "/assets") throw Error("Unlisted browser asset. Rebuild into a new OUT_DIR.");
      throw Error("Unlisted media or font file. Rebuild into a new OUT_DIR.");
    }
  }
  return { count: rows.length, sha256: sha256(JSON.stringify(rows)) };
}

/** A correct bundle elsewhere in assets/ cannot cover a page that loads a different script. */
export async function checkScriptLinks(home: string, quote: string, scripts: Record<string, string>, site: string, catalog: string) {
  for (const [name, html] of [["home", home], ["quote", quote]] as const) {
    const entry = scripts[name];
    const modules: string[] = [];
    const preload: string[] = [];
    const painter: string[] = [];
    const warm: string[] = [];
    const book: string[] = [];
    const page = new HTMLRewriter()
      .on("script[src]", { element(el) { modules.push(el.getAttribute("type") === "module" ? el.getAttribute("src")! : ""); } })
      .on('link[rel="modulepreload"]', { element(el) { preload.push(el.getAttribute("href") ?? ""); } })
      .on('meta[name="fwaste-painter"]', { element(el) { painter.push(el.getAttribute("content") ?? ""); } })
      .on('meta[name="fwaste-warm"]', { element(el) { warm.push(el.getAttribute("content") ?? ""); } })
      .on("[data-wall]", { element(el) { book.push(el.getAttribute("data-wall")!); } })
      .transform(new Response(html));
    await page.text();
    if (!entry || modules.length !== 2 || modules[0] !== entry || modules[1] !== site ||
        preload.length !== 1 || preload[0] !== entry || warm.length !== 1 || warm[0] !== scripts.warm ||
        (name === "home" && (painter.length !== 1 || painter[0] !== scripts.painter || book.length !== 1 || book[0] !== catalog)))
      throw Error(`The ${name} page loads different assets. Rebuild from the same source checkout.`);
  }
}

export function checkIndex(out: string, version: string) {
  try {
    const entry = join(out, "pagefind/pagefind-entry.json");
    if (lstatSync(entry).isFile() && JSON.parse(readFileSync(entry, "utf8"))?.version === version) return;
  } catch {
    // Never echo malformed file contents.
  }
  throw Error("Missing or mismatched Pagefind index. Rebuild into a new OUT_DIR.");
}

/** The server-rendered answer must be correct even before a browser loads the scripts. */
export async function checkRendered(home: string, quote: string, engine: Engine) {
  async function text(html: string, selector: string) {
    let hits = 0;
    let value = "";
    const result = new HTMLRewriter().on(selector, {
      element() { hits++; },
      text(chunk) { value += chunk.text; },
    }).transform(new Response(html));
    await result.text();
    if (hits !== 1) throw Error("The page must show one unambiguous answer for the example.");
    return value.trim();
  }
  const ruling = "#fig-evidence [data-ruling]";
  await text(home, ruling);
  if (await text(home, ruling + " b") !== "Verified" ||
    await text(home, ruling + " .exit") !== "exit 0" ||
    await text(home, ruling + " strong") !== "Nothing to report.")
    throw Error("The initial four-ticket example did not verify. Rebuild with a compatible journal and engine.");
  const decision = await text(quote, "#fig-quote [data-word]");
  const advice = await text(quote, "#fig-quote [data-advice]");
  if (decision !== "It depends" || !advice.startsWith("Counter at $61.78 a ton or more."))
    throw Error("The displayed E124 quote disagrees with the pricing example. Check the card and the WASI engine.");
  const command = await text(quote, "#fig-quote [data-command]");
  const receipt = await text(quote, "#fig-quote [data-json]");
  // HTMLRewriter returns the escaped source text. Even a no-break space
  // inside an action changes the answer a reader copies back to the CLI.
  const expected = engine.quote(profile(E124), new Date(EXAMPLE_CUT));
  if (expected.as_of !== EXAMPLE_CUT || command !== quoteCommand(EXAMPLE_CUT) ||
    receipt !== escape(JSON.stringify(expected, null, 2)))
    throw Error("Rebuild the E124 answer and command with the selected engine at the example's UTC cut.");
}

/** Only fixed, known filenames appear in failures. Unknown entries may be private. */
function collection(dir: string, names: string[], source: (name: string) => string | Uint8Array) {
  if (!lstatSync(dir, { throwIfNoEntry: false })?.isDirectory())
    throw Error("Missing regular site data directory. Rebuild into a new OUT_DIR.");
  const entries = readdirSync(dir, { withFileTypes: true });
  const expected = new Set(names);
  if (entries.length !== expected.size || entries.some((entry) => !entry.isFile() || !expected.has(entry.name)))
    throw Error("The generated data directory contains missing or unlisted files. Rebuild into a new OUT_DIR.");
  const rows = names.sort().map((name) => {
    const digest = sha256(readFileSync(join(dir, name)));
    if (digest !== sha256(source(name))) throw Error("A generated site file differs from its source. Rebuild into a new OUT_DIR.");
    return [name, digest];
  });
  return { count: rows.length, sha256: sha256(JSON.stringify(rows)) };
}

/** The pair's digests can still match even when no commit describes the external sources. */
export function machineSource(source: Partial<Record<keyof LandfillRecord["source"], unknown>> | null | undefined) {
  const machineUncommitted = typeof source?.uncommitted === "boolean" ? source.uncommitted : null;
  const revision = source?.revision;
  const machineRevision = machineUncommitted === false && typeof revision === "string" &&
    /^(?:[a-f0-9]{40}|[a-f0-9]{64})$/.test(revision) && !/^0+$/.test(revision) ? revision : null;
  return { machineRevision, machineUncommitted };
}

export async function checkSite(out: string) {
  const { found: errors, decision, machine } = inspectEngines(resolve(web, ".."), engines, { release: true });
  if (errors.length) throw Error(errors.map(({ what, next }) => `${what}. Next: ${next}.`).join("\n"));
  if (!machine) throw Error("Missing machine selection. Restore the selected pair and retry.");
  if (!decision?.record.build) throw Error("Missing decision build. Rebuild it with `bun run wasm`.");
  const { record } = decision;
  const build = decision.record.build;
  const { selection } = machine;
  const { CHAPTERS } = await import("./home");
  const { entries } = await import("./plan");
  const { record: packages } = siteTools(web);
  const files = siteAssets(web, CHAPTERS.map((c) => c.id), entries.map((e) => e.id));
  for (const [name, bytes] of fontAssets(web)) files.set(name, bytes);
  const assets = checkAssets(out, files);
  checkIndex(out, packages.versions.pagefind!);
  const home = readFileSync(join(out, "index.html"), "utf8");
  const quote = readFileSync(join(out, "quote/index.html"), "utf8");
  const refs = await references(home, quote);
  const { scripts, files: bundle } = await browserScripts(web, machine.flight);
  if (refs.packer !== scripts.packer) throw Error("The page loads a different machine worker. Rebuild from the same source checkout.");
  const { areas, EXITS, refusals } = await import("./facts");
  const catalog = Buffer.from(JSON.stringify({ areas: areas.map((a) => a.name), exits: EXITS, rows: refusals }));
  const book = `/assets/refusals-${assetHash(catalog)}.json`;
  await checkScriptLinks(home, quote, scripts, `/site.js?v=${assetHash(files.get("/site.js")!)}`, book);
  bundle.set(book, catalog);
  const inputs: Record<Key, Uint8Array> = {
    decision: decision.bytes, script: machine.script, machine: machine.wasm,
    atlas: Buffer.from(JSON.stringify(atlas())), survey: Buffer.from(JSON.stringify(flown)),
  };
  for (const key of keys) {
    if (!refs[key].includes(`-${assetHash(inputs[key])}.`)) throw Error(`Incorrect ${key} address. Rebuild into a new OUT_DIR.`);
    bundle.set(refs[key], inputs[key]);
  }
  const browser = checkAssets(out, bundle, [refs.places, refs.views]);
  const built = byKey((key) => sha256(inputs[key]));
  const views = aerialInputs(aerial, aerialFiles());
  checkAerial(views.record, process.env.FWASTE_AERIAL_SHA256);
  if (refs.views !== views.url) throw Error("The page and the build inputs disagree on aerial coverage.");
  const images = refs.views ? collection(join(out, refs.views), views.files, views.bytes) : null;
  const sites = new Map(fleet.sites.map((s) => [s.id + ".json", s]));
  const plain = new Map(fleet.plain.map((s) => [s.id + ".json", s]));
  const places = collection(join(out, refs.places), [...sites.keys(), ...plain.keys()], (name) => JSON.stringify(sites.has(name) ? place(sites.get(name)!) : place(plain.get(name)!)));
  await checkRendered(home, quote, new Engine(new WebAssembly.Module(decision.bytes)));
  return { built, federal, packages, assets, browser, places, images, decisionRevision: record.revision, inputs: build.inputs,
    toolchain: record.toolchain, target: build.target, profile: build.profile, optimizer: build.optimizer,
    pages: { home: sha256(home), quote: sha256(quote) }, worker: sha256(bundle.get(refs.packer)!),
    ...machineSource(selection.source), machineTools: selection.tools, machineBuild: selection.build, machineSourceReceipt: selection.sourceReceipt,
    flightTable: selection.flightTable, machinePin: selection.pin };
}

async function deployed(path: string) {
  const response = await fetch(origin + path, { redirect: "error", credentials: "omit", signal: AbortSignal.timeout(30_000) });
  if (!response.ok) throw Error(`Public site returned HTTP ${response.status}. Retry the read-only comparison later.`);
  return response;
}

export async function compareDeployment() {
  const refs = await references(await (await deployed("/")).text(), await (await deployed("/quote/")).text());
  const local = candidate();
  const served = {} as Digests;
  for (const key of keys) served[key] = sha256(await (await deployed(refs[key])).bytes());
  return { local, served, changed: differences(local, served) };
}

if (import.meta.main) {
  const args = process.argv.slice(2);
  if (!args.length) console.log(JSON.stringify(await checkSite(output)));
  else if (args.length === 1 && args[0] === "--aerial")
    console.log(JSON.stringify({ images: aerialInputs(aerial, aerialFiles()).record }));
  else if (args.length === 1 && args[0] === "--published") {
    const comparison = await compareDeployment();
    console.log(JSON.stringify(comparison));
    if (comparison.changed.length) process.exitCode = 8;
  } else {
    console.error("usage: bun src/site-proof.ts [--published|--aerial]");
    process.exitCode = 2;
  }
}
