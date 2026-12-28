import { createServer } from "node:http";
import { readFile, mkdtemp, rm, writeFile } from "node:fs/promises";
import { spawn } from "node:child_process";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";

const files = new Map([
  ["/web/render/pbr.wgsl", ["web/render/pbr.wgsl", "text/plain"]],
  ...["index.html", "main.js", "backends.js", "shaders.js"].map(name =>
    ["/web/render/" + name, ["web/render/" + name, name.endsWith(".html") ? "text/html" : "text/javascript"]]),
  ["/tests/browser-smoke/index.html", ["tests/browser-smoke/index.html", "text/html"]],
  ["/tests/browser-smoke/smoke.js", ["tests/browser-smoke/smoke.js", "text/javascript"]],
  ["/tests/browser-smoke/game-definition.js", ["tests/browser-smoke/game-definition.js", "text/javascript"]],
  ["/tests/browser-smoke/gameplay.js", ["tests/browser-smoke/gameplay.js", "text/javascript"]],
  ["/tests/browser-smoke/terrain.js", ["tests/browser-smoke/terrain.js", "text/javascript"]],
  ["/tests/browser-smoke/physics.js", ["tests/browser-smoke/physics.js", "text/javascript"]],
  ["/tests/fixtures/game-v1.json", ["tests/fixtures/game-v1.json", "application/json"]],
  ["/tests/fixtures/collect-five.json", ["tests/fixtures/collect-five.json", "application/json"]],
  ["/target/browser-smoke/pkg/browser_bridge.js", ["target/browser-smoke/pkg/browser_bridge.js", "text/javascript"]],
  ["/target/browser-smoke/pkg/browser_bridge_bg.wasm", ["target/browser-smoke/pkg/browser_bridge_bg.wasm", "application/wasm"]],
]);
const server = createServer(async (req, res) => {
  const entry = files.get(new URL(req.url, "http://localhost").pathname);
  if (!entry) { res.writeHead(404).end(); return; }
  try {
    const data = await readFile(resolve(entry[0]));
    res.writeHead(200, { "Content-Type": entry[1] }).end(data);
  } catch (error) { res.writeHead(500).end(String(error)); }
});

const chromePath = process.env.CHROME_PATH ??
  (process.platform === "win32" ? "C:/Program Files (x86)/Google/Chrome/Application/chrome.exe" : "google-chrome");
const profile = await mkdtemp(join(tmpdir(), "pwe-chrome-"));
let chrome, socket;
let browserError;
try {
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, "127.0.0.1", resolve);
  });
  chrome = spawn(chromePath, ["--headless=new", "--remote-debugging-port=0",
    ...(process.env.PWE_RENDER_SOFTWARE ? ["--enable-unsafe-webgpu", "--use-angle=swiftshader",
      "--enable-features=Vulkan,WebGPUDeveloperFeatures", "--use-vulkan=swiftshader",
      "--disable-vulkan-surface"] : []),
    "--user-data-dir=" + profile, "--no-first-run", "--no-default-browser-check", "about:blank"],
    { windowsHide: true, stdio: "ignore" });
  chrome.on("error", error => { browserError = error; });
  let port;
  for (let i = 0; i < 200; i++) {
    if (browserError) throw browserError;
    try { port = Number((await readFile(join(profile, "DevToolsActivePort"), "utf8")).split("\n")[0]); break; }
    catch { await delay(100); }
  }
  if (!port) throw new Error("Chrome did not start");
  const pages = await (await fetch("http://127.0.0.1:" + port + "/json/list")).json();
  const page = pages.find(item => item.type === "page");
  if (!page) throw new Error("No browser page");
  socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.addEventListener("open", resolve, { once: true });
    socket.addEventListener("error", reject, { once: true });
  });
  let id = 0;
  const pending = new Map();
  socket.addEventListener("message", event => {
    const message = JSON.parse(event.data);
    if (message.id && pending.has(message.id)) {
      const { resolve, reject } = pending.get(message.id);
      pending.delete(message.id);
      if (message.error) reject(new Error(JSON.stringify(message.error))); else resolve(message.result);
    }
  });
  const send = (method, params = {}) => new Promise((resolve, reject) => {
    const key = ++id;
    pending.set(key, { resolve, reject });
    socket.send(JSON.stringify({ id: key, method, params }));
  });
  const url = "http://127.0.0.1:" + server.address().port + "/tests/browser-smoke/index.html";
  await send("Page.navigate", { url });
  let result;
  for (let i = 0; i < 200; i++) {
    await delay(100);
    const evaluation = await send("Runtime.evaluate", {
      expression: "window.__smokeResult || null", returnByValue: true,
    });
    result = evaluation.result?.value;
    if (result) break;
  }
  if (!result) throw new Error("Browser smoke test timed out");
  console.log(JSON.stringify(result, null, 2));
  if (!result.passed) process.exitCode = 1;
  if (result.passed && process.env.PWE_RENDER_TEST) {
    for (const backend of ["webgl2", "webgpu", "auto"]) {
      await send("Page.navigate", { url: "http://127.0.0.1:" + server.address().port +
        "/web/render/index.html?test=1&backend=" + backend });
      let render;
      for (let i=0; i<300; i++) {
        await delay(100);
        const evaluation = await send("Runtime.evaluate", {
          expression: "location.search === " + JSON.stringify("?test=1&backend=" + backend) +
            " ? (window.__renderResult || null) : null", returnByValue: true });
        render = evaluation.result?.value;
        if (render?.backend && (render.backend === backend || backend === "auto") && render.frames >= 30 || render?.passed === false) break;
      }
      if (!render || render.passed === false || (backend !== "auto" && render.backend !== backend)) {
        const unavailable = backend === "webgpu" &&
          render?.errors?.some(e => /No WebGPU adapter|WebGPU unavailable/.test(e));
        console.log(JSON.stringify({renderTest: backend, ...(unavailable ?
          {skipped: "WebGPU adapter unavailable", detail: render.errors} : {result: render || "timeout"})}));
        if (!unavailable)
          process.exitCode = 1;
        continue;
      }
      const finish = await send("Runtime.evaluate", { expression: "window.__renderTest.finish()",
        awaitPromise: true, returnByValue: true });
      if (finish.exceptionDetails) throw Error("GPU submission failed");
      const shot = await send("Page.captureScreenshot", {format:"png"});
      await writeFile("target/browser-smoke/" + backend + ".png", Buffer.from(shot.data,"base64"));
      console.log(JSON.stringify({renderTest: backend, result: render}));
      const loss = await send("Runtime.evaluate", { expression: "window.__renderTest.lose()", returnByValue: true });
      if (loss.result?.value) {
        let recovered = false, finalState;
        for (let i=0; i<200; i++) {
          await delay(100);
          const r = await send("Runtime.evaluate", { expression: "window.__renderResult", returnByValue: true });
          finalState = r.result?.value;
          if (finalState?.passed === false) break;
          if (finalState?.recoveries > 0) { recovered = true; break; }
        }
        console.log(JSON.stringify({renderTest: backend + "_recovery", recovered, finalState}));
        if (!recovered) process.exitCode = 1;
      } else {
        console.log(JSON.stringify({renderTest: backend + "_recovery", skipped: "loss simulation unavailable"}));
      }
    }
  }
} catch (error) {
  console.error(error);
  process.exitCode = 1;
} finally {
  socket?.close();
  if (chrome?.pid && chrome.exitCode === null) {
    const exited = new Promise(resolve => chrome.once("exit", resolve));
    chrome.kill();
    await Promise.race([exited, delay(3000)]);
  }
  server.close();
  await rm(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }).catch(() => {});
}
