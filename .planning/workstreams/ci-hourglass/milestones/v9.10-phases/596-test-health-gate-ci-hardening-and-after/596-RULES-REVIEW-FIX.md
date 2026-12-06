---
phase: 596-test-health-gate-ci-hardening-and-after
fixed_at: 2026-12-05
status: passed
findings_fixed:
  critical: 7
  warning: 6
  info: 1
total_fixed: 14
---

# Rules & Hook Enforcement Fix Report (`596-RULES-REVIEW-FIX`)

Applied fixes for all `7` Critical findings, all `6` Warning findings, and `1` Info item from [596-RULES-REVIEW.md](596-RULES-REVIEW.md), plus remote PR `#760` CI/Docs Quality failures.

## Fixes Applied

### Review Findings (`596-RULES-REVIEW`)

1. **C1 — Companion Retired Surfaces (`docs/src/contributors/agent-policy-companion-2026.md`)**
   - Switched table separator pipe formatting (`| --- | --- | --- |`, clearing `MD060`) and replaced raw retired-symbol listings under `## Retired Surfaces (Reference)` with authoritative references to `contracts/documentation/retired-symbols.v1.yaml` and `AGENTS.md#retired-surfaces`, clearing both `vox ci retired-symbol-check` and `vox audit docs --check-drift`.
2. **C2 — Build Broker Compliance (`.agents/cargo-safety.md`)**
   - Removed `$env:CARGO_TARGET_DIR`, direct `.cargo\bin\cargo.exe` broker-bypass, and `--workspace` clippy examples; replaced with `PATH`-resolved `cargo` + crate-scoped `cargo clippy -p <crate> -- -D warnings`.
3. **C3 & W2 — Scoped `.cursor/rules/*.mdc` (`alwaysApply: false` + `globs:`)**
   - Updated `.cursor/rules/build-environment.mdc`, `ci-runner-convention.mdc`, `cross-platform-source-hygiene.mdc`, `voxlang-first-automation.mdc`, `documentation-policy.mdc`, `data-storage-policy.mdc`, `secrets-policy.mdc`, and `retired-surfaces.mdc` to `alwaysApply: false` with targeted `globs:`, crate-scoped verification commands, and aligned `AGENTS.md` headings.
4. **C4 & I1 — Hardened Scope Hook & Tests (`scripts/ci/test-scope-hook.mjs`, `scripts/ci/test-scope-hook.test.mjs`)**
   - Enforced leading-segment-only `FULL=1`/`CI=1` bypass, recursive wrapper unwrapping (`env`, `command`, `exec`, `time`, `nice`, `nohup`, `timeout`, `lockf`, `flock`, `bash -c`, `sh -c`, `pwsh -Command`), `node -e`/`python -c` inline subprocess spawn checks (`exec`, `execSync`, `spawn`, `spawnSync`, `system`, `popen`, `run`, `subprocess.*`), `+toolchain`/global cargo flags, `check|build|doc|t|c|b` + `--all`, `./target/debug/vox`/`cargo run`/`vox-dev.{sh,ps1}`, `isVitestArgsUntargeted` (`--dir=`, `run test`, `--bail 1`), `timeout`-before-`lockf`/`flock`, `Arguments.command` extraction, and Cursor `{ block: true, reason }` deny responses. Expanded unit tests (`6/6` passing).
5. **C5 — Cross-Harness Shell Matchers (`.claude/settings.json`, `.cursor/hooks.json`, `.agents/hooks.json`)**
   - Expanded `PreToolUse`/`preToolUse` matchers to cover `Bash|mcp__.*__(ctx_)?shell`, `Shell|Bash|mcp__.*__(ctx_)?shell`, and `run_command|ctx_shell|shell|ctx_execute|mcp__.*__(ctx_)?shell|call_mcp_tool`.
6. **C6 & W5 — `AGENTS.md` Core Guardrails & Budget (`AGENTS.md`)**
   - Restored session-critical guardrails (including `'always-loaded policy surface'` anchor required by `docs-astro/tests/build-output/repo-docs.spec.ts`, `Swatinem/rust-cache` / `setup-node` `main`-only cache policy, `workflow-concurrency-guard`, 30m/180m caps, no quarantine, crypto/secret rules, `layers.toml`, grammar unification, and worktree isolation) within `68` lines / `11,617` bytes.
7. **C7 — CI & Test Health Gate Wiring (`.github/workflows/ci.yml`, `scripts/ci/test-health.mjs`, `docs/agents/workflow-script-allowlist.txt`)**
   - Wired `node --test scripts/ci/test-scope-hook.test.mjs` into `.github/workflows/ci.yml`, added `ciRunsScopeHookTests` enforcement to `scripts/ci/test-health.mjs`, and allowlisted `scripts/ci/test-health.mjs` + `scripts/ci/test-scope-hook.test.mjs` in `docs/agents/workflow-script-allowlist.txt`.
8. **W1 — OS-Neutral `GEMINI.md`**
   - Removed Windows-only assumption, archive links, `.cursor/rules/retired-surfaces.mdc` cross-reference, and fixed `AGENTS.md` anchor.
9. **W3 — `.agents/toestub-check.md`**
   - Replaced retired `toestub_self_apply.ps1` reference with `vox ci toestub-scoped` / `cargo run -p vox-code-audit --bin toestub -- <PATH>`.
10. **W4 — Worktree Isolation Clarity (`docs/agents/governance.md`)**
    - Documented `target/ws-<slug>` workstream isolation alongside `.cargo/config.toml` `relative = true`.
11. **W6 — Playwright Runner Pin (`.github/workflows/vox-mental-tracker.yml`)**
    - Pinned `playwright` job (`runs-on: ubuntu-24.04`) so Chromium installation avoids `ubuntu26.04-x64` mismatch.

### Additional PR `#760` Remote CI Fixes

- **Clippy (`crates/vox-cli/tests/it/pm_lifecycle_integration.rs`, `crates/vox-cli/tests/it/test_governance.rs`):** Switched `PM_WORKDIR_GUARD` from `std::sync::Mutex` to `tokio::sync::Mutex::const_new(())` (`.lock().await`, clearing `clippy::await_holding_lock`) and unwrapped inner `mod test_governance` in `test_governance.rs` (clearing `clippy::module_inception`).
- **Docs Drift Baseline Alignment (`14` files under `docs/src/adr/` and `docs/src/architecture/`):** Updated `23` consolidated integration test paths moved in Phases 592–593 (`tests/it/*.rs`, `crates/vox-arch-check/tests/static_contracts/wire_format_golden.rs`, `crates/vox-cli/tests/static_contracts/distribution_tier_bundle_xref.rs`) so `vox audit docs --check-drift` reports `0` new deficits.

## Verification

- `node --test scripts/ci/test-scope-hook.test.mjs`: `6/6` passed.
- `node scripts/ci/test-health.mjs --check`: `test-health --check OK (composite=55.6/100)`.
- `wc -l -c AGENTS.md`: `68` lines, `11617` bytes.
- `cargo clippy -p vox-cli --tests --locked -- -D warnings`: passed (`0` warnings/errors).
- `cargo test -p vox-cli --test it --locked pm_lifecycle_integration`: `6 passed; 0 failed`.
- `cargo test -p vox-cli --test it --locked test_governance`: `4 passed; 0 failed`.
- `cargo test -p vox-arch-check --test static_contracts --locked`: `26 passed; 0 failed`.
- `cargo test -p vox-cli --test ci_workflow_contract --locked`: `35 passed; 0 failed`.
- `vox audit docs --check-drift`: passed (`Active ratcheted/baselined deficits: 886, Resolved: 32, Expired suppressions: 0`).
- `vox ci check-docs-ssot`, `vox ci check-links` (`9513` links), `vox ci retired-symbol-check`, `vox ci workflow-scripts`, `vox ci toolchain-workflow-lint`, `vox ci workflow-concurrency-guard`, `vox ci ssot-drift`, `vox ci cache-key-lint`, `vox-doc-pipeline --lint-only --paths contributors/agent-policy-companion-2026.md`: all passed.
