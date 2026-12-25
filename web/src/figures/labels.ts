/** Keeping pinned labels clear of the panels beside them and of each other, worked out on plain rectangles. */
export interface Box {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}
export const overlaps = (a: Box, b: Box) => a.x0 < b.x1 && a.x1 > b.x0 && a.y0 < b.y1 && a.y1 > b.y0;
/** Where an element sits over the canvas, if it does. */
export const over = (el: Element | null, at: DOMRect): Box | undefined => {
  const r = el?.getBoundingClientRect();
  if (!r?.width || r.right <= at.left || r.left >= at.right || r.bottom <= at.top || r.top >= at.bottom) return;
  return { x0: r.left - at.left, y0: r.top - at.top, x1: r.right - at.left, y1: r.bottom - at.top };
};
/**
 * The room a twin's panels leave over its picture, for the hint and the buttons there (stage.css): the middle of the gap
 * between the answer and the panel beside it, how wide the gap is, and how high the strip under them stands. Nothing
 * until all three are over the canvas.
 */
export const room = (at: DOMRect, panel?: Box, out?: Box, strip?: Box) =>
  panel && out && strip ? `--mid:${Math.round((out.x1 + panel.x0) / 2)}px;--free:${Math.round(panel.x0 - out.x1)}px;--floor:${Math.round(at.height - strip.y0)}px` : "";

/** The space left between a label and whatever it slid away from, in pixels. */
export const GAP = 6;
/** How much nearer the other side has to be before a label that has slid one way changes over. */
const LOYAL = 28;

/** How far a box slides to one side to clear every other box. Each step passes one of them for good, so it ends. */
const slide = (box: Box, taken: Box[], side: -1 | 1): number => {
  let shift = 0;
  for (const _ of taken) {
    const hit = taken.find((b) => overlaps({ ...box, x0: box.x0 + shift - GAP, x1: box.x1 + shift + GAP }, b));
    if (!hit) break;
    // A hair past the gap, so that rounding can't leave the two touching.
    shift = side < 0 ? hit.x0 - GAP - box.x1 - 1e-6 : hit.x1 + GAP - box.x0 + 1e-6;
  }
  return shift;
};

/**
 * How far a label slides sideways to clear every other box and stay between the bounds, or undefined where there is no
 * room within `most` pixels. `last` is where it slid before: it keeps to that side unless the other is clearly nearer.
 */
export function dodge(box: Box, taken: Box[], bound: [number, number], last = 0, most = 220): number | undefined {
  const cost = (shift: number) => Math.abs(shift) - (shift * last > 0 ? LOYAL : 0);
  return ([-1, 1] as const)
    .map((side) => slide(box, taken, side))
    .filter((s) => Math.abs(s) <= most && box.x0 + s >= bound[0] - 1e-3 && box.x1 + s <= bound[1] + 1e-3)
    .sort((a, b) => cost(a) - cost(b))[0];
}
