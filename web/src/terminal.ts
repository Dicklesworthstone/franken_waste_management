/** The conversion terminal: what the engine answered, laid out for a person. */
import type { Envelope } from "./engine";
import { escape } from "./html";

export const TRIES: [from: string, to: string][] = [
  ["12.5 ton", "t"],
  ["12.5 st", "t"],
  ["40 cy", "m3"],
  ["40 cy loose", "cy in_place"],
  ["20 st", "cy"],
  ["1000 kg dry", "lb"],
];

const amount = (q: { amount: string; unit: string; basis: string }) =>
  `<b>${escape(q.amount)}</b> ${escape(q.unit)}${q.basis === "as_stated" ? "" : ` <i>${escape(q.basis.replace("_", " "))}</i>`}`;

export function refusalOutput(e: Envelope): string {
  const refused = e.refusals[0];
  const exit = `<span class="exit">exit ${e.exit}</span>`;
  if (refused) {
    const argv = refused.next.argv.length ? `<code>${escape(refused.next.argv.join(" "))}</code>` : "";
    return `<p class="head no"><b>${escape(refused.code)}</b>${exit}</p><dl><dt>Problem</dt><dd>${escape(refused.cause)}</dd><dt>Next</dt><dd>${escape(refused.next.why)}${argv}</dd></dl>`;
  }
  const r = e.result?.representation;
  if (!r) return `<p class="head ask"><b>Not a conversion it knows</b>${exit}</p><dl><dt>Next</dt><dd>${escape(e.next_actions[0]?.why ?? "Try one of the examples above.")}</dd></dl>`;
  if (r.kind === "point") return `<p class="head yes"><b>Exact</b>${exit}</p><p class="value">${amount(r.value)}</p>`;
  return `<p class="head yes"><b>Guaranteed between</b>${exit}</p><p class="value">${amount(r.lo)}<span>and</span>${amount(r.hi)}</p><p class="aside">Some conversions never come out even, so the answer is the two decimals on either side.</p>`;
}
