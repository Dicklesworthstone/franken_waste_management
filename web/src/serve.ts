/** A local preview of out/: `bun run serve [port]`. Nothing is cached, so a rebuild shows on reload. */
import { existsSync, readFileSync, statSync } from "node:fs";
import { join, normalize, resolve } from "node:path";

const out = resolve(import.meta.dir, "../out");
/** Old addresses, from the same file Cloudflare reads. */
function moved(path: string) {
  const rules = join(out, "_redirects");
  if (!existsSync(rules)) return;
  const rule = readFileSync(rules, "utf8").split("\n").map((line) => line.split(" ")).find(([from]) => from === path);
  return rule && Response.redirect(rule[1]!, Number(rule[2]));
}
export function serve(port = 0) {
  return Bun.serve({
    port,
    hostname: "127.0.0.1",
    fetch(req) {
      const path = normalize(decodeURIComponent(new URL(req.url).pathname));
      const elsewhere = moved(path);
      if (elsewhere) return elsewhere;
      let file = join(out, path);
      if (statSync(file, { throwIfNoEntry: false })?.isDirectory()) file = join(file, "index.html");
      const found = statSync(file, { throwIfNoEntry: false })?.isFile();
      return new Response(Bun.file(found ? file : join(out, "404.html")), {
        status: found ? 200 : 404,
        headers: { "cache-control": "no-store" },
      });
    },
  });
}
if (import.meta.main) console.log(`http://127.0.0.1:${serve(Number(process.argv[2] ?? 8791)).port}/`);
