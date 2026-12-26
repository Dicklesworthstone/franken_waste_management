import { expect, test } from "bun:test";
import { COMPACTOR } from "./compactor";
import {
  BACK, base, buried, COMPACT, crestAt, during, EDGE, emptied, FACE, final, FRONT, ground, inward, LEFT, OPEN, plot, type Pose, REACH, RIGHT, room, ROUND, SCALE, SLOTS, spot, surface, today, topOf, TRIPS, UNLOAD, WELLS,
} from "./landfill-cell";
import { TRACTOR, TRAILER } from "./truck";

plot();

const DEG = Math.PI / 180;
/** Steepest fall of a surface at a place, metres a metre. */
const slope = (f: (x: number, z: number) => number, x: number, z: number, e = 1.5) => Math.hypot(f(x + e, z) - f(x - e, z), f(x, z + e) - f(x, z - e)) / (2 * e);
/** The middle one of many readings, so that a bump doesn't decide. */
const typical = (all: number[]) => all.sort((a, b) => a - b)[all.length >> 1]!;
function* cell(step: number, from = LEFT): Generator<[number, number]> {
  for (let x = from + step * 0.37; x < RIGHT; x += step) for (let z = BACK + step * 0.61; z < FRONT; z += step) yield [x, z];
}

/* ---------- The ground ---------- */

test("the slopes are the ones a cell is built to", () => {
  const line = (n: number, at: (t: number) => number) => typical(Array.from({ length: n }, (_, i) => at(i / (n - 1))));
  // Final cover 3:1 on the right side, the working face 3:1, the covered slope and the lined wall 2:1.
  expect(line(21, (t) => slope(final, 34 + 24 * t, 10))).toBeCloseTo(1 / 3, 2);
  expect(line(21, (t) => slope(today, FACE.crest + 4 + 13 * t, 10))).toBeCloseTo(1 / 3, 2);
  expect(line(41, (t) => slope(today, FACE.crest + 31 + 9 * t, 10))).toBeGreaterThan(0.42);
  expect(line(41, (t) => slope(today, FACE.crest + 31 + 9 * t, 10))).toBeLessThan(0.58);
  expect(line(21, (t) => slope(base, 45 + 16 * t, 10))).toBeCloseTo(1 / 2, 2);
  // The finished top sheds water.
  expect(slope(final, -40, 10)).toBeGreaterThan(0.03);
});

test("the waste is 20 to 30 metres deep where the cut runs through the finished half", () => {
  for (let x = -52; x <= FACE.crest - 4; x += 4) {
    const deep = final(x, FRONT) - base(x, FRONT);
    expect(deep).toBeGreaterThan(20);
    expect(deep).toBeLessThan(30);
  }
});

test("a point's surface, found at once with what else the ground's mesh needs, is what each function gives", () => {
  const out = new Float64Array(4);
  const differ: string[] = [];
  // The grids the mesh is built on at both steps, and a finer one that runs past the cell on every side.
  const grid = (nx: number, nz: number, pad: number) => {
    const all: [number, number][] = [];
    for (let j = 0; j <= nz; j++) for (let i = 0; i <= nx; i++) all.push([LEFT - pad + (i * (RIGHT - LEFT + 2 * pad)) / nx, BACK - pad + (j * (FRONT - BACK + 2 * pad)) / nz]);
    return all;
  };
  const points = [...grid(Math.round((RIGHT - LEFT) / 0.8), Math.round((FRONT - BACK) / 0.8), 0), ...grid(Math.round((RIGHT - LEFT) / 1.15), Math.round((FRONT - BACK) / 1.15), 0), ...grid(397, 211, 6)];
  for (const [x, z] of points) {
    spot(x, z, out);
    const want = [surface(x, z), inward(x, z), buried(x, z), crestAt(z)];
    for (let k = 0; k < 4; k++) if (!Object.is(out[k], want[k])) differ.push(`at ${x}, ${z}, part ${k}: ${out[k]} against ${want[k]}`);
  }
  expect(points.length).toBeGreaterThan(110_000);
  expect(differ.slice(0, 5)).toEqual([]);
});

test("today's surface lies between the liner and the permitted one, and meets the ground at the liner's edge", () => {
  for (const [x, z] of cell(1.7)) {
    const [low, now, high] = [base(x, z), today(x, z), final(x, z)];
    expect(now).toBeGreaterThanOrEqual(low - 1e-9);
    expect(now).toBeLessThanOrEqual(high + 1e-9);
    if (inward(x, z) > 0) continue;
    expect(now).toBe(ground(x, z));
    expect(high).toBe(ground(x, z));
  }
  // No step anywhere a wheel or an eye would catch it.
  for (const [x, z] of cell(1.3)) for (const f of [today, final, base]) expect(slope(f, x, z, 0.05)).toBeLessThan(1.35);
});

/* ---------- The room ---------- */

test("the offer fills its true share of the room", () => {
  const r = room(1.25);
  // Counted again on a grid of this test's own.
  const step = 0.7;
  const under = (y: number) => {
    let sum = 0;
    for (const [x, z] of cell(step, crestAt(0) - 12)) sum += Math.max(0, Math.min(final(x, z), y) - today(x, z));
    return sum * step * step;
  };
  const all = under(1e9);
  expect(r.volume / all).toBeGreaterThan(0.985);
  expect(r.volume / all).toBeLessThan(1.015);
  let last = -1e9;
  for (const share of [0.02, 0.1, 0.18, 0.35, 0.5, 0.7, 0.8, 0.95]) {
    const y = r.level(share);
    expect(y).toBeGreaterThan(last);
    last = y;
    expect(Math.abs(under(y) / all - share)).toBeLessThan(0.008);
    expect(r.below(y)).toBeCloseTo(share, 3);
  }
  // All of it reaches the top of the permitted surface.
  expect(r.level(1)).toBeGreaterThan(topOf(FRONT) - 0.8);
});

test("the coarser count a phone uses gives the same picture", () => {
  const [fine, coarse] = [room(1), room(2)];
  for (const share of [0.1, 0.5, 0.9]) expect(Math.abs(fine.level(share) - coarse.level(share))).toBeLessThan(0.12);
});

/* ---------- The rigs ---------- */

/** Moments of a trip, close enough together that a metre a second is a hand's width. */
const moments = (trip: (typeof TRIPS)[number], step = 0.1) => Array.from({ length: Math.floor((trip.ends - trip.starts) / step) }, (_, i) => trip.starts + i * step);
const drives = (p: Pose): [number, number] => [p.x, p.z];
const pin = (p: Pose): [number, number] => [p.x + Math.sin(p.yaw) * TRACTOR.kingpinZ, p.z + Math.cos(p.yaw) * TRACTOR.kingpinZ];
const tandem = (p: Pose): [number, number] => {
  const [x, z] = pin(p);
  return [x + Math.sin(p.yaw + p.hitch) * TRAILER.tandem, z + Math.cos(p.yaw + p.hitch) * TRAILER.tandem];
};

TRIPS.forEach((trip, k) => {
  test(`rig ${k + 1} climbs no grade over 10 %`, () => {
    let from = trip.pose(trip.starts);
    let steepest = 0;
    for (const t of moments(trip)) {
      const p = trip.pose(t);
      const d = Math.hypot(p.x - from.x, p.z - from.z);
      if (d < 1) continue;
      if (Math.max(p.x, from.x) < RIGHT && Math.max(p.z, from.z) < FRONT) steepest = Math.max(steepest, Math.abs(surface(p.x, p.z) - surface(from.x, from.z)) / d);
      from = p;
    }
    expect(steepest).toBeGreaterThan(0.08);
    expect(steepest).toBeLessThan(0.1);
  });

  test(`rig ${k + 1} steers and jackknifes within its limits`, () => {
    for (const t of moments(trip)) {
      const p = trip.pose(t);
      expect(Math.abs(p.steer)).toBeLessThan(TRACTOR.steerMax);
      expect(Math.abs(p.hitch)).toBeLessThan(TRACTOR.hitchMax);
    }
  });

  test(`rig ${k + 1} rolls on every axle and slides on none`, () => {
    let was = trip.pose(trip.starts);
    let [ahead, behind] = [0, 0];
    for (const t of moments(trip).slice(1)) {
      const p = trip.pose(t);
      // How far each axle went across its own wheels, against how far it went.
      for (const [at, yaw] of [[drives, (q: Pose) => q.yaw], [tandem, (q: Pose) => q.yaw + q.hitch]] as const) {
        const [[ax, az], [bx, bz]] = [at(was), at(p)];
        const y = (yaw(was) + yaw(p)) / 2;
        const across = (bx - ax) * Math.cos(y) - (bz - az) * Math.sin(y);
        expect(Math.abs(across)).toBeLessThan(0.004 + 0.012 * Math.hypot(bx - ax, bz - az));
        if (at === drives) ahead += (bx - ax) * Math.sin(y) + (bz - az) * Math.cos(y);
        else behind += (bx - ax) * Math.sin(y) + (bz - az) * Math.cos(y);
      }
      // The wheels turn by the ground they cover.
      expect(Math.abs(p.rolled - ahead)).toBeLessThan(0.05);
      expect(Math.abs(p.towed - behind)).toBeLessThan(0.05);
      // Nothing jumps: not where it is, not how its trailer lies.
      expect(Math.hypot(p.x - was.x, p.z - was.z)).toBeLessThan(0.7);
      expect(Math.abs(p.hitch - was.hitch)).toBeLessThan(3 * DEG);
      was = p;
    }
    expect(trip.slip).toBeLessThan(0.05 * DEG);
  });

  test(`rig ${k + 1} stops on the scale, whole`, () => {
    const p = trip.pose((trip.weighs[0] + trip.weighs[1]) / 2);
    expect(p.speed).toBe(0);
    expect(p.x).toBeCloseTo(SCALE.x, 2);
    expect(p.z - TRACTOR.wheelbase).toBeGreaterThan(SCALE.to);
    expect(tandem(p)[1] + TRAILER.spread / 2).toBeLessThan(SCALE.from);
    expect(tandem(p)[0]).toBeCloseTo(SCALE.x, 2);
  });

  test(`rig ${k + 1} puts its load over the crest with its doors open`, () => {
    const p = trip.pose(trip.tips[0]);
    expect(Math.sin(p.yaw)).toBeCloseTo(-1, 4);
    expect(p.hitch).toBeCloseTo(0, 3);
    expect(p.z).toBeCloseTo(SLOTS[k]!, 2);
    expect(Math.abs(p.x + REACH - FACE.crest)).toBeLessThan(1);
    expect(trip.opens[1]).toBeLessThan(trip.tips[0]);
    expect(trip.shuts[0]).toBeGreaterThan(trip.tips[1]);
    expect(trip.shuts[1]).toBeLessThan(trip.ends);
    // It pulls ahead of its heap, and only then.
    expect(p.x - trip.pose(trip.tips[1]).x).toBeCloseTo(UNLOAD.ahead, 2);
    expect(emptied(trip, trip.tips[0])).toBe(0);
    expect(emptied(trip, trip.tips[1])).toBeCloseTo(TRAILER.length, 0);
  });
});

/* ---------- The compactor, and everything at once ---------- */

test("the compactor's round closes, and it never slides or bends past its hitch", () => {
  const [last, first] = [COMPACT.pose(ROUND - 1e-4), COMPACT.pose(0)];
  expect(Math.hypot(last.x - first.x, last.z - first.z)).toBeLessThan(0.02);
  expect(Math.abs(Math.sin((last.yaw - first.yaw) / 2))).toBeLessThan(0.002);
  let was = first;
  for (let t = 0.1; t < ROUND; t += 0.1) {
    const p = COMPACT.pose(t);
    expect(Math.abs(p.steer)).toBeLessThan(COMPACTOR.steerMax);
    const [dx, dz] = [p.x - was.x, p.z - was.z];
    // Each axle goes the way its own frame points. Once a round the path starts over: the same place, a whole turn on.
    for (const end of [-1, 1]) {
      const [a, b] = [was, p].map((s) => ({ yaw: s.yaw + (end * s.steer) / 2, s }));
      const [ax, az, bx, bz] = [a!, b!].flatMap(({ yaw, s }) => [s.x + end * COMPACTOR.axleZ * Math.sin(yaw), s.z + end * COMPACTOR.axleZ * Math.cos(yaw)]) as [number, number, number, number];
      const y = (a!.yaw + b!.yaw) / 2;
      if (Math.abs(p.yaw - was.yaw) < 1) expect(Math.abs((bx - ax) * Math.cos(y) - (bz - az) * Math.sin(y))).toBeLessThan(0.002);
    }
    expect(Math.hypot(dx, dz)).toBeLessThan(0.35);
    was = p;
  }
});

test("the compactor spreads each heap after its rig has gone, and ends beyond the crest", () => {
  expect(COMPACT.heaps.map((h) => h.slot)).toEqual([0, 1, 2]);
  for (const h of COMPACT.heaps) {
    const trip = TRIPS[h.slot]!;
    expect(h.from).toBeGreaterThan(trip.shuts[1]);
    expect(h.to).toBeLessThan(ROUND);
    const [a, b] = [COMPACT.pose(h.from), COMPACT.pose(h.to)];
    expect(Math.abs(a.z - SLOTS[h.slot]!)).toBeLessThan(0.3);
    expect(Math.abs(b.z - SLOTS[h.slot]!)).toBeLessThan(0.3);
    expect(a.x).toBeLessThan(FACE.crest - 4);
    expect(b.x + COMPACTOR.edgeZ).toBeGreaterThan(FACE.crest + 14);
    expect(b.x + COMPACTOR.edgeZ).toBeLessThan(OPEN.x1);
  }
});

type Box = { x: number; z: number; yaw: number; front: number; back: number; half: number };
const corners = (b: Box): [number, number][] =>
  [[b.front, b.half], [b.front, -b.half], [b.back, -b.half], [b.back, b.half]].map(([d, s]) => [b.x + Math.sin(b.yaw) * d! + Math.cos(b.yaw) * s!, b.z + Math.cos(b.yaw) * d! - Math.sin(b.yaw) * s!]);
/** Metres of clear ground between two machines seen from above; negative where they overlap. */
function between(a: Box, b: Box): number {
  const [p, q] = [corners(a), corners(b)];
  let most = -Infinity;
  for (const [ax, az] of [a.yaw, a.yaw + Math.PI / 2, b.yaw, b.yaw + Math.PI / 2].map((y) => [Math.sin(y), Math.cos(y)] as const)) {
    const [u, v] = [p, q].map((c) => c.map(([x, z]) => x * ax + z * az)) as [number[], number[]];
    most = Math.max(most, Math.min(...u) - Math.max(...v), Math.min(...v) - Math.max(...u));
  }
  return most;
}
const rigBoxes = (p: Pose): Box[] => {
  const [x, z] = pin(p);
  return [
    { x: p.x, z: p.z, yaw: p.yaw, front: TRACTOR.front, back: -1.3, half: 1.3 },
    { x, z, yaw: p.yaw + p.hitch, front: TRAILER.setback, back: TRAILER.setback - TRAILER.length, half: 1.3 },
  ];
};

test("no machine comes within a metre of another, at any second of the round", () => {
  let [rigs, roller] = [Infinity, Infinity];
  for (let day = 0; day < ROUND; day += 0.5) {
    const here = TRIPS.map((trip) => ({ trip, t: during(trip, day) })).filter(({ trip, t }) => t < trip.ends).map(({ trip, t }) => rigBoxes(trip.pose(t)));
    const c = COMPACT.pose(day);
    const compactor: Box = { x: c.x, z: c.z, yaw: c.yaw, front: 5.2, back: -5, half: 2.5 };
    here.forEach((a, i) => {
      for (const b of here.slice(i + 1)) for (const m of a) for (const n of b) rigs = Math.min(rigs, between(m, n));
      for (const m of a) roller = Math.min(roller, between(m, compactor));
    });
  }
  expect(rigs).toBeGreaterThan(1);
  expect(roller).toBeGreaterThan(1);
});

test("everything drives on the cell: rigs keep off the open pit, the compactor keeps to the deck and the bench", () => {
  for (const trip of TRIPS)
    for (const t of moments(trip, 0.5)) {
      const p = trip.pose(t);
      for (const [x, z] of [drives(p), tandem(p)]) if (x > FACE.crest + 1 && x < EDGE.right) expect(inward(x, z)).toBeLessThan(-2);
    }
  for (let t = 0; t < ROUND; t += 0.5) {
    const p = COMPACT.pose(t);
    expect(p.x).toBeLessThan(FACE.crest + FACE.high * FACE.run + FACE.bench);
    expect(p.z).toBeGreaterThan(-24);
    expect(p.z).toBeLessThan(FRONT - 2.5);
  }
});

test("nothing that moves comes within three metres of a gas well", () => {
  const wells = WELLS.map(([x, z]): Box => ({ x, z, yaw: 0, front: 0.6, back: -0.6, half: 0.6 }));
  let least = Infinity;
  for (const trip of TRIPS) for (const t of moments(trip, 0.5)) for (const m of rigBoxes(trip.pose(t))) for (const w of wells) least = Math.min(least, between(m, w));
  for (let t = 0; t < ROUND; t += 0.5) {
    const c = COMPACT.pose(t);
    for (const w of wells) least = Math.min(least, between({ x: c.x, z: c.z, yaw: c.yaw, front: 5.2, back: -5, half: 2.5 }, w));
  }
  expect(least).toBeGreaterThan(3);
});
