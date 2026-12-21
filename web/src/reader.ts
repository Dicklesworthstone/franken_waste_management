import { blurbs } from "./blurbs";
import { escape } from "./layout";
import { icon, title as heading } from "./parts";
import { entries, groups, groupSlug, ref, version, words, type Entry } from "./plan";

const n = (v: number) => v.toLocaleString("en-US");
const short = (g: string) => g.split(" · ")[0]!;

/** Subsections for the contents lists. Long chapters list their top level only. */
function outline(entry: Entry) {
  const top = entry.sub.filter((s) => s.level === 2);
  const two = entry.sub.filter((s) => s.level <= 3);
  return two.length <= 60 ? two : top;
}
const contents = (entry: Entry) =>
  outline(entry)
    .map((s) => `<a href="#${s.id}"${s.level === 3 ? ' class="h3"' : ""}>${escape(s.title)}</a>`)
    .join("");

export function reader(entry: Entry, html: string) {
  const i = entries.indexOf(entry);
  const before = entries[i - 1];
  const after = entries[i + 1];
  const part = entries.filter((e) => e.group === entry.group);
  const facts = [
    [entry.words, "words", "word"],
    [entry.sub.length, "subsections", "subsection"],
    [entry.tables, "tables", "table"],
    [entry.figures, "listings", "listing"],
  ] as const;
  const toc = contents(entry);
  const name = `${entry.label} · ${entry.title}`;
  return `<div class="reader"><aside class="rail part" aria-label="Contents" data-pagefind-ignore><p class="micro">${escape(entry.group)}</p><nav aria-label="Sections in this part">${part
    .map(
      (e) =>
        `<a href="${e.url}"${e === entry ? ' aria-current="page"' : ""}><b>${escape(e.label.replace("Appendix ", ""))}</b>${escape(e.title)}</a>`,
    )
    .join("")}</nav></aside>
<article class="reading" data-pagefind-body><header><nav class="crumbs" aria-label="Breadcrumb" data-pagefind-ignore><a href="/plan/">Plan library</a><span aria-hidden="true">/</span><a href="/plan/#${groupSlug(entry.group)}">${escape(short(entry.group))}</a><span aria-hidden="true">/</span><span>${escape(entry.label)}</span></nav><h1 data-pagefind-meta="title">${escape(entry.title)}</h1><p class="facts" data-pagefind-ignore>${facts
    .filter(([v]) => v > 0)
    .map(([v, many, one]) => `<span><b>${n(v)}</b> ${v === 1 ? one : many}</span>`)
    .join("")}<span>Plan version ${version}</span></p></header>${
    toc
      ? `<details class="inline-toc" id="contents" data-pagefind-ignore><summary>On this page<small>${outline(entry).length}</small></summary><div>${toc}</div></details>`
      : `<span id="contents"></span>`
  }<div class="prose">${html}</div><nav class="neighbors" aria-label="Previous and next" data-pagefind-ignore>${
    before ? `<a class="prev" href="${before.url}" rel="prev"><small>Previous · ${escape(before.label)}</small>${escape(before.title)}</a>` : ""
  }${
    after ? `<a class="next" href="${after.url}" rel="next"><small>Next · ${escape(after.label)}</small>${escape(after.title)}</a>` : ""
  }</nav></article>${
    toc
      ? `<aside class="rail toc" aria-label="On this page" data-pagefind-ignore><p class="micro">On this page</p><nav aria-label="On this page: ${escape(name)}">${toc}</nav></aside>`
      : ""
  }</div>`;
}

export function readerDock(entry: Entry) {
  const i = entries.indexOf(entry);
  const before = entries[i - 1];
  const after = entries[i + 1];
  const step = (e: Entry | undefined, glyph: "left" | "right", label: string) =>
    e
      ? `<li><a href="${e.url}" aria-label="${label}: ${escape(`${e.label} ${e.title}`)}">${icon(glyph)}${label}</a></li>`
      : `<li><a href="/plan/">${icon("book")}Library</a></li>`;
  return `<li><a href="#contents" data-sheet>${icon("list")}Contents</a></li><li><a href="/search/" data-palette>${icon("search")}Search</a></li>${step(before, "left", "Previous")}${step(after, "right", "Next")}`;
}

const paths: [name: string, text: string, steps: [label: string, to: string][]][] = [
  [
    "Start here",
    "What a waste company is paid for, where its money is and who this is for.",
    [["The job", "1"], ["The money", "2"], ["Readers", "4"], ["Milestones", "55"]],
  ],
  [
    "Run a landfill",
    "Compaction, permitted space, gas, leachate and the cost of closing.",
    [["Operations", "24"], ["Airspace", "25"], ["Gas", "26"], ["Leachate", "27"], ["Closure", "28"]],
  ],
  [
    "Run the trucks",
    "Containers, routes, fleet, crews and transfer stations.",
    [["Containers", "16"], ["Routes", "17"], ["Fleet", "18"], ["Crews", "19"], ["Transfer", "20"]],
  ],
  [
    "Price and invest",
    "Gate fees, city contracts, acquisitions and the accounts.",
    [["Pricing", "30"], ["Cities", "31"], ["Accounting", "33"], ["Capital", "34"]],
  ],
  [
    "Study the market",
    "Matching public records, site cards, remote sensing and disposal markets.",
    [["Identity", "36"], ["Site cards", "37"], ["Remote", "38"], ["Markets", "39"]],
  ],
  [
    "Build an agent",
    "The commands, the refusals, the simulated company and its rules.",
    [["Commands", "44"], ["Refusals", "12"], ["The gym", "42"], ["Agency", "43"], ["Exploits", "appendix-k"]],
  ],
];

/** The subsystems first, and the rules of the document last. */
const shelves = [...groups].sort((a, b) => Number(a === "Overview") - Number(b === "Overview"));

/** `art` is the plan drawn as blocks. The cards below lead to the same places, so it stays out of the tab order. */
export function library(art: string) {
  return `<section class="lib-head"><div class="lattice" aria-hidden="true"></div><span class="glow" style="width:40rem;height:40rem;left:-12rem;top:-14rem;background:#4c5a12" aria-hidden="true"></span><div class="wrap"><div><p class="kick"><span class="joint on" aria-hidden="true"></span>The plan, version ${version}</p><h1 class="d2">${heading("The *full design*.")}</h1><p class="lede">Everything FrankenWaste is meant to become, in ${entries.length - 2} sections and appendices. Statements are labeled FACT, DESIGN, HYPOTHESIS, TARGET or OPEN, so you can tell what’s known from what’s intended.</p><div class="cta"><a class="btn go" href="/search/" data-palette>${icon("search")}Search the text</a><a class="btn" href="/plan.md" download>Download Markdown${icon("down")}</a></div></div><div class="lib-art" aria-hidden="true">${art.replace(/<a /g, '<a tabindex="-1" ')}</div></div></section>
<div class="wrap"><h2 class="sr">Where to start</h2><div class="paths three">${paths
    .map(
      ([name, text, steps]) =>
        `<div class="path"><h3>${name}</h3><p>${text}</p><p class="steps">${steps.map(([l, to]) => `<a class="tag" href="${ref(to)}">${l}</a>`).join("")}</p></div>`,
    )
    .join("")}</div>
<label class="filter" data-filter hidden>${icon("search")}<span class="sr">Filter sections by title</span><input type="search" placeholder="Filter by title or topic" autocomplete="off" spellcheck="false"><output aria-live="polite">${entries.length}</output></label>
<nav class="jump" aria-label="Parts">${shelves.map((g) => `<a class="tag" href="#${groupSlug(g)}">${escape(short(g))}</a>`).join("")}</nav>${shelves
    .map((g) => {
      const list = entries.filter((e) => e.group === g);
      const [part, name] = g.split(" · ");
      return `<section class="shelf" id="${groupSlug(g)}"><header><h2>${escape(name ?? part!)}</h2><span>${name ? `${escape(part!)} · ` : ""}${list.length} ${list.length === 1 ? "entry" : "entries"}</span></header><div class="cards">${list
        .map(
          (e) =>
            `<a class="card" href="${e.url}"><span class="row"><b>${escape(e.label)}</b><span>${n(e.words)} words</span></span><strong>${escape(e.title)}</strong><p>${escape(blurbs[e.id] ?? e.summary)}</p></a>`,
        )
        .join("")}</div></section>`;
    })
    .join("")}</div>`;
}

export const search = `<div class="wrap searchpage"><h1 class="d2">${heading("Search *everything*.")}</h1><form action="/search/" role="search"><div class="q">${icon("search")}<label class="sr" for="query">Search all sections and appendices</label><input type="search" id="query" name="q" placeholder="airspace, tipping fee, leachate, refusal" maxlength="240" aria-describedby="query-help" autocomplete="off" spellcheck="false" autofocus></div><small id="query-help">Put quotation marks around an exact phrase.</small></form><p id="status" role="status"></p><div id="results"></div><noscript><p class="lede">Full-text search needs JavaScript. <a class="txt" href="/plan/">Browse the library instead.</a></p></noscript></div>`;

export const missing = `<div class="wrap simple"><p class="kick"><span class="joint" aria-hidden="true"></span>404</p><h1 class="d2">${heading("No such *page*.")}</h1><p class="lede">It may have moved. Search for it, or browse the full plan.</p><div class="cta"><a class="btn go" href="/plan/">Open the library</a><a class="btn" href="/search/" data-palette>${icon("search")}Search</a></div></div>`;
