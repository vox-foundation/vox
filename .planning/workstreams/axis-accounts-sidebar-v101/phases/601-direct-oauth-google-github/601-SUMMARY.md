---
phase: 601-direct-oauth-google-github
plan: "01"
subsystem: oauth-pkce-refresh-revocation
tags: [oauth, pkce, google, github, device-flow, refresh-lock, playwright]
requires: [599-account-core-keychain-spike, 600-account-surfaces-gui-cli]
provides:
  - "Direct Google OAuth 2.0 PKCE + loopback sign-in, token refresh, and token revocation (`GoogleOAuthProvider`)"
  - "Direct GitHub OAuth PKCE + loopback sign-in, device-flow (`--no-browser`) fallback, and refresh (`GitHubOAuthProvider`)"
  - "Single-flight in-process + cross-process lockfile refresh coordinator (`AccountManager::ensure_fresh_session`) with `NeedsReauth` surfacing"
  - "CLI `vox auth login --provider google|github [--no-browser]`, `logout --all` revocation, and GUI `start_oauth_sign_in` / `list_auth_providers` / `sign_out_all_accounts`"
  - "Playwright E2E `e2e/accounts-flow.spec.ts` (`E2E-02`)"
affects:
  - Cargo.lock
  - crates/vox-oauth-pkce/src/lib.rs
  - crates/vox-account/Cargo.toml
  - crates/vox-account/src/
  - crates/vox-cli/src/commands/auth.rs
  - crates/vox-cli/tests/auth_accounts_integration.rs
  - crates/vox-gui/src/commands/accounts.rs
  - crates/vox-gui/src/main.rs
  - crates/vox-gui/ui/src/
  - crates/vox-gui/ui/e2e/
requirements-completed: [AUTH-01, AUTH-02, AUTH-04, AUTH-05, E2E-02]
completed: 2026-12-06
---

# Phase 601 Summary: Direct OAuth Sign-In (Google & GitHub)

## What Was Built
1. **Browser Launcher & Direct OAuth Core (`vox-oauth-pkce`, `vox-account`):**
   - Exposed `vox_oauth_pkce::open_browser(url)` using `open::that` (re-exported by `vox-account`). Never uses embedded webviews.
   - Added `crates/vox-account/src/oauth.rs` implementing `GoogleOAuthProvider` and `GitHubOAuthProvider` (`VoxAuthProvider`) configured via Clavis `SecretId`s (`VoxGoogleClientId`, `VoxGoogleClientSecret`, `VoxGithubClientId`, `VoxGithubClientSecret`), loopback RFC 8252 PKCE (`LoopbackListener`), GitHub device flow fallback, token refresh with `invalid_grant`/`bad_refresh_token` -> `AccountError::ReauthRequired`, and Google `/revoke` revocation.
   - Added `crates/vox-account/src/refresh.rs` + `AccountManager::{upsert_oauth_account, sign_out_all, mark_reauth_required, session_status, ensure_fresh_session}` with in-process `tokio::sync::Mutex` and cross-process `.refresh.lock` lockfile single-flight synchronization.
   - Added `crates/vox-account/tests/oauth_flows.rs` testing Google loopback PKCE + CSRF state mismatch + revoke, GitHub device flow polling (`authorization_pending`), 5-way concurrent single-flight refresh (1 HTTP request), `ReauthRequired` state transition, and `sign_out_all`.
2. **CLI & GUI Account Surfaces:**
   - Wired `vox auth login --provider google|github [--no-browser]` and best-effort Google token revocation + `--all` cleanup in `crates/vox-cli/src/commands/auth.rs`; added `session_status` & `providers` to `vox auth status`.
   - Added Tauri commands `list_auth_providers`, `start_oauth_sign_in` (loopback PKCE + daemon restart on switch), and `sign_out_all_accounts`, plus `session_status` on `AccountSummaryDto` in `crates/vox-gui/src/commands/accounts.rs` and `main.rs`.
   - Wired `transport.ts`, `useAccounts.ts`, `SidebarAccountMenu.tsx` (re-auth badge), `AccountsSection.tsx` (Google/GitHub sign-in buttons, re-auth alert banner, sign-out-all), and E2E Tauri mocks (`tauriMockShared.ts`, `operatorShellMock.ts`).
   - Created Playwright `e2e/accounts-flow.spec.ts` (`E2E-02`) exercising local profile -> add Google & GitHub -> per-account isolated preference checks across switches -> expired session re-auth prompt -> sign out -> offline local profile.
