/**
 * The pictures a shared link shows. Every page has its own: a chapter's card carries that chapter's instrument, taken from
 * the built page, and a plan section's card lights its block in the plan. src/stills.ts photographs them in Chrome.
 */
import { blurbs } from "./blurbs";
import { counts as n } from "./facts";
import { CHAPTERS, skyline } from "./home";
import { escape } from "./html";
import { mark } from "./layout";
import { usd } from "./model";
import { icon, title } from "./parts";
import { entries, words, type Entry } from "./plan";

/** What the cards borrow from the running site. */
export interface Props {
  /** The landfill, photographed on a transparent ground. */
  scene: string;
  /** Each chapter's instrument panel, and the wall of refusals. */
  panels: Record<string, string>;
  /** The gate prices, per ton, at which the worked offer turns from decline to depends and from depends to accept. */
  no: number;
  yes: number;
}

const LIFE = "#d4f53c";
/** One segment for each chapter along the bottom edge; on a chapter's card only its own is lit. */
const strip = (lit?: string) => `<div class="oc-strip">${CHAPTERS.map((c) => `<i style="background:${c.colour}"${!lit || c.id === lit ? ' class="lit"' : ""}></i>`).join("")}</div>`;
const frame = (o: { cls: string; colour: string; path: string; lit?: string; body: string }) =>
  `<div class="oc ${o.cls}" style="--chapter:${o.colour}">${o.body}<div class="oc-brand">${mark}FrankenWaste</div><p class="oc-url">franken-waste.com${o.path === "/" ? "" : `<b>${o.path.replace(/\/$/, "")}</b>`}</p>${strip(o.lit)}</div>`;
const eyebrow = (label: string, number = "") => `<p class="oc-eye"><span class="joint on"></span>${number ? `<b>${number}</b>` : ""}${escape(label)}</p>`;
const figure = (value: string, text: string) => `<p class="oc-fig"><b>${escape(value)}</b><span>${escape(text).replace(" | ", "<br>")}</span></p>`;

/* ---------- Home ---------- */
export const homeCard = (p: Props) => {
  const dial = `<div class="oc-dial"><p><b class="no">Decline</b><span>to ${usd(p.no)}</span></p><p class="now"><b>It depends</b><span>at $45 a ton</span></p><p><b class="yes">Accept</b><span>from ${usd(p.yes)}</span></p><div class="oc-bar"><i class="no"></i><i class="maybe"></i><i class="yes"></i><u></u></div></div>`;
  return frame({
    cls: "oc-home",
    colour: LIFE,
    path: "/",
    body: `<div class="oc-sky"></div><img class="oc-scene" src="${p.scene}" alt=""><div class="oc-shade"></div>
<div class="oc-copy">${eyebrow("Open source landfill economics")}<h1>Price every<br>load by the<br><em class="g">space it uses</em>.</h1></div>
<p class="oc-tag" style="left:842px;top:196px"><b>This offer</b>1,250,000 yd³ of space</p>${dial}`,
  });
};

/* ---------- Chapters ---------- */
const FIGURES: Record<string, [lede: string, value: string, text: string]> = {
  airspace: ["Waste, cover soil and settlement decide how fast a permitted landfill fills.", "21 months", "between closing dates, from | three readings of one density"],
  quote: ["Accept, decline or a counter price, for every density and closing date you think is possible.", "$61.78", "a ton is where the $45 offer | pays in every case"],
  money: ["Pricing, trucks, space and gas, ranked by what each decision could add in a year.", "20 levers", "in one model, with its | assumptions written down"],
  tickets: ["What crosses the scale in a month should match what goes into the cell.", "2.00 tons", "out of balance, traced to | one ticket on March 14"],
  refusals: ["A bare “ton”, loose yards, wet weight. It stops, names the trap and says what to type next.", String(n.refusals), "reasons to stop, each with | a code and a next step"],
  records: ["Federal files on American landfills often disagree. The research atlas keeps every conflict.", "26 of 4,184", "resurveyed landfill records | support a measurement"],
  evidence: ["Every ledger entry carries a hash of the one before. A separate program checks them offline.", "1M entries", "replay to the | same bytes"],
  status: ["First milestone, no packaged release yet. The code and the whole plan are open.", `${n.built} of ${n.verbs}`, "commands run today, | built from source"],
};
export const chapterCard = (id: string, p: Props) => {
  const c = CHAPTERS.find((x) => x.id === id)!;
  const [lede, value, text] = FIGURES[id]!;
  return frame({
    cls: `oc-chapter oc-${id}`,
    colour: c.colour,
    path: c.share,
    lit: id,
    body: `<div class="oc-side"><span class="oc-num">${c.number}</span>${p.panels[id]}</div><div class="oc-copy">${eyebrow(c.label, c.number)}<h1>${title(c.title)}</h1><p class="oc-lede">${escape(lede)}</p></div>${figure(value, text)}`,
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
    body: `<div class="oc-side">${skyline()}</div><div class="oc-copy">${eyebrow("The plan")}<h1>${title("The whole design, *open to read*.")}</h1><p class="oc-lede">What FrankenWaste is meant to become, and how you’d know if it worked.</p></div>${figure(`${Math.round(words / 1000)}K words`, `in ${entries.length - 2} linked sections | and appendices`)}`,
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
.oc-side .column text{font-size:15px}.oc-side .column .big{font-size:20px}
.oc-side .monthart text{font-size:16px}
.oc-side .levers.mini li:nth-child(n+6){display:none}.oc-side .lv-name{font-size:21px;font-weight:600}.oc-side .lv b{font-size:20px}
.oc-side .lv-track{height:18px}.oc-side .levers.mini .lv{padding-block:5px}
.oc-side .wall{grid-template-columns:repeat(19,1fr);gap:4px}.oc-side .wall [aria-pressed=true]{background:color-mix(in srgb,var(--e,var(--coral)) 58%,#0e100a);box-shadow:none}
.oc-side .funnel{font-size:19px}.oc-side .links{font-size:19px}
/* Home */
.oc-home{background:linear-gradient(180deg,#0c1009 0,#141a0d 46%,#0b0e07 100%)}
.oc-home::before{display:none}
.oc-sky{position:absolute;inset:0;background:radial-gradient(620px 300px at 70% 30%,rgb(255 190 92/.34),transparent 72%),radial-gradient(900px 480px at 72% 40%,rgb(212 245 60/.24),transparent 74%)}
.oc-scene{position:absolute;inset:0;width:1200px;height:630px;object-fit:cover}
.oc-shade{position:absolute;inset:0;background:linear-gradient(90deg,rgb(9 11 6/.94) 0,rgb(9 11 6/.8) 30%,transparent 56%),linear-gradient(0deg,rgb(9 11 6/.97) 0,rgb(9 11 6/.88) 19%,transparent 40%)}
.oc-home .oc-copy{top:${h > 610 ? 134 : 118}px;width:640px}
.oc-home h1{font-size:98px;line-height:.93;letter-spacing:-.062em}
.oc-home h1 em{padding:0 .06em .12em 0;color:transparent;background:linear-gradient(96deg,#e6ff6a 0,#d4f53c 42%,#ffb454 100%);-webkit-background-clip:text;background-clip:text}
.oc-tag{position:absolute;margin:0;padding:11px 16px;border:1px solid rgb(255 255 255/.2);border-radius:14px;background:rgb(9 11 6/.84);font-size:18px;line-height:1.3;color:rgb(255 255 255/.76)}
.oc-tag b{display:block;font-size:20px;color:#fff}
.oc-dial{position:absolute;left:56px;right:56px;bottom:42px;display:grid;grid-template-columns:1fr auto 1fr;gap:12px 24px;font-size:21px;letter-spacing:-.015em;color:rgb(255 255 255/.78)}
.oc-dial p{margin:0}.oc-dial p:nth-child(2){text-align:center}.oc-dial p:nth-child(3){text-align:right}
.oc-dial b{margin-right:9px;font-size:28px;font-weight:750;letter-spacing:-.035em}
.oc-dial .no{color:var(--no-ink)}.oc-dial .now b{color:var(--maybe)}.oc-dial .yes{color:var(--yes-ink)}
.oc-bar{position:relative;grid-column:1/-1;display:flex;gap:5px;height:16px}
.oc-bar i{height:100%;border-radius:5px}.oc-bar i.no{flex:30.21;border-radius:9px 5px 5px 9px;background:var(--no)}.oc-bar i.maybe{flex:31.57;background:var(--maybe)}.oc-bar i.yes{flex:28;border-radius:5px 9px 9px 5px;background:var(--yes)}
.oc-bar u{position:absolute;left:50.1%;top:50%;width:40px;height:40px;border:6px solid #0a0c07;border-radius:50%;background:#fff;box-shadow:0 0 0 2px #fff,0 0 34px rgb(212 245 60/.7);translate:-50% -50%}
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
