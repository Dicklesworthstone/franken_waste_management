import { density, densityBars, months } from "../density";
import { $, range } from "./lib";

export default function figure(root: HTMLElement) {
  const bars = $(root, "[data-bars]");
  const line = $(root, "[data-takeaway]");
  const draw = () => {
    const list = density(rho.value, cover.value, settle.value);
    bars.innerHTML = densityBars(list);
    const m = months(list);
    line.innerHTML = m
      ? `Same site, same trash: closing day moves by <b>${m} ${m === 1 ? "month" : "months"}</b>.`
      : "With no cover soil and no settlement, all three readings agree.";
  };
  const yards = (v: number) => (v ? `${v},000 yd³` : "none");
  const rho = range(root, "rho", (v) => `${v.toFixed(2)} tons/yd³`, draw);
  const cover = range(root, "cover", yards, draw);
  const settle = range(root, "settle", yards, draw);
  draw();
}
