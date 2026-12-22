/**
 * How the compactor drives. It has no steered wheels: two cylinders fold its two frames about the hitch between them, and
 * each axle rolls the way its own frame points. Neither slides sideways, which leaves one motion for each angle of the
 * hitch and each rate of folding it. Metres, seconds and radians.
 */
import * as THREE from "three";
import { COMPACTOR, type Compactor, type CompactorPose } from "./compactor";
import { end, type Part, type Pose, QUARTER, type Spot, STEP, Track, winding } from "./driving";

const { axleZ: ARM, trackX, tipR } = COMPACTOR;

/** The hitch and the way the straightened machine faces. */
export interface Place {
  x: number;
  z: number;
  yaw: number;
}
/** A point of its path: the hitch, the direction midway between its frames, the angle between them, and what each wheel has rolled. */
export interface Fold extends Spot {
  steer: number;
  /** Rear left, rear right, front left, front right. */
  wheels: [number, number, number, number];
}

/** Drives the parts of a path from a straight machine, forward or backward. A turn is the change in the way it faces. */
export function crawl(from: Place, parts: Part[], way: 1 | -1 = 1): Fold[] {
  let { x, z, yaw: rear } = from;
  let fold = 0;
  let w: Fold["wheels"] = [0, 0, 0, 0];
  const out: Fold[] = [{ x, z, yaw: rear, bend: 0, steer: 0, wheels: w }];
  const run = (length: number, bend: (s: number) => number) => {
    const n = Math.max(1, Math.round(length / STEP));
    const h = length / n;
    const go = way * h;
    for (let i = 1; i <= n; i++) {
      const next = 2 * Math.atan(ARM * bend(i * h)) * way;
      const [mid, folds] = [(fold + next) / 2, next - fold];
      // With the rear axle rolling along its frame, this is the turn that has the front axle roll along its own.
      const turns = (go * Math.sin(mid) - ARM * folds) / (ARM * (1 + Math.cos(mid)));
      const faces = rear + turns / 2;
      // The hitch goes with the rear axle and swings about it.
      x += go * Math.sin(faces) + ARM * turns * Math.cos(faces);
      z += go * Math.cos(faces) - ARM * turns * Math.sin(faces);
      const ahead = go * Math.cos(mid) + ARM * turns * Math.sin(mid);
      // In a left turn the left wheels are on the inside.
      const [r, f] = [trackX * turns, trackX * (turns + folds)];
      w = [w[0] + go - r, w[1] + go + r, w[2] + ahead - f, w[3] + ahead + f];
      rear += turns;
      fold = next;
      out.push({ x, z, yaw: rear + fold / 2, bend: Math.tan(fold / 2) / ARM, steer: fold, wheels: w });
    }
  };
  for (const p of parts) {
    if ("go" in p) {
      if (p.go > 1e-6) run(p.go, () => 0);
    } else if (p.turn) {
      const { length, bend } = winding(p);
      run(length, bend);
    }
  }
  return out;
}

/** A drive made of legs, each from standstill to standstill with the machine straight at both ends. */
export class Crawl {
  readonly track = new Track();
  readonly line: [x: number, z: number][] = [];
  constructor(public at: Place) {
    this.track.push(0, { ...at, hitch: 0, steer: 0, rolled: 0, towed: 0, speed: 0, wheels: [0, 0, 0, 0] });
  }
  /** Where a leg would take it. */
  would(parts: Part[], way: 1 | -1 = 1): Place {
    const { x, z, yaw } = end(crawl(this.at, parts, way));
    return { x, z, yaw };
  }
  private go(parts: Part[], way: 1 | -1, top: number) {
    const p = crawl(this.at, parts, way);
    this.track.drive(p.map((s) => ({ ...s, hitch: 0 })), { top, side: 0.8, back: way < 0 });
    for (const s of p) this.line.push([s.x, s.z]);
    this.at = this.would(parts, way);
  }
  ahead(parts: Part[], top = 1.9) {
    this.go(parts, 1, top);
  }
  /** Backs up a distance and over to its left, folding one way and then the other. */
  astern(length: number, left: number, top = 1.9) {
    const swerve = (a: number): Part[] => (a ? [{ turn: -a, r: 9, ease: 3 }, { turn: a, r: 9, ease: 3 }] : []);
    const moved = (a: number) => end(crawl({ x: 0, z: 0, yaw: 0 }, swerve(a), -1));
    let [lo, hi] = [0, 1.25];
    for (let i = 0; i < 24; i++) {
      const m = (lo + hi) / 2;
      if (moved(m).x < Math.abs(left)) lo = m;
      else hi = m;
    }
    const a = left ? ((lo + hi) / 2) * Math.sign(left) : 0;
    const rest = length + (a ? moved(a).z : 0);
    this.go([{ go: rest * 0.3 }, ...swerve(a), { go: rest * 0.7 }], -1, top);
  }
}

/**
 * Up a slope and back down it, a row over each time, then row by row to where it began. Uphill is toward -x, from `low`
 * to `high`, and the first row is at `from` in z, with the others `gauge` metres apart toward +z.
 */
export function rows(o: { low: number; high: number; from: number; gauge: number; count: number }): { seconds: number; pose(t: number): Pose; line: [x: number, z: number][] } {
  const c = new Crawl({ x: o.low, z: o.from, yaw: -QUARTER });
  const n = 2 * (o.count - 1);
  for (let i = 0; i < Math.max(1, n); i++) {
    c.ahead([{ go: o.low - o.high }]);
    c.track.wait(0.6);
    // Facing uphill, its left is toward +z.
    c.astern(o.low - o.high, n ? (i < n / 2 ? o.gauge : -o.gauge) : 0);
    c.track.wait(0.6);
  }
  const seconds = c.track.ends;
  return { seconds, line: c.line, pose: (t) => c.track.pose(((t % seconds) + seconds) % seconds) };
}

const [ahead, side] = [new THREE.Vector2(), new THREE.Vector2()];
/** Stands the machine on the ground as its path has it, on four wheels: the front pair tilts the body, and the rear axle rocks to suit. */
export function settle(c: Compactor, p: Pose, under: (x: number, z: number, front: boolean) => number, more: Partial<CompactorPose> = {}) {
  const touch = (yaw: number, reach: number) => {
    ahead.set(Math.sin(yaw), Math.cos(yaw)).multiplyScalar(reach);
    side.set(Math.cos(yaw), -Math.sin(yaw)).multiplyScalar(trackX);
    const [l, r] = [under(p.x + ahead.x + side.x, p.z + ahead.y + side.y, reach > 0), under(p.x + ahead.x - side.x, p.z + ahead.y - side.y, reach > 0)];
    return { y: (l + r) / 2, tilt: Math.atan2(l - r, 2 * trackX) };
  };
  const faces = p.yaw - p.steer / 2;
  const [rear, front] = [touch(faces, -ARM), touch(p.yaw + p.steer / 2, ARM)];
  c.group.position.set(p.x, (rear.y + front.y) / 2, p.z);
  c.group.rotation.set(-Math.atan2(front.y - rear.y, 2 * ARM), faces, front.tilt, "YXZ");
  const rock = Math.max(-COMPACTOR.rockMax, Math.min(COMPACTOR.rockMax, rear.tilt - front.tilt));
  c.set({ steer: p.steer, rock, wheels: p.wheels!.map((w) => w / tipR) as CompactorPose["wheels"], ...more });
}
