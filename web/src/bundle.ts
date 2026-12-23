/**
 * Writes a small ledger export the way `fwaste-ledger` does, so that the real offline verifier has something to check:
 * MANIFEST.sha256, a hash-chained journal.jsonl, content-addressed payloads and receipts.jsonl. The record format is
 * described at the top of crates/fwaste-verify/src/lib.rs.
 */
import type { Files } from "./wasi";

const utf8 = new TextEncoder();
// Journal v1 uses one domain for effect bytes, regardless of the kind of ticket.
const payloadKind = "effect-payload";
const hex = (raw: ArrayBuffer) => [...new Uint8Array(raw)].map((b) => b.toString(16).padStart(2, "0")).join("");
const sha256 = async (bytes: Uint8Array) => hex(await crypto.subtle.digest("SHA-256", bytes as BufferSource));
/** The ledger's digest names what was hashed, so a payload can never pass for a record. */
const digest = async (kind: string, body: string) => `sha256:${await sha256(utf8.encode(`fwaste\0${kind}\0v1\0${body}`))}`;

export interface Ticket {
  id: string;
  vehicle: string;
  net_lb: number;
}
export interface Link {
  ticket: Ticket;
  payload: string;
  digest: string;
  root: string;
  body: string;
  occurrence: string;
}

/** The journal for a list of tickets, each record naming the root of the one before. */
export async function chain(tickets: Ticket[]): Promise<Link[]> {
  const links: Link[] = [];
  let prior = await digest("state-root", "genesis");
  for (const [seq, ticket] of tickets.entries()) {
    const payload = JSON.stringify({ net_lb: String(ticket.net_lb), ticket: ticket.id, vehicle: ticket.vehicle });
    const occurrence = (await sha256(utf8.encode(ticket.id))).slice(0, 32);
    const at = await digest(payloadKind, payload);
    const body = JSON.stringify({
      cell: "cell-04",
      fence: 1,
      kind: "ticket.weighed",
      occurrence,
      parents: [],
      payload: { digest: at, kind: payloadKind, len: utf8.encode(payload).byteLength },
      prior,
      seq,
      tx_time: 1_804_550_400 + seq * 2100,
      valid_end: "2027-03-09",
      valid_start: "2027-03-08",
      world: "sim",
    });
    const root = await digest("state-root", body);
    links.push({ ticket, payload, digest: at, root, body, occurrence });
    prior = root;
  }
  return links;
}

export const object = (l: Link) => `cas/objects/${l.digest.slice(7, 9)}/${l.digest.slice(9)}`;
const line = (l: Link) => `{"body":${l.body},"root":"${l.root}"}\n`;
const receipt = (l: Link, seq: number) => `{"key":"${l.occurrence}:${l.digest}","root":"${l.root}","seq":${seq}}\n`;

/** How far someone who altered a ticket went to hide it. */
export interface Cover {
  manifest: boolean;
  journal: boolean;
  receipts: boolean;
}

/** The export as it stands after an edit: `was` is what was committed, `now` is what the altered ticket would commit. */
export async function bundle(was: Link[], now: Link[], cover: Cover): Promise<Files> {
  const files: Files = new Map();
  const put = (path: string, s: string) => files.set(path, utf8.encode(s));
  const journal = cover.journal ? now : was;
  put("journal.jsonl", journal.map(line).join(""));
  // Without a new journal, the altered bytes still sit at the old ticket's address.
  now.forEach((l, i) => put(object(journal[i]!), l.payload));
  put("receipts.jsonl", (cover.receipts ? now : was).map(receipt).join(""));
  const listed = new Map(files);
  if (!cover.manifest) {
    // The list as first written: the original names and hashes.
    listed.clear();
    listed.set("journal.jsonl", utf8.encode(was.map(line).join("")));
    was.forEach((l) => listed.set(object(l), utf8.encode(l.payload)));
    listed.set("receipts.jsonl", utf8.encode(was.map(receipt).join("")));
  }
  const rows: string[] = [];
  for (const path of [...listed.keys()].sort()) rows.push(`${await sha256(listed.get(path)!)}  ${path}\n`);
  put("MANIFEST.sha256", rows.join(""));
  return files;
}
