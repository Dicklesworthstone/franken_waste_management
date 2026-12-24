/**
 * Shaders made before they are drawn. three.js compiles a shader the first time something is drawn with it, and then
 * waits there until it is linked, which stops the page for a frame or several.
 */
import * as THREE from "three";
import { shadersReady, slowly } from "./slowly";

/**
 * Starts the shaders a scene (or a part of one, lit by `lights`) needs, its shadows' included, and resolves when it can
 * be drawn without waiting on them. Like three.js's `compileAsync`, but the graphics process is given time to catch up
 * before it is asked anything, and then it is asked about one shader at a time.
 */
export function compiled(renderer: THREE.WebGLRenderer, scene: THREE.Object3D, camera: THREE.Camera, lights: THREE.Scene | null = null): Promise<void> {
  // An outdoor scene's reflections come in a task of their own (models/light.ts), and a shader made before them is made
  // again when first drawn.
  const lit = (lights ?? scene).userData.lit as Promise<void> | undefined;
  if (lit) return lit.then(() => make(renderer, scene, camera, lights));
  return make(renderer, scene, camera, lights);
}

function make(renderer: THREE.WebGLRenderer, scene: THREE.Object3D, camera: THREE.Camera, lights: THREE.Scene | null): Promise<void> {
  const materials = renderer.compile(scene, camera, lights);
  return slowly(
    (function* () {
      // The shadows' in a turn of their own.
      yield;
      let shadows: Program[] = [];
      try {
        shadows = yield* shadowShaders(renderer, scene, camera, lights ?? scene);
      } catch (e) {
        // They are then made when first drawn, as before. Logged as an error, so that the smoke test fails on it.
        console.error("Shadow shaders not prepared:", e);
      }
      yield* shadersReady(renderer, materials, shadows);
    })(),
  );
}

type Program = { isReady(): boolean };
/** How much geometry one run of the dry shadow pass takes, in bytes. */
const PART = 6e6;
/** What the shadow pass draws in `scene`, in parts of about `PART` bytes of geometry each. */
function byBytes(scene: THREE.Object3D, vsm: boolean): Set<THREE.Object3D>[] {
  const parts = [new Set<THREE.Object3D>()];
  const counted = new Set<THREE.BufferGeometry>();
  let bytes = 0;
  scene.traverse((o) => {
    const t = o as THREE.Mesh & Partial<THREE.InstancedMesh>;
    if (!(t.isMesh || (o as THREE.Line).isLine || (o as THREE.Points).isPoints) || !(o.castShadow || (vsm && o.receiveShadow))) return;
    let size = t.instanceMatrix?.array.byteLength ?? 0;
    const g = t.geometry;
    if (g && !counted.has(g)) {
      counted.add(g);
      for (const a of Object.values(g.attributes)) size += a.array.byteLength;
    }
    if (bytes && bytes + size > PART) {
      parts.push(new Set());
      bytes = 0;
    }
    parts.at(-1)!.add(o);
    bytes += size;
  });
  return parts;
}
/** A frustum that holds everything. */
const everywhere = new THREE.Frustum(...Array.from({ length: 6 }, () => new THREE.Plane(new THREE.Vector3(1, 0, 0), Infinity)));
/**
 * Starts the shaders that the shadow pass will draw `scene` with. three.js makes those only when it first draws a
 * shadow, and then waits for them there, and `renderer.compile` doesn't reach them. So the pass is run once with nothing
 * drawn or cleared, to see which depth material it takes for each thing and in what state, and each of those is compiled
 * as the pass will ask for it: into a shadow map, without fog. Afterwards the pass picks its shaders as it always has,
 * and finds them made. Returns the programs started.
 */
function* shadowShaders(renderer: THREE.WebGLRenderer, scene: THREE.Object3D, camera: THREE.Camera, lit: THREE.Object3D): Generator<void, Program[]> {
  const pass = renderer.shadowMap;
  if (!pass.enabled) return [];
  const lights: THREE.Light[] = [];
  lit.traverseVisible((o) => {
    const l = o as THREE.Light & { isPointLight?: boolean };
    if (l.isLight && l.castShadow && l.shadow && !l.isPointLight && l.layers.test(camera.layers)) lights.push(l);
  });
  if (!lights.length) return [];
  /** Each depth material in each state it is drawn in, with one thing of each kind drawn with it so. */
  const seen = new Map<string, { material: THREE.Material; state: Partial<THREE.MeshDepthMaterial>; things: Map<string, THREE.Mesh> }>();
  const record: THREE.WebGLRenderer["renderBufferDirect"] = (_camera, _scene, geometry, material, object) => {
    const m = material as THREE.MeshDepthMaterial;
    const o = object as THREE.Mesh & Partial<Pick<THREE.InstancedMesh, "isInstancedMesh" | "instanceColor" | "morphTexture">> & { isSkinnedMesh?: boolean; isBatchedMesh?: boolean };
    // The others are left for the pass to compile when it gets to them.
    if (!o.isMesh || o.isSkinnedMesh || o.isBatchedMesh) return;
    const state = { side: m.side, map: m.map, alphaMap: m.alphaMap, alphaTest: m.alphaTest, displacementMap: m.displacementMap, displacementScale: m.displacementScale, wireframe: m.wireframe };
    const key = [m.uuid, m.side, m.map?.channel, m.alphaMap?.channel, m.alphaTest > 0, !!m.displacementMap && m.displacementScale !== 0, m.wireframe].join();
    const kind = [o.isInstancedMesh, !!o.instanceColor, !!o.morphTexture, ...Object.entries(geometry.morphAttributes).map(([k, v]) => `${k}${v.length}`)].join();
    let s = seen.get(key);
    if (!s) seen.set(key, (s = { material: m, state, things: new Map() }));
    if (!s.things.has(kind)) s.things.set(kind, o);
  };
  /** One run of the pass that draws only what is in `part` of `all`. Everything is as it was afterwards. */
  const dry = (part: Set<THREE.Object3D>, all: THREE.Object3D[]) => {
    const keep = { draw: renderer.renderBufferDirect, clear: renderer.clear, update: pass.needsUpdate, lights: lights.map((l) => l.shadow!.needsUpdate) };
    // Hidden things too, as `renderer.compile` takes them: most are hidden only until they are wanted, and some callers
    // hide what they compiled until its shaders are ready.
    const hidden: THREE.Object3D[] = [];
    scene.traverse((o) => void (o.visible || hidden.push(o)));
    const left: [THREE.Object3D, boolean, boolean][] = [];
    for (const o of all) {
      if (part.has(o)) continue;
      left.push([o, o.castShadow, o.receiveShadow]);
      o.castShadow = o.receiveShadow = false;
    }
    for (const o of hidden) o.visible = true;
    renderer.renderBufferDirect = record;
    renderer.clear = () => {};
    pass.needsUpdate = true;
    for (const l of lights) {
      l.shadow!.needsUpdate = true;
      l.shadow!.getFrustum = () => everywhere;
    }
    try {
      pass.render(lights, scene as THREE.Scene, camera);
    } finally {
      for (const o of hidden) o.visible = false;
      for (const [o, cast, receive] of left) [o.castShadow, o.receiveShadow] = [cast, receive];
      renderer.renderBufferDirect = keep.draw;
      renderer.clear = keep.clear;
      pass.needsUpdate = keep.update;
      lights.forEach((l, i) => {
        l.shadow!.needsUpdate = keep.lights[i]!;
        delete (l.shadow as Partial<THREE.LightShadow>).getFrustum;
      });
    }
  };
  // The pass sends what it draws to the graphics card the first time, as the scene's first frame would have, and works
  // out each thing's bounds. For the Machine's 189 things that was 48 to 70 ms at a go, so it is run on a few megabytes
  // of them a turn. Every part is drawn in the same way as in one run, so the same depth materials are found.
  const parts = byBytes(scene, pass.type === THREE.VSMShadowMap);
  const all = parts.flatMap((part) => [...part]);
  for (const [n, part] of parts.entries()) {
    if (n) yield;
    dry(part, all);
  }
  const into = lights[0]!.shadow!.map;
  if (!seen.size || !into) return [];
  const started = new Set<Program>();
  const [target, fog] = [renderer.getRenderTarget(), (lit as THREE.Scene).fog];
  renderer.setRenderTarget(into);
  if (fog) (lit as THREE.Scene).fog = null;
  try {
    for (const { material, state, things } of seen.values()) {
      const m = material as THREE.MeshDepthMaterial;
      const was = Object.fromEntries(Object.keys(state).map((k) => [k, m[k as keyof typeof state]]));
      Object.assign(m, state);
      const stand = new THREE.Group();
      for (const o of things.values()) {
        if (!(o as Partial<THREE.InstancedMesh>).isInstancedMesh) {
          stand.add(new THREE.Mesh(o.geometry, m));
          continue;
        }
        const [i, from] = [new THREE.InstancedMesh(o.geometry, m, 0), o as unknown as THREE.InstancedMesh];
        [i.instanceColor, i.morphTexture] = [from.instanceColor, from.morphTexture];
        stand.add(i);
      }
      renderer.compile(stand, camera, lit as THREE.Scene);
      Object.assign(m, was);
      // The pass then chooses a program for it afresh, as it would have.
      m.needsUpdate = true;
      for (const p of (renderer.properties.get(m) as { programs?: Map<string, Program> }).programs?.values() ?? []) started.add(p);
    }
  } finally {
    renderer.setRenderTarget(target);
    if (fog) (lit as THREE.Scene).fog = fog;
  }
  return [...started];
}
