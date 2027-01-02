/** The synthetic two-account day (§57.65). Mass is in 0.001 short tons,
 * body volume in 0.001 yd³ and times in minutes after midnight. */
import type { Envelope } from "./engine";
import { escape } from "./html";

export const morning = {
  mandatory: 8850, lift: 150, legal: 9000, body_milli_cy: 32000, detour: 0,
  gate_opens: 480, gate_closes: 580, crew_back: 600,
  fee_usd: 38, crew_usd_hour: 110, disposal_usd_st: 60, transfer_usd_st: 0,
};
export type Day = typeof morning;

type Stop = "mandatory" | "lift" | "gate-1" | "yard";
interface Leg {
  stop: Stop;
  arrival: number;
  wait: number;
  service: number;
  drive: number;
  finish: number;
  ticket?: { net_ug: number; debit_cy: string };
}
interface Route {
  order: Stop[];
  legs: Leg[];
  code?: number;
  why?: string;
  failed_leg?: number;
  minutes?: number;
  crew_usd?: string;
  disposal_usd?: string;
  lift_fee_usd?: number;
}
export interface Comparison {
  synthetic: true;
  day: Day;
  binding: "legal" | "body" | "both";
  payload_counts: string | number;
  routes: Route[];
  selected?: number;
  best_insertion?: number;
  decision: "accept" | "decline" | "reschedule mandatory";
  delta_minutes?: number;
  delta_usd?: string;
  display_usd?: string;
}

export const clock = (v: number) => [Math.floor(v / 60), v % 60].map((n) => String(n).padStart(2, "0")).join(":");
const tons = (v: number) => `${(v / 1000).toFixed(3)} st`;
const usd = (v: number) => `$${v.toFixed(2)}`;
export const knobs = [
  ["mandatory", "Original pickup", 8800, 8900, tons],
  ["fee_usd", "Extra lift fee", 0, 150, usd],
  ["gate_closes", "Unload by", 575, 595, clock],
  ["detour", "Extra driving", 0, 20, (v: number) => `${v} min`],
  ["gate_opens", "Gate opens", 480, 535, clock],
  ["crew_back", "Crew back by", 595, 620, clock],
  ["body_milli_cy", "Truck body", 29990, 32000, (v: number) => `${(v / 1000).toFixed(3)} yd³`],
] as const;

// Only for display. The engine chooses the route and the sign with exact fractions.
function amount(q: number | string) {
  if (!/^-?\d+(?:\/[1-9]\d*)?$/.test(String(q))) throw Error("Invalid paid-stop fraction");
  const [n, d = 1] = String(q).split("/").map(Number);
  if (!Number.isSafeInteger(n) || !Number.isSafeInteger(d) || d <= 0) throw Error("Invalid paid-stop quantity");
  return n! / d;
}

const labels = { mandatory: "Original", lift: "Extra lift", "gate-1": "Unload", yard: "Yard" };
const sequence = (r: Route) => r.legs.map(({ stop }, i) =>
  labels[stop] + (r.failed_leg === i + 1 ? " (blocked)" : "")).join(" → ");
function status(r: Route) {
  const t = clock(r.legs.at(-1)!.finish);
  if (r.code) return `${escape(r.why!)} at ${t}`;
  const waited = r.legs.reduce((sum, l) => sum + l.wait, 0);
  return `Back at ${t}` + (waited ? ` · ${waited} min waiting` : "");
}

function track(route: Route, title: string, end: number, closes: number) {
  const bar = (kind: string, minutes: number) =>
    minutes ? `<i class="stop-${kind}" style="width:${(100 * minutes) / (end - 480)}%"></i>` : "";
  const bars = route.legs.map((l) => bar("drive", l.drive) + bar("wait", l.wait) +
    bar(l.stop === "gate-1" ? "tip" : "service", l.service)).join("");
  return `<div class="stop-track"><p><b>${title}</b><span${route.code ? ' class="neg"' : ""}>${status(route)}</span></p>
<div class="stop-strip" aria-hidden="true">${bars}<em style="left:${(100 * (closes - 480)) / (end - 480)}%"></em></div>
<p class="stop-sequence">${sequence(route)}</p></div>`;
}

function trips(route: Route) {
  const tickets = route.legs.flatMap((leg) => leg.ticket ? [leg.ticket] : []);
  const yards = tickets.reduce((sum, t) => sum + amount(t.debit_cy), 0);
  return `${tickets.length} ${tickets.length === 1 ? "unload" : "unloads"} · ${yards.toFixed(3)} yd³ placed`;
}

/** Keep the verdict, timings and alternatives on the same set of inputs.
 * A refused lift can still have an on-time original route. */
export function stopView(day: Day, answer: Envelope<Comparison>) {
  const r = answer.result;
  if (r?.synthetic !== true || answer.verb !== "sim.paid-stop" || r.routes.length !== 5 ||
      answer.ok !== (answer.exit === 0) || answer.refusals.length !== (answer.ok ? 0 : 1) ||
      Object.values(answer.no_claim).some((flag) => flag !== false) ||
      Object.keys(morning).some((key) => r.day[key as keyof Day] !== day[key as keyof Day]))
    throw Error("The schedule does not match these inputs.");
  // The strip is drawn from individual legs. Never pair a truncated trip
  // or a different clock with the reported return time and pay.
  for (const route of r.routes) {
    let time = 480;
    for (const [i, leg] of route.legs.entries()) {
      if (leg.stop !== route.order[i] || !Object.hasOwn(labels, leg.stop) ||
          ![leg.drive, leg.wait, leg.service].every((v) => Number.isSafeInteger(v) && v >= 0) ||
          leg.arrival !== time + leg.drive || leg.finish !== leg.arrival + leg.wait + leg.service)
        throw Error("The trip clock is inconsistent.");
      time = leg.finish;
    }
    if (!route.legs.length || (route.code
        ? route.failed_leg !== route.legs.length || route.minutes !== undefined
        : route.failed_leg !== undefined || route.legs.length !== route.order.length ||
          route.legs.at(-1)?.stop !== "yard" || route.minutes !== time - 480))
      throw Error("Incomplete trip.");
  }
  const original = r.routes[0]!;
  const best = r.best_insertion === undefined ? undefined : r.routes[r.best_insertion];
  const failed = r.routes.slice(1).reduce((a, b) => b.legs.length > a.legs.length ? b : a);
  const after = best ?? failed;
  const all = r.routes.map((route, i) =>
    `<li><b>${sequence(route)}</b><span>${status(route)}${route.code ? "" : " · " + trips(route)}</span>${i === r.selected ? "<strong>Chosen</strong>" : ""}</li>`
  ).join("");
  const end = Math.max(day.crew_back, day.gate_closes, Math.ceil(after.legs.at(-1)!.finish / 15) * 15);
  const timeline = `<div class="stop-tracks">${track(original, "Current route", end, day.gate_closes)}
${track(after, best ? "With the lift" : "Blocked attempt", end, day.gate_closes)}
<div class="stop-axis"><span>08:00</span><span>Unload by ${clock(day.gate_closes)}</span><span>${clock(end)}</span></div></div>`;
  const capacity = r.binding === "body" ? "body volume" : r.binding === "both" ? "both limits" : "weight";
  const need = tons(day.mandatory + day.lift);
  const limit = (amount(r.payload_counts) / 1000).toFixed(r.binding === "body" ? 4 : 3);
  const excess = (day.mandatory + day.lift - day.legal) * 2;
  const weight = excess > 0 ? ` That's ${excess} lb over the weight limit.` : "";
  const load = `Both stops total <b>${need}</b>.${weight} The truck can carry <b>${limit} st</b> per trip (${capacity}).`;
  if (!answer.ok) {
    const refused = answer.refusals[0];
    const blocked = original.code ? original : failed;
    if (!refused || r.best_insertion !== undefined || r.delta_usd !== undefined || r.delta_minutes !== undefined ||
        r.selected !== (original.code ? undefined : 0) || r.decision !== (original.code ? "reschedule mandatory" : "decline") ||
        (!original.code && r.routes.slice(1).some((route) => !route.code)) ||
        refused.code !== `FWASTE-REF-${blocked.code}` || refused.exit !== answer.exit || refused.cause !== blocked.why)
      throw Error("Missing reason for an infeasible day.");
    const headline = original.code ? "Reschedule the original stop." : "Keep the route. No order fits.";
    return { headline, timeline, all, detail: `<p><b class="neg">${escape(refused.code)}</b> · ${escape(refused.next.why)}</p><p>${load}</p>` };
  }
  if (!best || best === original || best.code || original.code || r.delta_usd === undefined ||
      r.delta_minutes !== best.minutes! - original.minutes! ||
      r.decision !== (r.selected === 0 ? "decline" : "accept") ||
      (r.selected !== 0 && r.selected !== r.best_insertion))
    throw Error("The schedule is incomplete.");
  const gain = amount(r.delta_usd);
  const pay = amount(best.crew_usd!) - amount(original.crew_usd!);
  const disposal = amount(best.disposal_usd!) - amount(original.disposal_usd!);
  if ((gain > 0) !== (r.decision === "accept") || best.lift_fee_usd !== day.fee_usd ||
      Math.abs(gain - (day.fee_usd - pay - disposal)) > 1e-8)
    throw Error("The lift fee and costs disagree with the decision.");
  const headline = gain === 0 ? "Break-even. Keep the route." :
    gain > 0 ? `Take the lift. <b class="pos">Gain ${usd(gain)}</b>` :
    `Keep the route. <b class="neg">The lift loses ${usd(-gain)}</b>`;
  const detail = `<p><b>${usd(day.fee_usd)}</b> fee − <b>${usd(disposal)}</b> disposal − <b>${usd(pay)}</b> for ${r.delta_minutes} extra paid minutes.</p>
<p>${load} With the lift, ${trips(best)}.</p>`;
  return { headline, timeline, detail, all };
}
