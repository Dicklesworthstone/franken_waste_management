/** The digital twins' markup: a full-width scene each, with its controls, its answer and its timeline laid over it. */
import { fleet, flown, place, byId, ground } from "./data";
import type { Engine } from "./engine";
import { month, money, OPENING, PLAN as FILL, pounds, span } from "./figures/fill";
import { amount } from "./figures/lib";
import type { Fill } from "./figures/mound";
import { date, OPENING as STORM, type Storm } from "./figures/storm";
import { escape } from "./html";
import { copy, icon, range, seg, title, type Chapter } from "./parts";
import { START, wettest } from "./twin";

const whole = (v: number) => Math.round(v).toLocaleString("en-US");
const site = place(byId(START));

/** A search box over the landfills in the extract. */
const picker = (id: string, label: string) => `<div class="picker" data-picker><label for="pick-${id}">${escape(label)}</label><div>${icon("search")}<input id="pick-${id}" type="text" role="combobox" aria-expanded="false" aria-autocomplete="list" aria-controls="list-${id}" autocomplete="off" spellcheck="false" value="${escape(site.name)}" data-name="${escape(site.name)}"></div><ul id="list-${id}" role="listbox" aria-label="Landfills" hidden></ul></div>`;
const playButton = (what: string) =>
  `<button type="button" class="play" data-play aria-pressed="false" aria-label="Pause ${what}"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path class="pause" d="M9 5v14M15 5v14"/><path class="play" d="M8 5.5v13l10.5-6.5z"/></svg></button>`;
const strip = (label: string, min: number, max: number, step: number, value: number) =>
  `<div class="track" data-strip><canvas aria-hidden="true"></canvas><input type="range" min="${min}" max="${max}" step="${step}" value="${value}" aria-label="${escape(label)}"></div>`;
const facts = (list: [name: string, label: string, value: string][]) => `<dl class="facts">${list.map(([n, l, v]) => `<div><dt>${escape(l)}</dt><dd data-n="${n}">${escape(v)}</dd></div>`).join("")}</dl>`;
const picture = (name: string, alt: string, first = false) =>
  `<picture><source media="(max-width: 999px)" srcset="/media/${name}-tall.webp"><img src="/media/${name}.webp" alt="${escape(alt)}" width="1920" height="1080"${first ? ' fetchpriority="high"' : ' loading="lazy" decoding="async"'}></picture>`;

interface Parts {
  fig: string;
  alt: string;
  hint: string;
  panel: string;
  outcome: string;
  strip: string;
  /** Where the data comes from, and what the engine has just done. */
  source: string;
  ms: string;
}
const stage = (c: Chapter, p: Parts) => `<section class="stage" id="${c.id}" data-chapter="${c.id}" data-fig="${p.fig}" style="--chapter:${c.colour}" aria-labelledby="${c.id}-title">
<div class="scene" data-scene>${picture(p.fig, p.alt)}<canvas aria-hidden="true"></canvas><p class="hint">${icon("hand")}${escape(p.hint)}</p></div>
<div class="wrap stage-in">
<div class="stage-copy"><p class="kick"><span class="joint on" aria-hidden="true"></span><span class="num">${c.number}</span>${escape(c.label)}</p><h2 class="d2" id="${c.id}-title">${title(c.title)}</h2><p class="lede">${copy(c.thesis)}</p><a class="sharer" href="${c.share}" data-share>${icon("link")}<span>Share this twin</span></a></div>
<div class="glass stage-panel" role="group" aria-label="Controls">${p.panel}</div>
<div class="glass stage-out" data-outcome data-tone="maybe">${p.outcome}</div>
<div class="glass stage-strip">${p.strip}</div>
<p class="stage-foot"><span class="tagged engine"><b data-ms>${escape(p.ms)}</b></span><span data-site>${escape(p.source)}</span></p>
</div></section>`;

/* ---------- The map ---------- */
export function atlasStage(o: { pill: string; h1: string; lede: string; cta: string }) {
  const total = site.tons.reduce((a, b) => a + b, 0);
  return `<section class="stage first" id="atlas" data-fig="atlas" aria-labelledby="hero-title">
<div class="scene" data-scene>${picture("atlas", "A 3D map of the United States with a glowing column at each of 894 landfills, as tall as the waste in it.", true)}<canvas aria-hidden="true"></canvas></div>
<div class="wrap stage-in">
<div class="stage-copy"><p class="pill">${o.pill}</p><h1 class="d1" id="hero-title">${o.h1}</h1><p class="lede">${escape(o.lede)}</p><div class="cta">${o.cta}</div></div>
<div class="glass stage-panel" data-card>${picker("atlas", "Find your landfill")}
<div class="one"><h2>${escape(site.name)}</h2><p data-where>${escape(site.city)}, ${site.state}</p><div class="gauge" data-gauge style="--p:${((total / site.design) * 100).toFixed(1)}%"><i></i></div>
<dl class="facts"><div><dt>In place</dt><dd><span data-in>${(total / 1e6).toFixed(1)}M</span> t</dd></div><div><dt>Designed for</dt><dd><span data-of>${(site.design / 1e6).toFixed(1)}M</span> t</dd></div><div><dt>Full</dt><dd data-full>${Math.floor(site.start + site.tons.length + (site.design - total) / site.tons.at(-1)!)}</dd></div></dl>
<div class="twins"><a class="tag" href="#storm" data-to="storm">Run its storm year</a><a class="tag" href="#space">Fill it up</a><a class="tag" href="#gas" data-to="gas">See its gas</a></div></div></div>
<div class="glass stage-strip"><div class="when">${playButton("the years")}<p class="bigyear"><b data-year>1984</b><span data-when>from EPA filings</span></p><dl class="facts"><div><dt>Tonnes buried</dt><dd data-mass>2.1B</dd></div><div><dt>Taking waste</dt><dd data-room>800</dd></div></dl></div>${strip("Year", 1960, 2070, 0.1, 1984)}<div class="tune">${range("growth", "Waste after 2023", -3, 5, 0.5, 0, "level")}</div></div>
</div></section>`;
}

/* ---------- Storm ---------- */
export function stormStage(engine: Engine, c: Chapter) {
  const g = ground(site);
  const r = engine.twin<Storm>("storm", { ...g, plan: { ...STORM, ...wettest(g.z, engine.twin("terrain", { z: g.z }).below) }, drain: null });
  const dry = r.short < 0.5;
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
    outcome: `<p class="word" data-word>${dry ? "Holds all year" : `${whole(r.short)} m³ short`}</p><p class="why" data-why role="status">${dry ? "Nothing goes over." : `Fills on ${date(Math.floor(r.first! / 24))}.`}</p>${facts([["uphill", "Uphill area", `${(r.uphill_m2 / 1e4).toFixed(1)} ha`], ["runon", "Runoff in", `${whole(r.runon)} m³`], ["treated", "Treated", `${whole(r.treated)} m³`], ["trips", "Tanker trips", whole(r.trips)]])}`,
    strip: `<div class="when">${playButton("the year")}<p class="bigyear"><b data-date>${date(Math.max(0, r.start - 9))}</b><span>2025</span></p><dl class="facts"><div><dt>Rain</dt><dd data-rain>0.0 mm</dd></div><div><dt>In the tank</dt><dd data-tank>0 m³</dd></div></dl></div>${strip("Day of the year", 0, 364, 1, 0)}<p class="keys"><i class="rain"></i>Rain<i class="fill"></i>Tank level<i class="down"></i>Treatment down</p>`,
    source: `Ground: USGS, 1.6 km around ${site.name}, ${site.state}. Rain: NOAA gauge ${site.ground!.gauge}, 2025.`,
    ms: `${whole(r.hours)} hours, every hour`,
  });
}

/* ---------- Space ---------- */
export function fillStage(engine: Engine, c: Chapter) {
  const f = engine.twin<Fill>("landfill", { site: { start: site.start, tons: site.tons, design: site.design, open: site.open }, plan: OPENING });
  const more = f.takes - f.filed_takes;
  return stage(c, {
    fig: "fill",
    alt: "A landfill mound cut open to show a layer for each year since it opened, with its permitted shape drawn above it.",
    hint: "Drag to turn it.",
    panel: `${picker("fill", "Landfill")}
${range("density", "Next loads packed to", 0.6, 1.05, 0.01, OPENING.density, pounds(OPENING.density))}${range("soil", "Cover soil", 0, 25, 1, FILL.soil, `${FILL.soil}%`)}${range("strain", "Settles by", 5, 30, 1, FILL.strain, `${FILL.strain}%`)}${range("margin", "Margin per tonne", 5, 80, 1, FILL.margin, `$${FILL.margin}`)}
<div class="rowed"><p class="keyed"><i style="--c:#d9a85a"></i>EPA filings<i style="--c:#c9ea35"></i>Simulated<i style="--c:#2fd3a6"></i>Room gained</p></div>`,
    outcome: `<p class="word" data-word>+${span(f.closes! - f.filed_closes!)}</p><p class="why" data-why role="status">Full in ${month(f.closes!)} instead of ${month(f.filed_closes!)}.</p>${facts([["more", "Extra waste it takes", `+${amount(more)} t`], ["worth", "Worth today", `+${money(f.worth)}`], ["settled", "Won back by settling", "0 m³"]])}`,
    strip: `<div class="when">${playButton("the years")}<p class="bigyear"><b data-year>${f.start}</b><span data-when>EPA filing</span></p><dl class="facts"><div><dt>In place</dt><dd data-mass>0.0M t</dd></div></dl></div>${strip("Year", 0, f.tons.length + 1, 0.1, 0)}<p class="keys"><i class="waste"></i>Tonnes a year<i class="line"></i>Volume used<i class="limit"></i>Permitted</p>`,
    source: "Tonnages and design capacity: EPA Greenhouse Gas Reporting Program. The shape is a model mound on the filed footprint.",
    ms: `${f.tons.length} years, layer by layer`,
  });
}
/** The largest gain the density slider can show at the landfill the page opens on, for the copy and the cards. */
export function best(engine: Engine) {
  const s = { start: site.start, tons: site.tons, design: site.design, open: site.open };
  const f = engine.twin<Fill>("landfill", { site: s, plan: { ...FILL, density: 0.95 } });
  return { gain: span(f.closes! - f.filed_closes!), worth: money(f.worth), from: pounds(FILL.density), to: pounds(0.95) };
}

/* ---------- Gas ---------- */
export function gasStage(engine: Engine, c: Chapter) {
  const g = site.gas!;
  const f = engine.twin<Fill>("landfill", { site: { start: site.start, tons: site.tons, design: site.design, open: site.open, gas: g }, plan: FILL });
  const caught = g.recovered ? Math.round((g.recovered / g.model) * 100) : 60;
  return stage(c, {
    fig: "gas",
    alt: "The same mound in the dark, its buried layers glowing orange by how much methane each makes, with wells drawing it up.",
    hint: "Drag to turn it.",
    panel: `${picker("gas", "Landfill")}
${range("collect", "Captured now", 0, 95, 1, caught, `${caught}%`)}${range("better", "Capture after an upgrade", 0, 95, 1, 90, "90%")}${range("from", "Upgrade in", 2024, 2045, 1, FILL.better_from, String(FILL.better_from))}
<div class="rowed"><p class="keyed ramp"><span>Spent</span><i></i><span>Making the most gas</span></p></div>`,
    outcome: `<p class="word" data-word>${whole(f.gas!.collected)} t captured</p><p class="why" data-why role="status">Over the next 30 years, out of ${whole(f.gas!.next_30)} t the waste will make.</p>${facts([["filed", "Filed with EPA for 2023", `${whole(g.model)} t`], ["ours", "This engine, same year", `${whole(f.gas!.at_filing)} t`], ["fuel", "Fuel in it", "0 MMBtu"]])}`,
    strip: `<div class="when">${playButton("the years")}<p class="bigyear"><b data-year>${f.start}</b><span data-when>from filed tonnages</span></p><dl class="facts"><div><dt>Methane made</dt><dd data-made>0 t</dd></div></dl></div>${strip("Year", 0, f.gas!.made.length - 1, 0.1, 0)}<p class="keys"><i class="made"></i>Methane, by decade buried<i class="caught"></i>Captured<i class="filed"></i>Filed figure</p>`,
    source: "Waste, decay rates, recovery and the 2023 figure: EPA Greenhouse Gas Reporting Program, equation HH-1.",
    ms: `${f.gas!.made.length} years, decade by decade`,
  });
}

/* ---------- Lidar ---------- */
export function flownStage(engine: Engine, c: Chapter) {
  const d = flown;
  const box = { x0: Math.round(d.size * 0.18), y0: Math.round(d.size * 0.2), x1: Math.round(d.size * 0.82), y1: Math.round(d.size * 0.82) };
  const r = engine.twin("surveys", { size: d.size, before: d.mm[0], after: d.mm[1], ...box });
  const years = d.spans.map(([a, b]) => (a.slice(0, 4) === b.slice(0, 4) ? a.slice(0, 4) : `${a.slice(0, 4)}–${b.slice(2, 4)}`));
  return stage(c, {
    fig: "flown",
    alt: "A landfill measured from the air twice, with the ground that rose between the two flights in orange inside a white measuring box.",
    hint: "Drag a corner of the box to measure.",
    panel: `<div class="morph"><p class="dial-head"><b>${years[0]}</b><b>${years[1]}</b></p><div class="morph-row">${playButton("the change")}<input type="range" min="0" max="1" step="0.01" value="0" data-morph aria-label="From the first survey to the second"></div></div>
<div class="rowed"><p class="dial-head"><b>Measure</b></p><div class="tags" data-boxes role="group" aria-label="Measuring box"><button type="button" class="tag" data-box="0,0,1,1" aria-pressed="false">The whole square</button><button type="button" class="tag" data-box="0.18,0.2,0.82,0.82" aria-pressed="true">The landfill</button><button type="button" class="tag" data-box="0.3,0.3,0.6,0.6" aria-pressed="false">The middle</button></div></div>
<div class="rowed"><p class="keyed"><i style="--c:#ffb454"></i>Rose<i style="--c:#6cc8f7"></i>Sank</p></div>`,
    outcome: `<p class="word" data-word>+${whole(r.net_m3)} m³</p><p class="why" data-why role="status">Net change inside the box.</p>${facts([["rise", "Added", `${whole(r.rise_m3)} m³`], ["fall", "Removed or settled", `${whole(r.fall_m3)} m³`], ["top", "Most in one spot", `${(r.top_mm / 1000).toFixed(1)} m`]])}`,
    strip: `<div class="when"><p class="bigyear"><b>Section</b><span>west to east through the box</span></p></div><div class="track" data-strip><canvas aria-hidden="true"></canvas></div>`,
    source: `Two USGS 3DEP lidar surveys of ${d.name}, ${d.state}, on 10 m cells: ${years[0]} and ${years[1]}.`,
    ms: `${whole(r.cells)} cells compared`,
  });
}
/** How many landfills have what each twin needs. */
export const counts = {
  sites: fleet.sites.length,
  gas: fleet.sites.filter((s) => s.gas).length,
  ground: fleet.sites.filter((s) => s.grid !== undefined).length,
  mapped: fleet.sites.length + fleet.dots.length / 2,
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
