/**
 * What every 3D stage shares: a renderer that gives up gracefully where there is no real GPU, a camera that turns
 * slowly by itself and follows a drag, labels pinned to points in the scene, and a pace that drops on slow machines.
 */
import * as THREE from "three";
import { outdoors, type Outdoors, type Weather } from "../models/light";
import { compiled } from "../models/shaders";
import { clamp, fit, glide, loop, reduced } from "./lib";
import { dodge, over, overlaps, room, type Box } from "./labels";

/** Whether the processor would draw the scene. Browsers don't always count that as the major caveat they're asked about. */
export function drawnInSoftware(gl: WebGLRenderingContext | WebGL2RenderingContext) {
  let name = String(gl.getParameter(gl.RENDERER));
  // Firefox names the renderer here. The others give a placeholder and keep the name in an extension.
  const more = name === "WebKit WebGL" && gl.getExtension("WEBGL_debug_renderer_info");
  if (more) name = String(gl.getParameter(more.UNMASKED_RENDERER_WEBGL));
  return /swiftshader|llvmpipe|softpipe|software|basic render/i.test(name);
}

/* ---------- Shaders without stalls ---------- */
/**
 * Asking the graphics process anything makes the page wait until it has done everything asked of it before, and on a page
 * of several scenes that can take a large part of a second. three.js asks for every new shader's error logs the first
 * time it is drawn, so here it doesn't: a broken shader still shows, as WebGL's warning that its program is not valid.
 * Add `?shaders` to the address to have three.js print the logs again.
 */
export function unhurried(renderer: THREE.WebGLRenderer) {
  renderer.debug.checkShaderErrors = typeof location === "object" && new URLSearchParams(location.search).has("shaders");
}

export interface View {
  /** Degrees around and above, and how far back in scene units. */
  az: number;
  el: number;
  back: number;
  target: [number, number, number];
  /** Moves the picture on the canvas, as shares of its width and height. */
  shift?: [number, number];
}
export interface Options {
  /** Where the camera stands for a canvas of this shape. Called on every resize. */
  view: (aspect: number, width: number) => View;
  fov?: number;
  shadows?: boolean;
  /** Lights the scene from a real sky, which also reflects in its metal. `sky` draws that sky; without it the page shows through. */
  weather?: Weather;
  sky?: boolean;
  /** Pixels along a side of the shadow map. */
  shadowMap?: number;
  near?: number;
  far?: number;
  /** Degrees the camera drifts to each side when nobody is steering. */
  sway?: number;
  exposure?: number;
  tick: (dt: number, clock: number) => void;
  /** The machine can't keep up, so the scene is about to rest: stop whatever was playing by itself. */
  tired?: () => void;
}
export interface Pin {
  el: HTMLElement;
  at: THREE.Vector3;
  show: boolean;
}
export interface Stage {
  scene: THREE.Scene;
  camera: THREE.PerspectiveCamera;
  renderer: THREE.WebGLRenderer;
  /** The sky and sun, where the scene asked for weather. */
  light: Outdoors | undefined;
  canvas: HTMLCanvasElement;
  /** Called once a figure is set up. The scene then takes over from its still picture, in view or not, and this resolves. */
  ready(): Promise<void>;
  /** Leaves the still picture up until the function it returns is called, for a scene that arrives in parts. */
  wait(): () => void;
  /** Whether frames are being drawn one after another. */
  readonly running: boolean;
  /** Keeps the frames coming while a timeline plays, even where the scene would otherwise rest. */
  play(on: boolean): void;
  /** Keeps the frames coming while someone stands beside a machine they asked to see, as far as they allow motion. */
  watch(on: boolean): void;
  /** Shows a change. With the scene at rest it still plays out for a moment. */
  poke(): void;
  pin(cls: string, html: string, at?: THREE.Vector3): Pin;
  /** Turns a pointer event into a ray through the scene. */
  ray(event: { clientX: number; clientY: number }): THREE.Raycaster;
  /** Keeps the camera from following a drag while a figure uses it for something else. */
  hold: boolean;
  /** Settles the camera somewhere else, over about a second. */
  look(v: Partial<View>): void;
  size: [number, number];
}

/** The share cards are photographed from positions of their own: "az el back x y z shiftx shifty". */
const shot = () => (globalThis as { fwasteShot?: string }).fwasteShot?.split(" ").map(Number);

export function stage(root: HTMLElement, o: Options): Stage | undefined {
  const box = root.querySelector<HTMLElement>("[data-scene]")!;
  const canvas = box.querySelector("canvas")!;
  let renderer: THREE.WebGLRenderer;
  try {
    renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true, powerPreference: "high-performance", failIfMajorPerformanceCaveat: true });
    if (drawnInSoftware(renderer.getContext())) {
      renderer.dispose();
      throw Error("WebGL is drawn in software");
    }
  } catch {
    // The still picture under the canvas stays, and the instruments work without the scene.
    root.dataset.flat = "";
    return undefined;
  }
  unhurried(renderer);
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = o.exposure ?? 1.1;
  renderer.shadowMap.enabled = !!o.shadows;
  renderer.shadowMap.type = THREE.PCFSoftShadowMap;
  renderer.setClearAlpha(0);
  const scene = new THREE.Scene();
  const light = o.weather && outdoors(renderer, scene, o.weather, o.shadowMap ?? 2048);
  if (light) {
    light.sky.visible = !!o.sky;
    renderer.shadowMap.enabled = o.shadows ?? true;
    if (o.exposure) renderer.toneMappingExposure = o.exposure;
  }
  const camera = new THREE.PerspectiveCamera(o.fov ?? 28, 1, o.near ?? 0.5, o.far ?? (o.sky ? 20_000 : 4000));
  const layer = document.createElement("div");
  layer.className = "pins";
  layer.setAttribute("aria-hidden", "true");
  box.append(layer);

  const pins: Pin[] = [];
  const size: [number, number] = [1, 1];
  let home = o.view(1.6, 1440);
  const now = { az: home.az, el: home.el, back: home.back, x: home.target[0], y: home.target[1], z: home.target[2] };
  const goal = { ...now };
  const turn = { az: 0, el: 0, toAz: 0, toEl: 0 };
  const target = new THREE.Vector3();
  const spot = new THREE.Vector3();
  const caster = new THREE.Raycaster();
  const pointer = new THREE.Vector2();
  let clock = 0;
  const RAD = Math.PI / 180;

  const place = (dt: number) => {
    const ease = glide(dt, 3.2);
    for (const k of ["az", "el", "back", "x", "y", "z"] as const) now[k] += (goal[k] - now[k]) * ease;
    const quick = glide(dt, 9);
    turn.az += (turn.toAz - turn.az) * quick;
    turn.el += (turn.toEl - turn.el) * quick;
    const sway = reduced ? 0 : (o.sway ?? 6) * Math.sin(clock * 0.09);
    let [az, el, back, x, y, z] = [now.az + sway + turn.az, clamp(now.el + turn.el, 6, 86), now.back, now.x, now.y, now.z];
    let [sx, sy] = home.shift ?? [0, 0];
    const s = shot();
    // Two numbers only move the picture over, wherever the scene itself has put the camera.
    if (s?.length === 2) [sx, sy] = s as [number, number];
    else if (s) [az, el, back, x, y, z, sx, sy] = s as [number, number, number, number, number, number, number, number];
    target.set(x, y, z);
    camera.position.set(x + Math.sin(az * RAD) * Math.cos(el * RAD) * back, y + Math.sin(el * RAD) * back, z + Math.cos(az * RAD) * Math.cos(el * RAD) * back);
    camera.lookAt(target);
    const [w, h] = size;
    camera.aspect = w / h;
    camera.setViewOffset(w, h, w * sx, h * sy, w, h);
    camera.updateProjectionMatrix();
  };
  /* ---------- Labels, kept clear of the panels beside them and of each other ---------- */
  /** How far each label has slid sideways. */
  const slid = new Map<Pin, number>();
  let free = "";
  let stale = true;
  /** Measuring lays the page out, so it is done when something has changed size, and before that is drawn. */
  let reporting = false;
  const resized = new ResizeObserver(() => {
    reporting = true;
    try {
      stale = true;
      if (shown) label(0);
      // Before the scene takes over, only the room the panels leave is measured, for the hint and the buttons over the
      // still picture. Placed when the scene first drew, they jumped as it did.
      else obstacles();
    } finally {
      reporting = false;
    }
  });
  const watched = new WeakSet<Element>();
  const watch = (el: Element | null) => {
    if (!el || watched.has(el)) return;
    watched.add(el);
    // Watched from inside a report, its own first report would wait for the next frame anyway, and WebKit calls that
    // an error ("ResizeObserver loop completed with undelivered notifications"). Watched from the next frame, it
    // reports then all the same.
    if (reporting) requestAnimationFrame(() => resized.observe(el));
    else resized.observe(el);
  };
  let taken: Box[] = [];
  let sizes: (readonly [left: number, top: number, wide: number, tall: number])[] = [];
  /** Everything a label keeps off. The hint and any button in the scene stand in the space the panels leave free. */
  const obstacles = (): Box[] => {
    const at = canvas.getBoundingClientRect();
    watch(canvas);
    const [copy, panel, out, strip] = [".stage-copy", ".stage-panel", ".stage-out", ".stage-strip"].map((c) => {
      const el = root.querySelector(c);
      watch(el);
      return over(el, at);
    });
    const next = room(at, panel, out, strip);
    if (next !== free) box.style.cssText = free = next;
    // The hint is shown once it is placed (hints.ts), here if the scene took over first.
    if (!("placed" in box.dataset)) box.dataset.placed = "";
    const own = [...box.querySelectorAll(`${"used" in root.dataset ? "" : ":scope > .hint, "}:scope > button`)].map((el) => {
      watch(el);
      return over(el, at);
    });
    return [copy, panel, out, ...own].filter((b) => !!b);
  };
  const label = (dt: number) => {
    const [w, h] = size;
    const chips = pins.map((p) => p.el.firstElementChild as HTMLElement);
    for (const p of pins) {
      if (p.el.hidden === !p.show) continue;
      p.el.hidden = !p.show;
      stale = true;
    }
    if (stale) {
      stale = false;
      taken = obstacles();
      sizes = chips.map((c) => [c.offsetLeft, c.offsetTop, c.offsetWidth, c.offsetHeight] as const);
      chips.forEach(watch);
    }
    const placed = [...taken];
    pins.forEach((p, i) => {
      if (!p.show) return void slid.delete(p);
      spot.copy(p.at).project(camera);
      const px = ((spot.x + 1) / 2) * w;
      const py = ((1 - spot.y) / 2) * h;
      const [left, top, wide, tall] = sizes[i]!;
      // A label that would run off an edge slides back along its point.
      const edge = Math.min(0, w - 12 - (px + left) - wide) + Math.max(0, 12 - (px + left));
      const x0 = px + left + edge;
      const rect: Box = { x0, y0: py + top, x1: x0 + wide, y1: py + top + tall };
      const was = slid.get(p);
      const to = dodge(rect, placed, [12, w - 12], was);
      p.el.style.transform = `translate(${px.toFixed(1)}px, ${py.toFixed(1)}px)`;
      // Where there is no room it is out of sight but still laid out, so that its size can be read.
      p.el.style.visibility = to === undefined ? "hidden" : "";
      if (to === undefined) return void slid.delete(p);
      // It glides there, unless it has only just appeared, the scene is at rest or something is in the way.
      const part = was !== undefined && turning.running ? was + (to - was) * glide(dt, 9) : to;
      const via = { ...rect, x0: rect.x0 + part, x1: rect.x1 + part };
      const at = placed.some((b) => overlaps(via, b)) ? to : part;
      slid.set(p, at);
      chips[i]!.style.translate = `${(edge + at).toFixed(1)}px 0`;
      placed.push({ ...rect, x0: rect.x0 + at, x1: rect.x1 + at });
    });
  };
  let drawnFrames = 0;
  const move = (dt: number) => {
    // At rest, a change plays out while the camera's own drift stands still.
    if (turning.running) clock += dt;
    place(dt);
    o.tick(dt, clock);
  };
  const draw = (dt: number) => {
    // Where shadows aren't drawn every frame, they still have to catch up with what moves.
    if (!renderer.shadowMap.autoUpdate) renderer.shadowMap.needsUpdate = !turning.running || drawnFrames++ % 6 === 0;
    renderer.render(scene, camera);
    label(dt);
  };

  let drawn: () => void;
  const first = new Promise<void>((done) => (drawn = done));
  /** Whether the scene has taken over from the still picture, or is about to. */
  let shown = false;
  let opening = false;
  let set = false;
  let waits = 0;
  let late = 0;
  let measured: () => void;
  const sized = new Promise<void>((done) => (measured = done));
  const open = async () => {
    if (opening || !set) return;
    opening = true;
    await sized;
    // The shaders are built off the page's own thread. Asking for the first frame without waiting would stop the page.
    await compiled(renderer, scene, camera).catch(() => {});
    shown = true;
    turning.sparing = false;
    move(0);
    draw(0);
    root.dataset.live = "";
    drawn();
    turning.poke();
  };
  // The observer's first report of the canvas's size, after the next layout, places them.
  watch(canvas);
  let ratio = 1;
  let cap = 2;
  let last = 0;
  let times: number[] = [];
  // The size and the pixel ratio at once: setPixelRatio() would size the canvas again at the old size first, and every
  // change to a canvas's size makes its drawing buffer anew, at up to 17 ms each on a phone.
  const resize = () => renderer.setDrawingBufferSize(size[0], size[1], Math.min(ratio, cap));
  /** Whether the scene moves by itself. A slow machine's comes to rest, and then moves only while something plays or is watched up close. */
  let drifting = !reduced;
  let asked = false;
  let beside = false;
  const settle = () => (turning.running = drifting || asked || beside);
  /** Times 40 frames at a go, or three seconds of them. Under 30 a second it draws fewer pixels, then stops moving. */
  const pace = () => {
    if (!drifting) return;
    const t = performance.now();
    if (last && t - last < 400) times.push(t - last);
    last = t;
    if (times.length < 40 && (times.length < 5 || times.reduce((a, b) => a + b) < 3000)) return;
    const middle = times.sort((a, b) => a - b)[times.length >> 1]!;
    times = [];
    if (middle < 34) return;
    if (cap > 1) {
      cap = 1;
      renderer.shadowMap.autoUpdate = false;
      resize();
    } else {
      drifting = false;
      o.tired?.();
      settle();
    }
  };
  const turning = loop(box, (dt) => {
    move(dt);
    if (shown) {
      draw(dt);
      if (turning.running) pace();
    }
    // Whatever is still on its way after a few seconds in view can arrive in the scene itself.
    else if (set) late ||= window.setTimeout(() => void open(), 7000);
  });
  // Until the scene takes over, its still picture shows, and nothing needs drawing every frame.
  turning.sparing = true;
  fit(
    canvas,
    (w, h, r) => {
      size[0] = w;
      size[1] = h;
      ratio = r;
      home = o.view(w / h, w);
      Object.assign(goal, { az: home.az, el: home.el, back: home.back, x: home.target[0], y: home.target[1], z: home.target[2] });
      if (!shown || !turning.running) Object.assign(now, goal);
      resize();
      // A canvas is cleared when it changes size. Drawn again at once, it never shows blank.
      if (shown) {
        place(0);
        draw(0);
      }
      measured();
      turning.poke();
    },
    matchMedia("(min-width: 1000px)").matches ? 1.75 : 2,
  );

  /* ---------- Steering ---------- */
  let from: { x: number; y: number; az: number; el: number } | undefined;
  canvas.addEventListener("pointerdown", (event) => {
    root.dataset.used = "";
    stale = true;
    // Someone who takes hold of the picture wants the scene.
    void open();
    if (event.button || !event.isPrimary || api.hold) return;
    from = { x: event.clientX, y: event.clientY, az: turn.toAz, el: turn.toEl };
  });
  window.addEventListener(
    "pointermove",
    (event) => {
      if (!from || !event.isPrimary || api.hold) return;
      const dx = event.clientX - from.x;
      const dy = event.clientY - from.y;
      if (Math.abs(dx) + Math.abs(dy) > 4) box.dataset.turning = "";
      turn.toAz = from.az - dx * 0.28;
      // A finger scrolls the page up and down, so only a mouse tilts.
      if (event.pointerType === "mouse") turn.toEl = clamp(from.el + dy * 0.16, -30, 45);
      api.poke();
    },
    { passive: true },
  );
  for (const over of ["pointerup", "pointercancel"])
    window.addEventListener(over, (event) => {
      if (!(event as PointerEvent).isPrimary) return;
      from = undefined;
      delete box.dataset.turning;
    });
  let until = 0;
  let easing = 0;
  const ease = () => {
    easing = 0;
    if (turning.running) return;
    turning.poke();
    if (performance.now() < until) easing = requestAnimationFrame(ease);
  };
  canvas.addEventListener("webglcontextlost", () => delete root.dataset.live);
  canvas.addEventListener("webglcontextrestored", () => {
    root.dataset.live = "";
    turning.poke();
  });

  const api: Stage = {
    scene,
    camera,
    renderer,
    light,
    canvas,
    ready() {
      set = true;
      if (!waits) void open();
      return first;
    },
    wait() {
      waits++;
      let done = false;
      return () => {
        if (done) return;
        done = true;
        // It gets ready out of sight too, so that it is there when someone reaches it.
        if (!--waits) void open();
      };
    },
    size,
    hold: false,
    get running() {
      return shown && turning.running;
    },
    play(on) {
      asked = on;
      settle();
      api.poke();
    },
    watch(on) {
      beside = on && !reduced;
      settle();
      api.poke();
    },
    poke() {
      if (turning.running) return;
      until = performance.now() + (reduced ? 60 : 1100);
      easing ||= requestAnimationFrame(ease);
    },
    pin(cls, html, at = new THREE.Vector3()) {
      const el = document.createElement("p");
      el.className = `pin ${cls}`;
      el.innerHTML = `<span>${html}</span>`;
      layer.append(el);
      const p: Pin = { el, at, show: true };
      pins.push(p);
      return p;
    },
    ray(event) {
      const r = canvas.getBoundingClientRect();
      pointer.set(((event.clientX - r.left) / r.width) * 2 - 1, 1 - ((event.clientY - r.top) / r.height) * 2);
      caster.setFromCamera(pointer, camera);
      return caster;
    },
    look(v) {
      if (v.az !== undefined) {
        goal.az = v.az;
        turn.toAz = 0;
      }
      if (v.el !== undefined) goal.el = v.el;
      if (v.back !== undefined) goal.back = v.back;
      if (v.target) [goal.x, goal.y, goal.z] = v.target;
      api.poke();
    },
  };
  return api;
}
/** A click, as against the end of a drag. */
export function tap(canvas: HTMLCanvasElement, fn: (event: PointerEvent) => void) {
  let at: [number, number, number] | undefined;
  canvas.addEventListener("pointerdown", (e) => (at = e.isPrimary && !e.button ? [e.clientX, e.clientY, e.timeStamp] : undefined));
  canvas.addEventListener("pointerup", (e) => {
    if (at && Math.hypot(e.clientX - at[0], e.clientY - at[1]) < 7 && e.timeStamp - at[2] < 600) fn(e);
    at = undefined;
  });
}

/* ---------- Ground ---------- */
/** Smooths a square of samples onto a finer one (Catmull-Rom), so that 25 m ground doesn't look like facets. */
export function finer(z: ArrayLike<number>, side: number, times: number) {
  const n = (side - 1) * times + 1;
  const out = new Float32Array(n * n);
  const w = (t: number) => [((2 - t) * t - 1) * t * 0.5, ((3 * t - 5) * t * t + 2) * 0.5, ((4 - 3 * t) * t + 1) * t * 0.5, (t - 1) * t * t * 0.5] as const;
  // Every row has the same columns: their weights, and the samples they draw on, are worked out once. The sum is taken
  // in the same order, so that what comes out is the same to the last bit.
  const wx = new Float64Array(n * 4);
  const cols = new Int32Array(n * 4);
  for (let i = 0; i < n; i++) {
    const x = Math.min(side - 2, Math.floor(i / times));
    const ws = w(i / times - x);
    for (let a = 0; a < 4; a++) {
      wx[i * 4 + a] = ws[a]!;
      cols[i * 4 + a] = clamp(x - 1 + a, 0, side - 1);
    }
  }
  const rows = new Int32Array(4);
  for (let j = 0; j < n; j++) {
    const y = Math.min(side - 2, Math.floor(j / times));
    const wy = w(j / times - y);
    for (let b = 0; b < 4; b++) rows[b] = clamp(y - 1 + b, 0, side - 1) * side;
    for (let i = 0; i < n; i++) {
      const k = i * 4;
      let v = 0;
      for (let b = 0; b < 4; b++) {
        const r = rows[b]!;
        const yb = wy[b]!;
        for (let a = 0; a < 4; a++) v += yb * wx[k + a]! * z[r + cols[k + a]!]!;
      }
      out[j * n + i] = v;
    }
  }
  return { z: out, side: n };
}
/** A block of ground: the surface as a grid of vertices, and four cut sides down to `floor`. */
export function block(side: number, span: number) {
  const top = new THREE.BufferGeometry();
  const pos = new Float32Array(side * side * 3);
  const uv = new Float32Array(side * side * 2);
  const index: number[] = [];
  for (let j = 0; j < side; j++)
    for (let i = 0; i < side; i++) {
      const at = j * side + i;
      pos.set([(i / (side - 1) - 0.5) * span, 0, (j / (side - 1) - 0.5) * span], at * 3);
      uv.set([i / (side - 1), j / (side - 1)], at * 2);
      if (i < side - 1 && j < side - 1) index.push(at, at + side, at + 1, at + 1, at + side, at + side + 1);
    }
  top.setAttribute("position", new THREE.BufferAttribute(pos, 3));
  top.setAttribute("uv", new THREE.BufferAttribute(uv, 2));
  top.setIndex(index);

  // The rim, walked once around, twice over: a vertex at the ground and one at the floor.
  const rim: number[] = [];
  for (let i = 0; i < side - 1; i++) rim.push(i);
  for (let j = 0; j < side - 1; j++) rim.push(j * side + side - 1);
  for (let i = side - 1; i > 0; i--) rim.push((side - 1) * side + i);
  for (let j = side - 1; j > 0; j--) rim.push(j * side);
  const wall = new THREE.BufferGeometry();
  const wpos = new Float32Array(rim.length * 12);
  const windex: number[] = [];
  for (let i = 0; i < rim.length; i++) windex.push(i * 4, i * 4 + 2, i * 4 + 1, i * 4 + 1, i * 4 + 2, i * 4 + 3);
  wall.setAttribute("position", new THREE.BufferAttribute(wpos, 3));
  wall.setIndex(windex);
  return {
    top,
    wall,
    /** Sets the surface, in scene units, and how far down the sides go. */
    set(heights: ArrayLike<number>, floor: number) {
      for (let i = 0; i < side * side; i++) pos[i * 3 + 1] = heights[i]!;
      rim.forEach((a, i) => {
        const b = rim[(i + 1) % rim.length]!;
        for (const [k, v] of [a, b].entries()) {
          wpos.set([pos[v * 3]!, pos[v * 3 + 1]!, pos[v * 3 + 2]!], (i * 4 + k * 2) * 3);
          wpos.set([pos[v * 3]!, floor, pos[v * 3 + 2]!], (i * 4 + k * 2 + 1) * 3);
        }
      });
      top.attributes.position!.needsUpdate = true;
      wall.attributes.position!.needsUpdate = true;
      top.computeVertexNormals();
      wall.computeVertexNormals();
      top.computeBoundingSphere();
      wall.computeBoundingSphere();
    },
  };
}
/** The height of a grid at a point between its samples. */
export function sample(z: ArrayLike<number>, side: number, x: number, y: number) {
  const cx = clamp(x, 0, side - 1.001);
  const cy = clamp(y, 0, side - 1.001);
  const [i, j] = [Math.floor(cx), Math.floor(cy)];
  const [u, v] = [cx - i, cy - j];
  const at = j * side + i;
  return (z[at]! * (1 - u) + z[at + 1]! * u) * (1 - v) + (z[at + side]! * (1 - u) + z[at + side + 1]! * u) * v;
}
export function daylight(scene: THREE.Scene, o: { sun?: [number, number, number]; colour?: string; power?: number; sky?: string; earth?: string; fill?: number; reach?: number } = {}) {
  const sun = new THREE.DirectionalLight(o.colour ?? "#fff1d6", o.power ?? 2.6);
  sun.position.set(...(o.sun ?? [-60, 70, 40]));
  const sky = new THREE.HemisphereLight(o.sky ?? "#bcd3e8", o.earth ?? "#241f14", o.fill ?? 0.9);
  scene.add(sun, sky, sun.target);
  if (o.reach) {
    sun.castShadow = true;
    sun.shadow.mapSize.set(2048, 2048);
    const c = sun.shadow.camera;
    c.left = c.bottom = -o.reach;
    c.right = c.top = o.reach;
    c.near = 1;
    c.far = 400;
    sun.shadow.bias = -0.0006;
    sun.shadow.normalBias = 0.05;
  }
  return { sun, sky };
}
