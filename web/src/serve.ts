/** A local preview of out/: `bun run serve [port]`. Nothing is cached, so a rebuild shows on reload. */
import { statSync } from "node:fs";
import { join, normalize, resolve } from "node:path";

const out = resolve(import.meta.dir, "../out");
export function serve(port = 0) {
  return Bun.serve({
    port,
    hostname: "127.0.0.1",
    fetch(req) {
      const path = normalize(decodeURIComponent(new URL(req.url).pathname));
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
