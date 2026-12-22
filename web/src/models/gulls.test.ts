import { expect, test } from "bun:test";
import * as THREE from "three";
import { GLIDE, STAND, STANDING_HEIGHT, STRIDE, folded, makeFlock, makeGull, step } from "./gulls";

/** Every vertex of a bird as drawn, feathers included, in its group's frame. */
function points(root: THREE.Object3D, only?: string): THREE.Vector3[] {
  const out: THREE.Vector3[] = [];
  root.updateMatrixWorld(true);
  const m = new THREE.Matrix4();
  root.traverse((o) => {
    if (!(o instanceof THREE.Mesh) || (only && o.name !== only)) return;
    const pos = o.geometry.getAttribute("position");
    if (!(o instanceof THREE.InstancedMesh)) {
      for (let i = 0; i < pos.count; i++) out.push(new THREE.Vector3().fromBufferAttribute(pos, i).applyMatrix4(o.matrixWorld));
      return;
    }
    const size = o.geometry.getAttribute("aSize") as THREE.InstancedBufferAttribute | undefined;
    const form = o.geometry.getAttribute("aForm") as THREE.InstancedBufferAttribute | undefined;
    for (let k = 0; k < o.count; k++) {
      o.getMatrixAt(k, m);
      m.premultiply(o.matrixWorld);
      for (let i = 0; i < pos.count; i++) {
        const p = new THREE.Vector3().fromBufferAttribute(pos, i);
        // The same placing the shader does, along the shaft.
        if (size && form) p.set(p.x * size.getX(k), (form.getY(k) - form.getX(k)) * 0.5 * p.x * p.x * size.getX(k), 0);
        out.push(p.applyMatrix4(m));
      }
    }
  });
  return out;
}
const span = (p: THREE.Vector3[], k: "x" | "y" | "z") => Math.max(...p.map((v) => v[k])) - Math.min(...p.map((v) => v[k]));

test("a gliding bird has a ring-billed gull's span and length", () => {
  const p = points(makeGull({ ...GLIDE, droop: 0, elevation: 0, flex: 0 }).group);
  console.log("span", span(p, "x").toFixed(3), "length", span(p, "z").toFixed(3));
  expect(span(p, "x")).toBeGreaterThan(1.05);
  expect(span(p, "x")).toBeLessThan(1.17);
  expect(span(p, "z")).toBeGreaterThan(0.43);
  expect(span(p, "z")).toBeLessThan(0.54);
});

test("folding draws the wings in to the body, steadily, until the wingtips reach the end of the tail", () => {
  let last = Infinity;
  for (let f = 0; f <= 1.001; f += 0.1) {
    const p = points(makeGull({ ...GLIDE, ...folded(f) }).group, "feathers");
    const w = span(p, "x");
    expect(w).toBeLessThan(last + 1e-6);
    last = w;
  }
  expect(last).toBeLessThan(0.17);
  // Flight feathers are the first feather mesh: the wings' first, then the tail's twelve.
  const { group } = makeGull(STAND);
  group.updateMatrixWorld(true);
  let quills: THREE.InstancedMesh | undefined;
  group.traverse((o) => {
    if (o.name === "feathers") quills ??= o as THREE.InstancedMesh;
  });
  const size = quills!.geometry.getAttribute("aSize") as THREE.InstancedBufferAttribute;
  const m = new THREE.Matrix4();
  const tip = (i: number) => {
    quills!.getMatrixAt(i, m);
    return new THREE.Vector3(size.getX(i), 0, 0).applyMatrix4(m).z;
  };
  const all = Array.from({ length: quills!.count }, (_, i) => tip(i));
  const [wings, tail] = [Math.min(...all.slice(0, -12)), Math.min(...all.slice(-12))];
  console.log("folded width", last.toFixed(3), "wingtips behind the tail by", (tail - wings).toFixed(3));
  expect(wings).toBeLessThan(tail);
});

test("the skin faces outward everywhere", () => {
  // Signed volume of a closed surface is positive when its triangles face out.
  let [total, against] = [0, 0];
  for (const pose of [GLIDE, STAND]) {
    const { group } = makeGull(pose);
    group.traverse((o) => {
      if (!(o instanceof THREE.Mesh) || o instanceof THREE.InstancedMesh) return;
      const pos = o.geometry.getAttribute("position");
      const index = o.geometry.index!;
      const [a, b, c] = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()];
      let v = 0;
      for (let i = 0; i < index.count; i += 3) {
        a.fromBufferAttribute(pos, index.getX(i));
        b.fromBufferAttribute(pos, index.getX(i + 1));
        c.fromBufferAttribute(pos, index.getX(i + 2));
        v += a.dot(b.clone().cross(c)) / 6;
        // The stored normals agree with the way the triangle faces.
        const face = b.clone().sub(a).cross(c.clone().sub(a));
        const n = new THREE.Vector3().fromBufferAttribute(o.geometry.getAttribute("normal"), index.getX(i));
        total++;
        if (face.dot(n) < 0) against++;
      }
      expect(v).toBeGreaterThan(0);
    });
  }
  expect(against / total).toBeLessThan(0.03);
});

test("a planted foot stays where it is while the bird walks on", () => {
  for (const which of [0, 1] as const)
    for (const stride of [0.5, 1]) {
      let planted = 0;
      for (let d = 0; d < STRIDE * 2; d += 0.002) {
        const [f0, up0] = step(d, stride, which);
        const [f1, up1] = step(d + 0.001, stride, which);
        if (up0 > 0 || up1 > 0) continue;
        planted++;
        expect(Math.abs(d + 0.001 + f1 - (d + f0))).toBeLessThan(1e-9);
      }
      expect(planted).toBeGreaterThan(80);
    }
  // One foot is always down.
  for (let d = 0; d < STRIDE; d += 0.001) expect(Math.min(step(d, 1, 0)[1], step(d, 1, 1)[1])).toBe(0);
});

test("a standing bird's feet are on the ground, not in it", () => {
  for (const walked of [0, 0.03, 0.07, 0.11, 0.16]) {
    const p = points(makeGull({ ...STAND, walked, stride: 1 }).group);
    const low = Math.min(...p.map((v) => v.y)) + STANDING_HEIGHT;
    expect(Math.abs(low), `walked ${walked}: lowest point ${low}`).toBeLessThan(0.003);
  }
});

test("forty birds are laid out well inside a frame", () => {
  const flock = makeFlock(40);
  const lay = (t: number) => {
    for (let i = 0; i < 40; i++) flock.set(i, { x: i, y: 5, z: 0, yaw: t }, { elevation: 0.5 * Math.sin(t + i), wrist: 2.4 });
    flock.flush();
  };
  for (let k = 0; k < 60; k++) lay(k / 10);
  const t = performance.now();
  for (let k = 0; k < 60; k++) lay(k / 10);
  const ms = (performance.now() - t) / 60;
  console.log("flock of 40:", ms.toFixed(2), "ms a frame,", flock.group.children.length, "draw calls");
  expect(flock.group.children.length).toBe(3);
  expect(ms).toBeLessThan(8);
});
