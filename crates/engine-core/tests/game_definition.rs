use agent_contract::{Command, Outcome, Request, Response, ResultData};
use engine_core::Engine;
use engine_types::{EntityId, PROTOCOL_VERSION};
use game_definition::{GameDefinition, parse_definition};
use serde_json::{Value, json};

const FIXTURE: &str = include_str!("../../../tests/fixtures/game-v1.json");

fn definition() -> GameDefinition {
    parse_definition(FIXTURE).unwrap()
}

fn send(engine: &mut Engine, revision: Option<&str>, command: Command) -> Response {
    engine.execute(Request {
        protocol_version: PROTOCOL_VERSION,
        request_id: "test".into(),
        expected_revision: revision.map(str::to_owned),
        command,
    })
}

fn ok(response: Response) -> ResultData {
    match response.outcome {
        Outcome::Ok { data } => data,
        Outcome::Error { error } => panic!("{}: {}", error.code, error.message),
    }
}

fn fails(response: Response, code: &str) {
    match response.outcome {
        Outcome::Error { error } => assert_eq!(error.code, code),
        Outcome::Ok { .. } => panic!("expected {code}"),
    }
}

fn create(engine: &mut Engine, revision: &str, definition: GameDefinition) -> Response {
    send(
        engine,
        Some(revision),
        Command::CreateGame {
            definition: Box::new(definition),
        },
    )
}

#[test]
fn game_runs_without_an_agent_or_renderer() {
    let mut engine = Engine::default();
    ok(create(&mut engine, "0", definition()));
    let view = match ok(send(&mut engine, None, Command::InspectGame)) {
        ResultData::Game { state } => state,
        _ => panic!("expected game"),
    };
    assert_eq!(view.scene, "field");
    assert_eq!(view.status, "running");
    assert!(!view.objectives["collect_two"]);
    assert!(
        matches!(&view.entities[0].properties["label"], game_definition::Property::Text(s) if s == "first")
    );
    let target = Some(view.entities[0].id);
    for revision in ["1", "2"] {
        ok(send(
            &mut engine,
            Some(revision),
            Command::GameInput {
                action: "collect".into(),
                target,
            },
        ));
    }
    let view = match ok(send(&mut engine, None, Command::InspectGame)) {
        ResultData::Game { state } => state,
        _ => panic!("expected game"),
    };
    assert_eq!(view.scene, "finish");
    assert_eq!(view.status, "won");
    assert_eq!(view.counters["score"], 2);
    assert!(view.objectives["collect_two"]);
    assert!(view.entities.is_empty());
    fails(
        send(&mut engine, Some("3"), Command::Step { ticks: 1 }),
        "GAME_FINISHED",
    );
}

#[test]
fn invalid_definitions_are_rejected_without_replacing_active_game() {
    let mut engine = Engine::default();
    ok(create(&mut engine, "0", definition()));
    let mut bad = definition();
    bad.initial_scene = "missing".into();
    fails(
        send(
            &mut engine,
            None,
            Command::ValidateGame {
                definition: Box::new(bad.clone()),
            },
        ),
        "INVALID_DEFINITION",
    );
    fails(create(&mut engine, "1", bad), "INVALID_DEFINITION");
    let response = send(&mut engine, None, Command::InspectGame);
    assert_eq!(response.revision, "1");
    match ok(response) {
        ResultData::Game { state } => {
            assert_eq!(state.scene, "field");
            assert_eq!(state.counters["score"], 0);
            assert_eq!(state.entities.len(), 1);
        }
        _ => panic!("expected game"),
    }
}

#[test]
fn validates_versions_references_values_and_limits() {
    let base: Value = serde_json::from_str(FIXTURE).unwrap();
    for (pointer, value) in [
        ("/schemaVersion", json!(99)),
        ("/generatorVersion", json!(99)),
        ("/seed", json!("18446744073709551616")),
        ("/initialScene", json!("missing")),
        ("/scenes/field/entities/0/prefab", json!("missing")),
        ("/rules/0/on/prefab", json!("missing")),
        ("/rules/0/actions/0/event", json!("missing")),
        ("/objectives/0/condition/counter", json!("missing")),
        ("/inputActions", json!(["collect", "collect"])),
        (
            "/prefabs/cell/components",
            json!([{"type":"interactable"},{"type":"interactable"}]),
        ),
    ] {
        let mut value_root = base.clone();
        *value_root.pointer_mut(pointer).unwrap() = value;
        assert!(
            parse_definition(&value_root.to_string()).is_err(),
            "{pointer}"
        );
    }
    let mut oversized = definition();
    oversized.scenes.get_mut("field").unwrap().entities =
        vec![oversized.scenes["field"].entities[0].clone(); 4097];
    assert!(oversized.validate().is_err());
    let mut nonfinite = definition();
    nonfinite.scenes.get_mut("field").unwrap().entities[0]
        .position
        .x = f64::NAN;
    assert!(nonfinite.validate().is_err());
}

#[test]
fn rejects_unknown_fields_and_versions_at_decode_boundary() {
    let mut value: Value = serde_json::from_str(FIXTURE).unwrap();
    value["script"] = json!("anything");
    assert!(parse_definition(&value.to_string()).is_err());
    value["schemaVersion"] = json!(2);
    let error = parse_definition(&value.to_string()).unwrap_err();
    assert_eq!(error.path, "schemaVersion");
}

#[test]
fn event_loops_and_invalid_input_roll_back_all_changes() {
    let mut definition = definition();
    // The loop is reached only after interaction, so initial scene loading succeeds.
    definition.rules.push(game_definition::Rule {
        on: game_definition::Event::Named {
            event: "collected".into(),
        },
        when: vec![],
        actions: vec![game_definition::Action::EmitEvent {
            event: "collected".into(),
        }],
    });
    let mut engine = Engine::default();
    ok(create(&mut engine, "0", definition));
    fails(
        send(
            &mut engine,
            Some("1"),
            Command::GameInput {
                action: "collect".into(),
                target: Some(EntityId {
                    index: 0,
                    generation: 1,
                }),
            },
        ),
        "DUPLICATE_EVENT",
    );
    fails(
        send(
            &mut engine,
            Some("1"),
            Command::GameInput {
                action: "missing".into(),
                target: None,
            },
        ),
        "INVALID_ARGUMENT",
    );
    let response = send(&mut engine, None, Command::InspectGame);
    assert_eq!(response.revision, "1");
    match ok(response) {
        ResultData::Game { state } => {
            assert_eq!(state.counters["score"], 0);
            assert_eq!(state.scene, "field");
            assert_eq!(state.entities.len(), 1);
        }
        _ => panic!("expected game"),
    }
}

#[test]
fn failed_initial_scene_events_do_not_replace_world() {
    let mut bad = definition();
    bad.rules.push(game_definition::Rule {
        on: game_definition::Event::SceneEntered {
            scene: "field".into(),
        },
        when: vec![],
        actions: vec![game_definition::Action::LoadScene {
            scene: "field".into(),
        }],
    });
    let mut engine = Engine::default();
    ok(create(&mut engine, "0", definition()));
    fails(create(&mut engine, "1", bad), "DUPLICATE_EVENT");
    let response = send(&mut engine, None, Command::InspectGame);
    assert_eq!(response.revision, "1");
    match ok(response) {
        ResultData::Game { state } => assert_eq!(state.entities.len(), 1),
        _ => panic!("expected game"),
    }
}

#[test]
fn lose_takes_precedence_and_legacy_world_clears_game() {
    let mut definition = definition();
    definition.lose.push(definition.win[0].clone());
    let mut engine = Engine::default();
    ok(create(&mut engine, "0", definition));
    for revision in ["1", "2"] {
        ok(send(
            &mut engine,
            Some(revision),
            Command::GameInput {
                action: "collect".into(),
                target: Some(EntityId {
                    index: 0,
                    generation: 1,
                }),
            },
        ));
    }
    match ok(send(&mut engine, None, Command::InspectGame)) {
        ResultData::Game { state } => assert_eq!(state.status, "lost"),
        _ => panic!("expected game"),
    }
    ok(send(
        &mut engine,
        Some("3"),
        Command::CreateWorld { seed: "9".into() },
    ));
    fails(send(&mut engine, None, Command::InspectGame), "NO_GAME");
}

#[test]
fn input_rules_and_counter_overflow_are_transactional() {
    let mut definition = definition();
    definition.counters.insert("lives".into(), i64::MAX);
    definition.rules.push(game_definition::Rule {
        on: game_definition::Event::Input {
            action: "collect".into(),
        },
        when: vec![],
        actions: vec![
            game_definition::Action::AddCounter {
                counter: "score".into(),
                amount: 1,
            },
            game_definition::Action::AddCounter {
                counter: "lives".into(),
                amount: 1,
            },
        ],
    });
    let mut engine = Engine::default();
    ok(create(&mut engine, "0", definition));
    fails(
        send(
            &mut engine,
            Some("1"),
            Command::GameInput {
                action: "collect".into(),
                target: None,
            },
        ),
        "LIMIT_EXCEEDED",
    );
    let response = send(&mut engine, None, Command::InspectGame);
    assert_eq!(response.revision, "1");
    match ok(response) {
        ResultData::Game { state } => {
            assert_eq!(state.counters["score"], 0);
            assert_eq!(state.counters["lives"], i64::MAX);
        }
        _ => panic!("expected game"),
    }
}

#[test]
fn scene_change_invalidates_old_entity_ids() {
    let mut definition = definition();
    definition.rules = vec![game_definition::Rule {
        on: game_definition::Event::Input {
            action: "collect".into(),
        },
        when: vec![],
        actions: vec![game_definition::Action::LoadScene {
            scene: "field".into(),
        }],
    }];
    let mut engine = Engine::default();
    ok(create(&mut engine, "0", definition));
    let old = EntityId {
        index: 0,
        generation: 1,
    };
    ok(send(
        &mut engine,
        Some("1"),
        Command::GameInput {
            action: "collect".into(),
            target: None,
        },
    ));
    fails(
        send(
            &mut engine,
            Some("2"),
            Command::GameInput {
                action: "collect".into(),
                target: Some(old),
            },
        ),
        "INVALID_ARGUMENT",
    );
    match ok(send(&mut engine, None, Command::InspectGame)) {
        ResultData::Game { state } => assert_ne!(state.entities[0].id, old),
        _ => panic!("expected game"),
    }
}
