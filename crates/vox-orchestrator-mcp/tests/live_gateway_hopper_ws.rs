//! Hermetic in-process integration test for hopper dispatch lifecycle and
//! project-scoped chat transcript isolation.
//!
//! NOTE: Exercises `ServerState` + `DbConfig::Memory` + `handle_tool_call` directly
//! (no live HTTP/WS socket, no file-backed SQLite, no real `git init` repos).
//! Full live HTTP/WS + file-backed SQLite + Chromium E2E is tracked to
//! `PROOF-LIVE-03` / `PROOF-LIVE-04`. `vox_chat_edit_message_in_place` and
//! `vox_chat_regenerate` currently persist edits to RAM context only.
//!
//! Boots a real [`ServerState`] backed by an isolated `VoxDb::connect(DbConfig::Memory)`
//! and isolated tempdir Project Capsules, exercising:
//! 1. `vox_hopper_submit` (default backlog) -> `state == "inbox"`,
//!    `queue_reason == "backlog_not_dispatched"`, `orch_task_id` absent.
//! 2. `vox_hopper_dispatch` -> promotes the backlog item into `Orchestrator`,
//!    linking a real `orch_task_id` with `state == "assigned"`, `queue_reason == "running"`.
//! 3. `vox_hopper_submit` with `dispatch_mode: "run_now"` -> links a real
//!    `orch_task_id` immediately.
//! 4. `vox_chat_edit_message_in_place` and `vox_chat_regenerate` scoped to
//!    `project_id: "proj-alpha"` leave `project_id: "proj-beta"` untouched for
//!    the same `session_id` (RAM verified for both; `VoxDb` verified untouched for `proj-beta`).
//!
//! Zero network calls, zero paid LLM calls, zero mutations outside tempdirs.

use std::future::Future;
use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};
use vox_db::{DbConfig, VoxDb};
use vox_orchestrator::AgentId;
use vox_orchestrator_mcp::chat_tools::params::ChatTranscriptEntry;
use vox_orchestrator_mcp::{ServerState, handle_tool_call};
use vox_repository::{CapsuleManifestRecord, ProjectCapsuleStore, RepoBindingRecord};

const WORKER_STACK_BYTES: usize = 32 * 1024 * 1024;
const PROJ_ALPHA: &str = "proj-alpha";
const REPO_ALPHA: &str = "repo-alpha";
const PROJ_BETA: &str = "proj-beta";
const REPO_BETA: &str = "repo-beta";

struct IsolatedBackend {
    state: ServerState,
    db: Arc<VoxDb>,
    _host_root: tempfile::TempDir,
    _repo_alpha: tempfile::TempDir,
    _repo_beta: tempfile::TempDir,
}

fn init_fake_git_repo(dir: &Path) {
    std::fs::create_dir_all(dir.join(".git")).expect("create .git dir");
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
        scoped_instructions: format!("{project_id} isolated test scope"),
        pinned_kb_shards: Vec::new(),
        protected_bookmarks: vec!["main".to_string()],
        created_at_ms: 1_700_000_000_000,
        archived: false,
    }
}

/// Run an async test on a 32 MiB multi-thread runtime stack because
/// `dispatch_tool_call`'s async state exceeds libtest's default 2 MiB stack
/// and secret resolution inside dispatch uses `tokio::task::block_in_place`.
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

async fn boot_isolated_backend() -> IsolatedBackend {
    let host_root = tempfile::tempdir().expect("host root tempdir");
    let repo_alpha = tempfile::tempdir().expect("repo-alpha tempdir");
    let repo_beta = tempfile::tempdir().expect("repo-beta tempdir");
    init_fake_git_repo(repo_alpha.path());
    init_fake_git_repo(repo_beta.path());

    let repo_alpha_canon = std::fs::canonicalize(repo_alpha.path()).expect("canon repo-alpha");
    let repo_beta_canon = std::fs::canonicalize(repo_beta.path()).expect("canon repo-beta");

    let capsule_store = ProjectCapsuleStore::for_workspace_root(host_root.path());
    capsule_store
        .save(&capsule_record(PROJ_ALPHA, REPO_ALPHA, &repo_alpha_canon))
        .expect("save proj-alpha capsule");
    capsule_store
        .save(&capsule_record(PROJ_BETA, REPO_BETA, &repo_beta_canon))
        .expect("save proj-beta capsule");

    let db = Arc::new(
        VoxDb::connect(DbConfig::Memory)
            .await
            .expect("connect isolated in-memory VoxDb"),
    );
    let mut state = ServerState::new_test().await;
    state.repository.root = host_root.path().to_path_buf();
    state.workspace_root = Some(host_root.path().to_path_buf());
    let state = state.with_db_initialized(Arc::clone(&db)).await;

    IsolatedBackend {
        state,
        db,
        _host_root: host_root,
        _repo_alpha: repo_alpha,
        _repo_beta: repo_beta,
    }
}

async fn call_tool_ok(state: &ServerState, name: &str, args: Value) -> Value {
    let raw = handle_tool_call(state, name, args)
        .await
        .unwrap_or_else(|e| panic!("dispatch {name} failed: {e}"));
    let parsed: Value = serde_json::from_str(&raw)
        .unwrap_or_else(|e| panic!("invalid JSON from {name} ({e}): {raw}"));
    assert_eq!(parsed["success"], true, "{name} returned error: {parsed}");
    parsed
}

fn read_ram_history(
    state: &ServerState,
    scope_id: &str,
    session_id: &str,
) -> Vec<ChatTranscriptEntry> {
    let key = format!("chat_history:{scope_id}:{session_id}");
    let ctx_handle = state.orchestrator.context_handle();
    let guard = ctx_handle.read().expect("orchestrator context read lock");
    guard
        .get(&key)
        .map(|raw| serde_json::from_str(&raw).expect("parse RAM chat transcript"))
        .unwrap_or_default()
}

fn write_ram_history(
    state: &ServerState,
    scope_id: &str,
    session_id: &str,
    entries: &[ChatTranscriptEntry],
) {
    let key = format!("chat_history:{scope_id}:{session_id}");
    let encoded = serde_json::to_string(entries).expect("serialize RAM chat transcript");
    let ctx_handle = state.orchestrator.context_handle();
    let guard = ctx_handle.write().expect("orchestrator context write lock");
    guard.set(AgentId(0), &key, &encoded, 0);
}

#[test]
fn hopper_backlog_dispatch_and_run_now_link_orch_task_id() {
    run_with_large_stack("live_gateway_hopper_lifecycle", || async {
        let backend = boot_isolated_backend().await;
        let state = &backend.state;

        // 1. Default backlog submit stays in inbox with backlog_not_dispatched.
        let backlog = call_tool_ok(
            state,
            "vox_hopper_submit",
            json!({
                "intent": "Backlog task via handle_tool_call",
                "session_id": "sess-live-hopper",
                "priority": 1,
                "project_id": PROJ_ALPHA,
                "repository_id": REPO_ALPHA
            }),
        )
        .await;
        assert_eq!(backlog["data"]["state"], "inbox", "{backlog}");
        assert_eq!(
            backlog["data"]["queue_reason"], "backlog_not_dispatched",
            "{backlog}"
        );
        assert!(backlog["data"]["orch_task_id"].is_null(), "{backlog}");
        assert_eq!(backlog["data"]["project_id"], PROJ_ALPHA, "{backlog}");
        assert_eq!(backlog["data"]["repository_id"], REPO_ALPHA, "{backlog}");
        let backlog_item_id = backlog["data"]["item_id"]
            .as_str()
            .expect("backlog item_id string")
            .to_string();

        // 2. Explicit vox_hopper_dispatch promotes the backlog item into Orchestrator.
        let dispatched = call_tool_ok(
            state,
            "vox_hopper_dispatch",
            json!({ "item_id": backlog_item_id }),
        )
        .await;
        assert_eq!(
            dispatched["data"]["item_id"], backlog_item_id,
            "{dispatched}"
        );
        assert_eq!(dispatched["data"]["state"], "assigned", "{dispatched}");
        assert_eq!(
            dispatched["data"]["queue_reason"], "running",
            "{dispatched}"
        );
        let dispatched_task_id = dispatched["data"]["orch_task_id"]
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

        // 3. dispatch_mode: "run_now" links a real Orchestrator task immediately.
        let run_now = call_tool_ok(
            state,
            "vox_hopper_submit",
            json!({
                "intent": "Immediate run_now task via handle_tool_call",
                "session_id": "sess-live-hopper",
                "priority": 2,
                "project_id": PROJ_ALPHA,
                "repository_id": REPO_ALPHA,
                "dispatch_mode": "run_now"
            }),
        )
        .await;
        assert_eq!(run_now["data"]["state"], "assigned", "{run_now}");
        assert_eq!(run_now["data"]["queue_reason"], "running", "{run_now}");
        let run_now_task_id = run_now["data"]["orch_task_id"]
            .as_u64()
            .expect("run_now orch_task_id");
        assert_ne!(
            run_now_task_id, dispatched_task_id,
            "backlog dispatch and run_now submit must create distinct Orchestrator tasks"
        );
        assert!(
            state
                .orchestrator
                .all_tasks()
                .iter()
                .any(|t| t.id.0 == run_now_task_id),
            "run_now orch_task_id {run_now_task_id} must exist in Orchestrator"
        );
    });
}

#[test]
fn chat_edit_and_regenerate_isolate_projects_for_shared_session() {
    run_with_large_stack("live_gateway_chat_project_isolation", || async {
        let backend = boot_isolated_backend().await;
        let state = &backend.state;
        let db = &backend.db;
        let session_id = "shared-live-session";

        // Seed both projects in VoxDb so proj-alpha exercises real DB hydration
        // through handle_tool_call while proj-beta stays protected at the DB layer.
        let alpha_conv = db
            .chat_ensure_workspace_conversation(PROJ_ALPHA, session_id, None, "gui")
            .await
            .expect("ensure proj-alpha conversation");
        db.chat_append_workspace_message(
            alpha_conv,
            "u1",
            "user",
            "Alpha original prompt",
            None,
            None,
            None,
            None,
        )
        .await
        .expect("append alpha user turn");
        db.chat_append_workspace_message(
            alpha_conv,
            "a1",
            "assistant",
            "Alpha original reply",
            None,
            None,
            None,
            None,
        )
        .await
        .expect("append alpha assistant turn");

        let beta_conv = db
            .chat_ensure_workspace_conversation(PROJ_BETA, session_id, None, "gui")
            .await
            .expect("ensure proj-beta conversation");
        db.chat_append_workspace_message(
            beta_conv,
            "u1",
            "user",
            "Beta original prompt",
            None,
            None,
            None,
            None,
        )
        .await
        .expect("append beta user turn");
        db.chat_append_workspace_message(
            beta_conv,
            "a1",
            "assistant",
            "Beta original reply",
            None,
            None,
            None,
            None,
        )
        .await
        .expect("append beta assistant turn");

        // Also seed proj-beta in RAM context so accidental cross-scope writes are caught.
        let mk_entry = |id: &str, role: &str, content: &str| ChatTranscriptEntry {
            id: id.to_string(),
            role: role.to_string(),
            content: content.to_string(),
            timestamp: 1,
            context_files: Vec::new(),
            model_used: None,
            tokens: None,
            thought_signature: None,
            edited_at: None,
        };
        write_ram_history(
            state,
            PROJ_BETA,
            session_id,
            &[
                mk_entry("u1", "user", "Beta original prompt"),
                mk_entry("a1", "assistant", "Beta original reply"),
            ],
        );

        // Edit proj-alpha message u1 in place via handle_tool_call.
        let edited = call_tool_ok(
            state,
            "vox_chat_edit_message_in_place",
            json!({
                "session_id": session_id,
                "project_id": PROJ_ALPHA,
                "repository_id": REPO_ALPHA,
                "message_id": "u1",
                "new_content": "Alpha prompt edited"
            }),
        )
        .await;
        assert_eq!(edited["data"]["session_id"], session_id, "{edited}");
        assert_eq!(edited["data"]["edited_message"]["id"], "u1", "{edited}");
        assert_eq!(
            edited["data"]["edited_message"]["content"], "Alpha prompt edited",
            "{edited}"
        );
        assert!(
            edited["data"]["edited_message"]["edited_at"].is_u64(),
            "{edited}"
        );

        let alpha_after_edit = read_ram_history(state, PROJ_ALPHA, session_id);
        assert_eq!(alpha_after_edit.len(), 2);
        assert_eq!(alpha_after_edit[0].content, "Alpha prompt edited");
        assert_eq!(alpha_after_edit[1].content, "Alpha original reply");

        let beta_ram_after_edit = read_ram_history(state, PROJ_BETA, session_id);
        assert_eq!(beta_ram_after_edit.len(), 2);
        assert_eq!(beta_ram_after_edit[0].content, "Beta original prompt");
        assert_eq!(beta_ram_after_edit[1].content, "Beta original reply");
        assert!(beta_ram_after_edit[0].edited_at.is_none());

        // Regenerate (truncate-only, execute: false) proj-alpha from u1.
        let regen = call_tool_ok(
            state,
            "vox_chat_regenerate",
            json!({
                "session_id": session_id,
                "project_id": PROJ_ALPHA,
                "repository_id": REPO_ALPHA,
                "from_message_id": "u1",
                "prompt_override": "Alpha prompt regenerated",
                "execute": false
            }),
        )
        .await;
        assert_eq!(regen["data"]["session_id"], session_id, "{regen}");
        assert_eq!(
            regen["data"]["replay_prompt"], "Alpha prompt regenerated",
            "{regen}"
        );
        assert_eq!(regen["data"]["removed_turns"], 2, "{regen}");
        assert_eq!(
            regen["data"]["history"]
                .as_array()
                .expect("history array")
                .len(),
            0,
            "{regen}"
        );

        assert!(
            read_ram_history(state, PROJ_ALPHA, session_id).is_empty(),
            "proj-alpha RAM transcript should be truncated after regenerate"
        );

        // proj-beta must remain untouched in both RAM context and VoxDb.
        let beta_ram_after_regen = read_ram_history(state, PROJ_BETA, session_id);
        assert_eq!(beta_ram_after_regen.len(), 2);
        assert_eq!(beta_ram_after_regen[0].content, "Beta original prompt");
        assert_eq!(beta_ram_after_regen[1].content, "Beta original reply");
        assert!(beta_ram_after_regen[0].edited_at.is_none());

        let beta_db_rows = db
            .chat_load_workspace_transcript_turns(PROJ_BETA, session_id, 50)
            .await
            .expect("load proj-beta DB transcript");
        assert_eq!(beta_db_rows.len(), 2);
        assert_eq!(beta_db_rows[0].external_turn_id, "u1");
        assert_eq!(beta_db_rows[0].content_text, "Beta original prompt");
        assert_eq!(beta_db_rows[1].external_turn_id, "a1");
        assert_eq!(beta_db_rows[1].content_text, "Beta original reply");
    });
}
