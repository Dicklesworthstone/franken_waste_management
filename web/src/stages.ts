/**
 * The digital twins' markup: a full-width scene each, with its controls, its answer and its timeline laid over it. The
 * page is built in the state its still pictures show, which is where the twins stand for someone who has asked for less
 * motion, and every answer in it is the engine's.
 */
import { existsSync } from "node:fs";
import { join } from "node:path";
import { STATES } from "./client/sites";
import { aerial, atlas, byId, fleet, flown, ground, place, surveyed } from "./data";
import type { Engine } from "./engine";
import { closing, columns, LATEST, standing } from "./figures/atlas";
import { credit, OPENING, PLAN as FILL, pounds as tight, verdict as space, wonBack, worked as filled } from "./figures/fill";
import { BOXES, cells, verdict as measured, worked as compared } from "./figures/flown";
import { capture, verdict as gas, worked as decayed } from "./figures/gas";
import { amount, fmt, took } from "./figures/lib";
import type { Fill } from "./figures/mound";
import { day, feet, high, OPENING as ROLL, pounds, rise, verdict as pack, worked as rolled, type Run } from "./figures/pack-job";
import { RELIEF } from "./geo";
import { date, eve, OPENING as STORM, verdict as storm, worked as ran, type Storm } from "./figures/storm";
import { escape } from "./html";
import { held } from "./models/ground";
import { copy, icon, range, seg, title, type Chapter } from "./parts";
import { rainSource, START, wettest } from "./twin";

const site = place(byId(START));
const total = site.tons.reduce((a, b) => a + b, 0);

/** A search box over the landfills in the extract. */
const picker = (id: string, label: string) => `<div class="picker" data-picker><label for="pick-${id}">${escape(label)}</label><div>${icon("search")}<input id="pick-${id}" type="text" role="combobox" aria-expanded="false" aria-autocomplete="list" aria-controls="list-${id}" autocomplete="off" spellcheck="false" value="${escape(site.name)}" data-name="${escape(site.name)}"></div><ul id="list-${id}" role="listbox" aria-label="Landfills" hidden></ul></div>`;
const playButton = (what: string) =>
  `<button type="button" class="play" data-play aria-pressed="true" aria-label="Play ${what}"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path class="pause" d="M9 5v14M15 5v14"/><path class="play" d="M8 5.5v13l10.5-6.5z"/></svg></button>`;
const strip = (label: string, min: number, max: number, step: number, value: number) =>
  `<div class="track" data-strip><canvas aria-hidden="true"></canvas><input type="range" min="${min}" max="${max}" step="${step}" value="${value}" aria-label="${escape(label)}"></div>`;
const facts = (list: [name: string, label: string, value: string][]) => `<dl class="facts">${list.map(([n, l, v]) => `<div><dt>${escape(l)}</dt><dd data-n="${n}">${escape(v)}</dd></div>`).join("")}</dl>`;
/**
 * How far down each wide picture the camera looks: half way, less the scene's vertical shift. Lined up there, a picture
 * sits exactly where the live scene will be, whatever the window's height.
 */
const LOOKS: Record<string, number> = { atlas: 66.5, storm: 53.5, pack: 53, fill: 55.5, gas: 55.5, flown: 53 };
const picture = (name: string, alt: string, first = false) =>
  `<picture><source media="(max-width: 999px)" srcset="/media/${name}-tall.webp"><img src="/media/${name}.webp" alt="${escape(alt)}" width="1920" height="1380" style="--look:${LOOKS[name]}%"${first ? ' fetchpriority="high"' : ' loading="lazy" decoding="async"'}></picture>`;

interface Parts {
  fig: string;
  alt: string;
  hint: string;
  panel: string;
  /** The answer: how it went, in a few words, in a sentence, and in figures. */
  tone?: string;
  word: string;
  why: string;
  facts: [name: string, label: string, value: string][];
  strip: string;
  /** Where the data comes from, and what the engine has just done. */
  source: string;
  /**
   * How many trees a laser survey found where the scene stands, when it will add their credit to its source line: the
   * credit's room (ground.ts) is then kept in the line from the first.
   */
  held?: number;
  /** What the engine's timing says the scene has run: the scene adds the time it took (its worked()). */
  ms: string;
  /**
   * A time of the kind the scene will add (lib.ts took), which the timing's room is kept for from the first, unseen: as
   * long as the time, in figures all as wide, so that the line beside it doesn't move when the scene first runs.
   */
  took: string;
}
const stage = (c: Chapter, p: Parts) => `<section class="stage" id="${c.id}" data-chapter="${c.id}" data-fig="${p.fig}" style="--chapter:${c.colour}" aria-labelledby="${c.id}-title">
<div class="scene" data-scene>${picture(p.fig, p.alt)}<canvas aria-hidden="true"></canvas><p class="hint">${icon("hand")}${escape(p.hint)}</p></div>
<div class="wrap stage-in">
<div class="stage-copy"><p class="kick"><span class="joint on" aria-hidden="true"></span><span class="num">${c.number}</span>${escape(c.label)}</p><h2 class="d2" id="${c.id}-title">${title(c.title)}</h2><p class="lede">${copy(c.thesis)}</p><a class="sharer" href="${c.share}" data-share>${icon("link")}<span>Share this twin</span></a></div>
<div class="glass stage-panel" role="group" aria-label="Controls">${p.panel}</div>
<div class="glass stage-out" data-outcome data-tone="${p.tone ?? "maybe"}"><p class="word" data-word>${escape(p.word)}</p><p class="why" data-why role="status">${escape(p.why)}</p>${facts(p.facts)}</div>
<div class="glass stage-strip">${p.strip}</div>
<p class="stage-foot"><span class="tagged engine"><b data-ms>${escape(p.ms)}<span class="held" data-room=" in ${escape(p.took)}"></span></b></span><span data-site>${escape(p.source)}${p.held ? `<span class="held" data-room="${escape(held(p.held))}"></span>` : ""}</span></p>
</div></section>`;

/* ---------- The map ---------- */
export function atlasStage(engine: Engine, o: { pill: string; h1: string; lede: string; cta: string }) {
  const sites = columns(atlas().sites);
  closing(engine, sites, 0);
  const now = standing(sites, LATEST, 0);
  const full = sites.find((s) => s.row[0] === site.id)!.closes!;
  return `<section class="stage first" id="atlas" data-fig="atlas" aria-labelledby="hero-title">
<div class="scene" data-scene>${picture("atlas", "A 3D relief map of the United States with a glowing column at each of ${sites.length} landfills, as tall as the waste in it.", true)}<canvas aria-hidden="true"></canvas></div>
<div class="wrap stage-in">
<div class="stage-copy"><p class="pill">${o.pill}</p><h1 class="d1" id="hero-title">${o.h1}</h1><p class="lede">${escape(o.lede)}</p><div class="cta">${o.cta}</div></div>
<div class="glass stage-panel" data-card>${picker("atlas", "Find your landfill")}
<div class="one"><h2>${escape(site.name)}</h2><p data-where>${escape(site.city)}, ${STATES[site.state]} · since ${site.start}</p><div class="gauge" data-gauge style="--p:${((total / site.design) * 100).toFixed(1)}%"><i></i></div>
<dl class="facts"><div><dt>In place</dt><dd><span data-in>${amount(total)}</span> t</dd></div><div><dt>Designed for</dt><dd><span data-of>${amount(site.design)}</span> t</dd></div><div><dt>Full</dt><dd data-full>${Math.floor(full)}</dd></div></dl>
<div class="twins"><a class="tag" href="#storm" data-to="storm">Run its storm year</a><a class="tag" href="#space">Fill it up</a><a class="tag" href="#gas" data-to="gas">See its gas</a></div></div></div>
<div class="glass stage-strip"><div class="when">${playButton("the years")}<p class="bigyear"><b data-year>${Math.floor(LATEST)}</b><span data-when>from EPA filings</span></p><dl class="facts"><div><dt>Tonnes buried</dt><dd data-mass>${amount(now.mass)}</dd></div><div><dt>Taking waste</dt><dd data-room>${now.taking}</dd></div></dl></div>${strip("Year", 1960, 2070, 0.1, LATEST)}<div class="tune">${range("growth", "Waste after 2023", -3, 5, 0.5, 0, "level")}</div></div>
<p class="stage-foot"><span>Waste: EPA filings.${existsSync(join(aerial, "nation.ground")) ? ` Ground: USGS, drawn ${RELIEF} times its height. Color: NASA Blue Marble.` : ""}</span></p>
</div></section>`;
}

/* ---------- Storm ---------- */
export function stormStage(engine: Engine, c: Chapter) {
  const g = ground(site);
  const r = engine.twin<Storm>("storm", { ...g, plan: { ...STORM, ...wettest(g.z, engine.twin("terrain", { z: g.z }).below) }, drain: null });
  const says = storm(r, STORM.tank);
  const day = eve(r);
  const most = Math.max(1, r.by_trucks[0]!);
  const pad = [["0,1", "North", "M12 19V5M6 11l6-6 6 6"], ["-1,0", "West", "M19 12H5M11 6l-6 6 6 6"], ["1,0", "East", "M5 12h14M13 6l6 6-6 6"], ["0,-1", "South", "M12 5v14M6 13l6 6 6-6"]] as const;
  return stage(c, {
    fig: "storm",
    alt: "Real ground around a landfill, with rain falling, blue channels draining toward a model cell and a leachate tank beside it.",
    hint: "Drag the cell. Drag the ground to turn it.",
    panel: `${picker("storm", "Terrain and rain around")}
${range("open", "Working face", 5, 100, 5, STORM.open, `${STORM.open}% open`)}${range("divert", "Runoff ditches catch", 0, 100, 5, STORM.divert, `${STORM.divert}%`)}${range("tank", "Leachate tank", 100, 2000, 50, STORM.tank, `${STORM.tank} m³`)}${range("days", "Treatment line down", 0, 14, 1, STORM.days, `${STORM.days} days`)}
<div class="rowed"><p class="dial-head"><b>Tankers a day</b></p>${seg("trucks", "Tankers a day", ["0", "1", "2", "3", "4", "5", "6"].map((v) => [v, v]), String(STORM.trucks))}<p class="slots" data-slots aria-hidden="true">${r.by_trucks.map((v, i) => `<i class="${i === STORM.trucks ? "on" : ""}${v < 0.5 ? " dry" : ""}" style="--h:${((v / most) * 100).toFixed(1)}%"></i>`).join("")}</p></div>
<div class="rowed moves"><button type="button" class="btn go sm" data-sweep>Try every spot${icon("right")}</button><p class="pad-name">Move the cell</p><div class="pad" data-pad role="group" aria-label="Move the cell">${pad.map(([by, name, d]) => `<button type="button" data-by="${by}" aria-label="${name}"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${d}"/></svg></button>`).join("")}</div><p class="swept" data-swept role="status"></p></div>`,
    ...says,
    facts: [["uphill", "Uphill area", says.uphill], ["runon", "Runoff in", says.runon], ["treated", "Treated", says.treated], ["trips", "Tanker trips", says.trips]],
    strip: `<div class="when">${playButton("the year")}<p class="bigyear"><b data-date>${date(day, g.rain.length)}</b><span data-rain-year>${site.ground!.year}</span></p><dl class="facts"><div><dt>Rain</dt><dd data-rain>${fmt(g.rain[day]! / 10, 1)} mm</dd></div><div><dt>In the tank</dt><dd data-tank>${fmt(r.tank_hourly[day * 24]!)} m³</dd></div></dl></div>${strip("Day of the year", 0, g.rain.length - 1, 1, day)}<p class="keys"><i class="rain"></i>Rain<i class="fill"></i>Tank level<i class="down"></i>Treatment down</p>`,
    // As the scene writes it (storm.ts), so that the line is as long from the first frame.
    source: `Ground: USGS, 1.6 km around ${site.name}, ${site.state}. Rain: ${rainSource(site.ground!)}, ${site.ground!.year}.${"foot" in site && site.foot ? " The amber line is the landfill as traced on the photograph, and the cell opens on it." : "unseen" in site && site.unseen ? " The photograph of this square shows no landfill, so the record's point is likely off it; the cell opens on the busiest path near the middle." : ""}`,
    ...(site.trees ? { held: site.trees } : {}),
    ms: ran(r.hours),
    took: took(1),
  });
}

/* ---------- The machine ---------- */
/** `run` is the opening lane, worked by the same engine the page loads. */
export function packStage(run: Run, c: Chapter) {
  const says = pack(run, ROLL);
  const days = day(run, ROLL.tons);
  return stage(c, {
    fig: "pack",
    alt: "A yellow landfill compactor on steel drums with rows of tips, rolling a layer of loose waste on a block cut open to show the layers under it.",
    hint: "Drag to walk round it.",
    panel: `<button type="button" class="btn go sm look" data-toggle="inside" aria-pressed="false">Look inside the machine</button>
<div class="rowed"><p class="dial-head"><b>Passes over each lane</b></p>${seg("passes", "Passes over each lane", run.laps.map((_, i) => [String(i + 1), String(i + 1)]), String(ROLL.passes))}<p class="slots" data-slots aria-hidden="true">${run.laps.map((lap, i) => `<i class="${i === ROLL.passes - 1 ? "on" : ""}${days[i]!.hours <= ROLL.hours ? " dry" : ""}" style="--h:${high(lap.density)}%"></i>`).join("")}</p><p class="keyed slim"><i style="--c:var(--yes)"></i>Density, if the day has time for it</p></div>
${range("lift", "Loose layer", 0.3, 1, 0.05, ROLL.lift, feet(ROLL.lift))}${range("grade", "Slope of the face", 0, 0.25, 0.01, ROLL.grade, rise(ROLL.grade))}${range("tons", "Waste a day", 500, 6000, 100, ROLL.tons, `${fmt(ROLL.tons)} tons`)}${range("hours", "Time to roll it", 2, 10, 0.5, ROLL.hours, `${ROLL.hours} h`)}`,
    ...says,
    facts: [["density", "Packs to", says.density], ["hours", "Rolling a day", says.hours], ["space", "Space a day", says.space]],
    strip: `<div class="when">${playButton("the machine")}<p class="bigyear"><b data-pass>Pass 1</b><span data-when>of ${ROLL.passes}, lane 1 of 3</span></p><dl class="facts"><div><dt>Speed</dt><dd data-speed>0.0 mph</dd></div><div><dt>Diesel</dt><dd data-fuel>0.0 gal/h</dd></div></dl></div><div class="track" data-section><canvas aria-hidden="true"></canvas></div><p class="keyed ramp density"><span>Loose, ${pounds(run.loose)}</span><i></i><span>Tight</span></p>`,
    source: "Machine: the published dimensions of a 56-tonne compactor. Its motion and the waste under it: FrankenSim, 240 steps a second.",
    ms: rolled(run),
    // The machine's run, off the page in a worker, takes seconds.
    took: took(4_000),
  }).replace("</section>", `<script type="application/json" data-run>${JSON.stringify(run)}</script></section>`);
}

/* ---------- Space ---------- */
export function fillStage(engine: Engine, c: Chapter) {
  const f = engine.twin<Fill>("landfill", { site: { start: site.start, tons: site.tons, design: site.design, open: site.open }, plan: OPENING });
  const says = space(f, site, OPENING);
  return stage(c, {
    fig: "fill",
    alt: "A landfill mound cut open to show a layer for each year since it opened, with its permitted shape drawn above it.",
    hint: "Drag to turn it.",
    panel: `${picker("fill", "Landfill")}
${range("density", "Next loads packed to", 0.6, 1.05, 0.01, OPENING.density, tight(OPENING.density))}${range("soil", "Cover soil", 0, 25, 1, FILL.soil, `${FILL.soil}%`)}${range("strain", "Settles by", 5, 30, 1, FILL.strain, `${FILL.strain}%`)}${range("margin", "Margin per tonne", 5, 80, 1, FILL.margin, `$${FILL.margin}`)}
<div class="rowed"><p class="keyed"><i style="--c:#d9a85a"></i>EPA filings<i style="--c:#c9ea35"></i>Simulated<i style="--c:#2fd3a6"></i>Room gained</p></div>`,
    ...says,
    facts: [["more", "Extra waste it takes", says.more], ["worth", "Worth today", says.worth], ["settled", "Won back by settling", wonBack(f, OPENING, f.tons.length)]],
    strip: `<div class="when">${playButton("the years")}<p class="bigyear"><b data-year>${f.start + f.tons.length - 1}</b><span data-when>simulated</span></p><dl class="facts"><div><dt>In place</dt><dd data-mass>${amount(f.tons.reduce((a, b) => a + b, 0))} t</dd></div></dl></div>${strip("Year", 0, f.tons.length + 1, 0.1, f.tons.length)}<p class="keys"><i class="waste"></i>Tonnes a year<i class="line"></i>Volume used<i class="limit"></i>Permitted</p>`,
    source: credit(site, engine.twin<Fill>("landfill", { site: { start: site.start, tons: site.tons, design: site.design, open: site.open }, plan: FILL })),
    ms: filled(f),
    took: took(1),
  });
}

/* ---------- Gas ---------- */
export function gasStage(engine: Engine, c: Chapter) {
  const g = site.gas!;
  const plan = { ...FILL, ...capture(g) };
  const f = engine.twin<Fill>("landfill", { site: { start: site.start, tons: site.tons, design: site.design, open: site.open, gas: g }, plan });
  const says = gas(f.gas!);
  const filed = f.known - 1;
  return stage(c, {
    fig: "gas",
    alt: "The same mound in the dark, its buried layers glowing orange by how much methane each makes, with wells drawing it up.",
    hint: "Drag to turn it.",
    panel: `${picker("gas", "Landfill")}
${range("collect", "Captured now", 0, 95, 1, plan.collect, `${plan.collect}%`)}${range("better", "Capture after an upgrade", 0, 95, 1, plan.better, `${plan.better}%`)}${range("from", "Upgrade in", 2024, 2045, 1, FILL.better_from, String(FILL.better_from))}
<div class="rowed"><p class="keyed ramp"><span>Spent</span><i></i><span>Making the most gas</span></p></div>`,
    ...says,
    facts: [["filed", "Filed with EPA for 2023", `${fmt(g.model)} t`], ["ours", "This engine, same year", says.ours], ["fuel", "Fuel in it", says.fuel]],
    strip: `<div class="when">${playButton("the years")}<p class="bigyear"><b data-year>${f.start + filed}</b><span data-when>from filed tonnages</span></p><dl class="facts"><div><dt>Methane made</dt><dd data-made>${fmt(f.gas!.made[filed]!)} t</dd></div></dl></div>${strip("Year", 0, f.gas!.made.length - 1, 0.1, filed)}<p class="keys"><i class="made"></i>Methane, by decade buried<i class="caught"></i>Captured<i class="filed"></i>Filed figure</p>`,
    source: "Waste, decay rates, recovery and the 2023 figure: EPA Greenhouse Gas Reporting Program, equation HH-1.",
    ms: decayed(f),
    took: took(1),
  });
}

/* ---------- Lidar ---------- */
export function flownStage(engine: Engine, c: Chapter) {
  const d = flown;
  const start = "The landfill";
  const box = cells(d.size, BOXES[start]);
  const r = engine.twin("surveys", { size: d.size, before: d.mm[0], after: d.mm[1], ...box });
  const says = measured(r, box, d.step);
  const years = d.spans.map(([a, b]) => (a.slice(0, 4) === b.slice(0, 4) ? a.slice(0, 4) : `${a.slice(0, 4)}–${b.slice(2, 4)}`));
  return stage(c, {
    fig: "flown",
    alt: "A landfill measured from the air twice, with the ground that rose between the two flights in orange inside a white measuring box.",
    hint: "Drag a corner of the box to measure.",
    panel: `<div class="morph"><p class="dial-head"><b>${years[0]}</b><b>${years[1]}</b></p><div class="morph-row">${playButton("the change")}<input type="range" min="0" max="1" step="0.01" value="1" style="--p:100%" data-morph aria-label="From the first survey to the second"></div></div>
<div class="rowed"><p class="dial-head"><b>Measure</b></p><div class="tags" data-boxes role="group" aria-label="Measuring box">${Object.entries(BOXES).map(([name, share]) => `<button type="button" class="tag" data-box="${share}" aria-pressed="${name === start}">${name}</button>`).join("")}</div></div>
<div class="rowed"><p class="keyed"><i style="--c:#ffb454"></i>Rose<i style="--c:#6cc8f7"></i>Sank</p></div>`,
    word: says.word,
    why: says.why,
    facts: [["rise", "Added", says.rise], ["fall", "Removed or settled", says.fall], ["top", "Most in one spot", says.top]],
    strip: `<div class="when"><p class="bigyear"><b>Section</b><span>west to east through the box</span></p></div><div class="track" data-strip><canvas aria-hidden="true"></canvas></div>`,
    source: `Two USGS 3DEP lidar surveys of ${d.name}, ${d.state}, on 10 m cells: ${years[0]} and ${years[1]}.`,
    ...(existsSync(join(aerial, "flown.trees")) && { held: surveyed("flown") }),
    ms: compared(r.cells),
    took: took(1),
  });
}
/** How many landfills have what each twin needs. */
export const counts = {
  sites: fleet.sites.length,
  gas: fleet.sites.filter((s) => s.gas).length,
  /** Twins on their own ground: landfills with a ledger and a whole window, and those drawn by their ground alone. */
  ground: fleet.sites.filter((s) => s.grid !== undefined).length + fleet.plain.length,
  /** Of those, the ones drawn by their ground alone. */
  plain: fleet.plain.length,
};
/** How many of the filed gas figures the engine lands within a hundredth of. */
export function matched(engine: Engine) {
  let hits = 0;
  for (const s of fleet.sites) {
    if (!s.gas) continue;
    const f = engine.twin<Fill>("landfill", { site: { start: s.start, tons: s.tons, design: s.design, open: s.open, gas: s.gas }, plan: { ...FILL, horizon: 1, after: 1 } });
    if (Math.abs(f.gas!.at_filing / s.gas.model - 1) <= 0.01) hits++;
  }
  return hits;
}
