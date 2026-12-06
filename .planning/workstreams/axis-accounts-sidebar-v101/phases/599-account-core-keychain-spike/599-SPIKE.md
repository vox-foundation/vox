# Phase 599 Spike Report — Native Keyring & Dynamic-Port Loopback

**Date:** 2026-12-06
**Status:** Passed (all gates green)

## 1. Native OS Keychain (`keyring` platform features)
- Enabled `features = ["apple-native", "windows-native", "sync-secret-service"]` on `keyring = "3"` in root `Cargo.toml`.
- `Cargo.lock` added only `security-framework` and `dbus-secret-service` — zero new TLS providers (`ring`/`aws-lc-rs` unchanged).
- Executed `cargo test -p vox-secrets -- --ignored keyring_native_roundtrip_spike --nocapture`:
  - `test sources::account_keyring::tests::keyring_native_roundtrip_spike ... ok` (0.31s, macOS Keychain write → read-back verify → delete → confirm `NoEntry`).
- Full `cargo test -p vox-secrets`: `130 passed; 0 failed; 1 ignored` + `1 passed` (`mcp_http_network_specs`) + `4 passed` (`vox_vault_tests`).

## 2. Dynamic-Port RFC 8252 Loopback & Crypto Compliance (`vox-oauth-pkce`)
- Replaced direct `sha2` dependency in `crates/vox-oauth-pkce` with `vox_crypto::interop_sha256` (`rg 'sha2' crates/vox-oauth-pkce` → 0 matches).
- Added generic `LoopbackListener` (`127.0.0.1:0`) in `crates/vox-oauth-pkce/src/loopback.rs` with strict `state` CSRF enforcement.
- Executed `NO_PROXY="127.0.0.1,localhost" cargo test -p vox-oauth-pkce`:
  - `21 passed; 0 failed` including `google_loopback_callback_roundtrip`, `github_loopback_callback_roundtrip`, `rejects_missing_state`, `rejects_wrong_state`, `surfaces_provider_error_param`, `times_out_when_no_callback_arrives`, and `rfc7636_appendix_b_sha256_vector_matches`.
  - Note: in proxy environments (`HTTP_PROXY` set), loopback test HTTP clients must configure `.no_proxy()` (applied in `loopback.rs` tests).
