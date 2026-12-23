/** Lets a visitor alter a ticket and try to hide it. The verifier's answers come from ../evidence. */
import { load } from "../client/engine";
import { attempt, HONEST, STEPS } from "../evidence";
import { $, fmt, range } from "./lib";

export default async function figure(root: HTMLElement) {
  const engine = await load();
  const links = $(root, "[data-links]");
  const ruling = $(root, "[data-ruling]");
  const covers = STEPS.map((s) => $<HTMLButtonElement>(root, `[data-toggle="${s}"]`));
  let done = 0;
  let turn = 0;
  const update = async () => {
    const mine = ++turn;
    const changed = weight.value !== HONEST;
    covers.forEach((b, i) => {
      b.setAttribute("aria-pressed", String(changed && i < done));
      b.disabled = !changed || i > done;
      b.closest("li")!.classList.toggle("later", b.disabled);
    });
    try {
      const a = await attempt(engine, weight.value, done);
      if (mine !== turn) return;
      links.innerHTML = a.links;
      ruling.innerHTML = a.ruling;
      ruling.className = `ruling ${a.state}`;
    } catch {
      if (mine !== turn) return;
      links.replaceChildren();
      ruling.className = "ruling";
      ruling.textContent = "The verifier could not check this example. Reload the page to get a matching engine.";
    }
  };
  const weight = range(root, "weight", (v) => `${fmt(v)} lb`, (v) => {
    if (v === HONEST) done = 0;
    void update();
  });
  covers.forEach((b, i) =>
    b.addEventListener("click", () => {
      done = done > i ? i : i + 1;
      void update();
    }),
  );
  await update();
}
