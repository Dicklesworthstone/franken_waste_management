/** Every price against every density. Point anywhere to read the engine's answer there, and take it to the calculator. */
import { load } from "../client/engine";
import { E124, big, mid, pack, tone, usd, WORD, type Offer } from "../model";
import { edges, PACK, PRICE, priceMap, sweepPack, type Edge, type MapFrame } from "../pricemap";
import { profile } from "../model";
import { $, clamp, onWidth, range, seg } from "./lib";
import { LIVES } from "../hero";

export default async function (root: HTMLElement) {
  const engine = await load();
  const plot = $(root, "[data-map]");
  const word = $(root, "[data-word]");
  const where = $(root, "[data-where]");
  const net = $(root, "[data-net]");
  const open = $<HTMLAnchorElement>(root, "[data-openoffer]");
  const box = $(root, "[data-mapread]");
  let width = plot.clientWidth;
  let list: Edge[] = [];
  let frame: MapFrame;
  let life = LIVES.unsure!;
  let margin = 32;
  const at = { price: 45, pack: 0.4 };

  const offer = (): Offer => {
    const d = at.pack.toFixed(2);
    return { ...E124, price: at.price.toFixed(2), aufLo: d, aufHi: d, lifeLo: life[0], lifeHi: life[1], margin: String(margin) };
  };
  const paint = () => {
    const r = priceMap(list, width, width < 560 ? 340 : 440, at);
    frame = r.frame;
    plot.innerHTML = r.svg;
  };
  const ask = () => {
    const o = offer();
    const c = engine.quote(profile(o)).result!;
    const t = tone(c);
    box.dataset.tone = t;
    word.textContent = WORD[t];
    where.textContent = `${usd(at.price)} a ton, packed to ${at.pack.toFixed(2)} tons per yd³`;
    const money = (v: number) => `<b class="${v < 0 ? "neg" : "pos"}">${v < 0 ? "" : "+"}${big(v)}</b>`;
    net.innerHTML = `${money(mid(c.net_pv.worst))} at worst<br>${money(mid(c.net_pv.best))} at best`;
    open.href = `/quote/${pack(o)}`;
  };
  const sweep = () => {
    list = edges(engine.quotes(sweepPack(life, String(margin))));
    paint();
    ask();
  };
  let queued = 0;
  const move = () =>
    (queued ||= requestAnimationFrame(() => {
      queued = 0;
      paint();
      ask();
    }));

  /* ---------- Pointing ---------- */
  const read = (event: PointerEvent) => {
    const r = plot.getBoundingClientRect();
    const scale = width / r.width;
    at.price = clamp(Math.round(frame.price((event.clientX - r.left) * scale)), PRICE[0], PRICE[1]);
    at.pack = clamp(Math.round(frame.pack((event.clientY - r.top) * scale) * 50) / 50, PACK[0] + 0.01, PACK[1]);
    move();
  };
  let held = false;
  plot.addEventListener("pointerdown", (event) => {
    held = true;
    plot.setPointerCapture(event.pointerId);
    read(event);
  });
  plot.addEventListener("pointermove", (event) => {
    if (held || event.pointerType === "mouse") read(event);
  });
  for (const end of ["pointerup", "pointercancel"] as const) plot.addEventListener(end, () => (held = false));
  plot.addEventListener("keydown", (event) => {
    const step = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, 0.02], ArrowDown: [0, -0.02] }[event.key];
    if (!step) return;
    event.preventDefault();
    at.price = clamp(at.price + step[0]!, PRICE[0], PRICE[1]);
    at.pack = clamp(Math.round((at.pack + step[1]!) * 100) / 100, PACK[0] + 0.01, PACK[1]);
    move();
  });

  seg(root, "maplife", (v) => {
    life = LIVES[v]!;
    sweep();
  });
  range(root, "mapmargin", (v) => `$${v}`, (v) => {
    margin = v;
    sweep();
  });
  list = edges(engine.quotes(sweepPack(life, String(margin))));
  onWidth(plot, (w) => {
    width = w;
    paint();
  });
  ask();
}
