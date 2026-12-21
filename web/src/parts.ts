import { escape } from "./html";

/** Where a section, appendix or identifier of the plan is published. Filled in by the build. */
export type Refs = (id: string) => string;

/** The small tag on a figure, which says how far to trust what it shows. */
export type Kind = "engine" | "example" | "record" | "model" | "registry";
const KIND: Record<Kind, string> = {
  engine: "Runs FrankenWaste’s Rust in your browser",
  example: "Worked example",
  record: "From public records",
  model: "Rough model, assumed inputs",
  registry: "Read from the repository",
};

export const icon = (name: keyof typeof ICONS) =>
  `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICONS[name]}</svg>`;
const ICONS = {
  search: '<circle cx="11" cy="11" r="7"/><path d="m20 20-3.6-3.6"/>',
  down: '<path d="M12 5v14M6 13l6 6 6-6"/>',
  right: '<path d="M5 12h14M13 6l6 6-6 6"/>',
  left: '<path d="M19 12H5M11 6l-6 6 6 6"/>',
  out: '<path d="M8 6h10v10M18 6 6 18"/>',
  book: '<path d="M4 5a2 2 0 0 1 2-2h13v15H6a2 2 0 0 0-2 2zM4 19a2 2 0 0 0 2 2h13v-3"/>',
  list: '<path d="M8 6h12M8 12h12M8 18h12M4 6h.01M4 12h.01M4 18h.01"/>',
  menu: '<path d="M4 8h16M4 16h16"/>',
  check: '<path d="m5 12.5 4.500 4.500L19 7.500"/>',
  cross: '<path d="M6 6l12 12M18 6 6 18"/>',
  link: '<path d="M10 14a4 4 0 0 0 5.700 0l3-3a4 4 0 0 0-5.700-5.700l-1 1M14 10a4 4 0 0 0-5.700 0l-3 3a4 4 0 0 0 5.700 5.700l1-1"/>',
  hand: '<path d="M9 11V5a1.700 1.700 0 0 1 3.400 0v6M12.400 10.500a1.600 1.600 0 0 1 3.200 0V12M15.600 11.500a1.600 1.600 0 0 1 3.200 0V15a6 6 0 0 1-6 6h-1a6 6 0 0 1-4.600-2.200L4.600 15.500a1.500 1.500 0 0 1 2.200-2L9 15.500"/>',
  copy: '<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V6a2 2 0 0 1 2-2h8"/>',
  redo: '<path d="M4 12a8 8 0 1 0 2.600-5.900M4 4v5h5"/>',
  flag: '<path d="M6 21V4M6 4h11l-2 4 2 4H6"/>',
  scale: '<path d="M3 18h18M5 18v-3h14v3M8 15V9h8v6M12 9V6"/>',
} as const;

/** A heading with one phrase picked out: `Know your *walk-away price*.` */
export const title = (s: string) =>
  escape(s)
    // A hyphenated word stays on one line.
    .replace(/[A-Za-z]+-[A-Za-z]+/g, '<span class="nb">$&</span>')
    .replace(/\*(.+?)\*/g, '<em class="g">$1</em>');

/** Inline copy: `code`, **bold** and [links](url), where §25 names a section of the plan. */
export const copy = (s: string, ref?: Refs) =>
  escape(s)
    .replace(/`(.+?)`/g, "<code>$1</code>")
    .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>")
    .replace(/\[(.+?)\]\((.+?)\)/g, (_, text, to) => `<a class="txt" href="${to.startsWith("§") ? ref!(to.slice(1)) : to}">${text}</a>`);

export interface Tile {
  /** The section it opens. */
  to: string;
  label: string;
  value: string;
  text: string;
}
export interface Chapter {
  id: string;
  number: string;
  label: string;
  colour: string;
  title: string;
  thesis: string;
  /** Where its share button points: its own address, whose link preview is the chapter's card. */
  share: string;
}
/** A chapter's opening: number, title and thesis on one side, its instrument on the other, then a way into each section. */
export const chapterOpen = (c: Chapter, art: string, tiles: Tile[]) => `
<div class="chapter" data-chapter="${c.id}" style="--chapter:${c.colour}">
<section class="opener" aria-labelledby="${c.id}-title"><div class="wrap" id="${c.id}"><div class="op-grid">
<div class="op-copy"><p class="kick"><span class="joint on" aria-hidden="true"></span><span class="num">${c.number}</span>${escape(c.label)}</p>
<h2 class="d2" id="${c.id}-title">${title(c.title)}</h2><p class="lede">${copy(c.thesis)}</p><a class="sharer" href="${c.share}" data-share>${icon("link")}<span>Share this chapter</span></a></div>
<div class="op-side" data-num="${c.number}">${art}</div>
<ul class="tiles n${tiles.length}">${tiles
  .map(
    (x) =>
      `<li><a href="#${x.to}"><span class="tile-name">${escape(x.label)}${icon("down")}</span><b>${escape(x.value)}</b><span class="tile-text">${escape(x.text)}</span></a></li>`,
  )
  .join("")}</ul></div></div></section>`;
export const chapterClose = "</div>";

export function section(o: { id: string; eyebrow: string; title: string; kicker?: string; more?: [text: string, href: string]; body: string; ref: Refs; level?: 2 | 3 }) {
  const h = `h${o.level ?? 3}`;
  const href = o.more && (o.more[1].startsWith("§") ? o.ref(o.more[1].slice(1)) : o.more[1]);
  return `<section class="sec" id="${o.id}" aria-labelledby="${o.id}-title"><div class="wrap"><div class="sec-head wide reveal"><div><p class="eyebrow">${escape(o.eyebrow)}</p><${h} class="d3" id="${o.id}-title">${title(o.title)}</${h}>${
    o.kicker ? `<p class="kicker">${copy(o.kicker, o.ref)}</p>` : ""
  }</div>${o.more ? `<a class="more" href="${href}">${escape(o.more[0])}${icon("right")}</a>` : ""}</div><div class="sec-body">${o.body}</div></div></section>`;
}

/**
 * A figure: what it shows, what to do with it, the thing itself, and how it was made. `finding` marks its number or
 * verdict with stars; a figure whose finding changes with its controls passes `live` markup in its place.
 */
export function figure(o: { name: string; finding?: string; live?: string; todo: string; kind: Kind; note?: string; how?: string; body: string; ref?: Refs }) {
  return `<figure class="fig reveal" id="fig-${o.name}" data-fig="${o.name}">
<header class="fig-head"><div>${o.live ?? `<p class="finding">${title(o.finding ?? "")}</p>`}<p class="todo">${icon("hand")}${escape(o.todo)}</p></div><span class="tagged ${o.kind}">${KIND[o.kind]}</span></header>
<div class="fig-body">${o.body}</div>${o.note ? `
<figcaption class="fig-foot">${copy(o.note, o.ref)}</figcaption>` : ""}${o.how ? `
<details class="fig-foot how"><summary>How it’s worked out${icon("down")}</summary><p>${copy(o.how, o.ref)}</p></details>` : ""}</figure>`;
}

export const seg = (name: string, label: string, options: [value: string, text: string][], on: string) =>
  `<div class="seg" role="group" aria-label="${escape(label)}" data-seg="${name}">${options
    .map(([v, text]) => `<button type="button" data-v="${escape(v)}" aria-pressed="${v === on}">${escape(text)}</button>`)
    .join("")}</div>`;

// The label would name the readout, which comes first inside it, so the slider carries its own name.
export const range = (name: string, label: string, min: number, max: number, step: number, value: number, shown: string) =>
  `<label class="range" data-range="${name}"><span><b>${escape(label)}</b><output>${escape(shown)}</output></span><input type="range" min="${min}" max="${max}" step="${step}" value="${value}" aria-label="${escape(label)}" aria-valuetext="${escape(shown)}" style="--p:${((value - min) / (max - min)) * 100}%"></label>`;

export const toggle = (name: string, label: string, on = false) =>
  `<button type="button" class="toggle" data-toggle="${name}" aria-pressed="${on}"><i></i>${escape(label)}</button>`;

export const read = (name: string, label: string, value: string, note = "") =>
  `<div class="read" data-read="${name}"><small>${escape(label)}</small><b>${escape(value)}</b><span>${escape(note)}</span></div>`;
