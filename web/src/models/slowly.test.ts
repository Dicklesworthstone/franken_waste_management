import { expect, test } from "bun:test";
import { atOnce, slowly } from "./slowly";

const busy = (ms: number) => {
  const end = performance.now() + ms;
  while (performance.now() < end);
};
function* sum(n: number) {
  let s = 0;
  for (let i = 1; i <= n; i++) {
    s += i;
    yield;
  }
  return s;
}

test("a job's value and its error come back, run slowly or at once", async () => {
  expect(await slowly(sum(100))).toBe(5050);
  expect(atOnce(sum(100))).toBe(5050);
  function* broken(): Generator<void, number> {
    yield;
    throw new Error("broken on its second step");
  }
  await expect(slowly(broken())).rejects.toThrow("broken on its second step");
  // A failed job doesn't stop the others.
  expect(await slowly(sum(10))).toBe(55);
});

test("other work gets its turn while a long job runs", async () => {
  let steps = 0;
  function* long() {
    for (let i = 0; i < 100; i++) {
      busy(2);
      steps++;
      yield;
    }
  }
  let seenAt = -1;
  setTimeout(() => (seenAt = steps), 0);
  await slowly(long());
  expect(steps).toBe(100);
  // The timer ran after the first turn or two, long before the job's 200 ms were up.
  expect(seenAt).toBeGreaterThanOrEqual(0);
  expect(seenAt).toBeLessThan(30);
});

test("a short job isn't held up behind a long one", async () => {
  let steps = 0;
  function* long() {
    for (let i = 0; i < 300; i++) {
      busy(2);
      steps++;
      yield;
    }
    return "long";
  }
  function* short() {
    yield;
    yield;
    return "short";
  }
  const order: string[] = [];
  const a = slowly(long()).then((v) => order.push(v));
  const atShort = await slowly(short()).then((v) => {
    order.push(v);
    return steps;
  });
  await a;
  expect(order).toEqual(["short", "long"]);
  expect(atShort).toBeLessThan(60);
});

test("a job can start others from its steps", async () => {
  function* inner() {
    yield;
    return 2;
  }
  function* outer() {
    yield;
    const started = slowly(inner());
    yield;
    return started;
  }
  expect(await (await slowly(outer()))).toBe(2);
});
