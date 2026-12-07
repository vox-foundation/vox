# Phase 599: Account Core & Keychain Spike — Summary

**Completed:** 2026-12-06
**Requirements:** ACCT-01, ACCT-02, ACCT-03, ACCT-04, ACCT-05

## What Changed

- **Keyring & Loopback Spike (`ACCT-04`):**
  - Enabled `keyring = { version = "3", features = ["apple-native", "windows-native", "sync-secret-service"] }` in root `Cargo.toml` (`Cargo.lock` added only `security-framework` and `dbus-secret-service`; zero TLS provider drift).
  - Added `KeyringTokenStore` (`DEFAULT_ACCOUNT_KEYRING_SERVICE = "dev.vox.accounts"`) in `crates/vox-secrets/src/sources/account_keyring.rs` and registered `VoxGithubClientSecret`, `VoxGoogleClientId`, `VoxGoogleClientSecret`, and `VoxAuthRelayUrl` in `crates/vox-secrets/src/spec/{ids.rs,registry/identity.rs}`.
  - Replaced `sha2` in `crates/vox-oauth-pkce` with `vox_crypto::interop_sha256` and added generic RFC 8252 `LoopbackListener` (`127.0.0.1:0`, strict CSRF `state` check, graceful shutdown) in `crates/vox-oauth-pkce/src/loopback.rs`. See `599-SPIKE.md`.
- **Account-Aware Path Resolution (`ACCT-02`, `ACCT-03`, `ACCT-05`):**
  - Updated `crates/vox-config/src/paths.rs` (and `lib.rs` exports) with `is_valid_account_id`, `accounts_dir_in`, `accounts_index_path_in`, `account_dir_in`, `account_db_path_in`, `account_prefs_path_in`, `resolve_active_account_in`, `resolve_default_db_path_in`, `VOX_ACCOUNT` override support, and updated `default_db_path()`.
- **New L3 Crate `crates/vox-account` (`ACCT-01..05`):**
  - Registered in `Cargo.toml`, `docs/src/architecture/layers.toml`, and `docs/src/architecture/where-things-live.md`.
  - Implemented `AccountId`, `AuthProviderKind`, `AccountRecord`, `AccountIndex`, `SessionTokens` (redacted `Debug`), `VoxAuthProvider` + `LocalOfflineProvider`, `SessionSecretStore` (`ClavisSessionStore` + `MemorySessionStore`), `AccountPrefsStore`, and `AccountManager` (in-place adoption of pre-existing `<data_dir>/vox.db` on first run, per-account `<data_dir>/accounts/<id>/`, atomic `index.toml` updates shared across GUI/CLI).
  - Added integration tests in `crates/vox-account/tests/account_isolation.rs` against real `VoxDb`.
- **Daemon Restart on Switch (`ACCT-05`):**
  - Updated `PersistentDaemon` in `crates/vox-gui/src/commands/daemon.rs` to forward `VOX_ACCOUNT` / `VOX_DATA_DIR` and added `restart_for_account_switch(&self)` with in-flight call protection.
