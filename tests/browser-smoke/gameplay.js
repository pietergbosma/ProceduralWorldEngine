export async function testGameplay(BrowserEngine, assert) {
  const definition = await (await fetch("/tests/fixtures/collect-five.json")).json();
  const engine = new BrowserEngine();
  let revision = "0";
  const request = (command) => {
    const response = JSON.parse(engine.execute(JSON.stringify({
      protocolVersion: 1, requestId: "gameplay", expectedRevision: revision, command,
    })));
    revision = response.revision;
    return response.outcome;
  };
  const inspect = () => request({ type: "inspect_game" }).data.state;
  const input = (action, target) => request({ type: "game_input", action, target });
  const create = (game) => request({ type: "create_game", definition: game });
  try {
    assert(create(definition).status === "ok", "collect_five_created");
    const targets = inspect().entities.filter(e => e.prefab === "cell").map(e => e.id);
    const before = revision;
    const invalid = input("unknown");
    const range = input("collect", targets[0]);
    assert(invalid.error?.code === "INVALID_ARGUMENT" && range.error?.code === "OUT_OF_RANGE" &&
      revision === before && inspect().counters.elapsed === 0, "gameplay_invalid_atomic");
    assert(input("right").status === "ok", "gameplay_move");
    for (const target of targets) {
      if (input("collect", target).status !== "ok") throw new Error("Collection failed");
    }
    const won = inspect();
    assert(won.status === "won" && won.counters.score === 5 && won.objectives.collect_five &&
      won.entities.length === 1 && won.counters.elapsed === 6, "collect_five_won");
    assert(input("stop").error?.code === "GAME_FINISHED", "gameplay_finished");
    create(definition);
    const timeout = request({ type: "step", ticks: 60 });
    assert(timeout.data?.tick === "20" && inspect().status === "lost", "collect_five_lost");
    const loop = structuredClone(definition);
    loop.rules.push({ on: { type: "tick" }, actions: [
      { type: "emit_event", event: "collected" }, { type: "emit_event", event: "collected" },
    ] });
    create(loop);
    const previous = revision;
    const duplicate = request({ type: "step", ticks: 5 });
    assert(duplicate.error?.code === "DUPLICATE_EVENT" && revision === previous &&
      inspect().counters.elapsed === 0, "duplicate_event_rollback");
  } finally { engine.free(); }
}
