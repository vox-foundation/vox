//! Compute agentic spoke eval metrics (JSON/XML tool-call validity, known tool names) from model outputs.
use serde_json::Value;
use std::path::Path;

fn is_valid_args_value(v: &Value) -> bool {
    match v {
        Value::Object(_) => true,
        Value::String(s) => serde_json::from_str::<Value>(s.trim())
            .ok()
            .is_some_and(|parsed| parsed.is_object()),
        _ => false,
    }
}

/// Extract the tool name from either a historical execution-log trace (`tool_name`) or a
/// model-turn tool call (`name`, `tool`, `function.name`).
#[must_use]
pub fn extract_tool_name(val: &Value) -> Option<&str> {
    let obj = val.as_object()?;
    if let Some(func) = obj.get("function").and_then(Value::as_object) {
        return func
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
    }
    obj.get("tool_name")
        .or_else(|| obj.get("name"))
        .or_else(|| obj.get("tool"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// Returns true if the JSON value represents a valid tool call:
/// - historical 4-key execution trace (`tool_name`, `arguments`, `result`, `success`),
/// - model-turn JSON tool call (`name` / `tool_name` / `tool` + object `arguments` / `args` / `input`),
/// - OpenAI `{"function": {"name", "arguments"}}`, or
/// - `{"tool_calls": [...]}` wrapper with at least one valid call.
pub fn is_valid_tool_call(val: &Value) -> bool {
    let Some(obj) = val.as_object() else {
        return false;
    };
    if ["tool_name", "arguments", "result", "success"]
        .iter()
        .all(|k| obj.contains_key(*k))
    {
        return true;
    }
    if let Some(calls) = obj.get("tool_calls").and_then(Value::as_array) {
        return !calls.is_empty() && calls.iter().all(is_valid_tool_call);
    }
    if let Some(func) = obj.get("function").and_then(Value::as_object) {
        let has_name = func
            .get("name")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.trim().is_empty());
        let has_args = func
            .get("arguments")
            .or_else(|| func.get("parameters"))
            .or_else(|| func.get("input"))
            .is_some_and(is_valid_args_value);
        return has_name && has_args;
    }
    let has_name = extract_tool_name(val).is_some();
    let has_args = obj
        .get("arguments")
        .or_else(|| obj.get("args"))
        .or_else(|| obj.get("input"))
        .is_some_and(is_valid_args_value);
    has_name && has_args
}

/// Returns true if the tool name is in the known registry or starts with "vox ".
pub fn tool_name_exists(name: &str) -> bool {
    if name.starts_with("vox ") {
        return true;
    }
    let static_registry = vox_mcp_registry::TOOL_REGISTRY
        .iter()
        .any(|entry| entry.name == name);
    let skill_tools = vox_mcp_registry::SKILL_TOOLS.contains(&name);
    let orchestrator_tools = vox_mcp_registry::ORCHESTRATOR_TOOLS.contains(&name);
    static_registry || skill_tools || orchestrator_tools
}

fn extract_json_block(s: &str) -> String {
    if let Some(start) = s.find("```json\n") {
        let content = &s[start + 8..];
        if let Some(end) = content.find("\n```") {
            return content[..end].to_string();
        }
    }
    s.to_string()
}

/// Parse a string or structured JSON response into a tool-call JSON `Value`, supporting:
/// - direct JSON objects/arrays and fenced ```json blocks,
/// - `<tool_call>...</tool_call>` JSON and Qwen3.5 XML `<function=NAME><parameter=K>V</parameter></function>` envelopes,
/// - post-`</think>` scoping (rejecting unclosed `<think>` truncations).
fn parse_agentic_response(resp_val: &Value) -> Option<Value> {
    let Some(s) = resp_val.as_str() else {
        return Some(resp_val.clone());
    };
    if vox_eval::episode::has_unclosed_think(s) {
        return None;
    }
    let region = vox_eval::qwen_reasoning::answer_region(s);
    if region.is_empty() {
        return None;
    }
    let extracted = extract_json_block(region);
    if let Ok(parsed) = serde_json::from_str::<Value>(&extracted) {
        return Some(parsed);
    }
    vox_eval::episode::parse_tool_call(s)
        .map(|tc| serde_json::json!({ "name": tc.name, "arguments": tc.arguments }))
}

/// Compute agentic metrics (tool_call_valid_json_rate, tool_name_exists_rate) for
/// agentic/tool-use samples in `input_jsonl`.
///
/// Returns `Ok(None)` when the corpus contains **no** agent_trace/tool_trace
/// rows (the metric is not applicable — mirrors
/// `eval_rust_metrics::compute_rust_spoke_metrics`'s "not applicable" vs.
/// "0% passed" distinction, so a blocking agentic gate never misreads an
/// absent spoke as a total failure).
pub fn compute_agentic_spoke_metrics(input_jsonl: &Path) -> anyhow::Result<Option<(f64, f64)>> {
    let content = std::fs::read_to_string(input_jsonl)?;
    let mut total_checks = 0;
    let mut valid_json_count = 0;
    let mut known_tool_count = 0;

    for line in content.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let val: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => continue,
        };

        let category = val.get("category").and_then(|c| c.as_str()).unwrap_or("");
        let lane = val.get("lane").and_then(|l| l.as_str()).unwrap_or("");

        let is_agentic = category == "agent_trace"
            || category == "tool_trace"
            || category == "tool_call"
            || lane == "vox_dogfood_agent"
            || lane == "vox_tooling"
            || lane == "vox_harness";

        if !is_agentic {
            continue;
        }

        let response = val.get("response").or_else(|| val.get("output"));
        if let Some(resp_val) = response {
            let parsed_resp = parse_agentic_response(resp_val);

            if let Some(json_val) = parsed_resp {
                if let Some(arr) = json_val
                    .as_array()
                    .or_else(|| json_val.get("tool_calls").and_then(Value::as_array))
                {
                    if arr.is_empty() {
                        total_checks += 1;
                    } else {
                        for step in arr {
                            total_checks += 1;
                            if is_valid_tool_call(step) {
                                valid_json_count += 1;
                                let tool_name = extract_tool_name(step).unwrap_or("");
                                if tool_name_exists(tool_name) {
                                    known_tool_count += 1;
                                }
                            }
                        }
                    }
                } else {
                    total_checks += 1;
                    if is_valid_tool_call(&json_val) {
                        valid_json_count += 1;
                        let tool_name = extract_tool_name(&json_val).unwrap_or("");
                        if tool_name_exists(tool_name) {
                            known_tool_count += 1;
                        }
                    }
                }
            } else {
                // If it fails to parse as JSON or XML tool call but was marked agentic, count as a failure
                total_checks += 1;
            }
        }
    }

    if total_checks == 0 {
        // Not applicable — no agentic rows. Distinct from "0% valid".
        return Ok(None);
    }

    let json_rate = valid_json_count as f64 / total_checks as f64;
    let name_rate = known_tool_count as f64 / total_checks as f64;

    Ok(Some((json_rate, name_rate)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_valid_tool_call() {
        let tc = json!({
            "tool_name": "vox_skill_list",
            "arguments": {},
            "result": "[]",
            "success": true
        });
        assert!(is_valid_tool_call(&tc));

        let model_turn = json!({
            "name": "vox_skill_list",
            "arguments": {}
        });
        assert!(is_valid_tool_call(&model_turn));

        let openai_wrap = json!({
            "function": {
                "name": "vox_skill_list",
                "arguments": "{}"
            }
        });
        assert!(is_valid_tool_call(&openai_wrap));
    }

    #[test]
    fn test_invalid_tool_call() {
        let tc = json!({
            "tool_name": "vox_skill_list"
        });
        assert!(!is_valid_tool_call(&tc));
    }

    #[test]
    fn test_tool_name_exists() {
        assert!(tool_name_exists("vox_skill_list"));
        assert!(tool_name_exists("vox ci affected-crates"));
        assert!(!tool_name_exists("nonexistent_tool"));
    }

    #[test]
    fn compute_agentic_spoke_metrics_none_when_no_agentic_rows() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("train.jsonl");
        std::fs::write(
            &path,
            r#"{"category":"rust_authoring","response":"fn main(){}"}"#,
        )
        .unwrap();
        let result = compute_agentic_spoke_metrics(&path).unwrap();
        assert!(
            result.is_none(),
            "no agent_trace/tool_trace rows must be 'not applicable', not 0.0"
        );
    }

    #[test]
    fn compute_agentic_spoke_metrics_rates_from_agent_rows() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("train.jsonl");
        let lines = [
            // valid JSON tool call, known tool name
            serde_json::json!({
                "category": "agent_trace",
                "response": {"tool_name": "vox_skill_list", "arguments": {}, "result": "[]", "success": true}
            }),
            // valid JSON tool call, unknown tool name
            serde_json::json!({
                "category": "tool_trace",
                "response": {"tool_name": "nonexistent_tool", "arguments": {}, "result": "[]", "success": true}
            }),
            // malformed (missing keys) -> invalid json shape
            serde_json::json!({
                "category": "agent_trace",
                "response": {"tool_name": "vox_skill_list"}
            }),
        ];
        let content = lines
            .iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(&path, content).unwrap();

        let (json_rate, name_rate) = compute_agentic_spoke_metrics(&path).unwrap().unwrap();
        assert!((json_rate - (2.0 / 3.0)).abs() < 1e-9, "got {json_rate}");
        assert!((name_rate - (1.0 / 3.0)).abs() < 1e-9, "got {name_rate}");
    }

    #[test]
    fn compute_agentic_spoke_metrics_recognizes_xml_and_json_tool_call_envelopes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("train.jsonl");
        let lines = [
            // 1. Qwen3.5 XML <tool_call><function=...> with known tool
            serde_json::json!({
                "category": "tool_trace",
                "response": "<tool_call>\n<function=vox_skill_list>\n</function>\n</tool_call>"
            }),
            // 2. JSON inside <tool_call>...</tool_call> after closed <think> with decoy
            serde_json::json!({
                "category": "agent_trace",
                "response": "<think>\nNot nonexistent_tool.\n</think>\n<tool_call>\n{\"name\":\"vox_skill_list\",\"arguments\":{}}\n</tool_call>"
            }),
            // 3. XML <tool_call> with unknown tool name (valid envelope, unknown tool)
            serde_json::json!({
                "lane": "vox_harness",
                "response": "<tool_call>\n<function=nonexistent_tool><parameter=x>1</parameter></function>\n</tool_call>"
            }),
            // 4. Unclosed <think> truncation -> invalid
            serde_json::json!({
                "category": "agent_trace",
                "response": "<think>\nPlanning <tool_call><function=vox_skill_list></function></tool_call>"
            }),
        ];
        let content = lines
            .iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(&path, content).unwrap();

        let (json_rate, name_rate) = compute_agentic_spoke_metrics(&path).unwrap().unwrap();
        assert!((json_rate - 0.75).abs() < 1e-9, "got {json_rate}");
        assert!((name_rate - 0.50).abs() < 1e-9, "got {name_rate}");
    }
}
