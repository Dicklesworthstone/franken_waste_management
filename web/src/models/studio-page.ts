/** The page src/studio.ts opens: it builds one model, lights it, and draws it from each camera into one sheet. */
import * as THREE from "three";
import { CLEAR, GOLDEN, OVERCAST, outdoors } from "./light";
import { SITE, grime, gravelNormal, stats } from "./kit";

/** What a model hands the studio: the object, and how it stands t seconds in. */
export interface Exhibit {
  object: THREE.Object3D;
  /** Puts the model where it is `t` seconds in. */
  at?(t: number): void;
  /** The model brings its own ground. */
  grounded?: boolean;
  /** Half-width of the area shadows cover. */
  reach?: number;
}
declare global {
  interface Window {
    /** The photographed file's own export. `option` is whatever the model makes of it, such as a species. */
    exhibit: (option: string, renderer: THREE.WebGLRenderer) => Promise<Exhibit> | Exhibit;
  }
}

interface Order {
  model: string;
  light: string;
  t: number;
  w: number;
  h: number;
  cols: number;
  shots: number[][];
  ground: string;
  option: string;
}

async function studio(o: Order): Promise<string> {
  const renderer = new THREE.WebGLRenderer({ antialias: true, preserveDrawingBuffer: true });
  renderer.setSize(o.w, o.h);
  document.body.append(renderer.domElement);
  const scene = new THREE.Scene();
  const rig = outdoors(renderer, scene, { golden: GOLDEN, overcast: OVERCAST, clear: CLEAR }[o.light] ?? CLEAR, 4096);
  const exhibit = await window.exhibit(o.option, renderer);
  scene.add(exhibit.object);
  exhibit.at?.(o.t);
  if (!exhibit.grounded && o.ground !== "none") {
    const normal = gravelNormal().clone();
    normal.repeat.set(90, 90);
    normal.needsUpdate = true;
    const g = new THREE.CircleGeometry(160, 64).rotateX(-Math.PI / 2);
    g.setAttribute("wear", new THREE.BufferAttribute(new Float32Array(g.getAttribute("position").count * 3), 3));
    const m = new THREE.Mesh(g, grime(new THREE.MeshStandardMaterial({ color: "#8a775f", roughness: 0.96, normalMap: normal }), { ...SITE, scale: 0.05 }));
    m.receiveShadow = true;
    scene.add(m);
  }
  rig.shadowAt(0, 1, 0, exhibit.reach ?? 14);
  const s = stats(exhibit.object);
  console.log(`studio: ${o.model}: ${s.drawCalls} draw calls, ${s.triangles.toLocaleString("en-US")} triangles`);

  const rows = Math.ceil(o.shots.length / o.cols);
  const sheet = document.createElement("canvas");
  const scale = Math.min(1, 2000 / (o.w * o.cols));
  const cw = Math.round(o.w * scale);
  const ch = Math.round(o.h * scale);
  sheet.width = cw * o.cols;
  sheet.height = ch * rows;
  const g = sheet.getContext("2d")!;
  const camera = new THREE.PerspectiveCamera(30, o.w / o.h, 0.05, 20000);
  await rig.lit;
  o.shots.forEach(([az = 30, el = 12, dist = 12, x = 0, y = 1.5, z = 0, fov = 30], i) => {
    camera.fov = fov;
    camera.updateProjectionMatrix();
    const a = THREE.MathUtils.degToRad(az);
    const e = THREE.MathUtils.degToRad(el);
    camera.position.set(x + dist * Math.cos(e) * Math.sin(a), y + dist * Math.sin(e), z + dist * Math.cos(e) * Math.cos(a));
    camera.lookAt(x, y, z);
    renderer.render(scene, camera);
    g.drawImage(renderer.domElement, (i % o.cols) * cw, Math.floor(i / o.cols) * ch, cw, ch);
  });
  return sheet.toDataURL("image/png");
}
Object.assign(window, { studio });
