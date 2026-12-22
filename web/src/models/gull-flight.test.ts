/** Holds the gulls to the engine that worked out how they fly. Both files of `bun run physics` must be there. */
import { expect, test } from "bun:test";
import * as THREE from "three";
import { ways } from "../gull-flight";
import { physics } from "../physics-node";
import { beating, BIRD, FLIGHTS, FOLD, KEPT, radius, Undulating } from "./gull-flight";
import { folded, GLIDE, makeGull, type GullPose } from "./gulls";

/** Half the span of a bird as drawn. */
function reach(pose: Partial<GullPose>): number {
  const { group, dispose } = makeGull({ ...GLIDE, droop: 0, flex: 0, twist: 0, ...pose });
  group.updateMatrixWorld(true);
  const [m, p] = [new THREE.Matrix4(), new THREE.Vector3()];
  let far = 0;
  group.traverse((o) => {
    if (!(o instanceof THREE.InstancedMesh) || o.name !== "feathers") return;
    const size = o.geometry.getAttribute("aSize") as THREE.InstancedBufferAttribute;
    for (let k = 0; k < o.count; k++) {
      o.getMatrixAt(k, m);
      far = Math.max(far, p.set(size.getX(k), 0, 0).applyMatrix4(m).x);
    }
  });
  dispose();
  return far;
}

const now = await ways(await physics());
test("the engine was given the wing on the page", () => {
  expect(now.span).toBeCloseTo(FLIGHTS.span, 4);
  expect(now.area).toBeCloseTo(FLIGHTS.area, 4);
  expect(now.styles).toHaveLength(FLIGHTS.styles.length);
});

FLIGHTS.styles.forEach((kept, i) =>
  test(`the flight at ${kept.airspeed} m/s under ${kept.load} weights is the one the engine works out`, () => {
    const s = now.styles[i]!();
    console.log(`${s.airspeed} m/s, ${s.load} weights: sweeps ${((s.stroke * 360) / Math.PI).toFixed(0)} degrees, twists ${s.twist.toFixed(2)}, ${s.watts.toFixed(1)} W, sinks ${s.sink.toFixed(2)} m/s, turns in ${radius(s).toFixed(0)} m`);
    for (const k of ["airspeed", "load", "stroke", "incidence", "twist", "watts", "sink"] as const) expect(Math.abs(s[k] - kept[k])).toBeLessThan(2e-3 * Math.max(1, Math.abs(kept[k])));
    s.bob.forEach((y, j) => expect(Math.abs(y - kept.bob[j]!)).toBeLessThan(1e-4));
  }, 60_000),
);

test("the drawn wing keeps as much of its span on the upstroke as the law was told", () => {
  const { elbow, wrist, sweep } = folded(FOLD);
  expect(reach({ elevation: 0, elbow, wrist, sweep }) / reach({ elevation: 0 })).toBeCloseTo(KEPT, 2);
});

test("a downstroke is spread and turned nose down, an upstroke drawn in", () => {
  const s = FLIGHTS.styles[0]!;
  const [up, down] = [beating(s, 0, 1).pose, beating(s, 0.5, 1).pose];
  expect(beating(s, 0.25, 1).pose.elevation).toBeCloseTo(s.stroke, 6);
  expect(down.elbow).toBeCloseTo(GLIDE.elbow as number, 6);
  expect(up.elbow as number).toBeLessThan((GLIDE.elbow as number) - 0.3);
  expect(down.twist as number).toBeLessThan(-0.05);
  expect(up.twist as number).toBeGreaterThan(0.05);
});

test("bursts and glides hold a bird's height, and nothing jumps", () => {
  for (const s of FLIGHTS.styles) {
    const flight = new Undulating(s, 9);
    let [was, most] = [flight.at(-0.01), 0];
    for (let t = 0; t < 2 * flight.seconds; t += 0.01) {
      const now = flight.at(t);
      expect(Math.abs(now.y - was.y)).toBeLessThan(0.04);
      expect(Math.abs((now.pose.elevation as number) - (was.pose.elevation as number))).toBeLessThan(0.2);
      expect(Math.abs((now.pose.elbow as number) - (was.pose.elbow as number))).toBeLessThan(0.1);
      most = Math.max(most, now.y);
      was = now;
    }
    // It climbs in the burst about as far as it says it does, and comes back.
    const rise = (9 / BIRD.beats - 1 / BIRD.beats) * BIRD.climb;
    expect(most).toBeGreaterThan(0.8 * rise);
    expect(most).toBeLessThan(1.2 * rise + 0.1);
  }
});
