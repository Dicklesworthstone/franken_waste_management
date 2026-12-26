/** Fetches FrankenWaste's Rust once per page and shares it between the figures. */
import { Engine } from "../engine";

let engine: Promise<Engine> | undefined;
export function load(): Promise<Engine> {
  engine ??= start().catch((error) => {
    // A dropped connection shouldn't stop the next figure from trying again.
    engine = undefined;
    throw error;
  });
  return engine;
}
async function start() {
  const url = document.querySelector<HTMLMetaElement>('meta[name="fwaste-engine"]')!.content;
  // The worker that makes the first call starts while the engine downloads, so that it is ready when the engine is.
  const warm = warmer();
  try {
    const response = await fetch(url);
    if (!response.ok) throw Error(`The engine did not load: ${response.status}`);
    const module = await WebAssembly.compile(await response.arrayBuffer());
    if (warm) await firstCall(warm, module);
    return new Engine(module);
  } finally {
    warm?.worker.terminate();
  }
}
/**
 * A worker to make the engine's first call (warm.ts): the functions it calls are compiled on its thread, not the page's.
 * Where a browser cannot start it, the page compiles them as it calls, as it always did. `over` is settled once the
 * worker has made its call or failed to: it listens from the start, as a worker that cannot load says so at once, often
 * before the engine is in.
 */
function warmer() {
  const at = document.querySelector<HTMLMetaElement>('meta[name="fwaste-warm"]')?.content;
  if (!at) return;
  try {
    const worker = new Worker(at, { type: "module" });
    const over = new Promise<void>((done) => (worker.onmessage = worker.onerror = worker.onmessageerror = () => done()));
    return { worker, over };
  } catch {
    return undefined;
  }
}
/** Hands the worker the module and waits until it has made its call, or failed to, or a second and a half has gone. */
async function firstCall({ worker, over }: { worker: Worker; over: Promise<void> }, module: WebAssembly.Module) {
  try {
    worker.postMessage(module);
  } catch {
    return;
  }
  let late: ReturnType<typeof setTimeout> | undefined;
  await Promise.race([over, new Promise<void>((done) => (late = setTimeout(done, 1500)))]);
  clearTimeout(late);
}
