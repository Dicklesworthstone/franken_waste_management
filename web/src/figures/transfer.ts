import { load } from "../client/engine";
import { fileJSON } from "../engine";
import { controls, station, transferInput, transferView } from "../transfer";
import { $, range, seg } from "./lib";

export default async function figure(root: HTMLElement) {
  const engine = await load();
  const result = $(root, "[data-trip-result]");
  const body = $(root, "[data-trip-prices]");
  const chart = $(root, "[data-trip-chart]");
  const reset = $<HTMLButtonElement>(root, "[data-trip-reset]");
  const save = $<HTMLButtonElement>(root, "[data-trip-save]");
  let download = "";
  const draw = () => {
    download = "";
    save.disabled = true;
    try {
      const s = { ...station };
      for (const [key, slider] of sliders) s[key] = slider.value;
      const width = Number(count.value);
      const run = engine.transfer(transferInput(s, width));
      const view = transferView(s, width, run);
      result.textContent = view.headline;
      body.innerHTML = view.body;
      chart.innerHTML = view.chart;
      download = fileJSON(run);
      save.disabled = false;
    } catch {
      result.textContent = "The engine could not compare these trips.";
      body.textContent = "Reset the station or reload the page to try again.";
      chart.replaceChildren();
    }
  };
  const count = seg(root, "count", draw);
  const sliders = controls.map(([name, , , , format]) => [name, range(root, name, format, draw)] as const);
  reset.addEventListener("click", () => {
    for (const [name, slider] of sliders) slider.set(station[name]);
    count.set("60");
    draw();
  });
  save.addEventListener("click", () => {
    if (!download) return;
    const link = document.createElement("a");
    link.download = "transfer.json";
    link.href = URL.createObjectURL(new Blob([download], { type: "application/json" }));
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 1000);
  });
  draw();
  for (const group of root.querySelectorAll("fieldset")) group.disabled = false;
  reset.disabled = false;
}
