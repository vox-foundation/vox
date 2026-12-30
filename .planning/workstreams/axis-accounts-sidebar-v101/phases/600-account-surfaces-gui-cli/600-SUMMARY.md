---
phase: 600-account-surfaces-gui-cli
plan: "01"
subsystem: gui-cli-account-surfaces
tags: [accounts, gui, cli, mcp, sidebar, settings, e2e-mocks]
requires: [598-external-booking-app-sidebar, 599-account-core-keychain-spike]
provides:
  - "Tauri account commands (`get_active_account`, `list_accounts`, `create_local_account`, `switch_account`, `sign_out_account`) replacing legacy `identity.rs`"
  - "CLI `vox auth login|logout|whoami|switch|status` backed by `vox-account` with `--no-browser` and `VOX_ACCOUNT` override"
  - "Pinned sidebar account row (`SidebarAccountMenu.tsx`), clickable `BottomStatusBar` account pill, Settings `AccountsSection.tsx`, and `active_account` in MCP/CLI `explain`"
affects:
  - crates/vox-gui/src/commands/accounts.rs
  - crates/vox-gui/src/main.rs
  - crates/vox-cli/src/commands/auth.rs
  - crates/vox-cli/src/commands/capability_cmds.rs
  - crates/vox-orchestrator-mcp/src/capability_tools.rs
  - crates/vox-gui/ui/src/
  - crates/vox-gui/ui/e2e/
tech-stack:
  added: []
  patterns:
    - "Shared `AccountManager` + `<data_dir>/accounts/index.toml` between GUI Tauri commands and `vox auth` CLI"
    - "Semantic CSS tokens only in `SidebarAccountMenu.tsx` and `Sidebar.tsx` (0 hardcoded hex)"
key-files:
  created:
    - crates/vox-gui/src/commands/accounts.rs
    - crates/vox-cli/tests/auth_accounts_integration.rs
    - crates/vox-gui/ui/src/hooks/useAccounts.ts
    - crates/vox-gui/ui/src/components/layout/SidebarAccountMenu.tsx
    - crates/vox-gui/ui/src/components/surfaces/Settings/AccountsSection.tsx
    - crates/vox-gui/ui/src/components/surfaces/Settings/AccountsSection.test.tsx
  modified:
    - Cargo.toml
    - docs/src/architecture/layers.toml
    - crates/vox-gui/Cargo.toml
    - crates/vox-cli/Cargo.toml
    - crates/vox-gui/src/commands/mod.rs
    - crates/vox-gui/src/main.rs
    - crates/vox-cli/src/commands/auth.rs
    - crates/vox-cli/src/commands/capability_cmds.rs
    - crates/vox-cli/tests/login_alias_tests.rs
    - crates/vox-orchestrator-mcp/src/capability_tools.rs
    - crates/vox-gui/ui/src/lib/transport.ts
    - crates/vox-gui/ui/src/hooks/useWorkspaceIdentity.ts
    - crates/vox-gui/ui/src/components/layout/Sidebar.tsx
    - crates/vox-gui/ui/src/components/layout/BottomStatusBar.tsx
    - crates/vox-gui/ui/src/components/surfaces/Settings/settingsBackends.ts
    - crates/vox-gui/ui/src/components/surfaces/Settings/settingsIndex.ts
    - crates/vox-gui/ui/src/components/surfaces/Settings/SettingsView.tsx
  deleted:
    - crates/vox-gui/src/commands/identity.rs
key-decisions:
  - "Removed `orphan_exempt = true` on `vox-account` in `layers.toml` now that `vox-gui` and `vox-cli` both consume it."
  - "Preserved legacy `vox auth init|unlock|trust|trust-list|untrust|connect` and `vox auth login --vault-url` compatibility alongside multi-account subcommands."
  - "Used existing `Icon.users` for `BottomStatusBar` account pill and Settings `Accounts` navigation item."
requirements-completed: [SIDE-06, SURF-01, SURF-02, SURF-03, E2E-03]
completed: 2026-12-06
---

# Phase 600 Summary: Account Surfaces (GUI + CLI)

## What Was Built
1. **Shared `vox-account` wiring & legacy stub removal:**
   - Added `vox-account` to `vox-gui` and `vox-cli` manifests and removed `orphan_exempt` from `docs/src/architecture/layers.toml`.
   - Replaced legacy `crates/vox-gui/src/commands/identity.rs` (`get_identity_summary`) with `crates/vox-gui/src/commands/accounts.rs` (`get_active_account`, `list_accounts`, `create_local_account`, `switch_account`, `sign_out_account`), restarting the local daemon on `switch_account`.
2. **CLI `vox auth` & capability surfaces:**
   - Upgraded `crates/vox-cli/src/commands/auth.rs` with `Login`, `Logout`, `Whoami`, `Switch`, and `Status` backed by `AccountManager` (`VOX_ACCOUNT` override supported) while retaining Turso `--vault-url` and node-identity compatibility.
   - Surfaced `active_account` in `crates/vox-orchestrator-mcp/src/capability_tools.rs` (`vox_capability_explain` metadata) and `crates/vox-cli/src/commands/capability_cmds.rs`.
3. **GUI Sidebar, Status Bar, Settings & Mocks:**
   - Added `SidebarAccountMenu.tsx` pinned to the bottom of `Sidebar.tsx` (supports both rail and full widths, opens menu for switch/add/settings/sign out).
   - Added clickable `BottomStatusBar` account pill (`bottom-status-bar-account`), `AccountsSection.tsx` in Settings (`settingsBackends.ts`, `settingsIndex.ts`, `SettingsView.tsx`), `useAccounts.ts`, and `transport.ts` wrappers.
   - Updated Vitest specs (`AccountsSection.test.tsx`, `Sidebar.*.test.tsx`, `useWorkspaceIdentity.test.ts`, `transport.test.ts`, `BottomStatusBar.test.tsx`) and Playwright/Tauri harness mocks.

## Verification Highlights
- `cargo test -p vox-cli --test login_alias_tests --test auth_accounts_integration`: 7/7 passed (`cli_auth_commands_share_state_with_gui_and_isolate_db` + 6 CLI parse tests).
- `cargo test -p vox-gui accounts::`: `account_commands_create_switch_list_and_sign_out` passed.
- `cargo test -p vox-orchestrator-mcp --lib capability_tools::`: 7/7 passed.
- `cargo test -p vox-cli --lib commands::capability_cmds::`: 7/7 passed.
- Vitest (7 files updated/added: 73/73 passed + `BottomStatusBar.test.tsx`: 32/32 passed).
- Playwright (`e2e/sidebar-external-booking-app.spec.ts`, `e2e/axis-brand.spec.ts`, `--project=chromium`): 8/8 passed.
