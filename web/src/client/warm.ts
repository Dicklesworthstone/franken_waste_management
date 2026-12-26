/**
 * Makes the engine's first call away from the page. V8 compiles a WebAssembly module's functions as they are first
 * called, on the thread that calls them, and the code it makes belongs to the module, which every thread it is sent to
 * shares. The page's first call into FrankenWaste's Rust, the atlas's, held a phone's page for a fifth of a second while
 * it was compiled; made here first, it holds this worker instead, and the page's calls find the code made.
 */
import { Engine } from "../engine";

const here = self as unknown as { onmessage: (e: MessageEvent<WebAssembly.Module>) => void; postMessage(v: unknown): void };
here.onmessage = ({ data }) => {
  try {
    // The atlas's question about two landfills: it is the first the home page asks, and it goes the way in and out
    // that every twin goes.
    new Engine(data).twin("fleet", { growth: 0, to: 2100, sites: [[2020, 1e6, 5e5, 2e4], [2010, 3e6, 2.9e6, 0]] });
  } catch {
    // Whatever was not compiled here, the page compiles as it calls, as it would have without this worker.
  }
  here.postMessage(true);
};
