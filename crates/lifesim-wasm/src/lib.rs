use lifesim_core::api;
use wasm_bindgen::prelude::*;

fn to_js_err(msg: String) -> JsValue {
    JsValue::from_str(&msg)
}

#[wasm_bindgen]
pub fn list_presets_json() -> String {
    api::presets_catalog_json()
}

#[wasm_bindgen]
pub fn parse_yaml_to_json(yaml_text: &str) -> Result<String, JsValue> {
    api::parse_yaml_to_json(yaml_text).map_err(to_js_err)
}

#[wasm_bindgen]
pub fn scenario_json_to_yaml(scenario_json: &str) -> Result<String, JsValue> {
    api::scenario_json_to_yaml(scenario_json).map_err(to_js_err)
}

#[wasm_bindgen]
pub fn validate_yaml_json(yaml_text: &str) -> String {
    api::validate_yaml_json(yaml_text)
}

#[wasm_bindgen]
pub fn simulate_json(payload_json: &str) -> Result<String, JsValue> {
    api::simulate_api(payload_json).map_err(to_js_err)
}

#[wasm_bindgen]
pub fn monte_carlo_json(payload_json: &str) -> Result<String, JsValue> {
    api::monte_carlo_api(payload_json).map_err(to_js_err)
}

#[wasm_bindgen]
pub fn sensitivity_json(payload_json: &str) -> Result<String, JsValue> {
    api::sensitivity_api(payload_json).map_err(to_js_err)
}

#[wasm_bindgen]
pub fn backtest_json(payload_json: &str) -> Result<String, JsValue> {
    api::backtest_api(payload_json).map_err(to_js_err)
}

#[wasm_bindgen]
pub fn crisis_json(payload_json: &str) -> Result<String, JsValue> {
    api::crisis_api(payload_json).map_err(to_js_err)
}

#[wasm_bindgen]
pub fn compare_json(payload_json: &str) -> Result<String, JsValue> {
    api::compare_api(payload_json).map_err(to_js_err)
}
