export async function testPhysics(BrowserEngine, assert) {
  const engine = new BrowserEngine();
  let revision = "0";
  const request = command => {
    const response = JSON.parse(engine.execute(JSON.stringify({
      protocolVersion: 1, requestId: "physics", expectedRevision: revision, command,
    })));
    revision = response.revision;
    return response.outcome;
  };
  const v = (x, y, z) => ({ x, y, z });
  const spawn = position => request({ type: "spawn_entity", position }).data.entity;
  const body = (entity, kind, collider, trigger = false) => request({
    type: "set_body", entity, spec: { kind, collider, mass: 1, trigger },
  });
  try {
    request({ type: "create_world", seed: "42" });
    request({ type: "configure_physics", terrain: true });
    const ball = spawn(v(0, 100, 0));
    body(ball, "dynamic", { type: "sphere", radius: 0.5 });
    request({ type: "step", ticks: 360 });
    const settled = request({ type: "inspect_physics" }).data.bodies[0];
    assert(settled.grounded && settled.velocity.y === 0, "physics_terrain_contact");
    const before = revision;
    const invalid = request({ type: "apply_impulse", entity: ball, impulse: v(1e100, 0, 0) });
    assert(invalid.error?.code === "PHYSICS_ERROR" && revision === before, "physics_invalid_atomic");
    const hit = request({ type: "raycast", origin: v(-3, settled.position.y, 0),
      direction: v(1, 0, 0), max_distance: 6 }).data.hit;
    const overlap = request({ type: "overlap", position: settled.position,
      collider: { type: "sphere", radius: 0.1 } }).data.entities;
    assert(hit.entity.index === ball.index && overlap.length === 1, "physics_queries");
    request({ type: "configure_physics", terrain: false });
    const character = spawn(v(20, 0, 0));
    body(character, "character", { type: "capsule", radius: 0.3, half_height: 0.6 });
    request({ type: "character_input", entity: character, movement: v(1, 0, 0) });
    const car = spawn(v(40, 0, 0));
    body(car, "vehicle", { type: "box", half_extents: v(0.7, 0.5, 1) });
    request({ type: "vehicle_input", entity: car, input: { throttle: 1, steering: 0.5, brake: 0 } });
    request({ type: "step", ticks: 30 });
    const bodies = request({ type: "inspect_physics" }).data.bodies;
    assert(bodies.find(b => b.id.index === character.index).position.x > 22 &&
      bodies.find(b => b.id.index === car.index).yaw > 0, "character_and_vehicle");

    const game = await (await fetch("/tests/fixtures/collect-five.json")).json();
    game.scenes.field.entities = game.scenes.field.entities.slice(0, 2);
    game.rules = [{ on: { type: "trigger", sensor: "cell", other: "player" },
      actions: [{ type: "add_counter", counter: "score", amount: 5 }] }];
    game.prefabs.player.components = [{ type: "rigid_body", spec: { kind: "character",
      collider: { type: "capsule", radius: 0.25, half_height: 0.5 }, mass: 1, trigger: false } }];
    game.prefabs.cell.components = [{ type: "interactable" }, { type: "rigid_body", spec: { kind: "static",
      collider: { type: "sphere", radius: 0.25 }, mass: 1, trigger: true } }];
    request({ type: "create_game", definition: game });
    const ids = request({ type: "inspect_game" }).data.state.entities.map(e => e.id);
    request({ type: "character_input", entity: ids[0], movement: v(1, 0, 0) });
    request({ type: "step", ticks: 30 });
    const state = request({ type: "inspect_game" }).data.state;
    assert(state.status === "won" && state.counters.score === 5, "physics_trigger_gameplay");
  } finally { engine.free(); }
}
