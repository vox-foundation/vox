# Phase 711 Code Review (`711-REVIEW.md`)

**Milestone:** `v12.5` (`cli-gui-parity-v125`)  
**Depth:** `standard`  
**Status:** Fixes applied (Warning 1–4, Info 1); Info 2 documented for follow-up  
**Reviewed Scope:** Milestone `v12.5` core additions/modifications (`approvals.rs`, `tasks.rs`, `cli_gui_parity.rs`, `gui_cli_claims.rs`, `capability_cmds.rs`, `CommandCatalogForm.tsx`, `AgentFlow.tsx`, `Sidebar.tsx`, `ProvenanceHoverPopover.tsx`, `e2e/coderabbit.spec.ts`)

## Findings

### Warnings (4 — ALL FIXED)

1. **`WR-01` — Swallowed daemon RPC error in `vox tasks list`** (`crates/vox-cli/src/commands/tasks.rs:64`)
   - **Issue:** `client.call("orch.hopper.list", json!({})).await.unwrap_or_else(|_| json!({ "items": [] }))` silently hid daemon connectivity/RPC errors behind an empty task list.
   - **Fix Applied:** Propagated error via `.map_err(|e| anyhow::anyhow!("orch.hopper.list failed: {e}"))?`.

2. **`WR-02` — Ignored `--mode` flag in `vox approvals list`** (`crates/vox-cli/src/commands/approvals.rs:78`)
   - **Issue:** `ApprovalsCmd::List { mode: _, json }` accepted `--mode` and silently dropped it without forwarding it to `vox_pending_approvals`.
   - **Fix Applied:** Bound `mode` and included `payload["mode"] = json!(m)` when `Some(m)` is supplied.

3. **`WR-03` — `vox doctor` `cli-gui-parity: graph-coverage` never flagged stale `git_sha`** (`crates/vox-cli/src/commands/diagnostics/doctor/checks_standard/cli_gui_parity.rs:32`)
   - **Issue:** Returned `ok: true` whenever `contracts/reports/graph-coverage.v1.json` existed, even if `source.git_sha` lagged behind `HEAD`.
   - **Fix Applied:** Compares `source.git_sha` against `git rev-parse HEAD` and returns `false` with `STALE` and exact refresh commands on mismatch.

4. **`WR-04` — Missing `stdin_secret` guard in `CommandCatalogForm.handleExecute`** (`crates/vox-gui/ui/src/components/CommandCatalogForm.tsx:288`)
   - **Issue:** Guarded `interactive_tty` and `long_lived_daemon`, but omitted `stdin_secret`, risking hung/failed Catalog runs for secret-input commands.
   - **Fix Applied:** Added `if (profile === 'stdin_secret')` guard directing users to `Settings -> Secrets` or `vox secrets` in `Scriptorium Console`.

### Info (2 — 1 FIXED, 1 NOTED)

1. **`IN-01` — Per-file regex compilation in `gui_cli_claims.rs`** (`crates/vox-cli/src/commands/ci/gui_cli_claims.rs:112-265`)
   - **Issue:** Five `Regex::new(...)` calls executed inside `scan_gui_source` and `check_exec_invocation` on every scanned GUI source file.
   - **Fix Applied:** Hoisted all five regexes to `std::sync::LazyLock<Regex>` statics.

2. **`IN-02` — Stale E2E spec for retired `coderabbit` surface** (`crates/vox-gui/ui/e2e/coderabbit.spec.ts`)
   - **Issue:** Still asserts heading `CodeRabbit Code Review Sweep`, which was retired and redirected to `policies` in Phase 707 (`e2e/cli-gui-parity.spec.ts` now tests the redirect).
   - **Status:** Noted (left untouched to avoid unrequested test deletions).

## Verification Plan After Fixes

- `rustfmt --edition 2024` on touched `.rs` files
- `cargo test --broker-run-timeout 900 -p vox-cli --lib -- approvals tasks gui_cli_claims docs_cli_claims`
- `pnpm --dir crates/vox-gui/ui typecheck`
- `pnpm --dir crates/vox-gui/ui exec vitest run src/components/CommandCatalogForm.test.tsx`
- `VOX_GUI_SKIP_SIDECAR_AUTOBUILD=1 cargo check --broker-run-timeout 900 -p vox-gui`
