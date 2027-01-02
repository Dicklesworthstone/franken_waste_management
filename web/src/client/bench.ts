/** Makes the offer workbench live. The build has already drawn it complete for the starting offer. */
import { $, $$, onWidth } from "../figures/lib";
import { big, count, curve, E124, FIELDS, offerPrice, pack, plain, points, PRESETS, problems, profile, sweep, unpack, usd, type Frame, type Key, type Offer, type Point } from "../model";
import { answer, quoteCommand } from "../workbench";
import { fileJSON, type Card, type Envelope } from "../engine";
import { dial } from "./dial";
import { load } from "./engine";
import { timingPanel } from "./timing";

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
  const tools = $(root, ".bench-tools");
  const response = $(root, "[data-response]");
  const review = $(root, "[data-review]");
  const chartTable = root.querySelector<HTMLElement>("[data-chart-table]");
  const open = root.querySelector<HTMLAnchorElement>("[data-open]");
  let offer: Offer = (page && unpack(location.hash)) || E124;
  let last: Envelope<Card> | undefined;

  /* ---------- The form ---------- */
  const fill = (skip?: Element | null) => {
    for (const [key, input] of inputs) {
      if (input === skip) continue;
      const v = plain(offer[key]);
      input.value = key === "tons" && /^\d+(\.\d{1,6})?$/.test(v) && Number(v) <= FIELDS.tons.max
        ? count(Number(v), 6) : offer[key];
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
    // The same self-contained SVG is used by the static page. Parse it
    // separately so an invalid chart cannot replace the surrounding HTML.
    const svg = new DOMParser().parseFromString(drawn.svg, "image/svg+xml").documentElement;
    if (!(svg instanceof SVGSVGElement)) throw Error("The quote chart is not valid SVG.");
    plot.replaceChildren(document.importNode(svg, true));
    frame = drawn.frame;
  };
  const say = (text: string) => {
    clearTimeout(spoken);
    spoken = window.setTimeout(() => (live.textContent = text), 900);
  };
  let spoken = 0;
  let saved = 0;
  const update = () => {
    queued = 0;
    const found = problems(offer);
    flag(found);
    const wrong = Object.keys(found).length;
    response.hidden = tools.hidden = wrong > 0;
    if (wrong) {
      const why = `${wrong === 1 ? "One number needs" : `${wrong} numbers need`} fixing before there is an answer.`;
      root.dataset.tone = "none";
      $(root, "[data-word]").textContent = "Check the offer";
      $(root, "[data-why]").textContent = why;
      $(root, "[data-json]").textContent = $(root, "[data-command]").textContent = "";
      refused.hidden = answers.hidden = true;
      if (chartTable) chartTable.hidden = true;
      if (open) open.removeAttribute("href");
      if (page) {
        // A reload must still ask for the missing inputs, never fall back to the approved example.
        const draft = { ...offer };
        for (const key of Object.keys(found) as Key[]) draft[key] = "";
        history.replaceState(null, "", pack(draft));
      }
      say(why);
      return;
    }
    const p = profile(offer);
    const e = engine.quote(p);
    last = e;
    timing?.(e.result ? { profile: p, cut: e.as_of } : undefined);
    response.inert = tools.inert = false;
    const hash = pack(offer);
    if (open) open.href = `/quote/${hash}`;
    if (page) saved = window.setTimeout(() => history.replaceState(null, "", hash), 350);
    $(root, "[data-json]").textContent = JSON.stringify(e, null, 2);
    $(root, "[data-command]").textContent = quoteCommand(e.as_of);
    const c = e.result;
    review.hidden = !c;
    if (chartTable) chartTable.hidden = !c;
    answers.hidden = !c;
    refused.hidden = !!c;
    if (!c) {
      const r = e.refusals[0];
      root.dataset.tone = "none";
      $(root, "[data-word]").textContent = "Not yet";
      $(root, "[data-why]").textContent = offer.approved ? (r?.cause ?? "The engine can’t price this offer.") : "It won’t price a load that has no waste approval on file.";
      const next = offer.approved ? (r?.next.why ?? e.next_actions[0]?.why ?? "Check the numbers and try again.") : APPROVE;
      refused.replaceChildren();
      if (r) {
        const head = document.createElement("p");
        head.className = "head no";
        const code = document.createElement("b");
        code.textContent = r.code;
        const exit = document.createElement("span");
        exit.className = "exit";
        exit.textContent = `exit ${r.exit}`;
        head.append(code, exit);
        refused.append(head);
      }
      const action = document.createElement("p");
      action.textContent = next;
      refused.append(action);
      say(`Not yet. ${$(root, "[data-why]").textContent}`);
      return;
    }
    const a = answer(offer, e);
    root.dataset.tone = a.tone;
    $(root, "[data-word]").textContent = a.word;
    $(root, "[data-why]").textContent = a.sentence;
    $(root, "[data-advice]").replaceChildren(...a.lines.map(adviceLine));
    $(root, "[data-facts]").replaceChildren(...a.facts.map(([label, value, note]) => fact(label, value, note)));
    $(root, "[data-price]").textContent = offerPrice(Number(profile(offer).price_per_st));
    price.show(c, Number(profile(offer).price_per_st));
    list = points(engine.quotes(sweep(offer)), offer);
    draw();
    if (table) table.replaceChildren(...rows(list));
    say(`${a.word}. ${a.sentence}`);
  };
  let queued = 0;
  function soon() {
    // A click in the same frame as an edit must never save the previous quote.
    last = undefined;
    timing?.();
    response.inert = tools.inert = true;
    clearTimeout(saved);
    queued ||= requestAnimationFrame(update);
  }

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
      const v = Number(plain(input.value));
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
    const amount = document.createElement("b");
    amount.textContent = value;
    tip.replaceChildren(`Full in ${p.t} ${p.t === 1 ? "year" : "years"}`, amount);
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
  const download = (button: HTMLElement, name: string, body: unknown) => {
    const a = document.createElement("a");
    a.href = URL.createObjectURL(new Blob([fileJSON(body)], { type: "application/json" }));
    a.download = name;
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 10_000);
    flash(button, `Saved ${name}`);
  };
  const timing = page ? timingPanel(root, engine, download) : undefined;
  const actions: Record<string, (b: HTMLElement) => unknown> = {
    link: (b) =>
      navigator.clipboard.writeText(`${location.origin}/quote/${pack(offer)}`).then(
        () => flash(b, "Link copied"),
        () => flash(b, "Couldn’t copy"),
      ),
    profile: (b) => download(b, "my-offer.json", profile(offer)),
    answer: (b) => download(b, "my-quote.json", last),
  };
  for (const b of $$(root, "[data-do]")) b.addEventListener("click", () => {
    if (last) actions[b.dataset.do!]!(b);
  });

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
}

/** The only formatting in a line of advice is the emphasis around a price. */
function adviceLine(line: string) {
  const li = document.createElement("li");
  for (const [i, part] of line.split("**").entries()) {
    if (i % 2 === 0) li.append(part);
    else {
      const price = document.createElement("strong");
      price.textContent = part;
      li.append(price);
    }
  }
  return li;
}

function fact(label: string, value: string, note: string) {
  const entry = document.createElement("div");
  const title = document.createElement("dt");
  const amount = document.createElement("dd");
  const detail = document.createElement("dd");
  title.textContent = label;
  amount.textContent = value;
  detail.className = "note";
  detail.textContent = note;
  entry.append(title, amount, detail);
  return entry;
}

/** The chart's numbers, for anyone who would rather read them. */
const rows = (list: Point[]) =>
  list
    .filter((_, i) => i % 2 === 0)
    .map((p) => {
      const row = document.createElement("tr");
      const year = document.createElement("th");
      year.scope = "row";
      year.textContent = String(p.t);
      row.append(year);
      row.insertCell().textContent = usd(p.worst, 0);
      row.insertCell().textContent = usd(p.best, 0);
      return row;
    });
