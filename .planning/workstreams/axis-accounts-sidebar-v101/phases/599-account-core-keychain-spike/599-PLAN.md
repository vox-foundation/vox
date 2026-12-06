# Phase 599: Account Core & Keychain Spike — Execution Plan

**Requirements:** ACCT-01, ACCT-02, ACCT-03, ACCT-04, ACCT-05

## Steps
1. **Spike:** Enable native `keyring` features, add `KeyringTokenStore` + `SecretId`s in `vox-secrets`, replace `sha2` with `vox-crypto` in `vox-oauth-pkce` + add generic `LoopbackListener`, run tests + live keyring spike and record `599-SPIKE.md`.
2. **`vox-config`:** Add `accounts/index.toml` resolution, `VOX_ACCOUNT` override, `in_place_db` support, and traversal validation in `crates/vox-config/src/paths.rs`.
3. **`vox-account`:** Create L3 crate (`VoxAuthProvider`, `LocalOfflineProvider`, `AccountManager`, `ClavisSessionStore`/`MemorySessionStore`, `AccountPrefsStore`) + `account_isolation` integration tests with real `VoxDb`.
4. **`vox-gui`:** Add `VOX_ACCOUNT`/`VOX_DATA_DIR` forwarding and `PersistentDaemon::restart_for_account_switch` + tests.
5. **Verify & Commit:** `rustfmt`, `cargo test` across touched crates, `cargo run -p vox-arch-check`, `rg 'sha2'` check, `599-SUMMARY.md`/`599-VERIFICATION.md`, update `ROADMAP.md`/`STATE.md`, path-scoped commit.
