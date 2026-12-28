use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u32 = 1;
pub const GENERATOR_VERSION: u32 = 1;
pub const TICKS_PER_SECOND: u32 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct EntityId {
    pub index: u32,
    pub generation: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorldSeed(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tick(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub fn advance(self, velocity: Self, dt: f64) -> Self {
        Self {
            x: self.x + velocity.x * dt,
            y: self.y + velocity.y * dt,
            z: self.z + velocity.z * dt,
        }
    }
}

// SplitMix64 mixing with explicit wrapping arithmetic.
pub fn mix64(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d049bb133111eb);
    value ^ (value >> 31)
}

/// Version 1 uses FNV-1a for domain bytes and SplitMix64 for mixing.
pub fn derive_seed(seed: WorldSeed, domain: &str, x: i32, z: i32) -> WorldSeed {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in domain.as_bytes() {
        hash = (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3);
    }
    let coordinates = (u64::from(x as u32) << 32) | u64::from(z as u32);
    WorldSeed(mix64(
        seed.0 ^ mix64(hash) ^ mix64(coordinates) ^ u64::from(GENERATOR_VERSION),
    ))
}

#[derive(Debug, Clone)]
pub struct SeedRng(pub u64);

impl SeedRng {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        mix64(self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitmix_reference_vector() {
        let mut rng = SeedRng(0);
        assert_eq!(rng.next_u64(), 0xe220a8397b1dcdaf);
        assert_eq!(rng.next_u64(), 0x6e789e6aa1b965f4);
    }

    #[test]
    fn seed_derivation_is_repeatable_and_separated() {
        let a = derive_seed(WorldSeed(42), "terrain", -2, 3);
        assert_eq!(a, derive_seed(WorldSeed(42), "terrain", -2, 3));
        assert_ne!(a, derive_seed(WorldSeed(42), "audio", -2, 3));
        assert_ne!(a, derive_seed(WorldSeed(42), "terrain", 2, 3));
    }
}
