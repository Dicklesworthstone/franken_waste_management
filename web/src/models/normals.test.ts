import { expect, test } from "bun:test";
import * as THREE from "three";
import { Noise3, vertexNormals } from "./kit";

/** Runs a step-at-a-time job to its end, and says how many steps it took. */
const run = (job: Generator<void, void>) => {
  let steps = 1;
  while (!job.next().done) steps++;
  return steps;
};
const same = (a: THREE.BufferGeometry, b: THREE.BufferGeometry) => {
  const [x, y] = [a.getAttribute("normal").array as Float32Array, b.getAttribute("normal").array as Float32Array];
  expect(x.length).toBe(y.length);
  // Bit for bit: the same float32 values, compared as integers so that a -0 or a NaN can't hide a difference.
  expect(Buffer.from(new Uint32Array(x.buffer, x.byteOffset, x.length).buffer).equals(Buffer.from(new Uint32Array(y.buffer, y.byteOffset, y.length).buffer))).toBe(true);
};
function bumpy(n = 60) {
  const g = new THREE.PlaneGeometry(8, 8, n, n);
  const p = g.getAttribute("position");
  const noise = new Noise3(5);
  for (let i = 0; i < p.count; i++) p.setXYZ(i, p.getX(i), 0.1 + 0.3 * noise.noise(p.getX(i), p.getY(i), 0.5), p.getY(i));
  return g;
}

test("normals made a step at a time are three.js's, bit for bit, on a bumpy grid", () => {
  const [a, b] = [bumpy(), bumpy()];
  a.computeVertexNormals();
  expect(run(vertexNormals(b, 500))).toBeGreaterThan(10);
  same(a, b);
  // Marked for upload as three.js marks them.
  const version = (g: THREE.BufferGeometry) => (g.getAttribute("normal") as THREE.BufferAttribute).version;
  expect(version(b)).toBe(version(a));
  expect(version(b)).toBeGreaterThan(0);
});

test("and on loose triangles, on a corner named twice, and where there were no normals", () => {
  const loose = () => {
    const g = new THREE.IcosahedronGeometry(2, 3);
    const p = g.getAttribute("position");
    for (let i = 0; i < p.count; i++) p.setXYZ(i, p.getX(i) * (1 + 0.1 * Math.sin(i)), p.getY(i), p.getZ(i) * (1 + 0.07 * Math.cos(i * 3)));
    g.deleteAttribute("normal");
    return g;
  };
  const [a, b] = [loose(), loose()];
  expect(a.index).toBeNull();
  a.computeVertexNormals();
  run(vertexNormals(b, 37));
  same(a, b);

  const twice = () => {
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.BufferAttribute(new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0, 1, 1, 0.3, 0.2, 0.7, 1]), 3));
    g.setIndex([0, 1, 2, 1, 3, 2, 2, 2, 4, 0, 4, 1]);
    return g;
  };
  const [c, d] = [twice(), twice()];
  c.computeVertexNormals();
  run(vertexNormals(d, 1));
  same(c, d);
});

test("the comparison does tell normals apart", () => {
  const [a, b] = [bumpy(20), bumpy(20)];
  const p = b.getAttribute("position");
  p.setY(200, p.getY(200) + 1e-3);
  a.computeVertexNormals();
  run(vertexNormals(b));
  expect(() => same(a, b)).toThrow();
});
