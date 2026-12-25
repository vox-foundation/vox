# Roadmap: Workspace-Aware Polyglot Context, Honest Spoke Routing & Multi-Language Oratio (v12.1)

## Overview

Eliminate hardcoded `.vox` and Vox-monorepo Rust assumptions across the Vox harness, chat pipeline, model/spoke router, post-write verifier, `vox-oratio` speech stack, and Axis GUI. Decouple `WorkspaceTargetProfile` / `CodeLanguage` from `MENS Spoke` via a deterministic 4-tier auto-detector with explicit GUI/config/clutch controls, so `.vox` apps engage `vox-lang`, Vox monorepo Rust engages `vox-arch`, and foreign-language workspaces (TypeScript, Python, external Rust, Go, general) use the language-agnostic `harness` spoke + unadapted base/frontier models without mismatched LoRA or `.vox` prompt contamination.

## Milestones

- 🚧 **v12.1 Workspace-Aware Polyglot Context, Honest Spoke Routing & Multi-Language Oratio** — Phases 684–689 (`--ws workspace-context-spokes-v121`)

## Phases

- [x] **Phase 684: Workspace Fingerprinting & Turn Context Classifier** — Repo markers + 4-tier `resolve_workspace_turn_context` SSOT (`DETECT-01..04`)
- [x] **Phase 685: Context-Aware Harness, Prompts, Tool Ranking & Post-Verification** — Adaptive day-stable prompt, polyglot tool ranking, scoped verification (`HARNESS-01..04`)
- [x] **Phase 686: Honest Spoke-Aware Model & Clutch Routing** — Live spoke policy, foreign-language LoRA exclusion, `oMLX`/clutch alignment (`ROUTE-01..04`)
- [x] **Phase 687: Multi-Language Context-Aware `vox-oratio`** — Expanded `DomainMode`, per-language rules/prompts, live `IdeContext` & polyglot `speech_to_code` (`ORATIO-01..04`)
- [x] **Phase 688: GUI Clutch/Target Controls, Config Persistence & Provenance** — `Loquela`, `BottomStatusBarRoutingPopover`, `OratioStudioView`, `VoxConfig`, `posture_audit` (`GUI-CFG-01..04`)
- [x] **Phase 689: Doubt-Driven Adversarial Review, Cross-Crate & E2E Verification** — 7-scenario matrix, Rust/Clippy/Vitest/Arch checks, Doubt reconciliation (`VERIFY-01..04`)

## Phase Details

### Phase 684: Workspace Fingerprinting & Turn Context Classifier

**Goal:** Establish one deterministic, zero-cycle source of truth for workspace identity and per-turn coding language/target resolution.  
**Depends on:** Nothing  
**Requirements:** DETECT-01, DETECT-02, DETECT-03, DETECT-04  
**Success criteria:**
1. `probe_capabilities` detects `is_vox_monorepo`, `has_vox_sources`, and `typescript_project` alongside existing Cargo/Node/Python/Go markers on temp fixture workspaces.
2. `resolve_workspace_turn_context` resolves explicit overrides, `active_file`/mentions, hybrid Vox-monorepo `.vox`/`.rs`/`.tsx` switches, and neutral fallback with zero silent `VoxLang` defaults on foreign/unscored turns.
3. All existing `vox-repository` and `vox-orchestrator` unit tests pass alongside new TDD matrix tests.

### Phase 685: Context-Aware Harness, Prompts, Tool Ranking & Post-Verification

**Goal:** Make system prompts, tool ranking, and post-write verification accurately match the active workspace and file language without busting KV prefix caches.  
**Depends on:** Phase 684  
**Requirements:** HARNESS-01, HARNESS-02, HARNESS-03, HARNESS-04  
**Success criteria:**
1. `build_system_prompt_with_skill` omits `.vox` language directives in Python/TypeScript/external-Rust repos while remaining byte-stable across turns in the same workspace.
2. Unscored foreign-language turns do not boost `vox_validate_source` / `vox_check` into top tool slots.
3. `post_verification::verify_and_attach` skips Vox-monorepo policy checks (`vox-crypto`/`Clavis`) in external Rust repos while still enforcing them in `VoxArch` and validating `.vox`, `.rs`, and opt-in `.py`/`.ts` files cleanly.

### Phase 686: Honest Spoke-Aware Model & Clutch Routing

**Goal:** Wire `WorkspaceTargetProfile`, `SpokeRoutingPolicy`, and `prior_spoke` into live chat model selection so mismatched domain LoRA adapters are never chosen for foreign-language code.  
**Depends on:** Phase 684, Phase 685  
**Requirements:** ROUTE-01, ROUTE-02, ROUTE-03, ROUTE-04  
**Success criteria:**
1. `try_run_agent_turn_with_cv` passes `prior_spoke`, `workspace_target`, `code_language`, and `spoke_policy` into model resolution and emits them in `posture_audit` / `routing_decision` events.
2. Foreign-language turns under `auto` or `base_plus_harness` across all 4 clutches (`free`, `efficiency`, `balanced`, `genius`) never route to `vox-lang` or `vox-arch` adapters.
3. `.vox` turns under `auto` prefer `vox-lang` when locally serveable, and `pin_spoke` honors explicit overrides transparently.

### Phase 687: Multi-Language Context-Aware `vox-oratio`

**Goal:** Eliminate all 5 hardcoded Rust/Vox seams in `vox-speech`, `vox-plugin-speech`, MCP Oratio tools, and GUI mic capture.  
**Depends on:** Phase 684  
**Requirements:** ORATIO-01, ORATIO-02, ORATIO-03, ORATIO-04  
**Success criteria:**
1. `DomainMode` supports `Auto | General | Vox | VoxArch | Rust | TypeScript | Python | Shell` with serde parity between `vox-speech` and `vox-plugin-speech` (including backwards-compatible `"code"` alias).
2. Rust confusion rules (`pub fn`, `let mut`) do not rewrite Python or `.vox` speech; `.vox`/TS/Python confusion maps fire accurately in their respective domains.
3. `build_llm_correction_prompt`, `clarification_prompt_for_slots`, `oratio_tools::listen`, `speech_pipeline_tools::speech_to_code`, and `vox-gui/src/commands/oratio.rs` propagate real `IdeContext` + resolved language domain.

### Phase 688: GUI Clutch/Target Controls, Config Persistence & Provenance

**Goal:** Surface auto-detected workspace target, spoke policy, and Oratio domain across Axis GUI and persistent config with 1-click overrides and live receipts.  
**Depends on:** Phase 685, Phase 686, Phase 687  
**Requirements:** GUI-CFG-01, GUI-CFG-02, GUI-CFG-03, GUI-CFG-04  
**Success criteria:**
1. `VoxConfig` and `OratioRuntimeConfig` persist and load `workspace_target_profile`, `spoke_routing_policy`, and `oratio.domain_mode` with safe `auto` defaults.
2. `buildChatTurn.ts`, `PersistedSessionChatPosture`, and `ChatMessageParams` pass `target_profile` and `spoke_policy` end-to-end with `CHAT_TURN_KEYS` parity tests green.
3. `Loquela` (`Alt+L`), `BottomStatusBarRoutingPopover`, `OratioStudioView`, and `ChatExecutionRail` render and persist the new controls and receipts with `typecheck` and Vitest green.

### Phase 689: Doubt-Driven Adversarial Review, Cross-Crate & E2E Verification

**Goal:** Prove all 24 requirements end-to-end across a 7-workspace matrix, pass all targeted Rust/Clippy/Arch/Vitest gates, and complete formal Doubt-Driven reconciliation.  
**Depends on:** Phases 684–688  
**Requirements:** VERIFY-01, VERIFY-02, VERIFY-03, VERIFY-04  
**Success criteria:**
1. 7-scenario integration matrix passes across `.vox` app, Vox monorepo (`.rs`/`.vox`/`.tsx`), external Rust, TypeScript, Python, Go, and general Q&A (including Oratio voice turns).
2. All touched crates pass `cargo test`, `cargo clippy -- -D warnings`, `vox-arch-check` (zero new crate edges), and `vox-gui/ui` passes `typecheck` + targeted Vitest.
3. `DOUBT-RECONCILIATION.md` records all claims, adversarial findings, classifications, fixes, and explicit cross-model CLI review offer.

## Progress

| Phase | Requirements | Success criteria | Status |
|-------|--------------|------------------|--------|
| 684 | DETECT-01..04 | 3 | Complete (post-Codex tests + clippy verified) |
| 685 | HARNESS-01..04 | 3 | Complete (post-Codex tests + clippy verified) |
| 686 | ROUTE-01..04 | 3 | Complete (post-Codex tests + clippy verified) |
| 687 | ORATIO-01..04 | 3 | Complete (post-Codex tests + clippy verified) |
| 688 | GUI-CFG-01..04 | 3 | Complete (GUI Vitest 94/94 & typecheck clean) |
| 689 | VERIFY-01..04 | 3 | Complete (7-scenario matrix, 39/39 Rust tests, clippy, arch-check, Codex 3-cycle audit) |

**Totals:** 6 phases · 24 requirements · 100% mapped

---
*Roadmap created: 2026-12-24*
