use agent_contract::Request;
use engine_core::Engine;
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

    /// Invalid JSON or an invalid request shape is returned as a JS error.
    pub fn execute(&mut self, json: &str) -> Result<String, JsValue> {
        let request: Request =
            serde_json::from_str(json).map_err(|err| JsValue::from_str(&err.to_string()))?;
        serde_json::to_string(&self.engine.execute(request))
            .map_err(|err| JsValue::from_str(&err.to_string()))
    }
}
