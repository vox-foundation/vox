# Phase 599: Account Core & Keychain Spike - Context

**Gathered:** 2026-12-06
**Status:** Ready for execution

<domain>
## Phase Boundary

Deliver the Phase 599 spike (native OS keychain via `keyring` platform features + generic RFC 8252 `127.0.0.1:0` loopback redirect in `vox-oauth-pkce` routed through `vox-crypto`), plus the L3 `vox-account` core crate, `vox-config` per-account DB/prefs path resolution, in-place adoption of `<data_dir>/vox.db`, Clavis keyring session storage, and daemon restart hook on account switch. Covers ACCT-01, ACCT-02, ACCT-03, ACCT-04, ACCT-05.

</domain>

<decisions>
## Implementation Decisions

### Sign-offs (granted upfront)
- Root `Cargo.toml` enables `keyring = { version = "3", features = ["apple-native", "windows-native", "sync-secret-service"] }`.
- New L3 crate `crates/vox-account` added to `Cargo.toml`, `docs/src/architecture/layers.toml`, and `docs/src/architecture/where-things-live.md`.
- Four new `SecretId`s added in `crates/vox-secrets`: `VoxGithubClientSecret`, `VoxGoogleClientId`, `VoxGoogleClientSecret`, `VoxAuthRelayUrl`.
- Path-scoped commits for Milestone v10.1 files only.

### Storage & Isolation
- First run with no network auto-creates a `LocalOffline` profile and adopts pre-existing `<data_dir>/vox.db` in place (`in_place_db = true`).
- Subsequent/additional accounts store their `vox.db` and `prefs.json` under `<data_dir>/accounts/<account_id>/`.
- `VOX_DB_PATH` still overrides; `VOX_ACCOUNT` overrides the active account without mutating `index.toml`.
- Session/refresh tokens are stored strictly in the OS keychain via `vox_secrets::KeyringTokenStore`, never in plaintext files or `localStorage`.
- Switching accounts restarts `PersistentDaemon` in `vox-gui`.

</decisions>
