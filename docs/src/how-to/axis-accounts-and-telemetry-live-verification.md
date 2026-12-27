---
title: "Axis accounts, auth relay, and pseudonymous telemetry verification"
description: "Live end-to-end verification runbook covering Google OAuth PKCE, GitHub OAuth and device flow, email auth relay, encrypted sync, and vox-ops Postgres telemetry attribution."
category: "How-To Guides"
status: "current"
topic: "telemetry"
domain: "security"
authorship: "llm-assisted"
authorship_model: "gemini-3.1-pro"
schema_type: "HowTo"
code_anchors:
  - "crates/vox-secrets/src/spec/registry/identity.rs"
  - "contracts/accounts/sync.v1.schema.json"
  - "crates/vox-gui/src/main.rs"
  - "contracts/cli/command-registry.yaml"
  - "contracts/config/env-vars.v1.yaml"
---

# Axis accounts, auth relay, and pseudonymous telemetry verification

<!-- kb:summary -->
Step-by-step live verification runbook for Vox Axis multi-account sign-in, isolated per-account storage, optional encrypted sync, and pseudonymous telemetry attribution across public `vox` and private `vox-ops`. Covers Clavis OAuth configuration for Google and GitHub, starting `vox-ops-auth-relay` for email OTP/magic-link sign-in, confirming daemon restarts and account switches in both GUI and CLI, previewing and uploading opt-in `tsub_<32hex>` telemetry batches, and inspecting `telemetry.events_raw` in fenced PostgreSQL 17.
<!-- /kb:summary -->

## 1. Prerequisites (Bundled Build & Clavis Configuration)

1. Build or install the bundled desktop GUI and CLI (`vox` and `vox-gui`) plus the optional private `vox-ops-auth-relay` binary.
2. Set OAuth / relay configuration via Clavis environment variables or vault entries (`crates/vox-secrets/src/spec/registry/identity.rs`):
   - **Google PKCE:** `VOX_GOOGLE_CLIENT_ID` (and `VOX_GOOGLE_CLIENT_SECRET` if required by your Google desktop/web client). Register `http://127.0.0.1` loopback redirect URIs (RFC 8252).
   - **GitHub PKCE / Device Flow:** `VOX_GITHUB_CLIENT_ID` (and optional `VOX_GITHUB_CLIENT_SECRET`); ensure Device Flow is enabled in the GitHub OAuth/GitHub App settings for `--no-browser`.
   - **Email Relay (optional):** `VOX_AUTH_RELAY_URL` pointing to `vox-ops-auth-relay` (omitting it hides Email sign-in in GUI Settings).
   - **Telemetry Ingest (optional):** `VOX_TELEMETRY_UPLOAD_URL` and `VOX_TELEMETRY_UPLOAD_TOKEN`.

## 2. Live Sign-In & Multi-Account Isolation Verification

### A. First-Run Local Offline Profile

```bash
vox auth whoami --json
vox auth status
```

Confirm `provider = "local_offline"` and `in_place_db = true` pointing to `<data_dir>/vox.db`. Verify the bottom sidebar account row and bottom status bar pill display the same profile name.

### B. Direct Google & GitHub OAuth (System Browser)

1. From **Settings → Accounts**, click **Google (System Browser PKCE)** or run:
   ```bash
   vox auth login --provider google
   ```
2. Complete consent in the system browser; verify loopback `127.0.0.1` callback closes cleanly, `vox auth whoami` and GUI Sidebar show the Google account, and tokens exist only in the OS keychain (never plaintext in `<data_dir>/accounts/index.toml`).
3. Repeat for GitHub via browser (`vox auth login --provider github`) or headless device flow (`vox auth login --provider github --no-browser`).
4. Confirm per-account `VoxDb` isolation by creating a preference or conversation in one account, switching back to the local profile in GUI or via `vox auth switch` (passing `local`), and confirming the other account's state is absent.

### C. Email OTP & Loopback Magic-Link via `vox-ops-auth-relay`

```bash
# In ../vox-ops (default bind 127.0.0.1:8788):
cargo run --bin vox-ops-auth-relay

# With VOX_AUTH_RELAY_URL=http://127.0.0.1:8788:
vox auth login --provider email --email operator@example.com
```

Verify OTP entry signs into an isolated `email_relay` account, and `--magic-link` redirects strictly to `http://127.0.0.1:<port>/callback?code=...&state=...` without embedding access or refresh tokens in URLs or `vox://` schemes.

## 3. Telemetry Consent, Pseudonymous Attribution & `vox-ops` Postgres Check

1. In **Settings → Telemetry**, enable attribution for the active account (`tsub_<32hex>`) and confirm **Preview upload** (`vox telemetry preview --format json`) displays `account_subject_id` matching the Settings card while excluding emails and OAuth subjects.
2. Enqueue a test event, switch telemetry consent to `cloud` (`vox telemetry consent grant`), and upload (`vox telemetry upload`).
3. Verify `telemetry.events_raw` in `vox_ops` Postgres contains the row with `account_subject_id ~ '^tsub_[0-9a-f]{32}$'`, and verify rotating the ID or running `vox telemetry consent deny` empties all pending spool files.

## 4. Optional Client-Side Encrypted Sync Verification

Keep sync off by default (`sync_enabled = false`). After opting an account into encrypted sync via `contracts/accounts/sync.v1.schema.json`, confirm pending files on disk under `<data_dir>/accounts/<id>/sync-outbox/` contain `cipher = "chacha20poly1305-v1"` ciphertext, inspect `GET /v1/sync/blobs?account_id=<id>` on `vox-ops-auth-relay`, and verify toggling sync off immediately halts outbound requests.

## Live Reference (Auto-Synced)

<!-- openwiki:auto:start id="env-vars:VOX_ACCOUNT" -->
| Env Var | Description | Default / Notes |
|---|---|---|
| `VOX_ACCOUNT_ID` | TODO | kind: `string` · owner: `vox-secrets` |
<!-- openwiki:auto:end -->
