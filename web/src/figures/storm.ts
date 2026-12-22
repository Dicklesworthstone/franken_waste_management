/**
 * A year of real rain over real ground. The surface is USGS elevation around the chosen landfill, the rain is NOAA's
 * daily record from the nearest gauge, and the 225 m cell is the visitor's to move, cover and equip. Every change runs
 * all 8,760 hours again in the engine; the scene and the calendar only draw what it answered.
 */
import * as THREE from "three";
import { load } from "../client/engine";
import { choose, chosen, follow, GROUND, picker, place } from "../client/sites";
import { bytes, CELL, GRID, restore, unpack, wettest } from "../twin";
import { $, $$, clamp, fit, fmt, glide, mix, player, range, reduced, rng, seg, smooth, took } from "./lib";
import { block, daylight, finer, sample, stage, type Pin } from "./stage";

const FINE = 3;
const SIDE = (GRID - 1) * FINE + 1;
/** Scene units across the window, and metres in one unit. */
const SPAN = 100;
const METRES = ((GRID - 1) * CELL) / SPAN;
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const LENGTHS = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
/** How far the search looks from the middle, and its step, in samples. */
const REACH = 24;
const EVERY = 2;

export const PLAN = {
  half: 4, east: 0, north: 0, divert: 75, open: 50, capped: 20, pump: 180, sump: 150, tank: 450, outlet: 80, trucks: 2,
  trigger: 60, outage: "outlet", start: -1, days: 4, concentration: 175, load: 8, moisture: 4,
};
/** What the page opens on: a small tank, and a treatment line that stays down for a week in the wettest spell. */
export const OPENING = { ...PLAN, tank: 300, days: 7 };
export interface Storm {
  hours: number;
  uphill_m2: number;
  uphill: number[];
  start: number;
  rain_mm: number;
  runon: number;
  treated: number;
  hauled: number;
  short: number;
  peak: number;
  first: number | null;
  trips: number;
  by_trucks: number[];
  tank_hourly: number[];
  daily: Record<"layer" | "runon" | "arrived" | "treated" | "hauled" | "short" | "sump", number[]>;
}
export const date = (day: number) => {
  let d = day;
  for (const [i, n] of LENGTHS.entries()) {
    if (d < n) return `${MONTHS[i]} ${d + 1}`;
    d -= n;
  }
  return "Dec 31";
};
/** The day the page opens a storm year on: a few before the one that matters. */
export const eve = (out: Storm) => Math.max(0, out.start - 9);
const hectares = (m2: number) => fmt(m2 / 10_000, m2 < 100_000 ? 1 : 0);
/** What a run means, in the words beside it. */
export function verdict(out: Storm, tank: number) {
  const dry = out.short < 0.5;
  const need = out.by_trucks.findIndex((v) => v < 0.5);
  return {
    tone: dry ? "yes" : "no",
    word: dry ? "Holds all year" : `${fmt(out.short)} m³ short`,
    why: dry
      ? out.peak > 0.5
        ? `The tank peaks at ${fmt((out.peak / Math.max(1, tank)) * 100)}% and nothing goes over.`
        : "The tank barely fills."
      : `Fills on ${date(Math.floor(out.first! / 24))}. ${need > 0 ? `${need} tanker ${need === 1 ? "slot" : "slots"} a day would hold it.` : "Trucks alone won’t hold it: move the cell, cover it or build a bigger tank."}`,
    uphill: `${hectares(out.uphill_m2)} ha`,
    runon: `${fmt(out.runon)} m³`,
    treated: `${fmt(out.treated)} m³`,
    trips: fmt(out.trips),
  } as const;
}
/** A spot the search tried: samples east and north, samples uphill, cubic metres short, and the tank's peak. */
type Spot = [east: number, north: number, uphill: number, short: number, peak: number];

export default async function (root: HTMLElement) {
  const [engine] = await Promise.all([load(), place(chosen())]);
  const plan = { ...OPENING };
  let z: number[] = [];
  let rain: number[] = [];
  let below: number[] = [];
  let out: Storm;
  let day = 0;
  /** Which samples of ground drain to the cell. */
  const inside = new Uint8Array(GRID * GRID);

  /* ---------- The calendar ---------- */
  const strip = $<HTMLCanvasElement>(root, "[data-strip] canvas");
  const scrub = $<HTMLInputElement>(root, "[data-strip] input");
  const says = { date: $(root, "[data-date]"), rain: $(root, "[data-rain]"), tank: $(root, "[data-tank]") };
  let [sw, sh, sr] = [0, 0, 1];
  const calendar = () => {
    if (!out || !sw) return;
    const g = strip.getContext("2d")!;
    g.setTransform(sr, 0, 0, sr, 0, 0);
    g.clearRect(0, 0, sw, sh);
    const foot = sh - 18;
    const half = foot * 0.42;
    const x = (d: number) => (d / 365) * sw;
    const wet = Math.max(...rain, 300);
    // The days the plant is down.
    g.fillStyle = "rgb(255 133 119 / .16)";
    if (plan.days) g.fillRect(x(out.start), 0, x(plan.days) + 1, foot);
    for (let d = 0; d < 365; d++) {
      g.fillStyle = d <= day ? "#6cc8f7" : "rgb(108 200 247 / .36)";
      const h = (rain[d]! / wet) * half;
      if (h > 0.3) g.fillRect(x(d), 0, Math.max(1, sw / 365 - 0.4), h);
    }
    const y = (v: number) => foot - (v / Math.max(plan.tank, 1)) * (foot - half - 8);
    g.strokeStyle = "rgb(255 255 255 / .28)";
    g.setLineDash([3, 4]);
    g.beginPath();
    g.moveTo(0, y(plan.tank));
    g.lineTo(sw, y(plan.tank));
    g.stroke();
    g.setLineDash([]);
    for (const [to, fill, line] of [[365, "rgb(212 245 60 / .1)", "rgb(212 245 60 / .45)"], [day + 1, "rgb(212 245 60 / .28)", "#d4f53c"]] as const) {
      g.save();
      g.beginPath();
      g.rect(0, 0, x(to), sh);
      g.clip();
      g.beginPath();
      g.moveTo(0, foot);
      const n = out.tank_hourly.length;
      const step = Math.max(1, Math.floor(n / (sw * 2)));
      for (let h = 0; h < n; h += step) g.lineTo((h / n) * sw, y(out.tank_hourly[h]!));
      g.strokeStyle = line;
      g.lineWidth = 1.3;
      g.stroke();
      g.lineTo(sw, foot);
      g.fillStyle = fill;
      g.fill();
      g.restore();
    }
    for (let d = 0; d < 365; d++)
      if (out.daily.short[d]! > 0.05) {
        g.fillStyle = "#ff6b5c";
        g.fillRect(x(d) - 0.5, y(plan.tank) - 5, Math.max(2.5, sw / 365), 10);
      }
    g.fillStyle = "rgb(255 255 255 / .62)";
    g.font = '500 11px "JetBrains Mono", monospace';
    let from = 0;
    for (const [i, n] of LENGTHS.entries()) {
      if (sw > 560 || i % 3 === 0) g.fillText(MONTHS[i]!, x(from) + 1, sh - 3);
      from += n;
    }
    g.fillStyle = "#fff";
    g.fillRect(x(day + 0.5) - 1, 0, 2, foot);
  };
  fit(strip, (w, h, r) => {
    [sw, sh, sr] = [w, h, r];
    calendar();
  });
  const today = () => {
    const d = Math.min(364, Math.floor(day));
    says.date.textContent = date(d);
    says.rain.textContent = `${fmt(rain[d]! / 10, 1)} mm`;
    says.tank.textContent = `${fmt(out.tank_hourly[Math.min(8759, Math.floor(day * 24))]!)} m³`;
    scrub.value = String(d);
    scrub.setAttribute("aria-valuetext", `${date(d)}: ${fmt(rain[d]! / 10, 1)} mm of rain, ${says.tank.textContent} in the tank`);
  };

  /* ---------- The run ---------- */
  const tone = $(root, "[data-outcome]");
  const put = (name: string, text: string) => ($(root, `[data-n="${name}"]`).textContent = text);
  const run = () => {
    const from = performance.now();
    out = engine.twin<Storm>("storm", { z, rain, plan, drain: null });
    const ms = performance.now() - from;
    inside.fill(0);
    for (const i of out.uphill) inside[i] = 1;
    const v = verdict(out, plan.tank);
    tone.dataset.tone = v.tone;
    $(tone, "[data-word]").textContent = v.word;
    $(tone, "[data-why]").textContent = v.why;
    for (const name of ["uphill", "runon", "trips", "treated"] as const) put(name, v[name]);
    $(root, "[data-ms]").textContent = `${fmt(out.hours)} hours in ${took(ms)}`;
    for (const [i, b] of $$(root, "[data-slots] i").entries()) {
      b.style.setProperty("--h", `${clamp((out.by_trucks[i]! / Math.max(1, out.by_trucks[0]!)) * 100, 0, 100)}%`);
      b.classList.toggle("on", i === plan.trucks);
      b.classList.toggle("dry", out.by_trucks[i]! < 0.5);
    }
    calendar();
    today();
    redraw();
  };
  let queued = 0;
  const soon = () =>
    (queued ||= requestAnimationFrame(() => {
      queued = 0;
      run();
    }));

  /* ---------- The scene ---------- */
  const st = stage(root, {
    fov: 27,
    sway: 7,
    shadows: true,
    exposure: 1.18,
    view: (aspect, width) =>
      width >= 1000
        ? { az: 34, el: 33, back: 232 / clamp(aspect / 1.6, 0.8, 1.2), target: [0, 1, 0], shift: [width < 1300 ? 0.075 : 0.03, -0.035] }
        : { az: 30, el: 38, back: 264 / clamp(aspect, 0.72, 1.4), target: [0, 0, 0] },
    tick: (dt, clock) => tick(dt, clock),
    tired: () => year.play(false),
  });
  let tick = (_dt: number, _clock: number) => {};
  let redraw = () => {};
  let rebuild = () => {};
  /** The search, on the ground: the spots tried so far, the best of them, and none of it. */
  let chart = (_tried: Spot[]) => {};
  let flag = (_best: Spot) => {};
  let wipe = () => {};
  const year = player(root, "the year", {
    /** Quickly through the quiet months, slower through the days that matter, and around again. */
    step(dt) {
      if (!out) return;
      const near = day > out.start - 3 && day < out.start + plan.days + 4;
      day += dt * (near ? 4 : 15);
      if (day >= 365) day = 0;
      today();
      calendar();
    },
    scene: st,
  });

  if (st) {
    const { scene } = st;
    const { sun } = daylight(scene, { sun: [-70, 74, 26], power: 3, sky: "#a9c9dd", earth: "#2a2416", fill: 0.85, reach: 82 });
    const ground = block(SIDE, SPAN);
    /** What drains to the cell, as a texture over the ground, and the result of trying every spot. */
    const reach = new THREE.DataTexture(new Uint8Array(GRID * GRID * 4), GRID, GRID);
    const heatSide = (REACH * 2) / EVERY + 1;
    const heat = new THREE.DataTexture(new Uint8Array(heatSide * heatSide * 4), heatSide, heatSide);
    for (const t of [reach, heat]) {
      t.magFilter = t.minFilter = THREE.LinearFilter;
      t.needsUpdate = true;
    }
    const look = { reach: { value: reach }, heat: { value: heat }, hot: { value: 0 }, wet: { value: 0 }, step: { value: 1 }, low: { value: 0 }, tall: { value: 1 } };
    const soil = new THREE.MeshStandardMaterial({ roughness: 0.95, metalness: 0 });
    soil.onBeforeCompile = (s) => {
      Object.assign(s.uniforms, { uReach: look.reach, uHeat: look.heat, uHot: look.hot, uWet: look.wet, uStep: look.step, uLow: look.low, uTall: look.tall });
      s.vertexShader = s.vertexShader
        .replace("#include <common>", "#include <common>\nvarying vec3 vAt; varying vec3 vUpward; varying vec2 vMap;")
        .replace("#include <begin_vertex>", "#include <begin_vertex>\nvAt = position; vUpward = normal; vMap = uv;");
      s.fragmentShader = s.fragmentShader
        .replace(
          "#include <common>",
          `#include <common>
varying vec3 vAt; varying vec3 vUpward; varying vec2 vMap;
uniform sampler2D uReach; uniform sampler2D uHeat; uniform float uHot; uniform float uWet; uniform float uStep; uniform float uLow; uniform float uTall;
float hash(vec2 p){return fract(sin(dot(p,vec2(41.3,289.1)))*43758.5453);}
float noise(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+vec2(1,1)),f.x),f.y);}`,
        )
        .replace(
          "#include <color_fragment>",
          `#include <color_fragment>
float steep = 1. - clamp(normalize(vUpward).y, 0., 1.);
float up = clamp((vAt.y - uLow) / uTall, 0., 1.);
float n = noise(vAt.xz * .55) * .6 + noise(vAt.xz * 2.1) * .4;
vec3 low = vec3(.125,.185,.085), high = vec3(.40,.36,.215), rock = vec3(.33,.285,.21);
vec3 c = mix(low, high, smoothstep(.1, .95, up + (n - .5) * .35));
c = mix(c, rock, smoothstep(.05, .3, steep));
c *= .78 + n * .42;
float line = abs(fract(vAt.y / uStep - .5) - .5) * uStep / max(fwidth(vAt.y), 1e-4);
c = mix(c, vec3(.78,.84,.52), (1. - smoothstep(.0, 1.3, line)) * .2);
vec4 r = texture2D(uReach, vMap);
c = mix(c, mix(vec3(.05,.33,.52), vec3(.16,.72,.98), r.g), r.r * (.5 + .22 * uWet));
vec4 h = texture2D(uHeat, (vMap - .5) * ${(64 / (REACH * 2 + EVERY)).toFixed(4)} + .5);
vec2 b = abs(vMap - .5) * ${(64 / (REACH * 2 + EVERY)).toFixed(4)};
c = mix(c, h.rgb, uHot * h.a * step(max(b.x, b.y), .5) * .8);
diffuseColor.rgb = c;`,
        )
        .replace("#include <roughnessmap_fragment>", "#include <roughnessmap_fragment>\nroughnessFactor = mix(roughnessFactor, .42, uWet * .8);");
    };
    const top = new THREE.Mesh(ground.top, soil);
    top.receiveShadow = top.castShadow = true;
    const beds = new THREE.MeshStandardMaterial({ roughness: 1 });
    beds.onBeforeCompile = (s) => {
      s.vertexShader = s.vertexShader.replace("#include <common>", "#include <common>\nvarying vec3 vAt;").replace("#include <begin_vertex>", "#include <begin_vertex>\nvAt = position;");
      s.fragmentShader = s.fragmentShader
        .replace("#include <common>", "#include <common>\nvarying vec3 vAt;")
        .replace(
          "#include <color_fragment>",
          `#include <color_fragment>
float wave = vAt.y + sin(vAt.x * .09 + vAt.z * .07) * .7;
float band = fract(wave / 3.1);
diffuseColor.rgb = mix(vec3(.17,.125,.075), vec3(.30,.225,.135), smoothstep(.15,.5,band) * (1. - smoothstep(.72,1.,band))) * (1. + .05 * vAt.y / 6.);`,
        );
    };
    const sides = new THREE.Mesh(ground.wall, beds);
    scene.add(top, sides);

    /* The cell: a mound of waste that takes its colours from how much is open, covered and capped. */
    const N = 24;
    const mound = new THREE.PlaneGeometry(1, 1, N, N).rotateX(-Math.PI / 2);
    mound.setAttribute("color", new THREE.Float32BufferAttribute(new Float32Array((N + 1) ** 2 * 3), 3));
    const cell = new THREE.Mesh(mound, new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.9 }));
    cell.castShadow = cell.receiveShadow = true;
    const edge = new THREE.LineLoop(new THREE.BufferGeometry(), new THREE.LineBasicMaterial({ color: "#eaff7a" }));
    scene.add(cell, edge);

    /* Water: the drainage network, drops moving down it, and rain. */
    const net = new THREE.LineSegments(new THREE.BufferGeometry(), new THREE.LineBasicMaterial({ color: "#7fd6ff", transparent: true, opacity: 0.32, blending: THREE.AdditiveBlending, depthWrite: false }));
    const DROPS = 1100;
    const drops = new THREE.BufferGeometry().setAttribute("position", new THREE.Float32BufferAttribute(new Float32Array(DROPS * 3), 3));
    const beads = new THREE.Points(drops, new THREE.PointsMaterial({ color: "#c9f0ff", size: 0.95, map: dot(), transparent: true, depthWrite: false, blending: THREE.AdditiveBlending }));
    beads.frustumCulled = false;
    const STREAKS = 1500;
    const falling = new THREE.BufferGeometry().setAttribute("position", new THREE.Float32BufferAttribute(new Float32Array(STREAKS * 6), 3));
    const shower = new THREE.LineSegments(falling, new THREE.LineBasicMaterial({ color: "#a8dcff", transparent: true, opacity: 0, depthWrite: false }));
    shower.frustumCulled = false;
    scene.add(net, beads, shower);
    const roll = rng(7);
    const at = Array.from({ length: DROPS }, () => ({ i: -1, p: roll() }));
    const streak = Array.from({ length: STREAKS }, () => ({ x: (roll() - 0.5) * SPAN, z: (roll() - 0.5) * SPAN, y: roll() * 46, v: 60 + roll() * 40 }));

    /* The tank, drawn large enough to read, and a tanker. */
    const tank = new THREE.Group();
    const shell = new THREE.Mesh(new THREE.CylinderGeometry(2.1, 2.1, 5, 40, 1, true), new THREE.MeshStandardMaterial({ color: "#dff2ff", transparent: true, opacity: 0.2, roughness: 0.15, side: THREE.DoubleSide, depthWrite: false }));
    shell.position.y = 2.5;
    const fillUp = new THREE.Mesh(new THREE.CylinderGeometry(1.95, 1.95, 1, 40).translate(0, 0.5, 0), new THREE.MeshStandardMaterial({ color: "#d4f53c", emissive: "#a8c81c", emissiveIntensity: 0.55, roughness: 0.3 }));
    const hoops = [0, 5].map((y) => {
      const h = new THREE.Mesh(new THREE.TorusGeometry(2.1, 0.09, 8, 48).rotateX(Math.PI / 2), new THREE.MeshStandardMaterial({ color: "#eef7ea", roughness: 0.4 }));
      h.position.y = y;
      return h;
    });
    tank.add(shell, fillUp, ...hoops);
    const truck = new THREE.Group();
    const steel = new THREE.MeshStandardMaterial({ color: "#eef2f0", metalness: 0.5, roughness: 0.3 });
    const barrel = new THREE.Mesh(new THREE.CylinderGeometry(0.62, 0.62, 2.8, 20).rotateZ(Math.PI / 2), steel);
    barrel.position.set(-0.4, 1.05, 0);
    const cab = new THREE.Mesh(new THREE.BoxGeometry(0.95, 1.25, 1.2), new THREE.MeshStandardMaterial({ color: "#ffb454", roughness: 0.45 }));
    cab.position.set(1.65, 0.9, 0);
    const deck = new THREE.Mesh(new THREE.BoxGeometry(4, 0.22, 1.15), new THREE.MeshStandardMaterial({ color: "#1c1f19" }));
    deck.position.y = 0.36;
    truck.add(barrel, cab, deck);
    for (const o of [barrel, cab, fillUp]) o.castShadow = true;
    truck.visible = false;
    scene.add(tank, truck);

    const pins: Record<"cell" | "tank" | "land" | "best", Pin> = {
      cell: st.pin("offer", "<b>Drag the cell</b><i></i>"),
      tank: st.pin("tank", "<b>Leachate tank</b><i></i>"),
      land: st.pin("land", "<b></b><i>drains to the cell</i>"),
      best: st.pin("best", "<b>Driest spot</b><i></i>"),
    };
    pins.best.show = false;

    let fine = new Float32Array(0);
    let scale = 1;
    const y = (x: number, zz: number) => sample(fine, SIDE, (x / SPAN + 0.5) * (SIDE - 1), (zz / SPAN + 0.5) * (SIDE - 1));
    /** Scene position of a sample. */
    const spot = (i: number): [number, number] => [((i % GRID) / (GRID - 1) - 0.5) * SPAN, (Math.floor(i / GRID) / (GRID - 1) - 0.5) * SPAN];

    rebuild = () => {
      const low = Math.min(...z);
      const relief = (Math.max(...z) - low) / 10 / METRES;
      scale = clamp(15 / relief, 1, 4.5);
      fine = finer(z, GRID, FINE).z.map((v) => ((v - low) / 10 / METRES) * scale - (relief * scale) / 2);
      ground.set(fine, -(relief * scale) / 2 - 7);
      look.low.value = -(relief * scale) / 2;
      look.tall.value = relief * scale;
      // Contours every 5, 10 or 20 metres, whichever leaves a readable number.
      const every = [2, 5, 10, 20].find((m) => relief * METRES < m * 14) ?? 20;
      look.step.value = (every / METRES) * scale;
      for (const a of at) a.i = -1;
    };

    const dig = () => {
      const w = ((plan.half * 2 + 1) * CELL) / METRES;
      const [cx, cz] = [(plan.east * CELL) / METRES, (-plan.north * CELL) / METRES];
      const pos = mound.attributes.position as THREE.BufferAttribute;
      const col = mound.attributes.color as THREE.BufferAttribute;
      const [waste, cover, cap] = [new THREE.Color("#8d6f45"), new THREE.Color("#c69a5a"), new THREE.Color("#5f8f43")];
      const speck = rng(3);
      const c = new THREE.Color();
      for (let j = 0; j <= N; j++)
        for (let i = 0; i <= N; i++) {
          const [u, v] = [i / N, j / N];
          const x = cx + (u - 0.5) * w;
          const zz = cz + (v - 0.5) * w;
          const rim = Math.min(u, v, 1 - u, 1 - v);
          pos.setXYZ(j * (N + 1) + i, x, y(clamp(x, -50, 50), clamp(zz, -50, 50)) + 0.12 + 3 * smooth(rim / 0.27), zz);
          const s = u * 100;
          c.copy(s < plan.capped ? cap : s < 100 - plan.open ? cover : waste);
          if (s >= 100 - plan.open) c.offsetHSL((speck() - 0.5) * 0.08, (speck() - 0.5) * 0.2, (speck() - 0.5) * 0.16);
          else c.offsetHSL(0, 0, (speck() - 0.5) * 0.05);
          col.setXYZ(j * (N + 1) + i, c.r, c.g, c.b);
        }
      pos.needsUpdate = col.needsUpdate = true;
      mound.computeVertexNormals();
      mound.computeBoundingSphere();
      const line: THREE.Vector3[] = [];
      for (const [a, b, da, db] of [[-0.5, -0.5, 1, 0], [0.5, -0.5, 0, 1], [0.5, 0.5, -1, 0], [-0.5, 0.5, 0, -1]] as const)
        for (let i = 0; i < 12; i++) {
          const x = cx + (a + (da * i) / 12) * w;
          const zz = cz + (b + (db * i) / 12) * w;
          line.push(new THREE.Vector3(x, y(clamp(x, -50, 50), clamp(zz, -50, 50)) + 0.35, zz));
        }
      edge.geometry.setFromPoints(line);
      pins.cell.at.set(cx, y(cx, cz) + 3.2, cz);
      // The tank stands off the corner with the most room around it.
      const [sx, sz] = [cx > 18 ? -1 : 1, cz > 18 ? -1 : 1];
      const [tx, tz] = [clamp(cx + sx * (w / 2 + 4.5), -46, 46), clamp(cz + sz * (w / 2 + 1), -46, 46)];
      tank.position.set(tx, y(tx, tz), tz);
      // Its label opens away from the cell.
      pins.tank.el.classList.toggle("left", sx < 0);
      pins.tank.at.set(tx, tank.position.y + 5.2, tz);
    };

    redraw = () => {
      dig();
      const tint = reach.image.data as Uint8Array;
      tint.fill(0);
      // How many samples pass through each one, so that the channels show.
      const through = new Float32Array(GRID * GRID).fill(1);
      for (let n = out.uphill.length - 1; n >= 0; n--) {
        const i = out.uphill[n]!;
        if (below[i]! >= 0) through[below[i]!]! += through[i]!;
      }
      const most = Math.log(Math.max(8, ...out.uphill.map((i) => through[i]!)));
      const seg: number[] = [];
      let [mx, mz] = [0, 0];
      for (const i of out.uphill) {
        const g = Math.log(through[i]!) / most;
        tint.set([255, Math.round(g * 255), 0, 255], i * 4);
        const [x1, z1] = spot(i);
        mx += x1;
        mz += z1;
        if (through[i]! > 2 && below[i]! >= 0) {
          const [x2, z2] = spot(below[i]!);
          seg.push(x1, y(x1, z1) + 0.16, z1, x2, y(x2, z2) + 0.16, z2);
        }
      }
      reach.needsUpdate = true;
      net.geometry.setAttribute("position", new THREE.Float32BufferAttribute(seg, 3));
      const n = out.uphill.length;
      pins.land.show = n > 60;
      if (n > 60) {
        [mx, mz] = [mx / n, mz / n];
        pins.land.at.set(mx, y(mx, mz) + 0.4, mz);
        $(pins.land.el, "b").textContent = `${hectares(out.uphill_m2)} hectares`;
      }
      st.poke();
    };

    /* Drag the cell; anywhere else, the ground turns. */
    let grab = false;
    /** From the cell's centre to where it was picked up, in pixels, so that it doesn't jump to the pointer. */
    const grip = { x: 0, y: 0 };
    const middle = new THREE.Vector3();
    const centre = () => {
      const box = st.canvas.getBoundingClientRect();
      middle.copy(pins.cell.at).setY(pins.cell.at.y - 3.2).project(st.camera);
      return { x: box.left + ((middle.x + 1) / 2) * box.width, y: box.top + ((1 - middle.y) / 2) * box.height };
    };
    const under = (x: number, y: number) => st.ray({ clientX: x, clientY: y }).intersectObject(top, false)[0]?.point;
    /** The cell, its label, or anywhere a fingertip would cover the cell. */
    const holds = (event: PointerEvent) => {
      if (st.ray(event).intersectObject(cell, false).length) return true;
      const at = centre();
      if (event.pointerType !== "mouse" && Math.hypot(event.clientX - at.x, event.clientY - at.y) < 26) return true;
      if (!pins.cell.show) return false;
      const tag = $(pins.cell.el, "span").getBoundingClientRect();
      return event.clientX > tag.left && event.clientX < tag.right && event.clientY > tag.top && event.clientY < tag.bottom;
    };
    st.canvas.addEventListener(
      "pointerdown",
      (event) => {
        if (event.button || !event.isPrimary || !holds(event)) return;
        grab = st.hold = true;
        const at = centre();
        [grip.x, grip.y] = [event.clientX - at.x, event.clientY - at.y];
        st.canvas.setPointerCapture(event.pointerId);
        root.dataset.grab = "";
        clear();
      },
      { capture: true },
    );
    // A finger on the cell moves the cell. Anywhere else it scrolls the page.
    st.canvas.addEventListener("touchmove", (event) => grab && event.preventDefault(), { passive: false });
    st.canvas.addEventListener("pointermove", (event) => {
      if (!event.isPrimary) return;
      if (!grab) {
        if (event.pointerType === "mouse" && !event.buttons) st.canvas.style.cursor = holds(event) ? "grab" : "";
        return;
      }
      const p = under(event.clientX - grip.x, event.clientY - grip.y);
      if (!p) return;
      const lim = 31 - plan.half;
      move(clamp(Math.round((p.x * METRES) / CELL), -Math.min(24, lim), Math.min(24, lim)), clamp(Math.round((-p.z * METRES) / CELL), -Math.min(24, lim), Math.min(24, lim)));
    });
    for (const over of ["pointerup", "pointercancel"] as const)
      st.canvas.addEventListener(over, (event) => {
        if (!event.isPrimary) return;
        grab = st.hold = false;
        delete root.dataset.grab;
      });

    /* What trying every spot shows. */
    const [worst, fair, good] = ["#ff5a4d", "#ffd23f", "#2fd3a6"].map((v) => new THREE.Color(v)) as [THREE.Color, THREE.Color, THREE.Color];
    chart = (tried) => {
      const pic = heat.image.data as Uint8Array;
      const c = new THREE.Color();
      const most = Math.max(200, ...tried.map((s) => s[3]));
      pic.fill(0);
      for (const [e, n, , short] of tried) {
        const f = Math.sqrt(short / most);
        if (f < 0.5) c.lerpColors(good, fair, f * 2);
        else c.lerpColors(fair, worst, f * 2 - 1);
        c.convertLinearToSRGB();
        pic.set([c.r * 255, c.g * 255, c.b * 255, 255], (((REACH - n) / EVERY) * heatSide + (e + REACH) / EVERY) * 4);
      }
      heat.needsUpdate = true;
      look.hot.value = 1;
      st.poke();
    };
    flag = ([east, north, , short]) => {
      const [bx, bz] = [(east * CELL) / METRES, (-north * CELL) / METRES];
      pins.best.at.set(bx, y(bx, bz) + 0.4, bz);
      $(pins.best.el, "i").textContent = short < 0.5 ? "holds all year" : `${fmt(short)} m³ short`;
      pins.best.show = true;
      pins.cell.show = false;
      st.poke();
    };
    wipe = () => {
      look.hot.value = 0;
      pins.best.show = false;
      pins.cell.show = true;
      st.poke();
    };

    /* Every frame. */
    let trucked = 0;
    let fillShown = 0;
    tick = (dt, clock) => {
      if (!out) return;
      if (year.on) year.step(dt);
      const d = Math.min(364, Math.floor(day));
      const mm = rain[d]! / 10;
      const wet = clamp(mm / 28, 0, 1);
      look.wet.value += (clamp(mm / 14, 0, 1) - look.wet.value) * glide(dt, 5);
      sun.intensity = mix(3, 1.35, look.wet.value);

      // Rain, as thick as the day was wet.
      const m = shower.material as THREE.LineBasicMaterial;
      m.opacity += ((mm > 0.2 ? 0.16 + wet * 0.42 : 0) - m.opacity) * glide(dt, 8);
      shower.visible = m.opacity > 0.01;
      if (shower.visible) {
        const f = falling.attributes.position as THREE.BufferAttribute;
        const count = Math.round(STREAKS * clamp(0.16 + wet, 0, 1));
        for (let i = 0; i < count; i++) {
          const s = streak[i]!;
          s.y -= s.v * dt;
          if (s.y < -4) s.y += 48;
          f.setXYZ(i * 2, s.x, s.y, s.z);
          f.setXYZ(i * 2 + 1, s.x + 0.12, s.y + 1.5, s.z);
        }
        falling.setDrawRange(0, count * 2);
        f.needsUpdate = true;
      }

      // Drops run down the real drainage paths, and stop at the cell.
      const p = drops.attributes.position as THREE.BufferAttribute;
      const up = out.uphill;
      const live = up.length ? Math.round(DROPS * clamp(up.length / 500, 0.12, 1) * clamp(0.1 + look.wet.value, 0, 1)) : 0;
      for (let i = 0; i < live; i++) {
        const a = at[i]!;
        a.p += dt * 7.5;
        while (a.i < 0 || a.p >= 1) {
          if (a.i < 0 || below[a.i]! < 0 || !inside[a.i] || roll() < 0.02) {
            a.i = up[Math.floor(roll() * up.length)]!;
            a.p = roll();
          } else {
            a.i = below[a.i]!;
            a.p -= 1;
            if (!inside[a.i]) a.i = -1;
          }
        }
        const [x1, z1] = spot(a.i);
        const [x2, z2] = below[a.i]! >= 0 ? spot(below[a.i]!) : [x1, z1];
        const [x, zz] = [mix(x1, x2, a.p), mix(z1, z2, a.p)];
        p.setXYZ(i, x, y(x, zz) + 0.4, zz);
      }
      drops.setDrawRange(0, live);
      p.needsUpdate = true;
      (net.material as THREE.LineBasicMaterial).opacity = 0.14 + 0.4 * look.wet.value;

      // The tank and its tankers.
      const held = out.tank_hourly[Math.min(8759, Math.floor(day * 24))]! / Math.max(1, plan.tank);
      fillShown += (held - fillShown) * glide(dt, 10);
      fillUp.scale.y = Math.max(0.001, fillShown * 4.9);
      const over = out.daily.short[d]! > 0.05;
      const paint = fillUp.material as THREE.MeshStandardMaterial;
      paint.color.set(over ? "#ff5a4d" : fillShown > 0.6 ? "#ffb454" : "#d4f53c");
      paint.emissive.set(over ? "#c22a1f" : fillShown > 0.6 ? "#a8640f" : "#a8c81c");
      $(pins.tank.el, "i").textContent = over ? `over by ${fmt(out.daily.short[d]!)} m³ today` : `${fmt(held * plan.tank)} of ${fmt(plan.tank)} m³`;
      pins.tank.el.dataset.tone = over ? "no" : "yes";
      $(pins.cell.el, "i").textContent = `${plan.open}% open face`;
      const hauls = out.daily.hauled[d]! > 0;
      trucked += dt * (hauls ? 0.42 : 0);
      truck.visible = hauls;
      if (hauls) {
        const t = trucked % 1;
        const leave = Math.sign(tank.position.x || 1);
        const x = mix(tank.position.x + 3 * leave, 50 * leave, t);
        truck.position.set(x, y(clamp(x, -50, 50), tank.position.z) + 0.05, tank.position.z);
        truck.rotation.y = leave > 0 ? 0 : Math.PI;
      }
      if (look.hot.value) look.hot.value = 0.92 + 0.08 * Math.sin(clock * 2.4);
    };
  }

  /* ---------- Controls ---------- */
  const sweep = $<HTMLButtonElement>(root, "[data-sweep]");
  const swept = $(root, "[data-swept]");
  let search = 0;
  /** Ends a search, and takes down what it showed: any other change makes it out of date. */
  const clear = () => {
    search++;
    sweep.removeAttribute("aria-busy");
    swept.textContent = "";
    wipe();
  };
  range(root, "open", (v) => `${v}% open`, (v) => {
    plan.open = v;
    plan.capped = Math.round((100 - v) * 0.4);
    clear();
    soon();
  });
  range(root, "divert", (v) => `${v}%`, (v) => ((plan.divert = v), clear(), soon()));
  range(root, "tank", (v) => `${fmt(v)} m³`, (v) => ((plan.tank = v), clear(), soon()));
  range(root, "days", (v) => (v ? `${v} ${v === 1 ? "day" : "days"}` : "none"), (v) => ((plan.days = v), clear(), soon()));
  const slots = seg(root, "trucks", (v) => ((plan.trucks = Number(v)), clear(), soon()));
  scrub.addEventListener("input", () => {
    year.play(false);
    day = Number(scrub.value);
    today();
    calendar();
    st?.poke();
  });
  const move = (east: number, north: number, quiet = false) => {
    if (east === plan.east && north === plan.north) return;
    if (!quiet) clear();
    plan.east = east;
    plan.north = north;
    soon();
  };
  $(root, "[data-pad]").addEventListener("click", (event) => {
    const b = (event.target as Element).closest<HTMLElement>("[data-by]");
    if (!b) return;
    const [e, n] = b.dataset.by!.split(",").map(Number) as [number, number];
    move(clamp(plan.east + e * 2, -24, 24), clamp(plan.north + n * 2, -24, 24));
  });
  sweep.addEventListener("click", async () => {
    if (sweep.hasAttribute("aria-busy")) return;
    clear();
    const mine = search;
    sweep.setAttribute("aria-busy", "true");
    const steps = Array.from({ length: (REACH * 2) / EVERY + 1 }, (_, i) => -REACH + i * EVERY);
    const tried: Spot[] = [];
    let spent = 0;
    let years = 0;
    for (let k = 0; k < steps.length; k += 2) {
      const north = steps.slice(k, k + 2).map((v) => -v);
      const from = performance.now();
      const r = engine.twin("sweep", { z, rain, plan, north, east: steps });
      spent += performance.now() - from;
      years += r.years;
      tried.push(...r.spots);
      chart(tried);
      swept.textContent = `${fmt(years)} years simulated in ${(spent / 1000).toFixed(2)} s`;
      await new Promise((done) => setTimeout(done, 0));
      if (search !== mine) return;
    }
    sweep.removeAttribute("aria-busy");
    const best = tried.reduce((a, b) => (b[3] < a[3] || (b[3] === a[3] && b[4] < a[4]) ? b : a));
    flag(best);
    // Walk the cell there, a sample at a time, simulating the year at each step.
    const [e0, n0] = [plan.east, plan.north];
    for (let t = reduced ? 24 : 1; t <= 24; t++) {
      await new Promise((done) => setTimeout(done, 34));
      if (search !== mine) return;
      move(Math.round(e0 + (best[0] - e0) * smooth(t / 24)), Math.round(n0 + (best[1] - n0) * smooth(t / 24)), true);
    }
  });

  const box = picker($(root, "[data-picker]"), GROUND, choose);
  year.play(!reduced);
  await follow((p) => {
    if (!p.ground) return;
    z = restore(unpack(bytes(p.ground.z)), GRID).map((v) => v + p.ground!.low);
    rain = unpack(bytes(p.ground.rain));
    below = engine.twin("terrain", { z }).below;
    Object.assign(plan, wettest(z, below));
    box.show(p);
    $(root, "[data-site]").textContent = `Ground: USGS, 1.6 km around ${p.name}, ${p.state}. Rain: NOAA gauge ${p.ground.gauge}, 2025.`;
    clear();
    rebuild();
    slots.set(String(plan.trucks));
    run();
    day = eve(out);
    today();
    calendar();
  });
  await st?.first;
}

function dot() {
  const c = document.createElement("canvas");
  c.width = c.height = 32;
  const g = c.getContext("2d")!;
  const f = g.createRadialGradient(16, 16, 0, 16, 16, 16);
  f.addColorStop(0, "#fff");
  f.addColorStop(0.4, "rgb(255 255 255 / .7)");
  f.addColorStop(1, "rgb(255 255 255 / 0)");
  g.fillStyle = f;
  g.fillRect(0, 0, 32, 32);
  return new THREE.CanvasTexture(c);
}
