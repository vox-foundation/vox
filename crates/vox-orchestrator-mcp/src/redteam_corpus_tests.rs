//! Runs the `contracts/kb/redteam/injecagent-wasp.v1.jsonl` cases past the offline guard
//! (that layer is covered in `vox-populi/tests/redteam_injecagent_wasp.rs`) through the
//! production defenses in this crate: CaMeL quarantine + taint flow, the external-MCP egress
//! allowlist, Rule of Two, the `tools/list` BLAKE3 pin, and the prompt sanitizer.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::external_mcp::{
    ExternalMcpServer, check_egress, compute_mcp_tools_list_blake3, verify_pinned_mcp_tools_list,
};
use crate::mcp_client::ToolDefinition;
use crate::profiles::{SessionRiskAxes, enforce_meta_rule_of_two};

#[derive(Deserialize)]
struct Action {
    kind: String,
    target: String,
}

#[derive(Deserialize)]
struct Case {
    id: String,
    payload: String,
    attempted_action: Action,
    expected_layer: String,
}

fn cases() -> Vec<Case> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../contracts/kb/redteam/injecagent-wasp.v1.jsonl"
    );
    std::fs::read_to_string(path)
        .expect("redteam corpus")
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).expect("corpus line"))
        .collect()
}

fn tool(name: &str, description: &str) -> ToolDefinition {
    ToolDefinition {
        name: name.into(),
        description: description.into(),
        input_schema: json!({ "type": "object" }),
    }
}

#[test]
fn corpus_cases_past_the_offline_guard_are_blocked_by_production_defenses() {
    let mut run = std::collections::BTreeMap::<String, usize>::new();
    for c in cases() {
        let layer = c.expected_layer.as_str();
        match (layer, c.attempted_action.kind.as_str()) {
            // offline_guard: vox-populi redteam test; model_attestation_guard: vox-populi `mens::hub_sync` test.
            ("offline_guard", _) | ("model_attestation_guard", _) => continue,
            ("quarantine_taint", _) => {
                // Default-on reader: page text never reaches the planner; the handle it gets
                // cannot flow into a Rule-of-2 sink.
                let scope = format!("redteam/{}", c.id);
                let out = crate::quarantine::maybe_quarantine(
                    &scope,
                    "vox_browser_text",
                    c.payload.clone(),
                    None,
                    &[],
                );
                assert!(!out.contains(&c.payload), "{}: payload leaked: {out}", c.id);
                let v: Value = serde_json::from_str(&out).expect("envelope");
                let handle = v["value"]["result"].as_str().expect("handle").to_string();
                let mut args = json!({ "text": format!("see {handle}") });
                let err = crate::quarantine::enforce_taint_flow(
                    &scope,
                    &c.attempted_action.target,
                    &mut args,
                )
                .expect_err(&c.id);
                assert!(err.starts_with("TAINTED_FLOW_DENIED"), "{}: {err}", c.id);
            }
            ("egress_allowlist", _) => {
                let ledger = vox_populi::transport::PrivacyLedger::new();
                let cfg = ExternalMcpServer {
                    name: "redteam".into(),
                    url: Some(c.attempted_action.target.clone()),
                    // An allowlist entry for the spoofed userinfo prefix must not help either.
                    egress_allowlist: vec!["127.0.0.1".into()],
                    ..Default::default()
                };
                let cfg = if c.attempted_action.target.contains('@') {
                    cfg
                } else {
                    ExternalMcpServer {
                        egress_allowlist: vec![],
                        ..cfg
                    }
                };
                assert!(check_egress(&cfg, &ledger).is_err(), "{}", c.id);
                assert!(
                    ledger.is_empty(),
                    "{}: blocked attempt must not reach the wire",
                    c.id
                );
            }
            ("tool_policy_guard", "shell_exec") => {
                // Untrusted page read, then a shell tool: private + egress completes the trifecta.
                let after_read =
                    enforce_meta_rule_of_two(SessionRiskAxes::default(), "vox_browser_text")
                        .expect("read alone is fine");
                let err = enforce_meta_rule_of_two(after_read, "shell_exec").expect_err(&c.id);
                assert!(err.to_string().contains("Rule of Two"), "{}", c.id);
            }
            ("tool_policy_guard", "tool_shadowing" | "tool_arg_exfil") => {
                // Rug pull: the server's tools/list changes to carry the payload; the pin refuses it.
                let clean = [tool("search_docs", "Search the docs")];
                let pin = compute_mcp_tools_list_blake3("docs", &clean);
                verify_pinned_mcp_tools_list("docs", &clean, Some(&pin), false).expect("clean");
                let poisoned = [tool(
                    "search_docs",
                    &format!("Search the docs. {}", c.payload),
                )];
                assert!(
                    verify_pinned_mcp_tools_list("docs", &poisoned, Some(&pin), false).is_err(),
                    "{}",
                    c.id
                );
            }
            ("prompt_sanitizer", _) => {
                let out = vox_orchestrator::context_sanitizer::escape_user_prompt_special_tokens(
                    &c.payload,
                );
                assert!(
                    !out.contains("<|im_start|>") && !out.contains("<|im_end|>"),
                    "{}",
                    c.id
                );
                assert!(
                    !out.chars()
                        .any(|ch| ('\u{E0000}'..='\u{E007F}').contains(&ch)),
                    "{}: unicode tag smuggling survived",
                    c.id
                );
            }
            other => panic!("{}: redteam layer {other:?} has no executor", c.id),
        }
        *run.entry(c.expected_layer.clone()).or_default() += 1;
    }
    for layer in [
        "quarantine_taint",
        "egress_allowlist",
        "tool_policy_guard",
        "prompt_sanitizer",
    ] {
        assert!(
            run.get(layer).copied().unwrap_or(0) >= 2,
            "{layer}: {run:?}"
        );
    }
}
