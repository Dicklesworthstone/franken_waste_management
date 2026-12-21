/**
 * Draws the pictures that have to exist before a browser can draw anything: the hero's first frame, the share cards
 * and the touch icon. The landfill and the instruments in them are the site's own, photographed in Chrome from a local
 * build. Names after the command draw only those pictures: `bun src/stills.ts home quote sections`.
 *
 *   bun src/build.ts && bun run stills && bun run build
 */
import { mkdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { chromium, type Page } from "playwright-core";
import { cardCss, chapterCard, homeCard, planCard, sectionCard, type Props } from "./cards";
import { Engine } from "./engine";
import { CHAPTERS } from "./home";
import { E124, profile } from "./model";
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

/* ---------- The landfill, cut out ---------- */
const ALONE = `html,body,main,.hero{background:none!important}body::before,body::after,.site3d::after{display:none!important}
body *{visibility:hidden}.site3d{position:fixed!important;inset:0!important;margin:0!important;aspect-ratio:auto!important}.site3d canvas{visibility:visible!important;opacity:1!important}`;
/** The scene on a transparent ground, stopped on the frame it opens with. `shot` places the camera; src/figures/hero.ts reads it. */
async function landfill(width: number, height: number, scale: number, shot = "") {
  const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: scale, reducedMotion: "reduce" });
  page.on("pageerror", (e) => console.log("pageerror:", e.message));
  if (shot) await page.addInitScript((s) => Object.assign(window, { fwasteShot: s }), shot);
  await page.goto(base, { waitUntil: "load" });
  await page.addStyleTag({ content: ALONE });
  await page.locator("#fig-hero[data-live]").waitFor({ state: "attached", timeout: 8_000 });
  // The canvas takes its new size on the next frame, then draws once.
  await page.waitForTimeout(900);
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
async function hero() {
  const [desk, phone] = await Promise.all([landfill(1920, 1080, 1), landfill(540, 466, 2)]);
  save(join(media, "hero.webp"), await webp(desk.page, desk.png, 0.82));
  save(join(media, "hero-tall.webp"), await webp(phone.page, phone.png, 0.82));
  const page = await browser.newPage({ viewport: { width: 180, height: 180 } });
  const icon = readFileSync(join(root, "static/icon.svg"), "utf8").replace(' rx="10"', "");
  await page.setContent(`<style>body{margin:0}svg{display:block;width:180px;height:180px}</style>${icon}`);
  save(join(media, "icon-180.png"), await page.screenshot({ type: "png" }));
}

/* ---------- Share cards ---------- */
/** Each chapter's instrument as the built page draws it. The refusals card shows the whole wall instead. */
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
    CHAPTERS.map((c) => c.id),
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
            const foot = document.querySelector(".oc-fig,.oc-foot,.oc-dial")!.getBoundingClientRect();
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
  const engine = new Engine(new WebAssembly.Module(readFileSync(join(root, "engine/engine.wasm"))));
  const c = engine.quote(profile(E124)).result!;
  const [scene, panels] = await Promise.all([
    // Azimuth and elevation, share of the width, target x y z, shift x y.
    wanted("home") ? landfill(1200, 630, 2, process.env.SHOT ?? "40 13 1.16 14 1 0 -0.19 0.03") : undefined,
    instruments(),
    wanted("hero") ? hero() : undefined,
  ]);
  const props: Props = {
    scene: scene ? `data:image/png;base64,${scene.png.toString("base64")}` : "",
    panels,
    no: Number(c.never_accept_at_or_below_per_st),
    yes: Number(c.robust_accept_price_per_st),
  };
  const cards: [name: string, draw: () => string][] = [["home", () => homeCard(props)], ...CHAPTERS.map((x): [string, () => string] => [x.id, () => chapterCard(x.id, props)]), ["plan", planCard]];
  await shoot([
    ...cards.filter(([name]) => wanted(name)).flatMap(([name, draw]): Job[] => [[name, 630, draw()], [`${name}-wide`, 600, draw()]]),
    ...entries.filter((e) => wanted(`plan/${e.id}`)).map((e): Job => [`plan/${e.id}`, 630, sectionCard(e)]),
  ]);
} finally {
  await browser.close();
  server.stop(true);
}
