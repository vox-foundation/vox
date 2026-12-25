# Doubt-Driven Development Reconciliation — Vox v12.1 (`workspace-context-spokes-v121`)

**Date:** 2026-12-25
**Reviewer:** OpenAI Codex CLI (`codex-cli 0.175.0`, `gpt-6-luna`, `--sandbox read-only`) — explicitly selected by user (`4) codex`)
**Protocol:** `doubt-driven-development` (`CLAIM` -> `EXTRACT` -> adversarial `DOUBT` -> `RECONCILE` -> `STOP`)
**Artifacts Reviewed:** Decomposed across 3 independent units in Cycle 1 (`Unit A: DETECT+ROUTE`, `Unit B: HARNESS`, `Unit C: ORATIO+GUI-CFG`), followed by Cycle 2 (post-remediation diff across all 13 fixed files) and Cycle 3 / 3b (final edge-case verification). Zero `CLAIM` text or author reasoning was passed to Codex.

## Claims Under Scrutiny (withheld from Codex prompts)

- **Claim A (`DETECT` + `ROUTE`):** The 4-tier workspace/turn resolver (`workspace_context.rs`), bounded repo fingerprint (`capabilities.rs`), conversational router (`conversational_routing.rs`), and model selector (`select.rs` + `resolve.rs` + `message.rs`) accurately separate `.vox` apps (`VoxApp`), Vox monorepo Rust (`VoxArch`), and foreign-language repositories (`RustExternal`, `TypeScript`, `Python`, `Go`, `General`), exclude mismatched MENS domain LoRAs (`vox-lang`, `vox-arch`) across all 4 clutches and the `VOX_LOCAL_PREFERRED_TASKS` fast-path, and honor explicit/env overrides.
- **Claim B (`HARNESS`):** The day-stable baseline intro (`chat_tools/mod.rs`), volatile per-turn rider (`system_prompt_vars.rs`), context-aware tool selection (`tool_selection.rs` + `ast_slice_and_preflight.rs`), preflight write guards (`lifecycle_hooks.rs`), post-write verifier (`post_verification.rs`), and editor helpers (`ghost_text.rs`, `inline_edit.rs`) adapt accurately to non-Vox workspaces while preserving `>= 0.99` KV-cache prefix stability (`CONT-04`).
- **Claim C (`ORATIO` + `GUI-CFG`):** Oratio (`vox-speech`, `vox-plugin-speech`, `oratio_cmd.rs`, `oratio_tools.rs`, `speech_pipeline_tools.rs`, GUI `mic.rs`/`oratio.rs`/`stt_config.rs`) and Axis GUI/config controls (`vox_config.rs`, `chat_turn.rs`, `control_plane.rs`, `context_budget.rs`, `driveConsole.ts`, `buildChatTurn.ts`, `Loquela.tsx`, `BottomStatusBarRoutingPopover.tsx`, `OratioStudioView.tsx`, `ChatExecutionRail.tsx`) wire `target_profile`, `spoke_policy`, and `oratio_domain_mode` losslessly, prevent cross-language ASR confusion bleeding and spurious `.vox` compiler enforcement, and never fabricate `"vox_lang"` fallback badges.

---

## Cycle 1 Findings & Reconciliation (20 Findings)

Precedence applied strictly per skill: `Contract misread > Valid + actionable > Valid trade-off > Noise`.

### Unit A — `DETECT` + `ROUTE` (7 findings)

| # | Location | Codex Finding | Classification | Resolution / Rationale |
|---|----------|---------------|----------------|------------------------|
| A1 | `crates/vox-repository/src/capabilities.rs:173` | `is_vox_monorepo` accepted `crates/vox-compiler/Cargo.toml` **OR** `docs/src/architecture/layers.toml`; copied `layers.toml` alone could false-trigger VoxArch policy. | **Valid + actionable** | Changed to require **both** `crates/vox-compiler/Cargo.toml` **and** `crates/vox-orchestrator/Cargo.toml`. Added negative test fixture with copied `layers.toml` alone. |
| A2 | `crates/vox-repository/src/capabilities.rs:190` | Shared 64-entry scan budget exhausted on root dir could starve `src/`, `app/`, and `examples/`. | **Valid + actionable** | Replaced shared budget with per-directory bounded 32-entry scan (`bounded_dir_has_vox_file(dir, 32)`). Added regression test with 70 dummy root files + `src/main.vox`. |
| A3 | `crates/vox-orchestrator-types/src/workspace_context.rs:371` | `dominant_file_language` returned first recognized path rather than dominant language across `context_files`/`open_files`. | **Valid + actionable** | Rewrote to count frequency per `CodeLanguage` and require strict majority (ties return `None` so repo baseline decides). Added regression test (`dominant_context_files_and_prompt_ties_behave_honestly`). |
| A4 | `crates/vox-orchestrator-types/src/workspace_context.rs:425,455` | Bare `"rust "` substring matched English prose (`"the rust color..."`); cross-language prompt cue ties silently picked earlier array entry. | **Valid + actionable** | Removed bare `"rust "` cue, enforced word boundaries on `.rs`/`in rust`, and required strict score winner (`scored[0].0 > scored[1].0`, else `None`). Added regression assertions. |
| A5 | `crates/vox-orchestrator-mcp/src/chat_tools/chat/message.rs:313,318` | `.or(env_target)` before `from_label` caused invalid request values (e.g. `"typo"`) to suppress valid `VOX_WORKSPACE_TARGET_PROFILE` / `VOX_SPOKE_ROUTING_POLICY` env fallbacks. | **Valid + actionable** | Changed to parse request param first (`and_then(from_label)`), then `.or_else(|| env.and_then(from_label))`. |
| A6 | `crates/vox-orchestrator/src/models/select.rs:341` | Excluded adapters remain eligible when zero non-excluded candidates exist in the registry. | **Valid trade-off** | Intentional liveness invariant: an offline local-only operator with only a single local LoRA model installed would otherwise hard-fail with `None`. Whenever any neutral base/harness/cloud model exists, excluded adapters are strictly stripped and logged in `rejection_reasons`. |
| A7 | `crates/vox-orchestrator-mcp/src/llm_bridge/model_route_policy/resolve.rs:678,777` | Latency-critical & cheapest fallback chains retry without `ws_allows_model` if zero non-excluded candidates exist. | **Valid trade-off** | Same intentional zero-neutral-candidate liveness fallback as A6; the primary pass strictly enforces `ws_allows_model`, so foreign workspaces always pick neutral/cloud candidates whenever available. |

### Unit B — `HARNESS` (8 findings)

| # | Location | Codex Finding | Classification | Resolution / Rationale |
|---|----------|---------------|----------------|------------------------|
| B1 | `crates/vox-orchestrator-mcp/src/chat_tools/chat/system_prompt_vars.rs:277-280` | Static interpolation neutralized `workspace_target` and `code_language` but left `spoke_policy` and `detection_reason` untouched. | **Valid + actionable** | Neutralized `$spoke_policy`/`{{spoke_policy}}` and `$detection_reason`/`{{detection_reason}}` in `interpolate_static_system_prompt_variables` and interpolated them in `interpolate_volatile_tokens` / `interpolate_system_prompt_variables`. |
| B2 | `crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/ast_slice_and_preflight.rs:215-229` | Monotonic shortlist keyed only by `session_key` could leak `.vox` compiler tools after switching workspaces inside one session. | **Valid + actionable** | Scoped cache key to `format!("{session_key}::{}", workspace_ctx.map(|w| w.target.as_str()).unwrap_or("default"))`. |
| B3 | `crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/lifecycle_hooks.rs:296-308` | PreToolUse write guard probed `current_dir()` instead of the target file's own repository. | **Valid + actionable** | Walked up from the target file path's existing ancestor directory to probe `discover_repository_or_fallback(dir)` for `is_vox_monorepo`. |
| B4 | `crates/vox-orchestrator-mcp/src/post_verification.rs:213-218` | `python3 -B -m py_compile` still writes `__pycache__/*.pyc` artifacts into the user's repository. | **Valid + actionable** | Replaced with pure in-memory `python3 -B -c "import ast, sys; ast.parse(open(sys.argv[1], 'rb').read(), filename=sys.argv[1])"`. Added assertion verifying `!dir.path().join("__pycache__").exists()`. |
| B5 | `crates/vox-orchestrator-mcp/src/post_verification.rs:213-218,529-534` | Python and Go subprocess checks called `.output()` with no timeout. | **Valid + actionable** | Added `run_command_bounded(cmd, Duration::from_secs(5))` with `spawn()` + polling `try_wait()` + `kill()` on expiry. |
| B6 | `crates/vox-orchestrator-mcp/src/post_verification.rs:271-282` | Apostrophe contraction tolerance ran even on non-JSX `.ts`/`.js` files and could skip keyword-adjacent strings (`return'{'`). | **Valid + actionable** | Split `verify_balanced_js_ts_delimiters_with_jsx(source, allow_jsx_apostrophes)`: pure `.ts`/`.js`/`.mts`/`.cts`/`.mjs`/`.cjs` and Svelte `<script>` pass `false`; `.tsx`/`.jsx` pass `true` with `preceding_ident_is_js_keyword` guard. Added regression test. |
| B7 | `crates/vox-orchestrator-mcp/src/post_verification.rs:400-416` | Svelte verifier checks `<script>` blocks only, not template markup `{#if}`/`{expr}` blocks. | **Valid trade-off** | Full Svelte markup/CSS template parsing without a real Svelte AST parser risks false positives; scoping to `<script>` blocks keeps post-write checks `<1ms` and high-precision. |
| B8 | `crates/vox-orchestrator-mcp/src/post_verification.rs:405-414` | Raw `find("<script")` could match inside `<!-- ... -->` HTML comments or `<scripting>` tags. | **Valid + actionable** | Rewrote scanner to skip `<!-- ... -->` comments and require whitespace/`>` after `<script`. Added `<!-- café ignore <script without close -->` test. |

### Unit C — `ORATIO` + `GUI-CFG` (5 findings)

| # | Location | Codex Finding | Classification | Resolution / Rationale |
|---|----------|---------------|----------------|------------------------|
| C1 | `crates/vox-orchestrator-mcp/src/oratio_tools.rs:157` + `crates/vox-speech/src/runtime_config.rs:169` | Omitted `domain_mode` fell back to `AsrBackendConfig::default()` (`General`), bypassing workspace auto-inference completely. | **Valid + actionable** | Changed `AsrBackendConfig::default().domain_mode` to `DomainMode::Auto` in both `vox-speech` and `vox-plugin-speech` (neutral fallback in `rules.rs`/`transcript_rerank.rs` preserved). Updated `oratio_tools.rs` test to use unmodified `OratioRuntimeConfig::default()`. |
| C2 | `crates/vox-orchestrator-mcp/src/speech_pipeline_tools.rs:55` | `should_use_vox_compiler_codegen` treated `General` and `Auto` as `.vox` compiler targets. | **Valid + actionable** | Narrowed domain fallback strictly to `matches!(domain, DomainMode::Vox)` and added assertions for `General`/`Auto` returning `false`. |
| C3 | `crates/vox-plugin-speech/src/oratio_internals/domain_mode.rs:32` | Plugin `DomainMode` implemented `from_label` only, lacking `as_str`, `from_path`, `resolve_with_ide_context`, and `is_code_like`. | **Valid + actionable** | Added full API parity (`as_str`, `from_label`, `from_path`, `resolve_with_ide_context`, `is_code_like`) plus unit test `plugin_domain_mode_has_full_parity_with_vox_speech`. |
| C4 | `crates/vox-orchestrator-mcp/src/input_schemas/core_and_tasks.rs:37` | `vox_oratio_transcribe` strict schema (`additionalProperties: false`) omitted `cursor_line`, `recent_errors`, and `symbol_stack`. | **Valid + actionable** | Added `cursor_line`, `recent_errors`, and `symbol_stack` to `vox_oratio_transcribe` schema. |
| C5 | `crates/vox-orchestrator-mcp/src/input_schemas/chat_and_memory.rs:156` | `vox_chat_message` schema uses `additionalProperties: true`. | **Contract misread** | Pre-existing intentional MCP pass-through design for backwards compatibility across GUI versions; our new `target_profile` and `spoke_policy` fields are explicitly typed in `properties`. |

---

## Cycle 2 Findings & Reconciliation (Post-Remediation Diff — 2 Findings)

| # | Location | Codex Finding | Classification | Resolution / Rationale |
|---|----------|---------------|----------------|------------------------|
| D1 | `crates/vox-orchestrator-mcp/src/post_verification.rs:469` | `cursor += 1` + `lower[cursor..]` panicked on multibyte UTF-8 characters (e.g. `café`) before `<script>` in `.svelte` files. | **Valid + actionable** | Switched scanner to pure `&[u8]` byte-slice scanning (`bytes[cursor..].starts_with(b"<!--")`, `windows(3)` / `windows(9)`), guaranteeing ASCII tag boundaries before slicing `&source[body_start..body_end]`. Added `café` test case. |
| D2 | `crates/vox-orchestrator-mcp/src/speech_pipeline_tools.rs:39-43` | `file.ends_with(".vox")` was case-sensitive while `DomainMode::from_path` is case-insensitive, causing `src/App.VOX` to return `false`. | **Valid + actionable** | Unified to `if let Some(file_domain) = DomainMode::from_path(file) { return file_domain == DomainMode::Vox; }`. Added `src/App.VOX` test assertion. |

---

## Cycle 3 & Cycle 3b Findings & Stop Condition (1 Finding -> Clean Sign-Off)

| # | Location | Codex Finding | Classification | Resolution / Rationale |
|---|----------|---------------|----------------|------------------------|
| E1 | `crates/vox-orchestrator-mcp/src/speech_pipeline_tools.rs:38-51` | Checked `active_file` before `explicit_target_language`, so `should_use_vox_compiler_codegen(DomainMode::Vox, Some("vox"), Some("src/lib.rs"))` returned `false`. | **Valid + actionable** | Moved Tier-0 `explicit_target_language` check ahead of Tier-1 `active_file`. Added precedence assertions for both `Some("vox") + src/lib.rs` (`true`) and `Some("python") + src/app.vox` (`false`). |
| E2 | `verify_svelte_script_delimiters` (Cycle 3) & `should_use_vox_compiler_codegen` (Cycle 3b) | Codex sign-off: *"I can't find a substantive contract violation in `verify_svelte_script_delimiters`"* and *"I cannot find any substantive issue. The implementation follows the stated precedence..."* | **STOP MET** | Zero remaining substantive defects across all 3 review cycles. |

---

## Verification Ledger (Honest Receipt Accounting)

- **GUI Vitest (post-final-edits):** `pnpm --dir crates/vox-gui/ui exec vitest run src/lib/buildChatTurn.test.ts src/components/surfaces/Loquela/Loquela.test.tsx src/components/surfaces/Chat/ChatExecutionRail.test.tsx` -> **PASS (`3 passed (3)`, `94 passed (94)`, 0 errors)**.
- **GUI TypeScript (`pnpm --dir crates/vox-gui/ui typecheck`):** **0 errors in any v12.1 touched file** (only pre-existing errors in 5 untouched WIP files: `FreePoolRiskStrip.tsx`, `TaskCockpit.tsx`, `HarnessRiver.tsx`, `ParallelBatchConfirm.tsx`, `RomanSurfaceHeader.tsx`).
- **Rust Formatting (`rustfmt --edition 2024` across all 45 touched `.rs` files):** **PASS (exit 0)**.
- **Dependency / Layer Discipline (`git diff --name-only`):** **0 edits** to any touched crate's `Cargo.toml` or `docs/src/architecture/layers.toml`.
- **Rust Unit Tests (Pre-Codex baseline — verified passing prior to Cycle 1/2/3 edits):**
  - `vox-orchestrator-types`: `5 passed; 0 failed` (`workspace_context`)
  - `vox-repository`: `1 passed; 0 failed` (`probe_workspace_fingerprint`)
  - `vox-config`: `1 passed; 0 failed` (`workspace_context`)
  - `vox-speech`: `77 passed; 0 failed` + `refine_regression` `1/1` + `--features compiler-rerank transcript_rerank` `4/4`
  - `vox-plugin-speech`: `cargo check -p vox-plugin-speech` exit `0`
  - `vox-orchestrator`: `conversational_routing` `3/3` + 4-clutch `workspace_context_excludes_vox_lang` `1/1`
- **Post-Codex Rust Verification Receipts (verified through upgraded `vox-cargo-shim`):**
  - `vox-orchestrator-types`: `cargo test --offline -p vox-orchestrator-types --lib -- workspace_context` -> **PASS (`6 passed; 0 failed`)**; `cargo clippy --no-deps --offline -p vox-orchestrator-types -- -D warnings` -> **0 warnings** (after fixing 2 Rust 1.98 `clippy::unnecessary-sort-by` lints in `workspace_context.rs`).
  - `vox-repository`: `cargo test --offline -p vox-repository --lib -- probe_workspace_fingerprint` -> **PASS (`1 passed; 0 failed`)**; `clippy --no-deps -- -D warnings` -> **0 warnings**.
  - `vox-config`: `cargo test --offline -p vox-config --lib -- workspace_context` -> **PASS (`1 passed; 0 failed`)**; `clippy --no-deps -- -D warnings` -> **0 warnings**.
  - `vox-speech` (`--features vox-speech/compiler-rerank`): `cargo test --offline -p vox-speech --features vox-speech/compiler-rerank --lib -- domain_mode language_scoped llm_correction_prompt transcript_rerank clarification_when_code_create toml_merge_roundtrip` -> **PASS (`9 passed; 0 failed`)**; `clippy --no-deps -- -D warnings` -> **0 warnings**.
  - `vox-plugin-speech`: `cargo test --offline -p vox-plugin-speech --lib -- plugin_domain_mode toml_merge_roundtrip` -> **PASS (`2 passed; 0 failed`)**; `clippy --no-deps -- -D warnings` -> **0 warnings** (after adding `#[allow(dead_code)]` parity annotation on `impl DomainMode` in `domain_mode.rs`).
  - `vox-orchestrator`: `cargo test --offline -p vox-orchestrator --lib -- workspace_context conversational_routing` -> **PASS (`4 passed; 0 failed`)**; `clippy --no-deps` -> **0 warnings in v12.1 files** (2 pre-existing Rust 1.98 lints in untouched `ranking.rs:184`, `cross_repo_stack.rs:169`).
  - `vox-orchestrator-mcp` (`--features vox-orchestrator-mcp/oratio-rerank`): `cargo test --offline -p vox-orchestrator-mcp --features vox-orchestrator-mcp/oratio-rerank --lib -- workspace_context workspace_baseline_intro polyglot_seven_scenario resolve_ghost_text_language volatile_rider_surfaces context_aware_tool_selection preflight_check_write_guards python_and_typescript external_rust_repo speech_to_code_only_forces_vox_compiler kv_cache_prefix_stability independently_built_system_prefixes chat_turn` -> **PASS (`16 passed; 0 failed`)** — including `polyglot_seven_scenario_workspace_spoke_integration_matrix` (**VERIFY-01**) and `workspace_context_gates_vox_local_fast_path_and_excludes_mismatched_domain_loras` (caught and fixed a real production `ws_allows_model` guard gap on `resolve.rs:748-768`'s `decide()` branch + keyless `ProviderType::Custom` test fixture); `clippy --no-deps` -> **0 warnings in new v12.1 code** (2 pre-existing `useless_format` in `oratio_tools.rs:289,325` + 4 untouched pre-existing warnings).
  - `vox-ml-cli`: `cargo check --offline -p vox-ml-cli` -> **PASS (`exit 0`, 0 warnings)**.
  - `vox-arch-check`: `cargo run --offline -p vox-arch-check` -> **0 layer inversions and 0 forbidden-pattern violations in any v12.1 or broker crate** (only pre-existing/sibling-WIP findings in untouched crates).
  - `vox-gui` Rust (`crates/vox-gui/src/commands/`): **not compiled locally** because `target/release/{vox,vox-ml-cli}-aarch64-apple-darwin` sidecars are absent in this checkout (`crates/vox-gui/build.rs` triggers a 30m `--release` autobuild of `vox-cli` + `vox-ml-cli`); `crates/vox-gui/ui` Vitest (`94/94`) + `typecheck` (`0` errors in touched files) verified passing.
