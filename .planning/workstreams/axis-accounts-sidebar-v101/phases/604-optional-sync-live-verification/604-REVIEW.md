# Phase 604 / Pre-Merge Milestone `v10.1` Code Review

**Verdict:** `REQUEST CHANGES` (remediated via `--fix` in `604-REVIEW-FIX.md`)

**Scope Reviewed:**
- `/private/tmp/vox-v101-ship` (`origin/main...HEAD`, 152 files)
- `/Users/brbrainerd/dev/vox-ops` (`origin/main...HEAD`, 15 files)

## Findings

### CRITICAL
1. **Duplicate `surfaceDomainForView` import (`crates/vox-gui/ui/src/components/layout/AppShell.tsx:9-11`)** — cherry-pick artifact breaking `tsc --noEmit` (`TS2300`).
2. **Clavis `secrets-parity` drift (`contracts/secrets/managed-env-names.v1.json`)** — missing `VOX_GITHUB_CLIENT_SECRET`, `VOX_GOOGLE_CLIENT_ID`, `VOX_GOOGLE_CLIENT_SECRET`, `VOX_AUTH_RELAY_URL`.
3. **CLI `command_catalog_paths_baseline.txt` & generated docs drift** — missing new `auth/*` and `telemetry/account/*` commands.

### WARNING
4. **`vox ci secret-env-guard` violations in `crates/vox-account/`** — `oauth.rs:569` `json!({ "access_token": ... })`, `email_relay_flows.rs:153` raw `std::env::var("VOX_AUTH_RELAY_URL")`, and test `json!` secret-field literals.
5. **`vox ci operator-env-guard` violations** — `VOX_ACCOUNT`, `VOX_TELEMETRY_SPOOL_DIR` missing from `operator_registry.rs`; `USERNAME` missing from `SYSTEM_ALLOWLIST` (`guards.rs`).
6. **`CrossProcessRefreshLock` unbounded spin (`crates/vox-account/src/refresh.rs:50-57`)** — stale-lock `remove_file` loop lacks `deadline` check before `continue`.
7. **`vox-ops` sync `owner_subject` missing from Postgres DDL & namespace (`sql/002_account_sync_blobs.sql`, `sync.rs`)** — in-memory first-writer-wins owner check not represented in Postgres schema/SQL contract.
8. **`SharedAccountManager` `type_complexity` / line length (`crates/vox-gui/src/commands/accounts.rs:15,462`)**.
9. **Unbounded `BufReader::read_line` line allocation (`vox-ops-auth-relay/src/lib.rs:720,737`)** — cap with `.take(MAX_HEADER_BYTES + 1)` before scanning headers.

### INFO
10. GUI telemetry preview label mentions OTLP (`records` vs `resourceLogs`).
11. `vox auth login --provider email --code` starts a new challenge when `--challenge-id` isn't passed.
12. Deferred daemon restart returns `Ok` when tasks are in flight.
13. Legacy E2E specs seeding `'wide'`/`'default'` work via `normalizeSidebarMode`.
