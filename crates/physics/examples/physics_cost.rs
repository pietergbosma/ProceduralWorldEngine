use engine_types::{EntityId, Vec3};
use physics::{BodyKind, BodySpec, Collider, PhysicsWorld};
use std::{hint::black_box, time::Instant};

fn main() {
    let spec = BodySpec {
        kind: BodyKind::Dynamic,
        collider: Collider::Sphere { radius: 0.4 },
        mass: 1.0,
        trigger: false,
    };
    for count in [16u32, 64, 128, 256, 512] {
        let mut initial = PhysicsWorld::default();
        for i in 0..count {
            initial
                .attach(
                    EntityId {
                        index: i,
                        generation: 1,
                    },
                    spec,
                    Vec3 {
                        x: f64::from(i % 16) * 4.0,
                        y: 10.0,
                        z: f64::from(i / 16) * 4.0,
                    },
                    Vec3::default(),
                )
                .unwrap();
        }
        let mut samples = Vec::new();
        for _ in 0..3 {
            let mut world = initial.clone();
            let start = Instant::now();
            for _ in 0..120 {
                black_box(world.step(|_, _| Ok(0.0)).unwrap());
            }
            samples.push(start.elapsed().as_secs_f64() * 1000.0 / 120.0);
            black_box(world);
        }
        samples.sort_by(f64::total_cmp);
        println!(
            "{count} bodies: {:.4} ms/tick (median of 3 x 120 ticks)",
            samples[1]
        );
    }
}
