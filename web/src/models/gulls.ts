/**
 * Ring-billed gulls (Larus delawarensis), the gull of inland landfills, at true size and in adult breeding plumage.
 *
 * The wing is a chain of three bones, shoulder to elbow to wrist to finger, and every flight feather, covert, tertial and
 * tail feather is placed on it each time the pose changes, so the wing fans and closes the way a real one does: primaries
 * slide under one another and tuck beneath the secondaries as the wrist folds. Nothing here moves by itself; joint angles
 * come from outside.
 *
 * Size and plumage: 43 to 54 cm long, 105 to 117 cm across the wings, 300 to 700 g; white head, neck and underparts;
 * silver-grey back and wings; black wingtips with white mirrors; short yellow bill with a black ring; yellow legs; yellow
 * eyes with red rims (en.wikipedia.org/wiki/Ring-billed_gull). Ten primaries and twelve tail feathers are the usual gull
 * counts. Bone and feather lengths are proportioned here to give that span and a folded wing of 35 cm.
 *
 * Metres. y is up, +z forward, +x to the bird's left. The origin is the middle of the body; a standing bird's feet are
 * `STANDING_HEIGHT` below it.
 */
import * as THREE from "three";
import { Noise3, clamp01, rng, smoothstep, v3 } from "./kit";
import { atOnce } from "./slowly";

const TAU = Math.PI * 2;
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;

/** Both wings alike, or left and right. */
export type Pair = number | [left: number, right: number];
/** Angles in radians. */
export interface GullPose {
  /** Lift of the whole wing about the shoulder. */
  elevation: Pair;
  /** Swing of the upper arm forward of its place in a glide. */
  sweep: Pair;
  /** Angle between the bones at the elbow and at the wrist: about 2.1 and 2.6 in a glide, near 0.2 when folded. */
  elbow: Pair;
  wrist: Pair;
  /** How far the hand hangs below the line of the arm. */
  droop: Pair;
  /** Nose-up turn of the wing, growing from nothing at the shoulder to all of it at the tip. */
  twist: Pair;
  /** Upward bend of the flight feathers under load, tip slope. */
  flex: Pair;
  /** Roll to the left wing down, and nose up. */
  bank: number;
  pitch: number;
  /** Tail fan, 0 closed to 1 wide, and its tilt, trailing edge down. */
  tail: number;
  tailTilt: number;
  /** 0 with the feet trailed under the tail, 1 with the legs down. */
  legs: number;
  /** 0 with the neck stretched for flight, 1 standing. */
  stand: number;
  /** Distance walked, metres: the feet step so that a planted foot stays where it is. */
  walked: number;
  /** Stride as a share of a full walking stride, 0 to stand still. */
  stride: number;
  /** Turn of the head to the left, and down. */
  look: [yaw: number, down: number];
}

export const GLIDE: GullPose = {
  elevation: 0.12, sweep: 0, elbow: 2.12, wrist: 2.62, droop: 0.2, twist: -0.05, flex: 0.1, bank: 0, pitch: 0, tail: 0.25, tailTilt: 0, legs: 0, stand: 0, walked: 0, stride: 0, look: [0, 0],
};
/** The body's height above the ground in a standing bird. */
export const STANDING_HEIGHT = 0.122;
/** Ground covered by one full cycle of both feet at full stride, metres. */
export const STRIDE = 0.2;

/**
 * Joint angles for a wing folded by `f`, 0 as in a glide to 1 shut against the body. Elbow and wrist close together, as
 * they must in a bird: radius and ulna slide past one another and draw the hand in as the elbow bends.
 */
export function folded(f: number): Pick<GullPose, "elevation" | "sweep" | "elbow" | "wrist" | "droop" | "flex"> {
  const k = clamp01(f);
  return {
    elevation: lerp(0.12, -0.9, smoothstep(0.25, 1, k)),
    sweep: -lerp(0, 0.8, k),
    elbow: lerp(2.12, 0.2, k),
    wrist: lerp(2.62, 0.13, k),
    droop: lerp(0.2, 0, k),
    flex: lerp(0.1, -0.02, k),
  };
}
export const STAND: GullPose = { ...GLIDE, ...folded(1), twist: 0, tail: 0, legs: 1, stand: 1 };

/* ---------- Bones ---------- */

const HUMERUS = 0.1;
const ULNA = 0.118;
const HAND = 0.074;
/** Shoulder: up, forward, out. */
const SHOULDER = { u: 0.02, f: 0.036, o: 0.034 };
/** Exposed length of each primary, innermost first; the ninth and tenth make the tip. */
const PRIMARY = [0.142, 0.15, 0.161, 0.176, 0.194, 0.215, 0.239, 0.261, 0.279, 0.284];

/* ---------- Feather sheet ---------- */

type Rgb = [number, number, number];
const hex = (h: string): Rgb => [parseInt(h.slice(1, 3), 16), parseInt(h.slice(3, 5), 16), parseInt(h.slice(5, 7), 16)];
const mix = (a: Rgb, b: Rgb, t: number): Rgb => [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)];
const GREY = hex("#a9b1b8");
const WHITE = hex("#efece6");
const BLACK = hex("#17171a");

/** Columns of the sheet: the ten primaries, then the other kinds of feather. */
const CELL = { secondary: 10, tertial: 11, tail: 12, covert: 13, primaryCovert: 14, white: 15 } as const;
const COLUMNS = 16;

/** Colour of a primary. `t` runs from its base to its tip, `lead` from −1 at the trailing edge to 1 at the leading. */
function primary(i: number, t: number, lead: number, under: boolean): Rgb {
  const grey = under ? mix(GREY, WHITE, 0.5) : GREY;
  const black = under ? mix(BLACK, GREY, 0.14) : BLACK;
  // Where black starts on the leading and trailing webs: the outermost feather is black nearly to its base in front.
  const front = [9, 9, 9, 0.93, 0.82, 0.71, 0.58, 0.42, 0.2, -1][i]!;
  const back = [9, 9, 9, 9, 0.86, 0.79, 0.72, 0.65, 0.58, 0.53][i]!;
  const edge = 0.012 + 0.03 * Math.abs(lead);
  const dark = lead > 0.02 ? smoothstep(front - edge, front + edge, t) : smoothstep(back - edge, back + edge, t + 0.05 * lead);
  let c = mix(grey, black, dark);
  // Mirrors: a big white window near the tip of the tenth, a smaller one, mostly on the inner web, on the ninth.
  if (i === 9) c = mix(c, WHITE, smoothstep(0.062, 0.052, Math.abs(t - 0.815 - 0.012 * lead)));
  if (i === 8) c = mix(c, WHITE, smoothstep(0.036, 0.026, Math.abs(t - 0.84)) * smoothstep(0.02, -0.08, lead));
  // White at the very tips, broader inward, worn small on the outer ones.
  const tip = [0.9, 0.905, 0.91, 0.945, 0.95, 0.958, 0.965, 0.972, 0.984, 0.988][i]!;
  return mix(c, WHITE, smoothstep(tip - 0.008, tip + 0.008, t + 0.02 * (1 - Math.abs(lead))));
}

let sheet: THREE.DataTexture | undefined;
const feathers = () => sheet ?? atOnce(feathering());
/** Every kind of feather, upper side in the top half and under side in the bottom, painted in short steps. */
export function* feathering(): Generator<void, THREE.DataTexture> {
  if (sheet) return sheet;
  const [W, H] = [1024, 1024];
  const w = W / COLUMNS;
  const data = new Uint8Array(W * H * 4);
  const n = new Noise3(77);
  for (let col = 0; col < COLUMNS; col++)
    for (let half = 0; half < 2; half++)
      for (let y = 0; y < H / 2; y++) {
        if (y % 64 === 0) yield;
        const t = y / (H / 2 - 1);
        const under = half === 0;
        for (let x = 0; x < w; x++) {
          const lead = Math.max(-1, Math.min(1, ((x + 0.5) / w - 0.5) / 0.44));
          let c: Rgb;
          if (col < 10) c = primary(col, t, lead, under);
          else if (col === CELL.secondary) c = mix(under ? mix(GREY, WHITE, 0.55) : GREY, WHITE, smoothstep(0.74, 0.79, t + 0.03 * Math.abs(lead)));
          else if (col === CELL.tertial) c = mix(GREY, WHITE, smoothstep(0.83, 0.87, t + 0.04 * Math.abs(lead)));
          else if (col === CELL.covert) c = mix(under ? WHITE : GREY, WHITE, under ? 0 : 0.16 * smoothstep(0.8, 1, t + 0.25 * Math.abs(lead)));
          else if (col === CELL.primaryCovert) c = under ? WHITE : mix(GREY, BLACK, 0.1);
          else c = WHITE;
          const a = Math.abs(lead);
          // Barbs run out and forward from the shaft; here and there they part.
          const barb = Math.sin((t * 210 - a * 17) * TAU * 0.5) * 0.028 + n.noise(col * 9 + a * 3, (t * 26 - a * 2.4) * 2, half) * 0.05;
          const split = smoothstep(0.62, 0.78, n.noise(col * 5 + 40 + Math.sign(lead) * 3, t * 13 - a * 1.6, 1)) * a * 0.2;
          const shaft = smoothstep(0.075, 0.03, a) * smoothstep(1, 0.9, t);
          // Each vane rolls over at its edge, which draws the line between one feather and the next.
          const shade = 1 + barb - split - 0.13 * smoothstep(0.78, 1, a);
          const rod: Rgb = col < 10 && t > 0.3 ? mix(c, [58, 50, 44], 0.75) : mix(c, [214, 205, 190], 0.6);
          c = mix(c, rod, shaft * 0.8);
          const i = ((half * H) / 2 + y) * W + col * w + x;
          data.set([Math.min(255, c[0] * shade), Math.min(255, c[1] * shade), Math.min(255, c[2] * shade), 255], i * 4);
        }
      }
  sheet = new THREE.DataTexture(data, W, H, THREE.RGBAFormat);
  sheet.colorSpace = THREE.SRGBColorSpace;
  sheet.magFilter = THREE.LinearFilter;
  sheet.minFilter = THREE.LinearMipmapLinearFilter;
  sheet.generateMipmaps = true;
  sheet.anisotropy = 8;
  sheet.needsUpdate = true;
  return sheet;
}

let down: THREE.DataTexture | undefined;
/** Body plumage: a normal map of small overlapping round-ended feathers. */
function contour(): THREE.DataTexture {
  if (down) return down;
  const S = 256;
  const N = 8;
  const h = new Float32Array(S * S);
  const r = rng(12);
  const tilt = Float32Array.from({ length: N * N }, r);
  for (let y = 0; y < S; y++)
    for (let x = 0; x < S; x++) {
      const [u, v] = [(x / S) * N, (y / S) * N];
      let best = 0;
      // Rows shingle: the feather whose tip lies furthest back covers the rest.
      for (let j = 0; j <= 3; j++) {
        const row = Math.floor(v) + j;
        const shift = row % 2 ? 0.5 : 0;
        const cx = Math.floor(u - shift) + 0.5 + shift;
        // The tip is round: its edge falls back toward either side.
        const dx = u - cx;
        const dy = row - v - 1.7 * dx * dx;
        if (dy < 0) continue;
        const k = ((((row % N) + N) % N) * N + ((((Math.floor(cx) % N) + N) % N))) % (N * N);
        best = Math.max(best, 1 - dy * 0.3 + 0.1 * tilt[k]! + 0.025 * Math.sin(dx * 40 + dy * 26));
      }
      h[y * S + x] = best;
    }
  const data = new Uint8Array(S * S * 4);
  for (let y = 0; y < S; y++)
    for (let x = 0; x < S; x++) {
      const dx = (h[y * S + ((x + 1) % S)]! - h[y * S + ((x + S - 1) % S)]!) * 2;
      const dy = (h[((y + 1) % S) * S + x]! - h[((y + S - 1) % S) * S + x]!) * 2;
      const l = Math.hypot(dx, dy, 1);
      data.set([(-dx / l) * 127 + 128, (-dy / l) * 127 + 128, (1 / l) * 127 + 128, 255], (y * S + x) * 4);
    }
  down = new THREE.DataTexture(data, S, S, THREE.RGBAFormat);
  down.wrapS = down.wrapT = THREE.RepeatWrapping;
  down.magFilter = THREE.LinearFilter;
  down.minFilter = THREE.LinearMipmapLinearFilter;
  down.generateMipmaps = true;
  down.anisotropy = 4;
  down.needsUpdate = true;
  return down;
}

/* ---------- Feathers as instances ---------- */

/** One feather lying along +x from its base, one unit long, its vane edges at z = ±1; the shader gives it size and bend. */
function blank(along: number, across: number): THREE.BufferGeometry {
  const pos: number[] = [];
  const edge: number[] = [];
  const index: number[] = [];
  for (let i = 0; i <= along; i++) {
    // Rows crowd toward the tip, where the outline turns.
    const t = 1 - (1 - i / along) ** 1.7;
    const foot = lerp(0.42, 1, smoothstep(0, 0.22, t));
    const round = foot * Math.sqrt(Math.max(0, 1 - clamp01((t - 0.84) / 0.16) ** 2.4));
    const point = foot * Math.max(0, 1 - clamp01((t - 0.5) / 0.5) ** 2.1) ** 0.66;
    for (let k = 0; k <= across; k++) {
      pos.push(t, (k / across) * 2 - 1, 0);
      edge.push(Math.max(0.03, round), Math.max(0.03, point));
    }
  }
  for (let i = 0; i < along; i++)
    for (let k = 0; k < across; k++) {
      const a = i * (across + 1) + k;
      const b = a + across + 1;
      index.push(a, a + 1, b + 1, a, b + 1, b);
    }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute("normal", new THREE.Float32BufferAttribute(pos.map((_, i) => (i % 3 === 1 ? 1 : 0)), 3));
  g.setAttribute("edge", new THREE.Float32BufferAttribute(edge, 2));
  g.setIndex(index);
  return g;
}

const SHAPE = `attribute vec2 edge;
// Length, half width, column of the sheet, and which way the leading vane lies.
attribute vec4 aSize;
// Curve down along the shaft, bend up under load, how pointed, and how narrow the leading vane is.
attribute vec4 aForm;
varying vec3 vFeather;`;
const PLACE = `
float along = position.x;
float lead = position.y * aSize.w;
float vane = lead > 0.0 ? 1.0 - aForm.w : 1.0 + 0.35 * aForm.w;
float half_ = mix(edge.x, edge.y, aForm.z) * aSize.y * vane;
float rise = aForm.y - aForm.x;
transformed = vec3(along * aSize.x, rise * 0.5 * along * along * aSize.x - 0.13 * position.y * position.y * half_, position.y * half_);
vFeather = vec3(along, lead, aSize.z);`;

function featherMaterial() {
  const uSheet = { value: feathers() };
  const m = new THREE.MeshStandardMaterial({ roughness: 0.72, side: THREE.DoubleSide, envMapIntensity: 0.95 });
  m.name = "feathers";
  m.onBeforeCompile = (s) => {
    s.uniforms.uSheet = uSheet;
    s.vertexShader = s.vertexShader
      .replace("#include <common>", "#include <common>\n" + SHAPE)
      .replace("#include <beginnormal_vertex>", "vec3 objectNormal = normalize(vec3((aForm.x - aForm.y) * position.x, 1.0, 0.26 * position.y));")
      .replace("#include <begin_vertex>", "vec3 transformed;" + PLACE);
    s.fragmentShader = s.fragmentShader
      .replace("#include <common>", "#include <common>\nvarying vec3 vFeather;\nuniform sampler2D uSheet;")
      // Which side shows is read from the normal, since a mirrored wing turns the triangles over.
      .replace(
        "#include <map_fragment>",
        `float upper = dot(vNormal, vViewPosition) > 0.0 ? 1.0 : 0.0;
diffuseColor.rgb *= texture2D(uSheet, vec2((vFeather.z + 0.5 + 0.44 * vFeather.y) / ${COLUMNS}.0, (vFeather.x * 0.985 + 0.006 + upper) * 0.5)).rgb;`,
      )
      .replace("#include <normal_fragment_begin>", THREE.ShaderChunk.normal_fragment_begin.replace("gl_FrontFacing ? 1.0 : - 1.0", "upper > 0.5 ? 1.0 : - 1.0"))
      // Held against the sun, a feather glows.
      .replace(
        "#include <lights_fragment_begin>",
        THREE.ShaderChunk.lights_fragment_begin.replaceAll(
          "geometryClearcoatNormal, material, reflectedLight );",
          "geometryClearcoatNormal, material, reflectedLight );\nreflectedLight.directDiffuse += directLight.color * diffuseColor.rgb * diffuseColor.rgb * RECIPROCAL_PI * 0.8 * max(0.0, -dot(geometryNormal, directLight.direction));",
        ),
      )
      .replace("#include <lights_fragment_maps>", THREE.ShaderChunk.lights_fragment_maps.replace("iblIrradiance += getIBLIrradiance( geometryNormal );", "iblIrradiance += 0.82 * getIBLIrradiance( geometryNormal ) + 0.34 * getIBLIrradiance( - geometryNormal );"));
  };
  m.customProgramCacheKey = () => "gull-feather-2";
  const depth = new THREE.MeshDepthMaterial({ depthPacking: THREE.RGBADepthPacking, side: THREE.DoubleSide });
  depth.onBeforeCompile = (s) => {
    s.vertexShader = s.vertexShader.replace("#include <common>", "#include <common>\n" + SHAPE).replace("#include <begin_vertex>", "vec3 transformed;" + PLACE);
  };
  depth.customProgramCacheKey = () => "gull-feather-depth-1";
  return { m, depth };
}

/** A set of feathers in one draw call, rewritten each time a pose changes. */
class Plumage {
  readonly mesh: THREE.InstancedMesh;
  private readonly size: THREE.InstancedBufferAttribute;
  private readonly form: THREE.InstancedBufferAttribute;
  private n = 0;
  constructor(room: number, along: number, across: number, look: ReturnType<typeof featherMaterial>) {
    const g = blank(along, across);
    this.size = new THREE.InstancedBufferAttribute(new Float32Array(room * 4), 4).setUsage(THREE.DynamicDrawUsage);
    this.form = new THREE.InstancedBufferAttribute(new Float32Array(room * 4), 4).setUsage(THREE.DynamicDrawUsage);
    g.setAttribute("aSize", this.size);
    g.setAttribute("aForm", this.form);
    this.mesh = new THREE.InstancedMesh(g, look.m, room);
    this.mesh.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
    this.mesh.customDepthMaterial = look.depth;
    this.mesh.castShadow = this.mesh.receiveShadow = true;
    this.mesh.name = "feathers";
  }
  begin() {
    this.n = 0;
  }
  /** `a` is the way the feather points and `up` the way its upper side faces; `up` need not be square to `a`. `roll` lifts the leading vane. */
  put(p: THREE.Vector3, a: THREE.Vector3, up: THREE.Vector3, side: number, long: number, half: number, cell: number, curve: number, flex: number, point: number, slim: number, roll: number, at?: THREE.Matrix4) {
    const i = this.n++;
    if (i >= this.size.count) throw new Error("more feathers than there is room for");
    let ax = a.x;
    let ay = a.y;
    let az = a.z;
    let l = 1 / Math.sqrt(ax * ax + ay * ay + az * az);
    ax *= l;
    ay *= l;
    az *= l;
    const d = up.x * ax + up.y * ay + up.z * az;
    let nx = up.x - d * ax;
    let ny = up.y - d * ay;
    let nz = up.z - d * az;
    l = 1 / Math.sqrt(nx * nx + ny * ny + nz * nz);
    nx *= l;
    ny *= l;
    nz *= l;
    let zx = ay * nz - az * ny;
    let zy = az * nx - ax * nz;
    let zz = ax * ny - ay * nx;
    // Roll about the shaft: the leading vane is at +z times `side`.
    const s = Math.sin(roll * side);
    const c = Math.cos(roll);
    const ux = nx;
    const uy = ny;
    const uz = nz;
    nx = ux * c - zx * s;
    ny = uy * c - zy * s;
    nz = uz * c - zz * s;
    zx = zx * c + ux * s;
    zy = zy * c + uy * s;
    zz = zz * c + uz * s;
    const e = this.mesh.instanceMatrix.array;
    const o = i * 16;
    if (at) {
      const m = at.elements;
      for (let k = 0; k < 3; k++) {
        const a0 = m[k]!;
        const a1 = m[k + 4]!;
        const a2 = m[k + 8]!;
        e[o + k] = a0 * ax + a1 * ay + a2 * az;
        e[o + k + 4] = a0 * nx + a1 * ny + a2 * nz;
        e[o + k + 8] = a0 * zx + a1 * zy + a2 * zz;
        e[o + k + 12] = a0 * p.x + a1 * p.y + a2 * p.z + m[k + 12]!;
      }
    } else {
      e[o] = ax;
      e[o + 1] = ay;
      e[o + 2] = az;
      e[o + 4] = nx;
      e[o + 5] = ny;
      e[o + 6] = nz;
      e[o + 8] = zx;
      e[o + 9] = zy;
      e[o + 10] = zz;
      e[o + 12] = p.x;
      e[o + 13] = p.y;
      e[o + 14] = p.z;
    }
    e[o + 15] = 1;
    const q = i * 4;
    const size = this.size.array;
    size[q] = long;
    size[q + 1] = half;
    size[q + 2] = cell;
    size[q + 3] = side;
    const form = this.form.array;
    form[q] = curve;
    form[q + 1] = flex;
    form[q + 2] = point;
    form[q + 3] = slim;
  }
  end() {
    this.mesh.count = this.n;
    this.mesh.instanceMatrix.needsUpdate = true;
    this.size.needsUpdate = true;
    this.form.needsUpdate = true;
  }
}

/* ---------- Skin: arms, body, bill ---------- */

/** A mesh of ring by ring points that is rewritten in place. */
class Sleeve {
  readonly mesh: THREE.Mesh;
  readonly pos: THREE.BufferAttribute;
  constructor(readonly sleeves: number, readonly rings: number, readonly round: number, material: THREE.Material, colour: (ring: number, k: number) => Rgb) {
    const count = sleeves * rings * round;
    const g = new THREE.BufferGeometry();
    this.pos = new THREE.BufferAttribute(new Float32Array(count * 3), 3).setUsage(THREE.DynamicDrawUsage);
    g.setAttribute("position", this.pos);
    g.setAttribute("normal", new THREE.BufferAttribute(new Float32Array(count * 3), 3).setUsage(THREE.DynamicDrawUsage));
    const col: number[] = [];
    const uv: number[] = [];
    const index: number[] = [];
    const c = new THREE.Color();
    for (let s = 0; s < sleeves; s++)
      for (let i = 0; i < rings; i++)
        for (let k = 0; k < round; k++) {
          const q = colour(i, k);
          c.setRGB(q[0] / 255, q[1] / 255, q[2] / 255, THREE.SRGBColorSpace);
          col.push(c.r, c.g, c.b);
          uv.push((k / (round - 1)) * 2, (i / (rings - 1)) * 3);
          if (i === rings - 1 || k === round - 1) continue;
          const a = (s * rings + i) * round + k;
          index.push(a, a + 1, a + round + 1, a, a + round + 1, a + round);
        }
    g.setAttribute("color", new THREE.Float32BufferAttribute(col, 3));
    g.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2));
    g.setIndex(index);
    this.mesh = new THREE.Mesh(g, material);
    this.mesh.castShadow = this.mesh.receiveShadow = true;
  }
  set(sleeve: number, ring: number, k: number, x: number, y: number, z: number) {
    const i = ((sleeve * this.rings + ring) * this.round + k) * 3;
    const a = this.pos.array;
    a[i] = x;
    a[i + 1] = y;
    a[i + 2] = z;
  }
  end() {
    this.pos.needsUpdate = true;
    // Normals from the neighbours along and round the sleeve; the first and last points of a ring are the same point.
    const p = this.pos.array;
    const normal = this.mesh.geometry.getAttribute("normal") as THREE.BufferAttribute;
    const n = normal.array;
    const { rings, round } = this;
    for (let s = 0; s < this.sleeves; s++)
      for (let i = 0; i < rings; i++) {
        const row = (s * rings + i) * round;
        const back = (i > 0 ? row - round : row) * 3;
        const next = (i < rings - 1 ? row + round : row) * 3;
        for (let k = 0; k < round; k++) {
          const l = (row + (k > 0 ? k - 1 : round - 2)) * 3;
          const r = (row + (k < round - 1 ? k + 1 : 1)) * 3;
          const ax = p[r]! - p[l]!;
          const ay = p[r + 1]! - p[l + 1]!;
          const az = p[r + 2]! - p[l + 2]!;
          const bx = p[next + k * 3]! - p[back + k * 3]!;
          const by = p[next + k * 3 + 1]! - p[back + k * 3 + 1]!;
          const bz = p[next + k * 3 + 2]! - p[back + k * 3 + 2]!;
          const x = ay * bz - az * by;
          const y = az * bx - ax * bz;
          const z = ax * by - ay * bx;
          const d = 1 / (Math.sqrt(x * x + y * y + z * z) || 1);
          const o = (row + k) * 3;
          n[o] = x * d;
          n[o + 1] = y * d;
          n[o + 2] = z * d;
        }
      }
    normal.needsUpdate = true;
  }
}

interface Detail {
  /** Draw every row of coverts, or only flight feathers under a plain arm. */
  coverts: boolean;
  primaries: number;
  secondaries: number;
  tertials: number;
  tail: number;
  armRings: number;
  armRound: number;
}
// The joints move, but the spacing of the quills and the airfoil section are shared
// by every wing at the same level of detail. Sample them once at full precision.
function profile(d: Detail) {
  const rings = Array.from({ length: d.armRings }, (_, i) => {
    const t = i / (d.armRings - 1);
    return { onHand: clamp01((t - 0.7) / 0.3), onArm: Math.min(1, t / 0.7), thickness: lerp(0.0135, 0.0035, t ** 0.8) };
  });
  const section = Array.from({ length: d.armRound }, (_, k) => {
    // Round from the back over the top to the front, and back underneath.
    const a = (k / (d.armRound - 1)) * TAU;
    const q = (1 + Math.cos(a)) / 2;
    return { q, height: Math.sin(a) * Math.sqrt(1 - q * 0.92) * (a < Math.PI ? 1 : 0.55) };
  });
  return { ...d, rings, section };
}
const spread = PRIMARY.map((_, i) => (i / 9) ** 0.74);
const HERO = profile({ coverts: true, primaries: 10, secondaries: 18, tertials: 7, tail: 12, armRings: 18, armRound: 14 });
const FLOCK = profile({ coverts: false, primaries: 8, secondaries: 7, tertials: 1, tail: 5, armRings: 7, armRound: 7 });

const one = (p: Pair, i: number) => (typeof p === "number" ? p : p[i]!);
const [S, E, W, D, O, F, N, HO, HN, A, B, P, Q, L] = Array.from({ length: 14 }, () => v3()) as [THREE.Vector3, THREE.Vector3, THREE.Vector3, THREE.Vector3, THREE.Vector3, THREE.Vector3, THREE.Vector3, THREE.Vector3, THREE.Vector3, THREE.Vector3, THREE.Vector3, THREE.Vector3, THREE.Vector3, THREE.Vector3];

/** 1 when the elbow is shut, 0 when open. */
const closed = (elbow: number) => smoothstep(1.3, 0.3, elbow);

/** Lays out one wing: quills into `out`, coverts into `small`. `which` is 0 for the left and 1 for the right. `at` places the bird in a flock. */
function wing(out: Plumage, small: Plumage, arm: Sleeve, sleeve: number, which: 0 | 1, pose: GullPose, d: ReturnType<typeof profile>, at?: THREE.Matrix4) {
  const side = which ? -1 : 1;
  const [lift, elbow, wrist, droop, twist, flex] = [one(pose.elevation, which), one(pose.elbow, which), one(pose.wrist, which), one(pose.droop, which), one(pose.twist, which), one(pose.flex, which)];
  // A shut wing also turns in at the back to lie along the body.
  const shut = closed(elbow);
  const tuck = 0.16 * shut;
  // Wing plane: O out along the span, F forward along the chord, N its upper side.
  F.set(side * Math.sin(tuck), -0.12 * shut, Math.cos(tuck)).normalize();
  O.set(side * Math.cos(lift) * Math.cos(tuck), Math.sin(lift), -Math.cos(lift) * Math.sin(tuck));
  O.addScaledVector(F, -O.dot(F)).normalize();
  N.crossVectors(F, O).multiplyScalar(side).normalize();
  S.set(side * (SHOULDER.o + 0.001 * shut), SHOULDER.u + 0.008 * shut, SHOULDER.f);
  // Bones in the wing plane, angles from straight out, positive forward.
  const h = -0.62 + one(pose.sweep, which);
  const u = h + Math.PI - elbow;
  const hand = u - (Math.PI - wrist);
  E.copy(S).addScaledVector(O, HUMERUS * Math.cos(h)).addScaledVector(F, HUMERUS * Math.sin(h));
  W.copy(E).addScaledVector(O, ULNA * Math.cos(u)).addScaledVector(F, ULNA * Math.sin(u));
  // The hand hangs from the wrist and is feathered by the twist.
  HO.copy(O).multiplyScalar(Math.cos(droop)).addScaledVector(N, -Math.sin(droop));
  HN.copy(N).multiplyScalar(Math.cos(droop)).addScaledVector(O, Math.sin(droop));
  D.copy(W).addScaledVector(HO, HAND * Math.cos(hand)).addScaledVector(F, HAND * Math.sin(hand));

  /** Base on the bones, direction in the plane and upper side for a feather `g` of the way from the elbow (0) past the wrist (1) to the finger (2). */
  const rear = -Math.PI / 2;
  const frame = (g: number, angle: number) => {
    const span = g < 1 ? 0 : 1;
    const o = span ? HO : O;
    const turn = twist * (0.35 + 0.65 * Math.min(1, g / 2));
    const sin = Math.sin(angle);
    A.copy(o).multiplyScalar(Math.cos(angle)).addScaledVector(F, sin);
    Q.copy(span ? HN : N);
    // Twist: the trailing side drops when the nose goes up.
    A.addScaledVector(Q, sin * turn);
    Q.addScaledVector(F, -turn);
  };
  // Secondaries point back whatever the arm does; from the first primary to the last the hand carries them round.
  const inner = rear + lerp(-0.1, 0.05, shut);
  const outer = rear + lerp(0.14, 0.03, shut);
  const last = Math.max(hand - 0.03, rear - 0.05);
  const fan = (i: number) => lerp(outer, last, spread[i]!);

  for (let j = 0; j < d.primaries; j++) {
    const i = d.primaries === 10 ? j : Math.round((j * 9) / (d.primaries - 1));
    const g = 1 + clamp01((i + 0.6) / 9.6);
    frame(g, fan(i));
    P.lerpVectors(W, D, g - 1).addScaledVector(Q, (9 - i) * 0.00075 - 0.003);
    out.put(P, A, Q, side, PRIMARY[i]!, lerp(0.0245, 0.0208, i / 9) * (d.primaries < 10 ? 1.15 : 1), i, 0.1, flex, lerp(0.3, 0.8, i / 9), lerp(0.12, 0.42, i / 9), 0.09, at);
  }
  for (let j = 0; j < d.secondaries; j++) {
    const t = (j + 0.5) / d.secondaries;
    frame(1 - t, lerp(outer, inner, t));
    P.lerpVectors(W, E, t).addScaledVector(Q, 0.004 + 0.004 * t);
    out.put(P, A, Q, side, lerp(0.138, 0.126, t), 0.018 * (d.secondaries < 18 ? 2 : 1), CELL.secondary, 0.16, flex * 0.5, 0.08, 0.1, 0.1, at);
  }
  for (let j = 0; j < d.tertials; j++) {
    const t = d.tertials > 1 ? j / (d.tertials - 1) : 0.5;
    frame(0, inner - 0.02 - 0.06 * t * (1 - shut));
    P.lerpVectors(E, S, t * lerp(0.92, 0.6, shut)).addScaledVector(Q, 0.009 + 0.0015 * j).addScaledVector(F, -0.004);
    out.put(P, A, Q, side, lerp(lerp(0.124, 0.166, t), lerp(0.142, 0.125, t), shut), d.tertials > 1 ? 0.023 : 0.045, CELL.tertial, 0.22, 0, 0.1, 0, 0.08, at);
  }

  // The arm's leading edge is skin stretched from shoulder to wrist, well ahead of the elbow.
  const edge = (t: number, to: THREE.Vector3) => {
    to.lerpVectors(S, W, t).addScaledVector(F, 0.021 * (1 - t) * (1 - 0.5 * shut) - 0.02 * Math.sin(Math.PI * t) * (1 - shut) + 0.004);
  };
  if (d.coverts) {
    const row = (count: number, long: number, half: number, ahead: number, height: number, cell: number, under: boolean) => {
      for (let j = 0; j < count; j++) {
        // From the wrist to the elbow and on along the upper arm to the body.
        const t = (j + 0.5) / count;
        const along = t * 1.55;
        const arm_ = Math.min(1, along);
        frame(Math.max(0, 1 - along), lerp(outer, inner, arm_) + 0.12 * (1 - shut) * (1 - arm_));
        if (along < 1) P.lerpVectors(W, E, along);
        else P.lerpVectors(E, S, along - 1);
        edge(1 - t * 0.98, B);
        P.lerp(B, ahead).addScaledVector(Q, under ? -height : height + 0.0015 * t);
        if (under) Q.negate();
        small.put(P, A, Q, under ? -side : side, long, half, cell, under ? 0.1 : 0.2, 0, 0.45, 0, 0.07, at);
      }
    };
    row(22, 0.058, 0.0115, 0.04, 0.0095, CELL.covert, false);
    row(24, 0.044, 0.0105, 0.26, 0.0118, CELL.covert, false);
    row(24, 0.034, 0.0095, 0.46, 0.0128, CELL.covert, false);
    row(24, 0.028, 0.0085, 0.64, 0.0122, CELL.covert, false);
    row(24, 0.024, 0.0075, 0.8, 0.0098, CELL.covert, false);
    row(20, 0.062, 0.0125, 0.04, 0.004, CELL.white, true);
    row(20, 0.045, 0.011, 0.34, 0.0075, CELL.white, true);
    row(22, 0.034, 0.0105, 0.62, 0.0092, CELL.white, true);
    row(22, 0.026, 0.0095, 0.88, 0.0078, CELL.white, true);
    // Over and under the hand.
    for (let i = 0; i < 10; i++) {
      const g = 1 + clamp01((i + 0.4) / 9.8);
      frame(g, fan(i) + 0.06);
      const long = lerp(0.056, 0.082, i / 9);
      P.lerpVectors(W, D, g - 1).addScaledVector(Q, (9 - i) * 0.0008 + 0.0024);
      small.put(P, A, Q, side, long, 0.0108, CELL.primaryCovert, 0.1, 0, 0.3, 0.2, 0.09, at);
      P.addScaledVector(F, 0.009 * (1 - shut)).addScaledVector(Q, 0.002);
      small.put(P, A, Q, side, long * 0.55, 0.0095, CELL.covert, 0.14, 0, 0.1, 0, 0.09, at);
      P.lerpVectors(W, D, g - 1).addScaledVector(Q, -0.0065);
      Q.negate();
      small.put(P, A, Q, -side, long * 0.9, 0.0125, CELL.white, 0.06, 0, 0.2, 0, 0.07, at);
    }
    // The bastard wing, three stiff feathers on the thumb.
    for (let i = 0; i < 3; i++) {
      frame(1.1, hand - 0.12 - 0.05 * i);
      P.copy(W).addScaledVector(F, 0.006 - 0.003 * i).addScaledVector(Q, 0.0075 + 0.001 * i);
      small.put(P, A, Q, side, 0.052 - 0.008 * i, 0.0065, CELL.covert, 0.05, 0, 0.6, 0.3, 0.05, at);
    }
  }

  // Muscle and skin over the bones, an aerofoil from leading edge to just behind them.
  for (let i = 0; i < d.armRings; i++) {
    const { onHand, onArm, thickness } = d.rings[i]!;
    if (onHand > 0) {
      L.lerpVectors(W, D, onHand).addScaledVector(F, 0.004 * (1 - onHand));
      B.lerpVectors(W, D, onHand);
    } else {
      edge(onArm, L);
      if (onArm < 0.45) B.lerpVectors(S, E, onArm / 0.45);
      else B.lerpVectors(E, W, (onArm - 0.45) / 0.55);
    }
    frame(onHand > 0 ? 1 + onHand : onArm, rear);
    // Without coverts the arm itself has to reach back over the quills.
    const back = d.coverts ? 0.012 : 0.05;
    B.addScaledVector(F, -back * (1 - 0.6 * onHand) * (1 - 0.7 * shut));
    const thick = thickness * (1 - 0.35 * shut);
    for (let k = 0; k < d.armRound; k++) {
      const { q, height } = d.section[k]!;
      const y = height * thick * 1.3 + (d.coverts ? 0.002 : 0.004);
      P.lerpVectors(L, B, q).addScaledVector(Q, y);
      if (at) P.applyMatrix4(at);
      // Rings run the other way on the right, to keep faces outward.
      arm.set(sleeve, i, which ? d.armRound - 1 - k : k, P.x, P.y, P.z);
    }
  }
}

/**
 * Sections of the body from the base of the bill to the root of the tail: middle (forward, up) in flight and standing,
 * then half width, height above the middle and depth below it. The body leans back as a whole in a standing bird, so the
 * standing middles are set in a frame already tilted by `LEAN`.
 */
const LEAN = 0.2;
const BODY: [ff: number, fu: number, sf: number, su: number, w: number, up: number, dn: number][] = [
  [0.1745, 0.0118, 0.1285, 0.081, 0.0058, 0.0064, 0.0062],
  [0.169, 0.0122, 0.123, 0.0815, 0.0098, 0.0108, 0.01],
  [0.159, 0.0135, 0.1135, 0.083, 0.0143, 0.0153, 0.014],
  [0.146, 0.015, 0.101, 0.084, 0.0178, 0.019, 0.0158],
  [0.131, 0.015, 0.0885, 0.081, 0.0203, 0.0218, 0.0162],
  [0.115, 0.0125, 0.079, 0.0725, 0.0215, 0.0225, 0.0182],
  [0.097, 0.009, 0.0715, 0.0595, 0.0235, 0.0245, 0.0238],
  [0.077, 0.005, 0.0625, 0.0455, 0.0298, 0.0295, 0.0325],
  [0.052, 0.0005, 0.048, 0.0205, 0.041, 0.038, 0.0425],
  [0.02, -0.0025, 0.0205, 0.002, 0.05, 0.0445, 0.0505],
  [-0.018, -0.003, -0.018, -0.003, 0.0515, 0.045, 0.0515],
  [-0.056, -0.0005, -0.056, -0.0005, 0.0455, 0.0395, 0.0435],
  [-0.092, 0.004, -0.092, 0.004, 0.0345, 0.0285, 0.0305],
  [-0.124, 0.0075, -0.124, 0.0075, 0.0225, 0.018, 0.0195],
  [-0.152, 0.009, -0.152, 0.009, 0.013, 0.0098, 0.012],
  [-0.176, 0.009, -0.176, 0.009, 0.0045, 0.003, 0.0045],
];
const section = new Float64Array(5);
/** Body section at `s` from 0 at the bill to 1 at the tail, `stand` of the way from flight to standing: forward, up, half width, rise, depth. */
function bodyAt(s: number, stand: number) {
  const n = BODY.length - 1;
  const x = clamp01(s) * n;
  const i = Math.min(n - 1, Math.floor(x));
  const t = x - i;
  const [a, b, c, d] = [BODY[Math.max(0, i - 1)]!, BODY[i]!, BODY[i + 1]!, BODY[Math.min(n, i + 2)]!];
  const spline = (k: number) => 0.5 * (2 * b[k]! + (c[k]! - a[k]!) * t + (2 * a[k]! - 5 * b[k]! + 4 * c[k]! - d[k]!) * t * t + (3 * b[k]! - a[k]! - 3 * c[k]! + d[k]!) * t * t * t);
  section[0] = lerp(spline(0), spline(2), stand);
  section[1] = lerp(spline(1), spline(3), stand);
  section[2] = spline(4);
  section[3] = spline(5);
  section[4] = spline(6);
  return section;
}
/** A point of the skin and the way it faces; `a` is 0 on the back, positive to the left. */
function skin(s: number, a: number, stand: number, p: THREE.Vector3, n?: THREE.Vector3) {
  const [f0, u0] = [bodyAt(s - 0.01, stand)[0]!, section[1]!];
  const [f1, u1] = [bodyAt(s + 0.01, stand)[0]!, section[1]!];
  const l = Math.hypot(f0 - f1, u0 - u1) || 1;
  // Toward the bill along the middle line, and square to it toward the back.
  const [tf, tu] = [(f0 - f1) / l, (u0 - u1) / l];
  const [f, u, w, up, dn] = bodyAt(s, stand) as unknown as [number, number, number, number, number];
  const c = Math.cos(a);
  const h = c > 0 ? up : dn;
  p.set(Math.sin(a) * w, u + c * h * tf, f - c * h * tu);
  n?.set(Math.sin(a) / w, (c / h) * tf, (-c / h) * tu).normalize();
}

const RINGS = 56;
const ROUND = 37;
/** Grey back, white elsewhere, with the soft edge of real plumage. */
function bodyColour() {
  const n = new Noise3(8);
  return (rings: number, round: number) =>
    (i: number, k: number): Rgb => {
      const s = i / (rings - 1);
      const a = Math.abs((k / (round - 1)) * TAU - Math.PI);
      const wave = n.noise(s * 26, a * 5, 0) * 0.14;
      const over = smoothstep(0.445, 0.49, s + wave * 0.12) * smoothstep(0.86, 0.82, s + wave * 0.1);
      const wide = lerp(1.35, 1.0, clamp01((s - 0.5) / 0.3));
      return mix(WHITE, GREY, over * smoothstep(wide + 0.1, wide - 0.1, a + wave));
    };
}
const turn_ = new THREE.Quaternion();
const nod = new THREE.Euler();
/** Carries a point at `s` along the body round with the head: all the way at the bill, not at all from the shoulders back. */
function turned(p: THREE.Vector3, s: number, stand: number, [yaw, down_]: [number, number]) {
  const share = smoothstep(0.46, 0.2, s);
  if (!share || (!yaw && !down_)) return p;
  const [f, u] = [bodyAt(0.4, stand)[0]!, section[1]!];
  p.y -= u;
  p.z -= f;
  p.applyQuaternion(turn_.setFromEuler(nod.set(down_ * share, yaw * share, 0, "YXZ")));
  p.y += u;
  p.z += f;
  return p;
}
/** How far the breast plumage swells to take in the bend of a shut wing: rising gently from in front, falling away behind it. */
function pocket(s: number, a: number) {
  const x = s - 0.528;
  const y = Math.abs(a) - 1.86;
  return 0.0135 * Math.exp(-((x / (x < 0 ? 0.075 : 0.03)) ** 2) - (y / 0.62) ** 2);
}
function layBody(body: Sleeve, stand: number, look: [number, number] = [0, 0], shut: [number, number] = [0, 0]) {
  for (let i = 0; i < body.rings; i++)
    for (let k = 0; k < body.round; k++) {
      const s = i / (body.rings - 1);
      const a = (k / (body.round - 1)) * TAU - Math.PI;
      skin(s, a, stand, P, Q);
      const w = a > 0 ? shut[0] : shut[1];
      if (w) P.addScaledVector(Q, w * pocket(s, a));
      turned(P, s, stand, look);
      body.set(0, i, k, P.x, P.y, P.z);
    }
  body.end();
}

type Tone = (from: number) => Rgb;
/** A cap of a ball facing along `axis`, coloured by the angle from its middle. */
function ball(pos: number[], col: number[], index: number[], at: THREE.Vector3, r: number, rows: number, cols: number, axis: THREE.Vector3, tone: Tone, squash: number) {
  const start = pos.length / 3;
  const x = v3().crossVectors(axis, v3(0, 1, 0)).normalize();
  const y = v3().crossVectors(x, axis);
  const c = new THREE.Color();
  for (let i = 0; i <= rows; i++) {
    const a = (i / rows) * Math.PI * 0.62;
    const q = tone(a);
    c.setRGB(q[0] / 255, q[1] / 255, q[2] / 255, THREE.SRGBColorSpace);
    for (let k = 0; k <= cols; k++) {
      const b = (k / cols) * TAU;
      const p = axis.clone().multiplyScalar(Math.cos(a) * squash).addScaledVector(x, Math.sin(a) * Math.cos(b)).addScaledVector(y, Math.sin(a) * Math.sin(b)).multiplyScalar(r).add(at);
      pos.push(p.x, p.y, p.z);
      col.push(c.r, c.g, c.b);
    }
  }
  for (let i = 0; i < rows; i++)
    for (let k = 0; k < cols; k++) {
      const a = start + i * (cols + 1) + k;
      index.push(a, a + cols + 2, a + cols + 1, a, a + 1, a + cols + 2);
    }
}
const solid = (pos: number[], col: number[], index: number[]) => {
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute("color", new THREE.Float32BufferAttribute(col, 3));
  g.setIndex(index);
  g.computeVertexNormals();
  return g;
};
const EYE = 0.0049;
/** One eye facing +z: pale yellow with a black pupil, in a thin orange-red rim. */
function eye(fine: boolean): THREE.BufferGeometry {
  const [pos, col, index]: [number[], number[], number[]] = [[], [], []];
  ball(pos, col, index, v3(0, 0, -0.0007), EYE, fine ? 26 : 4, fine ? 28 : 6, v3(0, 0, 1), (a) => (a < 0.5 ? hex("#060606") : a < 0.96 ? hex("#e8d684") : a < 1.04 ? hex("#3a2a18") : a < 1.36 ? hex("#c8452a") : WHITE), 0.46);
  return solid(pos, col, index);
}
/** Sets `m` to the seat of an eye on the skin of the head. */
function seat(m: THREE.Matrix4, side: number, stand: number, look: [number, number]) {
  const s = 0.196;
  skin(s, side * 1.24, stand, P, Q);
  // Facing out and a little forward, not up along the round of the crown.
  A.set(side, 0.12, 0.2).normalize().add(Q).normalize();
  B.copy(P).add(A);
  turned(P, s, stand, look);
  turned(B, s, stand, look);
  B.sub(P).normalize();
  m.makeRotationFromQuaternion(seated.setFromUnitVectors(FORWARD, B)).setPosition(P);
}
const seated = new THREE.Quaternion();
const FORWARD = v3(0, 0, 1);

/** The bill with its nostrils, in a frame whose origin is the base of the bill, facing +z. */
function headParts(fine: boolean): THREE.BufferGeometry {
  const pos: number[] = [];
  const col: number[] = [];
  const index: number[] = [];
  const c = new THREE.Color();
  const push = (x: number, y: number, z: number, q: Rgb) => {
    c.setRGB(q[0] / 255, q[1] / 255, q[2] / 255, THREE.SRGBColorSpace);
    pos.push(x, y, z);
    col.push(c.r, c.g, c.b);
  };
  const YELLOW = hex("#e3b53a");
  const PALE = hex("#edcf6a");
  const RING = hex("#191512");
  // Along the bill: distance, ridge, gape line, keel, half width. The ridge curves down to a small hook past the keel's angle.
  const bill = [
    [-0.008, 0.0058, 0, -0.0056, 0.0052], [0.003, 0.0058, -0.0002, -0.0053, 0.0047], [0.012, 0.0056, -0.0004, -0.0052, 0.004], [0.02, 0.0054, -0.0006, -0.0055, 0.0035], [0.0252, 0.0053, -0.0008, -0.006, 0.0032],
    [0.0254, 0.0053, -0.0008, -0.006, 0.0032], [0.0288, 0.0049, -0.001, -0.0061, 0.0029], [0.0322, 0.0042, -0.0013, -0.0056, 0.0026], [0.0324, 0.0042, -0.0013, -0.0056, 0.0026], [0.0365, 0.0026, -0.002, -0.0046, 0.0021], [0.0395, 0.0002, -0.0029, -0.0036, 0.0014], [0.0412, -0.0028, -0.0036, -0.0036, 0.0005],
  ] as const;
  const n = fine ? 10 : 4;
  for (const upper of [true, false]) {
    const start = pos.length / 3;
    bill.forEach(([z, top, gape, keel, w], i) => {
      const ring = i >= 5 && i <= 7;
      for (let k = 0; k <= n; k++) {
        const a = (k / n) * Math.PI;
        const h = upper ? top - gape : gape - keel;
        const y = upper ? gape - 0.00012 + Math.sin(a) ** 0.85 * h : gape + 0.00012 - Math.sin(a) ** 0.85 * h;
        // The gape is a dark line where the two halves meet.
        const seam = k === 0 || k === n;
        const base = ring ? RING : i > 7 ? PALE : mix(YELLOW, PALE, 0.3 * Math.sin(a));
        push(Math.cos(a) * w * (upper ? 1.03 : 0.94), y, z, seam ? mix(base, RING, 0.55) : base);
      }
    });
    for (let i = 0; i < bill.length - 1; i++)
      for (let k = 0; k < n; k++) {
        const a = start + i * (n + 1) + k;
        const b = a + n + 1;
        if (upper) index.push(a, b + 1, b, a, a + 1, b + 1);
        else index.push(a, b, b + 1, a, b + 1, a + 1);
      }
  }
  if (fine) for (const side of [1, -1]) ball(pos, col, index, v3(side * 0.0043, 0.0022, 0.013), 0.0011, 5, 8, v3(side, 0.3, 0).normalize(), () => hex("#4a3a14"), 0.4);
  return solid(pos, col, index);
}

/* ---------- Legs ---------- */

const THIGH = 0.066;
const SHANK = 0.06;
/** Leg pieces hang down −y from their upper joint and face +z. */
function legParts() {
  const thigh = new THREE.LatheGeometry([[0.0135, 0.004], [0.0155, -0.008], [0.0125, -0.024], [0.0075, -0.04], [0.0042, -0.05], [0.0028, -0.054], [0.0026, -THIGH]].map(([r, y]) => new THREE.Vector2(r, y)), 14);
  const white = new THREE.Color().setRGB(WHITE[0] / 255, WHITE[1] / 255, WHITE[2] / 255, THREE.SRGBColorSpace);
  const yellow = new THREE.Color("#d9a62e");
  const p = thigh.getAttribute("position");
  thigh.setAttribute("color", new THREE.Float32BufferAttribute(Array.from({ length: p.count }, (_, i) => (p.getY(i) > -0.052 ? white : yellow).toArray()).flat(), 3));
  // The bare shank: narrow from the front, deeper from the side, with a knob at each joint.
  const shank = new THREE.LatheGeometry([[0, 0.0035], [0.0034, 0.0015], [0.0036, -0.002], [0.0024, -0.009], [0.0021, -0.03], [0.0022, -0.05], [0.0031, -0.057], [0.0028, -0.0615], [0, -0.0625]].map(([r, y]) => new THREE.Vector2(r, y)), 12);
  shank.scale(0.82, 1, 1.25);
  shank.computeVertexNormals();
  shank.setAttribute("color", new THREE.Float32BufferAttribute(Array.from({ length: shank.getAttribute("position").count }, () => yellow.toArray()).flat(), 3));
  // Three webbed toes with claws, and a small raised one behind.
  const pos: number[] = [];
  const col: number[] = [];
  const index: number[] = [];
  const web = new THREE.Color("#c9922a");
  const claw = new THREE.Color("#2a241c");
  const toe = (angle: number, long: number, y0: number) => {
    const start = pos.length / 3;
    const steps = 9;
    for (let i = 0; i <= steps; i++) {
      const t = i / steps;
      // Joints swell a little along the toe; the claw hooks down.
      const r = (0.0021 - 0.0009 * t) * (1 + 0.22 * Math.cos(t * TAU * 2.5)) * (t > 0.88 ? 1 - (t - 0.88) * 6.5 : 1);
      const y = y0 + r * 0.9 - (t > 0.88 ? (t - 0.88) * 0.006 : 0) + 0.004 * (1 - t) ** 4;
      const c = t > 0.88 ? claw : yellow;
      for (let k = 0; k <= 6; k++) {
        const b = (k / 6) * TAU;
        pos.push(Math.sin(angle) * long * t + Math.cos(angle) * Math.cos(b) * r, y + Math.sin(b) * r * 0.9, Math.cos(angle) * long * t - Math.sin(angle) * Math.cos(b) * r);
        col.push(c.r, c.g, c.b);
      }
    }
    for (let i = 0; i < steps; i++)
      for (let k = 0; k < 6; k++) {
        const a = start + i * 7 + k;
        index.push(a, a + 8, a + 7, a, a + 1, a + 8);
      }
  };
  const toes = [[-0.52, 0.037], [0.02, 0.043], [0.5, 0.036]] as const;
  for (const [a, l] of toes) toe(a, l, 0);
  toe(Math.PI - 0.35, 0.008, 0.005);
  for (const j of [0, 1]) {
    const [a, b] = [toes[j]!, toes[j + 1]!];
    for (const flip of [false, true]) {
      const start = pos.length / 3;
      for (let i = 0; i <= 8; i++)
        for (let k = 0; k <= 6; k++) {
          const [t, q] = [i / 8, k / 6];
          // The web's front edge is a shallow scallop between the claws.
          const reach = (0.9 - 0.2 * Math.sin(Math.PI * q)) * t;
          const [x, z] = [lerp(Math.sin(a[0]) * a[1], Math.sin(b[0]) * b[1], q) * reach, lerp(Math.cos(a[0]) * a[1], Math.cos(b[0]) * b[1], q) * reach];
          pos.push(x, 0.0014 - 0.0006 * Math.sin(Math.PI * q) + (flip ? -0.0003 : 0.0003), z);
          const c = web.clone().lerp(yellow, Math.abs(q - 0.5));
          col.push(c.r, c.g, c.b);
        }
      for (let i = 0; i < 8; i++)
        for (let k = 0; k < 6; k++) {
          const a_ = start + i * 7 + k;
          if (flip) index.push(a_, a_ + 1, a_ + 8, a_, a_ + 8, a_ + 7);
          else index.push(a_, a_ + 8, a_ + 1, a_, a_ + 7, a_ + 8);
        }
    }
  }
  const foot = new THREE.BufferGeometry();
  foot.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  foot.setAttribute("color", new THREE.Float32BufferAttribute(col, 3));
  foot.setIndex(index);
  foot.computeVertexNormals();
  return { thigh, shank, foot };
}

/** Where a foot is through its step: forward of the middle, and off the ground. Planted, it moves back exactly as fast as the bird goes on. */
export function step(walked: number, stride: number, which: 0 | 1): [forward: number, lift: number] {
  if (stride <= 0) return [0, 0];
  const cycle = STRIDE * stride;
  const p = (((walked / cycle + which * 0.5) % 1) + 1) % 1;
  const planted = 0.6;
  const reach = cycle * planted;
  if (p < planted) return [reach * (0.5 - p / planted), 0];
  const t = (p - planted) / (1 - planted);
  return [reach * (smoothstep(0, 1, t) - 0.5), 0.022 * Math.sin(Math.PI * t) * Math.min(1, stride * 1.4)];
}

/* ---------- One bird, close up ---------- */

export interface Gull {
  group: THREE.Group;
  /** Sets any part of the pose; what is left out stays as it was. */
  set(pose: Partial<GullPose>): void;
  dispose(): void;
}

function skins() {
  const plume = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.86, normalMap: contour(), normalScale: new THREE.Vector2(0.3, 0.3), envMapIntensity: 0.95 });
  plume.name = "plumage";
  const horn = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.3 });
  horn.name = "bill and legs";
  const wet = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.06 });
  wet.name = "eyes";
  return { plume, horn, wet, vanes: featherMaterial() };
}

export function makeGull(start: Partial<GullPose> = {}): Gull {
  const group = new THREE.Group();
  group.name = "ring-billed gull";
  const tilt = new THREE.Group();
  group.add(tilt);
  const { plume, horn, wet, vanes } = skins();
  const body = new Sleeve(1, RINGS, ROUND, plume, bodyColour()(RINGS, ROUND));
  // Small feathers on the head, larger on the body.
  const uv = body.mesh.geometry.getAttribute("uv");
  for (let i = 0; i < uv.count; i++) uv.setXY(i, uv.getX(i) * 2, uv.getY(i) * 2.4);
  const arms = new Sleeve(2, HERO.armRings, HERO.armRound, plume, (_, k) => (k / (HERO.armRound - 1) < 0.5 ? GREY : WHITE));
  const right = arms.mesh.geometry.getAttribute("color");
  // The right arm's rings run the other way, so its colours do too.
  const grey = new THREE.Color().setRGB(GREY[0] / 255, GREY[1] / 255, GREY[2] / 255, THREE.SRGBColorSpace);
  const white = new THREE.Color().setRGB(WHITE[0] / 255, WHITE[1] / 255, WHITE[2] / 255, THREE.SRGBColorSpace);
  for (let i = HERO.armRings * HERO.armRound; i < right.count; i++) {
    const c = (i % HERO.armRound) / (HERO.armRound - 1) < 0.5 ? white : grey;
    right.setXYZ(i, c.r, c.g, c.b);
  }
  const coat = new Plumage((HERO.primaries + HERO.secondaries + HERO.tertials) * 2 + HERO.tail, 10, 4, vanes);
  const small = new Plumage(570, 5, 2, vanes);
  const head = new THREE.Mesh(headParts(true), horn);
  const parts = legParts();
  const legs = [parts.thigh, parts.shank, parts.foot].map((g) => {
    const m = new THREE.InstancedMesh(g, horn, 2);
    m.frustumCulled = false;
    return m;
  });
  const eyes = new THREE.InstancedMesh(eye(true), wet, 2);
  eyes.frustumCulled = false;
  for (const m of [head, ...legs]) m.castShadow = m.receiveShadow = true;
  for (const m of [body.mesh, arms.mesh, coat.mesh, small.mesh]) m.frustumCulled = false;
  tilt.add(body.mesh, arms.mesh, coat.mesh, small.mesh, head, eyes, ...legs);

  const pose: GullPose = { ...GLIDE };
  let laid = [-1, 0, 0, 0, 0];
  const [m4, q4, one_, X] = [new THREE.Matrix4(), new THREE.Quaternion(), v3(1, 1, 1), v3(1, 0, 0)];
  const euler = new THREE.Euler();

  const lay = () => {
    const { stand } = pose;
    const lean = pose.pitch + LEAN * stand;
    tilt.rotation.set(-lean, 0, -pose.bank, "ZXY");
    const [yaw, down_] = pose.look;
    const shut: [number, number] = [closed(one(pose.elbow, 0)), closed(one(pose.elbow, 1))];
    if (laid[0] !== stand || laid[1] !== yaw || laid[2] !== down_ || laid[3] !== shut[0] || laid[4] !== shut[1]) {
      layBody(body, stand, pose.look, shut);
      laid = [stand, yaw, down_, ...shut];
      for (const i of [0, 1]) {
        seat(m4, i ? -1 : 1, stand, pose.look);
        eyes.setMatrixAt(i, m4);
      }
      eyes.instanceMatrix.needsUpdate = true;
    }
    coat.begin();
    small.begin();
    wing(coat, small, arms, 0, 0, pose, HERO);
    wing(coat, small, arms, 1, 1, pose, HERO);
    arms.end();
    // Scapulars lie back from the shoulder over the wing's root.
    for (const [i, side] of [[0, 1], [1, -1]] as const)
      for (let row = 0; row < 5; row++)
        for (let j = 0; j < 8; j++) {
          const s = 0.53 + j * 0.034 + row * 0.006;
          const a = side * (0.16 + row * 0.27);
          skin(s, a, stand, P, Q);
          P.addScaledVector(Q, 0.0025 + row * 0.0006 + shut[i]! * 0.0045 * smoothstep(1, 4, row));
          skin(s + 0.1, a * 1.08, stand, A);
          A.sub(P).addScaledVector(Q, 0.004);
          A.x += side * 0.006 * (1 - shut[i]!);
          small.put(P, A, Q, side, lerp(0.034, 0.06, (row + j * 0.4) / 6.4) + 0.014 * shut[i]! * smoothstep(1, 4, row), 0.0132, CELL.covert, 0.22, 0, 0.5, 0, 0.04);
        }
    // Tail: middle pair on top.
    const n = HERO.tail;
    skin(0.92, 0, stand, P);
    const [ty, tz] = [P.y - 0.008, P.z];
    for (let j = 0; j < n; j++) {
      const k = j - (n - 1) / 2;
      const from = Math.abs(k) / ((n - 1) / 2);
      const side = k < 0 ? 1 : -1;
      const a = side * from * lerp(0.07, 0.62, pose.tail);
      P.set(side * from * 0.0075, ty - from * 0.0035, tz);
      const drop = pose.tailTilt - 0.02;
      A.set(Math.sin(a), -Math.sin(drop) * Math.cos(a) - from * 0.02, -Math.cos(a) * Math.cos(drop));
      Q.set(side * 0.1 * from, 1, 0);
      coat.put(P, A, Q, side, 0.138, 0.0165, CELL.tail, 0.06, 0, 0.02, 0.1 * from, -0.05);
    }
    // Coverts over and under the root of the tail.
    for (let j = 0; j < 14; j++) {
      const top = j < 7;
      const k = (j % 7) - 3;
      skin(0.86 + 0.012 * (3 - Math.abs(k)), top ? k * -0.32 : Math.PI + k * 0.32, stand, P, Q);
      A.set(k * -0.07 * (0.5 + pose.tail), top ? -0.02 : 0.05, -1);
      small.put(P, A, Q, 1, top ? 0.058 : 0.066, 0.015, CELL.white, 0.08, 0, 0, 0, 0);
    }
    coat.end();
    small.end();
    // Head: on the end of the neck, level when standing.
    const [f, u] = [bodyAt(0.012, stand)[0]!, section[1]!];
    turned(head.position.set(0, u, f), 0, stand, pose.look);
    head.quaternion.setFromEuler(euler.set(down_, yaw, 0, "YXZ")).multiply(q4.setFromAxisAngle(X, lerp(0.03, LEAN, stand)));
    // Legs.
    for (const i of [0, 1] as const) {
      const side = i ? -1 : 1;
      const [forward, lift] = step(pose.walked, pose.stride, i);
      // Hip in the body's frame; the foot in the ground's, brought into it.
      const [hy, hz] = [-0.02, 0.02];
      // The joint at the foot sits this far above its sole.
      const sole = 0.0042;
      const [gy, gz] = [-STANDING_HEIGHT + sole + lift, 0.002 + forward];
      const [c, s] = [Math.cos(lean), Math.sin(lean)];
      const down = smoothstep(0, 1, pose.legs);
      // Trailed, the feet lie under the tail; lowered, the leg swings down through the vertical.
      const fy = lerp(-0.026, gy * c - gz * s, down);
      const fz = lerp(-0.138, gy * s + gz * c, down);
      const [dy, dz] = [fy - hy, fz - hz];
      const reach = Math.min(THIGH + SHANK - 1e-4, Math.max(0.02, Math.hypot(dy, dz)));
      const line = Math.atan2(dz, -dy);
      const bend = Math.acos(Math.min(1, Math.max(-1, (THIGH ** 2 + reach ** 2 - SHANK ** 2) / (2 * THIGH * reach))));
      // The ankle, which looks like a knee, bends backward.
      const upper = line - bend;
      const ay = hy - Math.cos(upper) * THIGH;
      const az = hz + Math.sin(upper) * THIGH;
      const lower = Math.atan2(fz - az, -(fy - ay));
      const x = side * lerp(0.017, 0.021, down);
      const put = (m: THREE.InstancedMesh, y: number, z: number, turn: number) => {
        m4.compose(P.set(x, y, z), q4.setFromAxisAngle(X, -turn), one_);
        m.setMatrixAt(i, m4);
        m.instanceMatrix.needsUpdate = true;
      };
      put(legs[0]!, hy, hz, upper);
      put(legs[1]!, ay, az, lower);
      // On the ground the foot is flat and turned out a little; lifted, the toes droop but clear the ground; trailed, its web is folded back along the leg.
      const flat = lerp(-Math.PI * 0.94, -lean, down) + (pose.stride > 0 ? -Math.asin((lift * 0.75) / 0.043) : 0);
      euler.set(-flat, side * 0.12 * down, 0, "XYZ");
      m4.compose(P.set(x, lerp(ay - Math.cos(lower) * SHANK, fy - sole * c, down), lerp(az + Math.sin(lower) * SHANK, fz - sole * s, down)), q4.setFromEuler(euler), Q.set(lerp(0.38, 1, down), 1, 1));
      legs[2]!.setMatrixAt(i, m4);
      legs[2]!.instanceMatrix.needsUpdate = true;
    }
  };
  Object.assign(pose, start);
  lay();
  return {
    group,
    set(next) {
      Object.assign(pose, next);
      lay();
    },
    dispose() {
      for (const m of [body.mesh, arms.mesh, coat.mesh, small.mesh, head, eyes, ...legs]) m.geometry.dispose();
      wet.dispose();
      plume.dispose();
      horn.dispose();
      vanes.m.dispose();
      vanes.depth.dispose();
    },
  };
}

/* ---------- Many birds, farther off ---------- */

export interface Flock {
  group: THREE.Group;
  readonly count: number;
  /** Places bird `i` with its pose. `yaw` is from +z toward +x. Call `flush` once all are placed. */
  set(i: number, at: { x: number; y: number; z: number; yaw: number }, pose?: Partial<GullPose>): void;
  flush(): void;
  dispose(): void;
}

/** A flock in three draw calls. The wings are jointed like the close-up bird's, with fewer, wider feathers. */
export function makeFlock(count: number): Flock {
  const group = new THREE.Group();
  group.name = "gulls";
  const { plume, horn, wet, vanes } = skins();
  // Body, head, eyes and bill as one shape, in the flying posture.
  const one_ = new Sleeve(1, 18, 11, plume, bodyColour()(18, 11));
  layBody(one_, 0);
  const g = one_.mesh.geometry;
  const bill = headParts(false);
  const [f, u] = [bodyAt(0.012, 0)[0]!, section[1]!];
  bill.translate(0, u, f);
  const m = new THREE.Matrix4();
  const parts = [g, bill, ...[1, -1].map((side) => (seat(m, side, 0, [0, 0]), eye(false).applyMatrix4(m)))];
  const whole = new THREE.BufferGeometry();
  for (const name of ["position", "normal", "color"]) whole.setAttribute(name, new THREE.Float32BufferAttribute(parts.flatMap((q) => [...q.getAttribute(name).array]), 3));
  let base = 0;
  whole.setIndex(
    parts.flatMap((q) => {
      const from = base;
      base += q.getAttribute("position").count;
      return Array.from(q.index!.array, (i) => i + from);
    }),
  );
  const smooth = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.8 });
  const bodies = new THREE.InstancedMesh(whole, smooth, count);
  bodies.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
  const arms = new Sleeve(count * 2, FLOCK.armRings, FLOCK.armRound, smooth, () => WHITE);
  const tone = arms.mesh.geometry.getAttribute("color");
  const per = FLOCK.armRings * FLOCK.armRound;
  const grey = new THREE.Color().setRGB(GREY[0] / 255, GREY[1] / 255, GREY[2] / 255, THREE.SRGBColorSpace);
  const white = new THREE.Color().setRGB(WHITE[0] / 255, WHITE[1] / 255, WHITE[2] / 255, THREE.SRGBColorSpace);
  for (let i = 0; i < tone.count; i++) {
    const rightWing = Math.floor(i / per) % 2 === 1;
    const low = (i % FLOCK.armRound) / (FLOCK.armRound - 1) < 0.5;
    const c = low === rightWing ? white : grey;
    tone.setXYZ(i, c.r, c.g, c.b);
  }
  const each = (FLOCK.primaries + FLOCK.secondaries + FLOCK.tertials) * 2 + FLOCK.tail;
  const coat = new Plumage(count * each, 4, 2, vanes);
  for (const m of [bodies, arms.mesh, coat.mesh]) {
    m.frustumCulled = false;
    m.castShadow = m.receiveShadow = true;
    group.add(m);
  }
  const birds = Array.from({ length: count }, () => ({ matrix: new THREE.Matrix4(), pose: { ...GLIDE } as GullPose }));
  const [q4, e, p, unit] = [new THREE.Quaternion(), new THREE.Euler(), v3(), v3(1, 1, 1)];
  return {
    group,
    count,
    set(i, at, pose) {
      const b = birds[i]!;
      if (pose) Object.assign(b.pose, pose);
      b.matrix.compose(p.set(at.x, at.y, at.z), q4.setFromEuler(e.set(-b.pose.pitch, at.yaw, -b.pose.bank, "YXZ")), unit);
      bodies.setMatrixAt(i, b.matrix);
    },
    flush() {
      coat.begin();
      birds.forEach((b, i) => {
        wing(coat, coat, arms, i * 2, 0, b.pose, FLOCK, b.matrix);
        wing(coat, coat, arms, i * 2 + 1, 1, b.pose, FLOCK, b.matrix);
        for (let j = 0; j < FLOCK.tail; j++) {
          const k = j / (FLOCK.tail - 1) - 0.5;
          const a = -k * 2 * lerp(0.1, 0.62, b.pose.tail);
          P.set(-k * 0.012, 0.004 - Math.abs(k) * 0.006, -0.13);
          A.set(Math.sin(a), -Math.sin(b.pose.tailTilt), -Math.cos(a));
          Q.set(0, 1, 0);
          coat.put(P, A, Q, k < 0 ? 1 : -1, 0.138, 0.024, CELL.tail, 0.06, 0, 0.02, 0, 0, b.matrix);
        }
      });
      coat.end();
      arms.end();
      bodies.instanceMatrix.needsUpdate = true;
    },
    dispose() {
      for (const m of [bodies, arms.mesh, coat.mesh]) m.geometry.dispose();
      for (const m of [plume, horn, wet, smooth, vanes.m, vanes.depth]) m.dispose();
    },
  };
}

/* ---------- For src/studio.ts ---------- */

/** `option`: `glide`, `up`, `down`, `half` (wings half folded), `stand`, `walk` or `flock`; any angle can be given as `name=value`. */
export function exhibit(option: string) {
  const num = (name: string) => {
    const m = new RegExp(`\\b${name}=(-?[\\d.]+)`).exec(option);
    return m ? Number(m[1]) : undefined;
  };
  if (option.includes("flock")) {
    const flock = makeFlock(40);
    const r = rng(4);
    for (let i = 0; i < 40; i++) {
      const beat = r() * TAU;
      flock.set(
        i,
        { x: (r() - 0.5) * 9, y: 1.5 + r() * 4, z: (r() - 0.5) * 9, yaw: 0.4 + (r() - 0.5) * 1.2 },
        { elevation: 0.12 + 0.55 * Math.sin(beat), elbow: 2.12 + 0.25 * Math.cos(beat), wrist: 2.62 - 0.5 * Math.max(0, Math.cos(beat)), droop: 0.2 - 0.25 * Math.sin(beat), bank: (r() - 0.5) * 0.7, tail: r() * 0.6 },
      );
    }
    flock.flush();
    return { object: flock.group, reach: 8 };
  }
  const named: Partial<GullPose> = option.includes("stand") ? STAND
    : option.includes("walk") ? { ...STAND, walked: 0.03, stride: 1 }
    : option.includes("up") ? { ...GLIDE, elevation: 0.75, elbow: 1.85, wrist: 2.1, droop: 0.35, flex: -0.05 }
    : option.includes("down") ? { ...GLIDE, elevation: -0.35, elbow: 2.25, wrist: 2.75, droop: 0.05, flex: 0.25, sweep: 0.12 }
    : option.includes("half") ? { ...GLIDE, ...folded(0.55) }
    : GLIDE;
  const given: Partial<GullPose> = {};
  for (const k of ["elevation", "sweep", "elbow", "wrist", "droop", "twist", "flex", "bank", "pitch", "tail", "tailTilt", "legs", "stand", "walked", "stride"] as const) {
    const v = num(k);
    if (v !== undefined) given[k] = v;
  }
  const f = num("fold");
  if (num("yaw") !== undefined || num("nod") !== undefined) given.look = [num("yaw") ?? 0, num("nod") ?? 0];
  const gull = makeGull({ ...named, ...(f === undefined ? {} : folded(f)), ...given });
  const onFeet = option.includes("stand") || option.includes("walk");
  gull.group.position.y = onFeet ? STANDING_HEIGHT : 1;
  const object = new THREE.Group();
  object.add(gull.group);
  return { object, reach: 1.6 };
}
