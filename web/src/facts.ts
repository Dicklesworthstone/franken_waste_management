/** What the pages count and list from the repository's own registries, read at build time so that the site follows it. */
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";

const repo = resolve(import.meta.dir, "../..");
const text = (file: string) => readFileSync(join(repo, file), "utf8");
const table = <T>(file: string, name: string): T[] => {
  const rows = (Bun.TOML.parse(text(`registries/${file}`)) as Record<string, T[]>)[name];
  if (!rows?.length) throw Error(`registries/${file} has no [[${name}]] rows`);
  return rows;
};

/* ---------- Commands ---------- */
export interface Verb {
  id: string;
  words: string;
  /** The first word, which groups the commands: `airspace`, `route`, `quote`. */
  family: string;
  milestone: string;
  section: string;
  built: boolean;
}
const source = text("crates/fwaste-cli/src/run.rs").match(/const BUILT: [^=]+= &?\[([\s\S]*?)\];/);
if (!source) throw Error("run.rs no longer lists the built verbs as BUILT");
const built = new Set(source[1]!.match(/"[^"]+"/g)!.map((s) => s.slice(1, -1)));
export const verbs: Verb[] = table<{ id: string; words: string[]; milestone: string; section: string }>("verbs.toml", "verb").map((v) => ({
  id: v.id,
  words: v.words.join(" ") || v.id,
  family: v.words[0] ?? v.id.split(".")[0]!,
  milestone: v.milestone,
  section: v.section,
  built: built.has(v.id),
}));
const lit = verbs.filter((v) => v.built).length;
if (lit !== built.size) throw Error(`run.rs lists ${built.size} built verbs, and the registry knows ${lit} of them`);

/* ---------- Refusals ---------- */
export interface Refused {
  code: number;
  exit: number;
  /** Index into `areas`. */
  area: number;
  condition: string;
  next: string;
}
/** The registry's eleven blocks of codes, named for a reader. */
const AREAS: Record<number, string> = {
  100: "Units, custody, physics",
  200: "Weak evidence",
  250: "Data rights",
  300: "Who may act",
  400: "Claims that go too far",
  490: "Misleading wording",
  500: "Books, replay, checking",
  600: "Gaming the score",
  700: "Pricing safeguards",
  800: "Operations",
  900: "Site records",
};
const blocks = table<{ lo: number; hi: number }>("refusals.toml", "block");
export const areas = blocks.map((b) => {
  const name = AREAS[b.lo];
  if (!name) throw Error(`Refusal block ${b.lo} has no name here`);
  return { name, lo: b.lo, hi: b.hi, count: 0 };
});
/** Registry text is Markdown with review notes in brackets. The explorer shows the words without either. */
const NOTE = /\s*\((?:new|amended|review|rev|bead|PX-|KA-|ADJ-|ADR-|E\d|X\d)[^)]*\)/g;
const plain = (s: string) => s.replace(NOTE, "").replace(/[`*]/g, "").replace(/\s+/g, " ").trim();
export const refusals: Refused[] = table<{ code: number; exit: number; condition: string; next: { text: string } }>("refusals.toml", "refusal")
  .map((r) => {
    const area = areas.findIndex((a) => r.code >= a.lo && r.code <= a.hi);
    if (area < 0) throw Error(`Refusal ${r.code} is outside every block`);
    areas[area]!.count++;
    return { code: r.code, exit: r.exit, area, condition: plain(r.condition), next: plain(r.next.text) };
  })
  .sort((a, b) => a.code - b.code);
/** What each exit status tells a script (§12). */
export const EXITS: Record<number, string> = {
  2: "Usage",
  3: "Against the rules",
  4: "Not enough evidence",
  5: "Input missing",
  6: "Can’t be done",
  7: "Not authorized",
  8: "Failed a check",
  9: "Outcome unknown",
};
for (const r of refusals) if (!EXITS[r.exit]) throw Error(`Refusal ${r.code} has exit ${r.exit}, which has no name`);

/* ---------- Checks and worked answers ---------- */
export const gates = table<{ id: string; milestone: string }>("gates.toml", "gate");
export const answers = table<{ id: string }>("ka.toml", "ka").length;

export const counts = { verbs: verbs.length, built: lit, refusals: refusals.length, gates: gates.length, answers };
export type Counts = typeof counts;
