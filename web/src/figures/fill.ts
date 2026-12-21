/**
 * The chosen landfill filling up, year by year: EPA's yearly tonnages first, then the last filed rate until the
 * permitted volume is gone. Every buried year keeps settling. Pack the next loads tighter, or spread less soil, and
 * the engine works out the new closing date and what the extra room is worth.
 */
import * as THREE from "three";
import { load } from "../client/engine";
import { choose, follow, picker } from "../client/sites";
import type { Place } from "../twin";
import { $, amount, clamp, fit, fmt, range, reduced } from "./lib";
import { DOWN, halfAt, metres, MIDDLE, mound, UP, type Fill, type Packing } from "./mound";

const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
/** Tonnes per cubic metre, said the way American landfills say it. */
export const pounds = (t: number) => `${fmt(Math.round((t * 1685.555) / 10) * 10)} lb/yd³`;
export const span = (years: number) => {
  const months = Math.round(Math.abs(years) * 12);
  if (months < 24) return `${months} ${months === 1 ? "month" : "months"}`;
  return `${(months / 12).toFixed(1)} years`;
};
export const month = (t: number) => `${MONTHS[Math.min(11, Math.floor((t % 1) * 12))]} ${Math.floor(t)}`;
export const money = (v: number) => (Math.abs(v) >= 1e6 ? `$${(Math.abs(v) / 1e6).toFixed(1)}M` : `$${fmt(Math.abs(v) / 1000)}K`);
export const PLAN = { ...MIDDLE, growth: 0, margin: 25, discount: 7, horizon: 120, keeps_filling: true, after: 30, collect: 75, better: 75, better_from: 2030 };
/** What the page opens on: the next loads packed 10% tighter than the middle case. */
export const OPENING = { ...PLAN, density: 0.88 };

export default async function (root: HTMLElement) {
  const engine = await load();
  const plan = { ...OPENING };
  let p: Place;
  let f: Fill;
  let base: Fill;
  /** Years since the first of January of the first year of waste. */
  let at = 0;
  let playing = !reduced;
  const end = () => f.tons.length + (f.closes ? 0 : 0.999);
  const packing = (): Packing => ({ density: plan.density, soil: plan.soil, strain: plan.strain });

  /* ---------- The timeline ---------- */
  const strip = $<HTMLCanvasElement>(root, "[data-strip] canvas");
  const scrub = $<HTMLInputElement>(root, "[data-strip] input");
  let [sw, sh, sr] = [0, 0, 1];
  /** The strip always reaches the later of the two closing dates, so that a gain has somewhere to show. */
  const reach = () => Math.max(f.tons.length, base.tons.length) + 1;
  const draw = () => {
    if (!f || !sw) return;
    const g = strip.getContext("2d")!;
    g.setTransform(sr, 0, 0, sr, 0, 0);
    g.clearRect(0, 0, sw, sh);
    const n = reach();
    const foot = sh - 18;
    const x = (t: number) => (t / n) * sw;
    const most = Math.max(...f.tons) * 2.3;
    f.tons.forEach((t, i) => {
      const past = i < f.known;
      const on = i < at;
      g.fillStyle = past ? (on ? "#d9a85a" : "rgb(217 168 90 / .3)") : on ? "#d4f53c" : "rgb(212 245 60 / .28)";
      const h = (t / most) * foot;
      g.fillRect(x(i) + 0.5, foot - h, Math.max(1, sw / n - 1.4), h);
    });
    const y = (v: number) => foot - (v / f.permit_m3) * (foot - 8);
    g.setLineDash([3, 4]);
    g.strokeStyle = "rgb(255 255 255 / .4)";
    g.beginPath();
    g.moveTo(0, y(f.permit_m3));
    g.lineTo(sw, y(f.permit_m3));
    g.stroke();
    g.setLineDash([]);
    const curve = (v: number[], colour: string, wide: number) => {
      g.strokeStyle = colour;
      g.lineWidth = wide;
      g.beginPath();
      g.moveTo(0, foot);
      v.forEach((m, i) => g.lineTo(x(i + 1), y(Math.min(m, f.permit_m3))));
      g.stroke();
    };
    curve(base.volume, "rgb(255 255 255 / .35)", 1.2);
    curve(f.volume, "#fff", 2);
    for (const [when, colour] of [[base.filed_closes, "rgb(255 255 255 / .55)"], [f.closes, "#d4f53c"]] as const) {
      if (!when) continue;
      g.fillStyle = colour;
      g.beginPath();
      g.arc(x(when - f.start), y(f.permit_m3), 4, 0, 7);
      g.fill();
    }
    g.fillStyle = "rgb(255 255 255 / .62)";
    g.font = '500 11px "JetBrains Mono", monospace';
    const step = [5, 10, 20, 25, 50].find((s) => (n / s) * 46 < sw) ?? 50;
    for (let v = Math.ceil(f.start / step) * step; v < f.start + n; v += step) {
      const at2 = x(v - f.start);
      g.textAlign = at2 < 16 ? "left" : at2 > sw - 18 ? "right" : "center";
      g.fillText(String(v), clamp(at2, 0, sw), sh - 3);
    }
    g.fillStyle = "#fff";
    g.fillRect(x(at) - 1, 0, 2, foot);
  };
  fit(strip, (w, h, r) => {
    [sw, sh, sr] = [w, h, r];
    draw();
  });

  /* ---------- What it says ---------- */
  const put = (name: string, text: string) => ($(root, `[data-n="${name}"]`).textContent = text);
  const answer = $(root, "[data-outcome]");
  const tell = () => {
    const open = p.open && p.tons.at(-1)! > 0;
    const gained = f.closes && f.filed_closes ? f.closes - f.filed_closes : 0;
    const same = Math.abs(gained) < 0.04;
    answer.dataset.tone = !open ? "maybe" : same ? "maybe" : gained > 0 ? "yes" : "no";
    $(answer, "[data-word]").textContent = !open ? `Closed in ${p.start + p.tons.length - 1}` : !f.closes ? "Room for over a century" : same ? `Full ${month(f.closes)}` : `${gained > 0 ? "+" : "−"}${span(gained)}`;
    $(answer, "[data-why]").textContent = !open
      ? "No new waste, and still settling."
      : !f.closes
        ? "At the last filed rate, the design outlasts the simulation."
        : same
          ? "At the last filed rate, packed and covered as usual."
          : `Full in ${month(f.closes)} instead of ${month(f.filed_closes!)}.`;
    const more = f.takes - f.filed_takes;
    put("more", `${more < -500 ? "−" : more > 500 ? "+" : ""}${amount(Math.abs(more))} t`);
    put("worth", Math.abs(f.worth) < 1000 ? "$0" : `${f.worth < 0 ? "−" : "+"}${money(f.worth)}`);
    put("settled", `${amount(settledSoFar())} m³`);
  };
  /** Room won back by settlement so far: what the buried waste took up when it was placed, less what it takes up now. */
  const settledSoFar = () => {
    const now = Math.min(at, f.tons.length);
    let gain = 0;
    f.tons.forEach((t, n) => {
      const age = now - n - 1;
      if (age <= 0) return;
      gain += (t / (n < f.known ? MIDDLE.density : plan.density)) * (plan.strain / 100) * f.settled[Math.min(f.settled.length - 1, Math.floor(age))]!;
    });
    return gain;
  };

  /* ---------- The scene ---------- */
  const [old, mid, fresh, next, extra] = ["#4a3524", "#8d6137", "#d9a85a", "#c9ea35", "#2fd3a6"].map((c) => new THREE.Color(c)) as [THREE.Color, THREE.Color, THREE.Color, THREE.Color, THREE.Color];
  const colour = (n: number, into: THREE.Color) => {
    if (n < f.known) {
      const u = n / Math.max(1, f.known - 1);
      if (u < 0.5) into.lerpColors(old, mid, u * 2);
      else into.lerpColors(mid, fresh, u * 2 - 1);
      if (n % 2) into.multiplyScalar(0.86);
    } else {
      into.copy(f.filed_closes && f.start + n >= f.filed_closes ? extra : next);
      if (n % 2) into.multiplyScalar(0.84);
    }
    into.convertLinearToSRGB();
  };
  const m = mound(root, {
    view: (aspect, width) =>
      width >= 1000
        ? { az: 41, el: 21, back: 196 / clamp(aspect / 1.6, 0.8, 1.2), target: [0, 5, 0], shift: [0.015, -0.055] }
        : { az: 41, el: 27, back: 206 / clamp(aspect, 0.72, 1.4), target: [0, 3, 0] },
    tick: (dt) => tick(dt),
  });
  const now = m?.st.pin("offer", "<b></b><i></i>");
  const full = m?.st.pin("land", "<b></b><i>permitted height</i>");
  const deep = m?.st.pin("tank", "<b></b><i></i>");
  full?.at.set(-halfAt(UP), UP, -halfAt(UP));
  deep?.at.set(0, -1.6, halfAt(-1.6));
  let stale = true;
  const paint = () => {
    if (!m || !f) return;
    m.show(f, packing(), at, colour);
    const y = Math.floor(f.start + Math.min(at, f.tons.length - 0.001));
    const tall = metres(f.permit_m3, p.area);
    now!.at.set(halfAt(m.top) * 0.6, m.top + 0.3, -halfAt(m.top) * 0.3);
    $(now!.el, "b").textContent = String(y);
    $(now!.el, "i").textContent = `${fmt(((m.top + DOWN) / (UP + DOWN)) * tall)} m of waste`;
    $(full!.el, "b").textContent = f.closes ? `Full ${Math.floor(f.closes)}` : "Design";
    $(deep!.el, "b").textContent = `${f.start}`;
    $(deep!.el, "i").textContent = "first loads";
  };
  const moment = () => {
    draw();
    const y = f.start + Math.min(at, f.tons.length - 0.001);
    $(root, "[data-year]").textContent = String(Math.floor(y));
    $(root, "[data-when]").textContent = at < f.known ? "EPA filing" : "simulated";
    let mass = 0;
    f.tons.forEach((t, n) => (mass += t * clamp(at - n, 0, 1)));
    $(root, "[data-mass]").textContent = `${(mass / 1e6).toFixed(1)}M t`;
    put("settled", `${amount(settledSoFar())} m³`);
    scrub.value = String(at);
    scrub.setAttribute("aria-valuetext", `${Math.floor(y)}: ${(mass / 1e6).toFixed(1)} million tonnes in place`);
    stale = false;
    paint();
  };
  const tick = (dt: number) => {
    if (!f) return;
    if (playing) {
      // Quickly through the filings, slower once the engine is deciding.
      at = Math.min(end(), at + dt * (at < f.known - 2 ? Math.max(5, f.known / 6) : 2.2));
      stale = true;
      if (at >= end()) play(false);
    }
    if (stale) moment();
  };
  const run = (jump = false) => {
    const from = performance.now();
    f = engine.twin<Fill>("landfill", { site: { start: p.start, tons: p.tons, design: p.design, open: p.open }, plan });
    const ms = performance.now() - from;
    scrub.max = String(reach());
    if (jump) at = end();
    at = Math.min(at, end());
    $(root, "[data-ms]").textContent = `${fmt(f.tons.length)} years of filling and settling in ${ms < 9.95 ? ms.toFixed(1) : fmt(ms)} ms`;
    tell();
    stale = true;
    if (!m || !m.st.running) moment();
    m?.st.poke();
  };
  let queued = 0;
  const soon = () => {
    play(false);
    queued ||= requestAnimationFrame(() => {
      queued = 0;
      run(true);
    });
  };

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
    if (!playing && at >= end()) at = 0;
    play(!playing);
    if (!m || !m.st.running) solo();
  });
  scrub.addEventListener("input", () => {
    play(false);
    at = Math.min(end(), Number(scrub.value));
    moment();
    m?.st.poke();
  });
  range(root, "density", pounds, (v) => ((plan.density = v), soon()));
  range(root, "soil", (v) => `${v}%`, (v) => ((plan.soil = v), soon()));
  range(root, "strain", (v) => `${v}%`, (v) => {
    plan.strain = v;
    soon();
  });
  range(root, "margin", (v) => `$${v}`, (v) => ((plan.margin = v), soon()));
  const box = picker($(root, "[data-picker]"), 0, (id) => void choose(id));
  await follow((place) => {
    p = place;
    box.show(p);
    base = engine.twin<Fill>("landfill", { site: { start: p.start, tons: p.tons, design: p.design, open: p.open }, plan: PLAN });
    // Opens with half of it already in the ground.
    at = playing ? p.tons.length * 0.5 : 1e9;
    run();
    if (!m || !m.st.running) moment();
  });
  if (m) await m.st.first;
  else if (playing) solo();
}
