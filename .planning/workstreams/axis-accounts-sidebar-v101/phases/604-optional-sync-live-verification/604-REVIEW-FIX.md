# Phase 604 / Pre-Merge Milestone `v10.1` Code Review Fixes

**Status:** All `CRITICAL` and `WARNING` findings from `604-REVIEW.md` resolved and verified.

## Summary of Fixes Applied

1. **Duplicate `surfaceDomainForView` import (`crates/vox-gui/ui/src/components/layout/AppShell.tsx`)** — Removed the duplicate cherry-pick import; verified `pnpm --dir crates/vox-gui/ui typecheck` exits `0`.
2. **Clavis `secrets-parity` & `secrets-contracts` (`contracts/secrets/managed-env-names.v1.json`)** — Regenerated via `vox ci secrets-contracts --write` and verified `vox ci secrets-parity`.
3. **CLI `command_catalog_paths_baseline.txt` & generated SSOT docs** — Regenerated catalog baseline via `UPDATE_CLI_CATALOG_BASELINE=1 cargo test -p vox-cli --test command_catalog_paths_baseline` and command/SSOT docs via `vox ci command-sync --write` + `vox ci ssot-drift`.
4. **`vox ci secret-env-guard` (`crates/vox-account/src/oauth.rs`, `crates/vox-account/tests/email_relay_flows.rs`)** — Replaced `serde_json::json!({ "access_token": access_token })` with typed `GitHubRevokeBody` struct and replaced direct `std::env::var("VOX_AUTH_RELAY_URL")` check in test with `vox_secrets::resolve_env_only(vox_secrets::SecretId::VoxAuthRelayUrl)`.
5. **`vox ci operator-env-guard` (`crates/vox-config/src/operator_registry.rs`, `crates/vox-cli-research/src/ci_helpers/guards.rs`)** — Registered `VOX_ACCOUNT` and `VOX_TELEMETRY_SPOOL_DIR` in `OPERATOR_ENV_REGISTRY` and added `"USERNAME"` to `SYSTEM_ALLOWLIST`.
6. **`CrossProcessRefreshLock` spin guard (`crates/vox-account/src/refresh.rs`)** — Checked `Instant::now() >= deadline` at the top of `AlreadyExists` and only `continue`d immediately when `remove_file` succeeds, otherwise sleeping `POLL_STEP`.
7. **`vox-ops` Postgres sync `owner_subject` (`vox-ops/sql/002_account_sync_blobs.sql`, `vox-ops/crates/vox-ops-auth-relay/src/sync.rs`)** — Added `owner_subject TEXT NOT NULL` to `account_sync.encrypted_blobs` DDL and `PostgresSyncSqlContract::{UPSERT_BLOB_SQL, LIST_BLOBS_SQL}` with `WHERE account_id = $1 AND owner_subject = $2`.
8. **`SharedAccountManager` `type_complexity` (`crates/vox-gui/src/commands/accounts.rs`)** — Introduced `type InnerAccountManager = Arc<AccountManager<ClavisSessionStore>>;` and ran `rustfmt --edition 2024`.
9. **Bounded HTTP header line reads (`vox-ops/crates/vox-ops-auth-relay/src/lib.rs`)** — Added `read_bounded_line` using `.take((max_bytes + 1) as u64)` so requests with oversized/unterminated header lines fail fast with HTTP `400` (`oversized_header_line_without_newline_returns_400`).
10. **Clippy & CI Parity Fixes (`crates/vox-config/src/paths.rs`, `contracts/gui/command-backends.v1.yaml`, `.github/workflows/cr-l8-corpus-feedback.yml`)** — Collapsed nested `if let` in `paths.rs`, classified `accounts`/`telemetry` and removed stale `identity` in `command-backends.v1.yaml`, and added `install-linux-system-deps` (`libdbus-1-dev`) to `scripts-check`.
