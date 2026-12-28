use engine_types::WorldSeed;
use geometry::Mesh;
use std::collections::BTreeMap;
use world_stream::{
    CHUNK_SIZE, ChunkCoord, MAX_CACHE_BYTES, WorldStream, generate_chunk, sample_height,
};

fn edge(mesh: &Mesh, axis_x: bool, value: f64) -> BTreeMap<u64, [u64; 4]> {
    let mut result = BTreeMap::new();
    for (v, n) in mesh.vertices.iter().zip(&mesh.normals) {
        if (if axis_x { v.x } else { v.z }) == value {
            let along = if axis_x { v.z } else { v.x };
            result.insert(
                along.to_bits(),
                [v.y.to_bits(), n.x.to_bits(), n.y.to_bits(), n.z.to_bits()],
            );
        }
    }
    result
}

#[test]
fn repeated_generation_is_deterministic_and_seeded() {
    let coord = ChunkCoord { x: -7, z: 3 };
    let a = generate_chunk(WorldSeed(42), 1, coord, 0).unwrap();
    let b = generate_chunk(WorldSeed(42), 1, coord, 0).unwrap();
    let c = generate_chunk(WorldSeed(43), 1, coord, 0).unwrap();
    assert_eq!(a.fingerprint(), b.fingerprint());
    assert_ne!(a.fingerprint(), c.fingerprint());
    a.validate().unwrap();
}

#[test]
fn generator_v1_reference_fingerprint() {
    let mesh = generate_chunk(WorldSeed(42), 1, ChunkCoord { x: 0, z: 0 }, 0).unwrap();
    assert_eq!(mesh.fingerprint(), "a46c14f330de6a40");
}

#[test]
fn height_samples_validate_world_bounds() {
    assert!(sample_height(WorldSeed(42), 1.0, -2.0).unwrap().is_finite());
    assert!(sample_height(WorldSeed(42), f64::NAN, 0.0).is_err());
    assert!(sample_height(WorldSeed(42), f64::INFINITY, 0.0).is_err());
    assert!(sample_height(WorldSeed(42), 1e20, 0.0).is_err());
}

#[test]
fn all_lod_pairs_share_exact_edges_in_both_directions() {
    let seed = WorldSeed(123);
    for a in 0..=3 {
        for b in 0..=3 {
            let center = generate_chunk(seed, 1, ChunkCoord { x: -1, z: -2 }, a).unwrap();
            let right = generate_chunk(seed, 1, ChunkCoord { x: 0, z: -2 }, b).unwrap();
            let forward = generate_chunk(seed, 1, ChunkCoord { x: -1, z: -1 }, b).unwrap();
            let x = edge(&center, true, 0.0);
            let z = edge(&center, false, -32.0);
            assert_eq!(x.len(), CHUNK_SIZE as usize + 1);
            assert_eq!(z.len(), CHUNK_SIZE as usize + 1);
            assert_eq!(x, edge(&right, true, 0.0), "LOD {a}/{b}");
            assert_eq!(z, edge(&forward, false, -32.0), "LOD {a}/{b}");
        }
    }
}

#[test]
fn lod_reduces_geometry_and_triangles_face_up() {
    let mut previous = usize::MAX;
    for lod in 0..=3 {
        let mesh = generate_chunk(WorldSeed(7), 1, ChunkCoord { x: 4, z: 5 }, lod).unwrap();
        assert!(mesh.indices.len() < previous);
        previous = mesh.indices.len();
        for tri in mesh.indices.as_chunks::<3>().0 {
            let a = mesh.vertices[tri[0] as usize];
            let b = mesh.vertices[tri[1] as usize];
            let c = mesh.vertices[tri[2] as usize];
            assert!((b.z - a.z) * (c.x - a.x) - (b.x - a.x) * (c.z - a.z) > 0.0);
        }
    }
}

#[test]
fn cache_evicts_lru_updates_lod_and_unloads() {
    let mut stream = WorldStream::new(WorldSeed(1), 1, MAX_CACHE_BYTES, 2).unwrap();
    let a = ChunkCoord { x: 0, z: 0 };
    let b = ChunkCoord { x: 1, z: 0 };
    let c = ChunkCoord { x: 2, z: 0 };
    let initial = stream.load(a, 0).unwrap();
    stream.load(b, 1).unwrap();
    assert_eq!(stream.load(a, 0).unwrap().fingerprint, initial.fingerprint);
    stream.load(c, 2).unwrap();
    assert!(stream.mesh(b).is_none());
    let updated = stream.load(a, 3).unwrap();
    assert_ne!(updated.fingerprint, initial.fingerprint);
    assert!(stream.unload(a));
    assert!(!stream.unload(a));
    let (bytes, chunks) = stream.inspect();
    assert_eq!(chunks.len(), 1);
    assert_eq!(bytes, chunks[0].bytes);
}

#[test]
fn invalid_loads_leave_cache_unchanged() {
    let coord = ChunkCoord { x: 0, z: 0 };
    let coarse = generate_chunk(WorldSeed(1), 1, coord, 3)
        .unwrap()
        .allocated_bytes();
    let mut stream = WorldStream::new(WorldSeed(1), 1, coarse, 1).unwrap();
    let original = stream.load(coord, 3).unwrap();
    assert!(stream.load(coord, 0).is_err());
    assert!(stream.load(coord, 4).is_err());
    assert!(stream.load(ChunkCoord { x: i32::MAX, z: 0 }, 3).is_err());
    let (bytes, chunks) = stream.inspect();
    assert_eq!(bytes, original.bytes);
    assert_eq!(chunks[0].fingerprint, original.fingerprint);
    assert!(generate_chunk(WorldSeed(1), 99, coord, 0).is_err());
    assert!(WorldStream::new(WorldSeed(1), 1, 0, 1).is_err());
}
