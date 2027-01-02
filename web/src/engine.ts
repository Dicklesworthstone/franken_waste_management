/** FrankenWaste's Rust, called from the build, the tests and the page. See crates/fwaste-verify/examples/site_engine.rs. */
import type { Comparison, Day } from "./paid-stop";
import type { Annual } from "./timing";
import type { TransferAnswer, TransferInput } from "./transfer";
import { run, type Files } from "./wasi";

export interface Next {
  kind: "cmd" | "human";
  argv: string[];
  why: string;
}
export interface Refusal {
  code: string;
  exit: number;
  cause: string;
  evidence: string[];
  next: Next;
}
/** FMT-ENV-1, the one shape every answer has. */
export interface Envelope<R = any> {
  ok: boolean;
  exit: number;
  verb: string;
  as_of: string;
  result: R | null;
  refusals: Refusal[];
  next_actions: Next[];
  no_claim: Record<string, boolean>;
}
export interface Span {
  lo: string;
  hi: string;
}
/** The answer to `fwaste quote special`. Money is an outward interval to the cent. */
export interface Card {
  verdict: "robust_accept" | "robust_reject" | "indeterminate";
  airspace_cy: Span;
  offer_pv: Span;
  displaced_value: Span;
  net_pv: { worst: Span; best: Span };
  flips: { t_star_years: string | null; inside_life_set: boolean; auf_st_per_cy: string }[];
  robust_accept_price_per_st: string;
  /** The first cent that earns a strict gain even at the worst corner. */
  first_profitable_price_per_st: string;
  /** No positive price on the cent grid guarantees a loss when this is null. */
  never_accept_at_or_below_per_st: string | null;
}
export interface Profile {
  format: "fwaste.special_waste_profile.v1";
  id: string;
  determination?: string;
  tons_per_year: string;
  years: string;
  price_per_st: string;
  variable_cost_per_st: string;
  auf_st_per_cy: Span;
  displaced_contribution_per_cy: string;
  displaced_basis: "contribution";
  rate: string;
  life_years: Span;
}
export interface Finding {
  [key: string]: any;
}

/** The annual reader pins the bytes of my-offer.json, including its final newline. */
export const fileJSON = (data: unknown) => `${JSON.stringify(data, null, 2)}\n`;

export class Engine {
  constructor(private readonly module: WebAssembly.Module) {}
  private json<T>(args: string[], stdin?: string, files?: Files, asOf?: Date): T {
    const r = run(this.module, args, stdin, files, asOf);
    if (!r.out) throw Error(r.err || `the engine printed nothing (exit ${r.code})`);
    const value = JSON.parse(r.out);
    if (["verify", "quote", "units", "tickets", "paid-stop", "transfer"].includes(args[0]!) && (value?.exit !== r.code || value?.ok !== (r.code === 0)))
      throw Error("The engine's exit status disagrees with its response.");
    return value;
  }
  quote = (p: Profile, asOf?: Date) => this.json<Envelope<Card>>(["quote"], JSON.stringify(p), undefined, asOf);
  annual = (p: Profile, cy: string, asOf: Date) => {
    if (cy.includes("\0")) throw Error("Invalid volume argument.");
    return this.json<Envelope<Annual>>(["quote", "--annual-cy", cy], fileJSON(p), undefined, asOf);
  };
  quotes = (ps: Profile[]) => this.json<Envelope<Card>[]>(["quotes"], JSON.stringify(ps));
  units = (from: string, to: string) => this.json<Envelope>(["units", from, to]);
  month = () => this.json<Record<string, any>[]>(["month"]);
  tickets = (input: string, cut: string) => this.json<Envelope>(["tickets", cut], input);
  paidStop = (day: Day) => this.json<Envelope<Comparison>>(["paid-stop", "--require-lift"], JSON.stringify(day));
  transfer = (input: TransferInput) => {
    const request = fileJSON(input);
    const answer = this.json<TransferAnswer>(["transfer"], request, undefined, new Date("2026-12-01T08:00:00Z"));
    return { input: JSON.parse(request) as TransferInput, answer };
  };
  /** Runs one of the digital twins: see crates/fwaste-verify/examples/site_engine/twin.rs. */
  twin = <T = any>(name: string, request: unknown): T => {
    const answer = this.json<T & { error?: unknown }>(["twin", name], JSON.stringify(request));
    // A refusal says why. The storm twin's own "error" is a number: the water its books leave unexplained.
    if (typeof answer.error === "string") throw Error(`twin ${name}: ${answer.error}`);
    return answer;
  };
  verify = (files: Files) => this.json<Envelope>(["verify", "bundle", "/data", "--as-of", "2027-04-02T00:00:00Z"], "", files);
}
