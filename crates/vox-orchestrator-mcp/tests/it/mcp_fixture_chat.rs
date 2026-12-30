//! PROOF-01: fixture MCP servers that record every JSON-RPC message they receive, over stdio (the
//! `vox-mcp-fixture-server` binary) and over HTTP.
//!
//! The chat-turn tests go through `chat_message`, the production chat entry point, with a scripted
//! model; the server's own record of JSON-RPC methods is the evidence.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use rmcp::model::CallToolRequestParams;
use rmcp::service::RunningService;
use rmcp::transport::{StreamableHttpClientTransport, TokioChildProcess};
use rmcp::{RoleClient, ServiceExt};
use serde_json::{Value, json};
use serial_test::serial;
use tokio::sync::Mutex;
use vox_orchestrator::models::spec::PricingSource;
use vox_orchestrator::models::{ModelCapabilities, ModelSpec, ProviderType};
use vox_orchestrator::{
    AffinityGroupRegistry, Orchestrator, OrchestratorConfig, SessionConfig, SessionManager,
};
use vox_orchestrator_mcp::ServerState;
use vox_orchestrator_mcp::chat_tools::{ChatMessageParams, chat_message};
use vox_repository::{RepoCapabilities, RepositoryContext};
use wiremock::matchers::{any, body_partial_json, method};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

#[path = "../fixtures/mcp_fixture_replies.rs"]
mod mcp_fixture_replies;
use mcp_fixture_replies::fixture_reply;

/// All a chat turn sends to a configured server today: discovery, and no `tools/call`.
/// Phase 754 (MCP-01) replaces this.
const DISCOVERY_ONLY: [&str; 3] = ["initialize", "notifications/initialized", "tools/list"];

const MODEL_ID: &str = "mcp-fixture-model";

/// Every message the stdio fixture logged, in arrival order.
fn stdio_received(log: &Path) -> Vec<Value> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str(line).expect("JSON-RPC line"))
        .collect()
}

fn methods(messages: &[Value]) -> Vec<&str> {
    messages
        .iter()
        .map(|m| m["method"].as_str().unwrap_or("<response>"))
        .collect()
}

/// The HTTP fixture: JSON replies, 202 for a notification, and 405 for anything but a POST, which
/// tells the client there is no event stream.
struct HttpFixture;

impl Respond for HttpFixture {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        if request.method.as_str() != "POST" {
            return ResponseTemplate::new(405);
        }
        let message = serde_json::from_slice(&request.body).expect("JSON-RPC body");
        match fixture_reply(&message) {
            Some(reply) => ResponseTemplate::new(200).set_body_json(reply),
            None => ResponseTemplate::new(202),
        }
    }
}

async fn start_http_fixture() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(HttpFixture)
        .mount(&server)
        .await;
    server
}

/// Every message POSTed to the HTTP fixture, in arrival order.
async fn http_received(server: &MockServer) -> Vec<Value> {
    server
        .received_requests()
        .await
        .expect("request recording is on")
        .iter()
        .filter(|r| r.method.as_str() == "POST")
        .map(|r| serde_json::from_slice(&r.body).expect("JSON-RPC body"))
        .collect()
}

/// Calls `echo` on a connected fixture and returns what the client received.
async fn call_echo(mut client: RunningService<RoleClient, ()>) -> Value {
    let arguments = json!({"text": "ping"}).as_object().cloned();
    let result = client
        .peer()
        .call_tool(
            CallToolRequestParams::new("echo").with_arguments(arguments.expect("JSON object")),
        )
        .await
        .expect("tools/call");
    client.close().await.expect("close");
    serde_json::to_value(result).expect("tool result")
}

fn assert_recorded_echo(received: &[Value]) {
    assert_eq!(
        methods(received),
        ["initialize", "notifications/initialized", "tools/call"]
    );
    assert_eq!(received[2]["params"]["name"], "echo");
    assert_eq!(received[2]["params"]["arguments"], json!({"text": "ping"}));
}

/// Without this, "no `tools/call` was received" could mean the recorder is broken.
#[tokio::test]
async fn mcp_fixture_recorder_sees_tools_call() {
    let dir = tempfile::tempdir().expect("log dir");
    let log = dir.path().join("received.jsonl");
    let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_vox-mcp-fixture-server"));
    command.arg("--log").arg(&log);
    let stdio = TokioChildProcess::new(command).expect("spawn the stdio fixture");
    let result = call_echo(().serve(stdio).await.expect("initialize over stdio")).await;
    assert_eq!(result["content"][0]["text"], "ping");
    assert_recorded_echo(&stdio_received(&log));

    let server = start_http_fixture().await;
    let http = StreamableHttpClientTransport::from_uri(format!("{}/mcp", server.uri()));
    let result = call_echo(().serve(http).await.expect("initialize over HTTP")).await;
    assert_eq!(result["content"][0]["text"], "ping");
    assert_recorded_echo(&http_received(&server).await);
}

struct ScriptedTurn {
    /// The tool result the model was given in its second request.
    tool_result: Value,
}

/// Restores the environment on drop, so a failed assertion does not leak it into other tests.
struct EnvGuard(Vec<(&'static str, Option<std::ffi::OsString>)>);

impl EnvGuard {
    fn set(vars: &[(&'static str, &str)]) -> Self {
        let previous = vars
            .iter()
            .map(|(k, _)| (*k, std::env::var_os(k)))
            .collect();
        for (key, value) in vars {
            // SAFETY: every test that touches the environment here is `#[serial]`.
            unsafe { std::env::set_var(key, value) };
        }
        vox_config::snapshot::bump(&["OPENROUTER_BASE_URL"]);
        Self(previous)
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        for (key, value) in &self.0 {
            // SAFETY: as in `EnvGuard::set`.
            unsafe {
                match value {
                    Some(v) => std::env::set_var(key, v),
                    None => std::env::remove_var(key),
                }
            }
        }
        vox_config::snapshot::bump(&["OPENROUTER_BASE_URL"]);
    }
}

fn test_state(root: &Path) -> ServerState {
    let cfg = OrchestratorConfig::for_testing();
    let session_cfg = SessionConfig {
        persist: false,
        sessions_dir: root.join("sessions"),
        ..SessionConfig::default()
    };
    let repository = RepositoryContext {
        root: root.to_path_buf(),
        git_root: None,
        repository_id: "mcp-fixture-test".into(),
        origin_url: None,
        capabilities: RepoCapabilities {
            vox_project: false,
            cargo_workspace: false,
            cargo_package: false,
            node_workspace: false,
            python_project: false,
            go_module: false,
            git: false,
        },
        has_vox_agents_dir: false,
        vox_toml: None,
    };
    let orchestrator = Orchestrator::with_groups(cfg.clone(), AffinityGroupRegistry::new(vec![]));
    ServerState::hermetic_stub(
        cfg,
        repository,
        Arc::new(orchestrator),
        Arc::new(Mutex::new(
            SessionManager::new(session_cfg).expect("session manager"),
        )),
        vox_skills::new_registry_arc(),
    )
}

fn model_spec() -> ModelSpec {
    ModelSpec {
        id: MODEL_ID.to_string(),
        canonical_slug: MODEL_ID.to_string(),
        provider: "test".to_string(),
        provider_type: ProviderType::OpenRouter,
        max_tokens: 8192,
        cost_per_1k: 0.0,
        cost_per_1k_input: 0.0,
        cost_per_1k_output: 0.0,
        observed_cost_per_1k: None,
        cache_creation_cost_per_1k: 0.0,
        cache_read_cost_per_1k: 0.0,
        supports_prompt_caching: false,
        pricing_source: PricingSource::Bootstrap,
        is_free: false,
        strengths: Vec::new(),
        capabilities: ModelCapabilities::default(),
        supported_parameters: Vec::new(),
    }
}

/// One server-sent-events completion. Chat streams its model calls, so a plain JSON body would be
/// read as an empty stream and requested a second time.
fn completion(delta: Value) -> ResponseTemplate {
    let chunk = json!({"choices": [{"delta": delta}]});
    ResponseTemplate::new(200).set_body_raw(
        format!("data: {chunk}\n\ndata: [DONE]\n\n"),
        "text/event-stream",
    )
}

/// Runs one chat turn in which the model first calls `first_tool`, then answers in plain text.
async fn run_scripted_turn(servers_json: &Value, first_tool: &str) -> ScriptedTurn {
    let model = MockServer::start().await;
    // Matched on the model id: a background request with another model id hits the same server.
    let for_model = || body_partial_json(json!({"model": MODEL_ID}));
    Mock::given(method("POST"))
        .and(for_model())
        .respond_with(completion(json!({"tool_calls": [{
            "index": 0,
            "id": "call_1",
            "type": "function",
            "function": {"name": first_tool, "arguments": "{}"},
        }]})))
        .up_to_n_times(1)
        .mount(&model)
        .await;
    Mock::given(method("POST"))
        .and(for_model())
        .respond_with(completion(json!({"content": "scripted turn complete"})))
        .mount(&model)
        .await;

    let _env = EnvGuard::set(&[
        ("OPENROUTER_BASE_URL", &model.uri()),
        ("OPENROUTER_API_KEY", "test-key"),
        ("VOX_EXTERNAL_MCP_SERVERS", &servers_json.to_string()),
    ]);
    // Not ".": repo tools walk up to the workspace root and would index the whole tree.
    let root = tempfile::tempdir().expect("temp repository root");
    let state = test_state(root.path());
    state
        .orchestrator
        .models_handle()
        .write()
        .expect("models registry lock")
        .register(model_spec());
    *state.mcp_chat_model_override.write() = Some(MODEL_ID.to_string());

    let params: ChatMessageParams =
        serde_json::from_value(json!({"prompt": "which MCP servers are connected?"}))
            .expect("chat message params");
    let reply = tokio::time::timeout(Duration::from_secs(60), chat_message(&state, params))
        .await
        .expect("chat turn did not finish in 60 seconds");
    assert!(
        reply.contains("scripted turn complete"),
        "the turn must end with the scripted answer: {reply}"
    );

    let requests: Vec<Value> = model
        .received_requests()
        .await
        .expect("request recording is on")
        .iter()
        .filter_map(|r| serde_json::from_slice::<Value>(&r.body).ok())
        .filter(|body| body["model"] == MODEL_ID)
        .collect();
    let tool_message = requests
        .get(1)
        .and_then(|body| body["messages"].as_array())
        .and_then(|messages| messages.iter().find(|m| m["role"] == "tool"))
        .unwrap_or_else(|| panic!("no tool result in a second model request: {requests:?}"));
    let content = tool_message["content"].as_str().expect("tool content");
    ScriptedTurn {
        tool_result: serde_json::from_str(content)
            .unwrap_or_else(|e| panic!("tool result is not JSON ({e}): {content}")),
    }
}

fn stdio_server(name: &str, log: &Path) -> Value {
    json!({
        "name": name,
        "command": env!("CARGO_BIN_EXE_vox-mcp-fixture-server"),
        "args": ["--log", log],
        "allow_unpinned": true,
    })
}

fn http_server(name: &str, url: &str) -> Value {
    json!({"name": name, "url": url, "allow_unpinned": true})
}

/// The tool result lists exactly this server, with its one tool.
fn assert_lists_only(tool_result: &Value, server: &str) {
    let mcps = tool_result["data"]["mcps"]
        .as_array()
        .unwrap_or_else(|| panic!("no server list: {tool_result}"));
    assert_eq!(mcps.len(), 1, "{tool_result}");
    assert!(
        mcps[0]["mcp_name"]
            .as_str()
            .is_some_and(|n| n.ends_with(server)),
        "{tool_result}"
    );
    assert_eq!(mcps[0]["tool_count"], 1, "{tool_result}");
}

#[tokio::test]
#[serial]
async fn mcp_fixture_chat_turn_reaches_stdio_server() {
    let dir = tempfile::tempdir().expect("log dir");
    let log = dir.path().join("received.jsonl");
    let servers = json!([stdio_server("fixture-stdio", &log)]);

    let turn = run_scripted_turn(&servers, "vox_list_mcp_servers").await;

    assert_eq!(
        methods(&stdio_received(&log)),
        DISCOVERY_ONLY,
        "tool result given to the model: {}",
        turn.tool_result
    );
    assert_lists_only(&turn.tool_result, "fixture-stdio");
    assert!(
        turn.tool_result["data"].get("errors").is_none(),
        "{}",
        turn.tool_result
    );
}

#[tokio::test]
#[serial]
async fn mcp_fixture_chat_turn_reaches_http_server() {
    let server = start_http_fixture().await;
    let servers = json!([http_server(
        "fixture-http",
        &format!("{}/mcp", server.uri())
    )]);

    let turn = run_scripted_turn(&servers, "vox_list_mcp_servers").await;

    assert_eq!(
        methods(&http_received(&server).await),
        DISCOVERY_ONLY,
        "tool result given to the model: {}",
        turn.tool_result
    );
    assert_lists_only(&turn.tool_result, "fixture-http");
    assert!(
        turn.tool_result["data"].get("errors").is_none(),
        "{}",
        turn.tool_result
    );
}

#[tokio::test]
#[serial]
async fn mcp_fixture_one_dead_server_does_not_hide_the_other() {
    let dir = tempfile::tempdir().expect("log dir");
    let log = dir.path().join("received.jsonl");
    let servers = json!([
        http_server("fixture-dead", "http://127.0.0.1:1/mcp"),
        stdio_server("fixture-stdio", &log),
    ]);

    let turn = run_scripted_turn(&servers, "vox_list_mcp_servers").await;

    assert_eq!(
        methods(&stdio_received(&log)),
        DISCOVERY_ONLY,
        "tool result given to the model: {}",
        turn.tool_result
    );
    assert_lists_only(&turn.tool_result, "fixture-stdio");
    assert_eq!(
        turn.tool_result["data"]["errors"][0]["server"], "fixture-dead",
        "{}",
        turn.tool_result
    );
}
