import { describe, expect, setDefaultTimeout, test } from "bun:test";
import * as THREE from "three";
import { stats } from "./kit";
import { blowing, FLARE, flaring, isFine, SKID, makeBlowerSkid, makeFlare, makeWellhead } from "./gasplant";
import { RACK, RISER, TANK, makeLeachateRiser, makeLeachateTank, makeLoadingRack } from "./leachate";
import { makeYard, yarding } from "./yard";

setDefaultTimeout(60_000);
/** Every corner that is drawn, in the model's own frame. */
const corners = (root: THREE.Object3D, each: (p: THREE.Vector3, mesh: THREE.Mesh) => void) => {
  root.updateMatrixWorld(true);
  const p = new THREE.Vector3();
  const m = new THREE.Matrix4();
  root.traverseVisible((o) => {
    if (!(o instanceof THREE.Mesh)) return;
    const pos = o.geometry.getAttribute("position");
    const copies = o instanceof THREE.InstancedMesh ? o.count : 1;
    for (let k = 0; k < copies; k++) {
      m.copy(o.matrixWorld);
      if (o instanceof THREE.InstancedMesh) {
        const own = new THREE.Matrix4();
        o.getMatrixAt(k, own);
        m.multiply(own);
      }
      for (let i = 0; i < pos.count; i++) each(p.fromBufferAttribute(pos, i).applyMatrix4(m), o);
    }
  });
};

describe("leachate tank", () => {
  test("the containment holds the whole tank and a tenth more", () => {
    const { half, thick, floor, height } = TANK.containment;
    const tank = Math.PI * TANK.radius ** 2 * TANK.height;
    expect(tank).toBeGreaterThan(300);
    expect((2 * (half - thick)) ** 2 * (height - floor)).toBeGreaterThan(1.1 * tank);
  });

  test("the target falls as the level rises, by the same share of its board", () => {
    const tank = makeLeachateTank({ containment: false });
    const red: THREE.Object3D[] = [];
    const heights = [0.5, 1.5, 2.5, 3.5].map((level) => {
      tank.set({ level });
      if (!red.length) {
        const before = new Map<THREE.Object3D, number>();
        tank.group.traverse((o) => void before.set(o, o.position.y));
        tank.set({ level: level + 0.1 });
        // The one group that moves down when the level goes up is the target.
        tank.group.traverse((o) => void (o.position.y < before.get(o)! - 1e-6 && red.push(o)));
        tank.set({ level });
      }
      return red[0]!.position.y;
    });
    expect(red).toHaveLength(1);
    const steps = heights.slice(1).map((h, i) => heights[i]! - h);
    for (const s of steps) expect(s).toBeCloseTo(steps[0]!, 9);
    expect(steps[0]!).toBeGreaterThan(0.9);
    expect(steps[0]!).toBeLessThan(1);
  });
});

describe("loading rack", () => {
  const rack = makeLoadingRack();
  test("the lowered arm sits on the hatch in the middle of the lane", () => {
    expect(rack.ports.hatch.y).toBeCloseTo(RACK.hatch, 6);
    expect(rack.ports.hatch.z).toBeCloseTo(RACK.lane, 6);
    expect(rack.ports.tip.x).toBeCloseTo(rack.ports.hatch.x, 6);
    expect(rack.ports.tip.y).toBeLessThan(RACK.hatch - 1);
  });

  test("the drop tube hangs plumb and clears the deck all the way across", () => {
    // The arm is the only part with a turning group three deep.
    const chain: THREE.Object3D[] = [];
    rack.set({ arm: 1 });
    rack.group.traverse((o) => void (Math.abs(o.rotation.z) > 0.1 && o instanceof THREE.Group && o.children.length && chain.push(o)));
    const drop = chain.find((o) => chain.includes(o.parent!))!;
    expect(drop).toBeDefined();
    const up = new THREE.Vector3();
    const q = new THREE.Quaternion();
    const tip = new THREE.Vector3();
    for (let a = 0; a <= 1.0001; a += 0.05) {
      rack.set({ arm: a });
      rack.group.updateMatrixWorld(true);
      up.set(0, 1, 0).applyQuaternion(drop.getWorldQuaternion(q));
      expect(up.y).toBeCloseTo(1, 9);
      drop.localToWorld(tip.set(0, -RACK.drop - 0.06, -0.2));
      // Over the deck and its rail, or beyond them.
      if (Math.abs(tip.x) < 1.77 && tip.z < 0.79) expect(tip.y).toBeGreaterThan(RACK.deck + 1.07);
    }
  });
});

describe("machines", () => {
  test("the submersible pump turns inside the riser without touching it", () => {
    const riser = makeLeachateRiser();
    const seen = (shaft: number) => {
      riser.set({ shaft });
      const at = new Map<THREE.Mesh, string>();
      riser.group.updateMatrixWorld(true);
      riser.group.traverse((o) => void (o instanceof THREE.Mesh && at.set(o, o.matrixWorld.elements.join())));
      return at;
    };
    const [a, b] = [seen(0), seen(1)];
    const turning = [...a.keys()].filter((m) => a.get(m) !== b.get(m));
    expect(turning.length).toBeGreaterThan(2);
    let widest = 0;
    for (const m of turning) {
      const pos = m.geometry.getAttribute("position");
      for (let i = 0; i < pos.count; i++) widest = Math.max(widest, Math.hypot(pos.getY(i), pos.getZ(i)));
    }
    // The bowls are 66 mm inside, the pipe 202 mm.
    expect(widest).toBeLessThan(0.066);
    expect(widest).toBeGreaterThan(0.045);
    expect(RISER.inner).toBeGreaterThan(0.2);
  });

  test("the blower's outlet meets the flare's inlet", () => {
    const [skid, flare] = [makeBlowerSkid({ light: true }), makeFlare({ light: true })];
    expect(skid.ports.outlet.at.y).toBeCloseTo(flare.ports.inlet.at.y, 9);
    expect(skid.ports.outlet.dir.dot(flare.ports.inlet.dir)).toBeCloseTo(1, 9);
    // Nine feet across and forty high.
    expect(2 * FLARE.radius).toBeCloseTo(9 * 0.3048, 2);
    expect(SKID.length).toBeCloseTo(20 * 0.3048, 2);
  });

  test("nothing but footings stands below the ground", () => {
    for (const m of [makeFlare(), makeBlowerSkid(), makeLoadingRack(), makeLeachateTank()]) {
      let low = Infinity;
      corners(m.group, (p) => (low = Math.min(low, p.y)));
      expect(low).toBeGreaterThan(-0.4);
      expect(Number.isFinite(low)).toBe(true);
    }
  });
});

test("every assembly keeps to its budget", () => {
  const full = [makeFlare(), makeBlowerSkid(), makeWellhead(), makeLeachateTank(), makeLoadingRack(), makeLeachateRiser()];
  for (const m of full) expect(stats(m.group).drawCalls).toBeLessThanOrEqual(40);
  const far = [makeFlare, makeBlowerSkid, makeWellhead, makeLeachateTank, makeLoadingRack, makeLeachateRiser].map((make) => make({ light: true }));
  for (const m of far) expect(stats(m.group).triangles).toBeLessThanOrEqual(9000);
});

/** Every object's place and every mesh's numbers and paint, in order: two builds that agree here draw the same. */
const print = (root: THREE.Object3D) => {
  const digest = (a: ArrayLike<number> & { buffer: ArrayBufferLike; byteOffset: number; byteLength: number }) => {
    const b = new Uint8Array(a.buffer, a.byteOffset, a.byteLength);
    let h = 2166136261;
    for (let i = 0; i < b.length; i++) h = Math.imul(h ^ b[i]!, 16777619);
    return `${h >>> 0}:${b.length}`;
  };
  root.updateMatrixWorld(true);
  const rows: string[] = [];
  root.traverse((o) => {
    const row: unknown[] = [o.type, o.name, o.visible, o.matrixWorld.elements.join()];
    if (o instanceof THREE.Mesh) {
      const g = o.geometry as THREE.BufferGeometry;
      for (const k of Object.keys(g.attributes).sort()) row.push(k, digest(g.attributes[k]!.array as Float32Array));
      if (g.index) row.push(digest(g.index.array as Uint32Array));
      for (const m of [o.material].flat() as THREE.MeshStandardMaterial[]) row.push(m.type, m.color?.getHex(), m.roughness, m.metalness, m.transparent, m.side);
    }
    rows.push(JSON.stringify(row));
  });
  return rows;
};

test("built in steps, far and close side by side, the flare, the blower and the yard are what they are at once", () => {
  // Far or close holds only while each step runs: neither leaks into the other's steps, nor into what is made between.
  const steps = [flaring({ light: true }), blowing({ light: true }), flaring(), blowing(), yarding({ light: true }), yarding()];
  const made: (THREE.Object3D | undefined)[] = steps.map(() => undefined);
  const head = print(makeWellhead().group);
  let rounds = 0;
  while (made.some((m) => !m)) {
    steps.forEach((s, k) => {
      if (made[k]) return;
      const r = s.next();
      if (r.done) made[k] = r.value.group;
    });
    expect(isFine()).toBe(true);
    expect(print(makeWellhead().group)).toEqual(head);
    rounds++;
  }
  expect(rounds).toBeGreaterThan(5);
  const once = [makeFlare({ light: true }), makeBlowerSkid({ light: true }), makeFlare(), makeBlowerSkid(), makeYard({ light: true }), makeYard()];
  once.forEach((m, k) => expect(print(made[k]!)).toEqual(print(m.group)));
  // The far ones are far: fewer parts than the close ones.
  expect(print(made[0]!).length).toBeLessThan(print(made[2]!).length);
  expect(print(made[1]!).length).toBeLessThan(print(made[3]!).length);
  expect(print(made[4]!).length).toBeLessThan(print(made[5]!).length);
});
