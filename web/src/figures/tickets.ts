/** The synthetic month, replayed by the engine at either date. */
import { load } from "../client/engine";
import { escape } from "../html";
import { APRIL_1, APRIL_2, balance, FLAGS, month, type Balance, type Cut } from "../month";
import { icon } from "../parts";
import { $, $$, fmt, seg } from "./lib";

export default async function figure(root: HTMLElement) {
  const engine = await load();
  const { input, loads } = month(engine);
  const cache = new Map<Cut, Balance>();
  const at = (cut: Cut) => {
    if (!cache.has(cut)) cache.set(cut, balance(engine, input, cut));
    return cache.get(cut)!;
  };
  const read = (name: string, value: string, note?: string) => {
    const box = $(root, `[data-read="${name}"]`);
    $(box, "b").textContent = value;
    if (note) $(box, "span").textContent = note;
  };
  const buttons = $$<HTMLButtonElement>(root, "[data-load]");
  const panel = $(root, "[data-ticket]");
  const hint = panel.innerHTML;
  let cut: Cut = APRIL_1;
  let open = "";

  const card = () => {
    for (const b of buttons) b.setAttribute("aria-pressed", String(b.dataset.load === open));
    if (!open) {
      panel.innerHTML = hint;
      return;
    }
    const l = loads.find((x) => x.id === open)!;
    const f = at(cut).flags.find((x) => x.id === open);
    const fixed = cut === APRIL_2;
    const [name, text] = f
      ? [FLAGS[f.kind]!.name, FLAGS[f.kind]!.text]
      : fixed
        ? ["Corrected on April 2", `The scale read ${fmt(l.net)} pounds and operations had entered ${fmt(l.placed)}. The placed weight now matches. Switch back to April 1 and the old entry is still there.`]
        : ["Two tons too many", `The scale read ${fmt(l.net)} pounds, and operations entered ${fmt(l.placed)} as placed. That typo is the whole difference for the month.`];
    panel.innerHTML = `<p class="ticket-id"><b>${escape(l.id)}</b><span>March ${l.day} · ${escape(l.vehicle)} · ${fmt(l.net)} lb</span></p><h4 class="${f ? "flagged" : fixed ? "fixed" : "typo"}">${icon(f ? "flag" : fixed ? "check" : "scale")}${escape(name)}</h4><p>${escape(text)}</p>`;
  };
  const show = () => {
    const b = at(cut);
    root.dataset.cut = cut === APRIL_2 ? "after" : "before";
    read("out", `${fmt(b.placed, 2)} tons`, cut === APRIL_2 ? "after one correction" : "as operations recorded it");
    read("gap", b.gap ? `${fmt(b.gap, 2)} tons` : "0.00 tons", b.gap ? `all of it on March ${b.days.find((d) => d.gap)!.day}` : "every day balances");
    for (const d of b.days) root.querySelector(`[data-day="${d.day}"]`)?.classList.toggle("off", d.gap !== 0);
    card();
  };
  seg(root, "cut", (v) => {
    cut = v as Cut;
    show();
  });
  for (const b of buttons)
    b.addEventListener("click", () => {
      open = open === b.dataset.load ? "" : b.dataset.load!;
      card();
    });
  show();
}
