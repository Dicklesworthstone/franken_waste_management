/** A four-ticket ledger, an altered weight, and what the offline verifier says about each way of hiding it. */
import { bundle, chain, type Cover, type Link, type Ticket } from "./bundle";
import type { Engine } from "./engine";
import { escape } from "./html";
import { icon } from "./parts";

const TICKETS: Ticket[] = [
  { id: "T-0070", vehicle: "TRUCK-11", net_lb: 21_340 },
  { id: "T-0071", vehicle: "TRUCK-04", net_lb: 19_860 },
  { id: "T-0072", vehicle: "TRUCK-09", net_lb: 18_500 },
  { id: "T-0073", vehicle: "TRUCK-02", net_lb: 20_120 },
];
const TARGET = 2;
export const HONEST = TICKETS[TARGET]!.net_lb;
/** Each cover-up builds on the one before it. */
export const STEPS = ["manifest", "journal", "receipts"] as const;

let honest: Promise<Link[]> | undefined;
export interface Attempt {
  links: string;
  ruling: string;
  /** Whether the checker caught it, missed it, or had nothing to find. */
  state: "caught" | "missed" | "clean";
  code?: string;
}
/** Writes the export with ticket T-0072 at `net` pounds and the first `done` cover-ups, then has it checked. */
export async function attempt(engine: Engine, net: number, done: number): Promise<Attempt> {
  const was = await (honest ??= chain(TICKETS));
  const changed = net !== HONEST;
  const cover: Cover = { manifest: changed && done > 0, journal: changed && done > 1, receipts: changed && done > 2 };
  const now = changed ? await chain(TICKETS.map((t, i) => (i === TARGET ? { ...t, net_lb: net } : t))) : was;
  const e = engine.verify(await bundle(was, now, cover));
  const code = e.refusals[0]?.code;
  const written = cover.journal ? now : was;
  const links = written
    .map((l, i) => {
      const moved = l.root !== was[i]!.root;
      const t = now[i]!.ticket;
      const edited = i === TARGET && changed;
      return `<li class="${edited ? "edited" : ""}${moved ? " moved" : ""}"><span class="ticketno">${escape(t.id)}</span><b>${t.net_lb.toLocaleString("en-US")} lb</b><code>${l.root.slice(7, 15)}…</code>${edited ? "<em>altered</em>" : moved ? "<em>new hash</em>" : ""}</li>`;
    })
    .join("");
  const state = code ? "caught" : changed ? "missed" : "clean";
  const text = !changed
    ? "Four tickets, four hashes and four receipts, and they all agree. Now lower the weight."
    : !cover.manifest
      ? "A file no longer matches its checksum. The checker stops at the first one."
      : !cover.journal
        ? "The file list looks right, but the ticket is stored under the hash of its old contents."
        : !cover.receipts
          ? "The ledger agrees with itself again. It doesn’t agree with the receipt the hauler was given."
          : "It passes. Someone who rewrites every copy leaves nothing to compare, which is why receipts go to the other company as the loads come in.";
  const line = { caught: ["cross", "Caught."], missed: ["flag", "Not caught."], clean: ["check", "Nothing to report."] } as const;
  const ruling = `<p class="head ${code ? "no" : "yes"}"><b>${code ?? "Verified"}</b><span class="exit">exit ${e.exit}</span></p><p class="verdictline">${icon(line[state][0])}<strong>${line[state][1]}</strong></p><p>${text}</p>`;
  return { links, ruling, state, code };
}
