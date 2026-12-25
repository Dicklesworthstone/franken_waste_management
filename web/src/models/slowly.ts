/** Long jobs, written as generators that yield between short steps. */
import type * as THREE from "three";

/** Set by a job that is waiting on something outside the page, not working: its slice ends, and it goes on a frame later. */
let resting = false;
/** How many jobs are being run to their end at once, where nothing can be waited for. */
let hurried = 0;

/**
 * When the page last scrolled. Work that can wait does while someone scrolls: a frame missed then is one they see, and
 * the still pictures stand in for the scenes meanwhile.
 */
let scrolled = -Infinity;
if (typeof addEventListener === "function") addEventListener("scroll", () => (scrolled = performance.now()), { capture: true, passive: true });
/** When a wheel last turned. The browser moves what is under the pointer as the wheel turns, before the scroll it starts is told. */
let wheeled = -Infinity;
if (typeof addEventListener === "function") addEventListener("wheel", () => (wheeled = performance.now()), { capture: true, passive: true });
/** Whether the page scrolled, or a wheel turned, a moment ago. What slides under a pointer that stays put then was not pointed at. */
export const scrolling = () => performance.now() - Math.max(scrolled, wheeled) < 180;
/** Resolves in a task after the next frame has been drawn, so that work before and after it don't make one long frame;
 * in a tab that isn't drawing, after a tenth of a second. */
export const afterFrame = () =>
  new Promise<void>((go) => {
    if (typeof requestAnimationFrame !== "function") return void setTimeout(go, 0);
    requestAnimationFrame(() => setTimeout(go, 0));
    setTimeout(go, 100);
  });
/** Resolves once the page has been still for a moment, or after two seconds of scrolling without one. */
export function calm(): Promise<void> {
  const until = performance.now() + 2000;
  return new Promise((go) => {
    const look = () => (performance.now() - scrolled > 180 || performance.now() > until ? go() : setTimeout(look, 60));
    look();
  });
}

interface Job {
  steps: Generator<void, unknown>;
  done(value: unknown): void;
  failed(error: unknown): void;
}
/** Every job under way, the next to go first. They share one allowance of time a frame between them. */
let jobs: Job[] = [];
let booked = false;
/** When a scroll began to hold the jobs back. */
let held = 0;

/**
 * Runs one a few milliseconds at a time, so the page never catches on it, and none while the page is scrolling. All
 * the jobs under way share the time the browser has spare between frames: each of them yielding to the page on its
 * own, several would run one after another before the next frame was drawn.
 */
export function slowly<T>(steps: Generator<void, T>): Promise<T> {
  return new Promise<T>((done, failed) => {
    jobs.push({ steps, done: done as (value: unknown) => void, failed });
    // One started while the page is still, before the jobs have had their share of this frame, goes straight after the
    // code that started it: a scene put together by many short jobs, one after another, doesn't wait a frame for each.
    if (!booked && performance.now() - scrolled > 180 && share() > 1) {
      booked = true;
      queueMicrotask(() => turn(performance.now() + share()));
    } else book();
  });
}
/** The jobs' time in the current stretch of a frame's length, and what is left of their share of it. */
let stretch = -Infinity;
let spent = 0;
function share() {
  const now = performance.now();
  if (now - stretch > 16) [stretch, spent] = [now, 0];
  return 6 - spent;
}
/** Asks for a turn, if none is asked for yet. */
function book(after = 0) {
  if (booked || !jobs.length) return;
  booked = true;
  setTimeout(when, after);
}
/** Gives the jobs their turn when the page has time for them. */
function when() {
  const now = performance.now();
  if (now - scrolled < 180) {
    held ||= now;
    // A long scroll still lets them creep on.
    if (now - held < 1000) return void setTimeout(when, 60);
    held = 0;
    return turn(now + 4);
  }
  held = 0;
  if (typeof requestIdleCallback === "function")
    requestIdleCallback(
      (idle) => {
        if (performance.now() - scrolled < 180) return void setTimeout(when, 60);
        // Between frames, what is left of this one. A longer spell means no frame is due: nothing on the page is
        // moving, and the jobs can have most of it.
        const left = idle.timeRemaining();
        turn(performance.now() + (idle.didTimeout ? 5 : Math.min(left, left > 17 ? 45 : 10)));
      },
      { timeout: 120 },
    );
  // Without idle callbacks, the turn comes just after a frame is drawn.
  else if (typeof requestAnimationFrame === "function") requestAnimationFrame(() => setTimeout(() => turn(performance.now() + 8), 0));
  else turn(now + 9);
}
/** Steps the jobs in order until `end`. Those that had a go wait behind those that didn't. */
/** Milliseconds into a turn after which a job that finishes has what waits on it go on after the next frame. */
const LATE = 8;
function turn(end: number) {
  booked = false;
  share();
  const start = performance.now();
  const round = jobs;
  jobs = [];
  const went: Job[] = [];
  let k = 0;
  let worked = false;
  for (; k < round.length && performance.now() < end; k++) {
    const job = round[k]!;
    try {
      let r = job.steps.next();
      while (!r.done && !resting && performance.now() < end) r = job.steps.next();
      if (r.done) {
        // What waits on it goes on at once, unless this turn has already taken a good part of a frame: then after the
        // next one is drawn. Going on in the same task, a scene's renderer and its first steps (40 to 60 ms on a phone)
        // came on top of a turn that had used its time, and made one long frame with it.
        const value = r.value;
        if (performance.now() - start > LATE) void afterFrame().then(() => job.done(value));
        else job.done(value);
        worked = true;
        continue;
      }
      // One that is waiting on the graphics process rests until the next turn.
      if (resting) resting = false;
      else worked = true;
      went.push(job);
    } catch (error) {
      resting = false;
      job.failed(error);
    }
  }
  spent += performance.now() - start;
  // Jobs started meanwhile come last.
  jobs = [...round.slice(k), ...went, ...jobs];
  // Only waiting: look again a frame later.
  book(worked ? 0 : 16);
}
/** Runs one to its end, for a caller that can't wait. */
export function atOnce<T>(job: Generator<void, T>): T {
  hurried++;
  try {
    for (;;) {
      const r = job.next();
      if (r.done) return r.value;
    }
  } finally {
    hurried--;
    resting = false;
  }
}
/** Ends the slice of the job running now: it is waiting on something outside the page, and the next step can be later. */
function rest() {
  resting = true;
}

/**
 * Waits, a frame at a time, until the shaders `renderer.compile` started for `materials`, and any other `programs`, are
 * ready, so that drawing with them doesn't stop the page. Asking the graphics process anything makes the page wait
 * until it has done all it was asked before, so it is first given time to catch up: a fence, whose state changes
 * between tasks and reading which never waits. Run to its end at once, it doesn't wait at all.
 */
export function* shadersReady(renderer: THREE.WebGLRenderer, materials: Iterable<THREE.Material>, programs: Iterable<{ isReady(): boolean }> = []): Generator<void, void> {
  if (hurried) return;
  const gl = renderer.getContext();
  if ("fenceSync" in gl) {
    const fence = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
    gl.flush();
    while (fence && !gl.isContextLost() && gl.getSyncParameter(fence, gl.SYNC_STATUS) !== gl.SIGNALED) {
      rest();
      yield;
    }
    if (fence) gl.deleteSync(fence);
  }
  const current = [...materials].map((m) => (renderer.properties.get(m) as { currentProgram?: { isReady(): boolean } }).currentProgram);
  for (const program of [...current, ...programs])
    while (program && !gl.isContextLost() && !program.isReady()) {
      rest();
      yield;
    }
}
