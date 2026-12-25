import { expect, test } from "bun:test";
import { dodge, GAP, overlaps, room, type Box } from "./labels";

const box = (x0: number, y0: number, x1: number, y1: number): Box => ({ x0, y0, x1, y1 });
const moved = (b: Box, shift: number): Box => ({ ...b, x0: b.x0 + shift, x1: b.x1 + shift });

test("two boxes overlap only where they share space", () => {
  expect(overlaps(box(0, 0, 10, 10), box(5, 5, 15, 15))).toBe(true);
  expect(overlaps(box(0, 0, 10, 10), box(10, 0, 20, 10))).toBe(false);
  expect(overlaps(box(0, 0, 10, 10), box(0, 11, 10, 21))).toBe(false);
});

test("a label clear of everything stays where it is", () => {
  expect(dodge(box(100, 0, 150, 20), [box(400, 0, 450, 20)], [0, 1000])).toBe(0);
  expect(dodge(box(100, 0, 150, 20), [], [0, 1000])).toBe(0);
});

test("a label on a panel slides off it by the shorter way and leaves a gap", () => {
  const label = box(480, 100, 530, 130);
  const panel = box(500, 0, 720, 900);
  const shift = dodge(label, [panel], [0, 1000])!;
  expect(panel.x0 - moved(label, shift).x1).toBeCloseTo(GAP, 4);
});

test("a label with no room on either side says so", () => {
  // A wall too wide to pass within 220 pixels, then two walls with a slot narrower than the label.
  expect(dodge(box(500, 0, 550, 20), [box(0, 0, 1200, 20)], [0, 1000])).toBeUndefined();
  expect(dodge(box(480, 0, 560, 20), [box(300, 0, 500, 20), box(540, 0, 900, 20)], [250, 1000])).toBeUndefined();
});

test("a label never leaves the scene to clear a neighbor", () => {
  // The short way out is off the left edge, so it takes the long way.
  const label = box(5, 0, 55, 20);
  const shift = dodge(label, [box(0, 0, 100, 20)], [0, 400])!;
  expect(moved(label, shift).x0).toBeGreaterThanOrEqual(100);
  // With no long way either, there is nowhere to go.
  expect(dodge(label, [box(0, 0, 100, 20)], [0, 140])).toBeUndefined();
});

test("a label drifting across a panel's middle does not jump from side to side", () => {
  const panel = box(400, 0, 500, 100);
  let last = 0;
  let turns = 0;
  // The camera sways the label a few pixels either way about the middle.
  for (let i = 0; i < 200; i++) {
    const at = 425 + 6 * Math.sin(i / 3);
    const shift = dodge(box(at, 10, at + 50, 30), [panel], [0, 1000], last)!;
    if (shift * last < 0) turns++;
    last = shift;
  }
  expect(turns).toBe(0);
  // Once the other side is clearly nearer, it does change over.
  expect(dodge(box(470, 10, 520, 30), [panel], [0, 1000], -100)!).toBeGreaterThan(0);
});

test("whatever the layout, an answer is clear of every box and inside the scene", () => {
  let seed = 7;
  const next = () => (seed = (seed * 48271) % 2147483647) / 2147483647;
  const any = () => {
    const [x, y] = [next() * 900, next() * 500];
    return box(x, y, x + 40 + next() * 160, y + 20 + next() * 60);
  };
  let slid = 0;
  for (let i = 0; i < 5000; i++) {
    const label = any();
    const taken = [any(), any(), any(), any(), any()];
    const shift = dodge(label, taken, [0, 1100]);
    if (shift === undefined) continue;
    if (shift) slid++;
    const to = moved(label, shift);
    expect(taken.some((b) => overlaps(to, b))).toBe(false);
    expect(to.x0).toBeGreaterThanOrEqual(-0.01);
    expect(to.x1).toBeLessThanOrEqual(1100.01);
  }
  // Enough of them had to move for that to mean something.
  expect(slid).toBeGreaterThan(1000);
});

test("the hint stands in the middle of the gap between the answer and the panel, above the strip", () => {
  // Gas at 1100 by 800: the answer's right edge at 416, the panel's left at 764, the strip 193 px off the canvas's foot.
  const at = { height: 861 } as DOMRect;
  const [out, panel, strip] = [box(32, 422, 416, 654), box(764, 90, 1068, 412), box(32, 668, 1068, 812)];
  expect(room(at, panel, out, strip)).toBe("--mid:590px;--free:348px;--floor:193px");
  // Not yet laid out over the canvas, it says nothing, and the stylesheet's own place stands.
  expect(room(at, panel, undefined, strip)).toBe("");
});
