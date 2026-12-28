import init, { BrowserEngine } from "../../target/browser-smoke/pkg/browser_bridge.js";
import { testGameDefinition } from "./game-definition.js";
import { testGameplay } from "./gameplay.js";
import { testTerrain } from "./terrain.js";
import { testPhysics } from "./physics.js";

const checks = [];
const assert = (condition, name, detail) => {
  checks.push({ name, passed: Boolean(condition), detail });
  if (!condition) throw new Error(name + ": " + JSON.stringify(detail));
};

async function run() {
  await init();
  checks.push({ name: "wasm_initialized", passed: true });
  const engine = new BrowserEngine();
  const request = (command, revision) => JSON.parse(engine.execute(JSON.stringify({
    protocolVersion: 1, requestId: "smoke-" + checks.length,
    expectedRevision: revision, command,
  })));
  const capabilities = request({ type: "describe_capabilities" });
  assert(capabilities.outcome.status === "ok" && capabilities.outcome.data.type === "capabilities",
    "capabilities", capabilities);
  const created = request({ type: "create_world", seed: "42" }, "0");
  assert(created.outcome.status === "ok" && created.revision === "1", "create_world", created);
  const spawned = request({ type: "spawn_entity", position: { x: 0, y: 0, z: 0 } }, "1");
  assert(spawned.outcome.status === "ok", "spawn_entity", spawned);
  const entity = spawned.outcome.data.entity;
  const moved = request({ type: "set_velocity", entity, velocity: { x: 6, y: 0, z: 0 } }, "2");
  assert(moved.outcome.status === "ok", "set_velocity", moved);
  const stepped = request({ type: "step", ticks: 60 }, "3");
  assert(stepped.outcome.status === "ok" && stepped.outcome.data.tick === "60", "step_60", stepped);
  const invalid = request({ type: "step", ticks: 0 }, "4");
  assert(invalid.outcome.status === "error" && invalid.outcome.error.code === "LIMIT_EXCEEDED",
    "invalid_command", invalid);
  const conflict = request({ type: "step", ticks: 1 }, "3");
  assert(conflict.outcome.status === "error" && conflict.outcome.error.code === "REVISION_CONFLICT",
    "revision_conflict", conflict);
  let malformedRejected = false;
  try { engine.execute("{"); } catch { malformedRejected = true; }
  assert(malformedRejected, "malformed_json_rejected");
  const inspected = request({ type: "inspect_world" });
  const world = inspected.outcome.data;
  assert(inspected.outcome.status === "ok" && inspected.revision === "4" &&
    world.tick === "60" && Math.abs(world.entities[0].position.x - 6) < 1e-10,
    "inspect_unchanged_after_errors", inspected);
  await testGameDefinition(engine, assert);
  engine.free();
  await testGameplay(BrowserEngine, assert);
  testTerrain(BrowserEngine, assert);
  await testPhysics(BrowserEngine, assert);
}

try {
  await run();
  window.__smokeResult = { passed: true, browser: navigator.userAgent, checks };
} catch (error) {
  window.__smokeResult = { passed: false, browser: navigator.userAgent, checks, error: String(error) };
}
document.querySelector("#result").textContent = JSON.stringify(window.__smokeResult, null, 2);
