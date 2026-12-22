/**
 * Gears with true involute teeth, so a pair set at its working centres meshes tooth for tooth.
 *
 * The flank is the involute FrankenSim's gear crate (`fs_machine::gears`) uses; src/models/models.test.ts holds the two
 * together. Units are metres and radians. A gear lies in the x–y plane, its axis is z, and a tooth is centred on +x.
 */
import * as THREE from "three";

const TAU = Math.PI * 2;

export interface GearSpec {
  teeth: number;
  module: number;
  /** Pressure angle, radians. */
  pressure: number;
  /** A ring gear: its teeth point inwards. */
  internal?: boolean;
  /** Tooth thinning at the pitch circle, metres, for running clearance. */
  backlash?: number;
}
export const PRESSURE_20 = (20 * Math.PI) / 180;

const inv = (a: number) => Math.tan(a) - a;

/** Pitch, base, tip and root radii. Full-depth teeth: one module of addendum, one and a quarter of dedendum. */
export function radii(g: GearSpec) {
  const pitch = (g.teeth * g.module) / 2;
  return {
    pitch,
    base: pitch * Math.cos(g.pressure),
    tip: g.internal ? pitch - g.module : pitch + g.module,
    root: g.internal ? pitch + 1.25 * g.module : pitch - 1.25 * g.module,
  };
}

/** Half the angle a tooth covers at radius `r`. For a ring gear it is half the angle of the gap between two teeth. */
export function halfTooth(g: GearSpec, r: number): number {
  const { pitch, base } = radii(g);
  const thin = (g.internal ? -1 : 1) * (g.backlash ?? 0);
  const atPitch = Math.PI / (2 * g.teeth) - thin / (2 * pitch);
  const a = r <= base ? 0 : Math.acos(base / r);
  return atPitch + inv(g.pressure) - inv(a);
}

/** The outline of the whole gear, counter-clockwise. For a ring gear it is the outline of its toothed bore. */
export function outline(g: GearSpec, flank = 7): THREE.Vector2[] {
  const { base, tip, root } = radii(g);
  const [inner, outer] = g.internal ? [tip, root] : [root, tip];
  const from = Math.max(inner, base);
  const side: [r: number, half: number][] = [];
  for (let i = 0; i <= flank; i++) {
    // Even steps of roll angle put the points where the curve bends.
    const t0 = Math.sqrt((from / base) ** 2 - 1);
    const t1 = Math.sqrt((outer / base) ** 2 - 1);
    const t = t0 + ((t1 - t0) * i) / flank;
    const r = base * Math.sqrt(1 + t * t);
    side.push([r, halfTooth(g, r)]);
  }
  const pitchAngle = TAU / g.teeth;
  const pts: THREE.Vector2[] = [];
  const put = (r: number, a: number) => pts.push(new THREE.Vector2(r * Math.cos(a), r * Math.sin(a)));
  const foot = side[0]![1];
  for (let n = 0; n < g.teeth; n++) {
    const c = n * pitchAngle;
    // Below the base circle the flank runs straight in and turns into the root with a fillet.
    if (inner < from) {
      const gap = pitchAngle / 2 - foot;
      const fillet = Math.min(0.3 * g.module, gap * inner * 0.8);
      put(inner, c - foot - fillet / inner);
      put(inner + fillet * 0.3, c - foot - (fillet * 0.3) / inner);
      put(inner + fillet, c - foot);
    }
    for (const [r, h] of side) put(r, c - h);
    for (let i = side.length - 1; i >= 0; i--) put(side[i]![0], c + side[i]![1]);
    if (inner < from) {
      const gap = pitchAngle / 2 - foot;
      const fillet = Math.min(0.3 * g.module, gap * inner * 0.8);
      put(inner + fillet, c + foot);
      put(inner + fillet * 0.3, c + foot + (fillet * 0.3) / inner);
      put(inner, c + foot + fillet / inner);
    }
  }
  return pts;
}

export interface Body {
  /** Radius of the bore, or of the rim of a ring gear. */
  bore: number;
  /** Lightening holes: how many, their radius, and the circle they stand on. */
  holes?: { n: number; r: number; on: number };
  /** Chamfer on the tooth ends. */
  chamfer?: number;
}

/** A spur gear as a solid, centred on its axis. */
export function spur(g: GearSpec, face: number, body: Body): THREE.BufferGeometry {
  const line = outline(g);
  const shape = new THREE.Shape();
  const circle = (r: number) => new THREE.Path().absarc(0, 0, r, 0, TAU, true);
  if (g.internal) {
    shape.absarc(0, 0, body.bore, 0, TAU, false);
    shape.holes.push(new THREE.Path([...line].reverse()));
  } else {
    shape.setFromPoints(line);
    shape.holes.push(circle(body.bore));
    for (let i = 0; i < (body.holes?.n ?? 0); i++) {
      const a = (i * TAU) / body.holes!.n;
      const h = new THREE.Path();
      h.absarc(body.holes!.on * Math.cos(a), body.holes!.on * Math.sin(a), body.holes!.r, 0, TAU, true);
      shape.holes.push(h);
    }
  }
  const c = body.chamfer ?? g.module * 0.12;
  const geometry = new THREE.ExtrudeGeometry(shape, {
    depth: face - 2 * c,
    bevelEnabled: true,
    bevelThickness: c,
    bevelSize: c,
    bevelOffset: -c,
    bevelSegments: 1,
    curveSegments: 48,
  });
  geometry.translate(0, 0, -face / 2 + c);
  return geometry;
}

/** The turn that puts a planet's tooth gap on the sun's tooth, for a planet at `at` round a sun turned by `sun`. */
export const planetPhase = (sunTeeth: number, planetTeeth: number, at: number, sun: number) =>
  at + Math.PI - Math.PI / planetTeeth + ((at - sun) * sunTeeth) / planetTeeth;
/** The turn that puts a ring gear's gap on the tooth a planet at `at`, turned by `planet`, shows it. */
export const ringPhase = (planetTeeth: number, ringTeeth: number, at: number, planet: number) => at - ((at - planet) * planetTeeth) / ringTeeth;

export interface BevelSpec {
  teeth: number;
  /** Teeth on the gear it runs with, at right angles. */
  mate: number;
  /** Module at the large end. */
  module: number;
  pressure: number;
  face: number;
  /** Spiral angle at mid-face, radians. The two gears of a pair take opposite hands. */
  spiral?: number;
}
/** Half-angle of a bevel gear's pitch cone. */
export const pitchCone = (b: BevelSpec) => Math.atan(b.teeth / b.mate);

/**
 * A spiral bevel gear. Its teeth are the involute of the equivalent spur gear on the back cone (Tredgold's
 * construction), shrinking towards the apex, which is the origin. The axis is +z and the large end is furthest out.
 */
export function bevel(b: BevelSpec, bore: number, back: number): THREE.BufferGeometry {
  const cone = pitchCone(b);
  const R = (b.teeth * b.module) / 2 / Math.sin(cone);
  const virtual: GearSpec = { teeth: b.teeth / Math.cos(cone), module: b.module, pressure: b.pressure };
  const v = radii(virtual);
  const steps = 5;
  const side: [h: number, half: number][] = [];
  const low = Math.max(v.root, v.base);
  if (v.root < low) side.push([v.root - v.pitch, halfTooth(virtual, low) * 1.12]);
  for (let i = 0; i <= steps; i++) {
    const r = low + ((v.tip - low) * i) / steps;
    side.push([r - v.pitch, halfTooth(virtual, r)]);
  }
  // One tooth: up one flank, down the other, then along the root to the next.
  const tooth: [h: number, a: number][] = [
    ...side.map(([h, a]): [number, number] => [h, -a / Math.cos(cone)]),
    ...[...side].reverse().map(([h, a]): [number, number] => [h, a / Math.cos(cone)]),
  ];
  const ring: [h: number, a: number][] = [];
  for (let n = 0; n < b.teeth; n++) for (const [h, a] of tooth) ring.push([h, a + (n * TAU) / b.teeth]);
  const slices = 7;
  const pos: number[] = [];
  const at = (s: number, h: number, a: number) => {
    // Distance along the cone, from the small end to the large.
    const rho = R - b.face + (b.face * s) / slices;
    const k = rho / R;
    const turn = (Math.tan(b.spiral ?? 0) * (rho - R + b.face / 2)) / ((R - b.face / 2) * Math.sin(cone));
    const radial = rho * Math.sin(cone) + k * h * Math.cos(cone);
    const z = rho * Math.cos(cone) - k * h * Math.sin(cone);
    return [radial * Math.cos(a + turn), radial * Math.sin(a + turn), z] as const;
  };
  const index: number[] = [];
  const m = ring.length;
  for (let s = 0; s <= slices; s++) for (const [h, a] of ring) pos.push(...at(s, h, a));
  for (let s = 0; s < slices; s++)
    for (let i = 0; i < m; i++) {
      const j = (i + 1) % m;
      const [p, q, r, t] = [s * m + i, s * m + j, (s + 1) * m + i, (s + 1) * m + j];
      index.push(p, q, t, p, t, r);
    }
  // Close both ends down to the bore, and give the large end a hub.
  const cap = (s: number, z: number, flip: boolean) => {
    const base = pos.length / 3;
    for (const [h, a] of ring) pos.push(...at(s, h, a));
    for (const [, a] of ring) pos.push(bore * Math.cos(a), bore * Math.sin(a), z);
    for (let i = 0; i < m; i++) {
      const j = (i + 1) % m;
      const quad = [base + i, base + j, base + m + j, base + i, base + m + j, base + m + i];
      index.push(...(flip ? quad.reverse() : quad));
    }
  };
  cap(0, (R - b.face) * Math.cos(cone), true);
  cap(slices, R * Math.cos(cone) + back, false);
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.setIndex(index);
  const flat = g.toNonIndexed();
  flat.computeVertexNormals();
  g.dispose();
  return flat;
}
