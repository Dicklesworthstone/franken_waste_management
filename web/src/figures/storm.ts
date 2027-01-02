/**
 * A year of real rain over real ground. The surface is USGS elevation around the chosen landfill, the rain is NOAA's
 * daily record from the nearest gauge with a whole year, or else from its nClimGrid-Daily cell over the landfill, or
 * outside that grid from NASA's 1 km Daymet cell, and the 225 m cell is the visitor's to move, cover and equip.
 * Every change runs all of the year's hours again in the engine (8,760, or 8,784 in 2024); the scene and the calendar
 * only draw what it answered.
 */
import * as THREE from "three";
import { load } from "../client/engine";
import { choose, chosen, follow, GROUND, picker, place } from "../client/sites";
import { farCompactor } from "../models/compactor";
import { rows, settle } from "../models/crawl";
import { fusing } from "../models/fuse";
import { courses, dropsPerCubicMetre, heightAt, holdCredit, makeGround, NOISE, putCredit, slope, strips, veil } from "../models/ground";
import { makeForest, prepareTrees } from "../models/trees";
import { Noise3 } from "../models/kit";
import { nearby, smoothNormals } from "../models/maths";
import { RACK, racking, TANK, tanking, type LeachateTank, type LoadingRack } from "../models/leachate";
import { CLEAR, OVERCAST } from "../models/light";
import { compiled } from "../models/shaders";
import { rigging, type Rig } from "../models/truck";
import { slowly } from "../models/slowly";
import { prepareWaste, wasteMaterial } from "../models/waste";
import { ACROSS, bytes, CELL, FINE, footing, GRID, rainSource, restore, touching, unpack, wettest, type Place } from "../twin";
import { $, $$, clamp, fit, fmt, glide, grown, mix, player, range, reduced, rises, rng, seg, smooth, took } from "./lib";
import { finer, stage, type Pin, type View } from "./stage";

/** The wind that slants the rain and rocks the trees. */
const WIND = { speed: 6.5, toward: [0.954, 0.3] } as const;
/** Scene units across the window, and metres in one unit. */
const SPAN = 100;
const METRES = ((GRID - 1) * CELL) / SPAN;
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/** Days in each month of a year of rain. A year of 366 days is 2024, a leap year. */
const lengths = (days: number) => [31, days === 366 ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
/** Metres: how high each lift of waste is and how far in from the cell's edge the first begins; and the share of its run that is bench. */
const LIFT = { high: 4.2, from: 20, bench: 0.3 } as const;
/** How far the search looks from the middle, and its step, in samples. */
const REACH = 24;
const EVERY = 2;

export const PLAN = {
  half: 4, east: 0, north: 0, divert: 75, open: 50, capped: 20, pump: 180, sump: 150, tank: 450, outlet: 80, trucks: 2,
  trigger: 60, outage: "outlet", start: -1, days: 4, concentration: 175, load: 8, moisture: 4,
};
/** What the page opens on: a small tank, and a treatment line that stays down for a week in the wettest spell. */
export const OPENING = { ...PLAN, tank: 300, days: 7 };
/**
 * Where the cell opens at a landfill: on the landfill as traced on its photograph (src/footprints.json), anywhere the
 * cell can be moved to, where there is a trace; else on the busiest drainage path near the middle of the window.
 */
export const opens = (z: number[], below: number[], foot?: string) =>
  foot ? wettest(z, below, REACH, footing(foot), PLAN.half) : wettest(z, below);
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
/** A day of a year of rain, as a date: `days` is how many days the year has. */
export const date = (day: number, days: number) => {
  let d = day;
  for (const [i, n] of lengths(days).entries()) {
    if (d < n) return `${MONTHS[i]} ${d + 1}`;
    d -= n;
  }
  return "Dec 31";
};
/** The day the page opens a storm year on: a few before the one that matters. */
export const eve = (out: Storm) => Math.max(0, out.start - 9);
const hectares = (m2: number) => fmt(m2 / 10_000, m2 < 100_000 ? 1 : 0);
/** What a run means, in the words beside it. */
/** What the engine's timing says the scene has run, before the time it took (stages.ts builds the page with it). */
export const worked = (hours: number) => `${fmt(hours)} hours`;
/**
 * Storm's source line for a landfill: its ground and rain, and what its photograph and the lidar show of it. The page
 * as built says it of the first landfill (stages.ts), so that the line is as long from the first frame as when the
 * scene writes it: written only by the scene, it took a third line at 1100 px and moved the twin's hint, and on a phone
 * the chapters below, by 19 px.
 */
export function siteLine(p: Place) {
  const traced = "foot" in p && p.foot ? ` The amber line is the landfill as traced on the photograph, and the cell opens on it.${rises(p.measured)}${grown(p.grew, p.measured?.edge)}`
    : "unseen" in p && p.unseen ? " The photograph of this square shows no landfill, so the record's point is likely off it; the cell opens on the busiest path near the middle." : "";
  return `Ground: USGS, 1.6 km around ${p.name}, ${p.state}. Rain: ${rainSource(p.ground!)}, ${p.ground!.year}.${traced}`;
}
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
      : `Fills on ${date(Math.floor(out.first! / 24), out.hours / 24)}. ${need > 0 ? `${need} tanker ${need === 1 ? "slot" : "slots"} a day would hold it.` : "Trucks alone won’t hold it: move the cell, cover it or build a bigger tank."}`,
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
  /**
   * The year's tank line, and the wettest day, which stay the same from frame to frame while the year plays: drawn
   * afresh for every frame, the calendar took 8% of a phone's time.
   */
  let curve: { out: Storm; sw: number; sh: number; tank: number; line: Path2D; area: Path2D } | undefined;
  let wettestDay = { rain, mm: 300 };
  const calendar = () => {
    if (!out || !sw) return;
    const g = strip.getContext("2d")!;
    g.setTransform(sr, 0, 0, sr, 0, 0);
    g.clearRect(0, 0, sw, sh);
    const foot = sh - 18;
    const half = foot * 0.42;
    const days = rain.length;
    const x = (d: number) => (d / days) * sw;
    if (wettestDay.rain !== rain) wettestDay = { rain, mm: Math.max(...rain, 300) };
    const wet = wettestDay.mm;
    // The days the plant is down.
    g.fillStyle = "rgb(255 133 119 / .16)";
    if (plan.days) g.fillRect(x(out.start), 0, x(plan.days) + 1, foot);
    // The days so far are bright. Each color is given once, where it starts.
    let past: boolean | undefined;
    for (let d = 0; d < days; d++) {
      const h = (rain[d]! / wet) * half;
      if (h <= 0.3) continue;
      if (past !== d <= day) g.fillStyle = (past = d <= day) ? "#6cc8f7" : "rgb(108 200 247 / .36)";
      g.fillRect(x(d), 0, Math.max(1, sw / days - 0.4), h);
    }
    const y = (v: number) => foot - (v / Math.max(plan.tank, 1)) * (foot - half - 8);
    g.strokeStyle = "rgb(255 255 255 / .28)";
    g.setLineDash([3, 4]);
    g.beginPath();
    g.moveTo(0, y(plan.tank));
    g.lineTo(sw, y(plan.tank));
    g.stroke();
    g.setLineDash([]);
    if (!curve || curve.out !== out || curve.sw !== sw || curve.sh !== sh || curve.tank !== plan.tank) {
      const line = new Path2D();
      line.moveTo(0, foot);
      const n = out.tank_hourly.length;
      const step = Math.max(1, Math.floor(n / (sw * 2)));
      for (let h = 0; h < n; h += step) line.lineTo((h / n) * sw, y(out.tank_hourly[h]!));
      const area = new Path2D(line);
      area.lineTo(sw, foot);
      curve = { out, sw, sh, tank: plan.tank, line, area };
    }
    for (const [to, fill, line] of [[days, "rgb(212 245 60 / .1)", "rgb(212 245 60 / .45)"], [day + 1, "rgb(212 245 60 / .28)", "#d4f53c"]] as const) {
      g.save();
      g.beginPath();
      g.rect(0, 0, x(to), sh);
      g.clip();
      g.strokeStyle = line;
      g.lineWidth = 1.3;
      g.stroke(curve.line);
      g.fillStyle = fill;
      g.fill(curve.area);
      g.restore();
    }
    g.fillStyle = "#ff6b5c";
    for (let d = 0; d < days; d++) if (out.daily.short[d]! > 0.05) g.fillRect(x(d) - 0.5, y(plan.tank) - 5, Math.max(2.5, sw / days), 10);
    g.fillStyle = "rgb(255 255 255 / .62)";
    g.font = '500 11px "JetBrains Mono", monospace';
    let from = 0;
    for (const [i, n] of lengths(days).entries()) {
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
    const d = Math.min(rain.length - 1, Math.floor(day));
    says.date.textContent = date(d, rain.length);
    says.rain.textContent = `${fmt(rain[d]! / 10, 1)} mm`;
    says.tank.textContent = `${fmt(out.tank_hourly[Math.min(out.tank_hourly.length - 1, Math.floor(day * 24))]!)} m³`;
    scrub.value = String(d);
    scrub.setAttribute("aria-valuetext", `${date(d, rain.length)}: ${fmt(rain[d]! / 10, 1)} mm of rain, ${says.tank.textContent} in the tank`);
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
    $(root, "[data-ms]").textContent = `${worked(out.hours)} in ${took(ms)}`;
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
  const narrow = matchMedia("(max-width: 999px)").matches;
  /** Mid-afternoon from the south-west, across the view rather than behind it. */
  const FAIR = { ...CLEAR, azimuth: 246, elevation: 40, exposure: 0.92 };
  const whole = (aspect: number, width: number): View =>
    width >= 1000
      ? { az: 34, el: 33, back: 232 / clamp(aspect / 1.6, 0.8, 1.2), target: [0, 1, 0], shift: [width < 1300 ? 0.075 : 0.03, -0.035] }
      : { az: 30, el: 38, back: 264 / clamp(aspect, 0.72, 1.4), target: [0, 0, 0] };
  /** Whether the camera is down beside the tank, where from, and whether it still goes there by itself. */
  let closer = false;
  let beside = (): Partial<View> => ({});
  let guided = !reduced;
  let approach = (_on: boolean) => {};
  const st = stage(root, {
    fov: 27,
    sway: 7,
    weather: FAIR,
    shadows: true,
    shadowMap: narrow ? 2048 : 4096,
    view: (aspect, width) => ({ ...whole(aspect, width), ...(closer && beside()) }),
    tick: (dt, clock) => tick(dt, clock),
    tired: () => {
      year.pauseAutoplay();
      rest();
    },
  });
  let tick = (_dt: number, _clock: number) => {};
  let redraw = () => {};
  let rebuild = (_p: Place) => {};
  let rest = () => {};
  /** The still picture stays until the first frame. The small machines on the cell can join it later. */
  let openScene = async () => {};
  /** The search, on the ground: the spots tried so far, the best of them, and none of it. */
  let chart = (_tried: Spot[]) => {};
  let flag = (_best: Spot) => {};
  let wipe = () => {};
  const year = player(root, "the year", {
    /** Quickly through the quiet months, slower through the days that matter, and around again. */
    step(dt) {
      if (!out) return;
      const near = day > out.start - 3 && day < out.start + plan.days + 4;
      day += dt * (closer ? 1.15 : near ? 4 : 15);
      if (day >= rain.length) day = 0;
      today();
      calendar();
    },
    scene: st,
  });

  if (st) {
    const { scene, renderer } = st;
    const light = st.light!;
    // The woods stand still, so their shadows needn't be drawn again every frame.
    renderer.shadowMap.autoUpdate = false;
    /** What drains to the cell, as a texture over the ground, and the result of trying every spot. */
    const reach = new THREE.DataTexture(new Uint8Array(GRID * GRID * 4), GRID, GRID);
    const heatSide = (REACH * 2) / EVERY + 1;
    const heat = new THREE.DataTexture(new Uint8Array(heatSide * heatSide * 4), heatSide, heatSide);
    for (const t of [reach, heat]) {
      t.magFilter = t.minFilter = THREE.LinearFilter;
      t.needsUpdate = true;
    }
    const hot = { value: 0 };
    /** How strongly the ground that drains to the cell is marked. Beside the tank it would only stain the grass. */
    const soft = { value: 0.62 };
    /** Middle of the cell and half its width, metres. */
    const pit = { value: new THREE.Vector3(0, 0, 0) };
    const heatSpan = ((GRID - 1) / (REACH * 2 + EVERY)).toFixed(4);
    const ground = makeGround({
      renderer,
      span: SPAN,
      most: narrow ? 12_000 : 30_000,
      coarse: narrow,
      grow: {
        most: narrow ? 70 : 280,
        async trees(spots) {
          const like = { seed: 4, variants: 1, lod: "far", smooth: true, small: true, wind: WIND } as const;
          await prepareTrees(spots.map((s) => s.species), like);
          const forest = makeForest(spots, like);
          // Its shaders are made before it joins the scene, so that the first frame with it doesn't wait for them.
          await compiled(renderer, forest.group, st.camera, scene).catch(() => {});
          return forest;
        },
        done: () => st.poke(),
      },
      turf: {
        reach: narrow ? 55 : 95,
        density: narrow ? 1.2 : 2.6,
        // Clear of the cell and its berm, the loop and the rack beside it, the tanks' wall and the haul road.
        where(x, z) {
          const [dx, dz] = [x - yard.x, z - yard.z];
          const { x: px, y: pz, z: half } = pit.value;
          if (Math.max(Math.abs(x - px), Math.abs(z - pz)) < half + 16 || Math.abs(Math.hypot(dx, dz) - yard.loop) < 4.6) return false;
          if (Math.abs(dx) < yard.wide + 0.8 && Math.abs(dz) < yard.deep + 0.8) return false;
          return verge.nearest(x, z, 5.6) > 5.6 ** 2;
        },
      },
      overlay: {
        uniforms: { uReach: { value: reach }, uHeat: { value: heat }, uHot: hot, uPit: pit, uSoft: soft },
        glsl: `uniform sampler2D uReach; uniform sampler2D uHeat; uniform float uHot; uniform float uSoft; uniform vec3 uPit;
vec3 gOver(vec3 c, vec2 map, vec3 at){
#ifndef LEAF
  /* Earth the machines have been over, round the edge of the cell. */
  vec2 q = abs(at.xz - uPit.xy) - uPit.z;
  float off = length(max(q, 0.)) + min(max(q.x, q.y), 0.);
  float bare = 1. - smoothstep(3., 15., off + (gNoise(at.xz * .12) - .5) * 14.);
  c = mix(c, vec3(.235,.175,.115) * (.66 + .5 * gNoise(at.xz * .5) + .2 * gNoise(at.xz * 2.3)), bare);
#endif
  float r= texture2D(uReach, (map * ${GRID - 1}. + .5) / ${GRID}.).r;
  float on = smoothstep(.44, .56, r);
  c = mix(c, c * vec3(.42,.78,1.22) + vec3(.0,.022,.062), on * uSoft);
#ifndef LEAF
  c += vec3(.03,.24,.42) * smoothstep(.36, .5, r) * (1. - smoothstep(.5, .64, r)) * uSoft * 1.2;
  /* The landfill as traced on the photograph: its edge, where half the cells round a sample are marked. A few metres
     wide close up, and never thinner than a pixel and a half from far off. */
  float f = texture2D(uReach, (map * ${GRID - 1}. + .5) / ${GRID}.).g;
  float band = max(.07, fwidth(f) * 1.5), fromEdge = abs(f - .5);
  /* A warm halo either side, then the line itself, bright enough to tell from a gravel road. */
  c = mix(c, c * vec3(.62,.5,.36) + vec3(.09,.05,.0), (1. - smoothstep(band, band * 3.2, fromEdge)) * .5);
  c = mix(c, vec3(1.,.62,.13) * (.8 + .45 * dot(c, vec3(.3,.55,.15))), (1. - smoothstep(band * .4, band, fromEdge)) * .92);
#endif
  vec2 m = (map - .5) * ${heatSpan};
  vec4 h = texture2D(uHeat, m * ${(heatSide - 1).toFixed(1)} / ${heatSide.toFixed(1)} + .5);
  return mix(c, h.rgb * (.22 + 1.6 * dot(c, vec3(.3,.55,.15))), uHot * h.a * step(max(abs(m.x), abs(m.y)), .5) * .86);
}`,
      },
    });
    scene.add(ground.group);
    const y = ground.high;

    /* The cell: a berm with a road along it, the liner's edge, a cap, covered waste and the open face. */
    const N = 112;
    const mound = new THREE.BufferGeometry();
    const spots = new Float32Array((N + 1) ** 2 * 3);
    const kinds = new Float32Array((N + 1) ** 2 * 3);
    mound.setAttribute("position", new THREE.BufferAttribute(spots, 3));
    mound.setAttribute("aKind", new THREE.BufferAttribute(kinds, 3));
    // Pressed in by the compactor: about 700 kg to the cubic metre.
    mound.setAttribute("density", new THREE.BufferAttribute(new Float32Array((N + 1) ** 2).fill(700), 1));
    const faces = new Uint32Array(N * N * 6);
    mound.setIndex(new THREE.BufferAttribute(faces, 1));
    mound.setAttribute("normal", new THREE.BufferAttribute(new Float32Array((N + 1) ** 2 * 3), 3));
    const wet = ground.wet;
    const earthen = new THREE.MeshStandardMaterial({ roughness: 0.95 });
    earthen.onBeforeCompile = (s) => {
      s.uniforms.uWet = wet;
      s.vertexShader = s.vertexShader
        .replace("#include <common>", "#include <common>\nattribute vec3 aKind; varying vec3 vKind; varying vec3 vAt;")
        .replace("#include <begin_vertex>", "#include <begin_vertex>\nvKind = aKind; vAt = position;");
      s.fragmentShader = s.fragmentShader
        .replace("#include <common>", `#include <common>\nvarying vec3 vKind; varying vec3 vAt; uniform float uWet; float gBump;\n${NOISE}`)
        .replace(
          "#include <color_fragment>",
          `#include <color_fragment>
{
  float px = max(length(dFdx(vAt.xz)), length(dFdy(vAt.xz)));
  float a = gNoise(vAt.xz * .16), b = gNoise(vAt.xz * .9 + 5.), d = gNoise(vAt.xz * 4.1 + 9.);
  float fb = 1. - smoothstep(.3, 1., px), fd = 1. - smoothstep(.06, .2, px);
  float grain = a * .5 + mix(.5, b, fb) * .3 + mix(.5, d, fd) * .2;
  /* Cover soil, with the tracks of what spread it. */
  float track = smoothstep(.55, .95, sin(vAt.z * 1.35 + gNoise(vAt.xz * .05) * 9.)) * fb;
  vec3 soil = mix(vec3(.24,.175,.11), vec3(.40,.31,.205), grain) * (1. - .16 * track);
  /* Turf is darkest at its roots, which show between the tufts, and runs from deep green to straw a few steps apart. */
  float fc = 1. - smoothstep(.16, .5, px);
  float tuft = mix(.5, gNoise(mat2(.8, .6, -.6, .8) * vAt.xz * 2.3 + 5.) * .55 + mix(.5, gNoise(vAt.xz * 5.9), fd) * .45, fc);
  vec3 grass = mix(vec3(.075,.115,.035), vec3(.17,.2,.075), smoothstep(.2, .8, a * .6 + b * .4)) * (.42 + 1.1 * tuft);
  /* Welded sheets of black plastic, seven metres wide, wrinkled by the sun. */
  float seam = 1. - smoothstep(.0, .035, abs(fract((vAt.x + vAt.z) / 9.7) - .5) - .47);
  vec3 plastic = vec3(.016,.017,.019) * (1. + .8 * b) + .012 * seam;
  vec3 gravel = mix(vec3(.30,.285,.26), vec3(.47,.45,.41), grain);
  float plasticky = smoothstep(.45, .62, vKind.y + (b - .5) * .12);
  vec3 c = mix(soil, grass, smoothstep(.38, .62, vKind.x + (grain - .5) * .5));
  c = mix(c, gravel, smoothstep(.4, .6, vKind.z + (b - .5) * .2));
  c = mix(c, plastic, plasticky);
  diffuseColor.rgb = mix(c, c * c * 1.15 + c * .36, uWet * (1. - plasticky));
  gBump = ((b - .5) * .22 * fb + (d - .5) * .07 * fd - track * .05 + tuft * .14 * fc * smoothstep(.4, .6, vKind.x)) *${(1 / METRES).toFixed(5)};
  gBump *= mix(1., 1.4, plasticky);
  gKept = plasticky;
}`,
        )
        .replace("float gBump;", "float gBump; float gKept;")
        .replace("#include <roughnessmap_fragment>", "#include <roughnessmap_fragment>\nroughnessFactor = mix(mix(roughnessFactor, .5, uWet), mix(.36, .16, uWet), gKept);")
        .replace("#include <normal_fragment_maps>", "#include <normal_fragment_maps>\nnormal = gBend(-vViewPosition, normal, gBump);");
    };
    const rubbish = wasteMaterial({
      cover: 0.06,
      uniforms: { uPit: pit },
      declare: "uniform vec3 uPit;",
      /* A lift is laid in days, side by side, and each is covered at night. The soil stays on the bench its lift ends in,
         and washes down the face below. The compactor's drums leave their tracks up and down the slope. */
      shade: `{
  vec2 q = abs(vWasteAt.xz - uPit.xy);
  float d = uPit.z - max(q.x, q.y), along = q.x > q.y ? vWasteAt.z : vWasteAt.x;
  float far = max(length(dFdx(vWasteAt.xz)), length(dFdy(vWasteAt.xz)));
  float a = wasteNoise(vWasteAt.xz * .16 + 3.), b = wasteNoise(vWasteAt.xz * .8 + 11.);
  float lift = (d - ${LIFT.from.toFixed(1)}) / ${(LIFT.high * 3).toFixed(1)}, n = floor(lift), u = lift - n;
  float side = smoothstep(.985, .955, vWasteN.y / length(vWasteN)), bench = 1. - smoothstep(${(LIFT.bench * 0.8).toFixed(2)}, ${(LIFT.bench * 1.5).toFixed(2)}, u + .16 * (b - .5));
  float slope = max(side, step(1., d) * bench * step(d, ${(LIFT.from + 48).toFixed(1)}));
  float day = along / 13. + n * .37 + .22 * (a - .5), its = wasteHash(vec2(floor(day), n + 4.));
  diffuseColor.rgb *= mix(1., .74 + .5 * its, slope * .8);
  float joint = smoothstep(.10, .03, abs(fract(day) - .5 - .47 * sign(fract(day) - .5)) + .05 * (b - .5));
  float skin = max(bench * (.62 + .5 * (a - .3)), max(joint * .55, smoothstep(.55, .8, a * .6 + b * .4) * .5) * (1. - .5 * u));
  vec3 soil = wSoil * (.62 + .4 * b + .12 * its) * (1. - .38 * wWet);
  diffuseColor.rgb = mix(diffuseColor.rgb, soil, clamp(skin, 0., 1.) * slope * .9);
  float drum = smoothstep(.25, .4, abs(fract(along / 2.9 + .06 * (b - .5)) - .5)) * (1. - smoothstep(.5, 1.6, far));
  diffuseColor.rgb *= 1. - .16 * drum * side * (.4 + .8 * a);
}`,
    });
    const cell = new THREE.Mesh(mound, [earthen, rubbish]);
    cell.castShadow = cell.receiveShadow = true;
    cell.frustumCulled = false;
    const edge = new THREE.LineLoop(new THREE.BufferGeometry(), new THREE.LineBasicMaterial({ color: "#eaff7a" }));
    edge.frustumCulled = false;
    ground.metres.add(cell);
    scene.add(edge);

    /* Water: the streams in their gullies, and the ditch that turns some of it away from the cell. */
    const flow = { uTime: { value: 0 }, uPixel: { value: 1 }, uRate: { value: 0 }, uShow: { value: 0 } };
    /** A run-on stream is half a metre wide. From where it would be thinner than a line it is drawn as one, thicker with more flow. */
    const course = (s: { uniforms: Record<string, THREE.IUniform>; vertexShader: string }) => {
      Object.assign(s.uniforms, flow);
      s.vertexShader = s.vertexShader
        .replace("#include <common>", "#include <common>\nattribute float aSide; attribute float aAlong; attribute vec2 aOut; attribute float aHalf; attribute float aFall; uniform float uPixel; uniform float uRate; varying float vSide; varying float vAlong; varying float vFall; varying float vWide; varying float vPixel;")
        .replace(
          "#include <begin_vertex>",
          `#include <begin_vertex>
vSide = aSide; vAlong = aAlong; vFall = aFall;
{
  float away = -(modelViewMatrix * vec4(position, 1.)).z * uPixel;
  /* aHalf is half the stream's width on a day with 30 mm of rain. */
  float half_ = max(aHalf * uRate, away * clamp(.65 + aHalf * 6., .75, 2.4));
  vWide = half_;
  vPixel = away;
  transformed.xz += aOut * aSide * (half_ - aHalf);
  /* Held clear of the slope it now reaches across. */
  transformed.y += (half_ - aHalf) * .7;
}`,
        );
    };
    const water = new THREE.MeshStandardMaterial({ color: "#39443d", roughness: 0.06, metalness: 0, transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -4, polygonOffsetUnits: -8, side: THREE.DoubleSide });
    water.onBeforeCompile = (s) => {
      course(s);
      s.fragmentShader = s.fragmentShader
        .replace("#include <common>", `#include <common>\nvarying float vSide; varying float vAlong; varying float vFall; varying float vWide; varying float vPixel; uniform float uTime; uniform float uShow; float gBump; float gFoam;\n${NOISE}`)
        .replace(
          "#include <color_fragment>",
          `#include <color_fragment>
{
  vec2 p = vec2((vAlong - uTime) * .7, vSide * vWide * 1.6);
  float near = 1. - smoothstep(.16, .5, vPixel);
  float ripple = gNoise(p * vec2(1., 2.2)) * .6 + gNoise(p * vec2(2.7, 4.) + 5.) * .4;
  /* Pulses of brighter water that can still be made out from a long way up. */
  float pulse = smoothstep(.5, .95, gNoise(vec2((vAlong - uTime) / 17., 2.)));
  gFoam = near * smoothstep(.58, .8, ripple) * smoothstep(.02, .16, vFall);
  vec3 c = mix(vec3(.085,.075,.05), vec3(.05,.065,.062), .5 + .5 * ripple);
  c = mix(c, vec3(.62,.62,.57), gFoam * .8);
  /* From far off, moving water is as bright as the cloud it reflects. */
  c = mix(c, vec3(.36,.47,.52), (1. - near) * .8);
  diffuseColor.rgb = c;
  diffuseColor.a = uShow * (1. - smoothstep(.72, 1., abs(vSide))) * .96;
  gBump = ripple * .09 * near * ${(1 / METRES).toFixed(5)};
  totalEmissiveRadiance = vec3(.05,.24,.36) * (.5 + 1.8 * pulse) * (1. - near * .85);
}`,
        )
        .replace("#include <emissivemap_fragment>", "")
        // A strip folds over itself on a tight bend. Water faces up all the same.
        .replace("#include <normal_fragment_begin>", "#include <normal_fragment_begin>\nnormal *= faceDirection;")
        .replace("#include <normal_fragment_maps>", "#include <normal_fragment_maps>\nnormal = gBend(-vViewPosition, normal, gBump);");
    };
    // Under the trees the same water shows faintly through the crowns: that is where most of it runs.
    const under = new THREE.ShaderMaterial({ transparent: true, depthWrite: false, depthFunc: THREE.GreaterDepth, side: THREE.DoubleSide, vertexShader: "", fragmentShader: "" });
    under.vertexShader = "#include <common>\nvoid main() {\n#include <begin_vertex>\ngl_Position = projectionMatrix * modelViewMatrix * vec4(transformed, 1.); }";
    under.fragmentShader = `varying float vSide; varying float vAlong; varying float vFall; varying float vWide; varying float vPixel; uniform float uTime; uniform float uShow;
${NOISE}
void main() {
  float pulse = smoothstep(.45, .95, gNoise(vec2((vAlong - uTime) / 17., 2.)));
  gl_FragColor = vec4(.36,.76,1., uShow * (.2 + .55 * pulse) * (1. - smoothstep(.5, 1., abs(vSide))));
}`;
    course(under as unknown as Parameters<typeof course>[0]);
    const streams = [new THREE.Mesh(new THREE.BufferGeometry(), under), new THREE.Mesh(new THREE.BufferGeometry(), water)] as const;
    for (const [i, m] of streams.entries()) {
      m.renderOrder = 3 + i;
      m.frustumCulled = false;
      ground.metres.add(m);
    }

    /* The haul road, from the edge of the map to a turning loop round the tanks. */
    const road = new THREE.Mesh(new THREE.BufferGeometry(), new THREE.MeshStandardMaterial({ roughness: 0.95, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -4, transparent: true }));
    road.material.onBeforeCompile = (s) => {
      s.uniforms.uWet = wet;
      s.vertexShader = s.vertexShader
        .replace("#include <common>", "#include <common>\nattribute float aSide; varying float vSide; varying vec3 vAt;")
        .replace("#include <begin_vertex>", "#include <begin_vertex>\nvSide = aSide; vAt = position;");
      s.fragmentShader = s.fragmentShader
        .replace("#include <common>", `#include <common>\nvarying float vSide; varying vec3 vAt; uniform float uWet; float gBump;\n${NOISE}`)
        .replace(
          "#include <color_fragment>",
          `#include <color_fragment>
{
  float px = max(length(dFdx(vAt.xz)), length(dFdy(vAt.xz)));
  float a = gNoise(vAt.xz * .35), b = mix(.5, gNoise(vAt.xz * 3.1), 1. - smoothstep(.1, .3, px));
  /* Four ruts, where the wheels of two lanes run. */
  float rut = smoothstep(.5, .92, cos((abs(vSide) - .46) * 15.7) * .5 + .5) * (1. - smoothstep(.12, .5, px));
  vec3 c = mix(vec3(.285,.262,.225), vec3(.43,.405,.36), a * .6 + b * .4) * (1. - .22 * rut);
  diffuseColor.rgb = mix(c, c * c * 1.1 + c * .34, uWet);
  diffuseColor.a = 1. - smoothstep(.8, 1., abs(vSide) + (a - .5) * .3);
  gBump = ((b - .5) * .05 - rut * .06) * ${(1 / METRES).toFixed(5)};
}`,
        )
        .replace("#include <roughnessmap_fragment>", "#include <roughnessmap_fragment>\nroughnessFactor = mix(roughnessFactor, .4, uWet);")
        .replace("#include <normal_fragment_maps>", "#include <normal_fragment_maps>\nnormal = gBend(-vViewPosition, normal, gBump);");
    };
    road.receiveShadow = true;
    road.renderOrder = 1;
    road.frustumCulled = false;
    ground.metres.add(road);

    /* The tanks, at their true size: a real bolted tank holds 316 m³, and a plan for more has more of them. */
    const farm = new THREE.Group();
    const inside_ = new THREE.MeshBasicMaterial({ color: "#d4f53c", transparent: true, opacity: 0.6, depthFunc: THREE.GreaterDepth, depthWrite: false });
    const HOLDS = Math.PI * TANK.radius ** 2 * TANK.height;
    interface Vessel {
      tank: LeachateTank;
      liquid: THREE.Mesh;
      line: THREE.Mesh;
    }
    const vessels: Vessel[] = [];
    const drum = new THREE.CylinderGeometry(TANK.radius - 0.06, TANK.radius - 0.06, 1, 40).translate(0, 0.5, 0);
    const ring = new THREE.TorusGeometry(TANK.radius + 0.02, 0.07, 6, 56).rotateX(Math.PI / 2);
    const mark = new THREE.MeshBasicMaterial({ color: "#d4f53c" });
    /** How many tanks the plan has, and how they stand, as the cell was last dug. */
    const tanks = { count: 1, across: 1, down: 1, pitch: 0, grow: 1 };
    /** Stands every tank built so far where the plan has it. */
    const lineUp = () => {
      const { count, across, down, pitch, grow } = tanks;
      for (const [i, v] of vessels.entries()) {
        v.tank.group.visible = i < count;
        const row = Math.floor(i / across);
        const inRow = Math.min(across, count - row * across);
        v.tank.group.position.set((i % across - (inRow - 1) / 2) * pitch, 0.02, (row - (down - 1) / 2) * pitch);
        v.tank.group.scale.setScalar(grow);
      }
    };
    /** Tanks under way, and what waits for every tank the plan has to stand. */
    let coming = 0;
    const waiting: (() => void)[] = [];
    /**
     * Builds tanks until there are as many as the plan has, each a step at a time in the page's spare time: made at
     * once, one held a phone's frame for a fifth of a second.
     */
    const order = () => {
      while (vessels.length + coming < tanks.count) {
        coming++;
        void slowly(tanking({ light: true })).then(
          (tank) => {
            coming--;
            // The liquid is seen through the steel: a lit body up to its level, and a line round the shell there.
            const liquid = new THREE.Mesh(drum, inside_);
            liquid.position.y = TANK.base;
            liquid.renderOrder = 5;
            const line = new THREE.Mesh(ring, mark);
            tank.group.add(liquid, line);
            farm.add(tank.group);
            vessels.push({ tank, liquid, line });
            lineUp();
            renderer.shadowMap.needsUpdate = true;
            st.poke();
            order();
            if (vessels.length >= tanks.count) for (const go of waiting.splice(0)) go();
          },
          (error) => {
            coming--;
            console.warn("A leachate tank was not built.", error);
            for (const go of waiting.splice(0)) go();
          },
        );
      }
    };
    // The scene takes over from its still picture once the first plan's tanks stand.
    waiting.push(st.wait());
    order();
    /** The loading rack, once it is built: a step at a time, before the scene takes over from its still picture. */
    let rack: LoadingRack | undefined;
    /** Where it stands beside the loop, as the road was last laid. */
    const racked = { yaw: 0, x: 0, z: 0 };
    const placeRack = () => {
      if (!rack) return;
      rack.group.rotation.y = racked.yaw;
      rack.group.position.set(racked.x, 0, racked.z);
    };
    void slowly(racking({ light: true }))
      .then((r) => {
        rack = r;
        placeRack();
        farm.add(r.group);
        renderer.shadowMap.needsUpdate = true;
        st.poke();
      })
      .catch((error) => void console.warn("The loading rack was not built.", error))
      .finally(st.wait());
    const lorries: { rig: Rig; at: number; speed: number; wait: number; home: boolean }[] = [];
    // Built in steps after the scene's first task (40 ms on a phone at once); the still picture stays up until all three
    // are there. They stand in the yard, out of sight, until the plant goes down.
    void (async () => {
      for (const c of ["#c9822b", "#2d5f8a", "#8a2f2a"]) {
        const rig = await slowly(rigging("tanker", c, "light"));
        rig.group.rotation.order = "YXZ";
        rig.group.visible = false;
        ground.metres.add(rig.group);
        lorries.push({ rig, at: 0, speed: 0, wait: 0, home: true });
      }
    })()
      .catch((error) => void console.warn("The tankers stay in the yard.", error))
      .finally(st.wait());
    ground.metres.add(farm);

    const pins: Record<"cell" | "tank" | "land" | "best", Pin> = {
      cell: st.pin("offer", "<b>Drag the cell</b><i></i>"),
      tank: st.pin("tank", "<b>Leachate tank</b><i></i>"),
      land: st.pin("land", "<b></b><i>drains to the cell</i>"),
      best: st.pin("best", "<b>Driest spot</b><i></i>"),
    };
    pins.best.show = false;

    /** Scene position of a sample. */
    const spot = (i: number): [number, number] => [((i % GRID) / (GRID - 1) - 0.5) * SPAN, (Math.floor(i / GRID) / (GRID - 1) - 0.5) * SPAN];

    const base = document.querySelector<HTMLMetaElement>('meta[name="fwaste-aerial"]')?.content;
    const there = st.wait();
    void prepareWaste(st.renderer).finally(st.wait());
    let turn = 0;
    /** The ground as the engine has it, smoothed, until the finer survey and the photograph arrive. */
    rebuild = (p) => {
      const mine = ++turn;
      delete root.dataset.dressed;
      // The traced footprint rides in the green of the texture that marks what drains to the cell.
      const traced = "foot" in p && p.foot ? touching(p.foot) : undefined;
      const tint = reach.image.data as Uint8Array;
      for (let i = 0; i < GRID * GRID; i++) tint[i * 4 + 1] = traced ? Math.round(traced[i]! * 255) : 0;
      reach.needsUpdate = true;
      const lay = (z: ArrayLike<number>, side: number) => {
        let low = Infinity;
        for (let i = 0; i < z.length; i++) low = Math.min(low, z[i]!);
        ground.set({ side, across: ACROSS, z: Float32Array.from(z, (v) => (v - low) / 10) }, p.state);
      };
      // Drawn at its true height: the hills are as steep as they are.
      lay(finer(z, GRID, (FINE - 1) / (GRID - 1)).z, FINE);
      if (!base || !p.aerial) return there();
      // In the same task as the line was written, so that no frame is drawn without the room.
      const room = p.trees ? holdCredit($(root, "[data-site]"), p.trees) : undefined;
      void fetch(`${base}${p.id}.ground`)
        .then(async (r) => {
          if (!r.ok) return;
          const fineZ = restore(unpack(new Uint8Array(await r.arrayBuffer())), FINE);
          if (mine !== turn) return;
          lay(fineZ, FINE);
          if (out) redraw();
          const wood = await ground.dress(`${base}${p.id}.webp`, p.state, p.at, { trees: p.trees ? `${base}${p.id}.trees` : undefined, shown: () => st.poke() });
          if (!wood) return;
          putCredit(room, wood);
          // A scene at rest draws no frames for it to fade in over.
          if (!st.running) ground.step(1);
          redraw();
          root.dataset.dressed = p.id;
        })
        .catch(() => {})
        .finally(() => {
          // A credit that never came keeps no room.
          putCredit(room, false);
          there();
        });
    };

    /* ---- Where things go ---- */
    /** Centre of the tanks, the radius of the loop round them, and half the width and depth of the walls they stand in. Metres. */
    const yard = { x: 0, z: 0, loop: 22, h: 0, wide: 0, deep: 0 };
    interface Way {
      x: Float32Array;
      z: Float32Array;
      yaw: Float32Array;
      /** The trailer's own heading, which cuts the corner. */
      tow: Float32Array;
      bend: Float32Array;
      stop: number;
    }
    let way: Way | undefined;
    const TOW = 10.85;
    /** The cheapest way from the tanks to the edge of the map: short, no steeper than it must be, and clear of the cell. */
    const route = (from: [number, number], half: number): [number, number][] => {
      const cost = new Float32Array(GRID * GRID).fill(Infinity);
      const via = new Int32Array(GRID * GRID).fill(-1);
      const step = ACROSS / (GRID - 1);
      const at = (i: number): [number, number] => [((i % GRID) / (GRID - 1) - 0.5) * ACROSS, (Math.floor(i / GRID) / (GRID - 1) - 0.5) * ACROSS];
      const h = Float32Array.from({ length: GRID * GRID }, (_, i) => heightAt(ground.land, ...at(i)));
      const first = clamp(Math.round((from[1] / ACROSS + 0.5) * (GRID - 1)), 0, GRID - 1) * GRID + clamp(Math.round((from[0] / ACROSS + 0.5) * (GRID - 1)), 0, GRID - 1);
      cost[first] = 0;
      const heap: [number, number][] = [[0, first]];
      while (heap.length) {
        // The queue stays short, so finding its least by looking is quick enough.
        let k = 0;
        for (let i = 1; i < heap.length; i++) if (heap[i]![0] < heap[k]![0]) k = i;
        const [c, i] = heap[k]!;
        heap[k] = heap[heap.length - 1]!;
        heap.pop();
        if (c > cost[i]!) continue;
        const [x, zz] = [i % GRID, Math.floor(i / GRID)];
        if (x === 0 || zz === 0 || x === GRID - 1 || zz === GRID - 1) {
          const path: [number, number][] = [];
          for (let j = i; j >= 0; j = via[j]!) path.push(at(j));
          return path;
        }
        for (const [a, b] of [[1, 0], [-1, 0], [0, 1], [0, -1], [1, 1], [1, -1], [-1, 1], [-1, -1]] as const) {
          const j = (zz + b) * GRID + x + a;
          const [px, pz] = at(j);
          if (Math.max(Math.abs(px - pit.value.x), Math.abs(pz - pit.value.y)) < half + 14) continue;
          const d = step * Math.hypot(a, b);
          const grade = Math.abs(h[j]! - h[i]!) / d;
          const next = c + d * (1 + (grade / 0.07) ** 2);
          if (next < cost[j]!) {
            cost[j] = next;
            via[j] = i;
            heap.push([next, j]);
          }
        }
      }
      return [[from[0], -ACROSS / 2], from];
    };
    /** Points a metre apart along a line, with its corners eased. */
    const even = (pts: [number, number][], ease: number) => {
      const out: [number, number][] = [];
      let left = 0;
      for (let i = 1; i < pts.length; i++) {
        const [a, b] = [pts[i - 1]!, pts[i]!];
        const d = Math.hypot(b[0] - a[0], b[1] - a[1]);
        for (let s = left; s < d; s++) out.push([a[0] + ((b[0] - a[0]) * s) / d, a[1] + ((b[1] - a[1]) * s) / d]);
        left = (left - d) % 1 ? 1 - ((d - left) % 1) : 0;
      }
      out.push(pts[pts.length - 1]!);
      for (let pass = 0; pass < 2; pass++) {
        const sum = [0, 0];
        const from = out.map((p) => [...p] as [number, number]);
        for (let i = 0; i < out.length; i++) {
          const w = Math.min(ease, i, out.length - 1 - i);
          [sum[0], sum[1]] = [0, 0];
          for (let k = -w; k <= w; k++) {
            sum[0] += from[i + k]![0];
            sum[1] += from[i + k]![1];
          }
          out[i] = [sum[0] / (2 * w + 1), sum[1] / (2 * w + 1)];
        }
      }
      return out;
    };
    const pave = (half: number) => {
      const line = route([yard.x, yard.z], half).filter(([x, zz], i, all) => i === 0 || Math.hypot(x - yard.x, zz - yard.z) > yard.loop + (all.length > 4 ? 26 : 4));
      const last = line[line.length - 1]!;
      const a0 = Math.atan2(last[1] - yard.z, last[0] - yard.x);
      const rim = (a: number): [number, number] => [yard.x + Math.cos(a) * yard.loop, yard.z + Math.sin(a) * yard.loop];
      const middle = even([...line, rim(a0)], 22);
      const lane = (pts: [number, number][], off: number) =>
        pts.map(([x, zz], i): [number, number] => {
          const [a, b] = [pts[Math.max(0, i - 1)]!, pts[Math.min(pts.length - 1, i + 1)]!];
          const d = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
          return [x - ((b[1] - a[1]) / d) * off, zz + ((b[0] - a[0]) / d) * off];
        });
      // In on the right, round with the tanks on the left, and out on the right again.
      const back = 12;
      const loop: [number, number][] = [];
      for (let k = 0; k <= 60; k++) loop.push(rim(a0 - 0.42 - (k / 60) * (Math.PI * 2 - 0.84)));
      const there = lane(middle.slice(0, Math.max(2, middle.length - back)), 1.9);
      const track = even([...there, ...loop, ...lane([...middle].reverse().slice(back), 1.9)], 7);
      const n = track.length;
      const w: Way = { x: new Float32Array(n), z: new Float32Array(n), yaw: new Float32Array(n), tow: new Float32Array(n), bend: new Float32Array(n), stop: 0 };
      let turned = 0;
      for (let i = 0; i < n; i++) {
        const [a, b] = [track[Math.max(0, i - 1)]!, track[Math.min(n - 1, i + 1)]!];
        const yaw = Math.atan2(b[0] - a[0], b[1] - a[1]);
        if (i) turned += Math.atan2(Math.sin(yaw - turned), Math.cos(yaw - turned));
        else turned = yaw;
        [w.x[i], w.z[i], w.yaw[i]] = [track[i]![0], track[i]![1], turned];
        w.tow[i] = i ? w.tow[i - 1]! + Math.sin(turned - w.tow[i - 1]!) / TOW : turned;
      }
      for (let i = 0; i < n; i++) w.bend[i] = (w.yaw[Math.min(n - 1, i + 3)]! - w.yaw[Math.max(0, i - 3)]!) / 6;
      // The manway is 5.3 m behind the kingpin, and stops under the rack's arm on the far side of the loop.
      const far = rim(a0 + Math.PI);
      let best = 1e9;
      for (let i = 0; i < n; i++) {
        const d = Math.hypot(w.x[i]! - far[0], w.z[i]! - far[1]);
        if (d < best) [best, w.stop] = [d, Math.min(n - 1, i + 5)];
      }
      way = w;
      const [ox, oz] = [Math.cos(a0 + Math.PI), Math.sin(a0 + Math.PI)];
      Object.assign(racked, { yaw: Math.atan2(ox, oz), x: ox * (yard.loop - RACK.lane), z: oz * (yard.loop - RACK.lane) });
      placeRack();
      road.geometry.dispose();
      const round: [number, number][] = Array.from({ length: 73 }, (_, k) => rim((k / 72) * Math.PI * 2));
      const thin = middle.filter((_, i) => i % 4 === 0 || i === middle.length - 1);
      road.geometry = strips(ground.land, [{ pts: thin, half: thin.map(() => 4.1) }, { pts: round, half: round.map(() => 3.1) }], 0.1, true);
      return middle;
    };

    /** The cell's surface: height and what it is made of, for a point `d` metres in from its edge. */
    const noise = new Noise3(4);
    /**
     * Points along the haul road, for the trees to keep back from, by square: each of 12,000 trees once met all 244 of
     * them, 74 ms of a phone's frame every time the trees were sorted.
     */
    let verge = nearby([]);
    let sparse = false;
    const stand = () => {
      const { x: px, y: pz, z: half } = pit.value;
      ground.thin((x, zz, r) => {
        if (Math.max(Math.abs(x - px), Math.abs(zz - pz)) < half + 9 + r * 0.6) return false;
        if (Math.hypot(x - yard.x, zz - yard.z) < yard.loop + 22 + r) return false;
        if (verge.nearest(x, zz, 6.5 + r * 0.7) < (6.5 + r * 0.7) ** 2) return false;
        return !sparse || Math.abs(Math.sin(x * 12.9 + zz * 78.2) * 43758.5) % 1 > 0.55;
      });
    };
    /** Height of the cell's top, metres from its middle. Good inside the corners, where its grid is square. */
    const top = (x: number, zz: number) => {
      const w = pit.value.z * 2;
      const [a, b] = [clamp((x / w + 0.5) * N, 0, N - 1e-3), clamp((zz / w + 0.5) * N, 0, N - 1e-3)];
      const [i, j] = [Math.floor(a), Math.floor(b)];
      const at = (p: number, q: number) => spots[(q * (N + 1) + p) * 3 + 1]!;
      return mix(mix(at(i, j), at(i + 1, j), a - i), mix(at(i, j + 1), at(i + 1, j + 1), a - i), b - j);
    };
    /** The compactor and a trailer at the open step, once they are built. */
    let crew: { go(dt: number): void } | undefined;
    openScene = async () => {
      // Give the compactor spare turns while the tanks, terrain and shaders are
      // coming in. Keep it out of the scene until the first frame is drawn.
      const [, c] = await Promise.all([st.ready(), slowly(farCompactor(0.13))]);
      const rig = await slowly(rigging("walking-floor", "#7a2f2a", "light"));
      await slowly(fusing(rig.group, new Set(), 0.12));
      // Their shaders are made before they join the scene, so that the first frame with them doesn't wait for them.
      await Promise.all([c.group, rig.group].map((g) => compiled(renderer, g, st.camera, scene).catch(() => {})));
      ground.metres.add(c.group, rig.group);
      const run = LIFT.high * 3;
      const round = rows({ low: run + 3, high: -3, from: -13, gauge: 2.6, count: 6 });
      let worked = 0;
      crew = {
        go(dt) {
          const { x: cx, y: cz, z: half } = pit.value;
          // Today's loads go where the open part steps down a lift. With little open, that is out on the side slope.
          const crest = Math.max(-34, (1 - plan.open / 50) * half);
          c.group.visible = crest < 34;
          const x = crest + run + 20;
          rig.group.visible = x < 36;
          worked += dt;
          const p = round.pose(worked);
          if (c.group.visible) settle(c, { ...p, x: cx + crest + p.x, z: cz + p.z }, (u, v) => top(u - cx, v - cz), { blade: p.speed > 0 ? 0.02 : 0.24 });
          // The trailer stands at the foot with its tail to the step.
          const zz = 13;
          rig.group.position.set(cx + x, top(x, zz), cz + zz);
          rig.group.rotation.set(-Math.atan2(top(x + 3, zz) - top(x - 9, zz), 12), Math.PI / 2, 0, "YXZ");
        },
      };
      crew.go(0);
    };
    let placed = "";
    /**
     * Where each point of the cell's grid lies, how far in from the cell's edge, and how rough the ground is there, and
     * how far in each square's middle is: the same for every plan with a cell of one size, so laid out once for it.
     */
    let laid: { w: number; x: Float64Array; z: Float64Array; d: Float64Array; rough: Float64Array; mid: Float64Array } | undefined;
    const dig = () => {
      const w = (plan.half * 2 + 1) * CELL;
      const [cx, cz] = [plan.east * CELL, -plan.north * CELL];
      pit.value.set(cx, cz, w / 2);
      /* The tanks stand off the corner with the most room around it. */
      const count = Math.max(1, Math.round(plan.tank / HOLDS));
      const grow = Math.cbrt(plan.tank / (count * HOLDS));
      const pitch = TANK.containment.half * 2 * grow + 0.5;
      const across = Math.ceil(Math.sqrt(count));
      const down = Math.ceil(count / across);
      yard.loop = Math.max(20, (Math.hypot(across, down) * pitch) / 2 + 7.5);
      [yard.wide, yard.deep] = [(across * pitch) / 2, (down * pitch) / 2];
      const [sx, sz] = [cx > 288 ? -1 : 1, cz > 288 ? -1 : 1];
      const most = ACROSS / 2 - yard.loop - 14;
      yard.x = clamp(cx + sx * (w / 2 + yard.loop + 20), -most, most);
      yard.z = clamp(cz + sz * (w / 2 - yard.loop * 0.4), -most, most);
      // Nothing about the ground changes while only the rain, the cover or the trucks do.
      const key = [cx, cz, w, count, yard.loop.toFixed(1), turn, ground.land.side, ground.trees.length].join();
      const moved = key !== placed;
      placed = key;
      if (moved) {
        ground.grade([{ x: yard.x, z: yard.z, radius: yard.loop + 5 }]);
        const line = pave(w / 2);
        verge = nearby(line.filter((_, i) => i % 6 === 0));
        stand();
      }
      const land = ground.land;
      yard.h = heightAt(land, yard.x, yard.z);
      farm.position.set(yard.x, yard.h, yard.z);
      Object.assign(tanks, { count, across, down, pitch, grow });
      lineUp();
      order();

      /* The cell. */
      const toe = new Float32Array((N + 1) ** 2);
      let floor = 0;
      /** Metres in from the cell's edge to a point of its grid, which is laid in rings that round the corners as the berm does. */
      const inFrom = (i: number, j: number) => (0.5 - Math.max(Math.abs(i / N - 0.5), Math.abs(j / N - 0.5))) * w;
      const put = (i: number, j: number): [number, number] => {
        const [x, zz] = [(i / N - 0.5) * w, (j / N - 0.5) * w];
        const d = inFrom(i, j);
        const round = Math.max(0, 24 - d);
        const flat = w / 2 - d - round;
        const [qx, qz] = [Math.abs(x) - flat, Math.abs(zz) - flat];
        if (!round || qx <= 0 || qz <= 0) return [x, zz];
        const k = round / Math.hypot(qx, qz);
        return [Math.sign(x) * (flat + qx * k), Math.sign(zz) * (flat + qz * k)];
      };
      if (laid?.w !== w) {
        const all = (N + 1) ** 2;
        laid = { w, x: new Float64Array(all), z: new Float64Array(all), d: new Float64Array(all), rough: new Float64Array(all), mid: new Float64Array(N * N) };
        for (let j = 0; j <= N; j++)
          for (let i = 0; i <= N; i++) {
            const at = j * (N + 1) + i;
            const [x, zz] = put(i, j);
            [laid.x[at], laid.z[at], laid.d[at]] = [x, zz, inFrom(i, j)];
            laid.rough[at] = noise.noise(x * 0.09, zz * 0.09, 1) + noise.noise(x * 0.27, zz * 0.27, 4) * 0.5;
          }
        for (let j = 0; j < N; j++) for (let i = 0; i < N; i++) laid.mid[j * N + i] = inFrom(i + 0.5, j + 0.5);
      }
      const { x: xs, z: zs, d: ds, rough: roughs, mid } = laid;
      for (let at = 0; at < toe.length; at++) {
        const h = heightAt(land, clamp(cx + xs[at]!, -ACROSS / 2, ACROSS / 2), clamp(cz + zs[at]!, -ACROSS / 2, ACROSS / 2));
        toe[at] = h;
        floor += h / toe.length;
      }
      for (let j = 0; j <= N; j++)
        for (let i = 0; i <= N; i++) {
          const at = j * (N + 1) + i;
          const [x, zz] = [xs[at]!, zs[at]!];
          const g = toe[at]!;
          const d = ds[at]!;
          const s = (i / N) * 100;
          const [capped, open] = [s < plan.capped, s >= 100 - plan.open];
          // Slopes rise one in three. The top is graded to shed rain, and the open part stands a lift lower than the rest.
          const deck = floor + 17 - Math.max(Math.abs(x), Math.abs(zz)) * 0.045;
          const lift = 4.2 * smooth(clamp((s - (100 - plan.open)) / 5.5, 0, 1));
          const rough = roughs[at]!;
          let h: number;
          if (d < 0.01) h = g - 0.6;
          else if (d < 9) h = g + d / 3;
          else if (d < 14) h = g + 3;
          else if (d < 20) h = g + 3 - (d - 14) / 3;
          else {
            // It is filled in lifts, with a bench left at the foot of each.
            const n = (d - LIFT.from) / (LIFT.high * 3);
            const u = n - Math.floor(n);
            const stepped = u < LIFT.bench ? (0.08 * u) / LIFT.bench : 0.08 + (0.92 * (u - LIFT.bench)) / (1 - LIFT.bench);
            const [a, b] = [g + 1 + (d - 20) / 3 + (capped || d < LIFT.from ? 0 : (stepped - u) * LIFT.high), deck];
            // The shoulder between slope and top is rounded over a few metres.
            const k = clamp(0.5 + (b - a) / 6, 0, 1);
            h = Math.max(g + 1, a * k + b * (1 - k) - 1.5 * k * (1 - k) - lift * clamp((d - 20) / 16, 0, 1));
            h += (open ? 0.75 : capped ? 0.1 : 0.22) * rough * clamp((d - 20) / 6, 0, 1);
          }
          spots[at * 3] = cx + x;
          spots[at * 3 + 1] = h;
          spots[at * 3 + 2] = cz + zz;
          kinds[at * 3] = (capped && d > 14.5) || d < 8 ? 1 : 0;
          kinds[at * 3 + 1] = !capped && d > 14.6 && d < 21.5 ? 1 : 0;
          kinds[at * 3 + 2] = d > 8.6 && d < 14.2 ? 1 : 0;
        }
      // Waste is drawn as waste and everything else as earthworks.
      let [front, back] = [0, faces.length];
      for (let j = 0; j < N; j++)
        for (let i = 0; i < N; i++) {
          const a = j * (N + 1) + i;
          const d = mid[j * N + i]!;
          let k: number;
          if ((i / N) * 100 >= 100 - plan.open && d > 21.5) k = back -= 6;
          else {
            k = front;
            front += 6;
          }
          faces[k] = a;
          faces[k + 1] = faces[k + 4] = a + N + 1;
          faces[k + 2] = faces[k + 3] = a + 1;
          faces[k + 5] = a + N + 2;
        }
      mound.clearGroups();
      mound.addGroup(0, front, 0);
      mound.addGroup(back, faces.length - back, 1);
      for (const k of ["position", "aKind"] as const) mound.attributes[k]!.needsUpdate = true;
      mound.index!.needsUpdate = true;
      smoothNormals(spots, faces, mound.attributes.normal!.array as Float32Array);
      mound.attributes.normal!.needsUpdate = true;
      mound.computeBoundingSphere();
      const u = ground.unit;
      const lift = ground.metres.position.y;
      const line: THREE.Vector3[] = [];
      for (const [a, b, da, db] of [[-0.5, -0.5, 1, 0], [0.5, -0.5, 0, 1], [0.5, 0.5, -1, 0], [-0.5, 0.5, 0, -1]] as const)
        for (let i = 0; i < 40; i++) {
          const [x, zz] = put((a + 0.5 + (da * i) / 40) * N, (b + 0.5 + (db * i) / 40) * N);
          line.push(new THREE.Vector3((cx + x) * u, y((cx + x) * u, (cz + zz) * u) + 0.06, (cz + zz) * u));
        }
      edge.geometry.setFromPoints(line);
      pins.cell.at.set(cx * u, top(0, 0) * u + lift + 0.5, cz * u);
      crew?.go(0);
      pins.tank.at.set(yard.x * u, (yard.h + 7) * u + lift, yard.z * u);
      // Its label opens away from the cell.
      pins.tank.el.classList.toggle("left", sx < 0);
      if (moved) renderer.shadowMap.needsUpdate = true;
      return moved;
    };

    let drawn: number[] | undefined;
    /** Whether enough ground drains to the cell to be worth a label. */
    let plenty = false;
    redraw = () => {
      const moved = dig();
      const tint = reach.image.data as Uint8Array;
      if (moved || drawn !== out.uphill) {
        drawn = out.uphill;
        // Each sample shares its edge with its neighbours, so the boundary runs smoothly between them.
        const on = new Float32Array(GRID * GRID);
        for (const i of out.uphill) on[i] = 1;
        const { x: px, y: pz, z: half } = pit.value;
        for (let i = 0; i < on.length; i++) {
          const [x, zz] = spot(i);
          if (Math.max(Math.abs(x * METRES - px), Math.abs(zz * METRES - pz)) < half) on[i] = 1;
        }
        for (let j = 0; j < GRID; j++)
          for (let i = 0; i < GRID; i++) {
            let [sum, all] = [0, 0];
            for (let b = -1; b <= 1; b++)
              for (let a = -1; a <= 1; a++) {
                if (i + a < 0 || j + b < 0 || i + a >= GRID || j + b >= GRID) continue;
                const k = (2 - Math.abs(a)) * (2 - Math.abs(b));
                sum += on[(j + b) * GRID + i + a]! * k;
                all += k;
              }
            // Red for what drains to the cell; green holds the traced footprint.
            tint[(j * GRID + i) * 4] = Math.round((sum / all) * 255);
            tint[(j * GRID + i) * 4 + 3] = 255;
          }
        reach.needsUpdate = true;
        // A stream's width goes with the square root of its flow. This is for 30 mm in a day, a quarter of it running off.
        const wide = (m2: number) => 2.25 * Math.sqrt((m2 * 0.03 * 0.25) / 86_400);
        const lines = courses(ground.land, below, out.uphill, GRID, 4);
        const runs = lines.map((c) => ({ pts: c.pts, half: c.area.map(wide) }));
        if (plan.divert > 0 && out.uphill.length > 8) {
          const r = half + 8;
          const ditch: [number, number][] = [];
          for (let k = 0; k <= 96; k++) {
            const a = (k / 96) * Math.PI * 2;
            const m = Math.max(Math.abs(Math.cos(a)), Math.abs(Math.sin(a)));
            const q = r / Math.max(m, 0.77);
            ditch.push([clamp(px + Math.cos(a) * q, -790, 790), clamp(pz + Math.sin(a) * q, -790, 790)]);
          }
          runs.push({ pts: ditch, half: ditch.map(() => wide((out.uphill_m2 * plan.divert) / 200)) });
        }
        for (const m of streams) m.geometry.dispose();
        const g = strips(ground.land, runs, 0.12);
        for (const m of streams) m.geometry = g;
      }
      const n = out.uphill.length;
      plenty = n > 60;
      pins.land.show = plenty && !closer;
      if (plenty) {
        // Well up the slope, where its label is clear of the cell's.
        const off = (i: number) => Math.hypot(spot(i)[0] - pit.value.x / METRES, spot(i)[1] - pit.value.y / METRES);
        const [mx, mz] = spot([...out.uphill].sort((a, b) => off(a) - off(b))[Math.floor(n * 0.72)]!);
        pins.land.at.set(mx, y(mx, mz) + 1.6, mz);
        $(pins.land.el, "b").textContent = `${hectares(out.uphill_m2)} hectares`;
      }
      if (closer && moved) approach(true);
      st.poke();
    };

    /* ---- Rain, drop by drop, in the air just in front of the lens ---- */
    const DROPS = narrow ? 3000 : 8000;
    /** Nothing thinner than this would show, and metres of air that are drawn. */
    const LEAST = 1;
    const DEEP = 8;
    const shower = (() => {
      const g = new THREE.InstancedBufferGeometry();
      g.setAttribute("position", new THREE.Float32BufferAttribute([-1, 0, 0, 1, 0, 0, 1, 1, 0, -1, 1, 0], 3));
      g.setIndex([0, 1, 2, 0, 2, 3]);
      const roll = rng(7);
      g.setAttribute("aSeed", new THREE.InstancedBufferAttribute(Float32Array.from({ length: DROPS * 4 }, () => roll()), 4));
      const m = new THREE.ShaderMaterial({
        transparent: true,
        depthTest: false,
        depthWrite: false,
        // A streak can lean either way across the picture.
        side: THREE.DoubleSide,
        uniforms: { uClock: { value: 0 }, uLens: { value: new THREE.Vector3() }, uSlope: { value: 4 }, uWind: { value: new THREE.Vector2(...WIND.toward).multiplyScalar(WIND.speed) }, uAlpha: { value: 0 } },
        // Size from the Marshall-Palmer spread for the day's rate, speed from size, streak from speed and a 1/60 s shutter.
        vertexShader: `attribute vec4 aSeed; uniform float uClock; uniform vec3 uLens; uniform float uSlope; uniform vec2 uWind; varying vec2 vAcross; varying float vThin;
float h1(float n){ return fract(sin(n) * 43758.5453); }
void main() {
  float mm = min(${LEAST.toFixed(1)} - log(max(1. - aSeed.w, 1e-4)) / uSlope, 6.);
  float fall = 9.65 - 10.3 * exp(-.6 * mm);
  /* Each drop crosses the picture for half a second, then another takes its place somewhere else. */
  float turn = uClock / .5 + aSeed.x * 7. + aSeed.w * 13.;
  float k = floor(turn), f = fract(turn) - .5;
  vec3 r = vec3(h1(aSeed.x * 91.7 + k * 1.31), h1(aSeed.y * 57.3 + k * 2.17), h1(aSeed.z * 33.9 + k * .73));
  float z = max(1.6, ${DEEP.toFixed(1)} * pow(r.z, 1. / 3.));
  vec3 p = vec3((r.x * 2. - 1.) * uLens.x * 1.15 * z, (r.y * 2. - 1.) * uLens.y * 1.25 * z, -z);
  vec3 v = mat3(viewMatrix) * vec3(uWind.x, -fall, uWind.y);
  p += v * f * .5;
  vec4 a = projectionMatrix * vec4(p, 1.), b = projectionMatrix * vec4(p - v / 60., 1.);
  vec2 along = normalize((b.xy / b.w - a.xy / a.w) * vec2(uLens.x / uLens.y, 1.) + 1e-6);
  vec2 side = vec2(-along.y, along.x) / vec2(uLens.x / uLens.y, 1.);
  /* uLens.z is one pixel, in half-heights of the picture. */
  float wide = mm * .0005 / (uLens.y * z), drawn = max(wide, uLens.z * .6);
  vThin = min(1., wide / drawn * 1.8) * smoothstep(.5, .4, abs(f));
  vAcross = vec2(position.x, position.y);
  gl_Position = mix(a, b, position.y);
  gl_Position.xy += side * position.x * drawn * gl_Position.w;
}`,
        fragmentShader: `uniform float uAlpha; varying vec2 vAcross; varying float vThin;
void main() { gl_FragColor = vec4(.80,.88,.94, uAlpha * vThin * (1. - vAcross.x * vAcross.x) * smoothstep(0., .25, vAcross.y) * smoothstep(1., .6, vAcross.y)); }`,
      });
      const mesh = new THREE.Mesh(g, m);
      mesh.frustumCulled = false;
      mesh.renderOrder = 20;
      return { mesh, g, u: m.uniforms as Record<"uClock" | "uSlope" | "uAlpha", THREE.IUniform<number>> & { uLens: THREE.IUniform<THREE.Vector3> } };
    })();
    scene.add(shower.mesh);
    const haze = new THREE.Fog("#77858d", 1, 2);
    scene.fog = haze;

    /* Drag the cell; anywhere else, the ground turns. */
    let grab = false;
    /** From the cell's centre to where it was picked up, in pixels, so that it doesn't jump to the pointer. */
    const grip = { x: 0, y: 0 };
    const middle = new THREE.Vector3();
    const centre = () => {
      const box = st.canvas.getBoundingClientRect();
      const [mx, mz] = [pit.value.x / METRES, pit.value.y / METRES];
      middle.set(mx, y(mx, mz), mz).project(st.camera);
      return { x: box.left + ((middle.x + 1) / 2) * box.width, y: box.top + ((1 - middle.y) / 2) * box.height };
    };
    const beneath = (x: number, y: number) => ground.hit(st.ray({ clientX: x, clientY: y }).ray);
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
        // Whoever takes hold of the scene steers it from then on.
        guided = false;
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
      const p = beneath(event.clientX - grip.x, event.clientY - grip.y);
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
        pic.set([c.r * 255, c.g * 255, c.b * 255, 255], (((REACH - n) / EVERY) * heatSide + (e + REACH) / EVERY) * 4);
      }
      heat.needsUpdate = true;
      hot.value = 1;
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
      hot.value = 0;
      pins.best.show = false;
      pins.cell.show = true;
      st.poke();
    };

    /* Down beside the tank, and back up. */
    const lens = document.createElement("button");
    lens.type = "button";
    lens.className = "lens";
    $(root, "[data-scene]").append(lens);
    beside = () => {
      const [tx, tz] = [yard.x / METRES, yard.z / METRES];
      const side = yard.x > pit.value.x ? 1 : -1;
      return { az: side > 0 ? 38 : -30, el: 21, back: narrow ? 21 : 17.5, target: [tx - side * 0.7, y(tx, tz) + 0.55, tz] };
    };
    approach = (on) => {
      closer = on;
      pins.land.show = plenty && !on;
      // On a phone its label would sit under the way back.
      if (narrow) pins.cell.show = !on && !hot.value;
      ground.near(yard.x, yard.z, on ? (narrow ? 90 : 190) : 0);
      lens.textContent = on ? "Back to the whole site" : "Closer: the tank and tankers";
      lens.setAttribute("aria-pressed", String(on));
      const { shift: _, ...to } = on ? beside() : whole(st.size[0] / st.size[1], st.size[0]);
      st.look(to);
    };
    lens.addEventListener("click", () => {
      guided = false;
      approach(!closer);
      st.watch(closer);
    });
    lens.textContent = "Closer: the tank and tankers";
    lens.setAttribute("aria-pressed", "false");
    rest = () => {
      sparse = true;
      stand();
      approach(false);
    };

    /* Every frame. */
    const [bright, grey] = [new THREE.Color(FAIR.sunColor), new THREE.Color(OVERCAST.sunColor)];
    // Under cloud the light comes evenly from a grey sky, so a grey one takes over from the blue as the rain sets in.
    const cloud = new THREE.HemisphereLight("#e3e6e6", "#5f5a4c", 0);
    scene.add(cloud);
    let seen = 0;
    let fillShown = 0;
    let shaded = 0;
    let gone = 0;
    const eye = new THREE.Vector3();
    const drive = (dt: number, hauls: boolean) => {
      if (!way) return;
      const last = way.x.length - 1;
      const land = ground.land;
      let loading = 0;
      lorries.forEach((t, k) => {
        const on = hauls && k < plan.trucks;
        if (on && t.home) {
          // The first is already on its way in when the plant goes down.
          t.home = false;
          t.at = k === 0 ? Math.max(0, way!.stop - 70) : Math.max(0, way!.stop - 70 - k * 95);
          t.speed = 5;
          t.wait = 0;
        }
        t.rig.group.visible = !t.home;
        if (t.home) return;
        const { stop } = way!;
        const togo = stop - t.at;
        if (t.wait > 0) {
          t.wait -= dt;
          loading = Math.max(loading, clamp(Math.min((9 - t.wait) / 2.4, t.wait / 2.4), 0, 1));
          t.speed = 0;
        } else {
          // 22 mph on the haul road, walking pace round the tanks, and never nearer than a length to the one ahead.
          let want = Math.abs(way!.bend[Math.round(clamp(t.at + 8, 0, last))]!) > 0.02 ? 4 : 10;
          if (togo > 0 && togo < 60) want = Math.min(want, Math.sqrt(2 * 0.7 * Math.max(0, togo)));
          for (const o of lorries) if (o !== t && !o.home && o.at > t.at && o.at - t.at < 34) want = Math.min(want, Math.max(0, (o.at - t.at - 21) * 0.4));
          t.speed += clamp(want - t.speed, -2.2 * dt, 0.9 * dt);
          const from = t.at;
          t.at = Math.min(last, t.at + t.speed * dt);
          if (from < stop && togo < 0.25 && hauls) t.wait = 9;
          if (t.at >= last - 1) {
            t.at = 0;
            t.speed = 8;
            t.home = !hauls;
          }
        }
        const i = Math.min(last - 1, Math.floor(t.at));
        const f = t.at - i;
        const of = (a: Float32Array) => a[i]! + (a[i + 1]! - a[i]!) * f;
        const [x, zz, yaw] = [of(way!.x), of(way!.z), of(way!.yaw)];
        const ahead = heightAt(land, x + Math.sin(yaw) * 4.3, zz + Math.cos(yaw) * 4.3);
        const behind = heightAt(land, x - Math.sin(yaw) * 6, zz - Math.cos(yaw) * 6);
        t.rig.group.position.set(x, heightAt(land, x, zz) + 0.12, zz);
        t.rig.group.rotation.set(-Math.atan2(ahead - behind, 10.3), yaw, 0);
        const bend = of(way!.bend);
        t.rig.set({ steer: Math.atan(4.325 * bend), hitch: of(way!.tow) - yaw, distance: t.at + k * 3, lights: look > 0.4 });
      });
      rack?.set({ arm: loading });
    };
    let look = 0;
    tick = (dt, clock) => {
      if (!out) return;
      ground.step(dt);
      if (year.on) year.step(dt);
      seen += dt;
      if (guided && year.on && seen > 2.2 && !grab && !hot.value) {
        const now = day > out.start - 0.6 && day < out.start + Math.max(plan.days, 2) + 1.5 && (plan.days > 0 || out.short > 0);
        if (now !== closer) approach(now);
      }
      const d = Math.min(rain.length - 1, Math.floor(day));
      const mm = rain[d]! / 10;
      look += (clamp(mm / 14, 0, 1) - look) * glide(dt, 5);
      wet.value = look;
      rubbish.userData.waste.wet.value = look;
      // Cloud takes the sun first and the brightness with it.
      light.sun.intensity = mix(FAIR.sun, 0.7, look);
      light.sun.color.lerpColors(bright, grey, look);
      scene.environmentIntensity = mix(FAIR.sky, 0.3, look);
      cloud.intensity = 1.5 * look;
      renderer.toneMappingExposure = mix(FAIR.exposure, 0.84, look);

      // How far away the camera is decides what the shadows cover and how much air is in the way.
      eye.copy(st.camera.position);
      const away = eye.distanceTo(middle.set(yard.x / METRES, y(yard.x / METRES, yard.z / METRES), yard.z / METRES));
      const cover = away < 46 ? 1 : 2;
      if (cover !== shaded) {
        shaded = cover;
        if (cover === 1) light.shadowAt(middle.x, middle.y, middle.z, 11);
        else light.shadowAt(0, 0, 0, 73);
        renderer.shadowMap.needsUpdate = true;
      }
      // The day's rain falls evenly over it, as it does in the engine. Air full of it hides what is far off.
      const rate = mm / 24;
      gone += ((mm > 0.2 ? veil(rate, ACROSS * 1.25) : 0) - gone) * glide(dt, 5);
      const front = Math.max(1, eye.length() - SPAN * 0.66);
      haze.near = front;
      haze.far = front + (SPAN * 1.32) / Math.max(0.001, gone);
      haze.color.setRGB(0.19, 0.235, 0.265);

      const su = shower.u;
      const show = mm > 0.2 ? 1 : 0;
      su.uAlpha.value += (show * 0.62 - su.uAlpha.value) * glide(dt, 8);
      shower.mesh.visible = su.uAlpha.value > 0.01;
      if (shower.mesh.visible) {
        if (show) su.uSlope.value = slope(rate);
        const tall = Math.tan((st.camera.fov * Math.PI) / 360);
        const [w, h] = st.size;
        su.uLens.value.set((tall * w) / h, tall, 2 / (h * renderer.getPixelRatio()));
        su.uClock.value = clock;
        // Every drop that size in the air the lens takes in, as far as they are drawn.
        const air = (4 * tall * tall * (w / h) * DEEP ** 3) / 3;
        if (show) shower.g.instanceCount = Math.min(DROPS, Math.round(dropsPerCubicMetre(rate, LEAST) * air));
      }

      // Streams swell and shrink with the day's rain, and race while the year does.
      flow.uTime.value += dt * (closer || !year.on ? 1.6 : 34);
      flow.uPixel.value = ((2 * Math.tan((st.camera.fov * Math.PI) / 360)) / (st.size[1] * renderer.getPixelRatio() * 0.7)) * METRES;
      flow.uRate.value += (Math.sqrt(mm / 30) - flow.uRate.value) * glide(dt, 5);
      flow.uShow.value = 0.35 + 0.65 * look;
      soft.value += ((closer ? 0.12 : 0.62) - soft.value) * glide(dt, 3);
      crew?.go(reduced ? 0 : dt);

      // The tank and its tankers.
      const held = out.tank_hourly[Math.min(out.tank_hourly.length - 1, Math.floor(day * 24))]! / Math.max(1, plan.tank);
      fillShown += (held - fillShown) * glide(dt, 10);
      const over = out.daily.short[d]! > 0.05;
      const tone = over ? "#ff5a4d" : fillShown > 0.6 ? "#ffb454" : "#d4f53c";
      inside_.color.set(tone);
      mark.color.set(tone);
      for (const v of vessels) {
        if (!v.tank.group.visible) continue;
        const level = clamp(fillShown, 0, 1) * (TANK.height - 0.3);
        v.tank.set({ level });
        // Under two centimetres there is nothing to see, and an empty tank looks empty.
        v.liquid.visible = v.line.visible = level > 0.02;
        v.liquid.scale.y = Math.max(0.001, level);
        v.line.position.y = TANK.base + level;
      }
      $(pins.tank.el, "i").textContent = over ? `over by ${fmt(out.daily.short[d]!)} m³ today` : `${fmt(held * plan.tank)} of ${fmt(plan.tank)} m³`;
      pins.tank.el.dataset.tone = over ? "no" : "yes";
      $(pins.cell.el, "i").textContent = `${plan.open}% open face`;
      drive(dt, out.daily.hauled[d]! > 0);
      if (hot.value) hot.value = 0.92 + 0.08 * Math.sin(clock * 2.4);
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
    const ground = p.ground!;
    z = restore(unpack(bytes(ground.z)), GRID).map((v) => v + ground.low);
    rain = unpack(bytes(ground.rain));
    scrub.max = String(rain.length - 1);
    $(root, "[data-rain-year]").textContent = String(ground.year);
    below = engine.twin("terrain", { z }).below;
    Object.assign(plan, opens(z, below, "foot" in p ? p.foot : undefined));
    box.show(p);
    $(root, "[data-site]").textContent = siteLine(p);
    clear();
    rebuild(p);
    slots.set(String(plan.trucks));
    run();
    day = eve(out);
    today();
    calendar();
  }, "ground", root);
  await openScene();
  st?.poke();
}
