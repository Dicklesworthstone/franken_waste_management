/** The compactor is put together a short step at a time, so a page building it between frames never stalls on it. */
import { expect, test } from "bun:test";
import { compacting } from "./compactor";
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
