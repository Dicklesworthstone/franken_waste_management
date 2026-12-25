/**
 * Builds the inside of a machine: many machined shapes, each in its own metal, merged into one mesh for each thing that
 * moves. Shapes are drawn about z, the way gears are; `at` lays them anywhere else. Metres and radians.
 */
import * as THREE from "three";
import { mergeGeometries } from "three/addons/utils/BufferGeometryUtils.js";

export type XY = [x: number, y: number];
const TAU = Math.PI * 2;

/** Bare metals and castings, as [colour, metalness, roughness]. */
export const METAL = {
  ground: ["#d3d8db", 1, 0.2],
  steel: ["#a6adb2", 1, 0.36],
  dark: ["#6a7075", 0.95, 0.42],
  alloy: ["#cfd1cf", 0.95, 0.45],
  bronze: ["#c1914b", 1, 0.32],
  iron: ["#5b6165", 0.55, 0.62],
  /** Castings wear a coat of paint, and the faces they were sawn through show red, as on a training cutaway. */
  casting: ["#41525c", 0.2, 0.55],
  cut: ["#c63a22", 0.05, 0.6],
  hot: ["#7a4a36", 0.55, 0.7],
  lining: ["#3d352c", 0.1, 0.9],
  spring: ["#3f7f9c", 0.55, 0.4],
  black: ["#1b1c1d", 0.2, 0.6],
  brassy: ["#d8b45c", 1, 0.3],
} as const satisfies Record<string, readonly [string, number, number]>;
export type Metal = keyof typeof METAL;

let shared: THREE.MeshStandardMaterial | undefined;
/** One material for every part: each point carries its own colour, metalness and roughness. */
export function metals(): THREE.MeshStandardMaterial {
  if (shared) return shared;
  shared = new THREE.MeshStandardMaterial({ vertexColors: true, metalness: 1, roughness: 1, side: THREE.DoubleSide, envMapIntensity: 1.25 });
  shared.onBeforeCompile = (s) => {
    s.vertexShader = s.vertexShader
      .replace("#include <common>", "#include <common>\nattribute vec2 finish;\nvarying vec2 vFinish;")
      .replace("#include <begin_vertex>", "#include <begin_vertex>\nvFinish = finish;");
    s.fragmentShader = s.fragmentShader
      .replace("#include <common>", "#include <common>\nvarying vec2 vFinish;")
      .replace("#include <roughnessmap_fragment>", "#include <roughnessmap_fragment>\nroughnessFactor = vFinish.y;")
      .replace("#include <metalnessmap_fragment>", "#include <metalnessmap_fragment>\nmetalnessFactor = vFinish.x;");
  };
  shared.customProgramCacheKey = () => "solid-metals";
  return shared;
}

const colour = new THREE.Color();
const euler = new THREE.Euler();
/** Moves a shape: a place, then turns about x, y and z. */
export const at = (x = 0, y = 0, z = 0, rx = 0, ry = 0, rz = 0) =>
  new THREE.Matrix4().makeRotationFromEuler(euler.set(rx, ry, rz)).setPosition(x, y, z);

export class Solid {
  private readonly parts: THREE.BufferGeometry[] = [];
  /** Where the shapes that follow stand. */
  frame = new THREE.Matrix4();

  add(shape: THREE.BufferGeometry, metal: Metal, place?: THREE.Matrix4): this {
    const g = shape.index ? shape.toNonIndexed() : shape.clone();
    if (!g.getAttribute("normal")) g.computeVertexNormals();
    for (const name of Object.keys(g.attributes)) if (name !== "position" && name !== "normal") g.deleteAttribute(name);
    g.clearGroups();
    if (place) g.applyMatrix4(place);
    g.applyMatrix4(this.frame);
    const n = g.getAttribute("position").count;
    const [hex, shine, rough] = METAL[metal];
    colour.set(hex);
    const [c, f] = [new Float32Array(n * 3), new Float32Array(n * 2)];
    const [r, gr, b] = [colour.r, colour.g, colour.b];
    for (let i = 0; i < n; i++) {
      c[i * 3] = r;
      c[i * 3 + 1] = gr;
      c[i * 3 + 2] = b;
      f[i * 2] = shine;
      f[i * 2 + 1] = rough;
    }
    g.setAttribute("color", new THREE.BufferAttribute(c, 3));
    g.setAttribute("finish", new THREE.BufferAttribute(f, 2));
    this.parts.push(g);
    return this;
  }
  build(): THREE.BufferGeometry {
    const g = mergeGeometries(this.parts);
    for (const p of this.parts) p.dispose();
    return g;
  }
  mesh(parent?: THREE.Object3D): THREE.Mesh {
    const m = new THREE.Mesh(this.build(), metals());
    m.castShadow = m.receiveShadow = true;
    parent?.add(m);
    return m;
  }
}

/** Copies of one part that each move on their own, drawn together. */
export function copies(shape: THREE.BufferGeometry, n: number, parent: THREE.Object3D): THREE.InstancedMesh {
  const m = new THREE.InstancedMesh(shape, metals(), n);
  m.frustumCulled = false;
  m.castShadow = m.receiveShadow = true;
  parent.add(m);
  return m;
}

/** A solid bar about z from `z0` to `z1`, with its ends chamfered. */
export function rod(z0: number, z1: number, r: number, seg = 32, chamfer = Math.min(0.003, r * 0.2)): THREE.BufferGeometry {
  return turned([[0, z0], [r - chamfer, z0], [r, z0 + chamfer], [r, z1 - chamfer], [r - chamfer, z1], [0, z1]], seg);
}
/** A tube or washer about z. */
export const ring = (z0: number, z1: number, inner: number, outer: number, seg = 40, from = 0, length = TAU) =>
  turned([[inner, z0], [outer, z0], [outer, z1], [inner, z1], [inner, z0]], seg, from, length);

/** Turns a profile of [radius, z] about z, all the way round or from the angle `from` for `length`. Edges stay sharp. */
export function turned(profile: XY[], seg = 40, from = 0, length = TAU): THREE.BufferGeometry {
  const pos: number[] = [];
  const nrm: number[] = [];
  const n = Math.max(2, Math.round((seg * length) / TAU));
  for (let k = 0; k + 1 < profile.length; k++) {
    const [[r0, z0], [r1, z1]] = [profile[k]!, profile[k + 1]!];
    const len = Math.hypot(r1 - r0, z1 - z0);
    if (len < 1e-7) continue;
    const [nr, nz] = [(z1 - z0) / len, (r0 - r1) / len];
    for (let i = 0; i < n; i++) {
      const [a, b] = [from + (length * i) / n, from + (length * (i + 1)) / n];
      const [ca, sa, cb, sb] = [Math.cos(a), Math.sin(a), Math.cos(b), Math.sin(b)];
      const p = [[r0 * ca, r0 * sa, z0], [r0 * cb, r0 * sb, z0], [r1 * cb, r1 * sb, z1], [r1 * ca, r1 * sa, z1]] as const;
      const q = [[nr * ca, nr * sa, nz], [nr * cb, nr * sb, nz], [nr * cb, nr * sb, nz], [nr * ca, nr * sa, nz]] as const;
      for (const j of [0, 1, 2, 0, 2, 3]) {
        pos.push(...p[j]!);
        nrm.push(...q[j]!);
      }
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute("normal", new THREE.Float32BufferAttribute(nrm, 3));
  return g;
}
/** The two sawn faces that close a partly turned casting. The profile must be a closed loop of [radius, z]. */
export function sawn(profile: XY[], from: number, length: number): THREE.BufferGeometry {
  const face = new THREE.ShapeGeometry(new THREE.Shape(profile.map(([r, z]) => new THREE.Vector2(r, z)))).toNonIndexed();
  const lay = (a: number) => face.clone().applyMatrix4(new THREE.Matrix4().makeBasis(new THREE.Vector3(Math.cos(a), Math.sin(a), 0), new THREE.Vector3(0, 0, 1), new THREE.Vector3(Math.sin(a), -Math.cos(a), 0)));
  return mergeGeometries([lay(from), lay(from + length)].map((g) => (g.deleteAttribute("uv"), g)));
}

/** An outline in x and y, extruded from `z0` to `z1`. */
export function slab(outline: XY[], z0: number, z1: number, holes: XY[][] = [], bevel = 0): THREE.BufferGeometry {
  const shape = new THREE.Shape(outline.map(([x, y]) => new THREE.Vector2(x, y)));
  for (const h of holes) shape.holes.push(new THREE.Path(h.map(([x, y]) => new THREE.Vector2(x, y))));
  const g = new THREE.ExtrudeGeometry(shape, {
    depth: z1 - z0 - 2 * bevel,
    bevelEnabled: bevel > 0,
    bevelThickness: bevel,
    bevelSize: bevel,
    bevelOffset: -bevel,
    bevelSegments: 1,
  });
  return g.translate(0, 0, z0 + bevel);
}
export const block = (w: number, h: number, d: number) => new THREE.BoxGeometry(w, h, d);
export function circle(r: number, n = 32, x = 0, y = 0): XY[] {
  return Array.from({ length: n }, (_, i): XY => [x + r * Math.cos((i / n) * TAU), y + r * Math.sin((i / n) * TAU)]);
}
export function arc(r: number, from: number, to: number, n = 16, x = 0, y = 0): XY[] {
  return Array.from({ length: n + 1 }, (_, i): XY => {
    const a = from + ((to - from) * i) / n;
    return [x + r * Math.cos(a), y + r * Math.sin(a)];
  });
}
/** A wall of thickness `t` along a line of points, grown to the left of its direction. */
export function wall(line: XY[], t: number): XY[] {
  const off = line.map((p, i): XY => {
    const [a, b] = [line[Math.max(0, i - 1)]!, line[Math.min(line.length - 1, i + 1)]!];
    const d = Math.hypot(b[0] - a[0], b[1] - a[1]);
    return [p[0] - ((b[1] - a[1]) / d) * t, p[1] + ((b[0] - a[0]) / d) * t];
  });
  return [...line, ...off.reverse()];
}
/** A pipe through points, smoothed. */
export function pipe(points: [number, number, number][], r: number, seg = points.length * 8, round = 14): THREE.BufferGeometry {
  return new THREE.TubeGeometry(new THREE.CatmullRomCurve3(points.map((p) => new THREE.Vector3(...p)), false, "centripetal"), seg, r, round);
}
/** A coil spring standing on y, `h` tall. */
export function coil(r: number, wire: number, h: number, turns: number): THREE.BufferGeometry {
  class Helix extends THREE.Curve<THREE.Vector3> {
    constructor() {
      super();
    }
    override getPoint(t: number, to = new THREE.Vector3()) {
      return to.set(r * Math.cos(t * turns * TAU), h * t, r * Math.sin(t * turns * TAU));
    }
  }
  return new THREE.TubeGeometry(new Helix(), Math.round(turns * 12), wire, 5);
}
/** The outer outline of a set of circles, as a belt round them would run. */
export function belt(circles: [x: number, y: number, r: number][]): XY[] {
  const all = circles.flatMap(([x, y, r]) => circle(r, 48, x, y)).sort((p, q) => p[0] - q[0] || p[1] - q[1]);
  const turn = (o: XY, a: XY, b: XY) => (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
  const half = (points: XY[]) => {
    const h: XY[] = [];
    for (const p of points) {
      while (h.length > 1 && turn(h.at(-2)!, h.at(-1)!, p) <= 0) h.pop();
      h.push(p);
    }
    return h.slice(0, -1);
  };
  return [...half(all), ...half([...all].reverse())];
}
/** The part of a convex outline left of `x`, open where it was cut: from the top cut round to the bottom one. */
export function leftOf(outline: XY[], x: number): XY[] {
  const out: XY[] = [];
  const n = outline.length;
  const first = outline.findIndex((p, i) => p[0] >= x && outline[(i + 1) % n]![0] < x);
  const cross = (a: XY, b: XY): XY => [x, a[1] + ((b[1] - a[1]) * (x - a[0])) / (b[0] - a[0])];
  for (let k = 0; k < n; k++) {
    const [a, b] = [outline[(first + k) % n]!, outline[(first + k + 1) % n]!];
    if (k === 0) out.push(cross(a, b));
    else out.push(a);
    if (k > 0 && b[0] >= x) {
      out.push(cross(a, b));
      break;
    }
  }
  return out;
}
