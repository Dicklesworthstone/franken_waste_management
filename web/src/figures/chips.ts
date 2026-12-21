/** Picking a side of the business dims the levers that belong to the others. */
import { $$ } from "./lib";

export default function (root: HTMLElement) {
  const groups = $$<HTMLButtonElement>(root, "[data-side-pick]");
  let only = "";
  // On a phone the list starts short. The button, or choosing a side, opens it.
  const more = root.querySelector<HTMLButtonElement>("[data-more]");
  const open = () => {
    root.querySelector(".levers")?.classList.remove("some");
    more?.remove();
  };
  more?.addEventListener("click", () => {
    const next = $$<HTMLElement>(root, ".lv > a")[8];
    open();
    next?.focus({ preventScroll: true });
  });
  for (const button of groups)
    button.addEventListener("click", () => {
      open();
      only = only === button.dataset.sidePick ? "" : button.dataset.sidePick!;
      for (const b of groups) b.setAttribute("aria-pressed", String(b.dataset.sidePick === only));
      for (const row of $$(root, "[data-side]")) row.classList.toggle("dim", only !== "" && row.dataset.side !== only);
    });
}
