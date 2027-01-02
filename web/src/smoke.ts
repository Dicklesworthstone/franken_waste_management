/**
 * Drives a running site in Chrome: every figure mounts, the controls change what they should, search works, nothing
 * overflows at any width, and the page still says everything without scripts or WebGL. One job runs in WebKit as well,
 * which keeps the page still where Chrome does not.
 *
 *   bun run smoke                              # a fresh server over out/
 *   bun run smoke https://franken-waste.com    # a deployment
 *   bun run smoke http://127.0.0.1:8847 labels # only the jobs with this in their name
 *   LANES=2 bun run smoke                      # two jobs at a time instead of four
 */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { AsyncLocalStorage } from "node:async_hooks";
import { chromium, webkit, type Browser, type BrowserContext, type BrowserContextOptions, type ConsoleMessage, type Page } from "playwright-core";
import { serve } from "./serve";

const [given, only = ""] = process.argv.slice(2);
const server = given ? undefined : serve(0);
const base = given ? new URL(given).origin : `http://127.0.0.1:${server!.port}`;
const gpu = ["--use-gl=angle", "--use-angle=metal", "--enable-gpu", "--ignore-gpu-blocklist"];
const browser = await chromium.launch({ channel: "chrome", args: gpu });
/** WebKit, for the job that differs there. It starts with that job. */
let other: Browser | undefined;
const errors: string[] = [];
/** What each job has opened. A page left open goes on drawing, and slows the others down. */
const opened = new AsyncLocalStorage<BrowserContext[]>();

async function open(path: string, options: BrowserContextOptions = {}, using: Browser = browser) {
  const context = await using.newContext({
    baseURL: base,
    viewport: { width: 1440, height: 900 },
    ...options,
    ...(!given && { serviceWorkers: "block" }),
  });
  opened.getStore()!.push(context);
  if (!given) {
    await context.route("**/*", (route) => {
      const url = new URL(route.request().url());
      if (url.origin === base || url.protocol === "data:") return route.continue();
      errors.push("A local page attempted to fetch a resource outside the preview.");
      return route.abort();
    });
  }
  const page = await context.newPage();
  page.setDefaultTimeout(10_000);
  page.on("pageerror", (e) => errors.push(`${page.url()}: ${e.message}`));
  // three.js doesn't read back shader logs on the site (src/figures/stage.ts), so a shader that fails to build shows
  // as WebGL's warning that its program is not valid.
  const broken = (m: ConsoleMessage) => m.type() === "error" || /^WebGL: INVALID/.test(m.text());
  page.on("console", (m) => broken(m) && !m.location().url.includes("no-such-page") && errors.push(`${page.url()}: ${m.text()}`));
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

/** Where a twin's picker is on screen, and the height of each of the page's blocks above the twin. */
const place = (page: Page, id: string) =>
  page.evaluate((x) => {
    const at = document.getElementById(x)!;
    const above = [...document.querySelectorAll("main > *")].filter((b) => !b.contains(at) && b.compareDocumentPosition(at) & Node.DOCUMENT_POSITION_FOLLOWING);
    return { top: at.querySelector("[data-picker]")!.getBoundingClientRect().top, above: above.map((b) => b.getBoundingClientRect().height) };
  }, id);

/** What covers something else in a scene, or leaves the screen, in any frame of two seconds, or of 20 frames on a busy machine. */
const collisions = (page: Page, id: string) =>
  page.evaluate(async (scene) => {
    const root = document.getElementById(scene)!;
    const found = new Set<string>();
    const shown = (e: Element) => e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true });
    let frames = 0;
    for (const from = performance.now(); performance.now() - from < (frames < 20 ? 15_000 : 2000); frames++) {
      // A task queued in a frame runs once that frame is painted, so this measures what was on the screen.
      await new Promise((go) => requestAnimationFrame(() => setTimeout(go, 0)));
      const loose = [...root.querySelectorAll(".pin > span, .scene > .hint, .scene > button")].filter(shown);
      const all = [...loose, ...[...root.querySelectorAll(".stage-panel, .stage-out, .stage-strip")].filter(shown)];
      const rects = all.map((e) => e.getBoundingClientRect());
      loose.forEach((e, i) => {
        const a = rects[i]!;
        const name = e.textContent!.trim().slice(0, 30);
        if (a.left < -1 || a.right > innerWidth + 1) found.add(`${name} is off the screen`);
        for (let j = i + 1; j < all.length; j++) {
          const b = rects[j]!;
          if (Math.min(a.right, b.right) - Math.max(a.left, b.left) > 1 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 1) found.add(`${name} covers ${all[j]!.className || all[j]!.textContent!.trim().slice(0, 30)}`);
        }
      });
    }
    return { frames, found: [...found] };
  }, id);

/** What shows a twin's place in its timeline. */
const CLOCKS: Record<string, string> = { atlas: "[data-year]", storm: "[data-date]", pack: "[data-speed]", space: "[data-year]", gas: "[data-year]", lidar: "[data-morph]" };
/** The twins on the page. A preview built without the machine lacks one, and "every figure mounts" then fails for it. */
const front = await (await fetch(`${base}/`)).text();
const TWINS = Object.keys(CLOCKS).filter((id) => front.includes(` id="${id}"`));
/** Presses a twin's button until it has been seen to run, stop and run again. */
async function plays(page: Page, id: string, mayAutoplay: boolean) {
  const clock = ([selector, was]: readonly [string, string?]) => {
    const el = document.querySelector(selector)!;
    const now = el instanceof HTMLInputElement ? el.value : el instanceof HTMLCanvasElement ? el.toDataURL() : el.textContent!;
    return now === was ? "" : now;
  };
  const where = `#${id} ${CLOCKS[id]}`;
  // The drums can turn for many frames at the same displayed tenth of a mile per hour.
  // Check the wheel track itself as well as the gauge, both running and stopped.
  const track = "#pack [data-section] canvas";
  const clocks = id === "pack" ? [where, track] : [where];
  const button = page.locator(`#${id} [data-play]`);
  const read = (s: string) => page.evaluate(clock, [s] as const);
  const still = async (why: string) => {
    const before = await Promise.all(clocks.map(read));
    await page.waitForTimeout(250);
    const after = await Promise.all(clocks.map(read));
    assert.equal(after[0], before[0], `${id} ${why}`);
    if (id === "pack") assert.ok(after[1] === before[1], `pack wheel track ${why}`);
  };
  const advances = async (s: string) => {
    // Require three changes. Keep the ten-second limit per change on the track. The rounded
    // speed can spend the same total budget unevenly while the drums are turning.
    let was = await read(s);
    const end = performance.now() + 30_000;
    for (let i = 0; i < 3; i++) {
      const timeout = id === "pack" && s === where ? Math.max(1, end - performance.now()) : 10_000;
      const next = await page.waitForFunction(clock, [s, was] as const, { timeout }).catch(async () => {
        const at = s === track ? "a fixed wheel track" : was;
        assert.fail(`${id} stopped at ${at} with its button on ${await button.getAttribute("aria-label")}`);
      });
      was = await next.jsonValue();
      await next.dispose();
    }
  };
  const moves = () => Promise.all(clocks.map(advances));
  const label = async () => (await button.getAttribute("aria-label"))!.split(" ")[0];
  if (mayAutoplay) {
    // A slow scene can stop autoplay during the three clock readings. Start it by hand.
    // If it rested between reading Pause and clicking, that click already pressed Play.
    if ((await label()) === "Pause") await button.click();
    if ((await label()) === "Play") await button.click();
  } else {
    assert.equal(await label(), "Play", `${id} starts by itself`);
    await still("moves by itself");
    await button.click();
  }
  assert.equal(await label(), "Pause", id);
  await moves();
  await button.click();
  assert.equal(await label(), "Play", id);
  await page.waitForTimeout(80);
  await still("runs on after a pause");
  await button.click();
  assert.equal(await label(), "Pause", id);
  await moves();
}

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
  async "every twin plays, pauses and plays again"() {
    await Promise.all(
      (["no-preference", "reduce"] as const).map(async (reducedMotion) => {
        const page = await open("/", { reducedMotion });
        for (const id of TWINS) {
          await stage(page, id);
          await plays(page, id, reducedMotion === "no-preference");
        }
      }),
    );
  },
  async "a landfill picked in any twin is the one in all of them"() {
    const page = await open("/");
    for (const id of ["atlas", "space", "gas"]) await stage(page, id);
    await page.locator("#pick-gas").fill("salem");
    await page.locator('#gas [role="option"]', { hasText: "Hanes Mill Road" }).click();
    await until(page, "#atlas .one h2", /Hanes Mill Road/);
    for (const other of ["fill", "gas"]) await page.waitForFunction((x) => /Hanes Mill/.test((document.getElementById(`pick-${x}`) as HTMLInputElement | null)?.value ?? ""), other);
    // The arrow keys and Enter pick one too.
    await page.locator("#pick-gas").fill("lanchester");
    await page.locator('#gas [role="option"]').first().waitFor();
    await page.keyboard.press("ArrowDown");
    assert.equal(await page.locator('#gas [role="option"][aria-selected="true"]').getAttribute("id"), await page.locator("#pick-gas").getAttribute("aria-activedescendant"));
    await page.keyboard.press("Enter");
    await until(page, "#atlas .one h2", /Lanchester/);
  },
  async "a landfill picked in one twin leaves that twin where it was, in Chrome and in WebKit"() {
    // Every twin takes the pick, and each one's text is as long as the landfill's names and sources make it, so the
    // twins above the one in use change height. Chrome keeps the one in use still by itself; WebKit moved it by all of
    // it, 18.5 px on a wide screen and 21 to 55 px on a phone, until client/anchor.ts. Picking Union Parish grows
    // Storm's source line on a wide screen, and changes the twins above on a phone.
    other ??= await webkit.launch();
    const cases = [
      [browser, 1440, "lidar"],
      [browser, 390, "lidar"],
      [other, 1440, "lidar"],
      [other, 390, "lidar"],
      [other, 390, "storm"],
    ] as const;
    for (const [using, width, id] of cases) {
      if (!TWINS.includes(id)) continue;
      const where = `${using === browser ? "Chrome" : "WebKit"} at ${width} px, picked in ${id}`;
      const page = await open("/", { viewport: { width, height: width < 700 ? 844 : 900 } }, using);
      // A reader comes down to it past the twins above, each drawing the landfill it opens on.
      for (const t of TWINS.slice(0, TWINS.indexOf(id) + 1)) await stage(page, t);
      const input = page.locator(`#${id} [data-picker] input`);
      await input.evaluate((el) => el.scrollIntoView({ block: "center", behavior: "instant" }));
      await input.fill("Union Parish");
      const option = page.locator(`#${id} [role="option"][data-id="1004298"]`);
      // Brought into view first, so that the click itself scrolls nothing.
      await option.hover();
      await page.waitForTimeout(300);
      const name = (await option.locator("b").textContent())!;
      const before = await place(page, id);
      await option.click();
      await until(page, "#atlas .one h2", new RegExp(name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")));
      await page.waitForTimeout(3000);
      const after = await place(page, id);
      const changed = after.above.reduce((sum, h, i) => sum + Math.abs(h - before.above[i]!), 0);
      assert.ok(changed >= 10, `${where}: nothing above it changed height (${changed.toFixed(1)} px), so this shows nothing`);
      assert.ok(Math.abs(after.top - before.top) <= 2, `${where}: it moved ${(after.top - before.top).toFixed(1)} px on screen`);
      await page.context().close();
    }
  },
  async "a twin opens on the first landfill when the one picked lacks what it needs"() {
    const page = await open("/");
    await stage(page, "space");
    await page.locator("#pick-fill").fill("coffin butte");
    await page.locator('#space [role="option"]', { hasText: "Coffin Butte" }).click();
    await page.waitForFunction(() => (document.getElementById("pick-fill") as HTMLInputElement).value === "Coffin Butte Landfill");
    // It files no gas, and nobody has scrolled to the gas yet.
    await stage(page, "gas");
    const made = page.locator("#gas .pin > span", { hasText: "tonnes of methane a year" });
    await made.waitFor({ state: "visible" });
    assert.match((await made.textContent())!, /[1-9]/);
    assert.match(await page.locator("#pick-gas").inputValue(), /Chautauqua/);
  },
  async "a landfill that doesn't load says so, and the next one still works"() {
    const page = await open("/");
    await stage(page, "atlas");
    await stage(page, "space");
    const before = errors.length;
    await page.route("**/*.json", (route) => route.abort());
    await page.locator("#pick-fill").fill("salem");
    await page.locator('#space [role="option"]').first().click();
    await page.waitForFunction(() => /didn’t load/.test((document.getElementById("pick-fill") as HTMLInputElement).placeholder));
    // The browser reports the dropped request itself, and nothing else may.
    assert.deepEqual(errors.splice(before).filter((e) => !/ERR_FAILED/.test(e)), []);
    await page.unroute("**/*.json");
    await page.locator("#pick-fill").fill("lanchester");
    await page.locator('#space [role="option"]').first().click();
    await until(page, "#atlas .one h2", /Lanchester/);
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
  async "the first loads open up close, and the year at the bottom thins as others go on it"() {
    const page = await open("/");
    await stage(page, "space");
    const lens = page.locator("#space .lens");
    const first = page.locator("#space .pin > span", { hasText: "when buried" });
    /** The first year's thickness when it was buried and at the moment on the slider, in metres. */
    const thick = async (years: number) => {
      await slide(page, "#space [data-strip] input", years);
      await page.waitForTimeout(400);
      return [...(await first.locator("i").textContent())!.matchAll(/([\d.]+) m/g)].map((x) => Number(x[1])) as [number, number];
    };
    await slide(page, "#space [data-strip] input", 2);
    await lens.click();
    await until(page, "#space .lens", /^Back to the whole landfill$/);
    await first.waitFor({ state: "visible" });
    await page.locator("#space .pin > span", { hasText: "HDPE liner" }).waitFor({ state: "visible" });
    const [young, old] = [await thick(2), await thick(30)];
    assert.equal(young[0], old[0], "what it was when it was buried doesn't change");
    assert.ok(old[1] < young[1] && young[1] <= young[0], `${young} m after 2 years, ${old} m after 30`);
    // It thins by the settling the slider allows, and no more.
    const most = Number(await page.locator('#space [data-range="strain"] input').inputValue());
    assert.ok(100 * (1 - old[1] / old[0]) < most + 3, `${old} m with ${most}% of settling`);
    await lens.click();
    await page.locator("#space .pin > span", { hasText: "permitted height" }).waitFor({ state: "visible" });
    assert.equal(await lens.textContent(), "Closer: the first loads");
    // The first loads at Marquette went in beyond the drain, so the label names the first year that lies over it.
    await page.locator("#pick-fill").fill("marquette");
    await changes(page, "#space [data-word]", () => page.locator('#space [role="option"]').first().click());
    await page.waitForTimeout(1500);
    await lens.click();
    await until(page, "#space .lens", /^Back to the whole landfill$/);
    const [was, now] = await thick(14);
    assert.ok(was > 1 && now < was && now > 0.8 * was, `${was} m when buried, ${now} m now`);
  },
  async "the flare and the blower open up close, and twice the gas makes twice the heat"() {
    const page = await open("/");
    await stage(page, "gas");
    const lens = page.locator("#gas .lens");
    const flame = page.locator("#gas .pin > span", { hasText: "1,600 °F" });
    const heat = async () => Number(/([\d.]+) MW/.exec((await flame.textContent())!)![1]);
    /** The flare's heat once it has stopped changing. */
    const settled = async () => {
      // Require the actual flow to settle as well as three identical readings.
      // On a slow machine the rounded number can repeat while the flame is still changing.
      const started = performance.now();
      for (let was = -1, alike = 0; ; await page.waitForTimeout(1500)) {
        assert.ok(performance.now() - started < 180_000, "the gas flow did not settle");
        if (!(await flame.evaluate((e) => e.parentElement?.getAttribute("aria-busy") === "false"))) {
          was = -1;
          alike = 0;
          continue;
        }
        const now = await heat();
        alike = now === was ? alike + 1 : 0;
        if (alike === 2) return now;
        was = now;
      }
    };
    // Held in a filed year, before any upgrade.
    await slide(page, "#gas [data-strip] input", 25);
    await lens.click();
    assert.equal(await lens.textContent(), "Next: the blower");
    await flame.waitFor({ state: "visible" });
    await slide(page, '#gas [data-range="collect"] input', 30);
    await page.waitForTimeout(500);
    const low = await settled();
    await slide(page, '#gas [data-range="collect"] input', 60);
    await page.waitForTimeout(500);
    const high = await settled();
    assert.ok(Math.abs(high / low - 2) < 0.05, `${low} MW from 30% of the gas, ${high} MW from 60%`);
    await lens.click();
    await page.locator("#gas .pin > span", { hasText: "3,550 rpm" }).waitFor({ state: "visible" });
    await lens.click();
    assert.equal(await lens.textContent(), "Closer: the flare and blower");
    await page.locator("#gas .pin > span", { hasText: "tonnes of methane a year" }).waitFor({ state: "visible" });
  },
  async "the lidar twin measures what's in the box"() {
    const page = await open("/");
    await stage(page, "lidar");
    await page.locator('#lidar [data-box="0,0,1,1"]').click();
    await until(page, "#lidar [data-word]", /^\+1,276,47\d m³$/);
    await changes(page, "#lidar [data-word]", () => page.locator('#lidar [data-box="0.3,0.3,0.6,0.6"]').click());
    // Going back to the box it opened with gives the answer it opened with.
    const first = /data-fig="flown"[\s\S]*?data-word>([^<]+)</.exec(await (await fetch(base)).text())![1]!;
    await page.locator("#lidar [data-box]", { hasText: "The landfill" }).click();
    // The build sets a no-break space before a unit.
    assert.equal(await text(page, "#lidar [data-word]"), first.replace(/\s/g, " "));
  },
  async "the trailer at the working face empties while you watch"() {
    const page = await open("/");
    await page.evaluate(() => document.getElementById("fig-hero")!.scrollIntoView({ behavior: "instant" }));
    await page.locator("#fig-hero[data-live]").waitFor({ timeout: 20_000 });
    const lens = page.locator("#fig-hero .lens");
    await lens.click();
    assert.equal(await lens.textContent(), "Back to the whole landfill");
    const load = page.locator("#fig-hero .pin > span", { hasText: "tons aboard" });
    const aboard = async () => Number(/(\d+) tons/.exec((await load.textContent())!)![1]);
    const [full, from] = [await aboard(), Date.now()];
    assert.ok(full > 5 && full < 27, `${full} tons in a 48 ft trailer`);
    // It walks out in about six minutes, so a ton goes over the edge every quarter of a minute or so.
    while ((await aboard()) > full - 2) {
      assert.ok(Date.now() - from < 70_000, `still ${await aboard()} of ${full} tons aboard after 70 seconds`);
      await page.waitForTimeout(1000);
    }
    await lens.click();
    assert.equal(await lens.textContent(), "Closer: the working face");
    await page.locator("#fig-hero .pin > span", { hasText: "Permitted outline" }).waitFor({ state: "visible" });
  },
  async "a slow scene keeps playing when the reader presses Play"() {
    const page = await open("/", { reducedMotion: "no-preference" });
    await stage(page, "space");
    const slow = await page.context().newCDPSession(page);
    const button = page.locator("#space [data-play]");
    const strip = "#space [data-strip] input";
    await slow.send("Emulation.setCPUThrottlingRate", { rate: 6 });
    try {
      await slide(page, strip, 2);
      assert.equal(await button.getAttribute("aria-label"), "Play the years");
      await button.click();
      // Give the scene both 40-frame speed checks. The timeline starts well short of its last year.
      const result = await page.locator(strip).evaluate(async (el) => {
        const slider = el as HTMLInputElement;
        const from = performance.now();
        let frames = 0;
        while (frames < 100 && performance.now() - from < 45_000) {
          await new Promise((go) => requestAnimationFrame(() => setTimeout(go, 0)));
          frames++;
        }
        return { frames, at: slider.valueAsNumber, end: Number(slider.max) };
      });
      assert.equal(result.frames, 100);
      assert.ok(result.at > 2 && result.at < result.end, JSON.stringify(result));
      assert.equal(await button.getAttribute("aria-label"), "Pause the years");
      await button.click();
      assert.equal(await button.getAttribute("aria-label"), "Play the years");
    } finally {
      await slow.send("Emulation.setCPUThrottlingRate", { rate: 1 });
    }
  },
  async "a scene that rests on a slow machine moves again up close"() {
    const page = await open("/");
    const slow = await page.context().newCDPSession(page);
    await page.evaluate(() => document.getElementById("fig-hero")!.scrollIntoView({ behavior: "instant" }));
    await page.locator("#fig-hero[data-live]").waitFor({ timeout: 20_000 });
    const pause = page.locator(".console-pause");
    await slow.send("Emulation.setCPUThrottlingRate", { rate: 20 });
    await page.waitForFunction(() => document.querySelector(".console-pause")!.getAttribute("aria-label") === "Play the animation", undefined, { timeout: 40_000 });
    await slow.send("Emulation.setCPUThrottlingRate", { rate: 1 });
    const lens = page.locator("#fig-hero .lens");
    await lens.click();
    assert.equal(await pause.getAttribute("aria-label"), "Pause the animation");
    // A pause by hand holds, up close and after.
    await pause.click();
    assert.equal(await pause.getAttribute("aria-label"), "Play the animation");
    await lens.click();
    await lens.click();
    assert.equal(await pause.getAttribute("aria-label"), "Play the animation");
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
    // A scene the machine can't keep up with has paused by itself, so each click is held to where the button stood.
    const pause = page.locator(".console-pause");
    for (let i = 0; i < 2; i++) {
      const was = await pause.getAttribute("aria-pressed");
      await pause.click();
      assert.equal(await pause.getAttribute("aria-pressed"), was === "true" ? "false" : "true");
    }
  },
  async "every figure mounts and its controls work"() {
    const page = await open("/");
    const ids = await page.locator("[data-fig]").evaluateAll((all) => all.map((e) => e.id));
    assert.deepEqual(ids.map((id) => id.replace("fig-", "")), ["atlas", "storm", "pack", "space", "density", "yard", "gas", "lidar", "hero", "balance", "pricemap", "levers", "paid-stop", "transfer", "tickets", "units", "wall", "evidence", "session"]);
    for (const id of ids) await show(page, id);

    const lead = '#fig-density [data-range="lead"] input';
    const margin = "#fig-density .cell-bars li:nth-child(2) strong";
    await until(page, margin, /6\.3 h spare/);
    await page.locator(lead).press("ArrowRight");
    await until(page, margin, /1\.0 h short/);
    await slide(page, lead, 10);
    await until(page, "#fig-density [data-timing]", /All three estimates fall short/);
    await slide(page, lead, 8);
    await until(page, "#fig-density [data-timing]", /All three estimates leave time/);
    await slide(page, lead, 9);
    await until(page, "#fig-density [data-timing]", /readings disagree/);
    await slide(page, '#fig-density [data-range="cover"] input, #fig-density input[name="cover"]', 0);
    await until(page, "#fig-density [data-takeaway]", /\d+ months?/);
    await until(page, "#fig-density [data-timing]", /All three estimates leave time/);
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

    const paid = "#fig-paid-stop [data-stop-result]";
    const conditions = "#fig-paid-stop [data-stop-detail]";
    const stopInput = (name: string) => `#fig-paid-stop [data-range="${name}"] input`;
    await until(page, paid, /Gain \$19\.83/);
    await page.locator(stopInput("mandatory")).focus();
    await page.keyboard.press("ArrowRight");
    await until(page, paid, /loses \$62\.67/);
    await until(page, conditions, /50 extra paid minutes.*2 unloads/s);
    await slide(page, stopInput("gate_closes"), 579);
    await until(page, conditions, /FWASTE-REF-815/);
    await until(page, "#fig-paid-stop [data-stop-timeline]", /unload finishes after closing at 09:40/);
    assert.doesNotMatch(await text(page, paid), /\$/);
    assert.doesNotMatch(await text(page, conditions), /extra paid minutes/);
    await page.locator("#fig-paid-stop .stop-all summary").click();
    assert.equal(await page.locator("#fig-paid-stop [data-stop-all] li").count(), 5);
    assert.equal(await page.locator("#fig-paid-stop [data-stop-all] li:first-child strong").innerText(), "Chosen");
    await page.locator("#fig-paid-stop [data-stop-reset]").click();
    await until(page, paid, /Gain \$19\.83/);
    await until(page, conditions, /1 unload · 18\.000 yd³/);
    await page.locator("#fig-paid-stop .stop-all summary").click();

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
  async "the transfer comparison keeps the same trucks and clears both prices on refusal"() {
    for (const width of [390, 1440]) {
      const page = await open("/", { viewport: { width, height: 860 }, reducedMotion: "reduce" });
      await show(page, "fig-transfer");
      const result = "#fig-transfer [data-trip-result]";
      const prices = "#fig-transfer [data-trip-prices]";
      const field = (name: string) => `#fig-transfer [data-range="${name}"] input`;
      const saved = async () => {
        const [download] = await Promise.all([page.waitForEvent("download"), page.locator("[data-trip-save]").click()]);
        assert.equal(download.suggestedFilename(), "transfer.json");
        let json = "";
        for await (const block of await download.createReadStream()) json += block;
        return JSON.parse(json);
      };
      await until(page, result, /disagree/);
      await until(page, prices, /Transfer by \$1\.71.*Direct by \$1\.02/s);
      const first = await saved();
      assert.equal(first.answer.result.scenario.day.ranking_changes, true);
      assert.equal(first.answer.result.cash_saving_usd, null);
      assert.deepEqual(first.input.queue.arrival_minutes, Array(20).fill("59"));
      const instructions = page.locator("#fig-transfer .trip-replay");
      await instructions.locator("summary").press("Enter");
      assert.equal(await instructions.locator("code").innerText(),
        "python3 -I -B tools/decision_checks/check.py transfer --report transfer.json");
      assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
      await instructions.locator("summary").press("Enter");
      await page.locator('#fig-transfer [data-v="5"]').press("Enter");
      await until(page, result, /Direct costs less/);
      await until(page, prices, /12\.50 min in line.*14\.25 min in line/s);
      await page.locator(field("spread")).press("End");
      await until(page, result, /Transfer costs less/);
      assert.equal(await page.locator("#fig-transfer .truck-bins li").count(), 12);
      await slide(page, field("trailer"), 200);
      await until(page, prices, /Direct by \$0\.71/);
      await page.locator("#fig-transfer .stop-settings summary").click();
      await page.locator(field("intake")).press("ArrowLeft");
      await until(page, prices, /FWASTE-REF-845/);
      assert.doesNotMatch(await text(page, prices), /\$/);
      assert.equal(await page.locator("#fig-transfer .truck-bins").count(), 0);
      const blocked = await saved();
      assert.equal(blocked.input.intake_left, "9");
      assert.equal(blocked.answer.result, null);
      assert.equal(blocked.answer.exit, 7);
      await page.locator("[data-trip-reset]").click();
      await until(page, result, /disagree/);
      assert.deepEqual(await saved(), first);
      assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    }
  },
  async "the calculator opens the offer selected on the home page"() {
    const page = await open("/#quote");
    await page.locator("#fig-hero[data-ready]").waitFor();
    await page.locator('.console [data-v="long"]').click();
    await slide(page, '.console [data-range="auf"] input', 0.65);
    await slide(page, ".console .dial input", 47);
    await until(page, ".console [data-word]", /^Accept$/);
    const href = await page.locator("#fig-hero [data-open]").getAttribute("href");
    assert.ok(href?.startsWith("/quote/#"));
    assert.equal(await page.locator("#fig-hero [data-share]").getAttribute("href"), href);
    await page.locator("#fig-hero [data-open]").click();
    await page.locator("#fig-quote[data-ready]").waitFor();
    await until(page, "#fig-quote [data-word]", /^Accept$/);
    for (const [key, value] of Object.entries({ price: "47.00", aufLo: "0.65", aufHi: "0.65", lifeLo: "20", lifeHi: "40" }))
      assert.equal(await page.locator(`#fig-quote input[name="${key}"]`).inputValue(), value, key);
  },
  async "the calculator compares actual years and clears stale timing answers"() {
    const page = await open("/quote/", { viewport: { width: 360, height: 820 } });
    await page.locator("#fig-quote[data-ready]").waitFor();
    const input = (name: string) => page.locator(`#fig-quote .bench-in input[name="${name}"]`);
    const timing = page.locator("[data-timing]");
    const flow = timing.locator("[data-flow]");
    const verdict = page.locator("#fig-quote [data-word]");
    const cases = timing.locator(".timing-case");
    const command = timing.locator("[data-timing-command]");
    const verify = timing.locator("[data-timing-check]");
    const output = timing.locator("[data-timing-output]");
    const save = timing.locator("[data-save-timing]");
    const empty = async () => {
      assert.equal(await cases.count(), 0);
      assert.equal(await output.isVisible(), false);
      assert.equal(await command.textContent(), "");
      assert.equal(await verify.textContent(), "");
      assert.equal(await save.isVisible(), false);
    };
    const download = async (selector: string, name: string) => {
      const [file] = await Promise.all([page.waitForEvent("download"), page.locator(selector).click()]);
      assert.equal(file.suggestedFilename(), name);
      let data = "";
      for await (const bytes of await file.createReadStream()) data += bytes;
      return data;
    };
    await empty();
    await input("lifeLo").fill("10");
    await input("lifeHi").fill("10");
    await input("rate").fill("10.58");
    await until(page, "#fig-quote [data-word]", /^Accept$/);
    await flow.fill("1,000,000");
    await flow.press("Enter");
    await until(page, "[data-timing-output]", /−\$163\.95/);
    assert.match((await cases.textContent())!, /\$309,442\.36/);
    assert.equal(await verdict.textContent(), "Accept");
    assert.equal(await cases.locator("[data-sign=gain]").count(), 1, "one-date gain at 10.58%");
    assert.equal(await cases.locator("[data-sign=loss]").count(), 1, "annual loss at 10.58%");
    await cases.locator("summary").press("Enter");
    assert.equal(await cases.locator("tbody tr").count(), 10);
    assert.equal(await cases.locator("tbody tr").nth(8).locator("td").nth(3).textContent(), "250,000");
    await cases.locator(".timing-scroll").focus();
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    const offer = await download("#fig-quote [data-do=profile]", "my-offer.json");
    const timingJSON = JSON.parse(await download("[data-save-timing]", "my-timing.json"));
    const quote = JSON.parse((await page.locator("#fig-quote [data-json]").textContent())!);
    assert.equal(timingJSON.result.profile_sha256, `sha256:${createHash("sha256").update(offer).digest("hex")}`);
    assert.equal(timingJSON.as_of, quote.as_of);
    assert.equal(await command.textContent(), `fwaste quote special --profile my-offer.json --annual-cy 1000000 --as-of ${quote.as_of} --json`);
    assert.ok((await verify.textContent())!.endsWith(`--annual-cy 1000000 --as-of ${quote.as_of}`));
    assert.match((await verify.textContent())!, /my-timing\.json/);
    assert.equal(timingJSON.result.action, null);
    assert.ok(!page.url().includes("1000000"));
    await flow.fill("10,0");
    await empty();
    await flow.press("Enter");
    await until(page, "#timing-note", /positive volume/);
    await flow.fill("100000");
    await flow.press("Enter");
    await until(page, "#timing-note", /FWASTE-REF-302/);
    assert.equal(await output.isVisible(), false);
    assert.equal(await verify.textContent(), "");
    assert.equal(JSON.parse(await download("[data-save-timing]", "my-timing.json")).exit, 6);
    await timing.locator("[data-try-flow]").click();
    await until(page, "#timing-note", /changes the sign/);
    await input("price").fill("46");
    await empty();
    await timing.locator("button[type=submit]").click();
    assert.equal(await cases.locator("[data-sign=gain]").count(), 2);
    await page.locator("#fig-quote [data-approved]").click();
    await until(page, "#fig-quote [data-refused]", /FWASTE-REF-808/);
    await empty();
    assert.ok(!await flow.isVisible());
    await page.locator("#fig-quote [data-approved]").click();
    // The quote is recalculated on the next animation frame. A hidden
    // input cannot receive Enter, even if it is already in the DOM.
    await flow.waitFor({ state: "visible" });
    await flow.press("Enter");
    assert.equal(await cases.count(), 1, "one complete schedule after restoring approval");
    await input("lifeHi").fill("old");
    await empty();
    await page.locator('#fig-quote [data-preset="1"]').click();
    await timing.locator("[data-try-flow]").click();
    assert.equal(await cases.count(), 4);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  },
  async "the calculator answers, refuses and names a bad field"() {
    const page = await open("/quote/");
    await page.locator("#fig-quote[data-ready]").waitFor();
    const download = async (approved: boolean) => {
      const answer = JSON.parse((await page.locator("#fig-quote [data-json]").textContent())!);
      assert.equal(answer.exit, approved ? 0 : 3);
      const stamp = answer.as_of;
      assert.equal(await page.locator("#fig-quote [data-command]").textContent(), `fwaste quote special --profile my-offer.json --as-of ${stamp} --json`);
      const [file] = await Promise.all([page.waitForEvent("download"), page.locator("#fig-quote [data-do=profile]").click()]);
      assert.equal(file.suggestedFilename(), "my-offer.json");
      let body = "";
      for await (const bytes of await file.createReadStream()) body += bytes;
      const offer = JSON.parse(body);
      assert.equal(!!offer.determination, approved);
      assert.equal(Number(offer.price_per_st), Number(await page.locator('#fig-quote input[name="price"]').inputValue()));
      const [response] = await Promise.all([page.waitForEvent("download"), page.locator("#fig-quote [data-do=answer]").click()]);
      assert.equal(response.suggestedFilename(), "my-quote.json");
      let wire = "";
      for await (const bytes of await response.createReadStream()) wire += bytes;
      assert.deepEqual(JSON.parse(wire), answer);
      assert.equal(await page.locator("#fig-quote [data-review]").evaluate((node) => node.hasAttribute("hidden")), !approved);
      if (approved) assert.equal(Number(answer.result.inputs.price_per_st), Number(offer.price_per_st));
      else assert.equal(answer.refusals[0].code, "FWASTE-REF-808");
      return stamp;
    };
    await page.locator('#fig-quote [data-preset="3"]').click();
    await until(page, "#fig-quote [data-word]", /^Decline$/);
    const first = await download(true);
    // Cross a clock second so that a stale command cannot match the new answer.
    await page.waitForFunction((cut) => Date.now() >= Date.parse(cut) + 1000, first);
    await page.locator("#fig-quote [data-approved]").click();
    await until(page, "#fig-quote [data-refused]", /FWASTE-REF-808/);
    assert.notEqual(await download(false), first);
    await page.locator("#fig-quote [data-approved]").click();
    await page.locator('#fig-quote input[name="tons"]').fill("lots");
    await until(page, "#fig-quote #err-tons", /plain number/);
    for (const part of ["[data-answers]", "[data-refused]", "[data-response]", "[data-chart-table]", ".bench-tools"])
      assert.equal(await page.locator(`#fig-quote ${part}`).isVisible(), false, part);
    assert.equal(await page.locator("#fig-quote [data-json]").textContent(), "");
    assert.equal(await page.locator("#fig-quote [data-command]").textContent(), "");
    assert.ok(!page.url().includes("lots"));
    await page.reload();
    await until(page, "#fig-quote #err-tons", /needed/);
    await page.locator('#fig-quote input[name="tons"]').fill("97000");
    await until(page, "#fig-quote [data-word]", /^Decline$/);
    await download(true);
    assert.equal(JSON.parse((await page.locator("#fig-quote [data-json]").textContent())!).result.inputs.tons_per_year, "97000");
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
  async "a shared quote keeps both strict cents on the live dial"() {
    const page = await open("/quote/#t=100000&p=85.00&r=0");
    await page.locator("#fig-quote[data-ready]").waitFor();
    const dial = "#fig-quote .dial";
    await until(page, "#fig-quote [data-word]", /^Break-even$/);
    assert.equal(await text(page, dial + " .no i"), "to $84.99");
    assert.equal(await text(page, dial + " .yes i"), "from $85.01");
    assert.match(await text(page, "#fig-quote [data-advice]"), /\$85\.01/);
    assert.equal(await text(page, "#fig-quote [data-advice] strong"), "$85.01 a ton");
    const facts = page.locator("#fig-quote [data-facts]");
    assert.deepEqual(await facts.locator("dt").allTextContents(), ["Space it takes", "What the job earns", "What the space earns"]);
    assert.equal(await facts.locator("dd").first().textContent(), "1,250,000 yd³");
    assert.equal(await facts.locator(".note").first().textContent(), "for 500,000 short tons");
    for (const [price, verdict] of [[84.99, /^Decline$/], [85.01, /^Accept$/], [85, /^Break-even$/]] as const) {
      await slide(page, dial + " input", price);
      await until(page, "#fig-quote [data-word]", verdict);
      assert.equal(await page.locator('#fig-quote input[name="price"]').inputValue(), price.toFixed(2));
    }
    await page.locator('#fig-quote input[name="aufHi"]').fill("0.80");
    await slide(page, dial + " input", 70);
    await until(page, "#fig-quote [data-advice]", /placed density/);
    assert.equal(await facts.locator("dd").first().textContent(), "625,000–1,250,000 yd³");
    assert.equal(await text(page, dial + " .no i"), "to $44.99");
    assert.equal(await text(page, dial + " .yes i"), "from $85.01");
    const plot = page.locator("#fig-quote .plot svg.curve");
    await plot.hover();
    await until(page, "#fig-quote .tipbox", /Full in .*years?/);
    await page.locator("#fig-quote details:has([data-table]) > summary").click();
    await page.locator("#fig-quote [data-table] tr:first-child").waitFor({ state: "visible" });
    assert.equal(await text(page, "#fig-quote [data-table] tr:first-child th"), "0");
    assert.equal(await text(page, "#fig-quote [data-table] tr:first-child td:last-child"), "$12,500,000");
    await page.locator("#fig-quote [data-approved]").click();
    await until(page, "#fig-quote [data-refused]", /FWASTE-REF-808.*exit 3/);
    await page.locator("#fig-quote [data-approved]").click();
    await until(page, "#fig-quote [data-advice]", /placed density/);
  },
  async "a chapter's address opens the page at the chapter"() {
    for (const id of ["storm", "gas", "agents"]) {
      const page = await open(`/${id}/`);
      await page
        .waitForFunction((x) => location.pathname === "/" && location.hash === `#${x}` && Math.abs(document.getElementById(x)!.getBoundingClientRect().top) < 400, id)
        .catch(async () => {
          const top = await page.evaluate((x) => document.getElementById(x)?.getBoundingClientRect().top, id);
          assert.fail(`/${id}/ opened at ${page.url()} with the chapter at ${top}px`);
        });
      await page.context().close();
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
    const share = page.locator("#money [data-share]");
    const said = await share.innerText();
    for (const press of [1, 2]) {
      // The label lasts 2.2 seconds. Observe it in the page before clicking, in case the runner
      // resumes after it has changed back. The second press must produce its own confirmation.
      const message = await share.evaluateHandle((link) => {
        const seen = { copied: false };
        const observer = new MutationObserver(() => {
          if (!link.textContent?.includes("Link copied")) return;
          observer.disconnect();
          requestAnimationFrame(() => {
            seen.copied = link.textContent?.includes("Link copied") === true;
          });
        });
        observer.observe(link, { childList: true, characterData: true, subtree: true });
        return seen;
      });
      await share.click();
      await page.waitForFunction((seen) => seen.copied, message).catch(() => assert.fail(`Share press ${press} never showed Link copied`));
      assert.match(await page.evaluate(() => navigator.clipboard.readText()), /\/money\/$/);
      await message.dispose();
    }
    await page
      .waitForFunction((was) => (document.querySelector("#money [data-share]") as HTMLElement).innerText === was, said)
      .catch(() => assert.fail(`Share did not return to “${said}” after two presses`));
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
    await until(page, "#status", /^\d+ of \d+ matching sections$/);
  },
  async "the twins' panels stay put as their scenes go live and dress"() {
    // A line a twin added under its panels (the trees' credit) once lifted them 17 px at 1440 wide and 43 px at 1100, a
    // layout shift of 0.10 to 0.16 as the browser scores it. Scrolled through the twins at a reader's pace, waiting at
    // each until its photograph is dressed, what moves inside them has to stay under a fifth of that.
    const photographed = front.includes('name="fwaste-aerial"');
    await Promise.all(
      [[1100, 800], [1440, 900]].map(async ([width, height]) => {
        const page = await open("/", { viewport: { width: width!, height: height! } });
        await page.evaluate(() => {
          interface Shift extends PerformanceEntry {
            value: number;
            hadRecentInput: boolean;
            sources: { node: Node | null }[];
          }
          const moved: [string, number][] = [];
          (globalThis as unknown as { moved: typeof moved }).moved = moved;
          new PerformanceObserver((list) => {
            for (const e of list.getEntries() as Shift[]) {
              if (e.hadRecentInput) continue;
              const ids = new Set(e.sources.map((s) => (s.node instanceof Element ? s.node : s.node?.parentElement)?.closest("section.stage")?.id ?? ""));
              ids.delete("");
              if (ids.size) moved.push([[...ids].join(" and "), e.value]);
            }
          }).observe({ type: "layout-shift", buffered: true });
        });
        // In the page, not in their chapters (offsetTop counts from those).
        const stages = await page.evaluate(() =>
          [...document.querySelectorAll<HTMLElement>("section.stage")].map((s) => {
            const r = s.getBoundingClientRect();
            return [s.id, r.top + scrollY, r.bottom + scrollY] as const;
          }),
        );
        const dressed = new Set<string>();
        for (let y = 0; y < stages.at(-1)![2]; y += Math.round(height! / 2)) {
          await page.evaluate((top) => scrollTo({ top, behavior: "instant" }), y);
          await page.waitForTimeout(400);
          for (const [id, top, bottom] of stages) {
            if (!photographed || dressed.has(id) || !["storm", "lidar"].includes(id) || y < top || y >= bottom) continue;
            await page.waitForFunction((x) => !!document.getElementById(x)!.dataset.dressed, id, { timeout: 40_000 }).catch(() => assert.fail(`${id} never took its photograph at ${width}px`));
            await page.waitForTimeout(1000);
            dressed.add(id);
          }
        }
        await page.waitForTimeout(1000);
        const moved = await page.evaluate(() => (globalThis as unknown as { moved: [string, number][] }).moved);
        const score = moved.reduce((sum, [, v]) => sum + v, 0);
        assert(score < 0.02, `the twins moved by ${score.toFixed(3)} at ${width}px: ${moved.map(([id, v]) => `${id} ${v.toFixed(3)}`).join(", ")}`);
      }),
    );
  },
  async "a twin opened at its chapter stays put as it first runs"() {
    // Each twin writes its engine's time beside its source line when it first runs. That once took the line onto
    // another row or back at 1024 wide for the machine, the fill and the gas, and at 1366 for Lidar, and where the stage
    // is as tall as the screen (900 high here) the panels above jumped 25 px as the reader watched (a layout shift of
    // 0.07 to 0.08). Opened at each twin, so that it runs in view, it has to stay put until its time is in.
    await Promise.all(
      [[1024, 900], [1366, 900]].map(async ([width, height]) => {
        for (const id of ["storm", "pack", "space", "gas", "lidar"]) {
          const page = await open(`/#${id}`, { viewport: { width: width!, height: height! } });
          await page.evaluate((x) => {
            const moved: number[] = [];
            (globalThis as unknown as { moved: number[] }).moved = moved;
            new PerformanceObserver((list) => {
              for (const e of list.getEntries() as (PerformanceEntry & { value: number; hadRecentInput: boolean; sources: { node: Node | null }[] })[])
                if (!e.hadRecentInput && e.sources.some((s) => (s.node instanceof Element ? s.node : s.node?.parentElement)?.closest(`#${x}`))) moved.push(e.value);
            }).observe({ type: "layout-shift", buffered: true });
          }, id);
          // The machine's time comes from its worker, seconds after the scene is up.
          await page.waitForFunction((x) => / in /.test(document.querySelector(`#${x} [data-ms]`)!.textContent ?? ""), id, { timeout: 120_000 });
          await page.waitForTimeout(1000);
          const score = (await page.evaluate(() => (globalThis as unknown as { moved: number[] }).moved)).reduce((a, v) => a + v, 0);
          assert(score < 0.02, `${id} moved by ${score.toFixed(3)} as it first ran at ${width}px`);
          await page.close();
        }
      }),
    );
  },
  async "a chapter's own page opens at its chapter and keeps its place, and a twin's hint stays where it is seen"() {
    // A chapter's own address (/money/, as shared) opens the home page at that chapter, and the figures near it start
    // as it opens. The price map just above Money, the weighbridge and the value of a yard were built at one shape and
    // drawn at another, 21 to 200 px taller or shorter: Money's page moved down the screen as it opened (a layout shift
    // of 0.06 to 0.20), and above the screen a browser that doesn't hold the scroll on what is in view shows any such
    // change as a jump. So where each chapter is on the page, not only on the screen, has to stay as it was at the
    // first frame. A twin's hint, placed on a wide screen in the room its panels leave once a script has measured it,
    // moved 9 px on Gas's page and 35 px on Lidar's as that script ran: from the first frame it can be seen in, it has
    // to stay where it is in its stage.
    // Each page is closed with its context once read: one left open goes on drawing and slows the rest.
    const home = await open("/");
    const shared = await home.evaluate(() => [...document.querySelectorAll<HTMLAnchorElement>("a[data-share]")].map((a) => new URL(a.href).pathname));
    await home.context().close();
    // The quote's is the calculator's own page; the others open the home page at their chapter.
    const chapters: string[] = [];
    for (const path of new Set(shared)) {
      const id = path.replaceAll("/", "");
      if ((await fetch(new URL(path, base)).then((r) => r.text())).includes(`location.replace("#${id}")`)) chapters.push(id);
    }
    assert(chapters.length >= 10, `only ${chapters.length} chapters have a page that opens at them`);
    await Promise.all(
      [[390, 844], [1100, 800]].map(async ([width, height]) => {
        for (const id of chapters) {
          const page = await open("about:blank", { viewport: { width: width!, height: height! } });
          await page.addInitScript((x) => {
            const g = globalThis as unknown as { first: number; seen: number[] };
            g.seen = [];
            addEventListener("DOMContentLoaded", () =>
              requestAnimationFrame(() => {
                g.first = document.getElementById(x)!.getBoundingClientRect().top + scrollY;
              }),
            );
            // From the page's first frame, which can come before the rest of it has arrived.
            const look = () => {
              const hint = document.querySelector<HTMLElement>(`#${x} [data-scene] > .hint`);
              if (hint && Number(getComputedStyle(hint).opacity) > 0) g.seen.push(hint.getBoundingClientRect().top - hint.closest("section")!.getBoundingClientRect().top);
              if (performance.now() < 8000) requestAnimationFrame(look);
            };
            requestAnimationFrame(look);
          }, id);
          await page.goto(`/${id}/`, { waitUntil: "load" });
          await page.waitForTimeout(3000);
          const [first, now, seen] = await page.evaluate((x) => {
            const g = globalThis as unknown as { first: number; seen: number[] };
            return [g.first, document.getElementById(x)!.getBoundingClientRect().top + scrollY, g.seen] as const;
          }, id);
          assert(Math.abs(now - first) <= 1, `/${id}/ moved its chapter ${Math.round(now - first)} px down the page as it opened at ${width}px`);
          if (seen.length) assert(Math.max(...seen) - Math.min(...seen) <= 1, `/${id}/'s hint moved ${Math.round(Math.max(...seen) - Math.min(...seen))} px after it could be seen at ${width}px`);
          await page.context().close();
        }
      }),
    );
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
    for (const id of TWINS) assert(await page.locator(`#${id} .scene img`).isVisible(), id);
    // The diesel gauge shares the desktop row with the wheel track. Check its
    // initial reading has room for a second digit before the engine starts.
    const reserved = await page.locator("#pack [data-fuel]").evaluate((gauge) => {
      const label = document.createRange();
      label.selectNodeContents(gauge);
      const oneDigit = label.getBoundingClientRect().width;
      label.setEnd(gauge.firstChild!, 1);
      return gauge.getBoundingClientRect().width >= oneDigit + label.getBoundingClientRect().width;
    });
    assert.ok(reserved, "the diesel gauge would resize the wheel track at 10 gal/h");
    // Changing the readouts during a drag must not move the day slider under the pointer.
    const positions = await page.locator("#storm .stage-strip").evaluate((strip) => {
      const day = strip.querySelector("input")!;
      const labels = ["[data-date]", "[data-rain]", "[data-tank]"].map((s) => strip.querySelector(s)!);
      return [["Jan 1", "0.0 mm", "0 m³"], ["May 30", "120.0 mm", "2,000 m³"]].map((values) => {
        labels.forEach((label, i) => { label.textContent = values[i]!; });
        const { left, width } = day.getBoundingClientRect();
        return [left, width];
      });
    });
    assert.deepEqual(positions[0], positions[1], "storm readings moved the day slider");
    // What the build wrote is the engine's answer already.
    assert.match(await text(page, "#storm [data-word]"), /m³ short/);
    assert.match(await text(page, "#space [data-word]"), /^\+/);
    assert.match(await text(page, "#fig-transfer [data-trip-prices]"), /Transfer by \$1\.71.*Direct by \$1\.02/s);
    assert.ok(await page.locator("#fig-transfer [data-trip-save]").isDisabled());
    const hidden = await page.locator("main h2, main h3, main .kicker, main .fig").evaluateAll((all) => all.filter((e) => getComputedStyle(e).opacity !== "1").length);
    assert.equal(hidden, 0, "Something waits for a script to show it");
    const quote = await open("/quote/", { javaScriptEnabled: false });
    assert.equal(await text(quote, "#fig-quote [data-word]"), "It depends");
    assert.match(await text(quote, "#timing-note"), /--annual-cy/);
    assert.equal(await quote.locator("[data-timing-form]").isVisible(), false);
    assert.equal(await quote.locator("[data-timing-files]").isVisible(), false);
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
  "the compactor rolls a new lane for every answer, and opens up": async () => {
    const page = await open("/");
    await stage(page, "pack");
    const density = async () => Number((await text(page, '#pack [data-n="density"]')).replace(/[^\d].*/, ""));
    const thin = await density();
    // Its worker rolls the lane again under a layer three feet thick, which the drums pack less.
    await slide(page, '#pack [data-range="lift"] input', 0.9);
    await page.locator("#pack [data-outcome][data-busy]").waitFor();
    await page.locator("#pack [data-outcome]:not([data-busy])").waitFor({ timeout: 60_000 });
    const thick = await density();
    assert.ok(thick > 500 && thick < thin, `${thick} lb/yd³ in a thick layer and ${thin} in a thin one`);
    await slide(page, '#pack [data-range="hours"] input', 2);
    await until(page, "#pack [data-word]", /hours over$/);
    await page.locator('#pack [data-toggle="inside"]').click();
    await until(page, "#pack [data-when]", /1.25 speed/);
    await page.locator("#pack .pin > span", { hasText: "Torque converter" }).waitFor();
    await page.waitForTimeout(1500);
    assert.deepEqual((await collisions(page, "pack")).found, [], "the open machine's labels");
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
    for (const id of TWINS) {
      await page.evaluate((x) => document.getElementById(x)!.scrollIntoView({ behavior: "instant" }), id);
      await page.locator(`#${id}[data-ready][data-flat]`).waitFor({ timeout: 20_000 });
      assert.equal(await page.locator(`#${id}[data-live]`).count(), 0, `the ${id} scene started`);
      assert.equal(await page.locator(`#${id} .scene img`).evaluate((e) => getComputedStyle(e).opacity), "1");
    }
    // The timelines run and the search works without a scene to show them in.
    for (const id of TWINS) {
      await page.evaluate((x) => document.getElementById(x)!.scrollIntoView({ behavior: "instant" }), id);
      await plays(page, id, true);
    }
    await changes(page, '#storm [data-n="runon"]', () => slide(page, '#storm [data-range="divert"] input', 0));
    await page.locator("#storm [data-sweep]").click();
    await until(page, "#storm [data-swept]", /^625 years simulated in [\d.]+ s$/);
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

for (const width of [390, 1000, 1280]) {
  JOBS[`labels stay clear of everything at ${width} px`] = async () => {
    const page = await open("/", { viewport: { width, height: 900 }, isMobile: width < 700, hasTouch: width < 700 });
    for (const id of TWINS) {
      await stage(page, id);
      const { frames, found } = await collisions(page, id);
      assert.ok(frames >= 20, `${id} drew ${frames} frames in 15 seconds`);
      assert.deepEqual(found, [], id);
    }
    // And from close up, where the labels stand elsewhere.
    await stage(page, "storm");
    await page.locator("#storm .lens").click();
    await page.waitForTimeout(1500);
    assert.deepEqual((await collisions(page, "storm")).found, [], "storm, close up");
    await stage(page, "gas");
    for (const [offers, at] of [["Next: the blower", "the flare"], ["Back to the whole landfill", "the blower"]] as const) {
      // It may be on its own way down there already.
      while ((await page.locator("#gas .lens").textContent()) !== offers) await page.locator("#gas .lens").click();
      await page.waitForTimeout(1500);
      assert.deepEqual((await collisions(page, "gas")).found, [], `gas, at ${at}`);
    }
  };
}

let failed = 0;
try {
  // Each job has its own pages, so they run side by side, four at a time.
  const queue = Object.entries(JOBS).filter(([name]) => name.includes(only));
  assert.ok(queue.length, `no job has "${only}" in its name`);
  // Every page draws on the one graphics card. On a machine already busy with other work, four at once can hold a
  // scene's start up past its time limit; fewer lanes take longer and wait less.
  const lanes = Number(process.env.LANES) || 4;
  await Promise.all(
    Array.from({ length: lanes }, async () => {
      for (let job = queue.shift(); job; job = queue.shift()) {
        const [name, run] = job;
        const from = performance.now();
        const contexts: BrowserContext[] = [];
        // A job that hangs fails after ten minutes, and those after it still run: on a machine at load 200 a job once
        // waited on the browser for good, and every job after it waited too until the whole run was stopped, reporting
        // none of them.
        let limit: ReturnType<typeof setTimeout> | undefined;
        try {
          await Promise.race([
            opened.run(contexts, run),
            new Promise((_, no) => (limit = setTimeout(() => no(new Error("no answer in ten minutes")), 600_000))),
          ]).finally(() => clearTimeout(limit));
          console.log("ok  ", name, `(${((performance.now() - from) / 1000).toFixed(1)} s)`);
        } catch (e) {
          failed++;
          console.log("FAIL", name, "\n     ", String((e as Error).message).slice(0, 600));
        }
        await Promise.all(contexts.map((c) => c.close()));
      }
    }),
  );
  for (const e of new Set(errors)) console.log("error", e);
} finally {
  await browser.close();
  await other?.close();
  server?.stop(true);
}
if (failed || errors.length) process.exit(1);
console.log(`Everything works at ${base}`);
