/** The offer workbench: the form on one side, the answer on the other. Drawn complete by the build. */
import type { Card, Engine, Envelope } from "./engine";
import { escape } from "./html";
import { advice, big, breaksEven, ceiling, count, curve, E124, FIELDS, mid, offerPrice, points, PRESETS, profile, sentence, sweep, tone, usd, WORD, type Key, type Offer } from "./model";
import { copy, icon } from "./parts";

const field = (o: Offer, key: Key, label = FIELDS[key].label) =>
  `<label class="field" data-field="${key}"><span>${escape(label)}</span><span class="box"><input name="${key}" inputmode="decimal" autocomplete="off" value="${escape(key === "tons" ? count(Number(o.tons)) : o[key])}" aria-describedby="err-${key}"><i>${escape(FIELDS[key].unit)}</i></span><small class="err" id="err-${key}" hidden></small></label>`;
const pair = (o: Offer, legend: string, lo: Key, hi: Key, hint: string) =>
  `<fieldset class="pair"><legend>${escape(legend)}</legend><div>${field(o, lo, "From")}${field(o, hi, "To")}</div><p>${escape(hint)}</p></fieldset>`;
const group = (legend: string, body: string) => `<fieldset class="group"><legend>${escape(legend)}</legend><div class="fields">${body}</div></fieldset>`;

/** The price dial, whose track shows where the answer changes. */
export function dial(o: Offer, c: Card) {
  const top = ceiling(c, Number(profile(o).price_per_st));
  const no = Math.max(0, Number(c.never_accept_at_or_below_per_st));
  const yes = Number(c.first_profitable_price_per_st);
  const pc = (v: number) => Math.min(1, Math.max(0, v / top)).toFixed(4);
  const price = Number(profile(o).price_per_st) || 0;
  return `<div class="dial" style="--a:${pc(no)};--b:${pc(yes)}"><input type="range" min="0.01" max="${top}" step="0.01" value="${Math.min(price, top)}" aria-label="Gate price" aria-valuetext="${escape(offerPrice(price))} a ton"><div class="zones" aria-hidden="true"><span class="no"${no > 0 ? "" : " hidden"}><b>Decline</b> <i>${no > 0 ? `to ${usd(no)}` : ""}</i></span><span class="yes"><b>Accept</b> <i>from ${usd(yes)}</i></span></div></div>`;
}

const row = (label: string, value: string, note: string) => `<div><dt>${escape(label)}</dt><dd>${escape(value)}</dd><dd class="note">${escape(note)}</dd></div>`;
function facts(o: Offer, c: Card) {
  const lo = Number(c.airspace_cy.lo);
  const hi = Number(c.airspace_cy.hi);
  const same = Math.round(lo) === Math.round(hi);
  const displaced = [Number(c.displaced_value.lo), Number(c.displaced_value.hi)] as const;
  return [
    ["Space it takes", `${same ? count(lo) : `${count(lo)}–${count(hi)}`} yd³`, `for ${count(Number(o.tons.replace(/,/g, "")) * Number(o.years))} short tons`],
    ["What the job earns", big(mid(c.offer_pv)), "in today’s money, after handling"],
    ["What the space earns", same ? big(displaced[0]) : `${big(displaced[0])}–${big(displaced[1]).slice(1)}`, "by the time it’s full, before discounting"],
  ] as const;
}

/** Everything in the answer that changes when the offer does. */
export function answer(o: Offer, e: Envelope<Card>) {
  const c = e.result!;
  const t = tone(c);
  const lines = advice(o, c);
  return {
    tone: t,
    word: breaksEven(c) ? "Break-even" : WORD[t],
    sentence: sentence(o, c),
    lines,
    facts: facts(o, c),
    get advice() {
      return lines.map((s) => `<li>${copy(s)}</li>`).join("");
    },
  };
}

/** The quote is computed again on every edit. Carry that call's cut into the CLI. */
export function quoteCommand(cut: string, annualCy?: string) {
  if (!/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z$/.test(cut)) throw Error("The quote has no valid UTC cut.");
  if (annualCy !== undefined && !/^\d{1,12}(\.\d{1,6})?$/.test(annualCy)) throw Error("Invalid annual volume.");
  const timing = annualCy === undefined ? "" : ` --annual-cy ${annualCy}`;
  return `fwaste quote special --profile my-offer.json${timing} --as-of ${cut} --json`;
}

const timing = `<section class="timing" data-timing aria-labelledby="timing-head">
<p class="eyebrow">Check the timing</p><h3 id="timing-head">When would the other waste stop fitting?</h3>
<p>The price above puts all the lost margin in the year the site would fill. Some waste may have to go elsewhere sooner. Compare both schedules using the same offer and the same amount of space.</p>
<p id="timing-basis">Enter how much space the site uses each year without the offer. Each life estimate times that volume gives the starting room. This extra input stays out of the shared link and the profile.</p>
<form data-timing-form hidden autocomplete="off" novalidate>
<label class="field"><span>Usual volume, including cover</span><span class="box"><input inputmode="decimal" maxlength="32" aria-describedby="timing-basis timing-note" data-flow><i>yd³/year</i></span></label>
<button type="submit" class="btn sm">Compare timing</button><button type="button" class="tag" data-try-flow>Try 1,000,000 yd³/year</button>
</form>
<p role="status" id="timing-note">Turn on JavaScript to compare the years here. The CLI takes this volume as <code>--annual-cy</code>.</p>
<div data-timing-output hidden></div>
<div data-timing-files hidden><p>Use “Save profile” above and run this command with the same build. The answer saved above covers the one-date price only.</p>
<div class="code"><button type="button" class="copy" aria-label="Copy the timing command">Copy</button><pre tabindex="0"><code data-timing-command></code></pre></div>
<button type="button" class="btn sm" data-save-timing>${icon("down")}<span>Save timing answer</span></button></div>
<div data-timing-review hidden><p>To check the saved years and amounts independently, run this from the repository root. Keep the files outside the repository and adjust the download paths if needed.</p>
<div class="code"><button type="button" class="copy" aria-label="Copy the timing check">Copy</button><pre tabindex="0"><code data-timing-check></code></pre></div></div>
</section>`;

/** The same UTC instant as the native E124 command in the public rebuild. */
export const EXAMPLE_CUT = "2026-01-01T00:00:00Z";

export function workbench(engine: Engine, full: boolean) {
  const o = E124;
  // The live calculator calls quote afresh on every edit with the reader's clock.
  const e = engine.quote(profile(o), new Date(EXAMPLE_CUT));
  const c = e.result!;
  const a = answer(o, e);
  const chart = curve(points(engine.quotes(sweep(o)), o), o, c, 720, 300);
  const presets = PRESETS.map((p, i) => `<button type="button" class="tag" data-preset="${i}" aria-pressed="${i === 0}">${escape(p.name)}</button>`).join("");
  return `<div class="bench" data-bench="${full ? "page" : "home"}" data-tone="${a.tone}">
<form class="bench-in" autocomplete="off" novalidate>
<div class="presets" role="group" aria-label="Start from an example">${presets}</div>
${group("The offer", field(o, "tons") + field(o, "years") + field(o, "price") + field(o, "cost"))}
${group("What you’re unsure of", pair(o, "How it packs, in tons/yd³", "aufLo", "aufHi", "Short tons in each cubic yard of airspace, cover soil included.") + pair(o, "Site life left, in years", "lifeLo", "lifeHi", "How long until the permitted room runs out."))}
${group("What the space earns otherwise", field(o, "margin", "Your usual margin") + field(o, "rate"))}
<p class="cost-note">Include the cost of closure and later care in both the offer cost and the usual margin.</p>
<button type="button" class="toggle" data-approved aria-pressed="true"><i></i>Waste approval on file</button>
</form>
<div class="bench-out">
<div class="call"><p class="word" data-word>${a.word}</p><p class="why" data-why>${escape(a.sentence)}</p></div>
<div data-answers>
<div class="priced"><p class="price"><span>At</span> <b data-price>${offerPrice(Number(profile(o).price_per_st))}</b> <span>a ton</span></p><div data-dial>${dial(o, c)}</div></div>
<ul class="advice" data-advice>${a.advice}</ul>
<div class="chartbox" data-chart><p class="chart-title">What the job nets, by when the site fills up</p><div class="plot">${chart.svg}</div><div class="tipbox" hidden></div></div>
<dl class="facts3" data-facts>${a.facts.map(([label, value, note]) => row(label, value, note)).join("")}</dl>
</div>
<div class="refused" data-refused hidden></div>
<div class="bench-tools"><button type="button" class="btn sm" data-do="link">${icon("link")}<span>Copy link</span></button><button type="button" class="btn sm" data-do="profile">${icon("down")}<span>Save profile</span></button><button type="button" class="btn sm" data-do="answer">${icon("down")}<span>Save answer</span></button>${full ? "" : `<a class="btn sm" href="/quote/" data-open>Open full page${icon("right")}</a>`}</div>
${full ? `<details class="raw" data-chart-table><summary>Read the chart as a table</summary><table class="numbers"><thead><tr><th scope="col">Years until full</th><th scope="col">Worst case</th><th scope="col">Best case</th></tr></thead><tbody data-table></tbody></table></details>` : ""}
<details class="raw" data-response><summary>See the engine’s full answer</summary><p>Save the profile and use the matching CLI build to check the price or refusal at the same time. The CLI can add recovery advice.</p><p><code data-command>${escape(quoteCommand(e.as_of))}</code></p>
<div data-review><p>Save both files outside the project. From the project root, check the amounts with the command below. Adjust the paths if you saved the files elsewhere.</p>
<div class="code"><button type="button" class="copy" aria-label="Copy the comparison command">Copy</button><pre tabindex="0"><code>python3 -I -B tools/decision_checks/check.py measurement \\
  --profile "$HOME/Downloads/my-offer.json" \\
  --quote "$HOME/Downloads/my-quote.json"</code></pre></div></div>
<div class="code"><button type="button" class="copy">Copy</button><pre tabindex="0"><code data-json>${escape(JSON.stringify(e, null, 2))}</code></pre></div></details>
</div><p class="sr" role="status" data-live></p>${full ? timing : ""}</div>`;
}
