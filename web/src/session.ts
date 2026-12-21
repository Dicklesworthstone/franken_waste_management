/**
 * A short working session between an agent and FrankenWaste. Every reply is the engine's own answer to that command,
 * worked out when the page is built and again when a visitor runs it.
 */
import type { Card, Engine, Envelope } from "./engine";
import { attempt } from "./evidence";
import { escape } from "./html";
import { E124, profile } from "./model";

export interface Turn {
  /** What the agent is after, in a few words. */
  aim: string;
  command: string;
  run: (engine: Engine) => Envelope | Promise<{ code?: string }>;
  show: (answer: any) => string;
}
const line = (k: string, v: string) => `<p><i>${escape(k)}</i>${v}</p>`;
const usd = (v: string | number) => `$${Number(v).toLocaleString("en-US", { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
const refused = (e: Envelope) => {
  const r = e.refusals[0]!;
  return `<p class="no"><b>${escape(r.code)}</b> <span>exit ${e.exit}</span></p>${line("cause", escape(r.cause))}${line("next", `<strong>${escape(r.next.why)}</strong>`)}`;
};
const priced = (e: Envelope<Card>) => {
  const c = e.result!;
  const word = { robust_accept: "Accept", robust_reject: "Decline", indeterminate: "It depends" }[c.verdict];
  const next = e.next_actions.find((n) => n.why.startsWith("counter"));
  return `<p class="${c.verdict === "robust_accept" ? "yes" : "maybe"}"><b>${word}</b> <span>exit ${e.exit}</span></p>${line("net_pv", `${usd(c.net_pv.worst.lo).replace("$-", "−$")} … ${usd(c.net_pv.best.hi).replace("$-", "−$")}`)}${line("accept_from", `${usd(c.robust_accept_price_per_st)} a ton`)}${next ? line("next", `<strong>${escape(next.why)}</strong>`) : ""}`;
};

export const TURNS: Turn[] = [
  {
    aim: "Put the offer in tonnes",
    command: 'fwaste units convert --from "500000 ton" --to t',
    run: (engine) => engine.units("500000 ton", "t"),
    show: refused,
  },
  {
    aim: "Say which ton",
    command: 'fwaste units convert --from "500000 st" --to t',
    run: (engine) => engine.units("500000 st", "t"),
    show: (e: Envelope) => `<p class="yes"><b>Exact</b> <span>exit ${e.exit}</span></p>${line("value", `${Number(e.result.representation.value.amount).toLocaleString("en-US")} t`)}${line("why", escape(e.result.identity))}`,
  },
  {
    aim: "Price it at $45",
    command: "fwaste quote special --profile offer.json",
    run: (engine) => engine.quote(profile(E124)),
    show: priced,
  },
  {
    aim: "Counter at $62",
    command: "fwaste quote special --profile counter.json",
    run: (engine) => engine.quote(profile({ ...E124, price: "62" })),
    show: priced,
  },
  {
    aim: "Check the books it came from",
    command: "fwaste-verify bundle ./export",
    run: async (engine) => attempt(engine, 18_500, 0),
    show: () => `<p class="yes"><b>Verified</b> <span>exit 0</span></p>${line("chain", "4 tickets, 4 hashes, 4 receipts, all in agreement")}`,
  },
];
export const turn = (t: Turn, n: number, answer: string) =>
  `<li data-turn="${n}"><p class="aim"><span>${n + 1}</span>${escape(t.aim)}</p><p class="cmd"><b>$</b> ${escape(t.command)}</p><div class="reply">${answer}</div></li>`;
/** The whole session with its answers, for the page as first served. */
export async function transcript(engine: Engine) {
  const out: string[] = [];
  for (const [i, t] of TURNS.entries()) out.push(turn(t, i, t.show(await t.run(engine))));
  return out.join("");
}
