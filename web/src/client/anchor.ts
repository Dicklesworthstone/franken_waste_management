/**
 * Keeps what is being read where it is on screen when something above it changes height. A landfill picked in one
 * twin is taken by all of them, and each twin's text is as long as that landfill's names and sources make it: picking
 * Union Parish in the Lidar twin gives Storm's source line a third line on a wide screen, and on a phone moves the
 * twins above by 18.5, 37 and -34 px. Chrome keeps the Lidar twin still (scroll anchoring); WebKit moved it by all of
 * it, though it says it anchors.
 *
 * So this watches the page's blocks and corrects only what the browser has not: when a block above has moved what is
 * read while the page has not scrolled since this last looked. Where the browser has kept it still, the page has
 * scrolled, and this does nothing. It also does nothing just after the reader scrolls or the window changes size, so
 * that it never stops a fling.
 */
export function holdPlace(blocks: HTMLElement[]) {
  if (!blocks.length) return;
  const stages = blocks.flatMap((b) => (b.matches(".stage") ? [b] : [...b.querySelectorAll<HTMLElement>(".stage")]));
  const all = [...new Set([...blocks, ...stages])];
  /** Each block's and twin's top on the page, and the page's scroll, when this last looked. */
  const tops = new Map<HTMLElement, number>();
  let seen = scrollY;
  /** The twin across the line a reader's eyes are on, or else the block. */
  let held: HTMLElement | undefined;
  /** Where this last scrolled the page to, so that its own scroll is not taken for the reader's. */
  let mine = Number.NaN;
  let movedAt = -Infinity;
  const look = () => {
    seen = scrollY;
    const line = innerHeight * 0.42;
    held = undefined;
    for (const el of all) {
      const box = el.getBoundingClientRect();
      tops.set(el, box.top + seen);
      if (box.top <= line && box.bottom > line && (!held || held.contains(el))) held = el;
    }
  };
  const watch = new ResizeObserver(() => {
    if (held && Math.abs(scrollY - seen) < 0.5 && performance.now() - movedAt > 100) {
      const shift = held.getBoundingClientRect().top + scrollY - tops.get(held)!;
      // At once: with the picker focused, site.css makes the page's own scrolling smooth.
      if (Math.abs(shift) >= 0.5) {
        scrollBy({ top: shift, behavior: "instant" });
        mine = scrollY;
      }
    }
    look();
  });
  for (const el of blocks) watch.observe(el);
  addEventListener(
    "scroll",
    () => {
      // Its own scroll arrives a frame later, after whatever grew next; looking then would take that growth as seen.
      if (Math.abs(scrollY - mine) < 1) return void (mine = Number.NaN);
      movedAt = performance.now();
      look();
    },
    { passive: true },
  );
  addEventListener(
    "resize",
    () => {
      movedAt = performance.now();
      look();
    },
    { passive: true },
  );
  look();
}
