use agent_contract::{Command, Outcome, Request, Response, ResultData};
use engine_core::Engine;
use engine_types::{EntityId, PROTOCOL_VERSION, Vec3, WorldSeed};
use physics::{BodyKind, BodySpec, Collider};
use serde_json::{Value, json};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}
fn send(engine: &mut Engine, revision: Option<u64>, command: Command) -> Response {
    engine.execute(Request {
        protocol_version: PROTOCOL_VERSION,
        request_id: "physics".into(),
        expected_revision: revision.map(|r| r.to_string()),
        command,
    })
}
fn ok(r: Response) -> ResultData {
    match r.outcome {
        Outcome::Ok { data } => data,
        Outcome::Error { error } => panic!("{}: {}", error.code, error.message),
    }
}
fn fails(r: Response, code: &str) {
    match r.outcome {
        Outcome::Error { error } => assert_eq!(error.code, code),
        Outcome::Ok { .. } => panic!("expected {code}"),
    }
}
fn spec(kind: BodyKind, collider: Collider, trigger: bool) -> BodySpec {
    BodySpec {
        kind,
        collider,
        mass: 1.0,
        trigger,
    }
}
fn spawn(engine: &mut Engine, revision: u64, position: Vec3) -> EntityId {
    match ok(send(
        engine,
        Some(revision),
        Command::SpawnEntity { position },
    )) {
        ResultData::EntitySpawned { entity } => entity,
        _ => panic!("expected entity"),
    }
}

#[test]
fn actual_seeded_heightfield_supports_falling_body() {
    let mut engine = Engine::default();
    ok(send(
        &mut engine,
        Some(0),
        Command::CreateWorld { seed: "42".into() },
    ));
    let ground = world_stream::sample_height(WorldSeed(42), 3.0, 4.0).unwrap();
    let entity = spawn(&mut engine, 1, v(3.0, ground + 5.0, 4.0));
    ok(send(
        &mut engine,
        Some(2),
        Command::ConfigurePhysics { terrain: true },
    ));
    ok(send(
        &mut engine,
        Some(3),
        Command::SetBody {
            entity,
            spec: spec(BodyKind::Dynamic, Collider::Sphere { radius: 0.5 }, false),
        },
    ));
    ok(send(&mut engine, Some(4), Command::Step { ticks: 180 }));
    match ok(send(&mut engine, None, Command::InspectPhysics)) {
        ResultData::Physics { bodies, .. } => {
            assert!(bodies[0].grounded);
            assert!((bodies[0].position.y - ground - 0.5).abs() < 1e-8);
            assert_eq!(bodies[0].velocity.y, 0.0);
        }
        _ => panic!("expected physics"),
    }
}

#[test]
fn trigger_rules_can_win_a_game_and_invalid_commands_are_atomic() {
    let mut raw: Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/collect-five.json")).unwrap();
    raw["scenes"]["field"]["entities"] = json!([
        {"prefab":"player","position":{"x":0,"y":0,"z":0}},
        {"prefab":"cell","position":{"x":1,"y":0,"z":0}}
    ]);
    raw["rules"] = json!([{ "on":{"type":"trigger","sensor":"cell","other":"player"},
        "actions":[{"type":"add_counter","counter":"score","amount":5}] }]);
    raw["prefabs"]["player"]["components"] = json!([{ "type":"rigid_body", "spec":{
        "kind":"character", "collider":{"type":"capsule","radius":0.25,"half_height":0.5},
        "mass":1.0, "trigger":false } }]);
    raw["prefabs"]["cell"]["components"] = json!([{ "type":"interactable" }, { "type":"rigid_body", "spec":{
        "kind":"static", "collider":{"type":"sphere","radius":0.25}, "mass":1.0, "trigger":true } }]);
    let definition = serde_json::from_value(raw).unwrap();
    let mut engine = Engine::default();
    ok(send(
        &mut engine,
        Some(0),
        Command::CreateGame {
            definition: Box::new(definition),
        },
    ));
    let ids = match ok(send(&mut engine, None, Command::InspectGame)) {
        ResultData::Game { state } => state.entities.iter().map(|e| e.id).collect::<Vec<_>>(),
        _ => panic!("expected game"),
    };
    fails(
        send(
            &mut engine,
            Some(1),
            Command::CharacterInput {
                entity: ids[0],
                movement: v(2.0, 0.0, 0.0),
            },
        ),
        "PHYSICS_ERROR",
    );
    let check = send(&mut engine, None, Command::InspectPhysics);
    assert_eq!(check.revision, "1");
    ok(send(
        &mut engine,
        Some(1),
        Command::CharacterInput {
            entity: ids[0],
            movement: v(1.0, 0.0, 0.0),
        },
    ));
    ok(send(&mut engine, Some(2), Command::Step { ticks: 30 }));
    match ok(send(&mut engine, None, Command::InspectGame)) {
        ResultData::Game { state } => {
            assert_eq!(state.status, "won");
            assert_eq!(state.counters["score"], 5);
        }
        _ => panic!("expected game"),
    }
}

#[test]
fn api_raycast_overlap_impulse_and_failed_body_are_transactional() {
    let mut engine = Engine::default();
    ok(send(
        &mut engine,
        Some(0),
        Command::CreateWorld { seed: "0".into() },
    ));
    let entity = spawn(&mut engine, 1, v(0.0, 0.0, 0.0));
    let collider = Collider::Box {
        half_extents: v(1.0, 1.0, 1.0),
    };
    ok(send(
        &mut engine,
        Some(2),
        Command::SetBody {
            entity,
            spec: spec(BodyKind::Dynamic, collider, false),
        },
    ));
    fails(
        send(
            &mut engine,
            Some(3),
            Command::ApplyImpulse {
                entity,
                impulse: v(f64::INFINITY, 0.0, 0.0),
            },
        ),
        "PHYSICS_ERROR",
    );
    let response = send(
        &mut engine,
        None,
        Command::Raycast {
            origin: v(-3.0, 0.0, 0.0),
            direction: v(1.0, 0.0, 0.0),
            max_distance: 5.0,
        },
    );
    assert_eq!(response.revision, "3");
    match ok(response) {
        ResultData::Raycast { hit: Some(hit) } => {
            assert_eq!(hit.entity, entity);
            assert_eq!(hit.distance, 2.0);
        }
        _ => panic!("expected hit"),
    }
    match ok(send(
        &mut engine,
        None,
        Command::Overlap {
            collider: Collider::Sphere { radius: 0.2 },
            position: v(0.0, 0.0, 0.0),
        },
    )) {
        ResultData::Overlap { entities } => assert_eq!(entities, vec![entity]),
        _ => panic!("expected overlap"),
    }
    ok(send(
        &mut engine,
        Some(3),
        Command::ApplyImpulse {
            entity,
            impulse: v(2.0, 0.0, 0.0),
        },
    ));
    match ok(send(&mut engine, None, Command::InspectPhysics)) {
        ResultData::Physics { bodies, .. } => assert_eq!(bodies[0].velocity.x, 2.0),
        _ => panic!("expected physics"),
    }
}
