/** All the refusals in the registry as one grid. Point at one, or move with the arrow keys, to read it. */
import type { Refused } from "../facts";
import { scrolling } from "../models/slowly";
import { $, $$ } from "./lib";

interface Book {
  areas: string[];
  exits: Record<string, string>;
  rows: Refused[];
}

export default async function (root: HTMLElement) {
  const grid = $(root, "[data-wall]");
  const response = await fetch(grid.dataset.wall!);
  if (!response.ok) throw Error(`The refusals did not load: ${response.status}`);
  const book: Book = await response.json();
  const tiles = $$<HTMLButtonElement>(grid, "button");
  const card = $(root, "[data-refusal]");
  const [code, exit, area, text, next] = ["code", "exit", "area", "text", "next"].map((k) => $(card, `[data-r="${k}"]`));
  let on = tiles.findIndex((b) => b.getAttribute("aria-pressed") === "true");

  const show = (i: number, focus = false) => {
    const row = book.rows[i];
    if (!row) return;
    tiles[on]?.setAttribute("aria-pressed", "false");
    if (tiles[on]) tiles[on]!.tabIndex = -1;
    on = i;
    const tile = tiles[i]!;
    tile.setAttribute("aria-pressed", "true");
    tile.tabIndex = 0;
    if (focus) tile.focus({ preventScroll: true });
    card.dataset.area = String(row.area);
    code!.textContent = `FWASTE-REF-${row.code}`;
    exit!.textContent = `exit ${row.exit} · ${book.exits[row.exit]}`;
    area!.textContent = book.areas[row.area]!;
    text!.textContent = row.condition;
    next!.textContent = row.next;
  };
  const index = (target: EventTarget | null) => tiles.indexOf((target as Element).closest?.("button") as HTMLButtonElement);
  // Scrolled past a pointer left over the wall, the card would flick through every tile that went by under it; the
  // tile the pointer comes to rest on is shown once it moves again.
  const point = (event: PointerEvent) => {
    if (event.pointerType !== "mouse" || scrolling()) return;
    const i = index(event.target);
    if (i >= 0 && i !== on) show(i);
  };
  grid.addEventListener("pointerover", point);
  grid.addEventListener("pointermove", point);
  grid.addEventListener("click", (event) => {
    const i = index(event.target);
    if (i >= 0) show(i);
  });
  grid.addEventListener("keydown", (event) => {
    const columns = getComputedStyle(grid).gridTemplateColumns.split(" ").length;
    const step = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -columns, ArrowDown: columns, Home: -on, End: tiles.length - 1 - on }[event.key];
    if (step === undefined) return;
    event.preventDefault();
    show(Math.min(tiles.length - 1, Math.max(0, on + step)), true);
  });

  /* ---------- Families ---------- */
  const families = $$<HTMLButtonElement>(root, "[data-family]");
  let only = "";
  for (const button of families)
    button.addEventListener("click", () => {
      only = only === button.dataset.family ? "" : button.dataset.family!;
      for (const b of families) b.setAttribute("aria-pressed", String(b.dataset.family === only));
      grid.toggleAttribute("data-only", only !== "");
      tiles.forEach((tile, i) => tile.classList.toggle("in", String(book.rows[i]!.area) === only));
      if (only) show(book.rows.findIndex((r) => String(r.area) === only));
    });
}
