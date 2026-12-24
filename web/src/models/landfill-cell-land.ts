/**
 * The ground of models/landfill-cell.ts, drawn: its surface, and the two cut sides of the block. In the cut, from the top:
 * the final cover, lifts of waste with a skin of cover soil between them and between one day's cell and the next, the
 * drainage gravel and its pipes, the membrane, the clay under it, and the native ground down to shale.
 */
import * as THREE from "three";
import { WELL } from "./gasplant";
import { clamp } from "../figures/lib";
import { GROUND_GLSL } from "./landfill-ground";
import { BACK, base, crestAt, EDGE, FACE, final, FRONT, inward, LEFT, RIGHT, SCALE, spot, surface, topOf, UNDER } from "./landfill-cell";
import { cutMaterial } from "./waste";

/** Lifts are 11 ft, and a day's cell is some 45 ft along the slope. */
const LIFT = 3.4;
const DAY = 13;
/**
 * Waste is spread down the working face in layers of two feet or less and rolled before the next goes on (329 IAC
 * 10-28-18 sets that limit, and a face no steeper than 3:1). Rolled, a layer is about half as thick.
 */
const LAYER = 0.3;
/** Leachate pipes along the floor of the cell, as x where the cut crosses them. */
export const LATERALS = [-50, -26, -2, 22] as const;

/** Uniforms that show the room's present level on what lies under it. */
export interface Flood {
  uLevel: THREE.IUniform<number>;
  uTint: THREE.IUniform<THREE.Color>;
  uFlood: THREE.IUniform<number>;
}
/** Tints what lies in the offer's space, more the deeper it is, and draws its shoreline unless told not to. Points are in metres. */
export function flooded<M extends THREE.Material>(m: M, u: Flood, shore = true): M {
  const [compile, key] = [m.onBeforeCompile, m.customProgramCacheKey()];
  m.customProgramCacheKey = () => `${key}:flooded:${shore}`;
  m.onBeforeCompile = (s, r) => {
    compile.call(m, s, r);
    Object.assign(s.uniforms, u);
    s.vertexShader = s.vertexShader.replace("#include <common>", "#include <common>\nvarying vec3 vWet;").replace("#include <begin_vertex>", "#include <begin_vertex>\nvWet = transformed;");
    s.fragmentShader = s.fragmentShader.replace("#include <common>", "#include <common>\nuniform float uLevel; uniform vec3 uTint; uniform float uFlood; varying vec3 vWet;").replace(
      "#include <opaque_fragment>",
      `float wetIn = uFlood * smoothstep(${(FACE.crest - 6).toFixed(1)}, ${(FACE.crest - 2).toFixed(1)}, vWet.x) * step(vWet.x, ${EDGE.right.toFixed(1)}) * step(${EDGE.back.toFixed(1)}, vWet.z);
float deep_ = uLevel - vWet.y;
float wetPx = max(fwidth(deep_), 0.02);
float wetK = wetIn * smoothstep(-wetPx, wetPx, deep_);
outgoingLight = mix(outgoingLight, uTint * (0.05 + 1.1 * dot(outgoingLight, vec3(0.3, 0.55, 0.15))), wetK * (0.42 + 0.3 * (1.0 - exp(-max(0.0, deep_) / 5.0))));
${shore ? "outgoingLight += uTint * wetIn * smoothstep(wetPx * 2.2 + 0.07, 0.0, abs(deep_)) * 0.9;" : ""}
#include <opaque_fragment>`,
    );
  };
  return m;
}

export interface Land {
  group: THREE.Group;
  /** x of every column of the surface, which the cut shares. */
  dispose(): void;
}
/** `ways` are the lines vehicles drive, and `step` the size of a square of the surface, metres. */
export function makeLand(o: { ways: [x: number, z: number][][]; flood: Flood; step: number }): Land {
  const group = new THREE.Group();
  group.name = "land";
  const [nx, nz] = [Math.round((RIGHT - LEFT) / o.step), Math.round((FRONT - BACK) / o.step)];
  const [hx, hz] = [(RIGHT - LEFT) / nx, (FRONT - BACK) / nz];
  const count = (nx + 1) * (nz + 1);
  const [pos, nrm, lie, way] = [new Float32Array(count * 3), new Float32Array(count * 3), new Float32Array(count * 4), new Float32Array(count).fill(8)];
  const H = new Float32Array(count);
  const row = nx + 1;
  const at = (i: number, j: number) => j * row + i;
  // A point's surface, how far in it is, the waste over the liner and the crest, found at once.
  const part = new Float64Array(4);
  for (let j = 0; j <= nz; j++)
    for (let i = 0; i <= nx; i++) {
      const x = LEFT + i * hx;
      const z = BACK + j * hz;
      const k = j * row + i;
      spot(x, z, part);
      const y = part[0]!;
      H[k] = y;
      pos[k * 3] = x;
      pos[k * 3 + 1] = y;
      pos[k * 3 + 2] = z;
      lie[k * 4] = part[1]!;
      lie[k * 4 + 1] = clamp(part[2]!, -1, 1);
      lie[k * 4 + 2] = x - part[3]!;
      lie[k * 4 + 3] = topOf(z) - y;
    }
  // How far each point is from the middle of the nearest lane.
  const reach = 7;
  for (const line of o.ways) {
    let [lx, lz] = [1e9, 1e9];
    for (const [x, z] of line) {
      if (Math.hypot(x - lx, z - lz) < 0.7) continue;
      [lx, lz] = [x, z];
      const [i0, i1] = [Math.max(0, Math.ceil((x - reach - LEFT) / hx)), Math.min(nx, Math.floor((x + reach - LEFT) / hx))];
      const [j0, j1] = [Math.max(0, Math.ceil((z - reach - BACK) / hz)), Math.min(nz, Math.floor((z + reach - BACK) / hz))];
      for (let j = j0; j <= j1; j++)
        for (let i = i0; i <= i1; i++) {
          const k = at(i, j);
          const dx = LEFT + i * hx - x;
          const dz = BACK + j * hz - z;
          const near = way[k]!;
          // Only a point nearer than the lane already found there changes it. The margin is far wider than hypot's rounding.
          if (dx * dx + dz * dz > near * near * 1.000001) continue;
          way[k] = Math.min(near, Math.hypot(dx, dz));
        }
    }
  }
  const index = new Uint32Array(nx * nz * 6);
  let n = 0;
  for (let j = 0; j <= nz; j++)
    for (let i = 0; i <= nx; i++) {
      const k = j * row + i;
      const w = j * row + Math.max(0, i - 1);
      const e = j * row + Math.min(nx, i + 1);
      const b = Math.max(0, j - 1) * row + i;
      const f = Math.min(nz, j + 1) * row + i;
      const dx = (H[e]! - H[w]!) / (hx * (i && i < nx ? 2 : 1));
      const dz = (H[f]! - H[b]!) / (hz * (j && j < nz ? 2 : 1));
      const m = Math.hypot(dx, 1, dz);
      nrm[k * 3] = -dx / m;
      nrm[k * 3 + 1] = 1 / m;
      nrm[k * 3 + 2] = -dz / m;
      if (i < nx && j < nz) {
        index[n] = k;
        index[n + 1] = k + row;
        index[n + 2] = k + 1;
        index[n + 3] = k + 1;
        index[n + 4] = k + row;
        index[n + 5] = k + row + 1;
        n += 6;
      }
    }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(pos, 3));
  g.setAttribute("normal", new THREE.BufferAttribute(nrm, 3));
  g.setAttribute("aLie", new THREE.BufferAttribute(lie, 4));
  g.setAttribute("aWay", new THREE.BufferAttribute(way, 1));
  g.setIndex(new THREE.BufferAttribute(index, 1));
  const top = new THREE.Mesh(g, surfaceMaterial(o.flood));
  top.name = "surface";
  top.castShadow = top.receiveShadow = true;
  group.add(top);

  /* The cut sides: a column of two points for each x, its foot on the block's floor and its head on the surface. */
  const cut = sectionMaterial();
  const side = (points: { u: number; x: number; z: number }[], place: (m: THREE.Mesh) => void) => {
    const N = points.length;
    const [p, l, age] = [new Float32Array(N * 6), new Float32Array(N * 8), new Float32Array(N * 2)];
    const c = new Float32Array(N * 2);
    const ix: number[] = [];
    points.forEach(({ u, x, z }, k) => {
      const [t, d] = [surface(x, z), inward(x, z)];
      for (const h of [0, 1]) {
        const v = k * 2 + h;
        p.set([u, h ? t : UNDER, 0], v * 3);
        l.set([t, d > 0 ? base(x, z) : t, final(x, z), topOf(z)], v * 4);
        c[v] = d > 0 ? x - crestAt(z) : 1e3;
      }
      if (k < N - 1) ix.push(k * 2, k * 2 + 2, k * 2 + 1, k * 2 + 1, k * 2 + 2, k * 2 + 3);
    });
    const w = new THREE.BufferGeometry();
    w.setAttribute("position", new THREE.BufferAttribute(p, 3));
    w.setAttribute("normal", new THREE.BufferAttribute(p.map((_, i) => (i % 3 === 2 ? 1 : 0)), 3));
    w.setAttribute("age", new THREE.BufferAttribute(age, 1));
    w.setAttribute("aLay", new THREE.BufferAttribute(l, 4));
    w.setAttribute("aFrom", new THREE.BufferAttribute(c, 1));
    w.setIndex(ix);
    const mesh = new THREE.Mesh(w, cut);
    mesh.name = "cut";
    mesh.receiveShadow = true;
    place(mesh);
    group.add(mesh);
  };
  side(Array.from({ length: nx + 1 }, (_, i) => ({ u: LEFT + i * hx, x: LEFT + i * hx, z: FRONT })), (m) => (m.position.z = FRONT));
  side(Array.from({ length: nz + 1 }, (_, j) => ({ u: -(FRONT - j * hz), x: RIGHT, z: FRONT - j * hz })), (m) => {
    m.position.x = RIGHT;
    m.rotation.y = Math.PI / 2;
  });
  return {
    group,
    dispose() {
      group.traverse((x) => x instanceof THREE.Mesh && x.geometry.dispose());
      cut.dispose();
      (top.material as THREE.Material).dispose();
    },
  };
}

function surfaceMaterial(flood: Flood) {
  const m = new THREE.MeshStandardMaterial({ roughness: 1 });
  m.name = "cell-surface";
  const f1 = (v: number) => v.toFixed(2);
  const wall = FACE.high * FACE.run + FACE.bench;
  const code = `
vec2 at = vAt.xz;
float in_ = vLie.x, deep = vLie.y, from = vLie.z, drop = vLie.w;
float big = gSoft(at * 0.021), mid = gSoft(at * 0.13 + 3.0), small = gGrain(at, 0.9), fine_ = gGrain(at, 3.7);
vec3 soil = mix(vec3(0.255, 0.172, 0.100), vec3(0.385, 0.285, 0.178), mid * 0.7 + small * 0.3) * (0.80 + 0.40 * fine_);
vec3 stone = mix(vec3(0.34, 0.31, 0.27), vec3(0.52, 0.48, 0.42), gGrain(at, 2.6)) * (0.8 + 0.4 * fine_);
// As even, as fine and as gray as in models/landfill-ground.ts.
vec3 grass = mix(vec3(0.085, 0.128, 0.044), vec3(0.205, 0.225, 0.092), clamp((mid - 0.5) * 1.1 + (big - 0.5) * 0.9 + 0.5, 0.0, 1.0));
grass = mix(grass, vec3(0.30, 0.265, 0.143), smoothstep(0.52, 0.72, gSoft(at * 0.055 + 11.0)) * 0.33);
float sward = gSward(at);
grass *= max(0.35, 0.09 + sward + 0.50 * fine_);
vec3 up = normalize(vUp);
float bumpy = 0.18, rough = 0.95;
// Lanes: crushed stone, paler and smoother where the wheels run.
float lane = smoothstep(3.7, 2.9, vWay + 1.1 * (mid - 0.5) + 0.5 * (small - 0.5));
float ruts = smoothstep(0.62, 0.12, abs(vWay - 0.98));
vec3 way = stone * vec3(0.90, 0.86, 0.79) * mix(0.84, 1.10, ruts);
vec3 colour;
bool lined = in_ > 0.0 && deep + 0.35 * (small - 0.5) < 0.0;
if (in_ <= 0.0) {
  colour = grass;
  float wood = smoothstep(-51.0, -53.5, at.y);
  // Leaf litter and brush under the trees.
  colour = mix(colour, mix(vec3(0.095, 0.075, 0.042), vec3(0.17, 0.13, 0.075), small) * (0.8 + 0.4 * fine_), wood * (0.45 + 0.4 * mid));
  // The bank above the road, cut into the hill, and the rock ditch at its foot.
  float bank = smoothstep(-50.6, -51.2, at.y) * smoothstep(-55.0, -52.5, at.y);
  colour = mix(colour, soil * 0.92, bank * smoothstep(0.38, 0.6, mid) * 0.9);
  colour = mix(colour, stone * vec3(0.66, 0.65, 0.62), smoothstep(1.0, 0.5, abs(at.y + 50.4) + 0.5 * (small - 0.5)));
  // Stone round the scale, where rigs wait.
  vec2 yard = abs(at - vec2(${f1(SCALE.x - 1.2)}, ${f1(SCALE.from)})) - vec2(5.5, 21.0);
  float pad = smoothstep(0.9, -0.9, length(max(yard, 0.0)) - 3.2 + 1.6 * (mid - 0.5) + 0.8 * (small - 0.5));
  colour = mix(colour, stone * vec3(0.78, 0.745, 0.68) * (0.82 + 0.3 * mid), pad);
  float plant = smoothstep(0.8, -0.8, max(abs(at.x + 68.0) - 9.5, abs(at.y + 45.0) - 5.2) + 1.2 * (mid - 0.5));
  colour = mix(colour, stone * vec3(0.80, 0.77, 0.71), plant);
  // The strip between the stone and the liner, where the anchor trench was filled in.
  float trench = smoothstep(-3.6, -2.4, in_ + (mid - 0.5)) * (1.0 - smoothstep(-40.0, -44.0, at.y)) * step(-20.0, at.x);
  colour = mix(colour, soil * 1.02, trench * (0.55 + 0.45 * smoothstep(0.35, 0.6, small)));
  colour = mix(colour, way, lane);
  bumpy = mix(0.3, 0.14, max(lane, pad));
} else if (lined) {
  // Textured black geomembrane, welded down the slope every 6.9 m. The lowest of it already has its blanket of soil.
  bool side_ = abs(up.x) > abs(up.z);
  float across = side_ ? at.y : at.x;
  float weld = gBand(mod(across + 1.0, 6.9), 3.45, 0.10);
  float sheet = floor((across + 1.0) / 6.9 + 0.5);
  colour = vec3(0.021, 0.022, 0.024) * (0.75 + 0.35 * fract(sheet * 0.618) + 0.7 * mid);
  colour = mix(colour, vec3(0.075), weld * 0.75);
  // Dust the wind and the road have left on it.
  colour = mix(colour, soil * 0.55, 0.20 * smoothstep(0.35, 0.75, gSoft(at * vec2(0.6, 0.16) + 4.0)) + 0.35 * smoothstep(1.2, 0.2, in_));
  rough = mix(0.42, 0.62, mid);
  bumpy = 0.055;
  float laid = smoothstep(0.35, -0.35, vAt.y - ${f1(FACE.floor + 2.6)} - 1.6 * (mid - 0.5) - 0.5 * (small - 0.5));
  colour = mix(colour, soil * vec3(0.92, 0.86, 0.78), laid);
  rough = mix(rough, 0.95, laid);
  bumpy = mix(bumpy, 0.2, laid);
} else if (from < -3.0) {
  // Mown grass on the finished slope. The top still wears the soil that keeps the rain off until its cap goes on.
  float stripe = sin((in_ + 0.5 * mid) * 2.2) * 0.5 + 0.5;
  float finished = smoothstep(0.35, 0.9, drop + 0.5 * (mid - 0.5));
  float weeds = smoothstep(0.42, 0.62, mid * 0.6 + big * 0.5 + (sward - 0.66) * 0.6) * smoothstep(-26.0, -44.0, at.x + 10.0 * (mid - 0.5));
  float track = gGrain(vec2(at.x * 0.16 + mid, at.y * 0.9), 1.0);
  colour = soil * (0.86 + 0.26 * track);
  colour = mix(colour, soil * vec3(0.56, 0.54, 0.51), smoothstep(0.52, 0.68, gSoft(at * 0.05 + 21.0)) * 0.6);
  colour = mix(colour, grass * 1.1, weeds * 0.8);
  colour = mix(colour, way * vec3(0.93, 0.88, 0.80), lane * smoothstep(0.0, -10.0, from + 8.0) * 0.9);
  colour = mix(colour, grass * (0.94 + 0.14 * stripe), finished);
  colour = mix(colour, soil * 0.9, finished * smoothstep(0.62, 0.74, gSoft(vec2(at.y * 0.35, in_ * 0.05) + 2.0)) * 0.6);
  bumpy = mix(0.26, 0.2, finished);
} else {
  // Interim cover: a foot of soil, run through with rills on the slope and tracked on the floor.
  float slope_ = smoothstep(0.985, 0.93, up.y);
  float rill = gSoft(vec2(at.y * 0.55 + 0.8 * mid, at.x * 0.045));
  float track = gGrain(vec2(at.x * 0.9, at.y * 0.12 + mid), 1.0);
  colour = soil * mix(0.86 + 0.26 * track, 0.80 + 0.5 * rill, slope_);
  colour = mix(colour, soil * vec3(0.50, 0.47, 0.43), slope_ * smoothstep(0.56, 0.70, rill) * 0.8);
  colour = mix(colour, grass * 1.05, slope_ * smoothstep(0.60, 0.74, gSoft(at * 0.11 + 8.0)) * 0.55);
  // Rain gathers where the floor meets the wall.
  float damp = smoothstep(${f1(wall + 17)}, ${f1(wall + 26)}, from) * smoothstep(0.35, 0.6, gSoft(at * 0.08 + 31.0));
  colour = mix(colour, soil * 0.42, damp * 0.8);
  rough = mix(rough, 0.55, damp * smoothstep(0.5, 0.7, mid));
  bumpy = mix(0.24, 0.10, damp);
  up = normalize(up + vec3(0.0, 0.0, (gSoft(vec2(at.y * 0.55 + 0.8 * mid + 0.12, at.x * 0.045)) - rill) * 2.2 * slope_));
}
vec2 e_ = vec2(0.35, 0.0);
vec2 lean = vec2(gGrain(at + e_.xy, 0.9) - gGrain(at - e_.xy, 0.9), gGrain(at + e_.yx, 0.9) - gGrain(at - e_.yx, 0.9));
gUp = normalize(up - vec3(lean.x, 0.0, lean.y) * bumpy * 2.0);
gRough = rough;
diffuseColor.rgb *= colour;`;
  m.customProgramCacheKey = () => "cell-surface";
  m.onBeforeCompile = (s) => {
    s.vertexShader = s.vertexShader
      .replace("#include <common>", "#include <common>\nattribute vec4 aLie; attribute float aWay;\nvarying vec4 vLie; varying float vWay; varying vec3 vAt; varying vec3 vUp;")
      .replace("#include <begin_vertex>", "#include <begin_vertex>\nvLie = aLie; vWay = aWay; vAt = position; vUp = normal;");
    s.fragmentShader = s.fragmentShader
      .replace("#include <common>", `#include <common>\nuniform mat3 normalMatrix;\nvarying vec4 vLie; varying float vWay; varying vec3 vAt; varying vec3 vUp;\n${GROUND_GLSL}\nvec3 gUp; float gRough;`)
      .replace("#include <color_fragment>", `#include <color_fragment>\n${code}`)
      .replace("#include <roughnessmap_fragment>", "float roughnessFactor = gRough;")
      .replace("#include <normal_fragment_maps>", "normal = normalize(normalMatrix * gUp);");
  };
  return flooded(m, flood);
}

function sectionMaterial() {
  const f1 = (v: number) => v.toFixed(2);
  return cutMaterial({
    declare: `varying vec4 vLay; varying float vFrom;
// The load that lies in one layer of a lift, up metres above its floor: how pale it is, how gray, and what it is made of.
vec3 loadOf(float layer, float lift, float up) {
  vec2 which = vec2(floor(up / ${(LIFT * 0.62).toFixed(2)} + 40.0 * wasteHash(vec2(layer, lift + 11.0))), layer + 19.0 * lift);
  return vec3(wasteHash(which), wasteHash(which + 41.0), wasteHash(which + 83.0));
}`,
    vertexDeclare: "attribute vec4 aLay; attribute float aFrom; varying vec4 vLay; varying float vFrom;",
    vertex: "vLay = aLay; vFrom = aFrom;",
    // Filled from the left and from the bottom: the first cell opened a quarter of a century ago.
    aged: `clamp((vLay.x - vCutAt.y) * 0.75 + max(0.0, -vFrom) * 0.09 - 1.0, 0.0, 26.0)`,
    shade: `
float px = max(fwidth(at.y), 0.001);
float under = vLay.y - at.y, below_ = vLay.x - at.y;
float blot = wasteNoise(at.xy * vec2(0.09, 0.4)) * 0.6 + wasteNoise(at.xy * vec2(0.5, 1.7)) * 0.4;
float grit = wasteNoise(at.xy * 3.1);
vec3 dirt = mix(vec3(0.225, 0.150, 0.085), vec3(0.345, 0.250, 0.150), blot) * (0.84 + 0.3 * grit);
if (under > 0.0 || vFrom > 999.0) {
  // Native ground, down through loam and till to bedded shale.
  float y = at.y + 2.4 * (wasteNoise(vec2(at.x * 0.016, 1.0)) - 0.5) + 0.6 * (wasteNoise(vec2(at.x * 0.13, 4.0)) - 0.5);
  float bed = wasteNoise(vec2(at.x * 0.03, y * 1.5)) * 0.6 + wasteNoise(vec2(at.x * 0.11, y * 4.3)) * 0.4;
  vec3 till = mix(vec3(0.235, 0.160, 0.095), vec3(0.345, 0.255, 0.160), blot) * (0.86 + 0.26 * grit);
  vec3 clay_ = mix(vec3(0.270, 0.165, 0.095), vec3(0.345, 0.225, 0.135), blot) * (0.9 + 0.18 * grit);
  vec3 shale = mix(vec3(0.115, 0.110, 0.108), vec3(0.225, 0.215, 0.200), bed) * (0.9 + 0.2 * grit);
  cut = mix(till, clay_, smoothstep(-6.5, -7.6, y));
  cut = mix(cut, shale, smoothstep(-16.2, -16.7, y));
  if (vFrom > 999.0) cut = mix(vec3(0.078, 0.057, 0.035), cut, smoothstep(0.28, 0.7, below_));
  else {
    // The liner system from the top: drainage gravel, geomembrane, compacted clay. The membrane is 1.5 mm thick and is drawn a pixel wide.
    float sheet_ = max(0.10, px * 1.3);
    vec3 clay = vec3(0.225, 0.155, 0.108) * (0.9 + 0.16 * grit);
    vec3 gravel = mix(vec3(0.34, 0.32, 0.28), vec3(0.64, 0.60, 0.53), smoothstep(0.25, 0.75, wasteNoise(at.xy * 7.0)));
    cut = mix(cut, clay, 1.0 - smoothstep(1.5, 1.5 + px, under));
    cut = mix(cut, vec3(0.008), 1.0 - smoothstep(0.6 + sheet_, 0.6 + sheet_ + px * 0.5, under));
    cut = mix(cut, gravel, 1.0 - smoothstep(0.6, 0.6 + px * 0.5, under));
    for (int i = 0; i < ${LATERALS.length}; i++) {
      // Eight-inch slotted pipe, bedded in the gravel at the foot of each fall of the floor.
      float lx = ${LATERALS.map((v, i) => (i < LATERALS.length - 1 ? `i == ${i} ? ${f1(v)} : ` : f1(v))).join("")};
      float r = length(vec2(at.x - lx, under - 0.3));
      cut = mix(cut, vec3(0.012), smoothstep(0.24 + px * 0.4, 0.24, r));
      cut = mix(cut, vec3(0.20), smoothstep(0.14 + px * 0.3, 0.14, r));
    }
  }
  old = 0.0;
} else {
  // Buried lifts have settled unevenly, so no seam is straight.
  float sag = 1.25 * (wasteNoise(vec2(at.x * 0.041, at.y * 0.05)) - 0.5) + 0.6 * (wasteNoise(vec2(at.x * 0.15, at.y * 0.21)) - 0.5) + 0.2 * (wasteNoise(at.xy * vec2(0.6, 0.9)) - 0.5);
  float u = (at.y + sag * smoothstep(0.5, 5.0, below_) + 13.6 + 0.02 * (at.x + 50.0)) / ${f1(LIFT)};
  float lift = floor(u), up_ = (u - lift) * ${f1(LIFT)};
  // A day's waste is pushed up a 3:1 slope against the day before's, so its cell leans away from the face.
  float run = at.x + ${FACE.run.toFixed(1)} * up_ + 60.0 * wasteHash(vec2(lift, 7.0));
  float day = run / ${f1(DAY)} + 0.7 * wasteNoise(vec2(run * 0.05, lift * 5.0));
  float cell = wasteHash(vec2(floor(day), lift * 3.0));
  float wide = max(0.24, px * 1.4);
  float broken = 0.45 + 0.55 * smoothstep(0.22, 0.42, wasteNoise(at.xy * vec2(0.13, 0.8) + 31.0));
  float seam = smoothstep(wide * 1.5, wide * 0.75, up_) * broken;
  seam = max(seam, smoothstep(wide * 2.9, wide * 1.2, fract(day) * ${f1(DAY)}) * 0.55 * smoothstep(0.30, 0.50, wasteNoise(at.xy * vec2(0.21, 0.5) + 57.0)));
  // A day's cell is made of rolled layers that lean as the face did, each a patchwork of loads, no two the same color.
  float layers = (run + 3.4 * (wasteNoise(at.xy * vec2(0.24, 0.62) + 3.0) - 0.5) + 1.7 * (wasteNoise(at.xy * vec2(0.8, 1.7) + 8.0) - 0.5) + 0.5 * (wasteNoise(at.xy * vec2(3.1, 4.6) + 5.0) - 0.5)) / ${f1(LAYER * Math.hypot(1, FACE.run))};
  float joint = floor(layers + 0.5), fine = px / ${LAYER.toFixed(2)};
  vec3 load_ = mix(loadOf(joint - 1.0, lift, up_), loadOf(joint, lift, up_), smoothstep(-1.0, 1.0, (layers - joint) / clamp(fine * 0.7, 0.05, 0.5)));
  // Layers finer than a pixel show their average.
  load_ = mix(load_, vec3(0.5), smoothstep(0.7, 1.8, fine));
  vec3 far_ = texture2D(cMap, cUv * vec2(0.21, 0.3) + 0.11).rgb;
  vec3 pieces = mix(far_, vec3(dot(far_, vec3(0.33))) * vec3(0.9, 0.78, 0.62), old * 0.6);
  // Whole objects, a stride across, stand out of the shreds.
  vec4 big_ = texture2D(cMap, cUv * vec2(0.37, 0.55) + 0.53);
  pieces = mix(pieces, big_.rgb, 0.45);
  pieces = max(vec3(0.0), mix(vec3(dot(pieces, vec3(0.33))), pieces, 1.75 - 0.9 * old));
  // The loads take the place of the lenses the cut has close up.
  cut = mix(cut / (0.66 + 0.68 * cLens), pieces, 0.62);
  cut *= mix(0.66, 1.28, load_.x) * mix(vec3(1.10, 0.98, 0.82), vec3(0.94, 0.99, 1.04), load_.y) * (0.72 + 0.44 * cell) * mix(1.12, 0.62, old);
  // Now and then a load is mostly soil.
  cut = mix(cut, dirt * (0.95 - 0.35 * old), 0.5 * smoothstep(0.92, 0.95, load_.z));
  cut *= mix(vec3(1.12, 0.98, 0.80), vec3(0.98, 0.96, 0.92), cell);
  cut = mix(cut, dirt * (1.45 - 0.55 * old), seam);
  bool finished = vFrom < -3.0 && vLay.z - vLay.x < 0.06;
  bool slope_ = vLay.w - vLay.x > 0.5;
  if (finished && slope_) {
    // The final cover: sod on topsoil, two feet of soil, the membrane, and a foot and a half of clay.
    vec3 clay = vec3(0.300, 0.185, 0.115) * (0.9 + 0.16 * grit);
    cut = mix(cut, clay, 1.0 - smoothstep(1.3, 1.3 + px * 0.5, below_));
    cut = mix(cut, vec3(0.010), 1.0 - smoothstep(0.80 + max(0.08, px), 0.80 + max(0.08, px) + px * 0.5, below_));
    cut = mix(cut, dirt * 1.12, 1.0 - smoothstep(0.80, 0.80 + px * 0.5, below_));
    cut = mix(cut, vec3(0.075, 0.068, 0.035), 1.0 - smoothstep(0.18, 0.18 + px * 0.5, below_));
  } else {
    float thick = finished ? 0.4 : 0.35 * smoothstep(${f1(FACE.high * FACE.run - 1)}, ${f1(FACE.high * FACE.run + 3)}, vFrom);
    cut = mix(cut, dirt * 1.1, (1.0 - smoothstep(thick, thick + max(px, 0.08), below_)) * step(0.01, thick));
  }
}`,
  });
}

/** The bores the cut runs through: casing in gravel, a clay plug above it, three quarters of the way down the waste. */
export function makeBores(xs: number[]): THREE.Mesh {
  const [pos, nrm, at]: number[][] = [[], [], []];
  const half = WELL.bore;
  for (const x of xs) {
    const [top, low] = [surface(x, FRONT), base(x, FRONT)];
    const deep = Math.min(top - low - 3, (top - low) * 0.76);
    // Half a cylinder, standing out of the cut by its own radius.
    const around = 10;
    for (let i = 0; i < around; i++) {
      const p = (k: number, y: number) => {
        const a = (k / around) * Math.PI;
        return [x - Math.cos(a) * half, y, FRONT + Math.sin(a) * half * 0.55, -Math.cos(a), 0, Math.sin(a), -Math.cos(a), top - y] as const;
      };
      for (const [k, y] of [[i, top - deep], [i + 1, top - deep], [i + 1, top], [i, top - deep], [i + 1, top], [i, top]] as const) {
        const [a, b, c, d, e, f, u, v] = p(k, y);
        pos!.push(a, b, c);
        nrm!.push(d, e, f);
        at!.push(u, v);
      }
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos!, 3));
  g.setAttribute("normal", new THREE.Float32BufferAttribute(nrm!, 3));
  g.setAttribute("aBore", new THREE.Float32BufferAttribute(at!, 2));
  const m = new THREE.MeshStandardMaterial({ roughness: 0.95 });
  m.name = "bore";
  m.customProgramCacheKey = () => "cell-bore";
  m.onBeforeCompile = (s) => {
    s.vertexShader = s.vertexShader.replace("#include <common>", "#include <common>\nattribute vec2 aBore; varying vec2 vBore;").replace("#include <begin_vertex>", "#include <begin_vertex>\nvBore = aBore;");
    s.fragmentShader = s.fragmentShader
      .replace("#include <common>", "#include <common>\nvarying vec2 vBore;\nfloat bHash(vec2 p) { p = fract(p * vec2(0.1031, 0.1137)); p += dot(p, p.yx + 33.33); return fract((p.x + p.y) * p.x); }")
      .replace(
        "#include <color_fragment>",
        `#include <color_fragment>
vec3 fill_ = mix(vec3(0.42, 0.40, 0.36), vec3(0.82, 0.78, 0.70), bHash(floor(vec2(vBore.x * 5.0, vBore.y * 7.0))));
fill_ = mix(fill_, vec3(0.42, 0.37, 0.29), step(vBore.y, 3.3));
fill_ = mix(fill_, vec3(0.27, 0.185, 0.11), step(vBore.y, 0.9));
float wide = max(0.24, fwidth(vBore.x) * 0.8);
// Slots every eight inches let the gas in below the plug.
float slot = step(3.5, vBore.y) * smoothstep(0.62, 0.8, sin(vBore.y * 9.0));
diffuseColor.rgb = mix(fill_, mix(vec3(0.02), vec3(0.16), slot), smoothstep(wide + fwidth(vBore.x), wide, abs(vBore.x)));`,
      );
  };
  const mesh = new THREE.Mesh(g, m);
  mesh.name = "bores";
  mesh.receiveShadow = true;
  return mesh;
}
