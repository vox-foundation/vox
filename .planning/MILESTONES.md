# Milestones

## v12.4 Multi-Repo Project-Tab Harness, Jujutsu Workspace Engine, Cross-Tab Coordinator & Pity-Timer Mesh Scheduler (Shipped: 2026-12-25)

**Phases completed:** 5 phases (`Phases 701–705`), 11/11 plans, 36/36 requirements verified (`100%`), **PR #907** (`6cca8882d7211271c7377ad7e574d21f32a274d1` on `main`, 116 files changed, +13,696 / -965 lines, 17/17 PR CI + 10/10 Merge Queue green) — OpenAI Codex (`gpt-6-luna`) Doubt-Driven reconciliation (`8/8` findings fixed, [`DOUBT-RECONCILIATION.md`](workstreams/project-tabs-jj-pity-mesh-v124/DOUBT-RECONCILIATION.md)) + 5-axis `/gsd-code-review --fix` (`24/24` + `IN-01..03` resolved, [`705-REVIEW-FIX.md`](workstreams/project-tabs-jj-pity-mesh-v124/phases/705-project-command-center-gui-and-chaos-gate/705-REVIEW-FIX.md)) + retroactive-STRIDE security audit (`17/17` threats mitigated, `threats_open: 0`, [`705-SECURITY.md`](workstreams/project-tabs-jj-pity-mesh-v124/phases/705-project-command-center-gui-and-chaos-gate/705-SECURITY.md))  
**Archive (`v12.4`):** [`v12.4-ROADMAP.md`](workstreams/project-tabs-jj-pity-mesh-v124/milestones/v12.4-ROADMAP.md) | [`v12.4-REQUIREMENTS.md`](workstreams/project-tabs-jj-pity-mesh-v124/milestones/v12.4-REQUIREMENTS.md) | [`v12.4-MILESTONE-AUDIT.md`](workstreams/project-tabs-jj-pity-mesh-v124/milestones/v12.4-MILESTONE-AUDIT.md)

**Key accomplishments:**

- **Research Briefs, 12-Pitfall Matrix, Dependabot `jujutsu` Group & Architecture SSOT (`Phase 701`, `RES-01..04`):** Published Anthropic Projects UX, `jj-lib 0.48` multi-agent patterns, and 12-pitfall→invariant briefs; configured `.github/dependabot.yml` to track `jj-lib*`/`jj-*` across `major`/`minor`/`patch` updates; and promoted `docs/src/architecture/multi-repo-project-tabs-jj-pity-scheduler-ssot-2026.md` (`status: "current"`).
- **Colocated `jj-lib 0.48` Workspace Engine & Bookmark Firewall (`Phase 702`, `JJ-01..08`):** Upgraded `Cargo.toml` to `jj-lib = "0.48"` (`rust-version = "1.97.1"`), replaced `DefaultHasher` IDs with strict three-part `(JjChangeId, JjCommitId, JjOperationId)` identity, bounded `SnapshotOptions` with `.gitignore`/`.voxignore` chains, added lock-free `RepoLoader::load_at_head`, collision-free keyed workspaces (`ws-<p>-<r>-<s>-<plen>x<rlen>`), segment-aware `BookmarkFirewall`, non-interactive curation + committed `op restore`, colocated raw-Git import, and `vcs_bridge` (`vox-vcs` `61/61` tests).
- **Multi-Repo Project Capsule, Cross-Tab Intent/Dedup Bus & Conflict Workflow (`Phase 703`, `CAPSULE-01..04`, `COORD-01..05`):** Shipped `ProjectCapsuleV1`, atomic `ProjectCapsuleStore`, deterministic scoped KB shard sync, `CrossRepoChangeStack` with two-phase rollback, source-scoped `CrossTabIntentRegistry`, `EphemeralEnvAllocator`, length-prefixed `vox_crypto::secure_hash` `SingleFlightDedupBus` without lost wakeups, auto-rebase with `update_stale` recovery, and algebraic `ConflictResolutionTask` spawning (`vox-orchestrator-queue` `102/102`).
- **Pity-Timer + Model-Affinity Mesh & Cloud Scheduler + MCP Tools (`Phase 704`, `SCHED-01..06`):** Unified multi-source agent registration (`UiTab`/`Cli`/`Mcp`/`Cron`/`SubAgent`), implemented pure L2 `PityFairQueue` monotonic aging + `<= 75%` monopoly cap + ceiling preemption, integrated GPU VRAM affinity batching with `LocalGpu`/`LanMeshPeer`/`CloudBurst` dispatch and non-colliding `LocalOnly` privacy, and registered 5 MCP tools (`vox_project_*`, `vox_jj_*`, `vox_scheduler_*`) in `catalog.v1.yaml` and `permission-modes.v2.yaml` (`risk_classes_yaml_matches_rust_table` `1/1`).
- **Single-Tab-Per-Project Command Center GUI & 4-Scenario Chaos Gate (`Phase 705`, `GUI-01..05`, `DDD-01..04`):** Built `ProjectTabsBar` (hidden when empty to preserve the `<= 44px` VUV header budget), calm 4-zone bento `ProjectCommandCenterView` with What & Why tooltips, zero emoji slop, `reqSeqRef` stale-switch guard, and inline restore error reporting; verified live Scenarios A–C (`project_tabs_jj_pity_chaos` `3/3`) and Scenario D (Playwright Light & Dark CV captures `2/2`, Vitest `10/10`).

---

## v12.1 Workspace-Aware Polyglot Context, Honest Spoke Routing & Multi-Language Oratio (+ Build-Broker Hardening) (Shipped: 2026-12-25)

**Phases completed:** 6 phases (`Phases 684–689`), 24/24 requirements verified (`100%`), **PR #905** (`8cd57a0d2856d5728706d2e10f854403db802bb2` on `main`, 90 files changed, +7,902 / -360 lines, 17/17 PR CI + Merge Queue green) — 3-cycle OpenAI Codex (`gpt-6-luna`) Doubt-Driven audit (`19` findings fixed, [`DOUBT-RECONCILIATION.md`](workstreams/workspace-context-spokes-v121/DOUBT-RECONCILIATION.md)) + 5-axis `/gsd-code-review --fix` (`5/5` resolved, [`689-REVIEW.md`](workstreams/workspace-context-spokes-v121/689-REVIEW.md)) + retroactive-STRIDE security audit (`6/6` threats closed, `threats_open: 0`, [`689-SECURITY.md`](workstreams/workspace-context-spokes-v121/689-SECURITY.md))  
**Archive (`v12.1`):** [`v12.1-ROADMAP.md`](workstreams/workspace-context-spokes-v121/milestones/v12.1-ROADMAP.md) | [`v12.1-REQUIREMENTS.md`](workstreams/workspace-context-spokes-v121/milestones/v12.1-REQUIREMENTS.md) | [`v12.1-MILESTONE-AUDIT.md`](workstreams/workspace-context-spokes-v121/milestones/v12.1-MILESTONE-AUDIT.md)

**Key accomplishments:**

- **Layer-0 Workspace Fingerprinting & 4-Tier Context Classifier (`Phase 684`, `DETECT-01..04`):** Added bounded zero-subprocess `probe_workspace_fingerprint` in `vox-repository` (`<= 32` entries per fixed dir) and single pure `resolve_workspace_turn_context` in `vox-orchestrator-types` (`ExplicitOverride > TurnSignals > RepoFingerprint > General`), eliminating silent `OrganicSpokeKind::VoxLang` fallback on foreign/unscored turns and handling hybrid `.vox`/`.rs`/`.tsx` switches cleanly with zero new crate edges.
- **KV-Stable Polyglot Harness, Tool Ranking & Scoped Post-Verification (`Phase 685`, `HARNESS-01..04`):** Adapted `build_system_prompt_with_skill` to repo-stable `WorkspaceProfile` with turn-local overrides in `build_volatile_turn_system_rider`, prioritized polyglot edit/search/test/terminal tools on non-`.vox` turns, scoped Vox-monorepo Rust policy detectors strictly to `VoxArch` while retaining `unlinked_crates` for external Rust, and added bounded non-blocking syntax hooks (`python3 -I -B`, `gofmt -e`, pure-Rust TS/JS/Svelte).
- **Honest Spoke & Clutch Routing + Multi-Language `vox-oratio` (`Phases 686–687`, `ROUTE-01..04`, `ORATIO-01..04`):** Threaded `WorkspaceTargetProfile`, `SpokeRoutingPolicy` (`auto | base_plus_harness | pin_spoke`), and `prior_spoke` carryover through `decide()`, `resolve.rs`, and `oMLX` across all 4 clutches so foreign-language turns exclude `vox-lang`/`vox-arch` domain LoRAs; expanded `DomainMode` (`Auto | General | Vox | VoxArch | Rust | TypeScript | Python | Go | Shell`, legacy `"code"` alias) with language-scoped confusion maps, parameterized LLM/slot prompts, and live `IdeContext` across `vox-speech`, `vox-plugin-speech`, MCP, CLI, and GUI mic capture.
- **Axis GUI Controls, Config Persistence, 7-Scenario Matrix & Build-Broker Hardening (`Phases 688–689`, `GUI-CFG-01..04`, `VERIFY-01..04`):** Wired `Loquela` (`Target` selector, `Alt+L`), `BottomStatusBarRoutingPopover` (`Spoke policy`), `OratioStudioView` (`Code Domain`), `ChatExecutionRail`/`<TurnProvenancePill>` receipts, and `VoxConfig` persistence (`2,625/2,625` Vitest + Playwright + `439/439` `vox-gui` Rust tests); verified `polyglot_seven_scenario_workspace_spoke_integration_matrix`; and shipped P0/P1 build-broker hardening (`vox-cargo-shim` + `vox-build-queue`: child-PGID signal forwarding, CPU/memory admission, dedicated `slot_fast` lane, `--broker-run-timeout`, and `contracts/config/env-vars.v1.yaml` registration).

---

## v7.8 Lease-Managed Local Model Supervision, Progressive MENS Readiness, Multi-Factor Auto Model Scoring, Populi QUIC Mesh Inference & Progressive-Disclosure Chat Provenance (Shipped: 2026-12-10)

**Phases completed:** 6 phases (`Phases 459–464`), 24/24 requirements verified (`100%`) — 5-axis `/gsd-code-review --fix` remediated ([`464-REVIEW.md`](workstreams/local-model-lifecycle-v78/phases/464-live-prod-verification-and-cv-flywheel-closure/464-REVIEW.md), [`464-REVIEW-FIX.md`](workstreams/local-model-lifecycle-v78/phases/464-live-prod-verification-and-cv-flywheel-closure/464-REVIEW-FIX.md))  
**Archive (`v7.8`):** [`v7.8-ROADMAP.md`](workstreams/local-model-lifecycle-v78/milestones/v7.8-ROADMAP.md) | [`v7.8-REQUIREMENTS.md`](workstreams/local-model-lifecycle-v78/milestones/v7.8-REQUIREMENTS.md) | [`v7.8-MILESTONE-AUDIT.md`](workstreams/local-model-lifecycle-v78/milestones/v7.8-MILESTONE-AUDIT.md)

**Key accomplishments:**

- **Daemon Lease Supervisor & Progressive MENS Readiness (`Phase 459`, `LIFE-01..04`, `LADDER-01..03`):** Added typed local lifecycle/keep-alive/privacy/fallback config in `vox-config`, centralized `LocalModelSupervisor` on `ServerState` shared with `vox-orchestrator-d` (`0 -> 1` auto-warm, `1 -> 0` graceful shutdown + Ollama eviction, serialized `hot_swap`), and classified runs via `MensCatalog::inspect_readiness` (`ServeablePassed`, `TrainedUngated`, `TrainingInProgress`, `HubPullablePassed`).
- **Unified Scorer, Populi QUIC Dispatch & Persisted Chat Provenance (`Phases 460–462`, `SCORE-01..04`, `MESH-01..04`, `PROV-01..03`):** Unified scoring and `routing_explain` (`8/8` tests), verified `vox-mesh-transport` / `vox-actor-runtime` QUIC & cascade gating, wired `provenance` + `events` DTO persistence (`5/5` tests), and upgraded `ChatTranscript.tsx` (`13/13` tests) and `TurnTrace.tsx` (`9/9` tests) with `<TurnProvenancePill>` + `⋯` overflow menus.
- **Cross-Surface CLI/MCP/GUI Parity & Verification (`Phases 463–464`, `LADDER-04`, `PROV-04`, `CV-01..04`):** Added `vox_local_model_{status,up,down,swap,pull}` (`2/2`), `vox model local` (`2/2`), `operations-verify` (`1455` rows), Axis GUI controls (`BottomStatusBarRoutingPopover`, `Loquela`, `ChatExecutionRail`, `MensServePanel`, `Populi` peer controls — `140/140` Vitest + `19/19` 5-guard pass), promoted `docs/src/architecture/local-mesh-cloud-lifecycle-and-routing-research-2026.md` (`status: "current"`), and emitted `contracts/reports/v78-live-routing-and-lifecycle-proof.v1.json`.

---

## v9.1 Honest Docs Reality Audit, Auto-Indexed Multi-Repo KB, Uncapped Polyglot OpenWiki & 4-Gate LLM Self-Healing (Shipped: 2026-12-09)

**Phases completed:** 7 phases (`Phases 534–540`), 28/28 requirements verified (`100%`)  
**Archive (`v9.1`):** [`v9.1-ROADMAP.md`](workstreams/openwiki-self-healing-docs-ssot-v91/milestones/v9.1-ROADMAP.md) | [`v9.1-REQUIREMENTS.md`](workstreams/openwiki-self-healing-docs-ssot-v91/milestones/v9.1-REQUIREMENTS.md) | [`v9.1-MILESTONE-AUDIT.md`](workstreams/openwiki-self-healing-docs-ssot-v91/milestones/v9.1-MILESTONE-AUDIT.md)

**Key accomplishments:**

- **Honest Ground-Truth Resolver, Partitioned Multi-Repo KB & Uncapped OpenWiki (`Phases 534–538`, `426/426` tests):** Removed deleted-crate resolver masks, shipped `(repository_id, corpus_tier)` KB sharding, eliminated OpenWiki file/entry/crate caps via `vox-graph-reader` AST spans, shipped `golden-drift-eval-set.v2.json` (`89` real pairs: `97.9%` precision, `0.9%` FPR), 4-gate Tier-2 NLI prose healing, and `v91_self_healing_openwiki_e2e_proof`, emitting `contracts/reports/v91-self-healing-openwiki-audit-proof.v1.json`.

---

## v9.9 All Spokes, All Sizes, Rejection-Sampled CoT Distillation & Hub Parity (Closed: 2026-12-10)

**Phases completed:** 7 phases (`Phases 584–590`), empirical Stage 1–3 Metal gate evaluation complete  
**Archive (`v9.9`):** [`v9.9-ROADMAP.md`](workstreams/mens-all-spokes-all-sizes-v99/milestones/v9.9-ROADMAP.md) | [`v9.9-REQUIREMENTS.md`](workstreams/mens-all-spokes-all-sizes-v99/milestones/v9.9-REQUIREMENTS.md) | [`v9.9-MILESTONE-AUDIT.md`](workstreams/mens-all-spokes-all-sizes-v99/milestones/v9.9-MILESTONE-AUDIT.md)

**Key accomplishments:**

- **504-Task Rust 2024 Bank, 5-Size Baselines & On-Policy CoT Distillation (`Phases 584–586`):** Built leak-free `bank_v99` (`504` tasks), recorded frozen `0.8B`–`27B` Metal baselines, and generated on-policy `Qwen/Qwen3.5-9B` CoT distillation without boilerplate `<think>` text.
- **Stage 1–3 Empirical Metal Gate Evaluation (`Phases 587–590`):** Executed sequential Metal spoke runs (`v115-rust-4b-smart-v1` `28/80`, `v115-rust-4b-rpo-v1` `25/80`, `v11-vox-lang-4b` `0/64`, `v11-vox-lang-4b-v2` paused step `301`, `v11-vox-arch-9b` `34/64` & `39/80` `rust_bench`, `v11-ui-interop-9b` `26/64`), recording `contracts/reports/mens-v11-spoke-summary.json` with unpromoted runs safely held back by blocking McNemar gates (`promoted: false`).

---

## v11.5 Mens Smart-Tuning Pipeline — Reference-Anchored Full-Vocab KL & RPO, Corrective Diff Spans & Leak-Free Compiler-Feedback RFT (Shipped: 2026-12-09)

**Phases completed:** 4 phases (`Phases 646–649`), 15/15 requirements verified (`100%`) — cross-model Doubt-Driven Development reconciled (`23/23` findings across Gemini `SM-01..10` + OpenAI Codex `gpt-6-luna` `CX-01..13`, [`DOUBT-RECONCILIATION.md`](workstreams/mens-smart-tuning-pipeline-v115/DOUBT-RECONCILIATION.md)) + 5-axis `/gsd-code-review --fix` remediated (`5/5` Critical, `7/7` Warning, [`649-REVIEW.md`](workstreams/mens-smart-tuning-pipeline-v115/649-REVIEW.md), [`649-REVIEW-FIX.md`](workstreams/mens-smart-tuning-pipeline-v115/649-REVIEW-FIX.md))  
**Archive (`v11.5`):** [`v11.5-ROADMAP.md`](workstreams/mens-smart-tuning-pipeline-v115/milestones/v11.5-ROADMAP.md) | [`v11.5-REQUIREMENTS.md`](workstreams/mens-smart-tuning-pipeline-v115/milestones/v11.5-REQUIREMENTS.md) | [`v11.5-MILESTONE-AUDIT.md`](workstreams/mens-smart-tuning-pipeline-v115/milestones/v11.5-MILESTONE-AUDIT.md)

**Key accomplishments:**

- **Zero-Extra-VRAM Frozen Reference Pass, Chunked Full-Vocab Forward KL & Reference-Anchored RPO (`Phase 646`, `REF-01..04`):** Added synchronous thread-local RAII LoRA bypass (`qlora_rs::with_lora_disabled` / `is_lora_disabled`) across all three `QuantizedLinear` entrypoints (`forward`, `forward_padded_gemm`, `forward_f32_head`); implemented chunked (`CE_ROW_CHUNK_SIZE = 256`) full-vocabulary forward KL-to-Base regularization $D_{\text{KL}}(\pi_{\text{ref}} \| \pi_\theta)$ (`--kl-beta`) across `NoGradPreflight`, `EagerTape`, `Checkpointed`, and `W-BFD` packed forwards; upgraded `orpo.rs` to Reference-Anchored Preference Optimization (`--dpo-beta` with `--orpo-lambda > 0` + optional `kl_beta` on `chosen`) running reference passes prior to retaining checkpoint segments; and wired field-tagged `finetune_contract_digest` + `fingerprint_file_with_objective` checkpoint resume protection.
- **`SyntaxSpan` Alignment Bugfixes & Corrective Post-`</think>` Diff-Span Token Weighting (`Phase 647`, `SPAN-01..04`):** Fixed four latent `HEAD` `SyntaxSpan` defects (`#[serde(default)]` on `SyntaxSpan.kind`, causal target shift `tw.get(i + 1)` in `build_token_mask_vec`, verified `<|im_end|>` suffix rebasing `rebase_syntax_spans_to_chatml_assistant`, and unweighted `supervised_tokens` / `supervised_mask_sum_preview` with per-document packing weight normalization in `forward_packed_masked_ce`), and added firewalled per-line LCS `--diff-focus-weight >= 1.0` in `build-rust-spoke-mix`.
- **Leak-Free AST-Hardened Compiler-Diagnostic RFT Self-Repair & Stratified Anchor Cap (`Phase 648`, `RFT-01..04`):** Shipped `verify_standalone_rust_2024_compile_only` (no `test_code`, `scan_forbidden` + `syn::File` `scan_ast_forbidden`, `0o700` random `SandboxDir`, file-backed stdio, `--error-format=short --color=never`, path scrubbing, `<= 1,200`-char diagnostic cap), char/semicolon-safe `#[test]`/`#[cfg(test)]` stripping, post-loop `distill-rust-rft --compiler-repair` normalizing repaired wins to `direct_code`, and deterministic `BTreeMap` round-robin `build-rust-spoke-mix --max-anchor-ratio <0..1> --seed <u64>` (`vox_crypto::fast_hash`).
- **Cross-Crate Parity Gates, Metal Plugin Sync & Architecture SSOT (`Phase 649`, `GATE-01..03`):** Verified 100% TDD pass across `vox-tensor`, `vox-plugin-mens-candle-core` + `sameness_gate`, `vox-plugin-mens-candle-metal`, `vox-plugin-mens-candle-cuda`, `vox-populi --features mens-train`, `vox-corpus`, and `vox-ml-cli`, cleared `vox-arch-check` (`0` errors), synced release `mens-candle-metal`, and published [`docs/src/architecture/mens-smart-tuning-pipeline-ssot-2026.md`](../docs/src/architecture/mens-smart-tuning-pipeline-ssot-2026.md) (`vox-doc-pipeline --lint-only` `0` hard errors).

---

## v11.3 Orchestrator Unified Selection Funnel, Closed-Loop Self-Improvement & Autonomic Telemetry Daemon (Shipped: 2026-12-09)

**Phases completed:** 5 phases (`Phases 635–639`, building on `v11.1` `Phases 628–634`), 20/20 `v11.3` + 28/28 `v11.1` requirements verified (`100%`), `PR #776` (`5980cb82625d20f3aac06ae55f9ad4c312fe113f`), `vox-ops` (`983e936`) — `/gsd-code-review --fix` + 5-axis security audit remediated ([`639-REVIEW.md`](workstreams/orchestrator-self-improvement-v113/phases/639-thinking-budgets-capability-ledger-gui-and-e2e-audit/639-REVIEW.md), [`639-REVIEW-FIX.md`](workstreams/orchestrator-self-improvement-v113/phases/639-thinking-budgets-capability-ledger-gui-and-e2e-audit/639-REVIEW-FIX.md))  
**Archive (`v11.3`):** [`v11.3-ROADMAP.md`](workstreams/orchestrator-self-improvement-v113/milestones/v11.3-ROADMAP.md) | [`v11.3-REQUIREMENTS.md`](workstreams/orchestrator-self-improvement-v113/milestones/v11.3-REQUIREMENTS.md) | [`v11.3-MILESTONE-AUDIT.md`](workstreams/orchestrator-self-improvement-v113/milestones/v11.3-MILESTONE-AUDIT.md)  
**Archive (`v11.1`):** [`v11.1-ROADMAP.md`](workstreams/orchestrator-gemini-telemetry-e2e-v111/milestones/v11.1-ROADMAP.md) | [`v11.1-REQUIREMENTS.md`](workstreams/orchestrator-gemini-telemetry-e2e-v111/milestones/v11.1-REQUIREMENTS.md) | [`v11.1-MILESTONE-AUDIT.md`](workstreams/orchestrator-gemini-telemetry-e2e-v111/milestones/v11.1-MILESTONE-AUDIT.md)

**Key accomplishments:**

- **Multi-Mode Gemini Auto-Discovery, Pinned Ed25519 Helios Telemetry & Closed-Loop Learning (`v11.1`, `Phases 628–634`):** Stored Clavis `GEMINI_API_KEY`, shipped `SSL_CERT_FILE`/`CURL_CA_BUNDLE` PEM root loading + `<2s` non-blocking `vox model explain`, added `GoogleDirectCatalog` (`x-goog-api-key` header auth, pagination, Dec 2026 Gemini 3.5/3.8/4.x & Gemma 4 discovery, HTTP 404 tombstoning), decoupled `CostPreference::Balanced` & `RiskPosture::Low` across `free`/`efficiency`/`balanced`/`genius`, switched public model hashes to domain-separated `vox-crypto` BLAKE3 + poison-pill spool quarantine, migrated Coolify Helios `vox-ops-server` (`vox_ops.telemetry_ingest.events`), and closed Empirical Bayes `OperatorFleet` signed bundle hydration.
- **Dogfood Correctness, Single `decide()` Funnel & Universal Facade Telemetry (`v11.3`, `Phases 635–637`):** Fixed `.vox/` directory script-detection hijack in `vox chat`, raised unary LLM timeout to `120s` (verified on live `88.77s`, `3,922`-token architecture turn), preserved Helios bundle priors on cold models in `explain.rs`, unified lock-free `:11435` `VoxLocal` probing + `vox-gamify` header auth & `local_only` privacy enforcement, routed `select()`/`FreeTierRouter`/legacy resolvers through `decide()` (`select.rs` reduced under `1,600` LoC) with bounded `±0.05` Thompson exploration and `SocratesEscalationVerdict`, emitted universal `TelemetryEvent::ModelCall` from `vox_actor_runtime::llm` (`chat`, `infer_with_retry`, `stream`), isolated synthetic `[bench:*]`/`[canary:*]` rows from production scoreboards, and added 1-hop 404 failover honoring `replacement_hint`.
- **Single-Leader Autonomic Worker, Dialect Thinking Budgets, Scoped Capability Ledger & GUI Diagnostics (`v11.3`, `Phases 638–639`):** Built hard-link atomic `AutonomicLeaseLock` + periodic spool drain (`15m`), signed Helios bundle sync (`6h`), and `$0.02/day` micro-shadow canary planning; added deterministic offline cross-catalog peer pricing enrichment, dialect-specific thinking budget headroom (`Gemini`, `Anthropic`, `OpenAI o1/o3/o4`, `OpenRouter`) with `ryu`-preserving `f32` serialization, provider-scoped 24h `ModelCapabilityOverrideLedgerV1`, dry-run GUI routing diagnostics (`vox-orchestrator-mcp::gui_ops::models`), and remediated all 26 review/security findings across `850/850` unit tests + live Helios bundle `2026.12.09.1` verification.

---

## v11.0 VUV v2 Compile-Time Guarantee Engine, Svelte 5 + Tauri 2 Codegen, Apple Silicon `oMLX`, Clutch CV Flywheel & VoxAxis `.vox` Self-Hosting (Shipped: 2026-12-08)

**Phases completed:** 10 phases (`Phases 599–608`), 48/48 requirements mapped & verified (`100%`; `Phase 607` Metal GPU run scheduled under 1-GPU discipline) — post-milestone 5-axis code & security review remediated ([`608-REVIEW.md`](workstreams/vuv-svelte-tauri-flywheel-v110/phases/608-voxaxis-in-place-vuv-self-hosting-and-cv-convergence/608-REVIEW.md), [`608-REVIEW-FIX.md`](workstreams/vuv-svelte-tauri-flywheel-v110/phases/608-voxaxis-in-place-vuv-self-hosting-and-cv-convergence/608-REVIEW-FIX.md))  
**Archive:** [`v11.0-ROADMAP.md`](workstreams/vuv-svelte-tauri-flywheel-v110/milestones/v11.0-ROADMAP.md) | [`v11.0-REQUIREMENTS.md`](workstreams/vuv-svelte-tauri-flywheel-v110/milestones/v11.0-REQUIREMENTS.md) | [`v11.0-MILESTONE-AUDIT.md`](workstreams/vuv-svelte-tauri-flywheel-v110/milestones/v11.0-MILESTONE-AUDIT.md)

**Key accomplishments:**

- **VUV v2 35-Check Compile-Time UI Engine, 30-Primitive Vocabulary & Structural UI Lifters (`Phases 599–601`):** Elevated all 35 historical VoxAxis runtime defect classes (`validate_palette`, `validate_layout`, `validate_totality`, `validate_typography`, `validate_overlay`) into blocking WebIR errors across `Target::TypeScript`, `Target::SvelteTs`, and `vox-rn-codegen`; expanded to 30 closed-signature primitives; shipped `vox import-ui` (`ui_lifter.rs`) and zero-`any` `vox import-types` (`type_importer.rs`); and added schema-typed route `search:`, `loader` type-flow, `@cache` purity checking, and `@live` stream lowering.
- **First-Class Svelte 5 Runes + Tauri 2 `Channel<T>` Full-Stack & `Syntax-K` Token Savings (`Phases 602–603`):** Shipped `crates/vox-codegen-svelte` (pure Svelte 5 `$props`/`$state`/`$derived`/`$effect`/`{#snippet}`, `.svelte.ts` universal stores, zero Svelte 4 syntax), typed `#[tauri::command]` + `Channel<T>` IPC + `@uses` `capabilities/default.json` ACL generation (`vox-tauri-codegen`), `vox check --for-llm`, `<= 250`-token Stage-1 CV repair digests (`cv_digest.rs`), and the standalone E2E-verified `examples/golden/svelte_tauri_workbench/`.
- **Apple Silicon `oMLX` Serving, 8-Spoke Training Firewall, Clutch In-Chat CV Flywheel & VoxAxis `.vox` Self-Hosting (`Phases 604–608`):** Integrated `ProviderType::OmlxLocal` (`:8000/v1`, `.no_proxy()` loopback probe, offline embed/rerank fallback) and byte-deterministic Candle-to-MLX LoRA export (`mlx_export.rs`); locked `contracts/mens/spoke-scope-policy.v1.yaml` + 16-suite `HeldoutFirewall` (`0` leaks); wired `<ChatCvFlywheelReceipt>` Before/After `clip-path` wipe loupe into Chat; self-hosted **7 live VoxAxis surfaces in `.vox`** (`vox ci gui-vuv-sync --check`, `48/48` Playwright CV captures passing at `meanVlmOverallScore = 0.9566`); and shipped the dynamic `voxlang.org` GUI auto-tour + inline `<VoxCvBeforeAfterLoupe />`, crisp `@2x` schematics, `6.5s–7.5s` 5-stop guided tours, and deduplicated README/`voxlang.org` copy.

---

## v10.1 Axis Accounts, Gigme-Style Sidebar & Account-Linked Telemetry (Shipped: 2026-12-06)

**Phases completed:** 7 phases (`Phases 598–604`), 31/31 requirements verified (`100%`) — post-milestone 5-axis code review & security audit remediated ([`v10.1-REVIEW.md`](workstreams/axis-accounts-sidebar-v101/v10.1-REVIEW.md), [`v10.1-SECURITY-AUDIT.md`](workstreams/axis-accounts-sidebar-v101/v10.1-SECURITY-AUDIT.md), [`v10.1-REVIEW-FIX.md`](workstreams/axis-accounts-sidebar-v101/v10.1-REVIEW-FIX.md))  
**Archive:** [`v10.1-ROADMAP.md`](workstreams/axis-accounts-sidebar-v101/milestones/v10.1-ROADMAP.md) | [`v10.1-REQUIREMENTS.md`](workstreams/axis-accounts-sidebar-v101/milestones/v10.1-REQUIREMENTS.md) | [`v10.1-MILESTONE-AUDIT.md`](workstreams/axis-accounts-sidebar-v101/milestones/v10.1-MILESTONE-AUDIT.md)

**Key accomplishments:**

- **Gigme-Style Drag-Snap Sidebar (`Phase 598`):** Replaced close/hide toggles with a persistent `56px` icon rail <-> `220px` full sidebar snapping at the `138px` midpoint, full keyboard/ARIA separator controls, `Mod+B`, 4-theme `--color-nav-*` semantic token styling, and `shell-persistence.v1.yaml` migration (`7/7` Playwright Chromium tests green).
- **Multi-Account Core, Clavis Keychain & GUI/CLI Parity (`Phases 599–602`):** Shipped `crates/vox-account` and `vox-oauth-pkce` with offline local profiles adopting `<data_dir>/vox.db` in place, per-account `<data_dir>/accounts/<id>/` isolation, OS Keychain token storage, Google/GitHub loopback PKCE + GitHub `--no-browser` device flow, single-flight cross-process refresh locking, and `EmailRelayProvider` backed by `~/dev/vox-ops` `vox-ops-auth-relay` (OTP + loopback magic-link, bearer-authenticated sync, CRLF/attempt/rate-limit hardening).
- **Account-Linked Pseudonymous Telemetry & Opt-In Encrypted Sync (`Phases 603–604`):** Unified `gui.telemetry` with `vox_telemetry::config::ConsentState`, added rotatable `tsub_<32hex>` opt-in attribution attached consistently across CLI preview and upload batches with multi-account spool purge on deny/rotation, hardened `vox-ops-telemetry-ingest` + fenced PostgreSQL 17 DDL, and shipped client-side ChaCha20-Poly1305 encrypted outbox sync (`16/16` unscoped `vox-account`, `23/23` `vox-oauth-pkce`, `18/18` `vox-ops --offline`, `91/91` Vitest, `7/7` Playwright, `cross-repo-parity OK`, `standalone-sovereignty OK`).

---

## v9.6 High-Signal Deduplicated Corpus (`dogfood_v7`), Gap-Filled Intelligence, `W-BFD` Packing & 5/5 Gated Qwen3.5/3.8 Ladder Release (Shipped: 2026-11-30)

**Phases completed:** 5 phases (`Phases 565–569`, building on `v9.4`/`v9.5` `Phases 547–564`), 21/21 requirements verified (`100%`) — `/gsd-code-review --fix` applied ([`569-REVIEW.md`](workstreams/mens-corpus-intelligence-balance-v96/phases/569-hf-github-sync-summary/569-REVIEW.md), [`569-REVIEW-FIX.md`](workstreams/mens-corpus-intelligence-balance-v96/phases/569-hf-github-sync-summary/569-REVIEW-FIX.md))  
**Archive:** [`v9.6-ROADMAP.md`](workstreams/mens-corpus-intelligence-balance-v96/milestones/v9.6-ROADMAP.md) | [`v9.6-REQUIREMENTS.md`](workstreams/mens-corpus-intelligence-balance-v96/milestones/v9.6-REQUIREMENTS.md) | [`v9.6-MILESTONE-AUDIT.md`](workstreams/mens-corpus-intelligence-balance-v96/milestones/v9.6-MILESTONE-AUDIT.md)

**Key accomplishments:**

- **Zero-New-Dep Structural AST Deduplicator & 6-Suite Containment Firewall (`Phase 565`):** Shipped dual-stream `vox_compiler::lexer::lex` canonicalization (`xxh3_128` positional $\alpha$-renaming + `16×4` Tabulation MinHash LSH + Greedy Farthest-Point Sampling) pruning `92%` of synthetic template clones (`3,933 -> 2,070` rows, `-47.4%` rows / `-37.2%` chars / `-35.0%` bytes vs `dogfood_v6`), recovered all 14 first-class Vox constructs (`construct_richness_mean = 0.2219`) + `200` real `vox check` `error_correction` pairs, and hardened `eval-gate` to fail-closed 8-gram containment across all 6 canonical held-out suites.
- **Verified Intelligence Gap-Fill, Multi-Step `<think>` Refresh & `W-BFD` Sequence Packing (`Phases 566–568`):** Added `vox mens corpus distill-gaps` + `build-v7` (`100%` `vox_compiler::eval::Interpreter` + `wrong_stub` anti-tautology verified), `200` `<think> -> executable .vox` bridge rows, `130` concrete per-statement interpreter state-table traces, `170` 18-domain exact-arithmetic competition-math derivations (`dogfood_v7` `v2`, BLAKE3 `cf9d8df9a45c7470fb24dbd18c6027df`), and Windowed Best-Fit Decreasing (`W-BFD`, `W = 64`) packing (`2.30×` faster training on `0.8B`, `28,492` MiB peak `-61.2%` on `27B` with 256-row chunked `lm_head`).
- **5/5 Gate-Passed Hugging Face Ladder, Immutable Datasets & Desktop `voxup` Closure (`Phases 567–569`):** Promoted and verified all 5/5 ladder rungs `in_sync` & `passed` under unchanged `eval-gates-ladder.yaml` (`0.8B v4` `82.7%` v1 / `16.9%` v2; `2B v3` `75.0%` v1 / `24.1%` v2; `4B v2` `80.8%` v1 / `53.6%` v2; `9B v2` `76.9%` v1 / `53.0%` v2 `+10.2 pp` / `91.4%` `vox_think` / `62.5%` `math500_think`; **`27B v1` `86.5%` v1 / `136/166 = 81.9%` v2 / `99.2%` `vox_think` [$p = 0.500$]**), tagged `vox-mens-data-vox-lang` `v2` & `vox-mens-eval-vox-lang-bench` `v1`, refreshed `vox-mens-index`, `vox-mens-playground` Space, and the 9-item HF Collection, and resolved `CR-01..05` + `WR-01..08` + `IN-02..03` (including same-volume `.hf-stage` hard-link staging and `voxup` macOS `universal-apple-darwin` + symlink/permission preservation).

---

## v9.0 Frontpage GUI Tour Refresh, Early Interactive Carousel, Load-Time Optimization & CV Flywheel (Shipped: 2026-11-19)

**Phases completed:** 3 phases (`Phases 533–533.2`), 16/16 requirements verified (`100%`) — `/gsd-code-review --fix` applied ([`533.2-REVIEW.md`](workstreams/frontpage-gui-tour-loadtime-cv-v90/533.2-REVIEW.md), [`533.2-REVIEW-FIX.md`](workstreams/frontpage-gui-tour-loadtime-cv-v90/533.2-REVIEW-FIX.md))  
**Archive:** [`v9.0-ROADMAP.md`](workstreams/frontpage-gui-tour-loadtime-cv-v90/milestones/v9.0-ROADMAP.md) | [`v9.0-REQUIREMENTS.md`](workstreams/frontpage-gui-tour-loadtime-cv-v90/milestones/v9.0-REQUIREMENTS.md) | [`v9.0-MILESTONE-AUDIT.md`](workstreams/frontpage-gui-tour-loadtime-cv-v90/milestones/v9.0-MILESTONE-AUDIT.md)

**Key accomplishments:**

- **Vox Axis Source Fixes & 16 Clean `16:10` Captures (`Phases 533–533.1`):** Fixed rightmost DAG node clipping (`ResearchDagCanvas.tsx`), inline markdown bold rendering (`ArenaComparisonCard.tsx`), 4-row inspector clipping (`ImperiumInspector.tsx`), and nested ARIA interactive roles (`SessionSidebarSection.tsx`, `session-rail-actions.spec.ts`), then recaptured `16` glitch-free `1280×800` Axis surfaces (`LIVE` status bar, `33-surface` chrome, `0` toast overlays, `axeViolations: 0`, `outerOverflowPx: 0`) plus rebuilt animated WebP tours (`vox_language_suite_tour.webp` `4.52 MiB -> 376.3 KiB`, `axis_hero_tour.webp` `1.07 MiB -> 413.9 KiB`) and static hero frame (`vox_hero_banner.webp` `812.7 KiB -> 86.7 KiB`).
- **Measured Load-Time & Payload Reduction (`Phase 533`):** Eliminated eager below-fold downloads, added hero `<link rel="preload" fetchpriority="high">` + intrinsic aspect attributes, and produced graphical benchmark comparison ([`voxlang-frontpage-loadtime-before-after.webp`](../docs/src/assets/voxlang-frontpage-loadtime-before-after.webp)): `10 Mbps` WAN initial `window.load` fell `-94.5%` (`5,824.3 ms -> 318.8 ms`), `LCP` fell `-86.9%` (`2,436 ms -> 320 ms`), initial eager image transfer fell `-98.7%` (`7,048,418 B -> 89,028 B`), full-scroll image footprint fell `-90.5%` (`9,081,540 B -> 859,682 B` after Phase `533.1` carousel consolidation), with `CLS = 0`.
- **Early Interactive `<VoxGuiTourCarousel />`, Alignment Fixes & Doc Quality (`Phases 533.1–533.2`):** Defeated Starlight `.sl-markdown-content` sibling margin leaks via `not-content` + uniform flexbox buttons/tabs (`VoxPlayground.astro`, `VoxLeaderboardArena.astro`, `reader-layout.css`, `<= 2px` row variance), promoted 9-surface `<VoxGuiTourCarousel />` above `#why-vox`, equalized onboarding & `<CardGrid>` row cards, deduplicated redundant prose/diagrams across `index.mdx`, `how-to-*`, and flagship tutorials, and resolved `CR-01..07` across CLI/serde JSON examples, WAI-ARIA `tabpanel` semantics, Fail-Closed Axe checks, and portable test output paths.

---

## v8.9 Adversarial `voxlang.org` Audit, `.mdx` / HTML Backtick Fixes, Bespoke Infographics & Deep Cross-Link Overhaul (Shipped: 2026-11-18)

**Phases completed:** 7 phases (`Phases 526–532`), 28/28 requirements verified (`100%`) — `/gsd-code-review --fix` applied ([`532-REVIEW.md`](workstreams/adversarial-docs-graphics-crosslink-overhaul-v89/532-REVIEW.md), [`532-REVIEW-FIX.md`](workstreams/adversarial-docs-graphics-crosslink-overhaul-v89/532-REVIEW-FIX.md))
**Archive:** [`v8.9-ROADMAP.md`](workstreams/adversarial-docs-graphics-crosslink-overhaul-v89/milestones/v8.9-ROADMAP.md) | [`v8.9-REQUIREMENTS.md`](workstreams/adversarial-docs-graphics-crosslink-overhaul-v89/milestones/v8.9-REQUIREMENTS.md) | [`v8.9-MILESTONE-AUDIT.md`](workstreams/adversarial-docs-graphics-crosslink-overhaul-v89/milestones/v8.9-MILESTONE-AUDIT.md)

**Key accomplishments:**

- **`.mdx` Engine, Showcase HTML & Verifier Fixes (`Phase 526`):** Updated `remarkStripTitleH1` (`SKIP_TYPES` skipping `mdxjsEsm` and `mdxFlowExpression`) with AST unit coverage, purged raw backtick leaks across `docs/src/index.mdx`, `how-to-axis-workbench.md`, `how-to-scientia-publication.md`, and `tut-deep-research-and-scientia.mdx`, and fixed quoted positional arg tokenization in `scripts/docs/tutorial-verify.vox`.
- **3 Dual-Theme Architectural Infographics (`Phase 527`):** Produced and staged `scientia-research-arxiv-flywheel.webp`, `federated-kb-openwiki-arch.webp`, and `non-modal-doc-studio-formats.webp` under both `docs/src/assets/axis/` and `docs-astro/public/assets/axis/`.
- **Flagship Tutorials, Corpus Gaps & Regression Guard (`Phases 528–531`):** Deepened `tut-deep-research-and-scientia.mdx` and `tut-knowledgebase-and-openwiki.mdx`, modernized sibling tutorials (`tut-getting-started.md`, `tut-first-app.md`, `tut-ui-integration.md`, `tut-actor-basics.md`), replaced/upgraded `ref-search.md`, `gui-navigation.md`, `external-repositories.md`, `scientia-ssot-handbook.md`, `ref-syntax.md`, `glossary.md`, `faq.md`, `why-vox-for-ai.md`, `expl-architecture.md`, `expl-ai-orchestration.md`, and `vox-deep-research-primer.md`, fixed truncated frontmatter descriptions, added `docs-astro/tests/build-output/v89-quality.spec.ts`, and tightened the facet backlog (`662 -> 649` docs).
- **Pre-Merge Code Review & SSOT Closure (`Phase 532`):** Remediated `CR-01..10` across `vox-scientia`, `vox-db` (`set_publication_queue_stage` via TDD), `vox-orchestrator-mcp`, `vox-doc-pipeline`, `vox-gui/ui`, `contracts/db/baseline-version-policy.yaml`, `docs/src/`, and `README.md`, verifying `vox audit arch`, `vox ci ssot-drift`, `vox-doc-pipeline --lint-only`, `astro build` (`934` pages), `node:test` (`1084/1084`), Playwright (`43 passed, 1 skipped`), and Vitest (`6/6` touched files, `53/53` tests).

---

## v8.8 `voxlang.org` Tutorials, Federated KB/OpenWiki & Axis Guide Upgrade (Shipped: 2026-11-18)

**Phases completed:** 6 phases (`Phases 520–525`), 24/24 requirements verified (`100%`)
**Workstream:** [`ROADMAP.md`](workstreams/voxlang-tutorials-kb-openwiki-docs-v88/ROADMAP.md) | [`REQUIREMENTS.md`](workstreams/voxlang-tutorials-kb-openwiki-docs-v88/REQUIREMENTS.md)

- Converted 10 verified dual-theme `v8.7` Axis GUI captures into `.webp` showcases and authored interactive `.mdx` flagship tutorials (`tut-deep-research-and-scientia.mdx`, `tut-knowledgebase-and-openwiki.mdx`) with compiling `.vox` playground labs, alongside upgrades across `tut-getting-started.md`, `tut-fullstack-walkthrough.mdx`, `tut-workflow-durability.md`, `how-to-axis-workbench.md`, `how-to-scientia-publication.md`, `how-to-ai-agents.md`, `how-to/index.md`, and `docs/src/index.mdx` (`why_vox` parity preserved).

---

## v8.7 Workspace-Wide Non-Modal Doc Dock & Multi-Surface E2E Closure (Shipped: 2026-11-18)

**Phases completed:** 6 phases (`Phases 514–519`), 24/24 requirements verified (`100%`)
**Workstream:** [`ROADMAP.md`](workstreams/workspace-doc-dock-and-e2e-closure-v87/ROADMAP.md) | [`REQUIREMENTS.md`](workstreams/workspace-doc-dock-and-e2e-closure-v87/REQUIREMENTS.md)

- Shipped `resolve_workspace_doc_path` across `docs/src`, `docs/wiki`, repo root, `contracts`, `crates`, `scripts`, and `~/.vox/library/` (blocking `.env*` & `..` traversal while fixing `docs/src/docs/src/` double-prefixing and supporting `.rs`/`.ts`/`.tsx`/`.sql`), wired the `vox://open-doc` event bus for `MemoryView` and `ResearchView` -> `DocReader.tsx`, and repaired `coldStartJourneys.test.tsx`.

---

## v8.6 Research Above-Fold Synthesis, Discovery Dedup & Non-Modal Markdown Studio (Shipped: 2026-11-18)

**Phases completed:** 7 phases (`Phases 507–513`), 28/28 requirements verified (`100%`)
**Workstream:** [`ROADMAP.md`](workstreams/research-above-fold-synthesis-and-discovery-dedup-v86/ROADMAP.md) | [`REQUIREMENTS.md`](workstreams/research-above-fold-synthesis-and-discovery-dedup-v86/REQUIREMENTS.md)

- Promoted synthesized research reports above the fold in `ResearchView` alongside past-session keyword filtering (`research-history-filter-input`) and 1-click Domain Mode cycling, deduplicated `DiscoverySurface` / `ActivitySurface` chrome via `EmbeddedSurfaceProvider` + `visibilitychange` sync, tightened `MemoryView` citation rows, and converted `DocViewerDrawer` + `DocReader` into a non-modal docked Markdown/multi-format studio (`aria-modal="false"`, `Read | Split | Edit` persistence).

---

## v8.5 Research Click-Tax Elimination, Wave Steering & Unified KB Scoping (Shipped: 2026-11-18)

**Phases completed:** 6 phases (`Phases 501–506`), 24/24 requirements verified (`100%`)
**Workstream:** [`ROADMAP.md`](workstreams/research-click-tax-observability-and-control-v85/ROADMAP.md) | [`REQUIREMENTS.md`](workstreams/research-click-tax-observability-and-control-v85/REQUIREMENTS.md)

- Eliminated click tax and copy-paste ID friction across `Research`, `Memory`, `Scientia`, `Claims`, `Search Index`, and `Publications`; exposed subquery/domain/pruning observability + mid-flight `+1 Wave Refinement` steering; unified `Repo-Local KB` / `Global Library` indexing vs. `kb_findings` quarantine; and added `VoxGraphStatusPanel` shard diagnostics.

---

## v8.4 Research UX Journey, Statistical Archetypes & Live KB Preflight (Shipped: 2026-11-18)

**Phases completed:** 6 phases (`Phases 495–500`), 24/24 requirements verified (`100%`)
**Workstream:** [`ROADMAP.md`](workstreams/research-ux-journey-and-power-v84/ROADMAP.md) | [`REQUIREMENTS.md`](workstreams/research-ux-journey-and-power-v84/REQUIREMENTS.md)

- Modeled the Research, Federated KB, Discovery Review, and Publications Studio journeys around 4 statistical researcher archetypes, added debounced Live KB Prior-Art Preflight (`vox_search_query`), and shipped an interactive epistemic Confidence Gate.

---

## v8.3 Unified Research, Federated KB & Scientia Publication Flywheel (Shipped: 2026-11-18)

**Phases completed:** 6 phases (`Phases 489–494`), 24/24 requirements verified (`100%`)
**Workstream:** [`ROADMAP.md`](workstreams/unified-research-kb-publication-flywheel-v83/ROADMAP.md) | [`REQUIREMENTS.md`](workstreams/unified-research-kb-publication-flywheel-v83/REQUIREMENTS.md)

- Closed the end-to-end loop connecting active `ResearchView`, 3-layer federated KB (`vox_baseline`, `~/.vox/library/`, `docs/wiki/`), and autonomous `Scientia` discovery-to-publication (`PublicationsView`).

---

## v8.2 Scientia Publication Classification, 7-Stage Lifecycle & `arXiv.org` Control Studio (Shipped: 2026-11-18)

**Phases completed:** 6 phases (`Phases 483–488`), 24/24 requirements verified (`100%`)
**Workstream:** [`ROADMAP.md`](workstreams/scientia-arxiv-publication-control-v82/ROADMAP.md) | [`REQUIREMENTS.md`](workstreams/scientia-arxiv-publication-control-v82/REQUIREMENTS.md)

- Delivered 7-stage lifecycle control (`draft -> doi_reserved -> orcid_attributed -> approved -> submitted -> published` + `failed`), `PublicationTier` + `arXiv.org` taxonomy + SPDX/ORCID/DOI validation, zero-stub `arXiv.org` LaTeX / `references.bib` / `.tar.gz` synthesis, and `PublicationsView.tsx` + `DirectPublicationDrawer.tsx` controls.

---

## v8.1 Research & KB Romanesque / Slate UX Overhaul & Concept-Art CV Flywheel (Shipped: 2026-11-18)

**Phases completed:** 6 phases (`Phases 477–482`), 24/24 requirements verified (`100%`)
**Workstream:** [`ROADMAP.md`](workstreams/scientia-kb-roman-ux-v81/ROADMAP.md) | [`REQUIREMENTS.md`](workstreams/scientia-kb-roman-ux-v81/REQUIREMENTS.md)

- Remediated palette leaks, micro-fonts, and flat vertical sprawl across Research (`research`, `scientia`, `publications`, `activity`) and KB (`memory`, `vox-search`, `DocReader`) surfaces across dual Romanesque (`arcane`) & Slate (`void`) themes via Concept Art plates and CV Flywheel convergence.

---

## v8.0 Axis Terminal SOTA, Async Notify PTY, Stateful Nushell, Persistent VoxLang REPL & Spoke 9 (Shipped: 2026-11-17)

**Phases completed:** 6 phases (`Phases 471–476`), 28/28 requirements verified (`100%`)
**Archive:** [`v8.0-ROADMAP.md`](workstreams/axis-terminal-sota-v80/milestones/v8.0-ROADMAP.md) | [`v8.0-REQUIREMENTS.md`](workstreams/axis-terminal-sota-v80/milestones/v8.0-REQUIREMENTS.md) | [`v8.0-MILESTONE-AUDIT.md`](workstreams/axis-terminal-sota-v80/milestones/v8.0-MILESTONE-AUDIT.md)

- Shipped async `Notify` `120 Hz` PTY IPC coalescing, stateful `nu` shell profiling, persistent VoxLang REPL state, Nov 2026 terminal UX (`OSC 8`/`52`, Kitty `CSI u`, `std.frame`/`std.plot`), `OrganicSpokeKind::AgenticTerminal` (Spoke 9), and `vox bench terminal` (`terminal-bench.v1.json`).

---

## v7.9 Universal Multi-Repo Knowledgebase, Graphify Associative Retrieval & Tiered Self-Healing OpenWiki (Shipped: 2026-11-17)

**Phases completed:** 6 phases (`Phases 465–470`), 24/24 requirements verified (`100%`)
**Archive:** [`v7.9-ROADMAP.md`](workstreams/universal-kb-openwiki-v79/milestones/v7.9-ROADMAP.md) | [`v7.9-REQUIREMENTS.md`](workstreams/universal-kb-openwiki-v79/milestones/v7.9-REQUIREMENTS.md) | [`v7.9-MILESTONE-AUDIT.md`](workstreams/universal-kb-openwiki-v79/milestones/v7.9-MILESTONE-AUDIT.md)

- Delivered multi-repo onboarding (`vox init --harness`, `vox repo {init,add,switch}` with `--read-only`), `(repository_id, corpus_tier)` DB/Tantivy partitioning, polyglot Graphify Code ↔ Doc ↔ Decision cross-edges + HippoRAG PPR/Leiden retrieval, 5-layer OKF OpenWiki with Tier-1 blast-radius + Tier-2 verified prose heal, zero-mock OpenWiki Heal Studio + Code Atlas, and `v79-universal-kb-openwiki-flywheel-proof.v1.json`.

---

## v7.6 Unified Light ↔ Deep Research Continuum, Extreme-Data Streaming, Socrates/Novelty Verification & Concilium Swarm Observatory (Shipped: 2026-11-16)

**Phases completed:** 9 phases (`Phases 447–455`), 14 plans, 38/38 requirements verified (`100%`)
**Archive:** [`v7.6-ROADMAP.md`](workstreams/scientia-deep-research-v76/milestones/v7.6-ROADMAP.md) | [`v7.6-REQUIREMENTS.md`](workstreams/scientia-deep-research-v76/milestones/v7.6-REQUIREMENTS.md) | [`v7.6-MILESTONE-AUDIT.md`](workstreams/scientia-deep-research-v76/milestones/v7.6-MILESTONE-AUDIT.md)

- Unified Chat RAG and multi-wave Deep Research (`Off | Auto | Fast | Deep`), added sequenced SSE/WS streaming + `std.frame` cursors, shipped 3-tier NLI claim verification + Novelty × Utility discovery + `ApprovalToken`-gated publication, decoupled OpenRouter reasoning/synthesis budgets + `flock`-aware daemon DB proxying, and consolidated the `5 -> 2` **Vox Concilium & Populi** causal swarm observatory.

---

## v7.5 Roman Scriptorium Warp-Class Agentic Terminal, Stateful PTY Engine, Bidirectional Chat Harness & CV Flywheel Convergence (Shipped: 2026-11-15)

**Phases completed:** 7 phases (`Phases 441–447`), 29 plans, 65 tasks, 28/28 requirements verified (`100%`) — `/gsd-code-review --fix` applied across `441–447` ([`446-REVIEW.md`](workstreams/axis-warp-terminal-v75/milestones/v7.5-phases/446-roman-scriptorium-theme-and-cv-flywheel/446-REVIEW.md), [`446-REVIEW-FIX.md`](workstreams/axis-warp-terminal-v75/milestones/v7.5-phases/446-roman-scriptorium-theme-and-cv-flywheel/446-REVIEW-FIX.md))
**Archive:** [`v7.5-ROADMAP.md`](workstreams/axis-warp-terminal-v75/milestones/v7.5-ROADMAP.md) | [`v7.5-REQUIREMENTS.md`](workstreams/axis-warp-terminal-v75/milestones/v7.5-REQUIREMENTS.md) | [`v7.5-phases/`](workstreams/axis-warp-terminal-v75/milestones/v7.5-phases/)

**Key accomplishments:**

- **Zero-Spam Stateful PTY & Lossless Streaming (`Phase 441`):** Eliminated load echo spam across 5 shells (`zsh`, `bash`, `fish`, `pwsh`, `nu`) using `TempDir` launch shims, persistent stateful `PtyHandle` + `MasterPty::resize` (`TIOCSWINSZ`/ConPTY) + `TermSignal::Interrupt`, 3-byte `Utf8StreamDecoder`, `alacritty_terminal` `VtShadow` `ALT_SCREEN`, `after_seq` delta streaming, and `vox term --attach`.
- **AST Exec-Policy Gate & Bidirectional Chat Harness (`Phase 442`):** Exposed `vox_terminal_{exec,read,send_input,sessions}` over `vox-orchestrator::terminal_bridge` (`catalog.v1.yaml`), quote-aware POSIX/PowerShell `ExecPolicyV1` + `classify_floor` (`L1–L5`), non-subshell pager neutralization + `1,500 ms` interactive stall detection (`AwaitingInput`), and 3-stage ANSI-stripped `vox-redact` + Clavis `@term` scrubbing.
- **Unified `<TerminalSessionPane>`, WebGL2 `@xterm`, Auto-TUI & Split Panes (`Phase 443`):** Replaced duplicate Console/Dock layouts with unified `<TerminalSessionPane>` + `<Console>`, real `@xterm/addon-{webgl,search,web-links,unicode11,serialize}`, `<16 ms` `ALT_SCREEN` switches, `@tanstack/react-virtual` SGR command blocks (`zero dangerouslySetInnerHTML`), `react-resizable-panels` split panes, and inline `<ChatTerminalBlockCard>`.
- **Warp-Grade Editor, Completions, History & Local Runbooks (`Phase 444`):** Built multi-line `ScriptoriumPromptEditor`, persistent redacted `HistoryStore` (`Ctrl+R`), sub-50ms `$PATH`/file/git/CLI-flag `CompletionEngine`, TanStack Table `JsonLedgerTable`, `.vox`/Markdown Runbooks (`Cmd+P` + `DiscoveryRail`), and 1-click `Voxify Subshell`.
- **Terminal-Native Agentic Mode & MENS Flywheel (`Phase 445`):** Wired model-agnostic streaming `?prompt` / `Explain & Fix Failed Block` via `vox_actor_runtime::llm`, Co-Pilot wax-seal `TerminalApprovalCard` (`Approve`, `Edit & Run`, `Allow Pattern`, `Reject + Steer`), `Autopilot -> Manual` preemption, live `/budget`/`/model`/`/skills`/`/memory`/`/context`/`/clear`/`/compact`, and redacted MENS trajectory curation.
- **Dual-Surface Roman Scriptorium Theme & 5×4 CV Flywheel (`Phase 446` + `--fix`):** Enforced `--font-terminal-mono` (`23/23` semantic CSS vars) + `:not(.xterm)` containment, calibrated `64` Dual-Surface WCAG ANSI-16 colors, fixed `@xterm/xterm@6.0.0` `unicode11CharProperties` cell width encoding, converged `112/112` Playwright + VLM cells across `5` viewports × `4` themes (`minVisualAfterScore: 0.9284`, `minVlmOverallScore: 0.9506`), and promoted `warp-roman-terminal-v75-research-2026.md` (`status: "current"`).
- **Repo-Wide Build Contention Elimination (`Phase 447`):** Added target-first `FairQueue`, Windows-safe flight coalescing, split `target_lock_wait_ms`/`global_slot_wait_ms`/`compile_ran_ms` broker stats, automatic `sccache` + workstream target isolation, post-queue `VOX_BROKER_RUN_TIMEOUT_SECS`, `--no-default-features` `vox-orchestrator`, and `vox-lang` decoupling in `vox-terminal-core`.

---

## v7.4 Vox Axis End-to-End Live Control Wiring, Zero-Emoji Icon/Graphic System, shadcn/Tailwind v4 Ecosystem Upgrade & Concept-Art Bento CV Flywheel (Shipped: 2026-11-14)

**Phases completed:** 6 phases (`Phases 431–436`), 6 plans, 24/24 requirements verified (`100%`) — `/gsd-code-review --fix` applied ([`436-REVIEW.md`](workstreams/axis-live-functional-v74/milestones/v7.4-phases/436-concept-cv-convergence/436-REVIEW.md), [`436-REVIEW-FIX.md`](workstreams/axis-live-functional-v74/milestones/v7.4-phases/436-concept-cv-convergence/436-REVIEW-FIX.md))
**Archive:** [`v7.4-ROADMAP.md`](workstreams/axis-live-functional-v74/milestones/v7.4-ROADMAP.md) | [`v7.4-REQUIREMENTS.md`](workstreams/axis-live-functional-v74/milestones/v7.4-REQUIREMENTS.md) | [`v7.4-MILESTONE-AUDIT.md`](workstreams/axis-live-functional-v74/milestones/v7.4-MILESTONE-AUDIT.md) | [`v7.4-phases/`](workstreams/axis-live-functional-v74/milestones/v7.4-phases/)

**Key accomplishments:**

- **Dual-Theme CSS Escape Hatches, Portal Z-Index Ladder & `data-slot` Radix/shadcn Kit (`Phase 431`):** Upgraded `crates/vox-gui/ui` to unified `radix-ui@^1.8.1`, `class-variance-authority`, `tw-animate-css`, `cmdk`, `react-resizable-panels`, `@tanstack/react-table`, `lucide-react`, and Tailwind v4 (`4.3.5`); scoped `index.css` `:not([data-slot])` selectors + scrim guards; shipped 20+ `data-slot` primitives including tactile SVG `RomanRotaryKnob` across all 4 Style Dictionary themes (`arcane`, `glacier`, `slate`, `high-contrast`).
- **Zero-Emoji & Zero-Dingbat Vector Semiotics + Generated Plates (`Phase 432`):** Purged raw pictographic emojis and BMP dingbats across 50+ JSX files and both Canvas 2D renderers (`worldRenderer.ts`, `hydraulicNetwork.ts`), replacing them with `<VoxIcon strokeWidth={1.5} />`, bespoke Romanesque SVGs (`Icons.tsx`), Canvas `Path2D` badges (`canvasVectorBadges.ts`), and generated crests/medallions, locked by un-exempted `zeroEmojiAndDingbat.test.ts` and Playwright DOM glyph audits (`rawEmojiCount === 0`).
- **Rust/MCP Seam Closure, Single `voxTransport` Funnel & Honest IPC Contract (`Phase 433` + `--fix`):** Hardened `t3_wave3_tools.rs` with downward-only `authorize_wave3_call` clamping, canonical path/slug/quarantine containment, signed `token` & `read_only` enforcement on `guest_share_submit`, and zero backend paper fallbacks; added atomic path-scrubbed `mercatus.rs` config saves and idempotent-only local daemon retries (`calls.rs`); reduced direct `invoke` (`38 -> 0`) and `listen` (`8 -> 0`) allowlists to `0` (`ipcBoundaries.test.ts`).
- **End-to-End Live Control, Rotary Knob, Brass Gauge & Recharts Scrubbing (`Phase 434`):** Wired all 11 client-only controls to live backend mutations with sequence-guarded snapshot rollback, hydrated ~65 `<RomanBrassGauge>` dials and `ContextWindowMeter.tsx` from empirical backend DTOs with click-to-filter actions, eliminated `100%` of raw `<select>` and `<input type="range">` controls, and added Recharts `<Brush>` scrubbing + persisted `.v4` workbench layouts.
- **`@container` Concept-Art Bento Compaction & Purpose-Built `Oratio`/`Populi` Studios (`Phase 435`):** Shipped `@container/surface`, `<BentoGrid>`, overflow-aware `<BentoScrollRegion>`, and imperative `useGroupRef()` `MasterDetailWorkbench` splitters (`Sheet` drawer fallback `<960px`), replacing CLI `<pre>` dumps with `OratioStudioView` and `PopuliMeshBentoView` across Tier A (6 surfaces) and Tier B (18 surfaces).
- **Dual-Theme Bento Concept-Art Plates, Open-Portal Accessibility & Multi-Pass CV Flywheel (`Phase 436` + `--fix`):** Generated 4 dual-theme Bento/Studio concept-art plates (`v74-concept-*.jpg`), upgraded `audits.ts` (`oklch()` digital color leak detection + open Radix portal Axe scanning) and `vlmVisionFlywheel.ts`, passed `live-controls-v74.spec.ts` (`5/5` including rollback & toast scrubbing), converged `9/9` CV Flywheel suites (`visualAfterScore` `0.9250–0.9665`, `vlmOverallScore` `0.9235–0.9535`), and remediated `19/19` adversarial code review findings (`370/370` Vitest suites, `0` `knip`/`toestub` issues).

---

## v7.0 Native GSD Suite Integration — Skills, Orchestrator, Stored Documents, Axis GUI & MENS Pipeline (Closed: 2026-12-11)

**Phases completed:** 6 phases (`Phases 407–412`), 12/13 requirements validated, 1 partial. Closed through a requirement-by-requirement code audit on `origin/main`, because no per-phase plan or summary artifacts were kept. The remaining test gaps were closed in PR #784.
**Archive:** [`v7.0-ROADMAP.md`](milestones/v7.0-ROADMAP.md) | [`v7.0-REQUIREMENTS.md`](milestones/v7.0-REQUIREMENTS.md)
**Closeout type:** override (no phase VERIFICATION artifacts)

**Key accomplishments:**

- **GSD skill suite replaces procedural superpowers (`Phase 407`):** Bundled 30 MIT-licensed `gsd-*` skills with `SOURCES.toml`/`NOTICE` provenance and `sync-gsd-skills.vox`. Of the obra skills, only `brainstorming` is kept.
- **Stored GSD documents and native orchestrator engine (`Phases 408–409`):** L0 `vox-orchestrator-types::gsd`, the `gsd_*` `VoxDb` tables with CAS-backed bodies, and the `planning::gsd` parser/lifecycle/wave scheduler behind `GSD_FRAMEWORK_PROMPT`.
- **CLI, MCP, GUI and MENS surfaces (`Phases 410–412`):** `vox gsd` / `vox plan`, 11 typed `vox_gsd_*` MCP tools, `GsdStudioView` with `/gsd*` slash routing, and `extract_gsd` corpus extraction with `spoke_roundtrip` cases.

### Known Gaps

- `GSD-MENS-02` (partial): `mens/config/mix-agents.yaml` drops GSD rows on a fresh clone; the harness mix falls back to a live `extract_gsd` run.

---

## v7.1 Public Release Readiness, Zero-Red Gate Convergence & Codebase Hygiene (Shipped: 2026-11-13)

**Phases completed:** 6 phases (`Phases 413–418`), 6 plans, 24/24 requirements verified (`100%`)
**Receipts:** [`v7.1-MILESTONE-AUDIT.md`](v7.1-MILESTONE-AUDIT.md) | [`contracts/reports/v71-public-readiness-scorecard.v1.json`](../contracts/reports/v71-public-readiness-scorecard.v1.json) | [`contracts/reports/v71-atomic-commit-slices.v1.json`](../contracts/reports/v71-atomic-commit-slices.v1.json)

**Key accomplishments:**

- **Pre-Push & CI Gate Zero-Red Convergence (`Phase 413`):** Excluded vendored Edition-2021 `patches/**` from Edition-2024 `rustfmt` sweeps (`vox ci pre-push` & `scripts/fmt.vox`), reconciled `layers.toml` + `fan-in-snapshot.v1.json` + `crate-edges.allow.v1.json`, routed `VOX_REPO_ROOT` through `vox_repository::core`, regenerated `crate-graph.v1.json` + DB baseline digest, and synced `events.v1.yaml` with `../vox-ops`.
- **Root Hygiene, Salvage Purge, CWD Bug Fix & Backlog Slicing (`Phase 414`):** Purged stray root/salvage artifacts, fixed the CWD-relative `mens/` path bug in `vox-ml-cli` (`12/12` regression tests), reconciled `link_checker.yml` + 12 Dependabot PR dispositions, and generated `v71-atomic-commit-slices.v1.json`.
- **4-Repo Federation Truth Reconciliation (`Phase 415`):** Aligned `.vox/repositories.yaml`, `federation.rs`, and `monorepo-to-multirepo-flywheel-ssot-2026.md` with hybrid monorepo (`vox-gui`, `docs-astro`) + sibling (`../vox-ops`) disk topology (`8/8` `federation_tests`, `4/4` `cross-repo-parity`, `404`-node `federated-symbol-graph`).
- **`toestub` & `vox-drift-check` Signal Restoration (`Phase 416`):** Excluded `workspace-hack` + fixtures from `arch/workspace_drift` (`544+` → `0` errors), migrated internal `Cargo.toml` manifests to `{ workspace = true }`, eliminated all `11` non-`god_object` `toestub` errors across 117 crates, and burned down all `vox-drift-check` warnings (`37`/`41` → `0`).
- **Test Suite Hardening & Open `WINDOWS.md` Closure (`Phase 417`):** Exposed `reasoning_compare/detect.rs` (`11/11` default features) and `spoke_base_resolver.rs` (`29/29` zero features; `4/4` YAML contract under `--features mens`), closed `.planning/WINDOWS.md` (`open_count: 0`), re-wired `vox_actor_runtime::feedback` (`1/1`), and reached `0` violations under `vox ci ignored-test-age --mode enforce` (`101` tests).
- **Public Front-Door & Release Governance Refresh (`Phase 418`):** Rewrote `RELEASE_NOTES.md` for `0.6.0`, updated `CHANGELOG.md` and `CONTRIBUTING.md`, verified `vox-doc-pipeline --lint-only` + `voxup` (`111/111` tests, `33/33` `crates/_public.toml` packages), and published `v71-public-readiness-scorecard.v1.json`.

---

## v6.9 Build Velocity, Structural DAG Decoupling, Apple Silicon Linker Optimization & MENS Multi-Spoke Corpus/QLoRA Pipeline (Shipped: 2026-11-12)

**Phases completed:** 2 phases (`Phases 405–406`), 3 plans, 11/11 requirements verified (`100%`) — `/gsd-code-review --fix` applied ([`405-REVIEW.md`](phases/405-structural-dependency-dag-decoupling-and-cli-binary-split/405-REVIEW.md), [`405-REVIEW-FIX.md`](phases/405-structural-dependency-dag-decoupling-and-cli-binary-split/405-REVIEW-FIX.md), [`406-REVIEW.md`](phases/406-mens-multi-spoke-corpus-fidelity-compiler-verified-rft-dpo-s/406-REVIEW.md), [`406-REVIEW-FIX.md`](phases/406-mens-multi-spoke-corpus-fidelity-compiler-verified-rft-dpo-s/406-REVIEW-FIX.md))
**Archive:** [`milestones/v6.9-ROADMAP.md`](milestones/v6.9-ROADMAP.md) | [`milestones/v6.9-REQUIREMENTS.md`](milestones/v6.9-REQUIREMENTS.md) | [`milestones/v6.9-phases/`](milestones/v6.9-phases/) | [`v6.9-MILESTONE-AUDIT.md`](v6.9-MILESTONE-AUDIT.md) | [`contracts/reports/v68-structural-dag-speedup.v1.json`](../contracts/reports/v68-structural-dag-speedup.v1.json)

**Key accomplishments:**

- **Keystone DAG Decoupling & Incremental Blast Reduction (`Phase 405`):** Exposed pure leaf facade `vox_repository::core` + Rule-3 inline defactoring to sever `vox-repository` from `vox-compiler`, `vox-db`, `vox-codegen`, `vox-doc-inventory`, `vox-corpus`, and `vox-orchestrator-driver` (`vox-repository` non-dev fan-in `13`); applied `21` `#[inline(never)]` compilation firewalls; pruned zombie/test-only `[dependencies]` (`vox-cli` `max_workspace_deps` `60 -> 50`); cut a 1-line `crates/vox-repository/src/repo_catalog/federation.rs` probe rebuild on `vox-compiler`/`vox-db` to `4.10s` (`0` crates recompiled vs. `43` crates / `89.0s` before); configured `-Wl,-dead_strip` on `aarch64-apple-darwin` guarded by `dev_loop_guard`; and shipped O(1) `CargoDepHygieneDetector` (`vox/cargo/dep-hygiene`, including TOML inline-comment and sub-table header enforcement).
- **MENS Multi-Spoke Corpus Fidelity & Packed QLoRA Pipeline (`Phase 406`):** Contextualized `extract_docs.rs` Q&A/code prompts with heading breadcrumbs, compiler checks, `resolve_doc_confine_root` relational link confinement, and retired `fn ... ) -> ` return syntax filtering (`28/28` `extract_docs` passing, zero compiler warnings); added cohesive `.vox` synthesis (`extract_vox`, `10/10`) and fence-aware compiler-verified DPO (`dpo.rs`, `12/12`); validated explicit `include_lanes` across all 5 spoke mixes (`spoke_validate --features mens`, `9/9`); shipped `token_norm_window_scale`, `build_packed_mask_and_doc_ids`, and `forward_packed` block-diagonal masking on `Device::Cpu`; wired `--lora-exclude-lm-head` and `--use-rslora` (`effective_lora_alpha` verified & logged); and enforced strictly workspace-relative `corpus_threshold` paths (`5/5`).

---

## v6.8 Physical Multi-Repo Extraction (`~/dev/vox-ops`, `vox-axis`, `voxlang.org`), Default Cargo Graph Pruning, Next-Tier Keystone Splits, `crates.io` Wave 2/3 (`33` Crates), Rich Roman Visual READMEs, Public Rollout Path Portability & Federated Mirror Auto-Sync (Shipped: 2026-11-12)

**Phases completed:** 11 phases (`Phases 394–404`), 13 plans, 44/44 requirements verified (`100%`) — `/gsd-code-review --fix` applied ([`399-REVIEW.md`](phases/399-end-to-end-flywheel-scorecard-and-ssot/399-REVIEW.md), [`404-REVIEW.md`](phases/404-federated-mirror-autosync-and-standalone-satellite-verification/404-REVIEW.md), [`404-REVIEW-FIX.md`](phases/404-federated-mirror-autosync-and-standalone-satellite-verification/404-REVIEW-FIX.md))
**Archive:** [`milestones/v6.8-ROADMAP.md`](milestones/v6.8-ROADMAP.md) | [`milestones/v6.8-REQUIREMENTS.md`](milestones/v6.8-REQUIREMENTS.md) | [`milestones/v6.8-phases/`](milestones/v6.8-phases/) | [`contracts/reports/v68-defactoring-flywheel-scorecard.v1.json`](../contracts/reports/v68-defactoring-flywheel-scorecard.v1.json)

**Key accomplishments:**

- **Physical 4-Repository Federation (`Phases 394, 395, 398`):** Created and verified standalone sibling repositories `/Users/brbrainerd/dev/vox-ops` (private telemetry & cloud GPU ops), `/Users/brbrainerd/dev/vox-axis` (Tauri 2 operator GUI), and `/Users/brbrainerd/dev/voxlang.org` (Astro/Starlight docs + Coolify `/v1/eval` sandbox) alongside `/Users/brbrainerd/dev/vox`, with `4/4` present repositories passing `vox ci cross-repo-parity` (`55` shared contracts) and `vox ci federated-symbol-graph`.
- **Next-Tier Keystone Splits & Compilation Firewalls (`Phase 396`):** Extracted `vox-repository-core`, `vox-search-core`, and `vox-scientia-core` and applied `#[inline(never)]` compilation boundaries across `vox-orchestrator`, `vox-compiler`, `vox-db`, `vox-populi`, `vox-publisher`, and `vox-scientia`, cutting warm incremental check times across leaf crates by `28%–89%` (`vox-orchestrator` `119.0s -> 11.53s`, `vox-compiler` `55.6s -> 1.65s`, `vox-db` `43.5s -> 1.78s`).
- **Standalone `crates.io` Wave 2 & 3 Expansion (`15` → `33` Crates, `Phase 397`):** Prepared and verified 33 standalone publishable crates (`crates/_public.toml`), passing `vox ci publish-dry-run` (`33/33`).
- **Rich Visual READMEs, `v6.6` Sunlit Imperial Roman Carrara White & Gold + `VRBS ROMA` Simulator Graphics, Adversarial 46-README Audit & `voxlang.org` Suite Portal (`Phases 400–402`):** Synced 50 Nov 9 (`v6.6`) Sunlit Imperial Roman Carrara White & Gold Playwright captures, rebuilt all 7 animated `.webp` tours and all 7 Roman White/Gold `.webp` schematics (zero SVGs), fixed all 8 stale sub-crate/app READMEs, added `README-SYNC-MAP` + prior-art footnotes (`[^1]`..`[^13]`), upgraded `docs/src/index.mdx` and `how-to-axis-workbench.md` with Light (`arcane`) vs. Dark (`slate`) showcase cards, and verified `cv-flywheel.spec.ts` (`7/7`, `0` `axeViolations`) and `docs-astro` Playwright specs (`15/15`, `919` pages built).
- **Public Rollout Path Portability & Hardcoded Abs-Dir Guard (`Phase 403`):** Scrubbed machine-local hardcoded absolute directories across scripts, GUI CV flywheel specs/reports, Rust tests, contracts, and 17 `docs/src/` files; shipped `vox/fs/hardcoded-abs-dir` (`vox-code-audit`), `drift/hardcoded-abs-dir` (`vox-drift-check`, `CACHE_VERSION = 3`), and `lefthook.yml` pre-commit gating (`403-REVIEW.md`, `403-VERIFICATION.md`, `403-UAT.md`).
- **Federated Mirror Auto-Sync & Sibling Satellite Verification (`Phase 404`):** Wired `sync_federated_satellites` / `vox ci cross-repo-parity --sync`, canonicalized sibling root fallback (`resolve_external_satellite_root`), error-propagated `sync_dir_checked`, `6/6` `federation_tests`, and verified standalone builds/tests across `vox-axis` (`360/360` Vitest), `voxlang.org` (`919` Astro pages), `vox-ops` (`7/7` Cargo), and `vox` (`4/4` present repos, `55` contracts).

---

## v6.7 Monorepo Defactoring, Build-Time & Crate-Edge Disentanglement, Standalone `crates.io` Ecosystem, Zero-Split-Brain Cross-Repo LLM Federation, End-to-End CI/Nightly Remediation & Zero-Loss Worktree/Scratch Consolidation (Shipped: 2026-11-10)

**Phases completed:** 7 phases (`Phases 387–393`), 19 plans, 28/28 requirements verified (`100%`) — Adversarially Audited via `/gsd-review` ([`MILESTONE-v6.7-REVIEWS.md`](MILESTONE-v6.7-REVIEWS.md)) & `/gsd-code-review --fix`
**Archive:** [`milestones/v6.7-ROADMAP.md`](milestones/v6.7-ROADMAP.md) | [`milestones/v6.7-REQUIREMENTS.md`](milestones/v6.7-REQUIREMENTS.md)

**Key accomplishments:**

- **Zero Dev-Dependency Cycles (`Phase 387`):** Severed all 5 dev-dependency back-edge loops across the 20-crate and 2-crate SCCs (`allowed_cycles: []` enforced by `vox ci dep-cycles --deny-new`) and added `touches_90d` + `churn_compile_pain_score` to `contracts/ci/crate-build-map.v1.json`.
- **Top Keystone Splits (`Phases 388–389`):** Extracted `vox-mcp-Dispatch`, `vox-orchestrator-models` Part B4, and `vox-cli-core` (`vox-orchestrator-mcp` `157.9s -> 15.83s`, `vox-cli` `47.4s -> 6.32s`).
- **Standalone `crates.io` Tier 1–3 Gate (`Phase 390`):** Eliminated `workspace-hack` and escaping `include_str!` blockers across publishable crates and shipped `vox ci publish-dry-run`.
- **Cross-Repo Federation & Sub-15s Pre-Push + Nightly E2E Proof (`Phases 391–392`):** Shipped `vox ci standalone-sovereignty`, `vox ci cross-repo-parity`, `vox ci federated-symbol-graph`, `<15s` local `vox ci pre-push` (`3.8s` measured), and verified all 7 Nightly workflows green (`contracts/reports/nightly-e2e-run-proof.v1.json`).
- **Zero-Loss Worktree & Scratch Consolidation (`Phase 393`):** Salvaged all unique artifacts and branches across `vox` and sibling `~/dev` repos and reclaimed `~197 GB` (`contracts/reports/dev-worktree-consolidation-receipt.v1.json`).

---

## v6.4 Full-Canvas White/Gold Carrara Marble Unification, Non-Procedural Monument Simulator, Single-Line Roman Controls & Zero-Monospace Typography (Shipped: 2026-11-08)

**Phases completed:** 5 phases (`Phases 373–377`), 5 plans, 20/20 requirements verified (`100%`) — `/gsd-code-review --fix` applied
**Archive:** [`milestones/v6.4-ROADMAP.md`](milestones/v6.4-ROADMAP.md) | [`milestones/v6.4-REQUIREMENTS.md`](milestones/v6.4-REQUIREMENTS.md)

**Key accomplishments:**

- **Circular `ORCHESTRATOR` Bubble Cutoff Fix & Single-Line `Explorer` Controls (`Phase 373`):** Enlarged the `ORCHESTRATOR` circular hub medallion (`r=66` in `AgentFlow.tsx`) and widened the `ORCHESTRATOR` DAG node (`width=136` in `NeedsYouSurface.tsx`) for zero text cutoff; made `OPEN FORM`, `EXPLAIN CAPABILITY`, `OPEN DOCS` strictly single-line (`ExplorerTree.tsx`, `Button.tsx`) and slimmed `= GENERIC FORM` (`CapabilityBadge.tsx`) into a compact single-line Roman pill.
- **Non-Procedural Painted Roman Monument Simulator & Live File/Folder Aqueduct Streams (`Phase 374`):** Removed procedural 2D polygon building drawing from `worldRenderer.ts`; wired `LudusSandbox.tsx` to `urbs-white-gold-citadel-bg.jpg`, generated painted monument portraits (`monument-pantheon-orchestrator.jpg`, `monument-temple-compiler.jpg`, `monument-library-knowledge.jpg`, `monument-colosseum-harness.jpg`), real-time active file/folder badges (`src/parser.rs`, `gamify/LudusSandbox.tsx`, `src/turso.rs`, `src/qlora.rs`, `models/select.rs`, `src/mesh.rs`), and animated SVG golden aqueduct streams.
- **Full-Body Sunlit White/Cream Carrara Marble & Burnished Gold Theme + Architectural Watermark & Frieze Footer (`Phase 375`):** Converted `Backdrop.tsx`, `Glass.tsx`, and `index.css` across all 32 surfaces to the Sunlit White/Cream Carrara Marble & Burnished Gold aesthetic (`#FAF6EE` / `#F5EFE2` / `#EFE6D5`, `#C59B27` borders, `#1C140C` espresso ink) with subtle Vitruvian architectural watermark (`carrara-page-watermark-bg.jpg`) and bottom Roman frieze (`roman-architectural-frieze-footer.jpg`).
- **Universal Roman Typography Enforcement & Zero Monospace/Courier/Arial Purge (`Phase 376`):** Remapped `--font-mono`, `--font-family-mono`, `.font-mono`, `pre`, `code`, and all SVG/Canvas font declarations to `'Palatino', 'Palatino Linotype', 'Book Antiqua', 'EB Garamond', Georgia, serif` (`tabular-nums`) and `'Cinzel', 'Palatino', Georgia, serif`.
- **Multi-Resolution Built-In Gemini Vision + Playwright CV Flywheel Verification (`Phase 377`):** Verified all 32 `SURFACE_REGISTRY` surfaces across `1280×800`, `1440×900`, and `1920×1080` via Playwright + `platform-ssot` CV Flywheel (`0` `axeViolations`, `0` `clippedInteractiveCount`, `0` `overlappingControlPairs`, `0` `digitalColorLeakCount`), built-in Gemini vision inspection, and zero-warning production bundle build.

---

## v5.7 Vox ↔ Python Bridge, Tolerant CLI Ergonomics, Docs Parity/SSOT & MENS Crucible Studio (Shipped: 2026-11-13)

**Phases completed:** 12 realized phases (`Phases 324–331, 333, 342–343, 345` across `324–333, 342–345`), 35 plans, `33/34` checklist items + `324-VERIFICATION.md` verified (`v5.7-MILESTONE-AUDIT.md`)
**Archive:** [`milestones/v5.7-ROADMAP.md`](milestones/v5.7-ROADMAP.md) | [`milestones/v5.7-REQUIREMENTS.md`](milestones/v5.7-REQUIREMENTS.md) | [`v5.7-MILESTONE-AUDIT.md`](v5.7-MILESTONE-AUDIT.md)

**Key accomplishments:**

- **Effects, Bridge Runtime & `std.array` on numpy (`Phases 324–326`):** Enforced `@uses`/`uses` capability gates + `workflow` rejection (`EFF-01..03`), launched sandboxed uv-locked `vox-python-bridge` worker (`BR-01..04`, `GOV-01`), and shipped typed lazy `std.array` ops on numpy (`ARR-01..04`).
- **`std.frame` (polars), `std.plot` & `std.tensor`, and Tier 2 Escape Hatch (`Phases 327–329`):** Implemented lazy `std.frame` pipelines on polars (`FRM-01..03`), `std.plot` PNG export & `std.tensor` `.pt2` inference (`PLT-01`, `TNS-01..02`), and contextual `import py <alias> from "<module>"` + lock-stamped `.vox.pyi` sidecars + `Denied`-policy blocking + `vox/python/unverified-call` / hashed `python.escape_call` + `py_tier1_calls`/`py_tier2_calls` + `vox py bind` + all 4 `py_*` goldens in ladder/budget contracts (`PYX-01..04`, `K-01`).
- **DB Interop, Tolerant CLI & Gated Qwen3 Releases (`Phases 330–331, 333`):** Shipped `vox db introspect --emit vox` + `schema_owner = "external"` (`DBI-01..03`), deterministic `<1.5 ms` `argv_normalize` recovery + `contracts/cli/semantic-aliases.v1.json` (`CLI-TOL-01..04`), and shared-recipe Qwen3 QLoRA + `vox mens merge-qlora` release gating (`REL-01..04`).
- **Docs Authoring Parity/SSOT & MENS Crucible Studio (`Phases 342–343, 345`):** Upgraded `docs-astro` to Astro `7.4.5` / Starlight `0.42.9` with `starlight-links-validator` (`DOCS-PARITY-01..04`), automated docs drift gates (`DOCS-DRIFT-01..06`), and Option A MENS Crucible Studio UI + Tauri plumbing (`MENS-STUDIO-01..04`).

---

## v5.6 Reasoning Where the Lane Needs It (Shipped: 2026-11-13)

**Phases completed:** 11 phases (`Phases 313–323`), 22 plans, 25/25 requirements verified (`100%`)
**Archive:** [`milestones/v5.6-ROADMAP.md`](milestones/v5.6-ROADMAP.md) | [`milestones/v5.6-REQUIREMENTS.md`](milestones/v5.6-REQUIREMENTS.md) | [`milestones/v5.6-phases/`](milestones/v5.6-phases/) | [`v5.6-MILESTONE-AUDIT.md`](v5.6-MILESTONE-AUDIT.md)

**Key accomplishments:**

- **Lane Prefix & Serve Gate (`Phases 313–316`):** Enforced `/no_think` + empty think blocks on codegen spokes vs. full chain-of-thought on hub/agent spokes (`LANE-01..02`), checked in pinned GSM8K / MATH-500 / Vox slices with fail-closed zero-score protection (`BENCH-01..03`), and gated `vox mens serve` on collateral reports (`GATE-01..02`).
- **Qwen3 Size Ladder, Live VRAM / Mesh Selection & Harness (`Phases 317–321`):** Pinned all six dense Qwen3 sizes (`SIZE-01`), built live Metal/CUDA free-memory & mesh-wide selection (`SIZE-02`, `MESH-01`), trained fitting sizes (`SIZE-03`), and reported before/after reasoning and intelligence scores (`HARN-01`, `BENCH-04`).
- **Calibrated Turn Decisions + ChatARC (`Phase 322`) & Starlight MDX Parity (`Phase 323`):** Wired versioned turn decision packs and ChatARC shortlist selection (`DEC-01..04`, `CAT-01..02`), and made `.mdx` + Starlight components first-class across `vox-kb-facets`, `vox-search`, `vox-doc-pipeline`, and MENS corpus extraction (`MDX-INGEST-01..03`, `MDX-CONV-01..03`).

---

## v5.5 T3 CI/TOESTUB Deep Enforcement — Trust Gates, Live Budgets, Host/Test Detectors & Fingerprint Hashing (Shipped: 2026-10-25)

**Phases planned:** 6 phases (`Phases 307–312`), 24 requirements
**Status:** Shipped — 6/6 phases, 24/24 requirements (Partials in scorecard) — code-review --fix applied

**Goal:** Extract the next tier of t3code CI/oxlint/agent-ops gems beyond v5.4 — PR vouch trust, privileged preview trust-split, live transfer-budget measurement + job-matrix outputs, wall-clock/real-wait/test-in-loop/frame-wait detectors, host-runtime + schema-hoist + knip dual deepen + DOM-env discipline, and true sidecar fingerprint hashing.

**Key deliverables (planned):**

- **Trust (`Phase 307`):** VOUCHED SSOT + pr-vouch labels
- **Preview policy (`Phase 308`):** deploy-vs-cleanup trust-split CI audit
- **Live CI (`Phase 309`):** real transfer artifacts + per-job change outputs
- **Test detectors (`Phase 310`):** wall-clock / real-wait / loop / frame-wait
- **Host/schema (`Phase 311`):** process/host boundary, schema hoist, knip dual, DOM-env
- **Closure (`Phase 312`):** fingerprint hash compare, surface-graph regen, scorecard

---

## v5.4 T3 CI/TOESTUB Enforcement Deep-Extraction & Harness Policy Hardening (Shipped: 2026-10-25)

**Phases planned:** 6 phases (`Phases 301–306`), 24 requirements
**Status:** Shipped — 6/6 phases, 24/24 requirements verified

**Goal:** Extract the remaining t3code CI/oxlint/agent-ops gems (change-gated checks, transfer-budget PR reporting, knip, PR size/evidence hygiene, kill-safety + multi-surface checklist, thin-transport TOESTUB, fingerprint/cache/graph closure) into Vox harness enforcement without redoing shipped v3.9/Wave runtime features.

**Key planned accomplishments:**

- **Change-gated CI (`Phase 301`):** Owner map + `vox ci check-changed` + inert-path job skipping
- **Transfer budgets & shard weights (`Phase 302`):** CI artifacts, trusted PR comments, weighted nextest/e2e shards
- **Hygiene (`Phase 303`):** Knip dual gate, PR size labels, evidence-asset ban
- **Agent-ops (`Phase 304`):** Kill-safety triad, hit-every-surface checklist, worktree isolation, suppression review
- **TOESTUB (`Phase 305`):** Thin-transport detector, suppression ratchet, snapshot interning, oxlint mapping
- **Closure (`Phase 306`):** Tauri fingerprint advisory, GUI cache layers, surface-graph regen, scorecard

---

## v4.7 Universal Repo-Agnostic Codebase Civilization Simulator & Attention-Weighted Developer Control Surface (Shipped: 2026-10-25)

**Phases completed:** 6 phases (`Phases 259–264`), 6 plans, 24/24 requirements verified (`100%`)
**Archive:** [`milestones/v4.7-ROADMAP.md`](milestones/v4.7-ROADMAP.md) | [`milestones/v4.7-REQUIREMENTS.md`](milestones/v4.7-REQUIREMENTS.md) | [`.planning/v4.7-MILESTONE-AUDIT.md`](v4.7-MILESTONE-AUDIT.md)

**Key accomplishments:**

- **Polyglot Repository Scanner (`workspace_town.rs`) + Live Git Diff (`+LoC / -LoC`) Enrichment (`Phase 259`):** Decoupled `workspace_town.rs` from Cargo-only prefixes to partition any repo structure (Cargo `crates/*`, TypeScript `packages/*`/`apps/*`/`services/*`, Go `cmd/*`/`internal/*`, Python `src/<pkg>`, single-app directory layouts) and enriched `TownScanDto`, `TownCrateDto`, and `TownFileDto` with live git working-tree diff telemetry (`git_status`, `diff_added_lines`, `diff_deleted_lines`, `dirty_file_count`, `total_churn_lines`, `primary_language`).
- **Zero-Hardcoding Graph Topology & Structural Archetype Classifier (`Phase 260`):** Implemented `computeTopologicalLayers` (Kahn's algorithm + Tarjan SCCs), `classifyDistrictArchetype`, `deriveCivicTitle`, and `computeBlastRadius` in `topology.ts`, eliminating all hardcoded `vox-*` crate name conditionals and static title lookups across `layout.ts`, `worldRenderer.ts`, and `LudusSandbox.tsx`.
- **Attention-Weighted Dynamic Real-Estate Layout (`Phase 261`):** Implemented `computeAttentionMultiplier` in `layout.ts` to inflate active, dirty, failing, and blast-radius districts (`1.0x`–`3.2x`) while compacting dormant modules (`0.55x`), allocated `>= 65%` of worksite interior plot footprint to modified/active files as interactive file slabs, and wired Real-Estate Focus Mode (`Attention-Weighted (Auto)` | `Worksite Only` | `Proportional Raw LoC`).
- **Interactive Foreground Worksite Cards & Priority Dock (`Phase 262`):** Rendered Live File Diff Slabs with `+added / -deleted` proportion bars, status badges (`M`/`A`/`U`), and agent owner badges in `worldRenderer.ts`, Diagnostic Siege Cards with 1-click dispatch actions (`[Fix Error]`, `[Re-run Test]`, `[Open File]`), and added the top-left Live Developer Priority Dock (`data-testid="urbs-priority-dock"`) in `LudusSandbox.tsx`.
- **Dependency Blast-Radius Illumination & Polyglot Architecture Inspector (`Phase 263`):** Wired `computeBlastRadius` to illuminate Upstream Providers (`Teal`) and Downstream Blast Radius (`Amber/Crimson`) with `BLAST RADIUS` warning pills on the canvas, and upgraded `ImperiumInspector.tsx` with repo-agnostic `DEPENDENCY & BLAST-RADIUS DAG`, per-file diff badges, and one-click `Test Impacted`, `Fix Error`, and `Open File` actions.
- **Multi-Repo Simulation Presets & Visual Quality Closure (`Phase 264`):** Added `repoPresets.ts` and Repo Preset Switcher (`data-testid="urbs-repo-preset-select"`) in `LudusSandbox.tsx` supporting `Current Workspace (Live)`, `TypeScript Full-Stack Monorepo`, `Python FastAPI + ML Service`, and `Go Distributed Microservices`, and verified all gates: Vitest (`73/73` passed), typecheck (`0` errors), `vox-code-audit` sweep (`1/1` passed), `vox-arch-check` (`0` errors), and `vox-doc-pipeline` (`0` errors).

---

## v4.6 T3 Wave 3 Live Surface & Daemon RPC Wiring, Router/DPO Quality-Prior Flywheel & Workspace-Wide TOESTUB Remediation (Shipped: 2026-10-25)

**Phases completed:** 6 phases (`Phases 253–258`), 6 plans, 24/24 requirements verified (`100%`)
**Archive:** [`milestones/v4.6-ROADMAP.md`](milestones/v4.6-ROADMAP.md) | [`milestones/v4.6-REQUIREMENTS.md`](milestones/v4.6-REQUIREMENTS.md) | [`.planning/v4.6-MILESTONE-AUDIT.md`](v4.6-MILESTONE-AUDIT.md)

**Key accomplishments:**

- **Workspace-Wide TOESTUB & `vox-arch-check` Remediation Sweep (`Phases 253–254`):** Enhanced `UnreasonedSuppressionDetector`, `TestClockAndSkipDetector`, `McpAccessAndErrorSafetyDetector`, and `UiPerfHazardsDetector` in `crates/vox-code-audit`, remediated all surfaced lint/arch findings across `vox-orchestrator`, `vox-orchestrator-mcp`, `vox-arch-check`, and `vox-gui/ui`, and added the 53-file regression test `crates/vox-code-audit/tests/t3_wave3_workspace_sweep.rs`.
- **Live MCP Tool Registry, `dispatch.rs`, `input_schemas.rs` & Frontend RPC Wiring (`Phase 255`):** Implemented and wired all 12 Wave 3 MCP tools (`vox_consensus_run`, `vox_context_handoff`, `vox_checkpoint_capture`, `vox_checkpoint_list`, `vox_checkpoint_restore`, `vox_muse_pool_spawn`, `vox_muse_pool_adopt`, `vox_guest_share_mint`, `vox_guest_share_moderate`, `vox_session_import_external`, `vox_session_export_bundle`, `vox_session_import_bundle`) in `crates/vox-orchestrator-mcp/src/t3_wave3_tools.rs`, `dispatch.rs`, and `input_schemas.rs`, plus typed RPC helpers in `crates/vox-gui/ui/src/transport/t3Wave3Rpc.ts`.
- **Live Chat Transcript, Multi-Model Consensus, LCA Branch Comparison, Chunked Loader & Composer History (`Phase 256`):** Wired `<ConsensusGridView />`, `<BranchComparisonModal />`, `computeChunkedThreadWindow` (`CHUNK_SIZE = 16`), `shouldPersistThreadMutation`, and `evaluateHighlightBudget` into `ChatTranscript.tsx` and `ArenaComparisonCard.tsx`, and wired `PromptHistoryController` (`MAX_PROMPT_HISTORY = 100`) into `Loquela.tsx`.
- **Live Git Checkpoints Timeline, External CLI Session Interop Modal & 6-Tier `ConnectionRouteRacer` (`Phase 257`):** Created `SessionInteropModal.tsx` (`~/.claude`, `~/.codex`, `~/.cursor` + portable JSON bundles) and wired it alongside the live **Git Checkpoints** timeline (`refs/vox/checkpoints/`) and `ConnectionRouteRacer` status badge into `ChatExecutionRail.tsx`.
- **Live `ModelSelectionEngine` Multi-Benchmark Priors & Quality-Gated Auto-DPO Flywheel (`Phase 258`):** Blended `ExternalBenchmarkPrior::composite_routing_prior()` (`SweBench`, `LiveBench`, `ArtificialAnalysis`, `SkateBench`, `SnitchBench`) and `response_quality_ema` into `ModelScore` (`registry.rs`) and `scoreboard_feedback_boost` (`scoring.rs`), and wired `evaluate_turn_quality_and_gate_dpo` into `agent_loop.rs` and `batch_and_eval_gate.rs`.

---

## v4.5 T3 Ecosystem Wave 2 Full-Stack Harness, Router, VCS, Client & TOESTUB Enforcement Wiring + Legacy Code Retirement (Shipped: 2026-10-25)

**Phases completed:** 11 phases (`Phases 242–252`), 11 plans, 44/44 requirements verified (`100%`)
**Archive:** [`milestones/v4.5-ROADMAP.md`](milestones/v4.5-ROADMAP.md) | [`milestones/v4.5-REQUIREMENTS.md`](milestones/v4.5-REQUIREMENTS.md)

**Key accomplishments:**

- **Deterministic Entity IDs (`VoxIdAllocatorV2`), `ForwardCompatibleEnvelope` & Multi-Tab Atomic Stream Resumption (`Phases 242–243`):** Added deterministic entity IDs, wire ID/body deduplication, atomic mid-stream multi-tab resumption with `SemaphoreSlim` pattern, and `ThreadRunQueue`.
- **O(1) Ring-Buffer `RepetitionGuard`, Battery Ledger & Multi-Model Consensus Fan-Out (`Phases 244–246`):** Implemented 1024-slot ring buffer repetition detector, `1 BU = $0.001` battery pre-flight gate, multi-benchmark priors, consensus SSE fan-out, and deterministic Flesch-Kincaid `ResponseQualityAnalyzer`.
- **Windows Junction-Safe Worktrees, Git Plumbing Checkpoints, Handoff & Chunked Lazy Loader (`Phases 247–249`):** Shipped junction-safe worktrees, `refs/vox/checkpoints/` plumbing, cross-provider `ContextHandoffService`, DPoP, `McpAppModelContext`, and chunked local-first loading.
- **Dynamic Rules, Webhook Ingress, CLI Session Importer & TOESTUB Enforcement Detectors (`Phases 250–252`):** Wired `@rule` rules, webhook ingress, external CLI session importing, and built four `vox-code-audit` static enforcement detectors (`unreasoned_suppression`, `test_clock_and_skip`, `mcp_access_and_error_safety`, `ui_perf_hazards`).

---

## v4.4 Concept-Art Pixel & Structural Convergence, Live Animated Roman Civilization Simulator (`VRBS ROMA`), Interactive DAG/Diff Workbench & Before/After Visual Proof (Shipped: 2026-10-25)

**Phases completed:** 6 phases (`Phases 236–241`), 6 plans, 24/24 requirements verified (`100%`)

**Key accomplishments:**

- **Monumental Roman Wonders (`colosseum`, `praetorium`, `rotunda`), Multi-Arch `AQVAE` Aqueduct & Rich District Callout Cards (`Phase 236`):** Added parametric sprite drawers for `'colosseum'` (`AMPHITHEATRVM GUI` oval Roman Colosseum with 3 stories of glowing amber arched arcades), `'praetorium'` (`PRAETORIVM ORCHESTRATOR` Peristyle Basilica with glowing emerald courtyard garden & azure fountain), and `'rotunda'` (`ATHENAEVM MENS` circular Temple of Vesta / Rotunda Library) in `sprites.ts`, wired `districtWonderKey` and `drawRomanMonumentCard` (`FORVM COMPILER · vox-compiler · 8 files · 0 warnings · 99.8% health`) in `worldRenderer.ts`, upgraded `AQVAE` to a 6-arch stone aqueduct with continuous glowing cyan water channel, and added a golden `CI PASS` banner above `CASTRVM`.
- **Live 60fps Animated `VRBS ROMA` World Loop, Autonomous A* Road Patrol Citizens & Live Minimap Radar Blips (`Phase 237`):** Wired autonomous A* road-pathfinding patrol (`nearestRoad` + `findPath` + `stepCitizen`) in `LudusSandbox.tsx` so Roman magistrates (`AEDILIS-01`, `AVGVR-02`, `FABER-03`) continuously walk between crate districts in `requestAnimationFrame`, added `drawAnimatedWorldEffects(ctx, state, timeMs)` in `worldRenderer.ts` (invoked from `blit()` to keep `redrawKey` pure) to animate pulsing cyan `AQVAE` water packets, flickering golden torchlight halos, and `PORTVS` harbor ripples, and added pulsing emerald citizen blips on the `Strategic Minimap Radar`.
- **Concept Art 1 Convergence — Rich Engineering Chat Thread, Circular Progress Ring (`ChatExecutionRail`) & Interactive Posture Sliders (`Loquela`) (`Phase 238`):** Upgraded `chat_get_messages` (`tauriMock.ts`) and `list_orchestrator_tasks` (`tauriMockRich.ts` `session-1`) so `chat-default` and `loquela-knobs` render a multi-turn engineering conversation with a keyboard-focusable (`tabIndex={0}`) syntax-highlighted Rust code block (`ArenaComparisonCard.tsx`), added Concept Art 1's prominent circular SVG progress ring card (`1/3` with emerald progress arc & `1/3 done`) in `ChatExecutionRail.tsx`, added an interactive `Oversight` range slider (`1..5`) + `Auto Socrates` toggle in `Loquela.tsx`, and standardized terminal replay prompts in `tauriMock.ts` to `~/workspace/vox $ vox run`.
- **Concept Art 2 Convergence — `NeedsYouSurface` 4-KPI Strip, Live Agent Topology DAG, Wired `Inspect Diff` Drawer & Animated `AgentFlow` Edges (`Phases 239–240`):** Added the 4-KPI summary strip (`Active Agents`, `Pending Approvals`, `Session Budget`, `Routing Health`) with inline SVG sparklines, upgraded approval cards with monospace command preview + wired `Inspect Diff` drawer (`invoke('get_task_diff', { path: null })`), added the side-by-side **Live Agent Topology & Execution DAG** (`Orchestrator → Researcher & Verifier` with animated SVG `stroke-dashoffset` flow pulses, token velocity `420 t/s agg`, and sparklines) in `NeedsYouSurface.tsx`, and added animated SVG flow pulses in `AgentFlow.tsx`.
- **Full CV Flywheel Re-Capture & Concept vs. Actual / Before vs. After Showcase (`Phase 241`):** Verified `tsc --noEmit` (`0` errors), Vitest (`105/105` passing), and Playwright `cv-flywheel.spec.ts` (`2 passed`: `chat-default: 0.9203`, `loquela-knobs: 0.9213`, `chat-dock-multi: 0.9202`, `urbs-civilization: 0.9220`, and `32/32` `SURFACE_REGISTRY` views passing with `0` axe/overflow/clipping defects).

---

## v4.3 Roman Civilization Codebase Simulator (`VRBS ROMA`), Strategic Minimap Radar & Cross-Surface Readability/Occlusion Polish (Shipped: 2026-10-25)

**Phases completed:** 6 phases (`Phases 230–235`), 6 plans, 24/24 requirements verified (`100%`)
**Concept Art 3:** [`crates/vox-gui/ui/artifacts/cv-flywheel/concept-art-v4/axis-v4-urbs-roman-simulator-concept.jpg`](../crates/vox-gui/ui/artifacts/cv-flywheel/concept-art-v4/axis-v4-urbs-roman-simulator-concept.jpg)

**Key accomplishments:**

- **Urbs Isometric Camera Centering, Occupied-Bounds Math & 7-District Roman Metropolis (`Phase 230`):** Generated Concept Art 3 (`axis-v4-urbs-roman-simulator-concept.jpg`), implemented `occupiedWorldBounds(layout)` in `crates/vox-gui/ui/src/components/gamify/urbs/lod.ts` to frame the actual occupied district bounding box dead-center while preserving `worldBounds(layout)` compatibility, expanded `FALLBACK_TOWN_SCAN` (`LudusSandbox.tsx`) and `workspace_town_scan` (`tauriMock.ts`) to all 7 canonical Vox crates (`vox-compiler`, `vox-orchestrator`, `vox-gui`, `vox-db`, `vox-mens`, `vox-crypto`, `vox-populi`), and projected ambient Roman citizens (`AEDILIS-01`, `AVGVR-02`, `FABER-03`) from world coordinates via `worldToScreen`.
- **Creative Roman Civilization Architecture, Via Appia Roads, Aqueducts & Dark-Glass Callouts (`Phase 231`):** Upgraded `sprites.ts` and `worldRenderer.ts` with stepped travertine terraces, cypress trees, torch braziers, golden Pantheon domes, paved Via Appia cobblestone roads with stone curbstones, cyan `AQVAE` MCP aqueduct streams, `CASTRVM` SPQR standards, `PORTVS` Mediterranean harbor ripples, and high-contrast dark-glass callout pills (`FORVM COMPILER · 8f`, `PRAETORIVM · 7f`, `AMPHITHEATRVM GUI · 6f`, `TABVLARIVM DB · 5f`, `ATHENAEVM MENS · 5f`, `AERARIVM CRYPTO · 4f`, `CVRSVS POPVLI · 4f`).
- **Interactive Strategic Minimap Radar & Dashboard Embedded Minimap Uncrowding (`Phase 232`):** Added `data-testid="urbs-minimap-radar"` and `data-testid="urbs-minimap-frustum"` with click-to-pan camera navigation, added `embedded` compact HUD mode in `HudPanels.tsx` and `LudusSandbox.tsx`, compacted the `Mission Control` bar on `Dashboard.tsx`, and sized `GamifyView.tsx` (`h-[465px]`) so the entire `SIMULATION MAP`, `AERARIVM` HUD bar, and `STRATEGIC MINIMAP RADAR` fit 100% above the `1440×900` fold.
- **Cross-Surface Overflow, Cutoff, Redundancy & Readability Fixes (`Phases 233–234`):** Moved `CommandCardsView` (`Vox Mens` header + `Refresh`) to the top of `MensTrainingView.tsx`, capped visible session filter pills in `TasksView.tsx` to 4 + `+N sessions` expander and deduplicated `#taskId` badges, added single-line `whitespace-nowrap` status-dot agent chips + `+N more` indicator in `AgentStrip.tsx`, updated `BackendAvailability.tsx` and `tauriMockRich.ts` for collision-free provider/model cards, and added bottom scroll clearance (`max-h-[68vh] pb-4`) in `ExplorerTree.tsx`.
- **CV Flywheel Simulator Bootstrap & Full 32-Surface Verification (`Phase 235`):** Verified `2 passed` in `e2e/review/cv-flywheel.spec.ts` (`urbs-civilization: 0.8228 -> 0.9220`, `+24.5%` edge sharpness, `+51.4%` contrast, `38.14 dB` PSNR, and `32/32` `SURFACE_REGISTRY` views passing).

---

## v4.2 Concept-Art Visual Fidelity, Glitch Elimination & High-Craft Surface Alignment (Shipped: 2026-10-25)

**Phases completed:** 6 phases (`Phases 224–229`), 6 plans, 24/24 requirements verified (`100%`)
**Architecture SSOT:** [`docs/src/architecture/axis-gui-v4-progressive-disclosure-ssot-2026.md`](../docs/src/architecture/axis-gui-v4-progressive-disclosure-ssot-2026.md)

**Key accomplishments:**

- **Top Chat Header Layout Switcher & Orphan Below-Composer Strip Elimination (`Phase 225`):** Relocated `chat-header-layout-presets` (`LAYOUT: Focus | Split Code | Multi-Agent`) to the top `chat-top-header-bar` (`ChatSurface.tsx`), collapsed the stray `Notifications (2 urgent)` strip below `Loquela` when closed (`!kbInspectorOpen && !digestOpen`), and widened `BottomStatusBar.tsx` `ROUTING` capacity (`max-w-[44ch]`) so `ROUTING Auto -> anthropic/claude-sonnet (offline)` renders completely unclipped at `1440px`.
- **Structured 3-Row Labeled Posture Matrix & Antique-Gold `RUN ↵` CTA (`Phase 226`):** Upgraded `loquela-posture-popover` (`Loquela.tsx`) from loose flex-wrap pills into Concept Art 1's labeled grid matrix (`CLUTCH & RISK`, `OVERSIGHT & @KB`, `SKILL & GROUNDING`) with dark-glass obsidian/gold borders (`border-brass/40 bg-[#0D0F17]/98`) and styled the primary `RUN ↵` button with a warm antique-gold gradient fill.
- **Underline Inspector Tabs, Hover-Disclosed Task Actions & Emerald Checkmarks (`Phase 227`):** Upgraded `execution-rail-segmented-tabs` (`All | Tasks | Context | Routing`) in `ChatExecutionRail.tsx` with bottom-border gold underline indicators, hid per-row action buttons (`P2 ? ✓ ✎ ×`) until row hover/focus (`opacity-0 group-hover:opacity-100 focus-within:opacity-100`), and added `✓` completed step checkmarks.
- **Sidebar Gold Active Pill, Single `SYSTEM` Header, KPI Sparklines & Harness/Models Glitch Fixes (`Phase 228`):** Styled active `Sidebar.tsx` items with warm antique-gold pills (`bg-brass/12 text-brass ring-1 ring-brass/30`) and `w-[3px] bg-brass` indicator bars, removed the duplicate `SYSTEM` header above `Settings` and `"Other"` repo label in `SessionSidebarSection.tsx`, upgraded `BreadcrumbBar.tsx` child tabs to gold underline tabs, added inline SVG trend sparklines to `Kpi.tsx` + `Dashboard.tsx`, replaced the harsh white `#f4f4f5` canvas callout box in `riverCanvasRenderer.ts` with a dark-glass obsidian/gold pill, and balanced `AgentTrajectoryBraid.tsx` (`w-44`) and `RoutingExplainer.tsx` (`w-48 sm:w-60`).
- **Full 32-Surface + 4-Chat/Dock/Urbs CV Flywheel Re-Capture & Verification (`Phase 229`):** Verified `2 passed` in `e2e/review/cv-flywheel.spec.ts` (`chat-default: 0.9165`, `loquela-knobs: 0.9177`, `chat-dock-multi: 0.9165`, `urbs-civilization: 0.9180`, `clippedInteractiveCount === 0`, `228/228` Vitest tests passing, `tsc --noEmit` `0` errors).

---

## v4.0 Axis GUI Surface Reorganization, Dynamic All-Surface CV Auto-Discovery, Progressive-Disclosure Loquela Composer, Unified Session Inspector Rail, 5-Domain Workbench Navigation & Concept-Art CV Convergence (Shipped: 2026-10-25)

**Phases completed:** 6 phases (`Phases 210–215`), 6 plans, 24/24 requirements verified (`100%`)
**Architecture SSOT:** [`docs/src/architecture/axis-gui-v4-progressive-disclosure-ssot-2026.md`](../docs/src/architecture/axis-gui-v4-progressive-disclosure-ssot-2026.md)

**Key accomplishments:**

- **Dynamic Runtime Surface, Dock Panel, Sub-Tab & Popover CV Auto-Discovery (`Phase 210`):** Shipped `crates/vox-gui/ui/src/lib/cvSurfaceDiscovery.ts` + `cvSurfaceDiscovery.test.ts` and upgraded `e2e/review/cv-flywheel.spec.ts` + `audits.ts` + `cvFlywheel.ts` with `composerToolbarRowCount`, `composerToolbarHeightPx`, `duplicateControlGroupCount`, `discoveredSubTabLabels`, and `discoveredPopoverTriggers`.
- **Single-Row Progressive-Disclosure `Loquela` Composer & Floating Posture Popover (`Phase 211`):** Collapsed the multi-row composer action bar in `Loquela.tsx` into a single `28px` horizontal row (`composerToolbarRowCount: 1`, `composerToolbarHeightPx: 28px`) with `[⚡ Balanced · <Model> ▾]` (`loquela-posture-trigger` / `loquela-posture-popover`) while preserving 100% of `Alt+*` hotkeys (`Alt+1..4`, `Alt+C/R/T/M/V/O/K`, `Alt+/`) and all `432` `buildChatTurn` combinations.
- **3-Tab Session Inspector Rail, Unclipped `ContextWindowMeter` & Header Layout Presets (`Phase 212`):** Upgraded `ChatExecutionRail.tsx` with `execution-rail-segmented-tabs` (`All` | `Plan & Tasks` | `Context` | `Routing`) and `execution-rail-progress-ring`, added `chat-header-layout-presets` (`Focus` | `Split Code` | `Multi-Agent`) in `ChatSurface.tsx`, and eliminated horizontal button clipping in `ContextWindowMeter.tsx` (`clippedInteractiveCount: 0`).
- **5-Domain Workbench Navigation & Surface Craft (`Phases 213–214`):** Added `WORKBENCH_DOMAINS` (`Chat`, `Agents & Runs`, `Knowledge & Research`, `Workspace & Code`, `Compute & Models`) in `navigation.ts`, refined `Dashboard.tsx` above-the-fold density (`180px` simulation mini-map height, zero raw geometric glyphs), and verified `ModelsView`, `Matrix`, and `RunsView`.
- **Concept-Art v4.0 CV Flywheel Convergence (`Phase 215`):** Verified `flywheelConverged === true` across `chat-default` (`0.8502 -> 0.9164`), `loquela-knobs` (`0.8280 -> 0.9178`), `chat-dock-multi` (`0.7985 -> 0.9161`), `urbs-civilization` (`0.8228 -> 0.9180`), and all 32 `SURFACE_REGISTRY` views (`0.9142–0.9254`, `chat: 0.6878 -> 0.9164`), plus fixed the `vox-db` `trial_run_label` partial index startup warning and added the `mcp_servers_status` Tauri command in `vox-gui`.

---

## v3.9 T3 Chat & T3 Code Ecosystem Deep-Clone, Full-Surface Architecture Graphing, Multi-Doc Vox KB Extraction & Best-of-All-Worlds Harness/Router Upgrade (Shipped: 2026-10-25)

**Phases completed:** 7 phases (`Phases 203–209`), 7 plans, 28/28 requirements verified (`100%`)
**Archive:** [`milestones/v3.9-REQUIREMENTS.md`](milestones/v3.9-REQUIREMENTS.md)

**Key accomplishments:**

- **T3 Ecosystem Clone & Deterministic Surface/AST Inventory Graph (`Phase 203`):** Cloned `pingdotgg/t3code`, `vibheksoni/t3router`, `vibheksoni/pi-t3chat`, `TGlide/thom-chat`, and `helioschat/app` into `~/dev`, built `scripts/t3-surface-inventory.vox` emitting `contracts/reports/t3-ecosystem-surface-graph.v1.json`, and published `docs/src/architecture/t3-ecosystem-surface-map-research-2026.md`.
- **Deep-Dive Architecture & Parity Ledgers for `t3code` and `t3.chat` (`Phases 204–207`):** Authored `t3code-harness-architecture-research-2026.md`, `t3code-worktree-permissions-mcp-research-2026.md`, `t3chat-router-and-wire-protocol-research-2026.md`, `t3chat-ux-streaming-and-sync-research-2026.md`, and `t3-vs-vox-harness-router-blueprint-2026.md` plus `contracts/reports/t3-vox-feature-extraction-ledger.v1.json`.
- **Extracted Router & Harness Upgrades in Vox (`Phases 208–209`):** Implemented `ModelOperationalStatus` (`Operational | Degraded | Outage`), unified `ReasoningEffort` (`low | medium | high`) and search grounding across providers, exact per-turn credit/balance delta accounting, `ResumableTurnStreamBuffer`, lazy `mcp__` meta-tool discovery (`vox_list_mcp_servers`, `vox_list_mcp_tools`, `vox_call_mcp_tool`), and spoke-aware prompt enhancement (`enhance_user_prompt_for_spoke`).

---

## v3.8 Self-Maintaining Documentation Portal, "Show, Don't Tell" Experience Cards, 4-Target Compiler Playground & Codebase-Wide Zero `vox:skip` Modernization (Shipped: 2026-10-24)

**Phases completed:** 10 phases (`Phases 193–202`), 10 plans, 40/40 requirements verified (`100%`)
**Archive:** [`milestones/v3.8-ROADMAP.md`](milestones/v3.8-ROADMAP.md) | [`milestones/v3.8-REQUIREMENTS.md`](milestones/v3.8-REQUIREMENTS.md) | [`.planning/v3.8-MILESTONE-AUDIT.md`](v3.8-MILESTONE-AUDIT.md) | [`.planning/v3.8-CODE-REVIEW.md`](v3.8-CODE-REVIEW.md)

**Key accomplishments:**

- **Self-Maintaining Naming Cleanup, Badge-Spam Elimination & User-Centric Pinned Navigation (`Phases 193–194`):** Replaced external `"OpenWiki"` terminology with **Subsystem Architecture Atlas (`L0–L5`)** and **Self-Maintaining & Evidence-Cited Documentation Engine SSOT**, eliminated `Verified`/`Unverified` badge spam from `sidebar.mjs` and `Banner.astro` while preserving actionable `drifting`/`broken` alerts, graduated `tut-getting-started.md` from `kb-facet-backlog.v1.yaml`, and structured `sidebar.mjs` with `Pinned — Core Architecture`, `Subsystem Layer Atlas (L0–L5)`, 10 collapsible SKOS domain groups, and 6 collapsible `L0–L5` crate folders (`132` crates).
- **Codebase-Wide Zero `vox:skip` Modernization & Doctest Enforcement (`Phase 198`):** Eliminated all 59 active `vox:skip` directives across `docs/src/` (`59 -> 0`), modernizing every `.vox` code block to valid v0.6 syntax, and updated `crates/vox-doc-pipeline/src/pipeline/doctest.rs` to reject any `vox:skip` directive in non-archive ` ```vox ` fences (`cargo run -p vox-doc-pipeline -- --lint-only` → `0` errors).
- **"Show, Don't Tell" Experience Cards & Concept Art B Chrome (`Phases 195, 199, 200`):** Replaced instructional meta-labels (`"Progressive Onboarding"`, `"Tier 1/2/3"`) across `docs/src/index.mdx`, `docs/src/tutorials/tut-getting-started.md`, and `DocReader.tsx` with outcome-first cards (**`60s: Zero-Install Playground`**, **`5-Min: Single-File Full-Stack App`**, **`15-Min: Agent Harness & Axis GUI`**) featuring radial spotlight backlights, outer neon bloom, tall glowing **`Run that now`** CTAs, `SiteTitle.astro` (`voxlang.org` + `v0.6.0 | SSOT` pill), and SVG sidebar iconography.
- **High-Craft 4-Target `.vox` Compiler Playground & Comparison CV Flywheel Convergence (`Phases 196, 197, 201, 202`):** Upgraded `VoxPlayground.astro` with a sleek single-row header, folded-document `1 .vox File -> 4 Targets` Bezier schematic, `1..12` line-numbered IDE gutters, and live multi-color syntax highlighting (`highlightCodeBlock`) across both the `example.vox ×` editor and dual-deck compiler output panes (`Runtime Output`, `Generated SQL (Turso)`, `Generated Rust (Axum)`, `Generated TSX & MCP Schema`), converging `actual_captured_voxlang_portal.png` to `97.8%` Concept Art B alignment (`0.964` CV score) and passing `/gsd-code-review --fix` (`0` remaining findings).

---

## v3.2 Oct 2026 SOTA Complete Harness, 8-Spoke Mastery, TOESTUB Precision Hygiene, God Object Decomposition & Bi-Directional Axis GUI Control Surface (Shipped: 2026-10-24)

**Phases completed:** 10 phases (`Phases 163–172`), 10 plans, 40/40 requirements verified (`100%`)
**Archive:** [`milestones/v3.2-ROADMAP.md`](milestones/v3.2-ROADMAP.md) | [`milestones/v3.2-REQUIREMENTS.md`](milestones/v3.2-REQUIREMENTS.md) | [`.planning/v3.2-MILESTONE-AUDIT.md`](v3.2-MILESTONE-AUDIT.md)

**Key accomplishments:**

- **Write-Tool Selection Priority & `vox_apply_structured_edit` Recovery Window (`Phase 163`):** Promoted `vox_apply_structured_edit` into `spoke_priority_tools` / `CORE_DAILY_DRIVER_TOOLS` with `+120` mutation-verb intent boosting (`rank < 8`) and extended `build_edit_failure_recovery_window` to inspect `"target_content"` / `"replacement_code"`.
- **Prefix-Immutable KV-Cache Tool Loops & Universal 5-Dialect Tool Salvage (`Phases 164–165`):** Preserved byte-identical prior tool messages on prefix-cached providers up to `24,000` tokens (`kv_prefix_preserved_iterations`), and upgraded `salvage_tool_calls_from_text` to extract single/multi-call JSON arrays and `<tool_call>` XML across all 5 dialects (`name`, MENS `tool_name`, OpenAI `function` with stringified JSON args, Anthropic `tool_use`, and MCP JSON-RPC `tools/call`).
- **True `syn` AST Rust Verification, 8-Spoke Unseen Real-Query Hardening, Speculative Repair De-Escalation & 64-Case Benchmark (`Phases 166–169`):** Replaced line-based brace counting with `verify_rust_ast_structural_integrity` (`syn::File` AST walker), hardened all 8 spokes on unseen real queries (`TaskPlanEnvelope` & `PopuliMeshDispatchEnvelope` aliases, multi-block code fences, case-insensitive Oratio ASR fillers + spoken operators, escaped-quote shell pipelines), added `should_deescalate_repair_cascade` + `looks_like_streamed_tool_call_envelope` + preserved `ttft_ms` / cumulative `latency_ms`, and verified `100.0%` across all 64 cases in `canonical_adversarial_and_real_query_spoke_suite_64`.
- **TOESTUB Precision Engine & CI Separation of Concerns (`Phase 170`):** Upgraded `byte_offset_in_file` to `O(1)` slice pointer arithmetic, added `try_scan_char_literal` in `TokenMap`, resolved `arch/god_object` vs. `skeleton/untested-pub-api` via `has_external_test_companion`, hardened `CryptoBanDetector` / `EnvSecretShapeDetector` / `MagicValueDetector` / `LlmProviderCallDetector` / `RetiredEnvVarDetector`, and published `docs/src/architecture/toestub-hygiene-audit-2026.md`.
- **Bi-Directional CAS Task Ledger Sync, Polygon-Free SVG Telemetry Graphics, Plain-English Single-Line Controls & Zero-Occlusion CV Flywheel Convergence (`Phase 171`):** Shipped `taskLedgerSync.ts` (`Synced · v{rev}`) and `safeInvoke` IPC routes in `transport.ts` across `ChatExecutionRail.tsx` and `PlanPanel.tsx`, replaced polygon/hex/two-line jargon cards with inline SVG comparative/bullet/progress/area charts (`Matrix.tsx`, `ContextWindowMeter.tsx`, `ChatExecutionRail.tsx`, `PlanPanel.tsx`), enforced `whitespace-nowrap` single-line buttons across `ChatSurface.tsx` / `DriveConsole.tsx` / `RiskPopover.tsx`, passed `/gsd-code-review --fix` (`0` remaining findings, `tsc --noEmit` `0` errors, `183` passing Vitest tests), and converged all 4 live Playwright CV Flywheel surfaces (`0.9173–0.9202`, `0` occlusions/clipping).
- **Monolithic God Object Decomposition & 500-Line Module Ergonomics Gate (`Phase 172`):** Calibrated `GodObjectDetector` (`-85.3%` workspace false-positive reduction) and decomposed the top 5 monolithic Rust God Objects (`spoke_roundtrip.rs`, `registry.rs`, `agent_loop.rs`, `message.rs`, `vox-arch-check/src/main.rs` — `19,337` combined lines) into 5 thin facade parents + 34 focused submodules (`< 500` non-blank lines each, `0` `arch/god_object` errors), verified via `/gsd-code-review --fix` (`172-REVIEW.md`, `4/4` warnings fixed).

---

## v2.5 Live Turn Receipt & Compaction Telemetry Inspector in Chat, Real-Time Keybind HUD Overlay, Continuous 5-Spoke MENS Adapter Auto-Eval Gate & CV Flywheel v2.5 Verification (Shipped: 2026-10-24)

**Phases completed:** 4 phases (`Phases 128–131`), 4 plans, 16/16 requirements verified (`100%`)
**Archive:** [`.planning/v2.5-MILESTONE-AUDIT.md`](v2.5-MILESTONE-AUDIT.md)

**Key accomplishments:**

- **Live Turn Receipt & Compaction Telemetry Inspector in Chat (`Phase 128`):** Added `CompactionAuditDto` and `PostureAuditDto` (`types/tauri.ts`) and rendered `data-testid="chat-turn-receipt-badge"` in `ChatExecutionRail.tsx` displaying `Goal Anchor: Kept · <budget> BPE (<kept>/<total> msgs)` and `<clutch>/<risk> · @<kb_scope>`, synchronized in real time via `get_session_chat_posture` and `vox:session-posture-change`.
- **Real-Time Keybind HUD Overlay & Interactive Shortcut Strip (`Phase 129`):** Added `data-testid="loquela-keybind-hud-toggle"` (`Keys Alt+/`) and `data-testid="loquela-keybind-hud-panel"` in `Loquela.tsx`, allowing users to inspect and click-to-cycle all real-time session posture shortcuts (`Alt+1..4 / Alt+C / Alt+R / Alt+T / Alt+M / Alt+O / Alt+K`).
- **Continuous 5-Spoke MENS Adapter Auto-Eval Gate & Drift Ratchet (`Phase 130`):** Added `ModelRegistry::verify_full_flywheel_routing_and_spoke_ratchet` (`registry.rs`) verifying `60/60` `(clutch, risk, spoke)` cells and `25/25` 5-spoke `pass@1 = 1.0`.
- **CV Flywheel `v2.5` Visual Verification & Milestone Closure (`Phase 131`):** Verified `loquela-knobs` (`0.9221`), `chat-default` (`0.9203`), and all 32 GUI surfaces through `crates/vox-gui/ui/e2e/review/cv-flywheel.spec.ts` (`0` defects) and `vox ci pre-push`.

---

## v2.4 Real-Time Persistent Session Posture, Keybound Semantic Knobs, Turn-Level Compaction/Posture Receipts & CV Flywheel Visual Audit (Shipped: 2026-10-20)

**Phases completed:** 4 phases (`Phases 124–127`), 4 plans, 16/16 requirements verified (`100%`)
**Archive:** [`.planning/v2.4-MILESTONE-AUDIT.md`](v2.4-MILESTONE-AUDIT.md)

**Key accomplishments:**

- **Real-Time Session Posture Persistence & Cross-Track Inheritance (`Phase 124`):** Added `SessionChatPostureDto`, `get_session_chat_posture`, and `set_session_chat_posture` in `crates/vox-gui/src/commands/context_budget.rs` (`gui.chat_posture.<session_id>` and `gui.chat_posture.default`), and wired `PersistedSessionChatPosture`, `load_persisted_session_chat_posture`, and `persist_session_chat_posture` across `vox_chat_message` (`message.rs`), `vox_plan` (`plan.rs`), and `vox_submit_task` (`submission.rs`) so real-time knob adjustments govern all future chat interactions, plans, and background tasks in the session.
- **Keybound Semantic Knobs, Capsule Shapes & Live Posture Badge (`Phase 125`):** Upgraded `DriveConsole.tsx` and `Loquela.tsx` knobs with semantic coloration and capsule/pill shapes (`rounded-full`), expanded `KbScopeMode` to all 6 scopes (`auto | docs | code | memory | verified | off`), added real-time keyboard shortcuts (`Alt+1..4 / Alt+C / Alt+R / Alt+T / Alt+M / Alt+V / Alt+O / Alt+K`), and rendered `data-testid="loquela-live-posture-badge"`.
- **Turn-Level Compaction & Posture Audit Receipts (`Phase 126`):** Added `load_conversation_with_audit` (`conversation.rs`) and emitted `compaction_audit` + `posture_audit` in every `vox_chat_message` response (`message.rs`), plus `"verified"` scope support in `KbScopeMask::from_kb_scope`.
- **CV Flywheel Visual Audit & Milestone `v2.4` Closure (`Phase 127`):** Verified `loquela-knobs` (`0.9222` after score, `+76.7%` contrast, `38.14 dB` PSNR) and `chat-default` (`0.9203` after score) plus all 32 GUI surfaces through `crates/vox-gui/ui/e2e/review/cv-flywheel.spec.ts` (`0` defects), updated `contracts/reports/full-flywheel-knob-matrix-before-after.v1.json` and `docs/src/architecture/full-flywheel-knob-matrix-audit-2026.md`.

---

## v2.3 Full-Matrix Chat Knob Verification, OpenRouter vs. Local-to-MENS Routing Remediation, Strategy-Aware Context Compaction & Before/After Flywheel Data Audit (Shipped: 2026-10-20)

**Phases completed:** 4 phases (`Phases 120–123`), 4 plans, 16/16 requirements verified (`100%`)
**Archive:** [`milestones/v2.3-ROADMAP.md`](milestones/v2.3-ROADMAP.md) | [`milestones/v2.3-REQUIREMENTS.md`](milestones/v2.3-REQUIREMENTS.md)

**Key accomplishments:**

- **Full-Matrix Chat Knob, Mode, Track & Destination Wiring (`Phase 120`):** Eliminated all dropped chat modifying knobs across `buildChatTurn.ts` (`oversight_level`, `kb_scope`), `vox-gui` (`chat_turn.rs` across `sync | background | plan` tracks, `control_plane.rs` `SubmitTaskInput`), and `vox-orchestrator-mcp` (`ChatMessageParams`, `KbScopeMask::from_kb_scope`, `build_governance_context_hint`, and `gui.session_context_pins.<session_id>` + `context_files` `[PINNED CONTEXT]` hydration), verified across `432` TypeScript matrix combinations and `144` Rust track/mode/tier/clutch/risk/governance combinations (`100.0%` knob fidelity).
- **OpenRouter Model Selection & Local-to-MENS Routing Remediation (`Phase 121`):** Fixed 3 Local-to-MENS routing regressions: (1) `resolve.rs:494` no longer blocks `ProviderType::VoxLocal` under `enforce_free_tier_only` (`tier="local"` / `clutch="free"`), (2) `resolve.rs:39` sets `allow_free_in_performance_mode` when `prefer_local || clutch == Free` so `(clutch=Free, risk=Low)` (`QUALITY_FIRST`) does not reject free models, and (3) `select.rs:996` (`score_for_intent` in `select_local_first`) weights `quality_prior * 0.4` + `VoxLocal` `writes_vox` so calibrated `25/25` `VoxLocal` MENS adapters beat uncalibrated `Ollama` models (`0/60 -> 60/60` across `4` clutches $\times$ `3` risk postures $\times$ `5` spokes).
- **Strategy-Aware BPE Context Compaction & Goal Anchor Preservation (`Phase 122`):** Upgraded `ConversationBudget` (`conversation.rs`) from a fixed `4,000`-token `chars/4` tail-only window to strategy-aware `cl100k_base` BPE token budgeting (`Aggressive=2,400`, `Balanced=4,000`, `Conservative=8,000`) with `20%` head goal-anchor reservation (`bound_messages_by_strategy`, `100.0%` turn-0 goal retention under `Balanced` and `Conservative`).
- **Before/After Flywheel Data Audit & Milestone `v2.3` Closure (`Phase 123`):** Published `contracts/reports/full-flywheel-knob-matrix-before-after.v1.json` and `docs/src/architecture/full-flywheel-knob-matrix-audit-2026.md`, and verified all test suites and `vox ci pre-push`.

---

## v2.2 GitHub CI Green Sweep, Persistent Chat Task/Context Backend RPCs, Zero-Finding Drift Audit & Full-Stack Closure (Shipped: 2026-10-20)

**Phases completed:** 4 phases (`Phases 116–119`), 4 plans, 16/16 requirements verified (`100%`)
**Archive:** [`milestones/v2.2-ROADMAP.md`](milestones/v2.2-ROADMAP.md) | [`milestones/v2.2-REQUIREMENTS.md`](milestones/v2.2-REQUIREMENTS.md)

**Key accomplishments:**

- **GitHub CI Red Gate & DB Baseline Digest Remediation (`Phase 116`):** Synchronized `repository_baseline_digest_hex` in `contracts/db/baseline-version-policy.yaml` (`0` baseline digest warnings), fixed `distribution-parity` (`crates/voxup/src/profiles.rs` `[[crates]]` parsing + Tier 2 entries in `crates/_public.toml`, `10/10` tests passing), fixed `Build Starlight` (`docs/src/community/leaderboard.mdx` + `VoxLeaderboardArena.astro`, `855` pages built) and `Internal Markdown link check` (`5402` internal links PASS), and replaced the 14-minute `vox-cli` build in `.github/workflows/cr-l8-corpus-feedback.yml` with lightweight `vox-langtool`.
- **Persistent Backend-Synchronized Chat Task & Session Context RPCs (`Phase 117`):** Shipped `hopper_rename` in `crates/vox-gui/src/commands/hopper.rs` (`vox_hopper_rename` tool route), plus `set_context_budget_strategy`, `get_session_context_pins`, and `set_session_context_pins` in `crates/vox-gui/src/commands/context_budget.rs`, registered in `crates/vox-gui/src/main.rs` and wired in `ChatExecutionRail.tsx`, `ChatExecutionRail.test.tsx`, and `tauriMock.ts`.
- **Zero-Finding `vox-drift-check` Sweep (`Phase 118`):** Eliminated all 23 workspace `vox-drift-check` warning findings (`serde-default-dup`, `version-string`, `reqwest-bypass`) and updated `/Users/brbrainerd/.cargo/bin/vox-drift-check` (`✓ No drift findings at Warning level or above.`).
- **Full-Stack Verification & Milestone `v2.2` Closure (`Phase 119`):** Verified `cargo test -p vox-gui -- context_budget hopper plan_panel` (`22/22`), Vitest (`107/107` tests across 4 suites), and `vox ci pre-push` (`all checks passed in 24795ms` with `0` errors and `0` warnings).

---

## v2.1 Editable Chat Task/Context Controls, 32-Surface Mechanical & WCAG 2.2 AA Hardening, Self-Healing Pre-Push Automation Chain & Universal CV Flywheel Convergence (Shipped: 2026-10-20)

**Phases completed:** 4 phases (`Phases 112–115`), 4 plans, 16/16 requirements verified (`100%`)
**Archive:** [`milestones/v2.1-ROADMAP.md`](milestones/v2.1-ROADMAP.md) | [`milestones/v2.1-REQUIREMENTS.md`](milestones/v2.1-REQUIREMENTS.md)

**Key accomplishments:**

- **Editable Chat Task List, Session Context Pinning & Token Budget Controls (`Phase 112`):** Upgraded `ChatExecutionRail.tsx` (`execution-rail-add-task-input`, `execution-rail-task-toggle-${id}`, `execution-rail-task-edit-${id}`, `execution-rail-task-remove-${id}`, `execution-rail-context-pins`), `PlanPanel.tsx` (multi-status inline editing, completion toggle, removal, and standalone `+ Add step`), `ChatSurface.tsx` (`kb-context-inspector-drawer` with `@kb` scope buttons, numeric token budget cap, and inline citation editing), `Loquela.tsx` (`loquela-chip-edit-${id}`), and `ContextWindowMeter.tsx` (`used / max · %`, `auto-compact @ 80%`, and sibling compaction strategy button `context-meter-strategy-btn`).
- **All-32 GUI Surface Mechanical & Visual Hardening, Capability Index Schema Parity & WCAG 2.2 AA Enforcement (`Phase 113`):** Upgraded `MeshView.tsx`, `App.tsx` (`runs`, `tasks`, `capabilities`, `browser`), `SubAgentsView.tsx`, `ScientiaDashboard.tsx`, `ArchiveStatusSummary.tsx`, `RepositoryView.tsx`, `PoliciesView.tsx`, `ApprovalsView.tsx`, `CommandCatalogForm.tsx`, and `CodeRabbitView.tsx`; restored `CapabilityGroup`/`docOrigin` in `capabilityIndex.generated.ts`; eliminated all WAI-ARIA `nested-interactive` and `axe-core` WCAG 2.2 AA violations across `ResearchView.tsx`, `LeaderboardArenaPanel.tsx`, `ChatSurface.tsx`, and `ContextWindowMeter.tsx`; and verified `178/178` unit/guard tests across 8 Vitest suites.
- **Self-Healing Pre-Push & SSOT Automation Chain (`Phase 114`):** Wired in-process `VOX_AUTO_HEAL` across `pre_push.rs` and `docs.rs` (`rustfmt` chunks, `line-endings`, and 10 SSOT generators), configured the `lefthook.yml` auto-heal and retry chain, and synchronized `/Users/brbrainerd/.cargo/bin/vox` with the workspace `vox-cli` binary.
- **Universal 32-Surface `platform-ssot` CV Flywheel Convergence (`Phase 115`):** Verified `flywheelConverged === true` across `chat-default` (`0.8502 -> 0.9200`), `loquela-knobs` (`0.8280 -> 0.9216`), `chat-dock-multi` (`0.7985 -> 0.9212`), and `urbs-civilization` (`0.8228 -> 0.9180`), and `combinedScore: 0.9142–0.9254` across all 32 `SURFACE_REGISTRY` views with `0` axe/overflow/clipping defects.

---

## v2.0 Persistent Organic Multi-Spoke Search-to-Compilation Benchmark, Live Execution Oracles & Longitudinal Evaluation Flywheel (Shipped: 2026-10-19)

**Phases completed:** 4 phases (`Phases 108–111`), 4 plans, 16/16 requirements verified (`100%`)
**Archive:** [`milestones/v2.0-ROADMAP.md`](milestones/v2.0-ROADMAP.md) | [`milestones/v2.0-REQUIREMENTS.md`](milestones/v2.0-REQUIREMENTS.md)

**Key accomplishments:**

- **15-Task 5-Spoke Organic Search-to-Compilation Suite & Decontamination Guard (`Phase 108`):** Shipped `canonical_organic_search_to_compilation_suite_15` (`3` organic developer search-to-compilation tasks per spoke across `VoxLang`, `RustWorkspace`, `StructuredShell`, `McpToolChain`, `AgentHarness`), `discover_workspace_evidence`, `verify_organic_benchmark_decontamination`, and `contracts/reports/mens-organic-search-spoke-scorecard.v1.json` (`100.0%` Recall@5, `1.000` MRR, `100.0%` Grounding, `100.0%` Compilation, `100.0%` E2E `pass@1`).
- **Deep Compilation & Functional Runtime Oracles Across All 5 Spokes (`Phase 109`):** Upgraded `verify_deep_compilation_for_spoke` with `vox_compiler` (`lex -> parse -> HIR -> typeck -> fmt -> Interpreter::run_module`) for `VoxLang`, `syn::parse_file` + `quote::ToTokens` + policy detectors for `RustWorkspace`, live directory inventory verification for `StructuredShell`, `vox-mcp-registry` + inline `vox_compiler::pipeline::check_file` (`0` errors) for `McpToolChain`, and `TaskPlanEnvelope` file existence + `classify_shell_safety_floor` gate verification for `AgentHarness`.
- **Longitudinal `VoxDb` Persistence, `ModelBenchCase` Telemetry & Multi-Metric Ratchets (`Phase 110`):** Shipped `persist_organic_scorecard_to_db`, `load_organic_scorecard_from_db`, `list_organic_scorecard_history_from_db`, `verify_organic_scorecard_non_decreasing_trend`, `record_organic_scorecard_telemetry_to_db` (`vox.model.bench_case` verified via `VoxDb::audit_research_metric_shapes`), and expanded `contracts/eval/spoke-regression-ratchet.v1.json` + `verify_organic_search_ratchet` in `vox-audit`.
- **CLI & Axis GUI Longitudinal Scorecard Surfaces (`Phase 111`):** Added `vox model eval --organic-search-spokes` (`execute_organic_search_spoke_evaluation_in_dir`), `OrganicSearchSpokeScorecardDto` in `vox-gui` (`mens_run_reports.rs`), and `data-testid="mens-organic-scorecard"` in `MensTrainingView.tsx`.

---

## v1.9 Chat Default Surfaces CV & Code Audit Remediation, Progressive-Disclosure Composer, Rich Markdown Transcript, Full-Height Execution Rail & CV Flywheel Convergence (Shipped: 2026-10-19)

**Phases completed:** 4 phases (`Phases 104–107`), 4 plans, 14/14 requirements verified (`100%`)

---

## v1.8 Shared-Package CV Flywheel, Chat/Loquela Knob & Datatype Unification, VS Code Multi-Panel Docking, Urbs Civilization Live Taps, Browser Songhand/Playwright Harness & the private platform repo Marketing Copy/Screenshot CV Flywheel Promotion (Shipped: 2026-10-19)

**Phases completed:** 6 phases (`Phases 98–103`), 6 plans, 32/32 requirements verified (`100%`)

---

## v1.7 Centralized Postgres Telemetry, Private `vox-ops` Extraction, Ludus 3-Way SoC, Zero-Cheating Leaderboard, Codebase/History Scrub, Live Helios Deployment & 5-Spoke MENS Safetensors Evaluation (Shipped: 2026-10-19)

**Phases completed:** 9 phases (Phases 89–97), 18 plans, 70/70 requirements verified (`100%`)

**Key accomplishments:**

- **Telemetry Surface Audit Remediation, Strong Typing, Multi-Surface Model Router & Local `VoxDb` Shape Audit (`Phase 89`):** Wired `init_process_telemetry` across `vox-orchestrator-d` and `vox-gui`, expanded `ResearchMetricsSink` to all 26 `TelemetryEvent` variants with `VoxDb::audit_research_metric_shapes` (`TypedResearchMetricRow`), implemented batched OTLP HTTP uploader `upload_pending_otlp` (`<= 100` records / `<= 256 KiB`) + `vox telemetry preview`, removed prototype `server/telemetry/`, and verified the model router across CLI, daemon, MCP, and GUI surfaces.
- **Private `vox-ops` Repository & Three-Role Fenced Postgres on Live `helios-postgres` (`Phase 90`):** Bootstrapped the 6-crate `~/dev/vox-ops` workspace (`vox-ops-db`, `vox-ops-ingest`, `vox-ops-syndication`, `vox-ops-ludus`, `vox-ops-intelligence`, `vox-ops-server`) and provisioned the three-role fenced PostgreSQL 17 database (`vox_ops_owner`, `vox_ingest_app`, `vox_ops_app`) on live `helios-postgres` (`q40ck888ggkkcsosgcwgc0oo`), verified with privilege vector `t|f|f|t|f|f|t` and $k \ge 20$ `SECURITY DEFINER` analytical views.
- **Social Media Syndication, Multi-User Ludus Extraction, 3-Way Gamification SoC Split & Zero-Cheating Leaderboard Surfaces (`Phase 91`):** Extracted all 9 live social media adapters to `vox-ops-syndication` (`syndication.outbox`), added `SyndicationHandoffPayloadV1` (`contracts/scientia/syndication-handoff.v1.schema.json`), moved Tier 1 operational `agent_telemetry` (`agent_events`, `cost_records`, `agent_sessions`) to `crates/vox-db/src/store/ops_agent_telemetry.rs`, eliminated shadow telemetry (`hint_telemetry.rs`, `lsp_telemetry.rs`), extracted multi-user Ludus to `vox-ops-ludus`, and shipped `VerifiedLeaderboardSnapshotV1` (`BLAKE3` receipt hash chain + `Ed25519` envelope signature) with `VoxLeaderboardArena.astro` (`voxlang.org`) and `LeaderboardArenaPanel.tsx` (`vox-gui`).
- **Community Intelligence Flywheel, Live Helios Deployment & Git History Scrub (`Phase 92`):** Shipped `CommunityIntelligenceBundleV1` (`#[serde(deny_unknown_fields)]`, `Ed25519` verification via `vox_crypto::verify_signature_hex`, Empirical Bayes prior blending clamped to $\pm 15\%$ in `ModelRegistry::apply_community_intelligence_bundle`), `vox telemetry intelligence {status,sync,inspect}` CLI + GUI Settings controls, deployed container `vox-ops-server` live on `helios` (`127.0.0.1:8420`, verified live `GET /healthz`, `POST /v1/logs` -> `HTTP 202 Accepted` as `vox_ingest_app`, `GET /v1/intelligence/manifest.json`, and `GET /v1/ludus/leaderboard`), and verified working-tree/history scrub compliance via `scripts/verify-history-scrub.vox`.
- **5-Spoke MENS Gap Closure, 25-Problem Benchmark, Axis Harness Routing, GUI Scorecard & Live QLoRA Safetensors Evaluation (`Phases 93–97`):** Closed `88-REVIEW.md` findings (`MENS-GAP-01..04`), expanded the 5-spoke benchmark to 25 problems (`24.0% -> 72.0% -> 100.0% pass@1`), wired `ModelRegistry::register_calibrated_mens_adapter` + `route_spoke_task` + `vox model eval --mens-five-spokes`, added `MensSpokeScorecardDto` in `MensTrainingView.tsx`, and verified live `.safetensors` adapter checkpoints across all 25 problems (`LIVE-QLORA-01..04`).

---

## v1.6 Production Stability, Zero-Mock Surface Reality & Mens Continuous Training Flywheel (Shipped: 2026-10-16)

**Phases completed:** 12 phases (Phases 77–88), 25 plans, 100% requirements verified

**Key accomplishments:**

- **Multi-Spoke Training Hygiene & Round-Trip Verification (`Phases 77–78`):** Shipped schema-validated `TrainingRecordV2` across all 5 Vox spokes (`VoxLang`, `RustWorkspace`, `StructuredShell`, `McpToolChain`, `AgentHarness`), 3-gram Jaccard deduplication + holdout decontamination, `VoxDb` Trusty dataset snapshots (`trusty://vox-dataset/<hash>`), and the deterministic in-process 5-spoke round-trip harness emitting `MensSpokeScorecardV1` (`1.0` pass@1 across all 5 spokes).
- **Core Daily Driver Stability, Daemon Auto-Bootstrap & Gateway/IPC Parity (`Phase 79`):** Added supervised `vox-orchestrator-d` auto-bootstrap, health probes (`orch.ping`), and exponential-backoff reconnect across `vox-gui`, `vox chat`, and `vox term`; wired all remaining unrouted gateway/daemon RPCs in `contracts/gui/command-backends.v1.yaml`; migrated `gui_db_pool.rs` to daemon-owned `VoxDb` RPCs; and added inline PTY/daemon reconnect recovery in Axis Console (`Console.tsx` / `TerminalTab.tsx`).
- **Real-Backend E2E Verification Harness (`Phase 80`):** Built the hermetic real-backend test harness (`crates/vox-gui/tests/real_backend_harness.rs` + `crates/vox-gui/ui/e2e/real-backend/`) booting a live `vox-orchestrator-d` + temporary `VoxDb` + HTTP/IPC Tauri command bridge, verified Playwright E2E journeys (`Chat`/`Loquela`, `Terminal` `SessionHost`, `⌘K` `Palette`, `Explorer`, `Library`), and enforced `honestyScan.ts` across all 32 GUI surfaces.
- **`.vox` Language, Compiler, Interpreter & Codegen End-to-End Parity (`Phase 81`):** Verified `vox check` and `vox run` across `scripts/*.vox`, all `vox init` templates (`default`, `simulation-rpg`, `script`), span-accurate `vox check --for-llm` diagnostics, and full execution parity across `--interp`, `RustAxum`, `RustTauri`, and `TypeScript`.
- **Operational & Data-Intensive GUI Surface Hardening (`Phases 82–83`):** Live-wired `SettingsView` (`Clavis`, OAuth, `Oratio`), `ModelsView` (`Mens`), `ApprovalsView`, `PoliciesView`, `SubAgentsView`, `MemoryView` (`Library`/Inbox/Health), `ResearchView`, `ScientiaSurface`, `CodeAtlasCanvas`, `MeshView`, and ring-buffered `Dashboard`/`Runs`/`Tasks`/`Activity`/`Gamify` event streams; ratcheted CLI `side_effect_class` (`906 -> 647 <= 756`) and dedicated GUI surfaces (`12 -> 16 >= 16`).
- **Workspace CI Gate Parity, `vox doctor --fix` & Mens Continuous Flywheel Closure (`Phases 84–88`):** Shipped `vox doctor --fix` auto-remediation, curriculum-weighted QLoRA + DPO batch pipeline (`floor 0.10`), longitudinal 5-spoke scorecards and promotion gates (`vox-eval`), audit-to-corpus harvesting + verified repair DPO pairing + spoke regression ratchets (`vox-audit`), and the 2-cycle autonomous burn-in (`pass@1` `0.40 -> 0.80 -> 1.00`, `0` spoke regressions) persisted in `VoxDb` CAS.

---

## v1.5 Unified Holistic Stream (Shipped: 2026-10-16)

**Phases completed:** 74 phases (Waves 0–6, Phases 01–76), 241 plans, 100% requirements verified

**Key accomplishments:**

- **Wave 0 (`Phase 05` — Convergence):** Converged all 6 parallel GSD workstreams (`kb`, `discoverability`, `docs-freshness` v1.3/v1.4, `autonomy-ux`, `code-atlas`, `research-trial-flywheel`) and 42 git worktrees onto `feat/unified-2026-q4` with zero worktree deletions and zero `ssot-drift` or `crate-edges` violations.
- **Wave 1 (`Phases 12, 07, 07.1, 25, 32` — Safety, Trial & Graph Floors):** Shipped the action-only Autonomy Safety Floor (`permission-modes.v2.yaml` + `classify_floor`, 0/34 surviving mutants), `trials` domain at VoxDb schema baseline 97 (`TrialCampaignId` Trusty URI, atomic persistence with `PersistFailpoint`, code-gen benchmark provenance), `vox-graph-reader` v5 (`EXTRACTOR_VERSION = "5"`, `AtlasQuery` 400-node/800-edge LOD budget), and 100% docs trust signal calibration (`810/810 verified`, `0 drifting`, `0 broken`, `0 unanchored`).
- **Wave 2 (`Phases 33–34, 13–17, 37–42, 46, 49, 52–53, 55–56, 58, 60–62` — Core Backend Engines):** Delivered OpenWiki Subsystem Hubs & deep crate API pages with validated Mermaid diagrams, consolidated 29 duplicate doc clusters (`954 -> 7` baseline deficits), shipped `OversightLevel` (`1..5`) + `AttentionInbox` at DB baseline 98, local Metal/CPU KB embeddings + `@kb` context injection + `kb_findings` inbox + Top-25 page-one rewrites + staleness detector, Research Trial Race Harness (`vox-eval::trial_flywheel`), `vox-term` CLI attach + `TermDispatch::run_agent_command` + redacted `"term.context"`, LLM-first Nushell + Vox-Shell structured pipelines, Deep Research + SCIENTIA publication pipeline closure, autonomous Mermaid validation & LLM self-repair (`vox_validate_mermaid`), continuous `README.md`/`voxlang.org` sync, Open Collective + NLnet/Rust/Compute grant pack, Tier 2.5 `VOX_GIT_HASH` codegen fallback, and 7-crate standalone `crates.io` unbundling (`crates/_public.toml`).
- **Wave 3 (`Phases 06.4, 26–31, 43–45, 18–19, 47–48, 50–51, 54, 57` — Sequenced GUI & `voxlang.org` Unification):** Built the Capability Explorer (`ExplorerView.tsx`, 17 domains, 4 status badges, 4-tab coverage audit, `gui-coverage-gate` CI gate with 294/294 CLI families and 349/349 MCP tools covered or audited), Code & Architecture Atlas (`CodeAtlasCanvas.tsx` + diff overlay + chat dock + click-to-`@`), KB Library (`Library`, per-turn Context Inspector drawer, Inbox/Health tabs), `Oversight: 1..5` composer control + `autonomy-claims.v1.yaml` ledger, Axis Console Warp-Parity WebGL terminal (`TerminalTab.tsx` + `BlockStreamView.tsx`), Axis Harness River (`HarnessRiverPanel.tsx` + 4-scenario Playwright dogfood suite), bidirectional Chat ↔ Terminal co-execution (`L1..L5` security levels + `@term` chips), Unified 7-source IntelliSense (`intellisenseEngine.ts` + `IntelliSensePopover.tsx`), Scientia Publication Studio GUI (`ResearchDagCanvas.tsx`), and the `voxlang.org` brand overhaul, interactive playground, and collapsible sidebars (`36/36` Playwright tests).
- **Wave 4 (`Phases 35–36, 06.6, 59, 63` — Self-Healing Automation & Verification):** Shipped the constrained LLM doc claim verifier (`llm_verifier`), guarded self-healing docs draft-PR bot (`self_heal_bot`), 5 cold-start time-to-find journeys (`<= 60s`, `<= 3` interactions), full 34-mutant safety floor gate + milestone-wide `/gsd-code-review --fix` + resolution of all 22 `audit-open` items, and the `N=100` `.vox` vs. TypeScript empirical benchmark preprint + `CR-L8` diagnostic→repair→corpus flywheel.
- **Wave 5 (`Phases 64–69` — Cross-Portfolio Runtime Completeness):** Delivered polyglot `@tool` & `@form` auto-surface (`<ToolForm />`, CLI, MCP, OpenAPI 3.1), `Stream[T]` SSE + `Channel[Send, Recv]` WebSockets + reactive `db.Table.subscribe` + managed `ProcessRun`, algebraic `uses { Spend, Write, ExternalApi }` effect guards + `<WaitingNotice>` + `@ranker`/`@eval_shadow` ordering gates, `@embed`/`@searchable` hybrid search + partial `db.Table.patch` + `@table(scoped_by: tenant)`, presigned `Upload[T]`/`BlobStore` + `@webhook` verification + `@rate_limit`/`@metered` credit ledger, and the deterministic tick/skill engine reference template (`vox init --kind=simulation-rpg`).
- **Wave 6 (`Phases 70–76` — Worktree Land Wave, Clavis Next, Mens ML, Populi Mesh, SOTA Routing & Humane UX):** Harvested `land/w1..w5` and closed all 12 tasks of the Nightly-Green plan + `vox fmt` `layout_only` token guard, shipped Clavis Next Parts 1 & 2 (`clavis://` URI resolver, `vox secrets import/acquire/probe/rotate/sync`, zero-trust `vox_secrets::broker` with opaque `clavis-handle://` handles), integrated Apple Silicon unified-memory Qwen 3.8 27B + hybrid GatedDeltaNet linear-attention multi-token decode in `vox-mens`, ported `PopuliHttpOp` + durable A2A mailbox onto `vox-mesh-transport` iroh QUIC with fail-closed dispatch, unified MENS 2026 `.vox` script writer prompts/generators with 5-tier SOTA `vox chat` routing (`free`, `auto`, `efficient`, `balanced`, `genius`), and shipped humane zero-markup `TurnCostReceipt`, anti-FOMO `RestDayPolicy`, anti-sycophancy directness, and `FatigueMonitor` session wrap-up UX.

---

## v1.3 Self-Maintaining Public Docs (Shipped: 2026-10-13)

**Phases completed:** 6 phases (Phases 20, 20.1, 21, 22, 23, 24), 33 plans, 32 verified

**Key accomplishments:**

- Restored `voxlang.org` Cloudflare Pages deployments with fast local staging, added single-issue failure escalation and `ci-liveness` checks, fixed git-derived page dates across symlinked content, added frontmatter status banners and `noindex` for non-current pages, and isolated research/roadmap pages into the `Internals` sidebar section.
- Shipped collapsible left hover-rail and right table-of-contents sidebars with responsive wide-article layout on `voxlang.org`, verified by 12/12 Playwright visual-stepper tests across mobile, tablet, and desktop viewports in light and dark modes.
- Built deterministic claim extraction (`vox-doc-pipeline::claims`), `vox audit docs` CLI command, machine-populated Docs Reality Audit findings, and the corpus prune report (`prune-report.v1.json`) auditing all 972 doc pages.
- Shipped the code-anchored freshness ledger (`ledger.v1.json`), tighten-only baseline ratchet (`baseline.v1.json`), expiring suppressions, PR impact reverse-index comment (`vox ci pr-impact`), and executable `.vox` tutorial test harness (`TUT-02`).
- Generated `env-vars.generated.md`, `config-keys.generated.md`, `mcp-tools.generated.md`, and 127 crate API documentation pages (`docs/src/api/*.generated.md`) under `ssot-drift`, plus CLI `build_catalog()` compliance verification and retired-decorator prose checks.
- Delivered reader trust banners and sidebar badges driven by `ledger.v1.json`, consolidated `llms.txt` and `/llms-full.txt`, committed the 10-case golden drift evaluation set (`golden-drift-eval-set.v1.json`), and ratified the Decision D9 in-house build verdict (`docs-bot-evaluation-and-pivot-rule-2026.md`).

---

## v1.0 Architectural Housekeeping (Shipped: 2026-09-30)

**Phases completed:** 6 phases, 23 plans, 11 tasks

**Key accomplishments:**

- D-03 verification pass confirms all 10 REQ-dead-crate-delete crates and their prerequisite type/logic migrations already landed; repointed the stale all-features CI matrix entry; operator ratified SC#3's actual host-crate disposition.
- Verified catalog.toml's execution-api/stub-check ghost-entry bookkeeping is already accurate and added a KEEP-FROZEN disposition comment for the three frozen crates, closing ROADMAP Phase 1 Success Criterion 4.
- Ratified ADR-045 as Accepted across all three GSD artifacts (doc body, intel classification, decisions index) and recorded ADR-037's desktop-convergence clause as implemented with three cited, verified code paths — zero code changes, pure documentation ratification.
- Audited vox-gui's command surface (clean — no violations), recorded the finding and one documented exemption in the surface-ownership contract, wrote the Vox-native/React authoring boundary in a machine-readable field plus matching prose, and fixed the one reference page still naming a deleted crate as the canonical GUI.
