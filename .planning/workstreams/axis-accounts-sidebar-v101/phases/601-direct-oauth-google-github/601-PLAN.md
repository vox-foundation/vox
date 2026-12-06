---
phase: 601-direct-oauth-google-github
plan: "01"
type: implementation
requirements: [AUTH-01, AUTH-02, AUTH-04, AUTH-05, E2E-02]
---

# Phase 601 Plan: Direct OAuth Sign-In (Google & GitHub)

## Tasks
1. Expose `vox_oauth_pkce::open_browser(url: &str)` using `open::that`.
2. Extend `vox-account` with:
   - `oauth.rs`: `GoogleOAuthProvider` & `GitHubOAuthProvider` (`VoxAuthProvider`), RFC 8252 loopback PKCE + `wiremock`-testable endpoint overrides, GitHub device-flow fallback, token refresh, and token revocation.
   - `refresh.rs` & `manager.rs`: `upsert_oauth_account`, `sign_out_all`, `session_status`, `ensure_fresh_session` (single-flight in-process + cross-process lockfile).
   - `tests/oauth_flows.rs`: Google loopback PKCE, state mismatch rejection, GitHub loopback + device flow (`authorization_pending`), 5-way single-flight concurrent refresh hitting mock endpoint once, `invalid_grant` -> `ReauthRequired`, revocation & `sign_out_all`.
3. Wire `crates/vox-cli/src/commands/auth.rs` for `--provider google|github`, `--no-browser`, `--all` logout revocation, and `session_status`/`providers` in `status`.
4. Wire `crates/vox-gui/src/commands/accounts.rs`, `main.rs`, `transport.ts`, `useAccounts.ts`, `SidebarAccountMenu.tsx`, `AccountsSection.tsx`, and E2E Tauri mocks for Google/GitHub sign-in, re-auth prompts, and sign-out-all.
5. Add Playwright E2E spec `crates/vox-gui/ui/e2e/accounts-flow.spec.ts` (`E2E-02`: local offline profile -> add OAuth account -> switch + isolation check -> sign out -> offline).
6. Run Rust tests (`vox-oauth-pkce`, `vox-account`, `vox-cli`, `vox-gui`), Vitest, Playwright, and `vox-arch-check`; document and commit Phase 601.
