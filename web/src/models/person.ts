/**
 * Whoever is at the controls: a seated adult 1.75 m tall in jeans, boots, a hard hat and a high-visibility vest. Every
 * limb is a skin stretched over oval sections, so shoulders, knees and elbows run on from what they join.
 *
 * Metres, in the seat's own frame: the floor is at y = 0 and the person faces +z.
 */
import * as THREE from "three";
import { mergeGeometries } from "three/examples/jsm/utils/BufferGeometryUtils.js";
import { v3, type V3 } from "./kit";
import { atOnce } from "./slowly";

const cloth = (color: string, roughness = 0.92) => new THREE.MeshStandardMaterial({ color, roughness });
const SKIN = cloth("#a8714c", 0.62);
const VEST = cloth("#f2561d", 0.8);
const SHIRT = cloth("#2f3a45");
const JEANS = cloth("#34455f", 0.95);
const BOOT = cloth("#4a3323", 0.7);
const SOLE = cloth("#1b1917", 0.9);
const HAT = new THREE.MeshPhysicalMaterial({ color: "#f3f1ea", roughness: 0.35, clearcoat: 0.6, clearcoatRoughness: 0.25 });
const BAND = new THREE.MeshStandardMaterial({ color: "#d9dde0", roughness: 0.3, metalness: 0.35 });
const LENS = new THREE.MeshStandardMaterial({ color: "#14181b", roughness: 0.12, metalness: 0.3 });
const HAIR = cloth("#2a1d15", 0.85);
const WHOLE = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.72 });

/** An oval section: where its middle is, and its half-widths across and through the body. */
type Oval = [at: V3, across: number, through: number];
/** A skin over ovals, closed at both ends. `side` is the direction their first half-width lies along. */
function skin(parent: THREE.Object3D, mat: THREE.Material, ovals: Oval[], side = v3(1, 0, 0), round = 16, steps = 5) {
  const path = new THREE.CatmullRomCurve3(ovals.map((o) => o[0]), false, "centripetal");
  const n = (ovals.length - 1) * steps;
  const pos: number[] = [];
  const index: number[] = [];
  const at = (k: number, t: number) => {
    const i = Math.min(ovals.length - 2, Math.floor(t));
    const f = t - i;
    const [a, b, c, d] = [ovals[Math.max(0, i - 1)]!, ovals[i]!, ovals[i + 1]!, ovals[Math.min(ovals.length - 1, i + 2)]!].map((o) => o[k] as number) as [number, number, number, number];
    // Never past the sections given, so that nothing bulges between them.
    const v = 0.5 * (2 * b + (c - a) * f + (2 * a - 5 * b + 4 * c - d) * f * f + (3 * b - a - 3 * c + d) * f * f * f);
    return Math.min(Math.max(b, c), Math.max(Math.min(b, c), v));
  };
  const [p, along, x, z] = [v3(), v3(), v3(), v3()];
  for (let s = 0; s <= n; s++) {
    const t = s / steps;
    path.getPoint(t / (ovals.length - 1), p);
    path.getTangent(t / (ovals.length - 1), along);
    z.crossVectors(side, along).normalize();
    x.crossVectors(along, z).normalize();
    // The ends draw in, so that they are rounded off.
    for (let k = 0; k < round; k++) {
      const a = (k / round) * Math.PI * 2;
      const [c, q] = [Math.cos(a) * at(1, t), Math.sin(a) * at(2, t)];
      pos.push(p.x + x.x * c + z.x * q, p.y + x.y * c + z.y * q, p.z + x.z * c + z.z * q);
      if (s < n) {
        const [i, j] = [s * round + k, s * round + ((k + 1) % round)];
        index.push(i, i + round, j, j, i + round, j + round);
      }
    }
  }
  for (const [s, o] of [[0, ovals[0]!], [n, ovals.at(-1)!]] as const) {
    const c = pos.length / 3;
    pos.push(o[0].x, o[0].y, o[0].z);
    for (let k = 0; k < round; k++) {
      const [i, j] = [s * round + k, s * round + ((k + 1) % round)];
      index.push(...(s ? [j, i, c] : [i, j, c]));
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.setIndex(index);
  g.computeVertexNormals();
  const m = new THREE.Mesh(g, mat);
  parent.add(m);
  return m;
}

export interface Seated {
  /** Height of the cushion over the floor. */
  cushion: number;
  /** Where each hand is, left then right. The person's left is +x. */
  hands: [V3, V3];
  /** Where the balls of the feet rest. */
  feet?: [V3, V3];
}
export const makePerson = (parent: THREE.Object3D, o: Seated) => atOnce(seating(parent, o));
/** The same in short steps, for `slowly`. */
export function* seating(parent: THREE.Object3D, o: Seated): Generator<void, THREE.Mesh> {
  const g = new THREE.Group();
  parent.add(g);
  const hip = o.cushion + 0.09;
  // Leaning back against the seat.
  const up = (h: number, forward = 0) => v3(0, hip + h, -0.1 - h * 0.14 + forward);
  const body: Oval[] = [[up(-0.1, 0.02), 0.13, 0.1], [up(-0.06, 0.02), 0.175, 0.125], [up(0.04, 0.02), 0.172, 0.128], [up(0.16, 0.02), 0.152, 0.118], [up(0.3, 0.01), 0.168, 0.12], [up(0.41), 0.182, 0.112], [up(0.48), 0.15, 0.085], [up(0.52), 0.07, 0.06]];
  skin(g, SHIRT, body, undefined, 24);
  const vest = body.slice(1, -1).map(([p, a, b]): Oval => [p.clone(), a + 0.012, b + 0.014]);
  skin(g, VEST, vest, undefined, 24);
  // Two bands round the vest and one over each shoulder.
  for (const h of [0.1, 0.24]) {
    const [a, b] = h < 0.2 ? [0.177, 0.137] : [0.177, 0.136];
    skin(g, BAND, [[up(h, 0.02), a, b], [up(h + 0.05, 0.02), a, b]], undefined, 24, 1);
  }
  for (const s of [1, -1]) {
    const over = [up(0.29, 0.147), up(0.38, 0.137), up(0.455, 0.1), up(0.484, 0.02), up(0.47, -0.06), up(0.4, -0.12), up(0.29, -0.137)];
    skin(g, BAND, over.map((p): Oval => [p.setX(s * 0.095), 0.023, 0.004]), undefined, 8);
  }

  for (const [i, s] of [1, -1].entries()) {
    yield;
    const hand = o.hands[i]!;
    const shoulder = up(0.435).setX(s * 0.185);
    // An elbow hangs down and out from the line between shoulder and hand.
    const reach = hand.clone().sub(shoulder);
    const [upper, lower] = [0.29, 0.27];
    const far = Math.min(reach.length(), upper + lower - 0.005);
    const along = (upper * upper - lower * lower + far * far) / (2 * far);
    const out = v3(s * 0.45, -1, -0.15);
    reach.normalize();
    out.addScaledVector(reach, -out.dot(reach)).normalize();
    const elbow = shoulder.clone().addScaledVector(reach, along).addScaledVector(out, Math.sqrt(Math.max(0, upper * upper - along * along)));
    const mid = (a: V3, b: V3, t: number) => a.clone().lerp(b, t);
    skin(g, SHIRT, [[mid(shoulder, elbow, -0.12), 0.035, 0.04], [shoulder, 0.062, 0.064], [mid(shoulder, elbow, 0.45), 0.053, 0.055], [elbow, 0.045, 0.047], [mid(elbow, hand, 0.35), 0.045, 0.043], [mid(elbow, hand, 0.72), 0.034, 0.032]], v3(0, 0, 1));
    skin(g, SKIN, [[mid(elbow, hand, 0.68), 0.027, 0.024], [mid(elbow, hand, 0.84), 0.027, 0.02], [mid(elbow, hand, 0.95), 0.042, 0.022], [mid(elbow, hand, 1.05), 0.046, 0.028], [mid(elbow, hand, 1.16), 0.034, 0.022]], v3(1, 0, 0), 12, 3);

    const ball = o.feet?.[i] ?? v3(s * 0.17, 0.03, 0.62);
    const heel = ball.clone().add(v3(0, 0.005, -0.17));
    const ankle = heel.clone().add(v3(0, 0.1, 0.02));
    const socket = v3(s * 0.095, hip - 0.005, -0.08);
    // The knee stands over the line between hip and ankle.
    const leg = ankle.clone().sub(socket);
    const [thigh, shin] = [0.43, 0.42];
    const d = Math.min(leg.length(), thigh + shin - 0.01);
    const share = (thigh * thigh - shin * shin + d * d) / (2 * d);
    leg.normalize();
    const over = v3(0, 1, 0.6);
    over.addScaledVector(leg, -over.dot(leg)).normalize();
    const knee = socket.clone().addScaledVector(leg, share).addScaledVector(over, Math.sqrt(Math.max(0, thigh * thigh - share * share)));
    skin(g, JEANS, [[mid(socket, knee, -0.14), 0.06, 0.06], [socket, 0.088, 0.09], [mid(socket, knee, 0.45), 0.078, 0.078], [knee, 0.061, 0.063], [mid(knee, ankle, 0.3), 0.06, 0.063], [mid(knee, ankle, 0.8), 0.052, 0.056], [mid(knee, ankle, 0.93), 0.056, 0.06]]);
    skin(g, BOOT, [[mid(knee, ankle, 0.82), 0.045, 0.048], [ankle, 0.043, 0.05], [mid(ankle, heel, 0.55).add(v3(0, 0, 0.03)), 0.044, 0.062], [mid(heel, ball, 0.55).add(v3(0, 0.03, 0)), 0.045, 0.045], [ball.clone().add(v3(0, 0.022, 0.02)), 0.05, 0.034], [ball.clone().add(v3(0, 0.016, 0.09)), 0.036, 0.024]], undefined, 14, 4);
    yield;
    skin(g, SOLE, [[heel.clone().add(v3(0, -0.012, -0.035)), 0.032, 0.012], [heel.clone().add(v3(0, -0.012, 0.04)), 0.04, 0.014], [ball.clone().add(v3(0, -0.008, 0.02)), 0.052, 0.014], [ball.clone().add(v3(0, -0.004, 0.1)), 0.034, 0.012]], undefined, 10, 3);
  }

  /* The head looks a little down, at the ground ahead. */
  yield;
  const neck = up(0.485, 0.012);
  skin(g, SKIN, [[neck, 0.06, 0.06], [neck.clone().add(v3(0, 0.05, 0.012)), 0.052, 0.055], [neck.clone().add(v3(0, 0.12, 0.022)), 0.054, 0.058]], undefined, 16, 3);
  const head = new THREE.Group();
  head.position.copy(neck).add(v3(0, 0.185, 0.035));
  head.rotation.x = 0.12;
  g.add(head);
  skin(head, SKIN, [[v3(0, -0.112, 0.045), 0.022, 0.024], [v3(0, -0.098, 0.036), 0.044, 0.05], [v3(0, -0.06, 0.018), 0.062, 0.078], [v3(0, -0.01, 0.006), 0.073, 0.09], [v3(0, 0.05, 0), 0.077, 0.096], [v3(0, 0.1, -0.006), 0.062, 0.076], [v3(0, 0.122, -0.008), 0.03, 0.036]], undefined, 22);
  skin(head, HAIR, [[v3(0, -0.07, -0.03), 0.058, 0.05], [v3(0, -0.01, -0.024), 0.077, 0.074], [v3(0, 0.05, -0.02), 0.081, 0.084], [v3(0, 0.08, -0.015), 0.075, 0.08]], undefined, 20);
  skin(head, SKIN, [[v3(0, 0.022, 0.09), 0.009, 0.01], [v3(0, -0.004, 0.103), 0.012, 0.012], [v3(0, -0.022, 0.106), 0.017, 0.013], [v3(0, -0.032, 0.096), 0.013, 0.008]], undefined, 10, 3);
  for (const s of [1, -1]) {
    skin(head, SKIN, [[v3(s * 0.077, -0.022, -0.006), 0.006, 0.011], [v3(s * 0.083, 0.004, -0.01), 0.009, 0.018], [v3(s * 0.082, 0.026, -0.012), 0.007, 0.016]], undefined, 10, 3);
    // Safety glasses.
    const lens = new THREE.Mesh(new THREE.SphereGeometry(0.03, 14, 10), LENS);
    lens.scale.set(1.05, 0.72, 0.4);
    lens.position.set(s * 0.034, 0.022, 0.083);
    lens.rotation.y = s * 0.35;
    head.add(lens);
  }
  const shell = new THREE.Mesh(
    new THREE.LatheGeometry([[0, 0.093], [0.03, 0.09], [0.06, 0.078], [0.085, 0.055], [0.098, 0.025], [0.102, 0], [0.114, -0.006], [0.114, -0.01], [0.099, -0.007]].reverse().map(([r, y]) => new THREE.Vector2(r, y)), 32),
    HAT,
  );
  shell.scale.set(0.98, 1, 1.16);
  shell.position.set(0, 0.062, 0);
  shell.rotation.x = -0.06;
  head.add(shell);
  const peak = new THREE.Mesh(new THREE.CylinderGeometry(0.095, 0.1, 0.005, 24, 1, false, -Math.PI / 2, Math.PI), HAT);
  peak.scale.set(0.98, 1, 1.62);
  peak.position.set(0, 0.052, 0.018);
  peak.rotation.x = 0.1;
  head.add(peak);
  for (const x of [-0.03, 0, 0.03]) {
    const rib = new THREE.Mesh(new THREE.TorusGeometry(0.0975, 0.0045, 6, 24, Math.PI), HAT);
    rib.rotation.y = Math.PI / 2;
    rib.scale.set(1.13, 0.93, 1);
    rib.position.set(x, 0.061, 0);
    head.add(rib);
  }

  // One mesh, colored by its parts: whoever sits here is always seen through glass.
  yield;
  g.updateMatrixWorld(true);
  const from = g.matrixWorld.clone().invert();
  const parts: THREE.BufferGeometry[] = [];
  g.traverse((m) => {
    if (!(m instanceof THREE.Mesh)) return;
    const { color } = m.material as THREE.MeshStandardMaterial;
    const p = (m.geometry.index ? m.geometry : m.geometry.clone()) as THREE.BufferGeometry;
    const one = new THREE.BufferGeometry();
    one.setAttribute("position", p.getAttribute("position"));
    one.setAttribute("normal", p.getAttribute("normal"));
    one.setIndex(p.index);
    one.applyMatrix4(from.clone().multiply(m.matrixWorld));
    const tint = new Float32Array(p.getAttribute("position").count * 3);
    for (let i = 0; i < tint.length; i += 3) [tint[i], tint[i + 1], tint[i + 2]] = [color.r, color.g, color.b];
    one.setAttribute("color", new THREE.BufferAttribute(tint, 3));
    parts.push(one);
  });
  const person = new THREE.Mesh(mergeGeometries(parts), WHOLE);
  person.name = "person";
  person.applyMatrix4(g.matrix);
  parent.remove(g);
  parent.add(person);
  return person;
}

/* ---------- For src/studio.ts ---------- */
export function exhibit() {
  const g = new THREE.Group();
  const seat = new THREE.Mesh(new THREE.BoxGeometry(0.5, 0.45, 0.5), new THREE.MeshStandardMaterial({ color: "#333", roughness: 0.9 }));
  seat.position.set(0, 0.225, 0.02);
  g.add(seat);
  makePerson(g, { cushion: 0.45, hands: [v3(0.36, 0.86, 0.24), v3(-0.36, 0.86, 0.24)] });
  return { object: g, reach: 1.2 };
}
