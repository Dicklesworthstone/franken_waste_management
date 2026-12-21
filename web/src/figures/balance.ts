/** The weighbridge: drag the closing year and the same job tips from a loss to a gain. */
import { balance, LIFE, verdict, type Weights } from "../balance";
import { load } from "../client/engine";
import { E124, mid, profile } from "../model";
import { $, onWidth, range, reduced } from "./lib";

export default async function (root: HTMLElement) {
  const engine = await load();
  const p = profile(E124);
  const years = Array.from({ length: LIFE.max - LIFE.min + 1 }, (_, i) => LIFE.min + i);
  const weights: Weights[] = engine.quotes(years.map((t) => ({ ...p, life_years: { lo: String(t), hi: String(t) } }))).map((e) => {
    const earns = mid(e.result!.offer_pv);
    return { earns, space: earns - mid(e.result!.net_pv.worst) };
  });
  const plot = $(root, "[data-scales]");
  const said = $(root, "[data-said]");
  let width = plot.clientWidth;
  let shown: Weights = weights[LIFE.start - LIFE.min]!;
  let frame = 0;
  const paint = () => (plot.innerHTML = balance(width, shown));
  /** The beam swings to its new place. */
  const swing = (to: Weights) => {
    cancelAnimationFrame(frame);
    const from = shown;
    const start = performance.now();
    const step = (now: number) => {
      const t = reduced ? 1 : Math.min(1, (now - start) / 420);
      const ease = 1 - (1 - t) ** 3;
      shown = { earns: to.earns, space: from.space + (to.space - from.space) * ease };
      paint();
      if (t < 1) frame = requestAnimationFrame(step);
    };
    step(start);
  };
  range(root, "years", (v) => `${v} years`, (v) => {
    const to = weights[v - LIFE.min]!;
    swing(to);
    said.innerHTML = verdict(to, v);
  });
  onWidth(plot, (w) => {
    width = w;
    paint();
  });
}
