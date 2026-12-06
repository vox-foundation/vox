---
phase: 602-email-auth-relay
plan: "01"
type: implementation
requirements: [AUTH-03, OPS-04]
---

# Phase 602 Plan: Email Sign-In via Auth Relay

## Tasks
1. Define vox-owned `contracts/accounts/auth-relay.v1.schema.json`, mirror byte-for-byte into `~/dev/vox-ops/contracts/accounts/auth-relay.v1.schema.json`, and register `"contracts/accounts/"` in `vox-repository` federation `shared_contracts`.
2. Implement `crates/vox-account/src/email_relay.rs` (`EmailRelayConfig`, `EmailChallenge`, `EmailRelayProvider`), omit `email_relay` from `available_auth_providers()` when unconfigured, and add `tests/email_relay_flows.rs`.
3. Implement private `~/dev/vox-ops/crates/vox-ops-auth-relay` reference relay server + HTTP/unit tests (`cargo test --offline`).
4. Wire CLI `vox auth login --provider email [--code ...] [--magic-link]` and GUI Tauri (`start_email_otp`, `verify_email_otp`, `start_email_magic_link`) + `AccountsSection` (hidden when relay unconfigured, visible OTP + magic link when configured) + Vitest & Playwright coverage.
5. Verify cross-repo tests, `vox ci standalone-sovereignty`, formatting, and create clean path-scoped commits in both `vox` and `~/dev/vox-ops`.
