---
phase: 601-direct-oauth-google-github
status: ready
requirements: [AUTH-01, AUTH-02, AUTH-04, AUTH-05, E2E-02]
---

# Phase 601 Context: Direct OAuth Sign-In (Google & GitHub)

## Locked Constraints
- **No Clerk, no embedded webview OAuth.** Both Google and GitHub open the OS default browser via `vox_oauth_pkce::open_browser` and receive the callback on `vox_oauth_pkce::LoopbackListener` (`127.0.0.1:0`, RFC 8252 §7.3) with RFC 7636 S256 PKCE and strict CSRF `state` verification.
- **GitHub device-flow fallback.** When `--no-browser` is passed (CLI) or browser-less environments request device auth, GitHub uses `https://github.com/login/device/code` and polls `https://github.com/login/oauth/access_token` with `authorization_pending` / `slow_down` handling.
- **Clavis for provider credentials & session tokens.** `GoogleOAuthProvider::from_clavis()` reads `SecretId::VoxGoogleClientId` / `SecretId::VoxGoogleClientSecret`; `GitHubOAuthProvider::from_clavis()` reads `SecretId::VoxGithubClientId` / `SecretId::VoxGithubClientSecret`. Session/refresh tokens remain in the OS keychain via `ClavisSessionStore`.
- **Single-flight refresh across CLI and GUI.** `AccountManager::ensure_fresh_session` coordinates an in-process per-account `tokio::sync::Mutex` and an atomic cross-process file lock `<data_dir>/accounts/<id>/.refresh.lock` (using `OpenOptions::create_new(true)` with stale-lock recovery) so concurrent refreshes issue only one token refresh HTTP call.
- **Revocation & clear re-auth signal.** Signing out (`sign_out_account` / `sign_out_all`) revokes remote tokens best-effort (Google `/revoke`) before removing keychain session material. `invalid_grant` / revoked refresh responses surface `AccountError::ReauthRequired` and GUI/CLI `session_status = "needs_reauth"` prompts instead of failing silently.
