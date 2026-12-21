/** One dot per record. Changing the question lights the records that survive it. */
import { FINDINGS, type Finding } from "../records";
import { $, fit, reduced, rng, seg, smooth } from "./lib";

/** Which dots stay lit: spread across the field, and the same ones every time. */
function pick(f: Finding) {
  const order = Array.from({ length: f.total }, (_, i) => i);
  const roll = rng(f.total * 31 + f.lit);
  for (let i = order.length - 1; i > 0; i--) {
    const j = Math.floor(roll() * (i + 1));
    [order[i], order[j]] = [order[j]!, order[i]!];
  }
  const lit = new Uint8Array(f.total);
  for (let i = 0; i < f.lit; i++) lit[order[i]!] = 1;
  return lit;
}

export default function figure(root: HTMLElement) {
  const canvas = $<HTMLCanvasElement>(root, "canvas");
  const g = canvas.getContext("2d")!;
  const colour = getComputedStyle(root).getPropertyValue("--chapter").trim() || "#3fd0b4";
  let f = FINDINGS[0]!;
  let lit = pick(f);
  let size = [0, 0, 1];
  let began = 0;
  let raf = 0;

  const draw = (t: number) => {
    const [w, h, ratio] = size as [number, number, number];
    if (!w) return;
    g.setTransform(ratio, 0, 0, ratio, 0, 0);
    g.clearRect(0, 0, w, h);
    // The largest square cell that still fits every dot.
    let cell = Math.sqrt((w * h) / f.total);
    while (Math.floor(w / cell) * Math.floor(h / cell) < f.total) cell *= 0.995;
    cell = Math.min(cell, 64);
    const cols = Math.min(f.total, Math.floor(w / cell));
    const rows = Math.ceil(f.total / cols);
    const x0 = (w - cols * cell) / 2 + cell / 2;
    const y0 = (h - rows * cell) / 2 + cell / 2;
    const r = Math.max(0.9, cell * 0.3);
    const few = f.lit < f.total * 0.2;
    const dot = (i: number, radius: number) => {
      const x = x0 + (i % cols) * cell;
      const y = y0 + Math.floor(i / cols) * cell;
      g.moveTo(x + radius, y);
      g.arc(x, y, radius, 0, Math.PI * 2);
    };
    // Every record first; then the ones that don't survive fade back.
    const fade = smooth(t * 1.6 - 0.35);
    g.fillStyle = `rgb(222 230 205 / ${0.62 - 0.45 * fade})`;
    g.beginPath();
    for (let i = 0; i < f.total; i++) if (!lit[i]) dot(i, r);
    g.fill();
    g.globalAlpha = 0.62 + 0.38 * fade;
    g.fillStyle = fade > 0.02 ? colour : "rgb(222 230 205)";
    g.beginPath();
    for (let i = 0; i < f.total; i++) if (lit[i]) dot(i, few ? r * (1 + 0.45 * fade) : r);
    g.fill();
    g.globalAlpha = 1;
    if (few && fade > 0) {
      g.globalAlpha = 0.22 * fade;
      g.fillStyle = colour;
      g.beginPath();
      for (let i = 0; i < f.total; i++) if (lit[i]) dot(i, Math.max(r * 3, 5));
      g.fill();
      g.globalAlpha = 1;
    }
  };
  const tick = (now: number) => {
    began ||= now;
    const t = Math.min(1, (now - began) / 1100);
    draw(t);
    raf = t < 1 ? requestAnimationFrame(tick) : 0;
  };
  const play = () => {
    cancelAnimationFrame(raf);
    began = 0;
    if (reduced) draw(1);
    else raf = requestAnimationFrame(tick);
  };
  fit(canvas, (w, h, ratio) => {
    size = [w, h, ratio];
    if (!raf) draw(1);
  });
  seg(root, "finding", (id) => {
    f = FINDINGS.find((x) => x.id === id)!;
    lit = pick(f);
    canvas.setAttribute("aria-label", f.alt);
    $(root, "[data-big]").innerHTML = f.big;
    $(root, "[data-text]").textContent = f.text;
    play();
  });
  play();
}
