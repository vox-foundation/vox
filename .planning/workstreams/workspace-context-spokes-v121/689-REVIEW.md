---
phase: "689"
milestone: "v12.1"
workstream: "workspace-context-spokes-v121"
reviewed: "2026-12-25T11:34:00Z"
depth: "standard"
status: "clean"
files_reviewed: 72
findings:
  critical: 0
  warning: 0
  info: 0
  total: 0
resolved_in_fix_pass: 5
---

# Phase 689 / Milestone v12.1 + Build-Broker Hardening — Code Review Report

**Reviewed:** 2026-12-25
**Scope:** 72 code/policy files — Milestone `v12.1` (Phases 684–689: Workspace-Aware Polyglot Context, Honest Spoke Routing & Multi-Language Oratio; 48 Rust files, 12 GUI TypeScript/TSX files) + P0/P1 Build-Broker Hardening (12 tracked files across `vox-build-queue`, `vox-cargo-shim`, and contributor/agent policies), plus workstream planning artifacts.
**Fix Pass (`--fix`):** All 5 findings (1 Critical, 4 Warnings) identified during the initial pass were fixed, formatted (`rustfmt --edition 2024`), and re-verified with zero remaining findings (`status: clean`).

## Resolved Findings (`--fix` Pass)

### CR-01 (Critical — Resolved): `exec_real` inherited custom termination signal handlers
- **File:** `crates/vox-cargo-shim/src/main.rs`, `crates/vox-build-queue/src/resolve.rs`
- **Issue:** Installing `SIGINT`/`SIGTERM`/`SIGHUP` signal handlers unconditionally before `exec_real()` caused bypass/passthrough `cargo` children to inherit non-default signal disposition across `execve` (POSIX preserves ignored signals or interferes with child shutdown semantics).
- **Fix:** Moved `install_termination_signal_handlers()` into `run_global` only, added `restore_default_termination_signals()` in `vox-build-queue::resolve`, and called it inside `exec_real()` before `Command::exec()`. Added unit test verifying handler install/restore behavior.

### WR-01 (Warning — Resolved): Stage A `coalesce::try_follow_inflight` ignored termination signals & `SlotMeta.started_ms` recorded pre-queue arrival
- **File:** `crates/vox-build-queue/src/coalesce.rs`, `crates/vox-build-queue/src/global.rs`, `crates/vox-cargo-shim/src/main.rs`
- **Issue:** Followers waiting on an in-flight identical build in Stage A did not check `received_termination_signal()`, and `SlotMeta.started_ms` was captured before waiting for the global slot instead of at actual slot acquisition time.
- **Fix:** Checked `received_termination_signal()` in `try_follow_inflight` (returning cleanly so `main.rs` exits with `128 + sig`) and stamped `started_ms = now_ms()` inside `write_slot_meta` when `started_ms == 0`.

### WR-02 (Warning — Resolved): `slot_aware_build_jobs` under-counted active slots when `slot_0` was free
- **File:** `crates/vox-cargo-shim/src/main.rs`
- **Issue:** Computing active slot count as `busy + 1` from a single wait loop could under-report concurrent active holders if an earlier slot released out of order.
- **Fix:** Switched to `inspect_active_slots(&root, n).len().max(1)` after acquiring the slot so `CARGO_BUILD_JOBS` reflects the true active holder count.

### WR-03 (Warning — Resolved): `effective_target_dir` workspace detection matched comments containing `[workspace]`
- **File:** `crates/vox-build-queue/src/resolve.rs`
- **Issue:** `.contains("[workspace]")` could falsely classify a manifest with a commented `[workspace]` string as a standalone workspace root.
- **Fix:** Narrowed check to `.lines().any(|l| l.trim() == "[workspace]")`.

### WR-04 (Warning — Resolved): `clippy::useless_format` in `oratio_tools.rs`
- **File:** `crates/vox-orchestrator-mcp/src/oratio_tools.rs:289,325`
- **Issue:** Two `format!("{e}")` calls on `String` errors in `oratio_tools.rs` triggered `clippy::useless_format`.
- **Fix:** Replaced `format!("{e}")` with `e`.

## Post-Fix Verification Receipts

- `cargo test --manifest-path crates/vox-cargo-shim/Cargo.toml`: **34 passed; 0 failed** (6 suites, 0.50s)
- `cargo clippy --manifest-path crates/vox-cargo-shim/Cargo.toml --all-targets -- -D warnings`: **0 warnings**
- `cargo test -p vox-build-queue --lib --offline`: **53 passed; 0 failed** (0.31s)
- `cargo clippy -p vox-build-queue --all-targets --offline -- -D warnings`: **0 warnings**
- Release binaries rebuilt and atomically installed to `~/.vox/build-broker/bin/{cargo,vox-broker}`
- `cargo check --offline -p vox-orchestrator-mcp --features vox-orchestrator-mcp/oratio-rerank`: **exit 0** (0 warnings in v12.1 files)
- `v12.1` targeted Rust suite (7 crates): **39 passed; 0 failed** (`vox-orchestrator-types` 6/6, `vox-repository` 1/1, `vox-config` 1/1, `vox-speech + compiler-rerank` 9/9, `vox-plugin-speech` 2/2, `vox-orchestrator` 4/4, `vox-orchestrator-mcp + oratio-rerank` 16/16 including 7-scenario matrix)
- `vox-ml-cli`: `cargo check --offline -p vox-ml-cli` **exit 0** (0 warnings)
- `vox-arch-check`: **0 violations** in v12.1 and build-broker crates
- `crates/vox-gui/ui`: Vitest **94/94 passed**, `typecheck` **0 errors** in v12.1 touched files
- Prior 3-cycle cross-model Doubt-Driven audit (OpenAI Codex CLI `gpt-6-luna`): 19 findings fixed; clean STOP recorded in `DOUBT-RECONCILIATION.md`.
- Honest residual: `vox-gui` Rust binary compile skipped locally because `target/release/{vox,vox-ml-cli}-aarch64-apple-darwin` sidecars are absent (`crates/vox-gui/build.rs` triggers a release autobuild); covered in CI.
