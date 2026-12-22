/** Paints one species' leaves and bark at a time, away from the page. */
import { painting } from "../models/foliage";
import { atOnce } from "../models/slowly";
import type { Species } from "../models/species";

const here = self as unknown as { onmessage: (e: MessageEvent<{ species: Species; fine: boolean }>) => void; postMessage(v: unknown, give: Transferable[]): void };
here.onmessage = ({ data: { species, fine } }) => {
  const made = atOnce(painting(species, fine));
  const pictures = [made.bark.colour, made.bark.normal, ...made.clump.map((m) => m.data), ...(made.spray ?? []).map((m) => m.data)];
  here.postMessage(made, pictures.map((d) => d.buffer as ArrayBuffer));
};
