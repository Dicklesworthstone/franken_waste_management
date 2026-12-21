/** A weighbridge for one job: what it earns on one side, what its space would earn on the other. One block is $1 million. */
import { big } from "./model";

export const LIFE = { min: 2, max: 40, start: 8 };
export interface Weights {
  /** Dollars, in today's money. */
  earns: number;
  space: number;
}
const f = (n: number) => n.toFixed(1);

/** Blocks stacked from the pan up, the last one as tall as the part of a million that is left. */
function stack(usd: number, cls: string, size: number, columns: number) {
  const gap = 3;
  const whole = usd / 1e6;
  let s = "";
  for (let i = 0; i < Math.ceil(whole); i++) {
    const part = Math.min(1, whole - i);
    const col = i % columns;
    const row = Math.floor(i / columns);
    const x = (col - columns / 2) * (size + gap) + gap / 2;
    s += `<rect class="${cls}" x="${f(x)}" y="${f(-(row + part) * size - row * gap - 5)}" width="${size}" height="${f(size * part)}" rx="${Math.min(3.5, size * 0.2)}"/>`;
  }
  return s;
}

export function balance(w: number, { earns, space }: Weights) {
  const phone = w < 640;
  const h = phone ? 300 : 372;
  const size = phone ? 15 : 25;
  const columns = phone ? 7 : 8;
  const net = earns - space;
  const tilt = Math.max(-1, Math.min(1, net / 14e6)) * (phone ? 10 : 8);
  const arm = Math.min(w * 0.27, 330);
  const cx = w / 2;
  const cy = phone ? 118 : 128;
  const rad = (-tilt * Math.PI) / 180;
  const drop = phone ? 96 : 128;
  const pan = phone ? 68 : 122;
  const side = (dir: -1 | 1, usd: number, cls: string, name: string) => {
    const x = cx + dir * arm * Math.cos(rad);
    const y = cy + dir * arm * Math.sin(rad);
    return `<g transform="translate(${f(x)} ${f(y)})"><path class="cord" d="M0 0L${-pan} ${drop}M0 0L${pan} ${drop}"/><g transform="translate(0 ${drop})">${stack(usd, cls, size, columns)}<rect class="pan" x="${-pan - 6}" y="-3" width="${pan * 2 + 12}" height="7" rx="3.500"/><text class="sum" y="${phone ? 30 : 36}" text-anchor="middle">${big(usd)}</text><text y="${phone ? 48 : 58}" text-anchor="middle">${name}</text></g></g>`;
  };
  const said = `The job earns ${big(earns)}. The space it uses would earn ${big(space)}.`;
  return `<svg class="scales ${net < 0 ? "short" : "ahead"}" viewBox="0 0 ${Math.round(w)} ${h}" role="img" aria-label="${said}"><path class="post" d="M${f(cx)} ${cy}V${h - 26}M${f(cx - 46)} ${h - 26}H${f(cx + 46)}"/><path class="beam" d="M${f(cx - arm * Math.cos(rad))} ${f(cy - arm * Math.sin(rad))}L${f(cx + arm * Math.cos(rad))} ${f(cy + arm * Math.sin(rad))}"/><circle class="pivot" cx="${f(cx)}" cy="${cy}" r="${phone ? 7 : 9}"/>${side(-1, earns, "cash", "the job earns")}${side(1, space, "room", "its space would earn")}</svg>`;
}
export const verdict = ({ earns, space }: Weights, years: number) => {
  const net = earns - space;
  return net < 0
    ? `Full in ${years} ${years === 1 ? "year" : "years"}: the job <b class="neg">loses ${big(-net)}</b>.`
    : `Full in ${years} years: the job <b class="pos">makes ${big(net)}</b>.`;
};
