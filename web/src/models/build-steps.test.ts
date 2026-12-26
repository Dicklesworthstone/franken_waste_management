/** Machines are put together a short step at a time, so a page building them between frames never stalls on one. */
import { expect, test } from "bun:test";
import * as THREE from "three";
import { compacting } from "./compactor";
import { racking, tanking } from "./leachate";
import { Solid } from "./solid";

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
