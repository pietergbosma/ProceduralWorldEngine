use agent_contract::{Command, Outcome, Request, Response, ResultData};
use engine_core::Engine;
use engine_types::{EntityId, PROTOCOL_VERSION, Vec3};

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

fn assert_error(response: Response, code: &str) {
    match response.outcome {
        Outcome::Error { error } => assert_eq!(error.code, code),
        Outcome::Ok { .. } => panic!("expected error {code}"),
    }
}

fn simulate() -> String {
    let mut engine = Engine::default();
    ok(send(
        &mut engine,
        Some("0"),
        Command::CreateWorld { seed: "42".into() },
    ));
    let entity = match ok(send(
        &mut engine,
        Some("1"),
        Command::SpawnEntity {
            position: Vec3::default(),
        },
    )) {
        ResultData::EntitySpawned { entity } => entity,
        _ => panic!("expected entity"),
    };
    ok(send(
        &mut engine,
        Some("2"),
        Command::SetVelocity {
            entity,
            velocity: Vec3 {
                x: 6.0,
                y: 0.0,
                z: 0.0,
            },
        },
    ));
    ok(send(&mut engine, Some("3"), Command::Step { ticks: 60 }));
    let view = ok(send(&mut engine, None, Command::InspectWorld));
    if let ResultData::World { tick, entities, .. } = &view {
        assert_eq!(tick, "60");
        assert!((entities[0].position.x - 6.0).abs() < 1e-10);
    } else {
        panic!("expected world");
    }
    serde_json::to_string(&view).unwrap()
}

#[test]
fn identical_commands_produce_identical_state() {
    assert_eq!(simulate(), simulate());
}

#[test]
fn rejected_commands_leave_world_and_revision_unchanged() {
    let mut engine = Engine::default();
    ok(send(
        &mut engine,
        Some("0"),
        Command::CreateWorld { seed: "42".into() },
    ));
    assert_error(
        send(&mut engine, Some("0"), Command::Step { ticks: 1 }),
        "REVISION_CONFLICT",
    );
    assert_error(
        send(&mut engine, Some("1"), Command::Step { ticks: 601 }),
        "LIMIT_EXCEEDED",
    );
    assert_error(
        send(
            &mut engine,
            Some("1"),
            Command::SpawnEntity {
                position: Vec3 {
                    x: f64::NAN,
                    ..Vec3::default()
                },
            },
        ),
        "INVALID_ARGUMENT",
    );
    assert_error(
        send(
            &mut engine,
            Some("1"),
            Command::SetVelocity {
                entity: EntityId {
                    index: 99,
                    generation: 1,
                },
                velocity: Vec3::default(),
            },
        ),
        "UNKNOWN_ENTITY",
    );
    let response = send(&mut engine, None, Command::InspectWorld);
    assert_eq!(response.revision, "1");
    match ok(response) {
        ResultData::World { tick, entities, .. } => {
            assert_eq!(tick, "0");
            assert!(entities.is_empty());
        }
        _ => panic!("expected world"),
    }
}

#[test]
fn protocol_and_seed_are_validated() {
    let mut engine = Engine::default();
    assert_error(
        send(
            &mut engine,
            Some("0"),
            Command::CreateWorld { seed: "-1".into() },
        ),
        "INVALID_ARGUMENT",
    );
    let response = engine.execute(Request {
        protocol_version: 99,
        request_id: "test".into(),
        expected_revision: None,
        command: Command::DescribeCapabilities,
    });
    assert_error(response, "UNSUPPORTED_VERSION");
}
