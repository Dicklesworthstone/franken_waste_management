/** Small shared pieces for the figures: a frame loop that sleeps off screen, canvases that fit, and controls. */
import { calm } from "../models/slowly";
import type { Grew, Measured } from "../twin";

// The figures are also imported by tests and by the stills script, where there is no window.
/** Resolves when the page has a moment to spare and isn't scrolling, or after a few seconds without one. */
export const quiet = () =>
  calm().then(() => new Promise<void>((go) => ("requestIdleCallback" in window ? requestIdleCallback(() => go(), { timeout: 3000 }) : setTimeout(go, 300))));
export const reduced = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

export const $ = <T extends Element = HTMLElement>(root: ParentNode, selector: string): T => {
  const el = root.querySelector<T>(selector);
  if (!el) throw Error("Missing " + selector);
  return el;
};
export const $$ = <T extends Element = HTMLElement>(root: ParentNode, selector: string): T[] => [
  ...root.querySelectorAll<T>(selector),
];
/** The last year a landfill filed any waste, given its first year and its yearly tonnages. Some go on filing none. */
export const lastWaste = (start: number, tons: number[]) => start + tons.findLastIndex((t) => t > 0);
export const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
export const mix = (a: number, b: number, t: number) => a + (b - a) * t;
export const smooth = (t: number) => {
  const c = clamp(t, 0, 1);
  return c * c * (3 - 2 * c);
};
/** How far to move towards a goal in one frame: smoothly, or at once for someone who has asked for less motion. */
export const glide = (dt: number, rate: number) => (reduced ? 1 : 1 - Math.exp(-dt * rate));
/**
 * One formatter for each number of digits. `toLocaleString` with options makes a new one every time it is called, which
 * took 80 µs of a phone's frame for each figure a scene's readout shows; the text is the same.
 */
const formats = new Map<number, Intl.NumberFormat>();
/** Minus signs and grouping the way the text around the figures sets them. What rounds to nothing has no sign. */
export const fmt = (v: number, digits = 0) => {
  let f = formats.get(digits);
  if (!f) formats.set(digits, (f = new Intl.NumberFormat("en-US", { minimumFractionDigits: digits, maximumFractionDigits: digits })));
  return f.format(v).replace(/^-(?=[0.]*$)/, "").replace("-", "−");
};

/** A large quantity as a person would say it: 940, 12,400, 76K, 1.07M, 8.40B. Each unit starts where the last would round up into it. */
export const amount = (v: number) => {
  const a = Math.abs(v);
  if (a < 19_999.5) return fmt(v);
  if (a < 999_500) return `${fmt(v / 1e3)}K`;
  if (a < 9_995_000) return `${fmt(v / 1e6, 2)}M`;
  return a < 999_950_000 ? `${fmt(v / 1e6, 1)}M` : `${fmt(v / 1e9, 2)}B`;
};
/**
 * What a traced landfill stands above the ground around it, on its 6.25 m square (twin.ts `measure`), as a sentence
 * for a source line with a space before it; nothing where it has not been measured.
 */
export function rises(m: Measured | undefined) {
  if (!m) return "";
  const years = [...new Set((m.lidar ?? []).map((l) => flew(l.flown)))].sort();
  const on = years.length ? `On USGS lidar flown in ${listed(years)}` : "On USGS 3DEP ground";
  const what = m.edge ? "the part of the landfill on this square" : "the landfill";
  // A landfill in a pit shows mostly as a hollow below the ground around it.
  const pit = m.below > m.above ? `, and below that ground lies a pit of ${amount(m.below)} m³` : "";
  const top = fmt(m.top, m.top < 10 ? 1 : 0);
  return ` ${on}, ${what} rises up to ${top} m above the ground around it, ${amount(m.above)} m³ in all${pit}.`;
}
/** "2021", "2021 and 2023", "2019, 2021 and 2023". */
export const listed = (words: string[]) => (words.length > 1 ? `${words.slice(0, -1).join(", ")} and ${words.at(-1)}` : (words[0] ?? ""));
/** The years a survey flew in: "2017", or "2021–22" where it ran into a second year. */
const flew = ([first, last]: [string, string]) => {
  const [a, b] = [first.slice(0, 4), last.slice(0, 4)];
  return a === b ? a : `${a}–${b.slice(2)}`;
};
/**
 * What a traced landfill gained between two lidar surveys of its square, as its source line says it. With `filed`, a
 * landfill with a ledger, wholly on its square, also gives the tonnes it filed between the two flights, and those tonnes
 * for each cubic metre gained: at the least and the most the flights' days allow.
 */
export function grown(g: Grew | undefined, edge = false, filed = false) {
  if (!g) return "";
  const what = edge ? "the part of it on this square" : "it";
  const change =
    Math.abs(g.gained) < 10_000 ? `${what} changed by less than 10,000 m³` : g.gained > 0 ? `${what} gained ${amount(g.gained)} m³` : `${what} sank by ${amount(-g.gained)} m³`;
  let tonnes = "";
  // Past the square's edge only part of it is measured, and the tonnes are the whole landfill's.
  if (filed && !edge && g.tonnes && g.gained >= 50_000) {
    const [low, high] = g.tonnes;
    const range = (a: string, b: string) => (a === b ? a : `${a} to ${b}`);
    const per = range(fmt(low / g.gained, 2), fmt(high / g.gained, 2));
    tonnes = `, while it filed ${range(amount(low), amount(high))} t: ${per} t for each m³ gained`;
  }
  return ` Between the lidar flown in ${flew(g.flown[0])} and in ${flew(g.flown[1])}, ${change}${tonnes}.`;
}
/** mulberry32: the figures that draw lots are repeatable from their seed. */
export function rng(seed: number) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export interface Loop {
  running: boolean;
  /** Draws one frame soon, whether or not the loop is running. */
  poke(): void;
  /**
   * Runs about ten times a second instead of every frame, for a scene whose still picture is showing. A frame always
   * due would leave the page no spare time between frames to build the scene in.
   */
  sparing: boolean;
}

/** Calls draw on every frame while `root` is on screen and the page is visible. */
export function loop(root: Element, draw: (dt: number, now: number) => void, running = !reduced): Loop {
  let raf = 0;
  let last = 0;
  /** Within a few lines of the screen, where a frame asked for is drawn, so that what scrolls in is up to date. */
  let near = false;
  /**
   * On the screen itself, where a running loop draws every frame. On a wide screen the scenes a section away are a
   * pixel out of sight, and drew every frame for nobody.
   */
  let seen = false;
  let once = false;
  let sparing = false;
  let later = 0;
  const tick = (now: number) => {
    raf = 0;
    once = false;
    const dt = Math.min(0.05, Math.max(0, (now - last) / 1000));
    last = now;
    draw(dt, now);
    if (!running) return;
    if (!sparing) wake();
    else
      later ||= window.setTimeout(() => {
        later = 0;
        wake();
      }, 100);
  };
  const wake = () => {
    if (raf || document.hidden || !near || !((running && seen) || once)) return;
    if (!last || performance.now() - last > 100) last = performance.now() - 16;
    raf = requestAnimationFrame(tick);
  };
  new IntersectionObserver(
    (entries) => {
      // Several changes can arrive together, oldest first.
      near = entries.at(-1)!.isIntersecting;
      if (!near && raf) {
        cancelAnimationFrame(raf);
        raf = 0;
      }
      // Its state moves only in its frames: one drawn now is the one it shows when it comes into sight.
      if (near && running) once = true;
      wake();
    },
    { rootMargin: "60px" },
  ).observe(root);
  new IntersectionObserver((entries) => {
    seen = entries.at(-1)!.isIntersecting;
    wake();
  }).observe(root);
  document.addEventListener("visibilitychange", wake);
  return {
    get running() {
      return running;
    },
    set running(v) {
      running = v;
      wake();
    },
    poke() {
      once = true;
      wake();
    },
    get sparing() {
      return sparing;
    },
    set sparing(v) {
      sparing = v;
      if (v || !later) return;
      clearTimeout(later);
      later = 0;
      wake();
    },
  };
}

/**
 * A play button and what it runs. `step` moves the timeline on. A scene calls it from its own frames; where there is no
 * scene, the player keeps time by itself. `halt` hears of every stop.
 */
export function player(root: HTMLElement, what: string, o: { step: (dt: number) => void; rewind?: () => void; halt?: () => void; scene?: { play(on: boolean): void } }) {
  const button = $<HTMLButtonElement>(root, "[data-play]");
  const clock = o.scene ? undefined : loop(root, o.step, false);
  let mode: "paused" | "auto" | "manual" = "paused";
  const play = (v: boolean, byHand = false) => {
    mode = v ? (byHand ? "manual" : "auto") : "paused";
    button.setAttribute("aria-pressed", String(!v));
    button.setAttribute("aria-label", `${v ? "Pause" : "Play"} ${what}`);
    if (clock) clock.running = v;
    else o.scene!.play(v);
    if (!v) o.halt?.();
  };
  button.addEventListener("click", () => {
    if (mode === "paused") o.rewind?.();
    play(mode === "paused", true);
  });
  return {
    get on() {
      return mode !== "paused";
    },
    play,
    /** A slow scene can rest until someone presses Play. */
    pauseAutoplay() {
      if (mode === "auto") play(false);
    },
    step: o.step,
  };
}

/** Keeps a canvas at its displayed size. Calls back with CSS pixels after every change. */
export function fit(
  canvas: HTMLCanvasElement,
  onSize: (w: number, h: number, ratio: number) => void,
  maxRatio = 2,
) {
  const apply = () => {
    const { clientWidth: w, clientHeight: h } = canvas;
    if (!w || !h) return;
    const ratio = Math.min(maxRatio, devicePixelRatio || 1);
    const pw = Math.round(w * ratio);
    const ph = Math.round(h * ratio);
    if (canvas.width !== pw || canvas.height !== ph) {
      canvas.width = pw;
      canvas.height = ph;
    }
    onSize(w, h, ratio);
  };
  new ResizeObserver(apply).observe(canvas);
  apply();
}

/**
 * Calls back with the width of an element, so that drawn text keeps its size on a phone. Not rounded: a drawing made
 * that wide is as tall as home.css holds its plot before the figure starts, and narrow exactly when the container query
 * there makes it so.
 */
export function onWidth(el: Element, draw: (w: number) => void) {
  let last = 0;
  const apply = () => {
    const w = Math.max(280, el.getBoundingClientRect().width);
    if (w === last) return;
    last = w;
    draw(w);
  };
  new ResizeObserver(apply).observe(el);
  apply();
}

export interface Slider {
  value: number;
  set(v: number): void;
}
/** Binds a range control: keeps its fill and its readout in step with its value. */
export function range(
  root: ParentNode,
  name: string,
  shown: (v: number) => string,
  onInput: (v: number) => void,
): Slider {
  const label = $(root, `[data-range="${name}"]`);
  const input = $<HTMLInputElement>(label, "input");
  const output = $<HTMLOutputElement>(label, "output");
  const paint = () => {
    const lo = Number(input.min);
    const hi = Number(input.max);
    const v = Number(input.value);
    input.style.setProperty("--p", `${((v - lo) / (hi - lo)) * 100}%`);
    const text = shown(slider.value);
    output.textContent = text;
    input.setAttribute("aria-valuetext", text);
  };
  const slider: Slider = {
    value: Number(input.value),
    /** The readout keeps exact values that the slider's own steps cannot hold. */
    set(v) {
      slider.value = v;
      input.value = String(v);
      paint();
    },
  };
  input.addEventListener("input", () => {
    slider.value = Number(input.value);
    paint();
    onInput(slider.value);
  });
  paint();
  // It may have been moved before its script arrived. The figure hears of it once it has finished starting.
  if (slider.value !== Number(input.defaultValue)) queueMicrotask(() => onInput(slider.value));
  return slider;
}

export function seg(root: ParentNode, name: string, onPick: (v: string) => void) {
  const group = $(root, `[data-seg="${name}"]`);
  const buttons = $$<HTMLButtonElement>(group, "button");
  const state = {
    value: buttons.find((b) => b.getAttribute("aria-pressed") === "true")?.dataset.v ?? "",
    set(v: string) {
      state.value = v;
      for (const b of buttons) b.setAttribute("aria-pressed", String(b.dataset.v === v));
    },
  };
  group.addEventListener("click", (event) => {
    const button = (event.target as Element).closest<HTMLButtonElement>("button");
    if (!button) return;
    state.set(button.dataset.v!);
    onPick(state.value);
  });
  return state;
}

/** How long the engine took. Some browsers round their clocks to a whole millisecond, so a short run can read as none. */
export const took = (ms: number) => (ms < 0.05 ? "under 1 ms" : ms >= 2000 ? `${(ms / 1000).toFixed(1)} s` : `${ms < 9.95 ? ms.toFixed(1) : Math.round(ms).toLocaleString("en-US")} ms`);
