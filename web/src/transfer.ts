/** The same twenty arrivals seen as counts or as individual trucks.
 * The Rust engine prices both waits. This view only rounds for display. */
import type { Envelope } from "./engine";

export const station = { spread: 0, direct: 45, trailer: 240, bays: 1, intake: 10 };
export type Station = typeof station;
export const controls = [
  ["spread", "Arrival window", 0, 60, (n: number) => n ? `${n} min` : "All at once"],
  ["direct", "Direct round trip", 30, 90, (n: number) => `${n} min`],
  ["trailer", "Trailer payload", 200, 240, (n: number) => `${(n / 10).toFixed(1)} st`],
  ["bays", "Unload bays", 1, 3, String],
  ["intake", "Intake left for this truck", 8, 20, (n: number) => `${n} st`],
] as const;

export function transferInput(s: Station, width: number) {
  if (![5, 60].includes(width) || controls.some(([k, , lo, hi]) =>
    !Number.isInteger(s[k]) || s[k] < lo || s[k] > hi)) throw Error("Invalid transfer controls.");
  // Minutes in twentieths. Use only integer arithmetic at band boundaries.
  const bands = Array.from({ length: 60 / width }, () => ({ minutes: String(width), arrivals: 0 }));
  const arrival_minutes = Array.from({ length: 20 }, (_, i) => {
    const time = s.spread === 0 ? 59 * 20 : (60 - s.spread) * 20 + i * s.spread;
    bands[Math.floor(time / (width * 20))]!.arrivals++;
    return String(time / 20);
  });
  return {
    basis: "st", truck_payload: "10", truck_usd_hour: "115", direct_min: String(s.direct), direct_gate: "55",
    local_min: "20", handling: "8", trailer_payload: String(s.trailer / 10), assumed_haul_usd_hour: "145",
    round_trip_min: "120", destination_fee: "38", intake_left: String(s.intake),
    queue: { kind: "recorded", bands, bays: s.bays, service_min: "1.5", arrival_minutes },
  };
}

export type TransferInput = ReturnType<typeof transferInput>;
interface Q { num: string; den: string }
interface Price {
  comparison: {
    per: string;
    direct_usd: Q;
    transfer_usd: Q;
    transfer_advantage_usd: Q;
    break_even_minutes: Q;
    limit_gate_usd: Q;
  };
  local_usd: Q;
  wait_usd: Q;
  line_haul_usd: Q;
  collection_minutes_freed: Q;
}
interface Delay { average_min: Q; total_truck_min: Q; maximum_min: Q; drain_min: Q }
export interface TransferReading {
  kind: "report";
  synthetic: true;
  action: null;
  cash_saving_usd: null;
  scenario: {
    kind: "replay";
    day: {
      recorded: boolean;
      waits: { minutes: Q; arrivals: Q; service_min: Q; bays: number; fluid: Delay; events: Delay };
      fluid: Price; events: Price;
      ranking_changes: boolean;
    };
  };
}
export type TransferAnswer = Envelope<TransferReading> & { world: string; receipts: unknown[] };

function check(ok: boolean) {
  if (!ok) throw Error("The engine answer does not match this comparison.");
}

function amount(x: Q) {
  const n = Number(x.num), d = Number(x.den);
  check(typeof x.num === "string" && String(n) === x.num && Number.isSafeInteger(n)
    && typeof x.den === "string" && String(d) === x.den && Number.isSafeInteger(d) && d > 0);
  return n / d;
}

// Half away from zero, including exact half cents such as $63.625.
function show(x: Q) {
  amount(x);
  const n = BigInt(x.num), d = BigInt(x.den);
  const u = ((n < 0n ? -n : n) * 200n + d) / (2n * d);
  return `${u / 100n}.${String(u % 100n).padStart(2, "0")}`;
}

function row(title: string, s: Station, price: Price, wait: Delay) {
  const c = price.comparison;
  const minutes = amount(wait.average_min);
  const difference = amount(c.transfer_advantage_usd);
  // These are consistency checks for this bounded example. Use the
  // engine's unrounded sign for the ranking, even below a cent.
  const same = (a: number, b: number) => Math.abs(a - b) < 1e-9;
  check(c.per === "st" && minutes >= 0 && minutes <= amount(wait.maximum_min)
    && same(20 * minutes, amount(wait.total_truck_min)) && amount(wait.drain_min) >= 0
    && same(amount(c.direct_usd), 55 + s.direct * 115 / 600)
    && same(amount(price.line_haul_usd), 2900 / s.trailer)
    && same(amount(price.wait_usd), 115 * minutes / 600)
    && same(amount(price.local_usd), 115 * 20 / 600)
    && same(amount(c.transfer_usd), 46 + amount(price.line_haul_usd) + amount(price.local_usd) + amount(price.wait_usd))
    && same(amount(c.transfer_usd) - s.direct * 115 / 600, amount(c.limit_gate_usd))
    && same((amount(c.transfer_usd) - 55) * 600 / 115, amount(c.break_even_minutes))
    && same(amount(c.direct_usd) - amount(c.transfer_usd), difference)
    && same(amount(price.collection_minutes_freed), s.direct - 20 - minutes));
  const lower = difference > 0 ? "Transfer" : difference < 0 ? "Direct" : "Tie";
  const gap = Math.abs(difference) < 0.01 ? "under 1¢" : `$${show(c.transfer_advantage_usd)}`;
  const summary = difference === 0 ? "Same cost" : `${lower} by ${gap}`;
  const detail = `<li><div><b>${title}</b><span>${show(wait.average_min)} min in line</span></div>
<p><strong>${summary}</strong><span>Transfer $${show(c.transfer_usd)}/st</span></p>
<small>Break-even trip ${show(c.break_even_minutes)} min</small></li>`;
  return { lower, detail };
}

function arrivals({ queue }: TransferInput) {
  const grouped = Array.from({ length: 12 }, () => 0);
  for (const t of queue.arrival_minutes) {
    const i = Math.floor(Number(t) / 5);
    grouped[i] = grouped[i]! + 1;
  }
  const bars = grouped.map((n) => `<li><b>${n || ""}</b><i style="height:${n * 5}%"></i></li>`).join("");
  const description = `Trucks in successive five-minute intervals, starting at 08:00. ${grouped.join(", ")}.`;
  return `<div class="truck-bins" role="img" aria-label="${description}">
<ol aria-hidden="true">${bars}</ol><div aria-hidden="true"><span>08:00</span><span>08:30</span><span>09:00</span></div></div>`;
}

export function transferView(s: Station, width: number, run: { input: TransferInput; answer: TransferAnswer }) {
  check(JSON.stringify(transferInput(s, width)) === JSON.stringify(run.input));
  const env = run.answer;
  const r = env.result;
  check(env.verb === "sim.transfer" && env.world === "sim" && env.receipts.length === 0
    && Object.keys(env.no_claim).length === 8 && Object.values(env.no_claim).every((v) => v === false));
  if (!env.ok) {
    check(s.intake < 10 && r === null && env.exit === 7 && env.refusals.length === 1
      && env.refusals[0]?.code === "FWASTE-REF-845" && env.next_actions[0]?.kind === "human");
    return {
      headline: "This truck would exceed the station’s limit.",
      body: `<p class="trip-block">Only ${s.intake} short tons remain for a 10-ton load. Hold it or use an allowed destination. FWASTE-REF-845</p>`,
      chart: "",
    };
  }
  if (!r || r.kind !== "report" || !r.synthetic || r.scenario.kind !== "replay") throw Error("Missing replay.");
  const { day } = r.scenario;
  const w = day.waits;
  check(s.intake >= 10 && env.exit === 0 && !env.refusals.length && r.action === null && r.cash_saving_usd === null
    && day.recorded && w.bays === s.bays && amount(w.arrivals) === 20 && amount(w.minutes) === 60 && amount(w.service_min) === 1.5);
  const label = width === 60 ? "Hourly count" : "5-minute counts";
  const counted = row(label, s, day.fluid, w.fluid);
  const timed = row("Truck times", s, day.events, w.events);
  check((counted.lower !== timed.lower) === day.ranking_changes);
  const headline = day.ranking_changes ? "The two ways of counting disagree." :
    counted.lower === "Tie" ? "Both comparisons tie." : `${counted.lower} costs less in both comparisons.`;
  const tail = amount(w.events.drain_min) > 0 ? `The last truck finishes ${show(w.events.drain_min)} minutes after 09:00.` :
    "All 20 trucks finish by 09:00.";
  const body = `<p class="trip-direct">Direct haul <b>$${show(day.events.comparison.direct_usd)}/st</b></p>
<ul class="trip-options">${counted.detail}${timed.detail}</ul>
<p class="trip-tail">Longest wait from truck times <b>${show(w.events.maximum_min)} min</b>. ${tail}</p>`;
  return { headline, body, chart: arrivals(run.input) };
}
