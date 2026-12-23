/** The price dial: a slider whose track is coloured by what the engine would say at each price. */
import type { Card } from "../engine";
import { $ } from "../figures/lib";
import { ceiling, offerPrice, usd } from "../model";

export function dial(root: ParentNode, onPrice: (price: number) => void) {
  const box = $(root, ".dial");
  const input = $<HTMLInputElement>(box, "input");
  const no = $(box, ".no i");
  const yes = $(box, ".yes i");
  input.addEventListener("input", () => onPrice(Number(input.value)));
  let top = Number(input.max);
  return {
    /** Moves the zones to a new answer. While the dial itself is held its scale stays put, so the thumb never jumps. */
    show(c: Card, price: number) {
      const held = document.activeElement === input;
      const want = ceiling(c, price);
      if (!held || want > top) top = want;
      input.max = String(top);
      if (!held) input.value = String(price);
      const at = (v: number) => String(Math.min(1, Math.max(0, v / top)));
      const lo = Math.max(0, Number(c.never_accept_at_or_below_per_st));
      const hi = Number(c.first_profitable_price_per_st);
      box.style.setProperty("--a", at(lo));
      box.style.setProperty("--b", at(hi));
      no.parentElement!.hidden = c.never_accept_at_or_below_per_st === null;
      no.textContent = lo > 0 ? `to ${usd(lo)}` : "";
      yes.textContent = `from ${usd(hi)}`;
      input.setAttribute("aria-valuetext", `${offerPrice(price)} a ton`);
    },
  };
}
