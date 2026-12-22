use crate::types::parse_scenario_yaml;
use std::path::Path;

/// Validate raw scenario YAML text and return readable error messages.
pub fn validate_scenario_yaml_str(yaml_text: &str, base_dir: Option<&Path>) -> Vec<String> {
    if yaml_text.trim().is_empty() {
        return vec!["YAML file is empty or null.".to_string()];
    }
    let parsed: Result<serde_yaml_ng::Value, _> = serde_yaml_ng::from_str(yaml_text);
    let parsed_doc = match parsed {
        Ok(v) if v.is_mapping() => v,
        Ok(_) => return vec!["Root document must be a YAML mapping.".to_string()],
        Err(err) => return vec![format!("YAML Syntax Error: {err}")],
    };
    let _ = parsed_doc;
    match parse_scenario_yaml(yaml_text, base_dir, None) {
        Ok(_) => Vec::new(),
        Err(err) => vec![err],
    }
}
