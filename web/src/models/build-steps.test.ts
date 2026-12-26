/** Machines are put together a short step at a time, so a page building them between frames never stalls on one. */
import { expect, test } from "bun:test";
import * as THREE from "three";
import { compacting } from "./compactor";
import { blowing, flaring } from "./gasplant";
import { bake, baking } from "./kit";
import { racking, tanking } from "./leachate";
import { Solid } from "./solid";
import { rigging } from "./truck";
import { yarding } from "./yard";

/** The points each step of a build adds to its machines' parts, counted as they are drawn: one for each corner of each
 * triangle. A step's time goes mostly in making and colouring them. */
function pointsPerStep(job: Generator<void, unknown>): number[] {
  const add = Solid.prototype.add;
  let points = 0;
  Solid.prototype.add = function (this: Solid, shape, metal, place) {
    points += shape.index ? shape.index.count : shape.getAttribute("position").count;
    return add.call(this, shape, metal, place);
  };
  try {
    const per: number[] = [];
    for (;;) {
      points = 0;
      const r = job.next();
      per.push(points);
      if (r.done) return per;
    }
  } finally {
    Solid.prototype.add = add;
  }
}

test("no step of the compactor's build, insides and all, adds more than one big gear's worth of points", () => {
  const per = pointsPerStep(compacting({ insides: true, hand: -1 }));
  // The flywheel's ring gear, 118 teeth in one piece, is the largest single part: 47,616 points.
  expect(Math.max(...per)).toBeLessThanOrEqual(50_000);
  // Everything is still built: the parts' points, all told.
  expect(per.reduce((a, b) => a + b, 0)).toBeGreaterThan(1_000_000);
});

/** The points each step of a build gives any geometry as its positions. */
function madePerStep(job: Generator<void, unknown>): number[] {
  const set = THREE.BufferGeometry.prototype.setAttribute;
  let points = 0;
  THREE.BufferGeometry.prototype.setAttribute = function (this: THREE.BufferGeometry, name, attribute) {
    if (name === "position") points += attribute.count;
    return set.call(this, name, attribute);
  };
  try {
    const per: number[] = [];
    for (;;) {
      points = 0;
      const r = job.next();
      per.push(points);
      if (r.done) return per;
    }
  } finally {
    THREE.BufferGeometry.prototype.setAttribute = set;
  }
}

test("the leachate tank and loading rack Storm builds come in steps of 15,000 points at most", () => {
  // Made at once, each was a single step: 37,106 points for the tank and 33,835 for the rack.
  for (const job of [tanking({ light: true }), racking({ light: true })]) {
    const per = madePerStep(job);
    expect(Math.max(...per)).toBeLessThanOrEqual(15_000);
    expect(per.reduce((a, b) => a + b, 0)).toBeGreaterThan(30_000);
  }
});

test("the blower skid, the flare, the yard and both rigs come in steps of 70,000 points at most", () => {
  // Each merged all of a machine's parts in a step, or made a pair of twin wheels in one: the longest steps made 105,000
  // to 160,000 points.
  for (const job of [blowing(), flaring(), yarding(), rigging("walking-floor"), rigging("tanker")]) {
    const per = madePerStep(job);
    expect(Math.max(...per)).toBeLessThanOrEqual(70_000);
    expect(per.reduce((a, b) => a + b, 0)).toBeGreaterThan(200_000);
  }
}, 120_000);

/** Forty parts in two paints, each turned, moved and some of them mirrored its own way. */
function parts(seed: number) {
  const root = new THREE.Group();
  const paints = [new THREE.MeshStandardMaterial(), new THREE.MeshStandardMaterial()];
  for (let i = 0; i < 40; i++) {
    const shape = i % 3 ? new THREE.BoxGeometry(0.2 + i * 0.01, 0.3, 0.1, 2, 2, 2) : new THREE.CylinderGeometry(0.1, 0.15, 0.4, 12 + i);
    const m = new THREE.Mesh(shape, paints[i % 2]!);
    m.position.set(Math.sin(i * seed), i * 0.05, Math.cos(i + seed));
    m.rotation.set(i * 0.3 + seed, i * 0.7, seed * 0.2 - i * 0.1);
    if (i % 7 === 0) m.scale.set(-1, 1, 1);
    m.userData.wear = { mud: (i % 5) / 4 };
    root.add(m);
  }
  root.rotation.y = seed;
  return root;
}
const bytes = (a: ArrayLike<number> & { buffer: ArrayBufferLike; byteOffset: number; byteLength: number }) => Buffer.from(new Uint8Array(a.buffer, a.byteOffset, a.byteLength));

test("a merge made in steps, two at a time, is the merge made at once", () => {
  const wear = { mudTop: 1.2, mudBottom: 0, mud: 0.6, dust: 0.4 };
  const frame = new THREE.Matrix4().makeRotationX(0.4).setPosition(0, 1, 0);
  const alone = [bake(parts(1), wear), bake(parts(2), wear, frame)];
  // Two at once, a step of each in turn, as two jobs on a page share its turns.
  const jobs = [baking(parts(1), wear, undefined, 300), baking(parts(2), wear, frame, 300)];
  const together: (THREE.Group | undefined)[] = [undefined, undefined];
  const steps = [0, 0];
  while (together.some((t) => !t))
    jobs.forEach((job, i) => {
      if (together[i]) return;
      const r = job.next();
      if (r.done) together[i] = r.value;
      else steps[i]!++;
    });
  // Each stopped several times while the other went on.
  for (const n of steps) expect(n).toBeGreaterThan(5);
  alone.forEach((a, i) => {
    const b = together[i]!;
    expect(b.children.length).toBe(a.children.length);
    a.children.forEach((m, j) => {
      const [g, h] = [(m as THREE.Mesh).geometry, (b.children[j] as THREE.Mesh).geometry];
      for (const name of ["position", "normal", "uv", "wear"]) expect(bytes(h.getAttribute(name).array as Float32Array).equals(bytes(g.getAttribute(name).array as Float32Array))).toBe(true);
      expect(bytes(h.index!.array as Uint16Array).equals(bytes(g.index!.array as Uint16Array))).toBe(true);
    });
  });
  // The parts do differ, so the comparison can tell merges apart.
  const [one, two] = [alone[0]!.children[0] as THREE.Mesh, alone[1]!.children[0] as THREE.Mesh];
  expect(bytes(one.geometry.getAttribute("normal").array as Float32Array).equals(bytes(two.geometry.getAttribute("normal").array as Float32Array))).toBe(false);
});
