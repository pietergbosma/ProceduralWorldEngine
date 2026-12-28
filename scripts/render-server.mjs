import { createServer } from "node:http";
import { readFile } from "node:fs/promises";

const files = new Map([
  ["/web/render/pbr.wgsl", ["web/render/pbr.wgsl", "text/plain"]],
  ...["index.html", "main.js", "backends.js", "shaders.js"].map(name =>
    ["/web/render/" + name, ["web/render/" + name, name.endsWith(".html") ? "text/html" : "text/javascript"]]),
  ["/target/browser-smoke/pkg/browser_bridge.js", ["target/browser-smoke/pkg/browser_bridge.js", "text/javascript"]],
  ["/target/browser-smoke/pkg/browser_bridge_bg.wasm", ["target/browser-smoke/pkg/browser_bridge_bg.wasm", "application/wasm"]],
]);
const server = createServer(async (req, res) => {
  const path = new URL(req.url, "http://localhost").pathname;
  if (path === "/") { res.writeHead(302, {Location:"/web/render/index.html"}).end(); return; }
  const entry = files.get(path);
  if (!entry) { res.writeHead(404).end(); return; }
  try { res.writeHead(200, {"Content-Type":entry[1]}).end(await readFile(entry[0])); }
  catch { if (!res.headersSent) res.writeHead(500); res.end(); }
});
server.listen(Number(process.env.PORT || 8080), "127.0.0.1", () =>
  console.log("Render demo http://127.0.0.1:" + server.address().port + "/"));
