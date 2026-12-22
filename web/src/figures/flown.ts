/**
 * One landfill as two USGS lidar surveys saw it. The ground slides from the first to the second, coloured by how far
 * it rose or sank; the visitor's box measures the volume between them.
 */
import * as THREE from "three";
import { load } from "../client/engine";
import type { Flown } from "../twin";
import { $, $$, clamp, fit, fmt, mix, player, reduced, smooth, took } from "./lib";
import { block, daylight, finer, sample, stage } from "./stage";

const SPAN = 100;
const FINE = 2;
interface Measured {
  cells: number;
  rise_m3: number;
  fall_m3: number;
  net_m3: number;
  top_mm: number;
}
interface Box {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}
/** Measuring boxes to start from, as shares of the square: west, north, east, south. */
export const BOXES = { "The whole square": "0,0,1,1", "The landfill": "0.18,0.2,0.82,0.82", "The middle": "0.3,0.3,0.6,0.6" };
export const cells = (size: number, share: string): Box => {
  const [x0, y0, x1, y1] = share.split(",").map((v) => Math.round(Number(v) * (size - 1))) as [number, number, number, number];
  return { x0, y0, x1, y1 };
};
/** What a measurement says, in the words beside it. */
export const verdict = (r: Measured, box: Box, step: number) => ({
  word: `${r.net_m3 < -0.5 ? "−" : "+"}${fmt(Math.abs(r.net_m3))} m³`,
  why: `Net change inside the box, ${fmt((box.x1 - box.x0 + 1) * step)} by ${fmt((box.y1 - box.y0 + 1) * step)} m.`,
  rise: `${fmt(r.rise_m3)} m³`,
  fall: `${fmt(r.fall_m3)} m³`,
  top: `${fmt(r.top_mm / 1000, 1)} m`,
});

export default async function (root: HTMLElement) {
  const url = document.querySelector<HTMLMetaElement>('meta[name="fwaste-flown"]')!.content;
  const [engine, d] = await Promise.all([load(), fetch(url).then((r) => (r.ok ? (r.json() as Promise<Flown>) : Promise.reject(Error(`${url}: ${r.status}`))))]);
  const { size } = d;
  const metresAcross = (size - 1) * d.step;
  // Cells one survey missed take the other's height, so that nothing there seems to move.
  const [a, b] = [0, 1].map((k) => d.mm[k as 0 | 1].map((v, i) => (v < 0 ? Math.max(0, d.mm[(1 - k) as 0 | 1][i]!) : v))) as [number[], number[]];
  let box = cells(size, BOXES["The landfill"]);
  let mixAt = reduced ? 1 : 0;
  let hold = 0.8;
  let way = 1;

  /* ---------- The section ---------- */
  const strip = $<HTMLCanvasElement>(root, "[data-strip] canvas");
  let [sw, sh, sr] = [0, 0, 1];
  const section = () => {
    if (!sw) return;
    const g = strip.getContext("2d")!;
    g.setTransform(sr, 0, 0, sr, 0, 0);
    g.clearRect(0, 0, sw, sh);
    const row = Math.round((box.y0 + box.y1) / 2);
    const [before, after] = [a, b].map((s) => s.slice(row * size, row * size + size)) as [number[], number[]];
    const lo = Math.min(...before, ...after);
    const hi = Math.max(...before, ...after);
    const foot = sh - 4;
    const x = (i: number) => (i / (size - 1)) * sw;
    const y = (v: number) => foot - 4 - ((v - lo) / Math.max(1, hi - lo)) * (foot - 14);
    g.fillStyle = "rgb(255 255 255 / .07)";
    g.fillRect(x(box.x0), 0, x(box.x1) - x(box.x0), foot);
    g.beginPath();
    before.forEach((v, i) => g.lineTo(x(i), y(v)));
    g.lineTo(sw, foot);
    g.lineTo(0, foot);
    g.fillStyle = "rgb(150 120 80 / .5)";
    g.fill();
    for (let i = 0; i < size - 1; i++) {
      const up = after[i]! + after[i + 1]! > before[i]! + before[i + 1]!;
      g.beginPath();
      g.moveTo(x(i), y(before[i]!));
      g.lineTo(x(i + 1), y(before[i + 1]!));
      g.lineTo(x(i + 1), y(mix(before[i + 1]!, after[i + 1]!, smooth(mixAt))));
      g.lineTo(x(i), y(mix(before[i]!, after[i]!, smooth(mixAt))));
      g.fillStyle = up ? "#ffb454" : "#6cc8f7";
      g.fill();
    }
    g.lineWidth = 1.4;
    g.strokeStyle = "rgb(255 255 255 / .85)";
    g.beginPath();
    before.forEach((v, i) => g.lineTo(x(i), y(v)));
    g.stroke();
  };
  fit(strip, (w, h, r) => {
    [sw, sh, sr] = [w, h, r];
    section();
  });

  /* ---------- Measuring ---------- */
  const put = (name: string, text: string) => ($(root, `[data-n="${name}"]`).textContent = text);
  const measure = () => {
    const from = performance.now();
    const r = engine.twin<Measured>("surveys", { size, before: d.mm[0], after: d.mm[1], ...box });
    const ms = performance.now() - from;
    const v = verdict(r, box, d.step);
    $(root, "[data-word]").textContent = v.word;
    $(root, "[data-why]").textContent = v.why;
    for (const name of ["rise", "fall", "top"] as const) put(name, v[name]);
    $(root, "[data-ms]").textContent = `${fmt(r.cells)} cells compared in ${took(ms)}`;
    section();
    st?.poke();
  };

  /** Marks the box in use. One pulled out of shape by hand is none of them. */
  const press = (preset?: Element) => {
    for (const b of $$(root, "[data-box]")) b.setAttribute("aria-pressed", String(b === preset));
  };

  const slider = $<HTMLInputElement>(root, "[data-morph]");
  const say = () => {
    slider.value = String(mixAt);
    slider.style.setProperty("--p", `${mixAt * 100}%`);
    slider.setAttribute("aria-valuetext", mixAt < 0.02 ? "First survey" : mixAt > 0.98 ? "Second survey" : `${fmt(mixAt * 100)}% of the way to the second survey`);
  };
  slider.addEventListener("input", () => {
    change.play(false);
    mixAt = Number(slider.value);
    say();
    section();
    shape();
    st?.poke();
  });

  /* ---------- The scene ---------- */
  const st = stage(root, {
    fov: 27,
    sway: 8,
    shadows: true,
    exposure: 1.15,
    view: (aspect, width) =>
      width >= 1000
        ? { az: -32, el: 35, back: 226 / clamp(aspect / 1.6, 0.8, 1.2), target: [0, 0, 0], shift: [0.02, -0.03] }
        : { az: -30, el: 40, back: 258 / clamp(aspect, 0.72, 1.4), target: [0, 0, 0] },
    tick: (dt) => change.on && change.step(dt),
    tired: () => change.play(false),
  });
  let shape = () => {};
  const step = (dt: number) => {
    hold -= dt;
    if (hold > 0) return;
    mixAt = clamp(mixAt + (dt / 3.2) * way, 0, 1);
    if (mixAt === 0 || mixAt === 1) {
      way = -way;
      hold = mixAt ? 3.4 : 1;
    }
    say();
    section();
    shape();
  };
  const change = player(root, "the change", {
    step,
    rewind() {
      // From either survey, straight on towards the other.
      hold = 0;
      if (mixAt === 0 || mixAt === 1) way = mixAt ? -1 : 1;
    },
    scene: st,
  });

  if (st) {
    const { scene } = st;
    daylight(scene, { sun: [62, 58, 46], power: 2.9, sky: "#b8cfe4", earth: "#2a2213", fill: 0.85, reach: 80 });
    const metre = SPAN / metresAcross;
    const all = Math.max(...a, ...b) / 1000;
    const scale = metre * clamp(17 / (all * metre), 1, 3);
    const [za, zb] = [a, b].map((s) => finer(s, size, FINE)) as [ReturnType<typeof finer>, ReturnType<typeof finer>];
    const side = za.side;
    const ground = block(side, SPAN);
    const y = za.z.map(() => 0);
    const moved = new THREE.DataTexture(new Uint8Array(size * size * 4), size, size);
    moved.magFilter = moved.minFilter = THREE.LinearFilter;
    {
      const pic = moved.image.data as Uint8Array;
      for (let i = 0; i < size * size; i++) {
        const m = (b[i]! - a[i]!) / 1000;
        // Under half a metre is within what two flights disagree by, and stays plain ground.
        const t = clamp((Math.abs(m) - 0.5) / 12, 0, 1);
        pic.set([m > 0 ? 255 : 0, Math.round(255 * Math.sqrt(t)), 0, 255], i * 4);
      }
      moved.needsUpdate = true;
    }
    const look = { uChange: { value: moved }, uMix: { value: 0 }, uBox: { value: new THREE.Vector4() }, uStep: { value: 5 * scale } };
    const soil = new THREE.MeshStandardMaterial({ roughness: 0.94 });
    soil.onBeforeCompile = (s) => {
      Object.assign(s.uniforms, look);
      s.vertexShader = s.vertexShader.replace("#include <common>", "#include <common>\nvarying vec3 vAt; varying vec2 vMap;").replace("#include <begin_vertex>", "#include <begin_vertex>\nvAt = position; vMap = uv;");
      s.fragmentShader = s.fragmentShader
        .replace(
          "#include <common>",
          `#include <common>
varying vec3 vAt; varying vec2 vMap; uniform sampler2D uChange; uniform float uMix; uniform vec4 uBox; uniform float uStep;
float hash(vec2 p){return fract(sin(dot(p,vec2(41.3,289.1)))*43758.5453);}
float noise(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+vec2(1,1)),f.x),f.y);}`,
        )
        .replace(
          "#include <color_fragment>",
          `#include <color_fragment>
float n = noise(vAt.xz*.6)*.6 + noise(vAt.xz*2.3)*.4;
vec3 c = mix(vec3(.17,.20,.11), vec3(.37,.35,.23), n);
float line = abs(fract(vAt.y/uStep - .5) - .5)*uStep/max(fwidth(vAt.y), 1e-4);
c = mix(c, vec3(.85,.88,.66), (1.-smoothstep(0.,1.2,line))*.22);
vec4 h = texture2D(uChange, vMap);
vec3 up = mix(vec3(.95,.55,.12), vec3(1.,.86,.42), h.g), down = vec3(.12,.52,.86);
c = mix(c, mix(down, up, step(.5, h.r)), h.g*uMix*.88);
vec2 lo = smoothstep(uBox.xy - .002, uBox.xy + .002, vMap), hi = 1. - smoothstep(uBox.zw - .002, uBox.zw + .002, vMap);
c *= mix(.55, 1., lo.x*lo.y*hi.x*hi.y);
diffuseColor.rgb = c;`,
        );
    };
    const top = new THREE.Mesh(ground.top, soil);
    top.castShadow = top.receiveShadow = true;
    scene.add(top, new THREE.Mesh(ground.wall, new THREE.MeshStandardMaterial({ color: "#4a3a24", roughness: 1 })));
    const frame = new THREE.LineLoop(new THREE.BufferGeometry(), new THREE.LineBasicMaterial({ color: "#fff" }));
    scene.add(frame);
    const knobs = [0, 1, 2, 3].map(() => {
      const k = new THREE.Mesh(new THREE.SphereGeometry(1.15, 20, 14), new THREE.MeshBasicMaterial({ color: "#fff" }));
      scene.add(k);
      return k;
    });
    const tip = st.pin("offer", "<b></b><i>highest gain in the box</i>");
    const at = (i: number) => (i / (size - 1) - 0.5) * SPAN;
    const high = (x: number, z: number) => sample(y, side, (x / SPAN + 0.5) * (side - 1), (z / SPAN + 0.5) * (side - 1));
    const outline = () => {
      const { x0, y0, x1, y1 } = box;
      const c = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]] as const;
      const pts: THREE.Vector3[] = [];
      c.forEach(([x, z], i) => {
        const [x2, z2] = c[(i + 1) % 4]!;
        for (let k = 0; k < 40; k++) {
          const [px, pz] = [at(mix(x, x2, k / 40)), at(mix(z, z2, k / 40))];
          pts.push(new THREE.Vector3(px, high(px, pz) + 0.35, pz));
        }
        knobs[i]!.position.set(at(x), high(at(x), at(z)) + 0.5, at(z));
      });
      frame.geometry.setFromPoints(pts);
      look.uBox.value.set(x0 / (size - 1), y0 / (size - 1), x1 / (size - 1), y1 / (size - 1));
      let best = 0;
      let where = [x0, y0];
      for (let j = y0; j <= y1; j++)
        for (let i = x0; i <= x1; i++) {
          const m = b[j * size + i]! - a[j * size + i]!;
          if (m > best) [best, where] = [m, [i, j]];
        }
      const [px, pz] = [at(where[0]!), at(where[1]!)];
      tip.at.set(px, high(px, pz) + 0.3, pz);
      $(tip.el, "b").textContent = `+${fmt((best / 1000) * smooth(mixAt), 1)} m`;
      tip.show = mixAt > 0.15 && best > 500;
    };
    shape = () => {
      const t = smooth(mixAt);
      look.uMix.value = t;
      for (let i = 0; i < y.length; i++) y[i] = (mix(za.z[i]!, zb.z[i]!, t) / 1000 - all / 2) * scale;
      ground.set(y, (-all / 2) * scale - 6);
      outline();
    };
    shape();

    let grip = -1;
    const near = (event: PointerEvent) => {
      const r = st.canvas.getBoundingClientRect();
      const v = new THREE.Vector3();
      let best = -1;
      let d2 = event.pointerType === "mouse" ? 26 : 40;
      knobs.forEach((k, i) => {
        v.copy(k.position).project(st.camera);
        const d = Math.hypot(((v.x + 1) / 2) * r.width - (event.clientX - r.left), ((1 - v.y) / 2) * r.height - (event.clientY - r.top));
        if (d < d2) [best, d2] = [i, d];
      });
      return best;
    };
    st.canvas.addEventListener(
      "pointerdown",
      (event) => {
        if (!event.isPrimary) return;
        grip = event.button ? -1 : near(event);
        if (grip < 0) return;
        st.hold = true;
        st.canvas.setPointerCapture(event.pointerId);
      },
      { capture: true },
    );
    st.canvas.addEventListener("touchmove", (event) => grip >= 0 && event.preventDefault(), { passive: false });
    let queued = 0;
    st.canvas.addEventListener("pointermove", (event) => {
      if (!event.isPrimary) return;
      if (grip < 0) {
        if (event.pointerType === "mouse" && !event.buttons) st.canvas.style.cursor = near(event) >= 0 ? "grab" : "";
        return;
      }
      const p = st.ray(event).intersectObject(top, false)[0]?.point;
      if (!p) return;
      const [i, j] = [p.x, p.z].map((v) => clamp(Math.round((v / SPAN + 0.5) * (size - 1)), 0, size - 1)) as [number, number];
      const left = grip === 0 || grip === 3;
      const upper = grip < 2;
      box = {
        x0: left ? Math.min(i, box.x1 - 4) : box.x0,
        x1: left ? box.x1 : Math.max(i, box.x0 + 4),
        y0: upper ? Math.min(j, box.y1 - 4) : box.y0,
        y1: upper ? box.y1 : Math.max(j, box.y0 + 4),
      };
      press();
      outline();
      queued ||= requestAnimationFrame(() => {
        queued = 0;
        measure();
      });
    });
    for (const over of ["pointerup", "pointercancel"] as const)
      st.canvas.addEventListener(over, (event) => {
        if (!event.isPrimary) return;
        grip = -1;
        st.hold = false;
      });
  }
  // The same box from the keyboard, or without a scene.
  $(root, "[data-boxes]").addEventListener("click", (event) => {
    const preset = (event.target as Element).closest<HTMLElement>("[data-box]");
    if (!preset) return;
    box = cells(size, preset.dataset.box!);
    press(preset);
    shape();
    measure();
  });
  say();
  measure();
  change.play(!reduced);
  await st?.first;
}
