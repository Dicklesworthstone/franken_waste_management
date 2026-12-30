/** The hero: the landfill in section, and a small console that prices one offer against the room it has left. */
import * as THREE from "three";
import { dial } from "../client/dial";
import { load } from "../client/engine";
import { LIVES, heroLine } from "../hero";
import { count, E124, pack, profile, tone, usd, WORD, type Offer } from "../model";
import type { Card } from "../engine";
import { compiled } from "../models/shaders";
import { plotting } from "../models/landfill-cell";
import { afterFrame, slowly } from "../models/slowly";
import { landfill } from "./landfill";
import { $, clamp, fit, loop, mix, range, reduced, seg } from "./lib";
import { drawnInSoftware, unhurried } from "./stage";

/** Cubic yards of room in the drawing. The offer is drawn at its true share of it. */
const ROOM = 2_500_000;
const TINT = { yes: "#35c6a8", no: "#f0685c", maybe: "#cdef35" };

export default async function hero(root: HTMLElement) {
  const box = $(root, ".site3d");
  const canvas = $<HTMLCanvasElement>(box, "canvas");
  const pins = $(box, ".pins");
  const console = $(root, ".console");
  const live = $(root, "[data-live]");
  const open = $<HTMLAnchorElement>(root, "[data-open]");
  const share = $<HTMLAnchorElement>(root, "[data-share]");
  let scene: Awaited<ReturnType<typeof view>> | undefined;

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
  const soon = () => {
    // Keep even a same-frame click on the exact price, density and life the visitor chose.
    open.href = share.href = `/quote/${pack(offer)}`;
    queued ||= requestAnimationFrame(() => {
      queued = 0;
      show(price());
    });
  };

  /* ---------- The picture ---------- */
  show(price(), true);
  try {
    scene = await view(box, canvas, pins);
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
  /** What the visitor chose with the button. Until then it moves, unless the machine can't keep up; and up close it moves anyway, since the working face is there to be watched. */
  let chosen: boolean | undefined;
  let [near, tired] = [false, false];
  const rule = () => run(chosen ?? (!reduced && (near || !tired)));
  pause.addEventListener("click", () => {
    chosen = pause.getAttribute("aria-pressed") === "true";
    rule();
  });
  scene.tired(() => {
    tired = true;
    rule();
  });
  const lens = document.createElement("button");
  lens.type = "button";
  lens.className = "lens";
  const go = (on: boolean) => {
    lens.textContent = on ? "Back to the whole landfill" : "Closer: the working face";
    lens.setAttribute("aria-pressed", String(on));
    near = on;
    scene!.closer(on);
    rule();
  };
  lens.addEventListener("click", () => go(lens.getAttribute("aria-pressed") !== "true"));
  go(false);
  $(root, ".console-wrap").prepend(lens);
  await scene.first;
  root.dataset.live = "";
}

/** Set up over three frames: the renderer, the scene, and then the first resize and the rest. */
async function view(box: HTMLElement, canvas: HTMLCanvasElement, pins: HTMLElement) {
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true, powerPreference: "high-performance", failIfMajorPerformanceCaveat: true });
  if (drawnInSoftware(renderer.getContext())) {
    renderer.dispose();
    throw Error("WebGL is drawn in software");
  }
  unhurried(renderer);
  renderer.setClearAlpha(0);
  const camera = new THREE.PerspectiveCamera(24, 1, 10, 900);
  const wide = matchMedia("(min-width: 1000px)");
  // The rigs' trips and the compactor's round, worked out in the time the page has spare.
  await slowly(plotting());
  await afterFrame();
  const site = landfill(renderer, !wide.matches);
  // Nothing in it moves a shadow by much in a frame, so they are drawn every third.
  renderer.shadowMap.autoUpdate = false;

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
    { el: pin("work", "<span><b></b><i></i></span>"), at: site.points.work, near: true },
  ];
  const told = tags[3]!.el;
  let said = "";
  const say = () => {
    const { tons } = site.work;
    const now = tons === null ? "56-tonne compactor|spreading the last loads" : tons < 0.5 ? "Empty|sweeping out" : `${tons.toFixed(0)} tons aboard|walking out on the floor`;
    if (now === said) return;
    said = now;
    const [b, i] = now.split("|") as [string, string];
    told.querySelector("b")!.textContent = b;
    told.querySelector("i")!.textContent = i;
  };

  /* ---------- The closer view ---------- */
  /** 0 for the whole landfill, 1 down at the working face. */
  let [closer, down] = [0, 0];
  const face = new THREE.Vector3();

  let size: [number, number] = [1, 1];
  const look = { x: 0, y: 0, tx: 0, ty: 0 };
  const target = new THREE.Vector3();
  const spot = new THREE.Vector3();
  // The share cards are photographed from positions of their own, which src/stills.ts names, and at a moment if it gives one.
  const shot = (window as { fwasteShot?: string }).fwasteShot?.split(" ").map(Number);
  let clock = shot?.[8] ?? 14;
  const frame = (dt: number) => {
    clock += dt;
    look.x += (look.tx - look.x) * (1 - Math.exp(-dt * 3));
    look.y += (look.ty - look.y) * (1 - Math.exp(-dt * 3));
    const [w, h] = size;
    const aspect = w / h;
    const big = wide.matches;
    down = reduced || !turning.running ? closer : clamp(down + (Math.sign(closer - down) * dt) / 2.6, Math.min(down, closer), Math.max(down, closer));
    const near = down * down * (3 - 2 * down);
    if (!near && !closer) site.closer(false);
    const azimuth = THREE.MathUtils.degToRad(mix(17, 31, near) + Math.sin(clock * 0.11) * mix(3.5, 9, near) + look.x * 7);
    const elevation = THREE.MathUtils.degToRad(mix(big ? 22 : 24, 11.5, near) + Math.sin(clock * 0.083) * mix(1, 2.5, near) + look.y * 3.5);
    // Far enough back for the block to take its share of the width.
    const share = big ? clamp(mix(0.545, 0.585, (aspect - 1.2) / 0.6), 0.525, 0.595) : 0.93;
    const across = 134 / share;
    const distance = (across * Math.pow((big ? 17 : 12) / across, near)) / (2 * Math.tan(THREE.MathUtils.degToRad(camera.fov / 2)) * aspect);
    // From one rig to the next the camera takes its time, and it starts out from the one at work.
    if (near) face.lerp(site.points.work, 1 - Math.exp(-dt * 0.7));
    else face.copy(site.points.work);
    target.set(big ? 1.5 : 0, big ? 1 : 2, -4).lerp(spot.set(face.x + 0.7, face.y - 2.1, face.z + 0.4), near);
    camera.near = Math.min(10, distance * 0.12);
    camera.position.set(
      target.x + Math.sin(azimuth) * Math.cos(elevation) * distance,
      target.y + Math.sin(elevation) * distance,
      target.z + Math.cos(azimuth) * Math.cos(elevation) * distance,
    );
    camera.aspect = aspect;
    if (shot) {
      const [az, el, fill, x, y, z] = shot.map((v, i) => (i < 2 ? THREE.MathUtils.degToRad(v) : v)) as [number, number, number, number, number, number];
      const back = 155 / fill / (2 * Math.tan(THREE.MathUtils.degToRad(camera.fov / 2)) * aspect);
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
    say();
    for (const { el, at, near: low } of tags) {
      el.style.opacity = String(clamp((low ? near : 1 - near) * 3 - 2, 0, 1));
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
  /** Called once. After that, the scene moves for as long as someone asks it to. */
  let giveUp: (() => void) | undefined;
  let drawnFrames = 0;
  let shade = 3;
  // The size and the pixel ratio at once: setPixelRatio() would size the canvas again at the old size first.
  const resize = () => renderer.setDrawingBufferSize(...size, Math.min(ratio, cap));
  /** Times 40 frames at a go, or three seconds of them. Under 30 a second it draws fewer pixels, and if that doesn't help it stops moving. */
  const pace = () => {
    if (!giveUp) return;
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
      shade = 8;
      resize();
    } else {
      const stop = giveUp;
      giveUp = undefined;
      stop();
    }
  };
  let built = false;
  await afterFrame();
  const turning = loop(box, (dt) => {
    if (!built) return;
    renderer.shadowMap.needsUpdate = !turning.running || drawnFrames++ % shade === 0;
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
      // Leaves and wire are finer than a pixel of an ordinary screen, so it is drawn larger there and shrunk.
      ratio = wide.matches ? Math.max(1.5, r) : r;
      resize();
      // A canvas is cleared when it changes size. Drawn again at once, it never shows blank.
      if (started) frame(0);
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
  canvas.addEventListener("webglcontextrestored", () => {
    (box.parentElement as HTMLElement).dataset.live = "";
    turning.poke();
  });

  // It is put together a part at a time, so the page answers in between, and drawn once its shaders are ready.
  void site.ready
    .then(() => compiled(renderer, site.scene, camera))
    .catch((error) => console.warn("The landfill was not built.", error))
    .then(() => {
      built = true;
      turning.sparing = false;
      turning.poke();
    });
  // Until then the still picture shows, and the page's spare time between frames goes to building it.
  turning.sparing = true;

  let settle = 0;
  return {
    first,
    tired(fn: () => void) {
      giveUp = fn;
    },
    closer(on: boolean) {
      closer = Number(on);
      if (on) site.closer(true);
      renderer.shadowMap.needsUpdate = true;
      turning.poke();
    },
    offer(cy: number, t: keyof typeof TINT, now: boolean) {
      site.offer(cy / ROOM, TINT[t], now || reduced);
      const over = cy > ROOM;
      tags[1]!.el.dataset.tone = t;
      tags[1]!.el.querySelector("i")!.textContent = over ? `${count(cy)} yd³, more than is left` : `${count(cy)} yd³`;
      // With the animation paused, a change still plays out.
      if (turning.running || !built) return;
      cancelAnimationFrame(settle);
      const end = performance.now() + (reduced ? 0 : 1100);
      const step = () => {
        renderer.shadowMap.needsUpdate = false;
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
