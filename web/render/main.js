import { WebGPUBackend, WebGLBackend } from "./backends.js";

const params = new URLSearchParams(location.search);
const status = document.querySelector("#status");
let canvas = document.querySelector("canvas"), backend, scene, simulation, description, meshes;
let stopped = false, recovering = false, frames = 0, last = 0, recoveries = 0;
let frameMs = 0, cpuMs = 0, lastStats = 0, stats = {}, errors = [];
let pixelsChecked = false;
let eye = [32, 24, 39], yaw = Math.atan2(-32, -39), pitch = -0.40;
const keys = new Set();
async function showDiagnostics() {
  if (!params.has("diagnostics")) return;
  const report = {
    origin: location.origin, secureContext: window.isSecureContext,
    browser: navigator.userAgent, navigatorGpu: !!navigator.gpu,
    adapter: "not requested", device: "not requested",
    backend: backend?.name || "unavailable", fallbackMessages: [...errors]
  };
  const panel = document.createElement("details");
  panel.style.cssText = "position:fixed;right:8px;bottom:8px;z-index:10;background:#142231;color:white;padding:10px;max-width:92vw;max-height:65vh;overflow:auto;font:12px monospace;user-select:text";
  const title = document.createElement("summary");
  title.textContent = "WebGPU diagnostics";
  const output = document.createElement("pre");
  output.style.whiteSpace = "pre-wrap";
  const update = () => {
    output.textContent = JSON.stringify(report, null, 2);
    window.__pweDiagnostics = { ...report };
  };
  panel.append(title, output); document.body.append(panel); update();
  if (!navigator.gpu) return;
  let device;
  try {
    let adapter = await navigator.gpu.requestAdapter();
    if (!adapter) adapter = await navigator.gpu.requestAdapter({ forceFallbackAdapter: true });
    report.adapter = adapter ? "obtained" : "null";
    if (adapter) {
      try { device = await adapter.requestDevice(); report.device = device ? "obtained" : "null"; }
      catch (e) { report.device = String(e); }
    }
  } catch (e) { report.adapter = String(e); }
  finally { device?.destroy(); update(); }
}
const fail = e => { errors.push(String(e)); status.textContent = String(e);
  window.__renderResult = { passed: false, errors }; };
function replaceCanvas() {
  const next = canvas.cloneNode(); canvas.replaceWith(next); canvas = next;
  bindCanvas();
}
function bindCanvas() {
  let drag;
  canvas.addEventListener("pointerdown", e => { drag = [e.clientX, e.clientY]; canvas.setPointerCapture(e.pointerId); });
  canvas.addEventListener("pointermove", e => {
    if (!drag) return;
    yaw += (e.clientX-drag[0])*0.004;
    pitch = Math.max(-1.5, Math.min(1.5, pitch-(e.clientY-drag[1])*0.004));
    drag = [e.clientX, e.clientY];
  });
  for (const event of ["pointerup", "pointercancel"]) canvas.addEventListener(event, () => { drag = null; });
  const boundCanvas = canvas;
  canvas.addEventListener("webglcontextlost", e => {
    e.preventDefault();
    if (canvas === boundCanvas) recover("WebGL context lost");
  });
}
async function recover(reason) {
  if (recovering || stopped) return;
  recovering = true; errors.push(reason);
  try {
    backend?.destroy(); replaceCanvas();
    backend = await createBackend(params.get("backend") === "webgl2" ? "webgl2" : "auto");
    last = 0; recovering = false; recoveries++;
  } catch (e) { stopped = true; fail(e); }
}
async function createBackend(mode) {
  if (mode !== "webgl2") {
    try {
      const gpu = await WebGPUBackend.create(canvas, description, meshes, message => recover(message));
      gpu.device.addEventListener("uncapturederror", e => { stopped = true; fail(e.error.message); });
      return gpu;
    }
    catch (e) {
      if (mode === "webgpu") throw e;
      errors.push("WebGPU: " + e); replaceCanvas();
    }
  }
  return WebGLBackend.create(canvas, description, meshes);
}
function direction() {
  return [Math.sin(yaw)*Math.cos(pitch), Math.sin(pitch), Math.cos(yaw)*Math.cos(pitch)];
}
function move(dt) {
  const speed = 12*dt, f = Number(keys.has("w") || keys.has("arrowup")) - Number(keys.has("s") || keys.has("arrowdown"));
  const r = Number(keys.has("d") || keys.has("arrowright")) - Number(keys.has("a") || keys.has("arrowleft"));
  eye[0] += (Math.sin(yaw)*f+Math.cos(yaw)*r)*speed;
  eye[2] += (Math.cos(yaw)*f-Math.sin(yaw)*r)*speed;
  eye[1] += (Number(keys.has("e"))-Number(keys.has("q")))*speed;
}
function loop(now) {
  if (stopped) return;
  if (recovering) { requestAnimationFrame(loop); return; }
  if (backend.gl?.isContextLost()) {
    recover("WebGL context lost"); requestAnimationFrame(loop); return;
  }
  try {
    const start = performance.now(), dt = last ? Math.min((now-last)/1000, 0.1) : 0;
    if (last) frameMs = frameMs ? frameMs*0.9+(now-last)*0.1 : now-last;
    last = now; move(dt);
    const ratio = Math.min(devicePixelRatio || 1, 2);
    const w = Math.max(1, Math.min(4096, Math.round(canvas.clientWidth*ratio)));
    const h = Math.max(1, Math.min(4096, Math.round(canvas.clientHeight*ratio)));
    if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
    backend.resize(w,h);
    const target = direction().map((d,i) => eye[i]+d);
    const frame = JSON.parse(scene.frame(...eye,...target, Math.max(0.1,Math.min(10,w/h))));
    stats = backend.draw(frame, eye); frames++;
    cpuMs = cpuMs ? cpuMs*0.9+(performance.now()-start)*0.1 : performance.now()-start;
    if (backend.gl) {
      if (backend.gl.isContextLost()) {
        recover("WebGL context lost"); requestAnimationFrame(loop); return;
      }
      if (params.has("test")) {
        const gl = backend.gl;
        const error = gl.getError();
        if (error !== gl.NO_ERROR) throw Error("WebGL error " + error);
        if (!pixelsChecked && frames >= 3) {
          const pixel = new Uint8Array(4);
          for (const x of [0.25, 0.5, 0.75]) for (const y of [0.25, 0.5, 0.75]) {
            gl.readPixels(Math.floor(w*x), Math.floor(h*y), 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
            if (Math.abs(pixel[0]-82)+Math.abs(pixel[1]-125)+Math.abs(pixel[2]-166)>15) pixelsChecked = true;
          }
          if (!pixelsChecked) throw Error("No rendered scene pixels");
        }
      }
    }
    if (now-lastStats > 500 || frames === 1) {
      lastStats = now;
      status.textContent = backend.name + " · " + frame.instances.length + "/" + frame.total + " zichtbaar\n" +
        frameMs.toFixed(1) + " ms/frame · CPU " + cpuMs.toFixed(2) + " ms\n" +
        (backend.bytes/1048576).toFixed(1) + " MiB geschatte GPU-resources · " + stats.draws + " draws";
    }
    window.__renderResult = { passed: true, backend: backend.name, frames, frameMs, cpuMs,
      resourceBytes: backend.bytes, visible: frame.instances.length, total: frame.total, draws: stats.draws, errors, recoveries, pixelsChecked };
    requestAnimationFrame(loop);
  } catch (e) { stopped = true; fail(e); }
}
window.addEventListener("keydown", e => { keys.add(e.key.toLowerCase()); if (e.key.startsWith("Arrow")) e.preventDefault(); });
window.addEventListener("keyup", e => keys.delete(e.key.toLowerCase()));
window.addEventListener("blur", () => keys.clear());
for (const button of document.querySelectorAll("[data-key]")) {
  const key = button.dataset.key;
  button.addEventListener("pointerdown", e => { e.preventDefault(); keys.add(key); button.setPointerCapture(e.pointerId); });
  for (const event of ["pointerup", "pointercancel", "lostpointercapture"])
    button.addEventListener(event, () => keys.delete(key));
}
bindCanvas();
try {
  const wasm = await import("../../target/browser-smoke/pkg/browser_bridge.js");
  await wasm.default();
  scene = new wasm.RenderScene();
  simulation = new wasm.DemoSimulation();
  // Simulation owns its own fixed-tick clock. Rendering only receives snapshots.
  let simLast = performance.now(), pending = 0;
  setInterval(() => {
    if (stopped) return;
    const now = performance.now();
    pending += Math.min((now-simLast)/1000, 0.1)*60; simLast = now;
    const ticks = Math.floor(pending);
    if (!ticks) return;
    try {
      simulation.advance(ticks); pending -= ticks;
      const p = simulation.position(); scene.update_entity_snapshot(...p);
    } catch (e) { stopped = true; fail(e); }
  }, 1000/60);
  description = JSON.parse(scene.describe());
  meshes = Array.from({ length: description.meshCount }, (_, i) =>
    ({ vertices: scene.vertices(i), indices: scene.indices(i) }));
  backend = await createBackend(params.get("backend") || "auto");
  void showDiagnostics();
  if (params.has("test")) {
    window.__renderTest = {
      lose: () => {
        if (backend.gl) {
          const ext = backend.gl.getExtension("WEBGL_lose_context");
          if (!ext) return false;
          ext.loseContext(); return true;
        }
        if (backend.device) { backend.device.destroy(); return true; }
        return false;
      },
      finish: () => backend.device?.queue.onSubmittedWorkDone() ?? Promise.resolve()
    };
  }
  requestAnimationFrame(loop);
} catch (e) { stopped = true; fail(e); void showDiagnostics(); }
