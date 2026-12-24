/**
 * Works out how the site's gulls fly, on FrankenSim's flapping wing, and keeps it in `models/gull-flight.json`.
 *
 *   bun src/gull-flight.ts     # part of `bun run physics`
 */
import * as THREE from "three";
import type { Physics } from "./client/physics";
import type { Machine } from "./machine";
import type { Style } from "./models/gull-flight";
import { GLIDE, makeGull } from "./models/gulls";
import { physics } from "./physics-node";

const STRIPS = 8;
/** The wing as drawn, spread flat and seen from above: its span, and its chord on each of a few strips. */
export function drawn(): { span: number; area: number; outline: number[] } {
  const { group, dispose } = makeGull({ ...GLIDE, droop: 0, elevation: 0, flex: 0, twist: 0 });
  group.updateMatrixWorld(true);
  const at: THREE.Vector3[] = [];
  const m = new THREE.Matrix4();
  group.traverse((o) => {
    if (!(o instanceof THREE.InstancedMesh) || o.name !== "feathers") return;
    const size = o.geometry.getAttribute("aSize") as THREE.InstancedBufferAttribute;
    for (let k = 0; k < o.count; k++) {
      o.getMatrixAt(k, m);
      m.premultiply(o.matrixWorld);
      // Along each shaft, out to where its tip rounds off.
      for (let s = 0; s <= 20; s++) at.push(new THREE.Vector3((s / 20) * size.getX(k), 0, 0).applyMatrix4(m));
    }
  });
  dispose();
  const half = Math.max(...at.map((p) => p.x));
  // The tail lies behind the body, inside the first few centimetres of either wing.
  const wing = at.filter((p) => p.x > 0.1 || p.z > -0.1);
  const outline = Array.from({ length: STRIPS }, (_, i) => {
    const near = wing.filter((p) => p.x >= (i / STRIPS) * half && p.x <= ((i + 1) / STRIPS) * half).map((p) => p.z);
    return Math.max(...near) - Math.min(...near);
  });
  return { span: 2 * half, area: (2 * half * outline.reduce((a, b) => a + b)) / STRIPS, outline };
}

const round = (x: number) => Number(x.toPrecision(5));
/** The wing the engine is given, and every way of flying it, each still to be worked out. */
export async function ways(engine: Physics) {
  const { BIRD, KEPT, LOADS, SPEEDS } = await import("./models/gull-flight");
  const { span, area, outline } = drawn();
  const styles = SPEEDS.flatMap((airspeed) =>
    LOADS.map((load) => (): Style => {
      // In a turn the wings lift along the bird's own up, and more of them than its weight.
      const f = engine.gull({ mass: BIRD.mass, span, area, kept: KEPT, outline }, { airspeed, beats: BIRD.beats, load, climb: BIRD.climb / load });
      return { airspeed, load, stroke: round(f.stroke), incidence: round(f.incidence), twist: round(f.twist), watts: round(f.watts), sink: round(f.sink), bob: f.bob.map(round) };
    }),
  );
  return { span: round(span), area: round(area), outline: outline.map(round), styles };
}
export async function work(engine: Physics) {
  const all = await ways(engine);
  return { ...all, styles: all.styles.map((fly) => fly()) };
}

/** Regenerate the full table from the checked pair without rewriting the reference. */
export async function checkFlights(machine: Machine) {
  const generated = await work(await physics(machine));
  if (!machine.flight.equals(Buffer.from(JSON.stringify(generated) + "\n")))
    throw Error("The machines and the recorded gull flights disagree. Check the source and run `bun run physics` together.");
  return generated.styles.length;
}

if (import.meta.main) {
  const all = await work(await physics());
  await Bun.write(`${import.meta.dir}/models/gull-flight.json`, `${JSON.stringify(all)}\n`);
  for (const s of all.styles) console.log(`${s.airspeed} m/s, ${s.load} weights: sweeps ${((s.stroke * 360) / Math.PI).toFixed(0)} degrees, ${s.watts.toFixed(1)} W, sinks ${s.sink.toFixed(2)} m/s`);
}
