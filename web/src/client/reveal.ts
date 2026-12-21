/** Mounts figures as they come near, and brings sections in as they are reached. */
type Figure = { default: (root: HTMLElement) => void | Promise<void> };

export function mountAll(figures: Record<string, () => Promise<Figure>>) {
  async function mount(el: HTMLElement) {
    const load = figures[el.dataset.fig!];
    if (!load) return;
    try {
      await (await load()).default(el);
      el.dataset.ready = "";
    } catch (error) {
      console.error(`Figure ${el.dataset.fig} did not start`, error);
      const note = document.createElement("p");
      note.className = "noscript";
      note.textContent = "The controls here didn’t load, so this shows the starting example. Reloading the page usually fixes it.";
      (el.querySelector(".fig-body") ?? el).append(note);
    }
  }
  const near = new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        near.unobserve(e.target);
        void mount(e.target as HTMLElement);
      }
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
