/** Machines redrawn for a view from a few hundred metres: one mesh for each part that moves. */
import * as THREE from "three";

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
/**
 * Merges a machine into one mesh for each moving part, colored by its own paint. Points closer together than `grain`
 * metres become one, so a bolt covers no pixel and costs none. The parts stay where they were, so the machine's own
 * `set` moves them. What is in `keep` is left as it is. `dust` is the share of the paint the site's dust covers.
 */
export function fuse(root: THREE.Object3D, moving: Set<THREE.Object3D>, grain: number, o: { keep?: Set<THREE.Object3D>; material?: THREE.Material; dust?: number } = {}) {
  const { keep, dust } = o;
  root.updateMatrixWorld(true);
  interface Part {
    pos: number[];
    nrm: number[];
    col: number[];
    at: Map<string, number[]>;
  }
  const parts = new Map<THREE.Object3D, Part>();
  const gone: THREE.Object3D[] = [];
  const [m, one, v, n] = [new THREE.Matrix4(), new THREE.Matrix4(), new THREE.Vector3(), new THREE.Vector3()];
  const nm = new THREE.Matrix3();
  const c = new THREE.Color();
  root.traverseVisible((o) => {
    if (!(o instanceof THREE.Mesh) || keep?.has(o)) return;
    gone.push(o);
    const mat = o.material as THREE.MeshPhysicalMaterial;
    if (!mat.color) return;
    let part: THREE.Object3D = o;
    while (part !== root && !moving.has(part)) part = part.parent!;
    const to: Part = parts.get(part) ?? { pos: [], nrm: [], col: [], at: new Map() };
    parts.set(part, to);
    m.copy(part.matrixWorld).invert().multiply(o.matrixWorld);
    // Seen from here, glass is a dark gloss, and paint has a film of the site's dust.
    if (mat.transparent) c.set("#1a262d");
    else c.copy(dusty(mat.color, dust));
    const g = o.geometry as THREE.BufferGeometry;
    const [p, q] = [g.getAttribute("position"), g.getAttribute("normal")];
    const count = g.index ? g.index.count : p.count;
    const copies = o instanceof THREE.InstancedMesh ? o.count : 1;
    for (let k = 0; k < copies; k++) {
      if (o instanceof THREE.InstancedMesh) o.getMatrixAt(k, one);
      const w = o instanceof THREE.InstancedMesh ? one.premultiply(m) : m;
      nm.getNormalMatrix(w);
      for (let i = 0; i < count; i += 3) {
        const ids = [0, 1, 2].map((e) => (g.index ? g.index.getX(i + e) : i + e));
        // The first point in each cell stands for all of them, so neighbors still meet.
        const spots = ids.map((id) => {
          v.fromBufferAttribute(p, id).applyMatrix4(w);
          const cell = `${Math.round(v.x / grain)},${Math.round(v.y / grain)},${Math.round(v.z / grain)}`;
          let at = to.at.get(cell);
          if (!at) to.at.set(cell, (at = [v.x, v.y, v.z]));
          return at;
        });
        if (spots[0] === spots[1] || spots[1] === spots[2] || spots[0] === spots[2]) continue;
        to.pos.push(...spots.flat());
        for (const id of ids) {
          n.fromBufferAttribute(q, id).applyMatrix3(nm).normalize();
          to.nrm.push(n.x, n.y, n.z);
          to.col.push(c.r, c.g, c.b);
        }
      }
    }
  });
  for (const o of gone) o.removeFromParent();
  for (const [part, { pos, nrm, col }] of parts) {
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
    g.setAttribute("normal", new THREE.Float32BufferAttribute(nrm, 3));
    g.setAttribute("color", new THREE.Float32BufferAttribute(col, 3));
    const mesh = new THREE.Mesh(g, o.material ?? painted());
    mesh.castShadow = mesh.receiveShadow = true;
    part.add(mesh);
  }
  return root;
}
/** A paint as it looks with a film of the site's dust on it. */
export const dusty = (paint: THREE.Color, share = 0.12) => paint.clone().lerp(new THREE.Color("#8f7a5e"), share);
let coat: THREE.MeshStandardMaterial | undefined;
const painted = () => (coat ??= new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.52, metalness: 0.08 }));
