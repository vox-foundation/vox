# Requirements: Vox v12.1 — Workspace-Aware Polyglot Context, Honest Spoke Routing & Multi-Language Oratio

**Defined:** 2026-12-24
**Workstream:** `workspace-context-spokes-v121`
**Core Value:** The compiler, orchestrator, runtime, knowledge base, and Axis workbench must work accurately across `.vox` apps, Vox monorepo Rust architecture, and foreign-language repositories (TypeScript, Python, external Rust, Go, general) with zero silent `VoxLang` misrouting, zero new crate dependency cycles, and full offline/standalone determinism.

## v12.1 Requirements

### Workspace & Turn Context Detection (`DETECT`)

- [x] **DETECT-01**: `vox-repository::RepoCapabilities` accurately distinguishes the Vox monorepo itself (`is_vox_monorepo`), `.vox` applications (`vox_project` / `has_vox_sources`), TypeScript/Svelte workspaces (`typescript_project`), external Rust workspaces, Python projects, and Go modules via bounded zero-subprocess filesystem probes.
- [x] **DETECT-02**: A single pure deterministic context resolver (`resolve_workspace_turn_context`) resolves `(WorkspaceTargetProfile, CodeLanguage, DetectionTier, rationale)` using strict 4-tier precedence: `ExplicitOverride > TurnSignals(active_file, context_files, prompt) > RepoFingerprint > General`.
- [x] **DETECT-03**: Inside hybrid repositories (such as the Vox monorepo containing `.rs`, `.vox`, `.tsx`, and `.md` files), `active_file`, mentioned files, or unambiguous prompt language cues switch per-turn context between `VoxApp` (`.vox`), `VoxArch` (`crates/vox-*/*.rs`), and `Polyglot` (`crates/vox-gui/ui/**/*.tsx`) without mutating repo identity.
- [x] **DETECT-04**: Unscored or foreign-language conversational turns never silently default to `OrganicSpokeKind::VoxLang`; they classify as neutral/polyglot context unless `.vox` workspace or turn evidence is present.

### Context-Aware Harness, Prompts, Tools & Verification (`HARNESS`)

- [x] **HARNESS-01**: `build_system_prompt_with_skill` adapts its top-level framing to the repository's stable `WorkspaceProfile` (`VoxApp` vs `VoxArch` vs `Polyglot/General`) while keeping the static prompt prefix byte-identical within a day (`>= 0.99` KV-cache stability).
- [x] **HARNESS-02**: Per-turn target overrides, detected language, and `active_file` context emit in the volatile turn rider (`build_volatile_turn_system_rider`), and `SystemPromptRuntimeVars` separates directory crate scope from resolved workspace target/spoke cleanly.
- [x] **HARNESS-03**: `select_tools_for_turn_ranked` and `spoke_priority_tools` stop boosting `.vox`-only compiler tools (`vox_validate_source`, `vox_check`) on foreign-language turns, prioritizing polyglot edit/search/test/terminal tools (`vox_apply_structured_edit`, `vox_repo_query_file`, `vox_repo_query_text`, `vox_run_tests`, `vox_terminal_exec`) instead.
- [x] **HARNESS-04**: `post_verification::verify_and_attach` gates Vox-monorepo Rust policy detectors (`vox-crypto`, Clavis, `layers.toml`) strictly to `VoxArch` repositories (running pure `syn` syntax + structural checks on external Rust repos) and adds bounded non-blocking syntax/lint verification hooks for `.py` / `.ts` / `.tsx` / `.svelte` / `.go` when local interpreters/validators are available or cleanly skipped otherwise.

### Honest Spoke & Clutch Model Routing (`ROUTE`)

- [x] **ROUTE-01**: `SpokeRoutingPolicy` (`auto | base_plus_harness | pin_spoke(<id>)`) and resolved `WorkspaceTargetProfile` / `CodeLanguage` thread into `try_run_agent_turn_with_cv` and `ModelSelectionRequest` / `decide()`, preserving `prior_spoke` carryover instead of passing `None`.
- [x] **ROUTE-02**: Under `auto` policy, `.vox` (`VoxApp`) turns prefer `vox-lang` MENS adapters when available, `VoxArch` turns prefer `vox-arch` adapters when gate-passed, tool/condense work uses `harness`, and foreign-language turns (`TypeScript`, `Python`, `RustExternal`, `Go`, `General`) explicitly exclude `vox-lang` and `vox-arch` domain LoRA adapters in favor of unadapted base local models (`harness`-compatible) or cloud models.
- [x] **ROUTE-03**: `VOX_LOCAL_PREFERRED_TASKS` in `resolve.rs` and `oMLX` `EnginePool` adapter selection respect `WorkspaceTargetProfile` and `SpokeRoutingPolicy` across all 4 `ClutchProfile` detents (`free | efficiency | balanced | genius`), ensuring `free`/`efficiency` foreign-language turns never force a `.vox`-fine-tuned adapter.
- [x] **ROUTE-04**: Every routed turn records resolved `workspace_target`, `code_language`, `spoke_policy`, `detection_tier`, and `detection_reason` in `posture_audit` / `routing_decision` telemetry events.

### Multi-Language Context-Aware `vox-oratio` (`ORATIO`)

- [x] **ORATIO-01**: `vox-speech::refine::DomainMode` (and its `vox-plugin-speech` mirror with serde parity) expands beyond `General | Code` to support `Auto | General | Vox | VoxArch | Rust | TypeScript | Python | Go | Shell`, preserving backwards compatibility with legacy `"code"` deserialization.
- [x] **ORATIO-02**: Deterministic refinement (`refine/rules.rs`) and spoken-symbol normalization apply language-scoped confusion maps (`.vox` bare keywords/decorators, Rust idioms, TypeScript/React/Svelte runes, Python keywords/pytest, Go idioms) so Rust rules (`pub fn`, `let mut`) never corrupt Python or `.vox` dictation.
- [x] **ORATIO-03**: `build_llm_correction_prompt` and `clarification_prompt_for_slots` parameterize by resolved `DomainMode` / `CodeLanguage` instead of hardcoding `"Rust CLI"` and `".vox path"`.
- [x] **ORATIO-04**: MCP `oratio_tools::listen`, `speech_pipeline_tools::speech_to_code`, CLI `oratio_cmd.rs`, and GUI `commands/oratio.rs` / `mic.rs` wire real workspace capabilities + `IdeContext` (`active_file`, `cursor_line`, `recent_errors`, `symbol_stack`, `domain_mode`) instead of `IdeContext::default()` / `CorrectionContext::default()`, and `vox_speech_to_code` respects non-`.vox` target languages instead of unconditionally forcing `.vox` compiler validation.

### GUI Clutch/Target Controls, Config & Provenance (`GUI-CFG`)

- [x] **GUI-CFG-01**: `VoxConfig` and `OratioRuntimeConfig` persist typed defaults for `workspace_target_profile` (`auto` default), `spoke_routing_policy` (`auto` default), and `oratio.domain_mode` (`auto` default), with env/file/CLI override precedence.
- [x] **GUI-CFG-02**: `PersistedSessionChatPosture`, `ChatMessageParams`, `buildChatTurn.ts` (`CHAT_TURN_KEYS`), and Tauri posture RPCs round-trip `target_profile` and `spoke_policy` end-to-end without breaking existing knob matrices.
- [x] **GUI-CFG-03**: `Loquela` exposes a compact `Target` selector (`Auto · <detected>` | `.vox App` | `Vox Arch` | `TypeScript` | `Python` | `Rust (Ext)` | `Go` | `General`, shortcut `Alt+L`), `BottomStatusBarRoutingPopover` exposes `Spoke policy` (`Auto` | `Base + Harness` | `Pin spoke`), and `OratioStudioView` exposes `Code Domain` (`Auto` | `General` | `Vox` | `Vox Arch` | `Rust` | `TypeScript` | `Python` | `Go` | `Shell` | `Code`) forwarded to mic capture.
- [x] **GUI-CFG-04**: `ChatExecutionRail` / `<TurnProvenancePill>` renders the live detected/overridden target profile, detection tier, and spoke policy from `posture_audit` receipts (removing hardcoded `"vox_lang"` fallback).

### Doubt-Driven Verification & Multi-Repo Proof (`VERIFY`)

- [x] **VERIFY-01**: Automated 7-scenario multi-repo integration matrix test (`polyglot_seven_scenario_workspace_spoke_integration_matrix`) in `crates/vox-orchestrator-mcp/src/chat_tools/mod.rs` — **PASS** (within `16 passed; 0 failed` post-Codex `vox-orchestrator-mcp --features oratio-rerank` suite).
- [x] **VERIFY-02**: Touched Rust crates pass post-Codex verification: `vox-orchestrator-types` (`6/6`, clippy 0w), `vox-repository` (`1/1`, clippy 0w), `vox-config` (`1/1`, clippy 0w), `vox-speech + compiler-rerank` (`9/9`, clippy 0w), `vox-plugin-speech` (`2/2`, clippy 0w), `vox-orchestrator` (`4/4`, clippy 0w in v12.1 files), `vox-orchestrator-mcp + oratio-rerank` (`16/16`, clippy 0w in new v12.1 code), `vox-ml-cli` (`cargo check` 0w), `vox-arch-check` (0 violations in v12.1 crates). *(Honest residual: `vox-gui` Rust binary skipped locally pending prebuilt `target/release/{vox,vox-ml-cli}-aarch64-apple-darwin` sidecars for `crates/vox-gui/build.rs`; covered in CI once sidecars exist.)*
- [x] **VERIFY-03**: `vox-gui/ui` passes `pnpm --dir crates/vox-gui/ui typecheck` (0 errors in v12.1 touched files; 5 pre-existing errors in untouched WIP files) and targeted Vitest (`buildChatTurn.test.ts` 15/15, `ChatExecutionRail.test.tsx` 28/28, `Loquela.test.tsx` 51/51 -> **94/94 PASS**).
- [x] **VERIFY-04**: Formal 3-cycle cross-model Doubt-Driven Development audit using **OpenAI Codex CLI** (`codex-cli 0.175.0`, `gpt-6-luna`, `--sandbox read-only`) completed and documented in `.planning/workstreams/workspace-context-spokes-v121/DOUBT-RECONCILIATION.md` (19 valid+actionable findings fixed with regression tests across Cycles 1–3; clean STOP sign-off on Cycle 3b).

## Future Requirements (Deferred)

- **LSP-ORATIO-01**: Live LSP symbol-table streaming into Whisper logit-bias trie for arbitrary polyglot identifiers.
- **POLY-VERIFY-02**: Incremental background daemon LSP diagnostic pooling for TypeScript (`tsserver`) and Python (`pyright`/`ruff`) inside `post_verification`.

## Out of Scope

| Feature | Reason |
|---------|--------|
| Training custom MENS QLoRA spokes for generic TypeScript or Python | Base Qwen3.5/3.8 and frontier cloud models already excel at commodity TS/Python; training violates `docs/src/architecture/mens-spoke-training-boundary-ssot-2026.md` and `contracts/mens/spoke-scope-policy.v1.yaml`. |
| Promoting `ui-interop` / `vox-arch` / `vox-lang` GPU checkpoints | Separate GPU training/gating lifecycle (`v11.8` canary pipeline); `v12.1` focuses on honest runtime routing and polyglot harness correctness. |
| Adding new workspace crate dependencies or `crate-edges.allow` exceptions | Strictly avoided per `AGENTS.md` dependency discipline. |

## Traceability

| Requirement | Phase | Status |
|-------------|-------|--------|
| DETECT-01 | Phase 684 | Complete |
| DETECT-02 | Phase 684 | Complete |
| DETECT-03 | Phase 684 | Complete |
| DETECT-04 | Phase 684 | Complete |
| HARNESS-01 | Phase 685 | Complete |
| HARNESS-02 | Phase 685 | Complete |
| HARNESS-03 | Phase 685 | Complete |
| HARNESS-04 | Phase 685 | Complete |
| ROUTE-01 | Phase 686 | Complete |
| ROUTE-02 | Phase 686 | Complete |
| ROUTE-03 | Phase 686 | Complete |
| ROUTE-04 | Phase 686 | Complete |
| ORATIO-01 | Phase 687 | Complete |
| ORATIO-02 | Phase 687 | Complete |
| ORATIO-03 | Phase 687 | Complete |
| ORATIO-04 | Phase 687 | Complete |
| GUI-CFG-01 | Phase 688 | Complete |
| GUI-CFG-02 | Phase 688 | Complete |
| GUI-CFG-03 | Phase 688 | Complete |
| GUI-CFG-04 | Phase 688 | Complete |
| VERIFY-01 | Phase 689 | Complete |
| VERIFY-02 | Phase 689 | Complete |
| VERIFY-03 | Phase 689 | Complete |
| VERIFY-04 | Phase 689 | Complete |

**Coverage:**
- v12.1 requirements: 24 total
- Mapped to phases: 24
- Unmapped: 0 ✓

---
*Requirements defined: 2026-12-24*
*Last updated: 2026-12-24 after v12.1 initialization*
