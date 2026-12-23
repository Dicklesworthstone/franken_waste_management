/** A four-ticket ledger, an altered weight, and what the offline verifier says about each way of hiding it. */
import { bundle, chain, object, type Cover, type Link, type Ticket } from "./bundle";
import type { Engine, Envelope } from "./engine";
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

/** Only explain a fault the verifier actually found. An unreadable journal can also return 530. */
export function confirms(e: Envelope, was: Link[], now: Link[], cover: Cover): boolean {
  if (e.verb !== "verify.bundle" || was.length !== TICKETS.length || now.length !== TICKETS.length) return false;
  const original = was[TARGET]!;
  const edit = now[TARGET]!;
  if (edit.digest === original.digest || cover.receipts) {
    const r = e.result;
    return e.ok && e.exit === 0 && e.refusals.length === 0 && r?.head === now.at(-1)!.root &&
      r.journal_entries === now.length && r.payloads_verified === now.length && r.receipts === now.length &&
      Array.isArray(r.unattested) && r.unattested.length === 0;
  }
  const refusal = e.refusals[0];
  if (e.ok || e.exit !== 8 || e.refusals.length !== 1 || refusal?.exit !== e.exit) return false;
  const findings = refusal.evidence;
  if (cover.journal) {
    return refusal.code === "FWASTE-REF-531" && findings.length === now.length - TARGET &&
      was.slice(TARGET).every((link, i) => findings.some((message) =>
        message.startsWith(`receipt seq ${TARGET + i}:`) && message.includes(link.root) && message.includes(now[TARGET + i]!.root)));
  }
  const path = object(original) + ": ";
  return refusal.code === "FWASTE-REF-530" && findings.length === (cover.manifest ? 1 : 2) &&
    findings.every((message) => message.startsWith(path)) &&
    findings.some((message) => message.includes(edit.digest) && message.includes(original.digest)) &&
    (cover.manifest || findings.some((message) => message.includes("manifest")));
}

/** Writes the export with ticket T-0072 at `net` pounds and the first `done` cover-ups, then has it checked. */
export async function attempt(engine: Engine, net: number, done: number): Promise<Attempt> {
  const was = await (honest ??= chain(TICKETS));
  const changed = net !== HONEST;
  const cover: Cover = { manifest: changed && done > 0, journal: changed && done > 1, receipts: changed && done > 2 };
  const now = changed ? await chain(TICKETS.map((t, i) => (i === TARGET ? { ...t, net_lb: net } : t))) : was;
  const e = engine.verify(await bundle(was, now, cover));
  if (!confirms(e, was, now, cover)) throw Error("The verifier did not confirm the four-ticket example. Check the engine and ledger format.");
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
      ? "The ticket no longer matches its checksum or the hash recorded in the ledger."
      : !cover.journal
        ? "The file list looks right, but the ticket is stored under the hash of its old contents."
        : !cover.receipts
          ? "The ledger agrees with itself again. It doesn’t agree with the receipt the hauler was given."
          : "It passes. Someone who rewrites every copy leaves nothing to compare, which is why receipts go to the other company as the loads come in.";
  const line = { caught: ["cross", "Caught."], missed: ["flag", "Not caught."], clean: ["check", "Nothing to report."] } as const;
  const ruling = `<p class="head ${code ? "no" : "yes"}"><b>${code ?? "Verified"}</b><span class="exit">exit ${e.exit}</span></p><p class="verdictline">${icon(line[state][0])}<strong>${line[state][1]}</strong></p><p>${text}</p>`;
  return { links, ruling, state, code };
}
