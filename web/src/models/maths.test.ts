/** Finding what is near a place, among points kept by square; smooth normals on bare arrays. */
import { expect, test } from "bun:test";
import * as THREE from "three";
import { nearby, rng, smoothNormals } from "./maths";

test("smoothNormals() gives three's computeVertexNormals to the bit", () => {
  const roll = rng(9);
  // A rough grid, as Storm's cell is, with its squares split into two groups in a shuffled order as the open face does.
  const n = 40;
  const points = new Float32Array((n + 1) ** 2 * 3);
  for (let j = 0; j <= n; j++)
    for (let i = 0; i <= n; i++) points.set([(i - n / 2) * 3.1 + roll(), roll() * 20 - 4, (j - n / 2) * 3.1 - roll()], (j * (n + 1) + i) * 3);
  const faces = new Uint32Array(n * n * 6);
  let [front, back] = [0, faces.length];
  for (let j = 0; j < n; j++)
    for (let i = 0; i < n; i++) {
      const a = j * (n + 1) + i;
      const two = [a, a + n + 1, a + 1, a + 1, a + n + 1, a + n + 2];
      if (roll() < 0.4) faces.set(two, (back -= 6));
      else faces.set(two, (front += 6) - 6);
    }
  // One flat corner, whose normal three leaves at zero length and so does not scale.
  points.set([0, 0, 0, 0, 0, 0, 0, 0, 0], 0);
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(points, 3));
  g.setIndex(new THREE.BufferAttribute(faces, 1));
  g.computeVertexNormals();
  const theirs = g.getAttribute("normal").array as Float32Array;
  // Written over old normals, as on every rebuild.
  const mine = new Float32Array(points.length).fill(7);
  smoothNormals(points, faces, mine);
  expect(mine.length).toBe(theirs.length);
  let same = 0;
  for (let i = 0; i < mine.length; i++) if (Object.is(mine[i], theirs[i])) same++;
  expect(same).toBe(mine.length);
});

test("nearby() decides who is within reach just as looking at every point does", () => {
  const roll = rng(5);
  let near = 0;
  let checked = 0;
  for (let road = 0; road < 40; road++) {
    // A winding road across a 576 m square, a point every few metres, as Storm's haul road is.
    const pts: [number, number][] = [];
    let [x, z, heading] = [(roll() - 0.5) * 500, (roll() - 0.5) * 500, roll() * 6.3];
    for (let i = 0; i < 40 + Math.floor(roll() * 300); i++) {
      heading += (roll() - 0.5) * 0.4;
      [x, z] = [x + Math.cos(heading) * 3.5, z + Math.sin(heading) * 3.5];
      pts.push([x, z]);
    }
    const kept = nearby(pts, 16);
    for (let k = 0; k < 400; k++) {
      const reach = 4 + roll() * 12;
      let [px, pz] = [(roll() - 0.5) * 576, (roll() - 0.5) * 576];
      // Half the places are by the road, some at just the reach from one of its points, on a square's edge or off it.
      if (k % 2) {
        const [a, b] = pts[Math.floor(roll() * pts.length)]!;
        const turn = roll() * 6.3;
        const off = k % 6 === 1 ? reach : roll() * reach * 1.5;
        [px, pz] = [a + Math.cos(turn) * off, b + Math.sin(turn) * off];
        if (k % 10 === 3) px = Math.round(px / 16) * 16;
      }
      const every = Math.min(...pts.map(([a, b]) => (a - px) ** 2 + (b - pz) ** 2));
      const found = kept.nearest(px, pz, reach);
      // Within reach, the nearest is the same number to the bit; beyond it, both say so.
      if (every < reach ** 2) near++;
      expect(found < reach ** 2).toBe(every < reach ** 2);
      expect(found > reach ** 2).toBe(every > reach ** 2);
      if (every <= (reach + 1) ** 2) expect(found).toBe(every);
      checked++;
    }
  }
  expect(checked).toBe(16_000);
  // The places by the road really were near it, often enough for the check to mean something.
  expect(near).toBeGreaterThan(3_000);
});

test("nearby() with no points finds nothing near", () => {
  expect(nearby([]).nearest(3, -4, 10)).toBe(Infinity);
});
