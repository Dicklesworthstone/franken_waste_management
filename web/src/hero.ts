/** What the hero's console says, shared by the build and the page. */
import type { Card } from "./engine";
import { big, mid } from "./model";

/** Years of site life behind each of the console's three choices. */
export const LIVES: Record<string, [lo: string, hi: string]> = { short: ["5", "8"], unsure: ["8", "20"], long: ["20", "40"] };

/** Worst and best case, short enough for the console. */
export function heroLine(c: Card) {
  const money = (v: number) => v === 0 ? "<b>break-even</b>" : `<b class="${v < 0 ? "neg" : "pos"}">${v < 0 ? "" : "+"}${big(v)}</b>`;
  return `${money(mid(c.net_pv.worst))} at worst, ${money(mid(c.net_pv.best))} at best`;
}
