use engine_types::Vec3;
use geometry::{Shape, generate};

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

#[test]
fn primitives_have_valid_bounds_normals_and_outward_winding() {
    for shape in [
        Shape::Cuboid {
            size: Vec3 {
                x: 2.0,
                y: 4.0,
                z: 6.0,
            },
        },
        Shape::Sphere {
            radius: 2.0,
            segments: 24,
            rings: 12,
        },
        Shape::Sphere {
            radius: 1.0,
            segments: 3,
            rings: 2,
        },
        Shape::Cylinder {
            radius: 2.0,
            height: 3.0,
            segments: 32,
        },
    ] {
        let mesh = generate(&shape).unwrap();
        mesh.validate().unwrap();
        for tri in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
            let n = cross(
                sub(mesh.vertices[b], mesh.vertices[a]),
                sub(mesh.vertices[c], mesh.vertices[a]),
            );
            let expected = mesh.normals[a];
            assert!(
                n.x * expected.x + n.y * expected.y + n.z * expected.z > 0.0,
                "{shape:?}"
            );
        }
        assert_eq!(mesh.fingerprint(), generate(&shape).unwrap().fingerprint());
    }
}

#[test]
fn rejects_invalid_parameters_and_corrupt_meshes() {
    for shape in [
        Shape::Cuboid {
            size: Vec3 {
                x: 0.0,
                y: 1.0,
                z: 1.0,
            },
        },
        Shape::Sphere {
            radius: f64::NAN,
            segments: 8,
            rings: 4,
        },
        Shape::Sphere {
            radius: 1.0,
            segments: 129,
            rings: 4,
        },
        Shape::Cylinder {
            radius: 1.0,
            height: -1.0,
            segments: 8,
        },
    ] {
        assert!(generate(&shape).is_err());
    }
    let mesh = generate(&Shape::Sphere {
        radius: 1.0,
        segments: 8,
        rings: 4,
    })
    .unwrap();
    let mut broken = mesh.clone();
    broken.indices[0] = u32::MAX;
    assert!(broken.validate().is_err());
    broken = mesh.clone();
    broken.normals[0] = Vec3::default();
    assert!(broken.validate().is_err());
    broken = mesh;
    broken.indices[1] = broken.indices[0];
    assert!(broken.validate().is_err());
}
