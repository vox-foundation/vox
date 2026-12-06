---
phase: 596-test-health-gate-ci-hardening-and-after
reviewed: 2026-12-05
depth: standard
scope: "AGENTS.md, GEMINI.md, CLAUDE.md, .cursor/rules/*.mdc, .agents/*.md, .claude/settings.json, .cursor/hooks.json, .agents/hooks.json, scripts/ci/test-scope-hook.*"
findings:
  critical: 7
  warning: 6
  info: 1
  total: 14
status: issues_found
---

# Rules & Hook Enforcement Code Review (`596-RULES-REVIEW`)

**Reviewed:** 2026-12-05 · standard depth · scope: root agent policies, IDE overlays, `.cursor/rules/*.mdc`, `.agents/*.md`, hook manifests, and `scripts/ci/test-scope-hook.{mjs,test.mjs}`.

## Critical Findings (`7`)

| # | Location | Finding |
|---|---|---|
| C1 | `docs/src/contributors/agent-policy-companion-2026.md:80-82` | ASCII `->` arrows in bulleted retired-symbol pairs lack `Retired` prefix, risking `vox ci retired-symbol-check` failure on `docs/src/`. |
| C2 | `.agents/cargo-safety.md:22-34` | Example sets `$env:CARGO_TARGET_DIR`, bypasses the build broker via `& "$env:USERPROFILE\.cargo\bin\cargo.exe"`, and runs `cargo clippy --workspace`. |
| C3 | `.cursor/rules/build-environment.mdc:3,28,42` | Sets `alwaysApply: true` globally and instructs `cargo check/build/test --workspace` directly contradicting scoped local verification. |
| C4 | `scripts/ci/test-scope-hook.mjs` | Whole-command `/(?:FULL|CI)=1/` substring bypass, missing launcher unwrapping (`env`, `command`, `exec`, `time`, `nice`, `timeout`, `sh -c`, `pwsh -Command`), misses `node -e`/`python -c` spawning workspace runs, misses `+toolchain`/global cargo flags, misses `check|build|doc|t|c|b` and `--all`, misses `./target/debug/vox` / `cargo run -p vox-cli -- ci pre-push --full` / `scripts/vox-dev.*`, misses `--dir=...` / `run test` / `--bail 1` in `isUntargetedVitestSegment`, misses `flock` and `lockf ... local-ci.lock timeout ...`, and omits Cursor `{ block: true, reason }` payload fields. |
| C5 | `.claude/settings.json`, `.cursor/hooks.json`, `.agents/hooks.json` | Hook tool-name matchers miss alternate shell tools (`mcp__.*__(ctx_)?shell`, `ctx_execute`, `call_mcp_tool`) and `extractCommand` omits `Arguments.command`. |
| C6 | `AGENTS.md` | Over-compressed to 60 lines: dropped key guardrails (`Swatinem/rust-cache`/`setup-node` `main`-only + `cache-key-lint`, `workflow-concurrency-guard`, 30m/180m job caps, never quarantine PR failures, `x25519-dalek` & `AEGIS`/manual-nonce ban, `authorship_model` + no fake `human_attested_by`, `fan-in-snapshot.v1.json` + PROPOSE `exceptions` & stop + `layers.toml`, `@table`..`@index` hard parse errors + `@mcp.tool` soft deprecation + `@v0` retirement + `@durable fn`/`@scheduled fn`/`state_machine ->`/`// terminal`, `recall()` -> `MemoryManager::lookup_fact_by_key`/`persist_fact` + `// vox-deprecated-since`, `worktree-setup.vox` + no localhost origins + no concurrent manual `cargo` + `VOX_ISOLATED_TARGET=1` `target/ws-<slug>`). |
| C7 | `.github/workflows/ci.yml`, `scripts/ci/test-health.mjs` | `node --test scripts/ci/test-scope-hook.test.mjs` is not yet wired into CI (`ci.yml`) or `scripts/ci/test-health.mjs` verification checks. |

## Warning Findings (`6`)

| # | Location | Finding |
|---|---|---|
| W1 | `GEMINI.md` | Hardcodes "Workspace environment is Windows" (non-neutral on macOS/Linux), stale `AGENTS.md` section ref, links into `docs/src/archive/`, and references `.cursor/rules/retired-surfaces.mdc` at line 72. |
| W2 | `.cursor/rules/*.mdc` | `alwaysApply: true` applied to `ci-runner-convention.mdc`, `cross-platform-source-hygiene.mdc`, `voxlang-first-automation.mdc`, `documentation-policy.mdc`, `build-environment.mdc`, `data-storage-policy.mdc`, `secrets-policy.mdc`, and `retired-surfaces.mdc` (bloat when unrelated files are edited), plus stale `AGENTS.md` heading anchors (`## CI Contract (Required, SSOT)`, `## VoxLang-First Glue Code`) and optional `status` phrasing. |
| W3 | `.agents/toestub-check.md:8` | References retired `.\toestub_self_apply.ps1` instead of `vox ci toestub-scoped` / `cargo run -p vox-code-audit --bin toestub -- <PATH>`. |
| W4 | `docs/agents/governance.md:62`, `AGENTS.md` | Clarify `target/ws-<slug>` isolated workstream target directory alongside `.cargo/config.toml` `{ value = "target", relative = true }`. |
| W5 | `contracts/documentation/overlay-claims.v1.yaml` & `AGENTS.md` | Verify `overlay_parity` and stale doc/workflow reference scans remain green after restoring `AGENTS.md` rules (`120–160` lines). |
| W6 | `.github/workflows/vox-mental-tracker.yml:77` | `playwright` job uses `runs-on: ubuntu-latest` (now `ubuntu26.04-x64`) with `@playwright/test@^1.49.0`, failing browser install in PR `#760`. |

## Info (`1`)

| # | Location | Finding |
|---|---|---|
| I1 | `scripts/ci/test-scope-hook.test.mjs` | Expand unit tests for nested wrappers, bypass attempts (`echo FULL=1 && cargo test --workspace`), `--all`/`check`/`build`/`doc`, `+nightly`, `./target/debug/vox`, `flock`, `vitest --dir=...`, and `call_mcp_tool` `Arguments.command`. |
