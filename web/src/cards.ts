/**
 * The pictures a shared link shows. Every page has its own: a twin's card is a photograph of the twin running, any other
 * chapter's carries that chapter's instrument from the built page, and a plan section's lights its block in the plan. src/stills.ts photographs them in Chrome.
 */
import { blurbs } from "./blurbs";
import { counts as n } from "./facts";
import { CHAPTERS, skyline } from "./home";
import { escape } from "./html";
import { mark } from "./layout";
import { icon, title } from "./parts";
import { counts as twins } from "./stages";
import { entries, words, type Entry } from "./plan";

/** What the cards borrow from the running site. */
export interface Props {
  /** The twins, photographed on a transparent ground: "home" for the map, then by chapter. */
  scenes: Record<string, string>;
  /** Every other chapter's instrument panel, and the wall of refusals. */
  panels: Record<string, string>;
}

const LIFE = "#d4f53c";
/** One segment for each chapter along the bottom edge; on a chapter's card only its own is lit. */
const strip = (lit?: string) => `<div class="oc-strip">${CHAPTERS.map((c) => `<i style="background:${c.colour}"${!lit || c.id === lit ? ' class="lit"' : ""}></i>`).join("")}</div>`;
const frame = (o: { cls: string; colour: string; path: string; lit?: string; body: string }) =>
  `<div class="oc ${o.cls}" style="--chapter:${o.colour}">${o.body}<div class="oc-brand">${mark}FrankenWaste</div><p class="oc-url">franken-waste.com${o.path === "/" ? "" : `<b>${o.path.replace(/\/$/, "")}</b>`}</p>${strip(o.lit)}</div>`;
const eyebrow = (label: string, number = "") => `<p class="oc-eye"><span class="joint on"></span>${number ? `<b>${number}</b>` : ""}${escape(label)}</p>`;
const figure = (value: string, text: string) => `<p class="oc-fig"><b>${escape(value)}</b><span>${escape(text).replace(" | ", "<br>")}</span></p>`;

/* ---------- Home ---------- */
export const homeCard = (p: Props) =>
  frame({
    cls: "oc-shot oc-home",
    colour: LIFE,
    path: "/",
    body: `<div class="oc-sky"></div><img class="oc-scene" src="${p.scenes.home}" alt=""><div class="oc-shade"></div>
<div class="oc-copy">${eyebrow("Digital twins of real landfills")}<h1>Run your landfill<br><em class="g">before you fill it</em>.</h1></div>
<ul class="oc-row"><li><b>894</b>landfills on the map</li><li><b>${twins.ground.toLocaleString("en-US")}</b>twins on their own ground</li><li><b>Live</b>in your browser, in Rust</li></ul>`,
  });

/* ---------- Chapters ---------- */
const FIGURES: Record<string, [lede: string, value: string, text: string]> = {
  storm: ["A year of real rain on real ground. Drag the cell and all of it runs again.", `${twins.ground.toLocaleString("en-US")} landfills`, "each with its own | ground and rain"],
  pack: ["Engine, gears, drums and the waste under them, simulated together in your browser.", "240 steps", "a second, from the | pistons to the waste"],
  space: ["Decades of filed tonnage, stacked and settling. Pack tighter and win years.", "894 landfills", "ready to fill, | from EPA filings"],
  gas: ["Every buried year makes methane on its own clock, for decades after closing.", "743 landfills", "with their gas | modeled year by year"],
  lidar: ["Two laser surveys, one landfill. Drag the box to measure what changed.", "+1.28M m³", "between two flights | over one landfill"],
  quote: ["Accept, decline or a counter price, for every density and closing date you think is possible.", "$61.78", "a ton is where the $45 offer | pays in every case"],
  money: ["Pricing, trucks, space and gas, ranked by what each decision could add in a year.", "20 decisions", "ranked by what each | could add in a year"],
  tickets: ["What crosses the scale in a month should match what goes into the cell.", "2.00 tons", "out of balance, traced to | one ticket on March 14"],
  refusals: ["A bare “ton”, loose yards, wet weight. It stops, names the trap and says what to type next.", `${n.refusals} traps`, "it knows, each with | a code and a next step"],
  evidence: ["Every ledger entry carries a hash of the one before. A separate program checks them offline.", "1M entries", "replay to the | same bytes"],
  agents: ["Typed commands, exact answers and one JSON envelope for all of them.", `${n.built} commands`, "run today, | built from source"],
};
export const chapterCard = (id: string, p: Props) => {
  const c = CHAPTERS.find((x) => x.id === id)!;
  const [lede, value, text] = FIGURES[id]!;
  const copy = `<div class="oc-copy">${eyebrow(c.label, c.number)}<h1>${title(c.title)}</h1><p class="oc-lede">${escape(lede)}</p></div>${figure(value, text)}`;
  const scene = p.scenes[id];
  return frame({
    cls: `${scene ? "oc-shot" : "oc-chapter"} oc-${id}`,
    colour: c.colour,
    path: c.share,
    lit: id,
    body: scene
      ? `<div class="oc-sky"></div><img class="oc-scene" src="${scene}" alt=""><div class="oc-shade"></div>${copy}`
      : `<div class="oc-side"><span class="oc-num">${c.number}</span>${p.panels[id]}</div>${copy}`,
  });
};

/** What a card shows, for someone who can't see it. */
export const chapterAlt = (id: string) => {
  const c = CHAPTERS.find((x) => x.id === id)!;
  const [lede, value, text] = FIGURES[id]!;
  return `FrankenWaste: ${c.title.replace(/\*/g, "")} ${lede} ${value} ${text.replace(" | ", " ")}.`;
};
export const sectionAlt = (e: Entry) => `${e.label}, ${plain(e.title)}, with its place lit among the sections of the FrankenWaste plan.`;

/* ---------- The plan ---------- */
export const planCard = () =>
  frame({
    cls: "oc-plan",
    colour: LIFE,
    path: "/plan/",
    body: `<div class="oc-side">${skyline()}</div><div class="oc-copy">${eyebrow("The plan")}<h1>${title("The whole design, *open to read*.")}</h1><p class="oc-lede">Every rule, equation and refusal, cross-linked and searchable.</p></div>${figure(`${Math.round(words / 1000)}K words`, `in ${entries.length - 2} linked sections | and appendices`)}`,
  });
const plain = (s: string) => s.replace(/[*`]/g, "");
/** A long title gets smaller type. */
const size = (s: string) => (s.length < 26 ? 74 : s.length < 44 ? 62 : s.length < 66 ? 53 : 45);
export const sectionCard = (e: Entry) => {
  const [part, name] = e.group.split(" · ");
  const text = blurbs[e.id] ?? e.summary;
  return frame({
    cls: "oc-plan oc-section",
    colour: LIFE,
    path: "/plan/",
    body: `<div class="oc-side">${skyline(e.url)}</div><div class="oc-copy">${eyebrow(name ?? part!, e.label)}<h1 style="font-size:${size(e.title)}px">${title(plain(e.title))}</h1>${text ? `<p class="oc-lede">${escape(text.length > 150 ? `${text.slice(0, 147).replace(/\s+\S*$/, "")}…` : text)}</p>` : ""}</div><p class="oc-foot">${icon("book")}The FrankenWaste plan<span>${e.words.toLocaleString("en-US")} words</span></p>`,
  });
};

/* ---------- Style ---------- */
export const cardCss = (h: number) => `
*{animation:none!important;transition:none!important}
body{width:1200px;height:${h}px;margin:0;overflow:hidden;background:#090b06}body::before,body::after{display:none!important}
.oc{position:relative;width:1200px;height:${h}px;overflow:hidden;font-family:var(--sans);color:#fff;background:
  radial-gradient(820px 620px at 80% 46%,color-mix(in srgb,var(--chapter) 30%,transparent),transparent 72%),
  radial-gradient(700px 420px at 4% 112%,color-mix(in srgb,var(--chapter) 17%,transparent),transparent 74%),#0a0c07}
.oc::before{content:"";position:absolute;inset:0;background:linear-gradient(rgb(255 255 255/.045) 1px,transparent 1px) 0 -1px/44px 44px,linear-gradient(90deg,rgb(255 255 255/.045) 1px,transparent 1px) -1px 0/44px 44px;-webkit-mask:radial-gradient(760px 560px at 84% 42%,#000,transparent 78%);mask:radial-gradient(760px 560px at 84% 42%,#000,transparent 78%)}
.oc-brand{position:absolute;left:56px;top:42px;display:flex;align-items:center;gap:14px;font-size:29px;font-weight:750;letter-spacing:-.035em}
.oc-brand .mark{width:48px;height:38px}
.oc-url{position:absolute;right:48px;top:42px;padding:10px 18px;border:1px solid rgb(255 255 255/.18);border-radius:999px;background:rgb(9 11 6/.62);font:500 20px/1 var(--mono);letter-spacing:-.01em;color:rgb(255 255 255/.72)}
.oc-url b{font-weight:600;color:color-mix(in srgb,var(--chapter) 78%,#fff)}
.oc-eye{display:flex;align-items:center;gap:13px;margin:0 0 18px;font:600 20px/1 var(--mono);letter-spacing:.09em;text-transform:uppercase;color:color-mix(in srgb,var(--chapter) 34%,#fff)}
.oc-eye b{color:var(--chapter)}.oc-eye .joint{width:17px;height:17px}
.oc-copy{position:absolute;left:56px;top:${h > 610 ? 138 : 124}px;width:600px}
.oc-copy h1{margin:0;font-size:78px;font-weight:800;line-height:.98;letter-spacing:-.056em;color:#fff;text-wrap:balance}
.oc-copy h1 em{font-style:normal}
.oc-chapter h1 em,.oc-plan h1 em{color:var(--chapter)}
.oc-lede{margin:20px 0 0;width:520px;font-size:25px;line-height:1.36;letter-spacing:-.016em;color:rgb(255 255 255/.78);text-wrap:pretty}
.oc-fig{position:absolute;left:56px;bottom:46px;margin:0;display:flex;align-items:center;gap:20px}
.oc-fig b{font-size:58px;font-weight:800;line-height:1;letter-spacing:-.055em;color:var(--chapter)}
.oc-fig span{padding-left:20px;border-left:2px solid color-mix(in srgb,var(--chapter) 40%,transparent);font-size:20px;line-height:1.3;color:rgb(255 255 255/.76)}
.oc-strip{position:absolute;left:0;right:0;bottom:0;height:10px;display:flex;gap:3px}.oc-strip i{flex:1;opacity:.26}.oc-strip .lit{opacity:1}
/* The instrument, turned a little towards the reader. */
.oc-side{position:absolute;left:656px;top:${h > 610 ? 132 : 122}px;width:500px;height:${h - 176}px;display:grid;align-content:center;justify-items:end;transform:perspective(1500px) rotateY(-11deg) rotateX(3deg);transform-origin:70% 50%}
.oc-side .op-vis{padding:14px;border-radius:26px;border:1.5px solid color-mix(in srgb,var(--chapter) 55%,transparent);box-shadow:0 50px 90px -30px rgb(0 0 0/.85),0 0 90px -14px color-mix(in srgb,var(--chapter) 52%,transparent),inset 0 1px 0 rgb(255 255 255/.14)}
.oc-side .op-head{padding:4px 8px 12px;font-size:16px;letter-spacing:.07em}.oc-side .op-src{display:none}
.oc-side .op-cap{padding:12px 8px 2px;font-size:18px;gap:6px 20px}
.oc-num{position:absolute;right:10px;top:-34px;font:800 190px/.8 var(--sans);letter-spacing:-.06em;color:color-mix(in srgb,var(--chapter) 14%,#0a0c07);-webkit-text-stroke:4px color-mix(in srgb,var(--chapter) 62%,#0a0c07);paint-order:stroke fill}
.oc-side>.op-vis,.oc-side>.skyline{width:500px;box-sizing:border-box}
.oc-side:has(.oc-num) .op-vis{position:relative;margin-top:58px}
/* Words in an instrument have to be read at a third of this size. */
.oc-side .monthart text{font-size:16px}
.oc-side .levers.mini li:nth-child(n+6){display:none}.oc-side .lv-name{font-size:21px;font-weight:600}.oc-side .lv b{font-size:20px}
.oc-side .lv-track{height:18px}.oc-side .levers.mini .lv{padding-block:5px}
.oc-side .wall{grid-template-columns:repeat(19,1fr);gap:4px}.oc-side .wall [aria-pressed=true]{background:color-mix(in srgb,var(--e,var(--coral)) 58%,#0e100a);box-shadow:none}
.oc-side .links{font-size:19px}
/* The twins: a photograph edge to edge, with the copy in the dark on its left. */
.oc-shot{background:linear-gradient(180deg,color-mix(in srgb,var(--chapter) 9%,#0b0e09) 0,color-mix(in srgb,var(--chapter) 15%,#0c0f09) 48%,#0a0c07 100%)}
.oc-shot::before{display:none}
.oc-sky{position:absolute;inset:0;background:radial-gradient(760px 420px at 74% 40%,color-mix(in srgb,var(--chapter) 34%,transparent),transparent 74%)}
.oc-scene{position:absolute;inset:0;width:1200px;height:630px;object-fit:cover}
.oc-shade{position:absolute;inset:0;background:linear-gradient(90deg,rgb(9 11 6/.95) 0,rgb(9 11 6/.84) 27%,rgb(9 11 6/.36) 45%,transparent 58%),linear-gradient(0deg,rgb(9 11 6/.92) 0,rgb(9 11 6/.5) 14%,transparent 30%)}
.oc-shot h1{text-shadow:0 2px 30px rgb(0 0 0/.55)}
.oc-shot h1 em{color:var(--chapter)}
.oc-shot .oc-lede{width:450px;text-shadow:0 1px 16px rgb(0 0 0/.7)}
.oc-shot .oc-copy{width:610px}
.oc-home .oc-copy{top:${h > 610 ? 130 : 114}px;width:1000px}
.oc-home h1{font-size:96px;line-height:.94;letter-spacing:-.064em}
.oc-home h1 em{padding:0 .06em .12em 0;color:transparent;background:linear-gradient(96deg,#e6ff6a 0,#d4f53c 42%,#ffb454 100%);-webkit-background-clip:text;background-clip:text;text-shadow:none}
.oc-home .oc-shade{background:linear-gradient(90deg,rgb(9 11 6/.95) 0,rgb(9 11 6/.9) 40%,rgb(9 11 6/.45) 56%,transparent 70%),linear-gradient(0deg,rgb(9 11 6/.96) 0,rgb(9 11 6/.8) 15%,transparent 30%)}
.oc-row{position:absolute;left:56px;right:56px;bottom:38px;display:flex;justify-content:space-between;margin:0;padding:0;list-style:none;font-size:22px;letter-spacing:-.015em;color:rgb(255 255 255/.8)}
.oc-row b{margin-right:11px;font-size:38px;font-weight:800;letter-spacing:-.05em;color:var(--chapter)}
/* The plan */
.oc-plan .skyline{gap:7px;padding:22px;border:1.5px solid color-mix(in srgb,var(--chapter) 45%,transparent);border-radius:26px;background:rgb(12 15 8/.9);box-shadow:0 50px 90px -30px rgb(0 0 0/.85),0 0 90px -14px color-mix(in srgb,var(--chapter) 42%,transparent)}
.oc-plan .skyrow{display:block}.oc-plan .skyrow p{display:none}.oc-plan .skyrow>div{flex-wrap:nowrap;gap:4px}
.oc-plan .skyrow a{height:27px;min-width:0;flex-basis:0;border-radius:5px;background:color-mix(in srgb,var(--tint) 62%,#0e100a)}.oc-plan .skyrow a span{display:none}
.oc-section .skyrow a{background:color-mix(in srgb,var(--tint) 22%,#0e100a)}
.oc-section .skyrow a[aria-current]{background:var(--chapter);box-shadow:0 0 0 3px #0c0f08,0 0 0 5px var(--chapter),0 0 44px 4px color-mix(in srgb,var(--chapter) 80%,transparent)}
.oc-section h1{text-wrap:balance;line-height:1.02;letter-spacing:-.048em}
.oc-section .oc-eye{font-size:16.5px;letter-spacing:.05em;white-space:nowrap}
.oc-section .oc-lede{width:560px;font-size:23px}
.oc-foot{position:absolute;left:56px;bottom:50px;margin:0;display:flex;align-items:center;gap:12px;font-size:21px;font-weight:600}.oc-foot svg{width:24px;height:24px;color:var(--chapter)}.oc-foot span{margin-left:8px;font:500 19px var(--mono);color:rgb(255 255 255/.6)}
`;
