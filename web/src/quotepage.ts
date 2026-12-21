/** The full-page calculator, how it is worked out and what it leaves out. */
import type { Engine } from "./engine";
import { escape } from "./html";
import { repo } from "./layout";
import { copy, icon, title, type Refs } from "./parts";
import { workbench } from "./workbench";

const STEPS: [name: string, sum: string, result: string, text: string][] = [
  ["What the job earns", "($45 − $5) × 100,000 tons × 4.10", "$16.4M", "Gate price less handling, times the tons each year. The 4.10 turns five years of income into today’s money at 7%."],
  ["What the space would earn", "1,250,000 yd³ × $32", "$40M", "The yards the job fills, times your margin on the waste they’d otherwise hold. That sale comes when the site fills, so it’s discounted from that year."],
  ["Every case you allowed", "20 years: +$6.1M · 8 years: −$6.9M", "It depends", "The worst corner is a loose load and an early closing date. Accept means even that one makes money. Decline means the best one still loses."],
];
const LIMITS: [name: string, text: string][] = [
  ["Approval", "It won’t price a load without a waste approval on file, and it never gives one."],
  ["Tonnage caps", "If your permit limits tons per year, the job may push out this year’s customers. The space is then worth more than this says."],
  ["Closure, gas and tax", "None of them are in these numbers."],
  ["Proof of displacement", "It assumes you’d have sold each yard you use. The certified version is [due in May 2027](§55)."],
];
export function quotePage(engine: Engine, ref: Refs) {
  return `<div class="chapter quotepage" data-chapter="quote" style="--chapter:#ffb454"><section class="quote-head"><div class="wrap"><p class="kick"><span class="joint on" aria-hidden="true"></span>Special-waste calculator</p><h1 class="d2">${title("Price *an offer*.")}</h1><p class="lede">Fill in what you know. Where you’re unsure, give a low and a high, and the answer covers everything between them. Nothing you type leaves this page.</p></div></section>
<section class="sec bench-sec" aria-label="Calculator"><div class="wrap"><figure class="fig" id="fig-quote" data-fig="quote"><div class="fig-body">${workbench(engine, true)}</div></figure></div></section>
<section class="sec" id="method"><div class="wrap"><div class="sec-head wide"><div><p class="eyebrow">The method</p><h2 class="d3">${title("Three steps, in *exact decimals*.")}</h2></div><a class="more" href="${repo}/blob/main/crates/fwaste-cli/src/special.rs">Read the Rust${icon("right")}</a></div>
<ol class="steps">${STEPS.map(([name, sum, result, text]) => `<li><h3>${escape(name)}</h3><p class="eq">${escape(sum)}</p><p class="result">${escape(result)}</p><p>${escape(text)}</p></li>`).join("")}</ol></div></section>
<section class="sec" id="limits"><div class="wrap"><div class="sec-head wide"><div><p class="eyebrow">The limits</p><h2 class="d3">${title("What it *leaves out*.")}</h2><p class="kicker">It’s a screen for a first conversation. Get the engineering, permit and tax answers before you sign.</p></div></div><ul class="limits">${LIMITS.map(([name, text]) => `<li><h3>${escape(name)}</h3><p>${copy(text, ref)}</p></li>`).join("")}</ul></div></section></div>`;
}
