/** Keeping pinned labels clear of the panels beside them and of each other, worked out on plain rectangles. */
export interface Box {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}
export const overlaps = (a: Box, b: Box) => a.x0 < b.x1 && a.x1 > b.x0 && a.y0 < b.y1 && a.y1 > b.y0;

/** Slides a box sideways, whichever way has room, until it clears every other box, or gives up past `most` pixels. */
export function dodge(box: Box, taken: Box[], bound: [number, number], most = 220): number | undefined {
  if (!taken.some((b) => overlaps(box, b))) return 0;
  const step = 6;
  for (let d = step; d <= most; d += step) {
    for (const shift of [-d, d]) {
      const moved = { ...box, x0: box.x0 + shift, x1: box.x1 + shift };
      if (moved.x0 >= bound[0] - 40 && moved.x1 <= bound[1] + 40 && !taken.some((b) => overlaps(moved, b))) return shift;
    }
  }
  return undefined;
}
