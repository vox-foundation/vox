---
phase: 764-zero-mock-live-daemon-playwright-e2e-and-chaos-closeout
milestone: v13.3
stream: axis-deep-observability-reality-v133
status: verified
completed_reqs: [PROOF-LIVE-01, PROOF-LIVE-02, PROOF-LIVE-03, PROOF-LIVE-04, PROOF-LIVE-05, PROOF-LIVE-06]
---

# Phase 764 Summary

- Built zero-egress scripted OpenAI-compatible LLM loopback server and concurrent 2-repo chaos integration suite in `crates/vox-orchestrator-mcp/tests/scripted_llm_2repo_chaos.rs`.
- Built zero-mock live-daemon Playwright harness (`crates/vox-gui/ui/e2e/live-daemon/liveDaemonHarness.ts`) spawning compiled `target/debug/vox-orchestrator-d` against isolated tempdir `VOX_HOME`, SQLite `VoxDb`, 2 real `.git` repos, and `VOX_MCP_HTTP_RATE_LIMIT_PER_MINUTE: '1000'`.
- Fixed 4 real bugs uncovered ONLY by zero-mock live execution:
  1. `dispatch.rs:232-259`: inherit task-local `CURRENT_EFFECTIVE_REPO` when nested tool calls omit explicit repo selectors.
  2. `effective_repo.rs:366-370`: allow `vox_chat_compaction_set` and `vox_chat_edit_message_in_place` on `ReadOnly` repos.
  3. `queue/drain.rs:161-175` + `complete/success/mod.rs:220-226` + `complete/fail.rs:484-486`: `promote_queued_if_idle` so queued Hopper-dispatched tasks finalize cleanly via `vox_task_complete`, and `sync_hopper_state_for_task` on failure.
  4. `ApprovalsView.tsx:146-159`: default unconfigured scoped project tabs to `'ask'` instead of bleeding the global `getPermissionMode()` singleton.
- Fixed test harness/spec alignment: `scripted_llm_2repo_chaos.rs` `verify_allowlist` now concurrently resolves parked `vox_add_approval_allowlist_entry` (`always_requires_approval: true`), and `axis-deep-observability-live.spec.ts` passes `project_id: 'proj-alpha'` to `vox_chat_history` and `vox_chat_edit_message_in_place`.
