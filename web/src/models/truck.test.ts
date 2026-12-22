import { describe, expect, setDefaultTimeout, test } from "bun:test";
import * as THREE from "three";
import { stats } from "./kit";
import { FLOOR, LOAD, TRACTOR, TRAILER, ackermann, heaped, makeRig, type Rig, type RigKind } from "./truck";

const kinds: RigKind[] = ["bobtail", "walking-floor", "tanker"];
/** Rigs take a moment to build, so the tests share them. */
const built = new Map<string, Rig>();
const rigOf = (kind: RigKind, detail: "full" | "light" = "full") => {
  const key = `${kind} ${detail}`;
  if (!built.has(key)) built.set(key, makeRig(kind, undefined, detail));
  return built.get(key)!;
};
setDefaultTimeout(60_000);
/** The box round everything that is drawn, vertex by vertex, without the pieces of the load. */
const bounds = (o: THREE.Object3D) => {
  o.updateMatrixWorld(true);
  const box = new THREE.Box3();
  const p = new THREE.Vector3();
  o.traverseVisible((m) => {
    if (!(m instanceof THREE.Mesh) || m instanceof THREE.InstancedMesh) return;
    const pos = m.geometry.getAttribute("position");
    for (let i = 0; i < pos.count; i++) box.expandByPoint(p.fromBufferAttribute(pos, i).applyMatrix4(m.matrixWorld));
  });
  return box;
};

describe("rigs", () => {
  test("stand on the ground, inside US road limits", () => {
    for (const kind of kinds)
      for (const detail of ["full", "light"] as const) {
        const rig = rigOf(kind, detail);
        rig.set({ tarp: 1 });
        const box = bounds(rig.trailer ?? rig.group);
        // 102 in wide and 13 ft 6 in high; the tarp's hem and tube are not counted in the width, and stand under 3 in proud.
        expect(box.max.x - box.min.x).toBeLessThan(rig.trailer ? 2.59 + 0.12 : 3);
        expect(box.max.y).toBeLessThan(kind === "bobtail" ? 4.115 : kind === "tanker" ? 4.115 : 4.13);
        expect(Math.abs(box.min.y)).toBeLessThan(0.03);
      }
  });

  test("the light rigs stay under 12,000 triangles, loaded", () => {
    for (const kind of kinds) {
      const rig = rigOf(kind, "light");
      rig.setLoad(heaped());
      expect(stats(rig.group).triangles).toBeLessThan(12_000);
    }
  });

  test("the steer wheels' axes meet on the line of the drive axles", () => {
    for (const steer of [-0.6, -0.2, 0.05, 0.3, 0.65]) {
      const [left, right] = ackermann(steer);
      // Left is +x and the kingpins stand at ±0.9. Each wheel's axis crosses the tandem's line at the turning centre.
      const centre = TRACTOR.wheelbase / Math.tan(steer);
      expect(0.9 + TRACTOR.wheelbase / Math.tan(left)).toBeCloseTo(centre, 6);
      expect(-0.9 + TRACTOR.wheelbase / Math.tan(right)).toBeCloseTo(centre, 6);
      // The wheel on the inside of the bend turns further.
      expect(Math.abs(steer > 0 ? left : right)).toBeGreaterThan(Math.abs(steer > 0 ? right : left));
    }
  });

  test("each cylinder drives eight slats by exactly its own stroke, and stops at the ends", () => {
    const rig = rigOf("walking-floor");
    const at = (floor: [number, number, number]) => {
      rig.set({ floor });
      return rig.trailer!.children.map((c) => c.position.z);
    };
    const zero = at([0, 0, 0]);
    const some = at([0.05, 0.12, 0.2]).map((z, i) => z - zero[i]!);
    expect(some.filter((d) => d !== 0).map((d) => Number(d.toFixed(9)))).toEqual([0.05, 0.12, 0.2]);
    expect(at([-1, 0.3, 0.1]).map((z, i) => z - zero[i]!).filter((d) => d !== 0)).toEqual([FLOOR.stroke, 0.1]);
  });

  test("the cross-drives never touch each other or the drive frame, wherever the cylinders stand", () => {
    // Every solid part of the drive as its own box, read back from the baked triangles of each moving group.
    const rig = rigOf("walking-floor");
    rig.set({ floor: [0, 0, 0] });
    rig.group.updateMatrixWorld(true);
    const parts = (o: THREE.Object3D, within?: THREE.Box3): THREE.Box3[] => {
      const out: THREE.Box3[] = [];
      o.traverse((m) => {
        if (!(m instanceof THREE.Mesh)) return;
        const g = m.geometry as THREE.BufferGeometry;
        const [pos, index] = [g.getAttribute("position"), g.getIndex()!];
        // Union-find over welded corners splits the merged mesh into its parts.
        const key = new Map<string, number>();
        const id = Array.from({ length: pos.count }, (_, i) => {
          const k = `${pos.getX(i).toFixed(5)},${pos.getY(i).toFixed(5)},${pos.getZ(i).toFixed(5)}`;
          if (!key.has(k)) key.set(k, i);
          return key.get(k)!;
        });
        const up = Array.from({ length: pos.count }, (_, i) => i);
        const root = (i: number): number => {
          while (up[i] !== i) i = up[i] = up[up[i]!]!;
          return i;
        };
        for (let i = 0; i < index.count; i += 3) {
          const [a, b, c] = [0, 1, 2].map((k) => root(id[index.getX(i + k)]!)) as [number, number, number];
          up[b] = a;
          up[root(c)] = root(a);
        }
        const boxes = new Map<number, THREE.Box3>();
        const p = new THREE.Vector3();
        for (let i = 0; i < pos.count; i++) {
          const r = root(id[i]!);
          if (!boxes.has(r)) boxes.set(r, new THREE.Box3());
          p.fromBufferAttribute(pos, i);
          if (!within || within.containsPoint(p)) boxes.get(r)!.expandByPoint(p);
        }
        out.push(...[...boxes.values()].filter((b) => !b.isEmpty()));
      });
      return out;
    };
    const groups = rig.trailer!.children;
    const before = groups.map((c) => c.position.z);
    rig.set({ floor: [0.1, 0.1, 0.1] });
    const moving = groups.filter((c, i) => c.position.z !== before[i]);
    rig.set({ floor: [0, 0, 0] });
    expect(moving.length).toBe(3);
    const solid = moving.map((g) => parts(g));
    // The drive's fixed half: frame, rails, valve and pipes, as far as they lie in the bay under the slats.
    const bay = new THREE.Box3(new THREE.Vector3(-1.2, 1.0, FLOOR.driveZ - 0.95), new THREE.Vector3(1.2, 1.32, FLOOR.driveZ + 0.8));
    const fixed = parts(groups[0]!, bay);
    expect(fixed.length).toBeGreaterThan(20);
    const hit = (a: THREE.Box3, b: THREE.Box3, shift: number) =>
      a.min.x < b.max.x - 1e-4 && b.min.x < a.max.x - 1e-4 && a.min.y < b.max.y - 1e-4 && b.min.y < a.max.y - 1e-4 && a.min.z + shift < b.max.z - 1e-4 && b.min.z < a.max.z + shift - 1e-4;
    const clash = (a: THREE.Box3[], b: THREE.Box3[], shifts: number[]) => shifts.some((d) => a.some((p) => b.some((q) => hit(p, q, d))));
    const relative = Array.from({ length: 21 }, (_, i) => (i / 10 - 1) * FLOOR.stroke);
    for (const [i, j] of [[0, 1], [0, 2], [1, 2]] as const) expect(clash(solid[i]!, solid[j]!, relative)).toBe(false);
    // Only the wide cross tubes can reach the fixed parts; the rods run through their bearings by design.
    const tubes = solid.map((g) => g.filter((b) => b.max.x - b.min.x > 1.5));
    for (const t of tubes) {
      expect(t.length).toBe(1);
      expect(fixed.filter((f) => clash(t, [f], [0, 0.05, 0.1, 0.15, 0.2])).map((f) => [f.min.toArray(), f.max.toArray()])).toEqual([]);
    }
  });

  test("the barn doors fold back outside the walls", () => {
    for (const detail of ["full", "light"] as const) {
      const rig = rigOf("walking-floor", detail);
      const children = rig.trailer!.children;
      rig.set({ doors: 0 });
      const shut = children.map((c) => c.rotation.y);
      rig.set({ doors: 1, hitch: 0 });
      const doors = children.filter((c, i) => c.rotation.y !== shut[i]);
      expect(doors.length).toBe(2);
      for (const d of doors) {
        const box = bounds(d);
        // The posts' outer faces stand 9 mm inside the bottom rail, which is the full 102 in.
        expect(Math.min(Math.abs(box.min.x), Math.abs(box.max.x))).toBeGreaterThan(TRAILER.width / 2 - 0.009);
      }
      rig.set({ doors: 0 });
    }
  });

  test("the load follows the heights it is given and leaves the walls alone", () => {
    const rig = rigOf("walking-floor");
    const half = heaped().map((h, i) => (Math.floor(i / LOAD.nx) < LOAD.nz / 2 ? h : 0));
    rig.setLoad(half, 3);
    const inner = TRAILER.innerW / 2 + 0.03;
    const box = new THREE.Box3();
    const [m, p] = [new THREE.Matrix4(), new THREE.Vector3()];
    let tall = 0;
    rig.trailer!.traverse((o) => {
      if (!(o instanceof THREE.InstancedMesh)) return;
      const pos = o.geometry.getAttribute("position");
      for (let i = 0; i < o.count; i++) {
        o.getMatrixAt(i, m);
        for (let v = 0; v < pos.count; v++) box.expandByPoint(p.fromBufferAttribute(pos, v).applyMatrix4(m));
        p.set(0, 0, 0).applyMatrix4(m);
        if (p.z > (LOAD.z0 + LOAD.z1) / 2 + 1 && p.y > TRAILER.floorY + 0.3) tall++;
      }
    });
    expect(tall).toBe(0);
    expect(box.max.x).toBeLessThan(inner);
    expect(box.min.x).toBeGreaterThan(-inner);
    expect(box.max.y).toBeLessThan(TRAILER.railY + 0.08);
  });
});
