//! PROOF-01: fixture MCP servers that record every JSON-RPC message they receive, over stdio (the
//! `vox-mcp-fixture-server` binary) and over HTTP.

use std::path::Path;

use rmcp::model::CallToolRequestParams;
use rmcp::service::RunningService;
use rmcp::transport::{StreamableHttpClientTransport, TokioChildProcess};
use rmcp::{RoleClient, ServiceExt};
use serde_json::{Value, json};
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

#[path = "../fixtures/mcp_fixture_replies.rs"]
mod mcp_fixture_replies;
use mcp_fixture_replies::fixture_reply;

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
