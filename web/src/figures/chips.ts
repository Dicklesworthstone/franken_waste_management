/** A field of small marks with one line under it that names the mark being pointed at. Used by the commands and the levers. */
import { $, $$ } from "./lib";

export default function (root: HTMLElement) {
  /* ---------- Commands ---------- */
  const said = root.querySelector<HTMLElement>("[data-named]");
  if (said) {
    const rest = said.innerHTML;
    const name = (mark: Element | null) => {
      const el = mark?.closest<HTMLElement>("[data-c]");
      root.querySelector(".here")?.classList.remove("here");
      if (!el) return void (said.innerHTML = rest);
      el.classList.add("here");
      const [words, when, section] = el.dataset.c!.split("|");
      said.innerHTML = "<code></code> <span></span>";
      $(said, "code").textContent = `fwaste ${words}`;
      $(said, "span").textContent = el.classList.contains("on") ? `runs today · plan §${section}` : `planned for ${when} · plan §${section}`;
    };
    const field = $(root, "[data-field]");
    field.addEventListener("pointerover", (event) => name(event.target as Element));
    field.addEventListener("pointerdown", (event) => name(event.target as Element));
    field.addEventListener("pointerleave", (event) => {
      if (event.pointerType === "mouse") name(null);
    });
  }

  /* ---------- Levers ---------- */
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
