/**
 * The same landfill as a slow gas field: EPA's own decay equation over every buried year, glowing by how much methane
 * each layer is making. The engine's figure for the filing year is shown beside the one the operator filed.
 */
import * as THREE from "three";
import { load } from "../client/engine";
import { choose, follow, GAS, picker } from "../client/sites";
import type { Place } from "../twin";
import { PLAN } from "./fill";
import { $, amount, clamp, fit, fmt, mix, range, reduced } from "./lib";
import { halfAt, MIDDLE, mound, type Fill } from "./mound";

/** Dark to bright, for how hard a layer is working. */
const HEAT = ["#1d1430", "#5a1f63", "#b0345f", "#f4683f", "#ffb545", "#fff3a6"].map((c) => new THREE.Color(c));
const heat = (u: number, into: THREE.Color) => {
  const x = clamp(u, 0, 1) * (HEAT.length - 1);
  const i = Math.min(HEAT.length - 2, Math.floor(x));
  return into.lerpColors(HEAT[i]!, HEAT[i + 1]!, x - i);
};
/** Tonnes of methane to a million British thermal units, at its higher heating value. */
const MMBTU = 55.5 / 1.055056;
/** EPA's warming factor for methane over a century. */
const GWP = 28;

export default async function (root: HTMLElement) {
  const engine = await load();
  const plan = { ...PLAN };
  let p: Place;
  let f: Fill & { gas: NonNullable<Fill["gas"]> };
  let at = 0;
  let playing = !reduced;
  let worst = 1;
  const years = () => f.gas.made.length;
  const rate = (y: number) => (f.start + y >= plan.better_from ? Math.max(plan.better, plan.collect) : plan.collect) / 100;

  /* ---------- Stacked decades ---------- */
  const strip = $<HTMLCanvasElement>(root, "[data-strip] canvas");
  const scrub = $<HTMLInputElement>(root, "[data-strip] input");
  let [sw, sh, sr] = [0, 0, 1];
  const c = new THREE.Color();
  const css = (u: number) => `#${heat(u, c).getHexString()}`;
  const draw = () => {
    if (!f || !sw) return;
    const g = strip.getContext("2d")!;
    g.setTransform(sr, 0, 0, sr, 0, 0);
    g.clearRect(0, 0, sw, sh);
    const n = years();
    const foot = sh - 18;
    const x = (t: number) => (t / (n - 1)) * sw;
    const most = Math.max(...f.gas.made) * 1.06;
    const y = (v: number) => foot - (v / most) * (foot - 4);
    let under = new Array<number>(n).fill(0);
    f.gas.decades.forEach((d, i) => {
      const over = d.map((v, k) => v + under[k]!);
      g.beginPath();
      over.forEach((v, k) => g.lineTo(x(k), y(v)));
      for (let k = n - 1; k >= 0; k--) g.lineTo(x(k), y(under[k]!));
      g.fillStyle = css(0.16 + (0.78 * i) / Math.max(1, f.gas.decades.length - 1));
      g.globalAlpha = 0.92;
      g.fill();
      g.globalAlpha = 1;
      under = over;
    });
    // What is collected, from the last filing on.
    const from = f.known - 1;
    g.beginPath();
    for (let k = from; k < n; k++) g.lineTo(x(k), y(f.gas.made[k]! * rate(k)));
    for (let k = n - 1; k >= from; k--) g.lineTo(x(k), foot);
    g.fillStyle = "rgb(16 10 30 / .42)";
    g.fill();
    g.beginPath();
    for (let k = from; k < n; k++) g.lineTo(x(k), y(f.gas.made[k]! * rate(k)));
    g.strokeStyle = "#7ff0d0";
    g.lineWidth = 2;
    g.stroke();
    // The filed figure, as a mark on the model's own curve.
    g.fillStyle = "#fff";
    g.beginPath();
    g.arc(x(from), y(p.gas!.model), 4.5, 0, 7);
    g.fill();
    g.fillStyle = "rgb(255 255 255 / .62)";
    g.font = '500 11px "JetBrains Mono", monospace';
    const step = [10, 20, 25, 50].find((s) => (n / s) * 46 < sw) ?? 50;
    for (let v = Math.ceil(f.start / step) * step; v < f.start + n; v += step) {
      const px = x(v - f.start);
      g.textAlign = px < 16 ? "left" : px > sw - 18 ? "right" : "center";
      g.fillText(String(v), clamp(px, 0, sw), sh - 3);
    }
    g.fillStyle = "#fff";
    g.fillRect(x(at) - 1, 0, 2, foot);
  };
  fit(strip, (w, h, r) => {
    [sw, sh, sr] = [w, h, r];
    draw();
  });

  /* ---------- The scene ---------- */
  /** Each layer's glow: its decade's methane this year, over the waste that decade holds. */
  let held: number[] = [];
  const colour = (n: number, into: THREE.Color) => {
    const d = Math.floor(n / 10);
    const y = clamp(at, 0, years() - 1);
    const i = Math.floor(y);
    const made = mix(f.gas.decades[d]![i]!, f.gas.decades[d]![Math.min(years() - 1, i + 1)]!, y - i);
    heat(0.1 + 0.9 * clamp(made / held[d]! / worst, 0, 1) ** 0.8, into);
    into.convertLinearToSRGB();
  };
  const m = mound(root, {
    gas: true,
    view: (aspect, width) =>
      width >= 1000
        ? { az: 41, el: 19, back: 192 / clamp(aspect / 1.6, 0.8, 1.2), target: [0, 6, 0], shift: [0.015, -0.055] }
        : { az: 41, el: 25, back: 206 / clamp(aspect, 0.72, 1.4), target: [0, 4, 0] },
    tick: (dt) => tick(dt),
  });
  const now = m?.st.pin("offer", "<b></b><i>tonnes of methane a year</i>");
  const catches = m?.st.pin("tank", "<b></b><i>captured by the wells</i>");
  let stale = true;
  const moment = () => {
    const y = Math.min(years() - 1, Math.floor(at));
    const made = f.gas.made[y]!;
    draw();
    $(root, "[data-year]").textContent = String(f.start + y);
    $(root, "[data-when]").textContent = y < f.known ? "from filed tonnages" : "simulated";
    $(root, "[data-made]").textContent = `${fmt(made)} t`;
    scrub.value = String(at);
    scrub.setAttribute("aria-valuetext", `${f.start + y}: ${fmt(made)} tonnes of methane`);
    stale = false;
    if (!m) return;
    m.show(f, MIDDLE, Math.min(at + 1, f.tons.length + 40), colour);
    m.wells((made / Math.max(...f.gas.made)) * rate(y) * 1.1);
    now!.at.set(-halfAt(m.top) * 0.62, m.top + 0.4, halfAt(m.top) * 0.05);
    $(now!.el, "b").textContent = fmt(made);
    catches!.at.set(halfAt(m.top) * 0.7, m.top + 1.2, -halfAt(m.top) * 0.6);
    catches!.show = y >= f.known - 1;
    $(catches!.el, "b").textContent = `${fmt(rate(y) * 100)}%`;
  };
  const tick = (dt: number) => {
    if (!f) return;
    if (playing) {
      at = Math.min(years() - 1, at + dt * (years() / 16));
      stale = true;
      if (at >= years() - 1) play(false);
    }
    if (stale) moment();
  };

  /* ---------- The run ---------- */
  const put = (name: string, text: string) => ($(root, `[data-n="${name}"]`).textContent = text);
  const answer = $(root, "[data-outcome]");
  const run = () => {
    const from = performance.now();
    f = engine.twin("landfill", { site: { start: p.start, tons: p.tons, design: p.design, open: p.open, gas: p.gas }, plan });
    const ms = performance.now() - from;
    held = f.gas.decades.map((_, d) => Math.max(1, f.tons.slice(d * 10, d * 10 + 10).reduce((a, b) => a + b, 0)));
    worst = Math.max(...f.gas.decades.map((d, i) => Math.max(...d) / held[i]!));
    scrub.max = String(years() - 1);
    at = Math.min(at, years() - 1);
    const more = f.gas.with_better - f.gas.collected;
    answer.dataset.tone = more > 0.5 ? "yes" : "maybe";
    $(answer, "[data-word]").textContent = more > 0.5 ? `+${fmt(more)} t captured` : `${fmt(f.gas.collected)} t captured`;
    $(answer, "[data-why]").textContent = more > 0.5 ? `Over 30 years, ${amount(more * GWP)} tonnes of CO₂ equivalent kept out of the air.` : `Over the next 30 years, out of ${fmt(f.gas.next_30)} t the waste will make.`;
    put("filed", `${fmt(p.gas!.model)} t`);
    put("ours", `${fmt(f.gas.at_filing)} t`);
    put("fuel", `${amount((more > 0.5 ? more : f.gas.collected) * MMBTU)} MMBtu`);
    $(root, "[data-ms]").textContent = `${fmt(f.tons.length)} years of waste decayed over ${years()} years in ${ms < 9.95 ? ms.toFixed(1) : fmt(ms)} ms`;
    stale = true;
    if (!m || !m.st.running) moment();
    m?.st.poke();
  };
  let queued = 0;
  const soon = () =>
    (queued ||= requestAnimationFrame(() => {
      queued = 0;
      run();
    }));

  /* ---------- Controls ---------- */
  const pause = $<HTMLButtonElement>(root, "[data-play]");
  const play = (on: boolean) => {
    playing = on;
    pause.setAttribute("aria-pressed", String(!on));
    pause.setAttribute("aria-label", on ? "Pause the years" : "Play the years");
  };
  play(playing);
  const solo = () => {
    if (!playing) return;
    tick(1 / 60);
    requestAnimationFrame(solo);
  };
  pause.addEventListener("click", () => {
    if (!playing && at >= years() - 1) at = 0;
    play(!playing);
    if (!m || !m.st.running) solo();
  });
  scrub.addEventListener("input", () => {
    play(false);
    at = Number(scrub.value);
    moment();
    m?.st.poke();
  });
  const now2 = range(root, "collect", (v) => `${v}%`, (v) => ((plan.collect = v), soon()));
  const later = range(root, "better", (v) => `${v}%`, (v) => ((plan.better = v), soon()));
  range(root, "from", (v) => String(v), (v) => ((plan.better_from = v), soon()));
  const box = picker($(root, "[data-picker]"), GAS, (id) => void choose(id));
  await follow((place) => {
    if (!place.gas) return;
    p = place;
    box.show(p);
    // Start from what the filing says was recovered, where it says.
    const caught = p.gas!.recovered ? Math.round(clamp((p.gas!.recovered / p.gas!.model) * 100, 0, 95)) : 60;
    now2.set((plan.collect = caught));
    later.set((plan.better = Math.min(95, Math.max(90, caught))));
    at = p.tons.length * (playing ? 0.5 : 1) - 1;
    run();
  });
  if (m) await m.st.first;
  else if (playing) solo();
}
