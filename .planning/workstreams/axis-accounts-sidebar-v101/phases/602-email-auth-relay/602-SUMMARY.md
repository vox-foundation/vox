---
phase: 602-email-auth-relay
plan: "01"
subsystem: email-auth-relay
tags: [email-otp, magic-link, auth-relay, vox-ops, contract, sovereignty]
requires: [601-direct-oauth-google-github]
provides:
  - "Vox-owned contract `contracts/accounts/auth-relay.v1.schema.json` mirrored to `~/dev/vox-ops` and tracked in `vox-repository` federation"
  - "`EmailRelayProvider` (`start_otp`, `verify_code`, loopback `sign_in_magic_link`, `refresh_session`, `revoke_token`) in `vox-account`"
  - "Reference relay server `vox-ops-auth-relay` in `~/dev/vox-ops` enforcing `127.0.0.1` loopback redirects (rejecting `vox://`) and opaque single-use exchange codes"
  - "CLI `--provider email [--code] [--magic-link]` and GUI Settings Email sign-in UI (completely hidden when `VOX_AUTH_RELAY_URL` is unset)"
affects:
  - contracts/accounts/auth-relay.v1.schema.json
  - crates/vox-repository/src/repo_catalog/federation.rs
  - crates/vox-account/src/email_relay.rs
  - crates/vox-account/src/oauth.rs
  - crates/vox-account/src/lib.rs
  - crates/vox-account/tests/email_relay_flows.rs
  - crates/vox-cli/src/commands/auth.rs
  - crates/vox-gui/src/commands/accounts.rs
  - crates/vox-gui/src/main.rs
  - crates/vox-gui/ui/src/
  - crates/vox-gui/ui/e2e/
  - /Users/brbrainerd/dev/vox-ops/crates/vox-ops-auth-relay/
requirements-completed: [AUTH-03, OPS-04]
completed: 2026-12-06
---

# Phase 602 Summary: Email Sign-In via Auth Relay

## What Was Built
1. **Vox-Owned Auth Relay Contract (`contracts/accounts/auth-relay.v1.schema.json`):**
   - Defined `/v1/auth/email/{start,verify,refresh,revoke}` and `GET /v1/auth/email/magic`, explicitly enforcing `http://127.0.0.1:<port>/...` callback URIs for magic links with opaque exchange codes only (zero tokens in URLs or `vox://` schemes).
   - Mirrored byte-for-byte into `~/dev/vox-ops/contracts/accounts/auth-relay.v1.schema.json` and added `contracts/accounts/` to `vox-repository`'s `shared_contracts`.
2. **Vox Account Client + CLI + GUI (`AUTH-03`):**
   - Added `crates/vox-account/src/email_relay.rs` (`EmailRelayProvider`, `EmailRelayConfig`, `EmailChallenge`) and omitted `email_relay` from `available_auth_providers()` whenever `SecretId::VoxAuthRelayUrl` is unset.
   - Wired `vox auth login --provider email [--code ...] [--magic-link]` and remote token revocation on `logout`.
   - Added Tauri commands `start_email_otp`, `verify_email_otp`, and `start_email_magic_link`; updated `AccountsSection.tsx` to hide email UI completely when no relay is configured and render OTP/magic-link forms when configured.
3. **Private Reference Relay (`~/dev/vox-ops/crates/vox-ops-auth-relay`, `OPS-04`):**
   - Implemented `AuthRelayService` and std HTTP/1.1 server (`vox-ops-auth-relay`) with CSPRNG 6-digit OTPs, constant-time code comparison, attempt capping, single-use challenge consumption, `vox://` rejection, 302 loopback code redirects without tokens, refresh token rotation, and revocation.
