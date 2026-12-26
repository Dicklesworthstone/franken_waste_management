/**
 * Trees grown to species, with the cap turf they stand in. species.ts holds what sets each kind apart.
 *
 * Each tree is a skeleton first. Conifers put out whorled, tiered or crowded limbs from a leading stem; broadleaves colonise the
 * space inside a crown of their species' outline, twig by twig, and every limb is as thick as the number of twigs
 * it feeds calls for (the pipe model). foliage.ts paints the bark, leaves and needles.
 *
 * Each tree takes one number pair, the deflection of its tip in metres, and bends along the first cantilever mode of its
 * own tapered stem and crown, limbs and shadows with it. The wind engine works that pair out (breeze.ts) from what
 * `treePhysics` says of the tree.
 *
 * Metres, y up. A tree stands on its group's origin.
 */
import * as THREE from "three";
import { breeze, type Wind } from "./breeze";
import { v3 } from "./kit";
import { clamp01, lerp, Noise3, rng, smoothstep } from "./maths";
import { blend, type Mip, type Painted, painting } from "./foliage";
import { painters } from "./painters";
import { atOnce, slowly } from "./slowly";
import { SPECIES, type Broad, type Cord, type Lod, type Pine, type Spec, type Species, type Tier } from "./species";

export { SPECIES, type Lod, type Species };

const TAU = Math.PI * 2;
const UP = v3(0, 1, 0);

/* ---------- What the wind engine needs ---------- */

export interface TreePhysics {
  height: number;
  dbh: number;
  /** Stem radius at a height: `radius(y) = base · (1 − y/height)^taper`. */
  baseRadius: number;
  taper: number;
  /** Young's modulus of the standing stem, Pa (green clear wood times `STANDING`), and density of green wood, kg/m³. */
  modulus: number;
  density: number;
  /** Branches and foliage, green, kg, and where their weight sits, metres up. */
  crownMass: number;
  crownBase: number;
  crownCentre: number;
  /** Outline of the crown seen from the side, m², and the share of it that stops wind when still. */
  crownArea: number;
  solidity: number;
  /**
   * How drag falls as the crown folds: above 5 m/s its coefficient goes as the wind to this power. In wind tunnels at
   * 20 m/s, hardwoods in leaf kept 0.15 to 0.22 (Vollsinger and others 2005), redcedar 0.22, and hemlock and pine 0.47
   * (Rudnicki, Mitchell and Novak 2004), out of about 0.85 when still.
   */
  fold: number;
  /** Sources for the numbers above. */
  source: string;
}

/**
 * Stiffness of a standing stem as a share of clear green wood clamped at the ground. Bark adds girth but little stiffness,
 * knots and young wood soften the stem, and the roots give. Moore and Maguire's regression on 602 measured conifers,
 * f = 0.0948 + (3.4317 − 0.7765 if a pine) · dbh[cm]/H²[m], as quoted in Forests 11(9) 915, asks for 0.40 to 0.50 over
 * loblollies of 12 to 32 m and redcedars of 7 to 14 m, with the tree's own weight pulling it over. trees.test.ts holds the two together.
 */
export const STANDING = 0.44;

/** The physical inputs for one tree of a species. Height and diameter default to the species' own. */
export function treePhysics(species: Species, size: { height?: number; dbh?: number } = {}): TreePhysics {
  const s = SPECIES[species];
  const height = size.height ?? s.height;
  const dbh = size.dbh ?? s.dbh * (height / s.height);
  const cm = dbh * 100;
  // Jenkins and others (2003), Forest Science 49(1), tables 4 and 6: dry mass, then the shares in each part.
  const total = Math.exp(s.biomass[0] + s.biomass[1] * Math.log(cm));
  const share = (a: number, b: number) => Math.exp(a + b / cm);
  const stem = s.conifer ? share(-0.3737, -1.8055) + share(-2.098, -1.1432) : share(-0.3065, -5.424) + share(-2.0129, -1.6805);
  const crownBase = s.base * height;
  const long = height - crownBase;
  const wide = s.crown * (height / s.height);
  let area = 0;
  let moment = 0;
  let mass = 0;
  for (let i = 0; i < 60; i++) {
    const u = (i + 0.5) / 60;
    const r = s.outline(u) * wide;
    area += (2 * r * long) / 60;
    mass += r * r;
    moment += r * r * (crownBase + u * long);
  }
  return {
    height,
    dbh,
    baseRadius: dbh / 2 / (1 - 1.37 / height) ** s.taper,
    taper: s.taper,
    modulus: s.modulus * STANDING,
    density: 1000 * s.gravity * (1 + s.moisture),
    crownMass: total * (1 - stem) * (1 + s.moisture),
    crownBase,
    crownCentre: moment / mass,
    crownArea: area,
    solidity: s.solidity,
    fold: s.leaf.kind === "cord" ? -0.95 : s.conifer ? -0.43 : -1,
    source: "Wood Handbook (FPL-GTR-282) ch. 4 and 5, green values; Jenkins et al. 2003 biomass tables 4 and 6; stiffness brought to measured sway frequencies (Moore and Maguire 2004); crown outline from this file",
  };
}

/**
 * First sway mode of a tree by Stodola's iteration: natural frequency, Hz, and the shape as a quartic with no root slope.
 * The tree's own weight pulls it further over as it leans, which slows it by a tenth or so.
 */
export function swayMode(p: TreePhysics): { hertz: number; shape: [number, number, number] } {
  const n = 200;
  const dy = p.height / n;
  const y = Float64Array.from({ length: n + 1 }, (_, i) => i * dy);
  const r = y.map((v) => Math.max(0.004, p.baseRadius * Math.max(0, 1 - v / p.height) ** p.taper));
  const EI = r.map((v) => (p.modulus * Math.PI * v ** 4) / 4);
  const m = r.map((v) => p.density * Math.PI * v * v);
  // The crown's mass rides on the stem over the crown's length.
  const long = p.height - p.crownBase;
  let sum = 0;
  const lay = y.map((v) => {
    const u = (v - p.crownBase) / long;
    const w = u > 0 && u < 1 ? Math.sin(Math.PI * Math.sqrt(u)) : 0;
    sum += w * dy;
    return w;
  });
  for (let i = 0; i <= n; i++) m[i] = m[i]! + (p.crownMass * lay[i]!) / sum;
  let phi = y.map((v) => (v / p.height) ** 2);
  let w2 = 0;
  /** How far the stem gives under a bending moment. */
  const give = (bend: Float64Array) => {
    const out = new Float64Array(n + 1);
    let slope = 0;
    for (let i = 1; i <= n; i++) {
      const s = slope + 0.5 * dy * (bend[i - 1]! / EI[i - 1]! + bend[i]! / EI[i]!);
      out[i] = out[i - 1]! + 0.5 * dy * (slope + s);
      slope = s;
    }
    return out;
  };
  for (let pass = 0; pass < 60; pass++) {
    const shear = new Float64Array(n + 1);
    const swing = new Float64Array(n + 1);
    const weight = new Float64Array(n + 1);
    const lean = new Float64Array(n + 1);
    for (let i = n - 1; i >= 0; i--) {
      shear[i] = shear[i + 1]! + 0.5 * dy * (m[i]! * phi[i]! + m[i + 1]! * phi[i + 1]!);
      swing[i] = swing[i + 1]! + 0.5 * dy * (shear[i]! + shear[i + 1]!);
      weight[i] = weight[i + 1]! + 0.5 * dy * 9.80665 * (m[i]! + m[i + 1]!);
      lean[i] = lean[i + 1]! + 0.5 * (weight[i]! + weight[i + 1]!) * (phi[i + 1]! - phi[i]!);
    }
    const [thrown, sagged] = [give(swing), give(lean)];
    w2 = (1 - sagged[n]!) / thrown[n]!;
    phi = thrown.map((v, i) => v * w2 + sagged[i]!);
  }
  // Least squares for a2 ξ² + a3 ξ³ + a4 ξ⁴ with the tip held at one.
  let [a, b, c, d, e] = [0, 0, 0, 0, 0];
  for (let i = 1; i <= n; i++) {
    const x = i / n;
    const [f, g, t] = [x ** 2 - x ** 4, x ** 3 - x ** 4, phi[i]! - x ** 4];
    a += f * f;
    b += f * g;
    c += g * g;
    d += f * t;
    e += g * t;
  }
  const det = a * c - b * b;
  const a2 = (d * c - e * b) / det;
  const a3 = (a * e - b * d) / det;
  return { hertz: Math.sqrt(w2) / TAU, shape: [a2, a3, 1 - a2 - a3] };
}

/* ---------- Bending in the wind ---------- */

interface Sway {
  uTall: { value: number };
  uMode: { value: THREE.Vector3 };
}
const SWAY = `attribute vec2 aSway;
attribute vec2 wind;
uniform float uTall;
uniform vec3 uMode;
// The tip moves by aSway; the stem follows its first mode; a limb turns with the stem where it joins and trails a little beyond.
vec3 swayTurn(vec3 r, vec2 u, float th) {
  vec3 k = vec3(u.y, 0.0, -u.x);
  return r * cos(th) + cross(k, r) * sin(th) + k * dot(k, r) * (1.0 - cos(th));
}
void swayAt(out vec2 d, out vec2 u, out float phi, out float slope) {
  vec3 a = instanceMatrix[0].xyz;
  vec3 c = instanceMatrix[2].xyz;
  vec3 w = vec3(aSway.x, 0.0, aSway.y);
  d = vec2(dot(a, w), dot(c, w)) / dot(a, a);
  float m = length(d);
  u = m > 1e-5 ? d / m : vec2(1.0, 0.0);
  float q = wind.x;
  phi = q * q * (uMode.x + q * (uMode.y + q * uMode.z));
  slope = m * q * (2.0 * uMode.x + q * (3.0 * uMode.y + q * 4.0 * uMode.z)) / uTall;
}
vec3 swayPoint(vec3 p) {
  vec2 d; vec2 u; float phi; float slope;
  swayAt(d, u, phi, slope);
  vec3 foot = vec3(0.0, wind.x * uTall, 0.0);
  vec3 q = foot + swayTurn(p - foot, u, atan(slope));
  float m = length(d);
  return q + vec3(d.x, 0.0, d.y) * (phi + wind.y) - vec3(0.0, m * phi * slope / 3.0 + m * wind.y * 0.25, 0.0);
}
vec3 swayNormal(vec3 n) {
  vec2 d; vec2 u; float phi; float slope;
  swayAt(d, u, phi, slope);
  return swayTurn(n, u, atan(slope));
}`;

/** Sunlight through a leaf: what lands on the far side comes out greener and softer. */
const THROUGH = `
uniform vec3 uThrough;
vec3 leafThrough(vec3 light, vec3 dir, vec3 n, vec3 view, vec3 tint) {
  float back = 0.5 - 0.5 * dot(n, dir);
  float glow = pow(max(dot(-view, dir), 0.0), 5.0);
  return light * tint * uThrough * RECIPROCAL_PI * (0.55 * back + 1.15 * glow);
}`;

/** Cut edges one pixel wide at any distance, whether or not the edge is multisampled. */
const EDGE = `
#ifdef USE_ALPHATEST
  // A card seen on edge would draw a streak that no real spray shows, so it fades out as it turns away.
  vec3 across = normalize(cross(dFdx(vViewPosition), dFdy(vViewPosition)));
  diffuseColor.a *= smoothstep(0.05, 0.3, abs(dot(across, normalize(vViewPosition))));
  // Needles are finer than a pixel from a few metres off: they cover part of it, so part of its samples (or, without
  // multisampling, a fine stipple of pixels) are drawn.
  float cut = clamp((diffuseColor.a - alphaTest) / max(fwidth(diffuseColor.a), 1e-4) + 0.5, 0.0, 1.0);
  diffuseColor.a = mix(cut, clamp(diffuseColor.a * 1.5, 0.0, 1.0), uSoft);
  #ifdef ALPHA_TO_COVERAGE
  if (diffuseColor.a < 0.02) discard;
  #else
  if (diffuseColor.a < mix(0.5, 0.06 + 0.88 * fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))), uSoft)) discard;
  diffuseColor.a = 1.0;
  #endif
#endif`;

/** Lights a material as leaves: the sun shines through them, and in shade they show their own green, not a sheen of blue sky. */
export function leafLight(shader: { uniforms: Record<string, THREE.IUniform>; fragmentShader: string }, through: THREE.Color) {
  shader.uniforms.uThrough = { value: through };
  const direct = "RE_Direct( directLight, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight );";
  shader.fragmentShader = shader.fragmentShader
    .replace("#include <common>", "#include <common>\n" + THROUGH)
    // Leaf normals describe the crown, not the card, so the back of a card is lit like its front.
    .replace("#include <normal_fragment_begin>", THREE.ShaderChunk.normal_fragment_begin.replace("normal *= faceDirection;", ""))
    .replace("#include <lights_physical_fragment>", "#include <lights_physical_fragment>\nmaterial.specularColor *= 0.45;\nmaterial.specularF90 = 0.35;")
    .replace("#include <lights_fragment_begin>", THREE.ShaderChunk.lights_fragment_begin.replaceAll(direct, `${direct}\nreflectedLight.directDiffuse += leafThrough( directLight.color, directLight.direction, geometryNormal, geometryViewDir, diffuseColor.rgb );`))
    .replace("#include <lights_fragment_maps>", THREE.ShaderChunk.lights_fragment_maps.replace("iblIrradiance += getIBLIrradiance( geometryNormal );", "iblIrradiance += 0.8 * getIBLIrradiance( geometryNormal ) + 0.5 * uThrough * getIBLIrradiance( - geometryNormal );"));
}

function bends<M extends THREE.Material>(m: M, sway: Sway, leaf?: THREE.Color, bark?: THREE.Color, soft = 0): M {
  m.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, sway);
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\n" + SWAY)
      .replace("#include <beginnormal_vertex>", "#include <beginnormal_vertex>\nobjectNormal = swayNormal(objectNormal);")
      .replace("#include <begin_vertex>", "#include <begin_vertex>\ntransformed = swayPoint(transformed);");
    if (bark) {
      // Vertex alpha is how rough the bark is: full on a bole, none on a twig.
      shader.uniforms.uBark = { value: bark };
      shader.fragmentShader = shader.fragmentShader
        .replace("#include <common>", "#include <common>\nuniform vec3 uBark;")
        .replace("#include <map_fragment>", "diffuseColor.rgb *= mix(uBark, texture2D(map, vMapUv).rgb, vColor.a);")
        .replace("#include <color_fragment>", "diffuseColor.rgb *= vColor.rgb;")
        .replace("#include <normal_fragment_maps>", THREE.ShaderChunk.normal_fragment_maps.replace("mapN.xy *= normalScale;", "mapN.xy *= normalScale * vColor.a;"));
    }
    shader.uniforms.uSoft = { value: soft };
    if (m instanceof THREE.MeshDepthMaterial && soft)
      shader.fragmentShader = shader.fragmentShader.replace("#include <alphatest_fragment>", "#ifdef USE_ALPHATEST\nif (diffuseColor.a < 0.26) discard;\n#endif");
    if (!leaf) return;
    leafLight(shader, leaf);
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", "#include <common>\nuniform float uSoft;")
      .replace("#include <alphatest_fragment>", EDGE);
  };
  m.customProgramCacheKey = () => (leaf ? "tree-leaf-5" : bark ? "tree-wood-3" : `tree-depth-3-${soft}`) + m.type;
  return m;
}

/* ---------- Skeletons ---------- */

interface Node {
  p: THREE.Vector3;
  parent: number;
  r: number;
  /** On the leading stem. */
  stem: boolean;
  /** Height at which this limb leaves the stem, and the distance out along it. */
  join: number;
  out: number;
}
interface Spray {
  p: THREE.Vector3;
  /** The way the twig points. */
  d: THREE.Vector3;
  size: number;
  join: number;
  out: number;
  /** Light that gets this far into the crown, 0 to 1. */
  lit: number;
  /** Spanish moss, hanging from the limb. */
  moss?: boolean;
}
interface Skeleton {
  nodes: Node[];
  sprays: Spray[];
  cones: { p: THREE.Vector3; d: THREE.Vector3; join: number; out: number }[];
  height: number;
  /** Greatest distance of a twig from the stem. */
  reach: number;
}

/** Stem nodes from below ground to `top`, wandering a little. */
function stem(nodes: Node[], s: Spec, top: number, step: number, sweep: number, r: () => number) {
  const n = Math.max(3, Math.round((top + 0.4) / step));
  const [a, b, c, e] = [r() * TAU, r() * TAU, r() * 0.5 + 0.7, r() * 0.8 + 1.6];
  const base = s.dbh / 2 / (1 - 1.37 / s.height) ** s.taper;
  for (let i = 0; i <= n; i++) {
    const y = lerp(-0.4, top, i / n);
    const t = Math.max(0, y) / s.height;
    const w = sweep * smoothstep(0, 0.25, t);
    nodes.push({
      p: v3(w * (Math.sin(t * TAU * c + a) - Math.sin(a) + 0.35 * Math.sin(t * TAU * e + b)), y, w * (Math.cos(t * TAU * c + b) - Math.cos(b) + 0.35 * Math.cos(t * TAU * e + a))),
      parent: i - 1, r: Math.max(0.012, base * (1 - Math.min(0.995, t)) ** s.taper), stem: true, join: Math.max(0, y), out: 0,
    });
  }
}
/** A limb of its own path, as nodes, from the stem node nearest a height. Returns the index of each node. */
function limb(nodes: Node[], from: number, path: THREE.Vector3[], r0: number, r1: number): number[] {
  const root = nodes[from]!;
  let parent = from;
  let out = root.out;
  return path.map((p, i) => {
    out += p.distanceTo(nodes[parent]!.p);
    nodes.push({ p, parent, r: lerp(r0, r1, ((i + 1) / path.length) ** 0.8), stem: false, join: root.stem ? root.p.y : root.join, out });
    parent = nodes.length - 1;
    return parent;
  });
}
const heading = (azimuth: number, pitch: number) => v3(Math.cos(azimuth) * Math.cos(pitch), Math.sin(pitch), Math.sin(azimuth) * Math.cos(pitch));

/** The stem node nearest a height. */
const nearest = (nodes: Node[], trunk: number, y: number) => {
  let k = 0;
  for (let i = 0; i < trunk; i++) if (Math.abs(nodes[i]!.p.y - y) < Math.abs(nodes[k]!.p.y - y)) k = i;
  return k;
};
/** Dead stubs left where shade killed the lowest limbs. Returns the angle the last one stood at. */
function stubs(nodes: Node[], trunk: number, crownBase: number, turn: number, r: () => number): number {
  for (let y = crownBase * 0.62; y < crownBase; y += lerp(0.35, 0.9, r())) {
    turn += 2.4;
    const d = heading(turn, lerp(-0.25, 0.15, r()));
    const root = nodes[nearest(nodes, trunk, y)]!;
    const l = lerp(0.35, 1.5, r() ** 2);
    limb(nodes, nearest(nodes, trunk, y), [root.p.clone().addScaledVector(d, l * 0.5), root.p.clone().addScaledVector(d, l).add(v3(0, -0.06 * l, 0))], 0.02, 0.007);
  }
  return turn;
}

function* growPine(s: Spec, h: Pine, r: () => number): Generator<void, Skeleton> {
  const nodes: Node[] = [];
  const sprays: Spray[] = [];
  const cones: Skeleton["cones"] = [];
  stem(nodes, s, s.height, 0.32, 0.1, r);
  const trunk = nodes.length;
  const at = (y: number) => nearest(nodes, trunk, y);
  const crownBase = s.base * s.height;
  const long = s.height - crownBase;
  const tuft = (i: number, d: THREE.Vector3, size = 1, p = nodes[i]!.p) => {
    const n = nodes[i]!;
    sprays.push({ p: p.clone(), d: d.clone().normalize(), size: s.spray * size * lerp(0.86, 1.12, r()), join: n.join, out: n.out, lit: 1 });
  };
  let turn = stubs(nodes, trunk, crownBase, r() * TAU, r);
  for (let y = crownBase; y < s.height - 0.5; y += lerp(h.every[0], h.every[1], r()) * lerp(1, 0.7, (y - crownBase) / long)) {
    const u = (y - crownBase) / long;
    const whorl = r() < h.lone ? 1 : h.ring[0] + Math.floor(r() * h.ring[1]);
    turn += r() * 2;
    for (let k = 0; k < whorl; k++) {
      const az = turn + (k * TAU) / whorl + (r() - 0.5) * 0.7;
      const wide = Math.max(0.5, s.outline(u) * s.crown * lerp(h.uneven[0], h.uneven[1], r()));
      const pitch0 = lerp(h.pitch[0], h.pitch[1], u ** 1.15) + (r() - 0.5) * 0.25;
      // No limb outgrows the leading shoot by more than a little.
      const L = Math.min(wide, Math.max(0.3, s.height * 1.06 - s.spray - y) / Math.max(0.2, Math.sin(pitch0 + 0.4 * h.lift)));
      const root = at(y);
      const steps = Math.max(3, Math.round(L / 0.45));
      const path: THREE.Vector3[] = [];
      const dirs: THREE.Vector3[] = [];
      let p = nodes[root]!.p.clone();
      let a = az;
      for (let i = 1; i <= steps; i++) {
        const t = i / steps;
        // The limb sags under its own weight, then its growing end turns to the light.
        const pitch = pitch0 - h.sag * Math.sin(Math.PI * Math.min(1, t * 1.25)) * (1 - u) + h.lift * t ** 3;
        a += (r() - 0.5) * 0.28;
        const d = heading(a, pitch);
        p = p.clone().addScaledVector(d, L / steps);
        path.push(p);
        dirs.push(d);
      }
      const r0 = Math.min(nodes[root]!.r * 0.55, 0.0085 * L + 0.004);
      const idx = limb(nodes, root, path, r0, 0.007);
      const from = L > 1.6 && !h.clothed ? 0.34 : 0.1;
      let side = r() < 0.5 ? 1 : -1;
      for (let t = from; t < 0.98; t += h.gap / L + 0.03 * r()) {
        const i = Math.min(steps - 1, Math.floor(t * steps));
        side = -side;
        const l = Math.max(0.22, (0.44 * (1 - t) + 0.13) * L * lerp(0.6, 1.15, r()));
        const d = dirs[i]!.clone().applyAxisAngle(UP, side * lerp(0.6, 1.05, r()));
        d.y += lerp(-0.05, 0.35, r());
        d.normalize();
        const m = Math.max(2, Math.round(l / h.gap));
        const sub: THREE.Vector3[] = [];
        let q = path[i]!.clone();
        const e = d.clone();
        for (let j = 1; j <= m; j++) {
          // It turns up to the light, but not past the leading shoot.
          e.y = q.y > s.height - s.spray / 2 ? Math.min(e.y, 0) : e.y + 0.16 * (h.gap / 0.3);
          e.x += (r() - 0.5) * 0.24;
          e.z += (r() - 0.5) * 0.24;
          e.normalize();
          q = q.clone().addScaledVector(e, l / m);
          sub.push(q);
        }
        const twig = limb(nodes, idx[i]!, sub, 0.0065 + 0.003 * l, 0.004);
        twig.forEach((n, j) => {
          const share = (j + 1) / m;
          if (share < 0.3 && !h.clothed) return;
          if (j === m - 1) tuft(n, e, 1.08);
          const back = j ? sub[j - 1]! : path[i]!;
          for (let q = r() * 0.5; q < 0.95; q += 0.5) tuft(n, e.clone().add(heading(r() * TAU, 0.45).multiplyScalar(lerp(0.35, 1, r()))), 0.95, back.clone().lerp(sub[j]!, q));
        });
        if (r() < h.cones) cones.push({ p: nodes[twig[0]!]!.p.clone().add(v3(0, -0.05, 0)), d: heading(r() * TAU, -0.5), join: y, out: nodes[twig[0]!]!.out });
      }
      tuft(idx.at(-1)!, dirs.at(-1)!, 1.1);
      tuft(idx.at(-2)!, dirs.at(-2)!.clone().add(heading(r() * TAU, 0.7)), 1);
    }
    // A whorl a step.
    yield;
  }
  const top = nodes[trunk - 1]!;
  for (let k = 0; k < 7; k++) sprays.push({ p: top.p.clone().add(v3(0, -0.12 * k, 0)), d: heading(k * 2.4, 1.2 - k * 0.1), size: s.spray, join: top.p.y - 0.12 * k, out: 0, lit: 1 });
  return { nodes, sprays, cones, height: s.height, reach: s.crown };
}

/** Hemlocks, spruces and firs: tier on tier of limbs, each a fan of side shoots hung with flat sprays from near the stem to its tip. */
function* growTier(s: Spec, h: Tier, r: () => number): Generator<void, Skeleton> {
  const nodes: Node[] = [];
  const sprays: Spray[] = [];
  stem(nodes, s, s.height, 0.3, 0.05, r);
  const trunk = nodes.length;
  // The leading shoot nods.
  const over = r() * TAU;
  for (let i = 0; i < trunk; i++) {
    const p = nodes[i]!.p;
    const t = clamp01((p.y - s.height * 0.94) / (s.height * 0.06));
    p.add(v3(Math.cos(over) * h.nod * t ** 2.2, -0.32 * h.nod * t ** 3, Math.sin(over) * h.nod * t ** 2.2));
  }
  const crownBase = s.base * s.height;
  const long = s.height - crownBase;
  const n = new Noise3(Math.floor(r() * 1e6));
  const hang = (i: number, p: THREE.Vector3, d: THREE.Vector3, size: number) => {
    const at = nodes[i]!;
    sprays.push({ p, d: d.clone().normalize(), size: s.spray * size * lerp(0.84, 1.14, r()), join: at.join, out: at.out, lit: 1 });
  };
  let turn = stubs(nodes, trunk, crownBase, r() * TAU, r);
  for (let y = crownBase; y < s.height - 0.35; y += lerp(h.every[0], h.every[1], r()) * lerp(1, 0.62, (y - crownBase) / long)) {
    const u = (y - crownBase) / long;
    const whorl = h.ring[0] + Math.floor(r() * h.ring[1]);
    turn += 2.4 + r();
    const root = nearest(nodes, trunk, y);
    for (let k = 0; k < whorl; k++) {
      const az = turn + (k * TAU) / whorl + (r() - 0.5) * 0.8;
      // Neighbours and lost limbs leave bays and tongues in the outline.
      const bay = 1 + 0.32 * n.noise(Math.cos(az) * 1.2, y * 0.55, Math.sin(az) * 1.2);
      const L = Math.max(0.28, s.outline(u) * s.crown * bay * lerp(h.uneven[0], h.uneven[1], r()));
      const pitch0 = lerp(h.pitch[0], h.pitch[1], u ** 1.4) + (r() - 0.5) * 0.2;
      const steps = Math.max(2, Math.round(L / 0.4));
      const path: THREE.Vector3[] = [];
      const dirs: THREE.Vector3[] = [];
      let p = nodes[root]!.p.clone();
      let a = az;
      for (let i = 1; i <= steps; i++) {
        const t = i / steps;
        const pitch = pitch0 - h.sag * Math.sin(Math.PI * Math.min(1, t * 1.25)) * (1 - 0.6 * u) + h.lift * t ** 2.5 * lerp(1, 0.4, u);
        a += (r() - 0.5) * 0.16;
        const d = heading(a, pitch);
        p = p.clone().addScaledVector(d, L / steps);
        path.push(p);
        dirs.push(d);
      }
      const idx = limb(nodes, root, path, Math.min(nodes[root]!.r * 0.5, 0.008 * L + 0.004), 0.004);
      // Shade has bared the inner third of the long lower limbs.
      const bare = lerp(0.3, 0.02, smoothstep(0, 0.5, u)) * smoothstep(0.8, 2.4, L);
      let side = r() < 0.5 ? 1 : -1;
      const every = h.side.gap / L / 2;
      for (let t = bare + every * r(); t < 0.97; t += every * lerp(0.8, 1.25, r())) {
        const i = Math.min(steps - 1, Math.floor(t * steps));
        const back = i ? path[i - 1]! : nodes[root]!.p;
        const from = back.clone().lerp(path[i]!, t * steps - i);
        side = -side;
        const l = Math.max(s.spray * 0.5, h.side.long * L * (1 - t) ** 0.8 * lerp(0.65, 1.15, r()));
        const d = dirs[i]!.clone().applyAxisAngle(UP, side * lerp(h.side.fan[0], h.side.fan[1], r()));
        d.y -= h.side.hang * lerp(0.4, 1.6, r());
        d.normalize();
        const m = Math.max(1, Math.round(l / (s.spray * 0.55)));
        const sub: THREE.Vector3[] = [];
        let q = from.clone();
        const e = d.clone();
        for (let j = 1; j <= m; j++) {
          // A side shoot turns to run with its limb, and bows a little at its end.
          e.addScaledVector(dirs[i]!, 0.16);
          e.y -= h.side.hang * 0.35;
          e.normalize();
          q = q.clone().addScaledVector(e, l / m);
          sub.push(q);
        }
        const twig = limb(nodes, idx[i]!, [from, ...sub].slice(0, m + 1), 0.0045 + 0.0018 * l, 0.003);
        for (let j = 0; j < m; j++) {
          const at = twig[Math.min(twig.length - 1, j + 1)]!;
          const start = (j ? sub[j - 1]! : from).clone();
          hang(at, start, e.clone().addScaledVector(d, 0.6), j === m - 1 ? 1.05 : 0.95);
          if (j && r() < 0.55) hang(at, start.clone().lerp(sub[j]!, 0.5), e.clone().applyAxisAngle(UP, (r() < 0.5 ? 1 : -1) * lerp(0.5, 0.9, r())), 0.8);
        }
      }
      hang(idx.at(-1)!, path.at(-1)!.clone().addScaledVector(dirs.at(-1)!, -s.spray * 0.55), dirs.at(-1)!, 1.05);
    }
    // A tier a step.
    yield;
  }
  const top = nodes[trunk - 1]!;
  const lead = top.p.clone().sub(nodes[trunk - 3]!.p).normalize();
  for (let k = 0; k < 9; k++)
    sprays.push({ p: top.p.clone().addScaledVector(lead, -0.13 * k - 0.1), d: lead.clone().add(heading(k * 2.4, 0).multiplyScalar(0.25 + 0.12 * k)).normalize(), size: s.spray * lerp(0.6, 1, k / 8), join: top.p.y - 0.13 * k, out: 0, lit: 1 });
  return { nodes, sprays, cones: [], height: s.height, reach: s.crown };
}

function* growCedar(s: Spec, h: Cord, r: () => number): Generator<void, Skeleton> {
  const nodes: Node[] = [];
  const sprays: Spray[] = [];
  stem(nodes, s, s.height * 0.985, 0.25, 0.05, r);
  const trunk = nodes.length;
  const n = new Noise3(Math.floor(r() * 1e6));
  let turn = 0;
  const lo = s.base * s.height;
  for (let y = lo + 0.12, limbs = 0; y < s.height * 0.975; y += lerp(0.05, 0.085, r())) {
    // A few limbs a step.
    if (++limbs % 8 === 0) yield;
    const u = (y - lo) / (s.height - lo);
    turn += 2.39996 + (r() - 0.5) * 0.6;
    // Bays and tongues in the outline: no redcedar is a clean cone.
    const rough = 1 + h.rough * n.noise(Math.cos(turn) * 1.3, y * 0.75, Math.sin(turn) * 1.3) + (r() - 0.5) * 0.2;
    const R = s.outline(u) * s.crown * rough;
    // Limbs climb steeply, so one that ends at this height left the stem lower down.
    const climb = lerp(h.climb[0], h.climb[1], u) * lerp(0.8, 1.2, r());
    const foot = Math.max(0.35, y - R * climb * 0.55);
    let k = 0;
    for (let i = 0; i < trunk; i++) if (Math.abs(nodes[i]!.p.y - foot) < Math.abs(nodes[k]!.p.y - foot)) k = i;
    const end = v3(Math.cos(turn) * R, y + R * 0.12, Math.sin(turn) * R).add(v3(nodes[k]!.p.x, 0, nodes[k]!.p.z));
    const steps = Math.max(2, Math.round(R / 0.35));
    const root = nodes[k]!.p;
    const path = Array.from({ length: steps }, (_, i) => {
      const t = (i + 1) / steps;
      return v3(lerp(root.x, end.x, t), lerp(root.y, end.y, t ** 1.25), lerp(root.z, end.z, t)).add(v3((r() - 0.5) * 0.06, 0, (r() - 0.5) * 0.06));
    });
    const idx = limb(nodes, k, path, Math.min(nodes[k]!.r * 0.45, 0.008 + 0.012 * R), 0.004);
    const count = Math.round(s.sprays.near / ((s.height - lo) / 0.0675));
    for (let i = 0; i < count; i++) {
      const t = 1 - 0.8 * r() ** 1.4;
      const j = Math.min(steps - 1, Math.floor(t * steps));
      const a = nodes[idx[j]!]!;
      const b = j ? path[j - 1]! : root;
      const p = a.p.clone().lerp(b, 1 - (t * steps - j));
      const d = a.p.clone().sub(b).normalize();
      // Shoots fan out round the limb and all turn up.
      p.add(heading(r() * TAU, (r() - 0.5) * 2).multiplyScalar(0.27 * r()));
      d.add(heading(r() * TAU, lerp(-0.9, 1.2, r())).multiplyScalar(1.25));
      d.y += 0.3;
      sprays.push({ p, d: d.normalize(), size: s.spray * lerp(0.6, 1.1, r()), join: a.join, out: a.out, lit: 1 });
    }
  }
  const tip = nodes[trunk - 1]!;
  for (let k = 0; k < 150; k++) {
    const down = 1.1 * r() ** 0.8;
    const y = tip.p.y - down;
    sprays.push({ p: v3(tip.p.x, y, tip.p.z).add(heading(r() * TAU, 0).multiplyScalar(0.2 * down * r())), d: heading(r() * TAU, lerp(0.7, 1.45, r())), size: s.spray * lerp(0.6, 0.95, r()), join: y, out: 0, lit: 1 });
  }
  return { nodes, sprays, cones: [], height: s.height, reach: s.crown };
}

/** Broadleaves: twigs grow toward open space inside the crown's outline (space colonisation, Runions and others 2007). */
function* growBroad(s: Spec, h: Broad, r: () => number): Generator<void, Skeleton> {
  const nodes: Node[] = [];
  const live = h.great ?? false;
  const { step, climb } = h;
  stem(nodes, s, s.leader * s.height, step, h.sweep, r);
  const trunk = nodes.length;
  const lo = s.base * s.height;
  const long = s.height - lo;
  const lump = new Noise3(Math.floor(r() * 1e6));
  // A crown is a heap of smaller domes, one to a limb, and its foot is higher on some sides than others.
  const radius = (az: number, u: number) => {
    const [c, e] = [Math.cos(az), Math.sin(az)];
    const foot = live ? 0 : 0.13 * (1 + lump.noise(c * 1.2 + 9, 4.4, e * 1.2)) * smoothstep(0.5, 0, u);
    return s.outline(clamp01(u - foot)) * s.crown * (1 + 0.42 * lump.noise(c * 1.5 + 5, u * 3.4, e * 1.5) + 0.28 * lump.noise(c * 3.2, u * 6.5 + 3, e * 3.2)) * smoothstep(foot - 0.02, foot + 0.06, u + 0.02);
  };
  if (live) {
    // Five or six great limbs leave a short bole together, run out almost level, dip, and lift again at their ends.
    const limbs = 6;
    const a0 = r() * TAU;
    for (let k = 0; k < limbs; k++) {
      const low = k < 4;
      const az0 = a0 + (k * TAU) / (low ? 4 : 2) + (low ? 0 : 0.8) + (r() - 0.5) * 0.5;
      const L = s.crown * (low ? lerp(0.68, 0.86, r()) : 0.52);
      const m = Math.round(L / step);
      const path: THREE.Vector3[] = [];
      let p = nodes[trunk - 1 - Math.floor(r() * 2)]!.p.clone();
      let az = az0;
      const bend = (r() - 0.5) * 0.06;
      for (let i = 1; i <= m; i++) {
        const t = i / m;
        const pitch = low ? lerp(0.78, 0.1, smoothstep(0, 0.5, t)) - 0.2 * Math.sin(Math.PI * t) + 0.5 * smoothstep(0.66, 1, t) : lerp(1.15, 0.45, t);
        az += bend + 0.09 * Math.sin(t * 11 + k * 2) + (r() - 0.5) * 0.16;
        p = p.clone().addScaledVector(heading(az, pitch + (r() - 0.5) * 0.22), step);
        path.push(p);
      }
      limb(nodes, trunk - 1, path, 1, 1);
    }
  }
  // Points of open space: mostly near the crown's surface, where the light is.
  const want = h.marks;
  const marks: THREE.Vector3[] = [];
  for (let guard = 0; marks.length < want && guard < want * 30; guard++) {
    const u = r();
    const az = r() * TAU;
    const R = radius(az, u);
    if (r() > (R / (s.crown * 1.24)) ** 1.6) continue;
    const q = (live ? 0.35 + 0.65 * r() ** 0.5 : r() ** 0.42) * R;
    // Openings low in the crown, where the great limbs show.
    if (live && u < 0.3 && lump.noise(Math.cos(az) * 1.7, 2.3, Math.sin(az) * 1.7) > -0.08) continue;
    // A flat crown's leaves are a shell over the limbs, not a filling between them.
    if (live && q < R * lerp(0.82, 0.2, smoothstep(0.05, 0.6, u))) continue;
    marks.push(v3(Math.cos(az) * q, lo + u * long, Math.sin(az) * q));
  }
  const near = new Int32Array(want).fill(-1);
  const gap = new Float32Array(want).fill(Infinity);
  const stale = new Uint8Array(want);
  const alive = new Uint8Array(want).fill(1);
  // Some 200,000 distances a step.
  let measured = 0;
  const look = function* (from: number): Generator<void, void> {
    for (let k = 0; k < marks.length; k++) {
      if (!alive[k]) continue;
      if ((measured += nodes.length - from) > 200_000) {
        measured = 0;
        yield;
      }
      const m = marks[k]!;
      for (let i = from; i < nodes.length; i++) {
        const n = nodes[i]!;
        // Limbs leave the stem inside the crown, never the bare bole.
        if (n.stem && (live || n.p.y < lo * 0.92)) continue;
        const d = n.p.distanceToSquared(m);
        if (d < gap[k]!) {
          gap[k] = d;
          near[k] = i;
          stale[k] = 0;
        }
      }
    }
  };
  yield* look(0);
  yield;
  const kill = (step * 1.25) ** 2;
  const pull = new THREE.Vector3();
  for (let pass = 0; pass < 90; pass++) {
    const pulls = new Map<number, THREE.Vector3>();
    for (let k = 0; k < marks.length; k++) {
      if (!alive[k]) continue;
      if (gap[k]! < kill || stale[k]! > 3) {
        alive[k] = 0;
        continue;
      }
      stale[k] = stale[k]! + 1;
      const i = near[k]!;
      pull.subVectors(marks[k]!, nodes[i]!.p).normalize();
      const sum = pulls.get(i);
      if (sum) sum.add(pull);
      else pulls.set(i, pull.clone());
    }
    if (!pulls.size) break;
    const before = nodes.length;
    for (const [i, d] of pulls) {
      const n = nodes[i]!;
      d.normalize();
      // Wood keeps its heading: a twig bends toward the light, it does not turn on the spot.
      if (!n.stem && n.parent >= 0) d.addScaledVector(pull.subVectors(n.p, nodes[n.parent]!.p).normalize(), 0.55);
      d.y += climb;
      d.x += (r() - 0.5) * 0.5;
      d.y += (r() - 0.5) * 0.4;
      d.z += (r() - 0.5) * 0.5;
      nodes.push({ p: n.p.clone().addScaledVector(d.normalize(), step), parent: i, r: 0, stem: false, join: n.stem ? n.p.y : n.join, out: n.out + step });
    }
    yield* look(before);
    yield;
  }
  // Pipe model: a limb's girth follows from the shoots it feeds.
  const kids: number[][] = nodes.map(() => []);
  nodes.forEach((n, i) => n.parent >= 0 && kids[n.parent]!.push(i));
  const load = new Float64Array(nodes.length);
  for (let i = nodes.length - 1; i >= 0; i--) {
    load[i] = kids[i]!.length ? kids[i]!.reduce((a, k) => a + load[k]!, 0) : 1;
  }
  yield;
  // Near the bole a limb keeps close to its share of the section; toward the tips, each of which stands for a shoot of
  // several twigs, it thins faster, down to the 14 mm such a shoot is at its foot.
  const breast = nodes.findIndex((n) => n.p.y >= 1.37);
  const all = Math.log(load[breast]!);
  nodes.forEach((n, i) => {
    const pipe = 0.007 * (s.dbh / 2 / 0.007) ** ((Math.log(load[i]!) / all) ** 0.84);
    if (!n.stem) n.r = kids[i]!.length ? pipe : 0.004;
    // The bole thins a little between limbs as well as at them.
    else n.r = Math.max(0.02, pipe * (1 + 0.1 * (1 - Math.min(1, Math.max(0, n.p.y) / Math.max(lo, 1.5)))));
  });
  yield;
  // Ease the kinks out of single runs.
  for (let pass = 0; pass < 2; pass++)
    for (let i = trunk; i < nodes.length; i++) {
      const k = kids[i]!;
      if (k.length !== 1) continue;
      nodes[i]!.p.multiplyScalar(0.5).addScaledVector(nodes[nodes[i]!.parent]!.p, 0.25).addScaledVector(nodes[k[0]!]!.p, 0.25);
    }
  yield;
  // Leafy shoots on every thin twig, thickest at the ends.
  const sprays: Spray[] = [];
  const thin = nodes.flatMap((n, i) => (n.stem || load[i]! > 5 || n.p.y < lo * 0.8 ? [] : [i]));
  const weight = thin.map((i) => (kids[i]!.length ? 0.55 : 1.5));
  const per = s.sprays.near / weight.reduce((a, b) => a + b, 0);
  for (let j = 0; j < thin.length; j++) {
    if (j % 400 === 399) yield;
    const i = thin[j]!;
    const n = nodes[i]!;
    const back = nodes[n.parent]!.p;
    const d = n.p.clone().sub(back).normalize();
    const count = Math.floor(per * weight[j]! + r());
    for (let k = 0; k < count; k++) {
      const p = back.clone().lerp(n.p, 0.25 + 0.85 * r()).add(heading(r() * TAU, (r() - 0.5) * 2.4).multiplyScalar(0.3 * r()));
      const e = d.clone().multiplyScalar(0.7).add(heading(r() * TAU, lerp(-0.7, 0.9, r())));
      if (h.droop) e.y -= 1.6 * h.droop;
      sprays.push({ p, d: e.normalize(), size: s.spray * lerp(0.7, 1.12, r()), join: n.join, out: n.out, lit: 1 });
    }
  }
  yield;
  // Spanish moss (Tillandsia usneoides) hangs in beards under a live oak's limbs all along the coastal plain.
  if (s.moss)
    nodes.forEach((n) => {
      if (n.stem || n.r > 0.2 || n.out < 2.5 || r() > 0.085) return;
      const size = lerp(0.5, 1.5, r() ** 1.5);
      if (n.p.y - size > 1.4) sprays.push({ p: n.p.clone().add(v3((r() - 0.5) * 0.1, -n.r * 0.5, (r() - 0.5) * 0.1)), d: v3((r() - 0.5) * 0.08, -1, (r() - 0.5) * 0.08).normalize(), size, join: n.join, out: n.out, lit: 1, moss: true });
    });
  return { nodes, sprays, cones: [], height: s.height, reach: s.crown };
}

/** How much sky each spray can see, from the leaves between it and six directions of light. */
function* light(sk: Skeleton): Generator<void, void> {
  const cell = 0.9;
  const grid = new Map<number, number>();
  const key = (x: number, y: number, z: number) => (Math.floor(x / cell) + 512) * 1048576 + (Math.floor(y / cell) + 512) * 1024 + Math.floor(z / cell) + 512;
  for (const s of sk.sprays) if (!s.moss) grid.set(key(s.p.x, s.p.y, s.p.z), (grid.get(key(s.p.x, s.p.y, s.p.z)) ?? 0) + s.size * s.size);
  let total = 0;
  for (const v of grid.values()) total += v;
  const thick = 0.62 / (total / grid.size);
  const rays = [v3(0, 1, 0), v3(0.7, 0.7, 0), v3(-0.7, 0.7, 0), v3(0, 0.7, 0.7), v3(0, 0.7, -0.7)];
  const q = new THREE.Vector3();
  yield;
  for (const [i, s] of sk.sprays.entries()) {
    if (i % 500 === 499) yield;
    let sum = 0;
    const out = v3(s.p.x, 0.25 * sk.reach, s.p.z).normalize();
    for (const ray of [...rays, out]) {
      let depth = 0;
      for (let k = 1; k <= 5; k++) {
        q.copy(s.p).addScaledVector(ray, k * cell);
        depth += grid.get(key(q.x, q.y, q.z)) ?? 0;
      }
      sum += Math.exp(-depth * thick);
    }
    s.lit = sum / 6;
  }
  yield;
  const all = sk.sprays.map((s) => s.lit).sort((a, b) => a - b);
  const [lo, hi] = [all[Math.floor(all.length * 0.04)]!, all[Math.floor(all.length * 0.96)]!];
  for (const s of sk.sprays) s.lit = clamp01((s.lit - lo) / (hi - lo || 1));
}

const skeletons = new Map<string, Skeleton>();
function* skeleton(species: Species, seed: number): Generator<void, Skeleton> {
  const id = `${species}:${seed}`;
  let sk = skeletons.get(id);
  if (!sk) {
    const s = SPECIES[species];
    const r = rng(seed * 2654435 + species.charCodeAt(1) * 97);
    const h = s.habit;
    const grown = h.kind === "pine" ? yield* growPine(s, h, r) : h.kind === "tier" ? yield* growTier(s, h, r) : h.kind === "cord" ? yield* growCedar(s, h, r) : yield* growBroad(s, h, r);
    yield;
    yield* light(grown);
    // Another job may have grown the same one meanwhile.
    sk = skeletons.get(id) ?? grown;
    skeletons.set(id, sk);
  }
  return sk;
}

/* ---------- Skeleton to surface ---------- */

const RINGS: Record<Lod, { thin: number; skip: number; sides(r: number): number }> = {
  near: { thin: 0, skip: 1, sides: (r) => (r > 0.3 ? 28 : r > 0.12 ? 14 : r > 0.05 ? 7 : r > 0.024 ? 5 : 3) },
  mid: { thin: 0.032, skip: 3, sides: (r) => (r > 0.12 ? 8 : r > 0.05 ? 5 : 3) },
  far: { thin: 0.07, skip: 6, sides: (r) => (r > 0.12 ? 5 : 3) },
};

function* woodGeometry(species: Species, sk: Skeleton, lod: Lod, seed: number): Generator<void, THREE.BufferGeometry> {
  const s = SPECIES[species];
  const { skip, sides } = RINGS[lod];
  // On broadleaves the last few centimetres of twig are drawn on the leaf cards.
  // Far off, a stout tree shows no more limbs than a slight one.
  const thin = Math.max(RINGS[lod].thin, s.conifer ? 0 : 0.0045, lod === "far" ? s.dbh * 0.09 : 0);
  const tile = s.bark().tile;
  const { nodes } = sk;
  const kids: number[][] = nodes.map(() => []);
  nodes.forEach((n, i) => n.parent >= 0 && kids[n.parent]!.push(i));
  const pos: number[] = [];
  const nrm: number[] = [];
  const uv: number[] = [];
  const col: number[] = [];
  const wind: number[] = [];
  const index: number[] = [];
  const noise = new Noise3(seed + 17);
  const flex = (n: Node) => s.whip * (n.out / sk.reach) ** 2 * 0.5;
  const starts: [from: number, first: number][] = [[-1, 0]];
  // Some 4,000 points of bark a step.
  let made = 0;
  while (starts.length) {
    if (pos.length - made > 12_000) {
      made = pos.length;
      yield;
    }
    const [from, first] = starts.pop()!;
    const chain: number[] = from >= 0 ? [from] : [];
    for (let i = first; ; ) {
      chain.push(i);
      const next = kids[i]!;
      if (!next.length) break;
      // The stem goes on as the stem; elsewhere the stoutest shoot is the limb and the others leave it.
      let lead = next[0]!;
      for (const k of next) if (nodes[k]!.stem && !nodes[lead]!.stem ? true : nodes[k]!.stem === nodes[lead]!.stem && nodes[k]!.r > nodes[lead]!.r) lead = k;
      for (const k of next) if (k !== lead && nodes[k]!.r >= thin) starts.push([i, k]);
      if (nodes[lead]!.r < thin) break;
      i = lead;
    }
    if (chain.length < 2) continue;
    const isStem = nodes[chain[1]!]!.stem;
    let list = chain.map((i) => nodes[i]!);
    if (skip > 1 || (!isStem && list[1]!.r < 0.03)) {
      const every = Math.max(skip, list[1]!.r < 0.014 ? 4 : 2);
      list = list.filter((_, i) => i === 0 || i === list.length - 1 || i % every === 0 || (isStem && lod !== "far" && list[i]!.p.y < 1.2));
    }
    // A limb starts inside the wood it leaves, with a collar.
    const own = nodes[chain[1]!]!.r;
    const n = sides(isStem ? s.dbh / 2 : own);
    const start = pos.length / 3;
    const T = new THREE.Vector3();
    const N = new THREE.Vector3();
    const B = new THREE.Vector3();
    let v = 0;
    const round = Math.max(1, Math.round((TAU * own * (isStem ? 1.25 : 1)) / tile[0]));
    list.forEach((nd, i) => {
      const a = list[Math.max(0, i - 1)]!.p;
      const b = list[Math.min(list.length - 1, i + 1)]!.p;
      T.subVectors(b, a).normalize();
      if (i === 0) N.crossVectors(T, Math.abs(T.y) > 0.9 ? v3(1, 0, 0) : UP).normalize();
      else N.addScaledVector(T, -N.dot(T)).normalize();
      B.crossVectors(T, N);
      if (i) v += (nd.p.distanceTo(list[i - 1]!.p) * Math.max(1, (round * tile[0]) / (TAU * own))) / tile[1];
      let radius = !isStem && from >= 0 && i === 0 ? Math.min(own * 1.45, nd.r * 0.96) : nd.r;
      if (i === list.length - 1 && !isStem) radius = Math.min(radius, 0.005);
      const y = nd.p.y;
      for (let k = 0; k <= n; k++) {
        const t = (k / n) * TAU;
        let q = radius;
        if (isStem && y < 2.2) {
          // Root flare: buttresses that die out by head height.
          const fall = Math.exp(-Math.max(0, y + 0.15) / (0.32 + s.dbh * 0.35));
          const c = Math.cos(t);
          const e = Math.sin(t);
          q *= 1 + fall * (0.34 + 0.5 * Math.max(0, noise.noise(c * 1.9 + 3, 1.7, e * 1.9)) * 1.6 + 0.12 * Math.sin(t * 5 + seed));
        }
        // Boles are not lathe-turned: a slow swell round and along them.
        if (lod === "near" && radius > 0.05) q *= 1 + 0.06 * noise.noise(Math.cos(t) * 1.1, y * 0.6 + nd.out, Math.sin(t) * 1.1);
        const cx = N.x * Math.cos(t) + B.x * Math.sin(t);
        const cy = N.y * Math.cos(t) + B.y * Math.sin(t);
        const cz = N.z * Math.cos(t) + B.z * Math.sin(t);
        pos.push(nd.p.x + cx * q, nd.p.y + cy * q, nd.p.z + cz * q);
        nrm.push(cx, cy, cz);
        uv.push((k / n) * round, v);
        const tint = barkTint(nd, isStem, s);
        col.push(...tint);
        wind.push((nd.stem ? Math.max(0, y) : nd.join) / s.height, nd.stem ? 0 : flex(nd));
      }
    });
    for (let i = 0; i < list.length - 1; i++)
      for (let k = 0; k < n; k++) {
        const a = start + i * (n + 1) + k;
        const b = a + n + 1;
        index.push(a, a + 1, b + 1, a, b + 1, b);
      }
  }
  if (sk.cones.length && lod === "near") {
    // Cones: a stack of scale rings that narrows to a point, 10 cm long.
    for (const c of sk.cones) {
      const T = c.d.clone().normalize();
      const N = v3().crossVectors(T, UP).normalize();
      const B = v3().crossVectors(T, N);
      const start = pos.length / 3;
      const prof: [number, number][] = [[0.012, 0], [0.03, 0.012], [0.024, 0.02], [0.036, 0.036], [0.028, 0.044], [0.032, 0.06], [0.022, 0.068], [0.022, 0.082], [0.002, 0.1]];
      for (const [q, h] of prof)
        for (let k = 0; k <= 7; k++) {
          const t = (k / 7) * TAU;
          const d = N.clone().multiplyScalar(Math.cos(t)).addScaledVector(B, Math.sin(t));
          pos.push(c.p.x + T.x * h + d.x * q, c.p.y + T.y * h + d.y * q, c.p.z + T.z * h + d.z * q);
          nrm.push(d.x, d.y, d.z);
          uv.push(k / 7, h * 3);
          col.push(0.62, 0.5, 0.42, 0);
          wind.push(c.join / s.height, s.whip * (c.out / sk.reach) ** 2 * 0.5);
        }
      for (let i = 0; i < prof.length - 1; i++)
        for (let k = 0; k < 7; k++) {
          const a = start + i * 8 + k;
          index.push(a, a + 1, a + 9, a, a + 9, a + 8);
        }
    }
  }
  yield;
  return pack({ position: [pos, 3], normal: [nrm, 3], uv: [uv, 2], color: [col, 4], wind: [wind, 2] }, index);
}
/** Bark changes up a tree: loblolly turns orange and flaky aloft, twigs are smooth and carry their own colour. */
function barkTint(n: Node, isStem: boolean, s: Spec): [number, number, number, number] {
  const twig = smoothstep(0.03, 0.008, n.r);
  const foot = isStem ? smoothstep(0.9, 0, n.p.y) * 0.32 : 0;
  const up = clamp01(n.p.y / s.height);
  const [x, y, z] = s.aloft ?? [1, 1, 1];
  const c = blend([lerp(1, x, up), lerp(1, y, up), lerp(1, z, up)], s.shoot, twig);
  return [c[0] * (1 - foot), c[1] * (1 - foot), c[2] * (1 - foot * 1.15), smoothstep(0.012, 0.11, n.r)];
}

function pack(parts: Record<string, [number[], number]>, index: number[]) {
  const g = new THREE.BufferGeometry();
  for (const [name, [data, size]] of Object.entries(parts)) g.setAttribute(name, new THREE.Float32BufferAttribute(data, size));
  g.setIndex(index);
  g.computeBoundingSphere();
  return g;
}

/** Joins neighbouring sprays until about `want` are left, each as large as the space it now fills. A try at the size of
 *  the cells they are joined in is a step. */
function* gathering(sprays: Spray[], want: number): Generator<void, Spray[]> {
  if (sprays.length <= want * 1.1) return sprays;
  const key = (p: THREE.Vector3, cell: number) => (Math.floor(p.x / cell) + 512) * 1048576 + (Math.floor(p.y / cell) + 512) * 1024 + Math.floor(p.z / cell) + 512;
  const bin = (cell: number) => {
    const m = new Map<number, Spray[]>();
    for (const s of sprays) {
      const k = key(s.p, cell);
      const l = m.get(k);
      if (l) l.push(s);
      else m.set(k, [s]);
    }
    return m;
  };
  let [lo, hi] = [0.1, 6];
  for (let i = 0; i < 9; i++) {
    const c = (lo + hi) / 2;
    if (new Set(sprays.map((q) => key(q.p, c))).size > want) lo = c;
    else hi = c;
    yield;
  }
  const cell = hi;
  const bins = bin(cell);
  const typical = sprays.length / bins.size;
  yield;
  return [...bins.values()].map((l) => {
    const [p, d] = [v3(), v3()];
    let [size, join, out, lit] = [0, 0, 0, 0];
    for (const s of l) {
      p.add(s.p);
      d.add(s.d);
      size += s.size;
      join += s.join;
      out += s.out;
      lit += s.lit;
    }
    const n = l.length;
    const full = Math.min(1.25, Math.sqrt(n / typical));
    return { p: p.multiplyScalar(1 / n), d: d.normalize(), size: Math.max((size / n) * 1.3, cell * lerp(0.8, 1.42, clamp01(full))), join: join / n, out: out / n, lit: lit / n };
  });
}

function* leafGeometry(species: Species, sk: Skeleton, lod: Lod, seed: number): Generator<void, THREE.BufferGeometry> {
  const s = SPECIES[species];
  const { habit } = s;
  const r = rng(seed + 99);
  const moss = sk.sprays.filter((q) => q.moss);
  const leafy = yield* gathering(sk.sprays.filter((q) => !q.moss), s.sprays[lod]);
  const hung = lod === "far" ? [] : yield* gathering(moss, lod === "near" ? moss.length : s.sprays.mid / 12);
  const list = [...leafy, ...hung.map((q) => ({ ...q, d: v3(0, -1, 0) }))];
  yield;
  const pos: number[] = [];
  const nrm: number[] = [];
  const uv: number[] = [];
  const col: number[] = [];
  const wind: number[] = [];
  const index: number[] = [];
  const mid = v3(0, lerp(s.base * s.height, s.height, 0.42), 0);
  const [X, Y, Z, O, C] = [v3(), v3(), v3(), v3(), v3()];
  const quad = (sp: Spray, x: THREE.Vector3, y: THREE.Vector3, tile: number, w: number, h: number, back: number) => {
    const start = pos.length / 3;
    const flip = r() < 0.5 ? -1 : 1;
    // Leaves deep in the crown get little sky; those on top are young and bright.
    const shade = (sp.moss ? 0.9 : lerp(0.4, 1.08, sp.lit ** 0.8)) * lerp(0.86, 1.12, r());
    const warm = (r() - 0.45) * 0.16;
    for (const [a, b] of [[-0.5, 0], [0.5, 0], [0.5, 1], [-0.5, 1]] as const) {
      C.copy(sp.p).addScaledVector(x, a * w).addScaledVector(y, b * h - back * h);
      pos.push(C.x, C.y, C.z);
      // Shading normal: the way this part of the crown faces, bent by the spray's own bulge.
      Z.subVectors(C, sp.p).multiplyScalar(1.1 / sp.size).addScaledVector(O, 1.15);
      Z.y += 0.28;
      Z.normalize();
      nrm.push(Z.x, Z.y, Z.z);
      uv.push(((tile % 2) + 0.5 + a * flip * 0.99) / 2, (Math.floor(tile / 2) + 0.005 + b * 0.99) / 2);
      // Under a blue sky a leaf's own warm green needs its full red.
      col.push(shade * ((s.conifer ? 1.02 : 1.14) + warm), shade * ((s.conifer ? 1.12 : 0.98) + warm * 0.25), shade * (sp.moss ? 1 : 0.76 - warm));
      wind.push(sp.join / s.height, s.whip * (sp.out / sk.reach) ** 2 * 0.5);
    }
    index.push(start, start + 1, start + 2, start, start + 2, start + 3);
  };
  for (const [i, sp] of list.entries()) {
    if (i % 300 === 299) yield;
    O.subVectors(sp.p, mid);
    O.y *= s.crown / ((s.height * (1 - s.base)) / 2);
    O.normalize();
    Y.copy(sp.d);
    if (habit.kind === "pine") {
      // A tuft is round: two crossed views along the shoot and one straight down its tip.
      X.crossVectors(Y, heading(r() * TAU, 0.2)).normalize();
      const back = lod === "near" ? 0.12 : 0.5;
      quad(sp, X, Y, Math.floor(r() * 3), sp.size, sp.size, back);
      if (lod !== "far") {
        Z.crossVectors(X, Y).normalize();
        quad(sp, Z.clone(), Y, Math.floor(r() * 3), sp.size, sp.size, back);
      }
      if (lod === "near" && r() < 0.6) {
        const tip = { ...sp, p: sp.p.clone().addScaledVector(Y, sp.size * 0.36) };
        quad(tip, X.clone(), v3().crossVectors(X, Y).normalize(), 3, sp.size * 0.92, sp.size * 0.92, 0.5);
      }
      continue;
    }
    if (habit.kind === "tier") {
      // A spray lies flat along its shoot, turned a little one way or the other. From the side it is seen by the ones that hang.
      X.crossVectors(Y, UP).normalize();
      const roll = habit.roll * (r() - 0.5) * 2;
      X.applyAxisAngle(Y, roll);
      const back = lod === "near" ? 0.04 : 0.5;
      quad(sp, X.clone(), Y, Math.floor(r() * 4), sp.size, sp.size, back);
      if (lod !== "near" || r() < 0.3) quad(sp, X.clone().applyAxisAngle(Y, (roll > 0 ? -1 : 1) * lerp(0.9, 1.4, r())), Y, Math.floor(r() * 4), sp.size * 0.9, sp.size * 0.9, back);
      continue;
    }
    if (sp.moss) {
      X.copy(heading(r() * TAU, 0));
      const half = lod === "far" ? 0.7 : 0.5;
      quad(sp, X.clone(), Y.clone(), 3, sp.size * half, sp.size, 0);
      if (lod === "near") quad(sp, v3(-X.z, 0, X.x), Y.clone(), 3, sp.size * half, sp.size, 0);
      continue;
    }
    // Cards face outward and upward more often than not, but far from always, so no side of the crown is thin.
    X.set(r() - 0.5, r() - 0.5, r() - 0.5).multiplyScalar(2).addScaledVector(O, 0.75);
    X.y += 0.35;
    X.cross(Y).normalize();
    quad(sp, X.clone(), Y.clone(), Math.floor(r() * (s.moss ? 3 : 4)), sp.size, sp.size, lod === "near" ? 0.05 : 0.5);
  }
  yield;
  return pack({ position: [pos, 3], normal: [nrm, 3], uv: [uv, 2], color: [col, 3], wind: [wind, 2] }, index);
}

/* ---------- Trees and forests ---------- */

interface Leaves {
  lit: THREE.MeshStandardMaterial;
  depth: THREE.MeshDepthMaterial;
}
interface Look {
  wood: THREE.MeshStandardMaterial;
  /** Cards of one spray each, for near trees, and of whole clumps, for the rest. */
  leaf: { spray?: Leaves; clump: Leaves };
  woodDepth: THREE.MeshDepthMaterial;
  bark: THREE.Color;
}
/** Each species' bark and leaves, painted once for every forest, and again if one needs them finer. */
const paints = new Map<Species, Painted>();
const picture = (mips: Mip[]): THREE.DataTexture => {
  const { data, width, height } = mips[0]!;
  const t = new THREE.DataTexture(data as Uint8Array<ArrayBuffer>, width, height, THREE.RGBAFormat);
  t.mipmaps = mips as unknown as THREE.DataTexture["mipmaps"];
  t.magFilter = THREE.LinearFilter;
  t.minFilter = THREE.LinearMipmapLinearFilter;
  t.colorSpace = THREE.SRGBColorSpace;
  t.anisotropy = 4;
  t.needsUpdate = true;
  return t;
};
const repeating = (data: Uint8Array, size: number, colour: boolean): THREE.DataTexture => {
  const t = new THREE.DataTexture(data as Uint8Array<ArrayBuffer>, size, size, THREE.RGBAFormat);
  t.wrapS = t.wrapT = THREE.RepeatWrapping;
  t.magFilter = THREE.LinearFilter;
  t.minFilter = THREE.LinearMipmapLinearFilter;
  t.generateMipmaps = true;
  t.anisotropy = 8;
  if (colour) t.colorSpace = THREE.SRGBColorSpace;
  t.needsUpdate = true;
  return t;
};
const looks = new Map<Species, Look>();
function look(species: Species, fine: boolean): Look {
  let l = looks.get(species);
  if (!l || (fine && !l.leaf.spray)) {
    let p = paints.get(species);
    if (!p || (fine && !p.spray)) paints.set(species, (p = atOnce(painting(species, fine))));
    const s = SPECIES[species];
    const mode = swayMode(treePhysics(species)).shape;
    const sway: Sway = { uTall: { value: s.height }, uMode: { value: new THREE.Vector3(...mode) } };
    const bark = new THREE.Color().setRGB(...p.bark.mean, THREE.SRGBColorSpace);
    const through = new THREE.Color(s.through);
    const depth = (map?: THREE.Texture) => bends(new THREE.MeshDepthMaterial({ depthPacking: THREE.RGBADepthPacking, ...(map ? { map, alphaTest: 0.5 } : {}) }), sway, undefined, undefined, map && s.conifer ? 1 : 0);
    const leaves = (map: THREE.DataTexture) => ({
      lit: bends(
        new THREE.MeshStandardMaterial({ name: `${species}:leaf`, map, alphaTest: 0.5, side: THREE.DoubleSide, roughness: s.conifer ? 0.75 : 0.62, vertexColors: true, envMapIntensity: 0.9 }),
        sway,
        through,
        undefined,
        s.conifer ? 1 : 0,
      ),
      depth: depth(map),
    });
    l = {
      wood: bends(new THREE.MeshStandardMaterial({ map: repeating(p.bark.colour, p.bark.size, true), normalMap: repeating(p.bark.normal, p.bark.size, false), roughness: 0.94, vertexColors: true }), sway, undefined, bark),
      leaf: { clump: leaves(picture(p.clump)), ...(p.spray ? { spray: leaves(picture(p.spray)) } : {}) },
      woodDepth: depth(),
      bark,
    };
    l.wood.name = `${species}:wood`;
    looks.set(species, l);
  }
  return l;
}

const shapes = new Map<string, { wood: THREE.BufferGeometry; leaf: THREE.BufferGeometry }>();
/** What distant.ts photographs: a grown tree's wood and leaves, the picture on its leaves and the average color of its bark. */
export function model(species: Species, o: ForestOptions) {
  const l = look(species, !o.small);
  return { ...shape(species, seedOf(o, 0), o.lod ?? "far"), clump: l.leaf.clump.lit.map!, map: l.wood.map!, bark: l.bark };
}
function shape(species: Species, seed: number, lod: Lod) {
  return atOnce(shaping(species, seed, lod));
}
/** Grows a tree, its branches, its wood and its leaves, for a job that runs between frames: a whorl, a few hundred
 *  sprays or a few thousand points of bark a step. Grown in a step for each, a tree held a phone's page for up to 190 ms. */
export function* shaping(species: Species, seed: number, lod: Lod): Generator<void, { wood: THREE.BufferGeometry; leaf: THREE.BufferGeometry }> {
  const id = `${species}:${seed}:${lod}`;
  const had = shapes.get(id);
  if (had) return had;
  const sk = yield* skeleton(species, seed);
  yield;
  const wood = yield* woodGeometry(species, sk, lod, seed);
  yield;
  const leaf = yield* leafGeometry(species, sk, lod, seed);
  // Another job may have grown the same tree meanwhile.
  const g = shapes.get(id) ?? { wood, leaf };
  shapes.set(id, g);
  return g;
}

export interface Placement {
  species: Species;
  x: number;
  y?: number;
  z: number;
  /** Metres; the species' own height when left out, and a crown's radius to go with it. */
  height?: number;
  crown?: number;
  yaw?: number;
  /** How light and how warm it is against its kind's own color, channel by channel. Chosen for it when left out. */
  color?: [number, number, number];
}
/** How wide a tree is against its species' own, for its height and its crown's radius. */
export const girth = (species: Species, height: number, crown: number) => {
  const s = SPECIES[species];
  const k = height / s.height;
  return Math.min(1.35 * k, Math.max(0.65 * k, crown / s.crown));
};
export interface Forest {
  group: THREE.Group;
  readonly count: number;
  /** The physical inputs of one tree, for whatever works out its sway, and where it stands. */
  physics(i: number): TreePhysics;
  place(i: number): [x: number, z: number];
  /** Deflection of tree `i`'s tip, metres along x and z. Call `flush` once after setting a frame's worth. */
  sway(i: number, x: number, z: number): void;
  flush(): void;
  /** Moves the trees on in the wind they were given. */
  step(dt: number): void;
  /** Gives each tree the detail its distance from `eye` calls for. */
  look(eye: THREE.Vector3): void;
  dispose(): void;
}
export interface ForestOptions {
  seed?: number;
  /** Different trees grown per species. More variety costs two draw calls each, per level of detail in use. */
  variants?: number;
  /** Level of detail to start with, before `look` is called. */
  lod?: Lod;
  /** Distances, metres, at which near gives way to mid, and mid to far. */
  reach?: [near: number, mid: number];
  /** Smooth leaf edges with multisampling. Leave off on a see-through canvas. */
  smooth?: boolean;
  /** The wind they stand in, worked out in the background. Without one they keep still until `sway` is called. */
  wind?: Wind;
  /** Paints at half size, for trees that are never seen from nearer than some 40 m. They keep to `lod`. */
  small?: boolean;
}
const LODS: Lod[] = ["near", "mid", "far"];
/** The seed one of a forest's different trees grows from. */
const seedOf = (o: ForestOptions, variant: number) => variant + 1 + (o.seed ?? 1) * 10;

let before: Promise<unknown> = Promise.resolve();
const underway = new Map<string, Promise<void>>();
/** Paints a species away from the page if there is somewhere to, and here a few milliseconds at a time if not. */
function ready(species: Species, fine: boolean): Promise<void> {
  const p = paints.get(species);
  if (p && (!fine || p.spray)) return Promise.resolve();
  const id = `${species}:${fine}`;
  let job = underway.get(id);
  if (!job) {
    job = (painters.paint?.(species, fine) ?? Promise.reject())
      .catch(() => slowly(painting(species, fine)))
      .then((made) => {
        if (!paints.get(species)?.spray) paints.set(species, made);
      })
      .finally(() => underway.delete(id));
    underway.set(id, job);
  }
  return job;
}
/**
 * Paints and grows the trees a forest needs without holding the page up, so that `makeForest` with the same options
 * finds them ready. Forests that ask together share what they have in common.
 */
export function prepareTrees(species: Iterable<Species>, o: ForestOptions = {}): Promise<void> {
  const kinds = [...new Set(species)];
  const painted = Promise.all(kinds.map((s) => ready(s, !o.small)));
  const grow = function* () {
    for (const s of kinds)
      for (let v = 0; v < (o.variants ?? 2); v++) {
        yield* shaping(s, seedOf(o, v), o.lod ?? "far");
        yield;
      }
  };
  const mine = before.then(() => slowly(grow())).then(() => painted).then(() => {});
  before = mine.catch(() => {});
  return mine;
}

/** Many trees in few draw calls: each species, variant and level of detail is one pair of instanced meshes. */
export function makeForest(placements: Placement[], o: ForestOptions = {}): Forest {
  const group = new THREE.Group();
  group.name = "forest";
  const variants = o.variants ?? 2;
  const reach = o.reach ?? [28, 110];
  const r = rng(o.seed ?? 1);
  const trees = placements.map((p) => {
    const s = SPECIES[p.species];
    const k = (p.height ?? s.height) / s.height;
    // Girth varies a little more than height does.
    const own = k * lerp(0.92, 1.1, r());
    const wide = p.crown ? girth(p.species, k * s.height, p.crown) : own;
    const matrix = new THREE.Matrix4().compose(v3(p.x, p.y ?? 0, p.z), new THREE.Quaternion().setFromAxisAngle(UP, p.yaw ?? r() * TAU), v3(wide, k, wide));
    // Trees differ in depth of green first and in warmth second. Neighbours' brightness varies by 0.17 (standard deviation
    // of the natural logarithm), which is what the woods seen from the air keep of the photographs: see `KEPT` in ground.ts.
    const roll = Math.min(0.98, Math.max(0.02, r()));
    const deep = Math.exp(0.17 * 0.551 * Math.log(roll / (1 - roll)));
    const warm = (r() - 0.5) * 0.16;
    const tint = new THREE.Color().setRGB(...(p.color ?? [deep * (1 + warm), deep, deep * (1 - warm)]));
    return { p, matrix, tint, variant: Math.floor(r() * variants), height: p.height ?? s.height, wide, lod: o.lod ?? ("far" as Lod), at: v3(p.x, (p.y ?? 0) + (s.height * k) / 2, p.z), sway: [0, 0] as [number, number], slot: 0, set: undefined as Batch | undefined };
  });
  interface Batch {
    wood: THREE.InstancedMesh;
    leaf: THREE.InstancedMesh;
    sway: THREE.InstancedBufferAttribute;
    n: number;
  }
  const batches = new Map<string, Batch>();
  const batch = (species: Species, variant: number, lod: Lod): Batch => {
    const id = `${species}:${variant}:${lod}`;
    let b = batches.get(id);
    if (!b) {
      const room = trees.filter((t) => t.p.species === species && t.variant === variant).length;
      const g = shape(species, seedOf(o, variant), lod);
      const l = look(species, !o.small);
      const leaf = (lod === "near" && l.leaf.spray) || l.leaf.clump;
      const sway = new THREE.InstancedBufferAttribute(new Float32Array(room * 2), 2).setUsage(THREE.DynamicDrawUsage);
      const mesh = (geo: THREE.BufferGeometry, m: THREE.Material, d: THREE.Material) => {
        // The geometry is shared between forests; the sway of these trees is not.
        const own = new THREE.BufferGeometry();
        for (const [k, a] of Object.entries(geo.attributes)) own.setAttribute(k, a);
        own.setIndex(geo.index);
        own.boundingSphere = geo.boundingSphere;
        own.setAttribute("aSway", sway);
        const i = new THREE.InstancedMesh(own, m, room);
        i.customDepthMaterial = d;
        i.castShadow = i.receiveShadow = true;
        i.count = 0;
        i.name = id;
        group.add(i);
        return i;
      };
      b = { wood: mesh(g.wood, l.wood, l.woodDepth), leaf: mesh(g.leaf, leaf.lit, leaf.depth), sway, n: 0 };
      if (o.smooth) {
        leaf.lit.alphaToCoverage = true;
        // The edge's alpha picks samples; it must not also thin what is already opaque behind it.
        leaf.lit.blending = THREE.CustomBlending;
        leaf.lit.blendSrc = leaf.lit.blendSrcAlpha = leaf.lit.blendDstAlpha = THREE.OneFactor;
        leaf.lit.blendDst = THREE.ZeroFactor;
        leaf.lit.needsUpdate = true;
      }
      batches.set(id, b);
    }
    return b;
  };
  const white = new THREE.Color(1, 1, 1);
  const arrange = () => {
    for (const b of batches.values()) b.n = 0;
    for (const t of trees) {
      const b = batch(t.p.species, t.variant, t.lod);
      t.set = b;
      t.slot = b.n++;
      b.wood.setMatrixAt(t.slot, t.matrix);
      b.leaf.setMatrixAt(t.slot, t.matrix);
      b.leaf.setColorAt(t.slot, t.tint);
      b.wood.setColorAt(t.slot, white);
      b.sway.setXY(t.slot, ...t.sway);
    }
    for (const b of batches.values()) {
      for (const m of [b.wood, b.leaf]) {
        m.count = b.n;
        m.visible = b.n > 0;
        m.instanceMatrix.needsUpdate = true;
        if (m.instanceColor) m.instanceColor.needsUpdate = true;
        if (b.n) m.computeBoundingSphere();
      }
      b.sway.needsUpdate = true;
    }
  };
  arrange();
  const forest: Forest = {
    group,
    count: trees.length,
    place: (i) => [trees[i]!.p.x, trees[i]!.p.z],
    step: (dt) => air?.step(dt),
    physics(i) {
      const t = trees[i]!;
      const s = SPECIES[t.p.species];
      return treePhysics(t.p.species, { height: t.height, dbh: s.dbh * t.wide });
    },
    sway(i, x, z) {
      const t = trees[i]!;
      t.sway[0] = x;
      t.sway[1] = z;
      t.set!.sway.setXY(t.slot, x, z);
    },
    flush() {
      for (const b of batches.values()) if (b.n) b.sway.needsUpdate = true;
    },
    look(eye) {
      let moved = false;
      for (const t of trees) {
        const d = t.at.distanceTo(eye);
        // A tree changes a little late, both ways, so none flickers on the line.
        const slack = (k: number) => (LODS.indexOf(t.lod) <= k ? 1.06 : 0.94);
        const want = LODS[d < reach[0] * slack(0) ? 0 : d < reach[1] * slack(1) ? 1 : 2]!;
        if (want !== t.lod) {
          t.lod = want;
          moved = true;
        }
      }
      if (moved) arrange();
    },
    dispose() {
      air?.free();
      for (const b of batches.values())
        for (const m of [b.wood, b.leaf]) {
          m.dispose();
          m.geometry.dispose();
        }
      group.clear();
    },
  };
  const air = o.wind && breeze(forest, o.wind);
  return forest;
}

/** One tree on the origin. */
export const makeTree = (species: Species, o: { seed?: number; lod?: Lod; height?: number; smooth?: boolean } = {}) =>
  makeForest([{ species, x: 0, z: 0, yaw: 0, height: o.height }], { variants: 1, seed: o.seed ?? 1, lod: o.lod ?? "near", smooth: o.smooth });

/* ---------- Cap turf ---------- */

export interface Turf {
  mesh: THREE.InstancedMesh;
  /** How far the tip of a 30 cm blade is blown, metres along x and z. */
  set(x: number, z: number): void;
  dispose(): void;
}
export interface TurfOptions {
  /** Tufts to a square metre. */
  density?: number;
  /** Blade length, metres. */
  height?: number;
  seed?: number;
  /** Blades in a tuft: 18 up close, 7 from a distance. */
  blades?: number;
  /** Draws each blade this many times as wide, to stand for the ones around it when a tuft is a few pixels tall. */
  wide?: number;
  /** The color of the turf at a place, in linear light, instead of a landfill cap's own. Nothing where no turf grows. */
  tint?(x: number, z: number): THREE.Color | undefined;
  /** Ground height, for turf on a slope. */
  ground?(x: number, z: number): number;
  /** Leaves out tufts where this is false. */
  where?(x: number, z: number): boolean;
}
/** Tufted grass over a rectangle: tall fescue and bermuda as they stand on a landfill cap, green at the heart and straw at the tips. */
export const makeTurf = (area: [x0: number, z0: number, x1: number, z1: number], o: TurfOptions = {}): Turf => atOnce(turfing(area, o));
/** The same, a few thousand tufts at a time. */
export function* turfing(area: [x0: number, z0: number, x1: number, z1: number], o: TurfOptions = {}): Generator<void, Turf> {
  const r = rng(o.seed ?? 5);
  const tall = o.height ?? 0.24;
  const blades = o.blades ?? 18;
  const pos: number[] = [];
  const nrm: number[] = [];
  const col: number[] = [];
  const bend: number[] = [];
  const index: number[] = [];
  const tones = ["#5d7a34", "#718a3f", "#4b682c", "#8d8f4a", "#a89a5c"].map((h) => new THREE.Color(h));
  const straw = new THREE.Color("#c2ad72");
  const root = new THREE.Color("#4a4a2a");
  const c = new THREE.Color();
  // With a color of its own to carry, a tuft keeps only how its blades differ from each other.
  const own = o.tint ? tones.reduce((sum, t) => sum.add(t), new THREE.Color(0, 0, 0)).multiplyScalar(1 / tones.length) : new THREE.Color(1, 1, 1);
  for (let i = 0; i < blades; i++) {
    const a = r() * TAU;
    const from = 0.05 * Math.sqrt(r());
    const len = tall * lerp(0.55, 1.2, r());
    const lean = lerp(0.12, 0.75, r() ** 1.4);
    const face = a + (r() - 0.5) * 1.2;
    const w = lerp(0.0028, 0.0052, r()) * (blades < 10 ? 2.2 : 1) * (o.wide ?? 1);
    const base = tones[Math.floor(r() ** 1.5 * tones.length)]!;
    const dry = r() < 0.18 ? 0.8 : 0.25 * r();
    const start = pos.length / 3;
    const steps = blades < 10 ? 2 : 3;
    for (let k = 0; k <= steps; k++) {
      const t = k / steps;
      // Each blade arches: its slope grows toward the tip.
      const out = from + len * lean * t * t;
      const y = len * t * (1 - 0.32 * lean * t);
      const half = w * (1 - t ** 2.2) + 0.0002;
      const [sx, sz] = [-Math.sin(face) * half, Math.cos(face) * half];
      c.copy(root).lerp(base, smoothstep(0, 0.45, t)).lerp(straw, dry * smoothstep(0.45, 1, t));
      for (const q of k === steps ? [0] : [-1, 1]) {
        pos.push(Math.cos(a) * out + sx * q, y, Math.sin(a) * out + sz * q);
        const n = v3(Math.cos(a) * -0.35 + sx * q * 40, 1, Math.sin(a) * -0.35 + sz * q * 40).normalize();
        nrm.push(n.x, n.y, n.z);
        col.push(c.r / own.r, c.g / own.g, c.b / own.b);
        bend.push(t * (len / 0.3));
      }
    }
    for (let k = 0; k < steps - 1; k++) {
      const q = start + k * 2;
      index.push(q, q + 1, q + 3, q, q + 3, q + 2);
    }
    const q = start + (steps - 1) * 2;
    index.push(q, q + 1, q + 2);
  }
  const g = pack({ position: [pos, 3], normal: [nrm, 3], color: [col, 3], bend: [bend, 1] }, index);
  const uBlow = { value: new THREE.Vector2() };
  const patch = <M extends THREE.Material>(m: M, lit: boolean): M => {
    m.onBeforeCompile = (shader) => {
      shader.uniforms.uBlow = uBlow;
      shader.vertexShader = shader.vertexShader.replace("#include <common>", "#include <common>\nattribute float bend;\nuniform vec2 uBlow;").replace(
        "#include <begin_vertex>",
        `#include <begin_vertex>
vec3 bx = instanceMatrix[0].xyz; vec3 bz = instanceMatrix[2].xyz;
vec3 bw = vec3(uBlow.x, 0.0, uBlow.y);
vec2 bd = vec2(dot(bx, bw), dot(bz, bw)) / dot(bx, bx) * bend * bend;
transformed.xz += bd;
transformed.y -= dot(bd, bd) / (2.0 * max(transformed.y, 0.05));`,
      );
      if (lit) shader.fragmentShader = shader.fragmentShader.replace("#include <normal_fragment_begin>", THREE.ShaderChunk.normal_fragment_begin.replace("normal *= faceDirection;", ""));
    };
    m.customProgramCacheKey = () => "turf-1" + m.type;
    return m;
  };
  const material = patch(new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.8, side: THREE.DoubleSide }), true);
  const [x0, z0, x1, z1] = area;
  const count = Math.round((x1 - x0) * (z1 - z0) * (o.density ?? 22));
  const mesh = new THREE.InstancedMesh(g, material, count);
  const patchy = new Noise3((o.seed ?? 5) + 40);
  const [m4, q4, p3, s3] = [new THREE.Matrix4(), new THREE.Quaternion(), v3(), v3()];
  let n = 0;
  for (let i = 0; i < count; i++) {
    if (i % 2048 === 2047) yield;
    const [x, z] = [lerp(x0, x1, r()), lerp(z0, z1, r())];
    if (o.where && !o.where(x, z)) continue;
    const tint = o.tint?.(x, z);
    if (o.tint && !tint) continue;
    // Turf grows in patches: thick and green here, thin and dry there.
    const rich = clamp01(0.5 + 0.8 * patchy.fbm(x * 0.12, 0, z * 0.12, 3));
    if (r() > 0.45 + rich) continue;
    const k = lerp(0.62, 1.3, rich) * lerp(0.7, 1.2, r());
    m4.compose(p3.set(x, (o.ground?.(x, z) ?? 0) - 0.01, z), q4.setFromAxisAngle(UP, r() * TAU), s3.set(k * lerp(0.9, 1.4, r()), k, k * lerp(0.9, 1.4, r())));
    mesh.setMatrixAt(n, m4);
    c.setRGB(lerp(1.28, 0.86, rich), lerp(1.08, 1, rich), lerp(0.86, 0.82, rich)).multiplyScalar(lerp(0.85, 1.12, r()));
    if (tint) c.multiply(tint);
    mesh.setColorAt(n++, c);
  }
  mesh.count = n;
  mesh.receiveShadow = true;
  mesh.name = "turf";
  mesh.customDepthMaterial = patch(new THREE.MeshDepthMaterial({ depthPacking: THREE.RGBADepthPacking }), false);
  mesh.computeBoundingSphere();
  return {
    mesh,
    set: (x, z) => void uBlow.value.set(x, z),
    dispose() {
      g.dispose();
      material.dispose();
      mesh.dispose();
    },
  };
}

/* ---------- For src/studio.ts ---------- */

/**
 * `option` holds a species, or `line` (all six side by side), `lods` (one species three ways), `forest` (400 trees) or
 * `turf`; and optionally `near`, `mid` or `far`, `seed=3` and `sway=1.5` (metres at the tip).
 */
export function exhibit(option: string) {
  const all = Object.keys(SPECIES) as Species[];
  const num = (name: string, d: number) => Number(new RegExp(`${name}=(-?[\\d.]+)`).exec(option)?.[1] ?? d);
  const words = option.split(/\s+/);
  const species = all.find((s) => words.includes(s)) ?? "loblolly";
  const lod = LODS.find((l) => new RegExp(`\\b${l}\\b`).test(option)) ?? "near";
  const seed = num("seed", 1);
  const object = new THREE.Group();
  const t0 = performance.now();
  let forest: Forest;
  let reach = 16;
  if (option.includes("forest")) {
    const r = rng(seed);
    const mix: Species[] = ["loblolly", "loblolly", "loblolly", "sweetgum", "poplar", "whiteoak"];
    const spots = Array.from({ length: 400 }, (): Placement => {
      const sp = mix[Math.floor(r() * mix.length)]!;
      return { species: sp, x: (r() - 0.5) * 190, z: -20 - r() * 95, height: SPECIES[sp].height * lerp(0.72, 1.1, r()) };
    });
    forest = makeForest(spots, { seed, variants: 2, smooth: true });
    forest.look(v3(0, 6, 60));
    reach = 110;
  } else if (option.includes("line")) {
    let x = -52;
    forest = makeForest(all.map((s, i): Placement => {
      x += i ? SPECIES[all[i - 1]!].crown + SPECIES[s].crown + 1.5 : 0;
      return { species: s, x, z: 0, yaw: 0 };
    }), { seed, variants: 1, lod, smooth: true });
    reach = 58;
  } else if (option.includes("lods")) {
    const group = new THREE.Group();
    LODS.forEach((l, i) => {
      const one = makeTree(species, { seed, lod: l, smooth: true });
      one.group.position.x = (i - 1) * SPECIES[species].crown * 2.4;
      group.add(one.group);
    });
    object.add(group);
    forest = makeForest([]);
    reach = 40;
  } else {
    forest = makeTree(species, { seed, lod, smooth: true });
    reach = SPECIES[species].crown * 1.4 + SPECIES[species].height * 0.4;
  }
  object.add(forest.group);
  let turf: Turf | undefined;
  if (option.includes("turf")) {
    turf = makeTurf([-9, -9, 9, 9], { density: 30 });
    object.add(turf.mesh);
  }
  console.log(`studio: built in ${Math.round(performance.now() - t0)} ms`);
  const push = num("sway", 0);
  for (let i = 0; i < forest.count; i++) forest.sway(i, push, push * 0.3);
  forest.flush();
  turf?.set(push * 0.1, push * 0.03);
  return { object, reach };
}
