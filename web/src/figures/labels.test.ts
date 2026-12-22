import { expect, test } from "bun:test";
import { dodge, overlaps, type Box } from "./labels";

const box = (x0: number, y0: number, x1: number, y1: number): Box => ({ x0, y0, x1, y1 });

test("two boxes overlap only where they actually share space", () => {
  expect(overlaps(box(0, 0, 10, 10), box(5, 5, 15, 15))).toBe(true);
  expect(overlaps(box(0, 0, 10, 10), box(10, 0, 20, 10))).toBe(false);
  expect(overlaps(box(0, 0, 10, 10), box(0, 11, 10, 21))).toBe(false);
});

test("a label clear of everything already stays where it is", () => {
  expect(dodge(box(100, 0, 150, 20), [box(400, 0, 450, 20)], [0, 1000])).toBe(0);
});

test("a label on a panel slides off it, whichever way is shorter", () => {
  // Panel sits just to the right of the label, so sliding left clears it fastest.
  const shift = dodge(box(480, 100, 530, 130), [box(500, 0, 720, 900)], [0, 1000]);
  expect(shift).toBeLessThan(0);
  const moved = { ...box(480, 100, 530, 130), x0: 480 + shift!, x1: 530 + shift! };
  expect(overlaps(moved, box(500, 0, 720, 900))).toBe(false);
});

test("a label boxed in on both sides gives up rather than overlap", () => {
  // The wall spans everything reachable within `most` pixels of the label, on both sides.
  const label = box(500, 0, 550, 20);
  const wall = [box(0, 0, 1200, 20)];
  expect(dodge(label, wall, [0, 1000])).toBeUndefined();
});

test("a label never slides past the edge of the scene to clear a neighbor", () => {
  const shift = dodge(box(5, 0, 55, 20), [box(0, 0, 100, 20)], [0, 400]);
  expect(shift).toBeGreaterThan(0);
  expect(5 + shift! + 50).toBeLessThanOrEqual(400 + 40);
});
