/** The conversion terminal, answered by the engine. */
import { load } from "../client/engine";
import { refusalOutput, TRIES } from "../terminal";
import { $, $$ } from "./lib";

export default async function figure(root: HTMLElement) {
  const engine = await load();
  const form = $<HTMLFormElement>(root, "form");
  const [from, to] = [$<HTMLInputElement>(form, "[name=from]"), $<HTMLInputElement>(form, "[name=to]")];
  const out = $(root, "[data-output]");
  const tags = $$(root, "[data-try]");
  const run = () => {
    const a = from.value.trim();
    const b = to.value.trim();
    tags.forEach((t, i) => t.setAttribute("aria-pressed", String(TRIES[i]![0] === a && TRIES[i]![1] === b)));
    if (!a || !b) {
      out.innerHTML = '<p class="head ask"><b>Fill in both sides</b></p>';
      return;
    }
    out.innerHTML = refusalOutput(engine.units(a, b));
    // Restarts the small entrance, so a repeated answer still reads as a new one.
    out.getAnimations().forEach((x) => {
      x.cancel();
      x.play();
    });
  };
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    run();
  });
  for (const t of tags)
    t.addEventListener("click", () => {
      [from.value, to.value] = TRIES[Number(t.dataset.try)]!;
      run();
    });
}
