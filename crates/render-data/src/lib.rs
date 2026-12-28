//! CPU-only presentation data. Matrices use column-major WebGPU clip coordinates.
use engine_types::{GENERATOR_VERSION, Vec3, WorldSeed};
use geometry::{Bounds, Mesh, Shape};
use serde::Serialize;
use world_stream::{ChunkCoord, MAX_CACHE_BYTES, MAX_CACHE_CHUNKS, WorldStream, sample_height};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}
fn sub(a: Vec3, b: Vec3) -> Vec3 {
    v(a.x - b.x, a.y - b.y, a.z - b.z)
}
fn dot(a: Vec3, b: Vec3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}
fn cross(a: Vec3, b: Vec3) -> Vec3 {
    v(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}
fn unit(a: Vec3) -> Vec3 {
    let n = dot(a, a).sqrt();
    v(a.x / n, a.y / n, a.z / n)
}
pub type Matrix = [f64; 16];
fn mul(a: Matrix, b: Matrix) -> Matrix {
    let mut c = [0.0; 16];
    for col in 0..4 {
        for row in 0..4 {
            c[col * 4 + row] = (0..4).map(|k| a[k * 4 + row] * b[col * 4 + k]).sum();
        }
    }
    c
}
fn look_at(eye: Vec3, target: Vec3) -> Matrix {
    let z = unit(sub(eye, target));
    let x = unit(cross(v(0.0, 1.0, 0.0), z));
    let y = cross(z, x);
    [
        x.x,
        y.x,
        z.x,
        0.0,
        x.y,
        y.y,
        z.y,
        0.0,
        x.z,
        y.z,
        z.z,
        0.0,
        -dot(x, eye),
        -dot(y, eye),
        -dot(z, eye),
        1.0,
    ]
}
pub fn perspective(eye: Vec3, target: Vec3, aspect: f64) -> Result<Matrix, String> {
    if !eye.is_finite()
        || !target.is_finite()
        || [eye.x, eye.y, eye.z, target.x, target.y, target.z]
            .into_iter()
            .any(|n| n.abs() > 1_000_000.0)
        || !aspect.is_finite()
        || !(0.1..=10.0).contains(&aspect)
        || dot(sub(eye, target), sub(eye, target)) < 0.0001
        || dot(
            cross(sub(eye, target), v(0.0, 1.0, 0.0)),
            cross(sub(eye, target), v(0.0, 1.0, 0.0)),
        ) < 1e-8
    {
        return Err("Invalid camera".into());
    }
    let f = 1.0 / (60.0_f64.to_radians() / 2.0).tan();
    let (near, far) = (0.1, 250.0);
    let p = [
        f / aspect,
        0.0,
        0.0,
        0.0,
        0.0,
        f,
        0.0,
        0.0,
        0.0,
        0.0,
        far / (near - far),
        -1.0,
        0.0,
        0.0,
        near * far / (near - far),
        0.0,
    ];
    Ok(mul(p, look_at(eye, target)))
}
pub fn light_matrix() -> Matrix {
    let s = 65.0;
    let n = 1.0;
    let f = 170.0;
    let p = [
        1.0 / s,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0 / s,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0 / (n - f),
        0.0,
        0.0,
        0.0,
        n / (n - f),
        1.0,
    ];
    mul(p, look_at(v(35.0, 60.0, 30.0), v(0.0, 0.0, 0.0)))
}
fn visible(bounds: Bounds, pos: Vec3, scale: Vec3, m: Matrix) -> bool {
    let mut outside = [true; 6];
    for x in [bounds.min.x, bounds.max.x] {
        for y in [bounds.min.y, bounds.max.y] {
            for z in [bounds.min.z, bounds.max.z] {
                let p = [
                    pos.x + x * scale.x,
                    pos.y + y * scale.y,
                    pos.z + z * scale.z,
                    1.0,
                ];
                let mut q = [0.0; 4];
                for r in 0..4 {
                    q[r] = (0..4).map(|c| m[c * 4 + r] * p[c]).sum();
                }
                let tests = [
                    q[0] < -q[3],
                    q[0] > q[3],
                    q[1] < -q[3],
                    q[1] > q[3],
                    q[2] < 0.0,
                    q[2] > q[3],
                ];
                for i in 0..6 {
                    outside[i] &= tests[i];
                }
            }
        }
    }
    !outside.into_iter().any(|b| b)
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Material {
    pub color: [f32; 4],
    pub roughness: f32,
    pub metallic: f32,
    pub emissive: f32,
}
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Instance {
    pub mesh: usize,
    pub material: usize,
    pub position: Vec3,
    pub scale: Vec3,
}
#[derive(Debug, Serialize)]
pub struct Frame {
    pub view_projection: Matrix,
    pub light_projection: Matrix,
    pub instances: Vec<Instance>,
    pub casters: Vec<Instance>,
    pub total: usize,
}
pub struct Scene {
    pub meshes: Vec<Mesh>,
    pub materials: Vec<Material>,
    pub instances: Vec<Instance>,
}
impl Scene {
    pub fn add_entity(&mut self, position: Vec3) -> usize {
        let index = self.instances.len();
        self.instances.push(Instance {
            mesh: self.meshes.len() - 2,
            material: 2,
            position,
            scale: v(1.0, 1.0, 1.0),
        });
        index
    }
    pub fn demo() -> Result<Self, String> {
        let seed = WorldSeed(42);
        let mut stream =
            WorldStream::new(seed, GENERATOR_VERSION, MAX_CACHE_BYTES, MAX_CACHE_CHUNKS)?;
        let mut meshes = Vec::new();
        let mut instances = Vec::new();
        let materials = vec![
            Material {
                color: [0.24, 0.46, 0.22, 1.0],
                roughness: 0.9,
                metallic: 0.0,
                emissive: 0.0,
            },
            Material {
                color: [0.72, 0.35, 0.18, 1.0],
                roughness: 0.65,
                metallic: 0.05,
                emissive: 0.0,
            },
            Material {
                color: [0.18, 0.43, 0.72, 1.0],
                roughness: 0.24,
                metallic: 0.75,
                emissive: 0.0,
            },
            Material {
                color: [0.8, 0.65, 0.23, 1.0],
                roughness: 0.35,
                metallic: 0.4,
                emissive: 0.05,
            },
        ];
        for x in -2..2 {
            for z in -2..2 {
                let mesh = meshes.len();
                let coord = ChunkCoord { x, z };
                stream.load(coord, 1)?;
                meshes.push(stream.mesh(coord).ok_or("Missing loaded chunk")?.clone());
                instances.push(Instance {
                    mesh,
                    material: 0,
                    position: v(0.0, 0.0, 0.0),
                    scale: v(1.0, 1.0, 1.0),
                });
            }
        }
        let cube = meshes.len();
        meshes.push(geometry::generate(&Shape::Cuboid {
            size: v(1.0, 1.0, 1.0),
        })?);
        let sphere = meshes.len();
        meshes.push(geometry::generate(&Shape::Sphere {
            radius: 0.5,
            segments: 24,
            rings: 12,
        })?);
        let cylinder = meshes.len();
        meshes.push(geometry::generate(&Shape::Cylinder {
            radius: 0.5,
            height: 1.0,
            segments: 24,
        })?);
        for x in -3..=3 {
            for z in -3..=3 {
                let px = f64::from(x) * 8.0 + 3.0;
                let pz = f64::from(z) * 8.0 + 3.0;
                let h = sample_height(seed, px, pz)?;
                let height = 3.0 + f64::from((x * x + z * z) % 5);
                instances.push(Instance {
                    mesh: cube,
                    material: 1,
                    position: v(px, h + height / 2.0 - 0.8, pz),
                    scale: v(3.0, height, 3.0),
                });
                if (x + z) % 2 == 0 {
                    instances.push(Instance {
                        mesh: cylinder,
                        material: 2,
                        position: v(px, h + height - 0.3, pz),
                        scale: v(1.7, 1.0, 1.7),
                    });
                }
            }
        }
        for i in 0..20 {
            let x = f64::from(i % 10) * 3.0 - 15.0;
            let z = f64::from(i / 10) * 5.0 - 2.0;
            let h = sample_height(seed, x, z)?;
            instances.push(Instance {
                mesh: sphere,
                material: 3,
                position: v(x, h + 0.6, z),
                scale: v(1.2, 1.2, 1.2),
            });
        }
        Ok(Self {
            meshes,
            materials,
            instances,
        })
    }
    pub fn frame(&self, eye: Vec3, target: Vec3, aspect: f64) -> Result<Frame, String> {
        let m = perspective(eye, target, aspect)?;
        Ok(Frame {
            view_projection: m,
            light_projection: light_matrix(),
            total: self.instances.len(),
            casters: self.instances.clone(),
            instances: self
                .instances
                .iter()
                .copied()
                .filter(|i| visible(self.meshes[i.mesh].bounds, i.position, i.scale, m))
                .collect(),
        })
    }
}
