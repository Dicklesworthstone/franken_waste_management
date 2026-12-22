/**
 * What sets one kind of tree apart from another, as data: its size and crown, how its limbs leave the stem, its leaves or
 * needles and its bark, and the wood the wind engine bends. trees.ts grows and paints a tree from one of these entries.
 *
 * Size, habit, leaves and bark: Silvics of North America, USDA Agriculture Handbook 654, and the USDA Forest Service's
 * and state extension services' tree guides. Stiffness and specific gravity of green wood: Wood Handbook (FPL-GTR-190),
 * table 5-3a. Water in green wood: its table 4-1, sapwood and heartwood averaged; a species the table leaves out takes the
 * figure of the nearest relative in it, named beside the number. Dry mass: Jenkins and others (2003), table 4. Crown
 * outline, solidity and whip are set by eye from the species' habit.
 */
import { BARK, type Bark, type Rgb } from "./bark";
import { smoothstep } from "./maths";

const lerp = (a: number, b: number, t: number) => a + (b - a) * t;

export type Lod = "near" | "mid" | "far";

/* ---------- How it grows ---------- */

/** Limbs in whorls round a leading stem, their shoots carrying tufts of long needles. */
export interface Pine {
  kind: "pine";
  /** Metres of stem between whorls. */
  every: [least: number, most: number];
  /** Limbs in a whorl: the first number, and up to this many more. `lone` is the share of whorls with one limb only. */
  ring: [least: number, more: number];
  lone: number;
  /** Angle a limb leaves the stem at, radians above level, at the foot of the crown and at its top. */
  pitch: [foot: number, top: number];
  /** Radians it sags by in the middle, and turns up by at its end. */
  sag: number;
  lift: number;
  /** Limb length as a share of the outline's, from the shortest to the longest. */
  uneven: [least: number, most: number];
  /** Metres between tufts. */
  gap: number;
  /** Share of side shoots that bear a cone. */
  cones: number;
  /** Keeps its needles for years, so that its limbs are green nearly to the stem. */
  clothed?: boolean;
}
/** Limbs in tiers round a leading stem, each a flat or drooping fan of short-needled shoots: hemlock, spruce, fir. */
export interface Tier {
  kind: "tier";
  every: [least: number, most: number];
  ring: [least: number, more: number];
  pitch: [foot: number, top: number];
  sag: number;
  lift: number;
  uneven: [least: number, most: number];
  /** Side shoots: metres between them, the angle they leave at, how far they hang below level, radians, and their length as a share of the limb's. */
  side: { gap: number; fan: [least: number, most: number]; hang: number; long: number };
  /** Radians a shoot's flat side may be turned from level. */
  roll: number;
  /** Metres the leading shoot nods over by. */
  nod: number;
}
/** Crowded, climbing limbs clothed to the stem in cords of scale leaves: junipers. */
export interface Cord {
  kind: "cord";
  /** How steeply limbs climb, as rise over run, at the foot of the crown and at its top. */
  climb: [foot: number, top: number];
  /** How far bays and tongues break the outline. */
  rough: number;
}
/** Limbs that grow toward open space inside the crown's outline: broadleaves. */
export interface Broad {
  kind: "broad";
  /** Points of open space to grow toward: more of them, more and finer twigs. */
  marks: number;
  /** How steeply new wood climbs, as a share of its own length. */
  climb: number;
  /** Metres the bole wanders by. */
  sweep: number;
  /** Metres of growth in one step. */
  step: number;
  /** A live oak's great level limbs, leaving a short bole together. */
  great?: boolean;
  /** How far the leafy shoots hang: none if left out, one for a gum tree's. */
  droop?: number;
}

/* ---------- What its leaves are ---------- */

export type Outline = [x: number, y: number][];
/** Broad leaves on a twig. */
export interface Blade {
  kind: "blade";
  /** One leaf, stalk end at the origin, one unit long. */
  outline: Outline;
  /** Length of a leaf, stalk and all, as a share of the card, and how many a card carries. */
  long: number;
  count: number;
  /** Upper side, new growth and underside. */
  tone: [string, string, string];
  twig: string;
  /** Side shoots on the twig: three if left out. */
  shoots?: number;
  /** Leaves in pairs, as on maples and ashes; by turns if left out. */
  opposite?: boolean;
  /** Veins spread from one point, `from` along the leaf, at these angles either side of the midrib, radians. */
  palm?: { from: number; at: number[] };
  /** Or side veins along the midrib, so many to a leaf's length. */
  ribs?: number;
  /** How far the veins stand out in colour. */
  vein: number;
  /** Colour of the leaf's stalk, where it shows. */
  stalk?: string;
  /** A leaf made of leaflets. */
  compound?: Compound;
  /** Flowers at the ends of this share of the shoots. */
  bloom?: { tones: [string, string]; share: number };
  /** Sweetgum's spiny fruit. */
  gumballs?: boolean;
}
/** A compound leaf: its stalks and leaflets, in the leaf's own frame, one unit long, with angles from its axis. */
export interface Compound {
  stalks: [x0: number, y0: number, x1: number, y1: number][];
  leaflets: { x: number; y: number; a: number; s: number }[];
}
/** Long needles in bundles round a shoot. */
export interface Tuft {
  kind: "tuft";
  /** Needle length, metres; how many to a bundle; how wide each is drawn, in pixels. */
  long: [least: number, most: number];
  per: number;
  wide: number;
  tones: [string, string, string, string];
  old: string;
  twig: string;
  bud: string;
  /** Bundles on the shoot from the side, and looking down its tip. */
  count: [side: number, tip: number];
}
/** Short needles along flat, forking shoots. */
export interface Frond {
  kind: "frond";
  /** Needle length, metres. */
  long: [least: number, most: number];
  /** Angle needles stand at from the shoot, radians, and whether they lie in two flat ranks or stand all round it. */
  splay: [least: number, most: number];
  flat: boolean;
  /** Side twigs on the shoot, either side, how far out they reach as a share of the card, and how many each puts out in its turn. */
  twigs: number;
  reach: number;
  forks: number;
  tones: [string, string, string, string];
  /** New growth at the tips, and the underside, pale with bands of wax. */
  fresh: string;
  under: string;
  twig: string;
  /** Small cones hanging from the tips. */
  cone?: string;
}
/** Scale leaves pressed to forking cords, with berry-like cones on some. */
export interface Scales {
  kind: "cord";
  tones: [string, string, string, string];
  twig: string;
  berry?: [string, string];
}
export type Leaf = Blade | Tuft | Frond | Scales;

export interface Spec {
  name: string;
  /** Height and diameter at breast height of the tree the geometry is grown for, metres. */
  height: number;
  dbh: number;
  /** Greatest crown radius, metres, and the height the crown starts at as a share of the tree's. */
  crown: number;
  base: number;
  /** Crown radius as a share of the greatest, from the crown's base (0) to its top (1). */
  outline(u: number): number;
  /** How far up the leading stem persists, as a share of height. */
  leader: number;
  /** Stem diameter falls off as (1 − height share) to this power. */
  taper: number;
  conifer: boolean;
  habit: Pine | Tier | Cord | Broad;
  leaf: Leaf;
  bark: () => Bark;
  /** Bark colour on a twig, and high on the bole, as multiples of the bark's own. */
  shoot: Rgb;
  aloft?: Rgb;
  /** Sunlight that has come through a leaf. */
  through: string;
  /** Beards of Spanish moss hang from its limbs. */
  moss?: boolean;
  /** Young's modulus of green wood, Pa, and basic specific gravity (Wood Handbook, ch. 5, green values). */
  modulus: number;
  gravity: number;
  /** Water in green wood as a share of its dry mass (Wood Handbook, ch. 4, sapwood and heartwood averaged). */
  moisture: number;
  /** Total aboveground dry mass, kg, is exp(a + b ln dbh[cm]) (Jenkins and others 2003, table 4). */
  biomass: [a: number, b: number];
  /** Share of the crown's outline that is leaf or wood rather than sky. */
  solidity: number;
  /** How far a limb's end moves beyond the stem it grows from, as a share of the tip's own movement. */
  whip: number;
  /** Real size of the spray drawn on one leaf card, metres. */
  spray: number;
  sprays: Record<Lod, number>;
}

const oval = (peak: number, foot: number, head: number) => (u: number) =>
  u < peak ? lerp(foot, 1, Math.sin(((u / peak) * Math.PI) / 2)) : Math.max(0.04, Math.cos((((u - peak) / (1 - peak)) * Math.PI) / 2) ** head);
/** A crown widest near its foot that narrows to a point: `full` above one bulges, below one is hollow. */
const spire = (peak: number, foot: number, full: number) => (u: number) => (u < peak ? lerp(foot, 1, u / peak) : Math.max(0.03, (1 - (u - peak) / (1 - peak)) ** (1 / full)));

/** Jenkins and others' species groups. */
const MASS = {
  pine: [-2.5356, 2.4349],
  cedar: [-2.0336, 2.2592],
  hemlock: [-2.5384, 2.4814],
  hard: [-2.0127, 2.4342],
  soft: [-1.9123, 2.3651],
  mixed: [-2.48, 2.4835],
  spruce: [-2.0773, 2.3323],
  douglas: [-2.2304, 2.4435],
  aspen: [-2.2094, 2.3867],
} satisfies Record<string, [number, number]>;

/* ---------- Leaf outlines ---------- */

const mirrored = (half: Outline): Outline => [...half, ...[...half].reverse().map(([x, y]): [number, number] => [-x, y])];
/** Rounds a polygon's corners by cutting them, twice. */
const soften = (p: Outline, passes = 2): Outline => {
  let q = p;
  for (let n = 0; n < passes; n++)
    q = q.flatMap((a, i): Outline => {
      const b = q[(i + 1) % q.length]!;
      return [[a[0] * 0.78 + b[0] * 0.22, a[1] * 0.78 + b[1] * 0.22], [a[0] * 0.22 + b[0] * 0.78, a[1] * 0.22 + b[1] * 0.78]];
    });
  return q;
};
/** Half a hand-shaped leaf from its stalk's end, given as angles from the tip, degrees, and distances. */
const hand = (from: number, points: [degrees: number, out: number][]): Outline =>
  mirrored([[0.009, 0], [0.009, from], ...points.map(([d, r]): [number, number] => [Math.sin((d * Math.PI) / 180) * r, from + Math.cos((d * Math.PI) / 180) * r])]);
/** Saw teeth along an outline, all pointing toward the leaf's tip: each side is cut `n` times and drawn out by `deep`. */
const toothed = (p: Outline, step: number, deep: number): Outline =>
  p.flatMap((a, i): Outline => {
    const b = p[(i + 1) % p.length]!;
    const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    const l = Math.hypot(dx, dy);
    const n = Math.floor(l / step);
    if (n < 1 || Math.abs(a[0]) < 0.012) return [a];
    // Outward of a side is away from the midrib, which an outline drawn up one side and down the other has on its left.
    const [nx, ny] = [dy / l, -dx / l];
    const up = dy >= 0;
    return [a, ...Array.from({ length: n }, (_, k): [number, number] => {
      const t = (k + (up ? 0.8 : 0.2)) / n;
      return [a[0] + dx * t + nx * deep, a[1] + dy * t + ny * deep];
    }).flatMap((q, k): Outline => {
      const t = (k + (up ? 1 : 0)) / n;
      const low: [number, number] = [a[0] + dx * t, a[1] + dy * t];
      return up ? [q, low] : [low, q];
    })];
  });
/** Leaflets in pairs along a stalk, and one at its end if `end` gives it a length. The pairs' angles and lengths change from the first to the last. */
const pinnate = (pairs: number, o: { from: number; to: number; spread: [number, number]; size: [number, number]; end?: number }): Compound => {
  const leaflets: Compound["leaflets"] = [];
  for (let i = 0; i < pairs; i++) {
    const t = pairs === 1 ? 1 : i / (pairs - 1);
    for (const side of [-1, 1]) leaflets.push({ x: 0, y: lerp(o.from, o.to, t), a: side * lerp(o.spread[0], o.spread[1], t), s: lerp(o.size[0], o.size[1], t) });
  }
  if (o.end) leaflets.push({ x: 0, y: o.to, a: 0, s: o.end });
  return { stalks: [[0, 0, 0, o.to]], leaflets };
};
/** Leaflets on side stalks: so many pairs of those, each with so many pairs of leaflets of one length. One pair alone makes a fork, as on mesquite. */
const bipinnate = (sides: number, pairs: number, size: number): Compound => {
  const stalks: Compound["stalks"] = [[0, 0, 0, sides === 1 ? 0.3 : 0.76]];
  const leaflets: Compound["leaflets"] = [];
  for (let i = 0; i < sides; i++)
    for (const side of [-1, 1]) {
      const t = sides === 1 ? 0 : i / (sides - 1);
      const y = sides === 1 ? 0.3 : lerp(0.24, 0.74, t);
      const a = side * (sides === 1 ? 0.42 : lerp(1.1, 0.62, t));
      const long = sides === 1 ? 0.7 : lerp(0.3, 0.42, t);
      const [dx, dy] = [Math.sin(a), Math.cos(a)];
      stalks.push([0, y, dx * long, y + dy * long]);
      for (let k = 0; k < pairs; k++) {
        const q = (k + 1) / pairs;
        for (const other of [-1, 1]) leaflets.push({ x: dx * long * q, y: y + dy * long * q, a: a + other * lerp(1.35, 1, q), s: size });
      }
    }
  return { stalks, leaflets };
};

/** Leaf outlines, stalk end at the origin, one unit long. */
const LEAF = {
  // Quercus alba: seven to nine round-ended lobes with deep, narrow bays, widest past the middle.
  whiteoak: soften(
    mirrored([
      [0.012, 0], [0.03, 0.09], [0.1, 0.16], [0.17, 0.19], [0.185, 0.235], [0.12, 0.25], [0.055, 0.27], [0.06, 0.32], [0.17, 0.4], [0.275, 0.455], [0.3, 0.52], [0.22, 0.52],
      [0.08, 0.485], [0.075, 0.54], [0.18, 0.62], [0.3, 0.7], [0.315, 0.77], [0.235, 0.765], [0.09, 0.7], [0.085, 0.755], [0.14, 0.83], [0.2, 0.9], [0.185, 0.95], [0.12, 0.94], [0.075, 0.95], [0.04, 0.995],
    ]),
  ),
  // Quercus virginiana: small, leathery, unlobed, broadest past the middle.
  liveoak: soften(mirrored([[0.01, 0], [0.08, 0.1], [0.15, 0.28], [0.185, 0.5], [0.18, 0.7], [0.12, 0.88], [0.03, 0.995]]), 1),
  // Liquidambar styraciflua: a five-pointed star.
  sweetgum: (() => {
    const p: Outline = [];
    const lobes: [angle: number, long: number, wide: number][] = [[-118, 0.4, 0.09], [-56, 0.56, 0.115], [0, 0.66, 0.125], [56, 0.56, 0.115], [118, 0.4, 0.09]];
    const at = (deg: number, r: number, side: number): [number, number] => {
      const a = (deg * Math.PI) / 180;
      return [Math.sin(a) * r + Math.cos(a) * side, 0.34 + Math.cos(a) * r - Math.sin(a) * side];
    };
    p.push([-0.012, 0], [-0.012, 0.27]);
    lobes.forEach(([deg, r, w], i) => {
      p.push(at(deg, r * 0.36, -w * 1.02), at(deg, r * 0.56, -w), at(deg, r * 0.8, -w * 0.55), at(deg, r, 0), at(deg, r * 0.8, w * 0.55), at(deg, r * 0.56, w), at(deg, r * 0.36, w * 1.02));
      if (i < 4) p.push(at((deg + lobes[i + 1]![0]) / 2, 0.16, 0));
    });
    p.push([0.012, 0.27], [0.012, 0]);
    return p;
  })(),
  // Liriodendron tulipifera: four lobes and a tip that looks cut off, so the leaf reads as a tulip.
  poplar: mirrored([
    [0.012, 0], [0.012, 0.24], [0.2, 0.235], [0.36, 0.25], [0.475, 0.33], [0.5, 0.42], [0.41, 0.5], [0.32, 0.56], [0.3, 0.63], [0.33, 0.75], [0.4, 0.9], [0.385, 0.96], [0.27, 0.965], [0.14, 0.925], [0, 0.885],
  ]),
  // Acer saccharum: five lobes with a few blunt teeth, and rounded bays between them.
  sugarmaple: soften(
    hand(0.3, [
      [158, 0.1], [136, 0.24], [120, 0.35], [109, 0.43], [100, 0.35], [90, 0.27], [82, 0.35], [71, 0.45], [62, 0.49], [52, 0.64], [45, 0.5], [36, 0.5], [31, 0.37], [25, 0.26], [18, 0.38], [22, 0.52], [12, 0.52], [7, 0.61], [0, 0.7],
    ]),
    1,
  ),
  // Acer rubrum: three main lobes with sharp bays, toothed all round.
  redmaple: toothed(
    hand(0.32, [[150, 0.14], [122, 0.27], [103, 0.36], [84, 0.33], [66, 0.42], [48, 0.58], [36, 0.45], [27, 0.36], [17, 0.46], [8, 0.58], [0, 0.68]]),
    0.055,
    0.016,
  ),
  // Prunus serotina: narrow, drawn out to a point, with teeth too fine to see.
  blackcherry: soften(mirrored([[0.009, 0], [0.009, 0.12], [0.085, 0.2], [0.15, 0.34], [0.172, 0.5], [0.15, 0.68], [0.09, 0.84], [0.03, 0.95], [0.002, 1]]), 1),
  // One leaflet of Fraxinus americana.
  whiteash: soften(mirrored([[0.012, 0], [0.02, 0.05], [0.13, 0.15], [0.21, 0.33], [0.215, 0.5], [0.16, 0.7], [0.075, 0.88], [0.004, 1]]), 1),
  // Betula papyrifera: an egg drawn to a point, with coarse double teeth.
  paperbirch: toothed(mirrored([[0.009, 0], [0.009, 0.22], [0.16, 0.26], [0.27, 0.37], [0.27, 0.5], [0.2, 0.68], [0.1, 0.86], [0.002, 1]]), 0.06, 0.016),
  // Populus balsamifera: long and egg-shaped, with fine teeth.
  balsampoplar: soften(mirrored([[0.008, 0], [0.008, 0.26], [0.13, 0.29], [0.21, 0.42], [0.2, 0.58], [0.13, 0.77], [0.05, 0.93], [0.002, 1]]), 1),
  // Quercus rubra: seven to eleven lobes that end in bristles, cut about halfway to the midrib.
  redoak: mirrored([
    [0.01, 0], [0.012, 0.14], [0.06, 0.19], [0.17, 0.235], [0.105, 0.29], [0.095, 0.335], [0.2, 0.37], [0.3, 0.455], [0.235, 0.455], [0.17, 0.465], [0.115, 0.5], [0.12, 0.535], [0.22, 0.575], [0.31, 0.675], [0.24, 0.66], [0.165, 0.665], [0.105, 0.695],
    [0.115, 0.74], [0.17, 0.79], [0.205, 0.875], [0.14, 0.85], [0.09, 0.86], [0.055, 0.905], [0.002, 1],
  ]),
  // One of a shagbark hickory's five leaflets, broadest past the middle.
  shagbark: soften(mirrored([[0.01, 0], [0.07, 0.12], [0.16, 0.35], [0.21, 0.58], [0.17, 0.8], [0.07, 0.94], [0.002, 1]]), 1),
  // Quercus nigra: a wedge that widens to a blunt, faintly three-lobed end.
  wateroak: soften(mirrored([[0.01, 0], [0.025, 0.1], [0.055, 0.35], [0.1, 0.6], [0.165, 0.78], [0.18, 0.86], [0.11, 0.905], [0.065, 0.95], [0.002, 0.99]]), 1),
  laureloak: soften(mirrored([[0.01, 0], [0.06, 0.1], [0.125, 0.3], [0.14, 0.5], [0.11, 0.72], [0.05, 0.9], [0.002, 1]]), 1),
  // Populus deltoides: a triangle on a long flat stalk, with coarse, rounded teeth.
  cottonwood: toothed(mirrored([[0.008, 0], [0.008, 0.36], [0.18, 0.35], [0.33, 0.41], [0.33, 0.51], [0.23, 0.68], [0.11, 0.84], [0.03, 0.94], [0.002, 1]]), 0.06, 0.018),
  greenash: soften(mirrored([[0.012, 0], [0.08, 0.12], [0.145, 0.32], [0.145, 0.52], [0.1, 0.74], [0.04, 0.92], [0.002, 1]]), 1),
  // Quercus macrocarpa: deep bays at the waist, and a broad, wavy upper half.
  buroak: soften(
    mirrored([[0.01, 0], [0.012, 0.12], [0.07, 0.18], [0.14, 0.25], [0.075, 0.29], [0.065, 0.34], [0.17, 0.41], [0.155, 0.46], [0.055, 0.475], [0.07, 0.52], [0.24, 0.6], [0.32, 0.69], [0.27, 0.735], [0.3, 0.81], [0.21, 0.86], [0.2, 0.93], [0.08, 0.955], [0.03, 1]]),
    1,
  ),
  hackberry: toothed(mirrored([[0.009, 0], [0.009, 0.1], [0.12, 0.14], [0.21, 0.28], [0.2, 0.46], [0.13, 0.68], [0.05, 0.88], [0.002, 1]]), 0.055, 0.012),
  mesquite: mirrored([[0.02, 0], [0.055, 0.15], [0.062, 0.7], [0.03, 0.95], [0.002, 1]]),
  cedarelm: toothed(mirrored([[0.012, 0], [0.012, 0.06], [0.15, 0.13], [0.25, 0.35], [0.25, 0.58], [0.16, 0.84], [0.002, 1]]), 0.08, 0.018),
  // One of a pecan's many leaflets, curved like a sickle.
  pecan: soften([[0.01, 0], [0.09, 0.14], [0.155, 0.34], [0.175, 0.55], [0.165, 0.75], [0.14, 0.9], [0.11, 1], [0.065, 0.9], [0.005, 0.7], [-0.065, 0.45], [-0.075, 0.2], [-0.01, 0]], 1),
  // Populus tremuloides: nearly round, on a stalk as long as the blade.
  aspen: toothed(mirrored([[0.007, 0], [0.007, 0.42], [0.12, 0.42], [0.25, 0.5], [0.29, 0.64], [0.24, 0.8], [0.12, 0.93], [0.002, 1]]), 0.06, 0.009),
  // Quercus agrifolia: thick, cupped like a boat, with spines round its edge.
  coastoak: toothed(mirrored([[0.01, 0], [0.012, 0.07], [0.14, 0.13], [0.26, 0.32], [0.28, 0.52], [0.21, 0.76], [0.09, 0.93], [0.002, 1]]), 0.1, 0.024),
  // Quercus douglasii: small, blue-green, with shallow waves for lobes.
  blueoak: soften(mirrored([[0.01, 0], [0.02, 0.06], [0.12, 0.16], [0.1, 0.24], [0.21, 0.34], [0.165, 0.42], [0.25, 0.55], [0.195, 0.64], [0.22, 0.76], [0.14, 0.85], [0.1, 0.94], [0.002, 1]]), 1),
  // Eucalyptus globulus: a long sickle, the same on both faces.
  bluegum: soften([[0.008, 0], [0.012, 0.08], [0.06, 0.2], [0.095, 0.4], [0.075, 0.65], [0.02, 0.86], [-0.055, 1], [-0.045, 0.84], [-0.015, 0.62], [-0.005, 0.42], [-0.02, 0.22], [-0.01, 0.08], [-0.008, 0]], 1),
  bay: soften(mirrored([[0.01, 0], [0.012, 0.06], [0.09, 0.2], [0.125, 0.45], [0.1, 0.72], [0.04, 0.92], [0.002, 1]]), 1),
  // Acer macrophyllum: as much as 30 cm across, cut most of the way to its stalk.
  bigleafmaple: soften(
    hand(0.38, [[154, 0.1], [130, 0.24], [114, 0.36], [105, 0.45], [97, 0.35], [88, 0.25], [79, 0.32], [67, 0.43], [57, 0.58], [51, 0.46], [42, 0.48], [35, 0.33], [27, 0.18], [20, 0.3], [24, 0.45], [14, 0.43], [8, 0.52], [0, 0.61]]),
    1,
  ),
  redalder: toothed(mirrored([[0.009, 0], [0.009, 0.16], [0.14, 0.21], [0.25, 0.36], [0.26, 0.52], [0.18, 0.74], [0.07, 0.93], [0.002, 1]]), 0.07, 0.022),
  africantulip: soften(mirrored([[0.012, 0], [0.12, 0.13], [0.21, 0.38], [0.19, 0.64], [0.08, 0.9], [0.002, 1]]), 1),
  monkeypod: soften(mirrored([[0.03, 0], [0.2, 0.22], [0.24, 0.6], [0.13, 0.9], [0.002, 1]]), 1),
} satisfies Record<string, Outline>;

/* ---------- The species ---------- */

const TABLE = {
  loblolly: {
    name: "Loblolly pine", height: 23, dbh: 0.42, crown: 4.3, base: 0.46, outline: oval(0.36, 0.55, 0.72), leader: 1, taper: 0.72, conifer: true,
    habit: { kind: "pine", every: [0.26, 0.52], ring: [2, 2.6], lone: 0.16, pitch: [0.02, 0.95], sag: 0.34, lift: 0.75, uneven: [0.62, 1.16], gap: 0.3, cones: 0.055 },
    leaf: { kind: "tuft", long: [0.145, 0.2], per: 3, wide: 1.9, tones: ["#74843a", "#627332", "#879448", "#55662d"], old: "#8a7c3e", twig: "#8a6242", bud: "#a9824f", count: [62, 74] },
    bark: BARK.loblolly, shoot: [0.95, 0.78, 0.62], aloft: [1.22, 1.02, 0.86], through: "#a9b04a",
    modulus: 9.7e9, gravity: 0.47, moisture: 0.95, biomass: MASS.pine, solidity: 0.45, whip: 0.35, spray: 0.4, sprays: { near: 5200, mid: 1150, far: 260 },
  },
  redcedar: {
    name: "Eastern redcedar", height: 11, dbh: 0.32, crown: 2.0, base: 0.04, outline: (u) => (u < 0.18 ? lerp(0.72, 1, u / 0.18) : Math.max(0.03, (1 - (u - 0.18) / 0.82) ** 0.72)), leader: 1, taper: 0.85, conifer: true,
    habit: { kind: "cord", climb: [0.62, 1.5], rough: 0.3 },
    leaf: { kind: "cord", tones: ["#5f7a45", "#50693c", "#728c4e", "#869c5a"], twig: "#7a5236", berry: ["#6f82a0", "#3f5170"] },
    bark: BARK.redcedar, shoot: [0.95, 0.8, 0.7], through: "#8a9a48",
    modulus: 4.5e9, gravity: 0.44, moisture: 0.6, biomass: MASS.cedar, solidity: 0.85, whip: 0.2, spray: 0.33, sprays: { near: 21000, mid: 3400, far: 420 },
  },
  sweetgum: {
    name: "Sweetgum", height: 24, dbh: 0.5, crown: 5.4, base: 0.27, outline: oval(0.32, 0.2, 0.66), leader: 0.93, taper: 0.8, conifer: false,
    habit: { kind: "broad", marks: 1700, climb: 0.3, sweep: 0.14, step: 0.4 },
    leaf: { kind: "blade", outline: LEAF.sweetgum, long: 0.28, count: 19, tone: ["#4f7328", "#86a03c", "#7f985a"], twig: "#75664e", palm: { from: 0.33, at: [0.977, 2.06] }, vein: 0.32, gumballs: true },
    bark: BARK.sweetgum, shoot: [0.9, 0.84, 0.74], through: "#d6e86a",
    modulus: 8.3e9, gravity: 0.46, moisture: 1.08, biomass: MASS.mixed, solidity: 0.7, whip: 0.35, spray: 0.52, sprays: { near: 15000, mid: 2700, far: 380 },
  },
  poplar: {
    name: "Yellow-poplar", height: 31, dbh: 0.62, crown: 5.6, base: 0.42, outline: oval(0.46, 0.12, 0.52), leader: 0.96, taper: 0.7, conifer: false,
    habit: { kind: "broad", marks: 1700, climb: 0.42, sweep: 0.14, step: 0.4 },
    leaf: { kind: "blade", outline: LEAF.poplar, long: 0.28, count: 18, tone: ["#5f8030", "#96ae48", "#93a76c"], twig: "#75664e", palm: { from: 0.33, at: [0.9, 1.45] }, vein: 0.32 },
    bark: BARK.poplar, shoot: [0.9, 0.84, 0.74], through: "#d6e86a",
    modulus: 8.4e9, gravity: 0.4, moisture: 0.95, biomass: MASS.mixed, solidity: 0.62, whip: 0.35, spray: 0.55, sprays: { near: 13500, mid: 2600, far: 380 },
  },
  whiteoak: {
    name: "White oak", height: 24, dbh: 0.95, crown: 10.8, base: 0.17, outline: oval(0.42, 0.4, 0.5), leader: 0.52, taper: 0.9, conifer: false,
    habit: { kind: "broad", marks: 2300, climb: 0.12, sweep: 0.35, step: 0.4 },
    leaf: { kind: "blade", outline: LEAF.whiteoak, long: 0.31, count: 13, tone: ["#4c6f2c", "#7f9a48", "#8fa27c"], twig: "#7a7468", ribs: 7.2, vein: 0.32 },
    bark: BARK.whiteoak, shoot: [0.82, 0.8, 0.76], through: "#d6e86a",
    modulus: 8.6e9, gravity: 0.6, moisture: 0.71, biomass: MASS.hard, solidity: 0.75, whip: 0.5, spray: 0.64, sprays: { near: 15600, mid: 3200, far: 420 },
  },
  liveoak: {
    name: "Southern live oak", height: 14.5, dbh: 1.5, crown: 14, base: 0.24, outline: oval(0.24, 0.9, 0.46), leader: 0.19, taper: 0.95, conifer: false,
    habit: { kind: "broad", marks: 2700, climb: 0.05, sweep: 0.25, step: 0.42, great: true },
    leaf: { kind: "blade", outline: LEAF.liveoak, long: 0.17, count: 44, tone: ["#3a5426", "#748c40", "#8a9478"], twig: "#5e574c", shoots: 7, ribs: 9, vein: 0.14 },
    bark: BARK.liveoak, shoot: [1.05, 1.05, 1], through: "#a3b84a", moss: true,
    modulus: 10.9e9, gravity: 0.8, moisture: 0.5, biomass: MASS.hard, solidity: 0.85, whip: 0.7, spray: 0.73, sprays: { near: 13000, mid: 2900, far: 420 },
  },

  /* The woods of New York, Pennsylvania, southern New England and the Lake States. */
  sugarmaple: {
    name: "Sugar maple", height: 25, dbh: 0.52, crown: 6, base: 0.34, outline: oval(0.42, 0.3, 0.5), leader: 0.8, taper: 0.82, conifer: false,
    habit: { kind: "broad", marks: 2100, climb: 0.3, sweep: 0.11, step: 0.4 },
    // 16 cm with the stalk, on a card of 56 cm.
    leaf: { kind: "blade", outline: LEAF.sugarmaple, long: 0.29, count: 22, tone: ["#466b2a", "#7d9c40", "#8ba276"], twig: "#6e5b48", opposite: true, palm: { from: 0.3, at: [0.9, 1.9] }, vein: 0.3, stalk: "#8c9a52" },
    bark: BARK.sugarmaple, shoot: [0.86, 0.78, 0.7], through: "#cfe264",
    modulus: 10.7e9, gravity: 0.56, moisture: 0.685, biomass: MASS.hard, solidity: 0.8, whip: 0.38, spray: 0.56, sprays: { near: 15500, mid: 2900, far: 400 },
  },
  redmaple: {
    name: "Red maple", height: 22, dbh: 0.42, crown: 5.2, base: 0.36, outline: oval(0.45, 0.22, 0.54), leader: 0.8, taper: 0.8, conifer: false,
    habit: { kind: "broad", marks: 1800, climb: 0.36, sweep: 0.2, step: 0.38 },
    // 13 cm with its red stalk, on a card of 50 cm.
    leaf: { kind: "blade", outline: LEAF.redmaple, long: 0.26, count: 24, tone: ["#527735", "#8ea854", "#aab79f"], twig: "#7b4a3c", opposite: true, palm: { from: 0.32, at: [0.84, 1.8] }, vein: 0.26, stalk: "#a5483a" },
    // Water: silver maple's, the other soft maple.
    bark: BARK.redmaple, shoot: [1, 0.86, 0.8], through: "#cfe06c",
    modulus: 9.6e9, gravity: 0.49, moisture: 0.775, biomass: MASS.soft, solidity: 0.72, whip: 0.38, spray: 0.5, sprays: { near: 15500, mid: 2800, far: 390 },
  },
  blackcherry: {
    name: "Black cherry", height: 26, dbh: 0.48, crown: 4.7, base: 0.46, outline: oval(0.46, 0.2, 0.56), leader: 0.88, taper: 0.74, conifer: false,
    habit: { kind: "broad", marks: 1600, climb: 0.34, sweep: 0.3, step: 0.4 },
    leaf: { kind: "blade", outline: LEAF.blackcherry, long: 0.25, count: 30, tone: ["#3d6127", "#7a983c", "#7e945c"], twig: "#5b4034", ribs: 11, vein: 0.16 },
    // Water: the table gives heartwood only.
    bark: BARK.blackcherry, shoot: [1.5, 1.15, 0.98], through: "#bcd453",
    modulus: 9e9, gravity: 0.47, moisture: 0.58, biomass: MASS.mixed, solidity: 0.65, whip: 0.36, spray: 0.5, sprays: { near: 13500, mid: 2600, far: 370 },
  },
  whiteash: {
    name: "White ash", height: 26, dbh: 0.5, crown: 5.2, base: 0.42, outline: oval(0.52, 0.16, 0.6), leader: 0.86, taper: 0.76, conifer: false,
    habit: { kind: "broad", marks: 1500, climb: 0.44, sweep: 0.16, step: 0.42 },
    // A leaf of seven leaflets, 28 cm, on a card of 62 cm.
    leaf: {
      kind: "blade", outline: LEAF.whiteash, long: 0.45, count: 10, tone: ["#4a6e31", "#82a04c", "#9bab8a"], twig: "#7d7466", opposite: true, ribs: 8, vein: 0.24, stalk: "#8f9a5a",
      compound: pinnate(3, { from: 0.36, to: 0.68, spread: [1.02, 0.86], size: [0.33, 0.37], end: 0.36 }),
    },
    bark: BARK.whiteash, shoot: [0.94, 0.92, 0.86], through: "#cbe068",
    modulus: 9.9e9, gravity: 0.55, moisture: 0.45, biomass: MASS.mixed, solidity: 0.6, whip: 0.36, spray: 0.62, sprays: { near: 11500, mid: 2400, far: 370 },
  },
  hemlock: {
    name: "Eastern hemlock", height: 25, dbh: 0.55, crown: 4.3, base: 0.14, outline: spire(0.16, 0.8, 1.25), leader: 1, taper: 0.86, conifer: true,
    habit: { kind: "tier", every: [0.16, 0.34], ring: [2, 2.9], pitch: [0.02, 0.62], sag: 0.12, lift: -0.62, uneven: [0.6, 1.16], side: { gap: 0.34, fan: [0.7, 1.2], hang: 0.2, long: 0.44 }, roll: 0.8, nod: 0.75 },
    // Needles 8 to 15 mm, in two flat ranks.
    leaf: { kind: "frond", long: [0.009, 0.015], splay: [1, 1.45], flat: true, twigs: 8, reach: 0.5, forks: 4, tones: ["#4a6238", "#566f3f", "#3e5631", "#627a48"], fresh: "#8fa656", under: "#93a690", twig: "#6d5238", cone: "#8a6a45" },
    bark: BARK.hemlock, shoot: [0.95, 0.85, 0.76], through: "#7f983e",
    modulus: 7.4e9, gravity: 0.38, moisture: 1.08, biomass: MASS.hemlock, solidity: 0.82, whip: 0.3, spray: 0.46, sprays: { near: 13000, mid: 2400, far: 270 },
  },
  whitepine: {
    name: "Eastern white pine", height: 31, dbh: 0.68, crown: 5.2, base: 0.36, outline: oval(0.3, 0.62, 0.7), leader: 1, taper: 0.76, conifer: true,
    // A whorl a year, held out level, with their ends turned up like plumes.
    habit: { kind: "pine", every: [0.55, 0.95], ring: [4, 2.6], lone: 0.02, pitch: [0, 0.8], sag: 0.14, lift: 0.4, uneven: [0.55, 1.2], gap: 0.25, cones: 0.03 },
    // Needles in fives, soft, thin and blue-green, 7 to 12 cm.
    leaf: { kind: "tuft", long: [0.075, 0.115], per: 5, wide: 1.5, tones: ["#6d8a52", "#5a7747", "#7f9a62", "#4d6a3f"], old: "#8d8a4c", twig: "#7a6a50", bud: "#9a7a50", count: [96, 72] },
    // Water: western white pine's.
    bark: BARK.whitepine, shoot: [1.05, 1, 0.94], through: "#a3b75c",
    modulus: 6.8e9, gravity: 0.34, moisture: 1.05, biomass: MASS.pine, solidity: 0.55, whip: 0.32, spray: 0.36, sprays: { near: 6200, mid: 1450, far: 300 },
  },

  /* The north woods, from Maine to Minnesota, and Alaska's interior. */
  redspruce: {
    name: "Red spruce", height: 21, dbh: 0.4, crown: 3.1, base: 0.2, outline: spire(0.12, 0.84, 1.1), leader: 1, taper: 0.84, conifer: true,
    habit: { kind: "tier", every: [0.2, 0.38], ring: [3, 2.6], pitch: [-0.12, 0.72], sag: 0.14, lift: 0.5, uneven: [0.7, 1.12], side: { gap: 0.26, fan: [0.65, 1.05], hang: 0.02, long: 0.4 }, roll: 0.7, nod: 0 },
    leaf: { kind: "frond", long: [0.012, 0.016], splay: [0.45, 1.25], flat: false, twigs: 7, reach: 0.42, forks: 2, tones: ["#4f6138", "#5b7141", "#43552f", "#68794a"], fresh: "#8f9e54", under: "#5f7148", twig: "#6b4a30", cone: "#7d5637" },
    // Water: black spruce's.
    bark: BARK.redspruce, shoot: [0.92, 0.76, 0.64], through: "#8a9a48",
    modulus: 9.2e9, gravity: 0.37, moisture: 0.825, biomass: MASS.spruce, solidity: 0.85, whip: 0.24, spray: 0.36, sprays: { near: 13500, mid: 2450, far: 285 },
  },
  balsamfir: {
    name: "Balsam fir", height: 17, dbh: 0.28, crown: 2.6, base: 0.1, outline: spire(0.08, 0.9, 1), leader: 1, taper: 0.86, conifer: true,
    habit: { kind: "tier", every: [0.22, 0.36], ring: [4, 1.8], pitch: [0.02, 0.6], sag: 0.06, lift: 0.14, uneven: [0.84, 1.08], side: { gap: 0.24, fan: [0.75, 1.05], hang: 0.02, long: 0.42 }, roll: 0.5, nod: 0 },
    leaf: { kind: "frond", long: [0.016, 0.024], splay: [0.9, 1.35], flat: true, twigs: 7, reach: 0.44, forks: 1, tones: ["#3f5c39", "#4b6a42", "#355131", "#5b7851"], fresh: "#88a560", under: "#9fb2a6", twig: "#77705c" },
    bark: BARK.balsamfir, shoot: [0.96, 0.92, 0.82], through: "#86a04a",
    modulus: 8.6e9, gravity: 0.33, moisture: 1.305, biomass: MASS.hemlock, solidity: 0.88, whip: 0.22, spray: 0.36, sprays: { near: 12500, mid: 2400, far: 290 },
  },
  whitespruce: {
    name: "White spruce", height: 20, dbh: 0.32, crown: 2.5, base: 0.12, outline: spire(0.1, 0.85, 1.15), leader: 1, taper: 0.84, conifer: true,
    habit: { kind: "tier", every: [0.18, 0.34], ring: [3, 2.6], pitch: [-0.22, 0.62], sag: 0.12, lift: 0.52, uneven: [0.7, 1.12], side: { gap: 0.24, fan: [0.65, 1.05], hang: 0.06, long: 0.4 }, roll: 0.75, nod: 0 },
    leaf: { kind: "frond", long: [0.013, 0.019], splay: [0.45, 1.25], flat: false, twigs: 7, reach: 0.42, forks: 2, tones: ["#526b50", "#60795c", "#455b47", "#70876a"], fresh: "#92a66c", under: "#6d8570", twig: "#8a7a62", cone: "#8f6b46" },
    // Water: Engelmann spruce's, its western sister.
    bark: BARK.whitespruce, shoot: [0.95, 0.88, 0.78], through: "#8ba254",
    modulus: 7.9e9, gravity: 0.33, moisture: 1.12, biomass: MASS.spruce, solidity: 0.88, whip: 0.22, spray: 0.36, sprays: { near: 13000, mid: 2400, far: 288 },
  },
  paperbirch: {
    name: "Paper birch", height: 19, dbh: 0.28, crown: 3.7, base: 0.42, outline: oval(0.42, 0.2, 0.56), leader: 0.92, taper: 0.78, conifer: false,
    habit: { kind: "broad", marks: 1500, climb: 0.38, sweep: 0.24, step: 0.36, droop: 0.12 },
    leaf: { kind: "blade", outline: LEAF.paperbirch, long: 0.21, count: 30, tone: ["#577a36", "#93ab50", "#94a877"], twig: "#5a4438", ribs: 9, vein: 0.24 },
    bark: BARK.paperbirch, shoot: [0.34, 0.26, 0.23], through: "#d4e66c",
    modulus: 8.1e9, gravity: 0.48, moisture: 0.805, biomass: MASS.soft, solidity: 0.6, whip: 0.4, spray: 0.42, sprays: { near: 12500, mid: 2400, far: 340 },
  },
  balsampoplar: {
    name: "Balsam poplar", height: 20, dbh: 0.38, crown: 3.7, base: 0.42, outline: oval(0.44, 0.2, 0.55), leader: 0.94, taper: 0.76, conifer: false,
    habit: { kind: "broad", marks: 1300, climb: 0.5, sweep: 0.14, step: 0.4 },
    leaf: { kind: "blade", outline: LEAF.balsampoplar, long: 0.26, count: 22, tone: ["#4f7334", "#8aa348", "#b0ae7c"], twig: "#7b6248", ribs: 7, vein: 0.22, stalk: "#9aa25c" },
    // Water: cottonwood's.
    bark: BARK.balsampoplar, shoot: [0.98, 0.94, 0.8], through: "#cfe066",
    modulus: 5.2e9, gravity: 0.31, moisture: 1.54, biomass: MASS.aspen, solidity: 0.62, whip: 0.36, spray: 0.46, sprays: { near: 11500, mid: 2300, far: 340 },
  },

  /* The oak and hickory woods of the Ohio valley and the mid-South. */
  redoak: {
    name: "Northern red oak", height: 25, dbh: 0.62, crown: 6.4, base: 0.32, outline: oval(0.42, 0.32, 0.5), leader: 0.76, taper: 0.84, conifer: false,
    habit: { kind: "broad", marks: 2000, climb: 0.26, sweep: 0.18, step: 0.42 },
    leaf: { kind: "blade", outline: LEAF.redoak, long: 0.33, count: 15, tone: ["#456a2b", "#7d9a40", "#8a9f6a"], twig: "#6a5a48", ribs: 6.4, vein: 0.3 },
    bark: BARK.redoak, shoot: [0.82, 0.76, 0.68], through: "#cade60",
    modulus: 9.3e9, gravity: 0.56, moisture: 0.745, biomass: MASS.hard, solidity: 0.75, whip: 0.4, spray: 0.62, sprays: { near: 14000, mid: 2800, far: 400 },
  },
  shagbark: {
    name: "Shagbark hickory", height: 24, dbh: 0.46, crown: 4.5, base: 0.4, outline: oval(0.48, 0.24, 0.5), leader: 0.86, taper: 0.78, conifer: false,
    habit: { kind: "broad", marks: 1400, climb: 0.3, sweep: 0.12, step: 0.42 },
    leaf: { kind: "blade", outline: LEAF.shagbark, long: 0.48, count: 9, tone: ["#527632", "#8ba648", "#94a878"], twig: "#7a6a58", ribs: 9, vein: 0.24, stalk: "#8d9a56", compound: pinnate(2, { from: 0.4, to: 0.56, spread: [1.05, 0.72], size: [0.3, 0.44], end: 0.45 }) },
    // Water: mockernut hickory's.
    bark: BARK.shagbark, shoot: [0.84, 0.8, 0.74], through: "#d2e468",
    modulus: 10.8e9, gravity: 0.64, moisture: 0.61, biomass: MASS.hard, solidity: 0.68, whip: 0.34, spray: 0.64, sprays: { near: 10500, mid: 2300, far: 360 },
  },
  wateroak: {
    name: "Water oak", height: 21, dbh: 0.55, crown: 5.8, base: 0.3, outline: oval(0.42, 0.34, 0.48), leader: 0.78, taper: 0.84, conifer: false,
    habit: { kind: "broad", marks: 2000, climb: 0.26, sweep: 0.16, step: 0.4 },
    leaf: { kind: "blade", outline: LEAF.wateroak, long: 0.21, count: 36, tone: ["#4a6e2e", "#7f9a44", "#88a066"], twig: "#6b5c4c", shoots: 4, ribs: 6, vein: 0.18 },
    bark: BARK.wateroak, shoot: [0.86, 0.8, 0.74], through: "#c4d858",
    modulus: 10.7e9, gravity: 0.56, moisture: 0.81, biomass: MASS.hard, solidity: 0.78, whip: 0.4, spray: 0.48, sprays: { near: 15000, mid: 2800, far: 390 },
  },

  /* The Gulf coast. */
  slashpine: {
    name: "Slash pine", height: 23, dbh: 0.38, crown: 3.7, base: 0.58, outline: oval(0.42, 0.5, 0.62), leader: 1, taper: 0.7, conifer: true,
    habit: { kind: "pine", every: [0.24, 0.46], ring: [2, 2.6], lone: 0.16, pitch: [0.05, 0.95], sag: 0.3, lift: 0.75, uneven: [0.62, 1.16], gap: 0.32, cones: 0.07 },
    leaf: { kind: "tuft", long: [0.18, 0.25], per: 2, wide: 2.1, tones: ["#5c7834", "#4c682c", "#718c40", "#425c28"], old: "#8c7a3c", twig: "#8f6238", bud: "#b58a5a", count: [84, 96] },
    // Water: longleaf pine's.
    bark: BARK.slashpine, shoot: [0.95, 0.78, 0.6], aloft: [1.18, 1, 0.86], through: "#9caa46",
    modulus: 10.5e9, gravity: 0.54, moisture: 0.685, biomass: MASS.pine, solidity: 0.45, whip: 0.34, spray: 0.48, sprays: { near: 4600, mid: 1100, far: 260 },
  },
  laureloak: {
    name: "Laurel oak", height: 20, dbh: 0.56, crown: 5.8, base: 0.28, outline: oval(0.42, 0.36, 0.48), leader: 0.76, taper: 0.84, conifer: false,
    habit: { kind: "broad", marks: 2000, climb: 0.24, sweep: 0.2, step: 0.4 },
    leaf: { kind: "blade", outline: LEAF.laureloak, long: 0.2, count: 40, tone: ["#426728", "#77943c", "#8ba066"], twig: "#6a5b4b", shoots: 5, ribs: 9, vein: 0.16 },
    // Water: water oak's.
    bark: BARK.wateroak, shoot: [0.86, 0.8, 0.74], through: "#b6cc4e",
    modulus: 9.6e9, gravity: 0.56, moisture: 0.81, biomass: MASS.hard, solidity: 0.8, whip: 0.42, spray: 0.48, sprays: { near: 15000, mid: 2800, far: 390 },
  },
  pondcypress: {
    name: "Pond cypress", height: 19, dbh: 0.42, crown: 2.7, base: 0.42, outline: oval(0.34, 0.6, 0.5), leader: 1, taper: 1.05, conifer: true,
    habit: { kind: "tier", every: [0.24, 0.44], ring: [2, 2.6], pitch: [0.12, 0.7], sag: 0.1, lift: 0.34, uneven: [0.6, 1.2], side: { gap: 0.26, fan: [0.6, 1.1], hang: -0.3, long: 0.44 }, roll: 1.4, nod: 0 },
    leaf: { kind: "frond", long: [0.006, 0.01], splay: [0.2, 0.55], flat: false, twigs: 9, reach: 0.5, forks: 1, tones: ["#6d8a43", "#7d9a4e", "#5f7a39", "#8da95c"], fresh: "#a6bb6a", under: "#80975a", twig: "#7a5a40" },
    bark: BARK.pondcypress, shoot: [0.95, 0.84, 0.74], through: "#bdd25c",
    modulus: 8.1e9, gravity: 0.42, moisture: 1.46, biomass: MASS.cedar, solidity: 0.5, whip: 0.26, spray: 0.4, sprays: { near: 9500, mid: 1900, far: 285 },
  },

  /* The Plains. */
  cottonwood: {
    name: "Eastern cottonwood", height: 27, dbh: 0.95, crown: 7.2, base: 0.26, outline: oval(0.5, 0.26, 0.5), leader: 0.62, taper: 0.86, conifer: false,
    habit: { kind: "broad", marks: 2000, climb: 0.32, sweep: 0.34, step: 0.46 },
    leaf: { kind: "blade", outline: LEAF.cottonwood, long: 0.27, count: 20, tone: ["#5c7f38", "#9ab152", "#94a874"], twig: "#8a7c5c", ribs: 6, vein: 0.3, stalk: "#a9ab66" },
    bark: BARK.cottonwood, shoot: [1.12, 1.08, 0.94], through: "#d6e872",
    modulus: 7e9, gravity: 0.37, moisture: 1.54, biomass: MASS.aspen, solidity: 0.62, whip: 0.42, spray: 0.56, sprays: { near: 14000, mid: 2800, far: 400 },
  },
  greenash: {
    name: "Green ash", height: 17, dbh: 0.42, crown: 5, base: 0.3, outline: oval(0.46, 0.28, 0.5), leader: 0.76, taper: 0.8, conifer: false,
    habit: { kind: "broad", marks: 1700, climb: 0.34, sweep: 0.2, step: 0.4 },
    leaf: { kind: "blade", outline: LEAF.greenash, long: 0.46, count: 11, tone: ["#50752f", "#8aa648", "#90a56e"], twig: "#7a7060", opposite: true, ribs: 9, vein: 0.22, stalk: "#8f9a5a", compound: pinnate(3, { from: 0.3, to: 0.68, spread: [1, 0.8], size: [0.32, 0.36], end: 0.36 }) },
    // Water: the table gives sapwood only.
    bark: BARK.whiteash, shoot: [0.96, 0.92, 0.84], through: "#cfe266",
    modulus: 9.7e9, gravity: 0.53, moisture: 0.58, biomass: MASS.mixed, solidity: 0.68, whip: 0.38, spray: 0.56, sprays: { near: 12500, mid: 2500, far: 370 },
  },
  buroak: {
    name: "Bur oak", height: 18, dbh: 0.72, crown: 6.6, base: 0.24, outline: oval(0.42, 0.4, 0.5), leader: 0.6, taper: 0.9, conifer: false,
    habit: { kind: "broad", marks: 2000, climb: 0.12, sweep: 0.3, step: 0.4 },
    leaf: { kind: "blade", outline: LEAF.buroak, long: 0.33, count: 14, tone: ["#456a2c", "#7c9844", "#9aa98a"], twig: "#877c68", ribs: 6.5, vein: 0.28 },
    // Water: white oak's.
    bark: BARK.buroak, shoot: [1.05, 0.98, 0.86], through: "#c8dc60",
    modulus: 6.1e9, gravity: 0.58, moisture: 0.71, biomass: MASS.hard, solidity: 0.75, whip: 0.46, spray: 0.6, sprays: { near: 14000, mid: 2800, far: 400 },
  },
  hackberry: {
    name: "Hackberry", height: 16, dbh: 0.44, crown: 5.2, base: 0.26, outline: oval(0.44, 0.3, 0.5), leader: 0.7, taper: 0.84, conifer: false,
    habit: { kind: "broad", marks: 1900, climb: 0.2, sweep: 0.26, step: 0.38, droop: 0.12 },
    leaf: { kind: "blade", outline: LEAF.hackberry, long: 0.21, count: 32, tone: ["#567936", "#90a94c", "#96a878"], twig: "#6a5a4c", shoots: 4, ribs: 6, vein: 0.24 },
    bark: BARK.hackberry, shoot: [0.8, 0.74, 0.68], through: "#cfe068",
    modulus: 6.6e9, gravity: 0.49, moisture: 0.63, biomass: MASS.mixed, solidity: 0.7, whip: 0.42, spray: 0.46, sprays: { near: 14500, mid: 2700, far: 380 },
  },

  /* Central and west Texas. */
  ashejuniper: {
    name: "Ashe juniper", height: 7.5, dbh: 0.28, crown: 2.7, base: 0.05, outline: oval(0.34, 0.72, 0.52), leader: 1, taper: 0.95, conifer: true,
    habit: { kind: "cord", climb: [0.75, 1.5], rough: 0.36 },
    leaf: { kind: "cord", tones: ["#4d6638", "#5b7540", "#405830", "#6d8649"], twig: "#6d5a4a", berry: ["#5d6f92", "#38466a"] },
    // Not in the handbook: eastern redcedar's wood.
    bark: BARK.ashejuniper, shoot: [0.95, 0.86, 0.78], through: "#829446",
    modulus: 4.5e9, gravity: 0.44, moisture: 0.6, biomass: MASS.cedar, solidity: 0.88, whip: 0.24, spray: 0.3, sprays: { near: 19000, mid: 3200, far: 420 },
  },
  plateauoak: {
    name: "Plateau live oak", height: 9, dbh: 0.55, crown: 5.6, base: 0.2, outline: oval(0.26, 0.85, 0.46), leader: 0.24, taper: 0.95, conifer: false,
    habit: { kind: "broad", marks: 2000, climb: 0.05, sweep: 0.2, step: 0.32, great: true },
    leaf: { kind: "blade", outline: LEAF.liveoak, long: 0.15, count: 46, tone: ["#3f5829", "#768c44", "#8d957a"], twig: "#6a6254", shoots: 7, ribs: 9, vein: 0.14 },
    // Live oak's wood.
    bark: BARK.liveoak, shoot: [1.05, 1.03, 0.96], through: "#a3b84a",
    modulus: 10.9e9, gravity: 0.8, moisture: 0.5, biomass: MASS.hard, solidity: 0.85, whip: 0.6, spray: 0.4, sprays: { near: 13500, mid: 2800, far: 400 },
  },
  mesquite: {
    name: "Mesquite", height: 7, dbh: 0.3, crown: 4.1, base: 0.2, outline: oval(0.36, 0.6, 0.5), leader: 0.3, taper: 0.95, conifer: false,
    habit: { kind: "broad", marks: 1300, climb: 0.1, sweep: 0.2, step: 0.32, droop: 0.4 },
    leaf: { kind: "blade", outline: LEAF.mesquite, long: 0.34, count: 15, tone: ["#67833f", "#93a855", "#9aab74"], twig: "#6e5a44", vein: 0.1, stalk: "#8a9450", compound: bipinnate(1, 13, 0.24) },
    // Not in the handbook: honeylocust's stiffness and density, green ash's water.
    bark: BARK.mesquite, shoot: [0.95, 0.82, 0.68], through: "#cde06a",
    modulus: 8.9e9, gravity: 0.6, moisture: 0.58, biomass: MASS.hard, solidity: 0.45, whip: 0.55, spray: 0.4, sprays: { near: 9500, mid: 2100, far: 340 },
  },
  cedarelm: {
    name: "Cedar elm", height: 14, dbh: 0.4, crown: 4.6, base: 0.3, outline: oval(0.46, 0.28, 0.48), leader: 0.78, taper: 0.82, conifer: false,
    habit: { kind: "broad", marks: 1900, climb: 0.2, sweep: 0.2, step: 0.36, droop: 0.16 },
    leaf: { kind: "blade", outline: LEAF.cedarelm, long: 0.13, count: 60, tone: ["#4c6d30", "#809848", "#8a9c6e"], twig: "#6d5a48", shoots: 7, ribs: 9, vein: 0.2 },
    // Stiffness and density: rock elm's.
    bark: BARK.cedarelm, shoot: [0.9, 0.82, 0.74], through: "#c0d45c",
    modulus: 8.2e9, gravity: 0.57, moisture: 0.635, biomass: MASS.mixed, solidity: 0.7, whip: 0.42, spray: 0.36, sprays: { near: 15500, mid: 2800, far: 380 },
  },
  pecan: {
    name: "Pecan", height: 23, dbh: 0.75, crown: 7.4, base: 0.26, outline: oval(0.46, 0.34, 0.48), leader: 0.66, taper: 0.86, conifer: false,
    habit: { kind: "broad", marks: 2000, climb: 0.26, sweep: 0.2, step: 0.44, droop: 0.12 },
    leaf: { kind: "blade", outline: LEAF.pecan, long: 0.62, count: 8, tone: ["#4c722f", "#85a146", "#8ea26a"], twig: "#74685a", ribs: 10, vein: 0.2, stalk: "#8f9a56", compound: pinnate(5, { from: 0.24, to: 0.8, spread: [1.2, 0.8], size: [0.2, 0.3], end: 0.24 }) },
    // Water: bitternut's, the other pecan hickory in the table.
    bark: BARK.pecan, shoot: [0.92, 0.86, 0.78], through: "#cfe266",
    modulus: 9.4e9, gravity: 0.6, moisture: 0.67, biomass: MASS.hard, solidity: 0.68, whip: 0.44, spray: 0.68, sprays: { near: 13000, mid: 2700, far: 400 },
  },

  /* The Rockies, and the dry country west of them. */
  ponderosa: {
    name: "Ponderosa pine", height: 24, dbh: 0.58, crown: 3.7, base: 0.4, outline: oval(0.34, 0.62, 0.62), leader: 1, taper: 0.8, conifer: true,
    habit: { kind: "pine", every: [0.32, 0.6], ring: [2, 2.6], lone: 0.1, pitch: [-0.12, 0.9], sag: 0.24, lift: 0.85, uneven: [0.6, 1.18], gap: 0.3, cones: 0.06 },
    leaf: { kind: "tuft", long: [0.13, 0.2], per: 3, wide: 2, tones: ["#6c8240", "#5a7035", "#80924c", "#4c602c"], old: "#94803e", twig: "#9a7040", bud: "#a87c4a", count: [78, 90] },
    bark: BARK.ponderosa, shoot: [0.8, 0.72, 0.62], aloft: [1.1, 0.98, 0.88], through: "#a2ae4a",
    modulus: 6.9e9, gravity: 0.38, moisture: 0.94, biomass: MASS.pine, solidity: 0.55, whip: 0.3, spray: 0.4, sprays: { near: 5600, mid: 1250, far: 270 },
  },
  rockyfir: {
    name: "Rocky Mountain Douglas-fir", height: 24, dbh: 0.52, crown: 3.6, base: 0.16, outline: spire(0.16, 0.8, 1.2), leader: 1, taper: 0.84, conifer: true,
    habit: { kind: "tier", every: [0.2, 0.4], ring: [2, 2.8], pitch: [-0.1, 0.7], sag: 0.18, lift: 0.5, uneven: [0.6, 1.18], side: { gap: 0.28, fan: [0.6, 1.1], hang: 0.22, long: 0.42 }, roll: 0.9, nod: 0 },
    leaf: { kind: "frond", long: [0.018, 0.026], splay: [0.5, 1.3], flat: false, twigs: 7, reach: 0.46, forks: 2, tones: ["#526c49", "#607b54", "#455d3f", "#708a62"], fresh: "#92a862", under: "#7e967e", twig: "#7a6248", cone: "#8a6238" },
    // Water: coast Douglas-fir's.
    bark: BARK.douglasfir, shoot: [0.9, 0.84, 0.76], through: "#8fa550",
    modulus: 9.7e9, gravity: 0.45, moisture: 0.76, biomass: MASS.douglas, solidity: 0.82, whip: 0.26, spray: 0.42, sprays: { near: 14000, mid: 2400, far: 275 },
  },
  aspen: {
    name: "Quaking aspen", height: 15, dbh: 0.24, crown: 2.8, base: 0.5, outline: oval(0.46, 0.22, 0.5), leader: 0.94, taper: 0.76, conifer: false,
    habit: { kind: "broad", marks: 1200, climb: 0.3, sweep: 0.22, step: 0.32 },
    leaf: { kind: "blade", outline: LEAF.aspen, long: 0.22, count: 32, tone: ["#5f8239", "#9db355", "#a9b790"], twig: "#6e6252", ribs: 6, vein: 0.24, stalk: "#a9b070" },
    bark: BARK.aspen, shoot: [0.72, 0.68, 0.56], through: "#dcec7a",
    modulus: 5.9e9, gravity: 0.35, moisture: 1.04, biomass: MASS.aspen, solidity: 0.55, whip: 0.36, spray: 0.38, sprays: { near: 11000, mid: 2200, far: 330 },
  },
  rockyjuniper: {
    name: "Rocky Mountain juniper", height: 7, dbh: 0.26, crown: 1.7, base: 0.04, outline: spire(0.22, 0.75, 1.6), leader: 1, taper: 0.9, conifer: true,
    habit: { kind: "cord", climb: [0.7, 1.5], rough: 0.34 },
    leaf: { kind: "cord", tones: ["#66806a", "#768f76", "#566e5a", "#869e82"], twig: "#7a5c46", berry: ["#7488ac", "#4a5c84"] },
    // Not in the handbook: eastern redcedar's wood.
    bark: BARK.redcedar, shoot: [0.95, 0.82, 0.72], through: "#93a864",
    modulus: 4.5e9, gravity: 0.44, moisture: 0.6, biomass: MASS.cedar, solidity: 0.85, whip: 0.2, spray: 0.27, sprays: { near: 18500, mid: 3100, far: 410 },
  },
  utahjuniper: {
    name: "Utah juniper", height: 5.5, dbh: 0.32, crown: 2.3, base: 0.06, outline: oval(0.4, 0.7, 0.44), leader: 1, taper: 1, conifer: true,
    habit: { kind: "cord", climb: [0.8, 1.5], rough: 0.42 },
    leaf: { kind: "cord", tones: ["#6f7f42", "#7f8f4c", "#5e6e38", "#909e5a"], twig: "#7d6a58", berry: ["#9a8a78", "#6c5a4a"] },
    // Not in the handbook: eastern redcedar's wood.
    bark: BARK.ashejuniper, shoot: [1, 0.92, 0.84], through: "#a3b05a",
    modulus: 4.5e9, gravity: 0.44, moisture: 0.6, biomass: MASS.cedar, solidity: 0.82, whip: 0.24, spray: 0.27, sprays: { near: 16500, mid: 2900, far: 400 },
  },
  pinyon: {
    name: "Singleleaf pinyon", height: 7, dbh: 0.28, crown: 2.6, base: 0.1, outline: oval(0.36, 0.74, 0.44), leader: 1, taper: 0.95, conifer: true,
    habit: { kind: "pine", every: [0.16, 0.3], ring: [3, 2.4], lone: 0.05, pitch: [0, 0.62], sag: 0.1, lift: 0.5, uneven: [0.66, 1.16], gap: 0.24, cones: 0.02, clothed: true },
    leaf: { kind: "tuft", long: [0.035, 0.055], per: 1, wide: 2.4, tones: ["#6c8264", "#7a9070", "#5c7156", "#8a9e7e"], old: "#948a5c", twig: "#8a7458", bud: "#a08058", count: [150, 130] },
    // Not in the handbook: ponderosa pine's wood.
    bark: BARK.pinyon, shoot: [1, 0.9, 0.78], through: "#a5b46c",
    modulus: 6.9e9, gravity: 0.38, moisture: 0.94, biomass: MASS.pine, solidity: 0.78, whip: 0.26, spray: 0.26, sprays: { near: 9000, mid: 1900, far: 360 },
  },

  /* California's coast and foothills. */
  coastoak: {
    name: "Coast live oak", height: 13, dbh: 0.85, crown: 7, base: 0.18, outline: oval(0.32, 0.8, 0.44), leader: 0.24, taper: 0.95, conifer: false,
    habit: { kind: "broad", marks: 2300, climb: 0.06, sweep: 0.3, step: 0.36, great: true },
    leaf: { kind: "blade", outline: LEAF.coastoak, long: 0.15, count: 50, tone: ["#3a5426", "#6d863a", "#87926c"], twig: "#6a6052", shoots: 7, ribs: 8, vein: 0.14 },
    // Not in the handbook: live oak's wood.
    bark: BARK.coastoak, shoot: [0.95, 0.94, 0.9], through: "#a0b446",
    modulus: 10.9e9, gravity: 0.8, moisture: 0.5, biomass: MASS.hard, solidity: 0.88, whip: 0.6, spray: 0.42, sprays: { near: 14000, mid: 2900, far: 410 },
  },
  blueoak: {
    name: "Blue oak", height: 12, dbh: 0.42, crown: 4.9, base: 0.26, outline: oval(0.42, 0.4, 0.46), leader: 0.6, taper: 0.9, conifer: false,
    habit: { kind: "broad", marks: 1700, climb: 0.12, sweep: 0.3, step: 0.36 },
    leaf: { kind: "blade", outline: LEAF.blueoak, long: 0.17, count: 34, tone: ["#5f7c5c", "#86a072", "#94a688"], twig: "#7a7266", shoots: 5, ribs: 6, vein: 0.2 },
    // Not in the handbook: white oak's wood.
    bark: BARK.blueoak, shoot: [0.8, 0.78, 0.74], through: "#b4c878",
    modulus: 8.6e9, gravity: 0.6, moisture: 0.71, biomass: MASS.hard, solidity: 0.66, whip: 0.46, spray: 0.4, sprays: { near: 13500, mid: 2600, far: 380 },
  },
  graypine: {
    name: "Gray pine", height: 17, dbh: 0.52, crown: 4.6, base: 0.26, outline: oval(0.5, 0.5, 0.46), leader: 1, taper: 0.88, conifer: true,
    habit: { kind: "pine", every: [0.44, 0.8], ring: [2, 2.2], lone: 0.2, pitch: [0.3, 0.72], sag: 0.2, lift: 0.4, uneven: [0.5, 1.25], gap: 0.29, cones: 0.1 },
    leaf: { kind: "tuft", long: [0.2, 0.29], per: 3, wide: 1.6, tones: ["#869a80", "#94a78c", "#74886f", "#a3b498"], old: "#a09a70", twig: "#8a7a60", bud: "#a08860", count: [46, 54] },
    // Not in the handbook: ponderosa pine's wood.
    bark: BARK.graypine, shoot: [0.9, 0.84, 0.76], through: "#b4c284",
    modulus: 6.9e9, gravity: 0.38, moisture: 0.94, biomass: MASS.pine, solidity: 0.34, whip: 0.4, spray: 0.54, sprays: { near: 4600, mid: 1050, far: 250 },
  },
  bluegum: {
    name: "Blue gum", height: 35, dbh: 0.9, crown: 5.4, base: 0.4, outline: oval(0.55, 0.3, 0.5), leader: 0.9, taper: 0.76, conifer: false,
    habit: { kind: "broad", marks: 1500, climb: 0.42, sweep: 0.24, step: 0.5, droop: 0.95 },
    leaf: { kind: "blade", outline: LEAF.bluegum, long: 0.34, count: 26, tone: ["#5a7450", "#8c9f64", "#66805c"], twig: "#a08a62", ribs: 0, vein: 0.24 },
    // Not in the handbook: tanoak's stiffness and density, sweetgum's water.
    bark: BARK.bluegum, shoot: [0.9, 0.82, 0.68], through: "#b6c868",
    modulus: 10.7e9, gravity: 0.58, moisture: 1.08, biomass: MASS.mixed, solidity: 0.55, whip: 0.36, spray: 0.62, sprays: { near: 13500, mid: 2700, far: 400 },
  },
  bay: {
    name: "California bay", height: 15, dbh: 0.48, crown: 4.8, base: 0.14, outline: oval(0.36, 0.6, 0.48), leader: 0.7, taper: 0.84, conifer: false,
    habit: { kind: "broad", marks: 2000, climb: 0.32, sweep: 0.24, step: 0.38 },
    leaf: { kind: "blade", outline: LEAF.bay, long: 0.21, count: 38, tone: ["#4a6c2e", "#8ba348", "#8fa06a"], twig: "#7d8a4c", shoots: 5, vein: 0.24 },
    // Not in the handbook: magnolia's wood.
    bark: BARK.bay, shoot: [0.9, 0.88, 0.8], through: "#bccf56",
    modulus: 7.7e9, gravity: 0.46, moisture: 0.92, biomass: MASS.mixed, solidity: 0.85, whip: 0.38, spray: 0.44, sprays: { near: 15500, mid: 2900, far: 400 },
  },

  /* West of the Cascades. */
  douglasfir: {
    name: "Coast Douglas-fir", height: 42, dbh: 0.92, crown: 5.2, base: 0.36, outline: spire(0.2, 0.7, 1.25), leader: 1, taper: 0.76, conifer: true,
    habit: { kind: "tier", every: [0.34, 0.62], ring: [2, 2.8], pitch: [-0.18, 0.66], sag: 0.2, lift: 0.52, uneven: [0.56, 1.2], side: { gap: 0.36, fan: [0.6, 1.1], hang: 0.38, long: 0.42 }, roll: 1, nod: 0 },
    leaf: { kind: "frond", long: [0.02, 0.03], splay: [0.5, 1.3], flat: false, twigs: 7, reach: 0.46, forks: 2, tones: ["#486339", "#567244", "#3b5530", "#658150"], fresh: "#8ba653", under: "#78906c", twig: "#705a40", cone: "#8a6238" },
    bark: BARK.douglasfir, shoot: [0.9, 0.84, 0.76], through: "#8ba24a",
    modulus: 10.8e9, gravity: 0.45, moisture: 0.76, biomass: MASS.douglas, solidity: 0.8, whip: 0.24, spray: 0.56, sprays: { near: 14500, mid: 2200, far: 260 },
  },
  westernhemlock: {
    name: "Western hemlock", height: 37, dbh: 0.72, crown: 4.4, base: 0.26, outline: spire(0.18, 0.72, 1.2), leader: 1, taper: 0.78, conifer: true,
    habit: { kind: "tier", every: [0.26, 0.5], ring: [2, 2.8], pitch: [0.04, 0.62], sag: 0.14, lift: -0.55, uneven: [0.6, 1.16], side: { gap: 0.4, fan: [0.7, 1.2], hang: 0.26, long: 0.44 }, roll: 0.85, nod: 1.5 },
    leaf: { kind: "frond", long: [0.008, 0.019], splay: [1, 1.45], flat: true, twigs: 8, reach: 0.5, forks: 4, tones: ["#4f6c38", "#5d7b42", "#426030", "#6c8a4e"], fresh: "#97b058", under: "#9db09c", twig: "#6d5238", cone: "#8a6a45" },
    bark: BARK.westernhemlock, shoot: [0.95, 0.84, 0.74], through: "#92aa48",
    modulus: 9e9, gravity: 0.42, moisture: 1.275, biomass: MASS.hemlock, solidity: 0.82, whip: 0.26, spray: 0.54, sprays: { near: 14500, mid: 2300, far: 260 },
  },
  westernredcedar: {
    name: "Western redcedar", height: 34, dbh: 0.95, crown: 4.7, base: 0.14, outline: spire(0.14, 0.85, 1.05), leader: 1, taper: 0.95, conifer: true,
    // Limbs that dip and turn up again, with sprays hanging from them like fringe.
    habit: { kind: "tier", every: [0.26, 0.48], ring: [2, 2.6], pitch: [-0.1, 0.6], sag: 0.42, lift: 0.7, uneven: [0.66, 1.14], side: { gap: 0.32, fan: [0.6, 1.1], hang: 0.75, long: 0.4 }, roll: 1.2, nod: 0.5 },
    leaf: { kind: "cord", tones: ["#567a38", "#658a42", "#48692f", "#769a50"], twig: "#7a5236" },
    bark: BARK.westernredcedar, shoot: [0.95, 0.8, 0.7], through: "#94ac48",
    modulus: 6.5e9, gravity: 0.31, moisture: 1.535, biomass: MASS.cedar, solidity: 0.88, whip: 0.24, spray: 0.5, sprays: { near: 14000, mid: 2300, far: 260 },
  },
  bigleafmaple: {
    name: "Bigleaf maple", height: 20, dbh: 0.6, crown: 7, base: 0.28, outline: oval(0.46, 0.3, 0.48), leader: 0.66, taper: 0.86, conifer: false,
    habit: { kind: "broad", marks: 1700, climb: 0.3, sweep: 0.28, step: 0.44 },
    leaf: { kind: "blade", outline: LEAF.bigleafmaple, long: 0.44, count: 9, tone: ["#52782f", "#8dab48", "#92a876"], twig: "#7a6a50", opposite: true, palm: { from: 0.38, at: [0.96, 1.9] }, vein: 0.3, stalk: "#a08a5c" },
    // Water: silver maple's.
    bark: BARK.bigleafmaple, shoot: [0.8, 0.8, 0.66], through: "#d2e566",
    modulus: 7.6e9, gravity: 0.44, moisture: 0.775, biomass: MASS.soft, solidity: 0.78, whip: 0.42, spray: 0.78, sprays: { near: 9500, mid: 2200, far: 370 },
  },
  redalder: {
    name: "Red alder", height: 23, dbh: 0.38, crown: 4.5, base: 0.48, outline: oval(0.44, 0.22, 0.56), leader: 0.92, taper: 0.76, conifer: false,
    habit: { kind: "broad", marks: 1500, climb: 0.3, sweep: 0.3, step: 0.4 },
    leaf: { kind: "blade", outline: LEAF.redalder, long: 0.26, count: 24, tone: ["#486b2d", "#7f9a42", "#94a07c"], twig: "#7a4a38", ribs: 10, vein: 0.24 },
    // Water: the table gives sapwood only.
    bark: BARK.redalder, shoot: [0.8, 0.7, 0.62], through: "#c6da5c",
    modulus: 8.1e9, gravity: 0.37, moisture: 0.97, biomass: MASS.aspen, solidity: 0.65, whip: 0.36, spray: 0.46, sprays: { near: 13000, mid: 2500, far: 360 },
  },

  /* Hawaii and Puerto Rico. */
  africantulip: {
    name: "African tuliptree", height: 18, dbh: 0.5, crown: 4.9, base: 0.34, outline: oval(0.5, 0.26, 0.48), leader: 0.84, taper: 0.82, conifer: false,
    habit: { kind: "broad", marks: 1400, climb: 0.36, sweep: 0.2, step: 0.42 },
    leaf: { kind: "blade", outline: LEAF.africantulip, long: 0.56, count: 8, tone: ["#3c6428", "#7c9c40", "#7f9662"], twig: "#7a6a50", opposite: true, ribs: 8, vein: 0.24, stalk: "#8f9450", compound: pinnate(5, { from: 0.2, to: 0.82, spread: [1.2, 0.9], size: [0.22, 0.27], end: 0.24 }), bloom: { tones: ["#e8481c", "#f58a2c"], share: 0.11 } },
    // Not in the handbook: cottonwood's wood, as light and as wet.
    bark: BARK.africantulip, shoot: [0.95, 0.92, 0.84], through: "#bcd650",
    modulus: 7e9, gravity: 0.37, moisture: 1.54, biomass: MASS.mixed, solidity: 0.75, whip: 0.38, spray: 0.74, sprays: { near: 9500, mid: 2100, far: 360 },
  },
  monkeypod: {
    name: "Monkeypod", height: 16, dbh: 1, crown: 10, base: 0.34, outline: oval(0.42, 0.72, 0.4), leader: 0.36, taper: 0.9, conifer: false,
    habit: { kind: "broad", marks: 2300, climb: 0.1, sweep: 0.2, step: 0.42, great: true },
    leaf: { kind: "blade", outline: LEAF.monkeypod, long: 0.52, count: 9, tone: ["#4c7230", "#86a348", "#8ea46c"], twig: "#74685a", vein: 0.16, stalk: "#8a9450", compound: bipinnate(4, 5, 0.17) },
    // Not in the handbook: walnut's wood.
    bark: BARK.monkeypod, shoot: [0.92, 0.88, 0.82], through: "#c6dc5c",
    modulus: 9.8e9, gravity: 0.51, moisture: 0.815, biomass: MASS.hard, solidity: 0.8, whip: 0.6, spray: 0.62, sprays: { near: 13500, mid: 2900, far: 420 },
  },
} satisfies Record<string, Spec>;

export type Species = keyof typeof TABLE;
export const SPECIES: Record<Species, Spec> = TABLE;
