import { expect, test } from "bun:test";
import * as THREE from "three";
import { type Lod, type Placement, SPECIES, type Species, makeForest, makeTree, makeTurf, shaping, swayMode, treePhysics } from "./trees";

const all = Object.keys(SPECIES) as Species[];
const triangles = (o: THREE.Object3D) => {
  let [draws, n] = [0, 0];
  o.traverse((m) => {
    if (!(m instanceof THREE.InstancedMesh) || !m.visible) return;
    draws++;
    n += (m.geometry.index!.count / 3) * m.count;
  });
  return { draws, n };
};

for (const species of all)
  test(`${species} keeps its triangle budget at each level of detail`, () => {
    const limit: Record<Lod, [number, number]> = { near: [20_000, 62_000], mid: [3_000, 10_000], far: [300, 1_250] };
    for (const lod of ["near", "mid", "far"] as Lod[]) {
      const tree = makeTree(species, { lod });
      const parts = tree.group.children.map((m) => (m as THREE.InstancedMesh).geometry.index!.count / 3);
      console.log(species, lod, "wood", parts[0], "leaf", parts[1]);
      const { n } = triangles(tree.group);
      expect(n).toBeGreaterThan(limit[lod][0]);
      expect(n).toBeLessThan(limit[lod][1]);
    }
  }, 60_000);

test("every level of detail fills the same outline", () => {
  for (const species of all) {
    const box = (lod: Lod) => {
      const b = new THREE.Box3();
      for (const m of makeTree(species, { lod }).group.children) {
        const g = (m as THREE.InstancedMesh).geometry;
        g.computeBoundingBox();
        b.union(g.boundingBox!);
      }
      return b;
    };
    const near = box("near");
    const size = near.getSize(new THREE.Vector3());
    // The species' stated size, to within a spray or two.
    expect(near.max.y).toBeGreaterThan(SPECIES[species].height * 0.93);
    expect(near.max.y).toBeLessThan(SPECIES[species].height * 1.08);
    expect(Math.max(size.x, size.z)).toBeGreaterThan(SPECIES[species].crown * 1.6);
    expect(Math.max(size.x, size.z)).toBeLessThan(SPECIES[species].crown * 2.7);
    for (const lod of ["mid", "far"] as Lod[]) {
      const other = box(lod).getSize(new THREE.Vector3());
      for (const k of ["x", "y", "z"] as const) expect(Math.abs(other[k] / size[k] - 1), `${species} ${lod} ${k}`).toBeLessThan(0.14);
    }
  }
}, 60_000);

test("a stand of 400 trees stays under 40 draw calls, and every tree keeps its own sway when it changes detail", () => {
  const kinds: Species[] = ["loblolly", "sweetgum", "whiteoak"];
  const spots = Array.from({ length: 400 }, (_, i): Placement => ({ species: kinds[i % 3]!, x: (i % 20) * 8, z: Math.floor(i / 20) * 8 }));
  const forest = makeForest(spots);
  for (let i = 0; i < 400; i++) forest.sway(i, i / 100, -i / 200);
  for (const eye of [new THREE.Vector3(80, 3, 60), new THREE.Vector3(-30, 5, 0), new THREE.Vector3(900, 40, 900)]) {
    forest.look(eye);
    expect(triangles(forest.group).draws).toBeLessThan(40);
    // Read the sway back from the instance that stands where each tree was placed.
    const seen = new Map<string, number>();
    const m = new THREE.Matrix4();
    for (const mesh of forest.group.children as THREE.InstancedMesh[])
      for (let k = 0; k < mesh.count; k++) {
        mesh.getMatrixAt(k, m);
        seen.set(`${m.elements[12]},${m.elements[14]}`, mesh.geometry.getAttribute("aSway").getX(k));
      }
    expect(seen.size).toBe(400);
    spots.forEach((p, i) => expect(seen.get(`${p.x},${p.z}`)).toBeCloseTo(i / 100, 5));
  }
});

test("sway frequency of an untapered, crownless stem is the textbook cantilever's", () => {
  // f = (1.8751² / 2π) √(EI / μL⁴) for a uniform fixed-free beam.
  // Stiff enough that its own weight hardly tells, as in the textbook.
  const p = { ...treePhysics("loblolly"), taper: 0, baseRadius: 0.2, height: 20, crownMass: 0, crownBase: 5, modulus: 1e12, density: 900 };
  const exact = ((1.8751 ** 2 / (2 * Math.PI)) * Math.sqrt((1e12 * 0.2 ** 2) / 4 / 900)) / 20 ** 2;
  const { hertz, shape } = swayMode(p);
  expect(Math.abs(hertz / exact - 1)).toBeLessThan(0.005);
  // Its mode at half height is 0.3395 of the tip's.
  const half = shape[0] / 4 + shape[1] / 8 + shape[2] / 16;
  expect(Math.abs(half - 0.3395)).toBeLessThan(0.01);
});

test("computed sway frequencies fall on the measured regression for conifers", () => {
  // Moore and Maguire (2004), 602 trees, as quoted in Forests 11(9) 915: dbh in cm, height in m.
  const measured = (dbh: number, h: number, pine: boolean) => 0.0948 + (3.4317 - (pine ? 0.7765 : 0)) * ((dbh * 100) / h ** 2);
  const sizes: [Species, number, number][] = [
    ["loblolly", 12, 0.17], ["loblolly", 16, 0.24], ["loblolly", 23, 0.42], ["loblolly", 32, 0.6], ["redcedar", 7, 0.15], ["redcedar", 11, 0.32], ["redcedar", 14, 0.4],
  ];
  for (const [species, height, dbh] of sizes) {
    const { hertz } = swayMode(treePhysics(species, { height, dbh }));
    expect(Math.abs(hertz / measured(dbh, height, species === "loblolly") - 1), `${species} ${height} m`).toBeLessThan(0.08);
  }
  // Every conifer at its species' own size, except four that this regression does not fit: pinyon sways 1.50 times as fast
  // as it says, gray pine 1.22 times, western hemlock 0.76 times and pond cypress 0.64 times.
  const apart: Species[] = ["pinyon", "graypine", "westernhemlock", "pondcypress"];
  for (const species of all.filter((k) => SPECIES[k].conifer && !apart.includes(k))) {
    const s = SPECIES[species];
    const { hertz } = swayMode(treePhysics(species));
    expect(Math.abs(hertz / measured(s.dbh, s.height, s.habit.kind === "pine") - 1), species).toBeLessThan(0.15);
  }
});

test("a taller tree of the same girth sways more slowly", () => {
  for (const species of all) {
    const s = SPECIES[species];
    const f = (height: number) => swayMode(treePhysics(species, { height, dbh: s.dbh })).hertz;
    console.log(species, f(s.height).toFixed(3), "Hz");
    expect(f(s.height * 1.3)).toBeLessThan(f(s.height));
  }
});

test("a tree that was drawn from afar keeps its color, its turn and its width up close", () => {
  const s = SPECIES.sugarmaple;
  const forest = makeForest([{ species: "sugarmaple", x: 3, z: 4, height: s.height * 0.9, crown: s.crown * 0.8, yaw: 1.2, color: [0.7, 0.9, 0.5] }], { variants: 1, seed: 4, lod: "far" });
  const drawn = forest.group.children.filter((m): m is THREE.InstancedMesh => m instanceof THREE.InstancedMesh && m.count > 0);
  expect(drawn.length).toBeGreaterThan(0);
  const [m, at, q, size] = [new THREE.Matrix4(), new THREE.Vector3(), new THREE.Quaternion(), new THREE.Vector3()];
  for (const mesh of drawn) {
    mesh.getMatrixAt(0, m);
    m.decompose(at, q, size);
    expect(size.x).toBeCloseTo(0.8, 5);
    expect(size.y).toBeCloseTo(0.9, 5);
    expect(2 * Math.acos(q.w)).toBeCloseTo(1.2, 5);
  }
  // The leaves take the color, and the bark keeps its own.
  const c = new THREE.Color();
  const colors = drawn.map((mesh) => {
    mesh.getColorAt(0, c);
    return [c.r, c.g, c.b].map((v) => Math.round(v * 1000) / 1000);
  });
  expect(colors).toEqual([[1, 1, 1], [0.7, 0.9, 0.5]]);
  forest.dispose();
});

test("tinted turf takes the color of the ground under it, and stays off bare ground", () => {
  const field = new THREE.Color(0.09, 0.15, 0.05);
  const { mesh } = makeTurf([-20, -20, 20, 20], { density: 4, blades: 7, wide: 3.4, height: 0.4, ground: (x) => x / 10, tint: (x) => (x > 0 ? field : undefined) });
  expect(mesh.count).toBeGreaterThan(1500);
  const [at, tuft, mean] = [new THREE.Matrix4(), new THREE.Color(), new THREE.Color(0, 0, 0)];
  for (let i = 0; i < mesh.count; i++) {
    mesh.getMatrixAt(i, at);
    const [x, y] = [at.elements[12]!, at.elements[13]!];
    expect(x).toBeGreaterThan(0);
    expect(y).toBeCloseTo(x / 10 - 0.01, 4);
    mesh.getColorAt(i, tuft);
    mean.add(tuft.multiplyScalar(1 / mesh.count));
  }
  for (const k of ["r", "g", "b"] as const) expect(Math.abs(mean[k] / field[k] - 1), k).toBeLessThan(0.2);
});

test("every species' tree grows a little at a time, so a page that grows a forest between frames never stops for one", () => {
  for (const species of all) {
    let steps = 0;
    const grow = shaping(species, 404, "far");
    while (!grow.next().done) steps++;
    // A whorl, a tier or a few hundred sprays a step. Grown in one step each, its branches held a phone for up to 400 ms.
    expect(steps, species).toBeGreaterThanOrEqual(30);
  }
});
