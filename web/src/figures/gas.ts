/**
 * The same landfill as a slow gas field: EPA's own decay equation over every buried year, glowing by how much methane
 * each layer is making. The engine's figure for the filing year is shown beside the one the operator filed.
 */
import * as THREE from "three";
import { load } from "../client/engine";
import { choose, chosen, follow, GAS, picker, place } from "../client/sites";
import { afterFrame, slowly } from "../models/slowly";
import type { Gas, Place } from "../twin";
import { PLAN } from "./fill";
import { $, amount, clamp, fit, fmt, mix, player, range, reduced, took } from "./lib";
import { MIDDLE, mound, muster, RPM, SLOWED, type Fill, type Mound, type Stop } from "./mound";
import type { View } from "./stage";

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

/** Where the capture controls start: at the share the filing says was recovered, where it says, and at an upgrade from there. */
export function capture(g: Gas) {
  const collect = g.recovered === null || !g.model ? 60 : Math.round(clamp((g.recovered / g.model) * 100, 0, 95));
  return { collect, better: Math.max(90, collect) };
}
/** What a run means, in the words beside it. */
/** What the engine's timing says the scene has run, before the time it took (stages.ts builds the page with it). */
export const worked = (f: Fill) => `${fmt(f.tons.length)} years of waste decayed over ${f.gas!.made.length} years`;
export function verdict(gas: NonNullable<Fill["gas"]>) {
  const more = gas.with_better - gas.collected;
  const up = more > 0.5;
  return {
    tone: up ? "yes" : "maybe",
    word: up ? `+${fmt(more)} t captured` : `${fmt(gas.collected)} t captured`,
    why: up ? `Over 30 years, ${amount(more * GWP)} tonnes of CO₂ equivalent kept out of the air.` : `Over the next 30 years, out of ${fmt(gas.next_30)} t the waste will make.`,
    ours: `${fmt(gas.at_filing)} t`,
    fuel: `${amount((up ? more : gas.collected) * MMBTU)} MMBtu`,
  } as const;
}

export default async function (root: HTMLElement) {
  const [engine, crew] = await Promise.all([load(), slowly(muster(true)), place(chosen())]);
  const plan = { ...PLAN };
  let p: Place;
  let f: Fill & { gas: NonNullable<Fill["gas"]> };
  let at = 0;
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
    const u = clamp(made / held[d]! / worst, 0, 1);
    heat(0.1 + 0.9 * u ** 0.8, into);
    into.convertLinearToSRGB();
    return u;
  };
  const whole = (aspect: number, width: number): View =>
    width >= 1000
      ? { az: 57, el: 19, back: 168 / clamp(aspect / 1.6, 0.8, 1.2), target: [-18, 0, 0], shift: [-0.035, -0.01] }
      : { az: 54, el: 24, back: 228 / clamp(aspect, 0.72, 1.4), target: [-18, 1, 0] };
  /** What the camera stands beside at the gas plant, while it does, and whether it still goes there by itself. */
  let stop: Stop | undefined;
  let guided = !reduced;
  const m: Mound | undefined = mound(root, crew, {
    gas: true,
    view: (aspect, width) => ({ ...whole(aspect, width), ...(stop && m!.plant(stop, width >= 1000, aspect)) }),
    tick: (dt) => tick(dt),
    tired: () => decades.pauseAutoplay(),
  });
  const now = m?.st.pin("offer", "<b></b><i>tonnes of methane a year</i>");
  const catches = m?.st.pin("tank", "<b></b><i>captured by the wells</i>");
  const flame = m?.st.pin("offer", "<b></b><i></i>");
  const blower = m?.st.pin("offer", `<b>${fmt(RPM)} rpm</b><i>shown ${SLOWED} times slower</i>`);
  let stale = true;
  let queued = 0;
  let built = "";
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
    m.gas(made, rate(y), Math.max(...f.gas.made));
    now!.at.copy(m.spots.deck);
    $(now!.el, "b").textContent = fmt(made);
    catches!.at.copy(m.spots.flare);
    catches!.show = y >= f.known - 1 && !stop;
    $(catches!.el, "b").textContent = `${fmt(rate(y) * 100)}%`;
    now!.show = !stop;
    flame!.at.copy(m.spots.flame);
    blower!.at.copy(m.spots.blower);
    readings();
  };
  /** What the flare is doing, by the combustion model. */
  const readings = () => {
    const b = m!.burning;
    flame!.show = stop === "flare" && !!b;
    blower!.show = stop === "blower";
    if (!b || stop !== "flare") return;
    flame!.el.setAttribute("aria-busy", String(queued !== 0 || !m!.flareSettled));
    $(flame!.el, "b").textContent = `${fmt(Math.round((b.kelvin * 1.8 - 459.67) / 10) * 10)} °F`;
    $(flame!.el, "i").textContent = `${fmt(b.megawatts, 1)} MW, dampers ${fmt(b.opening * 100)}% open`;
  };
  const tick = (dt: number) => {
    if (!f) return;
    if (decades.on) {
      // Beside the plant the upgrade goes in at a pace at which the flame is seen to answer it.
      const since = at - (plan.better_from - f.start);
      if (guided && m) {
        const next = plan.better <= plan.collect || !m.burning || since < -0.6 ? undefined : since < 1.6 ? "flare" : since < 2.8 ? "blower" : undefined;
        if (next !== stop) approach(next);
      }
      at = Math.min(years() - 1, at + dt * (stop ? 0.3 : years() / 16));
      stale = true;
      if (at >= years() - 1) decades.play(false);
    }
    if (stale) moment();
    else if (stop) readings();
  };
  /* Down beside the flare, on to the blower, and back up. */
  const lens = document.createElement("button");
  const way = () => (lens.textContent = stop ? (stop === "flare" ? "Next: the blower" : "Back to the whole landfill") : "Closer: the flare and blower");
  const approach = (to: Stop | undefined) => {
    if (!m) return;
    stop = to;
    const [w, h] = m.st.size;
    const there = m.plant(to, w >= 1000, w / h);
    const { shift: _, ...all } = { ...whole(w / h, w), ...(to && there) };
    m.st.look(all);
    way();
    stale = true;
    m.st.poke();
  };
  if (m) {
    lens.type = "button";
    lens.className = "lens";
    way();
    lens.addEventListener("click", () => {
      guided = false;
      if (!f) return;
      approach(stop ? (stop === "flare" ? "blower" : undefined) : "flare");
      m.st.watch(!!stop);
      root.toggleAttribute("data-inside", !!stop);
    });
    $(root, "[data-scene]").append(lens);
  }
  const decades = player(root, "the years", {
    step: tick,
    rewind() {
      if (at >= years() - 1) at = 0;
    },
    scene: m?.st,
  });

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
    if (m && built !== p.id) {
      m.site(p.area, f.permit_m3, p, p.gas!.wells);
      built = p.id;
      // Another landfill's plant stands somewhere else.
      if (stop) approach(stop);
    }
    const v = verdict(f.gas);
    answer.dataset.tone = v.tone;
    $(answer, "[data-word]").textContent = v.word;
    $(answer, "[data-why]").textContent = v.why;
    put("filed", `${fmt(p.gas!.model)} t`);
    put("ours", v.ours);
    put("fuel", v.fuel);
    $(root, "[data-ms]").textContent = `${worked(f)} in ${took(ms)}`;
    stale = true;
    if (!m || !m.st.running) moment();
    m?.st.poke();
  };
  const soon = () => {
    flame?.el.setAttribute("aria-busy", "true");
    queued ||= requestAnimationFrame(() => {
      queued = 0;
      run();
    });
  };

  /* ---------- Controls ---------- */
  scrub.addEventListener("input", () => {
    decades.play(false);
    at = Number(scrub.value);
    moment();
    m?.st.poke();
  });
  const today = range(root, "collect", (v) => `${v}%`, (v) => ((plan.collect = v), soon()));
  const later = range(root, "better", (v) => `${v}%`, (v) => ((plan.better = v), soon()));
  range(root, "from", (v) => String(v), (v) => ((plan.better_from = v), soon()));
  const box = picker($(root, "[data-picker]"), GAS, choose);
  decades.play(!reduced);
  await follow(async (next) => {
    p = next;
    box.show(p);
    Object.assign(plan, capture(p.gas!));
    today.set(plan.collect);
    later.set(plan.better);
    at = Math.max(0, p.tons.length * (decades.on ? 0.5 : 1) - 1);
    if (m && built !== p.id) {
      // Its shape is worked out a step at a time, and its scene built after the next frame.
      await m.prepare(p.area, engine.twin<Fill>("landfill", { site: { start: p.start, tons: p.tons, design: p.design, open: p.open, gas: p.gas }, plan }).permit_m3);
      await afterFrame();
      // Another landfill may have come meanwhile.
      if (p !== next) return;
    }
    run();
  }, "gas", root);
  await m?.st.ready();
}
