# Phase 600: Account Surfaces (GUI + CLI) - Context

**Gathered:** 2026-12-06
**Status:** Ready for execution

<domain>
## Phase Boundary

Deliver user-facing account management across GUI and CLI: pinned sidebar account row + menu (`SIDE-06`), Settings → Accounts (`SURF-01`), `vox auth login|logout|whoami|switch|status` (`SURF-02`), real active identity replacing `get_identity_summary` everywhere including status bar and MCP/`vox explain` (`SURF-03`), and CLI integration tests (`E2E-03`).

</domain>

<decisions>
## Implementation Decisions

- Remove `crates/vox-gui/src/commands/identity.rs` (`get_identity_summary`) completely and replace all Rust/TS/E2E callers with `get_active_account`, `list_accounts`, `create_local_account`, `switch_account`, and `sign_out_account`.
- Keep `vox auth connect` and `vox auth login --vault-url ...` working seamlessly for Turso vault login while supporting `vox auth login [--provider local|google|github|email]`, `logout`, `whoami [--node] [--json]`, `switch <target>`, and `status [--json]`.
- Render the pinned sidebar account trigger + portaled account menu (`SidebarAccountMenu.tsx`) exclusively with `--color-nav-*` theme tokens (zero hardcoded hex).
- Keep `SettingsView.tsx` edits minimal and surgical around the existing working-tree diff.

</decisions>
