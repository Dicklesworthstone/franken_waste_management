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
/** Resolves once the page has been still for a moment, or after two seconds of scrolling without one. */
export function calm(): Promise<void> {
  const until = performance.now() + 2000;
  return new Promise((go) => {
    const look = () => (performance.now() - scrolled > 180 || performance.now() > until ? go() : setTimeout(look, 60));
    look();
  });
}

/** Runs one a few milliseconds at a time, so the page never catches on it, and none while the page is scrolling. */
export async function slowly<T>(job: Generator<void, T>): Promise<T> {
  await calm();
  for (;;) {
    const from = performance.now();
    let pause = 0;
    while (performance.now() - from < 9) {
      const r = job.next();
      if (r.done) return r.value;
      if (resting) {
        resting = false;
        pause = 16;
        break;
      }
    }
    await new Promise((go) => setTimeout(go, pause));
    await calm();
  }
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
 * Waits, a frame at a time, until the shaders `renderer.compile` started for `materials` are ready, so that drawing
 * with them doesn't stop the page. Asking the graphics process anything makes the page wait until it has done all it
 * was asked before, so it is first given time to catch up: a fence, whose state changes between tasks and reading
 * which never waits. Run to its end at once, it doesn't wait at all.
 */
export function* shadersReady(renderer: THREE.WebGLRenderer, materials: Iterable<THREE.Material>): Generator<void, void> {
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
  for (const m of materials) {
    const { currentProgram: program } = renderer.properties.get(m) as { currentProgram?: { isReady(): boolean } };
    while (program && !gl.isContextLost() && !program.isReady()) {
      rest();
      yield;
    }
  }
}
