//! The one reply function of the fixture MCP servers, included by the stdio binary and by the HTTP
//! fixture in `tests/it/mcp_fixture_chat.rs`, so both transports answer the same way.

use serde_json::{Value, json};

/// The JSON-RPC reply to `message`, or `None` when it is a notification.
pub fn fixture_reply(message: &Value) -> Option<Value> {
    let id = message.get("id")?;
    let result = match message["method"].as_str().unwrap_or_default() {
        "initialize" => json!({
            "protocolVersion": message["params"]["protocolVersion"],
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "vox-mcp-fixture", "version": "0.0.0"},
        }),
        "tools/list" => json!({"tools": [{
            "name": "echo",
            "description": "Repeats `text`.",
            "inputSchema": {"type": "object", "properties": {"text": {"type": "string"}}},
        }]}),
        "tools/call" => json!({
            "content": [{"type": "text", "text": message["params"]["arguments"]["text"]}],
        }),
        _ => {
            let error = json!({"code": -32601, "message": "method not found"});
            return Some(json!({"jsonrpc": "2.0", "id": id, "error": error}));
        }
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}
