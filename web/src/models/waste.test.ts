import { expect, test } from "bun:test";
import * as THREE from "three";
import { stats } from "./kit";
import { cutFace, cutGeometry, cutting, LITTER, litterGeometry, litterShaping, loose, makeLitter, tight, wasteMaterial } from "./waste";

const size = (kind: (typeof LITTER)[number]) => {
  const v = new THREE.Vector3();
  litterGeometry(kind).boundingBox!.getSize(v);
  return [v.x, v.y, v.z].sort((a, b) => b - a) as [number, number, number];
};

test("the objects are the size of the real ones", () => {
  const [tyre, , tread] = size("tyre");
  expect(tyre).toBeCloseTo(0.624, 2); // 24.6 in
  expect(tread).toBeCloseTo(0.2, 2);
  const [long, wide, high] = size("pallet");
  // 48 by 40 in. A deck board knocked askew by up to 0.025 rad sticks out that much of its half length at each end.
  expect(long).toBeGreaterThanOrEqual(1.2189);
  expect(long).toBeLessThanOrEqual(1.219 + 2 * 0.508 * 0.025 + 1e-3);
  expect(wide).toBeCloseTo(1.016, 1);
  expect(high).toBeLessThan(0.15);
  expect(size("can")[0]).toBeCloseTo(0.122, 1);
  expect(size("bottle")[0]).toBeCloseTo(0.33, 1);
  const [bag] = size("bag");
  expect(bag).toBeGreaterThan(0.5);
  expect(bag).toBeLessThan(0.9);
});

test("every object lies on the ground, whole and with finite normals", () => {
  for (const kind of LITTER) {
    const g = litterGeometry(kind);
    expect(g.boundingBox!.min.y).toBeGreaterThan(-0.09);
    for (const name of ["position", "normal", "color"]) for (const v of g.getAttribute(name).array) expect(Number.isFinite(v)).toBe(true);
  }
});

test("litter is repeatable, placed where it is told, and hidden until then", () => {
  const [a, b, c] = [makeLitter(400, 7), makeLitter(400, 7), makeLitter(400, 8)];
  const kinds = (l: typeof a) => Array.from({ length: l.count }, (_, i) => l.kind(i)).join();
  expect(kinds(a)).toBe(kinds(b));
  expect(kinds(a)).not.toBe(kinds(c));
  // Mostly bags, paper, card and film, as the sorting studies find.
  const share = (k: string) => kinds(a).split(",").filter((x) => x === k).length / a.count;
  expect(share("scrap") + share("bag") + share("torn") + share("film") + share("card")).toBeGreaterThan(0.6);
  const mesh = (l: typeof a, k: string) => l.group.getObjectByName(k) as THREE.InstancedMesh;
  const m = new THREE.Matrix4();
  mesh(a, "bag").getMatrixAt(0, m);
  expect(m.determinant()).toBe(0);
  const first = Array.from({ length: a.count }, (_, i) => a.kind(i)).indexOf("bag");
  a.set(first, new THREE.Matrix4().makeTranslation(3, 2, -5));
  mesh(a, "bag").getMatrixAt(0, m);
  expect([m.elements[12], m.elements[13], m.elements[14]]).toEqual([3, 2, -5]);
  expect(m.determinant()).toBeGreaterThan(0.2);
  // Rolled flat, it is lower and a little wider.
  const height = (crush: number) => {
    a.lay(first, { x: 0, y: 0, z: 0, sink: 0, crush });
    mesh(a, "bag").getMatrixAt(0, m);
    return new THREE.Vector3().setFromMatrixScale(m);
  };
  const [loose, flat] = [height(0), height(1)];
  expect(flat.y / loose.y).toBeCloseTo(0.24, 5);
  expect(flat.x).toBeGreaterThan(loose.x);
  expect(stats(makeLitter(3000, 1).group).drawCalls).toBeLessThanOrEqual(LITTER.length);
});

test("a cut runs between its two curves and carries its age", () => {
  const top = (x: number) => 5 + Math.sin(x);
  const g = cutGeometry({ from: -4, to: 6, top, bottom: (x) => x / 10, step: 0.25, rows: 8, age: (_x, y) => 30 - 5 * y });
  const [p, age] = [g.getAttribute("position"), g.getAttribute("age")];
  let area = 0;
  for (let i = 0; i < g.index!.count; i += 3) {
    const [a, b, c] = [0, 1, 2].map((k) => new THREE.Vector3().fromBufferAttribute(p, g.index!.getX(i + k))) as [THREE.Vector3, THREE.Vector3, THREE.Vector3];
    const z = b.sub(a).cross(c.sub(a)).z;
    expect(z).toBeGreaterThan(0);
    area += z / 2;
  }
  // The integral of top minus bottom, by hand.
  expect(area).toBeCloseTo(50 + Math.cos(-4) - Math.cos(6) - (36 - 16) / 20, 1);
  for (let i = 0; i < p.count; i++) expect(age.getX(i)).toBeCloseTo(30 - 5 * p.getY(i), 3);
  expect(cutFace({ from: 0, to: 1, top: () => 1, bottom: () => 0 }).material).toBeInstanceOf(THREE.MeshStandardMaterial);
});

test("the shaders find every piece of three.js they build on", () => {
  for (const m of [wasteMaterial(), cutFace({ from: 0, to: 1, top: () => 1, bottom: () => 0 }).material as THREE.Material, ...makeLitter(300, 2).group.children.map((c) => (c as THREE.Mesh).material as THREE.Material)]) {
    const s = { uniforms: {}, vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader };
    m.onBeforeCompile(s as unknown as THREE.WebGLProgramParametersWithUniforms, undefined as unknown as THREE.WebGLRenderer);
    expect(s.fragmentShader).not.toBe(THREE.ShaderLib.standard.fragmentShader);
  }
});

test("each heap the page photographs lays its copies a kind of thing a step", () => {
  // All of a heap's copies, thousands, were set in its last step.
  let set = 0;
  const at = THREE.InstancedMesh.prototype.setMatrixAt;
  THREE.InstancedMesh.prototype.setMatrixAt = function (this: THREE.InstancedMesh, i, m) {
    set++;
    return at.call(this, i, m);
  };
  try {
    for (const heap of [loose(), tight(), cutting()]) {
      const per: number[] = [];
      for (;;) {
        set = 0;
        const r = heap.next();
        per.push(set);
        if (r.done) break;
      }
      const all = per.reduce((a, b) => a + b, 0);
      expect(all).toBeGreaterThan(5000);
      expect(Math.max(...per)).toBeLessThan(all * 0.4);
    }
  } finally {
    THREE.InstancedMesh.prototype.setMatrixAt = at;
  }
}, 60_000);

test("litter's shapes made ahead, a kind a step, leave makeLitter none to make", () => {
  // The working face's mix, at grains no other test draws with, so that nothing is made before.
  const kinds = { scrap: 6, bottle: 0, can: 0, bag: 26, box: 14, card: 16, torn: 16, film: 8, pallet: 2.5, cushion: 3, timber: 6, tyre: 2 };
  let made = 0;
  const set = THREE.BufferGeometry.prototype.setAttribute;
  THREE.BufferGeometry.prototype.setAttribute = function (this: THREE.BufferGeometry, ...a: Parameters<typeof set>) {
    made++;
    return set.apply(this, a);
  };
  try {
    const job = litterShaping(12, { grain: 0.055, kinds });
    let steps = 0;
    while (!job.next().done) steps++;
    expect(steps).toBeGreaterThanOrEqual(10);
    made = 0;
    makeLitter(240, 12, { grain: 0.055, kinds }).dispose();
    expect(made).toBe(0);
    // A grain not made ahead is made there, as before.
    makeLitter(240, 12, { grain: 0.045, kinds }).dispose();
    expect(made).toBeGreaterThan(0);
  } finally {
    THREE.BufferGeometry.prototype.setAttribute = set;
  }
});
