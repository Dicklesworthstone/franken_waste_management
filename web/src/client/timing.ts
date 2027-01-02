/** The optional annual comparison has its own input and no accept button. */
import type { Engine, Envelope, Profile } from "../engine";
import { $ } from "../figures/lib";
import { escape } from "../html";
import { scenarios, volume, type Annual } from "../timing";
import { quoteCommand } from "../workbench";

type Case = ReturnType<typeof scenarios>[number];
const sign = { gain: "Gain", loss: "Loss", tie: "Break-even", unresolved: "Sign uncertain" };
const total = (title: string, pv: Case["annual"]) =>
  `<div><dt>${title}</dt><dd data-sign="${pv.sign}">${escape(pv.text)} <small>${sign[pv.sign]}</small></dd></div>`;
const columns = ["Year", "Usual yd³", "Offer yd³", "Kept yd³", "Lost yd³", "Room left yd³", "Offer margin", "Lost margin"];

function card(c: Case) {
  const title = `${c.life} ${c.life === "1" ? "year" : "years"} · ${c.auf} short tons/yd³`;
  const body = c.years.map(([year, ...cells]) =>
    `<tr><th scope="row">${year}</th>${cells.map((text) => `<td>${escape(text)}</td>`).join("")}</tr>`).join("");
  return `<article class="timing-case"><h4>${escape(title)}</h4>
<dl>${total("At site closure", c.last)}${total("Year by year", c.annual)}</dl>
${c.changed ? '<p class="timing-change">The timing changes the sign of the net value.</p>' : ""}
<details class="raw"><summary>See all ${c.years.length} ${c.years.length === 1 ? "year" : "years"}</summary>
<p>Starting room is ${escape(c.stock)} yd³. The offer contributes ${escape(c.offer.text)} in present value. It displaces ${escape(c.displaced.text)} in present value on the annual schedule.</p>
<p>“Usual” is the volume without the offer. “Kept” is the part that still fits. The last two columns show each year’s margins before discounting.</p>
<div class="timing-scroll" role="region" tabindex="0" aria-label="Yearly volumes and margins for ${escape(title)}">
<table class="numbers"><thead><tr>${columns.map((label) => `<th scope="col">${label}</th>`).join("")}</tr></thead>
<tbody>${body}</tbody></table></div></details></article>`;
}

export function timingPanel(root: HTMLElement, engine: Engine,
  download: (button: HTMLElement, name: string, body: unknown) => void) {
  const section = $(root, "[data-timing]");
  const form = $<HTMLFormElement>(section, "[data-timing-form]");
  const flow = $<HTMLInputElement>(form, "[data-flow]");
  const note = $(section, "#timing-note");
  const output = $(section, "[data-timing-output]");
  const files = $(section, "[data-timing-files]");
  const command = $(files, "[data-timing-command]");
  const review = $(section, "[data-timing-review]");
  const verify = $(review, "[data-timing-check]");
  const save = $(files, "[data-save-timing]");
  let request: { profile: Profile; cut: string } | undefined;
  let answer: Envelope<Annual> | undefined;

  const clear = () => {
    answer = undefined;
    flow.removeAttribute("aria-invalid");
    output.hidden = files.hidden = review.hidden = true;
    output.replaceChildren();
    note.textContent = command.textContent = verify.textContent = "";
  };

  function compare() {
    clear();
    if (!request) return;
    const cy = volume(flow.value);
    if (!cy) {
      note.textContent = "Enter a positive volume in cubic yards, up to 12 digits with up to six decimal places.";
      flow.setAttribute("aria-invalid", "true");
      flow.focus();
      return;
    }
    const { profile, cut } = request;
    try {
      const reply = engine.annual(profile, cy, new Date(cut));
      if (reply.as_of !== cut || reply.verb !== "quote.special") throw Error("Wrong quote");
      if (!reply.ok) {
        const reason = reply.refusals[0];
        note.textContent = reason ? `${reason.code} · ${reason.cause}. ${reason.next.why}` :
          (reply.next_actions[0]?.why || "Check the annual volume and offer terms.");
      } else {
        const rows = scenarios(reply, profile, cy, cut);
        const changed = rows.filter((c) => c.changed).length;
        note.textContent = `Net present value in real USD on ${cut.slice(0, 10)}, rounded to cents. ${changed
          ? `Timing changes the sign in ${changed} of ${rows.length} ${rows.length === 1 ? "case" : "cases"}.`
          : "The price above still uses the site’s original closing year."}`;
        output.innerHTML = rows.map(card).join("") +
          "<p>Each delivery gets priority that year. Other waste can go elsewhere without a penalty. Margins include closure costs. Payments fall at year end. This estimate assumes no expansion, no daily bottleneck and no other uses for the space. It cannot approve a load or certify a price.</p>";
        output.hidden = false;
      }
      answer = reply;
      command.textContent = quoteCommand(cut, cy);
      if (reply.ok) {
        verify.textContent = `python3 -I -B tools/decision_checks/check.py measurement \\
  --profile "$HOME/Downloads/my-offer.json" \\
  --quote "$HOME/Downloads/my-timing.json" \\
  --annual-cy ${cy} --as-of ${cut}`;
        review.hidden = false;
      }
      files.hidden = false;
    } catch {
      clear();
      note.textContent = "Couldn’t verify this comparison. Check the volume and reload the matching engine before trying again.";
    }
  }
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    compare();
  });
  flow.addEventListener("input", clear);
  $(form, "[data-try-flow]").addEventListener("click", () => {
    flow.value = "1,000,000";
    compare();
  });
  save.addEventListener("click", () => {
    if (answer && request) download(save, "my-timing.json", answer);
  });

  return (current?: typeof request) => {
    clear();
    request = current;
    form.hidden = !current;
    note.textContent = current ? (flow.value ? "Compare again for the current offer." : "Choose a volume or try the example.") :
      "Complete the offer and check its waste approval first.";
  };
}
