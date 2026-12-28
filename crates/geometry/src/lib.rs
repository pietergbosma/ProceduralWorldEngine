use engine_types::Vec3;
use serde::{Deserialize, Serialize};

pub const MAX_VERTICES: usize = 100_000;
pub const MAX_INDICES: usize = 600_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Shape {
    Cuboid {
        size: Vec3,
    },
    Sphere {
        radius: f64,
        segments: u32,
        rings: u32,
    },
    Cylinder {
        radius: f64,
        height: f64,
        segments: u32,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Bounds {
    pub min: Vec3,
    pub max: Vec3,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mesh {
    pub vertices: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub indices: Vec<u32>,
    pub bounds: Bounds,
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.x - b.x,
        y: a.y - b.y,
        z: a.z - b.z,
    }
}
fn cross(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.y * b.z - a.z * b.y,
        y: a.z * b.x - a.x * b.z,
        z: a.x * b.y - a.y * b.x,
    }
}
fn length(v: Vec3) -> f64 {
    v.x.hypot(v.y).hypot(v.z)
}
fn dimension(n: f64) -> bool {
    n.is_finite() && (0.001..=10_000.0).contains(&n)
}

impl Mesh {
    pub fn from_parts(
        vertices: Vec<Vec3>,
        normals: Vec<Vec3>,
        indices: Vec<u32>,
    ) -> Result<Self, String> {
        if vertices.is_empty() || vertices.len() > MAX_VERTICES || indices.len() > MAX_INDICES {
            return Err("Mesh size outside limits".into());
        }
        let mut bounds = Bounds {
            min: vertices[0],
            max: vertices[0],
        };
        for v in &vertices {
            if !v.is_finite() {
                return Err("Non-finite vertex".into());
            }
            bounds.min.x = bounds.min.x.min(v.x);
            bounds.max.x = bounds.max.x.max(v.x);
            bounds.min.y = bounds.min.y.min(v.y);
            bounds.max.y = bounds.max.y.max(v.y);
            bounds.min.z = bounds.min.z.min(v.z);
            bounds.max.z = bounds.max.z.max(v.z);
        }
        let mesh = Self {
            vertices,
            normals,
            indices,
            bounds,
        };
        mesh.validate()?;
        Ok(mesh)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.vertices.is_empty()
            || self.vertices.len() > MAX_VERTICES
            || self.normals.len() != self.vertices.len()
            || self.indices.is_empty()
            || self.indices.len() > MAX_INDICES
            || !self.indices.len().is_multiple_of(3)
        {
            return Err("Invalid mesh dimensions".into());
        }
        let b = self.bounds;
        if !b.min.is_finite()
            || !b.max.is_finite()
            || b.min.x > b.max.x
            || b.min.y > b.max.y
            || b.min.z > b.max.z
        {
            return Err("Invalid bounds".into());
        }
        for (v, n) in self.vertices.iter().zip(&self.normals) {
            if !v.is_finite()
                || !n.is_finite()
                || (length(*n) - 1.0).abs() > 1e-6
                || v.x < b.min.x
                || v.x > b.max.x
                || v.y < b.min.y
                || v.y > b.max.y
                || v.z < b.min.z
                || v.z > b.max.z
            {
                return Err("Invalid vertex or normal".into());
            }
        }
        for tri in self.indices.as_chunks::<3>().0 {
            let a = *self
                .vertices
                .get(tri[0] as usize)
                .ok_or("Index out of bounds")?;
            let b = *self
                .vertices
                .get(tri[1] as usize)
                .ok_or("Index out of bounds")?;
            let c = *self
                .vertices
                .get(tri[2] as usize)
                .ok_or("Index out of bounds")?;
            let area = length(cross(sub(b, a), sub(c, a)));
            if !area.is_finite() || area == 0.0 {
                return Err("Degenerate triangle".into());
            }
        }
        Ok(())
    }

    /// Allocated vector payload bytes, excluding the fixed-size Mesh header.
    pub fn allocated_bytes(&self) -> usize {
        (self.vertices.capacity() + self.normals.capacity()) * std::mem::size_of::<Vec3>()
            + self.indices.capacity() * std::mem::size_of::<u32>()
    }

    /// Stable FNV-1a over little-endian coordinates, normals and indices.
    pub fn fingerprint(&self) -> String {
        let mut hash = 0xcbf29ce484222325u64;
        let mut feed = |bytes: &[u8]| {
            for byte in bytes {
                hash = (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3);
            }
        };
        for v in self.vertices.iter().chain(&self.normals) {
            for n in [v.x, v.y, v.z] {
                feed(&n.to_bits().to_le_bytes());
            }
        }
        for i in &self.indices {
            feed(&i.to_le_bytes());
        }
        format!("{hash:016x}")
    }
}

pub fn generate(shape: &Shape) -> Result<Mesh, String> {
    let (mut vertices, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    match *shape {
        Shape::Cuboid { size } => {
            if !dimension(size.x) || !dimension(size.y) || !dimension(size.z) {
                return Err("Invalid cuboid size".into());
            }
            let (x, y, z) = (size.x / 2.0, size.y / 2.0, size.z / 2.0);
            for (center, u, v, normal) in [
                (
                    Vec3 { x, y: 0.0, z: 0.0 },
                    Vec3 { x: 0.0, y, z: 0.0 },
                    Vec3 { x: 0.0, y: 0.0, z },
                    Vec3 {
                        x: 1.0,
                        y: 0.0,
                        z: 0.0,
                    },
                ),
                (
                    Vec3 {
                        x: -x,
                        y: 0.0,
                        z: 0.0,
                    },
                    Vec3 { x: 0.0, y: 0.0, z },
                    Vec3 { x: 0.0, y, z: 0.0 },
                    Vec3 {
                        x: -1.0,
                        y: 0.0,
                        z: 0.0,
                    },
                ),
                (
                    Vec3 { x: 0.0, y, z: 0.0 },
                    Vec3 { x: 0.0, y: 0.0, z },
                    Vec3 { x, y: 0.0, z: 0.0 },
                    Vec3 {
                        x: 0.0,
                        y: 1.0,
                        z: 0.0,
                    },
                ),
                (
                    Vec3 {
                        x: 0.0,
                        y: -y,
                        z: 0.0,
                    },
                    Vec3 { x, y: 0.0, z: 0.0 },
                    Vec3 { x: 0.0, y: 0.0, z },
                    Vec3 {
                        x: 0.0,
                        y: -1.0,
                        z: 0.0,
                    },
                ),
                (
                    Vec3 { x: 0.0, y: 0.0, z },
                    Vec3 { x, y: 0.0, z: 0.0 },
                    Vec3 { x: 0.0, y, z: 0.0 },
                    Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: 1.0,
                    },
                ),
                (
                    Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: -z,
                    },
                    Vec3 { x: 0.0, y, z: 0.0 },
                    Vec3 { x, y: 0.0, z: 0.0 },
                    Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: -1.0,
                    },
                ),
            ] {
                let base = vertices.len() as u32;
                for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    vertices.push(Vec3 {
                        x: center.x + a * u.x + b * v.x,
                        y: center.y + a * u.y + b * v.y,
                        z: center.z + a * u.z + b * v.z,
                    });
                    normals.push(normal);
                }
                indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
            }
        }
        Shape::Sphere {
            radius,
            segments,
            rings,
        } => {
            if !dimension(radius) || !(3..=128).contains(&segments) || !(2..=64).contains(&rings) {
                return Err("Invalid sphere parameters".into());
            }
            vertices.push(Vec3 {
                x: 0.0,
                y: radius,
                z: 0.0,
            });
            normals.push(Vec3 {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            });
            for r in 1..rings {
                let theta = std::f64::consts::PI * f64::from(r) / f64::from(rings);
                for s in 0..segments {
                    let phi = std::f64::consts::TAU * f64::from(s) / f64::from(segments);
                    let n = Vec3 {
                        x: theta.sin() * phi.cos(),
                        y: theta.cos(),
                        z: theta.sin() * phi.sin(),
                    };
                    normals.push(n);
                    vertices.push(Vec3 {
                        x: n.x * radius,
                        y: n.y * radius,
                        z: n.z * radius,
                    });
                }
            }
            let south = vertices.len() as u32;
            vertices.push(Vec3 {
                x: 0.0,
                y: -radius,
                z: 0.0,
            });
            normals.push(Vec3 {
                x: 0.0,
                y: -1.0,
                z: 0.0,
            });
            for s in 0..segments {
                let next = (s + 1) % segments;
                indices.extend([0, 1 + next, 1 + s]);
                for r in 0..rings - 2 {
                    let a = 1 + r * segments + s;
                    let b = 1 + r * segments + next;
                    indices.extend([a, b, a + segments, b, b + segments, a + segments]);
                }
                let a = 1 + (rings - 2) * segments;
                indices.extend([a + s, a + next, south]);
            }
        }
        Shape::Cylinder {
            radius,
            height,
            segments,
        } => {
            if !dimension(radius) || !dimension(height) || !(3..=256).contains(&segments) {
                return Err("Invalid cylinder parameters".into());
            }
            for s in 0..segments {
                let phi = std::f64::consts::TAU * f64::from(s) / f64::from(segments);
                let n = Vec3 {
                    x: phi.cos(),
                    y: 0.0,
                    z: phi.sin(),
                };
                for y in [-height / 2.0, height / 2.0] {
                    vertices.push(Vec3 {
                        x: n.x * radius,
                        y,
                        z: n.z * radius,
                    });
                    normals.push(n);
                }
            }
            for s in 0..segments {
                let a = 2 * s;
                let b = 2 * ((s + 1) % segments);
                indices.extend([a, a + 1, b, a + 1, b + 1, b]);
            }
            for sign in [-1.0, 1.0] {
                let center = vertices.len() as u32;
                let normal = Vec3 {
                    x: 0.0,
                    y: sign,
                    z: 0.0,
                };
                vertices.push(Vec3 {
                    x: 0.0,
                    y: sign * height / 2.0,
                    z: 0.0,
                });
                normals.push(normal);
                for s in 0..segments {
                    let phi = std::f64::consts::TAU * f64::from(s) / f64::from(segments);
                    vertices.push(Vec3 {
                        x: radius * phi.cos(),
                        y: sign * height / 2.0,
                        z: radius * phi.sin(),
                    });
                    normals.push(normal);
                }
                for s in 0..segments {
                    let a = center + 1 + s;
                    let b = center + 1 + (s + 1) % segments;
                    if sign > 0.0 {
                        indices.extend([center, b, a]);
                    } else {
                        indices.extend([center, a, b]);
                    }
                }
            }
        }
    }
    Mesh::from_parts(vertices, normals, indices)
}
