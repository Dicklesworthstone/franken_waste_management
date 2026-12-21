/**
 * The landfill in the hero, cut open along its length: liner and gravel at the bottom, waste in lifts with a seam of
 * cover soil between them, grass and gas wells on the finished half, and a working face looking into the room that is
 * left. Offers are drawn in that room at their true share of it. Nothing here is a real site.
 *
 * One unit is about two metres. x runs along the cut, z towards the viewer, and the ground is y = 0.
 */
import * as THREE from "three";
import { clamp, mix, rng, smooth } from "./lib";

const FRONT = 24;
const BACK = -36;
const EDGE = 50;
export const BLOCK = 63;
const DEPTH = 15;
const CREST = 22;
const FLOOR = 4;
const LIFT = 3.3;

const ramp = (from: number, over: number, v: number) => clamp((from - Math.abs(v)) / over, 0, 1);
const inland = (over: number, z: number) => clamp((z - BACK) / over, 0, 1);
/** The excavated bowl, the permitted outline and today's surface. */
export const base = (x: number, z: number) => -DEPTH * Math.min(ramp(EDGE, 19, x), inland(17, z));
export const final = (x: number, z: number) => {
  const r = Math.min(ramp(EDGE, 39, x), inland(33, z));
  return CREST * (r - 0.1 * r * r * r * r) * 1.11;
};
const face = (x: number) => (x < -9 ? 99 : x > 9 ? FLOOR : mix(CREST + 1, FLOOR, smooth((x + 9) / 18) * 0.45 + ((x + 9) / 18) * 0.55));
export const today = (x: number, z: number) => Math.min(final(x, z), face(x));

/* ---------- Surfaces ---------- */
/** A sheet over the block, from a height at each point. `keep` drops the quads that have nothing to show. */
function sheet(nx: number, nz: number, x0: number, x1: number, z0: number, z1: number, y: (x: number, z: number) => number, keep?: (x: number, z: number) => boolean) {
  const pos: number[] = [];
  const index: number[] = [];
  for (let j = 0; j <= nz; j++)
    for (let i = 0; i <= nx; i++) {
      const x = mix(x0, x1, i / nx);
      const z = mix(z0, z1, j / nz);
      pos.push(x, y(x, z), z);
    }
  const at = (i: number, j: number) => j * (nx + 1) + i;
  for (let j = 0; j < nz; j++)
    for (let i = 0; i < nx; i++) {
      if (keep && !keep(mix(x0, x1, (i + 0.5) / nx), mix(z0, z1, (j + 0.5) / nz))) continue;
      index.push(at(i, j), at(i, j + 1), at(i + 1, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1));
    }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.setIndex(index);
  g.computeVertexNormals();
  return g;
}
/** A band on the cut face between two curves. */
function band(n: number, x0: number, x1: number, lo: (x: number) => number, hi: (x: number) => number, z = FRONT, uv = 24) {
  const pos: number[] = [];
  const uvs: number[] = [];
  const index: number[] = [];
  for (let i = 0; i <= n; i++) {
    const x = mix(x0, x1, i / n);
    const a = lo(x);
    const b = Math.max(a, hi(x));
    pos.push(x, a, z, x, b, z);
    uvs.push(x / uv, a / uv, x / uv, b / uv);
    if (i < n) index.push(i * 2, i * 2 + 2, i * 2 + 1, i * 2 + 1, i * 2 + 2, i * 2 + 3);
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute("uv", new THREE.Float32BufferAttribute(uvs, 2));
  g.setIndex(index);
  g.computeVertexNormals();
  return g;
}

/* ---------- Painted textures ---------- */
function paint(w: number, h: number, draw: (g: CanvasRenderingContext2D, roll: () => number) => void) {
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  draw(c.getContext("2d")!, rng(w * 7 + h));
  const t = new THREE.CanvasTexture(c);
  t.wrapS = t.wrapT = THREE.RepeatWrapping;
  t.colorSpace = THREE.SRGBColorSpace;
  t.anisotropy = 8;
  return t;
}
const WASTE = ["#5b5546", "#484439", "#3a382f", "#6d6552", "#7b7260", "#2f2e27", "#54604f", "#635a49"];
const LITTER = ["#4f7ea6", "#d9dccf", "#a85a4b", "#c9a24a", "#5b8467", "#c9cdbf", "#e6e4d2"];
/** Waste under a compactor: everything flattened and lying nearly level. */
const waste = () =>
  paint(1024, 1024, (g, roll) => {
    g.fillStyle = "#3d3a30";
    g.fillRect(0, 0, 1024, 1024);
    for (let i = 0; i < 5200; i++) {
      const bright = roll() < 0.1;
      const w = bright ? 5 + roll() * 20 : 10 + roll() * 52;
      const h = bright ? 2 + roll() * 5 : 2 + roll() * 10;
      const x = roll() * 1024;
      const y = roll() * 1024;
      g.globalAlpha = bright ? 0.5 + roll() * 0.4 : 0.35 + roll() * 0.45;
      g.fillStyle = bright ? LITTER[Math.floor(roll() * LITTER.length)]! : WASTE[Math.floor(roll() * WASTE.length)]!;
      for (const dx of x + w > 1024 ? [0, -1024] : [0])
        for (const dy of y + h > 1024 ? [0, -1024] : [0]) {
          g.save();
          g.translate(x + dx, y + dy);
          g.rotate((roll() - 0.5) * 0.3);
          g.fillRect(0, 0, w, h);
          g.restore();
        }
    }
  });
/** Native ground below the liner, in beds. */
const soil = () =>
  paint(1024, 512, (g, roll) => {
    const beds = ["#51422f", "#5d4a33", "#463b2c", "#594b3a", "#3d362b", "#4a4133", "#353028"];
    let y = 0;
    let k = 0;
    while (y < 512) {
      const h = 34 + roll() * 62;
      g.fillStyle = beds[k++ % beds.length]!;
      g.beginPath();
      g.moveTo(0, y);
      for (let x = 0; x <= 1024; x += 32) g.lineTo(x, y + Math.sin((x / 1024) * Math.PI * 4 + k) * 4);
      g.lineTo(1024, 512);
      g.lineTo(0, 512);
      g.fill();
      y += h;
    }
    for (let i = 0; i < 5200; i++) {
      g.globalAlpha = 0.05 + roll() * 0.16;
      g.fillStyle = roll() < 0.5 ? "#0d0b08" : "#b39b78";
      const r = 0.6 + roll() * 3;
      g.fillRect(roll() * 1024, roll() * 512, r * 2.2, r);
    }
  });

/* ---------- Machines ---------- */
interface Kit {
  mat: (color: string, o?: THREE.MeshStandardMaterialParameters) => THREE.MeshStandardMaterial;
  box: (w: number, h: number, d: number, m: THREE.Material, x?: number, y?: number, z?: number) => THREE.Mesh;
  tube: (r: number, len: number, m: THREE.Material, axis?: "x" | "y" | "z", sides?: number) => THREE.Mesh;
}
function kit(): Kit {
  const made = new Map<string, THREE.MeshStandardMaterial>();
  const shade = (m: THREE.Mesh) => {
    m.castShadow = m.receiveShadow = true;
    return m;
  };
  return {
    mat(color, o = {}) {
      const key = color + JSON.stringify(o);
      if (!made.has(key)) made.set(key, new THREE.MeshStandardMaterial({ color, roughness: 0.62, metalness: 0.12, ...o }));
      return made.get(key)!;
    },
    box(w, h, d, m, x = 0, y = 0, z = 0) {
      const b = shade(new THREE.Mesh(new THREE.BoxGeometry(w, h, d), m));
      b.position.set(x, y, z);
      return b;
    },
    tube(r, len, m, axis = "y", sides = 14) {
      const g = new THREE.CylinderGeometry(r, r, len, sides);
      if (axis === "x") g.rotateZ(Math.PI / 2);
      if (axis === "z") g.rotateX(Math.PI / 2);
      return shade(new THREE.Mesh(g, m));
    },
  };
}
/** A tipping lorry that faces +x. Returns its bed, hinged at the tail. */
function truck(k: Kit, cab: string) {
  const group = new THREE.Group();
  const dark = k.mat("#191a17", { roughness: 0.9 });
  const body = k.mat(cab, { roughness: 0.42 });
  group.add(k.box(6.6, 0.32, 1.1, dark, 0, 0.82, 0));
  group.add(k.box(1.5, 1.6, 1.7, body, 2.55, 1.72, 0));
  group.add(k.box(0.5, 0.62, 1.52, k.mat("#1d2a30", { roughness: 0.15, metalness: 0.5 }), 3.12, 2.05, 0));
  group.add(k.box(0.12, 0.3, 1.5, k.mat("#fff3cf", { emissive: "#ffe7ad", emissiveIntensity: 1.6 }), 3.33, 1.2, 0));
  const bed = new THREE.Group();
  bed.position.set(-3.3, 1.02, 0);
  bed.add(k.box(4.9, 1.75, 1.75, k.mat("#8d9187", { roughness: 0.5, metalness: 0.35 }), 2.45, 0.88, 0));
  for (let i = 0; i < 5; i++) bed.add(k.box(0.12, 1.7, 1.86, k.mat("#70746b"), 0.5 + i * 0.98, 0.88, 0));
  bed.add(k.box(4.6, 0.3, 1.5, k.mat("#4d493c", { roughness: 1 }), 2.45, 1.85, 0));
  group.add(bed);
  for (const x of [2.35, -0.9, -1.95, -3])
    for (const z of [0.72, -0.72]) {
      const w = k.tube(0.52, 0.42, dark, "z", 16);
      w.position.set(x, 0.52, z);
      group.add(w);
    }
  return { group, bed };
}
/** A landfill compactor: steel wheels with teeth, and a blade with a litter screen. */
function compactor(k: Kit) {
  const group = new THREE.Group();
  const yellow = k.mat("#e9b21f", { roughness: 0.45 });
  const steel = k.mat("#6a675c", { roughness: 0.5, metalness: 0.6 });
  group.add(k.box(4.1, 1.15, 1.9, yellow, 0, 1.95, 0), k.box(1.5, 1.35, 1.6, k.mat("#20302f", { roughness: 0.15, metalness: 0.4 }), 0.25, 3.1, 0));
  group.add(k.box(1.75, 0.16, 1.85, yellow, 0.25, 3.85, 0), k.box(0.22, 1.35, 3.5, yellow, 3.25, 1.05, 0));
  for (let i = -3; i <= 3; i++) group.add(k.box(0.08, 0.95, 0.08, steel, 3.25, 2.2, i * 0.52));
  group.add(k.box(0.12, 0.1, 3.4, steel, 3.25, 2.7, 0), k.box(1.5, 0.24, 0.24, steel, 2.45, 1.1, 0.8), k.box(1.5, 0.24, 0.24, steel, 2.45, 1.1, -0.8));
  const wheels: THREE.Group[] = [];
  for (const x of [1.45, -1.45])
    for (const z of [1.35, -1.35]) {
      const w = new THREE.Group();
      w.add(k.tube(0.95, 0.95, steel, "z", 18));
      for (let i = 0; i < 10; i++)
        for (const s of [-0.28, 0.28]) {
          const a = ((i + (s > 0 ? 0.5 : 0)) / 10) * Math.PI * 2;
          const t = k.box(0.24, 0.22, 0.2, steel, Math.cos(a) * 1.04, Math.sin(a) * 1.04, s);
          t.rotation.z = a;
          w.add(t);
        }
      w.position.set(x, 1.05, z);
      wheels.push(w);
      group.add(w);
    }
  const lamp = k.box(0.24, 0.2, 0.24, k.mat("#ffb43a", { emissive: "#ff9a1f", emissiveIntensity: 2.4 }), 0.25, 4.02, 0);
  group.add(lamp);
  return { group, wheels };
}

export interface Landfill {
  scene: THREE.Scene;
  /** Fills `share` of the room that is left, in a colour. Moves there over the next second or so. */
  offer(share: number, colour: THREE.ColorRepresentation, now?: boolean): void;
  tick(dt: number, t: number): void;
  /** Where the labels point. */
  points: { offer: THREE.Vector3; outline: THREE.Vector3; face: THREE.Vector3; gas: THREE.Vector3 };
}

export function landfill(): Landfill {
  const scene = new THREE.Scene();
  const k = kit();
  const roll = rng(20270331);
  const wasteMap = waste();

  /* ---------- Light: a warm key over the viewer's right shoulder, a cool rim from behind ---------- */
  scene.add(new THREE.HemisphereLight("#c5d6d2", "#3b3322", 0.85));
  const key = new THREE.DirectionalLight("#ffe2b6", 3.3);
  key.position.set(64, 78, 88);
  key.castShadow = true;
  key.shadow.mapSize.set(2048, 2048);
  key.shadow.camera.left = key.shadow.camera.bottom = -78;
  key.shadow.camera.right = key.shadow.camera.top = 78;
  key.shadow.camera.far = 260;
  key.shadow.normalBias = 0.12;
  key.shadow.radius = 4;
  const rim = new THREE.DirectionalLight("#8fd0ff", 1.7);
  rim.position.set(-60, 40, -80);
  scene.add(key, rim);

  /* ---------- The ground around it ---------- */
  const dirt = new THREE.MeshStandardMaterial({ map: soil(), roughness: 1 });
  const under = band(200, -BLOCK, BLOCK, () => -27, (x) => base(x, FRONT), FRONT, 42);
  scene.add(new THREE.Mesh(under, dirt));
  for (const s of [-1, 1]) {
    const side = new THREE.Mesh(new THREE.PlaneGeometry(FRONT - BACK + 8, 27), dirt);
    side.rotation.y = (s * Math.PI) / 2;
    side.position.set(s * BLOCK, -13.5, (FRONT + BACK - 8) / 2);
    scene.add(side);
  }
  const top = sheet(252, 84, -BLOCK, BLOCK, BACK - 8, FRONT, (x, z) => {
    const y = Math.max(0, today(x, z));
    const onFace = x > -9 && x < 9 && y > FLOOR;
    return y + (onFace ? Math.sin(x * 1.9 + z * 0.7) * 0.16 + Math.sin(z * 1.7 - x) * 0.18 : Math.sin(x * 0.5) * Math.sin(z * 0.6) * 0.08);
  });
  const paintTop = (g: THREE.BufferGeometry) => {
    const p = g.getAttribute("position");
    const colours: number[] = [];
    const [grass, dry, bare, tan, trash] = ["#5d7a35", "#77833f", "#6b5941", "#8a7452", "#746a52"].map((c) => new THREE.Color(c));
    const c = new THREE.Color();
    for (let i = 0; i < p.count; i++) {
      const x = p.getX(i);
      const z = p.getZ(i);
      const n = 0.5 + 0.5 * Math.sin(x * 0.31 + Math.sin(z * 0.23) * 2.1) * Math.cos(z * 0.37 + x * 0.05);
      const site = today(x, z) > 0.05;
      if (!site) c.copy(bare!).lerp(dry!, 0.25 + n * 0.45);
      else if (x < -13) c.copy(grass!).lerp(dry!, n * 0.6);
      else if (x < -8.5) c.copy(tan!).lerp(bare!, n * 0.7);
      else if (x < 10) c.copy(trash!).lerp(bare!, n * 0.35);
      else c.copy(tan!).lerp(bare!, 0.25 + n * 0.55);
      c.multiplyScalar(0.9 + roll() * 0.2);
      colours.push(c.r, c.g, c.b);
    }
    g.setAttribute("color", new THREE.Float32BufferAttribute(colours, 3));
  };
  paintTop(top);
  const land = new THREE.Mesh(top, new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 1 }));
  land.receiveShadow = land.castShadow = true;
  scene.add(land);

  /* ---------- The cut face ---------- */
  const cut = (x: number) => base(x, FRONT);
  const now = (x: number) => Math.max(0, today(x, FRONT));
  scene.add(new THREE.Mesh(band(220, -EDGE, EDGE, cut, now), new THREE.MeshStandardMaterial({ map: wasteMap, roughness: 1 })));
  const layer = (color: string, lo: (x: number) => number, hi: (x: number) => number, dz: number, x0 = -EDGE, x1 = EDGE) => {
    const m = new THREE.Mesh(band(260, x0, x1, lo, hi, FRONT + dz), new THREE.MeshStandardMaterial({ color, roughness: 0.95 }));
    scene.add(m);
  };
  // A seam of cover soil over every lift, a little uneven, as it is when a dozer spreads it.
  for (let y = -DEPTH + 3.4; y < CREST + 2; y += LIFT) {
    const seam = (x: number) => y + Math.sin(x * 0.16 + y) * 0.32 + Math.sin(x * 0.53 + y * 2) * 0.12;
    const inside = (x: number, v: number) => clamp(v, cut(x), now(x));
    layer("#a88d63", (x) => inside(x, seam(x)), (x) => inside(x, seam(x) + 0.42), 0.05);
  }
  layer("#17181a", (x) => cut(x) - 0.55, cut, 0.08);
  layer("#a9aca3", cut, (x) => Math.min(now(x), cut(x) + 0.95 * ramp(EDGE, 3, x)), 0.07);
  // The finished half has its cap: clay, a thin membrane, then topsoil.
  const cap = (a: number, b: number) => [(x: number) => Math.max(cut(x), now(x) - a), (x: number) => now(x) - b] as const;
  layer("#7b5c3b", ...cap(1.7, 0.85), 0.09, -EDGE + 2.5, -11);
  layer("#0f1012", ...cap(0.92, 0.74), 0.1, -EDGE + 1.5, -11);
  layer("#4c3a26", ...cap(0.76, 0), 0.09, -EDGE + 1.2, -11);
  layer("#6f8f3c", ...cap(0.17, -0.08), 0.12, -EDGE + 0.5, -11);
  const pipe = k.mat("#d9ddcf", { roughness: 0.4 });
  for (const x of [-24, -8, 8, 24]) {
    const p = k.tube(0.42, 0.5, pipe, "z", 20);
    p.position.set(x, -DEPTH + 0.52, FRONT + 0.05);
    const hole = k.tube(0.24, 0.52, k.mat("#1c2a26", { roughness: 0.3 }), "z", 16);
    hole.position.copy(p.position).z += 0.02;
    scene.add(p, hole);
  }

  /* ---------- Gas wells, the header that joins them, and the flare ---------- */
  const well = k.mat("#c9cdbd", { roughness: 0.45 });
  for (const x of [-37, -26.5, -16.5]) {
    const y = now(x);
    const depth = y - cut(x) - 4.5;
    const bore = k.tube(0.3, depth, well, "y", 12);
    bore.position.set(x, y - depth / 2, FRONT + 0.1);
    scene.add(bore);
    for (let d = 3; d < depth; d += 1.1) scene.add(k.box(0.42, 0.12, 0.1, k.mat("#2a2c26"), x, y - d, FRONT + 0.4));
    for (const z of [FRONT - 0.6, 6, -10]) {
      const h = today(x, z);
      const head = k.tube(0.24, 2, well, "y", 10);
      head.position.set(x, h + 0.9, z);
      const cross = k.tube(0.13, 1.3, k.mat("#e0a72a"), "x", 8);
      cross.position.set(x + 0.4, h + 1.6, z);
      scene.add(head, cross);
    }
  }
  const route = new THREE.CatmullRomCurve3(
    [-37, -30, -26.5, -21, -16.5].map((x) => new THREE.Vector3(x, today(x, 6) + 0.45, 6.8)),
  );
  const header = new THREE.Mesh(new THREE.TubeGeometry(route, 40, 0.16, 8), k.mat("#1f221b"));
  header.castShadow = true;
  scene.add(header);
  const flare = new THREE.Group();
  const stack = k.tube(0.75, 7, k.mat("#aeb2a4", { metalness: 0.5, roughness: 0.35 }), "y", 18);
  stack.position.y = 3.5;
  const collar = k.tube(0.92, 0.9, k.mat("#6d7067", { metalness: 0.5 }), "y", 18);
  collar.position.y = 6.8;
  const flame = new THREE.Mesh(
    new THREE.ConeGeometry(0.62, 3.6, 14, 6, true).translate(0, 1.8, 0),
    new THREE.ShaderMaterial({
      transparent: true,
      depthWrite: false,
      side: THREE.DoubleSide,
      blending: THREE.AdditiveBlending,
      uniforms: { t: { value: 0 } },
      vertexShader: `uniform float t; varying float h; void main(){ h = position.y / 3.6; vec3 p = position; float w = h * h;
p.x += (sin(t * 9.0 + h * 7.0) * 0.32 + sin(t * 5.3) * 0.22) * w; p.z += cos(t * 7.4 + h * 6.0) * 0.26 * w; p.y *= 0.9 + 0.12 * sin(t * 11.0);
gl_Position = projectionMatrix * modelViewMatrix * vec4(p, 1.0); }`,
      fragmentShader: `varying float h; void main(){ vec3 c = mix(vec3(0.35, 0.55, 1.0), vec3(1.0, 0.62, 0.2), smoothstep(0.0, 0.3, h)); gl_FragColor = vec4(c, (1.0 - h) * 0.75); }`,
    }),
  );
  flame.position.y = 7.1;
  const glow = new THREE.PointLight("#ff9a3c", 90, 34, 1.9);
  glow.position.y = 9;
  flare.add(stack, collar, flame, glow);
  flare.position.set(-57, 0, 8);
  scene.add(flare);

  /* ---------- The working face ---------- */
  const scraps = new THREE.InstancedMesh(new THREE.BoxGeometry(1, 1, 1), new THREE.MeshStandardMaterial({ roughness: 0.9 }), 1300);
  const m = new THREE.Matrix4();
  const quat = new THREE.Quaternion();
  const euler = new THREE.Euler();
  for (let i = 0; i < 1300; i++) {
    const x = mix(-10.5, 10, roll() ** 0.85);
    const z = mix(BACK + 14, FRONT - 0.3, roll());
    const s = 0.16 + roll() ** 3 * 0.75;
    euler.set(roll() * 3, roll() * 3, roll() * 3);
    m.compose(new THREE.Vector3(x, today(x, z) + s * 0.2, z), quat.setFromEuler(euler), new THREE.Vector3(s * (1 + roll()), s * 0.5, s));
    scraps.setMatrixAt(i, m);
    scraps.setColorAt(i, new THREE.Color(roll() < 0.3 ? LITTER[Math.floor(roll() * LITTER.length)]! : WASTE[Math.floor(roll() * WASTE.length)]!));
  }
  scraps.castShadow = scraps.receiveShadow = true;
  scene.add(scraps);

  const roller = compactor(k);
  scene.add(roller.group);
  const trucks = ["#d4f53c", "#e8ebe0", "#59b7a4"].map((c) => truck(k, c));
  for (const t of trucks) scene.add(t.group);
  // Up the finished side to the crest, where they tip over the face.
  const road = new THREE.CatmullRomCurve3(
    [
      [-61, 17],
      [-50, 16],
      [-38, 12],
      [-27, 11],
      [-17, 13],
      [-13.4, 13.5],
    ].map(([x, z]) => new THREE.Vector3(x!, Math.max(0, today(x!, z!)), z!)),
  );
  const strip = sheet(90, 3, 0, 1, -1.7, 1.7, () => 0);
  {
    const p = strip.getAttribute("position") as THREE.BufferAttribute;
    for (let i = 0; i < p.count; i++) {
      const at = road.getPoint(p.getX(i));
      const z = at.z + p.getZ(i);
      p.setXYZ(i, at.x, Math.max(0, today(at.x, z)) + 0.09, z);
    }
    strip.computeVertexNormals();
  }
  const lane = new THREE.Mesh(strip, new THREE.MeshStandardMaterial({ color: "#a08a66", roughness: 1 }));
  lane.receiveShadow = true;
  scene.add(lane);

  /* ---------- The scale house ---------- */
  const house = new THREE.Group();
  house.add(k.box(3.4, 2.6, 3.4, k.mat("#d7dacb"), 0, 1.3, -4.6), k.box(4, 0.28, 4, k.mat("#3c4034"), 0, 2.72, -4.6));
  house.add(k.box(2.2, 0.95, 0.1, k.mat("#ffe9b0", { emissive: "#ffd98a", emissiveIntensity: 1.5 }), 0, 1.65, -2.87));
  house.add(k.box(9.4, 0.36, 2.7, k.mat("#7d8176", { metalness: 0.4 }), 0, 0.18, 0));
  const parked = truck(k, "#e08a3c");
  parked.group.position.set(-0.2, 0.36, 0);
  house.add(parked.group);
  house.position.set(55.8, 0, 13);
  house.rotation.y = Math.PI / 2;
  scene.add(house);

  /* ---------- The permitted outline ---------- */
  const open = (x: number, z: number) => final(x, z) > today(x, z) + 0.35;
  const glass = new THREE.Mesh(
    sheet(110, 50, -10, EDGE, BACK, FRONT, final, open),
    new THREE.ShaderMaterial({
      transparent: true,
      depthWrite: false,
      side: THREE.DoubleSide,
      vertexShader: `varying vec3 w; varying vec3 n; varying vec3 v; void main(){ w = position; n = normalMatrix * normal; vec4 p = modelViewMatrix * vec4(position, 1.0); v = -p.xyz; gl_Position = projectionMatrix * p; }`,
      fragmentShader: `varying vec3 w; varying vec3 n; varying vec3 v;
float rule(float c){ float f = abs(fract(c - 0.5) - 0.5) / fwidth(c); return 1.0 - min(f, 1.0); }
void main(){ float edge = pow(1.0 - abs(dot(normalize(n), normalize(v))), 2.0); float grid = max(rule(w.x / 5.0), rule(w.z / 5.0));
gl_FragColor = vec4(vec3(0.86, 0.96, 0.62), 0.035 + 0.13 * edge + 0.15 * grid); }`,
    }),
  );
  glass.renderOrder = 5;
  scene.add(glass);
  const trace: THREE.Vector3[] = [];
  for (let x = -8.6; x <= EDGE; x += 0.6) trace.push(new THREE.Vector3(x, final(x, FRONT) + 0.02, FRONT + 0.1));
  const outline = new THREE.Mesh(
    new THREE.TubeGeometry(new THREE.CatmullRomCurve3(trace), 200, 0.13, 6),
    new THREE.MeshBasicMaterial({ color: "#e9ffb0", toneMapped: false }),
  );
  outline.renderOrder = 7;
  scene.add(outline);

  /* ---------- The offer ---------- */
  const tint = { value: new THREE.Color("#d4f53c") };
  const uniforms = { tint, level: { value: FLOOR }, t: { value: 0 }, up: { value: 0 } };
  const solid = (flat: boolean) =>
    new THREE.ShaderMaterial({
      transparent: true,
      depthWrite: false,
      side: THREE.DoubleSide,
      uniforms,
      defines: flat ? { FLAT: "" } : {},
      vertexShader: `varying vec3 w; void main(){ w = position; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`,
      fragmentShader: `uniform vec3 tint; uniform float level; uniform float t; varying vec3 w;
float rule(float c){ float f = abs(fract(c - 0.5) - 0.5) / fwidth(c); return 1.0 - min(f, 1.0); }
void main(){
  float sweep = smoothstep(0.0, 1.0, 1.0 - abs(w.x - mix(-20.0, 90.0, fract(t * 0.09))) / 13.0);
#ifdef FLAT
  float a = 0.4 + 0.22 * max(rule(w.x / 5.0), rule(w.z / 5.0)) + 0.18 * sweep;
  gl_FragColor = vec4(tint * (0.82 + 0.35 * sweep), a);
#else
  float seam = rule((w.y - ${FLOOR.toFixed(1)}) / ${LIFT.toFixed(1)});
  float rise = smoothstep(${FLOOR.toFixed(1)} - 1.0, level, w.y);
  float lip = smoothstep(level - 0.55, level, w.y);
  gl_FragColor = vec4(tint * (0.5 + 0.42 * rise + 0.3 * sweep) + vec3(0.35) * lip, 0.74 + 0.2 * seam + 0.1 * lip);
#endif
  #include <colorspace_fragment>
}`,
    });
  const front = new THREE.Mesh(new THREE.BufferGeometry(), solid(false));
  const lid = new THREE.Mesh(new THREE.BufferGeometry(), solid(true));
  lid.renderOrder = 3;
  front.renderOrder = 4;
  scene.add(lid, front);
  const shelf = (x: number, z: number, level: number) => clamp(level, today(x, z), final(x, z));
  /** The room under a level, as a share of all the room there is. */
  const room = (() => {
    const cells: [number, number][] = [];
    for (let z = BACK + 0.5; z < FRONT; z += 1.5) for (let x = -9; x < EDGE; x += 0.75) if (open(x, z)) cells.push([today(x, z), final(x, z)]);
    const upTo = (level: number) => cells.reduce((s, [a, b]) => s + clamp(level, a, b) - a, 0);
    const all = upTo(99);
    return (level: number) => upTo(level) / all;
  })();
  const levelFor = (share: number) => {
    let lo = FLOOR - 1;
    let hi = CREST + 3;
    for (let i = 0; i < 22; i++) {
      const mid = (lo + hi) / 2;
      if (room(mid) < share) lo = mid;
      else hi = mid;
    }
    return (lo + hi) / 2;
  };
  const points = { offer: new THREE.Vector3(), outline: new THREE.Vector3(17, final(17, -6), -6), face: new THREE.Vector3(-4, today(-4, FRONT), FRONT), gas: new THREE.Vector3(-26.5, today(-26.5, FRONT) + 1.8, FRONT) };
  let level = FLOOR;
  let want = FLOOR;
  let drawn = Number.NaN;
  const colour = new THREE.Color("#d4f53c");
  const build = () => {
    if (Math.abs(level - drawn) < 0.004) return;
    drawn = level;
    uniforms.level.value = level;
    front.geometry.dispose();
    lid.geometry.dispose();
    front.geometry = band(150, -9, EDGE - 0.2, (x) => today(x, FRONT), (x) => shelf(x, FRONT, level), FRONT + 0.02);
    lid.geometry = sheet(88, 44, -9, EDGE, BACK, FRONT, (x, z) => shelf(x, z, level), (x, z) => shelf(x, z, level) > today(x, z) + 0.05);
    points.offer.set(24, mix(FLOOR, Math.min(level, final(24, FRONT)), 0.62), FRONT);
  };

  /* ---------- Gulls ---------- */
  const feather = new THREE.MeshBasicMaterial({ color: "#eef1e4", side: THREE.DoubleSide });
  const gulls = Array.from({ length: 11 }, (_, i) => {
    const g = new THREE.Group();
    const wings = [1, -1].map((s) => {
      const shape = new THREE.BufferGeometry();
      shape.setAttribute("position", new THREE.Float32BufferAttribute([0.3, 0, 0, -0.36, 0, 0, -0.18, 0, s * 1.4], 3));
      const w = new THREE.Mesh(shape, feather);
      g.add(w);
      return w;
    });
    scene.add(g);
    return { g, wings, r: 5 + roll() * 13, y: CREST + 5 + roll() * 9, speed: (0.24 + roll() * 0.2) * (i % 3 ? 1 : -1), phase: roll() * 7, flap: 6 + roll() * 3 };
  });

  /* ---------- Motion ---------- */
  const ahead = new THREE.Vector3();
  const here = new THREE.Vector3();
  const drive = (t: ReturnType<typeof truck>, u: number) => {
    const climb = 0.4;
    const leave = 0.6;
    const s = u < climb ? u / climb : u < leave ? 1 : 1 - (u - leave) / (1 - leave);
    const back = u >= leave;
    road.getPointAt(clamp(s, 0, 1), here);
    road.getPointAt(clamp(s - 0.012, 0, 1), ahead);
    // Direction of travel towards the crest; a truck leaving faces the other way, on the far lane.
    const dx = here.x - ahead.x || 1;
    const dz = here.z - ahead.z;
    const yaw = Math.atan2(-dz, dx);
    const pause = clamp((u - climb) / (leave - climb), 0, 1);
    const spin = u < climb ? 0 : back ? Math.PI : Math.PI * smooth(pause * 4);
    const lane = u < climb ? 0.75 : back ? -0.75 : mix(0.75, -0.75, smooth(pause * 4));
    const z = here.z + lane;
    const y = (x: number) => Math.max(0, today(x, z));
    t.group.position.set(here.x, (y(here.x - 2) + y(here.x + 2)) / 2 + 0.1, z);
    const pitch = Math.atan2(y(here.x + 2) - y(here.x - 2), 4);
    t.group.scale.setScalar(1.25);
    t.group.rotation.set(0, yaw + spin, Math.cos(spin) * pitch, "YXZ");
    t.bed.rotation.z = pause > 0.3 && pause < 0.95 ? Math.sin(((pause - 0.3) / 0.65) * Math.PI) * 0.82 : 0;
  };
  const tick = (dt: number, t: number) => {
    if (dt) {
      level += (want - level) * (1 - Math.exp(-dt * 4.2));
      tint.value.lerp(colour, 1 - Math.exp(-dt * 6));
    }
    if (Math.abs(want - level) < 0.006) level = want;
    build();
    uniforms.t.value = t;
    (flame.material as THREE.ShaderMaterial).uniforms.t!.value = t;
    glow.intensity = 82 + Math.sin(t * 13) * 9 + Math.sin(t * 7.1) * 8;
    trucks.forEach((x, i) => drive(x, (t / 46 + i / trucks.length + 0.17) % 1));
    // Back and forth across the top of the face.
    const sweep = Math.sin(t * 0.21) * 9 - 6;
    const cx = -8.6;
    roller.group.position.set(cx, today(cx, sweep) - 0.12, sweep);
    roller.group.rotation.y = Math.cos(t * 0.21) > 0 ? -Math.PI / 2 : Math.PI / 2;
    for (const w of roller.wheels) w.rotation.z = -Math.abs(sweep) - t * 0.9;
    for (const b of gulls) {
      const a = b.phase + t * b.speed;
      b.g.position.set(2 + Math.cos(a) * b.r * 1.5, b.y + Math.sin(a * 2.3) * 1.3, -2 + Math.sin(a) * b.r);
      b.g.rotation.y = -a - (b.speed > 0 ? Math.PI / 2 : -Math.PI / 2);
      const lift = Math.sin(t * b.flap + b.phase) * 0.5 * (0.4 + 0.6 * Math.max(0, Math.sin(t * 0.7 + b.phase)));
      b.wings[0]!.rotation.x = -lift - 0.16;
      b.wings[1]!.rotation.x = lift + 0.16;
    }
  };
  return {
    scene,
    points,
    offer(share, c, at = false) {
      want = levelFor(clamp(share, 0.004, 1));
      colour.set(c);
      if (at) {
        level = want;
        tint.value.copy(colour);
      }
    },
    tick,
  };
}
