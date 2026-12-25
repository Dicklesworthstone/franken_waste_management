import { over, room } from "../figures/labels";

/**
 * Over each twin's still picture, the hint and the buttons stand in the room its panels leave. The scene measures it
 * again once it is built (stage.ts), but scenes are built one at a time and only once the page stops scrolling, so a
 * reader scrolling on saw the hint jump 40 px when its scene began. This measures it from the page's start, until the
 * scene takes over. This script runs after the page is first drawn, so the hint waits unseen until it is placed
 * (data-placed, stage.css) and then fades in, where it had moved 9 to 35 px.
 */
export function placeHints() {
  for (const root of document.querySelectorAll<HTMLElement>("section.stage")) {
    const box = root.querySelector<HTMLElement>("[data-scene]");
    const canvas = box?.querySelector("canvas");
    const parts = [".stage-panel", ".stage-out", ".stage-strip"].map((c) => root.querySelector(c));
    if (!box || !canvas || !box.querySelector(":scope > .hint") || parts.some((el) => !el)) continue;
    let free = "";
    const measure = new ResizeObserver(() => {
      if ("live" in root.dataset) return measure.disconnect();
      const at = canvas.getBoundingClientRect();
      const next = room(at, ...parts.map((el) => over(el, at)));
      if (next !== free) box.style.cssText = free = next;
      box.dataset.placed = "";
    });
    for (const el of [canvas, ...parts]) measure.observe(el!);
  }
}
