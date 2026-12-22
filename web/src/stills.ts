/**
 * Draws the pictures that have to exist before a browser can draw anything: each scene's first frame, the share cards
 * and the touch icon. The twins and the instruments in them are the site's own, photographed in Chrome from a local
 * build. Names after the command draw only those pictures: `bun src/stills.ts posters home storm sections`, or
 * `posters/atlas` for one scene's.
 *
 *   bun src/build.ts && bun run stills && bun run build
 */
import { mkdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { chromium, type Page } from "playwright-core";
import { cardCss, chapterCard, homeCard, planCard, sectionCard, type Props } from "./cards";
import { CHAPTERS } from "./home";
import { entries } from "./plan";
import { serve } from "./serve";

const root = resolve(import.meta.dir, "..");
const media = join(root, "media");
mkdirSync(join(media, "share/plan"), { recursive: true });
const only = process.argv.slice(2);
const wanted = (name: string) => !only.length || only.includes(name) || (name.startsWith("plan/") && only.includes("sections"));

const server = serve(0);
const base = `http://127.0.0.1:${server.port}`;
const browser = await chromium.launch({
  channel: "chrome",
  args: ["--use-gl=angle", "--use-angle=metal", "--enable-gpu", "--ignore-gpu-blocklist"],
});
const save = (path: string, data: Buffer, say = true) => {
  writeFileSync(path, data);
  if (say) console.log(path.slice(root.length + 1), `${(statSync(path).size / 1024).toFixed(0)} KB`);
};
/** Runs jobs a few at a time: each one is a page with a 3D scene in it. */
async function each<T>(jobs: T[], run: (job: T) => Promise<void>, lanes = 3) {
  const queue = [...jobs];
  await Promise.all(
    Array.from({ length: lanes }, async () => {
      for (let job = queue.shift(); job; job = queue.shift()) await run(job);
    }),
  );
}

/* ---------- The scenes, cut out ---------- */
/** Leaves one stage's canvas on the page, over the whole window, on nothing. */
const alone = (id: string) => `html,body,main,.stage,.hero{background:none!important}
body::before,body::after,.scene::after,.site3d::after{display:none!important}
.stage,.hero{overflow:visible!important}
body *{visibility:hidden!important}
#${id} :is(.scene,.site3d){position:fixed!important;inset:0!important;margin:0!important;aspect-ratio:auto!important;z-index:99}
#${id} :is(.scene,.site3d) canvas{visibility:visible!important;opacity:1!important;transition:none!important}`;
interface Shot {
  size: [width: number, height: number, scale: number];
  /** Places the camera, or with two numbers only moves the picture over: src/figures/stage.ts and hero.ts read it. */
  camera?: string;
  /** Where to put the timeline first. "wettest" is the wettest day of the outage the storm twin runs through. */
  at?: string;
  /** A button in the section to press first, unless the scene's own tour already has. */
  press?: string;
  /** Milliseconds to let the scene run, for rain, drops and gas. */
  live?: number;
}
async function scene(id: string, o: Shot) {
  const [width, height, deviceScaleFactor] = o.size;
  const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor, reducedMotion: o.live ? "no-preference" : "reduce" });
  page.on("pageerror", (e) => console.log("pageerror:", id, e.message));
  if (o.camera) await page.addInitScript((s) => Object.assign(window, { fwasteShot: s }), o.camera);
  await page.goto(base, { waitUntil: "load" });
  // A scene starts when its section comes near the window.
  await page.locator(`#${id}`).evaluate((el) => el.scrollIntoView({ behavior: "instant" }));
  await page.locator(`#${id}[data-live]`).waitFor({ state: "attached", timeout: 15_000 });
  const press = o.press && page.locator(`#${id} ${o.press}`);
  if (press && (await press.getAttribute("aria-pressed")) !== "true") await press.click();
  await page.addStyleTag({ content: alone(id) });
  if (o.at)
    await page.locator(`#${id} [data-strip] input`).evaluate((el: HTMLInputElement, at) => {
      const go = (day: string) => {
        el.value = day;
        el.dispatchEvent(new Event("input", { bubbles: true }));
        return parseFloat(/: ([\d.]+) mm/.exec(el.getAttribute("aria-valuetext")!)?.[1] ?? "0");
      };
      if (at !== "wettest") return void go(at);
      // The storm twin opens nine days before the outage, which lasts a week.
      const days = Array.from({ length: 7 }, (_, i) => String(Number(el.defaultValue) + 9 + i));
      const rain = days.map(go);
      go(days[rain.indexOf(Math.max(...rain))]!);
    }, o.at);
  // The canvas takes its new size on the next frame, then draws once.
  await page.waitForTimeout(900 + (o.live ?? 0));
  return { page, png: await page.screenshot({ type: "png", omitBackground: true }) };
}
const webp = async (page: Page, png: Buffer, quality: number) =>
  Buffer.from(
    await page.evaluate(
      async ([src, q]) => {
        const img = new Image();
        img.src = `data:image/png;base64,${src}`;
        await img.decode();
        const c = document.createElement("canvas");
        c.width = img.width;
        c.height = img.height;
        c.getContext("2d")!.drawImage(img, 0, 0);
        return c.toDataURL("image/webp", q).split(",")[1]!;
      },
      [png.toString("base64"), quality] as const,
    ),
    "base64",
  );

/** The first frame of every scene on the home page, wide and tall: what shows until it runs, or where it can't. */
const POSTERS: [file: string, id: string, wide: number, tall: number, at?: string][] = [
  // The twins' cameras fit their scenes to the window's width, so a picture taller than any window lines up in all of them.
  ["atlas", "atlas", 1380, 432],
  ["storm", "storm", 1380, 529],
  ["pack", "pack", 1380, 529],
  // In the last year filed with EPA, with waste coming in.
  ["fill", "space", 1380, 529, "32"],
  ["gas", "gas", 1380, 529],
  ["flown", "lidar", 1380, 529],
  ["hero", "fig-hero", 1080, 466],
];
async function posters() {
  const jobs = POSTERS.filter(([file]) => wanted("posters") || only.includes(`posters/${file}`)).flatMap(([file, id, wide, tall, at]): [string, string, Shot][] => [
    [file, id, { size: [1920, wide, 1], at }],
    [`${file}-tall`, id, { size: [540, tall, 2], at }],
  ]);
  await each(jobs, async ([file, id, shot]) => {
    const { page, png } = await scene(id, shot);
    save(join(media, `${file}.webp`), await webp(page, png, 0.8));
    await page.close();
  });
}
async function touchIcon() {
  const page = await browser.newPage({ viewport: { width: 180, height: 180 } });
  const icon = readFileSync(join(root, "static/icon.svg"), "utf8").replace(' rx="10"', "");
  await page.setContent(`<style>body{margin:0}svg{display:block;width:180px;height:180px}</style>${icon}`);
  save(join(media, "icon-180.png"), await page.screenshot({ type: "png" }));
  await page.close();
}

/* ---------- Share cards ---------- */
/** The scenes on the cards: where the camera stands, and the moment it catches. */
const SCENES: Record<string, [id: string, shot: Omit<Shot, "size">]> = {
  home: ["atlas", { camera: "-9 33 138 0 0 2 -0.19 -0.03", at: "2024", live: 900 }],
  storm: ["storm", { camera: "-0.2 -0.03", at: "wettest", press: ".lens", live: 6000 }],
  pack: ["pack", { camera: "66 12 22.5 1.5 1.7 -0.85 -0.2 0.05", press: '[data-toggle="inside"]' }],
  space: ["space", { camera: "41 20 128 0 5 0 -0.2 -0.01", at: "32" }],
  gas: ["gas", { camera: "-0.2 0", at: "46", press: ".lens", live: 6000 }],
  lidar: ["lidar", { camera: "28 31 156 0 0 0 -0.2 -0.02" }],
  quote: ["fig-hero", { camera: "31 12.5 7.4 -1.6 7.6 0.6 -0.2 -0.07 170", press: ".lens", live: 3000 }],
};
/** Every other chapter's instrument as the built page draws it. The refusals card shows the whole wall instead. */
async function instruments() {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, reducedMotion: "reduce" });
  await page.goto(base, { waitUntil: "load" });
  const found = await page.evaluate(
    (ids) => {
      const out: Record<string, string> = {};
      for (const id of ids) out[id] = document.querySelector(`[data-chapter="${id}"] .opener .op-vis`)!.outerHTML;
      out.refusals = `<div class="op-vis"><p class="op-head"><span>Every way it can say no</span></p><div class="op-art">${document.querySelector(".wall")!.outerHTML}</div></div>`;
      return out;
    },
    CHAPTERS.map((c) => c.id).filter((id) => !SCENES[id]),
  );
  await page.close();
  return found;
}
type Job = [file: string, height: number, html: string];
async function shoot(jobs: Job[]) {
  const queue = [...jobs];
  await Promise.all(
    Array.from({ length: Math.min(4, queue.length) }, async () => {
      const page = await browser.newPage({ viewport: { width: 1200, height: 630 } });
      await page.goto(`${base}/404.html`, { waitUntil: "load" });
      await page.addStyleTag({ url: "/home.css" });
      await page.evaluate(() => document.head.append(Object.assign(document.createElement("style"), { id: "card" })));
      for (let job = queue.shift(); job; job = queue.shift()) {
        const [file, height, html] = job;
        await page.setViewportSize({ width: 1200, height });
        const over = await page.evaluate(
          async ([css, body]) => {
            document.getElementById("card")!.textContent = css;
            document.body.innerHTML = body;
            await Promise.all([document.fonts.ready, ...[...document.images].map((i) => i.decode())]);
            // An instrument taller than its place is drawn smaller.
            const art = document.querySelector<HTMLElement>(".oc-side > .op-vis, .oc-side > .skyline");
            const room = document.querySelector<HTMLElement>(".oc-side")?.clientHeight ?? 0;
            const used = art ? art.offsetHeight + parseFloat(getComputedStyle(art).marginTop) : 0;
            if (art && used > room) art.style.zoom = String(room / used);
            // The copy has to stay clear of the figure under it.
            const copy = document.querySelector(".oc-copy")!.getBoundingClientRect();
            const foot = document.querySelector(".oc-fig,.oc-foot,.oc-row")!.getBoundingClientRect();
            return Math.round(copy.bottom + 12 - foot.top);
          },
          [cardCss(height), html] as const,
        );
        if (over > 0) console.log(`${file} (${height}): the copy runs ${over}px too far down`);
        await page.waitForTimeout(60);
        const section = file.startsWith("plan/");
        save(join(media, "share", `${file}.jpg`), await page.screenshot({ type: "jpeg", quality: section ? 82 : 90 }), !section);
      }
      await page.close();
    }),
  );
}

try {
  await Promise.all([posters(), wanted("posters") && touchIcon()]);
  const props: Props = { scenes: {}, panels: await instruments() };
  await each(
    Object.entries(SCENES).filter(([name]) => wanted(name)),
    async ([name, [id, shot]]) => {
      const { page, png } = await scene(id, { size: [1200, 630, 2], ...shot });
      props.scenes[name] = `data:image/png;base64,${png.toString("base64")}`;
      await page.close();
    },
  );
  const cards: [name: string, draw: () => string][] = [["home", () => homeCard(props)], ...CHAPTERS.map((x): [string, () => string] => [x.id, () => chapterCard(x.id, props)]), ["plan", planCard]];
  await shoot([
    ...cards.filter(([name]) => wanted(name)).flatMap(([name, draw]): Job[] => [[name, 630, draw()], [`${name}-wide`, 600, draw()]]),
    ...entries.filter((e) => wanted(`plan/${e.id}`)).map((e): Job => [`plan/${e.id}`, 630, sectionCard(e)]),
  ]);
} finally {
  await browser.close();
  server.stop(true);
}
