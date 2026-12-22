import { expect, test } from "bun:test";
import { physics } from "../physics-node";
import { between, inWind, keeper, RATE, reel, STRETCH, type Told, type Wind } from "./breeze";
import { SPECIES, type Species, swayMode, treePhysics } from "./trees";

const engine = await physics();
const all = Object.keys(SPECIES) as Species[];
const toward: Wind["toward"] = [0.8, 0.6];
const row = (species: Species, at: [number, number] = [0, 0]) => inWind(treePhysics(species), at, toward);

test("the page's own sway mode and the engine's agree for every species", () => {
  const stand = engine.trees(all.map((s) => row(s)), 3, 1);
  // Two methods: Stodola's iteration here, a Rayleigh-Ritz basis there. Both count the tree's weight.
  all.forEach((s, i) => expect(Math.abs(swayMode(treePhysics(s)).hertz / stand.hertz(i) - 1), s).toBeLessThan(0.01));
  stand.free();
});

test("stretches join, and the curve through them passes through the engine's own moments", () => {
  const stand = engine.trees([row("loblolly"), row("redmaple", [12, 5])], 4, 11);
  const next = reel(stand);
  const [one, two] = [next(), next()];
  const n = 4;
  expect(one.length).toBe((STRETCH + 3) * n);
  expect([...two.subarray(0, 3 * n)]).toEqual([...one.subarray(STRETCH * n)]);
  const [end, start] = [new Float32Array(n), new Float32Array(n)];
  between(one, STRETCH, end);
  between(two, 0, start);
  end.forEach((v, k) => expect(v).toBeCloseTo(start[k]!, 6));
  between(one, 40, end);
  end.forEach((v, k) => expect(v).toBeCloseTo(one[41 * n + k]!, 6));
  // No jumps: a tip never moves faster between moments than a tree of its pace could.
  let last: Float32Array | undefined;
  for (let at = 0; at < STRETCH; at += 0.25) {
    const now = new Float32Array(n);
    between(one, at, now);
    if (last) now.forEach((v, k) => expect(Math.abs(v - last![k]!) * RATE * 4).toBeLessThan(1.5));
    last = now;
  }
  stand.free();
});

/** The strongest beat of a motion's acceleration, in hertz, over minutes of it. Gusts have no peak there, so it is the tree's own. */
const pace = (tracks: number[][]) => {
  const n = 60 * RATE;
  const power = new Float64Array(n / 2);
  for (const track of tracks)
    for (let from = 0; from + n <= track.length; from += n) {
      const piece = track.slice(from, from + n);
      const mean = piece.reduce((a, b) => a + b) / n;
      for (let f = 1; f < n / 2; f++) {
        let [re, im] = [0, 0];
        for (let j = 0; j < n; j++) {
          const v = (0.5 - 0.5 * Math.cos((2 * Math.PI * j) / n)) * (piece[j]! - mean);
          re += v * Math.cos((2 * Math.PI * j * f) / n);
          im += v * Math.sin((2 * Math.PI * j * f) / n);
        }
        power[f]! += (re * re + im * im) * f ** 4;
      }
    }
  return power.indexOf(Math.max(...power)) / 60;
};

test("trees lean downwind and rock at their own pace", () => {
  const species: Species[] = ["loblolly", "redcedar"];
  const stand = engine.trees(species.map((s, i) => row(s, [30 * i, 0])), 5, 11);
  const next = reel(stand);
  const film = Array.from({ length: 72 }, () => next());
  const track = (k: number) => film.flatMap((f) => Array.from({ length: STRETCH }, (_, i) => f[(i + 1) * 4 + k]!));
  species.forEach((s, i) => {
    const [along, across] = [track(2 * i), track(2 * i + 1)];
    const [mean, aside] = [along, across].map((t) => t.reduce((a, b) => a + b) / t.length) as [number, number];
    expect(mean).toBeGreaterThan(0.005);
    expect(Math.abs(aside)).toBeLessThan(0.4 * mean);
    const hertz = pace([along, across]);
    console.log(s, "rocks at", hertz.toFixed(2), "Hz, its own pace", stand.hertz(i).toFixed(2), "Hz, leans", mean.toFixed(3), "m");
    expect(Math.abs(hertz / stand.hertz(i) - 1), s).toBeLessThan(0.15);
  });
  stand.free();
});

test("the worker keeps several stands apart and forgets those that are over", () => {
  const told: Told[] = [];
  const blow = keeper((t) => told.push(t));
  blow(engine, { stand: 1, list: [row("loblolly")], speed: 3 });
  blow(engine, { stand: 2, list: [row("redcedar"), row("hemlock", [5, 5])], speed: 3 });
  blow(engine, { stand: 1 });
  blow(engine, { stand: 1, over: true });
  blow(engine, { stand: 1 });
  expect(told.map((t) => t.stand)).toEqual([1, 2, 1]);
  expect(told[1]!.stretch.length).toBe(2 * told[0]!.stretch.length);
  expect([...told[2]!.stretch.subarray(0, 6)]).toEqual([...told[0]!.stretch.subarray(STRETCH * 2)]);
  blow(engine, { stand: 2, over: true });
});
