/** The home page: figures that load as they come near, and the chapter marker in the header. */
import { holdPlace } from "./anchor";
import { placeHints } from "./hints";
import { paintInWorkers } from "./paint";
import { mountAll } from "./reveal";

placeHints();
paintInWorkers();
holdPlace([...document.querySelectorAll<HTMLElement>("main > *")]);
mountAll({
  atlas: () => import("../figures/atlas"),
  storm: () => import("../figures/storm"),
  pack: () => import("../figures/pack"),
  fill: () => import("../figures/fill"),
  gas: () => import("../figures/gas"),
  flown: () => import("../figures/flown"),
  session: () => import("../figures/session"),
  hero: () => import("../figures/hero"),
  balance: () => import("../figures/balance"),
  density: () => import("../figures/density"),
  yard: () => import("../figures/yard"),
  pricemap: () => import("../figures/pricemap"),
  levers: () => import("../figures/chips"),
  "paid-stop": () => import("../figures/paid-stop"),
  transfer: () => import("../figures/transfer"),
  tickets: () => import("../figures/tickets"),
  units: () => import("../figures/units"),
  wall: () => import("../figures/wall"),
  evidence: () => import("../figures/evidence"),
});

// A chapter's own address: the system's share sheet on a phone, the clipboard elsewhere.
for (const a of document.querySelectorAll<HTMLAnchorElement>("[data-share]")) {
  const said = a.querySelector("span")!;
  const rest = said.textContent;
  let back = 0;
  a.addEventListener("click", async (event) => {
    if (event.metaKey || event.ctrlKey || event.shiftKey) return;
    event.preventDefault();
    const title = a.closest(".opener, .stage-copy, section")?.querySelector("h2")?.textContent ?? document.title;
    if (matchMedia("(pointer: coarse)").matches && navigator.share) {
      await navigator.share({ title, url: a.href }).catch(() => {});
      return;
    }
    const ok = await navigator.clipboard.writeText(a.href).then(
      () => true,
      () => false,
    );
    if (!ok) return void (location.href = a.href);
    said.textContent = "Link copied";
    a.classList.add("done");
    clearTimeout(back);
    back = window.setTimeout(() => {
      said.textContent = rest;
      a.classList.remove("done");
    }, 2200);
  });
}

// A row that scrolls sideways takes the arrow keys, unless it holds links to tab through already.
const rows = [...document.querySelectorAll<HTMLElement>(".swipe")].filter((r) => !r.querySelector("a, button"));
const reach = () => {
  for (const r of rows) {
    if (r.scrollWidth > r.clientWidth + 1) r.tabIndex = 0;
    else r.removeAttribute("tabindex");
  }
};
reach();
addEventListener("resize", reach, { passive: true });

// Marks the chapter being read.
const spies = [...document.querySelectorAll<HTMLElement>("[data-spy]")];
const chapters = [...document.querySelectorAll<HTMLElement>("[data-chapter]")];
let current = "";
let queued = 0;
const spy = () => {
  queued = 0;
  const line = innerHeight * 0.42;
  const hit = chapters.find((c) => {
    const box = c.getBoundingClientRect();
    return box.top <= line && box.bottom > line;
  });
  const id = hit?.dataset.chapter ?? "";
  if (id === current) return;
  current = id;
  for (const a of spies) {
    if (a.dataset.spy === id) a.setAttribute("aria-current", "true");
    else a.removeAttribute("aria-current");
  }
};
addEventListener("scroll", () => (queued ||= requestAnimationFrame(spy)), { passive: true });
spy();
