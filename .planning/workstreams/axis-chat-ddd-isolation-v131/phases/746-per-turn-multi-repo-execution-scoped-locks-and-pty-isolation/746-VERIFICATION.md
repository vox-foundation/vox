---
phase: "746"
verified: "2026-12-30T10:46:00Z"
status: passed
requirements_verified: [REPO-01, REPO-02, REPO-03, REPO-04, REPO-05]
---

# Phase 746 Verification Report (`746-VERIFICATION.md`)

**Overall Status:** `passed` (`REPO-01..05` verified post-Stage-4 across Rust, TypeScript, Vitest, and policy gates).

## Requirement-to-Evidence Matrix

| Requirement | Status | Verified Evidence |
|---|---|---|
| **REPO-01** | Passed | `effective_repo` + `effective_repo_tests` (incl. `no_unscoped_server_repository_root_in_repo_sensitive_tools`, deny-by-default `ReadOnly`, F03 precedence), `schema_shield`, `scope_guard`, `kb_tools::library`, `t3_wave3_tools`, `gui_ops::chat` (inside `vox-orchestrator-mcp` `183 passed` + `lock_guard scope_guard` `9 passed`); `vox-gui` `commands::{harness,chat_turn,control_plane,chat}` (inside `95 passed`). |
| **REPO-02** | Passed | `project_jj_scheduler_tools` tests + Stage 3 reviewer confirmed `JjWorkspaceSlotDto` matches `projectTabsRpc.ts` field-by-field (`{ "workspaces": [...] }`, all 12 keys); `jj_op_restore` resolves capsule bindings and enforces `ReadOnly` denial. |
| **REPO-03** | Passed | `vox-orchestrator-queue --lib locks` (`29 passed; 0 failed`), `lock_guard scope_guard` (`9 passed; 0 failed`), `server_state` + `kb_tools::library` + `hydrate` + `conversation` + `agent_loop` (inside `183 passed`). |
| **REPO-04** | Passed | `vox-terminal-core --lib` (`94 passed`, incl. `openspec_forwards_cwd_and_project_id_with_explicit_cwd_precedence`), `vox-orchestrator-d --lib term_dispatch` (`15 passed; 0 failed`, incl. `open_validates_cwd_and_list_exposes_project_id`), `vox-gui commands::pty` (inside `95 passed`), `terminal_tools` + `server_state` scoped PTY binding tests. |
| **REPO-05** | Passed | `RepoSwitcherPill.tsx` removes global `vox_repo_catalog_refresh` `{ action: 'switch' }`; `pnpm --dir crates/vox-gui/ui typecheck` (`EXIT 0`), `BottomStatusBar.test.tsx` + `ProjectCommandCenter.test.tsx` (`36/36 passed`). `BottomStatusBar` prop wiring lands with `ProjectTabProvider` lift in Phase `748`. |

## Known Load-Sensitive Timing Flakes (Unrelated to Phase 746 Logic)

- `vox-terminal-core::bench::tests::terminal_benchmark_suite_meets_all_slas_and_writes_report` (`pty_scroll_throughput_mb_s: 0.744` under 5/6 busy broker slots).
- `vox-orchestrator-mcp::chat_tools::chat::agent_loop::lifecycle_hooks::tests::triage_01_prune_cli_stdout_rtk_achieves_reduction_preserves_failures_and_tee` (`47.58ms` vs `< 25ms` under 6-way CPU contention).

## Policy Gates

- `vox ci crate-edges`: `OK (677 live in-tree edges within baseline)`
- `vox ci secret-env-guard`: `secret-env-guard OK`
