//! Live loopback HTTP gateway E2E integration test (`PROOF-LIVE-03` HTTP stepping stone).
//!
//! NOTE: Exercises live TCP HTTP `/v1/tools/call` + file-backed SQLite + 2 real `git init` repos.
//! Full browser `/v1/ws` Chromium E2E is tracked separately under `PROOF-LIVE-04`.
//!
//! Boots a real [`ServerState`] backed by a file-backed SQLite database
//! (`DbConfig::Local { path }`), initializes two real `git init` repositories
//! (`repo-a`, `repo-b`) with isolated Project Capsules in tempdirs, and starts
//! the production Axum HTTP gateway on an ephemeral `127.0.0.1` port via
//! [`vox_orchestrator_mcp::http_gateway::spawn_http_gateway_if_enabled`]
//! (which constructs `build_app(gateway_state)` and serves it with
//! `axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())`
//! using `DEFAULT_ALLOWED_TOOLS` and live bearer-token auth; `GatewayState`'s
//! fields and `#[cfg(test)]` builders are crate-private and inaccessible from
//! integration tests).
//!
//! Uses a minimal `tokio::net::TcpStream` HTTP/1.1 client over the loopback
//! socket to prove:
//! 1. With `VOX_MCP_HTTP_BEARER_TOKEN` configured and unauthenticated access
//!    disabled, unauthenticated (and wrong-token) `POST /v1/tools/call` fails
//!    with HTTP 401.
//! 2. Authenticated `POST /v1/tools/call` `vox_hopper_submit` (default backlog)
//!    returns `state == "inbox"` and `queue_reason == "backlog_not_dispatched"`.
//! 3. Authenticated `POST /v1/tools/call` `vox_hopper_dispatch` promotes that
//!    backlog item into `Orchestrator`, linking a real `orch_task_id`, setting
//!    `state == "assigned"` and `queue_reason == "running"`, and persisting the
//!    record in the file-backed SQLite DB (`db.hopper_get_by_id(...)`).
//! 4. Authenticated `POST /v1/tools/call` `vox_chat_edit_message_in_place` and
//!    `vox_chat_regenerate` (`execute: false`) pass the `DEFAULT_ALLOWED_TOOLS`
//!    gate (HTTP 200, never `tool_not_allowed` / HTTP 403).
//!
//! Zero external network calls, zero paid LLM calls, zero mutations outside tempdirs.

use std::future::Future;
use std::net::SocketAddr;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use vox_db::{DbConfig, VoxDb};
use vox_orchestrator_mcp::ServerState;
use vox_orchestrator_mcp::http_gateway::spawn_http_gateway_if_enabled;
use vox_repository::{CapsuleManifestRecord, ProjectCapsuleStore, RepoBindingRecord};

const WORKER_STACK_BYTES: usize = 32 * 1024 * 1024;
const BEARER_TOKEN: &str = "vox-live-http-ws-e2e-test-token";
const PROJ_A: &str = "proj-a";
const REPO_A: &str = "repo-a";
const PROJ_B: &str = "proj-b";
const REPO_B: &str = "repo-b";

const CLEARED_GATEWAY_ENV_VARS: &[&str] = &[
    "VOX_MCP_HTTP_READ_BEARER_TOKEN",
    "VOX_MCP_HTTP_ALLOW_UNAUTHENTICATED",
    "VOX_MCP_HTTP_BEHIND_TUNNEL",
    "VOX_MCP_HTTP_REQUIRE_FORWARDED_HTTPS",
    "VOX_MCP_HTTP_ALLOWED_TOOLS",
    "VOX_MCP_HTTP_READ_ROLE_ALLOWED_TOOLS",
    "VOX_MCP_HTTP_TLS_CERT",
    "VOX_MCP_HTTP_TLS_KEY",
    "VOX_MCP_HTTP_PUBLIC_EVAL_ENABLED",
    "VOX_MCP_HTTP_RATE_LIMIT_PER_MINUTE",
    "VOX_MCP_HTTP_HEALTH_AUTH",
    "VOX_MCP_HTTP_TRUST_X_FORWARDED_FOR",
];

struct EnvGuard {
    saved: Vec<(String, Option<String>)>,
}

#[allow(unsafe_code)]
impl EnvGuard {
    fn new() -> Self {
        Self { saved: Vec::new() }
    }

    fn record(&mut self, key: &str) {
        if self.saved.iter().any(|(k, _)| k == key) {
            return;
        }
        self.saved.push((key.to_string(), std::env::var(key).ok()));
    }

    fn set(&mut self, key: &str, value: &str) {
        self.record(key);
        // SAFETY: integration test runs a single test function owning these env vars
        // before spawning the gateway task on the test runtime.
        unsafe {
            std::env::set_var(key, value);
        }
    }

    fn remove(&mut self, key: &str) {
        self.record(key);
        // SAFETY: integration test runs a single test function owning these env vars
        // before spawning the gateway task on the test runtime.
        unsafe {
            std::env::remove_var(key);
        }
    }
}

#[allow(unsafe_code)]
impl Drop for EnvGuard {
    fn drop(&mut self) {
        for (key, prev) in self.saved.drain(..).rev() {
            // SAFETY: restores the process environment captured before gateway startup.
            unsafe {
                match prev {
                    Some(v) => std::env::set_var(&key, v),
                    None => std::env::remove_var(&key),
                }
            }
        }
    }
}

struct HttpResponse {
    status: u16,
    body: String,
}

fn init_real_git_repo(dir: &Path) {
    let output = Command::new("git")
        .arg("init")
        .current_dir(dir)
        .output()
        .expect("spawn git init");
    assert!(
        output.status.success(),
        "git init failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        dir.join(".git").exists(),
        "expected .git directory in {}",
        dir.display()
    );
}

fn capsule_record(
    project_id: &str,
    repository_id: &str,
    root_path: &Path,
) -> CapsuleManifestRecord {
    CapsuleManifestRecord {
        project_id: project_id.to_string(),
        slug: project_id.to_string(),
        display_name: project_id.to_string(),
        priority_tier: "foreground_interactive".to_string(),
        repo_bindings: vec![RepoBindingRecord {
            repository_id: repository_id.to_string(),
            root_path: root_path.to_path_buf(),
            access_mode: "workspace_isolated".to_string(),
            integration_bookmark: "main".to_string(),
            verification_cmd: None,
        }],
        scoped_instructions: format!("{project_id} live HTTP E2E scope"),
        pinned_kb_shards: Vec::new(),
        protected_bookmarks: vec!["main".to_string()],
        created_at_ms: 1_700_000_000_000,
        archived: false,
    }
}

fn run_with_large_stack<F>(name: &str, make_future: impl FnOnce() -> F + Send + 'static)
where
    F: Future<Output = ()> + 'static,
{
    std::thread::Builder::new()
        .name(name.to_string())
        .stack_size(WORKER_STACK_BYTES)
        .spawn(move || {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .thread_stack_size(WORKER_STACK_BYTES)
                .enable_all()
                .build()
                .expect("build multi-thread tokio runtime")
                .block_on(make_future());
        })
        .expect("spawn large-stack test thread")
        .join()
        .expect("large-stack test thread panicked");
}

fn reserve_ephemeral_loopback_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port probe");
    listener.local_addr().expect("probe local_addr").port()
}

fn decode_chunked_body(raw: &str) -> String {
    let mut rest = raw;
    let mut out = String::new();
    loop {
        let Some((size_line, after_size)) = rest.split_once("\r\n") else {
            break;
        };
        let size_hex = size_line.split(';').next().unwrap_or("").trim();
        let Ok(len) = usize::from_str_radix(size_hex, 16) else {
            break;
        };
        if len == 0 {
            break;
        }
        if after_size.len() < len {
            break;
        }
        out.push_str(&after_size[..len]);
        rest = after_size[len..].strip_prefix("\r\n").unwrap_or("");
    }
    out
}

async fn http_request(
    addr: SocketAddr,
    method: &str,
    path: &str,
    bearer_token: Option<&str>,
    json_body: Option<&Value>,
) -> std::io::Result<HttpResponse> {
    let mut stream = TcpStream::connect(addr).await?;
    let body = json_body
        .map(|v| serde_json::to_string(v).expect("serialize request JSON"))
        .unwrap_or_default();

    let mut req = format!("{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n");
    if let Some(tok) = bearer_token {
        req.push_str(&format!("Authorization: Bearer {tok}\r\n"));
    }
    if json_body.is_some() {
        req.push_str("Content-Type: application/json\r\n");
        req.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    req.push_str("\r\n");
    req.push_str(&body);

    stream.write_all(req.as_bytes()).await?;
    stream.flush().await?;

    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).await?;
    let text = String::from_utf8(raw).expect("HTTP response must be valid UTF-8");
    let (head, raw_body) = text
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("malformed HTTP/1.1 response: {text}"));
    let status_line = head.lines().next().unwrap_or("");
    let status = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse::<u16>().ok())
        .unwrap_or_else(|| panic!("malformed HTTP status line: {status_line}"));
    let is_chunked = head.lines().any(|line| {
        line.to_ascii_lowercase().starts_with("transfer-encoding:")
            && line.to_ascii_lowercase().contains("chunked")
    });
    let body = if is_chunked {
        decode_chunked_body(raw_body)
    } else {
        raw_body.to_string()
    };
    Ok(HttpResponse { status, body })
}

async fn post_tool_call(
    addr: SocketAddr,
    bearer_token: Option<&str>,
    name: &str,
    args: Value,
) -> HttpResponse {
    let payload = json!({ "name": name, "args": args });
    http_request(addr, "POST", "/v1/tools/call", bearer_token, Some(&payload))
        .await
        .unwrap_or_else(|e| panic!("POST /v1/tools/call ({name}) failed: {e}"))
}

async fn wait_for_health(addr: SocketAddr) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        match http_request(addr, "GET", "/health", None, None).await {
            Ok(resp) if resp.status == 200 => return,
            Ok(resp) => {
                if tokio::time::Instant::now() >= deadline {
                    panic!(
                        "gateway /health returned unexpected status {}: {}",
                        resp.status, resp.body
                    );
                }
            }
            Err(e) => {
                if tokio::time::Instant::now() >= deadline {
                    panic!("gateway at {addr} failed to answer /health in time: {e}");
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

fn spawn_gateway_ephemeral(
    state: ServerState,
    env: &mut EnvGuard,
    vox_home: &Path,
) -> (SocketAddr, tokio::task::JoinHandle<()>) {
    for key in CLEARED_GATEWAY_ENV_VARS {
        env.remove(key);
    }
    env.set("VOX_HOME", &vox_home.to_string_lossy());
    env.set("VOX_SEARCH_WEB_RESEARCH_DISABLED", "1");
    env.set("VOX_SECRETS_BACKEND", "env_only");
    env.set("VOX_SECRETS_CUTOVER_PHASE", "shadow");
    env.set("VOX_MCP_HTTP_ENABLED", "1");
    env.set("VOX_MCP_HTTP_HOST", "127.0.0.1");
    env.set("VOX_MCP_HTTP_BEARER_TOKEN", BEARER_TOKEN);

    let mut last_err = None;
    for _ in 0..5 {
        let port = reserve_ephemeral_loopback_port();
        env.set("VOX_MCP_HTTP_PORT", &port.to_string());
        match spawn_http_gateway_if_enabled(state.clone()) {
            Ok(Some(handle)) => {
                let addr: SocketAddr = format!("127.0.0.1:{port}").parse().expect("loopback addr");
                return (addr, handle);
            }
            Ok(None) => panic!("spawn_http_gateway_if_enabled returned None with enabled=1"),
            Err(e) => {
                last_err = Some(e);
            }
        }
    }
    panic!(
        "failed to bind ephemeral HTTP gateway after 5 attempts: {}",
        last_err.map(|e| format!("{e:#}")).unwrap_or_default()
    );
}

#[test]
fn live_http_gateway_auth_hopper_dispatch_and_chat_allowlist_e2e() {
    run_with_large_stack("live_http_ws_e2e", || async {
        let host_root = tempfile::tempdir().expect("host root tempdir");
        let vox_home = host_root.path().join("vox-home");
        std::fs::create_dir_all(&vox_home).expect("create isolated vox-home");

        let repo_a = tempfile::tempdir().expect("repo-a tempdir");
        let repo_b = tempfile::tempdir().expect("repo-b tempdir");
        init_real_git_repo(repo_a.path());
        init_real_git_repo(repo_b.path());

        let repo_a_canon = std::fs::canonicalize(repo_a.path()).expect("canon repo-a");
        let repo_b_canon = std::fs::canonicalize(repo_b.path()).expect("canon repo-b");

        let capsule_store = ProjectCapsuleStore::for_workspace_root(host_root.path());
        capsule_store
            .save(&capsule_record(PROJ_A, REPO_A, &repo_a_canon))
            .expect("save proj-a capsule");
        capsule_store
            .save(&capsule_record(PROJ_B, REPO_B, &repo_b_canon))
            .expect("save proj-b capsule");

        let db_path = host_root.path().join("live-http-ws-e2e.sqlite");
        let db = Arc::new(
            VoxDb::connect(DbConfig::Local {
                path: db_path.to_string_lossy().into_owned(),
            })
            .await
            .expect("connect file-backed SQLite VoxDb"),
        );

        let mut state = ServerState::new_test().await;
        state.repository.root = host_root.path().to_path_buf();
        state.workspace_root = Some(host_root.path().to_path_buf());
        let state = state.with_db_initialized(Arc::clone(&db)).await;

        let mut env = EnvGuard::new();
        let (addr, server_handle) = spawn_gateway_ephemeral(state.clone(), &mut env, &vox_home);
        wait_for_health(addr).await;

        // 1. Bearer auth enforcement: unauthenticated and wrong-token calls return HTTP 401.
        let unauth_resp = post_tool_call(
            addr,
            None,
            "vox_hopper_submit",
            json!({
                "intent": "Should be rejected without token",
                "project_id": PROJ_A,
                "repository_id": REPO_A
            }),
        )
        .await;
        assert_eq!(
            unauth_resp.status, 401,
            "unauthenticated POST /v1/tools/call must return 401, got {}: {}",
            unauth_resp.status, unauth_resp.body
        );

        let wrong_token_resp = post_tool_call(
            addr,
            Some("wrong-bearer-token"),
            "vox_hopper_submit",
            json!({
                "intent": "Should be rejected with wrong token",
                "project_id": PROJ_A,
                "repository_id": REPO_A
            }),
        )
        .await;
        assert_eq!(
            wrong_token_resp.status, 401,
            "invalid bearer token POST /v1/tools/call must return 401, got {}: {}",
            wrong_token_resp.status, wrong_token_resp.body
        );

        // 2. Authenticated vox_hopper_submit (default backlog) stays in inbox.
        let submit_resp = post_tool_call(
            addr,
            Some(BEARER_TOKEN),
            "vox_hopper_submit",
            json!({
                "intent": "Backlog item submitted over live HTTP gateway",
                "session_id": "sess-http-hopper",
                "priority": 1,
                "project_id": PROJ_A,
                "repository_id": REPO_A
            }),
        )
        .await;
        assert_eq!(
            submit_resp.status, 200,
            "vox_hopper_submit returned HTTP {}: {}",
            submit_resp.status, submit_resp.body
        );
        let submit_json: Value =
            serde_json::from_str(&submit_resp.body).expect("parse submit response JSON");
        assert_eq!(submit_json["success"], true, "{submit_json}");
        assert_eq!(submit_json["is_error"], false, "{submit_json}");
        assert_eq!(submit_json["result"]["success"], true, "{submit_json}");
        let submit_data = &submit_json["result"]["data"];
        assert_eq!(submit_data["state"], "inbox", "{submit_json}");
        assert_eq!(
            submit_data["queue_reason"], "backlog_not_dispatched",
            "{submit_json}"
        );
        assert!(submit_data["orch_task_id"].is_null(), "{submit_json}");
        let item_id = submit_data["item_id"]
            .as_str()
            .expect("submit item_id string")
            .to_string();

        // 3. Authenticated vox_hopper_dispatch promotes backlog item into Orchestrator
        //    and persists orch_task_id + assigned state to the file-backed SQLite DB.
        let dispatch_resp = post_tool_call(
            addr,
            Some(BEARER_TOKEN),
            "vox_hopper_dispatch",
            json!({ "item_id": item_id }),
        )
        .await;
        assert_eq!(
            dispatch_resp.status, 200,
            "vox_hopper_dispatch returned HTTP {}: {}",
            dispatch_resp.status, dispatch_resp.body
        );
        let dispatch_json: Value =
            serde_json::from_str(&dispatch_resp.body).expect("parse dispatch response JSON");
        assert_eq!(dispatch_json["success"], true, "{dispatch_json}");
        assert_eq!(dispatch_json["is_error"], false, "{dispatch_json}");
        assert_eq!(dispatch_json["result"]["success"], true, "{dispatch_json}");
        let dispatch_data = &dispatch_json["result"]["data"];
        assert_eq!(dispatch_data["item_id"], item_id, "{dispatch_json}");
        assert_eq!(dispatch_data["state"], "assigned", "{dispatch_json}");
        assert_eq!(dispatch_data["queue_reason"], "running", "{dispatch_json}");
        let dispatched_task_id = dispatch_data["orch_task_id"]
            .as_u64()
            .expect("dispatched orch_task_id");
        assert!(
            state
                .orchestrator
                .all_tasks()
                .iter()
                .any(|t| t.id.0 == dispatched_task_id),
            "dispatched orch_task_id {dispatched_task_id} must exist in Orchestrator"
        );

        let persisted = db
            .hopper_get_by_id(&item_id)
            .await
            .expect("query file-backed SQLite hopper_inbox")
            .expect("dispatched hopper item must exist in SQLite");
        assert_eq!(persisted.orch_task_id, Some(dispatched_task_id));
        assert_eq!(persisted.project_id.as_deref(), Some(PROJ_A));
        assert_eq!(persisted.repository_id.as_deref(), Some(REPO_A));
        let persisted_state: Value =
            serde_json::from_str(&persisted.state).expect("parse persisted hopper state JSON");
        assert_eq!(
            persisted_state["assigned"]["agent_id"],
            format!("orch:{dispatched_task_id}"),
            "unexpected persisted state JSON: {persisted_state}"
        );
        let db_meta = std::fs::metadata(&db_path).expect("SQLite DB file must exist on disk");
        assert!(db_meta.len() > 0, "SQLite DB file must be non-empty");

        // 4. vox_chat_edit_message_in_place and vox_chat_regenerate pass DEFAULT_ALLOWED_TOOLS,
        //    persist edits and truncations to file-backed SQLite, and leave PROJ_B untouched.
        let chat_session_id = "sess-http-chat-allowlist";
        let conv_id = db
            .chat_ensure_workspace_conversation(PROJ_A, chat_session_id, None, "gui")
            .await
            .expect("ensure proj-a chat conversation");
        let conv_b_id = db
            .chat_ensure_workspace_conversation(PROJ_B, chat_session_id, None, "gui")
            .await
            .expect("ensure proj-b chat conversation");
        db.chat_append_workspace_message(
            conv_id,
            "u1",
            "user",
            "Original prompt over HTTP",
            None,
            None,
            None,
            None,
        )
        .await
        .expect("append proj-a user turn");
        db.chat_append_workspace_message(
            conv_id,
            "a1",
            "assistant",
            "Original reply over HTTP",
            None,
            None,
            None,
            None,
        )
        .await
        .expect("append proj-a assistant turn");
        db.chat_append_workspace_message(
            conv_b_id,
            "u1",
            "user",
            "Beta prompt over HTTP",
            None,
            None,
            None,
            None,
        )
        .await
        .expect("append proj-b user turn");
        db.chat_append_workspace_message(
            conv_b_id,
            "a1",
            "assistant",
            "Beta reply over HTTP",
            None,
            None,
            None,
            None,
        )
        .await
        .expect("append proj-b assistant turn");

        let edit_resp = post_tool_call(
            addr,
            Some(BEARER_TOKEN),
            "vox_chat_edit_message_in_place",
            json!({
                "session_id": chat_session_id,
                "project_id": PROJ_A,
                "repository_id": REPO_A,
                "message_id": "u1",
                "new_content": "Edited prompt over HTTP"
            }),
        )
        .await;
        assert_eq!(
            edit_resp.status, 200,
            "vox_chat_edit_message_in_place returned HTTP {}: {}",
            edit_resp.status, edit_resp.body
        );
        assert!(
            !edit_resp.body.contains("tool_not_allowed")
                && !edit_resp
                    .body
                    .contains("not allowed for current gateway role")
                && !edit_resp.body.contains("exposure_denied"),
            "vox_chat_edit_message_in_place blocked by gateway allowlist: {}",
            edit_resp.body
        );
        let edit_json: Value =
            serde_json::from_str(&edit_resp.body).expect("parse edit response JSON");
        assert_eq!(edit_json["success"], true, "{edit_json}");
        assert_eq!(edit_json["is_error"], false, "{edit_json}");
        assert_eq!(
            edit_json["result"]["data"]["edited_message"]["content"], "Edited prompt over HTTP",
            "{edit_json}"
        );
        let alpha_db_after_edit = db
            .chat_load_workspace_transcript_turns(PROJ_A, chat_session_id, 50)
            .await
            .expect("load proj-a DB turns after edit");
        assert_eq!(
            alpha_db_after_edit[0].content_text,
            "Edited prompt over HTTP"
        );
        let beta_db_after_edit = db
            .chat_load_workspace_transcript_turns(PROJ_B, chat_session_id, 50)
            .await
            .expect("load proj-b DB turns after edit");
        assert_eq!(beta_db_after_edit.len(), 2);
        assert_eq!(beta_db_after_edit[0].content_text, "Beta prompt over HTTP");

        let regen_resp = post_tool_call(
            addr,
            Some(BEARER_TOKEN),
            "vox_chat_regenerate",
            json!({
                "session_id": chat_session_id,
                "project_id": PROJ_A,
                "repository_id": REPO_A,
                "from_message_id": "u1",
                "prompt_override": "Regenerated prompt over HTTP",
                "execute": false
            }),
        )
        .await;
        assert_eq!(
            regen_resp.status, 200,
            "vox_chat_regenerate returned HTTP {}: {}",
            regen_resp.status, regen_resp.body
        );
        assert!(
            !regen_resp.body.contains("tool_not_allowed")
                && !regen_resp
                    .body
                    .contains("not allowed for current gateway role")
                && !regen_resp.body.contains("exposure_denied"),
            "vox_chat_regenerate blocked by gateway allowlist: {}",
            regen_resp.body
        );
        let regen_json: Value =
            serde_json::from_str(&regen_resp.body).expect("parse regenerate response JSON");
        assert_eq!(regen_json["success"], true, "{regen_json}");
        assert_eq!(regen_json["is_error"], false, "{regen_json}");
        assert_eq!(
            regen_json["result"]["data"]["replay_prompt"], "Regenerated prompt over HTTP",
            "{regen_json}"
        );
        assert_eq!(
            regen_json["result"]["data"]["removed_turns"], 2,
            "{regen_json}"
        );
        let alpha_db_after_regen = db
            .chat_load_workspace_transcript_turns(PROJ_A, chat_session_id, 50)
            .await
            .expect("load proj-a DB turns after regen");
        assert!(
            alpha_db_after_regen.is_empty(),
            "expected proj-a SQLite turns truncated after regenerate: {alpha_db_after_regen:?}"
        );
        let beta_db_after_regen = db
            .chat_load_workspace_transcript_turns(PROJ_B, chat_session_id, 50)
            .await
            .expect("load proj-b DB turns after regen");
        assert_eq!(beta_db_after_regen.len(), 2);
        assert_eq!(beta_db_after_regen[0].content_text, "Beta prompt over HTTP");

        server_handle.abort();
        let _ = server_handle.await;
    });
}
