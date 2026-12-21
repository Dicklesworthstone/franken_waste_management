/** The home page: what one offer costs, the questions the tool is for, then eight chapters, each with something to try. */
import {
  burnArt,
  chainPanel,
  cube,
  dialArt,
  funnel,
  HOLES,
  k,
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
  pinsArt,
  queueArt,
  refusalPanel,
  scaleArt,
  SIDES,
  signed,
  truckArt,
  verbPanel,
  yearColumn,
  type Panel,
  type Side,
} from "./art";
import { balance, LIFE, verdict } from "./balance";
import { density, densityBars } from "./density";
import type { Engine } from "./engine";
import { attempt, HONEST, STEPS } from "./evidence";
import { areas, counts as n, EXITS, gates, refusals, verbs } from "./facts";
import { heroLine, LIVES } from "./hero";
import { escape } from "./html";
import { repo } from "./layout";
import { big, E124, mid, profile, usd } from "./model";
import { APRIL_1, APRIL_2, balance as reconcile, FLAGS, month } from "./month";
import { chapterClose, chapterOpen, figure, icon, range, read, section, seg, title, toggle, type Chapter, type Refs, type Tile } from "./parts";
import { entries, groups, words } from "./plan";
import { edges, priceMap, sweepPack } from "./pricemap";
import { FINDINGS } from "./records";
import { refusalOutput, TRIES } from "./terminal";
import { answer, dial, workbench } from "./workbench";
import { worth, yard } from "./yard";

export const CHAPTERS: Chapter[] = [
  {
    id: "airspace",
    number: "01",
    label: "Airspace",
    colour: "#d4f53c",
    title: "Every ton *takes up room*.",
    thesis: "A permit fixes a landfill’s final shape, so the space inside is finite. Waste, cover soil and settlement decide how fast it goes.",
    share: "/airspace/",
  },
  {
    id: "quote",
    number: "02",
    label: "Quote",
    colour: "#ffb454",
    title: "Know your *walk-away price*.",
    thesis: "A big special-waste job pays you now and uses space you could sell later. FrankenWaste weighs the two for every density and closing date you think is possible.",
    share: "/quote/",
  },
  {
    id: "money",
    number: "03",
    label: "Money",
    colour: "#f49bd2",
    title: "Find where *the money is*.",
    thesis: "The plan ranks what a regional waste company could gain from each kind of decision. The inputs are mostly assumed, so trust the order more than the dollars.",
    share: "/money/",
  },
  {
    id: "tickets",
    number: "04",
    label: "Tickets",
    colour: "#6cc8f7",
    title: "Find the *two-ton typo*.",
    thesis: "What crosses the scale in a month should match what goes into the cell. FrankenWaste checks load by load, and remembers what the books said before each fix.",
    share: "/tickets/",
  },
  {
    id: "refusals",
    number: "05",
    label: "Refusals",
    colour: "#ff8577",
    title: "It asks before it *guesses*.",
    thesis: "Waste records mix short tons with tonnes, loose yards with compacted ones and wet weight with dry. FrankenWaste stops at each trap, names it and says what to type next.",
    share: "/refusals/",
  },
  {
    id: "records",
    number: "06",
    label: "Public records",
    colour: "#3fd0b4",
    title: "What the records *can prove*.",
    thesis: "EPA, EIA, NOAA and USGS publish a lot about American landfills, and their files often disagree. The project’s research atlas keeps every conflict in view.",
    share: "/records/",
  },
  {
    id: "evidence",
    number: "07",
    label: "Evidence",
    colour: "#b9a5ff",
    title: "Change a ticket and *get caught*.",
    thesis: "Every ledger entry carries a hash of the one before it. A separate program, `fwaste-verify`, rebuilds them all from the files alone, with no network.",
    share: "/evidence/",
  },
  {
    id: "status",
    number: "08",
    label: "Status",
    colour: "#e8d9a8",
    title: "What runs today, and *what comes next*.",
    thesis: "FrankenWaste is in its first milestone. There’s no packaged release yet, nobody outside the project has checked a milestone, and it hasn’t priced a real load.",
    share: "/status/",
  },
];
const chapter = (id: string) => CHAPTERS.find((c) => c.id === id)!;

export const homeNav = CHAPTERS.map(
  (c) => `<a href="#${c.id}" data-spy="${c.id}" style="--chapter:${c.colour}"><span class="joint" aria-hidden="true"></span>${escape(c.label.replace("Public records", "Records"))}</a>`,
).join("");

/* ---------- Hero ---------- */
function hero(engine: Engine) {
  const e = engine.quote(profile(E124));
  const a = answer(E124, e);
  return `<section class="hero" id="fig-hero" data-fig="hero" aria-labelledby="hero-title">
<div class="site3d"><picture><source media="(max-width: 999px)" srcset="/media/hero-tall.webp"><img src="/media/hero.webp" alt="A landfill cut open to show buried layers of waste under a working face, with one offer’s space glowing in the room that is left." width="1920" height="1080" fetchpriority="high"></picture><canvas aria-hidden="true"></canvas><div class="pins" aria-hidden="true"></div></div>
<div class="wrap hero-copy"><p class="pill"><span>Open source</span><i></i><span>Written in Rust</span><i></i><span>In development</span></p>
<h1 class="d1" id="hero-title">${title("Price every | load by the | *space it uses*.").replace(/ \| /g, " <br>")}</h1>
<p class="lede">A landfill is paid by the ton and runs out by the cubic yard. FrankenWaste works out what an offer’s space is worth, and the price where your answer should change.</p>
<div class="cta"><a class="btn go" href="/quote/">Price an offer${icon("right")}</a><a class="btn" href="${repo}">Read the code${icon("out")}</a></div></div>
<div class="wrap console-wrap"><div class="console" data-tone="${a.tone}">
<div class="console-deal"><p class="micro">The offer</p><p class="deal"><b>500,000 tons</b> over five years</p></div>
<div class="console-dials"><div class="hero-price"><p class="dial-head"><b>Gate price</b><output data-price>${usd(45)}/ton</output></p><div data-dial>${dial(E124, e.result!)}</div></div>
${range("auf", "Packs to", 0.25, 1.1, 0.05, 0.4, "0.40 tons/yd³")}
<div class="lives"><p class="dial-head"><b>Site life left</b></p>${seg("life", "Site life left", [["short", "5–8 yr"], ["unsure", "8–20 yr"], ["long", "20–40 yr"]], "unsure")}</div></div>
<div class="console-out"><p class="word" data-word>${a.word}</p><p class="why" data-short>${heroLine(e.result!)}</p><p class="sr" role="status" data-live></p></div>
<button type="button" class="console-pause" aria-pressed="false" aria-label="Pause the animation"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path class="pause" d="M9 5v14M15 5v14"/><path class="play" d="M8 5.5v13l10.5-6.5z"/></svg></button>
</div></div></section>`;
}

/* ---------- In numbers ---------- */
function stats(counter: number) {
  const list: [value: string, label: string, text: string, to: string, colour: string][] = [
    [usd(counter), "Counter price", "the $45 offer above pays in every case from here up", "#offer", "#ffb454"],
    [`${n.built} of ${n.verbs}`, "Commands running", "in the first of six milestones", "#commands", "#e8d9a8"],
    [String(n.refusals), "Refusals", "each names the problem and the next step", "#wall", "#ff8577"],
    [String(n.answers), "Worked answers", "fixed in advance, for the code to match", "#wrong", "#f49bd2"],
    ["34,267", "US records", "lined up in the research atlas", "#records", "#3fd0b4"],
    ["1M", "Ledger entries", "replay to the same bytes", "#evidence", "#b9a5ff"],
  ];
  return `<section class="stats" aria-label="FrankenWaste in numbers"><ul class="wrap">${list
    .map(([value, label, text, to, colour]) => `<li style="--c:${colour}"><a href="${to}"><b>${escape(value)}</b><strong>${escape(label)}</strong><span>${escape(text)}</span></a></li>`)
    .join("")}</ul></section>`;
}

/* ---------- The same job, two closing dates ---------- */
function weigh(engine: Engine, ref: Refs) {
  const t = String(LIFE.start);
  const c = engine.quote({ ...profile(E124), life_years: { lo: t, hi: t } }).result!;
  const earns = mid(c.offer_pv);
  const w = { earns, space: earns - mid(c.net_pv.worst) };
  return section({
    id: "why",
    level: 2,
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
      body: `<div class="plot" data-scales>${balance(1180, w)}</div><div class="controls one">${range("years", "Years until the site is full", LIFE.min, LIFE.max, 1, LIFE.start, `${LIFE.start} years`)}</div>`,
    }),
  });
}

/* ---------- The questions ---------- */
function ask(no: number, yes: number, ref: Refs) {
  const cards: [who: string, question: string, answer: string, state: string, to: string, colour: string, art: string][] = [
    ["Special-waste sales", "They’ll pay $45 a ton for 500,000 tons. Do we take it?", "Accept, decline or a counter price that holds in every case.", "Runs today", "#offer", "#ffb454", dialArt(no, yes, 45)],
    ["Scale house, controller", "The month is two tons out. Which load is wrong?", "The day, the tickets to pull, and what the books said before the fix.", "Runs on synthetic months", "#close", "#6cc8f7", scaleArt()],
    ["Auditor, lender", "Can I trust this export without trusting whoever made it?", "An offline checker that names the first record that doesn’t fit.", "Runs today", "#tamper", "#b9a5ff", linkArt()],
    [
      "Landfill engineer",
      "How many years are left, and by which density?",
      "Life estimates that carry their definition, so two can be compared.",
      "Worked examples",
      "#density",
      "#d4f53c",
      lifeArt(density(0.65, 120, 90).map((r) => [r.what, r.life])),
    ],
    ["Analyst, investor", "Do these two federal records describe one landfill?", "Every candidate match, and a stop when the evidence can’t settle it.", "Offline research", "#bethlehem", "#3fd0b4", pinsArt()],
    ["Agent builder", "Can a model run this company without gaming the score?", "Typed commands now. Next, a simulated company scored on its long-run value.", "In design", "#gym", "#e8d9a8", burnArt()],
  ];
  return section({
    id: "ask",
    level: 2,
    eyebrow: "Who it’s for",
    title: "Six questions it’s *built to answer*.",
    ref,
    body: `<ul class="bento swipe">${cards
      .map(
        ([who, q, a, state, to, colour, art]) =>
          `<li class="reveal" style="--c:${colour}"><a href="${to}"><div class="bento-art">${art}</div><p class="who">${escape(who)}</p><h3>${escape(q)}</h3><p class="gets">${escape(a)}</p><p class="state${state.startsWith("Runs") ? " on" : ""}">${escape(state)}${icon("down")}</p></a></li>`,
      )
      .join("")}</ul>`,
  });
}

/* ---------- 01 Airspace ---------- */
function airspace(ref: Refs) {
  const near = worth(32, 7, 5);
  const far = worth(32, 7, 40);
  const tiles: Tile[] = [
    { to: "density", label: "Density", value: "21 months", text: "between closing dates, from three readings of one density" },
    { to: "yard", label: "Scarcity", value: `${(near / far).toFixed(1)}×`, text: "more for a cubic yard with 5 years left than with 40" },
    { to: "holes", label: "To scale", value: "1.25M yd³", text: "gone to one 500,000-ton offer" },
  ];
  return `${chapterOpen(chapter("airspace"), panel(yearColumn()), tiles)}
${section({
  id: "density",
  eyebrow: "Density",
  title: "One landfill, *three densities*.",
  kicker: "“Tons per cubic yard” can mean the waste alone, the waste with its cover soil, or what’s left after settling. FrankenWaste won’t use a density until it knows which.",
  more: ["The airspace ledger in the plan", "§25"],
  ref,
  body: figure({
    name: "density",
    live: `<p class="finding" data-takeaway>Same site, same trash: closing day moves by <b>21 months</b>.</p>`,
    todo: "Move the soil and the settlement. The tonnage stays the same.",
    kind: "example",
    how: "KA-WST-05, one of the project’s fixed worked examples: 500,000 short tons a year going into 10 million cubic yards of room.",
    ref,
    body: `<div class="controls">${range("rho", "Compacted waste", 0.5, 0.9, 0.01, 0.65, "0.65 tons/yd³")}${range("cover", "Cover soil", 0, 300, 10, 120, "120,000 yd³")}${range("settle", "Settlement", 0, 200, 10, 90, "90,000 yd³")}</div><div data-bars>${densityBars(density(0.65, 120, 90))}</div>`,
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
    body: `<div class="controls">${range("margin", "Margin on a cubic yard", 5, 80, 1, 32, "$32")}${range("rate", "Discount rate", 1, 15, 0.5, 7, "7%")}</div><div class="plot" data-plot>${yard(1200, 5, 32, 7).svg}</div>`,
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
})}${chapterClose}`;
}

/* ---------- 02 Quote ---------- */
function quote(engine: Engine, ref: Refs, no: number, yes: number) {
  const list = edges(engine.quotes(sweepPack(LIVES.unsure!, "32")));
  const at = { price: 45, pack: 0.4 };
  const art: Panel = {
    name: "The answer at every price",
    source: "Computed by the engine",
    body: priceMap(list, 480, 330, at).svg,
    key: `${k("no", "decline")}${k("maybe", "depends")}${k("yes", "accept")}${k("spot", "the $45 offer")}`,
  };
  const tiles: Tile[] = [
    { to: "offer", label: "Counter price", value: usd(yes), text: "a ton or more, and the offer pays in every case" },
    { to: "offer", label: "Walk away", value: usd(no), text: "a ton or less, and it loses in every case" },
    { to: "map", label: "Price map", value: "Any price", text: "against any density, for three closing dates" },
  ];
  return `${chapterOpen(chapter("quote"), panel(art), tiles)}
${section({
  id: "offer",
  eyebrow: "Calculator",
  title: "Should you *take the load*?",
  kicker: "Change anything. The Rust behind the `fwaste` command line answers here, inside your browser, and nothing you type leaves the page.",
  more: ["Open the full-page version", "/quote/"],
  ref,
  body: figure({
    name: "quote",
    finding: "One offer, tested in *every case you allow*",
    todo: "Enter an offer, or drag the price until the answer changes.",
    kind: "engine",
    how: "A screening calculation. It assumes the job displaces other waste one yard for one yard, valued in the year the site fills. It doesn’t approve the waste, and it leaves out closure cost, gas, tax and annual tonnage limits.",
    body: workbench(engine, false),
  }),
})}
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
    body: `<div class="controls two">${seg("maplife", "Site life left", [["short", "5–8 years left"], ["unsure", "8–20 years"], ["long", "20–40 years"]], "unsure")}${range("mapmargin", "Margin on the waste it displaces", 10, 60, 1, 32, "$32")}</div><div class="mapwrap"><div class="plot" data-map tabindex="0" role="application" aria-label="Price map. Use the arrow keys to move.">${priceMap(list, 820, 440, at).svg}</div><div class="mapread" data-mapread data-tone="maybe" aria-live="polite"><p class="micro">Here</p><p class="word" data-word>It depends</p><p data-where>$45.00 a ton, packed to 0.40 tons per yd³</p><p class="nets" data-net>${heroLine(engine.quote(profile(E124)).result!).replace(", ", "<br>")}</p><a class="btn sm" href="/quote/" data-openoffer>Open this offer${icon("right")}</a></div></div>`,
  }),
})}${chapterClose}`;
}

/* ---------- 03 Money ---------- */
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
function moneyChapter(ref: Refs) {
  const tiles: Tile[] = [
    { to: "levers", label: "Top of the list", value: "$1.2M", text: "a year from pricing by which customers might leave" },
    { to: "levers", label: "Ranked", value: `${LEVERS.length} levers`, text: "from pricing and routes to gas, water and scrap" },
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
    note: "No field study has measured how much better these decisions can get, so read this as an ordering.",
    how: "The dot is the middle of 20,000 simulated draws and the bar runs from the 10th to the 90th percentile. Two levers aren’t shown: selling renewable-gas credits, which needs a gas plant, and expanding the site.",
    ref,
    body: `<div class="sides" role="group" aria-label="Side of the business">${(Object.keys(SIDES) as Side[]).map((s) => `<button type="button" class="tag ${s}" data-side-pick="${s}" aria-pressed="false"><i></i>${escape(SIDES[s])}</button>`).join("")}</div><ol class="levers some">${LEVERS.map((l) => leverRow(l, ref)).join("")}</ol><button type="button" class="btn sm lv-more" data-more>Show all ${LEVERS.length}</button><p class="lv-axis" aria-hidden="true"><span>${axis}</span></p>`,
  }),
})}
${section({
  id: "wrong",
  eyebrow: "Sounds wrong",
  title: "Eight answers that *sound wrong*.",
  kicker: "Each is a worked answer with fixed inputs. They’re written down before the code exists, so the code has something to get right.",
  more: ["All the worked answers", "§appendix-k"],
  ref,
  body: `<ul class="wrongs swipe">${WRONG.map(([name, art, text, id]) => `<li class="reveal"><h4>${title(name)}</h4><div class="wrong-art">${art}</div><p>${escape(text)}</p><span>KA-WST-${id}</span></li>`).join("")}</ul>`,
})}${chapterClose}`;
}

/* ---------- 04 Tickets ---------- */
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
    how: "The month is KA-WST-91, a synthetic fixture of 200 loads. A flag is a reason to look at a ticket. FrankenWaste never decides what a customer owes.",
    body: `<div class="asof">${seg("cut", "What was known on", [[APRIL_1, "Known on April 1"], [APRIL_2, "Known on April 2"]], APRIL_1)}</div>
<div class="reads">${read("in", "Received at the scale", `${two(b.received)} tons`, "199 loads, one entered twice")}${read("out", "Placed in the cell", `${two(b.placed)} tons`, "as operations recorded it")}${read("gap", "Difference", `${two(b.gap).replace("-", "−")} tons`, `all of it on March ${b.days.find((d) => d.gap)!.day}`)}</div>
<div class="month"><p class="month-key">Each block is a load. Each day has ten.</p><ol class="days" aria-label="Loads by day in March">${grid}</ol></div>
<div class="ticket" data-ticket role="status"><p class="pick">${icon("flag")}<span>Four loads are marked. Pick one to see why.</span></p></div>`,
  }),
})}${chapterClose}`;
}

/* ---------- 05 Refusals ---------- */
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
  kicker: `The project has written down ${n.refusals} so far, most of them before the code that will raise them.`,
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

/* ---------- 06 Records ---------- */
const records = (ref: Refs) => `${chapterOpen(chapter("records"), panel(funnel()), [
  { to: "bethlehem", label: "One site, two pins", value: "319 m", text: "apart, and the storage it needs differs twenty-fold" },
  { to: "survive", label: "Measured twice", value: "26", text: "of 4,184 landfill records surveyed more than once" },
  { to: "survive", label: "Matched", value: "1,119", text: "of the 1,120 links the check requires, so it still fails" },
])}
${section({
  id: "bethlehem",
  eyebrow: "One site, two pins",
  title: "Move the pin and *the answer changes*.",
  kicker: "Two federal records for a landfill named Bethlehem sit 319 meters apart. Give both the same rain, the same assumed cell and the same two trucks a day. Far more land drains toward the second.",
  more: ["How the storm comparison works", `${repo}/blob/main/docs/storm-operations.md`],
  ref,
  body: figure({
    name: "bethlehem",
    finding: "The second location runs short by *20 times as much*",
    todo: "Same rain and same equipment, from two reported locations.",
    kind: "record",
    note: "Both runs are scenarios with a hypothetical cell. Neither is a finding about the real site.",
    body: `<div class="twopins"><div class="spots" role="img" aria-label="Unmet storage: 34.4 cubic meters at the first location, 716.1 at the second, 319 meters away."><svg viewBox="0 0 900 230" preserveAspectRatio="none" aria-hidden="true"><g class="contour" fill="none">${contours()}</g></svg><p>319 m</p><i class="a" style="--d:${(Math.sqrt(34.4) * 2).toFixed(1)}px"></i><i class="b" style="--d:${(Math.sqrt(716.1) * 2).toFixed(1)}px"></i></div><dl><div><dt>First record</dt><dd><b>34.4 m³</b> short of storage</dd></div><div><dt>Second record</dt><dd><b>716.1 m³</b> short of storage</dd></div></dl></div>`,
  }),
})}
${section({
  id: "survive",
  eyebrow: "What holds up",
  title: "What’s left *after the checks*.",
  kicker: "The atlas counts how many records survive each check, and exits with an error when a required one falls short.",
  more: ["How the national atlas is built", `${repo}/blob/main/docs/us-waste-twin.md`],
  ref,
  body: figure({
    name: "records",
    finding: "Each dot is *one record, group or link*",
    todo: "Pick a question to see how much holds up.",
    kind: "record",
    note: "Counts from the project’s December 2026 research edition. The atlas itself stays offline, because some of its sources can’t be republished.",
    body: `<div class="controls stack">${seg("finding", "Question", FINDINGS.map((f) => [f.id, f.tab]), FINDINGS[0]!.id)}</div><div class="found"><div class="field2d"><canvas role="img" aria-label="${escape(FINDINGS[0]!.alt)}"></canvas></div><div class="found-copy" aria-live="polite"><p class="bignum" data-big>${FINDINGS[0]!.big}</p><p data-text>${escape(FINDINGS[0]!.text)}</p></div></div>`,
  }),
})}${chapterClose}`;
/** Relief lines for the backdrop of the two locations: drawn, and not a survey of anywhere. */
function contours() {
  let s = "";
  for (let i = 0; i < 9; i++) {
    const pts: string[] = [];
    for (let x = 0; x <= 900; x += 30) pts.push(`${x} ${(24 + i * 24 + Math.sin(x / 130 + i * 0.35) * 16 + Math.sin(x / 57 + i) * 4).toFixed(1)}`);
    s += `<path d="M${pts.join("L")}"/>`;
  }
  return s;
}

/* ---------- 07 Evidence ---------- */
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
    finding: "Every cover-up fails *until the hauler’s copy goes too*",
    todo: "Change the weight, then try to hide it.",
    kind: "engine",
    how: "Your browser writes a small ledger export and `fwaste-verify` checks it. The four tickets are made up.",
    body: `<div class="tamper"><div class="tamper-in">${range("weight", "Net weight on ticket T-0072", 10500, 18500, 500, 18500, "18,500 lb")}
<ol class="covers">${STEPS.map((s) => `<li>${toggle(s, COVERS[s][0])}<p>${escape(COVERS[s][1])}</p></li>`).join("")}</ol></div>
<div class="tamper-out"><ol class="links" data-links aria-label="Ledger entries">${start.links}</ol><div class="ruling ${start.state}" data-ruling role="status">${start.ruling}</div></div></div>`,
  }),
})}${chapterClose}`;
}

/* ---------- 08 Status ---------- */
const TODAY: [name: string, text: string][] = [
  ["Special-waste quotes", "with the price where the answer flips"],
  ["Exact unit conversion", "mass, volume and energy, each with its basis"],
  ["A tamper-evident ledger", "and an offline checker that shares none of its code"],
  ["Ticket-month balancing", "load by load, at any past date"],
];
/** What each piece hands to the next one. */
const CHAIN: [name: string, text: string, gives: string, on: boolean, glyph: string][] = [
  ["Weigh the loads", "Match tickets to what was placed.", "tons", true, '<path d="M6 34h36M10 34v-6h28v6M16 28V16h16v12M24 16V9M18 9h12"/>'],
  ["Measure the density", "Tons placed over surveyed volume.", "tons per yd³", false, '<path d="M24 7 41 16v17L24 42 7 33V16zM7 16l17 9 17-9M24 25v17"/>'],
  ["Value the space", "Room left and a closing date set its price.", "$ per yd³", false, '<path d="M7 41V7M7 41h34M12 34c14-1 22-8 26-24"/>'],
  ["Quote the next job", "A measured range beats a guessed one.", "a signed price", true, '<path d="M8 25 25 8h15v15L23 40zM33 15h.01"/>'],
  ["Pay for the ending", "Set money aside for the cap and decades of care.", "a closing date", false, '<path d="M5 36c8-16 14-22 19-22s11 6 19 22zM16 24c5 3 11 3 16 0M24 36V21"/>'],
];
const CHEATS: [name: string, text: string][] = [
  ["Burn airspace for a better quarter", "The space used up comes off the company’s value."],
  ["Skip maintenance near the end", "Worn trucks count against the final value."],
  ["Drop customers and claim a saving", "It counts only if a schedule shows a route came off the road."],
  ["Walk away before closure is paid for", "Decades of care stay on the books until they’re funded."],
];
const MILESTONES: [id: string, date: string, name: string, text: string][] = [
  ["M0", "Feb 2027", "Exact foundations", "Units, ledger, checker and the first quote"],
  ["M1", "May 2027", "One company, one season", "A simulated hauler and landfill for an agent to run"],
  ["M1.5", "Aug 2027", "Checkpoint", "The checks that didn’t fit into M1"],
  ["M2", "Nov 2027", "The whole company", "Recycling, city contracts, and an operator’s own tickets"],
  ["M3", "May 2028", "Capital and deals", "Expansions, acquisitions and a terminal dashboard"],
  ["M4", "Nov 2028", "Books that post", "Five simulated years through FrankenAccounting"],
];
function commands() {
  const families = [...new Set(verbs.map((v) => v.family))]
    .map((name) => ({ name, list: verbs.filter((v) => v.family === name).sort((a, b) => Number(b.built) - Number(a.built)) }))
    .sort((a, b) => b.list.filter((v) => v.built).length - a.list.filter((v) => v.built).length || b.list.length - a.list.length || a.name.localeCompare(b.name));
  return `<div class="cmds" data-field>${families
    .map((g) => `<p${g.list.some((v) => v.built) ? ' class="lit"' : ""}><span>${escape(g.name)}</span>${g.list.map((v) => `<i${v.built ? ' class="on"' : ""} data-c="${escape(`${v.words}|${v.milestone}|${v.section}`)}"></i>`).join("")}</p>`)
    .join("")}</div>`;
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
const status = (ref: Refs) => `${chapterOpen(chapter("status"), panel(verbPanel()), [
  { to: "commands", label: "Running", value: `${n.built} of ${n.verbs}`, text: "commands, built from source with stable Rust" },
  { to: "gym", label: "Next", value: "One company", text: "for an agent to run, scored on what it’s worth" },
  { to: "roadmap", label: "To pass", value: `${n.gates} checks`, text: "between here and the last milestone" },
  { to: "plan", label: "Written down", value: `${Math.round(words / 1000)}K words`, text: "of plan, every section linked and searchable" },
])}
${section({
  id: "commands",
  eyebrow: "Running",
  title: "What you can *use now*.",
  kicker: "Lit squares run today. The rest are planned, down to their names and flags.",
  more: ["Browse the repository", repo],
  ref,
  body: `${figure({ name: "commands", finding: `${n.built} commands run, *${n.verbs - n.built} are named and waiting*`, todo: "Point at a square to see its command.", kind: "registry", body: `${commands()}<p class="named" data-named><code>fwaste quote special</code> <span>priced the offer at the top of this page</span></p>` })}
<div class="start reveal"><ul class="today">${TODAY.map(([a, b]) => `<li>${icon("check")}<p><strong>${escape(a)}</strong> <span>${escape(b)}</span></p></li>`).join("")}</ul><div class="code"><button type="button" class="copy">Copy</button><pre tabindex="0"><code>git clone ${repo}
cd franken_waste_management
cargo run -p fwaste-cli -- quote special \\
  --profile tests/e2e/gate-decide-01-m0-arm/e124.json</code></pre><p>Prices the 500,000-ton offer from the top of this page.</p></div></div>`,
})}
${section({
  id: "chain",
  eyebrow: "How it fits together",
  title: "Each answer *improves the next*.",
  kicker: "One set of books for the whole company, so a figure learned in one place is there for the next. Connecting the five is the next milestone’s job.",
  more: ["How the pieces fit together", "§6"],
  ref,
  body: `<ol class="chain reveal">${CHAIN.map(
    ([name, text, gives, on, glyph]) =>
      `<li class="${on ? "on" : ""}"><svg viewBox="0 0 48 48" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${glyph}</svg><h4>${escape(name)}</h4><p>${escape(text)}</p><span class="when">${on ? "Runs today" : "Due May 2027"}</span><span class="gives">${escape(gives)}</span></li>`,
  ).join("")}</ol>`,
})}
${section({
  id: "gym",
  eyebrow: "Next",
  title: "A waste company *an agent can run*.",
  kicker: "The next milestone gives an agent a simulated company with trucks, customers and one landfill. The plan lists the known ways to cheat its score, and each becomes a test that has to lose.",
  more: ["The gym in the plan", "§42"],
  ref,
  body: `<div class="gym reveal"><figure><figcaption>Burning half a million cubic yards for a better quarter</figcaption>${burnArt()}<p>KA-WST-74: space marked at $14 a cubic yard.</p></figure><ul>${CHEATS.map(([a, b]) => `<li>${icon("cross")}<div><h4>${escape(a)}</h4><p>${escape(b)}</p></div></li>`).join("")}</ul></div>`,
})}
${section({
  id: "roadmap",
  eyebrow: "To pass",
  title: `${n.gates} checks, *six milestones*.`,
  kicker: "Each square is a check with its pass rule already written, and one more applies throughout. The dates are targets. A milestone closes when an independent rerun passes.",
  more: ["Milestones and exit checks", "§55"],
  ref,
  body: `<ol class="road reveal">${MILESTONES.map(([id, date, name, text], i) => {
    const due = gates.filter((g) => g.milestone === id || (id === "M0" && g.milestone === "Week 1")).length;
    const verbCount = verbs.filter((v) => v.milestone === id).length;
    return `<li${i ? "" : ' class="now"'}><div class="stackup" role="img" aria-label="${due} checks${i ? "" : ", under way"}">${"<i></i>".repeat(due)}</div><p class="when"><b>${id}</b> ${date}${i ? "" : "<span>Under way</span>"}</p><h4>${escape(name)}</h4><p>${escape(text)}</p><p class="tally">${due} checks${verbCount ? ` · ${verbCount} ${verbCount === 1 ? "command" : "commands"}` : ""}</p></li>`;
  }).join("")}</ol>`,
})}
${section({
  id: "plan",
  eyebrow: "Written down",
  title: "The whole plan, *open to read*.",
  kicker: "Each block is a section, as wide as it is long.",
  more: ["Open the plan", "/plan/"],
  ref,
  body: skyline(),
})}${chapterClose}`;

const closing = `<section class="closing"><div class="wrap reveal"><h2 class="d2">${title("Got an offer you’re *not sure about*?")}</h2><p class="lede">Put the numbers in. They stay in your browser.</p><div class="cta"><a class="btn go" href="/quote/">Price an offer${icon("right")}</a><a class="btn" href="${repo}">Read the code${icon("out")}</a></div></div></section>`;

/** `book` is where the build published the refusal catalog. */
export async function home(engine: Engine, ref: Refs, book: string) {
  const c = engine.quote(profile(E124)).result!;
  const no = Number(c.never_accept_at_or_below_per_st);
  const yes = Number(c.robust_accept_price_per_st);
  return [
    hero(engine),
    stats(yes),
    weigh(engine, ref),
    ask(no, yes, ref),
    airspace(ref),
    quote(engine, ref, no, yes),
    moneyChapter(ref),
    tickets(engine, ref),
    refusalChapter(engine, ref, book),
    records(ref),
    await evidence(engine, ref),
    status(ref),
    closing,
  ].join("");
}
