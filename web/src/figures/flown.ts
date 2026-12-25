/**
 * One landfill as two USGS lidar surveys saw it. The ground slides from the first to the second, coloured by how far
 * it rose or sank; the visitor's box measures the volume between them.
 */
import * as THREE from "three";
import { load } from "../client/engine";
import { heightAt, makeGround, putCredit, type Land } from "../models/ground";
import { CLEAR } from "../models/light";
import { restore, SURVEY, SURVEYED, unpack, type Flown } from "../twin";
import { $, $$, clamp, fit, fmt, mix, player, reduced, smooth, took } from "./lib";
import { finer, stage } from "./stage";

const SPAN = 100;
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
/** What the engine's timing says the scene has run, before the time it took (stages.ts builds the page with it). */
export const worked = (cells: number) => `${fmt(cells)} cells compared`;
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
    $(root, "[data-ms]").textContent = `${worked(r.cells)} in ${took(ms)}`;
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
  const narrow = matchMedia("(max-width: 999px)").matches;
  const st = stage(root, {
    fov: 27,
    sway: 8,
    // A clear autumn afternoon, when both surveys were flown and the photograph was taken.
    weather: { ...CLEAR, azimuth: 236, elevation: 36, exposure: 0.92 },
    shadows: true,
    shadowMap: narrow ? 2048 : 4096,
    view: (aspect, width) =>
      width >= 1000
        ? { az: -32, el: 35, back: 226 / clamp(aspect / 1.6, 0.8, 1.2), target: [0, 0, 0], shift: [0.02, -0.03] }
        : { az: -30, el: 40, back: 258 / clamp(aspect, 0.72, 1.4), target: [0, 0, 0] },
    tick: (dt) => {
      settle(dt);
      if (change.on) change.step(dt);
    },
    tired: () => {
      change.pauseAutoplay();
      rest();
    },
  });
  let shape = () => {};
  let settle = (_dt: number) => {};
  let rest = () => {};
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
    const { scene, renderer } = st;
    renderer.shadowMap.autoUpdate = false;
    /** How far the ground moved between the flights, in metres. */
    const moved = { value: new THREE.DataTexture(new Float32Array(1), 1, 1, THREE.RedFormat, THREE.FloatType) };
    const look = { uChange: moved, uChanged: { value: 1 }, uMix: { value: 0 }, uBox: { value: new THREE.Vector4() } };
    const ground = makeGround({
      renderer,
      span: SPAN,
      most: narrow ? 12_000 : 30_000,
      coarse: narrow,
      depth: 48,
      overlay: {
        uniforms: look,
        glsl: `uniform highp sampler2D uChange; uniform float uChanged; uniform float uMix; uniform vec4 uBox;
float gChange(ivec2 p){ return texelFetch(uChange, clamp(p, ivec2(0), ivec2(int(uChanged) - 1)), 0).r; }
vec3 gOver(vec3 c, vec2 map, vec3 at){
  vec2 p = map * (uChanged - 1.), f = fract(p); ivec2 i = ivec2(floor(p));
  float m = mix(mix(gChange(i), gChange(i + ivec2(1,0)), f.x), mix(gChange(i + ivec2(0,1)), gChange(i + ivec2(1,1)), f.x), f.y);
  /* Under half a metre is within what two flights disagree by, and stays plain ground. */
  float far = clamp((abs(m) - .5) / 14., 0., 1.);
  float on = smoothstep(.5, 1.3, abs(m)) * uMix;
  vec3 tint = m > 0. ? mix(vec3(.86,.31,.035), vec3(1.,.74,.2), sqrt(far)) : mix(vec3(.05,.3,.62), vec3(.12,.62,1.), sqrt(far));
  /* The photograph's light and dark stay in the colour, so the ground can still be read through it. */
  float grey = dot(c, vec3(.3,.55,.15));
  c = mix(c, tint * (.3 + 1.7 * grey), on * (.7 + .22 * sqrt(far)));
  /* A line for each five metres gained or lost. */
  float line = abs(fract(m / 5. - .5) - .5) * 5. / max(fwidth(m), 1e-4);
  c = mix(c, tint * .24, (1. - smoothstep(.3, 1.4, line)) * on * step(2.5, abs(m)) * .7);
  vec2 lo = smoothstep(uBox.xy - .0015, uBox.xy + .0015, map), hi = 1. - smoothstep(uBox.zw - .0015, uBox.zw + .0015, map);
  return c * mix(.42, 1., lo.x * lo.y * hi.x * hi.y);
}`,
      },
    });
    scene.add(ground.group);
    const y = ground.high;
    let delta: Land = { side: size, across: metresAcross, z: new Float32Array(size * size) };
    let sparse = false;
    /** A tree on ground that rose or sank can't have stood there through both flights. */
    const stand = () =>
      ground.thin((x, z) => Math.abs(heightAt(delta, x, z)) < 1.2 && (!sparse || Math.abs(Math.sin(x * 12.9 + z * 78.2) * 43758.5) % 1 > 0.55));
    /** Two surveys in metres, drawn as steep as they are. */
    const lay = (before: ArrayLike<number>, after: ArrayLike<number>, side: number) => {
      let low = Infinity;
      for (const z of [before, after]) for (let i = 0; i < z.length; i++) low = Math.min(low, z[i]!);
      const [from, to] = [before, after].map((z) => Float32Array.from(z, (v) => v - low)) as [Float32Array, Float32Array];
      ground.set({ side, across: metresAcross, z: from }, d.state, to);
      delta = { side, across: metresAcross, z: to.map((v, i) => v - from[i]!) };
      moved.value.dispose();
      moved.value = new THREE.DataTexture(delta.z as Float32Array<ArrayBuffer>, side, side, THREE.RedFormat, THREE.FloatType);
      moved.value.needsUpdate = true;
      look.uChanged.value = side;
      stand();
    };
    // The cells being measured, until the surveys behind them and the photograph arrive.
    const [za, zb] = [a, b].map((s) => finer(s.map((v) => v / 1000), size, 3)) as [ReturnType<typeof finer>, ReturnType<typeof finer>];
    lay(za.z, zb.z, za.side);
    const base = document.querySelector<HTMLMetaElement>('meta[name="fwaste-aerial"]')?.content;
    const there = st.wait();
    if (!base) there();
    else {
      const survey = async (name: string) => {
        const r = await fetch(`${base}flown-${name}.ground`);
        if (!r.ok) throw Error(`${r.status}`);
        return restore(unpack(new Uint8Array(await r.arrayBuffer())), SURVEY).map((v) => v / 10);
      };
      void Promise.all([survey("before"), survey("after")])
        .then(async ([before, after]) => {
          lay(before, after, SURVEY);
          shape();
          st.poke();
          const wood = await ground.dress(`${base}flown.webp`, d.state, SURVEYED, { autumn: true, trees: `${base}flown.trees` });
          if (!wood) return;
          // Into the room the page was built with (stages.ts), which holds the credit's place in the line until now.
          putCredit(root.querySelector("[data-site] .held"), wood);
          // A scene at rest draws no frames for it to fade in over.
          if (!st.running) ground.step(1);
          renderer.shadowMap.needsUpdate = true;
          st.poke();
          root.dataset.dressed = d.id;
        })
        .catch(() => {})
        .finally(() => {
          // A credit that never came keeps no room.
          putCredit(root.querySelector("[data-site] .held"), false);
          there();
        });
    }
    settle = ground.step;
    rest = () => {
      sparse = true;
      stand();
    };
    // The box is seen through the trees too, only fainter.
    const line = new THREE.BufferGeometry();
    const frame = new THREE.LineLoop(line, new THREE.LineBasicMaterial({ color: "#fff" }));
    const behind = new THREE.LineLoop(line, new THREE.LineBasicMaterial({ color: "#fff", transparent: true, opacity: 0.45, depthTest: false }));
    for (const l of [frame, behind]) {
      l.frustumCulled = false;
      l.renderOrder = 6;
      scene.add(l);
    }
    const knobs = [0, 1, 2, 3].map(() => {
      const k = new THREE.Mesh(new THREE.SphereGeometry(1.05, 24, 16), new THREE.MeshBasicMaterial({ color: "#fff", depthTest: false, transparent: true }));
      k.renderOrder = 7;
      scene.add(k);
      return k;
    });
    const tip = st.pin("offer", "<b></b><i>highest gain in the box</i>");
    const at = (i: number) => (i / (size - 1) - 0.5) * SPAN;
    const outline = () => {
      const { x0, y0, x1, y1 } = box;
      const c = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]] as const;
      const pts: THREE.Vector3[] = [];
      c.forEach(([x, z], i) => {
        const [x2, z2] = c[(i + 1) % 4]!;
        for (let k = 0; k < 40; k++) {
          const [px, pz] = [at(mix(x, x2, k / 40)), at(mix(z, z2, k / 40))];
          pts.push(new THREE.Vector3(px, y(px, pz) + 0.35, pz));
        }
        knobs[i]!.position.set(at(x), y(at(x), at(z)) + 0.5, at(z));
      });
      line.setFromPoints(pts);
      look.uBox.value.set(x0 / (size - 1), y0 / (size - 1), x1 / (size - 1), y1 / (size - 1));
      let best = 0;
      let where = [x0, y0];
      for (let j = y0; j <= y1; j++)
        for (let i = x0; i <= x1; i++) {
          const m = b[j * size + i]! - a[j * size + i]!;
          if (m > best) [best, where] = [m, [i, j]];
        }
      const [px, pz] = [at(where[0]!), at(where[1]!)];
      tip.at.set(px, y(px, pz) + 0.3, pz);
      $(tip.el, "b").textContent = `+${fmt((best / 1000) * smooth(mixAt), 1)} m`;
      tip.show = mixAt > 0.15 && best > 500;
    };
    shape = () => {
      const t = smooth(mixAt);
      look.uMix.value = t;
      ground.morph(t);
      renderer.shadowMap.needsUpdate = true;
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
      const p = ground.hit(st.ray(event).ray);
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
  await st?.ready();
}
