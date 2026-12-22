/** Long jobs, written as generators that yield between short steps. */

/** Runs one a few milliseconds at a time, so the page never catches on it. */
export async function slowly<T>(job: Generator<void, T>): Promise<T> {
  for (;;) {
    const from = performance.now();
    while (performance.now() - from < 9) {
      const r = job.next();
      if (r.done) return r.value;
    }
    await new Promise((go) => setTimeout(go, 0));
  }
}
/** Runs one to its end, for a caller that can't wait. */
export function atOnce<T>(job: Generator<void, T>): T {
  for (;;) {
    const r = job.next();
    if (r.done) return r.value;
  }
}
