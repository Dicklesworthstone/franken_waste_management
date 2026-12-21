/**
 * A landfill cut open, built up from its filings: one layer for each year's waste, as thick as the engine says that
 * waste is by now. The fill and gas twins both stand on it. The footprint is square and the slopes are regular; the
 * volumes in it are the ones that count.
 */
import * as THREE from "three";
import { clamp, mix, reduced, rng } from "./lib";
import { daylight, stage, type Options, type Stage } from "./stage";

/** Half the footprint at ground level, then how far it goes down and up, in scene units. */
const HALF = 32;
export const DOWN = 4.2;
export const UP = 21;
/** Half-widths at the bottom of the pit and the top of the mound, as shares of the footprint. */
const FLOOR = 0.8;
const CROWN = 0.35;
const LEVELS = 400;
const TEXELS = 512;

export const halfAt = (y: number) => HALF * (y < 0 ? mix(1, FLOOR, -y / DOWN) : mix(1, CROWN, y / UP));
/** Volume below each of LEVELS + 1 evenly spaced heights, as a share of the whole. */
const below = (() => {
  const sum = [0];
  const step = (UP + DOWN) / LEVELS;
  for (let i = 0; i < LEVELS; i++) sum.push(sum[i]! + halfAt(-DOWN + (i + 0.5) * step) ** 2);
  return sum.map((v) => v / sum[LEVELS]!);
})();
/** How high the waste stands once a share of the permitted volume is full. */
export function heightOf(share: number) {
  const s = clamp(share, 0, 1);
  let lo = 0;
  let hi = LEVELS;
  while (hi - lo > 1) {
    const m = (lo + hi) >> 1;
    if (below[m]! <= s) lo = m;
    else hi = m;
  }
  const t = (s - below[lo]!) / (below[hi]! - below[lo]!);
  return -DOWN + ((lo + t) / LEVELS) * (UP + DOWN);
}
/** Metres of waste from the bottom of the pit to the top, for a permitted volume on a footprint. */
export const metres = (permit: number, area: number) => {
  const step = (UP + DOWN) / LEVELS;
  let mean = 0;
  for (let i = 0; i < LEVELS; i++) mean += (halfAt(-DOWN + (i + 0.5) * step) / HALF) ** 2 / LEVELS;
  return permit / area / mean;
};

export interface Packing {
  density: number;
  soil: number;
  strain: number;
}
/** The middle case in twin.rs, which the filed years are always read at. */
export const MIDDLE: Packing = { density: 0.8, soil: 12, strain: 15 };
export interface Fill {
  start: number;
  known: number;
  permit_m3: number;
  tons: number[];
  volume: number[];
  settled: number[];
  closes: number | null;
  filed_closes: number | null;
  takes: number;
  filed_takes: number;
  worth: number;
  gas?: { made: number[]; decades: number[][]; at_filing: number; collected: number; with_better: number; next_30: number };
}
/** The volume each year's waste takes up at a moment, counted in years from the first of January of the first. */
export function layers(f: Fill, plan: Packing, t: number) {
  return f.tons.map((tons, n) => {
    const placed = clamp(t - n, 0, 1);
    if (!placed) return 0;
    const p = n < f.known ? MIDDLE : plan;
    const age = Math.max(0, t - n - 1);
    const i = Math.min(f.settled.length - 1, Math.floor(age));
    const s = mix(f.settled[i]!, f.settled[Math.min(f.settled.length - 1, i + 1)]!, age - Math.floor(age));
    return ((tons * placed) / p.density) * (1 + p.soil / 100 - (plan.strain / 100) * s);
  });
}

export type Paint = (n: number, into: THREE.Color) => void;
export interface Mound {
  st: Stage;
  /** Draws the waste at a moment. `paint` colours each year's layer. */
  show(f: Fill, plan: Packing, t: number, paint: Paint): number;
  /** Where the wells reach the surface, and how hard they draw. */
  wells(n: number): void;
  top: number;
  tick?: (dt: number, clock: number) => void;
}

export function mound(root: HTMLElement, o: { gas?: boolean; view: Options["view"]; tick: (dt: number, clock: number) => void }): Mound | undefined {
  const st = stage(root, { fov: 27, sway: 6, shadows: true, exposure: o.gas ? 1.05 : 1.16, view: o.view, tick: (dt, clock) => tick(dt, clock) });
  if (!st) return undefined;
  const { scene, renderer } = st;
  renderer.localClippingEnabled = true;
  daylight(scene, o.gas ? { sun: [-60, 60, 30], power: 1.1, sky: "#7f9bd0", earth: "#1a1220", fill: 0.7, reach: 70 } : { sun: [-58, 72, 44], power: 3, sky: "#b6cfe0", earth: "#2a2213", fill: 0.9, reach: 70 });

  /* The ground, with a square pit in it. */
  const G = 45;
  const ring = new THREE.Shape([new THREE.Vector2(-G, -G), new THREE.Vector2(G, -G), new THREE.Vector2(G, G), new THREE.Vector2(-G, G)]);
  ring.holes.push(new THREE.Path([new THREE.Vector2(-HALF, -HALF), new THREE.Vector2(-HALF, HALF), new THREE.Vector2(HALF, HALF), new THREE.Vector2(HALF, -HALF)]));
  const noise = `
varying vec3 vAt;
float hash(vec2 p){return fract(sin(dot(p,vec2(41.3,289.1)))*43758.5453);}
float noise(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+vec2(1,1)),f.x),f.y);}`;
  /** A surface whose colour is worked out from where it is. */
  const surface = (colour: string, uniforms: Record<string, THREE.IUniform> = {}, extra: THREE.MeshStandardMaterialParameters = {}, glow = "") => {
    const m = new THREE.MeshStandardMaterial({ roughness: 0.95, ...extra });
    m.onBeforeCompile = (s) => {
      Object.assign(s.uniforms, uniforms);
      s.vertexShader = s.vertexShader.replace("#include <common>", "#include <common>\nvarying vec3 vAt;").replace("#include <begin_vertex>", "#include <begin_vertex>\nvAt = position;");
      const names = Object.entries(uniforms).map(([k, u]) => `uniform ${u.value instanceof THREE.Texture ? "sampler2D" : "float"} ${k};`).join("\n");
      s.fragmentShader = s.fragmentShader
        .replace("#include <common>", `#include <common>\n${noise}\n${names}`)
        .replace("#include <color_fragment>", `#include <color_fragment>\n${colour}`)
        .replace("#include <emissivemap_fragment>", `#include <emissivemap_fragment>\n${glow}`);
    };
    // three.js shares a compiled program between materials whose hook reads the same, and all of these do.
    m.customProgramCacheKey = () => colour + glow;
    return m;
  };
  const dim = o.gas ? 0.42 : 1;
  const turf = new THREE.Mesh(
    new THREE.ShapeGeometry(ring).rotateX(-Math.PI / 2),
    surface(`float n = noise(vAt.xz*.35)*.6 + noise(vAt.xz*1.7)*.4;
vec2 q = abs(fract(vAt.xz/8. - .5) - .5)*8./max(fwidth(vAt.xz), vec2(1e-4));
diffuseColor.rgb = mix(vec3(.075,.105,.05), vec3(.135,.17,.08), n) * ${dim.toFixed(2)};
diffuseColor.rgb = mix(diffuseColor.rgb, vec3(.62,.72,.4)*${dim.toFixed(2)}, (1.-smoothstep(0.,1.2,min(q.x,q.y)))*.09);`),
  );
  turf.receiveShadow = true;
  const depth = 11;
  const sides = new THREE.Mesh(
    new THREE.BoxGeometry(G * 2, depth, G * 2).translate(0, -depth / 2, 0),
    surface(`float w = vAt.y + sin(vAt.x*.08 + vAt.z*.1)*.5 + noise(vAt.xz*.3)*.4;
float b = fract(w/2.7);
diffuseColor.rgb = mix(vec3(.15,.11,.065), vec3(.30,.225,.13), smoothstep(.1,.5,b)*(1.-smoothstep(.7,1.,b))) * ${dim.toFixed(2)};
if (vAt.y > -.01) discard;`),
  );
  scene.add(turf, sides);

  /* The pit: its liner shows wherever nothing is lying on it. */
  const pit = new THREE.BufferGeometry();
  {
    const f = HALF * FLOOR;
    const c = [[-1, -1], [1, -1], [1, 1], [-1, 1]] as const;
    const pos: number[] = [];
    c.forEach(([x1, z1], i) => {
      const [x2, z2] = c[(i + 1) % 4]!;
      const [a, b, d, e] = [[x1 * HALF, 0, z1 * HALF], [x2 * HALF, 0, z2 * HALF], [x2 * f, -DOWN, z2 * f], [x1 * f, -DOWN, z1 * f]];
      pos.push(...a!, ...b!, ...d!, ...a!, ...d!, ...e!);
    });
    pos.push(-f, -DOWN, -f, f, -DOWN, -f, f, -DOWN, f, -f, -DOWN, -f, f, -DOWN, f, -f, -DOWN, f);
    pit.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
    pit.computeVertexNormals();
  }
  const liner = new THREE.Mesh(pit, new THREE.MeshStandardMaterial({ color: o.gas ? "#15181f" : "#262b2a", roughness: 0.55, side: THREE.DoubleSide }));
  liner.receiveShadow = true;
  scene.add(liner);

  /* The waste. Everything is modelled at its permitted height and clipped at today's. */
  const lid = new THREE.Plane(new THREE.Vector3(0, -1, 0), 0);
  const clip = { clippingPlanes: [lid], clipShadows: true, side: THREE.DoubleSide };
  const strata = new THREE.DataTexture(new Uint8Array(TEXELS * 4), 1, TEXELS);
  strata.magFilter = strata.minFilter = THREE.LinearFilter;
  strata.colorSpace = THREE.SRGBColorSpace;
  const look = { uStrata: { value: strata }, uTime: { value: 0 } };
  const face = surface(
    `float v = (vAt.y + ${DOWN.toFixed(2)}) / ${(UP + DOWN).toFixed(2)};
float across = abs(vAt.x) + abs(vAt.z);
float wob = (noise(vec2(across*.5, vAt.y*2.))-.5)*.010 + (noise(vec2(across*2.6, vAt.y*7.))-.5)*.005;
vec4 lay = texture2D(uStrata, vec2(.5, v + wob));
float grit = noise(vec2(across*5., vAt.y*13.))*.5 + noise(vec2(across*13., vAt.y*31.))*.5;
diffuseColor.rgb = lay.rgb * (.74 + grit*.5) * mix(.5, 1., lay.a);`,
    look,
    clip,
    o.gas ? `totalEmissiveRadiance += lay.rgb * lay.a * (.62 + .1*sin(uTime*1.3 + vAt.y*1.7 + across*.12)) * (.65 + grit*.55);` : `totalEmissiveRadiance += lay.rgb * .08;`,
  );
  /** One wall of the cut, from the middle out to the slope. */
  const wall = (x: 0 | 1) => {
    const rows = 40;
    const pos: number[] = [];
    const at = (y: number, u: number) => (x ? [halfAt(y) * u, y, 0] : [0, y, halfAt(y) * u]);
    for (let j = 0; j < rows; j++) {
      const [y1, y2] = [j, j + 1].map((n) => mix(-DOWN, UP, n / rows)) as [number, number];
      const [a, b, c, d] = [at(y1, 0), at(y1, 1), at(y2, 1), at(y2, 0)];
      if (x) pos.push(...a, ...b, ...c, ...a, ...c, ...d);
      else pos.push(...b, ...a, ...d, ...b, ...d, ...c);
    }
    const g = new THREE.BufferGeometry().setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
    g.computeVertexNormals();
    return new THREE.Mesh(g, face);
  };
  const cuts = [wall(0), wall(1)];
  for (const c of cuts) c.receiveShadow = true;
  scene.add(...cuts);

  /** The outside, less the corner that is cut away. */
  const hill = new THREE.BufferGeometry();
  {
    const pos: number[] = [];
    const [a, b] = [HALF, HALF * CROWN];
    const quad = (p: number[][]) => pos.push(...p[0]!, ...p[1]!, ...p[2]!, ...p[0]!, ...p[2]!, ...p[3]!);
    quad([[-a, 0, -a], [-b, UP, -b], [b, UP, -b], [a, 0, -a]]);
    quad([[-a, 0, a], [-b, UP, b], [-b, UP, -b], [-a, 0, -a]]);
    quad([[a, 0, -a], [b, UP, -b], [b, UP, 0], [a, 0, 0]]);
    quad([[0, 0, a], [0, UP, b], [-b, UP, b], [-a, 0, a]]);
    hill.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
    hill.computeVertexNormals();
  }
  const grass = new THREE.Mesh(
    hill,
    surface(
      `float n = noise(vAt.xz*.6 + vAt.y)*.6 + noise(vAt.xz*2.4)*.4;
diffuseColor.rgb = mix(vec3(.15,.21,.075), vec3(.30,.36,.14), n) * ${o.gas ? "0.5" : "1.0"};
float bench = abs(fract(vAt.y/3.4) - .5);
diffuseColor.rgb = mix(diffuseColor.rgb, vec3(.40,.34,.2)*${o.gas ? "0.4" : "1.0"}, smoothstep(.44,.48,bench)*.6);`,
      {},
      clip,
    ),
  );
  grass.castShadow = grass.receiveShadow = true;
  scene.add(grass);
  const cap = new THREE.Mesh(
    new THREE.ShapeGeometry(new THREE.Shape([[-1, -1], [1, -1], [1, 0], [0, 0], [0, 1], [-1, 1]].map(([x, z]) => new THREE.Vector2(x, -z!)))).rotateX(-Math.PI / 2),
    surface(
      `float n = noise(vAt.xz*9.)*.5 + noise(vAt.xz*31.)*.5;
diffuseColor.rgb = mix(vec3(.27,.20,.115), vec3(.47,.36,.22), n) * ${o.gas ? "0.5" : "1.0"};`,
      {},
      { side: THREE.DoubleSide },
    ),
  );
  cap.receiveShadow = true;
  scene.add(cap);

  /* The permitted shape, in outline. */
  const lines: number[] = [];
  const loopAt = (y: number) => {
    const w = halfAt(y);
    const c = [[-w, -w], [w, -w], [w, w], [-w, w]] as const;
    c.forEach(([x, z], i) => {
      const [x2, z2] = c[(i + 1) % 4]!;
      lines.push(x, y, z, x2, y, z2);
    });
  };
  for (const s of [0.25, 0.5, 0.75, 1]) loopAt(UP * s);
  for (const [x, z] of [[-1, -1], [1, -1], [1, 1], [-1, 1]] as const) lines.push(x * HALF, 0, z * HALF, x * HALF * CROWN, UP, z * HALF * CROWN);
  const ghost = new THREE.LineSegments(
    new THREE.BufferGeometry().setAttribute("position", new THREE.Float32BufferAttribute(lines, 3)),
    new THREE.LineBasicMaterial({ color: o.gas ? "#b8a7ff" : "#d4f53c", transparent: true, opacity: o.gas ? 0.16 : 0.42, depthWrite: false }),
  );
  scene.add(ghost);

  /* Trucks and a compactor on the top, once there is room for them. */
  const crew = new THREE.Group();
  const roll = rng(11);
  const rigs = Array.from({ length: 5 }, (_, i) => {
    const g = new THREE.Group();
    const body = new THREE.Mesh(new THREE.BoxGeometry(1.5, 0.75, 0.7), new THREE.MeshStandardMaterial({ color: i ? ["#e9ede4", "#cfe0ee", "#ffb454", "#e9ede4"][i - 1]! : "#ffc23c", roughness: 0.5 }));
    body.position.set(-0.25, 0.62, 0);
    const cab = new THREE.Mesh(new THREE.BoxGeometry(0.5, 0.62, 0.64), new THREE.MeshStandardMaterial({ color: i ? "#35c6a8" : "#2b2f2a", roughness: 0.5 }));
    cab.position.set(0.82, 0.5, 0);
    g.add(body, cab);
    body.castShadow = cab.castShadow = true;
    crew.add(g);
    return { g, at: roll(), lane: i ? -0.28 - i * 0.14 : -0.16, pace: i ? 0.05 + roll() * 0.03 : 0.09 };
  });
  if (!o.gas) scene.add(crew);

  /* Gas wells, a header pipe, and what comes up them. */
  const pipes = new THREE.Group();
  const MOTES = 700;
  const rise = new THREE.BufferGeometry().setAttribute("position", new THREE.Float32BufferAttribute(new Float32Array(MOTES * 3), 3));
  const puffs = new THREE.Points(rise, new THREE.PointsMaterial({ color: "#ffd08a", size: 0.62, map: spark(), transparent: true, opacity: 0.9, depthWrite: false, blending: THREE.AdditiveBlending }));
  puffs.frustumCulled = false;
  const spots: [number, number][] = [];
  for (let i = -3; i <= 3; i++) for (let j = -3; j <= 3; j++) if (!(i >= 0 && j >= 0)) spots.push([i * 8.4 + (j % 2) * 1.6, j * 8.4]);
  // The two rows along the cut show their pipes all the way down.
  for (let i = 1; i <= 3; i++) spots.push([i * 8.2 - 1.6, 0.14], [0.14, i * 8.2 - 1.6]);
  const steel = new THREE.MeshStandardMaterial({ color: "#dfe7ff", roughness: 0.35, metalness: 0.4, emissive: "#8f9cff", emissiveIntensity: 0.25 });
  const tubes = spots.map(([x, z]) => {
    const t = new THREE.Mesh(new THREE.CylinderGeometry(0.13, 0.13, 1, 8).translate(0, -0.5, 0), steel);
    t.position.set(x, 0, z);
    pipes.add(t);
    return t;
  });
  const motes = Array.from({ length: MOTES }, () => ({ w: Math.floor(roll() * spots.length), p: roll(), x: (roll() - 0.5) * 6, v: 0.16 + roll() * 0.2 }));
  if (o.gas) scene.add(pipes, puffs);
  let drawn = 1;

  const c = new THREE.Color();
  const api: Mound = {
    st,
    top: -DOWN,
    show(f, plan, t, paint) {
      const v = layers(f, plan, t);
      const pic = strata.image.data as Uint8Array;
      let sum = 0;
      let texel = 0;
      const total = v.reduce((a, b) => a + b, 0);
      for (let n = 0; n < v.length && texel < TEXELS; n++) {
        if (!v[n]) continue;
        sum += v[n]!;
        const to = Math.round(((heightOf(sum / f.permit_m3) + DOWN) / (UP + DOWN)) * TEXELS);
        paint(n, c);
        const [r, g, b] = [c.r, c.g, c.b].map((x) => Math.round(clamp(x, 0, 1) * 255)) as [number, number, number];
        const from = texel;
        for (; texel < to; texel++) {
          // A skin of cover soil between one year and the next.
          const skin = to - from > 4 && texel === to - 1;
          pic.set([r, g, b, skin ? 90 : 255], texel * 4);
        }
      }
      for (; texel < TEXELS; texel++) if (texel) pic.copyWithin(texel * 4, (texel - 1) * 4, texel * 4);
      strata.needsUpdate = true;
      const top = (api.top = heightOf(total / f.permit_m3));
      lid.constant = top;
      const w = halfAt(top);
      cap.position.y = top + 0.01;
      cap.scale.set(w, 1, w);
      crew.position.y = top;
      crew.visible = t < f.tons.length;
      tubes.forEach((tube, i) => {
        const [x, z] = spots[i]!;
        const reach = Math.max(Math.abs(x), Math.abs(z));
        // The surface over this well: the flat top, or the slope beside it.
        const slope = reach <= w ? top : UP * ((1 - reach / HALF) / (1 - CROWN));
        const y = Math.min(top, slope);
        tube.visible = y > -DOWN * 0.4;
        tube.position.y = y + 1;
        tube.scale.y = Math.max(0.1, y + DOWN * 0.7 + 1);
      });
      return total;
    },
    wells(n) {
      drawn = n;
    },
  };
  const tick = (dt: number, clock: number) => {
    look.uTime.value = clock;
    o.tick(dt, clock);
    const w = halfAt(api.top);
    for (const r of rigs) {
      r.at = (r.at + (reduced ? 0 : dt * r.pace)) % 1;
      const back = r.at > 0.5;
      const u = back ? 2 - r.at * 2 : r.at * 2;
      r.g.position.set(mix(-0.9, 0.82, u) * w, 0, r.lane * w);
      r.g.rotation.y = back ? Math.PI : 0;
    }
    if (!o.gas) return;
    const p = rise.attributes.position as THREE.BufferAttribute;
    const n = Math.round(MOTES * clamp(drawn, 0, 1));
    for (let i = 0; i < n; i++) {
      const m = motes[i]!;
      m.p += reduced ? 0 : dt * m.v;
      if (m.p > 1) m.p -= 1;
      const tube = tubes[m.w]!;
      const [x, z] = spots[m.w]!;
      const y = tube.position.y;
      if (!tube.visible) {
        p.setXYZ(i, 0, -999, 0);
        continue;
      }
      // Drawn in from the side, then up the pipe and out.
      const pull = clamp(m.p / 0.45, 0, 1);
      const lift = clamp((m.p - 0.35) / 0.65, 0, 1);
      const off = m.x * (1 - pull) ** 1.6;
      const along = z === 0.14;
      p.setXYZ(i, x + (along || x !== 0.14 ? off : 0), mix(-DOWN * 0.5 + Math.abs(m.x) * 0.8, y + 2.6, lift), z + (x === 0.14 ? off : 0) + (along ? 0.1 : 0));
    }
    rise.setDrawRange(0, n);
    p.needsUpdate = true;
  };
  return api;
}
function spark() {
  const c = document.createElement("canvas");
  c.width = c.height = 32;
  const g = c.getContext("2d")!;
  const f = g.createRadialGradient(16, 16, 0, 16, 16, 16);
  f.addColorStop(0, "#fff");
  f.addColorStop(0.35, "rgb(255 255 255 / .6)");
  f.addColorStop(1, "rgb(255 255 255 / 0)");
  g.fillStyle = f;
  g.fillRect(0, 0, 32, 32);
  return new THREE.CanvasTexture(c);
}
