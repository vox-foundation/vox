# Phase 746: Per-Turn Multi-Repo Execution, Scoped Locks/Caches & PTY Isolation - Context

**Gathered:** 2026-12-29
**Status:** Ready for planning
**Mode:** Auto-generated (infrastructure phase — autonomous mode)

<domain>
## Phase Boundary

Thread and centrally enforce per-request `EffectiveRepoContext` (`CDX-02`) across chat turns, plans, tasks, file/diff tools, `t3_wave3_tools`, `vox_jj_workspace_status` (`JjWorkspaceSlotDto[]`), and `vox_jj_op_restore`; partition `FileLockManager`, `ServerState` caches/locks/transcripts, and `read_tool_memo` by canonical `(project_id, repository_id)`; bind PTY sessions per `(project_id, chat_thread_id)` removing `live.first()`; and stop `RepoSwitcherPill` from mutating global `.vox/active-repository.json`.
</domain>

<decisions>
## Implementation Decisions

- Enforce `EffectiveRepoContext` centrally at the MCP dispatch execution context layer, validated against registered capsule `repo_bindings`, backed by a static/unit test rejecting unscoped `state.repository.root` reads across repo-sensitive tool modules.
- Return typed `JjWorkspaceSlotDto[]` from `vox_jj_workspace_status` across capsule `repo_bindings` matching `projectTabsRpc.ts`.
- Key `FileLockManager` locks by canonical `(repository_id, canonical_rel_path)` and `read_tool_memo` by `(repository_id, tool_name, canonical_args)`.
- Extend `vox-terminal-core::OpenSpec` and `commands/pty.rs::term_session_open` with optional validated `cwd` + `project_id`, and remove the `live.first()` fallback from `bind_or_resolve_terminal_session`.
- Keep `RepoSwitcherPill` scoped strictly to tab/session target repo state.
</decisions>

<code_context>
## Existing Code Insights

- `crates/vox-orchestrator-mcp/src/server_state.rs:307-335` owns `bind_or_resolve_terminal_session`.
- `crates/vox-orchestrator-mcp/src/t3_wave3_tools.rs:146-176` owns `resolve_repo_root`.
- `crates/vox-gui/src/commands/pty.rs:124-135` owns `term_session_open`.
</code_context>

<specifics>
## Specific Ideas

Zero unauthorized new crate edges; preserve `vox-gui` remote/host classifications.
</specifics>

<deferred>
## Deferred Ideas

None — scoped strictly to `REPO-01..05`.
</deferred>
