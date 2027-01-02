import { cellBars, density, densityBars, takeaway } from "../density";
import { $, range } from "./lib";

export default function figure(root: HTMLElement) {
  const bars = $(root, "[data-bars]");
  const line = $(root, "[data-takeaway]");
  const timing = $(root, "[data-window]");
  const draw = () => {
    const list = density(rho.value, cover.value, settle.value);
    bars.innerHTML = densityBars(list);
    line.innerHTML = takeaway(list);
    timing.innerHTML = cellBars(list, lead.value);
  };
  const yards = (v: number) => (v ? `${v},000 yd³` : "none");
  const rho = range(root, "rho", (v) => `${v.toFixed(2)} tons/yd³`, draw);
  const cover = range(root, "cover", yards, draw);
  const settle = range(root, "settle", yards, draw);
  const lead = range(root, "lead", (v) => `${v.toFixed(2)} months`, draw);
  draw();
  // A static copy still shows the worked answer. Enable changes only
  // once every control can update both the site and cell figures.
  for (const group of root.querySelectorAll("fieldset")) group.disabled = false;
}
