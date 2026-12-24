/** Paths that machines on wheels can follow, and how fast they can drive them. Metres, seconds and radians. */
import { TRACTOR, TRAILER } from "./truck";

const mix = (a: number, b: number, t: number) => a + (b - a) * t;

/** Metres between the points of a path. */
export const STEP = 0.25;
export interface Spot {
  x: number;
  z: number;
  /** From +z toward +x, so it grows in a left turn. */
  yaw: number;
  /** Radians a metre, positive to the left. */
  bend: number;
}
export type Part = { go: number } | { turn: number; r: number; ease: number };
/** How long a turn is, and how sharply it bends along the way: a turn too short for its easing never reaches its tightest. */
export function winding(p: { turn: number; r: number; ease: number }): { length: number; bend(s: number): number } {
  const most = Math.min(1 / p.r, Math.sqrt(Math.abs(p.turn) / p.ease / p.r) || 0, Math.abs(p.turn) / p.ease);
  const k = most * Math.sign(p.turn);
  const length = Math.abs(p.turn) / most + p.ease;
  return { length, bend: (s) => k * Math.min(1, s / p.ease, (length - s) / p.ease) };
}
/** Lays a path that a steered axle can follow: straights, and turns that wind the wheel on and off over `ease` metres. */
export function lay(start: Omit<Spot, "bend">, parts: Part[]): Spot[] {
  const out: Spot[] = [{ ...start, bend: 0 }];
  let { x, z, yaw } = start;
  const run = (length: number, bend: (s: number) => number) => {
    const n = Math.max(1, Math.round(length / STEP));
    const h = length / n;
    // Each step starts with the bend the last one ended with.
    let a = bend(0 * h);
    for (let i = 0; i < n; i++) {
      const b = bend((i + 1) * h);
      const mid = yaw + (h * (3 * a + b)) / 8;
      x += Math.sin(mid) * h;
      z += Math.cos(mid) * h;
      yaw += (h * (a + b)) / 2;
      out.push({ x, z, yaw, bend: b });
      a = b;
    }
  };
  for (const p of parts) {
    if ("go" in p) {
      if (p.go > 1e-6) run(p.go, () => 0);
      continue;
    }
    const { length, bend } = winding(p);
    run(length, bend);
  }
  return out;
}
export const end = <T>(s: T[]) => s[s.length - 1]!;
export const QUARTER = Math.PI / 2;

/** Kingpin to the middle of the trailer's axles. */
export const TOW = -TRAILER.tandem;

/** Yaw of a trailer pulled along a path: its wheels roll and do not slide, so only the kingpin's sideways motion turns it. */
export function pulled(path: Spot[], from: number): number[] {
  const out = [from];
  if (path.length < 2) return out;
  // Where the kingpin is: each step starts where the last one ended.
  const pin = path[0]!;
  let [ax, az] = [pin.x + Math.sin(pin.yaw) * TRACTOR.kingpinZ, pin.z + Math.cos(pin.yaw) * TRACTOR.kingpinZ];
  for (let i = 1; i < path.length; i++) {
    const b = path[i]!;
    const bx = b.x + Math.sin(b.yaw) * TRACTOR.kingpinZ;
    const bz = b.z + Math.cos(b.yaw) * TRACTOR.kingpinZ;
    // Halfway through the step, so that it runs the same backwards.
    const from = out[i - 1]!;
    let t = from;
    for (let k = 0; k < 3; k++) {
      const m = (from + t) / 2;
      t = from + ((bx - ax) * Math.cos(m) - (bz - az) * Math.sin(m)) / TOW;
    }
    out.push(t);
    ax = bx;
    az = bz;
  }
  return out;
}

export interface Pose {
  x: number;
  z: number;
  yaw: number;
  /** Trailer against tractor. */
  hitch: number;
  /** Angle of the steered wheels. */
  steer: number;
  /** Metres the tractor's and the trailer's wheels have rolled, less in reverse. */
  rolled: number;
  towed: number;
  /** Metres a second, forward. */
  speed: number;
  /** Metres each wheel has rolled, for a machine whose wheels are told apart. */
  wheels?: number[];
}
const KEYS = ["x", "z", "yaw", "hitch", "steer", "rolled", "towed", "speed"] as const;
/** Where the middle of the trailer's axles is. */
const axle = (p: { x: number; z: number; yaw: number; hitch: number }): [number, number] => [
  p.x + Math.sin(p.yaw) * TRACTOR.kingpinZ - Math.sin(p.yaw + p.hitch) * TOW,
  p.z + Math.cos(p.yaw) * TRACTOR.kingpinZ - Math.cos(p.yaw + p.hitch) * TOW,
];
/** A run of poses in time. */
export class Track {
  readonly t: number[] = [];
  readonly at: Pose[] = [];
  push(t: number, p: Pose) {
    this.t.push(t);
    this.at.push(p);
  }
  get ends() {
    return this.t[this.t.length - 1] ?? 0;
  }
  pose(t: number): Pose {
    let [a, b] = [0, this.t.length - 1];
    if (t <= this.t[0]!) return this.at[0]!;
    if (t >= this.t[b]!) return this.at[b]!;
    while (b - a > 1) {
      const m = (a + b) >> 1;
      if (this.t[m]! <= t) a = m;
      else b = m;
    }
    const f = (t - this.t[a]!) / Math.max(1e-9, this.t[b]! - this.t[a]!);
    const [p, q] = [this.at[a]!, this.at[b]!];
    const out = {} as Pose;
    for (const k of KEYS) out[k] = mix(p[k], q[k], f);
    if (p.wheels && q.wheels) out.wheels = p.wheels.map((w, i) => mix(w, q.wheels![i]!, f));
    return out;
  }
  /** Stands still for a while. */
  wait(seconds: number) {
    this.push(this.ends + seconds, { ...this.at[this.at.length - 1]!, speed: 0 });
  }
  /** Drives a leg from standstill to standstill, no faster than its bends allow. */
  drive(leg: { x: number; z: number; yaw: number; hitch: number; steer: number; bend: number; wheels?: number[] }[], o: { top: number; side: number; back?: boolean; stops?: boolean }) {
    const n = leg.length;
    const v = leg.map((p) => Math.min(o.top, Math.sqrt(o.side / Math.max(1e-4, Math.abs(p.bend)))));
    v[0] = v[n - 1] = 0;
    const gap = leg.map((p, i) => (i ? Math.hypot(p.x - leg[i - 1]!.x, p.z - leg[i - 1]!.z) : 0));
    for (let i = 1; i < n; i++) v[i] = Math.min(v[i]!, Math.sqrt(v[i - 1]! ** 2 + 2 * 0.55 * gap[i]!));
    for (let i = n - 2; i >= 0; i--) v[i] = Math.min(v[i]!, Math.sqrt(v[i + 1]! ** 2 + 2 * 0.8 * gap[i + 1]!));
    const sign = o.back ? -1 : 1;
    const last = this.at[this.at.length - 1];
    let [t, rolled, towed] = [this.ends, last?.rolled ?? 0, last?.towed ?? 0];
    leg.forEach((p, i) => {
      if (i) {
        t += (2 * gap[i]!) / Math.max(0.05, v[i]! + v[i - 1]!);
        rolled += sign * gap[i]!;
        // The trailer's wheels cover the part of their own axle's motion that lies along the trailer.
        const was = leg[i - 1]!;
        const [[ax, az], [bx, bz], lies] = [axle(was), axle(p), (was.yaw + was.hitch + p.yaw + p.hitch) / 2];
        towed += (bx - ax) * Math.sin(lies) + (bz - az) * Math.cos(lies);
      }
      this.push(t, { x: p.x, z: p.z, yaw: p.yaw, hitch: p.hitch, steer: p.steer, rolled, towed, speed: sign * v[i]!, ...(p.wheels && { wheels: p.wheels.map((w, k) => w + (last?.wheels?.[k] ?? 0)) }) });
    });
  }
}
