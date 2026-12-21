/** Which landfill the page is about: the list of them, the search box that picks one, and each one's own file. */
import { escape } from "../html";
import { START, unpack, bytes, type Atlas, type Place, type Row } from "../twin";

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
const listeners = new Set<Listener>();
let current = START;
export const chosen = () => current;
/** Calls back now, and whenever another landfill is picked. */
export async function follow(fn: Listener) {
  listeners.add(fn);
  fn(await place(current));
}
export async function choose(id: string) {
  const p = await place(id);
  if (id === current) return p;
  current = id;
  for (const fn of listeners) fn(p);
  return p;
}

/* ---------- The search box ---------- */
export const GAS = 1;
export const GROUND = 2;
const flat = (s: string) => s.toLowerCase().normalize("NFKD").replace(/[^a-z0-9 ]/g, "");
/** Finds landfills by name, city or state, largest first. `needs` leaves out the ones a twin has no data for. */
export function find(rows: Row[], text: string, needs = 0) {
  const words = flat(text).split(/\s+/).filter(Boolean);
  const total = (r: Row) => r[10].reduce((a, b) => a + b, 0);
  return rows
    .filter((r) => (r[9] & needs) === needs)
    .filter((r) => {
      const hay = ` ${flat(`${r[1]} ${r[2]} ${r[3]} ${STATES[r[3]] ?? ""}`)}`;
      return words.every((w) => hay.includes(` ${w}`));
    })
    .sort((a, b) => total(b) - total(a))
    .slice(0, 7);
}
export function picker(root: HTMLElement, needs: number, pick: (id: string) => void) {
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
    if (on >= 0) input.setAttribute("aria-activedescendant", `${list.id}-${on}`);
  };
  const draw = async () => {
    const { sites } = await national();
    hits = find(sites, input.value === input.dataset.name ? "" : input.value, needs);
    list.innerHTML = hits.length
      ? hits.map((r, i) => `<li role="option" id="${list.id}-${i}" aria-selected="false" data-id="${r[0]}"><b>${escape(r[1])}</b><span>${escape(r[2])}, ${r[3]}</span></li>`).join("")
      : `<li class="none" role="option" aria-disabled="true" aria-selected="false">No landfill by that name here. Try a city or a state.</li>`;
    list.hidden = false;
    on = -1;
    input.setAttribute("aria-expanded", "true");
  };
  const take = (id: string) => {
    close();
    input.blur();
    pick(id);
  };
  input.addEventListener("focus", () => {
    input.select();
    void draw();
  });
  input.addEventListener("input", () => void draw());
  input.addEventListener("blur", () =>
    setTimeout(() => {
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
  // Before the input loses focus and the list closes.
  list.addEventListener("pointerdown", (event) => {
    const id = (event.target as Element).closest<HTMLElement>("[data-id]")?.dataset.id;
    if (!id) return;
    event.preventDefault();
    take(id);
  });
  return {
    show(p: { name: string }) {
      input.value = input.dataset.name = p.name;
    },
  };
}

export const STATES: Record<string, string> = Object.fromEntries(
  "AK Alaska,AL Alabama,AR Arkansas,AZ Arizona,CA California,CO Colorado,CT Connecticut,DC District of Columbia,DE Delaware,FL Florida,GA Georgia,HI Hawaii,IA Iowa,ID Idaho,IL Illinois,IN Indiana,KS Kansas,KY Kentucky,LA Louisiana,MA Massachusetts,MD Maryland,ME Maine,MI Michigan,MN Minnesota,MO Missouri,MS Mississippi,MT Montana,NC North Carolina,ND North Dakota,NE Nebraska,NH New Hampshire,NJ New Jersey,NM New Mexico,NV Nevada,NY New York,OH Ohio,OK Oklahoma,OR Oregon,PA Pennsylvania,PR Puerto Rico,RI Rhode Island,SC South Carolina,SD South Dakota,TN Tennessee,TX Texas,UT Utah,VA Virginia,VT Vermont,WA Washington,WI Wisconsin,WV West Virginia,WY Wyoming"
    .split(",")
    .map((s) => [s.slice(0, 2), s.slice(3)]),
);
