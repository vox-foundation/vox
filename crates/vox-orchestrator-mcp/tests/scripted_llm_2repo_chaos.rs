//! Scripted zero-egress multi-turn LLM and 2-repo chaos test (`PROOF-LIVE-01`, `PROOF-LIVE-02`).
//! Zero external network calls, zero paid LLM API calls, zero mutations outside tempdirs.

use std::net::SocketAddr;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use vox_db::{ActivityLogFilter, DbConfig, VoxDb};
use vox_orchestrator::models::{
    ModelCapabilities, ModelSpec, PricingSource, ProviderType, StrengthTag,
};
use vox_orchestrator_mcp::{ServerState, handle_tool_call};
use vox_repository::{CapsuleManifestRecord, ProjectCapsuleStore, RepoBindingRecord};

const STACK: usize = 32 * 1024 * 1024;
const MODEL_ID: &str = "acme/scripted-test-model";
const PROJ_A: &str = "proj-alpha";
const REPO_A: &str = "repo-alpha";
const PROJ_B: &str = "proj-beta";
const REPO_B_RO: &str = "repo-beta";
const REPO_B_WORK: &str = "repo-beta-work";

struct EnvGuard(Vec<(String, Option<String>)>, &'static [&'static str]);

#[allow(unsafe_code)]
impl EnvGuard {
    fn set(&mut self, k: &str, v: &str) {
        if !self.0.iter().any(|(key, _)| key == k) {
            self.0.push((k.into(), std::env::var(k).ok()));
        }
        // SAFETY: single test function owns these process env vars.
        unsafe { std::env::set_var(k, v) };
    }
}

#[allow(unsafe_code)]
impl Drop for EnvGuard {
    fn drop(&mut self) {
        for (k, prev) in self.0.drain(..).rev() {
            // SAFETY: restores process env captured in `EnvGuard::set`.
            unsafe {
                match prev {
                    Some(v) => std::env::set_var(&k, v),
                    None => std::env::remove_var(&k),
                }
            }
        }
        vox_config::snapshot::bump(self.1);
    }
}

fn init_repo(dir: &Path, marker: Option<&str>) {
    let git = |a: &[&str]| {
        let o = Command::new("git")
            .args(a)
            .current_dir(dir)
            .output()
            .expect("git");
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    };
    git(&["init", "-b", "main"]);
    std::fs::write(dir.join("README.md"), "# repo\n").expect("README");
    git(&["add", "README.md"]);
    git(&[
        "-c",
        "user.name=Test",
        "-c",
        "user.email=test@vox.local",
        "commit",
        "-m",
        "init",
    ]);
    if let Some(m) = marker {
        std::fs::write(dir.join(m), format!("marker:{m}\n")).expect("marker");
    }
}

fn mk_binding(id: &str, root: &Path, mode: &str) -> RepoBindingRecord {
    RepoBindingRecord {
        repository_id: id.into(),
        root_path: root.to_path_buf(),
        access_mode: mode.into(),
        integration_bookmark: "main".into(),
        verification_cmd: None,
    }
}

fn mk_capsule(id: &str, repo_bindings: Vec<RepoBindingRecord>) -> CapsuleManifestRecord {
    CapsuleManifestRecord {
        project_id: id.into(),
        slug: id.into(),
        display_name: id.into(),
        priority_tier: "foreground_interactive".into(),
        repo_bindings,
        scoped_instructions: format!("{id} chaos"),
        pinned_kb_shards: vec![],
        protected_bookmarks: vec!["main".into()],
        created_at_ms: 1_700_000_000_000,
        archived: false,
    }
}

fn mk_model() -> ModelSpec {
    ModelSpec {
        id: MODEL_ID.into(),
        canonical_slug: MODEL_ID.into(),
        provider: "test".into(),
        provider_type: ProviderType::OpenRouter,
        max_tokens: 32_000,
        cost_per_1k: 0.001,
        cost_per_1k_input: 0.001,
        cost_per_1k_output: 0.001,
        observed_cost_per_1k: None,
        cache_creation_cost_per_1k: 0.0,
        cache_read_cost_per_1k: 0.0,
        supports_prompt_caching: false,
        pricing_source: PricingSource::OpenRouter,
        is_free: false,
        strengths: vec![StrengthTag::Generalist],
        capabilities: ModelCapabilities::default(),
        supported_parameters: vec![],
    }
}

fn msg_text(m: &Value) -> String {
    match &m["content"] {
        Value::String(s) => s.clone(),
        Value::Array(a) => a
            .iter()
            .filter_map(|p| p["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

fn completion(body: &Value) -> Value {
    let msgs = body["messages"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let (id, message, reason) = if let Some(tm) = msgs.iter().rev().find(|m| m["role"] == "tool") {
        let snip: String = msg_text(tm).chars().take(512).collect();
        (
            "chatcmpl-synth",
            json!({"role": "assistant", "content": format!("scripted synthesis: {snip}")}),
            "stop",
        )
    } else if msgs
        .iter()
        .any(|m| msg_text(m).contains("[SCRIPT:TOOL_GIT_STATUS]"))
    {
        (
            "chatcmpl-tool",
            json!({"role": "assistant", "content": null, "tool_calls": [{"id": "call_git_1", "type": "function", "function": {"name": "vox_git_status", "arguments": "{}"}}]}),
            "tool_calls",
        )
    } else {
        (
            "chatcmpl-stop",
            json!({"role": "assistant", "content": "scripted stop ok"}),
            "stop",
        )
    };
    json!({"id": id, "model": MODEL_ID, "choices": [{"index": 0, "message": message, "finish_reason": reason}], "usage": {"prompt_tokens": 12, "completion_tokens": 8}})
}

async fn handle_models() -> Json<Value> {
    Json(
        json!({"object": "list", "data": [{"id": MODEL_ID, "object": "model", "owned_by": "test"}]}),
    )
}

async fn handle_chat(
    State(hits): State<Arc<AtomicUsize>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    hits.fetch_add(1, Ordering::SeqCst);
    let sse = headers
        .get("accept")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|s| s.to_ascii_lowercase().contains("text/event-stream"));
    if sse || body["stream"].as_bool() == Some(true) {
        return ([("content-type", "text/event-stream")], "data: [DONE]\n\n").into_response();
    }
    Json(completion(&body)).into_response()
}

async fn spawn_llm() -> (SocketAddr, Arc<AtomicUsize>, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind LLM");
    let addr = listener.local_addr().expect("LLM addr");
    let hits = Arc::new(AtomicUsize::new(0));
    let app = Router::new()
        .route("/v1/models", get(handle_models))
        .route("/v1/chat/completions", post(handle_chat))
        .route("/chat/completions", post(handle_chat))
        .with_state(Arc::clone(&hits));
    let h = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (addr, hits, h)
}

async fn call(state: &ServerState, name: &str, args: Value) -> Value {
    let raw = handle_tool_call(state, name, args)
        .await
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("{name} bad json: {e}"))
}

async fn verify_chat_and_compaction(state: &ServerState, hits: &AtomicUsize) {
    let (ca, cb) = tokio::join!(
        call(
            state,
            "vox_chat_message",
            json!({"prompt": "[SCRIPT:TOOL_GIT_STATUS] alpha", "session_id": "sess-alpha", "project_id": PROJ_A, "repository_id": REPO_A, "research_mode": "off"})
        ),
        call(
            state,
            "vox_chat_message",
            json!({"prompt": "[SCRIPT:TOOL_GIT_STATUS] beta", "session_id": "sess-beta", "project_id": PROJ_B, "repository_id": REPO_B_WORK, "research_mode": "off"})
        )
    );
    assert!(
        hits.load(Ordering::SeqCst) >= 2,
        "scripted LLM must serve both turns"
    );
    assert!(
        ca["success"] == true && cb["success"] == true,
        "{ca} / {cb}"
    );
    let ta = ca["data"]["message"]["content"].as_str().unwrap_or("");
    let tb = cb["data"]["message"]["content"].as_str().unwrap_or("");
    assert!(
        ta.contains("alpha-only.txt") && !ta.contains("beta-only.txt"),
        "alpha: {ta}"
    );
    assert!(
        tb.contains("beta-only.txt") && !tb.contains("alpha-only.txt"),
        "beta: {tb}"
    );
    // Route `vox_chat_history` through real MCP schema validation & dispatch.
    for (sid, pid) in [("sess-alpha", PROJ_A), ("sess-beta", PROJ_B)] {
        let h = call(
            state,
            "vox_chat_history",
            json!({"session_id": sid, "project_id": pid}),
        )
        .await;
        assert_eq!(h["success"], true, "{h}");
        assert_eq!(h["data"]["scope_id"], pid, "{h}");
        let meta = &h["data"]["turn_meta"];
        assert!(!meta.as_object().expect("turn_meta").is_empty(), "{h}");
        assert!(!meta.to_string().contains("test-scripted-key"));
    }
    let (sa, sb) = tokio::join!(
        call(
            state,
            "vox_chat_compaction_set",
            json!({"session_id": "sess-shared", "project_id": PROJ_A, "summary_text": "alpha-only"})
        ),
        call(
            state,
            "vox_chat_compaction_set",
            json!({"session_id": "sess-shared", "project_id": PROJ_B, "summary_text": "beta-only"})
        )
    );
    assert!(
        sa["success"] == true && sb["success"] == true,
        "{sa} / {sb}"
    );
    let g = "vox_chat_compaction_get";
    let (ga, gb) = tokio::join!(
        call(
            state,
            g,
            json!({"session_id": "sess-shared", "project_id": PROJ_A})
        ),
        call(
            state,
            g,
            json!({"session_id": "sess-shared", "project_id": PROJ_B})
        )
    );
    assert_eq!(ga["data"]["summary_text"], "alpha-only", "{ga}");
    assert_eq!(gb["data"]["summary_text"], "beta-only", "{gb}");
}

async fn verify_fleet_and_worktrees(state: &ServerState, db: &VoxDb, alpha_root: &Path) {
    let hopper_fut = async {
        let sub = call(state, "vox_hopper_submit", json!({"intent": "[SCRIPT:FLEET] run", "session_id": "sess-alpha", "project_id": PROJ_A, "repository_id": REPO_A, "dispatch_mode": "run_now"})).await;
        assert_eq!(sub["success"], true, "{sub}");
        let iid = sub["data"]["item_id"].as_str().expect("id");
        let tid = sub["data"]["orch_task_id"].as_u64().expect("tid");
        let st_before = call(state, "vox_task_status", json!({"task_id": tid})).await;
        assert_eq!(st_before["success"], true, "{st_before}");
        // Verify dispatched task is actually tracked in AgentFleet before completion.
        assert!(
            st_before["data"].is_string()
                && matches!(st_before["data"].as_str(), Some("Queued" | "InProgress"))
                || st_before["data"].is_object(),
            "dispatched hopper task {tid} must be registered in AgentFleet: {st_before}"
        );
        let done = json!({"task_id": tid, "completion_summary": "done"});
        let comp = call(state, "vox_task_complete", done).await;
        assert_eq!(comp["success"], true, "vox_task_complete: {comp}");
        let row = db.hopper_get_by_id(iid).await.expect("db").expect("row");
        assert_eq!(row.orch_task_id, Some(tid));
        let st: Value = serde_json::from_str(&row.state).expect("state");
        assert_eq!(st, json!("done"));
    };
    let ro_fut = async {
        let h = call(state, "vox_hopper_submit", json!({"intent": "denied", "project_id": PROJ_B, "repository_id": REPO_B_RO, "dispatch_mode": "run_now"})).await;
        let sp = call(state, "vox_subagent_batch_spawn", json!({"project_id": PROJ_B, "repository_id": REPO_B_RO, "children": [{"name": "ro", "prompt": "[SCRIPT:SUBAGENT] no", "worktree_path": "ro-wt", "branch": "sub/ro-wt"}]})).await;
        assert!(
            h["success"] == false && sp["success"] == false,
            "RO: {h} / {sp}"
        );
    };
    let wt_fut = async {
        let sp = call(state, "vox_subagent_batch_spawn", json!({"project_id": PROJ_A, "repository_id": REPO_A, "session_id": "sess-alpha", "children": [{"name": "w1", "prompt": "[SCRIPT:SUBAGENT] go", "worktree_path": "alpha-wt-1", "branch": "sub/alpha-wt-1"}]})).await;
        assert_eq!(sp["success"], true, "{sp}");
        let c = &sp["data"]["children"][0];
        let aid = c["agent_id"].as_u64().expect("aid").to_string();
        let wt = c["worktree_path"].as_str().expect("wt");
        assert!(Path::new(wt).is_dir() && alpha_root.join(".vox/worktrees/alpha-wt-1").is_dir());
        for (act, extra) in [
            ("pause", json!({})),
            ("resume", json!({})),
            ("steer", json!({"directive": "hold"})),
            ("diff", json!({"worktree_path": wt})),
        ] {
            let mut a = json!({"agent_id": aid, "action": act, "project_id": PROJ_A, "repository_id": REPO_A});
            if let (Some(d), Some(s)) = (a.as_object_mut(), extra.as_object()) {
                d.extend(s.clone());
            }
            let r = call(state, "vox_subagent_control", a).await;
            assert_eq!(r["success"], true, "{act}: {r}");
        }
        let filter = ActivityLogFilter {
            agent_id: Some(aid),
            kind: Some("SubagentControl".into()),
            limit: 20,
            ..Default::default()
        };
        let logs = db.query_activity_log(&filter).await.expect("logs");
        assert!(logs.len() >= 4, "got {} SubagentControl rows", logs.len());
    };
    tokio::join!(hopper_fut, ro_fut, wt_fut);
}

async fn verify_allowlist(state: &ServerState) {
    let list = |p: &'static str, r: &'static str| async move {
        let v = call(
            state,
            "vox_list_approval_allowlist",
            json!({"project_id": p, "repo_id": r}),
        )
        .await;
        assert_eq!(v["success"], true, "{v}");
        v["data"]["tools"].as_array().cloned().expect("tools")
    };
    let (aid_a, _) = state.pending_approvals.register(
        "vox_add_approval_allowlist_entry".into(),
        format!("[project:{PROJ_A} repo:{REPO_A}] test parked approval"),
        1_700_000_000_001,
    );
    let pending = call(state, "vox_pending_approvals", json!({})).await;
    assert_eq!(pending["success"], true, "{pending}");
    let approvals = pending["data"]["approvals"]
        .as_array()
        .expect("approvals array");
    assert!(
        approvals
            .iter()
            .any(|a| a["approval_id"].as_str() == Some(aid_a.as_str())),
        "parked approval must be visible in vox_pending_approvals: {pending}"
    );
    assert_eq!(
        call(
            state,
            "vox_resolve_approval",
            json!({"approval_id": aid_a, "outcome": "approved"})
        )
        .await["success"],
        true
    );
    assert!(
        !state
            .pending_approvals
            .list()
            .iter()
            .any(|a| a.approval_id == aid_a),
        "resolved approval must clear from pending queue"
    );
    let add_fut = call(
        state,
        "vox_add_approval_allowlist_entry",
        json!({"project_id": PROJ_A, "repo_id": REPO_A, "tool": "vox_write_file"}),
    );
    let resolve_fut = async {
        let mut parked_id: Option<String> = None;
        for _ in 0..200 {
            let pending = call(state, "vox_pending_approvals", json!({})).await;
            if let Some(id) = pending["data"]["approvals"].as_array().and_then(|arr| {
                arr.iter()
                    .find(|a| a["tool"].as_str() == Some("vox_add_approval_allowlist_entry"))
                    .and_then(|a| a["approval_id"].as_str())
                    .map(ToString::to_string)
            }) {
                parked_id = Some(id);
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        let parked_id =
            parked_id.expect("parked vox_add_approval_allowlist_entry approval must appear");
        let resolved = call(
            state,
            "vox_resolve_approval",
            json!({"approval_id": parked_id, "outcome": "approved"}),
        )
        .await;
        assert_eq!(resolved["success"], true, "{resolved}");
        assert!(
            !state
                .pending_approvals
                .list()
                .iter()
                .any(|a| a.approval_id == parked_id),
            "resolved allowlist approval must clear from pending queue"
        );
    };
    let (add_res, ()) = tokio::join!(add_fut, resolve_fut);
    assert_eq!(add_res["success"], true, "{add_res}");
    assert!(
        list(PROJ_A, REPO_A)
            .await
            .contains(&json!("vox_write_file"))
    );
    assert!(
        !list(PROJ_B, REPO_B_WORK)
            .await
            .contains(&json!("vox_write_file"))
    );
    assert_eq!(
        call(
            state,
            "vox_remove_approval_allowlist_entry",
            json!({"project_id": PROJ_A, "repo_id": REPO_A, "tool": "vox_write_file"})
        )
        .await["success"],
        true
    );
    assert!(
        !list(PROJ_A, REPO_A)
            .await
            .contains(&json!("vox_write_file"))
    );
}

#[test]
fn scripted_llm_2repo_concurrent_isolation_fleet_and_allowlist_chaos() {
    std::thread::Builder::new()
        .name("scripted_llm_2repo_chaos".into())
        .stack_size(STACK)
        .spawn(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(4)
                .thread_stack_size(STACK)
                .enable_all()
                .build()
                .expect("rt")
                .block_on(async {
                    let (llm_addr, llm_hits, llm_handle) = spawn_llm().await;
                    let models: Value = reqwest::get(format!("http://{llm_addr}/v1/models"))
                        .await
                        .expect("GET /v1/models")
                        .json()
                        .await
                        .expect("models json");
                    assert_eq!(models["data"][0]["id"], MODEL_ID, "{models}");
                    let host = tempfile::tempdir().expect("host");
                    let vox_home = host.path().join("vox-home");
                    std::fs::create_dir_all(&vox_home).expect("vox-home");
                    let (ra, rbro, rbw) = (
                        tempfile::tempdir().unwrap(),
                        tempfile::tempdir().unwrap(),
                        tempfile::tempdir().unwrap(),
                    );
                    init_repo(ra.path(), Some("alpha-only.txt"));
                    init_repo(rbro.path(), None);
                    init_repo(rbw.path(), Some("beta-only.txt"));
                    let (ca, cbro, cbw) = (
                        std::fs::canonicalize(ra.path()).unwrap(),
                        std::fs::canonicalize(rbro.path()).unwrap(),
                        std::fs::canonicalize(rbw.path()).unwrap(),
                    );
                    let store = ProjectCapsuleStore::for_workspace_root(host.path());
                    store
                        .save(&mk_capsule(
                            PROJ_A,
                            vec![mk_binding(REPO_A, &ca, "workspace_isolated")],
                        ))
                        .unwrap();
                    store
                        .save(&mk_capsule(
                            PROJ_B,
                            vec![
                                mk_binding(REPO_B_RO, &cbro, "read_only"),
                                mk_binding(REPO_B_WORK, &cbw, "workspace_isolated"),
                            ],
                        ))
                        .unwrap();

                    let mut env =
                        EnvGuard(Vec::new(), &["OPENROUTER_BASE_URL", "OPENROUTER_API_KEY"]);
                    env.set("VOX_HOME", &vox_home.to_string_lossy());
                    env.set("OPENROUTER_BASE_URL", &format!("http://{llm_addr}"));
                    env.set("OPENROUTER_API_KEY", "test-scripted-key");
                    env.set("VOX_SEARCH_WEB_RESEARCH_DISABLED", "1");
                    env.set("VOX_SECRETS_BACKEND", "env_only");
                    env.set("VOX_SECRETS_CUTOVER_PHASE", "shadow");
                    vox_config::snapshot::bump(&["OPENROUTER_BASE_URL", "OPENROUTER_API_KEY"]);

                    let db_path = host.path().join("scripted-chaos.sqlite");
                    let db = Arc::new(
                        VoxDb::connect(DbConfig::Local {
                            path: db_path.to_string_lossy().into_owned(),
                        })
                        .await
                        .unwrap(),
                    );
                    let mut state = ServerState::new_test().await;
                    state.repository.root = host.path().to_path_buf();
                    state.workspace_root = Some(host.path().to_path_buf());
                    state
                        .orchestrator
                        .models_handle()
                        .write()
                        .unwrap()
                        .register(mk_model());
                    *state.mcp_chat_model_override.write() = Some(MODEL_ID.into());
                    let state = state.with_db_initialized(Arc::clone(&db)).await;
                    let _ = state.orchestrator.spawn_agent("chaos-worker");

                    verify_chat_and_compaction(&state, &llm_hits).await;
                    verify_fleet_and_worktrees(&state, &db, &ca).await;
                    verify_allowlist(&state).await;
                    llm_handle.abort();
                    let _ = llm_handle.await;
                });
        })
        .expect("spawn")
        .join()
        .expect("panic");
}
