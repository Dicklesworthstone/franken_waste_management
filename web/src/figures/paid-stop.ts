import { load } from "../client/engine";
import { knobs, morning, stopView } from "../paid-stop";
import { $, range } from "./lib";

export default async function figure(root: HTMLElement) {
  const engine = await load();
  const result = $(root, "[data-stop-result]");
  const detail = $(root, "[data-stop-detail]");
  const timeline = $(root, "[data-stop-timeline]");
  const all = $(root, "[data-stop-all]");
  const reset = $<HTMLButtonElement>(root, "[data-stop-reset]");
  const draw = () => {
    const day = { ...morning };
    for (const [name, slider] of controls) day[name] = slider.value;
    try {
      const view = stopView(day, engine.paidStop(day));
      result.innerHTML = view.headline;
      detail.innerHTML = view.detail;
      timeline.innerHTML = view.timeline;
      all.innerHTML = view.all;
    } catch {
      result.textContent = "No schedule available.";
      detail.textContent = "Reset the day or reload to try again.";
      timeline.replaceChildren();
      all.replaceChildren();
    }
  };
  const controls = knobs.map(([name, , , , format]) => [name, range(root, name, format, draw)] as const);
  reset.addEventListener("click", () => {
    for (const [name, slider] of controls) slider.set(morning[name]);
    draw();
  });
  draw();
  for (const group of root.querySelectorAll("fieldset")) group.disabled = false;
  reset.disabled = false;
}
