import { expect, test } from "bun:test";
import * as THREE from "three";
import { ascending, blocking, designing, FACE, makeBlock, onSurface, outline, OUTSIDE, pipes, shapeOf, type Shape } from "./landfill-ground";

/** Footprints and design volumes of the kinds EPA's filings hold: the one the page opens on, then shallow, deep, small and very large. */
const SITES = {
  opening: { area: 400_639, volume: 11_988_179 },
  shallow: { area: 250_000, volume: 1_350_000 },
  deep: { area: 400_000, volume: 62_000_000 },
  small: { area: 48_400, volume: 968_000 },
  large: { area: 3_010_000, volume: 126_420_000 },
};
const shapes = Object.entries(SITES).map(([name, site]) => ({ name, site, shape: shapeOf(site) }));

/** Volume between the liner and a surface over the whole footprint, on a grid of this test's own. */
function under(s: Shape, top: (x: number, z: number) => number, step: number) {
  let sum = 0;
  for (let x = -2 * s.half + step * 0.31; x < 0; x += step) for (let z = -s.half + step * 0.77; z < s.half; z += step) if (s.inward(x, z) > 0) sum += Math.max(0, top(x, z) - s.base(x, z));
  return sum * step * step;
}

for (const { name, site, shape } of shapes) {
  test(`${name}: the design holds the permitted volume`, () => {
    const step = shape.half / 151;
    expect(under(shape, shape.final, step) / site.volume).toBeGreaterThan(0.99);
    expect(under(shape, shape.final, step) / site.volume).toBeLessThan(1.01);
  });

  test(`${name}: the waste under the drawn surface is the share asked for`, () => {
    // The working face is 60 m across, so it needs a finer grid than a large site does.
    const step = Math.min(shape.half / 151, 4);
    for (const share of [0.03, 0.2, 0.5, 0.8, 0.97])
      for (const working of [false, true]) {
        const level = shape.levelAt(share, working);
        const got = under(shape, (x, z) => shape.surface(x, z, level, working), step) / site.volume;
        expect(Math.abs(got - share)).toBeLessThan(0.006);
      }
  });

  test(`${name}: the deck only rises, from bare liner to the finished design`, () => {
    let last = -Infinity;
    for (let k = 0; k <= 50; k++) {
      const level = shape.levelAt(k / 50);
      expect(level).toBeGreaterThan(last);
      last = level;
    }
    for (let x = OUTSIDE - shape.across + 1; x < OUTSIDE; x += 7)
      for (let z = 0; z < shape.deep; z += 11) {
        expect(shape.surface(x, z, shape.low)).toBeCloseTo(shape.base(x, z), 1);
        expect(shape.surface(x, z, shape.high)).toBeCloseTo(shape.final(x, z), 1);
      }
  });
}

test("a footprint is kept as filed unless no safe slope could hold the design on it", () => {
  const { opening, shallow, small, large } = SITES;
  for (const site of [opening, shallow, small, large]) expect(shapeOf(site).area).toBe(site.area);
  // 200 m of waste on 6 hectares: its footprint has cells still to come.
  const tight = shapeOf({ area: 60_000, volume: 12_000_000 });
  expect(tight.area).toBeGreaterThan(60_000);
  expect(tight.slope).toBeGreaterThan(1.95);
  expect(under(tight, tight.final, tight.half / 151) / 12_000_000).toBeCloseTo(1, 2);
});

test("a landfill's design is made once and shared, unchangeable, by the twins that show it; another landfill gets its own", () => {
  const site = { area: 123_456, volume: 2_345_678 };
  const first = shapeOf(site);
  expect(shapeOf({ ...site })).toBe(first);
  const fuller = shapeOf({ ...site, volume: site.volume * 1.25 });
  expect(fuller).not.toBe(first);
  expect(fuller.volume).toBeGreaterThan(first.volume);
  // Whatever draws a shared design cannot move its working face, benches or haul road under another.
  for (const change of [() => ((first as { run: number }).run = 0), () => (first.face.x = 0), () => (first.benches.count = 0), () => first.climb.pop(), () => (first.climb[0]![1] = 0)])
    expect(change).toThrow(TypeError);
  expect(shapeOf(site).run).toBe(first.run);
});

test("a design worked out a step at a time is the one shapeOf gives, and two at once of the same landfill share the first", () => {
  const site = { area: 654_321, volume: 8_765_432 };
  const slow = designing(site);
  let steps = 0;
  let r = slow.next();
  // A page that gives it a few milliseconds a frame gets it in many short goes: the volume measured, the finer grid,
  // its parts, the sorts.
  while (!r.done) (steps++, (r = slow.next()));
  expect(steps).toBeGreaterThanOrEqual(20);
  expect(shapeOf({ ...site })).toBe(r.value);
  expect(Object.isFrozen(r.value)).toBe(true);
  // Once made, it is given at once.
  expect(designing(site).next()).toEqual({ done: true, value: r.value });
  // One run part way through when another finishes keeps to the one that finished first.
  const other = { area: 654_321, volume: 9_876_543 };
  const behind = designing(other);
  behind.next();
  const ahead = shapeOf(other);
  let late = behind.next();
  while (!late.done) late = behind.next();
  expect(late.value).toBe(ahead);
  expect(ahead.volume / other.volume).toBeCloseTo(1, 3);
});

test("landfills' ground built a few rows a step, all at the same time, is the ground built at once", () => {
  const parts = (b: ReturnType<typeof makeBlock>) => {
    const out: (string | Uint8Array)[] = [];
    b.group.traverse((o) => {
      out.push(JSON.stringify([o.name, o.position.toArray(), o.quaternion.toArray(), o.scale.toArray()]));
      const g = (o as THREE.Mesh).geometry;
      if (!g) return;
      for (const k of Object.keys(g.attributes).sort()) {
        const a = g.attributes[k]!.array as Float32Array;
        out.push(k, new Uint8Array(a.buffer, a.byteOffset, a.byteLength));
      }
      if (g.index) out.push(new Uint8Array(g.index.array.buffer));
    });
    return out;
  };
  for (const gas of [false, true]) {
    // A step of each in turn, as when the page builds one landfill's ground and another is picked meanwhile.
    const jobs = shapes.map(({ name, shape }) => ({ name, shape, job: blocking(shape, { gas }), steps: 0, made: undefined as ReturnType<typeof makeBlock> | undefined }));
    while (jobs.some((j) => !j.made))
      for (const j of jobs) {
        if (j.made) continue;
        const r = j.job.next();
        if (r.done) j.made = r.value;
        else j.steps++;
      }
    for (const { name, shape, steps, made } of jobs) {
      // At once it took 25 to 50 ms in bun: the grid's rows come 16 or 32 a step, and the cut sides one a step.
      expect(steps, name).toBeGreaterThanOrEqual(12);
      const whole = makeBlock(shape, { gas });
      expect(parts(made!), name).toEqual(parts(whole));
      expect(made!.floor, name).toBe(whole.floor);
      whole.dispose();
    }
    // Different landfills' ground differs.
    expect(parts(jobs[0]!.made!)).not.toEqual(parts(jobs[3]!.made!));
    for (const j of jobs) j.made!.dispose();
  }
}, 60_000);

test("the levels under a design are put in the order a stable sort gives, ties, signs and zeros included", () => {
  let seed = 7;
  const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  // Clustered as a design's levels are, with repeats, both zeros, negatives, tiny and huge values, and a short tail.
  const values = new Float64Array(30_000);
  for (let i = 0; i < values.length; i++) {
    const r = rnd();
    values[i] = r < 0.2 ? Math.round(rnd() * 8) - 4 : r < 0.25 ? (rnd() < 0.5 ? 0 : -0) : r < 0.3 ? (rnd() - 0.5) * 1e-300 : r < 0.32 ? (rnd() - 0.5) * 1e300 : 40 + rnd() * 1e-3;
  }
  const n = values.length - 7;
  const want = Array.from({ length: n }, (_, i) => i).sort((a, b) => values[a]! - values[b]!);
  expect(Array.from(ascending(values, n))).toEqual(want);
  // Every key alike: the order stays as given.
  expect(Array.from(ascending(new Float64Array(5).fill(-2.5), 5))).toEqual([0, 1, 2, 3, 4]);
});

test("the sides run 3 to 1 between benches, and the crown sheds water", () => {
  const s = shapes[0]!.shape;
  expect(s.slope).toBeCloseTo(3, 1);
  // Well away from the haul road, which climbs from the front to the back.
  const z = 0;
  const grade = (d: number) => s.final(-d - 0.5, z) - s.final(-d + 0.5, z);
  expect(1 / grade(12)).toBeCloseTo(3, 1);
  // Nine metres up there is a bench five metres wide, and then the slope goes on. A level track runs along its lip,
  // and against the slope behind it a swale half a metre deep.
  expect(s.final(-27.1, z)).toBeCloseTo(s.final(-29.5, z), 3);
  expect(s.final(-28, z)).toBeCloseTo(9, 0);
  expect(s.final(-28, z) - s.final(-30.8, z)).toBeCloseTo(0.5, 2);
  expect(s.final(-31.99, z)).toBeCloseTo(s.final(-28, z), 1);
  expect(1 / grade(40)).toBeCloseTo(3, 1);
  expect(grade(s.run + 20)).toBeCloseTo(0.045, 3);
  // No waste lies past the toe, and the ditch does.
  expect(s.inward(1, z)).toBeLessThan(0);
  expect(s.final(6.5, z)).toBeLessThan(-0.8);
});

test("water from the swales falls all the way to the ditch in the rock channels", () => {
  // The shallow design rises half a metre and has no side to drain.
  const sided = shapes.filter(({ shape }) => shape.crest > 9);
  expect(sided.map((s) => s.name)).toEqual(["opening", "deep", "small", "large"]);
  for (const { shape: s } of sided) {
    // Down the middle of a channel, from below the haul road to the toe. It takes in every swale it crosses.
    const clear = (z: number) => Math.min(s.run - 6, ...s.climb.filter((c) => Math.abs(c[2] - z) < 12).map((c) => -c[0] - 9));
    const z = [28, 102, 176].filter((z) => z < s.half - s.corner).sort((a, b) => clear(b) - clear(a))[0]!;
    const from = clear(z);
    expect(from).toBeGreaterThan(8);
    let last = Infinity;
    for (let d = from; d > -6; d -= 0.5) {
      const y = s.final(-d, z);
      expect(y).toBeLessThanOrEqual(last + 1e-9);
      expect(y).toBeLessThanOrEqual(s.final(-d, z + 6) + 1e-9);
      if (d > 0) expect(y).toBeGreaterThanOrEqual(s.base(-d, z));
      last = y;
    }
    expect(last).toBeLessThan(-1);
    expect(s.final(-6, z + 6) - s.final(-6, z)).toBeCloseTo(0.6, 2);
  }
});

test("the haul road reaches the deck at a grade a loaded truck can climb", () => {
  for (const { shape: s } of shapes) {
    for (let k = 1; k < s.climb.length; k++) {
      const [a, b] = [s.climb[k - 1]!, s.climb[k]!];
      expect(b[1]).toBeGreaterThanOrEqual(a[1]);
      expect((b[1] - a[1]) / Math.hypot(b[0] - a[0], b[2] - a[2])).toBeLessThan(0.1);
      // The finished ground is cut to it.
      if (a[1] > 4) expect(s.final(a[0], a[2])).toBeCloseTo(a[1], 0);
    }
    expect(s.climb[0]![1]).toBeLessThan(2);
    expect(s.climb.at(-1)![1]).toBeCloseTo(s.crest, 0);
    expect(s.gateAt(s.high).slice(0, 2)).toEqual([s.climb.at(-1)![0], s.climb.at(-1)![2]]);
    // Wherever the deck stands on the way up, the road comes out level with it.
    for (let f = 0.15; f < 1; f += 0.05) {
      const level = f * s.high;
      const [x, z] = s.gateAt(level);
      const d = s.inward(x, z);
      expect(Math.abs(level * (1 + s.lean * d) + s.deck(x, z) - s.final(x, z))).toBeLessThan(0.15);
    }
  }
});

test("the working face stands on the deck, inside the block, as high as a day's lift or two", () => {
  for (const { shape: s } of shapes) {
    expect(s.bump(s.face.x, s.face.z)).toBeCloseTo(FACE.high, 6);
    expect(s.face.x - FACE.x).toBeGreaterThan(OUTSIDE - s.across);
    expect(s.bump(s.face.x + FACE.x + FACE.high * FACE.run + 0.1, s.face.z)).toBe(0);
  }
});

/** What the vertex shader does with a point's attributes, as its code says. */
const shown = (g: THREE.BufferGeometry, k: number, level: number, lean: number, work: number) => {
  const [l, i] = [g.getAttribute("aLevel"), g.getAttribute("aIn").getX(k)];
  const lid = i > 0 ? level * (1 + lean * i) + l.getY(k) + l.getZ(k) * work : 1e4;
  return Math.max(l.getW(k), Math.min(l.getX(k), lid));
};
test("the block on the GPU has the same surface, and the waste in it is the share of the block's own room", () => {
  const s = shapes[0]!.shape;
  const b = makeBlock(s, { gas: true });
  const top = b.group.getObjectByName("surface") as THREE.Mesh;
  const g = top.geometry;
  const p = g.getAttribute("position");
  for (const [share, working] of [[0, false], [0.3, true], [0.75, true], [1, false]] as const) {
    const level = s.levelAt(share, working);
    b.set(level, working);
    expect(b.uniforms.uLevel.value).toBe(level);
    for (let k = 0; k < p.count; k += 37) {
      const y = shown(g, k, b.uniforms.uLevel.value, b.uniforms.uLean.value, b.uniforms.uWork.value);
      expect(y).toBeCloseTo(s.surface(p.getX(k), p.getZ(k), level, working), 3);
    }
  }
  b.dispose();
});

test("a spot's parts, found all at once for the block's grid, are what each part's own function gives", () => {
  const out = new Float64Array(7);
  const differ: string[] = [];
  for (const { name, shape: s } of shapes)
    // Over the footprint and the ground round it, the axis included, where the signs and zeros are.
    for (let i = 0; i <= 60; i++)
      for (let j = 0; j <= 60; j++) {
        const x = -s.half + (i / 60 - 0.5) * s.half * 2.6;
        const z = j === 30 ? -0 : (j / 60 - 0.5) * s.half * 2.6;
        s.spot(x, z, out);
        const want = [s.final(x, z), s.deck(x, z), s.bump(x, z), s.base(x, z), s.inward(x, z), s.haul(x, z), s.terrace(x, z)];
        for (let k = 0; k < 7; k++) if (!Object.is(out[k], want[k])) differ.push(`${name} at ${x}, ${z}, part ${k}: ${out[k]} against ${want[k]}`);
      }
  expect(differ).toEqual([]);
});

/** The shader three.js would build from `lib` for `m`, and the uniforms it would give it. */
const compile = (m: THREE.Material, lib: { vertexShader: string; fragmentShader: string }) => {
  const shader = { uniforms: {}, vertexShader: lib.vertexShader, fragmentShader: lib.fragmentShader } as unknown as THREE.WebGLProgramParametersWithUniforms;
  m.onBeforeCompile(shader, undefined as never);
  return shader;
};

test("three's own shaders still have the lines this code hooks into", () => {
  const s = shapes[0]!.shape;
  const b = makeBlock(s, { gas: true });
  const top = b.group.getObjectByName("surface") as THREE.Mesh;
  const land = compile(top.material as THREE.Material, THREE.ShaderLib.physical);
  expect(land.vertexShader).toContain("transformed.y += shownAt();");
  for (const line of ["float roughnessFactor = gRough;", "normalize(normalMatrix * gUp)", "diffuseColor.rgb *= colour;"]) expect(land.fragmentShader).toContain(line);
  const cut = compile((b.group.getObjectByName("cut") as THREE.Mesh).material as THREE.Material, THREE.ShaderLib.physical);
  expect(cut.vertexShader).toContain("position.y > 0.5 ? shownAt()");
  for (const line of ["texture2D(uStrata", "log(1.0 - part * part) - uFlow"]) expect(cut.fragmentShader).toContain(line);
  const depth = compile(top.customDepthMaterial!, THREE.ShaderLib.depth);
  expect(depth.vertexShader).toContain("transformed.y += shownAt();");
  const line = compile(outline(s, b.uniforms, {}).material as THREE.Material, THREE.ShaderLib.basic);
  expect(line.vertexShader).toContain("vLeft = aLeft;");
  expect(line.fragmentShader).toContain("discard");
  expect(compile(onSurface(new THREE.MeshStandardMaterial(), b.uniforms, { vertex: "// here" }), THREE.ShaderLib.physical).vertexShader).toContain("// here");
  b.dispose();
});

test("every landfill's block draws with the same shaders, given its own dimensions, so another one picked starts at once", () => {
  for (const gas of [true, false]) {
    const programs = shapes.map(({ name, shape }) => {
      const b = makeBlock(shape, { gas });
      const [top, cut] = ["surface", "cut"].map((n) => (b.group.getObjectByName(n) as THREE.Mesh).material as THREE.Material);
      const land = compile(top!, THREE.ShaderLib.physical);
      const section = compile(cut!, THREE.ShaderLib.physical);
      // What used to be written into the code arrives as uniforms, to the centimetre.
      const cm = (v: number) => Number(v.toFixed(2));
      const u = land.uniforms;
      expect([u.uEvery, u.uLip, u.uRun, u.uPit].map((x) => x!.value), name).toEqual([cm(shape.benches.every), cm(shape.benches.lip), cm(shape.run), cm(shape.pit * shape.slope)]);
      expect(u.uLanes!.value, name).toBe(Math.max(3, Math.round((2 * (shape.half - shape.run)) / (FACE.z * 2))));
      expect(u.uBenched!.value, name).toBe(shape.benches.count ? 1 : 0);
      expect(section.uniforms.uFloor!.value, name).toBe(b.floor);
      expect(section.uniforms.uPipes!.value, name).toBe(Number((shape.pit * shape.slope + 4).toFixed(1)));
      const text = [top!, cut!].map((m, i) => `${m.customProgramCacheKey()}\n${[land, section][i]!.vertexShader}\n${[land, section][i]!.fragmentShader}`);
      b.dispose();
      return text;
    });
    // three.js keeps one program for each key, so the same key must mean the same code.
    for (const p of programs.slice(1)) expect(p).toEqual(programs[0]!);
  }
});

test("a pipe lies on the ground, counts down to the plant and gathers gas on its way", () => {
  const s = shapes[0]!.shape;
  const g = pipes(s, [{ path: [[-90, 40], [1.6, 40]], radius: 0.1, left: 25, flow: [0.02, 0.2] }], 1, 6);
  const [p, along, flow, l] = ["position", "aAlong", "aFlow", "aLevel"].map((n) => g.getAttribute(n)) as [THREE.BufferAttribute, THREE.BufferAttribute, THREE.BufferAttribute, THREE.BufferAttribute];
  expect(along.getX(0)).toBeCloseTo(91.6 + 25, 1);
  expect(along.getX(along.count - 1)).toBeCloseTo(25, 3);
  expect([flow.getX(0), flow.getX(flow.count - 1)].map((v) => +v.toFixed(3))).toEqual([0.02, 0.2]);
  for (let k = 0; k < p.count; k++) {
    expect(p.getY(k)).toBeGreaterThan(0);
    expect(p.getY(k)).toBeLessThan(0.3);
    expect(l.getX(k)).toBeCloseTo(s.final(p.getX(k), 40), 0);
  }
});
