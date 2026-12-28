use agent_contract::{Command, Outcome, Request, Response, ResultData};
use engine_core::Engine;
use engine_types::{EntityId, PROTOCOL_VERSION};
use game_definition::{Action, Event, GameDefinition, Rule, parse_definition};

const GAME: &str = include_str!("../../../tests/fixtures/collect-five.json");

fn definition() -> GameDefinition {
    parse_definition(GAME).unwrap()
}

fn send(engine: &mut Engine, revision: Option<u64>, command: Command) -> Response {
    engine.execute(Request {
        protocol_version: PROTOCOL_VERSION,
        request_id: "gameplay-test".into(),
        expected_revision: revision.map(|r| r.to_string()),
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

fn start(game: GameDefinition) -> Engine {
    let mut engine = Engine::default();
    ok(send(
        &mut engine,
        Some(0),
        Command::CreateGame {
            definition: Box::new(game),
        },
    ));
    engine
}

fn state(engine: &mut Engine) -> agent_contract::GameView {
    match ok(send(engine, None, Command::InspectGame)) {
        ResultData::Game { state } => state,
        _ => panic!("expected game"),
    }
}

fn input(engine: &mut Engine, revision: u64, action: &str, target: Option<EntityId>) -> Response {
    send(
        engine,
        Some(revision),
        Command::GameInput {
            action: action.into(),
            target,
        },
    )
}

fn cells(engine: &mut Engine) -> Vec<EntityId> {
    state(engine)
        .entities
        .iter()
        .filter(|e| e.prefab == "cell")
        .map(|e| e.id)
        .collect()
}

fn play_to_win() -> String {
    let mut engine = start(definition());
    let targets = cells(&mut engine);
    assert_eq!(targets.len(), 5);
    ok(input(&mut engine, 1, "right", None));
    for (i, target) in targets.into_iter().enumerate() {
        ok(input(&mut engine, 2 + i as u64, "collect", Some(target)));
        let view = state(&mut engine);
        assert_eq!(view.counters["score"], i as i64 + 1);
        assert_eq!(
            view.entities.iter().filter(|e| e.prefab == "cell").count(),
            4 - i
        );
    }
    let view = state(&mut engine);
    assert_eq!(view.status, "won");
    assert!(view.objectives["collect_five"]);
    assert_eq!(view.counters["elapsed"], 6);
    fails(input(&mut engine, 7, "stop", None), "GAME_FINISHED");
    serde_json::to_string(&view).unwrap()
}

#[test]
fn complete_game_wins_reproducibly() {
    assert_eq!(play_to_win(), play_to_win());
}

#[test]
fn timeout_loses_and_stops_at_terminal_tick() {
    let mut engine = start(definition());
    match ok(send(&mut engine, Some(1), Command::Step { ticks: 60 })) {
        ResultData::Stepped { tick } => assert_eq!(tick, "20"),
        _ => panic!("expected step"),
    }
    let view = state(&mut engine);
    assert_eq!(view.status, "lost");
    assert_eq!(view.counters["elapsed"], 20);
    assert_eq!(view.counters["score"], 0);
    fails(
        send(&mut engine, Some(2), Command::Step { ticks: 1 }),
        "GAME_FINISHED",
    );
}

#[test]
fn invalid_input_and_out_of_range_do_not_advance_or_collect() {
    let mut engine = start(definition());
    let target = cells(&mut engine)[0];
    fails(input(&mut engine, 1, "missing", None), "INVALID_ARGUMENT");
    fails(
        input(&mut engine, 1, "collect", Some(target)),
        "OUT_OF_RANGE",
    );
    fails(
        input(
            &mut engine,
            1,
            "collect",
            Some(EntityId {
                index: 99,
                generation: 1,
            }),
        ),
        "INVALID_ARGUMENT",
    );
    let response = send(&mut engine, None, Command::InspectWorld);
    assert_eq!(response.revision, "1");
    match ok(response) {
        ResultData::World { tick, entities, .. } => {
            assert_eq!(tick, "0");
            assert_eq!(entities.len(), 6);
        }
        _ => panic!("expected world"),
    }
    assert_eq!(state(&mut engine).counters["elapsed"], 0);
}

#[test]
fn collected_entity_cannot_be_collected_twice() {
    let mut engine = start(definition());
    let target = cells(&mut engine)[0];
    ok(input(&mut engine, 1, "right", None));
    ok(input(&mut engine, 2, "collect", Some(target)));
    fails(
        input(&mut engine, 3, "collect", Some(target)),
        "INVALID_ARGUMENT",
    );
    assert_eq!(state(&mut engine).counters["score"], 1);
}

#[test]
fn duplicate_events_and_cycles_roll_back_the_tick() {
    for actions in [
        vec![
            Action::EmitEvent {
                event: "collected".into(),
            },
            Action::EmitEvent {
                event: "collected".into(),
            },
        ],
        vec![Action::EmitEvent {
            event: "collected".into(),
        }],
    ] {
        let mut game = definition();
        game.rules.push(Rule {
            on: Event::Tick,
            when: vec![],
            actions,
        });
        if game.rules.last().unwrap().actions.len() == 1 {
            game.rules.push(Rule {
                on: Event::Named {
                    event: "collected".into(),
                },
                when: vec![],
                actions: vec![Action::EmitEvent {
                    event: "collected".into(),
                }],
            });
        }
        let mut engine = start(game);
        fails(
            send(&mut engine, Some(1), Command::Step { ticks: 2 }),
            "DUPLICATE_EVENT",
        );
        let response = send(&mut engine, None, Command::InspectWorld);
        assert_eq!(response.revision, "1");
        match ok(response) {
            ResultData::World { tick, .. } => assert_eq!(tick, "0"),
            _ => panic!("expected world"),
        }
        assert_eq!(state(&mut engine).counters["elapsed"], 0);
    }
}

#[test]
fn batched_steps_match_single_ticks() {
    let mut a = start(definition());
    let mut b = start(definition());
    ok(send(&mut a, Some(1), Command::Step { ticks: 5 }));
    for revision in 1..=5 {
        ok(send(&mut b, Some(revision), Command::Step { ticks: 1 }));
    }
    assert_eq!(
        serde_json::to_string(&state(&mut a)).unwrap(),
        serde_json::to_string(&state(&mut b)).unwrap()
    );
}

#[test]
fn later_tick_failure_rolls_back_entire_step_batch() {
    let mut game = definition();
    game.rules.push(Rule {
        on: Event::Tick,
        when: vec![game_definition::Condition::CounterAtLeast {
            counter: "elapsed".into(),
            value: 3,
        }],
        actions: vec![Action::EmitEvent {
            event: "collected".into(),
        }],
    });
    game.rules.push(Rule {
        on: Event::Named {
            event: "collected".into(),
        },
        when: vec![],
        actions: vec![Action::EmitEvent {
            event: "collected".into(),
        }],
    });
    let mut engine = start(game);
    fails(
        send(&mut engine, Some(1), Command::Step { ticks: 5 }),
        "DUPLICATE_EVENT",
    );
    assert_eq!(state(&mut engine).counters["elapsed"], 0);
    assert_eq!(send(&mut engine, None, Command::InspectWorld).revision, "1");
}
