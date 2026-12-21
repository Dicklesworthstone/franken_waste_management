/** The hero: the landfill in section, and a small console that prices one offer against the room it has left. */
import * as THREE from "three";
import { dial } from "../client/dial";
import { load } from "../client/engine";
import { LIVES, heroLine } from "../hero";
import { count, E124, profile, tone, usd, WORD, type Offer } from "../model";
import type { Card } from "../engine";
import { landfill } from "./landfill";
import { $, clamp, fit, loop, mix, range, reduced, seg } from "./lib";

/** Cubic yards of room in the drawing. The offer is drawn at its true share of it. */
const ROOM = 2_500_000;
const TINT = { yes: "#35c6a8", no: "#f0685c", maybe: "#cdef35" };

export default async function hero(root: HTMLElement) {
  const box = $(root, ".site3d");
  const canvas = $<HTMLCanvasElement>(box, "canvas");
  const pins = $(box, ".pins");
  const console = $(root, ".console");
  const live = $(root, "[data-live]");
  let scene: ReturnType<typeof view> | undefined;

  /* ---------- The console ---------- */
  const engine = await load();
  let offer: Offer = E124;
  let queued = 0;
  let spoken = 0;
  const priced = dial(console, (v) => {
    offer = { ...offer, price: v.toFixed(2) };
    soon();
  });
  range(console, "auf", (v) => `${v.toFixed(2)} tons/yd³`, (v) => {
    offer = { ...offer, aufLo: v.toFixed(2), aufHi: v.toFixed(2) };
    soon();
  });
  seg(console, "life", (v) => {
    const [lifeLo, lifeHi] = LIVES[v]!;
    offer = { ...offer, lifeLo, lifeHi };
    soon();
  });
  const show = (c: Card, first = false) => {
    const t = tone(c);
    console.dataset.tone = t;
    $(console, "[data-word]").textContent = WORD[t];
    $(console, "[data-short]").innerHTML = heroLine(c);
    $(console, "[data-price]").textContent = `${usd(Number(offer.price))}/ton`;
    priced.show(c, Number(offer.price));
    scene?.offer(Number(c.airspace_cy.lo), t, first);
    if (first) return;
    clearTimeout(spoken);
    spoken = window.setTimeout(() => (live.textContent = `${WORD[t]}. ${$(console, "[data-short]").textContent}`), 900);
  };
  const price = () => engine.quote(profile(offer)).result!;
  const soon = () =>
    (queued ||= requestAnimationFrame(() => {
      queued = 0;
      show(price());
    }));

  /* ---------- The picture ---------- */
  show(price(), true);
  try {
    scene = view(box, canvas, pins);
  } catch {
    // No WebGL, or only a software one: the still picture stays, and the console works without it.
    $(root, ".console-pause").hidden = true;
    return;
  }
  show(price(), true);
  const pause = $(root, ".console-pause");
  const run = (on: boolean) => {
    scene!.running(on);
    pause.setAttribute("aria-pressed", String(!on));
    pause.setAttribute("aria-label", on ? "Pause the animation" : "Play the animation");
  };
  pause.addEventListener("click", () => run(pause.getAttribute("aria-pressed") === "true"));
  scene.tired(() => run(false));
  if (reduced) run(false);
  await scene.first;
  root.dataset.live = "";
}

/** Whether the processor would draw the scene. Browsers don't always count that as the major caveat they're asked about. */
function drawnInSoftware(gl: WebGLRenderingContext | WebGL2RenderingContext) {
  let name = String(gl.getParameter(gl.RENDERER));
  // Firefox names the renderer here. The others give a placeholder and keep the name in an extension.
  const more = name === "WebKit WebGL" && gl.getExtension("WEBGL_debug_renderer_info");
  if (more) name = String(gl.getParameter(more.UNMASKED_RENDERER_WEBGL));
  return /swiftshader|llvmpipe|softpipe|software|basic render/i.test(name);
}

function view(box: HTMLElement, canvas: HTMLCanvasElement, pins: HTMLElement) {
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true, powerPreference: "high-performance", failIfMajorPerformanceCaveat: true });
  if (drawnInSoftware(renderer.getContext())) {
    renderer.dispose();
    throw Error("WebGL is drawn in software");
  }
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.12;
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFSoftShadowMap;
  renderer.setClearAlpha(0);
  const camera = new THREE.PerspectiveCamera(24, 1, 10, 900);
  const site = landfill();
  const wide = matchMedia("(min-width: 1000px)");

  /* ---------- Labels ---------- */
  const pin = (cls: string, html: string) => {
    const el = document.createElement("p");
    el.className = `pin ${cls}`;
    el.innerHTML = html;
    pins.append(el);
    return el;
  };
  const tags = [
    { el: pin("outline", "<span><b>Permitted outline</b>2.5M yd³ left at this example site</span>"), at: site.points.outline },
    { el: pin("offer", "<span><b>This offer</b><i></i></span>"), at: site.points.offer },
    { el: pin("gas", "<span><b>Gas wells</b></span>"), at: site.points.gas },
  ];

  let size: [number, number] = [1, 1];
  const look = { x: 0, y: 0, tx: 0, ty: 0 };
  const target = new THREE.Vector3();
  const spot = new THREE.Vector3();
  let clock = 14;
  // The share cards are photographed from positions of their own, which src/stills.ts names.
  const shot = (window as { fwasteShot?: string }).fwasteShot?.split(" ").map(Number);
  const frame = (dt: number) => {
    clock += dt;
    look.x += (look.tx - look.x) * (1 - Math.exp(-dt * 3));
    look.y += (look.ty - look.y) * (1 - Math.exp(-dt * 3));
    const [w, h] = size;
    const aspect = w / h;
    const big = wide.matches;
    const azimuth = THREE.MathUtils.degToRad(17 + Math.sin(clock * 0.11) * 3.5 + look.x * 7);
    const elevation = THREE.MathUtils.degToRad((big ? 15 : 19) + Math.sin(clock * 0.083) * 1 + look.y * 3.5);
    // Far enough back for the block to take its share of the width.
    const share = big ? clamp(mix(0.56, 0.6, (aspect - 1.2) / 0.6), 0.54, 0.61) : 0.985;
    const distance = 134 / share / (2 * Math.tan(THREE.MathUtils.degToRad(camera.fov / 2)) * aspect);
    target.set(0, big ? 0 : 1, -4);
    camera.position.set(
      target.x + Math.sin(azimuth) * Math.cos(elevation) * distance,
      target.y + Math.sin(elevation) * distance,
      target.z + Math.cos(azimuth) * Math.cos(elevation) * distance,
    );
    camera.aspect = aspect;
    if (shot) {
      const [az, el, fill, x, y, z] = shot.map((v, i) => (i < 2 ? THREE.MathUtils.degToRad(v) : v)) as [number, number, number, number, number, number];
      const back = 134 / fill / (2 * Math.tan(THREE.MathUtils.degToRad(camera.fov / 2)) * aspect);
      target.set(x, y, z);
      camera.position.set(x + Math.sin(az) * Math.cos(el) * back, y + Math.sin(el) * back, z + Math.cos(az) * Math.cos(el) * back);
    }
    camera.lookAt(target);
    if (shot) camera.setViewOffset(w, h, w * shot[6]!, h * shot[7]!, w, h);
    else if (big) camera.setViewOffset(w, h, -w * 0.19, h * 0.03, w, h);
    else camera.clearViewOffset();
    camera.updateProjectionMatrix();
    site.tick(dt, clock);
    renderer.render(site.scene, camera);
    for (const { el, at } of tags) {
      spot.copy(at).project(camera);
      const x = ((spot.x + 1) / 2) * w;
      el.style.transform = `translate(${x.toFixed(1)}px, ${(((1 - spot.y) / 2) * h).toFixed(1)}px)`;
      // A label that would run off the edge slides back along its point.
      const chip = el.firstElementChild as HTMLElement;
      chip.style.translate = `${Math.min(0, w - 14 - (x + chip.offsetLeft + chip.offsetWidth)).toFixed(1)}px 0`;
    }
  };
  let drawn: () => void;
  const first = new Promise<void>((done) => (drawn = done));
  let started = false;

  /* ---------- Slow machines ---------- */
  let ratio = 1;
  let cap = 2;
  let last = 0;
  let times: number[] = [];
  let giveUp = () => {};
  const resize = () => {
    renderer.setPixelRatio(Math.min(ratio, cap));
    renderer.setSize(...size, false);
  };
  /** Times 40 frames at a go, or three seconds of them. Under 30 a second it draws fewer pixels, and if that doesn't help it stops moving. */
  const pace = () => {
    const now = performance.now();
    if (last) times.push(now - last);
    last = now;
    if (times.length < 40 && (times.length < 5 || times.reduce((a, b) => a + b) < 3000)) return;
    // The middle one, so that a pause while the page was elsewhere doesn't count.
    const middle = times.sort((a, b) => a - b)[times.length >> 1]!;
    times = [];
    if (middle < 34) return;
    if (cap > 1) {
      cap = 1;
      renderer.shadowMap.autoUpdate = false;
      resize();
    } else giveUp();
  };
  const turning = loop(box, (dt) => {
    frame(dt);
    if (turning.running) pace();
    if (!started) {
      started = true;
      drawn();
    }
  });
  fit(
    canvas,
    (w, h, r) => {
      size = [w, h];
      ratio = r;
      resize();
      turning.poke();
    },
    wide.matches ? 1.75 : 2,
  );
  if (matchMedia("(hover: hover)").matches && !reduced)
    box.parentElement!.addEventListener(
      "pointermove",
      (event) => {
        look.tx = clamp((event.clientX / innerWidth - 0.5) * 2, -1, 1);
        look.ty = clamp((event.clientY / innerHeight - 0.5) * 2, -1, 1);
      },
      { passive: true },
    );
  // A lost context leaves a blank canvas; the still picture is behind it.
  canvas.addEventListener("webglcontextlost", () => delete (box.parentElement as HTMLElement).dataset.live);
  canvas.addEventListener("webglcontextrestored", () => ((box.parentElement as HTMLElement).dataset.live = ""));

  let settle = 0;
  return {
    first,
    tired(fn: () => void) {
      giveUp = fn;
    },
    offer(cy: number, t: keyof typeof TINT, now: boolean) {
      site.offer(cy / ROOM, TINT[t], now || reduced);
      renderer.shadowMap.needsUpdate = true;
      const over = cy > ROOM;
      tags[1]!.el.dataset.tone = t;
      tags[1]!.el.querySelector("i")!.textContent = over ? `${count(cy)} yd³, more than is left` : `${count(cy)} yd³`;
      // With the animation paused, a change still plays out.
      if (turning.running) return;
      cancelAnimationFrame(settle);
      const end = performance.now() + (reduced ? 0 : 1100);
      const step = () => {
        const before = clock;
        frame(reduced ? 0 : 0.016);
        clock = before;
        if (performance.now() < end) settle = requestAnimationFrame(step);
      };
      step();
    },
    running(on: boolean) {
      turning.running = on;
      turning.poke();
    },
  };
}
