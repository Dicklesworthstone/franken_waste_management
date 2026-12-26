import { describe, expect, setDefaultTimeout, test } from "bun:test";
import * as THREE from "three";
import { gravelling, gravelNormal, gravelPixels } from "./kit";
import { shapeOf } from "./landfill-ground";
import { DRAIN, makeEdge, STEP, STONE, trickle, type Lift } from "./liner";
import { atOnce } from "./slowly";

setDefaultTimeout(60_000);

/** The landfill the page opens on, then a deep one and a small one. */
const SITES = {
  opening: { area: 400_639, volume: 11_913_429 },
  deep: { area: 400_000, volume: 62_000_000 },
  small: { area: 48_400, volume: 968_000 },
};
const YEARS = 24;
/** Years of 0.6 m each, measured where the floor meets the side slope. */
const filled = (shape: ReturnType<typeof shapeOf>): Lift[] => {
  const x = -shape.pit * shape.slope - 9;
  return Array.from({ length: YEARS }, (_, i) => ({ level: (shape.base(x, 0) + 0.6 * (i + 1) - shape.deck(x, 0)) / (1 + shape.lean * shape.inward(x, 0)), soil: 0.12, full: 1 }));
};

describe("the trickle in the drain", () => {
  // A pipe running full, by Manning's formula as the handbooks print it: Q = 0.312 D^(8/3) S^(1/2) / n.
  const [radius, grade, rough] = [DRAIN.inner, 0.01, 0.01];
  const whole = (0.312 * (2 * radius) ** (8 / 3) * Math.sqrt(grade)) / rough;

  test("half of what a full pipe carries fills it to the middle", () => {
    const half = trickle(whole / 2, radius, grade, rough);
    expect(half.depth / radius).toBeCloseTo(1, 2);
    expect(half.width / (2 * radius)).toBeCloseTo(1, 3);
  });

  test("the area it fills, summed in thin slices, times its speed is the flow that came in", () => {
    for (const share of [1e-4, 0.02, 0.3, 0.8]) {
      const run = trickle(whole * share, radius, grade, rough);
      let area = 0;
      const slice = run.depth / 4000;
      for (let y = slice / 2; y < run.depth; y += slice) area += 2 * Math.sqrt(radius ** 2 - (radius - y) ** 2) * slice;
      expect((area * run.speed) / (whole * share)).toBeCloseTo(1, 3);
    }
  });
});

for (const [name, site] of Object.entries(SITES)) {
  describe(`${name}: the foot of the cut`, () => {
    const shape = shapeOf(site);
    const all = filled(shape);
    const edge = atOnce(makeEdge(shape, all, { count: 900 }));
    const floor = shape.base(edge.x, 0);
    /** Where every copy of an instanced part stands, those put away left out. */
    const copies = (part: THREE.InstancedMesh) => {
      const m = new THREE.Matrix4();
      return Array.from({ length: part.count }, (_, i) => {
        part.getMatrixAt(i, m);
        return { at: new THREE.Vector3().setFromMatrixPosition(m), size: m.getMaxScaleOnAxis() };
      }).filter((c) => c.size > 1e-4);
    };
    const litter = () => {
      const found: { kind: string; at: THREE.Vector3; size: number }[] = [];
      edge.group.getObjectByName("litter")!.traverse((x) => {
        if (x instanceof THREE.InstancedMesh) for (const c of copies(x)) found.push({ kind: x.name, ...c });
      });
      return found;
    };

    test("a year reads as thick as the engine made it", () => {
      for (const lift of all.slice(0, 3)) {
        const flat = lift.level * (1 + shape.lean * shape.inward(edge.x, 0)) + shape.deck(edge.x, 0);
        expect(flat).toBeGreaterThan(floor + 0.3);
        // The cut lets its seams wander, but one near the liner has nothing to sink into.
        expect(Math.abs(edge.top(lift.level, edge.x) - flat)).toBeLessThan(0.05 + 0.1 * (flat - floor));
      }
    });

    test("nothing is in the pipe but water", () => {
      const axis = floor - DRAIN.under;
      let stones = 0;
      edge.group.traverse((x) => {
        if (!(x instanceof THREE.InstancedMesh) || x.parent?.name === "litter" || x.material instanceof THREE.MeshBasicMaterial) return;
        for (const { at } of copies(x)) {
          if (at.z > -STEP.crest) continue;
          stones++;
          if (Math.abs(at.x - edge.x) < 0.5) expect(Math.hypot(at.x - edge.x, at.y - axis)).toBeGreaterThan(DRAIN.inner);
        }
      });
      expect(stones).toBeGreaterThan(5000);
    });

    test("the drain lies in its stone, over the clay", () => {
      expect(edge.under(edge.x)).toBeCloseTo(STONE, 6);
      expect(DRAIN.under + DRAIN.outer).toBeLessThan(STONE);
      expect(DRAIN.under - DRAIN.outer).toBeGreaterThan(0);
    });

    test("only the years that are in are drawn, and nothing long or hard lies on the liner", () => {
      edge.lay([]);
      expect(litter()).toHaveLength(0);
      let last = 0;
      for (const years of [1, 3, YEARS]) {
        edge.lay(all.slice(0, years));
        const things = litter();
        expect(things.length).toBeGreaterThan(last);
        last = things.length;
        for (const { kind, at } of things) {
          expect(at.y).toBeLessThan(edge.top(all[years - 1]!.level, at.x) + 0.35);
          if (/^(timber|pallet|tyre|pail|cushion)$/.test(kind)) expect(at.y - shape.base(at.x, 0)).toBeGreaterThan(1.2);
        }
      }
    });

    test("it lets go of what it made", () => {
      let gone = 0;
      const own: THREE.BufferGeometry[] = [];
      edge.group.traverse((x) => {
        if (x instanceof THREE.Mesh && x.userData.own) own.push(x.geometry);
      });
      for (const g of own) g.addEventListener("dispose", () => gone++);
      edge.dispose();
      expect(own.length).toBeGreaterThan(6);
      expect(gone).toBe(own.length);
    });
  });
}

test("the soils' gravel is made 32 rows a step, and every soil shares the one map", () => {
  // Made afresh in steps, its pixels are the map's, whichever made it first.
  const job = gravelPixels();
  let steps = 1;
  let r = job.next();
  for (; !r.done; r = job.next()) steps++;
  expect(steps).toBeGreaterThanOrEqual(12);
  const map = gravelNormal();
  expect(Buffer.from(r.value).equals(Buffer.from(map.image.data as Uint8Array))).toBe(true);
  // Once made, a stepped run finds it made, and gives the same texture.
  const again = gravelling().next();
  expect(again.done).toBe(true);
  expect(again.value).toBe(map);
});
