import { calm } from "../models/slowly";

/** Mounts figures as they come near, and brings sections in as they are reached. */
type Figure = { default: (root: HTMLElement) => void | Promise<void> };

export function mountAll(figures: Record<string, () => Promise<Figure>>) {
  async function mount(el: HTMLElement) {
    const load = figures[el.dataset.fig!];
    if (!load) return;
    try {
      const figure = await load();
      // Its module has just run. The figure starts after the next frame is drawn, so that the two don't make one long
      // frame; in a tab that isn't drawing, after a tenth of a second.
      await new Promise((go) => {
        requestAnimationFrame(() => setTimeout(go, 0));
        setTimeout(go, 100);
      });
      await figure.default(el);
      el.dataset.ready = "";
    } catch (error) {
      console.error(`Figure ${el.dataset.fig} did not start`, error);
      const note = document.createElement("p");
      note.className = "noscript";
      note.textContent = "The controls here didn’t load, so this shows the starting example. Reloading the page usually fixes it.";
      (el.querySelector(".fig-body") ?? el).append(note);
    }
  }
  /** Scenes take the most work to build, so they start one at a time, whichever is nearest to being read first. */
  const scenes = new Set<HTMLElement>();
  let building = false;
  const build = async () => {
    if (building) return;
    building = true;
    while (scenes.size) {
      const away = (el: HTMLElement) => {
        const r = el.getBoundingClientRect();
        return Math.max(0, r.top - innerHeight / 2, innerHeight / 2 - r.bottom);
      };
      const next = [...scenes].reduce((a, b) => (away(b) < away(a) ? b : a));
      scenes.delete(next);
      // Building one takes the page's attention, so it waits for the page to stop scrolling.
      await calm();
      // One that is slow to arrive, or waits to be seen, doesn't hold up the rest.
      await Promise.race([mount(next), new Promise((go) => setTimeout(go, 3000))]);
    }
    building = false;
  };
  const near = new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        near.unobserve(e.target);
        const el = e.target as HTMLElement;
        if (el.querySelector("[data-scene], .site3d")) scenes.add(el);
        else void mount(el);
      }
      void build();
    },
    { rootMargin: "900px 0px" },
  );
  for (const el of document.querySelectorAll<HTMLElement>("[data-fig]")) near.observe(el);

  const shown = new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        shown.unobserve(e.target);
        e.target.classList.add("seen");
      }
    },
    { rootMargin: "0px 0px -6% 0px", threshold: 0.02 },
  );
  for (const el of document.querySelectorAll(".reveal, .fig")) shown.observe(el);
}
