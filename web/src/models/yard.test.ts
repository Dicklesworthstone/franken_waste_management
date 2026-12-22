/** The yard's lane is driven here the way a tractor pulls a trailer, and must be one a real rig could drive. */
import { expect, test } from "bun:test";
import * as THREE from "three";
import { shapeOf, YARD } from "./landfill-ground";
import { RACK, TANK } from "./leachate";
import { TANKER } from "./trailer";
import { TRACTOR } from "./truck";
import { FENCE, LANE, makeFence, makeYard, PULL, tankerWay } from "./yard";

const turn = (to: number, from: number) => Math.atan2(Math.sin(to - from), Math.cos(to - from));

/** Pulls a trailer along the tractor's line, its wheels free only to roll. */
function driven() {
  const { line, stop } = tankerWay();
  const curve = new THREE.CatmullRomCurve3(line.map(([x, z]) => new THREE.Vector3(x, 0, z)), false, "centripetal");
  curve.arcLengthDivisions = line.length * 3;
  const spots = curve.getSpacedPoints(Math.ceil(curve.getLength() / 0.1));
  const yaw = (i: number) => Math.atan2(spots[Math.min(spots.length - 1, i + 1)]!.x - spots[Math.max(0, i - 1)]!.x, spots[Math.min(spots.length - 1, i + 1)]!.z - spots[Math.max(0, i - 1)]!.z);
  let tail = yaw(0);
  return {
    stop,
    rig: spots.map((p, i) => {
      if (i) tail += (p.distanceTo(spots[i - 1]!) / PULL) * Math.sin(turn(yaw(i), tail));
      return { x: p.x, z: p.z, yaw: yaw(i), tail };
    }),
  };
}
const { rig, stop } = driven();

/** A spot on the tractor or the trailer: metres ahead of the tractor's place or the kingpin, and to one side. */
const onTractor = (r: (typeof rig)[number], ahead: number, aside: number) => ({ x: r.x + Math.sin(r.yaw) * ahead + Math.cos(r.yaw) * aside, z: r.z + Math.cos(r.yaw) * ahead - Math.sin(r.yaw) * aside });
const onTrailer = (r: (typeof rig)[number], ahead: number, aside: number) => {
  const k = onTractor(r, TRACTOR.kingpinZ, 0);
  return { x: k.x + Math.sin(r.tail) * ahead + Math.cos(r.tail) * aside, z: k.z + Math.cos(r.tail) * ahead - Math.sin(r.tail) * aside };
};

test("the trailer's axles follow the lane they were laid out for", () => {
  let worst = 0;
  for (const r of rig.filter((_, i) => i % 10 === 0)) {
    const at = onTrailer(r, TANKER.tandem, 0);
    worst = Math.max(worst, Math.min(...LANE.map((p) => Math.hypot(p.x - at.x, p.z - at.z))));
  }
  // The tractor's place is 0.3 m behind the kingpin, which is all that parts the two in a bend.
  expect(worst).toBeLessThan(0.3);
});

test("the trailer stands straight in the lane with its hatch under the loading arm", () => {
  const there = rig.reduce((a, b) => (Math.hypot(b.x - stop[0], b.z - stop[1]) < Math.hypot(a.x - stop[0], a.z - stop[1]) ? b : a));
  expect(Math.abs(there.tail)).toBeLessThan(0.01);
  // The tractor may still have a degree or two of the bend in it.
  expect(Math.abs(turn(there.tail, there.yaw))).toBeLessThan(0.05);
  const { hatch } = makeYard({ light: true, fence: false });
  const at = onTrailer(there, TANKER.manway, 0);
  expect(Math.hypot(at.x - hatch.x, at.z - hatch.z)).toBeLessThan(0.06);
  expect(hatch.y).toBeCloseTo(RACK.hatch, 2);
});

test("nothing the rig sweeps touches the tank's wall, the rack, the fence or the edge of the stone", () => {
  const wall = TANK.containment.half + TANK.containment.thick;
  const { hatch } = makeYard({ light: true, fence: false });
  // The frame and its roof posts, the stairs at one end of it, and the pipe and bollards past the other.
  const [cx, cz] = [hatch.x - RACK.lane, hatch.z + 1.02];
  const parts = [[cx - 1.4, cx + 0.8, cz - 1.8, cz + 1.8], [cx - 0.75, cx + 0.15, cz - 5.95, cz - 1.8], [cx - 1.4, cx - 0.25, cz + 1.8, cz + 4.45]] as const;
  let [tank, rack, fence, edge] = [Infinity, Infinity, Infinity, Infinity];
  /** Metres from a rectangle, 0 inside it. */
  const off = (p: { x: number; z: number }, x0: number, x1: number, z0: number, z1: number) => Math.hypot(Math.max(x0 - p.x, 0, p.x - x1), Math.max(z0 - p.z, 0, p.z - z1));
  let bend = 0;
  for (const r of rig) {
    bend = Math.max(bend, Math.abs(turn(r.yaw, r.tail)));
    const points = [];
    for (const s of [-1.3, 0, 1.3]) {
      for (let a = -2; a <= 6.2; a += 0.8) points.push(onTractor(r, a, s));
      for (let a = TANKER.front - TANKER.barrel - 0.4; a <= TANKER.front; a += 0.8) points.push(onTrailer(r, a, s));
    }
    for (const p of points) {
      tank = Math.min(tank, off(p, YARD.tank.x - wall, YARD.tank.x + wall, YARD.tank.z - wall, YARD.tank.z + wall));
      for (const box of parts) rack = Math.min(rack, off(p, ...box));
      fence = Math.min(fence, off(p, YARD.fence.x[0], YARD.fence.x[1], YARD.fence.z[0], YARD.fence.z[1]));
      edge = Math.min(edge, YARD.x[1] - p.x);
    }
  }
  expect(tank).toBeGreaterThan(1.2);
  expect(rack).toBeGreaterThan(0.4);
  expect(fence).toBeGreaterThan(1.2);
  expect(edge).toBeGreaterThan(0.5);
  // Past a right angle a trailer jackknifes; drivers keep well short of it.
  expect((bend * 180) / Math.PI).toBeLessThan(65);
});

test("the yard is level under everything that stands on it", () => {
  for (const site of [{ area: 60_000, volume: 700_000 }, { area: 400_000, volume: 12e6 }, { area: 2_000_000, volume: 90e6 }]) {
    const s = shapeOf(site);
    const h = s.final(YARD.tank.x, YARD.tank.z);
    for (const [x, z] of [[YARD.fence.x[0], YARD.fence.z[0]], [YARD.fence.x[1], YARD.fence.z[1]], [YARD.tank.x - 9, YARD.tank.z - 9], [YARD.tank.x + 9, YARD.tank.z + 9], [stop[0], stop[1]], [55, 68]] as const) expect(Math.abs(s.final(x, z) - h)).toBeLessThan(0.02);
  }
});

test("the fence keeps to the spacing of ASTM F567 and closes round the plot", () => {
  const { posts } = makeFence(YARD.fence);
  // Every post but those of the gate has a neighbor on each side no more than 10 ft off.
  const apart = posts.map((p) => posts.filter((q) => q !== p).map((q) => Math.hypot(p.x - q.x, p.z - q.z)).sort((a, b) => a - b));
  const single = apart.filter((d) => d[1]! > FENCE.apart + 1e-6);
  expect(single.length).toBe(2);
  expect(Math.max(...apart.map((d) => d[0]!))).toBeLessThanOrEqual(FENCE.apart + 1e-6);
});
