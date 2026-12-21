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
  const response = await fetch(url);
  if (!response.ok) throw Error(`The engine did not load: ${response.status}`);
  return new Engine(await WebAssembly.compile(await response.arrayBuffer()));
}
