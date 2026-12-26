/**
 * Municipal waste, as it lies on a working face and as it shows in a cut. Three things, all in metres:
 *
 *   wasteMaterial()        skins any heightfield. A `density` attribute (kg/m³) takes it from loose and tumbled to
 *                          rolled flat, dark and full of fines.
 *   makeLitter(n, seed)    real objects at true size, to scatter on that surface: `set(i, matrix)` or `lay(i, …)`.
 *   cutFace(…)             a vertical cut through buried waste, or `cutMaterial()` for a cut of your own shape. An
 *                          `age` attribute (years in the ground) takes it from recognizable to black and broken down.
 *
 * The textures are not painted. The first time a material is drawn, thousands of the same objects are heaped in a box
 * and photographed from above (or squashed in layers, and photographed from the side) for their color, slope, height
 * and gloss. So a surface seen from far off and the objects lying on it close up are the same waste.
 */
import * as THREE from "three";
import { Noise3, clamp01, rng, smoothstep, v3, vertexNormals } from "./kit";
import { atOnce, shadersReady, slowly } from "./slowly";

const TAU = Math.PI * 2;
const pick = <T>(list: readonly T[], r: () => number) => list[Math.floor(r() * list.length)]!;

/* ---------- The objects ---------- */

export type LitterKind = "bag" | "torn" | "film" | "box" | "card" | "scrap" | "cloth" | "bottle" | "can" | "pail" | "tyre" | "timber" | "pallet" | "cushion";
interface Spec {
  /** How many of every hundred objects. A tonne of household waste is mostly bags, paper, card and film. */
  share: number;
  colours: readonly string[];
  rough: number;
  metal?: number;
  /** Sizes run between these multiples of the modelled one. */
  size: [number, number];
  /** How flat a pass of a compactor leaves it: height as a share of what it was. */
  crush: number;
  /** Creases too fine to model: how deep, in metres, and how many to a metre. */
  fold?: [deep: number, often: number];
  build(seed: number): THREE.BufferGeometry;
}

/** A grid in the x–z plane, bent by `shape`, with its fold lines kept sharp by the normals of the grid itself. */
function sheet(w: number, d: number, nx: number, nz: number, shape: (x: number, z: number, u: number, v: number) => [number, number, number]) {
  const g = new THREE.PlaneGeometry(w, d, nx, nz).rotateX(-Math.PI / 2);
  const p = g.getAttribute("position");
  for (let i = 0; i < p.count; i++) p.setXYZ(i, ...shape(p.getX(i), p.getZ(i), p.getX(i) / w + 0.5, p.getZ(i) / d + 0.5));
  g.computeVertexNormals();
  g.deleteAttribute("uv");
  return g;
}
/** A solid of revolution about y from [radius, height] pairs. */
function round(pairs: [number, number][], seg: number, bend?: (p: THREE.Vector3) => void) {
  const g = new THREE.LatheGeometry(pairs.map(([r, y]) => new THREE.Vector2(Math.max(1e-4, r), y)), seg);
  if (bend) {
    const p = g.getAttribute("position");
    const v = v3();
    for (let i = 0; i < p.count; i++) {
      bend(v.fromBufferAttribute(p, i));
      p.setXYZ(i, v.x, v.y, v.z);
    }
    g.computeVertexNormals();
  }
  g.deleteAttribute("uv");
  return g;
}
/** Several parts as one geometry, each tinted by its own shade. */
function join(parts: [THREE.BufferGeometry, shade: THREE.ColorRepresentation][]) {
  const pos: number[] = [];
  const nrm: number[] = [];
  const col: number[] = [];
  const c = new THREE.Color();
  for (const [g0, shade] of parts) {
    const g = g0.index ? g0.toNonIndexed() : g0;
    if (!g.getAttribute("normal")) g.computeVertexNormals();
    const [p, n] = [g.getAttribute("position"), g.getAttribute("normal")];
    c.set(shade);
    for (let i = 0; i < p.count; i++) {
      pos.push(p.getX(i), p.getY(i), p.getZ(i));
      nrm.push(n.getX(i), n.getY(i), n.getZ(i));
      col.push(c.r, c.g, c.b);
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute("normal", new THREE.Float32BufferAttribute(nrm, 3));
  g.setAttribute("color", new THREE.Float32BufferAttribute(col, 3));
  return g;
}
const slab = (w: number, h: number, d: number, x: number, y: number, z: number, turn = 0) => new THREE.BoxGeometry(w, h, d).rotateY(turn).translate(x, y, z);
/** Creases: a noise folded at zero, so that it has edges like handled plastic or paper. */
const crease = (n: Noise3, x: number, y: number, z: number) => 1 - 2 * Math.abs(n.noise(x, y, z));

const KINDS: Record<LitterKind, Spec> = {
  // A tied kitchen or lawn bag: slumped, pleated toward the knot.
  bag: {
    share: 15,
    colours: ["#17181a", "#1b1c1f", "#202124", "#d9d8d1", "#e6e4dc", "#c9c8c0", "#2f4f78", "#e9e6da", "#1d1e20", "#53755a"],
    rough: 0.34,
    size: [0.75, 1.35],
    crush: 0.24,
    fold: [0.007, 17],
    build(seed) {
      const n = new Noise3(seed);
      const g = new THREE.SphereGeometry(0.3, 30, 20);
      const p = g.getAttribute("position");
      const v = v3();
      for (let i = 0; i < p.count; i++) {
        v.fromBufferAttribute(p, i);
        const up = v.y / 0.3;
        const a = Math.atan2(v.z, v.x);
        // The neck gathers above, and the bag spreads on what it lies on.
        const neck = smoothstep(0.55, 1, up);
        const pleat = 0.05 * smoothstep(0.1, 0.9, up) * Math.cos(a * 13 + 3 * n.noise(v.x * 5, seed, v.z * 5));
        const lump = 0.22 * n.noise(v.x * 6, v.y * 6, v.z * 6) + 0.075 * crease(n, v.x * 15, v.y * 15, v.z * 15) + 0.03 * crease(n, v.x * 34, v.y * 34, v.z * 34);
        const r = (1 + lump + pleat) * (1 - 0.72 * neck);
        v.set(v.x * r * 1.12, v.y * (1 + lump * 0.5) * 0.86 + 0.07 * neck, v.z * r);
        v.y = Math.max(v.y, -0.17 + 0.02 * n.noise(v.x * 9, 2, v.z * 9)) + 0.17;
        p.setXYZ(i, v.x, v.y, v.z);
      }
      g.computeVertexNormals();
      g.deleteAttribute("uv");
      const ear = (turn: number) => sheet(0.1, 0.16, 4, 5, (x, z, _u, w) => [x * (0.4 + w * 1.1), 0.02 * Math.sin(x * 60) + w * 0.07, z + 0.08]).rotateY(turn).translate(0, 0.4, 0);
      return join([[g, "#fff"], [ear(0.4), "#fff"], [ear(2.7), "#fff"]]);
    },
  },
  // A bag the blade has burst: a loose, folded sheet.
  torn: {
    share: 13,
    colours: ["#1c1d20", "#e2e0d8", "#26272b", "#d2d0c6", "#eceae2", "#3b618f", "#191a1c", "#bdbbb1"],
    rough: 0.4,
    size: [0.6, 1.4],
    crush: 0.3,
    fold: [0.007, 19],
    build(seed) {
      const n = new Noise3(seed);
      return sheet(0.86, 0.66, 22, 17, (x, z, u, v) => {
        const edge = 1 - 0.2 * n.noise(u * 7, 1, v * 7);
        const y = 0.09 + 0.1 * n.noise(x * 3.2, 0, z * 3.2) + 0.05 * crease(n, x * 7, 3, z * 7) + 0.02 * crease(n, x * 19, 5, z * 19);
        return [x * edge + 0.07 * n.noise(z * 6, 9, x * 3), Math.max(0.004, y), z * edge + 0.07 * n.noise(x * 6, 7, z * 3)];
      });
    },
  },
  // Stretch wrap and sheeting, in long wrinkled strips.
  film: {
    share: 9,
    colours: ["#dfe3e2", "#c8d2d6", "#eef0ec", "#cfd8d4", "#a9bfcb", "#1e1f22"],
    rough: 0.22,
    size: [0.6, 1.7],
    crush: 0.35,
    fold: [0.007, 22],
    build(seed) {
      const n = new Noise3(seed);
      return sheet(1.15, 0.34, 30, 9, (x, z) => [x + 0.05 * n.noise(z * 9, 0, x), 0.05 + 0.07 * n.noise(x * 2.4, 2, z * 3) + 0.03 * crease(n, x * 5, 1, z * 16), z * (0.75 + 0.4 * n.noise(x * 2.2, 4, 0)) + 0.13 * n.noise(x * 1.9, 6, 0)]);
    },
  },
  // A carton with its flaps up, stove in.
  box: {
    share: 7,
    colours: ["#a8814f", "#b28b58", "#9a7446", "#bf9a66", "#8d6a40", "#cfc8b8"],
    rough: 0.88,
    size: [0.6, 1.5],
    crush: 0.16,
    fold: [0.0016, 14],
    build(seed) {
      const n = new Noise3(seed);
      const [w, h, d] = [0.46, 0.3, 0.34];
      const t = 0.005;
      const flap = (len: number, deep: number, tilt: number, x: number, z: number, turn: number) => slab(len, t, deep, 0, 0, deep / 2).rotateX(-tilt).rotateY(turn).translate(x, h, z);
      const g = join([
        [slab(w, h, t, 0, h / 2, d / 2), "#fff"],
        [slab(w, h, t, 0, h / 2, -d / 2), "#f0ece4"],
        [slab(t, h, d, w / 2, h / 2, 0), "#f4f0e8"],
        [slab(t, h, d, -w / 2, h / 2, 0), "#f4f0e8"],
        [slab(w, t, d, 0, t, 0), "#cbbfae"],
        [flap(w, d / 2, 0.5, 0, d / 2, 0), "#fff"],
        [flap(w, d / 2, 1.1, 0, -d / 2, Math.PI), "#fff"],
        [flap(d, 0.15, 0.2, w / 2, 0, Math.PI / 2), "#fff"],
        [flap(d, 0.15, 0.8, -w / 2, 0, -Math.PI / 2), "#fff"],
        // The tape down the middle of a side.
        [slab(0.05, h * 0.5, t * 1.4, 0, h * 0.72, d / 2), "#d8c49a"],
      ]);
      const p = g.getAttribute("position");
      for (let i = 0; i < p.count; i++) {
        const [x, y, z] = [p.getX(i), p.getY(i), p.getZ(i)];
        const k = y / h;
        p.setXYZ(i, x + 0.06 * k + 0.05 * n.noise(x * 4, y * 5, z * 4), y * (0.86 + 0.16 * n.noise(x * 3, 1, z * 3)), z - 0.05 * k + 0.05 * n.noise(z * 4, y * 5, x * 4));
      }
      g.computeVertexNormals();
      return g;
    },
  },
  // Cardboard someone broke down before throwing it out.
  card: {
    share: 9,
    colours: ["#a47d4d", "#b08a5a", "#96734a", "#c09c6b", "#8a6a44", "#ddd8cb"],
    rough: 0.9,
    size: [0.5, 1.4],
    crush: 0.4,
    fold: [0.002, 12],
    build(seed) {
      const n = new Noise3(seed);
      return sheet(0.92, 0.58, 18, 12, (x, z) => {
        // Scored across twice, so it stands in three planes.
        const fold = 0.11 * Math.abs(x + 0.17) + 0.09 * Math.max(0, x - 0.18);
        return [x + 0.014 * n.noise(z * 5, 0, 0), 0.02 + fold + 0.035 * n.noise(x * 2.4, 3, z * 2.4) + 0.008 * crease(n, x * 11, 2, z * 11), z + 0.014 * n.noise(x * 5, 8, 0)];
      });
    },
  },
  // Paper, wrappers, cartons, diapers: the small stuff that fills in between.
  scrap: {
    share: 30,
    colours: ["#e8e5dc", "#d6d2c6", "#c7beab", "#b9513f", "#3e6f9f", "#d0a63c", "#57835c", "#f0eee6", "#a88a5f", "#8b8577", "#e0ddd2", "#c96f3d", "#6a655b"],
    rough: 0.66,
    size: [0.35, 1.5],
    crush: 0.45,
    fold: [0.005, 34],
    build(seed) {
      const n = new Noise3(seed);
      return sheet(0.24, 0.17, 7, 5, (x, z) => [x + 0.04 * n.noise(z * 14, 1, x * 8), 0.02 + 0.05 * Math.abs(n.noise(x * 9, 0, z * 9)) + 0.02 * crease(n, x * 20, 4, z * 20), z + 0.04 * n.noise(x * 14, 3, z * 8)]);
    },
  },
  cloth: {
    share: 5,
    colours: ["#40546f", "#7d3f3a", "#8c8a84", "#4c4a4f", "#b7ab97", "#5d6b52", "#a36f7c", "#2c3340"],
    rough: 0.96,
    size: [0.6, 1.4],
    crush: 0.35,
    fold: [0.006, 21],
    build(seed) {
      const n = new Noise3(seed);
      return sheet(0.7, 0.6, 20, 17, (x, z) => {
        const fold = 0.075 * (1 + Math.sin(x * 21 + 5 * n.noise(x * 2, 1, z * 3))) * (0.5 + 0.5 * n.noise(x * 2, 3, z * 2));
        return [x * 0.8 + 0.05 * n.noise(z * 5, 2, 0), 0.02 + fold + 0.05 * Math.abs(n.noise(x * 4, 5, z * 4)), z * (0.86 + 0.2 * n.noise(x * 3, 7, 0))];
      });
    },
  },
  // A two-liter bottle, lying where it was trodden on.
  bottle: {
    share: 5,
    colours: ["#c9dbe0", "#d9e6e6", "#5d8d63", "#b4cdd8", "#e4e8e2", "#c98a3a"],
    rough: 0.12,
    size: [0.62, 1],
    crush: 0.4,
    build(seed) {
      const n = new Noise3(seed);
      const g = round([[0, 0], [0.045, 0.002], [0.054, 0.014], [0.054, 0.1], [0.0515, 0.11], [0.054, 0.12], [0.054, 0.2], [0.047, 0.235], [0.024, 0.283], [0.0145, 0.292], [0.0145, 0.31]], 16, (p) => {
        const dent = 1 - 0.42 * Math.max(0, n.noise(p.x * 9, p.y * 7, p.z * 9 + seed)) * smoothstep(0.02, 0.09, p.y) * (1 - smoothstep(0.22, 0.27, p.y));
        p.x *= dent;
        p.z *= dent;
      });
      const cap = round([[0, 0.332], [0.016, 0.331], [0.0165, 0.312], [0, 0.311]], 12);
      return join([[g, "#fff"], [cap, "#6c7fa8"]]).rotateX(Math.PI / 2).translate(0, 0.05, -0.16);
    },
  },
  can: {
    share: 4,
    colours: ["#b9bcbd", "#a43b34", "#c8cacb", "#35588a", "#8d9091", "#4d7a4f"],
    rough: 0.32,
    metal: 0.75,
    size: [0.9, 1.6],
    crush: 0.45,
    build(seed) {
      const n = new Noise3(seed);
      return round([[0, 0.004], [0.024, 0], [0.033, 0.01], [0.033, 0.11], [0.027, 0.121], [0.0255, 0.119], [0, 0.119]], 16, (p) => {
        const dent = 1 - 0.5 * Math.max(0, n.noise(p.x * 22, p.y * 16, p.z * 22 + seed)) * smoothstep(0.01, 0.04, p.y) * (1 - smoothstep(0.09, 0.115, p.y));
        p.x *= dent;
        p.z = p.z * dent + 0.02 * Math.sin(p.y * 26);
      }).rotateX(Math.PI / 2).translate(0, 0.033, -0.06);
    },
  },
  // A five-gallon pail without its lid.
  pail: {
    share: 1.2,
    colours: ["#e5e3da", "#cfcdc4", "#d3742c", "#33557d"],
    rough: 0.45,
    size: [0.85, 1.05],
    crush: 0.3,
    build(seed) {
      const n = new Noise3(seed);
      return round([[0, 0.01], [0.13, 0.005], [0.133, 0.02], [0.15, 0.33], [0.158, 0.335], [0.158, 0.35], [0.15, 0.37], [0.146, 0.37], [0.129, 0.026], [0, 0.022]], 22, (p) => {
        const k = 1 + 0.14 * n.noise(p.x * 4, p.y * 3, p.z * 4);
        p.x *= k;
        p.z *= 2 - k;
      }).rotateX(Math.PI / 2 - 0.12).translate(0, 0.15, -0.18);
    },
  },
  // A car tire: 24.6 in across, 8 in wide.
  tyre: {
    share: 0.8,
    colours: ["#1e1e1f", "#242424", "#2b2a29"],
    rough: 0.86,
    size: [0.95, 1.12],
    crush: 0.72,
    build() {
      const [out, bead, w] = [0.312, 0.196, 0.1];
      const groove = (x: number): [number, number][] => [[out, x - 0.007], [out - 0.008, x - 0.005], [out - 0.008, x + 0.005], [out, x + 0.007]];
      const half: [number, number][] = [[bead, -w * 0.62], [bead + 0.012, -w * 0.78], [0.25, -w], [0.29, -w * 0.93], [out - 0.006, -w * 0.76], [out, -w * 0.68], ...groove(-0.045), ...groove(-0.015), ...groove(0.015), ...groove(0.045), [out, w * 0.68], [out - 0.006, w * 0.76], [0.29, w * 0.93], [0.25, w], [bead + 0.012, w * 0.78], [bead, w * 0.62], [bead + 0.014, w * 0.6], [0.262, w * 0.72], [out - 0.02, w * 0.5], [out - 0.02, -w * 0.5], [0.262, -w * 0.72], [bead + 0.014, -w * 0.6], [bead, -w * 0.62]];
      return round(half, 34).translate(0, w, 0);
    },
  },
  // Framing lumber, broken off at one end.
  timber: {
    share: 3,
    colours: ["#b08d5c", "#9c7a4d", "#c2a270", "#85704f", "#8c8674"],
    rough: 0.86,
    size: [0.5, 1.5],
    crush: 0.95,
    build(seed) {
      const r = rng(seed);
      const L = 1.25;
      const parts: [THREE.BufferGeometry, string][] = [[slab(L, 0.038, 0.089, 0, 0.02, 0), "#fff"]];
      for (let i = 0; i < 7; i++) {
        const len = 0.05 + r() * 0.16;
        const h = 0.006 + r() * 0.01;
        parts.push([new THREE.ConeGeometry(h, len, 4).rotateZ(-Math.PI / 2).translate(L / 2 + len / 2 - 0.01, 0.006 + r() * 0.028, (r() - 0.5) * 0.078), "#f3e3bd"]);
      }
      return join(parts);
    },
  },
  // A 48 by 40 in stringer pallet, with a board or two gone.
  pallet: {
    share: 0.5,
    colours: ["#a08560", "#8f7756", "#b0946c", "#7d7161"],
    rough: 0.9,
    size: [1, 1],
    crush: 0.8,
    build(seed) {
      const r = rng(seed);
      const parts: [THREE.BufferGeometry, string][] = [-0.49, 0, 0.49].map((z) => [slab(1.219, 0.089, 0.038, 0, 0.0625, z), "#e6ddcc"]);
      for (let i = 0; i < 7; i++) if (r() > 0.2) parts.push([slab(0.089, 0.016, 1.016, -0.565 + (i * 1.13) / 6, 0.115, 0, (r() - 0.5) * 0.05), r() < 0.3 ? "#cdbf9f" : "#fff"]);
      for (let i = 0; i < 4; i++) if (r() > 0.15) parts.push([slab(0.089, 0.016, 1.016, -0.565 + (i * 1.13) / 3, 0.009, 0), "#d8cdb6"]);
      return join(parts);
    },
  },
  // A sofa cushion with its foam showing.
  cushion: {
    share: 1.5,
    colours: ["#8d7f6d", "#6b5d57", "#b3a68c", "#57636e", "#a08a79", "#c9b46a"],
    rough: 0.95,
    size: [0.8, 1.15],
    crush: 0.5,
    fold: [0.008, 9],
    build(seed) {
      const n = new Noise3(seed);
      const g = new THREE.BoxGeometry(0.62, 0.16, 0.56, 14, 4, 13);
      const p = g.getAttribute("position");
      const v = v3();
      for (let i = 0; i < p.count; i++) {
        v.fromBufferAttribute(p, i);
        const [a, b] = [Math.abs(v.x) / 0.31, Math.abs(v.z) / 0.28];
        const puff = 0.035 * (1 - a ** 4) * (1 - b ** 4);
        v.y += Math.sign(v.y) * puff + 0.03 * n.noise(v.x * 4, 0, v.z * 4) + 0.085;
        v.x *= 1 - 0.07 * b ** 6;
        v.z *= 1 - 0.07 * a ** 6;
        p.setXYZ(i, v.x, v.y, v.z);
      }
      g.computeVertexNormals();
      g.deleteAttribute("uv");
      return g;
    },
  },
};
export const LITTER = Object.keys(KINDS) as LitterKind[];
const shapes = new Map<string, THREE.BufferGeometry>();
/** One object's shape, lying on y = 0 about the origin. */
export function litterGeometry(kind: LitterKind, seed = 1): THREE.BufferGeometry {
  const id = kind + seed;
  let g = shapes.get(id);
  if (!g) {
    g = KINDS[kind].build(seed);
    if (!g.getAttribute("color")) g.setAttribute("color", new THREE.BufferAttribute(new Float32Array(g.getAttribute("position").count * 3).fill(1), 3));
    g.computeBoundingBox();
    g.computeBoundingSphere();
    shapes.set(id, g);
  }
  return g;
}
/** Whether that shape is made yet. */
const made = (kind: LitterKind, seed = 1) => shapes.has(kind + seed);

/** The same shape with points closer together than `grain` metres made one, for objects seen from far off. */
function coarse(g: THREE.BufferGeometry, grain: number): THREE.BufferGeometry {
  const p = g.getAttribute("position");
  const cells = new Map<string, number>();
  const same = Array.from({ length: p.count }, (_, i) => {
    const cell = `${Math.round(p.getX(i) / grain)},${Math.round(p.getY(i) / grain)},${Math.round(p.getZ(i) / grain)}`;
    if (!cells.has(cell)) cells.set(cell, i);
    return cells.get(cell)!;
  });
  const index: number[] = [];
  const n = g.index?.count ?? p.count;
  for (let i = 0; i < n; i += 3) {
    const [a, b, c] = [0, 1, 2].map((k) => same[g.index ? g.index.getX(i + k) : i + k]!) as [number, number, number];
    if (a !== b && b !== c && a !== c) index.push(a, b, c);
  }
  const out = new THREE.BufferGeometry();
  for (const name of ["position", "normal", "color"]) out.setAttribute(name, g.getAttribute(name));
  out.setIndex(index);
  out.boundingBox = g.boundingBox;
  out.boundingSphere = g.boundingSphere;
  return out;
}
const coarser = new Map<string, THREE.BufferGeometry>();
/** An object with detail down to `grain` metres, or all of it at 0. */
function shapeAt(kind: LitterKind, seed: number, grain: number): THREE.BufferGeometry {
  const whole = litterGeometry(kind, seed);
  if (!grain) return whole;
  const id = `${kind}${seed}:${grain}`;
  let g = coarser.get(id);
  if (!g) coarser.set(id, (g = coarse(whole, grain)));
  return g;
}

interface Thing {
  kind: LitterKind;
  /** Which instance of its kind. */
  slot: number;
  size: number;
  colour: THREE.Color;
}
/** Soil in the shade of a heap, and the dust of the cover soil as it dries in the sun on what was rolled into it. */
const DAMP = new THREE.Color("#5d5140");
const DUST = new THREE.Color("#8a7252");
/** Which objects a heap holds, drawn by their shares. */
function draw(count: number, seed: number, kinds: Partial<Record<LitterKind, number>>, dirt: number, scale = 1, soil = DAMP) {
  const r = rng(seed);
  const share = LITTER.map((k) => kinds[k] ?? KINDS[k].share);
  const all = share.reduce((a, b) => a + b, 0);
  const n = Object.fromEntries(LITTER.map((k) => [k, 0])) as Record<LitterKind, number>;
  const things: Thing[] = Array.from({ length: count }, () => {
    let at = r() * all;
    const kind = LITTER.find((_, i) => (at -= share[i]!) < 0) ?? "scrap";
    const spec = KINDS[kind];
    const colour = new THREE.Color(pick(spec.colours, r)).multiplyScalar(0.68 + r() * 0.3);
    colour.lerp(soil, Math.min(0.92, dirt * (0.1 + r() * 0.75)));
    return { kind, slot: n[kind]++, size: scale * (spec.size[0] + (spec.size[1] - spec.size[0]) * r() ** 1.4), colour };
  });
  return { things, n };
}

export interface Litter {
  group: THREE.Group;
  readonly count: number;
  /** What object `i` is, and how far it reaches from its middle, metres. */
  kind(i: number): LitterKind;
  reach(i: number): number;
  /** Places object `i` by hand. It lies on y = 0 about its own origin, at its true size. */
  set(i: number, matrix: THREE.Matrix4): void;
  /** Lays object `i` on a surface. `sink` is how much of its height is under it, `crush` how flat it has been rolled, 0 to 1. */
  lay(i: number, at: { x: number; y: number; z: number; normal?: THREE.Vector3; yaw?: number; sink?: number; crush?: number }): void;
  hide(i: number): void;
  /** Sends what `set`, `lay` and `hide` changed to the GPU. */
  flush(): void;
  /** Draws every object again with detail down to `grain` metres, where it lies. */
  detail(grain: number): void;
  dispose(): void;
}
const UP = new THREE.Vector3(0, 1, 0);
/** Creases and dirt on an object, from where a point is on the object itself. Its place in the heap makes no difference. */
const WORN_GLSL = `
float wornHash(vec3 p) { p = fract(p * vec3(0.1031, 0.1137, 0.0973)); p += dot(p, p.yzx + 33.33); return fract((p.x + p.y) * p.z); }
float wornNoise(vec3 p) {
  vec3 i = floor(p), f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(mix(wornHash(i), wornHash(i + vec3(1, 0, 0)), f.x), mix(wornHash(i + vec3(0, 1, 0)), wornHash(i + vec3(1, 1, 0)), f.x), f.y),
    mix(mix(wornHash(i + vec3(0, 0, 1)), wornHash(i + vec3(1, 0, 1)), f.x), mix(wornHash(i + vec3(0, 1, 1)), wornHash(i + vec3(1, 1, 1)), f.x), f.y), f.z);
}
float wornCrease(vec3 p, vec2 fold) {
  vec3 q = p * fold.y;
  q += 0.9 * vec3(wornNoise(q * 0.6), wornNoise(q * 0.6 + 7.0), wornNoise(q * 0.6 + 13.0));
  float a = 1.0 - abs(wornNoise(q) * 2.0 - 1.0), b = 1.0 - abs(wornNoise(q * 2.3 + 5.0) * 2.0 - 1.0);
  return fold.x * (a * a + 0.42 * b * b);
}
/** Dirt gathers in blotches and creases. */
float wornDirt(vec3 p, float seed) { return wornNoise(p * 5.0 + seed) * 0.55 + wornNoise(p * 17.0 + seed) * 0.3 + wornNoise(p * 61.0) * 0.15; }
/** Leans a normal over the creases. The next pixels' heights are worked out here, not read from them, so there are no blocks. */
vec3 wornLean(vec3 n, vec3 at, vec3 own, vec2 fold, float k) {
  vec3 dx = dFdx(at), dy = dFdy(at);
  float h = wornCrease(own, fold);
  float hx = (wornCrease(own + dFdx(own), fold) - h) * k, hy = (wornCrease(own + dFdy(own), fold) - h) * k;
  vec3 r1 = cross(dy, n), r2 = cross(n, dx);
  float det = dot(dx, r1);
  vec3 lean = abs(det) * n - sign(det) * (hx * r1 + hy * r2);
  float m = dot(lean, lean);
  // Edge on there is no slope to speak of.
  return m > 1e-28 ? lean * inversesqrt(m) : n;
}`;
const litterMats = new Map<LitterKind, THREE.MeshStandardMaterial>();
function litterMaterial(kind: LitterKind) {
  let m = litterMats.get(kind);
  if (!m) {
    const s = KINDS[kind];
    m = new THREE.MeshStandardMaterial({ roughness: s.rough, metalness: s.metal ?? 0, vertexColors: true, side: THREE.DoubleSide });
    m.name = "litter:" + kind;
    const fold = { value: new THREE.Vector2(...(s.fold ?? [0, 1])) };
    m.customProgramCacheKey = () => "litter";
    m.onBeforeCompile = (x) => {
      x.uniforms.lFold = fold;
      x.vertexShader = patch(x.vertexShader, "#include <common>", "#include <common>\nvarying vec3 vOwn;\nvarying float vLot;\nvarying float vSize;");
      x.vertexShader = patch(
        x.vertexShader,
        "#include <begin_vertex>",
        `#include <begin_vertex>
vOwn = position;
vLot = 0.0;
// A landfill drawn at a third of its size has creases a third as deep.
vSize = length(modelMatrix[0].xyz);
#ifdef USE_INSTANCING
vOwn *= length(instanceMatrix[0].xyz);
vLot = fract(dot(instanceMatrix[3].xyz, vec3(1.7, 2.3, 3.1))) * 40.0;
#endif`,
      );
      let f = patch(x.fragmentShader, "#include <common>", `#include <common>\nuniform vec2 lFold;\nvarying vec3 vOwn;\nvarying float vLot;\nvarying float vSize;\n${WORN_GLSL}`);
      f = patch(
        f,
        "#include <color_fragment>",
        `#include <color_fragment>
float lDirt = smoothstep(0.42, 0.7, wornDirt(vOwn, vLot));
diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.115, 0.088, 0.058) * (0.7 + 0.7 * wornNoise(vOwn * 40.0)), lDirt * 0.72);`,
      );
      f = patch(f, "#include <roughnessmap_fragment>", "#include <roughnessmap_fragment>\nroughnessFactor = mix(roughnessFactor, 0.95, lDirt * 0.85);");
      f = patch(
        f,
        "#include <normal_fragment_maps>",
        `#include <normal_fragment_maps>
// Creases finer than a pixel would only shimmer.
float lFine = 1.0 - smoothstep(0.15, 0.6, length(fwidth(vOwn)) * lFold.y);
if (lFold.x > 0.0 && lFine > 0.0) normal = wornLean(normal, -vViewPosition, vOwn, lFold, lFine * vSize);`,
      );
      x.fragmentShader = f;
    };
    litterMats.set(kind, m);
  }
  return m;
}
/**
 * `count` objects in at most one draw call a kind, all hidden until they are placed. `kinds` changes how many of a kind
 * there are to a hundred, and `dirt` (0 to 1) how much soil is on them. `grain`, in metres, is the finest detail worth
 * keeping: leave it out for a close view, and use about half a pixel's width for one from far off. `scale` makes all of
 * them smaller, as shredding does.
 */
/**
 * Makes ahead, a kind a step, the shapes makeLitter(count, seed, o) draws its objects with, so that it finds them made:
 * made in it, the working face's took 52 ms in bun, and 1 ms once made.
 */
export function* litterShaping(seed: number, o: { kinds?: Partial<Record<LitterKind, number>>; grain?: number } = {}): Generator<void, void> {
  for (const k of LITTER) {
    if (!(o.kinds?.[k] ?? KINDS[k].share)) continue;
    if (!made(k, 1 + (seed % 3))) {
      litterGeometry(k, 1 + (seed % 3));
      yield;
    }
    shapeAt(k, 1 + (seed % 3), o.grain ?? 0);
    yield;
  }
}
export function makeLitter(count: number, seed: number, o: { kinds?: Partial<Record<LitterKind, number>>; dirt?: number; grain?: number; scale?: number } = {}): Litter {
  const { things, n } = draw(count, seed, o.kinds ?? {}, o.dirt ?? 0.3, o.scale ?? 1);
  const group = new THREE.Group();
  group.name = "litter";
  const none = new THREE.Matrix4().makeScale(0, 0, 0);
  const meshes = Object.fromEntries(
    LITTER.filter((k) => n[k]).map((k) => {
      const im = new THREE.InstancedMesh(shapeAt(k, 1 + (seed % 3), o.grain ?? 0), litterMaterial(k), n[k]);
      im.name = k;
      im.castShadow = im.receiveShadow = true;
      group.add(im);
      return [k, im];
    }),
  ) as Partial<Record<LitterKind, THREE.InstancedMesh>>;
  things.forEach((t) => {
    meshes[t.kind]!.setMatrixAt(t.slot, none);
    meshes[t.kind]!.setColorAt(t.slot, t.colour);
  });
  const m = new THREE.Matrix4();
  const q = new THREE.Quaternion();
  const turn = new THREE.Quaternion();
  const s = v3();
  const p = v3();
  const size = new THREE.Matrix4();
  return {
    group,
    count,
    kind: (i) => things[i]!.kind,
    reach: (i) => litterGeometry(things[i]!.kind, 1 + (seed % 3)).boundingSphere!.radius * things[i]!.size,
    set(i, matrix) {
      const t = things[i]!;
      meshes[t.kind]!.setMatrixAt(t.slot, m.copy(matrix).multiply(size.makeScale(t.size, t.size, t.size)));
    },
    lay(i, at) {
      const t = things[i]!;
      const flat = 1 - (1 - KINDS[t.kind].crush) * (at.crush ?? 0);
      const box = litterGeometry(t.kind, 1 + (seed % 3)).boundingBox!;
      const normal = at.normal ?? UP;
      q.setFromUnitVectors(UP, normal).multiply(turn.setFromAxisAngle(UP, at.yaw ?? 0));
      // What is pressed flat spreads a little.
      const wide = t.size * (1 + (1 - flat) * 0.16);
      s.set(wide, t.size * flat, wide);
      p.set(at.x, at.y, at.z).addScaledVector(normal, -(at.sink ?? 0.1) * box.max.y * s.y);
      meshes[t.kind]!.setMatrixAt(t.slot, m.compose(p, q, s));
    },
    hide(i) {
      meshes[things[i]!.kind]!.setMatrixAt(things[i]!.slot, none);
    },
    flush() {
      for (const im of Object.values(meshes)) {
        im.instanceMatrix.needsUpdate = true;
        im.computeBoundingSphere();
      }
    },
    detail(grain) {
      for (const [k, im] of Object.entries(meshes)) im.geometry = shapeAt(k as LitterKind, 1 + (seed % 3), grain);
    },
    dispose() {
      for (const im of Object.values(meshes)) im.dispose();
      group.clear();
    },
  };
}

/* ---------- Photographing a heap ---------- */

/** A tile of waste: `map` holds color, with height in its alpha, and `form` the slope in red and green and the roughness in blue. */
interface Tile {
  map: THREE.Texture;
  form: THREE.Texture;
}
interface Tiles {
  loose: Tile;
  tight: Tile;
  cut: Tile;
}
/** Metres along a side of each tile, and how much height its alpha covers. */
const SURFACE = 6;
const CUT = 4;
const DEEP = 0.7;

const photo = (side: boolean) =>
  new THREE.ShaderMaterial({
    side: THREE.DoubleSide,
    vertexColors: true,
    uniforms: { rough: { value: 0.6 }, fold: { value: new THREE.Vector2(0, 1) }, dirt: { value: 0.4 }, soiled: { value: new THREE.Color(0.105, 0.08, 0.053) } },
    glslVersion: THREE.GLSL3,
    vertexShader: `out vec3 vN; out vec3 vC; out float vH; out vec3 vOwn; out vec3 vAt;
void main() {
  vOwn = position * length(instanceMatrix[0].xyz);
  vec4 p = modelMatrix * instanceMatrix * vec4(position, 1.0);
  mat3 m = mat3(modelMatrix) * mat3(instanceMatrix);
  // Normals of a stretched shape lean the other way from its scale.
  vec3 s = vec3(dot(m[0], m[0]), dot(m[1], m[1]), dot(m[2], m[2]));
  vN = m * (normal / s);
  vC = color * instanceColor;
  vH = ${side ? "p.z" : "p.y"};
  vAt = p.xyz;
  gl_Position = projectionMatrix * viewMatrix * p;
}`,
    fragmentShader: `layout(location = 0) out vec4 oMap; layout(location = 1) out vec4 oForm;
in vec3 vN; in vec3 vC; in float vH; in vec3 vOwn; in vec3 vAt; uniform float rough; uniform vec2 fold; uniform float dirt; uniform vec3 soiled;
${WORN_GLSL}
void main() {
  vec3 n = normalize(vN);
  if (${side ? "n.z" : "n.y"} < 0.0) n = -n;
  // A copy round the other side of the tile has the same color, so the same dirt.
  float d = dirt * smoothstep(0.58 - 0.3 * dirt, 0.86 - 0.3 * dirt, wornDirt(vOwn, dot(vC, vec3(91.0, 57.0, 33.0))));
  if (fold.x > 0.0) n = wornLean(n, vAt, vOwn, fold, 1.0);
  if (${side ? "n.z" : "n.y"} < 0.0) n = -n;
  vec3 soil = soiled * (0.6 + 0.8 * wornNoise(vOwn * 45.0));
  oMap = vec4(mix(vC, soil, d), clamp(vH / ${DEEP.toFixed(2)}, 0.0, 1.0));
  oForm = vec4(n.x * 0.5 + 0.5, ${side ? "n.y" : "n.z"} * 0.5 + 0.5, mix(rough, 0.95, d), 1.0);
}`,
  });
const quad = () => {
  const m = new THREE.ShaderMaterial({
    depthTest: false,
    depthWrite: false,
    glslVersion: THREE.GLSL3,
    uniforms: { map: { value: null }, form: { value: null }, px: { value: 0 }, dig: { value: 1 } },
    vertexShader: "out vec2 uvs; void main() { uvs = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }",
    // What lies lower than its surroundings gets less of the sky.
    fragmentShader: `layout(location = 0) out vec4 oMap; layout(location = 1) out vec4 oForm;
in vec2 uvs; uniform sampler2D map; uniform sampler2D form; uniform float px; uniform float dig;
void main() {
  vec4 c = texture(map, uvs);
  float shut = 0.0;
  for (int i = 0; i < 24; i++) {
    float a = float(i) * 2.39996;
    float r = (1.5 + float(i) * 1.15) * px;
    float h = texture(map, uvs + vec2(cos(a), sin(a)) * r).a;
    shut += clamp((h - c.a) * dig - r * 1.2, 0.0, 0.22);
  }
  float open = clamp(1.0 - shut / 24.0 * 7.5, 0.16, 1.0);
  oMap = vec4(c.rgb * open, c.a);
  oForm = texture(form, uvs);
}`,
  });
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute([-1, -1, 0, 3, -1, 0, -1, 3, 0], 3));
  g.setAttribute("uv", new THREE.Float32BufferAttribute([0, 0, 2, 0, 0, 2], 2));
  const mesh = new THREE.Mesh(g, m);
  mesh.frustumCulled = false;
  return { mesh, m };
};

/** Heaps objects over a tile, wrapping what hangs over an edge round to the other side, so that tiles join. */
function* heap(o: { side: boolean; span: number; count: number; seed: number; dirt: number; dusty?: boolean; kinds?: Partial<Record<LitterKind, number>>; place: (r: () => number, t: Thing, m: THREE.Matrix4, span: number) => [x: number, y: number] }): Generator<void, THREE.Scene> {
  const scene = new THREE.Scene();
  const { things } = draw(o.count, o.seed, o.kinds ?? {}, o.dirt, 1, o.dusty ? DUST : DAMP);
  const r = rng(o.seed + 7);
  const lists = new Map<LitterKind, [THREE.Matrix4, THREE.Color][]>();
  const m = new THREE.Matrix4();
  for (const [k, t] of things.entries()) {
    if (k % 500 === 0) yield;
    // The first of a kind makes its shape, in a step of its own: made together, they held a phone's page for 60 ms.
    if (!made(t.kind)) {
      litterGeometry(t.kind, 1);
      yield;
    }
    const [x, y] = o.place(r, t, m, o.span);
    const reach = litterGeometry(t.kind, 1).boundingSphere!.radius * t.size * 1.35;
    for (const i of [-1, 0, 1])
      for (const j of [-1, 0, 1]) {
        const [a, b] = [x + i * o.span, y + j * o.span];
        if (a + reach < 0 || a - reach > o.span || b + reach < 0 || b - reach > o.span) continue;
        const w = new THREE.Matrix4().makeTranslation(i * o.span, o.side ? j * o.span : 0, o.side ? 0 : j * o.span).multiply(m);
        const list = lists.get(t.kind) ?? [];
        lists.set(t.kind, list);
        list.push([w, t.colour]);
      }
  }
  for (const [kind, list] of lists) {
    // A kind a step: a kind's copies, with those over the tile's edges, run to thousands.
    yield;
    const mat = photo(o.side);
    mat.uniforms.rough!.value = KINDS[kind].rough;
    mat.uniforms.dirt!.value = o.dirt;
    if (o.dusty) mat.uniforms.soiled!.value = DUST;
    (mat.uniforms.fold!.value as THREE.Vector2).set(...(KINDS[kind].fold ?? [0, 1]));
    const im = new THREE.InstancedMesh(litterGeometry(kind, 1), mat, list.length);
    im.frustumCulled = false;
    list.forEach(([w, c], i) => {
      im.setMatrixAt(i, w);
      im.setColorAt(i, c);
    });
    scene.add(im);
  }
  return scene;
}
/** Fines and cover soil between the objects: a bumpy bed that joins at the edges of its tile. */
function* bed(scene: THREE.Scene, side: boolean, span: number, seed: number, low: number, bumps: number, colours: [string, string]): Generator<void, void> {
  const n = new Noise3(seed);
  const N = 220;
  const g = new THREE.PlaneGeometry(span, span, N, N);
  const p = g.getAttribute("position");
  const col = new Float32Array(p.count * 3);
  const [a, b, c] = [new THREE.Color(colours[0]), new THREE.Color(colours[1]), new THREE.Color()];
  // Noise read round two circles repeats at the edges.
  const loop = (u: number, v: number, f: number, k: number) => {
    const R = (f * span) / TAU;
    return n.noise(Math.cos(u * TAU) * R + k, Math.sin(u * TAU) * R + Math.cos(v * TAU) * R, Math.sin(v * TAU) * R - k);
  };
  for (let i = 0; i < p.count; i++) {
    if (i % ((N + 1) * 20) === 0) yield;
    const [u, v] = [(i % (N + 1)) / N, Math.floor(i / (N + 1)) / N];
    const h = low + bumps * (0.6 * loop(u, v, 1.1, 3) + 0.3 * loop(u, v, 4, 11) + 0.18 * loop(u, v, 11, 5));
    if (side) p.setXYZ(i, u * span, (1 - v) * span, h);
    else p.setXYZ(i, u * span, h, v * span);
    c.lerpColors(a, b, clamp01(0.5 + 0.9 * loop(u, v, 2.3, 21) + 0.35 * loop(u, v, 16, 8))).toArray(col, i * 3);
  }
  g.setAttribute("color", new THREE.BufferAttribute(col, 3));
  yield* vertexNormals(g);
  const mat = photo(side);
  mat.uniforms.rough!.value = 0.97;
  mat.uniforms.dirt!.value = 0;
  const im = new THREE.InstancedMesh(g, mat, 1);
  im.setMatrixAt(0, new THREE.Matrix4());
  im.setColorAt(0, new THREE.Color("#fff"));
  im.frustumCulled = false;
  scene.add(im);
}

function* shooting(renderer: THREE.WebGLRenderer, scene: THREE.Scene, side: boolean, span: number, px: number): Generator<void, Tile> {
  // Taken at twice the size, so that edges come out smooth.
  const target = (mips: boolean) => {
    const w = mips ? px : px * 2;
    const t = new THREE.WebGLRenderTarget(w, w, { count: 2, depthBuffer: !mips, generateMipmaps: mips, minFilter: mips ? THREE.LinearMipmapLinearFilter : THREE.LinearFilter, magFilter: THREE.LinearFilter, wrapS: THREE.RepeatWrapping, wrapT: THREE.RepeatWrapping, anisotropy: mips ? 8 : 1 });
    t.textures[0]!.colorSpace = THREE.SRGBColorSpace;
    return t;
  };
  const [raw, done] = [target(false), target(true)];
  // From above, the picture's y runs toward −z: `at` in the shaders reads it back that way.
  const cam = side ? new THREE.OrthographicCamera(0, span, span, 0, 0.1, 20) : new THREE.OrthographicCamera(0, span, 0, -span, 0.1, 20);
  if (side) cam.position.set(0, 0, 8);
  else {
    cam.position.set(0, 8, 0);
    cam.up.set(0, 0, -1);
    cam.lookAt(0, 0, 0);
  }
  const { mesh, m } = quad();
  m.uniforms.map!.value = raw.textures[0];
  m.uniforms.form!.value = raw.textures[1];
  m.uniforms.px!.value = 1 / px;
  m.uniforms.dig!.value = DEEP / span;
  const flat = new THREE.Scene();
  flat.add(mesh);
  /** Sets the renderer up for the pictures (or for drawing into each, with `draw`), and puts it back as it was. */
  const pictures = (draw: boolean) => {
    const was = { target: renderer.getRenderTarget(), auto: renderer.shadowMap.autoUpdate, xr: renderer.xr.enabled, tone: renderer.toneMapping, clear: renderer.autoClear };
    renderer.shadowMap.autoUpdate = false;
    renderer.xr.enabled = false;
    renderer.toneMapping = THREE.NoToneMapping;
    renderer.autoClear = true;
    const started: THREE.Material[] = [];
    for (const [into, what] of [[raw, scene], [done, flat]] as const) {
      renderer.setRenderTarget(into);
      if (draw) renderer.render(what, cam);
      else started.push(...renderer.compile(what, cam));
    }
    renderer.setRenderTarget(was.target);
    renderer.shadowMap.autoUpdate = was.auto;
    renderer.xr.enabled = was.xr;
    renderer.toneMapping = was.tone;
    renderer.autoClear = was.clear;
    return started;
  };
  // Its shaders are built, each for the picture it draws into, before anything is drawn with them.
  yield* shadersReady(renderer, pictures(false));
  pictures(true);
  raw.dispose();
  m.dispose();
  mesh.geometry.dispose();
  scene.traverse((x) => {
    if (!(x instanceof THREE.InstancedMesh)) return;
    (x.material as THREE.Material).dispose();
    x.dispose();
  });
  return { map: done.textures[0]!, form: done.textures[1]! };
}

const q0 = new THREE.Quaternion();
const e0 = new THREE.Euler();
const [p0, s0] = [v3(), v3()];
/** As a truck leaves it: tumbled every way, half a metre deep. */
export function* loose() {
  const scene = yield* heap({
    side: false,
    span: SURFACE,
    count: 2000,
    seed: 41,
    dirt: 0.42,
    place(r, t, m, span) {
      const [x, z] = [r() * span, r() * span];
      q0.setFromEuler(e0.set((r() - 0.5) * 1.3, r() * TAU, (r() - 0.5) * 1.3));
      m.compose(p0.set(x, 0.08 + r() ** 1.3 * 0.34, z), q0, s0.setScalar(t.size));
      return [x, z];
    },
  });
  yield* bed(scene, false, SURFACE, 5, 0.1, 0.1, ["#4a4336", "#6d614c"]);
  return scene;
}
/**
 * After the compactor: rolled flat, broken up, and pressed into its own fines. Film and paper keep it pale. In the USDA's
 * aerial photographs the open faces at Douglas County OR and at landfill 1003911 are 1.7 and 1.1 times as bright as the
 * bare soil beside them, and grayer than it.
 */
export function* tight() {
  const scene = yield* heap({
    side: false,
    span: SURFACE,
    count: 2300,
    seed: 42,
    dirt: 0.8,
    dusty: true,
    kinds: { bag: 5, torn: 22, scrap: 44, box: 1, card: 12, bottle: 4, pail: 0.4, tyre: 0.4, pallet: 0.15 },
    place(r, t, m, span) {
      const [x, z] = [r() * span, r() * span];
      const flat = KINDS[t.kind].crush * 0.55;
      q0.setFromEuler(e0.set((r() - 0.5) * 0.24, r() * TAU, (r() - 0.5) * 0.24));
      m.compose(p0.set(x, 0.05 + r() * 0.1, z), q0, s0.set(t.size * 1.1, t.size * flat, t.size * 1.1));
      return [x, z];
    },
  });
  yield* bed(scene, false, SURFACE, 6, 0.13, 0.055, ["#7a6a50", "#a59274"]);
  return scene;
}
/** A cut through old lifts: everything lies nearly level, thin, and brown with fines. */
export function* cutting() {
  const scene = yield* heap({
    side: true,
    span: CUT,
    count: 6400,
    seed: 43,
    dirt: 0.9,
    kinds: { bag: 4, torn: 26, film: 12, scrap: 60, box: 0.5, card: 14, cloth: 6, bottle: 3, can: 2, pail: 0.3, tyre: 0.15, timber: 3, pallet: 0, cushion: 0.8 },
    place(r, t, m, span) {
      const [x, y] = [r() * span, r() * span];
      const flat = KINDS[t.kind].crush * (0.35 + r() * 0.35);
      // Edge on, with a strip of each sheet turned a little toward the cut.
      q0.setFromEuler(e0.set(0.05 + r() ** 2.4 * 0.5, 0, (r() - 0.5) * 0.2, "ZXY")).multiply(q1.setFromAxisAngle(UP, r() * TAU));
      m.compose(p0.set(x, y, 0.1 + r() * 0.24 - t.size * 0.1), q0, s0.set(t.size * 0.9, t.size * flat, t.size * 0.6));
      return [x, y];
    },
  });
  yield* bed(scene, true, CUT, 7, 0.2, 0.06, ["#322b21", "#584a37"]);
  return scene;
}
const q1 = new THREE.Quaternion();

const baked = new WeakMap<THREE.WebGLRenderer, Tiles>();
/** What is photographed. Every scene on the page takes its own pictures of the same heaps. */
const heaps: Partial<Record<keyof Tiles, THREE.Scene>> = {};
function* photographing(renderer: THREE.WebGLRenderer): Generator<void, Tiles> {
  const px = Math.min(1024, renderer.capabilities.maxTextureSize);
  const t: Partial<Tiles> = {};
  for (const [name, lay, side, span] of [["loose", loose, false, SURFACE], ["tight", tight, false, SURFACE], ["cut", cutting, true, CUT]] as const) {
    const scene = (heaps[name] ??= yield* lay());
    yield;
    t[name] = yield* shooting(renderer, scene, side, span, px);
    yield;
  }
  baked.set(renderer, t as Tiles);
  // A lost context takes the pictures with it.
  renderer.domElement.addEventListener("webglcontextrestored", () => baked.delete(renderer), { once: true });
  return t as Tiles;
}
const taking = new WeakMap<THREE.WebGLRenderer, Promise<Tiles>>();
/** Takes the photographs in short steps. Until they are ready waste is plain brown; without this call the first frame waits for them. */
export function prepareWaste(renderer: THREE.WebGLRenderer): Promise<Tiles> {
  let job = taking.get(renderer);
  if (!job) taking.set(renderer, (job = slowly(photographing(renderer)).finally(() => taking.delete(renderer))));
  return job;
}

/* ---------- Materials ---------- */

const blank = (() => {
  const make = (rgba: number[]) => {
    const t = new THREE.DataTexture(new Uint8Array(rgba), 1, 1);
    t.needsUpdate = true;
    return t;
  };
  return { map: make([90, 80, 64, 60]), form: make([128, 128, 220, 255]) };
})();
type Names = { [uniform: string]: [keyof Tiles, keyof Tile] };
/** Hands a material its photographs the first time it is drawn, and again if they had to be retaken. */
function develop(m: THREE.Material, uniforms: Record<string, THREE.IUniform>, names: Names) {
  for (const [u, [, part]] of Object.entries(names)) uniforms[u] = { value: blank[part] };
  let have: Tiles | undefined;
  m.onBeforeRender = (renderer) => {
    const now = baked.get(renderer) ?? (taking.has(renderer) ? undefined : atOnce(photographing(renderer)));
    if (!now || now === have) return;
    have = now;
    for (const [u, [tile, part]] of Object.entries(names)) uniforms[u]!.value = now[tile][part];
  };
}
/** Swaps a chunk of three.js's own shader, and says so if a new version has renamed it. */
function patch(source: string, chunk: string, code: string) {
  if (!source.includes(chunk)) throw Error(`three.js no longer has ${chunk}`);
  return source.replace(chunk, code);
}

/** Noise and tile sampling, for shaders that add to these materials: `wasteNoise(p)` is 0 to 1, about 1 m across. */
export const WASTE_GLSL = `
float wasteHash(vec2 p) { p = fract(p * vec2(0.1031, 0.1137)); p += dot(p, p.yx + 33.33); return fract((p.x + p.y) * p.x); }
float wasteNoise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(wasteHash(i), wasteHash(i + vec2(1, 0)), f.x), mix(wasteHash(i + vec2(0, 1)), wasteHash(i + vec2(1, 1)), f.x), f.y);
}
/** Which of two heaps lies on top, by height, with a patch of ground favoring one of them. */
float wasteOver(float a, float b, float favor) { return smoothstep(-0.045, 0.045, b - a + (favor - 0.5) * 1.3); }
/** A tile laid twice, the second turned and shifted, in patches: no repeat to pick out. */
vec4 wasteTile(sampler2D t, vec2 at, inout float w) {
  vec2 b = mat2(0.809, 0.588, -0.588, 0.809) * at * 0.87 + 0.31;
  vec4 p = texture2D(t, at), q = texture2D(t, b);
  w = wasteOver(p.a, q.a, w);
  return mix(p, q, w);
}
vec4 wasteForm(sampler2D t, vec2 at, float w) {
  vec2 b = mat2(0.809, 0.588, -0.588, 0.809) * at * 0.87 + 0.31;
  vec4 p = texture2D(t, at), q = texture2D(t, b);
  // The second tile's slopes turn back with it.
  q.xy = (q.xy - 0.5) * mat2(0.809, 0.588, -0.588, 0.809) + 0.5;
  return mix(p, q, w);
}`;

export interface WasteOptions {
  /** Metres in one unit of the geometry. */
  metres?: number;
  /** Daily cover on top of it, 0 to 1. The peaks stay bare longest. */
  cover?: number;
  coverColour?: THREE.ColorRepresentation;
  /** Rain on it, 0 to 1. */
  wet?: number;
  /** Multiplies the color. */
  tint?: THREE.ColorRepresentation;
  /** How far the waste has moved since its picture was laid on it, in metres. */
  slide?: THREE.IUniform<THREE.Vector3>;
  /** GLSL run once the color is in `diffuseColor`, with the density in `vDensity`. */
  shade?: string;
  /** Declarations `shade` needs, and what to give them. */
  declare?: string;
  uniforms?: Record<string, THREE.IUniform>;
}
export type WasteMaterial = THREE.MeshStandardMaterial & { userData: { waste: Record<"cover" | "wet", THREE.IUniform<number>> } };
/**
 * The surface of placed waste, for a heightfield standing in x–z with y up. Its geometry may carry `density`, in kg/m³
 * (without one it is loose, 350). `userData.waste.cover.value` and `.wet.value` can change from frame to frame.
 */
export function wasteMaterial(o: WasteOptions = {}): WasteMaterial {
  const m = new THREE.MeshStandardMaterial({ roughness: 1, metalness: 0 }) as unknown as WasteMaterial;
  m.name = "waste";
  const uniforms: Record<string, THREE.IUniform> = {
    wCover: { value: o.cover ?? 0 },
    wWet: { value: o.wet ?? 0 },
    wSoil: { value: new THREE.Color(o.coverColour ?? "#8a7252") },
    wTint: { value: new THREE.Color(o.tint ?? "#fff") },
    wMetres: { value: o.metres ?? 1 },
    wSlide: o.slide ?? { value: new THREE.Vector3() },
    ...o.uniforms,
  };
  develop(m as unknown as THREE.Material, uniforms, { wLoose: ["loose", "map"], wLooseForm: ["loose", "form"], wTight: ["tight", "map"], wTightForm: ["tight", "form"] });
  m.userData.waste = { cover: uniforms.wCover as THREE.IUniform<number>, wet: uniforms.wWet as THREE.IUniform<number> };
  const key = `waste-surface:${o.shade ?? ""}`;
  m.customProgramCacheKey = () => key;
  m.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, uniforms);
    // A geometry without densities reads 0, which stands for loose.
    s.vertexShader = patch(s.vertexShader, "#include <common>", "#include <common>\nattribute float density;\nuniform float wMetres;\nuniform vec3 wSlide;\nvarying float vDensity;\nvarying vec3 vWasteAt;\nvarying vec3 vWasteN;");
    s.vertexShader = patch(s.vertexShader, "#include <begin_vertex>", "#include <begin_vertex>\nvDensity = density;\nvWasteAt = position * wMetres + wSlide;\nvWasteN = normal;");
    let f = s.fragmentShader;
    f = patch(
      f,
      "#include <common>",
      `#include <common>
uniform sampler2D wLoose; uniform sampler2D wLooseForm; uniform sampler2D wTight; uniform sampler2D wTightForm;
uniform float wCover; uniform float wWet; uniform vec3 wSoil; uniform vec3 wTint;
uniform mat3 normalMatrix;
varying float vDensity; varying vec3 vWasteAt; varying vec3 vWasteN;
${WASTE_GLSL}
${o.declare ?? ""}`,
    );
    f = patch(
      f,
      "#include <color_fragment>",
      `#include <color_fragment>
vec3 wFlat = abs(normalize(vWasteN));
// The side of a rut shows what lies behind it. Seen from above, the same picture would be drawn out down the wall.
vec2 wAt = (wFlat.y > 0.62 ? vec2(vWasteAt.x, -vWasteAt.z) : wFlat.x > wFlat.z ? vec2(vWasteAt.z, vWasteAt.y) : vec2(vWasteAt.x, vWasteAt.y)) / ${SURFACE.toFixed(1)};
float wPatch = smoothstep(0.35, 0.65, wasteNoise(vWasteAt.xz * 0.23) * 0.7 + wasteNoise(vWasteAt.xz * 0.9) * 0.3);
float wPa = wPatch, wPb = wPatch;
vec4 wA = wasteTile(wLoose, wAt, wPa), wB = wasteTile(wTight, wAt, wPb);
vec4 wFa = wasteForm(wLooseForm, wAt, wPa), wFb = wasteForm(wTightForm, wAt, wPb);
// Compaction flattens the low spots first: what stands proud keeps its shape longest.
float wPacked = smoothstep(0.0, 1.0, (max(vDensity, 350.0) - 420.0) / 380.0 * 1.5 - wA.a * 0.5 + (wasteNoise(vWasteAt.xz * 1.7) - 0.5) * 0.35);
vec4 wC = mix(wA, wB, wPacked);
vec4 wF = mix(wFa, wFb, wPacked);
// The loads differ: one is mostly brush, the next mostly bags.
wC.rgb *= 0.78 + 0.44 * wasteNoise(vWasteAt.xz * 0.31 + 7.0);
float wSpread = smoothstep(0.0, 1.0, wCover * 2.2 - wC.a * 1.7 + (wasteNoise(vWasteAt.xz * 2.6) - 0.5) * 0.5);
vec3 wEarth = wSoil * (0.72 + 0.4 * wasteNoise(vWasteAt.xz * 7.0) + 0.2 * wasteNoise(vWasteAt.xz * 29.0));
wC.rgb = mix(wC.rgb, wEarth, wSpread);
wF.xyz = mix(wF.xyz, vec3(0.5 + (wasteNoise(vWasteAt.xz * 21.0) - 0.5) * 0.24, 0.5 + (wasteNoise(vWasteAt.zx * 21.0 + 4.0) - 0.5) * 0.24, 0.97), wSpread);
wC.rgb *= mix(1.0, 0.62, wWet);
diffuseColor.rgb *= wC.rgb * wTint;
${o.shade ?? ""}`,
    );
    f = patch(f, "#include <roughnessmap_fragment>", "float roughnessFactor = roughness * mix(wF.z, wF.z * 0.42, wWet);");
    f = patch(
      f,
      "#include <normal_fragment_maps>",
      `#include <normal_fragment_maps>
vec2 wS = (wF.xy * 2.0 - 1.0);
float wUp = sqrt(max(0.06, 1.0 - dot(wS, wS)));
vec3 wG = normalize(vWasteN);
vec3 wN = normalize(vec3(wG.x / max(0.15, wG.y) + wS.x / wUp, 1.0, wG.z / max(0.15, wG.y) + wS.y / wUp));
normal = normalize(normalMatrix * wN);`,
    );
    s.fragmentShader = f;
  };
  return m;
}

export interface CutOptions {
  /** Metres in one unit of the geometry. */
  metres?: number;
  /**
   * GLSL run once the waste's own color is in `vec3 cut` and its broken-down share (0 to 1) in `float old`, with the
   * place on the cut in metres in `vec3 at`. It may change `cut`, add to `vec3 glow`, or `discard`.
   */
  shade?: string;
  /** Declarations `shade` needs, and what to give them. */
  declare?: string;
  uniforms?: Record<string, THREE.IUniform>;
  /** GLSL for the years a point has been in the ground, in place of the geometry's `age`. */
  aged?: string;
  /** The same for the vertex shader: declarations, then code after the position is known (`transformed`). */
  vertexDeclare?: string;
  vertex?: string;
  /** GLSL for the place in the waste that a point shows, metres, where that is not simply where the point now is. */
  source?: string;
}
/**
 * A cut through buried waste, for geometry standing in its own x–y plane and facing +z. The geometry may carry `age`,
 * years in the ground: paper and food go first, and what is left after thirty years is plastic in dark soil.
 */
export function cutMaterial(o: CutOptions = {}): THREE.MeshStandardMaterial {
  const m = new THREE.MeshStandardMaterial({ roughness: 1, metalness: 0, side: THREE.DoubleSide });
  m.name = "waste-cut";
  const uniforms: Record<string, THREE.IUniform> = { cMetres: { value: o.metres ?? 1 }, ...o.uniforms };
  develop(m, uniforms, { cMap: ["cut", "map"], cForm: ["cut", "form"] });
  const key = `waste-cut:${o.shade ?? ""}${o.vertex ?? ""}${o.aged ?? ""}${o.source ?? ""}`;
  m.customProgramCacheKey = () => key;
  m.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, uniforms);
    s.vertexShader = patch(s.vertexShader, "#include <common>", `#include <common>\nattribute float age;\nuniform float cMetres;\nvarying float vAge;\nvarying vec3 vCutAt;\n${o.vertexDeclare ?? ""}`);
    s.vertexShader = patch(s.vertexShader, "#include <begin_vertex>", `#include <begin_vertex>\n${o.vertex ?? ""}\nvAge = age;\nvCutAt = ${o.source ?? "transformed * cMetres"};`);
    let f = s.fragmentShader;
    f = patch(f, "#include <common>", `#include <common>\nuniform sampler2D cMap; uniform sampler2D cForm;\nuniform mat3 normalMatrix;\nvarying float vAge; varying vec3 vCutAt;\n${WASTE_GLSL}\n${o.declare ?? ""}`);
    f = patch(
      f,
      "#include <color_fragment>",
      `#include <color_fragment>
vec3 at = vCutAt;
// Lifts sag as they settle, so no layer is quite level.
vec2 cUv = (at.xy + vec2(0.0, 0.25 * sin(at.x * 0.21) + 0.5 * wasteNoise(vec2(at.x * 0.11, 3.0)))) / ${CUT.toFixed(1)};
float cPatch = smoothstep(0.3, 0.7, wasteNoise(at.xy * vec2(0.35, 1.3)));
vec2 cTwo = cUv * vec2(-0.83, 0.91) + 0.37;
vec4 cOne = texture2D(cMap, cUv), cOther = texture2D(cMap, cTwo);
cPatch = wasteOver(cOne.a, cOther.a, cPatch);
vec4 cTex = mix(cOne, cOther, cPatch);
vec4 cSlope = texture2D(cForm, cUv), cSlopeTwo = texture2D(cForm, cTwo);
cSlopeTwo.x = 1.0 - cSlopeTwo.x;
vec4 cF = mix(cSlope, cSlopeTwo, cPatch);
float old = 1.0 - exp(-max(0.0, ${o.aged ?? "vAge"}) / 14.0);
vec3 cut = cTex.rgb;
// Lenses of darker, wetter waste and paler, drier loads, metres long and a hand deep.
float cLens = wasteNoise(at.xy * vec2(0.06, 0.55)) * 0.6 + wasteNoise(at.xy * vec2(0.23, 1.9)) * 0.4;
cut *= 0.66 + 0.68 * cLens;
vec3 cGone = vec3(dot(cut, vec3(0.3, 0.55, 0.15))) * vec3(0.72, 0.62, 0.5);
cut = mix(cut, cGone, old * 0.78) * (1.0 - 0.42 * old);
vec3 glow = vec3(0.0);
${o.shade ?? ""}
diffuseColor.rgb *= cut;`,
    );
    f = patch(f, "#include <roughnessmap_fragment>", "float roughnessFactor = roughness * mix(cF.z, 0.9, old * 0.6);");
    f = patch(
      f,
      "#include <normal_fragment_maps>",
      `#include <normal_fragment_maps>
vec2 cS = cF.xy * 2.0 - 1.0;
// The undersides of things are lost in the gaps between them, which the picture already darkens.
normal = normalize(normalMatrix * vec3(cS.x * 0.9, cS.y * (cS.y < 0.0 ? 0.35 : 0.9), sqrt(max(0.3, 1.0 - dot(cS, cS)))));`,
    );
    f = patch(f, "#include <emissivemap_fragment>", "#include <emissivemap_fragment>\ntotalEmissiveRadiance += glow;");
    s.fragmentShader = f;
  };
  return m;
}
export interface Cut {
  /** Along the cut, metres. */
  from: number;
  to: number;
  top: (x: number) => number;
  bottom: (x: number) => number;
  /** Years a point has been in the ground. */
  age?: (x: number, y: number) => number;
  /** Metres between columns, and how many rows. */
  step?: number;
  rows?: number;
}
/** The strip of a cut between two curves, in the x–y plane and facing +z. */
export function cutGeometry(o: Cut): THREE.BufferGeometry {
  const nx = Math.max(1, Math.ceil((o.to - o.from) / (o.step ?? 0.5)));
  const ny = o.rows ?? 12;
  const pos = new Float32Array((nx + 1) * (ny + 1) * 3);
  const nrm = new Float32Array(pos.length);
  const age = new Float32Array((nx + 1) * (ny + 1));
  const index: number[] = [];
  for (let i = 0; i <= nx; i++) {
    const x = o.from + ((o.to - o.from) * i) / nx;
    const lo = o.bottom(x);
    const hi = Math.max(lo, o.top(x));
    for (let j = 0; j <= ny; j++) {
      const k = i * (ny + 1) + j;
      const y = lo + ((hi - lo) * j) / ny;
      pos.set([x, y, 0], k * 3);
      nrm[k * 3 + 2] = 1;
      age[k] = o.age?.(x, y) ?? 10;
      if (i < nx && j < ny) index.push(k, k + ny + 1, k + 1, k + 1, k + ny + 1, k + ny + 2);
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(pos, 3));
  g.setAttribute("normal", new THREE.BufferAttribute(nrm, 3));
  g.setAttribute("age", new THREE.BufferAttribute(age, 1));
  g.setIndex(index);
  return g;
}
export function cutFace(o: Cut & CutOptions): THREE.Mesh {
  const m = new THREE.Mesh(cutGeometry(o), cutMaterial(o));
  m.name = "waste-cut";
  m.receiveShadow = true;
  return m;
}

/* ---------- For src/studio.ts ---------- */

/** `option` is an object's name to see one of each of its forms, `kinds` for all of them in rows, or nothing for a face being worked. */
export function exhibit(option: string) {
  const all = new THREE.Group();
  if (option.includes("kinds")) {
    const litter = makeLitter(900, 3, { dirt: 0.05 });
    const seen = new Map<LitterKind, number>();
    for (let i = 0; i < litter.count; i++) {
      const k = litter.kind(i);
      const n = seen.get(k) ?? 0;
      seen.set(k, n + 1);
      if (n < 4) litter.lay(i, { x: (LITTER.indexOf(k) % 7) * 1.7 - 5.1, y: 0, z: Math.floor(LITTER.indexOf(k) / 7) * 5.6 - 4.6 + n * 1.25, yaw: n * 1.3, sink: 0, crush: n === 3 ? 1 : 0 });
    }
    litter.flush();
    all.add(litter.group);
    return { object: all, reach: 9 };
  }
  // A bank of waste with a cut end: loose on the left, rolled on the right.
  const n = new Noise3(4);
  const [w, d] = [16, 10];
  const y = (x: number, z: number) => {
    const free = 1 - smoothstep(-2, 2.5, x);
    return 2.4 + 0.5 * n.noise(x * 0.25, 0, z * 0.25) + free * (0.34 * n.noise(x * 0.9, 1, z * 0.9) + 0.16 * n.noise(x * 2.4, 2, z * 2.4)) + 0.05 * n.noise(x * 4, 3, z * 4);
  };
  const g = new THREE.PlaneGeometry(w, d, 160, 100).rotateX(-Math.PI / 2).translate(0, 0, -d / 2);
  const p = g.getAttribute("position");
  const density = new Float32Array(p.count);
  for (let i = 0; i < p.count; i++) {
    p.setY(i, y(p.getX(i), p.getZ(i)));
    density[i] = 380 + 520 * smoothstep(-2, 2.5, p.getX(i));
  }
  g.setAttribute("density", new THREE.BufferAttribute(density, 1));
  g.computeVertexNormals();
  const top = new THREE.Mesh(g, wasteMaterial({ cover: option.includes("cover") ? 0.5 : 0, wet: option.includes("wet") ? 1 : 0 }));
  top.castShadow = top.receiveShadow = true;
  all.add(top, cutFace({ from: -w / 2, to: w / 2, top: (x) => y(x, 0), bottom: () => 0, step: 0.1, rows: 24, age: (_x, h) => 40 * (1 - h / 2.6) }));
  const r = rng(9);
  const litter = makeLitter(700, 5);
  for (let i = 0; i < litter.count; i++) {
    const x = -w / 2 + 0.6 + r() ** 1.25 * (w - 1.2);
    const z = -0.5 - r() * (d - 1);
    const k = 0.12;
    const normal = v3(y(x - k, z) - y(x + k, z), 2 * k, y(x, z - k) - y(x, z + k)).normalize();
    const packed = smoothstep(-2, 2.5, x);
    litter.lay(i, { x, y: y(x, z), z, normal, yaw: r() * TAU, sink: 0.12 + 0.4 * packed * r(), crush: packed });
  }
  litter.flush();
  all.add(litter.group);
  return { object: all, reach: 11 };
}
