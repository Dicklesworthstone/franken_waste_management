import { escape } from "./html";
import { icon } from "./parts";

export { escape };
export const origin = "https://franken-waste.com";
/** Where this build is served. Link previews are fetched from here; the canonical address is always `origin`. */
export const host = process.env.SITE_ORIGIN?.replace(/\/$/, "") || origin;
export const repo = "https://github.com/Dicklesworthstone/franken_waste_management";

/** A landfill in section: its permitted outline, two buried lifts and the load being placed on top. */
export const mark = `<svg class="mark" viewBox="0 0 42 34" aria-hidden="true"><path class="rim" d="M3 30 14.500 8h13L39 30z"/><path class="lift" d="M8.700 24.500h24.600M12 18h18"/><path class="load" d="M17.600 11.500h6.800l1.800 3.600H15.800z"/></svg>`;

export interface Shell {
  title: string;
  path: string;
  body: string;
  description?: string;
  /** The middle of the header: the chapters of the home page, or the site's sections. */
  nav?: string;
  dock?: string;
  head?: string;
  /** The last thing in the body. */
  tail?: string;
  /** The canonical address, where it is another page's. */
  canonical?: string;
  solid?: boolean;
  /** The page's share card, with its content hash, and what it shows. */
  share: { src: string; wide?: string; alt: string };
  version: (file: string) => string;
}

const PAGES = [
  ["/", "Overview"],
  ["/quote/", "Price an offer"],
  ["/plan/", "The plan"],
] as const;
const site = (path: string, inMenu = false) =>
  PAGES.filter(([to]) => !(inMenu && path === "" && to === "/"))
    .map(
      ([to, label]) =>
        `<a href="${to}"${path === to || (to === "/plan/" && path.startsWith("/plan/")) ? ' aria-current="page"' : ""}><span class="joint" aria-hidden="true"></span>${label}</a>`,
    )
    .join("");

export const DESCRIPTION =
  "Digital twins of real American landfills, running in your browser. Rain a year of weather on the next cell, move the closing date, see the gas to come, and price the next load against all of it.";

export function shell(o: Shell) {
  const description = o.description ?? DESCRIPTION;
  const full = o.path === "/" ? o.title : `${o.title} · FrankenWaste`;
  const meta = (list: [string, string][]) =>
    list.map(([k, v]) => `<meta ${k.startsWith("og:") ? "property" : "name"}="${k}" content="${escape(v)}">`).join("");
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover"><meta name="theme-color" content="#090a07"><title>${escape(full)}</title><link rel="canonical" href="${origin + (o.canonical ?? o.path)}">${meta([
    ["description", description],
    ["og:type", "website"],
    ["og:site_name", "FrankenWaste"],
    ["og:title", full],
    ["og:description", description],
    ["og:url", host + o.path],
    ["og:image", host + o.share.src],
    ["og:image:type", "image/jpeg"],
    ["og:image:width", "1200"],
    ["og:image:height", "630"],
    ["og:image:alt", o.share.alt],
    ["twitter:card", "summary_large_image"],
    ["twitter:title", full],
    ["twitter:description", description],
    ["twitter:image", host + (o.share.wide ?? o.share.src)],
    ["twitter:image:alt", o.share.alt],
  ])}<link rel="icon" href="/icon.svg" type="image/svg+xml"><link rel="apple-touch-icon" href="/media/icon-180.png"><link rel="preload" href="/fonts/inter-latin.woff2" as="font" type="font/woff2" crossorigin><link rel="preload" href="/fonts/mono-latin.woff2" as="font" type="font/woff2" crossorigin><link rel="stylesheet" href="${o.version("/site.css")}">${o.head ?? ""}<script type="module" src="${o.version("/site.js")}"></script></head>
<body class="${[o.solid && "solid", o.dock && "docked"].filter(Boolean).join(" ")}"><a class="skip" href="#main">Skip to content</a><header class="top"><div class="bar"><a href="/" class="brand">${mark}FrankenWaste</a><nav class="chapters" aria-label="${o.nav ? "Chapters" : "Site"}">${o.nav ?? site(o.path)}</nav><div class="tools"><a class="find" href="/search/" data-palette aria-label="Search the plan">${icon("search")}<span>Search</span><kbd>/</kbd></a><a class="btn go sm" href="${o.path === "/quote/" ? repo : "/quote/"}">${o.path === "/quote/" ? `GitHub${icon("out")}` : "Price an offer"}</a><details class="menu"><summary aria-label="Menu">${icon("menu")}</summary><nav aria-label="Menu">${o.nav ? o.nav + site("", true) : site(o.path, true)}<a class="btn go" href="${repo}">GitHub${icon("out")}</a></nav></details></div></div><span class="progress" aria-hidden="true"><i></i></span></header>
<main id="main">${o.body}</main><footer class="end"><div class="wrap"><a href="/" class="brand">${mark}FrankenWaste</a><span>Digital twins and exact pricing for landfills, in Rust.</span><a href="/quote/">Price an offer</a><a href="/plan/">The plan</a><a href="${repo}">GitHub</a><a href="${repo}/blob/main/LICENSE">MIT with a rider</a></div></footer>${o.dock ? `<nav class="dock" aria-label="Quick navigation"><ul>${o.dock}</ul></nav>` : ""}${o.tail ?? ""}</body></html>`;
}
