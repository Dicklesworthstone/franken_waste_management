/** Lets a visitor read the value of a cubic yard off the curve. The drawing is in ../yard. */
import { END, yard } from "../yard";
import { $, clamp, onWidth, range } from "./lib";

export default function figure(root: HTMLElement) {
  const plot = $(root, "[data-plot]");
  let width = 0;
  let year = 5;
  let yearAt = (_: number) => year;
  const draw = () => {
    if (!width) return;
    const drawn = yard(width, year, margin.value, rate.value);
    plot.innerHTML = drawn.svg;
    yearAt = drawn.yearAt;
  };
  const margin = range(root, "margin", (v) => `$${v}`, draw);
  const rate = range(root, "rate", (v) => `${v}%`, draw);
  const go = (t: number) => {
    const held = plot.contains(document.activeElement);
    year = clamp(t, 0, END);
    draw();
    if (held) plot.querySelector("svg")!.focus({ preventScroll: true });
  };
  const pick = (event: PointerEvent) => {
    const box = plot.getBoundingClientRect();
    go(yearAt(((event.clientX - box.left) / box.width) * width));
  };
  let down = false;
  plot.addEventListener("pointerdown", (event) => {
    down = true;
    plot.setPointerCapture(event.pointerId);
    pick(event);
  });
  // A mouse reads the curve by hovering; a finger has to press.
  plot.addEventListener("pointermove", (event) => (down || event.pointerType === "mouse") && pick(event));
  for (const end of ["pointerup", "pointercancel"] as const) plot.addEventListener(end, () => (down = false));
  plot.addEventListener("keydown", (event) => {
    const step = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1, PageUp: 10, PageDown: -10 }[event.key];
    if (step === undefined && event.key !== "Home" && event.key !== "End") return;
    event.preventDefault();
    go(event.key === "Home" ? 0 : event.key === "End" ? END : year + step!);
  });
  onWidth(plot, (w) => {
    width = w;
    draw();
  });
}
