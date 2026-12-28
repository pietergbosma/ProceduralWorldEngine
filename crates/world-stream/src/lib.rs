use engine_types::{GENERATOR_VERSION, Vec3, WorldSeed, mix64};
use geometry::Mesh;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

pub const CHUNK_SIZE: i32 = 32;
pub const MAX_LOD: u8 = 3;
pub const MAX_CHUNK_COORD: i32 = 1_000_000;
pub const MAX_CACHE_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_CACHE_CHUNKS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ChunkCoord {
    pub x: i32,
    pub z: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkInfo {
    pub coord: ChunkCoord,
    pub lod: u8,
    pub vertices: usize,
    pub indices: usize,
    pub bytes: usize,
    pub fingerprint: String,
    pub bounds: geometry::Bounds,
}

#[derive(Debug, Clone)]
struct Chunk {
    info: ChunkInfo,
    mesh: Mesh,
}

fn lattice(seed: WorldSeed, x: i64, z: i64, scale: i64) -> f64 {
    let bits = mix64(
        seed.0 ^ mix64(x as u64) ^ mix64((z as u64) ^ 0x9e3779b97f4a7c15) ^ mix64(scale as u64),
    );
    ((bits >> 11) as f64 / ((1u64 << 53) as f64)) * 2.0 - 1.0
}

fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Continuous world-space height. All chunks sample the same global lattice.
fn height(seed: WorldSeed, x: f64, z: f64) -> f64 {
    let mut result = 0.0;
    for (scale, amplitude) in [(64i64, 12.0), (32, 5.0), (16, 2.0)] {
        let gx = x / scale as f64;
        let gz = z / scale as f64;
        let ix = gx.floor() as i64;
        let iz = gz.floor() as i64;
        let tx = smooth(gx - ix as f64);
        let tz = smooth(gz - iz as f64);
        result += amplitude
            * lerp(
                lerp(
                    lattice(seed, ix, iz, scale),
                    lattice(seed, ix + 1, iz, scale),
                    tx,
                ),
                lerp(
                    lattice(seed, ix, iz + 1, scale),
                    lattice(seed, ix + 1, iz + 1, scale),
                    tx,
                ),
                tz,
            );
    }
    result
}

/// Sample within the supported world extent, including the outer chunk edge.
pub fn sample_height(seed: WorldSeed, x: f64, z: f64) -> Result<f64, String> {
    let limit = f64::from(MAX_CHUNK_COORD) * f64::from(CHUNK_SIZE) + f64::from(CHUNK_SIZE);
    if !x.is_finite() || !z.is_finite() || x.abs() > limit || z.abs() > limit {
        return Err("Sample coordinates outside world bounds".into());
    }
    Ok(height(seed, x, z))
}

fn normal(seed: WorldSeed, x: f64, z: f64) -> Vec3 {
    let dx = height(seed, x - 1.0, z) - height(seed, x + 1.0, z);
    let dz = height(seed, x, z - 1.0) - height(seed, x, z + 1.0);
    let length = (dx * dx + 4.0 + dz * dz).sqrt();
    Vec3 {
        x: dx / length,
        y: 2.0 / length,
        z: dz / length,
    }
}

pub fn generate_chunk(
    seed: WorldSeed,
    version: u32,
    coord: ChunkCoord,
    lod: u8,
) -> Result<Mesh, String> {
    if version != GENERATOR_VERSION {
        return Err("Unsupported generator version".into());
    }
    if !(-MAX_CHUNK_COORD..=MAX_CHUNK_COORD).contains(&coord.x)
        || !(-MAX_CHUNK_COORD..=MAX_CHUNK_COORD).contains(&coord.z)
        || lod > MAX_LOD
    {
        return Err("Invalid chunk coordinates or LOD".into());
    }
    let ox = f64::from(coord.x) * f64::from(CHUNK_SIZE);
    let oz = f64::from(coord.z) * f64::from(CHUNK_SIZE);
    let step = 1i32 << lod;
    let (mut vertices, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    let mut next_vertex = 0u32;
    let mut add = |x: f64, z: f64| {
        vertices.push(Vec3 {
            x,
            y: height(seed, x, z),
            z,
        });
        normals.push(normal(seed, x, z));
    };
    for x in (0..CHUNK_SIZE).step_by(step as usize) {
        for z in (0..CHUNK_SIZE).step_by(step as usize) {
            // Every outer edge uses unit segments at every LOD. The cell fan
            // stitches these edges to the coarser interior without T-junctions.
            let corners = [(x, z), (x, z + step), (x + step, z + step), (x + step, z)];
            let mut perimeter = Vec::new();
            for edge in 0..4 {
                let (ax, az) = corners[edge];
                let (bx, bz) = corners[(edge + 1) % 4];
                let boundary = (ax == bx && (ax == 0 || ax == CHUNK_SIZE))
                    || (az == bz && (az == 0 || az == CHUNK_SIZE));
                let segments = if boundary { step } else { 1 };
                for i in 0..segments {
                    perimeter.push((
                        f64::from(ax) + f64::from(bx - ax) * f64::from(i) / f64::from(segments),
                        f64::from(az) + f64::from(bz - az) * f64::from(i) / f64::from(segments),
                    ));
                }
            }
            let first = next_vertex;
            add(
                ox + f64::from(x) + f64::from(step) / 2.0,
                oz + f64::from(z) + f64::from(step) / 2.0,
            );
            for (px, pz) in &perimeter {
                add(ox + px, oz + pz);
            }
            for i in 0..perimeter.len() as u32 {
                indices.extend([
                    first,
                    first + 1 + i,
                    first + 1 + (i + 1) % perimeter.len() as u32,
                ]);
            }
            next_vertex += 1 + perimeter.len() as u32;
        }
    }
    Mesh::from_parts(vertices, normals, indices)
}

#[derive(Debug, Clone)]
pub struct WorldStream {
    seed: WorldSeed,
    version: u32,
    max_bytes: usize,
    max_chunks: usize,
    bytes: usize,
    chunks: BTreeMap<ChunkCoord, Chunk>,
    lru: VecDeque<ChunkCoord>,
}

impl WorldStream {
    pub fn new(
        seed: WorldSeed,
        version: u32,
        max_bytes: usize,
        max_chunks: usize,
    ) -> Result<Self, String> {
        if version != GENERATOR_VERSION
            || !(1024..=MAX_CACHE_BYTES).contains(&max_bytes)
            || !(1..=MAX_CACHE_CHUNKS).contains(&max_chunks)
        {
            return Err("Invalid generator version or cache limits".into());
        }
        Ok(Self {
            seed,
            version,
            max_bytes,
            max_chunks,
            bytes: 0,
            chunks: BTreeMap::new(),
            lru: VecDeque::new(),
        })
    }

    pub fn load(&mut self, coord: ChunkCoord, lod: u8) -> Result<ChunkInfo, String> {
        if let Some(chunk) = self.chunks.get(&coord).filter(|c| c.info.lod == lod) {
            let info = chunk.info.clone();
            self.touch(coord);
            return Ok(info);
        }
        // Generate and validate before changing the cache.
        let mesh = generate_chunk(self.seed, self.version, coord, lod)?;
        let bytes = mesh.allocated_bytes();
        if bytes > self.max_bytes {
            return Err("Chunk exceeds cache byte budget".into());
        }
        let info = ChunkInfo {
            coord,
            lod,
            vertices: mesh.vertices.len(),
            indices: mesh.indices.len(),
            bytes,
            fingerprint: mesh.fingerprint(),
            bounds: mesh.bounds,
        };
        self.unload(coord);
        while self.bytes + bytes > self.max_bytes || self.chunks.len() >= self.max_chunks {
            let oldest = self.lru.pop_front().expect("nonempty cache has LRU entry");
            if let Some(chunk) = self.chunks.remove(&oldest) {
                self.bytes -= chunk.info.bytes;
            }
        }
        self.bytes += bytes;
        self.chunks.insert(
            coord,
            Chunk {
                info: info.clone(),
                mesh,
            },
        );
        self.lru.push_back(coord);
        Ok(info)
    }

    fn touch(&mut self, coord: ChunkCoord) {
        self.lru.retain(|c| *c != coord);
        self.lru.push_back(coord);
    }

    pub fn unload(&mut self, coord: ChunkCoord) -> bool {
        self.lru.retain(|c| *c != coord);
        if let Some(chunk) = self.chunks.remove(&coord) {
            self.bytes -= chunk.info.bytes;
            true
        } else {
            false
        }
    }

    pub fn mesh(&self, coord: ChunkCoord) -> Option<&Mesh> {
        self.chunks.get(&coord).map(|c| &c.mesh)
    }
    pub fn inspect(&self) -> (usize, Vec<ChunkInfo>) {
        (
            self.bytes,
            self.chunks.values().map(|c| c.info.clone()).collect(),
        )
    }
}
