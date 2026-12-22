/** Machines redrawn for a view from a few hundred metres: one mesh for each part that moves. */
import * as THREE from "three";
import { atOnce } from "./slowly";

/** The parts of a machine that a change of pose moves, if they are big enough to see from here. */
export function movers(root: THREE.Object3D, change: () => void, least: number) {
  const before = new Map<THREE.Object3D, THREE.Matrix4>();
  root.updateMatrixWorld(true);
  root.traverse((o) => void before.set(o, o.matrix.clone()));
  change();
  root.updateMatrixWorld(true);
  const found = new Set<THREE.Object3D>();
  root.traverse((o) => {
    if (before.get(o)?.equals(o.matrix) !== false) return;
    if (new THREE.Box3().setFromObject(o).getBoundingSphere(new THREE.Sphere()).radius > least) found.add(o);
  });
  return found;
}

interface Merging {
  /** Left as they are. */
  keep?: Set<THREE.Object3D>;
  material?: THREE.Material;
  /** Share of the paint that the site's dust covers. */
  dust?: number;
}
/**
 * Merges a machine into one mesh for each moving part, colored by its own paint. Points closer together than `grain`
 * metres become one, so a bolt covers no pixel and costs none. The parts stay where they were, so the machine's own
 * `set` moves them.
 */
export const fuse = (root: THREE.Object3D, moving: Set<THREE.Object3D>, grain: number, o: Merging = {}) => atOnce(fusing(root, moving, grain, o));
/** The same in short steps. Nothing may move or draw the machine until they are done. */
export function* fusing(root: THREE.Object3D, moving: Set<THREE.Object3D>, grain: number, { keep, material, dust }: Merging = {}): Generator<void, THREE.Object3D> {
  root.updateMatrixWorld(true);
  interface Part {
    pos: number[];
    nrm: number[];
    col: number[];
    /** For each cell of the grid, where the point that stands for it is in `spots`. */
    at: Map<number, number>;
    spots: number[];
  }
  const parts = new Map<THREE.Object3D, Part>();
  const meshes: THREE.Mesh[] = [];
  root.traverseVisible((o) => {
    if (o instanceof THREE.Mesh && !keep?.has(o)) meshes.push(o);
  });
  const [m, one, v, n] = [new THREE.Matrix4(), new THREE.Matrix4(), new THREE.Vector3(), new THREE.Vector3()];
  const nm = new THREE.Matrix3();
  const c = new THREE.Color();
  const [ids, own] = [[0, 0, 0], [0, 0, 0]];
  // A cell's number holds 17 bits for each axis, which a double keeps exactly: two kilometres at three centimetres.
  const cell = (x: number) => Math.round(x / grain) + 65536;
  for (const o of meshes) {
    yield;
    const mat = o.material as THREE.MeshPhysicalMaterial;
    if (!mat.color) continue;
    let part: THREE.Object3D = o;
    while (part !== root && !moving.has(part)) part = part.parent!;
    const to: Part = parts.get(part) ?? { pos: [], nrm: [], col: [], at: new Map(), spots: [] };
    parts.set(part, to);
    m.copy(part.matrixWorld).invert().multiply(o.matrixWorld);
    // Seen from here, glass is a dark gloss, and paint has a film of the site's dust.
    if (mat.transparent) c.set("#1a262d");
    // Bare metal shows the ground and the shaded sky as much as the sun, so as a paint it is darker than its own color.
    else c.copy(dusty(mat.color, dust)).multiplyScalar(1 - 0.5 * (mat.metalness ?? 0));
    const g = o.geometry as THREE.BufferGeometry;
    const [p, q] = [g.getAttribute("position"), g.getAttribute("normal")];
    const count = g.index ? g.index.count : p.count;
    const copies = o instanceof THREE.InstancedMesh ? o.count : 1;
    for (let k = 0; k < copies; k++) {
      if (o instanceof THREE.InstancedMesh) o.getMatrixAt(k, one);
      const w = o instanceof THREE.InstancedMesh ? one.premultiply(m) : m;
      nm.getNormalMatrix(w);
      for (let i = 0; i < count; i += 3) {
        for (let e = 0; e < 3; e++) {
          const id = (ids[e] = g.index ? g.index.getX(i + e) : i + e);
          v.fromBufferAttribute(p, id).applyMatrix4(w);
          const key = (cell(v.x) * 131072 + cell(v.y)) * 131072 + cell(v.z);
          // The first point in each cell stands for all of them, so neighbors still meet.
          let at = to.at.get(key);
          if (at === undefined) {
            to.at.set(key, (at = to.spots.length));
            to.spots.push(v.x, v.y, v.z);
          }
          own[e] = at;
        }
        if (own[0] === own[1] || own[1] === own[2] || own[0] === own[2]) continue;
        for (let e = 0; e < 3; e++) {
          const at = own[e]!;
          to.pos.push(to.spots[at]!, to.spots[at + 1]!, to.spots[at + 2]!);
          n.fromBufferAttribute(q, ids[e]!).applyMatrix3(nm).normalize();
          to.nrm.push(n.x, n.y, n.z);
          to.col.push(c.r, c.g, c.b);
        }
      }
    }
  }
  for (const o of meshes) o.removeFromParent();
  for (const [part, { pos, nrm, col }] of parts) {
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
    g.setAttribute("normal", new THREE.Float32BufferAttribute(nrm, 3));
    g.setAttribute("color", new THREE.Float32BufferAttribute(col, 3));
    const mesh = new THREE.Mesh(g, material ?? painted());
    mesh.castShadow = mesh.receiveShadow = true;
    part.add(mesh);
  }
  return root;
}
/** A paint as it looks with a film of the site's dust on it. */
export const dusty = (paint: THREE.Color, share = 0.12) => paint.clone().lerp(new THREE.Color("#8f7a5e"), share);
let coat: THREE.MeshStandardMaterial | undefined;
const painted = () => (coat ??= new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.52, metalness: 0.08 }));
