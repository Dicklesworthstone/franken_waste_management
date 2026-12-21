/**
 * Drives a running site in Chrome: every figure mounts, the controls change what they should, search works, nothing
 * overflows at any width, and the page still says everything without scripts or WebGL.
 *
 *   bun run smoke                              # a fresh server over out/
 *   bun run smoke https://franken-waste.com    # a deployment
 */
import assert from "node:assert/strict";
import { chromium, type BrowserContextOptions, type Page } from "playwright-core";
import { serve } from "./serve";

const given = process.argv[2];
const server = given ? undefined : serve(0);
const base = given ? new URL(given).origin : `http://127.0.0.1:${server!.port}`;
const gpu = ["--use-gl=angle", "--use-angle=metal", "--enable-gpu", "--ignore-gpu-blocklist"];
const browser = await chromium.launch({ channel: "chrome", args: gpu });
const errors: string[] = [];

async function open(path: string, options: BrowserContextOptions = {}) {
  const context = await browser.newContext({ baseURL: base, viewport: { width: 1440, height: 900 }, ...options });
  const page = await context.newPage();
  page.setDefaultTimeout(10_000);
  page.on("pageerror", (e) => errors.push(`${page.url()}: ${e.message}`));
  page.on("console", (m) => m.type() === "error" && !m.location().url.includes("no-such-page") && errors.push(`${page.url()}: ${m.text()}`));
  page.on("response", (r) => r.status() >= 400 && !r.url().includes("no-such-page") && errors.push(`${r.status()} ${r.url()}`));
  await page.goto(path, { waitUntil: "load" });
  return page;
}
const text = (page: Page, selector: string) => page.locator(selector).first().innerText();
const slide = (page: Page, selector: string, value: number) =>
  page.locator(selector).evaluate((el, v) => {
    (el as HTMLInputElement).value = String(v);
    el.dispatchEvent(new Event("input", { bubbles: true }));
  }, value);
const until = (page: Page, selector: string, pattern: RegExp) =>
  page.waitForFunction(([s, p, f]) => new RegExp(p!, f).test(document.querySelector(s!)?.textContent ?? ""), [selector, pattern.source, pattern.flags] as const);
/** The text of a node once it stops being what it was. */
const changes = async (page: Page, selector: string, act: () => Promise<unknown>) => {
  const was = await page.locator(selector).first().textContent();
  await act();
  await page.waitForFunction(([s, w]) => document.querySelector(s!)?.textContent !== w, [selector, was] as const);
  return (await page.locator(selector).first().textContent()) ?? "";
};
/** Brings a twin into view and waits until its scene is drawn and its engine has answered. */
const stage = async (page: Page, id: string) => {
  await page.evaluate((x) => document.getElementById(x)!.scrollIntoView({ block: "start", behavior: "instant" }), id);
  await page.locator(`#${id}[data-ready][data-live]`).waitFor({ timeout: 20_000 });
};
const show = async (page: Page, id: string) => {
  await page.evaluate((x) => document.getElementById(x)!.scrollIntoView({ block: "center", behavior: "instant" }), id);
  await page.locator(`#${id}[data-ready]`).waitFor();
};

const JOBS: Record<string, () => Promise<void>> = {
  async "the map runs through the years and finds a landfill"() {
    const page = await open("/");
    await stage(page, "atlas");
    await slide(page, "#atlas [data-strip] input", 1980);
    await until(page, "#atlas [data-year]", /^1980$/);
    const early = await text(page, "#atlas [data-room]");
    await slide(page, "#atlas [data-strip] input", 2020);
    await until(page, "#atlas [data-year]", /^2020$/);
    assert(Number(await text(page, "#atlas [data-room]")) > Number(early));
    await slide(page, '#atlas [data-range="growth"] input', 4);
    await until(page, '#atlas [data-range="growth"] output', /\+4% a year/);
    // Whichever landfill is picked here is the one the other twins run.
    await page.locator("#pick-atlas").fill("lanchester");
    await page.locator('#atlas [role="option"]').first().click();
    await until(page, "#atlas .one h2", /Lanchester/);
    await stage(page, "space");
    await page.waitForFunction(() => /Lanchester/.test((document.getElementById("pick-fill") as HTMLInputElement).value));
  },
  async "the storm twin runs a year for every change"() {
    const page = await open("/");
    await stage(page, "storm");
    await until(page, "#storm [data-ms]", /8,760 hours in [\d.]+ ms/);
    await until(page, "#storm [data-word]", /m³ short/);
    const runon = '#storm [data-n="runon"]';
    await changes(page, runon, () => slide(page, '#storm [data-range="divert"] input', 0));
    await changes(page, runon, () => page.locator('#storm [data-by="0,1"]').click());
    // The cell's label is a handle for it.
    const tag = (await page.locator("#storm .pin.offer span").boundingBox())!;
    const [x, y] = [tag.x + tag.width / 2, tag.y + tag.height / 2];
    await changes(page, '#storm [data-n="uphill"]', async () => {
      await page.mouse.move(x, y);
      await page.mouse.down();
      await page.mouse.move(x - 60, y + 14, { steps: 4 });
      await page.mouse.move(x - 130, y + 30, { steps: 4 });
      await page.mouse.up();
    });
    await page.locator('#storm [data-v="6"]').click();
    await page.locator("#storm [data-sweep]").click();
    await until(page, "#storm [data-swept]", /^625 years simulated in [\d.]+ s$/);
    await until(page, "#storm [data-word]", /Holds all year/);
  },
  async "the space and gas twins answer their controls"() {
    const page = await open("/");
    await stage(page, "space");
    await until(page, "#space [data-word]", /^\+/);
    await slide(page, '#space [data-range="density"] input', 1);
    await until(page, '#space [data-n="worth"]', /^\+\$[\d.]+M$/);
    await slide(page, '#space [data-range="density"] input', 0.65);
    await until(page, "#space [data-word]", /^−/);
    await stage(page, "gas");
    // The engine's figure for the filing year is the operator's own.
    assert.equal(await text(page, '#gas [data-n="ours"]'), await text(page, '#gas [data-n="filed"]'));
    await changes(page, "#gas [data-word]", () => slide(page, '#gas [data-range="from"] input', 2026));
  },
  async "the lidar twin measures what's in the box"() {
    const page = await open("/");
    await stage(page, "lidar");
    await page.locator('#lidar [data-box="0,0,1,1"]').click();
    await until(page, "#lidar [data-word]", /^\+1,276,47\d m³$/);
    await changes(page, "#lidar [data-word]", () => page.locator('#lidar [data-box="0.3,0.3,0.6,0.6"]').click());
  },
  async "the offer's console prices it"() {
    const page = await open("/");
    await page.evaluate(() => document.getElementById("fig-hero")!.scrollIntoView({ behavior: "instant" }));
    await page.locator("#fig-hero[data-live]").waitFor({ timeout: 20_000 });
    assert.equal(await text(page, ".console [data-word]"), "It depends");
    await slide(page, ".console .dial input", 70);
    await until(page, ".console [data-word]", /^Accept$/);
    await slide(page, ".console .dial input", 0);
    await until(page, ".console [data-word]", /^Decline$/);
    await page.locator('.console [data-v="long"]').click();
    await slide(page, ".console .dial input", 45);
    await until(page, ".console [data-word]", /^Accept$/);
    await page.locator(".console-pause").click();
    assert.equal(await page.locator(".console-pause").getAttribute("aria-pressed"), "true");
  },
  async "every figure mounts and its controls work"() {
    const page = await open("/");
    const ids = await page.locator("[data-fig]").evaluateAll((all) => all.map((e) => e.id));
    assert.deepEqual(ids.map((id) => id.replace("fig-", "")), ["atlas", "storm", "space", "density", "yard", "gas", "lidar", "hero", "balance", "pricemap", "levers", "tickets", "units", "wall", "evidence", "session"]);
    for (const id of ids) await show(page, id);

    await slide(page, '#fig-density [data-range="cover"] input, #fig-density input[name="cover"]', 0);
    await until(page, "#fig-density [data-takeaway]", /\d+ months?/);
    await slide(page, '#fig-balance input[type="range"]', 20);
    await until(page, "#fig-balance [data-said]", /20 years.*\$6\.1M/);
    await page.locator("#fig-yard svg.yard").focus();
    await page.keyboard.press("End");
    await until(page, "#fig-yard svg.yard", /with 50 years left/);

    const map = page.locator("#fig-pricemap [data-map]");
    await map.click({ position: { x: (await map.boundingBox())!.width - 40, y: 40 } });
    await until(page, "#fig-pricemap [data-word]", /^Accept$/);
    await map.focus();
    const before = await text(page, "#fig-pricemap [data-where]");
    await page.keyboard.press("ArrowLeft");
    await page.waitForFunction((was) => (document.querySelector("#fig-pricemap [data-where]") as HTMLElement).innerText !== was, before);
    assert.match((await page.locator("#fig-pricemap [data-openoffer]").getAttribute("href"))!, /^\/quote\/#./);

    await page.locator('#fig-levers [data-side-pick="fill"]').click();
    assert.equal(await page.locator("#fig-levers .lv:not(.dim)").count(), 4);

    await page.locator("#fig-wall [data-family]").nth(7).click();
    await until(page, '#fig-wall [data-r="code"]', /FWASTE-REF-6\d\d/);
    await page.keyboard.press("Tab");
    await page.locator('#fig-wall [aria-pressed="true"][tabindex="0"]').focus();
    await page.keyboard.press("End");
    await until(page, '#fig-wall [data-r="code"]', /FWASTE-REF-9\d\d/);

    assert.equal(await page.locator("#commands .does code").count(), Number(/\d+/.exec(await text(page, "#commands .kicker"))![0]));

    await page.locator('#fig-tickets [data-v^="2027-04-02"]').click();
    await until(page, '#fig-tickets [data-read="gap"]', /0\.00 tons/);
    await page.locator("#fig-tickets [data-load]").first().click();
    await until(page, "#fig-tickets [data-ticket]", /Entered twice/);

    await page.locator('#fig-units input[name="from"]').fill("10 st");
    await page.locator('#fig-units input[name="to"]').fill("lb");
    await page.locator("#fig-units form button").click();
    await until(page, "#fig-units [data-output]", /Exact.*20,?000/s);

    await slide(page, "#fig-evidence input", 14500);
    await until(page, "#fig-evidence [data-ruling]", /Caught/);
    for (const step of ["manifest", "journal"]) {
      await page.locator(`#fig-evidence [data-toggle="${step}"]`).click();
      await page.waitForTimeout(150);
      await until(page, "#fig-evidence [data-ruling]", /Caught/);
    }
    await page.locator('#fig-evidence [data-toggle="receipts"]').click();
    await until(page, "#fig-evidence [data-ruling]", /Not caught/);

    const unnamed = await page.evaluate(
      () => [...document.querySelectorAll<HTMLInputElement>("main input, main button")].filter((e) => !e.getAttribute("aria-label") && !e.labels?.length && !e.textContent?.trim()).length,
    );
    assert.equal(unnamed, 0, "Unnamed controls");
  },
  async "the calculator answers, refuses and names a bad field"() {
    const page = await open("/quote/");
    await page.locator("#fig-quote[data-ready]").waitFor();
    await page.locator('#fig-quote [data-preset="3"]').click();
    await until(page, "#fig-quote [data-word]", /^Decline$/);
    await page.locator("#fig-quote [data-approved]").click();
    await until(page, "#fig-quote [data-refused]", /FWASTE-REF-808/);
    await page.locator("#fig-quote [data-approved]").click();
    await page.locator('#fig-quote input[name="tons"]').fill("lots");
    await until(page, "#fig-quote #err-tons", /plain number/);
  },
  async "an offer survives in the address"() {
    const page = await open("/quote/");
    await page.locator("#fig-quote[data-ready]").waitFor();
    await page.locator('input[name="price"]').fill("62");
    await until(page, "[data-word]", /^Accept$/);
    await page.waitForURL(/p=62/);
    const next = await open(new URL(page.url()).pathname + new URL(page.url()).hash);
    await until(next, "[data-word]", /^Accept$/);
    assert.equal(await next.locator('input[name="price"]').inputValue(), "62");
  },
  async "a chapter's address opens the page at the chapter"() {
    for (const id of ["storm", "gas", "agents"]) {
      const page = await open(`/${id}/`);
      await page.waitForFunction((x) => location.pathname === "/" && location.hash === `#${x}` && Math.abs(document.getElementById(x)!.getBoundingClientRect().top) < 400, id);
      const html = await (await fetch(`${base}/${id}/`)).text();
      assert.match(html, new RegExp(`og:image" content="[^"]+/media/share/${id}\\.jpg`));
      assert.match(html, /rel="canonical" href="https:\/\/franken-waste\.com\/"/);
    }
    if (!given || given.includes("franken-waste.com"))
      for (const [old, now] of [["airspace", "space"], ["records", "lidar"], ["status", "agents"]]) {
        const r = await fetch(`${base}/${old}/`, { redirect: "manual" });
        assert([301, 302, 308].includes(r.status), `/${old}/ answers ${r.status}`);
        assert.match(r.headers.get("location")!, new RegExp(`/${now}/$`));
      }
    const page = await open("/", { permissions: ["clipboard-read", "clipboard-write"] });
    await page.locator("#money [data-share]").click();
    await until(page, "#money [data-share]", /copied/);
    assert.match(await page.evaluate(() => navigator.clipboard.readText()), /\/money\/$/);
  },
  async "search and the palette find the plan"() {
    const page = await open("/");
    await page.keyboard.press("/");
    await page.locator("dialog.palette[open]").waitFor();
    await page.keyboard.type("leachate");
    await page.locator('dialog.palette [role="option"]').first().waitFor();
    await page.keyboard.press("Escape");
    await page.locator("dialog.palette").waitFor({ state: "hidden" });
    await page.goto("/search/?q=airspace");
    await page.locator("main a[href^='/plan/']").first().waitFor();
  },
  async "nothing overflows at any width"() {
    await Promise.all(
      [320, 390, 768, 1000, 1180, 1920].map(async (width) => {
        const page = await open("/", { viewport: { width, height: 860 }, reducedMotion: "reduce" });
        for (const path of ["/", "/quote/", "/plan/", "/plan/25/", "/search/", "/no-such-page/"]) {
          await page.goto(path, { waitUntil: "load" });
          const over = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
          assert(over <= 0, `${path} runs ${over}px over at ${width}px`);
        }
      }),
    );
  },
  async "it reads without scripts"() {
    const page = await open("/", { javaScriptEnabled: false });
    assert.equal(await text(page, ".console [data-word]"), "It depends");
    for (const id of ["atlas", "storm", "space", "gas", "lidar"]) assert(await page.locator(`#${id} .scene img`).isVisible(), id);
    // What the build wrote is the engine's answer already.
    assert.match(await text(page, "#storm [data-word]"), /m³ short/);
    assert.match(await text(page, "#space [data-word]"), /^\+/);
    const hidden = await page.locator("main h2, main h3, main .kicker, main .fig").evaluateAll((all) => all.filter((e) => getComputedStyle(e).opacity !== "1").length);
    assert.equal(hidden, 0, "Something waits for a script to show it");
  },
  async "the server answers as it should"() {
    const get = (path: string) => fetch(base + path, { redirect: "manual" });
    assert.equal((await get("/no-such-page/")).status, 404);
    for (const path of ["/robots.txt", "/sitemap.xml", "/plan.md", "/icon.svg", "/media/icon-180.png"]) assert.equal((await get(path)).status, 200, path);
    const html = await (await get("/")).text();
    for (const [, url] of html.matchAll(/(?:og|twitter):image" content="([^"]+)"/g)) {
      const card = await get(new URL(url!).pathname);
      assert.equal(card.headers.get("content-type"), "image/jpeg");
      assert((await card.arrayBuffer()).byteLength > 20_000);
    }
    const engine = html.match(/name="fwaste-engine" content="([^"]+)"/)![1]!;
    assert.match((await get(engine)).headers.get("content-type") ?? "", /application\/wasm/);
    if (!given?.includes("franken-waste.com")) return;
    for (const other of ["https://www.franken-waste.com", "http://www.franken-waste.com", "http://franken-waste.com"]) {
      const r = await fetch(`${other}/quote/`, { redirect: "manual" });
      assert([301, 308].includes(r.status), `${other} answers ${r.status}`);
      assert.equal(r.headers.get("location"), "https://franken-waste.com/quote/");
    }
  },
  "it works without WebGL": () => still("no WebGL", ["--disable-gpu", "--disable-3d-apis"]),
  // Software WebGL, in a browser that doesn't own up to it when asked: only the renderer's name gives it away.
  "it keeps the still picture when WebGL is drawn in software": () =>
    still("software WebGL", ["--disable-gpu", "--enable-unsafe-swiftshader"], () => {
      const get = HTMLCanvasElement.prototype.getContext as (this: HTMLCanvasElement, kind: string, o?: object) => unknown;
      HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement, kind: string, o?: object) {
        return get.call(this, kind, { ...o, failIfMajorPerformanceCaveat: false });
      } as typeof HTMLCanvasElement.prototype.getContext;
    }),
};

/** A browser that can't draw the scenes well: the pictures stay, the engine answers, and nothing waits on the 3D. */
async function still(what: string, args: string[], before?: () => void) {
  const plain = await chromium.launch({ channel: "chrome", args });
  try {
    const page = await plain.newPage({ viewport: { width: 1440, height: 900 } });
    page.on("pageerror", (e) => errors.push(`${what}: ${e.message}`));
    if (before) await page.addInitScript(before);
    await page.goto(base);
    for (const id of ["atlas", "storm", "space", "gas", "lidar"]) {
      await page.evaluate((x) => document.getElementById(x)!.scrollIntoView({ behavior: "instant" }), id);
      await page.locator(`#${id}[data-ready][data-flat]`).waitFor({ timeout: 20_000 });
      assert.equal(await page.locator(`#${id}[data-live]`).count(), 0, `the ${id} scene started`);
      assert.equal(await page.locator(`#${id} .scene img`).evaluate((e) => getComputedStyle(e).opacity), "1");
    }
    await changes(page, '#storm [data-n="runon"]', () => slide(page, '#storm [data-range="divert"] input', 0));
    await slide(page, "#atlas [data-strip] input", 2050);
    await until(page, "#atlas [data-year]", /^2050$/);
    await page.evaluate(() => document.getElementById("fig-hero")!.scrollIntoView({ behavior: "instant" }));
    await page.locator("#fig-hero[data-ready]").waitFor({ timeout: 20_000 });
    await slide(page, ".console .dial input", 70);
    await until(page, ".console [data-word]", /^Accept$/);
    assert.equal(await page.locator("#fig-hero[data-live]").count(), 0, "the offer's scene started");
    assert.equal(await page.locator(".site3d img").evaluate((e) => getComputedStyle(e).opacity), "1");
  } finally {
    await plain.close();
  }
}

let failed = 0;
try {
  // Each job has its own pages, so they run side by side, four at a time.
  const queue = Object.entries(JOBS);
  await Promise.all(
    Array.from({ length: 4 }, async () => {
      for (let job = queue.shift(); job; job = queue.shift()) {
        const [name, run] = job;
        try {
          await run();
          console.log("ok  ", name);
        } catch (e) {
          failed++;
          console.log("FAIL", name, "\n     ", String((e as Error).message).slice(0, 600));
        }
      }
    }),
  );
  for (const e of new Set(errors)) console.log("error", e);
} finally {
  await browser.close();
  server?.stop(true);
}
if (failed || errors.length) process.exit(1);
console.log(`Everything works at ${base}`);
