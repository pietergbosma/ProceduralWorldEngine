use agent_contract::Request;
use engine_core::Engine;
use engine_types::{Vec3, WorldSeed};
use serde_json::json;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
#[derive(Default)]
pub struct BrowserEngine {
    engine: Engine,
}

#[wasm_bindgen]
impl BrowserEngine {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn execute(&mut self, json: &str) -> Result<String, JsValue> {
        let request: Request = serde_json::from_str(json).map_err(js_error)?;
        serde_json::to_string(&self.engine.execute(request)).map_err(js_error)
    }
}

fn js_error(error: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&error.to_string())
}

/// Read-only presentation data, separate from the simulation.
#[wasm_bindgen]
pub struct RenderScene {
    scene: render_data::Scene,
    entity_slot: usize,
}

#[wasm_bindgen]
impl RenderScene {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<RenderScene, JsValue> {
        let mut scene = render_data::Scene::demo().map_err(js_error)?;
        let height = world_stream::sample_height(WorldSeed(42), -8.0, 0.0).map_err(js_error)?;
        let entity_slot = scene.add_entity(Vec3 {
            x: -8.0,
            y: height + 5.0,
            z: 0.0,
        });
        Ok(Self { scene, entity_slot })
    }

    pub fn update_entity_snapshot(&mut self, x: f64, y: f64, z: f64) -> Result<(), JsValue> {
        let p = Vec3 { x, y, z };
        if !p.is_finite() {
            return Err(js_error("Invalid snapshot"));
        }
        self.scene.instances[self.entity_slot].position = p;
        Ok(())
    }

    pub fn describe(&self) -> Result<String, JsValue> {
        serde_json::to_string(&json!({"meshCount":self.scene.meshes.len(),
            "materials":self.scene.materials,"instances":self.scene.instances}))
        .map_err(js_error)
    }

    pub fn vertices(&self, index: usize) -> Result<Vec<f32>, JsValue> {
        let mesh = self
            .scene
            .meshes
            .get(index)
            .ok_or_else(|| js_error("Unknown mesh"))?;
        Ok(mesh
            .vertices
            .iter()
            .zip(&mesh.normals)
            .flat_map(|(p, n)| {
                [
                    p.x as f32, p.y as f32, p.z as f32, n.x as f32, n.y as f32, n.z as f32,
                ]
            })
            .collect())
    }

    pub fn indices(&self, index: usize) -> Result<Vec<u32>, JsValue> {
        self.scene
            .meshes
            .get(index)
            .map(|m| m.indices.clone())
            .ok_or_else(|| js_error("Unknown mesh"))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn frame(
        &self,
        ex: f64,
        ey: f64,
        ez: f64,
        tx: f64,
        ty: f64,
        tz: f64,
        aspect: f64,
    ) -> Result<String, JsValue> {
        let frame = self
            .scene
            .frame(
                Vec3 {
                    x: ex,
                    y: ey,
                    z: ez,
                },
                Vec3 {
                    x: tx,
                    y: ty,
                    z: tz,
                },
                aspect,
            )
            .map_err(js_error)?;
        serde_json::to_string(&frame).map_err(js_error)
    }
}

/// Independent demo simulation driver. Rendering consumes its position snapshot.
#[wasm_bindgen]
pub struct DemoSimulation {
    engine: Engine,
    revision: String,
}

fn demo_command(
    engine: &mut Engine,
    revision: &str,
    command: serde_json::Value,
) -> Result<String, JsValue> {
    let request: Request = serde_json::from_value(json!({
        "protocolVersion":1,"requestId":"render-demo","expectedRevision":revision,"command":command
    }))
    .map_err(js_error)?;
    let response = serde_json::to_value(engine.execute(request)).map_err(js_error)?;
    if response["outcome"]["status"] != "ok" {
        return Err(js_error(response));
    }
    Ok(response["revision"].as_str().unwrap_or_default().to_owned())
}

#[wasm_bindgen]
impl DemoSimulation {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<DemoSimulation, JsValue> {
        let mut engine = Engine::default();
        let revision = demo_command(&mut engine, "0", json!({"type":"create_world","seed":"42"}))?;
        let height = world_stream::sample_height(WorldSeed(42), -8.0, 0.0).map_err(js_error)?;
        let revision = demo_command(
            &mut engine,
            &revision,
            json!({
                "type":"spawn_entity","position":{"x":-8,"y":height+5.0,"z":0}
            }),
        )?;
        let revision = demo_command(
            &mut engine,
            &revision,
            json!({
                "type":"set_velocity","entity":{"index":0,"generation":1},"velocity":{"x":1,"y":0,"z":0}
            }),
        )?;
        Ok(Self { engine, revision })
    }
    pub fn position(&self) -> Vec<f64> {
        let p = self.engine.render_positions()[0].1;
        vec![p.x, p.y, p.z]
    }
    pub fn advance(&mut self, ticks: u32) -> Result<(), JsValue> {
        self.revision = demo_command(
            &mut self.engine,
            &self.revision,
            json!({"type":"step","ticks":ticks}),
        )?;
        Ok(())
    }
}
