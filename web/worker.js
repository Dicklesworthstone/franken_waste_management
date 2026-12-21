// Runs before the static assets: one canonical address, and the right type for the engine.
export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    // Only the real hosts redirect, so a local preview over plain HTTP still works.
    if (url.hostname === "www.franken-waste.com" || (url.hostname === "franken-waste.com" && url.protocol === "http:")) {
      url.hostname = "franken-waste.com";
      url.protocol = "https:";
      return Response.redirect(url.href, 308);
    }
    const response = await env.ASSETS.fetch(request);
    if (url.pathname.endsWith(".wasm") && response.ok) {
      // Streaming compilation needs application/wasm; the engine's name carries its hash.
      const typed = new Response(response.body, response);
      typed.headers.set("Content-Type", "application/wasm");
      typed.headers.set("Cache-Control", "public, max-age=31536000, immutable");
      return typed;
    }
    return response;
  },
};
