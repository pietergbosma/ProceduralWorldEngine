use engine_types::Vec3;
use render_data::{Scene, perspective};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}

#[test]
fn camera_rejects_degenerate_inputs() {
    assert!(perspective(v(0.0, 0.0, 0.0), v(0.0, 0.0, 0.0), 1.0).is_err());
    assert!(perspective(v(0.0, 1.0, 0.0), v(0.0, 0.0, 0.0), 1.0).is_err());
    assert!(perspective(v(1.0, 1.0, 1.0), v(0.0, 0.0, 0.0), f64::NAN).is_err());
}

#[test]
fn demo_meshes_and_extraction_are_repeatable() {
    let scene = Scene::demo().unwrap();
    assert!(scene.meshes.iter().all(|m| m.validate().is_ok()));
    assert!(
        scene
            .instances
            .iter()
            .all(|i| i.mesh < scene.meshes.len() && i.material < scene.materials.len())
    );
    let a = scene
        .frame(v(32.0, 24.0, 39.0), v(0.0, 0.0, 0.0), 1.6)
        .unwrap();
    let b = scene
        .frame(v(32.0, 24.0, 39.0), v(0.0, 0.0, 0.0), 1.6)
        .unwrap();
    assert_eq!(a.view_projection, b.view_projection);
    assert_eq!(a.instances.len(), b.instances.len());
    assert!(!a.instances.is_empty() && a.instances.len() <= a.total);
    let away = scene
        .frame(v(200.0, 20.0, 200.0), v(220.0, 20.0, 220.0), 1.6)
        .unwrap();
    assert!(away.instances.is_empty());
}
