/** Replays the agent's session: each command is typed out, then answered by the engine. */
import { load } from "../client/engine";
import { TURNS } from "../session";
import { $, $$, reduced, took } from "./lib";

export default async function (root: HTMLElement) {
  const engine = await load();
  const items = $$(root, "[data-turn]");
  const button = $<HTMLButtonElement>(root, "[data-replay]");
  const spent = $(root, "[data-ms]");
  let playing = 0;
  const wait = (ms: number) => new Promise((done) => setTimeout(done, reduced ? 0 : ms));
  const play = async () => {
    const mine = ++playing;
    button.setAttribute("aria-busy", "true");
    for (const li of items) li.classList.add("waiting");
    let total = 0;
    for (const [i, li] of items.entries()) {
      const t = TURNS[i]!;
      const cmd = $(li, ".cmd");
      const reply = $(li, ".reply");
      // The last answer keeps its place, unseen, until the new one takes it, and the command's untyped part keeps
      // its own, so nothing below moves while the session plays.
      reply.style.visibility = "hidden";
      li.classList.remove("waiting");
      cmd.innerHTML = "<b>$</b> ";
      const typed = document.createTextNode("");
      const rest = document.createElement("span");
      rest.style.visibility = "hidden";
      cmd.append(typed, rest);
      for (let n = 0; n <= t.command.length; n += 2) {
        typed.data = t.command.slice(0, n);
        rest.textContent = t.command.slice(n);
        await wait(11);
        if (playing !== mine) return;
      }
      typed.data = t.command;
      rest.remove();
      const from = performance.now();
      const answer = await t.run(engine);
      total += performance.now() - from;
      await wait(160);
      if (playing !== mine) return;
      reply.innerHTML = t.show(answer);
      reply.style.visibility = "";
      spent.textContent = `${i + 1} ${i ? "commands" : "command"} in ${took(total)}`;
      await wait(520);
      if (playing !== mine) return;
    }
    button.removeAttribute("aria-busy");
  };
  button.addEventListener("click", () => void play());
  if (reduced) return;
  // Plays once by itself when it is first in view.
  const seen = new IntersectionObserver(
    (entries) => {
      if (!entries.at(-1)!.isIntersecting) return;
      seen.disconnect();
      void play();
    },
    { threshold: 0.35 },
  );
  seen.observe(root);
}
