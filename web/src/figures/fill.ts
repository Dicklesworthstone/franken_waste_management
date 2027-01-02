/**
 * The chosen landfill filling up, year by year: EPA's yearly tonnages first, then the last filed rate until the
 * permitted volume is gone. Every buried year keeps settling. Pack the next loads tighter, or spread less soil, and
 * the engine works out the new closing date and what the extra room is worth.
 */
import * as THREE from "three";
import { load } from "../client/engine";
import { choose, chosen, follow, LEDGER, picker, place } from "../client/sites";
import { farCompactor } from "../models/compactor";
import { afterFrame, slowly } from "../models/slowly";
import type { Filed } from "../twin";
import { $, amount, clamp, fit, fmt, lastWaste, player, range, reduced, grown, rises, took } from "./lib";
import { MIDDLE, mound, muster, type Fill, type Mound, type Packing } from "./mound";
import type { View } from "./stage";

const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
/** Tonnes per cubic metre, said the way American landfills say it. */
export const pounds = (t: number) => `${fmt(Math.round((t * 1685.555) / 10) * 10)} lb/yd³`;
/** The calendar month a decimal year falls in, counted from year 0. */
const nth = (t: number) => Math.floor(t) * 12 + Math.min(11, Math.floor((t % 1) * 12));
export const month = (t: number) => `${MONTHS[nth(t) % 12]} ${Math.floor(t)}`;
/** Calendar months from one date to another, so that the count agrees with the months named beside it. */
export const months = (from: number, to: number) => nth(to) - nth(from);
const span = (n: number) => (n < 24 ? `${n} ${n === 1 ? "month" : "months"}` : `${fmt(n / 12, 1)} years`);
const money = (v: number) => (Math.abs(v) >= 999_500 ? `$${fmt(Math.abs(v) / 1e6, 1)}M` : `$${fmt(Math.abs(v) / 1e3)}K`);
export const PLAN = { ...MIDDLE, growth: 0, margin: 25, discount: 7, horizon: 120, keeps_filling: true, after: 30, collect: 75, better: 75, better_from: 2030 };
/** What the page opens on: the next loads packed 10% tighter than the middle case. */
export const OPENING = { ...PLAN, density: 0.88 };

/** What a run means, in the words beside it. */
/** What the engine's timing says the scene has run, before the time it took (stages.ts builds the page with it). */
export const worked = (f: Fill) => `${fmt(f.tons.length)} years of filling and settling`;
/**
 * The Space twin's source line. Where the landfill was traced and measured on a dated survey, the volume its filings
 * make by that year at the middle case (`f` run at PLAN) stands beside the volume measured above the ground around it,
 * and where two surveys flew over it, what it gained between them against the tonnes it filed in between.
 */
export function credit(p: Filed, f: Fill) {
  const m = p.measured;
  let model = "";
  const main = m?.lidar?.[0];
  if (m && main && main.share >= 0.9 && !m.edge) {
    const y = Math.min(Number(main.flown[1].slice(0, 4)), f.start + f.known - 1);
    const v = f.volume[y - f.start];
    if (v !== undefined && y >= f.start)
      model = ` The twin packs its filings to ${y} into ${amount(v)} m³: waste at ${fmt(PLAN.density, 1)} t/m³, ${PLAN.soil} % cover soil, settling.`;
  }
  return `Tonnages and design capacity: EPA Greenhouse Gas Reporting Program. The shape is a model mound on the filed footprint.${rises(m)}${model}${grown(p.grew, m?.edge, true)}`;
}
export function verdict(f: Fill, p: Pick<Filed, "open" | "start" | "tons">, plan: Packing) {
  const { closes, filed_closes: usual } = f;
  const extra = f.takes - f.filed_takes;
  const figures = {
    more: `${extra < -500 ? "−" : extra > 500 ? "+" : ""}${amount(Math.abs(extra))} t`,
    worth: Math.abs(f.worth) < 1000 ? "$0" : `${f.worth < 0 ? "−" : "+"}${money(f.worth)}`,
  };
  const say = (tone: "yes" | "no" | "maybe", word: string, why: string) => ({ tone, word, why, ...figures });
  if (!p.open || !p.tons.at(-1)) return say("maybe", `${p.open ? "Idle since" : "Closed in"} ${lastWaste(p.start, p.tons)}`, "No new waste, and still settling.");
  if (!closes)
    return usual
      ? say("yes", "Room for over a century", `Instead of full in ${month(usual)}.`)
      : say("maybe", "Room for over a century", "At the last filed rate, the design outlasts the simulation.");
  if (!usual) return say("no", `Full ${month(closes)}`, "Packed and covered as usual, it has room for over a century.");
  const gained = months(usual, closes);
  if (gained) return say(gained > 0 ? "yes" : "no", `${gained > 0 ? "+" : "−"}${span(Math.abs(gained))}`, `Full in ${month(closes)} instead of ${month(usual)}.`);
  const asUsual = plan.density === PLAN.density && plan.soil === PLAN.soil && plan.strain === PLAN.strain;
  return say("maybe", `Full ${month(closes)}`, asUsual ? "At the last filed rate, packed and covered as usual." : "The same month as packed and covered as usual.");
}
/** Room won back by settlement so far: what the buried waste took up when it was placed, less what it takes up now. */
export function wonBack(f: Fill, plan: Packing, at: number) {
  const now = Math.min(at, f.tons.length);
  let gain = 0;
  f.tons.forEach((t, n) => {
    const age = now - n - 1;
    if (age <= 0) return;
    gain += (t / (n < f.known ? MIDDLE.density : plan.density)) * (plan.strain / 100) * f.settled[Math.min(f.settled.length - 1, Math.floor(age))]!;
  });
  return `${amount(gain)} m³`;
}

export default async function (root: HTMLElement) {
  // With the landfill's file in hand first, nothing can be moved before there is something to run.
  const [engine, machine, crew] = await Promise.all([load(), slowly(farCompactor(0.09)), slowly(muster()), place(chosen())]);
  const plan = { ...OPENING };
  let p: Filed;
  let f: Fill;
  let base: Fill;
  /** Years since the first of January of the first year of waste. */
  let at = 0;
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
    const v = verdict(f, p, plan);
    answer.dataset.tone = v.tone;
    $(answer, "[data-word]").textContent = v.word;
    $(answer, "[data-why]").textContent = v.why;
    put("more", v.more);
    put("worth", v.worth);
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
  const whole = (aspect: number, width: number): View =>
    width >= 1000
      ? { az: 57, el: 20, back: 189 / clamp(aspect / 1.6, 0.8, 1.2), target: [-18, 0, 0], shift: [0.088, -0.012] }
      : { az: 54, el: 25, back: 228 / clamp(aspect, 0.72, 1.4), target: [-18, 1, 0] };
  /** Whether the camera stands at the foot of the cut. */
  let down = false;
  const m: Mound | undefined = mound(root, crew, {
    machine,
    view: (aspect, width) => ({ ...whole(aspect, width), ...(down && m!.edge(true, width >= 1000, aspect)) }),
    tick: (dt) => tick(dt),
    tired: () => years.pauseAutoplay(),
  });
  const now = m?.st.pin("offer", "<b></b><i></i>");
  const full = m?.st.pin("land", "<b></b><i>permitted height</i>");
  const deep = m?.st.pin("tank", "<b></b><i></i>");
  const year = m?.st.pin("offer", "<b></b><i></i>");
  const liner = m?.st.pin("land", "<b>1.5 mm HDPE liner</b><i>on 0.9 m of packed clay</i>");
  const drain = m?.st.pin("tank", "<b>Leachate drain</b><i>in washed stone</i>");
  let stale = true;
  let built = "";
  const paint = () => {
    if (!m || !f) return;
    m.show(f, packing(), at, colour);
    const y = Math.floor(f.start + Math.min(at, f.tons.length - 0.001));
    now!.at.copy(m.spots.deck);
    full!.at.copy(m.spots.design);
    deep!.at.copy(m.spots.first);
    $(now!.el, "b").textContent = String(y);
    $(now!.el, "i").textContent = `${fmt(m.deep)} m of waste`;
    $(full!.el, "b").textContent = f.closes ? `Full ${Math.floor(f.closes)}` : "Design";
    $(deep!.el, "b").textContent = `${f.start}`;
    $(deep!.el, "i").textContent = "first loads";
    now!.show = full!.show = deep!.show = !down;
    year!.at.copy(m.spots.year);
    liner!.at.copy(m.spots.liner);
    drain!.at.copy(m.spots.drain);
    // A phone has room for two.
    liner!.show = down;
    drain!.show = down && m.st.size[0] >= 700;
    year!.show = down && !!m.sunk;
    if (!m.sunk) return;
    $(year!.el, "b").textContent = String(m.sunk.year);
    $(year!.el, "i").textContent = `${fmt(m.sunk.was, 2)} m when buried, ${fmt(m.sunk.now, 2)} m now`;
  };
  const moment = () => {
    draw();
    const y = f.start + Math.min(at, f.tons.length - 0.001);
    $(root, "[data-year]").textContent = String(Math.floor(y));
    $(root, "[data-when]").textContent = at < f.known ? "EPA filing" : "simulated";
    let mass = 0;
    f.tons.forEach((t, n) => (mass += t * clamp(at - n, 0, 1)));
    $(root, "[data-mass]").textContent = `${amount(mass)} t`;
    put("settled", wonBack(f, plan, at));
    scrub.value = String(at);
    scrub.setAttribute("aria-valuetext", `${Math.floor(y)}: ${amount(mass)} tonnes in place`);
    stale = false;
    paint();
  };
  const tick = (dt: number) => {
    if (!f) return;
    if (years.on) {
      // Quickly through the filings, slower once the engine is deciding.
      // Down at the liner, slowly enough to see each year go on and the ones under it sink.
      at = Math.min(end(), at + dt * (down ? (at < 9 ? 1.1 : 3) : at < f.known - 2 ? Math.max(5, f.known / 6) : 2.2));
      stale = true;
      if (at >= end()) years.play(false);
    }
    if (stale) moment();
  };
  /* Down to where the first loads lie on the liner, and back up. */
  const lens = document.createElement("button");
  const way = () => (lens.textContent = down ? "Back to the whole landfill" : "Closer: the first loads");
  const approach = (to: boolean) => {
    if (!m) return;
    down = to;
    const [w, h] = m.st.size;
    const there = m.edge(to, w >= 1000, w / h);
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
    lens.addEventListener("click", async () => {
      const to = !down;
      if (to) await m.dug();
      approach(to);
      root.toggleAttribute("data-inside", down);
    });
    $(root, "[data-scene]").append(lens);
  }
  const years = player(root, "the years", {
    step: tick,
    rewind() {
      if (at >= end()) at = 0;
    },
    scene: m?.st,
  });
  const run = (jump = false) => {
    const from = performance.now();
    f = engine.twin<Fill>("landfill", { site: { start: p.start, tons: p.tons, design: p.design, open: p.open }, plan });
    const ms = performance.now() - from;
    scrub.max = String(reach());
    if (jump) at = end();
    at = Math.min(at, end());
    if (m && built !== p.id) {
      m.site(p.area, f.permit_m3, p);
      built = p.id;
      // Another landfill's floor lies somewhere else, and its liner has still to be built.
      if (down) approach(false);
    }
    $(root, "[data-ms]").textContent = `${worked(f)} in ${took(ms)}`;
    tell();
    stale = true;
    if (!m || !m.st.running) moment();
    m?.st.poke();
  };
  let queued = 0;
  const soon = () => {
    years.play(false);
    queued ||= requestAnimationFrame(() => {
      queued = 0;
      run(true);
    });
  };

  /* ---------- Controls ---------- */
  scrub.addEventListener("input", () => {
    years.play(false);
    at = Math.min(end(), Number(scrub.value));
    moment();
    m?.st.poke();
  });
  range(root, "density", pounds, (v) => ((plan.density = v), soon()));
  range(root, "soil", (v) => `${v}%`, (v) => ((plan.soil = v), soon()));
  range(root, "strain", (v) => `${v}%`, (v) => ((plan.strain = v), soon()));
  range(root, "margin", (v) => `$${v}`, (v) => ((plan.margin = v), soon()));
  const box = picker($(root, "[data-picker]"), LEDGER, choose);
  years.play(!reduced);
  await follow(async (next) => {
    p = next;
    box.show(p);
    base = engine.twin<Fill>("landfill", { site: { start: p.start, tons: p.tons, design: p.design, open: p.open }, plan: PLAN });
    $(root, "[data-site]").textContent = credit(p, base);
    // Opens with half of it already in the ground.
    at = years.on ? p.tons.length * 0.5 : 1e9;
    if (m && built !== p.id) {
      // Its shape is worked out a step at a time, and its scene built after the next frame.
      await m.prepare(p.area, engine.twin<Fill>("landfill", { site: { start: p.start, tons: p.tons, design: p.design, open: p.open }, plan }).permit_m3);
      await afterFrame();
      // Another landfill may have come meanwhile.
      if (p !== next) return;
    }
    run();
  }, "filed", root);
  await m?.st.ready();
}
