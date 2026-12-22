/**
 * How the gulls fly. FrankenSim's flapping wing (`fs-wing`) finds the beat that holds a bird's speed and climb for the
 * least power, and the glide between beats: stroke angle, twist, the body's bob and the sink all come from there.
 * `bun run physics` works out a handful of flights and keeps them in gull-flight.json, since a page has no time to.
 */
import * as THREE from "three";
import type { Flight } from "../client/physics";
import { clamp01, smoothstep } from "./kit";
import { folded, GLIDE, makeGull, type GullPose } from "./gulls";
import baked from "./gull-flight.json";

/** Speeds through the air, and the weights the wings carry in a turn: a wide one and a tight one. */
export const SPEEDS = [11, 12, 13];
export const LOADS = [1.1, 1.28];
/** A ring-billed gull's weight. Blake's field counts (Condor 50, 1948) put a gull of its size near 2.8 beats a second. */
export const BIRD = { mass: 0.5, beats: 2.8, climb: 0.6 };
/** Share of its span the wing keeps in the middle of the upstroke: assumed. */
export const KEPT = 0.75;
/** How far the wing folds to keep that much, for `folded`. The model's own span says so. */
export const FOLD = 0.426;

export interface Style extends Flight {
  airspeed: number;
  load: number;
}
/** What the birds are: span and wing area, measured off the model, and one flight for each speed and load. */
export const FLIGHTS = baked as { span: number; area: number; outline: number[]; styles: Style[] };

const TAU = 2 * Math.PI;
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
const G = 9.80665;
/** The radius of a level turn at this speed and load. */
export const radius = (s: Style) => s.airspeed ** 2 / (G * Math.sqrt(s.load ** 2 - 1));

/** The wings and the body's height `beats` into a burst. `work` is 0 in a glide and 1 in a full beat. */
export function beating(s: Style, beats: number, work: number): { pose: Partial<GullPose>; bob: number } {
  const phase = beats * TAU;
  const [sin, cos] = [Math.sin(phase), Math.cos(phase)];
  // The tip's own speed turns the wind it meets, and the wing gives way to a share of that.
  const tip = (FLIGHTS.span / 2) * s.stroke * work * TAU * BIRD.beats * cos;
  const fold = folded(FOLD * work * 0.5 * (1 + cos));
  const at = (((beats % 1) + 1) % 1) * s.bob.length;
  const i = Math.floor(at);
  return {
    pose: {
      elevation: lerp(GLIDE.elevation as number, s.stroke * sin, work),
      elbow: fold.elbow,
      wrist: fold.wrist,
      sweep: fold.sweep,
      twist: lerp(GLIDE.twist as number, -s.twist * Math.atan2(-tip, s.airspeed), work),
      pitch: s.incidence * work * 0.5,
    },
    bob: lerp(s.bob[i % s.bob.length]!, s.bob[(i + 1) % s.bob.length]!, at - i) * work,
  };
}

const STEPS = 96;
/** Bursts of beats with glides between, as long as the climb of the one needs to make up the sink of the other. */
export class Undulating {
  readonly seconds: number;
  private readonly burst: number;
  private readonly heights = new Float32Array(STEPS + 1);
  constructor(readonly style: Style, readonly beats: number) {
    this.burst = beats / BIRD.beats;
    // The beats at either end are half ones, so a burst climbs for one beat less than it lasts.
    const climbs = this.burst - 1 / BIRD.beats;
    this.seconds = climbs * (1 + BIRD.climb / style.sink);
    let y = 0;
    for (let i = 0; i < STEPS; i++) {
      this.heights[i] = y;
      y += (lerp(-style.sink, BIRD.climb, this.work(((i + 0.5) / STEPS) * this.seconds)) * this.seconds) / STEPS;
    }
    // What rounding leaves is spread over the whole.
    for (let i = 0; i <= STEPS; i++) this.heights[i] = (i === STEPS ? y : this.heights[i]!) - (y * i) / STEPS;
  }
  private work(t: number): number {
    const edge = 1 / BIRD.beats;
    return smoothstep(0, edge, t) * smoothstep(this.burst, this.burst - edge, t);
  }
  at(t: number): { pose: Partial<GullPose>; y: number } {
    const s = ((t % this.seconds) + this.seconds) % this.seconds;
    const { pose, bob } = beating(this.style, s * BIRD.beats, clamp01(this.work(s)));
    const k = (s / this.seconds) * STEPS;
    const i = Math.min(STEPS - 1, Math.floor(k));
    return { pose, y: lerp(this.heights[i]!, this.heights[i + 1]!, k - i) + bob };
  }
}

/* ---------- For src/studio.ts ---------- */

/** One beat as eight birds in a row, all flying the same way. `option` is the number of the flight. */
export function exhibit(option: string) {
  const s = FLIGHTS.styles[Number(option) || 0]!;
  const object = new THREE.Group();
  for (let i = 0; i < 8; i++) {
    const { pose, bob } = beating(s, i / 8, 1);
    const { group } = makeGull({ ...GLIDE, ...pose });
    group.position.set((3.5 - i) * 1.35, 1.6 + bob, 0);
    group.rotation.x = -(pose.pitch ?? 0);
    object.add(group);
  }
  return { object, reach: 6 };
}
