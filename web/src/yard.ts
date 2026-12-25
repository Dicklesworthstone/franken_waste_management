/** What a cubic yard is worth today, by how long the site has left: the margin, discounted from the year it fills. */
import { ticks } from "./model";

export const END = 50;
export const worth = (margin: number, percent: number, t: number) => margin / (1 + percent / 100) ** t;
const usd = (v: number) => `$${v.toFixed(2)}`;

/** The curve as SVG, and the year under a point `px` from its left edge. */
export function yard(w: number, year: number, margin: number, percent: number) {
  const phone = w < 560;
  const h = phone ? 290 : 340;
  const pad = { l: 44, r: 16, t: 28, b: 42 };
  const top = margin * 1.12;
  const at = (t: number) => worth(margin, percent, t);
  const x = (t: number) => pad.l + (t / END) * (w - pad.l - pad.r);
  const y = (v: number) => pad.t + (1 - v / top) * (h - pad.t - pad.b);
  const f = (n: number) => n.toFixed(1);
  // Named for its width, as the page holds a drawing for each of three (home.ts).
  const fill = `yardfill${Math.round(w)}`;
  const pts: string[] = [];
  for (let t = 0; t <= END; t += 0.5) pts.push(`${f(x(t))} ${f(y(at(t)))}`);
  const line = `M${pts.join("L")}`;
  const right = x(year) < w * 0.62;
  const nx = f(x(year) + (right ? 16 : -16));
  const years = `${year} ${year === 1 ? "year" : "years"} left`;
  const rules = ticks(0, top, 4).map(
    (v) =>
      `<line class="${v ? "grid" : "zero"}" x1="${pad.l}" x2="${w - pad.r}" y1="${f(y(v))}" y2="${f(y(v))}"/><text x="${pad.l - 9}" y="${f(y(v) + 4)}" text-anchor="end">$${v}</text>`,
  );
  const labels = ticks(0, END, phone ? 5 : 10).map((t) => `<text x="${f(x(t))}" y="${h - pad.b + 19}" text-anchor="middle">${t}</text>`);
  return {
    svg: `<svg class="yard" viewBox="0 0 ${w} ${h}" role="slider" tabindex="0" aria-label="Years until the site is full" aria-valuemin="0" aria-valuemax="${END}" aria-valuenow="${year}" aria-valuetext="${usd(at(year))} a cubic yard with ${years}"><defs><linearGradient id="${fill}" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="currentColor" stop-opacity=".28"/><stop offset="1" stop-color="currentColor" stop-opacity="0"/></linearGradient></defs>${rules.join("")}${labels.join("")}<text class="axis" x="${f((pad.l + w - pad.r) / 2)}" y="${h - 4}" text-anchor="middle">Years until the site is full</text><path d="${line}L${f(x(END))} ${f(y(0))}L${f(x(0))} ${f(y(0))}Z" fill="url(#${fill})"/><path class="stroke" d="${line}"/><line class="drop" x1="${f(x(year))}" x2="${f(x(year))}" y1="${f(y(at(year)))}" y2="${f(y(0))}"/><circle class="halo" cx="${f(x(year))}" cy="${f(y(at(year)))}" r="13"/><circle class="knob" cx="${f(x(year))}" cy="${f(y(at(year)))}" r="6.5"/><text class="big" x="${nx}" y="${f(y(at(year)) - 14)}" text-anchor="${right ? "start" : "end"}">${usd(at(year))}<tspan class="small" x="${nx}" dy="18">with ${years}</tspan></text></svg>`,
    yearAt: (px: number) => Math.min(END, Math.max(0, Math.round(((px - pad.l) / (w - pad.l - pad.r)) * END))),
  };
}
