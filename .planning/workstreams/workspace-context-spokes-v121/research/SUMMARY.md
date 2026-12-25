# Project Research Summary

**Project:** Vox (`v12.1` — Workspace-Aware Polyglot Context, Honest Spoke Routing & Multi-Language Oratio)
**Domain:** Multi-language AI coding harness, MENS spoke/adapter routing, speech-to-code (`vox-oratio`), and Axis GUI posture controls
**Researched:** 2026-12-24
**Confidence:** HIGH

## Executive Summary

A direct source audit of `vox-repository`, `vox-orchestrator`, `vox-orchestrator-mcp`, `vox-speech`, `vox-plugin-speech`, `vox-config`, `vox-gui`, and `contracts/mens/spoke-scope-policy.v1.yaml` revealed that Vox already probes basic workspace markers (`Vox.toml`, `Cargo.toml`, `package.json`, `pyproject.toml`, `go.mod`), yet **seven live runtime paths ignore them and hardcode `.vox` or Vox-monorepo Rust assumptions**. Specifically, `build_system_prompt_with_skill` always frames every repo as a `.vox` codebase; `score_conversational_turn_across_spokes` silently defaults every zero-score prompt to `OrganicSpokeKind::VoxLang`; `try_run_agent_turn` drops `prior_spoke` and never wires spoke-aware adapter exclusion into `decide()` or `oMLX` `EnginePool`; `post_verification` enforces Vox-monorepo Rust policies on any `.rs` file; and `vox-oratio` hardcodes Rust-only confusion maps, a `"Rust CLI"` LLM polish prompt, empty `IdeContext::default()`, and `.vox`-only `speech_to_code` generation.

The codebase also confirms **no dedicated `typescript` or `python` MENS training spokes exist or are scaffolded** (only `humaneval_vox_control_{py,ts}` non-training collateral eval suites and the experimental unpromoted `ui-interop` Svelte 5/Tauri 2 bake-off). Per `docs/src/architecture/mens-spoke-training-boundary-ssot-2026.md`, Vox must **not** train custom QLoRA spokes for commodity TypeScript or Python. Instead, the harness must decouple **`WorkspaceTarget` / `CodeLanguage`** (`VoxApp`, `VoxArch`, `RustExternal`, `TypeScript`, `Python`, `Go`, `General`) from **`MENS Spoke`** (`vox-lang`, `vox-arch`, `harness`, `oratio`), routing foreign languages to the language-agnostic `harness` spoke + unadapted base local or cloud models while explicitly excluding mismatched domain LoRAs.

The primary risks are (1) busting provider KV prompt-prefix caches by injecting volatile per-turn language/file info into the static system prompt, (2) creating cyclic workspace crate edges (`vox ci crate-edges` / `layers.toml`), (3) misclassifying hybrid repos like the Vox monorepo itself (which contains `.rs`, `.vox`, `.tsx`, and `.md` side-by-side), and (4) breaking existing `v2.6–v3.2` 8-spoke routing tests and `drive-console.v1.yaml` GUI parity gates. All four are mitigated by keeping the static system prompt scoped to the day-stable workspace profile, placing the pure context types in low-layer crates (`vox-repository` / `vox-orchestrator-types`), using a 4-tier override-first precedence chain (`ExplicitOverride > Turn/ActiveFile > RepoFingerprint > General`), and preserving backwards-compatible default behavior on existing spoke-specific prompts.

## Key Findings

### Recommended Stack

No new external crates or npm packages are required. All capabilities compose existing workspace crates while strictly respecting `docs/src/architecture/layers.toml`:

**Core technologies:**
- `vox-repository` (`capabilities.rs`, `discover.rs`): Extend `RepoCapabilities` with `is_vox_monorepo`, `has_vox_sources` (bounded depth), and `typescript_project` (`tsconfig.json` / `svelte.config.*`).
- `vox-orchestrator-types` / `vox-orchestrator` (`mode.rs`, `models/select.rs`, `models/registry/conversational_routing.rs`, `mens_spoke_routing.rs`): Add strongly-typed `WorkspaceTargetProfile`, `CodeLanguage`, `SpokeRoutingPolicy`, and `TurnContextResolution` with explicit confidence + provenance.
- `vox-orchestrator-mcp` (`chat_tools/`, `llm_bridge/tool_selection.rs`, `post_verification.rs`, `oratio_tools.rs`, `speech_pipeline_tools.rs`): Consume `TurnContextResolution` across day-stable system prompt framing, spoke-ranked tool selection, post-write verification, and live model/spoke selection.
- `vox-speech` + `vox-plugin-speech` + `vox-gui/src/commands/oratio.rs`: Expand `DomainMode` / `CodeLanguage`, add per-language confusion maps (`.vox`, Rust, TypeScript, Python), parameterize `build_llm_correction_prompt`, and pass real `IdeContext` + workspace profile from MCP and Tauri commands.
- `vox-config` + `vox-gui/ui` (`Loquela.tsx`, `DriveConsole.tsx`, `BottomStatusBarRoutingPopover.tsx`, `OratioStudioView.tsx`, `buildChatTurn.ts`): Persist and expose `target_profile` and `spoke_policy` knobs with `posture_audit` receipts and keyboard shortcut support.

### Expected Features

**Must have (table stakes):**
- Deterministic 4-tier auto-detection (`ExplicitOverride > ActiveFile/Mentions/Prompt > RepoFingerprint > General`) with zero silent `VoxLang` fallback on foreign/unscored turns.
- Hybrid-repo disambiguation (inside the Vox monorepo, editing `*.vox` engages `VoxApp`/`vox-lang`, `crates/vox-*/*.rs` engages `VoxArch`/`vox-arch`, and `crates/vox-gui/ui/**/*.tsx` engages `TypeScript`).
- Day-stable workspace-adapted system prompt (no Vox-language framing in non-Vox repos) and workspace-gated Rust post-write policy checks.
- Live spoke-aware model routing + adapter exclusion (never select `vox-lang` or `vox-arch` adapters for Python/TS/external Rust; allow `harness` + base/cloud).
- Multi-language `vox-oratio` refinement, dynamic LLM correction prompt, real `IdeContext` propagation, and non-`.vox` `speech_to_code` routing.
- Explicit GUI controls (`Loquela`, `BottomStatusBarRoutingPopover`, `OratioStudioView`) and `VoxConfig` / `OratioRuntimeConfig` persistence with live detected-badge transparency.

**Should have (competitive):**
- Optional lightweight post-write verification hooks for `.ts`/`.tsx`/`.py` when toolchains are locally present (bounded timeout, non-blocking fallback when absent).
- Live `posture_audit` + `<TurnProvenancePill>` display of resolved target profile, detection tier/reason, and active spoke policy.

**Defer (v2+):**
- Training new MENS QLoRA spokes for generic TypeScript or Python (explicitly out of scope per `spoke-scope-policy.v1.yaml`).
- Full LSP symbol-table grammar-masked decoding in `vox-speech`.

### Architecture Approach

Introduce one canonical, zero-I/O pure resolver (`resolve_turn_context`) parameterized by `(explicit_override, active_file, context_files, prompt, repo_capabilities, prior_context)` so Chat, Agent Loop, Model Router, Post-Verification, and Oratio all agree on the exact same `ResolvedWorkspaceContext { target, language, suggested_spoke, detection_tier, reason }`. Keep the static system prompt invariant per `(workspace_profile, day)` to preserve `>= 0.99` KV prefix cache hit rates, while putting per-turn `active_file` / `target_override` / `language` signals into the volatile turn rider (`build_volatile_turn_system_rider`).

**Major components:**
1. `vox-repository::RepoCapabilities` + `WorkspaceProfile` fingerprinting (repo-level truth).
2. `vox-orchestrator-types` + `vox-orchestrator::models` `WorkspaceTargetProfile` / `SpokeRoutingPolicy` + context-aware `score_conversational_turn_with_context` + spoke-aware `decide()` / `oMLX` adapter filter.
3. `vox-orchestrator-mcp` context-aware prompt builder, tool selector, `post_verification` scoping, and `try_agent_turn` live spoke wiring.
4. `vox-speech` / `vox-plugin-speech` / `oratio_tools.rs` / `speech_pipeline_tools.rs` multi-language `CodeDomain` refinement, confusion maps, `IdeContext` wiring, and `OratioRuntimeConfig` domain selection.
5. `vox-config` + `vox-gui` (`Loquela`, `BottomStatusBarRoutingPopover`, `OratioStudioView`, `buildChatTurn.ts`, `posture_and_routing.rs`) persistent clutch/target/spoke controls and provenance receipts.

### Critical Pitfalls

1. **KV-cache prefix busting:** Never embed per-turn `active_file` or changing `language` into `build_system_prompt_with_skill`; keep the static prompt keyed to the repo's stable `WorkspaceProfile` and emit per-turn overrides/language shifts in the volatile turn rider (`CONT-04`).
2. **Breaking `v2.6–v3.2` 8-spoke routing tests:** Existing callers of `score_conversational_turn_across_spokes(prompt, prior_spoke)` expect explicit `.vox`/Rust/MCP/Shell/Harness/Oratio/Populi/Skill prompts to route identically; add a context-aware sibling (`score_conversational_turn_with_context`) and keep legacy signature behavior intact where explicit signals exist, only fixing the blind zero-score fallback when foreign/neutral context is present.
3. **Crate DAG violations (`vox ci crate-edges`):** Never add new workspace edges (e.g. `vox-speech -> vox-orchestrator` or `vox-repository -> vox-corpus`). Keep shared enums minimal in `vox-orchestrator-types` or standalone value types in `vox-speech` mapped cleanly at the `vox-orchestrator-mcp` / `vox-gui` boundary.
4. **Duplicated `DomainMode` drift between `vox-speech` and `vox-plugin-speech`:** `crates/vox-plugin-speech/src/oratio_internals/domain_mode.rs` mirrors `vox-speech`'s `DomainMode`; both must stay serde-compatible with `#[serde(other)]` or identical variants + parity contract tests.
5. **GUI contract parity drift (`buildChatTurn.ts` `CHAT_TURN_KEYS` & `drive-console.v1.yaml`):** Adding composer fields requires synchronized updates to `CHAT_TURN_KEYS`, `ChatMessageParams`, `PersistedSessionChatPosture`, and Vitest key-set assertions.

## Implications for Roadmap

### Phase 684: Workspace Fingerprinting & Turn Context Classifier (`DETECT`)
**Rationale:** Every downstream consumer (prompt, router, verifier, Oratio, GUI) depends on one canonical workspace + turn context model.
**Delivers:** Extended `RepoCapabilities` (`is_vox_monorepo`, `has_vox_sources`, `typescript_project`), `WorkspaceTargetProfile` / `CodeLanguage` / `SpokeRoutingPolicy` types, and deterministic 4-tier `resolve_turn_context` resolver with full unit/edge-case tests.
**Addresses:** `DETECT-01..04`.
**Avoids:** Hybrid-repo misdetection and crate-edge cycles.

### Phase 685: Context-Aware Harness, Prompts, Tool Ranking & Post-Verification (`HARNESS`)
**Rationale:** Stops injecting `.vox` framing, `.vox`-only tools, and Vox-monorepo Rust bans into foreign workspaces while keeping KV prefix stability.
**Delivers:** Workspace-profile-aware `build_system_prompt_with_skill`, volatile turn target rider, context-aware `select_tools_for_turn_ranked`, and workspace-scoped `post_verification` (Vox-Rust policy gated to `VoxArch`, lightweight non-blocking TS/Python syntax hooks).
**Addresses:** `HARNESS-01..04`.
**Avoids:** Prompt-prefix cache busting and false policy errors on external Rust repos.

### Phase 686: Honest Spoke-Aware Model & Clutch Routing (`ROUTE`)
**Rationale:** Closes the live wiring gap where `try_agent_turn` dropped `prior_spoke` and `select_omlx_engine_pool_adapter` was test-only.
**Delivers:** `SpokeRoutingPolicy` (`auto | base_plus_harness | pin_spoke`) threaded into `ModelSelectionRequest` / `decide()` / `try_agent_turn`, foreign-language LoRA exclusion (never picking `vox-lang` or `vox-arch` for Python/TS/external Rust), and clutch-calibrated local vs cloud fallback.
**Addresses:** `ROUTE-01..04`.
**Avoids:** Fine-tuned `.vox` adapters degrading Python/TS coding quality.

### Phase 687: Multi-Language Context-Aware `vox-oratio` (`ORATIO`)
**Rationale:** Eliminates all 5 hardcoded Rust/Vox seams in `vox-speech`, `vox-plugin-speech`, MCP `oratio_tools` / `speech_pipeline_tools`, and GUI `commands/oratio.rs`.
**Delivers:** Multi-language `DomainMode` (`Auto | General | Vox | VoxArch | Rust | TypeScript | Python | Shell`), per-language confusion maps & spoken symbols, language-aware `build_llm_correction_prompt`, live `IdeContext` propagation in MCP + GUI, and polyglot `vox_speech_to_code` routing.
**Addresses:** `ORATIO-01..04`.
**Avoids:** `vox-speech` / `vox-plugin-speech` enum drift and hardcoded Rust CLI polish prompts.

### Phase 688: GUI Clutch/Target Controls, Config Persistence & Provenance (`GUI-CFG`)
**Rationale:** Gives users transparent visibility into auto-detection plus 1-click override and config defaults across Chat, Status Bar, and Oratio Studio.
**Delivers:** `VoxConfig` / `OratioRuntimeConfig` fields, `PersistedSessionChatPosture` + `ChatMessageParams` + `buildChatTurn.ts` wiring, `Loquela` target capsule (`Alt+L`), `BottomStatusBarRoutingPopover` spoke policy selector, `OratioStudioView` domain selector, and `<TurnProvenancePill>` / `posture_audit` receipts.
**Addresses:** `GUI-CFG-01..04`.
**Avoids:** `CHAT_TURN_KEYS` / Tauri DTO mismatches and UI clutter.

### Phase 689: Doubt-Driven Adversarial Review, Cross-Crate & E2E Verification (`VERIFY`)
**Rationale:** Confirms every single claim end-to-end with TDD, mutation checks, cross-model Doubt-Driven review, and targeted Rust + Vitest verification.
**Delivers:** Full multi-repo scenario matrix tests (`.vox` app, Vox monorepo Rust/Vox/TS turns, external Rust, pure TypeScript, pure Python, general Q&A, voice dictation across all languages), Doubt-Driven reconciliation log, and `vox-arch-check` / clippy / Vitest green receipts.
**Addresses:** `VERIFY-01..04`.
**Avoids:** Paper wiring, untested seams, and unverified confidence claims.

### Phase Ordering Rationale
- Strictly layered bottom-up along `docs/src/architecture/layers.toml`: `vox-repository` / `vox-orchestrator-types` (684) → `vox-orchestrator-mcp` harness (685) & `vox-orchestrator` router (686) → `vox-speech` / `vox-plugin-speech` / MCP Oratio (687) → `vox-config` + `vox-gui` UI controls (688) → end-to-end matrix + Doubt-Driven audit (689).

### Research Flags
- Phases 684–688 follow established codebase patterns verified directly from source; no further external ecosystem research needed before planning.
- Phase 687 must preserve `vox-plugin-speech` ABI/JSON parity with `vox-speech` and `vox-ml-cli`.

## Confidence Assessment

| Area | Confidence | Notes |
|------|------------|-------|
| Stack | HIGH | Zero new dependencies; verified directly against `layers.toml` and crate manifests. |
| Features | HIGH | Directly mapped to all 7 audited blind spots and user-confirmed scope. |
| Architecture | HIGH | Aligns with `CONT-04` KV-cache stability and `spoke-scope-policy.v1.yaml`. |
| Pitfalls | HIGH | Verified against existing contract tests (`CHAT_TURN_KEYS`, `v118` spoke tests, `domain_mode.rs` mirror). |

**Overall confidence:** HIGH

### Gaps & Technical Extensions Discovered During Deep Audit
- **Ghost text & inline edit (`ghost_text.rs`, `inline_edit.rs`):** `vox_ghost_text` previously defaulted `language` to hardcoded `"vox"` even on `.py`/`.tsx`/`.rs`/`.go` files, and neither `vox_ghost_text` nor `vox_inline_edit` populated `McpChatModelResolution.workspace_context`, risking `vox-lang` adapter routing on foreign-language completions/edits. **Extension:** Infer language from `file_path` / repo baseline and attach `ResolvedWorkspaceContext` to both resolution templates.
- **`PreToolUse` monorepo policy leaks (`ast_slice_and_preflight.rs`, `lifecycle_hooks.rs`):** `preflight_check_write_guards` blocked `use sha2::...` and versioned TS model literals on ANY repo, not just the Vox monorepo. **Extension:** Gate Vox-monorepo crypto/model-ID/crate-linkage rules on `WorkspaceFingerprint::is_vox_monorepo` via `preflight_check_write_guards_for_repo`.
- **Oratio `.vox` compiler-rerank leak (`transcript_rerank.rs`):** `scored_pair` ran `vox_compiler` lex/parse/typecheck on `DomainMode::Code` and needed explicit gating so `Rust`, `VoxArch`, `TypeScript`, `Python`, `Go`, and `Shell` never pay `.vox` parser penalties. **Extension:** Gate `vox_frontend_penalty` strictly to `DomainMode::Code | DomainMode::Vox`.
- **CLI Oratio (`vox-ml-cli/src/commands/oratio_cmd.rs`):** `transcribe_path_simple_via_plugin` hardcoded `CorrectionContext::default()`, ignoring `VOX_ORATIO_DOMAIN_MODE` and workspace auto-detection. **Extension:** Hydrate `OratioRuntimeConfig::resolve()` and auto-resolve `DomainMode::Auto` against the active workspace fingerprint in CLI as well as GUI (`mic.rs`, `oratio.rs`) and MCP (`oratio_tools.rs`).
- **End-to-end Go & Svelte parity:** Add `DomainMode::Go` (with Go confusion phrases + `.go` path mapping), `.go` syntax/delimiter verification in `post_verification.rs`, and `.svelte` path support across Oratio & verifier so all 7 workspace profiles (`VoxApp`, `VoxArch`, `RustExternal`, `TypeScript`, `Python`, `Go`, `General`) are first-class across every layer.
- **`resolve.rs` `VOX_LOCAL_PREFERRED_TASKS` fast-path bypass:** `resolve_mcp_chat_model_sync_inner` had an unconditional `VoxLocal` fast-path before `decide()` that picked the largest local adapter on any `CodeGen` turn. **Extension:** Gate the fast-path on `workspace_context.preferred_mens_spoke.is_some()`, exclude mismatched adapters via `excludes_mens_model_id` across fast-path, `decide()`, and `allow_cheapest_fallback`, and rank matching preferred spokes first.
- **`VoxConfig` + env fallback precedence in `chat_message`:** When per-turn `target_profile` / `spoke_policy` are omitted (neither request nor session posture set), honor `VOX_WORKSPACE_TARGET_PROFILE` / `VOX_SPOKE_ROUTING_POLICY` env overrides before defaulting to `Auto`.
- **Execution rail honest provenance (`ChatExecutionRail.tsx`):** Replaced hardcoded `vox_lang` fallback in the GUI Spoke pill with truthful `workspace_target (base)` / `auto` display and surfaced `workspace_target` + `spoke_policy` + `detection_reason` tooltip in the turn receipt.
- **Cross-model verification gate:** Per user confirmation, Phase 689 Doubt-Driven verification will run fresh-context adversarial auditing and escalate the final contract + diff artifact to **Codex (`codex exec --sandbox read-only`)**.

## Sources

### Primary (HIGH confidence)
- `crates/vox-repository/src/capabilities.rs` & `discover.rs` — existing `RepoCapabilities` probes & additive `WorkspaceFingerprint`.
- `crates/vox-orchestrator/src/models/select.rs`, `registry/conversational_routing.rs` & `mens_spoke_routing.rs` — spoke scoring, zero-score fallback, `decide()` adapter filtering, and `oMLX` adapter slot selection.
- `crates/vox-orchestrator-mcp/src/chat_tools/{mod.rs,ghost_text.rs,inline_edit.rs}`, `message/{try_agent_turn.rs,posture_and_routing.rs,persist_and_envelope.rs}`, `llm_bridge/{tool_selection.rs,model_route_policy/resolve.rs}`, `post_verification.rs`, `agent_loop/{ast_slice_and_preflight.rs,lifecycle_hooks.rs}` — live chat/edit/ghost-text prompt, model routing, tool ranking, and write verification.
- `crates/vox-speech/src/refine/{mod.rs,rules.rs,llm_correction_prompt.rs}`, `transcript_rerank.rs`, `routing.rs`, `speech_intent.rs`, `crates/vox-plugin-speech/src/oratio_internals/{domain_mode.rs,runtime_config.rs}`, `crates/vox-ml-cli/src/commands/oratio_cmd.rs`, `crates/vox-orchestrator-mcp/src/{oratio_tools.rs,speech_pipeline_tools.rs}` — Oratio pipeline seams.
- `contracts/mens/spoke-scope-policy.v1.yaml`, `mens/config/domain-profiles.yaml`, `contracts/reports/mens-v11-spoke-summary.json`, `docs/src/architecture/mens-spoke-training-boundary-ssot-2026.md` — MENS spoke training boundary SSOT.
- `crates/vox-gui/src/commands/{chat_turn.rs,control_plane.rs,context_budget.rs,oratio.rs,mic.rs,stt_config.rs}` & `crates/vox-gui/ui/src/components/surfaces/Loquela/{DriveConsole.tsx,Loquela.tsx}`, `Oratio/OratioStudioView.tsx`, `Chat/ChatExecutionRail.tsx`, `layout/BottomStatusBarRoutingPopover.tsx`, `lib/buildChatTurn.ts` — GUI composer/routing/Oratio surfaces.

---
*Research completed & extended: 2026-12-24*
*Ready for roadmap: yes*
