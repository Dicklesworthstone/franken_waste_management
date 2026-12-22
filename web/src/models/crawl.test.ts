import { expect, test } from "bun:test";
import { COMPACTOR, type Compactor, type CompactorPose } from "./compactor";
import { crawl, Crawl, type Fold, rows, settle } from "./crawl";
import type { Pose } from "./driving";
import * as THREE from "three";

const { axleZ: ARM, trackX, tipR } = COMPACTOR;
/** Where the wheels stand, rear left, rear right, front left, front right, and which way each rolls. */
const wheels = (p: { x: number; z: number; yaw: number; steer: number }) =>
  [[-1, 1], [-1, -1], [1, 1], [1, -1]].map(([end, side]) => {
    const yaw = p.yaw + (end! * p.steer) / 2;
    return { yaw, x: p.x + end! * ARM * Math.sin(yaw) + side! * trackX * Math.cos(yaw), z: p.z + end! * ARM * Math.cos(yaw) - side! * trackX * Math.sin(yaw) };
  });
/** How far each wheel slides sideways between two places, and how far it rolls. */
const moved = (a: Pose | Fold, b: Pose | Fold) => {
  const [p, q] = [wheels(a), wheels(b)];
  return p.map((s, i) => {
    const e = q[i]!;
    const yaw = (s.yaw + e.yaw) / 2;
    const [dx, dz] = [e.x - s.x, e.z - s.z];
    return { slid: dx * Math.cos(yaw) - dz * Math.sin(yaw), rolled: dx * Math.sin(yaw) + dz * Math.cos(yaw) };
  });
};

test("every wheel rolls and none slides, forward and backward, while the frames fold", () => {
  for (const way of [1, -1] as const)
    for (const turn of [0.4, -1.5, 3]) {
      const p = crawl({ x: 3, z: -2, yaw: 0.7 }, [{ go: 4 }, { turn, r: 6.2, ease: 3 }, { go: 4 }], way);
      let [bent, slid] = [0, 0];
      for (let i = 1; i < p.length; i++) {
        moved(p[i - 1]!, p[i]!).forEach((m, k) => {
          slid += Math.abs(m.slid);
          expect(m.rolled).toBeCloseTo(p[i]!.wheels[k]! - p[i - 1]!.wheels[k]!, 4);
        });
        bent = Math.max(bent, Math.abs(p[i]!.steer));
      }
      expect(bent).toBeGreaterThan(0.2);
      expect(bent).toBeLessThan(COMPACTOR.steerMax);
      // What is left is the integrator's: under 2 mm on a drive of 14 to 30 m.
      expect(slid / 4).toBeLessThan(2e-3);
      // It has turned as far as it was told, and stands straight again.
      expect(p.at(-1)!.yaw).toBeCloseTo(0.7 + turn, 3);
      expect(p.at(-1)!.steer).toBeCloseTo(0, 9);
    }
});

test("in a steady turn the axles follow one circle, and the outer wheels roll farther by the width between them", () => {
  const p = crawl({ x: 0, z: 0, yaw: 0 }, [{ turn: 2 * Math.PI + 1, r: 7, ease: 3 }]);
  const [a, b] = [p.findIndex((s) => s.yaw > 0.5), p.findIndex((s) => s.yaw > 0.5 + 2 * Math.PI)];
  // Bent this far, each axle stands a tangent's length from the hitch, on a circle of 7 m.
  expect(p[a]!.steer).toBeCloseTo(2 * Math.atan(ARM / 7), 6);
  const lap = p[b]!.wheels.map((w, k) => w - p[a]!.wheels[k]!);
  const turned = p[b]!.yaw - p[a]!.yaw;
  expect(lap[0]! / turned).toBeCloseTo(7 - trackX, 2);
  expect(lap[1]! / turned).toBeCloseTo(7 + trackX, 2);
  expect(lap[2]!).toBeCloseTo(lap[0]!, 2);
  expect(lap[3]!).toBeCloseTo(lap[1]!, 2);
});

test("backing up shifts it a row over, straight at both ends", () => {
  for (const left of [2.3, -2.3, 9, 0]) {
    const c = new Crawl({ x: 5, z: 1, yaw: -Math.PI / 2 });
    c.astern(26, left);
    expect(c.at.x).toBeCloseTo(31, 2);
    expect(c.at.z).toBeCloseTo(1 + left, 2);
    expect(c.at.yaw).toBeCloseTo(-Math.PI / 2, 4);
  }
});

test("the rows cover the slope from side to side and end where they began", () => {
  const r = rows({ low: 14, high: -6, from: 2, gauge: 2.4, count: 5 });
  const seen = new Set<number>();
  let was = r.pose(0);
  for (let t = 0; t < r.seconds; t += 0.05) {
    const p = r.pose(t);
    // Uphill it goes straight, a row at a time.
    if (p.speed > 0.5) seen.add(Math.round((p.z - 2) / 2.4));
    if (p.speed > 0.5) expect(Math.abs((p.z - 2) / 2.4 - Math.round((p.z - 2) / 2.4))).toBeLessThan(0.02);
    expect(Math.abs(p.speed)).toBeLessThan(1.91);
    expect(Math.hypot(p.x - was.x, p.z - was.z)).toBeLessThan(0.1);
    was = p;
  }
  expect([...seen].sort()).toEqual([0, 1, 2, 3, 4]);
  const last = r.pose(r.seconds - 1e-6);
  expect(Math.hypot(last.x - 14, last.z - 2)).toBeLessThan(0.03);
  expect(last.yaw).toBeCloseTo(-Math.PI / 2, 3);
});

test("on a slope that leans, all four wheels touch the ground", () => {
  const group = new THREE.Group();
  let pose: Partial<CompactorPose> = {};
  const c = { group, set: (p: Partial<CompactorPose>) => void (pose = p) } as unknown as Compactor;
  const plane = (x: number, z: number) => 3 - x / 3 + z * 0.08;
  settle(c, { x: 4, z: 2, yaw: -Math.PI / 2, steer: 0, hitch: 0, rolled: 0, towed: 0, speed: 1, wheels: [1, 2, 3, 4] }, plane);
  group.updateMatrixWorld(true);
  for (const end of [-1, 1])
    for (const side of [-1, 1]) {
      const v = new THREE.Vector3(side * trackX, 0, end * ARM).applyMatrix4(group.matrixWorld);
      expect(Math.abs(v.y - plane(v.x, v.z))).toBeLessThan(0.03);
    }
  expect(pose.rock).toBeCloseTo(0, 6);
  expect(pose.wheels![3]).toBeCloseTo(4 / tipR, 9);
  // One rear wheel in a dip: the axle rocks into it and the body stays as it was.
  const dip = (x: number, z: number) => plane(x, z) - (x > 5 && z > 2 ? 0.3 : 0);
  const before = group.rotation.z;
  settle(c, { x: 4, z: 2, yaw: -Math.PI / 2, steer: 0, hitch: 0, rolled: 0, towed: 0, speed: 1, wheels: [1, 2, 3, 4] }, dip);
  expect(group.rotation.z).toBeCloseTo(before, 6);
  expect(pose.rock!).toBeLessThan(-0.08);
});
