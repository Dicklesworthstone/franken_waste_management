/**
 * The page's first picture: every municipal landfill whose EPA filings add up, standing on the map as a column of the
 * waste in it, from 1960 to the year each one runs out of the room it has filed for. The engine works out the closing
 * years; a drag on the timeline or a different growth rate moves all of them.
 */
import * as THREE from "three";
import { load } from "../client/engine";
import { choose, chosen, elsewhere, LEDGER, listen, national, picker, STATES } from "../client/sites";
import type { Engine } from "../engine";
import { project } from "../geo";
import { makeCountry, SUNWARD } from "../models/country";
import { START, type Row } from "../twin";
import { $, amount, clamp, fit, lastWaste, mix, player, range, reduced, smooth } from "./lib";
import { daylight, stage, tap } from "./stage";

const FROM = 1960;
const TO = 2070;
/** The last year any filing covers. */
const FILED = 2023;
/** The end of it, where the map stands for someone who has asked for less motion. */
export const LATEST = FILED + 0.999;
const LOW = new THREE.Color("#cdf23c");
const MID = new THREE.Color("#ffb142");
const FULL = new THREE.Color("#ff5a4d");
const SHUT = new THREE.Color("#5d6b62");
const tall = (t: number) => 0.12 + 18 * (t / 9e7) ** 0.7;

interface Column {
  row: Row;
  x: number;
  z: number;
  /** Tonnes in place at the end of each year from the first. */
  sum: number[];
  rate: number;
  last: number;
  closes: number | null;
}
/** A column for each landfill with a ledger. The others have no years of waste to stand on. */
export const columns = (rows: Row[]): Column[] =>
  rows.filter((row) => row[9] & LEDGER).map((row) => {
    const [x, z] = project(row[4], row[5], row[3]);
    let t = 0;
    const sum = row[10].map((v) => (t += v));
    return { row, x, z, sum, rate: row[7] ? row[10].at(-1)! : 0, last: lastWaste(row[6], row[10]), closes: null };
  });
/** Has the engine work out when each one is full, with its last filed rate growing by so many percent a year. */
export function closing(engine: Engine, sites: Column[], growth: number) {
  const r = engine.twin("fleet", { growth, to: TO + 30, sites: sites.map((s) => [s.row[6] + s.sum.length - 1, s.row[8], s.sum.at(-1)!, s.rate]) });
  sites.forEach((s, i) => (s.closes = r.closes[i]));
}
/** Tonnes in place at a moment, as a decimal year: 2023.5 is the middle of 2023. */
function placed(s: Column, t: number, growth: number) {
  const n = t - s.row[6];
  if (n <= 0) return 0;
  const i = Math.floor(n);
  if (i < s.sum.length) return mix(i ? s.sum[i - 1]! : 0, s.sum[i]!, n - i);
  const design = s.row[8];
  if (s.closes !== null && t >= s.closes) return design;
  const g = 1 + growth / 100;
  const m = n - s.sum.length;
  const more = growth ? (s.rate * g * (g ** m - 1)) / (g - 1) : s.rate * m;
  return Math.min(design, s.sum.at(-1)! + more);
}
/** Whether its filed waste is over. A landfill takes waste to the end of the last year it files any. */
const ended = (s: Column, t: number) => t >= s.last + 1;
/** Everything in place at a moment, and how many landfills are taking more. */
export function standing(sites: Column[], t: number, growth: number) {
  let mass = 0;
  let taking = 0;
  for (const s of sites) {
    const here = placed(s, t, growth);
    mass += here;
    if (here > 0 && (!ended(s, t) || (s.rate > 0 && !(s.closes !== null && t >= s.closes)))) taking++;
  }
  return { mass, taking };
}

export default async function (root: HTMLElement) {
  const [engine, a] = await Promise.all([load(), national()]);
  const sites = columns(a.sites);
  let growth = 0;
  closing(engine, sites, growth);

  /* ---------- The timeline ---------- */
  const strip = $<HTMLCanvasElement>(root, "[data-strip] canvas");
  const scrub = $<HTMLInputElement>(root, "[data-strip] input");
  const yearly = () => Array.from({ length: TO - FROM + 1 }, (_, i) => sites.reduce((n, s) => n + placed(s, FROM + i + 1, growth) - placed(s, FROM + i, growth), 0));
  let bars = yearly();
  const level = Math.max(...bars);
  let [sw, sh, sr] = [0, 0, 1];
  let at = reduced ? LATEST : 1984;
  const paintStrip = () => {
    const g = strip.getContext("2d")!;
    g.setTransform(sr, 0, 0, sr, 0, 0);
    g.clearRect(0, 0, sw, sh);
    const n = bars.length;
    const w = sw / n;
    const base = sh - 18;
    const top = Math.max(level, ...bars) * 1.12;
    for (let i = 0; i < n; i++) {
      const h = (bars[i]! / top) * (base - 6);
      const past = FROM + i <= FILED;
      const reached = FROM + i < at;
      g.fillStyle = past ? (reached ? "#d4f53c" : "rgb(212 245 60 / .26)") : reached ? "#ffb454" : "rgb(255 180 84 / .24)";
      g.fillRect(i * w + 0.5, base - h, Math.max(1, w - 1.5), h);
    }
    g.fillStyle = "rgb(255 255 255 / .62)";
    g.font = '500 11px "JetBrains Mono", monospace';
    g.textBaseline = "alphabetic";
    for (let y = FROM; y <= TO; y += sw < 520 ? 30 : 10) {
      const x = ((y - FROM) / n) * sw;
      g.textAlign = y === FROM ? "left" : y === TO ? "right" : "center";
      g.fillText(String(y), y === TO ? sw : x, sh - 3);
    }
    const x = ((at - FROM) / n) * sw;
    g.fillStyle = "#fff";
    g.fillRect(x - 1, 2, 2, base - 2);
    g.beginPath();
    g.arc(x, 6, 5, 0, 7);
    g.fill();
  };
  fit(strip, (w, h, r) => {
    [sw, sh, sr] = [w, h, r];
    paintStrip();
  });

  /* ---------- What the moment says ---------- */
  const say = { year: $(root, "[data-year]"), mass: $(root, "[data-mass]"), room: $(root, "[data-room]"), kind: $(root, "[data-when]") };
  const tell = () => {
    const y = Math.min(TO, Math.floor(at));
    const { mass, taking } = standing(sites, at, growth);
    say.year.textContent = String(y);
    say.mass.textContent = amount(mass);
    say.room.textContent = String(taking);
    say.kind.textContent = y <= FILED ? "from EPA filings" : "simulated";
    scrub.value = String(at);
    scrub.setAttribute("aria-valuetext", `${y}: ${amount(mass)} tonnes in place, ${taking} landfills taking waste`);
  };

  /* ---------- One landfill ---------- */
  const card = $(root, "[data-card]");
  const index = (id: string) => sites.findIndex((s) => s.row[0] === id);
  // The one in hand may be drawn by its ground alone, with no column; the card then shows the default landfill.
  let held = index(chosen()) >= 0 ? index(chosen()) : index(START);
  const describe = (i: number) => {
    const s = sites[i]!;
    const [, name, city, state, , , start, open, design, has] = s.row;
    const now = s.sum.at(-1)!;
    const when = s.closes ? `${Math.floor(s.closes)}` : s.rate ? `after ${TO + 30}` : open ? "idle" : "closed";
    $(card, "h2").textContent = name;
    $(card, "[data-where]").textContent = `${city}, ${STATES[state] ?? state} · since ${start}`;
    $(card, "[data-in]").textContent = amount(now);
    $(card, "[data-of]").textContent = amount(design);
    $(card, "[data-full]").textContent = when;
    $(card, "[data-gauge]").style.setProperty("--p", `${Math.min(100, (now / design) * 100).toFixed(1)}%`);
    for (const [link, need] of [["storm", 2], ["gas", 1]] as const) $(card, `[data-to="${link}"]`).toggleAttribute("hidden", !(has & need));
  };
  describe(held);
  const box = picker($(root, "[data-picker]"), LEDGER, (id) => take(index(id)));
  box.show({ name: sites[held]!.row[1] });
  let reveal = () => {};
  const hold = (i: number) => {
    held = i;
    describe(i);
    box.show({ name: sites[i]!.row[1] });
    reveal();
  };
  const take = async (i: number) => {
    if (i < 0) return;
    hold(i);
    await choose(sites[i]!.row[0]);
  };
  // One picked in another twin is the one here too.
  listen((p) => {
    const i = index(p.id);
    if (i >= 0 && i !== held) hold(i);
  }, root);

  /* ---------- The map ---------- */
  const land = new THREE.Group();
  const st = stage(root, {
    fov: 26,
    sway: 5,
    shadows: true,
    exposure: 1.12,
    view: (aspect, width) =>
      width >= 1000
        ? { az: -7, el: 39, back: 172 / clamp(aspect / 1.6, 0.86, 1.15), target: [0, 0, 1], shift: [-0.1, -0.135] }
        : { az: -4, el: 44, back: 258 / clamp(aspect, 0.6, 1.5), target: [-1, 0, 4] },
    tick: (dt) => tick(dt),
    tired: () => years.pauseAutoplay(),
  });

  let shown = at;
  const moment = () => {
    shown = at;
    tell();
    paintStrip();
    raise();
  };
  const years = player(root, "the years", {
    step(dt) {
      // A little slower through the present, where the filings end and the simulation starts.
      at = Math.min(TO, at + dt * (at < 2015 || at >= 2030 ? 5.2 : 2.6));
      moment();
      if (at >= TO) years.play(false);
    },
    rewind() {
      if (at >= TO) at = FROM;
    },
    scene: st,
  });
  scrub.addEventListener("input", () => {
    years.play(false);
    at = Number(scrub.value);
    moment();
    st?.poke();
  });
  range(root, "growth", (v) => (v ? `${v > 0 ? "+" : "−"}${Math.abs(v)}% a year` : "level"), (v) => {
    growth = v;
    closing(engine, sites, growth);
    bars = yearly();
    describe(held);
    if (at < FILED + 1) at = 2050;
    years.play(false);
    moment();
    st?.poke();
  });

  let raise = () => {};
  let tick = (_dt: number) => {};
  if (!st) {
    moment();
    years.play(!reduced);
    return;
  }

  const { scene } = st;
  scene.add(land);
  const sun = SUNWARD.map((v) => v * 130) as [number, number, number];
  daylight(scene, { sun, power: 3.4, sky: "#b9d3cf", earth: "#10140c", fill: 1.7, reach: 56 });

  // Every landfill stands on its own ground. The map waits for the relief behind its still picture.
  let height = (_x: number, _z: number) => 0;
  const base = new Float32Array(sites.length);
  const there = st.wait();
  const files = document.querySelector<HTMLMetaElement>('meta[name="fwaste-aerial"]')?.content;
  void (files ? makeCountry(files, st.size[0] < 1000) : Promise.reject(Error("no relief")))
    .then((country) => {
      land.add(country.group);
      height = country.height;
      sites.forEach((s, i) => (base[i] = Math.max(0, height(s.x, s.z))));
    })
    .catch(() => land.add(...plain()))
    .then(() => {
      land.add(elsewheres());
      moment();
      st.poke();
    })
    .finally(there);

  // Without it, a level map cut out state by state so that the borders read as seams.
  const plain = () => {
    const shapes: THREE.Shape[] = [];
    const seams: number[] = [];
    for (const [state, rings] of Object.entries(a.states))
      for (const ring of rings) {
        const pts: THREE.Vector2[] = [];
        for (let i = 0; i < ring.length; i += 2) {
          const [x, z] = project(ring[i]! / 100, ring[i + 1]! / 100, state);
          pts.push(new THREE.Vector2(x, -z));
          if (i) seams.push(pts.at(-2)!.x, 0.05, -pts.at(-2)!.y, x, 0.05, z);
        }
        shapes.push(new THREE.Shape(pts));
      }
    const slab = new THREE.Mesh(
      new THREE.ExtrudeGeometry(shapes, { depth: 1.5, bevelEnabled: false, curveSegments: 1 }).rotateX(-Math.PI / 2).translate(0, -1.5, 0),
      [new THREE.MeshStandardMaterial({ color: "#20271b", roughness: 0.92 }), new THREE.MeshStandardMaterial({ color: "#3a4226", roughness: 1 })],
    );
    const line = new THREE.BufferGeometry().setAttribute("position", new THREE.Float32BufferAttribute(seams, 3));
    return [slab, new THREE.LineSegments(line, new THREE.LineBasicMaterial({ color: "#8fa05a", transparent: true, opacity: 0.34 }))];
  };

  // Everything else on the inventory: transfer stations, compost sites, recycling and industrial places.
  const round = (() => {
    const c = document.createElement("canvas");
    c.width = c.height = 64;
    const g = c.getContext("2d")!;
    const fade = g.createRadialGradient(32, 32, 0, 32, 32, 32);
    fade.addColorStop(0, "rgb(255 255 255)");
    fade.addColorStop(0.3, "rgb(255 255 255 / .55)");
    fade.addColorStop(1, "rgb(255 255 255 / 0)");
    g.fillStyle = fade;
    g.fillRect(0, 0, 64, 64);
    return new THREE.CanvasTexture(c);
  })();
  const elsewheres = () => {
    const far = elsewhere(a).map(([lon, lat]) => project(lon, lat));
    const dots = new THREE.BufferGeometry().setAttribute("position", new THREE.Float32BufferAttribute(far.flatMap(([x, z]) => [x, height(x, z) + 0.1, z]), 3));
    return new THREE.Points(dots, new THREE.PointsMaterial({ color: "#6fd3bd", size: 0.42, map: round, transparent: true, opacity: 0.5, depthWrite: false }));
  };

  // The columns, brighter towards the top, and a pool of light under each.
  const post = new THREE.CylinderGeometry(0.25, 0.3, 1, 16, 1).translate(0, 0.5, 0);
  const shine = new THREE.MeshStandardMaterial({ roughness: 0.45, metalness: 0.05 });
  shine.onBeforeCompile = (s) => {
    s.vertexShader = s.vertexShader.replace("#include <common>", "#include <common>\nvarying float vUp;").replace("#include <begin_vertex>", "#include <begin_vertex>\nvUp = position.y;");
    s.fragmentShader = s.fragmentShader
      .replace("#include <common>", "#include <common>\nvarying float vUp;")
      .replace("#include <emissivemap_fragment>", "#include <emissivemap_fragment>\ntotalEmissiveRadiance += diffuseColor.rgb * mix(0.05, 0.85, vUp * vUp);\ndiffuseColor.rgb *= mix(0.4, 1.0, vUp);");
  };
  const posts = new THREE.InstancedMesh(post, shine, sites.length);
  posts.frustumCulled = false;
  posts.castShadow = true;
  const pools = new THREE.InstancedMesh(
    new THREE.PlaneGeometry(1, 1).rotateX(-Math.PI / 2),
    new THREE.MeshBasicMaterial({ map: round, transparent: true, opacity: 0.32, depthWrite: false, blending: THREE.AdditiveBlending }),
    sites.length,
  );
  pools.frustumCulled = false;
  scene.add(posts, pools);
  const m = new THREE.Matrix4();
  const c = new THREE.Color();
  const heights = new Float32Array(sites.length);
  raise = () => {
    sites.forEach((s, i) => {
      const t = placed(s, at, growth);
      const h = t > 0 ? tall(t) : 0.0001;
      heights[i] = h;
      m.makeScale(1, h, 1).setPosition(s.x, base[i]!, s.z);
      posts.setMatrixAt(i, m);
      const f = t / s.row[8];
      const over = s.closes !== null && at >= s.closes;
      if (!s.rate && ended(s, at)) c.copy(SHUT);
      else if (over) c.copy(FULL);
      else if (f < 0.6) c.lerpColors(LOW, MID, smooth(f / 0.6) * 0.75);
      else c.lerpColors(MID, FULL, smooth((f - 0.6) / 0.4) * 0.7).lerp(MID, 0.25);
      posts.setColorAt(i, c);
      const r = t > 0 ? 1.6 + h * 0.55 : 0;
      m.makeScale(r, 1, r).setPosition(s.x, base[i]! + 0.08, s.z);
      pools.setMatrixAt(i, m);
      pools.setColorAt(i, c);
    });
    posts.instanceMatrix.needsUpdate = pools.instanceMatrix.needsUpdate = true;
    posts.instanceColor!.needsUpdate = pools.instanceColor!.needsUpdate = true;
  };
  moment();

  /* ---------- Pointing ---------- */
  const flag = st.pin("held", "<b></b><i></i>");
  const hint = st.pin("hint", "<b></b><i></i>");
  hint.show = false;
  const ring = new THREE.Mesh(new THREE.RingGeometry(0.9, 1.15, 40).rotateX(-Math.PI / 2), new THREE.MeshBasicMaterial({ color: "#fff", transparent: true, opacity: 0.9, side: THREE.DoubleSide }));
  scene.add(ring);
  const label = (p: typeof flag, i: number) => {
    const s = sites[i]!;
    $(p.el, "b").textContent = s.row[1];
    $(p.el, "i").textContent = `${amount(placed(s, at, growth))} tonnes`;
    p.at.set(s.x, base[i]! + heights[i]! + 0.2, s.z);
  };
  const hit = (event: { clientX: number; clientY: number }) => {
    // The nearest column on screen, within a finger's width.
    const r = st.canvas.getBoundingClientRect();
    const [px, py] = [event.clientX - r.left, event.clientY - r.top];
    const v = new THREE.Vector3();
    let best = -1;
    let near = 22;
    sites.forEach((s, i) => {
      if (heights[i]! < 0.01) return;
      v.set(s.x, base[i]! + heights[i]!, s.z).project(st.camera);
      const [ax, ay] = [((v.x + 1) / 2) * r.width, ((1 - v.y) / 2) * r.height];
      v.set(s.x, base[i]!, s.z).project(st.camera);
      const [bx, by] = [((v.x + 1) / 2) * r.width, ((1 - v.y) / 2) * r.height];
      const len = (bx - ax) ** 2 + (by - ay) ** 2 || 1;
      const u = clamp(((px - ax) * (bx - ax) + (py - ay) * (by - ay)) / len, 0, 1);
      const d = Math.hypot(ax + (bx - ax) * u - px, ay + (by - ay) * u - py) + u * 3;
      if (d < near) [best, near] = [i, d];
    });
    return best;
  };
  let over = -1;
  // On a wide screen the card lies over the first landfill's label, and says the same.
  let named = st.size[0] < 1000;
  if (matchMedia("(hover: hover)").matches)
    st.canvas.addEventListener("pointermove", (event) => {
      if (event.buttons) return;
      over = hit(event);
      st.canvas.style.cursor = over >= 0 ? "pointer" : "";
      if (!st.running) st.poke();
    });
  st.canvas.addEventListener("pointerleave", () => (over = -1));
  reveal = () => {
    const { row, x, z } = sites[held]!;
    named = true;
    // The column has to have something in it to be seen.
    if (at < row[6] + 1) {
      at = LATEST;
      years.play(false);
      moment();
    }
    if (st.size[0] >= 1000) st.look({ target: [clamp(x * 0.4, -18, 20), 0, 2 + z * 0.25], back: 152 });
    st.poke();
  };
  // The card already shows this one. If its file doesn't come, the other twins stay where they were.
  tap(st.canvas, (event) => void take(hit(event)).catch(() => {}));

  tick = (dt) => {
    if (years.on) years.step(dt);
    if (at !== shown) moment();
    ring.position.set(sites[held]!.x, base[held]! + 0.16, sites[held]!.z);
    label(flag, held);
    flag.show = named && heights[held]! > 0.01;
    hint.show = over >= 0 && over !== held;
    if (hint.show) label(hint, over);
  };
  years.play(!reduced);
  await st.ready();
}
