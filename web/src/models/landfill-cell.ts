/**
 * A side-hill landfill cell in metres, cut open along its length, and how its traffic moves. No drawing here: the shapes
 * of the ground, the liner, today's waste and the permitted design, the room between the last two, and where every rig and
 * the compactor is at any second of a ten-minute round.
 *
 * x runs along the cut, z toward the viewer, y up. The cut is at `FRONT`. The haul road climbs the hillside behind the
 * cell from the scales on the right to the deck, where the rigs swing round and back up to the crest of the working face.
 *
 * Slopes: final cover 3:1 with a 4.5 % top, working face 3:1, interim slope and lined pit walls 2:1, floor 2 % to the
 * sump, road under 10 %.
 */
import { COMPACTOR } from "./compactor";
import { clamp01, Noise3, smoothstep } from "./kit";
import { FLOOR, TRACTOR, TRAILER } from "./truck";

export const [LEFT, RIGHT, FRONT, BACK, UNDER] = [-91, 91, 36, -62, -24];
/** The liner's limits, and the radius of its corners. */
export const EDGE = { left: -86, right: 66, back: -38, corner: 12 } as const;
export const ROAD = { in: -47, out: -42.5, half: 5, grade: 0.0925, foot: 2.8 } as const;
/** Across the cell from the crest of the working face: the face, the bench under it, the covered slope, the floor. */
export const FACE = { crest: -4, high: 7, run: 3, bench: 7, interim: 2, floor: -5.4 } as const;
/** The part of the deck and face where waste lies open. */
export const OPEN = { x0: -13, x1: 24, z0: -26, z1: FRONT } as const;
/** A 70 ft truck scale, its deck a foot above the ground. */
export const SCALE = { x: 80, from: 16, to: -5.4, width: 3.35, high: 0.32, ramp: 3.4 } as const;
/** Gas wells in the finished half; the first three stand in the cut. */
export const WELLS: [x: number, z: number][] = [[-71, FRONT - 0.55], [-57, FRONT - 0.55], [-45.5, FRONT - 0.55], [-67, 12], [-50, 10], [-70, -10], [-50.5, -10], [-67, -29], [-51, -29]];
/** Places on the crest, in the order the rigs take them: the farthest from the road first, so that nobody drives past a cab. */
export const SLOTS = [2, -7, -16] as const;

const bumps = new Noise3(7);
const mix = (a: number, b: number, t: number) => a + (b - a) * t;
/** The larger of two heights, with the crease between them rounded where they are within `r` metres. It is never steeper than either. */
const soft = (a: number, b: number, r: number) => Math.max(a, b) + Math.max(r - Math.abs(a - b), 0) ** 2 / (4 * r);
const softMin = (a: number, b: number, r: number) => -soft(-a, -b, r);

/* ---------- The ground ---------- */

/** Height of the finished top, which falls 4.5 % to the hillside. */
export const topOf = (z: number) => 14 - 0.045 * (FRONT - z);
/** The road's height along the back, and the pads' beyond the end of it. */
export function roadAt(x: number): number {
  const climb = ROAD.foot + (66 - x) * ROAD.grade;
  return softMin(soft(climb, ROAD.foot, 1), topOf(EDGE.back), 0.8) - 2.6 * smoothstep(-79, -91, x);
}
/** Metres inside the liner's limit; negative outside. The cell runs on past the cut. */
export function inward(x: number, z: number): number {
  const c = EDGE.corner;
  const [dx, dz] = [Math.max(EDGE.left - x, x - EDGE.right) + c, EDGE.back - z + c];
  return -(Math.min(Math.max(dx, dz), 0) + Math.hypot(Math.max(dx, 0), Math.max(dz, 0)) - c);
}
/** Height of the ground along the right side, the left side and the back of the cell. */
const flanks = (x: number, z: number): [right: number, left: number, back: number] => [
  softMin(soft((-6.2 - z) * 0.0885, 0, 0.5), ROAD.foot, 0.5),
  roadAt(-91) * smoothstep(14, -42, z),
  // At the head of the road it is level with the deck.
  mix(roadAt(x), topOf(Math.min(z, EDGE.back)), smoothstep(-14, -24, x) * smoothstep(-82, -76, x)),
];
/** The ground outside the liner. */
export function ground(x: number, z: number): number {
  const [right, left, back] = flanks(x, z);
  const beside = x > 0 ? smoothstep(EDGE.right - EDGE.corner, EDGE.right, x) : smoothstep(EDGE.left + EDGE.corner, EDGE.left, x);
  const level = mix(back, x > 0 ? right : left, beside * smoothstep(x > 0 ? -42 : -41, EDGE.back + 1, z));
  // Above the road the hill goes on up, past a ditch.
  const up = Math.max(0, -50 - z);
  const rough = 0.5 * bumps.noise(x / 17, 0, z / 17) + 0.16 * bumps.noise(x / 5, 3, z / 5);
  const wild = Math.max(smoothstep(-51, -54, z), smoothstep(84, 88, x) * smoothstep(-20, -30, z), smoothstep(-87, -90, x));
  return level + up * 0.42 - 0.55 * Math.exp(-(((z + 50.4) / 0.9) ** 2)) + rough * wild;
}
/** Planes that start from the ground at each side of the cell and rise by `slope` a metre, eased round its corners. */
function planes(x: number, z: number, d: number, slope: number, pick: (a: number, b: number) => number): number {
  const [right, left, back] = flanks(x, z);
  const [r, l, b] = [EDGE.right - x, x - EDGE.left, z - EDGE.back];
  return pick(pick(right + r * slope, left + l * slope), back + b * slope) - (Math.min(r, l, b) - d) * slope;
}
/** Eases a surface into the ground over the first steps inside the liner's limit, so the two meet at its rounded corners too. */
const met = (x: number, z: number, d: number, y: number) => (d < 2.5 ? mix(ground(x, z), y, smoothstep(0, 2.5, d)) : y);
/** The top of the liner system: 2:1 walls down to a floor that falls 2 % to the sump at the right. */
export function base(x: number, z: number): number {
  const d = inward(x, z);
  if (d <= 0) return ground(x, z);
  return met(x, z, d, soft(planes(x, z, d, -1 / 2, Math.max), -13.6 - 0.02 * (x + 50), 1));
}
/** The permitted final surface. */
export function final(x: number, z: number): number {
  const d = inward(x, z);
  if (d <= 0) return ground(x, z);
  // At the head of the road the deck starts level with the ground, and the cover lies on the liner.
  return Math.max(base(x, z), met(x, z, d, softMin(planes(x, z, d, 1 / 3, Math.min), topOf(z), Math.min(1.4, d / 6))));
}
/** Where the crest of the working face runs: not quite straight, since it moves on a load at a time. */
export const crestAt = (z: number) => FACE.crest + 1.1 * bumps.noise(z / 14, 5, 0);
/** Where the waste would lie if the pit had no walls: down the face, a bench and a covered slope to the open floor. */
function graded(x: number, z: number): number {
  const from = x - crestAt(z);
  const top = topOf(z);
  const foot = FACE.high * FACE.run;
  const face = top - from / FACE.run;
  const bench = top - FACE.high - 0.02 * (from - foot);
  const edge = foot + FACE.bench;
  const interim = top - FACE.high - 0.02 * FACE.bench - (from - edge) / FACE.interim;
  const floor = FACE.floor - 0.02 * (x - 48);
  const lie = soft(from < foot + FACE.bench / 2 ? soft(softMin(face, top, 0.5), bench, 0.6) : softMin(bench, interim, 0.9), floor, 1.6);
  const work = smoothstep(edge - 1, edge + 2, from);
  const rough = (0.2 * bumps.noise(x / 4.5, 8, z / 4.5) + 0.1 * bumps.noise(x / 1.7, 9, z / 1.7)) * work;
  return lie + rough;
}
/** Today's surface: the final one as far as the face, and what has been filled of the pit beyond it. */
export function today(x: number, z: number): number {
  const f = final(x, z);
  if (inward(x, z) <= 0 || x - crestAt(z) < -3) return f;
  return Math.min(f, Math.max(graded(x, z), base(x, z)));
}
/** Metres of waste over the liner; below zero, how far the liner stands clear of it. */
export const buried = (x: number, z: number) => (x - crestAt(z) < -3 ? 1 : graded(x, z) - base(x, z));
/** The scale's deck and the concrete ramps on to it. */
export const lifted = (x: number, z: number) =>
  Math.abs(x - SCALE.x) > SCALE.width / 2 ? 0 : SCALE.high * clamp01((SCALE.from + SCALE.ramp - z) / SCALE.ramp) * clamp01((z - SCALE.to + SCALE.ramp) / SCALE.ramp);
/** The surface with what is only built on it: the safety berm on the road's downhill side and round the pit. */
export function surface(x: number, z: number): number {
  const d = inward(x, z);
  const along = Math.max(smoothstep(-4, 4, x) * smoothstep(-34, -37, z), smoothstep(60, 64, x));
  return today(x, z) + 0.95 * Math.exp(-(((d + 1.35) / 0.75) ** 2)) * along;
}

/* ---------- The room ---------- */

export interface Room {
  /** Cubic metres from today's surface to the permitted one. */
  volume: number;
  /** Share of it that lies below a height. */
  below(y: number): number;
  /** The height below which a share of it lies. */
  level(share: number): number;
}
export function room(cell = 1): Room {
  const low: number[] = [];
  const high: number[] = [];
  for (let x = FACE.crest - 8 + cell / 2; x < EDGE.right; x += cell)
    for (let z = EDGE.back + cell / 2; z < FRONT; z += cell) {
      const [t, f] = [today(x, z), final(x, z)];
      if (f - t < 0.02) continue;
      low.push(t);
      high.push(f);
    }
  const under = (y: number) => low.reduce((s, t, i) => s + Math.max(0, Math.min(high[i]!, y) - t), 0);
  const all = under(1e9);
  const [bottom, top] = [Math.min(...low), Math.max(...high)];
  return {
    volume: all * cell * cell,
    below: (y) => under(y) / all,
    level(share) {
      let [a, b] = [bottom, top];
      for (let i = 0; i < 24; i++) {
        const m = (a + b) / 2;
        if (under(m) / all < share) a = m;
        else b = m;
      }
      return (a + b) / 2;
    },
  };
}

/* ---------- Driving ---------- */

/** Metres between the points of a path. */
const STEP = 0.25;
interface Spot {
  x: number;
  z: number;
  /** From +z toward +x, so it grows in a left turn. */
  yaw: number;
  /** Radians a metre, positive to the left. */
  bend: number;
}
type Part = { go: number } | { turn: number; r: number; ease: number };
/** Lays a path that a steered axle can follow: straights, and turns that wind the wheel on and off over `ease` metres. */
function lay(start: Omit<Spot, "bend">, parts: Part[]): Spot[] {
  const out: Spot[] = [{ ...start, bend: 0 }];
  let { x, z, yaw } = start;
  const run = (length: number, bend: (s: number) => number) => {
    const n = Math.max(1, Math.round(length / STEP));
    const h = length / n;
    for (let i = 0; i < n; i++) {
      const [a, b] = [bend(i * h), bend((i + 1) * h)];
      const mid = yaw + (h * (3 * a + b)) / 8;
      x += Math.sin(mid) * h;
      z += Math.cos(mid) * h;
      yaw += (h * (a + b)) / 2;
      out.push({ x, z, yaw, bend: b });
    }
  };
  for (const p of parts) {
    if ("go" in p) {
      if (p.go > 1e-6) run(p.go, () => 0);
      continue;
    }
    // A turn too short for its easing never reaches its tightest.
    const most = Math.min(1 / p.r, Math.sqrt(Math.abs(p.turn) / p.ease / p.r) || 0, Math.abs(p.turn) / p.ease);
    const k = most * Math.sign(p.turn);
    const whole = Math.abs(p.turn) / most + p.ease;
    run(whole, (s) => k * Math.min(1, s / p.ease, (whole - s) / p.ease));
  }
  return out;
}
const end = (s: Spot[]) => s[s.length - 1]!;
const QUARTER = Math.PI / 2;

/** Middle of the drive axles to the back of the trailer, and kingpin to the middle of the trailer's axles. */
export const REACH = TRAILER.length - TRAILER.setback - TRACTOR.kingpinZ;
const TOW = -TRAILER.tandem;

/** Yaw of a trailer pulled along a path: its wheels roll and do not slide, so only the kingpin's sideways motion turns it. */
function pulled(path: Spot[], from: number): number[] {
  const out = [from];
  for (let i = 1; i < path.length; i++) {
    const [a, b] = [path[i - 1]!, path[i]!];
    const pin = (p: Spot): [number, number] => [p.x + Math.sin(p.yaw) * TRACTOR.kingpinZ, p.z + Math.cos(p.yaw) * TRACTOR.kingpinZ];
    const [[ax, az], [bx, bz]] = [pin(a), pin(b)];
    // Halfway through the step, so that it runs the same backwards.
    let t = out[i - 1]!;
    for (let k = 0; k < 3; k++) {
      const m = (out[i - 1]! + t) / 2;
      t = out[i - 1]! + ((bx - ax) * Math.cos(m) - (bz - az) * Math.sin(m)) / TOW;
    }
    out.push(t);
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
}
const KEYS = ["x", "z", "yaw", "hitch", "steer", "rolled", "towed", "speed"] as const;
/** Where the middle of the trailer's axles is. */
const axle = (p: { x: number; z: number; yaw: number; hitch: number }): [number, number] => [
  p.x + Math.sin(p.yaw) * TRACTOR.kingpinZ - Math.sin(p.yaw + p.hitch) * TOW,
  p.z + Math.cos(p.yaw) * TRACTOR.kingpinZ - Math.cos(p.yaw + p.hitch) * TOW,
];
/** A run of poses in time. */
class Track {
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
    return out;
  }
  /** Stands still for a while. */
  wait(seconds: number) {
    this.push(this.ends + seconds, { ...this.at[this.at.length - 1]!, speed: 0 });
  }
  /** Drives a leg from standstill to standstill, no faster than its bends allow. */
  drive(leg: { x: number; z: number; yaw: number; hitch: number; steer: number; bend: number }[], o: { top: number; side: number; back?: boolean; stops?: boolean }) {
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
      this.push(t, { x: p.x, z: p.z, yaw: p.yaw, hitch: p.hitch, steer: p.steer, rolled, towed, speed: sign * v[i]! });
    });
  }
}

/* ---------- The rigs ---------- */

/** A round of three rigs at three places on the crest, then the compactor over what they left. Seconds. */
export const ROUND = 600;
/** Metres the load moves in a minute, and the metres a rig pulls ahead while it empties, to stay off its own heap. */
export const UNLOAD = { pace: 3.2, ahead: 6 } as const;
const LOAD_LENGTH = TRAILER.length - 0.14;

export interface Trip {
  slot: number;
  /** Seconds into the round at which the rig comes on to the block. */
  starts: number;
  ends: number;
  weighs: [number, number];
  /** Doors swing open at the turn before it backs up, and shut before it drives off. */
  opens: [number, number];
  tips: [number, number];
  shuts: [number, number];
  pose(t: number): Pose;
  /** Where its drive axles go, for the ruts. */
  line: [x: number, z: number][];
  /** The largest jump in the trailer's angle where it changes direction, radians. */
  slip: number;
}
const full = (path: Spot[], tail: number[]) => path.map((p, i) => ({ ...p, hitch: tail[i]! - p.yaw, steer: Math.atan(TRACTOR.wheelbase * p.bend) }));
function trip(slot: number, docks: number): Trip {
  const z = SLOTS[slot]!;
  const x = FACE.crest - 0.5 - REACH;
  // Backing in is driving out played backwards: out from the crest, a quarter turn toward the cut, and stop.
  const out = lay({ x, z, yaw: -QUARTER }, [{ go: UNLOAD.ahead + 1.5 }, { turn: QUARTER, r: 10.5, ease: 4 }, { go: 9 }]);
  const outTail = pulled(out, -QUARTER);
  const mark = end(out);
  const bent = outTail[outTail.length - 1]! - mark.yaw;
  // In over the scale, up the road, across the deck, then a swing to the right and hard left to set the trailer at that angle.
  const way = (swing: number, gaps: number[]): Part[] => [
    { go: gaps[0]! }, { turn: QUARTER, r: 13, ease: 6 }, { go: gaps[1]! }, { turn: QUARTER, r: 13, ease: 6 }, { go: gaps[2]! },
    { turn: -swing, r: 14, ease: 5 }, { go: 3 }, { turn: swing, r: 14, ease: 5 }, { go: 0.5 },
  ];
  const start = { x: SCALE.x, z: FRONT + 26, yaw: -2 * QUARTER };
  const reach = (swing: number) => {
    // Straights only slide what follows them, so each can be read off a path without any.
    const corner = end(lay(start, way(swing, [0, 0, 0]).slice(0, 2)));
    const last = end(lay(start, way(swing, [0, 0, 0])));
    const down = corner.z - ROAD.in;
    return lay(start, way(swing, [down, last.x - mark.x, mark.z - (last.z - down)]));
  };
  let [lo, hi] = [0.05, 1.1];
  let inward_ = reach(lo);
  let inTail = pulled(inward_, start.yaw);
  for (let i = 0; i < 30; i++) {
    const s = (lo + hi) / 2;
    inward_ = reach(s);
    inTail = pulled(inward_, start.yaw);
    if (inTail[inTail.length - 1]! - end(inward_).yaw > bent) lo = s;
    else hi = s;
  }
  const turned = Math.round((end(inward_).yaw - mark.yaw) / (2 * Math.PI)) * 2 * Math.PI;
  const slip = Math.abs(inTail[inTail.length - 1]! - turned - outTail[outTail.length - 1]!);

  const track = new Track();
  track.push(0, { x: start.x, z: start.z, yaw: start.yaw, hitch: 0, steer: 0, rolled: 0, towed: 0, speed: 0 });
  const come = full(inward_, inTail);
  // The scale takes the whole rig: the drive axles stop where the bumper is short of its far end.
  const stop = come.findIndex((p) => p.z < SCALE.to + TRACTOR.front + 0.4);
  track.drive(come.slice(0, stop + 1), { top: 4.2, side: 0.9 });
  const weighs: [number, number] = [track.ends, track.ends + 26];
  track.wait(26);
  track.drive(come.slice(stop), { top: 5.6, side: 0.9 });
  const opens: [number, number] = [track.ends, track.ends + 7];
  track.wait(8);
  const back = full(out, outTail).map((p) => ({ ...p, yaw: p.yaw + turned })).reverse();
  track.drive(back, { top: 1.5, side: 0.5, back: true });
  track.wait(5);
  const seconds = (LOAD_LENGTH / UNLOAD.pace) * 60;
  const tips: [number, number] = [track.ends, track.ends + seconds];
  const still = track.at[track.at.length - 1]!;
  for (let i = 1; i <= 60; i++) {
    // Nothing to pull away from until the heap has built up behind it.
    const s = UNLOAD.ahead * smoothstep(0.12, 1, i / 60);
    track.push(tips[0] + (seconds * i) / 60, { ...still, x: still.x - s, rolled: still.rolled + s, towed: still.towed + s, speed: 0 });
  }
  const shuts: [number, number] = [track.ends + 2, track.ends + 9];
  track.wait(12);
  // Away: right, and right again on to the road's downhill lane, and off the block.
  const gone = { ...track.at[track.at.length - 1]! };
  const home: Part[] = [{ go: 1 }, { turn: -QUARTER, r: 10.5, ease: 4 }, { go: 0 }, { turn: -QUARTER, r: 10.5, ease: 4 }, { go: 0 }];
  const try_ = end(lay({ x: gone.x, z, yaw: gone.yaw }, home));
  home[2] = { go: try_.z - ROAD.out };
  home[4] = { go: RIGHT + 26 - try_.x };
  const leave = lay({ x: gone.x, z, yaw: gone.yaw }, home);
  track.drive(full(leave, pulled(leave, gone.yaw)), { top: 6.2, side: 0.9 });

  const shift = docks - tips[0];
  const by = ([a, b]: [number, number]): [number, number] => [a + shift, b + shift];
  return {
    slot,
    starts: shift,
    ends: track.ends + shift,
    weighs: by(weighs),
    opens: by(opens),
    tips: by(tips),
    shuts: by(shuts),
    pose: (t) => track.pose(t - shift),
    line: [...inward_, ...out, ...leave].map((p) => [p.x, p.z]),
    slip,
  };
}
/** Three rigs a round: the second a minute behind the first, the third when both are well into their loads. */
export const TRIPS: Trip[] = [20, 85, 180].map((docks, i) => trip(i, docks));
/** A trip's own time, for a moment of the day: every rig comes back once a round. */
export const during = (trip: Trip, seconds: number) => {
  const t = (((seconds - trip.starts) % ROUND) + ROUND) % ROUND;
  return trip.starts + t;
};
/** Metres of its load a rig has put out. */
export const emptied = (trip: Trip, t: number) => LOAD_LENGTH * clamp01((t - trip.tips[0]) / (trip.tips[1] - trip.tips[0]));
/**
 * The three slat groups of the floor while it runs: all three carry the load a stroke toward the doors, then each slides
 * back under it on its own, held by the other two.
 */
export function slats(moved: number, running: boolean): [number, number, number] {
  const f = running ? (moved / FLOOR.stroke) % 1 : 0;
  if (f < 0.55) return [1, 1, 1].map((_) => FLOOR.stroke * (1 - f / 0.55)) as [number, number, number];
  const back = (f - 0.55) / 0.15;
  return [0, 1, 2].map((k) => FLOOR.stroke * smoothstep(0, 1, back - k)) as [number, number, number];
}
/** Metres the load has moved with the floor's strokes: it goes only while all three groups do. */
export function carried(moved: number): number {
  const n = Math.floor(moved / FLOOR.stroke);
  return (n + Math.min(1, (moved / FLOOR.stroke - n) / 0.55)) * FLOOR.stroke;
}

/* ---------- The compactor ---------- */

/** Rows it works on the open face between loads, clear of the rigs, and how far up and down it goes. */
export const PASSES = { from: 12.5, to: 31, rows: 8, low: 16.5, high: -6.5 } as const;
/** When the last rig is off the deck and the compactor may cross behind the crest. */
const CLEAR = 474;
interface Spread {
  slot: number;
  from: number;
  to: number;
}
/** The compactor's round: rows up and down the face, then over the crest to the three heaps and down through each. */
export const COMPACT: { pose(t: number): Pose; heaps: Spread[]; slow: number; line: [x: number, z: number][] } = (() => {
  const track = new Track();
  const line: [number, number][] = [];
  const { from, to, rows, low, high } = PASSES;
  const gauge = (to - from) / rows;
  const stroke = low - high;
  // An articulated machine bends in the middle: half its angle ahead of the hitch and half behind.
  const steered = (p: Spot[]) => p.map((s) => ({ ...s, hitch: 0, steer: 2 * Math.atan((s.bend * COMPACTOR.wheelbase) / 2) }));
  let at: Omit<Spot, "bend"> = { x: low, z: from, yaw: -QUARTER };
  track.push(0, { x: at.x, z: at.z, yaw: at.yaw, hitch: 0, steer: 0, rolled: 0, towed: 0, speed: 0 });
  const ahead = (parts: Part[], top = 1.9) => {
    const p = lay(at, parts);
    track.drive(steered(p), { top, side: 0.8 });
    p.forEach((s) => line.push([s.x, s.z]));
    at = end(p);
  };
  /** Reverse, moving over by `side` metres to its own right. */
  const astern = (length: number, side: number, top = 1.9) => {
    const facing = { x: at.x, z: at.z, yaw: at.yaw + Math.PI };
    const over = (a: number): Part[] => (a ? [{ turn: a, r: 9, ease: 3 }, { turn: -a, r: 9, ease: 3 }] : []);
    let [lo, hi] = [0, 1.25];
    const moved = (a: number) => {
      const e = end(lay({ x: 0, z: 0, yaw: 0 }, over(a)));
      return e.x;
    };
    for (let i = 0; i < 24; i++) {
      const m = (lo + hi) / 2;
      if (moved(m) < Math.abs(side)) lo = m;
      else hi = m;
    }
    const a = side ? ((lo + hi) / 2) * Math.sign(side) : 0;
    const used = end(lay({ x: 0, z: 0, yaw: 0 }, over(Math.abs(a)))).z;
    const p = lay(facing, [{ go: (length - used) * 0.3 }, ...over(a), { go: (length - used) * 0.7 }]);
    // Backwards, the same curve bends the other way.
    const legs = steered(p).map((s) => ({ ...s, yaw: s.yaw - Math.PI, steer: -s.steer }));
    track.drive(legs, { top, side: 0.8, back: true });
    p.forEach((s) => line.push([s.x, s.z]));
    const e = end(p);
    at = { x: e.x, z: e.z, yaw: e.yaw - Math.PI };
  };
  for (let i = 0; i < 2 * rows - 1; i++) {
    ahead([{ go: stroke }]);
    track.wait(0.6);
    astern(stroke, i < rows ? -gauge : gauge);
    track.wait(0.6);
  }
  // Up once more and over the crest to the deck, where it swings wide to come round tight enough for the first heap.
  const crossing = track.ends;
  const [r, ease] = [7, 3];
  const swung = (a: number): Part[] => [{ turn: a, r, ease }, { turn: -2 * QUARTER - a, r, ease }];
  let [near, wide] = [0, 1.2];
  for (let i = 0; i < 24; i++) {
    const m = (near + wide) / 2;
    if (at.z - end(lay(at, swung(m))).z > at.z - SLOTS[0]) near = m;
    else wide = m;
  }
  ahead([{ go: at.x - (FACE.crest - 10) }, ...swung((near + wide) / 2)], 2.8);
  const heaps: Spread[] = [];
  SLOTS.forEach((_, i) => {
    const begins = track.ends;
    // The bench is too narrow to turn on from its foot, so the last pass stops short.
    ahead([{ go: low - (i === 2 ? 5.5 : 0) - at.x }], 2);
    heaps.push({ slot: i, from: begins, to: track.ends });
    if (i < 2) astern(low - (FACE.crest - 8), SLOTS[i + 1]! - SLOTS[i]!, 2.8);
  });
  // Back along the bench to the first row.
  const round = (go: number): Part[] => [{ turn: -QUARTER, r: 6.2, ease }, { go }, { turn: -QUARTER, r: 6.2, ease }];
  ahead(round(from - end(lay(at, round(0))).z), 2.6);
  astern(low - at.x, 0);
  // Its rows take up what is left of the round.
  const [rows_, rest] = [crossing, track.ends - crossing];
  const slow = (ROUND - rest) / rows_;
  const start = CLEAR + rest - ROUND;
  const own = (t: number) => {
    const s = (((t - start) % ROUND) + ROUND) % ROUND;
    return s < ROUND - rest ? s / slow : s - (ROUND - rest) + rows_;
  };
  const day = (s: number) => s - rows_ + CLEAR;
  return { pose: (t) => track.pose(own(t)), heaps: heaps.map((h) => ({ slot: h.slot, from: day(h.from), to: day(h.to) })), slow, line };
})();
