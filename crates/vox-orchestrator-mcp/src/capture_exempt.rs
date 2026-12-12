//! Persistence exemption for the prediction tools (664-04).
//!
//! `vox_predict_*` calls carry the user's drafted text and the last assistant turn, and
//! `agent_operations` capture, the Ludus tool-call event and the agent-loop trace are on by
//! default and store ordinary prose. These helpers are the one place a persistence site asks
//! "may this tool's payload be stored?"; the answer for the three tools below is no.

use serde_json::{Value, json};

/// Tools whose arguments and results are never persisted by a generic capture path.
pub const CAPTURE_EXEMPT_TOOLS: [&str; 3] = [
    "vox_predict_complete",
    "vox_predict_status",
    "vox_predict_feedback",
];

/// Exact match on the canonical tool name (a wire alias is resolved first).
#[must_use]
pub fn is_exempt(name: &str) -> bool {
    CAPTURE_EXEMPT_TOOLS.contains(&crate::tool_aliases::canonical_tool_name(name))
}

/// Args for the Ludus tool-call event: nothing for an exempt tool, the gamify policy otherwise.
#[must_use]
pub fn mcp_args_for_storage(name: &str, args: &Value) -> Value {
    if is_exempt(name) {
        Value::Null
    } else {
        vox_gamify::mcp_privacy::prepare_mcp_tool_args_for_storage(args)
    }
}

/// Payload for an agent-loop trace event: a fixed marker for an exempt tool, the input otherwise.
#[must_use]
pub fn trace_value(name: &str, value: &Value) -> Value {
    if is_exempt(name) {
        json!({ "private_to_prediction": true })
    } else {
        value.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exactly_the_three_prediction_tools_are_exempt() {
        assert_eq!(CAPTURE_EXEMPT_TOOLS.len(), 3);
        for n in CAPTURE_EXEMPT_TOOLS {
            assert!(is_exempt(n), "{n}");
        }
        for n in [
            "vox_predict",
            "vox_predict_completeX",
            "xvox_predict_complete",
            "vox_ghost_text",
            "",
        ] {
            assert!(!is_exempt(n), "{n:?} must not be exempt");
        }
    }

    #[test]
    fn storage_args_are_null_for_exempt_and_policy_for_the_rest() {
        let args = json!({"draft": "typed words", "n": 1});
        assert_eq!(
            mcp_args_for_storage("vox_predict_complete", &args),
            Value::Null
        );
        assert_eq!(
            mcp_args_for_storage("vox_git_status", &args),
            vox_gamify::mcp_privacy::prepare_mcp_tool_args_for_storage(&args)
        );
    }

    #[test]
    fn trace_value_is_a_fixed_marker_for_exempt_and_the_input_otherwise() {
        let v = json!({"draft": "typed words"});
        let marker = trace_value("vox_predict_feedback", &v);
        assert!(!marker.to_string().contains("typed words"));
        assert_eq!(trace_value("vox_git_status", &v), v);
    }
}
