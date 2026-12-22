import type { Painted } from "./foliage";
import type { Species } from "./species";

/** Where leaves and bark get painted. A page sets this to hand the work to its workers; without it, `trees.ts` paints for itself. */
export const painters: { paint?: (species: Species, fine: boolean) => Promise<Painted> } = {};
