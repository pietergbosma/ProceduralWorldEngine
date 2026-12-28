import { createServer } from "node:http";
import { readFile, mkdtemp, rm } from "node:fs/promises";
import { spawn } from "node:child_process";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";

const root = process.argv[2] || "target/pages-site";
const types = new Map([
  ["index.html", "text/html"], ["web/render/index.html", "text/html"],
  ["web/render/main.js", "text/javascript"], ["web/render/backends.js", "text/javascript"],
  ["web/render/shaders.js", "text/javascript"], ["web/render/pbr.wgsl", "text/plain"],
  ["target/browser-smoke/pkg/browser_bridge.js", "text/javascript"],
  ["target/browser-smoke/pkg/browser_bridge_bg.wasm", "application/wasm"],
]);
const prefix = "/ProceduralWorldEngine/";
const server = createServer(async (req, res) => {
  const path = new URL(req.url, "http://localhost").pathname;
  const file = path === prefix ? "index.html" : path.startsWith(prefix) ? path.slice(prefix.length) : "";
  if (!types.has(file)) { res.writeHead(404).end(); return; }
  try { res.writeHead(200, { "Content-Type": types.get(file) }).end(await readFile(join(root, file))); }
  catch { if (!res.headersSent) res.writeHead(500); res.end(); }
});
await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
const base = "http://127.0.0.1:" + server.address().port + prefix;
let chrome, socket, profile;
try {
  for (const [file, type] of types) {
    const response = await fetch(base + file);
    if (!response.ok || response.headers.get("content-type") !== type) throw Error("Failed: " + file);
    if (type === "application/wasm") await WebAssembly.compile(await response.arrayBuffer());
    else await response.text();
  }
  console.log("Alle statische resources en WASM gecontroleerd onder " + prefix);
  if (process.argv.includes("--chrome")) {
    profile = await mkdtemp(join(tmpdir(), "pwe-pages-"));
    const executable = process.env.CHROME_PATH || (process.platform === "win32"
      ? "C:/Program Files (x86)/Google/Chrome/Application/chrome.exe" : "google-chrome");
    chrome = spawn(executable, ["--headless=new", "--remote-debugging-port=0",
      "--user-data-dir=" + profile, "--no-first-run", "about:blank"], { windowsHide: true, stdio: "ignore" });
    let launchError;
    chrome.on("error", e => { launchError = e; });
    let port;
    for (let i=0; i<200; i++) {
      if (launchError) throw launchError;
      try { port = Number((await readFile(join(profile, "DevToolsActivePort"), "utf8")).split("\n")[0]); break; }
      catch { await delay(100); }
    }
    if (!port) throw Error("Chrome did not start");
    const pages = await (await fetch("http://127.0.0.1:" + port + "/json/list")).json();
    socket = new WebSocket(pages.find(p => p.type === "page").webSocketDebuggerUrl);
    await new Promise((ok, no) => { socket.onopen = ok; socket.onerror = no; });
    let id = 0;
    const pending = new Map();
    socket.onmessage = e => {
      const m = JSON.parse(e.data), p = pending.get(m.id);
      if (p) { pending.delete(m.id); m.error ? p.reject(m.error) : p.resolve(m.result); }
    };
    const send = (method, params = {}) => new Promise((resolve, reject) => {
      const n = ++id; pending.set(n, { resolve, reject }); socket.send(JSON.stringify({ id: n, method, params }));
    });
    await send("Page.navigate", { url: base + "?diagnostics=1" });
    let result;
    for (let i=0; i<200; i++) {
      await delay(100);
      const r = await send("Runtime.evaluate", {
        expression: "window.__pweDiagnostics || null", returnByValue: true });
      result = r.result?.value;
      if (result?.backend && result.backend !== "unavailable" &&
          (!result.navigatorGpu || result.adapter !== "not requested")) break;
    }
    if (!result?.backend || result.backend === "unavailable") throw Error("Render demo failed");
    console.log(JSON.stringify(result));
  }
} finally {
  socket?.close(); chrome?.kill(); server.close();
  if (profile) { await delay(500); await rm(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }); }
}
