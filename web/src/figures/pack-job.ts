/**
 * What the compaction twin works out: eight passes of a landfill compactor over one lane, run on FrankenSim as fast as
 * the visitor's machine allows, and what they mean for a day's waste. The build runs the same job for the page's
 * first answer.
 */
import type { Physics } from "../client/physics";
import { fmt } from "./lib";

export const MOST = 8;
/** One soft layer, as the engine lays it: metres deep, on a face rising by `grade`. */
export interface Lane {
  lift: number;
  grade: number;
}
export interface Plan extends Lane {
  passes: number;
  /** Short tons a day, and hours a day the machine can spend rolling it. */
  tons: number;
  hours: number;
}
export const OPENING: Plan = { lift: 0.6, grade: 0.1, passes: 4, tons: 3000, hours: 6 };
export const SEED = 7;

/** After each pass: how tight the lane is, kg/m³, and what the pass took. */
export interface Lap {
  density: number;
  seconds: number;
  /** Metres rolled, and litres of diesel. */
  metres: number;
  litres: number;
}
export interface Run extends Lane {
  loose: number;
  laps: Lap[];
}
const DIESEL = 0.832;
/** Width two drums on one axle roll, metres. Lanes set half a gap over fill what lies between them. */
const ROLLED = 2.8;

/**
 * Works a lane pass by pass. It hands over after each tenth of a second of the machine's time, so whoever runs it can
 * stop, and after each pass it hands over what it has so far.
 */
export function* work(physics: Physics, lane: Lane, cell = 0.1): Generator<Run | undefined, Run> {
  const m = physics.machine({ ...lane, passes: MOST, cell, seed: SEED });
  try {
    const loose = m.get("density0");
    const laps: Lap[] = [];
    let [seconds, x, fuel] = [0, m.get("x"), 0];
    while (laps.length < MOST) {
      m.step(0.1);
      seconds += 0.1;
      if (seconds > 90) throw Error(`the machine did not finish pass ${laps.length + 1}`);
      if (m.get("pass") <= laps.length) {
        yield undefined;
        continue;
      }
      const lap = { density: m.get("density0"), seconds, metres: Math.abs(m.get("x") - x), litres: (m.get("fuelBurned") - fuel) / DIESEL };
      [seconds, x, fuel] = [0, m.get("x"), m.get("fuelBurned")];
      laps.push(lap);
      yield { ...lane, loose, laps: [...laps] };
    }
    return { ...lane, loose, laps };
  } finally {
    m.free();
  }
}

/** Pounds a cubic yard, as American landfills say it. */
export const pounds = (kg: number) => `${fmt(Math.round((kg * 1.685555) / 10) * 10)} lb/yd³`;
export const feet = (m: number) => `${fmt(m / 0.3048, 1)} ft`;
export const rise = (grade: number) => (grade < 0.005 ? "Flat" : `${Math.round(grade * 100)}%`);
/** Cubic yards a short ton takes up. */
const yards = (kg: number) => 2000 / (kg * 1.685555);
const ORDINAL = ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth"];
const times = (n: number) => (n === 1 ? "One pass" : `${["", "", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight"][n]} passes`);

/** The day's hours on the rollers after each number of passes, and the diesel. */
export function day(run: Run, tons: number) {
  const lane = (run.loose * run.lift * ROLLED) / 907.185;
  let [hours, gallons] = [0, 0];
  return run.laps.map((lap) => {
    const lanes = tons / (lane * lap.metres);
    hours += (lanes * lap.seconds) / 3600;
    gallons += (lanes * lap.litres) / 3.78541;
    return { hours, gallons };
  });
}
/** Whether the passes worked so far settle the plan: the ones it asks for, and the first that the day has no time for. */
export const settled = (run: Run, plan: Plan) =>
  run.laps.length === MOST || (run.laps.length >= plan.passes && day(run, plan.tons).at(-1)!.hours > plan.hours);
/** How high a density's bar stands, percent. Every lane is drawn to one scale. */
export const high = (kg: number) => Math.min(100, 6 + (94 * (kg - 237)) / (700 - 237)).toFixed(1);
/** The answer to a plan, in the words beside it. */
/**
 * What the engine's timing says the machine has run, before the time it took (stages.ts builds the page with it): its
 * steps, 240 to a second of rolling.
 */
export const worked = (run: Run) => `${fmt(Math.round(run.laps.reduce((a, lap) => a + lap.seconds, 0) * 240))} steps`;
export function verdict(run: Run, plan: Plan) {
  const days = day(run, plan.tons);
  const n = plan.passes;
  const at = run.laps[n - 1]!;
  const { hours, gallons } = days[n - 1]!;
  const fits = days.filter((d) => d.hours <= plan.hours).length;
  const facts = { density: pounds(at.density), hours: `${fmt(hours, 1)} h`, diesel: `${fmt(gallons)} gal`, space: `${fmt(plan.tons * yards(at.density))} yd³` };
  const say = (tone: "yes" | "no" | "maybe", word: string, why: string) => ({ tone, word, why, ...facts });
  if (hours > plan.hours)
    return say("no", `${fmt(hours - plan.hours, 1)} hours over`, fits ? `${times(fits)} on ${fmt(plan.tons)} tons fit${fits === 1 ? "s" : ""} in the day.` : `Even one pass takes ${fmt(days[0]!.hours, 1)} hours. Lay it thicker, or roll for longer.`);
  if (fits > n) {
    const saved = plan.tons * (yards(at.density) - yards(run.laps[fits - 1]!.density));
    const more = fits - n;
    return say("maybe", `Room for ${more} more`, `Go to ${fits} passes and save ${fmt(saved)} yd³ of space a day.`);
  }
  const last = n > 1 ? plan.tons * (yards(run.laps[n - 2]!.density) - yards(at.density)) : 0;
  return say("yes", pounds(at.density), n > 1 ? `As many passes as the day holds. The ${ORDINAL[n - 1]} saves ${fmt(last)} yd³ of it.` : "As many passes as the day holds.");
}
