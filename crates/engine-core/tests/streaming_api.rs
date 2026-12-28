use agent_contract::{Command, Outcome, Request, Response, ResultData};
use engine_core::Engine;
use engine_types::{PROTOCOL_VERSION, Vec3};
use geometry::Shape;
use world_stream::ChunkCoord;

fn send(engine: &mut Engine, revision: Option<u64>, command: Command) -> Response {
    engine.execute(Request {
        protocol_version: PROTOCOL_VERSION,
        request_id: "stream".into(),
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

#[test]
fn agent_generates_inspects_updates_and_unloads_transactionally() {
    let mut engine = Engine::default();
    let coord = ChunkCoord { x: -1, z: 2 };
    ok(send(
        &mut engine,
        Some(0),
        Command::ConfigureTerrain {
            seed: "42".into(),
            generator_version: 1,
            max_bytes: 8 * 1024 * 1024,
            max_chunks: 2,
        },
    ));
    let first = match ok(send(
        &mut engine,
        Some(1),
        Command::LoadChunk { coord, lod: 0 },
    )) {
        ResultData::ChunkLoaded { chunk } => chunk,
        _ => panic!("expected chunk"),
    };
    fails(
        send(&mut engine, Some(2), Command::LoadChunk { coord, lod: 4 }),
        "TERRAIN_ERROR",
    );
    fails(
        send(
            &mut engine,
            Some(2),
            Command::ConfigureTerrain {
                seed: "42".into(),
                generator_version: 99,
                max_bytes: 1024,
                max_chunks: 1,
            },
        ),
        "INVALID_ARGUMENT",
    );
    let response = send(&mut engine, None, Command::InspectTerrain);
    assert_eq!(response.revision, "2");
    match ok(response) {
        ResultData::Terrain { chunks, .. } => assert_eq!(chunks[0].fingerprint, first.fingerprint),
        _ => panic!("expected terrain"),
    }
    match ok(send(&mut engine, None, Command::InspectChunk { coord })) {
        ResultData::Chunk { mesh } => {
            mesh.validate().unwrap();
            assert_eq!(mesh.fingerprint(), first.fingerprint);
        }
        _ => panic!("expected mesh"),
    }
    ok(send(
        &mut engine,
        Some(2),
        Command::LoadChunk { coord, lod: 3 },
    ));
    ok(send(&mut engine, Some(3), Command::UnloadChunk { coord }));
    fails(
        send(&mut engine, None, Command::InspectChunk { coord }),
        "UNKNOWN_CHUNK",
    );
    let response = send(
        &mut engine,
        None,
        Command::GenerateGeometry {
            shape: Shape::Cuboid {
                size: Vec3 {
                    x: 1.0,
                    y: 2.0,
                    z: 3.0,
                },
            },
        },
    );
    assert_eq!(response.revision, "4");
    match ok(response) {
        ResultData::Geometry { mesh } => mesh.validate().unwrap(),
        _ => panic!("expected geometry"),
    }
    fails(
        send(
            &mut engine,
            None,
            Command::GenerateGeometry {
                shape: Shape::Sphere {
                    radius: -1.0,
                    segments: 8,
                    rings: 4,
                },
            },
        ),
        "INVALID_ARGUMENT",
    );
}
