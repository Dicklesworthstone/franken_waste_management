/** Which landfill the page is about: the list of them, the search box that picks one, and each one's own file. */
import { escape } from "../html";
import { calm } from "../models/slowly";
import { START, unpack, bytes, filed, type Atlas, type Filed, type Place, type Row } from "../twin";

let atlas: Promise<Atlas> | undefined;
const address = (name: string) => document.querySelector<HTMLMetaElement>(`meta[name="${name}"]`)!.content;
async function json<T>(url: string): Promise<T> {
  const response = await fetch(url);
  if (!response.ok) throw Error(`${url}: ${response.status}`);
  return response.json();
}
export const national = () => (atlas ??= json<Atlas>(address("fwaste-atlas")).catch((e) => ((atlas = undefined), Promise.reject(e))));
/** The other mapped places, as degrees. */
export function elsewhere(a: Atlas) {
  const steps = unpack(bytes(a.dots));
  let [x, y] = [0, 0];
  const out: [number, number][] = [];
  for (let i = 0; i < steps.length; i += 2) {
    x += steps[i]!;
    y += steps[i + 1]!;
    out.push([x / 20, y / 20]);
  }
  return out;
}

const places = new Map<string, Promise<Place>>();
export function place(id: string) {
  if (!places.has(id)) {
    const p = json<Place>(`${address("fwaste-places")}${id}.json`);
    p.catch(() => places.delete(id));
    places.set(id, p);
  }
  return places.get(id)!;
}

/* ---------- The one in hand ---------- */
type Listener = (p: Place) => void;
/** Each twin's call, with the figure it shows in. */
const listeners = new Map<Listener, Element | undefined>();
let current = START;
let picks = 0;
export const chosen = () => current;
/** Calls back whenever another landfill is picked. `near` is where it shows, so that the one being read goes first. */
export const listen = (fn: Listener, near?: Element) => void listeners.set(fn, near);
/**
 * The same, and once at the start with the one in hand. Not every landfill has everything on file: a twin names what it
 * needs, passes over a landfill without it, and starts with the default one if that is all there is to start with.
 */
export async function follow(fn: (p: Filed) => void, needs: "filed" | "gas", near?: Element): Promise<void>;
export async function follow(fn: (p: Place) => void, needs: "ground", near?: Element): Promise<void>;
export async function follow(fn: (p: never) => void, needs: "filed" | "gas" | "ground", near?: Element) {
  let given = false;
  const give = (p: Place) => {
    if (needs === "ground" ? !p.ground : !filed(p) || (needs === "gas" && !p.gas)) return;
    given = true;
    (fn as Listener)(p);
  };
  listen(give, near);
  const id = current;
  const p = await place(id);
  // A twin sets itself up on its first landfill, which can wait for the page to stop scrolling, and does it in a task
  // of its own: building the twin took one already, and the page draws a frame between the two.
  await calm();
  await new Promise((go) => setTimeout(go, 0));
  // One picked while this was loading has been handed over already.
  if (id === current) give(p);
  if (given) return;
  const first = await place(START);
  if (!given) give(first);
}
/** Hands a landfill to every twin. Of several picked in a hurry, the last one counts, however slowly it loads. */
export async function choose(id: string) {
  const mine = ++picks;
  const p = await place(id);
  if (mine !== picks || id === current) return;
  current = id;
  // A twin can take a good part of a second to set itself up for another landfill on a slow machine. Each does it in a
  // task of its own, the one nearest the middle of the screen first, and the page draws its frames in between.
  const away = (el?: Element) => {
    if (!el) return 1e9;
    const r = el.getBoundingClientRect();
    return Math.max(0, r.top - innerHeight / 2, innerHeight / 2 - r.bottom);
  };
  const order = [...listeners].map(([fn, near]) => ({ fn, away: away(near) })).sort((a, b) => a.away - b.away);
  // The pick itself is drawn first: a landfill that loads at once would otherwise hold back the frame that shows it.
  await new Promise((go) => requestAnimationFrame(() => setTimeout(go, 0)));
  for (const { fn } of order) {
    // One picked since then has been handed to the rest.
    if (current !== id) return;
    fn(p);
    await new Promise((go) => setTimeout(go, 0));
  }
}

/* ---------- The search box ---------- */
export const GAS = 1;
export const GROUND = 2;
/** A ledger: filings that add up, which the Fill and Gas twins run on. */
export const LEDGER = 4;
/** Both lidar surveys of what a traced landfill gained between them, which the Lidar twin runs on. */
export const FLOWN = 8;
/** Letters and figures only, with each part of a hyphenated name a word of its own: "salem" finds Winston-Salem. */
const flat = (s: string) => s.toLowerCase().normalize("NFKD").replace(/[\p{M}.'’]/gu, "").replace(/[^a-z0-9]+/g, " ");
// Typing another letter should not normalize every city and landfill a second time.
const names = new WeakMap<Row, { name: string; city: string; state: string; key: string; title: string }>();
function searchKey(row: Row) {
  const [, name, city, state] = row;
  const cached = names.get(row);
  if (cached && cached.name === name && cached.city === city && cached.state === state) return cached;
  const title = flat(name).trim();
  const key = ` ${title} ${flat(`${city} ${state} ${STATES[state] ?? ""}`)}`;
  const entry = { name, city, state, key, title };
  names.set(row, entry);
  return entry;
}
// A short name like S&S can otherwise disappear behind seven larger sites with a word starting in S.
function exactName(row: Row, query: string) {
  if (!query) return false;
  const { title, city, state } = searchKey(row);
  if (query === title) return true;
  if (!query.startsWith(title + " ")) return false;
  const place = query.slice(title.length + 1);
  const town = flat(city).trim();
  const code = state.toLowerCase();
  const region = flat(STATES[state] ?? "").trim();
  return place === town || place === code || place === region || place === `${town} ${code}` || place === `${town} ${region}`;
}
/** Rank full names first, then filed tonnage. `needs` leaves out the ones a twin has no data for. */
export function find(rows: Row[], text: string, needs = 0) {
  const query = flat(text).trim();
  const words = query ? query.split(" ").map((word) => " " + word) : [];
  return rows
    .filter((r) => {
      if ((r[9] & needs) !== needs) return false;
      if (!words.length) return true;
      const hay = searchKey(r).key;
      return words.every((word) => hay.includes(word));
    })
    .map((row) => ({ row, exact: Number(exactName(row, query)), total: row[10].reduce((a, b) => a + b, 0) }))
    .sort((a, b) => b.exact - a.exact || b.total - a.total)
    .slice(0, 7)
    .map(({ row }) => row);
}
export function picker(root: HTMLElement, needs: number, pick: (id: string) => Promise<void>) {
  const input = root.querySelector("input")!;
  const list = root.querySelector<HTMLElement>("[role=listbox]")!;
  let hits: Row[] = [];
  let on = -1;
  const close = () => {
    list.hidden = true;
    on = -1;
    input.setAttribute("aria-expanded", "false");
    input.removeAttribute("aria-activedescendant");
  };
  const mark = () => {
    [...list.children].forEach((el, i) => el.setAttribute("aria-selected", String(i === on)));
    input.setAttribute("aria-activedescendant", `${list.id}-${on}`);
    list.children[on]?.scrollIntoView({ block: "nearest" });
  };
  const draw = async () => {
    const { sites } = await national();
    // The list took a moment to come, and by now they may be somewhere else.
    if (document.activeElement !== input) return;
    hits = find(sites, input.value === input.dataset.name ? "" : input.value, needs);
    list.innerHTML = hits.length
      ? hits.map((r, i) => `<li role="option" id="${list.id}-${i}" aria-selected="false" data-id="${r[0]}"><b>${escape(r[1])}</b><span>${r[2] ? `${escape(r[2])}, ` : ""}${r[3]}</span></li>`).join("")
      : `<li class="none" role="option" aria-disabled="true" aria-selected="false">No landfill by that name here. Try a city or a state.</li>`;
    list.hidden = false;
    list.scrollTop = 0;
    on = -1;
    input.removeAttribute("aria-activedescendant");
    input.setAttribute("aria-expanded", "true");
  };
  /** A dropped connection. The box says so once it has been left alone, and picking again asks again. */
  const lost = () =>
    setTimeout(() => {
      if (document.activeElement === input) return;
      input.value = "";
      input.placeholder = "That didn’t load. Pick again.";
    }, 150);
  const take = (id: string) => {
    close();
    input.blur();
    pick(id).catch(lost);
  };
  const open = () => void draw().catch(() => input.blur());
  input.addEventListener("focus", () => {
    input.select();
    open();
  });
  input.addEventListener("input", open);
  input.addEventListener("blur", () =>
    setTimeout(() => {
      if (document.activeElement === input) return;
      close();
      if (input.dataset.name) input.value = input.dataset.name;
    }, 120),
  );
  input.addEventListener("keydown", (event) => {
    if (event.key === "Escape") return input.blur();
    if (event.key === "Enter") {
      event.preventDefault();
      const hit = hits[Math.max(0, on)];
      if (hit) take(hit[0]);
      return;
    }
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step || !hits.length) return;
    event.preventDefault();
    on = (on + step + hits.length) % hits.length;
    mark();
  });
  // Pressing on the list leaves the focus in the box, so that the list stays open for the click, and a finger can scroll it.
  list.addEventListener("mousedown", (event) => event.preventDefault());
  list.addEventListener("click", (event) => {
    const id = (event.target as Element).closest<HTMLElement>("[data-id]")?.dataset.id;
    if (id) take(id);
  });
  return {
    show(p: { name: string }) {
      input.value = input.dataset.name = p.name;
    },
  };
}

export const STATES: Record<string, string> = Object.fromEntries(
  "AK Alaska,AL Alabama,AR Arkansas,AZ Arizona,CA California,CO Colorado,CT Connecticut,DC District of Columbia,DE Delaware,FL Florida,GA Georgia,GU Guam,HI Hawaii,IA Iowa,ID Idaho,IL Illinois,IN Indiana,KS Kansas,KY Kentucky,LA Louisiana,MA Massachusetts,MD Maryland,ME Maine,MI Michigan,MN Minnesota,MO Missouri,MS Mississippi,MT Montana,NC North Carolina,ND North Dakota,NE Nebraska,NH New Hampshire,NJ New Jersey,NM New Mexico,NV Nevada,NY New York,OH Ohio,OK Oklahoma,OR Oregon,PA Pennsylvania,PR Puerto Rico,RI Rhode Island,SC South Carolina,SD South Dakota,TN Tennessee,TX Texas,UT Utah,VA Virginia,VT Vermont,WA Washington,WI Wisconsin,WV West Virginia,WY Wyoming"
    .split(",")
    .map((s) => [s.slice(0, 2), s.slice(3)]),
);
