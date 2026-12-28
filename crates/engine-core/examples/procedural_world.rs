use agent_contract::{Command, Outcome, Request, ResultData};
use engine_core::Engine;
use engine_types::{PROTOCOL_VERSION, Vec3, WorldSeed};
use geometry::Shape;
use world_stream::{ChunkCoord, sample_height};

fn main() {
    let mut engine = Engine::default();
    let mut revision = 0u64;
    let mut send = |command: Command, mutate: bool| {
        let response = engine.execute(Request {
            protocol_version: PROTOCOL_VERSION,
            request_id: format!("world-{revision}"),
            expected_revision: mutate.then(|| revision.to_string()),
            command,
        });
        revision = response.revision.parse().expect("revision");
        match response.outcome {
            Outcome::Ok { data } => data,
            Outcome::Error { error } => panic!("{}: {}", error.code, error.message),
        }
    };
    send(
        Command::ConfigureTerrain {
            seed: "42".into(),
            generator_version: 1,
            max_bytes: 8 * 1024 * 1024,
            max_chunks: 4,
        },
        true,
    );
    for (x, z, lod) in [(0, 0, 0), (1, 0, 1), (0, 1, 2)] {
        if let ResultData::ChunkLoaded { chunk } = send(
            Command::LoadChunk {
                coord: ChunkCoord { x, z },
                lod,
            },
            true,
        ) {
            println!(
                "chunk ({x}, {z}) LOD {lod}: {} vertices, fingerprint {}",
                chunk.vertices, chunk.fingerprint
            );
        }
    }
    for (x, z, shape) in [
        (
            4.0,
            4.0,
            Shape::Cuboid {
                size: Vec3 {
                    x: 2.0,
                    y: 1.0,
                    z: 3.0,
                },
            },
        ),
        (
            8.0,
            4.0,
            Shape::Sphere {
                radius: 1.0,
                segments: 16,
                rings: 8,
            },
        ),
        (
            12.0,
            4.0,
            Shape::Cylinder {
                radius: 0.5,
                height: 2.0,
                segments: 16,
            },
        ),
    ] {
        if let ResultData::Geometry { mesh } = send(Command::GenerateGeometry { shape }, false) {
            let y = sample_height(WorldSeed(42), x, z).expect("position inside world")
                - mesh.bounds.min.y;
            println!(
                "object at ({x}, {y:.3}, {z}): {} vertices, local bounds {:?}",
                mesh.vertices.len(),
                mesh.bounds
            );
        }
    }
    if let ResultData::Terrain { bytes, chunks } = send(Command::InspectTerrain, false) {
        println!("{} loaded chunks, {bytes} cached mesh bytes", chunks.len());
    }
}
