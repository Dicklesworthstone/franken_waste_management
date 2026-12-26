/**
 * A landfill as an engineer would shape it from two filed numbers, its footprint and its permitted volume, and a
 * block of it at true scale: from the working deck, down the benched side, over the ditch and the perimeter road.
 *
 *   shapeOf(site)      the whole design in metres: 3:1 sides with a bench every 9 m of rise, a haul road up one side,
 *                      a 4.5% crown, a lined pit below grade. Its volume is the permitted one, and `levelAt(share)` is
 *                      the height of the deck when that share of it is full.
 *   makeBlock(shape)   what is drawn: a surface and four cut sides that follow that level on the GPU.
 *
 * Axes: x = 0 is the toe of the side the block shows and the landfill lies toward −x. The cut is the plane z = 0 through
 * the landfill's middle, seen from −z, and the block runs back from it toward +z. y = 0 is the ground outside.
 */
import * as THREE from "three";
import { clamp01, Noise3, smoothstep } from "./kit";
import { atOnce } from "./slowly";
import { cutMaterial, WASTE_GLSL } from "./waste";

/** Rise between benches, and how wide a bench is. */
const RISE = 9;
const BENCH = 5;
/** Against the slope behind it a bench has a grassed swale, this far in from its lip. A track runs along the rest. */
const SWALE = { at: 3.8, half: 1.2, deep: 0.5 };
/** Rock channels take the swales' water down the side to the ditch: how far apart, where the first is, half their floor, and to their edge. */
const CHUTE = { every: 74, at: 28, floor: 0.9, edge: 2.1, deep: 0.6 };
const CROWN = 0.045;
/** The floor of the pit drains outward at this grade. Decks start out parallel to it and end parallel to the crown. */
const DECK = 0.02;
/** What lies outside the toe in the block: ditch, road, and room for a plant and some trees. */
export const OUTSIDE = 62;
/**
 * The yard beside the perimeter road, laid with crushed stone: a fenced plot for the gas plant, and the leachate tank with a
 * one-way lane round it for the tankers (models/yard.ts).
 */
export const YARD = {
  /** Its edges. Between the two of `mouth` it opens on to the road. */
  x: [20.6, 60.6],
  z: [3.6, 91],
  mouth: [70, 98],
  tank: { x: 38.25, z: 60 },
  /** The middle of the lane as a trailer's axles take it, how tightly they turn, the metres it takes to turn the wheel that far, and where along the far side they stop to load. */
  lane: { x: [23.4, 52.5], z: [45.75, 84], radius: 9.5, ease: 9, hold: 59 },
  /** Where the axles leave the perimeter road and where they are in the lane, and where they are back on it. */
  enter: [[14, 102], [23.4, 76]],
  leave: 18,
  fence: { x: [25.6, 43.2], z: [6.6, 37] },
} as const;
/** The haul road up the side: width, its grade, and its easier one round a corner. */
const ROAD = 13;
const GRADE = 0.09;
const TURNING = 0.06;
/** Leachate pipes lie this far apart in the floor, each at the bottom of a shallow fold. */
export const FOLD = 36;
/** The working face: half its top, how high it stands on the deck, and how far its sides run for each metre. */
export const FACE = { x: 15, z: 14, high: 4.2, run: 3.4 };

export interface Site {
  /** Square metres and cubic metres. */
  area: number;
  volume: number;
}
export interface Shape {
  /** The footprint, square metres: the site's, or more where that could not hold its volume. */
  area: number;
  /** Half the footprint's side, and the radius of its corners. */
  half: number;
  corner: number;
  /** Metres from the ground down to the pit's edge, and up to the edge of the crown. */
  pit: number;
  crest: number;
  /** Horizontal metres for each metre of rise. 3 wherever the volume allows it. */
  slope: number;
  /** From the toe to the edge of the crown. */
  run: number;
  /** Metres in from the toe, as if the haul road took up none of them. */
  terrace(x: number, z: number): number;
  /** In those metres: from one bench to the next, from a bench's foot to its lip, and how many there are. */
  benches: { every: number; lip: number; count: number };
  /** The volume inside the design, which matches the site's. */
  volume: number;
  /** The block: metres across, metres deep. */
  across: number;
  deep: number;
  /** Middle of the working face. */
  face: { x: number; z: number };
  /** Metres in from the edge of the footprint; negative outside. */
  inward(x: number, z: number): number;
  /** The finished surface, and the ground outside. */
  final(x: number, z: number): number;
  /** Top of the liner. */
  base(x: number, z: number): number;
  /** A deck at a level stands `level * (1 + lean * inward) + deck` high, so that it steepens as the fill rises. */
  lean: number;
  deck(x: number, z: number): number;
  /** The working face, above the deck it stands on. */
  bump(x: number, z: number): number;
  /** How far a spot is from the middle of the haul road, in half widths. Below 1 it is on it. */
  haul(x: number, z: number): number;
  /** All of a spot's parts at once, into `out`: final, deck, bump, base, inward, haul and terrace, as each of those gives them. */
  spot(x: number, z: number, out: Float64Array): void;
  /** The middle of the haul road from its foot up to the crown, a point every few metres: [x, height, z]. */
  climb: [x: number, y: number, z: number][];
  /** A line that keeps its distance outside the footprint, from behind it round the corner to the front: the perimeter road is at 16 m. */
  around(out: number): [x: number, z: number][];
  /** Where the haul road comes out on the deck at a level, and how many points of `climb` are below it. */
  gateAt(level: number): [x: number, z: number, below: number];
  /** The lowest and highest levels: nothing placed, and full. */
  low: number;
  high: number;
  /** The surface with the deck at a level. `working` stands the open face on it. */
  surface(x: number, z: number, level: number, working?: boolean): number;
  /** The level under which a share of the volume lies: with the working face on top of it, or as the boundary of a layer. */
  levelAt(share: number, working?: boolean): number;
}

const tri = (v: number) => 1 - 2 * Math.abs(v - Math.floor(v) - 0.5);

/** Designs already made. The twins on a page ask for the same landfill's, each in turn, and a design takes a while.
 *  A design is shared, so it is frozen: whatever draws it cannot change it under another. */
const designs = new Map<string, Shape>();
/** Which half of a float's bits comes first in memory: the low one, on every platform in use. */
const LOW = new Uint8Array(new Uint32Array([1]).buffer)[0] === 1 ? 0 : 1;
/**
 * Where the first n values go in ascending order, equal ones in the order given: what a stable sort by value would give,
 * without a call back for every comparison. A float's bits sort as an unsigned number's do once its sign bit is turned
 * over, and a negative one's other bits as well. Sorted 11 bits at a time, from the lowest; a digit every key shares
 * leaves the order as it is.
 */
export function ascending(values: Float64Array, n: number): Uint32Array {
  const keys = new Float64Array(n);
  // -0 and 0 are the same to a sort.
  for (let i = 0; i < n; i++) keys[i] = values[i]! + 0;
  const bits = new Uint32Array(keys.buffer);
  const HIGH = 1 - LOW;
  for (let i = 0; i < n; i++) {
    const hi = bits[2 * i + HIGH]!;
    if (hi >>> 31) {
      bits[2 * i + HIGH] = ~hi;
      bits[2 * i + LOW] = ~bits[2 * i + LOW]!;
    } else bits[2 * i + HIGH] = hi | 0x80000000;
  }
  let order = new Uint32Array(n);
  for (let i = 0; i < n; i++) order[i] = i;
  let next = new Uint32Array(n);
  const counts = new Uint32Array(0x801);
  // The 64 bits as six digits: 0-10, 11-21 and 22-31 of the low half, then the same of the high one.
  for (const [half, shift] of [[LOW, 0], [LOW, 11], [LOW, 22], [HIGH, 0], [HIGH, 11], [HIGH, 22]]) {
    counts.fill(0);
    for (let i = 0; i < n; i++) {
      const digit = (bits[2 * i + half!]! >>> shift!) & 0x7ff;
      counts[digit + 1] = counts[digit + 1]! + 1;
    }
    if (counts.includes(n)) continue;
    for (let k = 1; k <= 0x800; k++) counts[k] = counts[k]! + counts[k - 1]!;
    for (let i = 0; i < n; i++) {
      const j = order[i]!;
      const digit = (bits[2 * j + half!]! >>> shift!) & 0x7ff;
      next[counts[digit]!] = j;
      counts[digit] = counts[digit]! + 1;
    }
    [order, next] = [next, order];
  }
  return order;
}
export function shapeOf(site: Site): Shape {
  return atOnce(designing(site));
}
/** shapeOf a step at a time, for slowly() to run: worked out at once, a design held a phone's page for 150 to 250 ms. */
export function* designing(site: Site): Generator<void, Shape> {
  const key = `${site.area} ${site.volume}`;
  const had = designs.get(key);
  if (had) return had;
  const shape = yield* design(site);
  // Another run may have finished it first, and what has that one keeps it.
  const first = designs.get(key);
  if (first) return first;
  for (const p of shape.climb) Object.freeze(p);
  for (const part of [shape.climb, shape.benches, shape.face, shape]) Object.freeze(part);
  designs.set(key, shape);
  // A few are kept: the one in hand, the last few picked, and the fixed ones some scenes are drawn on.
  if (designs.size > 6) designs.delete(designs.keys().next().value!);
  return shape;
}
function* design(site: Site): Generator<void, Shape> {
  // A square with round corners, of exactly the area asked for.
  let area = site.area;
  let half = 0;
  let corner = 0;
  const inward = (x: number, z: number) => {
    const u = half - Math.abs(x + half);
    const v = half - Math.abs(z);
    const apart = u - v;
    if (Math.abs(apart) < corner) {
      // Contours keep their corners' radius all the way up, as graded slopes do, so that a road can follow them round.
      const d = (u + v + Math.sqrt(2 * corner * corner - apart * apart)) / 2 - corner;
      if (d > 0) return d;
    }
    const qu = corner - u;
    const qv = corner - v;
    return qu > 0 && qv > 0 ? Math.min(corner - Math.hypot(qu, qv), Math.min(u, v)) : Math.min(u, v);
  };
  const hill = new Noise3(17);

  let pit = 0;
  let crest = 0;
  let slope = 3;
  /** Heights are multiplied by this. It is 1 unless even the steepest shape is too small for the volume. */
  let stretch = 1;
  let pitRun = 3;
  let run = 0;
  let zTop = 0;
  const runTo = (h: number) => slope * h + BENCH * Math.floor(Math.max(0, h - 1e-6) / RISE);
  const stepped = (d: number) => {
    if (d >= run) return crest + CROWN * (d - run);
    const period = slope * RISE + BENCH;
    const n = Math.floor(d / period);
    return Math.min(crest, n * RISE + Math.min(RISE, (d - n * period) / slope));
  };
  const swale = (d: number) => {
    const u = Math.abs((d % (slope * RISE + BENCH)) - slope * RISE - SWALE.at) / SWALE.half;
    return d < run && u < 1 ? SWALE.deep * (1 - u * u) ** 2 : 0;
  };
  /** How deep the rock channels down the front are cut. */
  const chute = (x: number, z: number, d: number) => {
    if (d >= run || x + half < Math.abs(z) || Math.abs(z) > half - corner) return 0;
    const off = Math.abs(z - CHUTE.at - CHUTE.every * Math.round((z - CHUTE.at) / CHUTE.every));
    // At the toe it runs out onto a nearly level apron, and from there into the ditch.
    return Math.min(CHUTE.deep, 0.32 * d) * clamp01((CHUTE.edge - off) / (CHUTE.edge - CHUTE.floor)) * (1 - smoothstep(run - 6, run, d));
  };
  /*
   * The haul road leaves the crown near the front and winds down round the landfill at one steady grade. Each side has
   * its own frame: `a` metres out from the middle of the footprint and `t` along the side, the way the road goes down.
   */
  const FRAMES = [
    { to: (a: number, t: number) => [a - half, t] },
    { to: (a: number, t: number) => [-t - half, a] },
    { to: (a: number, t: number) => [-a - half, -t] },
    { to: (a: number, t: number) => [t - half, -a] },
  ] as { to(a: number, t: number): [number, number] }[];
  /** The other way: a spot's `a` in side k's frame is axis(k), and its `t` is axis(k + 1). */
  const axis = (k: number, x: number, z: number) => {
    switch (k & 3) {
      case 0:
        return x + half;
      case 1:
        return z;
      case 2:
        return -x - half;
      default:
        return -z;
    }
  };
  const wide = (h: number) => ROAD * smoothstep(0, 3, h);
  /** How far in the road's outer edge is at a height: it moves over a bench gradually. */
  const edge = (h: number) => {
    const k = Math.round(h / RISE);
    return slope * h + (k ? BENCH * (k - 1 + smoothstep(-0.2, 0.2, h / RISE - k)) : 0);
  };
  const middle = (h: number) => edge(h) + wide(h) / 2;
  /** For each side it uses: where it comes onto the side and how high, and its height at the start and end of the next corner. */
  let legs: { t: number; h: number; turn: number; after: number }[] = [];
  const wind = () => {
    legs = [];
    for (let [t, h] = [zTop, crest]; h > 0 && legs.length < FRAMES.length; ) {
      // The corner starts sooner for a road that is farther in, and so for a higher one.
      let turn = h;
      for (let i = 0; i < 30; i++) turn += 0.5 * (Math.min(h, Math.max(0, h - GRADE * (half - corner - middle(turn) - t))) - turn);
      const after = Math.max(0, turn - TURNING * corner * (Math.PI / 2));
      legs.push({ t, h, turn, after });
      [t, h] = [middle(after) + corner - half, after];
    }
  };
  /** The road's width where road() last looked. */
  let width = 0;
  /** The road's height on the way in from the edge past a spot, and in `width` how wide it is there. */
  const road = (x: number, z: number, d: number): number => {
    const X = x + half;
    let k = Math.abs(X) >= Math.abs(z) ? (X >= 0 ? 0 : 2) : z >= 0 ? 1 : 3;
    let a = axis(k, x, z);
    let t = axis(k + 1, x, z);
    let h = 0;
    if (a - Math.abs(t) < corner && d > 0) {
      if (t < 0) {
        k = (k + 3) % 4;
        a = axis(k, x, z);
        t = axis(k + 1, x, z);
      }
      const leg = legs[k];
      const at = half - corner - d;
      if (leg) h = leg.turn - TURNING * corner * Math.min(Math.PI / 2, Math.max(0, Math.atan2(t - at, a - at)));
    } else {
      const leg = legs[k];
      if (leg) h = Math.min(leg.h, leg.h - GRADE * (t - leg.t));
    }
    width = h <= 0 ? 0 : wide(h) * (k ? 1 : smoothstep(zTop - 12, zTop + 4, t));
    return h <= 0 ? 0 : h;
  };
  const ground = (x: number, z: number, e: number) => {
    // A yard, level and drained, where the gas plant stands and trucks turn.
    const pad = smoothstep(20, 24, x) * (1 - smoothstep(60, 66, x)) * smoothstep(2, 6, z) * (1 - smoothstep(92, 102, z));
    const wild = smoothstep(20, 50, e) * (1 - pad);
    const ditch = 1.3 * clamp01(Math.min(e - 3, 10 - e) / 2.2);
    const way = 0.3 * smoothstep(11, 12.5, e) * (1 - smoothstep(19.5, 21, e));
    return -ditch + way + 0.35 * pad + wild * (1.9 * hill.noise(x / 60, 0, z / 60) + 0.3 * hill.noise(x / 11, 2, z / 11));
  };
  /** The finished surface d metres in, where the road there is h high and w wide. */
  const upon = (x: number, z: number, d: number, h: number, w: number) => {
    const at = edge(h);
    if (w > 0.01 && d > at && d < at + w) return stretch * h;
    const t = w > 0.01 && d > at ? d - w : d;
    // Where a swale meets a channel the deeper of the two is what there is.
    return stretch * stepped(t) - Math.max(swale(t), chute(x, z, t));
  };
  const finished = (x: number, z: number, d: number) => (d <= 0 ? ground(x, z, -d) : upon(x, z, d, road(x, z, d), width));
  const bottom = (x: number, z: number, d: number) => {
    if (d <= 0) return ground(x, z, -d);
    const toe = pit * pitRun;
    if (d < toe) return (-stretch * d) / pitRun;
    const settle = smoothstep(toe, toe + 15, d);
    return stretch * -pit + settle * (DECK * (d - toe) + (DECK * FOLD * tri(x / FOLD)) / 2);
  };

  /* The whole footprint on a grid, for its volume: where each spot is, and how far in. */
  let [xs, zs, ds] = [new Float64Array(0), new Float64Array(0), new Float64Array(0)];
  let count = 0;
  let each = 0;
  const lay = (N: number) => {
    // Rounded enough for the road, and no more than the smallest footprints have room for.
    half = Math.sqrt(area) / 2;
    corner = Math.min(45, half / 4);
    half = Math.sqrt((area + (4 - Math.PI) * corner * corner) / 4);
    const cell = (2 * half) / N;
    if (xs.length < N * N) [xs, zs, ds] = [new Float64Array(N * N), new Float64Array(N * N), new Float64Array(N * N)];
    count = 0;
    for (let j = 0; j < N; j++)
      for (let i = 0; i < N; i++) {
        const x = -2 * half + (i + 0.5) * cell;
        const z = -half + (j + 0.5) * cell;
        const d = inward(x, z);
        if (d <= 0) continue;
        xs[count] = x;
        zs[count] = z;
        ds[count++] = d;
      }
    // The grid's own count of the area is a fraction of a percent off, and so would its volumes be.
    each = area / count;
  };
  const aim = (h: number) => {
    crest = h;
    run = runTo(h);
    zTop = Math.min(40, half * 0.15);
    wind();
  };
  const holds = () => {
    let sum = 0;
    for (let i = 0; i < count; i++) sum += Math.max(0, finished(xs[i]!, zs[i]!, ds[i]!) - bottom(xs[i]!, zs[i]!, ds[i]!));
    return sum * each;
  };
  /** The highest it can go before its benches meet in the middle. */
  const peak = () => ((half - 0.3 * corner) * RISE) / (slope * RISE + BENCH);
  // A deeper pit first, then steeper sides. The area a site files is the ground with waste on it so far, and a design
  // can have more to come: one that no real slope would hold gets the footprint it needs.
  // Each measure of the volume is a step.
  const fits = function* (): Generator<void, boolean> {
    const first = Math.min(14, Math.max(3, (site.volume / area) * 0.28));
    for (slope of [3, 2.5, 2]) {
      pitRun = slope;
      for (const k of [1, 1.6, 2.4, 3.6, 5.4]) {
        pit = Math.min(first * k, half / slope / 2);
        aim(peak());
        if (holds() >= site.volume * 1.01) return true;
        yield;
      }
    }
    return false;
  };
  for (lay(70); !(yield* fits()); lay(70)) area *= 1.15;
  aim(peak());
  if (holds() >= site.volume) {
    let [lo, hi] = [0, peak()];
    for (let i = 0; i < 16; i++) {
      yield;
      const h = (lo + hi) / 2;
      aim(h);
      if (holds() < site.volume) lo = h;
      else hi = h;
    }
    yield;
    // Hardly any volume: the crown alone is too much, so the pit is shallower.
    if (holds() > site.volume * 1.002)
      for (let [a, b] = [0, pit], i = 0; i < 22; i++) {
        yield;
        pit = (a + b) / 2;
        if (holds() < site.volume) a = pit;
        else b = pit;
      }
  }
  yield;
  // The last fraction of a percent, measured on a finer grid, goes into the heights.
  lay(190);
  yield;
  // From here on only the scale of the heights changes. Every height is that scale times a part that doesn't, less or
  // plus a part that doesn't, so each spot's parts are worked out once.
  const foot = pit * pitRun;
  const [onRoad, rise, cut, inPit, floor] = [new Uint8Array(count), new Float64Array(count), new Float64Array(count), new Uint8Array(count), new Float64Array(count)];
  for (let i = 0; i < count; i++) {
    if ((i & 4095) === 4095) yield;
    const x = xs[i]!;
    const z = zs[i]!;
    const d = ds[i]!;
    // As finished() and bottom() have them.
    const h = road(x, z, d);
    const w = width;
    const at = edge(h);
    if (w > 0.01 && d > at && d < at + w) {
      onRoad[i] = 1;
      rise[i] = h;
    } else {
      const t = w > 0.01 && d > at ? d - w : d;
      rise[i] = stepped(t);
      cut[i] = Math.max(swale(t), chute(x, z, t));
    }
    if (d < foot) inPit[i] = 1;
    else floor[i] = smoothstep(foot, foot + 15, d) * (DECK * (d - foot) + (DECK * FOLD * tri(x / FOLD)) / 2);
  }
  const fin = (i: number) => (onRoad[i] ? stretch * rise[i]! : stretch * rise[i]! - cut[i]!);
  const bot = (i: number) => (inPit[i] ? (-stretch * ds[i]!) / pitRun : stretch * -pit + floor[i]!);
  for (let i = 0; i < 3; i++) {
    yield;
    let sum = 0;
    for (let j = 0; j < count; j++) sum += Math.max(0, fin(j) - bot(j));
    stretch *= site.volume / (sum * each);
  }
  yield;

  // The level at which a deck lies on the floor, and the one at which it is the crown.
  const [lowest, highest] = [-stretch * pit - DECK * pit * pitRun, stretch * (crest - CROWN * run)];
  const lean = (CROWN * stretch - DECK) / (highest - lowest);
  const tilt = DECK - lean * lowest;
  const deck = (x: number, z: number) => tilt * Math.max(0, inward(x, z));
  /** The level of a deck that passes a height, d metres in. */
  const levelOf = (y: number, d: number) => (y - tilt * d) / (1 + lean * d);
  const final = (x: number, z: number) => finished(x, z, inward(x, z));
  const base = (x: number, z: number) => bottom(x, z, inward(x, z));

  /* What lies under each level: every column starts to fill at one level and is full at another. */
  const [starts, ends, rates] = [new Float64Array(count), new Float64Array(count), new Float64Array(count)];
  for (let i = 0; i < count; i++) {
    const d = ds[i]!;
    const [a, b] = [bot(i), fin(i)];
    rates[i] = (1 + lean * d) * each;
    starts[i] = levelOf(a, d);
    ends[i] = levelOf(Math.max(a, b), d);
  }
  yield;
  const byStart = ascending(starts, count);
  yield;
  const byEnd = ascending(ends, count);
  yield;
  const low = starts[byStart[0]!]!;
  const high = ends[byEnd[count - 1]!]!;
  const LEVELS = 1200;
  const below = new Float64Array(LEVELS + 1);
  {
    let [a, b, rising, held] = [0, 0, 0, 0];
    for (let k = 0; k <= LEVELS; k++) {
      const level = low + ((high - low) * k) / LEVELS;
      for (let i = byStart[a]!; a < count && starts[i]! <= level; i = byStart[++a]!) (rising += rates[i]!), (held -= starts[i]! * rates[i]!);
      for (let i = byEnd[b]!; b < count && ends[i]! <= level; i = byEnd[++b]!) (rising -= rates[i]!), (held += ends[i]! * rates[i]!);
      below[k] = level * rising + held;
    }
  }
  const volume = below[LEVELS]!;
  /** Volume under a level, without the working face. */
  const under = (level: number) => {
    const t = clamp01((level - low) / (high - low)) * LEVELS;
    const k = Math.min(LEVELS - 1, Math.floor(t));
    return below[k]! + (below[k + 1]! - below[k]!) * (t - k);
  };

  const inside = Math.min(run + Math.max(94, run * 0.7), 2 * half + 30);
  const across = OUTSIDE + inside;
  // At the inner end of the block, so that trucks have the deck to turn on.
  // As far as the crown goes, where that is far enough to turn a truck in: past it the landfill's back slope begins.
  const deep = Math.min(across * 0.8, Math.max(across * 0.62, half - run - 4), 2 * half + 60);
  const face = { x: -Math.min(inside - FACE.x - 6, half), z: Math.max(FACE.z + FACE.high * FACE.run + 2, Math.min(64, deep * 0.4)) };
  const bump = (x: number, z: number) => {
    const u = Math.max(0, Math.abs(x - face.x) - FACE.x);
    const v = Math.max(0, Math.abs(z - face.z) - FACE.z);
    return Math.max(0, FACE.high - Math.hypot(u, v) / FACE.run);
  };
  const surface = (x: number, z: number, level: number, working = false) => {
    const d = inward(x, z);
    if (d <= 0) return ground(x, z, -d);
    return Math.max(bottom(x, z, d), Math.min(finished(x, z, d), level * (1 + lean * d) + tilt * d + (working ? bump(x, z) : 0)));
  };
  // The working face adds a little to the deck it stands on.
  const reach = FACE.high * FACE.run;
  const heap: { a: number; b: number; h: number; d: number }[] = [];
  for (let x = face.x - FACE.x - reach + 0.75; x < face.x + FACE.x + reach; x += 1.5)
    for (let z = face.z - FACE.z - reach + 0.75; z < face.z + FACE.z + reach; z += 1.5) {
      const h = bump(x, z);
      const d = inward(x, z);
      if (h > 0 && d > 0) heap.push({ a: bottom(x, z, d), b: finished(x, z, d), h, d });
    }
  const spot = (x: number, z: number, out: Float64Array) => {
    const d = inward(x, z);
    const h = road(x, z, d);
    const w = width;
    const e = edge(h);
    out[0] = d <= 0 ? ground(x, z, -d) : upon(x, z, d, h, w);
    out[1] = tilt * Math.max(0, d);
    out[2] = bump(x, z);
    out[3] = bottom(x, z, d);
    out[4] = d;
    out[5] = d > 0 && w > 1 ? Math.min(9, Math.abs(d - e - w / 2) / (w / 2)) : 9;
    out[6] = w > 0.01 && d > e ? Math.max(e, d - w) : d;
  };
  const extra = (level: number) =>
    heap.reduce((sum, c) => {
      const y = level * (1 + lean * c.d) + tilt * c.d;
      return sum + Math.max(c.a, Math.min(c.b, y + c.h)) - Math.max(c.a, Math.min(c.b, y));
    }, 0) * 2.25;

  const climb: [number, number, number][] = [];
  legs.forEach((leg, k) => {
    const add = (h: number, a: number, t: number) => {
      const [x, z] = FRAMES[k]!.to(a, t);
      if (h > 0) climb.push([x, h * stretch, z]);
    };
    const end = half - corner - middle(leg.turn);
    for (let t = leg.t; t < end; t += 6) {
      const h = leg.h - GRADE * (t - leg.t);
      add(h, half - middle(h), t);
    }
    for (let i = 0; i < 12; i++) {
      const angle = (i / 12) * (Math.PI / 2);
      const h = leg.turn - TURNING * corner * angle;
      const at = half - corner - middle(h);
      add(h, at + corner * Math.cos(angle), at + corner * Math.sin(angle));
    }
  });
  if (!climb.length) climb.push([0, 0, zTop]);
  climb.reverse();

  return {
    area,
    half,
    corner,
    pit: pit * stretch,
    crest: crest * stretch,
    slope: slope / stretch,
    run,
    terrace(x, z) {
      const d = inward(x, z);
      const h = road(x, z, d);
      const w = width;
      return w > 0.01 && d > edge(h) ? Math.max(edge(h), d - w) : d;
    },
    benches: { every: slope * RISE + BENCH, lip: slope * RISE, count: Math.floor(Math.max(0, crest - 1e-6) / RISE) },
    volume,
    across,
    deep,
    face,
    inward,
    final,
    base,
    lean,
    deck,
    bump,
    haul(x, z) {
      const d = inward(x, z);
      const h = road(x, z, d);
      const w = width;
      return d > 0 && w > 1 ? Math.min(9, Math.abs(d - edge(h) - w / 2) / (w / 2)) : 9;
    },
    spot,
    climb,
    around(out) {
      const line: [number, number][] = [];
      for (let x = -2 * half + corner; x < -corner; x += 12) line.push([x, half + out]);
      for (let k = 0; k <= 12; k++) {
        const a = ((12 - k) / 12) * (Math.PI / 2);
        line.push([-corner + (corner + out) * Math.cos(a), half - corner + (corner + out) * Math.sin(a)]);
      }
      for (let z = half - corner - 12; z > 0; z -= 12) line.push([out, z]);
      return line;
    },
    gateAt(level) {
      // Below grade the way in is over the edge of the pit, at the foot of the road.
      const over = ([x, y, z]: [number, number, number]) => {
        const d = inward(x, z);
        return y - Math.max(0, level * (1 + lean * d) + tilt * d);
      };
      const n = climb.findIndex((c) => over(c) >= 0);
      const [b, a] = [n < 0 ? climb.at(-1)! : climb[n]!, climb[n - 1]];
      if (!a) return [b[0], b[2], n < 0 ? climb.length : 0];
      const t = over(a) / (over(a) - over(b));
      return [a[0] + (b[0] - a[0]) * t, a[2] + (b[2] - a[2]) * t, n];
    },
    low,
    high,
    surface,
    levelAt(share, working = false) {
      const want = clamp01(share) * volume;
      let [lo, hi] = [low - (working ? FACE.high : 0), high];
      for (let i = 0; i < 40; i++) {
        const m = (lo + hi) / 2;
        if (under(m) + (working ? extra(m) : 0) < want) lo = m;
        else hi = m;
      }
      return (lo + hi) / 2;
    },
  };
}

/* ---------- What is drawn ---------- */

/** Texels up the layer table. Its first column is a layer's color as displayed, with soil seams in the alpha; its second its age in years over 100, and its heat. */
export const TEXELS = 1024;

/** The uniforms everything that stands on the surface shares. */
export interface Levels {
  uLevel: THREE.IUniform<number>;
  /** 1 while the working face is open. */
  uWork: THREE.IUniform<number>;
  /** The shape's `lean`. */
  uLean: THREE.IUniform<number>;
}
/** Attributes and code that put a vertex on the surface: `shown` is its height at the present level. */
const LEVEL_GLSL = `
attribute vec4 aLevel; // finished height, tilt of the deck, working face, top of the liner
attribute float aIn;
uniform float uLevel; uniform float uWork; uniform float uLean;
varying vec4 vLevel; varying float vIn;
float shownAt() {
  float lid = aIn > 0.0 ? uLevel * (1.0 + uLean * aIn) + aLevel.y + aLevel.z * uWork : 1e4;
  return max(aLevel.w, min(aLevel.x, lid));
}`;
const levels = (s: Shape, x: number, z: number): [number, number, number, number, number] => [s.final(x, z), s.deck(x, z), s.bump(x, z), s.base(x, z), s.inward(x, z)];

/** Lifts a material's vertices with the surface. The geometry's own y is a height above it. */
export function onSurface<M extends THREE.Material>(m: M, u: Levels, more?: { vertex?: string; varying?: string; fragment?: (source: string) => string; uniforms?: Record<string, THREE.IUniform>; key?: string }): M {
  m.customProgramCacheKey = () => `on-surface:${m.type}:${more?.key ?? ""}`;
  m.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, u, more?.uniforms);
    s.vertexShader = s.vertexShader
      .replace("#include <common>", `#include <common>\n${LEVEL_GLSL}\n${more?.varying ?? ""}`)
      .replace("#include <begin_vertex>", `#include <begin_vertex>\ntransformed.y += shownAt();\nvLevel = aLevel;\nvIn = aIn;\n${more?.vertex ?? ""}`);
    if (more?.fragment) s.fragmentShader = more.fragment(s.fragmentShader);
  };
  return m;
}

/** Gradient noise, each octave turned so that no grid shows, and fading out before its grain is finer than a pixel. */
export const GROUND_GLSL = `
vec2 gHash(vec2 p) {
  // Jarzynski and Olano's pcg2d (JCGT 2020). In whole numbers, since phones round a sine differently from one another.
  uvec2 v = uvec2(ivec2(p)) * 1664525u + 1013904223u;
  v.x += v.y * 1664525u; v.y += v.x * 1664525u;
  v ^= v >> 16u;
  v.x += v.y * 1664525u; v.y += v.x * 1664525u;
  v ^= v >> 16u;
  return vec2(v) * (2.0 / 4294967295.0) - 1.0;
}
float gNoise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  vec2 u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
  float n = mix(mix(dot(gHash(i), f), dot(gHash(i + vec2(1, 0)), f - vec2(1, 0)), u.x), mix(dot(gHash(i + vec2(0, 1)), f - vec2(0, 1)), dot(gHash(i + vec2(1, 1)), f - vec2(1, 1)), u.x), u.y);
  return clamp(0.5 + 0.72 * n, 0.0, 1.0);
}
const mat2 gTurn = mat2(0.76, 0.65, -0.65, 0.76);
float gGrain(vec2 p, float often) {
  float fine = max(length(dFdx(p)), length(dFdy(p))) * often;
  if (fine > 1.0) return 0.5;
  return mix(gNoise(gTurn * p * often) * 0.62 + gNoise(p * often * 2.1 + 9.0) * 0.38, 0.5, smoothstep(0.35, 1.0, fine));
}
/**
 * Tussocks and the clumps in them, 2.4, 1.1 and 0.5 m across: 0.66 on average. As with the grain below, each size is kept
 * until it is finer than a pixel on average, so that they still show at a low angle.
 */
float gSward(vec2 p) {
  const vec3 often = vec3(0.42, 0.9, 1.9);
  vec3 left = (1.0 - smoothstep(vec3(0.3), vec3(0.9), sqrt(length(dFdx(p)) * length(dFdy(p))) * often)) * vec3(0.28, 0.71, 0.33);
  float n = 0.66;
  if (left.x > 0.0) n += left.x * (gNoise(gTurn * p * often.x) - 0.5);
  if (left.y > 0.0) n += left.y * (gNoise(p * often.y + 9.0) - 0.5);
  if (left.z > 0.0) n += left.z * (gNoise(gTurn * p * often.z + 4.0) - 0.5);
  return n;
}
/** Grain on ground seen at a low angle, where a pixel covers far more of it one way than the other: kept until it is finer than a pixel on average. */
float gSpeck(vec2 p, float often) {
  float fine = sqrt(length(dFdx(p)) * length(dFdy(p))) * often;
  if (fine > 0.9) return 0.0;
  return (gNoise(gTurn * p * often) - 0.5) * smoothstep(0.9, 0.3, fine);
}
float gSoft(vec2 p) {
  // Turned off the axes and bent, or its widest octave shows as a chessboard.
  p = mat2(0.88, 0.47, -0.47, 0.88) * p;
  p += vec2(0.8, -0.6) * (gNoise(p * 0.61 + 41.0) - 0.5);
  return gNoise(p) * 0.44 + gNoise(gTurn * p * 2.3 + 5.0) * 0.33 + gNoise(gTurn * gTurn * p * 5.1 + 17.0) * 0.23;
}
/** Tumbled rock, one stone to a cell or so: how far inside its stone a spot is, and that stone's own two numbers. */
vec3 gStones(vec2 p) {
  vec2 i = floor(p), f = fract(p), who = vec2(0.0);
  float a = 8.0, b = 8.0;
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
    vec2 o = vec2(x, y), h = gHash(i + o) * 0.5 + 0.5;
    vec2 r = o + 0.1 + 0.8 * h - f;
    float d = dot(r, r);
    if (d < a) { b = a; a = d; who = h; } else if (d < b) b = d;
  }
  return vec3(sqrt(b) - sqrt(a), who);
}
float gBand(float v, float at, float half_) { return smoothstep(half_ + 0.35, half_ - 0.35, abs(v - at)); }`;

/**
 * A road of crushed stone. `gWay(at, c, lane, stone, soil, small, mid)`: `c` is metres from its middle and `lane` how far
 * out the middle of each lane is, 0 where there is one. Wheels press the stone in and carry soil onto it; loose stone
 * gathers between them and at the edges, and water stands in the low spots.
 */
const WAY_GLSL = `
vec3 gWay(vec2 at, float c, float lane, vec3 stone, vec3 soil, float small, float mid) {
  float off = abs(abs(c + 0.5 * (gSoft(at * 0.05 + 71.0) - 0.5)) - lane);
  float wheel = smoothstep(0.55, 0.15, abs(off - 0.98) + 0.22 * (small - 0.5));
  float patchy = gSoft(at * 0.11 + 37.0);
  vec3 loose = stone * vec3(0.92, 0.89, 0.83) * (0.72 + 0.56 * small);
  vec3 packed = mix(stone * 0.80, soil * 1.25, 0.25 + 0.55 * smoothstep(0.35, 0.65, patchy)) * (0.86 + 0.28 * small);
  vec3 way = mix(mix(loose, packed, 0.35 + 0.4 * smoothstep(0.4, 0.6, mid)), packed, wheel);
  return way * (1.0 - 0.20 * smoothstep(0.42, 0.72, patchy) - 0.16 * wheel * smoothstep(0.35, 0.6, gSoft(at * 0.19 + 3.0)));
}`;

function surfaceMaterial(shape: Shape, uniforms: Record<string, THREE.IUniform>, fenced: boolean) {
  const m = new THREE.MeshStandardMaterial({ roughness: 1 });
  m.name = "landfill-surface";
  const f1 = (v: number) => v.toFixed(2);
  const code = `
vec2 at = vAt.xz;
float lid = uLevel * (1.0 + uLean * max(0.0, vIn)) + vLevel.y + vLevel.z * uWork;
float shown = min(vLevel.x, lid);
bool outside = vIn <= 0.12;
bool lined = !outside && vLevel.w > shown - 0.02;
bool finished = !outside && !lined && vLevel.x <= lid + 0.04;
float big = gSoft(at * 0.021), mid = gSoft(at * 0.13 + 3.0), small = gGrain(at, 0.9), fine_ = gGrain(at, 3.7);
vec3 soil = mix(vec3(0.235, 0.165, 0.098), vec3(0.36, 0.27, 0.17), mid * 0.7 + small * 0.3) * (0.82 + 0.36 * fine_);
vec3 stone = mix(vec3(0.33, 0.30, 0.26), vec3(0.50, 0.46, 0.40), gGrain(at, 2.6)) * (0.8 + 0.4 * fine_);
// How dry a spot is. On the finished side the lips of the benches shed their water, and the swales and the foot of each
// slope below them take it.
float onBench = mod(vRun, uEvery) - uLip;
float side = step(0.0, vIn) * step(vRun, uRun - 0.5);
float shelf = side * step(0.0, onBench);
float swale = shelf * smoothstep(${f1(SWALE.half + 0.4)}, 0.3, abs(onBench - ${f1(SWALE.at)}));
float dry = 0.5 + (mid - 0.5) * 1.0 + (big - 0.5) * 0.8 + side * (1.0 - shelf) * 0.34 * (smoothstep(-uLip, 0.0, onBench) - 0.55) - 0.7 * swale;
// Fescue and clover, greener where it is wetter, with seed heads in the drier patches. In the USDA's aerial photographs
// of eight finished slopes, at landfills 1003582, 1004042 and 1007615, brightness varies by 2 to 6% over 10 to 40 m and by
// as much or more under 5 m, and green is 1.5 to 2.1 times blue.
vec3 grass = mix(vec3(0.060, 0.098, 0.038), vec3(0.128, 0.160, 0.072), smoothstep(0.0, 0.5, dry));
grass = mix(grass, vec3(0.225, 0.220, 0.118), smoothstep(0.45, 1.1, dry));
grass = mix(grass, vec3(0.31, 0.262, 0.160), smoothstep(0.50, 0.74, gSoft(at * 0.055 + 11.0)) * 0.36 * smoothstep(0.1, 0.6, dry));
// It grows in tussocks, each lit on one side.
float sward = gSward(at);
float blades = max(0.35, 0.04 + sward + 0.60 * fine_) * (1.0 + 0.55 * gSpeck(at, 4.3) + 0.65 * gSpeck(at, 9.7) + 0.75 * gSpeck(at, 23.0));
grass *= blades;
float wayRuts = 0.0, wayOn = 0.0;
vec3 wayStone = stone;
if (!outside && !lined && (!finished || (uRest < 1.0 && vRun > uRun - 3.0))) {
  // The way the trucks take across the deck.
  vec2 leg = uFace + vec2(${f1(FACE.x + FACE.high * FACE.run + 20)}, 4.0) - uGate;
  vec2 to = at - uGate;
  float off = length(to - leg * clamp(dot(to, leg) / max(1.0, dot(leg, leg)), 0.0, 1.0)) + 5.0 * (gSoft(at * 0.035 + 7.0) - 0.5);
  // Where they turn and back up to the face, on ground packed as hard as the road.
  float turning = length((at - uGate - leg - vec2(6.0, -1.0)) / vec2(20.0, 18.0)) + 0.5 * (mid - 0.5);
  wayRuts = max(smoothstep(1.5, 0.2, abs(off - 2.4)) * smoothstep(0.7, 1.1, turning), smoothstep(0.26, 0.0, abs(turning - 0.70)) * 0.7) * (0.45 + 0.8 * gSoft(at * 0.09 + 80.0));
  wayOn = max(smoothstep(7.5, 4.0, off + 1.6 * (small - 0.5)), smoothstep(1.12, 0.86, turning + 0.2 * (small - 0.5)));
  // Crushed stone with the soil the wheels carry onto it.
  wayStone = mix(stone * vec3(0.80, 0.76, 0.70), soil * 1.15, 0.28 + 0.5 * smoothstep(0.4, 0.7, gSoft(at * 0.07 + 30.0)) + 0.3 * smoothstep(1.2, 0.7, turning)) * mix(1.0, 0.78, wayRuts);
}
vec3 colour;
float rough = 0.95;
vec3 up = vNf;
float bumpy = 0.16;
float check_ = 0.0, crushed = 0.0;
if (outside) {
  float e = -vIn;
  colour = grass;
  // The drainage ditch: longer, wetter grass, and rock along its bottom.
  colour = mix(colour, vec3(0.058, 0.090, 0.036) * (0.7 + 0.6 * small) * blades, gBand(e, 6.5, 3.4) * 0.8);
  check_ = gBand(e, 6.5, 0.9 + 0.5 * mid) * smoothstep(0.40, 0.55, small * 0.6 + mid * 0.5);
  crushed = gBand(e + (mid - 0.5) * 0.9 + 0.7 * (small - 0.5), 16.0, 4.2);
  colour = mix(colour, gWay(at, e - 16.0, 2.05, stone, soil, small, mid), crushed);
  // The yard. Grass has crept a stride or so into its edges, and it widens out to meet the road.
  vec2 lot = at + 1.5 * (vec2(mid, small) - 0.5) + 0.7 * (fine_ - 0.5);
  float mouth = smoothstep(17.4, 18.6, lot.x) * smoothstep(${f1(YARD.mouth[0])}, ${f1(YARD.mouth[0] + 3)}, lot.y) * smoothstep(1.0, -1.0, lot.x + 0.75 * (lot.y - ${f1(YARD.mouth[1])}) - 18.5);
  float pad = max(mouth, smoothstep(${f1(YARD.x[0])}, ${f1(YARD.x[0] + 0.9)}, lot.x) * smoothstep(${f1(YARD.x[1])}, ${f1(YARD.x[1] - 0.9)}, lot.x) * smoothstep(${f1(YARD.z[0])}, ${f1(YARD.z[0] + 0.9)}, lot.y) * smoothstep(${f1(YARD.z[1])}, ${f1(YARD.z[1] - 0.9)}, lot.y));
  vec3 yard_ = stone * vec3(0.90, 0.86, 0.79) * (0.62 + 0.34 * big + 0.42 * small);
  // Fines wash into the low spots and hold the damp.
  yard_ *= 1.0 - 0.17 * smoothstep(0.50, 0.72, gSoft(at * 0.06 + 13.0));
  yard_ = mix(yard_, soil * 0.95, 0.30 * smoothstep(0.55, 0.75, gSoft(at * 0.10 + 63.0)));
  // The lane, by the distance from where the trailers' axles go. In the bends the tractors run up to 5 m wide of that.
  vec2 bend = abs(at - vec2(${f1((YARD.lane.x[0] + YARD.lane.x[1]) / 2)}, ${f1((YARD.lane.z[0] + YARD.lane.z[1]) / 2)})) - vec2(${f1((YARD.lane.x[1] - YARD.lane.x[0]) / 2 - YARD.lane.radius)}, ${f1((YARD.lane.z[1] - YARD.lane.z[0]) / 2 - YARD.lane.radius)});
  float lane = length(max(bend, 0.0)) + min(max(bend.x, bend.y), 0.0) - ${f1(YARD.lane.radius)};
  float corner = smoothstep(0.0, 4.0, min(bend.x, bend.y) + 3.0);
  // In from the road, and out to it.
  vec2 in_ = at - vec2(${f1(YARD.enter[0][0])}, ${f1(YARD.enter[0][1])}), leg_ = vec2(${f1(YARD.enter[1][0] - YARD.enter[0][0])}, ${f1(YARD.enter[1][1] - YARD.enter[0][1])});
  float way_ = length(in_ - leg_ * clamp(dot(in_, leg_) / dot(leg_, leg_), 0.0, 1.0));
  vec2 out_ = at - vec2(${f1(YARD.leave + 12)}, ${f1(YARD.lane.z[1] + 12)});
  float leave = out_.x < 0.0 && out_.y < 0.0 ? abs(length(out_) - 12.0) : 1e3;
  way_ = min(way_, leave);
  float used = max(smoothstep(-2.6, -1.2, lane) * smoothstep(1.8 + 5.0 * corner, 1.0 + 3.6 * corner, lane), smoothstep(3.4, 1.8, way_));
  vec3 driven = gWay(at, abs(lane) < way_ ? lane : way_, 0.0, stone, soil, small, mid);
  yard_ = mix(yard_, driven * 1.06, used * (0.55 + 0.35 * mid));
  // Weeds along the foot of the fence, where no mower reaches.
  vec2 wire = abs(at - vec2(${f1((YARD.fence.x[0] + YARD.fence.x[1]) / 2)}, ${f1((YARD.fence.z[0] + YARD.fence.z[1]) / 2)})) - vec2(${f1((YARD.fence.x[1] - YARD.fence.x[0]) / 2)}, ${f1((YARD.fence.z[1] - YARD.fence.z[0]) / 2)});
  float line_ = abs(length(max(wire, 0.0)) + min(max(wire.x, wire.y), 0.0));
  float weedy = smoothstep(0.75, 0.15, line_ + 0.6 * (small - 0.5)) * smoothstep(0.42, 0.62, mid) * ${f1(fenced ? 0.85 : 0)};
  yard_ = mix(yard_, grass * 0.9, weedy);
  colour = mix(colour, yard_, pad);
  crushed = max(crushed, pad * (1.0 - weedy));
} else if (lined) {
  up = vNb;
  float floor_ = smoothstep(uPit + 1.0, uPit + 4.0, vIn);
  // Sheets of black geomembrane, welded down the slope every 6.9 m, under a blanket of drainage gravel on the floor.
  float weld = gBand(mod(vAt.z, 6.9), 3.45, 0.12);
  colour = mix(vec3(0.016, 0.017, 0.019) * (0.8 + 0.6 * mid), vec3(0.06), weld * 0.6);
  rough = mix(0.5, 0.66, mid);
  vec3 bed = stone * 1.02;
  float trench = gBand(mod(vAt.x, ${f1(FOLD)}), 0.0, 0.9) + gBand(mod(vAt.x, ${f1(FOLD)}), ${f1(FOLD)}, 0.9);
  bed = mix(bed, vec3(0.62, 0.63, 0.62), clamp(trench, 0.0, 1.0) * 0.75);
  colour = mix(colour, bed, floor_);
  rough = mix(rough, 0.95, floor_);
  bumpy = mix(0.05, 0.2, floor_);
} else if (finished) {
  // Mown along the slope; sown last at the top, where soil and straw still show.
  // A batwing mower cuts 4.6 m at a pass, back and forth, so each pass lies over the other way from the last, and a thin
  // ridge of grass is missed between some of them.
  float pass = vRun / 4.6 + 0.20 * (gSoft(at * 0.018 + 90.0) - 0.5) + 0.05 * (mid - 0.5);
  float px_ = fwidth(vRun) / 4.6;
  float over = mod(floor(pass), 2.0);
  float missed = smoothstep(0.045 + px_, 0.02, min(fract(pass), 1.0 - fract(pass))) * smoothstep(0.42, 0.62, gSoft(vec2(at.y * 0.05, floor(pass) * 3.7)));
  colour = grass * mix(0.93, 1.09, over);
  colour = mix(colour, grass * vec3(0.72, 0.78, 0.70), missed * 0.8 * (1.0 - shelf));
  float fresh = smoothstep(12.0, 1.0, lid - shown + 16.0 * (mid - 0.5) + 7.0 * (small - 0.5)) * (1.0 - uRest);
  vec3 straw = mix(soil, vec3(0.44, 0.36, 0.19), smoothstep(0.4, 0.7, small) * 0.5);
  // New grass comes up in clumps, through straw blown on in tufts.
  straw *= 1.0 + 0.5 * gSpeck(at, 3.7) + 0.7 * gSpeck(at, 8.3) + 0.8 * gSpeck(at, 19.0);
  float sprout = smoothstep(0.50, 0.86, sward + 0.35 * (small - 0.5) + 0.9 * gSpeck(at, 6.1));
  colour = mix(colour, mix(straw, colour, 0.03 + 0.46 * sprout), fresh);
  colour = mix(colour, wayStone, wayOn * 0.85 * (1.0 - uRest) * smoothstep(uRun - 2.0, uRun + 3.0, vIn));
  // Rills: water that found a way down the slope before the grass closed over it, from partway down to the bench below.
  float foot = -onBench / uLip;
  float rill = 1.0 - abs(2.0 * gNoise(vec2(at.y * 0.21 + 0.9 * (gSoft(at * 0.045 + 23.0) - 0.5), vRun * 0.018 + 6.0)) - 1.0);
  float worn = side * (1.0 - shelf) * smoothstep(0.55, 0.66, gSoft(at * vec2(0.016, 0.03) + 33.0)) * smoothstep(1.0, 0.55, foot + 0.4 * (mid - 0.5));
  colour = mix(colour, soil * 0.82, smoothstep(0.955, 0.99, rill + 0.03 * (small - 0.5)) * worn * 0.8);
  // The track along each bench: two worn wheel lines with grass between them.
  float wheel = smoothstep(0.42, 0.12, abs(abs(onBench - 1.45) - 0.9) + 0.25 * (small - 0.5));
  colour = mix(colour, mix(soil, stone, 0.45) * 0.95, shelf * wheel * (0.45 + 0.5 * smoothstep(0.3, 0.6, mid)));
  // Silt lies along the bottom of the swale, and every so often a check of rock slows the water.
  colour = mix(colour, soil * 0.55, shelf * smoothstep(0.42, 0.1, abs(onBench - ${f1(SWALE.at)}) + 0.3 * (small - 0.5)) * smoothstep(0.45, 0.6, mid) * 0.6);
  check_ = shelf * smoothstep(1.35, 1.0, abs(onBench - ${f1(SWALE.at)}) + 0.5 * (small - 0.5)) * smoothstep(0.95, 0.65, abs(mod(at.y + 5.0 * big, 18.5) - 9.25) + 0.5 * (small - 0.5));
  colour = mix(colour, gWay(at, vRoad * ${f1(ROAD / 2)}, 2.9, stone, soil, small, mid), smoothstep(1.02, 0.88, vRoad + 0.16 * (small - 0.5)));
} else {
  up = vNl;
  // The face crosses the deck in lanes as wide as itself, one day's cell after another, and each evening the day's cell is
  // covered. So the age of the cover anywhere follows from where the face is now and how far it goes in a day.
  float lanes = (at.y - uFace.y) / ${f1(FACE.z * 2)} + 0.26 * (gSoft(at * 0.035 + 50.0) - 0.5) + 0.10 * (mid - 0.5) + 0.03 * (small - 0.5);
  float lane = floor(lanes + 0.5);
  // The middle of a face is pushed ahead of its sides, so each cell ends in a bow.
  float bow = 4.0 * (lanes - lane) * (lanes - lane);
  float ahead = (uFace.x - ${f1(FACE.x)} - at.x - 5.0 * bow + 9.0 * (gSoft(at * 0.05 + 60.0) - 0.5) + 2.0 * (small - 0.5)) / uPace;
  // Lanes nearer the front were filled before this one in the same lift. Those behind it, and what lies ahead of the
  // face, are the lift below, which is as many lanes older as the deck has.
  float since = lane * uLane + ahead;
  float below = step(since, 0.0);
  since += below * uLanes * uLane;
  // A few truckloads of soil cover a day's cell, and no two are quite alike. The blade that spreads them runs one into
  // the next along the lane.
  float load = (gNoise(vec2(since * 0.8, lane * 7.3)) - 0.5) * 1.1 + (gNoise(vec2(since * 0.45, lanes * 3.4 + lane * 5.1)) - 0.5) * 0.9;
  float kind = gNoise(vec2(since * 0.21 + 30.0, lane * 3.7 + 2.0));
  float track = gGrain(vec2(vAt.x * 0.09 + mid * 1.5, vAt.z * 0.9), 1.0);
  colour = soil * (1.0 + 0.30 * load) * mix(vec3(1.10, 0.98, 0.86), vec3(0.96, 0.985, 1.0), kind) * (0.80 + 0.36 * track);
  // Dug damp and dark, it dries pale within a week, and stays darker where water stands after rain.
  // Where no face is open, the last of it dried long ago.
  float days = since * 1.4 + 9.0 * (1.0 - uWork);
  colour *= mix(0.62, 1.04, smoothstep(0.0, 7.0, days));
  colour *= 1.0 - 0.20 * smoothstep(0.54, 0.70, gSoft(at * 0.045 + 21.0));
  // The dozer that spreads it works along the lane, a blade's width at a time, and leaves a ridge at the edge of each pass.
  float blade = at.y / 3.9 + 2.2 * (gSoft(at * 0.013 + 15.0) - 0.5) + 0.5 * (gSoft(at * 0.05 + 25.0) - 0.5) + 0.08 * (small - 0.5);
  float px_ = fwidth(blade);
  float spill = min(fract(blade), 1.0 - fract(blade));
  colour *= 0.94 + 0.13 * gNoise(vec2(floor(blade) * 5.3, at.x * 0.021 + floor(blade) * 1.7));
  colour *= 1.0 + (0.15 * smoothstep(0.10 + px_, 0.03, spill) - 0.12 * smoothstep(0.05, 0.0, abs(fract(blade) - 0.13) - px_)) * smoothstep(0.40, 0.68, gSoft(at * 0.036 + 55.0));
  // Along the joint between two lanes the surface dips, and stays damp.
  colour *= 1.0 - 0.13 * smoothstep(2.6, 0.2, (0.5 - abs(lanes - lane)) * ${f1(FACE.z * 2)} + 1.2 * (small - 0.5));
  // Weeds take hold in a season, in clumps that spread until they meet, and never on what packed hardest.
  float grown = smoothstep(60.0, 480.0, days) * 0.60 - 0.12 * load;
  float clump = 0.5 + (gSoft(at * 0.21 + 40.0) - 0.5) * 0.26 + (sward - 0.66) * 1.1 + (gSoft(at * 0.031 + 9.0) - 0.5) * 0.22;
  float weeds = smoothstep(-0.09, 0.10, grown - clump);
  // They are stripped with the old cover, for use again, a few days ahead of the face.
  weeds *= 1.0 - below * smoothstep(9.0, 6.0, -ahead + 2.0 * (small - 0.5)) * smoothstep(0.75, 0.55, abs(lanes));
  vec3 rank = mix(vec3(0.115, 0.135, 0.056), vec3(0.27, 0.235, 0.135), smoothstep(0.35, 0.7, gSoft(at * 0.075 + 70.0)) * 0.7);
  colour = mix(colour, rank * max(0.4, 0.23 + sward + 0.24 * fine_), weeds * 0.80);
  colour = mix(colour, wayStone, wayOn * 0.88);
  bumpy = 0.24;
}
// Rock channels carry the swales' water down the side, over an apron at the toe and into the ditch.
float across_ = abs(mod(at.y + ${f1(CHUTE.every / 2 - CHUTE.at)}, ${f1(CHUTE.every)}) - ${f1(CHUTE.every / 2)}) + 1.3 * (small - 0.5) + 0.5 * (mid - 0.5);
float down = finished ? side * smoothstep(uRun - 3.0, uRun - 5.0, vRun + 2.0 * mid) : outside ? smoothstep(-6.8, -6.2, vIn + small - 0.5) * uBenched : 0.0;
float rock = max(smoothstep(${f1(CHUTE.edge + 0.35)}, ${f1(CHUTE.edge - 0.1)}, across_) * down, check_) * smoothstep(1.0, 1.15, outside ? 9.0 : vRoad);
if (rock > 0.01) {
  vec2 q = at * 2.7 + 0.16 * vec2(small, fine_);
  vec3 s = gStones(q);
  float near_ = smoothstep(1.0, 0.4, max(length(dFdx(at)), length(dFdy(at))) * 2.7);
  vec2 broken = vec2(0.5);
  if (near_ > 0.01) {
    // Quarried rock comes in every size, and the small lies in the gaps of the large. Each stone is broken into flat faces.
    vec3 chip = gStones(q * 2.6 + 7.0);
    if (s.x < 0.13 + 0.10 * chip.y) s = vec3(min(chip.x * 0.8, 0.30), chip.yz);
    broken = mix(broken, gStones(q * 1.7 + 23.0 * s.yz).yz, near_);
  }
  vec3 riprap = mix(vec3(0.155, 0.15, 0.142), vec3(0.36, 0.345, 0.32), s.y * s.y) * mix(vec3(0.94, 0.98, 1.04), vec3(1.10, 0.98, 0.82), s.z) * (0.75 + 0.5 * fine_) * (0.78 + 0.44 * broken.x);
  // Dark between the stones, with silt and weeds caught in the quieter places.
  riprap *= mix(0.80, 0.22 + 0.85 * smoothstep(0.0, 0.34, s.x), near_);
  riprap = mix(riprap, mix(soil * 0.7, grass, smoothstep(0.45, 0.6, small)), smoothstep(0.50, 0.70, mid + 0.4 * (small - 0.5)) * 0.65);
  colour = mix(colour, riprap, rock);
  up = normalize(up + (vec3(s.y - 0.5, 0.0, s.z - 0.5) * 0.9 + vec3(broken.x - 0.5, 0.0, broken.y - 0.5) * 1.1) * rock * near_);
}
// Crushed stone an inch or two across. Where the camera is too far to tell one from the next, what is left is the speckle
// of handfuls of it.
if (crushed > 0.01) {
  float speck = 0.55 * gSpeck(at, 5.0) + 0.95 * gSpeck(at, 11.0) + 1.1 * gSpeck(at, 22.0);
  colour *= 1.0 + crushed * speck;
  float seen = crushed * smoothstep(0.030, 0.010, max(length(dFdx(at)), length(dFdy(at))));
  if (seen > 0.01) {
    vec3 s = gStones(at * 24.0);
    colour *= mix(vec3(1.0), mix(vec3(0.96, 0.98, 1.02), vec3(1.06, 0.99, 0.90), s.z) * (0.62 + 0.62 * s.y) * (0.34 + 0.86 * smoothstep(0.0, 0.32, s.x)), seen);
    up = normalize(up + vec3(s.y - 0.5, 0.0, s.z - 0.5) * 1.1 * seen);
  }
}
vec2 e_ = vec2(0.35, 0.0);
vec2 lean = 2.0 * vec2(gGrain(at + e_.xy, 0.9) - small, gGrain(at + e_.yx, 0.9) - small);
gUp = normalize(normalize(up) - vec3(lean.x, 0.0, lean.y) * bumpy * 2.0);
gRough = rough;
diffuseColor.rgb *= colour;`;
  // The site's own dimensions, to the centimetre as they were written into the code before, are given to it here, so that
  // every landfill draws with the one shader and another one picked starts without waiting for one to be made.
  const cm = (v: number) => ({ value: Number(f1(v)) });
  const site = {
    uEvery: cm(shape.benches.every),
    uLip: cm(shape.benches.lip),
    uRun: cm(shape.run),
    uPit: cm(shape.pit * shape.slope),
    uLanes: { value: Math.max(3, Math.round((2 * (shape.half - shape.run)) / (FACE.z * 2))) },
    uBenched: { value: shape.benches.count ? 1 : 0 },
  };
  return { m, code, site };
}

export interface BlockOptions {
  /** Draws methane moving through the cut toward these wells, and up them. */
  gas?: boolean;
  /** Vertices along the longer side. */
  grid?: number;
}
export interface Block {
  /** In metres, with the axes at the top of this file. */
  group: THREE.Group;
  uniforms: Levels & { uRest: THREE.IUniform<number>; uFlow: THREE.IUniform<number>; uPull: THREE.IUniform<number>; uTime: THREE.IUniform<number>; uGate: THREE.IUniform<THREE.Vector2> };
  /** Moves the surface to a level, and the trucks' way across the deck with it. */
  set(level: number, working: boolean): void;
  /** Two columns by TEXELS rows, from the lowest level to the highest. Set `needsUpdate` after writing. */
  strata: THREE.DataTexture;
  /** How deep the block goes. */
  floor: number;
  /** How much is buried in a working day, cubic metres, which sets how long ago each part of the deck was covered. */
  pace(perDay: number): void;
  /**
   * The ground under the steps of models/liner.ts, cut so many metres further forward than the waste: the clay's face and
   * what is below it. Its top stands `under` below the top of the liner system. Gives the group, to be drawn out along z.
   */
  apron(depth: number, under: (x: number) => number): THREE.Group;
  /** How near the cut is seen from, 0 to 1. Close up the years' colors give way to the waste's own. */
  near(share: number): void;
  /** Where wells stand along the cut, as x, and how far apart, for the gas drawn in it. */
  wells(xs: number[], spacing: number): void;
  dispose(): void;
}
/** `n + 1` even steps from a to b, with the nearest one moved onto each place in `on`. */
function lines(a: number, b: number, n: number, on: number[]): number[] {
  const step = (b - a) / n;
  const out = Array.from({ length: n + 1 }, (_, i) => (i === n ? b : a + step * i));
  let last = 0;
  for (const v of [...on].sort((p, q) => p - q)) {
    const i = Math.max(last + 1, Math.round((v - a) / step));
    if (v <= a || i >= n || Math.abs(out[i]! - v) > 0.8 * step) continue;
    out[i] = v;
    last = i;
  }
  return out;
}
export function makeBlock(shape: Shape, o: BlockOptions = {}): Block {
  return atOnce(blocking(shape, o));
}
/** makeBlock() a few rows of its ground a step, for a page that builds it between frames: at once, it took 25 to 50 ms in bun. */
export function* blocking(shape: Shape, o: BlockOptions = {}): Generator<void, Block> {
  const group = new THREE.Group();
  group.name = "landfill";
  const strata = new THREE.DataTexture(new Uint8Array(2 * TEXELS * 4), 2, TEXELS);
  strata.magFilter = strata.minFilter = THREE.LinearFilter;
  strata.colorSpace = THREE.NoColorSpace;
  const uniforms = {
    uLevel: { value: shape.low },
    uWork: { value: 0 },
    uLean: { value: shape.lean },
    uRest: { value: 0 },
    /** Metres the face goes in a working day, and the working days it takes to cross the deck. */
    uPace: { value: 7 },
    uLane: { value: 60 },
    uFlow: { value: 0 },
    uPull: { value: 0 },
    uTime: { value: 0 },
    uGate: { value: new THREE.Vector2() },
  };
  const [x0, x1, z0, z1] = [OUTSIDE - shape.across, OUTSIDE, 0, shape.deep];
  const nx = Math.min(o.grid ?? 250, Math.ceil(shape.across / 1.1));
  const nz = Math.max(20, Math.round((nx * shape.deep) / shape.across));
  // An even grid, with its nearest lines moved onto the edges of the benches, swales and rock channels.
  const { every, lip, count: steps } = shape.benches;
  const folds = Array.from({ length: steps }, (_, n) => [0, SWALE.at - SWALE.half, SWALE.at, BENCH].map((u) => -(n * every + lip + u))).flat();
  const xs = lines(x0, x1, nx, [...folds, ...folds.map((x) => x - ROAD), 0, -shape.run, -shape.run - ROAD]);
  const zs = lines(z0, z1, nz, Array.from({ length: 1 + Math.floor(z1 / CHUTE.every) }, (_, k) => [-CHUTE.edge, -CHUTE.floor, CHUTE.floor, CHUTE.edge].map((u) => CHUTE.at + CHUTE.every * k + u)).flat());

  /* The surface. */
  const count = (nx + 1) * (nz + 1);
  // The working face tilts the deck only while it is open, so its slope is kept apart from the deck's.
  const tip = new Float32Array(count * 2);
  const W = new Float32Array(count);
  const [pos, nf, nl, nb, lev, ins, way] = [new Float32Array(count * 3), new Float32Array(count * 3), new Float32Array(count * 3), new Float32Array(count * 3), new Float32Array(count * 4), new Float32Array(count), new Float32Array(count * 2)];
  const F = new Float32Array(count);
  const L = new Float32Array(count);
  const B = new Float32Array(count);
  // Spot (i, j) is number j * row + i.
  const row = nx + 1;
  const part = new Float64Array(7);
  for (let j = 0; j <= nz; j++) {
    if (j % 16 === 15) yield;
    for (let i = 0; i <= nx; i++) {
      const x = xs[i]!;
      const z = zs[j]!;
      const k = j * row + i;
      shape.spot(x, z, part);
      const [f, deck, bump, base] = [part[0]!, part[1]!, part[2]!, part[3]!];
      F[k] = f;
      L[k] = deck;
      B[k] = base;
      W[k] = bump;
      pos[k * 3] = x;
      pos[k * 3 + 2] = z;
      lev[k * 4] = f;
      lev[k * 4 + 1] = deck;
      lev[k * 4 + 2] = bump;
      lev[k * 4 + 3] = base;
      ins[k] = part[4]!;
      way[k * 2] = part[5]!;
      way[k * 2 + 1] = part[6]!;
    }
  }
  yield;
  /** The normal of the heights `h` at spot k, from its neighbours on either side, `across` and `along` metres apart. */
  const slope = (h: Float32Array, out: Float32Array, k: number, west: number, east: number, south: number, north: number, across: number, along: number) => {
    const dx = (h[east]! - h[west]!) / across;
    const dz = (h[north]! - h[south]!) / along;
    const m = Math.hypot(dx, 1, dz);
    out[k * 3] = -dx / m;
    out[k * 3 + 1] = 1 / m;
    out[k * 3 + 2] = -dz / m;
  };
  // The size of index three would choose for these: 32 bits once the last spot's number reaches 65535.
  const wide = count > 65535;
  const index = new (wide ? Uint32Array : Uint16Array)(nx * nz * 6);
  let n = 0;
  for (let j = 0; j <= nz; j++) {
    if (j % 32 === 31) yield;
    for (let i = 0; i <= nx; i++) {
      const k = j * row + i;
      const [a, b, c, d] = [Math.max(0, i - 1), Math.min(nx, i + 1), Math.max(0, j - 1), Math.min(nz, j + 1)];
      const [west, east, south, north] = [j * row + a, j * row + b, c * row + i, d * row + i];
      const across = xs[b]! - xs[a]!;
      const along = zs[d]! - zs[c]!;
      slope(F, nf, k, west, east, south, north, across, along);
      slope(L, nl, k, west, east, south, north, across, along);
      slope(B, nb, k, west, east, south, north, across, along);
      tip[k * 2] = (W[east]! - W[west]!) / across;
      tip[k * 2 + 1] = (W[north]! - W[south]!) / along;
      if (i < nx && j < nz) {
        index[n++] = k;
        index[n++] = k + row;
        index[n++] = k + 1;
        index[n++] = k + 1;
        index[n++] = k + row;
        index[n++] = k + row + 1;
      }
    }
  }
  yield;
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(pos, 3));
  g.setAttribute("normal", new THREE.BufferAttribute(nf, 3));
  g.setAttribute("aNl", new THREE.BufferAttribute(nl, 3));
  g.setAttribute("aNb", new THREE.BufferAttribute(nb, 3));
  g.setAttribute("aTip", new THREE.BufferAttribute(tip, 2));
  g.setAttribute("aLevel", new THREE.BufferAttribute(lev, 4));
  g.setAttribute("aIn", new THREE.BufferAttribute(ins, 1));
  g.setAttribute("aWay", new THREE.BufferAttribute(way, 2));
  g.setIndex(wide ? new THREE.Uint32BufferAttribute(index, 1) : new THREE.Uint16BufferAttribute(index, 1));
  const { m, code, site } = surfaceMaterial(shape, uniforms, !!o.gas);
  const face = { value: new THREE.Vector2(shape.face.x, shape.face.z) };
  onSurface(m, uniforms, {
    // The same for every site: its own dimensions are uniforms.
    key: code,
    uniforms: { uRest: uniforms.uRest, uPace: uniforms.uPace, uLane: uniforms.uLane, uFace: face, uGate: uniforms.uGate, ...site },
    varying: "attribute vec3 aNl; attribute vec3 aNb; attribute vec2 aWay; attribute vec2 aTip;\nvarying vec3 vNf; varying vec3 vNl; varying vec3 vNb; varying vec3 vAt; varying float vRoad; varying float vRun;",
    vertex: "vNf = normal; vNl = normalize(vec3(aNl.x / aNl.y - aTip.x * uWork, 1.0, aNl.z / aNl.y - aTip.y * uWork)); vNb = aNb; vAt = transformed; vRoad = aWay.x; vRun = aWay.y;",
    fragment: (s) =>
      s
        .replace(
          "#include <common>",
          `#include <common>
uniform float uLevel; uniform float uWork; uniform float uLean; uniform float uRest; uniform float uPace; uniform float uLane; uniform vec2 uFace; uniform vec2 uGate; uniform mat3 normalMatrix;
uniform float uEvery; uniform float uLip; uniform float uRun; uniform float uPit; uniform float uLanes; uniform float uBenched;
varying vec4 vLevel; varying float vIn; varying vec3 vNf; varying vec3 vNl; varying vec3 vNb; varying vec3 vAt; varying float vRoad; varying float vRun;
${GROUND_GLSL}
${WAY_GLSL}
vec3 gUp; float gRough;`,
        )
        .replace("#include <color_fragment>", `#include <color_fragment>\n${code}`)
        .replace("#include <roughnessmap_fragment>", "float roughnessFactor = gRough;")
        .replace("#include <normal_fragment_maps>", "normal = normalize(normalMatrix * gUp);"),
  });
  const top = new THREE.Mesh(g, m);
  top.name = "surface";
  top.castShadow = top.receiveShadow = true;
  top.frustumCulled = false;
  top.customDepthMaterial = onSurface(new THREE.MeshDepthMaterial({ depthPacking: THREE.RGBADepthPacking }), uniforms, { key: "depth" });
  group.add(top);

  yield;
  /* The cut sides. Each is drawn in its own plane and turned into place. */
  let lowest = Infinity;
  for (const v of B) lowest = Math.min(lowest, v);
  const floor = lowest - Math.max(9, (shape.crest + shape.pit) * 0.22);
  const WELLS = 24;
  // The cut is drawn from behind its own axes, where x runs the other way.
  const wellAt = { value: new Float32Array(WELLS).fill(1e6) };
  const spread = { value: 50 };
  const near = { value: 0 };
  const declare = `
varying vec4 vLevel; varying float vIn;
uniform sampler2D uStrata; uniform vec2 uSpan; uniform float uLevel; uniform float uWork; uniform float uLean; uniform float uTime; uniform float uFlow; uniform float uPull;
uniform float uWells[${WELLS}]; uniform float uSpread; uniform float uFloor; uniform float uNear; uniform float uPipes;
/** Noise drawn out along beds, "often" steps a metre along them and across. It is sheared, or its grid shows as upright streaks. */
float beds(vec2 p, vec2 often) { return wasteNoise(vec2(p.x * often.x + p.y * often.y * 0.73, p.y * often.y)); }
/** Lumps pressed together: how far a point is from the nearest join, and which lump it is in. */
vec2 clods(vec2 p) {
  vec2 i = floor(p), f = p - i;
  float a = 8.0, b = 8.0, who = 0.0;
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
    vec2 o = vec2(x, y);
    float h = wasteHash(i + o);
    vec2 r = o + vec2(0.1) + 0.8 * vec2(h, fract(h * 17.0)) - f;
    float d = dot(r, r);
    if (d < a) { b = a; a = d; who = h; } else if (d < b) b = d;
  }
  return vec2(sqrt(b) - sqrt(a), fract(who * 7.0));
}
/** Stones in a clay bank: a cell each, most of them empty. How far inside a stone a point is, and which one it is. */
vec2 cobble(vec2 p) {
  vec2 i = floor(p), f = p - i;
  float k = wasteHash(i + 40.0);
  vec2 q = f - 0.5 - 0.22 * (vec2(wasteHash(i + 7.0), wasteHash(i + 19.0)) - 0.5);
  q = mat2(cos(k * 9.0), sin(k * 9.0), -sin(k * 9.0), cos(k * 9.0)) * q * vec2(1.0, 1.35 + k);
  // Broken stone, not eggs: its edge is knocked about.
  float wide = 0.05 + (0.34 * fract(k * 7.3) * fract(k * 7.3)) * (0.72 + 0.56 * wasteNoise(p * 3.3 + k * 9.0));
  return vec2(fract(k * 3.7) < 0.45 ? -1.0 : wide - length(q), fract(k * 5.1));
}
float gBand(float v, float at, float half_) { return smoothstep(half_ + 0.35, half_ - 0.35, abs(v - at)); }`;
  const gasCode = o.gas
    ? `
  // Every cubic metre makes gas and every well draws it from the ground halfway to the next one. What crosses a ring at r
  // was made outside it, so gas moves at (R² − r²) / 2r, and R² − r² of any parcel grows by the same factor each second.
  float near_ = 1e6;
  for (int i = 0; i < ${WELLS}; i++) near_ = min(near_, abs(at.x - uWells[i]));
  float part = clamp(near_ / uSpread, 0.0, 0.995);
  float parcel = log(1.0 - part * part) - uFlow;
  float level_ = (at.y + 1.1 * wasteNoise(at.xy * vec2(0.07, 0.04))) / max(1.5, px * 4.2);
  float row = floor(level_);
  float lot = fract(row * 0.6180340);
  // A bright head toward the well and a tail behind it.
  float f_ = fract(parcel * 0.8 + lot);
  float line = smoothstep(1.0, 0.94, f_) * pow(f_, 3.0);
  float thin = exp(-pow((fract(level_) - 0.5) * 5.0, 2.0));
  float drawn = smoothstep(1.0, 4.0, at.y - vLevel.w) * smoothstep(1.0, 5.0, shown - at.y);
  glow += mix(tint, vec3(1.0, 0.86, 0.55), 0.6) * line * thin * drawn * uPull * (0.5 + 1.4 * heat) * smoothstep(0.99, 0.6, part);`
    : "";
  const cut = cutMaterial({
    declare,
    uniforms: { ...uniforms, uStrata: { value: strata }, uSpan: { value: new THREE.Vector2(shape.low, 1 / (shape.high - shape.low)) }, uWells: wellAt, uSpread: spread, uFloor: { value: floor }, uNear: near,
      // How far in the drainage pipes on the floor begin, to the decimetre as it was written into the code before.
      uPipes: { value: Number((shape.pit * shape.slope + 4).toFixed(1)) },
    },
    // The site's own numbers are uniforms, here as in the fragment shader, so that the shader is the same for every site.
    vertexDeclare: `${LEVEL_GLSL}\nuniform float uFloor;`,
    // A column of two: its foot stands on the block's floor and its head on the surface, or at 2 where the steps of models/liner.ts begin.
    vertex: "transformed.y = position.y > 1.5 ? aLevel.x : position.y > 0.5 ? shownAt() : uFloor;\nvLevel = aLevel;\nvIn = aIn;",
    aged: "texture2D(uStrata, vec2(0.75, ((vCutAt.y - vLevel.y) / (1.0 + uLean * max(0.0, vIn)) - uSpan.x) * uSpan.y)).r * 100.0",
    shade: `
float px = max(fwidth(at.y), 0.001);
float k_ = 1.0 + uLean * max(0.0, vIn);
float lid = uLevel * k_ + vLevel.y + vLevel.z * uWork;
float shown = vIn > 0.0 ? max(vLevel.w, min(vLevel.x, lid)) : vLevel.x;
float under = vLevel.w - at.y;
float blot = wasteNoise(at.xy * vec2(0.09, 0.4)) * 0.6 + wasteNoise(at.xy * vec2(0.5, 1.7)) * 0.4;
float grit = wasteNoise(at.xy * 3.1);
vec3 dirt = mix(vec3(0.20, 0.135, 0.078), vec3(0.31, 0.225, 0.135), blot) * (0.84 + 0.3 * grit);
if (under > 0.0) {
  // Native ground, down through loam and till to bedded shale.
  float y = at.y + 1.6 * (wasteNoise(vec2(at.x * 0.02, 1.0)) - 0.5) + 0.5 * (wasteNoise(vec2(at.x * 0.13, 4.0)) - 0.5);
  float bed = beds(vec2(at.x, y), vec2(0.03, 1.5)) * 0.6 + beds(vec2(at.x, y), vec2(0.11, 4.3)) * 0.4;
  vec3 till = mix(vec3(0.235, 0.165, 0.098), vec3(0.33, 0.25, 0.155), blot) * (0.86 + 0.26 * grit);
  vec3 shale = mix(vec3(0.105, 0.10, 0.098), vec3(0.205, 0.195, 0.18), bed) * (0.9 + 0.2 * grit);
  float rock_ = smoothstep(-0.57, -0.59, y / abs(uFloor));
  // Close to, till is grit and cobbles in clay, and clay that was rolled in 150 mm lifts shows each of them.
  float fine_ = 1.0 - smoothstep(0.012, 0.05, px);
  float grain_ = wasteNoise(at.xy * 23.0) * 0.6 + wasteNoise(at.xy * 61.0) * 0.4;
  if (fine_ > 0.0) {
    vec2 big_ = cobble(at.xy * 3.1), small_ = cobble(at.xy * 9.7 + 5.0);
    float bpx = px * 3.1;
    vec3 stoneOf = mix(vec3(0.17, 0.165, 0.155), vec3(0.36, 0.33, 0.28), big_.y) * (0.75 + 0.5 * grain_);
    vec3 pebble_ = mix(vec3(0.14, 0.13, 0.12), vec3(0.40, 0.36, 0.30), small_.y);
    vec3 close_ = till * (0.62 + 0.76 * grain_);
    close_ = mix(close_, pebble_, smoothstep(0.0, bpx * 3.0 + 0.02, small_.x));
    close_ = mix(close_, close_ * 0.62, smoothstep(-0.035, 0.0, big_.x));
    // Lit from above: a stone standing out of the bank is paler along its top.
    close_ = mix(close_, stoneOf * (0.78 + 0.5 * wasteNoise(at.xy * 14.0)), smoothstep(0.0, bpx + 0.01, big_.x));
    till = mix(till, close_, fine_);
    // Shale parts along its beds, some a finger thick and some a hand, and breaks off across them in short steps.
    float v_ = y + 0.05 * wasteNoise(vec2(at.x * 0.7, y * 2.0)) + 0.014 * wasteNoise(vec2(at.x * 5.0, y * 6.0));
    float bed_ = v_ * 17.0 + 5.0 * wasteNoise(vec2(3.0, v_ * 3.1)) + 1.6 * wasteNoise(vec2(9.0, v_ * 11.0));
    float plate_ = floor(bed_);
    float leaf_ = beds(vec2(at.x, v_), vec2(0.9, 46.0)) * 0.6 + beds(vec2(at.x, v_), vec2(3.1, 110.0)) * 0.4;
    // Where a bed has come away the one under it stands out in the light and the one over it throws a shadow.
    float gone_ = smoothstep(0.48, 0.54, wasteNoise(vec2(at.x * (0.5 + wasteHash(vec2(plate_, 2.0))) + plate_ * 13.0, plate_ * 3.0)));
    float edge_ = fract(bed_);
    float shade_ = mix(1.0, 0.55 + 0.45 * smoothstep(0.0, 0.5, 1.0 - edge_), gone_) * (1.0 + 0.22 * (1.0 - gone_) * smoothstep(0.75, 1.0, edge_));
    // Upright joints break each bed into blocks, and stop where it does.
    float along_ = (at.x + 0.03 * wasteNoise(at.yx * 9.0)) * (1.4 + 2.6 * wasteHash(vec2(plate_, 5.0))) + 31.0 * wasteHash(vec2(plate_, 6.0));
    float block_ = wasteHash(vec2(plate_, floor(along_)));
    float joint_ = smoothstep(0.012 + 3.0 * px, 0.004, fract(along_)) * step(0.62, block_);
    float part_ = smoothstep(0.05 + 13.0 * px, 0.02, edge_) * wasteHash(vec2(plate_, 8.0)) * smoothstep(0.25, 0.6, beds(vec2(at.x, plate_), vec2(1.3, 1.0)));
    shale *= mix(1.0, (0.42 + 0.56 * leaf_ + 0.20 * block_ + 0.34 * wasteHash(vec2(plate_, 7.0)) + 0.22 * grain_) * shade_ * (1.0 - 0.5 * max(joint_, part_)), fine_);
  }
  cut = mix(till, shale, rock_);
  // The waste's picture gives its slopes to everything on the cut. Soil has its own.
  cF = vec4(0.5 + 0.10 * (grain_ - 0.5) * fine_, 0.5 + 0.10 * (wasteNoise(at.yx * 23.0) - 0.5) * fine_, 0.97, cF.a);
  if (vIn <= 0.0) cut = mix(vec3(0.075, 0.055, 0.034), cut, smoothstep(0.25, 0.65, under));
  else {
    // The liner system from the top: drainage gravel, geomembrane, compacted clay. The membrane is 1.5 mm thick and is drawn a pixel wide.
    // Close to, the sheet itself is there to be seen (models/liner.ts).
    float sheet_ = max(0.09, px * 1.3) * (1.0 - uNear);
    vec3 clay = vec3(0.245, 0.17, 0.115) * (0.9 + 0.16 * grit) * mix(1.0, 0.86 + 0.28 * grain_, fine_);
    if (fine_ > 0.0) {
      // Six lifts of clods no wider than three inches, kneaded together by the feet of the roller, with a little gravel no
      // wider than one: the limits in Minnesota's guidance on soil construction, w-sw5-07.
      float deep_ = (under - 0.6 + 0.05 * (wasteNoise(vec2(at.x * 1.6, 9.0)) - 0.5) + 0.03 * (wasteNoise(vec2(at.x * 6.1, 3.0)) - 0.5)) / 0.15;
      float lift_ = floor(deep_), in_ = fract(deep_);
      vec2 lump_ = vec2(at.x + 0.2 * under, under * 1.8) + 0.03 * vec2(wasteNoise(at.xy * 31.0), wasteNoise(at.yx * 29.0));
      vec2 clod_ = clods(lump_ * 15.0), crumb_ = clods(lump_ * 37.0 + 3.0);
      // Most joins closed under the roller.
      float open_ = smoothstep(0.52, 0.74, wasteNoise(at.xy * vec2(3.7, 7.9) + 70.0));
      vec2 grit_ = cobble(at.xy * 30.0 + 9.0);
      float knead_ = wasteNoise(at.xy * vec2(4.7, 9.1) + 17.0 * lift_);
      // Where one lift meets the next the clods are pressed flat, and here and there the join is open.
      float join_ = smoothstep(0.07 + 7.0 * px, 0.02, min(in_, 1.0 - in_)) * smoothstep(0.38, 0.62, beds(at.xy, vec2(2.3, 3.1)));
      // The smears a bucket's teeth left down the face, where it last came by.
      float teeth_ = mix(0.5, wasteNoise(vec2((at.x + 0.12 * under) * 15.0, under * 0.9)) * 0.6 + wasteNoise(vec2((at.x + 0.12 * under) * 47.0, under * 1.7)) * 0.4, smoothstep(0.45, 0.62, wasteNoise(vec2(at.x * 0.8, 4.0))));
      float shade_ = (0.88 + 0.18 * wasteHash(vec2(lift_, 3.0))) * (0.90 + 0.2 * knead_) * (0.90 + 0.13 * clod_.y + 0.10 * crumb_.y) * (1.0 - 0.17 * open_ * smoothstep(0.16, 0.0, clod_.x)) * (0.80 + 0.40 * wasteNoise(at.xy * 90.0)) * (0.93 + 0.14 * teeth_) * (1.0 - 0.34 * join_);
      clay *= mix(1.0, shade_, fine_);
      // Rust along old roots and cracks.
      clay = mix(clay, clay * vec3(1.10, 0.92, 0.74), 0.6 * fine_ * smoothstep(0.62, 0.80, wasteNoise(at.xy * vec2(1.3, 3.1) + 50.0) + 0.22 * (clod_.y - 0.5) + 0.22 * (crumb_.y - 0.5)));
      clay = mix(clay, mix(vec3(0.13, 0.12, 0.11), vec3(0.32, 0.29, 0.24), fract(grit_.y * 7.0)) * (0.8 + 0.4 * grain_), fine_ * step(0.72, grit_.y) * smoothstep(0.02, 0.10 + 15.0 * px, grit_.x));
      cF.xy += fine_ * vec2(0.34 * (teeth_ - 0.5) + 0.12 * (clod_.y - 0.5) + 0.14 * (crumb_.y - 0.5), 0.16 * (knead_ - 0.5));
    }
    vec3 gravel = mix(vec3(0.30, 0.28, 0.25), vec3(0.56, 0.53, 0.47), smoothstep(0.25, 0.75, wasteNoise(at.xy * 7.0)));
    cut = mix(cut, clay, 1.0 - smoothstep(1.5, 1.5 + px, under));
    cut = mix(cut, vec3(0.008), 1.0 - smoothstep(0.6 + sheet_, 0.6 + sheet_ + px * 0.5, under));
    cut = mix(cut, gravel, 1.0 - smoothstep(0.6, 0.6 + px * 0.5, under));
    // Perforated pipe at the bottom of each fold.
    vec2 toPipe = vec2(abs(mod(at.x + ${(FOLD / 2).toFixed(1)}, ${FOLD.toFixed(1)}) - ${(FOLD / 2).toFixed(1)}), under - 0.3);
    cut = mix(cut, vec3(0.012), smoothstep(0.2 + px * 0.5, 0.2, length(toPipe)) * step(uPipes, vIn));
  }
  old = 0.0;
} else {
  // Buried lifts have settled unevenly, so no seam is straight.
  float sag = 1.3 * (wasteNoise(vec2(at.x * 0.043, at.y * 0.05)) - 0.5) + 0.7 * (wasteNoise(vec2(at.x * 0.15, at.y * 0.21)) - 0.5) + 0.22 * (wasteNoise(at.xy * vec2(0.6, 0.9)) - 0.5);
  // What lies on the liner has nothing under it to sink into.
  sag *= smoothstep(0.0, 5.0, -under);
  float v = ((at.y - vLevel.y + sag) / k_ - uSpan.x) * uSpan.y;
  vec4 lay = texture2D(uStrata, vec2(0.25, v));
  float heat = texture2D(uStrata, vec2(0.75, v)).g;
  vec3 tint = pow(lay.rgb, vec3(2.2));
  // Lifts and loads a truck wide show from afar, where the shreds are finer than a pixel.
  float load_ = wasteNoise(at.xy * vec2(0.13, 0.62) + 3.0) * 0.55 + wasteNoise(at.xy * vec2(0.55, 1.5) + 8.0) * 0.45;
  float far_ = dot(texture2D(cMap, cUv * vec2(0.17, 0.24) + 0.11).rgb, vec3(0.33));
  float tone = clamp(dot(cut, vec3(0.33)) / 0.085, 0.35, 2.4) * (0.5 + 0.55 * load_ + 0.45 * clamp(far_ / 0.09, 0.3, 2.4));
  // The year's color lies on the waste as a wash: its shreds, sheets and shadows stay.
  cut = mix(tint * (0.10 + 0.76 * tone), cut * (0.7 + 0.8 * load_) * mix(2.0, 1.45, uNear), mix(0.36, 0.86, uNear));
  float seam = smoothstep(0.75, 0.35, lay.a) * (0.35 + 0.65 * smoothstep(0.3, 0.55, wasteNoise(at.xy * vec2(0.11, 0.7) + 31.0)));
  cut = mix(cut, dirt * (0.5 + 0.5 * dot(tint, vec3(0.5))), seam);
  float below_ = shown - at.y;
  bool capped = vLevel.x <= lid + 0.04;
  float cover = capped ? 0.35 : 0.3 * (1.0 - step(0.3, vLevel.z) * uWork);
  float soiled = 1.0 - smoothstep(cover, cover + max(px, 0.08), below_);
  cut = mix(cut, dirt, soiled);
  if (capped) cut = mix(cut, vec3(0.05, 0.05, 0.03), (1.0 - smoothstep(0.12, 0.12 + px * 0.6, below_)) * 0.8);
  ${o.gas ? "glow = tint * tint * (0.10 + 0.95 * heat) * (0.45 + 0.75 * tone) * (0.94 + 0.06 * sin(uTime * 1.1 + at.y * 0.9)) * lay.a * (1.0 - soiled);" : "glow = tint * 0.05 * lay.a * (1.0 - soiled);"}
  ${gasCode}
}`,
  });
  /** `spots` runs along the side as the block's own x and z, and `u` is where each is drawn in the side's plane. With a `head` it stops there and not at the surface. */
  const side = (spots: { x: number; z: number; u: number }[], place: (m: THREE.Mesh) => void, to = group, head?: (x: number) => number) => {
    const n = spots.length - 1;
    const p = new Float32Array((n + 1) * 6);
    const l = new Float32Array((n + 1) * 8);
    const d = new Float32Array((n + 1) * 2);
    const ix: number[] = [];
    for (let k = 0; k <= n; k++) {
      const { x, z, u } = spots[k]!;
      const [f, deck, bump, base, inward] = levels(shape, x, z);
      for (const h of [0, 1]) {
        const v = k * 2 + h;
        p.set([u, head && h ? 2 : h, 0], v * 3);
        l.set([head ? head(x) : f, deck, bump, base], v * 4);
        d[v] = inward;
      }
      if (k < n) ix.push(k * 2, k * 2 + 2, k * 2 + 1, k * 2 + 1, k * 2 + 2, k * 2 + 3);
    }
    const w = new THREE.BufferGeometry();
    w.setAttribute("position", new THREE.BufferAttribute(p, 3));
    w.setAttribute("normal", new THREE.BufferAttribute(new Float32Array((n + 1) * 6).map((_, i) => (i % 3 === 2 ? 1 : 0)), 3));
    w.setAttribute("age", new THREE.BufferAttribute(new Float32Array((n + 1) * 2), 1));
    w.setAttribute("aLevel", new THREE.BufferAttribute(l, 4));
    w.setAttribute("aIn", new THREE.BufferAttribute(d, 1));
    w.setIndex(ix);
    const mesh = new THREE.Mesh(w, cut);
    mesh.name = "cut";
    mesh.receiveShadow = true;
    mesh.frustumCulled = false;
    place(mesh);
    to.add(mesh);
  };
  const [xr, zr] = [[...xs].reverse(), [...zs].reverse()];
  yield;
  side(xs.map((x) => ({ x, z: z1, u: x })), (w) => w.position.set(0, 0, z1));
  yield;
  side(zr.map((z) => ({ x: x1, z, u: -z })), (w) => (w.position.set(x1, 0, 0), (w.rotation.y = Math.PI / 2)));
  yield;
  side(xr.map((x) => ({ x, z: z0, u: -x })), (w) => (w.position.set(0, 0, z0), (w.rotation.y = Math.PI)));
  yield;
  side(zs.map((z) => ({ x: x0, z, u: z })), (w) => (w.position.set(x0, 0, 0), (w.rotation.y = -Math.PI / 2)));

  return {
    group,
    uniforms,
    strata,
    floor,
    set(level, working) {
      uniforms.uLevel.value = level;
      uniforms.uWork.value = working ? 1 : 0;
      const [x, z] = shape.gateAt(level);
      uniforms.uGate.value.set(x, z);
    },
    pace(perDay) {
      const metres = Math.min(40, Math.max(2, perDay / (2 * FACE.z * FACE.high)));
      uniforms.uPace.value = metres;
      uniforms.uLane.value = Math.ceil((2 * (shape.half - shape.run)) / metres);
    },
    apron(depth, under) {
      const steps = new THREE.Group();
      const head = (x: number) => shape.base(x, 0) - under(x);
      const edge = -0.01;
      const along = [...xr.filter((x) => x < edge), edge].sort((a, b) => b - a);
      const out = Array.from({ length: 7 }, (_, i) => (-depth * i) / 6);
      side(along.map((x) => ({ x, z: 0, u: -x })), (w) => (w.position.set(0, 0, -depth), (w.rotation.y = Math.PI)), steps, head);
      side(out.map((z) => ({ x: edge, z: 0, u: -z })), (w) => (w.position.set(edge, 0, 0), (w.rotation.y = Math.PI / 2)), steps, head);
      side([...out].reverse().map((z) => ({ x: x0, z: 0, u: z })), (w) => (w.position.set(x0, 0, 0), (w.rotation.y = -Math.PI / 2)), steps, head);
      group.add(steps);
      return steps;
    },
    near(share) {
      near.value = share;
    },
    wells(xs, spacing) {
      wellAt.value.fill(1e6);
      xs.slice(0, WELLS).forEach((x, i) => (wellAt.value[i] = -x));
      spread.value = spacing / 2;
    },
    dispose() {
      group.traverse((x) => {
        if (x instanceof THREE.Mesh) x.geometry.dispose();
      });
      m.dispose();
      cut.dispose();
      strata.dispose();
    },
  };
}

/** Lines along the finished design that is still to be filled: its profile at both ends of the block, and the edge of every bench. */
export function outline(shape: Shape, u: Levels, look: THREE.LineBasicMaterialParameters): THREE.LineSegments {
  const p: number[] = [];
  const left: number[] = [];
  const x0 = OUTSIDE - shape.across;
  const run = (n: number, spot: (t: number) => [number, number]) => {
    for (let i = 0; i < n; i++) {
      const ends = [spot(i / n), spot((i + 1) / n)];
      if (ends.some(([x, z]) => shape.inward(x, z) < 0)) continue;
      for (const [x, z] of ends) {
        p.push(x, shape.final(x, z), z);
        left.push((shape.final(x, z) - shape.deck(x, z)) / (1 + shape.lean * shape.inward(x, z)));
      }
    }
  };
  for (const t of [0, 1 / 3, 2 / 3, 1]) run(Math.ceil(shape.across / 1.6), (k) => [x0 * (1 - k), shape.deep * t]);
  // Every bench, or on a very high landfill every second or third.
  const benches = Math.max(1, Math.floor((shape.crest - 1e-6) / RISE) + 1);
  const period = Math.ceil(benches / 5) / benches;
  for (let k = 1; k > 0.0001; k -= period) {
    const d = shape.run * Math.min(1, k) + (k > 0.999 ? 0 : -BENCH / 2);
    run(90, (t) => [-d, shape.deep * t]);
  }
  run(60, (t) => [x0, shape.deep * t]);
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(p, 3));
  g.setAttribute("aLeft", new THREE.Float32BufferAttribute(left, 1));
  const m = new THREE.LineBasicMaterial({ transparent: true, depthWrite: false, ...look });
  m.onBeforeCompile = (s) => {
    s.uniforms.uLevel = u.uLevel;
    s.vertexShader = s.vertexShader.replace("#include <common>", "#include <common>\nattribute float aLeft; varying float vLeft;").replace("#include <begin_vertex>", "#include <begin_vertex>\nvLeft = aLeft;");
    s.fragmentShader = s.fragmentShader.replace("#include <common>", "#include <common>\nvarying float vLeft; uniform float uLevel;").replace("#include <color_fragment>", "#include <color_fragment>\nif (vLeft < uLevel + 0.3) discard;");
  };
  return new THREE.LineSegments(g, m);
}

export interface PipeRun {
  /** Along the ground, from the far end toward the plant. */
  path: [x: number, z: number][];
  radius: number;
  /** Metres still to go to the plant from the path's end. */
  left: number;
  /** Share of the site's gas in it, at the start and at the end. */
  flow: [number, number];
  /** Metres under the ground at a spot, where it goes below a road. */
  under?: (x: number, z: number) => number;
}
/** Pipes lying on the surface and rising with it. `aAlong` is metres still to go, `aFlow` the share they carry. */
export function pipes(shape: Shape, runs: PipeRun[], thick = 1, sides = 6): THREE.BufferGeometry {
  const [pos, nrm, lev, ins, along, flow, ix]: number[][] = [[], [], [], [], [], [], []];
  for (const r of runs) {
    const pts: [number, number][] = [];
    let total = 0;
    r.path.forEach((a, i) => {
      const b = r.path[i + 1];
      if (!b) return void pts.push(a);
      const n = Math.max(1, Math.round(Math.hypot(b[0] - a[0], b[1] - a[1]) / 3));
      for (let k = 0; k < n; k++) pts.push([a[0] + ((b[0] - a[0]) * k) / n, a[1] + ((b[1] - a[1]) * k) / n]);
    });
    const step = pts.map((a, i) => (i ? Math.hypot(a[0] - pts[i - 1]![0], a[1] - pts[i - 1]![1]) : 0));
    const length = step.reduce((a, b) => a + b, 0);
    const start = pos!.length / 3;
    pts.forEach(([x, z], i) => {
      total += step[i]!;
      const [a, b] = [pts[Math.max(0, i - 1)]!, pts[Math.min(pts.length - 1, i + 1)]!];
      const m = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
      const across: [number, number] = [-(b[1] - a[1]) / m, (b[0] - a[0]) / m];
      const l = levels(shape, x, z);
      for (let k = 0; k <= sides; k++) {
        const q = (k / sides) * Math.PI * 2;
        const [c, s] = [Math.cos(q), Math.sin(q)];
        pos!.push(x + across[0] * c * r.radius * thick, r.radius * 1.3 + s * r.radius * thick - (r.under?.(x, z) ?? 0), z + across[1] * c * r.radius * thick);
        nrm!.push(across[0] * c, s, across[1] * c);
        lev!.push(l[0], l[1], l[2], l[3]);
        ins!.push(l[4]);
        along!.push(r.left + length - total);
        flow!.push(r.flow[0] + ((r.flow[1] - r.flow[0]) * total) / Math.max(1e-6, length));
        if (i < pts.length - 1 && k < sides) {
          const v = start + i * (sides + 1) + k;
          ix!.push(v, v + sides + 1, v + 1, v + 1, v + sides + 1, v + sides + 2);
        }
      }
    });
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos!, 3));
  g.setAttribute("normal", new THREE.Float32BufferAttribute(nrm!, 3));
  g.setAttribute("aLevel", new THREE.Float32BufferAttribute(lev!, 4));
  g.setAttribute("aIn", new THREE.Float32BufferAttribute(ins!, 1));
  g.setAttribute("aAlong", new THREE.Float32BufferAttribute(along!, 1));
  g.setAttribute("aFlow", new THREE.Float32BufferAttribute(flow!, 1));
  g.setIndex(ix!);
  return g;
}

/* ---------- For src/studio.ts ---------- */

/** `option` is "share=0.6 gas" and the like. The site is the one the page opens on. */
export function exhibit(option: string) {
  const num = (k: string, d: number) => Number(option.match(new RegExp(`${k}=([\\d.]+)`))?.[1] ?? d);
  const shape = shapeOf({ area: num("area", 400_639), volume: num("volume", 9_590_543 / 0.8) });
  const gas = option.includes("gas");
  const b = makeBlock(shape, { gas });
  const share = num("share", 0.6);
  const working = share < 0.98;
  b.set(shape.levelAt(share, working), working);
  b.uniforms.uRest.value = working ? 0 : 1;
  const pic = b.strata.image.data as Uint8Array;
  const [old, mid, fresh] = ["#4a3524", "#8d6137", "#d9a85a"].map((c) => new THREE.Color(c)) as [THREE.Color, THREE.Color, THREE.Color];
  const c = new THREE.Color();
  const edges = Array.from({ length: 34 }, (_, n) => shape.levelAt((share * (n + 1)) / 33));
  for (let k = 0, n = 0; k < TEXELS; k++) {
    const level = shape.low + ((shape.high - shape.low) * (k + 0.5)) / TEXELS;
    while (n < 32 && level > edges[n]!) n++;
    const u = n / 32;
    if (gas) c.setHSL(0.02 + 0.08 * u, 0.9, 0.12 + 0.4 * u);
    else if (u < 0.5) c.lerpColors(old, mid, u * 2);
    else c.lerpColors(mid, fresh, u * 2 - 1);
    if (n % 2) c.multiplyScalar(0.86);
    c.convertLinearToSRGB();
    pic.set([c.r * 255, c.g * 255, c.b * 255, n < 32 && edges[n]! - level < 0.22 ? 70 : 255, 33 - n, u * 255, 0, 255], k * 8);
  }
  b.strata.needsUpdate = true;
  const s = 90 / shape.across;
  b.group.scale.setScalar(s);
  b.group.rotation.y = -Math.PI / 2;
  b.group.position.set((shape.deep * s) / 2, 0, 45 - OUTSIDE * s);
  const all = new THREE.Group();
  all.add(b.group);
  return { object: all, reach: 70, grounded: false };
}
