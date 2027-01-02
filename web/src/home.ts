/** The home page: the national map, five digital twins to run, then the decisions they feed, each with something to try. */
import {
  chainPanel,
  cube,
  dialArt,
  gasArt,
  HOLES,
  leachArt,
  LEVERS,
  LEVER_TOP,
  leverPanel,
  leverRow,
  lifeArt,
  linkArt,
  monthPanel,
  panel,
  payloadArt,
  queueArt,
  refusalPanel,
  replyPanel,
  scaleArt,
  SIDES,
  signed,
  truckArt,
  type Side,
} from "./art";
import { balance, LIFE, verdict } from "./balance";
import { cellBars, density, densityBars, takeaway } from "./density";
import type { Engine } from "./engine";
import { attempt, HONEST, STEPS } from "./evidence";
import { areas, counts as n, EXITS, refusals, verbs } from "./facts";
import { heroLine, LIVES } from "./hero";
import type { Run } from "./figures/pack-job";
import { escape } from "./html";
import { repo } from "./layout";
import { big, E124, mid, profile, usd } from "./model";
import { APRIL_1, APRIL_2, balance as reconcile, FLAGS, month } from "./month";
import { knobs, morning, stopView } from "./paid-stop";
import { controls as stationControls, station, transferInput, transferView } from "./transfer";
import { chapterClose, chapterOpen, figure, icon, range, read, section, seg, title, toggle, type Chapter, type Refs, type Tile } from "./parts";
import { entries, groups, words } from "./plan";
import { edges, priceMap, sweepPack } from "./pricemap";
import { transcript } from "./session";
import { atlasStage, counts as twins, fillStage, flownStage, gasStage, matched, packStage, stormStage } from "./stages";
import { refusalOutput, TRIES } from "./terminal";
import { answer, dial } from "./workbench";
import { worth, yard } from "./yard";

export const CHAPTERS: Chapter[] = [
  {
    id: "storm",
    number: "01",
    label: "Storm",
    colour: "#6cc8f7",
    title: "Rain a whole year *on your next cell*.",
    thesis: "Daily rain from NOAA and NASA falls on USGS terrain around a real landfill. Drag the cell uphill, cover more of it or add a tanker, and every hour of the year runs again.",
    share: "/storm/",
  },
  {
    id: "pack",
    number: "02",
    label: "Machine",
    colour: "#ffcf3a",
    title: "Know *when to stop rolling*.",
    thesis: "A 56-tonne compactor, simulated from its pistons to its drum tips, on waste that packs down under it. Set the layer and the day’s tons, then open the machine up and watch the gears turn.",
    share: "/pack/",
  },
  {
    id: "space",
    number: "03",
    label: "Space",
    colour: "#d4f53c",
    title: "Move *the closing date*.",
    thesis: "Decades of filed tonnage, stacked as they were buried and still settling. Pack the next loads tighter and see the years, tonnes and dollars you win.",
    share: "/space/",
  },
  {
    id: "gas",
    number: "04",
    label: "Gas",
    colour: "#ff9d5c",
    title: "See the gas *before you drill for it*.",
    thesis: "Every buried year makes methane on its own clock. The engine works out the figure the landfill filed with EPA, then runs it for decades more.",
    share: "/gas/",
  },
  {
    id: "lidar",
    number: "05",
    label: "Lidar",
    colour: "#3fd0b4",
    title: "Weigh a landfill *from the air*.",
    thesis: twins.flown
      ? `Two USGS laser surveys of Juniper Ridge in Maine, and of ${twins.flown.toLocaleString("en-US")} more landfills flown twice. Drag the box over any part of one and read how much ground went in between the flights.`
      : "Two USGS laser surveys of one landfill in Maine. Drag the box over any part of it and read how much ground went in between the flights.",
    share: "/lidar/",
  },
  {
    id: "quote",
    number: "06",
    label: "Quote",
    colour: "#ffb454",
    title: "Know your *walk-away price*.",
    thesis: "A big special-waste job pays you now and uses space you could sell later. FrankenWaste weighs the two for every density and closing date you think is possible.",
    share: "/quote/",
  },
  {
    id: "money",
    number: "07",
    label: "Money",
    colour: "#f49bd2",
    title: "Find where *the money is*.",
    thesis: "Twenty decisions a regional waste company makes, ranked by what each could add in a year. Pricing, billing and routes lead the list.",
    share: "/money/",
  },
  {
    id: "tickets",
    number: "08",
    label: "Tickets",
    colour: "#8fb4ff",
    title: "Find the *two-ton typo*.",
    thesis: "What crosses the scale in a month should match what goes into the cell. FrankenWaste checks load by load, and remembers what the books said before each fix.",
    share: "/tickets/",
  },
  {
    id: "refusals",
    number: "09",
    label: "Guardrails",
    colour: "#ff8577",
    title: "It asks before it *guesses*.",
    thesis: "Short tons and tonnes, loose yards and compacted ones, wet weight and dry. FrankenWaste stops at each trap, names it and says what to type next.",
    share: "/refusals/",
  },
  {
    id: "evidence",
    number: "10",
    label: "Evidence",
    colour: "#b9a5ff",
    title: "Change a ticket and *get caught*.",
    thesis: "Every ledger entry carries a hash of the one before it. A separate program, `fwaste-verify`, rebuilds them all from the files alone, with no network.",
    share: "/evidence/",
  },
  {
    id: "agents",
    number: "11",
    label: "Agents",
    colour: "#e8d9a8",
    title: "Built for *agents to run*.",
    thesis: "Typed commands, exact answers and one JSON envelope for all of them. When something is missing, the reply says what to send next.",
    share: "/agents/",
  },
];
/**
 * A drawing that its figure makes again at its plot's own width once it runs, made here for the plot of a 390-wide
 * phone, an 1100-wide window and a 1440-wide one, in a box of their own that the figure's drawing replaces. home.css
 * shows the one that fits and holds the plot at the height the figure will draw it at, so nothing below the plot moves
 * when the figure starts.
 */
function fitted(draw: (w: number) => string, [narrow, mid, wide]: [number, number, number]) {
  return `<div class="fits">${([["fit-narrow", narrow], ["fit-mid", mid], ["fit-wide", wide]] as const)
    .map(([fits, w]) => {
      const svg = draw(w);
      if (!svg.startsWith('<svg class="')) throw new Error(`A fitted drawing has to start with its svg's class: ${svg.slice(0, 40)}`);
      return `<svg class="fit ${fits} ${svg.slice(12)}`;
    })
    .join("")}</div>`;
}
const chapter = (id: string) => CHAPTERS.find((c) => c.id === id)!;

export const homeNav = CHAPTERS.map(
  (c) => `<a href="#${c.id}" data-spy="${c.id}" style="--chapter:${c.colour}"><span class="joint" aria-hidden="true"></span>${escape(c.label)}</a>`,
).join("");
/** A twin's stage, and whatever explains it underneath. */
const twin = (c: Chapter, stage: string, rest = "") => `<div class="chapter twin" data-chapter="${c.id}" style="--chapter:${c.colour}">${stage}${rest}${chapterClose}`;

/* ---------- The map ---------- */
const HERO = {
  h1: title("Run your landfill | *before you fill it*.").replace(" | ", " <br>"),
  lede: "FrankenWaste simulates the rain, the gas, the settling and the room left, then prices the next load against all of it. The engine is Rust, and it’s running in this page.",
};
const atlas = (engine: Engine) =>
  atlasStage(engine, {
    pill: "<span>Open source</span><i></i><span>Rust to WebAssembly</span><i></i><span>Real federal data</span>",
    h1: HERO.h1,
    lede: HERO.lede,
    cta: `<a class="btn go" href="#storm">Run a storm year${icon("down")}</a><a class="btn" href="/quote/">Price an offer${icon("right")}</a>`,
  });

/* ---------- In numbers ---------- */
function stats(engine: Engine) {
  const list: [value: string, label: string, text: string, to: string, colour: string][] = [
    [(twins.sites + twins.plain).toLocaleString("en-US"), "Landfills to run", "from EPA filings and LMOP records, on this page", "#storm", "#d4f53c"],
    ["8,760", "Hours a storm run", "every hour of 2025; 8,784 in leap 2024", "#storm", "#6cc8f7"],
    [`${matched(engine)} of ${twins.gas}`, "Gas models matched", "within 1% of the figure filed with EPA", "#gas", "#ff9d5c"],
    ["34,267", "US records", "behind the research atlas it grew from", `${repo}/blob/main/docs/us-waste-twin.md`, "#3fd0b4"],
    [String(n.refusals), "Traps it knows", "each with a code and the next step", "#wall", "#ff8577"],
    ["1M", "Ledger entries", "replay to the same bytes", "#evidence", "#b9a5ff"],
  ];
  return `<section class="stats" aria-label="FrankenWaste in numbers"><ul class="wrap">${list
    .map(([value, label, text, to, colour]) => `<li style="--c:${colour}"><a href="${to}"><b>${escape(value)}</b><strong>${escape(label)}</strong><span>${escape(text)}</span></a></li>`)
    .join("")}</ul></section>`;
}

/* ---------- The questions ---------- */
function ask(no: number, yes: number, ref: Refs) {
  const cards: [who: string, question: string, answer: string, go: string, to: string, colour: string, art: string][] = [
    ["Landfill engineer", "Where does the next cell stay dry?", "All 625 positions on real ground, each with a year of rain on it.", "Run a storm year", "#storm", "#6cc8f7", leachArt()],
    ["Site manager", "When are we full, and what moves the date?", "A closing month, and what tighter packing or less soil adds to it.", "Fill the landfill", "#space", "#d4f53c", lifeArt(density(0.65, 120, 90).map((r) => [r.what, r.life]))],
    ["Gas and energy", "How much gas is still coming?", "Methane by decade buried, and what a better collection system catches.", "See the gas", "#gas", "#ff9d5c", gasArt()],
    ["Special-waste sales", "They’ll pay $45 a ton for 500,000 tons. Do we take it?", "Accept, decline, or a counter price that holds in every case.", "Price the offer", "#quote", "#ffb454", dialArt(no, yes, 45)],
    ["Scale house, controller", "The month is two tons out. Which load is wrong?", "The day, the tickets to pull, and what the books said before the fix.", "Balance a month", "#close", "#8fb4ff", scaleArt()],
    ["Auditor, lender", "Can I trust this export without trusting whoever made it?", "An offline checker that names the first record that doesn’t fit.", "Try to cheat it", "#tamper", "#b9a5ff", linkArt()],
  ];
  return section({
    id: "ask",
    level: 2,
    eyebrow: "What you can ask it",
    title: "Six questions, *answered on this page*.",
    ref,
    body: `<ul class="bento swipe">${cards
      .map(
        ([who, q, a, go, to, colour, art]) =>
          `<li class="reveal" style="--c:${colour}"><a href="${to}"><div class="bento-art">${art}</div><p class="who">${escape(who)}</p><h3>${escape(q)}</h3><p class="gets">${escape(a)}</p><p class="state on">${escape(go)}${icon("down")}</p></a></li>`,
      )
      .join("")}</ul>`,
  });
}

/* ---------- Space, under the twin ---------- */
function room(ref: Refs) {
  const readings = density(0.65, 120, 90);
  const near = worth(32, 7, 5);
  const far = worth(32, 7, 40);
  return `${section({
  id: "density",
  eyebrow: "Density",
  title: "One landfill, *three densities*.",
  kicker: "“Tons per cubic yard” can mean the waste alone, the waste with its cover soil, or what’s left after settling. FrankenWaste won’t use a density until it knows which.",
  more: ["The airspace ledger in the plan", "§25"],
  ref,
  body: figure({
    name: "density",
    live: `<p class="finding" data-takeaway>${takeaway(readings)}</p>`,
    todo: "Change the cover or settlement, then check whether the next cell opens in time.",
    kind: "example",
    how: "KA-WST-05 and 06 assume 500,000 short tons each year. Divide the room by the annual volume under each definition. The whole site has 10 million yd³ left. The built cell has 600,000 yd³. Compare the time to fill that cell with the build time, using unrounded volumes and no safety buffer. Small margins use hours on a 365-day year. These comparisons grant no permission to take waste.",
    ref,
    body: `<fieldset disabled class="controls" aria-label="Annual placements and settlement">${range("rho", "Compacted waste", 0.5, 0.9, 0.01, 0.65, "0.65 tons/yd³")}${range("cover", "Cover soil", 0, 300, 10, 120, "120,000 yd³")}${range("settle", "Settlement", 0, 200, 10, 90, "90,000 yd³")}</fieldset>
<div data-bars>${densityBars(readings)}</div>
<div class="cell-timing">
<div class="cell-head"><div><h4>Will the next cell open in time?</h4>
<p>The current cell has 600,000 yd³ left. Each bar ends when it fills. The white mark shows when construction finishes.</p></div>
<fieldset disabled aria-label="Next cell">${range("lead", "Build time", 4, 16, 0.01, 9, "9.00 months")}</fieldset></div>
<div data-window>${cellBars(readings, 9)}</div>
</div>`,
  }),
})}
${section({
  id: "yard",
  eyebrow: "Scarcity",
  title: "Space is worth more as *it runs out*.",
  kicker: `Fill a cubic yard today and you give up its sale in the site’s last year. With five years left that costs ${usd(near)} in today’s money. With forty it costs ${usd(far)}.`,
  more: ["How the plan values airspace", "§25"],
  ref,
  body: figure({
    name: "yard",
    finding: "The last yards are worth *the most*",
    todo: "Drag along the curve, or change the margin and the discount rate.",
    kind: "example",
    how: "The marginal value in KA-WST-43: the margin, discounted from the year the site fills.",
    body: `<div class="controls">${range("margin", "Margin on a cubic yard", 5, 80, 1, 32, "$32")}${range("rate", "Discount rate", 1, 15, 0.5, 7, "7%")}</div><div class="plot" data-plot>${fitted((w) => yard(w, 5, 32, 7).svg, [321, 977, 1275])}</div>`,
  }),
})}
${section({
    id: "holes",
    eyebrow: "To scale",
    title: "Small numbers *make big holes*.",
    kicker: "Each cube is the true size of the space at stake. The grid lines are ten yards apart, and the truck by the first one is drawn to the same scale.",
    more: ["The worked answers", "§appendix-k"],
    ref,
    body: `<ol class="holes reveal">${HOLES.map(
      (h, i) => `<li>${cube(h.cy, i === 0)}<div><b>${h.cy.toLocaleString("en-US")} <small>yd³</small></b><h4>${escape(h.name)}</h4><p>${escape(h.text)}</p><span>${big(h.cy * 32)} at $32 a yard</span></div></li>`,
    ).join("")}</ol>`,
  })}`;
}

/* ---------- Quote ---------- */
/** The offer, glowing in the room that is left, with the console that prices it. */
function offer(engine: Engine) {
  const c = chapter("quote");
  const e = engine.quote(profile(E124));
  const a = answer(E124, e);
  return `<section class="hero deal-stage" id="fig-hero" data-fig="hero" aria-labelledby="quote-title">
<div class="site3d"><picture><source media="(max-width: 999px)" srcset="/media/hero-tall.webp"><img src="/media/hero.webp" alt="A landfill cut open to show buried layers of waste under a working face, with one offer’s space glowing in the room that is left." width="1920" height="1080" loading="lazy" decoding="async"></picture><canvas aria-hidden="true"></canvas><div class="pins" aria-hidden="true"></div></div>
<div class="wrap hero-copy" id="quote"><p class="kick"><span class="joint on" aria-hidden="true"></span><span class="num">${c.number}</span>${escape(c.label)}</p>
<h2 class="d2" id="quote-title">${title(c.title)}</h2>
<p class="lede">${escape(c.thesis)}</p>
<div class="cta"><a class="btn go" href="/quote/" data-open>Open the calculator${icon("right")}</a><a class="sharer" href="${c.share}" data-share>${icon("link")}<span>Share this offer</span></a></div></div>
<div class="wrap console-wrap"><div class="console" data-tone="${a.tone}">
<div class="console-deal"><p class="micro">The offer</p><p class="deal"><b>500,000 tons</b> over five years</p></div>
<div class="console-dials"><div class="hero-price"><p class="dial-head"><b>Gate price</b><output data-price>${usd(45)}/ton</output></p><div data-dial>${dial(E124, e.result!)}</div></div>
${range("auf", "Packs to", 0.25, 1.1, 0.05, 0.4, "0.40 tons/yd³")}
<div class="lives"><p class="dial-head"><b>Site life left</b></p>${seg("life", "Site life left", [["short", "5–8 yr"], ["unsure", "8–20 yr"], ["long", "20–40 yr"]], "unsure")}</div></div>
<div class="console-out"><p class="word" data-word>${a.word}</p><p class="why" data-short>${heroLine(e.result!)}</p><p class="sr" role="status" data-live></p></div>
<button type="button" class="console-pause" aria-pressed="false" aria-label="Pause the animation"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path class="pause" d="M9 5v14M15 5v14"/><path class="play" d="M8 5.5v13l10.5-6.5z"/></svg></button>
</div></div></section>`;
}
function weigh(engine: Engine, ref: Refs) {
  const t = String(LIFE.start);
  const c = engine.quote({ ...profile(E124), life_years: { lo: t, hi: t } }).result!;
  const earns = mid(c.offer_pv);
  const w = { earns, space: earns - mid(c.net_pv.worst) };
  return section({
    id: "why",
    eyebrow: "The idea",
    title: "The closing date *decides the deal*.",
    kicker: "500,000 tons at $45 brings in $16.4 million after handling, in today’s money. Whether that beats what its space would have earned depends on when the site fills up.",
    ref,
    body: figure({
      name: "balance",
      live: `<p class="finding" data-said aria-live="polite">${verdict(w, LIFE.start)}</p>`,
      todo: "Drag the closing year and watch the job tip.",
      kind: "engine",
      how: "One block is $1 million in today’s money. The job fills 1.25 million cubic yards, each of which would otherwise earn $32 when the site is nearly full. Both sides are discounted at 7% a year.",
      body: `<div class="plot" data-scales>${fitted((width) => balance(width, w), [321, 977, 1275])}</div><div class="controls one">${range("years", "Years until the site is full", LIFE.min, LIFE.max, 1, LIFE.start, `${LIFE.start} years`)}</div>`,
    }),
  });
}

function quote(engine: Engine, ref: Refs) {
  const list = edges(engine.quotes(sweepPack(LIVES.unsure!, "32")));
  const at = { price: 45, pack: 0.4 };
  return `<div class="chapter" data-chapter="quote" style="--chapter:${chapter("quote").colour}">${offer(engine)}
${weigh(engine, ref)}
${section({
  id: "map",
  eyebrow: "Price map",
  title: "Every price, *every density*.",
  kicker: "The same 500,000 tons, at every price and every density. Between the two edges, the closing date decides.",
  ref,
  body: figure({
    name: "pricemap",
    finding: "Pack it twice as tight and about *half the price* will do",
    todo: "Point anywhere on the map to read the answer there.",
    kind: "engine",
    body: `<div class="controls two">${seg("maplife", "Site life left", [["short", "5–8 years left"], ["unsure", "8–20 years"], ["long", "20–40 years"]], "unsure")}${range("mapmargin", "Margin on the waste it displaces", 10, 60, 1, 32, "$32")}</div><div class="mapwrap"><div class="plot" data-map tabindex="0" role="application" aria-label="Price map. Use the arrow keys to move.">${fitted((w) => priceMap(list, w, w < 560 ? 340 : 440, at).svg, [321, 697, 995])}</div><div class="mapread" data-mapread data-tone="maybe" aria-live="polite"><p class="micro">Here</p><p class="word" data-word>It depends</p><p data-where>$45.00 a ton, packed to 0.40 tons per yd³</p><p class="nets" data-net>${heroLine(engine.quote(profile(E124)).result!).replace(", ", "<br>")}</p><a class="btn sm" href="/quote/" data-openoffer>Open this offer${icon("right")}</a></div></div>`,
  }),
})}${chapterClose}`;
}

/* ---------- Money ---------- */
const WRONG: [name: string, art: string, text: string, id: string][] = [
  [
    "Losing customers *can pay*.",
    signed([
      { label: "+8%, 4% leave from all over", value: 161_280, shown: "+$161,280" },
      { label: "+8%, 4% leave from one route", value: 381_280, shown: "+$381,280" },
      { label: "+5%, 6% leave from all over", value: -3_600, shown: "−$3,600" },
      { label: "+5%, 6% leave from one route", value: 216_400, shown: "+$216,400" },
    ]),
    "Raise prices on 1,000 accounts and some will go. If they’re neighbors, you can cancel a truck route too.",
    "51",
  ],
  [
    "The books *pick the wrong job*.",
    signed([
      { label: "Space at book value", value: 21.236, shown: "+$21.2M" },
      { label: "Space at the sales it displaces", value: -17.5, shown: "−$17.5M" },
    ]),
    "One national operator’s accounts work out to about $1.01 a cubic yard. At that price, 500,000 tons at $45 looks like a bargain.",
    "45",
  ],
  [
    "Route software *can lose money*.",
    signed([
      { label: "2% saving, a fifth kept, year 1", value: -130, shown: "−$130,000" },
      { label: "each year after", value: 120, shown: "+$120,000" },
      { label: "0.75% saving, all kept, year 1", value: 45, shown: "+$45,000" },
      { label: "each year after", value: 295, shown: "+$295,000" },
    ]),
    "At a $50 million hauler, minutes saved are only worth money once a truck comes off the road.",
    "35",
  ],
  ["The morning rush *costs $431,250*.", queueArt(), "Sixty trucks arrive in an hour at a gate that clears forty. They wait 15 minutes on average, at $115 an hour, 250 days a year.", "28"],
  ["Breakdowns *move the date*.", truckArt(), "Yearly cost of a $457,000 truck, by when you replace it. Count downtime and year 7 is cheapest.", "31"],
  ["A full truck *can be half empty*.", payloadArt(), "Light waste fills a 28-yard truck long before it’s heavy. Moving 20 tons then takes a third trip.", "23"],
  ["The smaller cell *makes more water*.", leachArt(), "With 40 inches of rain a year, an open face lets 30% of it through and a cap lets through 2%.", "12"],
  [
    "The cheaper ton *is far cheaper*.",
    `<div class="pairbars"><p>Margin per ton</p>${signed([
      { label: "Household waste", value: 50, shown: "$50.00", tone: "life" },
      { label: "Light, bulky waste", value: 35, shown: "$35.00", tone: "plain" },
    ])}<p>Margin per cubic yard</p>${signed([
      { label: "Household waste", value: 32.5, shown: "$32.50", tone: "life" },
      { label: "Light, bulky waste", value: 14, shown: "$14.00", tone: "plain" },
    ])}</div>`,
    "Thirty percent less by the ton is 57% less by the yard, and the yard is what you run out of.",
    "44",
  ],
];
function paidStop(engine: Engine, ref: Refs) {
  const view = stopView(morning, engine.paidStop(morning));
  const controls = knobs.map(([id, label, min, max, show]) =>
    range(id, label, min, max, 1, morning[id], show(morning[id])),
  );
  return section({
    id: "paid-stop",
    eyebrow: "The last pickup",
    title: "Two pounds can *cost a trip*.",
    kicker: "A second customer at the same address offers $38 to lift 300 lb. Can the truck fit both pickups and still unload on time?",
    more: ["The two-account day", "§57.65"],
    ref,
    body: figure({
      name: "paid-stop",
      kind: "engine",
      live: `<p class="finding" data-stop-result role="status">${view.headline}</p>`,
      todo: "Move the original pickup one step right, then close the gate a minute earlier.",
      body: `<fieldset disabled class="controls" aria-label="Two pickups at one address">${controls.slice(0, 3).join("")}</fieldset>
<div class="stop-settings"><details><summary>Travel, opening time, crew and body</summary>
<fieldset disabled class="controls" aria-label="Truck and hours">${controls.slice(3).join("")}</fieldset></details>
<button type="button" data-stop-reset disabled>Reset day</button></div>
<div data-stop-detail>${view.detail}</div>
<div data-stop-timeline>${view.timeline}</div>
<ul class="stop-key"><li class="stop-drive">Driving</li><li class="stop-service">Pickup</li><li class="stop-wait">Waiting</li><li class="stop-tip">Unloading</li></ul>
<details class="stop-all"><summary>See all five schedules</summary><ul data-stop-all>${view.all}</ul></details>`,
      how: "This synthetic day starts empty at 08:00. The regular stop takes 15 minutes, the extra lift five. A second dump adds 20 minutes each way and five to unload. The truck holds up to 9 short tons (st) at 0.30 st/yd³, subject to body space. The cell takes 0.50 st/yd³. Compare both pickup orders with and without an intervening dump. Charge $60/st and $110 per extra paid hour. A tie keeps the original route. All money is compared before rounding. The calculation grants no permission to dispatch or bill.",
      ref,
    }),
  });
}

function transfer(engine: Engine, ref: Refs) {
  const initial = transferInput(station, 60);
  const view = transferView(station, 60, engine.transfer(initial));
  const sliders = stationControls.map(([key, name, min, max, format]) =>
    range(key, name, min, max, 1, station[key], format(station[key])),
  );
  return section({
    id: "transfer",
    eyebrow: "The transfer station",
    title: "Would you take the *shorter trip*?",
    kicker: "Twenty trucks arrive between eight and nine. One bay can empty forty in an hour. Send all twenty at 08:59 and a line forms anyway.",
    more: ["Transfer and long haul", "§20"],
    ref,
    body: figure({
      name: "transfer",
      kind: "engine",
      live: `<p class="finding" data-trip-result role="status">${view.headline}</p>`,
      todo: "Spread arrivals over the full hour. Then take four tons off the trailer.",
      body: `<fieldset disabled class="controls" aria-label="Trips to the station">${sliders.slice(0, 3).join("")}</fieldset>
<div data-trip-chart>${view.chart}</div>
<fieldset disabled class="trip-split"><legend>Group arrivals for the average</legend>
${seg("count", "Time per group", [["60", "One hour"], ["5", "Five minutes"]], "60")}</fieldset>
<div data-trip-prices>${view.body}</div>
<div class="stop-settings"><details><summary>Bays and remaining intake</summary>
<fieldset disabled class="controls" aria-label="Station capacity">${sliders.slice(3).join("")}</fieldset></details>
<button type="button" data-trip-reset disabled>Reset station</button>
<button type="button" data-trip-save disabled>Save inputs and answer</button></div>
<details class="stop-all trip-replay"><summary>Replay the 20 truck times offline</summary>
<p>Save <b>transfer.json</b> and run this from the project folder. Use the path to your saved file.</p>
<div class="code"><button type="button" class="copy" aria-label="Copy the truck replay command">Copy</button><pre tabindex="0"><code>python3 -I -B tools/decision_checks/check.py transfer --report transfer.json</code></pre></div>
<p>See when each truck starts and finishes, in seconds after 08:00. Compare the same arrivals with one, two or three bays, then try a truck every three minutes. If the load exceeds remaining intake, the replay stops.</p></details>`,
      note: "All costs are per short ton (st). The bars show trucks per five minutes. Grouped counts spread each batch evenly. Truck times keep the actual order, with 90 seconds per unload at the first open bay.",
      how: "This example prices one 10-ton truck at $115 an hour. Direct haul pays $55 a ton at the gate. Transfer takes 20 minutes plus the average wait, $8 a ton for handling and $38 at the destination. A trailer costs $145 an hour for two hours with no minimum. The break-even trip is the direct round trip that costs the same. Compare before rounding. The intake limit applies after other loads. The example assumes clear floors and available trailers. Less truck time only frees cash if it cuts paid hours or removes a truck or route.",
      ref,
    }),
  });
}

function moneyChapter(engine: Engine, ref: Refs) {
  const tiles: Tile[] = [
    { to: "levers", label: "Top of the list", value: "$1.2M", text: "a year from pricing by which customers might leave" },
    { to: "paid-stop", label: "Last pickup", value: "2 lb", text: "can turn a gain into a loss on a $38 lift" },
    { to: "wrong", label: "Sounds wrong", value: `${WRONG.length} results`, text: "worked out in full, with their inputs" },
  ];
  const axis = [0, 0.5, 1, 1.5, 2].map((v) => `<i style="left:${((v / LEVER_TOP) * 100).toFixed(2)}%">${v ? `$${v}M` : "$0"}</i>`).join("");
  return `${chapterOpen(chapter("money"), panel(leverPanel()), tiles)}
${section({
  id: "levers",
  eyebrow: "Ranked",
  title: "Pricing, billing and routes *come first*.",
  kicker: "What each decision could add in a year, for one regional company with 100 to 200 truck routes and a landfill of its own.",
  more: ["The model behind this", "§2"],
  ref,
  body: figure({
    name: "levers",
    finding: "The top three are worth *about $1M a year* each",
    todo: "Pick a side of the business, or open a row to read its section of the plan.",
    kind: "model",
    how: "The plan’s model draws each input 20,000 times from its range. The dot is the middle draw and the bar runs from the 10th to the 90th percentile. Two more levers, renewable-gas credits and expanding the site, are in the plan.",
    ref,
    body: `<div class="sides" role="group" aria-label="Side of the business">${(Object.keys(SIDES) as Side[]).map((s) => `<button type="button" class="tag ${s}" data-side-pick="${s}" aria-pressed="false"><i></i>${escape(SIDES[s])}</button>`).join("")}</div><ol class="levers some">${LEVERS.map((l) => leverRow(l, ref)).join("")}</ol><button type="button" class="btn sm lv-more" data-more>Show all ${LEVERS.length}</button><p class="lv-axis" aria-hidden="true"><span>${axis}</span></p>`,
  }),
})}
${paidStop(engine, ref)}
${transfer(engine, ref)}
${section({
  id: "wrong",
  eyebrow: "Sounds wrong",
  title: "Eight answers that *sound wrong*.",
  kicker: "Each one is worked out in full from fixed inputs, so you can check the arithmetic yourself.",
  more: ["All the worked answers", "§appendix-k"],
  ref,
  body: `<ul class="wrongs swipe">${WRONG.map(([name, art, text, id]) => `<li class="reveal"><h4>${title(name)}</h4><div class="wrong-art">${art}</div><p>${escape(text)}</p><span>KA-WST-${id}</span></li>`).join("")}</ul>`,
})}${chapterClose}`;
}

/* ---------- Tickets ---------- */
function tickets(engine: Engine, ref: Refs) {
  const { input, loads } = month(engine);
  const b = reconcile(engine, input, APRIL_1);
  const flagged = new Map(b.flags.map((f) => [f.id, f]));
  const two = (v: number) => v.toLocaleString("en-US", { minimumFractionDigits: 2 });
  const grid = b.days
    .map((d) => {
      const seen = new Set<string>();
      const dots = loads
        .slice((d.day - 1) * 10, d.day * 10)
        .map((l) => {
          const f = flagged.get(l.id);
          const again = seen.has(l.id);
          seen.add(l.id);
          const typo = l.placed !== l.net;
          if ((f && (again || f.kind !== "duplicate_ticket_billing")) || typo)
            return `<button type="button" class="load ${typo ? "typo" : "flagged"}" data-load="${l.id}" aria-pressed="false" aria-label="Ticket ${l.id.slice(-4)}, March ${d.day}: ${typo ? "placed weight doesn’t match" : FLAGS[f!.kind]!.name.toLowerCase()}"></button>`;
          return '<i class="load"></i>';
        })
        .join("");
      return `<li data-day="${d.day}"${d.gap ? ' class="off"' : ""}><span>${d.day}</span>${dots}</li>`;
    })
    .join("");
  const tiles: Tile[] = [
    { to: "close", label: "Out of balance", value: "2.00 tons", text: "more in the cell than over the scale, all on one day" },
    { to: "close", label: "To check", value: "3 tickets", text: "entered twice, never billed, and weighed against a stale tare" },
    { to: "close", label: "Two dates", value: "Apr 1 → 2", text: "see the books before and after someone fixed the typo" },
  ];
  return `${chapterOpen(chapter("tickets"), panel(monthPanel(loads, b)), tiles)}
${section({
  id: "close",
  eyebrow: "Month end",
  title: "What the books said *on April 1*.",
  kicker: "On April 1 the landfill seems to have placed two tons more than the scale received. On April 2 someone corrects ticket 0140, and the month balances. Both versions stay on file.",
  more: ["How the ticket month works", `${repo}/blob/main/docs/ticket-month.md`],
  ref,
  body: figure({
    name: "tickets",
    finding: "One mistyped ticket explains *the whole gap*",
    todo: "Switch the date, then open a marked load.",
    kind: "engine",
    how: "The month is KA-WST-91, 200 loads with four problems planted in them. A flag points a person at the ticket to pull.",
    body: `<div class="asof">${seg("cut", "What was known on", [[APRIL_1, "Known on April 1"], [APRIL_2, "Known on April 2"]], APRIL_1)}</div>
<div class="reads">${read("in", "Received at the scale", `${two(b.received)} tons`, "199 loads, one entered twice")}${read("out", "Placed in the cell", `${two(b.placed)} tons`, "as operations recorded it")}${read("gap", "Difference", `${two(b.gap).replace("-", "−")} tons`, `all of it on March ${b.days.find((d) => d.gap)!.day}`)}</div>
<div class="month"><p class="month-key">Each block is a load. Each day has ten.</p><ol class="days" aria-label="Loads by day in March">${grid}</ol></div>
<div class="ticket" data-ticket role="status"><p class="pick">${icon("flag")}<span>Four loads are marked. Pick one to see why.</span></p></div>`,
  }),
})}${chapterClose}`;
}

/* ---------- Guardrails ---------- */
/** The refusal the wall opens on: a bare ton, the first in the book and the one the terminal above it shows. */
const FIRST = 0;
function refusalChapter(engine: Engine, ref: Refs, book: string) {
  const r = refusals[FIRST]!;
  const tiles: Tile[] = [
    { to: "units", label: "The bare ton", value: "10%", text: "error on an invoice that takes tonnes for short tons" },
    { to: "wall", label: "Defined", value: String(n.refusals), text: "refusals, each with a code and a next step" },
    { to: "wall", label: "For scripts", value: `${Object.keys(EXITS).length} exits`, text: "so a program can tell a bad input from weak evidence" },
  ];
  return `${chapterOpen(chapter("refusals"), panel(refusalPanel()), tiles)}
${section({
  id: "units",
  eyebrow: "Units",
  title: "Ask it to convert *a bare ton*.",
  kicker: "A short ton is 2,000 pounds and a tonne is about 2,205. Leave out which one you mean and it won’t pick for you.",
  more: ["Units and bases in the plan", "§9"],
  ref,
  body: figure({
    name: "units",
    finding: "“Ton” means two things, so it *won’t pick one*",
    todo: "Pick a conversion or type your own.",
    kind: "engine",
    body: `<div class="tries" role="group" aria-label="Examples">${TRIES.map(([from, to], i) => `<button type="button" class="tag" data-try="${i}" aria-pressed="${i === 0}">${escape(from)} → ${escape(to)}</button>`).join("")}</div>
<form class="term" autocomplete="off"><div class="line"><span class="prompt" aria-hidden="true">$</span><span>fwaste units convert</span><label><span>--from</span><input name="from" value="${escape(TRIES[0]![0])}" aria-label="Convert from" spellcheck="false" autocapitalize="off"></label><label><span>--to</span><input name="to" value="${escape(TRIES[0]![1])}" aria-label="Convert to" spellcheck="false" autocapitalize="off"></label><button type="submit" class="btn sm">Run</button></div><div class="output" data-output role="status">${refusalOutput(engine.units(...TRIES[0]!))}</div></form>`,
  }),
})}
${section({
  id: "wall",
  eyebrow: "The catalog",
  title: `Every reason it *can say no*.`,
  kicker: `${n.refusals} ways a waste number goes wrong, each with a code a script can read and the step that fixes it.`,
  more: ["The catalog in the plan", "§appendix-i"],
  ref,
  body: figure({
    name: "wall",
    finding: `${refusals.filter((x) => x.exit === 3).length} of ${n.refusals} are rules *no data can bend*`,
    todo: "Point at a tile to read it, or pick a family.",
    kind: "registry",
    body: `<div class="families" role="group" aria-label="Families">${areas.map((a, i) => `<button type="button" class="tag" data-family="${i}" aria-pressed="false">${escape(a.name)}<b>${a.count}</b></button>`).join("")}</div>
<div class="wallwrap"><div class="wall" data-wall="${book}" role="group" aria-label="Refusals, in code order">${refusals.map((x, i) => `<button type="button" data-exit="${x.exit}" aria-label="${x.code}" aria-pressed="${i === FIRST}" tabindex="${i === FIRST ? 0 : -1}"></button>`).join("")}</div>
<div class="refusal" data-refusal aria-live="polite"><p class="head no"><b data-r="code">FWASTE-REF-${r.code}</b><span class="exit" data-r="exit">exit ${r.exit} · ${EXITS[r.exit]}</span></p><p class="micro" data-r="area">${escape(areas[r.area]!.name)}</p><p class="cond" data-r="text">${escape(r.condition)}</p><p class="then"><span>Next</span><span data-r="next">${escape(r.next)}</span></p></div></div>`,
  }),
})}${chapterClose}`;
}

/* ---------- Evidence ---------- */
const COVERS: Record<(typeof STEPS)[number], [name: string, text: string]> = {
  manifest: ["Fix the file list", "Update the checksum of every file you touched."],
  journal: ["Rebuild the ledger", "Recalculate every hash from that ticket onward."],
  receipts: ["Rewrite the hauler’s receipt", "Replace the copy the other company holds."],
};
async function evidence(engine: Engine, ref: Refs) {
  const start = await attempt(engine, HONEST, 0);
  const tiles: Tile[] = [
    { to: "tamper", label: "Replay", value: "1M", text: "entries rebuild to the same bytes" },
    { to: "tamper", label: "Offline", value: "0", text: "network connections, and none of the ledger’s own code" },
    { to: "tamper", label: "Try it", value: "3 cover-ups", text: "each one gets you further, until someone else holds a copy" },
  ];
  return `${chapterOpen(chapter("evidence"), panel(chainPanel(await attempt(engine, 14_500, 1))), tiles)}
${section({
  id: "tamper",
  eyebrow: "Try to cheat",
  title: "Shave two tons *off a load*.",
  kicker: "Ticket T-0072 weighed 18,500 pounds. Lower it, then cover your tracks one step at a time. The checker is the real one.",
  more: ["Verification in the plan", "§50"],
  ref,
  body: figure({
    name: "evidence",
    finding: "Every cover-up fails *while the hauler keeps a copy*",
    todo: "Change the weight, then try to hide it.",
    kind: "engine",
    how: "Your browser writes a small ledger export and `fwaste-verify` checks it. The four tickets are made up.",
    body: `<div class="tamper"><div class="tamper-in">${range("weight", "Net weight on ticket T-0072", 10500, 18500, 500, 18500, "18,500 lb")}
<ol class="covers">${STEPS.map((s) => `<li>${toggle(s, COVERS[s][0])}<p>${escape(COVERS[s][1])}</p></li>`).join("")}</ol></div>
<div class="tamper-out"><ol class="links" data-links aria-label="Ledger entries">${start.links}</ol><div class="ruling ${start.state}" data-ruling role="status">${start.ruling}</div></div></div>`,
  }),
})}${chapterClose}`;
}

/* ---------- Agents ---------- */
const CHEATS: [name: string, text: string][] = [
  ["Burn airspace for a better quarter", "The space used up comes off the company’s value."],
  ["Skip maintenance near the end", "Worn trucks count against the final value."],
  ["Drop customers and claim a saving", "It counts only if a schedule shows a route came off the road."],
  ["Walk away before closure is paid for", "Decades of care stay on the books until they’re funded."],
];
/** What the running commands are for. The build stops if one of them has no place here. */
const JOBS: [job: string, text: string, words: RegExp][] = [
  ["Price and convert", "The offer on this page, and exact units.", /^(quote|units) /],
  ["Find a facility", "By ID, name, alias or distance, with its record saved as a file.", /^(site|twin card) /],
  ["Question a number", "Where it came from and what it rests on.", /^claim /],
  ["Trace the owner", "Who owns it, and how sure the match is.", /^(owner|twin link) /],
  ["Settle a conflict", "Records that disagree, side by side.", /^twin (contradictions|conflict)\b/],
  ["Open up a range", "Every filed amount behind it, and what’s still worth getting.", /^(set|twin tasks)\b/],
  ["Watch the sources", "Snapshots, rights and what changed.", /^source /],
  ["Score a forecast", "Register it first, then see who was right.", /^(twin )?forecast /],
  ["Grade the twins", "Say what counts first, then score them.", /^twin bench\b/],
  ["Prove the record", "Rebuild every hash and hand over the bundle.", /^(replay|receipt|gate|effect)\b/],
  ["Measure the space", "What each cubic yard holds, and the room left by zone.", /^airspace /],
  ["Compare hauls", "Every recorded path to a landfill: its minutes, its cost and what stops it.", /^(geo|market) /],
  ["Look up a material", "Query the records, pack them, compare them.", /^wastedb /],
  ["Brief an agent", "The tool explains itself, in JSON.", /^(robot-docs|triage|doctor)\b/],
];
function commands() {
  const live = verbs.filter((v) => v.built);
  const placed = JOBS.map(([job, text, words]) => ({ job, text, list: live.filter((v) => words.test(v.words)) }));
  const count = placed.reduce((s, p) => s + p.list.length, 0);
  if (count !== live.length || placed.some((p) => !p.list.length)) throw Error(`${live.length} commands run, and ${count} have a job on the page`);
  return `<ul class="jobs reveal">${placed
    .map((p) => `<li><p class="job"><b>${p.job}</b><i>${p.list.length}</i></p><p>${p.text}</p><p class="does">${p.list.map((v) => `<code>${escape(v.words)}</code>`).join("")}</p></li>`)
    .join("")}</ul>`;
}
/** The plan as a skyline: one block for each section, as wide as it is long to read. */
export function skyline(open?: string) {
  const short = (g: string) => g.replace(/^Part [IVX]+ · /, "");
  return `<div class="skyline">${groups
    .map((g, i) => {
      const list = entries.filter((e) => e.group === g);
      const size = list.reduce((s, e) => s + e.words, 0);
      return `<div class="skyrow" style="--h:${(i * 33) % 360}"><p><b>${escape(short(g))}</b><span>${size.toLocaleString("en-US")} words</span></p><div>${list
        .map((e) => `<a href="${e.url}" style="--w:${e.words}"${e.url === open ? ' aria-current="page"' : ""} title="${escape(`${e.label} · ${e.title}`)}"><span>${escape(e.label.replace("Appendix ", "").replace("Version ", "v"))}</span></a>`)
        .join("")}</div></div>`;
    })
    .join("")}</div>`;
}
async function agents(engine: Engine, ref: Refs) {
  return `${chapterOpen(chapter("agents"), panel(replyPanel(engine.quote(profile(E124)), n.built)), [
    { to: "session", label: "One envelope", value: "FMT-ENV-1", text: "the same JSON shape for every answer and every refusal" },
    { to: "commands", label: "Running", value: `${n.built} commands`, text: "built from source with stable Rust" },
    { to: "gym", label: "Next", value: "One company", text: "for an agent to run, scored on what it’s worth" },
    { to: "plan", label: "Open design", value: `${Math.round(words / 1000)}K words`, text: "every section linked and searchable" },
  ])}
${section({
  id: "session",
  eyebrow: "A working session",
  title: "Watch an agent *price a deal*.",
  kicker: "It gets a unit wrong, reads the reply, fixes it, and comes back with a counter that pays in every case.",
  more: ["Commands and exits in the plan", "§12"],
  ref,
  body: figure({
    name: "session",
    finding: "Five commands, from a bare ton to *a price you can stand behind*",
    todo: "Every reply is computed as it’s typed.",
    kind: "engine",
    body: `<ol class="session">${await transcript(engine)}</ol><p class="session-foot"><button type="button" class="btn sm" data-replay>${icon("redo")}<span>Run it again</span></button><span class="mono" data-ms>5 commands</span></p>`,
  }),
})}
${section({
  id: "commands",
  eyebrow: "Commands",
  title: "One tool for *the whole company*.",
  kicker: `${n.built} commands run today. The plan specifies ${n.verbs}, from routes and contracts to gas, closure and deals.`,
  more: ["Browse the repository", repo],
  ref,
  body: `${commands()}
<div class="start solo reveal"><div class="code"><button type="button" class="copy">Copy</button><pre tabindex="0"><code>git clone ${repo}
cd franken_waste_management
cargo run -p fwaste-cli -- quote special \\
  --profile tests/e2e/gate-decide-01-m0-arm/e124.json</code></pre><p>Prices the 500,000-ton offer from this page.</p></div></div>`,
})}
${section({
  id: "gym",
  eyebrow: "Next",
  title: "A waste company *an agent can run*.",
  kicker: "Trucks, customers and one landfill, scored on what the company is worth at the end. Each known way to game the score is a test that has to lose.",
  more: ["The gym in the plan", "§42"],
  ref,
  body: `<div class="gym reveal"><ul>${CHEATS.map(([a, b]) => `<li>${icon("cross")}<div><h4>${escape(a)}</h4><p>${escape(b)}</p></div></li>`).join("")}</ul></div>`,
})}
${section({
  id: "plan",
  eyebrow: "Open design",
  title: "The whole plan, *open to read*.",
  kicker: "Each block is a section, as wide as it is long.",
  more: ["Open the plan", "/plan/"],
  ref,
  body: skyline(),
})}${chapterClose}`;
}

const closing = `<section class="closing"><div class="wrap reveal"><h2 class="d2">${title("Bring it *a real offer*.")}</h2><p class="lede">Put in the tons, the price and the years you have left. Everything is worked out in your browser and stays there.</p><div class="cta"><a class="btn go" href="/quote/">Price an offer${icon("right")}</a><a class="btn" href="${repo}">Get the code${icon("out")}</a></div></div></section>`;

/**
 * `book` is where the build published the refusal catalog, and `lane` what the compactor makes of its opening lane.
 * Without a lane there is no compactor chapter.
 */
export async function home(engine: Engine, ref: Refs, book: string, lane?: Run) {
  const c = engine.quote(profile(E124)).result!;
  const no = Number(c.never_accept_at_or_below_per_st);
  const yes = Number(c.first_profitable_price_per_st);
  return [
    atlas(engine),
    stats(engine),
    ask(no, yes, ref),
    twin(chapter("storm"), stormStage(engine, chapter("storm"))),
    lane ? twin(chapter("pack"), packStage(lane, chapter("pack"))) : "",
    twin(chapter("space"), fillStage(engine, chapter("space")), room(ref)),
    twin(chapter("gas"), gasStage(engine, chapter("gas"))),
    twin(chapter("lidar"), flownStage(engine, chapter("lidar"))),
    quote(engine, ref),
    moneyChapter(engine, ref),
    tickets(engine, ref),
    refusalChapter(engine, ref, book),
    await evidence(engine, ref),
    await agents(engine, ref),
    closing,
  ].join("");
}
