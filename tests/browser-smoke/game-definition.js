export async function testGameDefinition(engine, assert) {
  const definition = await (await fetch("/tests/fixtures/game-v1.json")).json();
  const request = (command, revision) => JSON.parse(engine.execute(JSON.stringify({
    protocolVersion: 1, requestId: "game-definition", expectedRevision: revision, command,
  })));
  const validated = request({ type: "validate_game", definition });
  assert(validated.outcome.status === "ok" && validated.revision === "4", "definition_validates", validated);
  const created = request({ type: "create_game", definition }, "4");
  assert(created.outcome.status === "ok" && created.revision === "5", "definition_creates_game", created);
  const inspect = () => request({ type: "inspect_game" });
  const initial = inspect();
  const target = initial.outcome.data.state.entities[0].id;
  assert(initial.outcome.data.state.scene === "field" &&
    initial.outcome.data.state.entities[0].properties.label === "first", "scene_and_prefab", initial);
  const bad = structuredClone(definition);
  bad.scenes.field.entities[0].prefab = "missing";
  const rejected = request({ type: "create_game", definition: bad }, "5");
  assert(rejected.outcome.status === "error" && rejected.outcome.error.code === "INVALID_DEFINITION",
    "invalid_definition_rejected", rejected);
  const unchanged = inspect();
  assert(unchanged.revision === "5" && unchanged.outcome.data.state.counters.score === 0,
    "invalid_definition_atomic", unchanged);
  const input = (revision) => request({ type: "game_input", action: "collect", target }, revision);
  const first = input("5");
  assert(first.outcome.status === "ok", "game_input", first);
  const second = input("6");
  assert(second.outcome.status === "ok", "game_event_rules", second);
  const final = inspect();
  const state = final.outcome.data.state;
  assert(state.status === "won" && state.scene === "finish" && state.counters.score === 2 &&
    state.objectives.collect_two && state.entities.length === 0, "objectives_and_win", final);
  const unsupported = structuredClone(definition);
  unsupported.schemaVersion = 99;
  const version = request({ type: "validate_game", definition: unsupported });
  assert(version.outcome.status === "error" && version.outcome.error.code === "INVALID_DEFINITION",
    "unsupported_definition_version", version);
}
