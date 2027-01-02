/**
 * Real ground for the scenes that stand on it: a USDA aerial photograph draped over USGS elevation, cut out of the earth
 * as a block, with a tree standing wherever the photograph shows one.
 *
 * Nothing here decides where the woods are. `cover` reads the photograph, and `crowns` puts a crown on each patch of
 * canopy it finds, at the width that patch has room for. A photograph says little about species beyond dark needles or
 * lighter leaves, so a crown's species is a draw from the ones `woods.ts` has growing there, weighted by its colour.
 *
 * Metres: x east, y up, z south, with the middle of the square at the origin.
 */
import * as THREE from "three";
import { clamp01, rng, smoothstep } from "./kit";
import { compiled } from "./shaders";
import { slowly } from "./slowly";
import { DISTANT, distant, prepareDistant } from "./distant";
import { type Forest, girth, type Placement, prepareTrees, SPECIES, type Species, type Turf, turfing } from "./trees";
import { type Kind, kinds, needles } from "./woods";
import { type Found, unpackTrees } from "../twin";

export interface Land {
  /** Samples along a side, metres across, and heights in metres above the lowest one, from the north-west corner. */
  side: number;
  across: number;
  z: Float32Array;
}

/* ════════════════════════ Reading the photograph ════════════════════════ */

export interface Cover {
  side: number;
  /** How much of each square is tree canopy, and whether it is open water, from 0 to 255. */
  trees: Uint8Array;
  water: Uint8Array;
  /** 1 where it is too even for leaves, and no greener than it is red or blue: a pond, a road, a liner. */
  smooth: Uint8Array;
  /** Mean colour, with the haze taken out and the brightest surfaces made white, 0 to 1. */
  rgb: Float32Array;
  /** What did that to each channel: the values, from 0 to 255, that became black and white. */
  black: [number, number, number];
  white: [number, number, number];
}
/** Metres to a square of `Cover`: two or three to a tree crown. */
const PATCH = 3.125;

/**
 * Land cover from a photograph's pixels, `size` to a side over `land.across` metres. `autumn` is for a photograph taken
 * in October, when a wood is as red as it is green and only its broken light sets it apart.
 */
export const cover = (pixels: ArrayLike<number>, size: number, land: Land, autumn = false): Cover => finish(covering(pixels, size, land, autumn));
/** Runs a job that can be done in pieces all at once. */
function finish<T>(job: Generator<void, T>): T {
  for (;;) {
    const r = job.next();
    if (r.done) return r.value;
  }
}
function* covering(pixels: ArrayLike<number>, size: number, land: Land, autumn: boolean): Generator<void, Cover> {
  // Haze lifts the dark end of every channel by its own amount, and the camera's balance moves the bright end. Shadows
  // are black and roads are grey, so the ends of each channel's own range put both back.
  const [black, white] = [[0, 0, 0], [0, 0, 0]] as [[number, number, number], [number, number, number]];
  for (let c = 0; c < 3; c++) {
    const count = new Uint32Array(256);
    for (let i = c; i < size * size * 4; i += 12) {
      count[pixels[i]!]!++;
      if (i % 786_432 === c) yield;
    }
    const all = count.reduce((a, b) => a + b, 0);
    const at = (share: number) => {
      let sum = 0;
      for (let v = 0; v < 256; v++) if ((sum += count[v]!) >= all * share) return v;
      return 255;
    };
    black[c] = at(0.004);
    white[c] = Math.max(at(0.993), black[c]! + 60);
  }
  const side = Math.round(land.across / PATCH);
  const step = size / side;
  const rgb = new Float32Array(side * side * 3);
  const rough = new Float32Array(side * side);
  /** The brightest thing within three metres. */
  const glint = new Float32Array(side * side);
  /** How much greener than red, and than blue, the lit part of each square is, as a share of its brightness. */
  const lit = new Float32Array(side * side * 2);
  // Leaves and the gaps between them change from pixel to pixel; mown grass, crops, water and roofs don't.
  const light = new Float32Array(size * size);
  for (let i = 0; i < size * size; i++) {
    if (i % 65536 === 0) yield;
    let sum = 0;
    for (let c = 0; c < 3; c++) sum += (pixels[i * 4 + c]! - black[c]!) / (white[c]! - black[c]!);
    light[i] = sum / 3;
  }
  // Three metres round each square, taken every so many pixels where the photograph is finer than it needs to be.
  const reach = Math.max(2, Math.round((3.2 / land.across) * size));
  const skip = Math.max(1, Math.floor(reach / 2));
  for (let j = 0; j < side; j++) {
    if (j % 8 === 0) yield;
    for (let i = 0; i < side; i++) {
      const at = j * side + i;
      const [x0, x1, y0, y1] = [Math.floor(i * step), Math.floor((i + 1) * step), Math.floor(j * step), Math.floor((j + 1) * step)];
      let n = 0;
      for (let y = y0; y < y1; y++)
        for (let x = x0; x < x1; x++) {
          const p = (y * size + x) * 4;
          for (let c = 0; c < 3; c++) rgb[at * 3 + c]! += clamp01((pixels[p + c]! - black[c]!) / (white[c]! - black[c]!));
          n++;
        }
      for (let c = 0; c < 3; c++) rgb[at * 3 + c]! /= n;
      let [sum, square, k] = [0, 0, 0];
      const [cx, cy] = [(x0 + x1) >> 1, (y0 + y1) >> 1];
      const [top, left, foot, right] = [Math.max(0, cy - reach), Math.max(0, cx - reach), Math.min(size - 1, cy + reach), Math.min(size - 1, cx + reach)];
      for (let y = top; y <= foot; y += skip)
        for (let x = left; x <= right; x += skip) {
          const v = light[y * size + x]!;
          sum += v;
          square += v * v;
          k++;
          if (v > glint[at]!) glint[at] = v;
        }
      const mean = sum / k;
      rough[at] = Math.sqrt(Math.max(0, square / k - mean * mean));
      // Shadows are blue whatever casts them, so colour is read from what the sun is on.
      const bar = mean + rough[at]! * 0.3;
      let [r, g, b] = [0, 0, 0];
      for (let y = top; y <= foot; y += skip)
        for (let x = left; x <= right; x += skip) {
          if (light[y * size + x]! < bar) continue;
          const p = (y * size + x) * 4;
          r += (pixels[p]! - black[0]) / (white[0] - black[0]);
          g += (pixels[p + 1]! - black[1]) / (white[1] - black[1]);
          b += (pixels[p + 2]! - black[2]) / (white[2] - black[2]);
        }
      const all = (r + g + b) / 3 + 1e-6;
      lit[at * 2] = (g - r) / all;
      lit[at * 2 + 1] = (g - b) / all;
    }
  }

  /** The mean of the nine squares round one. */
  const round = (of: Float32Array, at: number, stride = 1, c = 0) => {
    let [sum, n] = [0, 0];
    const [x, y] = [at % side, Math.floor(at / side)];
    for (let v = Math.max(0, y - 1); v <= Math.min(side - 1, y + 1); v++)
      for (let u = Math.max(0, x - 1); u <= Math.min(side - 1, x + 1); u++, n++) sum += of[(v * side + u) * stride + c]!;
    return sum / n;
  };
  /** The third lowest of the nine: a kerb or a shadow's edge is rough for a square or two, canopy for all of them. */
  const three = new Float32Array(9);
  const even = (at: number) => {
    const [x, y] = [at % side, Math.floor(at / side)];
    let n = 0;
    for (let v = Math.max(0, y - 1); v <= Math.min(side - 1, y + 1); v++) for (let u = Math.max(0, x - 1); u <= Math.min(side - 1, x + 1); u++) three[n++] = rough[v * side + u]!;
    const s = three.subarray(0, n).sort();
    return s[Math.min(2, n - 1)]!;
  };

  const trees = new Uint8Array(side * side);
  const water = new Uint8Array(side * side);
  const smooth = new Uint8Array(side * side);
  const spacing = land.across / (land.side - 1);
  for (let j = 0; j < side; j++) {
    if (j % 8 === 0) yield;
    for (let i = 0; i < side; i++) {
      const at = j * side + i;
      const [r, g, b] = [round(rgb, at, 3), round(rgb, at, 3, 1), round(rgb, at, 3, 2)];
      const bright = (r + g + b) / 3;
      const evenly = even(at);
      const broken = evenly / (bright + 0.04);
      // Of the trees that lasers measured at nine landfills in ten, 99 in 100 are not so, even in deep shade. Nine tenths
      // of a pond that was dug where trees had stood is.
      if (evenly < 0.03 && Math.min(r, b) - g > -0.02 * (bright + 0.02)) smooth[at] = 1;
      // From labelled spots at eight sites (ground.test.ts holds the check): in canopy the light varies by 0.28 to 0.6 of
      // its own brightness and what is lit is 0.10 to 0.36 greener than it is red. Pasture varies by 0.03 to 0.15.
      // Asphalt, parked cars, roofs, soil and waste stay under 0.08 on green.
      const [green, blue] = [round(lit, at, 2), round(lit, at, 2, 1)];
      const dark = 1 - smoothstep(0.38, 0.48, bright);
      // Leaves never shine like the paint of a car: of nearly 60,000 crowns that a laser measured in New York, Louisiana and
      // Pennsylvania, 98 in 100 have nothing brighter than 0.61 on them, and half of a car park has something over 0.56.
      const matt = 1 - smoothstep(0.61, 0.75, glint[at]!);
      let canopy = dark * matt * smoothstep(0.17, 0.25, broken) * smoothstep(0.08, 0.125, green) * smoothstep(-0.75, -0.6, blue);
      if (autumn) canopy = Math.max(canopy, (1 - smoothstep(0.33, 0.4, bright)) * smoothstep(0.27, 0.36, broken) * smoothstep(-0.12, -0.07, green) * smoothstep(-0.13, -0.08, blue));
      // A tree standing alone on pale ground is a dark spot greener than what is round it, and darker than all of it: a
      // road is dark the same way but runs on. By autumn it is no greener than a gas well or a parked truck, so the woods
      // are all that is planted from an autumn photograph.
      if (!autumn && canopy < 0.5 && i > 4 && j > 4 && i < side - 5 && j < side - 5) {
        let [own, ring, tint, about, least] = [0, 0, 0, 0, 9];
        for (const [u, v] of [[-4, 0], [4, 0], [0, -4], [0, 4], [-3, -3], [3, -3], [-3, 3], [3, 3]] as const) {
          const o = (at + v * side + u) * 3;
          const l = (rgb[o]! + rgb[o + 1]! + rgb[o + 2]!) / 3;
          ring += l / 8;
          least = Math.min(least, l);
          about += (rgb[o + 1]! - rgb[o]!) / (l + 0.05) / 8;
        }
        const o = at * 3;
        own = (rgb[o]! + rgb[o + 1]! + rgb[o + 2]!) / 3;
        tint = (rgb[o + 1]! - rgb[o]!) / (own + 0.05);
        const stark = smoothstep(0.55, 0.4, own / (ring + 0.02)) * smoothstep(0.45, 0.55, ring) * 0.09;
        canopy = Math.max(
          canopy,
          (1 - smoothstep(0.42, 0.5, own)) * (1 - smoothstep(0.62, 0.76, own / (ring + 0.02))) * (1 - smoothstep(0.78, 0.92, own / (least + 0.02))) *
            smoothstep(0.06, 0.12, tint - about + stark) * smoothstep(0.03, 0.08, tint + stark),
        );
      }
      trees[at] = Math.round(canopy * 255);
      // The survey leaves open water dead level. A roof or a road is level too, so it also has to be smooth and dark.
      const [x, y] = [Math.round(((i + 0.5) * PATCH) / spacing), Math.round(((j + 0.5) * PATCH) / spacing)];
      let [lo, hi] = [1e9, -1e9];
      for (let v = Math.max(0, y - 2); v <= Math.min(land.side - 1, y + 2); v++)
        for (let u = Math.max(0, x - 2); u <= Math.min(land.side - 1, x + 2); u++) {
          const h = land.z[v * land.side + u]!;
          if (h < lo) lo = h;
          if (h > hi) hi = h;
        }
      // Water takes the red out of the light. At the labelled spots it is 0.19 or more bluer than red, and none of the dry
      // ground that is level is, so a pond that shows its colour may be paler than one that doesn't.
      const blueish = smoothstep(0.08, 0.17, (b - r) / (bright + 0.01));
      const level = 1 - smoothstep(0.08, 0.22, hi - lo);
      const pale = 0.26 * blueish;
      water[at] = Math.round(255 * level * (1 - smoothstep(0.03, 0.055, rough[at]!)) * (1 - smoothstep(0.22 + pale, 0.34 + pale, bright)) * (1 - canopy));
    }
  }
  // For the same reason a patch of autumn woods has to be more than one crown wide. In summer a crown is enough, but a
  // parked car is not: it covers two squares at most.
  {
    const was = trees.slice();
    const [reach, least] = autumn ? [2, 9] : [1, 3];
    for (let j = 0; j < side; j++) {
      if (j % 32 === 0) yield;
      for (let i = 0; i < side; i++) {
        let sum = 0;
        for (let v = Math.max(0, j - reach); v <= Math.min(side - 1, j + reach); v++) for (let u = Math.max(0, i - reach); u <= Math.min(side - 1, i + reach); u++) if (was[v * side + u]! > 127) sum++;
        if (sum < least) trees[j * side + i] = 0;
      }
    }
  }
  // One dark square is a parked car or a shadow. Water comes in patches.
  const pools = new Uint8Array(water.length);
  for (let j = 2; j < side - 2; j++) {
    if (j % 32 === 0) yield;
    for (let i = 2; i < side - 2; i++) {
      let sum = 0;
      for (let v = -2; v <= 2; v++) for (let u = -2; u <= 2; u++) sum += water[(j + v) * side + i + u]!;
      pools[j * side + i] = smoothstep(110, 190, sum / 25) * 255;
    }
  }
  yield;
  // A field of corn is dark and smooth too, and in Illinois it is level to the decimetre for a hundred metres at a time.
  // But the survey gives each pond one height from bank to bank, and no field has that. A river falls as it goes, so a
  // piece that has more than one height is water if near half of it has the same one, and it is dark and less green than
  // blue. Of 349 pieces at 95 landfills that sorts out all but a few. A pond that is dropped by mistake still shows in the
  // photograph. A field that is kept by mistake is flooded.
  const patch = land.across / side;
  const height = (at: number) =>
    Math.round(land.z[Math.min(land.side - 1, Math.round(((Math.floor(at / side) + 0.5) * patch) / spacing)) * land.side + Math.min(land.side - 1, Math.round((((at % side) + 0.5) * patch) / spacing))]! * 10);
  const beside = (at: number) => [at % side ? at - 1 : -1, at % side < side - 1 ? at + 1 : -1, at - side, at + side].filter((o) => o >= 0 && o < side * side);
  const piece = new Int32Array(side * side);
  const wet = [false];
  for (let from = 0; from < pools.length; from++) {
    if (piece[from] || pools[from]! <= 127) continue;
    const own = wet.length;
    const all = [from];
    piece[from] = own;
    const heights = new Map<number, number>();
    let [r, g, b] = [0, 0, 0];
    for (let k = 0; k < all.length; k++) {
      const at = all[k]!;
      heights.set(height(at), (heights.get(height(at)) ?? 0) + 1);
      r += rgb[at * 3]!;
      g += rgb[at * 3 + 1]!;
      b += rgb[at * 3 + 2]!;
      for (const o of beside(at)) {
        if (piece[o] || pools[o]! <= 127) continue;
        piece[o] = own;
        all.push(o);
      }
    }
    const bright = (r + g + b) / 3 + 0.01 * all.length;
    const one = Math.max(...heights.values()) / all.length;
    const [green, blue] = [(g - r) / bright, (b - g) / bright];
    const deep = one > 0.44 && bright < 0.26 * all.length && blue > (green > 0.1 || green < -0.25 ? 0.5 : 0.15);
    // Levelled water, unless it is the red of ploughed soil, or green and so small that a field could be as level. By
    // October the corn is straw, and a pond whose height falls between two decimetres counts as well. But a lidar survey
    // levels only ponds of 2 acres (8,094 m²) and more, and a 1 m survey finds ploughed ground as level as any pond: on
    // the Texas coast a field is one height for 400 m² at a time. So a smaller piece has to look like water as well: as
    // dark as a pixel that is not blue must be to count at all (0.34), or as much bluer than red as water is at the
    // labelled spots (0.19). A pond the survey did not level is a decimetre higher in places, and one that is nine
    // tenths one height counts if it is both.
    const [dim, tinted] = [bright < 0.34 * all.length, (b - r) / bright >= 0.19];
    const level =
      green > 0.1 && !autumn
        ? one >= 0.985 && blue > -0.75 && all.length * patch * patch > 1500
        : (autumn ? one >= 0.6 : all.length * patch * patch > 8094 ? one >= 0.97 : (one >= 0.97 && (dim || tinted)) || (one >= 0.9 && dim && tinted)) && (green > -0.25 || one === 1);
    wet.push(deep || level);
  }
  yield;
  for (let j = 0; j < side; j++)
    for (let i = 0; i < side; i++) {
      const at = j * side + i;
      if (!pools[at]) continue;
      // The soft rim of a piece goes with it.
      let keep = wet[piece[at]!]!;
      if (!piece[at]) for (let v = Math.max(0, j - 2); v <= Math.min(side - 1, j + 2); v++) for (let u = Math.max(0, i - 2); u <= Math.min(side - 1, i + 2); u++) keep ||= wet[piece[v * side + u]!]!;
      if (!keep) pools[at] = 0;
      // A crown that leans out over a pond is rooted on its bank.
      else if (pools[at]! > 127) trees[at] = 0;
    }
  // That was read on the scale its limits were measured on. It is drawn on one that is nearer the truth. In a desert at
  // noon nothing is black: haze lifts the dark end past 80 in only one of these photographs in twenty. And where the
  // darkest thing is a crop and not a shadow, green's dark end lies too high and the soil turns mauve. Nothing on the
  // ground is less green than it is both red and blue, so that end is lowered until 19 parts in 20 aren't, and the
  // rest, such as a black pond with a violet sheen, is drawn grey.
  const dark = black.map((v) => Math.min(90, v)) as typeof black;
  yield;
  // Sorted as numbers without a call per comparison: at 1,600 pixels a side that was 38 ms in one go.
  const greens = new Float64Array(Math.ceil((size * size) / 16));
  let n = 0;
  for (let i = 0; i < size * size * 4; i += 64) {
    const least = Math.min((pixels[i]! - dark[0]) / (white[0] - dark[0]), (pixels[i + 2]! - dark[2]) / (white[2] - dark[2]));
    if (least > 0.1 && least < 0.85) greens[n++] = (pixels[i + 1]! - least * white[1]) / (1 - least);
  }
  yield;
  const most = greens.subarray(0, n).sort();
  if (most.length) dark[1] = Math.max(0, Math.min(dark[1], most[Math.floor(most.length / 20)]!));
  yield;
  for (let i = 0; i < rgb.length; i++) {
    const c = i % 3;
    rgb[i] = (black[c]! + rgb[i]! * (white[c]! - black[c]!) - dark[c]!) / (white[c]! - dark[c]!);
  }
  for (let i = 0; i < rgb.length; i += 3) rgb[i + 1] = Math.max(rgb[i + 1]!, Math.min(rgb[i]!, rgb[i + 2]!));
  return { side, trees, water: pools, smooth, rgb, black: dark, white };
}

/* ════════════════════════ What grows there ════════════════════════ */

export interface Crown {
  x: number;
  z: number;
  /** Metres: the crown's radius and the tree's height. */
  radius: number;
  height: number;
  kind: Kind;
  /** The canopy's colour there in the photograph, 0 to 1. */
  tint: [number, number, number];
  /** How bright it is there for a tree of its sort, leaves or needles. 1 is the middle of the photograph's canopy. */
  shade: number;
  /** Which way it is turned, radians. */
  yaw: number;
  /** What it was drawn in from afar, against its kind's own color. A tree one goes up to keeps it. */
  color?: [number, number, number];
  /** Set on a tree that a laser survey found there. */
  found?: true;
}
/**
 * No crown is brighter than this in a photograph. In five Texas stands it holds 99 in 100 of the trees that a laser
 * measured, and only 5 in 100 where a wood has since made way for apartments.
 */
const SHADE = 0.42;
/**
 * How far green stands above red and blue, as a share of all three, on a crown that few pulses got into. It keeps 97 in 100
 * of the live oaks round the Olinda Alpha landfill in California, and nothing on its benches or among its tanks.
 */
const LEAFY = 0.1;
const trees = (count: string) => ` Trees: all ${count} stand where a USGS laser survey found them, at their measured heights.`;
/** What a scene adds to its sources when a survey found its trees. */
export const credit = ({ found }: Dressed) => (found ? trees(found.toLocaleString("en-US")) : "");
/**
 * What the credit's room in a scene's source line holds, for a survey of so many trees: the credit for all of them. A
 * scene gives no more trees than its survey found, and seldom so many fewer that the count loses a digit, and the
 * count's figures are all as wide (stage.css), so the room is as long as the credit will be. The room (class "held")
 * draws it unseen from its data-room, so that it is no text of the page. A screen can take the line onto another row
 * for it, so it is there from the first, in the page as built and when a scene writes the line afresh: the panels above
 * then stay where they are when the trees come.
 */
export const held = (surveyed: number) => trees(surveyed.toLocaleString("en-US"));
/** Holds the credit's room at the end of a source line, and returns it. */
export const holdCredit = (line: Element, surveyed: number) => {
  const room = document.createElement("span");
  room.className = "held";
  room.dataset.room = held(surveyed);
  line.append(room);
  return room;
};
/**
 * Puts the credit in its room, to be seen, or takes the room away when there is none to give. A room already given its
 * credit, or gone with a line written afresh, is left.
 */
export const putCredit = (room: Element | null | undefined, wood: Dressed | false | undefined) => {
  if (!room?.isConnected || !room.classList.contains("held")) return;
  const said = wood ? credit(wood) : "";
  if (!said) return room.remove();
  room.removeAttribute("data-room");
  room.textContent = said;
  room.className = "credit";
};
/** How many trees a photograph was given, and how many of them a laser found. */
export interface Dressed {
  trees: number;
  found: number;
}
/**
 * How much of the photograph's differences in brightness a drawn tree keeps: between one 15 m of canopy and the next, and
 * between one crown and the canopy round it. In photographs of New York, Oregon and Louisiana the sunlit side of a crown
 * varies by 0.45 to 0.63 (standard deviation of the natural logarithm) among its neighbours, and stands by 0.28 to 0.35.
 * Much of the first is neighbours' shadow, which the drawn trees cast for themselves.
 */
const KEPT = { stand: 0.75, crown: 0.3 };
/**
 * A tree on every patch of canopy, no more than `most` in all. Each crown is as wide as the canopy around it allows, up
 * to its species' own width, and neighbours touch and overlap the way they do in a closed stand. The widest come first and
 * younger, shorter ones fill the gaps they leave. Where that would be too many to draw, every tree is a little wider and
 * there are fewer of them.
 *
 * Where a laser survey has `found` the trees, they are the ones it met, each in its place, at its height and as wide as its
 * crown, and there are no others. The photograph says what kind each tree is. It is from another year, so it also leaves
 * out any whose place is too bright for a crown by then, and it tells live oaks and orchards from roofs.
 */
export const crowns = (c: Cover, local: Kind[], across: number, most: number, seed = 5, found?: Found[]): Crown[] => finish(planting(c, local, across, most, seed, found));
/** The same in short steps, for `slowly`. */
export function* planting(c: Cover, local: Kind[], across: number, most: number, seed = 5, found?: Found[]): Generator<void, Crown[]> {
  const limit = Math.floor(most);
  if (!(limit > 0)) return [];
  const { side, trees, rgb } = c;
  const roll = rng(seed);
  const patch = across / side;
  // Metres from each square of canopy to the nearest square that isn't, by two sweeps of a chamfer.
  const room = new Float32Array(side * side);
  const [near, far] = [patch, patch * Math.SQRT2];
  let wooded = 0;
  for (let i = 0; i < room.length; i++) {
    room[i] = trees[i]! > 118 ? 1e6 : 0;
    if (room[i]) wooded++;
  }
  const relax = (at: number, x: number, y: number, d: number) => {
    if (x < 0 || y < 0 || x >= side || y >= side) return;
    room[at] = Math.min(room[at]!, room[y * side + x]! + d);
  };
  const [before, after] = [
    [[-1, 0, near], [0, -1, near], [-1, -1, far], [1, -1, far]],
    [[1, 0, near], [0, 1, near], [1, 1, far], [-1, 1, far]],
  ] as const;
  for (let y = 0; y < side; y++) {
    if (y % 128 === 127) yield;
    for (let x = 0; x < side; x++) {
      const at = y * side + x;
      if (room[at]) for (const [u, v, d] of before) relax(at, x + u, y + v, d);
    }
  }
  for (let y = side - 1; y >= 0; y--) {
    if (y % 128 === 0) yield;
    for (let x = side - 1; x >= 0; x--) {
      const at = y * side + x;
      if (room[at]) for (const [u, v, d] of after) relax(at, x + u, y + v, d);
    }
  }
  /** The canopy's colour over 15 m or so: one square may be all shadow. */
  const around = (at: number): [number, number, number] => {
    const sum = [0, 0, 0];
    let n = 0;
    const [x, y] = [at % side, Math.floor(at / side)];
    for (let v = Math.max(0, y - 2); v <= Math.min(side - 1, y + 2); v++)
      for (let u = Math.max(0, x - 2); u <= Math.min(side - 1, x + 2); u++) {
        const o = v * side + u;
        if (!room[o]) continue;
        for (let c = 0; c < 3; c++) sum[c]! += rgb[o * 3 + c]!;
        n++;
      }
    return n ? (sum.map((v) => v / n) as [number, number, number]) : [rgb[at * 3]!, rgb[at * 3 + 1]!, rgb[at * 3 + 2]!];
  };
  // Needles are darker than leaves in the same light: rank the canopy's brightness to tell them apart.
  const shades = new Uint32Array(256);
  const bright = (at: number) => (rgb[at * 3]! + rgb[at * 3 + 1]! * 1.4 + rgb[at * 3 + 2]!) / 3.4;
  for (let i = 0; i < room.length; i++) if (room[i]) shades[Math.min(255, Math.floor(bright(i) * 512))]!++;
  const rank = new Float32Array(256);
  let sum = 0;
  for (let v = 0; v < 256; v++) {
    rank[v] = (sum + shades[v]! / 2) / Math.max(1, wooded);
    sum += shades[v]!;
  }
  const usual = local.reduce((s, k) => s + k.crown * k.share, 0) / local.reduce((s, k) => s + k.share, 0);
  // A stand of crowns `usual` wide that overlap by a quarter holds about one tree to every 2.6 radii squared.
  const expect = (wooded * patch * patch) / (2.6 * usual * usual);
  let wider = Math.max(1, Math.sqrt(expect / limit));

  const out: Crown[] = [];
  let bins: Crown[][] = [];
  let [bin, cols] = [0, 0];
  const lay = () => {
    bin = 12 * wider;
    cols = Math.ceil(across / bin);
    bins = Array.from({ length: cols * cols }, () => []);
  };
  lay();
  const light = ([r, g, b]: [number, number, number]) => Math.log(0.02 + 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b));
  /** Which of the local kinds that `fit`, given how dark this canopy is for the photograph. */
  const which = (at: number, fit: Kind[]): Kind => {
    const pale = rank[Math.min(255, Math.floor(bright(at) * 512))]!;
    const weight = (k: Kind) => k.share * (needles(k) ? 1.35 - pale : 0.35 + pale);
    let draw = roll() * fit.reduce((s, k) => s + weight(k), 0);
    return fit.find((k) => (draw -= weight(k)) <= 0) ?? fit.at(-1)!;
  };
  /** A tree at a place in metres from the corner, over the square of the photograph that shows it. */
  const stand = (at: number, x: number, z: number, radius: number, height: number, kind: Kind): Crown => {
    const tint = around(at);
    const wood = light(tint);
    const shade = KEPT.stand * wood + KEPT.crown * (light([rgb[at * 3]!, rgb[at * 3 + 1]!, rgb[at * 3 + 2]!]) - wood);
    const tree = { x: x - across / 2, z: z - across / 2, radius, height, kind, tint, shade, yaw: roll() * 6.283 };
    out.push(tree);
    bins[Math.min(cols - 1, Math.floor(z / bin)) * cols + Math.min(cols - 1, Math.floor(x / bin))]!.push(tree);
    return tree;
  };
  /** Needles stand where the canopy is dark and are drawn darker for it already, so each sort has a middle of its own. */
  const shaded = () => {
    for (const dark of [true, false]) {
      const sort = out.filter((t) => needles(t.kind) === dark);
      const middle = sort.reduce((a, t) => a + t.shade, 0) / Math.max(1, sort.length);
      for (const t of sort) t.shade = Math.min(1.9, Math.max(0.45, Math.exp(t.shade - middle)));
    }
    return out;
  };

  if (found) {
    /** The square of the photograph that shows a tree, unless what is there now is too bright or too smooth for one, or is water. */
    const shown = ({ x, y, shut }: Found): number | undefined => {
      const [i, j] = [x, y].map((v) => Math.min(side - 1, Math.floor(v / patch))) as [number, number];
      // A tall tree leans in a picture taken from one side, so two of the five squares round its place are enough.
      const near = [[0, 0], [1, 0], [-1, 0], [0, 1], [0, -1]].map(([u, v]) => Math.min(side - 1, Math.max(0, j + v!)) * side + Math.min(side - 1, Math.max(0, i + u!)));
      const gray = (at: number) => (rgb[at * 3]! + rgb[at * 3 + 1]! + rgb[at * 3 + 2]!) / 3;
      const [first, second] = near.sort((a, b) => gray(a) - gray(b)) as [number, number];
      const own = j * side + i;
      const green = (at: number) => (2 * rgb[at * 3 + 1]! - rgb[at * 3]! - rgb[at * 3 + 2]!) / (3 * gray(at) + 0.05);
      if (shut && near.filter((at) => room[at]).length < 4 && (green(first) + green(second)) / 2 < LEAFY) return;
      return gray(second) > SHADE || c.water[own]! > 127 || c.smooth[own] ? undefined : first;
    };
    // Nothing that grows there is taller than a quarter over its kind's usual height: that is a mast or a pylon.
    const real: (Found & { at: number; fit: Kind[] })[] = [];
    for (const [n, t] of found.entries()) {
      if (n % 2048 === 2047) yield;
      const at = shown(t);
      const tall = local.filter((k) => t.height <= k.height * 1.25);
      // A spruce never spreads like an oak: of those, the kinds that grow a crown so wide, if there are any.
      const wide = tall.filter((k) => t.radius <= k.crown * 1.5);
      const fit = wide.length ? wide : tall;
      if (at !== undefined && fit.length) real.push({ ...t, at, fit });
    }
    // Surveys arrive in rows. Sample without replacement across the whole
    // square so the last row has the same chance as the first.
    wider = Math.max(1, Math.sqrt(real.length / limit));
    lay();
    for (const [n, t] of real.entries()) {
      if (out.length === limit) break;
      if (n % 1024 === 0) yield;
      if (roll() * (real.length - n) < limit - out.length) stand(t.at, t.x, t.y, t.radius * wider, t.height, which(t.at, t.fit)).found = true;
    }
    // What it passed over is a crop, brush or a shadow, however much it looks like a wood from above.
    return shaded();
  }

  const canopy: number[] = [];
  for (let i = 0; i < room.length; i++) if (room[i]) canopy.push(i);
  if (!canopy.length) return out;
  const tries = Math.round((canopy.length * patch * patch) / (0.2 * usual * usual * wider * wider)) + 2000;
  for (let t = 0; t < tries && out.length < limit; t++) {
    if (t % 1024 === 0) yield;
    const at = canopy[Math.floor(roll() * canopy.length)]!;
    const x = ((at % side) + roll()) * patch;
    const z = (Math.floor(at / side) + roll()) * patch;
    const best = which(at, local);
    const least = 0.82 - 0.44 * (t / tries);
    const radius = Math.min(best.crown * wider * (least + (1.14 - least) * roll()), room[at]! * 0.85 + 1.1);
    if (radius < 1.3) continue;
    const [cx, cz] = [Math.min(cols - 1, Math.floor(x / bin)), Math.min(cols - 1, Math.floor(z / bin))];
    let clear = true;
    for (let v = Math.max(0, cz - 1); clear && v <= Math.min(cols - 1, cz + 1); v++)
      for (let u = Math.max(0, cx - 1); clear && u <= Math.min(cols - 1, cx + 1); u++)
        for (const o of bins[v * cols + u]!) if ((o.x + across / 2 - x) ** 2 + (o.z + across / 2 - z) ** 2 < (0.74 * (o.radius + radius)) ** 2) { clear = false; break; }
    if (!clear) continue;
    const size = Math.min(1, radius / (best.crown * wider * 0.94));
    // A crown with less room belongs to a younger tree. Height keeps up with width better than in proportion.
    stand(at, x, z, radius, best.height * (0.82 + 0.3 * roll()) * size ** 0.6, best);
  }
  return shaded();
}

/** Height at a point, between the samples. */
export function heightAt(land: Land, x: number, z: number): number {
  const n = land.side - 1;
  const [u, v] = [Math.min(n - 1e-4, Math.max(0, (x / land.across + 0.5) * n)), Math.min(n - 1e-4, Math.max(0, (z / land.across + 0.5) * n))];
  const [i, j] = [Math.floor(u), Math.floor(v)];
  const [a, b] = [u - i, v - j];
  const at = j * land.side + i;
  return (land.z[at]! * (1 - a) + land.z[at + 1]! * a) * (1 - b) + (land.z[at + land.side]! * (1 - a) + land.z[at + land.side + 1]! * a) * b;
}

/** Which way a ray meets the ground, in the land's own metres, or nothing where it passes over. */
export function meet(land: Land, from: THREE.Vector3, along: THREE.Vector3): THREE.Vector3 | undefined {
  const half = land.across / 2;
  // Walk only the part of the ray that is over the square.
  let [t0, t1] = [0, 1e6];
  for (const k of ["x", "z"] as const) {
    if (Math.abs(along[k]) < 1e-9) {
      if (Math.abs(from[k]) > half) return;
      continue;
    }
    const [a, b] = [(-half - from[k]) / along[k], (half - from[k]) / along[k]];
    t0 = Math.max(t0, Math.min(a, b));
    t1 = Math.min(t1, Math.max(a, b));
  }
  if (t0 > t1) return;
  const over = (t: number) => from.y + along.y * t - heightAt(land, from.x + along.x * t, from.z + along.z * t);
  if (over(t0) < 0) return;
  const step = land.across / (land.side - 1) / Math.max(0.2, Math.hypot(along.x, along.z));
  for (let t = t0 + step; t <= t1 + step; t += step) {
    if (over(Math.min(t, t1)) > 0) continue;
    let [a, b] = [t - step, Math.min(t, t1)];
    for (let i = 0; i < 18; i++) {
      const m = (a + b) / 2;
      if (over(m) > 0) a = m;
      else b = m;
    }
    return from.clone().addScaledVector(along, b);
  }
  return;
}

/* ════════════════════════ Water on the ground ════════════════════════ */

export interface Course {
  /** Points down the course, metres, and what drains through each, square metres. */
  pts: [x: number, z: number][];
  area: number[];
}
/**
 * The drainage paths the engine found on its 25 m grid, laid into the finer ground: each point moves to the bottom of
 * whatever gully it is beside, and a course is one unbroken run from where it starts to where it joins a bigger one.
 */
export function courses(land: Land, below: number[], uphill: number[], grid: number, least: number): Course[] {
  const cell = land.across / (grid - 1);
  const inside = new Set(uphill);
  const through = new Float32Array(grid * grid).fill(1);
  for (let n = uphill.length - 1; n >= 0; n--) {
    const i = uphill[n]!;
    if (below[i]! >= 0) through[below[i]!]! += through[i]!;
  }
  const lowest = (x: number, z: number, reach: number, nx = 0, nz = 0): [number, number] => {
    let best: [number, number] = [x, z];
    let h = heightAt(land, x, z);
    const half = land.across / 2;
    const look = (u: number, v: number) => {
      if (Math.abs(u) > half || Math.abs(v) > half) return;
      const at = heightAt(land, u, v) + 0.012 * Math.hypot(u - x, v - z);
      if (at < h) [h, best] = [at, [u, v]];
    };
    if (nx || nz) for (let k = -4; k <= 4; k++) look(x + (nx * reach * k) / 4, z + (nz * reach * k) / 4);
    else for (let a = 0; a < 12; a++) for (const r of [0.5, 1]) look(x + Math.cos((a * Math.PI) / 6) * reach * r, z + Math.sin((a * Math.PI) / 6) * reach * r);
    return best;
  };
  const nodes = new Map<number, [number, number]>();
  const node = (i: number) => {
    let p = nodes.get(i);
    if (!p) nodes.set(i, (p = lowest(((i % grid) / (grid - 1) - 0.5) * land.across, (Math.floor(i / grid) / (grid - 1) - 0.5) * land.across, cell * 0.36)));
    return p;
  };
  // Follow the largest tributary up from every end, so the trunk is one course and each branch another.
  const from = new Map<number, number[]>();
  for (const i of uphill) if (through[i]! >= least && below[i]! >= 0) from.set(below[i]!, [...(from.get(below[i]!) ?? []), i]);
  const out: Course[] = [];
  const ends = uphill.filter((i) => through[i]! >= least && (below[i]! < 0 || !inside.has(below[i]!)));
  const todo: { at: number; to?: number }[] = ends.map((at) => ({ at }));
  while (todo.length) {
    const { at, to } = todo.pop()!;
    const run = to === undefined ? [at] : [to, at];
    for (let i = at; ; ) {
      const ups = (from.get(i) ?? []).filter((u) => u !== i).sort((a, b) => through[b]! - through[a]!);
      if (!ups.length) break;
      for (const other of ups.slice(1)) todo.push({ at: other, to: i });
      i = ups[0]!;
      run.push(i);
    }
    if (run.length < 2) continue;
    run.reverse();
    const pts: [number, number][] = [];
    const area: number[] = [];
    run.forEach((i, k) => {
      const p = node(i);
      pts.push(p);
      area.push(through[i]! * cell * cell);
      const next = run[k + 1];
      if (next === undefined) return;
      const q = node(next);
      const d = Math.hypot(q[0] - p[0], q[1] - p[1]) || 1;
      for (const t of [0.25, 0.5, 0.75]) {
        pts.push(lowest(p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t, cell * 0.26, -(q[1] - p[1]) / d, (q[0] - p[0]) / d));
        area.push(through[i]! * cell * cell);
      }
    });
    // Two passes of averaging take the corners off without leaving the gully.
    for (let pass = 0; pass < 2; pass++)
      for (let i = 1; i < pts.length - 1; i++) pts[i] = [(pts[i - 1]![0] + pts[i]![0] * 2 + pts[i + 1]![0]) / 4, (pts[i - 1]![1] + pts[i]![1] * 2 + pts[i + 1]![1]) / 4];
    out.push({ pts, area });
  }
  return out;
}

export interface Strip {
  pts: [x: number, z: number][];
  /** Metres, for each point. */
  half: number[];
}
/**
 * Strips laid on the ground, for streams and roads. Attributes: `aSide` runs −1 to 1 across, `aAlong` is metres from the
 * start, `aOut` the direction across, `aHalf` half the width and `aFall` the slope down the strip.
 */
export function strips(land: Land, runs: Strip[], lift: number, level = false): THREE.BufferGeometry {
  const pos: number[] = [];
  const side: number[] = [];
  const along: number[] = [];
  const out: number[] = [];
  const half: number[] = [];
  const fall: number[] = [];
  const index: number[] = [];
  for (const { pts, half: w } of runs) {
    let far = 0;
    pts.forEach(([x, z], i) => {
      const [a, b] = [pts[Math.max(0, i - 1)]!, pts[Math.min(pts.length - 1, i + 1)]!];
      const d = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
      const [nx, nz] = [-(b[1] - a[1]) / d, (b[0] - a[0]) / d];
      if (i) far += Math.hypot(x - pts[i - 1]![0], z - pts[i - 1]![1]);
      const drop = (heightAt(land, a[0], a[1]) - heightAt(land, b[0], b[1])) / d;
      const mid = heightAt(land, x, z);
      const n = pos.length / 3;
      for (const s of [-1, 0, 1]) {
        const [px, pz] = [x + nx * s * w[i]!, z + nz * s * w[i]!];
        const h = heightAt(land, px, pz);
        // A road is graded level across; a stream lies on whatever is there.
        pos.push(px, (level ? Math.max(mid, h) : h) + lift, pz);
        side.push(s);
        along.push(far);
        out.push(nx, nz);
        half.push(w[i]!);
        fall.push(Math.max(0, drop));
      }
      if (i < pts.length - 1) for (const k of [0, 1]) index.push(n + k, n + k + 1, n + k + 3, n + k + 1, n + k + 4, n + k + 3);
    });
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute("aSide", new THREE.Float32BufferAttribute(side, 1));
  g.setAttribute("aAlong", new THREE.Float32BufferAttribute(along, 1));
  g.setAttribute("aOut", new THREE.Float32BufferAttribute(out, 2));
  g.setAttribute("aHalf", new THREE.Float32BufferAttribute(half, 1));
  g.setAttribute("aFall", new THREE.Float32BufferAttribute(fall, 1));
  g.setIndex(index);
  g.computeVertexNormals();
  return g;
}

/* ════════════════════════ Rain ════════════════════════ */

/** Marshall and Palmer (1948): how fast drop counts fall off with size, per millimetre, at a rain rate in mm/h. */
export const slope = (rate: number) => 4.1 * Math.max(rate, 0.05) ** -0.21;
/** Drops wider than `least` mm in a cubic metre of air. */
export const dropsPerCubicMetre = (rate: number, least: number) => (8000 / slope(rate)) * Math.exp(-slope(rate) * least);
/** Terminal speed, m/s, of a drop so many millimetres wide (Atlas, Srivastava and Sekhon 1973). */
export const fallSpeed = (mm: number) => Math.max(0, 9.65 - 10.3 * Math.exp(-0.6 * mm));
/** Share of the light lost over so many metres of that rain. Every drop takes out twice its own cross-section. */
export const veil = (rate: number, metres: number) => 1 - Math.exp((-8000e-6 * Math.PI * metres) / slope(rate) ** 3);

/* ════════════════════════ Drawing it ════════════════════════ */

export const NOISE = `
float gHash(vec2 p){ p = fract(p * vec2(.1031, .1030)); p += dot(p, p.yx + 33.33); return fract((p.x + p.y) * p.x); }
float gNoise(vec2 p){ vec2 i = floor(p), f = fract(p); f = f*f*(3.-2.*f); return mix(mix(gHash(i), gHash(i+vec2(1,0)), f.x), mix(gHash(i+vec2(0,1)), gHash(i+vec2(1,1)), f.x), f.y); }
/* A surface's normal, bent by a height that changes from pixel to pixel. */
vec3 gBend(vec3 p, vec3 n, float h){ vec3 sx = dFdx(p), sy = dFdy(p); vec3 a = cross(sy, n), b = cross(n, sx); float d = dot(sx, a); return normalize(abs(d) * n - sign(d) * (dFdx(h) * a + dFdy(h) * b)); }`;
const LAND = `
uniform highp sampler2D uLandA; uniform highp sampler2D uLandB; uniform float uMorph; uniform float uSide; uniform float uAcross;
float gLand(ivec2 p){ p = clamp(p, ivec2(0), ivec2(int(uSide) - 1)); return mix(texelFetch(uLandA, p, 0).r, texelFetch(uLandB, p, 0).r, uMorph); }`;

/** What the photograph shows, drawn finer than it was taken. */
const CLOSE = `
uniform float uAcross;
vec3 gSeen(vec2 m, float level){
  vec3 c = clamp((textureLod(uPhoto, m, level).rgb - uBlack) / (uWhite - uBlack), 0., 1.15);
  /* Nothing on the ground is less green than it is both red and blue. */
  return vec3(c.r, max(c.g, min(c.r, c.b)), c.b);
}
/* The nearest of some scattered mounds: how high it stands here, and a number of its own. */
vec2 gMound(vec2 p){
  vec2 i = floor(p), f = fract(p);
  float best = 9., own = 0.;
  for (int y = -1; y < 2; y++) for (int x = -1; x < 2; x++) {
    vec2 g = vec2(x, y), k = i + g;
    vec2 d = g + vec2(gHash(k), gHash(k + 57.)) - f;
    float away = dot(d, d) / (.45 + .75 * gHash(k + 11.));
    if (away < best) { best = away; own = gHash(k + 23.); }
  }
  return vec2(max(0., 1. - best * 1.5), own);
}
/* The photograph at a place, with its borders sharp again. The grass comes out as 1 where it is turf and 0 where it is earth or stone. */
vec3 gClose(vec2 m, vec2 at, out float grass){
  /* What the photograph blurs over three metres is really ragged: grass creeps in here, stones spill out there. */
  vec2 stray = vec2(gNoise(at * .5), gNoise(at * .5 + 19.)) * 2.2 + vec2(gNoise(at * 1.6 + 3.), gNoise(at * 1.6 + 41.)) * 1.2
    + vec2(gNoise(at * 4.7), gNoise(at * 4.7 + 13.)) * .5 - 1.95;
  vec2 to = m + stray / uAcross;
  vec3 here = gSeen(to, 0.);
  vec3 sharp = clamp(here + (here - gSeen(m, 2.2)) * .7, 0., 1.15);
  float l = dot(sharp, vec3(.333));
  /* How green it is, as a share of its brightness: turf is well above bare earth, stone and concrete. */
  float green = (sharp.g - .5 * (sharp.r + sharp.b)) / (3. * l + .05);
  grass = smoothstep(.012, .034, green + (gNoise(at * 2.6) - .5) * .02 - .05 * smoothstep(.5, .8, l));
  /* A pixel half on each is the hue of neither. Each side keeps its own. */
  vec3 stone = mix(sharp, vec3(1.05, 1., .92) * l, .6);
  vec3 turf = vec3(sharp.rg, min(sharp.b, .72 * sharp.g));
  turf *= min(1., .5 / max(.01, dot(turf, vec3(.333))));
  /* A shadow in the photograph fell from something that casts its own here, so what lies in it is lit again. */
  float dark = 1. - smoothstep(.05, .15, l);
  grass = max(grass, dark);
  turf = mix(turf, vec3(.18, .27, .1), dark);
  return mix(stone, turf, grass);
}`;

/** What lies under the soil, by state: three colours of bed, and how far it is rock rather than sand and clay. */
function beds(state: string): { rock: [string, string, string]; hard: number } {
  if (state === "FL") return { rock: ["#c9bfa6", "#b3a78c", "#d8d1bd"], hard: 0.8 };
  if (["AZ", "NM", "UT", "NV", "CO", "WY"].includes(state)) return { rock: ["#a5704c", "#8c5a41", "#c49d74"], hard: 1 };
  if (["LA", "MS", "DE", "NJ"].includes(state)) return { rock: ["#8d7d62", "#6f6a5e", "#a8946f"], hard: 0.25 };
  if (["TX", "OK", "KS", "MO", "KY", "TN", "IN", "IL", "IA"].includes(state)) return { rock: ["#9b9079", "#7d766a", "#b8ab90"], hard: 0.95 };
  if (["CA", "OR", "WA", "ID", "HI", "AK", "MT"].includes(state)) return { rock: ["#6d675e", "#565451", "#83796a"], hard: 1 };
  return { rock: ["#77736a", "#5b5a57", "#958b78"], hard: 1 };
}

/** Colour laid over the ground and everything growing on it: `vec3 gOver(vec3 colour, vec2 map, vec3 at)`, `at` in metres. */
export interface Overlay {
  uniforms: Record<string, THREE.IUniform>;
  glsl: string;
}
export interface GroundOptions {
  /** Whose graphics card photographs the trees. Nothing grows without it. */
  renderer?: THREE.WebGLRenderer;
  /** Scene units across the square. */
  span: number;
  /** Most trees to draw. */
  most: number;
  /** Draws every second sample, for small screens. */
  coarse?: boolean;
  /** Metres of earth shown under the lowest point. */
  depth?: number;
  overlay?: Overlay;
  /** Grows the trees nearest the place that `near` names, at most so many of them, and says so once they stand. */
  grow?: { most: number; trees: (spots: Placement[]) => Promise<Forest>; done: () => void };
  /** Stands grass where the photograph shows turf, within `reach` metres of that place and wherever `where` allows it. */
  turf?: { reach: number; density: number; where: (x: number, z: number) => boolean };
}
/** Level ground for something to stand on, in metres. */
export interface Pad {
  x: number;
  z: number;
  radius: number;
}
/** How steep a cut or a filled bank is left: one up for two and a half along. */
const BANK = 2.5;
/** Ground with level pads in it, and the height each pad came out at: that of the ground it replaces, on average. */
export function graded(land: Land, pads: Pad[]): { z: Float32Array; heights: number[] } {
  const z = land.z.slice();
  const cell = land.across / (land.side - 1);
  const near = (p: Pad, reach: number, fn: (at: number, away: number) => void) => {
    const [ci, cj] = [(p.x / land.across + 0.5) * (land.side - 1), (p.z / land.across + 0.5) * (land.side - 1)];
    const n = reach / cell;
    for (let j = Math.max(0, Math.ceil(cj - n)); j <= Math.min(land.side - 1, Math.floor(cj + n)); j++)
      for (let i = Math.max(0, Math.ceil(ci - n)); i <= Math.min(land.side - 1, Math.floor(ci + n)); i++) fn(j * land.side + i, Math.hypot(i - ci, j - cj) * cell);
  };
  const heights = pads.map((p) => {
    let [sum, n] = [0, 0];
    near(p, p.radius, (at, away) => {
      if (away > p.radius) return;
      sum += land.z[at]!;
      n++;
    });
    const h = n ? sum / n : heightAt(land, p.x, p.z);
    near(p, p.radius + 90, (at, away) => {
      const give = Math.max(0, away - p.radius) / BANK;
      z[at] = Math.min(h + give, Math.max(h - give, z[at]!));
    });
    return h;
  });
  return { z, heights };
}
export interface Ground {
  /** In scene units. */
  group: THREE.Group;
  /** Whatever goes in here is measured in metres, from the middle of the square and up from its lowest point. */
  metres: THREE.Group;
  /** The ground as it is drawn now: graded, and as far towards the second surface as `morph` has it. */
  land: Land;
  /** Scene units to a metre. */
  readonly unit: number;
  cover: Cover | undefined;
  trees: Crown[];
  /** 0 dry to 1 soaked. */
  wet: THREE.IUniform<number>;
  /** New ground. `later` is a second surface for `morph` to move towards. Any photograph and trees go. */
  set(land: Land, state: string, later?: Float32Array): void;
  morph(t: number): void;
  /** Levels a round pad for each of these, cutting into the slope above it and filling below. The earlier pads go. */
  grade(pads: Pad[]): void;
  /**
   * Puts a photograph on the ground and plants what it shows, or the trees a laser found there if `trees` names their file.
   * The photograph goes on as soon as it is read, and `shown` is called then; the trees rise once they are planted.
   * Tells which it did, or false if the photograph can't be had or newer ground came first.
   */
  dress(url: string, state: string, at: [lon: number, lat: number], how?: { autumn?: boolean; trees?: string; shown?: () => void }): Promise<false | Dressed>;
  /** Fells the trees where `stands` says no, given each trunk's place and crown radius in metres. */
  thin(stands: (x: number, z: number, radius: number) => boolean): void;
  /** Draws the trees within `reach` metres of a place in full, instead of as they look from far off. */
  near(x: number, z: number, reach: number): void;
  /** Scene height at a scene position, and where a ray meets the ground. */
  high(x: number, z: number): number;
  hit(ray: THREE.Ray): THREE.Vector3 | undefined;
  /** Fades a new photograph in, then the trees on it, and moves the trees near the camera, once a frame. */
  step(dt: number): void;
}

const linear = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
const NOTHING: Overlay = { uniforms: {}, glsl: "vec3 gOver(vec3 c, vec2 map, vec3 at){ return c; }" };
export function makeGround(o: GroundOptions): Ground {
  const group = new THREE.Group();
  const metres = new THREE.Group();
  group.add(metres);
  const over = o.overlay ?? NOTHING;
  const depth = o.depth ?? 70;
  const lands = (z: Float32Array, side: number) => {
    const t = new THREE.DataTexture(z.slice() as Float32Array<ArrayBuffer>, side, side, THREE.RedFormat, THREE.FloatType);
    t.needsUpdate = true;
    return t;
  };
  const blank = new THREE.DataTexture(new Uint8Array([0, 0, 0, 255]), 1, 1);
  blank.needsUpdate = true;
  const u = {
    uLandA: { value: lands(new Float32Array(4), 2) as THREE.Texture },
    uLandB: { value: lands(new Float32Array(4), 2) as THREE.Texture },
    uMorph: { value: 0 },
    uSide: { value: 2 },
    uAcross: { value: 1 },
    uRelief: { value: 1 },
    uUnit: { value: 1 },
    uPhoto: { value: blank as THREE.Texture },
    uCover: { value: blank as THREE.Texture },
    uShown: { value: 0 },
    /** The trees and the shade under them, which come after the photograph: 0 to 1. */
    uWoods: { value: 0 },
    uWet: { value: 0 },
    uBlack: { value: new THREE.Vector3() },
    uWhite: { value: new THREE.Vector3(1, 1, 1) },
    uGain: { value: 1 },
    uFloor: { value: -depth },
    uRockA: { value: new THREE.Color() },
    uRockB: { value: new THREE.Color() },
    uRockC: { value: new THREE.Color() },
    uHard: { value: 1 },
  };

  /* ---------- The surface ---------- */
  const soil = new THREE.MeshStandardMaterial({ roughness: 0.95 });
  soil.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, u, over.uniforms);
    s.vertexShader = s.vertexShader
      .replace("#include <common>", `#include <common>\n${LAND}\nvarying vec3 vAt; varying vec3 vUpward; varying vec2 vMap;`)
      .replace(
        "#include <beginnormal_vertex>",
        `ivec2 gAt = ivec2(uv * (uSide - 1.) + .5);
float gStep = uAcross / (uSide - 1.);
vec3 objectNormal = normalize(vec3(gLand(gAt - ivec2(1,0)) - gLand(gAt + ivec2(1,0)), 2. * gStep, gLand(gAt - ivec2(0,1)) - gLand(gAt + ivec2(0,1))));`,
      )
      .replace("#include <begin_vertex>", "vec3 transformed = vec3(position.x, gLand(gAt), position.z);\nvAt = transformed; vUpward = objectNormal; vMap = uv;");
    s.fragmentShader = s.fragmentShader
      .replace(
        "#include <common>",
        `#include <common>
varying vec3 vAt; varying vec3 vUpward; varying vec2 vMap;
uniform sampler2D uPhoto; uniform sampler2D uCover; uniform float uShown; uniform float uWoods; uniform float uWet; uniform vec3 uBlack; uniform vec3 uWhite; uniform float uGain; uniform float uRelief; uniform float uUnit;
float gBump; float gPool;
${NOISE}
${CLOSE}
${over.glsl}`,
      )
      .replace(
        "#include <color_fragment>",
        `#include <color_fragment>
{
  float steep = 1. - clamp(normalize(vUpward).y, 0., 1.);
  float px = max(length(dFdx(vAt.xz)), length(dFdy(vAt.xz)));
  /* Without a photograph: grass low down, thinner higher up, soil where it is steep. */
  float n = gNoise(vAt.xz * .034) * .6 + gNoise(vAt.xz * .13) * .4;
  vec3 c = mix(vec3(.115,.16,.07), vec3(.30,.27,.16), smoothstep(.1, .95, vAt.y / uRelief + (n - .5) * .35));
  c = mix(c, vec3(.27,.23,.165), smoothstep(.03, .2, steep)) * (.78 + n * .42);
  /* What the camera saw, with its haze taken out and its brightest surfaces set to those of pale concrete. */
  vec3 seen = clamp((texture2D(uPhoto, vMap).rgb - uBlack) / (uWhite - uBlack), 0., 1.15);
  seen.g = max(seen.g, min(seen.r, seen.b));
  /* From close by, a pixel of the photograph is many pixels wide. */
  float near = (1. - smoothstep(.2, .62, px)) * uShown;
  float grass = 0.;
  if (near > 0.) seen = mix(seen, gClose(vMap, vAt.xz, grass), near);
  seen *= uGain * (.62 - .16 * dot(seen, vec3(.333))) * vec3(1.05, 1., .93);
  /* Shadows in the photograph are lit by the sky alone and come out blue. The light here is the scene's own. */
  float shadow = 1. - smoothstep(.06, .24, dot(seen, vec3(.333)));
  float warmest = max(seen.r, seen.g);
  seen = mix(seen, vec3(mix(seen.r, warmest, .6), seen.g, min(seen.b, warmest * .8)), shadow);
  vec4 what = texture2D(uCover, vMap);
  /* Between the trees is shade, leaf litter and fern. */
  float woods = what.r * uWoods;
  seen = mix(seen, seen * .42 + vec3(.012,.013,.006), woods);
  c = mix(c, seen, uShown);
  gPool = what.g * uShown;
  c = mix(c, vec3(.018,.026,.026), gPool * .85);
  /* Finer than the photograph: tufts, clods and stones, gone where they would be smaller than a pixel. */
  mat2 turn = mat2(.8, .6, -.6, .8);
  vec2 bent = vAt.xz + (vec2(gNoise(vAt.xz * .21), gNoise(vAt.xz * .21 + 31.)) - .5) * 2.2;
  float a = gNoise(turn * bent * .42), b = gNoise(turn * turn * vAt.xz * 1.5 + 7.), d = gNoise(turn * turn * turn * vAt.xz * 5.2 + 3.);
  /* Grass stands in tufts. Bare ground is smoother. */
  float tufts = mix(.42, 1., smoothstep(.0, .22, (c.g - c.r) / (c.g + .02)));
  float fa = 1. - smoothstep(.5, 1.6, px), fb = 1. - smoothstep(.16, .5, px), fd = 1. - smoothstep(.05, .16, px);
  float grain = (a - .5) * .46 * fa + (b - .5) * .62 * fb + (d - .5) * .5 * fd;
  c *= 1. + grain * tufts * (1. - gPool);
  gBump = ((a - .5) * .5 * fa + (b - .5) * .28 * fb + (d - .5) * .1 * fd) * (1. - gPool) * uUnit;
  float bare = near * (1. - woods) * (1. - gPool);
  if (bare > .02) {
    vec2 bit = gMound(turn * vAt.xz * 3.1 + 9.);
    float fine = 1. - smoothstep(.07, .2, px);
    /* Turf is darkest at its roots, which show between the tufts, and runs from deep green to straw a few steps apart. */
    float tuft = gNoise(turn * vAt.xz * 2.3 + 5.) * .55 + gNoise(vAt.xz * 5.9) * .45 * fine + .22 * (1. - fine);
    vec3 sward = c * (.42 + 1.02 * tuft) * mix(vec3(.88, .96, .8), vec3(1.2, 1.06, .95), smoothstep(.35, .75, gNoise(vAt.xz * .33 + 60.)));
    /* Stones, with finer dirt between them. */
    float stone = bit.x * bit.y;
    vec3 dirt = c * (.86 + .3 * mix(.4, stone * 1.6, fine));
    c = mix(c, mix(dirt, sward, grass), bare);
    gBump += bare * uUnit * mix(stone * .05 * fine, tuft * .16, grass);
  }
  /* Rain fills the gaps between grains, so the ground takes in light it would have scattered. */
  c = mix(c, c * c * 1.15 + c * .36, uWet * (1. - gPool));
  diffuseColor.rgb = gOver(c, vMap, vAt);
}`,
      )
      .replace(
        "#include <roughnessmap_fragment>",
        `#include <roughnessmap_fragment>
{
  float damp = uWet * (.55 + .45 * smoothstep(.35, .7, gNoise(vAt.xz * .06)));
  roughnessFactor = mix(roughnessFactor, .46, damp);
  roughnessFactor = mix(roughnessFactor, .07, gPool);
}`,
      )
      .replace("#include <normal_fragment_maps>", "#include <normal_fragment_maps>\nnormal = gBend(-vViewPosition, normal, gBump);");
  };
  const shade = new THREE.MeshDepthMaterial({ depthPacking: THREE.RGBADepthPacking });
  shade.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, u);
    s.vertexShader = s.vertexShader
      .replace("#include <common>", `#include <common>\n${LAND}`)
      .replace("#include <begin_vertex>", "vec3 transformed = vec3(position.x, gLand(ivec2(uv * (uSide - 1.) + .5)), position.z);");
  };
  const top = new THREE.Mesh(new THREE.BufferGeometry(), soil);
  top.customDepthMaterial = shade;
  top.receiveShadow = top.castShadow = true;

  /* ---------- The cut sides ---------- */
  const cut = new THREE.MeshStandardMaterial({ roughness: 0.96 });
  cut.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, u);
    s.vertexShader = s.vertexShader
      .replace("#include <common>", `#include <common>\n${LAND}\nuniform float uFloor; varying vec3 vAt; varying float vDeep;`)
      .replace(
        "#include <begin_vertex>",
        `float gTop = gLand(ivec2(uv * (uSide - 1.) + .5));
vec3 transformed = vec3(position.x, mix(uFloor, gTop, position.y), position.z);
vAt = transformed; vDeep = gTop - transformed.y;`,
      );
    s.fragmentShader = s.fragmentShader
      .replace(
        "#include <common>",
        `#include <common>
varying vec3 vAt; varying float vDeep; uniform vec3 uRockA; uniform vec3 uRockB; uniform vec3 uRockC; uniform float uHard; uniform float uUnit; uniform float uWet;
float gBump;
${NOISE}`,
      )
      .replace(
        "#include <color_fragment>",
        `#include <color_fragment>
{
  float along = vAt.x + vAt.z;
  vec2 p = vec2(along, vAt.y);
  float px = max(length(dFdx(vAt)), length(dFdy(vAt)));
  /* Several sizes of roughness, turned against one another and bent so that no grid shows, each gone before it is as fine as a pixel. */
  vec2 q = p + (vec2(gNoise(p * .043), gNoise(p * .043 + 17.)) - .5) * 15.;
  mat2 turn = mat2(.8, .6, -.6, .8);
  float r1 = gNoise(turn * q * .071), r2 = gNoise(turn * turn * q * .19 + 3.), r3 = gNoise(turn * turn * turn * q * .47 + 7.), r4 = gNoise(turn * q * 1.27 + 11.);
  float f2 = 1. - smoothstep(1.1, 3., px), f3 = 1. - smoothstep(.45, 1.2, px), f4 = 1. - smoothstep(.16, .45, px);
  float rough = .5 + (r1 - .5) * .5 + (r2 - .5) * .36 * f2 + (r3 - .5) * .3 * f3 + (r4 - .5) * .24 * f4;
  /* Soil a few metres deep, over rock weathered at its top. */
  float soilDepth = 3.2 + 4.2 * gNoise(vec2(along * .011, 3.)) + 1.2 * gNoise(vec2(along * .09, 8.));
  float dark = 1. - smoothstep(.35, .9, vDeep + (rough - .5) * .5);
  vec3 earth = mix(vec3(.21,.145,.085), vec3(.30,.215,.13), rough);
  earth = mix(earth, vec3(.055,.04,.026), dark);
  /* Beds between half a metre and several metres thick, dipping gently, each its own shade. */
  float h = vAt.y - vAt.x * .012 + vAt.z * .007 + (gNoise(vec2(along * .006, 1.)) - .5) * 5.;
  float bed = h / 6.2 + gNoise(vec2(h * .07, 5.)) * 2.8;
  float id = floor(bed), in01 = fract(bed);
  float pick = gHash(vec2(id, 11.));
  vec3 rock = pick < .4 ? uRockA : pick < .72 ? uRockB : uRockC;
  rock *= .78 + .44 * gHash(vec2(id, 4.));
  /* Thin partings inside a bed, a shadowed joint at its foot, and upright cracks that stop at the next one. */
  float near = 1. - smoothstep(.45, 1.5, px);
  float thin = mix(.5, gNoise(vec2(along * .02 + id * 9. + r1 * 2., h * 1.9 + r2 * 1.6)), 1. - smoothstep(.14, .5, px));
  float joint = smoothstep(.0, .09, in01);
  float crackAt = fract(along / (9. + 17. * gHash(vec2(id, 2.))) + gHash(vec2(id, 7.)) + (rough - .5) * .08);
  float crack = mix(1., smoothstep(.0, .02, abs(crackAt - .5)), near);
  rock *= (.76 + .4 * thin) * mix(1., mix(.58, 1., joint) * mix(.6, 1., crack), uHard) * (.62 + .76 * rough);
  /* Water seeping out along the joints has stained the face below them. */
  rock *= 1. - .3 * smoothstep(.55, .85, gNoise(vec2(along * .13 + r2, vAt.y * .018 + id))) * smoothstep(1., .2, in01);
  float into = smoothstep(-.8, 1.4, vDeep - soilDepth + (rough - .5) * 2.4);
  vec3 c = mix(earth, rock, into);
  gBump = ((r2 - .5) * 1.2 * f2 + (r3 - .5) * .6 * f3 + (r4 - .5) * .22 * f4 + (thin - .5) * .3) * uUnit;
  c *= 1. - .28 * uWet;
  diffuseColor.rgb = c;
}`,
      )
      .replace("#include <normal_fragment_maps>", "#include <normal_fragment_maps>\nnormal = gBend(-vViewPosition, normal, gBump);");
  };
  const wall = new THREE.Mesh(new THREE.BufferGeometry(), cut);
  wall.receiveShadow = true;
  top.frustumCulled = wall.frustumCulled = false;
  metres.add(top, wall);

  /* ---------- What grows on it ---------- */
  const woods = new THREE.Group();
  metres.add(woods);
  let stands: (x: number, z: number, radius: number) => boolean = () => true;
  let spot: [x: number, z: number, reach: number] = [0, 0, 0];
  const away = (t: Crown) => (t.x - spot[0]) ** 2 + (t.z - spot[1]) ** 2;
  const up = (t: Crown) => stands(t.x, t.z, t.radius) && Math.abs(heightAt(ground.land, t.x, t.z) - heightAt(natural, t.x, t.z)) < 0.4;
  /** The trees that have been grown, and the last ones asked for. */
  let grown: { forest: Forest; trees: Set<Crown> } | undefined;
  let asked = "";
  const raise = async (trees: Crown[]) => {
    const list = trees.map((t) => t.x.toFixed(1) + t.z.toFixed(1)).join();
    if (list === asked) return;
    asked = list;
    if (grown) {
      grown.forest.group.removeFromParent();
      grown.forest.dispose();
      grown = undefined;
    }
    if (!trees.length) return;
    const forest = await o.grow!.trees(trees.map((t) => ({ species: t.kind.species, x: t.x, y: heightAt(ground.land, t.x, t.z), z: t.z, height: t.height, crown: t.radius, yaw: t.yaw, color: t.color })));
    if (list !== asked) return forest.dispose();
    grown = { forest, trees: new Set(trees) };
    metres.add(forest.group);
    sort();
    o.grow!.done();
  };
  /** The photograph's own pixels, for what is too fine for `cover`. */
  let shot: { size: number; data: Uint8ClampedArray } | undefined;
  /** Whether the trees the photograph shows are planted, so that they and their shade fade in. */
  let planted = false;
  /** The color of the turf at a place, by the same rules as the shader's `gClose`. Nothing where the ground is bare. */
  const turfAt = (x: number, z: number): THREE.Color | undefined => {
    if (!shot || !ground.cover) return;
    const { across } = ground.land;
    const [s, t] = [x / across + 0.5, z / across + 0.5];
    if (s < 0 || t < 0 || s >= 1 || t >= 1) return;
    const { side, trees, water } = ground.cover;
    const at = Math.floor(t * side) * side + Math.floor(s * side);
    if (trees[at]! > 100 || water[at]! > 60) return;
    const p = (Math.floor(t * shot.size) * shot.size + Math.floor(s * shot.size)) * 4;
    const [black, white] = [u.uBlack.value, u.uWhite.value];
    const of = (k: 0 | 1 | 2) => Math.min(1.15, Math.max(0, (linear(shot!.data[p + k]! / 255) - black.getComponent(k)) / (white.getComponent(k) - black.getComponent(k))));
    const [r, g] = [of(0), of(1)];
    const raw = of(2);
    const l = (r + g + raw) / 3;
    const dark = 1 - smoothstep(0.05, 0.15, l);
    if (dark < 0.5 && (g - 0.5 * (r + raw)) / (3 * l + 0.05) - 0.05 * smoothstep(0.5, 0.8, l) < 0.03) return;
    const b = Math.min(raw, 0.72 * g);
    const cut = Math.min(1, 0.5 / Math.max(0.01, (r + g + b) / 3));
    const c = new THREE.Color(r * cut, g * cut, b * cut).lerp(new THREE.Color(0.18, 0.27, 0.1), dark);
    // Tufts stand up into the light. The ground's own shading is of the gaps between them.
    const tone = 1.2 * u.uGain.value * (0.62 - (0.16 * (c.r + c.g + c.b)) / 3);
    return c.setRGB(c.r * tone * 1.05, c.g * tone, c.b * tone * 0.93);
  };
  let sward: Turf | undefined;
  let mown = "";
  const sow = async () => {
    if (sward) sward.mesh.visible = spot[2] > 0;
    if (!o.turf || !(spot[2] > 0) || !shot) return;
    const [x, z] = spot;
    const key = [turn, x.toFixed(1), z.toFixed(1)].join();
    if (key === mown) return;
    mown = key;
    sward?.mesh.removeFromParent();
    sward?.dispose();
    sward = undefined;
    const { reach, density, where } = o.turf;
    const roll = rng(23);
    const job = turfing([x - reach, z - reach, x + reach, z + reach], {
      density,
      height: 0.42,
      blades: 7,
      wide: 3.4,
      seed: 8,
      ground: (a, b) => heightAt(ground.land, a, b),
      // Thinner toward the edge, where a tuft is smaller on the screen than the shading that stands for it.
      where(a, b) {
        const far = Math.hypot(a - x, b - z) / reach;
        return far < 1 && roll() > smoothstep(0.55, 1, far) && where(a, b);
      },
      tint: turfAt,
    });
    const fresh = await slowly(job);
    // Its shaders are made before it is shown, so that the first frame with it doesn't wait for them.
    let world: THREE.Object3D = metres;
    while (world.parent) world = world.parent;
    if (o.renderer && (world as THREE.Scene).isScene) await compiled(o.renderer, fresh.mesh, new THREE.PerspectiveCamera(), world as THREE.Scene).catch(() => {});
    // Another place, or other ground, was asked for meanwhile.
    if (key !== mown || !shot) return fresh.dispose();
    sward = fresh;
    sward.mesh.visible = spot[2] > 0;
    metres.add(sward.mesh);
  };
  /** Which trees stand, and which of them are drawn as they were grown. */
  const sort = () => {
    void sow();
    // What was grown stays ready for when the camera comes back.
    if (o.grow && spot[2] > 0) void raise(ground.trees.filter((t) => away(t) < spot[2] ** 2 && up(t)).sort((a, b) => away(a) - away(b)).slice(0, o.grow.most));
    if (grown) grown.forest.group.visible = spot[2] > 0;
    for (const m of woods.children as THREE.InstancedMesh[]) {
      const a = m.geometry.getAttribute("aStand") as THREE.InstancedBufferAttribute;
      (m.userData.trees as Crown[]).forEach((t, i) => (a.array[i] = up(t) && !(spot[2] > 0 && grown?.trees.has(t)) ? 1 : 0));
      a.needsUpdate = true;
    }
  };
  const drawn = new Map<Species, ReturnType<typeof distant>>();
  const draw = (renderer: THREE.WebGLRenderer, species: Species) => {
    let d = drawn.get(species);
    if (!d)
      drawn.set(species, (d = distant(renderer, species, {
        px: o.coarse ? 64 : 128,
        uniforms: { ...u, ...over.uniforms },
        rise: ["attribute float aStand; uniform float uWoods;", "aStand * uWoods * (2. - uWoods)"],
        shade: [
          `uniform float uWet; uniform float uAcross;\n${NOISE}\n#define LEAF\n${over.glsl}`,
          "diffuseColor.rgb = gOver(diffuseColor.rgb * (1. - .2 * uWet), vTree.xz / uAcross + .5, vTree.xyz);",
        ],
        finish: "roughnessFactor = mix(roughnessFactor, .5, uWet);",
        key: "ground",
      })));
    return d;
  };
  const plant = (trees: Crown[], autumn = false) => {
    for (const m of woods.children as THREE.InstancedMesh[]) {
      m.geometry.dispose();
      m.dispose();
    }
    woods.clear();
    if (!o.renderer) return;
    const m4 = new THREE.Matrix4();
    const q = new THREE.Quaternion();
    const above = new THREE.Vector3(0, 1, 0);
    const c = new THREE.Color();
    const roll = rng(17);
    for (const species of new Set(trees.map((t) => t.kind.species))) {
      const some = trees.filter((t) => t.kind.species === species);
      const s = SPECIES[species];
      const { geometry, lit, depth } = draw(o.renderer, species);
      const g = geometry.clone();
      g.setAttribute("aStand", new THREE.InstancedBufferAttribute(new Float32Array(some.length).fill(1), 1));
      const im = new THREE.InstancedMesh(g, lit, some.length);
      im.customDepthMaterial = depth;
      some.forEach((t, i) => {
        const wide = girth(species, t.height, t.radius);
        im.setMatrixAt(i, m4.compose(new THREE.Vector3(t.x, heightAt(ground.land, t.x, t.z), t.z), q.setFromAxisAngle(above, t.yaw), new THREE.Vector3(wide, t.height / s.height, wide)));
        // A tree leans toward the color its canopy has in the photograph, haze and shadow taken off, and all the way in
        // fall. It is as light or as dark for its kind as the canopy there is, and trees of one kind differ in warmth.
        const [r, gr, b] = t.tint.map(linear) as [number, number, number];
        const [x, y, z] = [r * 1.32, gr, b * 0.62];
        const [lr, lg, lb] = s.conifer ? [0.044, 0.08, 0.034] : [0.098, 0.172, 0.043];
        const lift = (lr + lg * 1.6 + lb) / Math.max(1e-4, x + y * 1.6 + z);
        const far = autumn ? 0.8 : 0.6;
        // In leaf no crown is grey or brown: one that looks so stands over bare ground that the photograph shows beside it.
        const most = autumn ? 2.4 : 1.4;
        const toward = (v: number, own: number) => 1 + (Math.min(most, Math.max(0.5, (v * lift) / own)) - 1) * far;
        const deep = t.shade * (0.94 + roll() * 0.12);
        const warm = (roll() - 0.5) * 0.16;
        t.color = [toward(x, lr) * deep * (1 + warm), toward(y, lg) * deep, toward(z, lb) * deep * (1 - warm)];
        im.setColorAt(i, c.setRGB(...t.color));
      });
      im.castShadow = im.receiveShadow = true;
      im.frustumCulled = false;
      im.userData = { trees: some };
      woods.add(im);
    }
    sort();
  };

  let turn = 0;
  let unit = 1;
  /** The ground before anything was graded into it. */
  let natural: Land = { side: 2, across: 1, z: new Float32Array(4) };
  /** The second surface, if there is one. */
  let after: Float32Array | undefined;
  const ground: Ground = {
    group,
    metres,
    land: natural,
    get unit() {
      return unit;
    },
    cover: undefined,
    trees: [],
    wet: u.uWet,
    set(land, state, later) {
      turn++;
      const fresh = land.side !== ground.land.side || land.across !== ground.land.across;
      ground.land = natural = land;
      after = later;
      if (later) ground.land = { ...land, z: land.z.slice() };
      u.uMorph.value = 0;
      ground.cover = shot = undefined;
      ground.trees = [];
      plant([]);
      planted = false;
      u.uShown.value = u.uWoods.value = 0;
      unit = o.span / land.across;
      let relief = 0;
      for (const z of [land.z, later ?? []]) for (const v of z) relief = Math.max(relief, v);
      metres.scale.setScalar(unit);
      metres.position.y = (-relief / 2) * unit;
      u.uUnit.value = unit;
      u.uRelief.value = Math.max(1, relief);
      u.uSide.value = land.side;
      u.uAcross.value = land.across;
      u.uLandA.value.dispose();
      u.uLandB.value.dispose();
      u.uLandA.value = lands(land.z, land.side);
      u.uLandB.value = lands(later ?? land.z, land.side);
      const under = beds(state);
      for (const [i, k] of (["uRockA", "uRockB", "uRockC"] as const).entries()) u[k].value.set(under.rock[i]!).multiplyScalar(0.8);
      u.uHard.value = under.hard;
      if (!fresh) return;
      /* The grid: flat, and raised in the shader. */
      const skip = o.coarse ? 2 : 1;
      const n = Math.floor((land.side - 1) / skip) + 1;
      const pos = new Float32Array(n * n * 3);
      const uv = new Float32Array(n * n * 2);
      const index = new Uint32Array((n - 1) * (n - 1) * 6);
      let k = 0;
      for (let j = 0; j < n; j++)
        for (let i = 0; i < n; i++) {
          const at = j * n + i;
          const [s, t] = [i / (n - 1), j / (n - 1)];
          pos.set([(s - 0.5) * land.across, 0, (t - 0.5) * land.across], at * 3);
          uv.set([s, t], at * 2);
          if (i < n - 1 && j < n - 1) {
            index.set([at, at + n, at + 1, at + 1, at + n, at + n + 1], k);
            k += 6;
          }
        }
      top.geometry.dispose();
      top.geometry = new THREE.BufferGeometry();
      top.geometry.setAttribute("position", new THREE.BufferAttribute(pos, 3));
      top.geometry.setAttribute("normal", new THREE.BufferAttribute(new Float32Array(n * n * 3), 3));
      top.geometry.setAttribute("uv", new THREE.BufferAttribute(uv, 2));
      top.geometry.setIndex(new THREE.BufferAttribute(index, 1));
      const wp: number[] = [];
      const wn: number[] = [];
      const wu: number[] = [];
      const wi: number[] = [];
      for (const [x0, z0, x1, z1] of [[0, 0, 1, 0], [1, 0, 1, 1], [1, 1, 0, 1], [0, 1, 0, 0]] as const) {
        const [nx, nz] = [z1 - z0, x0 - x1];
        for (let i = 0; i < n; i++) {
          const [s, t] = [x0 + ((x1 - x0) * i) / (n - 1), z0 + ((z1 - z0) * i) / (n - 1)];
          for (const y of [1, 0]) {
            wp.push((s - 0.5) * land.across, y, (t - 0.5) * land.across);
            wn.push(nx, 0, nz);
            wu.push(s, t);
          }
          const at = wp.length / 3 - 2;
          if (i < n - 1) wi.push(at, at + 2, at + 1, at + 1, at + 2, at + 3);
        }
      }
      wall.geometry.dispose();
      wall.geometry = new THREE.BufferGeometry();
      wall.geometry.setAttribute("position", new THREE.Float32BufferAttribute(wp, 3));
      wall.geometry.setAttribute("normal", new THREE.Float32BufferAttribute(wn, 3));
      wall.geometry.setAttribute("uv", new THREE.Float32BufferAttribute(wu, 2));
      wall.geometry.setIndex(wi);
    },
    morph(t) {
      u.uMorph.value = t;
      if (!after) return;
      const { z } = ground.land;
      for (let i = 0; i < z.length; i++) z[i] = natural.z[i]! + (after[i]! - natural.z[i]!) * t;
    },
    grade(pads) {
      ground.land = { ...natural, z: graded(natural, pads).z };
      for (const k of ["uLandA", "uLandB"] as const) {
        (u[k].value.image as { data: Float32Array }).data.set(ground.land.z);
        u[k].value.needsUpdate = true;
      }
    },
    async dress(url, state, at, { autumn = false, trees: file, shown } = {}) {
      const mine = turn;
      const { across } = ground.land;
      const flown = file
        ? fetch(file)
            .then(async (r) => (r.ok ? unpackTrees(new Uint8Array(await r.arrayBuffer()), across) : undefined))
            .catch(() => undefined)
        : undefined;
      const got = await fetch(url).catch(() => undefined);
      if (!got?.ok) return false;
      const image = await createImageBitmap(await got.blob()).catch(() => undefined);
      if (!image || mine !== turn) return false;
      const canvas = document.createElement("canvas");
      [canvas.width, canvas.height] = [image.width, image.height];
      const flat = canvas.getContext("2d", { willReadFrequently: true })!;
      flat.drawImage(image, 0, 0);
      const { data } = flat.getImageData(0, 0, image.width, image.height);
      const seen = await slowly(covering(data, image.width, natural, autumn));
      if (mine !== turn) return false;
      // The photograph first: it lies on the ground while the trees it shows are planted, which can take seconds.
      const photo = new THREE.CanvasTexture(canvas);
      photo.colorSpace = THREE.SRGBColorSpace;
      photo.anisotropy = 8;
      photo.flipY = false;
      const pic = new Uint8Array(seen.side * seen.side * 4);
      for (let i = 0; i < seen.trees.length; i++) pic.set([seen.trees[i]!, seen.water[i]!, 0, 255], i * 4);
      const map = new THREE.DataTexture(pic, seen.side, seen.side);
      map.magFilter = THREE.LinearFilter;
      map.minFilter = THREE.LinearMipmapLinearFilter;
      map.generateMipmaps = true;
      map.needsUpdate = true;
      for (const k of ["uPhoto", "uCover"] as const) if (u[k].value !== blank) u[k].value.dispose();
      u.uPhoto.value = photo;
      u.uCover.value = map;
      u.uBlack.value.set(...(seen.black.map((v) => linear(v / 255)) as [number, number, number]));
      u.uWhite.value.set(...(seen.white.map((v) => linear(v / 255)) as [number, number, number]));
      // Where the brightest thing in sight is dry grass, taking it for concrete would bleach the whole square. Land as a
      // whole returns about a quarter of the light at most, bare desert included.
      const [dark, pale] = [u.uBlack.value, u.uWhite.value].map((v) => (v.x + v.y + v.z) / 3) as [number, number];
      let [mean, n] = [0, 0];
      for (let i = 0; i < data.length; i += 4 * 97) {
        const l = Math.min(1.15, Math.max(0, ((linear(data[i]! / 255) + linear(data[i + 1]! / 255) + linear(data[i + 2]! / 255)) / 3 - dark) / (pale - dark)));
        mean += l * (0.62 - 0.16 * l);
        n++;
      }
      u.uGain.value = Math.min(1, 0.25 / (mean / n));
      ground.cover = seen;
      shot = { size: image.width, data };
      image.close();
      shown?.();
      const found = await flown;
      const trees = mine === turn && (await slowly(planting(seen, kinds(state, at), across, o.most, 5, found)));
      if (!trees || mine !== turn) return false;
      if (o.renderer) {
        const all = [...new Set(trees.map((t) => t.kind.species))];
        await prepareTrees(all, DISTANT);
        for (const species of all) {
          if (mine !== turn) return false;
          await prepareDistant(o.renderer, species, o.coarse ? 64 : 128);
          draw(o.renderer, species);
          await new Promise((go) => setTimeout(go, 0));
        }
        if (mine !== turn) return false;
      }
      ground.trees = trees;
      plant(trees, autumn);
      planted = true;
      return { trees: trees.length, found: trees.filter((t) => t.found).length };
    },
    thin(fn) {
      stands = fn;
      sort();
    },
    near(x, z, reach) {
      spot = [x, z, reach];
      sort();
    },
    high: (x, z) => heightAt(ground.land, x / unit, z / unit) * unit + metres.position.y,
    hit(ray) {
      const from = ray.origin.clone();
      from.y -= metres.position.y;
      const p = meet(ground.land, from.divideScalar(unit), ray.direction);
      if (!p) return;
      p.multiplyScalar(unit);
      p.y += metres.position.y;
      return p;
    },
    step(dt) {
      if (ground.cover) u.uShown.value = Math.min(1, u.uShown.value + dt / 0.7);
      if (planted) u.uWoods.value = Math.min(1, u.uWoods.value + dt / 0.7);
      if (grown?.forest.group.visible) grown.forest.step(dt);
    },
  };
  return ground;
}
