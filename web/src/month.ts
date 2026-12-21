/**
 * KA-WST-91's synthetic month as a dated scale export, and what the engine finds in it at a cut. The 200 rows come from
 * the project's own fixture; this adds the two columns a replay needs, and the April 2 correction to ticket 0140.
 */
import type { Engine } from "./engine";

export const APRIL_1 = "2027-04-01T00:00:00Z";
export const APRIL_2 = "2027-04-02T00:00:00Z";
export type Cut = typeof APRIL_1 | typeof APRIL_2;
const FIXED = "T-202703-0140";
const COLUMNS = [
  "ticket_id",
  "date",
  "timestamp_minute",
  "lane_id",
  "scale_class",
  "tare_source",
  "vehicle_id",
  "account_token",
  "source_class",
  "commercial_treatment",
  "profile_id",
  "gross_lb",
  "tare_lb",
  "net_lb",
  "placed_lb",
  "billed_usd",
  "price_line_count",
  "placement_role",
] as const;

export interface Load {
  id: string;
  day: number;
  vehicle: string;
  net: number;
  placed: number;
}
export function month(engine: Engine) {
  const rows = engine.month();
  const cell = (row: Record<string, any>, k: string) => (k === "scale_class" ? row[k].kind : (row[k] ?? ""));
  const line = (row: Record<string, any>, known: string, was: string) =>
    [...COLUMNS.map((k) => cell(row, k)), "sim-91", known, was].join(",");
  const csv = [[...COLUMNS, "site_id", "known_at", "corrects_known_at"].join(",")];
  for (const row of rows) csv.push(line(row, APRIL_1, ""));
  const typo = rows.find((r) => r.ticket_id === FIXED)!;
  csv.push(line({ ...typo, placed_lb: typo.net_lb }, APRIL_2, APRIL_1));
  const input = JSON.stringify({
    scope: {
      site_id: "sim-91",
      month: "2027-03",
      source: { class: "synthetic", world: "ka-wst-91" },
      auf_lo_st_per_cy: "0.50",
      auf_hi_st_per_cy: "0.90",
    },
    csv: `${csv.join("\n")}\n`,
  });
  const loads: Load[] = rows.map((r) => ({
    id: r.ticket_id,
    day: Number(r.date.slice(8)),
    vehicle: r.vehicle_id,
    net: Number(r.net_lb),
    placed: Number(r.placed_lb),
  }));
  return { input, loads };
}

const UG_PER_ST = 907_184_740_000n;
/** Micrograms, which the engine counts exactly, as short tons to two places. */
export const tons = (ug: string) => Number((BigInt(ug) * 100n) / UG_PER_ST) / 100;

export interface Flag {
  id: string;
  day: number;
  kind: string;
}
export interface Balance {
  received: number;
  placed: number;
  gap: number;
  space: [string, string];
  days: { day: number; loads: number; gap: number }[];
  flags: Flag[];
  corrections: number;
}
export function balance(engine: Engine, input: string, cut: Cut): Balance {
  const e = engine.tickets(input, cut);
  if (!e.ok) throw Error(e.refusals[0]?.cause ?? e.next_actions[0]?.why ?? "The month was refused.");
  const { report: r, corrections_applied } = e.result.preflight;
  return {
    received: tons(r.total_scaled_in_ug),
    placed: tons(r.total_placed_out_ug),
    gap: tons(r.total_signed_residual_ug),
    space: [r.airspace_burn_cy_lo, r.airspace_burn_cy_hi],
    days: r.daily_balances.map((d: any) => ({ day: Number(d.date.slice(8)), loads: d.input_rows, gap: tons(d.signed_residual_ug) })),
    flags: r.leakages.map((l: any) => ({ id: l.ticket_id, day: Number(l.date.slice(8)), kind: l.kind })),
    corrections: corrections_applied,
  };
}

/** What each flag means at the scale house. */
export const FLAGS: Record<string, { name: string; text: string }> = {
  duplicate_ticket_billing: {
    name: "Entered twice",
    text: "The same ticket number, truck and weight appear two times. The balance counts the load once. Check that the customer was billed once too.",
  },
  unbilled_commercial_drop: {
    name: "Never billed",
    text: "A commercial load of 19,000 pounds went into the cell with no price line. Either it was meant to be free or someone owes you for 9.5 tons.",
  },
  tare_drift_underweight: {
    name: "Stale empty weight",
    text: "The stored empty weight is 2,500 pounds above what this truck usually weighs, so the load was probably billed 1.25 tons light.",
  },
};
