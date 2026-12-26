/**
 * The United States as a block of ground: the relief, land color and outlines that src/nation.ts cut from USGS, NASA and
 * Census files, with the country's edge cut down to rock. The picture carries its own sunlight, so the ground under it
 * is lit as if it were level and only what stands on it casts a shadow here.
 */
import * as THREE from "three";
import { NOWHERE, SHEET } from "../geo";
import { restore, unpack } from "../twin";
import { slowly } from "./slowly";

/** Toward the sun that src/nation.ts lit the relief with. */
export const SUNWARD: [number, number, number] = [-0.6, 0.56, -0.57];
/** How far down the edge is cut. */
const DEEP = 1.9;

export interface Country {
  group: THREE.Group;
  /** How high the ground stands at a point of the map. */
  height(x: number, z: number): number;
}

const NX = Math.round(SHEET.wide / SHEET.step) + 1;
const NZ = Math.round(SHEET.deep / SHEET.step) + 1;

/** Reads the relief: heights in units, and where there is no land near. */
export function relief(raw: Uint8Array) {
  return heights(restore(unpack(raw), NX));
}
/** The relief from its samples, the prediction it was stored with undone. */
function heights(samples: number[]) {
  const z = Float32Array.from(samples);
  if (z.length !== NX * NZ) throw Error(`The relief has ${z.length} samples, not ${NX * NZ}`);
  // In a loop of its own: Uint8Array.from with a function to map them took 8 to 11 ms in bun.
  const land = new Uint8Array(z.length);
  for (let i = 0; i < z.length; i++) {
    land[i] = z[i] === NOWHERE ? 0 : 1;
    z[i] = land[i] ? z[i]! / 2000 : 0;
  }
  const height = (x: number, y: number) => {
    const u = Math.min(NX - 1.001, Math.max(0, (x - SHEET.x) / SHEET.step));
    const v = Math.min(NZ - 1.001, Math.max(0, (y - SHEET.z) / SHEET.step));
    const [i, j] = [Math.floor(u), Math.floor(v)];
    const [p, q] = [u - i, v - j];
    const k = j * NX + i;
    // The same two triangles the ground is drawn with.
    return p + q <= 1 ? z[k]! + (z[k + 1]! - z[k]!) * p + (z[k + NX]! - z[k]!) * q : z[k + NX + 1]! + (z[k + NX]! - z[k + NX + 1]!) * (1 - p) + (z[k + 1]! - z[k + NX + 1]!) * (1 - q);
  };
  return { z, land, height };
}

/** The country built in short steps, for `slowly`: `every` takes one sample of the relief in so many. */
export function* building(picture: THREE.Texture, raw: Uint8Array, lines: number[][], every: number): Generator<void, Country> {
  // Read at once, the relief held a phone's page for 65 ms.
  const samples = unpack(raw);
  yield;
  const restored = restore(samples, NX);
  yield;
  const { z, land, height } = heights(restored);
  yield;
  const group = new THREE.Group();
  group.name = "country";

  /* The ground, only where there is some. */
  const [nx, nz] = [Math.floor((NX - 1) / every) + 1, Math.floor((NZ - 1) / every) + 1];
  const at = new Int32Array(nx * nz).fill(-1);
  const [pos, uv, index]: [number[], number[], number[]] = [[], [], []];
  const node = (i: number, j: number) => {
    const k = j * nx + i;
    if (at[k]! < 0) {
      at[k] = pos.length / 3;
      const [x, y] = [i * every * SHEET.step, j * every * SHEET.step];
      pos.push(SHEET.x + x, z[j * every * NX + i * every]!, SHEET.z + y);
      uv.push(x / SHEET.wide, 1 - y / SHEET.deep);
    }
    return at[k]!;
  };
  const dry = (i: number, j: number) => land[j * every * NX + i * every];
  for (let j = 0; j < nz - 1; j++) {
    if (j % 24 === 0) yield;
    for (let i = 0; i < nx - 1; i++) {
      if (!dry(i, j) && !dry(i + 1, j) && !dry(i, j + 1) && !dry(i + 1, j + 1)) continue;
      index.push(node(i, j), node(i, j + 1), node(i + 1, j), node(i + 1, j), node(i, j + 1), node(i + 1, j + 1));
    }
  }
  yield;
  const up = new Float32Array(pos.length);
  for (let i = 1; i < up.length; i += 3) up[i] = 1;
  const ground = new THREE.BufferGeometry();
  ground.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  ground.setAttribute("normal", new THREE.Float32BufferAttribute(up, 3));
  ground.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2));
  ground.setIndex(index);
  const top = new THREE.Mesh(ground, new THREE.MeshLambertMaterial({ map: picture, alphaTest: 0.5 }));
  top.name = "relief";
  top.receiveShadow = true;
  group.add(top);
  yield;

  /* The edge of the country, cut down through soil and rock, and the state lines laid over the hills. */
  const [wall, out, down, stitch, coast]: [number[], number[], number[], number[], number[]] = [[], [], [], [], []];
  const faces: number[] = [];
  let done = 0;
  for (const line of lines) {
    let turn = 0;
    for (let i = 0; i + 5 < line.length; i += 3) turn += line[i]! * line[i + 4]! - line[i + 3]! * line[i + 1]!;
    const side = Math.sign(turn) || 1;
    for (let i = 0; i + 5 < line.length; i += 3) {
      const [ax, az, edge, bx, bz] = [line[i]! / 100, line[i + 1]! / 100, line[i + 2]!, line[i + 3]! / 100, line[i + 4]! / 100];
      const long = Math.hypot(bx - ax, bz - az);
      if (!long) continue;
      const parts = Math.ceil(long / 0.4);
      const [ox, oz] = [((bz - az) / long) * side, (-(bx - ax) / long) * side];
      for (let k = 0; k < parts; k++) {
        const ends = [k / parts, (k + 1) / parts].map((t) => [ax + (bx - ax) * t, az + (bz - az) * t] as const);
        for (const [x, y] of ends) (edge ? coast : stitch).push(x, height(x, y) + 0.035, y);
        if (!edge) continue;
        const v = wall.length / 3;
        for (const [x, y] of ends) {
          const h = height(x, y);
          wall.push(x, h, y, x, -DEEP, y);
          out.push(ox, 0, oz, ox, 0, oz);
          down.push(0, h + DEEP);
        }
        faces.push(v, v + 1, v + 2, v + 2, v + 1, v + 3);
      }
      if (++done % 1500 === 0) yield;
    }
  }
  const cut = new THREE.BufferGeometry();
  cut.setAttribute("position", new THREE.Float32BufferAttribute(wall, 3));
  cut.setAttribute("normal", new THREE.Float32BufferAttribute(out, 3));
  cut.setAttribute("down", new THREE.Float32BufferAttribute(down, 1));
  cut.setIndex(faces);
  const rock = new THREE.MeshLambertMaterial({ side: THREE.DoubleSide });
  rock.onBeforeCompile = (s) => {
    s.vertexShader = s.vertexShader.replace("#include <common>", "#include <common>\nattribute float down; varying float vDown; varying vec3 vRock;").replace("#include <begin_vertex>", "#include <begin_vertex>\nvDown = down; vRock = position;");
    s.fragmentShader = s.fragmentShader
      .replace(
        "#include <common>",
        `#include <common>
varying float vDown; varying vec3 vRock;
float bed(float v) { float i = floor(v); float f = v - i; f = f * f * (3.0 - 2.0 * f); return mix(fract(sin(i * 91.7) * 4375.5), fract(sin((i + 1.0) * 91.7) * 4375.5), f); }`,
      )
      .replace(
        "#include <color_fragment>",
        `#include <color_fragment>
// Beds of rock, dipping gently and thinning out along the edge, under a skin of soil.
float dip = vRock.y + 0.10 * sin(vRock.x * 0.31 + 1.0) + 0.07 * sin(vRock.z * 0.43) + 0.03 * sin(vRock.x * 1.7 + vRock.z * 1.3);
float beds = bed(dip * 5.0) * 0.55 + bed(dip * 13.0 + 7.0) * 0.45;
vec3 stone = mix(vec3(0.060, 0.052, 0.042), vec3(0.205, 0.172, 0.125), beds);
stone = mix(vec3(0.13, 0.082, 0.045), stone, smoothstep(0.05, 0.16, vDown));
diffuseColor.rgb = stone * mix(1.0, 0.30, smoothstep(0.7, ${(DEEP + 0.5).toFixed(2)}, vDown));`,
      );
  };
  const sides = new THREE.Mesh(cut, rock);
  sides.name = "edge";
  group.add(sides);
  for (const [name, points, colour, opacity] of [["borders", stitch, "#e9f5b8", 0.2], ["coast", coast, "#f0f8cf", 0.34]] as const) {
    const g = new THREE.BufferGeometry().setAttribute("position", new THREE.Float32BufferAttribute(points as number[], 3));
    const l = new THREE.LineSegments(g, new THREE.LineBasicMaterial({ color: colour, transparent: true, opacity, depthWrite: false }));
    l.name = name;
    group.add(l);
  }
  return { group, height };
}

/** Fetches and builds it a few milliseconds at a time. `base` is where the build put the files of aerial/. */
export async function makeCountry(base: string, small: boolean): Promise<Country> {
  const get = async (name: string) => {
    const r = await fetch(base + name);
    if (!r.ok) throw Error(`${name}: ${r.status}`);
    return r;
  };
  const [picture, raw, lines] = await Promise.all([
    get(small ? "nation-small.webp" : "nation.webp").then(async (r) => createImageBitmap(await r.blob(), { imageOrientation: "flipY", premultiplyAlpha: "none" })),
    get("nation.ground").then(async (r) => new Uint8Array(await r.arrayBuffer())),
    get("nation.json").then((r) => r.json() as Promise<number[][]>),
  ]);
  const t = new THREE.Texture(picture);
  t.colorSpace = THREE.SRGBColorSpace;
  t.flipY = false;
  t.anisotropy = 8;
  t.needsUpdate = true;
  return slowly(building(t, raw, lines, small ? 2 : 1));
}
