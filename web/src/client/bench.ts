/** Makes the offer workbench live. The build has already drawn it complete for the starting offer. */
import { $, $$, onWidth } from "../figures/lib";
import { escape } from "../html";
import { big, count, curve, E124, FIELDS, offerPrice, pack, points, PRESETS, problems, profile, sweep, unpack, usd, type Frame, type Key, type Offer, type Point } from "../model";
import { answer } from "../workbench";
import type { Card, Envelope } from "../engine";
import { dial } from "./dial";
import { load } from "./engine";

const APPROVE = "Have the waste profiled and approved first, then switch this back on. A price for waste you can’t legally take isn’t worth much.";

export default async function bench(host: HTMLElement) {
  const root = $(host, "[data-bench]");
  const page = root.dataset.bench === "page";
  const engine = await load();
  const inputs = new Map($$<HTMLInputElement>(root, ".bench-in input").map((i) => [i.name as Key, i]));
  const approved = $(root, "[data-approved]");
  const live = $(root, "[data-live]");
  const refused = $(root, "[data-refused]");
  const answers = $(root, "[data-answers]");
  let offer: Offer = (page && unpack(location.hash)) || E124;
  let last: Envelope<Card> | undefined;

  /* ---------- The form ---------- */
  const fill = (skip?: Element | null) => {
    for (const [key, input] of inputs) {
      if (input === skip) continue;
      const v = Number(offer[key].replace(/,/g, ""));
      input.value = key === "tons" && Number.isFinite(v) ? count(v, 6) : offer[key];
    }
    approved.setAttribute("aria-pressed", String(offer.approved));
    const match = PRESETS.findIndex((p) => pack(p.offer) === pack(offer));
    for (const b of $$(root, "[data-preset]")) b.setAttribute("aria-pressed", String(Number(b.dataset.preset) === match));
  };
  const flag = (found: ReturnType<typeof problems>) => {
    for (const [key, input] of inputs) {
      const note = $(root, `#err-${key}`);
      const text = found[key];
      note.hidden = !text;
      note.textContent = text ?? "";
      if (text) input.setAttribute("aria-invalid", "true");
      else input.removeAttribute("aria-invalid");
    }
  };

  /* ---------- The answer ---------- */
  const price = dial(root, (v) => {
    offer = { ...offer, price: v.toFixed(2) };
    fill();
    soon();
  });
  let list: Point[] = [];
  let frame: Frame | undefined;
  let size: [number, number] = [0, 0];
  const plot = $(root, ".plot");
  const table = root.querySelector<HTMLElement>("[data-table]");
  const draw = () => {
    if (!last?.result || !size[0]) return;
    const drawn = curve(list, offer, last.result, ...size);
    plot.innerHTML = drawn.svg;
    frame = drawn.frame;
  };
  const say = (text: string) => {
    clearTimeout(spoken);
    spoken = window.setTimeout(() => (live.textContent = text), 900);
  };
  let spoken = 0;
  const update = () => {
    queued = 0;
    const found = problems(offer);
    flag(found);
    const wrong = Object.keys(found).length;
    root.classList.toggle("stale", wrong > 0);
    if (wrong) {
      say(`${wrong === 1 ? "One number needs" : `${wrong} numbers need`} fixing before there is an answer.`);
      return;
    }
    const e = engine.quote(profile(offer));
    last = e;
    $(root, "[data-json]").textContent = JSON.stringify(e, null, 2);
    const c = e.result;
    answers.hidden = !c;
    refused.hidden = !!c;
    if (!c) {
      const r = e.refusals[0];
      root.dataset.tone = "none";
      $(root, "[data-word]").textContent = "Not yet";
      $(root, "[data-why]").textContent = offer.approved ? (r?.cause ?? "The engine can’t price this offer.") : "It won’t price a load that has no waste approval on file.";
      const next = offer.approved ? escape(r?.next.why ?? e.next_actions[0]?.why ?? "Check the numbers and try again.") : APPROVE;
      refused.innerHTML = `${r ? `<p class="head no"><b>${escape(r.code)}</b><span class="exit">exit ${r.exit}</span></p>` : ""}<p>${next}</p>`;
      say(`Not yet. ${$(root, "[data-why]").textContent}`);
      return;
    }
    const a = answer(offer, e);
    root.dataset.tone = a.tone;
    $(root, "[data-word]").textContent = a.word;
    $(root, "[data-why]").textContent = a.sentence;
    $(root, "[data-advice]").innerHTML = a.advice;
    $(root, "[data-facts]").innerHTML = a.facts;
    $(root, "[data-price]").textContent = offerPrice(Number(profile(offer).price_per_st));
    price.show(c, Number(profile(offer).price_per_st));
    list = points(engine.quotes(sweep(offer)), offer);
    draw();
    if (table) table.innerHTML = rows(list);
    say(`${a.word}. ${a.sentence}`);
  };
  let queued = 0;
  function soon() {
    queued ||= requestAnimationFrame(update);
    const hash = pack(offer);
    const open = root.querySelector<HTMLAnchorElement>("[data-open]");
    if (open) open.href = `/quote/${hash}`;
    if (page) {
      clearTimeout(saved);
      saved = window.setTimeout(() => history.replaceState(null, "", hash), 350);
    }
  }
  let saved = 0;

  $(root, "form").addEventListener("submit", (event) => event.preventDefault());
  for (const [key, input] of inputs) {
    input.addEventListener("input", () => {
      offer = { ...offer, [key]: input.value };
      fill(input);
      soon();
    });
    // Up and down nudge a number, as they do in a spreadsheet.
    input.addEventListener("keydown", (event) => {
      const way = event.key === "ArrowUp" ? 1 : event.key === "ArrowDown" ? -1 : 0;
      const v = Number(input.value.replace(/,/g, ""));
      if (!way || !Number.isFinite(v)) return;
      event.preventDefault();
      const f = FIELDS[key];
      const step = (key === "tons" ? 5000 : key.startsWith("auf") ? 0.01 : 1) * (event.shiftKey ? 10 : 1);
      const next = Math.min(f.max, Math.max(f.min, v + way * step));
      offer = { ...offer, [key]: key.startsWith("auf") ? next.toFixed(2) : String(Number(next.toFixed(2))) };
      fill();
      soon();
    });
    input.addEventListener("blur", () => fill());
  }
  approved.addEventListener("click", () => {
    offer = { ...offer, approved: !offer.approved };
    fill();
    soon();
  });
  for (const b of $$(root, "[data-preset]"))
    b.addEventListener("click", () => {
      offer = PRESETS[Number(b.dataset.preset)]!.offer;
      fill();
      soon();
    });

  /* ---------- Reading the chart ---------- */
  const tip = $(root, ".tipbox");
  const probe = (x: number, width: number) => {
    const g = plot.querySelector<SVGGElement>(".probe");
    if (!frame || !g || !list.length) return;
    const at = (x / width) * size[0];
    const p = list.reduce((a, b) => (Math.abs(frame!.x(b.t) - at) < Math.abs(frame!.x(a.t) - at) ? b : a));
    const px = frame.x(p.t);
    const mid = (p.worst + p.best) / 2;
    g.setAttribute("visibility", "visible");
    g.querySelector("line")!.setAttribute("transform", `translate(${px} 0)`);
    g.querySelector("circle")!.setAttribute("transform", `translate(${px} ${frame.y(mid)})`);
    tip.hidden = false;
    const value = big(p.worst) === big(p.best) ? big(p.best) : `${big(p.worst)} to ${big(p.best)}`;
    tip.innerHTML = `Full in ${p.t} ${p.t === 1 ? "year" : "years"}<b>${value}</b>`;
    const share = px / size[0];
    tip.style.left = `${share * 100}%`;
    tip.style.translate = `${share > 0.72 ? "-100%" : share < 0.28 ? "0" : "-50%"} 0`;
  };
  const leave = () => {
    tip.hidden = true;
    plot.querySelector(".probe")?.setAttribute("visibility", "hidden");
  };
  plot.addEventListener("pointermove", (event) => probe(event.offsetX, plot.clientWidth));
  plot.addEventListener("pointerdown", (event) => probe(event.offsetX, plot.clientWidth));
  plot.addEventListener("pointerleave", leave);

  /* ---------- Taking it away ---------- */
  const flash = (b: HTMLElement, text: string) => {
    const span = b.querySelector("span") ?? b;
    const was = b.dataset.was ?? span.textContent!;
    b.dataset.was = was;
    span.textContent = text;
    live.textContent = text;
    setTimeout(() => (span.textContent = was), 1800);
  };
  const actions: Record<string, (b: HTMLElement) => unknown> = {
    link: (b) =>
      navigator.clipboard.writeText(`${location.origin}/quote/${pack(offer)}`).then(
        () => flash(b, "Link copied"),
        () => flash(b, "Couldn’t copy"),
      ),
    profile: (b) => {
      if (Object.keys(problems(offer)).length) return flash(b, "Fix the numbers first");
      const a = document.createElement("a");
      a.href = URL.createObjectURL(new Blob([`${JSON.stringify(profile(offer), null, 2)}\n`], { type: "application/json" }));
      a.download = "my-offer.json";
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 10_000);
      flash(b, "Saved my-offer.json");
    },
  };
  for (const b of $$(root, "[data-do]")) b.addEventListener("click", () => actions[b.dataset.do!]!(b));

  if (page)
    addEventListener("hashchange", () => {
      const o = unpack(location.hash);
      if (!o) return;
      offer = o;
      fill();
      soon();
    });
  fill();
  update();
  onWidth(plot, (w) => {
    size = [w, w < 520 ? 250 : page ? 330 : 290];
    draw();
  });
  live.textContent = "";
  clearTimeout(spoken);
  soon();
}

/** The chart's numbers, for anyone who would rather read them. */
const rows = (list: Point[]) =>
  list
    .filter((_, i) => i % 2 === 0)
    .map((p) => `<tr><th scope="row">${p.t}</th><td>${usd(p.worst, 0)}</td><td>${usd(p.best, 0)}</td></tr>`)
    .join("");
