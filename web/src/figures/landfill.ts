/**
 * The hero scene: a landfill cell cut open along its length. The finished half on the left is capped and drawn on for
 * gas; rigs climb the haul road behind it, back up to the working face in the middle and walk their loads out; on the
 * right is the permitted room, with the offer drawn in it at its true share.
 *
 * models/landfill-cell.ts holds the shape and the traffic, in metres and seconds. Everything here moves in real time.
 */
import * as THREE from "three";
import { physics } from "../client/physics";
import { COMPACTOR, compacting, farCompactor, type Compactor } from "../models/compactor";
import { settle } from "../models/crawl";
import { dusty, fuse, fusing, movers } from "../models/fuse";
import { blowing, FLARE, flaring, makeHeader, makeWellhead, pipe, plantMats, SKID } from "../models/gasplant";
import { FLIGHTS, radius, Undulating } from "../models/gull-flight";
import { feathering, GLIDE, makeFlock, STAND, STANDING_HEIGHT } from "../models/gulls";
import { bar, beam, box, clamp01, cyl, mats, Noise3, paint, rng, smoothstep, v3 } from "../models/kit";
import {
  BACK, COMPACT, crestAt, during, EDGE, emptied, FACE, final, FRONT, ground, lifted, OPEN, PASSES, plot, REACH, RIGHT, room, type Room, ROUND, SCALE, SLOTS, surface, today, topOf, TRIPS, WELLS,
} from "../models/landfill-cell";
import { flooded, makeBores, makeLand, type Flood } from "../models/landfill-cell-land";
import { GOLDEN, outdoors, type Weather } from "../models/light";
import { compiled } from "../models/shaders";
import { slowly } from "../models/slowly";
import { makeForest, prepareTrees, SPECIES, type Placement, type Species } from "../models/trees";
import { heaped, LOAD, rigging, TRACTOR, TRAILER, type Rig } from "../models/truck";
import { unload, type Unloading } from "../models/unloading";
import { makeLitter, prepareWaste, wasteMaterial, type Litter } from "../models/waste";
import { clamp, mix } from "./lib";

/** Metres in one scene unit. The cameras, and the share card's, are set for a block 126 units long. */
export const METRES = 182 / 126;
/** The cut's place in the scene. */
const CUT = 24;
/** Where the round stands when the clock starts: one rig emptying, one backing in, one on the scale. */
const START = 47;
/** The moment the machines stand still at if there is no engine to move them. */
const STILL = START + 14;
/** Late afternoon, with the sun over the viewer's right shoulder: it lights the face, the cut and the far wall of the pit. */
const DAY: Weather = { ...GOLDEN, elevation: 29, azimuth: 126, turbidity: 3.4, rayleigh: 1.2, sun: 4.7, sunColor: "#ffe2bd", sky: 0.74, exposure: 0.68 };
const PAINTS = ["#7a2f2a", "#1f5a4c", "#274a72"];
const FLARE_AT = { x: -76, z: -45 };
/** Where the header comes in to the plant, from the skid's place beside the flare. */
const LEAD = { x: FLARE_AT.x - FLARE.gas.inlet + 3.4 + SKID.length + 0.2 + 2.6, z: FLARE_AT.z - 1.12 - SKID.pot.z };

export interface Landfill {
  scene: THREE.Scene;
  /** Fills the offer's share of the room, 0 to 1. With `now` it doesn't move there, it is there. */
  offer(share: number, colour: THREE.ColorRepresentation, now?: boolean): void;
  /** `t` is the scene's clock, seconds. */
  tick(dt: number, t: number): void;
  /** Where labels go, in the scene. */
  points: Record<"offer" | "outline" | "gas" | "work", THREE.Vector3>;
  /** Whether the viewer is down at the face. The machines there are then drawn whole, from the moment they are built. */
  closer(on: boolean): void;
  /** What is going on at `points.work`: a load coming off, with the short tons still aboard, or the compactor at the heaps. */
  work: { tons: number | null };
  /** Settles once everything stands in the scene. */
  ready: Promise<void>;
}

const pause = () => new Promise<void>((done) => setTimeout(done, 0));
const bump = new Noise3(23);

/* ---------- Waste on the working face ---------- */

/** How deep the open waste lies over the day's grade: ragged at its edges, flatter where the compactor has been. */
function spread(x: number, z: number): number {
  const edge = Math.min((x - OPEN.x0) / 5, (OPEN.x1 - 1.5 - x) / 5, (z - OPEN.z0) / 6) + 0.7 * bump.noise(x * 0.2, 9, z * 0.2) + 0.3 * bump.noise(x * 0.7, 11, z * 0.7);
  const kept = smoothstep(0, 0.4, edge);
  if (!kept) return -0.4;
  const rolled = smoothstep(PASSES.from - 5, PASSES.from - 1, z);
  // Nothing here is narrower than the mesh can follow, 0.42 m a step: finer bumps came out as facets, like shingles. The
  // picture of the waste has the smaller things in it.
  const rough = 0.12 * bump.noise(x * 0.4, 0, z * 0.4) + mix(0.2, 0.09, rolled) * bump.noise(x * 0.85, 3, z * 0.85);
  return (0.2 + rough) * kept - 0.4 * (1 - kept);
}
/** Ground under a wheel. */
const footing = (x: number, z: number) => surface(x, z) + lifted(x, z) + Math.max(0, x > OPEN.x0 && x < OPEN.x1 && z > OPEN.z0 ? spread(x, z) * 0.8 : 0);

interface Heap {
  /** x of the trailer's tail, or of the compactor's blade once it is pushing. */
  tail: number;
  blade: number;
  size: number;
}
/** What stands behind each place on the crest, at a moment of the round. */
function heapAt(slot: number, seconds: number): Heap {
  const t = ((seconds % ROUND) + ROUND) % ROUND;
  const trip = TRIPS[slot]!;
  const pushed = COMPACT.heaps[slot]!;
  const none = { tail: 0, blade: 1e9, size: 0 };
  if (t < trip.tips[0] || t > pushed.to) return none;
  const share = emptied(trip, t) / emptied(trip, 1e9);
  // The rig drives off and its heap stays.
  const tail = trip.pose(Math.min(t, trip.tips[1])).x + REACH;
  return { tail: Math.min(tail, FACE.crest - 0.5), blade: t > pushed.from ? COMPACT.pose(t).x + COMPACTOR.edgeZ : -1e9, size: smoothstep(0, 0.3, share) };
}
/** Height of a heap over the waste already there: it runs from the tail over the crest, and lies back at its own slope. */
function heapHigh(h: Heap, slot: number, x: number, z: number): number {
  if (!h.size) return 0;
  const off = (z - SLOTS[slot]!) / (2.5 + 0.5 * bump.noise(x * 0.35, slot, 1));
  const last = FACE.crest + 4.5 + bump.noise(z * 0.6, slot, 4);
  const along = smoothstep(h.tail - 0.1, h.tail + 2.4, x) * smoothstep(last, last - 5.4, x);
  const lumps = 1 + 0.22 * bump.noise(x * 0.9, 20 + slot, z * 0.9) + 0.12 * bump.noise(x * 2.3, 30 + slot, z * 2.3);
  let y = 2.15 * h.size * along * Math.exp(-(off ** 4) * 0.8 - off * off * 0.35) * lumps;
  if (h.blade > -1e8) {
    // What the blade has reached is spread behind it, and some of it rides ahead.
    const d = x - h.blade;
    y = y * smoothstep(-0.3, 1.2, d) + 0.95 * Math.exp(-(((d - 1.3) / 1.1) ** 2)) * Math.exp(-(off ** 4)) * smoothstep(PASSES.low + 6, 4, h.blade) * smoothstep(FACE.crest - 9, FACE.crest - 4, h.blade);
  }
  return y;
}

/* ---------- Light that is drawn, not lit ---------- */

const LINE_GLSL = `
float gridLine(float v, float every, float w) {
  float f = abs(fract(v / every - 0.5) - 0.5) * every;
  float px = max(fwidth(v), 1e-4);
  return (1.0 - smoothstep(px * w * 0.5, px * w * 0.5 + px, f)) * (1.0 - smoothstep(every * 0.12, every * 0.4, px));
}`;
/** A line as wide on the screen as `px` thousandths of its distance, whatever the camera does. */
function wire(points: THREE.Vector3[], px: number, uniforms: Record<string, THREE.IUniform>): THREE.Mesh {
  const curve = new THREE.CatmullRomCurve3(points, false, "centripetal");
  const g = new THREE.TubeGeometry(curve, points.length * 2, 1, 6);
  const [p, n] = [g.getAttribute("position"), g.getAttribute("normal")];
  for (let i = 0; i < p.count; i++) p.setXYZ(i, p.getX(i) - n.getX(i), p.getY(i) - n.getY(i), p.getZ(i) - n.getZ(i));
  const m = new THREE.ShaderMaterial({
    transparent: true,
    depthWrite: false,
    uniforms: { ...uniforms, uPx: { value: px / 1000 } },
    vertexShader: `
uniform float uPx;
varying float vRim;
void main() {
  float far_ = -(modelViewMatrix * vec4(position, 1.0)).z * ${METRES.toFixed(4)};
  vec4 v = modelViewMatrix * vec4(position + normal * uPx * far_, 1.0);
  vRim = abs(normalize(normalMatrix * normal).z);
  gl_Position = projectionMatrix * v;
  gl_Position.z -= 0.0004 * gl_Position.w;
}`,
    fragmentShader: `
uniform vec3 uLine; uniform float uBright;
varying float vRim;
void main() {
  gl_FragColor = vec4(uLine, uBright * smoothstep(0.0, 0.75, vRim));
  #include <colorspace_fragment>
}`,
  });
  const mesh = new THREE.Mesh(g, m);
  mesh.renderOrder = 7;
  mesh.frustumCulled = false;
  return mesh;
}

/* ---------- The scene ---------- */

/** `small` leaves out what a phone would neither show nor thank us for. */
export function landfill(renderer: THREE.WebGLRenderer, small = false): Landfill {
  // The rigs' trips and the compactor's round, if no one has worked them out yet (hero.ts does, a step at a time).
  plot();
  const scene = new THREE.Scene();
  const light = outdoors(renderer, scene, DAY, small ? 1024 : 2048);
  light.sky.visible = false;
  light.shadowAt(0, 2, CUT - 34, 66);
  // Scene units are big here, and the bias is in them.
  light.sun.shadow.normalBias = 0.07;
  const photographed = prepareWaste(renderer);

  /** Everything below is in metres, on the axes of models/landfill-cell.ts. */
  const land = new THREE.Group();
  land.scale.setScalar(1 / METRES);
  land.position.z = CUT - FRONT / METRES;
  land.updateMatrixWorld(true);
  scene.add(land);

  const tint = { value: new THREE.Color("#cdef35") };
  const flood: Flood = { uLevel: { value: FACE.floor as number }, uTint: tint, uFlood: { value: 1 } };
  /** Found when the first offer comes, which is not in the same task as the rest of the setup. */
  let space: Room | undefined;

  /* The offer and the permitted outline. */
  const points = { offer: new THREE.Vector3(), outline: new THREE.Vector3(), gas: new THREE.Vector3(), work: new THREE.Vector3() };
  const work: Landfill["work"] = { tons: null };
  /** The rig that has been emptying longest is the one to watch, and between rounds the compactor is: then it is -1. */
  const watched = (day: number) => (film ? TRIPS.findIndex((trip) => ((s) => s > trip.tips[0] - 4 && s < trip.tips[1] + 2)(during(trip, day))) : 0);
  const watch = (day: number) => {
    const rig = TRIPS[watched(day)];
    if (!rig) {
      const { x, z } = COMPACT.pose(day);
      put(points.work, x, footing(x, z) + 3.6, z);
      work.tons = null;
      return;
    }
    const s = during(rig, day);
    const { x, z } = rig.pose(s);
    put(points.work, x + REACH, footing(x + REACH - 2, z) + TRAILER.railY, z);
    work.tons = film ? film.aboard(s - rig.tips[0]) : null;
  };
  const put = (v: THREE.Vector3, x: number, y: number, z: number) => v.set(x, y, z).applyMatrix4(land.matrixWorld);
  let level: number = FACE.floor;
  let goal: number = FACE.floor;
  const hue = new THREE.Color("#cdef35");
  const time = { value: 0 };
  const overlay = () => {
    const step = small ? 1.5 : 1.05;
    const x0 = FACE.crest - 7;
    const [nx, nz] = [Math.round((EDGE.right + 1 - x0) / step), Math.round((FRONT - EDGE.back) / step)];
    const g = new THREE.PlaneGeometry(EDGE.right + 1 - x0, FRONT - EDGE.back, nx, nz).rotateX(-Math.PI / 2).translate((EDGE.right + 1 + x0) / 2, 0, (FRONT + EDGE.back) / 2);
    const p = g.getAttribute("position");
    const [span, n] = [new Float32Array(p.count * 2), g.getAttribute("normal")];
    for (let i = 0; i < p.count; i++) {
      const [x, z] = [p.getX(i), p.getZ(i)];
      const [low, high] = [today(x, z), final(x, z)];
      // A hand above both, so that neither fights the ground it lies on.
      span.set([low + 0.12, high + 0.02], i * 2);
      p.setY(i, high);
      const e = 0.6;
      const [dx, dz] = [(final(x + e, z) - final(x - e, z)) / (2 * e), (final(x, z + e) - final(x, z - e)) / (2 * e)];
      const m = Math.hypot(dx, 1, dz);
      n.setXYZ(i, -dx / m, 1 / m, -dz / m);
    }
    g.setAttribute("aSpan", new THREE.BufferAttribute(span, 2));
    const both = { transparent: true, depthWrite: false, side: THREE.DoubleSide } as const;
    const lid = new THREE.Mesh(
      g,
      new THREE.ShaderMaterial({
        ...both,
        uniforms: { uLevel: flood.uLevel, uTint: tint, uTime: time },
        vertexShader: `
attribute vec2 aSpan; uniform float uLevel;
varying vec2 vSpan; varying vec3 vAt;
void main() {
  vSpan = aSpan;
  vAt = vec3(position.x, min(aSpan.y, uLevel), position.z);
  gl_Position = projectionMatrix * modelViewMatrix * vec4(vAt, 1.0);
}`,
        fragmentShader: `
uniform float uLevel; uniform vec3 uTint; uniform float uTime;
varying vec2 vSpan; varying vec3 vAt;
${LINE_GLSL}
void main() {
  float over = min(vSpan.y, uLevel) - vSpan.x;
  float px = max(fwidth(over), 0.01);
  if (over < -px) discard;
  float deep = 1.0 - exp(-max(0.0, over) / 6.0);
  float lines = max(gridLine(vAt.x, 10.0, 1.0), gridLine(vAt.z, 10.0, 1.0));
  float shore = 1.0 - smoothstep(px * 1.0, px * 2.6 + 0.05, over);
  float sweep = pow(0.5 + 0.5 * sin((vAt.x + vAt.z * 0.45) * 0.085 - uTime * 0.7), 14.0);
  float slope = smoothstep(0.02, 0.2, uLevel - vSpan.y);
  float a = 0.12 + 0.20 * deep + 0.20 * lines + 0.10 * sweep + 0.55 * shore;
  a *= 1.0 - 0.30 * slope;
  vec3 c = mix(uTint, vec3(1.0), 0.10 + 0.25 * lines + 0.35 * shore + 0.2 * sweep);
  gl_FragColor = vec4(c, clamp(a, 0.0, 0.92) * smoothstep(-px, px, over));
  #include <colorspace_fragment>
}`,
      }),
    );
    lid.renderOrder = 4;
    const glass = new THREE.Mesh(
      g,
      new THREE.ShaderMaterial({
        ...both,
        vertexShader: `
attribute vec2 aSpan;
varying vec2 vSpan; varying vec3 vAt; varying vec3 vN; varying vec3 vView;
void main() {
  vSpan = aSpan;
  vAt = vec3(position.x, aSpan.y + 0.05, position.z);
  vec4 v = modelViewMatrix * vec4(vAt, 1.0);
  vN = normalMatrix * normal;
  vView = -v.xyz;
  gl_Position = projectionMatrix * v;
}`,
        fragmentShader: `
varying vec2 vSpan; varying vec3 vAt; varying vec3 vN; varying vec3 vView;
${LINE_GLSL}
void main() {
  float room = vSpan.y - vSpan.x;
  if (room < 0.0) discard;
  float facing = abs(dot(normalize(vN), normalize(vView)));
  float rim = pow(1.0 - facing, 3.0);
  float lines = max(gridLine(vAt.x, 10.0, 1.0), gridLine(vAt.z, 10.0, 1.0));
  float a = 0.030 + 0.20 * rim + 0.20 * lines;
  gl_FragColor = vec4(mix(vec3(0.62, 0.86, 0.72), vec3(0.93, 1.0, 0.80), lines), a * smoothstep(0.0, 0.8, room));
  #include <colorspace_fragment>
}`,
      }),
    );
    glass.renderOrder = 6;

    // The offer where the cut runs through it.
    const cols = Math.round((EDGE.right - x0) / 0.5);
    const [bp, bs, bi]: [number[], number[], number[]] = [[], [], []];
    for (let i = 0; i <= cols; i++) {
      const x = x0 + ((EDGE.right - x0) * i) / cols;
      for (const h of [0, 1]) {
        bp.push(x, h, FRONT + 0.08);
        bs.push(today(x, FRONT), final(x, FRONT));
      }
      if (i < cols) bi.push(i * 2, i * 2 + 2, i * 2 + 1, i * 2 + 1, i * 2 + 2, i * 2 + 3);
    }
    const bg = new THREE.BufferGeometry();
    bg.setAttribute("position", new THREE.Float32BufferAttribute(bp, 3));
    bg.setAttribute("aSpan", new THREE.Float32BufferAttribute(bs, 2));
    bg.setIndex(bi);
    const band = new THREE.Mesh(
      bg,
      new THREE.ShaderMaterial({
        ...both,
        uniforms: { uLevel: flood.uLevel, uTint: tint, uTime: time },
        vertexShader: `
attribute vec2 aSpan; uniform float uLevel;
varying vec2 vSpan; varying vec2 vAt;
void main() {
  vSpan = aSpan;
  float top = max(aSpan.x, min(aSpan.y, uLevel));
  vAt = vec2(position.x, mix(aSpan.x, top, position.y));
  gl_Position = projectionMatrix * modelViewMatrix * vec4(vAt, position.z, 1.0);
}`,
        fragmentShader: `
uniform float uLevel; uniform vec3 uTint; uniform float uTime;
varying vec2 vSpan; varying vec2 vAt;
${LINE_GLSL}
void main() {
  float top = min(vSpan.y, uLevel);
  if (top - vSpan.x < 0.0) discard;
  float px = max(fwidth(vAt.y), 0.01);
  float lifts = gridLine(uLevel - vAt.y, 3.4, 1.0) * step(px * 2.0, uLevel - vAt.y);
  float lip = 1.0 - smoothstep(px * 1.6, px * 2.8, top - vAt.y);
  float foot = 1.0 - smoothstep(px * 0.8, px * 2.0, vAt.y - vSpan.x);
  float glow = exp(-(top - vAt.y) / 3.2);
  float sweep = pow(0.5 + 0.5 * sin(vAt.x * 0.085 + ${(FRONT * 0.45 * 0.085).toFixed(3)} - uTime * 0.7), 14.0);
  float a = 0.24 + 0.22 * glow + 0.16 * lifts + 0.09 * sweep + 0.30 * foot;
  vec3 c = mix(uTint, vec3(1.0), 0.05 + 0.2 * lifts + 0.15 * glow);
  gl_FragColor = vec4(mix(c, vec3(1.0, 1.0, 0.93), lip * 0.8), mix(a, 1.0, lip * 0.95));
  #include <colorspace_fragment>
}`,
      }),
    );
    band.renderOrder = 5;
    band.frustumCulled = lid.frustumCulled = glass.frustumCulled = false;
    land.add(lid, band, glass);

    const edge = { uLine: { value: new THREE.Color("#ecffb4") }, uBright: { value: 1 } };
    const faint = { uLine: { value: new THREE.Color("#d9f3a8") }, uBright: { value: 0.5 } };
    // The outline is for the whole view. Down at the face it would only cross the waste.
    steps.push((dt) => {
      edge.uBright.value += ((near ? 0.12 : 1) - edge.uBright.value) * (1 - Math.exp(-dt * 2));
      faint.uBright.value = edge.uBright.value / 2;
    });
    const along = (from: number, to: number, count: number, at: (t: number) => THREE.Vector3) => Array.from({ length: count + 1 }, (_, i) => at(from + ((to - from) * i) / count));
    const crest = crestAt(FRONT);
    land.add(wire(along(crest, EDGE.right, 90, (x) => v3(x, final(x, FRONT) + 0.12, FRONT + 0.1)), small ? 1.15 : 0.9, edge));
    // Where the finished surface meets the ground, right and back, and where it turns down from its top.
    const c = EDGE.corner;
    const rim: THREE.Vector3[] = [
      ...along(FRONT, EDGE.back + c, 30, (z) => v3(EDGE.right, ground(EDGE.right + 0.05, z) + 0.12, z)),
      ...along(0.1, 1.5, 8, (a) => v3(EDGE.right - c + c * Math.cos(a), 0, EDGE.back + c - c * Math.sin(a))).map((q) => q.setY(ground(q.x, q.z - 0.05) + 0.12)),
      ...along(EDGE.right - c - 1, crestAt(EDGE.back), 40, (x) => v3(x, ground(x, EDGE.back - 0.05) + 0.12, EDGE.back)),
    ];
    land.add(wire(rim, small ? 0.6 : 0.45, faint));
    land.add(wire(along(FRONT, EDGE.back, 40, (z) => v3(crestAt(z), final(crestAt(z), z) + 0.14, z)), small ? 0.6 : 0.45, faint));
    put(points.outline, 24, final(24, -4), -4);
    put(points.gas, WELLS[1]![0], surface(...WELLS[1]!) + 1.9, WELLS[1]![1]);
  };
  const fill = (y: number) => {
    level = y;
    flood.uLevel.value = y;
    // The label stands on the cut face of the offer, under the middle of what shows of it.
    let [sum, weight] = [0, 0];
    for (let x = FACE.crest; x < EDGE.right; x += 1.5) {
      const t = Math.max(0, Math.min(final(x, FRONT), y) - today(x, FRONT));
      sum += x * t;
      weight += t;
    }
    const x = weight ? sum / weight : 52;
    const low = today(x, FRONT);
    put(points.offer, x, low + Math.max(0.2, (Math.min(final(x, FRONT), y) - low) * 0.5), FRONT + 0.1);
  };

  /** Whether the viewer is down at the working face. */
  let near = false;
  let bury: (() => Promise<void>) | undefined;

  /* ---------- Moving things ---------- */
  const steps: ((dt: number, t: number, day: number) => void)[] = [];

  /** The waste itself: the face, the three heaps on it, and what lies about. */
  const waste = () => {
    const step = small ? 0.62 : 0.42;
    const [x0, x1, z0, z1] = [OPEN.x0 - 0.5, OPEN.x1 + 0.5, OPEN.z0 - 0.5, FRONT];
    const [nx, nz] = [Math.round((x1 - x0) / step), Math.round((z1 - z0) / step)];
    const g = new THREE.PlaneGeometry(x1 - x0, z1 - z0, nx, nz).rotateX(-Math.PI / 2).translate((x0 + x1) / 2, 0, (z0 + z1) / 2);
    const [p, n] = [g.getAttribute("position"), g.getAttribute("normal")];
    const lies = new Float32Array(p.count);
    const density = new THREE.BufferAttribute(new Float32Array(p.count), 1);
    const packed = new Float32Array(p.count);
    for (let i = 0; i < p.count; i++) {
      const [x, z] = [p.getX(i), p.getZ(i)];
      lies[i] = surface(x, z) + spread(x, z);
      packed[i] = mix(665, 815, smoothstep(PASSES.from - 6, PASSES.from, z)) + 90 * bump.noise(x * 0.3, 2, z * 0.3) - 110 * smoothstep(PASSES.low, OPEN.x1, x);
      density.array[i] = packed[i]!;
      p.setY(i, lies[i]!);
    }
    g.setAttribute("density", density);
    g.computeVertexNormals();
    const mesh = new THREE.Mesh(g, flooded(wasteMaterial(), flood, false));
    mesh.receiveShadow = mesh.castShadow = true;
    land.add(mesh);
    // The points under each heap, and their neighbors for the slope there.
    const W = nx + 1;
    const patches = SLOTS.map((s) => {
      const out: number[] = [];
      for (let i = 0; i < p.count; i++) if (Math.abs(p.getZ(i) - s) < 4.4 && p.getX(i) < 14 && i % W > 0 && i % W < nx && i >= W && i < p.count - W) out.push(i);
      return out;
    });
    const highs = new Float32Array(p.count);

    const kinds = { scrap: 6, bottle: 0, can: 0, bag: 27, box: 14, card: 15, torn: 17, film: 9, pallet: 2, cushion: 3, timber: 5, tyre: 2 };
    const count = small ? 170 : 330;
    const falling = 30;
    const litter = makeLitter(count + falling, 12, { grain: small ? 0.16 : 0.12, kinds });
    litter.group.traverse((x) => (x.castShadow = false));
    land.add(litter.group);
    const r = rng(31);
    interface Lying {
      i: number;
      slot: number;
      x: number;
      z: number;
      yaw: number;
      sink: number;
      crush: number;
      shown: boolean;
    }
    const lying: Lying[] = [];
    for (let i = 0; i < count; i++) {
      const lot = r();
      const slot = lot < 0.5 ? i % 3 : -1;
      let [x, z] = [0, 0];
      if (slot >= 0) [x, z] = [FACE.crest - 6 + r() * 10, SLOTS[slot]! + (r() + r() - 1) * 3];
      // Wind carries film and paper down the covered slope, as far as the screens and past them.
      else if (lot > 0.9) [x, z] = [mix(OPEN.x1, 52, r() ** 1.6), mix(-30, FRONT - 2, r())];
      else [x, z] = [mix(OPEN.x0 + 4, OPEN.x1 - 4, r()), mix(OPEN.z0 + 4, FRONT - 1, r())];
      const rolled = z > PASSES.from - 2 && x < OPEN.x1;
      const l: Lying = { i, slot, x, z, yaw: r() * 6.3, sink: rolled ? 0.45 : 0.2, crush: rolled ? 0.85 : 0.3 * r(), shown: false };
      lying.push(l);
      if (slot < 0) litter.lay(i, { ...l, y: surface(x, z) + Math.max(0, x < OPEN.x1 ? spread(x, z) : 0) });
    }
    /** Pieces on their way down from a trailer's floor: they start with the load's face and fall as things do. */
    const drops = Array.from({ length: falling }, (_, k) => ({ i: count + k, rig: k % 3, from: r(), across: r() * 2 - 1, high: r(), turn: r() * 6.3, spin: 1.5 + 3 * r() }));
    /* Down at the face the picture of waste gives way to the waste: hundreds of pieces to a heap, and what was rolled in. */
    interface Piece {
      x: number;
      z: number;
      yaw: number;
      lean: THREE.Vector3;
      sink: number;
      crush: number;
    }
    const thick: { litter: Litter; pieces: Piece[] }[] = [];
    const normal = v3();
    /** Which way the waste faces, with heap `k` on it. */
    const facing = (x: number, z: number, h?: Heap, k = 0) => {
      const high = (a: number, b: number) => surface(a, b) + spread(a, b) + (h ? heapHigh(h, k, a, b) : 0);
      return normal.set(high(x - 0.3, z) - high(x + 0.3, z), 0.6, high(x, z - 0.3) - high(x, z + 0.3)).normalize();
    };
    const pile = ({ litter: l, pieces }: (typeof thick)[number], h: Heap, k: number) => {
      pieces.forEach((o, i) => {
        const y = heapHigh(h, k, o.x, o.z);
        if (y < 0.1) return l.hide(i);
        // At its foot a heap is one piece deep, and they lie flatter there.
        const deep = smoothstep(0.1, 0.9, y);
        l.lay(i, { ...o, y: surface(o.x, o.z) + spread(o.x, o.z) + y, normal: facing(o.x, o.z, h, k).addScaledVector(o.lean, 0.25 + 0.75 * deep).normalize() });
      });
      l.flush();
    };
    bury = async () => {
      const r = rng(57);
      const lean = (by: number) => v3(r() - 0.5, r() - 0.5, r() - 0.5).multiplyScalar(2 * by);
      // Evenly spread, with no two in the same place: the additive recurrence of the plastic number.
      const even = (i: number) => [(0.5 + i * 0.7548776662) % 1, (0.5 + i * 0.569840291) % 1] as const;
      for (const [k, slot] of SLOTS.entries()) {
        await pause();
        const pieces = Array.from({ length: small ? 170 : 560 }, (_, i): Piece => {
          const [u, v] = even(i);
          return { x: FACE.crest - 7.5 + 12.5 * u, z: slot + 6.6 * (v - 0.5), yaw: r() * 6.3, lean: lean(0.6), sink: 0.25 + 0.3 * r(), crush: 0.35 * r() };
        });
        const l = makeLitter(pieces.length, 40 + k, { grain: 0.05 });
        l.group.visible = false;
        land.add(l.group);
        thick.push({ litter: l, pieces });
      }
      await pause();
      const rolled = makeLitter(small ? 260 : 1500, 63, { grain: 0.08, dirt: 0.55 });
      rolled.group.traverse((x) => (x.castShadow = false));
      rolled.group.visible = false;
      for (let i = 0; i < rolled.count; i++) {
        const [u, v] = even(i);
        const [x, z] = [mix(OPEN.x0 + 2, OPEN.x1 - 2, u), mix(OPEN.z0 + 2, FRONT - 0.5, v)];
        rolled.lay(i, { x, z, y: surface(x, z) + spread(x, z), normal: facing(x, z).add(lean(0.07)).normalize(), yaw: r() * 6.3, sink: 0.5 + 0.3 * r(), crush: 0.75 + 0.25 * r() });
      }
      rolled.flush();
      land.add(rolled.group);
      thick.push({ litter: rolled, pieces: [] });
    };
    /** Whether those pieces are out. */
    let sharp = false;

    const at = new THREE.Matrix4();
    const [q, e] = [new THREE.Quaternion(), new THREE.Euler()];
    const [was, one] = [SLOTS.map(() => ""), v3(1, 1, 1)];
    let due = 0;
    steps.push((_, t, day) => {
      const heaps = SLOTS.map((_, k) => heapAt(k, day));
      if (sharp !== (near && thick.length > SLOTS.length)) {
        sharp = !sharp;
        for (const l of thick) l.litter.group.visible = sharp;
        litter.detail(sharp ? 0.03 : small ? 0.16 : 0.12);
        if (sharp) was.fill("-");
        due = t;
      }
      // The heaps grow a few centimetres a second; five looks at them in that time are plenty.
      if (t >= due || t < due - 1) {
        due = t + 0.2;
        let moved = false;
        heaps.forEach((h, k) => {
          const now = h.size ? `${h.tail.toFixed(2)} ${h.blade.toFixed(1)} ${h.size.toFixed(2)}` : "";
          if (now === was[k]) return;
          was[k] = now;
          moved = true;
          const list = patches[k]!;
          for (const i of list) {
            const y = heapHigh(h, k, p.getX(i), p.getZ(i));
            highs[i] = y;
            p.setY(i, lies[i]! + y);
            density.array[i] = mix(packed[i]!, 380, smoothstep(0.1, 0.8, y));
          }
          for (const i of list) {
            const [dx, dz] = [p.getY(i + 1) - p.getY(i - 1), p.getY(i + W) - p.getY(i - W)];
            const [hx, hz] = [p.getX(i + 1) - p.getX(i - 1), p.getZ(i + W) - p.getZ(i - W)];
            const m = Math.hypot(dx / hx, 1, dz / hz);
            n.setXYZ(i, -dx / hx / m, 1 / m, -dz / hz / m);
          }
          for (const l of lying) {
            if (l.slot !== k) continue;
            const y = heapHigh(h, k, l.x, l.z);
            const shown = y > 0.35;
            if (shown) litter.lay(l.i, { ...l, y: surface(l.x, l.z) + spread(l.x, l.z) + y });
            else if (l.shown) litter.hide(l.i);
            l.shown = shown;
          }
          if (sharp) pile(thick[k]!, h, k);
        });
        if (moved) p.needsUpdate = n.needsUpdate = density.needsUpdate = true;
      }
      for (const d of drops) {
        const trip = TRIPS[d.rig]!;
        const s = during(trip, day);
        const h = heaps[d.rig]!;
        // Each piece comes off the floor once a stroke, as the load behind it goes over the edge.
        const f = s > trip.tips[0] && s < trip.tips[1] ? (film?.since(s - trip.tips[0], d.from) ?? Infinity) : Infinity;
        if (f > 1.6) {
          litter.hide(d.i);
          continue;
        }
        const pose = trip.pose(s);
        const tail = pose.x + REACH;
        const top = footing(pose.x + REACH - 2, pose.z) + TRAILER.floorY + d.high * 1.9;
        const x = tail + 0.25 + d.high * 0.3;
        const z = pose.z + d.across * 1.05;
        const land_ = surface(x, z) + spread(x, z) + heapHigh(h, d.rig, x + 0.8, z);
        const fall = Math.sqrt((2 * Math.max(0.1, top - land_)) / 9.81);
        if (f > fall + 0.5) {
          litter.hide(d.i);
          continue;
        }
        const down = Math.min(f, fall);
        e.set(d.turn + down * d.spin, d.turn * 2, down * d.spin * 0.6);
        litter.set(d.i, at.compose(v3(x + 0.35 * down, top - 0.5 * 9.81 * down * down, z), q.setFromEuler(e), one));
      }
      litter.flush();
    });
  };

  /** Paint for what crosses the edge of the block: it comes and goes grain by grain, over the last few metres. */
  const crossing = (color: THREE.MeshStandardMaterialParameters) => {
    const m = new THREE.MeshStandardMaterial({ roughness: 0.5, metalness: 0.08, ...color });
    const key = `crossing:${color.vertexColors ? 1 : 0}`;
    m.customProgramCacheKey = () => key;
    m.onBeforeCompile = (s) => {
      s.uniforms.uTo = { value: land.matrixWorld.clone().invert() };
      s.vertexShader = s.vertexShader.replace("#include <common>", "#include <common>\nuniform mat4 uTo; varying vec3 vOn;").replace(
        "#include <begin_vertex>",
        `#include <begin_vertex>
#ifdef USE_INSTANCING
vOn = (uTo * modelMatrix * instanceMatrix * vec4(transformed, 1.0)).xyz;
#else
vOn = (uTo * modelMatrix * vec4(transformed, 1.0)).xyz;
#endif`,
      );
      s.fragmentShader = s.fragmentShader
        .replace("#include <common>", "#include <common>\nvarying vec3 vOn;\nfloat onHash(vec2 p) { return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))); }")
        .replace("#include <clipping_planes_fragment>", `#include <clipping_planes_fragment>\nif (min(${RIGHT.toFixed(1)} - vOn.x, ${FRONT.toFixed(1)} - vOn.z) / 4.5 < onHash(gl_FragCoord.xy)) discard;`);
    };
    return m;
  };

  /* From the far side of the site a machine is a mesh for each part that moves. Down at the face it has all its parts. */
  const whole: { compactor?: Compactor; rig?: Rig } = {};
  let building: Promise<void> | undefined;
  const bring = async () => {
    const add = async (group: THREE.Group) => {
      group.visible = false;
      land.add(group);
      // Its shaders are made ready while the other one still stands there.
      group.visible = true;
      const made = compiled(renderer, group, new THREE.PerspectiveCamera(), scene);
      group.visible = false;
      await made;
    };
    await bury?.();
    const compactor = await slowly(compacting());
    await add(compactor.group);
    whole.compactor = compactor;
    if (small) return;
    const rig = await slowly(rigging("walking-floor", PAINTS[0]));
    await add(rig.group);
    whole.rig = rig;
  };

  /** What the trailers' floors do, worked out by the engine while the land is made. */
  let film: Unloading | undefined;
  const filming = physics()
    .then((p) => p && slowly(unload(p)))
    .catch((error) => void console.warn("The trailers stand still.", error));

  /** Three rigs, every part drawn once for all of them. */
  const fleet = async () => {
    const coat = crossing({ vertexColors: true });
    const canvas = crossing({ color: "#2c3a33", roughness: 0.85, side: THREE.DoubleSide });
    // One after another and in steps, as the near rig is, so that no frame waits for all three (50 ms on a phone).
    const made: Rig[] = [];
    for (const c of PAINTS) made.push(await slowly(rigging("walking-floor", c, "light")));
    const lists = made.map((rig) => {
      const out: THREE.Object3D[] = [];
      rig.group.traverse((x) => void out.push(x));
      return out;
    });
    const first = made[0]!;
    const sheets = lists.map((list) => list.findIndex((x) => x instanceof THREE.Mesh && (x.geometry as THREE.BufferGeometry).type === "PlaneGeometry" && !(x instanceof THREE.InstancedMesh)));
    first.set({ tarp: 0.4 });
    const moving = movers(first.group, () => first.set({ steer: 0.2, hitch: 0.3, distance: 0.7, floor: [0.05, 0.1, 0.15], doors: 0.5, tarp: 0.7 }), 0);
    first.set({ steer: 0, hitch: 0, distance: 0, floor: [0.2, 0.2, 0.2], doors: 0, tarp: 0 });
    moving.delete(first.group);
    // Which of the parts move, by their place in the tree: it is the same tree for all three.
    fuse(first.group, moving, small ? 0.07 : 0.035, { keep: new Set([lists[0]![sheets[0]!]!]), material: coat });
    const parts: { mesh: THREE.InstancedMesh; nodes: THREE.Object3D[] }[] = [];
    const bodies: { mesh: THREE.InstancedMesh; node: THREE.Object3D }[] = [];
    lists[0]!.forEach((node, k) => {
      const mesh = node.children.find((c): c is THREE.Mesh => c instanceof THREE.Mesh && c.material === coat);
      if (!mesh) return;
      mesh.removeFromParent();
      const g = mesh.geometry as THREE.BufferGeometry;
      if (node === first.group) {
        // The cab wears each haulier's own color, and the rest of it is the same.
        const [from, col] = [dusty(new THREE.Color(PAINTS[0])), g.getAttribute("color")];
        made.forEach((rig, i) => {
          const own = new THREE.BufferGeometry();
          own.setAttribute("position", g.getAttribute("position"));
          own.setAttribute("normal", g.getAttribute("normal"));
          const paint_ = dusty(new THREE.Color(PAINTS[i]));
          const c = new Float32Array(col.array);
          for (let v = 0; v < c.length; v += 3) if (Math.abs(c[v]! - from.r) + Math.abs(c[v + 1]! - from.g) + Math.abs(c[v + 2]! - from.b) < 1e-4) c.set([paint_.r, paint_.g, paint_.b], v);
          own.setAttribute("color", new THREE.BufferAttribute(c, 3));
          bodies.push({ mesh: new THREE.InstancedMesh(own, coat, 1), node: rig.group });
        });
        return;
      }
      parts.push({ mesh: new THREE.InstancedMesh(g, coat, 3), nodes: lists.map((l) => l[k]!) });
    });
    // The other two keep their joints and lose their skins.
    made.slice(1).forEach((rig, i) => {
      const keep = lists[i + 1]![sheets[i + 1]!];
      lists[i + 1]!.forEach((x) => {
        if (x instanceof THREE.Mesh && x !== keep && x.visible && !hiddenAbove(x, rig.group)) x.removeFromParent();
      });
    });
    lists.forEach((l, i) => ((l[sheets[i]!] as THREE.Mesh).material = canvas));
    for (const { mesh } of [...parts, ...bodies]) {
      mesh.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
      mesh.castShadow = mesh.receiveShadow = true;
      mesh.frustumCulled = false;
      scene.add(mesh);
    }
    for (const rig of made) {
      // The bags on a load cast shadows only on the load.
      rig.group.traverse((x) => x instanceof THREE.InstancedMesh && (x.castShadow = false));
      land.add(rig.group);
    }

    const full = heaped(0.94);
    const shown = new Float32Array(full.length);
    const gone = new THREE.Matrix4().makeScale(0, 0, 0);
    const last = made.map(() => ({ moved: -1, tarp: -1 }));
    const closest = { moved: -1, tarp: -1, for: -1 };
    const slide = (LOAD.z1 - LOAD.z0) / (LOAD.nz - 1);
    steps.push((_, __, day) => {
      const at = near && whole.rig ? watched(day) : -1;
      if (whole.rig) whole.rig.group.visible = at >= 0;
      if (at >= 0 && closest.for !== at) {
        Object.assign(closest, { moved: -1, tarp: -1, for: at });
        whole.rig!.paint(PAINTS[at]!);
      }
      made.forEach((far, i) => {
        const trip = TRIPS[i]!;
        const t = during(trip, day);
        const on = t < trip.ends;
        far.group.visible = on && i !== at;
        if (!on) return;
        const rig = i === at ? whole.rig! : far;
        const p = trip.pose(t);
        const [sx, sz] = [Math.sin(p.yaw), Math.cos(p.yaw)];
        const [nose, back] = [footing(p.x + sx * TRACTOR.wheelbase, p.z + sz * TRACTOR.wheelbase), footing(p.x, p.z)];
        const pitch = Math.atan2(nose - back, TRACTOR.wheelbase);
        rig.group.position.set(p.x, back, p.z);
        rig.group.rotation.set(-pitch, p.yaw, 0, "YXZ");
        // The trailer hangs from the kingpin and stands on its own axles.
        const ty = p.yaw + p.hitch;
        const [kx, kz] = [p.x + sx * TRACTOR.kingpinZ, p.z + sz * TRACTOR.kingpinZ];
        const [ax, az] = [kx + Math.sin(ty) * TRAILER.tandem, kz + Math.cos(ty) * TRAILER.tandem];
        const lean = Math.atan2(back + pitch * TRACTOR.kingpinZ - footing(ax, az), -TRAILER.tandem);
        const run = t - trip.tips[0];
        const running = run > 0 && t < trip.tips[1];
        const open = smoothstep(...trip.opens, t);
        const tarp = t < trip.opens[1] ? 1 - open : 0;
        const state = i === at ? closest : last[i]!;
        rig.set({
          steer: p.steer, hitch: p.hitch, distance: p.rolled, trailerDistance: p.towed, floor: (running && film?.slats(run)) || [0, 0, 0],
          doors: open * (1 - smoothstep(...trip.shuts, t)), ...(tarp === state.tarp ? {} : { tarp }),
        });
        state.tarp = tarp;
        rig.trailer!.rotation.set(-(lean - pitch * Math.cos(p.hitch)), p.hitch, 0, "YXZ");
        // Under its tarp nobody sees the load.
        const out = tarp >= 1 || t > trip.tips[1] ? -2 : running && film ? film.carried(run) : 0;
        if (out !== state.moved && !(out > 0 && out - state.moved < 0.03 && out > state.moved)) {
          state.moved = out;
          if (out < -1) rig.setLoad(null);
          else {
            const s = out / slide;
            const [k, f] = [Math.floor(s), s - Math.floor(s)];
            for (let j = 0; j < LOAD.nz; j++)
              for (let c = 0; c < LOAD.nx; c++) shown[j * LOAD.nx + c] = mix(j + k < LOAD.nz ? full[(j + k) * LOAD.nx + c]! : 0, j + k + 1 < LOAD.nz ? full[(j + k + 1) * LOAD.nx + c]! : 0, f);
            rig.setLoad(shown, out);
          }
        }
        rig.group.updateMatrixWorld(true);
      });
      for (const { mesh, nodes } of parts) {
        nodes.forEach((x, i) => mesh.setMatrixAt(i, made[i]!.group.visible ? x.matrixWorld : gone));
        mesh.instanceMatrix.needsUpdate = true;
      }
      for (const { mesh, node } of bodies) {
        mesh.setMatrixAt(0, node.visible ? node.matrixWorld : gone);
        mesh.instanceMatrix.needsUpdate = true;
      }
    });
  };

  const compactor = async () => {
    const far = await slowly(farCompactor(small ? 0.13 : 0.095));
    land.add(far.group);
    steps.push((_, __, day) => {
      const c = (near && whole.compactor) || far;
      far.group.visible = c === far;
      if (whole.compactor) whole.compactor.group.visible = c !== far;
      const p = COMPACT.pose(day);
      // The rear wheels climb what the blade has left of a heap.
      const under = (x: number, z: number, front: boolean) =>
        footing(x, z) - 0.06 + SLOTS.reduce((s, _, k) => s + (Math.abs(z - SLOTS[k]!) < 4.4 && !front ? heapHigh(heapAt(k, day), k, x, z) : 0), 0);
      const pushing = COMPACT.heaps.some((h) => ((day % ROUND) + ROUND) % ROUND > h.from && ((day % ROUND) + ROUND) % ROUND < h.to);
      const uphill = p.speed > 0.05 && p.z > PASSES.from - 1 && !pushing;
      settle(c, p, under, { blade: pushing ? 0.02 : uphill ? 0.05 : 0.26 });
    });
  };

  /** What stands still: the gas plant, the wells and their pipes, the scale and its house, the litter screens. */
  const yard = async () => {
    const g = new THREE.Group();
    const y0 = ground(FLARE_AT.x, FLARE_AT.z);
    // The skid stands in line with the flare's inlet, and the header comes in to it from the field.
    const plant = new THREE.Group();
    plant.position.set(FLARE_AT.x, y0, FLARE_AT.z);
    plant.rotation.y = Math.PI / 2;
    const skid = await slowly(blowing({ light: true }));
    const [kx, kz] = [1.12, -FLARE.gas.inlet + 3.4 + SKID.length / 2 + 0.2];
    skid.group.position.set(kx, 0, kz);
    skid.group.rotation.y = Math.PI / 2;
    skid.group.updateMatrixWorld(true);
    const [suction, pressure] = [skid.ports.inlet.at, skid.ports.outlet.at].map((v) => v.clone().applyMatrix4(skid.group.matrix)) as [THREE.Vector3, THREE.Vector3];
    const [lx, lz] = [kx + SKID.pot.z, kz + SKID.length / 2 + 2.6];
    pipe(plant, plantMats.hdpe(), [v3(lx - 5.2, 0.2, lz), v3(lx, 0.2, lz), v3(lx, suction.y, lz), v3(lx, suction.y, suction.z)], SKID.main, { weld: false });
    pipe(plant, plantMats.gasPipe(), [pressure, v3(0, pressure.y, -FLARE.gas.inlet)], FLARE.gas.radius);
    plant.add(skid.group);
    g.add(plant);
    const lead = { x: FLARE_AT.x + lz, z: FLARE_AT.z - lx };
    g.add(makeHeader({ path: [[lead.x, FRONT - 1.2], [lead.x, 14], [lead.x, -8], [lead.x, -30], [lead.x, lead.z + 5.1]], surface, od: 0.324, light: true }).group);
    const head = makeWellhead({ light: true });
    head.set({ valve: 0.6 });
    for (const [x, z] of WELLS) {
      const w = head.group.clone(true);
      const right = x < lead.x;
      w.position.set(x, surface(x, z), z);
      w.rotation.y = right ? Math.PI : 0;
      g.add(w);
      const at = head.ports.lateral.at.clone().applyAxisAngle(new THREE.Vector3(0, 1, 0), w.rotation.y).add(w.position);
      const foot = surface(at.x, at.z) + 0.1;
      pipe(g, plantMats.hdpe(), [at, v3(at.x, foot, at.z), v3(at.x + (right ? 0.8 : -0.8), foot, at.z)], 0.07, { weld: false });
      const to = lead.x + (right ? -0.2 : 0.2);
      g.add(makeHeader({ path: [[at.x + (right ? 0.6 : -0.6), at.z], [mix(at.x, to, 0.5), at.z], [to, at.z]], surface, od: 0.168, light: true }).group);
    }
    weighing(g);
    screens(g);
    await slowly(fusing(g, new Set(), small ? 0.045 : 0.03));
    land.add(g);
    land.add(makeBores(WELLS.filter(([, z]) => z > FRONT - 1).map(([x]) => x)));
    // Nets, which let most of the light through.
    const net = new THREE.MeshStandardMaterial({ color: "#c9cfc8", roughness: 0.9, transparent: true, opacity: 0.3, side: THREE.DoubleSide, depthWrite: false });
    const nets = new THREE.InstancedMesh(new THREE.PlaneGeometry(4.9, 3.4), net, SCREENS.length);
    const m = new THREE.Matrix4();
    SCREENS.forEach(([x, z, yaw], i) => nets.setMatrixAt(i, m.compose(v3(x, surface(x, z) + 2.2, z), new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(0, 1, 0), yaw), v3(1, 1, 1))));
    nets.renderOrder = 2;
    land.add(nets);

    const flare = await slowly(flaring({ light: true }));
    flare.group.position.set(FLARE_AT.x, y0, FLARE_AT.z);
    flare.group.rotation.y = Math.PI;
    // No flame until the combustion model says what it is.
    flare.set({ dampers: 0, valve: 0, burn: { height: 0, kelvin: 300, flow: 0, speed: 0 } });
    const reach = new THREE.Sphere();
    flare.group.traverse((x) => x instanceof THREE.Mesh && x.castShadow && (x.castShadow = new THREE.Box3().setFromObject(x).getBoundingSphere(reach).radius > 1.6));
    land.add(flare.group);
    steps.push((_, t) => flare.tick(t));
    void physics().then((p) => {
      if (!p) return;
      // 1,500 cubic feet a minute of landfill gas, at the 1,600 °F the permits ask for.
      const flow = 0.708;
      const burner = p.burner({ inside: 2.63, height: 10.33, dampers: 3.2, burners: 10, burnerDiameter: 0.25, methane: 0.5, co2: 0.5 });
      const b = burner.hold(flow, 1144);
      flare.set({ dampers: b.opening, valve: 1, burn: { height: b.flame, kelvin: b.kelvin, flow: flow / 1.18, speed: b.speed } });
      burner.free();
    });
  };

  const woods = async () => {
    const r = rng(77);
    const n = new Noise3(5);
    const list: Placement[] = [];
    const mixed: Species[] = ["loblolly", "loblolly", "loblolly", "sweetgum", "poplar", "whiteoak", "redcedar"];
    const gap = small ? 6.6 : 5.1;
    const plant = (x: number, z: number, tall: number) => {
      const species = mixed[Math.floor(r() * mixed.length)]!;
      list.push({ species, x, z, y: ground(x, z) - 0.1, height: SPECIES[species].height * 0.74 * tall });
    };
    for (let z = BACK + 1.4; z < -52; z += gap * 0.82)
      for (let x = -89 + ((z * 7) % 3); x < 90; x += gap) {
        const [a, b] = [x + (r() - 0.5) * gap * 0.8, z + (r() - 0.5) * gap * 0.6];
        // The flare keeps its distance from anything that burns.
        if (Math.hypot(a - FLARE_AT.x, b - FLARE_AT.z) < 9.5 || b < BACK + 0.8) continue;
        plant(a, b, (0.62 + 0.38 * r()) * (0.86 + 0.25 * n.noise(a / 24, 0, 1)));
      }
    // A few on the corners, where nothing else needs the ground.
    for (const [x, z, k] of [[88.4, -33, 0.62], [87.2, -27, 0.45], [89, -21, 0.5], [-89.2, -31, 0.7], [-88.8, -21, 0.55]] as const) plant(x, z, k);
    const like = { seed: 3, variants: small ? 1 : 2, lod: "far", smooth: true, small: true, wind: { speed: 5.5, toward: [0.8, 0.6] } } as const;
    await prepareTrees(mixed, like);
    const forest = makeForest(list, like);
    land.add(forest.group);
    steps.push((dt) => forest.step(dt));
  };

  const gulls = async () => {
    const [flying, standing] = small ? [32, 14] : [90, 44];
    await slowly(feathering());
    const [flock, down] = [makeFlock(flying), makeFlock(standing)];
    const r = rng(9);
    const birds = Array.from({ length: flying }, () => {
      // Two in three turn tightly over the face; the rest go wide round the whole cell.
      const near = r() < 0.67;
      const style = FLIGHTS.styles.filter((s) => (s.load > 1.2) === near)[Math.floor(3 * r())]!;
      return {
        style, turn: radius(style), x: 6 + (r() - 0.5) * (near ? 34 : 60), z: (near ? 2 : -22) + (r() - 0.5) * (near ? 22 : 16), y: near ? 6 + 8 * r() : 10 + 14 * r(),
        way: r() < 0.7 ? 1 : -1, from: r() * 100, flight: new Undulating(style, 5 + Math.floor(8 * r())),
      };
    });
    birds.forEach((_, i) => flock.set(i, { x: 0, y: 0, z: 0, yaw: 0 }, GLIDE));
    for (let i = 0; i < standing; i++) {
      const [x, z] = [mix(6, 21, r()), mix(-23, 5, r())];
      down.set(i, { x, z, y: surface(x, z) + Math.max(0, spread(x, z)) + STANDING_HEIGHT, yaw: -1.2 + 1.6 * (r() - 0.5) }, { ...STAND, look: [(r() - 0.5) * 1.2, 0.3 * r()] });
    }
    // A bird's shadow is smaller than one texel of the map they are drawn in.
    for (const f of [flock, down]) f.group.traverse((x) => (x.castShadow = false));
    down.flush();
    land.add(flock.group, down.group);
    steps.push((_, t) => {
      birds.forEach((b, i) => {
        // A level turn at a steady airspeed is a circle, as wide as the weight on the wings makes it.
        const { style, turn, way } = b;
        const a = ((t + b.from) * style.airspeed * way) / turn;
        const [s, c] = [Math.sin(a), Math.cos(a)];
        const { pose, y } = b.flight.at(t + b.from);
        // `way` 1 is a turn to the right, which dips the right wing.
        const bank = Math.acos(1 / style.load) * -way;
        flock.set(i, { x: b.x + turn * c, z: b.z + turn * s, y: topOf(b.z) + b.y + y, yaw: Math.atan2(-s * way, c * way) }, { ...pose, bank, tail: 0.25 + 0.3 * Math.abs(bank) });
      });
      flock.flush();
    });
  };

  const build = async () => {
    // Called as the scene is set up, it starts in a task of its own.
    await pause();
    overlay();
    fill(level);
    await pause();
    const made = makeLand({ ways: [...TRIPS.map((t) => t.line)], flood, step: small ? 1.15 : 0.8 });
    land.add(made.group);
    await pause();
    waste();
    film = (await filming) ?? undefined;
    await photographed;
    for (const part of [fleet, compactor, yard, woods, gulls]) {
      await pause();
      await part();
    }
  };

  return {
    scene,
    points,
    work,
    ready: build(),
    closer(on) {
      near = on;
      if (on) building ??= bring().catch((error) => console.warn("The machines stay as they are from afar.", error));
    },
    offer(share, colour, now = false) {
      goal = (space ??= room(small ? 2 : 1.25)).level(clamp(share, 0.004, 1));
      hue.set(colour);
      if (!now) return;
      tint.value.copy(hue);
      fill(goal);
    },
    tick(dt, t) {
      time.value = t;
      if (Math.abs(goal - level) > 0.004) fill(level + (goal - level) * (1 - Math.exp(-dt * 4.2)));
      tint.value.lerp(hue, 1 - Math.exp(-dt * 6));
      const day = film ? t + START : STILL;
      for (const step of steps) step(dt, t, day);
      watch(day);
    },
  };
}

const hiddenAbove = (x: THREE.Object3D, root: THREE.Object3D) => {
  for (let p = x.parent; p && p !== root; p = p.parent) if (!p.visible) return true;
  return false;
};

/** Portable litter screens along the low edge of the bench, as x, z and the way they face. */
const SCREENS: [x: number, z: number, yaw: number][] = [-21, -15.4, -9.8, -4.2, 1.4, 7].map((z, i) => [22.6 + 0.4 * ((i * 7) % 3), z, Math.PI / 2 + 0.08 * (((i * 5) % 4) - 1.5)]);
function screens(g: THREE.Group) {
  const steel = paint("#b9bdb6", { rough: 0.5 });
  for (const [x, z, yaw] of SCREENS) {
    const f = new THREE.Group();
    f.position.set(x, surface(x, z), z);
    f.rotation.y = yaw;
    // A tube frame on two skids, braced behind.
    for (const s of [-1, 0, 1]) bar(f, steel, v3(s * 2.45, 0.1, 0), v3(s * 2.45, 3.95, 0), 0.045, 6);
    for (const y of [0.5, 3.95]) bar(f, steel, v3(-2.45, y, 0), v3(2.45, y, 0), 0.04, 6);
    for (const s of [-1, 1]) {
      beam(f, steel, v3(s * 2.45, 0.1, -1.3), v3(s * 2.45, 0.1, 1.3), 0.16, 0.14);
      bar(f, steel, v3(s * 2.45, 0.15, -1.2), v3(s * 2.45, 2.7, 0), 0.035, 6);
    }
    g.add(f);
  }
}

/** A 70 ft truck scale on its piers, and the house where the ticket is written. */
function weighing(g: THREE.Group) {
  const { x, from, to, width, high, ramp } = SCALE;
  const [mid, long] = [(from + to) / 2, from - to];
  const steel = paint("#5d6468", { rough: 0.6, coat: 0.1 });
  const rail = paint("#e3b21a", { rough: 0.45, coat: 0.4 });
  const wall = paint("#d6cfbd", { rough: 0.7, coat: 0.1 });
  const roof = paint("#54645f", { rough: 0.55, coat: 0.25 });
  const trim = paint("#efece2", { rough: 0.6 });
  // The deck stands on a girder at each side, over a cell at every joint.
  for (let i = 0; i < 3; i++) box(g, steel, width, 0.05, long / 3 - 0.03, x, high - 0.025, to + (long * (i + 0.5)) / 3, { r: 0.01 });
  for (const s of [-1, 1]) {
    beam(g, steel, v3(x + s * (width / 2 - 0.1), high - 0.2, to), v3(x + s * (width / 2 - 0.1), high - 0.2, from), 0.18, 0.3);
    bar(g, rail, v3(x + s * (width / 2 + 0.22), high + 0.22, to + 0.2), v3(x + s * (width / 2 + 0.22), high + 0.22, from - 0.2), 0.055, 8);
    for (let i = 0; i <= 7; i++) bar(g, rail, v3(x + s * (width / 2 + 0.22), 0, to + 0.2 + ((long - 0.4) * i) / 7), v3(x + s * (width / 2 + 0.22), high + 0.22, to + 0.2 + ((long - 0.4) * i) / 7), 0.05, 6);
    for (let i = 0; i <= 3; i++) box(g, mats.concrete(), 0.6, 0.2, 0.7, x + s * (width / 2 - 0.1), 0.02, to + (long * i) / 3);
  }
  for (const s of [-1, 1]) {
    const [z0, z1] = s < 0 ? [to, to - ramp] : [from, from + ramp];
    beam(g, mats.concrete(), v3(x, high - 0.16, z0), v3(x, -0.16, z1), width, 0.32);
  }
  // The house: a window on the scale, a door behind, a step, and its air conditioner.
  const [hx, hz, hw, hd, hh] = [x - 4.6, mid + 1.5, 3.4, 7.2, 2.75];
  const y = 0.55;
  box(g, mats.concrete(), hw + 0.3, 0.5, hd + 0.3, hx, 0.24, hz);
  box(g, wall, hw, hh, hd, hx, y + hh / 2, hz, { r: 0.03 });
  for (const s of [-1, 1])
    for (const e of [-1, 1]) box(g, trim, 0.14, hh, 0.14, hx + (s * hw) / 2, y + hh / 2, hz + (e * hd) / 2, { r: 0.01 });
  // A shallow gable, with its eave out over the window.
  const rise = 0.55;
  for (const s of [-1, 1]) beam(g, roof, v3(hx + (s * (hw + 1.1)) / 4, y + hh + rise / 2 + 0.05, hz - hd / 2 - 0.4), v3(hx + (s * (hw + 1.1)) / 4, y + hh + rise / 2 + 0.05, hz + hd / 2 + 0.4), Math.hypot((hw + 1.1) / 2, rise) + 0.04, 0.09, v3(s * rise, (hw + 1.1) / 2, 0).normalize());
  const glass = mats.glass();
  box(g, trim, 0.06, 1.25, 2.5, hx + hw / 2, y + 1.55, hz + 1.2, { r: 0.01 });
  box(g, glass, 0.06, 1.05, 2.3, hx + hw / 2 + 0.03, y + 1.55, hz + 1.2, { r: 0.01 });
  box(g, trim, 1.7, 1.1, 0.06, hx + 0.2, y + 1.6, hz + hd / 2, { r: 0.01 });
  box(g, glass, 1.5, 0.92, 0.06, hx + 0.2, y + 1.6, hz + hd / 2 + 0.03, { r: 0.01 });
  box(g, trim, 0.06, 2.1, 1.0, hx + hw / 2 + 0.01, y + 1.05, hz - 2.2, { r: 0.01 });
  box(g, roof, 0.05, 2.0, 0.88, hx + hw / 2 + 0.04, y + 1.02, hz - 2.2, { r: 0.01 });
  box(g, mats.grate(), 1.2, 0.08, 1.3, hx + hw / 2 + 0.6, y - 0.05, hz - 2.2);
  box(g, mats.galv(), 0.7, 0.5, 0.75, hx - 0.6, y + 1.9, hz + hd / 2 + 0.3, { r: 0.03 });
  cyl(g, mats.galv(), 0.03, 3.4, hx - 1.4, y + hh + 1.4, hz - 2.9, { seg: 6 });
  // What the driver reads: the weight, on a post past the end of the deck.
  bar(g, mats.galv(), v3(x + 2.6, 0, to - 1.6), v3(x + 2.6, 3.1, to - 1.6), 0.06, 8);
  box(g, mats.black(), 1.25, 0.5, 0.2, x + 2.6, 3.0, to - 1.6);
  box(g, paint("#d8432a", { rough: 0.3 }), 0.95, 0.24, 0.02, x + 2.6, 3.0, to - 1.49, { r: 0 });
}
