---
phase: 602-email-auth-relay
status: ready
requirements: [AUTH-03, OPS-04]
---

# Phase 602 Context: Email Sign-In via Auth Relay

## Locked Constraints
- **Vox-owned contract, zero `vox -> vox-ops` dependency.** `contracts/accounts/auth-relay.v1.schema.json` lives in `vox` and is mirrored to `~/dev/vox-ops/contracts/accounts/auth-relay.v1.schema.json` with `"contracts/accounts/"` in `vox-repository`'s `shared_contracts`. `vox` builds and runs completely standalone without `vox-ops`.
- **OTP primary + magic-link loopback exchange.** Users can authenticate by entering an email to receive a 6-digit OTP (`POST /v1/auth/email/start` + `POST /v1/auth/email/verify`) or using a magic link that redirects strictly to an RFC 8252 `http://127.0.0.1:<port>/callback?code=...&state=...` loopback endpoint. Access/refresh tokens are NEVER placed in `vox://` or redirect URLs; redirects carry only a single-use opaque `code` + CSRF `state`.
- **Hidden when unconfigured.** When `SecretId::VoxAuthRelayUrl` (`VOX_AUTH_RELAY_URL`) is not configured, `available_auth_providers()` omits `email_relay`, the GUI hides the email sign-in option completely, and `vox auth login --provider email` fails cleanly with setup instructions.
- **Reference relay in `~/dev/vox-ops`.** `crates/vox-ops-auth-relay` implements the contract endpoints cleanly with constant-time code verification, CSPRNG token generation, attempt/TTL bounds, `redirect_uri` loopback enforcement, refresh rotation, and token revocation.
