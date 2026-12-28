use engine_types::{EntityId, Vec3};
use physics::{BodyKind, BodySpec, Collider, ContactKind, PhysicsWorld, VehicleInput};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}
fn id(index: u32) -> EntityId {
    EntityId {
        index,
        generation: 1,
    }
}
fn spec(kind: BodyKind, collider: Collider) -> BodySpec {
    BodySpec {
        kind,
        collider,
        mass: 1.0,
        trigger: false,
    }
}
fn flat(_: f64, _: f64) -> Result<f64, String> {
    Ok(0.0)
}

#[test]
fn falling_body_settles_on_heightfield() {
    let mut world = PhysicsWorld::default();
    world.terrain = true;
    world
        .attach(
            id(0),
            spec(BodyKind::Dynamic, Collider::Sphere { radius: 0.5 }),
            v(0.0, 5.0, 0.0),
            v(0.0, 0.0, 0.0),
        )
        .unwrap();
    for _ in 0..180 {
        world.step(|_, _| Ok(2.0)).unwrap();
    }
    let body = world.bodies().next().unwrap();
    assert!((body.position.y - 2.5).abs() < 1e-10);
    assert_eq!(body.velocity.y, 0.0);
    assert!(body.grounded);
}

#[test]
fn dynamic_spheres_collide_and_impulses_respect_mass() {
    let mut world = PhysicsWorld::default();
    let sphere = Collider::Sphere { radius: 0.5 };
    world
        .attach(
            id(0),
            spec(BodyKind::Dynamic, sphere),
            v(-1.0, 0.0, 0.0),
            v(3.0, 0.0, 0.0),
        )
        .unwrap();
    world
        .attach(
            id(1),
            BodySpec {
                mass: 2.0,
                ..spec(BodyKind::Dynamic, sphere)
            },
            v(1.0, 0.0, 0.0),
            v(-3.0, 0.0, 0.0),
        )
        .unwrap();
    let mut collisions = 0;
    for _ in 0..20 {
        collisions += world
            .step(flat)
            .unwrap()
            .iter()
            .filter(|e| e.started && matches!(e.kind, ContactKind::Collision))
            .count();
    }
    assert_eq!(collisions, 1);
    let bodies: Vec<_> = world.bodies().collect();
    assert!(bodies[0].velocity.x < 0.0 && bodies[1].velocity.x < 0.0);
    let velocity = world.impulse(id(1), v(4.0, 0.0, 0.0)).unwrap();
    assert!((velocity.x - 1.0).abs() < 1e-9);
}

#[test]
fn character_walks_on_ground_and_vehicle_steers_accelerates_and_brakes() {
    let mut world = PhysicsWorld::default();
    world.terrain = true;
    world
        .attach(
            id(0),
            spec(
                BodyKind::Character,
                Collider::Capsule {
                    radius: 0.3,
                    half_height: 0.6,
                },
            ),
            v(0.0, 0.9, 0.0),
            v(0.0, 0.0, 0.0),
        )
        .unwrap();
    world.character_input(id(0), v(1.0, 0.0, 0.0)).unwrap();
    world
        .attach(
            id(1),
            spec(
                BodyKind::Vehicle,
                Collider::Box {
                    half_extents: v(0.7, 0.5, 1.0),
                },
            ),
            v(10.0, 0.5, 0.0),
            v(0.0, 0.0, 0.0),
        )
        .unwrap();
    world
        .vehicle_input(
            id(1),
            VehicleInput {
                throttle: 1.0,
                steering: 0.5,
                brake: 0.0,
            },
        )
        .unwrap();
    for _ in 0..60 {
        world.step(flat).unwrap();
    }
    let bodies: Vec<_> = world.bodies().collect();
    assert!(bodies[0].position.x > 4.9 && bodies[0].grounded);
    assert!(bodies[1].velocity.z > 1.0 && bodies[1].yaw > 0.0);
    let speed = bodies[1].velocity.z;
    world
        .vehicle_input(
            id(1),
            VehicleInput {
                throttle: 0.0,
                steering: 0.0,
                brake: 1.0,
            },
        )
        .unwrap();
    for _ in 0..60 {
        world.step(flat).unwrap();
    }
    assert!(world.bodies().nth(1).unwrap().velocity.z < speed);
}

#[test]
fn raycasts_overlaps_and_trigger_transitions() {
    let mut world = PhysicsWorld::default();
    let sensor = BodySpec {
        trigger: true,
        ..spec(
            BodyKind::Static,
            Collider::Box {
                half_extents: v(0.5, 1.0, 1.0),
            },
        )
    };
    world
        .attach(id(0), sensor, v(0.0, 0.0, 0.0), v(0.0, 0.0, 0.0))
        .unwrap();
    world
        .attach(
            id(1),
            spec(BodyKind::Dynamic, Collider::Sphere { radius: 0.2 }),
            v(-2.0, 0.0, 0.0),
            v(5.0, 0.0, 0.0),
        )
        .unwrap();
    let hit = world
        .raycast(v(-4.0, 0.0, 0.0), v(1.0, 0.0, 0.0), 10.0)
        .unwrap()
        .unwrap();
    assert_eq!(hit.entity, id(1));
    assert_eq!(
        world
            .overlap(Collider::Sphere { radius: 0.1 }, v(0.0, 0.0, 0.0))
            .unwrap(),
        vec![id(0)]
    );
    let mut starts = 0;
    let mut ends = 0;
    for _ in 0..60 {
        for event in world.step(flat).unwrap() {
            assert!(matches!(event.kind, ContactKind::Trigger));
            if event.started {
                starts += 1;
            } else {
                ends += 1;
            }
        }
    }
    assert_eq!((starts, ends), (1, 1));
    assert!(world.bodies().nth(1).unwrap().velocity.x > 4.9);
    assert!(
        world
            .raycast(v(0.0, 0.0, 0.0), v(0.0, 0.0, 0.0), 1.0)
            .is_err()
    );
}

#[test]
fn dense_pairs_and_failed_height_are_transactional() {
    let mut world = PhysicsWorld::default();
    for i in 0..130 {
        world
            .attach(
                id(i),
                spec(BodyKind::Dynamic, Collider::Sphere { radius: 1.0 }),
                v(0.0, 0.0, 0.0),
                v(0.0, 0.0, 0.0),
            )
            .unwrap();
    }
    assert!(world.step(flat).is_err());
    assert!(world.bodies().all(|b| b.position == Vec3::default()));
    let mut terrain = PhysicsWorld::default();
    terrain.terrain = true;
    terrain
        .attach(
            id(0),
            spec(BodyKind::Dynamic, Collider::Sphere { radius: 1.0 }),
            v(0.0, 5.0, 0.0),
            Vec3::default(),
        )
        .unwrap();
    assert!(terrain.step(|_, _| Err("sample failed".into())).is_err());
    assert_eq!(terrain.bodies().next().unwrap().position.y, 5.0);
}
