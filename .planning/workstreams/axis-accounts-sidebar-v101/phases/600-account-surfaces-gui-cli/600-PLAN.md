# Phase 600: Account Surfaces (GUI + CLI) — Execution Plan

**Requirements:** SIDE-06, SURF-01, SURF-02, SURF-03, E2E-03

## Steps
1. **Rust Backend (`vox-gui`):** Add `vox-account` dep to `vox-gui` and `vox-cli`; remove `orphan_exempt` on `vox-account` in `layers.toml`; create `commands/accounts.rs` (`get_active_account`, `list_accounts`, `create_local_account`, `switch_account`, `sign_out_account`) + unit tests; delete `commands/identity.rs`.
2. **CLI & MCP (`vox-cli`, `vox-orchestrator-mcp`):** Upgrade `vox auth` (`login`, `logout`, `whoami`, `switch`, `status`), update `login_alias_tests.rs`, add `tests/auth_accounts_integration.rs` (`E2E-03`), surface `active_account` in `vox_capability_explain` / `vox explain`.
3. **GUI (`crates/vox-gui/ui`):** Update `transport.ts`, add `hooks/useAccounts.ts`, update `hooks/useWorkspaceIdentity.ts`, add `SidebarAccountMenu.tsx` + wire into `Sidebar.tsx`, add clickable account pill in `BottomStatusBar.tsx`, add `AccountsSection.tsx` in `SettingsView.tsx`, update all unit tests and E2E mocks (`tauriMockShared.ts`, `operatorShellMock.ts`, etc.).
4. **Verify & Commit:** Zero `get_identity_summary` matches, zero hex in Sidebar/SidebarAccountMenu, `rustfmt`, Cargo tests (`vox-cli`, `vox-orchestrator-mcp`, `vox-gui`), Vitest, Playwright, docs, path-scoped commit.
