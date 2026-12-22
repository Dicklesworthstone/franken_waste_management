/**
 * A 56-tonne compactor rolling fresh waste. FrankenSim drives it: engine, converter, gears, frames, drums and every
 * column of the waste under them, 240 times a second. What the scene shows is what the engine says, so the machine sinks
 * where the waste is soft and its engine labors on the slope. A worker runs all eight passes for the answer.
 */
import * as THREE from "three";
import { addresses, physics, type Machine } from "../client/physics";
import { COMPACTOR, FINAL, makeCompactor } from "../models/compactor";
import { GOLDEN, type Weather } from "../models/light";
import { heat, makeLiftBlock, type LiftBlock } from "../models/lift-block";
import { $, $$, fit, fmt, player, range, reduced, seg, took } from "./lib";
import { day, feet, OPENING, pounds, rise, SEED, verdict, type Run } from "./pack-job";
import { stage, type View } from "./stage";

/** Late in the afternoon, with the sun over the viewer's shoulder. */
const DAY: Weather = { ...GOLDEN, elevation: 31, azimuth: 262, turbidity: 3.2, rayleigh: 1.2, sun: 4.6, sunColor: "#ffe4c2", sky: 0.72, exposure: 0.66 };
/** The cut runs just inside the outer edge of the first lane's right-hand drums. */
const NEAR = -3.55;
/** How fast time passes when the machine is open. At full speed its crank turns half way round between two frames. */
const SLOW = 1 / 25;
/** Lifts to lay before the block starts again. */
const LIFTS = 4;
/** Seconds of work already done when the scene opens. */
const HEAD_START = 21;
const LB = 1 / 4.4482216;
const { trackX, axleY, axleZ, drumR, tipR } = COMPACTOR;
const pause = () => new Promise<void>((done) => setTimeout(done, 0));

export default async function (root: HTMLElement) {
  const plan = { ...OPENING };
  let run: Run = JSON.parse($(root, "[data-run]").textContent!);

  /* ---------- What it says ---------- */
  const answer = $(root, "[data-outcome]");
  const bars = $$(root, "[data-slots] i");
  const tell = () => {
    const v = verdict(run, plan);
    answer.dataset.tone = v.tone;
    $(answer, "[data-word]").textContent = v.word;
    $(answer, "[data-why]").textContent = v.why;
    for (const k of ["density", "hours", "space"] as const) $(answer, `[data-n="${k}"]`).textContent = v[k];
    const days = day(run, plan.tons);
    const top = run.laps.at(-1)!.density;
    bars.forEach((bar, i) => {
      bar.style.setProperty("--h", `${(8 + (92 * (run.laps[i]!.density - run.loose)) / (top - run.loose)).toFixed(1)}%`);
      bar.classList.toggle("dry", days[i]!.hours <= plan.hours);
      bar.classList.toggle("on", i === plan.passes - 1);
    });
  };

  /* ---------- Whole jobs, in a worker ---------- */
  const at = addresses();
  const worker = at && new Worker(at[2], { type: "module" });
  if (worker)
    worker.onmessage = ({ data }: MessageEvent<{ run?: Run; ms: number; error?: string }>) => {
      delete answer.dataset.busy;
      if (!data.run) return console.warn(data.error);
      run = data.run;
      const seconds = run.laps.reduce((a, lap) => a + lap.seconds, 0);
      $(root, "[data-ms]").textContent = `${fmt(seconds)} seconds of rolling in ${took(data.ms)}`;
      tell();
    };
  const ask = () => {
    if (!worker) return;
    answer.dataset.busy = "";
    worker.postMessage({ script: at[0], wasm: new URL(at[1], location.href).href, lane: { lift: plan.lift, grade: plan.grade } });
  };

  /* ---------- The scene ---------- */
  const engine = await physics();
  let m: Machine | undefined;
  const g: Machine["get"] = (name) => m!.get(name);
  let inside = false;
  let slow = 1;
  let wide = true;
  /** Where the camera stands: back from the whole block, or close in and following the machine it looks into. */
  const framing = (aspect: number): View => {
    const [x, y, z] = m ? [g("y"), g("z"), g("x")] : [0, 0, 0];
    if (inside) return { az: -72, el: 15, back: wide ? 21 : 25 / Math.min(1.4, Math.max(0.72, aspect)), target: [x - 0.2, y + 1.5, z - 0.6], shift: wide ? [0.03, 0.03] : undefined };
    return wide
      ? { az: -52, el: 17, back: 47 / Math.min(1.2, Math.max(0.8, aspect / 1.6)), target: [0.4, y * 0.6 + 0.9, z * 0.16], shift: [0.03, 0.03] }
      : { az: -48, el: 20, back: 46 / Math.min(1.4, Math.max(0.72, aspect)), target: [0.4, y * 0.6 + 0.9, z * 0.6] };
  };
  const st =
    engine &&
    stage(root, {
      fov: 27,
      sway: 4,
      shadows: true,
      weather: DAY,
      near: 1,
      far: 300,
      view: (aspect, width) => {
        wide = width >= 1000;
        return framing(aspect);
      },
      tick: (dt) => tick(dt),
      tired: () => rolling.play(false),
    });
  const compactor = st && makeCompactor(undefined, { insides: true });
  if (st && compactor) {
    compactor.group.matrixAutoUpdate = false;
    st.scene.add(compactor.group);
  }
  let block: LiftBlock | undefined;
  /** The ground as it was before the lift being worked, and as it was a frame ago. */
  let under = new Float32Array(0);
  let was = new Float32Array(0);
  let lift = 0;

  const pins = st && {
    drum: st.pin("drum", "<b></b><i>on this drum</i>"),
    waste: st.pin("waste", "<b></b><i></i>"),
    engine: st.pin("power", "<b></b><i></i>"),
    converter: st.pin("part", "<b>Torque converter</b><i></i>"),
    gears: st.pin("part", "<b></b><i>constant-mesh gearbox</i>"),
    hub: st.pin("part", `<b>${fmt(FINAL.ratio, 2)} to 1</b><i>planetary drive in each drum</i>`),
  };
  /** A place on the rear frame, or on the front one, where it is now. */
  const place = (into: THREE.Vector3, x: number, y: number, z: number, front = false) => {
    into.set(x, y, z);
    if (front) into.applyAxisAngle(THREE.Object3D.DEFAULT_UP, g("steer"));
    into.applyMatrix4(compactor!.group.matrix);
  };
  const pose = () => {
    // The engine's x, y and z are drawn as z, x and y.
    compactor!.group.matrix.set(g("r11"), g("r12"), g("r10"), g("y"), g("r21"), g("r22"), g("r20"), g("z"), g("r01"), g("r02"), g("r00"), g("x"), 0, 0, 0, 1);
    compactor!.group.matrixWorldNeedsUpdate = true;
    compactor!.set({ steer: g("steer"), rock: g("rock"), blade: -g("blade"), wheels: [g("rl"), g("rr"), g("fl"), g("fr")], crank: g("crank"), reverse: g("pass") % 2 === 1, idle: Math.abs(g("shaftTorque")) < 1 });
  };
  const say = (pin: { el: HTMLElement }, b: string, i?: string) => {
    $(pin.el, "b").textContent = b;
    if (i !== undefined) $(pin.el, "i").textContent = i;
  };
  const label = (p: NonNullable<typeof pins>, fresh: boolean) => {
    place(p.drum.at, -trackX, 2 * tipR - 0.1, axleZ, true);
    place(p.engine.at, -0.3, 3.05, -3.7);
    place(p.converter.at, -0.1, 1.95, -2.85);
    place(p.gears.at, -0.25, 1.75, -0.9);
    place(p.hub.at, -trackX - 0.7, axleY, axleZ, true);
    // The near track, a little behind the machine.
    const z = Math.min(9, Math.max(-9, g("x") + (g("pass") % 2 ? 1 : -1) * 5.2));
    const x = Math.max(NEAR, g("y") - trackX);
    p.waste.at.set(x, block!.at(x, z), z);
    if (!fresh) return;
    for (const k of ["converter", "gears", "hub"] as const) p[k].show = inside && wide;
    p.drum.show = p.waste.show = !inside;
    const done = g("pass") % plan.passes;
    say(p.drum, `${fmt(Math.round((g("loadFr") * LB) / 500) * 500)} lb`);
    say(p.waste, pounds(g(`density${g("lane")}` as "density0")), done ? `after ${done} ${done === 1 ? "pass" : "passes"}` : "first pass");
    say(p.engine, `${fmt(Math.round(g("engineRpm") / 10) * 10)} rpm`, `${fmt(Math.max(0, (g("engineTorque") * g("engineRpm")) / 7120.8))} hp from 18.1 liters`);
    say(p.converter, "Torque converter", `${fmt(Math.max(0, 100 * (1 - g("turbineRpm") / Math.max(1, g("engineRpm")))))}% slip`);
    say(p.gears, g("pass") % 2 ? "First reverse" : "First forward");
  };
  const gauges = () => {
    $(root, "[data-pass]").textContent = `Pass ${(g("pass") % plan.passes) + 1}`;
    $(root, "[data-when]").textContent = inside ? "at 1/25 speed" : `of ${plan.passes}, lane ${g("lane") + 1} of 3`;
    $(root, "[data-speed]").textContent = `${fmt(Math.abs(g("speed")) * 2.236936, 1)} mph`;
    $(root, "[data-fuel]").textContent = `${fmt(g("fuel") / 3.78541, 1)} gal/h`;
  };

  /* ---------- The strip: a section along the wheel track ---------- */
  const strip = $<HTMLCanvasElement>(root, "[data-section] canvas");
  let [sw, sh, sr] = [0, 0, 1];
  const paint = new THREE.Color();
  const section = () => {
    if (!m || !sw) return;
    const { nx, ny, cell, x0, y0 } = m.grid;
    const c = strip.getContext("2d")!;
    c.setTransform(sr, 0, 0, sr, 0, 0);
    c.clearRect(0, 0, sw, sh);
    const density = m.densities();
    const row = Math.min(ny - 1, Math.max(0, Math.round((g("y") - trackX - y0) / cell - 0.5)));
    // To one scale both ways, close enough to see the layer. A narrow window follows the machine.
    const scale = Math.max(sw / (nx * cell), 30);
    const span = sw / scale;
    const left = Math.min(-x0 - span, Math.max(x0, g("x") - span / 2));
    const foot = sh - 15;
    const level = under[row * nx + (nx >> 1)]!;
    const y = (h: number, x: number) => foot - (h - level - plan.grade * x) * scale;
    const step = cell * scale;
    for (let i = 0; i < nx; i++) {
      const x = x0 + (i + 0.5) * cell;
      const px = (x - left) * scale;
      if (px < -step || px > sw + step) continue;
      const k = row * nx + i;
      const [a, b] = [y(was[k]!, x), y(under[k]!, x)];
      c.fillStyle = heat(density[k]!, paint).getStyle();
      c.fillRect(px - step / 2, a, step + 0.6, Math.max(1, b - a));
    }
    // The drums on that track, turning as the engine turns them.
    c.strokeStyle = "rgb(255 207 58 / .95)";
    c.lineWidth = 1.6;
    for (const [ahead, turn] of [[axleZ, g("fr")], [-axleZ, g("rr")]] as const) {
      const x = g("x") + ahead * g("r00");
      const [cx, cy] = [(x - left) * scale, y(g("z") + ahead * g("r20") + axleY, x)];
      c.beginPath();
      c.arc(cx, cy, drumR * scale, 0, 7);
      for (let t = 0; t < 8; t++) {
        // From straight down, turning forward.
        const a = turn + (t * Math.PI) / 4;
        c.moveTo(cx + Math.sin(a) * drumR * scale, cy + Math.cos(a) * drumR * scale);
        c.lineTo(cx + Math.sin(a) * tipR * scale, cy + Math.cos(a) * tipR * scale);
      }
      c.stroke();
    }
  };
  fit(strip, (w, h, r) => {
    [sw, sh, sr] = [w, h, r];
    section();
  });

  /* ---------- The job on the ground ---------- */
  let since = 1;
  const show = (dt: number) => {
    // A figure that changes sixty times a second can't be read.
    since += dt;
    const fresh = since >= 0.25;
    if (fresh) {
      since = 0;
      gauges();
    }
    section();
    if (!st || !pins) return;
    pose();
    label(pins, fresh);
    st.light!.shadowAt(g("y"), g("z") + 1, g("x"), 9.5);
    // Asking the camera to move keeps the frames coming, so a scene at rest must not ask.
    if (rolling.on || !dt) st.look({ target: framing(1.6).target });
  };
  let job = 0;
  /** Lays a fresh lift and parks the machine on it, or picks the work up `ahead` seconds in. */
  const begin = async (ahead = 0) => {
    if (!engine) return;
    const mine = ++job;
    const next = engine.machine({ lift: plan.lift, grade: plan.grade, passes: plan.passes, cell: 0.1, seed: SEED });
    const [h, d] = [next.heights().slice(), next.densities().slice()];
    let from = performance.now();
    for (let t = 0; t < ahead; t += 0.1) {
      next.step(0.1);
      if (performance.now() - from < 12) continue;
      await pause();
      from = performance.now();
      if (mine !== job) return next.free();
    }
    m?.free();
    m = next;
    const { nx, ny, cell, x0 } = m.grid;
    under = Float32Array.from({ length: nx * ny }, (_, k) => plan.grade * (x0 + ((k % nx) + 0.5) * cell));
    lift = 0;
    if (st && !block) {
      block = makeLiftBlock(m.grid, { near: NEAR, seed: SEED, litter: wide ? 460 : 260 });
      st.scene.add(block.group);
    }
    block?.begin(plan.grade, h, d);
    block?.follow(m.heights(), m.densities());
    was = m.heights().slice();
    since = 1;
    show(0);
  };
  const tick = (dt: number) => {
    if (!m) return;
    if (block) block.heat.value += ((inside ? 1 : 0) - block.heat.value) * (reduced ? 1 : 1 - Math.exp(-dt * 5));
    if (!rolling.on) return show(dt);
    slow *= ((inside ? SLOW : 1) / slow) ** (1 - Math.exp(-dt * 6));
    try {
      m.step(dt * slow);
    } catch (error) {
      console.warn(error);
      return void begin();
    }
    if (g("lift") !== lift) {
      if (g("lift") >= LIFTS) return void begin();
      lift = g("lift");
      under = was;
      block?.raise(m.heights(), m.densities());
      was = m.heights().slice();
    } else {
      block?.follow(m.heights(), m.densities());
      was.set(m.heights());
    }
    show(dt);
  };
  const rolling = player(root, "the machine", { step: tick, scene: st });

  /* ---------- Controls ---------- */
  let queued = 0;
  /** A new layer or slope: the block changes under the slider, and the answer follows from the worker. */
  const soon = () => {
    queued ||= requestAnimationFrame(() => {
      queued = 0;
      void begin();
      ask();
    });
  };
  range(root, "lift", feet, (v) => ((plan.lift = v), soon()));
  range(root, "grade", rise, (v) => ((plan.grade = v), soon()));
  range(root, "tons", (v) => `${fmt(v)} tons`, (v) => ((plan.tons = v), tell()));
  range(root, "hours", (v) => `${fmt(v, v % 1 ? 1 : 0)} h`, (v) => ((plan.hours = v), tell()));
  seg(root, "passes", (v) => {
    plan.passes = Number(v);
    tell();
    void begin();
  });
  const eye = $<HTMLButtonElement>(root, '[data-toggle="inside"]');
  eye.hidden = !st;
  eye.addEventListener("click", () => {
    inside = !inside;
    eye.setAttribute("aria-pressed", String(inside));
    eye.textContent = inside ? "Close it up" : "Look inside the machine";
    compactor!.open(inside);
    since = 1;
    st!.look(framing(st!.size[0] / st!.size[1]));
    if (!reduced) rolling.play(true);
  });
  tell();
  await begin(HEAD_START);
  rolling.play(!reduced);
  ask();
  await st?.ready();
}
