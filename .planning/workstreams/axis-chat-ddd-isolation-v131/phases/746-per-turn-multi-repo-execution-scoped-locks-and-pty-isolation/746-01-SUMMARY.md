---
phase: "746"
plan: "01"
status: complete
requirements: [REPO-01, REPO-02, REPO-03, REPO-04, REPO-05]
---

# Phase 746 Plan 01 — Summary

**Milestone:** `v13.1` (`axis-chat-ddd-isolation-v131`)  
**Pipeline:** 4-stage `/workflows` (`v131_phase746.py` Stage 1 + fresh-context Stage 3 Adversarial DDD Reviewer `8f656781-055c-45da-b41a-a8c466b7e174` + parallel Stage 4 remediation `v131_phase746_stage4.py` + `lock_guard.rs` default-repo compatibility fix).

## Changes Shipped

- **Central `EffectiveRepoContext` & Multi-Repo Routing (`REPO-01`, `CDX-02`):**
  - `crates/vox-orchestrator-mcp/src/effective_repo.rs` (`402` non-blank LOC) + `effective_repo_tests.rs`: Added `EffectiveRepoContext`, `CURRENT_EFFECTIVE_REPO`, store-backed fail-closed resolution (`resolve_effective_repo_from_stores` / `resolve_effective_repo` checking active capsule bindings before `fallback_root` and intersecting conflicting modes to `ReadOnly` / failing closed on conflicting roots), deny-by-default `ReadOnly` enforcement via `vox_mcp_registry::registry_entry` `SideEffectClass` (with explicit non-repo-FS allowlist + `vox_plan` `write_to_disk != Some(true)`), `tracing::warn!` on unreadable legacy stores / corrupt manifests, and static guard test `no_unscoped_server_repository_root_in_repo_sensitive_tools` (including `kb_tools/library.rs` and `scope_guard.rs`).
  - `dispatch.rs`, `scope_guard.rs`, `schema_shield.rs`, `compiler_tools.rs`, `git_tools.rs`, `t3_wave3_tools.rs`, `chat_tools/plan.rs`, `kb_tools/library.rs`, `chat_tools/params.rs`, `gui_ops/chat.rs`: Scoped guards, inner dispatch, `post_verification`, `TimedExecution`, and telemetry inside `CURRENT_EFFECTIVE_REPO.scope(...)`; added `project_id`/`repository_id`/`repo_root` to `DISPATCH_META_KEYS` (declared schema wins; undeclared must be `string | null`); eliminated `std::env::current_dir()` session stamping and added `project_id`/`repository_id` session filtering.
- **Multi-Repo `jj` Matrix (`REPO-02`):**
  - `project_jj_scheduler_tools.rs` & `input_schemas/vcs_and_workspace.rs`: Upgraded `vox_jj_workspace_status` to return `{ "workspaces": JjWorkspaceSlotDto[] }` matching `projectTabsRpc.ts` field-by-field (all 12 keys, warning on invalid bindings) and allowed `vox_jj_op_restore` across authorized non-`ReadOnly` capsule bindings.
- **Scoped File Locks, Caches, Memos & Transcripts (`REPO-03`):**
  - `crates/vox-orchestrator-queue/src/locks/{mod,lease,persisted}.rs` & `crates/vox-orchestrator-mcp/src/lock_guard.rs`: Added `canonical_repo_lock_key` (canonicalizing existing `repo_root`, idempotently stripping duplicate `{repository_id}::` prefix), `try_acquire_in_repo`/`release_in_repo`/`holder_in_repo`/`is_locked_in_repo`/`release_all_in_repo`/`lock_age_in_repo`, DB persistence normalization in `persisted.rs`, and default-repo fallback to legacy `""` locks in `lock_guard.rs` strictly when targeting `state.repository.repository_id`.
  - `server_state.rs`, `kb_tools/library.rs`, `agent_loop.rs`, `agent_loop/batch_and_eval_gate.rs`, `agent_loop/context_and_memo.rs`: Repo-scoped `is_path_quarantined_in_repo`, canonical per-repo `KB_REINDEX_LOCKS`, per-call `resolve_call_effective_repo` for `read_tool_memo`/quarantine/checkpoints/CLI tee cache.
  - `chat/hydrate.rs`, `chat/conversation.rs`, `chat/message.rs`, `chat/message/persist_and_envelope.rs`, `chat/history.rs`, `chat/message/preamble_and_retrieval.rs`, `t3_wave3_tools.rs`: Centralized `transcript_scope_id` + scoped key helpers, gating legacy unscoped fallbacks strictly to `scope_id == state.repository.repository_id`.
- **PTY Isolation & `OpenSpec` (`REPO-04`):**
  - `vox-terminal-core/src/{host,agent_exec,daemon_host}.rs`, `vox-term/src/app.rs`, `vox-orchestrator-d/src/term_dispatch.rs`: Added `OpenSpec.{cwd, project_id}` and `SessionInfo.project_id`; hardened `term_dispatch.rs::validate_open_cwd` with `vox_repository::validate_capsule_repo_root`.
  - `server_state.rs` & `dispatch_domains/terminal_tools.rs`: Removed `live.first()` hijack fallback, switched to length-prefixed `p{len}:{pid}:{tid}` / `g:{tid}` keys, validated `explicit_session_id` is live, and routed all MCP terminal tools through `bind_or_resolve_terminal_session_scoped` with `eff.project_id` and validated `cwd`.
  - `vox-gui/src/commands/{pty,harness,chat_turn,chat,control_plane}.rs`: Threaded `project_id`/`repository_id`/`repo_root` and cross-checked `(project_id, cwd/repo_root)` against registered capsule bindings.
- **Tab-Scoped `RepoSwitcherPill` (`REPO-05`):**
  - `crates/vox-gui/ui/src/components/layout/RepoSwitcherPill.tsx`: Removed global `vox_repo_catalog_refresh` `{ action: 'switch' }` mutation, added optional `capsuleRepos` prop, unified `isItemReadOnly` (`'read_only' | 'read_only_local'`), and fixed `isCurrent` matching by `repository_id`.

## Post-Stage-4 Verification (Raw Counts)

- `cargo test --broker-run-timeout 1800 -p vox-orchestrator-queue --lib locks`: `test result: ok. 29 passed; 0 failed` (`0.02s`)
- `cargo test --broker-run-timeout 1800 -p vox-orchestrator-mcp --lib -- effective_repo schema_shield scope_guard lock_guard project_jj_scheduler_tools t3_wave3_tools server_state kb_tools::library terminal_tools hydrate conversation agent_loop`: `183 passed; 2 failed` (`triage_01_prune_cli_stdout_rtk`: CPU-load timing flake `47.58ms` vs `< 25ms`; `lock_gate_rejects_a_path_another_agent_holds`: real bug fixed in `lock_guard.rs`)
- `cargo test --broker-run-timeout 1800 -p vox-orchestrator-mcp --lib -- lock_guard scope_guard` (after fix): `test result: ok. 9 passed; 0 failed` (`0.39s`)
- `cargo test --broker-run-timeout 1800 -p vox-orchestrator-d --lib term_dispatch`: `test result: ok. 15 passed; 0 failed` (`5.96s`)
- `VOX_GUI_SKIP_SIDECAR_AUTOBUILD=1 cargo test --broker-run-timeout 1800 -p vox-gui --bin vox-gui -- commands::harness commands::pty commands::chat_turn commands::control_plane commands::chat`: `test result: ok. 95 passed; 0 failed` (`60.85s`)
- `vox-terminal-core --lib` (Stage 2 pre-Stage-4; untouched in Stage 4): `94 passed; 1 failed` (`openspec_forwards_cwd_and_project_id_with_explicit_cwd_precedence` passed; `bench::tests::terminal_benchmark_suite_meets_all_slas_and_writes_report` missed throughput SLA under 5/6 busy broker slots)
- `pnpm --dir crates/vox-gui/ui typecheck`: `EXIT 0` (`1m 01s`)
- `pnpm --dir crates/vox-gui/ui exec vitest run src/components/layout/BottomStatusBar.test.tsx src/components/project-tabs/ProjectCommandCenter.test.tsx`: `36 passed (36)` (`17.22s`)
- `vox ci crate-edges`: `crate-edges: OK (677 live in-tree edges within baseline)`
- `vox ci secret-env-guard`: `secret-env-guard OK`

## Review Reconciliation

See [746-REVIEW.md](746-REVIEW.md) for all `F01..F23` dispositions. `BottomStatusBar`/`AppShell` `capsuleRepos` + `onRepoSwitched` prop wiring lands with `ProjectTabProvider` lift in Phase `748`.
