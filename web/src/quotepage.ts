/** The full-page calculator, how it is worked out and what it leaves out. */
import type { Engine } from "./engine";
import { escape } from "./html";
import { repo } from "./layout";
import { copy, icon, title, type Refs } from "./parts";
import { workbench } from "./workbench";

const STEPS: [name: string, sum: string, result: string, text: string][] = [
  ["What the job earns", "($45 − $5) × 100,000 tons × 4.10", "$16.4M", "Gate price less all variable costs, times the tons each year. The 4.10 turns five years of income into today’s money at 7%."],
  ["What the space would earn", "1,250,000 yd³ × $32", "$40M", "The yards the job fills, times your margin on the waste they’d otherwise hold. That sale comes when the site fills, so it’s discounted from that year."],
  ["Every case you allowed", "20 years: +$6.1M · 8 years: −$6.9M", "It depends", "The worst corner is a loose load and an early closing date. Accept means even that one makes money. Decline means the best one still loses."],
];
const INSIDE: [name: string, text: string][] = [
  ["Your own margin", "Each yard the job fills is charged at what you say you’d otherwise earn on it."],
  ["Every case at once", "The low and the high of each range are both priced, so the answer covers all of them."],
  ["Approval first", "A load needs its waste approval on file before it gets a price."],
  ["A counter price", "When the offer isn’t good enough, you get the price that is."],
];
export function quotePage(engine: Engine, ref: Refs) {
  return `<div class="chapter quotepage" data-chapter="quote" style="--chapter:#ffb454"><section class="quote-head"><div class="wrap"><p class="kick"><span class="joint on" aria-hidden="true"></span>Special-waste calculator</p><h1 class="d2">${title("Price *an offer*.")}</h1><p class="lede">Fill in what you know. The price uses the year the site would fill. Compare the endpoints year by year below to see what earlier losses could cost. Nothing you type leaves this page.</p></div></section>
<section class="sec bench-sec" aria-label="Calculator"><div class="wrap"><figure class="fig" id="fig-quote" data-fig="quote"><div class="fig-body">${workbench(engine, true)}</div></figure></div></section>
<section class="sec" id="method"><div class="wrap"><div class="sec-head wide"><div><p class="eyebrow">The method</p><h2 class="d3">${title("Three steps, in *exact decimals*.")}</h2></div><a class="more" href="${repo}/blob/main/crates/fwaste-cli/src/special.rs">Read the Rust${icon("right")}</a></div>
<ol class="steps">${STEPS.map(([name, sum, result, text]) => `<li><h3>${escape(name)}</h3><p class="eq">${escape(sum)}</p><p class="result">${escape(result)}</p><p>${escape(text)}</p></li>`).join("")}</ol></div></section>
<section class="sec" id="inside"><div class="wrap"><div class="sec-head wide"><div><p class="eyebrow">In the number</p><h2 class="d3">${title("What the price *already covers*.")}</h2><p class="kicker">Include closure and post-closure costs once in both margins. Check any separate gas and tax effects before making a decision.</p></div></div><ul class="limits">${INSIDE.map(([name, text]) => `<li><h3>${escape(name)}</h3><p>${copy(text, ref)}</p></li>`).join("")}</ul></div></section></div>`;
}
