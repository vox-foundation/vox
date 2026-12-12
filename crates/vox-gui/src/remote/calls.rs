//! Daemon-backed calls used by migrated `db`-class commands. Local mode reaches the daemon over
//! its TCP RPC (`orch.tool_call`, `orch.api_v2_get`); remote mode over the HTTP gateway
//! (`/v1/ws` `call_tool`, `/api/v2/*`). Both hit the same server handlers.

use serde::de::DeserializeOwned;
use serde_json::Value;
use vox_foundation::protocol::orch_daemon_method;
use vox_orchestrator::orch_daemon::OrchDaemonClient;

use super::backend::Backend;
use super::error::AxisError;
use crate::commands::daemon::PersistentDaemon;

pub trait BackendCalls: Send + Sync {
    fn call_tool(
        &self,
        tool: &str,
        args: Value,
    ) -> impl std::future::Future<Output = Result<Value, String>> + Send;
    fn api_v2_get(
        &self,
        path_and_query: &str,
    ) -> impl std::future::Future<Output = Result<Value, String>> + Send;
}

async fn daemon_client(daemon: &PersistentDaemon) -> Result<OrchDaemonClient, String> {
    let addr = daemon.ensure().await?;
    Ok(match daemon.token().await {
        Some(token) => OrchDaemonClient::with_token(addr, token),
        None => OrchDaemonClient::new(addr),
    })
}

/// Client read deadline for one tool call: `vox_chat_message` gets the longer
/// `CHAT_MESSAGE_CLIENT_DEADLINE` (a Deep turn's server-side budget exceeds the generic
/// `ORCH_CLIENT_READ_DEADLINE`), `vox_consensus_run` gets a 120-second multi-leg synthesis
/// budget, and every other tool gets the generic one. Used in both modes.
pub fn deadline_for_tool(tool: &str) -> std::time::Duration {
    match tool {
        "vox_chat_message" => vox_orchestrator_mcp::dispatch_timeout::CHAT_MESSAGE_CLIENT_DEADLINE,
        "vox_consensus_run" => std::time::Duration::from_secs(120),
        // A prediction is only useful while it is fresh: the engine's own budget is shorter.
        "vox_predict_complete" => std::time::Duration::from_secs(8),
        _ => vox_orchestrator::orch_daemon::ORCH_CLIENT_READ_DEADLINE,
    }
}

/// Only idempotent session read tools may automatically retry after daemon invalidation;
/// mutating session tools (`vox_chat_session_append`, etc.) must never double-execute on timeout.
#[must_use]
pub fn is_idempotent_retryable_tool(tool: &str) -> bool {
    matches!(
        tool,
        "vox_chat_session_list" | "vox_chat_session_get" | "vox_chat_session_history"
    )
}

impl BackendCalls for Backend {
    async fn call_tool(&self, tool: &str, args: Value) -> Result<Value, String> {
        match self {
            Backend::Local(daemon) => {
                let client = daemon_client(daemon).await?;
                let res = {
                    let _in_flight = daemon.in_flight_guard();
                    client
                        .call_with_deadline(
                            orch_daemon_method::TOOL_CALL,
                            serde_json::json!({ "name": tool, "args": args.clone() }),
                            deadline_for_tool(tool),
                        )
                        .await
                };
                match res {
                    Ok(v) => Ok(v),
                    Err(first_err) => {
                        daemon.invalidate().await;
                        if is_idempotent_retryable_tool(tool)
                            && let Ok(retry_client) = daemon_client(daemon).await
                        {
                            let _in_flight = daemon.in_flight_guard();
                            if let Ok(v) = retry_client
                                .call_with_deadline(
                                    orch_daemon_method::TOOL_CALL,
                                    serde_json::json!({ "name": tool, "args": args }),
                                    deadline_for_tool(tool),
                                )
                                .await
                            {
                                return Ok(v);
                            }
                        }
                        Err(format!("{tool}: {first_err}"))
                    }
                }
            }
            Backend::Remote(gw) => gw
                .call_daemon_method(
                    orch_daemon_method::TOOL_CALL,
                    serde_json::json!({ "name": tool, "args": args }),
                    deadline_for_tool(tool),
                )
                .await
                .map_err(String::from),
        }
    }

    async fn api_v2_get(&self, path_and_query: &str) -> Result<Value, String> {
        match self {
            Backend::Local(daemon) => {
                let client = daemon_client(daemon).await?;
                match client
                    .call(
                        orch_daemon_method::API_V2_GET,
                        serde_json::json!({ "path": path_and_query }),
                    )
                    .await
                {
                    Ok(v) => Ok(v),
                    Err(first_err) => {
                        daemon.invalidate().await;
                        if let Ok(retry_client) = daemon_client(daemon).await
                            && let Ok(v) = retry_client
                                .call(
                                    orch_daemon_method::API_V2_GET,
                                    serde_json::json!({ "path": path_and_query }),
                                )
                                .await
                        {
                            return Ok(v);
                        }
                        Err(format!("GET /api/v2{path_and_query}: {first_err}"))
                    }
                }
            }
            // Plan 06's `api_get` already unwraps the `{v,data|error}` envelope; re-wrap so
            // `api_data` sees one shape in both modes. Server-side errors stay `Ok(error envelope)`,
            // transport errors (unreachable, unauthorized, ...) stay `Err`, as in local mode.
            Backend::Remote(gw) => match gw.api_get(&format!("/api/v2{path_and_query}")).await {
                Ok(data) => Ok(serde_json::json!({ "v": 1, "data": data })),
                Err(AxisError::Remote { code, message }) => {
                    Ok(serde_json::json!({ "v": 1, "error": { "code": code, "message": message } }))
                }
                Err(e) => Err(String::from(e)),
            },
        }
    }
}

/// Unwrap a `ToolResult` envelope (`{success,data,error,meta}`) or a profile denial
/// (`{"error":{"code","message"}}`, 00-contracts §Wire shapes) into `T`.
pub fn tool_data<T: DeserializeOwned>(tool: &str, envelope: Value) -> Result<T, String> {
    if let Some(obj) = envelope.get("error").and_then(Value::as_object) {
        let code = obj.get("code").and_then(Value::as_str).unwrap_or("error");
        let msg = obj.get("message").and_then(Value::as_str).unwrap_or("");
        return Err(format!("{code}: {msg}"));
    }
    if envelope.get("success") == Some(&Value::Bool(true)) {
        let data = envelope.get("data").cloned().unwrap_or(Value::Null);
        return serde_json::from_value(data).map_err(|e| format!("{tool}: bad payload: {e}"));
    }
    let msg = envelope
        .get("error")
        .and_then(Value::as_str)
        .unwrap_or("tool failed");
    Err(format!("{tool}: {msg}"))
}

/// Unwrap the dashboard envelope (`{"v":1,"data":..}` / `{"v":1,"error":{code,message}}`).
pub fn api_data<T: DeserializeOwned>(envelope: Value) -> Result<T, String> {
    if let Some(err) = envelope.get("error") {
        let code = err.get("code").and_then(Value::as_str).unwrap_or("error");
        let msg = err.get("message").and_then(Value::as_str).unwrap_or("");
        return Err(format!("{code}: {msg}"));
    }
    let data = envelope.get("data").cloned().unwrap_or(Value::Null);
    serde_json::from_value(data).map_err(|e| format!("bad /api/v2 payload: {e}"))
}

/// One path segment or query value with RFC 3986 unreserved characters kept and everything else
/// percent-encoded.
pub fn encode_component(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// `path?k=v&..` with each value passed through [`encode_component`]; `None` values are skipped.
pub fn path_with_query(path: &str, pairs: &[(&str, Option<String>)]) -> String {
    let q: Vec<String> = pairs
        .iter()
        .filter_map(|(k, v)| v.as_ref().map(|v| format!("{k}={}", encode_component(v))))
        .collect();
    if q.is_empty() {
        path.to_string()
    } else {
        format!("{path}?{}", q.join("&"))
    }
}

#[cfg(test)]
pub(crate) mod fake {
    use std::collections::{HashMap, VecDeque};
    use std::sync::Mutex;

    use serde_json::Value;

    use super::BackendCalls;

    /// Records every call and answers from canned FIFO response queues keyed `tool:<name>` / `get:<path>`.
    #[derive(Default)]
    pub struct FakeBackend {
        responses: Mutex<HashMap<String, VecDeque<Result<Value, String>>>>,
        calls: Mutex<Vec<(String, Value)>>,
    }

    impl FakeBackend {
        pub fn new() -> Self {
            Self::default()
        }
        pub fn on_tool(self, tool: &str, resp: Result<Value, String>) -> Self {
            self.responses
                .lock()
                .unwrap()
                .entry(format!("tool:{tool}"))
                .or_default()
                .push_back(resp);
            self
        }
        pub fn on_get(self, path: &str, resp: Result<Value, String>) -> Self {
            self.responses
                .lock()
                .unwrap()
                .entry(format!("get:{path}"))
                .or_default()
                .push_back(resp);
            self
        }
        pub fn calls(&self) -> Vec<(String, Value)> {
            self.calls.lock().unwrap().clone()
        }
        fn answer(&self, key: String, args: Value) -> Result<Value, String> {
            self.calls.lock().unwrap().push((key.clone(), args));
            let mut map = self.responses.lock().unwrap();
            let Some(queue) = map.get_mut(&key) else {
                return Err(format!("FakeBackend: no response for {key}"));
            };
            if queue.len() > 1 {
                queue.pop_front().unwrap()
            } else {
                queue
                    .front()
                    .cloned()
                    .unwrap_or_else(|| Err(format!("FakeBackend: no response for {key}")))
            }
        }
    }

    impl BackendCalls for FakeBackend {
        async fn call_tool(&self, tool: &str, args: Value) -> Result<Value, String> {
            self.answer(format!("tool:{tool}"), args)
        }
        async fn api_v2_get(&self, path_and_query: &str) -> Result<Value, String> {
            self.answer(format!("get:{path_and_query}"), Value::Null)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn tool_data_unwraps_success_envelope_including_null() {
        let v: String = tool_data("t", json!({"success": true, "data": "x"})).unwrap();
        assert_eq!(v, "x");
        let none: Option<String> = tool_data("t", json!({"success": true, "data": null})).unwrap();
        assert_eq!(none, None);
    }

    #[test]
    fn tool_data_surfaces_tool_error_and_profile_denial() {
        let e = tool_data::<String>("t", json!({"success": false, "error": "boom"})).unwrap_err();
        assert_eq!(e, "t: boom");
        let denial =
            json!({"error": {"code": "tool_not_in_profile", "message": "tool t is not served"}});
        assert_eq!(
            tool_data::<String>("t", denial).unwrap_err(),
            "tool_not_in_profile: tool t is not served"
        );
    }

    #[test]
    fn api_data_unwraps_dashboard_envelope() {
        let v: Vec<u8> = api_data(json!({"v": 1, "data": [1, 2]})).unwrap();
        assert_eq!(v, vec![1, 2]);
        let e =
            api_data::<Vec<u8>>(json!({"v": 1, "error": {"code": "db_error", "message": "down"}}))
                .unwrap_err();
        assert_eq!(e, "db_error: down");
    }

    #[test]
    fn encode_component_escapes_path_separators() {
        assert_eq!(encode_component("a/b?c"), "a%2Fb%3Fc");
        assert_eq!(encode_component("uuid-1.2_~"), "uuid-1.2_~");
    }

    #[test]
    fn deadline_for_tool_gives_chat_the_longer_deadline() {
        assert_eq!(
            deadline_for_tool("vox_chat_message"),
            vox_orchestrator_mcp::dispatch_timeout::CHAT_MESSAGE_CLIENT_DEADLINE
        );
    }

    #[test]
    fn deadline_for_tool_gives_consensus_run_120_seconds() {
        assert_eq!(
            deadline_for_tool("vox_consensus_run"),
            std::time::Duration::from_secs(120)
        );
    }

    #[test]
    fn predict_complete_gets_a_short_deadline_and_is_never_auto_retried() {
        let d = deadline_for_tool("vox_predict_complete");
        assert_eq!(d, std::time::Duration::from_secs(8));
        assert!(d < vox_orchestrator::orch_daemon::ORCH_CLIENT_READ_DEADLINE);
        assert!(!is_idempotent_retryable_tool("vox_predict_complete"));
        // The other arms are unchanged.
        assert_eq!(
            deadline_for_tool("vox_chat_message"),
            vox_orchestrator_mcp::dispatch_timeout::CHAT_MESSAGE_CLIENT_DEADLINE
        );
        assert_eq!(
            deadline_for_tool("vox_consensus_run"),
            std::time::Duration::from_secs(120)
        );
        assert_eq!(
            deadline_for_tool("vox_predict_status"),
            vox_orchestrator::orch_daemon::ORCH_CLIENT_READ_DEADLINE
        );
    }

    #[test]
    fn deadline_for_tool_gives_everything_else_the_generic_deadline() {
        for tool in ["vox_read_file", "vox_plan", "vox_chat_session_append"] {
            assert_eq!(
                deadline_for_tool(tool),
                vox_orchestrator::orch_daemon::ORCH_CLIENT_READ_DEADLINE
            );
        }
    }

    #[test]
    fn path_with_query_encodes_and_skips_none() {
        let p = path_with_query(
            "/x",
            &[
                ("a", Some("b c&d".into())),
                ("n", None),
                ("k", Some("1".into())),
            ],
        );
        assert_eq!(p, "/x?a=b%20c%26d&k=1");
        assert_eq!(path_with_query("/x", &[("n", None)]), "/x");
    }

    #[tokio::test]
    async fn fake_backend_dequeues_fifo_responses_and_retains_last_entry() {
        let fb = fake::FakeBackend::new()
            .on_tool("vox_chat_message", Ok(json!({"arm": "first"})))
            .on_tool("vox_chat_message", Ok(json!({"arm": "second"})));
        let r1 = fb.call_tool("vox_chat_message", json!({})).await.unwrap();
        let r2 = fb.call_tool("vox_chat_message", json!({})).await.unwrap();
        let r3 = fb.call_tool("vox_chat_message", json!({})).await.unwrap();
        assert_eq!(r1["arm"], "first");
        assert_eq!(r2["arm"], "second");
        assert_eq!(r3["arm"], "second");
    }

    #[test]
    fn retry_gate_allows_only_idempotent_session_read_tools() {
        for read_tool in [
            "vox_chat_session_list",
            "vox_chat_session_get",
            "vox_chat_session_history",
        ] {
            assert!(
                is_idempotent_retryable_tool(read_tool),
                "{read_tool} should be retryable"
            );
        }
        for mutating_tool in [
            "vox_chat_session_append",
            "vox_chat_session_create",
            "vox_chat_session_delete",
            "vox_chat_session_rename",
            "vox_chat_message",
        ] {
            assert!(
                !is_idempotent_retryable_tool(mutating_tool),
                "{mutating_tool} must never auto-retry"
            );
        }
    }
}
